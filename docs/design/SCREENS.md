# Struktur layar (rancangan, bukan implementasi)

Pola umum: loading menjaga kerangka, kosong menawarkan aksi yang relevan, error mempertahankan konteks dan menampilkan retry bila aman. Deep link kembali ke ruang asal; long-press juga punya aksi aksesibel. Nama, ikon dan string orisinal. Details teknis tetap di Rust.

| Layar | Isi / pola interaksi |
|---|---|
| Masuk dan akun | Disclaimer tidak resmi; masukan api_id milik sendiri, nomor → kode → 2FA; tampilkan kegagalan tanpa kredensial; kembali membatalkan permintaan, bukan mengulang otomatis. |
| Ruang + drawer | Bilah judul/cari, filter mendatar, baris ruang dengan ikon/ukuran/aktivitas, badge transfer; drawer profil tersamarkan dan menu akun/ruang/transfer/pengaturan. FAB untuk impor. |
| Folder + detail | Tab media/berkas/audio/tautan; grid atau baris. Long-press memilih, bilah konteks dan batal; rincian status cache, checksum, enkripsi; hasil pencarian kembali tanpa kehilangan scroll. |
| Unggah / share-sheet | Sheet galeri/berkas/folder/tautan/kamera yang didukung; pilih tujuan dan ringkasan sebelum enqueue; tolak input yang tidak didukung secara eksplisit. |
| Transfer | Sedang berjalan/selesai; progress, tunggu jaringan, vault, cooldown, jeda/lanjut dan status gagal. Akses alasan detail tanpa kredensial. |
| Pengaturan + cache | Bagian akun/data/pemberitahuan/privasi/tampilan/bahasa/tentang. Grafik kapasitas hanya data terukur; pembersihan lewat dialog seleksi kategori. |
| Pemutar | Layar penuh, ketuk tampil/sembunyikan kontrol; double-tap untuk seek, swipe turun untuk tutup bila tidak mengganggu TalkBack; sumber eksternal melalui aksi eksplisit. |
| Ruang/channel, bot, indeks | Daftar izin/kesehatan; revoke, rekonfigurasi dan rebuild lewat dialog konfirmasi; jangan menyarankan bypass cooldown. |
| Backup, Sinkron Folder | Mapping, kondisi jaringan/daya, preview dan riwayat; konflik memberi pilihan dan perubahan destruktif tidak otomatis saat sumber parsial. |
| Vault, Torrent/Link | Status kunci/recovery dan konfirmasi impor; daftar pilihan dan kuota untuk tautan/magnet. Fitur tidak aktif tidak disajikan sebagai siap. |

RTL, landscape, skala font, semantics, fokus, paging, target sentuh ≥48 dp dan TalkBack diverifikasi per layar saat implementasi. Hindari navigasi yang bergantung hanya pada gestur.
