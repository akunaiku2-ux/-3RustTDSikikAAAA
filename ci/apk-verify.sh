#!/usr/bin/env bash
set -euo pipefail

apk=${1:?Pass the APK to verify}
: "${ANDROID_HOME:?Android SDK is required}"
tools="$ANDROID_HOME/build-tools/37.0.0"
objdump="$ANDROID_HOME/ndk/29.0.14206865/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-objdump"
max_bytes=$(cat ci/apk-max-bytes.txt)
bytes=$(stat -c '%s' -- "$apk")
(( bytes <= max_bytes )) || { echo "APK $bytes exceeds byte budget $max_bytes" >&2; exit 1; }

"$tools/zipalign" -c -P 16 -v 4 "$apk"
"$tools/apksigner" verify --verbose --min-sdk-version 26 "$apk"

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
unzip -Z1 "$apk" | awk '/^lib\// && !/\/$/' | sort > "$work/libraries"
grep -Fxq 'lib/arm64-v8a/libtg_core.so' "$work/libraries"
grep -Fxq 'lib/arm64-v8a/libjnidispatch.so' "$work/libraries"
while IFS= read -r lib; do
    if [[ ! "$lib" =~ ^lib/arm64-v8a/[a-zA-Z0-9_.+-]+\.so$ ]]; then
        echo 'Unexpected native APK entry' >&2
        exit 1
    fi
    unzip -p "$apk" "$lib" > "$work/library.so"
    "$objdump" -f "$work/library.so" | grep 'architecture: aarch64'
    "$objdump" -p "$work/library.so" | awk '
        $1 == "LOAD" { segments++; if ($NF !~ /^2\*\*[0-9]+$/ || substr($NF, 4) + 0 < 14) bad = 1 }
        END { exit (!segments || bad) }
    '
    printf '::notice title=Native library size::%s: %s bytes\n' "$lib" "$(stat -c '%s' "$work/library.so")"
done < "$work/libraries"
printf '::notice title=APK size::APK: %s bytes\n' "$bytes"
sha256sum -- "$apk"
