//! Battery and AC power status via Win32 `GetSystemPowerStatus`.
//!
//! Zero Admin privileges required and zero background polling — callers invoke this on demand or
//! from a worker thread when `battery_saver_auto` is enabled.

use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

const BATTERY_FLAG_NO_BATTERY: u8 = 128;
const BATTERY_FLAG_UNKNOWN: u8 = 255;

/// Returns `Some(true)` when running on battery, `Some(false)` when plugged into AC power on a
/// battery-equipped machine, or `None` when no battery is present (e.g., desktop PC) or unknown.
pub fn is_on_battery() -> Option<bool> {
    let mut status = SYSTEM_POWER_STATUS::default();
    // SAFETY: `status` is valid writable stack storage matching `SYSTEM_POWER_STATUS`.
    let res = unsafe { GetSystemPowerStatus(&mut status) };
    if res.is_err() {
        return None;
    }
    if status.BatteryFlag != BATTERY_FLAG_UNKNOWN
        && (status.BatteryFlag & BATTERY_FLAG_NO_BATTERY) != 0
    {
        return None;
    }
    match status.ACLineStatus {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_status_query_is_safe() {
        // Desktop PCs return `None`; laptops return `Some(true/false)`. Never panics.
        let status = is_on_battery();
        assert!(matches!(status, None | Some(true) | Some(false)));
    }
}
