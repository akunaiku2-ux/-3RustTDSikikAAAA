#!/usr/bin/env bash
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
script_dir=$(cd -- "$(dirname -- "$0")" && pwd)
fixture_ui=$script_dir/fixture-device-ui.xml
test -s "$fixture_ui"
export ANDROID_HOME="$work/sdk" FIXTURE_LOG="$work/adb-commands" FIXTURE_UI_PATH="$fixture_ui"
export PATH="$work/bin:$PATH"
mkdir -p "$ANDROID_HOME/build-tools/37.0.0" "$work/bin"
tools=$ANDROID_HOME/build-tools/37.0.0
# Mirrors the two real invocations: `dump badging <apk>` and `dump permissions <apk>`.
cat > "$tools/aapt2" <<'SH'
#!/usr/bin/env bash
set -euo pipefail
[[ $1 == dump ]]
case "$2" in
    badging) printf "package: name='app.tgcloud.drive' versionCode='1'\napplication-debuggable\n" ;;
    permissions)
        [[ ${MODE:-} != internet ]] || echo 'uses-permission: name=android.permission.INTERNET'
        ;;
    *) exit 2 ;;
esac
SH
printf '#!/usr/bin/env bash\nexit 0\n' > "$tools/apksigner"
cat > "$work/bin/adb" <<'SH'
#!/usr/bin/env bash
set -euo pipefail
[[ "$1 $2" == '-s fixture-device' ]]
shift 2
printf '%s\n' "$*" >> "$FIXTURE_LOG"
case "$*" in
    'shell getprop ro.build.version.sdk') echo 35 ;;
    'shell getprop ro.product.cpu.abi')
        if [[ ${MODE:-} == x86 ]]; then echo x86_64; else echo arm64-v8a; fi ;;
    'shell settings get global airplane_mode_on') echo 1 ;;
    'shell dumpsys connectivity')
        if [[ ${MODE:-} == online ]]; then echo 'Active default network: 5'; else echo 'Active default network: none'; fi ;;
    'shell pm list packages -u app.tgcloud.drive')
        if [[ ${MODE:-} == existing ]]; then echo package:app.tgcloud.drive; fi ;;
    'shell mktemp /data/local/tmp/tgcloud-smoke.XXXXXX') echo /data/local/tmp/tgcloud-smoke.Fixture ;;
    'install '*|'shell am start -W '*|'shell am force-stop '*|'shell rm -f '*|'shell uiautomator dump '*) ;;
    'exec-out cat /data/local/tmp/tgcloud-smoke.Fixture')
        # The fake adb is executed inside this script, so the path is passed explicitly.
        cat "${FIXTURE_UI_PATH:?}"
        ;;
    *) exit 2 ;;
esac
SH
chmod +x "$tools/aapt2" "$tools/apksigner" "$work/bin/adb"
python3 - "$work/test.apk" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], 'w') as archive:
    for name in ('libtg_core.so', 'libjnidispatch.so', 'libandroidx.graphics.path.so'):
        archive.writestr(f'lib/arm64-v8a/{name}', 'stub')
PY
apk="$work/test.apk"
sha=$(sha256sum -- "$apk" | cut -d' ' -f1)
for mode in x86 online existing internet wrong-hash; do
    : > "$FIXTURE_LOG"
    expected=$sha
    [[ "$mode" != wrong-hash ]] || printf -v expected '%064d' 0
    if MODE="$mode" bash ci/android-arm64-device-smoke.sh fixture-device "$apk" "$expected" > "$work/result" 2>&1; then
        echo "Fixture unexpectedly accepted: $mode" >&2
        exit 1
    fi
    ! grep -Eq '^(install |shell am )' "$FIXTURE_LOG"
done
: > "$FIXTURE_LOG"
if ! bash ci/android-arm64-device-smoke.sh fixture-device "$apk" "$sha" > "$work/result" 2>&1; then
    # Show only the fixture's own assertion output, never device data.
    cat "$work/result" >&2
    exit 1
fi
grep -Fq "PASS: APK SHA-256 $sha; Android API 35; ABI arm64-v8a" "$work/result"
test "$(grep -c '^install ' "$FIXTURE_LOG")" = 1
test "$(grep -c '^shell am start ' "$FIXTURE_LOG")" = 2
test "$(grep -c '^shell am force-stop ' "$FIXTURE_LOG")" = 1
! grep -Eq '^install -|uninstall|pm clear' "$FIXTURE_LOG"
echo 'ARM64 device smoke command fixture passed (no Android device was used)'
