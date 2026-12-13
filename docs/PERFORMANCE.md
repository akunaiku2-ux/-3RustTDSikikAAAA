# Ukuran bootstrap, bukan MVP

[HASIL-CI] [Run 49072519081](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49072519081), SHA `7c52b90f51c67cec5785cdeae04dac4fd3b7118f`, **success**, `tg-cloud-arm64-v8a-debug`: APK 1.345.561 byte; `lib/arm64-v8a/libtg_core.so` dalam APK 456.744 byte. Job Android tercatat 1m40s termasuk lint, verifikasi, dan unggah; bukan durasi kompilasi murni.

[BELUM DIVERIFIKASI DI PERANGKAT] RAM, baterai, cold start, jank, dan perilaku transfer. Belum ada rasio LOC aplikasi yang representatif; crate Rust hanya skeleton.

[HASIL-CI] Irisan F3 [49078307158](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49078307158), `9c7c284`: APK debug **1.356.321 byte**, `libtg_core.so` **467.504 byte**; artefak `16661810300`. API inti belum dipanggil dari Kotlin, sehingga ukuran ini tidak mewakili semua code path yang akan ditautkan saat FFI aktif.
