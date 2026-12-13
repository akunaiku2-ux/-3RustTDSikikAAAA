# F2: rencana spike, bukan keputusan yang sudah diuji

Pelacakan [#4](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/issues/4). Semua probe di cabang Arena kerja, CI tanpa secret/Telegram nyata. Pisahkan target host/arm64 dan ukur paket dengan profile build yang sama. Jangan masukkan dependensi eksperimental ke APK produksi sebelum dipilih.

| Urutan | Bandingkan | Bukti penerimaan |
|---|---|---|
| 1 | Grammers terbit vs TDLib/tdjson build dari sumber terpin | Type-check API login user/bot, auth/session provider, akses part upload/download dan error FLOOD_WAIT. Link arm64 nyata (bukan `cargo check` saja); catat `.so`/dependensi native dan 16 KiB. Library Linux arm64 bukan Android arm64. Test scheduler memakai transport palsu/waktu virtual. |
| 2 | rusqlite bundled vs sqlx SQLite | Fixture WAL + FTS5, migrasi dan transaksi; bandingkan build native arm64 dan ukuran. Jangan pilih opsi karena jumlah LOC. |
| 3 | Tokio multi-thread terbatas vs satu thread; axum vs hyper langsung | Beban palsu dan pembatalan, payload Range/suffix/416, token scoped, batas cache; bandingkan ukuran dan kompleksitas. RAM, stabilitas service, dan jank tetap tugas perangkat nyata. |
| 4 | librqbit vs adapter torrent alternatif yang lisensinya cocok | Bandingkan kemampuan seleksi, kuota disk, pembatalan, link arm64 dan ukuran. Jika semua belum layak, nonaktifkan torrent dengan batasan tercatat. |
| 5 | UniFFI async vs biaya jembatan JNI minimum, tanpa mengganti default bahasa/jembatan | Binding nyata, lifecycle callback/cancel, ARM 16 KiB, JNA/R8, tanpa panic keluar dari boundary. Probe DNS/akar TLS/Keystore tanpa kredensial. |

[DARI-DOKUMENTASI] Kandidat awal di docs.rs: [grammers-client 0.12.0](https://docs.rs/crate/grammers-client/0.12.0) menyediakan sesi kustom, sender pool, dan raw TL via API Rust; facade dapat tidur pada flood kecil, maka verifikasi kontrol retry agar scheduler tidak kehilangan error. [tdlib-rs 1.4.0](https://docs.rs/crate/tdlib-rs/1.4.0) mencantumkan pasangan TDLib `11e254af695060d8890024dd7faa1cc2d6685ef8`; daftar prebuilt tidak mencantumkan Android. Verifikasi versi dari registry dan jalur source build dalam runner, jangan memakai `download-tdlib` otomatis atau menyamakan dukungan di doc dengan hasil link Android. Tidak ada dependensi yang dipilih/ditambahkan oleh dokumen ini.

Probe torrent hanya memakai metadata sintetis tanpa swarm. `librqbit` mengecek seleksi dan tidak membuka tracker/DHT/LSD; pembanding libtorrent C++ terpin menguji parser bounded dan biaya link tanpa TLS/DHT/WebTorrent, bukan mode runtime yang setara. Kuota disk dan cancel transfer masih perlu bukti sebelum torrent dapat diaktifkan. [Hasil terpisah](F2_RESULTS.md).
