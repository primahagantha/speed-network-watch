# Tech Stack Rationale

Every dependency in `Cargo.toml` is chosen for low footprint, zero DLL bloat, Windows-native reliability, and clean licensing. Versions reflect the audited `Cargo.lock`.

---

## 1. UI Framework: GPUI Kit (`gpui-kit 1.1.0`)

- **Components**: Upstream `gpui 0.3.0` (`gpui-pre` feature, NOT a prerelease fork), `gpui_platform_windows 0.3.0`, `gpui_renderer_d3d11 0.3.0` (Direct3D 11), `gpui-component 1.1.0`, `gpui-base 1.1.0`, and `gpui-kit-assets 1.1.0`.
- **Why over Electron / Tauri / WebView2**:
  - Zero Chromium or WebView2 runtime dependency.
  - Native GPU-accelerated rendering with sub-frame updates and crisp text via DirectWrite.
  - True single-binary Windows distribution with minimal idle RAM.
- **Why over egui / iced / WinForms**:
  - Rich flexbox layout engine (Taffy), retained view entities (`Entity<AppState>`), styled component library (`Button`, `Switch`, `Theme`), and battle-tested performance matching Zed Editor and `primahagantha/phonecam`.
- **Disabled features**: `gpui-fast`, `x11`, and `web-threads` are intentionally disabled so Windows compiles strictly the Win32 + D3D11 backend.
- **Local patch**: See [`docs/adr/0005-patch-gpui-macros-stable-rust.md`](adr/0005-patch-gpui-macros-stable-rust.md).

---

## 2. Windows Platform APIs: `windows 0.62.2`

- Version-aligned with `gpui 0.3.0` and `gpui-component 1.1.0` (never mix incompatible `windows` crate versions).
- Direct Win32 calls replace slow `cmd.exe` / `netsh` / `tracert` child-process popups:
  - `Win32_NetworkManagement_IpHelper` (`GetIfTable2`, `GetBestInterface`, `GetAdaptersAddresses`, `GetNetworkParams`, `IcmpSendEcho2`)
  - `Win32_NetworkManagement_WiFi` (`wlanapi.dll` native Wi-Fi status)
  - `Win32_Security_Cryptography` (DPAPI `CryptProtectData` / `CryptUnprotectData`)
  - `Win32_System_Registry` (`HKCU\...\Run` user-level autostart, zero Admin needed)
  - `Win32_UI_Shell` & `Win32_UI_WindowsAndMessaging` (system tray, floating always-on-top window, fullscreen detection)

---

## 3. Networking, Async & Concurrency

| Crate | Version | Why Chosen |
| :--- | :--- | :--- |
| `tokio` | `1.55.0` | Minimal features (`rt`, `time`, `sync`, `net`, `io-util`, `macros`) owned solely by speed-test / network workers, never `"full"`. |
| `tokio-util` | `0.7.20` | Clean `CancellationToken` support so users can cancel speed tests instantly. |
| `reqwest` | `0.13.5` | `default-features = false`, `features = ["native-tls"]` → **Windows Schannel** (`secur32.dll`). Zero OpenSSL DLLs, zero `aws-lc-sys` C builds, honors enterprise Windows root CAs. |
| `crossbeam-channel` | `0.5.17` | Fast lock-free/bounded message passing between workers and GPUI main thread. |
| `parking_lot` | `0.12.5` | Compact, fast, non-poisoning mutexes/rwlocks for short critical sections. |

---

## 4. Data, Diagnostics, Media & Security

| Crate | Version | Why Chosen |
| :--- | :--- | :--- |
| `serde` / `serde_json` | `1.0.230` / `1.0.157` | Ubiquitous, zero-boilerplate versioned JSON schemas with `#[serde(default)]`. |
| `sysinfo` | `0.40.5` | Minimal features (`system`) for real host CPU/RAM and active process metrics. |
| `jiff` | `1.1.1` | Modern, timezone/civil-date-safe replacement for legacy date crates (`CivilDate` billing cycles). |
| `qrcode` | `0.15.0` | Pure-Rust Wi-Fi QR matrix generation (zero external DLLs). |
| `image` | `0.25.10` | Minimal `png` feature for exporting QR codes and speed test result cards. |
| `zeroize` | `1.9.2` | Deterministic memory wiping for sensitive buffers (`SecretString`). |
| `thiserror` / `anyhow` | `2.0.24` / `1.0.105` | Typed errors in libraries; contextual error chains in `speed-network-watch-app`. |
| `tracing` ecosystem | `0.1.45` / `0.3.24` / `0.2.6` | Structured diagnostics with `env-filter` and daily rotating log files. |
| `clap` | `4.6.10` | Derive-based CLI flags (`--config-dir`, `--minimized`, etc.). |
| `dirs` | `6.0.0` | Standard `%APPDATA%` / XDG directory lookup. |
| `embed-resource` | `3.0.12` | Embeds `assets/icon.ico` + `VERSIONINFO` into `speed-network-watch.exe` without duplicating GPUI's `RT_MANIFEST`. |
| `tempfile` | `3.27.0` | Isolated filesystem tests without mutating user settings (dev-dependency). |

---

## 5. Build Profile & Tooling

- `[profile.release]`: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "debuginfo"`.
- **Unwind panic strategy (default)**, intentionally NOT `abort`, so a background worker panic triggers the local crash hook and does not strand a tray icon or corrupt `settings.json`.
- **Per-user NSIS installer (`scripts/installer.nsi`)**: compiles a zero-Admin Windows Setup EXE (`RequestExecutionLevel user`) installing to `%LOCALAPPDATA%\Programs\SpeedNetworkWatch`.
- **Zero-dependency Python scripts** under `scripts/` (stdlib only) for policy checks, version sync, icon generation, and release notes.
- **No external runtime deps**: `cargo-deny` (`deny.toml`) audits advisories, licenses, bans, and sources.
