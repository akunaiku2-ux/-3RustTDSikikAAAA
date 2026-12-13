# Hasil F2 — gerbang offline, perangkat fisik terpisah

[HASIL-CI] [Run 49074179609](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49074179609), commit `66ae7412c05b3b17598d95a54124af1a5b001bdc`, **success** untuk rangkaian Rust (job TDLib **skipped**, input native tidak berubah). `.so`/APK belum diukur oleh probe Rust: angka di bawah adalah **executable** stripped Android arm64, ELF LOAD ≥16 KiB. Artefak berisi laporan/link layout dan lockfile resolusi; bukan produk distribusi.

| Kandidat | Uji host | Android arm64 ELF | Artefak |
|---|---|---:|---|
| rusqlite `0.44.0`, bundled | WAL, migrasi FTS5, rollback, commit, buka kembali dan cari: lulus | 2.247.792 byte | `f2-rusqlite` |
| SQLx `0.9.1`, SQLite bundled + Tokio | Fixture yang sama: lulus | 3.129.480 byte | `f2-sqlx` |
| Grammers `0.12.0` | RPC part/range dan request login user/bot berhenti pada sender yang sengaja ditutup; parsing `FLOOD_WAIT_901` tidak memangkas 901: lulus | 1.278.984 byte | `f2-grammers` |

**Keputusan DB:** pilih rusqlite bundled untuk inti dan jalankan query sinkron pada worker Rust di luar runtime utama. Pada fixture ini binernya 881.688 byte lebih kecil daripada SQLx dengan runtime. Kedua probe memilih versi bundled SQLite yang dibawa dependensi masing-masing; perbedaan ukuran tidak dapat seluruhnya diatribusikan pada wrapper. Tidak ada angka kinerja transaksi atau RAM perangkat.

**Keputusan transport untuk desain offline:** siapkan adapter Grammers `0.12.0`; TDLib bukan default. [HASIL-CI] Job native [150953453065](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49073904552/job/150953453065) pada `0ca8250a8295d6d4eca63bbe37ae9627879a6810` **success**, artefak `f2-tdjson` ID `16659503685`: `libtdjson.so` stripped **23.061.096 byte**, Android arm64 ELF LOAD ≥16 KiB, `NEEDED libdl.so,libz.so,liblog.so,libm.so,libc.so`. Stub C ABI dikompilasi dan dilink tetapi tidak dieksekusi. Run lama gagal di dua job SQLite yang tidak berkaitan; hasil DB diambil dari run perbaikan.

Buffer ukuran tersebut nyata untuk konfigurasi `.so` itu, tetapi tidak boleh dikurangkan dari executable Grammers untuk mengestimasi APK: probe Grammers menjalankan jalur kode yang jauh lebih sempit. Kendali raw RPC dan retry eksplisit lebih selaras dengan manifest/policy aplikasi, sementara TDLib punya pengelolaan dan API file pada tingkat berbeda. Pilihan tidak mengizinkan koneksi nyata; sesi terenkripsi, 2FA, pemulihan DC, batas bot, transfer besar dan runtime Android belum diuji. Offset 64-bit hanya dibuktikan sebagai bentuk permintaan.

[DARI-DOKUMENTASI] [`grammers-mtsender` 0.12.0 `ConnectionParams`](https://docs.rs/grammers-mtsender/0.12.0/grammers_mtsender/struct.ConnectionParams.html) mendukung [kebijakan `NoRetries`](https://docs.rs/grammers-mtsender/0.12.0/grammers_mtsender/struct.NoRetries.html): kandidat agar scheduler memiliki retry tunggal, belum dipakai pada transfer produk. [TERVERIFIKASI-KODE] TDLib `11e254af695060d8890024dd7faa1cc2d6685ef8`, [`td/generate/scheme/td_api.tl:10323–10410`](https://github.com/tdlib/td/blob/11e254af695060d8890024dd7faa1cc2d6685ef8/td/generate/scheme/td_api.tl#L10323-L10410) mendeklarasikan direktori DB/kunci, auth nomor/kode/2FA/bot; [12668–12685](https://github.com/tdlib/td/blob/11e254af695060d8890024dd7faa1cc2d6685ef8/td/generate/scheme/td_api.tl#L12668-L12685) mendeklarasikan rentang unduh dan upload tingkat file, bukan kontrol `SaveBigFilePart` dari aplikasi. Belum ada SDK/perangkat yang mengeksekusi API itu di proyek ini.


## Runtime, loopback dan FFI — bukti pertama

[HASIL-CI] [Run 49074758723](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49074758723), `97a3ea9`: keempat job HTTP lulus fixture Linux yang sama (`GET`, `HEAD`, rentang tertutup/terbuka/suffix, `416`, token fixture terikat file, penghentian listener) dan lintas-link Android arm64 (ELF LOAD ≥16 KiB). Ini bukan tes pemutar, benchmark beban, atau tes kapasitas cache produksi.

| HTTP | Tokio satu thread | Tokio dua worker |
|---|---:|---:|
| Axum `0.8.9` | 1.049.016 byte | 1.171.040 byte |
| Hyper `1.13.1` langsung | 855.224 byte | 973.968 byte |

[HASIL-CI] Job UniFFI pertama mencapai tahap bindgen lalu gagal, tanpa artefak hasil. [TERVERIFIKASI-KODE] UniFFI `39baae76c21fc47603f890d702072254592f7dd8` [membaca tabel simbol ELF](https://github.com/mozilla/uniffi-rs/blob/39baae76c21fc47603f890d702072254592f7dd8/uniffi_bindgen/src/macro_metadata/extract.rs#L38-L59); probe pertama memakai `strip = "symbols"`. Percobaan berikutnya menyimpan simbol untuk bindgen, memisahkan tahap diagnosis, dan melakukan strip setelah generasi. Kotlin yang tergenerasi belum berarti pemanggilan JNA, R8, atau pembatalan Kotlin→Rust berhasil.

[HASIL-CI] [Run 49075016320](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49075016320), `eacfeb5`: empat job HTTP juga lulus cache payload 4 byte (hit/eviksi, payload lebih besar tidak disimpan) dan pembatalan lease sumber palsu di kedua runtime. Uji pembatalan adalah alur task sintetis, tidak membuktikan propagasi dari disconnect pemutar.

| HTTP | Tokio satu thread | Tokio dua worker | Artefak (satu / dua) |
|---|---:|---:|---|
| Axum | 1.077.864 byte | 1.193.728 byte | `16660155253` / `16659806202` |
| Hyper langsung | 875.408 byte | 1.000.728 byte | `16658998648` / `16659681815` |

[HASIL-CI] Job FFI [150956902468](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49075016320/job/150956902468) **success**: bindgen `0.33.0` menghasilkan entry `suspend` dan binding JNA dari ELF arm64; artefak `f2-ffi` ID `16659289455`. `.so` stripped UniFFI **378.384 byte**, referensi JNI C minimal **3.832 byte**, keduanya ELF ≥16 KiB dan `NEEDED libdl.so,libc.so`. Ini biaya dua fixture berbeda, bukan ukuran dua aplikasi atau rekomendasi mengganti UniFFI dengan JNI. Percobaan ini belum menjalankan Kotlin/JNA.

**Default desain:** Axum HTTP/1 dengan Tokio current-thread dan worker blocking terbatas secara terpisah. Ukuran probe Axum current-thread sekitar 202 KB di atas Hyper langsung, tetapi abstraksi routing/serving mengurangi lifecycle HTTP khusus yang harus dipelihara; perbandingan ini tidak mengukur kapasitas concurrency kedua server. Upgrade ke dua worker hanya dengan bukti beban perangkat; tidak ada angka RAM/latensi dari pemilihan ini.

## Kebijakan offline dan platform

[HASIL-CI] Job `cooldown` [150956346464](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49074840826/job/150956346464), `c46b656`, lulus host dan link ELF arm64 16 KiB (**314.736 byte**). Fake transport mengirim 901 detik; waktu virtual mundur dan waktu sebelum batas tidak mengonsumsi respons berikutnya. Simulasi restart menyalin nilai deadline, bukan uji SQLite, tabrakan akun/channel, atau reboot Android.

[DARI-DOKUMENTASI] [Android Keystore](https://developer.android.com/privacy-and-security/keystore#SecurityFeatures) memisahkan kunci non-ekspor dari material aplikasi, tetapi jaminan hardware bergantung perangkat. [Network Security Configuration](https://developer.android.com/privacy-and-security/security-config) mendokumentasikan CA platform dan cleartext per domain; Rust TLS tidak dianggap otomatis mewarisi kebijakan itu. [`DnsResolver`](https://developer.android.com/reference/android/net/DnsResolver) memiliki query async/cancel pada API yang mendukungnya; jangan jadikan syarat tanpa jalur API 26. Rencana tes perangkat: wrap/unwrap tanpa secret nyata, gagal dengan kunci invalid, CA tidak tepercaya ditolak, serta resolusi dan pembatalan saat jaringan berpindah. Belum ada eksekusi perangkat.

[HASIL-CI] Job librqbit [150956346651](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49074840826/job/150956346651), `c46b656` **success**, `f2-torrent` ID `16659422963`: metadata sintetis `list_only` menerima file `0`, menolak indeks `1`, dan tidak menulis payload. DHT, listener, tracker, dan LSD dinonaktifkan. Executable arm64 **11.008.344 byte**, ELF LOAD ≥16 KiB, `NEEDED libdl.so,libm.so,libc.so`. Tidak ada transfer atau bukti kuota disk.

[HASIL-CI] Pembanding libtorrent [150957051652](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49075062314/job/150957051652), `5b3b455`, **success**, `f2-libtorrent` ID `16659851802`: parser C++ menerima fixture yang sama dan membaca satu file/satu byte tanpa menjalankan swarm. `.so` stripped **4.810.504 byte**, ELF LOAD ≥16 KiB, `NEEDED libdl.so,libm.so,libc.so`. Pin libtorrent `87b77c039e98200e0e7625ddc5bdc55b44c7f2c1`, submodule `try_signal` `105cce59972f925a33aa6b1c3109e4cd3caf583d`; Boost header versi runner dicatat di artefak. File executable librqbit dan `.so` metadata libtorrent punya fitur berbeda (antara lain TLS/DHT/WebTorrent dimatikan pada libtorrent); bukan peringkat ukuran APK. Tidak ada bukti download/cancel atau hard quota. **Torrent produk tetap nonaktif; pertahankan librqbit sebagai kandidat Rust** dan periksa kuota serta pembatalan sebelum mengaktifkan fitur.

## Eksekusi Kotlin/JNA dan R8

[HASIL-CI] [Run 49075453448](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49075453448), `d197471`, **success**, `f2-kotlin-ffi` ID `16660450313`. Kotlin yang dihasilkan dari arm64 ELF dikompilasi dan dijalankan di Linux/JVM terhadap `.so` host dari crate yang sama via JNA 5.19.1; result/invalid bounds dan empat pembatalan suspend melepaskan lease Rust. Fixture dengan operasi tambahan menghasilkan `.so` arm64 **385.016 byte**. Tidak ada eksekusi Android, uji provider jaringan, atau pembuktian isolasi panic pada semua boundary.

[HASIL-CI] [Run 49075562281](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49075562281), `ef3cd20`, **success**, `f2-kotlin-ffi` ID `16660326373`: APK fixture minified mempertahankan dua nama kelas direct-binding, debug signed, arm64 saja, ZIP dan ELF ≥16 KiB. Pustaka yang diekstrak dari APK: `libprobe_ffi.so` **385.016 byte** dan JNA `libjnidispatch.so` **176.520 byte**. Artefak hanya laporan/binding, bukan APK distribusi. Tidak membuktikan R8/JNA pada runtime Android. Validasi runtime ARM64, perangkat fisik dan sesi Telegram nyata tetap terpisah.


## Bukti platform di emulator

[HASIL-CI] [Run 49078005280](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49078005280), `5f33729`, **success**, `f2-platform-report` ID `16661051184`. Instrumentation Android API 35 pada AVD x86_64 menguji AES/GCM AndroidKeyStore (roundtrip, kunci non-ekspor, tag yang dirusak ditolak), resolusi `localhost` dan penolakan sertifikat sintetis tak tepercaya oleh trust manager bawaan. Fixture Kotlin tidak punya pustaka native, izin internet, atau artefak APK publik. Ini bukan uji DNS eksternal, handshake TLS, ARM64 JNA runtime, perangkat API 26 atau perangkat fisik. Gerbang **G-F2 offline** mencakup pemilihan kandidat dan fallback torrent nonaktif; uji perangkat tertunda ke integrasi F4, tanpa pelonggaran kepatuhan Telegram.
