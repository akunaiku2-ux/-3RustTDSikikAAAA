# Decision log

- 2026-12-13 — Semua kerja pada cabang Arena aktif; aturan `agent/*`, `spike/*`, `audit/*`, `dev`, dan fallback `ci-feedback` tidak dipakai di sesi ini.
- 2026-12-13 — Apache-2.0 untuk proyek baru sesuai default; pemberitahuan MIT dari commit awal tetap tersedia dalam `docs/INITIAL-MIT-LICENSE.txt`.
- 2026-12-13 — F0 memakai satu crate Rust tanpa dependensi, satu Activity platform Kotlin, dan linker NDK langsung; Compose, UniFFI dan `cargo-ndk` menunggu gerbang/spike, tidak ada binding JNI sementara.
- 2026-12-13 — F0 cek ABI/signing/penyelarasan/ukuran dalam job runner Android yang sama; laporan memuat status dan tautan log run, bukan menyalin log mentah publik yang belum punya redaksi andal.
- 2026-12-13 — Tidak mengaktifkan koneksi Telegram; bahas konflik akses konten channel vs Terms §3.3 dan cakupan klien drive vs §1.3 sebelum integrasi, dengan Saved Messages sebagai kandidat awal, bukan pengecualian yang diasumsikan.
- 2026-12-13 — Workflow inventaris juga berjalan pada perubahan input inventaris di cabang Arena; dispatch manual belum terdaftar karena workflow belum di `main`. Kegagalan CI memakai anotasi tahap/diagnostik yang disaring; host unduhan log tidak dapat diakses dari sandbox.
- 2026-12-13 — F1 mengoreksi asumsi Telegram-Drive: pin sudah punya multipart lokal dan pergantian profil; pertahankan manifest sendiri dan pisahkan batas objek sumber URL/ZIP dari upload multipart.
- 2026-12-13 — F1: limiter harus menahan cakupan akun/channel saat cakupan FLOOD_WAIT tidak jelas; jangan mengalihkan pekerjaan untuk menghindari pembatasan bersama.
- 2026-12-13 — F2 membangun probe terisolasi; perbedaan `links=sqlite3` tidak dipaksakan ke satu lockfile. CI membentuk lock awal per probe dan melampirkannya ke artefak; aplikasi tetap `--locked`.
- 2026-12-13 — Spike TDLib menargetkan C ABI tdjson dari sumber terpin, bukan prebuilt Linux atau wrapper yang mengunduh biner; executable Rust dan `.so` tdjson bukan perbandingan biner setara.
- 2026-12-13 — Pilih rusqlite bundled: WAL/migrasi/rollback/FTS5 lulus pada kedua probe; [CI 49074179609](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49074179609), `66ae7412`, executable arm64 2.247.792 vs 3.129.480 byte; belum hasil ukuran APK atau perangkat.
- 2026-12-13 — Untuk desain offline pilih adapter Grammers dengan retry dikendalikan scheduler; tdjson terlink arm64 tetapi `.so` probe 23.061.096 byte dan API berorientasi file. Bukan perbandingan ukuran APK atau izin koneksi Telegram.
- 2026-12-13 — Default loopback desain: Axum HTTP/1 + Tokio current-thread dengan worker blocking terpisah; fixture lintas-target dua runtime lulus, biaya Axum ≈202 KB vs Hyper langsung pada probe, kapasitas perangkat belum diukur.
- 2026-12-13 — Pertahankan UniFFI async/JNA: pembatalan lintas-jembatan lulus Linux, verifikasi Android terpisah; JNI C hanya baseline ukuran, bukan rencana mengganti bahasa.
- 2026-12-13 — Torrent tetap nonaktif: librqbit kandidat Rust, libtorrent pembanding metadata; kedua link arm64 berhasil tetapi tidak membuktikan quota, transfer, cancel atau ukuran APK.
- 2026-12-13 — F3 mulai pada irisan offline yang tidak bergantung pada provider Android/MTProto. Lock produk rusqlite + sha2 dibentuk di GitHub [49078051829](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49078051829), artefak `16661121453`; build normal tetap `--locked`.
- 2026-12-13 — Lease antrean yang habis menandai *perlu rekonsiliasi*; jangan otomatis ulangi I/O tak pasti. Publikasi verified-download memakai hard-link no-clobber pada satu filesystem privat; bukan janji tentang SAF atau durability metadata direktori setelah mati daya.
- 2026-12-13 — Pisahkan G-F2 offline (termasuk probe platform AVD API 35) dari eksekusi ARM64/JNA fisik dan DNS/TLS jaringan pada F4. Jangan ekspor APK fixture atau hapus batasan provider.
