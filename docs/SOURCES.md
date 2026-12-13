# Sources

Status of every network source the app talks to. **belum diverifikasi** = endpoint
documented by the provider but not exercised from this container (no outbound access
to the host during development). Verify before relying on it.

| Source | Used for | Access | Status |
|--------|----------|--------|--------|
| OpenAlex | search, citations, funders, retractions | public + polite mailto | belum diverifikasi |
| Crossref | metadata, DOI, retraction updates | public + polite mailto | belum diverifikasi |
| Semantic Scholar | citation contexts, open reviews | optional API key | belum diverifikasi |
| Unpaywall | OA locations | requires email | belum diverifikasi |
| CORE | OA full text | API key required | belum diverifikasi |
| Europe PMC | JATS full text, COI/funding | public | belum diverifikasi |
| arXiv | preprints | public | belum diverifikasi |
| DOAJ | journal whitelist | public | belum diverifikasi |
| BPS WebAPI | Indonesian statistics | user key required | belum diverifikasi |
| World Bank API | country series | public | belum diverifikasi |
| data.go.id | open datasets | public | belum diverifikasi |
| Zenodo / DataCite / Dataverse / OSF / CKAN | datasets | public | belum diverifikasi |
| Open Library / Google Books | books, ISBN | public / optional key | belum diverifikasi |
| Wikipedia / Wikidata | entry points, labels | public | belum diverifikasi |
| Internet Archive Wayback | dead-link rescue | public + optional SPN key | belum diverifikasi |
| OAI-PMH repositories | theses, journals | public endpoints | belum diverifikasi |
| JDIH | regulations | public | belum diverifikasi |
| ORCID | author lookup | public | belum diverifikasi |
| Open Access Button | OA fallback | public | belum diverifikasi |
| Zotero Web API | library sync | user ID + key | belum diverifikasi |
| geoBoundaries | district boundaries | CC BY 4.0, attribution | belum diverifikasi |
| OpenReview | peer-review forums | public | belum diverifikasi |

SINTA and Portal Garuda expose no confirmed API: the app only deep-links to their
search pages and never scrapes them (spec §5). SINTA badges read `data/sinta_journals.json`,
which ships empty until a reuse-permitting source is found.
