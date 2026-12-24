//! Wi-Fi status, active channel analyzer, and saved profile queries via WLAN AutoConfig (`wlanapi.dll`).
//!
//! - Zero `netsh` spawns (zero console flashes).
//! - Listing status, nearby networks, and saved profiles NEVER requests plaintext keys.
//! - Plaintext keys are retrieved only via explicit `get_saved_wifi_password()`, returned in a
//!   `SecretString`, and the OS-allocated UTF-16 XML buffer is zeroized before `WlanFreeMemory`.

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::ptr;
use std::thread;
use std::time::{Duration, Instant};

use speed_network_watch_core::secret::SecretString;
use speed_network_watch_core::wifi_analyzer::{
    extract_wifi_key_material, format_wifi_security_label, freq_khz_to_band_channel,
    parse_profile_security_summary, NearbyWifi, SavedWifiProfile, WifiScanReport,
};
use windows::core::{GUID, PCWSTR, PWSTR};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::{
    dot11_BSS_type_any, dot11_phy_type_dmg, dot11_phy_type_dsss, dot11_phy_type_eht,
    dot11_phy_type_erp, dot11_phy_type_fhss, dot11_phy_type_he, dot11_phy_type_hrdsss,
    dot11_phy_type_ht, dot11_phy_type_irbaseband, dot11_phy_type_ofdm, dot11_phy_type_vht,
    wlan_interface_state_connected, wlan_intf_opcode_current_connection, WlanCloseHandle,
    WlanEnumInterfaces, WlanFreeMemory, WlanGetAvailableNetworkList, WlanGetNetworkBssList,
    WlanGetProfile, WlanGetProfileList, WlanOpenHandle, WlanQueryInterface, WlanScan,
    DOT11_AUTH_ALGO_80211_OPEN, DOT11_AUTH_ALGO_80211_SHARED_KEY, DOT11_AUTH_ALGO_OWE,
    DOT11_AUTH_ALGO_RSNA, DOT11_AUTH_ALGO_RSNA_PSK, DOT11_AUTH_ALGO_WPA, DOT11_AUTH_ALGO_WPA3_ENT,
    DOT11_AUTH_ALGO_WPA3_ENT_192, DOT11_AUTH_ALGO_WPA3_SAE, DOT11_AUTH_ALGO_WPA_NONE,
    DOT11_AUTH_ALGO_WPA_PSK, DOT11_CIPHER_ALGO_CCMP, DOT11_CIPHER_ALGO_CCMP_256,
    DOT11_CIPHER_ALGO_GCMP, DOT11_CIPHER_ALGO_GCMP_256, DOT11_CIPHER_ALGO_NONE,
    DOT11_CIPHER_ALGO_TKIP, DOT11_CIPHER_ALGO_WEP, DOT11_CIPHER_ALGO_WEP104,
    DOT11_CIPHER_ALGO_WEP40, WLAN_AVAILABLE_NETWORK, WLAN_AVAILABLE_NETWORK_LIST, WLAN_BSS_ENTRY,
    WLAN_BSS_LIST, WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO, WLAN_INTERFACE_INFO_LIST,
    WLAN_PROFILE_GET_PLAINTEXT_KEY, WLAN_PROFILE_INFO, WLAN_PROFILE_INFO_LIST,
};
use zeroize::{Zeroize, Zeroizing};

use crate::facade::PlatformError;
use crate::WifiInterfaceStatus;

const MAX_WIFI_INTERFACES: u32 = 64;
const MAX_BSS_ENTRIES: u32 = 512;
const MAX_AVAILABLE_NETWORKS: u32 = 256;
const MAX_SAVED_PROFILES: u32 = 256;
const MAX_PROFILE_XML_CHARS: usize = 65_536;
const SCAN_WAIT_BUDGET: Duration = Duration::from_millis(1_500);
const SCAN_POLL_STEP: Duration = Duration::from_millis(250);

const ERROR_ACCESS_DENIED: u32 = 5;
const ERROR_NOT_READY: u32 = 21;
const ERROR_SERVICE_NOT_ACTIVE: u32 = 1_062;
const ERROR_NOT_FOUND: u32 = 1_168;
const ERROR_INVALID_STATE: u32 = 5_023;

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
            // SAFETY: pointer was returned by a WLAN API and is never aliased for write after
            // creation; `WlanFreeMemory` is the matching deallocator.
            unsafe { WlanFreeMemory(self.0) };
        }
    }
}

struct ZeroizingWlanWstr(PWSTR);

impl ZeroizingWlanWstr {
    fn to_zeroizing_string(&self) -> Zeroizing<String> {
        if self.0.is_null() {
            return Zeroizing::new(String::new());
        }
        // SAFETY: `self.0` points to a valid NUL-terminated UTF-16 buffer returned by
        // `WlanGetProfile`; scan length is defensively bounded by `MAX_PROFILE_XML_CHARS`.
        let slice = unsafe {
            let mut len = 0usize;
            while len < MAX_PROFILE_XML_CHARS && *self.0 .0.add(len) != 0 {
                len += 1;
            }
            std::slice::from_raw_parts(self.0 .0, len)
        };
        Zeroizing::new(String::from_utf16_lossy(slice))
    }
}

impl Drop for ZeroizingWlanWstr {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` is exclusively owned by this guard; we bound the scan defensively
            // and overwrite every UTF-16 code unit with zeros before calling `WlanFreeMemory`.
            unsafe {
                let mut len = 0usize;
                while len < MAX_PROFILE_XML_CHARS && *self.0 .0.add(len) != 0 {
                    len += 1;
                }
                let slice = std::slice::from_raw_parts_mut(self.0 .0, len);
                slice.zeroize();
                WlanFreeMemory(self.0 .0.cast::<c_void>());
            }
        }
    }
}

fn open_wlan_client() -> Result<WlanClient, PlatformError> {
    let mut negotiated: u32 = 0;
    let mut client = HANDLE::default();
    // SAFETY: out-parameters `&mut negotiated` and `&mut client` are valid writable stack storage.
    let rc = unsafe { WlanOpenHandle(2, None, &mut negotiated, &mut client) };
    if rc != 0 || client.is_invalid() {
        return Err(PlatformError::Os(format!(
            "WlanOpenHandle failed with code {rc}"
        )));
    }
    Ok(WlanClient(client))
}

fn utf16z(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

fn utf16_null_terminated(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn parse_guid(raw: &str) -> Option<GUID> {
    let trimmed = raw.trim().trim_start_matches('{').trim_end_matches('}');
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() != 5
        || parts[0].len() != 8
        || parts[1].len() != 4
        || parts[2].len() != 4
        || parts[3].len() != 4
        || parts[4].len() != 12
    {
        return None;
    }
    let data1 = u32::from_str_radix(parts[0], 16).ok()?;
    let data2 = u16::from_str_radix(parts[1], 16).ok()?;
    let data3 = u16::from_str_radix(parts[2], 16).ok()?;
    let mut data4 = [0u8; 8];
    data4[0] = u8::from_str_radix(&parts[3][0..2], 16).ok()?;
    data4[1] = u8::from_str_radix(&parts[3][2..4], 16).ok()?;
    for (idx, chunk_start) in (0..12).step_by(2).enumerate() {
        data4[2 + idx] = u8::from_str_radix(&parts[4][chunk_start..chunk_start + 2], 16).ok()?;
    }
    Some(GUID {
        data1,
        data2,
        data3,
        data4,
    })
}

fn phy_label_for_band(raw: i32, band: &str) -> &'static str {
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
        if band == "6 GHz" {
            "802.11ax (HE / Wi-Fi 6E)"
        } else {
            "802.11ax (HE / Wi-Fi 6)"
        }
    } else if raw == dot11_phy_type_eht.0 {
        "802.11be (EHT / Wi-Fi 7)"
    } else {
        "Unknown PHY"
    }
}

fn auth_algo_label(raw: i32) -> &'static str {
    if raw == DOT11_AUTH_ALGO_80211_OPEN.0 {
        "Open"
    } else if raw == DOT11_AUTH_ALGO_80211_SHARED_KEY.0 {
        "Shared"
    } else if raw == DOT11_AUTH_ALGO_WPA.0 {
        "WPA"
    } else if raw == DOT11_AUTH_ALGO_WPA_PSK.0 {
        "WPAPSK"
    } else if raw == DOT11_AUTH_ALGO_WPA_NONE.0 {
        "WPA-None"
    } else if raw == DOT11_AUTH_ALGO_RSNA.0 {
        "WPA2"
    } else if raw == DOT11_AUTH_ALGO_RSNA_PSK.0 {
        "WPA2PSK"
    } else if raw == DOT11_AUTH_ALGO_WPA3_ENT_192.0 {
        "WPA3ENT192"
    } else if raw == DOT11_AUTH_ALGO_WPA3_SAE.0 {
        "WPA3SAE"
    } else if raw == DOT11_AUTH_ALGO_OWE.0 {
        "OWE"
    } else if raw == DOT11_AUTH_ALGO_WPA3_ENT.0 {
        "WPA3-Enterprise"
    } else {
        ""
    }
}

fn cipher_algo_label(raw: i32) -> &'static str {
    if raw == DOT11_CIPHER_ALGO_NONE.0 {
        "None"
    } else if raw == DOT11_CIPHER_ALGO_WEP40.0 {
        "WEP40"
    } else if raw == DOT11_CIPHER_ALGO_TKIP.0 {
        "TKIP"
    } else if raw == DOT11_CIPHER_ALGO_CCMP.0 {
        "AES"
    } else if raw == DOT11_CIPHER_ALGO_WEP104.0 {
        "WEP104"
    } else if raw == DOT11_CIPHER_ALGO_GCMP.0 {
        "GCMP"
    } else if raw == DOT11_CIPHER_ALGO_GCMP_256.0 {
        "GCMP-256"
    } else if raw == DOT11_CIPHER_ALGO_CCMP_256.0 {
        "CCMP-256"
    } else if raw == DOT11_CIPHER_ALGO_WEP.0 {
        "WEP"
    } else {
        ""
    }
}

fn diagnose_bss_error(code: u32) -> String {
    match code {
        ERROR_ACCESS_DENIED => "Windows requires Location permission to reveal BSSID and channel numbers (error code 5). Click 'Allow Location Access' below to grant permission, or open Location Settings. Network names (SSID) and signal strength are still shown.".to_owned(),
        ERROR_SERVICE_NOT_ACTIVE => "WLAN AutoConfig service is not running (code 1062).".to_owned(),
        ERROR_NOT_FOUND => "No nearby Wi-Fi BSS entries returned (code 1168).".to_owned(),
        ERROR_NOT_READY | ERROR_INVALID_STATE => "Wi-Fi radio is turned off or not ready.".to_owned(),
        _ => format!("WLAN BSS query returned error code {code}."),
    }
}

fn decode_ssid(bytes: &[u8], len: u32) -> (String, bool) {
    let clamped = (len as usize).min(bytes.len());
    let slice = &bytes[..clamped];
    if slice.is_empty() || slice.iter().all(|&b| b == 0) {
        ("(Hidden)".to_owned(), true)
    } else {
        (String::from_utf8_lossy(slice).into_owned(), false)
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
    // bytes (checked above), properly aligned by Windows allocator.
    let attrs = unsafe { &*(mem.0 as *const WLAN_CONNECTION_ATTRIBUTES) };
    if attrs.isState != wlan_interface_state_connected {
        return WifiInterfaceStatus::disconnected(description, guid);
    }

    let assoc = &attrs.wlanAssociationAttributes;
    let (ssid_text, hidden) = decode_ssid(&assoc.dot11Ssid.ucSSID, assoc.dot11Ssid.uSSIDLength);
    let ssid = if hidden { None } else { Some(ssid_text) };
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
        phy_standard: Some(phy_label_for_band(assoc.dot11PhyType.0, "").to_owned()),
        rx_rate_mbps: Some(f64::from(assoc.ulRxRate) / 1_000.0),
        tx_rate_mbps: Some(f64::from(assoc.ulTxRate) / 1_000.0),
    }
}

pub fn query_wifi_status() -> Result<Vec<WifiInterfaceStatus>, PlatformError> {
    let client_guard = open_wlan_client()?;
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

#[derive(Clone)]
struct AvailableNetMeta {
    ssid: String,
    hidden: bool,
    signal_pct: u32,
    phy_standard: String,
    auth_algorithm: String,
    cipher_algorithm: String,
    security: String,
}

fn read_available_networks(
    client: HANDLE,
    guid: &GUID,
) -> (BTreeMap<String, AvailableNetMeta>, u32) {
    let mut avail_ptr: *mut WLAN_AVAILABLE_NETWORK_LIST = ptr::null_mut();
    // SAFETY: `client` is an open WLAN handle; `guid` is valid; output buffer owned by `WlanMem`.
    let rc = unsafe { WlanGetAvailableNetworkList(client, guid, 0, None, &mut avail_ptr) };
    if rc != 0 || avail_ptr.is_null() {
        return (BTreeMap::new(), rc);
    }
    let _guard = WlanMem(avail_ptr.cast::<c_void>());
    // SAFETY: `dwNumberOfItems` bounded defensively within `_guard`.
    let count = unsafe { (*avail_ptr).dwNumberOfItems }.min(MAX_AVAILABLE_NETWORKS);
    // SAFETY: `Network` is the flexible array tail of `WLAN_AVAILABLE_NETWORK_LIST`.
    let first = unsafe { ptr::addr_of!((*avail_ptr).Network) as *const WLAN_AVAILABLE_NETWORK };

    let mut map: BTreeMap<String, AvailableNetMeta> = BTreeMap::new();
    for i in 0..count as usize {
        // SAFETY: `i < count` within bounded allocation.
        let item = unsafe { &*first.add(i) };
        let (ssid, hidden) = decode_ssid(&item.dot11Ssid.ucSSID, item.dot11Ssid.uSSIDLength);
        let auth = auth_algo_label(item.dot11DefaultAuthAlgorithm.0);
        let cipher = cipher_algo_label(item.dot11DefaultCipherAlgorithm.0);
        let security = format_wifi_security_label(auth, cipher);
        let phy_count = (item.uNumberOfPhyTypes as usize).min(item.dot11PhyTypes.len());
        let phy_standard = if phy_count > 0 {
            // Prefer highest/last advertised PHY generation for concise labeling.
            phy_label_for_band(item.dot11PhyTypes[phy_count - 1].0, "").to_owned()
        } else {
            String::new()
        };
        let signal_pct = item.wlanSignalQuality.min(100);
        let key = ssid.to_lowercase();
        let replace = match map.get(&key) {
            None => true,
            Some(prev) => signal_pct > prev.signal_pct,
        };
        if replace {
            map.insert(
                key,
                AvailableNetMeta {
                    ssid,
                    hidden,
                    signal_pct,
                    phy_standard,
                    auth_algorithm: auth.to_owned(),
                    cipher_algorithm: cipher.to_owned(),
                    security,
                },
            );
        }
    }
    (map, 0)
}

fn read_bss_entries(
    client: HANDLE,
    guid: &GUID,
    avail_map: &BTreeMap<String, AvailableNetMeta>,
) -> Result<Vec<NearbyWifi>, u32> {
    let mut bss_ptr: *mut WLAN_BSS_LIST = ptr::null_mut();
    // SAFETY: `client` is live; `guid` is valid; output buffer owned by `WlanMem`.
    let bss_rc = unsafe {
        WlanGetNetworkBssList(
            client,
            guid,
            None,
            dot11_BSS_type_any,
            false,
            None,
            &mut bss_ptr,
        )
    };
    if bss_rc != 0 || bss_ptr.is_null() {
        return Err(if bss_rc == 0 { ERROR_NOT_FOUND } else { bss_rc });
    }
    let _bss_guard = WlanMem(bss_ptr.cast::<c_void>());
    // SAFETY: `dwNumberOfItems` bounded defensively within `_bss_guard`.
    let count = unsafe { (*bss_ptr).dwNumberOfItems }.min(MAX_BSS_ENTRIES);
    // SAFETY: `wlanBssEntries` is the flexible array tail of `WLAN_BSS_LIST`.
    let first_bss = unsafe { ptr::addr_of!((*bss_ptr).wlanBssEntries) as *const WLAN_BSS_ENTRY };

    let mut out = Vec::with_capacity(count as usize);
    for j in 0..count as usize {
        // SAFETY: `j < count` within bounded allocation.
        let bss = unsafe { &*first_bss.add(j) };
        let (ssid, hidden) = decode_ssid(&bss.dot11Ssid.ucSSID, bss.dot11Ssid.uSSIDLength);
        let bssid = bss
            .dot11Bssid
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<Vec<_>>()
            .join(":");
        let freq_khz = bss.ulChCenterFrequency;
        let frequency_mhz = freq_khz / 1_000;
        let (band, channel) = freq_khz_to_band_channel(freq_khz);
        let phy_standard = phy_label_for_band(bss.dot11BssPhyType.0, band).to_owned();
        let meta = if hidden {
            None
        } else {
            avail_map.get(&ssid.to_lowercase())
        };
        let (security, auth_algorithm, cipher_algorithm) = match meta {
            Some(m) => (
                m.security.clone(),
                m.auth_algorithm.clone(),
                m.cipher_algorithm.clone(),
            ),
            None => (
                if hidden {
                    "Hidden / Unknown".to_owned()
                } else {
                    "Unknown".to_owned()
                },
                String::new(),
                String::new(),
            ),
        };
        out.push(NearbyWifi {
            ssid,
            bssid,
            signal_pct: bss.uLinkQuality.min(100),
            rssi_dbm: bss.lRssi,
            freq_khz,
            band: band.to_owned(),
            channel,
            frequency_mhz,
            phy_standard,
            security,
            auth_algorithm,
            cipher_algorithm,
            hidden,
            from_available_list_only: false,
        });
    }
    Ok(out)
}

/// Triggers `WlanScan` (non-blocking wait up to ~1.5 s), merges `WlanGetNetworkBssList` and
/// `WlanGetAvailableNetworkList`, and reports any OS permission/service note transparently.
pub fn scan_wifi_detailed() -> Result<WifiScanReport, PlatformError> {
    let client_guard = open_wlan_client()?;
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
    if if_count == 0 {
        return Ok(WifiScanReport {
            networks: Vec::new(),
            scan_triggered: false,
            bss_list_available: false,
            status_note: Some("No Wi-Fi adapter detected on this system.".to_owned()),
            bss_error_code: None,
        });
    }
    // SAFETY: pointer points to contiguous `WLAN_INTERFACE_INFO` entries inside `_list_guard`.
    let first_if =
        unsafe { ptr::addr_of!((*list_ptr).InterfaceInfo) as *const WLAN_INTERFACE_INFO };

    let mut merged: BTreeMap<(String, String), NearbyWifi> = BTreeMap::new();
    let mut any_scan_triggered = false;
    let mut any_bss_ok = false;
    let mut any_avail_ok = false;
    let mut first_bss_err: Option<u32> = None;
    let mut first_avail_err: Option<u32> = None;

    for i in 0..if_count as usize {
        // SAFETY: `i < if_count` inside valid list allocation.
        let info = unsafe { &*first_if.add(i) };
        let guid = &info.InterfaceGuid;

        let (initial_avail, avail_rc) = read_available_networks(client_guard.0, guid);
        if avail_rc == 0 {
            any_avail_ok = true;
        } else if first_avail_err.is_none() {
            first_avail_err = Some(avail_rc);
        }
        let initial_bss = read_bss_entries(client_guard.0, guid, &initial_avail);
        let initial_bss_count = match &initial_bss {
            Ok(list) => {
                any_bss_ok = true;
                for item in list {
                    merge_nearby(&mut merged, item.clone());
                }
                Some(list.len())
            }
            Err(code) => {
                if first_bss_err.is_none() {
                    first_bss_err = Some(*code);
                }
                None
            }
        };

        // Always trigger an active radio scan: `WlanScan` does NOT require Location permission
        // (only `WlanGetNetworkBssList` BSSID/channel details do). Skipping it when code 5 occurred
        // previously left SSIDs and signal percentages stale.
        // SAFETY: `client_guard.0` is live and `guid` is valid; optional SSID/IE/reserved are None.
        let scan_rc = unsafe { WlanScan(client_guard.0, guid, None, None, None) };
        if scan_rc == 0 {
            any_scan_triggered = true;
            let started = Instant::now();
            let base_count = initial_bss_count.unwrap_or(0);
            while started.elapsed() < SCAN_WAIT_BUDGET {
                thread::sleep(SCAN_POLL_STEP);
                let (avail_now, _) = read_available_networks(client_guard.0, guid);
                if let Ok(bss_now) = read_bss_entries(client_guard.0, guid, &avail_now) {
                    any_bss_ok = true;
                    let grew = bss_now.len() > base_count;
                    for item in bss_now {
                        merge_nearby(&mut merged, item);
                    }
                    if grew && started.elapsed() >= Duration::from_millis(500) {
                        break;
                    }
                } else {
                    // BSS details denied: stop polling BSS once available-network list refreshed.
                    if started.elapsed() >= Duration::from_millis(750) {
                        break;
                    }
                }
            }
        }

        // Final merge with available network list so SSIDs without BSS entries still surface.
        let (final_avail, final_avail_rc) = read_available_networks(client_guard.0, guid);
        if final_avail_rc == 0 {
            any_avail_ok = true;
        } else if first_avail_err.is_none() {
            first_avail_err = Some(final_avail_rc);
        }
        let mut present_ssids = BTreeMap::new();
        for n in merged.values() {
            if !n.hidden && !n.from_available_list_only {
                present_ssids.insert(n.ssid.to_lowercase(), true);
            }
        }
        for (lower_ssid, meta) in final_avail {
            if !present_ssids.contains_key(&lower_ssid) {
                let estimated_rssi = (meta.signal_pct as i32 / 2) - 100;
                merge_nearby(
                    &mut merged,
                    NearbyWifi {
                        ssid: meta.ssid,
                        bssid: String::new(),
                        signal_pct: meta.signal_pct,
                        rssi_dbm: estimated_rssi,
                        freq_khz: 0,
                        band: "Unknown".to_owned(),
                        channel: 0,
                        frequency_mhz: 0,
                        phy_standard: meta.phy_standard,
                        security: meta.security,
                        auth_algorithm: meta.auth_algorithm,
                        cipher_algorithm: meta.cipher_algorithm,
                        hidden: meta.hidden,
                        from_available_list_only: true,
                    },
                );
            }
        }
    }

    let mut networks: Vec<NearbyWifi> = merged.into_values().collect();
    networks.sort_by(|a, b| {
        b.signal_pct
            .cmp(&a.signal_pct)
            .then_with(|| a.ssid.to_lowercase().cmp(&b.ssid.to_lowercase()))
            .then_with(|| a.bssid.cmp(&b.bssid))
    });

    let status_note = if !any_bss_ok {
        if first_bss_err == Some(ERROR_ACCESS_DENIED) {
            if !networks.is_empty() {
                Some("Windows locked BSSID and channel numbers behind Location permission (code 5). SSID and signal strength are shown below.".to_owned())
            } else if first_avail_err == Some(ERROR_ACCESS_DENIED) && !any_avail_ok {
                Some("Windows 11 blocked nearby Wi-Fi scan results behind Location permission (code 5). Enable Location Access to view networks, BSSID, and channels.".to_owned())
            } else {
                Some("Windows requires Location permission for BSSID and channel details (code 5). No visible Wi-Fi networks were reported right now.".to_owned())
            }
        } else {
            first_bss_err.map(diagnose_bss_error)
        }
    } else if networks.is_empty() {
        Some("Scan completed, no nearby Wi-Fi networks found.".to_owned())
    } else {
        None
    };

    Ok(WifiScanReport {
        networks,
        scan_triggered: any_scan_triggered,
        bss_list_available: any_bss_ok,
        status_note,
        bss_error_code: if any_bss_ok { None } else { first_bss_err },
    })
}

fn merge_nearby(map: &mut BTreeMap<(String, String), NearbyWifi>, entry: NearbyWifi) {
    let key = (entry.bssid.clone(), entry.ssid.to_lowercase());
    let replace = match map.get(&key) {
        None => true,
        Some(prev) => entry.signal_pct >= prev.signal_pct,
    };
    if replace {
        map.insert(key, entry);
    }
}

/// Lists saved Windows Wi-Fi profiles and non-secret security metadata (never requests plaintext keys).
pub fn list_saved_wifi_profiles() -> Result<Vec<SavedWifiProfile>, PlatformError> {
    let client_guard = open_wlan_client()?;
    let mut list_ptr: *mut WLAN_INTERFACE_INFO_LIST = ptr::null_mut();
    // SAFETY: `client_guard.0` is live; output guarded by `WlanMem`.
    let enum_rc = unsafe { WlanEnumInterfaces(client_guard.0, None, &mut list_ptr) };
    if enum_rc != 0 || list_ptr.is_null() {
        return Err(PlatformError::Os(format!(
            "WlanEnumInterfaces failed with code {enum_rc}"
        )));
    }
    let _list_guard = WlanMem(list_ptr.cast::<c_void>());

    // SAFETY: bounded flexible array length inside `_list_guard`.
    let if_count = unsafe { (*list_ptr).dwNumberOfItems }.min(MAX_WIFI_INTERFACES);
    // SAFETY: pointer points to contiguous `WLAN_INTERFACE_INFO` entries.
    let first_if =
        unsafe { ptr::addr_of!((*list_ptr).InterfaceInfo) as *const WLAN_INTERFACE_INFO };

    let mut out = Vec::new();
    for i in 0..if_count as usize {
        // SAFETY: `i < if_count` inside valid list allocation.
        let info = unsafe { &*first_if.add(i) };
        let guid_str = crate::nic::guid_to_canonical_string(&info.InterfaceGuid);
        let iface_desc = utf16z(&info.strInterfaceDescription);

        let mut prof_list_ptr: *mut WLAN_PROFILE_INFO_LIST = ptr::null_mut();
        // SAFETY: live WLAN handle and valid interface GUID; output owned by `WlanMem`.
        let rc = unsafe {
            WlanGetProfileList(
                client_guard.0,
                &info.InterfaceGuid,
                None,
                &mut prof_list_ptr,
            )
        };
        if rc != 0 || prof_list_ptr.is_null() {
            continue;
        }
        let _prof_guard = WlanMem(prof_list_ptr.cast::<c_void>());
        // SAFETY: bounded flexible array length inside `_prof_guard`.
        let p_count = unsafe { (*prof_list_ptr).dwNumberOfItems }.min(MAX_SAVED_PROFILES);
        // SAFETY: `ProfileInfo` is the flexible array tail of `WLAN_PROFILE_INFO_LIST`.
        let first_prof =
            unsafe { ptr::addr_of!((*prof_list_ptr).ProfileInfo) as *const WLAN_PROFILE_INFO };

        for j in 0..p_count as usize {
            // SAFETY: `j < p_count` inside valid allocation.
            let pinfo = unsafe { &*first_prof.add(j) };
            let name = utf16z(&pinfo.strProfileName);
            if name.is_empty() {
                continue;
            }
            let name_w = utf16_null_terminated(&name);
            let mut xml_ptr = PWSTR::null();
            let mut flags: u32 = 0; // Never request plaintext keys when listing profiles.
                                    // SAFETY: `name_w` is NUL-terminated UTF-16 and lives across the call; `flags = 0`.
            let get_rc = unsafe {
                WlanGetProfile(
                    client_guard.0,
                    &info.InterfaceGuid,
                    PCWSTR(name_w.as_ptr()),
                    None,
                    &mut xml_ptr,
                    Some(&mut flags),
                    None,
                )
            };
            let summary = if get_rc == 0 && !xml_ptr.is_null() {
                let xml_guard = ZeroizingWlanWstr(xml_ptr);
                let xml = xml_guard.to_zeroizing_string();
                parse_profile_security_summary(&xml)
            } else {
                Default::default()
            };
            out.push(SavedWifiProfile {
                interface_guid: guid_str.clone(),
                interface_description: iface_desc.clone(),
                ssid: summary.ssid.unwrap_or_else(|| name.clone()),
                name,
                security: if summary.security.is_empty() {
                    "Unknown".to_owned()
                } else {
                    summary.security
                },
                auth_algorithm: summary.auth_algorithm,
                cipher_algorithm: summary.cipher_algorithm,
                has_password: summary.has_shared_key,
            });
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    Ok(out)
}

/// Explicitly retrieves a saved Wi-Fi profile's plaintext passphrase via `WLAN_PROFILE_GET_PLAINTEXT_KEY`.
///
/// The OS-allocated XML string and temporary Rust copy are both zeroized before drop.
/// Returns `Ok(None)` for Open/OWE/Enterprise profiles without a `<sharedKey>`.
pub fn get_saved_wifi_password(
    interface_guid: &str,
    profile_name: &str,
) -> Result<Option<SecretString>, PlatformError> {
    if profile_name.is_empty() || profile_name.len() > 255 || profile_name.contains('\0') {
        return Err(PlatformError::Os("invalid Wi-Fi profile name".to_owned()));
    }
    let guid = parse_guid(interface_guid)
        .ok_or_else(|| PlatformError::Os("invalid Wi-Fi interface GUID".to_owned()))?;
    let client_guard = open_wlan_client()?;
    let name_w = utf16_null_terminated(profile_name);
    let mut xml_ptr = PWSTR::null();
    let mut flags: u32 = WLAN_PROFILE_GET_PLAINTEXT_KEY;
    // SAFETY: `client_guard.0` is live, `guid` is valid stack storage, `name_w` is NUL-terminated
    // UTF-16 alive for the call, and `xml_ptr` is immediately wrapped in `ZeroizingWlanWstr`.
    let rc = unsafe {
        WlanGetProfile(
            client_guard.0,
            &guid,
            PCWSTR(name_w.as_ptr()),
            None,
            &mut xml_ptr,
            Some(&mut flags),
            None,
        )
    };
    if rc != 0 || xml_ptr.is_null() {
        let msg = match rc {
            ERROR_ACCESS_DENIED => {
                "Windows denied reading this Wi-Fi password (policy or elevation required)."
                    .to_owned()
            }
            ERROR_NOT_FOUND => "Saved Wi-Fi profile was not found.".to_owned(),
            _ => format!("WlanGetProfile failed with code {rc}"),
        };
        return Err(PlatformError::Os(msg));
    }
    let xml_guard = ZeroizingWlanWstr(xml_ptr);
    let xml = xml_guard.to_zeroizing_string();
    extract_wifi_key_material(&xml).map_err(|err| PlatformError::Os(err.to_string()))
}

/// Requests Windows Location consent via WinRT `Geolocator.RequestAccessAsync`.
///
/// Returns `Ok(true)` only when the user/system reports `Allowed`. Call from a worker thread
/// (never the GPUI render thread) because this blocks on the OS consent dialog result.
pub fn request_location_access() -> Result<bool, PlatformError> {
    use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator};
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    // SAFETY: called on a worker thread; `CoInitializeEx` is balanced by `CoUninitialize` below
    // only when this call performed the initialization (`S_OK` or `S_FALSE`, i.e. `is_ok()`).
    let initialized_here = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
    let result = (|| {
        let status = Geolocator::RequestAccessAsync()
            .and_then(|op| op.join())
            .map_err(|e| PlatformError::Os(format!("WinRT location request failed: {e}")))?;
        Ok(status == GeolocationAccessStatus::Allowed)
    })();
    if initialized_here {
        // SAFETY: matching `CoInitializeEx` succeeded on this thread; balanced uninitialization.
        unsafe { windows::Win32::System::Com::CoUninitialize() };
    }
    result
}

/// Opens Windows Settings directly on Privacy > Location so the user can toggle Location on.
pub fn open_location_settings() -> Result<(), PlatformError> {
    use windows::core::HSTRING;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let target = HSTRING::from("ms-settings:privacy-location");
    // SAFETY: `target` is a NUL-terminated `HSTRING` alive for the call; null verb uses default open.
    let res = unsafe {
        ShellExecuteW(
            None,
            None,
            PCWSTR(target.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    let code = res.0 as isize;
    if code <= 32 {
        return Err(PlatformError::Os(format!(
            "ShellExecute ms-settings:privacy-location failed (code {code})"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_canonical_and_braced_guids() {
        let g1 = parse_guid("12345678-1234-5678-9abc-def012345678").expect("plain guid");
        let g2 = parse_guid("{12345678-1234-5678-9ABC-DEF012345678}").expect("braced guid");
        assert_eq!(g1, g2);
        assert!(parse_guid("not-a-guid").is_none());
    }

    #[test]
    fn wlan_status_and_profiles_query_are_safe() {
        let res = query_wifi_status();
        if let Ok(list) = &res {
            for item in list {
                if item.is_connected {
                    assert!(item.signal_quality_pct.unwrap_or(0) <= 100);
                }
            }
        }
        // Listing saved profiles never panics and never requests plaintext keys.
        let _ = list_saved_wifi_profiles();
    }

    #[test]
    fn rejects_invalid_profile_password_inputs() {
        assert!(get_saved_wifi_password("bad-guid", "Sample").is_err());
        assert!(get_saved_wifi_password("12345678-1234-5678-9abc-def012345678", "").is_err());
        assert!(
            get_saved_wifi_password("12345678-1234-5678-9abc-def012345678", "bad\0name").is_err()
        );
    }
}
