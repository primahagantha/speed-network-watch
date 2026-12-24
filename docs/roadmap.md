# Competitor Analysis and Feature Roadmap

Last updated: 2026-12-24 (baseline: Speed Network Watch `v0.5.0`).

This document compares Speed Network Watch against established desktop network monitors, taskbar meters, and packet inspection tools to decide what belongs in `v0.6.0` and later releases. Every gap below separates facts about Windows/Linux user-mode access from features that require kernel drivers or Administrator rights.

## Market snapshot

- **Strongest lesson:** Users install lightweight meters (TrafficMonitor, DU Meter, Waybar) for low-overhead everyday speed readouts, and install heavier tools (GlassWire, NetWorx, Sniffnet, Safing Portmaster, Little Snitch) when they need alerts, history, remote server identity, or per-app visibility.
- **Best opportunity:** Combine a fast, zero-telemetry native Rust widget with opt-in diagnostics, local alerts, clean JSON/CSV exports, and a vetted community Theme and Shape Market, all free in one cross-platform binary without forcing users into a subscription or an Electron runtime.

## Feature comparison matrix

| Capability | Speed Network Watch v0.5.0 | TrafficMonitor | GlassWire | NetWorx | DU Meter | BWMeter | Sniffnet | Portmaster | Little Snitch | Waybar |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| License / cost | MIT / Apache-2.0 (free) | Open source | Freemium (Pro paid) | Paid (legacy free) | Paid after trial | Paid shareware | Open source (Rust) | Open source / freemium | Paid (macOS) | Open source |
| Windows + Linux | Yes (x64) | Windows only | Windows / Android | Windows / macOS / Linux | Windows | Windows | Cross-platform | Windows / Linux | macOS only | Linux Wayland |
| Floating / taskbar widget | 34 shapes + Studio v2 | Floating + taskbar | Mini graph | Taskbar / graph | Floating / taskbar | Classic | No | No | Mini meter | Bar module |
| Custom JSON theme / shape market | Yes (32 catalog items: 16 themes, 16 shapes) | Skins | No | Limited | No | No | Themes | No | No | CSS config |
| Active TCP/UDP table | Yes (no Admin) | No | Yes | Partial | No | Yes | Yes (pcap) | Yes | Yes | No |
| Per-app live bytes/sec | Discloses ETW + Admin limit | Basic | Yes (service) | Yes | Basic | Yes (driver) | Yes (pcap/Npcap) | Yes (driver) | Yes (NE ext) | No |
| Multi-source speed test + bufferbloat | Yes (20 built-in entries + custom URL, A to F) | No | No | Basic meter | No | No | No | No | No | No |
| Wi-Fi channel analyzer + QR | Yes (2.4/5/6 GHz) | No | No | No | No | No | No | No | No | Status only |
| Remote IP country / GeoIP | Not yet | No | Yes | No | No | No | Yes (offline DB) | Yes | Yes (map) | No |
| Threshold alerts / webhooks | Quota alerts only | Simple alerts | Security alerts | Quota + auto-disconnect | Alert limits | Rule alerts | Alerts + webhook | Privacy alerts | Interactive prompt | Custom script |
| Traffic shaping / firewall rules | Out of scope (no driver) | No | Interactive firewall | No | No | Yes (driver) | No | App firewall | App firewall | No |
| Telemetry / ads | Zero | Zero | Account / cloud options | None | License check | License check | Zero | Optional SPN | Zero | Zero |

Notes: competitor capabilities are summarized from public product docs and comparisons (SaasHub, Beebom, WinOSBite, GitHub repositories for Sniffnet, Portmaster, Throttle, and Waybar). Competitors requiring kernel drivers (`WinDivert`, `Npcap`, Windows Filtering Platform callouts) gain per-app blocking and rate limiting at the cost of Administrator UAC prompts and driver signing requirements.

## What to build next (and what to skip)

### v0.6.0 priorities (no kernel driver required)

1. **Threshold and anomaly notifications (local toast + opt-in webhook):** alert when download/upload stays below a user target, ping spikes past a threshold, gateway drops, or a new LAN neighbor MAC joins. Optional HTTP POST JSON webhook (user-configured URL only, credentials blocked, off by default) modeled on Sniffnet's webhook delivery.
2. **Offline GeoIP country lookup for Active Connections:** bundle an optional user-imported MMDB/IP-to-ASN file (zero silent downloads) so Active Connections displays remote country code and organization without calling any external API.
3. **JSON / Waybar / Polybar status pipe (`--status-json`):** emit live one-line JSON (download B/s, upload B/s, ping ms, active adapter, SSID, CPU/RAM/GPU) on stdout so Linux tiling window managers and custom dashboards can consume Speed Network Watch cleanly.
4. **Connection history timeline (local ring buffer):** record periodic snapshots of remote endpoints and connection counts in `<config_dir>/history/` (atomic writes + `.bak`, retention limit) so users can answer "what changed ten minutes ago" without packet capture.
5. **Custom PNG / WebP icon picker in desktop Studio:** surface the already-validated `icon_image`, `download_icon_image`, `upload_icon_image`, and `logo_image` fields inside the native Rust Studio UI with a file dialog (web Studio supports upload starting now).

### v0.7.0 priorities (distribution and power users)

1. **SignPath Foundation Authenticode signing:** eliminate Windows SmartScreen warnings on `Setup.exe` and standalone binaries.
2. **WinGet and Scoop publishing:** activate the manifests under `packaging/` once signed release artifacts are live.
3. **Scheduled outage and speed test runs (opt-in):** allow running a periodic ping or low-data speed test profile (for example every 30 min) to build ISP reliability charts for support tickets.
4. **Windows AppContainer / firewall export helper:** export a PowerShell snippet referencing Windows Firewall (`New-NetFirewallRule`) for a suspicious endpoint seen in Active Connections. The user reviews and runs it themselves; Speed Network Watch stays non-elevated.

### v1.0.0 candidates (explicitly opt-in)

1. **Separate optional ETW helper binary for live per-app B/s on Windows:** keep the main app `asInvoker` with zero Admin prompts, and only prompt for elevation when a user launches the optional per-process bandwidth inspector.
2. **Linux `eBPF` or `nethogs`-style socket-byte helper:** optional per-PID byte counters on Linux where permissions allow.
3. **Cross-platform macOS target:** once `gpui` platform parity and testing runners are available.

## What we will not copy

- **Silent packet capture or mandatory `Npcap`/`WinDivert` driver installs:** breaks the no-Admin, single-binary promise.
- **Built-in VPN / proxy / bandwidth-sharing SDKs:** violates the zero-telemetry and honest-utility rules.
- **Subscriptions, trial locks, or paid skin packs:** all monitoring tools, custom shapes, themes, and diagnostics stay free under MIT OR Apache-2.0.
