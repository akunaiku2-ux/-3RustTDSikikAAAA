# Keterbatasan

- F0 mencakup skeleton saja; belum ada login, transfer, bot, indeks, sinkronisasi, streaming, torrent, enkripsi atau UI Compose.
- APK debug bootstrap tersedia; belum ada APK rilis atau pengujian perangkat. Ukuran hasil CI tercatat di `PERFORMANCE.md`. Perangkat 32-bit tidak termasuk target; Android minimum API 26.
- Lihat `STATUS.md` untuk hasil build aktual. Potensi pembatasan akses channel dan akun ada di `COMPLIANCE.md`.
- F1 tidak membuktikan limits aktual provider atau stabilitas referensi di perangkat. Jangan menganggap angka konfigurasi upstream sebagai izin untuk menguji akun produksi; lihat `rea/SYNTHESIS.md`.
- Probe F2 memberi bukti host/lintas-target, bukan runtime Android, sesi MTProto, atau izin distribusi. Streaming fixture belum menguji Media3 dan disconnect. Torrent produk tetap nonaktif sampai transfer, kuota dan pembatalan dibuktikan.
