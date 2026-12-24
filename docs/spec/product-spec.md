# Clean-Room Product Specification — Speed Network Watch

> **Clean-room notice:** This document describes desired user-facing **behaviors** only, distilled from functional network-monitoring requirements. It contains zero proprietary source code, zero decompiled artifacts, zero personal data, and zero commercial paywall/telemetry mechanisms.

---

## 1. Product Philosophy (Anti-Gimmick Contract)

Every feature ships **unlocked and free** in a single native Rust + GPUI Windows app:

### Explicitly Excluded (Never Implement)
- Subscriptions, trials, 1-year passes, paywall dialogs, or "Go Premium" banners.
- Promotional browser redirects (no auto-opening store links or calculator sites).
- Third-party app catalog ("Our Apps") or WebView2 promotional hubs.
- Device telemetry, hardware UUID hashing, hardcoded API keys, or remote installation tracking.
- Residential-proxy / idle-bandwidth-sharing SDKs (e.g., Infatica-style integrations).
- Fabricated metrics (never present window/memory lists as per-process network bandwidth).

---

## 2. Core Feature Specifications

### 2.1 Floating Always-On-Top Speed Widget
- Borderless, compact floating window displaying live upload/download speeds.
- **Interactions**: drag anywhere, double-click to minimize to tray, lock/unlock position, per-monitor fractional position anchor (`rel_x`, `rel_y`) clamped inside active monitor bounds, PerMonitorV2 DPI scaling.
- **Layouts**: `TwoRow` (default), `OneRow`, `Mini` (Combined / Download / Upload); optional card style & sparkline (`sparkline_points`, default `60`).
- **Indicators**: `Arrows`, `BoldArrows`, `Chevrons`, `Angles`, `Triangles`, `Circles`, `Letters` (`D`/`U`), `None`.
- **Units & Formatting**: `Auto` or fixed (`Kbps`, `Mbps`, `Gbps`, `KB/s`, `MB/s`, `GB/s`), bits vs bytes toggle, `0..=3` decimals, tabular numeric font to prevent jitter.
- **Colors**: named presets + custom background/download/upload hex colors + transparent background toggle.
- **Fade & Hide**: `hide_in_fullscreen` (default on), `fade` when idle (`threshold_kib_per_sec`, `delay_seconds`, `Dim` vs `Hide`, `dim_opacity_percent`).
- **Behavior**: refresh presets `500 ms` / `1000 ms` / `2000 ms`, `always_on_top`, optional taskbar pinning (with auto-hide/vertical-taskbar guidance), keyboard shortcuts (`Ctrl+S` show, `Ctrl+H` hide, `S` settings, `D` dashboard, `Q` exit confirm, `M`/`Z` font size).

### 2.2 Main Window Shell & Navigation
- Custom/clean title bar with system summary strip (hostname, CPU, RAM, Windows edition, uptime), theme toggle (`Dark` / `Light` / `System`), language toggle (`id` / `en`), live speed pill, and floating-widget toggle.
- Collapsible sidebar with **14 sections** (all unlocked):
  1. Dashboard
  2. Speed Test
  3. Adapter Config
  4. Usage Stats
  5. Data Plan
  6. Test History
  7. WiFi
  8. Network Info
  9. Network Interface
  10. Active Process
  11. Network Tools
  12. Stop Watch
  13. Settings
  14. About

### 2.3 Dashboard
- Live stat cards: Download, Upload, Latency (`1.1.1.1` ICMP/TCP probe), Jitter, Packet Loss.
- Live throughput chart (`10s` / `1m` / `5m` / `30m` / `1h`) + historical ranges (`24h` / `7d` / `30d` / `90d`), series toggles, Pause/Resume (background sampling continues), zoom Reset, Peak/Avg/Min/Max summary.
- Honest empty/paused states and active-adapter badge (showing fallback notice if manual adapter disappears).

### 2.4 Adapter Config & Network Interface
- Enumerate adapters via Win32 `GetIfTable2` + classify physical (Ethernet, Wi-Fi, Mobile), VPN (WireGuard/Wintun, OpenVPN/TAP, Tailscale, ZeroTier, WARP, enterprise VPNs), virtual (Hyper-V, Docker, WSL, VMware, VirtualBox), filter drivers (NPCAP/QoS/WFP), loopback, and tunnels.
- Selection modes: `Auto` (default-route physical adapter), `Manual` (specific GUID/ID), `All` (sum of physical Up adapters).
- `exclude_vpn` and `exclude_virtual` toggles (default on) to prevent double-counting.
- Detailed interface table: Up filter, link speed, RX/TX bytes, MAC, IPv4/IPv6, gateway, DNS, description, copy button.

### 2.5 Speed Test & Test History
- Phased workflow: Idle → Latency/Jitter/Loss probe → Download warm-up + ramp → Upload ramp → Loaded-latency / Bufferbloat grade (`A`–`F`) → Service readiness scores (Streaming, Gaming, Video Calls) → Done / Cancelled / Failed.
- Uses public HTTP(S) endpoints by default, overridable via `SPEED_NETWORK_WATCH_SPEEDTEST_BASE_URL` (supporting loopback deterministic test servers; credentials in URL rejected).
- Graceful HTTP 429 rate-limit & timeout messaging, instant cancellation via `CancellationToken`.
- Copy result card / Save as PNG export.
- Local history (up to 200 entries), sortable table, clear button, export report.

### 2.6 Usage Stats & Data Plan
- Clearly distinguish **local NIC-counter tracking** (since app tracking baseline) from OS-level Windows per-connection history (`Windows.Networking.Connectivity`) so numbers never silently contradict each other.
- Daily bar chart + Day-wise view + optional OS history integration; `7d` / `30d` / `90d` all free.
- Monthly data plan limit (default 500 GB decimal; `0` = unlimited), billing cycle start day (`1..=31`), fire-once smart alerts (`50%`, `75%`, `90%`, `100%`, plus custom thresholds).

### 2.7 WiFi
- Native `wlanapi.dll` live status (SSID, signal quality %, BSSID, PHY standard, RX/TX link rate, connected/disconnected).
- Default QR code is **SSID-only** for privacy; revealing/copying saved passwords requires explicit user action, `zeroize` handling, and optional clipboard auto-clear (`privacy.clipboard_clear_seconds`, default 30 s).
- Optional Forget Network action behind confirmation dialog (`privacy.confirm_forget_network`).

### 2.8 Network Info
- Hostname, OS edition, local IPv4/IPv6, subnet, gateway, DHCP lease, DNS servers, MAC, link speed, copy per-row and Copy All.
- Public IP lookup is **opt-in / user-triggered** only (never runs silently on startup).

### 2.9 Active Process
- Lists active processes via `sysinfo` with PID, name, memory, CPU %, search, and refresh.
- Explicitly states that Windows requires kernel ETW + Admin rights for per-process B/s — **never fabricates network speed per process**.

### 2.10 Network Tools
- **ICMP Ping** via native Win32 `IcmpSendEcho2` (no Admin, no `cmd.exe` popup) with min/avg/max/jitter/loss and per-probe bar chart.
- **DNS Lookup** and **IP Lookup** (IPv4/IPv6 classification: private, loopback, multicast, link-local).
- **Traceroute** with timeout, cancel, clear, and copy.

### 2.11 Stop Watch & Export
- High-precision elapsed timer (`HH:MM:SS.cs`) with Start/Pause/Resume/Lap/Reset.
- Session byte/rate tracking (`Total`, `Max`, `Min`, `Avg`, bytes/bits toggle) and text export.

### 2.12 Settings, Tray & Utilities
- Searchable settings (`Ctrl+F`), per-section reset & widget-only reset (leaving theme/monitoring/data plan intact), atomic JSON saves + `.bak` recovery.
- System tray icon (`Shell_NotifyIconW`) with double-click show/hide, context menu (Show/Hide, Dashboard, Settings, Speed Test, Refresh Interval, Adapter Mode, Always on Top, Lock Position, Pause/Resume, About, Exit), close-to-tray behavior, single-instance guard, HKCU Run autostart (zero Admin), and optional Screen Capture utility (saving PNG/JPEG/BMP cleanly without overlapping buttons).
