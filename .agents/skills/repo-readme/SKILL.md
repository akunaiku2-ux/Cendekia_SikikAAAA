---
name: repo-readme
description: Maintain Cendekia's README.md and paired .github/svg/*-{dark,light}.svg assets whenever architecture, provider count, build prerequisites, release version, or docs change.
---

# Cendekia README & Vector Asset Skill

Gunakan skill ini saat mengubah atau meninjau `README.md` maupun aset vektor di `.github/svg/`.

## Kapan Harus Memperbarui (`MUST UPDATE`) vs Lewati (`SKIP`)

| Perubahan di Repo | Tindakan | Alasan & Batas |
|---|---|---|
| Menambah/menghapus crate di `Cargo.toml` atau provider di `core/cendekia-sources/src/lib.rs` | **MUST UPDATE** | Perbarui jumlah crate/provider di `README.md` dan `arch-{dark,light}.svg` / `hero-{dark,light}.svg`. |
| Mengubah versi rilis (`VERSION` di `cendekia-ffi` / `cendekia-sources`) atau tag rilis baru | **MUST UPDATE** | `tools/ci/check_version.py` dan `app/build.gradle.kts` membaca pola `vX.Y.Z` pertama di `README.md`. |
| Mengubah prasyarat build (`Rust`, `SDK`, `NDK`, `Java`, `Gradle`, target ABI) atau jalur `nativeCall` | **MUST UPDATE** | Perintah di bagian **Bangun dari sumber** dan node diagram harus cocok dengan `ci.yml` dan `app/build.gradle.kts`. |
| Mengubah alur `index.yml`, jumlah shard/catatan di `index-latest`, atau status `KNOWN_LIMITS.md` / `PRIVACY.md` | **MUST UPDATE** | Bagian **Indeks skripsi statis (F56)** dan alert keterbatasan harus tetap akurat. |
| Refactor internal Kotlin/Rust tanpa perubahan kontrak, dependensi minor, atau perbaikan bug tertutup | **SKIP** | Jangan mengedit `README.md` atau `.github/svg/` jika tidak ada permukaan publik, arsitektur, atau perintah yang berubah. |

## Aturan Keras Repo Ini

1. **Jangan memakai substring path `assets/` di `README.md`** untuk gambar dokumentasi: `tools/ci/check_assets.py` memindai seluruh `assets/<nama>` di `README.md` dan `docs/*.md` lalu mewajibkan file itu berada di `app/src/main/assets/`. Simpan gambar dokumentasi hanya di `.github/svg/`.
2. **Jaga kompatibilitas `tools/ci/check_version.py`**: kemunculan pertama `v\d+\.\d+\.\d+` di `README.md` harus sama persis dengan `VERSION` di `core/cendekia-ffi/src/lib.rs` dan `core/cendekia-sources/src/http.rs`.
3. **Bahasa & Anti-Slop**: tulis `README.md` dalam Bahasa Indonesia teknis yang langsung, aktif, dan terverifikasi. Hindari em-dash, emoji dekoratif, dan kata penggelembung (`inovatif`, `komprehensif`, `holistik`, `seamless`, `robust`, `merupakan` bila bisa langsung).
4. **Media**: hanya SVG vektor murni via `<picture>` (`prefers-color-scheme: dark` / `light`). Dilarang menambahkan screenshot, mockup perangkat, GIF, MP4, atau fragmen `#gh-dark-mode-only` / `#gh-light-mode-only`.

## Spesifikasi Teknis `.github/svg/*-{dark,light}.svg`

- **Token warna dari `app/src/main/java/app/cendekia/ui/theme/Theme.kt`**:
  - Dark (`*-dark.svg`): latar `#12141F`, permukaan `#191C28`, border `#5D6785`, teks `#E6E2D9`, sekunder `#B8B4AA`, aksen `#7CD9C4` (tint `#1D3837`).
  - Light (`*-light.svg`): latar `#FDF8EC`, permukaan `#FFFBF2`, border `#888070`, teks `#1B1F3B`, sekunder `#49463C`, aksen `#0B6A57` (tint `#DCF2EB`).
- **Kendala teknis wajib**:
  - XML standalone valid dengan `viewBox`, `width`, `height`, `role="img"`, `<title>`, `<desc>`, dan tepat satu `<style>`.
  - Animasi hanya memakai CSS `@keyframes` dan wajib menyertakan `@media (prefers-reduced-motion: reduce)` yang menghentikan animasi serta menyembunyikan elemen paket/cincin bergerak.
  - Dilarang `<script>`, handler `on*=`, `<foreignObject>`, SMIL (`<animate>`/`<set>`), atau URL eksternal selain namespace SVG (`http://www.w3.org/2000/svg`).
  - Ukuran <= 80 KB (target <= 25 KB), <= 9 node per diagram, font minimal `10.5px`, kontras teks >= 4.5:1 dan grafis >= 3:1.
