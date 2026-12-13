# Decision log

- 2026-12-13 — Semua kerja pada cabang Arena aktif; aturan `agent/*`, `spike/*`, `audit/*`, `dev`, dan fallback `ci-feedback` tidak dipakai di sesi ini.
- 2026-12-13 — Apache-2.0 untuk proyek baru sesuai default; pemberitahuan MIT dari commit awal tetap tersedia dalam `docs/INITIAL-MIT-LICENSE.txt`.
- 2026-12-13 — F0 memakai satu crate Rust tanpa dependensi, satu Activity platform Kotlin, dan linker NDK langsung; Compose, UniFFI dan `cargo-ndk` menunggu gerbang/spike, tidak ada binding JNI sementara.
- 2026-12-13 — F0 cek ABI/signing/penyelarasan/ukuran dalam job runner Android yang sama; laporan memuat status dan tautan log run, bukan menyalin log mentah publik yang belum punya redaksi andal.
- 2026-12-13 — Tidak mengaktifkan koneksi Telegram; bahas konflik akses konten channel vs Terms §3.3 dan cakupan klien drive vs §1.3 sebelum integrasi, dengan Saved Messages sebagai kandidat awal, bukan pengecualian yang diasumsikan.
- 2026-12-13 — Workflow inventaris juga berjalan pada perubahan input inventaris di cabang Arena; dispatch manual belum terdaftar karena workflow belum di `main`. Kegagalan CI memakai anotasi tahap/diagnostik yang disaring; host unduhan log tidak dapat diakses dari sandbox.
