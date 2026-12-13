# Penandatanganan APK (untuk F9)

Buat kunci sekali pada mesin tepercaya. Gunakan kata sandi kuat dan simpan salinan kunci serta kata sandinya di lokasi terpisah, terenkripsi dan offline. Jangan pakai ulang debug keystore. Kehilangan kunci rilis dapat membuat APK baru tidak bisa dipasang sebagai pembaruan.

```sh
keytool -genkeypair -keystore tg-cloud-release.p12 -storetype PKCS12 \
  -alias tg-cloud-release -keyalg RSA -keysize 4096 -validity 10000
base64 < tg-cloud-release.p12 | tr -d '\n' > tg-cloud-release.p12.b64
```

Simpan langsung di GitHub Actions Environment rilis, bukan chat, file Git, issue, atau terminal CI:

| Nama | Isi |
|---|---|
| `ANDROID_KEYSTORE_B64` | Base64 dari keystore (base64 bukan enkripsi). |
| `ANDROID_KEYSTORE_PASSWORD` | Kata sandi keystore. |
| `ANDROID_KEY_ALIAS` | Alias entri, misalnya `tg-cloud-release`. |
| `ANDROID_KEY_PASSWORD` | Kata sandi entri. Untuk PKCS#12 yang dibuat dengan `keytool`, biasanya sama dengan kata sandi keystore. |

Hapus berkas `.b64` sementara dengan aman. CI bootstrap belum membaca secret ini dan belum mempunyai workflow rilis. Saat workflow rilis tersedia, aset yang memakai kunci sementara harus berlabel **TIDAK UNTUK PEMBARUAN**; jangan menjadikannya pengganti signing rilis.
