#!/usr/bin/env bash
set -Eeuo pipefail

: "${ANDROID_HOME:?Android SDK is required}"
: "${JAVA_HOME_17_X64:?JDK 17 is required}"
scratch=${1:?scratch directory}
lib=${2:?linked arm64 UniFFI library}
kotlin=${3:?generated Kotlin directory}
coroutines=${4:?verified Kotlin distribution coroutines jar}
export JAVA_HOME="$JAVA_HOME_17_X64"
export PATH="$JAVA_HOME/bin:$PATH"
stage=android-probe-setup
trap 'printf "::error title=F2 Android FFI::Stage %s failed (exit %s)\n" "$stage" "$?"' ERR

root=$PWD
src=spikes/net-ffi/android-probe
project="$scratch/android-probe"
app="$project/app"
mkdir -p "$app/libs" "$app/src/main/java"
cp android/settings.gradle.kts "$project/settings.gradle.kts"
cp "$src/build.gradle.kts" "$src/bridge.pro" "$app/"
cp "$src/AndroidManifest.xml" "$app/src/main/AndroidManifest.xml"
cp "$src/ProbeActivity.kt" "$app/src/main/java/"
cp -R "$kotlin/." "$app/src/main/java/"
install -Dm644 "$lib" "$app/src/main/jniLibs/arm64-v8a/libprobe_ffi.so"
cp "$coroutines" "$app/libs/kotlinx-coroutines-core-jvm.jar"

stage=android-binaries
curl --fail --silent --show-error --location --retry 2 --max-time 120 \
    --header 'Accept: application/vnd.github.raw+json' --output "$app/libs/jna.aar" \
    'https://api.github.com/repos/java-native-access/jna/contents/dist/jna.aar?ref=1a91122853f6ab6f1fb2a4a284a6cf2ed8af0a4d'
version=9.7.1
curl --fail --silent --show-error --location --retry 2 --max-time 120 \
    "https://github.com/gradle/gradle-distributions/releases/download/v$version/gradle-$version-bin.zip" \
    --output "$scratch/gradle.zip"
printf 'b57125cb7d16253f0d65a80f7d3a4c3664effa711b8bdbb7f87fb572ce1624ed  %s\n' "$app/libs/jna.aar" | sha256sum --check
printf 'acd53f1edaf02f1a8ff99879f8a34b302661a057d9b063ae9e35b552f804d20a  %s\n' "$scratch/gradle.zip" | sha256sum --check
unzip -q "$scratch/gradle.zip" -d "$scratch"

stage=android-r8-build
log="$scratch/gradle.log"
if ! "$scratch/gradle-$version/bin/gradle" --console=plain --no-daemon --project-dir "$project" \
    :app:assembleDebug 2>&1 | tee "$log"; then
    python3 ci/gradle-diagnostic.py "$log"
    false
fi
mapping="$app/build/outputs/mapping/debug/mapping.txt"
grep -F 'uniffi.probe_ffi.UniffiLib -> uniffi.probe_ffi.UniffiLib:' "$mapping"
grep -F 'uniffi.probe_ffi.IntegrityCheckingUniffiLib -> uniffi.probe_ffi.IntegrityCheckingUniffiLib:' "$mapping"

stage=android-apk-layout
apk="$app/build/outputs/apk/debug/app-debug.apk"
tools="$ANDROID_HOME/build-tools/37.0.0"
"$tools/zipalign" -c -P 16 -v 4 "$apk"
"$tools/apksigner" verify --min-sdk-version 26 "$apk"
unzip -Z1 "$apk" | awk '/^lib\// && !/\/$/' | LC_ALL=C sort > "$scratch/native-entries"
printf '%s\n' lib/arm64-v8a/libjnidispatch.so lib/arm64-v8a/libprobe_ffi.so | diff - "$scratch/native-entries"
report=android-r8-report.md
printf '# F2 minified Android bridge fixture\n\n- APK: %s bytes, debug signed, arm64 only, ZIP 16 KiB.\n' \
    "$(stat -c '%s' "$apk")" > "$report"
for name in jnidispatch probe_ffi; do
    so="$scratch/lib${name}.so"
    unzip -p "$apk" "lib/arm64-v8a/lib${name}.so" > "$so"
    # Keep the existing UniFFI link evidence as a distinct measurement.
    (
        cd "$scratch"
        bash "$root/spikes/f2/measure-elf.sh" "$name-in-apk" "$so"
    )
    cat "$scratch/spike-report.md" >> "$report"
done
printf -- '- R8 preserved the two direct-binding class names; no Android execution.\n' >> "$report"
cat "$report" >> "$GITHUB_STEP_SUMMARY"
printf '::notice title=F2 Android APK::R8 + JNA arm64 build, ELF/ZIP 16 KiB and debug signature passed\n'
