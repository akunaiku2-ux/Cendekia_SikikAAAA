#!/usr/bin/env python3
"""Fail when a bundled asset is dead weight, or a documented one does not exist.

The glossary bug is the reason this exists: `assets/glossary.json` shipped in every
APK, three documents said it was loaded, and `op_expand` passed an empty slice. Nothing
linked the claim to the code, so nothing noticed.

Two rules, both cheap and both about the APK:
  1. Every file under `app/src/main/assets/` must be named somewhere in Rust or Kotlin.
     An asset no code mentions is bytes the user pays to download and never sees.
  2. Every `assets/<name>` mentioned in the docs must exist on disk.

This cannot prove an asset is *used*, only that it is *referenced*; rule 1 still catches
the exact shape of the bug that happened (file shipped, nothing references it).

Usage: python3 tools/ci/check_assets.py
"""
from __future__ import annotations

import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
ASSETS = ROOT / "app" / "src" / "main" / "assets"
DOC_GLOBS = ["docs/*.md", "data/README.md", "README.md"]
SKIP_DIRS = {".git", "target", "build", "node_modules", ".gradle"}


def code_text() -> str:
    """Every Rust/Kotlin source line, for substring matching of asset file names."""
    chunks: list[str] = []
    for base, dirs, files in os.walk(ROOT):
        dirs[:] = [d for d in dirs if d not in SKIP_DIRS]
        for name in files:
            if name.endswith((".rs", ".kt")):
                try:
                    chunks.append((Path(base) / name).read_text(encoding="utf-8", errors="replace"))
                except OSError:
                    continue
    return "\n".join(chunks)


def main() -> int:
    failures = 0
    text = code_text()

    bundled: list[str] = []
    if ASSETS.is_dir():
        for base, _, files in os.walk(ASSETS):
            for name in files:
                bundled.append(os.path.relpath(os.path.join(base, name), ASSETS))
    else:
        print(f"  ?? no asset directory at {ASSETS}")
        return 1

    print(f"bundled assets: {len(bundled)}")
    for rel in sorted(bundled):
        leaf = os.path.basename(rel)
        if leaf in text:
            print(f"  ok   {rel} is referenced in code")
        else:
            print(f"  FAIL {rel} is bundled but no Rust/Kotlin file mentions it")
            failures += 1

    documented: dict[str, list[str]] = {}
    for pattern in DOC_GLOBS:
        for path in ROOT.glob(pattern):
            for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                for name in re.findall(r"assets/([\w./-]+)", line):
                    documented.setdefault(name, []).append(
                        f"{path.relative_to(ROOT)}:{n}"
                    )

    for name, where in sorted(documented.items()):
        if (ASSETS / name).exists():
            print(f"  ok   docs reference assets/{name}, which exists")
        else:
            print(f"  FAIL docs reference assets/{name}, which is not on disk")
            for w in where:
                print(f"         {w}")
            failures += 1

    if failures:
        print(f"\n{failures} asset problem(s)")
        return 1
    print("\nassets consistent")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
