#!/usr/bin/env python3
"""Build the bilingual query glossary used by F04 query expansion.

Input: a TSV (`id<TAB>en<TAB>id<TAB>synonyms(semicolon)`) or the built-in seed below.
Output: `data/glossary.json` — {"version": 1, "entries": [{"id","en","id","synonyms"}]}.

The app embeds this file as assets/glossary.json and `Core.init` hands its text to the
core, which merges it over `cendekia_search::expand::DEFAULT_GLOSSARY` in `op_expand`.
Keeping it data-driven lets campuses add local terms without a rebuild: append a TSV with
`--input` and re-run with `--assets app/src/main/assets/glossary.json`.

Note that only `id` and `en` are used for expansion. `synonyms` is carried for the UI but
`expand::analyze` takes a two-column map, so a synonym cannot become a translation row.

Usage:
  python3 tools/glossary/build_glossary.py --out data/glossary.json [--input extra.tsv]
"""

from __future__ import annotations

import argparse
import json

SEED = [
    ("kemiskinan", "poverty", "kemiskinan", "miskin;poor;deprivation"),
    ("pendidikan", "education", "pendidikan", "sekolah;school;learning;pembelajaran"),
    ("kesehatan", "health", "kesehatan", "klinik;clinic;public health;kesehatan masyarakat"),
    ("gizi", "nutrition", "gizi", "stunting;malnutrition;undernutrition"),
    ("pertanian", "agriculture", "pertanian", "pangan;farming;crop;tanaman pangan"),
    ("perikanan", "fisheries", "perikanan", "nelayan;fishery;aquaculture;budidaya"),
    ("lingkungan", "environment", "lingkungan", "iklim;climate;emission;deforestasi"),
    ("banjir", "flood", "banjir", "flooding;inundation;rob;genangan"),
    ("gempa", "earthquake", "gempa", "seismic;tsunami;bencana;disaster"),
    ("ekonomi", "economy", "ekonomi", "economic;growth;pertumbuhan ekonomi;gdp"),
    ("umkm", "MSME", "UMKM", "usaha mikro;small business;entrepreneurship"),
    ("pariwisata", "tourism", "pariwisata", "wisata;tourist;destination"),
    ("hukum", "law", "hukum", "legal;regulation;peraturan;legislation"),
    ("tata kelola", "governance", "tata kelola", "pemerintahan;government;public administration"),
    ("koperasi", "cooperative", "koperasi", "credit union;savings;simpan pinjam"),
    ("energi", "energy", "energi", "renewable;listrik;electricity;solar"),
    ("sampah", "waste", "sampah", "waste management;plastik;plastic;recycling"),
    ("air bersih", "clean water", "air bersih", "sanitasi;sanitation;drinking water"),
    ("stunting", "stunting", "stunting", "pertumbuhan;growth;toddler;balita"),
    ("digitalisasi", "digitalization", "digitalisasi", "digital;teknologi;technology;internet"),
    ("kesehatan mental", "mental health", "kesehatan mental", "depresi;depression;anxiety;kecemasan"),
    ("pendidikan tinggi", "higher education", "pendidikan tinggi", "universitas;university;campus;kampus"),
    # method vocabulary (helps mixed-language queries)
    ("kuantitatif", "quantitative", "kuantitatif", "survey;regresi;regression;statistik"),
    ("kualitatif", "qualitative", "kualitatif", "interview;wawancara;etnografi;ethnography"),
    ("campuran", "mixed methods", "metode campuran", "mixed-methods;sequential explanatory"),
    ("tindakan kelas", "classroom action research", "penelitian tindakan kelas", "PTK;action research"),
    ("pengembangan", "R&D", "penelitian pengembangan", "development research;ADDIE;4D"),
]


def load_tsv(path: str) -> list[tuple[str, str, str, str]]:
    rows = []
    with open(path, encoding="utf-8") as fh:
        for line in fh:
            line = line.rstrip("\n")
            if not line or line.startswith("#"):
                continue
            parts = line.split("\t")
            if len(parts) < 3:
                continue
            rows.append((parts[0], parts[1], parts[2], parts[3] if len(parts) > 3 else ""))
    return rows


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default="data/glossary.json")
    parser.add_argument("--input", action="append", default=[])
    parser.add_argument("--assets", help="also write the app asset copy here")
    args = parser.parse_args()

    entries = list(SEED)
    for path in args.input:
        entries.extend(load_tsv(path))

    seen = set()
    rows = []
    for entry_id, en, idn, synonyms in entries:
        key = entry_id.strip().lower()
        if not key or key in seen:
            continue
        seen.add(key)
        rows.append(
            {
                "id": key,
                "en": en.strip(),
                "id": idn.strip(),
                "synonyms": [s.strip() for s in synonyms.split(";") if s.strip()],
            }
        )

    payload = {"version": 1, "entries": rows}
    with open(args.out, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, ensure_ascii=False, indent=2)
    print(f"wrote {len(rows)} entries -> {args.out}")
    if args.assets:
        with open(args.assets, "w", encoding="utf-8") as fh:
            json.dump(payload, fh, ensure_ascii=False, separators=(",", ":"))
        print(f"wrote app asset -> {args.assets}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
