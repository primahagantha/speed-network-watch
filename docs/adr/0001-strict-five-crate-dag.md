# ADR 0001: Strict Five-Crate Directed Acyclic Graph

- **Status**: Accepted
- **Date**: 2026-12-24

## Context

Desktop monitoring tools often mix UI widgets, Win32 FFI, network I/O, and unit math into a single crate. That makes tests slow or Windows-only, spreads `unsafe` blocks across the codebase, and lets UI handlers accidentally block on sockets or disk writes.

## Decision

Split **Speed Network Watch** into five crates with a strict DAG:

1. `speed-network-watch-core` — pure deterministic domain logic (`#![forbid(unsafe_code)]`, zero OS/network/UI crates).
2. `speed-network-watch-platform` — sole Windows API / FFI crate (`windows 0.62`, `// SAFETY:` on every `unsafe` item, `UnsupportedOs` stubs off-Windows).
3. `speed-network-watch-services` — async workers, config/env boundary, atomic persistence, HTTP speed tests, `sysinfo`, QR PNG export (`#![forbid(unsafe_code)]`).
4. `speed-network-watch-ui` — GPUI Kit views and shared `AppState` view-model (`#![forbid(unsafe_code)]`, zero `windows::` imports).
5. `speed-network-watch-app` — single executable wiring CLI, tracing, tray icon, hotkeys, workers, and GPUI runtime.

Allowed edges: `core` ← `{platform, services, ui}` ← `app`.

## Consequences

- Domain logic (31+ tests) and services (12+ tests) build and run on Linux CI without Windows or a GPU.
- `scripts/check-policy.py` enforces `#![forbid(unsafe_code)]` and zero `windows::` imports in pure crates automatically.
- Adding a new feature may touch 2–4 crates cleanly, keeping boundaries explicit and reviewable.
