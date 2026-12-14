# F5 — UI Compose "TgLike" (permulaan)

Layar pertama produk dibuat ulang dari nol di Compose; tidak ada kode, aset, string, atau
ikon Telegram yang dipakai. Fondasi: AGP 9.5.3 (built-in Kotlin) + plugin Compose 2.4.21,
Compose BOM 2026.09.00, `activity-compose` 1.13.0, `lifecycle-viewmodel-compose` 2.11.0,
semua versi tetap.

## Isi

- `design/` — token (warna Day/Night dengan label sumber, tipografi, dimensi, gerak),
  `TgTopBar`, `TgSectionHeader`, `TgSettingsRow`, `TgBadge`, `TgFilterRow`, `TgAvatar`,
  `TgFileGlyph`, `TgSpaceRow`, `TgFileRow`, `TgDrawer`, `TgFab`, `TgMessageState`.
  Warna berasal dari `docs/design/TOKENS.md`, bukan karangan.
- `data/OfflineRepository` — satu-satunya jembatan ke Rust; `open()` dan `readOfflineCounts`.
- `platform/StoragePaths` — lokasi `noBackupFilesDir/core/offline.db`.
- `ui/HomeScreen` + `HomeViewModel` — state UDF; tidak ada aturan antrean di Kotlin.
- Rust `bridge.rs` mendapat `OfflineCounts` + `readOfflineCounts`; `Queue::counts()`
  menghitung `ready/running/done/needs_review/source_blocked/done_bytes` dalam dua kueri
  agregat. Tidak ada ID, judul, path, atau waktu yang menyeberang FFI.

## Batas yang disengaja

- Tombol impor memberi tahu fitur belum ada; tidak ada unggahan palsu.
- Ruang Telegram tidak ditampilkan karena sesi belum ada.
- Tangkapan layar hanya dari aplikasi ini (fixture sintetis) di emulator CI.

## Verifikasi

Dibuktikan hanya oleh CI (tidak ada toolchain Rust/Java di sandbox sesi ini):
kompilasi Rust + klien palsu, kompilasi Kotlin/Compose, `lint`, `apk-verify`, lalu smoke
emulator x86_64 + tangkapan layar. Status perangkat ARM64 tetap
**[BELUM DIVERIFIKASI DI PERANGKAT]**.
