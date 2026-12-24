---
name: snw-security
description: Security review checklist covering zero-telemetry guarantees, Wi-Fi password handling, zeroize, DPAPI, Schannel TLS, URL validation, and supply-chain safety.
---

# Speed Network Watch — Security & Privacy Skill

## Threat Review Checklist (Before Merging Any Feature)

1. **Zero Telemetry / Anti-Gimmick**:
   - No new hidden background HTTP requests, update pings on startup, promo URL openers, or device fingerprinting.
   - Outbound calls occur only on explicit user action (or user-configured speed test/ping).
2. **Wi-Fi & Secret Handling**:
   - Keep default Wi-Fi QR payloads **SSID-only**.
   - Wrap passphrases/tokens in `zeroize` types (`speed_network_watch_core::secret`).
   - Persist sensitive blobs only through `speed_network_watch_platform::protect_bytes` (DPAPI, fail-closed).
   - Never log passphrases, `keyMaterial` XML, `Authorization` headers, or DPAPI blobs.
3. **URL & Input Validation**:
   - Route speed test base URLs through `config::is_valid_http_base_url` (rejects whitespace, non-HTTP schemes, and embedded `user:pass@`).
   - Validate ping/DNS/traceroute host strings before passing to APIs; never concatenate untrusted input into shell commands.
4. **TLS & Supply Chain**:
   - Keep `reqwest` on `native-tls` (Windows Schannel — zero OpenSSL DLLs).
   - Check `deny.toml` (`cargo deny check` when installed) and avoid wildcard/git dependencies.
5. **Repo Hygiene**:
   - Run `python scripts/check-policy.py` and verify `git status` never stages `raw/`, `LAPORAN-*.md`, `.env`, keys, or personal paths.
