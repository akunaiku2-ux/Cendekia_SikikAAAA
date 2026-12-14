#!/usr/bin/env python3
"""Structural validation for this repo's workflow files.

`yamllint` proves the YAML is well-formed; it cannot know GitHub's schema. This catches
the mistakes that actually break runs and that a YAML parser happily accepts:
a `needs:` to a nonexistent job, an `if:` referencing a job outside `needs`, unknown
top-level keys, malformed `uses:` strings, and run blocks that fail `bash -n`.

Usage: python3 tools/ci/check_workflows.py [.github/workflows]
"""
from __future__ import annotations

import glob
import os
import re
import subprocess
import sys
import tempfile

import yaml

TOP_LEVEL = {"name", "run-name", "on", "env", "defaults", "concurrency", "permissions", "jobs"}
ACTION_RX = re.compile(r"^[\w.-]+/[\w./-]+@[\w.@/-]+$")


def check(path: str) -> list[str]:
    errors: list[str] = []
    with open(path, encoding="utf-8") as fh:
        doc = yaml.safe_load(fh)
    if not isinstance(doc, dict):
        return [f"{path}: not a mapping"]

    for key in doc:
        if key is True:  # bare `on:` parses as boolean True under YAML 1.1
            continue
        if key not in TOP_LEVEL:
            errors.append(f"unknown top-level key: {key!r}")

    jobs = doc.get("jobs") or {}
    if not jobs:
        errors.append("no jobs defined")

    concurrency = doc.get("concurrency")
    if concurrency is None:
        errors.append("no concurrency block (duplicate runs are not cancelled)")
    elif isinstance(concurrency, dict):
        if "github.ref" not in str(concurrency.get("group", "")):
            errors.append("concurrency.group does not include github.ref")

    for name, job in jobs.items():
        if not isinstance(job, dict):
            errors.append(f"job {name}: not a mapping")
            continue
        needs = job.get("needs") or []
        if isinstance(needs, str):
            needs = [needs]
        for dep in needs:
            if dep not in jobs:
                errors.append(f"job {name}: needs unknown job {dep!r}")

        condition = job.get("if")
        if isinstance(condition, str):
            for ref in re.findall(r"needs\.([\w-]+)", condition):
                if ref not in needs:
                    errors.append(f"job {name}: if references needs.{ref} outside needs")

        steps = job.get("steps") or []
        if not steps:
            errors.append(f"job {name}: no steps")
        for i, step in enumerate(steps, 1):
            uses = step.get("uses")
            if uses and not ACTION_RX.match(str(uses)):
                errors.append(f"job {name} step {i}: malformed action {uses!r}")
            if uses and "run" in step:
                errors.append(f"job {name} step {i}: has both uses and run")
            script = step.get("run")
            if script:
                with tempfile.NamedTemporaryFile("w", suffix=".sh", delete=False) as tmp:
                    tmp.write(str(script))
                    tmp_path = tmp.name
                result = subprocess.run(["bash", "-n", tmp_path], capture_output=True, text=True)
                os.unlink(tmp_path)
                if result.returncode != 0:
                    errors.append(
                        f"job {name} step {i}: bash syntax error: {result.stderr.strip()[:200]}"
                    )
    return errors


def main() -> int:
    root = sys.argv[1] if len(sys.argv) > 1 else ".github/workflows"
    files = sorted(glob.glob(os.path.join(root, "*.yml")))
    if not files:
        print(f"no workflows under {root}", file=sys.stderr)
        return 1
    failures = 0
    for path in files:
        problems = check(path)
        if problems:
            failures += 1
            print(f"FAIL {os.path.basename(path)}")
            for p in problems:
                print(f"     {p}")
        else:
            print(f"ok   {os.path.basename(path)}")
    print(f"\n{len(files) - failures}/{len(files)} workflows valid")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main())
