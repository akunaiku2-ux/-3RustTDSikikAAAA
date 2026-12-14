#!/usr/bin/env bash
set -euo pipefail

apk=${1:?Pass the APK to verify}
: "${ANDROID_HOME:?Android SDK is required}"
tools="$ANDROID_HOME/build-tools/37.0.0"
objdump="$ANDROID_HOME/ndk/29.0.14206865/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-objdump"
max_bytes=$(cat ci/apk-max-bytes.txt)
bytes=$(stat -c '%s' -- "$apk")
(( bytes <= max_bytes )) || { printf '::error title=APK budget::%s bytes exceeds budget %s\n' "$bytes" "$max_bytes" >&2; exit 1; }
printf '::notice title=APK budget::%s of %s bytes used\n' "$bytes" "$max_bytes"

"$tools/zipalign" -c -P 16 -v 4 "$apk"
"$tools/apksigner" verify --verbose --min-sdk-version 26 "$apk"

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
unzip -Z1 "$apk" | awk '/^lib\// && !/\/$/' | sort > "$work/libraries"
grep -Fxq 'lib/arm64-v8a/libtg_core.so' "$work/libraries"
grep -Fxq 'lib/arm64-v8a/libjnidispatch.so' "$work/libraries"
while IFS= read -r lib; do
    if [[ ! "$lib" =~ ^lib/arm64-v8a/[a-zA-Z0-9_.+-]+\.so$ ]]; then
        printf '::error title=APK ABI::unexpected native entry %s\n' "$lib" >&2
        exit 1
    fi
    unzip -p "$apk" "$lib" > "$work/library.so"
    if ! "$objdump" -f "$work/library.so" | grep -q 'architecture: aarch64'; then
        printf '::error title=APK ABI::%s is not aarch64\n' "$lib" >&2
        exit 1
    fi
    if ! "$objdump" -p "$work/library.so" | awk '
        $1 == "LOAD" { segments++; if ($NF !~ /^2\*\*[0-9]+$/ || substr($NF, 4) + 0 < 14) bad = 1 }
        END { exit (!segments || bad) }
    '; then
        printf '::error title=APK alignment::%s lacks 16 KiB-aligned LOAD segments\n' "$lib" >&2
        exit 1
    fi
    printf '::notice title=Native library size::%s: %s bytes\n' "$lib" "$(stat -c '%s' "$work/library.so")"
done < "$work/libraries"
# minSdk 26 means native multidex: more than one dex is valid and expected with Compose,
# but the count is asserted so an accidental configuration change is visible in the log.
# minSdk 26 uses native multidex, so more than one dex is normal for a Compose debug build.
# The count is still bounded: a large jump would mean an accidental dependency or a
# missing shrinker, and the APK byte budget alone would not catch it early.
max_dexes=16
dexes=$(unzip -Z1 "$apk" | grep -Ec '^classes[0-9]*\.dex$')
if (( dexes < 1 || dexes > max_dexes )); then
    printf '::error title=APK classes::unexpected dex count %s (expected 1-%s)\n' "$dexes" "$max_dexes" >&2
    unzip -Z1 "$apk" | grep -E '^classes[0-9]*\.dex$' | sed 's/^/  /' >&2
    exit 1
fi
printf '::notice title=APK classes::%s dex file(s)\n' "$dexes"
printf '::notice title=APK size::APK: %s bytes\n' "$bytes"
sha256sum -- "$apk"
