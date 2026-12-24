//! Counter delta -> byte/s rate math. Exact integer arithmetic (`u128` nanos) avoids float drift.
//!
//! Handles three real-world traps that naive meters get wrong:
//! 1. First observation of an interface establishes a baseline only (never divides cumulative
//!    since-boot bytes by a tiny interval).
//! 2. Counter resets (NIC reconnect, driver reload, value < previous) produce 0 B/s for that tick.
//! 3. Zero elapsed time never divides by zero.

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::adapter::AdapterSnapshot;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rate {
    pub download_bps: u64,
    pub upload_bps: u64,
    pub reset_detected: bool,
}

pub fn compute_rate(
    prev_rx: u64,
    prev_tx: u64,
    prev_at: Instant,
    curr_rx: u64,
    curr_tx: u64,
    curr_at: Instant,
) -> Rate {
    let elapsed = curr_at.saturating_duration_since(prev_at);
    if elapsed.is_zero() {
        return Rate {
            download_bps: 0,
            upload_bps: 0,
            reset_detected: false,
        };
    }
    if curr_rx < prev_rx || curr_tx < prev_tx {
        return Rate {
            download_bps: 0,
            upload_bps: 0,
            reset_detected: true,
        };
    }
    Rate {
        download_bps: per_second(curr_rx - prev_rx, elapsed),
        upload_bps: per_second(curr_tx - prev_tx, elapsed),
        reset_detected: false,
    }
}

fn per_second(delta_bytes: u64, elapsed: Duration) -> u64 {
    let nanos = elapsed.as_nanos();
    if nanos == 0 {
        return 0;
    }
    let scaled = u128::from(delta_bytes).saturating_mul(1_000_000_000);
    (scaled / nanos).min(u128::from(u64::MAX)) as u64
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeedSample {
    pub download_bps: u64,
    pub upload_bps: u64,
    pub resets: usize,
}

#[derive(Debug, Default)]
pub struct RateTracker {
    last_at: Option<Instant>,
    last_counters: HashMap<String, (u64, u64)>,
}

impl RateTracker {
    /// Computes aggregate speed for the given `selected_ids` across consecutive ticks.
    pub fn update(
        &mut self,
        adapters: &[AdapterSnapshot],
        selected_ids: &[String],
        now: Instant,
    ) -> SpeedSample {
        let mut out = SpeedSample {
            download_bps: 0,
            upload_bps: 0,
            resets: 0,
        };

        for adapter in adapters {
            if !selected_ids.contains(&adapter.id) {
                continue;
            }
            let current = (adapter.rx_bytes, adapter.tx_bytes);
            if let (Some(prev_at), Some(&(prev_rx, prev_tx))) =
                (self.last_at, self.last_counters.get(&adapter.id))
            {
                let r = compute_rate(prev_rx, prev_tx, prev_at, current.0, current.1, now);
                out.download_bps = out.download_bps.saturating_add(r.download_bps);
                out.upload_bps = out.upload_bps.saturating_add(r.upload_bps);
                out.resets += usize::from(r.reset_detected);
            }
            // New interface (or first tick): store baseline without emitting a bogus burst.
        }

        self.last_at = Some(now);
        self.last_counters
            .retain(|id, _| adapters.iter().any(|a| &a.id == id));
        for adapter in adapters {
            if let Some(slot) = self.last_counters.get_mut(&adapter.id) {
                *slot = (adapter.rx_bytes, adapter.tx_bytes);
            } else {
                self.last_counters
                    .insert(adapter.id.clone(), (adapter.rx_bytes, adapter.tx_bytes));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapter(id: &str, rx: u64, tx: u64) -> AdapterSnapshot {
        AdapterSnapshot {
            id: id.to_owned(),
            index: 1,
            name: id.to_owned(),
            description: String::new(),
            kind: super::super::adapter::AdapterKind::Ethernet,
            is_up: true,
            link_speed_bps: 1_000_000_000,
            rx_bytes: rx,
            tx_bytes: tx,
            mac: None,
            is_default_route: true,
        }
    }

    #[test]
    fn first_sample_is_baseline_zero() {
        let t0 = Instant::now();
        let mut tracker = RateTracker::default();
        let s = tracker.update(&[adapter("a", 9_000_000_000, 0)], &["a".into()], t0);
        assert_eq!(s.download_bps, 0);
        let t1 = t0 + Duration::from_millis(1000);
        let s = tracker.update(&[adapter("a", 9_001_000_000, 500_000)], &["a".into()], t1);
        assert_eq!(s.download_bps, 1_000_000);
        assert_eq!(s.upload_bps, 500_000);
    }

    #[test]
    fn fractional_interval_is_exact() {
        let t0 = Instant::now();
        let r = compute_rate(0, 0, t0, 250_000, 0, t0 + Duration::from_millis(500));
        assert_eq!(r.download_bps, 500_000);
    }

    #[test]
    fn counter_reset_and_zero_elapsed_safe() {
        let t0 = Instant::now();
        let r = compute_rate(1000, 10, t0, 5, 20, t0 + Duration::from_secs(1));
        assert!(r.reset_detected);
        assert_eq!(r.download_bps, 0);
        let z = compute_rate(0, 0, t0, 10, 10, t0);
        assert_eq!(z.download_bps, 0);
    }

    #[test]
    fn newly_added_adapter_does_not_burst_into_all_mode() {
        let t0 = Instant::now();
        let mut tracker = RateTracker::default();
        tracker.update(&[adapter("a", 1000, 0)], &["a".into(), "b".into()], t0);
        let t1 = t0 + Duration::from_secs(1);
        let s = tracker.update(
            &[adapter("a", 2000, 0), adapter("b", 5_000_000_000, 0)],
            &["a".into(), "b".into()],
            t1,
        );
        // Only 'a' had a baseline; 'b' is baselined now without flooding 5 GB/s.
        assert_eq!(s.download_bps, 1000);
    }

    #[test]
    fn removed_adapter_is_pruned_and_steady_state_tracks_cleanly() {
        let t0 = Instant::now();
        let mut tracker = RateTracker::default();
        tracker.update(&[adapter("a", 0, 0), adapter("b", 0, 0)], &["a".into()], t0);
        let t1 = t0 + Duration::from_secs(1);
        let s1 = tracker.update(&[adapter("a", 1000, 500)], &["a".into()], t1);
        assert_eq!(s1.download_bps, 1000);
        assert_eq!(tracker.last_counters.len(), 1);
        assert!(tracker.last_counters.contains_key("a"));
    }
}
