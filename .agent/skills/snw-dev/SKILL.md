---
name: snw-dev
description: Developer workflow for building, testing, linting, regenerating brand icons, and debugging Speed Network Watch.
---

# Speed Network Watch — Dev Workflow Skill

## Quick Commands

```powershell
# Compile-check all crates & tests
cargo ck

# Fast pure-crate tests (core, platform, services)
cargo pure-test

# Full workspace test suite
cargo test --workspace

# Lint & formatting gates
cargo fmt --all -- --check
cargo ci-gate

# Policy & version-sync gates
python scripts/check-policy.py
python scripts/check-version-sync.py

# Regenerate vector & raster icons (no pip deps)
python scripts/generate-icons.py

# Optimized release build
cargo build --release -p speed-network-watch-app --bin speed-network-watch
```

## Runtime Env Overrides (for local testing)

```powershell
$env:SPEED_NETWORK_WATCH_CONFIG_DIR = (Join-Path $env:TEMP "snw-dev-config")
$env:SPEED_NETWORK_WATCH_SPEEDTEST_BASE_URL = "http://127.0.0.1:8080"
$env:RUST_LOG = "debug"
```

## Crate Routing Guide

| Task | Crate |
| :--- | :--- |
| Units, adapter filtering, data plan math, quality/bufferbloat, i18n, settings validation | `crates/speed-network-watch-core` |
| Win32 NIC counters, ping, WLAN, Network Info, DPAPI, HKCU Run autostart | `crates/speed-network-watch-platform` |
| Config dir/env overrides, atomic JSON store, speed test HTTP worker, history, processes, QR PNG | `crates/speed-network-watch-services` |
| Dashboard pages, floating widget, theme tokens, reusable GPUI widgets | `crates/speed-network-watch-ui` |
| `main.rs`, CLI (`clap`), tracing setup, Win32 tray icon, global hotkeys, single-instance guard | `crates/speed-network-watch-app` |

## Debugging Checklist

1. Check `cargo ck` before touching unrelated crates.
2. Verify `assets/icon.ico` exists before running Windows builds (`build.rs` embeds it).
3. Never write scratch files into the workspace root or AI session folders — use `tempfile::tempdir()` or `SPEED_NETWORK_WATCH_ARTIFACT_DIR`.
