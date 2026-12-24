//! ICMP echo via IP Helper API (`iphlpapi.dll` — `IcmpCreateFile`, `IcmpSendEcho2`, `IcmpCloseHandle`).
//!
//! Unlike raw sockets (`socket(AF_INET, SOCK_RAW, ...)`), `IcmpSendEcho2` is permitted to standard
//! non-elevated Windows users and requires no Npcap driver, no admin prompt, and no external `ping.exe`
//! subprocess (so zero console-window flashes).

use std::ffi::c_void;
use std::net::{Ipv4Addr, ToSocketAddrs};
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::IpHelper::{
    IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho2, ICMP_ECHO_REPLY, IP_SUCCESS,
};

use speed_network_watch_core::stats::{jitter, loss_percent};

use crate::facade::PlatformError;
use crate::PingOutcome;

const PAYLOAD: &[u8] = b"Speed Network Watch-icmp-echo-probe";

struct IcmpHandle(HANDLE);

impl Drop for IcmpHandle {
    fn drop(&mut self) {
        // SAFETY: `IcmpCreateFile` returned a valid ICMP handle owned exclusively by this guard.
        unsafe {
            let _ = IcmpCloseHandle(self.0);
        }
    }
}

fn resolve_ipv4(target: &str) -> Result<u32, PlatformError> {
    let trimmed = target.trim();
    if let Ok(ipv4) = trimmed.parse::<Ipv4Addr>() {
        return Ok(u32::from_ne_bytes(ipv4.octets()));
    }
    let addrs = (trimmed, 0)
        .to_socket_addrs()
        .map_err(|e| PlatformError::Os(format!("DNS resolution failed for host: {e}")))?;
    for addr in addrs {
        if let std::net::IpAddr::V4(v4) = addr.ip() {
            return Ok(u32::from_ne_bytes(v4.octets()));
        }
    }
    Err(PlatformError::Os(
        "host resolved to no IPv4 address".to_owned(),
    ))
}

pub fn ping_host(target: &str, count: u32, timeout_ms: u32) -> Result<PingOutcome, PlatformError> {
    let count = count.clamp(1, 64);
    let timeout_ms = timeout_ms.clamp(100, 10_000);

    let dest_u32 = match resolve_ipv4(target) {
        Ok(v) => v,
        Err(err) => {
            return Ok(PingOutcome {
                target: target.to_owned(),
                sent: 0,
                received: 0,
                loss_percent: 0.0,
                min_ms: None,
                avg_ms: None,
                max_ms: None,
                jitter_ms: None,
                samples_ms: Vec::new(),
                error: Some(err.to_string()),
            });
        }
    };

    // SAFETY: parameterless synchronous ICMP handle creation.
    let handle =
        unsafe { IcmpCreateFile() }.map_err(|e| PlatformError::Os(e.message().to_string()))?;
    if handle.is_invalid() {
        return Err(PlatformError::Os(
            "IcmpCreateFile returned invalid handle".to_owned(),
        ));
    }
    let guard = IcmpHandle(handle);

    let mut rtts: Vec<f64> = Vec::with_capacity(count as usize);
    let mut received: u32 = 0;

    for i in 0..count {
        if i > 0 {
            thread::sleep(Duration::from_millis(150));
        }
        // `ICMP_ECHO_REPLY` contains an `*mut c_void` (8-byte aligned on x64), so back the buffer with
        // `u64` words to guarantee natural struct alignment. Size covers reply + IPv4 header + payload.
        let reply_words = (std::mem::size_of::<ICMP_ECHO_REPLY>() + 64 + PAYLOAD.len()).div_ceil(8);
        let mut reply_buf = vec![0u64; reply_words];
        // SAFETY: `guard.0` is a live ICMP handle; `event=None`, `apcroutine=None` selects synchronous
        // execution on this thread; `dest_u32` is network-byte-order IPv4 (same in-memory layout as
        // Win32 `IPAddr`); `reply_buf` is aligned and `reply_size` matches the allocated byte length.
        let replies = unsafe {
            IcmpSendEcho2(
                guard.0,
                None,
                None,
                None,
                dest_u32,
                PAYLOAD.as_ptr().cast::<c_void>(),
                PAYLOAD.len() as u16,
                None,
                reply_buf.as_mut_ptr().cast::<c_void>(),
                (reply_buf.len() * std::mem::size_of::<u64>()) as u32,
                timeout_ms,
            )
        };
        if replies > 0 {
            // SAFETY: `replies > 0` guarantees the OS populated at least one `ICMP_ECHO_REPLY` at the
            // start of the aligned buffer, which stays alive and unmodified during the read.
            let reply = unsafe { &*(reply_buf.as_ptr() as *const ICMP_ECHO_REPLY) };
            if reply.Status == IP_SUCCESS {
                received += 1;
                rtts.push(reply.RoundTripTime as f64);
            }
        }
    }

    let sent = count;
    let loss = loss_percent(u64::from(sent), u64::from(received)).unwrap_or(100.0);
    let summary = summarize_floats(&rtts);
    let jit = jitter(&rtts);

    Ok(PingOutcome {
        target: target.to_owned(),
        sent,
        received,
        loss_percent: loss,
        min_ms: summary.map(|s| s.0),
        avg_ms: summary.map(|s| s.1),
        max_ms: summary.map(|s| s.2),
        jitter_ms: jit,
        samples_ms: rtts,
        error: None,
    })
}

fn summarize_floats(values: &[f64]) -> Option<(f64, f64, f64)> {
    let first = *values.first()?;
    let mut min = first;
    let mut max = first;
    let mut sum = 0.0;
    for &v in values {
        if v < min {
            min = v;
        }
        if v > max {
            max = v;
        }
        sum += v;
    }
    Some((min, sum / values.len() as f64, max))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_ping_measures_localhost() {
        let out = ping_host("127.0.0.1", 3, 1000).expect("ping loopback");
        assert_eq!(out.sent, 3);
        assert!(out.received >= 1, "loopback replies expected: {out:?}");
        assert!(out.min_ms.unwrap_or(999.0) < 50.0);
        assert!(out.error.is_none());
    }

    #[test]
    fn invalid_host_reports_error_without_panic() {
        let out = ping_host("nonexistent-host.invalid.local.", 1, 200).expect("structured outcome");
        assert_eq!(out.received, 0);
        assert!(out.error.is_some());
    }
}
