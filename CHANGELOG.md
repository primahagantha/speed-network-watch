# Changelog

All notable changes to **Speed Network Watch** will be documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html).

---

## [Unreleased]

### Added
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
