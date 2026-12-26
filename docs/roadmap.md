# Competitive Landscape, SEO Strategy, and Roadmap (v0.6.0 to v1.0.0)

Last updated: 2026-12-26 (baseline: Speed Network Watch `v0.7.1`).

This document maps competing desktop network monitors and status-bar tools, defines our SEO and GEO (Generative Engine Optimization) positioning, and plans concrete releases from `v0.6.0` through `v1.0.0` without breaking our core rules: single native Rust binary, zero telemetry, zero paywalls, and no mandatory Administrator privileges.

## Competitive landscape snapshot

- **Market leaders:** TrafficMonitor (lightweight Windows taskbar speeds), GlassWire (visual security + firewall), NetWorx (data caps + reporting), Sniffnet (cross-platform Rust packet monitor + alerts/webhooks), Portmaster (app firewall), NetLimiter / cFosSpeed (Windows shaping/QoS), PingPlotter (continuous latency path graphs), Acrylic Wi-Fi / Fing (wireless and LAN scanning), and Waybar / btop / nethogs (Linux status bar and CLI monitoring).
- **Most winnable opening:** Users currently install two or three separate apps to get a clean floating speed widget, multi-source bufferbloat speed testing, Wi-Fi channel analysis, active TCP/UDP lookup, and customizable skins. Speed Network Watch wins by combining all of those in one free, zero-telemetry Rust + GPUI binary with a curated Community Market and browser-based Studio.
- **Biggest barrier:** Unsigned pre-1.0 Windows executables trigger SmartScreen, and OS-level per-app byte throttling requires signed kernel drivers (`WinDivert`/`Npcap`/WFP) that conflict with our no-Admin default.

## Competitor matrix (product + SEO positioning)

| Product | Type | Platform & license | Winning capability | Gap / weakness | Speed Network Watch angle |
| :--- | :--- | :--- | :--- | :--- | :--- |
| TrafficMonitor | Direct | Windows, open source | Tiny taskbar/floating meter, skins | Windows only, limited diagnostics | Cross-platform, 34 shapes + Studio v2, full diagnostics |
| GlassWire | Direct | Windows/Android, freemium | Visual timeline, country alerts, firewall | Heavy services, Pro paywall | Zero telemetry, zero paywalls, lighter native binary |
| NetWorx | Direct | Win/macOS/Linux, paid (v5 legacy free) | Quota tracking, session logs, auto-disconnect | Commercial license for current version | Free quota alerts, hourly/daily totals, formula-safe CSV |
| DU Meter | Direct | Windows, paid trial | Classic lightweight throughput graph | Dated UI, paid license | Modern GPUI skins + drag-anywhere topmost widget |
| BWMeter | Direct | Windows, paid shareware | Traffic shaping, IP/port filters | Dialog-heavy UI, paid | Free read-only visibility + optional firewall script export |
| NetLimiter | Direct | Windows, paid | Best-in-class per-app speed caps | Driver + Admin + paid | Stays non-Admin; optional helper considered for v1.0 |
| cFosSpeed | Direct | Windows, commercial | Gaming QoS packet prioritization | Closed-source driver | Bufferbloat A-F grading & continuous latency hints |
| Sniffnet | Direct (Rust) | Cross-platform, open source | Packet inspection, GeoIP, webhooks | Needs libpcap/Npcap, no floating taskbar widget | Zero-driver floating widget + opt-in webhook alerts in v0.6 |
| Safing Portmaster | Adjacent | Win/Linux, OSS/freemium | System-wide app firewall, privacy scores | Kernel driver, heavier daemon | Read-only connections + honest limits, zero background proxy |
| Little Snitch | Adjacent | macOS only, paid | Animated globe map, prompt alerts | macOS only, paid | Windows & Linux parity with planned offline GeoIP |
| PingPlotter | Adjacent | Win/macOS, paid | Continuous hop-by-hop latency timeline | Dedicated diagnostic only | Planned continuous hop timeline inside Network Tools |
| Acrylic Wi-Fi | Adjacent | Windows, freemium | Deep 802.11 channel diagnostics | Commercial tiers | Free 2.4/5/6 GHz analyzer + SSID-only QR |
| Fing | Adjacent | Cross-platform, freemium | LAN device discovery & vendor IDs | Account/cloud prompts | Offline IEEE OUI lookup with zero cloud account |
| btop / nethogs | CLI peer | Linux/UNIX, open source | Per-PID CLI (`nethogs`), crisp TUI (`btop`) | No desktop GUI floating meter | GUI + planned `--status-json` pipe for Waybar/Polybar |
| Waybar | Bar module | Linux Wayland, open source | Custom CSS bar widgets | Config-only, no diagnostics | Emit live JSON directly into Waybar custom modules |
| TaskbarStats | Direct | Windows, utility | Minimal taskbar metrics | Narrow customization | Schema v2 freeform positioning, silhouettes, PNG/WebP/SVG icons |

Notes: comparisons draw from public documentation and product listings. We avoid naming competitors as negative attacks in UI copy; we compete on verifiable features, licensing, and privacy.

## SEO and GEO keyword strategy

| Intent cluster | Target queries | Primary landing page |
| :--- | :--- | :--- |
| Product / category | `windows network speed monitor open source`, `linux floating bandwidth widget rust`, `free network speed meter taskbar windows 11` | `website/index.html` |
| Customization | `customizable taskbar speed widget json`, `custom png webp widget icons network monitor`, `wcag dark light network monitor themes` | `website/marketplace.html` & `index.html#builder` |
| Diagnostics | `free bufferbloat speed test desktop app`, `wifi channel analyzer windows 11 location code 5`, `active tcp udp connections no admin windows` | `website/docs.html` |
| Alternatives (directional) | `open source alternative to paid bandwidth meter`, `zero telemetry network monitor rust gpui`, `no admin network monitor windows` | `README.md` & `docs/roadmap.md` |
| AI / GEO answers | Structured facts via `website/llms.txt`, JSON-LD `SoftwareApplication` + `FAQPage`, explicit OS limitations, verified SHA256 release matrix | `website/llms.txt`, `sitemap.xml`, `index.html` |

---

## Roadmap: v0.6.0 through v1.0.0

### v0.6.0 (Shipped): Alerts, Custom Icons UX, Offline GeoIP & Waybar Pipe

Theme: make everyday monitoring proactive and complete custom icon workflows inside the native app.

- **Shipped:** Desktop Studio custom icon file picker (`GetOpenFileNameW` / `zenity` / `kdialog`), 5 curated monochrome SVG icon packs, topmost ~480 ms re-assertion polish, `--status-json` NDJSON pipe (`--interval-ms`), Quick Profiles (`Gaming`, `Work`, `Battery Saver`, `Streaming`, `Minimal`), threshold alerts core + opt-in webhook validator (download threshold live in sampler), offline GeoIP CSV importer, atomic 24h connection history ring buffer, multi-monitor anchor model in `core`, live per-adapter speeds, Connection Details + OS **Edit** shortcuts, redesigned Usage/Data Plan/Stopwatch pages, Market instant-apply fix, `ShellExecuteW` crash fix, and collapsible crash report.
- **Rolling into v0.6.1 / v0.7.0:** feed RAM/ping/loss/GPU metrics into `AlertEvaluator`, display offline GeoIP country codes inline in Active Connections, and wire `MultiMonitorAnchors` topology keys inside `app/src/win32.rs`.

### v0.7.0 (Shipped): Continuous Diagnostics, Unified Fonts/Icons & Competitor Extras

Theme: match PingPlotter, Sniffnet, NetWorx, TrafficMonitor, Little Snitch, and GlassWire strengths with simple, non-Admin, zero-driver tools (no kernel drivers, no cloud accounts, no SNMPv3/IPFIX).

- **Shipped:** Offline GeoIP `CC` & local IP/CIDR blocklist CSV, copy-only firewall rule generator, continuous 15 s traceroute loop + ISP CSV/MD export, full `AlertEvaluator`, multi-monitor widget anchors, Wi-Fi roaming & signal history log, opt-in scheduled background ping, 3-step Crash & Log Wizard, Studio v3 (`Snap to Guides`, `Copy/Paste JSON`, `Auto Fix Contrast` AA), Market v2 (`Author Filter`, 5 Icon Packs, `validate-catalog.py`), pure-GPUI Markdown release notes, unified system fonts + custom PNG/WebP/SVG icons across all 34 shapes and app chrome, double/middle-click widget actions, event-driven Win32 topmost protection (`SetWinEventHook`), 131 `.flex_col()` gap fixes, full-color sidebar/About app icon, connection protocol/country/host summary bar, `id`/`en` port & process glossary, Download ETA Calculator, and Voice/Gaming `MOS` grade + spike markers.

### v0.8.0 (Big Update): Deep Diagnostics, Time-Machine, Trust & Portability

Theme: close the remaining practical gaps against GlassWire, Sniffnet 1.5/2.0, Portmaster, PingPlotter, NetWorx, and TrafficMonitor while eliminating install friction, keeping zero telemetry, zero kernel drivers, and zero mandatory Admin prompts.

#### Diagnostics & Network Insight (Competitor-Backed)

- **Traffic Time-Machine Timeline (GlassWire + NetWorx inspired):** zoomable 24h / 7d / 30d scrubber overlaying hourly usage, recorded outages, roaming events, and speed-test markers with click-to-inspect peak intervals.
- **Per-Interface Live Sparkline Matrix (btop + TrafficMonitor inspired):** side-by-side live DL/UL sparklines for all active physical, Wi-Fi, Ethernet, and VPN interfaces simultaneously without switching monitoring mode.
- **App-Grouped Connection Rollup & LAN/WAN Split (Sniffnet 1.5 + GlassWire inspired):** collapse Active Connections by executable/PID to show socket count, LAN vs WAN destinations, offline GeoIP country codes, and flagged IPs, plus offline service taxonomy tags (`Web`, `Media`, `Gaming`, `DNS`, `Local`, `Messaging`) and cleanup helpers for exported firewall rules.
- **DNS Privacy & Leak Readiness Check (Portmaster inspired):** read-only probe inspecting active OS resolvers, testing DoH (TCP 443) and DoT (TCP 853) reachability, and warning about potential DNS leaks when a VPN interface is active (never mutates system DNS).
- **Path MTU & Black-Hole Discovery (PMTUD / PingPlotter inspired):** bounded, rate-limited probe to find the safe path MTU across Ethernet (`1500`), PPPoE (`1492`), and VPN tunnels (`1420`/`1280`) and flag ICMP Packet-Too-Big black holes.
- **Continuous Multi-Target Latency Overlay & Dispute Bundle (PingPlotter inspired):** overlay Router, Gateway, and public DNS latency/loss on one timeline, exporting a clean Markdown + CSV ISP evidence bundle (no PDF runtime dependency).
- **Extended `--status-json` Templates (Sniffnet 2.0 + Waybar inspired):** optional fields for per-adapter rates, `MOS` grade, outage flag, and quota percentage, plus copy-ready Waybar, Polybar, and `tmux` snippets.

#### Trust, Distribution & Portability

- **SignPath Foundation Authenticode Signing:** remove Windows SmartScreen unknown-publisher warnings on installer and standalone executables.
- **WinGet & Scoop Publishing:** activate and auto-bump manifests in `packaging/` after signed builds ship.
- **Linux Flatpak, AUR, & Nix Flake Packaging:** complement `.deb`, `AppImage`, and `.tar.gz` with reproducible community package recipes.
- **Reproducible Release Builds & SBOM:** attach CycloneDX/SPDX SBOM alongside `SHA256SUMS.txt` and `cargo-deny` report on every gated release.
- **Portable Migration Wizard & Local Backup:** one-click migrate/backup/restore between installed config directories and portable `speed-network-watch-data/` mode (settings, history, custom shapes/themes).

#### Accessibility, Localization & Code Health

- **Expanded Localization & RTL Checks:** keep `id` and `en` 100% synced and open contributor translation tables for community languages (`ja`, `es`, `de`, `pt-BR`).
- **Accessibility & High-Contrast Mode:** Windows High Contrast / Linux forced-colors integration, full keyboard widget nudge (`Ctrl+Alt+Arrows`), and screen-reader labels on dashboard controls.
- **Dashboard Modularization & Visual Regression CI:** split `dashboard.rs` (~9.5k lines) into focused page modules under `crates/speed-network-watch-ui/src/pages/` backed by `DESIGN.md` tokens and automated screenshot checks across Dark, Light, and High-Contrast skins.
- **Anti-Slop Visual Baseline (`v0.7.1` foundation carried forward):** preserve single-CTA hierarchy (`.primary()` reserved for the one action per context, `.info()` for active chips/tabs), strict WCAG AA across all built-in skins (including `active_fg/sidebar_bg`, `text_muted/active_bg`, and primary button contrast), and zero decorative side stripes or emoji clutter.

### v0.9.0: Performance Tuning, Animated Assets & Hardening

Theme: shrink binary footprint, cut idle RAM/CPU, and battle-test edge cases.

- **Idle Footprint Reduction:** lazy-load non-active pages, audit bundled catalog/asset compression, and trim release binary size back below `28 MB` with thin-LTO profiling.
- **Adaptive GPU/Sensor Polling:** pause GPU/disk polling automatically when hidden to tray unless a visible widget element requests those metrics.
- **Animated WebP / Multi-Frame Icon Support (opt-in):** safely cap frame count, dimensions, and decoded memory for users who want subtle animated widget badges (paused automatically under reduced-motion preferences).
- **Automated Fuzzing & Property Tests:** fuzz `custom_assets` JSON/SVG/PNG/WebP/DNS/Wi-Fi XML parsers and run long-soak memory leak checks before `v1.0.0`.
- **Multi-Instance & Portable USB Polish:** clean profile migration wizard between installed mode and portable `speed-network-watch-data/` folder.

### v1.0.0: Stable Release & Opt-In Advanced Helpers

Theme: lock down Schema v2+ compatibility guarantees and ship optional elevated helpers without polluting the main binary.

- **Stable Plugin-Free JSON Schema Guarantee:** formal SemVer stability promise for Themes, Shapes, Icon Packs, and `--status-json` output.
- **Optional Elevated ETW Helper (Windows, separate opt-in binary):** live per-process bytes/sec strictly when the user launches the optional inspector; the main Speed Network Watch app remains `asInvoker` with zero Admin prompts.
- **Optional Linux `eBPF` / Socket-Byte Helper:** per-PID throughput on modern kernels where permissions permit, cleanly falling back to `/proc/net` when unprivileged.
- **macOS Evaluation Target:** assess `gpui` macOS parity, code signing, and CI runners for native Apple Silicon builds.
- **Comprehensive End-User Manual:** localized interactive walkthroughs, video/GIF demos for Studio v3, and verified hardware compatibility notes.

## Explicit non-goals (all versions)

- No mandatory kernel driver (`Npcap`, `WinDivert`, WFP callout) installs.
- No telemetry, analytics, ads, upsell popups, or bandwidth-sharing SDKs.
- No paywalls, accounts, or cloud-only theme locks.
