//! Adapter domain model and deterministic classification from interface type + name/description.
//!
//! Classification order matters (VPN before virtual, Virtual before WiFi so "Wi-Fi Direct Virtual"
//! is never treated as physical Wi-Fi, Tunnel separate from physical).

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// Well-known IANA interface types from Win32 `MIB_IF_ROW2::Type`.
pub const IF_TYPE_ETHERNET_CSMACD: u32 = 6;
pub const IF_TYPE_IEEE80211: u32 = 71;
pub const IF_TYPE_PPP: u32 = 23;
pub const IF_TYPE_SOFTWARE_LOOPBACK: u32 = 24;
pub const IF_TYPE_TUNNEL: u32 = 131;
pub const IF_TYPE_WWANPP: u32 = 243;
pub const IF_TYPE_WWANPP2: u32 = 244;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AdapterKind {
    Ethernet,
    WiFi,
    MobileBroadband,
    Vpn,
    Virtual,
    Loopback,
    Tunnel,
    FilterDriver,
    Ppp,
    Other,
}

impl AdapterKind {
    /// True for physical last-mile transports safe to sum without double-counting tunnels.
    pub fn is_physical_transport(self) -> bool {
        matches!(self, Self::Ethernet | Self::WiFi | Self::MobileBroadband)
    }

    /// Short, language-neutral display label for tables and badges.
    pub fn label(self) -> &'static str {
        match self {
            Self::Ethernet => "Ethernet",
            Self::WiFi => "Wi-Fi",
            Self::MobileBroadband => "Mobile",
            Self::Vpn => "VPN",
            Self::Virtual => "Virtual",
            Self::Loopback => "Loopback",
            Self::Tunnel => "Tunnel",
            Self::FilterDriver => "Filter",
            Self::Ppp => "PPP",
            Self::Other => "Other",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdapterSnapshot {
    /// Stable adapter GUID string (canonical lowercase hex without braces).
    pub id: String,
    pub index: u32,
    pub name: String,
    pub description: String,
    pub kind: AdapterKind,
    pub is_up: bool,
    /// Maximum link speed in bits per second (from `ReceiveLinkSpeed`/`TransmitLinkSpeed`).
    pub link_speed_bps: u64,
    /// Cumulative bytes received since boot (`InOctets`).
    pub rx_bytes: u64,
    /// Cumulative bytes sent since boot (`OutOctets`).
    pub tx_bytes: u64,
    pub mac: Option<String>,
    /// True when OS route lookup (`GetBestInterface`) routes internet traffic through this interface.
    pub is_default_route: bool,
}

pub fn classify_adapter(if_type: u32, name: &str, description: &str) -> AdapterKind {
    if if_type == IF_TYPE_SOFTWARE_LOOPBACK {
        return AdapterKind::Loopback;
    }

    let text = format!("{} {}", name.to_lowercase(), description.to_lowercase());

    // Transition tunnel protocols like "Microsoft ISATAP Adapter" contain the substring "tap adapter"
    // (isatap adapter -> ...tap adapter). Classify pure transition tunnels BEFORE TAP VPN matching,
    // unless an explicit VPN brand is also present.
    if contains_any(&text, &["isatap", "6to4", "teredo", "ip-https"])
        && !contains_any(
            &text,
            &[
                "wintun",
                "wireguard",
                "openvpn",
                "tailscale",
                "zerotier",
                "nordlynx",
            ],
        )
    {
        return AdapterKind::Tunnel;
    }

    if contains_any(
        &text,
        &[
            "wintun",
            "tap-windows",
            "tap adapter",
            "wireguard",
            "openvpn",
            "nordlynx",
            "tailscale",
            "zerotier",
            "protonvpn",
            "proton vpn",
            "cloudflare warp",
            "cloudflarewarp",
            "forticlient",
            "fortisslvpn",
            "fortinet",
            "anyconnect",
            "cisco vpn",
            "globalprotect",
            "palo alto",
            "juniper",
            "pulse secure",
            "ivanti",
            "checkpoint",
            "check point",
            "sangfor",
            "easyconnect",
            "nordvpn",
            "expressvpn",
            "surfshark",
            "mullvad",
            "private internet access",
            "outline",
            "amnezia",
            "softether",
            "vpn",
        ],
    ) {
        return AdapterKind::Vpn;
    }

    if contains_any(
        &text,
        &[
            "hyper-v",
            "vethernet",
            "virtual switch",
            "vmware",
            "vmnet",
            "virtualbox",
            "vbox",
            "host-only",
            "docker",
            "wsl",
            "wi-fi direct virtual",
            "microsoft wi-fi direct",
            "km-test",
            "kernel debug",
            "ndis virtual",
            "virtual adapter",
        ],
    ) {
        return AdapterKind::Virtual;
    }

    if contains_any(
        &text,
        &[
            "wfp ",
            "-wfp",
            "lightweight filter",
            "qos packet scheduler",
            "packet scheduler",
            "npcap packet driver",
            "npcap",
            "winpcap",
            "mac layer",
            "802.3 mac",
            "native mac",
            "minifilter",
            "filter-00",
        ],
    ) || (text.contains("filter") && text.contains("driver"))
    {
        return AdapterKind::FilterDriver;
    }

    if if_type == IF_TYPE_TUNNEL
        || contains_any(&text, &["isatap", "6to4", "teredo", "ip-https", "tunnel"])
    {
        return AdapterKind::Tunnel;
    }

    match if_type {
        IF_TYPE_ETHERNET_CSMACD => AdapterKind::Ethernet,
        IF_TYPE_IEEE80211 => AdapterKind::WiFi,
        IF_TYPE_WWANPP | IF_TYPE_WWANPP2 => AdapterKind::MobileBroadband,
        IF_TYPE_PPP => AdapterKind::Ppp,
        _ => AdapterKind::Other,
    }
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_real_world_windows_adapters() {
        assert_eq!(
            classify_adapter(24, "Loopback Pseudo-Interface 1", ""),
            AdapterKind::Loopback
        );
        assert_eq!(
            classify_adapter(6, "Ethernet 3", "Realtek PCIe GbE Family Controller"),
            AdapterKind::Ethernet
        );
        assert_eq!(
            classify_adapter(71, "Wi-Fi", "Intel(R) Wi-Fi 6 AX201 160MHz"),
            AdapterKind::WiFi
        );
        assert_eq!(
            classify_adapter(
                71,
                "Local Area Connection* 3",
                "Microsoft Wi-Fi Direct Virtual Adapter"
            ),
            AdapterKind::Virtual
        );
        assert_eq!(
            classify_adapter(6, "Tailscale", "Tailscale Tunnel"),
            AdapterKind::Vpn
        );
        assert_eq!(
            classify_adapter(131, "OpenVPN TAP-Windows6", "TAP-Windows Adapter V9"),
            AdapterKind::Vpn
        );
        assert_eq!(
            classify_adapter(131, "WireGuard (Wintun)", "Wintun Userspace Tunnel"),
            AdapterKind::Vpn
        );
        assert_eq!(
            classify_adapter(
                6,
                "vEthernet (Default Switch)",
                "Hyper-V Virtual Ethernet Adapter"
            ),
            AdapterKind::Virtual
        );
        assert_eq!(
            classify_adapter(131, "Local Area Connection* 8", "Microsoft ISATAP Adapter"),
            AdapterKind::Tunnel
        );
        assert_eq!(
            classify_adapter(71, "Wi-Fi", "Qualcomm Wi-Fi Direct Adapter ISATAP tunnel"),
            AdapterKind::Tunnel
        );
        assert_eq!(
            classify_adapter(6, "Npcap", "Npcap Packet Driver (NPF) Filter"),
            AdapterKind::FilterDriver
        );
        assert_eq!(
            classify_adapter(
                6,
                "Ethernet 3-WFP Native MAC Layer LightWeight Filter-0000",
                "Realtek PCIe GbE-WFP Native MAC Layer LightWeight Filter-0000"
            ),
            AdapterKind::FilterDriver
        );
        assert_eq!(
            classify_adapter(
                6,
                "Ethernet 3-QoS Packet Scheduler-0000",
                "Realtek PCIe GbE-QoS Packet Scheduler-0000"
            ),
            AdapterKind::FilterDriver
        );
        assert_eq!(
            classify_adapter(
                6,
                "Ethernet 3-Npcap Packet Driver (NPCAP)-0000",
                "Npcap Packet Driver (NPCAP)"
            ),
            AdapterKind::FilterDriver
        );
        assert_eq!(
            classify_adapter(243, "Mobile Broadband", "Quectel LTE WWAN"),
            AdapterKind::MobileBroadband
        );
    }

    #[test]
    fn physical_transport_excludes_tunnels_and_vpn() {
        assert!(AdapterKind::Ethernet.is_physical_transport());
        assert!(AdapterKind::WiFi.is_physical_transport());
        assert!(!AdapterKind::Vpn.is_physical_transport());
        assert!(!AdapterKind::Tunnel.is_physical_transport());
    }
}
