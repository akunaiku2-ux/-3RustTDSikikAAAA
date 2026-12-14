#!/usr/bin/env bash
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
export ANDROID_HOME="$work/sdk" FIXTURE_LOG="$work/adb-commands"
export PATH="$work/bin:$PATH"
mkdir -p "$ANDROID_HOME/build-tools/37.0.0" "$work/bin"
tools=$ANDROID_HOME/build-tools/37.0.0
cat > "$tools/aapt2" <<'SH'
#!/usr/bin/env bash
if [[ $2 == badging ]]; then
    printf "package: name='app.tgcloud.drive' versionCode='1'\napplication-debuggable\n"
elif [[ ${MODE:-} == internet ]]; then
    echo 'uses-permission: name=android.permission.INTERNET'
fi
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
        cat <<'XML'
<hierarchy rotation="0">
  <node package="app.tgcloud.drive" text="Penyimpanan siap · Telegram nonaktif" bounds="[24,60][600,110]" />
  <node package="app.tgcloud.drive" text="Menunggu" bounds="[40,500][300,540]" />
  <node package="app.tgcloud.drive" text="0" bounds="[900,500][960,540]" />
  <node package="app.tgcloud.drive" text="Berjalan (terakhir tercatat)" bounds="[40,560][300,600]" />
  <node package="app.tgcloud.drive" text="0" bounds="[900,560][960,600]" />
  <node package="app.tgcloud.drive" text="Selesai" bounds="[40,620][300,660]" />
  <node package="app.tgcloud.drive" text="0" bounds="[900,620][960,660]" />
  <node package="app.tgcloud.drive" text="Perlu tinjauan" bounds="[40,680][300,720]" />
  <node package="app.tgcloud.drive" text="0" bounds="[900,680][960,720]" />
  <node package="app.tgcloud.drive" text="Sumber perlu diperbaiki" bounds="[40,740][300,780]" />
  <node package="app.tgcloud.drive" text="0" bounds="[900,740][960,780]" />
</hierarchy>
XML
        ;;
    *) exit 2 ;;
esac
SH
chmod +x "$tools/aapt2" "$tools/apksigner" "$work/bin/adb"
python3 - "$work/test.apk" <<'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], 'w') as archive:
    for name in ('libtg_core.so', 'libjnidispatch.so'):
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
bash ci/android-arm64-device-smoke.sh fixture-device "$apk" "$sha" > "$work/result"
grep -Fq "PASS: APK SHA-256 $sha; Android API 35; ABI arm64-v8a" "$work/result"
test "$(grep -c '^install ' "$FIXTURE_LOG")" = 1
test "$(grep -c '^shell am start ' "$FIXTURE_LOG")" = 2
test "$(grep -c '^shell am force-stop ' "$FIXTURE_LOG")" = 1
! grep -Eq '^install -|uninstall|pm clear' "$FIXTURE_LOG"
echo 'ARM64 device smoke command fixture passed (no Android device was used)'
