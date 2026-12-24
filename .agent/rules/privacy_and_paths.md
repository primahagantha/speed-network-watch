# Rule: Privacy, Secrets & Path Generality

1. **Never commit restricted files**: `raw/`, `LAPORAN-*.md`, `.env` (except `.env.example`), `*.pfx`, `*.p12`, `*.key`, `*.pem`, `*.log`, personal screenshots, or local Wi-Fi/network dumps.
2. **Zero hardcoded personal paths**: Do not write developer home directories (`C:\Users\<name>`, `/home/<name>`, `/Users/<name>`), personal usernames, machine drive letters (`D:\...`, `E:\...`), or ephemeral AI session/brain paths anywhere in tracked files.
3. **Dynamic resolution**:
   - Config dir: `SPEED_NETWORK_WATCH_CONFIG_DIR` → portable marker → `dirs::config_dir()/Speed Network Watch`.
   - Artifacts dir: `SPEED_NETWORK_WATCH_ARTIFACT_DIR` → `std::env::temp_dir()/speed-network-watch-artifacts`.
   - Speed test URL: `SPEED_NETWORK_WATCH_SPEEDTEST_BASE_URL` (reject whitespace and embedded `user:pass@` credentials).
4. **Wi-Fi & Secret Hygiene**:
   - Never log Wi-Fi passphrases, `keyMaterial` XML, `Authorization` headers, DPAPI blobs, or raw config secrets.
   - Hold sensitive strings in `zeroize` wrappers (`speed_network_watch_core::secret`).
   - Default Wi-Fi QR codes to **SSID-only**; reveal passwords only on explicit user action.
5. **Audit Gate**: Always run `python scripts/check-policy.py` before committing.
