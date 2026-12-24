#!/usr/bin/env python3
"""Verify SemVer 2.0.0 version synchronization across all project manifests.

Checks:
  - Cargo.toml [workspace.package].version is valid SemVer 2.0.0
  - Internal workspace dependency versions in Cargo.toml match workspace version
  - release-gate.json "version" matches workspace version
  - Cargo.lock versions for all workspace crates match workspace version
  - scripts/installer.nsi (when present) matches workspace version
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

SEMVER_RE = re.compile(
    r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)"
    r"(?:-((?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*)"
    r"(?:\.(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*))*))?"
    r"(?:\+([0-9a-zA-Z-]+(?:\.[0-9a-zA-Z-]+)*))?$"
)

WORKSPACE_CRATES = (
    "speed-network-watch-core",
    "speed-network-watch-platform",
    "speed-network-watch-services",
    "speed-network-watch-ui",
    "speed-network-watch-app",
)


def parse_toml(path: Path) -> dict:
    try:
        import tomllib  # Python 3.11+

        return tomllib.loads(path.read_text(encoding="utf-8"))
    except ModuleNotFoundError:
        text = path.read_text(encoding="utf-8")
        m = re.search(r'(?ms)^\[workspace\.package\].*?^version\s*=\s*"([^"]+)"', text)
        if not m:
            raise RuntimeError("Could not parse [workspace.package].version from Cargo.toml")
        return {"workspace": {"package": {"version": m.group(1)}, "dependencies": {}}}


def main() -> int:
    errors: list[str] = []

    cargo_toml = ROOT / "Cargo.toml"
    data = parse_toml(cargo_toml)
    ws_version = data["workspace"]["package"]["version"]

    if not SEMVER_RE.match(ws_version):
        errors.append(f"Cargo.toml version '{ws_version}' is not valid SemVer 2.0.0")

    ws_deps = data["workspace"].get("dependencies", {})
    for crate in WORKSPACE_CRATES:
        entry = ws_deps.get(crate)
        if isinstance(entry, dict) and "version" in entry and entry["version"] != ws_version:
            errors.append(
                f"Cargo.toml [workspace.dependencies].{crate} is '{entry['version']}', expected '{ws_version}'"
            )

    gate_path = ROOT / "release-gate.json"
    if not gate_path.is_file():
        errors.append("release-gate.json is missing")
    else:
        gate = json.loads(gate_path.read_text(encoding="utf-8"))
        gate_ver = str(gate.get("version", ""))
        if gate_ver != ws_version:
            errors.append(f"release-gate.json version is '{gate_ver}', expected '{ws_version}'")
        if not isinstance(gate.get("release_enabled"), bool):
            errors.append("release-gate.json 'release_enabled' must be a boolean")

    lock_path = ROOT / "Cargo.lock"
    if lock_path.is_file():
        lock_text = lock_path.read_text(encoding="utf-8")
        for block in lock_text.split("[[package]]")[1:]:
            name_m = re.search(r'(?m)^name\s*=\s*"([^"]+)"', block)
            ver_m = re.search(r'(?m)^version\s*=\s*"([^"]+)"', block)
            if name_m and ver_m and name_m.group(1) in WORKSPACE_CRATES:
                if ver_m.group(1) != ws_version:
                    errors.append(
                        f"Cargo.lock {name_m.group(1)} is '{ver_m.group(1)}', expected '{ws_version}'"
                    )

    nsi_path = ROOT / "scripts" / "installer.nsi"
    if nsi_path.is_file():
        nsi_text = nsi_path.read_text(encoding="utf-8")
        if ws_version not in nsi_text:
            errors.append(f"scripts/installer.nsi does not reference version '{ws_version}'")

    if errors:
        print(f"VERSION SYNC FAILED ({len(errors)} issue(s)):", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    print(f"Version sync passed (v{ws_version}).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
