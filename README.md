<p align="center">
  <img src="assets/banner.svg" alt="Speed Network Watch: Native Rust and GPUI Windows network speed monitor, floating bandwidth widget, and diagnostics toolkit" width="100%" />
</p>

<h1 align="center">Speed Network Watch</h1>

<p align="center">
  Real-time **Windows &amp; Linux** network speed monitor, fully shapeable floating widget, and diagnostics toolkit written in Rust and GPUI.<br />
  One native binary. Free, open source, zero telemetry, zero paywalls, zero WebView2.
</p>

<p align="center">
  <a href="https://primahagantha.github.io/speed-network-watch/">Website &amp; JSON Builder</a> &middot;
  <a href="#install-and-try-it">Download Setup</a> &middot;
  <a href="#preview">Preview</a> &middot;
  <a href="#what-is-inside">Features</a> &middot;
  <a href="#customization">Themes &amp; Shapes</a> &middot;
  <a href="#measured-footprint">Footprint</a> &middot;
  <a href="docs/architecture.md">Docs</a>
</p>

<p align="center">
  <a href="https://github.com/primahagantha/speed-network-watch/actions/workflows/ci.yml"><img src="https://github.com/primahagantha/speed-network-watch/actions/workflows/ci.yml/badge.svg" alt="CI status" /></a>
  <a href="https://primahagantha.github.io/speed-network-watch/"><img src="https://img.shields.io/badge/pages-live%20builder-0F766E.svg" alt="GitHub Pages JSON Builder" /></a>
  <a href="release-gate.json"><img src="https://img.shields.io/badge/version-v0.5.0-0F766E.svg" alt="Version v0.5.0" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-334155.svg" alt="MIT or Apache-2.0 license" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%2B%20Linux-115E59.svg" alt="Windows and Linux" />
  <img src="https://img.shields.io/badge/telemetry-none-065F46.svg" alt="No telemetry" />
  <img src="https://img.shields.io/badge/rust-1.85%2B-B45309.svg" alt="Rust 1.85+" />
</p>

---

Many bandwidth meters lock floating layouts or quota alerts behind subscriptions, embed a browser engine in the background, or double-count traffic when a VPN is active. **Speed Network Watch** is a native Windows &amp; Linux desktop app built in Rust and GPUI that keeps every monitoring and diagnostics tool free, runs without Administrator rights, and never phones home.

## What's new in v0.5.0

- **Shape & Theme Studio** — literal freeform widget design: pixel positions, 10 body silhouettes, fonts, custom icons/SVG, GPU/VRAM/RAM byte formats, and JSON import.
- **34 built-in widget shapes & 33 app skins** + a curated **Community Market** with maintainer approval (`@primahagantha`) and one-click install.
- **22+ speedtest sources** with latency ranking, plus **auto-update** with release notes, download progress, and in-app install.
- **Wi-Fi Location "Allow" button** fixes Windows BSSID/channel error code 5, plus **Linux (X11/Wayland)** support.
- **Full technical docs** on the [website](https://primahagantha.github.io/speed-network-watch/#docs), authored & maintained by [@primahagantha](https://github.com/primahagantha) — [contributors welcome](CONTRIBUTING.md)!

## Install and Try It

### Option 1: Windows Setup EXE (Recommended, no Admin prompt)

Download `SpeedNetworkWatch-Setup-0.5.0-windows-x64.exe` from [GitHub Releases](https://github.com/primahagantha/speed-network-watch/releases/latest) or build it locally from [`scripts/installer.nsi`](scripts/installer.nsi). It installs per-user into `%LOCALAPPDATA%\Programs\SpeedNetworkWatch`, creates Start Menu and Desktop shortcuts, and registers a standard uninstaller in Apps & Features.

```powershell
cargo build --release -p speed-network-watch-app
makensis scripts/installer.nsi
```

### Option 2: Portable Mode

Download `SpeedNetworkWatch-v0.3.0-windows-x64.zip` (or place an empty `speed-network-watch.portable` file next to `speed-network-watch.exe`). Settings, custom themes, custom shapes, usage history, logs, and crash reports stay inside `speed-network-watch-data\` beside the executable.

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

Package manager templates (WinGet & Scoop) and SignPath Foundation signing status live in [`docs/distribution.md`](docs/distribution.md).

### CLI Flags

| Flag | Purpose |
| :--- | :--- |
| `--config-dir <PATH>` | Override settings, themes, shapes, history, logs, and crash report directory |
| `--minimized` | Start with the main dashboard hidden in the system tray |
| `--no-widget` | Skip opening the floating speed widget on launch |
| `--console` | Attach or allocate a console window for diagnostic logs |
| `--self-test` | Run live OS checks (NICs, network info, Wi-Fi, processes), print JSON, and exit |
| `--version` | Print package version and exit |

---

## Preview

Interactive web preview and starter JSON builder: **[primahagantha.github.io/speed-network-watch](https://primahagantha.github.io/speed-network-watch/)**.

| Graphite Carbon (Dark) | Calibrated Paper (Light) |
| :---: | :---: |
| ![Speed Network Watch dark dashboard](docs/media/dashboard-dark.png) | ![Speed Network Watch light dashboard](docs/media/dashboard-light.png) |

<p align="center">
  <img src="docs/media/widget-demo.gif" alt="Floating widget resize, drag, and layout switching demo" width="520" />
</p>


---

## What Is Inside

All sections ship unlocked in both **Indonesian (`id`)** and **English (`en`)** using plain everyday language, with **Dark (Graphite Carbon)**, **Light (Calibrated Paper)**, and **System** modes verified to WCAG AA contrast (unit-tested in `theme.rs`).

| Group | Tool | What It Actually Does |
| :--- | :--- | :--- |
| **Monitor** | **Dashboard** | Live download/upload readout (`Consolas` tabular numbers), 48-slot traces, Router-vs-ISP health strip, monitored adapter summary, ping snapshot, and quota progress. |
| **Monitor** | **Adapter Config** | `Auto`, `Manual`, and `All` modes via Win32 `GetIfTable2` and `GetBestInterface`, VPN/WFP/QoS/virtual exclusion to stop double-counting, `Active only (UP)` filter, and Copy MAC. |
| **Monitor** | **Network Interface** | Compact table showing index, operational status, type, link speed (Mbps), cumulative RX/TX bytes, and MAC address across detected Windows adapters. |
| **Diagnostics** | **Speed Test** | Phased HTTP download/upload test (Cloudflare public endpoints or `SPEED_NETWORK_WATCH_SPEEDTEST_BASE_URL`) with DNS, TTFB, edge PoP, ping `min/avg/max/p95`, jitter, packet loss, dual DL/UL bufferbloat (A-F), cancel, HTTP 429 handling, and CSV export. |
| **Diagnostics** | **Test History** | Local JSON log (up to 200 completed runs), instant Clear sync, TXT and formula-safe CSV export. |
| **Diagnostics** | **Network Tools** | Native Win32 ICMP ping (`IcmpSendEcho2`, no Admin, no `cmd.exe` popup), dynamic Default Gateway target, traceroute (TTL 1-20), RFC 1035 DNS latency benchmark, Router-vs-ISP health check, and persistent outage log. |
| **Diagnostics** | **Wi-Fi & LAN** | Live WLAN AutoConfig (`wlanapi.dll`), 2.4/5/6 GHz Channel Analyzer, passive LAN device scanner (`GetIpNetTable2` + offline IEEE OUI lookup), Copy BSSID, and **SSID-only QR code** (ISO 4-module quiet zone). Explicit saved-profile password lookup lands in v0.4. |
| **Diagnostics** | **Network Info** | Local kernel snapshot: hostname, OS, primary adapter, IPv4, IPv6 (`AF_UNSPEC`), default gateway, and DNS servers with zero outbound packets, plus Copy per row and Copy All. |
| **Diagnostics** | **Active Process** | Top 30 processes by resident RAM and CPU % via `sysinfo`, plus **Active Connections** (TCP/UDP Netstat mapped to PID names, zero Admin). Explicitly discloses that Windows per-process B/s requires kernel ETW + Admin. |
| **Usage** | **Usage Stats** | Cumulative Windows adapter totals, hourly, daily, and per-connection views, 30-day estimate, decimal `KB`/`MB`/`GB` bars, and formula-safe RFC 4180 CSV export. |
| **Usage** | **Data Plan** | Monthly cap presets (`Unlimited`, `100 GB`, `250 GB`, `500 GB`, `1 TB`), billing cycle start day, and fire-once alerts (`50%`, `75%`, `90%`, `100%`). |
| **Usage** | **Stop Watch** | Elapsed timer (`HH:MM:SS.cs`) capturing real session download and upload bytes plus per-lap splits and TXT export. |
| **System** | **Activity Log** | Built-in viewer for redacted local runtime logs with level counts (`All` / `Info` / `Warning` / `Error`), Copy confirmation, and folder shortcuts to logs and crash reports. |
| **System** | **Settings** | 4-tab workbench (`Widget Mini`, `Appearance & Text`, `Behavior & Startup`, `Data & Logs`) with live widget preview, scaling (`70-150%`), click-through lock, fullscreen auto-hide, `Ctrl+Alt+W` hotkey, `500/1000/2000/5000 ms` refresh, language, and Windows startup toggle. |
| **System** | **About** | Version info, architecture notes, and **opt-in** redacted crash report review with a pre-filled GitHub Bug Report button. |

Full v0.2 / v0.3 / v0.4 tracking (including Admin-locked Windows limits like `SRUDB.dat` and ETW) lives in [`docs/spec/features-matrix.md`](docs/spec/features-matrix.md).

### Floating Always-On-Top Widget

A compact frameless (`WS_POPUP`) speed meter that stays above other windows without blocking work:
- **6 built-in shapes on v0.3** (`Two Row`, `One Row`, `Mini`, `Split Card`, `Taskbar Strip`, `Graph Card`), expanding to **14 shapes + custom JSON** in v0.4.
- **6 widget color themes**, **3 corner styles** (`Sharp`, `Rounded`, `Pill`), opacity (`60-100%`), bottom-right resize grip, **`Ctrl + Mouse Wheel`** scaling (`70-150%`), click-through mode when locked, mini CPU/RAM strip, and fullscreen auto-hide.
- **Drag anywhere** when unlocked (coordinates saved automatically), **double-click** to open Home, **right-click** for the full bilingual quick menu (shared with the system tray), and global **`Ctrl+Alt+W`** toggle hotkey.

---

## Customization

Extend Speed Network Watch with plain UTF-8 JSON files (zero plugins, zero scripts, 64 KB cap):

- **Custom widget shapes**: [`docs/customization/custom-shapes.md`](docs/customization/custom-shapes.md) · starter files in [`examples/shapes/`](examples/shapes/) (`compact-ribbon.json`, `streamer-bar.json`, `mini-vertical.json`).
- **Custom app themes**: [`docs/customization/custom-themes.md`](docs/customization/custom-themes.md) · starter files in [`examples/themes/`](examples/themes/) (`cyber-slate.json`, `matcha-light.json`, `midnight-rose.json`).
- **Interactive JSON Builder**: create, check WCAG AA contrast, and download `.json` files in your browser at [primahagantha.github.io/speed-network-watch/#builder](https://primahagantha.github.io/speed-network-watch/#builder).
- **Share with the community**: open a PR adding to `examples/` or submit via the [Submit Theme or Shape](https://github.com/primahagantha/speed-network-watch/issues/new?template=submit_theme_or_shape.yml) issue template.

---

## Measured Footprint

Measured on Windows x64 (`rustc 1.99.0`, release build with thin LTO and `codegen-units = 1`). Full breakdown in [`docs/benchmarks.md`](docs/benchmarks.md).

| Metric | Measured Value |
| :--- | :--- |
| Release executable | **27.12 MB** (`28,436,480` bytes) |
| Third-party runtime DLLs | **0** (Windows OS DLLs only; `dumpbin /dependents` verified) |
| Live WorkingSet RAM (3 s post-launch, `--no-widget`) | **71.40 MB** |
| Startup CPU (first 3 s) | **0.39 s** |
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
| VPN / WFP / virtual double-count prevention | On by default (`exclude_vpn`, `exclude_virtual`) | Often manual or missing |
| Telemetry & bandwidth sharing | None | Often analytics or proxy SDKs |
| Crash reports | Redacted locally; user opens GitHub Issue manually | Often auto-uploaded |
| Admin privileges required | No (`asInvoker`, `HKCU` autostart, per-user installer) | Sometimes required |

---

## Privacy & Crash Reporting

- **Zero silent telemetry**: No analytics, no ads, no upgrade popups, and no background uploads. Outbound traffic runs only when you trigger **Speed Test**, **ICMP Ping / Traceroute / DNS Benchmark**, or click **Open GitHub**.
- **Redacted local logs**: Daily rotating logs (max 14 files) under `<config_dir>\logs\` strip credentials, Wi-Fi QR passwords, tokens, long hex blobs, MACs, user paths, and public IPv4 addresses before writing to disk.
- **Opt-in crash reporting**: Panics write a redacted Markdown summary to `<config_dir>\crashes\` (capped at 20 files). On next launch, you choose whether to inspect it, copy it, delete it, or open a pre-filled GitHub Bug Report URL.

---

## FAQ

**Does Speed Network Watch require Administrator privileges?**
No. Core monitoring (`GetIfTable2`), Active Connections (`GetExtendedTcpTable`), local network info, Wi-Fi status (`wlanapi.dll`), LAN scanning (`GetIpNetTable2`), ICMP ping (`IcmpSendEcho2`), per-user setup, and startup (`HKCU\...\Run`) all work under a standard Windows user account.

**Why does Active Process show RAM and CPU instead of per-app network B/s (or 30-day per-app history)?**
Windows locks live per-process B/s behind kernel ETW tracing with Administrator rights, and locks `SRUDB.dat` 30-day per-app history to `SYSTEM` / Admin. Rather than inventing estimates, the app displays real CPU/RAM from `sysinfo`, live TCP/UDP sockets, and cumulative Windows adapter totals.

**Why does Windows SmartScreen warn when I run the Setup EXE?**
Pre-1.0 builds ship unsigned until SignPath Foundation Authenticode signing is configured (see [`docs/distribution.md`](docs/distribution.md)). Verify the checksum against `SHA256SUMS.txt` on official releases or build from source.

**How do I switch between Indonesian and English, or reset settings?**
Open **Settings -> Appearance & Text -> Language** (`Indonesia` / `English`). You can reset sections individually or delete `settings.json` to regenerate clean defaults. Settings save atomically with an automatic `.bak` backup.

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
| [`docs/customization/custom-shapes.md`](docs/customization/custom-shapes.md) | Custom floating widget shape JSON schema & examples |
| [`docs/customization/custom-themes.md`](docs/customization/custom-themes.md) | Custom app theme JSON schema & WCAG AA contrast tips |
| [`docs/distribution.md`](docs/distribution.md) | SignPath signing, WinGet/Scoop templates, opt-in update check design |
| [`docs/tech-stack.md`](docs/tech-stack.md) | Why GPUI Kit, `windows 0.62`, Schannel, Tokio, `sysinfo`, and `jiff` |
| [`docs/benchmarks.md`](docs/benchmarks.md) | Hot-path timings, binary size, RAM, CPU, and DLL audit |
| [`docs/spec/features-matrix.md`](docs/spec/features-matrix.md) | Honest v0.2 / v0.3 / v0.4 feature status & OS disclosures |
| [`docs/releasing.md`](docs/releasing.md) | SemVer 2.0.0, Conventional Commits, and `release-gate.json` |
| [`SECURITY.md`](SECURITY.md) | Threat model, redaction, DPAPI, and private vulnerability reporting |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | Local setup, coding rules, hooks, custom assets, and PR checklist |
| [`CHANGELOG.md`](CHANGELOG.md) | Release history and unreleased changes |

---

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option (see [LICENSE](LICENSE)). Third-party notices live in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
