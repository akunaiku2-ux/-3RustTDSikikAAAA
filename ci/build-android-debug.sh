#!/usr/bin/env bash
set -Eeuo pipefail

stage=runner-tools
trap 'printf "::error title=Android build::Stage %s failed (line %s, exit %s)\n" "$stage" "$LINENO" "$?"' ERR

: "${ANDROID_HOME:?Android SDK is required}"
ndk="$ANDROID_HOME/ndk/29.0.14206865/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/aarch64-linux-android26-clang"
export CC_aarch64_linux_android="$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"
export AR_aarch64_linux_android="$ndk/llvm-ar"
export JAVA_HOME="$JAVA_HOME_17_X64"
export PATH="$JAVA_HOME/bin:$PATH"

test -x "$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"
test -x "$JAVA_HOME/bin/java"
stage=rust-target
rustup target add aarch64-linux-android
stage=rust-build
cargo build --locked --release --lib --target aarch64-linux-android
stage=stage-native-library
install -Dm644 target/aarch64-linux-android/release/libtg_core.so \
    android/app/build/rust-libs/arm64-v8a/libtg_core.so

stage=generate-kotlin
cargo run --locked --release -p tg-core --features bindgen --bin tgcloud-bindgen -- generate \
    --language kotlin --no-format --metadata-no-deps --out-dir android/app/build/rust-kotlin \
    "$PWD/target/aarch64-linux-android/release/libtg_core.so"
# Verify the generated API is where the handwritten call expects it.
grep -REq '^package uniffi\.tg_core$' android/app/build/rust-kotlin
grep -REq 'suspend fun[[:space:]]+`?prepareLocalStorage`?' android/app/build/rust-kotlin

version=9.7.1
sha256=acd53f1edaf02f1a8ff99879f8a34b302661a057d9b063ae9e35b552f804d20a
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
stage=bridge-artifacts
bash ci/stage-android-bridge.sh "$work"
archive="$work/gradle.zip"
stage=download-gradle
curl --fail --silent --show-error --location --retry 2 --max-time 120 \
    "https://github.com/gradle/gradle-distributions/releases/download/v$version/gradle-$version-bin.zip" \
    --output "$archive"
stage=verify-gradle
printf '%s  %s\n' "$sha256" "$archive" | sha256sum --check --status
unzip -q "$archive" -d "$work"
stage=gradle
log="$work/gradle.log"
if ! "$work/gradle-$version/bin/gradle" --console=plain --no-daemon --project-dir android \
    :app:assembleDebug :app:lintDebug :app:testDebugUnitTest 2>&1 | tee "$log"; then
    # This job has no secret inputs. Keep the exception summary short and strip locators/tokens.
    python3 ci/gradle-diagnostic.py "$log"
    false
fi
