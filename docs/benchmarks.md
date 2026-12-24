# Benchmarks & Resource Usage — Speed Network Watch

Measured on Windows x64 (`rustc 1.99.0`, `[profile.release]`: `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, `strip = "debuginfo"`).

---

## 1. Hot-Path Microbenchmarks (`examples/bench_hotpath.rs`)

Command:
```powershell
cargo run --release -p speed-network-watch-app --example bench_hotpath
```

| Benchmark | Time / Iter | Iterations | Total Time | Notes |
| :--- | :---: | :---: | :---: | :--- |
| `classify_adapter (x69)` | `32.12 us` | `5,000` | `160.61 ms` | 69 simulated Windows adapters (Ethernet, Wi-Fi, VPN, Virtual, Loopback, Npcap) |
| `resolve_selection Auto (69 NICs)` | `0.36 us` | `10,000` | `3.61 ms` | Default-route + physical transport priority + VPN/virtual exclusion |
| `RateTracker::update steady (69 NICs)` | `10.26 us` | `10,000` | `102.63 ms` | Post-review in-place `HashMap` reuse (zero steady-state key clones) |
| `format_speed + format_bytes_iec` | `0.38 us` | `20,000` | `7.52 ms` | Auto bit-prefix + IEC byte formatting |
| `DataPlanUsage alert check` | `0.03 us` | `20,000` | `686.90 us` | Fire-once quota threshold evaluation |
| `qr_png_bytes` | `809.85 us` | `200` | `161.97 ms` | Pure-Rust Wi-Fi QR PNG encoding |
| `Win32 GetIfTable2 snapshot (live)` | `1,417.33 us` (`1.42 ms`) | `200` | `283.47 ms` | Live OS call (`69` adapters, `32` Up); `0.14%` of a `1 s` tick budget |

---

## 2. Binary Footprint & Live Runtime Resources

Measured on `target\release\speed-network-watch.exe`:

| Metric | Measured Value | Notes |
| :--- | :--- | :--- |
| Release executable size | **`20,498,432` B (`19.55 MB`)** | Single native binary; zero Electron / WebView2 / `.NET` / OpenSSL DLLs |
| Headless `--self-test` wall time | **`914 ms`** | Includes `250 ms` delta sleep, `GetIfTable2`, `network_info`, `wifi_status`, `sysinfo` |
| Live WorkingSet RAM (3 s after launch, `--no-widget`) | **`72.96 MB`** | GPUI D3D11 dashboard window + tray + background workers |
| Live Private Memory (3 s after launch, `--no-widget`) | **`76.36 MB`** | Includes D3D11 / DirectWrite allocations |
| Cumulative CPU (first 3 s incl. startup) | **`0.50 s`** | Startup + D3D11 init + initial NIC/Wi-Fi/NetInfo snapshots |
| Thread count | **`46`** | GPUI / D3D11 / executor pool + `snw-sampler` + `snw-processes` + `snw-tray` |
| Handle count | **`591`** | Live GUI process |

> **Honesty note:** Steady-state 24-hour soak testing and floating-widget GPU overlay timing on multi-monitor DPI setups have not yet been executed headlessly.
