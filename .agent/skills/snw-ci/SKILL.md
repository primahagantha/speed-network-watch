---
name: snw-ci
description: Reference for GitHub Actions CI, gated Windows release pipeline, cargo-deny auditing, and artifact integrity checks.
---

# Speed Network Watch — CI/CD Skill

## Workflows

1. **`.github/workflows/ci.yml`** (runs on push/PR to `master`/`main`):
   - `commitlint` — validates PR commit range / push `HEAD` against `.commitlintrc.json`.
   - `policy-and-version` — runs `scripts/check-policy.py` and `scripts/check-version-sync.py`.
   - `rust-windows` — `cargo fmt --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
   - `rust-pure-linux` — tests `speed-network-watch-core` & `speed-network-watch-services` and checks non-Windows `speed-network-watch-platform` facade.
   - `cargo-deny` — advisory check for `deny.toml` (`advisories`, `licenses`, `bans`, `sources`).

2. **`.github/workflows/release.yml`** (triggered on push, `v*` tag, or `workflow_dispatch`):
   - `check-gate` reads `release-gate.json`. When `release_enabled == false`, all downstream jobs skip cleanly.
   - `build-windows` runs quality gates, compiles `speed-network-watch.exe`, stages portable ZIP with `speed-network-watch.portable` marker + icons + licenses.
   - `publish-release` computes `SHA256SUMS.txt`, runs `scripts/generate-release-notes.py`, and publishes via `softprops/action-gh-release@v2`.

## Adding Dependencies Safely

1. Pin exact compatible version ranges in root `[workspace.dependencies]` (never wildcards).
2. Avoid `windows` version skew (keep `0.62`), OpenSSL, `aws-lc-sys`, and `tokio` `"full"`.
3. Audit license with `cargo metadata --format-version 1` or `cargo deny check licenses`.
4. Update `THIRD-PARTY-NOTICES.md` when adding notable dependencies.
