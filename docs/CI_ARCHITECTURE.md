# CI bootstrap

`verify` memeriksa fmt/clippy/tes/build workspace host dengan lockfile. Perubahan input build (Rust, Android, skrip dan workflow) atau dispatch manual menjalankan `android-debug` setelah `verify`, lalu `report` merangkum hasil. `android-debug` membuat `.so` arm64 via NDK, membangun APK debug, menjalankan lint/tes Gradle, dan memeriksa ABI, arsitektur ELF, penyelarasan segmen/ZIP 16 KiB, tanda tangan dan anggaran sebelum mengunggah APK. Job laporan tidak memiliki akses secret dan tidak mengopi log mentah.

Belum tersedia: verifikasi metadata Gradle, supply-chain/fuzz, scanner artefak, build rilis dan attestasi. Jangan gunakan workflow bootstrap sebagai pengganti gerbang rilis.

F2 menambah workflow terisolasi: native TDLib/Rust DB dan transport, matriks loopback, kebijakan offline/torrent, serta UniFFI/JNA dan paket R8 fixture. Probe memakai synthetic-only, lingkungan tanpa secret, dan lock/artifact laporan terpisah. Paket fixture R8 hanya untuk pemeriksaan build/ABI (tidak diunggah sebagai APK), bukan jalur rilis. Perubahan spike tidak memerlukan rebuild Android aplikasi pada push; PR masih menghitung diff kumulatif terhadap `main`.

## Pemicu dan cache

- Push otomatis hanya pada `main`. CI utama, Linux ARM64, smoke Android, dan inventaris juga berjalan pada PR ke `main`; workflow khusus mempertahankan filter path. Push ke cabang PR tidak memulai salinan push. CI utama selalu menjalankan verifikasi Rust pada PR, tetapi hanya memaketkan APK jika diff PR menyentuh input build (atau basis diff tidak tersedia). Di `main`, filter path mengecualikan push yang tidak menyentuh input build, sehingga push dokumentasi tidak dapat membatalkan build APK yang sedang berjalan. Setiap push `main` yang lolos filter menjalankan kedua job. Semua workflow bisa dijalankan manual; run lama pada workflow/ref yang sama dibatalkan saat digantikan.
- Probe historis F2 tetap tersedia secara manual dan otomatis pada push `main` yang mengubah input spike terkait. Perubahan workflow saja tidak otomatis membangun ulang TDLib/libtorrent dan seluruh matriks spike.
- Job Cargo memakai `Swatinem/rust-cache` v2 dengan pemisahan target host/cross-build dan workspace probe. Job Gradle memakai `gradle/actions/setup-gradle` v4 menggantikan cache manual; skrip tetap memeriksa SHA-256 distribusi Gradle. Cache hanya ditulis dari push `main`; PR dan dispatch manual bersifat baca-saja. Cold build masih memerlukan repositori eksternal.
- Jalur APK produk tetap debug, termasuk pada PR. `minifiedSmoke` hanya fixture debug R8 untuk menguji binding JNA di emulator, bukan build rilis. Tidak ada signing, push tag, atau publikasi release yang diaktifkan.

### Penjadwalan probe F2

`F2 offline probes` membangun matriks Rust; `F2 TDLib native probe` membangun TDLib secara terpisah. Push `main` yang hanya mengubah probe Rust tidak menjadwalkan atau membatalkan build TDLib. Push yang hanya mengubah input TDLib tidak menjalankan matriks Rust. Perubahan `measure-elf.sh` menjadwalkan keduanya karena skrip metrik dipakai bersama. Untuk menjalankan ulang kedua jenis probe secara manual, dispatch masing-masing workflow. Nama artefak tetap sama.

Probe `F2 offline policy and torrent` hanya menjalankan Rust; `F2 libtorrent native probe` menangani C++/CMake. Keduanya hanya berbagi filter untuk `measure-elf.sh`. Probe Rust juga mengikuti versi toolchain Rust; probe platform/FFI mengikuti konfigurasi Gradle dan alat diagnostik bersama. Berkas khusus inventaris atau emulator F4 tidak memicu pemaketan APK ARM64 di CI utama.
