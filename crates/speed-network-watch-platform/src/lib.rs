//! Windows operating-system boundary for Speed Network Watch.
//!
//! Every `unsafe` block lives in this crate (plus the designated Win32 shell files in
//! `speed-network-watch-app`: `tray.rs`, `console.rs`, `win32.rs`) and must carry a `// SAFETY:` comment
//! explaining pointer validity, lifetimes, buffer sizes, and deallocation pairing.

mod facade;

pub use facade::*;

#[cfg(windows)]
pub mod nic;

pub mod file_dialog;

#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(windows)]
pub(crate) mod autostart;
#[cfg(windows)]
pub(crate) mod dpapi;
#[cfg(windows)]
pub(crate) mod lan;
#[cfg(windows)]
pub(crate) mod network_info;
#[cfg(windows)]
pub(crate) mod ping;
#[cfg(windows)]
pub(crate) mod power;
#[cfg(windows)]
pub(crate) mod sockets;
#[cfg(windows)]
pub(crate) mod wlan;

use serde::Serialize;

/// Host & adapter network summary for the Network Info page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct NetworkInfoSnapshot {
    pub hostname: String,
    pub os_description: String,
    pub dns_servers: Vec<String>,
    pub default_gateway: Option<String>,
    pub local_ipv4: Option<String>,
    #[serde(default)]
    pub local_ipv6: Option<String>,
    #[serde(default)]
    pub primary_adapter: Option<String>,
    #[serde(default)]
    pub adapter_description: Option<String>,
    #[serde(default)]
    pub adapter_type: Option<String>,
    #[serde(default)]
    pub mac_address: Option<String>,
    #[serde(default)]
    pub mtu: Option<u32>,
    #[serde(default)]
    pub link_speed_mbps: Option<u64>,
    #[serde(default)]
    pub ipv4_prefix_len: Option<u8>,
    #[serde(default)]
    pub dns_suffix: Option<String>,
    #[serde(default)]
    pub dhcp_enabled: Option<bool>,
    #[serde(default)]
    pub dhcp_server: Option<String>,
}

/// Live Wi-Fi association summary queried via WLAN AutoConfig (`wlanapi.dll`).
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
pub struct WifiInterfaceStatus {
    pub interface_guid: String,
    pub description: String,
    pub is_connected: bool,
    pub ssid: Option<String>,
    pub profile_name: Option<String>,
    pub signal_quality_pct: Option<u32>,
    pub bssid: Option<String>,
    pub phy_standard: Option<String>,
    pub rx_rate_mbps: Option<f64>,
    pub tx_rate_mbps: Option<f64>,
}

impl WifiInterfaceStatus {
    pub fn disconnected(description: String, guid: String) -> Self {
        Self {
            interface_guid: guid,
            description,
            is_connected: false,
            ssid: None,
            profile_name: None,
            signal_quality_pct: None,
            bssid: None,
            phy_standard: None,
            rx_rate_mbps: None,
            tx_rate_mbps: None,
        }
    }
}

/// Aggregated ICMP echo results computed from real Win32 `IcmpSendEcho2` replies.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PingOutcome {
    pub target: String,
    pub sent: u32,
    pub received: u32,
    pub loss_percent: f64,
    pub min_ms: Option<f64>,
    pub avg_ms: Option<f64>,
    pub max_ms: Option<f64>,
    pub jitter_ms: Option<f64>,
    pub samples_ms: Vec<f64>,
    pub error: Option<String>,
}
