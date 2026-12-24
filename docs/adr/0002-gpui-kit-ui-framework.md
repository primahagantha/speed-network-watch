# ADR 0002: GPUI Kit (`gpui 0.3.0` + `gpui-component 1.1.0`) for UI

- **Status**: Accepted
- **Date**: 2026-12-24

## Context

The app needs a crisp, low-overhead floating desktop widget and a 14-page dashboard on Windows 10/11 without bundling Chromium, WebView2, or a .NET runtime.

## Decision

Adopt **`gpui-kit = "1.1.0"`** with `default-features = false` and `features = ["gpui-pre", "component", "assets"]`:
- `gpui-pre` selects upstream **GPUI 0.3.0** (`gpui_platform_windows` + `gpui_renderer_d3d11`).
- `component` brings `gpui-component 1.1.0` (`Button`, `Switch`, `Theme`) and `gpui-base 1.1.0` (`Disableable`).
- `assets` bundles Lucide icons (`gpui-kit-assets 1.1.0`).
- `gpui-fast`, `x11`, and `web-threads` remain **disabled** so Windows compiles strictly the Win32 + Direct3D 11 backend.
- `windows` is pinned to `0.62` to align with GPUI 0.3.0 and avoid duplicate conflicting Windows crate trees in direct dependencies.

## Consequences

- Hardware-accelerated D3D11 UI with native DirectWrite typography and Taffy flexbox layout.
- Consistent developer ergonomics across sibling Rust desktop projects (`primahagantha/phonecam`).
- Requires a small local patch on stable rustc (`ADR 0005`) until upstream releases a patched `gpui-macros`.
