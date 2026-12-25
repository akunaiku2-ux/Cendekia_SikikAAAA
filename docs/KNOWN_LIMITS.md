# Known limits

- **No network verification during development.** The build container can reach GitHub
  only; every provider in `SOURCES.md` is marked *belum diverifikasi*. The HTTP layer,
  breakers and parsers are unit-tested with fixtures, but live behaviour must be checked
  on a device with a real connection.
- **PDFium binary is fetched at build time** from `bblanchon/pdfium-binaries` and copied
  into `jniLibs/arm64-v8a`. If that asset layout changes the CI step fails loudly; the
  app then reports `pdf_missing` and PDF features stay offline-disabled.
- **Choropleth map is empty by default.** `tools/geo/build_geo.py` must be run once with a
  legally obtained geoBoundaries ADM2 file to produce `indonesia_adm2.cndm` (not
  committed: size + licensing). Until then `map_render` answers
  `available:false, reason:geo_missing` together with the exact `path` it looked for, so
  the failure is diagnosable rather than silent. If the app is ever built with the file as
  an asset, `Core.init` accepts it as `geo_asset_b64`, validates the `CNDM` magic and
  writes it next to the index; nothing else needs to change.
- **The static index is thin, not empty.** `index-latest` ships ~20.6k Indonesian thesis
  and article records, but they come from the two OAI-PMH endpoints that answer from
  GitHub runners (DOAJ, Neliti). Indonesian campus repositories are unreachable from CI
  (404, expired certificate, NXDOMAIN), so provincial coverage is uneven — `nasional`
  dominates, and provinces with few records have genuinely few. Until a campus endpoint
  becomes reachable, treat per-province counts as a floor, not a census.
- **SINTA badges are wired but have no data.** No reuse-permitting source was found, so
  `data/sinta_journals.json` ships empty (spec §5) and is bundled as an asset. The path is
  complete: `parse_sinta` reads `[{"issn","level"}]`, `Core.init` passes it, and
  `badges` returns both `sinta_level` and `sinta_available`. With the shipped empty table
  the UI shows "SINTA data unavailable" for records that carry an ISSN, rather than a
  level nobody can verify. Drop a table into `data/sinta_journals.json`, copy it to the
  asset, and the badge starts appearing; no code change is needed.
- **Open peer review coverage is thin**: Crossref `peer-review` types and OpenReview are
  the only routes; absence shows "no open reviews found" rather than an error.
- **Translation and OCR require ML Kit models** downloaded on first use (network); the
  app works without them, showing the original text.
- **A number of UI strings are unused.** ~190 `strings.xml` entries describe wording the
  screens no longer render (older tab labels, unused badges). They are harmless but they
  inflate the translation surface; treat the string file as partially aspirational.
- **BYOK AI** supports OpenAI-compatible endpoints (including local Ollama), Anthropic
  Messages, and Google Gemini using the user's own API key (or local base URL for Ollama).
- **Google Books** works without a key at low rate; set a key for stable throughput.
- **Android only, arm64-v8a**, minSdk 26. No Play Store listing, no crash reporting.
- **Scanning** needs camera permission; the library/manual paths work without it.
- **Verification is CI-only.** There is no local Rust/Android toolchain in the build
  sandbox, so every change is validated by GitHub Actions: the Rust job runs
  `cargo fmt --check`, `cargo build --workspace --all-targets`, `clippy -D warnings`
  (zero warnings, style included) and the full test suite. The Android job runs
  `lintRelease` + `assembleRelease` **only on pushes to main and on tags**; a pull
  request gets a cached `assembleDebug` instead, which is roughly a third of the runner
  minutes. Formatting is never auto-committed any more — a PR with unformatted Rust fails
  with a diff, so run `cargo fmt --all` locally before pushing.
- **Version numbers have one source of truth: the git tag.** `app/build.gradle.kts`
  derives `versionName`/`versionCode` from `CENDEKIA_VERSION` (set by `release.yml` from
  the tag), falling back to the newest version named in `README.md`. The Rust constants
  (`cendekia-ffi` `VERSION`, the HTTP `User-Agent` in `cendekia-sources`) are checked
  against the same value by `tools/ci/check_version.py`, which runs on every PR and again
  before a tagged release builds. 1.0.2 shipped while every surface still said 1.0.0 and
  `versionCode` was still 1, which would have made Android refuse the upgrade.
- **The shipped artefact is signed only if keystore secrets exist.** `release.yml`
  uses `KEYSTORE_B64`/`KEYSTORE_PASSWORD`/`KEY_ALIAS`/`KEY_PASSWORD`; without them the
  release APK is the debug-signed build produced by Gradle's default config, which is
  installable but not suitable for distribution.
