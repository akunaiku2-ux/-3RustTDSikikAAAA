# F4 — integrasi Android offline

[#8](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/issues/8), [PR #9 (digabung pemilik)](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/pull/9), [PR #10](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/pull/10), [PR #11](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/pull/11).

Android meminta Rust menyiapkan SQLite privat pada startup melalui binding suspend UniFFI, dijalankan melalui `Dispatchers.IO`. Selain kesiapan SQLite, startup menampilkan satu ringkasan antrean offline dengan string lokal Indonesia/Inggris. Rust membaca kategori tersimpan melalui indeks (`EXISTS`), tanpa mengembalikan identitas akun/ruang, nama file, jumlah pekerjaan, atau ID job. Prioritas: perlu tinjauan, sumber perlu diperbaiki, terakhir tercatat aktif, menunggu, selesai, kosong. Ringkasan ini bukan daftar akun, bukan status worker langsung, tidak membaca waktu perangkat, dan tidak memajukan antrean atau cooldown. Tidak ada izin Internet, sesi Telegram, atau transfer dari layar ini. File hanya dibuka jika pengguna memilih pemeriksaan baca-saja di bawah. Bila SQLite tidak dapat dibuka, tidak ada status antrean yang ditampilkan. Scope Activity dibatalkan saat dihancurkan; operasi SQLite sinkron yang sudah berjalan dapat selesai di background, bukan dibatalkan secara pramula.

`ci/build-android-debug.sh` membangun library Android arm64 dan menghasilkan binding Kotlin dari metadata ELF memakai `cargo --locked`. JNA AAR dan compiler bundle yang menyediakan runtime coroutine disiapkan lewat SHA-256 yang sama dengan probe F2. Artefak dependency tidak masuk Git. Lock UniFFI dibentuk di [49080971322](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49080971322) (`f4-Cargo-lock-bootstrap`, `16662212097`); SHA256 lock dicocokkan sebelum digunakan. Aplikasi dan R8 runtime harus diuji tersendiri di Android, bukan disimpulkan dari probe.

## Pemeriksaan file lokal

Tombol **Periksa file lokal** menggunakan pemilih Android (`ACTION_OPEN_DOCUMENT` dengan `CATEGORY_OPENABLE` dan `EXTRA_LOCAL_ONLY`). Aplikasi membaca hanya URI `content:` yang dipilih pengguna dengan izin sementara; tidak meminta izin penyimpanan luas, menyimpan URI/izin persisten, mengambil nama file, atau membuat salinan. `EXTRA_LOCAL_ONLY` adalah permintaan kepada provider, bukan kebijakan jaringan untuk proses provider lain.

Pemeriksaan membaca stream sebenarnya (bukan klaim ukuran provider) pada `Dispatchers.IO`, dengan buffer 32 KiB dan batas 16 MiB ditambah maksimal satu byte untuk membedakan EOF tepat di batas. Hasil hanya jumlah byte, batal, terlalu besar, atau tidak dapat dibaca. Pembatalan lifecycle berlaku antar pembacaan; panggilan provider yang sedang memblokir tidak dipaksa berhenti. Tidak ada penulisan SQLite, antrean baru, perbaikan snapshot, hash konten, atau upload dari pemeriksaan ini.

## Bukti runtime emulator

[49083341718](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49083341718), `8dc904c`, lulus pada Android API 35 **x86_64** dalam mode pesawat. APK debug dari kode aplikasi menggunakan Rust dan JNA native x86_64, tanpa izin Internet. Tes UI melihat status siap saat cold start dan sesudah `am force-stop`; tes juga memeriksa header SQLite dan identitas file `offline.db` yang sama setelah pembukaan ulang. Artefak laporan `f4-android-startup-report` (`16663057772`); APK x86_64 tidak didistribusikan. ARM64 hanya diverifikasi build/paket, bukan eksekusi. API 26, R8, rotasi dan perangkat fisik belum diuji oleh smoke ini.

[49084951633](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49084951633), `5f23b64`, mengulang bukti tersebut dengan skema v6. Direktori fixture yang menggantikan path SQLite menghasilkan status **penyimpanan tidak dapat dibuka** tanpa crash. Setelah file asli dikembalikan, aplikasi kembali ke status siap dan menggunakan file semula. Artefak laporan `16664131302`. Pengujian hanya pada AVD sementara, bukan instalasi atau file pengguna.

[49101808060](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49101808060), `3cf6621`, lulus saat mode pesawat: ringkasan kosong dan menunggu cocok dengan SQLite lokal, status tinjauan diprioritaskan ketika ada dua kategori, dan ID fixture tidak tampil. Saat penyimpanan gagal, ringkasan disembunyikan; file yang dipulihkan mengembalikan status siap. Artefak laporan `16671331460`. Data antrean nonkosong berasal dari fixture privat pada emulator sementara, bukan dari transfer di Android. Percobaan [49101135955](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49101135955) gagal dengan exit 20 tanpa checkpoint yang tersedia; percobaan berikutnya menambah diagnostik shell tanpa mengubah asersi.

[49102940784](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49102940784), `22175c1`, lulus uji pemilih sistem pada AVD API 35 x86_64 dalam mode pesawat: batal tanpa memilih, file sintetis 24 byte, dan file 16 MiB + 1 byte ditolak. SQLite privat tidak berubah dan nama file fixture tidak muncul di layar TG Cloud. Artefak laporan `16672215414`. Belum ada bukti pada perangkat fisik atau lintas provider/API.

[49104220781](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49104220781), `a8f49dd`, mengulang smoke yang sama pada dua varian di API 35 x86_64: debug biasa (laporan `16672620641`) dan `minifiedSmoke` (laporan `16672506445`). Varian uji memakai paket terpisah `app.tgcloud.drive.smoke`, tanda tangan debug, R8 dan resource shrinking; CI memeriksa mapping R8 dan nama kelas binding langsung JNA, lalu benar-benar menjalankan startup, pembukaan ulang, pemulihan SQLite, ringkasan antrean, dan pemilih file. CI tidak mengunggah APK emulator. Ini bukan verifikasi APK release, obfuscation produksi, pembatalan callback FFI, API 26, atau runtime ARM64.

[49106980414](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49106980414), `56278ae`, memverifikasi pemasangan APK debug pada **emulator API 26 x86_64**. Mode pesawat diaktifkan melalui Settings dan tidak ada jaringan default saat pengujian. Startup dan pembukaan ulang setelah `am force-stop` menampilkan penyimpanan siap dan antrean kosong. Laporan `16672883384`. Uji ini tidak memeriksa file SQLite secara langsung, tidak menggunakan fixture antrean, dan tidak menjalankan SAF atau R8 pada API 26. Pengujian API 35 tetap mencakup pemeriksaan tersebut pada varian terpisah.

## ARM64 Linux host, bukan Android

[49108908211](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49108908211), `861ac05`, menjalankan tes Rust workspace pada runner `ubuntu-24.04-arm` dengan target native `aarch64-unknown-linux-gnu`. Tes SQLite, restart, dan simulasi penghentian proses lulus. Pada runner yang diperiksa, `/dev/kvm` tidak ada dan emulator SDK tidak terpasang; tidak ada guest Android yang dijalankan. Ini menambah bukti eksekusi inti Rust pada ARM64 Linux, terpisah dari cross-build APK ARM64 dan dari uji Android x86_64.

## Uji instalasi ARM64

1. Unduh `app-debug.apk` dari artefak CI arm64 pada revisi yang tercatat. Debug, **TIDAK UNTUK PEMBARUAN**. Jangan gunakan untuk menggantikan instalasi dengan kunci berbeda atau menghapus data tanpa persetujuan.
2. Pada ponsel arm64 API 26+, pasang dan buka dengan jaringan nonaktif. Verifikasi status **Penyimpanan lokal siap** dan **Antrean offline: belum ada pekerjaan** pada instalasi baru; putar layar/keluar-masuk, dan buka kembali. Status gagal harus tetap di layar tanpa meminta login.
3. Catat SHA build, API/ABI perangkat, status layar pertama dan hasil reopen. Jangan sertakan isi database, data pengguna atau kredensial. Login/upload nyata belum menjadi bagian dari APK ini.

**[BELUM DIVERIFIKASI DI PERANGKAT]**. Tidak ada aset GitHub Release atau klaim MVP.
