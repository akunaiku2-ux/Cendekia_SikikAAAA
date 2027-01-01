<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/hero-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/hero-light.svg">
  <img alt="Cendekia: aplikasi Android riset akademik luring-first tanpa akun dan tanpa server" src=".github/svg/hero-light.svg" width="880">
</picture>

<br>

[![Rilis v1.0.2](https://img.shields.io/badge/rilis-v1.0.2-0B6A57?style=flat-square)](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/v1.0.2)
[![CI](https://img.shields.io/github/actions/workflow/status/akunaiku2-ux/Cendekia_SikikAAAA/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/actions/workflows/ci.yml)
[![Lisensi Apache-2.0](https://img.shields.io/badge/lisensi-Apache--2.0-1B1F3B?style=flat-square)](LICENSE)
[![Android arm64](https://img.shields.io/badge/Android-arm64%20%C2%B7%20minSdk%2026-49463C?style=flat-square)](app/build.gradle.kts)

**Riset akademik di Android tanpa akun, tanpa backend pengembang, dan tanpa analitik.**

[Rilis v1.0.2](#rilis-terbaru) · [Arsitektur](#arsitektur-dan-isi-repo) · [Bangun](#bangun-dari-sumber) · [Indeks Skripsi](#indeks-skripsi-statis-f56) · [Dokumen](#dokumen-dan-privasi)

</div>

Cendekia menggabungkan pencarian literatur federasi, pustaka pribadi, pembaca PDF, penyusun naskah skripsi, dan pemeriksa kualitas sitasi dalam satu aplikasi Android. Semua data pengguna tinggal di penyimpanan privat perangkat dalam SQLite WAL + FTS5. Satu-satunya infrastruktur daring repo ini adalah GitHub Actions dan GitHub Releases untuk indeks statis skripsi (F56).

## Rilis terbaru

Unduh APK arm64-v8a **[v1.0.2](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/v1.0.2)** (`cendekia-v1.0.2.apk` + `cendekia-release.sha256`). Pembaruan indeks skripsi mingguan terbit terpisah pada rilis bergulir [`index-latest`](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/index-latest).

## Arsitektur dan isi repo

<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/arch-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/arch-light.svg">
  <img alt="Diagram arsitektur Cendekia: UI Jetpack Compose berkomunikasi lewat panggilan JSON nativeCall dengan 11 crate Rust, cache HTTP 30 sumber, SQLite WAL FTS5, dan PDFium" src=".github/svg/arch-light.svg" width="880">
</picture>

</div>

Aplikasi Android (`app/`) berbicara dengan inti native (`core/`) melalui satu titik masuk JSON bernama `nativeCall` di `cendekia-ffi` tanpa lapisan perantara seperti `uniffi`.

| Path | Isi |
|------|-----|
| [`core/`](core/) | Workspace Rust 11 crate: `sources` (30 provider), `search`, `access`, `quality`, `cite`, `data`, `pdf`, `index`, `lib`, `store`, `ffi` (JNI) |
| [`app/`](app/) | Aplikasi Jetpack Compose (Kotlin 2.0.21, Material 3, SDK 26-35) dengan 5 tab: `Cari`, `Data`, `Perpustakaan`, `Tulis`, `Alat` |
| [`tools/harvest/`](tools/harvest/) | Pemanen OAI-PMH dengan batas laju sopan berdasarkan `data/oai_repositories.json` |
| [`tools/index/`](tools/index/) | `build-index`: mengonversi JSONL menjadi shard SQLite FTS5 terkompresi zstd + `manifest.json` (sha256) |
| [`tools/geo/`](tools/geo/) | Pengonversi GeoJSON ke format peta biner `CNDM` (F49) |
| [`tools/glossary/`](tools/glossary/) | Glosarium ID-EN untuk ekspansi kueri lintas bahasa luring (F33/F06) |
| [`data/`](data/) | Input kurasi: glosarium, daftar endpoint OAI, templat daftar periksa, override kode wilayah |
| [`docs/`](docs/) | `FEATURES_MATRIX.md` (F01-F57), `SOURCES.md`, `KNOWN_LIMITS.md`, `DECISIONS.md`, `PRIVACY.md` |

## Kemampuan dan batasan

Cendekia menerapkan fitur F01 sampai F57 di [`docs/FEATURES_MATRIX.md`](docs/FEATURES_MATRIX.md): pencarian federasi 30 sumber (pemeringkatan RRF `k=60`, deduplikasi DOI/ISBN/arXiv/PMID/judul), pembaca PDF berbasis PDFium dengan sorotan dan TTS, ekspor sitasi CSL (APA, Harvard, IEEE, Vancouver, MLA, Chicago, ACS), pemeriksa sitasi DOCX, deteksi tumpang-tindih teks lokal, kartu hafalan SM-2, catatan Zettelkasten, analisis CSV di perangkat, serta berbagi berkas `.cendekia` via QR.

> [!NOTE]
> Beberapa komponen bergantung pada aset eksternal atau kunci opsional pengguna:
> - **Peta koroplet (F49)** berstatus `geo_missing` sampai `tools/geo/build_geo.py` dijalankan dengan data geoBoundaries ADM2 untuk menghasilkan `indonesia_adm2.cndm`.
> - **Lencana SINTA** sudah terpasang di inti native, tetapi `data/sinta_journals.json` dikirim kosong sambil menunggu sumber data yang mengizinkan penggunaan ulang.
> - **AI BYOK dan beberapa penyedia** (CORE, BPS WebAPI, Zotero, Unpaywall, Semantic Scholar) memakai kunci atau email pengguna di pengaturan aplikasi; model OCR/terjemahan ML Kit diunduh saat dipakai pertama kali.

Daftar lengkap host dan batasan lain tertulis di [`docs/SOURCES.md`](docs/SOURCES.md) dan [`docs/KNOWN_LIMITS.md`](docs/KNOWN_LIMITS.md).

## Bangun dari sumber

Prasyarat: Rust `1.82+`, Android SDK `35`, NDK `27`, Java `17`, dan Gradle `8.9` (repo tidak menyertakan Gradle wrapper).

```bash
# 1. Unduh libpdfium.so arm64-v8a ke app/src/main/jniLibs/arm64-v8a/ (lihat .github/workflows/ci.yml)
# 2. Kompilasi inti Rust menjadi shared library Android
cargo build -p cendekia-ffi --release --target aarch64-linux-android
cp target/aarch64-linux-android/release/libcendekia_ffi.so app/src/main/jniLibs/arm64-v8a/libcendekia.so
# 3. Bangun APK rilis
gradle :app:assembleRelease
```

<details>
<summary>Detail jalur CI, pemeriksaan versi, dan rilis bertanda tangan</summary>

1. **Pemicu `.github/workflows/ci.yml`**: berjalan pada setiap PR ke `main` (membangun APK **debug** untuk menghemat waktu runner) dan pada `push` ke `main` (menjalankan `lintRelease` + `assembleRelease`). Blok `concurrency` membatalkan proses lama pada ref yang sama.
2. **Rust core**: `cargo fmt --check`, `cargo build --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, dan `cargo test --workspace`.
3. **Guardrails repo**: `tools/ci/check_workflows.py`, `tools/ci/check_version.py` (memastikan `vX.Y.Z` di README, `cendekia-ffi`, `cendekia-sources`, dan `app/build.gradle.kts` seragam), serta `tools/ci/check_assets.py`.
4. **PDFium & Android**: mengunduh `libpdfium.so` pra-bangun dari `bblanchon/pdfium-binaries`, lalu mengunggah APK hasil build. Kegagalan build mengirim ekor log sebagai komentar commit lewat `tools/ci/annotate.py`.
5. **Rilis (`tag v*`)**: `.github/workflows/release.yml` menandatangani APK memakai secret keystore CI (atau jatuh ke kunci debug bila secret kosong) dan menerbitkan GitHub Release.

</details>

## Indeks skripsi statis (F56)

`.github/workflows/index.yml` berjalan setiap minggu: memulihkan korpus dari aset rilis `index-corpus`, memanen OAI-PMH, menjalankan `build-index`, mengunggah shard `*.db.zst` dan `manifest.json` ke rilis bergulir `index-latest`, lalu memverifikasi ulang seluruh aset terbit menggunakan `tools/index/verify_release.py`.

Per Desember 2026, `index-latest` menyimpan **24.200+ catatan** dalam **28 shard per provinsi**. Korpusnya bersifat akumulatif, sehingga gangguan sementara pada satu endpoint tidak menyusutkan indeks yang sudah ada. Di perangkat, aplikasi mengambil `manifest.json` melalui lapisan HTTP internalnya (User-Agent sopan, cache, pembatas laju), mengunduh tiap shard, memeriksa `sha256`, lalu menukar berkas secara atomik. Pengukuran `tools/harvest/probe.py` menunjukkan hanya `doaj` dan `neliti` yang merespons dari runner GitHub, sedangkan endpoint kampus (`uinsu`, `unimal`, `unsyiah`) tercatat di `data/oai_repositories.json` dengan status galat/kedaluwarsa dari jaringan CI.

## Dokumen dan privasi

Semua kunci API dan email pengguna disimpan secara lokal di `settings_kv` (terenkripsi Keystore Android) dan tidak ikut diekspor atau dicatat ke log. Aplikasi menyediakan layar lalu lintas host lokal, ekspor ZIP penuh (`export_all`), dan penghapusan tabel menyeluruh (`wipe_all`).

- [`docs/FEATURES_MATRIX.md`](docs/FEATURES_MATRIX.md): matriks status fitur F01-F57
- [`docs/SOURCES.md`](docs/SOURCES.md): daftar host jaringan dan status verifikasi
- [`docs/KNOWN_LIMITS.md`](docs/KNOWN_LIMITS.md): batasan teknis yang disengaja
- [`docs/DECISIONS.md`](docs/DECISIONS.md): 13 keputusan arsitektur inti
- [`docs/PRIVACY.md`](docs/PRIVACY.md): kebijakan penyimpanan lokal dan kontrol data

Lisensi repositori: [Apache-2.0](LICENSE) (catatan: metadata crate workspace di `Cargo.toml` mencantumkan `MIT`). Data pihak ketiga tetap tunduk pada lisensi penyedianya (geoBoundaries CC BY 4.0, CSL CC BY-SA, Wikidata CC0).
