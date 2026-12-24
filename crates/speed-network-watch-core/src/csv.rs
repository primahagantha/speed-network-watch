//! RFC 4180 CSV encoder with spreadsheet formula-injection neutralization.

#![forbid(unsafe_code)]

use crate::speedtest::SpeedTestResult;

/// Quotes and neutralizes cells starting with `=`, `+`, `-`, `@`, `\t`, or `\r` so Excel/Calc
/// never execute exported values as formulas.
pub fn csv_cell(raw: &str) -> String {
    let needs_prefix = raw
        .chars()
        .next()
        .is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r'));
    let neutralized = if needs_prefix {
        format!("'{raw}")
    } else {
        raw.to_owned()
    };
    if neutralized.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", neutralized.replace('"', "\"\""))
    } else {
        neutralized
    }
}

pub fn format_usage_csv(
    days: &[(String, u64, u64)],
    hourly: &[(String, u64, u64)],
    per_adapter: &[(String, u64, u64)],
) -> String {
    let mut out = String::from("period_type,key,download_bytes,upload_bytes,total_bytes\r\n");
    for (k, d, u) in days {
        out.push_str(&format!(
            "daily,{},{},{},{}\r\n",
            csv_cell(k),
            d,
            u,
            d.saturating_add(*u)
        ));
    }
    for (k, d, u) in hourly {
        out.push_str(&format!(
            "hourly,{},{},{},{}\r\n",
            csv_cell(k),
            d,
            u,
            d.saturating_add(*u)
        ));
    }
    for (k, d, u) in per_adapter {
        out.push_str(&format!(
            "profile,{},{},{},{}\r\n",
            csv_cell(k),
            d,
            u,
            d.saturating_add(*u)
        ));
    }
    out
}

pub fn format_test_history_csv(entries: &[SpeedTestResult]) -> String {
    let mut out = String::from(
        "started_at,duration_ms,download_mbps,download_peak_mbps,download_bytes,upload_mbps,upload_peak_mbps,upload_bytes,ping_avg_ms,ping_min_ms,ping_max_ms,ping_p95_ms,ping_sent,ping_received,dl_loaded_ping_ms,ul_loaded_ping_ms,jitter_ms,packet_loss_pct,dns_ms,ttfb_ms,server,server_ip,server_pop,protocol,cancelled\r\n",
    );
    let fmt_opt = |v: Option<f64>| v.map(|x| format!("{x:.1}")).unwrap_or_default();
    for e in entries {
        out.push_str(&format!(
            "{},{},{:.2},{:.2},{},{:.2},{:.2},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\r\n",
            csv_cell(&e.started_at),
            e.duration_ms,
            e.download_mbps(),
            e.download_peak_bps as f64 * 8.0 / 1_000_000.0,
            e.download_bytes,
            e.upload_mbps(),
            e.upload_peak_bps as f64 * 8.0 / 1_000_000.0,
            e.upload_bytes,
            fmt_opt(e.ping_ms),
            fmt_opt(e.ping_min_ms),
            fmt_opt(e.ping_max_ms),
            fmt_opt(e.ping_p95_ms),
            e.ping_sent,
            e.ping_received,
            fmt_opt(e.download_loaded_ping_ms.or(e.loaded_ping_ms)),
            fmt_opt(e.upload_loaded_ping_ms),
            fmt_opt(e.jitter_ms),
            fmt_opt(e.packet_loss_pct),
            fmt_opt(e.dns_lookup_ms),
            fmt_opt(e.ttfb_ms),
            csv_cell(&e.server_label),
            csv_cell(e.server_ip.as_deref().unwrap_or("")),
            csv_cell(e.server_pop.as_deref().unwrap_or("")),
            csv_cell(e.protocol.as_deref().unwrap_or("")),
            e.cancelled
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutralizes_formulas_and_escapes_quotes() {
        assert_eq!(csv_cell("=SUM(A1:A2)"), "'=SUM(A1:A2)");
        assert_eq!(csv_cell("+cmd"), "'+cmd");
        assert_eq!(csv_cell("a, \"b\""), "\"a, \"\"b\"\"\"");
        let csv = format_usage_csv(&[("2026-12-24".to_owned(), 100, 50)], &[], &[]);
        assert!(csv.contains("daily,2026-12-24,100,50,150"));
    }
}
