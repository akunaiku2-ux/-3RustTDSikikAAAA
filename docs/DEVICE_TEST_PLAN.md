# Rencana uji Android — belum pernah dieksekusi

Status semua baris: **[BELUM DIVERIFIKASI DI PERANGKAT]**. APK offline F4 dapat menguji startup UniFFI/JNA dan pembuatan SQLite privat, tetapi belum dapat menguji transfer/stream. Startup dan pembukaan ulang lulus pada emulator API 35 x86_64 untuk varian debug biasa dan varian uji R8 bertanda tangan debug (lihat [laporan F4](F4_ANDROID.md)); Startup dan pembukaan ulang juga lulus pada varian debug API 26 x86_64; ini bukan bukti release, perangkat fisik, atau runtime ARM64. Gunakan build debug yang punya fitur terkait dan data sintetis. Uji Telegram nyata hanya setelah pembatasan [COMPLIANCE](COMPLIANCE.md) selesai dan melalui jalur yang disetujui. Jangan lampirkan nomor, kode login, API hash, token loopback, payload, konfigurasi proxy, atau tangkapan pribadi.

| Tahap | Pemeriksaan | Bukti yang dicatat |
|---|---|---|
| Platform minimum | ARM64 API 26 dan target modern; instal, cold start, kembali dari rotasi/background, skala font besar; minimal satu OS 16 KiB | Build SHA, model/API, ukuran halaman, status/jenis error, bukan isi layar pribadi |
| Native/FFI | Panggil suspend binding saat minify aktif; batalkan sebelum/saat callback, ulangi open/close, validasi error/panic boundary dan JNA load | Berhasil/gagal dan hitungan callback; pisahkan `dlopen`, R8, cancel |
| Penyedia platform | Buat dan gunakan wrapping key sintetis Keystore; hapus **hanya key fixture** jika sesi uji mengizinkan; kunci invalid gagal tertutup; DNS dibatalkan saat perubahan jaringan; sertifikat uji tidak tepercaya ditolak, localhost tidak melonggarkan origin lain | Versi/provider tanpa secret, tipe kegagalan; gunakan fixture offline/lingkungan uji yang disetujui, jangan tambahkan CA sistem |
| MVP | Transfer file fixture → paksa tutup/restore → verifikasi hash unduhan; putus jaringan; simulasikan cooldown tanpa menghasilkan `FLOOD_WAIT` sungguhan | Ukuran dan hash data sintetis, status dan checkpoint, kondisi jaringan |
| Stream | Media3 dan pemutar eksternal menerima seek/range, token salah/expired ditolak, playback release membatasi cache; putus koneksi memicu penghentian fetch | Respons HTTP tanpa URI/token, peak cache/working set, kondisi background |
| Sync, backup, vault | SAF revocation, rename/move, konflik dan proteksi mass-delete menggunakan ruang fixture; recovery vault dan key invalid; verifikasi staging terenkripsi | Hasil dan waktu, tidak menyertakan kunci/recovery material; jangan hapus data nyata |
| Aksesibilitas/parity | Day/Night, ID/EN, TalkBack, reduced motion, layar kecil/lebar, skala font, shortcut navigasi dan konten loading/empty/error | Hasil sesuai [PARITY](design/PARITY.md); hanya screenshot data palsu original |

Ulangi latency/cold start dan konsumsi perangkat dengan protokol di [PERFORMANCE](PERFORMANCE.md). CI host, cross-link ELF, pemaketan APK, emulator dan perangkat fisik adalah lima tingkat bukti yang berbeda. Jangan mengisi kolom perangkat dengan hasil CI.
