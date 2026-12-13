# F3 / M1 — irisan offline

[#6](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/issues/6) dan [PR #7](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/pull/7), [draft PR #10](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/pull/10). Tidak ada sesi jaringan, kredensial, atau implementasi palsu yang digunakan oleh APK produksi. `FakeStore` hanya ada di tes Rust.

## Kontrak

- `UploadPlan::scan` membaca sumber dengan buffer 64 KiB, membuat daftar bagian terbatas, dan menyimpan SHA-256 per bagian. Sidik rencana ditautkan ke job SQLite sebelum I/O. Pemanggil harus memegang sumber imutabel yang dapat di-seek dari preflight sampai publikasi; pengujian perubahan konten bukan pengganti kontrak snapshot sumber. Nilai `1.900.000.000` byte merupakan default awal bagian aplikasi, bukan klaim batas MTProto.
- `Queue::upload_step` menjalankan satu operasi store tanpa transaksi database terbuka. Setelah store menerima bagian, panjang/hashing diverifikasi sebelum checkpoint maju. Saat reopen, ordinal dilanjutkan dari checkpoint, bukan dari seek posisi terakhir. Bagian tidak dipublikasikan secara individual. Publikasi menjadi operasi tersendiri setelah semua bagian terkonfirmasi.
- Penolakan pasti dengan waktu tunggu mempersistenkan cooldown global; tidak memilih akun lain untuk menghindarinya. Hasil yang tak pasti (termasuk publikasi berhasil di store tetapi jawaban hilang) atau lease habis memblokir dispatch otomatis dan memerlukan rekonsiliasi. Rekonsiliasi offline menerima bukti exact/absent dari store dan memvalidasi target serta generation; tidak ada adapter rekonsiliasi pengguna/Telegram. Bukti tidak lengkap atau mismatch tidak membuka antrean. Simulasi reopen menjaga fake store di memori; ini bukan tes crash durability store remote.
- Download memverifikasi panjang/hash setiap bagian sebelum hard-link no-clobber dalam filesystem privat yang sama. Tidak berlaku untuk SAF atau vault. Sinkronisasi metadata direktori pada power loss belum dibuktikan.
- Indeks SQLite terikat akun/ruang, pencarian menerima istilah literal dengan limit 50, dan listing folder memakai cursor object. Folder dapat dibuat di root/parent dalam scope yang sama; parent folder belum bisa diubah, sehingga file move tidak menciptakan siklus. Tidak ada delete, sync, oplog, dan snapshot di irisan ini.

- `Queue::list_jobs` membaca sampai 50 job per halaman berdasarkan akun/ruang dan cursor ID. Migrasi v5 membuat indeks untuk pasangan scope dan cursor tanpa mengubah job lama. Status adalah hasil baca persisten, bukan keputusan dispatch; halaman tidak mengubah lease, checkpoint, cooldown, atau clock. Tidak ada layar antrean Android pada tahap ini.

Urutan lanjutan: penyimpanan rencana dan snapshot sumber → worker offline → layar antrean dan uji Android → transfer Telegram hanya setelah [kepatuhan](COMPLIANCE.md) dipenuhi. Tidak ada klaim gate F3, runtime ponsel, parity, maupun APK rilis dari fixture ini.

[HASIL-CI] Commit `b7f54f9`: [push 49079603524](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49079603524), [PR 49079607303](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49079607303), keduanya **success**. `tg-cloud-arm64-v8a-debug` ID `16662000498`, `ci-report` ID `16661457676`. Sepuluh tes host, cross-build dan verifikasi debug arm64/ELF+ZIP 16 KiB. Startup aplikasi **bukan** tes API Rust; binding belum aktif.

[HASIL-CI] `8dc904c` [49083341702](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49083341702): Rust fmt/Clippy/tests/build lulus, termasuk status lintas akun/ruang, pagination, reopen, dan migrasi v4→v5 dengan job lama. G-F3 masih terbuka.
