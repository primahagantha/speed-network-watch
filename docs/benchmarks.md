# Benchmarks & Resource Usage

Measured on Windows x64 (`rustc 1.99.0`, `[profile.release]`: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "debuginfo"`).

## 1. Hot-Path Microbenchmarks

Reproduce with:

```powershell
cargo run --release -p speed-network-watch-app --example bench_hotpath
```

| Benchmark | Time / Iter | Iterations | Total Time | Notes |
| :--- | :---: | :---: | :---: | :--- |
| `classify_adapter (x69)` | `32.12 us` | `5,000` | `160.61 ms` | 69 simulated Windows adapters (Ethernet, Wi-Fi, VPN, Virtual, Loopback, Npcap) |
| `resolve_selection Auto (69 NICs)` | `0.36 us` | `10,000` | `3.61 ms` | Default-route + physical transport priority + VPN/virtual exclusion |
| `RateTracker::update steady (69 NICs)` | `10.26 us` | `10,000` | `102.63 ms` | In-place `HashMap` reuse (no steady-state key clones) |
| `format_speed + format_bytes_iec` | `0.38 us` | `20,000` | `7.52 ms` | Auto bit-prefix + IEC byte formatting |
| `DataPlanUsage alert check` | `0.03 us` | `20,000` | `686.90 us` | Fire-once quota threshold evaluation |
| `qr_png_bytes` | `809.85 us` | `200` | `161.97 ms` | Pure-Rust Wi-Fi QR PNG encoding |
| `Win32 GetIfTable2 snapshot (live)` | `1,417.33 us` (`1.42 ms`) | `200` | `283.47 ms` | Live OS call (`69` adapters, `32` Up); `0.14%` of a `1 s` tick budget |

## 2. Release Binary & Live Runtime Resources

Measured on the current `target\release\speed-network-watch.exe`:

| Metric | Latest Measured Value | Previous Baseline | Notes |
| :--- | :--- | :--- | :--- |
| Release executable size | **`20,815,360` B (`19.85 MB`)** | `19.55 MB` | Includes crash reporting, log redaction, IPv6 lookup, redesigned UI |
| Forbidden / bundled runtime DLLs | **`0` (`FORBIDDEN_DLLS=False`)** | `0` | Verified via `dumpbin /dependents` (Windows OS DLLs only) |
| Headless `--self-test` wall time | **`872 ms`** | `914 ms` | Includes `250 ms` delta sleep, `GetIfTable2`, `network_info`, `wifi_status`, `sysinfo` |
| Live WorkingSet RAM (3 s, `--no-widget`) | **`68.39 MB`** | `72.96 MB` | GPUI D3D11 dashboard + tray + background workers |
| Live Private Memory (3 s, `--no-widget`) | **`75.18 MB`** | `76.36 MB` | Includes D3D11 and DirectWrite allocations |
| Cumulative CPU (first 3 s incl. startup) | **`0.39 s`** | `0.50 s` | Startup + D3D11 init + initial NIC/Wi-Fi/NetInfo snapshots |
| Thread count | **`46`** | `46` | GPUI / D3D11 / executor pool + `snw-sampler` + `snw-processes` + `snw-tray` |
| Handle count | **`591`** | `591` | Live GUI process |

> Note: 24-hour soak testing and multi-monitor DPI overlay timing on the floating widget have not yet been executed headlessly.
