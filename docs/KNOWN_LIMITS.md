# Known limits

- **No network verification during development.** The build container can reach GitHub
  only; every provider in `SOURCES.md` is marked *belum diverifikasi*. The HTTP layer,
  breakers and parsers are unit-tested with fixtures, but live behaviour must be checked
  on a device with a real connection.
- **PDFium binary is fetched at build time** from `bblanchon/pdfium-binaries` and copied
  into `jniLibs/arm64-v8a`. If that asset layout changes the CI step fails loudly; the
  app then reports `pdf_missing` and PDF features stay offline-disabled.
- **Choropleth map is empty by default.** `tools/geo/build_geo.py` must be run once with a
  legally obtained geoBoundaries ADM2 file to produce `assets/geo/indonesia_adm2.cndm`
  (not committed: size + licensing). Until then `map_render` answers `available:false`.
- **Static thesis index is empty until the first `index.yml` run.** `index_search`,
  `novelty_check` (harvest half) and `gap_preview` degrade gracefully with `available:false`.
- **SINTA badges absent** — no reuse-permitting source found; `data/sinta_journals.json`
  ships empty (spec §5).
- **Open peer review coverage is thin**: Crossref `peer-review` types and OpenReview are
  the only routes; absence shows "no open reviews found" rather than an error.
- **Translation and OCR require ML Kit models** downloaded on first use (network); the
  app works without them, showing the original text.
- **BYOK AI** calls an OpenAI-compatible endpoint only; providers with other schemas need
  a custom base URL that speaks the same protocol.
- **Google Books** works without a key at low rate; set a key for stable throughput.
- **Android only, arm64-v8a**, minSdk 26. No Play Store listing, no crash reporting.
- **Scanning** needs camera permission; the library/manual paths work without it.
- **Verification is CI-only.** There is no local Rust/Android toolchain in the build
  sandbox, so every change is validated by GitHub Actions: the Rust job runs
  `cargo build --workspace --all-targets`, `cargo fmt --check`, clippy (denying
  `clippy::correctness` and `clippy::suspicious`; stylistic lints stay advisory) and the
  full test suite; the Android job runs `lintRelease` and `assembleRelease`. Clippy
  style lints (`needless_return`, redundant closures, …) are therefore reported but do
  not gate the build.
- **The shipped artefact is signed only if keystore secrets exist.** `release.yml`
  uses `KEYSTORE_B64`/`KEYSTORE_PASSWORD`/`KEY_ALIAS`/`KEY_PASSWORD`; without them the
  release APK is the debug-signed build produced by Gradle's default config, which is
  installable but not suitable for distribution.
