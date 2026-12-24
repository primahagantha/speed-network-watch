<p align="center">
  <img src="assets/logo.svg" alt="Speed Network Watch Logo" width="112" height="112" />
</p>

<h1 align="center">Speed Network Watch</h1>

<p align="center">
  <strong>Free, Open-Source Native Rust + GPUI Network Speed Monitor &amp; Diagnostics Toolkit for Windows</strong><br />
  <em>Zero paywalls · Zero ads · Zero telemetry · Zero bandwidth sharing</em>
</p>

<p align="center">
  <a href="https://github.com/primahagantha/speed-network-watch/actions/workflows/ci.yml"><img src="https://github.com/primahagantha/speed-network-watch/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="release-gate.json"><img src="https://img.shields.io/badge/version-v0.1.0-blue.svg" alt="Version v0.1.0" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg" alt="License MIT OR Apache-2.0" /></a>
  <img src="https://img.shields.io/badge/UI-GPUI%20Kit%201.1%20%2B%20D3D11-06B6D4.svg" alt="GPUI Kit 1.1 + D3D11" />
  <img src="https://img.shields.io/badge/TLS-Windows%20Schannel-0EA5E9.svg" alt="Windows Schannel" />
  <img src="https://img.shields.io/badge/telemetry-zero-10B981.svg" alt="Zero Telemetry" />
  <img src="https://img.shields.io/badge/rust-1.85%2B-orange.svg" alt="Rust 1.85+" />
</p>

---

## Why Speed Network Watch?

Most Windows network speed meters lock basic layouts, history, or alerts behind subscriptions, nag users with browser promos, bundle heavy WebView/Electron runtimes, or phone home with device telemetry.

**Speed Network Watch** is a clean-room native Rust rewrite built around four rules:

1. **Single Native Rust + GPUI Binary** — Hardware-accelerated Direct3D 11 UI via `gpui-kit` (`gpui 0.3.0` + `gpui-component 1.1.0` + bundled Lucide assets). No Electron, no WebView2, no bundled .NET runtime, and no `libssl.dll`.
2. **Windows-Native APIs & Zero OpenSSL** — Reads counters directly via Win32 IP Helper (`GetIfTable2`, `GetBestInterface`, `GetNetworkParams`), WLAN AutoConfig (`wlanapi.dll`), native ICMP (`IcmpSendEcho2`), DPAPI (`CryptProtectData`), and Schannel (`reqwest` `native-tls`).
3. **Every Feature Unlocked, Free Forever** — Floating widget layouts (`TwoRow`, `OneRow`, `Mini`), 500 ms refresh, full data-plan alert thresholds (`50/75/90/100%` + custom), test history, Wi-Fi QR, adapter modes (`Auto`, `Manual`, `All`), and network tools are open to everyone.
4. **Strict Zero-Telemetry & Honest Metrics** — Zero analytics, zero promotional browser redirects, zero third-party bandwidth-sharing SDKs. Where Windows requires kernel ETW + Admin (per-process B/s), the app explicitly says so and shows real CPU/RAM from `sysinfo` instead of fabricating numbers.

---

## Current Project Status (`v0.1.0` — Active Scaffolding)

| Layer | Crate | Status |
| :--- | :--- | :--- |
| Domain logic & i18n (`id` / `en`) | `speed-network-watch-core` | Compiles · `#![forbid(unsafe_code)]` · **32/32 tests pass** |
| Windows OS boundary | `speed-network-watch-platform` | Compiles · audited `// SAFETY:` comments · **9/9 tests pass** |
| Async workers & persistence | `speed-network-watch-services` | Compiles · `#![forbid(unsafe_code)]` · **14/14 tests pass** |
| GPUI dashboard & floating widget | `speed-network-watch-ui` | Compiles cleanly · `#![forbid(unsafe_code)]` · 14 pages + widget view |
| Desktop binary, tray & CLI | `speed-network-watch-app` | Compiles & runs · `19.55 MB` release · **4/4 E2E tests pass** (`72.96 MB` RAM) |

See [`docs/spec/features-matrix.md`](docs/spec/features-matrix.md) for the full feature-by-feature parity checklist and [`docs/benchmarks.md`](docs/benchmarks.md) for measured timings.

---

## Architecture at a Glance

Strict directed acyclic graph (DAG) with zero circular dependencies:

```text
speed-network-watch-core       (#![forbid(unsafe_code)] — pure domain, bytes/sec, i18n, settings, quality, units, Wi-Fi QR)
   ▲          ▲          ▲
   │          │          │
platform   services      ui     (platform = Win32 FFI; services = Tokio workers + JSON atomic I/O; ui = GPUI views)
   ▲          ▲          ▲
   └──────────┴──────────┴─── speed-network-watch-app (single native binary: tray, Win32 shell, CLI, GPUI event loop)
```

- **Data flow**: Worker threads sample NIC counters, run ICMP probes, and execute HTTP speed tests off the UI thread, sending owned messages over `crossbeam-channel` to `AppState` on the GPUI main thread.
- **Safety boundary**: `core`, `services`, and `ui` enforce `#![forbid(unsafe_code)]`. All `unsafe` Win32 calls live inside `platform` (and designated shell files in `app`) with explicit `// SAFETY:` proofs.

Full design & tech stack rationale: [`docs/architecture.md`](docs/architecture.md) · [`docs/tech-stack.md`](docs/tech-stack.md) · [`docs/adr/`](docs/adr/).

---

## Quick Start (Build from Source)

### Prerequisites
- **Windows 10 (1809+) or Windows 11 x64** (primary target; pure crates compile cross-platform)
- **Rust** `1.85+` stable (`x86_64-pc-windows-msvc`) with `rustfmt` and `clippy`
- **Visual Studio 2022 Build Tools** (MSVC C++ workload + Windows 10/11 SDK)
- **Python 3.10+** (policy checks, version sync, release notes, icon generator)

### Common Commands

```powershell
# Enable repo-managed git hooks (already configured on initialized workspaces)
git config core.hooksPath .githooks

# Fast checks & tests (aliases live in .cargo/config.toml)
cargo ck                                          # cargo check --workspace --all-targets
cargo pure-test                                   # tests for core, platform, services
cargo test --workspace                            # full workspace test suite
cargo fmt --all -- --check                        # formatting gate
cargo ci-gate                                     # clippy --workspace --all-targets -- -D warnings

# Repository policy & version-sync gates
python scripts/check-policy.py
python scripts/check-version-sync.py

# Regenerate brand icons (no external Python packages needed)
python scripts/generate-icons.py

# Build release binary
cargo build --release -p speed-network-watch-app
```

---

## Runtime Environment Overrides

No secrets are required. Copy [`.env.example`](.env.example) to `.env` for local overrides (all read in `crates/speed-network-watch-services/src/config.rs`):

| Variable | Default | Purpose |
| :--- | :--- | :--- |
| `SPEED_NETWORK_WATCH_CONFIG_DIR` | `%APPDATA%\SpeedNetworkWatch` (or portable dir) | Override settings/history/log directory |
| `SPEED_NETWORK_WATCH_SPEEDTEST_BASE_URL` | Built-in public HTTP endpoints | Override speed test base URL (no `user:pass@` allowed; loopback permitted for tests) |
| `SPEED_NETWORK_WATCH_ARTIFACT_DIR` | `%TEMP%\speed-network-watch-artifacts` | Diagnostic screenshots/artifacts output |
| `RUST_LOG` | `info` (debug) / `warn` (release) | Tracing log filter |

Portable mode activates automatically when a `speed-network-watch.portable` marker file sits next to `speed-network-watch.exe` (stores data in `speed-network-watch-data/`).

---

## Documentation & Standards

- **Product & Architecture**: [`docs/architecture.md`](docs/architecture.md) · [`docs/tech-stack.md`](docs/tech-stack.md) · [`docs/spec/product-spec.md`](docs/spec/product-spec.md) · [`docs/spec/features-matrix.md`](docs/spec/features-matrix.md) · [`docs/adr/`](docs/adr/)
- **Release & Governance**: [`docs/releasing.md`](docs/releasing.md) · [`CHANGELOG.md`](CHANGELOG.md) · [`CONTRIBUTING.md`](CONTRIBUTING.md) · [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md) · [`SECURITY.md`](SECURITY.md) · [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md)
- **AI Agent Context**: [`AGENTS.md`](AGENTS.md) (canonical; [`CLAUDE.md`](CLAUDE.md) points there) · [`.agent/rules/`](.agent/rules/) · [`.agent/skills/`](.agent/skills/)

---

## Release Gatekeeper

Pushes to `master` run CI only and **never publish automatically**. Releases are authorized explicitly via [`release-gate.json`](release-gate.json) (`"release_enabled": true` with matching `"version"`). See [`docs/releasing.md`](docs/releasing.md).

---

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE) at your option (see [LICENSE](LICENSE)). Third-party dependency notices live in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
