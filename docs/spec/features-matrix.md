# Feature Parity Matrix — Speed Network Watch

Honest status tracker mapping [`product-spec.md`](product-spec.md) to the actual workspace crates. Update as features land.

| Feature | `core` | `platform` | `services` | `ui` | `app` | Notes |
| :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| Domain units (bytes/s, auto/fixed, bits/bytes) | Done | - | - | Wired | Done | Tested in `core::units` |
| Adapter classification & Auto/Manual/All + VPN exclusion | Done | Done | Wired | Wired | Done | Win32 `GetIfTable2` + `GetBestInterface`; UP-only filter + Copy MAC in UI |
| Bilingual i18n (`id` / `en`) | Done | - | - | Wired | Done | Keyed `StrKey` table + `t()` helper; zero em dashes in UI copy |
| Validated settings schema + atomic `.bak` store | Done | - | Done | Wired | Done | `config.rs` single env boundary |
| Floating widget (6 shapes, 6 color themes, corners, opacity, preview) | Done | - | - | Wired | Done | Frameless `WS_POPUP` + `SetWindowRgn` clip, drag anywhere, double-click Home, right-click menu, fullscreen auto-hide |
| Dashboard instrument readout & 48-slot charts | Done | - | Wired | Wired | Done | Graphite Carbon / Calibrated Paper (`theme.tokens` synced, WCAG AA verified); sidebar icons + left accent |
| Speed test engine (public HTTP / override URL + cancel) | Done | - | Done | Wired | Done | Plain-language UI, distinct finished DL/UL readouts, cancellation, HTTP 429 handling |
| Test history (max 200, local JSON, export) | Done | - | Done | Wired | Done | Immediate UI sync on clear + TXT export |
| Usage stats (local NIC counters, daily rollup) | Done | - | Done | Wired | Done | Decimal `KB`/`MB`/`GB` display matching quota plans; safe baseline reset |
| Data plan (monthly limit, billing day, all thresholds) | Done | - | Wired | Wired | Done | Decimal `500 GB` / `1 TB` matching readout; dimmed badges when alerts paused |
| WiFi status (`wlanapi.dll`) & SSID-only QR | Done | Done | Wired | Wired | Done | Copy BSSID, 4-module quiet-zone SSID QR (no password read) |
| Network info (hostname, OS, adapter, IPv4, IPv6, gateway, DNS) | - | Done | - | Wired | Done | `GAA_FLAG_INCLUDE_GATEWAYS` + `AF_UNSPEC` IPv6; Copy row & Copy All |
| Network interface table | Done | Done | - | Wired | Done | Distinct tabular telemetry view with Total/UP/Default summary & UP filter |
| Active process (real CPU/RAM via `sysinfo`) | - | - | Done | Wired | Done | Honest Windows per-app speed limitation disclosure |
| Network tools: Native ICMP Ping (`IcmpSendEcho2`) | Done | Done | - | Wired | Done | Dynamic detected Default Gateway target + accurate button label |
| Network tools: Quality & Bufferbloat grading | Done | - | - | Wired | Done | Bilingual labels (no debug enums); waits for real ping instead of 0 ms |
| Stop Watch & TXT export | - | - | - | Wired | Done | Large centered clock, live DL/UL bytes, disabled Reset at 0, empty lap state |
| System tray, shared bilingual right-click menu, single-instance, CLI | - | - | - | - | Done | `tray.rs` (`id`/`en` submenus, zero promos), `--config-dir` scoped mutex, `--self-test` |
| Activity Log page, redaction, panic reports & opt-in GitHub reporting | - | - | - | Wired | Done | `Page::Logs` with level filters, Copy banner, 14-day rotating redacted logs, max 20 crash files |
| Autostart (`HKCU\...\Run`, zero Admin) | - | Done | - | Wired | Done | Synced from `SaveSettings` in `runtime.rs` |
| DPAPI `protect`/`unprotect` + `zeroize` `SecretString` | Done | Done | - | - | Pending | Ready for sensitive local storage |
| Screen Capture (PNG/JPEG/BMP, multi-monitor) | - | - | - | - | Pending | Planned after core desktop shell lands |
| NSIS installer + portable ZIP | - | - | - | - | Done | Per-user `scripts/installer.nsi` (NSIS 3.13) + portable ZIP + `SHA256SUMS.txt` |
