<p align="center">
  <img src="assets/banner.svg" alt="Speed Network Watch: native Rust and GPUI network speed meter for Windows and Linux" width="100%" />
</p>

<h1 align="center">Speed Network Watch</h1>

<p align="center">
  <strong>Meter, no matter.</strong><br />
  Native <strong>Windows &amp; Linux</strong> network speed monitor, customizable floating widget, and diagnostics toolkit in Rust + GPUI.<br />
  Single binary. Open source, zero telemetry, zero paywalls, zero WebView2.
</p>

<p align="center">
  <a href="https://primahagantha.github.io/speed-network-watch/">Website</a> &middot;
  <a href="https://primahagantha.github.io/speed-network-watch/marketplace.html">Community Market (32)</a> &middot;
  <a href="https://primahagantha.github.io/speed-network-watch/docs.html">Technical Docs</a> &middot;
  <a href="https://primahagantha.github.io/speed-network-watch/#builder">Studio Builder</a> &middot;
  <a href="#install">Download</a>
</p>

<p align="center">
  <a href="https://github.com/primahagantha/speed-network-watch/actions/workflows/ci.yml"><img src="https://github.com/primahagantha/speed-network-watch/actions/workflows/ci.yml/badge.svg" alt="CI status" /></a>
  <a href="https://github.com/primahagantha/speed-network-watch/releases/tag/v0.7.1"><img src="https://img.shields.io/badge/release-v0.7.1-0F766E.svg" alt="Release v0.7.1" /></a>
  <a href="https://primahagantha.github.io/speed-network-watch/marketplace.html"><img src="https://img.shields.io/badge/market-32%20themes%20%26%20shapes-115E59.svg" alt="32 community themes and shapes" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-334155.svg" alt="MIT or Apache-2.0 license" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64%20%2B%20Linux%20x64-1E293B.svg" alt="Windows and Linux" />
  <img src="https://img.shields.io/badge/telemetry-none-065F46.svg" alt="Zero telemetry" />
  <img src="https://img.shields.io/badge/rust-1.85%2B-B45309.svg" alt="Rust 1.85+" />
</p>

---

Bandwidth meters often hide widget layouts behind subscriptions, ship an embedded Chromium runtime, or double-count traffic when a VPN or packet filter is active. Speed Network Watch stays native, runs without Administrator rights, keeps every tool free, and sends zero telemetry.

| Graphite Carbon (Dark) | Calibrated Paper (Light) |
| :---: | :---: |
| ![Speed Network Watch dark dashboard](docs/media/dashboard-dark.png) | ![Speed Network Watch light dashboard](docs/media/dashboard-light.png) |

<p align="center">
  <img src="docs/media/widget-demo.gif" alt="Floating widget resizing, dragging over the taskbar, and switching layouts" width="520" />
</p>

## Install

Download `v0.7.1` from [GitHub Releases](https://github.com/primahagantha/speed-network-watch/releases/tag/v0.7.1) and verify hashes with `SHA256SUMS.txt` (pre-1.0 builds ship unsigned until SignPath Foundation approval).

| Platform | Package | Notes |
| :--- | :--- | :--- |
| Windows 10/11 x64 | `SpeedNetworkWatch-Setup-0.7.1-windows-x64.exe` | Per-user NSIS installer, no Admin UAC |
| Windows 10/11 x64 | `SpeedNetworkWatch-v0.7.1-windows-x64.zip` | Portable mode (`speed-network-watch-data\` beside exe) |
| Windows 10/11 x64 | `SpeedNetworkWatch-v0.7.1-windows-x64-standalone.exe` | Single executable |
| Linux x64 | `SpeedNetworkWatch-v0.7.1-linux-x64.AppImage` | Portable desktop bundle |
| Linux x64 | `SpeedNetworkWatch-v0.7.1-linux-x64.deb` | Debian / Ubuntu package |
| Linux x64 | `SpeedNetworkWatch-v0.7.1-linux-x64.tar.gz` | Portable archive |
| Linux x64 | `speed-network-watch-linux-x64` | Single executable |

### Build from source

Requires Rust `1.85+` (stable). On Linux, install `pkg-config libssl-dev cmake clang libx11-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig1-dev libasound2-dev libgtk-3-dev zlib1g-dev`.

```powershell
git clone https://github.com/primahagantha/speed-network-watch.git
cd speed-network-watch
git config core.hooksPath .githooks

cargo test --workspace
cargo build --release -p speed-network-watch-app
.\target\release\speed-network-watch.exe --self-test
```

CLI flags: `--config-dir <PATH>`, `--minimized`, `--no-widget`, `--console`, `--self-test`, `--status-json`, `--interval-ms <MS>`, `--version`.

## Key capabilities

- **Floating widget & Studio v2:** 34 built-in shapes, 10 body silhouettes (capsule, hexagon, chamfer, ticket, arch), drag over taskbar, `Ctrl + Wheel` scaling (70 to 150%), click-through lock, fullscreen auto-hide, and freeform JSON layouts with GPU, VRAM, and raw GB RAM readouts.
- **Themes, custom icons & Community Market:** 33 built-in skins plus 32 curated entries (16 themes, 16 shapes) in the [Community Market](https://primahagantha.github.io/speed-network-watch/marketplace.html) with instant one-click apply. Includes a native Studio file picker for transparent PNG/WebP icons (`<= 64 KB`, `16x16` to `512x512` px) and sanitized inline SVG (`<= 16 KB`), plus 5 monochrome SVG icon packs.
- **Accurate NIC monitoring & quick profiles:** `Auto`, `Manual` (track Wi-Fi even while Ethernet holds the default route), and `All` modes reading `GetIfTable2` (Windows) or `/proc/net/dev` (Linux), live per-adapter `↓ / ↑` speeds, VPN/WFP/Npcap/QoS pseudo-adapter filtering, and Quick Profiles (`Gaming`, `Work`, `Battery Saver`, `Streaming`, `Minimal`).
- **20 built-in speedtest entries & diagnostics:** Auto mode, Cloudflare (DL + UL + bufferbloat A to F), 17 selectable mirrors, and custom HTTP/HTTPS URLs, plus native ICMP ping, traceroute, DNS benchmark, Active TCP/UDP Connections mapped to PIDs (no Admin), Wi-Fi 2.4/5/6 GHz channel analyzer, passive LAN scan with offline OUI vendor lookup, rich Connection Details with OS **Edit** shortcuts, and SSID-only QR export.
- **Usage, alerts, offline GeoIP & Waybar pipe:** hourly/daily totals, Download/Upload split, Data Plan burn-rate forecast & interactive threshold toggles, Stopwatch average speed summary, formula-safe RFC 4180 CSV export, threshold alerts (opt-in webhook), offline GeoIP CSV importer, 24h connection history, `--status-json` NDJSON pipe, redacted logs/collapsible crash reports, and opt-in GitHub Releases updates.
- **Bilingual UI:** every label is translated in English (`en`) and Indonesian (`id`).

See what is planned next in the competitor-based [roadmap](docs/roadmap.md) (`v0.8.0` big update: Traffic Time-Machine timeline, per-interface sparkline matrix, app-grouped connection rollup, DNS privacy/leak check, Path MTU probe, SignPath signing, and `dashboard.rs` modularization).

## Architecture

Speed Network Watch uses a strict 5-crate DAG. `core`, `services`, and `ui` enforce `#![forbid(unsafe_code)]` with zero `windows::` imports; `unsafe` is confined to `platform` and Win32 shell files with `// SAFETY:` comments enforced by CI.

```mermaid
flowchart BT
  app["speed-network-watch-app<br/>single binary, CLI, tray, runtime"]
  platform["speed-network-watch-platform<br/>Win32 FFI + Linux /proc, /sys"]
  services["speed-network-watch-services<br/>workers, atomic IO, HTTP"]
  ui["speed-network-watch-ui<br/>GPUI dashboard, widget, Studio"]
  core["speed-network-watch-core<br/>pure domain, u64 B/s"]

  app --> platform
  app --> services
  app --> ui
  app --> core
  platform --> core
  services --> core
  ui --> core
```

Full file-by-file indexing, bug postmortem (`v0.1.0` to `v0.7.1`), schemas, and custom icon rules live in the [Technical Docs portal](https://primahagantha.github.io/speed-network-watch/docs.html) and under [`docs/`](docs/architecture.md).

## Documentation index

- [Technical Docs portal (searchable)](https://primahagantha.github.io/speed-network-watch/docs.html) (architecture, bug history, file index, schemas, custom icons, Git handbook)
- [Community Market](https://primahagantha.github.io/speed-network-watch/marketplace.html) (browse & download 32 curated themes and shapes)
- [Studio Builder](https://primahagantha.github.io/speed-network-watch/#builder) (visual drag-and-drop shape & theme editor)
- [`docs/architecture.md`](docs/architecture.md) · [`docs/tech-stack.md`](docs/tech-stack.md) · [`docs/benchmarks.md`](docs/benchmarks.md) · [`docs/roadmap.md`](docs/roadmap.md)
- [`docs/customization/custom-shapes.md`](docs/customization/custom-shapes.md) · [`docs/customization/custom-themes.md`](docs/customization/custom-themes.md)
- [`docs/distribution.md`](docs/distribution.md) · [`docs/releasing.md`](docs/releasing.md) · [`docs/spec/features-matrix.md`](docs/spec/features-matrix.md)
- [`CONTRIBUTING.md`](CONTRIBUTING.md) · [`SECURITY.md`](SECURITY.md) · [`CHANGELOG.md`](CHANGELOG.md)

## Quick FAQ

- **Does it need Administrator rights?** No. NIC counters, TCP/UDP sockets, Wi-Fi status, LAN neighbor lookup, ICMP ping, per-user setup, and startup all run under a standard user account.
- **Why no live per-process bytes/sec or 30-day per-app history on Windows?** Windows restricts live per-PID byte tracing to kernel ETW (Admin) and locks `SRUDB.dat` to SYSTEM/Admin. Speed Network Watch shows real CPU/RAM via `sysinfo` and discloses the OS lock honestly.
- **Why does Windows 11 Wi-Fi Channel Analyzer show code 5?** Windows hides BSSID/channel details without Location permission. Click **Allow Location Access** inside the banner and rescan.
- **How are releases published?** Routine commits run CI only. Public releases run only when `release-gate.json` sets `"release_enabled": true`, and the gate closes right afterward.

## Contributing & license

Authored and maintained by [@primahagantha](https://github.com/primahagantha). Submit custom themes/shapes via the [Market submission form](https://github.com/primahagantha/speed-network-watch/issues/new?template=submit_theme_or_shape.yml) or open a pull request following [`CONTRIBUTING.md`](CONTRIBUTING.md). Every contributor is credited in release notes by `scripts/generate-release-notes.py`.

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option ([`LICENSE`](LICENSE)). Third-party notices live in [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md).
