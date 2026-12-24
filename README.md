<p align="center">
  <img src="assets/banner.svg" alt="Speed Network Watch: Native Rust and GPUI Windows network speed monitor, floating bandwidth widget, and diagnostics toolkit" width="100%" />
</p>

<h1 align="center">Speed Network Watch</h1>

<p align="center">
  Real-time Windows network speed monitor, floating bandwidth widget, and diagnostics toolkit written in Rust and GPUI.<br />
  One 20.78 MB executable. Free, open source, zero telemetry, zero paywalls, zero WebView2.
</p>

<p align="center">
  <a href="#install-and-try-it">Download Setup</a> ·
  <a href="#what-is-inside">Features</a> ·
  <a href="#measured-footprint">Footprint</a> ·
  <a href="#comparison">Comparison</a> ·
  <a href="#faq">FAQ</a> ·
  <a href="docs/architecture.md">Docs</a>
</p>

<p align="center">
  <a href="https://github.com/primahagantha/speed-network-watch/actions/workflows/ci.yml"><img src="https://github.com/primahagantha/speed-network-watch/actions/workflows/ci.yml/badge.svg" alt="CI status" /></a>
  <a href="release-gate.json"><img src="https://img.shields.io/badge/version-v0.2.0-0F766E.svg" alt="Version v0.2.0" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-334155.svg" alt="MIT or Apache-2.0 license" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-115E59.svg" alt="Windows 10 and 11 x64" />
  <img src="https://img.shields.io/badge/telemetry-none-065F46.svg" alt="No telemetry" />
  <img src="https://img.shields.io/badge/rust-1.85%2B-B45309.svg" alt="Rust 1.85+" />
</p>

---

Many Windows bandwidth meters lock floating layouts or quota alerts behind subscriptions, run a browser engine in the background, or double-count traffic when a VPN is active. **Speed Network Watch** is a native Windows desktop app built in Rust and GPUI (`Direct3D 11`) that keeps every monitoring and diagnostics tool free, runs without Administrator rights, and never phones home.

## Install and Try It

### Option 1: Windows Setup EXE (Recommended, no Admin prompt)

Run `dist/SpeedNetworkWatch-Setup-0.2.0-windows-x64.exe` (built locally from [`scripts/installer.nsi`](scripts/installer.nsi)). It installs per-user into `%LOCALAPPDATA%\Programs\SpeedNetworkWatch`, creates Start Menu and Desktop shortcuts, and registers a standard uninstaller in Apps & Features.

To rebuild the installer locally after installing [NSIS](https://nsis.sourceforge.io/):

```powershell
cargo build --release -p speed-network-watch-app
makensis scripts/installer.nsi
```

### Option 2: Portable Mode

Place an empty file named `speed-network-watch.portable` next to `speed-network-watch.exe`. Settings, usage history, logs, and crash reports stay inside `speed-network-watch-data\` beside the executable.

### Option 3: Build from Source

Requires Windows 10 (1809+) or 11 x64, Rust `1.85+` (`x86_64-pc-windows-msvc`), Visual Studio Build Tools (C++ workload + Windows SDK), and Python `3.10+`:

```powershell
git clone https://github.com/primahagantha/speed-network-watch.git
cd speed-network-watch
git config core.hooksPath .githooks

cargo test --workspace
cargo build --release -p speed-network-watch-app
.\target\release\speed-network-watch.exe --self-test
```

### CLI Flags

| Flag | Purpose |
| :--- | :--- |
| `--config-dir <PATH>` | Override settings, history, logs, and crash report directory |
| `--minimized` | Start with the main dashboard hidden in the system tray |
| `--no-widget` | Skip opening the floating speed widget on launch |
| `--console` | Attach or allocate a console window for diagnostic logs |
| `--self-test` | Run live OS checks (NICs, network info, Wi-Fi, processes), print JSON, and exit |
| `--version` | Print package version and exit |

---

## What Is Inside

All 15 sections ship unlocked in both **Indonesian (`id`)** and **English (`en`)** using plain everyday language, with **Dark (Graphite Carbon)**, **Light (Calibrated Paper)**, and **System** themes verified to WCAG AA contrast (unit-tested in `theme.rs`).

| Group | Tool | What It Actually Does |
| :--- | :--- | :--- |
| **Monitor** | **Dashboard** | Live download/upload readout (`Consolas` tabular numbers), 60-sample traces with peak labels, monitored adapter summary, ping snapshot, and quota progress. |
| **Monitor** | **Adapter Config** | `Auto`, `Manual`, and `All` modes via Win32 `GetIfTable2` and `GetBestInterface`, VPN/virtual exclusion to stop double-counting, `Active only (UP)` filter, and Copy MAC. |
| **Monitor** | **Network Interface** | Compact table showing index, operational status, type, link speed (Mbps), cumulative RX/TX bytes, and MAC address across detected Windows adapters. |
| **Diagnostics** | **Speed Test** | Phased HTTP download, upload, ping, jitter, and packet-loss test using Cloudflare public endpoints (or `SPEED_NETWORK_WATCH_SPEEDTEST_BASE_URL`) with instant cancellation and HTTP 429 reporting. |
| **Diagnostics** | **Test History** | Local JSON log (up to 200 completed runs), instant Clear sync, and plain-text report export. |
| **Diagnostics** | **Network Tools** | Native Win32 ICMP ping (`IcmpSendEcho2`, no Admin, no `cmd.exe` popup), automatically detected Default Gateway target, RTT bar chart, and bilingual service readiness estimates (4K streaming, online gaming, video calls) after a real ping runs. |
| **Diagnostics** | **WiFi** | Live WLAN AutoConfig (`wlanapi.dll`) SSID, signal %, PHY standard, link RX/TX Mbps, BSSID copy, and **SSID-only QR code** (ISO 4-module quiet zone; never reads passwords silently). |
| **Diagnostics** | **Network Info** | Local kernel snapshot: hostname, OS, primary adapter, IPv4, IPv6 (`AF_UNSPEC`), default gateway, and DNS servers with zero outbound packets, plus Copy per row and Copy All. |
| **Diagnostics** | **Active Process** | Top 30 processes by resident RAM and CPU % via `sysinfo`. Explicitly notes that Windows per-process B/s requires kernel ETW + Admin rather than inventing fake speeds. |
| **Usage** | **Usage Stats** | Session totals and 14-day bar chart built from local NIC counter deltas, with safe baseline resets when switching adapters. |
| **Usage** | **Data Plan** | Monthly cap presets (`Unlimited`, `100 GB`, `250 GB`, `500 GB`, `1 TB`), billing cycle start day, and fire-once alerts (`50%`, `75%`, `90%`, `100%`, editable in `settings.json`). |
| **Usage** | **Stop Watch** | Elapsed timer (`HH:MM:SS.cs`) capturing real session download and upload bytes plus per-lap splits. |
| **System** | **Activity Log** | Built-in viewer for redacted local runtime logs with `All` / `Info` / `Warning` / `Error` filters, Copy confirmation, and folder shortcuts to logs and crash reports. |
| **System** | **Settings** | Live floating-widget preview, **6 shapes**, **6 color themes**, **3 corner styles**, opacity (`60–100%`), **6 position presets**, fullscreen auto-hide, units, decimals, font size, arrows, `500/1000/2000 ms` refresh, theme, language, and Windows startup toggle. |
| **System** | **About** | Version info, architecture notes, and **opt-in** redacted crash report review with a pre-filled GitHub Bug Report button. |

### Floating Always-On-Top Widget

A compact frameless (`WS_POPUP`) speed meter that stays above other windows without blocking work:
- **6 shapes**: `Two Row`, `One Row`, `Mini` (combined, download, or upload), `Split Card`, `Taskbar Strip` (`240×34`), and `Graph Card`.
- **6 color themes** (`Graphite`, `Paper`, `Ocean`, `Amber`, `Emerald`, `Mono`), **3 corner styles** (`Sharp`, `Rounded`, `Pill`), opacity (`60–100%`), optional top header bar, and see-through mode.
- **Drag anywhere** when unlocked (coordinates saved automatically), **double-click** to open Home, **right-click** for the full bilingual quick menu (shared with the system tray), lock position, and auto-hide during fullscreen games/videos.

---

## Measured Footprint

Measured on Windows x64 (`rustc 1.99.0`, release build with thin LTO and `codegen-units = 1`). Full breakdown in [`docs/benchmarks.md`](docs/benchmarks.md).

| Metric | Measured Value |
| :--- | :--- |
| Release executable | **20.78 MB** (`21,789,184` bytes) |
| Third-party runtime DLLs | **0** (Windows OS DLLs only; `dumpbin /dependents` verified) |
| Live WorkingSet RAM (4 s post-launch, `--no-widget`) | **70.18 MB** |
| Startup CPU (first 4 s) | **0.44 s** |
| Headless `--self-test` wall time | **872 ms** (69 NICs, 32 Up, Wi-Fi + `sysinfo` checked) |
| Live `GetIfTable2` snapshot | **1.42 ms** (0.14% of a 1 s polling cycle) |
| Steady-state `RateTracker::update` (69 NICs) | **10.26 us** |

---

## Comparison

| Capability | Speed Network Watch | Typical Freemium / Electron Meters |
| :--- | :--- | :--- |
| Runtime & UI | Native Rust + GPUI (`Direct3D 11`) | Electron / WebView2 / bundled `.NET` |
| TLS stack | Windows Schannel (`secur32.dll`) | Often bundled OpenSSL DLLs |
| Widget layouts, 500 ms tick, quota alerts | Free in the single build | Often split across paid tiers |
| VPN/virtual double-count prevention | On by default (`exclude_vpn`, `exclude_virtual`) | Often manual or missing |
| Telemetry & bandwidth sharing | None | Often analytics or proxy SDKs |
| Crash reports | Redacted locally; user opens GitHub Issue manually | Often auto-uploaded |
| Admin privileges required | No (`asInvoker`, `HKCU` autostart, per-user installer) | Sometimes required |

---

## Privacy & Crash Reporting

- **Zero silent telemetry**: No analytics, no ads, no upgrade popups, and no background uploads. Outbound traffic runs only when you trigger **Speed Test**, **ICMP Ping**, or click **Open GitHub**.
- **Redacted local logs**: Daily rotating logs (max 14 files) under `<config_dir>\logs\` strip credentials, Wi-Fi QR passwords, tokens, long hex blobs, MACs, user paths, and public IPv4 addresses before writing to disk.
- **Opt-in crash reporting**: Panics write a redacted Markdown summary to `<config_dir>\crashes\` (capped at 20 files). On next launch, you choose whether to inspect it, copy it, delete it, or open a pre-filled GitHub Bug Report URL.

---

## FAQ

**Does Speed Network Watch require Administrator privileges?**
No. Core monitoring (`GetIfTable2`), local network info, Wi-Fi status (`wlanapi.dll`), ICMP ping (`IcmpSendEcho2`), per-user setup, and startup (`HKCU\...\Run`) all work under a standard Windows user account.

**Why does Active Process show RAM and CPU instead of per-app network B/s?**
Windows requires kernel ETW tracing with Administrator rights to attribute live B/s per process. Rather than showing misleading estimates, the view reads real RAM and CPU from `sysinfo` and keeps total adapter speed accurate on the Dashboard.

**Why does Windows SmartScreen warn when I run the Setup EXE?**
Pre-1.0 builds ship unsigned until code-signing secrets (Authenticode / SignPath.io) are wired into CI. Verify the checksum against `SHA256SUMS.txt` on official releases or build from source.

**How do I switch between Indonesian and English, or reset settings?**
Open **Settings -> Appearance & Startup -> Language** (`Indonesia` / `English`). You can reset widget or monitoring sections individually, or delete `settings.json` to regenerate clean defaults. Settings save atomically with an automatic `.bak` backup.

**Which environment variables are supported?**
All overrides are read strictly in [`crates/speed-network-watch-services/src/config.rs`](crates/speed-network-watch-services/src/config.rs): `SPEED_NETWORK_WATCH_CONFIG_DIR`, `SPEED_NETWORK_WATCH_SPEEDTEST_BASE_URL` (no embedded `user:pass@` allowed), `SPEED_NETWORK_WATCH_ARTIFACT_DIR`, and `RUST_LOG`.

---

## Architecture & Documentation

5-crate DAG with zero circular edges (`core`, `services`, and `ui` enforce `#![forbid(unsafe_code)]`):

```text
core <- { platform, services, ui } <- app (speed-network-watch.exe)
```

| Doc | What It Covers |
| :--- | :--- |
| [`docs/architecture.md`](docs/architecture.md) | Crate boundaries, threading model, config layout, invariants |
| [`docs/tech-stack.md`](docs/tech-stack.md) | Why GPUI Kit, `windows 0.62`, Schannel, Tokio, `sysinfo`, and `jiff` |
| [`docs/benchmarks.md`](docs/benchmarks.md) | Hot-path timings, binary size, RAM, CPU, and DLL audit |
| [`docs/spec/features-matrix.md`](docs/spec/features-matrix.md) | Honest feature-by-feature implementation status |
| [`docs/spec/product-spec.md`](docs/spec/product-spec.md) | Clean-room behavioral specification |
| [`docs/releasing.md`](docs/releasing.md) | SemVer 2.0.0, Conventional Commits, and `release-gate.json` |
| [`SECURITY.md`](SECURITY.md) | Threat model, redaction, DPAPI, and private vulnerability reporting |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | Local setup, coding rules, hooks, and PR checklist |
| [`CHANGELOG.md`](CHANGELOG.md) | Release history and unreleased changes |

---

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option (see [LICENSE](LICENSE)). Third-party notices live in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
