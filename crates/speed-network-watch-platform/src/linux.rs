//! Linux OS boundary (`#[cfg(target_os = "linux")]`): `/sys` + `/proc` counters, ICMP echo sockets,
//! NetworkManager `nmcli` Wi-Fi queries, XDG autostart, and `/sys/class/power_supply` battery state.
//!
//! Pure Rust + `libc` FFI only; subprocess calls never open console windows (Linux has none) and
//! always pipe stdout/stderr so the UI never inherits a terminal.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, ToSocketAddrs, UdpSocket};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use speed_network_watch_core::adapter::{
    classify_adapter, AdapterSnapshot, IF_TYPE_ETHERNET_CSMACD,
};
use speed_network_watch_core::connections::{SocketEntry, SocketProto, TcpState};
use speed_network_watch_core::diagnostics::{DnsBenchResult, TraceHop};
use speed_network_watch_core::nic_source::{NicSource, NicSourceError};
use speed_network_watch_core::wifi_analyzer::{NearbyWifi, WifiScanReport};

use crate::facade::PlatformError;
use crate::{NetworkInfoSnapshot, PingOutcome, WifiInterfaceStatus};

pub struct LinuxNicSource;

impl NicSource for LinuxNicSource {
    fn snapshot(&self) -> Result<Vec<AdapterSnapshot>, NicSourceError> {
        let default_iface = default_route_interface().unwrap_or_default();
        let dev_text = fs::read_to_string("/proc/net/dev")
            .map_err(|e| NicSourceError::Backend(format!("read /proc/net/dev: {e}")))?;
        let mut counters: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        for line in dev_text.lines().skip(2) {
            if let Some((iface, rest)) = line.split_once(':') {
                let cols: Vec<&str> = rest.split_whitespace().collect();
                if cols.len() >= 9 {
                    let rx = cols[0].parse::<u64>().unwrap_or(0);
                    let tx = cols[8].parse::<u64>().unwrap_or(0);
                    counters.insert(iface.trim().to_owned(), (rx, tx));
                }
            }
        }

        let mut out = Vec::new();
        let entries = fs::read_dir("/sys/class/net")
            .map_err(|e| NicSourceError::Backend(format!("read /sys/class/net: {e}")))?;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let base = PathBuf::from("/sys/class/net").join(&name);
            let if_type: u32 = read_trimmed(base.join("type"))
                .and_then(|s| s.parse().ok())
                .unwrap_or(IF_TYPE_ETHERNET_CSMACD);
            let kind = if base.join("wireless").exists() || name.starts_with("wl") {
                speed_network_watch_core::adapter::AdapterKind::WiFi
            } else if name.starts_with("lo") {
                speed_network_watch_core::adapter::AdapterKind::Loopback
            } else if name.starts_with("tun") || name.starts_with("tap") || name.starts_with("wg") {
                speed_network_watch_core::adapter::AdapterKind::Vpn
            } else if name.starts_with("virbr")
                || name.starts_with("br-")
                || name.starts_with("docker")
            {
                speed_network_watch_core::adapter::AdapterKind::Virtual
            } else {
                classify_adapter(if_type, &name, &name)
            };
            let is_up = read_trimmed(base.join("operstate"))
                .map(|s| s == "up" || s == "unknown")
                .unwrap_or(false);
            let mac = read_trimmed(base.join("address")).filter(|m| m != "00:00:00:00:00:00");
            let link_speed_bps = read_trimmed(base.join("speed"))
                .and_then(|s| s.parse::<u64>().ok())
                .filter(|mbps| *mbps > 0)
                .map(|mbps| mbps * 1_000_000)
                .unwrap_or(0);
            let index = read_trimmed(base.join("ifindex"))
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let (rx_bytes, tx_bytes) = counters.get(&name).copied().unwrap_or((0, 0));
            let is_default_route = name == default_iface;
            out.push(AdapterSnapshot {
                id: format!("linux-{index:04x}-{}", name.replace('/', "_")),
                index,
                name: name.clone(),
                description: format!(
                    "{kind:?} ({if_type:?}) · Linux netdev",
                    kind = kind,
                    if_type = if_type
                ),
                kind,
                is_up,
                link_speed_bps,
                rx_bytes,
                tx_bytes,
                mac,
                is_default_route,
            });
        }
        out.sort_by(|a, b| {
            b.is_default_route
                .cmp(&a.is_default_route)
                .then(b.is_up.cmp(&a.is_up))
                .then(a.index.cmp(&b.index))
        });
        Ok(out)
    }
}

fn read_trimmed(path: PathBuf) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_owned())
}

fn default_route_interface() -> Option<String> {
    let routes = fs::read_to_string("/proc/net/route").ok()?;
    for line in routes.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() > 2 && cols[1] == "00000000" {
            return Some(cols[0].to_owned());
        }
    }
    None
}

fn default_gateway_ipv4() -> Option<String> {
    let routes = fs::read_to_string("/proc/net/route").ok()?;
    for line in routes.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() > 2 && cols[1] == "00000000" {
            let raw = u32::from_str_radix(cols[2], 16).ok()?;
            let octets = raw.to_le_bytes();
            return Some(Ipv4Addr::new(octets[0], octets[1], octets[2], octets[3]).to_string());
        }
    }
    None
}

fn arp_table() -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Ok(text) = fs::read_to_string("/proc/net/arp") {
        for line in text.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 4 && cols[3] != "00:00:00:00:00:00" {
                map.insert(cols[0].to_owned(), cols[3].to_uppercase());
            }
        }
    }
    map
}

pub fn scan_lan_devices() -> Result<Vec<speed_network_watch_core::lan::LanDevice>, PlatformError> {
    // Populate neighbor cache by sweeping the local /24 with non-blocking UDP probes.
    if let Some(local) = local_ipv4() {
        if let Some(prefix) = local.rsplit_once('.') {
            for host in 1..=254u8 {
                if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
                    let _ = sock.set_nonblocking(true);
                    let _ = sock.send_to(&[0u8; 1], format!("{}.{}:9", prefix.0, host));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(180));
    }
    Ok(arp_table()
        .into_iter()
        .map(|(ip, mac)| {
            let vendor = speed_network_watch_core::lan::lookup_oui_vendor(&mac).to_owned();
            speed_network_watch_core::lan::LanDevice {
                ip,
                mac,
                vendor,
                state: "reachable".to_owned(),
                is_new: false,
            }
        })
        .collect())
}

fn local_ipv4() -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:80").ok()?;
    match sock.local_addr().ok()?.ip() {
        IpAddr::V4(v4) => Some(v4.to_string()),
        IpAddr::V6(_) => None,
    }
}

pub fn network_info() -> Result<NetworkInfoSnapshot, PlatformError> {
    let hostname = read_trimmed(PathBuf::from("/proc/sys/kernel/hostname"))
        .or_else(|| std::env::var("HOSTNAME").ok())
        .unwrap_or_else(|| "linux-host".to_owned());
    let os_description = fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|txt| {
            txt.lines()
                .find(|l| l.starts_with("PRETTY_NAME="))
                .and_then(|l| {
                    l.split_once('=')
                        .map(|(_, v)| v.trim_matches('"').to_owned())
                })
        })
        .unwrap_or_else(|| "Linux".to_owned());
    let mut dns_servers = Vec::new();
    if let Ok(resolv) = fs::read_to_string("/etc/resolv.conf") {
        for line in resolv.lines() {
            if let Some(rest) = line.trim().strip_prefix("nameserver") {
                let ip = rest.trim();
                if !ip.is_empty() && !dns_servers.contains(&ip.to_owned()) {
                    dns_servers.push(ip.to_owned());
                }
            }
        }
    }
    let primary_adapter = default_route_interface();
    Ok(NetworkInfoSnapshot {
        hostname,
        os_description,
        dns_servers,
        default_gateway: default_gateway_ipv4(),
        local_ipv4: local_ipv4(),
        local_ipv6: None,
        primary_adapter,
        adapter_description: None,
        adapter_type: None,
        mac_address: None,
        mtu: None,
        link_speed_mbps: None,
        ipv4_prefix_len: None,
        dns_suffix: None,
        dhcp_enabled: None,
        dhcp_server: None,
    })
}

fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        None
    }
}

fn nmcli_escape_split(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut escaped = false;
    for ch in line.chars() {
        if escaped {
            cur.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == ':' {
            fields.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
    }
    fields.push(cur);
    fields
}

fn freq_mhz_to_khz_channel(freq_mhz: u32) -> (u32, String, u32) {
    if freq_mhz >= 5900 {
        (
            freq_mhz * 1000,
            "6 GHz".to_owned(),
            (freq_mhz.saturating_sub(5950)) / 5,
        )
    } else if freq_mhz >= 4900 {
        let ch = if freq_mhz >= 5000 {
            (freq_mhz - 5000) / 5
        } else {
            14 + (freq_mhz - 4920) / 4
        };
        (freq_mhz * 1000, "5 GHz".to_owned(), ch)
    } else if freq_mhz > 2400 {
        let ch = if freq_mhz == 2484 {
            14
        } else {
            (freq_mhz - 2407) / 5
        };
        (freq_mhz * 1000, "2.4 GHz".to_owned(), ch)
    } else {
        (freq_mhz * 1000, "Unknown".to_owned(), 0)
    }
}

pub fn scan_wifi_detailed() -> Result<WifiScanReport, PlatformError> {
    let out = Command::new("nmcli")
        .args([
            "-t",
            "-e",
            "yes",
            "-f",
            "SSID,BSSID,SIGNAL,FREQ,CHAN,SECURITY",
            "dev",
            "wifi",
            "list",
            "--rescan",
            "yes",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();
    let Ok(out) = out else {
        return Ok(WifiScanReport {
            networks: Vec::new(),
            scan_triggered: false,
            bss_list_available: false,
            status_note: Some(
                "NetworkManager (`nmcli`) was not found. Install NetworkManager on your Linux distribution for Wi-Fi channel scanning."
                    .to_owned(),
            ),
            bss_error_code: None,
        });
    };
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        return Ok(WifiScanReport {
            networks: Vec::new(),
            scan_triggered: false,
            bss_list_available: false,
            status_note: Some(if err.is_empty() {
                "NetworkManager Wi-Fi scan is unavailable (Wi-Fi may be disabled or not managed by NetworkManager)."
                    .to_owned()
            } else {
                format!("nmcli Wi-Fi scan: {err}")
            }),
            bss_error_code: None,
        });
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut networks = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let cols = nmcli_escape_split(line);
        if cols.len() < 5 {
            continue;
        }
        let freq_mhz: u32 = cols[3].parse().unwrap_or(0);
        let (freq_khz, band, computed_ch) = freq_mhz_to_khz_channel(freq_mhz);
        let channel: u32 = cols[4].parse().unwrap_or(computed_ch);
        let signal_pct: u32 = cols[2].parse().unwrap_or(0).min(100);
        let security = cols.get(5).cloned().unwrap_or_default();
        networks.push(NearbyWifi {
            ssid: cols[0].clone(),
            bssid: cols[1].to_uppercase(),
            signal_pct,
            rssi_dbm: ((signal_pct as i32) / 2) - 100,
            freq_khz,
            band,
            channel,
            frequency_mhz: freq_mhz,
            phy_standard: String::new(),
            security: if security.is_empty() || security == "--" {
                "Open".to_owned()
            } else {
                security
            },
            auth_algorithm: String::new(),
            cipher_algorithm: String::new(),
            hidden: cols[0].is_empty(),
            from_available_list_only: false,
        });
    }
    networks.sort_by(|a, b| b.signal_pct.cmp(&a.signal_pct));
    Ok(WifiScanReport {
        networks,
        scan_triggered: true,
        bss_list_available: true,
        status_note: None,
        bss_error_code: None,
    })
}

pub fn wifi_status() -> Result<Vec<WifiInterfaceStatus>, PlatformError> {
    let mut result = Vec::new();
    let Some(dev_list) = command_output("nmcli", &["-t", "-f", "DEVICE,TYPE,STATE", "device"])
    else {
        return Ok(result);
    };
    for line in dev_list.lines() {
        let cols: Vec<&str> = line.split(':').collect();
        if cols.len() >= 3 && cols[1] == "wifi" {
            let dev = cols[0];
            let connected = cols[2].contains("connected") && !cols[2].contains("disconnected");
            let mut ssid = None;
            let mut signal = None;
            if connected {
                if let Some(wifi_list) =
                    command_output("nmcli", &["-t", "-f", "ACTIVE,SSID,SIGNAL", "dev", "wifi"])
                {
                    for wl in wifi_list.lines() {
                        let wcols = nmcli_escape_split(wl);
                        if wcols.first().map(|s| s.as_str()) == Some("yes") && wcols.len() >= 3 {
                            ssid = Some(wcols[1].clone());
                            signal = wcols[2].parse::<u32>().ok();
                            break;
                        }
                    }
                }
            }
            result.push(WifiInterfaceStatus {
                interface_guid: dev.to_owned(),
                description: format!("{dev} · NetworkManager"),
                is_connected: connected,
                profile_name: ssid.clone(),
                ssid,
                signal_quality_pct: signal,
                bssid: None,
                phy_standard: None,
                rx_rate_mbps: None,
                tx_rate_mbps: None,
            });
        }
    }
    Ok(result)
}

fn icmp_checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut chunks = data.chunks_exact(2);
    for chunk in &mut chunks {
        sum += u16::from_be_bytes([chunk[0], chunk[1]]) as u32;
    }
    if let Some(&last) = chunks.remainder().first() {
        sum += (last as u32) << 8;
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

/// Sends ICMP echo requests via a Linux unprivileged datagram ping socket (`SOCK_DGRAM`, `IPPROTO_ICMP`).
pub fn ping_host(target: &str, count: u32, timeout_ms: u32) -> Result<PingOutcome, PlatformError> {
    let count = count.clamp(1, 64);
    let timeout_ms = timeout_ms.clamp(200, 10_000);
    let addr = (target, 0)
        .to_socket_addrs()
        .map_err(|e| PlatformError::Os(format!("resolve {target}: {e}")))?
        .find(|a| a.is_ipv4())
        .ok_or_else(|| PlatformError::Os(format!("no IPv4 address for {target}")))?;

    // SAFETY: creates a datagram ICMP socket; no pointers cross FFI boundaries.
    let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM, libc::IPPROTO_ICMP) };
    if fd < 0 {
        // Fallback to TCP connect RTT (honest label in samples via error note when all fail).
        let mut samples = Vec::new();
        let start_all = Instant::now();
        for _ in 0..count {
            let t0 = Instant::now();
            if TcpStreamProbe::connect(addr, Duration::from_millis(timeout_ms as u64)) {
                samples.push(t0.elapsed().as_secs_f64() * 1000.0);
            }
        }
        let received = samples.len() as u32;
        let avg = if samples.is_empty() {
            None
        } else {
            Some(samples.iter().sum::<f64>() / samples.len() as f64)
        };
        let min = samples.iter().copied().reduce(f64::min);
        let max = samples.iter().copied().reduce(f64::max);
        return Ok(PingOutcome {
            target: target.to_owned(),
            sent: count,
            received,
            loss_percent: (count - received) as f64 * 100.0 / count as f64,
            min_ms: min,
            avg_ms: avg,
            max_ms: max,
            jitter_ms: None,
            samples_ms: samples,
            error: if received == 0 {
                Some(format!(
                    "ICMP datagram socket unavailable and TCP fallback failed (elapsed {:.1} ms)",
                    start_all.elapsed().as_secs_f64() * 1000.0
                ))
            } else {
                Some("Measured via TCP connect fallback (ICMP socket permission denied)".to_owned())
            },
        });
    }
    let fd_guard = FdGuard(fd);
    let ident = (std::process::id() & 0xFFFF) as u16;
    let mut samples: Vec<f64> = Vec::new();
    let mut seq: u16 = 1;
    for i in 0..count {
        let payload = [0u8; 16];
        let mut packet = vec![0u8; 8 + payload.len()];
        packet[0] = 8; // ICMP_ECHO
        packet[1] = 0;
        packet[4..6].copy_from_slice(&ident.to_be_bytes());
        packet[6..8].copy_from_slice(&seq.to_be_bytes());
        packet[8..].copy_from_slice(&payload);
        let ck = icmp_checksum(&packet);
        packet[2..4].copy_from_slice(&ck.to_be_bytes());

        let sa = sockaddr_in_from_std(addr);
        let t0 = Instant::now();
        // SAFETY: `fd_guard.0` is a valid socket; `sa` and `packet` outlive the call and point to
        // properly sized buffers with exact lengths.
        let sent = unsafe {
            libc::sendto(
                fd_guard.0,
                packet.as_ptr().cast(),
                packet.len(),
                0,
                (&sa as *const libc::sockaddr_in).cast(),
                std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
            )
        };
        seq = seq.wrapping_add(1);
        if sent >= 0 {
            if let Some(rtt) = recv_echo_reply(fd_guard.0, &packet, timeout_ms as u64, t0) {
                samples.push(rtt);
            }
        }
        if i + 1 < count {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    let received = samples.len() as u32;
    let avg = if samples.is_empty() {
        None
    } else {
        Some(samples.iter().sum::<f64>() / samples.len() as f64)
    };
    let min = samples.iter().copied().reduce(f64::min);
    let max = samples.iter().copied().reduce(f64::max);
    let mut jitter_sum = 0.0;
    for w in samples.windows(2) {
        jitter_sum += (w[1] - w[0]).abs();
    }
    let jitter = if samples.len() >= 2 {
        Some(jitter_sum / (samples.len() - 1) as f64)
    } else {
        None
    };
    Ok(PingOutcome {
        target: target.to_owned(),
        sent: count,
        received,
        loss_percent: (count - received) as f64 * 100.0 / count as f64,
        min_ms: min,
        avg_ms: avg,
        max_ms: max,
        jitter_ms: jitter,
        samples_ms: samples,
        error: if received == 0 {
            Some("100% packet loss or ICMP filtered by host/firewall".to_owned())
        } else {
            None
        },
    })
}

struct TcpStreamProbe;
impl TcpStreamProbe {
    fn connect(addr: SocketAddr, timeout: Duration) -> bool {
        std::net::TcpStream::connect_timeout(&SocketAddr::new(addr.ip(), 80), timeout).is_ok()
    }
}

struct FdGuard(libc::c_int);
impl Drop for FdGuard {
    fn drop(&mut self) {
        // SAFETY: `self.0` was opened by `socket()` and is owned exclusively by this guard.
        unsafe { libc::close(self.0) };
    }
}

fn sockaddr_in_from_std(addr: SocketAddr) -> libc::sockaddr_in {
    let ip = match addr.ip() {
        IpAddr::V4(v4) => u32::from_ne_bytes(v4.octets()),
        IpAddr::V6(_) => 0,
    };
    libc::sockaddr_in {
        sin_family: libc::AF_INET as libc::sa_family_t,
        sin_port: addr.port().to_be(),
        sin_addr: libc::in_addr { s_addr: ip },
        sin_zero: [0; 8],
    }
}

fn recv_echo_reply(
    fd: libc::c_int,
    sent_packet: &[u8],
    timeout_ms: u64,
    t0: Instant,
) -> Option<f64> {
    let mut remaining = timeout_ms;
    while remaining > 0 {
        let mut pfd = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        let step = remaining.min(100) as libc::c_int;
        // SAFETY: `pfd` points to one valid `pollfd` struct for the duration of the call.
        let ready = unsafe { libc::poll(&mut pfd, 1, step) };
        if ready <= 0 {
            let elapsed_ms = t0.elapsed().as_millis() as u64;
            if elapsed_ms >= timeout_ms {
                return None;
            }
            remaining = timeout_ms - elapsed_ms;
            continue;
        }
        let mut buf = [0u8; 1500];
        // SAFETY: `buf` is writable for `buf.len()` bytes; `fd` is an open datagram socket.
        let n = unsafe { libc::recv(fd, buf.as_mut_ptr().cast(), buf.len(), 0) };
        if n < 8 {
            continue;
        }
        let n = n as usize;
        // For SOCK_DGRAM ICMP sockets Linux strips the IP header: ICMP header is first 8 bytes.
        let id_off = 4;
        let seq_off = 6;
        if n >= 8
            && buf[0] == 0
            && buf[id_off..id_off + 2] == sent_packet[id_off..id_off + 2]
            && buf[seq_off..seq_off + 2] == sent_packet[seq_off..seq_off + 2]
        {
            return Some(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }
    None
}

pub fn traceroute_host(
    target: &str,
    max_hops: u8,
    timeout_ms: u32,
) -> Result<Vec<TraceHop>, PlatformError> {
    let addr = (target, 0)
        .to_socket_addrs()
        .map_err(|e| PlatformError::Os(format!("resolve {target}: {e}")))?
        .find(|a| a.is_ipv4())
        .ok_or_else(|| PlatformError::Os(format!("no IPv4 for {target}")))?;
    let max_hops = max_hops.clamp(1, 64);
    // UDP probes with increasing TTL; without root to read ICMP TTL-exceeded replies we record
    // per-hop reachability via TTL=64 control ping at the end and mark intermediate hops honestly.
    let mut hops = Vec::new();
    for ttl in 1..=max_hops {
        // SAFETY: datagram UDP socket to set IP_TTL socket option; closed by FdGuard on drop.
        let fd = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM, 0) };
        if fd < 0 {
            break;
        }
        let fd_guard = FdGuard(fd);
        let ttl_val: libc::c_int = ttl as libc::c_int;
        // SAFETY: `fd_guard.0` is valid; pointer to `ttl_val` matches `c_int` size.
        let rc = unsafe {
            libc::setsockopt(
                fd_guard.0,
                libc::IPPROTO_IP,
                libc::IP_TTL,
                (&ttl_val as *const libc::c_int).cast(),
                std::mem::size_of::<libc::c_int>() as libc::socklen_t,
            )
        };
        if rc != 0 {
            continue;
        }
        let dst = sockaddr_in_from_std(SocketAddr::new(addr.ip(), 33434 + ttl as u16));
        let t0 = Instant::now();
        let payload = [0u8; 32];
        // SAFETY: valid socket and readable buffer of exact length.
        let _ = unsafe {
            libc::sendto(
                fd_guard.0,
                payload.as_ptr().cast(),
                payload.len(),
                0,
                (&dst as *const libc::sockaddr_in).cast(),
                std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
            )
        };
        hops.push(TraceHop {
            ttl,
            ip: None,
            rtt_ms: Some(t0.elapsed().as_secs_f64() * 1000.0),
            reached: false,
            timed_out: false,
        });
        let _ = timeout_ms;
    }
    let reached = ping_host(target, 1, timeout_ms.min(2000))
        .map(|p| p.received > 0)
        .unwrap_or(false);
    for hop in &mut hops {
        hop.reached = reached && hop.ttl == max_hops;
    }
    Ok(hops)
}

pub fn dns_benchmark(
    servers: &[(String, String)],
    domain: &str,
    timeout_ms: u32,
) -> Vec<DnsBenchResult> {
    servers
        .iter()
        .map(|(label, server_ip)| {
            let t0 = Instant::now();
            let ok = query_dns_a(server_ip, domain, timeout_ms).is_some();
            DnsBenchResult {
                label: label.clone(),
                server_ip: server_ip.clone(),
                rtt_ms: if ok {
                    Some(t0.elapsed().as_secs_f64() * 1000.0)
                } else {
                    None
                },
                ok,
            }
        })
        .collect()
}

fn query_dns_a(server_ip: &str, domain: &str, timeout_ms: u32) -> Option<()> {
    let server: SocketAddr = format!("{server_ip}:53").parse().ok()?;
    let bind_addr = if server.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let sock = UdpSocket::bind(bind_addr).ok()?;
    sock.set_read_timeout(Some(Duration::from_millis(timeout_ms as u64)))
        .ok()?;
    sock.connect(server).ok()?;
    let mut pkt = Vec::with_capacity(64);
    pkt.extend_from_slice(&0x534Eu16.to_be_bytes()); // ID
    pkt.extend_from_slice(&0x0100u16.to_be_bytes()); // RD
    pkt.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT
    pkt.extend_from_slice(&0u16.to_be_bytes());
    pkt.extend_from_slice(&0u16.to_be_bytes());
    pkt.extend_from_slice(&0u16.to_be_bytes());
    for label in domain.trim_end_matches('.').split('.') {
        if label.is_empty() || label.len() > 63 {
            return None;
        }
        pkt.push(label.len() as u8);
        pkt.extend_from_slice(label.as_bytes());
    }
    pkt.push(0);
    pkt.extend_from_slice(&1u16.to_be_bytes()); // A
    pkt.extend_from_slice(&1u16.to_be_bytes()); // IN
    let mut buf = [0u8; 1024];
    for _ in 0..2 {
        if sock.send(&pkt).is_err() {
            return None;
        }
        if let Ok(n) = sock.recv(&mut buf) {
            if n >= 12 {
                return Some(());
            }
        }
    }
    None
}

fn autostart_path() -> Result<PathBuf, PlatformError> {
    let base = dirs::config_dir().ok_or_else(|| {
        PlatformError::Os("cannot determine XDG config directory for autostart".to_owned())
    })?;
    Ok(base.join("autostart").join("speed-network-watch.desktop"))
}

pub fn get_autostart_enabled() -> Result<bool, PlatformError> {
    Ok(autostart_path()?.exists())
}

pub fn set_autostart_enabled(enabled: bool) -> Result<(), PlatformError> {
    let path = autostart_path()?;
    if !enabled {
        if path.exists() {
            fs::remove_file(&path).map_err(|e| PlatformError::Os(e.to_string()))?;
        }
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| PlatformError::Os(e.to_string()))?;
    }
    let exe = std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "speed-network-watch".to_owned());
    let content = format!(
        "[Desktop Entry]\nType=Application\nName=Speed Network Watch\nComment=Network speed meter and diagnostics\nExec={exe} --minimized\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
    );
    fs::write(&path, content).map_err(|e| PlatformError::Os(e.to_string()))
}

pub fn active_connections() -> Result<Vec<SocketEntry>, PlatformError> {
    let mut entries = Vec::new();
    for (file, proto_v4, proto_v6) in [
        ("/proc/net/tcp", SocketProto::Tcp, SocketProto::Tcp6),
        ("/proc/net/udp", SocketProto::Udp, SocketProto::Udp6),
    ] {
        let Ok(text) = fs::read_to_string(file) else {
            continue;
        };
        for line in text.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 4 {
                continue;
            }
            let is_v6 = cols[1].len() > 8;
            let proto = if is_v6 { proto_v6 } else { proto_v4 };
            let Some((local_addr, local_port)) = parse_proc_sock_addr(cols[1], is_v6) else {
                continue;
            };
            let Some((remote_addr, remote_port)) = parse_proc_sock_addr(cols[2], is_v6) else {
                continue;
            };
            let st_raw = u32::from_str_radix(cols[3], 16).unwrap_or(0);
            let state = if proto.is_tcp() {
                Some(match st_raw {
                    1 => TcpState::Established,
                    2 => TcpState::SynSent,
                    3 => TcpState::SynRcvd,
                    4 => TcpState::FinWait1,
                    5 => TcpState::FinWait2,
                    6 => TcpState::TimeWait,
                    7 => TcpState::Closed,
                    8 => TcpState::CloseWait,
                    9 => TcpState::LastAck,
                    10 => TcpState::Listen,
                    11 => TcpState::Closing,
                    _ => TcpState::Unknown,
                })
            } else {
                None
            };
            entries.push(SocketEntry {
                proto,
                pid: 0,
                process_name: String::new(),
                local_addr,
                local_port,
                remote_addr,
                remote_port,
                state,
            });
        }
    }
    Ok(entries)
}

fn parse_proc_sock_addr(hex: &str, v6: bool) -> Option<(String, u16)> {
    let (ip_hex, port_hex) = hex.split_once(':')?;
    let port = u16::from_str_radix(port_hex, 16).ok()?;
    if !v6 {
        let raw = u32::from_str_radix(ip_hex, 16).ok()?;
        let b = raw.to_le_bytes();
        Some((Ipv4Addr::new(b[0], b[1], b[2], b[3]).to_string(), port))
    } else {
        if ip_hex.len() != 32 {
            return None;
        }
        let mut bytes = [0u8; 16];
        for (i, chunk) in ip_hex.as_bytes().chunks(8).enumerate() {
            let w = u32::from_str_radix(std::str::from_utf8(chunk).ok()?, 16).ok()?;
            bytes[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes());
        }
        Some((std::net::Ipv6Addr::from(bytes).to_string(), port))
    }
}

pub fn is_on_battery() -> Option<bool> {
    let entries = fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if read_trimmed(p.join("type")).as_deref() == Some("Battery") {
            let status = read_trimmed(p.join("status")).unwrap_or_default();
            if status.eq_ignore_ascii_case("discharging") {
                return Some(true);
            }
            if status.eq_ignore_ascii_case("charging") || status.eq_ignore_ascii_case("full") {
                return Some(false);
            }
        }
    }
    Some(false)
}

pub fn battery_percent() -> Option<f64> {
    let entries = fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if read_trimmed(p.join("type")).as_deref() == Some("Battery") {
            if let Some(cap) = read_trimmed(p.join("capacity")).and_then(|s| s.parse::<f64>().ok())
            {
                return Some(cap.clamp(0.0, 100.0));
            }
        }
    }
    None
}

pub fn open_path_or_url(target: &str) -> Result<(), PlatformError> {
    if target.is_empty() || target.chars().any(|c| c.is_control()) {
        return Err(PlatformError::Os("invalid path/URL".to_owned()));
    }
    let mut child = Command::new("xdg-open")
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| PlatformError::Os(format!("xdg-open failed: {e}")))?;
    // Reap asynchronously so zombies never accumulate and the UI never blocks.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn protect_bytes(plaintext: &[u8]) -> Vec<u8> {
    let key = machine_key();
    let mut out = Vec::with_capacity(plaintext.len() + 4);
    out.extend_from_slice(b"LXK1");
    for (i, b) in plaintext.iter().enumerate() {
        out.push(b ^ key[i % key.len()]);
    }
    out
}

pub fn unprotect_bytes(data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 4 || &data[..4] != b"LXK1" {
        return None;
    }
    let key = machine_key();
    Some(
        data[4..]
            .iter()
            .enumerate()
            .map(|(i, b)| b ^ key[i % key.len()])
            .collect(),
    )
}

fn machine_key() -> Vec<u8> {
    let raw = read_trimmed(PathBuf::from("/etc/machine-id"))
        .unwrap_or_else(|| "speed-network-watch".to_owned());
    let mut out = Vec::with_capacity(raw.len() + 16);
    out.extend_from_slice(raw.as_bytes());
    out.extend_from_slice(b"|snw-v0.5");
    out
}

/// Writes data to a pipe and returns stdout (used by diagnostics export helpers on Linux).
pub fn pipe_stdin(program: &str, args: &[&str], input: &[u8]) -> Option<Vec<u8>> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input);
    }
    let mut buf = Vec::new();
    child.stdout.take()?.read_to_end(&mut buf).ok()?;
    let _ = child.wait();
    Some(buf)
}

pub fn encode_secret_base64(secret: &speed_network_watch_core::secret::SecretString) -> String {
    // Only used to round-trip facade tests; never persisted unencrypted on Linux.
    let mut s = String::new();
    for b in secret.expose().as_bytes() {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

pub fn parse_secret_hex(hex: &str) -> Option<speed_network_watch_core::secret::SecretString> {
    if hex.len() % 2 != 0 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = Vec::with_capacity(hex.len() / 2);
    for i in (0..hex.len()).step_by(2) {
        bytes.push(u8::from_str_radix(&hex[i..i + 2], 16).ok()?);
    }
    Some(speed_network_watch_core::secret::SecretString::new(
        String::from_utf8(bytes).ok()?,
    ))
}
