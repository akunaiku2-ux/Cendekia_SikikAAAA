# `data/`

Curated, human-editable inputs. Generated artifacts are ignored by git (see `../.gitignore`).

| File | Purpose |
|------|---------|
| `glossary.json` | Bilingual term glossary (F33) layered over the in-code default; `Core.init` passes it to the core and `op_expand` merges it into query expansion. Regenerate with `tools/glossary/build_glossary.py --assets app/src/main/assets/glossary.json`. |
| `oai_repositories.json` | OAI-PMH endpoints harvested by `tools/harvest` (editable, no scraping). |
| `sinta_journals.json` | Optional SINTA badge table, `[{"issn","level"}]` with level 1-6; ships empty because no reuse-permitting source was found (see `docs/SOURCES.md`). Bundle it at `app/src/main/assets/sinta_journals.json`; the core parses it at `init` and `badges` reports `sinta_level`/`sinta_available`. |
| `kode_wilayah_override.csv` | Manual BPS code ↔ map-name overrides for F49. |

Regenerated at build/CI time: `theses.jsonl` (harvested), `build/index/` (shards).
Each file has a sibling `.source.md` recording its origin and license.
