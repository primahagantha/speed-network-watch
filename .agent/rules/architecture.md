# Rule: Architecture Boundaries

1. **Five-Crate DAG**: `speed-network-watch-core` ← `{speed-network-watch-platform, speed-network-watch-services, speed-network-watch-ui}` ← `speed-network-watch-app`.
2. **Never invert edges**: `ui` must never depend on `platform` or `services`; `services` must never depend on `platform` or `ui`; `core` depends only on pure crates (`serde`, `zeroize`, `thiserror`).
3. **Pure-crate guards**: `core`, `services`, and `ui` must always keep `#![forbid(unsafe_code)]` at the top of `src/lib.rs` and contain zero `windows::` imports.
4. **No duplicate `RT_MANIFEST`**: `crates/speed-network-watch-app/build.rs` embeds icon + `VERSIONINFO` only. GPUI 0.3.0 already embeds `asInvoker` + `PerMonitorV2` manifest.
5. **Preserve unwind panic strategy**: Never set `panic = "abort"` in `[profile.release]`; background worker panics must not strand tray icons or tear `settings.json`.
6. **Single `std::env::var` boundary**: Config env vars are read only in `crates/speed-network-watch-services/src/config.rs`. Tests inject lookup closures (`BTreeMap`) instead of mutating process env.
7. **Zero bloat & anti-gimmick**: Do not add WebView2, Electron, OpenSSL, `aws-lc-sys`, paywalls, trial timers, promo redirects, telemetry, or Infatica-style SDKs.
