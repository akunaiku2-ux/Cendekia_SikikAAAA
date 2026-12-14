#!/usr/bin/env python3
"""Run a command and surface its diagnostics as GitHub annotations.

Why: the build container that develops this repo cannot read raw Actions logs
(only api.github.com is reachable), so every failure must travel through the
annotations API. Rust/clippy/Kotlin errors are emitted as `::error` workflow
commands with file/line so `pull_request` checks show exactly what broke.

Usage: python3 tools/ci/annotate.py -- <command ...>
"""

from __future__ import annotations

import os
import re
import subprocess
import sys

MAX_ANNOTATIONS = 60
MAX_MSG = 1400


ANSI = re.compile(r"\x1b\[[0-9;]*[A-Za-z]")


def esc(text: str) -> str:
    return text.replace("%", "%25").replace("\r", "").replace("\n", "%0A")


def emit(level: str, message: str, file: str | None = None, line: int | None = None, title: str = "") -> None:
    parts = [f"::{level}"]
    props = []
    if file:
        props.append(f"file={file}")
    if line:
        props.append(f"line={line}")
    if title:
        props.append(f"title={esc(title)}")
    if props:
        parts.append(" " + ",".join(props))
    parts.append("::" + esc(message[:MAX_MSG]))
    print("".join(parts), flush=True)


def publish(log_path: str) -> int:
    """Publish the tail of a build log: step summary + commit comment (best effort)."""
    import json

    if not log_path or not os.path.exists(log_path):
        print("no build log to publish")
        return 0
    with open(log_path, encoding="utf-8", errors="replace") as fh:
        fh.seek(0, os.SEEK_END)
        size = fh.tell()
        fh.seek(max(0, size - 60_000))
        tail = fh.read()
    body = "### Build failure log (tail)\n```\n" + tail[-55_000:] + "\n```\n"
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        try:
            with open(summary, "a", encoding="utf-8") as fh:
                fh.write(body)
        except OSError as exc:
            print("summary failed:", exc)
    repo = os.environ.get("GITHUB_REPOSITORY", "")
    sha = os.environ.get("GITHUB_SHA", "")
    if repo and sha:
        proc = subprocess.run(
            ["gh", "api", "--method", "POST", f"repos/{repo}/commits/{sha}/comments", "--input", "-"],
            input=json.dumps({"body": body}),
            text=True,
            capture_output=True,
        )
        print("comment:", proc.returncode, proc.stdout[:200], proc.stderr[:400])
    return 0


def main() -> int:
    argv = sys.argv[1:]
    if argv and argv[0] == "--":
        argv = argv[1:]
    if not argv:
        print("usage: annotate.py -- <command>", file=sys.stderr)
        return 2

    proc = subprocess.run(argv, capture_output=True, text=True, errors="replace")
    out = ANSI.sub("", (proc.stdout or "") + (proc.stderr or ""))
    sys.stdout.write(out)
    sys.stdout.flush()
    # Persist the raw output so a follow-up step can publish it where the
    # development sandbox can read it (raw Actions logs are unreachable there).
    log_path = os.environ.get("CENDEKIA_BUILD_LOG", "")
    if log_path:
        with open(log_path, "a", encoding="utf-8") as fh:
            fh.write(f"\n===== ${' '.join(argv)} (exit {proc.returncode}) =====\n")
            fh.write(out[-120_000:])
    if proc.returncode == 0:
        return 0

    lines = out.splitlines()
    # rustc/clippy style: "error[E0308]: msg" followed by " --> path:line:col"
    diag = re.compile(r"^(?P<sev>error|warning)(\[(?P<code>[A-Z]\d+)\])?: (?P<msg>.*)$")
    loc = re.compile(r"^\s*--> (?P<file>[^:]+):(?P<line>\d+):(?P<col>\d+)")
    # kotlin javac style: "e: file:///path/File.kt:123:4 message"
    kt = re.compile(r"^e: (?P<file>[^:\s]+\.kt):(?P<line>\d+):(?P<col>\d+) (?P<msg>.*)$")
    # gradle: "File.kt:123:4: error: message"
    gj = re.compile(r"^(?P<file>[^\s:]+\.kt):(?P<line>\d+):(?P<col>\d+) error: (?P<msg>.*)$")

    count = 0
    collected: list[str] = []
    pending: tuple[str, str] | None = None
    snippet_until = -1
    for idx, raw in enumerate(lines):
        if collected and idx == snippet_until and raw.strip().startswith(("|", "=", "note:", "expected", "found", "help:")) and len(collected) < MAX_ANNOTATIONS:
            collected[-1] += " | " + raw.strip()[:160]
            snippet_until = idx + 1
            continue
        m = kt.match(raw)
        if m and count < MAX_ANNOTATIONS:
            emit("error", m.group("msg"), m.group("file"), int(m.group("line")), "kotlin")
            collected.append(f"{m.group('file')}:{m.group('line')} {m.group('msg')}")
            count += 1
            continue
        m = gj.match(raw)
        if m and count < MAX_ANNOTATIONS:
            emit("error", m.group("msg"), m.group("file"), int(m.group("line")), "kotlin")
            collected.append(f"{m.group('file')}:{m.group('line')} {m.group('msg')}")
            count += 1
            continue
        m = diag.match(raw)
        if m:
            pending = (m.group("sev"), m.group("msg"))
            continue
        if raw.startswith("error:") and count < MAX_ANNOTATIONS:
            msg = raw[len("error:"):].strip()
            collected.append(f"(no location) {msg}")
            count += 1
            continue
        m = loc.match(raw)
        if m and pending and count < MAX_ANNOTATIONS:
            sev, msg = pending
            emit("error" if sev == "error" else "warning", msg, m.group("file"), int(m.group("line")), "rust")
            if sev == "error":
                collected.append(f"{m.group('file')}:{m.group('line')} {msg}")
            snippet_until = idx + 1
            count += 1
            pending = None
            continue

    if count == 0:
        head = "\n".join(lines[:200])
        emit("error", f"`{' '.join(argv)}` failed (exit {proc.returncode}); no parseable diagnostics. First 200 lines:\n{head}", title="command failed")
    else:
        # GitHub silently drops very large annotations, so post small numbered chunks.
        chunks: list[str] = []
        cur = ""
        for line in collected:
            if len(cur) + len(line) + 1 > 1200:
                chunks.append(cur)
                cur = ""
            cur += line + "\n"
        if cur:
            chunks.append(cur)
        for i, chunk in enumerate(chunks[:20]):
            emit("error", f"[{i + 1}/{len(chunks)}] `{' '.join(argv)}`:\n{chunk}", title=f"diagnostics {i + 1}")
    return proc.returncode


if __name__ == "__main__" and len(sys.argv) > 1 and sys.argv[1] == "publish":
    raise SystemExit(publish(sys.argv[2] if len(sys.argv) > 2 else ""))
elif __name__ == "__main__":
    try:
        raise SystemExit(main())
    except SystemExit:
        raise
    except Exception as exc:  # never mask the build's own failure
        print(f"::error title=annotate.py crashed::{type(exc).__name__}: {exc}")
        raise SystemExit(1)
