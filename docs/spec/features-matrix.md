# Feature Parity Matrix — Speed Network Watch

Honest status tracker mapping [`product-spec.md`](product-spec.md) to the actual workspace crates. Update as features land.

| Feature | `core` | `platform` | `services` | `ui` | `app` | Notes |
| :--- | :---: | :---: | :---: | :---: | :---: | :--- |
| Domain units (bytes/s, auto/fixed, bits/bytes) | Done | — | — | Wired | Pending | Tested in `core::units` |
| Adapter classification & Auto/Manual/All + VPN exclusion | Done | Done | Wired | Wired | Pending | Win32 `GetIfTable2` + `GetBestInterface` |
| Bilingual i18n (`id` / `en`) | Done | — | — | Wired | Pending | Keyed `StrKey` table + `t()` helper |
| Validated settings schema + atomic `.bak` store | Done | — | Done | Wired | Pending | `config.rs` single env boundary |
| Floating widget (TwoRow/OneRow/Mini, indicators, colors) | Done | — | — | Scaffold | Pending | Needs HWND drag, always-on-top, fade, fullscreen hide, AppBar |
| Dashboard cards & sparklines | Done | — | Wired | Scaffold | Pending | Needs extended history chart (`24h`/`7d`/`30d`/`90d`) & pause/zoom |
| Speed test engine (Cloudflare / override URL + cancel) | Done | — | Done | Wired | Pending | Needs gauge visual, loaded-latency chart, PNG result card |
| Test history (max 200, local JSON, export) | Done | — | Done | Wired | Pending | All unlocked |
| Usage stats (local NIC counters, daily rollup) | Done | — | Done | Wired | Pending | Optional WinRT per-app/per-connection reader planned |
| Data plan (monthly limit, billing day, all thresholds) | Done | — | Wired | Wired | Pending | `50/75/90/100%` + custom free |
| WiFi status (`wlanapi.dll`) & SSID-only QR | Done | Done | Wired | Wired | Pending | Optional password reveal + Save PNG planned |
| Network info (hostname, OS, IPv4, gateway, DNS) | — | Done | — | Wired | Pending | Copy per-row, Copy All, opt-in public IP planned |
| Network interface table | Done | Done | — | Wired | Pending | Up filter & search planned |
| Active process (real CPU/RAM via `sysinfo`) | — | — | Done | Wired | Pending | Honest ETW disclaimer included |
| Network tools — Native ICMP Ping (`IcmpSendEcho2`) | Done | Done | — | Wired | Pending | DNS/IP Lookup & Traceroute tabs planned |
| Network tools — Quality & Bufferbloat grading | Done | — | — | Wired | Pending | Pure deterministic rules in `core::quality` |
| Stop Watch & TXT export | — | — | — | Partial | Pending | Timer/laps in UI; byte stats & export planned |
| System tray, single-instance, close-to-tray, CLI | — | — | — | — | Done | `tray.rs`, `win32.rs`, `cli.rs`, `--self-test` verified |
| Autostart (`HKCU\...\Run`, zero Admin) | — | Done | — | Wired | Done | Synced from `SaveSettings` in `runtime.rs` |
| DPAPI `protect`/`unprotect` + `zeroize` `SecretString` | Done | Done | — | — | Pending | Ready for sensitive local storage |
| Screen Capture (PNG/JPEG/BMP, multi-monitor) | — | — | — | — | Pending | Planned after core desktop shell lands |
| NSIS installer + portable ZIP | — | — | — | — | Partial | Portable ZIP in `release.yml`; `installer.nsi` planned |
