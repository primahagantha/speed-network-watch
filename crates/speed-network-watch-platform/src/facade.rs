//! Cross-platform facade over OS-specific modules so callers need no `#[cfg(windows)]` blocks.

use thiserror::Error;

use crate::{NetworkInfoSnapshot, PingOutcome, WifiInterfaceStatus};
use speed_network_watch_core::connections::SocketEntry;
use speed_network_watch_core::diagnostics::{DnsBenchResult, TraceHop};
use speed_network_watch_core::lan::LanDevice;
use speed_network_watch_core::nic_source::NicSource;
#[cfg(not(windows))]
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

#[cfg(not(windows))]
pub fn default_nic_source() -> impl NicSource {
    UnsupportedNicSource
}

#[cfg(not(windows))]
pub struct UnsupportedNicSource;

#[cfg(not(windows))]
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
    #[cfg(not(windows))]
    {
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn network_info() -> Result<NetworkInfoSnapshot, PlatformError> {
    #[cfg(windows)]
    {
        crate::network_info::query_network_info()
    }
    #[cfg(not(windows))]
    {
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn ping_host(target: &str, count: u32, timeout_ms: u32) -> Result<PingOutcome, PlatformError> {
    #[cfg(windows)]
    {
        crate::ping::ping_host(target, count, timeout_ms)
    }
    #[cfg(not(windows))]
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
    #[cfg(not(windows))]
    {
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn set_autostart_enabled(enabled: bool) -> Result<(), PlatformError> {
    #[cfg(windows)]
    {
        crate::autostart::set_enabled(enabled)
    }
    #[cfg(not(windows))]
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
    #[cfg(not(windows))]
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
    #[cfg(not(windows))]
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
    #[cfg(not(windows))]
    {
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn scan_lan_devices() -> Result<Vec<LanDevice>, PlatformError> {
    #[cfg(windows)]
    {
        crate::lan::scan_lan_devices()
    }
    #[cfg(not(windows))]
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
    #[cfg(not(windows))]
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
    #[cfg(not(windows))]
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
    #[cfg(not(windows))]
    {
        Err(PlatformError::UnsupportedOs)
    }
}

pub fn list_saved_wifi_profiles() -> Result<Vec<SavedWifiProfile>, PlatformError> {
    #[cfg(windows)]
    {
        crate::wlan::list_saved_wifi_profiles()
    }
    #[cfg(not(windows))]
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
    #[cfg(not(windows))]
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
    #[cfg(not(windows))]
    {
        None
    }
}
