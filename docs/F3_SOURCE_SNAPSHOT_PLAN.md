# F3 — snapshot sumber privat

## Implementasi offline

- `Queue::enqueue_snapshot_upload` menerima stream, root tepercaya milik aplikasi, ruang/akun, dan batas byte per file. Hanya byte yang disalin ke file staging dihitung ke manifest; buffer dan jumlah bagian tetap dibatasi. Callback dapat membatalkan antar pembacaan dan sebelum publikasi lokal, tetapi tidak memotong sebuah `Read` atau `sync_all` yang sudah berjalan. Melebihi batas, batal, atau gagal baca tidak menghasilkan job; staging yang masih dimiliki percobaan dibersihkan.
- SQLite v7 mencatat sidik, manifest, dan kunci snapshot dalam satu insert setelah file disinkronkan, writer ditutup dan file ditautkan tanpa menimpa target. Path dibangun dari `account/room/key`, tanpa memakai judul objek atau path/URI asal. Tidak ada deduplikasi lintas scope. Root harus privat, stabil, tidak menerima symlink/direktori dari pihak luar, dan tidak memiliki penulis lain yang bisa mengganti file selesai. Batas byte bukan kuota agregat.
- `Queue::snapshot_upload_step` memakai snapshot pada lease dan dapat melanjutkan setelah reopen walau sumber asli dihapus. Input harus file reguler dengan panjang yang tepat; ordinal berikutnya di-hash sebelum store dipanggil dan diperiksa lagi saat dibaca store. Publikasi hanya setelah semua ordinal dikonfirmasi. Antarmuka stream lama tidak menerima lease snapshot. Tidak ada transaksi SQLite sepanjang pembacaan file atau panggilan store.
- Tidak ada cleanup otomatis file lengkap setelah insert gagal/ambigu; menghapusnya dapat membuang file yang ternyata dirujuk job. Crash dapat meninggalkan staging atau snapshot orphan. File yang hilang atau rusak berhenti sebelum store dipanggil; status perbaikan lokal tersendiri belum dibuat, sehingga timeout lease tetap memakai jalur review konservatif. Rekonsiliasi store menggunakan manifest dan tidak bergantung pada snapshot.

## Belum tersedia

Worker berumur panjang yang mengatur cancel, lease, dan pemulihan sumber lokal; rekonsiliasi orphan di bawah koordinasi eksklusif dengan pembuat job; kuota agregat/retensi; jaminan fsync direktori/power loss; pemilih dokumen Android, SAF, vault, dan perangkat fisik. File di tahap ini disalin sebagai plaintext ke root privat, bukan penyimpanan terenkripsi aplikasi. Tidak ada adapter Telegram.

## Bukti

`94e9d2b`, [CI PR #12, run 49086305044](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49086305044): fmt/Clippy/tes Rust dan paket debug ARM64 lulus. Fixture memverifikasi dua scope dengan byte yang sama, sumber asli dihapus sebelum reopen, cancel dan kesalahan baca bersih, batas byte, serta snapshot hilang/rusak tidak mengirim data ke store. [Smoke 49086301433](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49086301433) lulus startup SQLite skema v7 dan jalur error pada AVD x86_64 API 35; tidak menjalankan upload snapshot di Android.
