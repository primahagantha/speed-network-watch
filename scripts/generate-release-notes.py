#!/usr/bin/env python3
"""Release notes & contributor summary generator for Speed Network Watch.

Parses Conventional Commits between the previous git tag and HEAD (or full history
if no prior tag exists) and writes categorized Markdown with contributor avatars
and commit/PR links.
"""
from __future__ import annotations

import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

REPO_SLUG = "primahagantha/speed-network-watch"

CONTRIBUTOR_MAP = {
    "primahagantha": "primahagantha",
    "prima hagantha": "primahagantha",
}

CATEGORY_MAP = [
    ("Features & Enhancements", ["feat"]),
    ("Bug Fixes & Stability", ["fix"]),
    ("Security & Privacy Hardening", ["security"]),
    ("Performance Optimizations", ["perf"]),
    ("Architecture & Refactoring", ["refactor"]),
    ("Documentation, ADRs & Agent Skills", ["docs"]),
    ("CI/CD, Packaging & Build", ["ci", "build"]),
    ("Maintenance, Style & Tests", ["chore", "style", "test", "revert"]),
]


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
    raw = run_git(["log", rev, "--pretty=format:%H|%an|%ae|%s"])
    commits: list[dict[str, str]] = []
    for line in raw.splitlines():
        parts = line.strip().split("|", 3)
        if len(parts) == 4:
            commits.append(
                {
                    "hash": parts[0],
                    "author_name": parts[1],
                    "author_email": parts[2],
                    "subject": parts[3],
                }
            )
    return commits


def resolve_github_user(name: str, email: str) -> str:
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


def parse_commit(subject: str) -> tuple[str, str | None, str]:
    m = re.match(r"^([a-zA-Z]+)(?:\(([^)]+)\))?!?:\s*(.+)$", subject)
    if m:
        return m.group(1).lower(), m.group(2), m.group(3)
    return "other", None, subject


def generate_markdown(version: str, commits: list[dict[str, str]]) -> str:
    categorized: dict[str, list[str]] = defaultdict(list)
    contributors: dict[str, dict] = {}

    for c in commits:
        gh_user = resolve_github_user(c["author_name"], c["author_email"])
        entry_user = contributors.setdefault(
            gh_user,
            {
                "name": c["author_name"],
                "username": gh_user,
                "avatar": f"https://github.com/{gh_user}.png?size=64",
                "count": 0,
            },
        )
        entry_user["count"] += 1

        ctype, scope, desc = parse_commit(c["subject"])
        short_hash = c["hash"][:7]
        linked_desc = re.sub(r"#(\d+)", rf"[#\1](https://github.com/{REPO_SLUG}/pull/\1)", desc)
        prefix = f"**({scope})** " if scope else ""
        categorized[ctype].append(
            f"- {prefix}{linked_desc} ([`{short_hash}`](https://github.com/{REPO_SLUG}/commit/{c['hash']})) - @{gh_user}"
        )

    raw_ver = version.lstrip("v")
    md: list[str] = [
        f"## Speed Network Watch {version}",
        "",
        "> Free, open-source native Rust + GPUI network speed monitor for Windows — zero paywalls, zero ads, zero telemetry.",
        "",
        "### Release Assets",
        f"- **Windows x64 Portable ZIP**: `SpeedNetworkWatch-v{raw_ver}-windows-x64.zip` (includes `speed-network-watch.exe`, `speed-network-watch.portable`, icons, and licenses)",
        "- **Windows x64 Standalone EXE**: `speed-network-watch.exe`",
        "- **Integrity Checksums**: `SHA256SUMS.txt` (verify before running unsigned builds)",
        "",
    ]

    rendered: set[str] = set()
    for title, types in CATEGORY_MAP:
        items: list[str] = []
        for t in types:
            if t in categorized:
                items.extend(categorized[t])
                rendered.add(t)
        if items:
            md.append(f"### {title}")
            md.extend(items)
            md.append("")

    leftover = [item for k, vals in categorized.items() if k not in rendered for item in vals]
    if leftover:
        md.append("### Other Changes")
        md.extend(leftover)
        md.append("")

    if contributors:
        md.extend(
            [
                "### Contributors",
                "| Avatar | Contributor | Commits | Profile |",
                "| :---: | :--- | :---: | :--- |",
            ]
        )
        for data in sorted(contributors.values(), key=lambda x: x["count"], reverse=True):
            avatar = f'<img src="{data["avatar"]}" width="40" height="40" />'
            md.append(
                f'| {avatar} | **{data["name"]}** | {data["count"]} | [@{data["username"]}](https://github.com/{data["username"]}) |'
            )
        md.append("")

    md.extend(
        [
            "---",
            f"**Full Changelog**: https://github.com/{REPO_SLUG}/commits/{version}",
        ]
    )
    return "\n".join(md) + "\n"


def main() -> int:
    target_version = sys.argv[1] if len(sys.argv) > 1 else "v0.1.0"
    output_path = Path(sys.argv[2] if len(sys.argv) > 2 else "release-notes.md")

    tags = [t.strip() for t in run_git(["tag", "--sort=-creatordate"]).splitlines() if t.strip()]
    prev_tag = next((t for t in tags if t != target_version), None)

    commits = get_commits_range(prev_tag, "HEAD") or get_commits_range(None, "HEAD")
    output_path.write_text(generate_markdown(target_version, commits), encoding="utf-8", newline="\n")
    print(f"Generated release notes for {target_version} ({len(commits)} commits) -> {output_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
