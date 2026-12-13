#!/usr/bin/env bash
set -Eeuo pipefail

candidate=${1:?candidate}
case "$candidate" in rusqlite|sqlx|grammers) ;; *) exit 2 ;; esac
stage=registry
trap 'printf "::error title=F2 Rust spike::%s failed at %s (exit %s)\n" "$candidate" "$stage" "$?"' ERR
project="spikes/f2/$candidate/Cargo.toml"
: "${ANDROID_HOME:?Android SDK is required}"
ndk="$ANDROID_HOME/ndk/29.0.14206865/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/aarch64-linux-android26-clang"
export CC_aarch64_linux_android="$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"
export AR_aarch64_linux_android="$ndk/llvm-ar"

# Bootstrap only in the isolated spike directory; the application remains --locked.
if [[ ! -f "${project%/*}/Cargo.lock" ]]; then
    cargo generate-lockfile --manifest-path "$project"
fi
stage=host
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
cargo clippy --manifest-path "$project" --release --locked -- -D warnings
cargo run --manifest-path "$project" --release --locked -- "$scratch/fixture.db"
printf '::notice title=F2 host::%s offline fixture passed\n' "$candidate"

stage=android-link
rustup target add aarch64-linux-android
cargo build --manifest-path "$project" --release --locked --target aarch64-linux-android
stage=android-elf
bash spikes/f2/measure-elf.sh "$candidate" "${project%/*}/target/aarch64-linux-android/release/probe-$candidate"
cp "${project%/*}/Cargo.lock" spike-Cargo.lock
