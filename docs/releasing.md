# Releasing & Versioning

This project adheres to **[Semantic Versioning 2.0.0](https://semver.org/)**, **[Conventional Commits](https://www.conventionalcommits.org/)**, and an explicit **Release Gatekeeper** (`release-gate.json`).

---

## 1. SemVer 2.0.0 Mapping

Format: `MAJOR.MINOR.PATCH[-prerelease][+build]`

| Commit Type | Version Bump | Examples |
| :--- | :--- | :--- |
| `fix`, `perf`, `security` | **PATCH** (`0.1.X`) | Fixing WLAN buffer guard, clipping bug, URL check |
| `feat` | **MINOR** (`0.X.0`) | Adding tray icon, traceroute tab, sparkline widget |
| `feat!` / `fix!` / `BREAKING CHANGE:` | **MAJOR** (`X.0.0`) | Breaking `settings.json` schema without migration |
| `docs`, `refactor`, `test`, `style`, `ci`, `chore`, `build` | None | Docs/ADRs, tests, formatting, gate close |

Pre-releases **must** use hyphen + dot identifiers (e.g., `0.2.0-alpha.1`, `0.2.0-beta.1`, `0.2.0-rc.1`). Never glue letters (`0.2.0a` is invalid SemVer).

---

## 2. Synchronized Version Locations

Every version bump stays in lockstep (enforced by `python scripts/check-version-sync.py`):

1. `Cargo.toml` → `[workspace.package].version` and internal `[workspace.dependencies]` entries
2. `Cargo.lock` → all 5 `speed-network-watch-*` packages (updated via `cargo check --workspace`)
3. `release-gate.json` → `"version"`
4. `scripts/installer.nsi` → `APP_VERSION` (`SpeedNetworkWatch-Setup-${APP_VERSION}-windows-x64.exe`)

---

## 3. Release Gatekeeper (`release-gate.json`)

Routine pushes to `master` run CI only and **never publish a GitHub Release**.

```json
{
  "release_enabled": false,
  "version": "0.1.0",
  "approved_by": "primahagantha",
  "allow_prerelease": false
}
```

### Standard Release Steps

```powershell
# 1. Inspect commits since last tag & decide bump
git log --oneline -n 15

# 2. Bump version in Cargo.toml, run `cargo check --workspace` to update Cargo.lock,
#    update CHANGELOG.md, and set release-gate.json:
#      "version": "X.Y.Z", "release_enabled": true

# 3. Verify all gates locally
cargo fmt --all -- --check
python scripts/check-policy.py
python scripts/check-version-sync.py
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# 4. Commit and push to master (triggers Release workflow -> Windows build + SHA256SUMS + notes)
git add Cargo.toml Cargo.lock CHANGELOG.md release-gate.json
git commit -m "chore(release): bump version to vX.Y.Z"
git push origin master

# 5. Close the release gate immediately in a follow-up commit
#    Edit release-gate.json -> "release_enabled": false
git add release-gate.json
git commit -m "chore(release): close release gate after vX.Y.Z"
git push origin master
```

---

## 4. Release Artifacts & Integrity

When `release_enabled` is `true`, `.github/workflows/release.yml` produces:
- `SpeedNetworkWatch-v<version>-windows-x64.zip` (portable bundle with `speed-network-watch.portable` marker, `speed-network-watch.exe`, icon, licenses)
- `speed-network-watch.exe` (standalone Windows x64 executable)
- `SHA256SUMS.txt` (SHA-256 hashes of all release artifacts)
- Categorized release notes via `scripts/generate-release-notes.py` + `.github/release.yml`

To build the per-user Windows Setup EXE locally with NSIS 3:

```powershell
cargo build --release -p speed-network-watch-app
makensis scripts/installer.nsi
```

### Optional Code Signing (Future)
When ready, configure either SignPath.io OSS signing (`SIGNPATH_API_TOKEN`, `SIGNPATH_ORGANIZATION_ID`) or an Authenticode PFX certificate (`WINDOWS_SIGNING_CERT_BASE64`, `WINDOWS_SIGNING_CERT_PASSWORD`) in GitHub repository secrets. Until then, releases ship unsigned with `SHA256SUMS.txt`.
