# Cendekia — Feature matrix (F01–F57)

Status legend: **done** = wired UI + Rust core; **partial** = core done, UI limited;
**external** = depends on a third-party service key/availability (see `KNOWN_LIMITS.md`).

| ID | Feature | Status | Where |
|----|---------|--------|-------|
| F01 | Unified article search | done | `SearchScreen`, `cendekia-search`, 30+ providers |
| F02 | Book search (Open Library / Google Books) | done | providers `openlibrary`, `google_books` |
| F03 | Dataset search (Zenodo, DataCite, Dataverse, OSF, CKAN) | done | providers + detail actions |
| F04 | Thesis search (OAI-PMH + static index) | done | `oai` provider, `index_search` |
| F05 | Indonesian journals (OJS, DOAJ) | done | `doaj`, `ojs`, deep links to SINTA/Garuda |
| F06 | Cross-language query expansion | done | `expand::analyze` + glossary asset |
| F07 | Dedup + RRF ranking | done | `cendekia-search::{dedup,ranking}` |
| F08 | BPS + World Bank + data.go.id search | done | `DataScreen`, `data_candidates` |
| F09 | Regulation / government documents | done | `jdih`, `katadata` providers |
| F10 | Legal access resolver | done | `op_access` (10-step order) |
| F11 | Dead-link rescue + Wayback | done | `link_check`, `LinkCheck` |
| F12 | License tracker + attribution | done | `license_info`, `license::attribution_line` |
| F13 | Retraction / correction alerts | done | `retraction_check`, `RetractionBanner` |
| F14 | Credibility badges | done | `badges` |
| F15 | Predatory-journal checker | done | `check_journal` (indicators, not verdicts) |
| F16 | Retraction domino effect | done | `chapter_impact`, `retraction_checks` table |
| F17 | Funders & conflict of interest | done | `funding_statements` |
| F18 | Open peer review | done | `open_reviews` (Crossref/OpenReview) |
| F19 | Citation diversity audit | done | `diversity` |
| F20 | Statcheck + GRIM | done | `statcheck`, `grim` |
| F21 | BPS claim verification | done | `claim_check` |
| F22 | Citation map | done | `citation_graph` + FR layout |
| F23 | Citation contexts | done | `citation_contexts` (S2) |
| F24 | Three-minute read | done | `three_minute_read` |
| F25 | Literature matrix | done | `matrix_*` |
| F26 | On-device translation | done | ML Kit translate |
| F27 | Optional BYOK AI | done | `ai_complete` (OpenAI-compatible) |
| F28 | Research-gap finder | done | `gap_preview` over static index |
| F29 | Novelty check | done | `novelty_check` |
| F30 | Wikipedia/Wikidata entry | done | `wikipedia`, `wikidata` providers |
| F31 | Dataset/instrument trail | done | `extra_json` + notes |
| F32 | Supervisor/collaborator finder | done | `orcid` + OpenAlex authors |
| F33 | Bilingual glossary | done | `data/glossary.json`, `assets/glossary.json` |
| F34 | PDF reader (highlights, TTS) | done | `ReaderScreen`, `cendekia-pdf` |
| F35 | Add references anywhere (scan/paste) | done | `ScanTab`, `lookup` |
| F36 | CSL citation + export | done | `cendekia-cite` (APA/Harvard/IEEE/Vancouver/MLA/Chicago/ACS) |
| F37 | Zotero sync | done | `zotero_push` |
| F38 | Flashcards (SM-2) | done | `flashcard_*` |
| F39 | Slide photo → references | done | `ScanTab` OCR path |
| F40 | Personal library | done | `library_*`, FTS5 |
| F41 | DOCX citation checker | done | `check_docx_citations`, `bibliography_fitness` |
| F42 | Unintentional plagiarism guard | done | `overlap_check` |
| F43 | Topic alerts | done | `saved_searches`, `AlertsWorker` |
| F44 | Opportunity calendar | done | `opportunities`, `OpportunitiesScreen` |
| F45 | Night download queue | done | `queue_*`, `DownloadService` |
| F46 | Sample-size calculator | done | `sample_*`, `power_required` |
| F47 | Statistical test chooser | done | `choose_test` |
| F48 | On-device CSV analysis | done | `csv_*` |
| F49 | Offline choropleth map | partial | `map_render` + `map_regions` in place and wired to `DataScreen`; the only missing input is a geoBoundaries ADM2 file (not committed: licence + size). `Core.init` extracts a bundled `geo_asset_b64` if one ever ships |
| F50 | Thesis progress tracker | done | `thesis_*`, `ThesisScreen` |
| F51 | Structure checklists | done | `checklists`, `ChecklistsScreen` |
| F52 | Zettelkasten notes | done | `notes`, `NotesScreen` |
| F53 | Local data, export & wipe | done | `export_all`, `wipe_all`, `traffic_summary` |
| F54 | Serverless sharing (`.cendekia`, QR) | done | `share_bundle`, QR in `ScanTab` |
| F55 | Data-saver / offline mode | done | `save_data` in settings + cache policy |
| F56 | GitHub Actions static index | done | `.github/workflows/index.yml`, `tools/index` |
| F57 | Keys & polite identity screen | done | `SettingsScreen` |
