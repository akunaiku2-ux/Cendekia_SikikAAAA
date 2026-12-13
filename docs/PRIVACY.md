# Privacy

- No account, no login, no analytics, no crash reporter (spec §32 H3/H5).
- All user data (library, notes, highlights, checklists, thesis tracker, cache) stays in
  the app's private storage. `export_all` writes a ZIP the user can move anywhere.
- "Traffic" screen lists the hosts contacted and byte counts per host; the counters live
  in the local database only.
- API keys are stored in `settings_kv` and are never included in exports or logs.
- `wipe_all` deletes every table (optionally keeping settings) and clears the HTTP cache.
- Outbound requests carry the polite UA `Cendekia/<version> (+repo; mailto:<user email if set>)`.
