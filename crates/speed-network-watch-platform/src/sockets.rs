//! Active TCP/UDP socket enumeration via Win32 `GetExtendedTcpTable` & `GetExtendedUdpTable`.
//!
//! Runs cleanly under standard non-elevated user accounts with zero `netstat.exe` subprocesses.

use std::ffi::c_void;
use std::net::{Ipv4Addr, Ipv6Addr};

use speed_network_watch_core::connections::{SocketEntry, SocketProto, TcpState};
use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
use windows::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID,
    MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, MIB_UDP6ROW_OWNER_PID, MIB_UDP6TABLE_OWNER_PID,
    MIB_UDPROW_OWNER_PID, MIB_UDPTABLE_OWNER_PID, TCP_TABLE_CLASS, TCP_TABLE_OWNER_PID_ALL,
    UDP_TABLE_CLASS, UDP_TABLE_OWNER_PID,
};
use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};

use crate::facade::PlatformError;

const MAX_TABLE_BYTES: u32 = 16 * 1024 * 1024;
const MAX_SOCKET_ROWS: usize = 4_096;

fn v4_str(raw_ne: u32) -> String {
    Ipv4Addr::from(raw_ne.to_ne_bytes()).to_string()
}

fn port_from_be_dw(raw: u32) -> u16 {
    u16::from_be(raw as u16)
}

fn query_table(af: u32, class: i32, is_tcp: bool) -> Result<Vec<u8>, PlatformError> {
    let mut size: u32 = 0;
    // SAFETY: first sizing pass passes null pointer and valid `&mut size` out-parameter.
    let rc0 = unsafe {
        if is_tcp {
            GetExtendedTcpTable(None, &mut size, false, af, TCP_TABLE_CLASS(class), 0)
        } else {
            GetExtendedUdpTable(None, &mut size, false, af, UDP_TABLE_CLASS(class), 0)
        }
    };
    if rc0 != 0 && rc0 != ERROR_INSUFFICIENT_BUFFER.0 {
        return Err(PlatformError::Os(format!(
            "socket table size query failed with code {rc0}"
        )));
    }
    let alloc = size.clamp(16, MAX_TABLE_BYTES);
    // Align buffer to 8 bytes via Vec<u64> so Win32 MIB row casts stay properly aligned.
    let mut words = vec![0u64; (alloc as usize).div_ceil(8)];
    let mut actual = (words.len() * 8) as u32;
    // SAFETY: `words` is valid writable 8-byte-aligned storage sized at `actual` bytes.
    let rc = unsafe {
        if is_tcp {
            GetExtendedTcpTable(
                Some(words.as_mut_ptr().cast::<c_void>()),
                &mut actual,
                false,
                af,
                TCP_TABLE_CLASS(class),
                0,
            )
        } else {
            GetExtendedUdpTable(
                Some(words.as_mut_ptr().cast::<c_void>()),
                &mut actual,
                false,
                af,
                UDP_TABLE_CLASS(class),
                0,
            )
        }
    };
    if rc != 0 {
        return Err(PlatformError::Os(format!(
            "socket table read failed with code {rc}"
        )));
    }
    let mut bytes = Vec::with_capacity(actual as usize);
    for w in words {
        bytes.extend_from_slice(&w.to_ne_bytes());
    }
    bytes.truncate(actual as usize);
    Ok(bytes)
}

pub fn query_active_connections() -> Result<Vec<SocketEntry>, PlatformError> {
    let mut out = Vec::new();

    if let Ok(buf) = query_table(u32::from(AF_INET.0), TCP_TABLE_OWNER_PID_ALL.0, true) {
        if buf.len() >= std::mem::size_of::<MIB_TCPTABLE_OWNER_PID>() {
            // SAFETY: buffer length checked against header; `dwNumEntries` bounded against byte size and cap.
            let table = unsafe { &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID) };
            let avail = (buf.len().saturating_sub(4)) / std::mem::size_of::<MIB_TCPROW_OWNER_PID>();
            let count = (table.dwNumEntries as usize)
                .min(avail)
                .min(MAX_SOCKET_ROWS);
            let rows_ptr = table.table.as_ptr();
            for i in 0..count {
                // SAFETY: `i < count <= avail`, valid aligned contiguous slice within `buf`.
                let row = unsafe { &*rows_ptr.add(i) };
                out.push(SocketEntry {
                    proto: SocketProto::Tcp,
                    pid: row.dwOwningPid,
                    process_name: String::new(),
                    local_addr: v4_str(row.dwLocalAddr),
                    local_port: port_from_be_dw(row.dwLocalPort),
                    remote_addr: v4_str(row.dwRemoteAddr),
                    remote_port: port_from_be_dw(row.dwRemotePort),
                    state: Some(TcpState::from_mib(row.dwState)),
                });
            }
        }
    }

    if let Ok(buf) = query_table(u32::from(AF_INET6.0), TCP_TABLE_OWNER_PID_ALL.0, true) {
        if buf.len() >= std::mem::size_of::<MIB_TCP6TABLE_OWNER_PID>() {
            // SAFETY: buffer length checked against header; `dwNumEntries` bounded against byte size and cap.
            let table = unsafe { &*(buf.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID) };
            let avail =
                (buf.len().saturating_sub(4)) / std::mem::size_of::<MIB_TCP6ROW_OWNER_PID>();
            let count = (table.dwNumEntries as usize)
                .min(avail)
                .min(MAX_SOCKET_ROWS);
            let rows_ptr = table.table.as_ptr();
            for i in 0..count {
                // SAFETY: `i < count <= avail`, valid aligned contiguous slice within `buf`.
                let row = unsafe { &*rows_ptr.add(i) };
                out.push(SocketEntry {
                    proto: SocketProto::Tcp6,
                    pid: row.dwOwningPid,
                    process_name: String::new(),
                    local_addr: Ipv6Addr::from(row.ucLocalAddr).to_string(),
                    local_port: port_from_be_dw(row.dwLocalPort),
                    remote_addr: Ipv6Addr::from(row.ucRemoteAddr).to_string(),
                    remote_port: port_from_be_dw(row.dwRemotePort),
                    state: Some(TcpState::from_mib(row.dwState)),
                });
            }
        }
    }

    if let Ok(buf) = query_table(u32::from(AF_INET.0), UDP_TABLE_OWNER_PID.0, false) {
        if buf.len() >= std::mem::size_of::<MIB_UDPTABLE_OWNER_PID>() {
            // SAFETY: buffer length checked against header; `dwNumEntries` bounded against byte size and cap.
            let table = unsafe { &*(buf.as_ptr() as *const MIB_UDPTABLE_OWNER_PID) };
            let avail = (buf.len().saturating_sub(4)) / std::mem::size_of::<MIB_UDPROW_OWNER_PID>();
            let count = (table.dwNumEntries as usize)
                .min(avail)
                .min(MAX_SOCKET_ROWS);
            let rows_ptr = table.table.as_ptr();
            for i in 0..count {
                // SAFETY: `i < count <= avail`, valid aligned contiguous slice within `buf`.
                let row = unsafe { &*rows_ptr.add(i) };
                out.push(SocketEntry {
                    proto: SocketProto::Udp,
                    pid: row.dwOwningPid,
                    process_name: String::new(),
                    local_addr: v4_str(row.dwLocalAddr),
                    local_port: port_from_be_dw(row.dwLocalPort),
                    remote_addr: "0.0.0.0".to_owned(),
                    remote_port: 0,
                    state: None,
                });
            }
        }
    }

    if let Ok(buf) = query_table(u32::from(AF_INET6.0), UDP_TABLE_OWNER_PID.0, false) {
        if buf.len() >= std::mem::size_of::<MIB_UDP6TABLE_OWNER_PID>() {
            // SAFETY: buffer length checked against header; `dwNumEntries` bounded against byte size and cap.
            let table = unsafe { &*(buf.as_ptr() as *const MIB_UDP6TABLE_OWNER_PID) };
            let avail =
                (buf.len().saturating_sub(4)) / std::mem::size_of::<MIB_UDP6ROW_OWNER_PID>();
            let count = (table.dwNumEntries as usize)
                .min(avail)
                .min(MAX_SOCKET_ROWS);
            let rows_ptr = table.table.as_ptr();
            for i in 0..count {
                // SAFETY: `i < count <= avail`, valid aligned contiguous slice within `buf`.
                let row = unsafe { &*rows_ptr.add(i) };
                out.push(SocketEntry {
                    proto: SocketProto::Udp6,
                    pid: row.dwOwningPid,
                    process_name: String::new(),
                    local_addr: Ipv6Addr::from(row.ucLocalAddr).to_string(),
                    local_port: port_from_be_dw(row.dwLocalPort),
                    remote_addr: "::".to_owned(),
                    remote_port: 0,
                    state: None,
                });
            }
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumerates_live_windows_sockets_without_admin() {
        let list = query_active_connections().expect("socket enumeration should succeed");
        assert!(
            !list.is_empty(),
            "expected at least one active/listening socket"
        );
    }
}
