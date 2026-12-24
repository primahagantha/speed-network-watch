//! Local LAN neighbor table reader via Win32 `GetIpNetTable2` (zero Admin, zero packet flood).

use std::ffi::c_void;
use std::net::Ipv4Addr;
use std::ptr;

use speed_network_watch_core::lan::{lookup_oui_vendor, LanDevice};
use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIpNetTable2, MIB_IPNET_ROW2, MIB_IPNET_TABLE2,
};
use windows::Win32::Networking::WinSock::AF_INET;

use crate::facade::PlatformError;

const MAX_NEIGHBOR_ROWS: usize = 512;

struct MibTableGuard(*mut MIB_IPNET_TABLE2);

impl Drop for MibTableGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: pointer returned by `GetIpNetTable2`, freed exactly once with `FreeMibTable`.
            unsafe { FreeMibTable(self.0.cast::<c_void>()) };
        }
    }
}

fn neighbor_state_label(raw: i32) -> &'static str {
    match raw {
        1 => "Tidak terjangkau",
        2 => "Tidak lengkap",
        3 => "Mencari",
        4 => "Tertunda",
        5 => "Usang",
        6 => "Aktif",
        7 => "Permanen",
        _ => "Lainnya",
    }
}

pub fn scan_lan_devices() -> Result<Vec<LanDevice>, PlatformError> {
    let mut table_ptr: *mut MIB_IPNET_TABLE2 = ptr::null_mut();
    // SAFETY: valid out-pointer for `GetIpNetTable2`; freed via `MibTableGuard` on exit.
    let status = unsafe { GetIpNetTable2(AF_INET, &mut table_ptr) };
    if status.0 != 0 || table_ptr.is_null() {
        return Err(PlatformError::Os(format!(
            "GetIpNetTable2 failed with code {}",
            status.0
        )));
    }
    let _guard = MibTableGuard(table_ptr);

    // SAFETY: `_guard` keeps table alive; `NumEntries` is defensively bounded.
    let count = unsafe { (*table_ptr).NumEntries as usize }.min(MAX_NEIGHBOR_ROWS);
    // SAFETY: `Table` is a flexible array header inside `MIB_IPNET_TABLE2`.
    let first = unsafe { ptr::addr_of!((*table_ptr).Table) as *const MIB_IPNET_ROW2 };

    let mut out = Vec::new();
    for i in 0..count {
        // SAFETY: `i < count` within OS-allocated neighbor table.
        let row = unsafe { &*first.add(i) };
        let mac_len = (row.PhysicalAddressLength as usize).min(6);
        if mac_len < 6 {
            continue;
        }
        let mac_bytes = &row.PhysicalAddress[..6];
        // Skip broadcast / zero placeholders.
        if mac_bytes == [0, 0, 0, 0, 0, 0] || mac_bytes == [0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF] {
            continue;
        }
        // SAFETY: family requested was `AF_INET`, so `Ipv4` union arm is valid.
        let ip_raw = unsafe { row.Address.Ipv4.sin_addr.S_un.S_addr };
        let ip = Ipv4Addr::from(ip_raw.to_ne_bytes());
        if ip.is_multicast() || ip.is_broadcast() || ip.is_unspecified() {
            continue;
        }
        let mac = mac_bytes
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(":");
        let vendor = lookup_oui_vendor(&mac).to_owned();
        let state = neighbor_state_label(row.State.0).to_owned();
        out.push(LanDevice {
            ip: ip.to_string(),
            mac,
            vendor,
            state,
            is_new: false,
        });
    }
    out.sort_by(|a, b| a.ip.cmp(&b.ip));
    out.dedup_by(|a, b| a.ip == b.ip && a.mac == b.mac);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_local_neighbor_table_without_panic() {
        let res = scan_lan_devices();
        assert!(
            res.is_ok(),
            "GetIpNetTable2 should work without admin: {res:?}"
        );
    }
}
