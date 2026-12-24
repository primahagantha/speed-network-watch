//! Monthly data plan cycles, rollover accounting, and fire-once alert thresholds.
//!
//! Pure civil-date math (Howard Hinnant's days-from-civil algorithm) — leap years and
//! short months are exact without pulling a datetime dependency into `core`.

#![forbid(unsafe_code)]

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CivilDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl CivilDate {
    pub fn new(year: i32, month: u32, day: u32) -> Self {
        Self { year, month, day }
    }

    pub fn key(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    pub fn to_days(self) -> i64 {
        days_from_civil(self.year, self.month, self.day)
    }

    pub fn from_days(z: i64) -> Self {
        civil_from_days(z)
    }

    pub fn days_until(self, other: CivilDate) -> i64 {
        other.to_days() - self.to_days()
    }
}

pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 30,
    }
}

/// Returns `(start_inclusive, end_exclusive)` for the billing cycle containing `today`.
/// `billing_day` is clamped to `1..=31`, and each month clamps it to that month's length
/// (e.g. billing day 31 in February starts on Feb 28 in non-leap years, Feb 29 in leap years).
pub fn cycle_bounds(today: CivilDate, billing_day: u32) -> (CivilDate, CivilDate) {
    let day_req = billing_day.clamp(1, 31);
    let this_month_day = day_req.min(days_in_month(today.year, today.month));
    let start_this = CivilDate::new(today.year, today.month, this_month_day);

    if today >= start_this {
        (
            start_this,
            next_month_start(today.year, today.month, day_req),
        )
    } else {
        let (py, pm) = previous_month(today.year, today.month);
        (
            CivilDate::new(py, pm, day_req.min(days_in_month(py, pm))),
            start_this,
        )
    }
}

fn next_month_start(year: i32, month: u32, day_req: u32) -> CivilDate {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    CivilDate::new(ny, nm, day_req.min(days_in_month(ny, nm)))
}

fn previous_month(year: i32, month: u32) -> (i32, u32) {
    if month == 1 {
        (year - 1, 12)
    } else {
        (year, month - 1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataPlanUsage {
    pub cycle_start_key: String,
    pub used_bytes: u64,
    notified_thresholds: Vec<u32>,
}

impl DataPlanUsage {
    pub fn new(today: CivilDate, billing_day: u32) -> Self {
        let (start, _) = cycle_bounds(today, billing_day);
        Self {
            cycle_start_key: start.key(),
            used_bytes: 0,
            notified_thresholds: Vec::new(),
        }
    }

    /// Returns true when a new billing cycle started and counters were reset.
    pub fn rollover_if_needed(&mut self, today: CivilDate, billing_day: u32) -> bool {
        let (start, _) = cycle_bounds(today, billing_day);
        let key = start.key();
        if self.cycle_start_key != key {
            self.cycle_start_key = key;
            self.used_bytes = 0;
            self.notified_thresholds.clear();
            return true;
        }
        false
    }

    pub fn remaining_bytes(&self, limit_bytes: u64) -> Option<u64> {
        if limit_bytes == 0 {
            return None;
        }
        Some(limit_bytes.saturating_sub(self.used_bytes))
    }

    pub fn percent_used(&self, limit_bytes: u64) -> Option<f64> {
        if limit_bytes == 0 {
            return None;
        }
        Some((self.used_bytes as f64 * 100.0) / limit_bytes as f64)
    }

    /// Adds byte delta (saturating at `u64::MAX`), then returns newly crossed thresholds.
    /// Each threshold fires at most once per billing cycle. `limit_bytes == 0` disables alerts.
    pub fn add_usage_and_check_alerts(
        &mut self,
        delta_bytes: u64,
        limit_bytes: u64,
        thresholds: &[u32],
    ) -> Vec<u32> {
        self.used_bytes = self.used_bytes.saturating_add(delta_bytes);
        if limit_bytes == 0 {
            return Vec::new();
        }
        let pct = (self.used_bytes as u128 * 100) / u128::from(limit_bytes);

        let mut clean: Vec<u32> = thresholds
            .iter()
            .copied()
            .filter(|t| *t >= 1)
            .map(|t| t.min(100))
            .collect();
        clean.sort_unstable();
        clean.dedup();

        let mut crossed = Vec::new();
        for t in clean {
            if pct >= u128::from(t) && !self.notified_thresholds.contains(&t) {
                self.notified_thresholds.push(t);
                crossed.push(t);
            }
        }
        crossed
    }
}

// Howard Hinnant's civil calendar algorithms (public domain, https://howardhinnant.github.io/date_algorithms.html).
fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = i64::from(year) - i64::from(month <= 2);
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = i64::from(month);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> CivilDate {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    CivilDate {
        year: (y + i64::from(m <= 2)) as i32,
        month: m as u32,
        day: d as u32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_and_leap_roundtrip() {
        assert_eq!(CivilDate::new(1970, 1, 1).to_days(), 0);
        assert_eq!(CivilDate::from_days(0), CivilDate::new(1970, 1, 1));
        assert!(is_leap_year(2028));
        assert!(!is_leap_year(2100));
        assert!(is_leap_year(2000));
        assert_eq!(days_in_month(2028, 2), 29);
        assert_eq!(days_in_month(2026, 2), 28);
    }

    #[test]
    fn billing_day_31_handles_february() {
        // Feb 27 -> previous cycle started Jan 31, next starts Feb 28 (2026 not leap).
        let (s, e) = cycle_bounds(CivilDate::new(2026, 2, 27), 31);
        assert_eq!(s, CivilDate::new(2026, 1, 31));
        assert_eq!(e, CivilDate::new(2026, 2, 28));

        // Mar 1 -> current cycle started Feb 28, next starts Mar 31.
        let (s, e) = cycle_bounds(CivilDate::new(2026, 3, 1), 31);
        assert_eq!(s, CivilDate::new(2026, 2, 28));
        assert_eq!(e, CivilDate::new(2026, 3, 31));

        // Leap year February 29.
        let (s, e) = cycle_bounds(CivilDate::new(2028, 2, 29), 31);
        assert_eq!(s, CivilDate::new(2028, 2, 29));
        assert_eq!(e, CivilDate::new(2028, 3, 31));
    }

    #[test]
    fn alerts_fire_once_per_cycle_and_reset_on_new_cycle() {
        let mut u = DataPlanUsage::new(CivilDate::new(2026, 12, 1), 1);
        let gib = 1024u64.pow(3);
        // 92% usage -> crosses 50, 75, 90 once (not 100).
        assert_eq!(
            u.add_usage_and_check_alerts(92 * gib, 100 * gib, &[50, 90, 75, 90]),
            vec![50, 75, 90]
        );
        // More usage still inside same thresholds -> nothing new.
        assert!(u
            .add_usage_and_check_alerts(gib, 100 * gib, &[50, 75, 90])
            .is_empty());
        // Cross 100 -> only 100 fires.
        assert_eq!(
            u.add_usage_and_check_alerts(8 * gib, 100 * gib, &[50, 75, 90, 100]),
            vec![100]
        );
        // Unlimited limit (0) never alerts.
        assert!(u.add_usage_and_check_alerts(gib, 0, &[50]).is_empty());
        // Rollover next month clears notified flags and used bytes.
        assert!(u.rollover_if_needed(CivilDate::new(2027, 1, 1), 1));
        assert_eq!(u.used_bytes, 0);
        assert_eq!(u.remaining_bytes(100 * gib), Some(100 * gib));
    }
}
