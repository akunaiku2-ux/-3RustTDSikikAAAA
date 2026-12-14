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
- 2026-12-13 — Resume offline memerlukan sumber seekable imutabel dan sidik rencana sebelum store I/O; balasan tak pasti memblokir dispatch sampai ada rekonsiliasi. Parent folder tidak diubah di irisan ini untuk menjaga graf bebas siklus.
- 2026-12-13 — Rekonsiliasi F3 hanya mengubah checkpoint/state bila adapter membuktikan exact match atau authoritative absence; scope dan generation divalidasi, kegagalan/pending tetap review, dan FLOOD_WAIT lookup dipersistenkan. Tidak menyiratkan kemampuan adapter MTProto untuk membuktikan hasil.
- 2026-12-13 — F4 mulai dari SQLite privat pada `Dispatchers.IO`, tanpa layar palsu/izin jaringan. Binding UniFFI dihasilkan dari ELF; artifact JNA/compiler bundle dikunci SHA-256. Bukti fisik dan lisensi transitif rilis tetap terpisah.
- 2026-12-14 — Hilangkan `expect` pada cleanup snapshot privat: hard-link memakai path lokal yang telah divalidasi dan cleanup mengembalikan error bertipe bila guard sudah dilepas; uji mengunci bahwa menghapus nama staging tidak menghapus inode yang dipublikasikan.
- 2026-12-14 — Tidak ada screenshot Telegram dari pengguna pada sesi ini; lanjutkan memakai token/hipotesis terdokumentasi tanpa klaim parity dan tandai review visual pengguna sebagai pekerjaan terbuka.
- 2026-12-14 — F5 memakai Compose: plugin `org.jetbrains.kotlin.plugin.compose` 2.4.21 dinyatakan di blok plugins tingkat atas agar Gradle menyelaraskan KGP bawaan AGP 9.5.3 (dokumen AGP 9: plugin Kotlin ≥2.2.10 di blok atas menentukan versi KGP); BOM `androidx.compose:compose-bom:2026.09.00` (Compose 1.12.1) dipilih karena Compose 1.13 mensyaratkan compileSdk 37.1 yang tidak terpasang; `activity-compose` 1.13.0 dan `kotlinx-coroutines-android` 1.11.0 adalah rilis stabil terbaru per registri 14 Des 2026.
- 2026-12-14 — Runtime coroutines berpindah dari jar hasil ekstraksi zip Kotlin (SHA-256) ke Maven `kotlinx-coroutines-android:1.11.0` (Apache-2.0 terbaca di upstream): menghindari duplikat kelas dengan transitive AndroidX dan memasang `Dispatchers.Main`; staging JNA tetap ber-SHA, ekstraksi Kotlin dihapus dari `ci/stage-android-bridge.sh`. Belum ada baseline verifikasi Gradle; regex retry stdlib dibuat generik karena versi di kelas-embed berubah.
- 2026-12-14 — `:core-designsystem` dibuat sejak awal F5; layar bootstrap pindah ke Compose dengan string dan aturan visibilitas identik agar smoke F4 tetap jaring pengaman. Ripple ditunda: `ripple()` hanya tersedia di Material (deprecated) dan material3-ripple ≥1.5.0 di luar BOM M3 1.4.0; tombol memakai press-state alpha custom [HIPOTESIS].
- 2026-12-14 — Prune folder kosong bersarang hanya untuk folder yang terjangkau dari akar lewat baris folder; folder yatim/siklus/lintas-scope dilaporkan sebagai `inconsistent_folders` dan tidak diperbaiki otomatis, file tidak pernah dihapus atau dipindah, dan folder tingkat akar dipertahankan.
- 2026-12-14 — Pembacaan part dan rentang mengulang `Interrupted` dengan memeriksa pembatalan pada setiap percobaan; error I/O lain tetap gagal, dan I/O yang sedang terblokir tetap tidak bisa diinterupsi.
- 2026-12-14 — Tambah pagination pencarian lokal berdasarkan object ID tanpa mengubah perilaku API halaman pertama atau skema; cursor terikat secara kontraktual pada scope dan query yang sama, bukan snapshot.
- 2026-12-14 — Pin KGP 2.4.21 lewat `id("org.jetbrains.kotlin.android") version "2.4.21" apply false` di blok plugins tingkat atas (bukan `buildscript.dependencies`, yang dilarang Gradle 9 selama pluginManagement memakai `exclusiveContent`): AGP 9.5.3 memakai KGP bawaan 2.2.10 sementara plugin Compose mensyaratkan kompiler yang sama; tanpa pin, aplikasi plugin mati dengan `NoClassDefFoundError: com/android/build/gradle/api/BaseVariant` (classloader terpisah).
- 2026-12-14 — kotlin-stdlib dan org.jetbrains:annotations dipindah ke mirror `gradlePluginPortal` lewat `exclusiveContent` (tanpa `buildscript.repositories`, sehingga legal di Gradle 9.7.1): Maven Central memberi 429 pada IP runner shared pada artefak JVM terpanas selama jam sibuk; retry CI tetap jaring pengaman.

## 2026-12-14 — Prune folder diekspor ke Android dan kegagalannya tidak samar

`prune_empty_folders` kini dipanggil aplikasi saat storage siap, bukan hanya tersedia di Rust. Hasil dipetakan oleh fungsi murni `classify_prune` agar `InvalidInput`, `UnsupportedSchema`, dan error storage tidak pernah dilaporkan sebagai sukses; hitungan hanya terisi saat transaksi commit. Pemanggilan ini idempoten dan tidak menghapus file, jadi aman dijalankan tiap startup dan setelah aksi hapus folder nanti.

## 2026-12-14 — Laporan kegagalan CI harus memuat penyebab Gradle

Laporan `ci-feedback` untuk build Gradle sempat berupa blok kode kosong karena filter baris hanya mengenal format Rust. Penyaring dipisah ke `ci/sanitize-failure-log.sh`, menyalin blok "* What went wrong" Gradle apa adanya, dan diuji fixture. Redaksi juga membuang query string URL karena laporan bersifat publik. Aturan ini berlaku untuk semua gate, bukan hanya Rust. Hanya `reports/<run_id>.md` numerik yang dihitung terhadap batas 30; nama lain adalah penanda probe dan dibuang agar tidak menggeser laporan nyata.

## 2026-12-14 — Paritas string diperiksa di host sebelum lint

Lint gagal pada `MissingTranslation` hanya setelah Gradle penuh berjalan dan artefak laporannya tidak selalu dapat diunduh. `ci/test-android-strings.py` membandingkan himpunan nama string dan placeholder antara `values` dan setiap `values-*` di `verify`, sehingga kekurangan terjemahan disebut dalam hitungan detik. Panduan `ci/gradle-diagnostic.py` juga menyebut id aturan lint dan lokasinya.

## 2026-12-14 — Hapus folder memindahkan anak, bukan menghapus file

`Queue::delete_folder` tidak pernah menghapus atau me-reparent anak secara diam-diam ke root: anak langsung pindah ke induk folder yang dihapus, sehingga hapus folder akar = anak ke akar. Induk yang hilang/self-parent ditolak sebagai `CorruptState` daripada ditebak. `entries` tidak punya trigger delete, jadi hapus kota judul di-rebuild dalam transaksi yang sama. `move_folder` menolak siklus dan induk lintas-scope; `folder_path` menolak rantai rusak.

## 2026-12-14 — FFI folder di modul terpisah dari `bridge.rs`

Operasi folder diekspor lewat `folders_bridge.rs` supaya permukaan status penyimpanan (`bridge.rs`) tidak berubah dan dua sesi Compose yang sedang menulis ulang file itu tidak berkonflik. Semua hasil memakai satu enum `FolderOpOutcome`; tidak ada path, error SQLite, atau panic yang menyeberang.

## 2026-12-14 — Kegagalan Rust di CI harus meninggalkan `rust-failure.log`

Runner menjalankan step dengan `bash -e`, jadi `eval` yang gagal menghentikan step sebelum log ditulis; perbaikan loop gate memakai kondisi `if` agar `FAILED_GATE` dan `ci-feedback` terisi. Ini menutup penyebab "exit code 101 tanpa pesan" yang berulang di beberapa sesi.

## 2026-12-14 — Oplog offline v10 memakai LWW per field dengan tombstone eksplisit

Skema v10 menambah `sync_ops/sync_fields/sync_objects/sync_checkpoints` dan `Queue::apply_sync_ops`. Keputusan yang mengikat implementasi berikutnya: (1) log append-only (trigger menolak update identitas dan delete), idempoten per `op_id`; (2) konvergensi lewat total order `(hlc, writer)`, bukan wall-clock atau urutan datang; (3) `Rename` dan `Move` field terpisah sehingga tidak saling menimpa; (4) `Delete` menulis tombstone presence, dan hanya `Put` dengan clock lebih tinggi yang bisa menghidupkan objek; (5) proyeksi masuk ke `entries` supaya FTS/folder/prune yang ada langsung berlaku; (6) batch dengan satu op tidak valid ditolak utuh tanpa mengonsumsi `op_id`. Ini format internal, belum kompatibilitas eksternal; adapter kanal Telegram dan GC tombstone tetap belum ada.

## 2026-12-14 — Batas FFI sinkron memakai satu validator bersama

`sync_bridge.rs` tidak menyalin aturan validasi queue: ia memeriksa panjang `op_id`/`writer` (16/32 byte) di `parse_operation` murni lalu memanggil `validate_op` yang sama (`validate_sync_op` di root). `apply_sync_ops` menerima batch dan mengembalikan `SyncApplyResult` dengan hitungan `u32` terjenuh (aman atas 32-bit Android) serta `FolderOpOutcome`; `success` hanya berarti batch valid diterapkan, belum berarti setiap op mengubah proyeksi. Panic dan error storage dipetakan ke `Unavailable`/varian outcome, tidak pernah sebagai teks. Modul dipisah dari `bridge.rs` agar tidak bentrok dengan sesi Compose #25/#27; pemanggil Kotlin belum ada.

## 2026-12-14 — Prune ikut layar Compose, bukan panel platform-widget

Setelah #27 men-merge layar Compose, pemanggilan `prune_empty_folders` di `MainActivity` tidak lagi memakai `TextView` melainkan state Compose `pruneText: String?` yang diisi `runPrune()` setelah storage siap dan ditampilkan `StorageStartupScreen` dengan `liveRegion` polite. Teks/plural string dan aturan visibilitas tidak berubah, dan marker `databases/prune-status.txt` tetap ditulis oleh `StoragePrune.prune` sehingga smoke tidak perlu diubah. Konflik `docs/DECISION_LOG.md` diselesaikan dengan mempertahankan butir keputusan `main` lalu menambahkan entri sesi.
