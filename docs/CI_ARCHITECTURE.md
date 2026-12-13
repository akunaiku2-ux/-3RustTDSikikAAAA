# CI bootstrap

`verify` memeriksa fmt/clippy/tes/build workspace host dengan lockfile tanpa dependensi eksternal. Perubahan input build (Rust, Android, skrip dan workflow) atau dispatch manual menjalankan `android-debug` setelah `verify`, lalu `report` merangkum hasil. `android-debug` membuat `.so` arm64 via NDK, membangun APK debug, menjalankan lint/tes Gradle, dan memeriksa ABI, arsitektur ELF, penyelarasan segmen/ZIP 16 KiB, tanda tangan dan anggaran sebelum mengunggah APK. Job laporan tidak memiliki akses secret dan tidak mengopi log mentah.

Belum tersedia: cache dependensi, verifikasi metadata Gradle, supply-chain/fuzz, scanner artefak, build rilis dan attestasi. Jangan gunakan workflow bootstrap sebagai pengganti gerbang rilis.
