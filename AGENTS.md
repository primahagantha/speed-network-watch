# AGENTS.md — Speed Network Watch System Architecture & Agent Standards

> **Canonical agent guide.** (`CLAUDE.md` is a stub pointer to this file.) **Speed Network Watch** is a free, open-source native Rust + GPUI Windows network speed meter and diagnostics toolkit — zero paywalls, zero ads, zero telemetry, zero bandwidth sharing.

Every agent and contributor must follow these invariants.

---

## 1. Non-Negotiable Architectural Invariants

1. **Single Native Binary**: One Windows executable (`speed-network-watch.exe`) owned by `speed-network-watch-app` (CLI, logging, single-instance guard, Win32 tray, hotkeys, GPUI event loop). Do **not** bundle Electron, WebView2, `.NET`, or OpenSSL DLLs, and do **not** spawn hidden `cmd.exe`/`netsh`/`tracert` console windows when a Win32 API exists.
2. **Strict 5-Crate DAG**: `core` ← `{platform, services, ui}` ← `app`. Zero circular or reverse edges.
3. **Pure-Crate Safety**: `speed-network-watch-core`, `speed-network-watch-services`, and `speed-network-watch-ui` **must** keep `#![forbid(unsafe_code)]` and zero `windows::` imports.
4. **Documented `unsafe`**: `unsafe` is permitted only in `speed-network-watch-platform` and designated Win32 shell files in `speed-network-watch-app` (`tray.rs`, `console.rs`, `win32.rs`). Every `unsafe` item requires a `// SAFETY:` comment within 5 preceding lines. `unsafe_op_in_unsafe_fn = "deny"` is enforced workspace-wide.
5. **Bytes/sec Internally**: All speeds inside `speed-network-watch-core` are `u64` **bytes per second**. Convert to bits/decimal/IEC only in `core::units` when formatting.
6. **Non-Blocking UI Thread**: Never perform HTTP calls, ICMP pings, WLAN enumeration, process scans, or disk I/O inside GPUI `Render` or event handlers. Dispatch to worker threads and communicate via owned `crossbeam-channel` messages.
7. **Single Env-Var Boundary**: Application config env vars (`SPEED_NETWORK_WATCH_CONFIG_DIR`, `SPEED_NETWORK_WATCH_SPEEDTEST_BASE_URL`, `SPEED_NETWORK_WATCH_ARTIFACT_DIR`) are read **only** in `crates/speed-network-watch-services/src/config.rs`.
8. **Zero Telemetry, Zero Paywalls, Honest Metrics**: Never add subscriptions, trials, promo URL openers, Infatica-style SDKs, or device telemetry. Explicitly disclose Windows limitations (e.g., per-process B/s requires ETW + Admin; show real CPU/RAM from `sysinfo`).
9. **Privacy & Path Neutrality**: Never hardcode personal directories, usernames, drive letters, device serials, Wi-Fi keys, public IPs/MACs, or AI session/brain paths. Never commit `raw/`, `LAPORAN-*.md`, or `.env`.
10. **Bilingual Strings (`id` & `en`)**: Route all user-visible strings through `speed_network_watch_core::i18n::text` or `speed_network_watch_ui::t(lang, id, en)`.
11. **GPUI Kit Stack & Patch**: Keep `gpui-kit = "1.1.0"` (`gpui-pre`, `component`, `assets`; NO `gpui-fast`, `x11`, `web-threads` on Windows; Linux enables `x11` + `web-threads` via target-specific deps), `windows = "0.62"`, `reqwest = "0.13"` (`native-tls` → Schannel on Windows, `rustls` + platform verifier on Linux), and the `[patch.crates-io]` stable `strip_prefix` patches (including `gpui_platform_linux`) until upstream fixes them (see `docs/adr/0005-patch-gpui-macros-stable-rust.md`).

---

## 2. Workspace Layout

```text
crates/
  speed-network-watch-core/      # Pure domain: adapter, dataplan, i18n, nic_source, quality, rate, secret, selection, settings, speedtest, stats, units, wifi_qr
  speed-network-watch-platform/  # Win32 FFI: autostart, dpapi, facade, network_info, nic, ping, wlan
  speed-network-watch-services/  # Workers & IO: atomic_io, config, history, processes, qr_export, sampler, settings_store, speedtest
  speed-network-watch-ui/        # GPUI views: components, dashboard (14 pages), events, state, theme, widget
  speed-network-watch-app/       # Binary: build.rs (icon + VERSIONINFO, NO RT_MANIFEST), src/main.rs
patches/                     # Stable-Rust patch for gpui 0.3.0 / gpui-macros / gpui-pre-macros
assets/                      # logo.svg, icon.png, icon.ico
scripts/                     # check-policy.py, check-version-sync.py, generate-release-notes.py, generate-icons.py
docs/                        # architecture.md, tech-stack.md, releasing.md, adr/0001..0005, spec/
.agent/rules/                # Focused engineering invariants
.agent/skills/               # Task-specific playbooks (snw-*)
.githooks/                   # commit-msg & pre-commit gates
```

---

## 3. Build, Lint & Test Commands

```powershell
cargo ck                                       # cargo check --workspace --all-targets
cargo pure-test                                # core + platform + services tests
cargo test --workspace                         # all workspace tests
cargo fmt --all -- --check                     # rustfmt gate
cargo ci-gate                                  # clippy --workspace --all-targets -- -D warnings
python scripts/check-policy.py                 # safety, privacy, path & telemetry gate
python scripts/check-version-sync.py           # SemVer sync across Cargo/lock/release-gate
python scripts/generate-icons.py               # regenerate assets/ + dist/unpacked/icon.ico
cargo build --release -p speed-network-watch-app   # optimized release binary (unwind preserved)
```

---

## 4. Semantic Commits, Versioning & Release Gate

- **Conventional Commits** (enforced by `.githooks/commit-msg`, `.commitlintrc.json`, and CI):
  `<type>(<scope>): <lowercase imperative summary>` (max 100 chars, no trailing period).
  - Types: `feat`, `fix`, `perf`, `security`, `refactor`, `docs`, `style`, `test`, `build`, `ci`, `chore`, `revert`.
  - Scopes: `core`, `platform`, `services`, `ui`, `app`, `widget`, `speedtest`, `wifi`, `tools`, `installer`, `deps`, `docs`, `ci`, `release`, `security`, `repo`, `gpui`.
- **SemVer 2.0.0**: `fix`/`perf`/`security` → PATCH · `feat` → MINOR · `feat!`/`fix!`/`BREAKING CHANGE:` → MAJOR. Sync `Cargo.toml`, `Cargo.lock`, `release-gate.json` (and `scripts/installer.nsi` when added).
- **Release Gatekeeper**: Routine commits never publish. Releases run only when `release-gate.json` sets `"release_enabled": true`. Close it (`false`) immediately afterward.

---

## 5. Rules & Specialized Skills

- Rules: [`.agent/rules/architecture.md`](.agent/rules/architecture.md) · [`.agent/rules/coding-standards.md`](.agent/rules/coding-standards.md) · [`.agent/rules/privacy_and_paths.md`](.agent/rules/privacy_and_paths.md) · [`.agent/rules/gpui-ui.md`](.agent/rules/gpui-ui.md)
- Skills:
  - [`snw-dev`](.agent/skills/snw-dev/SKILL.md) — build, test, debug, and icon workflows
  - [`snw-gpui`](.agent/skills/snw-gpui/SKILL.md) — GPUI Kit 1.1 imports, traits, theming, widget patterns
  - [`snw-windows-net`](.agent/skills/snw-windows-net/SKILL.md) — Win32 IP Helper, WLAN, ICMP, DPAPI, Registry safety
  - [`snw-security`](.agent/skills/snw-security/SKILL.md) — zeroize, DPAPI, URL validation, redaction, privacy audit
  - [`snw-semver`](.agent/skills/snw-semver/SKILL.md) — SemVer 2.0.0, Conventional Commits, version sync, release gate
  - [`snw-ci`](.agent/skills/snw-ci/SKILL.md) — GitHub Actions CI/Release, cargo-deny, artifact integrity
