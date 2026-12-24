## Summary

<!-- Short description of what changed and why. -->

## Related Issue

<!-- e.g., Closes #12 -->

## Type of Change

- [ ] `feat`: New feature
- [ ] `fix`: Bug fix
- [ ] `perf`: Performance improvement
- [ ] `security`: Security or privacy hardening
- [ ] `refactor`: Structure-only change
- [ ] `docs`: Documentation / ADR / skill / spec update
- [ ] `test`: Tests added or updated
- [ ] `ci` / `build` / `chore`: Tooling, workflows, or maintenance

## Affected Crates / Areas

- [ ] `crates/speed-network-watch-core` (pure domain logic)
- [ ] `crates/speed-network-watch-platform` (Win32 FFI boundary)
- [ ] `crates/speed-network-watch-services` (async workers & persistence)
- [ ] `crates/speed-network-watch-ui` (GPUI dashboard & floating widget)
- [ ] `crates/speed-network-watch-app` (desktop binary, tray, CLI)
- [ ] `patches/` (upstream GPUI patch)
- [ ] `examples/` (custom widget shapes or app themes)
- [ ] `website/` (GitHub Pages static site)
- [ ] `packaging/` (WinGet / Scoop manifest templates)
- [ ] `scripts/` / `.github/` / `docs/`

## Checklist

- [ ] `cargo fmt --all -- --check` passes
- [ ] `python scripts/check-policy.py` passes (no personal paths, no `raw/`, `#![forbid(unsafe_code)]`, `// SAFETY:`)
- [ ] `python scripts/check-version-sync.py` passes
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] `cargo test --workspace` passes
- [ ] Any added/edited JSON under `examples/` or `packaging/scoop/` parses cleanly and matches schema
- [ ] Commit messages follow Conventional Commits (`.commitlintrc.json`)
- [ ] No secrets, Wi-Fi keys, telemetry, ads, paywalls, or `raw/` files committed
- [ ] `release-gate.json` remains unchanged (unless this PR explicitly authorizes a release)
- [ ] Bilingual UI strings (`id` / `en`) added for any new visible label

## Testing Notes

<!-- How you tested this locally (and note anything you could not test headlessly). -->
