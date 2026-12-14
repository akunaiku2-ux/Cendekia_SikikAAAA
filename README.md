# Cendekia — riset akademik, luring-first, tanpa server

Aplikasi Android untuk mencari literatur, mengelola perpustakaan pribadi, membaca PDF,
menyusun skripsi, dan memeriksa kualitas sitasi — semua data pengguna tinggal di perangkat.

**Tanpa akun. Tanpa backend. Tanpa analitik.** Satu-satunya infrastruktur adalah GitHub
Actions + GitHub Releases milik repo ini (indeks statis skripsi, F56).

Rilis terbaru: **[v1.0.2](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/v1.0.2)**
— APK arm64 bertanda tangan (`cendekia-v1.0.2.apk`) + `cendekia-release.sha256`.

## Isi repo

| Path | Isi |
|------|-----|
| `core/` | Workspace Rust 11 crate: `sources` (30+ provider), `search`, `access`, `quality`, `cite`, `data`, `pdf`, `index`, `lib`, `store`, `ffi` (JNI) |
| `app/` | Aplikasi Jetpack Compose (Kotlin 2.0, Material 3), 5 tab: Cari, Data, Perpustakaan, Tulis, Alat |
| `tools/harvest` | Pemanen OAI-PMH (polite, `data/oai_repositories.json`) |
| `tools/index` | `build-index`: JSONL → shard SQLite FTS5 + `manifest.json` (zstd, sha256) |
| `tools/geo` | GeoJSON → format peta biner `CNDM` (F49) |
| `tools/glossary` | Glosarium ID↔EN untuk ekspansi kueri (F33/F06) |
| `data/` | Input kurasi: glosarium, endpoint OAI, templat daftar periksa, override kode wilayah |
| `docs/` | `FEATURES_MATRIX.md` (F01–F57), `SOURCES.md`, `KNOWN_LIMITS.md`, `DECISIONS.md`, `PRIVACY.md` |

## Bangun

Prasyarat: Rust 1.82+, Android SDK 35, NDK 27, Java 17, Gradle 8.9 (tidak ada wrapper).

```bash
# 1. muat libpdfium.so arm64 ke app/src/main/jniLibs/arm64-v8a/ (lihat .github/workflows/ci.yml)
# 2. bangun inti native
cargo build -p cendekia-ffi --release --target aarch64-linux-android
cp target/aarch64-linux-android/release/libcendekia_ffi.so app/src/main/jniLibs/arm64-v8a/libcendekia.so
# 3. bangun APK
gradle :app:assembleRelease
```

CI (`.github/workflows/ci.yml`) melakukan semuanya: `cargo fmt --check`, `clippy -D warnings`,
`cargo test --workspace`, unduh PDFium, `lintRelease`, `assembleRelease`, unggah APK.
Tag `v*` memicu `.github/workflows/release.yml` yang membuat GitHub Release.

## Indeks skripsi (F56)

`.github/workflows/index.yml` berjalan mingguan: memulihkan korpus yang sudah terkumpul →
memanen OAI-PMH → `build-index` → mengunggah shard `*.db.zst` + `manifest.json` ke rilis
bergulir `index-latest` → memverifikasi aset yang baru terbit.

Rilis `index-latest` **sudah terisi** (24.200+ catatan dalam 28 shard per provinsi, Desember
2026) dan bertambah tiap minggu karena korpusnya diakumulasi, bukan ditimpa. Aplikasi mengambil `manifest.json` lewat lapisan HTTP-nya sendiri (UA, cache, batas
laju), mengunduh tiap shard di luar cache API, memverifikasi sha256, lalu menukar berkas
secara atomik. `tools/index/verify_release.py` mengulang seluruh urutan itu terhadap aset
yang benar-benar terbit, sehingga manifest yang menunjuk shard hilang/rusak ketahuan di CI.

Korpus bersifat **akumulatif**: hasil panen disimpan sebagai aset rilis `index-corpus`, jadi
satu repositori yang sedang mati tidak pernah mengecilkan indeks yang sudah bisa dicari.

Endpoint yang benar-benar menjawab dari runner GitHub diukur oleh
`tools/harvest/probe.py`: `doaj` dan `neliti`. Repositori kampus (uinsu, unimal, unsyiah)
404/sertifikat kedaluwarsa/NXDOMAIN dari CI dan hanya dicatat di
`data/oai_repositories.json`.

## Integrasi berkelanjutan

`.github/workflows/ci.yml` berjalan pada `push` ke `main` saja dan pada setiap pull request
ke `main` (juga PR bertumpuk). Satu commit karena itu tidak pernah dibangun dua kali, dan
`concurrency` membatalkan proses lama saat ada commit baru pada ref yang sama. Pekerjaan
`changes` memilih apa yang perlu dibangun: PR hanya mendapat APK **debug**, sedangkan
`push` ke `main` menjalankan jalur penuh `lintRelease` + `assembleRelease`.

1. **Rust core** — `cargo fmt --check` (gagal bila ada yang belum diformat; CI tidak lagi
   mengomit sendiri), `cargo build`, `clippy -D warnings` (nol peringatan, gaya sekalipun),
   lalu seluruh tes.
2. **PDFium (arm64)** — mengunduh `libpdfium.so` pra-bangun dari `pdfium-binaries`.
3. **Android** — cdylib arm64 via NDK → `lintRelease` → `assembleRelease` (APK
   diunggah sebagai artefak).

Setiap kegagalan menerbitkan ekor log build sebagai komentar commit supaya dapat
didignosis tanpa membuka UI Actions (`tools/ci/annotate.py`).

## Dokumen

- [`docs/FEATURES_MATRIX.md`](docs/FEATURES_MATRIX.md) — status F01–F57
- [`docs/SOURCES.md`](docs/SOURCES.md) — setiap host yang dihubungi + status verifikasi
- [`docs/KNOWN_LIMITS.md`](docs/KNOWN_LIMITS.md) — batasan yang disengaja
- [`docs/DECISIONS.md`](docs/DECISIONS.md) — keputusan arsitektur
- [`docs/PRIVACY.md`](docs/PRIVACY.md) — tidak ada akun/pelacak

Lisensi: lihat [`LICENSE`](LICENSE). Data pihak ketiga tetap milik penyedianya
(geoBoundaries CC BY 4.0, CSL CC BY-SA, Wikidata CC0).
