#!/usr/bin/env bash
set -euo pipefail

if (( $# != 3 )); then
    echo 'Usage: bash ci/android-arm64-device-smoke.sh <adb-serial> <arm64-debug.apk> <CI-apk-sha256>' >&2
    exit 2
fi
serial=$1
apk=$2
expected_sha=$3
: "${ANDROID_HOME:?Android SDK is required}"
script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
package=app.tgcloud.drive
# shellcheck source=ci/expected-native-libs.sh
source "$script_dir/expected-native-libs.sh"
tools="$ANDROID_HOME/build-tools/37.0.0"
[[ "$expected_sha" =~ ^[0-9a-f]{64}$ ]]
[[ "$apk" = /* ]] || apk="$PWD/$apk"
work=$(mktemp -d)
remote_ui=
cleanup() {
    local result=$?
    if [[ -n "$remote_ui" ]]; then
        timeout 5 adb -s "$serial" shell rm -f "$remote_ui" >/dev/null 2>&1 || true
    fi
    rm -rf -- "$work"
    exit "$result"
}
trap cleanup EXIT

device() {
    timeout 30 adb -s "$serial" "$@"
}

actual_sha=$(sha256sum -- "$apk" | cut -d' ' -f1)
if [[ "$actual_sha" != "$expected_sha" ]]; then
    echo 'APK does not match the expected CI SHA-256.' >&2
    exit 1
fi
unzip -Z1 "$apk" | awk '/^lib\// && !/\/$/' | sort > "$work/libs"
if ! diff -u <(expected_native_libs arm64-v8a) "$work/libs"; then
    echo 'APK native entries do not match the expected arm64-v8a set.' >&2
    exit 1
fi
"$tools/apksigner" verify --min-sdk-version 26 "$apk"
"$tools/aapt2" dump badging "$apk" > "$work/badging"
grep -Fq "package: name='$package' " "$work/badging"
grep -Fxq 'application-debuggable' "$work/badging"
"$tools/aapt2" dump permissions "$apk" > "$work/permissions"
if grep -Fq 'android.permission.INTERNET' "$work/permissions"; then
    echo 'Refusing an APK that requests Internet permission.' >&2
    exit 1
fi

api=$(device shell getprop ro.build.version.sdk)
abi=$(device shell getprop ro.product.cpu.abi)
if [[ ! "$api" =~ ^[0-9]+$ ]] || (( api < 26 )) || [[ "$abi" != arm64-v8a ]]; then
    echo 'An ARM64 Android test device running API 26 or newer is required.' >&2
    exit 1
fi
assert_offline() {
    test "$(device shell settings get global airplane_mode_on)" = 1 || return 1
    device shell dumpsys connectivity > "$work/connectivity" || return 1
    grep -Eq '^[[:space:]]*Active default network: none[[:space:]]*$' "$work/connectivity"
}
if ! assert_offline; then
    echo 'Enable airplane mode and disable Wi-Fi/mobile data before testing; no default network may be active.' >&2
    exit 1
fi
packages=$(device shell pm list packages -u "$package")
if grep -Fxq "package:$package" <<< "$packages"; then
    echo 'Refusing to change an existing installation. Use a clean, dedicated test device.' >&2
    exit 1
fi

remote_ui=$(device shell mktemp /data/local/tmp/tgcloud-smoke.XXXXXX)
if [[ ! "$remote_ui" =~ ^/data/local/tmp/tgcloud-smoke\.[a-zA-Z0-9]+$ ]]; then
    remote_ui=
    echo 'Could not create a dedicated temporary UI dump on the device.' >&2
    exit 1
fi
device install "$apk" >/dev/null
check_start() {
    assert_offline || return 1
    device shell am start -W -n "$package/.MainActivity" >/dev/null || return 1
    for _ in {1..6}; do
        if device shell rm -f "$remote_ui" &&
            device shell uiautomator dump "$remote_ui" >/dev/null &&
            device exec-out cat "$remote_ui" > "$work/ui.xml" &&
            python3 "$script_dir/android-storage-ui.py" "$work/ui.xml" ready "$package" any; then
            return 0
        fi
    done
    return 1
}
check_start || { echo 'Cold start did not show the expected offline UI.' >&2; exit 1; }
device shell am force-stop "$package"
check_start || { echo 'Process reopen did not show the expected offline UI.' >&2; exit 1; }
assert_offline
printf 'PASS: APK SHA-256 %s; Android API %s; ABI %s; fresh install, cold start and force-stop/reopen.\n' \
    "$actual_sha" "$api" "$abi"
