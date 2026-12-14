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
if [[ ( $MODE == silent-rate-limit || $MODE == compose-plugin ) && $(wc -l < "$CALLS") == 2 ]]; then
    exit 0
fi
if [[ $MODE == server-503 && $(wc -l < "$CALLS") == 2 ]]; then
    exit 0
fi
if [[ $MODE == unrelated ]]; then
    printf "* What went wrong:\nCould not resolve all artifacts for configuration 'classpath'.\n> Could not find example:unrelated:2.4.0.\n"
    exit 1
fi
if [[ $MODE == retry-success && $1 == --refresh-dependencies ]]; then
    exit 0
fi
if [[ $MODE == rate-limit-success && $(wc -l < "$CALLS") == 2 ]]; then
    exit 0
fi
if [[ $MODE == compose-plugin ]]; then
    # The real Compose-plugin 429: the artifact is named, and no status line survives.
    printf "* What went wrong:\nCould not resolve all artifacts for configuration 'classpath'.\n> Could not resolve org.jetbrains.kotlin.plugin.compose:org.jetbrains.kotlin.plugin.compose.gradle.plugin:2.4.21.\n   Required by:\n> Could not resolve org.jetbrains.kotlin:kotlin-gradle-plugin:2.4.21.\n"
elif [[ $MODE == silent-rate-limit ]]; then
    printf "* What went wrong:\nCould not resolve all artifacts for configuration 'classpath'.\n> Could not resolve org.jetbrains.kotlin:[redacted]:2.4.21.\n"
else
    printf "* What went wrong:\nCould not resolve all artifacts for configuration 'classpath'.\n> Could not resolve org.jetbrains.kotlin:kotlin-stdlib:2.4.0.\n"
fi
if [[ $MODE == rate-limit-* ]]; then
    printf '   > Received status code 429 from server: Too Many Requests\n'
fi
if [[ $MODE == server-503 ]]; then
    printf "   > Could not download animation-core.aar (androidx.compose.animation:animation-core-android:1.12.1)\n      > Received status code 503 from server: Service Unavailable\n"
fi
exit 1
SH
chmod +x "$work/gradle"
export CALLS="$work/calls"
verify() {
    local mode=$1 expected_status=$2 expected_calls=$3 status=0
    : > "$CALLS"
    MODE="$mode" bash ci/run-android-gradle.sh "$work/gradle" "$work/$mode.log" \
        --project-dir android :app:assembleDebug :app:lintDebug :app:testDebugUnitTest :core-designsystem:testDebugUnitTest \
        > "$work/$mode.out" || status=$?
    test "$status" = "$expected_status"
    test "$(wc -l < "$CALLS")" = "$expected_calls"
    if [[ "$mode" == silent-rate-limit ]]; then
        # No artifact is reported missing, so metadata is left alone and only time is added.
        test "$(tail -n 1 "$CALLS")" = "$(head -n 1 "$CALLS")"
    elif [[ "$expected_calls" == 2 ]]; then
        test "$(tail -n 1 "$CALLS")" = "--refresh-dependencies $(head -n 1 "$CALLS")"
        grep -q '::warning title=Gradle repository status::' "$work/$mode.out"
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
verify compose-plugin 0 2
verify silent-rate-limit 0 2
cat > "$work/sleep" <<'SH'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$SLEEPS"
SH
chmod +x "$work/sleep"
export SLEEPS="$work/sleeps"
for mode in rate-limit-success rate-limit-failure server-503; do
    status=0
    : > "$CALLS"
    : > "$SLEEPS"
    PATH="$work:$PATH" MODE="$mode" bash ci/run-android-gradle.sh "$work/gradle" "$work/$mode.log" \
        --project-dir android :app:assembleDebug > "$work/$mode.out" || status=$?
    if [[ "$mode" == rate-limit-success || "$mode" == server-503 ]]; then
        test "$status" = 0
    else
        # A retried 429 that persists is reported as "re-run me", never as a test failure.
        test "$status" = 75
        grep -Fq '::error title=Gradle repository status::HTTP 429' "$work/$mode.out"
        grep -Fq '::warning title=Gradle repository::still rate-limited after the single retry; this run did not build' "$work/$mode.out"
    fi
    test "$(cat "$SLEEPS")" = 30
    test "$(wc -l < "$CALLS")" = 2
    test "$(head -n 1 "$CALLS")" = "$(tail -n 1 "$CALLS")"
    ! grep -q -- '--refresh-dependencies' "$CALLS"
done
# A 429 on a non-classpath dependency retries once after a bounded pause.
cat > "$work/gradle-repo" <<'SH'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >> "$CALLS"
[[ $(wc -l < "$CALLS") -ge 2 ]] && exit 0
printf "* What went wrong:\n> Could not GET 'https://repo.example/androidx/core/1.0/core-1.0.pom'.\n"
printf '   > Received status code 429 from server: Too Many Requests\n'
exit 1
SH
chmod +x "$work/gradle-repo"
: > "$CALLS"
: > "$SLEEPS"
status=0
PATH="$work:$PATH" bash ci/run-android-gradle.sh "$work/gradle-repo" "$work/repo429.log" \
    --project-dir android :app:assembleDebug > "$work/repo429.out" || status=$?
test "$status" = 0
test "$(wc -l < "$CALLS")" = 2
test "$(cat "$SLEEPS")" = 30
grep -q '::warning title=Gradle repository status::' "$work/repo429.out"
! grep -q -- '--refresh-dependencies' "$CALLS"

status=0
: > "$CALLS"
MODE=retry-success bash ci/run-android-gradle.sh "$work/gradle" "$work/offline.log" \
    --offline --project-dir android :app:assembleDebug > "$work/offline.out" || status=$?
test "$status" = 1
test "$(wc -l < "$CALLS")" = 1
! grep -q -- '--refresh-dependencies' "$CALLS"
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
   > Could not GET 'https://repo.maven.apache.org/maven2/private-fixture?token=fixture-private'. Received status code 429 from server: Too Many Requests
   > Could not GET 'https://repo.maven.apache.org.example.invalid/private-fixture'. Received status code 403 from server: Forbidden
* Try:
LOG
python3 ci/gradle-diagnostic.py "$work/diagnostic.log" > "$work/diagnostic.out"
grep -Fq '::error title=Gradle repository status::HTTP 502' "$work/diagnostic.out"
grep -Fq '::error title=Gradle repository origin::Maven Central HTTP 429' "$work/diagnostic.out"
! grep -q '::error title=Gradle repository origin::.*HTTP 403' "$work/diagnostic.out"
! grep -Eq 'fixture-private|private-fixture|example[.]invalid|repo.maven.apache.org' "$work/diagnostic.out"
echo 'Gradle retry fixture passed'
