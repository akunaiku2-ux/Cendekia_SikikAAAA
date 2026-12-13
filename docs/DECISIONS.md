# Decisions (one line each)

1. Native core: Rust 11-crate workspace built as one JNI `cdylib`; Kotlin talks JSON over a single `nativeCall` entrypoint (no uniffi).
2. Storage: SQLite WAL + FTS5 on-device only; no backend, no accounts, no telemetry (spec §32 H3/H5).
3. HTTP: reqwest-rustls with 6s connect / 12s total, circuit breaker per host after 3 failures for 5 minutes, 7d/24h/30d cache TTLs.
4. All keys live in `settings_kv` behind Android Keystore-backed storage; keys are never logged, only `has_key` is exposed to UI.
5. Providers are trait objects with `capabilities`; fanout uses `futures` with per-provider timeouts and status rows for the UI chips.
6. Ranking: RRF k=60 base plus title/citation/recency/OA/completeness/language weights; dedup by DOI→ISBN→arXiv→PMID then fuzzy title.
7. Cross-language expansion is offline-first (built-in glossary + `assets/glossary.json`); ML Kit translation only enriches, never blocks.
8. PDFium is loaded through `libpdfium.so` in `jniLibs`; the `cendekia-pdf` engine is thread-bound and wrapped in `unsafe impl Send/Sync`.
9. Static index: weekly GitHub Actions harvest → zstd SQLite FTS5 shards in the rolling `index-latest` release; app verifies sha256 before atomic swap.
10. Charts and the citation/notes graph are drawn with Compose Canvas (no chart dependency); map PNGs are encoded in Rust.
11. Notifications use one channel (`cendekia`); the topic key is a notification tag, so Android 8+ never drops the alert.
12. WorkManager schedules: alerts every 6h, night queue hourly, index refresh weekly; all constrained to `NetworkType.CONNECTED`.
13. Release builds are minified with R8 and signed from env (`KEYSTORE_*`) or fall back to the debug key so CI always produces an APK.
