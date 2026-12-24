//! Main dashboard window (`DashboardView`) with 14 grouped sections and zero paywalls.

use std::time::{Duration, Instant};

use gpui_kit::base::Disableable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, px, rgb, AnyElement, App, AsyncApp, ClickEvent, ClipboardItem, Context, Entity,
    FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, Subscription, Window,
};

use speed_network_watch_core::i18n::{text, StrKey};
use speed_network_watch_core::quality::{
    bufferbloat_grade, evaluate_services, BufferbloatGrade, QualityInputs, Rating, ReasonCode,
    ServiceKind,
};
use speed_network_watch_core::selection::AdapterMode;
use speed_network_watch_core::settings::{
    IndicatorStyle, Language, MiniValue, SettingsSection, ThemeMode, WidgetLayout,
};
use speed_network_watch_core::speedtest::SpeedTestPhase;
use speed_network_watch_core::units::{format_bytes_iec, format_speed, SpeedUnit};

use crate::components::{
    badge, card_shell, compact_metric_cell, kv_row, metric_readout, progress_bar, qr_matrix,
    section_header, sparkline,
};
use crate::events::UiCommand;
use crate::state::{AppState, BannerKind};
use crate::theme::{Palette, NUMERIC_FONT};
use crate::{apply_theme, t};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Dashboard,
    SpeedTest,
    AdapterConfig,
    UsageStats,
    DataPlan,
    TestHistory,
    WiFi,
    NetworkInfo,
    NetworkInterface,
    ActiveProcess,
    NetworkTools,
    StopWatch,
    Settings,
    About,
}

impl Page {
    pub fn str_key(self) -> StrKey {
        match self {
            Page::Dashboard => StrKey::NavDashboard,
            Page::SpeedTest => StrKey::NavSpeedTest,
            Page::AdapterConfig => StrKey::NavAdapterConfig,
            Page::UsageStats => StrKey::NavUsageStats,
            Page::DataPlan => StrKey::NavDataPlan,
            Page::TestHistory => StrKey::NavTestHistory,
            Page::WiFi => StrKey::NavWiFi,
            Page::NetworkInfo => StrKey::NavNetworkInfo,
            Page::NetworkInterface => StrKey::NavNetworkInterface,
            Page::ActiveProcess => StrKey::NavActiveProcess,
            Page::NetworkTools => StrKey::NavNetworkTools,
            Page::StopWatch => StrKey::NavStopWatch,
            Page::Settings => StrKey::NavSettings,
            Page::About => StrKey::NavAbout,
        }
    }

    pub fn label(self, lang: Language) -> &'static str {
        text(lang, self.str_key())
    }
}

const NAV_GROUPS: &[(&str, &str, &[Page])] = &[
    (
        "Pantau",
        "Monitor",
        &[Page::Dashboard, Page::AdapterConfig, Page::NetworkInterface],
    ),
    (
        "Diagnostik",
        "Diagnostics",
        &[
            Page::SpeedTest,
            Page::TestHistory,
            Page::NetworkTools,
            Page::WiFi,
            Page::NetworkInfo,
            Page::ActiveProcess,
        ],
    ),
    (
        "Pemakaian",
        "Usage",
        &[Page::UsageStats, Page::DataPlan, Page::StopWatch],
    ),
    ("Sistem", "System", &[Page::Settings, Page::About]),
];

#[derive(Debug, Clone, Copy)]
struct StopwatchLap {
    total_time: Duration,
    total_down: u64,
    total_up: u64,
}

pub struct DashboardView {
    pub state: Entity<AppState>,
    pub page: Page,
    adapters_up_only: bool,
    sw_running: bool,
    sw_started: Option<Instant>,
    sw_accum: Duration,
    sw_start_down: u64,
    sw_start_up: u64,
    sw_accum_down: u64,
    sw_accum_up: u64,
    laps: Vec<StopwatchLap>,
    qr_open_key: Option<String>,
    _subscriptions: Vec<Subscription>,
    _timer_task: gpui_kit::Task<()>,
}

impl DashboardView {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let obs = cx.observe(&state, |_this, _obs, cx| cx.notify());

        let state_for_close = state.clone();
        window.on_window_should_close(cx, move |_window, cx| {
            let s = state_for_close.read(cx).clone();
            s.send(UiCommand::CloseMainWindowToTray);
            false
        });

        let executor = cx.background_executor().clone();
        let timer_task = cx.spawn(async move |this, cx: &mut AsyncApp| loop {
            let alive = cx.update(|cx| {
                this.update(cx, |v, cx| {
                    if v.sw_running {
                        cx.notify();
                    }
                })
                .is_ok()
            });
            if !alive {
                break;
            }
            let running = cx.update(|cx| this.update(cx, |v, _| v.sw_running).unwrap_or(false));
            executor
                .timer(Duration::from_millis(if running { 100 } else { 1_000 }))
                .await;
        });

        Self {
            state,
            page: Page::Dashboard,
            adapters_up_only: true,
            sw_running: false,
            sw_started: None,
            sw_accum: Duration::ZERO,
            sw_start_down: 0,
            sw_start_up: 0,
            sw_accum_down: 0,
            sw_accum_up: 0,
            laps: Vec::new(),
            qr_open_key: None,
            _subscriptions: vec![obs],
            _timer_task: timer_task,
        }
    }

    fn sw_snapshot(&self, s: &AppState) -> (Duration, u64, u64) {
        let mut time = self.sw_accum;
        let mut down = self.sw_accum_down;
        let mut up = self.sw_accum_up;
        if self.sw_running {
            if let Some(t) = self.sw_started {
                time += t.elapsed();
            }
            down = down.saturating_add(s.session_down_bytes.saturating_sub(self.sw_start_down));
            up = up.saturating_add(s.session_up_bytes.saturating_sub(self.sw_start_up));
        }
        (time, down, up)
    }

    fn sw_start_pause(&mut self, s: &AppState) {
        if self.sw_running {
            if let Some(t) = self.sw_started.take() {
                self.sw_accum += t.elapsed();
            }
            self.sw_accum_down = self
                .sw_accum_down
                .saturating_add(s.session_down_bytes.saturating_sub(self.sw_start_down));
            self.sw_accum_up = self
                .sw_accum_up
                .saturating_add(s.session_up_bytes.saturating_sub(self.sw_start_up));
            self.sw_running = false;
        } else {
            self.sw_started = Some(Instant::now());
            self.sw_start_down = s.session_down_bytes;
            self.sw_start_up = s.session_up_bytes;
            self.sw_running = true;
        }
    }

    fn sw_reset(&mut self) {
        self.sw_running = false;
        self.sw_started = None;
        self.sw_accum = Duration::ZERO;
        self.sw_start_down = 0;
        self.sw_start_up = 0;
        self.sw_accum_down = 0;
        self.sw_accum_up = 0;
        self.laps.clear();
    }

    fn sw_lap(&mut self, s: &AppState) {
        if self.sw_running || !self.sw_accum.is_zero() {
            let (total_time, total_down, total_up) = self.sw_snapshot(s);
            self.laps.insert(
                0,
                StopwatchLap {
                    total_time,
                    total_down,
                    total_up,
                },
            );
        }
    }

    fn on_nav_clicked(&mut self, target: Page, cx: &mut Context<Self>) {
        self.page = target;
        let state = self.state.clone();
        if matches!(target, Page::WiFi | Page::NetworkInfo | Page::NetworkTools) {
            state.update(cx, |s, _| s.send(UiCommand::RefreshNetworkInfo));
        }
        state.update(cx, |s, _| {
            s.send(UiCommand::SetWatchingProcesses(
                target == Page::ActiveProcess,
            ));
        });
        cx.notify();
    }

    fn set_theme(&self, mode: ThemeMode, window: &mut Window, cx: &mut App) {
        let state = self.state.clone();
        state.update(cx, |s, cx| {
            s.update_settings(cx, |st| st.app_theme = mode);
            apply_theme(s.settings.app_theme, None, cx);
        });
        apply_theme(mode, Some(window), cx);
    }
}

fn format_mbps(bps_bytes: u64) -> String {
    format!("{:.2} Mbps", bps_bytes as f64 * 8.0 / 1_000_000.0)
}

fn format_ms(v: Option<f64>) -> String {
    v.map(|x| format!("{x:.1} ms"))
        .unwrap_or_else(|| "-".to_owned())
}

fn format_duration_hms(d: Duration) -> String {
    let total_ms = d.as_millis();
    let cs = (total_ms % 1_000) / 10;
    let secs = (total_ms / 1_000) % 60;
    let mins = (total_ms / 60_000) % 60;
    let hours = total_ms / 3_600_000;
    if hours > 0 {
        format!("{hours:02}:{mins:02}:{secs:02}.{cs:02}")
    } else {
        format!("{mins:02}:{secs:02}.{cs:02}")
    }
}

impl Render for DashboardView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current(cx);
        let s = self.state.read(cx).clone();
        let lang = s.settings.language;

        let mut nav_sections: Vec<AnyElement> = Vec::new();
        let mut nav_idx = 0usize;
        for (group_id, group_en, pages) in NAV_GROUPS {
            let mut section = div().flex_col().gap_1().child(
                div()
                    .px_3()
                    .pt_2()
                    .pb_1()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.text_muted))
                    .child(t(lang, group_id, group_en)),
            );
            for &target in *pages {
                let idx = nav_idx;
                nav_idx += 1;
                let active = self.page == target;
                let bg = if active { p.card_alt } else { p.sidebar_bg };
                let fg = if active { p.accent } else { p.text };
                section = section.child(
                    div()
                        .id(("nav-item", idx))
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .py(px(6.))
                        .rounded_sm()
                        .bg(rgb(bg))
                        .text_color(rgb(fg))
                        .cursor_pointer()
                        .hover(|st| st.bg(rgb(p.card_alt)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _w, cx| {
                                this.on_nav_clicked(target, cx);
                            }),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .child(target.label(lang)),
                        )
                        .child(if active {
                            div().w(px(3.)).h(px(14.)).bg(rgb(p.accent)).rounded_sm()
                        } else {
                            div().w(px(3.)).h(px(14.))
                        }),
                );
            }
            nav_sections.push(section.into_any_element());
        }

        let sidebar = div()
            .w(px(216.))
            .h_full()
            .flex_col()
            .bg(rgb(p.sidebar_bg))
            .border_r_1()
            .border_color(rgb(p.border))
            .child(
                div()
                    .flex_col()
                    .px_4()
                    .py_4()
                    .border_b_1()
                    .border_color(rgb(p.border))
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.text))
                            .child("Speed Network Watch"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(format!("v{}", env!("CARGO_PKG_VERSION"))),
                    ),
            )
            .child(
                div()
                    .id("sidebar-nav-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .px_2()
                    .py_2()
                    .flex_col()
                    .gap_2()
                    .children(nav_sections),
            )
            .child(
                div()
                    .px_4()
                    .py_3()
                    .border_t_1()
                    .border_color(rgb(p.border))
                    .text_xs()
                    .text_color(rgb(p.text_muted))
                    .child(t(
                        lang,
                        "Lokal saja. Tanpa telemetri.",
                        "Local only. Zero telemetry.",
                    )),
            );

        let live_readout = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .px_3()
            .py(px(4.))
            .rounded_sm()
            .bg(rgb(p.card_bg))
            .border_1()
            .border_color(rgb(p.border))
            .child(
                div()
                    .font_family(NUMERIC_FONT)
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.download))
                    .child(format!(
                        "↓ {}",
                        format_speed(
                            s.tick.download_bps,
                            s.settings.widget.speed_unit,
                            s.settings.widget.decimals
                        )
                    )),
            )
            .child(
                div()
                    .font_family(NUMERIC_FONT)
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.upload))
                    .child(format!(
                        "↑ {}",
                        format_speed(
                            s.tick.upload_bps,
                            s.settings.widget.speed_unit,
                            s.settings.widget.decimals
                        )
                    )),
            );

        let theme_label = match s.settings.app_theme {
            ThemeMode::Dark => t(lang, "Gelap", "Dark"),
            ThemeMode::Light => t(lang, "Terang", "Light"),
            ThemeMode::System => t(lang, "Sistem", "System"),
        };

        let header = div()
            .flex()
            .flex_row()
            .justify_between()
            .items_center()
            .gap_4()
            .px_6()
            .py_3()
            .bg(rgb(p.sidebar_bg))
            .border_b_1()
            .border_color(rgb(p.border))
            .child(
                div()
                    .flex_col()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.text))
                            .child(self.page.label(lang)),
                    )
                    .child(div().text_xs().text_color(rgb(p.text_muted)).child(
                        if s.tick.selected_summary.is_empty() {
                            s.tick.mode_label.clone()
                        } else {
                            format!("{} ({})", s.tick.selected_summary, s.tick.mode_label)
                        },
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(live_readout)
                    .child(
                        Button::new("toggle-widget-btn")
                            .outline()
                            .compact()
                            .label(t(lang, "Widget", "Widget"))
                            .on_click(cx.listener(|this, _ev: &ClickEvent, _w, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, _| s.send(UiCommand::ToggleWidgetWindow));
                            })),
                    )
                    .child(
                        Button::new("cycle-theme-btn")
                            .ghost()
                            .compact()
                            .label(theme_label)
                            .on_click(cx.listener(|this, _ev: &ClickEvent, window, cx| {
                                let next = match this.state.read(cx).settings.app_theme {
                                    ThemeMode::Dark => ThemeMode::Light,
                                    ThemeMode::Light => ThemeMode::System,
                                    ThemeMode::System => ThemeMode::Dark,
                                };
                                this.set_theme(next, window, cx);
                            })),
                    ),
            );

        let mut body_col = div().flex_col().gap_4();
        if let Some(banner) = &s.banner {
            let tag = match banner.kind {
                BannerKind::Info => p.tag_info,
                BannerKind::Warning => p.tag_warn,
                BannerKind::Error => p.tag_err,
            };
            body_col = body_col.child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_2()
                    .rounded_sm()
                    .bg(rgb(tag.bg))
                    .border_1()
                    .border_color(rgb(tag.fg))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(tag.fg))
                            .child(banner.text.clone()),
                    )
                    .child(
                        Button::new("dismiss-banner")
                            .ghost()
                            .compact()
                            .label("×")
                            .on_click(cx.listener(|this, _ev: &ClickEvent, _w, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, cx| {
                                    s.banner = None;
                                    cx.notify();
                                });
                            })),
                    ),
            );
        }

        let page_el: AnyElement = match self.page {
            Page::Dashboard => self.render_dashboard(&p, lang, &s, cx).into_any_element(),
            Page::SpeedTest => self.render_speed_test(&p, lang, &s, cx).into_any_element(),
            Page::AdapterConfig => self
                .render_adapter_config(&p, lang, &s, cx)
                .into_any_element(),
            Page::UsageStats => self.render_usage_stats(&p, lang, &s, cx).into_any_element(),
            Page::DataPlan => self.render_data_plan(&p, lang, &s, cx).into_any_element(),
            Page::TestHistory => self
                .render_test_history(&p, lang, &s, cx)
                .into_any_element(),
            Page::WiFi => self.render_wifi(&p, lang, &s, cx).into_any_element(),
            Page::NetworkInfo => self
                .render_network_info(&p, lang, &s, cx)
                .into_any_element(),
            Page::NetworkInterface => self
                .render_network_interfaces(&p, lang, &s, cx)
                .into_any_element(),
            Page::ActiveProcess => self.render_processes(&p, lang, &s).into_any_element(),
            Page::NetworkTools => self
                .render_network_tools(&p, lang, &s, cx)
                .into_any_element(),
            Page::StopWatch => self.render_stopwatch(&p, lang, &s, cx).into_any_element(),
            Page::Settings => self
                .render_settings(&p, lang, &s, window, cx)
                .into_any_element(),
            Page::About => self.render_about(&p, lang, &s, cx).into_any_element(),
        };

        body_col = body_col.child(page_el);

        div()
            .size_full()
            .flex()
            .flex_row()
            .text_color(rgb(p.text))
            .child(sidebar)
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex_col()
                    .bg(rgb(p.background))
                    .child(header)
                    .child(
                        div()
                            .id("dashboard-scroll-body")
                            .flex_1()
                            .overflow_y_scroll()
                            .p_6()
                            .child(body_col),
                    ),
            )
    }
}

impl DashboardView {
    fn render_dashboard(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let unit = s.settings.widget.speed_unit;
        let dec = s.settings.widget.decimals;
        let dl_samples: Vec<u64> = s.download_history.iter().copied().collect();
        let ul_samples: Vec<u64> = s.upload_history.iter().copied().collect();
        let dl_peak = dl_samples.iter().copied().max().unwrap_or(0);
        let ul_peak = ul_samples.iter().copied().max().unwrap_or(0);

        let (today_down, today_up) = s.today_usage();
        let limit = s.settings.data_plan.monthly_limit_bytes;
        let used_month: u64 = s
            .usage_days
            .iter()
            .map(|(_, d, u)| d.saturating_add(*u))
            .sum();
        let quota_pct = if limit > 0 {
            (used_month as f64 / limit as f64) * 100.0
        } else {
            0.0
        };

        let hero = card_shell(p)
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_start()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_6()
                            .child(metric_readout(
                                p,
                                t(lang, "Unduh langsung (↓)", "Live download (↓)"),
                                format_speed(s.tick.download_bps, unit, dec),
                                format!(
                                    "{}: {}",
                                    t(lang, "Sesi", "Session"),
                                    format_bytes_iec(s.session_down_bytes)
                                ),
                                p.download,
                            ))
                            .child(metric_readout(
                                p,
                                t(lang, "Unggah langsung (↑)", "Live upload (↑)"),
                                format_speed(s.tick.upload_bps, unit, dec),
                                format!(
                                    "{}: {}",
                                    t(lang, "Sesi", "Session"),
                                    format_bytes_iec(s.session_up_bytes)
                                ),
                                p.upload,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .when(s.tick.fell_back, |d| {
                                d.child(badge(text(lang, StrKey::FallbackBadge), p.tag_warn))
                            })
                            .child(badge(s.tick.mode_label.clone(), p.tag_info))
                            .child(
                                Button::new("refresh-adapters-dash")
                                    .outline()
                                    .compact()
                                    .label(text(lang, StrKey::Refresh))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| s.send(UiCommand::RefreshNetworkInfo));
                                    })),
                            )
                            .child(
                                Button::new("open-speedtest-dash")
                                    .primary()
                                    .compact()
                                    .label(t(lang, "Jalankan Tes Kecepatan", "Run Speed Test"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.on_nav_clicked(Page::SpeedTest, cx);
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(t(
                                lang,
                                "Trafik unduh, 60 sampel terakhir",
                                "Download throughput, last 60 samples",
                            ))
                            .child(div().font_family(NUMERIC_FONT).child(format!(
                                "{}: {}",
                                t(lang, "Puncak", "Peak"),
                                format_speed(dl_peak, unit, dec)
                            ))),
                    )
                    .child(sparkline(p, &dl_samples, p.download, 76.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(t(
                                lang,
                                "Trafik unggah, 60 sampel terakhir",
                                "Upload throughput, last 60 samples",
                            ))
                            .child(div().font_family(NUMERIC_FONT).child(format!(
                                "{}: {}",
                                t(lang, "Puncak", "Peak"),
                                format_speed(ul_peak, unit, dec)
                            ))),
                    )
                    .child(sparkline(p, &ul_samples, p.upload, 52.0)),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .text_xs()
                    .text_color(rgb(p.text_muted))
                    .child(format!(
                        "{}: {}",
                        t(lang, "Adapter dipantau", "Monitored adapter"),
                        s.tick.selected_summary
                    ))
                    .child(div().font_family(NUMERIC_FONT).child(format!(
                        "{} {} ({} UP)",
                        s.adapters.len(),
                        t(lang, "antarmuka", "interfaces"),
                        s.adapters.iter().filter(|a| a.is_up).count()
                    ))),
            );

        let ping_card = div()
            .flex_1()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .child(
                        div().flex_1().child(compact_metric_cell(
                            p,
                            text(lang, StrKey::Ping),
                            format_ms(s.ping_result.as_ref().and_then(|r| r.avg_ms)),
                            s.ping_result
                                .as_ref()
                                .map(|r| r.target.clone())
                                .unwrap_or_else(|| {
                                    t(lang, "Belum diuji", "Not measured yet").to_owned()
                                }),
                        )),
                    )
                    .child(
                        div().flex_1().child(compact_metric_cell(
                            p,
                            text(lang, StrKey::PacketLoss),
                            s.ping_result
                                .as_ref()
                                .map(|r| format!("{:.1}%", r.loss_percent))
                                .unwrap_or_else(|| "-".to_owned()),
                            s.ping_result
                                .as_ref()
                                .map(|r| format!("{}/{}", r.received, r.sent))
                                .unwrap_or_else(|| {
                                    t(lang, "Uji di Alat Jaringan", "Run in Network Tools")
                                        .to_owned()
                                }),
                        )),
                    ),
            )
            .child(
                card_shell(p)
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                        lang,
                        "Ping ICMP native memakai IP Helper tanpa jendela konsol.",
                        "Native ICMP ping uses IP Helper with no console window.",
                    )))
                    .child(
                        Button::new("open-tools-dash")
                            .outline()
                            .compact()
                            .label(text(lang, StrKey::NavNetworkTools))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.on_nav_clicked(Page::NetworkTools, cx);
                            })),
                    ),
            );

        let quota_card = card_shell(p)
            .flex_1()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(text(lang, StrKey::NavDataPlan)),
                    )
                    .child(
                        div()
                            .font_family(NUMERIC_FONT)
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(format!("{quota_pct:.1}%")),
                    ),
            )
            .child(progress_bar(
                p.card_alt,
                if quota_pct >= 90.0 {
                    p.danger
                } else {
                    p.accent
                },
                quota_pct,
            ))
            .child(kv_row(
                p,
                t(lang, "Terlacak / batas", "Tracked / limit"),
                format!(
                    "{} / {}",
                    format_bytes_iec(used_month),
                    if limit == 0 {
                        t(lang, "Tanpa batas", "Unlimited").to_owned()
                    } else {
                        format_bytes_iec(limit)
                    }
                ),
            ))
            .child(kv_row(
                p,
                t(lang, "Hari ini (↓ / ↑)", "Today (↓ / ↑)"),
                format!(
                    "{} / {}",
                    format_bytes_iec(today_down),
                    format_bytes_iec(today_up)
                ),
            ));

        div()
            .flex_col()
            .gap_4()
            .child(hero)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_4()
                    .items_start()
                    .child(ping_card)
                    .child(quota_card),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(p.text_muted))
                    .child(t(
                        lang,
                        "Tidak ada iklan, langganan, berbagi bandwidth, atau OpenSSL eksternal. TLS memakai Windows Schannel.",
                        "No ads, subscriptions, bandwidth sharing, or external OpenSSL DLLs. TLS uses Windows Schannel.",
                    )),
            )
    }

    fn render_speed_test(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pr = &s.speedtest_progress;
        let unit = s.settings.widget.speed_unit;
        let dec = s.settings.widget.decimals;
        let live_speed = pr.current_bps.max(pr.average_bps);

        let dl_display = match pr.phase {
            SpeedTestPhase::Download => format_mbps(pr.average_bps.max(pr.current_bps)),
            SpeedTestPhase::Done => s
                .last_result
                .as_ref()
                .map(|r| format_mbps(r.download_bps))
                .unwrap_or_else(|| "-".to_owned()),
            _ => s
                .last_result
                .as_ref()
                .map(|r| format_mbps(r.download_bps))
                .unwrap_or_else(|| "-".to_owned()),
        };
        let ul_display = match pr.phase {
            SpeedTestPhase::Upload => format_mbps(pr.average_bps.max(pr.current_bps)),
            SpeedTestPhase::Done => s
                .last_result
                .as_ref()
                .map(|r| format_mbps(r.upload_bps))
                .unwrap_or_else(|| "-".to_owned()),
            _ => s
                .last_result
                .as_ref()
                .map(|r| format_mbps(r.upload_bps))
                .unwrap_or_else(|| "-".to_owned()),
        };

        let status_tag = if pr.phase == SpeedTestPhase::Failed {
            p.tag_err
        } else if s.speedtest_running {
            p.tag_info
        } else if pr.phase == SpeedTestPhase::Done {
            p.tag_ok
        } else {
            p.tag_neutral
        };

        let action_buttons = div()
            .flex()
            .flex_row()
            .gap_3()
            .items_center()
            .child(
                Button::new("speedtest-start")
                    .primary()
                    .label(if s.speedtest_running {
                        t(lang, "Sedang menguji...", "Testing...")
                    } else {
                        t(lang, "Mulai Tes Kecepatan", "Start Speed Test")
                    })
                    .disabled(s.speedtest_running)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let st = this.state.clone();
                        st.update(cx, |s, _| {
                            s.speedtest_error = None;
                            s.send(UiCommand::StartSpeedTest);
                        });
                    })),
            )
            .child(
                Button::new("speedtest-cancel")
                    .danger()
                    .label(text(lang, StrKey::Cancel))
                    .disabled(!s.speedtest_running)
                    .on_click(cx.listener(|this, _, _, cx| {
                        let st = this.state.clone();
                        st.update(cx, |s, _| s.send(UiCommand::CancelSpeedTest));
                    })),
            );

        let error_el = s.speedtest_error.clone().map(|e| {
            div()
                .p_3()
                .rounded_sm()
                .bg(rgb(p.tag_err.bg))
                .border_1()
                .border_color(rgb(p.tag_err.fg))
                .text_sm()
                .text_color(rgb(p.tag_err.fg))
                .child(format!(
                    "{}: {e}",
                    t(lang, "Tes kecepatan gagal", "Speed test failed")
                ))
        });

        let last = s.last_result.as_ref().map(|r| {
            card_shell(p)
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                            lang,
                            "Hasil terakhir",
                            "Latest result",
                        )))
                        .child(badge(r.server_label.clone(), p.tag_neutral)),
                )
                .child(kv_row(
                    p,
                    t(lang, "Waktu mulai", "Started"),
                    r.started_at.clone(),
                ))
                .child(kv_row(
                    p,
                    text(lang, StrKey::Download),
                    format_mbps(r.download_bps),
                ))
                .child(kv_row(
                    p,
                    text(lang, StrKey::Upload),
                    format_mbps(r.upload_bps),
                ))
                .child(kv_row(p, text(lang, StrKey::Ping), format_ms(r.ping_ms)))
                .child(kv_row(
                    p,
                    text(lang, StrKey::Jitter),
                    format_ms(r.jitter_ms),
                ))
                .child(kv_row(
                    p,
                    text(lang, StrKey::PacketLoss),
                    r.packet_loss_pct
                        .map(|x| format!("{x:.1}%"))
                        .unwrap_or_else(|| "-".to_owned()),
                ))
        });

        div()
            .flex_col()
            .gap_4()
            .child(
                card_shell(p)
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_start()
                            .child(section_header(
                                p,
                                text(lang, StrKey::NavSpeedTest),
                                t(
                                    lang,
                                    "Memakai endpoint HTTP publik Cloudflare (bisa diganti lewat SPEED_NETWORK_WATCH_SPEEDTEST_BASE_URL).",
                                    "Uses Cloudflare public HTTP endpoints (override via SPEED_NETWORK_WATCH_SPEEDTEST_BASE_URL).",
                                ),
                            ))
                            .child(badge(pr.phase.label(lang), status_tag)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_6()
                            .py_2()
                            .border_y_1()
                            .border_color(rgb(p.border))
                            .child(div().flex_1().child(metric_readout(
                                p,
                                text(lang, StrKey::Download),
                                dl_display,
                                if pr.phase == SpeedTestPhase::Download {
                                    format_speed(pr.current_bps, unit, dec)
                                } else {
                                    t(lang, "Steady-state", "Steady-state").to_owned()
                                },
                                p.download,
                            )))
                            .child(div().flex_1().child(metric_readout(
                                p,
                                text(lang, StrKey::Upload),
                                ul_display,
                                if pr.phase == SpeedTestPhase::Upload {
                                    format_speed(pr.current_bps, unit, dec)
                                } else {
                                    t(lang, "Steady-state", "Steady-state").to_owned()
                                },
                                p.upload,
                            )))
                            .child(div().flex_1().child(metric_readout(
                                p,
                                text(lang, StrKey::Ping),
                                format_ms(pr.ping_ms.or_else(|| {
                                    s.last_result.as_ref().and_then(|r| r.ping_ms)
                                })),
                                format!(
                                    "Jitter {}",
                                    format_ms(pr.jitter_ms.or_else(|| {
                                        s.last_result.as_ref().and_then(|r| r.jitter_ms)
                                    }))
                                ),
                                p.text,
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(action_buttons)
                            .child(
                                div()
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .child(format!(
                                        "{}: {}  |  {}: {}  |  {}: {:.1}s",
                                        t(lang, "Live", "Live"),
                                        format_speed(live_speed, unit, dec),
                                        t(lang, "Data", "Data"),
                                        format_bytes_iec(pr.bytes_transferred),
                                        t(lang, "Waktu", "Elapsed"),
                                        pr.elapsed_ms as f64 / 1000.0
                                    )),
                            ),
                    ),
            )
            .children(error_el)
            .children(last)
    }

    fn render_adapter_config(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let current_mode = s.settings.monitoring.mode;
        let up_only = self.adapters_up_only;

        let visible: Vec<_> = s.adapters.iter().filter(|a| !up_only || a.is_up).collect();

        let controls = card_shell(p)
            .flex_col()
            .gap_3()
            .child(section_header(
                p,
                text(lang, StrKey::NavAdapterConfig),
                t(
                    lang,
                    "Auto memilih antarmuka rute default dan mengecualikan VPN/virtual agar trafik tidak terhitung ganda.",
                    "Auto selects the default-route interface and excludes VPN/virtual adapters to prevent double-counting.",
                ),
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("mode-auto")
                            .outline()
                            .compact()
                            .label("Auto")
                            .when(current_mode == AdapterMode::Auto, |b| b.primary())
                            .on_click(cx.listener(|this, _, _, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, cx| {
                                    s.update_settings(cx, |st| st.monitoring.mode = AdapterMode::Auto)
                                });
                            })),
                    )
                    .child(
                        Button::new("mode-manual")
                            .outline()
                            .compact()
                            .label("Manual")
                            .when(current_mode == AdapterMode::Manual, |b| b.primary())
                            .on_click(cx.listener(|this, _, _, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, cx| {
                                    s.update_settings(cx, |st| {
                                        st.monitoring.mode = AdapterMode::Manual
                                    })
                                });
                            })),
                    )
                    .child(
                        Button::new("mode-all")
                            .outline()
                            .compact()
                            .label("All")
                            .when(current_mode == AdapterMode::All, |b| b.primary())
                            .on_click(cx.listener(|this, _, _, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, cx| {
                                    s.update_settings(cx, |st| st.monitoring.mode = AdapterMode::All)
                                });
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .ml_4()
                            .child(
                                Switch::new("exclude-vpn")
                                    .checked(s.settings.monitoring.exclude_vpn)
                                    .on_change(cx.listener(|this, val: &bool, _, cx| {
                                        let v = *val;
                                        let st = this.state.clone();
                                        st.update(cx, |s, cx| {
                                            s.update_settings(cx, |st| {
                                                st.monitoring.exclude_vpn = v
                                            })
                                        });
                                    })),
                            )
                            .child(div().text_sm().child(t(lang, "Kecualikan VPN", "Exclude VPN"))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                Switch::new("exclude-virtual")
                                    .checked(s.settings.monitoring.exclude_virtual)
                                    .on_change(cx.listener(|this, val: &bool, _, cx| {
                                        let v = *val;
                                        let st = this.state.clone();
                                        st.update(cx, |s, cx| {
                                            s.update_settings(cx, |st| {
                                                st.monitoring.exclude_virtual = v
                                            })
                                        });
                                    })),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .child(t(lang, "Kecualikan Virtual", "Exclude Virtual")),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("filter-up")
                            .outline()
                            .compact()
                            .label(t(lang, "Aktif saja (UP)", "Active only (UP)"))
                            .when(up_only, |b| b.primary())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.adapters_up_only = true;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("filter-all")
                            .outline()
                            .compact()
                            .label(t(lang, "Tampilkan semua", "Show all"))
                            .when(!up_only, |b| b.primary())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.adapters_up_only = false;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .ml_2()
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(format!(
                                "{}/{} {}",
                                visible.len(),
                                s.adapters.len(),
                                t(lang, "antarmuka", "interfaces")
                            )),
                    ),
            );

        let rows: Vec<AnyElement> = visible
            .iter()
            .enumerate()
            .map(|(idx, a)| {
                let id_for_select = a.id.clone();
                let mac_for_copy = a.mac.clone();
                let status_tag = if a.is_up {
                    badge("UP", p.tag_ok)
                } else {
                    badge("DOWN", p.tag_err)
                };
                div()
                    .id(("adapter-row", idx))
                    .flex_col()
                    .gap_1()
                    .py_3()
                    .border_b_1()
                    .border_color(rgb(if a.is_selected { p.accent } else { p.border }))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(format!("[{}] {}", a.index, a.name)),
                                    )
                                    .child(status_tag)
                                    .child(badge(a.kind_label.clone(), p.tag_neutral))
                                    .when(a.is_default_route, |d| {
                                        d.child(badge(
                                            t(lang, "Rute Default", "Default Route"),
                                            p.tag_info,
                                        ))
                                    })
                                    .when(a.is_selected, |d| {
                                        d.child(badge(
                                            t(lang, "Dipantau", "Monitored"),
                                            p.tag_ok,
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .child(
                                        Button::new(("copy-mac", idx))
                                            .ghost()
                                            .compact()
                                            .label(t(lang, "Salin MAC", "Copy MAC"))
                                            .on_click(move |_ev: &ClickEvent, _w: &mut Window, cx: &mut App| {
                                                cx.write_to_clipboard(ClipboardItem::new_string(
                                                    mac_for_copy.clone(),
                                                ));
                                            }),
                                    )
                                    .child(
                                        Button::new(("select-nic", idx))
                                            .outline()
                                            .compact()
                                            .label(t(lang, "Pantau Manual", "Monitor Manually"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                let id = id_for_select.clone();
                                                let st = this.state.clone();
                                                st.update(cx, |s, cx| {
                                                    s.update_settings(cx, |st| {
                                                        st.monitoring.mode = AdapterMode::Manual;
                                                        st.monitoring.manual_adapter_id =
                                                            Some(id.clone());
                                                    })
                                                });
                                            })),
                                    ),
                            ),
                    )
                    .child(div().text_xs().text_color(rgb(p.text_muted)).child(
                        if a.description.is_empty() {
                            a.kind_label.clone()
                        } else {
                            a.description.clone()
                        },
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_4()
                            .text_xs()
                            .font_family(NUMERIC_FONT)
                            .text_color(rgb(p.text_muted))
                            .child(format!("Link: {} Mbps", a.link_mbps))
                            .child(format!("RX: {}", format_bytes_iec(a.rx_bytes)))
                            .child(format!("TX: {}", format_bytes_iec(a.tx_bytes)))
                            .child(format!("MAC: {}", a.mac))
                            .child(format!("GUID: {}", &a.id[..a.id.len().min(8)])),
                    )
                    .into_any_element()
            })
            .collect();

        div().flex_col().gap_4().child(controls).child(
            card_shell(p)
                .flex_col()
                .when(rows.is_empty(), |d| {
                    d.child(div().text_sm().text_color(rgb(p.text_muted)).child(
                        if s.adapters.is_empty() {
                            t(
                                lang,
                                "Menunggu snapshot GetIfTable2 dari Windows...",
                                "Waiting for Windows GetIfTable2 snapshot...",
                            )
                        } else {
                            t(
                                lang,
                                "Tidak ada adapter aktif (UP). Klik Tampilkan semua.",
                                "No active (UP) adapters. Click Show all.",
                            )
                        },
                    ))
                })
                .children(rows),
        )
    }

    fn render_network_interfaces(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let up_count = s.adapters.iter().filter(|a| a.is_up).count();
        let default_count = s.adapters.iter().filter(|a| a.is_default_route).count();
        let up_only = self.adapters_up_only;
        let visible: Vec<_> = s.adapters.iter().filter(|a| !up_only || a.is_up).collect();

        let rows: Vec<AnyElement> = visible
            .iter()
            .enumerate()
            .map(|(idx, a)| {
                div()
                    .id(("if-table-row", idx))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .py(px(6.))
                    .border_b_1()
                    .border_color(rgb(p.border))
                    .text_xs()
                    .child(
                        div()
                            .w(px(40.))
                            .font_family(NUMERIC_FONT)
                            .text_color(rgb(p.text_muted))
                            .child(a.index.to_string()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .font_weight(if a.is_selected {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(rgb(if a.is_selected { p.accent } else { p.text }))
                            .child(a.name.clone()),
                    )
                    .child(div().w(px(56.)).child(if a.is_up {
                        badge("UP", p.tag_ok)
                    } else {
                        badge("DOWN", p.tag_err)
                    }))
                    .child(
                        div()
                            .w(px(90.))
                            .text_color(rgb(p.text_muted))
                            .child(a.kind_label.clone()),
                    )
                    .child(
                        div()
                            .w(px(80.))
                            .font_family(NUMERIC_FONT)
                            .child(format!("{} Mbps", a.link_mbps)),
                    )
                    .child(
                        div()
                            .w(px(92.))
                            .font_family(NUMERIC_FONT)
                            .text_color(rgb(p.download))
                            .child(format_bytes_iec(a.rx_bytes)),
                    )
                    .child(
                        div()
                            .w(px(92.))
                            .font_family(NUMERIC_FONT)
                            .text_color(rgb(p.upload))
                            .child(format_bytes_iec(a.tx_bytes)),
                    )
                    .child(
                        div()
                            .w(px(128.))
                            .font_family(NUMERIC_FONT)
                            .text_color(rgb(p.text_muted))
                            .child(a.mac.clone()),
                    )
                    .into_any_element()
            })
            .collect();

        div()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(section_header(
                        p,
                        text(lang, StrKey::NavNetworkInterface),
                        t(
                            lang,
                            "Ringkasan tabel langsung dari GetIfTable2 (IP Helper API).",
                            "Live interface telemetry table from GetIfTable2 (IP Helper API).",
                        ),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(
                                Button::new("if-filter-up")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Aktif (UP)", "Active (UP)"))
                                    .when(up_only, |b| b.primary())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.adapters_up_only = true;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("if-filter-all")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Semua", "All"))
                                    .when(!up_only, |b| b.primary())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.adapters_up_only = false;
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .child(div().flex_1().child(compact_metric_cell(
                        p,
                        t(lang, "Total terdeteksi", "Total detected"),
                        s.adapters.len().to_string(),
                        t(lang, "NIC Windows", "Windows NICs"),
                    )))
                    .child(div().flex_1().child(compact_metric_cell(
                        p,
                        t(lang, "Status UP", "Operational UP"),
                        up_count.to_string(),
                        t(lang, "Siap dipakai", "Operational"),
                    )))
                    .child(div().flex_1().child(compact_metric_cell(
                        p,
                        t(lang, "Rute default", "Default route"),
                        default_count.to_string(),
                        t(lang, "GetBestInterface", "GetBestInterface"),
                    ))),
            )
            .child(
                card_shell(p)
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .py_2()
                            .border_b_1()
                            .border_color(rgb(p.accent))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.text_muted))
                            .child(div().w(px(40.)).child("Idx"))
                            .child(div().flex_1().child(t(lang, "Nama", "Name")))
                            .child(div().w(px(56.)).child(t(lang, "Status", "Status")))
                            .child(div().w(px(90.)).child(t(lang, "Jenis", "Type")))
                            .child(div().w(px(80.)).child("Link"))
                            .child(div().w(px(92.)).child("RX"))
                            .child(div().w(px(92.)).child("TX"))
                            .child(div().w(px(128.)).child("MAC")),
                    )
                    .when(rows.is_empty(), |d| {
                        d.child(
                            div()
                                .py_4()
                                .text_sm()
                                .text_color(rgb(p.text_muted))
                                .child(t(
                                    lang,
                                    "Tidak ada antarmuka yang cocok dengan filter.",
                                    "No interfaces match the active filter.",
                                )),
                        )
                    })
                    .children(rows),
            )
    }

    fn render_usage_stats(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let max_day = s
            .usage_days
            .iter()
            .map(|(_, d, u)| d.saturating_add(*u))
            .max()
            .unwrap_or(1)
            .max(1);
        let bars: Vec<AnyElement> = s
            .usage_days
            .iter()
            .rev()
            .take(14)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|(date, down, up)| {
                let total = down.saturating_add(*up);
                let ratio = (total as f64 / max_day as f64).clamp(0.0, 1.0);
                let bar_h = (4.0 + ratio * 110.0) as f32;
                let label = date.get(5..).unwrap_or(date.as_str()).to_owned();
                div()
                    .flex_col()
                    .flex_1()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_xs()
                            .font_family(NUMERIC_FONT)
                            .text_color(rgb(p.text_muted))
                            .child(format!("{:.0}M", total as f64 / (1024.0 * 1024.0))),
                    )
                    .child(div().w(px(18.)).h(px(bar_h)).bg(rgb(p.accent)).rounded_sm())
                    .child(div().text_xs().text_color(rgb(p.text_muted)).child(label))
                    .into_any_element()
            })
            .collect();

        div()
            .flex_col()
            .gap_4()
            .child(section_header(
                p,
                text(lang, StrKey::NavUsageStats),
                t(
                    lang,
                    "Dihitung lokal dari selisih counter NIC (GetIfTable2). Tidak ada data dikirim ke luar.",
                    "Computed locally from NIC counter deltas (GetIfTable2). Nothing is uploaded.",
                ),
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .child(div().flex_1().child(compact_metric_cell(
                        p,
                        t(lang, "Sesi unduh (↓)", "Session download (↓)"),
                        format_bytes_iec(s.session_down_bytes),
                        t(lang, "Sejak dibuka", "Since launch"),
                    )))
                    .child(div().flex_1().child(compact_metric_cell(
                        p,
                        t(lang, "Sesi unggah (↑)", "Session upload (↑)"),
                        format_bytes_iec(s.session_up_bytes),
                        t(lang, "Sejak dibuka", "Since launch"),
                    )))
                    .child(div().flex_1().child(compact_metric_cell(
                        p,
                        t(lang, "Total unduh tersimpan", "Stored download"),
                        format_bytes_iec(s.usage_total_down),
                        t(lang, "Riwayat lokal", "Local history"),
                    )))
                    .child(div().flex_1().child(compact_metric_cell(
                        p,
                        t(lang, "Total unggah tersimpan", "Stored upload"),
                        format_bytes_iec(s.usage_total_up),
                        t(lang, "Riwayat lokal", "Local history"),
                    ))),
            )
            .child(
                card_shell(p)
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(t(
                                                lang,
                                                "Volume harian, 14 hari terakhir tercatat",
                                                "Daily volume, last 14 recorded days",
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_family(NUMERIC_FONT)
                                            .text_color(rgb(p.text_muted))
                                            .child(format!(
                                                "{}: {}",
                                                t(lang, "Puncak", "Peak"),
                                                format_bytes_iec(max_day)
                                            )),
                                    ),
                            )
                            .child(
                                Button::new("clear-usage")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Hapus Riwayat", "Clear History"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| {
                                            s.send(UiCommand::ClearUsageHistory)
                                        });
                                    })),
                            ),
                    )
                    .child(if bars.is_empty() {
                        div()
                            .py_4()
                            .text_sm()
                            .text_color(rgb(p.text_muted))
                            .child(t(
                                lang,
                                "Belum ada riwayat harian. Biarkan aplikasi berjalan agar trafik mulai tercatat.",
                                "No daily usage yet. Leave Speed Network Watch running to record NIC counter deltas.",
                            ))
                            .into_any_element()
                    } else {
                        div()
                            .flex()
                            .flex_row()
                            .items_end()
                            .justify_between()
                            .gap_2()
                            .pt_4()
                            .h(px(170.))
                            .children(bars)
                            .into_any_element()
                    }),
            )
    }

    fn render_data_plan(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let dp = &s.settings.data_plan;
        let limit_presets = [
            (0u64, t(lang, "Tanpa batas", "Unlimited")),
            (100_000_000_000u64, "100 GB"),
            (250_000_000_000u64, "250 GB"),
            (500_000_000_000u64, "500 GB"),
            (1_000_000_000_000u64, "1 TB"),
        ];
        let presets: Vec<AnyElement> = limit_presets
            .iter()
            .enumerate()
            .map(|(idx, (bytes, label))| {
                let b = *bytes;
                let active = dp.monthly_limit_bytes == b;
                div()
                    .child(
                        Button::new(("dp-preset", idx))
                            .outline()
                            .compact()
                            .label(*label)
                            .when(active, |x| x.primary())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, cx| {
                                    s.update_settings(cx, |st| st.data_plan.monthly_limit_bytes = b)
                                });
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let used_month: u64 = s
            .usage_days
            .iter()
            .map(|(_, d, u)| d.saturating_add(*u))
            .sum();
        let pct = if dp.monthly_limit_bytes > 0 {
            used_month as f64 * 100.0 / dp.monthly_limit_bytes as f64
        } else {
            0.0
        };

        div()
            .flex_col()
            .gap_4()
            .child(section_header(
                p,
                text(lang, StrKey::NavDataPlan),
                t(
                    lang,
                    "Semua ambang peringatan (50/75/90/100%) aktif tanpa batasan akun.",
                    "All alert thresholds (50/75/90/100%) are active with no account restrictions.",
                ),
            ))
            .child(
                card_shell(p)
                    .flex_col()
                    .gap_4()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                        lang,
                        "Batas kuota bulanan (desimal GB)",
                        "Monthly limit (decimal GB)",
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .children(presets),
                    )
                    .child(progress_bar(
                        p.card_alt,
                        if pct >= 90.0 { p.danger } else { p.success },
                        pct,
                    ))
                    .child(kv_row(
                        p,
                        t(lang, "Pemakaian terlacak / batas", "Tracked usage / limit"),
                        format!(
                            "{} / {} ({pct:.1}%)",
                            format_bytes_iec(used_month),
                            if dp.monthly_limit_bytes == 0 {
                                t(lang, "Tanpa batas", "Unlimited").to_owned()
                            } else {
                                format_bytes_iec(dp.monthly_limit_bytes)
                            }
                        ),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .items_center()
                            .child(div().text_sm().text_color(rgb(p.text_muted)).child(t(
                                lang,
                                "Tanggal reset siklus:",
                                "Billing cycle start day:",
                            )))
                            .children([1u32, 5, 10, 15, 20, 28].into_iter().map(|day| {
                                let active = dp.billing_day == day;
                                div().child(
                                    Button::new(("billing-day", day as usize))
                                        .outline()
                                        .compact()
                                        .label(day.to_string())
                                        .when(active, |x| x.primary())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let st = this.state.clone();
                                            st.update(cx, |s, cx| {
                                                s.update_settings(cx, |st| {
                                                    st.data_plan.billing_day = day
                                                })
                                            });
                                        })),
                                )
                            })),
                    ),
            )
            .child(
                card_shell(p)
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .child(
                                Switch::new("smart-alerts")
                                    .checked(dp.smart_alerts)
                                    .on_change(cx.listener(|this, val: &bool, _, cx| {
                                        let v = *val;
                                        let st = this.state.clone();
                                        st.update(cx, |s, cx| {
                                            s.update_settings(cx, |st| {
                                                st.data_plan.smart_alerts = v
                                            })
                                        });
                                    })),
                            )
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                                lang,
                                "Peringatan ambang sekali per siklus",
                                "Threshold alerts (fire once per cycle)",
                            ))),
                    )
                    .child(
                        div().flex().flex_row().gap_2().children(
                            dp.thresholds_percent
                                .iter()
                                .map(|t_pct| div().child(badge(format!("{t_pct}%"), p.tag_info))),
                        ),
                    )
                    .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                        lang,
                        "Ambang kustom juga bisa diubah langsung di settings.json.",
                        "Custom thresholds can also be edited directly in settings.json.",
                    ))),
            )
    }

    fn render_test_history(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let rows: Vec<AnyElement> = s
            .test_history
            .iter()
            .take(50)
            .enumerate()
            .map(|(idx, r)| {
                div()
                    .id(("hist-row", idx))
                    .flex_col()
                    .gap_1()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(p.border))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .child(
                                div()
                                    .font_family(NUMERIC_FONT)
                                    .text_sm()
                                    .text_color(rgb(p.text))
                                    .child(format!(
                                        "↓ {}   ↑ {}",
                                        format_mbps(r.download_bps),
                                        format_mbps(r.upload_bps)
                                    )),
                            )
                            .child(
                                div()
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .child(r.started_at.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_family(NUMERIC_FONT)
                            .text_color(rgb(p.text_muted))
                            .child(format!(
                                "{}  |  {}  |  Ping {}  |  Jitter {}  |  Loss {}%",
                                r.server_label,
                                format_duration_hms(Duration::from_millis(r.duration_ms)),
                                format_ms(r.ping_ms),
                                format_ms(r.jitter_ms),
                                r.packet_loss_pct
                                    .map(|x| format!("{x:.1}"))
                                    .unwrap_or_else(|| "-".to_owned()),
                            )),
                    )
                    .into_any_element()
            })
            .collect();

        div()
            .flex_col()
            .gap_4()
            .child(section_header(
                p,
                text(lang, StrKey::NavTestHistory),
                t(
                    lang,
                    "Riwayat tersimpan lokal di direktori konfigurasi (maks. 200 entri).",
                    "Stored locally in your config directory (up to 200 entries).",
                ),
            ))
            .child(
                card_shell(p)
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(p.text_muted))
                                    .child(format!(
                                        "{} {}",
                                        s.test_history.len(),
                                        t(lang, "entri", "entries")
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .child(
                                        Button::new("export-report")
                                            .outline()
                                            .compact()
                                            .label(text(lang, StrKey::Export))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let st = this.state.clone();
                                                st.update(cx, |s, _| {
                                                    s.send(UiCommand::ExportReport)
                                                });
                                            })),
                                    )
                                    .child(
                                        Button::new("clear-test-history")
                                            .danger()
                                            .compact()
                                            .label(t(lang, "Hapus Riwayat", "Clear History"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let st = this.state.clone();
                                                st.update(cx, |s, _| {
                                                    s.send(UiCommand::ClearTestHistory)
                                                });
                                            })),
                                    ),
                            ),
                    )
                    .when(rows.is_empty(), |d| {
                        d.child(
                            div()
                                .py_4()
                                .text_sm()
                                .text_color(rgb(p.text_muted))
                                .child(t(
                                    lang,
                                    "Belum ada tes kecepatan selesai. Buka menu Tes Kecepatan untuk mulai.",
                                    "No completed speed tests yet. Open Speed Test to run one.",
                                )),
                        )
                    })
                    .children(rows),
            )
    }

    fn render_wifi(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut cards = Vec::new();
        for (idx, w) in s.wifi.iter().enumerate() {
            let qr_key = format!("{}-{}", w.description, idx);
            let qr_open = self.qr_open_key.as_deref() == Some(qr_key.as_str());
            let qr_toggle = {
                let key = qr_key.clone();
                cx.listener(move |this: &mut Self, _ev: &ClickEvent, _w, cx| {
                    this.qr_open_key = if this.qr_open_key.as_deref() == Some(key.as_str()) {
                        None
                    } else {
                        Some(key.clone())
                    };
                    cx.notify();
                })
            };
            let bssid_copy = w.bssid.clone();

            let mut card = card_shell(p)
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(w.ssid.clone()),
                        )
                        .child(if w.is_connected {
                            badge(
                                format!(
                                    "{} {}%",
                                    t(lang, "Sinyal", "Signal"),
                                    w.signal_quality_pct.unwrap_or(0)
                                ),
                                p.tag_ok,
                            )
                        } else {
                            badge(t(lang, "Terputus", "Disconnected"), p.tag_neutral)
                        }),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(p.text_muted))
                        .child(w.description.clone()),
                );
            if w.is_connected {
                card = card
                    .child(progress_bar(
                        p.card_alt,
                        p.success,
                        f64::from(w.signal_quality_pct.unwrap_or(0)),
                    ))
                    .child(kv_row(
                        p,
                        t(lang, "Profil", "Profile"),
                        w.profile_name.clone(),
                    ))
                    .child(kv_row(
                        p,
                        t(lang, "Standar Wi-Fi", "Wi-Fi standard"),
                        w.phy_standard.clone(),
                    ))
                    .child(kv_row(
                        p,
                        "Link RX / TX",
                        format!("{:.0} / {:.0} Mbps", w.rx_rate_mbps, w.tx_rate_mbps),
                    ))
                    .child(kv_row(p, "BSSID", w.bssid.clone()))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .pt_1()
                            .child(
                                Button::new(("wifi-qr", idx))
                                    .outline()
                                    .compact()
                                    .label(if qr_open {
                                        t(lang, "Tutup QR SSID", "Hide SSID QR")
                                    } else {
                                        t(lang, "Tampilkan QR SSID", "Show SSID QR")
                                    })
                                    .on_click(qr_toggle),
                            )
                            .child(
                                Button::new(("copy-bssid", idx))
                                    .ghost()
                                    .compact()
                                    .label(t(lang, "Salin BSSID", "Copy BSSID"))
                                    .on_click(
                                        move |_ev: &ClickEvent, _w: &mut Window, cx: &mut App| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                bssid_copy.clone(),
                                            ));
                                        },
                                    ),
                            ),
                    );
            }
            cards.push(card);
            if qr_open {
                cards.push(
                    card_shell(p)
                        .flex_col()
                        .items_center()
                        .gap_2()
                        .child(qr_matrix(&w.qr_payload, 4.0))
                        .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                            lang,
                            "QR hanya berisi SSID (tanpa kata sandi).",
                            "SSID-only QR (no Wi-Fi password is read or embedded).",
                        ))),
                );
            }
        }

        div()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(section_header(
                        p,
                        text(lang, StrKey::NavWiFi),
                        t(
                            lang,
                            "Diambil langsung dari WLAN AutoConfig (wlanapi.dll) tanpa pop-up konsol.",
                            "Queried directly from WLAN AutoConfig (wlanapi.dll) with no console popups.",
                        ),
                    ))
                    .child(
                        Button::new("refresh-wifi")
                            .primary()
                            .compact()
                            .label(text(lang, StrKey::Refresh))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, _| s.send(UiCommand::RefreshNetworkInfo));
                            })),
                    ),
            )
            .when(cards.is_empty(), |d| {
                d.child(card_shell(p).child(div().text_sm().text_color(rgb(p.text_muted)).child(
                    s.wifi_note.clone().unwrap_or_else(|| {
                        t(
                            lang,
                            "Tidak ada adapter Wi-Fi terdeteksi atau layanan WLAN tidak aktif. Klik Segarkan.",
                            "No Wi-Fi adapter detected or WLAN service is stopped. Click Refresh.",
                        )
                        .to_owned()
                    }),
                )))
            })
            .children(cards)
    }

    fn render_network_info(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let info_card = match &s.network_info {
            Some(ni) => {
                let dns_joined = if ni.dns_servers.is_empty() {
                    "-".to_owned()
                } else {
                    ni.dns_servers.join(", ")
                };
                let rows: Vec<(&str, String)> = vec![
                    (t(lang, "Nama Host", "Hostname"), ni.hostname.clone()),
                    ("OS", ni.os_description.clone()),
                    (
                        t(lang, "Adapter utama", "Primary adapter"),
                        ni.primary_adapter.clone().unwrap_or_else(|| "-".to_owned()),
                    ),
                    (
                        t(lang, "IPv4 lokal", "Local IPv4"),
                        ni.local_ipv4.clone().unwrap_or_else(|| "-".to_owned()),
                    ),
                    (
                        t(lang, "IPv6 lokal", "Local IPv6"),
                        ni.local_ipv6.clone().unwrap_or_else(|| "-".to_owned()),
                    ),
                    (
                        "Default Gateway",
                        ni.default_gateway.clone().unwrap_or_else(|| "-".to_owned()),
                    ),
                    ("DNS Servers", dns_joined),
                ];
                let copy_all_payload = rows
                    .iter()
                    .map(|(k, v)| format!("{k}: {v}"))
                    .collect::<Vec<_>>()
                    .join("\n");

                let row_els: Vec<AnyElement> = rows
                    .into_iter()
                    .enumerate()
                    .map(|(idx, (k, v))| {
                        let v_copy = v.clone();
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .gap_4()
                            .py_2()
                            .border_b_1()
                            .border_color(rgb(p.border))
                            .child(
                                div()
                                    .w(px(160.))
                                    .text_sm()
                                    .text_color(rgb(p.text_muted))
                                    .child(k.to_owned()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .font_family(NUMERIC_FONT)
                                    .text_sm()
                                    .text_color(rgb(p.text))
                                    .child(v),
                            )
                            .child(
                                Button::new(("copy-ni", idx))
                                    .ghost()
                                    .compact()
                                    .label(text(lang, StrKey::Copy))
                                    .on_click(
                                        move |_ev: &ClickEvent, _w: &mut Window, cx: &mut App| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                v_copy.clone(),
                                            ));
                                        },
                                    ),
                            )
                            .into_any_element()
                    })
                    .collect();

                card_shell(p).flex_col().gap_2().children(row_els).child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .pt_2()
                        .child(
                            Button::new("copy-all-netinfo")
                                .outline()
                                .compact()
                                .label(text(lang, StrKey::CopyAll))
                                .on_click(
                                    move |_ev: &ClickEvent, _w: &mut Window, cx: &mut App| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            copy_all_payload.clone(),
                                        ));
                                    },
                                ),
                        )
                        .child(
                            Button::new("refresh-netinfo")
                                .primary()
                                .compact()
                                .label(text(lang, StrKey::Refresh))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let st = this.state.clone();
                                    st.update(cx, |s, _| s.send(UiCommand::RefreshNetworkInfo));
                                })),
                        ),
                )
            }
            None => card_shell(p).child(div().text_sm().text_color(rgb(p.text_muted)).child(t(
                lang,
                "Memuat konfigurasi jaringan lokal dari Windows...",
                "Loading local network configuration from Windows...",
            ))),
        };

        div()
            .flex_col()
            .gap_4()
            .child(section_header(
                p,
                text(lang, StrKey::NavNetworkInfo),
                t(
                    lang,
                    "Dibaca lokal dari kernel Windows tanpa mengirim paket jaringan keluar.",
                    "Read locally from the Windows kernel with zero outbound packets.",
                ),
            ))
            .child(info_card)
    }

    fn render_processes(&self, p: &Palette, lang: Language, s: &AppState) -> impl IntoElement {
        let (total_mem, used_mem) = s.process_mem;
        let mem_pct = if total_mem > 0 {
            used_mem as f64 * 100.0 / total_mem as f64
        } else {
            0.0
        };

        let rows: Vec<AnyElement> = s
            .processes
            .iter()
            .take(30)
            .enumerate()
            .map(|(idx, pr)| {
                div()
                    .id(("proc-row", idx))
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .py(px(5.))
                    .border_b_1()
                    .border_color(rgb(p.border))
                    .child(
                        div()
                            .w(px(72.))
                            .font_family(NUMERIC_FONT)
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(pr.pid.to_string()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .text_color(rgb(p.text))
                            .child(pr.name.clone()),
                    )
                    .child(
                        div()
                            .w(px(110.))
                            .font_family(NUMERIC_FONT)
                            .text_xs()
                            .text_color(rgb(p.text))
                            .child(format_bytes_iec(pr.memory_bytes)),
                    )
                    .child(
                        div()
                            .w(px(80.))
                            .font_family(NUMERIC_FONT)
                            .text_xs()
                            .text_color(rgb(p.text))
                            .child(format!("{:.1}%", pr.cpu_percent)),
                    )
                    .into_any_element()
            })
            .collect();

        div()
            .flex_col()
            .gap_4()
            .child(section_header(
                p,
                text(lang, StrKey::NavActiveProcess),
                t(
                    lang,
                    "Daftar proses aktif diurutkan berdasarkan pemakaian memori tertinggi.",
                    "Active processes sorted by highest resident memory.",
                ),
            ))
            .child(
                div()
                    .p_3()
                    .rounded_sm()
                    .bg(rgb(p.tag_warn.bg))
                    .border_1()
                    .border_color(rgb(p.tag_warn.fg))
                    .text_xs()
                    .text_color(rgb(p.tag_warn.fg))
                    .child(t(
                        lang,
                        "Catatan Windows: bandwidth per proses (B/s) membutuhkan ETW dengan hak Administrator. Halaman ini menampilkan RAM dan CPU nyata dari sysinfo tanpa mengarang angka jaringan.",
                        "Windows limitation: per-process B/s requires ETW kernel tracing with Administrator rights. This view displays real RAM and CPU from sysinfo without fabricating per-app bandwidth.",
                    )),
            )
            .child(
                card_shell(p)
                    .flex_col()
                    .gap_2()
                    .child(kv_row(
                        p,
                        t(lang, "Memori terpakai / total", "Memory used / total"),
                        format!(
                            "{} / {} ({mem_pct:.1}%)",
                            format_bytes_iec(used_mem),
                            format_bytes_iec(total_mem)
                        ),
                    ))
                    .child(progress_bar(p.card_alt, p.accent, mem_pct)),
            )
            .child(
                card_shell(p)
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .py_2()
                            .border_b_1()
                            .border_color(rgb(p.accent))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.text_muted))
                            .child(div().w(px(72.)).child("PID"))
                            .child(div().flex_1().child(t(lang, "Nama Proses", "Process Name")))
                            .child(div().w(px(110.)).child(t(lang, "Memori", "Memory")))
                            .child(div().w(px(80.)).child("CPU %")),
                    )
                    .when(rows.is_empty(), |d| {
                        d.child(
                            div()
                                .py_4()
                                .text_sm()
                                .text_color(rgb(p.text_muted))
                                .child(t(
                                    lang,
                                    "Membaca snapshot proses dari sysinfo...",
                                    "Reading process snapshot from sysinfo...",
                                )),
                        )
                    })
                    .children(rows),
            )
    }

    fn render_network_tools(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let gateway_ip = s
            .network_info
            .as_ref()
            .and_then(|n| n.default_gateway.clone())
            .unwrap_or_else(|| "192.168.1.1".to_owned());
        let gateway_label = if s
            .network_info
            .as_ref()
            .and_then(|n| n.default_gateway.as_ref())
            .is_some()
        {
            t(lang, "Gateway Terdeteksi", "Detected Gateway")
        } else {
            t(lang, "Gateway Umum", "Common Gateway")
        };
        let targets: Vec<(String, &str)> = vec![
            ("1.1.1.1".to_owned(), "Cloudflare DNS"),
            ("8.8.8.8".to_owned(), "Google DNS"),
            ("9.9.9.9".to_owned(), "Quad9 DNS"),
            (gateway_ip, gateway_label),
        ];
        let target_buttons: Vec<AnyElement> = targets
            .into_iter()
            .enumerate()
            .map(|(idx, (ip, label))| {
                let active = s.ping_target == ip;
                let btn_label = format!("{label} ({ip})");
                let ip_run = ip.clone();
                div()
                    .child(
                        Button::new(("ping-target", idx))
                            .outline()
                            .compact()
                            .label(btn_label)
                            .when(active, |b| b.primary())
                            .disabled(s.ping_running)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let st = this.state.clone();
                                let t_ip = ip_run.clone();
                                st.update(cx, |s, _| {
                                    s.ping_target = t_ip.clone();
                                    s.ping_running = true;
                                    s.send(UiCommand::RunPing(t_ip));
                                });
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let ping_detail = match &s.ping_result {
            Some(r) => {
                let mut col = card_shell(p)
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(format!("ICMP Ping: {}", r.target)),
                            )
                            .child(badge(
                                format!(
                                    "{}/{} {}",
                                    r.received,
                                    r.sent,
                                    t(lang, "balasan", "replies")
                                ),
                                if r.received == r.sent && r.sent > 0 {
                                    p.tag_ok
                                } else {
                                    p.tag_warn
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_3()
                            .child(div().flex_1().child(compact_metric_cell(
                                p,
                                "Min",
                                format_ms(r.min_ms),
                                "RTT",
                            )))
                            .child(div().flex_1().child(compact_metric_cell(
                                p,
                                "Avg",
                                format_ms(r.avg_ms),
                                "RTT",
                            )))
                            .child(div().flex_1().child(compact_metric_cell(
                                p,
                                "Max",
                                format_ms(r.max_ms),
                                "RTT",
                            )))
                            .child(div().flex_1().child(compact_metric_cell(
                                p,
                                text(lang, StrKey::Jitter),
                                format_ms(r.jitter_ms),
                                format!("Loss {:.1}%", r.loss_percent),
                            ))),
                    )
                    .when_some(r.error.clone(), |d, err| {
                        d.child(div().text_sm().text_color(rgb(p.danger)).child(err))
                    });

                if !r.samples_ms.is_empty() {
                    let bars: Vec<f64> = r.samples_ms.clone();
                    let max = bars.iter().cloned().fold(1.0f64, f64::max);
                    let chart = bars.iter().fold(
                        div().flex().flex_row().items_end().gap_2().h(px(48.)),
                        |acc, v| {
                            let h = ((v / max) * 40.0 + 4.0) as f32;
                            acc.child(div().w(px(28.)).h(px(h)).bg(rgb(p.accent)).rounded_sm())
                        },
                    );
                    col = col.child(chart);
                }
                col
            }
            None => card_shell(p).child(
                div()
                    .text_sm()
                    .text_color(rgb(p.text_muted))
                    .child(t(
                        lang,
                        "Pilih target untuk menjalankan ping ICMP native (IcmpSendEcho2, tanpa admin dan tanpa cmd.exe).",
                        "Pick a target to run native ICMP ping (IcmpSendEcho2, no admin, no cmd.exe).",
                    )),
            ),
        };

        let ping_btn_label = if s.ping_running {
            t(lang, "Sedang mem-ping...", "Pinging...").to_owned()
        } else {
            format!("Ping {}", s.ping_target)
        };

        div()
            .flex_col()
            .gap_4()
            .child(section_header(
                p,
                text(lang, StrKey::NavNetworkTools),
                t(
                    lang,
                    "Ping ICMP native via IP Helper API dan penilaian kesiapan layanan berbasis data nyata.",
                    "Native ICMP ping via IP Helper API and readiness estimates based on measured data.",
                ),
            ))
            .child(
                card_shell(p)
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .children(target_buttons),
                    )
                    .child(
                        Button::new("run-ping-btn")
                            .primary()
                            .compact()
                            .label(ping_btn_label)
                            .disabled(s.ping_running)
                            .on_click(cx.listener(|this, _, _, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, _| {
                                    s.ping_running = true;
                                    let target = s.ping_target.clone();
                                    s.send(UiCommand::RunPing(target));
                                });
                            })),
                    ),
            )
            .child(ping_detail)
            .child(quality_card(p, lang, s))
    }

    fn render_stopwatch(
        &mut self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (elapsed, dl_bytes, ul_bytes) = self.sw_snapshot(s);
        let running = self.sw_running;
        let lap_rows: Vec<AnyElement> = self
            .laps
            .iter()
            .enumerate()
            .take(20)
            .map(|(i, lap)| {
                let prev = self.laps.get(i + 1).copied().unwrap_or(StopwatchLap {
                    total_time: Duration::ZERO,
                    total_down: 0,
                    total_up: 0,
                });
                let split_t = lap.total_time.saturating_sub(prev.total_time);
                let split_dl = lap.total_down.saturating_sub(prev.total_down);
                let split_ul = lap.total_up.saturating_sub(prev.total_up);
                div()
                    .id(("lap-row", i))
                    .flex()
                    .flex_row()
                    .justify_between()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(p.border))
                    .child(
                        div()
                            .w(px(72.))
                            .text_sm()
                            .child(format!("Lap {}", self.laps.len() - i)),
                    )
                    .child(
                        div()
                            .w(px(110.))
                            .font_family(NUMERIC_FONT)
                            .text_sm()
                            .text_color(rgb(p.accent))
                            .child(format_duration_hms(split_t)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .font_family(NUMERIC_FONT)
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(format!(
                                "↓ {}  ↑ {}",
                                format_bytes_iec(split_dl),
                                format_bytes_iec(split_ul)
                            )),
                    )
                    .child(
                        div()
                            .w(px(110.))
                            .font_family(NUMERIC_FONT)
                            .text_sm()
                            .text_color(rgb(p.text_muted))
                            .child(format_duration_hms(lap.total_time)),
                    )
                    .into_any_element()
            })
            .collect();

        div()
            .flex_col()
            .gap_4()
            .child(section_header(
                p,
                text(lang, StrKey::NavStopWatch),
                t(
                    lang,
                    "Ukur durasi dan byte unduh/unggah nyata selama satu sesi pengujian.",
                    "Measure elapsed time and real download/upload bytes during a timed session.",
                ),
            ))
            .child(
                card_shell(p)
                    .flex_col()
                    .items_center()
                    .gap_4()
                    .py_6()
                    .child(
                        div()
                            .font_family(NUMERIC_FONT)
                            .text_3xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.text))
                            .child(format_duration_hms(elapsed)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_6()
                            .font_family(NUMERIC_FONT)
                            .text_sm()
                            .child(
                                div()
                                    .text_color(rgb(p.download))
                                    .child(format!("↓ {}", format_bytes_iec(dl_bytes))),
                            )
                            .child(
                                div()
                                    .text_color(rgb(p.upload))
                                    .child(format!("↑ {}", format_bytes_iec(ul_bytes))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_3()
                            .child(
                                Button::new("sw-toggle")
                                    .primary()
                                    .label(if running {
                                        text(lang, StrKey::Pause)
                                    } else if elapsed.is_zero() {
                                        text(lang, StrKey::Start)
                                    } else {
                                        text(lang, StrKey::Resume)
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let snap = this.state.read(cx).clone();
                                        this.sw_start_pause(&snap);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("sw-lap")
                                    .outline()
                                    .label("Lap")
                                    .disabled(!running && elapsed.is_zero())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let snap = this.state.read(cx).clone();
                                        this.sw_lap(&snap);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("sw-reset")
                                    .danger()
                                    .label(text(lang, StrKey::Reset))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.sw_reset();
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .when(!lap_rows.is_empty(), |d| {
                d.child(card_shell(p).flex_col().children(lap_rows))
            })
    }

    fn render_settings(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let st = &s.settings;
        let _ = window;

        let unit_order = [
            (SpeedUnit::Auto, "Auto"),
            (SpeedUnit::Kbps, "Kbps"),
            (SpeedUnit::Mbps, "Mbps"),
            (SpeedUnit::Gbps, "Gbps"),
            (SpeedUnit::KBps, "KB/s"),
            (SpeedUnit::MBps, "MB/s"),
            (SpeedUnit::GBps, "GB/s"),
        ];
        let unit_buttons: Vec<AnyElement> = unit_order
            .iter()
            .enumerate()
            .map(|(idx, (u, label))| {
                let u_val = *u;
                div()
                    .child(
                        Button::new(("unit-btn", idx))
                            .outline()
                            .compact()
                            .label(*label)
                            .when(st.widget.speed_unit == u_val, |b| b.primary())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let state = this.state.clone();
                                state.update(cx, |s, cx| {
                                    s.update_settings(cx, |st| st.widget.speed_unit = u_val)
                                });
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let layout_buttons: Vec<AnyElement> = [
            (WidgetLayout::TwoRow, "Two Row"),
            (WidgetLayout::OneRow, "One Row"),
            (WidgetLayout::Mini, "Mini"),
        ]
        .iter()
        .enumerate()
        .map(|(idx, (lay, label))| {
            let l = *lay;
            div()
                .child(
                    Button::new(("layout-btn", idx))
                        .outline()
                        .compact()
                        .label(*label)
                        .when(st.widget.layout == l, |b| b.primary())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let state = this.state.clone();
                            state.update(cx, |s, cx| {
                                s.update_settings(cx, |st| st.widget.layout = l)
                            });
                        })),
                )
                .into_any_element()
        })
        .collect();

        let indicator_names = [
            (IndicatorStyle::Arrows, "↓ ↑"),
            (IndicatorStyle::BoldArrows, "⬇ ⬆"),
            (IndicatorStyle::Chevrons, "▾ ▴"),
            (IndicatorStyle::Angles, "‹ ›"),
            (IndicatorStyle::Triangles, "▼ ▲"),
            (IndicatorStyle::Circles, "● ○"),
            (IndicatorStyle::Letters, "D U"),
            (IndicatorStyle::None, t(lang, "Tanpa simbol", "None")),
        ];
        let indicator_buttons: Vec<AnyElement> = indicator_names
            .iter()
            .enumerate()
            .map(|(idx, (ind, label))| {
                let iv = *ind;
                div()
                    .child(
                        Button::new(("ind-btn", idx))
                            .outline()
                            .compact()
                            .label(*label)
                            .when(st.widget.indicator == iv, |b| b.primary())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let state = this.state.clone();
                                state.update(cx, |s, cx| {
                                    s.update_settings(cx, |st| st.widget.indicator = iv)
                                });
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let theme_buttons: Vec<AnyElement> = [
            (ThemeMode::Dark, t(lang, "Gelap", "Dark")),
            (ThemeMode::Light, t(lang, "Terang", "Light")),
            (ThemeMode::System, t(lang, "Sistem", "System")),
        ]
        .iter()
        .enumerate()
        .map(|(idx, (mode, label))| {
            let m = *mode;
            div()
                .child(
                    Button::new(("theme-btn", idx))
                        .outline()
                        .compact()
                        .label(*label)
                        .when(st.app_theme == m, |b| b.primary())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.set_theme(m, window, cx);
                        })),
                )
                .into_any_element()
        })
        .collect();

        let refresh_buttons: Vec<AnyElement> = [500u32, 1_000, 2_000]
            .iter()
            .enumerate()
            .map(|(idx, ms)| {
                let m = *ms;
                div()
                    .child(
                        Button::new(("refresh-btn", idx))
                            .outline()
                            .compact()
                            .label(format!("{m} ms"))
                            .when(st.widget.refresh_interval_ms == m, |b| b.primary())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let state = this.state.clone();
                                state.update(cx, |s, cx| {
                                    s.update_settings(cx, |st| st.widget.refresh_interval_ms = m)
                                });
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let decimals_buttons: Vec<AnyElement> = [0u8, 1, 2, 3]
            .iter()
            .enumerate()
            .map(|(idx, dec)| {
                let d = *dec;
                div()
                    .child(
                        Button::new(("dec-btn", idx))
                            .outline()
                            .compact()
                            .label(d.to_string())
                            .when(st.widget.decimals == d, |b| b.primary())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let state = this.state.clone();
                                state.update(cx, |s, cx| {
                                    s.update_settings(cx, |st| st.widget.decimals = d)
                                });
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let font_size_buttons: Vec<AnyElement> = [9u16, 10, 11, 12, 14]
            .iter()
            .enumerate()
            .map(|(idx, pt)| {
                let f = *pt;
                div()
                    .child(
                        Button::new(("fs-btn", idx))
                            .outline()
                            .compact()
                            .label(format!("{f} pt"))
                            .when(st.widget.font_size_pt == f, |b| b.primary())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let state = this.state.clone();
                                state.update(cx, |s, cx| {
                                    s.update_settings(cx, |st| st.widget.font_size_pt = f)
                                });
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        div()
            .flex_col()
            .gap_4()
            .child(section_header(
                p,
                text(lang, StrKey::NavSettings),
                t(
                    lang,
                    "Tersimpan atomik ke settings.json dengan cadangan .bak otomatis.",
                    "Saved atomically to settings.json with automatic .bak backup.",
                ),
            ))
            .child(
                card_shell(p)
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t(lang, "Tampilan & Startup", "Appearance & Startup")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(160.))
                                    .text_sm()
                                    .text_color(rgb(p.text_muted))
                                    .child(t(lang, "Tema", "Theme")),
                            )
                            .children(theme_buttons),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(160.))
                                    .text_sm()
                                    .text_color(rgb(p.text_muted))
                                    .child(t(lang, "Bahasa", "Language")),
                            )
                            .child(
                                Button::new("lang-id")
                                    .outline()
                                    .compact()
                                    .label("Indonesia")
                                    .when(st.language == Language::Id, |b| b.primary())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let state = this.state.clone();
                                        state.update(cx, |s, cx| {
                                            s.update_settings(cx, |st| st.language = Language::Id)
                                        });
                                    })),
                            )
                            .child(
                                Button::new("lang-en")
                                    .outline()
                                    .compact()
                                    .label("English")
                                    .when(st.language == Language::En, |b| b.primary())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let state = this.state.clone();
                                        state.update(cx, |s, cx| {
                                            s.update_settings(cx, |st| st.language = Language::En)
                                        });
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .py_1()
                            .child(
                                Switch::new("autostart-switch")
                                    .checked(st.launch_on_startup)
                                    .on_change(cx.listener(|this, val: &bool, _, cx| {
                                        let v = *val;
                                        let state = this.state.clone();
                                        state.update(cx, |s, cx| {
                                            s.update_settings(cx, |st| st.launch_on_startup = v)
                                        });
                                    })),
                            )
                            .child(div().text_sm().child(t(
                                lang,
                                "Jalankan saat Windows startup (HKCU Run, tanpa admin)",
                                "Launch on Windows startup (HKCU Run, no admin)",
                            ))),
                    ),
            )
            .child(
                card_shell(p)
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t(lang, "Widget Melayang", "Floating Widget")),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(160.))
                                    .text_sm()
                                    .text_color(rgb(p.text_muted))
                                    .child("Layout"),
                            )
                            .children(layout_buttons),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(160.))
                                    .text_sm()
                                    .text_color(rgb(p.text_muted))
                                    .child(t(lang, "Satuan", "Speed unit")),
                            )
                            .children(unit_buttons),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(160.))
                                    .text_sm()
                                    .text_color(rgb(p.text_muted))
                                    .child(t(lang, "Desimal", "Decimals")),
                            )
                            .children(decimals_buttons),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(160.))
                                    .text_sm()
                                    .text_color(rgb(p.text_muted))
                                    .child(t(lang, "Ukuran teks", "Font size")),
                            )
                            .children(font_size_buttons),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(160.))
                                    .text_sm()
                                    .text_color(rgb(p.text_muted))
                                    .child(t(lang, "Indikator", "Indicator")),
                            )
                            .children(indicator_buttons),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(160.))
                                    .text_sm()
                                    .text_color(rgb(p.text_muted))
                                    .child(t(lang, "Interval segarkan", "Refresh interval")),
                            )
                            .children(refresh_buttons),
                    )
                    .children([
                        switch_row("set-on-launch", t(lang, "Tampilkan saat dibuka", "Show widget on launch"), st.widget.show_on_launch, "show_on_launch", cx),
                        switch_row("set-always-on-top", t(lang, "Selalu di atas", "Always on top"), st.widget.always_on_top, "always_on_top", cx),
                        switch_row("set-lock-pos", t(lang, "Kunci posisi widget", "Lock widget position"), st.widget.lock_position, "lock_position", cx),
                        switch_row("set-download-first", t(lang, "Download di baris pertama", "Download first"), st.widget.download_first, "download_first", cx),
                        switch_row("set-show-units", t(lang, "Tampilkan satuan kecepatan", "Show unit labels"), st.widget.show_units, "show_units", cx),
                        switch_row("set-font-bold", t(lang, "Tebalkan angka", "Bold numbers"), st.widget.font_bold, "font_bold", cx),
                        switch_row("set-sparkline", t(lang, "Tampilkan grafik mini di widget", "Show mini sparkline in widget"), st.widget.sparkline, "sparkline", cx),
                        switch_row("set-transparent", t(lang, "Latar semi-transparan", "Semi-transparent background"), st.widget.colors.transparent_background, "transparent_background", cx),
                    ])
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .py_1()
                            .child(
                                Switch::new("mini-combined")
                                    .checked(matches!(st.widget.mini_value, MiniValue::Combined))
                                    .on_change(cx.listener(|this, val: &bool, _, cx| {
                                        let v = *val;
                                        let state = this.state.clone();
                                        state.update(cx, |s, cx| {
                                            s.update_settings(cx, |st| {
                                                st.widget.mini_value = if v {
                                                    MiniValue::Combined
                                                } else {
                                                    MiniValue::Download
                                                }
                                            })
                                        });
                                    })),
                            )
                            .child(div().text_sm().child(t(
                                lang,
                                "Mode Mini menampilkan gabungan (↓+↑)",
                                "Mini mode shows combined speed (↓+↑)",
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .pt_2()
                            .child(
                                Button::new("toggle-widget-settings")
                                    .primary()
                                    .compact()
                                    .label(t(lang, "Buka/Tutup Widget", "Toggle Widget"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| s.send(UiCommand::ToggleWidgetWindow));
                                    })),
                            )
                            .child(
                                Button::new("reset-widget-settings")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Reset Widget", "Reset Widget"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let state = this.state.clone();
                                        state.update(cx, |s, cx| {
                                            s.update_settings(cx, |st| st.reset_widget_settings())
                                        });
                                    })),
                            )
                            .child(
                                Button::new("reset-monitor-settings")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Reset Monitoring", "Reset Monitoring"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let state = this.state.clone();
                                        state.update(cx, |s, cx| {
                                            s.update_settings(cx, |st| {
                                                st.reset_section(SettingsSection::Monitoring)
                                            })
                                        });
                                    })),
                            ),
                    ),
            )
            .child(
                card_shell(p)
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t(
                                lang,
                                "Data, Log & Laporan Crash",
                                "Data, Logs & Crash Reports",
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(t(
                                lang,
                                "Log harian (maks. 14 berkas) dan laporan crash diredaksi otomatis di perangkat lokal. Tidak ada laporan dikirim diam-diam.",
                                "Daily logs (max 14 files) and crash reports are redacted locally. Nothing is ever sent automatically.",
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("open-config-dir")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Folder Konfigurasi", "Config Folder"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| s.send(UiCommand::OpenConfigFolder));
                                    })),
                            )
                            .child(
                                Button::new("open-logs-dir")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Folder Log", "Logs Folder"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| s.send(UiCommand::OpenLogsFolder));
                                    })),
                            )
                            .child(
                                Button::new("open-crashes-dir")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Folder Crash", "Crash Reports"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| s.send(UiCommand::OpenCrashesFolder));
                                    })),
                            )
                            .child(
                                Button::new("export-settings-report")
                                    .outline()
                                    .compact()
                                    .label(text(lang, StrKey::Export))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| s.send(UiCommand::ExportReport));
                                    })),
                            ),
                    ),
            )
    }

    fn render_about(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let url = "https://github.com/primahagantha/speed-network-watch".to_owned();
        let crash_section = s.last_crash.as_ref().map(|crash| {
            let excerpt_copy = crash.excerpt.clone();
            card_shell(p)
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.warning))
                                .child(t(
                                    lang,
                                    "Laporan crash lokal tersedia",
                                    "Local crash report detected",
                                )),
                        )
                        .child(badge(crash.file_name.clone(), p.tag_warn)),
                )
                .child(
                    div()
                        .p_3()
                        .rounded_sm()
                        .bg(rgb(p.card_alt))
                        .font_family(NUMERIC_FONT)
                        .text_xs()
                        .text_color(rgb(p.text))
                        .child(crash.excerpt.clone()),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("report-crash-github")
                                .primary()
                                .compact()
                                .label(t(lang, "Buka Issue GitHub", "Report on GitHub"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let st = this.state.clone();
                                    st.update(cx, |s, _| s.send(UiCommand::ReportCrashToGitHub));
                                })),
                        )
                        .child(
                            Button::new("copy-crash-report")
                                .outline()
                                .compact()
                                .label(t(lang, "Salin Laporan", "Copy Report"))
                                .on_click(
                                    move |_ev: &ClickEvent, _w: &mut Window, cx: &mut App| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            excerpt_copy.clone(),
                                        ));
                                    },
                                ),
                        )
                        .child(
                            Button::new("clear-crash-reports")
                                .danger()
                                .compact()
                                .label(t(lang, "Hapus Laporan", "Clear Reports"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let st = this.state.clone();
                                    st.update(cx, |s, _| s.send(UiCommand::ClearCrashReports));
                                })),
                        ),
                )
        });

        div()
            .flex_col()
            .gap_4()
            .child(section_header(
                p,
                text(lang, StrKey::NavAbout),
                t(
                    lang,
                    "Aplikasi desktop native Rust + GPUI untuk pemantauan kecepatan jaringan Windows.",
                    "Native Rust + GPUI desktop app for Windows network speed monitoring.",
                ),
            ))
            .child(
                card_shell(p)
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.text))
                            .child(format!("Speed Network Watch v{}", env!("CARGO_PKG_VERSION"))),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(p.text_muted))
                            .child(text(lang, StrKey::AppTagline)),
                    )
                    .child(
                        div()
                            .font_family(NUMERIC_FONT)
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(url.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("open-repo-url")
                                    .primary()
                                    .compact()
                                    .label(t(lang, "Buka GitHub", "Open GitHub"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| s.send(UiCommand::OpenRepoUrl));
                                    })),
                            )
                            .child(
                                Button::new("copy-repo-url")
                                    .outline()
                                    .compact()
                                    .label(text(lang, StrKey::Copy))
                                    .on_click(move |_ev: &ClickEvent, _w: &mut Window, cx: &mut App| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            url.clone(),
                                        ));
                                    }),
                            )
                            .child(
                                Button::new("report-bug-github")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Laporkan Bug", "Report Bug"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| {
                                            s.send(UiCommand::ReportCrashToGitHub)
                                        });
                                    })),
                            ),
                    ),
            )
            .children(crash_section)
            .child(
                card_shell(p)
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t(lang, "Arsitektur & Privasi", "Architecture & Privacy")),
                    )
                    .child(bullet(
                        p,
                        t(
                            lang,
                            "Satu binary native Rust + GPUI tanpa WebView2, Electron, runtime .NET terbundel, atau DLL OpenSSL.",
                            "Single native Rust + GPUI executable with no WebView2, Electron, bundled .NET runtime, or OpenSSL DLLs.",
                        ),
                    ))
                    .child(bullet(
                        p,
                        t(
                            lang,
                            "Seluruh fitur (layout widget, interval 500ms, ambang kuota kustom) aktif tanpa langganan.",
                            "Every feature (widget layouts, 500ms refresh, custom quota thresholds) is active without subscriptions.",
                        ),
                    ))
                    .child(bullet(
                        p,
                        t(
                            lang,
                            "Laporan error/crash tidak pernah dikirim otomatis. Pengguna memilih sendiri untuk membuka formulir Issue GitHub.",
                            "Error and crash reports are never sent automatically. You explicitly choose whether to open a GitHub issue form.",
                        ),
                    )),
            )
    }
}

fn switch_row(
    id: &'static str,
    label: &str,
    checked: bool,
    field: &'static str,
    cx: &mut Context<DashboardView>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .py_1()
        .child(Switch::new(id).checked(checked).on_change(cx.listener(
            move |this, val: &bool, _, cx| {
                let v = *val;
                let state = this.state.clone();
                state.update(cx, |s, cx| {
                    s.update_settings(cx, |st| match field {
                        "show_on_launch" => st.widget.show_on_launch = v,
                        "always_on_top" => st.widget.always_on_top = v,
                        "lock_position" => st.widget.lock_position = v,
                        "download_first" => st.widget.download_first = v,
                        "show_units" => st.widget.show_units = v,
                        "font_bold" => st.widget.font_bold = v,
                        "sparkline" => st.widget.sparkline = v,
                        "transparent_background" => st.widget.colors.transparent_background = v,
                        _ => {}
                    })
                });
            },
        )))
        .child(div().text_sm().child(label.to_owned()))
}

fn bullet(p: &Palette, text: &str) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .gap_2()
        .items_start()
        .child(div().text_color(rgb(p.accent)).child("-"))
        .child(
            div()
                .flex_1()
                .text_sm()
                .text_color(rgb(p.text_muted))
                .child(text.to_owned()),
        )
}

fn service_label(lang: Language, kind: ServiceKind) -> &'static str {
    match kind {
        ServiceKind::Streaming4k => "Streaming 4K",
        ServiceKind::Gaming => t(lang, "Gim daring", "Online Gaming"),
        ServiceKind::VideoCall => t(lang, "Panggilan video", "Video Call"),
    }
}

fn rating_label_and_colors(
    lang: Language,
    r: Rating,
    p: &Palette,
) -> (&'static str, crate::theme::TagColors) {
    match r {
        Rating::Excellent => (t(lang, "Sangat baik", "Excellent"), p.tag_ok),
        Rating::Good => (t(lang, "Baik", "Good"), p.tag_ok),
        Rating::Fair => (t(lang, "Cukup", "Fair"), p.tag_warn),
        Rating::Poor => (t(lang, "Kurang", "Poor"), p.tag_err),
    }
}

fn reason_label(lang: Language, code: ReasonCode) -> &'static str {
    match code {
        ReasonCode::LowBandwidth => t(lang, "Bandwidth rendah", "Low bandwidth"),
        ReasonCode::HighLatency => t(lang, "Latensi tinggi", "High latency"),
        ReasonCode::HighJitter => t(lang, "Jitter tinggi", "High jitter"),
        ReasonCode::PacketLoss => t(lang, "Paket hilang", "Packet loss"),
        ReasonCode::Ok => t(lang, "Normal", "Within threshold"),
    }
}

fn bloat_label(g: BufferbloatGrade) -> &'static str {
    match g {
        BufferbloatGrade::A => "A",
        BufferbloatGrade::B => "B",
        BufferbloatGrade::C => "C",
        BufferbloatGrade::D => "D",
        BufferbloatGrade::F => "F",
    }
}

fn quality_card(p: &Palette, lang: Language, s: &AppState) -> impl IntoElement {
    let Some(ping) = s.ping_result.as_ref().filter(|r| r.received > 0) else {
        return card_shell(p)
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t(lang, "Kesiapan layanan", "Service readiness")),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(p.text_muted))
                    .child(t(
                        lang,
                        "Jalankan ping terlebih dahulu agar estimasi memakai latensi nyata (bukan nilai 0 ms).",
                        "Run a ping first so estimates use measured latency instead of 0 ms.",
                    )),
            )
            .into_any_element();
    };

    let ping_ms = ping.avg_ms.unwrap_or(0.0);
    let jitter_ms = ping.jitter_ms.unwrap_or(0.0);
    let input = QualityInputs {
        ping_ms,
        jitter_ms,
        loss_percent: ping.loss_percent,
        download_mbps: s.tick.download_bps as f64 * 8.0 / 1_000_000.0,
        upload_mbps: s.tick.upload_bps as f64 * 8.0 / 1_000_000.0,
    };
    let verdicts = evaluate_services(input);
    let indicative_bloat =
        bufferbloat_grade(ping_ms.max(1.0), (ping_ms + jitter_ms * 2.0).max(1.0));

    let cards: Vec<AnyElement> = verdicts
        .iter()
        .map(|v| {
            let (rating_text, colors) = rating_label_and_colors(lang, v.rating, p);
            let reasons_text = v
                .reasons
                .iter()
                .map(|c| reason_label(lang, *c))
                .collect::<Vec<_>>()
                .join(", ");
            card_shell(p)
                .flex_1()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(service_label(lang, v.service)),
                        )
                        .child(badge(rating_text, colors)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(p.text_muted))
                        .child(reasons_text),
                )
                .into_any_element()
        })
        .collect();

    div()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.text))
                .child(format!(
                    "{}: {}",
                    t(
                        lang,
                        "Kesiapan indikatif (throughput saat ini + ping terakhir), grade bufferbloat proxy",
                        "Indicative readiness (live throughput + last ping), bufferbloat proxy grade"
                    ),
                    bloat_label(indicative_bloat)
                )),
        )
        .child(div().flex().flex_row().gap_3().children(cards))
        .into_any_element()
}
