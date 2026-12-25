# Contributing to Speed Network Watch

Thank you for contributing to **Speed Network Watch**. This guide covers local setup, Conventional Commits, coding standards, custom themes and shapes, testing gates, and the PR/release workflow.

---

## 1. Code of Conduct

Participation is governed by [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md). Be respectful, precise, and protective of user privacy.

---

## 2. Quickest Way to Contribute: Themes & Shapes

You do not need Rust installed to share a custom floating widget layout or app skin:

1. Build and check your JSON in the browser at [primahagantha.github.io/speed-network-watch/#builder](https://primahagantha.github.io/speed-network-watch/#builder).
2. Read [`docs/customization/custom-shapes.md`](docs/customization/custom-shapes.md) or [`docs/customization/custom-themes.md`](docs/customization/custom-themes.md).
3. Place your file under `examples/shapes/<id>.json` or `examples/themes/<id>.json` (<= 64 KB, valid UTF-8, matching `id` slug, zero external URLs or personal paths).
4. Validate locally with `python -m json.tool <file>` and `python scripts/check-policy.py`.
5. Open a Pull Request or use the **Submit Theme or Shape** issue template.

---

## 3. Rust Development Setup

1. **Rust Toolchain** (`1.85+`, stable MSVC on Windows):
   ```powershell
   rustup toolchain install stable --component rustfmt clippy
   ```
2. **Visual Studio 2022 Build Tools** with the Desktop development with C++ workload and Windows 10/11 SDK.
3. **Python 3.10+** (used by `scripts/check-policy.py`, `scripts/check-version-sync.py`, `scripts/generate-release-notes.py`, and `scripts/generate-icons.py`; standard library only).
4. **Optional tools**:
   - `cargo install cargo-deny --locked` (runs `deny.toml` advisory/license/ban checks)
   - `node` / `npx` (optional for `commitlint`; `.githooks/commit-msg` works with Python alone)
5. **Enable Git Hooks**:
   ```powershell
   git config core.hooksPath .githooks
   ```

---

## 4. Conventional Commits

Commits and PR titles follow [Conventional Commits](https://www.conventionalcommits.org/) and are validated by `.githooks/commit-msg`, `.commitlintrc.json`, and CI:

```text
<type>(<scope>): <imperative lowercase summary>

[optional body explaining why]

[optional footer, e.g. Closes #123 or BREAKING CHANGE: ...]
```

### Types
| Type | Meaning | SemVer Impact |
| :--- | :--- | :--- |
| `feat` | New user-facing feature | `MINOR` (or `0.x` minor) |
| `fix` | Bug fix or correctness defect | `PATCH` |
| `perf` | Measurable performance or allocation win | `PATCH` |
| `security` | Security or privacy hardening | `PATCH` (or `MINOR`/`MAJOR`) |
| `refactor` | Structural change without behavior change | none |
| `docs` | Documentation, ADRs, specs, skills, examples, website | none |
| `style` | Formatting only (`rustfmt`) | none |
| `test` | Unit or integration tests | none |
| `build` | Cargo/build scripts/packaging changes | none |
| `ci` | GitHub Actions workflows or checks | none |
| `chore` | Repo maintenance, release gate toggles | none |
| `revert` | Reverts a previous commit | depends on reverted commit |

### Scopes
`(core)` · `(platform)` · `(services)` · `(ui)` · `(app)` · `(widget)` · `(speedtest)` · `(wifi)` · `(tools)` · `(installer)` · `(deps)` · `(docs)` · `(ci)` · `(release)` · `(security)` · `(repo)` · `(gpui)`

### Rules
- Lowercase type and scope.
- Imperative lowercase summary, max **100 characters**, no trailing period.
- Breaking changes use `!` (`feat(core)!: ...`) and/or a `BREAKING CHANGE:` footer.

### Examples
- `feat(widget): add idle dim fade timer with hover restore`
- `fix(platform): guard empty WLAN interface list pointer`
- `security(services): reject embedded credentials in speedtest base URL`
- `docs(repo): add custom theme and shape examples`

---

## 5. Coding & Architecture Standards

1. **Respect the 5-Crate DAG**: `core` <- `{platform, services, ui}` <- `app`. No reverse or cross-layer edges.
2. **Unsafe Discipline**:
   - `core`, `services`, and `ui` keep `#![forbid(unsafe_code)]`.
   - Every `unsafe` block in `platform` (and Win32 shell files in `app`) requires a `// SAFETY:` comment explaining pointer validity, lifetime, alignment, and deallocation pairing.
   - `unsafe_op_in_unsafe_fn = "deny"` is enabled workspace-wide.
3. **Units & Time**:
   - Inside `core`, speeds are always **bytes per second (`u64`)**. Convert to bits/decimal/IEC only at formatting boundaries.
   - Elapsed intervals use `Duration`/`Instant`; quota/billing dates use `CivilDate`.
4. **No Blocking on UI Thread**:
   - Never run HTTP requests, ICMP pings, WLAN queries, process scans, or disk writes inside GPUI `Render` or click handlers. Dispatch commands to worker threads and return owned snapshots via `crossbeam-channel`.
5. **Privacy & Path Neutrality**:
   - Never commit personal paths, usernames (other than repo owner `primahagantha`), drive letters, `raw/`, `LAPORAN-*.md`, `.env`, Wi-Fi keys, IP/MAC dumps, or AI session paths.
   - All environment overrides live in `speed-network-watch-services/src/config.rs`.
6. **Clean-Room & Honest Features**:
   - Implement solely from behavioral specs in `docs/spec/`. Never copy proprietary source code or decompiled output.
   - Never add telemetry, ads, paywalls, or fabricated metrics.
7. **Bilingual Strings (`id` & `en`)**:
   - Add UI strings via `speed_network_watch_core::i18n::text` or `speed_network_watch_ui::t(lang, id, en)`.

---

## 6. Verification Before Every PR

```powershell
cargo fmt --all -- --check
python scripts/check-policy.py
python scripts/check-version-sync.py
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

---

## 7. Pull Request & Release Workflow

1. Branch from `master` (e.g., `feat/widget-fade`, `fix/ping-timeout`, `docs/theme-preset`).
2. Keep commits atomic and Conventional-Commit compliant.
3. Run all verification commands above (or JSON validation for example-only PRs).
4. Fill out [`.github/PULL_REQUEST_TEMPLATE.md`](.github/PULL_REQUEST_TEMPLATE.md).
5. Releases are gated exclusively by `release-gate.json`. Do **not** flip `release_enabled` to `true` in routine feature PRs. See [`docs/releasing.md`](docs/releasing.md).

## 8. How Contributions Are Credited

Every release note and the `Contributors` section of `CHANGELOG.md` are generated by `scripts/generate-release-notes.py` from Conventional Commits, PR/issue references, and git trailers. Your name is credited automatically when you contribute:

| Contribution | How it appears in release notes |
| :--- | :--- |
| Code / feature / fix PR | `**Added** · **<scope>** (<area>) — <description> ([#N](...)) — thanks [@you](...)!` |
| Bug report via issue | Listed under **Bug reports** with your linked issue number |
| Question that improved the docs | Listed under **Questions that improved the docs** |
| Co-author, reviewer, reporter | Add `Co-authored-by: Name <email>` / `Reviewed-by:` / `Reported-by:` / `Thanks-to:` in the commit body and your handle is picked up |

Each change line states the **action** (*Added / Updated / Fixed / Deleted / Documented / Hardened / CI*), the **area** (commit scope such as `wifi`, `widget`, `market`, `linux`, `docs`, `ci`), and an inline `— thanks @contributor!` credit. PR and issue numbers are linked to the official repository. Maintainers can also enable `GH_TOKEN` in the release workflow to enrich PR/issue author attribution via the GitHub API; without it, credits are derived purely from git history (offline-safe).

To preview the notes locally before opening a PR:

```bash
python3 scripts/generate-release-notes.py v0.6.0 /tmp/release-notes.md
```
