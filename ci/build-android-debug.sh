#!/usr/bin/env bash
set -Eeuo pipefail

stage=runner-tools
trap 'printf "::error title=Android build::Stage %s failed (line %s, exit %s)\n" "$stage" "$LINENO" "$?"' ERR

: "${ANDROID_HOME:?Android SDK is required}"
ndk="$ANDROID_HOME/ndk/29.0.14206865/toolchains/llvm/prebuilt/linux-x86_64/bin"
# Only the isolated emulator job requests x86_64; the artifact job remains arm64.
abi=${TG_ANDROID_TEST_ABI:-arm64-v8a}
case "$abi" in
    arm64-v8a) target=aarch64-linux-android; target_env=AARCH64_LINUX_ANDROID ;;
    x86_64) target=x86_64-linux-android; target_env=X86_64_LINUX_ANDROID ;;
    *) echo 'Unsupported Android build ABI' >&2; exit 2 ;;
esac
tasks=(:app:assembleDebug :app:lintDebug :app:testDebugUnitTest :core-designsystem:testDebugUnitTest)
case "${TG_ANDROID_MINIFIED_SMOKE:-0}" in
    0) ;;
    1) [[ "$abi" == x86_64 ]]; tasks=(:app:assembleMinifiedSmoke) ;;
    *) echo 'Unsupported Android smoke build mode' >&2; exit 2 ;;
esac
case "${TG_ANDROID_BUILD_UPGRADE_FIXTURE:-0}" in
    0) ;;
    1) [[ "$abi" == x86_64 && ${TG_ANDROID_MINIFIED_SMOKE:-0} == 0 ]] ;;
    *) echo 'Unsupported Android upgrade fixture mode' >&2; exit 2 ;;
esac
linker="$ndk/$target"26-clang
target_key=${target//-/_}
export "CARGO_TARGET_${target_env}_LINKER=$linker"
export "CC_${target_key}=$linker"
export "AR_${target_key}=$ndk/llvm-ar"
export TG_ANDROID_TEST_ABI="$abi"
export JAVA_HOME="$JAVA_HOME_17_X64"
export PATH="$JAVA_HOME/bin:$PATH"
# Keep the Gradle home inside the job so the mirror init script and the dependency cache
# always belong to this run.
export GRADLE_USER_HOME="${GRADLE_USER_HOME:-$PWD/.gradle-user-home}"

test -x "$linker"
test -x "$JAVA_HOME/bin/java"
stage=rust-target
rustup target add "$target"
stage=rust-build
if ! cargo build --locked --release --lib --target "$target" 2>&1 | tee rust-android-build.log; then
    # Hosted logs may be unreachable for an agent; annotations are not.
    python3 ci/rust-diagnostic.py --blocks rust-android-build.log || true
    exit 1
fi
stage=stage-native-library
rm -rf -- android/app/build/rust-libs android/app/build/rust-kotlin
install -Dm644 "target/$target/release/libtg_core.so" \
    "android/app/build/rust-libs/$abi/libtg_core.so"

stage=generate-kotlin
cargo run --locked --release -p tg-core --features bindgen --bin tgcloud-bindgen -- generate \
    --language kotlin --no-format --metadata-no-deps --out-dir android/app/build/rust-kotlin \
    "$PWD/target/$target/release/libtg_core.so"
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
stage=warm-dependencies
bash ci/warm-android-dependencies.sh "$work/gradle-$version/bin/gradle" "$work/warm.log"
stage=gradle
gradle_status=0
bash ci/run-android-gradle.sh "$work/gradle-$version/bin/gradle" "$work/gradle.log" \
    --console=plain --no-daemon --project-dir android "${tasks[@]}" || gradle_status=$?
if (( gradle_status == 75 )); then
    printf '::error title=Android build::Gradle dependencies stayed rate-limited (HTTP 429); re-run this workflow\n' >&2
    exit 75
fi
(( gradle_status == 0 )) || exit "$gradle_status"

if [[ ${TG_ANDROID_BUILD_UPGRADE_FIXTURE:-0} == 1 ]]; then
    stage=gradle-upgrade-fixture
    # Same runner and debug key, reusing native/Kotlin inputs and the dependency
    # cache populated by assembleDebug above. Neither test APK is distributed.
    baseline=android/app/build/outputs/apk/debug/app-debug.apk
    install -Dm644 "$baseline" android/app/build/ci-smoke/baseline.apk
    bash ci/run-android-gradle.sh "$work/gradle-$version/bin/gradle" "$work/gradle-upgrade.log" \
        --offline --console=plain --no-daemon --project-dir android \
        -PtgSmokeVersionBump :app:assembleDebug
    install -Dm644 "$baseline" android/app/build/ci-smoke/upgrade.apk
fi

if [[ ${TG_ANDROID_MINIFIED_SMOKE:-0} == 1 ]]; then
    stage=verify-minified-variant
    # Locate R8's mapping output instead of assuming one directory layout. AGP 9.5 does
    # not always copy the merged text mapping into outputs for APK-only builds, so try
    # the raw intermediate path and then a search; the first non-empty match wins.
    mapping=android/app/build/outputs/mapping/minifiedSmoke/mapping.txt
    if [[ ! -s "$mapping" ]]; then
        raw=android/app/build/intermediates/mapping/minifiedSmoke/minifyMinifiedSmokeWithR8/mapping.txt
        if [[ -s "$raw" ]]; then
            mapping=$raw
        fi
    fi
    if [[ ! -s "$mapping" ]]; then
        mapping=$(find android/app/build -type f -name mapping.txt -print -quit 2>/dev/null)
    fi
    printf '::notice title=R8 mapping path::%s\n' "${mapping:-<none>}"
    if [[ -z "$mapping" || ! -s "$mapping" ]]; then
        printf '::error title=R8 mapping::no non-empty mapping.txt under android/app/build for minifiedSmoke\n' >&2
        find android/app/build/intermediates/mapping android/app/build/outputs/mapping -maxdepth 4 -type f -print 2>/dev/null | sed 's/^/  /' >&2 || true
        exit 1
    fi
    # Hosted logs are not downloadable from the review sandbox, so surface the facts as
    # annotations before asserting on them.
    printf '::notice title=R8 mapping head::%s\n' "$(grep -m1 -F '#' "$mapping")"
    printf '::notice title=R8 UniFFI entries::%s\n' "$(grep -m2 -F 'uniffi.tg_core.UniffiLib' "$mapping" | paste -sd ' | ')"
    # A debuggable build can retain names. Require R8 provenance rather than
    # assuming that a particular application class must have been renamed.
    if ! grep -Fq '# compiler: R8' "$mapping"; then
        printf '::error title=R8 mapping::no "# compiler: R8" header, so the variant was not processed by R8\n' >&2
        exit 1
    fi
    if ! grep -Fq 'uniffi.tg_core.UniffiLib -> uniffi.tg_core.UniffiLib:' "$mapping"; then
        printf '::error title=R8 mapping::UniFFI JNA entry point uniffi.tg_core.UniffiLib is absent or renamed\n' >&2
        exit 1
    fi
    echo '::notice title=R8 smoke package::R8 mapping exists and preserves the UniFFI direct JNA entry point'
fi
