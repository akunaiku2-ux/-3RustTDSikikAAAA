#!/usr/bin/env bash
set -Eeuo pipefail

stage=runner-tools
trap 'printf "::error title=libtorrent spike::Stage %s failed (exit %s)\n" "$stage" "$?"' ERR
: "${ANDROID_HOME:?Android SDK is required}"
ndk="$ANDROID_HOME/ndk/29.0.14206865"
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
if [[ ! -f /usr/include/boost/version.hpp ]]; then
    sudo apt-get update -qq
    sudo apt-get install -y -qq --no-install-recommends libboost-dev
fi
mkdir "$work/headers"
cp -a /usr/include/boost "$work/headers/"

fetch_source() {
    local repo=$1 sha=$2 dest=$3
    git init -q "$dest"
    git -C "$dest" fetch -q --depth=1 "https://github.com/$repo.git" "$sha"
    git -C "$dest" checkout -q --detach FETCH_HEAD
    test "$(git -C "$dest" rev-parse HEAD)" = "$sha"
}

stage=fetch-sources
libtorrent=87b77c039e98200e0e7625ddc5bdc55b44c7f2c1
try_signal=105cce59972f925a33aa6b1c3109e4cd3caf583d
fetch_source arvidn/libtorrent "$libtorrent" "$work/libtorrent"
test "$(git -C "$work/libtorrent" ls-tree HEAD deps/try_signal | cut -f 1 | cut -d ' ' -f 3)" = "$try_signal"
fetch_source arvidn/try_signal "$try_signal" "$work/libtorrent/deps/try_signal"

# Metadata-only cost; optional transport dependencies are excluded from both builds.
options=(
    -G Ninja -DCMAKE_BUILD_TYPE=Release "-DLIBTORRENT_SOURCE=$work/libtorrent"
    -DCMAKE_POLICY_DEFAULT_CMP0167=OLD -DBoost_NO_BOOST_CMAKE=ON
    "-DBoost_INCLUDE_DIR=$work/headers"
    -Dwebtorrent=OFF -Ddht=OFF -Di2p=OFF -DBUILD_SHARED_LIBS=ON
    -DCMAKE_DISABLE_FIND_PACKAGE_OpenSSL=ON -DCMAKE_DISABLE_FIND_PACKAGE_GnuTLS=ON
    -DCMAKE_DISABLE_FIND_PACKAGE_LibGcrypt=ON
)
stage=host
cmake -S spikes/offline-policy/libtorrent -B "$work/host" "${options[@]}"
cmake --build "$work/host" --target probe-libtorrent --parallel 2
"$work/host/probe-libtorrent"
printf '::notice title=F2 host::libtorrent synthetic metadata fixture passed\n'

stage=android-link
cmake -S spikes/offline-policy/libtorrent -B "$work/android" "${options[@]}" \
    -DCMAKE_TOOLCHAIN_FILE="$ndk/build/cmake/android.toolchain.cmake" \
    -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-26 -DANDROID_STL=c++_static \
    '-DCMAKE_SHARED_LINKER_FLAGS=-Wl,-z,max-page-size=16384'
cmake --build "$work/android" --target probe-libtorrent --parallel 2
lib=$(realpath -e "$work/android/libtorrent/libtorrent-rasterbar.so")
"$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-strip" --strip-unneeded "$lib"
stage=android-elf
bash spikes/f2/measure-elf.sh libtorrent "$lib"
printf 'libtorrent=%s\ntry_signal=%s\n' "$libtorrent" "$try_signal" > source-pins.txt
grep '^#define BOOST_LIB_VERSION' "$work/headers/boost/version.hpp" >> source-pins.txt
