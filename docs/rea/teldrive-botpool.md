# Teldrive: satu part, satu akun transport

[TERVERIFIKASI-KODE] Repo `tgdrive/teldrive` @ `49b58a66829fd987433ce75fb72fa471612b8278`:

| Topik | Temuan pada pin |
|---|---|
| Pemilihan | `internal/transfer/upload.go:187–201` membuat satu permintaan storage per part. `internal/telegramstore/gotd.go:93–157` menjalankan upload dan pengiriman dokumen dalam callback akun yang sama, dengan uploader ber-thread; bukan membagi satu part di antara bot. `internal/botgateway/runner.go:171–205,289–305` memilih kandidat least-loaded, dengan rotasi sebagai tie-break; `selector.go:26–47` counter per user/operasi, memori atau Postgres. |
| Sesi | `internal/botgateway/runner.go:218–266` memasang sesi akun bot dan membuka token hanya ketika auth diperlukan; kasus token dicabut dicatat/dinonaktifkan (`137–156`). Provisioner berjalan pada daftar channel yang ada dengan satu halaman maksimum 200 (`internal/botgateway/provisioner.go:29–42`). `internal/telegramstore/gotd.go:841–869,905–926` memakai akses akun pengguna, resolve peer dan promosi admin channel. |
| Unduh/DC | `internal/config/config.go:59` default `download-bots=0` (pengguna); bilangannya membatasi kandidat rotasi unduh. `internal/telegramstore/download_pool.go:99–156,212–248` lease dan reap client idle; `migrating_pool.go:42–100` meneruskan migrasi DC ke invoker target. |
| Rate limit | `internal/telegramstore/factory.go:116–128` memasang gotd flood waiter + retry; `retry.go:49–96,120–142` retry transient hanya untuk RPC yang dinilai aman dan menghormati cancel/deadline. Kode ini bukan bukti bahwa cooldown tersimpan per bot atau bahwa failover selalu terjadi sesudah FLOOD_WAIT. |
| Ukuran/enkripsi | `internal/uploads/service.go:21–30,128–136`: default 512 MiB **part objek**. `internal/telegramstore/gotd.go:22–32,93–116`: thread dan ukuran blok uploader terpisah. `internal/contentcrypto/cipher.go:14–28,203–242,297–353` secretbox record dan baca offset; `internal/transfer/upload.go:162–185` enkripsi opsional di pipeline part. Jangan menyalin format. |

**[HIPOTESIS]** TG Cloud memakai lease terbatas dan cooldown bertahan restart. Larang rotasi sebagai cara menerobos pembatasan akun/channel: bila cakupan rate limit tidak pasti, tahan pekerjaan terkait. Rujukan ini tidak membuktikan batas MTProto bot aktual, RAM/sesi, atau laju aman perangkat.
