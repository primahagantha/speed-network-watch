//! Cross-platform facade over OS-specific modules so callers need no `#[cfg(windows)]` blocks.

use thiserror::Error;

use crate::{NetworkInfoSnapshot, PingOutcome, WifiInterfaceStatus};
use speed_network_watch_core::nic_source::NicSource;
#[cfg(not(windows))]
use speed_network_watch_core::nic_source::NicSourceError;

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
