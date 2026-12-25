//! Pure v0.7.0 KISS domain helpers:
//! - Offline IP/CIDR blocklist matching (Sniffnet-inspired, zero packet capture)
//! - Copy-only Firewall rule command formatter (GlassWire-inspired, no Admin)
//! - Continuous traceroute hop ring buffer + ISP reliability CSV/Markdown export (PingPlotter-inspired)
//! - One-click WCAG AA contrast auto-repair helper for Theme Studio

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr};

use serde::{Deserialize, Serialize};

pub const MAX_BLOCKLIST_RULES: usize = 100_000;
pub const MAX_TRACE_ROUNDS: usize = 60;

/// Offline IPv4 CIDR / exact-IP blocklist loaded from a local user CSV (`ip_or_cidr,label`).
#[derive(Debug, Clone, Default)]
pub struct IpBlocklist {
    ranges: Vec<(u32, u32, String)>,
}

impl IpBlocklist {
    pub fn from_csv(text: &str) -> Self {
        let mut ranges = Vec::new();
        for line in text.lines() {
            if ranges.len() >= MAX_BLOCKLIST_RULES {
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let (addr_part, label_part) = match trimmed.split_once(',') {
                Some((a, l)) => (a.trim().trim_matches('"'), l.trim().trim_matches('"')),
                None => (trimmed.trim_matches('"'), "blocklisted"),
            };
            let label = if label_part.is_empty() {
                "blocklisted"
            } else {
                label_part
            };
            if let Some((s, e)) = parse_ip_or_cidr_v4(addr_part) {
                ranges.push((s, e, label.chars().take(48).collect()));
            }
        }
        ranges.sort_unstable_by_key(|r| (r.0, r.1));
        Self { ranges }
    }

    pub fn len(&self) -> usize {
        self.ranges.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    pub fn lookup(&self, ip: &str) -> Option<&str> {
        let val = u32::from(ip.trim().parse::<Ipv4Addr>().ok()?);
        let idx = self.ranges.partition_point(|r| r.0 <= val);
        if idx == 0 {
            return None;
        }
        let lower = idx.saturating_sub(8);
        for (s, e, label) in self.ranges[lower..idx].iter().rev() {
            if *s <= val && val <= *e {
                return Some(label.as_str());
            }
        }
        None
    }
}

fn parse_ip_or_cidr_v4(raw: &str) -> Option<(u32, u32)> {
    if let Some((ip_s, pref_s)) = raw.split_once('/') {
        let ip = u32::from(ip_s.trim().parse::<Ipv4Addr>().ok()?);
        let prefix: u32 = pref_s.trim().parse().ok()?;
        if prefix > 32 {
            return None;
        }
        let mask = if prefix == 0 {
            0
        } else {
            u32::MAX << (32 - prefix)
        };
        let start = ip & mask;
        return Some((start, start | !mask));
    }
    let ip = u32::from(raw.parse::<Ipv4Addr>().ok()?);
    Some((ip, ip))
}

/// Generates a reviewable outbound block firewall command for a valid remote IP.
/// Never executes anything; intended solely for copy-to-clipboard so the app stays non-Admin.
pub fn format_firewall_block_rule(
    remote_ip: &str,
    process_name: &str,
    is_windows: bool,
) -> Result<String, &'static str> {
    let ip: IpAddr = remote_ip
        .trim()
        .parse()
        .map_err(|_| "invalid remote IP address")?;
    if ip.is_loopback() || ip.is_unspecified() {
        return Err("refusing to generate block rule for loopback or unspecified address");
    }
    let clean_proc: String = process_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(24)
        .collect();
    let tag = if clean_proc.is_empty() {
        "remote"
    } else {
        clean_proc.as_str()
    };
    if is_windows {
        let rule_name = format!("SNW-Block-{tag}-{ip}").replace(':', "_");
        Ok(format!(
            "New-NetFirewallRule -DisplayName \"{rule_name}\" -Direction Outbound -RemoteAddress {ip} -Action Block"
        ))
    } else {
        Ok(format!(
            "sudo ufw deny out to {ip} comment 'SNW block {tag}'"
        ))
    }
}

/// Per-hop aggregate statistics for continuous traceroute loops.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HopStat {
    pub ttl: u8,
    pub ip: String,
    pub sent: u32,
    pub lost: u32,
    pub min_ms: Option<f64>,
    pub avg_ms: Option<f64>,
    pub max_ms: Option<f64>,
    pub recent_ms: VecDeque<Option<f64>>,
}

impl HopStat {
    pub fn loss_pct(&self) -> f64 {
        if self.sent == 0 {
            0.0
        } else {
            self.lost as f64 * 100.0 / self.sent as f64
        }
    }
}

/// Rolling continuous traceroute state (up to `MAX_TRACE_ROUNDS` samples per hop).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ContinuousTrace {
    pub target: String,
    pub rounds: u32,
    pub hops: BTreeMap<u8, HopStat>,
}

impl ContinuousTrace {
    pub fn reset(&mut self, target: impl Into<String>) {
        self.target = target.into();
        self.rounds = 0;
        self.hops.clear();
    }

    pub fn push_round(&mut self, round_hops: &[(u8, Option<String>, Option<f64>)]) {
        self.rounds = self.rounds.saturating_add(1);
        for (ttl, ip_opt, rtt_opt) in round_hops {
            let entry = self.hops.entry(*ttl).or_insert_with(|| HopStat {
                ttl: *ttl,
                ip: "*".to_owned(),
                sent: 0,
                lost: 0,
                min_ms: None,
                avg_ms: None,
                max_ms: None,
                recent_ms: VecDeque::with_capacity(MAX_TRACE_ROUNDS),
            });
            if let Some(ip) = ip_opt.as_deref().filter(|s| !s.is_empty() && *s != "*") {
                entry.ip = ip.to_owned();
            }
            entry.sent = entry.sent.saturating_add(1);
            if let Some(rtt) = rtt_opt.filter(|v| v.is_finite() && *v >= 0.0) {
                entry.min_ms = Some(entry.min_ms.map_or(rtt, |m| m.min(rtt)));
                entry.max_ms = Some(entry.max_ms.map_or(rtt, |m| m.max(rtt)));
                let ok_count = entry.sent.saturating_sub(entry.lost).max(1) as f64;
                let prev_avg = entry.avg_ms.unwrap_or(rtt);
                entry.avg_ms = Some(prev_avg + (rtt - prev_avg) / ok_count);
            } else {
                entry.lost = entry.lost.saturating_add(1);
            }
            if entry.recent_ms.len() >= MAX_TRACE_ROUNDS {
                entry.recent_ms.pop_front();
            }
            entry.recent_ms.push_back(*rtt_opt);
        }
    }

    pub fn to_csv(&self) -> String {
        let mut out =
            String::from("target,rounds,ttl,ip,sent,lost,loss_pct,min_ms,avg_ms,max_ms\r\n");
        let safe_target = csv_cell(&self.target);
        for h in self.hops.values() {
            let fmt_opt = |v: Option<f64>| v.map_or(String::new(), |n| format!("{n:.2}"));
            out.push_str(&format!(
                "{safe_target},{},{},{},{},{},{:.1},{},{},{}\r\n",
                self.rounds,
                h.ttl,
                csv_cell(&h.ip),
                h.sent,
                h.lost,
                h.loss_pct(),
                fmt_opt(h.min_ms),
                fmt_opt(h.avg_ms),
                fmt_opt(h.max_ms),
            ));
        }
        out
    }

    pub fn to_markdown(&self) -> String {
        let mut out = format!(
            "# ISP Reliability Trace Report\n\n- Target: `{}`\n- Rounds: {}\n\n| Hop | IP | Sent | Loss % | Min ms | Avg ms | Max ms |\n| :--- | :--- | ---: | ---: | ---: | ---: | ---: |\n",
            self.target.replace('`', ""),
            self.rounds
        );
        for h in self.hops.values() {
            let fmt_opt = |v: Option<f64>| v.map_or("-".to_owned(), |n| format!("{n:.1}"));
            out.push_str(&format!(
                "| {} | `{}` | {} | {:.1}% | {} | {} | {} |\n",
                h.ttl,
                h.ip.replace('`', ""),
                h.sent,
                h.loss_pct(),
                fmt_opt(h.min_ms),
                fmt_opt(h.avg_ms),
                fmt_opt(h.max_ms),
            ));
        }
        out
    }
}

fn csv_cell(raw: &str) -> String {
    let safe = if raw.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{raw}")
    } else {
        raw.to_owned()
    };
    if safe.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

/// Nudges a foreground hex color toward white or black until WCAG contrast meets `min_ratio`.
pub fn auto_fix_contrast(fg_hex: &str, bg_hex: &str, min_ratio: f64) -> Option<String> {
    let fg = parse_hex_rgb(fg_hex)?;
    let bg = parse_hex_rgb(bg_hex)?;
    if contrast_ratio(fg, bg) >= min_ratio {
        return Some(format!("#{:02X}{:02X}{:02X}", fg.0, fg.1, fg.2));
    }
    let bg_lum = rel_luminance(bg);
    let target = if bg_lum < 0.5 {
        (255u8, 255u8, 255u8)
    } else {
        (10u8, 15u8, 20u8)
    };
    for step in 1..=20 {
        let t = step as f64 / 20.0;
        let cand = (
            lerp_u8(fg.0, target.0, t),
            lerp_u8(fg.1, target.1, t),
            lerp_u8(fg.2, target.2, t),
        );
        if contrast_ratio(cand, bg) >= min_ratio {
            return Some(format!("#{:02X}{:02X}{:02X}", cand.0, cand.1, cand.2));
        }
    }
    Some(format!("#{:02X}{:02X}{:02X}", target.0, target.1, target.2))
}

fn parse_hex_rgb(raw: &str) -> Option<(u8, u8, u8)> {
    let h = raw.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    Some((
        u8::from_str_radix(&h[0..2], 16).ok()?,
        u8::from_str_radix(&h[2..4], 16).ok()?,
        u8::from_str_radix(&h[4..6], 16).ok()?,
    ))
}

fn lerp_u8(a: u8, b: u8, t: f64) -> u8 {
    (f64::from(a) + (f64::from(b) - f64::from(a)) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn rel_luminance((r, g, b): (u8, u8, u8)) -> f64 {
    let lin = |c: u8| {
        let s = f64::from(c) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

fn contrast_ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let l1 = rel_luminance(a);
    let l2 = rel_luminance(b);
    let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocklist_matches_cidr_and_exact_ip() {
        let bl = IpBlocklist::from_csv("# test\n192.0.2.0/24,scanner\n198.51.100.9,suspicious\n");
        assert_eq!(bl.len(), 2);
        assert_eq!(bl.lookup("192.0.2.42"), Some("scanner"));
        assert_eq!(bl.lookup("198.51.100.9"), Some("suspicious"));
        assert_eq!(bl.lookup("203.0.113.1"), None);
    }

    #[test]
    fn firewall_rule_validates_ip_and_sanitizes_name() {
        let win = format_firewall_block_rule("198.51.100.9", "app; rm -rf", true).expect("win");
        assert!(win.contains("New-NetFirewallRule"));
        assert!(!win.contains(';'));
        let lin = format_firewall_block_rule("198.51.100.9", "curl", false).expect("linux");
        assert!(lin.contains("ufw deny out to 198.51.100.9"));
        assert!(format_firewall_block_rule("127.0.0.1", "x", true).is_err());
        assert!(format_firewall_block_rule("bad-ip", "x", true).is_err());
    }

    #[test]
    fn continuous_trace_aggregates_stats_and_escapes_csv() {
        let mut tr = ContinuousTrace::default();
        tr.reset("1.1.1.1");
        tr.push_round(&[
            (1, Some("192.168.1.1".to_owned()), Some(2.0)),
            (2, None, None),
        ]);
        tr.push_round(&[
            (1, Some("192.168.1.1".to_owned()), Some(6.0)),
            (2, Some("10.0.0.1".to_owned()), Some(20.0)),
        ]);
        assert_eq!(tr.rounds, 2);
        let h1 = &tr.hops[&1];
        assert_eq!((h1.sent, h1.lost), (2, 0));
        assert_eq!(h1.avg_ms, Some(4.0));
        let h2 = &tr.hops[&2];
        assert!((h2.loss_pct() - 50.0).abs() < 0.01);
        assert!(tr.to_csv().contains("1.1.1.1,2,1,192.168.1.1"));
        assert!(tr
            .to_markdown()
            .contains("| 1 | `192.168.1.1` | 2 | 0.0% |"));
    }

    #[test]
    fn auto_fix_contrast_reaches_wcag_aa() {
        let fixed = auto_fix_contrast("#4A5568", "#181D27", 4.5).expect("fixed");
        let fg = parse_hex_rgb(&fixed).expect("rgb");
        let bg = parse_hex_rgb("#181D27").expect("bg");
        assert!(contrast_ratio(fg, bg) >= 4.5);
    }
}
