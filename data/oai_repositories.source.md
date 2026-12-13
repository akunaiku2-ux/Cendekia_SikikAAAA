# Sources for `oai_repositories.json`

Candidate OAI-PMH endpoints for Indonesian institutional repositories. All entries are
**belum diverifikasi** from this build container; `tools/harvest/harvest.py` re-checks
each one every run and reports endpoints that fail.

- Endpoints are public OAI-PMH 2.0 services (`?verb=Identify` must answer).
- Only Dublin Core metadata is consumed; no full texts are downloaded or redistributed.
- Add a campus repository by appending `name`/`url`; keep the list small and polite
  (1 request per endpoint per second, honour `Retry-After`).
