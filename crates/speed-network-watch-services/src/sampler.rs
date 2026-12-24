//! Adapter sampling orchestration: NicSource -> selection policy -> RateTracker.
//!
//! Designed to run on a worker thread. A `Clock` trait makes tick timing fully deterministic
//! in tests (no `sleep` in unit tests).

use std::time::Instant;

use speed_network_watch_core::adapter::AdapterSnapshot;
pub use speed_network_watch_core::nic_source::{NicSource, NicSourceError};
use speed_network_watch_core::rate::{RateTracker, SpeedSample};
use speed_network_watch_core::selection::{resolve_selection, SelectionResult};
use speed_network_watch_core::settings::AppSettings;

pub trait Clock: Send + Sync {
    fn now(&self) -> Instant;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

#[derive(Debug)]
pub struct TickOutcome {
    pub sample: SpeedSample,
    pub selection: SelectionResult,
    pub adapters: Vec<AdapterSnapshot>,
}

pub struct SamplerService<S, C> {
    source: S,
    clock: C,
    tracker: RateTracker,
}

impl<S: NicSource, C: Clock> SamplerService<S, C> {
    pub fn new(source: S, clock: C) -> Self {
        Self {
            source,
            clock,
            tracker: RateTracker::default(),
        }
    }

    pub fn tick(&mut self, settings: &AppSettings) -> Result<TickOutcome, NicSourceError> {
        let adapters = self.source.snapshot()?;
        let selection_cfg =
            speed_network_watch_core::selection::AdapterSelectionConfig::from(&settings.monitoring);
        let selection = resolve_selection(&selection_cfg, &adapters);
        let now = self.clock.now();
        let sample = self.tracker.update(&adapters, &selection.selected_ids, now);
        Ok(TickOutcome {
            sample,
            selection,
            adapters,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use speed_network_watch_core::adapter::AdapterKind;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::time::Duration;

    struct FakeClock {
        t0: Instant,
        step: Duration,
        calls: std::sync::atomic::AtomicU32,
    }
    impl Clock for FakeClock {
        fn now(&self) -> Instant {
            // Deterministic sequence driven by interior counter:
            let n = self
                .calls
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            self.t0 + self.step * n
        }
    }

    struct ScriptedSource {
        frames: RefCell<VecDeque<Vec<AdapterSnapshot>>>,
    }
    impl NicSource for ScriptedSource {
        fn snapshot(&self) -> Result<Vec<AdapterSnapshot>, NicSourceError> {
            self.frames
                .borrow_mut()
                .pop_front()
                .ok_or_else(|| NicSourceError::Backend("script exhausted".to_owned()))
        }
    }

    fn frame(eth_rx: u64, vpn_rx: u64) -> Vec<AdapterSnapshot> {
        let base = |id: &str, kind, rx: u64, def: bool| AdapterSnapshot {
            id: id.to_owned(),
            index: 1,
            name: id.to_owned(),
            description: String::new(),
            kind,
            is_up: true,
            link_speed_bps: 1_000_000_000,
            rx_bytes: rx,
            tx_bytes: 0,
            mac: None,
            is_default_route: def,
        };
        vec![
            base("eth", AdapterKind::Ethernet, eth_rx, true),
            base("vpn", AdapterKind::Vpn, vpn_rx, false),
        ]
    }

    #[test]
    fn end_to_end_sampler_respects_vpn_exclusion() {
        let now = Instant::now();
        let source = ScriptedSource {
            frames: RefCell::new(VecDeque::from([
                frame(1_000_000, 5_000_000),
                frame(1_500_000, 9_000_000), // eth +500 KB/s; vpn jumped +4 MB but excluded
            ])),
        };
        let clock = FakeClock {
            t0: now,
            step: Duration::from_secs(1),
            calls: std::sync::atomic::AtomicU32::new(0),
        };
        let mut svc = SamplerService::new(source, clock);
        let settings = AppSettings::default();
        svc.tick(&settings).expect("first tick");
        let second = svc.tick(&settings).expect("second tick");
        assert_eq!(second.sample.download_bps, 500_000);
        assert_eq!(second.selection.selected_ids, vec!["eth"]);
    }
}
