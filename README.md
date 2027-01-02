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

woi bujang, cak lah ko tengok ini

bodat lah ko, jangan asal nanya dulu, tengok bentar apa yang awak pegang ini bah

nyari skripsi ko? jurnal? sumber terbuka apa pun itu? awak tarik satu-satu dari 30 sumber buat ko, ko saring sendiri di situ, mau cemana lagi

internet mati? bapakmu, bodat lah itu, datanya awak simpan semua di perangkat ko sendiri pakai SQLite, hasil kemarin tetap bisa ko buka lagi kapan aja ko mau, akun ga ada, yang mantau-mantau pun ga ada pulak

cuma ya jangan berharap lebih pulak, terbatas kali cakupannya, sikit aja dia itu, datanya ga selalu lengkap, bodat lah memang gitu keadaannya, tapi ko buka kapan pun hasilnya dah ada aja di situ, ga mulai dari nol lagi lah ko

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/journey-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/journey-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/journey-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/journey-light.svg">
  <img alt="empat langkah pencarian, dari bilah pencarian, saringan mesin lokal, sumber asli, sampe tersimpan di SQLite di perangkat kau" src=".github/svg/journey-light.svg" width="880">
</picture>

</div>

*empat langkahnya di perangkat semua ini bah*

*ko tulis di bilah pencarian, mesin lokal nyaring dulu, baru ko buka sumber aslinya, kesimpan ke SQLite*

*server ga kepakai sama sekali pulak, bodat lah kalau ko kira masih ada servernya, jan khawatir ko*

## <a id="rilis-terbaru"></a>yang paling baru, v1.0.2 dah bisa kau unduh

versi **v1.0.2** dah nongol di [rilis v1.0.2](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/v1.0.2), di situ dia bah, ambil aja ko kalau mau, ga usah ko tanya-tanya dulu

ada `cendekia-v1.0.2.apk` sama `cendekia-release.sha256`, unduh aja ko

mingguannya beda pulak, bapakmu terbit sendiri dia di [`index-latest`](https://github.com/akunaiku2-ux/Cendekia_SikikAAAA/releases/tag/index-latest) yang bergulir itu, datanya nambah terus ga pakai nunggu rilis aplikasi berikutnya

yang ko unduh nanti pun cuma berkas yang berubah aja, ga usah ngunduh ulang semuanya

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

*tengahnya `nativeCall` tu, delapan modul di kelilingnya nyambung ke jalur yang sama*

*data ga dikirim ke server pulak, bodat lah kalau ada yang ngirim diam-diam, tenang aja ko*

hubungannya sikit aja ini bah

[`app/`](app/) ke `nativeCall` di `cendekia-ffi`, terus ke [`core/`](core/), JSON bolak-balik lewat JNI, ga ada `uniffi` nyelip pulak di tengah

beres langsung berhenti aja dia bah, bodat lah dia nunggu, panggilan ko berikutnya masuk baru jalan lagi, delapan modul hub tu pun sama jalurnya, ga beda-beda

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/layers-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/layers-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/layers-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/layers-light.svg">
  <img alt="peta tiga lapis cendekia, tampilan Compose sama nativeCall, mesin sebelas crate Rust pakai saringan kualitas, terus data SQLite, cache berjenjang, sama PDFium di perangkat" src=".github/svg/layers-light.svg" width="880">
</picture>

</div>

*atasnya UI, tengahnya mesin Rust, bawahnya data SQLite*

*tiga-tiganya lokal semua ya, ga ada yang lari ke server*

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

tengok diagram sama tabel bawah tu ya, semua lokal kerjanya bah, jangan ko kira online pulak, ga ada server-serveran di sini, bodat lah kalau ko kira masih ada

yang lengkap F01 sampai F57 ada di [`docs/FEATURES_MATRIX.md`](docs/FEATURES_MATRIX.md), cak lah ko tengok di situ, tabel bawah cuma yang paling sering ko pakai aja

<div align="center">

<picture>
  <source media="(max-width: 640px) and (prefers-color-scheme: dark)" srcset=".github/svg/features-mobile-dark.svg">
  <source media="(max-width: 640px) and (prefers-color-scheme: light)" srcset=".github/svg/features-mobile-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset=".github/svg/features-dark.svg">
  <source media="(prefers-color-scheme: light)" srcset=".github/svg/features-light.svg">
  <img alt="enam ubin kemampuan cendekia, pencarian FTS5, tiga puluh sumber terbuka, sitasi sumber asli, ekspor PDFium, tanpa akun, sama indeks mingguan" src=".github/svg/features-light.svg" width="880">
</picture>

</div>

*enam-enamnya lokal semua kerjanya*

*data ga ada yang dikirim ke server*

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
> sebagiannya masih belum beres sih, bodat lah jujur aja, belum semua kelar bah
> - **peta koroplet F49** statusnya `partial`, layar datanya nunjukin `geo_missing`, `tools/geo/build_geo.py` belum ngehasilin `indonesia_adm2.cndm` dari geoBoundaries ADM2, itu masalahnya
> - **lencana SINTA** di inti native dah nyambung ya, tapi `data/sinta_journals.json` masih dikirim kosong, nunggu sumber data yang boleh dipakai ulang dulu, pencarian SINTA sama Garuda buka tautan luar aja buat gantinya
> - **kunci sama email pilihan** buat CORE, BPS WebAPI, Zotero, Unpaywall, sama Semantic Scholar cuma tersimpan di perangkat ko semua, model OCR sama terjemahan ML Kit keunduhnya pas pertama kali ko pakai

## <a id="bangun-dari-sumber"></a>mau bangun sendiri? gini caranya

mau bangun sendiri ko? bodat lah, cak dulu

alatnya Rust 1.82 atau lebih baru, Java 17, Gradle 8.9, Android SDK 35, sama NDK 27, itu aja bah yang dibutuhin, repo ini ga nyertain Gradle wrapper, yang kepakai `gradle` dari PATH selama build jalan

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

cache-nya berjenjang ya bah, hasil pencarian tujuh hari, bapakmu lamanya itu, metadata dua puluh empat jam, isi tiga puluh hari

pemutus sirkuit per host pun ada, tiga kali gagal hostnya langsung diputus lima menit, batas sambungannya enam detik, totalnya dua belas detik

layar lalu lintas di aplikasi nunjukin host mana aja yang pernah dihubungi sama jumlah byte yang lewat, data yang keluar itu bisa ko cek sendiri langsung dari situ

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

*indexer-nya jalan tiap Senin jam 03.17 UTC ya bah, bapakmu nunggunya itu, data lama ga dihapus makanya nambah terus aja korpusnya*

prosesnya di workflow `.github/workflows/index.yml` ya, korpus dari aset rilis `index-corpus` dipulihkan dulu, metadata OAI-PMH dipanen pelan-pelan bah, bodat lah sabar pulak nunggu `build-index` jalan

shard `*.db.zst` sama `manifest.json`-nya ke rilis bergulir `index-latest` dulu, baru semua asetnya diverifikasi pakai `tools/index/verify_release.py`

[`docs/KNOWN_LIMITS.md`](docs/KNOWN_LIMITS.md) nyatet sekitar 20.600 catatan skripsi Indonesia dari DOAJ sama Neliti, dalam 28 shard per provinsi ya, tengok aja ko di situ

di perangkat ko kerjanya gini bah

aplikasi ngambil `manifest.json`, ngunduh shard yang berubah aja, mariksa sha256-nya, berkasnya ditukar secara atomik, berkas lama tetap dipakai sampai yang baru lolos ya

dari `tools/harvest/probe.py` yang ngerespons dari runner GitHub tinggal `doaj` sama `neliti` aja, endpoint kampus `uinsu`, `unimal`, sama `unsyiah` tercatat galat atau kedaluwarsa di `data/oai_repositories.json`

batasannya ditulis terbuka dari awal, biar jumlahnya ga disalahartikan lebih besar dari isi sebenarnya

## <a id="dokumen-dan-privasi"></a>dokumen sama privasi kau

soal catatan ko sendiri ya bah, nyimpannya di penyimpanan privat perangkat, di dalam SQLite WAL sama FTS5

kunci API sama email ada di `settings_kv` di balik Android Keystore, diekspor ga bah, masuk log pun ga pernah, bodat lah kalau ada yang macam-macam pulak

ekspor ZIP penuh lewat `export_all` selalu ngeluarin kuncinya dari paketnya, `wipe_all` sekali jalan ngapus tabel pengguna sama cache HTTP sekalian

rinciannya ada di [`docs/PRIVACY.md`](docs/PRIVACY.md) ya, cak lah ko tengok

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
