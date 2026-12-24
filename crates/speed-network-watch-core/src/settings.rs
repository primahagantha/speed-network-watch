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

use super::selection::{AdapterMode, AdapterSelectionConfig};
use super::units::SpeedUnit;

pub const SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_MONTHLY_LIMIT_BYTES: u64 = 500_000_000_000; // 500 GB decimal
pub const REFRESH_PRESETS_MS: [u32; 3] = [500, 1_000, 2_000];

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
pub enum WidgetLayout {
    #[default]
    TwoRow,
    OneRow,
    Mini,
}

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
        Self {
            preset: "Custom".to_owned(),
            background: "#1A1D29".to_owned(),
            download_icon: "#3B82F6".to_owned(),
            download_text: "#E5E7EB".to_owned(),
            upload_icon: "#10B981".to_owned(),
            upload_text: "#E5E7EB".to_owned(),
            transparent_background: false,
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetSettings {
    pub show_on_launch: bool,
    pub layout: WidgetLayout,
    pub download_first: bool,
    pub indicator: IndicatorStyle,
    pub show_units: bool,
    pub mini_value: MiniValue,
    pub sparkline: bool,
    pub sparkline_points: u32,
    pub font_family: String,
    pub font_size_pt: u16,
    pub font_bold: bool,
    pub speed_unit: SpeedUnit,
    pub decimals: u8,
    pub refresh_interval_ms: u32,
    pub always_on_top: bool,
    pub lock_position: bool,
    pub keep_in_taskbar: bool,
    pub hide_in_fullscreen: bool,
    pub fade: FadeSettings,
    pub colors: WidgetColors,
    pub position: WidgetPosition,
}

impl Default for WidgetSettings {
    fn default() -> Self {
        Self {
            show_on_launch: true,
            layout: WidgetLayout::TwoRow,
            download_first: false,
            indicator: IndicatorStyle::Arrows,
            show_units: true,
            mini_value: MiniValue::Combined,
            sparkline: false,
            sparkline_points: 60,
            font_family: "Segoe UI".to_owned(),
            font_size_pt: 11,
            font_bold: false,
            speed_unit: SpeedUnit::Auto,
            decimals: 2,
            refresh_interval_ms: 1_000,
            always_on_top: true,
            lock_position: false,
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
    pub language: Language,
    pub widget: WidgetSettings,
    pub monitoring: MonitoringSettings,
    pub data_plan: DataPlanSettings,
    pub privacy: PrivacySettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            launch_on_startup: false,
            app_theme: ThemeMode::Dark,
            language: Language::Id,
            widget: WidgetSettings::default(),
            monitoring: MonitoringSettings::default(),
            data_plan: DataPlanSettings::default(),
            privacy: PrivacySettings::default(),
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
        w.decimals = w.decimals.min(3);
        w.sparkline_points = w.sparkline_points.clamp(10, 300);
        w.fade.delay_seconds = w.fade.delay_seconds.clamp(5, 600);
        w.fade.dim_opacity_percent = w.fade.dim_opacity_percent.clamp(5, 95);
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
            SettingsSection::AppAppearance => self.app_theme = ThemeMode::default(),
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
                        self.widget.download_first = def.download_first;
                        self.widget.indicator = def.indicator;
                        self.widget.mini_value = def.mini_value;
                        self.widget.sparkline = def.sparkline;
                        self.widget.sparkline_points = def.sparkline_points;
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
        assert_eq!(s.widget.colors.background, "#1A1D29");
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
        assert_eq!(snap_refresh(10_000), 2_000);
    }
}
