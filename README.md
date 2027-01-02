<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/hero-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/hero-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/hero-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/hero-light.svg">
  <img alt="cendekia, risetnya tetap tersimpan di perangkat walau sinyal hilang" src=".github/svg/hero-light.svg" width="880">
</picture>

<br>

[![Rilis v1.0.2](https://img.shields.io/badge/rilis-v1.0.2-0B6A57?style=flat-square)](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/v1.0.2)
[![CI](https://img.shields.io/github/actions/workflow/status/akunaiku2-ux/Cendekia_SikikAAAA/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/actions/workflows/ci.yml)
[![Lisensi Apache-2.0](https://img.shields.io/badge/lisensi-Apache--2.0-1B1F3B?style=flat-square)](LICENSE)
[![Android arm64](https://img.shields.io/badge/Android-arm64%20%C2%B7%20minSdk%2026-49463C?style=flat-square)](app/build.gradle.kts)

[yang paling baru](#rilis-terbaru) · [cemana kerjanya](#cara-kerja) · [bisa apa aja](#kemampuan) · [bangun sendiri](#bangun-dari-sumber) · [indeks skripsinya](#indeks-skripsi-statis-f56) · [privasi kau](#dokumen-dan-privasi)

</div>

weh, kenalan dulu ya sama cendekia ini, aplikasi Android buat nyari skripsi, jurnal, sama sumber-sumber terbuka lain itu loh, sumbernya ada 30 dan kau bisa cari satu-satu dari situ, gampang aja kok.

datanya semua awak simpan di perangkat sendiri, pakai SQLite, jadi internet mati pun ga masalah, hasil pencarian kemarin tetap bisa kau buka lagi kapan aja kau mau, ga perlu akun, ga ada analitik yang mantau-mantau juga. terus hasil pencariannya masuk cache tujuh hari, besok-besoknya kau cari hal yang sama lagi ga usah ditarik ulang dari sumbernya, datanya dah nangkring di perangkat.

cuma ya cakupannya masih terbatas sih, datanya pun ga selalu lengkap, memang gitu keadaannya. tapi ga pala ribet, kau buka aplikasinya kapan pun, hasilnya dah ada aja di situ, ga mulai dari nol lagi.

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/journey-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/journey-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/journey-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/journey-light.svg">
  <img alt="empat langkah pencarian, dari bilah pencarian, saringan mesin lokal, sumber asli, sampe tersimpan di SQLite di perangkat kau" src=".github/svg/journey-light.svg" width="880">
</picture>

</div>

*empat langkahnya semua di perangkat ya. kau nulis di bilah pencarian, mesin lokal nyaring dulu, baru kau buka sumber aslinya, ujung-ujungnya disimpan ke SQLite. server ga kepakai sama sekali, jan khawatir.*

## <a id="rilis-terbaru"></a>yang paling baru, v1.0.2 dah bisa kau unduh

versi **v1.0.2** dah nongol di halaman [rilis v1.0.2](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/v1.0.2), isinya lengkap, ada `cendekia-v1.0.2.apk` sama `cendekia-release.sha256`, tinggal kau unduh aja ya. indeks skripsi yang mingguan itu ga ikut di paket situ, dia terbit sendiri di rilis bergulir [`index-latest`](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/index-latest), jadi datanya nambah terus jalan, ga pakai nunggu rilis aplikasi berikutnya keluar. yang kau unduh pun nanti cuma berkas yang berubah, ga usah ngunduh ulang semuanya dari awal.

## <a id="cara-kerja"></a>cemana kerjanya di dalam

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/arch-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/arch-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/arch-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/arch-light.svg">
  <img alt="diagram hub cendekia, nativeCall di tengah, dikelilingi Compose, sebelas crate Rust, SQLite, tiga puluh sumber, cache HTTP, saringan kualitas, PDFium, sama berbagi berkas lewat QR" src=".github/svg/arch-light.svg" width="880">
</picture>

</div>

*di tengah diagram itu ada `nativeCall` ya. delapan modul di kelilingnya semua nyambung ke jalur yang sama itu. data ga dikirim ke server, tenang aja.*

hubungannya gini aja ya. aplikasi Android yang di [`app/`](app/) itu nyambungnya cuma lewat `nativeCall` di `cendekia-ffi`, terus masuk ke inti native di [`core/`](core/). JSON-nya bolak-balik lewat JNI, ga ada `uniffi` nyelip di tengah-tengah. beres urusan, prosesnya berhenti aja di situ, nunggu panggilan kau berikutnya masuk baru jalan lagi. delapan modul lain yang di diagram hub itu pun sama jalurnya, ga beda-beda.

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/layers-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/layers-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/layers-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/layers-light.svg">
  <img alt="peta tiga lapis cendekia, tampilan Compose sama nativeCall, mesin sebelas crate Rust pakai saringan kualitas, terus data SQLite, cache berjenjang, sama PDFium di perangkat" src=".github/svg/layers-light.svg" width="880">
</picture>

</div>

*atasnya UI, tengahnya mesin Rust, bawahnya data SQLite. tiga-tiganya lokal semua ya, ga ada yang lari ke server.*

| Path | isinya |
| --- | --- |
| [`core/`](core/) | workspace Rust, sebelas crate. ada `sources` buat 30 providernya, terus `search`, `access`, `quality`, `cite`, `data`, `pdf`, `index`, `lib`, `store`, sama `ffi` yang jadi pintu JNI-nya |
| [`app/`](app/) | aplikasi Compose-nya, Kotlin 2.0.21 sama Material 3 buat SDK 26 sampai 35, isinya lima tab, Cari, Data, Perpustakaan, Tulis, sama Alat |
| [`tools/harvest/`](tools/harvest/) | pemanen OAI-PMH, lajunya dibatasin sopan-sopan, baca daftarnya dari `data/oai_repositories.json` |
| [`tools/index/`](tools/index/) | `build-index`-nya ngubah JSONL jadi shard SQLite FTS5 yang dikompres zstd, sekalian bikin `manifest.json` isi sha256-nya |
| [`tools/geo/`](tools/geo/) | ngubah GeoJSON jadi format peta biner `CNDM`, buat kerjaan F49 itu |
| [`tools/glossary/`](tools/glossary/) | glosarium Indonesia Inggris buat ngembangin kueri antar-bahasa secara luring, buat F33 sama F06 |
| [`data/`](data/) | bahan kurasinya di sini, glosarium, daftar endpoint OAI, templat daftar periksa, sama override kode wilayah |
| [`docs/`](docs/) | `FEATURES_MATRIX.md` buat status F01 sampai F57, `SOURCES.md`, `KNOWN_LIMITS.md`, `DECISIONS.md`, sama `PRIVACY.md` |

## <a id="kemampuan"></a>bisa apa aja sih ini

kelihatannya sih kek aplikasi pencari biasa aja ya. bedanya, prosesnya semua lokal, di situ poinnya. hasil saringannya pun ga langsung tampil, harus lolos aturan kualitasnya dulu baru nunjuk, yang lengkap soal status F01 sampai F57 itu semua ada di [`docs/FEATURES_MATRIX.md`](docs/FEATURES_MATRIX.md), tabel di bawah cuma yang paling sering kau pakai aja, sisanya di situ semua.

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/features-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/features-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/features-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/features-light.svg">
  <img alt="enam ubin kemampuan cendekia, pencarian FTS5, tiga puluh sumber terbuka, sitasi sumber asli, ekspor PDFium, tanpa akun, sama indeks mingguan" src=".github/svg/features-light.svg" width="880">
</picture>

</div>

*enam-enamnya lokal semua kerjanya ya. data ga ada yang dikirim ke server.*

| kemampuan | jejaknya di repo |
| --- | --- |
| nyari ke 30 sumber sekaligus, urutannya diatur RRF berbobot `k=60` | `core/cendekia-sources/` nyimpen registry provider sama urutan panggilannya |
| ngilangin dobel-dobelnya berjenjang, dari DOI, ISBN, arXiv, sama PMID, sampe judul yang mirip-mirip | `core/cendekia-search/` ngurus skor relevansi, sitasi, kebaruan, akses terbuka, kelengkapan, sama bahasanya |
| resolver akses terbukanya sepuluh langkah, retraktasi pun diperingatin | F10 sama F13 di matriks fitur, jalurnya lewat `core/cendekia-access/` |
| baca PDF-nya pakai PDFium, bisa sorotan sama TTS juga | F34 jalan di atas `libpdfium.so` arm64-v8a, itu hasil unduhan pas build |
| ekspor sitasi CSLnya buat APA, Harvard, IEEE, Vancouver, MLA, Chicago, sama ACS | F36 pakai templat CSL yang dah tersimpan bareng data kurasi |
| mariksa sitasi DOCX sama njagain teks ga tumpang-tindih, semua lokal | F41 sama F42 mariksanya tanpa ngirim naskah kau ke server mana pun |
| peta sitasi, matriks literatur, sama bacaan tiga menit | F22, F25, sama F24 ngerangkai hasil saringan jadi bahan nulis |
| statcheck sama GRIM buat mariksa statistik, analisis CSV pun di perangkat aja | F20 sama F46 sampai F48 tinggalnya di `core/cendekia-quality/` sama layar Alat |
| kartu hafalan SM-2, catatan Zettelkasten, pelacak, sama daftar periksa | F50 sampai F53 ngejaga kerjaan nulis kau tetap utuh di penyimpanan privat |
| berbagi berkas `.cendekia` lewat QR, ekspor impornya luring semua | F54 sama F55 jalannya tanpa perantara akun sama sekali |
| kunci BYOK buat layanan pilihan, di balik Android Keystore ya | F57 cuma nunjukin status punya kuncinya aja ke antarmuka |

> [!NOTE]
> sebagiannya masih belum beres sih, jujur aja.
> - **peta koroplet F49** statusnya `partial`, layar datanya nampilin `geo_missing` soalnya `tools/geo/build_geo.py` belum ngehasilin `indonesia_adm2.cndm` dari geoBoundaries ADM2.
> - **lencana SINTA** di inti native dah nyambung ya, tapi `data/sinta_journals.json` masih dikirim kosong, nunggu sumber data yang boleh dipakai ulang dulu. pencarian SINTA sama Garuda buka tautan luar aja buat gantinya.
> - **kunci sama email pilihan** buat CORE, BPS WebAPI, Zotero, Unpaywall, sama Semantic Scholar cuma tersimpan di perangkat kau. model OCR sama terjemahan ML Kit keunduhnya pas pertama kali kau pakai.

## <a id="bangun-dari-sumber"></a>mau bangun sendiri? gini caranya

buat kau yang pengen bangun sendiri, alatnya cuma Rust 1.82 atau yang lebih baru, Java 17, Gradle 8.9, Android SDK 35, sama NDK 27, itu aja yang dibutuhin. repo ini ga nyertain Gradle wrapper ya, jadi yang kepakai itu `gradle` dari PATH selama build jalan. urutannya ngikutin `.github/workflows/ci.yml` aja kok, tinggal kau jalanin perintah di bawah ini, ga pala ribet.

```bash
# Unduh libpdfium.so arm64-v8a ke app/src/main/jniLibs/arm64-v8a/ mengikuti .github/workflows/ci.yml
cargo build -p cendekia-ffi --release --target aarch64-linux-android
cp target/aarch64-linux-android/release/libcendekia_ffi.so app/src/main/jniLibs/arm64-v8a/libcendekia.so
gradle :app:assembleRelease
```

<details>
<summary>gimana jalan si CI sama rilis bertanda tangannya</summary>

alurnya gini ya, awak ceritain satu-satu.

1. **pemicu** tiap pull request ke `main`, `.github/workflows/ci.yml` jalan buat build APK debug. push ke `main`, jalan lagi buat `lintRelease` sama `assembleRelease`. blok `concurrency`nya ngebatalin proses lama di ref yang sama.
2. **inti Rust** diperiksanya pakai `cargo fmt --check`, `cargo build --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, sama `cargo test --workspace`.
3. **penjaga repo**-nya jalan duluan sebelum build Android mulai, tiga pemeriksa, `tools/ci/check_workflows.py`, `tools/ci/check_version.py`, sama `tools/ci/check_assets.py`. pemeriksa versinya mastiin versi pertama yang tertulis di README itu sama dengan `VERSION` di inti Rust.
4. **pdfium sama android**-nya, `libpdfium.so` pra-bangun diunduh dulu dari `bblanchon/pdfium-binaries`, terus APK release dibangun, cap versi hasil buildnya diperiksa pakai `aapt`. buildnya gagal pun, ekor lognya dikirim jadi komentar commit pakai `tools/ci/annotate.py`.
5. **rilis bertanda tangan** di tag `v*`, yang jalan `.github/workflows/release.yml`. apknya ditandatangani pakai secret keystore CI kalau ada. secretnya kosong, jatuh ke kunci debug, biar buildnya tetap bisa kau periksa.

</details>

<details>
<summary>izin sama jaringan-jaringannya</summary>

izin yang diminta manifesnya ada beberapa ini ya, `android.permission.INTERNET`, `android.permission.ACCESS_NETWORK_STATE`, `android.permission.POST_NOTIFICATIONS`, `android.permission.CAMERA`, `android.permission.RECEIVE_BOOT_COMPLETED`, `android.permission.FOREGROUND_SERVICE`, `android.permission.FOREGROUND_SERVICE_DATA_SYNC`, sama `android.permission.WAKE_LOCK`. yang kameranya itu kepakai buat mindai QR pas kau berbagi berkas.

lapisan HTTP di dalamnya pakai User-Agent yang sopan, bentuknya `Cendekia/<versi>`. cache-nya berjenjang ya, hasil pencarian tujuh hari, metadata dua puluh empat jam, isi tiga puluh hari. pemutus sirkuit per host pun ada, tiga kali gagal hostnya langsung diputus lima menit. batas sambungannya enam detik, totalnya dua belas detik. layar lalu lintas di aplikasi nunjukin host mana aja yang pernah dihubungi sama jumlah byte yang lewat, jadi data yang keluar itu bisa kau cek sendiri langsung dari situ.

</details>

## <a id="indeks-skripsi-statis-f56"></a>indeks skripsinya yang mingguan itu (F56)

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/flow-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/flow-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/flow-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/flow-light.svg">
  <img alt="alur indeks skripsi statis, dari GitHub Actions sama OAI-PMH ke build-index, rilis index-latest, terus ke perangkat Android kau" src=".github/svg/flow-light.svg" width="880">
</picture>

</div>

*indexer-nya jalan tiap Senin jam 03.17 UTC ya. data lama ga dihapus, makanya korpusnya nambah terus aja.*

prosesnya jalan di workflow `.github/workflows/index.yml` ya. korpusnya dipulihkan dulu dari aset rilis `index-corpus`, metadata OAI-PMH dipanen pelan-pelan, terus `build-index` jalan, shard `*.db.zst` sama `manifest.json`-nya diterbitin ke rilis bergulir `index-latest` dulu, baru semua asetnya diverifikasi pakai `tools/index/verify_release.py`. [`docs/KNOWN_LIMITS.md`](docs/KNOWN_LIMITS.md) nyatet ada sekitar 20.600 catatan skripsi Indonesia dari DOAJ sama Neliti, dalam 28 shard per provinsi ya.

di perangkat kau, kerjanya gini. aplikasi ngambil `manifest.json`, ngunduh shard yang berubah aja, mariksa sha256-nya, terus berkasnya ditukar secara atomik. berkas lama tetap dipakai sampai yang baru lolos pemeriksaan ya. dari pengukuran `tools/harvest/probe.py`, yang masih ngerespons dari runner GitHub tinggal `doaj` sama `neliti` aja. endpoint kampus `uinsu`, `unimal`, sama `unsyiah` itu tercatat galat atau kedaluwarsa di `data/oai_repositories.json`. soalnya batasannya ditulis terbuka dari awal, biar jumlahnya ga disalahartikan lebih besar dari isi sebenarnya.

## <a id="dokumen-dan-privasi"></a>dokumen sama privasi kau

soal catatan kau sendiri, nyimpannya di penyimpanan privat perangkat, di dalam SQLite WAL sama FTS5 ya. kunci API sama email adanya di `settings_kv`, di balik Android Keystore. diekspor ga, masuk log pun ga pernah. ekspor ZIP penuh lewat `export_all` pun selalu ngeluarin kuncinya dari paketnya. `wipe_all` sekali jalan ngapus tabel pengguna sama cache HTTP sekalian. rinciannya ada di [`docs/PRIVACY.md`](docs/PRIVACY.md) ya.

| sisi teknis | keterangannya |
| --- | --- |
| Platform | Android arm64-v8a, minSdk 26, targetSdk 35, compileSdk 35 ya |
| Bahasa dan UI | Kotlin 2.0.21, Java 17, Jetpack Compose, Material 3, sama Compose BOM 2024.12.01 |
| Inti native | workspace Rust sebelas crate, dibangun jadi satu `cdylib` JNI buat arm64-v8a |
| Penyimpanan | SQLite WAL sama FTS5 cuma di perangkat, ga ada backend, akun, analitik, atau pelacak crash |
| Jaringan | HTTPS lewat reqwest pakai rustls, cache berjenjang, pemutus sirkuit per host, sama User-Agent yang sopan |
| Lisensi | Apache-2.0 buat repo ini, catatan terbukanya, metadata crate di `Cargo.toml` itu nyantumin MIT |

- [`docs/FEATURES_MATRIX.md`](docs/FEATURES_MATRIX.md) nyimpen status F01 sampai F57 ya, sama nandain F49 doang yang `partial`.
- [`docs/SOURCES.md`](docs/SOURCES.md) nyatet host jaringan sama status verifikasi tiap sumbernya.
- [`docs/KNOWN_LIMITS.md`](docs/KNOWN_LIMITS.md) nulis batasan yang disengaja, termasuk tipisnya indeks statis sama ketergantungan ke PDFium hasil unduhan itu.
- [`docs/DECISIONS.md`](docs/DECISIONS.md) nyatet tiga belas keputusan arsitektur inti di repo ini.
- [`docs/PRIVACY.md`](docs/PRIVACY.md) ngejelasin penyimpanan lokal sama kontrol atas data pengguna.

<details>
<summary>mau nyumbang? baca dulu ini ya</summary>

perubahan ke `main` itu lewat pull request ya. pemeriksaannya sama kek push biasa, pakai `.github/workflows/ci.yml` juga. ada yang berubah dari jumlah crate, jumlah provider, versi rilis, prasyarat build, alur indeks, atau dokumen di `docs/`? sekalian kau perbarui `README.md` sama SVG yang kena dampaknya di PR yang sama ya. aturan lengkapnya ada di [`.agents/skills/repo-readme/SKILL.md`](.agents/skills/repo-readme/SKILL.md). di situ juga ditulis larangan naruh gambar dokumentasi di folder aset itu. soalnya `tools/ci/check_assets.py` nganggep semua rujukan ke folder aset itu aset APK di dalam aplikasi.

</details>

---

udah ya, segitu aja intinya. datanya tetap ada di perangkat kau sendiri, kapan pun kau buka lagi pun tetap ada di situ.

[Apache-2.0](LICENSE) · [Rilis](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases) · [Privasi](docs/PRIVACY.md)
