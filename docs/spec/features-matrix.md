# Feature Parity Matrix: Speed Network Watch

Honest status tracker mapping [`product-spec.md`](product-spec.md) to the actual workspace crates across `v0.2`, `v0.3`, and `v0.4` workstreams. Update rows only when code merges and tests pass.

## Legend

- **Done**: Shipped on `master` (v0.2 / v0.3).
- **Wired**: Implemented and connected across crate boundary.
- **v0.4**: In active v0.4 development branch (pending merge & verification).
- **Planned**: Designed, not yet implemented.
- **Admin-locked (Windows OS)**: Unavailable without elevation / kernel access; explicitly disclosed in the UI rather than faked.

## Core Monitoring, Diagnostics & Shell

| Feature | Release | `core` | `platform` | `services` | `ui` | `app` | Notes |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :--- |
| Domain units (`u64` bytes/s internally, auto/fixed bits/bytes/IEC/SI) | v0.2 | Done | - | - | Wired | Done | Unit-tested in `core::units` |
| Adapter classification & Auto/Manual/All + VPN/WFP/QoS filter exclusion | v0.2 / v0.3 | Done | Done | Wired | Wired | Done | `GetIfTable2` + `GetBestInterface`; `FilterDriver` excluded to stop double-counting; concise header label |
| Bilingual i18n (`id` / `en`) | v0.2 / v0.3 | Done | - | - | Wired | Done | Keyed `StrKey` table + `t()` helper; plain everyday copy |
| Validated settings schema + atomic `.bak` store + `save_lock` | v0.2 / v0.3 | Done | - | Done | Wired | Done | `config.rs` single env boundary; PID+seq temp filenames prevent resize save races |
| Atomic `.bak` recovery for `usage.json`, `test-history.json`, `outages.json` | v0.4 | - | - | v0.4 | - | - | Mirrors `settings_store.rs` corrupt-file fallback |
| Floating widget (6 base shapes, 6 themes, drag, resize, `Ctrl+Wheel`, click-through, fullscreen auto-hide) | v0.2 / v0.3 | Done | - | - | Wired | Done | Frameless `WS_POPUP`, `SetWindowRgn`, `scale_percent` 70-150%, `WS_EX_TRANSPARENT`, `SHQueryUserNotificationState`, `Ctrl+Alt+W` |
| 14 built-in widget shapes + Custom JSON shapes (`<config_dir>/shapes/*.json`) | v0.4 | v0.4 | - | v0.4 | v0.4 | v0.4 | Schema doc in [`docs/customization/custom-shapes.md`](../customization/custom-shapes.md); starter JSONs in `examples/shapes/` |
| 12+ built-in app skins + Custom JSON themes (`<config_dir>/themes/*.json`) | v0.4 | v0.4 | - | v0.4 | v0.4 | v0.4 | Schema doc in [`docs/customization/custom-themes.md`](../customization/custom-themes.md); WCAG AA >= 4.5:1 guidance |
| Dashboard instrument readout & 48-slot charts | v0.2 / v0.3 | Done | - | Wired | Wired | Done | Graphite Carbon / Calibrated Paper (WCAG AA verified); responsive `900x680` layout |
| Speed test engine (HTTP + cancel + DNS/TTFB/PoP/min-avg-max-p95/jitter/loss/dual bufferbloat) | v0.2 / v0.3 | Done | - | Done | Wired | Done | Cloudflare public endpoints (or override URL); DL + UL loaded latency (A-F) and CSV export |
| Test history (max 200, local JSON, TXT & formula-safe CSV export) | v0.2 / v0.3 | Done | - | Done | Wired | Done | Instant UI sync on clear; RFC 4180 CSV neutralization |
| Usage stats (Windows Total, Hourly, Daily, Per-Connection, 30-day estimate, CSV) | v0.2 | Done | - | Done | Wired | Done | `GetIfTable2` cumulative + local NIC deltas; decimal `KB`/`MB`/`GB` labels |
| Data plan (monthly limit, billing day, fire-once alerts) | v0.2 | Done | - | Wired | Wired | Done | `500 GB` / `1 TB` decimal presets; unlimited (`0`) supported |
| Active Connections (TCP/UDP Netstat mapped to PID name) | v0.2 | Done | Done | Wired | Wired | Done | `GetExtendedTcpTable` / `GetExtendedUdpTable`, no Admin, `All`/`TCP`/`UDP`/`Established` filters |
| Active Process (real CPU/RAM via `sysinfo`) | v0.2 | - | - | Done | Wired | Done | Live per-process B/s requires kernel ETW + Admin (disclosed honestly below) |
| Network tools: Native ICMP Ping (`IcmpSendEcho2`) + custom targets + Traceroute + DNS Benchmark | v0.2 / v0.4 | Done | Done | - | Wired | Done | Dynamic Default Gateway target; TTL 1-20 trace; RFC 1035 UDP/53 timer; v0.4 adds validated custom ping targets (max 12) |
| Router-vs-ISP Health Check & Outage Log | v0.2 | Done | Done | Done | Wired | Done | Parallel gateway vs `1.1.1.1` probe + persistent `outages.json` |
| Wi-Fi status (`wlanapi.dll`) & SSID-only QR | v0.2 | Done | Done | Wired | Wired | Done | Copy BSSID, ISO 4-module quiet-zone SSID QR; never reads passwords silently |
| Wi-Fi Channel Analyzer (2.4 / 5 / 6 GHz + PHY + RSSI + diagnostic note) | v0.2 / v0.4 | Done | v0.4 | - | v0.4 | v0.4 | `WlanScan` + `WlanGetAvailableNetworkList` + `WlanGetNetworkBssList`; zero `netsh` popups |
| Saved Wi-Fi Profiles + explicit Show Password (`WLAN_PROFILE_GET_PLAINTEXT_KEY`) | v0.4 | v0.4 | v0.4 | - | v0.4 | v0.4 | Explicit user click only; `SecretString` + `zeroize` before free; never logged |
| Passive LAN Device Scanner (`GetIpNetTable2` + offline OUI vendor lookup) | v0.2 | Done | Done | - | Wired | Done | Offline IEEE OUI lookup + `New` device tagging |
| Network info (hostname, OS, adapter, IPv4, IPv6, gateway, DNS) | v0.2 | - | Done | - | Wired | Done | `GAA_FLAG_INCLUDE_GATEWAYS` + `AF_UNSPEC` IPv6; Copy row & Copy All |
| Network interface table | v0.2 | Done | Done | - | Wired | Done | Total/UP/Default summary & UP-only filter |
| Stop Watch & TXT export | v0.2 | - | - | - | Wired | Done | Live DL/UL bytes + lap splits |
| Activity Log page, redacted rotating logs, panic reports & opt-in GitHub reporting | v0.2 / v0.3 | - | - | - | Wired | Done | `Page::Logs` with level counts, 14-day logs, max 20 crash files, strict repo-origin URL guard |
| System tray, shared bilingual right-click menu, single-instance, CLI (`--self-test`) | v0.2 / v0.3 | - | - | - | - | Done | Widget Theme / App Theme submenus; `--config-dir` scoped mutex |
| Autostart (`HKCU\...\Run`, zero Admin) | v0.2 | - | Done | - | Wired | Done | Synced from `SaveSettings` |
| Battery Saver auto-switch (`GetSystemPowerStatus`) & Taskbar dock option | v0.4 | v0.4 | v0.4 | - | v0.4 | v0.4 | Auto-slows polling when on battery without Admin |
| DPAPI `protect`/`unprotect` + `zeroize` `SecretString` | v0.2 | Done | Done | - | - | Planned | Infrastructure ready; fail-closed contract |
| NSIS per-user installer + portable ZIP + `SHA256SUMS.txt` | v0.2 / v0.3 | - | - | - | - | Done | `scripts/installer.nsi` (no UAC prompt) + GitHub Actions release pipeline |
| Code signing (SignPath Foundation Authenticode) | Planned | - | - | - | - | Planned | Pre-1.0 builds ship unsigned; see [`docs/distribution.md`](../distribution.md) |
| WinGet / Scoop package publishing | Planned | - | - | - | - | Planned | Manifest templates ready under `packaging/` |
| Manual opt-in update check (no silent ping) | Planned | - | - | - | - | Planned | Design documented in [`docs/distribution.md`](../distribution.md) |
| Screen Capture (PNG/JPEG/BMP, multi-monitor) | Planned | - | - | - | - | Planned | Deferred behind core networking & customization |

## Explicit Windows OS / Admin-Locked Disclosures

Speed Network Watch runs as a standard user (`asInvoker`) with **no mandatory Administrator elevation**. Two Windows telemetry sources cannot be read without elevated privileges or kernel drivers and are intentionally disclosed instead of mocked:

1. **Live per-process network bandwidth (B/s per app)**: Windows requires kernel Event Tracing for Windows (ETW, `Microsoft-Windows-Kernel-Network`) running as Administrator to attribute live bytes/sec per PID. The **Active Process** page shows real CPU % and resident RAM via `sysinfo` and directs users to the Dashboard for accurate total adapter throughput.
2. **30-day per-app historical usage (`SRUDB.dat`)**: Windows stores System Resource Usage Monitor (SRUM) per-application network history in `%SystemRoot%\System32\sru\SRUDB.dat`, which is locked to `SYSTEM` / Administrator accounts. **Usage Stats** reports real cumulative Windows adapter totals (`GetIfTable2`) alongside local NIC delta rollups tracked while the app runs.

## Related Docs

- [`product-spec.md`](product-spec.md): clean-room behavioral spec
- [`../customization/custom-shapes.md`](../customization/custom-shapes.md): custom widget shape JSON schema
- [`../customization/custom-themes.md`](../customization/custom-themes.md): custom app theme JSON schema
- [`../distribution.md`](../distribution.md): signing, WinGet, Scoop, and update-check plan
