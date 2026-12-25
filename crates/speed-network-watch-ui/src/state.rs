//! Shared view-model entity observed by both the dashboard window and the floating widget.

use std::collections::VecDeque;

use gpui_kit::Context;
use speed_network_watch_core::community_market::CommunityMarketEntry;
use speed_network_watch_core::connections::SocketEntry;
use speed_network_watch_core::custom_assets::{CustomAppTheme, CustomWidgetShape, ShapeElement};
use speed_network_watch_core::diagnostics::{
    DnsBenchResult, HealthVerdict, OutageRecord, TraceHop,
};
use speed_network_watch_core::hardware::HardwareMetrics;
use speed_network_watch_core::lan::LanDevice;
use speed_network_watch_core::selection::AdapterMode;
use speed_network_watch_core::settings::AppSettings;
use speed_network_watch_core::speedtest::{SpeedTestPhase, SpeedTestProgress, SpeedTestResult};
use speed_network_watch_core::speedtest_servers::SpeedTestSource;
use speed_network_watch_core::wifi_analyzer::NearbyWifi;

use crate::events::{CommandSink, UiCommand};

pub const SPARKLINE_LEN: usize = 60;

#[derive(Debug, Clone, Default)]
pub struct TickView {
    pub download_bps: u64,
    pub upload_bps: u64,
    pub mode_label: String,
    pub selected_summary: String,
    pub fell_back: bool,
    pub sample_count: u64,
}

#[derive(Debug, Clone)]
pub struct AdapterRow {
    pub id: String,
    pub index: u32,
    pub name: String,
    pub description: String,
    pub kind_label: String,
    pub is_up: bool,
    pub link_mbps: u64,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_bps: u64,
    pub tx_bps: u64,
    pub mac: String,
    pub is_default_route: bool,
    pub is_selected: bool,
}

#[derive(Debug, Clone)]
pub struct WifiRow {
    pub description: String,
    pub is_connected: bool,
    pub ssid: String,
    pub profile_name: String,
    pub signal_quality_pct: Option<u32>,
    pub bssid: String,
    pub phy_standard: String,
    pub rx_rate_mbps: f64,
    pub tx_rate_mbps: f64,
    pub qr_payload: String,
}

#[derive(Debug, Clone)]
pub struct ProcessRow {
    pub pid: u32,
    pub name: String,
    pub memory_bytes: u64,
    pub cpu_percent: f32,
}

#[derive(Debug, Clone)]
pub struct NetworkInfoView {
    pub hostname: String,
    pub os_description: String,
    pub dns_servers: Vec<String>,
    pub default_gateway: Option<String>,
    pub local_ipv4: Option<String>,
    pub local_ipv6: Option<String>,
    pub primary_adapter: Option<String>,
    pub adapter_description: Option<String>,
    pub adapter_type: Option<String>,
    pub mac_address: Option<String>,
    pub mtu: Option<u32>,
    pub link_speed_mbps: Option<u64>,
    pub ipv4_prefix_len: Option<u8>,
    pub dns_suffix: Option<String>,
    pub dhcp_enabled: Option<bool>,
    pub dhcp_server: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CrashReportView {
    pub file_name: String,
    pub excerpt: String,
    pub github_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerKind {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct BannerMessage {
    pub kind: BannerKind,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct PingView {
    pub target: String,
    pub sent: u32,
    pub received: u32,
    pub loss_percent: f64,
    pub min_ms: Option<f64>,
    pub avg_ms: Option<f64>,
    pub max_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub samples_ms: Vec<f64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub latest_version: String,
    pub has_update: bool,
    pub release_url: String,
    pub notes_summary: String,
    #[allow(dead_code)]
    pub full_notes: String,
    pub asset_names: Vec<String>,
    pub published_at: String,
}

#[derive(Debug, Clone)]
pub struct SavedWifiProfileView {
    pub interface_guid: String,
    pub interface_description: String,
    pub name: String,
    pub ssid: String,
    pub security: String,
    pub auth_algorithm: String,
    pub cipher_algorithm: String,
    pub has_password: bool,
    pub revealed_password: Option<String>,
    pub qr_payload: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogFilter {
    All,
    Info,
    Ok,
    Warn,
    Error,
}

#[derive(Debug, Clone)]
pub struct LogEntryView {
    pub level: LogFilter,
    pub line: String,
}

#[derive(Clone)]
pub struct AppState {
    pub settings: AppSettings,
    pub tick: TickView,
    pub monitoring_paused: bool,
    pub download_history: VecDeque<u64>,
    pub upload_history: VecDeque<u64>,
    pub session_down_bytes: u64,
    pub session_up_bytes: u64,
    pub adapters: Vec<AdapterRow>,
    pub speedtest_progress: SpeedTestProgress,
    pub speedtest_running: bool,
    pub speedtest_error: Option<String>,
    pub last_result: Option<SpeedTestResult>,
    pub test_history: Vec<SpeedTestResult>,
    pub usage_days: Vec<(String, u64, u64)>,
    pub usage_hourly: Vec<(String, u64, u64)>,
    pub usage_per_adapter: Vec<(String, u64, u64)>,
    pub usage_total_down: u64,
    pub usage_total_up: u64,
    pub wifi: Vec<WifiRow>,
    pub wifi_note: Option<String>,
    pub nearby_wifi: Vec<NearbyWifi>,
    pub lan_devices: Vec<LanDevice>,
    pub lan_scanning: bool,
    pub wifi_scanning: bool,
    pub network_info: Option<NetworkInfoView>,
    pub processes: Vec<ProcessRow>,
    pub connections: Vec<SocketEntry>,
    pub connections_loading: bool,
    pub process_mem: (u64, u64),
    pub cpu_percent: f32,
    pub ram_percent: f32,
    pub hardware: HardwareMetrics,
    pub widget_ping_ms: Option<f64>,
    pub ping_result: Option<PingView>,
    pub ping_running: bool,
    pub ping_target: String,
    pub trace_hops: Vec<TraceHop>,
    pub trace_running: bool,
    pub dns_results: Vec<DnsBenchResult>,
    pub dns_running: bool,
    pub health_verdict: Option<HealthVerdict>,
    pub health_running: bool,
    pub outage_log: Vec<OutageRecord>,
    pub banner: Option<BannerMessage>,
    pub last_crash: Option<CrashReportView>,
    pub log_entries: Vec<LogEntryView>,
    pub custom_shapes: Vec<CustomWidgetShape>,
    pub custom_themes: Vec<CustomAppTheme>,
    pub custom_asset_errors: Vec<String>,
    pub saved_wifi_profiles: Vec<SavedWifiProfileView>,
    pub saved_wifi_loading: bool,
    pub wifi_scan_note: Option<String>,
    pub multi_ping_results: Vec<PingView>,
    pub multi_ping_running: bool,
    pub on_battery: Option<bool>,
    pub update_checking: bool,
    pub update_status: Option<Result<UpdateInfo, String>>,
    pub update_downloading: bool,
    pub update_download_pct: u8,
    pub update_ready_to_install: bool,
    pub update_installing: bool,
    pub speedtest_sources: Vec<SpeedTestSource>,
    pub speedtest_latencies: Vec<(String, Option<f64>)>,
    pub speedtest_ranking: bool,
    pub market_entries: Vec<CommunityMarketEntry>,
    pub market_syncing: bool,
    pub market_status: Option<String>,
    pub editor_selected_element: Option<String>,
    pub editor_shape_id: Option<String>,
    pub editor_theme_id: Option<String>,
    pub pending_nav: Option<crate::events::NavTarget>,
    pub geoip_count: usize,
    pub blocklist_count: usize,
    pub geoip_lookup: std::collections::HashMap<String, String>,
    pub blocklist_hits: std::collections::HashMap<String, String>,
    pub connection_history_count: usize,
    pub continuous_trace_running: bool,
    pub continuous_trace: speed_network_watch_core::v07::ContinuousTrace,
    pub last_alert: Option<String>,
    pub wifi_roaming: speed_network_watch_core::v07_extras::WifiRoamingLog,
    pub crash_wizard: speed_network_watch_core::v07_extras::CrashWizardState,
    pub market_author_filter: Option<String>,
    pub eta_size_gb: u64,
    pub scheduled_ping_last: Option<PingView>,
    command_sink: CommandSink,
}

impl AppState {
    pub fn new(settings: AppSettings, command_sink: CommandSink) -> Self {
        Self {
            settings,
            tick: TickView {
                mode_label: "Auto".to_owned(),
                ..TickView::default()
            },
            monitoring_paused: false,
            download_history: VecDeque::with_capacity(SPARKLINE_LEN),
            upload_history: VecDeque::with_capacity(SPARKLINE_LEN),
            session_down_bytes: 0,
            session_up_bytes: 0,
            adapters: Vec::new(),
            speedtest_progress: SpeedTestProgress::default(),
            speedtest_running: false,
            speedtest_error: None,
            last_result: None,
            test_history: Vec::new(),
            usage_days: Vec::new(),
            usage_hourly: Vec::new(),
            usage_per_adapter: Vec::new(),
            usage_total_down: 0,
            usage_total_up: 0,
            wifi: Vec::new(),
            wifi_note: None,
            nearby_wifi: Vec::new(),
            lan_devices: Vec::new(),
            lan_scanning: false,
            wifi_scanning: false,
            network_info: None,
            processes: Vec::new(),
            connections: Vec::new(),
            connections_loading: false,
            process_mem: (0, 0),
            cpu_percent: 0.0,
            ram_percent: 0.0,
            hardware: HardwareMetrics::default(),
            widget_ping_ms: None,
            ping_result: None,
            ping_running: false,
            ping_target: "1.1.1.1".to_owned(),
            trace_hops: Vec::new(),
            trace_running: false,
            dns_results: Vec::new(),
            dns_running: false,
            health_verdict: None,
            health_running: false,
            outage_log: Vec::new(),
            banner: None,
            last_crash: None,
            log_entries: Vec::new(),
            custom_shapes: Vec::new(),
            custom_themes: Vec::new(),
            custom_asset_errors: Vec::new(),
            saved_wifi_profiles: Vec::new(),
            saved_wifi_loading: false,
            wifi_scan_note: None,
            multi_ping_results: Vec::new(),
            multi_ping_running: false,
            on_battery: None,
            update_checking: false,
            update_status: None,
            update_downloading: false,
            update_download_pct: 0,
            update_ready_to_install: false,
            update_installing: false,
            speedtest_sources:
                speed_network_watch_core::speedtest_servers::builtin_speedtest_sources(),
            speedtest_latencies: Vec::new(),
            speedtest_ranking: false,
            market_entries: speed_network_watch_core::community_market::bundled_community_catalog()
                .entries,
            market_syncing: false,
            market_status: None,
            editor_selected_element: None,
            editor_shape_id: None,
            editor_theme_id: None,
            pending_nav: None,
            geoip_count: 0,
            blocklist_count: 0,
            geoip_lookup: std::collections::HashMap::new(),
            blocklist_hits: std::collections::HashMap::new(),
            connection_history_count: 0,
            continuous_trace_running: false,
            continuous_trace: speed_network_watch_core::v07::ContinuousTrace::default(),
            last_alert: None,
            wifi_roaming: speed_network_watch_core::v07_extras::WifiRoamingLog::default(),
            crash_wizard: speed_network_watch_core::v07_extras::CrashWizardState::default(),
            market_author_filter: None,
            eta_size_gb: 10,
            scheduled_ping_last: None,
            command_sink,
        }
    }

    pub fn active_custom_shape(&self) -> Option<&CustomWidgetShape> {
        let id = self.settings.widget.custom_shape_id.as_deref()?;
        self.custom_shapes.iter().find(|sh| sh.id == id)
    }

    pub fn active_custom_theme(&self) -> Option<&CustomAppTheme> {
        let id = self.settings.custom_theme_id.as_deref()?;
        self.custom_themes.iter().find(|th| th.id == id)
    }

    pub fn send(&self, cmd: UiCommand) {
        (self.command_sink)(cmd);
    }

    /// Updates settings, validates invariants, notifies observers, and schedules persistence/side effects.
    pub fn update_settings(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut AppSettings)) {
        edit(&mut self.settings);
        self.settings.validate();
        let snapshot = self.settings.clone();
        self.send(UiCommand::SaveSettings(Box::new(snapshot)));
        cx.notify();
    }

    pub fn set_mode_label(&mut self, mode: AdapterMode) {
        self.tick.mode_label = match mode {
            AdapterMode::Auto => "Auto",
            AdapterMode::Manual => "Manual",
            AdapterMode::All => "All",
        }
        .to_owned();
    }

    pub fn push_speed_sample(&mut self, download_bps: u64, upload_bps: u64, interval_ms: u32) {
        if self.download_history.len() >= SPARKLINE_LEN {
            self.download_history.pop_front();
        }
        if self.upload_history.len() >= SPARKLINE_LEN {
            self.upload_history.pop_front();
        }
        self.download_history.push_back(download_bps);
        self.upload_history.push_back(upload_bps);
        self.session_down_bytes = self
            .session_down_bytes
            .saturating_add(download_bps.saturating_mul(u64::from(interval_ms)) / 1_000);
        self.session_up_bytes = self
            .session_up_bytes
            .saturating_add(upload_bps.saturating_mul(u64::from(interval_ms)) / 1_000);
    }

    pub fn record_speedtest_progress(&mut self, p: SpeedTestProgress) {
        self.speedtest_running = !matches!(
            p.phase,
            SpeedTestPhase::Done
                | SpeedTestPhase::Cancelled
                | SpeedTestPhase::Failed
                | SpeedTestPhase::Idle
        );
        self.speedtest_progress = p;
    }

    pub fn record_speedtest_finished(
        &mut self,
        result: std::result::Result<SpeedTestResult, String>,
    ) {
        self.speedtest_running = false;
        match result {
            Ok(r) => {
                self.speedtest_progress.phase = if r.cancelled {
                    SpeedTestPhase::Cancelled
                } else {
                    SpeedTestPhase::Done
                };
                self.speedtest_error = None;
                if !r.cancelled {
                    self.last_result = Some(r.clone());
                    self.test_history.insert(0, r);
                    self.test_history.truncate(200);
                }
            }
            Err(err) => {
                self.speedtest_progress.phase = SpeedTestPhase::Failed;
                self.speedtest_error = Some(err);
            }
        }
    }

    pub fn set_banner(&mut self, kind: BannerKind, text: impl Into<String>) {
        self.banner = Some(BannerMessage {
            kind,
            text: text.into(),
        });
    }

    pub fn today_usage(&self) -> (u64, u64) {
        self.usage_days
            .last()
            .map(|(_, d, u)| (*d, *u))
            .unwrap_or((0, 0))
    }

    /// Returns the shape currently being edited in the Shape & Theme Studio.
    pub fn editor_shape(&self) -> Option<&CustomWidgetShape> {
        let id =
            self.editor_shape_id
                .as_deref()
                .or(self.settings.widget.custom_shape_id.as_deref())?;
        self.custom_shapes.iter().find(|s| s.id == id)
    }

    pub fn editor_shape_mut(&mut self) -> Option<&mut CustomWidgetShape> {
        let id = self
            .editor_shape_id
            .as_deref()
            .or(self.settings.widget.custom_shape_id.as_deref())?
            .to_owned();
        self.custom_shapes.iter_mut().find(|s| s.id == id)
    }

    /// Returns the theme currently being edited in the Shape & Theme Studio.
    pub fn editor_theme(&self) -> Option<&CustomAppTheme> {
        let id = self
            .editor_theme_id
            .as_deref()
            .or(self.settings.custom_theme_id.as_deref())?;
        self.custom_themes.iter().find(|t| t.id == id)
    }

    pub fn editor_theme_mut(&mut self) -> Option<&mut CustomAppTheme> {
        let id = self
            .editor_theme_id
            .as_deref()
            .or(self.settings.custom_theme_id.as_deref())?
            .to_owned();
        self.custom_themes.iter_mut().find(|t| t.id == id)
    }

    pub fn selected_shape_element(&self) -> Option<&ShapeElement> {
        let id = self.editor_selected_element.as_deref()?;
        self.editor_shape()?.elements.iter().find(|e| e.id == id)
    }
}
