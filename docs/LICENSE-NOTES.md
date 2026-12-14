# Lisensi rujukan

Dibaca dari file lisensi aktual. SHA juga dipin di `ci/references.tsv`. Tidak ada kode atau aset yang diadaptasi pada F0.

| Repo | Bukti [TERVERIFIKASI-KODE] | Kebijakan |
|---|---|---|
| tgdrive/teldrive | [Pohon 49b58a66829fd987433ce75fb72fa471612b8278](https://github.com/tgdrive/teldrive/tree/49b58a66829fd987433ce75fb72fa471612b8278): tidak ada file LICENSE/COPYING dalam daftar path terlacak (tidak ada rentang baris untuk file yang tidak ada). | Lisensi pin ini belum terbukti; perilaku saja. |
| Mahmud0808/TeleDrive | [`ad345cb46954c7a4befa7f3f29ccbd461e258b8e:LICENSE:2–4`](https://github.com/Mahmud0808/TeleDrive/blob/ad345cb46954c7a4befa7f3f29ccbd461e258b8e/LICENSE#L2-L4): Apache-2.0. | Adaptasi hanya setelah tinjau file/komponen yang tepat, atribusi dan tes. |
| daveragos/telegrive | [`ff6e448425e2beddd60833458963ae0be01b7d6c:LICENSE:1–6`](https://github.com/daveragos/telegrive/blob/ff6e448425e2beddd60833458963ae0be01b7d6c/LICENSE#L1-L6): GPLv3. | Clean-room. |
| AKS-Labs/CloudGallery | [`9a55b2f5f253420cbd09f581263020f88bd1e24c:LICENSE:1–6`](https://github.com/AKS-Labs/CloudGallery/blob/9a55b2f5f253420cbd09f581263020f88bd1e24c/LICENSE#L1-L6): GPLv3; [`LICENSE-APACHE-2.0.md:2–9`](https://github.com/AKS-Labs/CloudGallery/blob/9a55b2f5f253420cbd09f581263020f88bd1e24c/LICENSE-APACHE-2.0.md#L2-L9) mencatat turunan Whitehole, bukan lisensi permisif untuk seluruh repo. | Clean-room. |
| caamer20/Telegram-Drive | [`e73f676f09a9e8ad6c406050ecdedb63770557d5:LICENSE:1–6`](https://github.com/caamer20/Telegram-Drive/blob/e73f676f09a9e8ad6c406050ecdedb63770557d5/LICENSE#L1-L6): GPLv3. | Clean-room; tidak merencanakan kompatibilitas TDENC2 tanpa persetujuan pengguna. |
| DrKLO/Telegram | [`4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7:LICENSE:1–7`](https://github.com/DrKLO/Telegram/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/LICENSE#L1-L7): teks GPLv2. | Hanya fakta desain; tidak ada kode, merek, string atau aset yang diadopsi. |

## Dependensi inti F3

- rusqlite `0.44.0`: [lisensi MIT pada pin](https://github.com/rusqlite/rusqlite/blob/2bf39cdd95c32d5eb83dd98acda531ac9acbd1b4/LICENSE#L1-L20), [salinan penuh](licenses/rusqlite-MIT.txt). Hanya opsi `bundled`; SQLite bawaan dan transitif masih harus diinventarisasi untuk distribusi.
- RustCrypto sha2 `0.10.9`: [Cargo.toml pada pin](https://github.com/RustCrypto/hashes/blob/82c36a428f8d6f05f3bfccdedb243e9d1f85359d/sha2/Cargo.toml#L1-L14), [MIT](licenses/sha2-MIT.txt) atau [Apache-2.0](licenses/sha2-APACHE.txt). Hash integritas, bukan enkripsi; tanpa fitur `asm` opsional.

## Android bridge F4

- UniFFI `0.33.0`, upstream [MPL-2.0 at the pinned source](https://github.com/mozilla/uniffi-rs/blob/39baae76c21fc47603f890d702072254592f7dd8/LICENSE), [full text](licenses/uniffi-MPL-2.0.txt). Generator and runtime are unmodified; runtime source pinned separately for distribution compliance. No license-grant claim for transitives.
- JNA `5.19.1`, pinned [dual license](https://github.com/java-native-access/jna/blob/1a91122853f6ab6f1fb2a4a284a6cf2ed8af0a4d/LICENSE), Apache-2.0 option, [license declaration](licenses/jna-LICENSE.txt) and [full text](licenses/jna-Apache-2.0.txt). The AAR comes from the exact F2 pin and is verified with SHA-256 before Gradle.
- Coroutine runtime: `org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0` from Maven Central, Apache-2.0 read at [upstream LICENSE.txt](https://github.com/Kotlin/kotlinx.coroutines/blob/master/LICENSE.txt) on 2026-12-14. The Kotlin-compiler extraction path was removed from `ci/stage-android-bridge.sh`; JNA staging is unchanged. Release still needs a versioned transitive inventory and notice coverage.
- Jetpack Compose/AndroidX (`androidx.compose:compose-bom` 2026.09.00, `androidx.activity:activity-compose` 1.13.0): Apache-2.0 read at [androidx LICENSE.txt](https://github.com/androidx/androidx/blob/main/LICENSE.txt) on 2026-12-14. Runtime dependencies only; no AndroidX source is adapted into this repository.
