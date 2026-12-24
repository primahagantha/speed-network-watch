//! Main dashboard window (`DashboardView`) with all 14 navigation sections from the product spec.
//!
//! Every feature in the audited commercial app is unlocked here by default: no Pro trial banner,
//! no pop-up upgrade dialogs, no promotional ads, no telemetry opt-in dark patterns.

use std::time::{Duration, Instant};

use gpui_kit::base::Disableable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, px, rgb, AnyElement, App, AsyncApp, ClickEvent, Context, Entity, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled,
    Subscription, Window,
};

use speed_network_watch_core::i18n::{text, StrKey};
use speed_network_watch_core::selection::AdapterMode;
use speed_network_watch_core::settings::{
    IndicatorStyle, Language, MiniValue, ThemeMode, WidgetLayout,
};
use speed_network_watch_core::speedtest::SpeedTestPhase;
use speed_network_watch_core::units::{format_bytes_iec, format_speed, SpeedUnit};

use crate::components::{
    badge, card_shell, kv_row, progress_bar, qr_matrix, section_header, sparkline, stat_card,
};
use crate::events::UiCommand;
use crate::state::AppState;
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
    pub const ALL: [Page; 14] = [
        Page::Dashboard,
        Page::SpeedTest,
        Page::AdapterConfig,
        Page::UsageStats,
        Page::DataPlan,
        Page::TestHistory,
        Page::WiFi,
        Page::NetworkInfo,
        Page::NetworkInterface,
        Page::ActiveProcess,
        Page::NetworkTools,
        Page::StopWatch,
        Page::Settings,
        Page::About,
    ];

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

pub struct DashboardView {
    pub state: Entity<AppState>,
    pub page: Page,
    sw_running: bool,
    sw_started: Option<Instant>,
    sw_accum: Duration,
    laps: Vec<Duration>,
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
            sw_running: false,
            sw_started: None,
            sw_accum: Duration::ZERO,
            laps: Vec::new(),
            qr_open_key: None,
            _subscriptions: vec![obs],
            _timer_task: timer_task,
        }
    }

    fn sw_elapsed(&self) -> Duration {
        let mut total = self.sw_accum;
        if self.sw_running {
            if let Some(t) = self.sw_started {
                total += t.elapsed();
            }
        }
        total
    }

    fn sw_start_pause(&mut self) {
        if self.sw_running {
            if let Some(t) = self.sw_started.take() {
                self.sw_accum += t.elapsed();
            }
            self.sw_running = false;
        } else {
            self.sw_started = Some(Instant::now());
            self.sw_running = true;
        }
    }

    fn sw_reset(&mut self) {
        self.sw_running = false;
        self.sw_started = None;
        self.sw_accum = Duration::ZERO;
        self.laps.clear();
    }

    fn sw_lap(&mut self) {
        if self.sw_running || !self.sw_accum.is_zero() {
            self.laps.insert(0, self.sw_elapsed());
        }
    }

    fn on_nav_clicked(&mut self, target: Page, cx: &mut Context<Self>) {
        self.page = target;
        let state = self.state.clone();
        match target {
            Page::WiFi | Page::NetworkInfo => {
                state.update(cx, |s, _| s.send(UiCommand::RefreshNetworkInfo));
            }
            _ => {}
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
        .unwrap_or_else(|| "—".to_owned())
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
        let state_snapshot = self.state.read(cx).clone();
        let lang = state_snapshot.settings.language;

        let nav_items: Vec<AnyElement> = Page::ALL
            .iter()
            .enumerate()
            .map(|(idx, &target)| {
                let active = self.page == target;
                let bg = if active { p.card_alt } else { p.sidebar_bg };
                let fg = if active { p.accent } else { p.text };
                div()
                    .id(("nav-item", idx))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .bg(rgb(bg))
                    .text_color(rgb(fg))
                    .cursor_pointer()
                    .on_mouse_down(
                        gpui_kit::MouseButton::Left,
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
                        div().w(px(3.)).h(px(16.)).bg(rgb(p.accent)).rounded_md()
                    } else {
                        div().w(px(3.)).h(px(16.))
                    })
                    .into_any_element()
            })
            .collect();

        let sidebar = div()
            .w(px(224.))
            .h_full()
            .flex_col()
            .bg(rgb(p.sidebar_bg))
            .border_r_1()
            .border_color(rgb(p.border))
            .p_3()
            .gap_1()
            .child(
                div()
                    .flex_col()
                    .px_2()
                    .py_3()
                    .mb_2()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.accent))
                            .child("Speed Network Watch"),
                    )
                    .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                        lang,
                        "Pemantau Kecepatan Jaringan",
                        "Speed Network Watch",
                    ))),
            )
            .children(nav_items)
            .child(
                div()
                    .mt_auto()
                    .pt_3()
                    .px_2()
                    .border_t_1()
                    .border_color(rgb(p.border))
                    .text_xs()
                    .text_color(rgb(p.text_muted))
                    .child("100% Open Source\nZero Telemetry • Zero Ads"),
            );

        let live_pill = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_4()
            .px_3()
            .py(px(4.))
            .rounded_md()
            .bg(rgb(p.card_bg))
            .border_1()
            .border_color(rgb(p.border))
            .child(
                div()
                    .font_family(NUMERIC_FONT)
                    .text_sm()
                    .text_color(rgb(p.download))
                    .child(format!(
                        "↓ {}",
                        format_speed(
                            state_snapshot.tick.download_bps,
                            state_snapshot.settings.widget.speed_unit,
                            state_snapshot.settings.widget.decimals
                        )
                    )),
            )
            .child(
                div()
                    .font_family(NUMERIC_FONT)
                    .text_sm()
                    .text_color(rgb(p.upload))
                    .child(format!(
                        "↑ {}",
                        format_speed(
                            state_snapshot.tick.upload_bps,
                            state_snapshot.settings.widget.speed_unit,
                            state_snapshot.settings.widget.decimals
                        )
                    )),
            );

        let widget_toggle_label = t(lang, "Widget Melayang", "Floating Widget");
        let theme_label = match state_snapshot.settings.app_theme {
            ThemeMode::Dark => t(lang, "Mode Gelap", "Dark"),
            ThemeMode::Light => t(lang, "Mode Terang", "Light"),
            ThemeMode::System => t(lang, "Sistem", "System"),
        };

        let header = div()
            .flex()
            .flex_row()
            .justify_between()
            .items_center()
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
                    .child(div().text_xs().text_color(rgb(p.text_muted)).child(format!(
                        "{} • {} B/s",
                        state_snapshot.tick.mode_label, state_snapshot.tick.download_bps
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(live_pill)
                    .child(
                        Button::new("toggle-widget-btn")
                            .outline()
                            .compact()
                            .label(widget_toggle_label)
                            .on_click(cx.listener(|this, _ev: &ClickEvent, _w, cx| {
                                let s = this.state.clone();
                                s.update(cx, |s, _| s.send(UiCommand::ToggleWidgetWindow));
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
        if let Some(banner) = &state_snapshot.banner {
            body_col = body_col.child(
                card_shell(&p)
                    .py_2()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(p.success))
                            .child(banner.clone()),
                    )
                    .child(
                        Button::new("dismiss-banner")
                            .ghost()
                            .compact()
                            .label("×")
                            .on_click(cx.listener(|this, _ev: &ClickEvent, _w, cx| {
                                let s = this.state.clone();
                                s.update(cx, |s, cx| {
                                    s.banner = None;
                                    cx.notify();
                                });
                            })),
                    ),
            );
        }

        let page_el: AnyElement = match self.page {
            Page::Dashboard => self
                .render_dashboard(&p, lang, &state_snapshot, cx)
                .into_any_element(),
            Page::SpeedTest => self
                .render_speed_test(&p, lang, &state_snapshot, false, cx)
                .into_any_element(),
            Page::AdapterConfig => self
                .render_adapter_config(&p, lang, &state_snapshot, false, cx)
                .into_any_element(),
            Page::UsageStats => self
                .render_usage_stats(&p, lang, &state_snapshot, cx)
                .into_any_element(),
            Page::DataPlan => self
                .render_data_plan(&p, lang, &state_snapshot, cx)
                .into_any_element(),
            Page::TestHistory => self
                .render_test_history(&p, lang, &state_snapshot, cx)
                .into_any_element(),
            Page::WiFi => self
                .render_wifi(&p, lang, &state_snapshot, cx)
                .into_any_element(),
            Page::NetworkInfo => self
                .render_network_info(&p, lang, &state_snapshot, cx)
                .into_any_element(),
            Page::NetworkInterface => self
                .render_adapter_config(&p, lang, &state_snapshot, true, cx)
                .into_any_element(),
            Page::ActiveProcess => self
                .render_processes(&p, lang, &state_snapshot)
                .into_any_element(),
            Page::NetworkTools => self
                .render_network_tools(&p, lang, &state_snapshot, cx)
                .into_any_element(),
            Page::StopWatch => self.render_stopwatch(&p, lang, cx).into_any_element(),
            Page::Settings => self
                .render_settings(&p, lang, &state_snapshot, window, cx)
                .into_any_element(),
            Page::About => self.render_about(&p, lang, cx).into_any_element(),
        };

        body_col = body_col.child(page_el);

        let main_area = div()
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
            );

        div()
            .size_full()
            .flex()
            .flex_row()
            .text_color(rgb(p.text))
            .child(sidebar)
            .child(main_area)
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

        let cards = div()
            .flex()
            .flex_row()
            .gap_4()
            .child(div().flex_1().child(stat_card(
                p,
                text(lang, StrKey::Download),
                format_speed(s.tick.download_bps, unit, dec),
                format_mbps(s.tick.download_bps),
                p.download,
            )))
            .child(div().flex_1().child(stat_card(
                p,
                text(lang, StrKey::Upload),
                format_speed(s.tick.upload_bps, unit, dec),
                format_mbps(s.tick.upload_bps),
                p.upload,
            )))
            .child(div().flex_1().child(stat_card(
                p,
                text(lang, StrKey::Ping),
                format_ms(s.ping_result.as_ref().and_then(|r| r.avg_ms)),
                t(
                    lang,
                    "Klik Network Tools untuk ping",
                    "Open Network Tools for ping",
                ),
                p.accent,
            )))
            .child(
                div().flex_1().child(stat_card(
                    p,
                    text(lang, StrKey::PacketLoss),
                    s.ping_result
                        .as_ref()
                        .map(|r| format!("{:.1}%", r.loss_percent))
                        .unwrap_or_else(|| "—".to_owned()),
                    t(lang, "Sesi lokal", "Local session"),
                    p.success,
                )),
            );

        let selected_card = card_shell(p)
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child(t(
                        lang,
                        "Adapter yang dipantau",
                        "Monitored adapters",
                    )))
                    .child(badge(s.tick.mode_label.clone(), p.card_alt, p.accent)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(p.text))
                    .child(s.tick.selected_summary.clone()),
            )
            .when(s.tick.fell_back, |d| {
                d.child(badge(text(lang, StrKey::FallbackBadge), 0x422006, 0xFBBF24))
            })
            .child(sparkline(p, &dl_samples, p.download, 72.0))
            .child(sparkline(p, &ul_samples, p.upload, 56.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        Button::new("refresh-adapters-dash")
                            .outline()
                            .compact()
                            .label(text(lang, StrKey::Refresh))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let st = this.state.clone();
                                st.update(cx, |st, _| st.send(UiCommand::RefreshNetworkInfo));
                            })),
                    )
                    .child(
                        Button::new("open-speedtest-dash")
                            .primary()
                            .compact()
                            .label(text(lang, StrKey::NavSpeedTest))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.on_nav_clicked(Page::SpeedTest, cx);
                            })),
                    ),
            );

        let quota_card = card_shell(p)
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
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(text(lang, StrKey::NavDataPlan)),
                    )
                    .child(badge(
                        t(lang, "Semua ambang terbuka", "All thresholds unlocked"),
                        p.card_alt,
                        p.success,
                    )),
            )
            .child(div().text_sm().text_color(rgb(p.text_muted)).child(format!(
                "{} / {} ({:.1}%)",
                format_bytes_iec(used_month),
                if limit == 0 {
                    t(lang, "Tanpa batas", "Unlimited").to_owned()
                } else {
                    format_bytes_iec(limit)
                },
                quota_pct
            )))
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
                t(lang, "Hari ini ↓", "Today ↓"),
                format_bytes_iec(today_down),
            ))
            .child(kv_row(
                p,
                t(lang, "Hari ini ↑", "Today ↑"),
                format_bytes_iec(today_up),
            ))
            .child(kv_row(
                p,
                t(lang, "Ambang aktif (%)", "Active thresholds (%)"),
                s.settings
                    .data_plan
                    .thresholds_percent
                    .iter()
                    .map(|v| v.to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
            ));

        div().flex_col().gap_4()
            .child(cards)
            .child(
                div().flex().flex_row().gap_4()
                    .child(div().flex_1().child(selected_card))
                    .child(div().flex_1().child(quota_card)),
            )
            .child(
                card_shell(p).flex_col().gap_2()
                    .child(div().flex().flex_row().items_center().gap_2()
                        .child(badge(text(lang, StrKey::NoTelemetry), p.card_alt, p.success))
                        .child(badge(text(lang, StrKey::FreeAndOpenSource), p.card_alt, p.accent)))
                    .child(div().text_sm().text_color(rgb(p.text_muted)).child(t(lang,
                        "Tidak ada iklan, tidak ada langganan, tidak ada berbagi bandwidth pihak ketiga (tanpa SDK Infatica), dan tidak ada DLL OpenSSL eksternal (TLS memakai Windows Schannel).",
                        "No ads, no subscriptions, no third-party bandwidth sharing (no Infatica SDK), and no external OpenSSL DLLs (TLS uses Windows Schannel).",
                    ))),
            )
    }

    fn render_speed_test(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pr = &s.speedtest_progress;
        let unit = s.settings.widget.speed_unit;
        let dec = s.settings.widget.decimals;
        let live_speed = pr.current_bps.max(pr.average_bps);

        let action_buttons = div()
            .flex()
            .flex_row()
            .gap_3()
            .items_center()
            .child(
                Button::new("speedtest-start")
                    .primary()
                    .label(if s.speedtest_running {
                        t(lang, "Sedang berjalan...", "Running...")
                    } else {
                        text(lang, StrKey::Start)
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
            card_shell(p).border_color(rgb(p.danger)).child(
                div().text_sm().text_color(rgb(p.danger)).child(format!(
                    "{}: {e}",
                    t(lang, "Kesalahan tes kecepatan", "Speed test error")
                )),
            )
        });

        let last = s.last_result.as_ref().map(|r| {
            card_shell(p).flex_col().gap_2()
                .child(div().flex().flex_row().justify_between()
                    .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child(t(lang, "Hasil tes terakhir", "Latest test result")))
                    .child(badge(r.server_label.clone(), p.card_alt, p.accent)))
                .child(div().flex().flex_row().gap_4()
                    .child(div().flex_1().child(stat_card(p, text(lang, StrKey::Download), format_mbps(r.download_bps), r.started_at.clone(), p.download)))
                    .child(div().flex_1().child(stat_card(p, text(lang, StrKey::Upload), format_mbps(r.upload_bps), t(lang, "Steady-state (tanpa warmup)", "Steady-state (excl. warmup)"), p.upload))))
                .child(kv_row(p, text(lang, StrKey::Ping), format_ms(r.ping_ms)))
                .child(kv_row(p, text(lang, StrKey::Jitter), format_ms(r.jitter_ms)))
                .child(kv_row(p, text(lang, StrKey::PacketLoss), r.packet_loss_pct.map(|x| format!("{x:.1}%")).unwrap_or_else(|| "—".to_owned())))
                .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(lang, "Catatan: memakai endpoint HTTP publik Cloudflare (dapat dioverride dengan SPEED_NETWORK_WATCH_SPEEDTEST_BASE_URL). Aplikasi tidak mengirim telemetri apa pun.", "Note: uses Cloudflare public HTTP endpoints (override with SPEED_NETWORK_WATCH_SPEEDTEST_BASE_URL). App sends zero telemetry.")))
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
                            .items_center()
                            .child(section_header(
                                p,
                                text(lang, StrKey::NavSpeedTest),
                                pr.phase.label(lang),
                            ))
                            .child(badge(
                                pr.phase.label(lang),
                                p.card_alt,
                                if pr.phase == SpeedTestPhase::Failed {
                                    p.danger
                                } else {
                                    p.accent
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_4()
                            .child(div().flex_1().child(stat_card(
                                p,
                                text(lang, StrKey::Download),
                                if pr.phase == SpeedTestPhase::Download
                                    || pr.phase == SpeedTestPhase::Done
                                {
                                    format_mbps(pr.average_bps.max(pr.current_bps))
                                } else {
                                    "—".to_owned()
                                },
                                format_speed(pr.current_bps, unit, dec),
                                p.download,
                            )))
                            .child(div().flex_1().child(stat_card(
                                p,
                                text(lang, StrKey::Upload),
                                if pr.phase == SpeedTestPhase::Upload
                                    || pr.phase == SpeedTestPhase::Done
                                {
                                    format_mbps(pr.average_bps.max(pr.current_bps))
                                } else {
                                    "—".to_owned()
                                },
                                format_speed(pr.current_bps, unit, dec),
                                p.upload,
                            )))
                            .child(div().flex_1().child(stat_card(
                                p,
                                text(lang, StrKey::Ping),
                                format_ms(pr.ping_ms),
                                format!("Jitter {}", format_ms(pr.jitter_ms)),
                                p.accent,
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(format!("Live: {}", format_speed(live_speed, unit, dec)))
                            .child(format!(
                                "Data: {} • Waktu: {:.1}s",
                                format_bytes_iec(pr.bytes_transferred),
                                pr.elapsed_ms as f64 / 1000.0
                            )),
                    )
                    .child(action_buttons),
            )
            .children(error_el)
            .when(!compact && last.is_some(), |d| d.children(last))
    }

    fn render_adapter_config(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        detailed_table: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let current_mode = s.settings.monitoring.mode;
        let mode_bar = card_shell(p).flex_col().gap_3()
            .child(section_header(
                p,
                if detailed_table { text(lang, StrKey::NavNetworkInterface) } else { text(lang, StrKey::NavAdapterConfig) },
                t(lang, "Auto memilih interface rute default dan mengecualikan VPN/virtual agar trafik tidak terhitung ganda.",
                  "Auto selects the default-route interface and excludes VPN/virtual adapters to prevent double-counting."),
            ))
            .child(
                div().flex().flex_row().gap_2()
                    .child(Button::new("mode-auto").outline().label("Auto").when(current_mode == AdapterMode::Auto, |b| b.primary()).on_click(cx.listener(|this, _, _, cx| {
                        let st = this.state.clone();
                        st.update(cx, |s, cx| s.update_settings(cx, |st| st.monitoring.mode = AdapterMode::Auto));
                    })))
                    .child(Button::new("mode-manual").outline().label("Manual").when(current_mode == AdapterMode::Manual, |b| b.primary()).on_click(cx.listener(|this, _, _, cx| {
                        let st = this.state.clone();
                        st.update(cx, |s, cx| s.update_settings(cx, |st| st.monitoring.mode = AdapterMode::Manual));
                    })))
                    .child(Button::new("mode-all").outline().label("All").when(current_mode == AdapterMode::All, |b| b.primary()).on_click(cx.listener(|this, _, _, cx| {
                        let st = this.state.clone();
                        st.update(cx, |s, cx| s.update_settings(cx, |st| st.monitoring.mode = AdapterMode::All));
                    })))
                    .child(
                        div().flex().flex_row().items_center().gap_2().ml_4()
                            .child(Switch::new("exclude-vpn").checked(s.settings.monitoring.exclude_vpn).on_change(cx.listener(|this, val: &bool, _, cx| {
                                let v = *val;
                                let st = this.state.clone();
                                st.update(cx, |s, cx| s.update_settings(cx, |st| st.monitoring.exclude_vpn = v));
                            })))
                            .child(div().text_sm().child(t(lang, "Kecualikan VPN", "Exclude VPN"))),
                    )
                    .child(
                        div().flex().flex_row().items_center().gap_2()
                            .child(Switch::new("exclude-virtual").checked(s.settings.monitoring.exclude_virtual).on_change(cx.listener(|this, val: &bool, _, cx| {
                                let v = *val;
                                let st = this.state.clone();
                                st.update(cx, |s, cx| s.update_settings(cx, |st| st.monitoring.exclude_virtual = v));
                            })))
                            .child(div().text_sm().child(t(lang, "Kecualikan Virtual", "Exclude Virtual"))),
                    ),
            );

        let rows: Vec<AnyElement> = s
            .adapters
            .iter()
            .enumerate()
            .map(|(idx, a)| {
                let id_for_select = a.id.clone();
                let status_badge = if a.is_up {
                    badge("UP", 0x064E3B, 0x6EE7B7)
                } else {
                    badge("DOWN", 0x3F1D24, 0xFDA4AF)
                };
                div()
                    .id(("adapter-row", idx))
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(if a.is_selected {
                        p.card_alt
                    } else {
                        p.background
                    }))
                    .border_1()
                    .border_color(rgb(if a.is_selected { p.accent } else { p.border }))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(format!("[{}] {}", a.index, a.name)),
                                    )
                                    .child(status_badge)
                                    .child(badge(a.kind_label.clone(), p.card_bg, p.text_muted))
                                    .when(a.is_default_route, |d| {
                                        d.child(badge(
                                            t(lang, "Rute Default", "Default Route"),
                                            0x0C4A6E,
                                            0x7DD3FC,
                                        ))
                                    })
                                    .when(a.is_selected, |d| {
                                        d.child(badge(
                                            t(lang, "Dipantau", "Monitored"),
                                            0x065F46,
                                            0xA7F3D0,
                                        ))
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
                                                st.monitoring.manual_adapter_id = Some(id.clone());
                                            })
                                        });
                                    })),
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

        div().flex_col().gap_4().child(mode_bar).child(
            card_shell(p)
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(p.text_muted))
                        .child(format!("{} interfaces", s.adapters.len())),
                )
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
                    .child(div().w(px(18.)).h(px(bar_h)).bg(rgb(p.accent)).rounded_md())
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
                    "Data lokal dari counter NIC — tidak ada telemetri yang dikirim ke luar.",
                    "Local data from NIC counters — no telemetry ever leaves your PC.",
                ),
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_4()
                    .child(div().flex_1().child(stat_card(
                        p,
                        t(lang, "Sesi ↓ (Download)", "Session ↓ (Download)"),
                        format_bytes_iec(s.session_down_bytes),
                        t(lang, "Sejak aplikasi dibuka", "Since app launch"),
                        p.download,
                    )))
                    .child(div().flex_1().child(stat_card(
                        p,
                        t(lang, "Sesi ↑ (Upload)", "Session ↑ (Upload)"),
                        format_bytes_iec(s.session_up_bytes),
                        t(lang, "Sejak aplikasi dibuka", "Since app launch"),
                        p.upload,
                    )))
                    .child(div().flex_1().child(stat_card(
                        p,
                        t(lang, "Total ↓ tersimpan", "Total ↓ stored"),
                        format_bytes_iec(s.usage_total_down),
                        t(lang, "Riwayat lokal", "Local history"),
                        p.accent,
                    )))
                    .child(div().flex_1().child(stat_card(
                        p,
                        t(lang, "Total ↑ tersimpan", "Total ↑ stored"),
                        format_bytes_iec(s.usage_total_up),
                        t(lang, "Riwayat lokal", "Local history"),
                        p.upload,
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
                            .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child(t(
                                lang,
                                "Pemakaian 14 hari terakhir",
                                "Last 14 days usage",
                            )))
                            .child(
                                Button::new("clear-usage")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Bersihkan", "Clear"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| s.send(UiCommand::ClearUsageHistory));
                                    })),
                            ),
                    )
                    .child(if bars.is_empty() {
                        div()
                            .text_sm()
                            .text_color(rgb(p.text_muted))
                            .child(t(
                                lang,
                                "Belum ada riwayat pemakaian harian.",
                                "No daily usage history recorded yet.",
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
        let limit_gib_presets = [
            (0u64, t(lang, "Tanpa Batas", "Unlimited")),
            (100_000_000_000u64, "100 GB"),
            (250_000_000_000u64, "250 GB"),
            (500_000_000_000u64, "500 GB"),
            (1_000_000_000_000u64, "1 TB"),
        ];
        let presets: Vec<AnyElement> = limit_gib_presets
            .iter()
            .enumerate()
            .map(|(idx, (bytes, label))| {
                let b = *bytes;
                let active = dp.monthly_limit_bytes == b;
                let btn = Button::new(("dp-preset", idx))
                    .outline()
                    .label(*label)
                    .when(active, |x| x.primary())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let st = this.state.clone();
                        st.update(cx, |s, cx| {
                            s.update_settings(cx, |st| st.data_plan.monthly_limit_bytes = b)
                        });
                    }));
                div().child(btn).into_any_element()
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

        div().flex_col().gap_4()
            .child(section_header(p, text(lang, StrKey::NavDataPlan), t(lang, "Semua ambang 50/75/90/100% tersedia gratis (di aplikasi berbayar ini dikunci).", "All 50/75/90/100% thresholds are free here (the audited app locks custom thresholds).")))
            .child(
                card_shell(p).flex_col().gap_4()
                    .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child(t(lang, "Kuota bulanan", "Monthly data limit")))
                    .child(div().flex().flex_row().gap_2().children(presets))
                    .child(kv_row(p, t(lang, "Estimasi pemakaian terlacak", "Tracked local usage"), format_bytes_iec(used_month)))
                    .child(progress_bar(p.card_alt, if pct >= 90.0 { p.danger } else { p.success }, pct))
                    .child(div().flex().flex_row().gap_2().items_center()
                        .child(div().text_sm().text_color(rgb(p.text_muted)).child(t(lang, "Tanggal mulai siklus tagihan:", "Billing cycle start day:")))
                        .child(
                            div().flex().flex_row().gap_1().children([1u32, 5, 10, 15, 20, 28].into_iter().map(|day| {
                                let active = dp.billing_day == day;
                                let b = Button::new(("billing-day", day as usize)).outline().compact().label(day.to_string())
                                    .when(active, |x| x.primary())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, cx| s.update_settings(cx, |st| st.data_plan.billing_day = day));
                                    }));
                                div().child(b)
                            }).collect::<Vec<_>>()),
                        )),
            )
            .child(
                card_shell(p).flex_col().gap_3()
                    .child(
                        div().flex().flex_row().items_center().gap_3()
                            .child(Switch::new("smart-alerts").checked(dp.smart_alerts).on_change(cx.listener(|this, val: &bool, _, cx| {
                                let v = *val;
                                let st = this.state.clone();
                                st.update(cx, |s, cx| s.update_settings(cx, |st| st.data_plan.smart_alerts = v));
                            })))
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(lang, "Notifikasi ambang pintar (fire-once per siklus)", "Smart threshold alerts (fire once per cycle)"))),
                    )
                    .child(div().flex().flex_row().gap_2()
                        .children(dp.thresholds_percent.iter().map(|t_pct| div().child(badge(format!("{t_pct}%"), p.card_alt, p.accent)))))
                    .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(lang, "Tambah ambang lainnya tersedia melalui settings.json tanpa langganan Pro apa pun.", "Custom thresholds can also be added directly in settings.json with no Pro subscription."))),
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
                    .child(div().text_xs().text_color(rgb(p.text_muted)).child(format!(
                            "{} {} • Ping {} • Jitter {} • Loss {}%",
                            r.server_label,
                            format_duration_hms(Duration::from_millis(r.duration_ms)),
                            format_ms(r.ping_ms),
                            format_ms(r.jitter_ms),
                            r.packet_loss_pct
                                .map(|x| format!("{x:.1}"))
                                .unwrap_or_else(|| "—".to_owned()),
                        )))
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
                    "Riwayat tersimpan lokal di direktori konfigurasi Anda (maks. 200 entri).",
                    "Saved locally in your config directory (up to 200 entries).",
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
                                    .child(format!("{} entries", s.test_history.len())),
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
                        d.child(div().text_sm().text_color(rgb(p.text_muted)).child(t(
                            lang,
                            "Belum ada speed test yang selesai.",
                            "No completed speed tests yet.",
                        )))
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
                                format!("Signal {}%", w.signal_quality_pct.unwrap_or(0)),
                                0x064E3B,
                                0x6EE7B7,
                            )
                        } else {
                            badge(
                                t(lang, "Terputus", "Disconnected"),
                                p.card_alt,
                                p.text_muted,
                            )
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
                    .child(kv_row(p, "Profile", w.profile_name.clone()))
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
                        div().flex().flex_row().gap_2().child(
                            Button::new(("wifi-qr", idx))
                                .outline()
                                .compact()
                                .label(t(lang, "Tampilkan QR SSID", "Show SSID QR"))
                                .on_click(qr_toggle),
                        ),
                    );
            }
            cards.push(card);
            if qr_open {
                cards.push(card_shell(p).flex_col().items_center().gap_2().child(qr_matrix(&w.qr_payload, 4.0)).child(div().text_xs().text_color(rgb(p.text_muted)).child(t(lang, "QR SSID (tanpa kata sandi — kata sandi Wi-Fi tidak pernah dibaca atau disimpan tanpa izin admin).", "SSID-only QR (Wi-Fi passwords are never read or stored without admin consent)."))));
            }
        }

        div().flex_col().gap_4()
            .child(
                div().flex().flex_row().justify_between().items_center()
                    .child(section_header(p, text(lang, StrKey::NavWiFi), t(lang, "Diambil langsung dari WLAN AutoConfig (wlanapi.dll) — tanpa pop-up konsol.", "Queried directly from WLAN AutoConfig (wlanapi.dll) — zero console popups.")))
                    .child(Button::new("refresh-wifi").primary().compact().label(text(lang, StrKey::Refresh)).on_click(cx.listener(|this, _, _, cx| {
                        let st = this.state.clone();
                        st.update(cx, |s, _| s.send(UiCommand::RefreshNetworkInfo));
                    }))),
            )
            .when(cards.is_empty(), |d| {
                d.child(card_shell(p).child(div().text_sm().text_color(rgb(p.text_muted)).child(
                    s.wifi_note.clone().unwrap_or_else(|| t(lang, "Tidak ada adapter Wi-Fi terdeteksi atau layanan WLAN belum berjalan. Klik Refresh untuk memindai ulang.", "No Wi-Fi adapter detected or WLAN service not running. Click Refresh to rescan.").to_owned()),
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
            Some(ni) => card_shell(p)
                .flex_col()
                .gap_2()
                .child(kv_row(
                    p,
                    t(lang, "Nama Host", "Hostname"),
                    ni.hostname.clone(),
                ))
                .child(kv_row(p, "OS", ni.os_description.clone()))
                .child(kv_row(
                    p,
                    "IPv4 Lokal",
                    ni.local_ipv4.clone().unwrap_or_else(|| "—".to_owned()),
                ))
                .child(kv_row(
                    p,
                    t(lang, "Default Gateway", "Default Gateway"),
                    ni.default_gateway.clone().unwrap_or_else(|| "—".to_owned()),
                ))
                .child(kv_row(
                    p,
                    "DNS Servers",
                    if ni.dns_servers.is_empty() {
                        "—".to_owned()
                    } else {
                        ni.dns_servers.join(", ")
                    },
                )),
            None => card_shell(p).child(div().text_sm().text_color(rgb(p.text_muted)).child(t(
                lang,
                "Memuat info jaringan lokal...",
                "Loading local network info...",
            ))),
        };

        div().flex_col().gap_4()
            .child(section_header(p, text(lang, StrKey::NavNetworkInfo), t(lang, "Informasi diambil lokal dari kernel Windows — tanpa paket jaringan keluar.", "Information read locally from the Windows kernel — sends zero network packets.")))
            .child(info_card)
            .child(
                Button::new("refresh-netinfo").primary().compact().label(text(lang, StrKey::Refresh)).on_click(cx.listener(|this, _, _, cx| {
                    let st = this.state.clone();
                    st.update(cx, |s, _| s.send(UiCommand::RefreshNetworkInfo));
                })),
            )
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
                    .py(px(4.))
                    .border_b_1()
                    .border_color(rgb(p.border))
                    .child(
                        div()
                            .w(px(70.))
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

        div().flex_col().gap_4()
            .child(section_header(p, text(lang, StrKey::NavActiveProcess), t(lang, "Proses aktif (urut memori terpakai tertinggi).", "Active processes (sorted by highest resident memory).")))
            .child(
                card_shell(p).flex_col().gap_2().border_color(rgb(p.warning))
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.warning)).child(t(lang, "Transparansi fitur — tanpa angka palsu", "Feature honesty — no fabricated numbers")))
                    .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(lang,
                        "Bandwidth per proses (B/s) di Windows membutuhkan ETW (kernel trace) dengan hak Administrator. Aplikasi ini TIDAK mengarang angka kecepatan per proses; yang ditampilkan adalah Memori & CPU nyata dari sysinfo. Penggunaan total jaringan tetap akurat di Dasbor.",
                        "Per-process network B/s on Windows requires ETW kernel tracing with Administrator rights. Speed Network Watch NEVER fabricates per-process speed numbers; it shows real Memory & CPU from sysinfo. Total network speed on Dashboard remains exact.",
                    ))),
            )
            .child(
                card_shell(p).flex_col().gap_2()
                    .child(kv_row(p, t(lang, "Memori terpakai / total", "Memory used / total"), format!("{} / {}", format_bytes_iec(used_mem), format_bytes_iec(total_mem))))
                    .child(progress_bar(p.card_alt, p.accent, mem_pct)),
            )
            .child(
                card_shell(p).flex_col().gap_1()
                    .child(
                        div().flex().flex_row().justify_between().py_1().border_b_1().border_color(rgb(p.accent)).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text_muted))
                            .child(div().w(px(70.)).child("PID"))
                            .child(div().flex_1().child(t(lang, "Nama Proses", "Process Name")))
                            .child(div().w(px(110.)).child(t(lang, "Memori", "Memory")))
                            .child(div().w(px(80.)).child("CPU %")),
                    )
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
        let targets = [
            ("1.1.1.1", "Cloudflare DNS"),
            ("8.8.8.8", "Google DNS"),
            ("9.9.9.9", "Quad9 DNS"),
            ("192.168.1.1", "Router Gateway"),
        ];
        let target_buttons: Vec<AnyElement> = targets
            .iter()
            .enumerate()
            .map(|(idx, (ip, label))| {
                let ip_str = *ip;
                let active = s.ping_target == ip_str;
                div()
                    .child(
                        Button::new(("ping-target", idx))
                            .outline()
                            .compact()
                            .label(format!("{label} ({ip_str})"))
                            .when(active, |b| b.primary())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, _| {
                                    s.ping_target = ip_str.to_owned();
                                    s.send(UiCommand::RunPing(ip_str.to_owned()));
                                });
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let ping_detail = match &s.ping_result {
            Some(r) => {
                let mut col = card_shell(p).flex_col().gap_3()
                    .child(
                        div().flex().flex_row().justify_between().items_center()
                            .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child(format!("ICMP Ping → {}", r.target)))
                            .child(badge(format!("{}/{} replies", r.received, r.sent), p.card_alt, p.accent)),
                    )
                    .child(
                        div().flex().flex_row().gap_3()
                            .child(div().flex_1().child(stat_card(p, "Min", format_ms(r.min_ms), "ms", p.download)))
                            .child(div().flex_1().child(stat_card(p, "Avg", format_ms(r.avg_ms), "ms", p.accent)))
                            .child(div().flex_1().child(stat_card(p, "Max", format_ms(r.max_ms), "ms", p.upload)))
                            .child(div().flex_1().child(stat_card(p, text(lang, StrKey::Jitter), format_ms(r.jitter_ms), format!("Loss {:.1}%", r.loss_percent), p.success))),
                    )
                    .when_some(r.error.clone(), |d, err| d.child(div().text_sm().text_color(rgb(p.danger)).child(err)));

                if !r.samples_ms.is_empty() {
                    let bars: Vec<f64> = r.samples_ms.clone();
                    let max = bars.iter().cloned().fold(1.0f64, f64::max);
                    let chart = bars.iter().fold(div().flex().flex_row().items_end().gap_2().h(px(50.)), |acc, v| {
                        let h = ((v / max) * 42.0 + 4.0) as f32;
                        acc.child(div().w(px(28.)).h(px(h)).bg(rgb(p.accent)).rounded_md())
                    });
                    col = col.child(chart);
                }
                col
            }
            None => card_shell(p).child(div().text_sm().text_color(rgb(p.text_muted)).child(t(lang, "Pilih target di bawah untuk menjalankan ping ICMP nyata (IcmpSendEcho2, tanpa admin dan tanpa cmd.exe).", "Choose a target below to run real ICMP ping (IcmpSendEcho2 — no admin, no cmd.exe window)."))),
        };

        div().flex_col().gap_4()
            .child(section_header(p, text(lang, StrKey::NavNetworkTools), t(lang, "Ping ICMP native via IP Helper API + uji kualitas jaringan untuk layanan harian.", "Native ICMP ping via IP Helper API + quality readiness for everyday services.")))
            .child(
                card_shell(p).flex_col().gap_3()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(if s.ping_running { t(lang, "Ping sedang berjalan...", "Pinging...") } else { t(lang, "Target ICMP Ping", "ICMP Ping Target") }))
                    .child(div().flex().flex_row().flex_wrap().gap_2().children(target_buttons))
                    .child(
                        Button::new("run-ping-btn").primary().compact().label("Ping 1.1.1.1")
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
            .child(quality_card(p, s))
    }

    fn render_stopwatch(
        &mut self,
        p: &Palette,
        lang: Language,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let elapsed = self.sw_elapsed();
        let running = self.sw_running;
        let lap_rows: Vec<AnyElement> = self
            .laps
            .iter()
            .enumerate()
            .take(20)
            .map(|(i, lap_total)| {
                let prev = self.laps.get(i + 1).copied().unwrap_or(Duration::ZERO);
                let split = lap_total.saturating_sub(prev);
                div()
                    .id(("lap-row", i))
                    .flex()
                    .flex_row()
                    .justify_between()
                    .py_1()
                    .border_b_1()
                    .border_color(rgb(p.border))
                    .child(
                        div()
                            .text_sm()
                            .child(format!("Lap {} (split)", self.laps.len() - i)),
                    )
                    .child(
                        div()
                            .font_family(NUMERIC_FONT)
                            .text_sm()
                            .text_color(rgb(p.accent))
                            .child(format_duration_hms(split)),
                    )
                    .child(
                        div()
                            .font_family(NUMERIC_FONT)
                            .text_sm()
                            .text_color(rgb(p.text_muted))
                            .child(format_duration_hms(*lap_total)),
                    )
                    .into_any_element()
            })
            .collect();

        div().flex_col().gap_4()
            .child(section_header(p, text(lang, StrKey::NavStopWatch), t(lang, "Stopwatch sesi untuk mengukur durasi unduhan, pengujian, atau pemakaian kuota.", "Session stopwatch to time downloads, tests, or quota usage.")))
            .child(
                card_shell(p).flex_col().items_center().gap_4().py_8()
                    .child(div().font_family(NUMERIC_FONT).text_3xl().font_weight(FontWeight::BOLD).text_color(rgb(p.text)).child(format_duration_hms(elapsed)))
                    .child(
                        div().flex().flex_row().gap_3()
                            .child(
                                Button::new("sw-toggle").primary()
                                    .label(if running { text(lang, StrKey::Pause) } else if elapsed.is_zero() { text(lang, StrKey::Start) } else { text(lang, StrKey::Resume) })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.sw_start_pause();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("sw-lap").outline().label("Lap")
                                    .disabled(!running && elapsed.is_zero())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.sw_lap();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("sw-reset").danger().label(text(lang, StrKey::Reset))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.sw_reset();
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .child(card_shell(p).flex_col().gap_1().children(lap_rows))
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

        let unit_order = [
            SpeedUnit::Auto,
            SpeedUnit::Kbps,
            SpeedUnit::Mbps,
            SpeedUnit::Gbps,
            SpeedUnit::KBps,
            SpeedUnit::MBps,
            SpeedUnit::GBps,
        ];
        let unit_label = |u: SpeedUnit| match u {
            SpeedUnit::Auto => "Auto",
            SpeedUnit::Kbps => "Kbps",
            SpeedUnit::Mbps => "Mbps",
            SpeedUnit::Gbps => "Gbps",
            SpeedUnit::KBps => "KB/s",
            SpeedUnit::MBps => "MB/s",
            SpeedUnit::GBps => "GB/s",
        };

        let unit_buttons: Vec<AnyElement> = unit_order
            .iter()
            .enumerate()
            .map(|(idx, u)| {
                let u_val = *u;
                div()
                    .child(
                        Button::new(("unit-btn", idx))
                            .outline()
                            .compact()
                            .label(unit_label(u_val))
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
            (IndicatorStyle::None, t(lang, "Tanpa simbol", "No symbol")),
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
            (ThemeMode::Dark, "Dark"),
            (ThemeMode::Light, "Light"),
            (ThemeMode::System, "System"),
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

        let _ = window;
        div().flex_col().gap_4()
            .child(section_header(p, text(lang, StrKey::NavSettings), t(lang, "Semua opsi terbuka dan tersimpan atomik dengan cadangan .bak otomatis.", "All options unlocked and saved atomically with automatic .bak backup.")))
            .child(
                card_shell(p).flex_col().gap_3()
                    .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child(t(lang, "Tampilan Aplikasi & Bahasa", "App Appearance & Language")))
                    .child(div().flex().flex_row().items_center().gap_2()
                        .child(div().w(px(180.)).text_sm().text_color(rgb(p.text_muted)).child(t(lang, "Tema", "Theme")))
                        .children(theme_buttons))
                    .child(div().flex().flex_row().items_center().gap_2()
                        .child(div().w(px(180.)).text_sm().text_color(rgb(p.text_muted)).child(t(lang, "Bahasa", "Language")))
                        .child(
                            div().flex().flex_row().gap_2()
                                .child(Button::new("lang-id").outline().compact().label("Indonesia").when(st.language == Language::Id, |b| b.primary()).on_click(cx.listener(|this, _, _, cx| {
                                    let state = this.state.clone();
                                    state.update(cx, |s, cx| s.update_settings(cx, |st| st.language = Language::Id));
                                })))
                                .child(Button::new("lang-en").outline().compact().label("English").when(st.language == Language::En, |b| b.primary()).on_click(cx.listener(|this, _, _, cx| {
                                    let state = this.state.clone();
                                    state.update(cx, |s, cx| s.update_settings(cx, |st| st.language = Language::En));
                                }))),
                        ))
                    .child(
                        div().flex().flex_row().items_center().gap_3().py_1()
                            .child(Switch::new("autostart-switch").checked(st.launch_on_startup).on_change(cx.listener(|this, val: &bool, _, cx| {
                                let v = *val;
                                let state = this.state.clone();
                                state.update(cx, |s, cx| s.update_settings(cx, |st| st.launch_on_startup = v));
                            })))
                            .child(div().text_sm().child(t(lang, "Jalankan saat Windows startup (HKCU Run — tanpa admin)", "Launch on Windows startup (HKCU Run — no admin)"))),
                    ),
            )
            .child(
                card_shell(p).flex_col().gap_3()
                    .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child(t(lang, "Widget Melayang (semua fitur terbuka)", "Floating Widget (all features unlocked)")))
                    .child(div().flex().flex_row().items_center().gap_2()
                        .child(div().w(px(180.)).text_sm().text_color(rgb(p.text_muted)).child("Layout"))
                        .children(layout_buttons))
                    .child(div().flex().flex_row().items_center().gap_2().flex_wrap()
                        .child(div().w(px(180.)).text_sm().text_color(rgb(p.text_muted)).child(t(lang, "Satuan kecepatan", "Speed unit")))
                        .children(unit_buttons))
                    .child(div().flex().flex_row().items_center().gap_2().flex_wrap()
                        .child(div().w(px(180.)).text_sm().text_color(rgb(p.text_muted)).child("Indikator"))
                        .children(indicator_buttons))
                    .child(div().flex().flex_row().items_center().gap_2()
                        .child(div().w(px(180.)).text_sm().text_color(rgb(p.text_muted)).child(t(lang, "Interval segarkan", "Refresh interval")))
                        .children(refresh_buttons))
                    .children([
                        switch_row(p, "set-on-launch", t(lang, "Tampilkan widget saat aplikasi dibuka", "Show floating widget on launch"), st.widget.show_on_launch, "show_on_launch", cx),
                        switch_row(p, "set-always-on-top", t(lang, "Selalu di atas (Always on Top)", "Always on top of other windows"), st.widget.always_on_top, "always_on_top", cx),
                        switch_row(p, "set-download-first", t(lang, "Download di atas / pertama", "Download first / on top row"), st.widget.download_first, "download_first", cx),
                        switch_row(p, "set-show-units", t(lang, "Tampilkan label satuan", "Show unit labels"), st.widget.show_units, "show_units", cx),
                    ])
                    .child(
                        div().flex().flex_row().gap_2().pt_2()
                            .child(Button::new("toggle-widget-settings").primary().compact().label(t(lang, "Buka/Tutup Widget", "Toggle Widget")).on_click(cx.listener(|this, _, _, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, _| s.send(UiCommand::ToggleWidgetWindow));
                            })))
                            .child(Button::new("reset-widget-settings").outline().compact().label(t(lang, "Reset Widget ke Default", "Reset Widget Settings")).on_click(cx.listener(|this, _, _, cx| {
                                let state = this.state.clone();
                                state.update(cx, |s, cx| s.update_settings(cx, |st| st.reset_widget_settings()));
                            })))
                            .child(Button::new("reset-monitor-settings").outline().compact().label(t(lang, "Reset Monitoring", "Reset Monitoring")).on_click(cx.listener(|this, _, _, cx| {
                                let state = this.state.clone();
                                state.update(cx, |s, cx| s.update_settings(cx, |st| st.reset_section(speed_network_watch_core::settings::SettingsSection::Monitoring)));
                            }))),
                    ),
            )
            .child(
                card_shell(p).flex_col().gap_3()
                    .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child(t(lang, "Data, Privasi & Ekspor", "Data, Privacy & Export")))
                    .child(
                        div().flex().flex_row().items_center().gap_3().py_1()
                            .child(Switch::new("mini-mini").checked(matches!(st.widget.mini_value, MiniValue::Combined)).on_change(cx.listener(|this, val: &bool, _, cx| {
                                let v = *val;
                                let state = this.state.clone();
                                state.update(cx, |s, cx| s.update_settings(cx, |st| st.widget.mini_value = if v { MiniValue::Combined } else { MiniValue::Download }));
                            })))
                            .child(div().text_sm().child(t(lang, "Mode Mini menampilkan nilai gabungan (↓+↑)", "Mini mode shows combined value (↓+↑)"))),
                    )
                    .child(
                        div().flex().flex_row().gap_2()
                            .child(Button::new("open-config-dir").outline().compact().label(t(lang, "Buka Folder Konfigurasi", "Open Config Folder")).on_click(cx.listener(|this, _, _, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, _| s.send(UiCommand::OpenConfigFolder));
                            })))
                            .child(Button::new("export-settings-report").outline().compact().label(text(lang, StrKey::Export)).on_click(cx.listener(|this, _, _, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, _| s.send(UiCommand::ExportReport));
                            }))),
                    ),
            )
    }

    fn render_about(
        &self,
        p: &Palette,
        lang: Language,
        _cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let url = "https://github.com/primahagantha/speed-network-watch".to_owned();
        div().flex_col().gap_4()
            .child(section_header(p, text(lang, StrKey::NavAbout), "Speed Network Watch — native Rust + GPUI network speed monitoring"))
            .child(
                card_shell(p).flex_col().gap_3()
                    .child(div().text_2xl().font_weight(FontWeight::BOLD).text_color(rgb(p.accent)).child("Speed Network Watch"))
                    .child(div().text_sm().text_color(rgb(p.text)).child(format!("Version {}", env!("CARGO_PKG_VERSION"))))
                    .child(div().text_sm().text_color(rgb(p.text_muted)).child(text(lang, StrKey::AppTagline)))
                    .child(
                        div().flex().flex_row().gap_2().flex_wrap()
                            .child(badge(text(lang, StrKey::FreeAndOpenSource), p.card_alt, p.success))
                            .child(badge(text(lang, StrKey::NoTelemetry), p.card_alt, p.accent)),
                    )
                    .child(div().text_sm().text_color(rgb(p.text)).child(url.clone()))
                    .child(
                        Button::new("copy-repo-url").outline().compact().label(text(lang, StrKey::Copy)).on_click(move |_ev: &ClickEvent, _window: &mut Window, cx: &mut App| {
                            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(url.clone()));
                        }),
                    ),
            )
            .child(
                card_shell(p).flex_col().gap_2()
                    .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child(t(lang, "Prinsip Anti-Gimmick", "Anti-Gimmick Principles")))
                    .child(bullet(p, t(lang, "Tidak ada fitur Pro terkunci: ukuran/posisi widget, interval 500ms, ambang kuota kustom semuanya terbuka.", "No locked Pro features: widget layouts, 500ms refresh, and custom quota thresholds are all free.")))
                    .child(bullet(p, t(lang, "Tanpa iklan promosi, tanpa pop-up upgrade, tanpa pengumpanan traffic ke jaringan Infatica.", "No promotional ads, no upgrade popups, no feeding traffic to Infatica residential proxy networks.")))
                    .child(bullet(p, t(lang, "Satu binary native Rust + GPUI (tanpa WebView2, tanpa Electron, tanpa runtime .NET mandiri, tanpa libssl.dll).", "Single native Rust + GPUI binary (no WebView2, no Electron, no bundled .NET runtime, no libssl.dll).")))
                    .child(bullet(p, t(lang, "Clean-room: ditulis dari spesifikasi perilaku, tanpa menyalin kode sumber proprietari.", "Clean-room implementation from behavioral specifications — zero proprietary source code copied."))),
            )
    }
}

fn switch_row(
    _p: &Palette,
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
                        "download_first" => st.widget.download_first = v,
                        "show_units" => st.widget.show_units = v,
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
        .child(div().text_color(rgb(p.accent)).child("•"))
        .child(
            div()
                .flex_1()
                .text_sm()
                .text_color(rgb(p.text_muted))
                .child(text.to_owned()),
        )
}

fn quality_card(p: &Palette, s: &AppState) -> impl IntoElement {
    use speed_network_watch_core::quality::{bufferbloat_grade, evaluate_services, QualityInputs};

    let ping_ms = s.ping_result.as_ref().and_then(|r| r.avg_ms).unwrap_or(0.0);
    let jitter_ms = s
        .ping_result
        .as_ref()
        .and_then(|r| r.jitter_ms)
        .unwrap_or(0.0);
    let loss_percent = s
        .ping_result
        .as_ref()
        .map(|r| r.loss_percent)
        .unwrap_or(0.0);
    let download_mbps = s.tick.download_bps as f64 * 8.0 / 1_000_000.0;
    let upload_mbps = s.tick.upload_bps as f64 * 8.0 / 1_000_000.0;

    let input = QualityInputs {
        ping_ms,
        jitter_ms,
        loss_percent,
        download_mbps,
        upload_mbps,
    };
    let verdicts = evaluate_services(input);
    let indicative_bloat =
        bufferbloat_grade(ping_ms.max(1.0), (ping_ms + jitter_ms * 2.0).max(1.0));

    let cards: Vec<AnyElement> = verdicts
        .iter()
        .map(|v| {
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
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format!("{:?}", v.service)),
                        )
                        .child(badge(format!("{:?}", v.rating), p.card_alt, p.accent)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(p.text_muted))
                        .child(format!("{:?}", v.reasons)),
                )
                .into_any_element()
        })
        .collect();

    div().flex_col().gap_2()
        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(rgb(p.text)).child(format!(
            "Indicative readiness (live throughput + last ping) — bufferbloat proxy grade: {indicative_bloat:?}"
        )))
        .child(div().flex().flex_row().gap_3().children(cards))
}
