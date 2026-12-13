#!/usr/bin/env bash
set -euo pipefail

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
cat > "$work/gradle" <<'SH'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >> "$CALLS"
if [[ $MODE == success ]]; then
    exit 0
fi
if [[ $MODE == compiler || ( $MODE == retry-compiler && $1 == --refresh-dependencies ) ]]; then
    printf "* What went wrong:\nExecution failed for task ':app:compileDebugKotlin'.\ne: Unresolved reference\n"
    exit 7
fi
if [[ $MODE == unrelated ]]; then
    printf "* What went wrong:\nCould not resolve all artifacts for configuration 'classpath'.\n> Could not resolve example:unrelated:2.4.0.\n"
    exit 1
fi
if [[ $MODE == retry-success && $1 == --refresh-dependencies ]]; then
    exit 0
fi
printf "* What went wrong:\nCould not resolve all artifacts for configuration 'classpath'.\n> Could not resolve org.jetbrains.kotlin:kotlin-stdlib:2.4.0.\n"
exit 1
SH
chmod +x "$work/gradle"
export CALLS="$work/calls"
verify() {
    local mode=$1 expected_status=$2 expected_calls=$3 status=0
    : > "$CALLS"
    MODE="$mode" bash ci/run-android-gradle.sh "$work/gradle" "$work/$mode.log" \
        --project-dir android :app:assembleDebug :app:lintDebug :app:testDebugUnitTest \
        > "$work/$mode.out" || status=$?
    test "$status" = "$expected_status"
    test "$(wc -l < "$CALLS")" = "$expected_calls"
    if [[ "$expected_calls" == 2 ]]; then
        test "$(tail -n 1 "$CALLS")" = "--refresh-dependencies $(head -n 1 "$CALLS")"
        grep -q '::warning title=Gradle dependency resolution::' "$work/$mode.out"
    else
        ! grep -q -- '--refresh-dependencies' "$CALLS"
    fi
}
verify success 0 1
verify compiler 7 1
verify unrelated 1 1
verify retry-success 0 2
verify retry-still-missing 1 2
verify retry-compiler 7 2
status=0
: > "$CALLS"
MODE=retry-success bash ci/run-android-gradle.sh "$work/gradle" "$work/missing/log" \
    --project-dir android :app:assembleDebug > "$work/log-failed.out" 2>&1 || status=$?
test "$status" = 74
test "$(wc -l < "$CALLS")" = 1
cat > "$work/diagnostic.log" <<'LOG'
* What went wrong:
> Could not resolve all artifacts for configuration 'classpath'.
   > Could not GET 'https://example.invalid/path?token=fixture-private'. Received status code 502 from server: Bad Gateway
* Try:
LOG
python3 ci/gradle-diagnostic.py "$work/diagnostic.log" > "$work/diagnostic.out"
grep -Fq '::error title=Gradle repository status::HTTP 502' "$work/diagnostic.out"
! grep -Eq 'fixture-private|example[.]invalid' "$work/diagnostic.out"
echo 'Gradle retry fixture passed'
