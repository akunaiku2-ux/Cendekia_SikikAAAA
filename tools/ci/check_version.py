#!/usr/bin/env python3
"""Fail when the version the app reports disagrees with the release being published.

The 1.0.2 release shipped while every surface still said 1.0.0: `versionName` was
hardcoded, `versionCode` was still 1 (so Android would have refused to upgrade an
earlier build), and the JNI `version` op, the HTTP User-Agent and exported bundles all
reported a different number again. Nothing noticed, because nothing compared them.

Run from the repository root:

    python3 tools/ci/check_version.py            # compare against README's latest release
    python3 tools/ci/check_version.py v1.0.2     # compare against an explicit tag

Exit code is 0 when every surface agrees, 1 otherwise.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

# file -> (regex whose first group is the version)
SURFACES = {
    "core/cendekia-ffi/src/lib.rs": r'pub const VERSION: &str = "([^"]+)"',
    "core/cendekia-sources/src/http.rs": r'pub const VERSION: &str = "([^"]+)"',
}

README_RX = re.compile(r"v(\d+\.\d+\.\d+)")


def read(path: str, rx: str) -> str | None:
    text = (ROOT / path).read_text(encoding="utf-8")
    match = re.search(rx, text)
    return match.group(1) if match else None


def readme_version() -> str | None:
    match = README_RX.search((ROOT / "README.md").read_text(encoding="utf-8"))
    return match.group(1) if match else None


def version_code(name: str) -> int:
    """Must match the formula in app/build.gradle.kts."""
    major, minor, patch = (int(p) for p in name.split("."))
    return major * 10_000 + minor * 100 + patch


def main() -> int:
    tag = sys.argv[1] if len(sys.argv) > 1 else None
    want = (tag or readme_version() or "").removeprefix("v")
    if not want:
        print("check_version: cannot determine the target version", file=sys.stderr)
        return 1

    print(f"target version: {want}  (versionCode {version_code(want)})")
    failures = 0
    for path, rx in SURFACES.items():
        found = read(path, rx)
        if found is None:
            print(f"  ?? {path}: no version found")
            failures += 1
        elif found != want:
            print(f"  FAIL {path}: {found} != {want}")
            failures += 1
        else:
            print(f"  ok   {path}: {found}")

    # The Gradle side must not hardcode a version any more; it derives from the tag/README.
    gradle = (ROOT / "app/build.gradle.kts").read_text(encoding="utf-8")
    if re.search(r'versionName\s*=\s*"', gradle):
        print("  FAIL app/build.gradle.kts: versionName is hardcoded again")
        failures += 1
    else:
        print("  ok   app/build.gradle.kts: version derived from tag/README")

    if failures:
        print(f"\n{failures} mismatch(es)")
        return 1
    print("\nall version surfaces agree")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
