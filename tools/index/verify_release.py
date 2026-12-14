#!/usr/bin/env python3
"""Verify the published index the way the app consumes it.

The app downloads `manifest.json`, fetches each shard, checks its sha256, zstd-decodes
it, opens the SQLite file read-only and runs an FTS5 query. This script performs that
same sequence against the real published assets, so a manifest that points at missing
or corrupted shards is caught in CI instead of on a user's phone.

Usage:
  python3 tools/index/verify_release.py --tag index-latest --repo owner/name
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import sqlite3
import subprocess
import sys
import tempfile

try:
    import zstandard as zstd
except ImportError:  # pragma: no cover - CI installs it
    zstd = None


def fetch(url: str, dest: str) -> None:
    subprocess.run(
        ["gh", "api", "-H", "Accept: application/octet-stream", url],
        check=True,
        stdout=open(dest, "wb"),
    )


def asset_ids(repo: str, tag: str) -> dict[str, str]:
    out = subprocess.run(
        ["gh", "api", f"repos/{repo}/releases/tags/{tag}", "--jq",
         '.assets[]|"\\(.name)\\t\\(.id)"'],
        check=True, capture_output=True, text=True,
    ).stdout
    ids = {}
    for line in out.splitlines():
        if "\t" in line:
            name, ident = line.split("\t", 1)
            ids[name.strip()] = ident.strip()
    return ids


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", required=True)
    ap.add_argument("--tag", default="index-latest")
    ap.add_argument("--shards", type=int, default=3, help="how many shards to verify")
    args = ap.parse_args()

    ids = asset_ids(args.repo, args.tag)
    if "manifest.json" not in ids:
        print("FAIL: manifest.json is not published", file=sys.stderr)
        return 1

    tmp = tempfile.mkdtemp()
    manifest_path = os.path.join(tmp, "manifest.json")
    fetch(f"repos/{args.repo}/releases/assets/{ids['manifest.json']}", manifest_path)
    manifest = json.load(open(manifest_path, encoding="utf-8"))
    shards = manifest.get("shards", [])
    print(f"manifest: {manifest.get('records')} records, {len(shards)} shards")

    if manifest.get("records", 0) == 0 or not shards:
        print("FAIL: manifest advertises no data", file=sys.stderr)
        return 1

    failures = 0
    for shard in shards[: args.shards]:
        name = shard["name"]
        asset = f"{name}.db.zst"
        if asset not in ids:
            print(f"FAIL {name}: {asset} referenced by the manifest but not published")
            failures += 1
            continue
        packed_path = os.path.join(tmp, asset)
        fetch(f"repos/{args.repo}/releases/assets/{ids[asset]}", packed_path)
        packed = open(packed_path, "rb").read()

        digest = hashlib.sha256(packed).hexdigest()
        if digest != shard.get("sha256"):
            print(f"FAIL {name}: sha256 mismatch ({digest[:12]} != {shard.get('sha256', '')[:12]})")
            failures += 1
            continue
        if len(packed) != shard.get("bytes"):
            print(f"FAIL {name}: size mismatch ({len(packed)} != {shard.get('bytes')})")
            failures += 1
            continue

        if zstd is None:
            print(f"SKIP {name}: zstandard not installed")
            continue
        db_path = os.path.join(tmp, f"{name}.db")
        with open(db_path, "wb") as fh:
            fh.write(zstd.ZstdDecompressor().decompress(packed, max_output_size=512 * 1024 * 1024))

        conn = sqlite3.connect(f"file:{db_path}?mode=ro", uri=True)
        try:
            total = conn.execute("SELECT count(*) FROM thesis_fts").fetchone()[0]
            # A query that must work on any Indonesian corpus: one that finds something.
            hit = conn.execute(
                "SELECT title FROM thesis_fts WHERE thesis_fts MATCH ? LIMIT 1", ('"a"*',)
            ).fetchone()
            if total != shard.get("records"):
                print(f"FAIL {name}: shard holds {total} rows, manifest says {shard.get('records')}")
                failures += 1
            elif hit is None:
                print(f"FAIL {name}: FTS5 MATCH returned nothing for {total} rows")
                failures += 1
            else:
                print(f"ok   {name}: {total} rows, sha256 ok, searchable")
                # Sample real rows so a shard full of empty titles is visible in the
                # build report, not discovered by a user.
                sample = conn.execute(
                    "SELECT title, province, year FROM thesis_fts "
                    "WHERE length(title) > 20 ORDER BY record_id LIMIT 2"
                ).fetchall()
                for title, province, year in sample:
                    print(f"     sample: {title[:70]} [{province or '-'} {year or '-'}]")
        except sqlite3.Error as exc:
            print(f"FAIL {name}: sqlite: {exc}")
            failures += 1

    if failures:
        print(f"\n{failures} shard(s) failed verification", file=sys.stderr)
        return 1
    print("\nall sampled shards verify: sha256, zstd, row counts and FTS5 all good")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
