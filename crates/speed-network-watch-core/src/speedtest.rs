//! Pure domain types and math for HTTP throughput speed tests.
//!
//! Separated from I/O so phase state, byte-cap guards, warmup exclusion, and
//! sliding-window rate smoothing are unit-testable with zero sockets.

#![forbid(unsafe_code)]

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::settings::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SpeedTestPhase {
    #[default]
    Idle,
    Ping,
    Download,
    Upload,
    Done,
    Cancelled,
    Failed,
}

impl SpeedTestPhase {
    pub fn label(self, lang: Language) -> &'static str {
        use Language::*;
        use SpeedTestPhase::*;
        match (self, lang) {
            (Idle, Id) => "Siap",
            (Idle, En) => "Ready",
            (Ping, Id) => "Mengukur latensi...",
            (Ping, En) => "Measuring latency...",
            (Download, Id) => "Tes unduh...",
            (Download, En) => "Download test...",
            (Upload, Id) => "Tes unggah...",
            (Upload, En) => "Upload test...",
            (Done, Id) => "Selesai",
            (Done, En) => "Completed",
            (Cancelled, Id) => "Dibatalkan",
            (Cancelled, En) => "Cancelled",
            (Failed, Id) => "Gagal",
            (Failed, En) => "Failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeedTestProgress {
    pub phase: SpeedTestPhase,
    pub bytes_transferred: u64,
    pub elapsed_ms: u64,
    /// Instantaneous smoothed speed in bytes/second (0 during Ping).
    pub current_bps: u64,
    /// Average speed excluding TCP slow-start warmup, in bytes/second.
    pub average_bps: u64,
    pub best_bps: u64,
    pub ping_ms: Option<f64>,
    #[serde(default)]
    pub ping_min_ms: Option<f64>,
    #[serde(default)]
    pub ping_max_ms: Option<f64>,
    #[serde(default)]
    pub ping_p95_ms: Option<f64>,
    #[serde(default)]
    pub ping_sent: u32,
    #[serde(default)]
    pub ping_received: u32,
    #[serde(default)]
    pub loaded_ping_ms: Option<f64>,
    #[serde(default)]
    pub download_loaded_ping_ms: Option<f64>,
    #[serde(default)]
    pub upload_loaded_ping_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub packet_loss_pct: Option<f64>,
    #[serde(default)]
    pub dns_lookup_ms: Option<f64>,
    #[serde(default)]
    pub ttfb_ms: Option<f64>,
    #[serde(default)]
    pub server_label: String,
    #[serde(default)]
    pub server_ip: Option<String>,
    #[serde(default)]
    pub server_pop: Option<String>,
    #[serde(default)]
    pub protocol: Option<String>,
    #[serde(default)]
    pub download_samples: Vec<u64>,
    #[serde(default)]
    pub upload_samples: Vec<u64>,
}

impl Default for SpeedTestProgress {
    fn default() -> Self {
        Self {
            phase: SpeedTestPhase::Idle,
            bytes_transferred: 0,
            elapsed_ms: 0,
            current_bps: 0,
            average_bps: 0,
            best_bps: 0,
            ping_ms: None,
            ping_min_ms: None,
            ping_max_ms: None,
            ping_p95_ms: None,
            ping_sent: 0,
            ping_received: 0,
            loaded_ping_ms: None,
            download_loaded_ping_ms: None,
            upload_loaded_ping_ms: None,
            jitter_ms: None,
            packet_loss_pct: None,
            dns_lookup_ms: None,
            ttfb_ms: None,
            server_label: String::new(),
            server_ip: None,
            server_pop: None,
            protocol: None,
            download_samples: Vec::new(),
            upload_samples: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SpeedTestResult {
    /// RFC 3339 UTC timestamp string (from `jiff::Timestamp::now()`), never a local ambiguous clock.
    pub started_at: String,
    pub duration_ms: u64,
    pub download_bps: u64,
    #[serde(default)]
    pub download_peak_bps: u64,
    #[serde(default)]
    pub download_bytes: u64,
    #[serde(default)]
    pub download_duration_ms: u64,
    pub upload_bps: u64,
    #[serde(default)]
    pub upload_peak_bps: u64,
    #[serde(default)]
    pub upload_bytes: u64,
    #[serde(default)]
    pub upload_duration_ms: u64,
    pub ping_ms: Option<f64>,
    #[serde(default)]
    pub ping_min_ms: Option<f64>,
    #[serde(default)]
    pub ping_max_ms: Option<f64>,
    #[serde(default)]
    pub ping_p95_ms: Option<f64>,
    #[serde(default)]
    pub ping_sent: u32,
    #[serde(default)]
    pub ping_received: u32,
    #[serde(default)]
    pub loaded_ping_ms: Option<f64>,
    #[serde(default)]
    pub download_loaded_ping_ms: Option<f64>,
    #[serde(default)]
    pub upload_loaded_ping_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub packet_loss_pct: Option<f64>,
    #[serde(default)]
    pub dns_lookup_ms: Option<f64>,
    #[serde(default)]
    pub ttfb_ms: Option<f64>,
    pub server_label: String,
    #[serde(default)]
    pub server_ip: Option<String>,
    #[serde(default)]
    pub server_pop: Option<String>,
    #[serde(default)]
    pub protocol: Option<String>,
    #[serde(default)]
    pub download_samples: Vec<u64>,
    #[serde(default)]
    pub upload_samples: Vec<u64>,
    pub cancelled: bool,
}

impl SpeedTestResult {
    pub fn download_mbps(&self) -> f64 {
        self.download_bps as f64 * 8.0 / 1_000_000.0
    }

    pub fn upload_mbps(&self) -> f64 {
        self.upload_bps as f64 * 8.0 / 1_000_000.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeedTestConfig {
    pub download_duration_ms: u64,
    pub upload_duration_ms: u64,
    /// Hard safety cap per direction (bytes) so unmetered-fast links or runaway loops stop.
    pub download_byte_cap: u64,
    pub upload_byte_cap: u64,
    pub upload_chunk_bytes: usize,
    pub ping_count: u32,
    pub request_timeout_ms: u64,
    /// Initial seconds excluded from final average to avoid penalizing TCP slow-start.
    pub warmup_ms: u64,
}

impl Default for SpeedTestConfig {
    fn default() -> Self {
        Self {
            download_duration_ms: 8_000,
            upload_duration_ms: 8_000,
            download_byte_cap: 256 * 1024 * 1024,
            upload_byte_cap: 256 * 1024 * 1024,
            upload_chunk_bytes: 256 * 1024,
            ping_count: 10,
            request_timeout_ms: 10_000,
            warmup_ms: 1_500,
        }
    }
}

impl SpeedTestConfig {
    pub fn validate(&mut self) {
        self.download_duration_ms = self.download_duration_ms.clamp(500, 60_000);
        self.upload_duration_ms = self.upload_duration_ms.clamp(500, 60_000);
        self.upload_chunk_bytes = self.upload_chunk_bytes.clamp(64 * 1024, 1024 * 1024);
        self.ping_count = self.ping_count.clamp(1, 30);
        self.request_timeout_ms = self.request_timeout_ms.clamp(1_000, 60_000);
        self.warmup_ms = self.warmup_ms.min(self.download_duration_ms / 2);
    }
}

/// Builds `(download_base, upload_base)` URLs from a validated base URL (no trailing slash).
/// Matches Cloudflare's public speed-test HTTP convention (`/__down?bytes=N`, `/__up`), which is
/// also trivial to emulate with a local loopback HTTP server.
pub fn endpoint_urls(base_url: &str) -> (String, String) {
    let trimmed = base_url.trim().trim_end_matches('/');
    (format!("{trimmed}/__down"), format!("{trimmed}/__up"))
}

/// Sliding-window instantaneous rate tracker in bytes per second.
pub struct SlidingRate {
    window: Duration,
    samples: VecDeque<(Instant, u64)>,
}

impl SlidingRate {
    pub fn new(window_ms: u64) -> Self {
        Self {
            window: Duration::from_millis(window_ms.max(100)),
            samples: VecDeque::new(),
        }
    }

    pub fn reset(&mut self) {
        self.samples.clear();
    }

    /// Records `(now, cumulative_bytes)` and returns `(delta_bytes / delta_t)` over the retained window.
    pub fn push(&mut self, now: Instant, cumulative_bytes: u64) -> u64 {
        if self.samples.back().is_some_and(|(t, _)| *t == now) {
            self.samples.pop_back();
        }
        self.samples.push_back((now, cumulative_bytes));
        let cutoff = now.checked_sub(self.window).unwrap_or(now);
        while self.samples.len() > 2 && self.samples.get(1).is_some_and(|(t, _)| *t <= cutoff) {
            self.samples.pop_front();
        }

        let Some(&(t_old, b_old)) = self.samples.front() else {
            return 0;
        };
        let dt = now.saturating_duration_since(t_old);
        if dt.is_zero() || cumulative_bytes < b_old {
            return 0;
        }
        let bytes = cumulative_bytes - b_old;
        let nanos = dt.as_nanos();
        if nanos == 0 {
            return 0;
        }
        (u128::from(bytes).saturating_mul(1_000_000_000) / nanos).min(u128::from(u64::MAX)) as u64
    }
}

/// Computes average bytes/sec over an elapsed duration, ignoring intervals after warmup when
/// the transfer ran long enough to reach steady state.
pub fn steady_state_bps(
    total_bytes: u64,
    total_elapsed: Duration,
    bytes_after_warmup: u64,
    elapsed_after_warmup: Duration,
) -> u64 {
    if !elapsed_after_warmup.is_zero() {
        let nanos = elapsed_after_warmup.as_nanos().max(1);
        return (u128::from(bytes_after_warmup).saturating_mul(1_000_000_000) / nanos)
            .min(u128::from(u64::MAX)) as u64;
    }
    if total_elapsed.is_zero() {
        return 0;
    }
    let nanos = total_elapsed.as_nanos().max(1);
    (u128::from(total_bytes).saturating_mul(1_000_000_000) / nanos).min(u128::from(u64::MAX)) as u64
}

/// Computes an interpolated percentile (`0.0..=1.0`, e.g. `0.95` for p95) over latency samples.
pub fn percentile_f64(values: &[f64], p: f64) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let clamped = p.clamp(0.0, 1.0);
    let idx = (clamped * (sorted.len() - 1) as f64).round() as usize;
    sorted.get(idx).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_urls_strip_trailing_slashes() {
        assert_eq!(
            endpoint_urls("https://speed.example.com/"),
            (
                "https://speed.example.com/__down".to_owned(),
                "https://speed.example.com/__up".to_owned()
            )
        );
        assert_eq!(
            endpoint_urls("http://127.0.0.1:8080/base/"),
            (
                "http://127.0.0.1:8080/base/__down".to_owned(),
                "http://127.0.0.1:8080/base/__up".to_owned()
            )
        );
    }

    #[test]
    fn config_validate_clamps_extremes() {
        let mut c = SpeedTestConfig {
            download_duration_ms: 1,
            upload_duration_ms: 999_999,
            upload_chunk_bytes: 1,
            ping_count: 0,
            request_timeout_ms: 10,
            warmup_ms: 999_999,
            ..SpeedTestConfig::default()
        };
        c.validate();
        assert_eq!(c.download_duration_ms, 500);
        assert_eq!(c.upload_duration_ms, 60_000);
        assert_eq!(c.upload_chunk_bytes, 64 * 1024);
        assert_eq!(c.ping_count, 1);
        assert!(c.warmup_ms <= c.download_duration_ms / 2);
    }

    #[test]
    fn sliding_rate_computes_recent_window_and_handles_same_instant() {
        let t0 = Instant::now();
        let mut sr = SlidingRate::new(1_000);
        sr.push(t0, 1_000);
        assert_eq!(
            sr.push(t0, 5_000),
            0,
            "same-timestamp samples never divide by zero"
        );
        let bps = sr.push(t0 + Duration::from_millis(500), 1_000_000);
        assert_eq!(bps, (995_000u128 * 1_000_000_000 / 500_000_000u128) as u64);
        // Pushing another sample at the same instant replaces the last sample (dedupe).
        let bps2 = sr.push(t0 + Duration::from_millis(500), 1_500_000);
        assert_eq!(
            bps2,
            (1_495_000u128 * 1_000_000_000 / 500_000_000u128) as u64
        );
    }

    #[test]
    fn steady_state_prefers_post_warmup_window() {
        let v = steady_state_bps(
            50_000_000,
            Duration::from_secs(10),
            40_000_000,
            Duration::from_millis(8_500),
        );
        assert_eq!(
            v,
            (40_000_000u128 * 1_000_000_000 / 8_500_000_000u128) as u64
        );
    }
}
