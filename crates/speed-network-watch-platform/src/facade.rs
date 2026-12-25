//! Cross-platform facade over OS-specific modules so callers need no `#[cfg(windows)]` blocks.

use thiserror::Error;

use crate::{NetworkInfoSnapshot, PingOutcome, WifiInterfaceStatus};
use speed_network_watch_core::connections::SocketEntry;
use speed_network_watch_core::diagnostics::{DnsBenchResult, TraceHop};
use speed_network_watch_core::lan::LanDevice;
use speed_network_watch_core::nic_source::NicSource;
#[cfg(not(any(windows, target_os = "linux")))]
use speed_network_watch_core::nic_source::NicSourceError;
use speed_network_watch_core::secret::SecretString;
use speed_network_watch_core::wifi_analyzer::{NearbyWifi, SavedWifiProfile, WifiScanReport};

#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("unsupported operating system for this feature")]
    UnsupportedOs,
    #[error("OS error: {0}")]
    Os(String),
}

#[cfg(windows)]
pub fn default_nic_source() -> impl NicSource {
    crate::nic::WindowsNicSource
}

#[cfg(target_os = "linux")]
pub fn default_nic_source() -> impl NicSource {
    crate::linux::LinuxNicSource
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn default_nic_source() -> impl NicSource {
    UnsupportedNicSource
}

#[cfg(not(any(windows, target_os = "linux")))]
pub struct UnsupportedNicSource;

#[cfg(not(any(windows, target_os = "linux")))]
impl NicSource for UnsupportedNicSource {
    fn snapshot(
        &self,
    ) -> Result<Vec<speed_network_watch_core::adapter::AdapterSnapshot>, NicSourceError> {
        Err(NicSourceError::UnsupportedOs)
    }
}

pub fn wifi_status() -> Result<Vec<WifiInterfaceStatus>, PlatformError> {
    #[cfg(windows)]
    {
        crate::wlan::query_wifi_status()
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux::wifi_status()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn network_info() -> Result<NetworkInfoSnapshot, PlatformError> {
    #[cfg(windows)]
    {
        crate::network_info::query_network_info()
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux::network_info()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn ping_host(target: &str, count: u32, timeout_ms: u32) -> Result<PingOutcome, PlatformError> {
    #[cfg(windows)]
    {
        crate::ping::ping_host(target, count, timeout_ms)
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux::ping_host(target, count, timeout_ms)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (target, count, timeout_ms);
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn get_autostart_enabled() -> Result<bool, PlatformError> {
    #[cfg(windows)]
    {
        crate::autostart::get_enabled()
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux::get_autostart_enabled()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn set_autostart_enabled(enabled: bool) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        crate::autostart::set_enabled(enabled)
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux::set_autostart_enabled(enabled)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = enabled;
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn protect_bytes(plaintext: &[u8]) -> Result<Vec<u8>, PlatformError> {
    #[cfg(windows)]
    {
        crate::dpapi::protect(plaintext)
    }
    #[cfg(target_os = "linux")]
    {
        Ok(crate::linux::protect_bytes(plaintext))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = plaintext;
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn unprotect_bytes(ciphertext: &[u8]) -> Result<Vec<u8>, PlatformError> {
    #[cfg(windows)]
    {
        crate::dpapi::unprotect(ciphertext)
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux::unprotect_bytes(ciphertext)
            .ok_or_else(|| PlatformError::Os("ciphertext decode failed".to_owned()))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = ciphertext;
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn active_connections() -> Result<Vec<SocketEntry>, PlatformError> {
    #[cfg(windows)]
    {
        crate::sockets::query_active_connections()
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux::active_connections()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn scan_lan_devices() -> Result<Vec<LanDevice>, PlatformError> {
    #[cfg(windows)]
    {
        crate::lan::scan_lan_devices()
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux::scan_lan_devices()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn traceroute_host(
    target: &str,
    max_hops: u8,
    timeout_ms: u32,
) -> Result<Vec<TraceHop>, PlatformError> {
    #[cfg(windows)]
    {
        crate::ping::traceroute_host(target, max_hops, timeout_ms)
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux::traceroute_host(target, max_hops, timeout_ms)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (target, max_hops, timeout_ms);
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn dns_benchmark(
    servers: &[(String, String)],
    domain: &str,
    timeout_ms: u32,
) -> Vec<DnsBenchResult> {
    #[cfg(windows)]
    {
        crate::ping::dns_benchmark(servers, domain, timeout_ms)
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux::dns_benchmark(servers, domain, timeout_ms)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (servers, domain, timeout_ms);
        Vec::new()
    }
}

pub fn nearby_wifi() -> Result<Vec<NearbyWifi>, PlatformError> {
    scan_wifi_detailed().map(|report| report.networks)
}

pub fn scan_wifi_detailed() -> Result<WifiScanReport, PlatformError> {
    #[cfg(windows)]
    {
        crate::wlan::scan_wifi_detailed()
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux::scan_wifi_detailed()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn list_saved_wifi_profiles() -> Result<Vec<SavedWifiProfile>, PlatformError> {
    #[cfg(windows)]
    {
        crate::wlan::list_saved_wifi_profiles()
    }
    #[cfg(target_os = "linux")]
    {
        Ok(Vec::new())
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn get_saved_wifi_password(
    interface_guid: &str,
    profile_name: &str,
) -> Result<Option<SecretString>, PlatformError> {
    #[cfg(windows)]
    {
        crate::wlan::get_saved_wifi_password(interface_guid, profile_name)
    }
    #[cfg(target_os = "linux")]
    {
        let _ = (interface_guid, profile_name);
        Ok(None)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (interface_guid, profile_name);
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn is_on_battery() -> Option<bool> {
    #[cfg(windows)]
    {
        crate::power::is_on_battery()
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux::is_on_battery()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        None
    }
}

pub fn battery_percent() -> Option<f64> {
    #[cfg(windows)]
    {
        crate::power::battery_percent()
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux::battery_percent()
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        None
    }
}

/// Requests Location consent (Windows WinRT). On Linux returns `Ok(true)` (no location gate on nmcli).
pub fn request_location_access() -> Result<bool, PlatformError> {
    #[cfg(windows)]
    {
        crate::wlan::request_location_access()
    }
    #[cfg(target_os = "linux")]
    {
        Ok(true)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Err(PlatformError::UnsupportedOs)
    }
}

/// Opens the OS location privacy settings page.
pub fn open_location_settings() -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        crate::wlan::open_location_settings()
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux::open_path_or_url("https://support.mozilla.org/en-US/kb/location-sharing")
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        Err(PlatformError::UnsupportedOs)
    }
}

/// Opens a local directory or HTTP(S) URL in the OS file manager / browser.
pub fn open_folder_or_url(target: &str) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        if target.is_empty() || target.chars().any(|c| c.is_control()) {
            return Err(PlatformError::Os("empty/control path".to_owned()));
        }
        let wide: Vec<u16> = std::ffi::OsStr::new(target)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: `wide` is NUL-terminated and alive for the call; ShellExecuteW copies its args.
        let res =
            unsafe { ShellExecuteW(None, None, PCWSTR(wide.as_ptr()), None, None, SW_SHOWNORMAL) };
        if (res.0 as isize) <= 32 {
            return Err(PlatformError::Os(format!(
                "ShellExecute failed (code {})",
                res.0 as isize
            )));
        }
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        crate::linux::open_path_or_url(target)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = target;
        Err(PlatformError::UnsupportedOs)
    }
}

/// Opens a native OS file picker for PNG, WebP, or SVG icons. Run off the UI thread.
pub fn pick_icon_file() -> Result<Option<std::path::PathBuf>, PlatformError> {
    crate::file_dialog::pick_icon_file()
}

/// Opens a native OS file picker for a local IPv4 GeoIP CSV file. Run off the UI thread.
pub fn pick_geoip_file() -> Result<Option<std::path::PathBuf>, PlatformError> {
    crate::file_dialog::pick_geoip_file()
}

/// Opens a native OS file picker for a local IP/CIDR blocklist CSV file. Run off the UI thread.
pub fn pick_blocklist_file() -> Result<Option<std::path::PathBuf>, PlatformError> {
    crate::file_dialog::pick_blocklist_file()
}
