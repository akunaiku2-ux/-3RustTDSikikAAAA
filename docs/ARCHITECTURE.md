# Arsitektur TG Cloud

Dokumen rancangan, bukan peta fitur yang sudah berjalan. Status implementasi ada di [STATUS](STATUS.md), keputusan terukur di [hasil F2](F2_RESULTS.md), dan batas penggunaan Telegram di [COMPLIANCE](COMPLIANCE.md).

## Batas proses dan tanggung jawab

| Komponen | Tanggung jawab | Bukan tanggung jawabnya |
|---|---|---|
| Kotlin/Compose | UI, navigasi, pemilih dokumen SAF, izin, foreground service, Media3, Keystore, lifecycle dan cancel scope | Keputusan merge, akun aktif pada antrean, retry RPC, parsing manifest, data file di dalam DTO |
| FFI async | Nilai kecil dan bertipe, ID operasi, kemajuan yang digabung, kesalahan aman untuk pemetaan string lokal | Sesi mentah, kunci, isi satu file, atau string log tanpa redaksi |
| Rust core | Model domain, antrean, indeks, transfer, limiter, sinkronisasi, penyajian rentang, enkripsi, operasi berbasis transaksi | Activity/context Android, UI, server publik |
| Adapters | SQLite worker; sumber/tujuan berbasis stream; MTProto (setelah pembatasan kepatuhan selesai); loopback; key wrapping melalui Android | Mengubah keputusan domain diam-diam di balik retry tersembunyi |

Core mengelola beberapa akun dalam proses yang sama. Setiap pekerjaan membawa ID akun dan ruang tujuan yang tetap meski UI pindah akun. ID objek dan query penyimpanan diberi namespace akun sejak boundary; profil yang berbeda tidak berbagi sesi, cache plaintext, token stream, atau direktori staging. Pengujian pertama memakai transport deterministik lokal; tidak ada fallback jaringan atau backend developer.

## Aliran transfer dan metadata

1. Upload dicatat durabel sebelum I/O. Pembaca mengalirkan bagian terbatas; satu bagian dan publikasi bagiannya mengikuti identitas transport yang sama. Simpan progres terkonfirmasi. Bila aksi jaringan mungkin berhasil tetapi transaksi lokal belum commit, rekonsiliasi dahulu, jangan langsung menerbitkan salinan baru.
2. Manifest menyebut versi, urutan bagian, ukuran dan hash. Indeks/snapshot hanya mempublikasikan objek saat seluruh bagian yang dirujuk dapat diverifikasi. Metadata lokal dan antrean dihubungkan ID objek, bukan path tampilan.
3. Download menulis staging, memverifikasi ukuran/hash, lalu memublikasikan. Rename atomik hanya dijanjikan pada filesystem/kontrak yang mendukungnya; tujuan SAF lain harus menyatakan batas semantiknya. Kegagalan tidak boleh mengganti salinan pengguna yang masih valid. Data file tidak dikumpulkan utuh di RAM.
4. SQLite bundled menjaga indeks folder/FTS, pekerjaan dan checkpoint. Driver sinkron berada pada worker terbatas; jangan menahan transaksi selama panggilan jaringan. Versi skema diuji dengan fixture migrasi. Proyeksi pencarian dapat dibangun ulang dari metadata canonical.
5. `FLOOD_WAIT` menghalangi pengiriman ulang sampai deadline, termasuk restart. Bila cakupan tidak jelas, tahan juga lane akun/channel terkait; jangan memindahkan pekerjaan ke bot lain untuk melewati wait. Tidak ada klaim durability hanya dari timer in-memory.

## Loopback dan platform

Loopback bind alamat numerik lokal dengan port acak; capability scoped ke akun, objek, izin baca dan masa berlaku. Token hanya di jalur pemberian akses, tidak di log/analytics. Enforce batas koneksi dan buffer; batalkan I/O saat konsumen pergi, batasi cache dan jangan persist plaintext vault. Referensikan `Range` terhadap versi manifest yang sama selama satu playback. Uji `HEAD`, range melampaui panjang, seek, token salah/expired, ruang akun salah, dan release buffer. Bahasa dan tipe error boundary tidak mengikuti exception mentah provider.

Keystore membungkus material lokal dan dapat kehilangan akses karena reset/invalidation; recovery terpisah. TLS tidak menurunkan verifikasi; peralihan akun/jaringan tidak mengubah target transfer diam-diam. Validasi instalasi dan pemanggilan JNA/R8, cleartext localhost versi lama, Media3, pembatalan DNS dan keamanan provider adalah bukti Android tersendiri, bukan hasil link ELF.

## Urutan F3 yang diusulkan

Mulai dari domain/transport palsu dan tes karakterisasi → pembungkus worker serta migrasi SQLite → antrean durabel dan pembatasan → aliran manifest/staging → adapter platform dan API berikutnya. Jangan menyediakan UI untuk alur yang belum diimplementasikan. Sesuaikan urutan dengan penutupan F2; adapter Telegram nyata tetap tunduk pada kepatuhan dan bukti terpisah.

### Primitif rentang offline

`Manifest::select_bytes` menafsirkan satu pilihan `bytes` (tertutup, sampai akhir, atau suffix) dari input maksimal 64 byte dan menghasilkan irisan per bagian dalam urutan manifest tanpa mengalokasikan daftar. Batas akhir internal bersifat eksklusif. Hasil membedakan rentang rusak, format yang tidak didukung, dan rentang yang tidak beririsan. Pilihan ini tidak membaca ataupun memverifikasi payload; adapter berikutnya harus memverifikasi sumber serta scope sebelum membuka data dan menangani kebijakan respons HTTP. Belum ada listener, token, Media3, pembacaan parsial dari transport, atau akses Telegram pada irisan ini.

`ByteSelection::copy_verified` mengalirkan irisan hanya dari sumber lokal *seekable* dan imutabel yang dipercaya. Setiap bagian yang tersentuh diverifikasi penuh (ukuran dan SHA-256) sebelum irisan bagian itu ditulis. File/stream yang sama dibaca ulang setelah verifikasi; adapter wajib mencegah perubahan byte di antara kedua pembacaan. Satu buffer 64 KiB dipakai ulang, tetapi latensi pembacaan pertama bergantung pada ukuran bagian. Kesalahan atau pembatalan bisa meninggalkan prefiks terverifikasi pada writer; hasil seperti itu bukan unduhan lengkap. Untuk publikasi berkas atomik, tetap gunakan `publish_verified`. Ini belum menghubungkan rentang ke SAF, HTTP atau transport jaringan.
