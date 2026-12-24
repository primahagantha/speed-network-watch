# Distribution, Code Signing, and Update Checks

This document tracks how Speed Network Watch builds reach Windows users, what is live today, and what remains pending before v1.0.

## Current Status Summary

| Channel / Control | Status | Notes |
| :--- | :---: | :--- |
| Windows x64 Installer (`SpeedNetworkWatch-Setup-X.Y.Z-windows-x64.exe`) | **Live (CI gated)** | Built by `makensis scripts/installer.nsi` in `.github/workflows/release.yml`; installs to `%LOCALAPPDATA%\Programs\SpeedNetworkWatch` with zero Admin UAC prompt. |
| Windows x64 Portable ZIP (`SpeedNetworkWatch-vX.Y.Z-windows-x64.zip`) | **Live (CI gated)** | Produced by `.github/workflows/release.yml` when `release-gate.json` enables a release. |
| Windows x64 Standalone (`SpeedNetworkWatch-vX.Y.Z-windows-x64-standalone.exe`) | **Live (CI gated)** | Single unsigned executable. |
| Linux x64 AppImage (`SpeedNetworkWatch-vX.Y.Z-linux-x64.AppImage`) | **Live (CI gated)** | Built by `scripts/package-linux.sh` on `ubuntu-latest`; not code-signed. |
| Linux x64 deb (`SpeedNetworkWatch-vX.Y.Z-linux-x64.deb`) | **Live (CI gated)** | Debian/Ubuntu package with `.desktop` entry and 256×256 icon. |
| Linux x64 Portable tar.gz (`SpeedNetworkWatch-vX.Y.Z-linux-x64.tar.gz`) | **Live (CI gated)** | Extract and run; includes AppRun, desktop entry, icon and licenses. |
| Linux x64 Standalone (`speed-network-watch-linux-x64`) | **Live (CI gated)** | Single executable. |
| Release checksums (`SHA256SUMS.txt`) | **Live** | Generated automatically for every asset on release builds. |
| Contributor-credited release notes | **Live** | `scripts/generate-release-notes.py` builds a top download matrix and per-change action/area/thanks attribution from commits, PRs and issues. |
| Authenticode Code Signing (SignPath Foundation) | **Pending** | Pre-1.0 builds ship **unsigned**. Windows SmartScreen may warn until signing is active. |
| WinGet package (`primahagantha.SpeedNetworkWatch`) | **Template ready** | Manifest template at [`packaging/winget/primahagantha.SpeedNetworkWatch.yaml`](../packaging/winget/primahagantha.SpeedNetworkWatch.yaml). |
| Scoop manifest (`speed-network-watch`) | **Template ready** | Manifest template at [`packaging/scoop/speed-network-watch.json`](../packaging/scoop/speed-network-watch.json). |
| Auto-update check (v0.5.0) | **Live (v0.5.0)** | Optional startup check + manual Check for Updates in About; shows release notes, downloads verified GitHub release assets with progress, and installs locally (Schannel on Windows, rustls on Linux). |

---

## 1. SignPath Foundation Authenticode Integration (Pending)

Open-source Windows binaries built on GitHub Actions can obtain free Authenticode signing through [SignPath Foundation](https://signpath.org/) instead of storing a private PFX key in repository secrets.

### Eligibility & Setup Steps

1. Confirm prerequisites:
   - Public GitHub repository (`primahagantha/speed-network-watch`) with OSI-approved license (`MIT OR Apache-2.0`).
   - Reproducible CI builds producing unsigned artifacts in `.github/workflows/release.yml` (already using SHA-pinned actions and `persist-credentials: false`).
   - Published privacy & security policy (`SECURITY.md`) noting zero telemetry.
2. Apply at `https://signpath.org/apply/` linking the repository, `LICENSE`, and `SECURITY.md`.
3. In SignPath Dashboard:
   - Create an Organization and Project (`speed-network-watch`).
   - Configure a Signing Policy that requires manual reviewer approval (or trusted maintainer approval) for production tags.
   - Define artifact configurations covering `speed-network-watch.exe` and `SpeedNetworkWatch-Setup-*-windows-x64.exe`.
4. Add secrets in GitHub repository settings (never committed):
   - `SIGNPATH_API_TOKEN`
   - `SIGNPATH_ORGANIZATION_ID`
5. Add a SHA-pinned `signpath/github-action-submit-signing-request` step inside `.github/workflows/release.yml` after `build-windows` uploads unsigned artifacts, and recompute `SHA256SUMS.txt` **after** signed artifacts return.
6. Update `README.md`, `SECURITY.md`, and this file once signed releases go live. Keep the fallback PFX secret workflow option documented only if SignPath is unavailable.

> Until SignPath approval is complete, never tell users a release is signed. Always point them to `SHA256SUMS.txt` and source builds.

---

## 2. WinGet Submission Workflow

Template file: [`packaging/winget/primahagantha.SpeedNetworkWatch.yaml`](../packaging/winget/primahagantha.SpeedNetworkWatch.yaml).

Before submitting a PR to [`microsoft/winget-pkgs`](https://github.com/microsoft/winget-pkgs):

1. Publish a tagged GitHub Release containing the NSIS Setup EXE (`SpeedNetworkWatch-Setup-X.Y.Z-windows-x64.exe`) and `SHA256SUMS.txt`.
2. Replace `REPLACE_WITH_REAL_INSTALLER_SHA256` with the exact uppercase 64-character SHA-256 hash from `SHA256SUMS.txt`.
3. Verify `InstallerUrl` returns HTTP 200 and matches `PackageVersion`.
4. Note whether the installer is unsigned (WinGet validation policies may request SmartScreen reputation or SignPath signing for mainstream acceptance).
5. Validate locally on Windows with WinGet CLI:
   ```powershell
   winget validate --manifest packaging/winget/
   ```
6. Copy the manifest into `manifests/p/primahagantha/SpeedNetworkWatch/<version>/` inside a fork of `microsoft/winget-pkgs` (or automate updates via `wingetcreate` after signing is live).

---

## 3. Scoop Submission Workflow

Template file: [`packaging/scoop/speed-network-watch.json`](../packaging/scoop/speed-network-watch.json).

For a personal Scoop bucket (`scoop-bucket`) or eventual `ScoopInstaller/Extras` submission:

1. Publish a tagged GitHub Release containing `SpeedNetworkWatch-vX.Y.Z-windows-x64.zip`.
2. Compute the lowercase SHA-256 digest of the ZIP (`Get-FileHash -Algorithm SHA256 ...`) and replace `REPLACE_WITH_REAL_ZIP_SHA256`.
3. Verify the `persist` directory (`speed-network-watch-data`) works with the bundled `speed-network-watch.portable` marker so upgrades keep user settings, logs, custom themes, and shapes intact.
4. Test installation locally:
   ```powershell
   scoop install packaging/scoop/speed-network-watch.json
   speed-network-watch --version
   ```
5. `checkver` and `autoupdate` fields are pre-wired to track GitHub Releases and `SHA256SUMS.txt` automatically once the first release publishes.

---

## 4. Manual Opt-In Update Check Design (Planned)

To honor the zero-telemetry contract in `AGENTS.md` and `SECURITY.md`, Speed Network Watch will **never** check for updates automatically on launch or in the background.

### Design Constraints

- **Trigger**: Explicit button click only (**About -> Check for updates**).
- **Endpoint**: Single HTTPS `GET` to `https://api.github.com/repos/primahagantha/speed-network-watch/releases/latest` using `reqwest` with Windows Schannel (`native-tls`), strict 10 s timeout, and response size cap (`<= 64 KB`).
- **Headers**: Standard `Accept: application/vnd.github+json` and minimal `User-Agent: speed-network-watch/<version>` (no OS build, CPU, UUID, MAC, or locale fingerprinting).
- **Comparison**: Pure SemVer 2.0.0 comparison inside `speed-network-watch-core` (`tag_name` vs running crate version). Ignore drafts and prereleases unless the user opts in.
- **Action**: Display the latest version tag, publish date, and release notes link. Clicking **Open release page** opens the verified `https://github.com/primahagantha/speed-network-watch/releases/...` origin via `win32::open_github_url` (no silent download or self-executing updater binary).
- **Failure handling**: Show a plain-language offline/rate-limit message (HTTP 403/429) without retrying silently.
