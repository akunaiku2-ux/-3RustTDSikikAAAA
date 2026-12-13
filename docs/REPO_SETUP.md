# Pengaturan oleh pemilik

1. Pastikan GitHub Actions aktif dan mengizinkan Action resmi GitHub yang dipin di workflow. Bila push workflow ditolak karena izin `workflows`, beri akses yang sesuai lewat pengaturan integrasi Arena/GitHub atau tinjau dan terbitkan workflow sendiri pada cabang sesi. Jangan kirim token.
2. Aktifkan secret scanning, push protection, Dependabot, CodeQL jika tersedia, dan pelaporan kerentanan privat. Jangan kirim isi temuan rahasia ke issue publik.
3. Lindungi `main`: PR wajib dan review CODEOWNERS untuk perubahan workflow, tahan force-push. Setelah workflow pertama tersedia, wajibkan `verify`; wajibkan `android-debug` dan `report`, dengan verifikasi APK sebagai langkah dalam `android-debug` dan skip untuk perubahan yang tidak relevan. Periksa review CODEOWNERS benar-benar berlaku.
4. [Siapkan signing release](SIGNING_SETUP.md) menjelang F9. Untuk bootstrap tidak perlu signing secret atau akun Telegram. Unduh APK hanya dari artefak run CI yang sesuai; APK debug tidak cocok sebagai jalur pembaruan rilis.
