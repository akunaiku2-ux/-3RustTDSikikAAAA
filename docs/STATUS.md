# Status — 2026-12-13

**G-F0 lulus di CI; G-F1 lulus untuk keluaran riset awal.** [HASIL-CI] Commit `7c52b90f51c67cec5785cdeae04dac4fd3b7118f`, [run push 49072519081](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49072519081) dan [run PR 49072522360](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49072522360), keduanya **success**. Artefak: `tg-cloud-arm64-v8a-debug` dan `ci-report`. Build Rust host/lintas-target, Gradle lint/tes terkonfigurasi, ABI, ELF/ZIP 16 KiB, ukuran, dan tanda tangan debug lulus; APK skeleton belum dipasang pada perangkat. Tidak ada tag yang dipush atau aset rilis.

**[HASIL-CI] F1:** `8df4d8489a5ee2d4143e18895adbd41b2d152abd`; [run inventaris 49073381327](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49073381327) **success**, `reference-inventory`; [run CI 49073381349](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49073381349) **success**, `ci-report` dan `tg-cloud-arm64-v8a-debug` (masih skeleton). Inventaris menghasilkan enam ringkasan numerik; CI tidak memvalidasi perilaku repo referensi.

**G-F2 offline lulus; runtime ARM64 fisik belum diuji.** [Spike F2](F2_SPIKE_PLAN.md) terisolasi dari APK dan tanpa sesi Telegram nyata. Probe Rust membandingkan SQLite dan type-check API Grammers dengan sender yang tidak dijalankan; TDLib dibangun dari sumber untuk ABI tdjson. Bukti dan batasnya ada di [hasil F2](F2_RESULTS.md). [Sintesis](rea/SYNTHESIS.md) membedakan temuan pada pin, cakupan terbuka, dan default untuk diuji. [Token awal](design/TOKENS.md) bukan bukti parity. Integrasi Telegram tetap nonaktif (lihat `COMPLIANCE.md`).

Pelacakan: [F0 #1](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/issues/1), [PR bootstrap #2](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/pull/2), [F1 #3](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/issues/3).

### Riwayat ringkas

- [HASIL-CI] [Run 49071997181](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49071997181), `c452b24f38c8ab186694e0e0d4f37474a7623b8e`: **failure** di Android; host lulus, `ci-report` terbit, APK tidak terbit.
- [HASIL-CI] `c835aee22d541fc44b5917ce5edb16cac5ece755`, [run 49072173701](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49072173701): **failure**; `ci-report` ada, APK tidak ada. Anotasi menempatkan kegagalan di Gradle setelah cross-build Rust dan verifikasi distribusi Gradle; penyebab belum diketahui.
- [HASIL-CI] SHA yang sama, [run 49072173756](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49072173756): **success**, `reference-inventory` terbit. Metadata artefak dapat diakses; unduh konten ke sandbox gagal, jadi LOC CI belum disalin ke laporan.
- [HASIL-CI] `320a7ddc902ce49c087564a7a12ae986f31af39d`, [run 49072338628](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49072338628): **failure**, `ci-report` saja. AGP 9.3.3 menolak `Provider` pada `SourceSet`; konfigurasi debug berikutnya memasukkan `File` konkret untuk pustaka yang ditahapkan sebelum Gradle.

### Bukti F2 sementara

- [HASIL-CI] `0ca8250a8295d6d4eca63bbe37ae9627879a6810`: [CI 49073904464](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49073904464) **success** pada skeleton; [spike 49073904552](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49073904552) belum selesai pada saat catatan ini. Job Grammers **success**, `f2-grammers`, executable Android **1.278.984 byte** dengan ELF 16 KiB; job rusqlite dan SQLx **failure** di host (exit 101), belum mencapai link Android. TDLib masih berjalan. Tidak ada login/transfer nyata.
- [HASIL-CI] `66ae7412c05b3b17598d95a54124af1a5b001bdc`: [49074179609](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49074179609) **success**, artefak `f2-rusqlite`, `f2-sqlx`, `f2-grammers`. Kedua fixture DB dan Grammers offline lulus host dan link arm64. [Hasil dan keputusan DB](F2_RESULTS.md); G-F2 masih terbuka. TDLib dilacak pada run awal, tidak dipicu ulang oleh perubahan probe SQLite.

- [HASIL-CI] Job native TDLib awal selesai **success**: strip `.so` arm64 23.061.096 byte/ELF 16 KiB; adapter desain offline tetap Grammers. Fixture loopback pertama hijau pada empat kombinasi, bindgen belum lulus pada percobaan pertama. Tidak ada klaim G-F2 atau perangkat.
- [HASIL-CI] Cache/cancel sintetis lulus empat kombinasi. Default desain Axum + Tokio current-thread, rusqlite bundled, dan Grammers (offline). UniFFI async/JNA berjalan di Linux; paket Android R8 terisolasi lulus verifikasi build/ABI/penyelarasan/signing, tanpa eksekusi Android. Dua parser torrent lulus metadata + link, tetapi fitur tetap nonaktif. [F2 #4](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/issues/4) mencatat detail historis.

- [HASIL-CI] [PR #2](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/pull/2) sudah digabung pemilik repo pada `1ce7844`. GitHub Actions [49075562281](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49075562281) lulus fixture R8/JNA; perubahan bukti berikutnya tetap di cabang Arena ini.

### Awal F3 / M1

[F3 #6](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/issues/6) diiris sebagai inti offline: antrean SQLite dengan namespace, lease/checkpoint/cooldown, indeks judul FTS5 terisolasi, serta download verifier multipart berbasis stream. Belum ada worker transfer, folder, upload, SAF, UI, integrasi Telegram, atau klaim G-F3. Bukti platform F2 tetap dicatat terpisah.

- [HASIL-CI] [49078005280](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49078005280): probe Keystore/localhost/trust bawaan lulus di AVD API 35; ini menutup bukti platform offline F2, bukan tes perangkat.

- [HASIL-CI] F3 awal `9c7c284`: [push 49078307158](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49078307158) dan [PR 49078310403](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49078310403) **success**, Rust host dan paket Android debug arm64 16 KiB. [Draft PR #7](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/pull/7) tetap terbuka.

- [Irisan multipart dan folder F3](F3_OFFLINE.md) menambahkan preflight hash dan checkpoint progres yang diuji dengan store in-memory, serta folder SQLite yang terikat akun/ruang. Belum ada worker jaringan atau Android yang memanggilnya.

- [HASIL-CI] `b7f54f9`: [push 49079603524](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49079603524) dan [PR 49079607303](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49079607303) **success**. Sepuluh tes integrasi mencakup round-trip/resume store palsu, hasil tak pasti, migrasi, folder/FTS, cooldown dan no-clobber. APK debug masih belum memanggil inti dari Kotlin. G-F3 belum ditutup.
- [HASIL-CI] Pemilik repo menggabungkan PR #7 pada `5b3250f`. [Draft PR #9](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/pull/9) melanjutkan rekonsiliasi F3 dan integrasi F4. [CI PR 49082250628](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49082250628) untuk `ded4105` lulus verifikasi Rust dan pemaketan APK arm64 dengan UniFFI/JNA. [Catatan F4](F4_ANDROID.md); startup di Android belum diuji. G-F3 dan G-F4 tetap terbuka.
- [HASIL-CI] Pemilik repo menggabungkan PR #9 pada `3575426`. Pada `8dc904c`, [CI 49083341702](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49083341702) menguji status antrean persisten v5 dan APK ARM64, sedangkan [smoke 49083341718](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49083341718) menguji startup/reopen SQLite di AVD x86_64 API 35 dalam mode pesawat. [Draft #10](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/pull/10) melanjutkan F3/F4; runtime ARM64 belum diuji.
