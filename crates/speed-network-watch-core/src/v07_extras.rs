//! Pure v0.7.0 extended domain helpers (KISS, `#![forbid(unsafe_code)]`):
//! - Curated system UI & numeric font presets + font-name sanitizer
//! - Offline port & process glossary (`id`/`en`, Little Snitch-inspired)
//! - Connection protocol/country/host summary (Sniffnet-inspired)
//! - Voice/Gaming MOS-style quality grade (PingPlotter-inspired)
//! - Bandwidth spike detector for timeline markers (GlassWire-inspired)
//! - Download ETA calculator & billing cycle window (NetWorx-inspired)
//! - Wi-Fi roaming & signal history ring buffer
//! - In-app 3-step Crash & Log Wizard formatter
//! - Studio v3 snap-to-element smart guides

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::custom_assets::ShapeElement;
use crate::settings::Language;

pub const UI_FONT_PRESETS: &[&str] = &[
    "Segoe UI",
    "Inter",
    "Bahnschrift",
    "Trebuchet MS",
    "Calibri",
    "Verdana",
    "Georgia",
    "Tahoma",
    "Arial",
    "Liberation Sans",
];

pub const NUMERIC_FONT_PRESETS: &[&str] = &[
    "Consolas",
    "Cascadia Code",
    "JetBrains Mono",
    "Cascadia Mono",
    "Fira Code",
    "Source Code Pro",
    "Courier New",
    "DejaVu Sans Mono",
];

pub const MAX_ROAMING_EVENTS: usize = 200;
pub const MAX_SIGNAL_SAMPLES: usize = 120;

/// Sanitizes a user-supplied system font family name (rejects control chars & excessive length).
pub fn sanitize_user_font(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
        .take(48)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Plain-language explanation of common TCP/UDP ports (`id`/`en`, offline, zero telemetry).
pub fn describe_port(port: u16, proto: &str, lang: Language) -> Option<&'static str> {
    let is_id = matches!(lang, Language::Id);
    let is_udp = proto.eq_ignore_ascii_case("udp");
    let pair = match (port, is_udp) {
        (443, false) => ("Web aman (HTTPS)", "Encrypted web (HTTPS)"),
        (443, true) => ("Web cepat (QUIC/HTTP3)", "Fast web (QUIC/HTTP3)"),
        (80, _) => ("Web biasa (HTTP)", "Unencrypted web (HTTP)"),
        (53, _) => ("Lookup nama domain (DNS)", "Domain name lookup (DNS)"),
        (853, _) => ("DNS terenkripsi (DoT)", "Encrypted DNS (DoT)"),
        (123, true) => ("Sinkronisasi jam (NTP)", "Clock sync (NTP)"),
        (22, false) => ("Terminal aman (SSH)", "Secure shell (SSH)"),
        (21, false) => ("Transfer file (FTP)", "File transfer (FTP)"),
        (25 | 465 | 587, false) => ("Kirim email (SMTP)", "Outgoing email (SMTP)"),
        (110 | 995, false) => ("Terima email (POP3)", "Incoming email (POP3)"),
        (143 | 993, false) => ("Sinkron email (IMAP)", "Email sync (IMAP)"),
        (445, false) => ("Berbagi file LAN (SMB)", "LAN file sharing (SMB)"),
        (3389, _) => ("Remote Desktop (RDP)", "Remote Desktop (RDP)"),
        (5900, false) => ("Remote layar (VNC)", "Screen sharing (VNC)"),
        (3478 | 3479, true) => ("Panggilan suara/video (STUN)", "Voice/video call (STUN)"),
        (5222 | 5228, false) => ("Notifikasi/chat push", "Push notifications/chat"),
        (5353, true) => ("Temukan perangkat LAN (mDNS)", "Local discovery (mDNS)"),
        (1900, true) => (
            "Perangkat rumah/TV (SSDP)",
            "Smart TV/UPnP discovery (SSDP)",
        ),
        (67 | 68, true) => ("Alamat IP otomatis (DHCP)", "Auto IP assignment (DHCP)"),
        (51820, true) => ("Terowongan VPN (WireGuard)", "VPN tunnel (WireGuard)"),
        (1194, _) => ("Terowongan VPN (OpenVPN)", "VPN tunnel (OpenVPN)"),
        (6881..=6889, _) => ("Peer-to-peer (BitTorrent)", "Peer-to-peer (BitTorrent)"),
        (25565, _) => ("Server game (Minecraft)", "Game server (Minecraft)"),
        (27015..=27030, _) => ("Game Steam/Source", "Steam/Source gaming"),
        (3074, _) => ("Game Xbox/Multiplayer", "Xbox/multiplayer gaming"),
        (8080 | 8443, false) => ("Web/proxy lokal", "Alternate web/proxy"),
        (3306, false) => ("Database (MySQL)", "Database (MySQL)"),
        (5432, false) => ("Database (PostgreSQL)", "Database (PostgreSQL)"),
        (6379, false) => ("Cache lokal (Redis)", "Local cache (Redis)"),
        _ => return None,
    };
    Some(if is_id { pair.0 } else { pair.1 })
}

/// Plain-language explanation of common desktop/OS processes (`id`/`en`, offline).
pub fn describe_process(name: &str, lang: Language) -> Option<&'static str> {
    let lower = name.trim().to_ascii_lowercase();
    let is_id = matches!(lang, Language::Id);
    let pair = match lower.as_str() {
        "svchost.exe" => ("Layanan sistem Windows", "Windows system service host"),
        "msmpeng.exe" => ("Windows Defender antivirus", "Windows Defender antivirus"),
        "searchhost.exe" | "searchapp.exe" => ("Pencarian Windows", "Windows Search"),
        "explorer.exe" => ("File Explorer & Taskbar", "File Explorer & Taskbar"),
        "chrome.exe" => ("Browser Google Chrome", "Google Chrome browser"),
        "msedge.exe" => ("Browser Microsoft Edge", "Microsoft Edge browser"),
        "firefox.exe" => ("Browser Mozilla Firefox", "Mozilla Firefox browser"),
        "brave.exe" => ("Browser Brave", "Brave browser"),
        "discord.exe" => ("Chat & suara Discord", "Discord chat & voice"),
        "steam.exe" | "steamwebhelper.exe" => ("Platform game Steam", "Steam gaming client"),
        "spotify.exe" => ("Pemutar musik Spotify", "Spotify music client"),
        "code.exe" => ("Editor VS Code", "VS Code editor"),
        "onedrive.exe" => ("Sinkron cloud OneDrive", "OneDrive cloud sync"),
        "googledrivefs.exe" => ("Sinkron Google Drive", "Google Drive sync"),
        "system" => ("Kernel & jaringan Windows", "Windows kernel networking"),
        "curl" | "wget" => ("Alat unduh CLI", "CLI download tool"),
        _ => return None,
    };
    Some(if is_id { pair.0 } else { pair.1 })
}

/// Compact protocol, IP version, and top country/host summary for Active Connections.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConnectionsSummary {
    pub total: usize,
    pub tcp: usize,
    pub udp: usize,
    pub ipv4: usize,
    pub ipv6: usize,
    pub flagged: usize,
    pub top_countries: Vec<(String, usize)>,
    pub top_hosts: Vec<(String, usize)>,
}

/// Summarizes `(proto, remote_ip, country_code, flagged)` tuples into counts and Top-5 lists.
pub fn summarize_connections<'a>(
    rows: impl IntoIterator<Item = (&'a str, &'a str, &'a str, bool)>,
) -> ConnectionsSummary {
    let mut out = ConnectionsSummary::default();
    let mut countries: BTreeMap<String, usize> = BTreeMap::new();
    let mut hosts: BTreeMap<String, usize> = BTreeMap::new();
    for (proto, ip, cc, flagged) in rows {
        out.total += 1;
        if proto.eq_ignore_ascii_case("tcp") {
            out.tcp += 1;
        } else if proto.eq_ignore_ascii_case("udp") {
            out.udp += 1;
        }
        let clean_ip = ip.trim();
        if clean_ip.contains(':') {
            out.ipv6 += 1;
        } else if !clean_ip.is_empty() && clean_ip != "*" && clean_ip != "0.0.0.0" {
            out.ipv4 += 1;
        }
        if flagged {
            out.flagged += 1;
        }
        let cc_clean = cc.trim();
        if !cc_clean.is_empty() && cc_clean != "--" && cc_clean != "-" {
            *countries.entry(cc_clean.to_owned()).or_default() += 1;
        }
        if !clean_ip.is_empty() && clean_ip != "*" && clean_ip != "0.0.0.0" && clean_ip != "::" {
            *hosts.entry(clean_ip.to_owned()).or_default() += 1;
        }
    }
    out.top_countries = top_n(countries, 5);
    out.top_hosts = top_n(hosts, 5);
    out
}

fn top_n(map: BTreeMap<String, usize>, limit: usize) -> Vec<(String, usize)> {
    let mut list: Vec<(String, usize)> = map.into_iter().collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list.truncate(limit);
    list
}

/// Simplified ITU-T E-model MOS estimate mapped to an A-F Voice/Gaming grade.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QualityGrade {
    pub mos: f32,
    pub grade: &'static str,
    pub voice_ok: bool,
    pub gaming_ok: bool,
}

impl QualityGrade {
    pub fn label(self, lang: Language) -> &'static str {
        let is_id = matches!(lang, Language::Id);
        match self.grade {
            "A" if is_id => "Sangat Lancar (Call & Game)",
            "A" => "Crisp (Calls & Gaming)",
            "B" if is_id => "Lancar (Stabil)",
            "B" => "Good (Stable)",
            "C" if is_id => "Cukup (Sedikit Delay)",
            "C" => "Fair (Mild Delay)",
            "D" if is_id => "Kurang Stabil (Lag)",
            "D" => "Poor (Noticeable Lag)",
            _ if is_id => "Berat (Putus-putus)",
            _ => "Severe (Drops / Lag)",
        }
    }
}

pub fn compute_quality_grade(ping_ms: f64, jitter_ms: f64, loss_pct: f64) -> QualityGrade {
    let p = ping_ms.max(0.0);
    let j = jitter_ms.max(0.0);
    let l = loss_pct.clamp(0.0, 100.0);
    let eff = p + j * 2.0 + 10.0;
    let delay_penalty = if eff < 160.0 {
        eff / 40.0
    } else {
        (eff - 120.0) / 10.0
    };
    let r = (93.2 - delay_penalty - l * 2.5).clamp(0.0, 100.0);
    let mos = if r <= 0.0 {
        1.0
    } else {
        (1.0 + 0.035 * r + r * (r - 60.0) * (100.0 - r) * 7e-6).clamp(1.0, 4.5)
    } as f32;
    let grade = if mos >= 4.2 {
        "A"
    } else if mos >= 3.8 {
        "B"
    } else if mos >= 3.3 {
        "C"
    } else if mos >= 2.6 {
        "D"
    } else {
        "F"
    };
    QualityGrade {
        mos,
        grade,
        voice_ok: mos >= 3.6 && l < 2.0,
        gaming_ok: p <= 60.0 && j <= 15.0 && l < 1.0,
    }
}

/// Bandwidth spike marker detected from a sliding average baseline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeedSpike {
    pub index: usize,
    pub total_bps: u64,
    pub baseline_bps: u64,
}

pub fn detect_speed_spikes(samples_bps: &[u64], multiplier: f64, min_bps: u64) -> Vec<SpeedSpike> {
    if samples_bps.len() < 4 {
        return Vec::new();
    }
    let avg = samples_bps.iter().copied().map(|v| v as f64).sum::<f64>() / samples_bps.len() as f64;
    let threshold = (avg * multiplier.max(1.5)).max(min_bps as f64);
    samples_bps
        .iter()
        .enumerate()
        .filter_map(|(i, &bps)| {
            if bps as f64 >= threshold {
                Some(SpeedSpike {
                    index: i,
                    total_bps: bps,
                    baseline_bps: avg.round() as u64,
                })
            } else {
                None
            }
        })
        .collect()
}

/// Returns estimated download duration in seconds, or `None` if speed is zero.
pub fn estimate_download_eta_secs(bytes: u64, bps: u64) -> Option<u64> {
    if bytes == 0 {
        return Some(0);
    }
    if bps == 0 {
        return None;
    }
    Some(bytes.div_ceil(bps))
}

pub fn format_eta(secs: u64, lang: Language) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    let is_id = matches!(lang, Language::Id);
    if h >= 24 {
        let d = h / 24;
        let rem_h = h % 24;
        if is_id {
            format!("{d} hr {rem_h} j")
        } else {
            format!("{d}d {rem_h}h")
        }
    } else if h > 0 {
        if is_id {
            format!("{h} j {m} m")
        } else {
            format!("{h}h {m}m")
        }
    } else if m > 0 {
        if is_id {
            format!("{m} m {s} d")
        } else {
            format!("{m}m {s}s")
        }
    } else if is_id {
        format!("{s} dtk")
    } else {
        format!("{s}s")
    }
}

/// Returns `(cycle_start_day, days_remaining)` inside a 30-day cycle anchored to `billing_day`.
pub fn billing_cycle_window(today_day: u32, billing_day: u32) -> (u32, u32) {
    let b = billing_day.clamp(1, 28);
    let t = today_day.clamp(1, 31);
    if t >= b {
        (b, (30 + b).saturating_sub(t).max(1))
    } else {
        (b, b.saturating_sub(t).max(1))
    }
}

/// Single Wi-Fi roaming or significant signal/speed transition event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WifiRoamingEvent {
    pub timestamp: String,
    pub ssid: String,
    pub from_bssid: String,
    pub to_bssid: String,
    pub rssi_dbm: Option<i32>,
    pub link_mbps: Option<u32>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WifiSignalSample {
    pub timestamp: String,
    pub bssid: String,
    pub rssi_dbm: i32,
    pub link_mbps: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WifiRoamingLog {
    pub last_bssid: String,
    pub last_rssi: Option<i32>,
    pub last_link_mbps: Option<u32>,
    pub events: VecDeque<WifiRoamingEvent>,
    pub samples: VecDeque<WifiSignalSample>,
}

impl WifiRoamingLog {
    pub fn record(
        &mut self,
        timestamp: String,
        ssid: &str,
        bssid: &str,
        rssi_dbm: Option<i32>,
        link_mbps: Option<u32>,
    ) {
        let clean_bssid = bssid.trim();
        if clean_bssid.is_empty() {
            return;
        }
        let reason = if !self.last_bssid.is_empty() && self.last_bssid != clean_bssid {
            Some("roam".to_owned())
        } else if let (Some(prev), Some(now)) = (self.last_rssi, rssi_dbm) {
            if prev - now >= 12 {
                Some(format!("rssi_drop:{prev}->{now}"))
            } else {
                None
            }
        } else if let (Some(prev), Some(now)) = (self.last_link_mbps, link_mbps) {
            if prev > 20 && now * 4 <= prev * 3 {
                Some(format!("speed_drop:{prev}->{now}Mbps"))
            } else {
                None
            }
        } else {
            None
        };
        if let Some(reason) = reason {
            if self.events.len() >= MAX_ROAMING_EVENTS {
                self.events.pop_front();
            }
            self.events.push_back(WifiRoamingEvent {
                timestamp: timestamp.clone(),
                ssid: ssid.to_owned(),
                from_bssid: self.last_bssid.clone(),
                to_bssid: clean_bssid.to_owned(),
                rssi_dbm,
                link_mbps,
                reason,
            });
        }
        if let (Some(rssi), Some(mbps)) = (rssi_dbm, link_mbps) {
            if self.samples.len() >= MAX_SIGNAL_SAMPLES {
                self.samples.pop_front();
            }
            self.samples.push_back(WifiSignalSample {
                timestamp,
                bssid: clean_bssid.to_owned(),
                rssi_dbm: rssi,
                link_mbps: mbps,
            });
        }
        self.last_bssid = clean_bssid.to_owned();
        self.last_rssi = rssi_dbm;
        self.last_link_mbps = link_mbps;
    }
}

/// Guided 3-step Crash & Log Wizard state with `"Not sure"` default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrashCategory {
    #[default]
    NotSure,
    WidgetDisplay,
    SpeedTest,
    WifiOrNetwork,
    ThemeOrStudio,
    CrashOrFreeze,
}

impl CrashCategory {
    pub const ALL: [Self; 6] = [
        Self::NotSure,
        Self::WidgetDisplay,
        Self::SpeedTest,
        Self::WifiOrNetwork,
        Self::ThemeOrStudio,
        Self::CrashOrFreeze,
    ];

    pub fn label(self, lang: Language) -> &'static str {
        let is_id = matches!(lang, Language::Id);
        match self {
            Self::NotSure if is_id => "Tidak tahu (bantu cek log)",
            Self::NotSure => "Not sure (check log)",
            Self::WidgetDisplay if is_id => "Widget / Posisi",
            Self::WidgetDisplay => "Widget / Position",
            Self::SpeedTest => "Speed Test",
            Self::WifiOrNetwork if is_id => "Wi-Fi / Koneksi",
            Self::WifiOrNetwork => "Wi-Fi / Network",
            Self::ThemeOrStudio => "Theme / Studio",
            Self::CrashOrFreeze if is_id => "Crash / Macet",
            Self::CrashOrFreeze => "Crash / Freeze",
        }
    }
}

#[derive(Debug, Clone)]
pub struct CrashWizardState {
    pub step: u8,
    pub category: CrashCategory,
    pub happened_when: String,
    pub extra_note: String,
}

impl Default for CrashWizardState {
    fn default() -> Self {
        Self {
            step: 1,
            category: CrashCategory::NotSure,
            happened_when: "not-sure".to_owned(),
            extra_note: String::new(),
        }
    }
}

impl CrashWizardState {
    pub fn build_markdown(&self, version: &str, os_label: &str, redacted_log: &str) -> String {
        let note = if self.extra_note.trim().is_empty() {
            "(not provided)".to_owned()
        } else {
            self.extra_note.trim().chars().take(600).collect()
        };
        let snippet: String = redacted_log.lines().take(40).collect::<Vec<_>>().join("\n");
        format!(
            "### Summary\n- Area: {}\n- Happened when: {}\n- Version: `v{version}`\n- OS: {os_label}\n\n### Notes\n{note}\n\n### Redacted Log Excerpt\n```text\n{snippet}\n```\n",
            self.category.label(Language::En),
            self.happened_when.trim(),
        )
    }
}

/// Alignment guide lines emitted by Studio v3 smart snapping.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapResult {
    pub x: f32,
    pub y: f32,
    pub guide_x: Option<f32>,
    pub guide_y: Option<f32>,
}

/// Computes snap-to-canvas-center and snap-to-sibling edges/centers within `threshold` px.
pub fn compute_snap_guides(
    active_idx: usize,
    elements: &[ShapeElement],
    canvas_w: f32,
    canvas_h: f32,
    threshold: f32,
) -> Option<SnapResult> {
    let el = elements.get(active_idx)?;
    let (mut best_x, mut gx, mut best_dx) = (el.x, None, threshold + 0.01);
    let (mut best_y, mut gy, mut best_dy) = (el.y, None, threshold + 0.01);
    let mut xs = vec![0.0_f32, canvas_w * 0.5, canvas_w];
    let mut ys = vec![0.0_f32, canvas_h * 0.5, canvas_h];
    for (i, other) in elements.iter().enumerate() {
        if i != active_idx {
            xs.push(other.x);
            ys.push(other.y);
        }
    }
    for tx in xs {
        let d = (el.x - tx).abs();
        if d < best_dx {
            best_dx = d;
            best_x = tx;
            gx = Some(tx);
        }
    }
    for ty in ys {
        let d = (el.y - ty).abs();
        if d < best_dy {
            best_dy = d;
            best_y = ty;
            gy = Some(ty);
        }
    }
    Some(SnapResult {
        x: best_x.round(),
        y: best_y.round(),
        guide_x: gx,
        guide_y: gy,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_and_process_glossary_bilingual() {
        assert!(describe_port(443, "TCP", Language::Id)
            .unwrap()
            .contains("HTTPS"));
        assert!(describe_port(443, "UDP", Language::En)
            .unwrap()
            .contains("QUIC"));
        assert!(describe_port(61234, "TCP", Language::En).is_none());
        assert!(describe_process("MsMpEng.exe", Language::Id)
            .unwrap()
            .contains("Defender"));
        assert!(describe_process("unknown_app.exe", Language::En).is_none());
    }

    #[test]
    fn connection_summary_counts_and_tops() {
        let rows = [
            ("TCP", "1.1.1.1", "AU", false),
            ("TCP", "1.1.1.1", "AU", false),
            ("UDP", "2606:4700::1", "US", true),
        ];
        let s = summarize_connections(rows);
        assert_eq!(
            (s.total, s.tcp, s.udp, s.ipv4, s.ipv6, s.flagged),
            (3, 2, 1, 2, 1, 1)
        );
        assert_eq!(s.top_countries[0], ("AU".to_owned(), 2));
        assert_eq!(s.top_hosts[0], ("1.1.1.1".to_owned(), 2));
    }

    #[test]
    fn quality_grade_and_spikes_and_eta() {
        let good = compute_quality_grade(18.0, 2.0, 0.0);
        assert_eq!(good.grade, "A");
        assert!(good.gaming_ok && good.voice_ok);
        let bad = compute_quality_grade(240.0, 40.0, 12.0);
        assert!(matches!(bad.grade, "D" | "F"));
        assert!(!bad.gaming_ok);
        let spikes = detect_speed_spikes(&[100, 120, 110, 90, 900, 100], 2.0, 500);
        assert_eq!(spikes.len(), 1);
        assert_eq!(spikes[0].index, 4);
        assert_eq!(estimate_download_eta_secs(1000, 0), None);
        assert_eq!(estimate_download_eta_secs(1000, 250), Some(4));
        assert_eq!(format_eta(3665, Language::En), "1h 1m");
        assert_eq!(billing_cycle_window(10, 1), (1, 21));
    }

    #[test]
    fn wifi_roaming_log_detects_bssid_and_rssi_drop() {
        let mut log = WifiRoamingLog::default();
        log.record("10:00".into(), "Home", "aa:bb:cc:01", Some(-55), Some(866));
        log.record("10:01".into(), "Home", "aa:bb:cc:02", Some(-60), Some(866));
        log.record("10:02".into(), "Home", "aa:bb:cc:02", Some(-78), Some(400));
        assert_eq!(log.events.len(), 2);
        assert_eq!(log.events[0].reason, "roam");
        assert!(log.events[1].reason.starts_with("rssi_drop"));
    }

    #[test]
    fn wizard_and_snap_guides() {
        let wiz = CrashWizardState::default();
        let md = wiz.build_markdown("0.7.0", "Windows 11", "INFO ok\nERROR test");
        assert!(md.contains("Not sure"));
        assert!(md.contains("ERROR test"));
        let els = vec![
            ShapeElement {
                x: 98.0,
                y: 22.0,
                ..Default::default()
            },
            ShapeElement {
                x: 100.0,
                y: 40.0,
                ..Default::default()
            },
        ];
        let snap = compute_snap_guides(0, &els, 200.0, 50.0, 5.0).expect("snap");
        assert_eq!(snap.x, 100.0);
        assert_eq!(snap.guide_x, Some(100.0));
        assert_eq!(snap.y, 25.0);
        assert_eq!(snap.guide_y, Some(25.0));
    }
}
