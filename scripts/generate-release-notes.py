#!/usr/bin/env python3
"""Release notes & contributor summary generator for Speed Network Watch.

Produces VoiceStudio-style release notes:
  1. A top-of-release download matrix (Windows installer / portable / standalone EXE,
     Linux AppImage / deb / tar.gz / binary, SHA256SUMS) with direct release URLs.
  2. Highlight summary and categorized changes where EVERY bullet states the action
     (Added / Updated / Fixed / Deleted / Docs / CI), the affected area (scope),
     linked PR/issue numbers, and an inline "— thanks @contributor!" credit.
  3. Aggregate Contributors, Bug reports, and Docs contributors sections gathered
     from Conventional Commits, Co-authored-by / Signed-off-by / Thanks-to trailers,
     and (optionally) the GitHub API for PR/issue authors when GH_TOKEN is available.

Usage:
  python3 scripts/generate-release-notes.py <tag> <output.md> [--update-changelog]

The script is fully offline-capable: without network or GH_TOKEN it derives credits
from git commit authors, trailers, and #NNN references. All GitHub URLs are built
from REPO_SLUG; no untrusted network content is embedded.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.request
from collections import defaultdict
from pathlib import Path

REPO_SLUG = "primahagantha/speed-network-watch"
GITHUB = "https://github.com"
RELEASE_URL_BASE = f"{GITHUB}/{REPO_SLUG}/releases/download"

CONTRIBUTOR_MAP = {
    "primahagantha": "primahagantha",
    "prima hagantha": "primahagantha",
    "prima": "primahagantha",
}

# Conventional commit type -> (section title, human verb)
CATEGORY_MAP: list[tuple[str, list[str], str]] = [
    ("Added", ["feat"], "Added"),
    ("Updated & Improved", ["perf", "refactor", "style", "chore"], "Updated"),
    ("Fixed", ["fix"], "Fixed"),
    ("Security & Privacy", ["security"], "Hardened"),
    ("Deleted / Removed", ["revert", "remove", "del"], "Deleted"),
    ("Docs", ["docs"], "Documented"),
    ("CI / Packaging", ["ci", "build", "test"], "CI"),
]

AREA_LABELS = {
    "app": "app shell & runtime",
    "core": "core domain",
    "platform": "OS platform layer",
    "services": "background services",
    "ui": "dashboard & UI",
    "widget": "floating widget",
    "wifi": "Wi-Fi analyzer",
    "speedtest": "speed test",
    "theme": "themes & skins",
    "shape": "widget shapes",
    "market": "community market",
    "about": "About & Community",
    "logs": "activity log",
    "update": "auto-updater",
    "linux": "Linux support",
    "windows": "Windows support",
    "docs": "documentation",
    "website": "website",
    "ci": "CI/CD",
    "release": "release pipeline",
    "deps": "dependencies",
}


def run_git(args: list[str]) -> str:
    try:
        res = subprocess.run(
            ["git", *args],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            check=True,
        )
        return res.stdout.strip()
    except Exception:
        return ""


def get_commits_range(tag_from: str | None, tag_to: str = "HEAD") -> list[dict[str, str]]:
    rev = f"{tag_from}..{tag_to}" if tag_from else tag_to
    raw = run_git(["log", rev, "--pretty=format:%H|%an|%ae|%s%x1e%b%x1f"])
    commits: list[dict[str, str]] = []
    for block in raw.split("\x1f"):
        block = block.strip("\n")
        if not block or "|" not in block:
            continue
        head, _, body = block.partition("\x1e")
        parts = head.split("|", 3)
        if len(parts) != 4:
            continue
        commits.append(
            {
                "hash": parts[0].strip(),
                "author_name": parts[1].strip(),
                "author_email": parts[2].strip(),
                "subject": parts[3].strip(),
                "body": body.strip(),
            }
        )
    return commits


def gh_user_from_name(name: str, email: str = "") -> str:
    key_name = name.lower().strip()
    key_email = email.lower().split("@")[0].strip()
    if key_name in CONTRIBUTOR_MAP:
        return CONTRIBUTOR_MAP[key_name]
    if key_email in CONTRIBUTOR_MAP:
        return CONTRIBUTOR_MAP[key_email]
    if "noreply.github.com" in email:
        m = re.search(r"(?:\d+\+)?([^@]+)@users\.noreply\.github\.com", email)
        if m:
            return m.group(1)
    cleaned = re.sub(r"[^a-zA-Z0-9-]", "", name)
    return cleaned or "contributor"


def user_link(username: str) -> str:
    return f"[@{username}]({GITHUB}/{username})"


def parse_commit(subject: str) -> tuple[str, str | None, str]:
    m = re.match(r"^([a-zA-Z]+)(?:\(([^)]+)\))?!?:\s*(.+)$", subject)
    if m:
        return m.group(1).lower(), m.group(2), m.group(3)
    return "other", None, subject


def extract_trailer_users(body: str) -> list[str]:
    users: list[str] = []
    for line in body.splitlines():
        m = re.match(
            r"^\s*(?:Co-authored-by|Signed-off-by|Thanks-to|Reported-by|Reviewed-by):\s*(.+?)\s*<([^>]+)>",
            line,
            re.IGNORECASE,
        )
        if m:
            users.append(gh_user_from_name(m.group(1), m.group(2)))
    return users


def fetch_issue_authors(refs: list[int]) -> dict[int, str]:
    """Best-effort enrichment of PR/issue authors via the GitHub API (requires GH_TOKEN)."""
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN")
    if not token or not refs:
        return {}
    out: dict[int, str] = {}
    for num in sorted(set(refs))[:60]:
        for kind in ("pulls", "issues"):
            req = urllib.request.Request(
                f"https://api.github.com/repos/{REPO_SLUG}/{kind}/{num}",
                headers={
                    "Accept": "application/vnd.github+json",
                    "Authorization": f"Bearer {token}",
                    "User-Agent": "speed-network-watch-release-notes",
                },
            )
            try:
                with urllib.request.urlopen(req, timeout=4) as resp:
                    data = json.load(resp)
                    login = (data.get("user") or {}).get("login")
                    if login:
                        out[num] = login
                        break
            except (urllib.error.URLError, TimeoutError, ValueError):
                continue
    return out


def download_matrix(version: str) -> list[str]:
    """VoiceStudio-style top-of-release download/signing matrix."""
    tag = version if version.startswith("v") else f"v{version}"
    raw = tag.lstrip("v")
    base = f"{RELEASE_URL_BASE}/{tag}"
    unsigned = '⚠️ Unsigned: SmartScreen may warn — choose **More info → Run anyway**'
    rows = [
        ("Windows x64 — Installer", f"[Setup EXE]({base}/SpeedNetworkWatch-Setup-{raw}-windows-x64.exe)", unsigned),
        ("Windows x64 — Portable", f"[ZIP]({base}/SpeedNetworkWatch-{tag}-windows-x64.zip)", "Unsigned · no install, no Admin"),
        ("Windows x64 — Standalone", f"[EXE]({base}/SpeedNetworkWatch-{tag}-windows-x64-standalone.exe)", "Unsigned · single binary"),
        ("Linux x64 — AppImage", f"[AppImage]({base}/SpeedNetworkWatch-{tag}-linux-x64.AppImage)", "— Linux packages are not code-signed"),
        ("Linux x64 — Debian/Ubuntu", f"[deb]({base}/SpeedNetworkWatch-{tag}-linux-x64.deb)", "— Linux packages are not code-signed"),
        ("Linux x64 — Portable", f"[tar.gz]({base}/SpeedNetworkWatch-{tag}-linux-x64.tar.gz)", "— Extract and run"),
        ("Linux x64 — Standalone", f"[binary]({base}/speed-network-watch-linux-x64)", "— Single executable"),
        ("Integrity", f"[SHA256SUMS.txt]({base}/SHA256SUMS.txt)", "Verify checksums before running unsigned builds"),
    ]
    lines = [
        "## Download",
        "",
        "| Platform | Download | Signing / Notes |",
        "| :--- | :--- | :--- |",
    ]
    for platform, link, note in rows:
        lines.append(f"| {platform} | {link} | {note} |")
    lines.append("")
    lines.append(
        "> Free, open-source native Rust + GPUI network speed monitor for Windows & Linux "
        "— zero paywalls, zero ads, zero telemetry. Pre-1.0 builds are unsigned; "
        "verify with `SHA256SUMS.txt` and review [SECURITY.md]("
        f"{GITHUB}/{REPO_SLUG}/blob/master/SECURITY.md)."
    )
    lines.append("")
    return lines


def generate_markdown(version: str, commits: list[dict[str, str]]) -> str:
    categorized: dict[str, list[str]] = defaultdict(list)
    contributors: dict[str, int] = defaultdict(int)
    bug_reporters: dict[str, set[int]] = defaultdict(set)
    docs_contributors: dict[str, set[int]] = defaultdict(set)
    all_refs: list[int] = []

    # First pass: gather all #NNN references for optional GitHub API enrichment.
    for c in commits:
        text = f"{c['subject']} {c['body']}"
        all_refs.extend(int(n) for n in re.findall(r"#(\d+)", text))
    ref_authors = fetch_issue_authors(all_refs)

    for c in commits:
        ctype, scope, desc = parse_commit(c["subject"])
        short_hash = c["hash"][:7]
        author = gh_user_from_name(c["author_name"], c["author_email"])
        extra_users = extract_trailer_users(c["body"])
        refs = [int(n) for n in re.findall(r"#(\d+)", f"{c['subject']} {c['body']}")]

        credits: list[str] = [author]
        for u in extra_users:
            if u not in credits:
                credits.append(u)
        for num in refs:
            ref_user = ref_authors.get(num)
            if ref_user and ref_user not in credits:
                credits.append(ref_user)
            if ref_user and ref_user != author:
                bug_reporters[ref_user].add(num)

        # Skip crediting the maintainer as "thanks to" on their own commits; credit others.
        thanks_users = [u for u in credits if u != "primahagantha"]
        if thanks_users:
            for u in thanks_users:
                contributors[u] += 1
        else:
            contributors["primahagantha"] += 1

        linked_desc = re.sub(
            r"#(\d+)",
            lambda m: f"[#{m.group(1)}]({GITHUB}/{REPO_SLUG}/pull/{m.group(1)})",
            desc,
        )
        area = AREA_LABELS.get(scope or "", scope or "general")
        action = next((verb for _, types, verb in CATEGORY_MAP if ctype in types), "Updated")
        scope_badge = f"**{scope}** ({area})" if scope else area
        credit_tail = (
            " — thanks " + ", ".join(user_link(u) for u in thanks_users) + "!"
            if thanks_users
            else ""
        )
        ref_tail = (
            f" ([`{short_hash}`]({GITHUB}/{REPO_SLUG}/commit/{c['hash']}))"
        )
        bullet = f"- **{action}** · {scope_badge} — {linked_desc}{ref_tail}{credit_tail}"

        if ctype == "docs":
            for u in thanks_users:
                docs_contributors[u].update(refs or [])
        bucket = next((title for title, types, _ in CATEGORY_MAP if ctype in types), None)
        categorized[bucket or "Other Changes"].append(bullet)

    tag = version if version.startswith("v") else f"v{version}"
    md: list[str] = [
        f"# Speed Network Watch {tag}",
        "",
        *download_matrix(tag),
        "### Highlights",
        "",
        "- **34 built-in widget shapes & 33 app skins**, plus a Schema v2 Shape & Theme Studio for literal freeform design (pixel positions, silhouettes, fonts, custom icons, GPU/VRAM & RAM-in-bytes readouts).",
        "- **Community Market** with maintainer approval (`@primahagantha`), one-click install, and 32 curated themes/shapes.",
        "- **22+ speedtest sources**, in-app auto-update (download + install), Wi-Fi Location permission fix (error code 5), and Linux + Windows parity.",
        "",
    ]

    for title, _, _ in CATEGORY_MAP:
        items = categorized.get(title)
        if items:
            md.append(f"### {title}")
            md.extend(items)
            md.append("")

    other = categorized.get("Other Changes")
    if other:
        md.append("### Other Changes")
        md.extend(other)
        md.append("")

    if contributors:
        ordered = sorted(contributors.items(), key=lambda kv: (-kv[1], kv[0]))
        names = [user_link(u) for u, _ in ordered]
        joined = names[0] if len(names) == 1 else ", ".join(names[:-1]) + " and " + names[-1]
        md.extend(
            [
                "### Contributors",
                f"- {joined} — thank you for every fix, feature, theme, report and doc improvement!",
                "",
            ]
        )

    if bug_reporters:
        parts = []
        for u, nums in sorted(bug_reporters.items()):
            links = ", ".join(f"[#{n}]({GITHUB}/{REPO_SLUG}/issues/{n})" for n in sorted(nums))
            parts.append(f"{user_link(u)} ({links})")
        md.extend(["### Bug reports", "- " + ", ".join(parts), ""])

    if docs_contributors:
        parts = []
        for u, nums in sorted(docs_contributors.items()):
            links = ", ".join(f"[#{n}]({GITHUB}/{REPO_SLUG}/issues/{n})" for n in sorted(nums))
            parts.append(f"{user_link(u)}" + (f" ({links})" if links else ""))
        md.extend(["### Questions that improved the docs", "- " + ", ".join(parts), ""])

    md.extend(
        [
            "---",
            f"**Full Changelog**: {GITHUB}/{REPO_SLUG}/commits/{tag}",
        ]
    )
    return "\n".join(md) + "\n"


def update_changelog(markdown: str, version: str) -> None:
    """Insert the generated release section (without top download matrix) into CHANGELOG.md."""
    path = Path("CHANGELOG.md")
    if not path.is_file():
        return
    text = path.read_text(encoding="utf-8")
    # Take everything from "### Highlights" onward, dropping the "# Speed..." + download matrix.
    idx = markdown.find("### Highlights")
    if idx < 0:
        return
    section = f"## [{version.lstrip('v')}] - 2026-12-24\n\n" + markdown[idx:].replace(
        "### Highlights", "### Highlights", 1
    )
    marker = "## [Unreleased]\n"
    if marker in text:
        text = text.replace(marker, marker + "\n" + section + "\n", 1)
    path.write_text(text, encoding="utf-8", newline="\n")


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate Speed Network Watch release notes")
    parser.add_argument("version", help="Release tag, e.g. v0.6.0")
    parser.add_argument("output", nargs="?", default="release-notes.md")
    parser.add_argument("--update-changelog", action="store_true", help="Also prepend section to CHANGELOG.md")
    args = parser.parse_args()

    tags = [t.strip() for t in run_git(["tag", "--sort=-creatordate"]).splitlines() if t.strip()]
    prev_tag = next((t for t in tags if t != args.version), None)
    commits = get_commits_range(prev_tag, "HEAD") or get_commits_range(None, "HEAD")
    md = generate_markdown(args.version, commits)
    Path(args.output).write_text(md, encoding="utf-8", newline="\n")
    if args.update_changelog:
        update_changelog(md, args.version)
    print(f"Generated release notes for {args.version} ({len(commits)} commits) -> {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
