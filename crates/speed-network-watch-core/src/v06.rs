//! Pure v0.6.0 domain modules:
//! - Alert thresholds & opt-in webhook URL validation
//! - Offline IPv4 GeoIP CSV/CIDR lookup (zero network downloads)
//! - Connection history ring buffer (24h retention cap)
//! - Multi-monitor widget anchor persistence
//! - Quick profile presets (`Gaming`, `Work`, `BatterySaver`, `Streaming`, `Minimal`)

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, VecDeque};
use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};

use crate::settings::{AppSettings, AppSkin, WidgetLayout};

pub const MAX_CONNECTION_HISTORY_ENTRIES: usize = 240;
pub const CONNECTION_HISTORY_MAX_AGE_SECS: u64 = 86_400;
pub const MAX_GEOIP_RULES: usize = 250_000;

/// Built-in quick profiles combining skin, widget shape, and polling cadence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AppProfile {
    Gaming,
    Work,
    BatterySaver,
    Streaming,
    Minimal,
}

impl AppProfile {
    pub const ALL: &'static [AppProfile] = &[
        AppProfile::Gaming,
        AppProfile::Work,
        AppProfile::BatterySaver,
        AppProfile::Streaming,
        AppProfile::Minimal,
    ];

    pub fn label(self) -> &'static str {
        match self {
            AppProfile::Gaming => "Gaming",
            AppProfile::Work => "Work",
            AppProfile::BatterySaver => "Battery Saver",
            AppProfile::Streaming => "Streaming",
            AppProfile::Minimal => "Minimal",
        }
    }

    pub fn apply_to(self, s: &mut AppSettings) {
        s.active_profile = Some(self);
        match self {
            AppProfile::Gaming => {
                s.app_skin = AppSkin::Graphite;
                s.widget.layout = WidgetLayout::Capsule;
                s.widget.refresh_interval_ms = 500;
                s.widget.hide_in_fullscreen = true;
                s.widget.show_sys_metrics = true;
                s.battery_saver_auto = false;
            }
            AppProfile::Work => {
                s.app_skin = AppSkin::Paper;
                s.widget.layout = WidgetLayout::TwoRow;
                s.widget.refresh_interval_ms = 1_000;
                s.widget.hide_in_fullscreen = false;
                s.widget.show_sys_metrics = false;
                s.battery_saver_auto = true;
            }
            AppProfile::BatterySaver => {
                s.widget.refresh_interval_ms = 5_000;
                s.widget.sparkline = false;
                s.widget.show_sys_metrics = false;
                s.battery_saver_auto = true;
            }
            AppProfile::Streaming => {
                s.app_skin = AppSkin::Mono;
                s.widget.layout = WidgetLayout::TaskbarStrip;
                s.widget.refresh_interval_ms = 1_000;
                s.widget.sparkline = true;
                s.widget.show_sys_metrics = true;
                s.battery_saver_auto = false;
            }
            AppProfile::Minimal => {
                s.widget.layout = WidgetLayout::Ticker;
                s.widget.refresh_interval_ms = 2_000;
                s.widget.show_header = false;
                s.widget.sparkline = false;
                s.widget.show_sys_metrics = false;
            }
        }
    }
}

/// Threshold and anomaly alert configuration (opt-in webhook strictly off by default).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AlertConfig {
    pub enabled: bool,
    pub min_download_bps: Option<u64>,
    pub max_ping_ms: Option<f64>,
    pub max_packet_loss_pct: Option<f64>,
    pub max_ram_pct: Option<f32>,
    pub max_gpu_pct: Option<f32>,
    pub cooldown_secs: u64,
    pub webhook_enabled: bool,
    pub webhook_url: String,
}

impl Default for AlertConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            min_download_bps: None,
            max_ping_ms: Some(150.0),
            max_packet_loss_pct: Some(5.0),
            max_ram_pct: Some(92.0),
            max_gpu_pct: None,
            cooldown_secs: 120,
            webhook_enabled: false,
            webhook_url: String::new(),
        }
    }
}

impl AlertConfig {
    pub fn sanitize(&mut self) {
        self.cooldown_secs = self.cooldown_secs.clamp(15, 3_600);
        self.webhook_url = self.webhook_url.trim().to_owned();
        if self.webhook_enabled && validate_webhook_url(&self.webhook_url).is_err() {
            self.webhook_enabled = false;
        }
    }
}

/// Validates an opt-in user webhook URL: requires `http://` or `https://`, rejects credentials,
/// whitespace, and control characters.
pub fn validate_webhook_url(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("webhook URL is empty");
    }
    if trimmed.len() > 512 {
        return Err("webhook URL exceeds 512 characters");
    }
    if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("webhook URL must not contain whitespace or control characters");
    }
    let rest = if let Some(r) = trimmed.strip_prefix("https://") {
        r
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        r
    } else {
        return Err("webhook URL must start with https:// or http://");
    };
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() {
        return Err("webhook URL is missing host");
    }
    if authority.contains('@') {
        return Err("webhook URL must not embed credentials");
    }
    Ok(trimmed.to_owned())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlertSample {
    pub now_secs: u64,
    pub download_bps: u64,
    pub ping_ms: Option<f64>,
    pub packet_loss_pct: Option<f64>,
    pub ram_pct: Option<f32>,
    pub gpu_pct: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlertEvent {
    pub kind: String,
    pub message: String,
    pub ts_secs: u64,
}

#[derive(Debug, Default)]
pub struct AlertEvaluator {
    last_fired: BTreeMap<&'static str, u64>,
}

impl AlertEvaluator {
    pub fn evaluate(&mut self, cfg: &AlertConfig, sample: &AlertSample) -> Vec<AlertEvent> {
        if !cfg.enabled {
            return Vec::new();
        }
        let cooldown = cfg.cooldown_secs.clamp(15, 3_600);
        let mut out = Vec::new();

        let mut check = |key: &'static str, msg: String| {
            let allow = self
                .last_fired
                .get(key)
                .map(|&prev| sample.now_secs.saturating_sub(prev) >= cooldown)
                .unwrap_or(true);
            if allow {
                self.last_fired.insert(key, sample.now_secs);
                out.push(AlertEvent {
                    kind: key.to_owned(),
                    message: msg,
                    ts_secs: sample.now_secs,
                });
            }
        };

        if let Some(min_bps) = cfg.min_download_bps {
            if min_bps > 0 && sample.download_bps < min_bps {
                check(
                    "low_download",
                    format!(
                        "Download fell below threshold ({} B/s < {} B/s)",
                        sample.download_bps, min_bps
                    ),
                );
            }
        }
        if let (Some(max_ping), Some(ping)) = (cfg.max_ping_ms, sample.ping_ms) {
            if ping > max_ping {
                check(
                    "high_ping",
                    format!("Ping spike detected ({ping:.1} ms > {max_ping:.1} ms)"),
                );
            }
        }
        if let (Some(max_loss), Some(loss)) = (cfg.max_packet_loss_pct, sample.packet_loss_pct) {
            if loss > max_loss {
                check(
                    "packet_loss",
                    format!("Packet loss spike ({loss:.1}% > {max_loss:.1}%)"),
                );
            }
        }
        if let (Some(max_ram), Some(ram)) = (cfg.max_ram_pct, sample.ram_pct) {
            if ram > max_ram {
                check(
                    "high_ram",
                    format!("RAM usage high ({ram:.0}% > {max_ram:.0}%)"),
                );
            }
        }
        if let (Some(max_gpu), Some(gpu)) = (cfg.max_gpu_pct, sample.gpu_pct) {
            if gpu > max_gpu {
                check(
                    "high_gpu",
                    format!("GPU usage high ({gpu:.0}% > {max_gpu:.0}%)"),
                );
            }
        }
        out
    }
}

/// Offline IPv4 GeoIP country lookup table loaded strictly from a user-provided local file.
/// Supports `cidr,CC` (e.g. `1.1.1.0/24,AU`) and `start_ip,end_ip,CC` CSV rows.
#[derive(Debug, Clone, Default)]
pub struct GeoIpTable {
    ranges: Vec<(u32, u32, [u8; 2])>,
}

impl GeoIpTable {
    pub fn from_csv(text: &str) -> Self {
        let mut ranges = Vec::new();
        for line in text.lines() {
            if ranges.len() >= MAX_GEOIP_RULES {
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let cols: Vec<&str> = trimmed
                .split(',')
                .map(|c| c.trim().trim_matches('"'))
                .collect();
            let parsed = match cols.as_slice() {
                [cidr, cc, ..] if cidr.contains('/') => {
                    parse_cidr_v4(cidr).and_then(|(s, e)| Some((s, e, parse_cc(cc)?)))
                }
                [start, end, cc, ..] => {
                    let s = start.parse::<Ipv4Addr>().ok().map(u32::from);
                    let e = end.parse::<Ipv4Addr>().ok().map(u32::from);
                    match (s, e, parse_cc(cc)) {
                        (Some(s), Some(e), Some(code)) if s <= e => Some((s, e, code)),
                        _ => None,
                    }
                }
                _ => None,
            };
            if let Some(entry) = parsed {
                ranges.push(entry);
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

    pub fn lookup_str(&self, ip: &str) -> Option<String> {
        let addr = ip.trim().parse::<Ipv4Addr>().ok()?;
        let val = u32::from(addr);
        // Binary search last range with start <= val, then scan a short window for overlapping CIDRs.
        let idx = self.ranges.partition_point(|r| r.0 <= val);
        if idx == 0 {
            return None;
        }
        let lower = idx.saturating_sub(8);
        for &(s, e, cc) in self.ranges[lower..idx].iter().rev() {
            if s <= val && val <= e {
                return Some(String::from_utf8_lossy(&cc).into_owned());
            }
        }
        None
    }
}

fn parse_cc(raw: &str) -> Option<[u8; 2]> {
    let b = raw.trim().as_bytes();
    if b.len() == 2 && b[0].is_ascii_alphabetic() && b[1].is_ascii_alphabetic() {
        Some([b[0].to_ascii_uppercase(), b[1].to_ascii_uppercase()])
    } else {
        None
    }
}

fn parse_cidr_v4(raw: &str) -> Option<(u32, u32)> {
    let (ip_s, prefix_s) = raw.split_once('/')?;
    let ip = u32::from(ip_s.trim().parse::<Ipv4Addr>().ok()?);
    let prefix: u32 = prefix_s.trim().parse().ok()?;
    if prefix > 32 {
        return None;
    }
    let mask = if prefix == 0 {
        0
    } else {
        u32::MAX << (32 - prefix)
    };
    let start = ip & mask;
    let end = start | !mask;
    Some((start, end))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionSnapshot {
    pub ts_secs: u64,
    pub total_connections: usize,
    pub remote_endpoints: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectionHistory {
    pub entries: VecDeque<ConnectionSnapshot>,
}

impl ConnectionHistory {
    pub fn record(
        &mut self,
        ts_secs: u64,
        total_connections: usize,
        mut remote_endpoints: Vec<String>,
    ) {
        remote_endpoints.sort();
        remote_endpoints.dedup();
        remote_endpoints.truncate(40);
        self.entries.push_back(ConnectionSnapshot {
            ts_secs,
            total_connections,
            remote_endpoints,
        });
        let cutoff = ts_secs.saturating_sub(CONNECTION_HISTORY_MAX_AGE_SECS);
        while self.entries.front().is_some_and(|e| {
            e.ts_secs < cutoff || self.entries.len() > MAX_CONNECTION_HISTORY_ENTRIES
        }) {
            self.entries.pop_front();
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorAnchor {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MultiMonitorAnchors {
    pub by_topology: BTreeMap<String, MonitorAnchor>,
}

impl MultiMonitorAnchors {
    pub fn save(&mut self, topology_key: impl Into<String>, x: i32, y: i32) {
        if self.by_topology.len() >= 16 {
            if let Some(first) = self.by_topology.keys().next().cloned() {
                self.by_topology.remove(&first);
            }
        }
        self.by_topology
            .insert(topology_key.into(), MonitorAnchor { x, y });
    }

    pub fn resolve_clamped(
        &self,
        topology_key: &str,
        bounds_left: i32,
        bounds_top: i32,
        bounds_right: i32,
        bounds_bottom: i32,
        widget_w: i32,
        widget_h: i32,
    ) -> Option<(i32, i32)> {
        let a = self.by_topology.get(topology_key)?;
        let max_x = (bounds_right - widget_w).max(bounds_left);
        let max_y = (bounds_bottom - widget_h).max(bounds_top);
        Some((a.x.clamp(bounds_left, max_x), a.y.clamp(bounds_top, max_y)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webhook_url_rejects_credentials_and_bad_schemes() {
        assert!(validate_webhook_url("https://hooks.example.com/snw").is_ok());
        assert!(validate_webhook_url("http://127.0.0.1:8080/hook").is_ok());
        assert!(validate_webhook_url("https://user:pass@example.com/hook").is_err());
        assert!(validate_webhook_url("ftp://example.com/hook").is_err());
        assert!(validate_webhook_url("https://example.com/bad url").is_err());
    }

    #[test]
    fn alert_evaluator_respects_cooldown() {
        let cfg = AlertConfig {
            enabled: true,
            max_ping_ms: Some(100.0),
            cooldown_secs: 60,
            ..Default::default()
        };
        let mut ev = AlertEvaluator::default();
        let s1 = AlertSample {
            now_secs: 100,
            download_bps: 1000,
            ping_ms: Some(250.0),
            packet_loss_pct: None,
            ram_pct: None,
            gpu_pct: None,
        };
        assert_eq!(ev.evaluate(&cfg, &s1).len(), 1);
        let mut s2 = s1.clone();
        s2.now_secs = 130;
        assert!(ev.evaluate(&cfg, &s2).is_empty());
        s2.now_secs = 165;
        assert_eq!(ev.evaluate(&cfg, &s2).len(), 1);
    }

    #[test]
    fn geoip_table_matches_cidr_and_range() {
        let tbl =
            GeoIpTable::from_csv("# comment\n192.0.2.0/24,US\n198.51.100.10,198.51.100.20,ID\n");
        assert_eq!(tbl.len(), 2);
        assert_eq!(tbl.lookup_str("192.0.2.55").as_deref(), Some("US"));
        assert_eq!(tbl.lookup_str("198.51.100.15").as_deref(), Some("ID"));
        assert_eq!(tbl.lookup_str("203.0.113.1"), None);
    }

    #[test]
    fn connection_history_and_monitor_anchors_bound_safely() {
        let mut h = ConnectionHistory::default();
        h.record(
            100,
            3,
            vec!["198.51.100.1:443".to_owned(), "198.51.100.1:443".to_owned()],
        );
        h.record(90_000, 2, vec!["192.0.2.1:443".to_owned()]);
        assert_eq!(h.len(), 1);
        assert_eq!(h.entries[0].remote_endpoints.len(), 1);

        let mut ma = MultiMonitorAnchors::default();
        ma.save("1920x1080", 3000, 2000);
        assert_eq!(
            ma.resolve_clamped("1920x1080", 0, 0, 1920, 1080, 200, 60),
            Some((1720, 1020))
        );
    }

    #[test]
    fn profiles_apply_clean_settings() {
        let mut s = AppSettings::default();
        AppProfile::Gaming.apply_to(&mut s);
        assert_eq!(s.active_profile, Some(AppProfile::Gaming));
        assert_eq!(s.widget.refresh_interval_ms, 500);
        AppProfile::BatterySaver.apply_to(&mut s);
        assert_eq!(s.widget.refresh_interval_ms, 5_000);
        assert!(s.battery_saver_auto);
    }
}
