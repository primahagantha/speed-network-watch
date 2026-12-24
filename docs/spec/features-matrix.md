# Feature Parity Matrix — Speed Network Watch

Honest status tracker mapping [`product-spec.md`](product-spec.md) to the actual workspace crates. Update as features land.

| Feature | `core` | `platform` | `services` | `ui` | `app` | Notes |
| :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| Domain units (bytes/s, auto/fixed, bits/bytes) | Done | - | - | Wired | Done | Tested in `core::units` |
| Adapter classification & Auto/Manual/All + VPN exclusion | Done | Done | Wired | Wired | Done | Win32 `GetIfTable2` + `GetBestInterface`; UP-only filter + Copy MAC in UI |
| Bilingual i18n (`id` / `en`) | Done | - | - | Wired | Done | Keyed `StrKey` table + `t()` helper; zero em dashes in UI copy |
| Validated settings schema + atomic `.bak` store | Done | - | Done | Wired | Done | `config.rs` single env boundary |
| Floating widget (TwoRow/OneRow/Mini, indicators, colors, sparkline) | Done | - | - | Wired | Done | Dynamic `always_on_top`, `lock_position`, `show_units`, `sparkline`, DWM drag |
| Dashboard instrument readout & dual sparklines | Done | - | Wired | Wired | Done | Graphite Carbon / Calibrated Paper palettes (33/33 WCAG AA verified); 60-sample traces |
| Speed test engine (Cloudflare / override URL + cancel) | Done | - | Done | Wired | Done | Distinct finished DL/UL readouts, cancellation, HTTP 429 handling |
| Test history (max 200, local JSON, export) | Done | - | Done | Wired | Done | Immediate UI sync on clear + TXT export |
| Usage stats (local NIC counters, daily rollup) | Done | - | Done | Wired | Done | In-memory tracker reset synced via `clear_usage_seq` |
| Data plan (monthly limit, billing day, all thresholds) | Done | - | Wired | Wired | Done | `50/75/90/100%` + custom free |
| WiFi status (`wlanapi.dll`) & SSID-only QR | Done | Done | Wired | Wired | Done | Copy BSSID, 4-module quiet-zone SSID QR (no password read) |
| Network info (hostname, OS, adapter, IPv4, IPv6, gateway, DNS) | - | Done | - | Wired | Done | `GAA_FLAG_INCLUDE_GATEWAYS` + `AF_UNSPEC` IPv6; Copy row & Copy All |
| Network interface table | Done | Done | - | Wired | Done | Distinct tabular telemetry view with Total/UP/Default summary & UP filter |
| Active process (real CPU/RAM via `sysinfo`) | - | - | Done | Wired | Done | Honest ETW limitation disclosure |
| Network tools: Native ICMP Ping (`IcmpSendEcho2`) | Done | Done | - | Wired | Done | Dynamic detected Default Gateway target + accurate button label |
| Network tools: Quality & Bufferbloat grading | Done | - | - | Wired | Done | Bilingual labels (no debug enums); waits for real ping instead of 0 ms |
| Stop Watch & TXT export | - | - | - | Wired | Done | Tracks real elapsed time and DL/UL bytes per run and lap |
| System tray, single-instance, close-to-tray, CLI | - | - | - | - | Done | `tray.rs`, `win32.rs`, `cli.rs`, `--self-test` verified |
| Logging, redaction, panic reports & opt-in GitHub issue reporting | - | - | - | Wired | Done | Redacted 14-day rotating logs, max 20 local crash files, repo-scoped URL |
| Autostart (`HKCU\...\Run`, zero Admin) | - | Done | - | Wired | Done | Synced from `SaveSettings` in `runtime.rs` |
| DPAPI `protect`/`unprotect` + `zeroize` `SecretString` | Done | Done | - | - | Pending | Ready for sensitive local storage |
| Screen Capture (PNG/JPEG/BMP, multi-monitor) | - | - | - | - | Pending | Planned after core desktop shell lands |
| NSIS installer + portable ZIP | - | - | - | - | Partial | Portable ZIP in hardened `release.yml`; `installer.nsi` planned |
