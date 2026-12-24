//! Wi-Fi status via WLAN AutoConfig API (`wlanapi.dll`).
//!
//! Queries interface inventory and current association attributes without admin elevation and
//! without spawning `netsh` (no console flashes). Never requests plaintext keys here — only
//! association metadata (SSID, profile name, signal quality, PHY standard, link rates).

use std::ffi::c_void;
use std::ptr;

use speed_network_watch_core::wifi_analyzer::{freq_khz_to_band_channel, NearbyWifi};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::{
    dot11_phy_type_dmg, dot11_phy_type_dsss, dot11_phy_type_eht, dot11_phy_type_erp,
    dot11_phy_type_fhss, dot11_phy_type_he, dot11_phy_type_hrdsss, dot11_phy_type_ht,
    dot11_phy_type_irbaseband, dot11_phy_type_ofdm, dot11_phy_type_vht,
    wlan_interface_state_connected, wlan_intf_opcode_current_connection, WlanCloseHandle,
    WlanEnumInterfaces, WlanFreeMemory, WlanGetNetworkBssList, WlanOpenHandle, WlanQueryInterface,
    WLAN_BSS_ENTRY, WLAN_BSS_LIST, WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO,
    WLAN_INTERFACE_INFO_LIST,
};

use crate::facade::PlatformError;
use crate::WifiInterfaceStatus;

const MAX_WIFI_INTERFACES: u32 = 64;

struct WlanClient(HANDLE);

impl Drop for WlanClient {
    fn drop(&mut self) {
        // SAFETY: handle was returned by `WlanOpenHandle` and is owned solely by this guard.
        unsafe {
            let _ = WlanCloseHandle(self.0, None);
        }
    }
}

struct WlanMem(*mut c_void);

impl Drop for WlanMem {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: pointer returned by a WLAN API (`WlanEnumInterfaces`/`WlanQueryInterface`) and
            // never aliased for write after creation; `WlanFreeMemory` is the matching deallocator.
            unsafe { WlanFreeMemory(self.0) };
        }
    }
}

fn utf16z(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

fn phy_label(raw: i32) -> &'static str {
    if raw == dot11_phy_type_fhss.0 {
        "802.11 FHSS"
    } else if raw == dot11_phy_type_dsss.0 {
        "802.11 DSSS"
    } else if raw == dot11_phy_type_irbaseband.0 {
        "802.11 IR"
    } else if raw == dot11_phy_type_ofdm.0 {
        "802.11a (OFDM)"
    } else if raw == dot11_phy_type_hrdsss.0 {
        "802.11b (HR-DSSS)"
    } else if raw == dot11_phy_type_erp.0 {
        "802.11g (ERP)"
    } else if raw == dot11_phy_type_ht.0 {
        "802.11n (HT / Wi-Fi 4)"
    } else if raw == dot11_phy_type_vht.0 {
        "802.11ac (VHT / Wi-Fi 5)"
    } else if raw == dot11_phy_type_dmg.0 {
        "802.11ad (DMG / WiGig)"
    } else if raw == dot11_phy_type_he.0 {
        "802.11ax (HE / Wi-Fi 6)"
    } else if raw == dot11_phy_type_eht.0 {
        "802.11be (EHT / Wi-Fi 7)"
    } else {
        "Unknown PHY"
    }
}

fn query_interface(conn_handle: HANDLE, info: &WLAN_INTERFACE_INFO) -> WifiInterfaceStatus {
    let description = utf16z(&info.strInterfaceDescription);
    let guid = crate::nic::guid_to_canonical_string(&info.InterfaceGuid);

    let mut data_size: u32 = 0;
    let mut data_ptr: *mut c_void = ptr::null_mut();
    // SAFETY: `conn_handle` is an open WLAN client handle and `info.InterfaceGuid` points to a valid
    // interface GUID from `WlanEnumInterfaces`. Output buffer is owned by `WlanMem` on success.
    let rc = unsafe {
        WlanQueryInterface(
            conn_handle,
            &info.InterfaceGuid,
            wlan_intf_opcode_current_connection,
            None,
            &mut data_size,
            &mut data_ptr,
            None,
        )
    };
    if rc != 0 || data_ptr.is_null() {
        return WifiInterfaceStatus::disconnected(description, guid);
    }
    let mem = WlanMem(data_ptr);
    if (data_size as usize) < std::mem::size_of::<WLAN_CONNECTION_ATTRIBUTES>() {
        return WifiInterfaceStatus::disconnected(description, guid);
    }

    // SAFETY: `mem` guarantees non-null live buffer of at least `size_of::<WLAN_CONNECTION_ATTRIBUTES>()`
    // bytes (checked above), properly aligned by Windows `LocalAlloc`.
    let attrs = unsafe { &*(mem.0 as *const WLAN_CONNECTION_ATTRIBUTES) };
    if attrs.isState != wlan_interface_state_connected {
        return WifiInterfaceStatus::disconnected(description, guid);
    }

    let assoc = &attrs.wlanAssociationAttributes;
    let ssid_len = (assoc.dot11Ssid.uSSIDLength as usize).min(assoc.dot11Ssid.ucSSID.len());
    let ssid = if ssid_len > 0 {
        Some(String::from_utf8_lossy(&assoc.dot11Ssid.ucSSID[..ssid_len]).into_owned())
    } else {
        None
    };
    let profile = utf16z(&attrs.strProfileName);
    let bssid = assoc
        .dot11Bssid
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(":");

    WifiInterfaceStatus {
        interface_guid: guid,
        description,
        is_connected: true,
        ssid,
        profile_name: if profile.is_empty() {
            None
        } else {
            Some(profile)
        },
        signal_quality_pct: Some(assoc.wlanSignalQuality.min(100)),
        bssid: Some(bssid),
        phy_standard: Some(phy_label(assoc.dot11PhyType.0).to_owned()),
        rx_rate_mbps: Some(f64::from(assoc.ulRxRate) / 1_000.0),
        tx_rate_mbps: Some(f64::from(assoc.ulTxRate) / 1_000.0),
    }
}

pub fn query_wifi_status() -> Result<Vec<WifiInterfaceStatus>, PlatformError> {
    let mut negotiated: u32 = 0;
    let mut client = HANDLE::default();
    // SAFETY: out-parameters `&mut negotiated` and `&mut client` are valid writable storage for the call.
    let rc = unsafe { WlanOpenHandle(2, None, &mut negotiated, &mut client) };
    if rc != 0 || client.is_invalid() {
        // Not all desktop PCs have a Wi-Fi radio — report clean error string so UI shows "no Wi-Fi adapter".
        return Err(PlatformError::Os(format!(
            "WlanOpenHandle failed with code {rc}"
        )));
    }
    let client_guard = WlanClient(client);

    let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = ptr::null_mut();
    // SAFETY: `client_guard.0` is a live client handle; `&mut list_ptr` is a valid out-pointer.
    let enum_rc = unsafe { WlanEnumInterfaces(client_guard.0, None, &mut list_ptr) };
    if enum_rc != 0 || list_ptr.is_null() {
        return Err(PlatformError::Os(format!(
            "WlanEnumInterfaces failed with code {enum_rc}"
        )));
    }
    let _list_guard = WlanMem(list_ptr.cast::<c_void>());

    // SAFETY: `_list_guard` owns the table and keeps it alive; `dwNumberOfItems` is bounded defensively.
    let count = unsafe { (*list_ptr).dwNumberOfItems }.min(MAX_WIFI_INTERFACES);
    // SAFETY: `InterfaceInfo` is a C flexible-array member at the end of `WLAN_INTERFACE_INFO_LIST`.
    let first = unsafe { ptr::addr_of!((*list_ptr).InterfaceInfo) as *const WLAN_INTERFACE_INFO };

    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count as usize {
        // SAFETY: `i < count` (bounded table length), contiguous `WLAN_INTERFACE_INFO` elements.
        let info = unsafe { &*first.add(i) };
        out.push(query_interface(client_guard.0, info));
    }
    Ok(out)
}

const MAX_BSS_ENTRIES: u32 = 256;

/// Reads cached nearby Wi-Fi BSSID entries (channel, band, signal %, RSSI dBm) without Admin rights.
pub fn scan_nearby_wifi() -> Result<Vec<NearbyWifi>, PlatformError> {
    let mut negotiated: u32 = 0;
    let mut client = HANDLE::default();
    // SAFETY: valid out-parameters for `WlanOpenHandle`.
    let rc = unsafe { WlanOpenHandle(2, None, &mut negotiated, &mut client) };
    if rc != 0 || client.is_invalid() {
        return Err(PlatformError::Os(format!(
            "WlanOpenHandle failed with code {rc}"
        )));
    }
    let client_guard = WlanClient(client);

    let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = ptr::null_mut();
    // SAFETY: `client_guard.0` is live; output guarded by `WlanMem`.
    let enum_rc = unsafe { WlanEnumInterfaces(client_guard.0, None, &mut list_ptr) };
    if enum_rc != 0 || list_ptr.is_null() {
        return Err(PlatformError::Os(format!(
            "WlanEnumInterfaces failed with code {enum_rc}"
        )));
    }
    let _list_guard = WlanMem(list_ptr.cast::<c_void>());

    // SAFETY: `dwNumberOfItems` bounded defensively; `InterfaceInfo` is a flexible array tail.
    let if_count = unsafe { (*list_ptr).dwNumberOfItems }.min(MAX_WIFI_INTERFACES);
    // SAFETY: pointer points to contiguous `WLAN_INTERFACE_INFO` entries inside `_list_guard`.
    let first_if =
        unsafe { ptr::addr_of!((*list_ptr).InterfaceInfo) as *const WLAN_INTERFACE_INFO };

    let mut nets = Vec::new();
    for i in 0..if_count as usize {
        // SAFETY: `i < if_count` inside valid list allocation.
        let info = unsafe { &*first_if.add(i) };
        let mut bss_ptr: *mut WLAN_BSS_LIST = ptr::null_mut();
        // SAFETY: `info.InterfaceGuid` is valid; output buffer owned by `WlanMem`.
        let bss_rc = unsafe {
            WlanGetNetworkBssList(
                client_guard.0,
                &info.InterfaceGuid,
                None,
                windows::Win32::NetworkManagement::WiFi::dot11_BSS_type_any,
                false,
                None,
                &mut bss_ptr,
            )
        };
        if bss_rc != 0 || bss_ptr.is_null() {
            continue;
        }
        let _bss_guard = WlanMem(bss_ptr.cast::<c_void>());
        // SAFETY: bounded entry count within `_bss_guard`.
        let count = unsafe { (*bss_ptr).dwNumberOfItems }.min(MAX_BSS_ENTRIES);
        // SAFETY: flexible array member start inside `WLAN_BSS_LIST`.
        let first_bss =
            unsafe { ptr::addr_of!((*bss_ptr).wlanBssEntries) as *const WLAN_BSS_ENTRY };
        for j in 0..count as usize {
            // SAFETY: `j < count` within valid BSS buffer.
            let bss = unsafe { &*first_bss.add(j) };
            let ssid_len = (bss.dot11Ssid.uSSIDLength as usize).min(bss.dot11Ssid.ucSSID.len());
            let ssid = if ssid_len == 0 {
                "(Tersembunyi)".to_owned()
            } else {
                String::from_utf8_lossy(&bss.dot11Ssid.ucSSID[..ssid_len]).into_owned()
            };
            let bssid = bss
                .dot11Bssid
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect::<Vec<_>>()
                .join(":");
            let freq_khz = bss.ulChCenterFrequency;
            let (band, channel) = freq_khz_to_band_channel(freq_khz);
            nets.push(NearbyWifi {
                ssid,
                bssid,
                signal_pct: bss.uLinkQuality.min(100),
                rssi_dbm: bss.lRssi,
                freq_khz,
                band: band.to_owned(),
                channel,
            });
        }
    }
    nets.sort_by_key(|a| std::cmp::Reverse(a.signal_pct));
    Ok(nets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wlan_status_query_is_safe_without_wifi_hardware() {
        // On Wi-Fi PCs returns associations or disconnected interfaces; on Ethernet-only PCs or
        // disabled WLAN service returns a clean `Err(PlatformError::Os(...))` — never panics or leaks.
        let res = query_wifi_status();
        if let Ok(list) = &res {
            for item in list {
                if item.is_connected {
                    assert!(item.signal_quality_pct.unwrap_or(0) <= 100);
                }
            }
        }
    }
}
