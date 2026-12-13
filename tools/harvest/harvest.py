#!/usr/bin/env python3
"""Harvest Indonesian thesis/paper metadata via OAI-PMH.

Sources are public repositories that expose OAI-PMH. Repositories and the
`--sets` list are user-editable; only the Dublin Core subset we use is kept.

Usage:
  python3 tools/harvest/harvest.py --out data/theses.jsonl --limit 20000
  python3 tools/harvest/harvest.py --endpoint https://repo.example/oai --limit 500
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
import time
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET

# Politeness plus the reason the harvest works at all: repositories that answer a
# browser-like client reject urllib's default `Python-urllib/3.x` with 403.
UA = "Cendekia-harvest/1.0 (+https://github.com/akunaiku2-ux/Cendekia_SikikAAAA)"

NS = {
    "oai": "http://www.openarchives.org/OAI/2.0/",
    "dc": "http://purl.org/dc/elements/1.1/",
    "oai_dc": "http://www.openarchives.org/OAI/2.0/oai_dc/",
}

# Public OAI-PMH endpoints that answered `verb=Identify` *from CI* and returned real
# oai_dc records (see tools/harvest/probe.py). The campus repositories that were
# listed here before -- uinsu, unimal, unsyiah, garuda -- are unreachable from GitHub
# runners (404 / expired certificate / NXDOMAIN), so they live in
# data/oai_repositories.json instead, where a failure costs nothing.
DEFAULT_ENDPOINTS = [
    # DOAJ indexes the large Indonesian open-access journal base (258 records/page).
    ("doaj", "https://doaj.org/oai"),
    # Neliti is Indonesian-first (146 records/page).
    ("neliti", "https://www.neliti.com/oai"),
]

PROVINCE_HINTS = {
    "aceh": "Aceh", "sumatera utara": "Sumatera Utara", "sumatera barat": "Sumatera Barat",
    "riau": "Riau", "jambi": "Jambi", "bengkulu": "Bengkulu", "lampung": "Lampung",
    "palembang": "Sumatera Selatan", "sumatera selatan": "Sumatera Selatan",
    "jakarta": "DKI Jakarta", "bandung": "Jawa Barat", "jawa barat": "Jawa Barat",
    "semarang": "Jawa Tengah", "jawa tengah": "Jawa Tengah", "yogyakarta": "DI Yogyakarta",
    "surabaya": "Jawa Timur", "malang": "Jawa Timur", "jawa timur": "Jawa Timur",
    "bali": "Bali", "denpasar": "Bali", "mataram": "Nusa Tenggara Barat",
    "kupang": "Nusa Tenggara Timur", "pontianak": "Kalimantan Barat",
    "banjarmasin": "Kalimantan Selatan", "samarinda": "Kalimantan Timur",
    "makassar": "Sulawesi Selatan", "manado": "Sulawesi Utara", "palu": "Sulawesi Tengah",
    "kendari": "Sulawesi Tenggara", "ambon": "Maluku", "jayapura": "Papua",
}


def guess_province(text: str) -> str:
    low = (text or "").lower()
    for needle, province in PROVINCE_HINTS.items():
        if needle in low:
            return province
    return ""


def text_of(node, path: str) -> str:
    found = node.find(path, NS)
    return (found.text or "").strip() if found is not None and found.text else ""


def first_dc(record, name: str) -> str:
    for el in record.findall(f"oai_dc:dc/dc:{name}", NS):
        if el.text and el.text.strip():
            return el.text.strip()
    return ""


def all_dc(record, name: str) -> list[str]:
    return [el.text.strip() for el in record.findall(f"oai_dc:dc/dc:{name}", NS) if el.text and el.text.strip()]


def record_digest(identifier: str, title: str) -> str:
    """Stable 12-digit id. Python's hash() is salted per process, which would give a
    harvested thesis a new id on every run and churn the shards needlessly."""
    digest = hashlib.sha1((identifier + "\x00" + title).encode("utf-8")).hexdigest()
    return str(int(digest[:15], 16) % (10 ** 12))


def harvest_endpoint(name: str, endpoint: str, limit: int, delay: float):
    token = None
    yielded = 0
    while yielded < limit:
        params = {"verb": "ListRecords", "metadataPrefix": "oai_dc"}
        if token:
            params = {"verb": "ListRecords", "resumptionToken": token}
        url = endpoint + ("&" if "?" in endpoint else "?") + urllib.parse.urlencode(params)
        try:
            req = urllib.request.Request(url, headers={"User-Agent": UA})
            with urllib.request.urlopen(req, timeout=30) as resp:
                body = resp.read()
        except Exception as exc:  # noqa: BLE001 - network best effort
            print(f"[{name}] fetch failed: {exc}", file=sys.stderr)
            # A dead or empty repository must not stop the remaining endpoints.
            return
        try:
            root = ET.fromstring(body)
        except ET.ParseError as exc:
            print(f"[{name}] bad XML: {exc}", file=sys.stderr)
            return
        for record in root.findall(".//oai:record", NS):
            if yielded >= limit:
                break
            title = first_dc(record, "title")
            if not title:
                continue
            identifier = first_dc(record, "identifier")
            subjects = "; ".join(all_dc(record, "subject")[:5])
            creators = "; ".join(all_dc(record, "creator")[:6])
            date = first_dc(record, "date")
            year = ""
            m = re.search(r"(19|20)\d{2}", date)
            if m:
                year = m.group(0)
            kind = "thesis" if re.search(r"skripsi|thesis|tesis|disertasi", (title + subjects).lower()) else "article"
            url = ""
            for ident in all_dc(record, "identifier"):
                if ident.startswith("http"):
                    url = ident
                    break
            doi = ""
            for ident in all_dc(record, "identifier"):
                m2 = re.search(r"10\.\d{4,9}/\S+", ident)
                if m2:
                    doi = m2.group(0).rstrip(".")
                    break
            yield {
                "record_id": f"{name}:{record_digest(identifier, title)}",
                "title": re.sub(r"\s+", " ", title),
                "authors": creators,
                "abstract_": re.sub(r"\s+", " ", first_dc(record, "description"))[:2000],
                "subjects": subjects,
                "repository": name,
                "province": guess_province(creators + " " + subjects + " " + title),
                "year": year,
                "kind": kind,
                "url": url,
                "doi": doi,
                "lang": "id",
            }
            yielded += 1
        token_el = root.find(".//oai:resumptionToken", NS)
        token = token_el.text if token_el is not None else None
        if not token:
            return
        time.sleep(delay)


def load_doaj_endpoints(limit: int = 40) -> list[tuple[str, str]]:
    """Discover Indonesian journal OAI-PMH endpoints from DOAJ.

    The payload shape is not contractual, so instead of trusting field names we scan
    the raw text for OAI-looking URLs. A shape change degrades to zero endpoints
    rather than crashing the weekly run.
    """
    url = "https://doaj.org/api/search/journals/country%3AIndonesia?pageSize=100&page=1"
    try:
        req = urllib.request.Request(url, headers={"User-Agent": UA})
        with urllib.request.urlopen(req, timeout=45) as resp:
            text = resp.read().decode("utf-8", "replace")
    except Exception as exc:  # noqa: BLE001 - discovery is best effort
        print(f"[doaj] discovery failed: {exc}", file=sys.stderr)
        return []
    found: list[tuple[str, str]] = []
    seen = {u for _n, u in DEFAULT_ENDPOINTS}
    for match in re.finditer(r"https?://[^\s\"'<>\\]+", text):
        link = match.group(0).rstrip(".,)\"'")
        low = link.lower()
        if not (low.endswith(("/oai", "/oai/", "/oai2.php", "/oai.php")) or "/oai" in low):
            continue
        if link in seen:
            continue
        seen.add(link)
        slug = re.sub(r"[^a-z0-9]+", "-", low.split("//", 1)[-1]).strip("-")[:40]
        found.append((slug or f"doaj-{len(found)}", link))
        if len(found) >= limit:
            break
    print(f"[doaj] discovered {len(found)} OAI-PMH endpoints", file=sys.stderr)
    return found


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default="data/theses.jsonl")
    parser.add_argument("--limit", type=int, default=5000, help="records per endpoint")
    parser.add_argument("--endpoint", action="append", default=[], help="extra endpoint (name=url)")
    parser.add_argument("--delay", type=float, default=1.0)
    parser.add_argument(
        "--discover-doaj",
        action="store_true",
        help="add Indonesian journal OAI-PMH endpoints discovered from DOAJ",
    )
    args = parser.parse_args()

    # Built-ins stay: the config file *adds* and overrides by name, it does not replace
    # the list (otherwise one small file silently drops the largest portals).
    endpoints: list[tuple[str, str]] = list(DEFAULT_ENDPOINTS)
    cfg = os.path.join(os.path.dirname(__file__), "..", "..", "data", "oai_repositories.json")
    if os.path.exists(cfg):
        try:
            with open(cfg, encoding="utf-8") as fh:
                extra = [(row["name"], row["url"]) for row in json.load(fh) if row.get("url")]
        except (ValueError, KeyError, TypeError) as exc:
            print(f"[config] data/oai_repositories.json ignored: {exc}", file=sys.stderr)
        else:
            names = {n for n, _u in endpoints}
            for name, url in extra:
                if name in names:
                    endpoints = [(n, url if n == name else u) for n, u in endpoints]
                else:
                    endpoints.append((name, url))
                    names.add(name)
    if args.discover_doaj:
        endpoints.extend(load_doaj_endpoints())
    for spec in args.endpoint:
        if "=" in spec:
            n, u = spec.split("=", 1)
            endpoints.append((n, u))

    total = 0
    with open(args.out, "w", encoding="utf-8") as out:
        for name, url in endpoints:
            for row in harvest_endpoint(name, url, args.limit, args.delay):
                out.write(json.dumps(row, ensure_ascii=False) + "\n")
                total += 1
            print(f"[{name}] total so far: {total}", file=sys.stderr)
    print(f"wrote {total} records to {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
