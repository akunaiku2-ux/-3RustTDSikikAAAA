# Observasi desain awal — baseline F1

Sumber: [DrKLO/Telegram `4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7`](https://github.com/DrKLO/Telegram/tree/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7). Hanya fakta terukur; bukan jadwal adopsi kode/aset atau klaim visual perangkat.

| Peran | Fakta / status | Bukti |
|---|---|---|
| Bilah atas tanpa inset | [DIAMATI-REFERENSI] Ponsel 56 dp potret dan 48 dp bila layar lebih lebar dari tinggi; tablet 58 dp. | [`ActionBar.java:2112–2120`](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/ActionBar/ActionBar.java#L2112-L2120) |
| Daftar ruang | [DIAMATI-REFERENSI] Basis baris dua/tiga baris teks: 70/76 dp. Pemisah dan tag dapat menambah tinggi; bukan tinggi tetap semua baris. | [`DialogCell.java:175–176`](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/Cells/DialogCell.java#L175-L176), [1084](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/Cells/DialogCell.java#L1084) |
| Judul dan pratinjau daftar | [DIAMATI-REFERENSI] Ukuran paint 17/16 dalam dp pada mode dua baris; 16/15 pada konfigurasi tiga baris yang diamati. TG Cloud akan memakai sp agar skala font aksesibel; kesetaraan visual belum diuji. | [`DialogCell.java:1311–1319`](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/Cells/DialogCell.java#L1311-L1319) |
| Palet default rujukan | [DIAMATI-REFERENSI] Latar `#FFFFFF`, pemisah `#D9D9D9`, nama daftar `#1A1D21`, pratinjau `#75787A`. Ini nilai default di sumber, bukan hasil pengukuran perangkat. | [`ThemeColors.java:79`](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/ActionBar/ThemeColors.java#L79), [136](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/ActionBar/ThemeColors.java#L136), [237–242](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/ui/ActionBar/ThemeColors.java#L237-L242) |

Belum terverifikasi: seluruh state Day/Night, kontras akhir, bobot dan leading, padding/radius/ripple, pola gerak, perbedaan mode perangkat, komponen input, sheet/drawer, dan pemutar. Tidak ada screenshot rujukan atau aset eksternal disimpan.

## Kandidat tema Day dan Night

[DIAMATI-REFERENSI] Aset tema dibaca sebagai fakta warna (ARGB → hex), tidak disalin ke repo. `Day` file tidak mencantumkan latar umum dalam pencarian ini; putih disebut di baris *palet default* di atas, bukan di file Day.

| Peran | Day | Night |
|---|---|---|
| Bilah atas | `#FFFFFF` | `#232326` |
| Teks utama umum | `#333333` | `#FFFFFF` |
| Teks sekunder umum | `#808384` | `#6EFFFFFF` (ARGB; komposit bergantung latar) |
| Aksen teks | `#238AE3` | `#64B5EF` |
| Pemisah | `#E6E6E6` | `#000000` |
| Latar konten | Belum teramati pada file Day | `#181819` |

Bukti: [`day.attheme:49–59`](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/assets/day.attheme#L49-L59), [121](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/assets/day.attheme#L121), [210–213](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/assets/day.attheme#L210-L213); [`night.attheme:88–101`](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/assets/night.attheme#L88-L101), [199–235](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/assets/night.attheme#L199-L235), [355–361](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/assets/night.attheme#L355-L361). Kontras diuji pada warna akhir; jangan memaksakan warna yang tidak dapat dibaca.

## Token F5 — bootstrap Compose (14 Des 2026)

| Peran | Nilai | Bukti |
|---|---|---|
| Latar aplikasi | Day `#FFFFFF`; Night `#181819` | [DIAMATI-REFERENSI] palet default `ThemeColors.java:79`; `night.attheme:199–235` |
| Teks utama | Day `#333333`; Night `#FFFFFF` | [DIAMATI-REFERENSI] `day.attheme:49–59`; `night.attheme:88–101` |
| Teks sekunder | Day `#808384`; Night `#7C7C7C` (komposit `#6EFFFFFF` di atas `#181819`) | [DIAMATI-REFERENSI] `day.attheme:121`; `night.attheme:199–235` |
| Aksen | Day `#238AE3`; Night `#64B5EF` | [DIAMATI-REFERENSI] `day.attheme:210–213`; `night.attheme:355–361` |
| Label tombol aksen | Day `#FFFFFF`; Night `#181819` | [HIPOTESIS] kontras malam; jadwal putaran parity |
| Pemisah | Day `#E6E6E6`; Night `#000000` | [DIAMATI-REFERENSI] tabel palet awal |
| Judul / badan / kap | 17sp Medium / 16sp / 14sp; leading 22/22/18sp | [DIAMATI-REFERENSI] ukuran 17/16 dari `DialogCell.java:1311–1319`; bobot, leading, dan 14sp [HIPOTESIS] |
| Aksi tombol | 15sp Medium | [HIPOTESIS] |
| Tombol aksi | tinggi minimum 48dp, radius 10dp, padding 24×12dp, alpha tekan 0.8, non-aktif 0.5 | [HIPOTESIS]; 48dp mengikuti target sentuh 19.11 |
| Padding konten layar | 24dp | [HIPOTESIS] dipertahankan dari layar bootstrap platform sebelumnya; bukan nilai Telegram |
| Ikon judul | 64dp | [HIPOTESIS] |
| Ripple | belum dipasang; alpha tekan pengganti sementara | DECISION_LOG 14 Des 2026; artefak ripple yang cocok dengan BOM ditinjau pada putaran parity |
