# Kontribusi

Build dan tes hanya di GitHub Actions. Buat perubahan kecil dan gunakan Conventional Commits. Perubahan workflow harus direview pemilik. Jangan komit APK, pustaka native, kunci, kode GPL rujukan, maupun aset Telegram.

**Kode ramping:** mulai dari solusi yang sudah ada; buat abstraksi bila ada kebutuhan nyata. Hapus kode mati yang terbukti, bukan titik masuk FFI/refleksi yang tak terlihat. Pertahankan gerbang format, lint, tes dan ukuran. Validasi jaringan, berkas, deserialisasi, dan FFI; runtime Rust tanpa `unwrap`/`expect`, Kotlin tanpa `!!`. Pakai bukti CI untuk klaim build, dan perangkat nyata untuk klaim perilaku pengguna.
