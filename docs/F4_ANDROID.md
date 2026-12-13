# F4 — integrasi Android offline

[#8](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/issues/8), [draft PR #9](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/pull/9).

Android meminta Rust menyiapkan SQLite privat pada startup melalui binding suspend UniFFI, dijalankan melalui `Dispatchers.IO`. Hasil bertipe `READY`/`UNAVAILABLE` ditampilkan dengan string lokal. Tidak ada izin Internet, sesi Telegram, file pengguna, atau transfer dari layar ini. Scope Activity dibatalkan saat dihancurkan; operasi SQLite sinkron yang sudah berjalan dapat selesai di background, bukan dibatalkan secara pramula.

`ci/build-android-debug.sh` membangun library Android arm64 dan menghasilkan binding Kotlin dari metadata ELF memakai `cargo --locked`. JNA AAR dan compiler bundle yang menyediakan runtime coroutine disiapkan lewat SHA-256 yang sama dengan probe F2. Artefak dependency tidak masuk Git. Lock UniFFI dibentuk di [49080971322](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49080971322) (`f4-Cargo-lock-bootstrap`, `16662212097`); SHA256 lock dicocokkan sebelum digunakan. Aplikasi dan R8 runtime harus diuji tersendiri di Android, bukan disimpulkan dari probe.

## Uji instalasi yang siap dilakukan setelah CI hijau

1. Unduh `app-debug.apk` dari artefak CI arm64 pada revisi yang tercatat. Debug, **TIDAK UNTUK PEMBARUAN**. Jangan gunakan untuk menggantikan instalasi dengan kunci berbeda atau menghapus data tanpa persetujuan.
2. Pada ponsel arm64 API 26+, pasang dan buka dengan jaringan nonaktif. Verifikasi status **Penyimpanan lokal siap**, putar layar/keluar-masuk, dan buka kembali. Status gagal harus tetap di layar tanpa meminta login.
3. Catat SHA build, API/ABI perangkat, status layar pertama dan hasil reopen. Jangan sertakan isi database, data pengguna atau kredensial. Login/upload nyata belum menjadi bagian dari APK ini.

**[BELUM DIVERIFIKASI DI PERANGKAT]**. Tidak ada aset GitHub Release atau klaim MVP.
