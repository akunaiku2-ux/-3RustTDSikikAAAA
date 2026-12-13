# Sinkronisasi — rancangan, belum format deploy

Oplog immutable per ruang, materialized index lokal per akun. Sync baru dijalankan setelah pengguna memilih ruang dan memberi izin yang tepat. Tidak ada auto-discovery isi akun atau ruang lain. Tombstone berbeda dari error baca/ruang tidak tersedia; kegagalan akses bukan bukti penghapusan.

## Antarperangkat

- Identitas objek stabil; rename dan move mengubah field, bukan identitas. Operasi memiliki ID idempoten, identitas writer, versi schema/epoch, versi dasar dan jam HLC. Jangan memakai wall-clock saja untuk urutan; restart menjaga monotonicity. Batasi jam peer yang tidak wajar dan tandai rekonsiliasi, bukan menggeser semua timestamp lokal.
- LWW per field hanya dengan total order deterministik (HLC + tie-break writer) dan semantik tombstone eksplisit. Perubahan byte bersaing menyimpan conflict copy daripada membuang satu versi. Jangan biarkan replay lama menghidupkan kembali objek; delete vs edit mempertahankan data konflik tanpa menimpa tombstone cerita asli. Folder cycle/move invalid harus punya resolusi deterministik dan terlihat.
- Snapshot menyertakan versi dan frontier per writer. Client memverifikasi snapshot dan replay setelah frontier; hanya memajukan checkpoint secara transaksional dengan efek yang terlihat. Jangan mengasumsikan urutan datang atau bahwa range yang tak terbaca adalah kosong. GC tombstone/parts harus terpisah, konservatif dan tidak dilakukan tanpa kebijakan retensi yang disetujui.

## Pasangan folder SAF

Pindai lokal dan remote tanpa menghapus, dibandingkan tiga arah dengan baseline **sinkron terakhir yang sukses**, bukan hasil scan saat ini. Pilih add/update/move bila arah tunggal terbukti. Dua edit independen → conflict copy; delete lawan edit → review/simpan versi, jangan otomatis hapus. Scan parsial, SAF dicabut, cursor gagal, limit scan terlampaui, atau ruang remote berubah → pause tanpa mengubah baseline/delete. Identitas dokumen SAF tidak diasumsikan universal lintas provider.

Pertahankan guard awal dari sintesis: pause mass-delete ketika usulan penghapusan ≥2 dan lebih dari setengah baseline yang relevan; hitung hanya baseline lengkap dan tampilkan rencana untuk review. Ini bukan satu-satunya pertahanan (pause juga pada pindah root, tidak ada hasil setelah error, dan baseline yang tak cocok). Tombol persetujuan mengikat batch dan hash rencana, bukan izin umum untuk menghapus apa pun yang ditemukan kemudian. Tidak ada penghapusan data nyata dalam CI.

## Gerbang bukti

Test offline: apply urutan berbeda dan duplikat, restart antara penyimpanan operasi/checkpoint, jam mundur, cursor berlubang, delete-vs-edit, concurrent rename/move, baseline salah/scan parsial, dan proteksi mass-delete. Device: dua ruang uji atau dua profil yang disetujui memakai SAF provider berbeda. Snapshot/oplog belum ditetapkan sebagai format kompatibilitas eksternal.
