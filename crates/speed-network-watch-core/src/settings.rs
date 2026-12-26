//! Versioned, validated application settings schema.
//!
//! Rules enforced by `validate()` (called on every load and before every save):
//! - Every field has a serde default so older/minimal JSON files load cleanly.
//! - Refresh interval snaps to supported presets (500 / 1000 / 2000 ms) — never a 1 ms busy loop.
//! - Colors are normalized to `#RRGGBB` uppercase; invalid hex falls back to that field's default.
//! - `schema_version` is forward-stamped to `SCHEMA_VERSION`.
//!
//! Speed Network Watch has NO premium locks: widget layouts, all data plan thresholds, custom alerts, etc.
//! are available in every tier (there is only one tier: free & open).

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use super::custom_assets::normalize_asset_id;
use super::diagnostics::{sanitize_ping_targets, MAX_CUSTOM_PING_TARGETS};
use super::hardware::MetricFormat;
use super::selection::{AdapterMode, AdapterSelectionConfig};
use super::units::SpeedUnit;

pub const SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_MONTHLY_LIMIT_BYTES: u64 = 500_000_000_000; // 500 GB decimal
pub const REFRESH_PRESETS_MS: [u32; 4] = [500, 1_000, 2_000, 5_000];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Id,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum AppSkin {
    #[default]
    Graphite,
    Paper,
    Nord,
    Dracula,
    TokyoNight,
    Catppuccin,
    SolarizedDark,
    Forest,
    Ocean,
    Sunset,
    RosePine,
    Mono,
    Everforest,
    Kanagawa,
    Gruvbox,
    CyberpunkNeon,
    Synthwave,
    OneDark,
    AyuDark,
    MaterialPalenight,
    ObsidianGold,
    AmberTerminal,
    MatrixTerminal,
    MidnightAmethyst,
    Nebula,
    CopperForge,
    CyberEmerald,
    GruvboxLight,
    CatppuccinLatte,
    OneLight,
    RosePineDawn,
    SakuraBloom,
    Custom,
}

impl AppSkin {
    pub const ALL: [AppSkin; 33] = [
        AppSkin::Graphite,
        AppSkin::Paper,
        AppSkin::Nord,
        AppSkin::Dracula,
        AppSkin::TokyoNight,
        AppSkin::Catppuccin,
        AppSkin::SolarizedDark,
        AppSkin::Forest,
        AppSkin::Ocean,
        AppSkin::Sunset,
        AppSkin::RosePine,
        AppSkin::Mono,
        AppSkin::Everforest,
        AppSkin::Kanagawa,
        AppSkin::Gruvbox,
        AppSkin::CyberpunkNeon,
        AppSkin::Synthwave,
        AppSkin::OneDark,
        AppSkin::AyuDark,
        AppSkin::MaterialPalenight,
        AppSkin::ObsidianGold,
        AppSkin::AmberTerminal,
        AppSkin::MatrixTerminal,
        AppSkin::MidnightAmethyst,
        AppSkin::Nebula,
        AppSkin::CopperForge,
        AppSkin::CyberEmerald,
        AppSkin::GruvboxLight,
        AppSkin::CatppuccinLatte,
        AppSkin::OneLight,
        AppSkin::RosePineDawn,
        AppSkin::SakuraBloom,
        AppSkin::Custom,
    ];

    /// Returns `Some(true)` for dark skins, `Some(false)` for light skins, and `None` for `Custom`.
    pub fn is_dark(self) -> Option<bool> {
        match self {
            AppSkin::Paper
            | AppSkin::GruvboxLight
            | AppSkin::CatppuccinLatte
            | AppSkin::OneLight
            | AppSkin::RosePineDawn
            | AppSkin::SakuraBloom => Some(false),
            AppSkin::Custom => None,
            _ => Some(true),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum WidgetLayout {
    #[default]
    TwoRow,
    OneRow,
    Mini,
    SplitCard,
    TaskbarStrip,
    GraphCard,
    RingGauge,
    BarMeter,
    Ticker,
    VerticalStack,
    BadgeIcon,
    DualSpark,
    CompactHud,
    Capsule,
    CapsuleStack,
    ChamferHud,
    HexBadge,
    OrbitalRing,
    SpeedometerArc,
    DockShelf,
    TelemetryDeck,
    MatrixGrid,
    LedgerList,
    MinimalHairline,
    RetroTerminal,
    NeonFrame,
    VerticalBars,
    PingSpeedDuo,
    GpuMonitorBar,
    MemoryFocus,
    ClockSpeedBar,
    WaveformRibbon,
    CornerRibbon,
    Custom,
}

impl WidgetLayout {
    pub const ALL: [WidgetLayout; 34] = [
        WidgetLayout::TwoRow,
        WidgetLayout::OneRow,
        WidgetLayout::Mini,
        WidgetLayout::SplitCard,
        WidgetLayout::TaskbarStrip,
        WidgetLayout::GraphCard,
        WidgetLayout::RingGauge,
        WidgetLayout::BarMeter,
        WidgetLayout::Ticker,
        WidgetLayout::VerticalStack,
        WidgetLayout::BadgeIcon,
        WidgetLayout::DualSpark,
        WidgetLayout::CompactHud,
        WidgetLayout::Capsule,
        WidgetLayout::CapsuleStack,
        WidgetLayout::ChamferHud,
        WidgetLayout::HexBadge,
        WidgetLayout::OrbitalRing,
        WidgetLayout::SpeedometerArc,
        WidgetLayout::DockShelf,
        WidgetLayout::TelemetryDeck,
        WidgetLayout::MatrixGrid,
        WidgetLayout::LedgerList,
        WidgetLayout::MinimalHairline,
        WidgetLayout::RetroTerminal,
        WidgetLayout::NeonFrame,
        WidgetLayout::VerticalBars,
        WidgetLayout::PingSpeedDuo,
        WidgetLayout::GpuMonitorBar,
        WidgetLayout::MemoryFocus,
        WidgetLayout::ClockSpeedBar,
        WidgetLayout::WaveformRibbon,
        WidgetLayout::CornerRibbon,
        WidgetLayout::Custom,
    ];

    /// Compact ideal window dimensions `(width, height)` in logical pixels before scaling.
    pub fn window_size(self) -> (f32, f32) {
        match self {
            WidgetLayout::TwoRow => (154.0, 52.0),
            WidgetLayout::OneRow => (212.0, 34.0),
            WidgetLayout::Mini => (122.0, 32.0),
            WidgetLayout::SplitCard => (206.0, 62.0),
            WidgetLayout::TaskbarStrip => (206.0, 28.0),
            WidgetLayout::GraphCard => (224.0, 84.0),
            WidgetLayout::RingGauge => (156.0, 74.0),
            WidgetLayout::BarMeter => (196.0, 58.0),
            WidgetLayout::Ticker => (272.0, 28.0),
            WidgetLayout::VerticalStack => (108.0, 96.0),
            WidgetLayout::BadgeIcon => (104.0, 44.0),
            WidgetLayout::DualSpark => (228.0, 72.0),
            WidgetLayout::CompactHud => (192.0, 44.0),
            WidgetLayout::Capsule => (214.0, 40.0),
            WidgetLayout::CapsuleStack => (124.0, 94.0),
            WidgetLayout::ChamferHud => (234.0, 70.0),
            WidgetLayout::HexBadge => (208.0, 66.0),
            WidgetLayout::OrbitalRing => (204.0, 84.0),
            WidgetLayout::SpeedometerArc => (216.0, 96.0),
            WidgetLayout::DockShelf => (320.0, 60.0),
            WidgetLayout::TelemetryDeck => (316.0, 100.0),
            WidgetLayout::MatrixGrid => (250.0, 92.0),
            WidgetLayout::LedgerList => (204.0, 96.0),
            WidgetLayout::MinimalHairline => (238.0, 48.0),
            WidgetLayout::RetroTerminal => (256.0, 40.0),
            WidgetLayout::NeonFrame => (220.0, 52.0),
            WidgetLayout::VerticalBars => (232.0, 116.0),
            WidgetLayout::PingSpeedDuo => (222.0, 66.0),
            WidgetLayout::GpuMonitorBar => (252.0, 78.0),
            WidgetLayout::MemoryFocus => (212.0, 72.0),
            WidgetLayout::ClockSpeedBar => (238.0, 48.0),
            WidgetLayout::WaveformRibbon => (256.0, 78.0),
            WidgetLayout::CornerRibbon => (188.0, 48.0),
            WidgetLayout::Custom => (188.0, 58.0),
        }
    }

    /// Window dimensions including optional top header bar and bottom CPU/RAM strip (at 100% scale).
    pub fn window_size_with_header(self, show_header: bool) -> (f32, f32) {
        self.window_size_with_options(show_header, false)
    }

    pub fn window_size_with_options(self, show_header: bool, show_sys_metrics: bool) -> (f32, f32) {
        self.window_size_scaled(show_header, show_sys_metrics, false, 100)
    }

    /// Single source of truth for widget logical window dimensions across GPUI and Win32.
    pub fn window_size_scaled(
        self,
        show_header: bool,
        show_sys_metrics: bool,
        sparkline: bool,
        scale_percent: u8,
    ) -> (f32, f32) {
        let (mut w, mut h) = self.window_size();
        if matches!(self, WidgetLayout::TwoRow) && sparkline {
            w += 54.0;
        }
        let is_strip = matches!(self, WidgetLayout::TaskbarStrip | WidgetLayout::Ticker);
        if show_header && !is_strip {
            h += 18.0;
        }
        if show_sys_metrics {
            if is_strip {
                w += 94.0;
            } else {
                h += 18.0;
            }
        }
        if show_header || show_sys_metrics {
            w = w.max(158.0);
        }
        let scale = f32::from(scale_percent.clamp(70, 150)) / 100.0;
        ((w * scale).round().max(80.0), (h * scale).round().max(22.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum WidgetCorner {
    Sharp,
    #[default]
    Rounded,
    Pill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum PositionPreset {
    TopLeft,
    #[default]
    TopRight,
    BottomLeft,
    BottomRight,
    NearTaskbar,
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidgetColorTheme {
    pub name: &'static str,
    pub background: &'static str,
    pub download_icon: &'static str,
    pub download_text: &'static str,
    pub upload_icon: &'static str,
    pub upload_text: &'static str,
}

pub const WIDGET_COLOR_PRESETS: [WidgetColorTheme; 6] = [
    WidgetColorTheme {
        name: "Graphite",
        background: "#15181C",
        download_icon: "#2DD4BF",
        download_text: "#2DD4BF",
        upload_icon: "#F59E0B",
        upload_text: "#F59E0B",
    },
    WidgetColorTheme {
        name: "Paper",
        background: "#FFFFFF",
        download_icon: "#0F766E",
        download_text: "#0F766E",
        upload_icon: "#B45309",
        upload_text: "#B45309",
    },
    WidgetColorTheme {
        name: "Ocean",
        background: "#0F172A",
        download_icon: "#38BDF8",
        download_text: "#7DD3FC",
        upload_icon: "#34D399",
        upload_text: "#6EE7B7",
    },
    WidgetColorTheme {
        name: "Amber",
        background: "#1C1917",
        download_icon: "#FBBF24",
        download_text: "#FCD34D",
        upload_icon: "#FB7185",
        upload_text: "#FDA4AF",
    },
    WidgetColorTheme {
        name: "Emerald",
        background: "#0D1B17",
        download_icon: "#34D399",
        download_text: "#6EE7B7",
        upload_icon: "#22D3EE",
        upload_text: "#67E8F9",
    },
    WidgetColorTheme {
        name: "Mono",
        background: "#141414",
        download_icon: "#F4F4F5",
        download_text: "#F4F4F5",
        upload_icon: "#D4D4D8",
        upload_text: "#D4D4D8",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum IndicatorStyle {
    #[default]
    Arrows,
    BoldArrows,
    Chevrons,
    Angles,
    Triangles,
    Circles,
    Letters,
    #[serde(rename = "none")]
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum MiniValue {
    #[default]
    Combined,
    Download,
    Upload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum FadeMode {
    #[default]
    Dim,
    Hide,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FadeSettings {
    pub enabled: bool,
    pub threshold_kib_per_sec: u32,
    pub delay_seconds: u32,
    pub mode: FadeMode,
    pub dim_opacity_percent: u8,
}

impl Default for FadeSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            threshold_kib_per_sec: 10,
            delay_seconds: 30,
            mode: FadeMode::Dim,
            dim_opacity_percent: 30,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetColors {
    pub preset: String,
    pub background: String,
    pub download_icon: String,
    pub download_text: String,
    pub upload_icon: String,
    pub upload_text: String,
    pub transparent_background: bool,
}

impl Default for WidgetColors {
    fn default() -> Self {
        let p = WIDGET_COLOR_PRESETS[0];
        Self {
            preset: p.name.to_owned(),
            background: p.background.to_owned(),
            download_icon: p.download_icon.to_owned(),
            download_text: p.download_text.to_owned(),
            upload_icon: p.upload_icon.to_owned(),
            upload_text: p.upload_text.to_owned(),
            transparent_background: false,
        }
    }
}

impl WidgetColors {
    pub fn apply_preset(&mut self, name: &str) {
        if let Some(p) = WIDGET_COLOR_PRESETS.iter().find(|p| p.name == name) {
            self.preset = p.name.to_owned();
            self.background = p.background.to_owned();
            self.download_icon = p.download_icon.to_owned();
            self.download_text = p.download_text.to_owned();
            self.upload_icon = p.upload_icon.to_owned();
            self.upload_text = p.upload_text.to_owned();
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetPosition {
    pub monitor_id: Option<String>,
    pub rel_x: f64,
    pub rel_y: f64,
    pub locked_x: Option<i32>,
    pub locked_y: Option<i32>,
}

impl Default for WidgetPosition {
    fn default() -> Self {
        Self {
            monitor_id: None,
            rel_x: 0.94,
            rel_y: 0.02,
            locked_x: None,
            locked_y: None,
        }
    }
}

/// Action executed when double-clicking or middle-clicking the floating widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WidgetAction {
    None,
    #[default]
    OpenDashboard,
    TogglePause,
    QuickSpeedTest,
    CopyLocalIp,
    CycleLayout,
    CycleTheme,
}

impl WidgetAction {
    pub const ALL: [Self; 7] = [
        Self::None,
        Self::OpenDashboard,
        Self::TogglePause,
        Self::QuickSpeedTest,
        Self::CopyLocalIp,
        Self::CycleLayout,
        Self::CycleTheme,
    ];

    pub fn label(self, lang: Language) -> &'static str {
        let is_id = matches!(lang, Language::Id);
        match self {
            Self::None if is_id => "Tidak Ada",
            Self::None => "None",
            Self::OpenDashboard if is_id => "Buka Dasbor",
            Self::OpenDashboard => "Open Dashboard",
            Self::TogglePause if is_id => "Jeda / Lanjut",
            Self::TogglePause => "Pause / Resume",
            Self::QuickSpeedTest if is_id => "Tes Kecepatan Cepat",
            Self::QuickSpeedTest => "Quick Speed Test",
            Self::CopyLocalIp if is_id => "Salin IP Lokal",
            Self::CopyLocalIp => "Copy Local IP",
            Self::CycleLayout if is_id => "Ganti Shape",
            Self::CycleLayout => "Cycle Shape",
            Self::CycleTheme if is_id => "Ganti Tema",
            Self::CycleTheme => "Cycle Theme",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetSettings {
    pub show_on_launch: bool,
    pub layout: WidgetLayout,
    #[serde(default)]
    pub custom_shape_id: Option<String>,
    pub corner: WidgetCorner,
    pub show_header: bool,
    pub opacity_percent: u8,
    pub scale_percent: u8,
    pub download_first: bool,
    pub indicator: IndicatorStyle,
    pub show_units: bool,
    pub mini_value: MiniValue,
    pub sparkline: bool,
    pub sparkline_points: u32,
    pub font_family: String,
    #[serde(default)]
    pub numeric_font_family: String,
    pub font_size_pt: u16,
    pub font_bold: bool,
    #[serde(default = "default_font_weight")]
    pub font_weight: u16,
    #[serde(default)]
    pub letter_spacing_px: f32,
    #[serde(default = "default_widget_padding")]
    pub padding_px: u8,
    #[serde(default = "default_icon_pack_id")]
    pub icon_pack_id: String,
    #[serde(default)]
    pub icon_size_px: u8,
    #[serde(default)]
    pub download_icon_tint: String,
    #[serde(default)]
    pub upload_icon_tint: String,
    #[serde(default)]
    pub download_icon_image: String,
    #[serde(default)]
    pub upload_icon_image: String,
    #[serde(default)]
    pub download_icon_svg: String,
    #[serde(default)]
    pub upload_icon_svg: String,
    #[serde(default)]
    pub double_click_action: WidgetAction,
    #[serde(default = "default_middle_action")]
    pub middle_click_action: WidgetAction,
    pub speed_unit: SpeedUnit,
    pub decimals: u8,
    pub refresh_interval_ms: u32,
    pub always_on_top: bool,
    pub lock_position: bool,
    pub click_through_when_locked: bool,
    pub show_sys_metrics: bool,
    /// How RAM readouts render (`Percent`, `BytesUsed`, `UsedTotal`, `PercentAndUsed`).
    pub ram_display: MetricFormat,
    pub keep_in_taskbar: bool,
    pub hide_in_fullscreen: bool,
    pub fade: FadeSettings,
    pub colors: WidgetColors,
    pub position: WidgetPosition,
}

fn default_font_weight() -> u16 {
    600
}
fn default_widget_padding() -> u8 {
    8
}
fn default_icon_pack_id() -> String {
    "arrows".to_owned()
}
fn default_middle_action() -> WidgetAction {
    WidgetAction::TogglePause
}

impl Default for WidgetSettings {
    fn default() -> Self {
        Self {
            show_on_launch: true,
            layout: WidgetLayout::TwoRow,
            custom_shape_id: None,
            corner: WidgetCorner::Rounded,
            show_header: false,
            opacity_percent: 96,
            scale_percent: 90,
            download_first: true,
            indicator: IndicatorStyle::Arrows,
            show_units: true,
            mini_value: MiniValue::Combined,
            sparkline: false,
            sparkline_points: 40,
            font_family: "Segoe UI".to_owned(),
            numeric_font_family: String::new(),
            font_size_pt: 11,
            font_bold: true,
            font_weight: default_font_weight(),
            letter_spacing_px: 0.0,
            padding_px: default_widget_padding(),
            icon_pack_id: default_icon_pack_id(),
            icon_size_px: 0,
            download_icon_tint: String::new(),
            upload_icon_tint: String::new(),
            download_icon_image: String::new(),
            upload_icon_image: String::new(),
            download_icon_svg: String::new(),
            upload_icon_svg: String::new(),
            double_click_action: WidgetAction::OpenDashboard,
            middle_click_action: default_middle_action(),
            speed_unit: SpeedUnit::Auto,
            decimals: 1,
            refresh_interval_ms: 1_000,
            always_on_top: true,
            lock_position: false,
            click_through_when_locked: false,
            show_sys_metrics: false,
            ram_display: MetricFormat::Percent,
            keep_in_taskbar: false,
            hide_in_fullscreen: true,
            fade: FadeSettings::default(),
            colors: WidgetColors::default(),
            position: WidgetPosition::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MonitoringSettings {
    pub mode: AdapterMode,
    pub manual_adapter_id: Option<String>,
    pub exclude_vpn: bool,
    pub exclude_virtual: bool,
    pub history_enabled: bool,
    pub history_retention_days: u32,
}

impl Default for MonitoringSettings {
    fn default() -> Self {
        Self {
            mode: AdapterMode::Auto,
            manual_adapter_id: None,
            exclude_vpn: true,
            exclude_virtual: true,
            history_enabled: true,
            history_retention_days: 90,
        }
    }
}

impl From<&MonitoringSettings> for AdapterSelectionConfig {
    fn from(m: &MonitoringSettings) -> Self {
        Self {
            mode: m.mode,
            manual_adapter_id: m.manual_adapter_id.clone(),
            exclude_vpn: m.exclude_vpn,
            exclude_virtual: m.exclude_virtual,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DataPlanSettings {
    pub monthly_limit_bytes: u64,
    pub billing_day: u32,
    pub smart_alerts: bool,
    /// All thresholds available by default (Speed Network Watch has no paid tier gate).
    pub thresholds_percent: Vec<u32>,
}

impl Default for DataPlanSettings {
    fn default() -> Self {
        Self {
            monthly_limit_bytes: DEFAULT_MONTHLY_LIMIT_BYTES,
            billing_day: 1,
            smart_alerts: true,
            thresholds_percent: vec![50, 75, 90, 100],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrivacySettings {
    /// Seconds before WiFi password copied to clipboard is cleared (0 = disable auto-clear).
    pub clipboard_clear_seconds: u32,
    pub confirm_forget_network: bool,
}

impl Default for PrivacySettings {
    fn default() -> Self {
        Self {
            clipboard_clear_seconds: 30,
            confirm_forget_network: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub schema_version: u32,
    pub launch_on_startup: bool,
    pub app_theme: ThemeMode,
    #[serde(default)]
    pub app_skin: AppSkin,
    #[serde(default)]
    pub custom_theme_id: Option<String>,
    #[serde(default)]
    pub app_font_family: String,
    #[serde(default)]
    pub app_numeric_font_family: String,
    #[serde(default = "default_app_font_scale")]
    pub app_font_scale_percent: u16,
    #[serde(default)]
    pub app_logo_image: String,
    #[serde(default)]
    pub app_icon_pack_id: String,
    #[serde(default)]
    pub scheduled_ping_enabled: bool,
    #[serde(default = "default_scheduled_ping_secs")]
    pub scheduled_ping_interval_secs: u32,
    #[serde(default = "default_scheduled_ping_target")]
    pub scheduled_ping_target: String,
    #[serde(default = "default_scheduled_ping_alert_ms")]
    pub scheduled_ping_alert_ms: u32,
    #[serde(default)]
    pub taskbar_dock: bool,
    pub allow_taskbar_overlap: bool,
    #[serde(default)]
    pub battery_saver_auto: bool,
    #[serde(default)]
    pub custom_ping_targets: Vec<String>,
    #[serde(default = "default_speedtest_source_id")]
    pub speedtest_source_id: String,
    #[serde(default)]
    pub custom_speedtest_url: String,
    #[serde(default = "default_speedtest_streams")]
    pub speedtest_streams: u8,
    #[serde(default = "default_speedtest_duration_ms")]
    pub speedtest_duration_ms: u64,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    pub language: Language,
    pub widget: WidgetSettings,
    pub monitoring: MonitoringSettings,
    pub data_plan: DataPlanSettings,
    pub privacy: PrivacySettings,
    #[serde(default)]
    pub alerts: crate::v06::AlertConfig,
    #[serde(default)]
    pub monitor_anchors: crate::v06::MultiMonitorAnchors,
    #[serde(default)]
    pub active_profile: Option<crate::v06::AppProfile>,
    #[serde(default)]
    pub geoip_path: Option<String>,
    #[serde(default)]
    pub blocklist_path: Option<String>,
    #[serde(default)]
    pub connection_alias: String,
}

fn default_speedtest_source_id() -> String {
    "cloudflare".to_owned()
}
fn default_speedtest_streams() -> u8 {
    4
}
fn default_speedtest_duration_ms() -> u64 {
    8_000
}
fn default_true() -> bool {
    true
}
fn default_app_font_scale() -> u16 {
    100
}
fn default_scheduled_ping_secs() -> u32 {
    60
}
fn default_scheduled_ping_target() -> String {
    "1.1.1.1".to_owned()
}
fn default_scheduled_ping_alert_ms() -> u32 {
    150
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            launch_on_startup: false,
            app_theme: ThemeMode::Dark,
            app_skin: AppSkin::Graphite,
            custom_theme_id: None,
            app_font_family: String::new(),
            app_numeric_font_family: String::new(),
            app_font_scale_percent: default_app_font_scale(),
            app_logo_image: String::new(),
            app_icon_pack_id: String::new(),
            scheduled_ping_enabled: false,
            scheduled_ping_interval_secs: default_scheduled_ping_secs(),
            scheduled_ping_target: default_scheduled_ping_target(),
            scheduled_ping_alert_ms: default_scheduled_ping_alert_ms(),
            taskbar_dock: false,
            allow_taskbar_overlap: true,
            battery_saver_auto: false,
            custom_ping_targets: Vec::new(),
            speedtest_source_id: default_speedtest_source_id(),
            custom_speedtest_url: String::new(),
            speedtest_streams: default_speedtest_streams(),
            speedtest_duration_ms: default_speedtest_duration_ms(),
            auto_check_updates: true,
            language: Language::Id,
            widget: WidgetSettings::default(),
            monitoring: MonitoringSettings::default(),
            data_plan: DataPlanSettings::default(),
            privacy: PrivacySettings::default(),
            alerts: crate::v06::AlertConfig::default(),
            monitor_anchors: crate::v06::MultiMonitorAnchors::default(),
            active_profile: None,
            geoip_path: None,
            blocklist_path: None,
            connection_alias: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    WidgetTextAndUnits,
    WidgetLayout,
    WidgetColors,
    WidgetBehavior,
    AppAppearance,
    Monitoring,
    DataPlan,
}

impl AppSettings {
    /// Sanitizes all user-supplied or persisted fields in place.
    pub fn validate(&mut self) {
        self.schema_version = SCHEMA_VERSION;

        let w = &mut self.widget;
        w.refresh_interval_ms = snap_refresh(w.refresh_interval_ms);
        w.font_size_pt = w.font_size_pt.clamp(7, 48);
        w.opacity_percent = w.opacity_percent.clamp(45, 100);
        if w.scale_percent == 0 {
            w.scale_percent = 90;
        }
        w.scale_percent = w.scale_percent.clamp(70, 150);
        w.decimals = w.decimals.min(3);
        w.sparkline_points = w.sparkline_points.clamp(10, 300);
        w.fade.delay_seconds = w.fade.delay_seconds.clamp(5, 600);
        w.fade.dim_opacity_percent = w.fade.dim_opacity_percent.clamp(5, 95);
        self.alerts.sanitize();
        if self.connection_alias.len() > 64 {
            self.connection_alias.truncate(64);
        }
        if w.font_family.trim().is_empty() {
            w.font_family = "Segoe UI".to_owned();
        }
        if !w.position.rel_x.is_finite() {
            w.position.rel_x = 0.94;
        }
        if !w.position.rel_y.is_finite() {
            w.position.rel_y = 0.02;
        }
        w.position.rel_x = w.position.rel_x.clamp(0.0, 1.0);
        w.position.rel_y = w.position.rel_y.clamp(0.0, 1.0);

        let defaults = WidgetColors::default();
        normalize_color(&mut w.colors.background, &defaults.background);
        normalize_color(&mut w.colors.download_icon, &defaults.download_icon);
        normalize_color(&mut w.colors.download_text, &defaults.download_text);
        normalize_color(&mut w.colors.upload_icon, &defaults.upload_icon);
        normalize_color(&mut w.colors.upload_text, &defaults.upload_text);
        w.custom_shape_id = w
            .custom_shape_id
            .as_deref()
            .and_then(|id| normalize_asset_id(id).ok());
        w.font_family = crate::v07_extras::sanitize_user_font(&w.font_family);
        if w.font_family.is_empty() {
            w.font_family = "Segoe UI".to_owned();
        }
        w.numeric_font_family = crate::v07_extras::sanitize_user_font(&w.numeric_font_family);
        w.font_weight = w.font_weight.clamp(400, 800);
        w.letter_spacing_px = if w.letter_spacing_px.is_finite() {
            w.letter_spacing_px.clamp(-0.5, 3.0)
        } else {
            0.0
        };
        w.padding_px = w.padding_px.clamp(2, 20);
        w.icon_size_px = if w.icon_size_px == 0 {
            0
        } else {
            w.icon_size_px.clamp(8, 32)
        };
        if crate::custom_assets::find_icon_pack(&w.icon_pack_id).is_none() {
            w.icon_pack_id = default_icon_pack_id();
        }
        for tint in [&mut w.download_icon_tint, &mut w.upload_icon_tint] {
            if !tint.trim().is_empty() {
                normalize_color(tint, "");
            } else {
                tint.clear();
            }
        }
        w.download_icon_image =
            crate::custom_assets::validate_icon_data_uri(&w.download_icon_image, "dl_icon")
                .unwrap_or_default();
        w.upload_icon_image =
            crate::custom_assets::validate_icon_data_uri(&w.upload_icon_image, "ul_icon")
                .unwrap_or_default();
        w.download_icon_svg =
            crate::custom_assets::sanitize_svg_markup(&w.download_icon_svg, "dl_svg")
                .unwrap_or_default();
        w.upload_icon_svg = crate::custom_assets::sanitize_svg_markup(&w.upload_icon_svg, "ul_svg")
            .unwrap_or_default();

        self.custom_theme_id = self
            .custom_theme_id
            .as_deref()
            .and_then(|id| normalize_asset_id(id).ok());
        self.app_font_family = crate::v07_extras::sanitize_user_font(&self.app_font_family);
        self.app_numeric_font_family =
            crate::v07_extras::sanitize_user_font(&self.app_numeric_font_family);
        self.app_font_scale_percent = self.app_font_scale_percent.clamp(80, 130);
        self.app_logo_image =
            crate::custom_assets::validate_icon_data_uri(&self.app_logo_image, "app_logo")
                .unwrap_or_default();
        if !self.app_icon_pack_id.trim().is_empty()
            && crate::custom_assets::find_icon_pack(&self.app_icon_pack_id).is_none()
        {
            self.app_icon_pack_id.clear();
        }
        self.scheduled_ping_interval_secs = self.scheduled_ping_interval_secs.clamp(15, 3_600);
        self.scheduled_ping_alert_ms = self.scheduled_ping_alert_ms.clamp(20, 5_000);
        let clean_ping =
            sanitize_ping_targets(std::slice::from_ref(&self.scheduled_ping_target), 1);
        self.scheduled_ping_target = clean_ping
            .into_iter()
            .next()
            .unwrap_or_else(default_scheduled_ping_target);
        self.custom_ping_targets =
            sanitize_ping_targets(&self.custom_ping_targets, MAX_CUSTOM_PING_TARGETS);
        self.speedtest_source_id = normalize_asset_id(&self.speedtest_source_id)
            .unwrap_or_else(|_| default_speedtest_source_id());
        self.custom_speedtest_url = self
            .custom_speedtest_url
            .trim()
            .chars()
            .filter(|c| !c.is_control() && !c.is_whitespace())
            .take(300)
            .collect();
        self.speedtest_streams = self.speedtest_streams.clamp(1, 8);
        self.speedtest_duration_ms = self.speedtest_duration_ms.clamp(3_000, 30_000);

        self.monitoring.history_retention_days =
            self.monitoring.history_retention_days.clamp(1, 365);
        if self
            .monitoring
            .manual_adapter_id
            .as_deref()
            .is_some_and(|s| s.trim().is_empty())
        {
            self.monitoring.manual_adapter_id = None;
        }

        self.data_plan.billing_day = self.data_plan.billing_day.clamp(1, 31);
        if self.data_plan.thresholds_percent.is_empty() {
            self.data_plan.thresholds_percent = DataPlanSettings::default().thresholds_percent;
        }
        let mut clean: Vec<u32> = self
            .data_plan
            .thresholds_percent
            .iter()
            .copied()
            .filter(|t| *t >= 1)
            .map(|t| t.min(100))
            .collect();
        clean.sort_unstable();
        clean.dedup();
        self.data_plan.thresholds_percent = clean;

        self.privacy.clipboard_clear_seconds = self.privacy.clipboard_clear_seconds.min(300);
    }

    /// Resets only widget-related settings (preserves app theme, monitoring, and data plan),
    /// matching Settings > Reset > "Reset widget settings" semantics.
    pub fn reset_widget_settings(&mut self) {
        self.widget = WidgetSettings::default();
    }

    pub fn reset_section(&mut self, section: SettingsSection) {
        match section {
            SettingsSection::AppAppearance => {
                self.app_theme = ThemeMode::default();
                self.app_skin = AppSkin::default();
                self.custom_theme_id = None;
            }
            SettingsSection::Monitoring => self.monitoring = MonitoringSettings::default(),
            SettingsSection::DataPlan => self.data_plan = DataPlanSettings::default(),
            SettingsSection::WidgetTextAndUnits
            | SettingsSection::WidgetLayout
            | SettingsSection::WidgetColors
            | SettingsSection::WidgetBehavior => {
                // Sub-page reset touches only the fields shown on that page.
                let def = WidgetSettings::default();
                match section {
                    SettingsSection::WidgetTextAndUnits => {
                        self.widget.font_family = def.font_family;
                        self.widget.font_size_pt = def.font_size_pt;
                        self.widget.font_bold = def.font_bold;
                        self.widget.speed_unit = def.speed_unit;
                        self.widget.decimals = def.decimals;
                    }
                    SettingsSection::WidgetLayout => {
                        self.widget.layout = def.layout;
                        self.widget.custom_shape_id = def.custom_shape_id;
                        self.widget.download_first = def.download_first;
                        self.widget.indicator = def.indicator;
                        self.widget.mini_value = def.mini_value;
                        self.widget.sparkline = def.sparkline;
                        self.widget.sparkline_points = def.sparkline_points;
                        self.widget.ram_display = def.ram_display;
                    }
                    SettingsSection::WidgetColors => self.widget.colors = def.colors,
                    SettingsSection::WidgetBehavior => {
                        self.widget.refresh_interval_ms = def.refresh_interval_ms;
                        self.widget.always_on_top = def.always_on_top;
                        self.widget.lock_position = def.lock_position;
                        self.widget.keep_in_taskbar = def.keep_in_taskbar;
                        self.widget.hide_in_fullscreen = def.hide_in_fullscreen;
                        self.widget.fade = def.fade;
                    }
                    _ => unreachable!("covered above"),
                }
            }
        }
    }
}

pub fn snap_refresh(ms: u32) -> u32 {
    *REFRESH_PRESETS_MS
        .iter()
        .min_by_key(|&&preset| preset.abs_diff(ms))
        .unwrap_or(&1_000)
}

fn normalize_color(value: &mut String, fallback: &str) {
    let trimmed = value.trim().trim_start_matches('#');
    if trimmed.len() == 6 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        *value = format!("#{}", trimmed.to_uppercase());
    } else {
        *value = fallback.to_owned();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimal_json_uses_defaults_and_validates() {
        let mut s: AppSettings = serde_json::from_str(
            r#"{"widget":{"refresh_interval_ms":1,"colors":{"background":"zzzzzz"}}}"#,
        )
        .expect("parse");
        assert_eq!(s.widget.refresh_interval_ms, 1);
        s.validate();
        assert_eq!(s.widget.refresh_interval_ms, 500);
        assert_eq!(s.widget.colors.background, "#15181C");
        assert_eq!(s.schema_version, SCHEMA_VERSION);
        // All data plan thresholds enabled by default (no paywall).
        assert_eq!(s.data_plan.thresholds_percent, vec![50, 75, 90, 100]);
    }

    #[test]
    fn color_normalization_and_threshold_dedup() {
        let mut s = AppSettings::default();
        s.widget.colors.background = "  0a0B0c ".to_owned();
        s.data_plan.thresholds_percent = vec![90, 0, 90, 150, 50];
        s.validate();
        assert_eq!(s.widget.colors.background, "#0A0B0C");
        assert_eq!(s.data_plan.thresholds_percent, vec![50, 90, 100]);
    }

    #[test]
    fn reset_semantics_never_touch_unrelated_groups() {
        let mut s = AppSettings {
            app_theme: ThemeMode::Light,
            ..Default::default()
        };
        s.monitoring.mode = AdapterMode::Manual;
        s.data_plan.monthly_limit_bytes = 123;
        s.widget.layout = WidgetLayout::Mini;
        s.reset_widget_settings();
        assert_eq!(s.widget.layout, WidgetLayout::TwoRow);
        assert_eq!(s.app_theme, ThemeMode::Light);
        assert_eq!(s.monitoring.mode, AdapterMode::Manual);
        assert_eq!(s.data_plan.monthly_limit_bytes, 123);

        // Sub-page color reset leaves layout untouched.
        s.widget.layout = WidgetLayout::OneRow;
        s.widget.colors.background = "#000000".to_owned();
        s.reset_section(SettingsSection::WidgetColors);
        assert_eq!(
            s.widget.colors.background,
            WidgetColors::default().background
        );
        assert_eq!(s.widget.layout, WidgetLayout::OneRow);
    }

    #[test]
    fn refresh_snap_boundaries() {
        assert_eq!(snap_refresh(1), 500);
        assert_eq!(snap_refresh(749), 500);
        assert_eq!(snap_refresh(750), 500); // ties resolve to the first (smaller) preset in REFRESH_PRESETS_MS
        assert_eq!(snap_refresh(1_500), 1_000); // 1000 is nearer (500 ms vs 500 ms -> first is 1000)
        assert_eq!(snap_refresh(10_000), 5_000);
        assert_eq!(snap_refresh(3_000), 2_000);
        assert_eq!(snap_refresh(4_000), 5_000);
    }

    #[test]
    fn widget_scale_and_compact_sizing_stay_consistent() {
        let mut s = AppSettings::default();
        s.widget.scale_percent = 20;
        s.validate();
        assert_eq!(s.widget.scale_percent, 70);
        s.widget.scale_percent = 250;
        s.validate();
        assert_eq!(s.widget.scale_percent, 150);
        let (w_sm, h_sm) = WidgetLayout::TwoRow.window_size_scaled(false, false, false, 75);
        let (w_lg, h_lg) = WidgetLayout::TwoRow.window_size_scaled(false, false, false, 140);
        assert!(w_sm < w_lg && h_sm < h_lg);
        let (w_sp, _) = WidgetLayout::TwoRow.window_size_scaled(false, false, true, 100);
        let (w_no, _) = WidgetLayout::TwoRow.window_size_scaled(false, false, false, 100);
        assert!(w_sp > w_no);
    }

    #[test]
    fn expands_shapes_and_skins_with_backwards_compatible_serde() {
        assert_eq!(WidgetLayout::ALL.len(), 34);
        assert_eq!(AppSkin::ALL.len(), 33);

        // Old JSON without new fields still deserializes cleanly.
        let mut s: AppSettings =
            serde_json::from_str(r#"{"widget":{"layout":"taskbarStrip"}}"#).expect("legacy json");
        s.validate();
        assert_eq!(s.widget.layout, WidgetLayout::TaskbarStrip);
        assert_eq!(s.app_skin, AppSkin::Graphite);
        assert!(!s.taskbar_dock);
        assert!(s.allow_taskbar_overlap);
        assert!(!s.battery_saver_auto);
        assert!(s.custom_ping_targets.is_empty());
        assert!(s.widget.custom_shape_id.is_none());

        // New fields roundtrip and validate safely.
        s.app_skin = AppSkin::TokyoNight;
        s.widget.layout = WidgetLayout::DualSpark;
        s.widget.custom_shape_id = Some("../bad".to_owned());
        s.custom_theme_id = Some("Cyber-Slate".to_owned());
        s.custom_ping_targets = vec![
            "1.1.1.1".to_owned(),
            "bad host!".to_owned(),
            "example.com".to_owned(),
        ];
        s.validate();
        assert!(s.widget.custom_shape_id.is_none());
        assert_eq!(s.custom_theme_id.as_deref(), Some("cyber-slate"));
        assert_eq!(s.custom_ping_targets, vec!["1.1.1.1", "example.com"]);
        assert_eq!(AppSkin::Paper.is_dark(), Some(false));
        assert_eq!(AppSkin::Custom.is_dark(), None);
        assert_eq!(AppSkin::Nord.is_dark(), Some(true));
    }
}
