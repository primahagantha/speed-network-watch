//! ICMP echo via IP Helper API (`iphlpapi.dll` — `IcmpCreateFile`, `IcmpSendEcho2`, `IcmpCloseHandle`).
//!
//! Unlike raw sockets (`socket(AF_INET, SOCK_RAW, ...)`), `IcmpSendEcho2` is permitted to standard
//! non-elevated Windows users and requires no Npcap driver, no admin prompt, and no external `ping.exe`
//! subprocess (so zero console-window flashes).

use std::ffi::c_void;
use std::net::{Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::IpHelper::{
    IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho2, ICMP_ECHO_REPLY, IP_OPTION_INFORMATION,
    IP_SUCCESS,
};

use speed_network_watch_core::diagnostics::{
    build_dns_a_query, is_valid_dns_response, DnsBenchResult, TraceHop,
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

/// Native ICMP traceroute using `IcmpSendEcho2` with incremental TTL (`1..=max_hops`).
/// Zero `tracert.exe` popups, zero Administrator privileges required.
pub fn traceroute_host(
    target: &str,
    max_hops: u8,
    timeout_ms: u32,
) -> Result<Vec<TraceHop>, PlatformError> {
    let dest_u32 = resolve_ipv4(target)?;
    let max_hops = max_hops.clamp(1, 30);
    let timeout_ms = timeout_ms.clamp(200, 3_000);

    // SAFETY: parameterless synchronous ICMP handle creation wrapped in RAII `IcmpHandle`.
    let handle =
        unsafe { IcmpCreateFile() }.map_err(|e| PlatformError::Os(e.message().to_string()))?;
    if handle.is_invalid() {
        return Err(PlatformError::Os(
            "IcmpCreateFile returned invalid handle".to_owned(),
        ));
    }
    let guard = IcmpHandle(handle);

    let mut hops = Vec::with_capacity(max_hops as usize);
    for ttl in 1..=max_hops {
        let opts = IP_OPTION_INFORMATION {
            Ttl: ttl,
            ..Default::default()
        };
        let reply_words = (std::mem::size_of::<ICMP_ECHO_REPLY>() + 64 + PAYLOAD.len()).div_ceil(8);
        let mut reply_buf = vec![0u64; reply_words];
        let t0 = Instant::now();
        // SAFETY: `guard.0` is live; `opts` lives through synchronous call; `reply_buf` is 8-byte aligned.
        let replies = unsafe {
            IcmpSendEcho2(
                guard.0,
                None,
                None,
                None,
                dest_u32,
                PAYLOAD.as_ptr().cast::<c_void>(),
                PAYLOAD.len() as u16,
                Some(&opts),
                reply_buf.as_mut_ptr().cast::<c_void>(),
                (reply_buf.len() * std::mem::size_of::<u64>()) as u32,
                timeout_ms,
            )
        };
        let elapsed = t0.elapsed().as_secs_f64() * 1_000.0;
        if replies > 0 {
            // SAFETY: `replies > 0` guarantees one valid `ICMP_ECHO_REPLY` at start of aligned buffer.
            let reply = unsafe { &*(reply_buf.as_ptr() as *const ICMP_ECHO_REPLY) };
            let ip = Ipv4Addr::from(reply.Address.to_ne_bytes()).to_string();
            let reached = reply.Status == IP_SUCCESS || reply.Address == dest_u32;
            let rtt = if reply.RoundTripTime > 0 {
                reply.RoundTripTime as f64
            } else {
                elapsed
            };
            hops.push(TraceHop {
                ttl,
                ip: Some(ip),
                rtt_ms: Some(rtt),
                reached,
                timed_out: false,
            });
            if reached {
                break;
            }
        } else {
            hops.push(TraceHop {
                ttl,
                ip: None,
                rtt_ms: None,
                reached: false,
                timed_out: true,
            });
        }
    }
    Ok(hops)
}

/// Benchmarks UDP port 53 DNS A-record resolution latency against each `(label, ip)` server.
pub fn dns_benchmark(
    servers: &[(String, String)],
    domain: &str,
    timeout_ms: u32,
) -> Vec<DnsBenchResult> {
    let timeout = Duration::from_millis(timeout_ms.clamp(200, 4_000) as u64);
    let mut results = Vec::with_capacity(servers.len());
    for (idx, (label, ip_str)) in servers.iter().enumerate() {
        let tx_id = 0x5A00u16.wrapping_add(idx as u16);
        let Some(query) = build_dns_a_query(domain, tx_id) else {
            results.push(DnsBenchResult {
                label: label.clone(),
                server_ip: ip_str.clone(),
                rtt_ms: None,
                ok: false,
            });
            continue;
        };
        let Ok(ip) = ip_str.trim().parse::<Ipv4Addr>() else {
            results.push(DnsBenchResult {
                label: label.clone(),
                server_ip: ip_str.clone(),
                rtt_ms: None,
                ok: false,
            });
            continue;
        };
        let outcome = (|| -> Option<f64> {
            let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
            sock.set_read_timeout(Some(timeout)).ok()?;
            sock.set_write_timeout(Some(timeout)).ok()?;
            let dest = SocketAddr::from((ip, 53));
            let t0 = Instant::now();
            sock.send_to(&query, dest).ok()?;
            let mut buf = [0u8; 512];
            let (n, _) = sock.recv_from(&mut buf).ok()?;
            if is_valid_dns_response(&buf[..n], tx_id) {
                Some(t0.elapsed().as_secs_f64() * 1_000.0)
            } else {
                None
            }
        })();
        results.push(DnsBenchResult {
            label: label.clone(),
            server_ip: ip_str.clone(),
            rtt_ms: outcome,
            ok: outcome.is_some(),
        });
    }
    results.sort_by(|a, b| match (a.rtt_ms, b.rtt_ms) {
        (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    results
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
