# AGENTS.md — Pedoman Agen untuk Cendekia

## Ringkasan Repo

- **Cendekia** adalah aplikasi Android luring-first (`app/`, Kotlin 2.0.21, Jetpack Compose, Material 3, `arm64-v8a`, `minSdk 26`, `targetSdk 35`) yang berbicara melalui satu jembatan JSON (`nativeCall`) dengan workspace Rust 11 crate (`core/`).
- Semua penyimpanan pengguna tinggal di perangkat (SQLite WAL + FTS5). Tidak ada backend, akun, atau analitik.

## Verifikasi dan Guardrails CI

- Tidak ada toolchain Rust/Android lokal di beberapa sandbox; verifikasi penuh berjalan di `.github/workflows/ci.yml` (`cargo fmt --check`, `cargo build --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, PDFium arm64, Android `lintRelease`/`assembleRelease`).
- Selalu jalankan pemeriksaan cepat Python yang tersedia sebelum mendorong commit:
  - `python3 tools/ci/check_version.py`
  - `python3 tools/ci/check_assets.py`
  - `python3 tools/ci/check_workflows.py` (membutuhkan PyYAML; setiap workflow baru wajib memiliki blok `concurrency` dengan `github.ref` di `group`)

## Aturan Pemeliharaan README & SVG (Auto-Trigger)

- Setiap kali Anda mengubah jumlah crate/provider (`Cargo.toml`, `core/cendekia-sources/src/lib.rs`), versi rilis (`VERSION`), prasyarat build (`app/build.gradle.kts`, `.github/workflows/ci.yml`), alur indeks statis (`.github/workflows/index.yml`), atau dokumen di `docs/`, **wajib membaca dan mengikuti [`.agents/skills/repo-readme/SKILL.md`](.agents/skills/repo-readme/SKILL.md)** sebelum mengakhiri perubahan.
- Jangan menaruh gambar dokumentasi di jalur yang mengandung substring `assets/` karena `tools/ci/check_assets.py` menganggap setiap referensi `assets/<nama>` sebagai aset APK di `app/src/main/assets/`. Simpan gambar dokumentasi hanya di `.github/svg/`.
- Jangan menambah screenshot, mockup perangkat, GIF, atau MP4 ke `README.md`.
