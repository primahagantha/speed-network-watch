//! Local-only usage accumulation and speed-test history persistence.
//!
//! Stored under the user's config directory as human-readable JSON. Nothing is uploaded anywhere.
//! Per-process network byte accounting requires ETW (admin) and is intentionally NOT fabricated here;
//! totals come from cumulative NIC octet deltas (`GetIfTable2`) via `RateTracker`-style baselining.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use speed_network_watch_core::speedtest::SpeedTestResult;

use crate::atomic_io::{atomic_write_json_with_backup, load_json_with_backup, AtomicIoError};

pub const MAX_TEST_HISTORY: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyUsage {
    /// Local calendar day `YYYY-MM-DD` supplied by the caller.
    pub date: String,
    pub download_bytes: u64,
    pub upload_bytes: u64,
}

impl DailyUsage {
    pub fn total_bytes(&self) -> u64 {
        self.download_bytes.saturating_add(self.upload_bytes)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageHistory {
    pub days: Vec<DailyUsage>,
    #[serde(default)]
    pub hourly: Vec<DailyUsage>,
    #[serde(default)]
    pub per_adapter: std::collections::BTreeMap<String, (u64, u64)>,
}

#[derive(Debug, Default)]
pub struct UsageTracker {
    pub history: UsageHistory,
    last_totals: Option<(u64, u64)>,
}

impl UsageTracker {
    pub fn load_from_file(path: &Path) -> Self {
        let mut history = load_json_with_backup::<UsageHistory>(path).unwrap_or_default();
        normalize_days(&mut history.days);
        Self {
            history,
            last_totals: None,
        }
    }

    /// Clears the cumulative octet baseline (call whenever monitored adapter selection changes so
    /// switching between Auto/Manual/All never logs a fake multi-GB usage spike).
    pub fn reset_baseline(&mut self) {
        self.last_totals = None;
    }

    /// Observes cumulative NIC octets; counter resets or decreases contribute 0 for that interval.
    pub fn observe(&mut self, today: &str, rx_total: u64, tx_total: u64, retention_days: u32) {
        if let Some((prx, ptx)) = self.last_totals {
            let drx = rx_total.saturating_sub(prx);
            let dtx = tx_total.saturating_sub(ptx);
            if drx > 0 || dtx > 0 {
                let pos = match self
                    .history
                    .days
                    .binary_search_by(|d| d.date.as_str().cmp(today))
                {
                    Ok(idx) => idx,
                    Err(idx) => {
                        self.history.days.insert(
                            idx,
                            DailyUsage {
                                date: today.to_owned(),
                                download_bytes: 0,
                                upload_bytes: 0,
                            },
                        );
                        idx
                    }
                };
                let entry = &mut self.history.days[pos];
                entry.download_bytes = entry.download_bytes.saturating_add(drx);
                entry.upload_bytes = entry.upload_bytes.saturating_add(dtx);
            }
        }
        self.last_totals = Some((rx_total, tx_total));
        self.prune(retention_days);
    }

    /// Records optional hourly (`YYYY-MM-DDTHH`) and adapter/profile breakdown alongside daily usage.
    pub fn observe_extended(
        &mut self,
        today: &str,
        hour_key: &str,
        profile_label: &str,
        rx_total: u64,
        tx_total: u64,
        retention_days: u32,
    ) {
        let prev = self.last_totals;
        self.observe(today, rx_total, tx_total, retention_days);
        if let Some((prx, ptx)) = prev {
            let drx = rx_total.saturating_sub(prx);
            let dtx = tx_total.saturating_sub(ptx);
            if drx > 0 || dtx > 0 {
                if let Some(last) = self.history.hourly.iter_mut().find(|h| h.date == hour_key) {
                    last.download_bytes = last.download_bytes.saturating_add(drx);
                    last.upload_bytes = last.upload_bytes.saturating_add(dtx);
                } else {
                    self.history.hourly.push(DailyUsage {
                        date: hour_key.to_owned(),
                        download_bytes: drx,
                        upload_bytes: dtx,
                    });
                    self.history.hourly.sort_by(|a, b| a.date.cmp(&b.date));
                    if self.history.hourly.len() > 48 {
                        let drop_n = self.history.hourly.len() - 48;
                        self.history.hourly.drain(0..drop_n);
                    }
                }
                let key = if profile_label.trim().is_empty() {
                    "Auto".to_owned()
                } else {
                    profile_label.trim().to_owned()
                };
                if self.history.per_adapter.len() < 24
                    || self.history.per_adapter.contains_key(&key)
                {
                    let entry = self.history.per_adapter.entry(key).or_insert((0, 0));
                    entry.0 = entry.0.saturating_add(drx);
                    entry.1 = entry.1.saturating_add(dtx);
                }
            }
        }
    }

    pub fn prune(&mut self, retention_days: u32) {
        let keep = retention_days.clamp(1, 365) as usize;
        if self.history.days.len() > keep {
            let drop_n = self.history.days.len() - keep;
            self.history.days.drain(0..drop_n);
        }
    }

    pub fn total_download_bytes(&self) -> u64 {
        self.history.days.iter().map(|d| d.download_bytes).sum()
    }

    pub fn total_upload_bytes(&self) -> u64 {
        self.history.days.iter().map(|d| d.upload_bytes).sum()
    }

    pub fn save_to_file(&self, path: &Path) -> Result<PathBuf, AtomicIoError> {
        atomic_write_json_with_backup(path, &self.history)
    }
}

fn normalize_days(days: &mut Vec<DailyUsage>) {
    days.sort_by(|a, b| a.date.cmp(&b.date));
    let mut merged: Vec<DailyUsage> = Vec::with_capacity(days.len());
    for d in days.drain(..) {
        if let Some(last) = merged.last_mut().filter(|last| last.date == d.date) {
            last.download_bytes = last.download_bytes.saturating_add(d.download_bytes);
            last.upload_bytes = last.upload_bytes.saturating_add(d.upload_bytes);
        } else {
            merged.push(d);
        }
    }
    *days = merged;
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TestHistory {
    pub entries: Vec<SpeedTestResult>,
}

impl TestHistory {
    pub fn load_from_file(path: &Path) -> Self {
        load_json_with_backup::<Self>(path).unwrap_or_default()
    }

    pub fn push(&mut self, result: SpeedTestResult) {
        self.entries.insert(0, result);
        self.entries.truncate(MAX_TEST_HISTORY);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn save_to_file(&self, path: &Path) -> Result<PathBuf, AtomicIoError> {
        atomic_write_json_with_backup(path, self)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OutageLog {
    pub entries: Vec<speed_network_watch_core::diagnostics::OutageRecord>,
}

impl OutageLog {
    pub fn load_from_file(path: &Path) -> Self {
        load_json_with_backup::<Self>(path).unwrap_or_default()
    }

    pub fn push(&mut self, entry: speed_network_watch_core::diagnostics::OutageRecord) {
        self.entries.insert(0, entry);
        self.entries.truncate(100);
    }

    pub fn save_to_file(&self, path: &Path) -> Result<PathBuf, AtomicIoError> {
        atomic_write_json_with_backup(path, self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_tracker_handles_baseline_and_reset() {
        let mut u = UsageTracker::default();
        u.observe("2026-12-24", 10_000, 5_000, 30);
        assert_eq!(u.total_download_bytes(), 0, "baseline contributes zero");
        u.observe("2026-12-24", 12_500, 5_200, 30);
        assert_eq!(u.total_download_bytes(), 2_500);
        assert_eq!(u.total_upload_bytes(), 200);
        u.observe("2026-12-24", 100, 10, 30);
        assert_eq!(
            u.total_download_bytes(),
            2_500,
            "counter reset never subtracts usage"
        );
        u.observe("2026-12-25", 600, 60, 30);
        assert_eq!(u.history.days.len(), 2);
    }

    #[test]
    fn retention_and_history_cap_enforced() {
        let mut u = UsageTracker::default();
        let mut totals = 0u64;
        for day in 1..=40 {
            totals += 1_000;
            u.observe(&format!("2026-02-{day:02}"), totals, 0, 7);
        }
        assert_eq!(u.history.days.len(), 7);

        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("test-history.json");
        let mut h = TestHistory::default();
        let r = SpeedTestResult {
            started_at: "2026-12-24T00:00:00Z".to_owned(),
            duration_ms: 1000,
            download_bps: 125_000,
            upload_bps: 62_500,
            ping_ms: Some(10.0),
            loaded_ping_ms: None,
            jitter_ms: Some(1.0),
            packet_loss_pct: Some(0.0),
            server_label: "unit-test".to_owned(),
            cancelled: false,
            ..Default::default()
        };
        for _ in 0..250 {
            h.push(r.clone());
        }
        assert_eq!(h.entries.len(), MAX_TEST_HISTORY);
        h.save_to_file(&path).unwrap();
        let loaded = TestHistory::load_from_file(&path);
        assert_eq!(loaded.entries.len(), MAX_TEST_HISTORY);
    }

    #[test]
    fn unsorted_duplicate_days_merge_on_load_and_baseline_resets() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("usage.json");
        let raw = r#"{"days":[
            {"date":"2026-12-25","download_bytes":200,"upload_bytes":20},
            {"date":"2026-12-24","download_bytes":100,"upload_bytes":10},
            {"date":"2026-12-24","download_bytes":50,"upload_bytes":5}
        ]}"#;
        std::fs::write(&path, raw).unwrap();
        let mut tracker = UsageTracker::load_from_file(&path);
        assert_eq!(tracker.history.days.len(), 2);
        assert_eq!(tracker.history.days[0].date, "2026-12-24");
        assert_eq!(tracker.history.days[0].download_bytes, 150);
        assert_eq!(tracker.history.days[0].upload_bytes, 15);

        tracker.observe("2026-12-25", 10_000, 0, 30);
        tracker.reset_baseline();
        tracker.observe("2026-12-25", 99_000_000, 0, 30);
        assert_eq!(tracker.history.days[1].download_bytes, 200);
    }

    #[test]
    fn usage_history_and_outage_log_recover_from_backup() {
        let tmp = tempfile::tempdir().unwrap();

        let usage_path = tmp.path().join("usage.json");
        let mut u = UsageTracker::default();
        u.observe("2026-12-24", 100, 50, 30);
        u.observe("2026-12-24", 1_100, 250, 30);
        u.save_to_file(&usage_path).unwrap();
        u.observe("2026-12-24", 2_100, 450, 30);
        u.save_to_file(&usage_path).unwrap();
        std::fs::write(&usage_path, b"not-json").unwrap();
        let recovered_u = UsageTracker::load_from_file(&usage_path);
        assert_eq!(recovered_u.total_download_bytes(), 1_000);

        let tests_path = tmp.path().join("speedtests.json");
        let mut th = TestHistory::default();
        th.push(SpeedTestResult {
            started_at: "2026-12-24T00:00:00Z".to_owned(),
            server_label: "first".to_owned(),
            ..Default::default()
        });
        th.save_to_file(&tests_path).unwrap();
        th.push(SpeedTestResult {
            started_at: "2026-12-24T01:00:00Z".to_owned(),
            server_label: "second".to_owned(),
            ..Default::default()
        });
        th.save_to_file(&tests_path).unwrap();
        std::fs::write(&tests_path, b"{broken").unwrap();
        let recovered_th = TestHistory::load_from_file(&tests_path);
        assert_eq!(recovered_th.entries.len(), 1);
        assert_eq!(recovered_th.entries[0].server_label, "first");

        let outage_path = tmp.path().join("outages.json");
        let mut ol = OutageLog::default();
        ol.push(speed_network_watch_core::diagnostics::OutageRecord {
            started_at: "2026-12-24T00:00:00Z".to_owned(),
            target: "192.0.2.1".to_owned(),
            note: "first".to_owned(),
        });
        ol.save_to_file(&outage_path).unwrap();
        ol.push(speed_network_watch_core::diagnostics::OutageRecord {
            started_at: "2026-12-24T00:05:00Z".to_owned(),
            target: "192.0.2.1".to_owned(),
            note: "second".to_owned(),
        });
        ol.save_to_file(&outage_path).unwrap();
        std::fs::write(&outage_path, b"corrupted").unwrap();
        let recovered_ol = OutageLog::load_from_file(&outage_path);
        assert_eq!(recovered_ol.entries.len(), 1);
        assert_eq!(recovered_ol.entries[0].note, "first");
    }
}
