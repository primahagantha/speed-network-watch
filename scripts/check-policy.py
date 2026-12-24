#!/usr/bin/env python3
"""Repository policy gate for Speed Network Watch.

Checks:
  1. No restricted paths tracked/staged (raw/, LAPORAN-*.md, .env, *.pfx, *.key, *.pem).
  2. No hardcoded personal paths, usernames, drive letters, or AI session paths.
  3. `#![forbid(unsafe_code)]` present in core/services/ui crate roots, zero `unsafe` in those crates.
  4. Zero `windows::` crate usage in core/services/ui.
  5. Every `unsafe` block/fn/impl in crates/ has a nearby `// SAFETY:` comment (within 5 lines above).
  6. No undisclosed telemetry endpoints or Infatica SDK calls in Rust source.

Usage:
  python scripts/check-policy.py           # checks tracked files (or non-ignored files on unborn HEAD)
  python scripts/check-policy.py --staged  # checks git staged files only (used by .githooks/pre-commit)
"""
from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

FORBIDDEN_PATH_RE = re.compile(
    r"^(raw/|LAPORAN-.*\.md$|\.env$|\.env\.(?!example$).*|.*\.pfx$|.*\.p12$|.*\.key$|.*\.pem$)"
)

PURE_CRATES = ("speed-network-watch-core", "speed-network-watch-services", "speed-network-watch-ui")
TEXT_EXTS = {
    ".rs", ".toml", ".md", ".yml", ".yaml", ".json", ".py", ".sh", ".ps1", ".txt", ".nsi", ".svg",
}

# Constructed indirectly so this checker never matches its own source literal.
AI_BRAIN_NEEDLES = [
    "." + "gemini" + "/" + "antigravity",
    "." + "gemini" + "\\" + "antigravity",
    "brain/" + "[0-9a-f]{8}-[0-9a-f]{4}-",
]
OLD_BRAND_RE = re.compile("(?i)" + "net" + "speed" + "monitor")

USER_DIR_RE = re.compile(
    r"(?i)(?:[A-Za-z]:\\+Users\\+(?!<|example|username|user\b|\.\.\.)[A-Za-z0-9._-]+|"
    r"/home/(?!<|example|username|user\b|\.\.\.)[A-Za-z0-9._-]+|"
    r"/Users/(?!<|example|username|user\b|\.\.\.)[A-Za-z0-9._-]+)"
)
DRIVE_PATH_RE = re.compile(r"(?<![A-Za-z0-9_])([D-Zd-z]):\\+(?!<|\.\.\.)[A-Za-z0-9_]")
TELEMETRY_CODE_RE = re.compile(r"(?i)(storeapi\.zerobytebd|deviceinstallationinfoapi|BWPlugin_32)")
UNSAFE_RE = re.compile(r"\bunsafe\s*(?:\{|fn\b|impl\b|trait\b|extern\b)")
WIN_CRATE_RE = re.compile(r"\bwindows::")


def git_files(staged: bool) -> list[str]:
    if staged:
        cmd = ["git", "diff", "--cached", "--name-only", "--diff-filter=ACMR"]
    else:
        cmd = ["git", "ls-files"]
    res = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
    files = [line.strip().replace("\\", "/") for line in res.stdout.splitlines() if line.strip()]
    if not files and not staged:
        # Unborn repository fallback: list untracked non-ignored files.
        res = subprocess.run(
            ["git", "ls-files", "--others", "--exclude-standard"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            encoding="utf-8",
        )
        files = [line.strip().replace("\\", "/") for line in res.stdout.splitlines() if line.strip()]
    return files


def is_comment_only(line: str) -> bool:
    s = line.strip()
    return s.startswith("//") or s.startswith("/*") or s.startswith("*")


def check_paths(files: list[str], errors: list[str]) -> None:
    for rel in files:
        if FORBIDDEN_PATH_RE.match(rel):
            errors.append(f"forbidden path tracked/staged: {rel}")


def check_text_hygiene(files: list[str], errors: list[str]) -> None:
    ai_res = [re.compile(pat, re.IGNORECASE) for pat in AI_BRAIN_NEEDLES]
    for rel in files:
        if rel == "scripts/check-policy.py" or rel.startswith("patches/"):
            continue
        path = ROOT / rel
        if not path.is_file():
            continue
        if path.suffix.lower() not in TEXT_EXTS and not rel.startswith(".githooks/"):
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except (UnicodeDecodeError, OSError):
            continue
        for lineno, line in enumerate(text.splitlines(), 1):
            if USER_DIR_RE.search(line):
                errors.append(f"{rel}:{lineno}: hardcoded personal user directory")
            if DRIVE_PATH_RE.search(line):
                errors.append(f"{rel}:{lineno}: hardcoded machine-specific drive path")
            for pat in ai_res:
                if pat.search(line):
                    errors.append(f"{rel}:{lineno}: hardcoded AI session/brain path")
            if OLD_BRAND_RE.search(line):
                errors.append(f"{rel}:{lineno}: forbidden legacy brand name (use Speed Network Watch)")
            if path.suffix == ".rs" and TELEMETRY_CODE_RE.search(line):
                errors.append(f"{rel}:{lineno}: forbidden telemetry/bandwidth-sharing identifier")


def check_crate_invariants(errors: list[str]) -> None:
    for crate in PURE_CRATES:
        lib_rs = ROOT / "crates" / crate / "src" / "lib.rs"
        if not lib_rs.is_file():
            errors.append(f"missing crate root: crates/{crate}/src/lib.rs")
            continue
        if "#![forbid(unsafe_code)]" not in lib_rs.read_text(encoding="utf-8"):
            errors.append(f"crates/{crate}/src/lib.rs must declare #![forbid(unsafe_code)]")

        src_dir = ROOT / "crates" / crate / "src"
        for rs in src_dir.rglob("*.rs"):
            rel = rs.relative_to(ROOT).as_posix()
            for lineno, line in enumerate(rs.read_text(encoding="utf-8").splitlines(), 1):
                if is_comment_only(line):
                    continue
                if UNSAFE_RE.search(line):
                    errors.append(f"{rel}:{lineno}: unsafe is forbidden in {crate}")
                if WIN_CRATE_RE.search(line):
                    errors.append(f"{rel}:{lineno}: windows:: usage is forbidden in {crate}")

    # Require // SAFETY: within 5 preceding lines for every unsafe block/fn/impl in crates/.
    for rs in (ROOT / "crates").rglob("*.rs"):
        rel = rs.relative_to(ROOT).as_posix()
        lines = rs.read_text(encoding="utf-8").splitlines()
        for idx, line in enumerate(lines):
            if is_comment_only(line):
                continue
            code = line.split("//", 1)[0]
            if not UNSAFE_RE.search(code):
                continue
            window = "\n".join(lines[max(0, idx - 5) : idx + 1])
            if "SAFETY:" not in window:
                errors.append(f"{rel}:{idx + 1}: unsafe item missing '// SAFETY:' comment")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--staged", action="store_true", help="Scan staged files only")
    args = parser.parse_args()

    errors: list[str] = []
    files = git_files(staged=args.staged)
    check_paths(files, errors)
    check_text_hygiene(files, errors)
    if not args.staged:
        check_crate_invariants(errors)
    elif any(f.startswith("crates/") and f.endswith(".rs") for f in files):
        check_crate_invariants(errors)

    if errors:
        print(f"POLICY CHECK FAILED ({len(errors)} issue(s)):", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    print(f"Policy check passed ({len(files)} file(s) scanned).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
