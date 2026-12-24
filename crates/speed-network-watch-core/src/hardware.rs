//! Hardware, memory, and system telemetry snapshot for widget elements and UI cards.
//!
//! Pure domain model (`#![forbid(unsafe_code)]`): OS sampling lives in `platform` / `app` workers.
//! Memory byte values are formatted through `units::format_bytes_iec` for consistency with the rest
//! of the app; speeds are `u64` bytes/second internally.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use crate::units::{format_bytes_iec, format_speed, SpeedUnit};

/// How memory, VRAM, and utilization metrics render inside widget slots/elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum MetricFormat {
    /// Automatic default for the metric (percent for utilization, bytes for capacity).
    #[default]
    Auto,
    /// e.g. `58%`
    Percent,
    /// e.g. `9.2 GB` (used amount only)
    BytesUsed,
    /// e.g. `9.2 / 16 GB` (used of total)
    UsedTotal,
    /// e.g. `58% · 9.2 GB` (both percent and absolute amount)
    PercentAndUsed,
    /// Speed formatted with widget's configured `SpeedUnit` and decimals.
    Speed,
    /// Raw numeric text without unit conversion.
    Raw,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HardwareMetrics {
    pub cpu_percent: f32,
    pub logical_cores: u32,
    pub ram_used_bytes: u64,
    pub ram_total_bytes: u64,
    pub ram_percent: f32,
    pub swap_used_bytes: u64,
    pub swap_total_bytes: u64,
    pub gpu_name: String,
    pub gpu_percent: Option<f32>,
    pub gpu_vram_used_bytes: Option<u64>,
    pub gpu_vram_total_bytes: Option<u64>,
    pub disk_used_bytes: u64,
    pub disk_total_bytes: u64,
    pub battery_percent: Option<f32>,
    pub uptime_secs: u64,
}

impl Default for HardwareMetrics {
    fn default() -> Self {
        Self {
            cpu_percent: 0.0,
            logical_cores: 0,
            ram_used_bytes: 0,
            ram_total_bytes: 0,
            ram_percent: 0.0,
            swap_used_bytes: 0,
            swap_total_bytes: 0,
            gpu_name: String::new(),
            gpu_percent: None,
            gpu_vram_used_bytes: None,
            gpu_vram_total_bytes: None,
            disk_used_bytes: 0,
            disk_total_bytes: 0,
            battery_percent: None,
            uptime_secs: 0,
        }
    }
}

pub fn format_capacity_pair(
    used_bytes: Option<u64>,
    total_bytes: Option<u64>,
    percent: Option<f32>,
    format: MetricFormat,
) -> String {
    let pct_str = percent.map(|p| format!("{p:.0}%"));
    let used_str = used_bytes.map(format_bytes_iec);
    let total_str = total_bytes.map(format_bytes_iec);
    let used_total = match (&used_str, &total_str) {
        (Some(u), Some(t)) => Some(format!("{u} / {t}")),
        _ => None,
    };
    match format {
        MetricFormat::Percent => pct_str.unwrap_or_else(|| "-".to_owned()),
        MetricFormat::BytesUsed => used_str.unwrap_or_else(|| "-".to_owned()),
        MetricFormat::UsedTotal => used_total
            .or(used_str.clone())
            .or_else(|| pct_str.clone())
            .unwrap_or_else(|| "-".to_owned()),
        MetricFormat::PercentAndUsed => match (&pct_str, &used_str) {
            (Some(p), Some(u)) => format!("{p} · {u}"),
            (Some(p), None) => p.clone(),
            (None, Some(u)) => u.clone(),
            (None, None) => "-".to_owned(),
        },
        MetricFormat::Auto => used_total
            .or(used_str)
            .or(pct_str)
            .unwrap_or_else(|| "-".to_owned()),
        MetricFormat::Speed | MetricFormat::Raw => pct_str.unwrap_or_else(|| "-".to_owned()),
    }
}

/// Formats uptime seconds compactly (`3d 4h`, `5h 12m`, or `14m 09s`).
pub fn format_uptime(secs: u64) -> String {
    let days = secs / 86_400;
    let hours = (secs % 86_400) / 3_600;
    let mins = (secs % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {mins:02}m")
    } else {
        format!("{mins}m {:02}s", secs % 60)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn format_metric_value(
    kind: &str,
    format: MetricFormat,
    hw: &HardwareMetrics,
    download_bps: u64,
    upload_bps: u64,
    peak_bps: u64,
    speed_unit: SpeedUnit,
    decimals: u8,
    show_units: bool,
) -> String {
    let speed_str = |bps: u64| {
        let s = format_speed(bps, speed_unit, decimals);
        if show_units {
            s
        } else {
            s.split_whitespace().next().unwrap_or(&s).to_owned()
        }
    };
    match kind {
        "download" => speed_str(download_bps),
        "upload" => speed_str(upload_bps),
        "combined" => speed_str(download_bps.saturating_add(upload_bps)),
        "speed_peak" => speed_str(peak_bps),
        "cpu_percent" => match format {
            MetricFormat::BytesUsed | MetricFormat::UsedTotal | MetricFormat::Auto => {
                format!("{:.0}%", hw.cpu_percent)
            }
            _ => format!("{:.0}%", hw.cpu_percent),
        },
        "ram_percent" => match format {
            MetricFormat::Percent => format!("{:.0}%", hw.ram_percent),
            MetricFormat::BytesUsed => format_bytes_iec(hw.ram_used_bytes),
            MetricFormat::PercentAndUsed => {
                format!(
                    "{:.0}% · {}",
                    hw.ram_percent,
                    format_bytes_iec(hw.ram_used_bytes)
                )
            }
            MetricFormat::Auto | MetricFormat::UsedTotal => format!(
                "{} / {}",
                format_bytes_iec(hw.ram_used_bytes),
                format_bytes_iec(hw.ram_total_bytes)
            ),
            _ => format!("{:.0}%", hw.ram_percent),
        },
        "ram_used" => format_bytes_iec(hw.ram_used_bytes),
        "ram_total" => format_bytes_iec(hw.ram_total_bytes),
        "ram_used_total" => format!(
            "{} / {}",
            format_bytes_iec(hw.ram_used_bytes),
            format_bytes_iec(hw.ram_total_bytes)
        ),
        "gpu_percent" => match format {
            MetricFormat::BytesUsed => hw
                .gpu_vram_used_bytes
                .map(format_bytes_iec)
                .unwrap_or_else(|| "-".to_owned()),
            MetricFormat::UsedTotal => format_capacity_pair(
                hw.gpu_vram_used_bytes,
                hw.gpu_vram_total_bytes,
                hw.gpu_percent,
                MetricFormat::UsedTotal,
            ),
            MetricFormat::PercentAndUsed => format_capacity_pair(
                hw.gpu_vram_used_bytes,
                hw.gpu_vram_total_bytes,
                hw.gpu_percent,
                MetricFormat::PercentAndUsed,
            ),
            _ => hw
                .gpu_percent
                .map(|p| format!("{p:.0}%"))
                .unwrap_or_else(|| "-".to_owned()),
        },
        "gpu_vram_used" => hw
            .gpu_vram_used_bytes
            .map(format_bytes_iec)
            .unwrap_or_else(|| "-".to_owned()),
        "gpu_vram_total" => hw
            .gpu_vram_total_bytes
            .map(format_bytes_iec)
            .unwrap_or_else(|| "-".to_owned()),
        "gpu_vram" | "gpu_vram_pair" => format_capacity_pair(
            hw.gpu_vram_used_bytes,
            hw.gpu_vram_total_bytes,
            hw.gpu_percent,
            if format == MetricFormat::Auto {
                MetricFormat::UsedTotal
            } else {
                format
            },
        ),
        "gpu_name" => {
            if hw.gpu_name.is_empty() {
                "GPU".to_owned()
            } else {
                hw.gpu_name.clone()
            }
        }
        "disk_used" => format_bytes_iec(hw.disk_used_bytes),
        "disk_free" => {
            let free = hw.disk_total_bytes.saturating_sub(hw.disk_used_bytes);
            format_bytes_iec(free)
        }
        "disk_percent" => {
            if hw.disk_total_bytes > 0 {
                format!(
                    "{:.0}%",
                    hw.disk_used_bytes as f64 * 100.0 / hw.disk_total_bytes as f64
                )
            } else {
                "-".to_owned()
            }
        }
        "battery_percent" => hw
            .battery_percent
            .map(|p| format!("{p:.0}%"))
            .unwrap_or_else(|| "AC".to_owned()),
        "swap_used" => format_bytes_iec(hw.swap_used_bytes),
        "uptime" => format_uptime(hw.uptime_secs),
        _ => String::new(),
    }
}

/// Ratio `0.0..=1.0` for meter/gauge element kinds.
pub fn metric_ratio(kind: &str, hw: &HardwareMetrics) -> f64 {
    match kind {
        "meter_ram" | "ram_bar" => f64::from(hw.ram_percent) / 100.0,
        "meter_cpu" | "cpu_bar" => f64::from(hw.cpu_percent) / 100.0,
        "meter_gpu" | "gpu_bar" => f64::from(hw.gpu_percent.unwrap_or(0.0)) / 100.0,
        "meter_vram" => {
            let u = hw.gpu_vram_used_bytes.unwrap_or(0) as f64;
            let t = hw.gpu_vram_total_bytes.unwrap_or(0).max(1) as f64;
            u / t
        }
        "disk_bar" if hw.disk_total_bytes > 0 => {
            hw.disk_used_bytes as f64 / hw.disk_total_bytes as f64
        }
        _ => 0.0,
    }
    .clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ram_formats_render_percent_bytes_and_pair() {
        let mut hw = HardwareMetrics {
            ram_used_bytes: 8 * 1024 * 1024 * 1024,
            ram_total_bytes: 16 * 1024 * 1024 * 1024,
            ram_percent: 50.0,
            ..HardwareMetrics::default()
        };
        assert_eq!(
            format_metric_value(
                "ram_percent",
                MetricFormat::Percent,
                &hw,
                0,
                0,
                0,
                SpeedUnit::Auto,
                1,
                true
            ),
            "50%"
        );
        let pair = format_metric_value(
            "ram_percent",
            MetricFormat::UsedTotal,
            &hw,
            0,
            0,
            0,
            SpeedUnit::Auto,
            1,
            true,
        );
        assert!(pair.contains(" / "));
        hw.gpu_percent = Some(37.0);
        assert_eq!(
            format_metric_value(
                "gpu_percent",
                MetricFormat::Percent,
                &hw,
                0,
                0,
                0,
                SpeedUnit::Auto,
                1,
                true
            ),
            "37%"
        );
        assert_eq!(format_uptime(3 * 86_400 + 4 * 3600), "3d 4h");
    }
}
