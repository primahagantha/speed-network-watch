//! Statistical helpers for speed summaries, latency jitter, and packet loss.

#![forbid(unsafe_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeedSummary {
    pub last: u64,
    pub min: u64,
    pub max: u64,
    pub avg: u64,
    pub p95: u64,
    pub count: usize,
}

pub fn summarize(samples: &[u64]) -> Option<SpeedSummary> {
    if samples.is_empty() {
        return None;
    }
    let last = samples[samples.len() - 1];
    let min = samples.iter().copied().min().unwrap_or(0);
    let max = samples.iter().copied().max().unwrap_or(0);
    let sum: u128 = samples.iter().map(|&v| u128::from(v)).sum();
    let avg = (sum / samples.len() as u128) as u64;

    let mut sorted = samples.to_vec();
    sorted.sort_unstable();
    // Nearest-rank percentile: ceil(0.95 * n) - 1, without float rounding at exact boundaries.
    let rank = (samples.len() * 95).div_ceil(100).max(1);
    let p95 = sorted[rank - 1];

    Some(SpeedSummary {
        last,
        min,
        max,
        avg,
        p95,
        count: samples.len(),
    })
}

/// Mean absolute difference between consecutive latency samples (in the caller's unit, ms).
/// Returns `None` when fewer than 2 samples exist.
pub fn jitter(values_ms: &[f64]) -> Option<f64> {
    if values_ms.len() < 2 {
        return None;
    }
    let mut sum = 0.0;
    for pair in values_ms.windows(2) {
        sum += (pair[1] - pair[0]).abs();
    }
    Some(sum / (values_ms.len() - 1) as f64)
}

/// Packet loss percentage in `[0.0, 100.0]`. Returns `None` when `sent == 0` (undefined, never NaN).
pub fn loss_percent(sent: u64, received: u64) -> Option<f64> {
    if sent == 0 {
        return None;
    }
    let effective_received = received.min(sent);
    let lost = sent - effective_received;
    Some((lost as f64 * 100.0) / sent as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_handles_empty_and_outliers() {
        assert!(summarize(&[]).is_none());
        let s = summarize(&[10, 30, 20]).expect("non-empty");
        assert_eq!(s.last, 20);
        assert_eq!(s.min, 10);
        assert_eq!(s.max, 30);
        assert_eq!(s.avg, 20);
        assert_eq!(s.p95, 30);
    }

    #[test]
    fn jitter_and_loss_edge_cases() {
        assert_eq!(jitter(&[10.0]), None);
        assert!((jitter(&[10.0, 20.0, 10.0]).expect("two diffs") - 10.0).abs() < 1e-9);
        assert_eq!(loss_percent(0, 0), None);
        assert_eq!(loss_percent(100, 95), Some(5.0));
        assert_eq!(loss_percent(100, 105), Some(0.0));
    }
}
