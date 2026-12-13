#!/usr/bin/env python3
"""Merge harvested JSONL corpora, keeping one row per work.

The weekly index must only ever grow: a bad network day at one repository should not
shrink what users can search. Each run therefore merges the previous corpus (cached
as a release asset) with the fresh harvest instead of replacing it.

Usage:
  python3 tools/harvest/merge.py --old data/theses.jsonl --new data/theses.weekly.jsonl \
      --out data/theses.jsonl
"""
from __future__ import annotations

import argparse
import json
import sys


def load(path: str) -> dict[str, dict]:
    rows: dict[str, dict] = {}
    try:
        with open(path, encoding="utf-8") as fh:
            for line in fh:
                line = line.strip()
                if not line:
                    continue
                try:
                    row = json.loads(line)
                except ValueError:
                    continue
                key = row.get("record_id") or f"{row.get('repository', '')}:{row.get('title', '')}"
                if not key or key == ":":
                    continue
                rows[key] = row
    except FileNotFoundError:
        pass
    return rows


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--old", default="data/theses.jsonl")
    ap.add_argument("--new", default="data/theses.weekly.jsonl")
    ap.add_argument("--out", default="data/theses.jsonl")
    args = ap.parse_args()

    old = load(args.old)
    new = load(args.new)
    before = len(old)
    merged = {**old, **new}  # a fresh row wins over a stale copy of the same work

    with open(args.out, "w", encoding="utf-8") as fh:
        for row in merged.values():
            fh.write(json.dumps(row, ensure_ascii=False) + "\n")

    print(
        f"merged {before} cached + {len(new)} fresh -> {len(merged)} unique records",
        file=sys.stderr,
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
