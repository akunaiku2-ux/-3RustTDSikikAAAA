# Hasil F2 — offline, belum gerbang penuh

[HASIL-CI] [Run 49074179609](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49074179609), commit `66ae7412c05b3b17598d95a54124af1a5b001bdc`, **success** untuk rangkaian Rust (job TDLib **skipped**, input native tidak berubah). `.so`/APK belum diukur oleh probe Rust: angka di bawah adalah **executable** stripped Android arm64, ELF LOAD ≥16 KiB. Artefak berisi laporan/link layout dan lockfile resolusi; bukan produk distribusi.

| Kandidat | Uji host | Android arm64 ELF | Artefak |
|---|---|---:|---|
| rusqlite `0.44.0`, bundled | WAL, migrasi FTS5, rollback, commit, buka kembali dan cari: lulus | 2.247.792 byte | `f2-rusqlite` |
| SQLx `0.9.1`, SQLite bundled + Tokio | Fixture yang sama: lulus | 3.129.480 byte | `f2-sqlx` |
| Grammers `0.12.0` | RPC part/range dan request login user/bot berhenti pada sender yang sengaja ditutup; parsing `FLOOD_WAIT_901` tidak memangkas 901: lulus | 1.278.984 byte | `f2-grammers` |

**Keputusan DB:** pilih rusqlite bundled untuk inti dan jalankan query sinkron pada worker Rust di luar runtime utama. Pada fixture ini binernya 881.688 byte lebih kecil daripada SQLx dengan runtime. Kedua probe memilih versi bundled SQLite yang dibawa dependensi masing-masing; perbedaan ukuran tidak dapat seluruhnya diatribusikan pada wrapper. Tidak ada angka kinerja transaksi atau RAM perangkat.

**Transport:** TDLib masih dibangun pada [run 49073904552](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49073904552) pada SHA `0ca8250a8295d6d4eca63bbe37ae9627879a6810`; jangan menyamakan status job Grammers yang hijau dengan kelulusan perbandingan. Dua job SQLite di run lama gagal sebelum link Android; hasil pembanding yang dipakai hanya run baru. Probe Grammers tidak menguji sesi terenkripsi, 2FA, paralelisme jaringan, migrasi DC, batas bot, atau upload/download 2 GB. Offset 64-bit hanya diuji sebagai tipe dan bentuk permintaan.

[DARI-DOKUMENTASI] [`grammers-mtsender` 0.12.0 `ConnectionParams`](https://docs.rs/grammers-mtsender/0.12.0/grammers_mtsender/struct.ConnectionParams.html) mendukung [kebijakan `NoRetries`](https://docs.rs/grammers-mtsender/0.12.0/grammers_mtsender/struct.NoRetries.html): kandidat agar scheduler memiliki retry tunggal, belum dipakai pada transfer produk. [TERVERIFIKASI-KODE] TDLib `11e254af695060d8890024dd7faa1cc2d6685ef8`, [`td/generate/scheme/td_api.tl:10323–10410`](https://github.com/tdlib/td/blob/11e254af695060d8890024dd7faa1cc2d6685ef8/td/generate/scheme/td_api.tl#L10323-L10410) mendeklarasikan direktori DB/kunci, auth nomor/kode/2FA/bot; [12668–12685](https://github.com/tdlib/td/blob/11e254af695060d8890024dd7faa1cc2d6685ef8/td/generate/scheme/td_api.tl#L12668-L12685) mendeklarasikan rentang unduh dan upload tingkat file, bukan kontrol `SaveBigFilePart` dari aplikasi. Belum ada SDK/perangkat yang mengeksekusi API itu di proyek ini.
