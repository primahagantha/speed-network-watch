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
        "started_at,duration_ms,download_mbps,upload_mbps,ping_ms,loaded_ping_ms,jitter_ms,packet_loss_pct,server,cancelled\r\n",
    );
    for e in entries {
        out.push_str(&format!(
            "{},{},{:.2},{:.2},{},{},{},{},{},{}\r\n",
            csv_cell(&e.started_at),
            e.duration_ms,
            e.download_mbps(),
            e.upload_mbps(),
            e.ping_ms.map(|v| format!("{v:.1}")).unwrap_or_default(),
            e.loaded_ping_ms
                .map(|v| format!("{v:.1}"))
                .unwrap_or_default(),
            e.jitter_ms.map(|v| format!("{v:.1}")).unwrap_or_default(),
            e.packet_loss_pct
                .map(|v| format!("{v:.1}"))
                .unwrap_or_default(),
            csv_cell(&e.server_label),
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
