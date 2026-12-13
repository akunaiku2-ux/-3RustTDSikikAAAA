# Latihan pemulihan enkripsi — belum dijalankan

1. Dengan build yang sudah memiliki vault dan profil uji, buat data sintetis dan catat hash asal. Simpan material recovery di media pengguna yang disetujui; jangan pindah ke log, Git, layanan eksternal, atau tiket.
2. Buat backup ciphertext dan periksa bahwa tidak ada thumbnail/data plaintext pada penyimpanan aplikasi persisten. Buka salinan backup di profil uji terpisah yang tidak memiliki key Keystore asal, bukan dengan menghapus key/data aktif pengguna.
3. Pastikan recovery yang benar membuka hanya objek yang dituju dan hash hasil cocok. Recovery salah, backup korup/terpotong, versi tidak didukung dan key invalid semua harus gagal tertutup tanpa mengubah backup asli atau menulis plaintext sementara.
4. Ulangi dengan pembatalan di tengah operasi; periksa direktori staging/preview. Laporan hanya berisi SHA build, API Android, jenis slot, hasil/durasi dan hash fixture; jangan menuliskan material recovery atau passphrase.

Tanpa material recovery yang valid, aplikasi tidak menjanjikan dapat memulihkan file. Latihan ini bukan audit kriptografi.
