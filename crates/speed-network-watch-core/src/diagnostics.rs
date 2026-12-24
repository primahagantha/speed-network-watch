//! Pure domain types and helpers for Traceroute, DNS Benchmark, Router-vs-ISP health, and Outage Log.

#![forbid(unsafe_code)]

use std::net::IpAddr;

use serde::{Deserialize, Serialize};

use crate::settings::Language;

pub const MAX_CUSTOM_PING_TARGETS: usize = 12;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraceHop {
    pub ttl: u8,
    pub ip: Option<String>,
    pub rtt_ms: Option<f64>,
    pub reached: bool,
    pub timed_out: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DnsBenchResult {
    pub label: String,
    pub server_ip: String,
    pub rtt_ms: Option<f64>,
    pub ok: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HealthStatus {
    Healthy,
    LocalIssue,
    IspSlow,
    Offline,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HealthVerdict {
    pub status: HealthStatus,
    pub router_target: Option<String>,
    pub router_ms: Option<f64>,
    pub router_loss_pct: Option<f64>,
    pub internet_target: String,
    pub internet_ms: Option<f64>,
    pub internet_loss_pct: Option<f64>,
}

impl HealthVerdict {
    pub fn summary(&self, lang: Language) -> String {
        match (self.status, lang) {
            (HealthStatus::Healthy, Language::Id) => format!(
                "Koneksi lancar. Router {:.0} ms, internet {:.0} ms.",
                self.router_ms.unwrap_or(0.0),
                self.internet_ms.unwrap_or(0.0)
            ),
            (HealthStatus::Healthy, Language::En) => format!(
                "Connection healthy. Router {:.0} ms, internet {:.0} ms.",
                self.router_ms.unwrap_or(0.0),
                self.internet_ms.unwrap_or(0.0)
            ),
            (HealthStatus::LocalIssue, Language::Id) => {
                "Kendala terdeteksi di Wi-Fi atau kabel lokal menuju router.".to_owned()
            }
            (HealthStatus::LocalIssue, Language::En) => {
                "Issue detected on your local Wi-Fi or cable to the router.".to_owned()
            }
            (HealthStatus::IspSlow, Language::Id) => format!(
                "Router lancar ({:.0} ms), tetapi jalur penyedia internet lambat ({:.0} ms).",
                self.router_ms.unwrap_or(0.0),
                self.internet_ms.unwrap_or(0.0)
            ),
            (HealthStatus::IspSlow, Language::En) => format!(
                "Router is healthy ({:.0} ms), but your ISP path is slow ({:.0} ms).",
                self.router_ms.unwrap_or(0.0),
                self.internet_ms.unwrap_or(0.0)
            ),
            (HealthStatus::Offline, Language::Id) => {
                "Tidak mendapat balasan dari router maupun internet.".to_owned()
            }
            (HealthStatus::Offline, Language::En) => {
                "No reply from either the router or the internet.".to_owned()
            }
        }
    }
}

pub fn evaluate_router_vs_isp(
    router_target: Option<String>,
    router_ms: Option<f64>,
    router_loss_pct: Option<f64>,
    internet_target: String,
    internet_ms: Option<f64>,
    internet_loss_pct: Option<f64>,
) -> HealthVerdict {
    let r_loss = router_loss_pct.unwrap_or(100.0);
    let i_loss = internet_loss_pct.unwrap_or(100.0);
    let status = if router_target.is_some() && r_loss >= 100.0 && i_loss >= 100.0 {
        HealthStatus::Offline
    } else if router_target.is_some() && (r_loss >= 20.0 || router_ms.is_some_and(|m| m > 35.0)) {
        HealthStatus::LocalIssue
    } else if i_loss >= 20.0 || internet_ms.is_some_and(|m| m > 100.0) {
        HealthStatus::IspSlow
    } else if i_loss >= 100.0 {
        HealthStatus::Offline
    } else {
        HealthStatus::Healthy
    };
    HealthVerdict {
        status,
        router_target,
        router_ms,
        router_loss_pct,
        internet_target,
        internet_ms,
        internet_loss_pct,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutageRecord {
    pub started_at: String,
    pub target: String,
    pub note: String,
}

/// Builds a minimal RFC 1035 DNS A-record query packet (UDP port 53) for pure latency benchmarking.
pub fn build_dns_a_query(domain: &str, tx_id: u16) -> Option<Vec<u8>> {
    let trimmed = domain.trim().trim_end_matches('.');
    if trimmed.is_empty() || trimmed.len() > 253 {
        return None;
    }
    let mut pkt = Vec::with_capacity(64);
    pkt.extend_from_slice(&tx_id.to_be_bytes());
    pkt.extend_from_slice(&0x0100u16.to_be_bytes());
    pkt.extend_from_slice(&1u16.to_be_bytes());
    pkt.extend_from_slice(&0u16.to_be_bytes());
    pkt.extend_from_slice(&0u16.to_be_bytes());
    pkt.extend_from_slice(&0u16.to_be_bytes());
    for label in trimmed.split('.') {
        if label.is_empty() || label.len() > 63 || !label.is_ascii() {
            return None;
        }
        pkt.push(label.len() as u8);
        pkt.extend_from_slice(label.as_bytes());
    }
    pkt.push(0);
    pkt.extend_from_slice(&1u16.to_be_bytes());
    pkt.extend_from_slice(&1u16.to_be_bytes());
    Some(pkt)
}

/// Validates that a received UDP payload matches the DNS header tx_id and QR response bit.
pub fn is_valid_dns_response(packet: &[u8], expected_tx_id: u16) -> bool {
    packet.len() >= 12 && packet[0..2] == expected_tx_id.to_be_bytes() && (packet[2] & 0x80) != 0
}

/// Strictly validates a ping target as an IP address or RFC 1123 hostname.
///
/// Rejects empty strings, whitespace, control characters, URL schemes, ports, paths, and shell
/// metacharacters so user-provided targets can be persisted and passed to native ICMP APIs safely.
pub fn is_valid_ping_target(raw: &str) -> bool {
    if raw.is_empty() || raw.len() > 253 {
        return false;
    }
    if raw
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '/' | '\\' | '?' | '#' | '@'))
    {
        return false;
    }
    if raw.parse::<IpAddr>().is_ok() {
        return true;
    }
    if raw.contains(':') || raw.starts_with('.') || raw.ends_with('.') {
        return false;
    }
    let labels: Vec<&str> = raw.split('.').collect();
    if labels.iter().any(|l| {
        l.is_empty()
            || l.len() > 63
            || l.starts_with('-')
            || l.ends_with('-')
            || !l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }) {
        return false;
    }
    // Reject all-numeric final label so malformed IPv4 literals like "999.999.999.999" fail.
    if let Some(tld) = labels.last() {
        if tld.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
    }
    true
}

/// Trims, validates, deduplicates (case-insensitively), and caps a list of ping targets.
pub fn sanitize_ping_targets(raw: &[String], max_items: usize) -> Vec<String> {
    let mut out = Vec::with_capacity(raw.len().min(max_items));
    for item in raw {
        let trimmed = item.trim();
        if !is_valid_ping_target(trimmed) {
            continue;
        }
        if out
            .iter()
            .any(|existing: &String| existing.eq_ignore_ascii_case(trimmed))
        {
            continue;
        }
        out.push(trimmed.to_owned());
        if out.len() >= max_items {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_checks_rfc1035_dns_packet() {
        let q = build_dns_a_query("example.com", 0x1234).expect("valid domain");
        assert_eq!(&q[0..2], &[0x12, 0x34]);
        assert!(q.ends_with(&[0, 0, 1, 0, 1]));
        assert!(build_dns_a_query("", 1).is_none());
        let mut resp = vec![0x12, 0x34, 0x81, 0x80, 0, 1, 0, 1, 0, 0, 0, 0];
        assert!(is_valid_dns_response(&resp, 0x1234));
        assert!(!is_valid_dns_response(&resp, 0x9999));
        resp[2] = 0x01;
        assert!(!is_valid_dns_response(&resp, 0x1234));
    }

    #[test]
    fn classifies_router_vs_isp_verdicts() {
        let ok = evaluate_router_vs_isp(
            Some("192.0.2.1".to_owned()),
            Some(2.0),
            Some(0.0),
            "198.51.100.1".to_owned(),
            Some(18.0),
            Some(0.0),
        );
        assert_eq!(ok.status, HealthStatus::Healthy);

        let local = evaluate_router_vs_isp(
            Some("192.0.2.1".to_owned()),
            Some(80.0),
            Some(25.0),
            "198.51.100.1".to_owned(),
            Some(140.0),
            Some(25.0),
        );
        assert_eq!(local.status, HealthStatus::LocalIssue);

        let isp = evaluate_router_vs_isp(
            Some("192.0.2.1".to_owned()),
            Some(2.0),
            Some(0.0),
            "198.51.100.1".to_owned(),
            Some(160.0),
            Some(0.0),
        );
        assert_eq!(isp.status, HealthStatus::IspSlow);
    }

    #[test]
    fn validates_and_sanitizes_ping_targets() {
        assert!(is_valid_ping_target("1.1.1.1"));
        assert!(is_valid_ping_target("192.0.2.1"));
        assert!(is_valid_ping_target("::1"));
        assert!(is_valid_ping_target("dns.google"));
        assert!(is_valid_ping_target("sub-1.example.com"));
        assert!(is_valid_ping_target("localhost"));

        for bad in [
            "",
            "   ",
            "999.999.999.999",
            "bad host",
            "https://example.com",
            "example.com/path",
            "example.com:80",
            "example.com;calc",
            "-bad.example.com",
            "bad-.example.com",
            "a..b.com",
            "example.com\n",
        ] {
            assert!(!is_valid_ping_target(bad), "should reject {bad:?}");
        }

        let raw: Vec<String> = vec![
            " 1.1.1.1 ".to_owned(),
            "bad host".to_owned(),
            "DNS.GOOGLE".to_owned(),
            "dns.google".to_owned(),
        ];
        assert_eq!(
            sanitize_ping_targets(&raw, MAX_CUSTOM_PING_TARGETS),
            vec!["1.1.1.1", "DNS.GOOGLE"]
        );

        let many: Vec<String> = (1..=20).map(|i| format!("192.0.2.{i}")).collect();
        assert_eq!(
            sanitize_ping_targets(&many, MAX_CUSTOM_PING_TARGETS).len(),
            MAX_CUSTOM_PING_TARGETS
        );
    }
}
