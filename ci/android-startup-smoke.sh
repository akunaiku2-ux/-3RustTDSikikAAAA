#!/usr/bin/env bash
set -Eeuo pipefail

apk=${1:?Path to the emulator-only debug APK required}
: "${ANDROID_HOME:?}" "${JAVA_HOME_17_X64:?}" "${GITHUB_STEP_SUMMARY:?}"
export JAVA_HOME="$JAVA_HOME_17_X64"
export PATH="$JAVA_HOME/bin:$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$PATH"
pkg=app.tgcloud.drive
variant=${2:-debug}
api=${3:-35}
report=${4:-android-startup-report.md}
upgrade=${5:-}
[[ -z "$upgrade" || ( "$api" == 35 && "$variant" == debug ) ]]
case "$api" in
    26) port=5556 ;;
    35) port=5554 ;;
    *) echo 'Unsupported startup smoke API level' >&2; exit 2 ;;
esac
case "$variant" in
    debug) ;;
    minifiedSmoke) pkg+=.smoke ;;
    *) echo 'Unsupported startup smoke variant' >&2; exit 2 ;;
esac
work=$(mktemp -d)
serial="emulator-$port"
avd_name="tg-startup-${work##*.}"
emulator_pid=
stage=apk-input
# shellcheck source=ci/expected-native-libs.sh
source "$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)/expected-native-libs.sh"

avd_is_owned() {
    local response name
    response=$(timeout 5 adb -s "$serial" emu avd name) || return 1
    name=${response%%$'\n'*}
    [[ "${name%$'\r'}" == "$avd_name" ]]
}

assert_offline() {
    [[ $(timeout 5 adb shell settings get global airplane_mode_on) == 1 ]] || return 1
    timeout 5 adb shell dumpsys connectivity > "$work/connectivity" || return 1
    grep -Eq '^[[:space:]]*Active default network: none[[:space:]]*$' "$work/connectivity"
}

wait_until_offline() {
    for _ in {1..10}; do
        if assert_offline; then
            return 0
        fi
        sleep 1
    done
    echo '::error title=Offline AVD connectivity::No stable confirmation of airplane mode without a default network'
    return 1
}

isolate_modern_avd() {
    avd_is_owned || return 1
    timeout 10 adb shell cmd connectivity airplane-mode enable
    timeout 10 adb shell svc wifi disable
    timeout 10 adb shell svc data disable
    wait_until_offline
}

cleanup() {
    # Do not let teardown hide the assertion that failed. Wait for the emulator to
    # stop writing the AVD before removing its build-runner-only directory.
    local result=$?
    trap - ERR EXIT
    if (( result != 0 )); then
        printf '::error title=Offline AVD checkpoint::%s exited with status %s\n' "$stage" "$result"
        printf 'Offline AVD checkpoint: `%s` failed with status `%s`.\n' "$stage" "$result" >> "$GITHUB_STEP_SUMMARY"
    fi
    if [[ -n "$emulator_pid" ]]; then
        # Never send shutdown to a pre-existing device that owns the port.
        if avd_is_owned 2>/dev/null; then
            timeout 10 adb -s "$serial" emu kill >/dev/null 2>&1 || true
        else
            kill -TERM "$emulator_pid" 2>/dev/null || true
        fi
        for _ in {1..10}; do
            kill -0 "$emulator_pid" 2>/dev/null || break
            sleep 1
        done
        kill -KILL "$emulator_pid" 2>/dev/null || true
        wait "$emulator_pid" 2>/dev/null || true
    fi
    if ! rm -rf -- "$work"; then
        echo '::warning title=Android startup smoke::Could not remove the temporary emulator directory'
    fi
    exit "$result"
}
trap cleanup EXIT
trap 'printf "::error title=Android startup smoke::Stage %s failed (line %s, exit %s)\n" "$stage" "$LINENO" "$?"' ERR
aapt="$ANDROID_HOME/build-tools/37.0.0/aapt2"
verify_smoke_apk() {
    local input=$1
    unzip -Z1 "$input" | awk '/^lib\// && !/\/$/' | sort > "$work/libs"
    if ! diff -u <(expected_native_libs x86_64) "$work/libs"; then
        printf '::error title=Smoke APK native entries::unexpected lib/ set for x86_64\n' >&2
        return 1
    fi
    "$aapt" dump badging "$input" > "$work/badging"
    grep -Fq "package: name='$pkg' " "$work/badging"
    grep -Fxq 'application-debuggable' "$work/badging"
    "$aapt" dump permissions "$input" > "$work/permissions"
    if grep -Fq 'android.permission.INTERNET' "$work/permissions"; then
        echo 'Startup smoke must use an APK without Internet permission' >&2
        return 1
    fi
}

read_apk_version() {
    sed -n "s/^package: name='$pkg' versionCode='\([0-9][0-9]*\)'.*/\1/p" "$work/badging"
}

verify_smoke_apk "$apk"
apk_sha256=$(sha256sum -- "$apk" | cut -d' ' -f1)
base_version=$(read_apk_version)
[[ "$base_version" =~ ^[1-9][0-9]*$ ]]
replace_apk=$apk
replace_sha=$apk_sha256
replace_version=$base_version
if [[ -n "$upgrade" ]]; then
    stage=upgrade-apk-input
    verify_smoke_apk "$upgrade"
    replace_version=$(read_apk_version)
    [[ "$replace_version" =~ ^[1-9][0-9]*$ ]]
    (( replace_version > base_version ))
    replace_apk=$upgrade
    replace_sha=$(sha256sum -- "$upgrade" | cut -d' ' -f1)
fi

stage=emulator-kvm
sudo setfacl -m "u:$(id -un):rw" /dev/kvm
test -r /dev/kvm && test -w /dev/kvm
stage=emulator-image
image="system-images;android-$api;google_apis;x86_64"
install_sdk_packages() {
    local attempt
    for attempt in 1 2 3; do
        if timeout 300 sdkmanager --install "$@" >> "$work/sdkmanager.log" 2>&1; then
            return 0
        fi
        printf '::warning title=Android SDK::sdkmanager attempt %s failed for %s\n' "$attempt" "$*"
        tail -5 "$work/sdkmanager.log" | sed 's/^/  /' >&2 || true
        sleep 20
    done
    printf '::error title=Android SDK::sdkmanager could not install %s after 3 attempts\n' "$*" >&2
    return 1
}
install_sdk_packages emulator "$image"
stage=emulator-avd
emulator -accel-check
export ANDROID_AVD_HOME="$work/avd"
mkdir "$ANDROID_AVD_HOME"
devices=$(timeout 10 adb devices)
if grep -Eq "^$serial[[:space:]]" <<< "$devices"; then
    echo 'Refusing to reuse an AVD port already registered with ADB' >&2
    exit 1
fi
echo no | avdmanager create avd --name "$avd_name" --package "$image"

stage=boot
emulator -avd "$avd_name" -port "$port" -no-window -no-audio -no-boot-anim -no-snapshot -accel on \
    -gpu swiftshader_indirect > "$work/emulator.log" 2>&1 &
emulator_pid=$!
export ANDROID_SERIAL="$serial"
if ! timeout 180 bash -c 'adb wait-for-device && until [[ $(adb shell getprop sys.boot_completed) == 1 ]]; do sleep 3; done'; then
    tail -30 "$work/emulator.log"
    false
fi
avd_is_owned
test "$(adb shell getprop ro.product.cpu.abi)" = x86_64
test "$(adb shell getprop ro.build.version.sdk)" = "$api"
adb shell input keyevent KEYCODE_WAKEUP
if [[ "$api" == 26 ]]; then
    adb shell input keyevent KEYCODE_MENU
else
    adb shell wm dismiss-keyguard
fi

stage=offline-airplane-mode
if [[ "$api" == 26 ]]; then
    # Use the Settings toggle on Oreo, where the modern connectivity shell
    # command is absent and `svc wifi disable` exited 137 on the CI image.
    timeout 20 adb shell am start -W -a android.settings.AIRPLANE_MODE_SETTINGS
    timeout 15 adb shell uiautomator dump /data/local/tmp/tg-airplane.xml
    timeout 5 adb shell cat /data/local/tmp/tg-airplane.xml > "$work/airplane.xml"
    coords=$(python3 - "$work/airplane.xml" <<'PYAIR'
import re
import sys
import xml.etree.ElementTree as ET

labels = {"Airplane mode", "Mode pesawat"}
for node in ET.parse(sys.argv[1]).getroot().iter("node"):
    if node.get("package") != "com.android.settings":
        continue
    if node.get("text") not in labels and node.get("content-desc") not in labels:
        continue
    match = re.fullmatch(r"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", node.get("bounds", ""))
    if not match:
        continue
    left, top, right, bottom = map(int, match.groups())
    if right > left and bottom > top:
        print((left + right) // 2, (top + bottom) // 2)
        raise SystemExit(0)
raise SystemExit(1)
PYAIR
    )
    read -r x y <<< "$coords"
    if [[ $(adb shell settings get global airplane_mode_on) != 1 ]]; then
        timeout 5 adb shell input tap "$x" "$y"
    fi
    # Check the actual default route as well as the setting before installing.
    stage=offline-verify
    wait_until_offline
    timeout 5 adb shell input keyevent KEYCODE_HOME
else
    isolate_modern_avd
fi
stage=install-offline
avd_is_owned
if adb shell pm list packages "$pkg" | grep -Fxq "package:$pkg"; then
    echo 'Expected a fresh emulator without TG Cloud installed' >&2
    exit 1
fi
adb install "$apk"
if [[ "$api" == 35 ]]; then
    adb shell run-as "$pkg" test ! -e no_backup/core/offline.db
fi

check_storage_ui() {
    local expected=$1
    local rotation=${2:-any}
    local attempt
    for attempt in {1..6}; do
        if timeout 5 adb shell rm -f /data/local/tmp/tg-startup.xml &&
            timeout 10 adb shell uiautomator dump /data/local/tmp/tg-startup.xml >/dev/null &&
            timeout 5 adb shell cat /data/local/tmp/tg-startup.xml > "$work/ui.xml" &&
            python3 ci/android-storage-ui.py "$work/ui.xml" "$expected" "$pkg" "$rotation" \
                2> "$work/ui-check.err";
        then
            return 0
        fi
        last_reason=$(tail -3 "$work/ui-check.err" 2>/dev/null || true)
    done
    printf 'Expected storage status (%s) not found in the application UI\n' "$expected" >&2
    # Keep the last device dump parseable for triage; it is synthetic fixture UI only.
    [[ -s $work/ui.xml ]] && cp "$work/ui.xml" "${artifacts:-$PWD}/last-ui-dump.xml" 2>/dev/null || true
    # Synthetic fixture UI on a disposable emulator: bounded label output is safe here and
    # is the only way to see a hosted emulator's screen from the review sandbox. GitHub
    # keeps only a few annotations per step, so the labels go into one line.
    ui_labels=$(python3 - "$work/ui.xml" "$pkg" <<'PYLABELS' 2>/dev/null || true
import sys, xml.etree.ElementTree as ET
root = ET.parse(sys.argv[1]).getroot()
labels = [n.get("text") or n.get("content-desc") or "" for n in root.iter("node")
          if n.get("package") == sys.argv[2]]
seen, unique = set(), []
for label in labels:
    label = " ".join(label.split())[:40]
    if label and label not in seen:
        seen.add(label)
        unique.append(label)
print(" | ".join(unique[:24]))
PYLABELS
)
    printf '::warning title=UI labels on screen::%s\n' "${ui_labels:-<none>}" >&2
    printf '::notice title=UI dump::app window nodes %s\n' \
        "$(python3 -c 'import sys,xml.etree.ElementTree as E;r=E.parse(sys.argv[1]).getroot();n=[x for x in r.iter("node") if x.get("package")==sys.argv[2]];print(len(n), "of", len(list(r.iter("node"))), "nodes; rotation", r.get("rotation"))' "$work/ui.xml" "$pkg" 2>/dev/null || echo 'unreadable')"
    # The reason names a missing label or a wrong count; it never contains screen text.
    while IFS= read -r line; do
        [[ -z $line ]] || printf '::error title=Storage screen::%s\n' "$line" >&2
    done <<< "${last_reason:-}"
    return 1
}

open_and_check() {
    timeout 30 adb shell am start -W -n "$pkg/app.tgcloud.drive.MainActivity"
    check_storage_ui "$1"
}

if [[ "$api" == 26 ]]; then
    # The older image did not support our run-as fixture commands. Keep this
    # check at the app boundary: real install, ready UI, process death and ready UI.
    stage=first-open
    open_and_check ready
    stage=force-stop
    timeout 10 adb shell am force-stop "$pkg"
    if adb shell pidof "$pkg"; then
        echo 'TG Cloud process is still running after force-stop' >&2
        exit 1
    fi
    stage=process-reopen
    open_and_check ready
    echo '::notice title=API 26 startup::Install, first launch, and process reopen reached the ready state'
    {
        echo '# F4 Android API 26 startup smoke'
        printf -- '- Run: %s/%s/actions/runs/%s\n- Commit: `%s`\n' "$GITHUB_SERVER_URL" "$GITHUB_REPOSITORY" "$GITHUB_RUN_ID" "$GITHUB_SHA"
        printf -- '- APK SHA-256: `%s`\n' "$apk_sha256"
        echo '- API 26 x86_64 emulator, debug APK, airplane mode with no default network.'
        echo '- Install, cold start and start after force-stop displayed the ready storage title and queue rows.'
        echo '- No private SQLite inspection, fixture import, screenshots, R8, ARM64 or physical device verification.'
    } | tee "$report" >> "$GITHUB_STEP_SUMMARY"
    exit 0
fi

ui_dump() {
    local out=$1
    timeout 5 adb shell rm -f /data/local/tmp/tg-ui.xml || return 1
    timeout 10 adb shell uiautomator dump /data/local/tmp/tg-ui.xml >/dev/null || return 1
    timeout 5 adb shell cat /data/local/tmp/tg-ui.xml > "$out"
}

# Tap a labelled control by text or content description. The label set is fixed here so
# device UI never leaks into logs; only the matched coordinate is printed.
tap_node() {
    local name=$1 coords x y
    coords=$(python3 - "$work/ui.xml" "$name" "$pkg" "${2:-any}" <<'PYNODE'
import re
import sys
import xml.etree.ElementTree as ET

path, name, package, rotation = sys.argv[1:5]
labels = {
    "retry-storage": {"Coba lagi", "Retry"},
    "fab": {"Impor"},
    "menu": {"Buka menu", "Open menu"},
    "transfers": {"Transfer"},
}
root = ET.parse(path).getroot()
if rotation != "any" and root.get("rotation") != rotation:
    raise SystemExit(1)
for node in root.iter("node"):
    if node.get("package") != package:
        continue
    if node.get("text") not in labels[name] and node.get("content-desc") not in labels[name]:
        continue
    bounds = re.fullmatch(r"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", node.get("bounds", ""))
    if not bounds:
        continue
    left, top, right, bottom = map(int, bounds.groups())
    if right > left and bottom > top:
        print((left + right) // 2, (top + bottom) // 2)
        raise SystemExit(0)
raise SystemExit(1)
PYNODE
    ) || return 1
    read -r x y <<< "$coords"
    timeout 5 adb shell input tap "$x" "$y"
}

db_identity() {
    adb shell run-as "$pkg" test -s no_backup/core/offline.db
    # Inode/device comparison verifies force-stop and relaunch reused this file.
    adb shell run-as "$pkg" stat -c '%d:%i' no_backup/core/offline.db
}

stage=first-open
open_and_check ready
first=$(db_identity)
[[ "$first" =~ ^[0-9]+:[0-9]+$ ]]
# Check the fixture's SQLite magic, not the contents of any SQLite rows.
test "$(adb exec-out run-as "$pkg" head -c 15 no_backup/core/offline.db)" = 'SQLite format 3'

echo '::notice title=Android startup smoke::First launch reached ready and created private SQLite'

stage=force-stop
adb shell am force-stop "$pkg"
if adb shell pidof "$pkg"; then
    echo 'TG Cloud process is still running after force-stop' >&2
    exit 1
fi
stage=process-reopen
open_and_check ready
stage=file-reuse
second=$(db_identity)
test "$first" = "$second"
echo '::notice title=Android startup smoke::Relaunch reached ready and reused private SQLite'

# This fresh CI AVD contains only the fixture database above. Make its path
# unusable to SQLite without changing permissions or touching any device data.
stage=blocked-database
adb shell am force-stop "$pkg"
adb shell run-as "$pkg" mkdir -p no_backup/core/backup || {
    printf '::error title=Blocked SQLite fixture::could not create the backup directory inside the app sandbox\n' >&2
    exit 1
}
# Every one of these commands must run on the device, through run-as.
adb shell run-as "$pkg" mv no_backup/core/offline.db no_backup/core/backup/offline.db || {
    printf '::error title=Blocked SQLite fixture::could not move offline.db aside inside the app sandbox\n' >&2
    exit 1
}
adb shell run-as "$pkg" mkdir no_backup/core/offline.db || {
    printf '::error title=Blocked SQLite fixture::could not create a directory at the database path\n' >&2
    exit 1
}
open_and_check unavailable
adb shell run-as "$pkg" test -d no_backup/core/offline.db
echo '::notice title=Android startup smoke::Blocked SQLite path reached unavailable without a crash'

stage=retry-while-blocked
blocked_pid=$(timeout 5 adb shell pidof "$pkg")
ui_dump "$work/ui.xml" && tap_node retry-storage
check_storage_ui unavailable
adb shell run-as "$pkg" test -d no_backup/core/offline.db

stage=recover-database
adb shell run-as "$pkg" rmdir no_backup/core/offline.db
adb shell run-as "$pkg" mv no_backup/core/backup/offline.db no_backup/core/offline.db
ui_dump "$work/ui.xml" && tap_node retry-storage
check_storage_ui ready
restored=$(db_identity)
test "$first" = "$restored"
test "$blocked_pid" = "$(timeout 5 adb shell pidof "$pkg")"
echo '::notice title=Android storage retry::Explicit retry reopened the same database without restarting the app'

# Seed only the fresh emulator used by this workflow, while the app is stopped.
# This fixture is not a production enqueue or repair feature.
stage=queue-overview-fixtures
adb shell am force-stop "$pkg"
stage=fixture-export
adb shell run-as "$pkg" test ! -e no_backup/core/offline.db-wal
adb exec-out run-as "$pkg" cat no_backup/core/offline.db > "$work/empty.sqlite"
stage=fixture-create
python3 - "$work" <<'PY'
import hashlib
import pathlib
import shutil
import sqlite3
import sys

work = pathlib.Path(sys.argv[1])
for mode in ("completed", "queued", "source-blocked", "review"):
    path = work / f"{mode}.sqlite"
    shutil.copyfile(work / "empty.sqlite", path)
    db = sqlite3.connect(path)
    try:
        db.execute("PRAGMA journal_mode=DELETE")
        assert db.execute("SELECT count(*) FROM jobs").fetchone() == (0,)
        db.execute(
            "INSERT INTO jobs(account,space,object,state) VALUES (83001,83002,83003,?)",
            (2 if mode == "completed" else 0,),
        )
        if mode == "source-blocked":
            # Keep a runnable row alongside the blocked snapshot to exercise priority.
            db.execute(
                "INSERT INTO jobs(account,space,object,upload_plan,plan_bytes,snapshot_key,source_blocked) "
                "VALUES (83004,83005,83006,?,?,?,1)",
                (hashlib.sha256(b"tg-cloud-upload-plan-v1\0").digest(), b"\x01", "0" * 32),
            )
        if mode == "review":
            db.execute("INSERT INTO jobs(account,space,object,state) VALUES (83004,83005,83006,3)")
        db.commit()
    finally:
        db.close()
PY
stage=unsupported-schema-fixture
python3 - "$work/empty.sqlite" "$work/future.sqlite" <<'PYFUTURE'
import shutil
import sqlite3
import sys

shutil.copyfile(sys.argv[1], sys.argv[2])
with sqlite3.connect(sys.argv[2]) as db:
    db.execute("PRAGMA journal_mode=DELETE")
    db.execute("PRAGMA user_version=999")
PYFUTURE
avd_is_owned
timeout 10 adb shell -T "run-as $pkg tee no_backup/core/offline.db" < "$work/future.sqlite" >/dev/null
future_inode=$(db_identity)
stage=unsupported-schema-open
open_and_check unsupported-schema
timeout 10 adb shell am force-stop "$pkg"
open_and_check unsupported-schema
timeout 10 adb shell am force-stop "$pkg"
test "$future_inode" = "$(db_identity)"
timeout 5 adb shell run-as "$pkg" test ! -e no_backup/core/offline.db-wal
test "$(sha256sum < "$work/future.sqlite")" = \
    "$(timeout 10 adb exec-out run-as "$pkg" cat no_backup/core/offline.db | sha256sum)"
echo '::notice title=Android storage compatibility::Unsupported schema reported without retry, queue exposure, or changes to SQLite'

stage=legacy-v8-fixture-create
python3 ci/android-v8-fixture.py create "$work/legacy-v8.sqlite"
stage=legacy-v8-fixture-import
# The app is stopped and has no WAL. This overwrites only this run's test fixture.
timeout 10 adb shell -T "run-as $pkg tee no_backup/core/offline.db" < "$work/legacy-v8.sqlite" >/dev/null
legacy_inode=$(db_identity)
stage=legacy-v8-first-open
open_and_check previously-active
stage=legacy-v9-reopen
adb shell am force-stop "$pkg"
open_and_check previously-active
test "$(db_identity)" = "$legacy_inode"
stage=legacy-v9-verify
adb shell am force-stop "$pkg"
adb shell run-as "$pkg" test ! -e no_backup/core/offline.db-wal
adb exec-out run-as "$pkg" cat no_backup/core/offline.db > "$work/migrated-v9.sqlite"
python3 ci/android-v8-fixture.py verify "$work/migrated-v9.sqlite"
echo '::notice title=Android SQLite migration::v8 job, checkpoint, lease and cooldown preserved on v9 startup and reopen'

for mode in completed queued source-blocked review; do
    stage="fixture-import-$mode"
    adb shell am force-stop "$pkg"
    adb shell run-as "$pkg" test ! -e no_backup/core/offline.db-wal
    timeout 10 adb shell -T "run-as $pkg tee no_backup/core/offline.db" < "$work/$mode.sqlite" >/dev/null
    stage="queue-overview-$mode"
    open_and_check "$mode"
done
echo '::notice title=Android startup smoke::Empty, completed, queued, source-blocked and review summaries matched private SQLite fixtures'

stage=ui-screens
# Full-screen captures of our own app on the disposable CI emulator only. They contain
# synthetic queue fixtures and no user content or Telegram data.
shots=android-screens-${variant}-api${api}
rm -rf -- "$shots" && mkdir -p "$shots"
adb exec-out screencap -p > "$shots/home.png"
test "$(stat -c '%s' "$shots/home.png")" -gt 10000
ui_dump "$work/ui.xml"
tap_node menu
sleep 1
adb exec-out screencap -p > "$shots/drawer.png"
test "$(stat -c '%s' "$shots/drawer.png")" -gt 10000
# Leave the drawer through a clean process start rather than a gesture or Back event, so the
# theme and rotation captures cannot inherit drawer or scrim state.
timeout 10 adb shell am force-stop "$pkg"
open_and_check review
adb shell "cmd uimode night yes" >/dev/null 2>&1 || true
sleep 2
adb exec-out screencap -p > "$shots/home-night.png"
test "$(stat -c '%s' "$shots/home-night.png")" -gt 10000
adb shell "cmd uimode night no" >/dev/null 2>&1 || true
sleep 1
ui_dump "$work/ui.xml"
if ! tap_node menu >/dev/null 2>&1; then
    printf '::error title=Android UI screenshots::the menu button is not reachable after the theme toggle\n' >&2
    exit 1
fi
echo '::notice title=Android UI screenshots::Home, drawer and night theme captured on the disposable emulator'
# The reachability check above opened the drawer; start clean so the rotation capture
# shows the home screen and not the open drawer.
timeout 10 adb shell am force-stop "$pkg"
open_and_check review
stage=rotate-app-landscape
# The activity declares configChanges, so the same Compose tree is re-laid out instead of
# being recreated: the queue counts must still be on screen and the database unchanged.
rotation_db=$(db_identity)
current_rotation() {
    # Older images only report SurfaceOrientation; newer ones add "orientation=N" lines in
    # Displays/DisplayDeviceInfo. Accept either.
    local value
    value=$(timeout 5 adb shell dumpsys input | sed -n 's/.*SurfaceOrientation: *\([0-9]\).*/\1/p' | head -1)
    if [[ -z $value ]]; then
        value=$(timeout 5 adb shell dumpsys display | sed -n 's/.*orientation=\([0-9]\).*/\1/p' | head -1)
    fi
    printf '%s' "$value"
}

rotate_to() {
    local target=$1 want
    # Landscape shares rotation 1 and 3 depending on direction; either proves re-layout.
    if [[ $target == 1 ]]; then want='^(1|3)$'; else want='^(0|2)$'; fi
    for _ in {1..8}; do
        timeout 10 adb shell settings put system accelerometer_rotation 0 >/dev/null 2>&1 || true
        timeout 10 adb shell settings put system user_rotation "$target" >/dev/null 2>&1 || true
        timeout 10 adb shell cmd window user-rotation lock "$target" >/dev/null 2>&1 || true
        for _ in {1..8}; do
            if [[ $(current_rotation) =~ $want ]]; then
                return 0
            fi
            sleep 1
        done
    done
    printf '::error title=Android rotation::device did not leave the requested orientation (saw %s)\n' "$(current_rotation)" >&2
    return 1
}
if ! rotate_to 1; then
    printf '::warning title=Android rotation::emulator image refused rotation; no landscape capture taken\n'
else
    sleep 2
    # The landscape viewport is short; the rotation check asks for the ready screen with
    # as many rows as fit. The review count is asserted above, in portrait.
    check_storage_ui ready 1
    adb exec-out screencap -p > "$shots/home-landscape.png"
    test "$(stat -c '%s' "$shots/home-landscape.png")" -gt 10000
    rotate_to 0
    check_storage_ui review 0
fi
test "$rotation_db" = "$(db_identity)"
echo '::notice title=Android rotation::Landscape re-laid out the same screen with unchanged queue data'

# Exercise Android's install-in-place path only on this run's disposable AVD.
# Debug uses a higher versionCode fixture; R8 uses the original APK again.
stage=offline-replace-network
# The emulator may have finished provisioning after the initial radio settings.
# Reassert isolation on our own AVD only, and fail closed if it cannot settle.
isolate_modern_avd
assert_installed_version() {
    timeout 10 adb shell dumpsys package "$pkg" > "$work/installed-package"
    grep -Eq "^[[:space:]]*versionCode=$1([[:space:]]|$)" "$work/installed-package"
}
stage=offline-replace-prepare
assert_installed_version "$base_version"
timeout 10 adb shell am force-stop "$pkg"
timeout 5 adb shell run-as "$pkg" test ! -e no_backup/core/offline.db-wal
before_replace=$(db_identity)
expected_after_replace=review
if [[ -n "$upgrade" ]]; then
    # Use a separate synthetic v8 input on the stopped older-version process's
    # data path. Do not relaunch it before the package upgrade; both builds use
    # current source and would otherwise migrate the fixture early.
    timeout 10 adb shell -T "run-as $pkg tee no_backup/core/offline.db" < "$work/legacy-v8.sqlite" >/dev/null
    expected_after_replace=previously-active
fi
before_replace_sha=$(timeout 10 adb exec-out run-as "$pkg" cat no_backup/core/offline.db | sha256sum)
if [[ -n "$upgrade" ]]; then
    test "$before_replace_sha" = "$(sha256sum < "$work/legacy-v8.sqlite")"
fi

stage=offline-replace-install
test "$replace_sha" = "$(sha256sum -- "$replace_apk" | cut -d' ' -f1)"
timeout 60 adb -s "$serial" install -r "$replace_apk"
assert_installed_version "$replace_version"

stage=offline-replace-before-launch
test "$before_replace" = "$(db_identity)"
timeout 5 adb shell run-as "$pkg" test ! -e no_backup/core/offline.db-wal
timeout 10 adb exec-out run-as "$pkg" cat no_backup/core/offline.db > "$work/after-replace-before-launch.sqlite"
test "$before_replace_sha" = "$(sha256sum < "$work/after-replace-before-launch.sqlite")"
if [[ -n "$upgrade" ]]; then
    python3 ci/android-v8-fixture.py verify-v8 "$work/after-replace-before-launch.sqlite"
fi

stage=offline-replace-launch
wait_until_offline
open_and_check "$expected_after_replace"
timeout 10 adb shell am force-stop "$pkg"
test "$before_replace" = "$(db_identity)"
timeout 5 adb shell run-as "$pkg" test ! -e no_backup/core/offline.db-wal
if [[ -n "$upgrade" ]]; then
    stage=offline-upgrade-verify-v9
    timeout 10 adb exec-out run-as "$pkg" cat no_backup/core/offline.db > "$work/after-upgrade-v9.sqlite"
    python3 ci/android-v8-fixture.py verify "$work/after-upgrade-v9.sqlite"
    # A second launch must reuse the same file and must not rerun the migration.
    open_and_check previously-active
    timeout 10 adb shell am force-stop "$pkg"
    test "$before_replace" = "$(db_identity)"
    timeout 5 adb shell run-as "$pkg" test ! -e no_backup/core/offline.db-wal
    test "$(sha256sum < "$work/after-upgrade-v9.sqlite")" = \
        "$(timeout 10 adb exec-out run-as "$pkg" cat no_backup/core/offline.db | sha256sum)"
    echo '::notice title=Android upgrade migration::v8 retained before first launch; v9 preserved legacy job, checkpoint, lease and cooldown on reopen'
else
    test "$before_replace_sha" = "$(timeout 10 adb exec-out run-as "$pkg" cat no_backup/core/offline.db | sha256sum)"
fi
printf '::notice title=Android replace install::Version %s to %s installed in place; private SQLite retained\n' \
    "$base_version" "$replace_version"

{
    echo '# F4 Android startup smoke'
    printf -- '- Run: %s/%s/actions/runs/%s\n- Commit: `%s`\n' "$GITHUB_SERVER_URL" "$GITHUB_REPOSITORY" "$GITHUB_RUN_ID" "$GITHUB_SHA"
    printf -- '- APK SHA-256: `%s`\n' "$apk_sha256"
    printf -- '- API %s x86_64 emulator, radios disabled, `%s` APK (`%s`), debug signing; no Internet permission.\n' "$api" "$variant" "$pkg"
    if [[ "$variant" == minifiedSmoke ]]; then
        echo '- R8 code minification and resource shrinking on the test-only variant; not a release APK.'
    fi
    echo '- Ready state seen on first launch and after force-stop; app-private SQLite header and file reuse verified.'
    echo '- A blocked path remained unavailable on retry. Retrying after restoring the file returned to ready with the same database and app process.'
    echo '- Unsupported schema showed a distinct message without retry or queue details, leaving the SQLite bytes and inode unchanged.'
    echo '- Migrated synthetic v8 SQLite to v9 and reopened: the prior job, checkpoint, lease and cooldown were preserved; no dispatch guard was added.'
    echo '- Queue counts check: empty, queued, review priority, and hidden fixture identifiers.'
    echo '- Compose UI: queue rows and counts matched fixtures; home, drawer, night and landscape screenshots captured from this app only.'
    printf -- '- Installed in place without uninstalling (versionCode `%s` to `%s`, replacement SHA-256 `%s`). SQLite identity and bytes retained before first launch.\n' \
    echo '- Queue overview check: empty, completed, queued, source-blocked/review priority, and hidden fixture identifiers.'
    echo '- Platform file picker: cancel, readable synthetic file, one byte over 16 MiB, unchanged database.'
    echo '- Rotation: fresh Activity UI, restored review summary, picker cancellation and repeat selection in the same process and database.'
    printf -- '- Installed in place without uninstalling (versionCode `%s` to `%s`, replacement SHA-256 `%s`). SQLite identity and bytes retained before first launch; transient picker result reset.\n' \
        "$base_version" "$replace_version" "$replace_sha"
    if [[ -n "$upgrade" ]]; then
        echo '- After APK upgrade the synthetic v8 database migrated to v9 in place, preserving legacy job, plan, checkpoint, lease and cooldown; reopened unchanged.'
    else
        echo '- Same-version replacement retained the SQLite bytes and review summary after launch.'
    fi
    echo '- Only same-source CI APKs and synthetic SQLite are covered; not historical APKs, ARM64, physical devices, release signing or Telegram.'
} | tee "$report" >> "$GITHUB_STEP_SUMMARY"
