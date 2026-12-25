#!/usr/bin/env python3
"""Validate community/catalog.json and website/catalog.json parity and basic Schema v2 rules."""
from __future__ import annotations

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def main() -> int:
    comm_path = ROOT / "community" / "catalog.json"
    web_path = ROOT / "website" / "catalog.json"
    if not comm_path.is_file():
        print("ERROR: community/catalog.json missing", file=sys.stderr)
        return 1
    raw_comm = comm_path.read_text(encoding="utf-8")
    data = json.loads(raw_comm)
    entries = data.get("entries")
    if not isinstance(entries, list) or not entries:
        print("ERROR: catalog entries must be a non-empty list", file=sys.stderr)
        return 1

    seen_ids: set[str] = set()
    errors: list[str] = []
    for idx, entry in enumerate(entries):
        if not isinstance(entry, dict):
            errors.append(f"entry[{idx}] is not an object")
            continue
        eid = str(entry.get("id", "")).strip()
        if not eid:
            errors.append(f"entry[{idx}] missing id")
        elif eid in seen_ids:
            errors.append(f"duplicate id: {eid}")
        seen_ids.add(eid)
        kind = entry.get("kind")
        if kind not in ("theme", "shape"):
            errors.append(f"{eid}: invalid kind {kind!r}")
        if kind == "theme" and not isinstance(entry.get("theme"), dict):
            errors.append(f"{eid}: missing theme object")
        if kind == "shape" and not isinstance(entry.get("shape"), dict):
            errors.append(f"{eid}: missing shape object")

    if web_path.is_file():
        if web_path.read_text(encoding="utf-8") != raw_comm:
            errors.append("website/catalog.json is out of sync with community/catalog.json")

    if errors:
        print(f"CATALOG VALIDATION FAILED ({len(errors)} issue(s)):", file=sys.stderr)
        for err in errors:
            print(f"  - {err}", file=sys.stderr)
        return 1

    print(f"Catalog validation passed ({len(entries)} entries, parity OK).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
