# Cakupan awal referensi

[TERVERIFIKASI-KODE] Pada 2026-12-13, enam commit berikut dapat diambil dangkal dari GitHub. Kolom bahasa menunjukkan ekstensi sumber dominan dalam pohon Git, bukan LOC atau hasil build. File lisensi ditinjau langsung pada pin yang sama; lihat [catatan lisensi](../LICENSE-NOTES.md).

| Referensi dan SHA | Pohon / bahasa yang terlihat | Kedalaman |
|---|---|---|
| [tgdrive/teldrive](https://github.com/tgdrive/teldrive/tree/49b58a66829fd987433ce75fb72fa471612b8278) | `cmd/`, `internal/`, `db/`, `ui/`, `go.mod`; Go/TypeScript | Pohon; tidak ada LICENSE produk pada pohon yang dipin |
| [Mahmud0808/TeleDrive](https://github.com/Mahmud0808/TeleDrive/tree/ad345cb46954c7a4befa7f3f29ccbd461e258b8e) | `android/`, `desktop/`, `shared/`, `ui/`, `gradle/libs.versions.toml`; Kotlin | Pohon dan `LICENSE` |
| [daveragos/telegrive](https://github.com/daveragos/telegrive/tree/ff6e448425e2beddd60833458963ae0be01b7d6c) | `lib/`, `test/`, `integration_test/`, `pubspec.yaml`; Dart | Pohon dan `LICENSE` |
| [AKS-Labs/CloudGallery](https://github.com/AKS-Labs/CloudGallery/tree/9a55b2f5f253420cbd09f581263020f88bd1e24c) | `app/`, `gradle/libs.versions.toml`; Kotlin | Pohon dan kedua file lisensi |
| [caamer20/Telegram-Drive](https://github.com/caamer20/Telegram-Drive/tree/e73f676f09a9e8ad6c406050ecdedb63770557d5) | `app/src-tauri/Cargo.toml`, `cli/Cargo.toml`, `Docs/`; Rust/TypeScript | Pohon dan `LICENSE`; tidak menjalankan skrip atau membaca file vendor sebagai pedoman |
| [DrKLO/Telegram](https://github.com/DrKLO/Telegram/tree/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7) | `TMessagesProj/`, `TMessagesProj_App/`, `build.gradle`; Java/C++ | Pohon dan `LICENSE`; referensi desain saja |

Belum diverifikasi: jalur kode kritis, isu/PR tiap referensi, dependensi dan LOC CI, token/motion UI, serta hipotesis README. Workflow inventaris manual mengeluarkan metadata pohon, hits TODO/FIXME, LOC fisik (termasuk komentar/vendor untuk ekstensi yang dihitung), dan hash file lisensi, bukan sumber. Status dispatch/artefak ada di `../STATUS.md`.

[HASIL-CI] [Run 49072173756](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49072173756), `c835aee22d541fc44b5917ce5edb16cac5ece755`, **success**, artefak `reference-inventory` terdaftar. File artefak belum dapat diunduh dari sandbox; hasil per referensi belum diperiksa di artefak.
