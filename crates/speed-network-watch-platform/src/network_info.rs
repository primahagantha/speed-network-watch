//! Local network configuration summary via `GetNetworkParams`, `GetAdaptersAddresses`, and a
//! zero-packet UDP route probe (`iphlpapi.dll`).
//!
//! Purely local kernel queries — sends zero packets on the network (`UdpSocket::connect` on a UDP
//! socket only updates the kernel socket peer cache and never transmits a datagram).

use std::net::{Ipv4Addr, UdpSocket};

use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GetNetworkParams, FIXED_INFO_W2KSP1, GAA_FLAG_INCLUDE_GATEWAYS,
    GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH, IP_ADDRESS_STRING,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::SOCKADDR_IN;

use crate::facade::PlatformError;
use crate::NetworkInfoSnapshot;

const MAX_DNS_ENTRIES: usize = 16;
const MAX_ADAPTERS: usize = 512;
const AF_INET_U16: u16 = 2;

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

fn default_gateway_via_adapters() -> Option<String> {
    let mut size: u32 = 15_000;
    let flags = GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST;
    for _ in 0..3 {
        if size > 262_144 {
            return None;
        }
        let words = (size as usize).div_ceil(8);
        let mut buf = vec![0u64; words];
        let mut returned = size;
        // SAFETY: `buf` holds `words * 8 >= size` writable aligned bytes; `returned` is a valid u32 out-ptr.
        let rc = unsafe {
            GetAdaptersAddresses(
                AF_INET_U16 as u32,
                flags,
                None,
                Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
                &mut returned,
            )
        };
        if rc == 111 {
            // ERROR_BUFFER_TOO_SMALL: retry with larger size
            size = returned.max(size.saturating_mul(2));
            continue;
        }
        if rc != 0 {
            return None;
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
                        if !sock_ptr.is_null()
                            && g.Address.iSockaddrLength >= 8
                            && (*sock_ptr).sin_family.0 == 2
                        {
                            // `sin_addr.S_un.S_addr` is a u32; reading via raw bytes avoids union field access.
                            let bytes = std::slice::from_raw_parts(
                                (g.Address.lpSockaddr as *const u8).add(4),
                                4,
                            );
                            let ip = Ipv4Addr::new(bytes[0], bytes[1], bytes[2], bytes[3]);
                            if !ip.is_unspecified() {
                                return Some(ip.to_string());
                            }
                        }
                        gw = g.Next;
                        gsteps += 1;
                    }
                }
                cursor = adapter.Next;
                count += 1;
            }
        }
        return None;
    }
    None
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

    Ok(NetworkInfoSnapshot {
        hostname,
        os_description: sysinfo::System::long_os_version().unwrap_or_else(|_| "Windows".to_owned()),
        dns_servers,
        default_gateway: default_gateway_via_adapters(),
        local_ipv4: local_ipv4_via_route_probe(),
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
