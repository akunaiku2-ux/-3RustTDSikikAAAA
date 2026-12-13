# Unduh dan pasang build offline F4

1. Buka [run CI 49088188692](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49088188692) untuk revisi `e0ee5cb`. Unduh artefak `tg-cloud-arm64-v8a-debug` sebelum retensi habis, lalu ekstrak `app-debug.apk`. SHA-256 APK tercetak pada langkah verifikasi di run tersebut.
2. Gunakan perangkat uji Android API 26+ dengan OS arm64. Izinkan sumber instalasi tersebut sementara, atau gunakan `adb install app-debug.apk` pada perangkat uji tepercaya. Jangan hapus instalasi yang memiliki data tanpa persetujuan dan pencadangan hanya untuk mengatasi perbedaan tanda tangan.
3. Buka TG Cloud dengan jaringan nonaktif. Hasil yang diharapkan adalah **Penyimpanan lokal siap**, tanpa login. Ikuti [prosedur uji F4](F4_ANDROID.md) untuk uji pembukaan ulang. Paket ARM64 lolos CI, tetapi startup ARM64 belum dikonfirmasi. Startup dan pembukaan ulang lulus pada build x86_64 terpisah di emulator API 35.

**APK debug — tidak untuk pembaruan rilis.** Belum ada aset GitHub Release. Build ini tidak mengakses Telegram atau mentransfer file.
