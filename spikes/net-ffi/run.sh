#!/usr/bin/env bash
set -Eeuo pipefail

probe=${1:?probe name}
stage=registry
trap 'printf "::error title=F2 probe::%s failed at %s (exit %s)\n" "$probe" "$stage" "$?"' ERR
: "${ANDROID_HOME:?Android SDK is required}"
root=$PWD
ndk="$ANDROID_HOME/ndk/29.0.14206865/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/aarch64-linux-android26-clang"
export CC_aarch64_linux_android="$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"
export AR_aarch64_linux_android="$ndk/llvm-ar"

if [[ "$probe" == ffi ]]; then
    cd spikes/net-ffi/ffi
    cargo generate-lockfile
    stage=android-link
    rustup target add aarch64-linux-android
    cargo build --locked --release --lib --target aarch64-linux-android
    lib="$PWD/target/aarch64-linux-android/release/libprobe_ffi.so"
    stage=bindgen-elf-metadata
    "$ndk/llvm-nm" --defined-only "$lib" > bindgen-symbols.txt
    grep -q 'UNIFFI_META_' bindgen-symbols.txt
    stage=bindgen-generate
    cargo run --locked --release --features bindgen --bin probe-bindgen -- generate \
        --language kotlin --no-format --metadata-no-deps --out-dir "$root/kotlin-probe" "$lib"
    stage=bindgen-kotlin-contract
    grep -REq 'suspend fun[[:space:]]+`?completedBytes`?' "$root/kotlin-probe"
    grep -REq 'com\.sun\.jna' "$root/kotlin-probe"
    "$ndk/llvm-strip" --strip-unneeded "$lib"
    stage=jni-reference
    "$CC_aarch64_linux_android" -O3 -shared -fPIC -Wl,-z,max-page-size=16384 \
        -Wl,--strip-all reference.c -o "$PWD/libprobe_jni.so"
    cp Cargo.lock "$root/spike-Cargo.lock"
    cd "$root"
    stage=android-elf
    bash spikes/f2/measure-elf.sh jni-reference spikes/net-ffi/ffi/libprobe_jni.so
    mv spike-report.md jni-report.md
    mv elf-layout.txt jni-elf-layout.txt
    bash spikes/f2/measure-elf.sh uniffi "$lib"
    exit 0
fi

case "$probe" in
    axum-current|hyper-current) features="${probe%-current}-server" ;;
    axum-multi|hyper-multi) features="${probe%-multi}-server,multi" ;;
    *) exit 2 ;;
esac
cd spikes/net-ffi/http
cargo generate-lockfile
stage=host
cargo clippy --locked --release --features "$features" -- -D warnings
cargo run --locked --release --features "$features"
printf '::notice title=F2 host::%s loopback fixture passed\n' "$probe"
stage=android-link
rustup target add aarch64-linux-android
cargo build --locked --release --features "$features" --target aarch64-linux-android
cp Cargo.lock "$root/spike-Cargo.lock"
cd "$root"
stage=android-elf
bash spikes/f2/measure-elf.sh "$probe" spikes/net-ffi/http/target/aarch64-linux-android/release/probe-http
