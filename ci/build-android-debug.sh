#!/usr/bin/env bash
set -euo pipefail

: "${ANDROID_HOME:?Android SDK is required}"
ndk="$ANDROID_HOME/ndk/29.0.14206865/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/aarch64-linux-android26-clang"
export JAVA_HOME="$JAVA_HOME_17_X64"
export PATH="$JAVA_HOME/bin:$PATH"

rustup target add aarch64-linux-android
cargo build --locked --release --target aarch64-linux-android
install -Dm644 target/aarch64-linux-android/release/libtg_core.so \
    android/app/build/rust-libs/arm64-v8a/libtg_core.so

version=9.7.1
sha256=acd53f1edaf02f1a8ff99879f8a34b302661a057d9b063ae9e35b552f804d20a
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
archive="$work/gradle.zip"
curl --fail --silent --show-error --location --retry 2 --max-time 120 \
    "https://github.com/gradle/gradle-distributions/releases/download/v$version/gradle-$version-bin.zip" \
    --output "$archive"
printf '%s  %s\n' "$sha256" "$archive" | sha256sum --check --status
unzip -q "$archive" -d "$work"
"$work/gradle-$version/bin/gradle" --no-daemon --project-dir android :app:assembleDebug :app:lintDebug :app:testDebugUnitTest
