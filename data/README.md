# `data/`

Curated, human-editable inputs. Generated artifacts are ignored by git (see `../.gitignore`).

| File | Purpose |
|------|---------|
| `glossary.json` | Bilingual term glossary (F33) used for query expansion; regenerate with `tools/glossary/build_glossary.py`. Mirrored to `app/src/main/assets/glossary.json`. |
| `oai_repositories.json` | OAI-PMH endpoints harvested by `tools/harvest` (editable, no scraping). |
| `sinta_journals.json` | Optional SINTA badge table; ships empty because no reuse-permitting source was found (see `docs/SOURCES.md`). |
| `kode_wilayah_override.csv` | Manual BPS code ↔ map-name overrides for F49. |

Regenerated at build/CI time: `theses.jsonl` (harvested), `build/index/` (shards).
Each file has a sibling `.source.md` recording its origin and license.
