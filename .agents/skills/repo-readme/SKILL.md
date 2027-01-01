---
name: repo-readme
description: Maintain Cendekia's README.md and paired .github/svg/*-{dark,light}.svg assets whenever architecture, provider count, build prerequisites, release version, index flow, or docs change. Locking the literary voice, motion spec, and CI constraints for all future README edits.
---

# Cendekia README & Vector Asset Skill

Gunakan skill ini saat mengubah atau meninjau `README.md` maupun aset vektor di `.github/svg/`. Skill ini adalah satu-satunya sumber aturan README repo. Bila aturan di sini bertabrakan dengan kandidat perubahan kecil, aturan repo yang tertulis di `tools/ci/` dan `AGENTS.md` selalu menang untuk fakta teknis.

## Sidik Jari Identitas yang Terkunci

Empat keputusan berikut sudah dipilih untuk Cendekia dan tidak diganti tanpa alasan yang ditulis jelas dalam pull request.

1. **Layout Archetype — Jurnal Pinggir Meja.** Jurnal lapangan nokturnal yang dibuka dengan surat pendek, lalu bergerak menjadi berkas teknis yang rapi. Urutan halamannya selalu hero, pembuka sastra, rilis, cara kerja, kemampuan, bangun dari sumber, indeks skripsi, lalu dokumen dan privasi. Tabel dan blok kode menampung fakta, prosa menampung rasa, dan keduanya tidak saling mencampuri pekerjaan.
2. **SVG Motif — Meja Belajar Tinta di atas Kertas.** Hero menggambar buku terbuka, lampu meja yang berpendar pelan, pita penanda, kartu indeks melayang, dan jendela kecil yang menyala sebagai jeda siang dan malam. Diagram arsitektur dan alur indeks memakai garis tegak lurus yang presisi di atas motif yang sama, sehingga ilustrasi dan skema terasa berasal dari meja yang sama.
3. **Emotion-to-Motion Spec — Napas Pelan di Atas Kertas.** Rasa yang dikejar adalah kesetiaan yang sunyi dan bantuan yang tidak berisik. Tinta masuk selama 3,6 detik dengan `cubic-bezier(0.4, 0, 0.2, 1)`. Pendaran lampu dan jendela bernapas selama 5,2 detik dan 6,8 detik dengan `cubic-bezier(0.37, 0, 0.63, 1)`. Kartu indeks melayang selama 5,6 detik dengan jeda negatif -0,8 detik dan -2,4 detik, pita penanda bergoyang selama 6,8 detik dari titik atas, paket diagram berjalan pada satu jam bersama 7,2 detik dengan jeda awal dan akhir yang sunyi, dan cincin kedatangan memakai `ease-out`. Semua anak yang ditransformasikan memakai `transform-box: fill-box` dan `transform-origin` yang dinyatakan jelas, selalu di dalam pembungkus `<g>` statis yang tidak membawa transform animasi.
4. **Voice Persona — Tanpa Kata Ganti di Depan.** Prosa dibuka tanpa subjek atau dengan `ia` dan `-nya` yang hemat, sesekali menyapa pembaca sebagai `kamu` hanya bila kalimatnya benar-benar menoleh. Nada bergerak dari melankolis yang hangat menuju keterangan teknis yang persis, lalu kembali pulang pada satu baris penutup yang pendek. Rasa tidak pernah mengalahkan tanggal cron, nomor SDK, atau nama berkas.

Palet diambil persis dari `app/src/main/java/app/cendekia/ui/theme/Theme.kt` dan setiap SVG hanya memakai lima warna berikut.

| Mode | Latar | Permukaan | Garis | Tinta | Aksen |
| --- | --- | --- | --- | --- | --- |
| Dark | `#12141F` | `#191C28` | `#5D6785` | `#E6E2D9` | `#7CD9C4` |
| Light | `#FDF8EC` | `#FFFBF2` | `#888070` | `#1B1F3B` | `#0B6A57` |

Token sekunder dark adalah `#CAC6BC` dan token sekunder light adalah `#49463C`. Keduanya boleh disebut dalam prosa teknis bila perlu, tetapi tidak masuk SVG karena batas lima warna lebih berharga daripada satu nuansa tambahan.

Metaliteratur yang menjadi jangkar repo berasal dari mekanik harfiah. Laci adalah SQLite WAL dan FTS5 yang hanya tinggal di perangkat. Rak yang tidak pernah mengosongkan diri adalah korpus `index-latest` yang bersifat akumulatif. Ingatan yang keras kepala adalah cache HTTP berjenjang tujuh hari, dua puluh empat jam, dan tiga puluh hari. Kunci di balik pintu adalah `settings_kv` di belakang Android Keystore yang tidak ikut diekspor. Pemutus yang menunggu lima menit sesudah tiga kegagalan adalah circuit breaker per host. Tukar atomik dengan pemeriksaan sha256 adalah dua keranjang yang bertukar isi hanya setelah keranjang baru dinyatakan utuh.

## Hukum Suara yang Tidak Bisa Ditawar

1. **Nol kata `aku` mandiri.** Pola periksanya adalah `\b(aku|akulah|akupun|diriku)\b` tanpa membedakan huruf besar kecil, di luar blok kode, kode sebaris, dan URL. Kata seperti `melakukan`, `waktu`, `akun`, dan `akurasi` tidak terhitung karena kata `aku` di dalamnya bukan kata yang berdiri sendiri. Kata `saya` dan `kami` juga dilarang dalam prosa sastra. Gantinya adalah kalimat tanpa subjek, ganti orang ketiga yang lembut, atau sapaan `kamu` yang jarang dan tulus.
2. **Nol titik dua dalam prosa.** Judul, kalimat, daftar, keterangan gambar, teks pelingatan, jawaban FAQ, baris penutup, dan semua teks di dalam SVG tidak memakai titik dua. Pengecualian hanya berlaku untuk hal yang dituntut sintaksis mesin, yaitu URL, blok dan kode sebaris, YAML, perintah shell, nama izin Android, serta aturan XML dan CSS di dalam SVG. Jam dalam prosa memakai titik, misalnya 03.17.
3. **Majas tumbuh dari mekanik repo.** Personifikasi, metafora, perumpamaan membumi, litotes, dan imaji indrawi hanya sah bila lahir dari laci SQLite, rak indeks, cache, kunci Keystore, lampu meja, atau tukar atomik. Uji tukar nama selalu dilakukan sebelum kalimat dipertahankan. Bila paragraf tetap benar sesudah nama repo diganti, paragraf itu wajib ditulis ulang.
4. **Daftar larangan selera.** Frasa teknis yang terlarang antara lain `yang mana`, `di mana` sebagai kata ganti relatif, `hal ini memungkinkan`, `secara keseluruhan`, `dengan demikian`, `merupakan sebuah solusi`, `bukan sekadar aplikasi`, `di era digital yang serba cepat`, `menghadirkan pengalaman tanpa batas`, dan roda kata Inggris seperti `seamless`, `robust`, `delve`, dan `tapestry`. Tanda pisah panjang tidak dipakai sebagai kebiasaan di setiap baris. Emoji dekoratif ditargetkan nol di README.
5. **Perlindungan daftar jaga.** Pass anti-slop tidak boleh meratakan majas yang asli, kehangatan yang tulus, jeda sunyi, atau ritme kalimat yang disengaja. Yang dibuang hanya klise dan kekakuan. Bila sebuah majas terasa dipaksakan saat dibaca keras, majas itu ditulis ulang dengan lebih pelan, bukan ditambah nyaring.

Contoh yang menjaga rasa Cendekia tetap pada tempatnya.

| Pola | Contoh |
| --- | --- |
| BOLEH | Ia membuka laci SQLite di perangkat dan menyodorkan kembali potongan yang sempat terlupa. |
| JANGAN | Fitur utama: pencarian federasi, pembaca PDF, dan ekspor sitasi dalam satu aplikasi. |
| BOLEH | Biar tidak semua hal harus diulang dari awal setiap kali layar menyala. |
| JANGAN | Aku membangun aplikasi ini agar kamu tidak perlu mengulang pencarian dari nol. |
| BOLEH | Satu endpoint yang diam tidak mengurangi rak yang sudah penuh. |
| JANGAN | Lebih lanjut, perlu dicatat bahwa indeks bersifat akumulatif sehingga ketahanan sistem meningkat secara signifikan. |

## Kapan Harus Memperbarui dan Kapan Melewati

| Perubahan di Repo | Tindakan | Alasan dan Batas |
| --- | --- | --- |
| Jumlah crate pada `Cargo.toml` atau provider pada `core/cendekia-sources/src/lib.rs` berubah | **MUST UPDATE** | Angka pada hero, tabel isi repo, dan node diagram wajib mengikuti sumbernya |
| Folder `core/` berubah atau jalur `nativeCall` berubah | **MUST UPDATE** | Diagram arsitektur dan kalimat cara kerja harus digambar ulang mengikuti kenyataan |
| Versi rilis atau nilai `VERSION` di inti Rust berubah | **MUST UPDATE** | `tools/ci/check_version.py` dan `app/build.gradle.kts` membaca kemunculan pertama pola `vX.Y.Z` pada README |
| Prasyarat build berubah pada Rust, Java, Gradle, Android SDK, NDK, atau target ABI | **MUST UPDATE** | Bagian bangun dari sumber wajib cocok dengan `app/build.gradle.kts` dan `.github/workflows/ci.yml` |
| Alur `.github/workflows/index.yml`, jumlah shard, atau isi `docs/KNOWN_LIMITS.md` berubah | **MUST UPDATE** | Diagram alur indeks dan kalimat hitungan harus tetap konservatif serta bisa dilacak |
| API publik, izin, konfigurasi, penyimpanan, jaringan, privasi, atau lisensi berubah | **MUST UPDATE** | Tabel spesifikasi, blok izin, dan catatan hukum wajib diperbarui dalam pull request yang sama |
| Fitur ditambah, dihapus, diganti nama, atau statusnya naik turun dalam `docs/FEATURES_MATRIX.md` | **MUST UPDATE** | Tabel kemampuan hanya boleh memuat status yang benar-benar tertulis |
| Refactor internal Kotlin atau Rust tanpa perubahan perilaku, kontrak, atau arsitektur | **SKIP** | README tidak disentuh untuk pekerjaan yang tidak terlihat oleh pengguna maupun pembaca repo |
| Perbaikan bug yang memulihkan perilaku yang sudah terdokumentasi | **SKIP** | Tetap SKIP kecuali perbaikan itu menutup keterbatasan yang pernah ditulis pada README |
| Pengujian saja, format, komentar, rename internal, atau tambalan dependensi tanpa syarat baru | **SKIP** | Tidak ada permukaan publik yang berubah sehingga tidak ada kalimat yang perlu diputar |

Pada ringkasan pull request, tuliskan keputusan dengan format `README: Updated (<bagian yang disentuh>)` atau `README: N/A (<alasan>)`. Format itu sengaja pendek agar agen berikutnya bisa men-scan riwayat tanpa menebak.

## Aturan Keras Repo Ini

1. **Folder aset tidak boleh dipakai untuk gambar dokumentasi.** `tools/ci/check_assets.py` memindai seluruh `README.md` dan `docs/*.md` untuk pola folder aset diikuti nama berkas, lalu mewajibkan berkas itu berada di `app/src/main/assets/`. Gambar dokumentasi hanya boleh tinggal di `.github/svg/` dengan rujukan relatif seperti `.github/svg/hero-dark.svg`.
2. **Kompatibilitas versi dijaga setiap saat.** Kemunculan pertama pola `v\d+\.\d+\.\d+` pada README harus sama persis dengan `VERSION` pada `core/cendekia-ffi/src/lib.rs` dan `core/cendekia-sources/src/http.rs`. Karena itu lencana rilis di dekat atas halaman membawa versi yang benar sebelum kemunculan versi lain mana pun.
3. **Setiap workflow baru membawa kunci nama yang stabil.** `tools/ci/check_workflows.py` menuntut blok `concurrency` dengan `github.ref` di dalam `group` pada setiap berkas workflow, termasuk `readme-guard.yml`.
4. **Media hanya SVG vektor murni.** Gambar masuk melalui `<picture>` dengan sumber `prefers-color-scheme: dark` dan `light` plus `<img>` cadangan. Tangkapan layar, mockup perangkat, GIF, MP4, video, dan fragmen mode lama dilarang tanpa kecuali.
5. **Fakta teknis tidak pernah dikarang.** Versi, izin, perintah, hitungan indeks, dan status fitur hanya boleh ditulis bila tertulis pada berkas repo, workflows, manifes, atau rilis yang dapat diperiksa. Bila manifest rilis tidak dapat diambil, README memakai angka konservatif dari `docs/KNOWN_LIMITS.md` dan menjelaskannya sebagai catatan berkas, bukan sebagai hasil pengukuran baru.

## Spesifikasi Teknis `.github/svg/*-{dark,light}.svg`

- XML mandiri yang valid dengan `xmlns`, `viewBox`, `width`, `height`, `role="img"`, `<title>`, dan `<desc>`. Teks pada judul dan deskripsi mengikuti hukum suara yang sama, yaitu tanpa kata `aku` mandiri dan tanpa titik dua prosa.
- Tepat satu blok `<style>` berisi CSS `@keyframes` saja. Dilarang `<script>`, atribut `on*`, `<foreignObject>`, SMIL `<animate*>` dan `<set>`, serta setiap rujukan eksternal berupa `@import`, `url()`, atau `href` menuju jaringan.
- Anak yang berubah bentuk memakai `transform-box: fill-box` dengan asal yang dinyatakan, dan selalu duduk di dalam `<g>` statis terpisah dari `<g>` beranimasi. Menggabungkan transform statis dan transform animasi pada elemen yang sama dilarang karena posisi akan hilang saat animasi menang.
- Kondisi dasar tanpa animasi adalah bingkai akhir yang utuh. Aturan `@media (prefers-reduced-motion: reduce)` wajib menghentikan animasi dan menyembunyikan elemen paket serta cincin bergerak, sehingga pembaca dengan gerak berkurang tetap menerima diagram yang lengkap.
- Batas node diagram adalah sembilan, konektor bersifat tegak lurus, acara cerita pada satu jam bersama tidak melebihi delapan paket, dan cerita yang sama tidak diulang dua kali dalam satu berkas. Bingkai statis wajib terbaca lengkap dengan semua paket disembunyikan.
- Ukuran berkas tidak boleh melebihi 80 KB dengan target 30 sampai 45 KB. Warna dibatasi lima per berkas dengan satu aksen utama, teks memakai tumpukan font sistem yang aman, dan kontras teks bertemu ambang WCAG 4.5 banding 1 pada latar dark maupun light.
