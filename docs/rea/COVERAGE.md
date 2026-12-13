# Cakupan referensi F1

[TERVERIFIKASI-KODE] Pada 2026-12-13, enam commit berikut dapat diambil dangkal dari GitHub. Kolom bahasa menunjukkan ekstensi sumber dominan dalam pohon Git, bukan LOC atau hasil build. File lisensi ditinjau langsung pada pin yang sama; lihat [catatan lisensi](../LICENSE-NOTES.md).

| Referensi dan SHA | Pohon / bahasa yang terlihat | Kedalaman |
|---|---|---|
| [tgdrive/teldrive](https://github.com/tgdrive/teldrive/tree/49b58a66829fd987433ce75fb72fa471612b8278) | `cmd/`, `internal/`, `db/`, `ui/`, `go.mod`; Go/TypeScript | Pohon; tidak ada LICENSE produk pada pohon yang dipin |
| [Mahmud0808/TeleDrive](https://github.com/Mahmud0808/TeleDrive/tree/ad345cb46954c7a4befa7f3f29ccbd461e258b8e) | `android/`, `desktop/`, `shared/`, `ui/`, `gradle/libs.versions.toml`; Kotlin | Pohon dan `LICENSE` |
| [daveragos/telegrive](https://github.com/daveragos/telegrive/tree/ff6e448425e2beddd60833458963ae0be01b7d6c) | `lib/`, `test/`, `integration_test/`, `pubspec.yaml`; Dart | Pohon dan `LICENSE` |
| [AKS-Labs/CloudGallery](https://github.com/AKS-Labs/CloudGallery/tree/9a55b2f5f253420cbd09f581263020f88bd1e24c) | `app/`, `gradle/libs.versions.toml`; Kotlin | Pohon dan kedua file lisensi |
| [caamer20/Telegram-Drive](https://github.com/caamer20/Telegram-Drive/tree/e73f676f09a9e8ad6c406050ecdedb63770557d5) | `app/src-tauri/Cargo.toml`, `cli/Cargo.toml`, `Docs/`; Rust/TypeScript | Pohon dan `LICENSE`; tidak menjalankan skrip atau membaca file vendor sebagai pedoman |
| [DrKLO/Telegram](https://github.com/DrKLO/Telegram/tree/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7) | `TMessagesProj/`, `TMessagesProj_App/`, `build.gradle`; Java/C++ | Pohon dan `LICENSE`; referensi desain saja |

**Kedalaman pembacaan F1.** Lisensi dibaca langsung; modul kritis dilacak melalui jalur kode terpilih (bukan semua cabang atau semua tes). Per repo, sampel satu issue dan satu PR dibaca sebagai laporan eksternal. Ringkasan dan bukti: [Teldrive](teldrive.md), [TeleDrive](teledrive.md), [telegrive](telegrive.md), [CloudGallery](cloudgallery.md), [Telegram-Drive](telegram-drive.md). Telegram Android: hanya ukuran/warna/gerak dari path desain yang dicatat; tidak menyalin kode atau aset. Tidak ada proyek rujukan yang dibangun atau dijalankan.

**Celah terbuka:** kode native Android Telegram-Drive tidak tersedia pada pin; lisensi Teldrive tidak diketahui; perilaku jaringan/perangkat, ukuran/laju Telegram aktual, keamanan kripto independen dan parity belum diuji. Detail peripheral (seluruh aturan penamaan, semua error/migrasi DC, rclone dan seluruh histori issue/PR) tidak diaudit. Dasar keputusan dan batas adopsi di [SYNTHESIS](SYNTHESIS.md).

[HASIL-CI] [Run 49072173756](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49072173756), `c835aee22d541fc44b5917ce5edb16cac5ece755`, **success**, artefak `reference-inventory` terdaftar. File artefak belum dapat diunduh dari sandbox; hasil per referensi belum diperiksa di artefak.

### Inventaris terukur

[HASIL-CI] [Run 49073381327](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49073381327), SHA `8df4d8489a5ee2d4143e18895adbd41b2d152abd`, **success**, artefak `reference-inventory`. Enam hasil terbaca dari [anotasi job](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49073381327/job/150951819034); ini **baris fisik**, termasuk komentar, vendor/generate pada ekstensi yang disapu, bukan SLOC atau perbandingan performa.

| Repo | Baris fisik ekstensi utama | TODO / FIXME dalam ekstensi yang dihitung |
|---|---|---|
| Teldrive | Go 157.859; TS/TSX 41.620; SQL 3.556 | 0 / 0 |
| TeleDrive | Kotlin 76.891; KTS 872 | 0 / 0 |
| telegrive | Dart 133.856; Kotlin 2.831; C++ 471 | 0 / 0 |
| CloudGallery | Kotlin 20.230; KTS 223 | 0 / 0 |
| Telegram-Drive | Rust 110.288; TS/TSX 42.838 | 5 / 0 |
| Telegram Android | Java 1.729.457; C/C++/header 170.998; Kotlin 4.659 | 199 / 2 |
