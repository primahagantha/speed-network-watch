//! Speed and volume formatting. Decimal prefixes (1000) are used for bit/speed units,
//! binary prefixes (1024) for byte volume units, and labels are always explicit.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// Speed unit selection. Explicit units never auto-switch magnitude.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SpeedUnit {
    #[default]
    #[serde(rename = "auto")]
    Auto,
    Kbps,
    Mbps,
    Gbps,
    KBps,
    MBps,
    GBps,
}

/// Renders a speed in bytes/second into a string with an explicit unit label.
/// `decimals` is clamped to `0..=3`. Overflow-safe for `u64::MAX`.
pub fn format_speed(bytes_per_sec: u64, unit: SpeedUnit, decimals: u8) -> String {
    let decimals = decimals.min(3) as usize;
    let bits = u128::from(bytes_per_sec).saturating_mul(8) as f64;
    let bytes = bytes_per_sec as f64;

    match unit {
        SpeedUnit::Auto => {
            if bits < 100_000.0 {
                format!("{bytes_per_sec} B/s")
            } else if bits < 1_000_000.0 {
                format_fixed_float(bits / 1e3, "Kbps", decimals)
            } else if bits < 1_000_000_000.0 {
                format_fixed_float(bits / 1e6, "Mbps", decimals)
            } else {
                format_fixed_float(bits / 1e9, "Gbps", decimals)
            }
        }
        SpeedUnit::Kbps => format_fixed_float(bits / 1e3, "Kbps", decimals),
        SpeedUnit::Mbps => format_fixed_float(bits / 1e6, "Mbps", decimals),
        SpeedUnit::Gbps => format_fixed_float(bits / 1e9, "Gbps", decimals),
        SpeedUnit::KBps => format_fixed_float(bytes / 1e3, "KB/s", decimals),
        SpeedUnit::MBps => format_fixed_float(bytes / 1e6, "MB/s", decimals),
        SpeedUnit::GBps => format_fixed_float(bytes / 1e9, "GB/s", decimals),
    }
}

fn format_fixed_float(value: f64, label: &str, decimals: usize) -> String {
    format!("{value:.decimals$} {label}")
}

/// Formats byte totals with explicit binary (IEC) labels so KiB is never confused with KB.
pub fn format_bytes_iec(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if b < KIB.powi(2) {
        format!("{:.1} KiB", b / KIB)
    } else if b < KIB.powi(3) {
        format!("{:.2} MiB", b / KIB.powi(2))
    } else if b < KIB.powi(4) {
        format!("{:.2} GiB", b / KIB.powi(3))
    } else {
        format!("{:.2} TiB", b / KIB.powi(4))
    }
}

/// Formats byte totals with decimal SI prefixes (1000-based) matching ISP data plan labels (`500 GB`, `1 TB`).
pub fn format_bytes_decimal(bytes: u64) -> String {
    let b = bytes as f64;
    if bytes < 1_000 {
        format!("{bytes} B")
    } else if b < 1e6 {
        format!("{:.1} KB", b / 1e3)
    } else if b < 1e9 {
        format!("{:.1} MB", b / 1e6)
    } else if b < 1e12 {
        let gb = b / 1e9;
        if (gb - gb.round()).abs() < 0.005 {
            format!("{:.0} GB", gb.round())
        } else {
            format!("{gb:.1} GB")
        }
    } else {
        let tb = b / 1e12;
        if (tb - tb.round()).abs() < 0.005 {
            format!("{:.0} TB", tb.round())
        } else {
            format!("{tb:.2} TB")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_thresholds() {
        // 1,000 B/s = 8,000 bit/s (< 100,000 bit/s) -> raw bytes
        assert_eq!(format_speed(1_000, SpeedUnit::Auto, 1), "1000 B/s");
        // 20,000 B/s = 160,000 bit/s -> Kbps
        assert_eq!(format_speed(20_000, SpeedUnit::Auto, 2), "160.00 Kbps");
        // 125,000 B/s = 1,000,000 bit/s -> Mbps
        assert_eq!(format_speed(125_000, SpeedUnit::Auto, 2), "1.00 Mbps");
        // 125,000,000 B/s = 1,000,000,000 bit/s -> Gbps
        assert_eq!(format_speed(125_000_000, SpeedUnit::Auto, 2), "1.00 Gbps");
    }

    #[test]
    fn fixed_unit_keeps_decimals_and_clamps_precision() {
        assert_eq!(format_speed(125_500, SpeedUnit::KBps, 2), "125.50 KB/s");
        assert_eq!(format_speed(125_000, SpeedUnit::KBps, 0), "125 KB/s");
        assert_eq!(format_speed(125_000, SpeedUnit::KBps, 9), "125.000 KB/s");
        assert_eq!(
            format_speed(1_250_000_000, SpeedUnit::Gbps, 2),
            "10.00 Gbps"
        );
        // Extreme values saturate conversion to f64 bits instead of overflowing u64.
        let _ = format_speed(u64::MAX, SpeedUnit::Gbps, 2);
    }

    #[test]
    fn byte_volume_is_iec_labeled() {
        assert_eq!(format_bytes_iec(512), "512 B");
        assert_eq!(format_bytes_iec(2048), "2.0 KiB");
        assert_eq!(format_bytes_iec(5 * 1024 * 1024), "5.00 MiB");
    }

    #[test]
    fn byte_volume_decimal_matches_quota_labels() {
        assert_eq!(format_bytes_decimal(500), "500 B");
        assert_eq!(format_bytes_decimal(54_190_000), "54.2 MB");
        assert_eq!(format_bytes_decimal(500_000_000_000), "500 GB");
        assert_eq!(format_bytes_decimal(1_000_000_000_000), "1 TB");
    }
}
