# Architecture

Speed Network Watch is a single-process native Rust and GPUI desktop app for Windows 10 (1809+) and Windows 11 x64.

## 1. Crate DAG and Isolation Rules

Dependencies flow strictly downward, with zero circular edges and zero upward imports:

```mermaid
flowchart TD
    app["speed-network-watch-app (bin: speed-network-watch.exe)"]
    ui["speed-network-watch-ui (#![forbid(unsafe_code)])"]
    services["speed-network-watch-services (#![forbid(unsafe_code)])"]
    platform["speed-network-watch-platform (Win32 FFI boundary)"]
    core["speed-network-watch-core (#![forbid(unsafe_code)])"]

    app --> ui
    app --> services
    app --> platform
    app --> core
    ui --> core
    services --> core
    platform --> core
```

| Crate | Responsibility | Unsafe Allowed? | `windows` Crate? |
| :--- | :--- | :---: | :---: |
| `speed-network-watch-core` | Pure domain logic: adapter classification/selection, rate math (`u64` bytes/s), units, validated settings schema, data plan & billing dates, quality/bufferbloat scoring, speed test state machine, Wi-Fi QR formatting, `SecretString` (`zeroize`), bilingual `i18n` (`id`/`en`). | **Forbidden** | **No** |
| `speed-network-watch-platform` | Windows API boundary: IP Helper (`GetIfTable2`, `GetBestInterface`, `GetAdaptersAddresses`, `GetNetworkParams`), ICMP (`IcmpSendEcho2`), WLAN AutoConfig (`wlanapi.dll`), DPAPI (`CryptProtectData`/`CryptUnprotectData`), HKCU Run autostart. Non-Windows builds expose graceful `UnsupportedOs` stubs. | **Yes** (`// SAFETY:` required) | **Yes** (`cfg(windows)`) |
| `speed-network-watch-services` | Worker orchestration & persistence: config/env boundary (`config.rs`), atomic JSON store + `.bak` recovery, sampling loop, HTTP speed test engine (Tokio + `reqwest` Schannel), usage/test history, `sysinfo` process snapshot, QR PNG export. | **Forbidden** | **No** |
| `speed-network-watch-ui` | GPUI Kit views: `DashboardView` (14 sections), `FloatingWidgetView`, shared `AppState` view-model entity, theme tokens, reusable components (sparklines, badges, stat cards, progress bars, QR matrix), `UiCommand` events. | **Forbidden** | **No** |
| `speed-network-watch-app` | Single Windows executable: CLI (`clap`), redacted daily logging (`tracing-appender`, max 14 files), panic crash capture (`crashes/`, max 20 files) with opt-in GitHub issue URL builder, single-instance guard, Win32 tray icon + close-to-tray, GPUI event loop, worker thread wiring, resource embedding (`build.rs`). | Shell files only (`// SAFETY:`) | **Yes** (`cfg(windows)`) |

---

## 2. Threading & Communication Model

- **GPUI Main Thread**: Owns window lifecycle, `AppState` entity, rendering, and input dispatch. **Never** blocks on disk I/O, network sockets, ICMP timeouts, WLAN enumeration, or process scans.
- **Sampler Worker Thread**: Polls `NicSource::snapshot()` at `refresh_interval_ms` (snapped to `500 / 1000 / 2000 ms`), computes deltas in `speed-network-watch-core::rate`, updates rolling history and data-plan counters, and emits lightweight owned ticks over `crossbeam-channel`.
- **Speed Test Runtime (Scoped Tokio)**: Spawned lazily or on a dedicated worker thread using minimal Tokio features (`rt`, `time`, `sync`, `net`, `io-util`, `macros`) + `tokio-util` cancellation token. Streams `SpeedTestProgress` and final `SpeedTestResult` back via channel.
- **On-Demand OS Workers**: ICMP ping, WLAN status, Network Info, process list refresh, and report/QR exports execute off the UI thread and return owned snapshots.
- **Locking Rule**: Use `parking_lot` primitives only for short in-memory state updates. Never hold a lock across `.await`, channel send, HTTP request, Win32 call, or file write.

---

## 3. Data & Configuration Layout

Resolved **exclusively** in `crates/speed-network-watch-services/src/config.rs`:

1. Explicit CLI flag / `SPEED_NETWORK_WATCH_CONFIG_DIR` env override.
2. Portable mode: `<exe_dir>/speed-network-watch-data/` when `<exe_dir>/speed-network-watch.portable` exists.
3. Default Windows path: `%APPDATA%\SpeedNetworkWatch` (or `$XDG_CONFIG_HOME/speed-network-watch` on Unix).

Inside the config directory:
- `settings.json` (atomic `.tmp` write + `.bak` recovery on parse failure)
- `usage.json` and `test-history.json` (local NIC counter deltas and max 200 speed test entries)
- `logs/` (daily rotating `tracing-appender` logs, max 14 files, redacted before disk write)
- `crashes/` (local redacted Markdown panic reports, max 20 files; never uploaded automatically)
- `exports/` (user-triggered plain-text summary reports)

---

## 4. Invariants

1. **Bytes/sec internally**: Every speed inside `core` is `u64` bytes per second. Conversion to bits (`bps`/`Mbps`) or binary IEC (`KiB/s`, `MiB/s`) occurs only in `core::units` at display time.
2. **Double-count prevention**: Default `Auto` mode selects the default-route physical interface and excludes VPN, filter-driver, loopback, and virtual adapters unless overridden.
3. **Zero paywalls, zero ads, zero telemetry**: There is no entitlement engine, no trial timer, no promotional scheduler, no WebView2, and no bandwidth-sharing integration.
4. **Honest Windows limits**: Per-process B/s requires ETW kernel tracing with Admin rights; the Active Process page explicitly discloses this and displays real CPU/RAM from `sysinfo`.
5. **Single `std::env::var` boundary**: Application config overrides are read only inside `speed-network-watch-services/src/config.rs`.
