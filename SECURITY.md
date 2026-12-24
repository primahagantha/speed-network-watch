# Security Policy & Threat Model

## Reporting a Vulnerability

**Do not report security vulnerabilities in public GitHub issues.**

Please open a private report via GitHub Security Advisories:
- `https://github.com/primahagantha/speed-network-watch/security/advisories/new`

Include:
- Affected crate/module (e.g., `speed-network-watch-platform`, `speed-network-watch-services`, `speed-network-watch-ui`, `speed-network-watch-app`) and version/commit.
- Reproduction steps or minimal PoC.
- Impact (e.g., credential/Wi-Fi key exposure, SSRF/URL injection, DLL hijacking, memory safety bug in `unsafe` Win32 FFI, local DoS).

Target response times: acknowledge within **72 hours**, confirm severity/scope within **7 days**, and coordinate a fix before public disclosure.

---

## Supported Versions

| Version | Supported | Notes |
| :--- | :--- | :--- |
| `0.1.x` | **Yes (active dev)** | Initial native Rust + GPUI foundation; pre-1.0 |

---

## Threat Model & Security Controls

### 1. Strict Zero Telemetry & Minimal Network Surface
- The app sends **zero** analytics, crash reports, device fingerprints, MACs, usernames, or hardware IDs to any developer server.
- No promotional URL launches, no WebView2 browser engine, and no bandwidth-sharing SDKs (explicitly excluding Infatica-style integrations).
- Outbound network traffic occurs **only** when the user explicitly triggers a feature (e.g., Speed Test, ICMP Ping, Network Tools DNS/Traceroute, or opt-in Public IP lookup).

### 2. Wi-Fi Credentials & Secrets at Rest
- Wi-Fi QR rendering in the default view emits **SSID-only** payloads unless the user explicitly chooses to reveal/share credentials.
- Passwords/secrets in memory use `zeroize` wrappers (`SecretString`) so buffers are wiped on drop.
- Any sensitive data persisted on Windows uses **DPAPI** (`CryptProtectData` / `CryptUnprotectData` in `crates/speed-network-watch-platform/src/dpapi.rs`) with a fail-closed contract (never silently fall back to plaintext on DPAPI error).
- Clipboard copy of sensitive values supports auto-clear (`privacy.clipboard_clear_seconds`, default `30s`, max `300s`).
- Daily logs (`logs/`, max 14 files) and panic reports (`crashes/`, max 20 files) pass through `crash::sanitize_text` before hitting disk, redacting credentials, Wi-Fi QR passwords, key/value secrets, hex blobs ≥ 32 chars, MAC/BSSID values, user directory names, and public IPv4 addresses.
- Crash reports are never uploaded automatically. Users review the redacted excerpt on the About page and explicitly choose whether to open a pre-filled GitHub issue URL (`win32::open_github_url` restricts navigation strictly to this repository's HTTPS origin).

### 3. Safe HTTP / Speed Test Handling & TLS
- `reqwest` uses `native-tls` → **Windows Schannel** (`secur32.dll`), validating certificates against the OS root trust store (including enterprise CAs) with no bundled third-party OpenSSL DLLs.
- `SPEED_NETWORK_WATCH_SPEEDTEST_BASE_URL` is validated in `speed-network-watch-services/src/config.rs` to permit only `http://` or `https://` with a non-empty host, no whitespace, and **no embedded `user:pass@` credentials**.
- Speed test responses and local history files are bounded in size (e.g., max 200 test history entries) to prevent unbounded memory/disk growth.

### 4. Memory Safety & `unsafe` FFI Boundaries
- `speed-network-watch-core`, `speed-network-watch-services`, and `speed-network-watch-ui` enforce `#![forbid(unsafe_code)]`.
- Workspace lint `unsafe_op_in_unsafe_fn = "deny"` is enabled globally.
- All Win32 FFI (`GetIfTable2`, `GetNetworkParams`, `GetAdaptersAddresses`, `IcmpSendEcho2`, `WlanOpenHandle`, `CryptProtectData`, Registry HKCU Run) lives inside `speed-network-watch-platform` (and designated shell files in `speed-network-watch-app`) with RAII drop guards and documented `// SAFETY:` comments, defensively bounding OS-returned counts and buffer lengths.

### 5. Local Files, Atomic Persistence & Supply Chain
- Settings are written atomically (temp file + rename) with `.bak` backup to prevent torn/corrupted JSON.
- No elevated privileges (Admin) are required for core monitoring, ICMP ping, autostart (`HKCU\...\Run`), or portable mode.
- `deny.toml` restricts dependencies to crates.io only (`unknown-registry = "deny"`, `unknown-git = "deny"`), bans wildcard versions, and denies yanked crates.
- Local audit evidence (`raw/`, `LAPORAN-*.md`) and secrets (`.env`, `*.pfx`, `*.key`) are gitignored and blocked by `.githooks/pre-commit` and `scripts/check-policy.py`.

### 6. Release Artifact Integrity
- Automated releases generate `SHA256SUMS.txt` alongside every artifact.
- Until Authenticode / SignPath.io OSS signing secrets are configured in GitHub Actions, Windows binaries ship **unsigned**. Always verify SHA-256 checksums before running downloaded builds.
