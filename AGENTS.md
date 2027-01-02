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

## Evaluasi README Wajib Sebelum Tugas Selesai

- Sebelum mengakhiri tugas atau pull request apa pun, wajib mengevaluasi `.agents/skills/repo-readme/SKILL.md` dan memutuskan `MUST UPDATE` atau `SKIP` berdasarkan matriks pemicu di dalamnya.
- Bila pemicu menyala, perbarui `README.md` dan SVG terdampak dalam pull request yang sama, lalu tulis baris `README: Updated (<bagian>)` pada ringkasan PR. Bila sepi, tulis `README: N/A (<alasan>)` tanpa menyentuh README.
- Hukum suara pada skill bersifat mengikat untuk semua suntingan README berikutnya, yaitu gaya ngobrol ke teman berupa burst chat pendek-pendek seperti pemilik repo mengetik sendiri, dibuka sapaan langsung ala percakapan pemilik repo tanpa nada promosi perkenalan produk dan tanpa menceritakan ulang fitur aplikasi di prose dan tanpa membingkai fitur di judul, subjudul diagram, atau kepala tabel, dengan kata agak kasar khas Medan secukupnya sebagai seruan akrab asal bukan hinaan sungguhan apalagi rasis atau SARA, dan kata seperti bah atau bapakmu hanya dipakai bila konteks emosinya pas bukan tempelan tiap baris, tanpa titik penutup dan tanpa mengulang penjelasan yang sudah dibawa diagram, tabel, atau details, bukan paragraf penjelasan runtut yang formal pada prosa, dengan judul, sel tabel, teks alt, dan teks kalimat di SVG ikut ditulis ngobrol apa adanya selama anchor, tautan, perintah, dan fakta teknis tidak berubah, serta nol titik dua prosa di luar konteks sintaksis mesin. Makian kasar, rasisme, SARA, dan ujaran kebencian dilarang keras dalam gaya itu.
- `.github/workflows/readme-guard.yml` hanya menjadi penjaga keras untuk aset yang rusak, tautan yang putus, dan media terlarang. Peringatan suara dan pengingat sinkronisasi di dalamnya bersifat advisory dan tidak pernah menggantikan penilaian manusia atas matriks pemicu.
