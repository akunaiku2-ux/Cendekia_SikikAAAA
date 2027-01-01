<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/hero-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/hero-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/hero-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/hero-light.svg">
  <img alt="Cendekia, riset yang tetap tersimpan di perangkat saat sinyal hilang" src=".github/svg/hero-light.svg" width="880">
</picture>

<br>

[![Rilis v1.0.2](https://img.shields.io/badge/rilis-v1.0.2-0B6A57?style=flat-square)](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/v1.0.2)
[![CI](https://img.shields.io/github/actions/workflow/status/akunaiku2-ux/Cendekia_SikikAAAA/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/actions/workflows/ci.yml)
[![Lisensi Apache-2.0](https://img.shields.io/badge/lisensi-Apache--2.0-1B1F3B?style=flat-square)](LICENSE)
[![Android arm64](https://img.shields.io/badge/Android-arm64%20%C2%B7%20minSdk%2026-49463C?style=flat-square)](app/build.gradle.kts)

[Rilis terbaru](#rilis-terbaru) · [Cara kerja](#cara-kerja) · [Kemampuan](#kemampuan) · [Bangun dari sumber](#bangun-dari-sumber) · [Indeks skripsi](#indeks-skripsi-statis-f56) · [Privasi](#dokumen-dan-privasi)

</div>

Cendekia itu aplikasi Android buat nyari skripsi, jurnal, sama sumber terbuka lain.

Sumbernya 30. Dicari satu-satu.

Datanya disimpan di perangkat sendiri pakai SQLite. Internet mati? Nggak masalah. Hasil pencarian tetap bisa dibuka lagi.

Nggak perlu akun. Analitik juga nggak ada yang mantau.

Hasil pencariannya masuk cache tujuh hari. Besoknya cari yang sama, tidak perlu ditarik ulang dari sumbernya.

Soal cakupan, masih terbatas sih. Datanya juga nggak selalu lengkap. Memang begitu adanya lah.

Tapi nggak bikin mulai dari nol kok. Aplikasi dibuka kapan pun, hasilnya dah ada di perangkat.

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/journey-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/journey-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/journey-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/journey-light.svg">
  <img alt="Empat langkah pencarian dari bilah pencarian, penyaringan mesin lokal, sumber asli, sampai tersimpan di SQLite di perangkat" src=".github/svg/journey-light.svg" width="880">
</picture>

</div>

*Pencariannya lewat empat langkah, semua di perangkat. Dari bilah pencarian, disaring mesin lokal dulu, baru sumber aslinya dibuka, hasilnya disimpan di SQLite. Server sama sekali nggak dipakai.*

## Rilis terbaru

Versi **v1.0.2** sudah ada di halaman [rilis v1.0.2](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/v1.0.2), lengkap dengan `cendekia-v1.0.2.apk` sama `cendekia-release.sha256`, tinggal unduh aja. Indeks skripsi mingguannya tidak ikut di situ. Terbitnya sendiri di rilis bergulir [`index-latest`](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/index-latest), jadi nambah terus datanya tanpa nunggu rilis aplikasi berikutnya. Yang diunduh cuma berkas yang berubah.

## Cara kerja

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/arch-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/arch-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/arch-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/arch-light.svg">
  <img alt="Diagram hub arsitektur Cendekia dengan nativeCall di tengah, dikelilingi Jetpack Compose, sebelas crate Rust, SQLite, tiga puluh sumber, cache HTTP, saringan kualitas, PDFium, dan berbagi berkas lewat QR" src=".github/svg/arch-light.svg" width="880">
</picture>

</div>

*Di tengah diagram ada `nativeCall`. Delapan modul di sekelilingnya nyambung lewat jalur yang sama. Ke server, data nggak dikirim.*

Hubungannya gini. Aplikasi Android di [`app/`](app/) nyambung ke inti native di [`core/`](core/) pakai `nativeCall` di `cendekia-ffi`, cuma itu jalurnya. JSON bolak-balik lewat JNI, tanpa `uniffi` nyelip di tengah. Beres, prosesnya berhenti aja. Nunggu panggilan berikutnya masuk, baru jalan lagi. Delapan modul lain di diagram hub juga gitu, jalurnya sama.

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/layers-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/layers-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/layers-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/layers-light.svg">
  <img alt="Peta tiga lapis Cendekia berisi tampilan Compose dan nativeCall, mesin sebelas crate Rust dengan saringan kualitas, serta data SQLite, cache berjenjang, dan PDFium di perangkat" src=".github/svg/layers-light.svg" width="880">
</picture>

</div>

*Atasnya UI, tengahnya mesin Rust, bawahnya data SQLite. Tiga-tiganya lokal semua.*

| Path | Isi |
| --- | --- |
| [`core/`](core/) | Workspace Rust sebelas crate, yaitu `sources` untuk 30 provider, `search`, `access`, `quality`, `cite`, `data`, `pdf`, `index`, `lib`, `store`, dan `ffi` sebagai pintu JNI |
| [`app/`](app/) | Aplikasi Jetpack Compose dengan Kotlin 2.0.21 dan Material 3 untuk SDK 26 sampai 35, berisi lima tab Cari, Data, Perpustakaan, Tulis, dan Alat |
| [`tools/harvest/`](tools/harvest/) | Pemanen OAI-PMH dengan batas laju sopan yang membaca `data/oai_repositories.json` |
| [`tools/index/`](tools/index/) | `build-index` yang mengubah JSONL menjadi shard SQLite FTS5 terkompresi zstd beserta `manifest.json` berisi sha256 |
| [`tools/geo/`](tools/geo/) | Pengonversi GeoJSON menjadi format peta biner `CNDM` untuk pekerjaan F49 |
| [`tools/glossary/`](tools/glossary/) | Glosarium Indonesia Inggris untuk ekspansi kueri lintas bahasa secara luring pada F33 dan F06 |
| [`data/`](data/) | Input kurasi berupa glosarium, daftar endpoint OAI, templat daftar periksa, dan override kode wilayah |
| [`docs/`](docs/) | `FEATURES_MATRIX.md` untuk F01 sampai F57, `SOURCES.md`, `KNOWN_LIMITS.md`, `DECISIONS.md`, dan `PRIVACY.md` |

## Kemampuan

Kelihatannya sih aplikasi pencari biasa aja. Tapi prosesnya semua lokal, bedanya di situ. Hasil saringan tidak langsung tampil begitu aja. Harus lolos aturan kualitas dulu, baru ditampilkan. Status lengkapnya, F01 sampai F57 semua ada di [`docs/FEATURES_MATRIX.md`](docs/FEATURES_MATRIX.md). Tabel di bawah ini cuma yang paling sering kepakai.

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/features-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/features-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/features-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/features-light.svg">
  <img alt="Enam ubin kemampuan Cendekia berikon, yaitu pencarian FTS5, tiga puluh sumber terbuka, sitasi sumber asli, ekspor PDFium, tanpa akun, dan indeks mingguan" src=".github/svg/features-light.svg" width="880">
</picture>

</div>

*Enam-enamnya kerjanya lokal, data ke server nggak ada yang dikirim.*

| Kemampuan | Bekasnya di repo |
| --- | --- |
| Pencarian federasi ke 30 sumber dengan pemeringkatan RRF berbobot `k=60` | `core/cendekia-sources/` menyimpan registry provider dan urutan panggilannya |
| Deduplikasi berjenjang dari DOI, ISBN, arXiv, dan PMID menuju judul yang mirip | `core/cendekia-search/` merawat skor relevansi, sitasi, kebaruan, akses terbuka, kelengkapan, dan bahasa |
| Resolver akses terbuka sepuluh langkah dan peringatan retraktasi | F10 dan F13 dalam matriks fitur mengikuti jalur `core/cendekia-access/` |
| Pembaca PDF berbasis PDFium dengan sorotan dan TTS | F34 berjalan di atas `libpdfium.so` arm64-v8a hasil unduhan build |
| Ekspor sitasi CSL untuk APA, Harvard, IEEE, Vancouver, MLA, Chicago, dan ACS | F36 memakai templat CSL yang tersimpan bersama data kurasi |
| Pemeriksa sitasi DOCX dan penjaga tumpang-tindih teks lokal | F41 dan F42 memeriksa naskah tanpa mengirimnya ke server mana pun |
| Peta sitasi, matriks literatur, dan bacaan tiga menit | F22, F25, dan F24 merangkai hasil saringan menjadi bahan menulis |
| Pemeriksaan statistik statcheck dan GRIM serta analisis CSV di perangkat | F20 dan F46 sampai F48 tinggal dalam `core/cendekia-quality/` dan layar Alat |
| Kartu hafalan SM-2, catatan Zettelkasten, pelacak, dan daftar periksa | F50 sampai F53 menjaga pekerjaan menulis tetap utuh di penyimpanan privat |
| Berbagi berkas `.cendekia` lewat QR untuk ekspor dan impor luring | F54 dan F55 bergerak tanpa perantara akun |
| Kunci BYOK untuk layanan pilihan di belakang Android Keystore | F57 mengekspos hanya status kepemilikan kunci kepada antarmuka |

> [!NOTE]
> Sebagian masih belum selesai, sih.
> - **Peta koroplet F49** berstatus `partial` dan layar Data menampilkan `geo_missing` selama `tools/geo/build_geo.py` belum menghasilkan `indonesia_adm2.cndm` dari geoBoundaries ADM2.
> - **Lencana SINTA** sudah terhubung di inti native, sedangkan `data/sinta_journals.json` masih dikirim kosong sambil menunggu sumber data yang mengizinkan pemakaian ulang. Pencarian SINTA dan Garuda membuka tautan luar sebagai gantinya.
> - **Kunci dan email pilihan** untuk CORE, BPS WebAPI, Zotero, Unpaywall, dan Semantic Scholar hanya disimpan di perangkat. Model OCR dan terjemahan ML Kit terunduh pada pemakaian pertama.

## Bangun dari sumber

Buat yang mau bangun sendiri, alatnya Rust 1.82 atau lebih baru, Java 17, Gradle 8.9, Android SDK 35, sama NDK 27. Repo ini tidak menyertakan Gradle wrapper, jadi yang kepakai `gradle` dari PATH. Urutannya ngikutin `.github/workflows/ci.yml` aja.

```bash
# Unduh libpdfium.so arm64-v8a ke app/src/main/jniLibs/arm64-v8a/ mengikuti .github/workflows/ci.yml
cargo build -p cendekia-ffi --release --target aarch64-linux-android
cp target/aarch64-linux-android/release/libcendekia_ffi.so app/src/main/jniLibs/arm64-v8a/libcendekia.so
gradle :app:assembleRelease
```

<details>
<summary>Jalur CI dan rilis bertanda tangan</summary>

Alurnya begini, satu per satu.

1. **Pemicu** Setiap pull request ke `main` ngejalanin `.github/workflows/ci.yml` buat build APK debug. Push ke `main` ngejalanin lagi buat `lintRelease` sama `assembleRelease`. Blok `concurrency`nya ngebatalin proses lama di ref yang sama.
2. **Inti Rust** diperiksanya pakai `cargo fmt --check`, `cargo build --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, sama `cargo test --workspace`.
3. **Penjaga repo** Sebelum build Android mulai, tiga pemeriksa jalan duluan, `tools/ci/check_workflows.py`, `tools/ci/check_version.py`, sama `tools/ci/check_assets.py`. Pemeriksa versinya mastiin versi pertama di README sama dengan `VERSION` di inti Rust.
4. **PDFium dan Android** `libpdfium.so` pra-bangun diunduh dulu dari `bblanchon/pdfium-binaries`, APK release dibangun, cap versi hasil build diperiksa pakai `aapt`. Build gagal, ekor lognya dikirim jadi komentar commit pakai `tools/ci/annotate.py`.
5. **Rilis bertanda tangan** Di tag `v*`, yang jalan `.github/workflows/release.yml`. APK-nya ditandatangani pakai secret keystore CI kalau ada. Secretnya kosong, jatuh ke kunci debug, biar build-nya tetap bisa diperiksa.

</details>

<details>
<summary>Izin dan perilaku jaringan</summary>

Izin yang diminta manifes aplikasinya ada beberapa. `android.permission.INTERNET`, `android.permission.ACCESS_NETWORK_STATE`, `android.permission.POST_NOTIFICATIONS`, `android.permission.CAMERA`, `android.permission.RECEIVE_BOOT_COMPLETED`, `android.permission.FOREGROUND_SERVICE`, `android.permission.FOREGROUND_SERVICE_DATA_SYNC`, sama `android.permission.WAKE_LOCK`. Kamera kepakainya buat mindai QR pas berbagi berkas.

Lapisan HTTP internalnya pakai User-Agent sopan, bentuknya `Cendekia/<versi>`. Cache-nya berjenjang, hasil pencarian tujuh hari, metadata dua puluh empat jam, isi tiga puluh hari. Pemutus sirkuit per host juga ada, tiga kali gagal, hostnya diputus lima menit. Batas sambungannya enam detik, totalnya dua belas detik. Layar lalu lintas di aplikasi nampilin host yang pernah dihubungi sama jumlah byte yang lewat, jadi data yang keluar tinggal dicek dari situ.

</details>

## Indeks skripsi statis (F56)

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/flow-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/flow-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/flow-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/flow-light.svg">
  <img alt="Alur indeks skripsi statis dari GitHub Actions dan OAI-PMH menuju build-index, rilis index-latest, lalu perangkat Android" src=".github/svg/flow-light.svg" width="880">
</picture>

</div>

*Indexer jalan tiap Senin jam 03.17 UTC. Data lama nggak dihapus, makanya korpusnya nambah terus.*

Prosesnya jalan di workflow `.github/workflows/index.yml`. Korpus dipulihkan dulu dari aset rilis `index-corpus`, metadata OAI-PMH dipanen pelan-pelan, terus `build-index` jalan, shard `*.db.zst` sama `manifest.json` diterbitin ke rilis bergulir `index-latest` dulu, baru semua asetnya diverifikasi pakai `tools/index/verify_release.py`. [`docs/KNOWN_LIMITS.md`](docs/KNOWN_LIMITS.md) mencatat sekitar 20.600 catatan skripsi Indonesia dari DOAJ dan Neliti dalam 28 shard per provinsi.

Di perangkat kerjanya begini. Aplikasi ngambil `manifest.json`, ngunduh shard yang berubah, mariksa sha256-nya, terus berkasnya ditukar secara atomik. Berkas lama tetap dipakai sampai yang baru lolos pemeriksaan. Dari pengukuran `tools/harvest/probe.py`, yang merespons dari runner GitHub tinggal `doaj` sama `neliti`. Endpoint kampus `uinsu`, `unimal`, sama `unsyiah` tercatat galat atau kedaluwarsa di `data/oai_repositories.json`. Soalnya batasannya ditulis terbuka, biar jumlahnya nggak disalahartikan lebih besar dari isi sebenarnya.

## Dokumen dan privasi

Soal catatan pengguna, nyimpannya di penyimpanan privat perangkat, di dalam SQLite WAL sama FTS5. Kunci API sama email ada di `settings_kv`, di balik Android Keystore. Diekspor nggak, masuk log juga nggak pernah. Ekspor ZIP penuh lewat `export_all` pun selalu ngeluarin kuncinya dari paket. `wipe_all` sekali jalan ngapus tabel pengguna sama cache HTTP. Rinciannya ada di [`docs/PRIVACY.md`](docs/PRIVACY.md).

| Sisi teknis | Keterangan |
| --- | --- |
| Platform | Android arm64-v8a dengan minSdk 26, targetSdk 35, dan compileSdk 35 |
| Bahasa dan UI | Kotlin 2.0.21, Java 17, Jetpack Compose, Material 3, dan Compose BOM 2024.12.01 |
| Inti native | Workspace Rust sebelas crate yang dibangun menjadi satu `cdylib` JNI untuk arm64-v8a |
| Penyimpanan | SQLite WAL dan FTS5 hanya di perangkat, tanpa backend, akun, analitik, atau pelacak crash |
| Jaringan | HTTPS melalui reqwest dengan rustls, cache berjenjang, pemutus sirkuit per host, dan User-Agent sopan |
| Lisensi | Apache-2.0 untuk repo, dengan catatan terbuka bahwa metadata crate pada `Cargo.toml` mencantumkan MIT |

- [`docs/FEATURES_MATRIX.md`](docs/FEATURES_MATRIX.md) menyimpan status F01 sampai F57 dan menandai F49 sebagai satu-satunya bagian `partial`.
- [`docs/SOURCES.md`](docs/SOURCES.md) mencantumkan host jaringan dan status verifikasi setiap sumber.
- [`docs/KNOWN_LIMITS.md`](docs/KNOWN_LIMITS.md) menuliskan batasan yang disengaja, termasuk ketipisan indeks statis dan ketergantungan pada PDFium hasil unduhan.
- [`docs/DECISIONS.md`](docs/DECISIONS.md) merekam tiga belas keputusan arsitektur inti di repo ini.
- [`docs/PRIVACY.md`](docs/PRIVACY.md) menjelaskan penyimpanan lokal dan kontrol atas data pengguna.

<details>
<summary>Berkontribusi dan menjaga README tetap jujur</summary>

Perubahan ke `main` lewat pull request. Pemeriksaannya sama kayak push biasa, `.github/workflows/ci.yml` juga. Ada yang berubah dari jumlah crate, jumlah provider, versi rilis, prasyarat build, alur indeks, atau dokumen di `docs/`? Sekalian perbarui `README.md` sama SVG yang kena dampaknya di pull request yang sama. Aturan lengkapnya ada di [`.agents/skills/repo-readme/SKILL.md`](.agents/skills/repo-readme/SKILL.md). Di situ juga ditulis larangan naruh gambar dokumentasi di folder aset. Soalnya `tools/ci/check_assets.py` nganggep semua rujukan ke folder aset itu aset APK di dalam aplikasi.

</details>

---

Sudah, segitu aja intinya. Datanya tetap ada di perangkat, kapan pun bisa dibuka lagi.

[Apache-2.0](LICENSE) · [Rilis](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases) · [Privasi](docs/PRIVACY.md)
