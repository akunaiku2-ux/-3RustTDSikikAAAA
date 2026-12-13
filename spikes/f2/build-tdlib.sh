#!/usr/bin/env bash
set -Eeuo pipefail

stage=runner-tools
trap 'printf "::error title=TDLib spike::Stage %s failed (exit %s)\n" "$stage" "$?"' ERR
: "${ANDROID_HOME:?Android SDK is required}"
export ANDROID_NDK_ROOT="$ANDROID_HOME/ndk/29.0.14206865"
ndk="$ANDROID_NDK_ROOT/toolchains/llvm/prebuilt/linux-x86_64/bin"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
if ! command -v gperf >/dev/null; then
    sudo apt-get update -qq
    sudo apt-get install -y -qq --no-install-recommends gperf
fi

fetch_source() {
    local repo=$1 sha=$2 dest=$3
    git init -q "$dest"
    git -C "$dest" fetch -q --depth=1 "https://github.com/$repo.git" "$sha"
    git -C "$dest" checkout -q --detach FETCH_HEAD
    test "$(git -C "$dest" rev-parse HEAD)" = "$sha"
}

stage=fetch-sources
fetch_source openssl/openssl 938b2b47eb2a7c2d12fd0f23aa14b560249883ca "$work/openssl"
fetch_source tdlib/td 11e254af695060d8890024dd7faa1cc2d6685ef8 "$work/td"

# Generate TL using host tools (never attempt to execute Android build output).
stage=generate-tdlib-schema
source="$work/td/example/android"
cmake -S "$source" -B "$work/host" -G Ninja -DTD_ANDROID_JSON=ON -DTD_GENERATE_SOURCE_FILES=ON
cmake --build "$work/host" --parallel 2

stage=build-openssl-arm64
(
    cd "$work/openssl"
    export PATH="$ndk:$PATH"
    perl ./Configure android-arm64 -D__ANDROID_API__=26 no-shared no-tests \
        --libdir=lib --prefix="$work/openssl-install"
    make -s -j2 build_libs
    make -s install_dev
)

stage=build-tdjson-arm64
cmake -S "$source" -B "$work/android" -G Ninja -DTD_ANDROID_JSON=ON \
    -DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK_ROOT/build/cmake/android.toolchain.cmake" \
    -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-26 -DANDROID_STL=c++_static \
    -DOPENSSL_ROOT_DIR="$work/openssl-install" -DOPENSSL_USE_STATIC_LIBS=ON \
    -DCMAKE_BUILD_TYPE=RelWithDebInfo '-DCMAKE_SHARED_LINKER_FLAGS=-Wl,-z,max-page-size=16384'
cmake --build "$work/android" --target tdjson --parallel 2

stage=link-tdjson-c-abi
lib="$work/android/td/libtdjson.so"
"$ndk/llvm-strip" --strip-unneeded "$lib"
"$ndk/aarch64-linux-android26-clang" -I"$work/td" -I"$work/android/td" \
    spikes/f2/tdjson-offline.c -L"${lib%/*}" -ltdjson -o "$work/probe-tdjson"
stage=android-elf
bash spikes/f2/measure-elf.sh tdjson "$lib"
