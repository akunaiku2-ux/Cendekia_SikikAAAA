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
    # Campus names matter more than city names in repository metadata: a record says
    # "Universitas Syiah Kuala", almost never "Banda Aceh".
    "syiah kuala": "Aceh", "unsyiah": "Aceh", "ar-raniry": "Aceh", "arraniry": "Aceh",
    "malikussaleh": "Aceh", "unimal": "Aceh", "samudra": "Aceh",
    "universitas sumatera utara": "Sumatera Utara", "usu": "Sumatera Utara",
    "negeri medan": "Sumatera Utara", "nommensen": "Sumatera Utara",
    "andalas": "Sumatera Barat", "unand": "Sumatera Barat", "padang": "Sumatera Barat",
    "negeri padang": "Sumatera Barat", "bengkulu": "Bengkulu",
    "lampung": "Lampung", "sriwijaya": "Sumatera Selatan", "palembang": "Sumatera Selatan",
    "jambi": "Jambi", "riau": "Riau", "islam negeri sultan syarif": "Riau",
    "indonesia": "DKI Jakarta", "universitas indonesia": "DKI Jakarta",
    "uin jakarta": "DKI Jakarta", "pajajaran": "Jawa Barat", "padjadjaran": "Jawa Barat",
    "itb": "Jawa Barat", "bandung": "Jawa Barat", "bogor": "Jawa Barat",
    "diponegoro": "Jawa Tengah", "undip": "Jawa Tengah", "negeri semarang": "Jawa Tengah",
    "sebelas maret": "Jawa Tengah", "uns": "Jawa Tengah", "gadjah mada": "DI Yogyakarta",
    "ugm": "DI Yogyakarta", "yogyakarta": "DI Yogyakarta", "sunankalijaga": "DI Yogyakarta",
    "islam negeri sunan kalijaga": "DI Yogyakarta", "airlangga": "Jawa Timur",
    "unair": "Jawa Timur", "brawijaya": "Jawa Timur", "its": "Jawa Timur",
    "negeri malang": "Jawa Timur", "jember": "Jawa Timur", "surabaya": "Jawa Timur",
    "udayana": "Bali", "unud": "Bali", "bali": "Bali",
    "mataram": "Nusa Tenggara Barat", "ntb": "Nusa Tenggara Barat",
    "nusa cendana": "Nusa Tenggara Timur", "undana": "Nusa Tenggara Timur",
    "tanjungpura": "Kalimantan Barat", "untan": "Kalimantan Barat",
    "lambung mangkurat": "Kalimantan Selatan", "ulm": "Kalimantan Selatan",
    "mulawarman": "Kalimantan Timur", "unmul": "Kalimantan Timur",
    "palangkaraya": "Kalimantan Tengah", "hasanuddin": "Sulawesi Selatan",
    "unhas": "Sulawesi Selatan", "makassar": "Sulawesi Selatan",
    "sam ratulangi": "Sulawesi Utara", "unsrat": "Sulawesi Utara",
    "tadulako": "Sulawesi Tengah", "haluoleo": "Sulawesi Tenggara",
    "pattimura": "Maluku", "khairun": "Maluku Utara", "cenderawasih": "Papua",
    "papua": "Papua", "musamus": "Papua",
}


# Matching must be on word boundaries: a plain substring test put a Spanish journal in
# "Bali" because one author happened to be named Bali, and would do the same for any
# name containing "riau" or "bali".
_PROVINCE_RX = [
    (re.compile(r"\b" + re.escape(needle.strip()) + r"\b"), province)
    for needle, province in sorted(PROVINCE_HINTS.items(), key=lambda kv: -len(kv[0]))
]


def guess_province(text: str) -> str:
    low = (text or "").lower()
    # Longest needle first: "universitas indonesia" must win over the bare "indonesia".
    for pattern, province in _PROVINCE_RX:
        if pattern.search(low):
            return province
    return ""


def text_of(node, path: str) -> str:
    found = node.find(path, NS)
    return (found.text or "").strip() if found is not None and found.text else ""


# Repositories disagree on how deeply they nest oai_dc (and a few emit the Dublin Core
# elements unqualified), so match on the *local* name anywhere in the record instead of
# pinning an exact path. That is what silently produced zero usable records from DOAJ.
def _local(el) -> str:
    tag = el.tag if isinstance(el.tag, str) else ""
    return tag.rsplit("}", 1)[-1]


def _values(record, name: str) -> list[str]:
    """All non-empty values of a Dublin Core element, matched by local name."""
    out: list[str] = []
    for el in record.iter():
        if _local(el) != name:
            continue
        text = (el.text or "").strip()
        if text:
            out.append(text)
    return out


def first_dc(record, name: str) -> str:
    # Prefer the canonical oai_dc path; fall back to any matching local name.
    for el in record.findall(f"oai_dc:dc/dc:{name}", NS):
        if el.text and el.text.strip():
            return el.text.strip()
    vals = _values(record, name)
    return vals[0] if vals else ""


def all_dc(record, name: str) -> list[str]:
    vals = [el.text.strip() for el in record.findall(f"oai_dc:dc/dc:{name}", NS)
            if el.text and el.text.strip()]
    return vals or _values(record, name)


def record_digest(identifier: str, title: str) -> str:
    """Stable 12-digit id. Python's hash() is salted per process, which would give a
    harvested thesis a new id on every run and churn the shards needlessly."""
    digest = hashlib.sha1((identifier + "\x00" + title).encode("utf-8")).hexdigest()
    return str(int(digest[:15], 16) % (10 ** 12))


def _iso_date(ts: float) -> str:
    return time.strftime("%Y-%m-%d", time.gmtime(ts))


def days_ago(days: int) -> float:
    return time.time() - days * 86400


def harvest_endpoint(name: str, endpoint: str, limit: int, delay: float, start_from: int = 0):
    token = None
    yielded = 0
    stats = {"pages": 0, "records": 0, "untitled": 0}
    while yielded < limit:
        params = {"verb": "ListRecords", "metadataPrefix": "oai_dc"}
        if token:
            params = {"verb": "ListRecords", "resumptionToken": token}
        elif start_from > 0:
            # OAI-PMH has no offset, but `from` is a date, so a weekly run that always
            # starts at the beginning would only ever see the same first page. Walking
            # the window backwards gives each run fresh material.
            params["from"] = _iso_date(days_ago(start_from))
        url = endpoint + ("&" if "?" in endpoint else "?") + urllib.parse.urlencode(params)
        body = None
        last = None
        # A single timeout used to cost the whole repository; retry twice with backoff
        # so one slow page does not silently drop thousands of records.
        for attempt in range(3):
            try:
                req = urllib.request.Request(url, headers={"User-Agent": UA})
                with urllib.request.urlopen(req, timeout=60) as resp:
                    body = resp.read()
                break
            except Exception as exc:  # noqa: BLE001 - network best effort
                last = exc
                time.sleep(2 * (attempt + 1))
        if body is None:
            print(f"[{name}] fetch failed: {last}", file=sys.stderr)
            # A dead or empty repository must not stop the remaining endpoints.
            return
        try:
            root = ET.fromstring(body)
        except ET.ParseError:
            # Some repositories emit one malformed page mid-stream. Salvage what parses
            # rather than discarding every record harvested so far.
            salvaged = re.sub(rb"&(?![a-zA-Z]+;|#\d+;)", b"&amp;", body)
            try:
                root = ET.fromstring(salvaged)
                print(f"[{name}] recovered a malformed page", file=sys.stderr)
            except ET.ParseError:
                # XML declarations can also disagree with the payload's real namespace
                # usage; strip the declaration and retry once, then give up quietly.
                try:
                    root = ET.fromstring(salvaged.decode("utf-8", "replace")
                                         .split("?>", 1)[-1])
                    print(f"[{name}] recovered without the declaration", file=sys.stderr)
                except ET.ParseError as exc:
                    print(f"[{name}] bad XML: {exc}", file=sys.stderr)
                    return
        records = root.findall(".//oai:record", NS)
        if not records:
            # Namespace prefix drift is the other silent-zero failure mode.
            records = [el for el in root.iter() if _local(el) == "record"]
        stats["pages"] += 1
        stats["records"] += len(records)
        for record in records:
            if yielded >= limit:
                break
            title = first_dc(record, "title")
            if not title:
                stats["untitled"] += 1
                continue
            identifier = first_dc(record, "identifier")
            subjects = "; ".join(all_dc(record, "subject")[:5])
            creators = "; ".join(all_dc(record, "creator")[:6])
            date = first_dc(record, "date")
            year = ""
            m = re.search(r"(19|20)\d{2}", date)
            if m:
                year = m.group(0)
            # Being honest about what a row *is* matters: DOAJ's OAI layer serves journal
            # records, and calling those "article" would overstate the index.
            haystack = (title + " " + subjects).lower()
            if re.search(r"skripsi|thesis|tesis|disertasi|disertasi|tugas akhir", haystack):
                kind = "thesis"
            elif re.search(r"\bjournal\b|\bjurnal\b", haystack) or first_dc(record, "type").lower() == "journal":
                kind = "journal"
            else:
                kind = "article"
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
            # DOAJ emits no dc:creator or dc:description: its records are *journals*,
            # so the publisher is the only attribution there is and dc:relation points at
            # the journal landing page. Datacite and Neliti do carry creators.
            publisher = first_dc(record, "publisher")
            relation = first_dc(record, "relation")
            if not creators:
                creators = publisher
            if not url:
                url = relation
            lang = first_dc(record, "language").lower()
            # "en" journals are indexed by Indonesian publishers but are not Indonesian
            # scholarship; keep the explicit language so a search can filter it.
            lang = "en" if lang.startswith("en") else "id"
            yield {
                "record_id": f"{name}:{record_digest(identifier, title)}",
                "title": re.sub(r"\s+", " ", title),
                "authors": creators,
                "abstract_": re.sub(r"\s+", " ", first_dc(record, "description"))[:2000],
                "subjects": subjects,
                "repository": publisher or name,
                "province": guess_province(creators + " " + subjects + " " + title),
                "year": year,
                "kind": kind,
                "url": url,
                "doi": doi,
                "lang": lang,
            }
            yielded += 1
        token_el = root.find(".//oai:resumptionToken", NS)
        if token_el is None:
            token_el = next((el for el in root.iter() if _local(el) == "resumptionToken"), None)
        token = (token_el.text or "").strip() if token_el is not None else ""
        if not token:
            print(
                f"[{name}] pages={stats['pages']} records={stats['records']} "
                f"untitled={stats['untitled']} kept={yielded}",
                file=sys.stderr,
            )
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
        "--from-days",
        type=int,
        default=0,
        help="ask each endpoint for records modified in the last N days (0 = from the start)",
    )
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
    seen: set[str] = set()
    with open(args.out, "w", encoding="utf-8") as out:
        for name, url in endpoints:
            kept = 0
            for row in harvest_endpoint(name, url, args.limit, args.delay, args.from_days):
                # DOAJ, Neliti and the campus repositories overlap; one row per work.
                if row["record_id"] in seen:
                    continue
                seen.add(row["record_id"])
                out.write(json.dumps(row, ensure_ascii=False) + "\n")
                total += 1
                kept += 1
            print(f"[{name}] {kept} new, {total} total", file=sys.stderr)
    print(f"wrote {total} records to {args.out}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
