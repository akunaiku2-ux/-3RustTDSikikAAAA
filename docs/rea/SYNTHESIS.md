# Sintesis F1 — pilih perilaku, bukan kode

Matriks ini merangkum [Teldrive](teldrive.md), [TeleDrive](teledrive.md), [telegrive](telegrive.md), [CloudGallery](cloudgallery.md) dan [Telegram-Drive](telegram-drive.md); pin, path, rentang baris dan pengecualian ada di sana. “—” berarti tidak diverifikasi di jalur yang dibaca, bukan absensi.

| Kebutuhan | Teldrive | TeleDrive | telegrive | CloudGallery | Telegram-Drive | TG Cloud: rancangan untuk F2+ |
|---|---|---|---|---|---|---|
| Transport | gotd user/bot | TDLib user | TDLib | Bot API | Grammers, profil | Bandingkan Grammers vs TDLib di CI; tanpa Bot API transfer. |
| File besar/antrean | lease + receipt part | part dan worker | caption + queue | hash + Room | multipart dan deadline persisten | Manifest sendiri, checkpoint per part dan per sumber; commit lokal sebelum UI selesai, rekonsiliasi ack hilang. |
| Indeks/restore | Postgres | Room + record remote | snapshot + masih membaca history | ekspor JSON | katalog lokal + manifest part | SQLite + snapshot/oplog berversi, replay berbatas, tombstone dan deteksi gap. Tidak lakukan destructive sync dari remote parsial. |
| Streaming | range lintas part | alur loopback | token eksternal satu file | — | HLS/fMP4 | HTTP Range loopback, scope satu file untuk pemutar luar, batas memori/prefetch, uji seek `moov` awal/akhir. |
| Backup/sync | katalog/worker server | WorkManager | indeks/backup | hash + asal perangkat | tiga keadaan + proteksi delete | WorkManager hanya membangunkan Rust; dry-run, konflik tanpa overwrite, mapping SAF dan guard >50%. |
| Enkripsi | stream record secretbox | opsi cache | — | — | TDENC2, recovery, fail-closed | Format mandiri; AEAD per chunk, metadata/thumbnail terlindungi, akses acak dengan vault; uji vektor/parser, tidak ada klaim audit independen. |

**Perilaku Telegram dan batas.** [TERVERIFIKASI-KODE] 512 MiB (dua referensi) dan 1.900.000.000 byte (Telegram-Drive dan default proyek) adalah ukuran **objek aplikasi**, bukan ukuran request MTProto atau batas provider. `2e9` dan rumus regular/premium di sumber adalah kebijakan aplikasi. [BELUM DIVERIFIKASI] Batas aktual user/bot, migrasi DC jaringan dan laju aman; halaman resmi `/api/files` tidak dapat dibaca (403). Patuhi FLOOD_WAIT penuh, jangan putar identitas untuk melewati pembatasan bersama, dan rekonsiliasi kirim yang belum terkonfirmasi sebelum mengulangnya.

**Batas integrasi.** [DARI-DOKUMENTASI] §1.3/§3.3 [Telegram API Terms](https://core.telegram.org/api/terms) tetap blocker untuk distribusi klien terhubung, terutama channel, selama cakupan/kewajiban belum dikonfirmasi. Mulai F2/F3 dengan klien palsu, tanpa perangkat/secrets produksi. Pengujian Android mulailah dari pembatasan provider SAF, force-stop dan uji seek, bukan benchmark rekaan. Kandidat tambahan F2: Grammers, TDLib, UniFFI, cargo-ndk, librqbit; hanya tinjauan dependensi, bukan impor aplikasi referensi lain.

**Lisensi.** [LICENSE-NOTES](../LICENSE-NOTES.md): TeleDrive permisif bila provenance file jelas; telegrive/CloudGallery/Telegram-Drive clean-room GPLv3; Teldrive clean-room karena pin tanpa lisensi produk; Telegram Android hanya fakta desain. Tidak ada adaptasi kode saat F1. Tidak membawa iklan, aktivasi, telemetri atau backend.
