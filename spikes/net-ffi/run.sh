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
