# CI bootstrap

`verify` memeriksa fmt/clippy/tes/build workspace host dengan lockfile tanpa dependensi eksternal. Perubahan input build (Rust, Android, skrip dan workflow) atau dispatch manual menjalankan `android-debug` setelah `verify`, lalu `report` merangkum hasil. `android-debug` membuat `.so` arm64 via NDK, membangun APK debug, menjalankan lint/tes Gradle, dan memeriksa ABI, arsitektur ELF, penyelarasan segmen/ZIP 16 KiB, tanda tangan dan anggaran sebelum mengunggah APK. Job laporan tidak memiliki akses secret dan tidak mengopi log mentah.

Belum tersedia: cache dependensi, verifikasi metadata Gradle, supply-chain/fuzz, scanner artefak, build rilis dan attestasi. Jangan gunakan workflow bootstrap sebagai pengganti gerbang rilis.

F2 menambah workflow terisolasi: native TDLib/Rust DB dan transport, matriks loopback, kebijakan offline/torrent, serta UniFFI/JNA dan paket R8 fixture. Probe memakai synthetic-only, lingkungan tanpa secret, dan lock/artifact laporan terpisah. Paket fixture R8 hanya untuk pemeriksaan build/ABI (tidak diunggah sebagai APK), bukan jalur rilis. Perubahan spike tidak memerlukan rebuild Android aplikasi pada push; PR masih menghitung diff kumulatif terhadap `main`.
