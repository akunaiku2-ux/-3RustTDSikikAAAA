# Toolchain bootstrap

- Rust `1.100.1`: [rilis Rust](https://github.com/rust-lang/rust/releases/tag/1.100.1); target `aarch64-linux-android`, linker NDK API 26.
- [Runner Ubuntu 24.04](https://github.com/actions/runner-images/blob/main/images/ubuntu/Ubuntu2404-Readme.md): JDK 17, NDK 29.0.14206865, build-tools 37.0.0 dan SDK Android 37. [Penyiapan SDK API 37](https://developer.android.com/about/versions/17/setup-sdk) dan [kompatibilitas AGP 9.3](https://developer.android.com/build/releases/agp-9-3-0-release-notes) dibaca; minor SDK yang lebih baru tidak otomatis menjadi target SDK integer baru.
- [AGP 9.3.3](https://developer.android.com/build/releases/agp-9-3-0-release-notes#fixed-issues-agp-9.3.3) menyertakan Kotlin bawaan; F0 tidak memerlukan plugin Compose. [Gradle 9.7.1](https://github.com/gradle/gradle-distributions/releases/tag/v9.7.1) diunduh di CI dan diperiksa terhadap SHA-256 dari metadata aset GitHub. Belum ada wrapper JAR di Git.
- GitHub Actions: [checkout v7.0.1](https://github.com/actions/checkout/releases/tag/v7.0.1), [upload-artifact v7.0.2](https://github.com/actions/upload-artifact/releases/tag/v7.0.2). Tag dan tanggal publikasi dicocokkan melalui GitHub; workflow menggunakan SHA penuh.

## F5 additions (Compose UI)

- [DARI-DOKUMENTASI] [AGP 9.0 built-in Kotlin](https://developer.android.com/build/migrate-to-built-in-kotlin):
  with AGP 9, `org.jetbrains.kotlin.android` must not be applied; only
  `org.jetbrains.kotlin.plugin.compose` is. This project pins that plugin at **2.4.21**
  (matching the `kotlin-compiler-2.4.21.zip` already verified by SHA-256 in the build).
- [DARI-DOKUMENTASI] [Compose setup](https://developer.android.com/develop/ui/compose/setup-compose-dependencies-and-compiler):
  Compose 1.12 (BOM **2026.09.00**) requires compileSdk 37; Compose 1.13 (BOM 2026.11.01)
  requires compileSdk 37.1. This project stays on 2026.09.00 with `compileSdk = 37`.
- `androidx.activity:activity-compose:1.13.0` and
  `androidx.lifecycle:lifecycle-viewmodel-compose:2.11.0` are pinned; both are the versions
  the Compose BOM 2026.09.00 series ships with (checked against the Compose mapping page).
- `org.jetbrains.kotlinx:kotlinx-coroutines-core:1.11.0` (stable, May 2026) is the single
  coroutines runtime. The previous hand-extracted jar from the kotlinc zip was removed after
  AGP reported duplicate classes.
- If any of these fail to resolve or a newer AGP forces another Kotlin version, the CI
  annotation `Kotlin compiler::…` names the exact error; record the change in DECISION_LOG.
