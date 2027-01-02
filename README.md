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

weh, kenalan dulu sama cendekia ini. aplikasi Android buat nyari skripsi, jurnal, sama sumber terbuka lain, sumbernya ada 30, kau cari satu-satu aja, gampang.

semua datanya awak simpan di perangkat sendiri pakai SQLite, jadi internet mati pun nggak masalah, hasil pencarian tetap bisa kau buka lagi kapan aja, nggak perlu akun, analitik pun nggak ada yang mantau. hasil pencariannya masuk cache tujuh hari, besoknya kau cari yang sama lagi nggak usah ditarik ulang dari sumbernya, datanya dah ada di perangkat.

soal cakupan masih terbatas sih, datanya nggak selalu lengkap, memang begitu adanya lah. tapi nggak pala ribet kok, kau buka aplikasinya kapan pun hasilnya dah ada, nggak mulai dari nol lagi.

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/journey-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/journey-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/journey-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/journey-light.svg">
  <img alt="Empat langkah pencarian dari bilah pencarian, penyaringan mesin lokal, sumber asli, sampai tersimpan di SQLite di perangkat" src=".github/svg/journey-light.svg" width="880">
</picture>

</div>

*pencariannya ada empat langkah, semua di perangkat. mulai dari bilah pencarian, disaring mesin lokal dulu, baru sumber aslinya kau buka, hasilnya disimpan ke SQLite. server ga kepakai sama sekali.*

## Rilis terbaru

versi **v1.0.2** dah ada di halaman [rilis v1.0.2](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/v1.0.2), lengkap sama `cendekia-v1.0.2.apk` dan `cendekia-release.sha256`, tinggal kau unduh aja. indeks skripsi mingguannya nggak ikut di situ, terbitnya sendiri di rilis bergulir [`index-latest`](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/index-latest), jadi datanya nambah terus tanpa nunggu rilis aplikasi berikutnya. yang kau unduh pun cuma berkas yang berubah, ga usah ngunduh ulang semuanya.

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

*di tengah diagram ada `nativeCall`. delapan modul di sekelilingnya nyambung ke jalur yang sama. data nggak dikirim ke server ya.*

hubungannya gini aja. aplikasi Android di [`app/`](app/) itu nyambungnya cuma lewat `nativeCall` di `cendekia-ffi`, terus ke inti native di [`core/`](core/). JSON-nya bolak-balik lewat JNI, `uniffi` nggak ada nyelip di tengah. beres, prosesnya berhenti aja, nunggu panggilan berikutnya masuk baru jalan lagi. delapan modul lain di diagram hub juga gitu jalurnya, sama aja.

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/layers-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/layers-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/layers-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/layers-light.svg">
  <img alt="Peta tiga lapis Cendekia berisi tampilan Compose dan nativeCall, mesin sebelas crate Rust dengan saringan kualitas, serta data SQLite, cache berjenjang, dan PDFium di perangkat" src=".github/svg/layers-light.svg" width="880">
</picture>

</div>

*atasnya UI, tengahnya mesin Rust, bawahnya data SQLite. tiga-tiganya lokal semua ya.*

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

kelihatannya sih kek aplikasi pencari biasa aja. tapi prosesnya semua lokal, bedanya di situ. hasil saringannya nggak langsung tampil, harus lolos aturan kualitas dulu baru ditampilkan, status lengkap F01 sampai F57 ada semua di [`docs/FEATURES_MATRIX.md`](docs/FEATURES_MATRIX.md). tabel di bawah ini cuma yang paling sering kau pakai ya, sisanya di situ semua.

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/features-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/features-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/features-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/features-light.svg">
  <img alt="Enam ubin kemampuan Cendekia berikon, yaitu pencarian FTS5, tiga puluh sumber terbuka, sitasi sumber asli, ekspor PDFium, tanpa akun, dan indeks mingguan" src=".github/svg/features-light.svg" width="880">
</picture>

</div>

*enam-enamnya kerjanya lokal semua, data ke server nggak ada yang dikirim ya.*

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
> sebagiannya masih belum selesai sih.
> - **peta koroplet F49** statusnya `partial`, layar datanya nampilin `geo_missing` soalnya `tools/geo/build_geo.py` belum ngehasilin `indonesia_adm2.cndm` dari geoBoundaries ADM2.
> - **lencana SINTA** udah nyambung di inti native, tapi `data/sinta_journals.json` masih dikirim kosong, nunggu sumber data yang boleh dipakai ulang. pencarian SINTA sama Garuda buka tautan luar aja buat gantinya.
> - **kunci dan email pilihan** buat CORE, BPS WebAPI, Zotero, Unpaywall, sama Semantic Scholar cuma disimpan di perangkat. model OCR sama terjemahan ML Kit keunduh pertama kali kau pakai.

## Bangun dari sumber

buat kau yang mau bangun sendiri, alatnya Rust 1.82 atau lebih baru, Java 17, Gradle 8.9, Android SDK 35, sama NDK 27, itu aja yang dibutuhin. repo ini nggak nyertain Gradle wrapper, jadi yang kepakai `gradle` dari PATH selama build. urutannya ngikutin `.github/workflows/ci.yml` aja, tinggal kau jalanin perintah di bawah, nggak pala ribet kok.

```bash
# Unduh libpdfium.so arm64-v8a ke app/src/main/jniLibs/arm64-v8a/ mengikuti .github/workflows/ci.yml
cargo build -p cendekia-ffi --release --target aarch64-linux-android
cp target/aarch64-linux-android/release/libcendekia_ffi.so app/src/main/jniLibs/arm64-v8a/libcendekia.so
gradle :app:assembleRelease
```

<details>
<summary>gimana CI sama rilis bertanda tangannya jalan</summary>

alurnya begini ya, satu per satu.

1. **pemicu** tiap pull request ke `main`, `.github/workflows/ci.yml` jalan buat build APK debug. push ke `main`, jalan lagi buat `lintRelease` sama `assembleRelease`. blok `concurrency`nya ngebatalin proses lama di ref yang sama.
2. **inti Rust** diperiksanya pakai `cargo fmt --check`, `cargo build --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, sama `cargo test --workspace`.
3. **penjaga repo** sebelum build Android mulai, tiga pemeriksa jalan duluan, `tools/ci/check_workflows.py`, `tools/ci/check_version.py`, sama `tools/ci/check_assets.py`. pemeriksa versinya mastiin versi pertama di README sama dengan `VERSION` di inti Rust.
4. **pdfium dan android** `libpdfium.so` pra-bangun diunduh dulu dari `bblanchon/pdfium-binaries`, APK release dibangun, cap versi hasil build diperiksa pakai `aapt`. build gagal, ekor lognya dikirim jadi komentar commit pakai `tools/ci/annotate.py`.
5. **rilis bertanda tangan** di tag `v*`, yang jalan `.github/workflows/release.yml`. apknya ditandatangani pakai secret keystore CI kalau ada. secretnya kosong, jatuh ke kunci debug, biar buildnya tetap bisa kau periksa.

</details>

<details>
<summary>izin sama jaringan</summary>

izin yang diminta manifes aplikasinya ada beberapa ya. `android.permission.INTERNET`, `android.permission.ACCESS_NETWORK_STATE`, `android.permission.POST_NOTIFICATIONS`, `android.permission.CAMERA`, `android.permission.RECEIVE_BOOT_COMPLETED`, `android.permission.FOREGROUND_SERVICE`, `android.permission.FOREGROUND_SERVICE_DATA_SYNC`, sama `android.permission.WAKE_LOCK`. kamera kepakainya buat mindai QR pas berbagi berkas.

lapisan HTTP internalnya pakai User-Agent sopan, bentuknya `Cendekia/<versi>`. cache-nya berjenjang, hasil pencarian tujuh hari, metadata dua puluh empat jam, isi tiga puluh hari. pemutus sirkuit per host juga ada, tiga kali gagal hostnya diputus lima menit. batas sambungannya enam detik, totalnya dua belas detik. layar lalu lintas di aplikasi nampilin host yang pernah dihubungi sama jumlah byte yang lewat, jadi data yang keluar tinggal kau cek langsung dari situ.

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

*indexer jalan tiap senin jam 03.17 UTC. data lama nggak dihapus, makanya korpusnya nambah terus.*

prosesnya jalan di workflow `.github/workflows/index.yml`. korpus dipulihkan dulu dari aset rilis `index-corpus`, metadata OAI-PMH dipanen pelan-pelan, terus `build-index` jalan, shard `*.db.zst` sama `manifest.json` diterbitin ke rilis bergulir `index-latest` dulu, baru semua asetnya diverifikasi pakai `tools/index/verify_release.py`. [`docs/KNOWN_LIMITS.md`](docs/KNOWN_LIMITS.md) nyatet sekitar 20.600 catatan skripsi Indonesia dari DOAJ dan Neliti dalam 28 shard per provinsi.

di perangkat kerjanya begini. aplikasi ngambil `manifest.json`, ngunduh shard yang berubah, mariksa sha256-nya, terus berkasnya ditukar secara atomik. berkas lama tetap dipakai sampai yang baru lolos pemeriksaan. dari pengukuran `tools/harvest/probe.py`, yang ngerespons dari runner GitHub tinggal `doaj` sama `neliti`. endpoint kampus `uinsu`, `unimal`, sama `unsyiah` tercatat galat atau kedaluwarsa di `data/oai_repositories.json`. soalnya batasannya ditulis terbuka, biar jumlahnya nggak disalahartikan lebih besar dari isi sebenarnya.

## Dokumen dan privasi

soal catatan pengguna, nyimpannya di penyimpanan privat perangkat, di dalam SQLite WAL sama FTS5. kunci API sama email ada di `settings_kv`, di balik Android Keystore. diekspor ga, masuk log juga nggak pernah. ekspor ZIP penuh lewat `export_all` pun selalu ngeluarin kuncinya dari paket. `wipe_all` sekali jalan ngapus tabel pengguna sama cache HTTP. rinciannya ada di [`docs/PRIVACY.md`](docs/PRIVACY.md).

| Sisi teknis | Keterangan |
| --- | --- |
| Platform | Android arm64-v8a dengan minSdk 26, targetSdk 35, dan compileSdk 35 |
| Bahasa dan UI | Kotlin 2.0.21, Java 17, Jetpack Compose, Material 3, dan Compose BOM 2024.12.01 |
| Inti native | Workspace Rust sebelas crate yang dibangun menjadi satu `cdylib` JNI untuk arm64-v8a |
| Penyimpanan | SQLite WAL dan FTS5 hanya di perangkat, tanpa backend, akun, analitik, atau pelacak crash |
| Jaringan | HTTPS melalui reqwest dengan rustls, cache berjenjang, pemutus sirkuit per host, dan User-Agent sopan |
| Lisensi | Apache-2.0 untuk repo, dengan catatan terbuka bahwa metadata crate pada `Cargo.toml` mencantumkan MIT |

- [`docs/FEATURES_MATRIX.md`](docs/FEATURES_MATRIX.md) nyimpen status F01 sampai F57 dan nandain F49 satu-satunya yang `partial`.
- [`docs/SOURCES.md`](docs/SOURCES.md) nyatet host jaringan sama status verifikasi tiap sumber.
- [`docs/KNOWN_LIMITS.md`](docs/KNOWN_LIMITS.md) nulis batasan yang disengaja, termasuk tipisnya indeks statis sama ketergantungan ke PDFium hasil unduhan.
- [`docs/DECISIONS.md`](docs/DECISIONS.md) nyatet tiga belas keputusan arsitektur inti di repo ini.
- [`docs/PRIVACY.md`](docs/PRIVACY.md) ngejelasin penyimpanan lokal sama kontrol atas data pengguna.

<details>
<summary>mau nyumbang? baca dulu ini</summary>

perubahan ke `main` lewat pull request. pemeriksaannya sama kayak push biasa, `.github/workflows/ci.yml` juga. ada yang berubah dari jumlah crate, jumlah provider, versi rilis, prasyarat build, alur indeks, atau dokumen di `docs/`? sekalian kau perbarui `README.md` sama SVG yang kena dampaknya di pull request yang sama. aturan lengkapnya ada di [`.agents/skills/repo-readme/SKILL.md`](.agents/skills/repo-readme/SKILL.md). di situ juga ditulis larangan naruh gambar dokumentasi di folder aset. soalnya `tools/ci/check_assets.py` nganggep semua rujukan ke folder aset itu aset APK di dalam aplikasi.

</details>

---

udah, segitu aja intinya. datanya tetap ada di perangkat kau, kapan pun bisa kau buka lagi.

[Apache-2.0](LICENSE) · [Rilis](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases) · [Privasi](docs/PRIVACY.md)
