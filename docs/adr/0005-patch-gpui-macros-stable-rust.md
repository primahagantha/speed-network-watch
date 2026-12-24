# ADR 0005: Local Patch for `gpui-macros` / `gpui-pre-macros` on Stable Rust

- **Status**: Accepted
- **Date**: 2026-12-24
- **Status Check**: Remove once upstream publishes a stable-compatible `gpui-macros` / `gpui-pre-macros` release.

## Context

`gpui-macros 0.3.0` and `gpui-pre-macros 0.3.16` call unstable `str::trim_prefix` inside `derive_inspector_reflection.rs`, causing compilation failure on stable `rustc` (even though the workspace targets `channel = "stable"` in `rust-toolchain.toml`).

## Decision

Vendor minimal `[patch.crates-io]` copies under:
- `patches/gpui/` (`gpui 0.3.0`)
- `patches/gpui-macros/` (`gpui-macros 0.3.0`)
- `patches/gpui-pre-macros/` (`gpui-pre-macros 0.3.16`)

In `src/derive_inspector_reflection.rs` (line 169 in both macro crates), replace unstable `line.trim_prefix(' ')` with stable:

```rust
let line = line.strip_prefix(' ').unwrap_or_else(|| line.as_str());
```

## Consequences

- The workspace compiles cleanly on stable Rust without nightly flags or `RUSTC_BOOTSTRAP`.
- Original `LICENSE-APACHE` files are preserved verbatim inside each patched crate.
- When upgrading `gpui-kit`, test removing the `[patch.crates-io]` block in `Cargo.toml` and delete `patches/` as soon as upstream fixes the call.
