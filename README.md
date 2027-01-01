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

Cendekia itu aplikasi Android buat nyari skripsi, jurnal, dan sumber terbuka lain. Ada 30 sumber yang bisa dicari satu per satu. Semua datanya disimpan di perangkat sendiri pakai SQLite, jadi walau internet mati, hasil pencarian tetap bisa dibuka lagi. Nggak perlu akun. Nggak ada analitik yang mantau aktivitas di aplikasi. Hasil pencariannya masuk cache tujuh hari, jadi pencarian yang sama tidak perlu ditarik ulang dari sumbernya.

Cakupannya masih terbatas. Datanya tidak selalu lengkap, memang begitu adanya lah. Membuka aplikasi tidak berarti mengulang pencarian dari nol, karena hasil sebelumnya dah tersimpan di perangkat.

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/journey-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/journey-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/journey-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/journey-light.svg">
  <img alt="Empat langkah pencarian dari bilah pencarian, penyaringan mesin lokal, sumber asli, sampai tersimpan di SQLite di perangkat" src=".github/svg/journey-light.svg" width="880">
</picture>

</div>

*Empat langkah pencariannya, semua di perangkat. Mulai dari bilah pencarian, disaring mesin lokal, sumber aslinya dibuka, hasilnya disimpan di SQLite. Server tidak dipakai sama sekali.*

## Rilis terbaru

Versi **v1.0.2** sudah bisa diunduh di halaman [rilis v1.0.2](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/v1.0.2) lengkap dengan `cendekia-v1.0.2.apk` dan `cendekia-release.sha256`. Indeks skripsi mingguannya terbit terpisah di rilis bergulir [`index-latest`](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/index-latest), jadi data indeks bisa bertambah terus tanpa harus menunggu rilis aplikasi berikutnya. Cukup unduh berkas yang berubah saja.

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

*`nativeCall` ada di tengah diagram. Delapan modul di sekelilingnya tersambung lewat jalur yang sama. Tidak ada data yang dikirim ke server.*

Diagram ini nunjukin hubungan antarmodulnya. Aplikasi Android di [`app/`](app/) nyambung ke inti native di [`core/`](core/) cuma lewat `nativeCall` pada `cendekia-ffi`. JSON-nya bolak-balik lewat JNI tanpa `uniffi`. Kalau sudah selesai, prosesnya berhenti sampai ada panggilan berikutnya. Delapan modul lain di diagram hub memakai jalur yang sama.

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/layers-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/layers-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/layers-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/layers-light.svg">
  <img alt="Peta tiga lapis Cendekia berisi tampilan Compose dan nativeCall, mesin sebelas crate Rust dengan saringan kualitas, serta data SQLite, cache berjenjang, dan PDFium di perangkat" src=".github/svg/layers-light.svg" width="880">
</picture>

</div>

*UI di lapisan atas, mesin Rust di tengah, data SQLite di bawah. Tiga-tiganya lokal semua.*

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

Tampilannya memang seperti aplikasi pencari biasa. Bedanya, semua prosesnya lokal, dan hasil saringan harus lolos aturan kualitas dulu sebelum ditampilkan. Status lengkap F01 sampai F57 bisa dilihat di [`docs/FEATURES_MATRIX.md`](docs/FEATURES_MATRIX.md). Tabel berikut hanya menampilkan kemampuan yang paling sering dipakai.

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/features-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/features-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/features-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/features-light.svg">
  <img alt="Enam ubin kemampuan Cendekia berikon, yaitu pencarian FTS5, tiga puluh sumber terbuka, sitasi sumber asli, ekspor PDFium, tanpa akun, dan indeks mingguan" src=".github/svg/features-light.svg" width="880">
</picture>

</div>

*Keenam kemampuan ini kerjanya lokal semua. Datanya tidak dikirim ke server.*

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
> Ada juga yang belum selesai dikerjakan.
> - **Peta koroplet F49** berstatus `partial` dan layar Data menampilkan `geo_missing` selama `tools/geo/build_geo.py` belum menghasilkan `indonesia_adm2.cndm` dari geoBoundaries ADM2.
> - **Lencana SINTA** sudah terhubung di inti native, sedangkan `data/sinta_journals.json` masih dikirim kosong sambil menunggu sumber data yang mengizinkan pemakaian ulang. Pencarian SINTA dan Garuda membuka tautan luar sebagai gantinya.
> - **Kunci dan email pilihan** untuk CORE, BPS WebAPI, Zotero, Unpaywall, dan Semantic Scholar hanya disimpan di perangkat. Model OCR dan terjemahan ML Kit terunduh pada pemakaian pertama.

## Bangun dari sumber

Kalau mau bangun sendiri, alat yang dibutuhkan Rust 1.82 atau lebih baru, Java 17, Gradle 8.9, Android SDK 35, dan NDK 27. Repo ini tidak menyertakan Gradle wrapper, jadi yang dipakai perintah `gradle` dari PATH selama build. Urutannya tinggal mengikuti berkas `.github/workflows/ci.yml` saja.

```bash
# Unduh libpdfium.so arm64-v8a ke app/src/main/jniLibs/arm64-v8a/ mengikuti .github/workflows/ci.yml
cargo build -p cendekia-ffi --release --target aarch64-linux-android
cp target/aarch64-linux-android/release/libcendekia_ffi.so app/src/main/jniLibs/arm64-v8a/libcendekia.so
gradle :app:assembleRelease
```

<details>
<summary>Jalur CI dan rilis bertanda tangan</summary>

Alurnya begini, satu per satu.

1. **Pemicu** `.github/workflows/ci.yml` berjalan pada setiap pull request menuju `main` dengan build APK debug, lalu berjalan lagi pada push ke `main` untuk `lintRelease` dan `assembleRelease`. Blok `concurrency` membatalkan proses lama pada ref yang sama.
2. **Inti Rust** diperiksa melalui `cargo fmt --check`, `cargo build --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, dan `cargo test --workspace`.
3. **Penjaga repo** menjalankan `tools/ci/check_workflows.py`, `tools/ci/check_version.py`, dan `tools/ci/check_assets.py` sebelum build Android dimulai. Pemeriksa versi memastikan versi pertama pada README selaras dengan `VERSION` di inti Rust.
4. **PDFium dan Android** mengunduh `libpdfium.so` pra-bangun dari `bblanchon/pdfium-binaries`, membangun APK release, lalu memeriksa cap versi hasil build dengan `aapt`. Kegagalan build mengirim ekor log sebagai komentar commit melalui `tools/ci/annotate.py`.
5. **Rilis bertanda tangan** pada tag `v*` memakai `.github/workflows/release.yml`. APK ditandatangani dari secret keystore CI bila tersedia dan jatuh kepada kunci debug bila secret kosong, demi build yang tetap bisa diperiksa.

</details>

<details>
<summary>Izin dan perilaku jaringan</summary>

Manifes aplikasi meminta `android.permission.INTERNET`, `android.permission.ACCESS_NETWORK_STATE`, `android.permission.POST_NOTIFICATIONS`, `android.permission.CAMERA`, `android.permission.RECEIVE_BOOT_COMPLETED`, `android.permission.FOREGROUND_SERVICE`, `android.permission.FOREGROUND_SERVICE_DATA_SYNC`, dan `android.permission.WAKE_LOCK`. Kamera hanya dibutuhkan untuk memindai QR pada pekerjaan berbagi berkas.

Lapisan HTTP internal pakai User-Agent sopan berbentuk `Cendekia/<versi>`, cache tujuh hari buat hasil pencarian, dua puluh empat jam buat metadata, dan tiga puluh hari buat isi, plus pemutus sirkuit per host sesudah tiga kegagalan selama lima menit. Batas sambungannya enam detik, batas totalnya dua belas detik. Layar lalu lintas di aplikasi nampilin host yang pernah dihubungi beserta jumlah byte yang lewat, jadi data yang keluar bisa dicek langsung dari situ.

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

*Indexer jalan tiap Senin pukul 03.17 UTC. Data lama tidak dihapus, jadi korpusnya terus bertambah.*

Workflow `.github/workflows/index.yml` memulihkan korpus dari aset rilis `index-corpus`, memanen metadata OAI-PMH secara bertahap, menjalankan `build-index`, lalu menerbitkan shard `*.db.zst` dan `manifest.json` ke rilis bergulir `index-latest` sebelum memverifikasi semua aset terbit lewat `tools/index/verify_release.py`. [`docs/KNOWN_LIMITS.md`](docs/KNOWN_LIMITS.md) mencatat sekitar 20.600 catatan skripsi Indonesia dari DOAJ dan Neliti dalam 28 shard per provinsi.

Di perangkat, aplikasi ngambil `manifest.json`, ngunduh shard yang berubah, mariksa sha256, lalu nukar berkasnya secara atomik. Berkas lama tetap dipakai sampai berkas baru lolos pemeriksaan. Hasil pengukuran `tools/harvest/probe.py` nunjukin cuma `doaj` dan `neliti` yang merespons dari runner GitHub, sedangkan endpoint kampus `uinsu`, `unimal`, dan `unsyiah` tercatat galat atau kedaluwarsa di `data/oai_repositories.json`. Batasannya ditulis terbuka supaya jumlah data tidak disalahartikan lebih besar dari isi sebenarnya.

## Dokumen dan privasi

Catatan pengguna tersimpan di penyimpanan privat perangkat, di dalam SQLite WAL dan FTS5. Kunci API sama email ada di `settings_kv` di balik Android Keystore, tidak ikut diekspor dan tidak pernah masuk log. Ekspor ZIP penuh lewat `export_all` selalu ngeluarin kunci dari paketnya. `wipe_all` menghapus tabel pengguna sama cache HTTP sekaligus. Rincian lengkapnya ada di [`docs/PRIVACY.md`](docs/PRIVACY.md).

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

Perubahan ke `main` lewat pull request dan pemeriksaan `.github/workflows/ci.yml` yang sama seperti push biasa. Kalau perubahan menyentuh jumlah crate, jumlah provider, versi rilis, prasyarat build, alur indeks, atau dokumen di `docs/`, perbarui `README.md` dan SVG yang kena dampak dalam pull request yang sama. Aturan lengkapnya ada di [`.agents/skills/repo-readme/SKILL.md`](.agents/skills/repo-readme/SKILL.md), termasuk larangan menaruh gambar dokumentasi di folder aset karena `tools/ci/check_assets.py` memperlakukan setiap rujukan folder aset sebagai aset APK di dalam aplikasi.

</details>

---

Intinya sederhana. Data tetap ada di perangkat dan bisa dibuka kapan saja.

[Apache-2.0](LICENSE) · [Rilis](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases) · [Privasi](docs/PRIVACY.md)
