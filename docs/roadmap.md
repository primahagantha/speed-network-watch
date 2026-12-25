# Competitive Landscape, SEO Strategy, and Roadmap (v0.6.0 to v1.0.0)

Last updated: 2026-12-25 (baseline: Speed Network Watch `v0.6.0`).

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

### v0.7.0: Continuous Diagnostics, Power Tools & Smarter Market (KISS Plan)

Theme: match PingPlotter, Sniffnet, NetWorx, TrafficMonitor, and GlassWire strengths with simple, non-Admin, zero-driver tools (no kernel drivers, no cloud accounts, no SNMPv3/IPFIX).

- **Offline GeoIP & Local IP Blocklist CSV (Sniffnet-inspired):** display inline country codes from imported local GeoIP CSV inside Active Connections, plus an optional local IP/CIDR blocklist CSV to flag suspicious remote endpoints (zero packet capture).
- **Continuous Hop-by-Hop Traceroute Loop & ISP Report (PingPlotter-inspired):** periodically re-run ICMP TTL `1..20`, track min/avg/max/loss + sparkline per hop over time, and export ISP-ready CSV/Markdown reliability reports.
- **Full AlertEvaluator & Opt-in Scheduled Ping (NetWorx-inspired):** feed `ping_ms`, `packet_loss_pct`, `ram_pct`, and `gpu_pct` into the existing `AlertEvaluator` alongside `download_bps`, plus optional low-data background ping/speed checks.
- **Multi-Monitor Widget Anchors Wiring (TrafficMonitor-inspired):** connect existing `MultiMonitorAnchors` topology keys directly inside `app/src/win32.rs` so unplugging external monitors never strands the widget off-screen.
- **Firewall Rule Export Helper (GlassWire-inspired, copy-only, no Admin):** generate reviewable Windows Firewall (`New-NetFirewallRule`) or Linux `nftables`/`ufw` commands for any remote IP/process shown in Active Connections. Speed Network Watch itself stays non-elevated.
- **Wi-Fi Roaming & Signal History Log:** track BSSID transitions, link-speed drops, and RSSI fluctuations over hours to spot dead zones and mesh handoff bugs.
- **Studio v3 & Community Market v2 (staged carefully under KISS):** snap-to-element smart guides, copy/paste element JSON, one-click contrast repair, author pages, icon-pack category, and automated CI checks on `community/catalog.json` PRs.
- **In-App Crash & Log Wizard:** guided 3-step plain-language report builder with `"Tidak tahu / Not sure"` defaults, automatic environment summary, and one-click redacted preview before opening GitHub.
- **Native Markdown Release Notes (already landed on `master` ahead of v0.7.0):** pure-GPUI Markdown renderer in the About update card (`headings`, `pipe tables`, `blockquotes`, `bullets`, `bold`, `code`, repo-scoped links).

### v0.8.0: Trust, Distribution & Enterprise-Friendly Portability

Theme: eliminate install friction across Windows and Linux package ecosystems.

- **SignPath Foundation Authenticode Signing:** remove Windows SmartScreen unknown-publisher warnings on installer and standalone executables.
- **WinGet & Scoop Publishing:** activate and auto-bump manifests in `packaging/` after signed builds ship.
- **Linux Flatpak, AUR, & Nix Flake Packaging:** complement `.deb`, `AppImage`, and `.tar.gz` with reproducible community package recipes.
- **Reproducible Release Builds & SBOM:** attach CycloneDX/SPDX SBOM alongside `SHA256SUMS.txt` and `cargo-deny` report on every gated release.
- **Expanded Localization & RTL Checks:** keep `id` and `en` 100% synced and open contributor translation tables for community languages (`ja`, `es`, `de`, `pt-BR`).
- **Accessibility & High-Contrast Mode:** Windows High Contrast / Linux forced-colors integration, full keyboard widget nudge (`Ctrl+Alt+Arrows`), and screen-reader labels on dashboard controls.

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
