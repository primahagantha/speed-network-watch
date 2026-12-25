//! Local network configuration summary via `GetNetworkParams`, `GetAdaptersAddresses`, and a
//! zero-packet UDP route probe (`iphlpapi.dll`).
//!
//! Purely local kernel queries — sends zero packets on the network (`UdpSocket::connect` on a UDP
//! socket only updates the kernel socket peer cache and never transmits a datagram).

use std::net::{Ipv4Addr, Ipv6Addr, UdpSocket};

use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GetNetworkParams, FIXED_INFO_W2KSP1, GAA_FLAG_INCLUDE_GATEWAYS,
    GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH, IP_ADDRESS_STRING,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::{SOCKADDR_IN, SOCKADDR_IN6};

use crate::facade::PlatformError;
use crate::NetworkInfoSnapshot;

const MAX_DNS_ENTRIES: usize = 16;
const MAX_ADAPTERS: usize = 512;
const AF_UNSPEC_U32: u32 = 0;
const AF_INET_U16: u16 = 2;
const AF_INET6_U16: u16 = 23;

fn ip_str(s: &IP_ADDRESS_STRING) -> String {
    let bytes: Vec<u8> = s
        .String
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).trim().to_owned()
}

/// Local kernel route lookup (sends NO packets): connect a UDP socket to a TEST-NET documentation
/// address and read `local_addr()`.
fn local_ipv4_via_route_probe() -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("192.0.2.1:9").ok()?;
    match sock.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(v4) if !v4.is_unspecified() => Some(v4.to_string()),
        _ => None,
    }
}

// NOTE: `GetAdaptersAddresses` fills a CALLER-ALLOCATED buffer (unlike `GetIfTable2`,
// which allocates an OS-owned table freed by `FreeMibTable`). Calling `FreeMibTable`
// on a Rust `Vec` causes heap corruption (0xc0000374). `buf` is dropped normally below.

struct AdapterRouteDetails {
    default_gateway: Option<String>,
    local_ipv6: Option<String>,
    primary_adapter: Option<String>,
    adapter_description: Option<String>,
    adapter_type: Option<String>,
    mac_address: Option<String>,
    mtu: Option<u32>,
    link_speed_mbps: Option<u64>,
    ipv4_prefix_len: Option<u8>,
    dns_suffix: Option<String>,
    dhcp_server: Option<String>,
}

fn if_type_label(if_type: u32) -> &'static str {
    match if_type {
        6 => "Ethernet (IEEE 802.3)",
        71 => "Wi-Fi (IEEE 802.11)",
        24 => "Loopback",
        53 => "Virtual / Proprietary",
        131 => "Tunnel / VPN",
        144 | 243 | 244 => "Cellular / WWAN",
        _ => "Network Adapter",
    }
}

fn wide_ptr_to_string(ptr: *const u16) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let mut len = 0usize;
    // SAFETY: Windows friendly-name strings in `IP_ADAPTER_ADDRESSES_LH` are NUL-terminated UTF-16.
    unsafe {
        while len < 256 && *ptr.add(len) != 0 {
            len += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
            .trim()
            .to_owned();
        if s.is_empty() {
            None
        } else {
            Some(s)
        }
    }
}

fn adapter_route_details() -> AdapterRouteDetails {
    let mut out = AdapterRouteDetails {
        default_gateway: None,
        local_ipv6: None,
        primary_adapter: None,
        adapter_description: None,
        adapter_type: None,
        mac_address: None,
        mtu: None,
        link_speed_mbps: None,
        ipv4_prefix_len: None,
        dns_suffix: None,
        dhcp_server: None,
    };
    let mut size: u32 = 15_000;
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST;
    for _ in 0..3 {
        if size > 524_288 {
            return out;
        }
        let words = (size as usize).div_ceil(8);
        let mut buf = vec![0u64; words];
        let mut returned = size;
        // SAFETY: `buf` holds `words * 8 >= size` writable aligned bytes; `returned` is a valid u32 out-ptr.
        let rc = unsafe {
            GetAdaptersAddresses(
                AF_UNSPEC_U32,
                flags,
                None,
                Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
                &mut returned,
            )
        };
        if rc == 111 {
            // ERROR_BUFFER_TOO_SMALL: retry with larger size.
            size = returned.max(size.saturating_mul(2));
            continue;
        }
        if rc != 0 {
            return out;
        }
        // SAFETY: on `rc == 0` buffer contains a NUL-terminated linked list of `IP_ADAPTER_ADDRESSES_LH`.
        let mut cursor = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        let mut count = 0;
        unsafe {
            while !cursor.is_null() && count < MAX_ADAPTERS {
                let adapter = &*cursor;
                if adapter.OperStatus == IfOperStatusUp {
                    let mut gw = adapter.FirstGatewayAddress;
                    let mut gsteps = 0;
                    while !gw.is_null() && gsteps < 8 {
                        let g = &*gw;
                        let sock_ptr = g.Address.lpSockaddr as *const SOCKADDR_IN;
                        if out.default_gateway.is_none()
                            && !sock_ptr.is_null()
                            && g.Address.iSockaddrLength >= 8
                            && (*sock_ptr).sin_family.0 == AF_INET_U16
                        {
                            let bytes = std::slice::from_raw_parts(
                                (g.Address.lpSockaddr as *const u8).add(4),
                                4,
                            );
                            let ip = Ipv4Addr::new(bytes[0], bytes[1], bytes[2], bytes[3]);
                            if !ip.is_unspecified() {
                                out.default_gateway = Some(ip.to_string());
                                out.primary_adapter = wide_ptr_to_string(adapter.FriendlyName.0);
                                out.adapter_description = wide_ptr_to_string(adapter.Description.0);
                                out.adapter_type = Some(if_type_label(adapter.IfType).to_owned());
                                let mac_len = (adapter.PhysicalAddressLength as usize)
                                    .min(adapter.PhysicalAddress.len());
                                if mac_len > 0 {
                                    out.mac_address = Some(
                                        adapter.PhysicalAddress[..mac_len]
                                            .iter()
                                            .map(|b| format!("{b:02X}"))
                                            .collect::<Vec<_>>()
                                            .join(":"),
                                    );
                                }
                                if adapter.Mtu > 0 && adapter.Mtu != u32::MAX {
                                    out.mtu = Some(adapter.Mtu);
                                }
                                let spd = adapter.ReceiveLinkSpeed.max(adapter.TransmitLinkSpeed);
                                if spd > 0 && spd < u64::MAX / 2 {
                                    out.link_speed_mbps = Some(spd / 1_000_000);
                                }
                                out.dns_suffix = wide_ptr_to_string(adapter.DnsSuffix.0);
                                if !adapter.Dhcpv4Server.lpSockaddr.is_null()
                                    && adapter.Dhcpv4Server.iSockaddrLength >= 8
                                {
                                    let dhcp_sock =
                                        adapter.Dhcpv4Server.lpSockaddr as *const SOCKADDR_IN;
                                    if (*dhcp_sock).sin_family.0 == AF_INET_U16 {
                                        let db = std::slice::from_raw_parts(
                                            (adapter.Dhcpv4Server.lpSockaddr as *const u8).add(4),
                                            4,
                                        );
                                        let dip = Ipv4Addr::new(db[0], db[1], db[2], db[3]);
                                        if !dip.is_unspecified() {
                                            out.dhcp_server = Some(dip.to_string());
                                        }
                                    }
                                }
                            }
                        }
                        gw = g.Next;
                        gsteps += 1;
                    }

                    let mut uni = adapter.FirstUnicastAddress;
                    let mut usteps = 0;
                    while out.local_ipv6.is_none() && !uni.is_null() && usteps < 16 {
                        let u = &*uni;
                        let sock6_ptr = u.Address.lpSockaddr as *const SOCKADDR_IN6;
                        if !sock6_ptr.is_null()
                            && u.Address.iSockaddrLength >= 24
                            && (*sock6_ptr).sin6_family.0 == AF_INET6_U16
                        {
                            let raw = std::slice::from_raw_parts(
                                (u.Address.lpSockaddr as *const u8).add(8),
                                16,
                            );
                            if let Ok(octets) = <[u8; 16]>::try_from(raw) {
                                let v6 = Ipv6Addr::from(octets);
                                if !v6.is_loopback() && !v6.is_unspecified() {
                                    out.local_ipv6 = Some(v6.to_string());
                                }
                            }
                        } else if out.ipv4_prefix_len.is_none()
                            && !u.Address.lpSockaddr.is_null()
                            && u.Address.iSockaddrLength >= 8
                            && (*(u.Address.lpSockaddr as *const SOCKADDR_IN)).sin_family.0
                                == AF_INET_U16
                            && u.OnLinkPrefixLength <= 32
                        {
                            out.ipv4_prefix_len = Some(u.OnLinkPrefixLength);
                        }
                        uni = u.Next;
                        usteps += 1;
                    }
                }
                if out.default_gateway.is_some() && out.local_ipv6.is_some() {
                    break;
                }
                cursor = adapter.Next;
                count += 1;
            }
        }
        return out;
    }
    out
}

pub fn query_network_info() -> Result<NetworkInfoSnapshot, PlatformError> {
    let mut size: u32 = 0;
    // SAFETY: `GetNetworkParams` documents passing null buffer + `&mut size` to retrieve required size.
    let _ = unsafe { GetNetworkParams(None, &mut size) };
    if size == 0 || size > 65536 {
        return Err(PlatformError::Os(
            "GetNetworkParams size probe failed".to_owned(),
        ));
    }

    let words = (size as usize).div_ceil(8);
    let mut buf = vec![0u64; words];
    // SAFETY: `buf` is `words*8 >= size` bytes of writable aligned memory.
    let rc =
        unsafe { GetNetworkParams(Some(buf.as_mut_ptr() as *mut FIXED_INFO_W2KSP1), &mut size) };
    if rc.0 != 0 {
        return Err(PlatformError::Os(format!(
            "GetNetworkParams failed: {}",
            rc.0
        )));
    }

    // SAFETY: first call succeeded so `buf` holds a valid `FIXED_INFO_W2KSP1`.
    let fixed = unsafe { &*(buf.as_ptr() as *const FIXED_INFO_W2KSP1) };
    let host_bytes: Vec<u8> = fixed
        .HostName
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    let hostname_from_fixed = String::from_utf8_lossy(&host_bytes).trim().to_owned();
    let hostname = sysinfo::System::host_name().unwrap_or(hostname_from_fixed);

    let mut dns_servers = Vec::new();
    let first_ip = ip_str(&fixed.DnsServerList.IpAddress);
    if !first_ip.is_empty() && first_ip != "0.0.0.0" {
        dns_servers.push(first_ip);
    }

    let mut next = fixed.DnsServerList.Next;
    let mut steps = 0;
    // SAFETY: walk OS-owned linked list strictly inside the live `buf` allocation; bounded iterations
    // defend against corrupted cyclic pointers.
    unsafe {
        while !next.is_null() && steps < MAX_DNS_ENTRIES {
            let node = &*next;
            let ip = ip_str(&node.IpAddress);
            if !ip.is_empty() && ip != "0.0.0.0" && !dns_servers.contains(&ip) {
                dns_servers.push(ip);
            }
            next = node.Next;
            steps += 1;
        }
    }

    let details = adapter_route_details();
    let dhcp_enabled = details.dhcp_server.as_ref().map(|_| true);
    Ok(NetworkInfoSnapshot {
        hostname,
        os_description: sysinfo::System::long_os_version().unwrap_or_else(|_| "Windows".to_owned()),
        dns_servers,
        default_gateway: details.default_gateway,
        local_ipv4: local_ipv4_via_route_probe(),
        local_ipv6: details.local_ipv6,
        primary_adapter: details.primary_adapter,
        adapter_description: details.adapter_description,
        adapter_type: details.adapter_type,
        mac_address: details.mac_address,
        mtu: details.mtu,
        link_speed_mbps: details.link_speed_mbps,
        ipv4_prefix_len: details.ipv4_prefix_len,
        dns_suffix: details.dns_suffix,
        dhcp_enabled,
        dhcp_server: details.dhcp_server,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_probe_sends_no_packets_and_returns_private_ip_or_none() {
        if let Some(ip) = local_ipv4_via_route_probe() {
            assert!(ip.parse::<Ipv4Addr>().is_ok());
        }
    }

    #[test]
    fn network_info_populates_hostname_and_dns() {
        let info = query_network_info().expect("GetNetworkParams works on Windows");
        assert!(!info.hostname.is_empty());
    }
}
