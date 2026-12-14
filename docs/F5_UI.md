# F5 — UI Compose "TgLike" (permulaan)

Layar pertama produk dibuat ulang dari nol di Compose; tidak ada kode, aset, string, atau
ikon Telegram yang dipakai. Fondasi: AGP 9.5.3 (built-in Kotlin) + plugin Compose 2.4.21,
Compose BOM 2026.09.00, `activity-compose` 1.13.0, `lifecycle-viewmodel-compose` 2.11.0,
semua versi tetap.

## Isi

- `:core-designsystem` (`android/core-designsystem/.../design/`) — token (warna Day/Night dengan label sumber, tipografi, dimensi, gerak),
  `TgTopBar`, `TgSectionHeader`, `TgSettingsRow`, `TgBadge`, `TgFilterRow`, `TgAvatar`,
  `TgFileGlyph`, `TgSpaceRow`, `TgFileRow`, `TgDrawer`, `TgFab`, `TgMessageState`.
  Warna berasal dari `docs/design/TOKENS.md`, bukan karangan. Modul ini dipakai `:app`
  lewat `implementation(project(":core-designsystem"))`; PR #27 di `main` sudah
  menyediakan modul yang sama, jadi seluruh design system sesi ini dipindahkan ke sana
  (satu paket `app.tgcloud.drive.design`, tanpa duplikat kelas) dan `ThemeTest` ikut serta
  sebagai `:core-designsystem:testDebugUnitTest`.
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

## Tes unit JVM

`android/app/src/test/kotlin/` (JUnit 4, `:app:testDebugUnitTest`) dan
`android/core-designsystem/src/test/kotlin/` (`:core-designsystem:testDebugUnitTest`),
keduanya sudah ada di CI, berisi 14+4 tes tanpa runtime Android, ViewModel, atau
dispatcher:

- `ui/HomeStateTest.kt` — `storageStateFor()` (fungsi murni baru di `HomeViewModel.kt`)
  untuk `Ready`/`Unavailable`/`UnsupportedSchema`, state awal `Opening`, `noCounts()`,
  `formatBytes()` (B/KB/MB/GB/TB), indeks chip `TRANSFERS_TAB`, dan item drawer yang
  fiturnya belum ada harus tetap `enabled = false`. Label subjudul yang diuji sama dengan
  yang di-assert smoke emulator.
- `core-designsystem/.../ThemeTest.kt` — warna Day/Night terukur, `TgAccent` hanya mengganti
  `accent`/`badge`, dan `avatarColor()` deterministik.

`storageStateFor()`/`subtitleFor()`/`formatBytes()`/`noCounts()` sekarang `public` (bukan
`internal`) supaya tes tidak bergantung pada friend-module Kotlin di AGP 9.

## Verifikasi

Dibuktikan hanya oleh CI (tidak ada toolchain Rust/Java di sandbox sesi ini):
kompilasi Rust + klien palsu, kompilasi Kotlin/Compose, tes unit JVM, `lint`,
`apk-verify`, lalu smoke emulator x86_64 + tangkapan layar. Tes unit JVM lulus di CI run
`49294178500`; smoke emulator `49294178063` dan ARM64 host `49294178183` juga **success**
pada commit yang sama (`b5da8e0`). Status perangkat ARM64 tetap
**[BELUM DIVERIFIKASI DI PERANGKAT]**.
