# Security Policy & Threat Model

## Reporting a Vulnerability

**Do not report security vulnerabilities in public GitHub issues.**

Please open a private report via GitHub Security Advisories:
- `https://github.com/primahagantha/speed-network-watch/security/advisories/new`

Include:
- Affected crate/module (e.g., `speed-network-watch-platform`, `speed-network-watch-services`, `speed-network-watch-ui`, `speed-network-watch-app`) and version/commit.
- Reproduction steps or minimal PoC.
- Impact (e.g., credential/Wi-Fi key exposure, SSRF/URL injection, path traversal in custom JSON loading, DLL hijacking, memory safety bug in `unsafe` Win32 FFI, local DoS).

Target response times: acknowledge within **72 hours**, confirm severity/scope within **7 days**, and coordinate a fix before public disclosure.

---

## Supported Versions

| Version | Supported | Notes |
| :--- | :---: | :--- |
| `0.3.x` | **Yes (active)** | Current release baseline; pre-1.0 |
| `0.2.x` / `0.1.x` | No | Upgrade to `0.3.x` |

---

## Threat Model & Security Controls

### 1. Strict Zero Telemetry & Minimal Network Surface
- The app sends **zero** analytics, crash reports, device fingerprints, MACs, usernames, or hardware IDs to any developer server.
- No promotional URL launches, no WebView2 browser engine, and no bandwidth-sharing SDKs (explicitly excluding residential-proxy integrations).
- Outbound network traffic occurs **only** when the user explicitly triggers a feature (Speed Test, ICMP Ping, Traceroute, DNS Benchmark, or opt-in update check when added).

### 2. Wi-Fi Credentials & Secrets at Rest
- Wi-Fi QR rendering in the default view emits **SSID-only** payloads unless the user explicitly chooses to reveal or share credentials.
- Explicit saved-profile password lookup (v0.4, `WlanGetProfile` with `WLAN_PROFILE_GET_PLAINTEXT_KEY`) runs only on direct user click, wraps keys in `zeroize` `SecretString`, wipes raw XML buffers before freeing, and never writes keys to logs.
- Sensitive data persisted on Windows uses **DPAPI** (`CryptProtectData` / `CryptUnprotectData` in `crates/speed-network-watch-platform/src/dpapi.rs`) with a fail-closed contract (never silently fall back to plaintext on DPAPI error).
- Clipboard copy of sensitive values supports auto-clear (`privacy.clipboard_clear_seconds`, default `30s`, max `300s`).
- Daily logs (`logs/`, max 14 files) and panic reports (`crashes/`, max 20 files) pass through `crash::sanitize_text` before hitting disk, redacting credentials, Wi-Fi QR passwords, key/value secrets, hex blobs >= 32 chars, MAC/BSSID values, user directory names, and public IPv4 addresses.
- Crash reports are never uploaded automatically. Users review the redacted excerpt on the About page and explicitly choose whether to open a pre-filled GitHub issue URL (`win32::open_github_url` restricts navigation strictly to this repository's HTTPS origin).

### 3. Safe HTTP / Speed Test Handling & TLS
- `reqwest` uses `native-tls` -> **Windows Schannel** (`secur32.dll`), validating certificates against the OS root trust store (including enterprise CAs) with no bundled third-party OpenSSL DLLs.
- `SPEED_NETWORK_WATCH_SPEEDTEST_BASE_URL` is validated in `speed-network-watch-services/src/config.rs` to permit only `http://` or `https://` with a non-empty host, no whitespace, and **no embedded `user:pass@` credentials**.
- Speed test responses and local history files are bounded in size (max 200 test history entries) to prevent unbounded memory/disk growth.

### 4. Custom JSON Themes & Shapes Boundary
- Custom shapes (`<config_dir>/shapes/*.json`) and themes (`<config_dir>/themes/*.json`) are treated as **untrusted data**, never executable scripts.
- Loaders enforce a **64 KB** file-size cap, reject path traversal segments (`..`, absolute paths, subdirectories), validate `schema_version`, normalize `#RRGGBB` hex colors, and clamp numeric geometry bounds.
- Community submissions under `examples/` are validated in CI before merge.

### 5. Memory Safety & `unsafe` FFI Boundaries
- `speed-network-watch-core`, `speed-network-watch-services`, and `speed-network-watch-ui` enforce `#![forbid(unsafe_code)]`.
- Workspace lint `unsafe_op_in_unsafe_fn = "deny"` is enabled globally.
- All Win32 FFI (`GetIfTable2`, `GetNetworkParams`, `GetAdaptersAddresses`, `GetExtendedTcpTable`, `GetExtendedUdpTable`, `GetIpNetTable2`, `IcmpSendEcho2`, `WlanOpenHandle`, `GetSystemPowerStatus`, `CryptProtectData`, Registry HKCU Run) lives inside `speed-network-watch-platform` (and designated shell files in `speed-network-watch-app`) with RAII drop guards and documented `// SAFETY:` comments.

### 6. Local Files, Atomic Persistence & Supply Chain
- Settings (and v0.4 history/usage/outage stores) save atomically via temp file + rename with `.bak` backup recovery to prevent torn/corrupted JSON.
- No elevated privileges (Admin) are required for core monitoring, ICMP ping, autostart (`HKCU\...\Run`), or portable mode.
- `deny.toml` restricts dependencies to crates.io only (`unknown-registry = "deny"`, `unknown-git = "deny"`), bans wildcard versions, and denies yanked crates.
- GitHub Actions workflows pin third-party and first-party actions to full 40-char commit SHAs, set `persist-credentials: false`, and declare minimal per-job `permissions`.
- Local audit evidence (`raw/`, `LAPORAN-*.md`) and secrets (`.env`, `*.pfx`, `*.key`, `*.pem`) are gitignored and blocked by `.githooks/pre-commit` and `scripts/check-policy.py`.

### 7. Release Artifact Integrity & Signing Status
- Automated releases generate `SHA256SUMS.txt` alongside every artifact.
- Until SignPath Foundation Authenticode signing is configured in GitHub Actions (see [`docs/distribution.md`](docs/distribution.md)), Windows binaries ship **unsigned**. Always verify SHA-256 checksums before running downloaded builds.
