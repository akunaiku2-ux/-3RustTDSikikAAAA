# Toolchain bootstrap

- Rust `1.100.1`: [rilis Rust](https://github.com/rust-lang/rust/releases/tag/1.100.1); target `aarch64-linux-android`, linker NDK API 26.
- [Runner Ubuntu 24.04](https://github.com/actions/runner-images/blob/main/images/ubuntu/Ubuntu2404-Readme.md): JDK 17, NDK 29.0.14206865, build-tools 37.0.0 dan SDK Android 37. [Penyiapan SDK API 37](https://developer.android.com/about/versions/17/setup-sdk) dan [kompatibilitas AGP 9.3](https://developer.android.com/build/releases/agp-9-3-0-release-notes) dibaca; minor SDK yang lebih baru tidak otomatis menjadi target SDK integer baru.
- AGP 9.5.3 (lihat `android/app/build.gradle.kts`) menyertakan Kotlin bawaan. F5 menambahkan plugin `org.jetbrains.kotlin.plugin.compose` 2.4.21 di blok plugins tingkat atas `android/build.gradle.kts` agar Gradle menyelaraskan KGP bawaan ke versi itu (mekanisme yang didokumentasikan AGP 9 untuk plugin Kotlin ≥2.2.10), plus Compose BOM `2026.09.00` (Compose 1.12.1 pada compileSdk 37), `androidx.activity:activity-compose` 1.13.0, dan `org.jetbrains.kotlinx:kotlinx-coroutines-android` 1.11.0. [Gradle 9.7.1](https://github.com/gradle/gradle-distributions/releases/tag/v9.7.1) diunduh di CI dan diperiksa terhadap SHA-256 dari metadata aset GitHub. Belum ada wrapper JAR di Git.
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

## Dependency download resilience (CI)

- Maven Central rate-limits the shared IP addresses of GitHub-hosted runners (HTTP 429,
  later 403). [DARI-DOKUMENTASI] [Maven Central's 429 FAQ](https://central.sonatype.org/faq/429-error/)
  says retries make the limit worse, so the fix is to download less of it:
  `ci/gradle/maven-central-mirror.gradle` is an init script copied into the job's
  `GRADLE_USER_HOME/init.d` by `ci/run-android-gradle.sh`. It rewrites every Maven Central
  repository URL to Google's documented mirror
  (`https://maven-central.storage-download.googleapis.com/maven2/`), keeps Maven Central
  last for files the mirror has not copied yet (the mirror lags up to about a day), and
  puts both ahead of the Gradle Plugin Portal, which redirects to Central for what it does
  not host. Same coordinates, same artifacts, no project file changed.
- [DARI-SUMBER-GRADLE] Gradle itself retries 408/429/5xx on repository requests through
  `ErrorHandlingModuleComponentRepository`, keyed by
  `org.gradle.internal.repository.max.tentatives` (default 3) and
  `org.gradle.internal.repository.initial.backoff` (default 1000 ms, doubling).
  `android/gradle.properties` raises them to 6 attempts from 2000 ms (about a minute),
  so a short burst is ridden out before `ci/run-android-gradle.sh`'s single job-level retry.
- If a repository failure still persists after both, the script exits 75 with an explicit
  "re-run this job" annotation instead of presenting infrastructure noise as a test failure.
