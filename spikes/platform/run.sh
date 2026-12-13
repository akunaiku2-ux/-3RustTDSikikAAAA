#!/usr/bin/env bash
set -Eeuo pipefail

: "${ANDROID_HOME:?}" "${JAVA_HOME_17_X64:?}"
export JAVA_HOME="$JAVA_HOME_17_X64"
export PATH="$JAVA_HOME/bin:$ANDROID_HOME/cmdline-tools/latest/bin:$ANDROID_HOME/platform-tools:$ANDROID_HOME/emulator:$PATH"
stage=kvm
trap 'printf "::error title=F2 platform::Stage %s failed (exit %s)\n" "$stage" "$?"' ERR
work=$(mktemp -d)
serial=emulator-5554
emulator_pid=
cleanup() {
    if [[ -n "$emulator_pid" ]]; then
        timeout 10 adb -s "$serial" emu kill >/dev/null 2>&1 || kill "$emulator_pid" 2>/dev/null || true
    fi
    rm -rf -- "$work"
}
trap cleanup EXIT
sudo setfacl -m "u:$(id -un):rw" /dev/kvm
test -r /dev/kvm && test -w /dev/kvm

stage=sdk-image
image='system-images;android-35;google_apis;x86_64'
timeout 240 sdkmanager --install emulator "$image"
emulator -accel-check
export ANDROID_AVD_HOME="$work/avd"
mkdir "$ANDROID_AVD_HOME"
echo no | avdmanager create avd --name tg-platform --package "$image" --force

stage=boot
emulator -avd tg-platform -port 5554 -no-window -no-audio -no-boot-anim -no-snapshot -accel on \
    -gpu swiftshader_indirect > "$work/emulator.log" 2>&1 &
emulator_pid=$!
if ! timeout 180 bash -c 'adb -s "$1" wait-for-device && until [[ $(adb -s "$1" shell getprop sys.boot_completed) == 1 ]]; do sleep 3; done' _ "$serial"; then
    tail -30 "$work/emulator.log"
    false
fi

stage=fixture-build
version=9.7.1
curl -fsSL --retry 2 --max-time 120 \
    "https://github.com/gradle/gradle-distributions/releases/download/v$version/gradle-$version-bin.zip" \
    -o "$work/gradle.zip"
printf 'acd53f1edaf02f1a8ff99879f8a34b302661a057d9b063ae9e35b552f804d20a  %s\n' "$work/gradle.zip" | sha256sum -c
unzip -q "$work/gradle.zip" -d "$work"
app="$work/project/app"
mkdir -p "$app/src/main/java" "$app/src/main/assets"
cp android/settings.gradle.kts "$work/project/"
cp spikes/platform/android/build.gradle.kts "$app/"
cp spikes/platform/android/AndroidManifest.xml "$app/src/main/"
cp spikes/platform/android/PlatformProbe.kt "$app/src/main/java/"
# The private key is ephemeral and never retained or packaged.
openssl req -x509 -newkey rsa:2048 -noenc -days 1 -subj /CN=fixture.invalid \
    -keyout "$work/fixture.key" -outform DER -out "$app/src/main/assets/untrusted.der" 2> "$work/openssl.log"
if ! "$work/gradle-$version/bin/gradle" --console=plain --no-daemon --project-dir "$work/project" \
    :app:assembleDebug 2>&1 | tee "$work/gradle.log"; then
    python3 ci/gradle-diagnostic.py "$work/gradle.log"
    false
fi
stage=instrumentation
adb -s "$serial" install "$app/build/outputs/apk/debug/app-debug.apk"
adb -s "$serial" shell cmd connectivity airplane-mode enable
timeout 45 adb -s "$serial" shell am instrument -w -r app.tgcloud.platformprobe/.PlatformProbe \
    | tee "$work/instrumentation.txt"
grep -Fxq 'INSTRUMENTATION_RESULT: TG_PLATFORM_RESULT=keystore,localhost,tls-trust:pass' "$work/instrumentation.txt"
grep -Fxq 'INSTRUMENTATION_CODE: -1' "$work/instrumentation.txt"
{
    echo '# F2 platform emulator'
    echo '- Android API 35, x86_64 AVD; only a Java/Kotlin fixture, no product APK.'
    echo '- AndroidKeyStore AES/GCM roundtrip and tamper rejection, localhost resolution, default trust rejection: pass.'
    echo '- No Telegram, real network DNS, TLS socket handshake, ARM64 native runtime or physical device evidence.'
} | tee platform-report.md >> "$GITHUB_STEP_SUMMARY"
