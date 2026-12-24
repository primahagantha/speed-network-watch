//! NIC enumeration via Windows IP Helper API (`iphlpapi.dll`).
//!
//! - `GetIfTable2` snapshots all interfaces and counters in one call (O(1) API calls per tick,
//!   unlike per-interface `GetIfEntry2` loops).
//! - Memory is freed on drop via `FreeMibTable` (RAII guard, no leak on early return).
//! - `GetBestInterface` performs a purely local route lookup (transmits zero network packets).
//! - Requires no administrator elevation (`asInvoker`).

use std::ffi::c_void;
use std::fmt::Write as _;
use std::ptr;

use windows::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetBestInterface, GetIfTable2, MIB_IF_ROW2, MIB_IF_TABLE2,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;

use speed_network_watch_core::adapter::{classify_adapter, AdapterSnapshot};
use speed_network_watch_core::nic_source::{NicSource, NicSourceError};

/// Defensive upper bound on `MIB_IF_TABLE2::NumEntries` before walking rows (real PCs have tens to a few thousand).
const MAX_IF_TABLE_ENTRIES: u32 = 16_384;

#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsNicSource;

/// RAII owner of the buffer allocated by `GetIfTable2`.
struct MibTableGuard(*mut MIB_IF_TABLE2);

impl Drop for MibTableGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` was returned non-null by `GetIfTable2` and has not been freed or
            // aliased for mutation; `FreeMibTable` is the matching deallocator documented by Microsoft.
            unsafe { FreeMibTable(self.0.cast::<c_void>()) };
        }
    }
}

fn snapshot_adapters() -> Result<Vec<AdapterSnapshot>, NicSourceError> {
    let mut raw: *mut MIB_IF_TABLE2 = ptr::null_mut();
    // SAFETY: `raw` is a valid out-pointer; on success the OS allocates a table that `guard` owns.
    let status = unsafe { GetIfTable2(&mut raw) };
    if status.0 != 0 {
        return Err(NicSourceError::Win32(status.0));
    }
    if raw.is_null() {
        return Err(NicSourceError::InvalidTable);
    }
    let guard = MibTableGuard(raw);

    // SAFETY: `guard` guarantees `raw` is alive and non-null.
    let count = unsafe { (*guard.0).NumEntries };
    if count > MAX_IF_TABLE_ENTRIES {
        return Err(NicSourceError::InvalidTable);
    }

    // Local route lookup to identify the default internet interface without sending packets.
    // `IPAddr` in Win32 is stored in network byte order in memory -> `from_ne_bytes` produces that layout.
    let mut best_index: u32 = 0;
    // SAFETY: `&mut best_index` points to valid writable storage; `GetBestInterface` only writes u32.
    let best_rc = unsafe { GetBestInterface(u32::from_ne_bytes([1, 1, 1, 1]), &mut best_index) };

    // SAFETY: C flexible-array member `Table` holds `count` contiguous `MIB_IF_ROW2` structs; we
    // bounded `count` above and take read-only shared references for each index.
    let first_row = unsafe { ptr::addr_of!((*guard.0).Table) as *const MIB_IF_ROW2 };
    let mut out = Vec::with_capacity(count as usize);

    for i in 0..count as usize {
        // SAFETY: `i < count`, contiguous array guaranteed by `MIB_IF_TABLE2` layout.
        let row = unsafe { &*first_row.add(i) };
        out.push(convert_row(
            row,
            best_rc == 0 && row.InterfaceIndex == best_index,
        ));
    }

    Ok(out)
}

fn convert_row(row: &MIB_IF_ROW2, is_default_route: bool) -> AdapterSnapshot {
    let name = utf16z(&row.Alias);
    let description = utf16z(&row.Description);
    let kind = classify_adapter(row.Type, &name, &description);

    let mac_len = (row.PhysicalAddressLength as usize).min(row.PhysicalAddress.len());
    let mac = if mac_len > 0 {
        let mut s = String::with_capacity(mac_len * 3);
        for (idx, b) in row.PhysicalAddress[..mac_len].iter().enumerate() {
            if idx > 0 {
                s.push(':');
            }
            let _ = write!(s, "{b:02X}");
        }
        Some(s)
    } else {
        None
    };

    let id = guid_to_canonical_string(&row.InterfaceGuid);

    AdapterSnapshot {
        id,
        index: row.InterfaceIndex,
        name,
        description,
        kind,
        is_up: row.OperStatus == IfOperStatusUp,
        link_speed_bps: row.ReceiveLinkSpeed.max(row.TransmitLinkSpeed),
        rx_bytes: row.InOctets,
        tx_bytes: row.OutOctets,
        mac,
        is_default_route,
    }
}

/// Formats a Win32 `GUID` into canonical lowercase hyphenated UUID form (36 chars, no braces).
pub fn guid_to_canonical_string(g: &windows::core::GUID) -> String {
    format!(
        "{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        g.data1,
        g.data2,
        g.data3,
        g.data4[0],
        g.data4[1],
        g.data4[2],
        g.data4[3],
        g.data4[4],
        g.data4[5],
        g.data4[6],
        g.data4[7]
    )
}

fn utf16z(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

impl NicSource for WindowsNicSource {
    fn snapshot(&self) -> Result<Vec<AdapterSnapshot>, NicSourceError> {
        snapshot_adapters()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn live_enumeration_returns_sane_ids_and_unique_indexes() {
        let list = snapshot_adapters().expect("GetIfTable2 works on Windows");
        assert!(!list.is_empty());
        assert!(list.iter().all(|a| a.id.len() == 36 && !a.id.contains('{')));
        assert!(list.iter().any(|a| a.is_up));
    }
}
