# Unduh dan pasang bootstrap

1. Buka [run CI 49072519081](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49072519081) dan ambil artefak `tg-cloud-arm64-v8a-debug` sebelum retensi habis. Ekstrak `app-debug.apk`. SHA-256 APK tercetak di langkah verifier pada run; cocokkan dengan `sha256sum app-debug.apk` bila log dapat diakses.
2. Gunakan perangkat Android API 26+ dengan OS arm64. Untuk latihan sideload, izinkan sumber instalasi tersebut sementara, atau gunakan `adb install app-debug.apk` pada perangkat uji tepercaya. Jangan hapus instalasi yang memiliki data tanpa persetujuan/pencadangan hanya untuk melewati benturan tanda tangan.
3. Buka TG Cloud: seharusnya hanya ada pemberitahuan bahwa build ini tidak mengakses akun atau penyimpanan. **Debug — tidak untuk pembaruan rilis.** Belum ada aset GitHub Release.
