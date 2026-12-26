# Changelog

All notable changes to **Speed Network Watch** will be documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html).

---

## [Unreleased]

## [0.7.1] - 2026-12-26

> **"Meter, no matter."** Anti-slop, Impeccable, and HCI audit release across all dashboard views, all 32 built-in app skins, and all 33 built-in widget shapes: stricter WCAG AA contrast enforcement, single-CTA button hierarchy, clean Settings tab placement, consistent bit-unit formatting, and rebuilt widget layouts with zero clipping or ellipsis truncation.

### Download

| Platform | Download | Signing / Notes |
| :--- | :--- | :--- |
| Windows x64 - Installer | [Setup EXE](https://github.com/primahagantha/speed-network-watch/releases/download/v0.7.1/SpeedNetworkWatch-Setup-0.7.1-windows-x64.exe) | Unsigned: SmartScreen may warn, choose **More info -> Run anyway** |
| Windows x64 - Portable | [ZIP](https://github.com/primahagantha/speed-network-watch/releases/download/v0.7.1/SpeedNetworkWatch-v0.7.1-windows-x64.zip) | Unsigned, no install, no Admin |
| Windows x64 - Standalone | [EXE](https://github.com/primahagantha/speed-network-watch/releases/download/v0.7.1/SpeedNetworkWatch-v0.7.1-windows-x64-standalone.exe) | Unsigned, single binary |
| Linux x64 - AppImage | [AppImage](https://github.com/primahagantha/speed-network-watch/releases/download/v0.7.1/SpeedNetworkWatch-v0.7.1-linux-x64.AppImage) | Not code-signed |
| Linux x64 - Debian/Ubuntu | [deb](https://github.com/primahagantha/speed-network-watch/releases/download/v0.7.1/SpeedNetworkWatch-v0.7.1-linux-x64.deb) | Not code-signed |
| Linux x64 - Portable | [tar.gz](https://github.com/primahagantha/speed-network-watch/releases/download/v0.7.1/SpeedNetworkWatch-v0.7.1-linux-x64.tar.gz) | Extract and run |
| Linux x64 - Standalone | [binary](https://github.com/primahagantha/speed-network-watch/releases/download/v0.7.1/speed-network-watch-linux-x64) | Single executable |
| Integrity | [SHA256SUMS.txt](https://github.com/primahagantha/speed-network-watch/releases/download/v0.7.1/SHA256SUMS.txt) | Verify checksums before running unsigned builds |

### Fixed
- **Strict WCAG AA contrast across all 32 built-in skins + custom default (`ui/theme`, `ui/lib`, `core/custom_assets`)**: fixed `active_fg`/`sidebar_bg` and `text_muted`/`active_bg` failures on light skins (`OneLight`, `SakuraBloom`, `GruvboxLight`, `CatppuccinLatte`, `RosePineDawn`) plus `Kanagawa`/`OneDark`, lifted faint card borders (`Graphite`, `AyuDark`, `MaterialPalenight`, `Custom`), softened harsh neon/retro glare (`CyberpunkNeon`, `Synthwave`, `MatrixTerminal`), widened DL/UL hue separation (`AmberTerminal`, `ObsidianGold`, `CopperForge`, `CyberEmerald`, `Nebula`, `Sunset`, `SakuraBloom`), switched `sync_theme_tokens` primary foreground selection to exact contrast comparison, and expanded `all_builtin_skins_pass_wcag_aa`.
- **Single-CTA visual hierarchy & misplaced cards (`ui/dashboard`, `ui/panels_v07`, `ui/studio`, `ui/community`)**: moved 62 mutually exclusive tab/chip buttons from competing `.primary()` to calm tinted `.info()` with `aria_selected(true)`, moved `render_font_icon_actions_card` to Settings Tab 2, moved `render_scheduled_ping_card` to Settings Tab 3, moved `render_quality_and_spike_strip` out of `About` into `Network Tools`, split the crowded Alerts row into 3 labelled groups, fixed stale `"13 Skins"`/`"14 Shapes"` labels, removed decorative left-edge borders and emoji/sparkle glyphs, and flattened the nested icon-pack box in Community.
- **Consistent units, Home clarity, and sidebar visibility (`core/units`, `ui/dashboard`, `ui/components`)**: kept `SpeedUnit::Auto` inside the decimal bit family (`Kbps`/`Mbps`/`Gbps`) with zero raw `B/s` jumps, tightened sidebar row spacing so `About` stays visible at 1280x820, assigned unique sidebar glyphs, moved the `Usage & Quota` progress bar below `Month / limit`, removed the tiny misleading dot below 0.5%, added `↓ / ↑` labels to `Today`, and replaced bare `-` placeholders with plain-language states.
- **33 built-in widget shapes polish (`ui/widget`, `ui/widget_shapes`, `core/settings`)**: replaced hex-integer `> 0x808080` checks with perceptual `relative_luminance`, fixed `speed_pair` custom upload icon display, eliminated overlap in `SpeedometerArc` (removed colliding needle canvas), eliminated ellipsis truncation in `DockShelf` and `TelemetryDeck`, added units to `VerticalBars`/`MatrixGrid`/`MinimalHairline`/`RetroTerminal`/`GpuMonitorBar`, aligned `BarMeter` to shared `combined_peak`, dropped sci-fi copy (`LIVE LINK`, `GPU TELEMETRY`, `THROUGHPUT WAVEFORM`), fixed `CornerRibbon` contrast/inset, and normalized `TelemetryDeck` `GiB` memory with `↓`/`↑` speed cues.

### Docs
- Expanded `docs/roadmap.md` for the `v0.8.0` big update using 2025/2026 competitor analysis (Time-Machine timeline, per-interface live sparkline matrix, app-grouped connection rollup, DNS privacy/leak check, Path MTU discovery, multi-target latency overlay, portable migration wizard, and modular `dashboard.rs` split).

## [0.7.0] - 2026-12-25

> **"Meter, no matter."** This release completes the v0.7.0 KISS diagnostics wave, unifies custom fonts and PNG/WebP/SVG icons across all 34 widget shapes and app chrome, adds event-driven Win32 topmost z-order protection, fixes 131 missing flex-column spacing rules, and adds six competitor-inspired everyday tools with zero drivers and zero Admin.

### Download

| Platform | Download | Signing / Notes |
| :--- | :--- | :--- |
| Windows x64 - Installer | [Setup EXE](https://github.com/primahagantha/speed-network-watch/releases/download/v0.7.0/SpeedNetworkWatch-Setup-0.7.0-windows-x64.exe) | Unsigned: SmartScreen may warn, choose **More info -> Run anyway** |
| Windows x64 - Portable | [ZIP](https://github.com/primahagantha/speed-network-watch/releases/download/v0.7.0/SpeedNetworkWatch-v0.7.0-windows-x64.zip) | Unsigned, no install, no Admin |
| Windows x64 - Standalone | [EXE](https://github.com/primahagantha/speed-network-watch/releases/download/v0.7.0/SpeedNetworkWatch-v0.7.0-windows-x64-standalone.exe) | Unsigned, single binary |
| Linux x64 - AppImage | [AppImage](https://github.com/primahagantha/speed-network-watch/releases/download/v0.7.0/SpeedNetworkWatch-v0.7.0-linux-x64.AppImage) | Not code-signed |
| Linux x64 - Debian/Ubuntu | [deb](https://github.com/primahagantha/speed-network-watch/releases/download/v0.7.0/SpeedNetworkWatch-v0.7.0-linux-x64.deb) | Not code-signed |
| Linux x64 - Portable | [tar.gz](https://github.com/primahagantha/speed-network-watch/releases/download/v0.7.0/SpeedNetworkWatch-v0.7.0-linux-x64.tar.gz) | Extract and run |
| Linux x64 - Standalone | [binary](https://github.com/primahagantha/speed-network-watch/releases/download/v0.7.0/speed-network-watch-linux-x64) | Single executable |
| Integrity | [SHA256SUMS.txt](https://github.com/primahagantha/speed-network-watch/releases/download/v0.7.0/SHA256SUMS.txt) | Verify checksums before running unsigned builds |

### Highlights
- **Event-Driven Topmost Widget (Windows)**: `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` + 120 ms follow-up timer + `SWP_ASYNCWINDOWPOS` + `WS_EX_TOOLWINDOW` keeps the widget cleanly above newly opened apps and the taskbar without stealing focus or flickering.
- **Unified Fonts & Custom Icons (All 34 Shapes & App Chrome)**: choose UI and numeric/mono system font presets, weight (`W400-W800`), padding (`4-16 px`), 5 icon packs, custom PNG/WebP/SVG icons for download/upload/logo, and customizable double-click / middle-click widget actions.
- **KISS Diagnostics Suite**: offline GeoIP `CC` + local IP/CIDR blocklist CSV, copy-only firewall rule commands (`New-NetFirewallRule` / `ufw`), continuous 15 s traceroute loop + ISP CSV/Markdown report, Wi-Fi roaming & RSSI drop history, opt-in scheduled background ping, and full `AlertEvaluator` wiring.
- **Competitor-Inspired Extras (`core/v07_extras`, `ui/panels_v07`)**: TCP/UDP/IPv4/IPv6 + Top Countries/Hosts summary bar, plain-language `id`/`en` port & process glossary, Download ETA Calculator (`1-100 GB`) & billing cycle countdown, Voice/Gaming `MOS` grade (`A-F`) + bandwidth spike detector, and guided 3-step Crash & Log Wizard.
- **Spacing, Brand Logo & Update Markdown Polish**: fixed 131 missing `.flex()` calls on `.flex_col()` containers, added bottom-right resize grip clearance, replaced placeholder sidebar/About logos with the official full-color app icon (`assets/icon.png`), and added pure-GPUI Markdown rendering for update release notes.

### Added
- `core/v07`, `ui/dashboard`, `app/runtime` - offline IP/CIDR blocklist CSV matching, copy-only firewall block rule generator (zero Admin), continuous traceroute ring buffer + CSV/Markdown ISP report export, full `AlertEvaluator` (`download_bps`, `ram_pct`, `gpu_pct`, `ping_ms`, `packet_loss_pct`), and `MultiMonitorAnchors` topology wiring (`win32::monitor_topology_key`).
- `core/v07_extras`, `ui/panels_v07` - system font presets (`UI_FONT_PRESETS`, `NUMERIC_FONT_PRESETS`), bilingual port/process glossary, connection protocol/country/host summary bar, `MOS` Voice/Gaming grade (`A-F`), bandwidth spike detector, Download ETA Calculator, Wi-Fi roaming log, opt-in scheduled ping, and 3-step Crash & Log Wizard (`Not sure` default).
- `ui/markdown` - pure-GPUI Markdown renderer in the About update card supporting headings, pipe tables, blockquotes, bullets, bold text, inline code, and repo-scoped links.
- `ui/community`, `ui/studio`, `scripts/validate-catalog.py` - Market v2 author filter strip, built-in 5-icon-pack strip, CI parity/schema validator on `community/catalog.json` vs `website/catalog.json`, Studio v3 `Copy/Paste Element JSON`, 1-click `Auto Fix Contrast` AA, and `Snap to Guides`.

### Fixed
- **Floating widget buried behind new apps or taskbar** - added event-driven `EVENT_SYSTEM_FOREGROUND` hook in `tray.rs`, preserved `HWND_TOPMOST` during drag/resize/region/click-through updates, removed false-positive `QUNS_BUSY` fullscreen hiding, ignored maximized/shell Win11 windows, and switched restores to `SW_SHOWNOACTIVATE`.
- **131 `.flex_col()` containers collapsed `gap_*` to `0 px`** - added explicit `.flex()` across `community.rs`, `components.rs`, `dashboard.rs`, `studio.rs`, and `widget.rs`, plus resize grip clearance next to `RAM %`.
- **Sidebar & About brand icon showed placeholder / invisible SVG** - replaced the orange `"↕"` box in the sidebar, About hero, and `brand_logo_any` fallback with full-color `assets/icon.png` (honoring custom user/theme logos when set).

## [0.6.0] - 2026-12-25

> **"Meter, no matter."** This release hardens desktop stability, finishes the first proactive monitoring wave, adds native custom icon pickers and 5 built-in icon packs, upgrades Connection Details and Usage/Data Plan/Stopwatch, and polishes the web portal with Modern Web Guidance.

### Download

| Platform | Download | Signing / Notes |
| :--- | :--- | :--- |
| Windows x64 - Installer | [Setup EXE](https://github.com/primahagantha/speed-network-watch/releases/download/v0.6.0/SpeedNetworkWatch-Setup-0.6.0-windows-x64.exe) | Unsigned: SmartScreen may warn, choose **More info -> Run anyway** |
| Windows x64 - Portable | [ZIP](https://github.com/primahagantha/speed-network-watch/releases/download/v0.6.0/SpeedNetworkWatch-v0.6.0-windows-x64.zip) | Unsigned, no install, no Admin |
| Windows x64 - Standalone | [EXE](https://github.com/primahagantha/speed-network-watch/releases/download/v0.6.0/SpeedNetworkWatch-v0.6.0-windows-x64-standalone.exe) | Unsigned, single binary |
| Linux x64 - AppImage | [AppImage](https://github.com/primahagantha/speed-network-watch/releases/download/v0.6.0/SpeedNetworkWatch-v0.6.0-linux-x64.AppImage) | Not code-signed |
| Linux x64 - Debian/Ubuntu | [deb](https://github.com/primahagantha/speed-network-watch/releases/download/v0.6.0/SpeedNetworkWatch-v0.6.0-linux-x64.deb) | Not code-signed |
| Linux x64 - Portable | [tar.gz](https://github.com/primahagantha/speed-network-watch/releases/download/v0.6.0/SpeedNetworkWatch-v0.6.0-linux-x64.tar.gz) | Extract and run |
| Linux x64 - Standalone | [binary](https://github.com/primahagantha/speed-network-watch/releases/download/v0.6.0/speed-network-watch-linux-x64) | Single executable |
| Integrity | [SHA256SUMS.txt](https://github.com/primahagantha/speed-network-watch/releases/download/v0.6.0/SHA256SUMS.txt) | Verify checksums before running unsigned builds |

### Highlights
- **Native Custom Icon Picker & 5 SVG Icon Packs** (`Arrows`, `Chevrons`, `Minimal`, `Signal`, `Telemetry`) directly inside Studio, with strict PNG/WebP/SVG validation.
- **`--status-json` Output Pipe** (`--interval-ms 250..=10000`) for Waybar, Polybar, tmux, Rainmeter, and custom scripts.
- **Monitor Wi-Fi while Ethernet is active** with live per-adapter `↓ / ↑` speeds side by side in Connections.
- **Richer Connection Details + Edit button** (adapter type, hardware, link speed, MTU, MAC, IPv4 prefix, DHCP, DNS suffix + safe OS Settings shortcuts).
- **Upgraded Data Usage, Data Plan & Stopwatch** plus cleaner **About** page with collapsible crash report (**Show More / Show Less**).
- **Core v0.6.0 toolkit:** Quick Profiles (`Gaming`, `Work`, `Battery Saver`, `Streaming`, `Minimal`), threshold alerts + opt-in webhook validator, offline GeoIP CSV importer, 24h connection history ring buffer, and multi-monitor anchor model.

### Added
- `platform/file_dialog`, `core/custom_assets`, `ui/studio` - native OS icon picker (`GetOpenFileNameW` on Windows, `zenity`/`kdialog` fallback on Linux) for PNG/WebP (`<= 64 KB`, `16x16..=512x512 px`) and sanitized SVG (`<= 16 KB`), plus 5 curated monochrome SVG icon packs.
- `app/cli`, `app/runtime` - `--status-json` and `--interval-ms` streaming newline-delimited JSON status ticks to stdout (exits cleanly on broken pipe).
- `core/v06`, `app/runtime`, `ui/dashboard` - Quick Profiles switcher, `AlertConfig`/`AlertEvaluator` with cooldown and credential-free webhook URL check (off by default, download threshold active in sampler), offline IPv4 GeoIP CSV loader (`GeoIpTable`), atomic 24h `ConnectionHistory` ring buffer (`history/connection-history.json` + `.bak`), and `MultiMonitorAnchors` persistence model.
- `platform/network_info`, `ui/dashboard` - Connection Details now surfaces adapter type, hardware description, link speed, MTU, MAC address, IPv4 prefix length, DHCP status/server, and DNS suffix, with an **Edit** panel launching OS adapter settings (`ncpa.cpl`, Network Status, Wi-Fi, Ethernet) off the UI thread.
- `ui/dashboard` - Data Usage gains Peak Day and Download/Upload split bar; Data Plan gains Remaining Quota, Safe Daily Budget, 30-day Projection, and interactive alert threshold toggles; Stopwatch gains live average download/upload speeds, combined total, and **Copy Summary**.
- `website/` - Modern Web Guidance upgrades (`<dialog closedby="any">`, `@view-transition`, `content-visibility: auto`, `scrollbar-color`, `IntersectionObserver` scrollspy, Market Preview modal & Favorites) plus SEO/GEO files (`robots.txt`, `sitemap.xml`, `manifest.webmanifest`, `llms.txt`).

### Changed
- `core/i18n`, `ui/dashboard`, `README.md` - adopted the **"Meter, no matter."** tagline across app chrome, docs, and README; tightened `render_about` with calmer spacing, fewer nested boxes, and a concise **Why This Exists** section.
- `core/selection`, `app/runtime`, `ui/dashboard` - explicit `Manual` adapter picks now track any live non-loopback interface (e.g., Wi-Fi while Ethernet holds the default route, or a chosen VPN/virtual adapter), and Connections shows live `rx_bps`/`tx_bps` per adapter.
- `app/main`, `app/win32` - periodic `HWND_TOPMOST` re-assertion tightened to ~480 ms without stealing focus (paused during drag, resize, or fullscreen) and Settings toggle clarified as **Keep above taskbar (allow taskbar overlap)**.
- `.github/ISSUE_TEMPLATE/`, `app/crash` - simplified bilingual issue templates and crash card guidance with **"Tidak tahu / Not sure"** choices.

### Fixed
- **Crash on clicking external links / folders (`RefCell already borrowed`)** - moved `open_folder`, `open_github_url`, `open_location_settings`, `OpenAuthorProfile`, and `OpenWebsiteUrl` onto background worker threads in `runtime.rs` so `ShellExecuteW` never pumps a nested Win32 message loop inside GPUI's `RefCell<App>` borrow.
- **Community Market Install did not visibly apply theme/shape** - `apply_market_asset` now updates in-memory `self.settings` and emits `RuntimeEvent::MarketAssetApplied`, which immediately calls `apply_skin` for themes or `Win32Op::ResizeAndRegion` for shapes in `main.rs`.
- **Duplicate "About" entry in sidebar** - assigned distinct `StrKey::NavStudio` (`Studio`) and `StrKey::NavCommunity` (`Community & Market`) labels instead of falling through to `StrKey::NavAbout`.
- **Win11 24H2 Wi-Fi Channel Analyzer code 5 honesty** - stopped discarding `WlanGetAvailableNetworkList` error codes; shows SSID/signal when available and accurately reports when Windows blocks both SSID and BSS lists behind Location permission.
- **Harsh white warning border in Mono skin** - softened the Wi-Fi Location banner with a subtle left accent bar and downgraded `Scan Again` to outline while the banner is visible.
- **About crash report wall of text** - crash reports now default to a compact 1-line summary with a **Show More / Show Less** toggle.
- **CI `dtolnay/rust-toolchain` input error** - added explicit `toolchain: stable` on all workflows after upgrading to Node 24 SHA-pinned actions.

### Known follow-ups (rolling into v0.6.1 / v0.7.0)
- Wire RAM, ping, packet loss, and GPU metrics into `AlertEvaluator` alongside `download_bps`.
- Display loaded offline GeoIP country codes inline in the Active Connections table.
- Connect `MultiMonitorAnchors` topology keys directly inside `app/src/win32.rs`.

### Contributors
- [@primahagantha](https://github.com/primahagantha) - author & maintainer.

---

## [0.5.0] - 2026-12-24

> **"Make it yours — literally."** This release turns Speed Network Watch into a fully shapeable, themeable, cross-platform instrument. Every widget element can be placed by hand, every metric can be shown the way you want, and community themes now have a real home inside the app.

### Download

| Platform | Download | Signing / Notes |
| :--- | :--- | :--- |
| Windows x64 — Installer | [Setup EXE](https://github.com/primahagantha/speed-network-watch/releases/download/v0.5.0/SpeedNetworkWatch-Setup-0.5.0-windows-x64.exe) | ⚠️ Unsigned: SmartScreen may warn — choose **More info → Run anyway** |
| Windows x64 — Portable | [ZIP](https://github.com/primahagantha/speed-network-watch/releases/download/v0.5.0/SpeedNetworkWatch-v0.5.0-windows-x64.zip) | Unsigned · no install, no Admin |
| Windows x64 — Standalone | [EXE](https://github.com/primahagantha/speed-network-watch/releases/download/v0.5.0/SpeedNetworkWatch-v0.5.0-windows-x64-standalone.exe) | Unsigned · single binary |
| Linux x64 — AppImage | [AppImage](https://github.com/primahagantha/speed-network-watch/releases/download/v0.5.0/SpeedNetworkWatch-v0.5.0-linux-x64.AppImage) | — Linux packages are not code-signed |
| Linux x64 — Debian/Ubuntu | [deb](https://github.com/primahagantha/speed-network-watch/releases/download/v0.5.0/SpeedNetworkWatch-v0.5.0-linux-x64.deb) | — Linux packages are not code-signed |
| Linux x64 — Portable | [tar.gz](https://github.com/primahagantha/speed-network-watch/releases/download/v0.5.0/SpeedNetworkWatch-v0.5.0-linux-x64.tar.gz) | — Extract and run |
| Linux x64 — Standalone | [binary](https://github.com/primahagantha/speed-network-watch/releases/download/v0.5.0/speed-network-watch-linux-x64) | — Single executable |
| Integrity | [SHA256SUMS.txt](https://github.com/primahagantha/speed-network-watch/releases/download/v0.5.0/SHA256SUMS.txt) | Verify checksums before running unsigned builds |

### Highlights
- **34 built-in widget shapes & 33 app skins**, plus a Schema v2 Shape & Theme Studio for literal freeform design (pixel positions, silhouettes, fonts, custom icons, GPU/VRAM & RAM-in-bytes readouts).
- **Community Market** with maintainer approval (`@primahagantha`), one-click install, and 32 curated themes/shapes.
- **22+ speedtest sources**, in-app auto-update (download + install), Wi-Fi Location permission fix (error code 5), and Linux + Windows parity.

### Added
- **Added** · `ui/studio` (Shape & Theme Studio) — literal freeform widget editor with 10 body silhouettes, per-element `(x, y, width, height)`, fonts, custom glyph/SVG icons, accent/border/gradient colors, and direct save to `shapes/*.json`; plus a full theme editor (fonts, scale, radius, icons, `logo_svg`, widget placement, WCAG AA) — thanks [@primahagantha](https://github.com/primahagantha)!
- **Added** · `core/hardware`, `services/hardware` — real CPU, RAM, GPU/VRAM, swap, disk, battery, uptime sampling with 7 metric formats (`Auto`, `Percent`, `Bytes Used`, `Used / Total`, `% + Bytes`, `Speed`, `Raw`) so RAM/VRAM can show `9.2 GB` instead of a percentage — thanks [@primahagantha](https://github.com/primahagantha)!
- **Added** · `core/settings`, `ui/widget_shapes` — 20 more built-in widget shapes (34 total) and 20 more app skins (33 total), each shape/skin contrast-tested — thanks [@primahagantha](https://github.com/primahagantha)!
- **Added** · `core/community_market`, `community/catalog.json`, `ui/community` — Community Market with offline-bundled + HTTPS-synced catalog (32 curated entries), approval flow `@primahagantha` (WCAG AA, SVG safety, version compatibility), prefilled submission issue, and one-click install — thanks [@primahagantha](https://github.com/primahagantha)!
- **Added** · `app/runtime` — in-app auto-update: release notes, publish date, asset names, progress-bar download from official GitHub release domain (180 MB cap), and verified local install; auto-check toggle in About — thanks [@primahagantha](https://github.com/primahagantha)!
- **Added** · `core/speedtest_servers`, `services/speedtest`, `ui/dashboard` — 22+ speedtest sources (Cloudflare, LibreSpeed, Hetzner, Linode/Akamai, DigitalOcean, OVHcloud, CacheFly, Tele2), source picker, stream selector, and latency ranking — thanks [@primahagantha](https://github.com/primahagantha)!
- **Added** · `platform/linux`, `patches/gpui_platform_linux` — Linux backend (`/sys` + `/proc` NIC counters, ICMP sockets, `nmcli` Wi-Fi, XDG autostart, battery), OS-specific TLS (Schannel on Windows, rustls on Linux), and stable-Rust `strip_prefix` patch — thanks [@primahagantha](https://github.com/primahagantha)!
- **Added** · `ui/dashboard` (Activity Log, About) — ERROR/WARN/OK/INFO capture with the Speed Network Watch logo, filters/export/clear-view; About now features `@primahagantha`, the official repository, website/docs, and contributor thanks — thanks [@primahagantha](https://github.com/primahagantha)!

### Updated
- **Updated** · `website` — full v0.5.0 Technical Documentation section (`#docs`: architecture, platform matrix, data flow, Schema v2 reference, Market approval, auto-update, security, build commands, troubleshooting) and Schema v2 web builder (freeform elements, silhouettes, fonts, icons) — thanks [@primahagantha](https://github.com/primahagantha)!
- **Updated** · `release-gate.json`, `Cargo.toml`, `scripts/installer.nsi` — aligned all version manifests to 0.5.0 — thanks [@primahagantha](https://github.com/primahagantha)!
- **Updated** · `.github/workflows/release.yml`, `scripts/package-linux.sh`, `scripts/generate-release-notes.py` — CI/CD release pipeline builds Windows installer + portable ZIP + standalone EXE and Linux AppImage + deb + tar.gz + binary, with download matrix and contributor-credited release notes — thanks [@primahagantha](https://github.com/primahagantha)!

### Fixed
- **Fixed** · `platform/wlan`, `ui/dashboard` (Wi-Fi Channel Analyzer) — Windows BSS code 5 now shows **Allow Location Access** (WinRT `Geolocator.RequestAccessAsync` on a worker) and **Open Location Settings** (`ms-settings:privacy-location`), keeps SSIDs/signal visible, and auto-rescans after consent; active `WlanScan` is no longer skipped on code 5 — thanks [@primahagantha](https://github.com/primahagantha)!
- **Fixed** · `app/win32` — external link allowlist tightened so the author profile is allowed without widening to lookalike repositories — thanks [@primahagantha](https://github.com/primahagantha)!
- **Fixed** · `services/speedtest` — HTTP 429 / non-2xx status codes are now preserved in speedtest error messages instead of being masked as generic "unreachable" — thanks [@primahagantha](https://github.com/primahagantha)!
- **Fixed** · `deny.toml`, `.github/workflows/ci.yml` — allow OSI-approved `0BSD` transitive license, audit both Windows and Linux targets, and make cargo-deny a required passing check — thanks [@primahagantha](https://github.com/primahagantha)!

### Deleted
- **Deleted** · `deny.toml` / CI — removed the advisory-only `continue-on-error` bypass on the License & Advisory Audit job so the check must pass — thanks [@primahagantha](https://github.com/primahagantha)!

### Contributors
- [@primahagantha](https://github.com/primahagantha) — author & maintainer. Future PRs, issues, bug reports and doc questions are credited automatically in each release by `scripts/generate-release-notes.py`.

---

## [0.4.0] - 2026-12-24

### Added
- **14 Built-in Widget Shapes + Custom JSON Shapes**: expanded widget presets (`Two Row`, `One Row`, `Mini`, `Split Card`, `Taskbar Strip`, `Graph Card`, `Ring Gauge`, `Bar Meter`, `Ticker`, `Vertical Stack`, `Badge Icon`, `Dual Spark`, `Compact HUD`, and `Custom`) plus user-authored `<config_dir>/shapes/*.json` with bounds validation and starter examples (`examples/shapes/`).
- **13 Built-in App Skins + Custom JSON Themes**: full-app skins (`Graphite`, `Paper`, `Nord`, `Dracula`, `Tokyo Night`, `Catppuccin`, `Solarized Dark`, `Forest`, `Ocean`, `Sunset`, `Rose Pine`, `Mono`, and `Custom`) backed by `<config_dir>/themes/*.json`, live header cycle button, and WCAG AA >= 4.5:1 unit tests.
- **Community & Docs Page (`Page::Community`)**: dedicated sidebar page (and link from About) with folder shortcuts, live reload, validation error reporting, copyable JSON starter templates, and GitHub / GitHub Pages links.
- **Saved Wi-Fi Profiles with Opt-in Reveal & QR Code**: lists saved Windows WLAN profiles (`WlanGetProfileList` + `WlanGetProfile`), hides passwords by default, auto-hides on leaving the Wi-Fi page, zeroizes both `SecretString` and QR payloads on hide/refresh/quit, and provides honest QR sharing guidance.
- **Custom Ping Targets & Multi-Target Ping Matrix**: validates user hostnames/IPs (`is_valid_ping_target`, up to 12 custom + 4 built-in targets) and runs bounded parallel pings.
- **Taskbar-Free Widget Positioning & Snap to Taskbar**: `allow_taskbar_overlap` defaults to `true` (using monitor bounds `rcMonitor` instead of `rcWork`) so users can drag freely over the Windows taskbar, plus one-click `Snap to Taskbar` beside the system tray.
- **Battery-Saver Auto Polling, Idle Trim & Rich Tray Quick Actions**: automatic polling clamp (`>= 2000 ms`) via `GetSystemPowerStatus`, working-set trim & paused process scans when minimized to tray, quick tray actions (`Quick Speed Test`, `Copy Local IP`, `Snap to Taskbar`, 14 shapes, 13 skins, `Community & Docs`), and manual opt-in `Check for Updates` (Schannel TLS, streaming 512 KB cap, SemVer check, repo allowlist).
- **Hover Chart Tooltips, Atomic Backups & GitHub Pages Site**: interactive hover readouts on Dashboard sparklines and Usage bars, atomic write + `.bak` for usage/history/outage stores, static zero-CDN GitHub Pages site (`website/` + `.github/workflows/pages.yml`), hardened SHA-pinned CI with example JSON schema/range validation, and SignPath/WinGet/Scoop distribution docs.

### Changed
- **Fixed Wi-Fi Channel Analyzer**: captures full nearby network details (`WlanGetAvailableNetworkList` + `WlanGetNetworkBssList`) including channel, 2.4/5/6 GHz band bars, frequency (MHz), PHY standard, security/auth/cipher, BSSID, and diagnostic status notes without the previous `.take(40)` cap.
- **Upgraded Active Connections Table**: clean aligned `.min_w_0()` + `.truncate()` columns, search box, 5 filters (including `Listen`), row count indicator, up to 250 entries, zebra striping, per-row `Copy IP` toast, and cold `-` CPU display on `Running Apps`.
- **Reorganized Settings into 5 Calm Tabs**: `Widget Mini`, `Tema & Kulit`, `Teks & Unit`, `Perilaku & Daya`, and `Data & Log`.

### Fixed
- **Hardened Redaction & Tail Safety**: redacts case-insensitive Wi-Fi QR `P:`/`S:`, XML `<keyMaterial>`, expanded key/value secrets (`ssid`, `bssid`, `profile`, `psk`, `pass`, `key`, `wpa`, `api_key`), Cisco `XXXX.XXXX.XXXX` MACs, trailing-dot IPv4, and IPv6 addresses; `latest_log_tail` skips truncated partial first lines before sanitizing.
- Fixed `Community` repository link trailing slash and `LICENSE` URL branch (`master`), and aligned CI `valid_slots` and numeric shape range checks with `core::custom_assets`.

## [0.3.0] - 2026-12-24

### Added
- **Compact & Resizable Floating Widget**: tighter default footprint (`scale_percent: 70–150%`, default `90%`), single-source-of-truth `WidgetLayout::window_size_scaled`, bottom-right hover-only drag-to-resize grip, **`Ctrl + Mouse Wheel`** live scaling, quick `XS / S / M / L / XL` size presets, and **Widget Theme** / **App Theme** submenus right in the shared Win32 right-click tray/widget menu.
- **Full Speed Test Telemetry**: target server host, resolved IP, Cloudflare edge PoP (`cf-ray` / `cf-meta-city`), HTTP protocol version, real DNS lookup time, TTFB, ping `min / avg / max / p95`, jitter, packet loss (`received/sent`), **both** download & upload loaded latency (Bufferbloat A–F), peak throughput, transferred bytes, live stability sparklines, and service readiness cards (zero env-var names exposed in UI). All new metrics exported to CSV (`format_test_history_csv`).
- **4-Tab Calm Settings Workbench**: reorganized Settings into `Widget Mini`, `Tampilan & Teks`, `Perilaku & Mulai`, and `Data & Log` with live scaled preview dimensions and instant theme/size controls.

### Changed
- **Adapter Header & Filter Classification**: expanded `classify_adapter` to filter Windows WFP, QoS Packet Scheduler, MAC Layer, and Npcap pseudo-filter layers (`AdapterKind::FilterDriver`), eliminating double-counting and replacing concatenated adapter lists in the header with concise labels (`Ethernet 3` or `Primary (+N)`).
- **Responsive Narrow-Viewport Layout & Scrollbars**: bounded `overflow_y_scrollbar()` containers with `.min_h_0()` wrappers (restoring the sticky `v0.3.0` sidebar footer and reliable scrolling), wrapped `Beranda` hero/bento grids cleanly at `900×680` with zero card-title overlap or value truncation, removed duplicate H2 on `Detail Jaringan`, and cleaned `Catatan Aktivitas` rows with filter counts, wrapped lines, and a `0 Error · Sehat` status pill.

### Fixed
- **Eliminated `RefCell already borrowed` error storms**: moved pointer drag and corner resize onto dedicated worker threads (`AtomicBool`-guarded) and deferred every Win32 HWND call (`SetWindowPos`, `ShowWindow`, `SetWindowRgn`, `SetClickThrough`, etc.) outside `cx.update(...)` so synchronous Win32 messages never re-enter GPUI's `RefCell<App>`.
- **Eliminated concurrent `settings.json.tmp` save errors during rapid resize**: serialized settings persistence via `save_lock` in `AppRuntime` and switched `atomic_io::atomic_write_json` to unique PID+sequence temp filenames (`RefCell=0 FontWarn=0 Errors=0` verified across all 8 live desktop test runs).
- Suppressed noisy upstream `gpui::text_system` probe warning (`gpui-kit-font-that-is-not-installed`) via `EnvFilter` while keeping full `info`/`warn`/`error` logging for the app.
- Fixed Two-Row sparkline container to expand across resized widget width (`flex_1().min_w(...)`).
- Fixed `Activity Log` row formatter to strip duplicate level labels even with double-space `tracing_subscriber` padding, and localized Speed Test elapsed unit (`dtk`/`s`).

## [0.2.0] - 2026-12-24

### Added
- **Active Connections (TCP/UDP Netstat)** via Win32 `GetExtendedTcpTable` / `GetExtendedUdpTable` (zero Admin, zero `netstat.exe` popup), mapped to running process names with `All` / `TCP` / `UDP` / `Established` filters in **Active Process**.
- **Native Traceroute** (`IcmpSendEcho2` TTL `1..20`), **DNS Latency Benchmark** (RFC 1035 UDP/53 queries against Cloudflare, Google, Quad9, and active ISP DNS), **Router-vs-ISP Health Check**, and persistent **Outage Log** inside **Network Tools**.
- **Wi-Fi Channel Analyzer** (`WlanGetAvailableNetworkList` / `WlanGetNetworkBssList`, 2.4 / 5 / 6 GHz congestion bars + quietest `1/6/11` channel recommendation) and passive **LAN Device Scanner** (`GetIpNetTable2` + compact offline IEEE OUI vendor table + `New` device tagging) inside **Wi-Fi**.
- **Speed Test Bufferbloat (Loaded Latency)**: measures ping under load (`loaded_ping_ms`) and grades A+ to F.
- **Usage Stats v2**: live **Windows Adapter Total** (`GetIfTable2` cumulative since boot), **24-hour Hourly**, **Daily**, and **Per-Connection** tabs, 30-day usage forecast, decimal `KB`/`MB`/`GB` bar labels, and RFC 4180 **CSV Export** with formula-injection neutralization (for both Usage Stats and Test History).
- **Smart Widget Upgrades**: **Click-Through mode** (`WS_EX_TRANSPARENT | WS_EX_LAYERED` when locked), shell fullscreen detection (`SHQueryUserNotificationState`), optional **mini CPU % / RAM % strip**, global **`Ctrl+Alt+W`** toggle hotkey, **`5 s` Battery Saver** polling preset, live status dot on `Mini Pill`, and Nano Banana side-by-side sparkline on `Two Row`.

### Changed
- Redesigned **Beranda** (Dashboard) inspired by Nano Banana UI/UX references and verified HTML prototype v2: top Router-vs-Internet health strip, side-by-side Download/Upload 48-slot hero cards, balanced 3-column bento (`Ping & Kelancaran`, `Pemakaian & Kuota` with Windows Total + 30-day estimate, `Alat Cepat` jumping directly to Sockets/Trace/DNS/LAN), and bottom widget shortcut bar.
- Changed **Pemakaian Data** KPI layout to a clean `2×2` grid (`min_w_0` + `w_full`) to prevent right-edge clipping, and displayed `-` on `Beranda` until initial scan/metrics complete.

### Fixed
- **Widget dragging fixed**: replaced the 80 ms queued `WM_NCLBUTTONDOWN/HTCAPTION` call with an immediate synchronous `GetCursorPos` + `GetAsyncKeyState(VK_LBUTTON)` pointer tracker (4 px deadzone, work-area clamping) invoked directly from `sink`, verified live on Windows (`delta=(+180,-60) MOVED=True`).
- Fixed `sockets.rs` `windows-0.62` `TCP_TABLE_CLASS`/`UDP_TABLE_CLASS` types, `wlan.rs` `sort_by_key` lint, and factored `UsageSnapshot` out of a 5-tuple in `runtime.rs`.

### Added
- **6 customizable floating widget shapes** (`Two Row`, `One Row`, `Mini`, `Split Card`, `Taskbar Strip`, `Graph Card`), **6 color themes** (`Graphite`, `Paper`, `Ocean`, `Amber`, `Emerald`, `Mono`), **3 corner styles** (`Sharp`, `Rounded`, `Pill`), opacity slider presets (`60–100%`), **6 position presets** (including `Near Taskbar`), optional top header bar, live preview inside **Settings**, fullscreen auto-hide, and drag-from-anywhere persistence.
- **Shared bilingual (`id`/`en`) Win32 right-click context menu** for both the system tray icon and the floating widget (`tray.rs`): Show/Hide, Home, Settings, Activity Log, Refresh, Pause/Resume monitoring, Always On Top, Lock Position, Widget Shape / Move To / Update Speed / Connection Mode submenus, Reset Widget, Speed Test, Data Usage, Wi-Fi Details, Running Apps, Stopwatch, About, and Exit. Zero promotional links.
- **Activity Log page** (`Page::Logs`) surfacing redacted local runtime logs with `All` / `Info` / `Warning` / `Error` filters, Refresh, Copy (with confirmation banner), Open Folder, and Crash Reports shortcuts.
- Scoped `SingleInstanceGuard` mutex per explicit `--config-dir` so isolated QA/portable profiles do not collide with a running desktop instance.
- Decimal SI volume formatter (`core::units::format_bytes_decimal`) matching ISP quota labels (`500 GB`, `1 TB`) and UTF-8 BOM stripping in `settings_store.rs` (both unit-tested).

### Changed
- Rewrote all visible UI strings across 15 pages into plain everyday Indonesian/English with zero developer jargon (no env var names, Win32 API names, or internal module labels in user-facing copy).
- Redesigned dashboard shell and visuals (Impeccable Round 1–3 audit: `5.2` → `7.5` → `9.0/10`): synced `gpui-component 1.1` `theme.tokens` so primary CTAs and checked `Switch` tracks use teal accents instead of glaring white/black; added sidebar icons, brand mark badge, left-edge active indicator, and unclipped `v0.1.0` footer (`min_h_0()` + `flex_shrink_0()`); upgraded throughput charts to 48 right-aligned slots; softened card borders; unified decimal `KB`/`MB`/`GB` usage readouts; enlarged Stopwatch clock with empty lap state; removed redundant duplicate H2 headings.

### Fixed
- Stripped hidden `WS_CAPTION`/`WS_THICKFRAME`/`WS_BORDER` frame bits on the floating widget HWND (`win32::apply_widget_region`) so `client_rect == window_rect` (`182x74`, `TaskbarStrip` `240x34`) and applied `SetWindowRgn`/`CreateRoundRectRgn` to eliminate square corner bleed and right/bottom text clipping across all 7 widget shapes/themes.
- Moved optional widget `show_header` bar to the top edge with extra height reservation (`WidgetLayout::window_size_with_header`).
- Tightened `TwoRow` widget value-to-unit spacing and switched widget readouts to crisp `Segoe UI` with bold numeric values and muted units.
- Redacted daily logging (`max_log_files = 14`), local panic crash capture (`<config_dir>/crashes/`, capped at 20 reports), and strictly repo-scoped opt-in GitHub issue URL builder (`crates/speed-network-watch-app/src/crash.rs`, `logging.rs`, `win32.rs::open_github_url`). Zero silent telemetry.
- Local IPv6 and primary adapter detection via `GetAdaptersAddresses(AF_UNSPEC)` in `speed-network-watch-platform/src/network_info.rs` (zero outbound packets).
- Redesigned GPUI interface using Graphite Carbon (dark) and Calibrated Paper (light) palettes with 33/33 WCAG AA verified pairings (unit-tested in `speed-network-watch-ui/src/theme.rs`), grouped scrollable sidebar, focal live-throughput instrument panel, distinct tabular Network Interface view, UP-only adapter filter, Copy/Copy All buttons, and full floating-widget settings controls.

### Security
- Hardened `.github/workflows/ci.yml` and `.github/workflows/release.yml`: pinned all actions to 40-char commit SHAs, added `persist-credentials: false`, job `timeout-minutes`, least-privilege per-job `permissions`, `env:` indirection with strict SemVer tag validation to prevent script injection, pinned `@commitlint/cli@19` with `--ignore-scripts`, and added `--self-test` smoke checks.

### Fixed
- `NetworkTools`: replaced hardcoded `"Ping 1.1.1.1"` button label, set `ping_running` when clicking target chips, dynamically used the detected Default Gateway target, replaced raw Rust `{:?}` debug labels in `quality_card` with bilingual human labels, and stopped grading `0 ms` unmeasured pings as `Excellent`.
- `SpeedTest`: read distinct `download_bps` / `upload_bps` from `last_result` when `Done` instead of showing the same value in both cards.
- `UsageStats` & `TestHistory`: synchronized in-memory `UsageTracker` reset (`clear_usage_seq`) and emitted `UsageCleared` / `TestHistoryCleared` / `CrashReportsCleared` events so cleared history never reappears on the next tick.
- `StopWatch`: tracked real session DL/UL bytes alongside elapsed time and per-lap splits.
- `FloatingWidget`: synchronized `always_on_top` dynamically in `main.rs`, honored `lock_position`, `show_units`, and `sparkline`, aligned `IndicatorStyle` symbols, and fixed footer contrast (`#64748B` -> readable luminance fallback).
- Removed em dashes (`—`) from UI strings and `i18n.rs`, and added `/.gemini/` to `.gitignore`.

### Added (Desktop Runtime & Verification)
- Full desktop binary runtime in `speed-network-watch-app`:
  - `cli.rs` (`clap` flags: `--config-dir`, `--minimized`, `--no-widget`, `--console`, `--self-test`).
  - `logging.rs` (daily rotating `tracing-appender` logs under `<config_dir>/logs`).
  - `win32.rs` (`SingleInstanceGuard`, DWM drag, show/hide/topmost, safe `ShellExecuteW` folder open).
  - `tray.rs` (dedicated message-only Win32 `Shell_NotifyIconW` tray thread with clean `NIM_DELETE` on drop).
  - `runtime.rs` (background sampler, on-demand `ProcessMonitor`, speed test worker with cancellation, ICMP ping, WLAN/network info, atomic settings/autostart, TXT export, headless `--self-test`).
- End-to-end test suite (`crates/speed-network-watch-app/tests/e2e.rs`) and release hot-path benchmark (`examples/bench_hotpath.rs`), plus measured footprint report (`docs/benchmarks.md`: `19.55 MB` EXE, `72.96 MB` live WorkingSet, `1.42 ms` live `GetIfTable2`).
- Additional unit tests covering DPAPI corrupt-blob fail-closed handling, `atomic_io` custom extension preservation, `UsageTracker` unsorted/duplicate date merging & baseline reset, and `RateTracker` steady-state pruning.

### Fixed
- `speed-network-watch-platform/src/network_info.rs`: pass `GAA_FLAG_INCLUDE_GATEWAYS | GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST` to `GetAdaptersAddresses` (with `262_144` buffer cap) so default gateways are populated reliably.
- `speed-network-watch-platform/src/nic.rs`: format MAC bytes via `write!` instead of allocating a temporary `String` per byte.
- `speed-network-watch-core/src/rate.rs`: reuse `HashMap` entries in `RateTracker::update` instead of clearing and re-cloning every adapter ID each tick.
- `speed-network-watch-services/src/atomic_io.rs`: append `.tmp` without clobbering non-`.json` extensions.
- `speed-network-watch-services/src/history.rs`: sort/merge duplicate dates on load and expose `reset_baseline()` to prevent fake multi-GB jumps when switching adapters.
- `speed-network-watch-services/src/speedtest.rs`: re-export `CancellationToken`, select cancellation during retry/ping sleeps, surface HTTP `429` rate-limit errors explicitly, and remove unreachable branches.
- `speed-network-watch-ui/src/components.rs`: remove dead statement and expand QR quiet zone from `2` to `4` modules per ISO/IEC 18004.

### Added (Initial Scaffolding)
- Repository initiation modeled after clean-room native Rust engineering standards:
  - Dual licensing (`LICENSE`, `LICENSE-MIT`, `LICENSE-APACHE`), `THIRD-PARTY-NOTICES.md`, `CODE_OF_CONDUCT.md`, and `deny.toml`.
  - Conventional Commits (`.commitlintrc.json`), local git hooks (`.githooks/commit-msg`, `.githooks/pre-commit`), and policy/version-sync/release-notes scripts under `scripts/`.
  - Release gatekeeper (`release-gate.json`), GitHub Actions CI & gated Release workflows (`.github/workflows/ci.yml`, `.github/workflows/release.yml`), Dependabot, PR template, and issue templates.
  - Architecture Decision Records (`docs/adr/0001`–`0005`), tech stack rationale (`docs/tech-stack.md`), clean-room product spec (`docs/spec/`), and release playbook (`docs/releasing.md`).
  - Canonical AI agent guide (`AGENTS.md`), stub pointer (`CLAUDE.md`), project rules (`.agent/rules/`), and domain skills (`.agent/skills/`).
- Initial 5-crate Rust + GPUI workspace (`speed-network-watch-{core,platform,services,ui,app}`):
  - Pure domain crate `speed-network-watch-core` (31 unit tests passing).
  - Win32 boundary crate `speed-network-watch-platform` (8 unit tests passing).
  - Async/persistence service crate `speed-network-watch-services` (12 unit tests passing).
  - GPUI dashboard (14 pages) and floating widget views in `speed-network-watch-ui`.
  - Icon generator (`scripts/generate-icons.py`), vector/raster brand assets (`assets/`), and Windows resource embedding (`crates/speed-network-watch-app/build.rs`).
- Local `[patch.crates-io]` patches for `gpui` / `gpui-macros` / `gpui-pre-macros` replacing unstable `str::trim_prefix` with stable `str::strip_prefix`.

### Fixed
- Resolved `speed-network-watch-ui` GPUI Kit 1.1 trait imports and view-model field mismatches (`PingView.samples_ms`, `nav-item` index, `switch_row` slice parameter, `NetworkInfoView` match pattern) so the entire workspace compiles and passes `clippy -D warnings`.

---

## [0.1.0] - 2026-12-24

Initial repository baseline (release gate closed — `"release_enabled": false` in `release-gate.json`).
