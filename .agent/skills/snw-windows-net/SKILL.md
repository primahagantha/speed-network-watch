---
name: snw-windows-net
description: Safe Win32 networking, IP Helper, WLAN AutoConfig, ICMP ping, DPAPI, and HKCU autostart patterns in speed-network-watch-platform.
---

# Speed Network Watch — Windows Networking & Win32 FFI Skill

## API Map (`crates/speed-network-watch-platform/src/`)

| Module | Win32 APIs | Notes |
| :--- | :--- | :--- |
| `nic.rs` | `GetIfTable2`, `FreeMibTable`, `GetBestInterface` | RAII table guard; defensive row count bounds |
| `network_info.rs` | `GetAdaptersAddresses`, `GetNetworkParams` | Two-pass sizing; aligned buffer allocation |
| `ping.rs` | `IcmpCreateFile`, `IcmpSendEcho2`, `IcmpCloseHandle` | Zero Admin rights, zero `cmd.exe` popups |
| `wlan.rs` | `WlanOpenHandle`, `WlanEnumInterfaces`, `WlanQueryInterface`, `WlanFreeMemory` | Live Wi-Fi status without `netsh` popups |
| `dpapi.rs` | `CryptProtectData`, `CryptUnprotectData`, `LocalFree` | Fail-closed; never write plaintext fallback on Windows |
| `autostart.rs` | `RegOpenKeyExW`, `RegCreateKeyExW`, `RegSetValueExW`, `RegDeleteValueW` | `HKCU\...\Run` (zero Admin) |
| `facade.rs` | Cross-platform wrapper | Returns `PlatformError::UnsupportedOs` off-Windows |

## Mandatory FFI Checklist

1. Wrap every OS handle/allocation in a `Drop` guard (`FreeMibTable`, `WlanFreeMemory`, `WlanCloseHandle`, `IcmpCloseHandle`, `RegCloseKey`, `LocalFree`).
2. Add a `// SAFETY:` comment within 5 lines before every `unsafe` block/fn/impl.
3. Bound all OS-returned array lengths and linked-list traversals defensively.
4. Keep `windows` version pinned to `0.62` in root `Cargo.toml`.
5. Never call `platform::*` directly from `speed-network-watch-ui` — invoke from worker threads in `speed-network-watch-app`.
