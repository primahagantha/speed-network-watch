//! Main dashboard window (`DashboardView`): plain-language copy, 16 grouped views,
//! live floating-widget customizer with preview, and built-in Activity Log viewer.

use std::time::{Duration, Instant};

use gpui_kit::base::Disableable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    div, px, rgb, AnyElement, App, AppContext, AsyncApp, ClickEvent, ClipboardItem, Context,
    Entity, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, Subscription, Window,
};

use speed_network_watch_core::connections::{SocketEntry, TcpState};
use speed_network_watch_core::diagnostics::{
    is_valid_ping_target, HealthStatus, MAX_CUSTOM_PING_TARGETS,
};
use speed_network_watch_core::i18n::{text, StrKey};
use speed_network_watch_core::quality::{
    bufferbloat_grade, evaluate_services, BufferbloatGrade, QualityInputs, Rating, ReasonCode,
    ServiceKind,
};
use speed_network_watch_core::selection::AdapterMode;
use speed_network_watch_core::settings::{
    AppSkin, IndicatorStyle, Language, MiniValue, PositionPreset, SettingsSection, ThemeMode,
    WidgetCorner, WidgetLayout, WIDGET_COLOR_PRESETS,
};
use speed_network_watch_core::speedtest::SpeedTestPhase;
use speed_network_watch_core::units::{
    format_bytes_decimal, format_bytes_iec, format_speed, SpeedUnit,
};
use speed_network_watch_core::wifi_analyzer::{aggregate_channel_load, recommend_24ghz_channel};

use crate::community::render_community;
use crate::components::{
    badge, card_shell, compact_metric_cell, kv_row, metric_readout, page_intro, progress_bar,
    qr_matrix, section_header, sparkline,
};
use crate::events::{NavTarget, UiCommand};
use crate::state::{AppState, BannerKind, LogFilter};
use crate::theme::{hex_u32, palette_for_skin, skin_label, Palette, NUMERIC_FONT};
use crate::widget::{effective_widget_size, render_widget_surface};
use crate::{apply_skin, apply_theme, t};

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
    Logs,
    Settings,
    Community,
    Studio,
    About,
}

impl Page {
    pub fn from_nav(target: NavTarget) -> Self {
        match target {
            NavTarget::Dashboard => Page::Dashboard,
            NavTarget::SpeedTest => Page::SpeedTest,
            NavTarget::AdapterConfig => Page::AdapterConfig,
            NavTarget::NetworkInterface => Page::NetworkInterface,
            NavTarget::UsageStats => Page::UsageStats,
            NavTarget::DataPlan => Page::DataPlan,
            NavTarget::TestHistory => Page::TestHistory,
            NavTarget::WiFi => Page::WiFi,
            NavTarget::NetworkInfo => Page::NetworkInfo,
            NavTarget::ActiveProcess => Page::ActiveProcess,
            NavTarget::NetworkTools => Page::NetworkTools,
            NavTarget::StopWatch => Page::StopWatch,
            NavTarget::Logs => Page::Logs,
            NavTarget::Settings => Page::Settings,
            NavTarget::Community => Page::Community,
            NavTarget::Studio => Page::Studio,
            NavTarget::About => Page::About,
        }
    }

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
            Page::Logs => StrKey::NavLogs,
            Page::Settings => StrKey::NavSettings,
            Page::Studio => StrKey::NavStudio,
            Page::Community => StrKey::NavCommunity,
            Page::About => StrKey::NavAbout,
        }
    }

    pub fn label(self, lang: Language) -> &'static str {
        text(lang, self.str_key())
    }

    pub fn glyph(self) -> &'static str {
        match self {
            Page::Dashboard => "■",
            Page::AdapterConfig => "⇌",
            Page::NetworkInterface => "⋮",
            Page::SpeedTest => "▲",
            Page::TestHistory => "◷",
            Page::NetworkTools => "◎",
            Page::WiFi => "≈",
            Page::NetworkInfo => "i",
            Page::ActiveProcess => "▤",
            Page::UsageStats => "◔",
            Page::DataPlan => "◫",
            Page::StopWatch => "◴",
            Page::Logs => "☰",
            Page::Settings => "⊞",
            Page::Community => "◇",
            Page::Studio => "◩",
            Page::About => "○",
        }
    }
}

const NAV_GROUPS: &[(&str, &str, &[Page])] = &[
    (
        "Utama",
        "Main",
        &[Page::Dashboard, Page::AdapterConfig, Page::NetworkInterface],
    ),
    (
        "Uji & Cek",
        "Check",
        &[
            Page::SpeedTest,
            Page::NetworkTools,
            Page::WiFi,
            Page::NetworkInfo,
            Page::ActiveProcess,
            Page::TestHistory,
        ],
    ),
    (
        "Pemakaian",
        "Usage",
        &[Page::UsageStats, Page::DataPlan, Page::StopWatch],
    ),
    (
        "Sistem",
        "System",
        &[
            Page::Settings,
            Page::Studio,
            Page::Logs,
            Page::Community,
            Page::About,
        ],
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum UiConnFilter {
    #[default]
    All,
    Tcp,
    Udp,
    Established,
    Listen,
    Flagged,
}

impl UiConnFilter {
    fn matches(
        self,
        c: &SocketEntry,
        flagged_map: &std::collections::HashMap<String, String>,
    ) -> bool {
        match self {
            UiConnFilter::All => true,
            UiConnFilter::Tcp => c.proto.is_tcp(),
            UiConnFilter::Udp => c.proto.is_udp(),
            UiConnFilter::Established => c.state == Some(TcpState::Established),
            UiConnFilter::Listen => c.state == Some(TcpState::Listen),
            UiConnFilter::Flagged => flagged_map.contains_key(&c.remote_addr),
        }
    }

    fn matches_search(
        self,
        c: &SocketEntry,
        query: &str,
        flagged_map: &std::collections::HashMap<String, String>,
    ) -> bool {
        if !self.matches(c, flagged_map) {
            return false;
        }
        if query.is_empty() {
            return true;
        }
        let state_id = c.state.map(|st| st.label_id()).unwrap_or("");
        let state_en = c.state.map(|st| st.label_en()).unwrap_or("");
        c.process_name.to_ascii_lowercase().contains(query)
            || c.pid.to_string().contains(query)
            || c.proto.label().to_ascii_lowercase().contains(query)
            || c.local_endpoint().to_ascii_lowercase().contains(query)
            || c.remote_endpoint().to_ascii_lowercase().contains(query)
            || state_id.to_ascii_lowercase().contains(query)
            || state_en.to_ascii_lowercase().contains(query)
    }
}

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
    log_filter: LogFilter,
    proc_tab: u8,
    conn_filter: UiConnFilter,
    conn_search_input: Entity<InputState>,
    conn_search_query: String,
    ping_input: Entity<InputState>,
    ping_input_error: Option<String>,
    tools_tab: u8,
    wifi_tab: u8,
    usage_tab: u8,
    settings_tab: u8,
    sw_running: bool,
    sw_started: Option<Instant>,
    sw_accum: Duration,
    sw_start_down: u64,
    sw_start_up: u64,
    sw_accum_down: u64,
    sw_accum_up: u64,
    laps: Vec<StopwatchLap>,
    qr_open_key: Option<String>,
    saved_qr_open_key: Option<String>,
    dl_hover_idx: Option<usize>,
    ul_hover_idx: Option<usize>,
    usage_hover_idx: Option<usize>,
    crash_expanded: bool,
    netinfo_editing: bool,
    pub(crate) studio_tab: u8,
    pub(crate) studio_text_input: Entity<InputState>,
    pub(crate) studio_json_input: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
    _timer_task: gpui_kit::Task<()>,
}

impl DashboardView {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let obs = cx.observe(&state, |_this, _obs, cx| cx.notify());

        let conn_search_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Cari app, PID, IP, port... / Search...")
        });
        let conn_search_sub =
            cx.subscribe(&conn_search_input, |this, input, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.conn_search_query = input.read(cx).value().to_string();
                    cx.notify();
                }
            });

        let studio_text_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Teks label / ikon..."));
        let studio_json_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Tempel JSON tema atau bentuk Schema v2...")
        });
        let ping_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("1.0.0.1 / dns.example.com"));
        let ping_input_sub = cx.subscribe_in(
            &ping_input,
            window,
            |this, _input, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.submit_custom_ping_target(window, cx);
                } else if matches!(event, InputEvent::Change) && this.ping_input_error.is_some() {
                    this.ping_input_error = None;
                    cx.notify();
                }
            },
        );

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
            log_filter: LogFilter::All,
            proc_tab: 0,
            conn_filter: UiConnFilter::All,
            conn_search_input,
            conn_search_query: String::new(),
            ping_input,
            ping_input_error: None,
            tools_tab: 0,
            wifi_tab: 0,
            usage_tab: 0,
            settings_tab: 0,
            sw_running: false,
            sw_started: None,
            sw_accum: Duration::ZERO,
            sw_start_down: 0,
            sw_start_up: 0,
            sw_accum_down: 0,
            sw_accum_up: 0,
            laps: Vec::new(),
            qr_open_key: None,
            saved_qr_open_key: None,
            dl_hover_idx: None,
            ul_hover_idx: None,
            usage_hover_idx: None,
            crash_expanded: false,
            netinfo_editing: false,
            studio_tab: 0,
            studio_text_input,
            studio_json_input,
            _subscriptions: vec![obs, conn_search_sub, ping_input_sub],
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

    fn hide_all_wifi_passwords(&mut self, cx: &mut Context<Self>) {
        self.saved_qr_open_key = None;
        let state = self.state.clone();
        state.update(cx, |s, _| {
            for prof in &s.saved_wifi_profiles {
                if prof.revealed_password.is_some() {
                    s.send(UiCommand::HideWifiPassword {
                        profile_name: prof.name.clone(),
                    });
                }
            }
        });
    }

    fn submit_custom_ping_target(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.ping_input.read(cx).value().to_string();
        let target = raw.trim().to_owned();
        let lang = self.state.read(cx).settings.language;
        if !is_valid_ping_target(&target) {
            self.ping_input_error = Some(
                t(
                    lang,
                    "Target tidak valid. Gunakan IPv4/IPv6 atau nama domain valid tanpa spasi/port.",
                    "Invalid target. Enter a valid IPv4/IPv6 address or hostname without spaces or ports.",
                )
                .to_owned(),
            );
            cx.notify();
            return;
        }
        let current_len = self.state.read(cx).settings.custom_ping_targets.len();
        let exists = self
            .state
            .read(cx)
            .settings
            .custom_ping_targets
            .iter()
            .any(|x| x.eq_ignore_ascii_case(&target));
        if !exists && current_len >= MAX_CUSTOM_PING_TARGETS {
            self.ping_input_error = Some(
                t(
                    lang,
                    "Maksimal 12 target ping kustom. Hapus salah satu terlebih dahulu.",
                    "Maximum 12 custom ping targets reached. Remove one first.",
                )
                .to_owned(),
            );
            cx.notify();
            return;
        }
        self.ping_input_error = None;
        self.ping_input.update(cx, |inp, cx| {
            inp.set_value("", window, cx);
        });
        let state = self.state.clone();
        state.update(cx, |s, cx| {
            if !exists {
                s.update_settings(cx, |st| st.custom_ping_targets.push(target.clone()));
            }
            s.ping_target = target.clone();
            s.ping_running = true;
            s.send(UiCommand::RunPing(target));
        });
        cx.notify();
    }

    pub(crate) fn on_nav_clicked(&mut self, target: Page, cx: &mut Context<Self>) {
        if self.page == Page::WiFi && target != Page::WiFi {
            self.hide_all_wifi_passwords(cx);
        }
        self.usage_hover_idx = None;
        self.page = target;
        let state = self.state.clone();
        if matches!(target, Page::WiFi | Page::NetworkInfo | Page::NetworkTools) {
            state.update(cx, |s, _| s.send(UiCommand::RefreshNetworkInfo));
        }
        if target == Page::WiFi && self.wifi_tab == 3 {
            state.update(cx, |s, _| {
                s.saved_wifi_loading = true;
                s.send(UiCommand::RefreshSavedWifiProfiles);
            });
        }
        if target == Page::Logs {
            state.update(cx, |s, _| s.send(UiCommand::RefreshLogs));
        }
        if target == Page::ActiveProcess {
            state.update(cx, |s, _| {
                s.connections_loading = true;
                s.send(UiCommand::RefreshConnections);
            });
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
            let next_skin = match mode {
                ThemeMode::Light => AppSkin::Paper,
                ThemeMode::Dark => AppSkin::Graphite,
                ThemeMode::System => s.settings.app_skin,
            };
            s.update_settings(cx, |st| {
                st.app_theme = mode;
                if matches!(mode, ThemeMode::Light | ThemeMode::Dark) {
                    st.app_skin = next_skin;
                }
            });
            s.send(UiCommand::SetAppTheme(mode));
        });
        apply_theme(mode, Some(window), cx);
    }

    fn set_skin(
        &self,
        skin: AppSkin,
        custom_id: Option<String>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let state = self.state.clone();
        let resolved_custom = state
            .read(cx)
            .custom_themes
            .iter()
            .find(|t| {
                if let Some(ref cid) = custom_id {
                    t.id == *cid
                } else {
                    state.read(cx).settings.custom_theme_id.as_deref() == Some(t.id.as_str())
                }
            })
            .cloned();
        state.update(cx, |s, cx| {
            s.update_settings(cx, |st| {
                st.app_skin = skin;
                if let Some(ref cid) = custom_id {
                    st.custom_theme_id = Some(cid.clone());
                }
                if let Some(is_dark) = skin.is_dark() {
                    st.app_theme = if is_dark {
                        ThemeMode::Dark
                    } else {
                        ThemeMode::Light
                    };
                }
            });
            if let Some(cid) = custom_id {
                s.send(UiCommand::SelectCustomTheme(cid));
            } else {
                s.send(UiCommand::SetAppSkin(skin));
            }
        });
        apply_skin(skin, resolved_custom.as_ref(), Some(window), cx);
        let (uf, nf, fsc, logo, pack) = {
            let s_now = state.read(cx);
            (
                s_now.settings.app_font_family.clone(),
                s_now.settings.app_numeric_font_family.clone(),
                s_now.settings.app_font_scale_percent,
                s_now.settings.app_logo_image.clone(),
                s_now.settings.app_icon_pack_id.clone(),
            )
        };
        crate::apply_chrome_overrides(&uf, &nf, fsc, &logo, &pack, cx);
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

fn layout_label(lang: Language, l: WidgetLayout) -> &'static str {
    match l {
        WidgetLayout::TwoRow => t(lang, "Dua Baris", "Two Row"),
        WidgetLayout::OneRow => t(lang, "Satu Baris", "One Row"),
        WidgetLayout::Mini => t(lang, "Kapsul Mini", "Mini Pill"),
        WidgetLayout::SplitCard => t(lang, "Dua Kolom", "Split Meter"),
        WidgetLayout::TaskbarStrip => t(lang, "Pita Taskbar", "Taskbar Strip"),
        WidgetLayout::GraphCard => t(lang, "Kartu Grafik", "Graph Card"),
        WidgetLayout::RingGauge => t(lang, "Cincin Gauge", "Ring Gauge"),
        WidgetLayout::BarMeter => t(lang, "Bar Meter", "Bar Meter"),
        WidgetLayout::Ticker => t(lang, "Pita Ticker", "Ticker"),
        WidgetLayout::VerticalStack => t(lang, "Tumpuk Vertikal", "Vertical Stack"),
        WidgetLayout::BadgeIcon => t(lang, "Lencana Ikon", "Badge Icon"),
        WidgetLayout::DualSpark => t(lang, "Grafik Ganda", "Dual Spark"),
        WidgetLayout::CompactHud => t(lang, "HUD Ringkas", "Compact HUD"),
        WidgetLayout::Capsule => t(lang, "Kapsul", "Capsule"),
        WidgetLayout::CapsuleStack => t(lang, "Tumpuk Kapsul", "Capsule Stack"),
        WidgetLayout::ChamferHud => t(lang, "HUD Miring", "Chamfer HUD"),
        WidgetLayout::HexBadge => t(lang, "Lencana Heksagon", "Hex Badge"),
        WidgetLayout::OrbitalRing => t(lang, "Cincin Orbit", "Orbital Ring"),
        WidgetLayout::SpeedometerArc => t(lang, "Lengkung Speedometer", "Speedometer Arc"),
        WidgetLayout::DockShelf => t(lang, "Rak Dock", "Dock Shelf"),
        WidgetLayout::TelemetryDeck => t(lang, "Dek Telemetri", "Telemetry Deck"),
        WidgetLayout::MatrixGrid => t(lang, "Grid Matriks", "Matrix Grid"),
        WidgetLayout::LedgerList => t(lang, "Daftar Buku Besar", "Ledger List"),
        WidgetLayout::MinimalHairline => t(lang, "Garis Minimalis", "Minimal Hairline"),
        WidgetLayout::RetroTerminal => t(lang, "Terminal Retro", "Retro Terminal"),
        WidgetLayout::NeonFrame => t(lang, "Bingkai Neon", "Neon Frame"),
        WidgetLayout::VerticalBars => t(lang, "Batang Vertikal", "Vertical Bars"),
        WidgetLayout::PingSpeedDuo => t(lang, "Duo Ping & Kecepatan", "Ping & Speed Duo"),
        WidgetLayout::GpuMonitorBar => t(lang, "Bar Monitor GPU", "GPU Monitor Bar"),
        WidgetLayout::MemoryFocus => t(lang, "Fokus Memori", "Memory Focus"),
        WidgetLayout::ClockSpeedBar => t(lang, "Bar Jam & Kecepatan", "Clock Speed Bar"),
        WidgetLayout::WaveformRibbon => t(lang, "Pita Gelombang", "Waveform Ribbon"),
        WidgetLayout::CornerRibbon => t(lang, "Pita Sudut", "Corner Ribbon"),
        WidgetLayout::Custom => t(lang, "Kustom (JSON)", "Custom (JSON)"),
    }
}

fn phase_label_friendly(lang: Language, phase: SpeedTestPhase) -> &'static str {
    match phase {
        SpeedTestPhase::Idle => t(lang, "Siap diuji", "Ready"),
        SpeedTestPhase::Ping => t(lang, "Mengecek jeda...", "Checking ping..."),
        SpeedTestPhase::Download => t(lang, "Mengukur unduh...", "Measuring download..."),
        SpeedTestPhase::Upload => t(lang, "Mengukur unggah...", "Measuring upload..."),
        SpeedTestPhase::Done => t(lang, "Selesai", "Done"),
        SpeedTestPhase::Cancelled => t(lang, "Dibatalkan", "Cancelled"),
        SpeedTestPhase::Failed => t(lang, "Gagal", "Failed"),
    }
}

impl Render for DashboardView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Consume navigation requests originating from the system tray or widget right-click menu.
        let pending = self.state.update(cx, |st, _| st.pending_nav.take());
        if let Some(target) = pending {
            let p = Page::from_nav(target);
            if self.page == Page::WiFi && p != Page::WiFi {
                self.hide_all_wifi_passwords(cx);
            }
            self.usage_hover_idx = None;
            self.page = p;
            if p == Page::Logs {
                self.state.update(cx, |s, _| s.send(UiCommand::RefreshLogs));
            }
            if matches!(p, Page::WiFi | Page::NetworkInfo | Page::NetworkTools) {
                self.state
                    .update(cx, |s, _| s.send(UiCommand::RefreshNetworkInfo));
            }
            if p == Page::WiFi && self.wifi_tab == 3 {
                self.state.update(cx, |s, _| {
                    s.saved_wifi_loading = true;
                    s.send(UiCommand::RefreshSavedWifiProfiles);
                });
            }
            self.state.update(cx, |s, _| {
                s.send(UiCommand::SetWatchingProcesses(p == Page::ActiveProcess));
            });
        }

        let p = Palette::current(cx);
        let s = self.state.read(cx).clone();
        let lang = s.settings.language;

        let mut nav_sections: Vec<AnyElement> = Vec::new();
        let mut nav_idx = 0usize;
        for (group_id, group_en, pages) in NAV_GROUPS {
            let mut section = div().flex().flex_col().gap(px(1.)).child(
                div()
                    .px_3()
                    .pt(px(6.))
                    .pb(px(2.))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(p.text_muted))
                    .child(t(lang, group_id, group_en)),
            );
            for &target in *pages {
                let idx = nav_idx;
                nav_idx += 1;
                let active = self.page == target;
                let bg = if active { p.active_bg } else { p.sidebar_bg };
                let fg = if active { p.active_fg } else { p.text };
                section = section.child(
                    div()
                        .id(("nav-item", idx))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .py(px(3.))
                        .rounded_md()
                        .bg(rgb(bg))
                        .text_color(rgb(fg))
                        .cursor_pointer()
                        .when(!active, |d| d.hover(|st| st.bg(rgb(p.card_alt))))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _ev, _w, cx| {
                                this.on_nav_clicked(target, cx);
                            }),
                        )
                        .child(
                            div()
                                .w(px(16.))
                                .text_xs()
                                .text_color(rgb(if active { p.active_fg } else { p.text_muted }))
                                .child(target.glyph()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_sm()
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::NORMAL
                                })
                                .child(target.label(lang)),
                        ),
                );
            }
            nav_sections.push(section.into_any_element());
        }

        let sidebar = div()
            .w(px(208.))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(rgb(p.sidebar_bg))
            .border_r_1()
            .border_color(rgb(p.border))
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_3()
                    .border_b_1()
                    .border_color(rgb(p.border_soft))
                    .child(crate::active_brand_logo(
                        28.0,
                        s.active_custom_theme()
                            .map(|th| th.logo_svg.as_str())
                            .unwrap_or(""),
                        s.active_custom_theme()
                            .map(|th| th.logo_image.as_str())
                            .unwrap_or(""),
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(p.text))
                                    .child("Speed Network Watch"),
                            )
                            .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                                lang,
                                "Pantau Internet",
                                "Speed Monitor",
                            ))),
                    ),
            )
            .child(
                div().flex_1().min_h_0().w_full().overflow_hidden().child(
                    div()
                        .w_full()
                        .px_2()
                        .py_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(nav_sections)
                        .overflow_y_scrollbar()
                        .id("sidebar-nav-scroll"),
                ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .px_3()
                    .py_2()
                    .border_t_1()
                    .border_color(rgb(p.border_soft))
                    .text_xs()
                    .text_color(rgb(p.text_muted))
                    .child(t(lang, "Meter, no matter.", "Meter, no matter."))
                    .child(concat!("v", env!("CARGO_PKG_VERSION"))),
            );

        let live_readout = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .px_3()
            .py(px(5.))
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
                    .child(if s.monitoring_paused {
                        t(lang, "Dijeda", "Paused").to_owned()
                    } else {
                        format!(
                            "↓ {}",
                            format_speed(
                                s.tick.download_bps,
                                s.settings.widget.speed_unit,
                                s.settings.widget.decimals
                            )
                        )
                    }),
            )
            .when(!s.monitoring_paused, |d| {
                d.child(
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
                )
            });

        let theme_label = match s.settings.app_theme {
            ThemeMode::Dark => t(lang, "☾ Gelap", "☾ Dark"),
            ThemeMode::Light => t(lang, "☼ Terang", "☼ Light"),
            ThemeMode::System => t(lang, "◐ Sistem", "◐ System"),
        };

        let header_narrow = f32::from(window.viewport_size().width) < 960.0;
        let header = div()
            .flex_shrink_0()
            .w_full()
            .min_w_0()
            .flex()
            .flex_row()
            .flex_wrap()
            .justify_between()
            .items_center()
            .gap_3()
            .px_6()
            .py_3()
            .bg(rgb(p.sidebar_bg))
            .border_b_1()
            .border_color(rgb(p.border_soft))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.text))
                            .truncate()
                            .child(self.page.label(lang)),
                    )
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .w(px(7.))
                                    .h(px(7.))
                                    .rounded(px(4.))
                                    .bg(rgb(if s.monitoring_paused {
                                        p.warning
                                    } else if s.tick.selected_summary.is_empty() {
                                        p.text_muted
                                    } else {
                                        p.success
                                    })),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .child(if s.tick.selected_summary.is_empty() {
                                        t(
                                            lang,
                                            "Mencari koneksi aktif...",
                                            "Finding active connection...",
                                        )
                                        .to_owned()
                                    } else {
                                        s.tick.selected_summary.clone()
                                    }),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .when(!header_narrow, |d| d.child(live_readout))
                    .child(
                        Button::new("pause-resume-hdr")
                            .outline()
                            .compact()
                            .label(if s.monitoring_paused {
                                t(lang, "Lanjut", "Resume")
                            } else {
                                t(lang, "Jeda", "Pause")
                            })
                            .on_click(cx.listener(|this, _ev: &ClickEvent, _w, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, _| s.send(UiCommand::TogglePauseMonitoring));
                            })),
                    )
                    .child(
                        Button::new("toggle-widget-btn")
                            .outline()
                            .compact()
                            .label(t(lang, "Widget Mini", "Mini Widget"))
                            .on_click(cx.listener(|this, _ev: &ClickEvent, _w, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, _| s.send(UiCommand::ToggleWidgetWindow));
                            })),
                    )
                    .when(s.on_battery == Some(true), |d| {
                        d.child(badge(t(lang, "Baterai", "Battery"), p.tag_warn))
                    })
                    .child(
                        Button::new("cycle-skin-btn")
                            .outline()
                            .compact()
                            .label(format!(
                                "{}: {}",
                                t(lang, "Skin", "Skin"),
                                skin_label(s.settings.app_skin)
                            ))
                            .on_click(cx.listener(|this, _ev: &ClickEvent, window, cx| {
                                let cur = this.state.read(cx).settings.app_skin;
                                let builtins = &AppSkin::ALL[..AppSkin::ALL.len() - 1];
                                let pos = builtins.iter().position(|x| *x == cur).unwrap_or(0);
                                let next = builtins[(pos + 1) % builtins.len()];
                                this.set_skin(next, None, window, cx);
                            })),
                    )
                    .child(
                        Button::new("cycle-theme-btn")
                            .outline()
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

        let mut body_col = div().w_full().min_w_0().flex().flex_col().gap_4();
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
                            .flex_1()
                            .min_w_0()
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
            Page::ActiveProcess => self.render_processes(&p, lang, &s, cx).into_any_element(),
            Page::NetworkTools => self
                .render_network_tools(&p, lang, &s, cx)
                .into_any_element(),
            Page::StopWatch => self.render_stopwatch(&p, lang, &s, cx).into_any_element(),
            Page::Logs => self.render_logs(&p, lang, &s, cx).into_any_element(),
            Page::Settings => self
                .render_settings(&p, lang, &s, window, cx)
                .into_any_element(),
            Page::Community => render_community(&p, lang, &s, cx).into_any_element(),
            Page::Studio => self.render_studio(&p, lang, &s, cx).into_any_element(),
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
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .bg(rgb(p.background))
                    .child(header)
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .min_w_0()
                            .overflow_hidden()
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .p_6()
                                    .child(body_col)
                                    .overflow_y_scrollbar()
                                    .id(("dashboard-scroll-body", self.page as usize)),
                            ),
                    ),
            )
    }
}

impl DashboardView {
    fn render_dashboard(
        &mut self,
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
        let win_total_bytes: u64 = s
            .adapters
            .iter()
            .filter(|a| a.is_selected)
            .map(|a| a.rx_bytes.saturating_add(a.tx_bytes))
            .sum();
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
        let days_recorded = s.usage_days.len().max(1) as f64;
        let avg_daily = used_month as f64 / days_recorded;
        let projected_month = (avg_daily * 30.0) as u64;

        let health_strip = {
            let (tag, label) = match &s.health_verdict {
                Some(v) => {
                    let c = match v.status {
                        HealthStatus::Healthy => p.tag_ok,
                        HealthStatus::IspSlow | HealthStatus::LocalIssue => p.tag_warn,
                        HealthStatus::Offline => p.tag_err,
                    };
                    (c, v.summary(lang))
                }
                None => (
                    p.tag_neutral,
                    t(
                        lang,
                        "Klik Cek Kesehatan untuk membedakan masalah router vs penyedia internet.",
                        "Click Health Check to compare your router vs internet path.",
                    )
                    .to_owned(),
                ),
            };
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_row()
                .flex_wrap()
                .justify_between()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .min_w_0()
                        .flex_shrink(1.0)
                        .child(badge(format!("●  {label}"), tag)),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .when(s.monitoring_paused, |d| {
                            d.child(badge(t(lang, "Dijeda", "Paused"), p.tag_warn))
                        })
                        .when(s.tick.fell_back, |d| {
                            d.child(badge(t(lang, "Otomatis", "Fallback"), p.tag_warn))
                        })
                        .child(
                            Button::new("health-check-dash")
                                .outline()
                                .compact()
                                .label(if s.health_running {
                                    t(lang, "Mengecek...", "Checking...")
                                } else {
                                    t(lang, "Cek Kesehatan", "Health Check")
                                })
                                .disabled(s.health_running)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let st = this.state.clone();
                                    st.update(cx, |s, _| {
                                        s.health_running = true;
                                        s.send(UiCommand::RunHealthCheck);
                                    });
                                })),
                        )
                        .child(
                            Button::new("open-speedtest-dash")
                                .primary()
                                .compact()
                                .label(t(lang, "Tes Kecepatan", "Speed Test"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.on_nav_clicked(Page::SpeedTest, cx);
                                })),
                        ),
                )
        };

        let make_hover_spark = |is_dl: bool,
                                samples: &[u64],
                                color_hex: u32,
                                hover_idx: Option<usize>,
                                cx: &mut Context<Self>| {
            const SLOTS: usize = 48;
            let slice = if samples.len() > SLOTS {
                &samples[samples.len() - SLOTS..]
            } else {
                samples
            };
            let max_v = slice.iter().copied().max().unwrap_or(1).max(1);
            let empty_slots = SLOTS.saturating_sub(slice.len());
            let interval_secs =
                (f64::from(s.settings.widget.refresh_interval_ms) / 1000.0).max(0.5);
            let readout = match hover_idx.and_then(|i| slice.get(i).copied().map(|v| (i, v))) {
                Some((i, v)) => {
                    let ago = ((slice.len().saturating_sub(1).saturating_sub(i)) as f64
                        * interval_secs)
                        .round() as u64;
                    if ago == 0 {
                        format!(
                            "{} · {}",
                            t(lang, "Sekarang", "Now"),
                            format_speed(v, unit, dec)
                        )
                    } else {
                        format!(
                            "-{ago} {} · {}",
                            t(lang, "dtk", "s"),
                            format_speed(v, unit, dec)
                        )
                    }
                }
                None => t(
                    lang,
                    "Arahkan kursor ke batang grafik untuk detail",
                    "Hover bars for exact sample readout",
                )
                .to_owned(),
            };

            let mut bars = div()
                .id(if is_dl {
                    "dash-dl-spark"
                } else {
                    "dash-ul-spark"
                })
                .relative()
                .flex()
                .flex_row()
                .items_end()
                .w_full()
                .h(px(108.))
                .gap(px(2.))
                .pt(px(8.))
                .pb(px(4.))
                .px(px(6.))
                .bg(rgb(p.card_alt))
                .border_1()
                .border_color(rgb(p.border_soft))
                .rounded_md()
                .on_hover(cx.listener(move |this, hovered: &bool, _w, cx| {
                    if !*hovered {
                        if is_dl && this.dl_hover_idx.is_some() {
                            this.dl_hover_idx = None;
                            cx.notify();
                        } else if !is_dl && this.ul_hover_idx.is_some() {
                            this.ul_hover_idx = None;
                            cx.notify();
                        }
                    }
                }));
            for _ in 0..empty_slots {
                bars = bars.child(div().flex_1().h(px(2.)).bg(rgb(p.border_soft)).rounded_sm());
            }
            for (idx, &v) in slice.iter().enumerate() {
                let ratio = (v as f64 / max_v as f64).clamp(0.0, 1.0);
                let h = (2.0 + ratio * 94.0).max(2.0);
                let is_sel = hover_idx == Some(idx);
                bars = bars.child(
                    div()
                        .id((if is_dl { "dl-bar" } else { "ul-bar" }, idx))
                        .flex_1()
                        .h_full()
                        .flex()
                        .items_end()
                        .on_hover(cx.listener(move |this, hovered: &bool, _w, cx| {
                            if *hovered {
                                if is_dl && this.dl_hover_idx != Some(idx) {
                                    this.dl_hover_idx = Some(idx);
                                    cx.notify();
                                } else if !is_dl && this.ul_hover_idx != Some(idx) {
                                    this.ul_hover_idx = Some(idx);
                                    cx.notify();
                                }
                            }
                        }))
                        .child(
                            div()
                                .w_full()
                                .h(px(h as f32))
                                .bg(rgb(if is_sel { p.text } else { color_hex }))
                                .rounded_sm(),
                        ),
                );
            }
            div().flex().flex_col().gap_1().child(bars).child(
                div()
                    .text_xs()
                    .text_color(rgb(if hover_idx.is_some() {
                        color_hex
                    } else {
                        p.text_muted
                    }))
                    .child(readout),
            )
        };

        let dl_spark_el = make_hover_spark(true, &dl_samples, p.download, self.dl_hover_idx, cx);
        let ul_spark_el = make_hover_spark(false, &ul_samples, p.upload, self.ul_hover_idx, cx);

        let hero_grid = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_4()
            .child(
                card_shell(p)
                    .flex_1()
                    .min_w(px(280.))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(metric_readout(
                        p,
                        t(lang, "Unduh (↓)", "Download (↓)"),
                        format_speed(s.tick.download_bps, unit, dec),
                        format!(
                            "{}: {}  ·  {}: {}",
                            t(lang, "Sesi ini", "Session"),
                            format_bytes_decimal(s.session_down_bytes),
                            t(lang, "Puncak", "Peak"),
                            format_speed(dl_peak, unit, dec)
                        ),
                        p.download,
                    ))
                    .child(dl_spark_el),
            )
            .child(
                card_shell(p)
                    .flex_1()
                    .min_w(px(280.))
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(metric_readout(
                        p,
                        t(lang, "Unggah (↑)", "Upload (↑)"),
                        format_speed(s.tick.upload_bps, unit, dec),
                        format!(
                            "{}: {}  ·  {}: {}",
                            t(lang, "Sesi ini", "Session"),
                            format_bytes_decimal(s.session_up_bytes),
                            t(lang, "Puncak", "Peak"),
                            format_speed(ul_peak, unit, dec)
                        ),
                        p.upload,
                    ))
                    .child(ul_spark_el),
            );

        let bloat_text = s
            .last_result
            .as_ref()
            .and_then(|r| {
                let idle = r.ping_ms?;
                let loaded = r.loaded_ping_ms?;
                let delta = (loaded - idle).max(0.0);
                Some(format!(
                    "{} (+{delta:.0} ms)",
                    bloat_label(lang, bufferbloat_grade(idle, loaded))
                ))
            })
            .unwrap_or_else(|| "N/A".to_owned());

        let bento3 = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_4()
            .items_stretch()
            .child(
                card_shell(p)
                    .flex_1()
                    .min_w(px(260.))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(t(lang, "Ping & Kelancaran", "Ping & Responsiveness")),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .child(
                                        s.ping_result
                                            .as_ref()
                                            .map(|r| r.target.clone())
                                            .unwrap_or_else(|| "1.1.1.1".to_owned()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .font_family(NUMERIC_FONT)
                            .text_2xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(if s.ping_result.is_some() {
                                p.text
                            } else {
                                p.text_muted
                            }))
                            .child(if s.ping_result.is_some() {
                                format_ms(s.ping_result.as_ref().and_then(|r| r.avg_ms))
                            } else {
                                t(lang, "Belum diuji", "Not tested").to_owned()
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(kv_row(
                                p,
                                t(lang, "Variasi", "Jitter"),
                                s.ping_result
                                    .as_ref()
                                    .and_then(|r| r.jitter_ms)
                                    .map(|v| format!("{v:.1} ms"))
                                    .unwrap_or_else(|| "N/A".to_owned()),
                            ))
                            .child(kv_row(
                                p,
                                t(lang, "Data hilang", "Packet loss"),
                                s.ping_result
                                    .as_ref()
                                    .map(|r| format!("{:.1}%", r.loss_percent))
                                    .unwrap_or_else(|| "N/A".to_owned()),
                            ))
                            .child(kv_row(
                                p,
                                t(lang, "Stabilitas beban", "Loaded delay"),
                                bloat_text,
                            )),
                    ),
            )
            .child(
                card_shell(p)
                    .flex_1()
                    .min_w(px(260.))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(t(lang, "Pemakaian & Kuota", "Usage & Quota")),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .child(t(lang, "Data Windows", "Windows Adapter")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .font_family(NUMERIC_FONT)
                                    .text_2xl()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(p.text))
                                    .child(format_bytes_decimal(win_total_bytes)),
                            )
                            .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                                lang,
                                "Total Windows sejak PC menyala",
                                "Total Windows bytes since boot",
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(kv_row(
                                p,
                                t(lang, "Bulan ini / batas", "Month / limit"),
                                format!(
                                    "{} / {}",
                                    format_bytes_decimal(used_month),
                                    if limit == 0 {
                                        t(lang, "Bebas", "None").to_owned()
                                    } else {
                                        format_bytes_decimal(limit)
                                    }
                                ),
                            ))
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
                                t(lang, "Perkiraan 30 hari", "30-day estimate"),
                                format_bytes_decimal(projected_month),
                            ))
                            .child(kv_row(
                                p,
                                t(lang, "Hari ini", "Today"),
                                format!(
                                    "↓ {} / ↑ {}",
                                    format_bytes_decimal(today_down),
                                    format_bytes_decimal(today_up)
                                ),
                            )),
                    ),
            )
            .child(
                card_shell(p)
                    .flex_1()
                    .min_w(px(260.))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(t(lang, "Alat Cepat", "Quick Tools")),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .child(t(lang, "Tanpa Admin", "No admin needed")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_1()
                            .child(
                                Button::new("qt-conn")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Koneksi", "Sockets"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.proc_tab = 1;
                                        this.on_nav_clicked(Page::ActiveProcess, cx);
                                    })),
                            )
                            .child(
                                Button::new("qt-trace")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Rute", "Trace"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.tools_tab = 1;
                                        this.on_nav_clicked(Page::NetworkTools, cx);
                                    })),
                            )
                            .child(
                                Button::new("qt-dns")
                                    .outline()
                                    .compact()
                                    .label("DNS")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.tools_tab = 2;
                                        this.on_nav_clicked(Page::NetworkTools, cx);
                                    })),
                            )
                            .child(
                                Button::new("qt-lan")
                                    .outline()
                                    .compact()
                                    .label("LAN")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.wifi_tab = 2;
                                        this.on_nav_clicked(Page::WiFi, cx);
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| {
                                            s.lan_scanning = true;
                                            s.send(UiCommand::ScanLanDevices);
                                        });
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(kv_row(
                                p,
                                t(lang, "Koneksi aktif", "Open sockets"),
                                if s.connections.is_empty() {
                                    t(lang, "Buka tab", "View tab").to_owned()
                                } else {
                                    s.connections.len().to_string()
                                },
                            ))
                            .child(kv_row(
                                p,
                                t(lang, "Perangkat LAN", "LAN devices"),
                                if s.lan_devices.is_empty() {
                                    t(lang, "Belum dipindai", "Not scanned").to_owned()
                                } else {
                                    s.lan_devices.len().to_string()
                                },
                            ))
                            .child(kv_row(
                                p,
                                t(lang, "CPU / RAM PC", "PC CPU / RAM"),
                                if s.ram_percent <= 0.0 {
                                    "-".to_owned()
                                } else {
                                    format!("{:.0}% / {:.0}%", s.cpu_percent, s.ram_percent)
                                },
                            )),
                    ),
            );

        let widget_strip = card_shell(p)
            .w_full()
            .min_w_0()
            .py_3()
            .flex()
            .flex_row()
            .flex_wrap()
            .justify_between()
            .items_center()
            .gap_2()
            .child(div().min_w_0().text_xs().text_color(rgb(p.text_muted)).child(t(
                lang,
                "Widget mini siap pakai · Seret bebas · Ctrl+Scroll ubah ukuran · Ctrl+Alt+W tampil/sembunyi",
                "Compact floating widget · Drag freely · Ctrl+Scroll resizes · Ctrl+Alt+W toggles",
            )))
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_1()
                    .child(
                        Button::new("dash-w-sm")
                            .compact()
                            .when(s.settings.widget.scale_percent <= 80, |b| {
                                b.info().aria_selected(true)
                            })
                            .when(s.settings.widget.scale_percent > 80, |b| b.outline())
                            .label("XS")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.read(cx).send(UiCommand::SetWidgetScale(75));
                            })),
                    )
                    .child(
                        Button::new("dash-w-md")
                            .compact()
                            .when(
                                (81..=95).contains(&s.settings.widget.scale_percent),
                                |b| b.info().aria_selected(true),
                            )
                            .when(
                                !(81..=95).contains(&s.settings.widget.scale_percent),
                                |b| b.outline(),
                            )
                            .label("S")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.read(cx).send(UiCommand::SetWidgetScale(85));
                            })),
                    )
                    .child(
                        Button::new("dash-w-lg")
                            .compact()
                            .when(s.settings.widget.scale_percent > 95, |b| {
                                b.info().aria_selected(true)
                            })
                            .when(s.settings.widget.scale_percent <= 95, |b| b.outline())
                            .label("M")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.read(cx).send(UiCommand::SetWidgetScale(100));
                            })),
                    )
                    .child(
                        Button::new("open-widget-custom")
                            .outline()
                            .compact()
                            .label(t(lang, "Atur Widget", "Customize"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings_tab = 0;
                                this.on_nav_clicked(Page::Settings, cx);
                            })),
                    ),
            );

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(health_strip)
            .child(hero_grid)
            .child(bento3)
            .child(widget_strip)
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
            _ => s
                .last_result
                .as_ref()
                .map(|r| format_mbps(r.download_bps))
                .unwrap_or_else(|| "-".to_owned()),
        };
        let ul_display = match pr.phase {
            SpeedTestPhase::Upload => format_mbps(pr.average_bps.max(pr.current_bps)),
            _ => s
                .last_result
                .as_ref()
                .map(|r| format_mbps(r.upload_bps))
                .unwrap_or_else(|| "-".to_owned()),
        };
        let dl_peak = if pr.phase == SpeedTestPhase::Download {
            pr.best_bps
        } else {
            s.last_result
                .as_ref()
                .map(|r| r.download_peak_bps)
                .unwrap_or(0)
        };
        let ul_peak = if pr.phase == SpeedTestPhase::Upload {
            pr.best_bps
        } else {
            s.last_result
                .as_ref()
                .map(|r| r.upload_peak_bps)
                .unwrap_or(0)
        };
        let dl_trace: Vec<u64> = if !pr.download_samples.is_empty() && s.speedtest_running {
            pr.download_samples.clone()
        } else {
            s.last_result
                .as_ref()
                .map(|r| r.download_samples.clone())
                .unwrap_or_default()
        };
        let ul_trace: Vec<u64> = if !pr.upload_samples.is_empty() && s.speedtest_running {
            pr.upload_samples.clone()
        } else {
            s.last_result
                .as_ref()
                .map(|r| r.upload_samples.clone())
                .unwrap_or_default()
        };
        let ping_avg = if s.speedtest_running {
            pr.ping_ms
        } else {
            s.last_result.as_ref().and_then(|r| r.ping_ms)
        };
        let ping_min = if s.speedtest_running {
            pr.ping_min_ms
        } else {
            s.last_result.as_ref().and_then(|r| r.ping_min_ms)
        };
        let ping_max = if s.speedtest_running {
            pr.ping_max_ms
        } else {
            s.last_result.as_ref().and_then(|r| r.ping_max_ms)
        };
        let ping_p95 = if s.speedtest_running {
            pr.ping_p95_ms
        } else {
            s.last_result.as_ref().and_then(|r| r.ping_p95_ms)
        };
        let ping_sent = if s.speedtest_running {
            pr.ping_sent
        } else {
            s.last_result.as_ref().map(|r| r.ping_sent).unwrap_or(0)
        };
        let ping_recv = if s.speedtest_running {
            pr.ping_received
        } else {
            s.last_result.as_ref().map(|r| r.ping_received).unwrap_or(0)
        };
        let jit = if s.speedtest_running {
            pr.jitter_ms
        } else {
            s.last_result.as_ref().and_then(|r| r.jitter_ms)
        };
        let loss = if s.speedtest_running {
            pr.packet_loss_pct
        } else {
            s.last_result.as_ref().and_then(|r| r.packet_loss_pct)
        };
        let dl_loaded = if s.speedtest_running {
            pr.download_loaded_ping_ms.or(pr.loaded_ping_ms)
        } else {
            s.last_result
                .as_ref()
                .and_then(|r| r.download_loaded_ping_ms.or(r.loaded_ping_ms))
        };
        let ul_loaded = if s.speedtest_running {
            pr.upload_loaded_ping_ms
        } else {
            s.last_result.as_ref().and_then(|r| r.upload_loaded_ping_ms)
        };
        let dns_ms = if s.speedtest_running {
            pr.dns_lookup_ms
        } else {
            s.last_result.as_ref().and_then(|r| r.dns_lookup_ms)
        };
        let ttfb_ms = if s.speedtest_running {
            pr.ttfb_ms
        } else {
            s.last_result.as_ref().and_then(|r| r.ttfb_ms)
        };
        let srv_label = if !pr.server_label.is_empty() {
            pr.server_label.clone()
        } else {
            s.last_result
                .as_ref()
                .map(|r| r.server_label.clone())
                .unwrap_or_else(|| "speed.cloudflare.com".to_owned())
        };
        let srv_ip = if s.speedtest_running {
            pr.server_ip.clone()
        } else {
            s.last_result.as_ref().and_then(|r| r.server_ip.clone())
        };
        let srv_pop = if s.speedtest_running {
            pr.server_pop.clone()
        } else {
            s.last_result.as_ref().and_then(|r| r.server_pop.clone())
        };
        let srv_proto = if s.speedtest_running {
            pr.protocol.clone()
        } else {
            s.last_result.as_ref().and_then(|r| r.protocol.clone())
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
            .flex_wrap()
            .gap_3()
            .items_center()
            .child(
                Button::new("speedtest-start")
                    .primary()
                    .label(if s.speedtest_running {
                        t(lang, "Sedang menguji...", "Testing...")
                    } else {
                        t(lang, "Mulai Tes Lengkap", "Start Full Test")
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
                .w_full()
                .min_w_0()
                .p_3()
                .rounded_sm()
                .bg(rgb(p.tag_err.bg))
                .border_1()
                .border_color(rgb(p.tag_err.fg))
                .text_sm()
                .text_color(rgb(p.tag_err.fg))
                .child(format!(
                    "{}: {e}",
                    t(
                        lang,
                        "Tes tidak dapat diselesaikan",
                        "Could not finish test"
                    )
                ))
        });

        let bloat_display = |loaded: Option<f64>| match (ping_avg, loaded) {
            (Some(idle), Some(ld)) => {
                let delta = (ld - idle).max(0.0);
                format!(
                    "{:.1} ms (+{delta:.0} ms · {})",
                    ld,
                    bloat_label(lang, bufferbloat_grade(idle, ld))
                )
            }
            (None, Some(ld)) => format!("{ld:.1} ms"),
            _ => "-".to_owned(),
        };

        let readiness_el = s.last_result.as_ref().map(|r| {
            let input = QualityInputs {
                ping_ms: r.ping_ms.unwrap_or(0.0),
                jitter_ms: r.jitter_ms.unwrap_or(0.0),
                loss_percent: r.packet_loss_pct.unwrap_or(0.0),
                download_mbps: r.download_mbps(),
                upload_mbps: r.upload_mbps(),
            };
            let verdicts = evaluate_services(input);
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_row()
                .flex_wrap()
                .gap_3()
                .children(verdicts.into_iter().map(|v| {
                    let (rating_text, colors) = rating_label_and_colors(lang, v.rating, p);
                    let reasons_text = v
                        .reasons
                        .iter()
                        .map(|c| reason_label(lang, *c))
                        .collect::<Vec<_>>()
                        .join(", ");
                    card_shell(p)
                        .flex_1()
                        .min_w(px(170.))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .justify_between()
                                .items_center()
                                .gap_2()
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
                }))
        });

        let detail_grid = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_4()
            .child(
                card_shell(p)
                    .flex_1()
                    .min_w(px(260.))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                        lang,
                        "Jeda, Jitter & Packet Loss",
                        "Latency, Jitter & Packet Loss",
                    )))
                    .child(kv_row(
                        p,
                        t(lang, "Ping rata-rata", "Ping average"),
                        format_ms(ping_avg),
                    ))
                    .child(kv_row(
                        p,
                        t(lang, "Min / Maks / P95", "Min / Max / P95"),
                        format!(
                            "{} / {} / {}",
                            format_ms(ping_min),
                            format_ms(ping_max),
                            format_ms(ping_p95)
                        ),
                    ))
                    .child(kv_row(p, t(lang, "Jitter", "Jitter"), format_ms(jit)))
                    .child(kv_row(
                        p,
                        t(lang, "Packet loss", "Packet loss"),
                        match (loss, ping_sent) {
                            (Some(pct), n) if n > 0 => {
                                format!("{pct:.1}% ({ping_recv}/{n} ok)")
                            }
                            (Some(pct), _) => format!("{pct:.1}%"),
                            _ => "-".to_owned(),
                        },
                    ))
                    .child(kv_row(
                        p,
                        t(
                            lang,
                            "Jeda saat unduh (Bufferbloat)",
                            "Download loaded ping",
                        ),
                        bloat_display(dl_loaded),
                    ))
                    .child(kv_row(
                        p,
                        t(lang, "Jeda saat unggah (Bufferbloat)", "Upload loaded ping"),
                        bloat_display(ul_loaded),
                    )),
            )
            .child(
                card_shell(p)
                    .flex_1()
                    .min_w(px(260.))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                        lang,
                        "Server Target & Jalur Tes",
                        "Target Server & Test Path",
                    )))
                    .child(kv_row(p, t(lang, "Host server", "Server host"), srv_label))
                    .child(kv_row(
                        p,
                        t(lang, "Alamat IP server", "Server IP"),
                        srv_ip.unwrap_or_else(|| "-".to_owned()),
                    ))
                    .child(kv_row(
                        p,
                        t(lang, "Lokasi / PoP edge", "Edge PoP"),
                        srv_pop.unwrap_or_else(|| "-".to_owned()),
                    ))
                    .child(kv_row(
                        p,
                        t(lang, "Protokol HTTP", "HTTP protocol"),
                        srv_proto.unwrap_or_else(|| "-".to_owned()),
                    ))
                    .child(kv_row(
                        p,
                        t(lang, "Waktu cari DNS", "DNS lookup"),
                        format_ms(dns_ms),
                    ))
                    .child(kv_row(
                        p,
                        t(lang, "Respon awal (TTFB)", "First byte (TTFB)"),
                        format_ms(ttfb_ms),
                    )),
            );

        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(page_intro(
                        p,
                        t(
                            lang,
                            "Mengukur unduh, unggah, ping, jitter, packet loss, DNS & beban dari 22+ sumber publik (Cloudflare, Hetzner, Linode, DigitalOcean, OVH, CacheFly, Tele2) atau URL kustom.",
                            "Measures download, upload, ping, jitter, packet loss, DNS & loaded latency across 22+ public sources (Cloudflare, Hetzner, Linode, DigitalOcean, OVH, CacheFly, Tele2) or a custom URL.",
                        ),
                    ))
                    .child(badge(phase_label_friendly(lang, pr.phase), status_tag)),
            )
            .child(
                card_shell(p)
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("speedtest-source-cycle")
                                    .outline()
                                    .compact()
                                    .label(format!(
                                        "◈ {}  ▾",
                                        s.speedtest_sources
                                            .iter()
                                            .find(|src| src.id == s.settings.speedtest_source_id)
                                            .map(|src| src.name.as_str())
                                            .unwrap_or("Auto")
                                    ))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, cx| {
                                            let list = &s.speedtest_sources;
                                            let idx = list
                                                .iter()
                                                .position(|src| src.id == s.settings.speedtest_source_id)
                                                .unwrap_or(0);
                                            let next = &list[(idx + 1) % list.len()];
                                            let id = next.id.clone();
                                            s.update_settings(cx, |cfg| {
                                                cfg.speedtest_source_id = id.clone();
                                            });
                                            s.send(UiCommand::SelectSpeedTestSource(id));
                                        });
                                    })),
                            )
                            .child(badge(
                                format!("{} sumber · {} stream", s.speedtest_sources.len(), s.settings.speedtest_streams),
                                p.tag_info,
                            ))
                            .child(
                                Button::new("speedtest-streams-btn")
                                    .outline()
                                    .compact()
                                    .label("Streams +")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, cx| {
                                            let next = (s.settings.speedtest_streams % 8) + 1;
                                            s.update_settings(cx, |cfg| cfg.speedtest_streams = next);
                                            s.send(UiCommand::SetSpeedTestStreams(next));
                                        });
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                Button::new("speedtest-rank-sources")
                                    .outline()
                                    .compact()
                                    .disabled(s.speedtest_ranking)
                                    .label(if s.speedtest_ranking {
                                        t(lang, "Mengukur latensi...", "Ranking...")
                                    } else {
                                        t(lang, "Ukur Latensi Semua Sumber", "Rank All Sources")
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.state.update(cx, |s, _| {
                                            s.speedtest_ranking = true;
                                            s.send(UiCommand::RankSpeedTestSources);
                                        });
                                    })),
                            )
                            .when(!s.speedtest_latencies.is_empty(), |d| {
                                let best = s
                                    .speedtest_latencies
                                    .iter()
                                    .filter_map(|(id, lat)| lat.map(|ms| (id.as_str(), ms)))
                                    .min_by(|a, b| a.1.total_cmp(&b.1));
                                d.child(
                                    div().text_xs().text_color(rgb(p.text_muted)).child(
                                        match best {
                                            Some((id, ms)) => format!(
                                                "{} {id} · {ms:.0} ms",
                                                t(lang, "Tercepat:", "Fastest:")
                                            ),
                                            None => t(lang, "Belum ada hasil latensi", "No latency results yet").to_owned(),
                                        },
                                    ),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_4()
                    .child(
                        card_shell(p)
                            .flex_1()
                            .min_w(px(260.))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(metric_readout(
                                p,
                                text(lang, StrKey::Download),
                                dl_display,
                                format!(
                                    "{}: {}  ·  {}: {}",
                                    t(lang, "Puncak", "Peak"),
                                    if dl_peak > 0 {
                                        format_mbps(dl_peak)
                                    } else {
                                        "-".to_owned()
                                    },
                                    t(lang, "Data", "Data"),
                                    s.last_result
                                        .as_ref()
                                        .filter(|_| !s.speedtest_running)
                                        .map(|r| format_bytes_iec(r.download_bytes))
                                        .unwrap_or_else(|| format_bytes_iec(pr.bytes_transferred)),
                                ),
                                p.download,
                            ))
                            .child(sparkline(p, &dl_trace, p.download, 68.0)),
                    )
                    .child(
                        card_shell(p)
                            .flex_1()
                            .min_w(px(260.))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(metric_readout(
                                p,
                                text(lang, StrKey::Upload),
                                ul_display,
                                format!(
                                    "{}: {}  ·  {}: {}",
                                    t(lang, "Puncak", "Peak"),
                                    if ul_peak > 0 {
                                        format_mbps(ul_peak)
                                    } else {
                                        "-".to_owned()
                                    },
                                    t(lang, "Data", "Data"),
                                    s.last_result
                                        .as_ref()
                                        .filter(|_| !s.speedtest_running)
                                        .map(|r| format_bytes_iec(r.upload_bytes))
                                        .unwrap_or_else(|| {
                                            if pr.phase == SpeedTestPhase::Upload {
                                                format_bytes_iec(pr.bytes_transferred)
                                            } else {
                                                "-".to_owned()
                                            }
                                        }),
                                ),
                                p.upload,
                            ))
                            .child(sparkline(p, &ul_trace, p.upload, 68.0)),
                    ),
            )
            .child(
                card_shell(p)
                    .w_full()
                    .min_w_0()
                    .py_3()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap_3()
                    .child(action_buttons)
                    .child(
                        div()
                            .font_family(NUMERIC_FONT)
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(format!(
                                "{}: {}  ·  {}: {:.1} {}  ·  {}: {}",
                                t(lang, "Saat ini", "Now"),
                                format_speed(live_speed, unit, dec),
                                t(lang, "Durasi", "Elapsed"),
                                pr.elapsed_ms as f64 / 1000.0,
                                t(lang, "dtk", "s"),
                                t(lang, "Terpakai", "Transferred"),
                                format_bytes_iec(pr.bytes_transferred),
                            )),
                    ),
            )
            .children(error_el)
            .child(detail_grid)
            .children(readiness_el)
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
            .flex()
            .flex_col()
            .gap_3()
            .child(section_header(
                p,
                text(lang, StrKey::NavAdapterConfig),
                t(
                    lang,
                    "Otomatis memilih Wi-Fi atau kabel yang sedang dipakai agar angka kecepatan tidak terhitung ganda.",
                    "Automatically picks your active Wi-Fi or cable connection so traffic is not counted twice.",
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
                            .compact()
                            .label(t(lang, "Otomatis", "Automatic"))
                            .when(current_mode == AdapterMode::Auto, |b| {
                                b.info().aria_selected(true)
                            })
                            .when(current_mode != AdapterMode::Auto, |b| b.outline())
                            .on_click(cx.listener(|this, _, _, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, cx| {
                                    s.update_settings(cx, |st| st.monitoring.mode = AdapterMode::Auto)
                                });
                            })),
                    )
                    .child(
                        Button::new("mode-manual")
                            .compact()
                            .label(t(lang, "Pilih sendiri", "Manual"))
                            .when(current_mode == AdapterMode::Manual, |b| {
                                b.info().aria_selected(true)
                            })
                            .when(current_mode != AdapterMode::Manual, |b| b.outline())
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
                            .compact()
                            .label(t(lang, "Gabung semua", "All active"))
                            .when(current_mode == AdapterMode::All, |b| {
                                b.info().aria_selected(true)
                            })
                            .when(current_mode != AdapterMode::All, |b| b.outline())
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
                            .child(div().text_sm().child(t(lang, "Abaikan VPN", "Skip VPN"))),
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
                                    .child(t(lang, "Abaikan jaringan virtual", "Skip virtual")),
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
                            .compact()
                            .label(t(lang, "Hanya yang aktif", "Connected only"))
                            .when(up_only, |b| b.info().aria_selected(true))
                            .when(!up_only, |b| b.outline())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.adapters_up_only = true;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("filter-all")
                            .compact()
                            .label(t(lang, "Semua", "All"))
                            .when(!up_only, |b| b.info().aria_selected(true))
                            .when(up_only, |b| b.outline())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.adapters_up_only = false;
                                cx.notify();
                            })),
                    )
                    .child(div().ml_2().text_xs().text_color(rgb(p.text_muted)).child(
                        format!(
                            "{} {} {}",
                            visible.len(),
                            t(lang, "dari", "of"),
                            s.adapters.len()
                        ),
                    )),
            );

        let rows: Vec<AnyElement> = visible
            .iter()
            .enumerate()
            .map(|(idx, a)| {
                let id_for_select = a.id.clone();
                let mac_for_copy = a.mac.clone();
                let status_tag = if a.is_up {
                    badge(t(lang, "Aktif", "On"), p.tag_ok)
                } else {
                    badge(t(lang, "Mati", "Off"), p.tag_err)
                };
                div()
                    .id(("adapter-row", idx))
                    .flex()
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
                                            .child(a.name.clone()),
                                    )
                                    .child(status_tag)
                                    .child(badge(a.kind_label.clone(), p.tag_neutral))
                                    .when(a.is_default_route, |d| {
                                        d.child(badge(t(lang, "Utama", "Primary"), p.tag_info))
                                    })
                                    .when(a.is_selected, |d| {
                                        d.child(badge(t(lang, "Dipantau", "Tracking"), p.tag_ok))
                                    })
                                    .when(a.is_up, |d| {
                                        d.child(
                                            div()
                                                .font_family(NUMERIC_FONT)
                                                .text_xs()
                                                .text_color(rgb(p.download))
                                                .child(format!(
                                                    "↓ {}",
                                                    format_speed(
                                                        a.rx_bps,
                                                        s.settings.widget.speed_unit,
                                                        s.settings.widget.decimals
                                                    )
                                                )),
                                        )
                                        .child(
                                            div()
                                                .font_family(NUMERIC_FONT)
                                                .text_xs()
                                                .text_color(rgb(p.upload))
                                                .child(format!(
                                                    "↑ {}",
                                                    format_speed(
                                                        a.tx_bps,
                                                        s.settings.widget.speed_unit,
                                                        s.settings.widget.decimals
                                                    )
                                                )),
                                        )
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
                                            .label(t(lang, "Salin alamat fisik", "Copy MAC"))
                                            .on_click(
                                                move |_ev: &ClickEvent,
                                                      _w: &mut Window,
                                                      cx: &mut App| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(
                                                            mac_for_copy.clone(),
                                                        ),
                                                    );
                                                },
                                            ),
                                    )
                                    .child(
                                        Button::new(("select-nic", idx))
                                            .outline()
                                            .compact()
                                            .label(t(lang, "Pantau ini", "Track this"))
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
                            .child(format!(
                                "{}: {} Mbps",
                                t(lang, "Kecepatan", "Speed"),
                                a.link_mbps
                            ))
                            .child(format!(
                                "{}: {}",
                                t(lang, "Masuk", "In"),
                                format_bytes_iec(a.rx_bytes)
                            ))
                            .child(format!(
                                "{}: {}",
                                t(lang, "Keluar", "Out"),
                                format_bytes_iec(a.tx_bytes)
                            ))
                            .child(format!("MAC: {}", a.mac)),
                    )
                    .into_any_element()
            })
            .collect();

        div().flex().flex_col().gap_4().child(controls).child(
            card_shell(p)
                .flex_col()
                .when(rows.is_empty(), |d| {
                    d.child(div().text_sm().text_color(rgb(p.text_muted)).child(
                        if s.adapters.is_empty() {
                            t(
                                lang,
                                "Sedang membaca daftar koneksi...",
                                "Reading your connections...",
                            )
                        } else {
                            t(
                                lang,
                                "Tidak ada koneksi aktif. Pilih Semua untuk melihat seluruh daftar.",
                                "No active connections. Click All to see the full list.",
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
                            .flex_1()
                            .font_weight(if a.is_selected {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(rgb(if a.is_selected { p.accent } else { p.text }))
                            .child(a.name.clone()),
                    )
                    .child(div().w(px(58.)).child(if a.is_up {
                        badge(t(lang, "Aktif", "On"), p.tag_ok)
                    } else {
                        badge(t(lang, "Mati", "Off"), p.tag_err)
                    }))
                    .child(
                        div()
                            .w(px(96.))
                            .text_color(rgb(p.text_muted))
                            .child(a.kind_label.clone()),
                    )
                    .child(
                        div()
                            .w(px(86.))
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
                    .into_any_element()
            })
            .collect();

        div()
            .flex()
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
                            "Ringkasan seluruh koneksi Wi-Fi, kabel, dan virtual di komputer ini.",
                            "Summary of Wi-Fi, cable, and virtual connections on this PC.",
                        ),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(
                                Button::new("if-filter-up")
                                    .compact()
                                    .label(t(lang, "Aktif saja", "Connected"))
                                    .when(up_only, |b| b.info().aria_selected(true))
                                    .when(!up_only, |b| b.outline())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.adapters_up_only = true;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("if-filter-all")
                                    .compact()
                                    .label(t(lang, "Semua", "All"))
                                    .when(!up_only, |b| b.info().aria_selected(true))
                                    .when(up_only, |b| b.outline())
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
                        t(lang, "Ditemukan", "Total found"),
                        s.adapters.len().to_string(),
                        t(lang, "Semua koneksi", "All connections"),
                    )))
                    .child(div().flex_1().child(compact_metric_cell(
                        p,
                        t(lang, "Sedang aktif", "Connected now"),
                        up_count.to_string(),
                        t(lang, "Siap dipakai", "Ready to use"),
                    ))),
            )
            .child(
                card_shell(p)
                    .flex()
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
                            .child(div().flex_1().child(t(lang, "Nama", "Name")))
                            .child(div().w(px(58.)).child(t(lang, "Status", "Status")))
                            .child(div().w(px(96.)).child(t(lang, "Jenis", "Type")))
                            .child(div().w(px(86.)).child(t(lang, "Kecepatan", "Speed")))
                            .child(div().w(px(92.)).child(t(lang, "Masuk", "In")))
                            .child(div().w(px(92.)).child(t(lang, "Keluar", "Out"))),
                    )
                    .when(rows.is_empty(), |d| {
                        d.child(
                            div()
                                .py_4()
                                .text_sm()
                                .text_color(rgb(p.text_muted))
                                .child(t(
                                    lang,
                                    "Tidak ada koneksi yang cocok.",
                                    "No connections match this filter.",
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
        let win_down: u64 = s
            .adapters
            .iter()
            .filter(|a| a.is_selected)
            .map(|a| a.rx_bytes)
            .sum();
        let win_up: u64 = s
            .adapters
            .iter()
            .filter(|a| a.is_selected)
            .map(|a| a.tx_bytes)
            .sum();
        let used_month: u64 = s
            .usage_days
            .iter()
            .map(|(_, d, u)| d.saturating_add(*u))
            .sum();
        let total_dl_days: u64 = s.usage_days.iter().map(|(_, d, _)| *d).sum();
        let total_ul_days: u64 = s.usage_days.iter().map(|(_, _, u)| *u).sum();
        let dl_share_pct = if used_month > 0 {
            total_dl_days as f64 * 100.0 / used_month as f64
        } else {
            50.0
        };
        let peak_day = s
            .usage_days
            .iter()
            .max_by_key(|(_, d, u)| d.saturating_add(*u))
            .map(|(date, d, u)| (date.clone(), d.saturating_add(*u)));
        let avg_daily = used_month as f64 / s.usage_days.len().max(1) as f64;
        let forecast_30d = (avg_daily * 30.0) as u64;

        let tabs = div().flex().flex_row().gap_2().children(
            [
                (0u8, t(lang, "Harian", "Daily")),
                (1, t(lang, "24 Jam", "Hourly")),
                (2, t(lang, "Per Koneksi", "By Connection")),
            ]
            .into_iter()
            .map(|(tab_id, lbl)| {
                Button::new(("usage-tab", tab_id as usize))
                    .compact()
                    .label(lbl)
                    .when(self.usage_tab == tab_id, |b| b.info().aria_selected(true))
                    .when(self.usage_tab != tab_id, |b| b.outline())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.usage_tab = tab_id;
                        this.usage_hover_idx = None;
                        cx.notify();
                    }))
            }),
        );

        let body_card: AnyElement = match self.usage_tab {
            1 => {
                let items: Vec<_> = s
                    .usage_hourly
                    .iter()
                    .rev()
                    .take(24)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                let max_h = items
                    .iter()
                    .map(|(_, d, u)| d.saturating_add(*u))
                    .max()
                    .unwrap_or(1)
                    .max(1);
                let hover_note = match self.usage_hover_idx.and_then(|i| items.get(i)) {
                    Some((k, d, u)) => format!(
                        "{k}  ·  ↓ {}  ·  ↑ {}  ·  Total {}",
                        format_bytes_decimal(*d),
                        format_bytes_decimal(*u),
                        format_bytes_decimal(d.saturating_add(*u))
                    ),
                    None => t(
                        lang,
                        "Arahkan kursor ke batang jam untuk rincian unduh/unggah",
                        "Hover an hour bar for download/upload breakdown",
                    )
                    .to_owned(),
                };
                let hbars: Vec<AnyElement> = items
                    .iter()
                    .enumerate()
                    .map(|(idx, (key, d, u))| {
                        let total = d.saturating_add(*u);
                        let ratio = (total as f64 / max_h as f64).clamp(0.0, 1.0);
                        let bar_h = (4.0 + ratio * 100.0) as f32;
                        let lbl = key.split('T').nth(1).unwrap_or(key.as_str()).to_owned();
                        let sel = self.usage_hover_idx == Some(idx);
                        div()
                            .id(("usage-hr-bar", idx))
                            .flex()
                            .flex_col()
                            .flex_1()
                            .items_center()
                            .gap_1()
                            .cursor_pointer()
                            .on_hover(cx.listener(move |this, hovered: &bool, _w, cx| {
                                if *hovered && this.usage_hover_idx != Some(idx) {
                                    this.usage_hover_idx = Some(idx);
                                    cx.notify();
                                } else if !*hovered && this.usage_hover_idx == Some(idx) {
                                    this.usage_hover_idx = None;
                                    cx.notify();
                                }
                            }))
                            .child(
                                div()
                                    .w(px(14.))
                                    .h(px(bar_h))
                                    .bg(rgb(if sel { p.download } else { p.accent }))
                                    .rounded_sm(),
                            )
                            .child(div().text_xs().text_color(rgb(p.text_muted)).child(lbl))
                            .into_any_element()
                    })
                    .collect();
                card_shell(p)
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                        lang,
                        "Pemakaian per jam (hingga 24 jam terakhir)",
                        "Hourly usage (up to last 24 hours)",
                    )))
                    .child(
                        div()
                            .font_family(NUMERIC_FONT)
                            .text_xs()
                            .text_color(rgb(if self.usage_hover_idx.is_some() {
                                p.accent
                            } else {
                                p.text_muted
                            }))
                            .child(hover_note),
                    )
                    .child(if hbars.is_empty() {
                        div()
                            .py_4()
                            .text_sm()
                            .text_color(rgb(p.text_muted))
                            .child(t(
                                lang,
                                "Belum ada data per jam. Biarkan aplikasi berjalan beberapa menit.",
                                "No hourly samples yet. Keep the app running to record.",
                            ))
                            .into_any_element()
                    } else {
                        div()
                            .flex()
                            .flex_row()
                            .items_end()
                            .gap_1()
                            .h(px(150.))
                            .children(hbars)
                            .into_any_element()
                    })
                    .into_any_element()
            }
            2 => {
                let rows: Vec<AnyElement> = s
                    .usage_per_adapter
                    .iter()
                    .enumerate()
                    .map(|(i, (name, d, u))| {
                        div()
                            .id(("usage-prof", i))
                            .flex()
                            .flex_row()
                            .justify_between()
                            .py_2()
                            .border_b_1()
                            .border_color(rgb(p.border_soft))
                            .child(div().flex_1().text_sm().child(name.clone()))
                            .child(
                                div()
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .text_color(rgb(p.download))
                                    .w(px(110.))
                                    .child(format!("↓ {}", format_bytes_decimal(*d))),
                            )
                            .child(
                                div()
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .text_color(rgb(p.upload))
                                    .w(px(110.))
                                    .child(format!("↑ {}", format_bytes_decimal(*u))),
                            )
                            .into_any_element()
                    })
                    .collect();
                card_shell(p)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                        lang,
                        "Pemakaian per koneksi / Wi-Fi",
                        "Usage by connection / Wi-Fi profile",
                    )))
                    .when(rows.is_empty(), |d| {
                        d.child(div().py_4().text_sm().text_color(rgb(p.text_muted)).child(t(
                            lang,
                            "Belum ada catatan per koneksi. Biarkan aplikasi berjalan untuk mulai mengelompokkan.",
                            "No per-connection usage yet. Leave the app running to classify usage.",
                        )))
                    })
                    .children(rows)
                    .into_any_element()
            }
            _ => {
                let items: Vec<_> = s
                    .usage_days
                    .iter()
                    .rev()
                    .take(14)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
                let max_day = items
                    .iter()
                    .map(|(_, d, u)| d.saturating_add(*u))
                    .max()
                    .unwrap_or(1)
                    .max(1);
                let hover_note = match self.usage_hover_idx.and_then(|i| items.get(i)) {
                    Some((date, down, up)) => format!(
                        "{date}  ·  ↓ {}  ·  ↑ {}  ·  Total {}",
                        format_bytes_decimal(*down),
                        format_bytes_decimal(*up),
                        format_bytes_decimal(down.saturating_add(*up))
                    ),
                    None => t(
                        lang,
                        "Arahkan kursor ke batang hari untuk rincian unduh/unggah",
                        "Hover a day bar for download/upload breakdown",
                    )
                    .to_owned(),
                };
                let bars: Vec<AnyElement> = items
                    .iter()
                    .enumerate()
                    .map(|(idx, (date, down, up))| {
                        let total = down.saturating_add(*up);
                        let ratio = (total as f64 / max_day as f64).clamp(0.0, 1.0);
                        let bar_h = (4.0 + ratio * 110.0) as f32;
                        let label = date.get(5..).unwrap_or(date.as_str()).to_owned();
                        let sel = self.usage_hover_idx == Some(idx);
                        div()
                            .id(("usage-day-bar", idx))
                            .flex()
                            .flex_col()
                            .flex_1()
                            .items_center()
                            .gap_1()
                            .cursor_pointer()
                            .on_hover(cx.listener(move |this, hovered: &bool, _w, cx| {
                                if *hovered && this.usage_hover_idx != Some(idx) {
                                    this.usage_hover_idx = Some(idx);
                                    cx.notify();
                                } else if !*hovered && this.usage_hover_idx == Some(idx) {
                                    this.usage_hover_idx = None;
                                    cx.notify();
                                }
                            }))
                            .child(
                                div()
                                    .text_xs()
                                    .font_family(NUMERIC_FONT)
                                    .text_color(rgb(p.text_muted))
                                    .child(format_bytes_decimal(total)),
                            )
                            .child(
                                div()
                                    .w(px(18.))
                                    .h(px(bar_h))
                                    .bg(rgb(if sel { p.download } else { p.accent }))
                                    .rounded_sm(),
                            )
                            .child(div().text_xs().text_color(rgb(p.text_muted)).child(label))
                            .into_any_element()
                    })
                    .collect();
                card_shell(p)
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                        lang,
                        "Pemakaian harian (14 hari terakhir)",
                        "Daily usage (last 14 recorded days)",
                    )))
                    .child(
                        div()
                            .font_family(NUMERIC_FONT)
                            .text_xs()
                            .text_color(rgb(if self.usage_hover_idx.is_some() {
                                p.accent
                            } else {
                                p.text_muted
                            }))
                            .child(hover_note),
                    )
                    .child(if bars.is_empty() {
                        div()
                            .py_4()
                            .text_sm()
                            .text_color(rgb(p.text_muted))
                            .child(t(
                                lang,
                                "Belum ada catatan harian. Biarkan aplikasi berjalan untuk mulai merekam.",
                                "No daily usage yet. Leave the app running to start recording.",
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
                    })
                    .into_any_element()
            }
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(page_intro(
                p,
                t(
                    lang,
                    "Total data dari adapter Windows (sejak PC menyala) dan catatan lokal harian, per jam, serta per koneksi.",
                    "Live Windows adapter totals (since boot) plus local daily, hourly, and per-connection history.",
                ),
            ))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(tabs)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_2()
                            .child(
                                Button::new("export-usage-csv")
                                    .primary()
                                    .compact()
                                    .label(t(lang, "Ekspor CSV", "Export CSV"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| s.send(UiCommand::ExportUsageCsv));
                                    })),
                            )
                            .child(
                                Button::new("clear-usage")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Bersihkan", "Clear"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| {
                                            s.send(UiCommand::ClearUsageHistory)
                                        });
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .gap_3()
                            .child(div().flex_1().min_w_0().child(compact_metric_cell(
                                p,
                                t(lang, "Total Windows (↓ / ↑)", "Windows Total (↓ / ↑)"),
                                format_bytes_decimal(win_down.saturating_add(win_up)),
                                format!(
                                    "↓ {} · ↑ {}",
                                    format_bytes_decimal(win_down),
                                    format_bytes_decimal(win_up)
                                ),
                            )))
                            .child(div().flex_1().min_w_0().child(compact_metric_cell(
                                p,
                                t(lang, "Sesi ini", "This session"),
                                format_bytes_decimal(
                                    s.session_down_bytes.saturating_add(s.session_up_bytes),
                                ),
                                format!(
                                    "↓ {} · ↑ {}",
                                    format_bytes_decimal(s.session_down_bytes),
                                    format_bytes_decimal(s.session_up_bytes)
                                ),
                            ))),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .gap_3()
                            .child(div().flex_1().min_w_0().child(compact_metric_cell(
                                p,
                                t(lang, "Tersimpan lokal", "Saved locally"),
                                format_bytes_decimal(
                                    s.usage_total_down.saturating_add(s.usage_total_up),
                                ),
                                t(lang, "Seluruh catatan", "All saved history"),
                            )))
                            .child(div().flex_1().min_w_0().child(compact_metric_cell(
                                p,
                                t(lang, "Perkiraan 30 hari", "30-day estimate"),
                                format_bytes_decimal(forecast_30d),
                                match &peak_day {
                                    Some((d, bytes)) => format!(
                                        "{}: {} ({d})",
                                        t(lang, "Puncak", "Peak"),
                                        format_bytes_decimal(*bytes)
                                    ),
                                    None => format!(
                                        "{} / {}",
                                        format_bytes_decimal(avg_daily as u64),
                                        t(lang, "hari", "day")
                                    ),
                                },
                            ))),
                    )
                    .child(
                        card_shell(p)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .justify_between()
                                    .items_center()
                                    .text_xs()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(p.download))
                                            .child(format!(
                                                "↓ {} ({dl_share_pct:.0}%)",
                                                format_bytes_decimal(total_dl_days)
                                            )),
                                    )
                                    .child(
                                        div()
                                            .text_color(rgb(p.text_muted))
                                            .child(t(lang, "Rasio Unduh / Unggah", "Download / Upload Split")),
                                    )
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(p.upload))
                                            .child(format!(
                                                "↑ {} ({:.0}%)",
                                                format_bytes_decimal(total_ul_days),
                                                (100.0 - dl_share_pct).max(0.0)
                                            )),
                                    ),
                            )
                            .child(progress_bar(p.upload, p.download, dl_share_pct)),
                    ),
            )
            .child(body_card)
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(p.card_alt))
                    .border_1()
                    .border_color(rgb(p.border_soft))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .text_xs()
                    .text_color(rgb(p.text_muted))
                    .child(t(
                        lang,
                        "Info Windows: \"Total Windows\" diambil langsung dari kartu jaringan sejak PC dinyalakan.",
                        "Windows note: \"Windows Total\" reads live network adapter counters since boot.",
                    ))
                    .child(t(
                        lang,
                        "Riwayat 30 hari per aplikasi di Pengaturan Windows dikunci izin Admin; aplikasi ini mencatat per jam, harian, dan per koneksi secara lokal tanpa Admin.",
                        "Windows Settings' 30-day per-app history requires Admin; this app records hourly, daily, and per-connection totals locally without Admin.",
                    )),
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
        let remaining_bytes = dp.monthly_limit_bytes.saturating_sub(used_month);
        let avg_daily_bytes = (used_month as f64 / s.usage_days.len().max(1) as f64) as u64;
        let today_days = jiff::Timestamp::now().as_second().div_euclid(86_400);
        let today_civil = speed_network_watch_core::dataplan::CivilDate::from_days(today_days);
        let (_, cycle_end) =
            speed_network_watch_core::dataplan::cycle_bounds(today_civil, dp.billing_day);
        let days_left = today_civil.days_until(cycle_end).max(1) as u64;
        let safe_daily_budget = if dp.monthly_limit_bytes > 0 {
            remaining_bytes / days_left
        } else {
            0
        };
        let projected_cycle = avg_daily_bytes.saturating_mul(30);

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(page_intro(
                p,
                t(
                    lang,
                    "Atur batas kuota bulanan dan pengingat agar tidak kaget kuota habis.",
                    "Set a monthly limit and get gentle reminders before running out.",
                ),
            ))
            .child(
                card_shell(p)
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                        lang,
                        "Batas kuota bulanan",
                        "Monthly data limit",
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .children(presets),
                    )
                    .child(div().pt_1().child(progress_bar(
                        p.card_alt,
                        if pct >= 90.0 { p.danger } else { p.accent },
                        pct,
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_3()
                            .child(div().flex_1().min_w(px(140.)).child(compact_metric_cell(
                                p,
                                t(lang, "Sisa kuota", "Remaining"),
                                if dp.monthly_limit_bytes == 0 {
                                    t(lang, "Tanpa batas", "Unlimited").to_owned()
                                } else {
                                    format_bytes_decimal(remaining_bytes)
                                },
                                format!("{days_left} {}", t(lang, "hari tersisa", "days left")),
                            )))
                            .child(div().flex_1().min_w(px(140.)).child(compact_metric_cell(
                                p,
                                t(lang, "Batas harian aman", "Safe daily budget"),
                                if dp.monthly_limit_bytes == 0 {
                                    "-".to_owned()
                                } else {
                                    format_bytes_decimal(safe_daily_budget)
                                },
                                t(lang, "per hari hingga reset", "per day until reset"),
                            )))
                            .child(div().flex_1().min_w(px(140.)).child(compact_metric_cell(
                                p,
                                t(lang, "Proyeksi 30 hari", "30-day projection"),
                                format_bytes_decimal(projected_cycle),
                                format!(
                                    "{} / {}",
                                    format_bytes_decimal(avg_daily_bytes),
                                    t(lang, "hari", "day")
                                ),
                            ))),
                    )
                    .child(kv_row(
                        p,
                        t(lang, "Terpakai / batas", "Used / limit"),
                        format!(
                            "{} / {} ({pct:.1}%)",
                            format_bytes_decimal(used_month),
                            if dp.monthly_limit_bytes == 0 {
                                t(lang, "Tanpa batas", "Unlimited").to_owned()
                            } else {
                                format_bytes_decimal(dp.monthly_limit_bytes)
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
                                "Tanggal reset tiap bulan:",
                                "Reset day each month:",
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
                    .flex()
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
                                "Ingatkan saat kuota hampir habis",
                                "Remind me when usage passes limits",
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(div().text_xs().text_color(rgb(p.text_muted)).child(
                                if dp.smart_alerts {
                                    t(lang, "Peringatan aktif di batas:", "Alerts trigger at:")
                                } else {
                                    t(
                                        lang,
                                        "Nonaktif (batas tersimpan):",
                                        "Paused (saved limits):",
                                    )
                                },
                            ))
                            .children([50u32, 75, 80, 90, 95, 100].into_iter().map(|t_pct| {
                                let enabled = dp.thresholds_percent.contains(&t_pct);
                                Button::new(("dp-thresh", t_pct as usize))
                                    .compact()
                                    .when(enabled, |b| b.info().aria_selected(true))
                                    .when(!enabled, |b| b.outline())
                                    .label(format!("{t_pct}%"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, cx| {
                                            s.update_settings(cx, |cfg| {
                                                let list = &mut cfg.data_plan.thresholds_percent;
                                                if let Some(pos) =
                                                    list.iter().position(|&v| v == t_pct)
                                                {
                                                    if list.len() > 1 {
                                                        list.remove(pos);
                                                    }
                                                } else {
                                                    list.push(t_pct);
                                                    list.sort_unstable();
                                                }
                                            });
                                        });
                                    }))
                            })),
                    ),
            )
            .child(crate::panels_v07::render_eta_calculator_card(
                p, lang, s, cx,
            ))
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
                    .flex()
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
                                "{}  ·  {}{}  ·  {} {}  ·  {} {}  ·  {} {}%",
                                format_duration_hms(Duration::from_millis(r.duration_ms)),
                                r.server_label,
                                r.server_pop
                                    .as_deref()
                                    .map(|c| format!(" ({c})"))
                                    .unwrap_or_default(),
                                t(lang, "Ping", "Ping"),
                                format_ms(r.ping_ms),
                                t(lang, "Beban", "Loaded"),
                                format_ms(r.download_loaded_ping_ms.or(r.loaded_ping_ms)),
                                t(lang, "Hilang", "Loss"),
                                r.packet_loss_pct
                                    .map(|x| format!("{x:.1}"))
                                    .unwrap_or_else(|| "-".to_owned()),
                            )),
                    )
                    .into_any_element()
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(page_intro(
                p,
                t(
                    lang,
                    "Semua hasil tes kecepatan disimpan di komputer Anda.",
                    "Past speed test results stay saved on your computer.",
                ),
            ))
            .child(
                card_shell(p)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(div().text_sm().text_color(rgb(p.text_muted)).child(format!(
                                "{} {}",
                                s.test_history.len(),
                                t(lang, "hasil", "results")
                            )))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .child(
                                        Button::new("export-history-csv")
                                            .outline()
                                            .compact()
                                            .disabled(s.test_history.is_empty())
                                            .label(t(lang, "Ekspor CSV", "Export CSV"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let st = this.state.clone();
                                                st.update(cx, |s, _| {
                                                    s.send(UiCommand::ExportHistoryCsv)
                                                });
                                            })),
                                    )
                                    .child(
                                        Button::new("export-report")
                                            .outline()
                                            .compact()
                                            .disabled(s.test_history.is_empty())
                                            .label(t(lang, "Simpan Laporan", "Save Report"))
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
                                            .disabled(s.test_history.is_empty())
                                            .label(t(lang, "Hapus Semua", "Clear All"))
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
                                    "Belum ada hasil tes. Buka Tes Kecepatan untuk mulai.",
                                    "No saved results yet. Open Speed Test to start.",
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
                .flex()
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
                            badge(t(lang, "Tidak terhubung", "Disconnected"), p.tag_neutral)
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
                        t(lang, "Nama jaringan", "Network name"),
                        w.profile_name.clone(),
                    ))
                    .child(kv_row(
                        p,
                        t(lang, "Generasi Wi-Fi", "Wi-Fi standard"),
                        w.phy_standard.clone(),
                    ))
                    .child(kv_row(
                        p,
                        t(lang, "Kecepatan sambungan", "Link speed"),
                        format!("↓ {:.0} / ↑ {:.0} Mbps", w.rx_rate_mbps, w.tx_rate_mbps),
                    ))
                    .child(kv_row(
                        p,
                        t(lang, "ID Router", "Router ID"),
                        w.bssid.clone(),
                    ))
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
                                        t(lang, "Tutup kode QR", "Hide QR code")
                                    } else {
                                        t(lang, "Lihat kode QR", "Show QR code")
                                    })
                                    .on_click(qr_toggle),
                            )
                            .child(
                                Button::new(("copy-bssid", idx))
                                    .ghost()
                                    .compact()
                                    .label(t(lang, "Salin ID Router", "Copy Router ID"))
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
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_2()
                        .child(qr_matrix(&w.qr_payload, 4.0))
                        .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                            lang,
                            "Kode QR hanya berisi nama Wi-Fi tanpa kata sandi.",
                            "This QR contains only the Wi-Fi name (no password).",
                        ))),
                );
            }
        }

        let tab_bar = div().flex().flex_row().flex_wrap().gap_2().children(
            [
                (0u8, t(lang, "Status Wi-Fi", "Wi-Fi Status")),
                (1, t(lang, "Channel Sekitar", "Channel Analyzer")),
                (2, t(lang, "Perangkat LAN", "LAN Devices")),
                (3, t(lang, "Jaringan Tersimpan", "Saved Networks")),
            ]
            .into_iter()
            .map(|(tab_id, lbl)| {
                Button::new(("wifi-tab", tab_id as usize))
                    .compact()
                    .label(lbl)
                    .when(self.wifi_tab == tab_id, |b| b.info().aria_selected(true))
                    .when(self.wifi_tab != tab_id, |b| b.outline())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.wifi_tab = tab_id;
                        let st = this.state.clone();
                        if tab_id == 1 {
                            st.update(cx, |s, _| {
                                s.wifi_scanning = true;
                                s.send(UiCommand::ScanNearbyWifi);
                            });
                        } else if tab_id == 2 {
                            st.update(cx, |s, _| {
                                s.lan_scanning = true;
                                s.send(UiCommand::ScanLanDevices);
                            });
                        } else if tab_id == 3 {
                            st.update(cx, |s, _| {
                                s.saved_wifi_loading = true;
                                s.send(UiCommand::RefreshSavedWifiProfiles);
                            });
                        }
                        cx.notify();
                    }))
            }),
        );

        let extra_body: AnyElement = match self.wifi_tab {
            1 => {
                let rec_ch = recommend_24ghz_channel(&s.nearby_wifi);
                let loads_24 = aggregate_channel_load(&s.nearby_wifi, "2.4 GHz");
                let loads_5 = aggregate_channel_load(&s.nearby_wifi, "5 GHz");
                let loads_6 = aggregate_channel_load(&s.nearby_wifi, "6 GHz");
                let net_word = t(lang, "jaringan", "networks");
                let hidden_lbl = t(lang, "(Tersembunyi)", "(Hidden)");
                let net_rows: Vec<AnyElement> = s
                    .nearby_wifi
                    .iter()
                    .enumerate()
                    .map(|(i, n)| {
                        let ssid_display = if n.hidden || n.ssid.trim().is_empty() {
                            hidden_lbl.to_owned()
                        } else {
                            n.ssid.clone()
                        };
                        let freq_txt = if n.frequency_mhz > 0 {
                            format!("{} MHz", n.frequency_mhz)
                        } else if n.freq_khz > 0 {
                            format!("{} MHz", n.freq_khz / 1_000)
                        } else {
                            "-".to_owned()
                        };
                        let ch_txt = if n.channel > 0 {
                            format!("Ch {}", n.channel)
                        } else {
                            "-".to_owned()
                        };
                        let phy_txt = if n.phy_standard.is_empty() {
                            "-".to_owned()
                        } else {
                            n.phy_standard.clone()
                        };
                        let sec_txt = if n.security.is_empty() {
                            "-".to_owned()
                        } else {
                            n.security.clone()
                        };
                        let bssid_txt = if n.bssid.is_empty() {
                            "-".to_owned()
                        } else {
                            n.bssid.clone()
                        };
                        div()
                            .id(("nearby-wifi", i))
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .px_2()
                            .py(px(5.))
                            .bg(rgb(if i % 2 == 1 { p.card_alt } else { p.card_bg }))
                            .border_b_1()
                            .border_color(rgb(p.border_soft))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(110.))
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(ssid_display),
                            )
                            .child(
                                div()
                                    .w(px(96.))
                                    .flex_shrink_0()
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .text_color(rgb(p.accent))
                                    .truncate()
                                    .child(format!("{}% ({} dBm)", n.signal_pct, n.rssi_dbm)),
                            )
                            .child(
                                div()
                                    .w(px(48.))
                                    .flex_shrink_0()
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .child(ch_txt),
                            )
                            .child(
                                div()
                                    .w(px(62.))
                                    .flex_shrink_0()
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .truncate()
                                    .child(n.band.clone()),
                            )
                            .child(
                                div()
                                    .w(px(68.))
                                    .flex_shrink_0()
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .truncate()
                                    .child(freq_txt),
                            )
                            .child(
                                div()
                                    .w(px(90.))
                                    .flex_shrink_0()
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .truncate()
                                    .child(phy_txt),
                            )
                            .child(
                                div()
                                    .w(px(108.))
                                    .flex_shrink_0()
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .truncate()
                                    .child(sec_txt),
                            )
                            .child(
                                div()
                                    .w(px(116.))
                                    .flex_shrink_0()
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .truncate()
                                    .child(bssid_txt),
                            )
                            .into_any_element()
                    })
                    .collect();

                let render_band_chart =
                    |title: &'static str,
                     loads: Vec<speed_network_watch_core::wifi_analyzer::ChannelLoad>,
                     fill: u32| {
                        let max_c = loads.iter().map(|c| c.count).max().unwrap_or(1).max(1);
                        card_shell(p)
                            .flex_1()
                            .min_w(px(240.))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.text_muted))
                                    .child(title),
                            )
                            .children(loads.into_iter().map(|cl| {
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .w(px(48.))
                                            .flex_shrink_0()
                                            .font_family(NUMERIC_FONT)
                                            .text_xs()
                                            .child(format!("Ch {}", cl.channel)),
                                    )
                                    .child(div().flex_1().child(progress_bar(
                                        p.card_alt,
                                        fill,
                                        cl.count as f64 * 100.0 / max_c as f64,
                                    )))
                                    .child(
                                        div()
                                            .w(px(82.))
                                            .flex_shrink_0()
                                            .text_xs()
                                            .text_color(rgb(p.text_muted))
                                            .child(format!("{} {net_word}", cl.count)),
                                    )
                            }))
                    };

                let scan_note_has_location = s.wifi_scan_note.as_ref().is_some_and(|note| {
                    note.contains("Location") || note.contains("Lokasi") || note.contains("code 5")
                });
                let scan_note_banner = s.wifi_scan_note.as_ref().map(|note| {
                    let needs_location = note.contains("Location")
                        || note.contains("Lokasi")
                        || note.contains("code 5");
                    div()
                        .p_4()
                        .rounded_md()
                        .bg(rgb(p.card_alt))
                        .border_1()
                        .border_color(rgb(p.warning))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .text_xs()
                        .text_color(rgb(p.text))
                        .child(note.clone())
                        .when(needs_location, |d| {
                            d.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(
                                        Button::new("allow-location-access")
                                            .primary()
                                            .compact()
                                            .label(t(
                                                lang,
                                                "Izinkan Akses Lokasi",
                                                "Allow Location Access",
                                            ))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let st = this.state.clone();
                                                st.update(cx, |s, _| {
                                                    s.send(UiCommand::RequestLocationAccess);
                                                });
                                            })),
                                    )
                                    .child(
                                        Button::new("open-location-settings")
                                            .outline()
                                            .compact()
                                            .label(t(
                                                lang,
                                                "Buka Pengaturan Lokasi",
                                                "Open Location Settings",
                                            ))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let st = this.state.clone();
                                                st.update(cx, |s, _| {
                                                    s.send(UiCommand::OpenLocationSettings);
                                                });
                                            })),
                                    ),
                            )
                        })
                });

                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        card_shell(p)
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(div().text_sm().child(format!(
                                        "{}: Channel {rec_ch} (2.4 GHz)",
                                        t(
                                            lang,
                                            "Rekomendasi channel paling sepi",
                                            "Recommended quietest channel"
                                        )
                                    )))
                                    .child(
                                        div()
                                            .font_family(NUMERIC_FONT)
                                            .text_xs()
                                            .text_color(rgb(p.text_muted))
                                            .child(format!("{} {net_word}", s.nearby_wifi.len())),
                                    ),
                            )
                            .child(
                                Button::new("rescan-wifi")
                                    .when(!scan_note_has_location, |b| b.primary())
                                    .when(scan_note_has_location, |b| b.outline())
                                    .compact()
                                    .disabled(s.wifi_scanning)
                                    .label(if s.wifi_scanning {
                                        t(lang, "Memindai...", "Scanning...")
                                    } else {
                                        t(lang, "Pindai Ulang", "Scan Again")
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| {
                                            s.wifi_scanning = true;
                                            s.send(UiCommand::ScanNearbyWifi);
                                        });
                                    })),
                            ),
                    )
                    .children(scan_note_banner)
                    .when(
                        !loads_24.is_empty() || !loads_5.is_empty() || !loads_6.is_empty(),
                        |d| {
                            d.child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_3()
                                    .when(!loads_24.is_empty(), |r| {
                                        r.child(render_band_chart(
                                            t(lang, "Kepadatan 2.4 GHz", "2.4 GHz Congestion"),
                                            loads_24,
                                            p.accent,
                                        ))
                                    })
                                    .when(!loads_5.is_empty(), |r| {
                                        r.child(render_band_chart(
                                            t(lang, "Kepadatan 5 GHz", "5 GHz Congestion"),
                                            loads_5,
                                            p.download,
                                        ))
                                    })
                                    .when(!loads_6.is_empty(), |r| {
                                        r.child(render_band_chart(
                                            t(lang, "Kepadatan 6 GHz", "6 GHz Congestion"),
                                            loads_6,
                                            p.upload,
                                        ))
                                    }),
                            )
                        },
                    )
                    .child(
                        card_shell(p)
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .px_2()
                                    .py_2()
                                    .border_b_1()
                                    .border_color(rgb(p.accent))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.text_muted))
                                    .child(div().flex_1().min_w(px(110.)).child("SSID"))
                                    .child(
                                        div()
                                            .w(px(96.))
                                            .flex_shrink_0()
                                            .child(t(lang, "Sinyal", "Signal")),
                                    )
                                    .child(div().w(px(48.)).flex_shrink_0().child("Ch"))
                                    .child(div().w(px(62.)).flex_shrink_0().child("Band"))
                                    .child(div().w(px(68.)).flex_shrink_0().child("Freq"))
                                    .child(div().w(px(90.)).flex_shrink_0().child("PHY"))
                                    .child(
                                        div()
                                            .w(px(108.))
                                            .flex_shrink_0()
                                            .child(t(lang, "Keamanan", "Security")),
                                    )
                                    .child(div().w(px(116.)).flex_shrink_0().child("BSSID")),
                            )
                            .when(net_rows.is_empty(), |d| {
                                d.child(div().py_3().text_sm().text_color(rgb(p.text_muted)).child(
                                    t(
                                        lang,
                                        "Belum ada jaringan sekitar ditemukan. Tekan Pindai Ulang.",
                                        "No nearby networks found yet. Click Scan Again.",
                                    ),
                                ))
                            })
                            .children(net_rows),
                    )
                    .into_any_element()
            }
            2 => {
                let rows: Vec<AnyElement> = s
                    .lan_devices
                    .iter()
                    .enumerate()
                    .map(|(i, dev)| {
                        div()
                            .id(("lan-dev", i))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .py(px(6.))
                            .border_b_1()
                            .border_color(rgb(p.border_soft))
                            .child(
                                div()
                                    .w(px(124.))
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .child(dev.ip.clone()),
                            )
                            .child(
                                div()
                                    .w(px(142.))
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .child(dev.mac.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .child(dev.vendor.clone()),
                            )
                            .child(if dev.is_new {
                                badge(t(lang, "Baru", "New"), p.tag_warn)
                            } else {
                                badge(dev.state.clone(), p.tag_ok)
                            })
                            .into_any_element()
                    })
                    .collect();
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        card_shell(p)
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(div().text_sm().child(format!(
                                "{} {}",
                                s.lan_devices.len(),
                                t(
                                    lang,
                                    "perangkat ditemukan di jaringan lokal (tanpa banjir paket)",
                                    "devices in local network table (passive, no packet flood)"
                                ),
                            )))
                            .child(
                                Button::new("rescan-lan")
                                    .primary()
                                    .compact()
                                    .disabled(s.lan_scanning)
                                    .label(if s.lan_scanning {
                                        t(lang, "Memindai...", "Scanning...")
                                    } else {
                                        t(lang, "Pindai LAN", "Scan LAN")
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| {
                                            s.lan_scanning = true;
                                            s.send(UiCommand::ScanLanDevices);
                                        });
                                    })),
                            ),
                    )
                    .child(
                        card_shell(p)
                            .flex()
                            .flex_col()
                            .when(rows.is_empty(), |d| {
                                d.child(div().py_3().text_sm().text_color(rgb(p.text_muted)).child(t(
                                    lang,
                                    "Tekan Pindai LAN untuk membaca daftar perangkat lokal dari Windows.",
                                    "Click Scan LAN to read local devices from Windows.",
                                )))
                            })
                            .children(rows),
                    )
                    .into_any_element()
            }
            3 => {
                let any_revealed = s
                    .saved_wifi_profiles
                    .iter()
                    .any(|pr| pr.revealed_password.is_some());
                let profile_cards: Vec<AnyElement> = s
                    .saved_wifi_profiles
                    .iter()
                    .enumerate()
                    .map(|(idx, prof)| {
                        let key = format!("{}-{}", prof.interface_guid, prof.name);
                        let qr_open = self.saved_qr_open_key.as_deref() == Some(key.as_str());
                        let is_revealed = prof.revealed_password.is_some();
                        let guid_for_reveal = prof.interface_guid.clone();
                        let name_for_reveal = prof.name.clone();
                        let name_for_hide = prof.name.clone();
                        let pw_copy = prof.revealed_password.clone();
                        let qr_toggle_key = key.clone();
                        let display_ssid = if prof.ssid.trim().is_empty() {
                            prof.name.clone()
                        } else {
                            prof.ssid.clone()
                        };
                        let mut card = card_shell(p)
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .justify_between()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .truncate()
                                                    .child(display_ssid),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(p.text_muted))
                                                    .truncate()
                                                    .child(format!(
                                                        "{} · {}",
                                                        prof.name, prof.interface_description
                                                    )),
                                            ),
                                    )
                                    .child(badge(
                                        if prof.security.is_empty() {
                                            t(lang, "Tidak diketahui", "Unknown").to_owned()
                                        } else {
                                            prof.security.clone()
                                        },
                                        if prof.has_password {
                                            p.tag_info
                                        } else {
                                            p.tag_neutral
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_2()
                                    .when(prof.has_password, |row| {
                                        row.child(
                                            Button::new(("saved-wifi-pw", idx))
                                                .outline()
                                                .compact()
                                                .label(if is_revealed {
                                                    t(lang, "Sembunyikan Sandi", "Hide Password")
                                                } else {
                                                    t(lang, "Lihat Sandi", "Show Password")
                                                })
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let st = this.state.clone();
                                                    if is_revealed {
                                                        let pname = name_for_hide.clone();
                                                        st.update(cx, |s, _| {
                                                            s.send(UiCommand::HideWifiPassword {
                                                                profile_name: pname,
                                                            });
                                                        });
                                                    } else {
                                                        let g = guid_for_reveal.clone();
                                                        let pname = name_for_reveal.clone();
                                                        st.update(cx, |s, _| {
                                                            s.send(UiCommand::RevealWifiPassword {
                                                                interface_guid: g,
                                                                profile_name: pname,
                                                            });
                                                        });
                                                    }
                                                })),
                                        )
                                    })
                                    .when_some(pw_copy, |row, secret| {
                                        row.child(
                                            Button::new(("saved-wifi-copy", idx))
                                                .outline()
                                                .compact()
                                                .label(t(lang, "Salin Sandi", "Copy Password"))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                                        secret.clone(),
                                                    ));
                                                    this.state.update(cx, |s, cx| {
                                                        let msg = t(
                                                            s.settings.language,
                                                            "Kata sandi Wi-Fi disalin ke clipboard.",
                                                            "Wi-Fi password copied to clipboard.",
                                                        )
                                                        .to_owned();
                                                        s.set_banner(BannerKind::Info, msg);
                                                        cx.notify();
                                                    });
                                                })),
                                        )
                                    })
                                    .child(
                                        Button::new(("saved-wifi-qr", idx))
                                            .ghost()
                                            .compact()
                                            .label(if qr_open {
                                                t(lang, "Tutup QR", "Hide QR")
                                            } else {
                                                t(lang, "Tampilkan QR", "Show QR")
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.saved_qr_open_key =
                                                    if this.saved_qr_open_key.as_deref()
                                                        == Some(qr_toggle_key.as_str())
                                                    {
                                                        None
                                                    } else {
                                                        Some(qr_toggle_key.clone())
                                                    };
                                                cx.notify();
                                            })),
                                    ),
                            );
                        if let Some(ref pw) = prof.revealed_password {
                            card = card.child(
                                div()
                                    .px_3()
                                    .py_2()
                                    .rounded_sm()
                                    .bg(rgb(p.background))
                                    .border_1()
                                    .border_color(rgb(p.border))
                                    .font_family(NUMERIC_FONT)
                                    .text_sm()
                                    .text_color(rgb(p.text))
                                    .child(pw.clone()),
                            );
                        }
                        if qr_open {
                            let qr_warn = if is_revealed {
                                t(
                                    lang,
                                    "Peringatan: QR ini berisi kata sandi Wi-Fi asli. Jangan bagikan ke orang yang tidak dipercaya.",
                                    "Warning: this QR embeds the real Wi-Fi password. Share only with trusted devices.",
                                )
                            } else if prof.has_password {
                                t(
                                    lang,
                                    "Sandi masih disembunyikan sehingga QR ini hanya berisi nama jaringan (SSID). Klik Lihat Sandi untuk menyertakan kata sandi.",
                                    "Password is hidden, so this QR contains only the network name (SSID). Click Show Password to embed the password.",
                                )
                            } else {
                                t(
                                    lang,
                                    "Jaringan terbuka tanpa kata sandi.",
                                    "Open network without password.",
                                )
                            };
                            card = card.child(
                                div()
                                    .pt_2()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .gap_2()
                                    .child(qr_matrix(&prof.qr_payload, 4.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(if is_revealed {
                                                p.warning
                                            } else {
                                                p.text_muted
                                            }))
                                            .child(qr_warn),
                                    ),
                            );
                        }
                        card.into_any_element()
                    })
                    .collect();

                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .p_3()
                            .rounded_sm()
                            .bg(rgb(p.tag_info.bg))
                            .border_1()
                            .border_color(rgb(p.tag_info.fg))
                            .text_xs()
                            .text_color(rgb(p.tag_info.fg))
                            .child(t(
                                lang,
                                "Kata sandi disembunyikan secara default, tidak pernah ditulis ke log, dan otomatis disembunyikan saat Anda keluar dari halaman Wi-Fi.",
                                "Passwords stay hidden by default, are never logged, and auto-hide whenever you leave the Wi-Fi page.",
                            )),
                    )
                    .child(
                        card_shell(p)
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(div().text_sm().child(format!(
                                "{} {}",
                                s.saved_wifi_profiles.len(),
                                t(lang, "profil Wi-Fi tersimpan", "saved Wi-Fi profiles")
                            )))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .when(any_revealed, |r| {
                                        r.child(
                                            Button::new("hide-all-wifi-pw")
                                                .outline()
                                                .compact()
                                                .label(t(
                                                    lang,
                                                    "Sembunyikan Semua",
                                                    "Hide All",
                                                ))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.hide_all_wifi_passwords(cx);
                                                })),
                                        )
                                    })
                                    .child(
                                        Button::new("refresh-saved-wifi")
                                            .primary()
                                            .compact()
                                            .disabled(s.saved_wifi_loading)
                                            .label(if s.saved_wifi_loading {
                                                t(lang, "Memuat...", "Loading...")
                                            } else {
                                                text(lang, StrKey::Refresh)
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let st = this.state.clone();
                                                st.update(cx, |s, _| {
                                                    s.saved_wifi_loading = true;
                                                    s.send(UiCommand::RefreshSavedWifiProfiles);
                                                });
                                            })),
                                    ),
                            ),
                    )
                    .when(profile_cards.is_empty(), |d| {
                        d.child(card_shell(p).child(
                            div().text_sm().text_color(rgb(p.text_muted)).child(
                                if s.saved_wifi_loading {
                                    t(
                                        lang,
                                        "Membaca profil Wi-Fi tersimpan dari Windows...",
                                        "Reading saved Wi-Fi profiles from Windows...",
                                    )
                                } else {
                                    t(
                                        lang,
                                        "Belum ada profil Wi-Fi tersimpan yang terbaca. Klik Segarkan.",
                                        "No saved Wi-Fi profiles loaded yet. Click Refresh.",
                                    )
                                },
                            ),
                        ))
                    })
                    .children(profile_cards)
                    .into_any_element()
            }
            _ => div()
                .flex()
                .flex_col()
                .gap_3()
                .when(cards.is_empty(), |d| {
                    d.child(card_shell(p).child(
                        div().text_sm().text_color(rgb(p.text_muted)).child(t(
                            lang,
                            "Tidak ada Wi-Fi terdeteksi di komputer ini atau Wi-Fi sedang mati.",
                            "No Wi-Fi adapter detected or Wi-Fi is currently turned off.",
                        )),
                    ))
                })
                .children(cards)
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_between()
                    .items_center()
                    .child(tab_bar)
                    .child(
                        Button::new("refresh-wifi")
                            .outline()
                            .compact()
                            .label(text(lang, StrKey::Refresh))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let st = this.state.clone();
                                st.update(cx, |s, _| s.send(UiCommand::RefreshNetworkInfo));
                            })),
                    ),
            )
            .child(extra_body)
            .when(self.wifi_tab == 0, |d| {
                d.child(crate::panels_v07::render_wifi_roaming_card(p, lang, s, cx))
            })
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
                let ipv4_label = match (&ni.local_ipv4, ni.ipv4_prefix_len) {
                    (Some(ip), Some(pref)) => format!("{ip}/{pref}"),
                    (Some(ip), None) => ip.clone(),
                    _ => "-".to_owned(),
                };
                let link_label = ni
                    .link_speed_mbps
                    .map(|m| {
                        if m >= 1_000 {
                            format!("{:.1} Gbps", m as f64 / 1_000.0)
                        } else {
                            format!("{m} Mbps")
                        }
                    })
                    .unwrap_or_else(|| "-".to_owned());
                let dhcp_label = match ni.dhcp_enabled {
                    Some(true) => t(lang, "Aktif (otomatis)", "Enabled (automatic)").to_owned(),
                    Some(false) => t(lang, "Statis (manual)", "Static (manual)").to_owned(),
                    None => "-".to_owned(),
                };
                let rows: Vec<(&str, String)> = vec![
                    (t(lang, "Nama komputer", "PC name"), ni.hostname.clone()),
                    (t(lang, "Sistem operasi", "OS"), ni.os_description.clone()),
                    (
                        t(lang, "Koneksi utama", "Main connection"),
                        ni.primary_adapter.clone().unwrap_or_else(|| "-".to_owned()),
                    ),
                    (
                        t(lang, "Jenis adapter", "Adapter type"),
                        ni.adapter_type.clone().unwrap_or_else(|| "-".to_owned()),
                    ),
                    (
                        t(lang, "Perangkat keras", "Hardware"),
                        ni.adapter_description
                            .clone()
                            .unwrap_or_else(|| "-".to_owned()),
                    ),
                    (t(lang, "Kecepatan tautan", "Link speed"), link_label),
                    (
                        "MTU",
                        ni.mtu
                            .map(|m| format!("{m} B"))
                            .unwrap_or_else(|| "-".to_owned()),
                    ),
                    (
                        t(lang, "Alamat fisik (MAC)", "MAC address"),
                        ni.mac_address.clone().unwrap_or_else(|| "-".to_owned()),
                    ),
                    (
                        t(lang, "Alamat lokal (IPv4)", "Local address (IPv4)"),
                        ipv4_label,
                    ),
                    (
                        t(lang, "Alamat lokal (IPv6)", "Local address (IPv6)"),
                        ni.local_ipv6.clone().unwrap_or_else(|| "-".to_owned()),
                    ),
                    (
                        t(lang, "Alamat router", "Router / Gateway"),
                        ni.default_gateway.clone().unwrap_or_else(|| "-".to_owned()),
                    ),
                    ("DHCP", dhcp_label),
                    (
                        t(lang, "Server DHCP", "DHCP server"),
                        ni.dhcp_server.clone().unwrap_or_else(|| "-".to_owned()),
                    ),
                    ("Server DNS", dns_joined),
                    (
                        "DNS Suffix",
                        ni.dns_suffix.clone().unwrap_or_else(|| "-".to_owned()),
                    ),
                ];
                let copy_all_payload = rows
                    .iter()
                    .map(|(k, v)| format!("{k}: {v}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                let editing = self.netinfo_editing;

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
                                    .w(px(168.))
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

                card_shell(p).flex().flex_col().gap_2().children(row_els).child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_2()
                        .pt_2()
                        .child(
                            Button::new("copy-local-ip-btn")
                                .outline()
                                .compact()
                                .label(t(lang, "Salin IP Lokal", "Copy Local IP"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.read(cx).send(UiCommand::CopyLocalIp);
                                })),
                        )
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
                            Button::new("edit-netinfo-btn")
                                .when(editing, |b| b.info().aria_selected(true))
                                .when(!editing, |b| b.outline())
                                .compact()
                                .label(if editing {
                                    t(lang, "Tutup Edit", "Close Edit")
                                } else {
                                    t(lang, "Edit", "Edit")
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.netinfo_editing = !this.netinfo_editing;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("refresh-netinfo")
                                .when(!editing, |b| b.primary())
                                .when(editing, |b| b.outline())
                                .compact()
                                .label(text(lang, StrKey::Refresh))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let st = this.state.clone();
                                    st.update(cx, |s, _| s.send(UiCommand::RefreshNetworkInfo));
                                })),
                        ),
                )
                .when(editing, |d| {
                    d.child(
                        div()
                            .mt_3()
                            .p_3()
                            .rounded_md()
                            .bg(rgb(p.card_alt))
                            .border_1()
                            .border_color(rgb(p.border_soft))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                                lang,
                                "Mengubah IPv4/DNS sistem membutuhkan izin Administrator Windows. Gunakan pintasan di bawah untuk mengedit langsung di Pengaturan OS dengan aman:",
                                "Changing system IPv4/DNS requires Administrator rights. Use the shortcuts below to edit safely in OS Settings:",
                            )))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(
                                        Button::new("edit-os-ncpa")
                                            .primary()
                                            .compact()
                                            .label(t(
                                                lang,
                                                "Properti Adapter (ncpa.cpl)",
                                                "Adapter Properties (ncpa.cpl)",
                                            ))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.state.read(cx).send(
                                                    UiCommand::OpenNetworkSettings(
                                                        "ncpa".to_owned(),
                                                    ),
                                                );
                                            })),
                                    )
                                    .child(
                                        Button::new("edit-os-status")
                                            .outline()
                                            .compact()
                                            .label(t(lang, "Status Jaringan", "Network Status"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.state.read(cx).send(
                                                    UiCommand::OpenNetworkSettings(
                                                        "status".to_owned(),
                                                    ),
                                                );
                                            })),
                                    )
                                    .child(
                                        Button::new("edit-os-wifi")
                                            .outline()
                                            .compact()
                                            .label(t(lang, "Pengaturan Wi-Fi", "Wi-Fi Settings"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.state.read(cx).send(
                                                    UiCommand::OpenNetworkSettings(
                                                        "wifi".to_owned(),
                                                    ),
                                                );
                                            })),
                                    )
                                    .child(
                                        Button::new("edit-os-eth")
                                            .outline()
                                            .compact()
                                            .label(t(
                                                lang,
                                                "Pengaturan Ethernet",
                                                "Ethernet Settings",
                                            ))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.state.read(cx).send(
                                                    UiCommand::OpenNetworkSettings(
                                                        "ethernet".to_owned(),
                                                    ),
                                                );
                                            })),
                                    ),
                            ),
                    )
                })
            }
            None => card_shell(p).child(div().text_sm().text_color(rgb(p.text_muted)).child(t(
                lang,
                "Sedang memuat detail jaringan...",
                "Loading network details...",
            ))),
        };

        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_4()
            .child(page_intro(
                p,
                t(
                    lang,
                    "Informasi lengkap koneksi di komputer Anda. Tidak ada data dikirim keluar.",
                    "Connection details for this PC. Nothing is sent outside.",
                ),
            ))
            .child(info_card)
    }

    fn render_processes(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (total_mem, used_mem) = s.process_mem;
        let mem_pct = if total_mem > 0 {
            used_mem as f64 * 100.0 / total_mem as f64
        } else {
            0.0
        };

        let tabs = div().flex().flex_row().gap_2().children(
            [
                (0u8, t(lang, "Aplikasi Aktif (CPU/RAM)", "Running Apps")),
                (1, t(lang, "Koneksi Aktif (TCP/UDP)", "Active Connections")),
            ]
            .into_iter()
            .map(|(tab_id, lbl)| {
                Button::new(("proc-tab", tab_id as usize))
                    .compact()
                    .label(lbl)
                    .when(self.proc_tab == tab_id, |b| b.info().aria_selected(true))
                    .when(self.proc_tab != tab_id, |b| b.outline())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.proc_tab = tab_id;
                        if tab_id == 1 {
                            let st = this.state.clone();
                            st.update(cx, |s, _| {
                                s.connections_loading = true;
                                s.send(UiCommand::RefreshConnections);
                            });
                        }
                        cx.notify();
                    }))
            }),
        );

        let body: AnyElement = if self.proc_tab == 1 {
            let query = self.conn_search_query.trim().to_ascii_lowercase();
            let matching_all: Vec<_> = s
                .connections
                .iter()
                .filter(|c| {
                    self.conn_filter
                        .matches_search(c, &query, &s.blocklist_hits)
                })
                .collect();
            let total_matches = matching_all.len();
            let filtered: Vec<_> = matching_all.into_iter().take(250).collect();

            let filter_bar = div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .child(
                            div().flex().flex_row().flex_wrap().gap_2().children(
                                [
                                    (UiConnFilter::All, t(lang, "Semua", "All")),
                                    (UiConnFilter::Tcp, "TCP"),
                                    (UiConnFilter::Udp, "UDP"),
                                    (
                                        UiConnFilter::Established,
                                        t(lang, "Terhubung", "Established"),
                                    ),
                                    (UiConnFilter::Listen, t(lang, "Menunggu", "Listen")),
                                    (UiConnFilter::Flagged, t(lang, "Ditandai", "Flagged")),
                                ]
                                .into_iter()
                                .enumerate()
                                .map(|(i, (f, lbl))| {
                                    Button::new(("conn-f", i))
                                        .compact()
                                        .label(lbl)
                                        .when(self.conn_filter == f, |b| {
                                            b.info().aria_selected(true)
                                        })
                                        .when(self.conn_filter != f, |b| b.outline())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.conn_filter = f;
                                            cx.notify();
                                        }))
                                }),
                            ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .font_family(NUMERIC_FONT)
                                        .text_xs()
                                        .text_color(rgb(p.text_muted))
                                        .child(format!(
                                            "{} {} {}",
                                            filtered.len(),
                                            t(lang, "dari", "of"),
                                            total_matches
                                        )),
                                )
                                .child(
                                    Button::new("refresh-conns")
                                        .primary()
                                        .compact()
                                        .disabled(s.connections_loading)
                                        .label(if s.connections_loading {
                                            t(lang, "Memuat...", "Loading...")
                                        } else {
                                            text(lang, StrKey::Refresh)
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let st = this.state.clone();
                                            st.update(cx, |s, _| {
                                                s.connections_loading = true;
                                                s.send(UiCommand::RefreshConnections);
                                            });
                                        })),
                                ),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .max_w(px(420.))
                        .child(Input::new(&self.conn_search_input)),
                );

            let c_rows: Vec<AnyElement> = filtered
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let state_txt = c
                        .state
                        .map(|st| match lang {
                            Language::Id => st.label_id(),
                            Language::En => st.label_en(),
                        })
                        .unwrap_or("-");
                    let remote_ep = c.remote_endpoint();
                    let copy_ip = if !c.remote_addr.is_empty()
                        && c.remote_addr != "0.0.0.0"
                        && c.remote_addr != "::"
                    {
                        c.remote_addr.clone()
                    } else {
                        c.local_addr.clone()
                    };
                    let country_code = s
                        .geoip_lookup
                        .get(&c.remote_addr)
                        .cloned()
                        .unwrap_or_else(|| "-".to_owned());
                    let flagged_label = s.blocklist_hits.get(&c.remote_addr).cloned();
                    let block_ip = c.remote_addr.clone();
                    let block_proc = c.process_name.clone();
                    let glossary = speed_network_watch_core::v07_extras::describe_port(
                        c.remote_port,
                        c.proto.label(),
                        lang,
                    )
                    .or_else(|| {
                        speed_network_watch_core::v07_extras::describe_process(
                            &c.process_name,
                            lang,
                        )
                    });
                    div()
                        .id(("conn-row", i))
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .px_2()
                        .py(px(5.))
                        .bg(rgb(if i % 2 == 1 { p.card_alt } else { p.card_bg }))
                        .border_b_1()
                        .border_color(rgb(p.border_soft))
                        .child(
                            div()
                                .w(px(164.))
                                .flex_shrink_0()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .whitespace_nowrap()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(format!("{} ({})", c.process_name, c.pid)),
                                )
                                .when_some(glossary, |d, note| {
                                    d.child(
                                        div()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .whitespace_nowrap()
                                            .text_xs()
                                            .text_color(rgb(p.text_muted))
                                            .child(note),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .w(px(54.))
                                .flex_shrink_0()
                                .child(badge(c.proto.label(), p.tag_info)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .font_family(NUMERIC_FONT)
                                .text_xs()
                                .text_color(rgb(p.text_muted))
                                .child(c.local_endpoint()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .font_family(NUMERIC_FONT)
                                .text_xs()
                                .child(remote_ep),
                        )
                        .child(
                            div()
                                .w(px(40.))
                                .flex_shrink_0()
                                .font_family(NUMERIC_FONT)
                                .text_xs()
                                .text_color(rgb(p.text_muted))
                                .child(country_code),
                        )
                        .child(
                            div()
                                .w(px(92.))
                                .flex_shrink_0()
                                .min_w_0()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .when_some(flagged_label, |d, lbl| {
                                    d.child(badge(lbl, p.tag_err))
                                })
                                .when(!s.blocklist_hits.contains_key(&c.remote_addr), |d| {
                                    d.child(
                                        div()
                                            .truncate()
                                            .text_xs()
                                            .text_color(rgb(p.text_muted))
                                            .child(state_txt),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .w(px(142.))
                                .flex_shrink_0()
                                .flex()
                                .flex_row()
                                .justify_end()
                                .gap_1()
                                .child(
                                    Button::new(("copy-conn-ip", i))
                                        .ghost()
                                        .compact()
                                        .label(t(lang, "Salin IP", "Copy IP"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                copy_ip.clone(),
                                            ));
                                            this.state.update(cx, |s, cx| {
                                                let msg = format!(
                                                    "{}: {}",
                                                    t(
                                                        s.settings.language,
                                                        "IP disalin",
                                                        "Copied IP"
                                                    ),
                                                    copy_ip
                                                );
                                                s.set_banner(BannerKind::Info, msg);
                                                cx.notify();
                                            });
                                        })),
                                )
                                .when(
                                    !block_ip.is_empty()
                                        && block_ip != "0.0.0.0"
                                        && block_ip != "::"
                                        && block_ip != "127.0.0.1",
                                    |d| {
                                        d.child(
                                            Button::new(("copy-block-rule", i))
                                                .ghost()
                                                .compact()
                                                .label(t(lang, "Blokir", "Rule"))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    let is_win = cfg!(windows);
                                                    match speed_network_watch_core::v07::format_firewall_block_rule(
                                                        &block_ip,
                                                        &block_proc,
                                                        is_win,
                                                    ) {
                                                        Ok(cmd) => {
                                                            cx.write_to_clipboard(
                                                                ClipboardItem::new_string(cmd),
                                                            );
                                                            this.state.update(cx, |s, cx| {
                                                                s.set_banner(
                                                                    BannerKind::Info,
                                                                    t(
                                                                        s.settings.language,
                                                                        "Perintah firewall disalin (tanpa Admin).",
                                                                        "Firewall block command copied (no Admin).",
                                                                    ),
                                                                );
                                                                cx.notify();
                                                            });
                                                        }
                                                        Err(err) => {
                                                            this.state.update(cx, |s, cx| {
                                                                s.set_banner(
                                                                    BannerKind::Warning,
                                                                    err,
                                                                );
                                                                cx.notify();
                                                            });
                                                        }
                                                    }
                                                })),
                                        )
                                    },
                                ),
                        )
                        .into_any_element()
                })
                .collect();
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_3()
                .child(crate::panels_v07::render_connections_summary_bar(
                    p, lang, s,
                ))
                .child(card_shell(p).child(filter_bar))
                .child(
                    card_shell(p)
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .w_full()
                                .min_w_0()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .px_2()
                                .py_2()
                                .border_b_1()
                                .border_color(rgb(p.accent))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.text_muted))
                                .child(div().w(px(164.)).flex_shrink_0().child(t(
                                    lang,
                                    "App / PID",
                                    "App / PID",
                                )))
                                .child(
                                    div()
                                        .w(px(54.))
                                        .flex_shrink_0()
                                        .child(t(lang, "Proto", "Proto")),
                                )
                                .child(div().flex_1().min_w_0().child(t(lang, "Lokal", "Local")))
                                .child(div().flex_1().min_w_0().child(t(lang, "Tujuan", "Remote")))
                                .child(div().w(px(40.)).flex_shrink_0().child("CC"))
                                .child(
                                    div()
                                        .w(px(92.))
                                        .flex_shrink_0()
                                        .child(t(lang, "Status", "Status")),
                                )
                                .child(
                                    div()
                                        .w(px(142.))
                                        .flex_shrink_0()
                                        .flex()
                                        .justify_end()
                                        .child(t(lang, "Aksi", "Action")),
                                ),
                        )
                        .when(c_rows.is_empty(), |d| {
                            d.child(div().py_4().text_sm().text_color(rgb(p.text_muted)).child(t(
                                lang,
                                "Belum ada koneksi yang cocok. Klik Segarkan untuk memuat ulang.",
                                "No matching sockets yet. Click Refresh to reload.",
                            )))
                        })
                        .children(c_rows),
                )
                .into_any_element()
        } else {
            let all_cpu_zero =
                !s.processes.is_empty() && s.processes.iter().all(|pr| pr.cpu_percent <= 0.0);
            let rows: Vec<AnyElement> = s
                .processes
                .iter()
                .take(30)
                .enumerate()
                .map(|(idx, pr)| {
                    let cpu_txt = if all_cpu_zero {
                        "-".to_owned()
                    } else {
                        format!("{:.1}%", pr.cpu_percent)
                    };
                    div()
                        .id(("proc-row", idx))
                        .flex()
                        .flex_row()
                        .justify_between()
                        .items_center()
                        .px_2()
                        .py(px(5.))
                        .bg(rgb(if idx % 2 == 1 { p.card_alt } else { p.card_bg }))
                        .border_b_1()
                        .border_color(rgb(p.border_soft))
                        .child(
                            div()
                                .w(px(72.))
                                .flex_shrink_0()
                                .font_family(NUMERIC_FONT)
                                .text_xs()
                                .text_color(rgb(p.text_muted))
                                .child(pr.pid.to_string()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .text_color(rgb(p.text))
                                .child(pr.name.clone()),
                        )
                        .child(
                            div()
                                .w(px(110.))
                                .flex_shrink_0()
                                .font_family(NUMERIC_FONT)
                                .text_xs()
                                .text_color(rgb(p.text))
                                .child(format_bytes_decimal(pr.memory_bytes)),
                        )
                        .child(
                            div()
                                .w(px(80.))
                                .flex_shrink_0()
                                .font_family(NUMERIC_FONT)
                                .text_xs()
                                .text_color(rgb(if all_cpu_zero { p.text_muted } else { p.text }))
                                .child(cpu_txt),
                        )
                        .into_any_element()
                })
                .collect();
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    card_shell(p)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(kv_row(
                            p,
                            t(lang, "Memori terpakai", "Memory used"),
                            format!(
                                "{} / {} ({mem_pct:.1}%)",
                                format_bytes_decimal(used_mem),
                                format_bytes_decimal(total_mem)
                            ),
                        ))
                        .child(progress_bar(p.card_alt, p.accent, mem_pct)),
                )
                .child(
                    card_shell(p)
                        .flex()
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
                                .child(div().w(px(72.)).child("ID"))
                                .child(div().flex_1().child(t(lang, "Nama Aplikasi", "App Name")))
                                .child(div().w(px(110.)).child(t(lang, "Memori", "Memory")))
                                .child(div().w(px(80.)).child("CPU")),
                        )
                        .when(rows.is_empty(), |d| {
                            d.child(
                                div()
                                    .py_4()
                                    .text_sm()
                                    .text_color(rgb(p.text_muted))
                                    .child(t(
                                        lang,
                                        "Membaca daftar aplikasi...",
                                        "Loading running apps...",
                                    )),
                            )
                        })
                        .children(rows),
                )
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(tabs)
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
                        "Info: koneksi aktif TCP/UDP berjalan tanpa Admin. Kecepatan B/s per aplikasi di Windows memerlukan pemantauan khusus berizin Administrator.",
                        "Note: active TCP/UDP sockets work without Admin. Per-app live B/s on Windows requires elevated Administrator tracing.",
                    )),
            )
            .child(body)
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
            t(lang, "Router Anda", "Your Router")
        } else {
            t(lang, "Router Umum", "Common Router")
        };
        let mut targets: Vec<(String, String)> = vec![
            ("1.1.1.1".to_owned(), "Cloudflare".to_owned()),
            ("8.8.8.8".to_owned(), "Google".to_owned()),
            ("9.9.9.9".to_owned(), "Quad9".to_owned()),
            (gateway_ip.clone(), gateway_label.to_owned()),
        ];
        for custom in &s.settings.custom_ping_targets {
            if !targets
                .iter()
                .any(|(ip, _)| ip.eq_ignore_ascii_case(custom))
            {
                targets.push((custom.clone(), t(lang, "Kustom", "Custom").to_owned()));
            }
        }
        let all_target_ips: Vec<String> = targets.iter().map(|(ip, _)| ip.clone()).collect();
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
                            .compact()
                            .label(btn_label)
                            .when(active, |b| b.info().aria_selected(true))
                            .when(!active, |b| b.outline())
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

        let custom_chips: Vec<AnyElement> = s
            .settings
            .custom_ping_targets
            .iter()
            .enumerate()
            .map(|(idx, target)| {
                let t_rm = target.clone();
                let t_ping = target.clone();
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .pl_2()
                    .pr_1()
                    .py(px(2.))
                    .rounded_sm()
                    .bg(rgb(p.card_alt))
                    .border_1()
                    .border_color(rgb(p.border_soft))
                    .child(
                        div()
                            .id(("custom-ping-chip", idx))
                            .font_family(NUMERIC_FONT)
                            .text_xs()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _ev, _w, cx| {
                                    let st = this.state.clone();
                                    let ip = t_ping.clone();
                                    st.update(cx, |s, _| {
                                        s.ping_target = ip.clone();
                                        s.ping_running = true;
                                        s.send(UiCommand::RunPing(ip));
                                    });
                                }),
                            )
                            .child(target.clone()),
                    )
                    .child(
                        Button::new(("rm-custom-ping", idx))
                            .ghost()
                            .compact()
                            .label("×")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let rm = t_rm.clone();
                                let st = this.state.clone();
                                st.update(cx, |s, cx| {
                                    s.update_settings(cx, |cfg| {
                                        cfg.custom_ping_targets
                                            .retain(|x| !x.eq_ignore_ascii_case(&rm));
                                    });
                                });
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let multi_max_ms = s
            .multi_ping_results
            .iter()
            .filter_map(|r| r.avg_ms)
            .fold(10.0f64, f64::max)
            .max(10.0);

        let multi_matrix_card =
            (!s.multi_ping_results.is_empty() || s.multi_ping_running).then(|| {
                let rows: Vec<AnyElement> = s
                    .multi_ping_results
                    .iter()
                    .enumerate()
                    .map(|(i, r)| {
                        let bar_color = match r.avg_ms {
                            Some(ms) if ms <= 40.0 => p.success,
                            Some(ms) if ms <= 100.0 => p.warning,
                            Some(_) => p.danger,
                            None => p.danger,
                        };
                        let bar_pct = r
                            .avg_ms
                            .map(|ms| (ms * 100.0 / multi_max_ms).clamp(4.0, 100.0))
                            .unwrap_or(0.0);
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .px_2()
                            .py(px(6.))
                            .bg(rgb(if i % 2 == 1 { p.card_alt } else { p.card_bg }))
                            .border_b_1()
                            .border_color(rgb(p.border_soft))
                            .child(
                                div()
                                    .w(px(148.))
                                    .flex_shrink_0()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(r.target.clone()),
                            )
                            .child(
                                div()
                                    .w(px(72.))
                                    .flex_shrink_0()
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .text_color(rgb(bar_color))
                                    .child(format_ms(r.avg_ms)),
                            )
                            .child(
                                div()
                                    .w(px(108.))
                                    .flex_shrink_0()
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .child(format!(
                                        "{} / {}",
                                        format_ms(r.min_ms),
                                        format_ms(r.max_ms)
                                    )),
                            )
                            .child(
                                div()
                                    .w(px(68.))
                                    .flex_shrink_0()
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .child(format_ms(r.jitter_ms)),
                            )
                            .child(
                                div()
                                    .w(px(58.))
                                    .flex_shrink_0()
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .text_color(rgb(if r.loss_percent > 0.0 {
                                        p.danger
                                    } else {
                                        p.text_muted
                                    }))
                                    .child(format!("{:.0}%", r.loss_percent)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(80.))
                                    .child(progress_bar(p.card_alt, bar_color, bar_pct)),
                            )
                            .into_any_element()
                    })
                    .collect();

                card_shell(p)
                    .w_full()
                    .min_w_0()
                    .flex()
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
                                "Perbandingan Multi-Target Ping",
                                "Multi-Target Ping Comparison",
                            )))
                            .when(s.multi_ping_running, |d| {
                                d.child(badge(t(lang, "Mengukur...", "Testing..."), p.tag_info))
                            }),
                    )
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .px_2()
                            .py_1()
                            .border_b_1()
                            .border_color(rgb(p.accent))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(p.text_muted))
                            .child(div().w(px(148.)).flex_shrink_0().child("Target"))
                            .child(div().w(px(72.)).flex_shrink_0().child(t(
                                lang,
                                "Rata-rata",
                                "Avg",
                            )))
                            .child(div().w(px(108.)).flex_shrink_0().child("Min / Max"))
                            .child(div().w(px(68.)).flex_shrink_0().child("Jitter"))
                            .child(
                                div()
                                    .w(px(58.))
                                    .flex_shrink_0()
                                    .child(t(lang, "Hilang", "Loss")),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(80.))
                                    .child(t(lang, "Latensi", "Latency")),
                            ),
                    )
                    .children(rows)
            });

        let ping_detail = match &s.ping_result {
            Some(r) => {
                let mut col = card_shell(p)
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(
                                format!("{}: {}", t(lang, "Hasil cek ke", "Result for"), r.target),
                            ))
                            .child(badge(
                                format!("{}/{} {}", r.received, r.sent, t(lang, "berhasil", "ok")),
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
                                t(lang, "Tercepat", "Fastest"),
                                format_ms(r.min_ms),
                                t(lang, "Jeda", "Delay"),
                            )))
                            .child(div().flex_1().child(compact_metric_cell(
                                p,
                                t(lang, "Rata-rata", "Average"),
                                format_ms(r.avg_ms),
                                t(lang, "Jeda", "Delay"),
                            )))
                            .child(div().flex_1().child(compact_metric_cell(
                                p,
                                t(lang, "Terlama", "Slowest"),
                                format_ms(r.max_ms),
                                t(lang, "Jeda", "Delay"),
                            )))
                            .child(div().flex_1().child(compact_metric_cell(
                                p,
                                t(lang, "Variasi", "Jitter"),
                                format_ms(r.jitter_ms),
                                format!("{} {:.1}%", t(lang, "Hilang", "Lost"), r.loss_percent),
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
            None => card_shell(p).child(div().text_sm().text_color(rgb(p.text_muted)).child(t(
                lang,
                "Pilih salah satu tujuan di atas untuk mengecek kecepatan respon koneksi.",
                "Pick a target above to check how fast your connection responds.",
            ))),
        };

        let ping_btn_label = if s.ping_running {
            t(lang, "Sedang mengecek...", "Checking...").to_owned()
        } else {
            format!("{} {}", t(lang, "Cek", "Check"), s.ping_target)
        };

        let tabs = div().flex().flex_row().gap_2().children(
            [
                (0u8, t(lang, "Cek Ping", "Ping")),
                (1, t(lang, "Lacak Rute", "Traceroute")),
                (2, t(lang, "Uji DNS", "DNS Benchmark")),
                (3, t(lang, "Riwayat Putus", "Outage Log")),
            ]
            .into_iter()
            .map(|(tab_id, lbl)| {
                Button::new(("tools-tab", tab_id as usize))
                    .compact()
                    .label(lbl)
                    .when(self.tools_tab == tab_id, |b| b.info().aria_selected(true))
                    .when(self.tools_tab != tab_id, |b| b.outline())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tools_tab = tab_id;
                        cx.notify();
                    }))
            }),
        );

        let body: AnyElement = match self.tools_tab {
            1 => {
                let hops: Vec<AnyElement> = s
                    .trace_hops
                    .iter()
                    .enumerate()
                    .map(|(i, h)| {
                        div()
                            .id(("hop", i))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .py(px(5.))
                            .border_b_1()
                            .border_color(rgb(p.border_soft))
                            .child(
                                div()
                                    .w(px(48.))
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .child(h.ttl.to_string()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .child(h.ip.clone().unwrap_or_else(|| "*".to_owned())),
                            )
                            .child(
                                div()
                                    .w(px(90.))
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .child(format_ms(h.rtt_ms)),
                            )
                            .child(if h.reached {
                                badge(t(lang, "Sampai", "Reached"), p.tag_ok)
                            } else if h.timed_out {
                                badge(t(lang, "Tidak jawab", "Timeout"), p.tag_neutral)
                            } else {
                                badge(t(lang, "Lewat", "Hop"), p.tag_info)
                            })
                            .into_any_element()
                    })
                    .collect();
                let target = s.ping_target.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        card_shell(p)
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(div().text_sm().child(format!(
                                "{} {target}",
                                t(lang, "Lacak rute menuju", "Trace route to")
                            )))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(
                                        Button::new("run-trace-btn")
                                            .primary()
                                            .compact()
                                            .disabled(s.trace_running)
                                            .label(if s.trace_running {
                                                t(lang, "Melacak...", "Tracing...")
                                            } else {
                                                t(lang, "Lacak 1x", "Single Trace")
                                            })
                                            .on_click(cx.listener({
                                                let t_ip = target.clone();
                                                move |this, _, _, cx| {
                                                    let st = this.state.clone();
                                                    let t_ip = t_ip.clone();
                                                    st.update(cx, |s, _| {
                                                        s.trace_running = true;
                                                        s.trace_hops.clear();
                                                        s.send(UiCommand::RunTraceroute(t_ip));
                                                    });
                                                }
                                            })),
                                    )
                                    .child(
                                        Button::new("toggle-cont-trace")
                                            .outline()
                                            .when(s.continuous_trace_running, |b| b.danger())
                                            .compact()
                                            .label(if s.continuous_trace_running {
                                                t(lang, "Stop Loop", "Stop Loop")
                                            } else {
                                                t(lang, "Loop 15d", "Loop 15s")
                                            })
                                            .on_click(cx.listener({
                                                let t_ip = target.clone();
                                                let running = s.continuous_trace_running;
                                                move |this, _, _, cx| {
                                                    let st = this.state.clone();
                                                    let t_ip = t_ip.clone();
                                                    st.update(cx, |s, _| {
                                                        if running {
                                                            s.continuous_trace_running = false;
                                                            s.send(UiCommand::StopContinuousTrace);
                                                        } else {
                                                            s.continuous_trace_running = true;
                                                            s.send(UiCommand::StartContinuousTrace {
                                                                target: t_ip,
                                                                interval_secs: 15,
                                                            });
                                                        }
                                                    });
                                                }
                                            })),
                                    )
                                    .child(
                                        Button::new("export-trace-report")
                                            .outline()
                                            .compact()
                                            .disabled(s.continuous_trace.hops.is_empty())
                                            .label(t(lang, "Ekspor Laporan ISP", "Export ISP Report"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.state
                                                    .read(cx)
                                                    .send(UiCommand::ExportTraceReport);
                                            })),
                                    ),
                            ),
                    )
                    .when(!s.continuous_trace.hops.is_empty(), |d| {
                        let cont_rows: Vec<AnyElement> = s
                            .continuous_trace
                            .hops
                            .values()
                            .take(20)
                            .map(|h| {
                                div()
                                    .flex()
                                    .flex_row()
                                    .justify_between()
                                    .items_center()
                                    .gap_3()
                                    .py(px(4.))
                                    .border_b_1()
                                    .border_color(rgb(p.border_soft))
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .child(div().w(px(52.)).child(format!("Hop {}", h.ttl)))
                                    .child(div().flex_1().min_w_0().truncate().child(h.ip.clone()))
                                    .child(
                                        div()
                                            .w(px(64.))
                                            .text_color(rgb(if h.loss_pct() > 5.0 {
                                                p.danger
                                            } else {
                                                p.text_muted
                                            }))
                                            .child(format!("{:.0}% loss", h.loss_pct())),
                                    )
                                    .child(div().w(px(160.)).text_color(rgb(p.text_muted)).child(
                                        format!(
                                            "{}/{}/{} ms",
                                            h.min_ms.map_or("-".to_owned(), |v| format!("{v:.0}")),
                                            h.avg_ms.map_or("-".to_owned(), |v| format!("{v:.0}")),
                                            h.max_ms.map_or("-".to_owned(), |v| format!("{v:.0}")),
                                        ),
                                    ))
                                    .into_any_element()
                            })
                            .collect();
                        d.child(
                            card_shell(p)
                                .flex()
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
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(t(
                                                    lang,
                                                    "Riwayat Loop Traceroute (min/avg/max)",
                                                    "Continuous Trace Stats (min/avg/max)",
                                                )),
                                        )
                                        .child(badge(
                                            format!("{} rounds", s.continuous_trace.rounds),
                                            p.tag_info,
                                        )),
                                )
                                .children(cont_rows),
                        )
                    })
                    .child(
                        card_shell(p)
                            .flex()
                            .flex_col()
                            .when(hops.is_empty(), |d| {
                                d.child(div().py_3().text_sm().text_color(rgb(p.text_muted)).child(t(
                                    lang,
                                    "Klik Mulai Lacak untuk melihat titik router yang dilewati koneksi Anda.",
                                    "Click Start Trace to inspect each network hop along the way.",
                                )))
                            })
                            .children(hops),
                    )
                    .into_any_element()
            }
            2 => {
                let rows: Vec<AnyElement> = s
                    .dns_results
                    .iter()
                    .enumerate()
                    .map(|(i, r)| {
                        div()
                            .id(("dns-row", i))
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .py(px(6.))
                            .border_b_1()
                            .border_color(rgb(p.border_soft))
                            .child(
                                div()
                                    .flex_1()
                                    .text_sm()
                                    .child(format!("{} ({})", r.label, r.server_ip)),
                            )
                            .child(
                                div()
                                    .font_family(NUMERIC_FONT)
                                    .text_sm()
                                    .child(format_ms(r.rtt_ms)),
                            )
                            .child(if i == 0 && r.ok {
                                badge(t(lang, "Tercepat", "Fastest"), p.tag_ok)
                            } else if r.ok {
                                badge("OK", p.tag_info)
                            } else {
                                badge(t(lang, "Gagal", "Timeout"), p.tag_err)
                            })
                            .into_any_element()
                    })
                    .collect();
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        card_shell(p)
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(div().text_sm().child(t(
                                lang,
                                "Bandingkan kecepatan jawaban DNS Cloudflare, Google, Quad9, dan ISP Anda.",
                                "Compare DNS lookup speed across Cloudflare, Google, Quad9, and your ISP.",
                            )))
                            .child(
                                Button::new("run-dns-bench")
                                    .primary()
                                    .compact()
                                    .disabled(s.dns_running)
                                    .label(if s.dns_running {
                                        t(lang, "Menguji...", "Testing...")
                                    } else {
                                        t(lang, "Uji DNS", "Run DNS Test")
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| {
                                            s.dns_running = true;
                                            s.send(UiCommand::RunDnsBenchmark);
                                        });
                                    })),
                            ),
                    )
                    .child(
                        card_shell(p)
                            .flex()
                            .flex_col()
                            .when(rows.is_empty(), |d| {
                                d.child(div().py_3().text_sm().text_color(rgb(p.text_muted)).child(t(
                                    lang,
                                    "Belum ada hasil uji DNS. Klik Uji DNS untuk membandingkan.",
                                    "No DNS benchmark yet. Click Run DNS Test to compare.",
                                )))
                            })
                            .children(rows),
                    )
                    .into_any_element()
            }
            3 => {
                let rows: Vec<AnyElement> = s
                    .outage_log
                    .iter()
                    .take(40)
                    .enumerate()
                    .map(|(i, o)| {
                        div()
                            .id(("outage-row", i))
                            .flex()
                            .flex_row()
                            .gap_3()
                            .py(px(6.))
                            .border_b_1()
                            .border_color(rgb(p.border_soft))
                            .child(
                                div()
                                    .w(px(170.))
                                    .font_family(NUMERIC_FONT)
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .child(o.started_at.clone()),
                            )
                            .child(div().flex_1().text_xs().child(o.note.clone()))
                            .into_any_element()
                    })
                    .collect();
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        card_shell(p)
                            .flex()
                            .flex_row()
                            .justify_between()
                            .items_center()
                            .child(div().text_sm().child(t(
                                lang,
                                "Cek apakah gangguan berasal dari router lokal atau jalur internet.",
                                "Diagnose whether slowdowns start at your router or ISP path.",
                            )))
                            .child(
                                Button::new("run-health-tools")
                                    .primary()
                                    .compact()
                                    .disabled(s.health_running)
                                    .label(if s.health_running {
                                        t(lang, "Mengecek...", "Checking...")
                                    } else {
                                        t(lang, "Cek Kesehatan", "Health Check")
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| {
                                            s.health_running = true;
                                            s.send(UiCommand::RunHealthCheck);
                                        });
                                    })),
                            ),
                    )
                    .when_some(s.health_verdict.clone(), |d, v| {
                        d.child(card_shell(p).child(badge(
                            v.summary(lang),
                            match v.status {
                                HealthStatus::Healthy => p.tag_ok,
                                HealthStatus::IspSlow | HealthStatus::LocalIssue => p.tag_warn,
                                HealthStatus::Offline => p.tag_err,
                            },
                        )))
                    })
                    .child(
                        card_shell(p)
                            .flex()
                            .flex_col()
                            .when(rows.is_empty(), |d| {
                                d.child(div().py_3().text_sm().text_color(rgb(p.text_muted)).child(t(
                                    lang,
                                    "Belum ada catatan gangguan. Semoga koneksi Anda tetap lancar!",
                                    "No outages recorded yet.",
                                )))
                            })
                            .children(rows),
                    )
                    .into_any_element()
            }
            _ => div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    card_shell(p)
                        .w_full()
                        .min_w_0()
                        .flex()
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
                            div()
                                .w_full()
                                .min_w_0()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(220.))
                                        .max_w(px(360.))
                                        .child(Input::new(&self.ping_input)),
                                )
                                .child(
                                    Button::new("add-custom-ping-btn")
                                        .outline()
                                        .compact()
                                        .label(t(lang, "Tambah & Cek", "Add & Ping"))
                                        .disabled(s.ping_running)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.submit_custom_ping_target(window, cx);
                                        })),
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
                                )
                                .child(
                                    Button::new("run-multi-ping-btn")
                                        .outline()
                                        .compact()
                                        .disabled(s.multi_ping_running)
                                        .label(if s.multi_ping_running {
                                            t(lang, "Menguji Semua...", "Testing All...")
                                        } else {
                                            t(lang, "Uji Semua Target", "Ping All Targets")
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let list = all_target_ips.clone();
                                            let st = this.state.clone();
                                            st.update(cx, |s, _| {
                                                s.multi_ping_running = true;
                                                s.send(UiCommand::RunMultiPing(list));
                                            });
                                        })),
                                ),
                        )
                        .when_some(self.ping_input_error.clone(), |d, err| {
                            d.child(div().text_xs().text_color(rgb(p.danger)).child(err))
                        })
                        .when(!custom_chips.is_empty(), |d| {
                            d.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                                        lang,
                                        "Target kustom:",
                                        "Custom targets:",
                                    )))
                                    .children(custom_chips),
                            )
                        }),
                )
                .children(multi_matrix_card)
                .child(ping_detail)
                .child(quality_card(p, lang, s))
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(page_intro(
                p,
                t(
                    lang,
                    "Cek respon ping, lacak rute, bandingkan kecepatan DNS, dan lihat riwayat gangguan.",
                    "Check ping, trace hops, benchmark DNS servers, and review outage logs.",
                ),
            ))
            .child(tabs)
            .child(crate::panels_v07::render_quality_and_spike_strip(p, lang, s))
            .child(body)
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
        let avg_dl_bps = if elapsed.as_secs_f64() > 0.25 {
            (dl_bytes as f64 / elapsed.as_secs_f64()).round() as u64
        } else {
            0
        };
        let avg_ul_bps = if elapsed.as_secs_f64() > 0.25 {
            (ul_bytes as f64 / elapsed.as_secs_f64()).round() as u64
        } else {
            0
        };
        let summary_copy = format!(
            "Speed Network Watch Stopwatch\nDuration: {}\nDownload: {} (avg {})\nUpload: {} (avg {})",
            format_duration_hms(elapsed),
            format_bytes_decimal(dl_bytes),
            format_speed(avg_dl_bps, s.settings.widget.speed_unit, s.settings.widget.decimals),
            format_bytes_decimal(ul_bytes),
            format_speed(avg_ul_bps, s.settings.widget.speed_unit, s.settings.widget.decimals),
        );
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
                    .child(div().w(px(80.)).text_sm().child(format!(
                        "{} {}",
                        t(lang, "Catat", "Lap"),
                        self.laps.len() - i
                    )))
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
                                format_bytes_decimal(split_dl),
                                format_bytes_decimal(split_ul)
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
            .flex()
            .flex_col()
            .gap_4()
            .child(page_intro(
                p,
                t(
                    lang,
                    "Hitung durasi sekaligus jumlah data yang terpakai selama Anda menyalakan pencatat.",
                    "Track elapsed time and how much data you use while running the timer.",
                ),
            ))
            .child(
                card_shell(p)
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_4()
                    .py_8()
                    .child(
                        div()
                            .font_family(NUMERIC_FONT)
                            .text_size(px(40.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.text))
                            .child(format_duration_hms(elapsed)),
                    )
                    .child(
                        div()
                            .w_full()
                            .max_w(px(560.))
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_3()
                            .child(div().flex_1().min_w(px(140.)).child(compact_metric_cell(
                                p,
                                t(lang, "Total Unduh", "Downloaded"),
                                format_bytes_decimal(dl_bytes),
                                format!(
                                    "{} {}",
                                    t(lang, "rata-rata", "avg"),
                                    format_speed(
                                        avg_dl_bps,
                                        s.settings.widget.speed_unit,
                                        s.settings.widget.decimals
                                    )
                                ),
                            )))
                            .child(div().flex_1().min_w(px(140.)).child(compact_metric_cell(
                                p,
                                t(lang, "Total Unggah", "Uploaded"),
                                format_bytes_decimal(ul_bytes),
                                format!(
                                    "{} {}",
                                    t(lang, "rata-rata", "avg"),
                                    format_speed(
                                        avg_ul_bps,
                                        s.settings.widget.speed_unit,
                                        s.settings.widget.decimals
                                    )
                                ),
                            )))
                            .child(div().flex_1().min_w(px(140.)).child(compact_metric_cell(
                                p,
                                t(lang, "Gabungan", "Combined"),
                                format_bytes_decimal(dl_bytes.saturating_add(ul_bytes)),
                                format!("{} {}", self.laps.len(), t(lang, "catatan", "laps")),
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_3()
                            .pt_1()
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
                                    .label(t(lang, "Catat", "Lap"))
                                    .disabled(!running && elapsed.is_zero())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let snap = this.state.read(cx).clone();
                                        this.sw_lap(&snap);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("sw-reset")
                                    .outline()
                                    .label(text(lang, StrKey::Reset))
                                    .disabled(elapsed.is_zero() && self.laps.is_empty())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.sw_reset();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("sw-copy")
                                    .outline()
                                    .label(t(lang, "Salin Ringkasan", "Copy Summary"))
                                    .disabled(elapsed.is_zero())
                                    .on_click(
                                        move |_ev: &ClickEvent, _w: &mut Window, cx: &mut App| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                summary_copy.clone(),
                                            ));
                                        },
                                    ),
                            ),
                    ),
            )
            .child(
                card_shell(p)
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t(lang, "Daftar Catatan", "Recorded Laps")),
                    )
                    .when(lap_rows.is_empty(), |d| {
                        d.child(div().py_4().text_sm().text_color(rgb(p.text_muted)).child(t(
                            lang,
                            "Belum ada catatan waktu. Tekan Mulai, lalu Catat untuk menyimpan potongan waktu dan data.",
                            "No laps recorded yet. Press Start, then Lap to record elapsed time and data.",
                        )))
                    })
                    .children(lap_rows),
            )
    }

    fn render_logs(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let total_all = s.log_entries.len();
        let total_info = s
            .log_entries
            .iter()
            .filter(|e| e.level == LogFilter::Info)
            .count();
        let total_warn = s
            .log_entries
            .iter()
            .filter(|e| e.level == LogFilter::Warn)
            .count();
        let total_err = s
            .log_entries
            .iter()
            .filter(|e| e.level == LogFilter::Error)
            .count();
        let total_ok = s
            .log_entries
            .iter()
            .filter(|e| e.level == LogFilter::Ok)
            .count();

        let filtered: Vec<_> = s
            .log_entries
            .iter()
            .filter(|e| self.log_filter == LogFilter::All || e.level == self.log_filter)
            .collect();
        let copy_all = filtered
            .iter()
            .map(|e| e.line.as_str())
            .collect::<Vec<_>>()
            .join("\n");

        let clean_log_line = |raw: &str| -> String {
            // Strip redundant level keyword after RFC3339 timestamp since the badge already shows it.
            let mut it = raw.split_whitespace();
            let ts = it.next().unwrap_or("");
            let second = it.next().unwrap_or("");
            if matches!(second, "INFO" | "WARN" | "ERROR" | "OK" | "DEBUG" | "TRACE") {
                let short_ts = ts.split('T').nth(1).unwrap_or(ts).trim_end_matches('Z');
                let short_ts = short_ts.split('.').next().unwrap_or(short_ts);
                let rest: Vec<&str> = it.collect();
                if !rest.is_empty() {
                    return format!("{short_ts}  {}", rest.join(" "));
                }
            }
            raw.to_owned()
        };

        let filter_btns: Vec<AnyElement> = [
            (
                LogFilter::All,
                format!("{} ({total_all})", t(lang, "Semua", "All")),
            ),
            (LogFilter::Info, format!("Info ({total_info})")),
            (
                LogFilter::Ok,
                format!("{} ({total_ok})", t(lang, "OK", "OK")),
            ),
            (
                LogFilter::Warn,
                format!("{} ({total_warn})", t(lang, "Peringatan", "Warning")),
            ),
            (LogFilter::Error, format!("Error ({total_err})")),
        ]
        .into_iter()
        .enumerate()
        .map(|(idx, (f, label))| {
            div()
                .child(
                    Button::new(("log-filter", idx))
                        .compact()
                        .label(label)
                        .when(self.log_filter == f, |b| b.info().aria_selected(true))
                        .when(self.log_filter != f, |b| b.outline())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.log_filter = f;
                            cx.notify();
                        })),
                )
                .into_any_element()
        })
        .collect();

        let rows: Vec<AnyElement> = filtered
            .iter()
            .enumerate()
            .take(120)
            .map(|(idx, entry)| {
                let (tag_label, tag_col) = match entry.level {
                    LogFilter::Error => ("ERR", p.tag_err),
                    LogFilter::Warn => ("WARN", p.tag_warn),
                    LogFilter::Ok => ("OK", p.tag_ok),
                    LogFilter::Info | LogFilter::All => ("INFO", p.tag_info),
                };
                div()
                    .id(("log-row", idx))
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .items_start()
                    .gap_2()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(p.border_soft))
                    .child(badge(tag_label, tag_col))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .font_family(NUMERIC_FONT)
                            .text_xs()
                            .text_color(rgb(p.text))
                            .child(clean_log_line(&entry.line)),
                    )
                    .into_any_element()
            })
            .collect();

        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_3()
                            .child(crate::active_brand_logo(
                                34.0,
                                s.active_custom_theme()
                                    .map(|th| th.logo_svg.as_str())
                                    .unwrap_or(""),
                                s.active_custom_theme()
                                    .map(|th| th.logo_image.as_str())
                                    .unwrap_or(""),
                                cx,
                            ))
                            .child(page_intro(
                                p,
                                t(
                                    lang,
                                    "Log aktivitas lokal: menangkap semua ERROR, WARN, OK & INFO dengan logo Speed Network Watch. Data pribadi otomatis disembunyikan.",
                                    "Local activity log: captures every ERROR, WARN, OK & INFO with the Speed Network Watch logo. Passwords and personal data are automatically redacted.",
                                ),
                            )),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(if total_err == 0 {
                                badge(t(lang, "0 Error · Sehat", "0 Errors · Healthy"), p.tag_ok)
                            } else {
                                badge(
                                    format!(
                                        "{total_err} {}",
                                        t(lang, "Error tercatat", "Errors logged")
                                    ),
                                    p.tag_err,
                                )
                            })
                            .child(
                                Button::new("export-activity-logs-btn")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Ekspor Log", "Export Log"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.state.read(cx).send(UiCommand::ExportActivityLogs);
                                    })),
                            )
                            .child(
                                Button::new("clear-activity-view-btn")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Bersihkan Tampilan", "Clear View"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.state.update(cx, |s, _| {
                                            s.log_entries.clear();
                                            s.send(UiCommand::ClearActivityView);
                                        });
                                    })),
                            )
                            .child(
                                Button::new("refresh-logs-btn")
                                    .primary()
                                    .compact()
                                    .label(text(lang, StrKey::Refresh))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| s.send(UiCommand::RefreshLogs));
                                    })),
                            ),
                    ),
            )
            .child(
                card_shell(p)
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .justify_between()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .children(filter_btns),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("copy-logs")
                                    .outline()
                                    .compact()
                                    .label(text(lang, StrKey::Copy))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            copy_all.clone(),
                                        ));
                                        let st = this.state.clone();
                                        st.update(cx, |s, cx| {
                                            s.set_banner(
                                                BannerKind::Info,
                                                t(
                                                    lang,
                                                    "Catatan aktivitas disalin.",
                                                    "Activity log copied.",
                                                ),
                                            );
                                            cx.notify();
                                        });
                                    })),
                            )
                            .child(
                                Button::new("open-logs-folder-page")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Buka Folder", "Open Folder"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| s.send(UiCommand::OpenLogsFolder));
                                    })),
                            )
                            .child(
                                Button::new("open-crash-folder-page")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Laporan Kendala", "Crash Reports"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let st = this.state.clone();
                                        st.update(cx, |s, _| s.send(UiCommand::OpenCrashesFolder));
                                    })),
                            ),
                    ),
            )
            .child(
                card_shell(p)
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .when(rows.is_empty(), |d| {
                        d.child(div().py_4().text_sm().text_color(rgb(p.text_muted)).child(
                            t(
                                lang,
                                "Belum ada catatan pada filter ini. Klik Segarkan untuk memuat ulang.",
                                "No matching entries yet. Click Refresh to reload.",
                            ),
                        ))
                    })
                    .children(rows),
            )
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

        let layout_buttons: Vec<AnyElement> = WidgetLayout::ALL
            .iter()
            .enumerate()
            .map(|(idx, &lay)| {
                div()
                    .child(
                        Button::new(("layout-btn", idx))
                            .compact()
                            .label(layout_label(lang, lay))
                            .when(st.widget.layout == lay, |b| b.info().aria_selected(true))
                            .when(st.widget.layout != lay, |b| b.outline())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let state = this.state.clone();
                                state.update(cx, |s, cx| {
                                    s.update_settings(cx, |st| st.widget.layout = lay);
                                    s.send(UiCommand::ResizeWidgetForLayout(lay));
                                });
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let preset_buttons: Vec<AnyElement> = WIDGET_COLOR_PRESETS
            .iter()
            .enumerate()
            .map(|(idx, preset)| {
                let name = preset.name;
                let active = st.widget.colors.preset == name;
                let swatch = hex_u32(preset.download_text, p.accent);
                let bg_sw = hex_u32(preset.background, p.card_bg);
                div()
                    .id(("color-preset", idx))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .bg(rgb(if active { p.card_alt } else { p.background }))
                    .border_1()
                    .border_color(rgb(if active { p.accent } else { p.border }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, _w, cx| {
                            let state = this.state.clone();
                            state.update(cx, |s, cx| {
                                s.update_settings(cx, |st| st.widget.colors.apply_preset(name))
                            });
                        }),
                    )
                    .child(
                        div()
                            .w(px(14.))
                            .h(px(14.))
                            .rounded_sm()
                            .bg(rgb(bg_sw))
                            .border_2()
                            .border_color(rgb(swatch)),
                    )
                    .child(div().text_xs().text_color(rgb(p.text)).child(name))
                    .into_any_element()
            })
            .collect();

        let corner_buttons: Vec<AnyElement> = [
            (WidgetCorner::Sharp, t(lang, "Tajam", "Sharp")),
            (WidgetCorner::Rounded, t(lang, "Membulat", "Rounded")),
            (WidgetCorner::Pill, t(lang, "Kapsul", "Pill")),
        ]
        .iter()
        .enumerate()
        .map(|(idx, (c, label))| {
            let cv = *c;
            div()
                .child(
                    Button::new(("corner-btn", idx))
                        .compact()
                        .label(*label)
                        .when(st.widget.corner == cv, |b| b.info().aria_selected(true))
                        .when(st.widget.corner != cv, |b| b.outline())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let state = this.state.clone();
                            state.update(cx, |s, cx| {
                                s.update_settings(cx, |st| st.widget.corner = cv)
                            });
                        })),
                )
                .into_any_element()
        })
        .collect();

        let opacity_buttons: Vec<AnyElement> = [100u8, 90, 75, 60]
            .iter()
            .enumerate()
            .map(|(idx, op)| {
                let v = *op;
                div()
                    .child(
                        Button::new(("op-btn", idx))
                            .compact()
                            .label(format!("{v}%"))
                            .when(st.widget.opacity_percent == v, |b| {
                                b.info().aria_selected(true)
                            })
                            .when(st.widget.opacity_percent != v, |b| b.outline())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let state = this.state.clone();
                                state.update(cx, |s, cx| {
                                    s.update_settings(cx, |st| st.widget.opacity_percent = v)
                                });
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let pos_buttons: Vec<AnyElement> = [
            (
                PositionPreset::NearTaskbar,
                t(lang, "Dekat Taskbar", "Near Taskbar"),
            ),
            (PositionPreset::TopRight, t(lang, "Kanan Atas", "Top Right")),
            (PositionPreset::TopLeft, t(lang, "Kiri Atas", "Top Left")),
            (
                PositionPreset::BottomRight,
                t(lang, "Kanan Bawah", "Bottom Right"),
            ),
            (
                PositionPreset::BottomLeft,
                t(lang, "Kiri Bawah", "Bottom Left"),
            ),
            (PositionPreset::Center, t(lang, "Tengah", "Center")),
        ]
        .iter()
        .enumerate()
        .map(|(idx, (pos, label))| {
            let pv = *pos;
            div()
                .child(
                    Button::new(("pos-btn", idx))
                        .outline()
                        .compact()
                        .label(*label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let state = this.state.clone();
                            state.update(cx, |s, _| s.send(UiCommand::MoveWidgetTo(pv)));
                        })),
                )
                .into_any_element()
        })
        .collect();

        let unit_buttons: Vec<AnyElement> = [
            (SpeedUnit::Auto, t(lang, "Otomatis", "Auto")),
            (SpeedUnit::Kbps, "Kbps"),
            (SpeedUnit::Mbps, "Mbps"),
            (SpeedUnit::Gbps, "Gbps"),
            (SpeedUnit::KBps, "KB/s"),
            (SpeedUnit::MBps, "MB/s"),
            (SpeedUnit::GBps, "GB/s"),
        ]
        .iter()
        .enumerate()
        .map(|(idx, (u, label))| {
            let u_val = *u;
            div()
                .child(
                    Button::new(("unit-btn", idx))
                        .compact()
                        .label(*label)
                        .when(st.widget.speed_unit == u_val, |b| {
                            b.info().aria_selected(true)
                        })
                        .when(st.widget.speed_unit != u_val, |b| b.outline())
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

        let indicator_buttons: Vec<AnyElement> = [
            (IndicatorStyle::Arrows, "↓ ↑"),
            (
                IndicatorStyle::BoldArrows,
                t(lang, "Panah Tebal", "Bold Arrows"),
            ),
            (IndicatorStyle::Chevrons, "▾ ▴"),
            (IndicatorStyle::Angles, "‹ ›"),
            (IndicatorStyle::Triangles, "▼ ▲"),
            (IndicatorStyle::Circles, "● ○"),
            (IndicatorStyle::Letters, "D U"),
            (IndicatorStyle::None, t(lang, "Tanpa simbol", "None")),
        ]
        .iter()
        .enumerate()
        .map(|(idx, (ind, label))| {
            let iv = *ind;
            div()
                .child(
                    Button::new(("ind-btn", idx))
                        .compact()
                        .label(*label)
                        .when(st.widget.indicator == iv, |b| b.info().aria_selected(true))
                        .when(st.widget.indicator != iv, |b| b.outline())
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
            (ThemeMode::System, t(lang, "Ikuti Windows", "Match Windows")),
        ]
        .iter()
        .enumerate()
        .map(|(idx, (mode, label))| {
            let m = *mode;
            div()
                .child(
                    Button::new(("theme-btn", idx))
                        .compact()
                        .label(*label)
                        .when(st.app_theme == m, |b| b.info().aria_selected(true))
                        .when(st.app_theme != m, |b| b.outline())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.set_theme(m, window, cx);
                        })),
                )
                .into_any_element()
        })
        .collect();

        let refresh_buttons: Vec<AnyElement> = [
            (500u32, t(lang, "Cepat (0,5 dtk)", "Fast (0.5 s)")),
            (1_000, t(lang, "Normal (1 dtk)", "Normal (1 s)")),
            (2_000, t(lang, "Hemat (2 dtk)", "Slow (2 s)")),
            (
                5_000,
                t(lang, "Hemat Baterai (5 dtk)", "Battery Saver (5 s)"),
            ),
        ]
        .iter()
        .enumerate()
        .map(|(idx, (ms, label))| {
            let m = *ms;
            div()
                .child(
                    Button::new(("refresh-btn", idx))
                        .compact()
                        .label(*label)
                        .when(st.widget.refresh_interval_ms == m, |b| {
                            b.info().aria_selected(true)
                        })
                        .when(st.widget.refresh_interval_ms != m, |b| b.outline())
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

        let font_size_buttons: Vec<AnyElement> = [9u16, 10, 11, 12, 14, 16]
            .iter()
            .enumerate()
            .map(|(idx, pt)| {
                let f = *pt;
                div()
                    .child(
                        Button::new(("fs-btn", idx))
                            .compact()
                            .label(format!("{f}"))
                            .when(st.widget.font_size_pt == f, |b| {
                                b.info().aria_selected(true)
                            })
                            .when(st.widget.font_size_pt != f, |b| b.outline())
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

        let decimals_buttons: Vec<AnyElement> = [0u8, 1, 2, 3]
            .iter()
            .enumerate()
            .map(|(idx, dec)| {
                let d = *dec;
                div()
                    .child(
                        Button::new(("dec-btn", idx))
                            .compact()
                            .label(d.to_string())
                            .when(st.widget.decimals == d, |b| b.info().aria_selected(true))
                            .when(st.widget.decimals != d, |b| b.outline())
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

        let cur_scale = st.widget.scale_percent.clamp(70, 150);
        let scale_buttons: Vec<AnyElement> = [
            (75u8, "XS (75%)"),
            (85, "S (85%)"),
            (100, "M (100%)"),
            (120, "L (120%)"),
            (140, "XL (140%)"),
        ]
        .into_iter()
        .enumerate()
        .map(|(idx, (pct, lbl))| {
            div()
                .child(
                    Button::new(("scale-btn", idx))
                        .compact()
                        .label(lbl)
                        .when(cur_scale == pct, |b| b.info().aria_selected(true))
                        .when(cur_scale != pct, |b| b.outline())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.state.read(cx).send(UiCommand::SetWidgetScale(pct));
                        })),
                )
                .into_any_element()
        })
        .collect();

        let set_row = |label: &'static str, controls: Vec<AnyElement>| {
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_start()
                .gap_2()
                .py_1()
                .child(
                    div()
                        .w(px(132.))
                        .flex_shrink_0()
                        .pt(px(4.))
                        .text_sm()
                        .text_color(rgb(p.text_muted))
                        .child(label),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .children(controls),
                )
        };

        let tabs = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_2()
            .children(
                [
                    (0u8, t(lang, "Widget Mini", "Mini Widget")),
                    (1, t(lang, "Tema & Kulit", "Theme & Skins")),
                    (2, t(lang, "Teks & Unit", "Text & Units")),
                    (3, t(lang, "Perilaku & Daya", "Behavior & Power")),
                    (4, t(lang, "Data & Log", "Data & Logs")),
                ]
                .into_iter()
                .map(|(tab_id, lbl)| {
                    Button::new(("settings-tab", tab_id as usize))
                        .compact()
                        .label(lbl)
                        .when(self.settings_tab == tab_id, |b| {
                            b.info().aria_selected(true)
                        })
                        .when(self.settings_tab != tab_id, |b| b.outline())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.settings_tab = tab_id;
                            cx.notify();
                        }))
                }),
            );

        let custom_shape_buttons: Vec<AnyElement> = s
            .custom_shapes
            .iter()
            .enumerate()
            .map(|(idx, sh)| {
                let sid = sh.id.clone();
                let active = st.widget.layout == WidgetLayout::Custom
                    && st.widget.custom_shape_id.as_deref() == Some(sid.as_str());
                div()
                    .child(
                        Button::new(("custom-shape-btn", idx))
                            .compact()
                            .label(sh.name.clone())
                            .when(active, |b| b.info().aria_selected(true))
                            .when(!active, |b| b.outline())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let id = sid.clone();
                                let state = this.state.clone();
                                state.update(cx, |s, cx| {
                                    s.update_settings(cx, |cfg| {
                                        cfg.widget.layout = WidgetLayout::Custom;
                                        cfg.widget.custom_shape_id = Some(id.clone());
                                    });
                                    s.send(UiCommand::SelectCustomShape(id));
                                });
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let skin_swatches: Vec<AnyElement> = AppSkin::ALL
            .iter()
            .enumerate()
            .map(|(idx, &skin)| {
                let active = st.app_skin == skin;
                let preview_p = palette_for_skin(skin, s.active_custom_theme());
                div()
                    .id(("app-skin-swatch", idx))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .bg(rgb(if active { p.active_bg } else { p.background }))
                    .border_1()
                    .border_color(rgb(if active { p.accent } else { p.border }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _ev, window, cx| {
                            this.set_skin(skin, None, window, cx);
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(2.))
                            .child(
                                div()
                                    .w(px(12.))
                                    .h(px(12.))
                                    .rounded_sm()
                                    .bg(rgb(preview_p.background))
                                    .border_1()
                                    .border_color(rgb(preview_p.border)),
                            )
                            .child(
                                div()
                                    .w(px(10.))
                                    .h(px(12.))
                                    .rounded_sm()
                                    .bg(rgb(preview_p.accent)),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(if active {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(rgb(if active { p.active_fg } else { p.text }))
                            .child(skin_label(skin)),
                    )
                    .into_any_element()
            })
            .collect();

        let custom_theme_buttons: Vec<AnyElement> = s
            .custom_themes
            .iter()
            .enumerate()
            .map(|(idx, th)| {
                let tid = th.id.clone();
                let active = st.app_skin == AppSkin::Custom
                    && st.custom_theme_id.as_deref() == Some(tid.as_str());
                div()
                    .child(
                        Button::new(("custom-theme-btn", idx))
                            .compact()
                            .label(th.name.clone())
                            .when(active, |b| b.info().aria_selected(true))
                            .when(!active, |b| b.outline())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.set_skin(AppSkin::Custom, Some(tid.clone()), window, cx);
                            })),
                    )
                    .into_any_element()
            })
            .collect();

        let tab_body: AnyElement = match self.settings_tab {
            0 => card_shell(p)
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                                    lang,
                                    "Pratinjau Langsung",
                                    "Live Preview",
                                )))
                                .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                                    lang,
                                    "Seret widget bebas · Tarik pojok kanan bawah / Ctrl+Scroll untuk ukuran · Klik kanan menu cepat",
                                    "Drag anywhere · Drag bottom-right corner or Ctrl+Scroll to resize · Right-click quick menu",
                                ))),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap_2()
                                .child(
                                    Button::new("snap-taskbar-settings")
                                        .outline()
                                        .compact()
                                        .label(t(lang, "Tempel Taskbar", "Snap to Taskbar"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.state
                                                .read(cx)
                                                .send(UiCommand::SnapWidgetToTaskbar);
                                        })),
                                )
                                .child(
                                    Button::new("toggle-widget-settings")
                                        .primary()
                                        .compact()
                                        .label(t(lang, "Tampilkan / Sembunyikan", "Show / Hide"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.state
                                                .read(cx)
                                                .send(UiCommand::ToggleWidgetWindow);
                                        })),
                                )
                                .child(
                                    Button::new("reset-widget-settings")
                                        .outline()
                                        .compact()
                                        .label(t(lang, "Reset", "Reset"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.state
                                                .read(cx)
                                                .send(UiCommand::ResetWidgetDefaults);
                                        })),
                                ),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .py_5()
                        .rounded_md()
                        .bg(rgb(p.background))
                        .border_1()
                        .border_color(rgb(p.border_soft))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .child(render_widget_surface(s, p, true))
                        .child(
                            div()
                                .font_family(NUMERIC_FONT)
                                .text_xs()
                                .text_color(rgb(p.text_muted))
                                .child({
                                    let (ww, wh) = effective_widget_size(s);
                                    format!("{cur_scale}%  ·  {ww:.0} × {wh:.0} px")
                                }),
                        ),
                )
                .child(set_row(
                    t(lang, "Bentuk (33 + Kustom)", "Shapes (33 + Custom)"),
                    layout_buttons,
                ))
                .child(set_row(
                    t(lang, "Bentuk Kustom", "Custom Shapes"),
                    if custom_shape_buttons.is_empty() {
                        vec![
                            div()
                                .text_xs()
                                .text_color(rgb(p.text_muted))
                                .child(t(
                                    lang,
                                    "Belum ada JSON bentuk kustom.",
                                    "No custom shape JSON files loaded.",
                                ))
                                .into_any_element(),
                            Button::new("set-open-shapes")
                                .outline()
                                .compact()
                                .label(t(lang, "Buka Folder", "Open Folder"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.read(cx).send(UiCommand::OpenShapesFolder);
                                }))
                                .into_any_element(),
                            Button::new("set-reload-shapes")
                                .ghost()
                                .compact()
                                .label(t(lang, "Muat Ulang", "Reload"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.read(cx).send(UiCommand::ReloadCustomAssets);
                                }))
                                .into_any_element(),
                        ]
                    } else {
                        custom_shape_buttons
                            .into_iter()
                            .chain([Button::new("set-reload-shapes")
                                .ghost()
                                .compact()
                                .label(t(lang, "Muat Ulang", "Reload"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.read(cx).send(UiCommand::ReloadCustomAssets);
                                }))
                                .into_any_element()])
                            .collect()
                    },
                ))
                .child(set_row(
                    t(lang, "Ukuran", "Size"),
                    [
                        Button::new("scale-minus")
                            .outline()
                            .compact()
                            .label("−")
                            .disabled(cur_scale <= 70)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                let next = cur_scale.saturating_sub(5).max(70);
                                this.state.read(cx).send(UiCommand::SetWidgetScale(next));
                            }))
                            .into_any_element(),
                    ]
                    .into_iter()
                    .chain(scale_buttons)
                    .chain([Button::new("scale-plus")
                        .outline()
                        .compact()
                        .label("+")
                        .disabled(cur_scale >= 150)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let next = cur_scale.saturating_add(5).min(150);
                            this.state.read(cx).send(UiCommand::SetWidgetScale(next));
                        }))
                        .into_any_element()])
                    .collect(),
                ))
                .child(set_row(t(lang, "Sudut", "Corners"), corner_buttons))
                .child(set_row(t(lang, "Kejelasan", "Opacity"), opacity_buttons))
                .child(set_row(t(lang, "Pindahkan ke", "Move to"), pos_buttons))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .pt_2()
                        .child(
                            Switch::new("allow-taskbar-overlap")
                                .checked(st.allow_taskbar_overlap)
                                .on_change(cx.listener(|this, val: &bool, _, cx| {
                                    let v = *val;
                                    let state = this.state.clone();
                                    state.update(cx, |s, cx| {
                                        s.update_settings(cx, |cfg| {
                                            cfg.allow_taskbar_overlap = v;
                                        });
                                        s.send(UiCommand::ToggleAllowTaskbarOverlap(v));
                                    });
                                })),
                        )
                        .child(div().text_sm().child(t(
                            lang,
                            "Tetap di atas taskbar (izin geser ke area taskbar)",
                            "Keep above taskbar (allow taskbar overlap)",
                        ))),
                )
                .into_any_element(),
            1 => card_shell(p)
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_3()
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                    lang,
                    "Tema Aplikasi, 32 Kulit & Warna Widget",
                    "App Theme, 32 Skins & Widget Colors",
                )))
                .child(set_row(t(lang, "Mode dasar", "Base mode"), theme_buttons))
                .child(set_row(
                    t(lang, "Kulit (32 + Kustom)", "Skins (32 + Custom)"),
                    skin_swatches,
                ))
                .child(set_row(
                    t(lang, "Tema Kustom", "Custom Themes"),
                    custom_theme_buttons
                        .into_iter()
                        .chain([
                            Button::new("set-open-themes")
                                .outline()
                                .compact()
                                .label(t(lang, "Buka Folder Themes", "Open Themes Folder"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.read(cx).send(UiCommand::OpenThemesFolder);
                                }))
                                .into_any_element(),
                            Button::new("set-reload-themes")
                                .ghost()
                                .compact()
                                .label(t(lang, "Muat Ulang", "Reload"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.read(cx).send(UiCommand::ReloadCustomAssets);
                                }))
                                .into_any_element(),
                        ])
                        .collect(),
                ))
                .when(!s.custom_asset_errors.is_empty(), |d| {
                    d.child(
                        div()
                            .p_2()
                            .rounded_sm()
                            .bg(rgb(p.tag_err.bg))
                            .text_xs()
                            .text_color(rgb(p.tag_err.fg))
                            .child(format!(
                                "{} {}",
                                s.custom_asset_errors.len(),
                                t(
                                    lang,
                                    "file kustom gagal validasi. Lihat detail di Komunitas & Panduan.",
                                    "custom files failed validation. Check Community & Docs for details."
                                ),
                            )),
                    )
                })
                .child(set_row(
                    t(lang, "Warna widget", "Widget colors"),
                    preset_buttons,
                ))
                .into_any_element(),
            2 => div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    card_shell(p)
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                            lang,
                            "Bahasa, Satuan & Format Teks",
                            "Language, Units & Text Format",
                        )))
                .child(set_row(
                    t(lang, "Bahasa", "Language"),
                    vec![
                        Button::new("lang-id")
                            .compact()
                            .label("Indonesia")
                            .when(st.language == Language::Id, |b| {
                                b.info().aria_selected(true)
                            })
                            .when(st.language != Language::Id, |b| b.outline())
                            .on_click(cx.listener(|this, _, _, cx| {
                                let state = this.state.clone();
                                state.update(cx, |s, cx| {
                                    s.update_settings(cx, |st| st.language = Language::Id)
                                });
                            }))
                            .into_any_element(),
                        Button::new("lang-en")
                            .compact()
                            .label("English")
                            .when(st.language == Language::En, |b| {
                                b.info().aria_selected(true)
                            })
                            .when(st.language != Language::En, |b| b.outline())
                            .on_click(cx.listener(|this, _, _, cx| {
                                let state = this.state.clone();
                                state.update(cx, |s, cx| {
                                    s.update_settings(cx, |st| st.language = Language::En)
                                });
                            }))
                            .into_any_element(),
                    ],
                ))
                .child(set_row(t(lang, "Satuan", "Unit"), unit_buttons))
                .child(set_row(
                    t(lang, "Desimal", "Decimals"),
                    decimals_buttons,
                ))
                .child(set_row(
                    t(lang, "Ukuran teks", "Text size"),
                    font_size_buttons,
                ))
                .child(set_row(
                    t(lang, "Tanda panah", "Arrows"),
                    indicator_buttons,
                ))
                .child(
                    div().pt_2().flex().flex_col().gap_1().children([
                        switch_row("set-download-first", t(lang, "Unduh tampil terlebih dahulu", "Show download first"), st.widget.download_first, "download_first", cx),
                        switch_row("set-show-units", t(lang, "Tampilkan satuan (Mbps/KB)", "Show unit labels"), st.widget.show_units, "show_units", cx),
                        switch_row("set-font-bold", t(lang, "Tebalkan angka", "Bold numbers"), st.widget.font_bold, "font_bold", cx),
                        switch_row("set-sparkline", t(lang, "Grafik mini pada mode Dua Baris", "Mini graph in Two Row mode"), st.widget.sparkline, "sparkline", cx),
                        switch_row("set-show-header", t(lang, "Bilah judul kecil di widget", "Small title bar on widget"), st.widget.show_header, "show_header", cx),
                        switch_row("set-transparent", t(lang, "Latar belakang bening", "See-through background"), st.widget.colors.transparent_background, "transparent_background", cx),
                    ]),
                )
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
                            "Mode Kapsul Mini gabungkan unduh + unggah",
                            "Mini Pill combines download + upload",
                        ))),
                ),
                )
                .child(crate::panels_v07::render_font_icon_actions_card(
                    p, lang, s, cx,
                ))
                .into_any_element(),
            3 => div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    card_shell(p)
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                            lang,
                            "Perilaku Widget, Daya & Awal Windows",
                            "Widget Behavior, Power & Windows Startup",
                        )))
                        .child(match s.on_battery {
                            Some(true) => badge(
                                t(lang, "Sedang memakai baterai", "Running on battery"),
                                p.tag_warn,
                            ),
                            Some(false) => badge(
                                t(lang, "Daya listrik (AC)", "Plugged in (AC)"),
                                p.tag_ok,
                            ),
                            None => badge(
                                t(lang, "Desktop / tidak terdeteksi", "Desktop / unknown"),
                                p.tag_neutral,
                            ),
                        }),
                )
                .child(set_row(
                    t(lang, "Kecepatan perbarui", "Update speed"),
                    refresh_buttons,
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_3()
                        .py_1()
                        .child(
                            Switch::new("battery-saver-auto")
                                .checked(st.battery_saver_auto)
                                .on_change(cx.listener(|this, val: &bool, _, cx| {
                                    let v = *val;
                                    let state = this.state.clone();
                                    state.update(cx, |s, cx| {
                                        s.update_settings(cx, |cfg| cfg.battery_saver_auto = v)
                                    });
                                })),
                        )
                        .child(div().text_sm().child(t(
                            lang,
                            "Hemat baterai otomatis saat laptop tidak dicas",
                            "Auto Battery Saver when running on battery",
                        ))),
                )
                .children([
                    switch_row("set-on-launch", t(lang, "Munculkan widget saat aplikasi dibuka", "Show widget when app starts"), st.widget.show_on_launch, "show_on_launch", cx),
                    switch_row("set-always-on-top", t(lang, "Selalu tampil di atas aplikasi lain", "Always stay on top"), st.widget.always_on_top, "always_on_top", cx),
                    switch_row("set-lock-pos", t(lang, "Kunci posisi agar tidak terseret", "Lock widget position"), st.widget.lock_position, "lock_position", cx),
                    switch_row("set-click-through", t(lang, "Tembus klik saat posisi terkunci (Ctrl+Alt+W tampil/sembunyi)", "Click-through when locked (Ctrl+Alt+W toggles widget)"), st.widget.click_through_when_locked, "click_through_when_locked", cx),
                    switch_row("set-sys-metrics", t(lang, "Tampilkan CPU & RAM mini di widget", "Show mini CPU & RAM on widget"), st.widget.show_sys_metrics, "show_sys_metrics", cx),
                    switch_row("set-hide-fs", t(lang, "Sembunyikan saat game atau video layar penuh", "Hide during fullscreen games or videos"), st.widget.hide_in_fullscreen, "hide_in_fullscreen", cx),
                ])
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
                            "Jalankan otomatis saat Windows menyala",
                            "Start automatically when Windows turns on",
                        ))),
                )
                .child(
                    div()
                        .pt_3()
                        .border_t_1()
                        .border_color(rgb(p.border_soft))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(t(
                            lang,
                            "Profil Cepat (tema + bentuk + interval)",
                            "Quick Profiles (skin + shape + interval)",
                        )))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap_2()
                                .children(
                                    speed_network_watch_core::v06::AppProfile::ALL
                                        .iter()
                                        .enumerate()
                                        .map(|(i, prof)| {
                                            let active = st.active_profile == Some(*prof);
                                            let pf = *prof;
                                            Button::new(("quick-profile", i))
                                                .compact()
                                                .when(active, |b| b.info().aria_selected(true))
                                                .when(!active, |b| b.outline())
                                                .label(pf.label())
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.state
                                                        .read(cx)
                                                        .send(UiCommand::ApplyProfile(pf));
                                                }))
                                        }),
                                ),
                        ),
                )
                .child(
                    div()
                        .pt_3()
                        .border_t_1()
                        .border_color(rgb(p.border_soft))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_3()
                                .child(
                                    Switch::new("alerts-enabled-switch")
                                        .checked(st.alerts.enabled)
                                        .on_change(cx.listener(|this, val: &bool, _, cx| {
                                            let v = *val;
                                            let state = this.state.clone();
                                            state.update(cx, |s, cx| {
                                                s.update_settings(cx, |cfg| {
                                                    cfg.alerts.enabled = v
                                                })
                                            });
                                        })),
                                )
                                .child(div().text_sm().child(t(
                                    lang,
                                    "Aktifkan peringatan ambang & anomali (RAM/ping/kecepatan)",
                                    "Enable threshold & anomaly alerts (RAM/ping/speed)",
                                ))),
                        )
                .child(set_row(
                    t(lang, "GeoIP & Blocklist", "GeoIP & Blocklist"),
                    vec![
                        Button::new("import-geoip-btn")
                            .outline()
                            .compact()
                            .label(t(
                                lang,
                                "Impor GeoIP CSV Lokal...",
                                "Import Offline GeoIP CSV...",
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.read(cx).send(UiCommand::PickGeoIpFile);
                            }))
                            .into_any_element(),
                        Button::new("import-blocklist-btn")
                            .outline()
                            .compact()
                            .label(t(
                                lang,
                                "Impor Blocklist CSV...",
                                "Import Blocklist CSV...",
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.read(cx).send(UiCommand::PickBlocklistFile);
                            }))
                            .into_any_element(),
                    ]
                    .into_iter()
                    .chain((s.geoip_count > 0).then(|| {
                        badge(format!("GeoIP: {}", s.geoip_count), p.tag_ok).into_any_element()
                    }))
                    .chain((s.blocklist_count > 0).then(|| {
                        badge(format!("Blocklist: {}", s.blocklist_count), p.tag_warn)
                            .into_any_element()
                    }))
                    .collect(),
                ))
                .child(set_row(
                    t(lang, "Webhook", "Webhook"),
                    vec![Button::new("paste-webhook-btn")
                        .outline()
                        .compact()
                        .label(t(lang, "Tempel URL Webhook", "Paste Webhook URL"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(txt) = cx.read_from_clipboard().and_then(|c| c.text()) {
                                this.state
                                    .read(cx)
                                    .send(UiCommand::SetAlertWebhookUrl(txt));
                            }
                        }))
                        .into_any_element()]
                    .into_iter()
                    .chain(st.alerts.webhook_enabled.then(|| {
                        Button::new("test-webhook-btn")
                            .outline()
                            .compact()
                            .label(t(lang, "Uji Webhook", "Test Webhook"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.read(cx).send(UiCommand::TestAlertWebhook);
                            }))
                            .into_any_element()
                    }))
                    .chain(st.alerts.webhook_enabled.then(|| {
                        Button::new("clear-webhook-btn")
                            .outline()
                            .compact()
                            .label(t(lang, "Hapus Webhook", "Clear Webhook"))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state
                                    .read(cx)
                                    .send(UiCommand::SetAlertWebhookUrl(String::new()));
                            }))
                            .into_any_element()
                    }))
                    .collect(),
                ))
                .child(set_row(
                    t(lang, "Riwayat 24 Jam", "24h History"),
                    vec![Button::new("clear-conn-history-btn")
                        .outline()
                        .compact()
                        .label(format!(
                            "{} ({})",
                            t(lang, "Hapus Riwayat 24 Jam", "Clear 24h History"),
                            s.connection_history_count
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.state
                                .read(cx)
                                .send(UiCommand::ClearConnectionHistory);
                        }))
                        .into_any_element()],
                ))
                )
                .child(
                    div().pt_2().flex().flex_row().flex_wrap().gap_2().child(
                        Button::new("reset-monitor-settings")
                            .outline()
                            .compact()
                            .label(t(lang, "Reset Pilihan Koneksi", "Reset Connections"))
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
                .child(crate::panels_v07::render_scheduled_ping_card(
                    p, lang, s, cx,
                ))
                .into_any_element(),
            _ => card_shell(p)
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap_3()
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                    lang,
                    "Data Lokal, Privasi & Catatan",
                    "Local Data, Privacy & Logs",
                )))
                .child(div().text_sm().text_color(rgb(p.text_muted)).child(t(
                    lang,
                    "Semua pengaturan, riwayat kecepatan, dan catatan aktivitas hanya disimpan di komputer ini. Tidak ada pelacakan, iklan, atau pengiriman data otomatis.",
                    "All settings, speed history, and activity logs stay strictly on this PC. Zero tracking, zero ads, and no background uploads.",
                )))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("open-logs-from-set")
                                .primary()
                                .compact()
                                .label(t(lang, "Lihat Catatan Aktivitas", "View Activity Log"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.on_nav_clicked(Page::Logs, cx);
                                })),
                        )
                        .child(
                            Button::new("open-config-dir")
                                .outline()
                                .compact()
                                .label(t(lang, "Buka Folder Data", "Open Data Folder"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.read(cx).send(UiCommand::OpenConfigFolder);
                                })),
                        )
                        .child(
                            Button::new("open-logs-dir-set")
                                .outline()
                                .compact()
                                .label(t(lang, "Buka Folder Log", "Open Logs Folder"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.read(cx).send(UiCommand::OpenLogsFolder);
                                })),
                        )
                        .child(
                            Button::new("open-crash-dir-set")
                                .outline()
                                .compact()
                                .label(t(lang, "Laporan Kendala", "Crash Reports"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.read(cx).send(UiCommand::OpenCrashesFolder);
                                })),
                        )
                        .child(
                            Button::new("open-shapes-dir-set")
                                .outline()
                                .compact()
                                .label(t(lang, "Folder Shapes", "Shapes Folder"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.read(cx).send(UiCommand::OpenShapesFolder);
                                })),
                        )
                        .child(
                            Button::new("open-themes-dir-set")
                                .outline()
                                .compact()
                                .label(t(lang, "Folder Themes", "Themes Folder"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.state.read(cx).send(UiCommand::OpenThemesFolder);
                                })),
                        ),
                )
                .into_any_element(),
        };

        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_4()
            .child(page_intro(
                p,
                t(
                    lang,
                    "Semua perubahan langsung berlaku dan tersimpan otomatis.",
                    "Every change applies immediately and saves automatically.",
                ),
            ))
            .child(tabs)
            .child(tab_body)
    }

    fn render_about(
        &self,
        p: &Palette,
        lang: Language,
        s: &AppState,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let url = "https://github.com/primahagantha/speed-network-watch".to_owned();
        let crash_expanded = self.crash_expanded;
        let crash_section = s.last_crash.as_ref().map(|crash| {
            let excerpt_copy = crash.excerpt.clone();
            let short_summary = crash
                .excerpt
                .lines()
                .find(|l| l.starts_with("- Panic:"))
                .or_else(|| crash.excerpt.lines().find(|l| l.starts_with("- Location:")))
                .map(|l| l.trim_start_matches("- ").to_owned())
                .unwrap_or_else(|| {
                    t(
                        lang,
                        "Klik Lihat Detail untuk membaca catatan teknis.",
                        "Click Show Details to view technical notes.",
                    )
                    .to_owned()
                });
            card_shell(p)
                .w_full()
                .min_w_0()
                .p_5()
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .justify_between()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(p.warning))
                                .child(t(
                                    lang,
                                    "Tercatat kendala dari sesi sebelumnya",
                                    "Previous issue report found",
                                )),
                        )
                        .child(badge(crash.file_name.clone(), p.tag_warn)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(p.text_muted))
                        .child(t(
                            lang,
                            "Tidak paham isi error di bawah? Tidak masalah. Klik Kirim Laporan lalu pilih 'Tidak tahu'. Data pribadi sudah disamarkan.",
                            "Not sure what this error means? Click Report on GitHub and choose 'Not sure'. Personal details are already redacted.",
                        )),
                )
                .when(!crash_expanded, |d| {
                    d.child(
                        div()
                            .px_3()
                            .py_2()
                            .rounded_sm()
                            .bg(rgb(p.card_alt))
                            .font_family(NUMERIC_FONT)
                            .text_xs()
                            .text_color(rgb(p.text_muted))
                            .child(short_summary),
                    )
                })
                .when(crash_expanded, |d| {
                    d.child(
                        div()
                            .p_3()
                            .rounded_sm()
                            .bg(rgb(p.card_alt))
                            .font_family(NUMERIC_FONT)
                            .text_xs()
                            .text_color(rgb(p.text))
                            .child(crash.excerpt.clone()),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("toggle-crash-details")
                                .outline()
                                .compact()
                                .label(if crash_expanded {
                                    t(lang, "Sembunyikan Detail", "Show Less")
                                } else {
                                    t(lang, "Lihat Detail", "Show More")
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.crash_expanded = !this.crash_expanded;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("report-crash-github")
                                .primary()
                                .compact()
                                .label(t(lang, "Kirim Laporan ke GitHub", "Report on GitHub"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let st = this.state.clone();
                                    st.update(cx, |s, _| s.send(UiCommand::ReportCrashToGitHub));
                                })),
                        )
                        .child(
                            Button::new("copy-crash-report")
                                .outline()
                                .compact()
                                .label(t(lang, "Salin", "Copy"))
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
                                .label(t(lang, "Hapus", "Delete"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.crash_expanded = false;
                                    let st = this.state.clone();
                                    st.update(cx, |s, _| s.send(UiCommand::ClearCrashReports));
                                })),
                        ),
                )
        });

        let update_card = match s.update_status.clone() {
            Some(Ok(info)) if info.has_update => {
                let progress = s.update_download_pct;
                let notes = if info.full_notes.trim().is_empty() {
                    info.notes_summary.clone()
                } else {
                    info.full_notes.clone()
                };
                card_shell(p)
                    .w_full()
                    .min_w_0()
                    .p_5()
                    .border_1()
                    .border_color(rgb(p.accent))
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.tag_info.fg))
                                    .child(format!(
                                        "{} v{}",
                                        t(lang, "Versi baru tersedia:", "New version available:"),
                                        info.latest_version
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(badge(
                                        format!(
                                            "v{} → v{}",
                                            env!("CARGO_PKG_VERSION"),
                                            info.latest_version
                                        ),
                                        p.tag_info,
                                    ))
                                    .when(!info.published_at.is_empty(), |d| {
                                        d.child(badge(info.published_at.clone(), p.tag_ok))
                                    }),
                            ),
                    )
                    .when(!notes.trim().is_empty(), |d| {
                        d.child(
                            div()
                                .p_3()
                                .rounded_md()
                                .bg(rgb(p.card_alt))
                                .child(crate::markdown::render_markdown(p, &notes, s)),
                        )
                    })
                    .when(!info.asset_names.is_empty(), |d| {
                        d.child(div().text_xs().text_color(rgb(p.text_muted)).child(format!(
                            "{}: {}",
                            t(lang, "Berkas rilis", "Release assets"),
                            info.asset_names.join(", ")
                        )))
                    })
                    .when(s.update_downloading, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(div().text_xs().text_color(rgb(p.text_muted)).child(
                                    format!(
                                        "{} {progress}%",
                                        t(lang, "Mengunduh pembaruan", "Downloading update")
                                    ),
                                ))
                                .child(progress_bar(p.card_alt, p.accent, f64::from(progress))),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .child(
                                Button::new("download-update-btn")
                                    .primary()
                                    .compact()
                                    .disabled(s.update_downloading)
                                    .label(if s.update_ready_to_install {
                                        t(lang, "Unduh Ulang", "Download Again")
                                    } else if s.update_downloading {
                                        t(lang, "Mengunduh...", "Downloading...")
                                    } else {
                                        t(lang, "Unduh Pembaruan", "Download Update")
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.state.read(cx).send(UiCommand::DownloadUpdate);
                                    })),
                            )
                            .child(
                                Button::new("install-update-btn")
                                    .primary()
                                    .compact()
                                    .disabled(!s.update_ready_to_install || s.update_installing)
                                    .label(if s.update_installing {
                                        t(lang, "Memasang...", "Installing...")
                                    } else {
                                        t(lang, "Instal Sekarang", "Install Now")
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.state.update(cx, |s, _| {
                                            s.update_installing = true;
                                            s.send(UiCommand::InstallDownloadedUpdate);
                                        });
                                    })),
                            )
                            .child(
                                Button::new("open-update-release")
                                    .outline()
                                    .compact()
                                    .label(t(lang, "Buka Halaman Rilis", "Open Release Page"))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.state.read(cx).send(UiCommand::OpenCommunityUrl(
                                            info.release_url.clone(),
                                        ));
                                    })),
                            ),
                    )
            }
            Some(Ok(info)) => card_shell(p)
                .w_full()
                .min_w_0()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(badge(
                    format!(
                        "{} (v{})",
                        t(lang, "Sudah versi terbaru", "You are up to date"),
                        info.latest_version
                    ),
                    p.tag_ok,
                ))
                .when(s.update_ready_to_install, |d| {
                    d.child(
                        Button::new("install-ready-update")
                            .primary()
                            .compact()
                            .label(t(
                                lang,
                                "Instal Pembaruan Yang Diunduh",
                                "Install Downloaded Update",
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.read(cx).send(UiCommand::InstallDownloadedUpdate);
                            })),
                    )
                }),
            Some(Err(err)) => card_shell(p)
                .w_full()
                .min_w_0()
                .text_xs()
                .text_color(rgb(p.danger))
                .child(format!(
                    "{}: {err}",
                    t(lang, "Gagal cek pembaruan", "Update check failed")
                )),
            None => div(),
        };

        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_5()
            .pb_6()
            .child(section_header(
                p,
                text(lang, StrKey::NavAbout),
                t(
                    lang,
                    "Mengapa Speed Network Watch dibangun, siapa pembuatnya, dan cara memeriksa pembaruan.",
                    "Why Speed Network Watch exists, who maintains it, and how to check for updates.",
                ),
            ))
            .child(
                card_shell(p)
                    .w_full()
                    .min_w_0()
                    .p_6()
                    .flex()
                    .flex_col()
                    .gap_5()
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .justify_between()
                            .items_center()
                            .gap_4()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap_4()
                                    .child(crate::active_brand_logo(
                                        52.0,
                                        s.active_custom_theme()
                                            .map(|th| th.logo_svg.as_str())
                                            .unwrap_or(""),
                                        s.active_custom_theme()
                                            .map(|th| th.logo_image.as_str())
                                            .unwrap_or(""),
                                        cx,
                                    ))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .text_xl()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(p.text))
                                                    .child(format!(
                                                        "Speed Network Watch v{}",
                                                        env!("CARGO_PKG_VERSION")
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(rgb(p.text_muted))
                                                    .child(format!(
                                                        "{}  ·  {}",
                                                        text(lang, StrKey::AppTagline),
                                                        t(
                                                            lang,
                                                            "Windows & Linux · Rust + GPUI",
                                                            "Windows & Linux · Rust + GPUI"
                                                        )
                                                    )),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(
                                        Button::new("check-updates-btn")
                                            .primary()
                                            .compact()
                                            .disabled(s.update_checking)
                                            .label(if s.update_checking {
                                                t(lang, "Memeriksa...", "Checking...")
                                            } else {
                                                t(lang, "Cek Pembaruan", "Check for Updates")
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let st = this.state.clone();
                                                st.update(cx, |s, _| {
                                                    s.update_checking = true;
                                                    s.send(UiCommand::CheckForUpdates);
                                                });
                                            })),
                                    )
                                    .child(
                                        Button::new("open-repo-url")
                                            .outline()
                                            .compact()
                                            .label(t(lang, "Repositori GitHub", "GitHub Repository"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let st = this.state.clone();
                                                st.update(cx, |s, _| {
                                                    s.send(UiCommand::OpenRepoUrl)
                                                });
                                            })),
                                    )
                                    .child(
                                        Button::new("report-bug-github")
                                            .outline()
                                            .compact()
                                            .label(t(lang, "Laporkan Masalah", "Report a Problem"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let st = this.state.clone();
                                                st.update(cx, |s, _| {
                                                    s.send(UiCommand::ReportCrashToGitHub)
                                                });
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .pt_4()
                            .border_t_1()
                            .border_color(rgb(p.border_soft))
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .justify_between()
                            .items_center()
                            .gap_3()
                            .child(switch_row(
                                "about-auto-update",
                                t(
                                    lang,
                                    "Cek pembaruan otomatis saat dibuka",
                                    "Check for updates on startup",
                                ),
                                s.settings.auto_check_updates,
                                "auto_check_updates",
                                cx,
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(p.text_muted))
                                    .child(format!("© primahagantha · {GITHUB_REPO_URL_VALUE}")),
                            ),
                    ),
            )
            .child(update_card)
            .children(crash_section)
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_5()
                    .child(
                        card_shell(p)
                            .flex_1()
                            .min_w(px(320.))
                            .p_6()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.text))
                                    .child(t(
                                        lang,
                                        "Mengapa Proyek Ini Dibangun",
                                        "Why This Exists",
                                    )),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(p.text_muted))
                                    .child(t(
                                        lang,
                                        "Banyak pemantau kecepatan jaringan mengunci tampilan di balik langganan, menyisipkan runtime browser berat, meminta hak Administrator, atau menggandakan angka saat VPN aktif. Speed Network Watch dibuat sebagai satu biner native Rust + GPUI yang ringan, bebas iklan, dan jujur pada batas sistem operasi.",
                                        "Most bandwidth meters lock layouts behind subscriptions, ship heavy embedded browsers, require Administrator rights, or double-count traffic behind VPNs. Speed Network Watch exists as one lightweight native Rust + GPUI binary that stays open, quiet, and honest about OS limits.",
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .pt_1()
                                    .child(bullet(
                                        p,
                                        t(
                                            lang,
                                            "Tanpa pelacakan, tanpa akun, dan tanpa langganan.",
                                            "No telemetry, no accounts, and no subscriptions.",
                                        ),
                                    ))
                                    .child(bullet(
                                        p,
                                        t(
                                            lang,
                                            "Riwayat pemakaian dan catatan aktivitas tersimpan lokal di perangkat Anda.",
                                            "Usage history and activity logs stay strictly on your device.",
                                        ),
                                    ))
                                    .child(bullet(
                                        p,
                                        t(
                                            lang,
                                            "Laporan kendala hanya dikirim bila Anda sendiri membuka GitHub.",
                                            "Crash reports never leave your machine unless you open GitHub.",
                                        ),
                                    )),
                            )
                            .child(
                                div()
                                    .pt_3()
                                    .border_t_1()
                                    .border_color(rgb(p.border_soft))
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(badge("Rust 1.85+", p.tag_neutral))
                                    .child(badge("GPUI Kit 1.1", p.tag_neutral))
                                    .child(badge("MIT OR Apache-2.0", p.tag_info))
                                    .child(badge(
                                        t(lang, "Tanpa Admin", "No Admin"),
                                        p.tag_ok,
                                    )),
                            ),
                    )
                    .child(
                        card_shell(p)
                            .flex_1()
                            .min_w(px(320.))
                            .p_6()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(p.text))
                                    .child(t(
                                        lang,
                                        "Tautan & Kontributor",
                                        "Links & Contributors",
                                    )),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(p.text_muted))
                                    .child(t(
                                        lang,
                                        "Terima kasih kepada setiap kontributor kode, tema, terjemahan, dokumentasi, dan laporan bug. Gunakan tautan di bawah untuk menjelajahi proyek atau ikut berkontribusi.",
                                        "Thanks to everyone contributing code, themes, translations, documentation, and bug reports. Use the links below to explore the project or get involved.",
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(
                                        Button::new("about-author-profile")
                                            .outline()
                                            .compact()
                                            .label("@primahagantha")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.state
                                                    .read(cx)
                                                    .send(UiCommand::OpenAuthorProfile);
                                            })),
                                    )
                                    .child(
                                        Button::new("about-open-website")
                                            .outline()
                                            .compact()
                                            .label(t(lang, "Dokumentasi Web", "Web Docs"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.state.read(cx).send(
                                                    UiCommand::OpenWebsiteUrl(
                                                        "https://primahagantha.github.io/speed-network-watch/"
                                                            .to_owned(),
                                                    ),
                                                );
                                            })),
                                    )
                                    .child(
                                        Button::new("about-open-community")
                                            .outline()
                                            .compact()
                                            .label(t(
                                                lang,
                                                "Komunitas & Market",
                                                "Community & Market",
                                            ))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.on_nav_clicked(Page::Community, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("about-contributors")
                                            .outline()
                                            .compact()
                                            .label(t(lang, "Kontributor", "Contributors"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.state.read(cx).send(
                                                    UiCommand::OpenCommunityUrl(
                                                        "https://github.com/primahagantha/speed-network-watch/graphs/contributors"
                                                            .to_owned(),
                                                    ),
                                                );
                                            })),
                                    )
                                    .child(
                                        Button::new("about-changelog")
                                            .outline()
                                            .compact()
                                            .label(t(lang, "Catatan Rilis", "Changelog"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.state.read(cx).send(
                                                    UiCommand::OpenCommunityUrl(
                                                        "https://github.com/primahagantha/speed-network-watch/blob/master/CHANGELOG.md"
                                                            .to_owned(),
                                                    ),
                                                );
                                            })),
                                    )
                                    .child(
                                        Button::new("about-contributing")
                                            .outline()
                                            .compact()
                                            .label(t(lang, "Berkontribusi", "Contribute"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.state.read(cx).send(
                                                    UiCommand::OpenCommunityUrl(
                                                        "https://github.com/primahagantha/speed-network-watch/blob/master/CONTRIBUTING.md"
                                                            .to_owned(),
                                                    ),
                                                );
                                            })),
                                    )
                                    .child(
                                        Button::new("copy-repo-url")
                                            .outline()
                                            .compact()
                                            .label(t(lang, "Salin URL", "Copy URL"))
                                            .on_click(
                                                move |_ev: &ClickEvent,
                                                      _w: &mut Window,
                                                      cx: &mut App| {
                                                    cx.write_to_clipboard(
                                                        ClipboardItem::new_string(url.clone()),
                                                    );
                                                },
                                            ),
                                    ),
                            ),
                    ),
            )
            .child(crate::panels_v07::render_crash_wizard_card(
                p, lang, s, cx,
            ))
    }
}

const GITHUB_REPO_URL_VALUE: &str = "https://github.com/primahagantha/speed-network-watch";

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
                        "auto_check_updates" => st.auto_check_updates = v,
                        "show_on_launch" => st.widget.show_on_launch = v,
                        "always_on_top" => st.widget.always_on_top = v,
                        "lock_position" => st.widget.lock_position = v,
                        "click_through_when_locked" => st.widget.click_through_when_locked = v,
                        "show_sys_metrics" => st.widget.show_sys_metrics = v,
                        "hide_in_fullscreen" => st.widget.hide_in_fullscreen = v,
                        "download_first" => st.widget.download_first = v,
                        "show_units" => st.widget.show_units = v,
                        "show_header" => st.widget.show_header = v,
                        "font_bold" => st.widget.font_bold = v,
                        "sparkline" => st.widget.sparkline = v,
                        "transparent_background" => st.widget.colors.transparent_background = v,
                        _ => {}
                    });
                    if field == "auto_check_updates" {
                        s.send(UiCommand::ToggleAutoUpdate(v));
                    }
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
        ServiceKind::Streaming4k => t(lang, "Nonton 4K", "4K Streaming"),
        ServiceKind::Gaming => t(lang, "Main game online", "Online Gaming"),
        ServiceKind::VideoCall => t(lang, "Panggilan video", "Video Calls"),
    }
}

fn rating_label_and_colors(
    lang: Language,
    r: Rating,
    p: &Palette,
) -> (&'static str, crate::theme::TagColors) {
    match r {
        Rating::Excellent => (t(lang, "Sangat lancar", "Excellent"), p.tag_ok),
        Rating::Good => (t(lang, "Lancar", "Good"), p.tag_ok),
        Rating::Fair => (t(lang, "Cukup", "Fair"), p.tag_warn),
        Rating::Poor => (t(lang, "Kurang lancar", "Poor"), p.tag_err),
    }
}

fn reason_label(lang: Language, code: ReasonCode) -> &'static str {
    match code {
        ReasonCode::LowBandwidth => t(lang, "Kecepatan rendah", "Low speed"),
        ReasonCode::HighLatency => t(lang, "Respon lambat", "Slow response"),
        ReasonCode::HighJitter => t(lang, "Koneksi kurang stabil", "Unstable delay"),
        ReasonCode::PacketLoss => t(lang, "Ada data hilang", "Data loss"),
        ReasonCode::Ok => t(lang, "Bagus", "Looks good"),
    }
}

fn bloat_label(lang: Language, g: BufferbloatGrade) -> &'static str {
    match g {
        BufferbloatGrade::A => t(lang, "A (Sangat stabil)", "A (Very stable)"),
        BufferbloatGrade::B => t(lang, "B (Stabil)", "B (Stable)"),
        BufferbloatGrade::C => t(lang, "C (Cukup)", "C (Fair)"),
        BufferbloatGrade::D => t(lang, "D (Kurang stabil)", "D (Unsteady)"),
        BufferbloatGrade::F => t(lang, "F (Lambat saat ramai)", "F (Congested)"),
    }
}

fn quality_card(p: &Palette, lang: Language, s: &AppState) -> impl IntoElement {
    let Some(ping) = s.ping_result.as_ref().filter(|r| r.received > 0) else {
        return card_shell(p)
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child(t(
                lang,
                "Kecocokan pemakaian",
                "Everyday readiness",
            )))
            .child(div().text_xs().text_color(rgb(p.text_muted)).child(t(
                lang,
                "Jalankan cek di atas agar penilaian memakai hasil nyata.",
                "Run a check above so this reflects your actual connection.",
            )))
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
    let stability = bufferbloat_grade(ping_ms.max(1.0), (ping_ms + jitter_ms * 2.0).max(1.0));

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
                .flex()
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
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(p.text))
                .child(format!(
                    "{}: {}",
                    t(lang, "Kestabilan koneksi", "Connection stability"),
                    bloat_label(lang, stability)
                )),
        )
        .child(div().flex().flex_row().gap_3().children(cards))
        .into_any_element()
}
