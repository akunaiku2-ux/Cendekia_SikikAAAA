<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/hero-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/hero-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/hero-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/hero-light.svg">
  <img alt="woi bujang, cak lah ko tengok ini bah" src=".github/svg/hero-light.svg" width="880">
</picture>

<br>

[![Rilis v1.0.2](https://img.shields.io/badge/rilis-v1.0.2-0B6A57?style=flat-square)](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/v1.0.2)
[![CI](https://img.shields.io/github/actions/workflow/status/akunaiku2-ux/Cendekia_SikikAAAA/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/actions/workflows/ci.yml)
[![Lisensi Apache-2.0](https://img.shields.io/badge/lisensi-Apache--2.0-1B1F3B?style=flat-square)](LICENSE)
[![Android arm64](https://img.shields.io/badge/Android-arm64%20%C2%B7%20minSdk%2026-49463C?style=flat-square)](app/build.gradle.kts)

[ini yang baru](#rilis-terbaru) · [dalam-dalamnya](#cara-kerja) · [bawah ni pulak](#kemampuan) · [bangun sendiri](#bangun-dari-sumber) · [tiap Senin](#indeks-skripsi-statis-f56) · [urusan ko](#dokumen-dan-privasi)

</div>

woi bujang, cak lah ko tengok ini

bapakmu, bodat lah ko, jangan asal nanya dulu, tengok bentar apa yang awak pegang ini bah

awak pegang satu ini bah, udah lama awak utak-atik dia di sini, ko tengok aja lah ke bawah tu isinya, bodat lah awak ceritakan fitur-fiturnya satu-satu, macam jualan ikan pulak nanti rasanya

palak kali awak nahan diri ga jualan ikan di sini bah, asem lah, ko mau ngapa-ngapain terserah ko lah, itu aja

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/journey-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/journey-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/journey-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/journey-light.svg">
  <img alt="empat langkah pencarian, dari bilah pencarian, saringan mesin lokal, sumber asli, sampe tersimpan di SQLite di perangkat kau" src=".github/svg/journey-light.svg" width="880">
</picture>

</div>

*tengok gambarnya aja bah, empat langkahnya di situ semua, bodat lah awak ceritakan ulang satu-satu*

## <a id="rilis-terbaru"></a>ini yang baru bah

versi **v1.0.2** dah nongol bah di [rilis v1.0.2](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/v1.0.2), di situ dia, ambil aja ko kalau mau, ga usah ko tanya-tanya dulu

berkasnya `cendekia-v1.0.2.apk` sama `cendekia-release.sha256` tu, unduh aja ko

mingguannya beda pulak, bapakmu terbit sendiri dia di [`index-latest`](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/index-latest) yang bergulir tu, bodat lah ko tanya lagi, tengok aja situ

udah itu aja bah, bodat lah ko tanya-tanya lagi, tengok aja halamannya ko

## <a id="cara-kerja"></a>tengok dalam-dalamnya pulak

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/arch-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/arch-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/arch-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/arch-light.svg">
  <img alt="diagram hub cendekia, nativeCall di tengah, dikelilingi Compose, sebelas crate Rust, SQLite, tiga puluh sumber, cache HTTP, saringan kualitas, PDFium, sama berbagi berkas lewat QR" src=".github/svg/arch-light.svg" width="880">
</picture>

</div>

*tengok hub-nya di gambar tu aja bah, tengahnya `nativeCall` tu, bodat lah awak jelasin modul-modulnya, tengok aja gambarnya ko*

hubungannya tengok di diagram hub tu aja bah, awak malas pulak jelasin satu-satu

tengahnya `nativeCall`, [`app/`](app/) di sini, [`core/`](core/) di sana, udah bodat lah itu aja, tengok gambarnya ko, gambarnya dah ngomong sendiri bah

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/layers-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/layers-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/layers-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/layers-light.svg">
  <img alt="peta tiga lapis cendekia, tampilan Compose sama nativeCall, mesin sebelas crate Rust pakai saringan kualitas, terus data SQLite, cache berjenjang, sama PDFium di perangkat" src=".github/svg/layers-light.svg" width="880">
</picture>

</div>

*tiga lapisnya tengok di gambar tu aja bah, bodat lah awak ulang lagi di sini, gambarnya dah jelas tu*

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

## <a id="kemampuan"></a>tengok bawah ni pulak bah

tengok diagram sama tabel bawah tu aja bah, bodat lah awak promosikan satu-satu di sini, macam jualan ikan pulak rasanya

yang lengkap statusnya di [`docs/FEATURES_MATRIX.md`](docs/FEATURES_MATRIX.md), cak lah ko tengok sendiri, awak ga mau jualan fitur di sini bah

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/features-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/features-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/features-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/features-light.svg">
  <img alt="enam ubin kemampuan cendekia, pencarian FTS5, tiga puluh sumber terbuka, sitasi sumber asli, ekspor PDFium, tanpa akun, sama indeks mingguan" src=".github/svg/features-light.svg" width="880">
</picture>

</div>

*enam ubinnya tengok di gambar tu aja bah, bodat lah awak sebutkan satu-satu, tengok aja ko*

| bawah ni pulak | jejaknya di repo |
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
> sebagiannya masih belum beres sih, bodat lah jujur aja, belum semua kelar bah
> - **peta koroplet F49** statusnya `partial`, layar datanya nunjukin `geo_missing`, `tools/geo/build_geo.py` belum ngehasilin `indonesia_adm2.cndm` dari geoBoundaries ADM2, itu masalahnya
> - **lencana SINTA** di inti native dah nyambung ya, tapi `data/sinta_journals.json` masih dikirim kosong, nunggu sumber data yang boleh dipakai ulang dulu, pencarian SINTA sama Garuda buka tautan luar aja buat gantinya
> - **kunci sama email pilihan** buat CORE, BPS WebAPI, Zotero, Unpaywall, sama Semantic Scholar cuma tersimpan di perangkat ko semua, model OCR sama terjemahan ML Kit keunduhnya pas pertama kali ko pakai

## <a id="bangun-dari-sumber"></a>mau bangun sendiri ko? bodat lah cak dulu

mau bangun sendiri ko? bodat lah, cak dulu

alatnya Rust 1.82 atau lebih baru, Java 17, Gradle 8.9, Android SDK 35, sama NDK 27, itu aja bah yang awak butuhin, palak kali awak dulu nyiapinnya bah, repo ini ga nyertain Gradle wrapper, yang kepakai `gradle` dari PATH selama build jalan

urutannya ngikutin `.github/workflows/ci.yml` aja, tengok workflow-nya, perintahnya di bawah tu, udah jalanin aja ko, kelar

```bash
# Unduh libpdfium.so arm64-v8a ke app/src/main/jniLibs/arm64-v8a/ mengikuti .github/workflows/ci.yml
cargo build -p cendekia-ffi --release --target aarch64-linux-android
cp target/aarch64-linux-android/release/libcendekia_ffi.so app/src/main/jniLibs/arm64-v8a/libcendekia.so
gradle :app:assembleRelease
```

<details>
<summary>gimana jalan si CI sama rilis bertanda tangannya</summary>

alurnya gini ya, awak ceritain satu-satu, tengok aja ko

1. **pemicu** tiap pull request ke `main`, `.github/workflows/ci.yml` jalan buat build APK debug, push ke `main` pun jalan lagi buat `lintRelease` sama `assembleRelease`, blok `concurrency`-nya ngebatalin proses lama di ref yang sama ya
2. **inti Rust** diperiksanya begini, `cargo fmt --check`, `cargo build --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, sama `cargo test --workspace` ya
3. **penjaga repo**-nya jalan duluan sebelum build Android mulai, tiga pemeriksa, `tools/ci/check_workflows.py`, `tools/ci/check_version.py`, sama `tools/ci/check_assets.py`, pemeriksa versinya mastiin versi pertama di README itu sama dengan `VERSION` di inti Rust
4. **pdfium sama android**-nya, `libpdfium.so` pra-bangun diunduh dulu dari `bblanchon/pdfium-binaries`, terus APK release dibangun, cap versi hasil buildnya diperiksa pakai `aapt`, buildnya gagal pun ekor lognya dikirim jadi komentar commit pakai `tools/ci/annotate.py`
5. **rilis bertanda tangan**-nya di tag `v*`, yang jalan `.github/workflows/release.yml`, apknya ditandatangani pakai secret keystore CI kalau ada ya, secretnya kosong pun jatuh ke kunci debug, biar buildnya tetap bisa ko periksa

</details>

<details>
<summary>izin sama jaringan-jaringannya</summary>

izin yang diminta manifesnya ada beberapa ini bah, bodat lah banyaknya, tengok aja ko

`android.permission.INTERNET`, `android.permission.ACCESS_NETWORK_STATE`, `android.permission.POST_NOTIFICATIONS`, `android.permission.CAMERA`, `android.permission.RECEIVE_BOOT_COMPLETED`, `android.permission.FOREGROUND_SERVICE`, `android.permission.FOREGROUND_SERVICE_DATA_SYNC`, sama `android.permission.WAKE_LOCK`

yang kameranya itu kepakai buat mindai QR pas ko berbagi berkas

lapisan HTTP di dalamnya pakai User-Agent yang sopan, bentuknya `Cendekia/<versi>`

cache-nya berjenjang ya bah, palak kali awak ngaturnya, asem lah lama-lamanya itu, hasil pencarian tujuh hari, metadata dua puluh empat jam, isi tiga puluh hari

pemutus sirkuit per host pun ada, tiga kali gagal hostnya langsung diputus lima menit, batas sambungannya enam detik, totalnya dua belas detik

layar lalu lintas di aplikasi nunjukin host mana aja yang pernah dihubungi sama jumlah byte yang lewat, data yang keluar itu bisa ko cek sendiri langsung dari situ

</details>

## <a id="indeks-skripsi-statis-f56"></a>yang tiap Senin tu bah (F56)

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/flow-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/flow-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/flow-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/flow-light.svg">
  <img alt="alur indeks skripsi statis, dari GitHub Actions sama OAI-PMH ke build-index, rilis index-latest, terus ke perangkat Android kau" src=".github/svg/flow-light.svg" width="880">
</picture>

</div>

*alurnya tengok di gambar tu aja bah, indexer-nya tiap Senin jam 03.17 UTC jalan, bodat lah nunggunya itu, tengok aja gambarnya ko*

prosesnya tengok alur di gambar tu aja bah, bodat lah awak jelasin satu-satu, gambarnya dah ada di atas tu

workflow-nya di `.github/workflows/index.yml` tu bah, bodat lah awak jelasin alurnya, gambar di atas tu dah ngomong sendiri, token-tokennya `index-corpus`, `build-index`, `*.db.zst`, `manifest.json`, `index-latest`, `verify_release.py` tu cuma nama-namanya aja bah, tengok aja ko

angka-angkanya di [`docs/KNOWN_LIMITS.md`](docs/KNOWN_LIMITS.md) aja bah, sekitar 20.600 catatan dari DOAJ sama Neliti dalam 28 shard per provinsi tu, bodat lah awak ulang lagi di sini

di perangkat ko urusannya manifest sama shard berubah aja bah, sha256 tu cuma nama pemeriksanya, bodat lah awak ceritakan tukar-tukarnya, itu aja intinya ko

dari `tools/harvest/probe.py` yang ngerespons tinggal `doaj` sama `neliti` aja bah, `uinsu`, `unimal`, sama `unsyiah` galat atau kedaluwarsa di `data/oai_repositories.json`, bodat lah memang gitu keadaannya, batasannya ditulis terbuka biar angkanya ga disalahartikan ko

## <a id="dokumen-dan-privasi"></a>dokumen sama urusan ko sendiri bah

soal catatan ko sendiri bah, bodat lah awak jelasin tempat-tempatnya, tengok tabel bawah tu aja, SQLite WAL FTS5 tu cuma nama tempatnya bah

`settings_kv`, Android Keystore tu cuma nama-nama urusannya bah, kunci API sama email dijaga di situ, diekspor ga, masuk log pun ga pernah, bodat lah kalau ada yang macam-macam pulak

`export_all` sama `wipe_all` tu juga nama-nama aja bah, bodat lah awak ceritakan kerjanya, rinciannya di [`docs/PRIVACY.md`](docs/PRIVACY.md), cak lah ko tengok sendiri

| sisi teknis | keterangannya |
| --- | --- |
| Platform | Android arm64-v8a, minSdk 26, targetSdk 35, compileSdk 35 ya |
| Bahasa dan UI | Kotlin 2.0.21, Java 17, Jetpack Compose, Material 3, sama Compose BOM 2024.12.01 |
| Inti native | workspace Rust sebelas crate, dibangun jadi satu `cdylib` JNI buat arm64-v8a |
| Penyimpanan | SQLite WAL sama FTS5 cuma di perangkat, ga ada backend, akun, analitik, atau pelacak crash |
| Jaringan | HTTPS lewat reqwest pakai rustls, cache berjenjang, pemutus sirkuit per host, sama User-Agent yang sopan |
| Lisensi | Apache-2.0 buat repo ini, catatan terbukanya, metadata crate di `Cargo.toml` itu nyantumin MIT |

- [`docs/FEATURES_MATRIX.md`](docs/FEATURES_MATRIX.md) status F01 sampai F57 semua di situ ya, F49 doang yang `partial`, cak lah ko tengok
- [`docs/SOURCES.md`](docs/SOURCES.md) nyatet host jaringan sama status verifikasi tiap sumbernya
- [`docs/KNOWN_LIMITS.md`](docs/KNOWN_LIMITS.md) batasan yang disengaja, indeks statisnya tipis, sama PDFium hasil unduhan itu
- [`docs/DECISIONS.md`](docs/DECISIONS.md) nyatet tiga belas keputusan arsitektur inti di repo ini
- [`docs/PRIVACY.md`](docs/PRIVACY.md) penyimpanan lokal, sama kontrol ko atas data sendiri

<details>
<summary>mau nyumbang? baca dulu ini ya</summary>

perubahan ke `main` itu lewat pull request ya bah, pemeriksaannya sama kek push biasa pakai `.github/workflows/ci.yml` juga

ada yang berubah dari jumlah crate, jumlah provider, versi rilis, prasyarat build, alur indeks, atau dokumen di `docs/`?

sekalian ko perbarui `README.md` sama SVG yang kena dampaknya di PR yang sama ya

aturan lengkapnya ada di [`.agents/skills/repo-readme/SKILL.md`](.agents/skills/repo-readme/SKILL.md), di situ juga ditulis pulak larangan naruh gambar dokumentasi di folder aset itu, bodat lah, soalnya `tools/ci/check_assets.py` nganggep semua rujukan ke folder aset itu aset APK di dalam aplikasi

</details>

---

udah ya bah, bodat lah segitu aja intinya, ga usah ko panjang-panjangkan pulak

datanya tetap ada di perangkat ko sendiri, kapan pun ko buka lagi pun tetap ada di situ

[Apache-2.0](LICENSE) · [Rilis](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases) · [Privasi](docs/PRIVACY.md)
