#!/usr/bin/env python3
"""Probe candidate OAI-PMH endpoints and report which ones actually answer.

The weekly harvest runs on GitHub-hosted runners, whose egress differs from a
developer machine: campus repositories are sometimes unreachable from there even
when they work locally. This probe answers the only question that matters before
trusting an endpoint list -- "does `verb=Identify` answer *from CI*?" -- and
reports the outcome without depending on the (occasionally unavailable) run log.

Usage:
  python3 tools/harvest/probe.py --out probe.txt
"""
from __future__ import annotations

import argparse
import json
import re
import urllib.error
import urllib.request

CANDIDATES = [
    ("doaj-articles", "https://doaj.org/oai"),
    ("datacite", "https://oai.datacite.org/oai"),
    ("openaire-alt", "https://services.openaire.eu/oai"),
    ("neliti", "https://www.neliti.com/oai"),
    ("garuda", "https://garuda.kemdikbud.go.id/oai"),
    ("uinsu", "https://repository.uinsu.ac.id/oai2.php"),
    ("unimal", "https://repository.unimal.ac.id/oai2.php"),
    ("unsyiah", "https://repository.unsyiah.ac.id/oai2.php"),
    ("unand", "https://repo.unand.ac.id/oai2.php"),
    ("undip", "https://eprints.undip.ac.id/oai2.php"),
    ("unair", "https://repository.unair.ac.id/oai2.php"),
    ("unpad", "https://repository.unpad.ac.id/oai2.php"),
    ("ugm-etd", "https://etd.repository.ugm.ac.id/oai"),
    ("ui-lib", "https://lib.ui.ac.id/oai2.php"),
    ("uin-suka", "https://ejournal.uin-suka.ac.id/oai"),
    ("its-digilib", "https://digilib.its.ac.id/oai"),
    ("unhas", "https://repository.unhas.ac.id/oai2.php"),
    ("uny", "https://eprints.uny.ac.id/oai2.php"),
    ("ums", "https://eprints.ums.ac.id/oai2.php"),
    ("uin-malang", "https://repository.uin-malang.ac.id/oai2.php"),
]


def probe(url: str, timeout: int = 25) -> tuple[str, str]:
    sep = "&" if "?" in url else "?"
    target = f"{url}{sep}verb=Identify"
    req = urllib.request.Request(target, headers={"User-Agent": "Cendekia-harvest-probe/1.0"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            body = resp.read(4000).decode("utf-8", "replace")
            code = resp.status
    except urllib.error.HTTPError as exc:
        return f"HTTP {exc.code}", ""
    except Exception as exc:  # noqa: BLE001 - we are literally measuring failures
        return f"ERR {type(exc).__name__}", str(exc)[:120]
    name = ""
    marker = "<repositoryName>"
    if marker in body:
        name = body.split(marker, 1)[1].split("</repositoryName>", 1)[0].strip()[:60]
    ok = "OK" if ("<Identify" in body and "OAI-PMH" in body) else "UNEXPECTED"
    return f"{ok} {code}", name


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default="probe.txt")
    parser.add_argument("--json", default="")
    args = parser.parse_args()

    rows = []
    lines = []
    for name, url in CANDIDATES:
        status, detail = probe(url)
        rows.append({"name": name, "url": url, "status": status, "detail": detail})
        line = f"{name:14} {status:16} {url:44} {detail}"
        lines.append(line)
        print(line, flush=True)

    # Identify proves the endpoint is alive; it says nothing about whether metadata is
    # actually retrievable. Ask for one page of records from the survivors.
    lines.append("")
    lines.append("record sample (ListRecords, oai_dc):")
    for name, url in CANDIDATES:
        if not any(r["name"] == name and r["status"].startswith("OK") for r in rows):
            continue
        sep = "&" if "?" in url else "?"
        target = f"{url}{sep}verb=ListRecords&metadataPrefix=oai_dc"
        try:
            req = urllib.request.Request(
                target, headers={"User-Agent": "Cendekia-harvest-probe/1.0"}
            )
            with urllib.request.urlopen(req, timeout=45) as resp:
                body = resp.read(400_000).decode("utf-8", "replace")
            n = body.count("<record>") + body.count("<record ")
            has_dc = "oai_dc" in body
            err = ""
            for tag in ("<error", "<Error"):
                if tag in body:
                    err = " ERRMSG:" + body.split(tag, 1)[1][:110].replace("\n", " ")
                    break
            # Keep the head of the payload so a parser failure is diagnosable from the
            # comment alone -- the run log endpoint is not always available.
            head = body[:300].replace("\n", " ").replace("`", "'")
            # Show every distinct dc element in the payload: that is what tells a journal
            # record (publisher, issn, volume) from an article record (title+creator).
            tags = sorted(set(re.findall(r"<dc:([a-zA-Z]+)", body)))
            detail = f"records={n} dc={has_dc} tags={','.join(tags)}{err} | {head}"
        except Exception as exc:  # noqa: BLE001
            detail = f"ERR {type(exc).__name__}: {str(exc)[:80]}"
        line = f"{name:14} {detail}"
        lines.append(line)
        print(line, flush=True)

    working = [r for r in rows if r["status"].startswith("OK")]
    summary = f"{len(working)}/{len(rows)} endpoints answered Identify"
    lines.append("")
    lines.append(summary)

    # Write once, at the end, so the comment carries the record sample too.
    with open(args.out, "w", encoding="utf-8") as fh:
        fh.write("\n".join(lines) + "\n")
    if args.json:
        with open(args.json, "w", encoding="utf-8") as fh:
            json.dump(rows, fh, indent=2)
    print(f"\n{summary}", flush=True)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
