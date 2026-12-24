# Changelog

All notable changes to **Speed Network Watch** will be documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning 2.0.0](https://semver.org/spec/v2.0.0.html).

---

## [Unreleased]

### Added
- Repository initiation modeled after clean-room native Rust engineering standards:
  - Dual licensing (`LICENSE`, `LICENSE-MIT`, `LICENSE-APACHE`), `THIRD-PARTY-NOTICES.md`, `CODE_OF_CONDUCT.md`, and `deny.toml`.
  - Conventional Commits (`.commitlintrc.json`), local git hooks (`.githooks/commit-msg`, `.githooks/pre-commit`), and policy/version-sync/release-notes scripts under `scripts/`.
  - Release gatekeeper (`release-gate.json`), GitHub Actions CI & gated Release workflows (`.github/workflows/ci.yml`, `.github/workflows/release.yml`), Dependabot, PR template, and issue templates.
  - Architecture Decision Records (`docs/adr/0001`–`0005`), tech stack rationale (`docs/tech-stack.md`), clean-room product spec (`docs/spec/`), and release playbook (`docs/releasing.md`).
  - Canonical AI agent guide (`AGENTS.md`), stub pointer (`CLAUDE.md`), project rules (`.agent/rules/`), and domain skills (`.agent/skills/`).
- Initial 5-crate Rust + GPUI workspace (`speed-network-watch-{core,platform,services,ui,app}`):
  - Pure domain crate `speed-network-watch-core` (31 unit tests passing).
  - Win32 boundary crate `speed-network-watch-platform` (8 unit tests passing).
  - Async/persistence service crate `speed-network-watch-services` (12 unit tests passing).
  - GPUI dashboard (14 pages) and floating widget views in `speed-network-watch-ui`.
  - Icon generator (`scripts/generate-icons.py`), vector/raster brand assets (`assets/`), and Windows resource embedding (`crates/speed-network-watch-app/build.rs`).
- Local `[patch.crates-io]` patches for `gpui` / `gpui-macros` / `gpui-pre-macros` replacing unstable `str::trim_prefix` with stable `str::strip_prefix`.

### Fixed
- Resolved `speed-network-watch-ui` GPUI Kit 1.1 trait imports and view-model field mismatches (`PingView.samples_ms`, `nav-item` index, `switch_row` slice parameter, `NetworkInfoView` match pattern) so the entire workspace compiles and passes `clippy -D warnings`.

---

## [0.1.0] - 2026-12-24

Initial repository baseline (release gate closed — `"release_enabled": false` in `release-gate.json`).
