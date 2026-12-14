# PARITY — status per layar (jujur)

Tidak ada klaim "100%". Tangkapan layar dibandingkan aplikasi Telegram asli di perangkat
pengguna adalah satu-satunya sumber keputusan parity; tangkapan CI di bawah hanya bukti
bahwa layar kita sendiri tampil.

| Layar | Status | Catatan |
|---|---|---|
| Daftar utama (ruang + antrean) | Sebagian | Baris bergaya daftar obrolan, avatar inisial, bilah atas 56 dp, tab filter, FAB. Tanpa ruang nyata karena Telegram nonaktif; isi baris memakai angka antrean nyata. |
| Drawer | Sebagian | Header akun "Belum masuk" (jujur), menu fase berikutnya dinonaktifkan, disclaimer tidak resmi. |
| Filter tab | Sebagian | Chip di bawah bilah atas; perilaku seleksi belum dibandingkan dengan versi Telegram pengguna. |
| Unggah / sheet lampiran | Belum | FAB menampilkan toast "belum tersedia" — tidak ada tombol palsu yang berpura-pura bekerja. |
| Transfer | Belum | Angka antrean nyata ada di daftar utama; layar transfer belum ada. |
| Pengaturan | Belum | Baris drawer ada tetapi menutup drawer saja. |
| Pemutar / penampil media | Belum | Media3 belum ditambahkan. |
| Dark mode | Sebagian | Diturunkan dari token Night terukur; kontras akhir belum diverifikasi pengguna. |

Status tangkapan: `tg-cloud-ui-screens-*` (artefak CI) = home, drawer, night, landscape pada
emulator x86_64 dengan fixture sintetis. Ini **bukan** verifikasi parity.
