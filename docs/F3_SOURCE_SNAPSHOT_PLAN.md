# F3 — kontrak snapshot sumber (rencana)

SQLite v6 menyimpan manifest dan sidik rencana, bukan file, URI, atau izin akses sumber. Resume bagian masih memerlukan byte sumber imutabel. Rekonsiliasi hanya perlu manifest dan bukti store, sehingga tidak perlu membaca file sumber.

## Batas tahap implementasi berikutnya

- Salin input secara streaming ke direktori privat yang dibatasi akun dan ruang, dengan batas byte eksplisit dan batas waktu/cancel dari pemanggil. Nama file staging harus dihasilkan oleh aplikasi, bukan judul objek atau path/URI yang dikirim pengguna. Adapter Android harus menyediakan stream dan tidak membagikan path internal ke UI.
- Hitung manifest dari byte yang masuk ke snapshot, bukan lewat pemindaian ulang URI asal. Setelah snapshot lengkap, tutup writer, sinkronkan file dan pastikan nama akhir no-clobber. Baru setelah itu tambahkan rujukan kanonis snapshot **dan** manifest di satu transaksi SQLite. File yang tidak dirujuk karena crash sebelum commit menjadi orphan yang hanya boleh dihapus di bawah koordinasi worker; file hilang setelah commit harus gagal tertutup sebelum operasi store. Uji force-stop; ketahanan power loss/durabilitas direktori perlu bukti terpisah.
- Worker membuka ulang hanya snapshot privat untuk scope dan job yang sedang diproses, lalu menjalankan maksimal satu operasi per lease. Transaksi SQLite tidak melingkupi pembacaan source/store. Checkpoint dan cooldown tetap ditentukan oleh mesin antrean, bukan retry tersembunyi. Kegagalan sebelum I/O store dan hasil tak pasti setelah I/O tidak boleh diperlakukan sama.
- Identitas snapshot harus terpisah dari sidik manifest: jangan deduplikasi plaintext antar scope. Integrasi vault/SAF, pilihan kuota perangkat, dan kebijakan retensi setelah selesai atau cancel tidak dianggap sudah tersedia dari rencana ini.

Fixture minimal: dua scope dengan nama data sama, penulisan parsial/cancel, kekurangan kuota, snapshot hilang atau rusak, reopen tanpa membaca sumber asli, restart setelah commit, no-clobber, dan pemulihan orphan tanpa menghapus snapshot hidup. Jangan gunakan file pengguna untuk fixture.
