# Third-Party Notices & Licenses

**Speed Network Watch** is dual-licensed under the **MIT License** or **Apache License, Version 2.0** (see [`LICENSE`](LICENSE), [`LICENSE-MIT`](LICENSE-MIT), and [`LICENSE-APACHE`](LICENSE-APACHE)).

Every dependency below was audited from `cargo metadata --format-version 1`. Run `cargo metadata --format-version 1` or `cargo deny check licenses` to re-verify after updating `Cargo.lock`.

---

## 1. Local Patched Crates (`patches/`)

The workspace carries local `[patch.crates-io]` copies strictly to fix stable Rust compilation:

- **`gpui` (`0.3.0`)**, **`gpui-macros` (`0.3.0`)**, **`gpui-pre-macros` (`0.3.16`)** — **Apache-2.0** (Zed Industries).
  - Modification: replaced unstable `str::trim_prefix` in `derive_inspector_reflection.rs` with stable `str::strip_prefix` (`patches/gpui-macros/src/derive_inspector_reflection.rs`, `patches/gpui-pre-macros/src/derive_inspector_reflection.rs`), plus workspace-compatible manifests.
  - Original license text retained in `patches/*/LICENSE-APACHE`.
  - See [`docs/adr/0005-patch-gpui-macros-stable-rust.md`](docs/adr/0005-patch-gpui-macros-stable-rust.md).

---

## 2. Primary Direct Dependencies

| Crate | Version | License | Role |
| :--- | :--- | :--- | :--- |
| `gpui-kit` | `1.1.0` | `Apache-2.0` | UI facade (`gpui-pre`, `component`, `assets`) |
| `gpui-base` | `1.1.0` | `Apache-2.0` | Component traits (`Disableable`, etc.) |
| `gpui-component` | `1.1.0` | `Apache-2.0` | Styled controls (`Button`, `Switch`, `Theme`) |
| `gpui-kit-assets` | `1.1.0` | `Apache-2.0` | Bundled Lucide icon assets |
| `gpui_platform_windows` | `0.3.0` | `Apache-2.0` | Win32 platform backend |
| `gpui_renderer_d3d11` | `0.3.0` | `Apache-2.0` | Direct3D 11 GPU renderer |
| `windows` | `0.62.2` | `MIT OR Apache-2.0` | IP Helper, WLAN, ICMP, DPAPI, Registry, Shell |
| `tokio` / `tokio-util` | `1.55.0` / `0.7.20` | `MIT` | Scoped async runtime for speed test workers |
| `reqwest` | `0.13.5` | `MIT OR Apache-2.0` | HTTP client (`native-tls` → Windows Schannel) |
| `native-tls` / `schannel` | `0.2.18` / `0.1.31` | `MIT OR Apache-2.0` / `MIT` | OS-native TLS without OpenSSL DLLs |
| `serde` / `serde_json` | `1.0.230` / `1.0.157` | `MIT OR Apache-2.0` | Versioned JSON settings and history persistence |
| `crossbeam-channel` | `0.5.17` | `MIT OR Apache-2.0` | Bounded worker ↔ UI message channels |
| `parking_lot` | `0.12.5` | `MIT OR Apache-2.0` | Lightweight mutexes/rwlocks |
| `sysinfo` | `0.40.5` | `MIT` | Process CPU/RAM & host metrics |
| `jiff` | `1.1.1` | `Unlicense OR MIT` | Civil dates and timestamps |
| `qrcode` | `0.15.0` | `MIT OR Apache-2.0` | Pure-Rust Wi-Fi QR encoding |
| `image` | `0.25.10` | `MIT OR Apache-2.0` | PNG export for QR codes & result cards |
| `zeroize` | `1.9.2` | `Apache-2.0 OR MIT` | Zero-on-drop sensitive buffers (`SecretString`) |
| `anyhow` / `thiserror` | `1.0.105` / `2.0.24` | `MIT OR Apache-2.0` | Application context & typed crate errors |
| `tracing` / `tracing-subscriber` / `tracing-appender` | `0.1.45` / `0.3.24` / `0.2.6` | `MIT` | Structured logging with daily rotation |
| `clap` | `4.6.10` | `MIT OR Apache-2.0` | CLI flag parsing |
| `dirs` | `6.0.0` | `MIT OR Apache-2.0` | OS config/data directory resolution |
| `embed-resource` | `3.0.12` | `MIT` | Windows `.ico` + `VERSIONINFO` resource embedding |
| `tempfile` | `3.27.0` | `MIT OR Apache-2.0` | Isolated test directories (dev-dependency) |

---

## 3. Notable Transitive Licenses

### MPL-2.0 (unmodified crates.io packages)
- `dwrote` (`0.11.5`) — DirectWrite bindings pulled in transitively by `gpui`.
- `option-ext` (`0.2.0`) — Option helper pulled in transitively by `dirs-sys`.
- `cbindgen` (`0.28.0`, `0.29.4`) — Build-time generator only (not linked into shipped binaries).

### ISC, Zlib & BSL-1.0 (permissive transitive crates)
- **ISC**: `inotify` (`0.11.5`), `inotify-sys` (`0.1.8`), `libloading` (`0.8.9`), `rustls-webpki` (`0.103.17`), `untrusted` (`0.9.0`).
- **Zlib**: `foldhash` (`0.2.0`), `slotmap` (`1.1.1`), `zlib-rs` (`0.6.10`).
- **BSL-1.0**: `xxhash-rust` (`0.8.21`).

No GPL, LGPL, AGPL, or proprietary binary SDKs (no OpenSSL DLLs, no WebView2 runtime, no Infatica SDK) are linked or redistributed.
