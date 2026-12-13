#!/usr/bin/env bash
set -Eeuo pipefail

probe=ffi
stage=registry
trap 'printf "::error title=F2 probe::%s failed at %s (exit %s)\n" "$probe" "$stage" "$?"' ERR
: "${ANDROID_HOME:?Android SDK is required}"
root=$PWD
ndk="$ANDROID_HOME/ndk/29.0.14206865/toolchains/llvm/prebuilt/linux-x86_64/bin"
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/aarch64-linux-android26-clang"
export CC_aarch64_linux_android="$CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER"
export AR_aarch64_linux_android="$ndk/llvm-ar"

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

# Host-only FFI execution. The Android linked library above is never loaded on Linux.
stage=host-kotlin-tools
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
curl --fail --silent --show-error --location --retry 2 \
    --output "$scratch/kotlin.zip" \
    https://github.com/JetBrains/kotlin/releases/download/v2.4.21/kotlin-compiler-2.4.21.zip
curl --fail --silent --show-error --location --retry 2 \
    --header 'Accept: application/vnd.github.raw+json' --output "$scratch/jna.jar" \
    'https://api.github.com/repos/java-native-access/jna/contents/dist/jna.jar?ref=1a91122853f6ab6f1fb2a4a284a6cf2ed8af0a4d'
(
    cd "$scratch"
    printf '%s\n' \
        '7cc140e76daf416a0424a5557f99afd7ca89ebd463ea1101261e3e01c33e75cd  kotlin.zip' \
        '4fb141dd8ef6b0585ffceea4bc49602fbc6312fa977e2c488794ea3e6aafecae  jna.jar' | sha256sum --check
    unzip -q kotlin.zip
)

stage=host-link
project=spikes/net-ffi/ffi
cargo clippy --locked --manifest-path "$project/Cargo.toml" --release --lib -- -D warnings
cargo build --locked --manifest-path "$project/Cargo.toml" --release --lib
stage=host-kotlin-compile
coroutines="$scratch/kotlinc/lib/kotlinx-coroutines-core-jvm.jar"
test -s "$coroutines"
classpath="$scratch/jna.jar:$coroutines"
mapfile -d '' generated < <(find "$root/kotlin-probe" -name '*.kt' -print0)
"$scratch/kotlinc/bin/kotlinc" "${generated[@]}" "$project/Smoke.kt" \
    -classpath "$classpath" -include-runtime -d "$scratch/smoke.jar"
stage=host-jna-execute
timeout 15s java "-Djna.library.path=$root/$project/target/release" \
    -classpath "$scratch/smoke.jar:$classpath" app.tgcloud.probe.SmokeKt
printf '::notice title=F2 host::Kotlin and JNA async call and lease cancellation passed on Linux\n'
printf -- '\n- Host: generated Kotlin executed via JNA; async completion and repeated cancellation passed.\n' \
    | tee -a spike-report.md >> "$GITHUB_STEP_SUMMARY"

stage=android-r8-probe
bash spikes/net-ffi/android-probe/run.sh "$scratch" "$lib" "$root/kotlin-probe" "$coroutines"
