# Tingkat verifikasi saat ini

## Slice F5 (UI Compose) — status pada 2026-12-14

[HASIL-CI] Terbaru: semua workflow **success** pada `9e53b32` setelah merge `main`
(PR #27) dan perbaikan `this.selected` di `.semantics`: [CI 49301711982](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49301711982)
(APK 14 707 734 byte, 10 dex, 3 pustaka native), [ARM64 host 49301711977](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49301711977),
[F4 smoke 49301712030](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49301712030)
(debug API 26/35 + `minifiedSmoke`). Kode sebelumnya `3e7a7ac` juga lulus emulator untuk UI Compose: [F4 Android
startup smoke 49275757666](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49275757666),
dua job `x86-64-smoke` (debug dan minified/R8). Artefak: `tg-cloud-ui-screens-debug`,
`tg-cloud-ui-screens-minifiedSmoke`, `f4-android-startup-report-api26-debug`,
`f4-android-startup-report-api35-debug`, `f4-android-startup-report-api35-minifiedSmoke`.
CI `49278239779` dan ARM64 `49278244254` juga **success** pada kode yang sama; detail di `STATUS.md`.

Tingkat:
- **[CI-HOST]** tes Rust termasuk `Queue::counts` (dua agregat terindeks + decode `plan_bytes`).
- **[CI-HOST] [JVM-UNIT]** 18 tes unit JVM Kotlin (JUnit 4) dalam dua modul:
  `android/app/src/test/kotlin` — 14 tes (`:app:testDebugUnitTest`) untuk `storageStateFor()`,
  `noCounts()`, `subtitleFor()`, `formatBytes()`, pemetaan chip/drawer ke `HomeSection`,
  baris antrean, dan item drawer nonaktif; `android/core-designsystem/src/test/kotlin` —
  4 tes (`:core-designsystem:testDebugUnitTest`) untuk token Day/Night, `TgAccent`, dan
  `avatarColor()`. Keduanya lulus pada `9e53b32` ([CI 49301711982](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49301711982));
  ini JVM host, bukan runtime Android.
- **[CI-LINTAS-TARGET]** cross-build aarch64 + APK arm64-v8a (job `android-debug` pada CI).
- **[EMULATOR]** API 26 dan 35 x86_64: instalasi, cold start, reopen setelah force-stop,
  ringkasan antrean (kosong/terkirim/menunggu/sumber terblokir/perlu tinjauan) dari fixture
  SQLite privat di `no_backup/core`, jalur DB terblokir → tidak tersedia + `Coba lagi`,
  skema tak dikenal tanpa retry, migrasi v8→v9, retry eksplisit, rotasi lanskap, tema
  terang/gelap, dan pemasangan ulang di tempat. Empat tangkapan layar per varian berasal
  dari `screencap` emulator (bukan Playwright/Paparazzi).
- **[BELUM DIVERIFIKASI]** isi tangkapan layar belum ditinjau secara visual (artefak tidak
  dapat diunduh dari sandbox); parity visual Telegram belum dinilai.
- **[PERANGKAT NYATA]** belum ada. Runtime ARM64 fisik, RAM, baterai, cold start perangkat:
  **[BELUM DIVERIFIKASI DI PERANGKAT]**.
- Login/upload/download Telegram, streaming, torrent, enkripsi, dan Sinkron Folder belum
  diimplementasikan — jangan membaca bagian historis di bawah sebagai klaim fitur tersebut.

### Riwayat bukti (sebelum F5)

[HASIL-CI] Kode perubahan diuji di `700ae4ca94ce0c3c03dd602df688a6acd554420e`; full CI terakhir lulus pada `74b6eec8d7a4cfaa09187ed8c5580db7e29e1fce`. Tindak lanjut dokumentasi di branch (`94859e7fc97c0bdce30edc90cccd0322ad024e99`) tidak mengubah kode aplikasi.
- [CI PR 49224238821](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49224238821) **success**: Rust format/Clippy/tes/build; build Android arm64-v8a; lint dan tes Android; pemeriksaan ABI, alignment, ukuran serta signing debug. Artefak `tg-cloud-arm64-v8a-debug` dan `ci-report`. APK debug bukan rilis dan tidak boleh dipakai untuk pembaruan instalasi bertanda tangan lain.
- [F4 smoke 49224238824](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49224238824) **success**: startup/reopen API 26 x86_64; API 35 x86_64 mencakup fixture ringkasan antrean, SAF read-only, rotasi, SQLite, pemasangan ulang/pembaruan sintetis; varian minified/R8 juga lulus. Laporan: `f4-android-startup-report-api26-debug`, `f4-android-startup-report-api35-debug`, `f4-android-startup-report-api35-minifiedSmoke`.
- [Linux ARM64 host 49224238805](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49224238805) **success** pada `aarch64-unknown-linux-gnu`. Ini bukan eksekusi Android ARM64.
- [BELUM DIVERIFIKASI DI PERANGKAT] instalasi/run pada ponsel ARM64 fisik, login, upload/download Telegram, pemulihan job transfer nyata, RAM, baterai, cold start perangkat, streaming, dan ketahanan jangka panjang.
- **[CI-HOST] [CI-LINTAS-TARGET]** F0: [run 49072519081](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49072519081), `7c52b90f51c67cec5785cdeae04dac4fd3b7118f`, success, `ci-report` dan `tg-cloud-arm64-v8a-debug`. Rust host/lintas-target, lint Android dan verifikasi APK lulus. Tidak ada tes perilaku produk dalam skeleton.
- **[EMULATOR] [PERANGKAT NYATA]** Belum ada hasil. F0 tidak mengimplementasikan login, transfer, atau streaming; jangan gunakan APK F0 dengan kredensial atau data asli. F1 adalah pembacaan kode/metadata, bukan tes aplikasi rujukan.

- **[HASIL-CI]** [Inventaris F1 49073381327](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49073381327) dan [CI 49073381349](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49073381349), `8df4d8489a5ee2d4143e18895adbd41b2d152abd`, success. Inventaris `reference-inventory`; CI mengulangi verifikasi skeleton (`ci-report`, `tg-cloud-arm64-v8a-debug`). Bukan bukti fungsi dari lima repo atau validasi desain di perangkat.
- **[CI-HOST] [CI-LINTAS-TARGET]** F2 sebagian, [run 49074179609](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49074179609), SHA `66ae7412c05b3b17598d95a54124af1a5b001bdc`, success, `f2-rusqlite`, `f2-sqlx`, `f2-grammers`. Fixture DB dan sender tertutup dieksekusi di host, tidak ada login atau byte jaringan Telegram. ELF Android diperiksa tetapi tidak dieksekusi. Detail: [F2_RESULTS](F2_RESULTS.md).
- **[CI-LINTAS-TARGET]** F2 TDLib [job 150953453065](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49073904552/job/150953453065), success, `f2-tdjson`; cross-build `.so` dan link smoke C ABI, tanpa eksekusi Android. Status workflow lama berbeda dari status job native.
- **[CI-HOST] [CI-LINTAS-TARGET]** Empat job HTTP dan job fake cooldown lulus. Rangkaian F2 belum lulus seluruhnya; lihat [F2_RESULTS](F2_RESULTS.md) untuk commit, hasil bindgen dan keterbatasan.
- **[CI-HOST] [CI-LINTAS-TARGET]** [49075016320](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49075016320) HTTP/cache/cancel sintetis dan Kotlin bindgen lulus; [49075453448](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49075453448) menjalankan suspend/result/cancel Kotlin/JNA di Linux; [49075062314](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49075062314) dua parser torrent sintetis lulus tanpa transfer. Tidak ada eksekusi Android.
- **[CI-APK]** [49075562281](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49075562281): APK fixture R8/JNA debug lulus arm64-only, ZIP/ELF 16 KiB, tanda tangan dan nama kelas native. Tidak memasang APK atau memanggil provider Android di perangkat.
- **[EMULATOR]** [49078005280](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49078005280): Keystore AES/GCM dan tamper rejection, resolver lokal dan trust manager lulus di AVD API 35. Tidak ada native runtime; perangkat fisik tetap belum diuji.
- **[CI-HOST] [CI-APK]** [49078307158](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49078307158) dan [49078310403](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49078310403), `9c7c284`, **success**: Rust fmt/clippy/build + lima tes offline (reopen/lease/cooldown lama dan terlambat, scope/rename FTS, checksum/length/no-clobber). Cross-build NDK, Gradle dan verifikasi APK debug berhasil. Produk Android belum memanggil API Rust. Percobaan `abca389` gagal di `rust-build`; NDK `CC`/`AR` sekarang eksplisit untuk SQLite bundled dan build berikutnya lulus.
- **[CI-HOST] [CI-APK]** [49079603524](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49079603524) dan [49079607303](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49079607303), `b7f54f9`, **success**: sepuluh tes integrasi, termasuk upload-resume-download dari store in-memory, blokir publikasi ambigu, migrasi v2, dan scope folder. APK debug arm64 **1.357.897 byte**, pustaka Rust **469.080 byte**, tanpa pemanggilan native di Android. Iterasi `c0ddeb4`/`bec9c46` memerlukan koreksi format; workflow formatter sementara dihapus setelah penerapan patch.
