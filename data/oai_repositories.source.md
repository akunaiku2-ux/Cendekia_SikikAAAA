# Sources for `oai_repositories.json`

Candidate OAI-PMH endpoints for Indonesian institutional repositories. Every entry here
is **measured unreachable from GitHub-hosted runners** by `tools/harvest/probe.py` on
2026-12-13 (404, expired certificate, 403, or NXDOMAIN) — they are kept so the list can
be re-probed, but they are expected to yield nothing and cost a single timeout each.

The two endpoints that actually work from CI (`doaj`, `neliti`) are the *built-in*
defaults in `tools/harvest/harvest.py`; this file only extends them.

- Endpoints are public OAI-PMH 2.0 services (`?verb=Identify` must answer).
- Only Dublin Core metadata is consumed; no full texts are downloaded or redistributed.
- Add a campus repository by appending `name`/`url`; keep the list small and polite
  (1 request per endpoint per second, honour `Retry-After`).

Re-probe with:

```
python3 tools/harvest/probe.py --out probe.txt
```

Measured 2026-12-13 from an ubuntu-latest runner: `doaj` 258 records, `neliti` 146
records (first page, `oai_dc`), everything below the line failed.
