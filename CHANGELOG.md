# Changelog

All notable changes to **Speed Network Watch** will be documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html).

---

## [Unreleased]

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
