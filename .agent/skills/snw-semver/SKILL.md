---
name: snw-semver
description: Semantic Versioning 2.0.0, Conventional Commits mapping, multi-file version sync, and release gatekeeper procedure for Speed Network Watch.
---

# Speed Network Watch — SemVer & Release Gate Skill

## SemVer 2.0.0 Format

`MAJOR.MINOR.PATCH[-PRERELEASE][+BUILD]`
- Valid pre-releases: `0.2.0-alpha.1`, `0.2.0-beta.1`, `0.2.0-rc.1`.
- Invalid pre-releases: `0.2.0a`, `0.2.0-b2` (never glue letters to numbers).

## Commit-to-Bump Mapping

| Commit Type | Impact |
| :--- | :--- |
| `fix`, `perf`, `security` | `PATCH` |
| `feat` | `MINOR` |
| `feat!`, `fix!`, `BREAKING CHANGE:` | `MAJOR` |
| `docs`, `refactor`, `test`, `style`, `build`, `ci`, `chore` | None |

## Synchronized Files

Always keep these in sync (`python scripts/check-version-sync.py`):
1. `Cargo.toml` (`[workspace.package].version` + internal crate deps)
2. `Cargo.lock` (updated via `cargo check --workspace`)
3. `release-gate.json` (`"version"`)
4. `scripts/installer.nsi` (when present)

## Release Authorization Sequence

1. Verify CI gates locally: `cargo fmt --all -- --check`, `python scripts/check-policy.py`, `python scripts/check-version-sync.py`, `cargo ci-gate`, `cargo test --workspace`.
2. Update `CHANGELOG.md` under `[X.Y.Z] - YYYY-MM-DD`.
3. Set `release-gate.json` → `"version": "X.Y.Z"`, `"release_enabled": true`.
4. Commit: `git commit -m "chore(release): bump version to vX.Y.Z"`.
5. Push `master` → GitHub Actions builds portable ZIP + exe + `SHA256SUMS.txt` + release notes and publishes GitHub Release.
6. Immediately close the gate: set `"release_enabled": false`, commit `chore(release): close release gate after vX.Y.Z`, push `master`.
