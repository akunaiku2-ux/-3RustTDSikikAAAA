# Kapabilitas GitHub

| Operasi | Bukti / status |
|---|---|
| Baca repositori | `gh repo view` mengembalikan repo publik `akunaiku2-ux/-3RustTDSikikAAAA`, default `main`, izin viewer `ADMIN`. Tidak mengimplikasikan izin token untuk semua endpoint. |
| Baca issue, label, milestone, PR, rilis | Daftar issue/PR/rilis/milestone belum berisi entri saat bootstrap; daftar label awal terbaca; milestone M1–M8 kemudian dibuat. |
| Baca Actions | Daftar workflow/run masih kosong sebelum bootstrap; endpoint pengaturan Actions menolak akses integrasi dengan HTTP 403. |
| Baca referensi publik | Pengambilan dangkal pada SHA berhasil untuk keenam repo; lihat `rea/COVERAGE.md`. |
| Commit, terbitkan cabang Arena, push workflow, run/artefak | Commit/push termasuk workflow berhasil; issue #1 dan draft PR #2 berhasil dibuat. API run, job, anotasi dan metadata artefak terbaca. Unduhan log via host eksternal menghasilkan EOF; dispatch inventaris sebelum workflow tersedia pada cabang default menghasilkan HTTP 404. Bukti di `STATUS.md`. |
| Buat rilis/unggah aset, merge PR, ubah label tersendiri | Tidak diuji dengan rilis/merge dummy; lakukan saat ada keluaran yang memenuhi syarat. |

Fallback: manual oleh pemilik sesuai `REPO_SETUP.md`; tidak membuat cabang `dev` atau `ci-feedback` di sesi Arena ini.
