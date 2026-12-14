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
if [[ $MODE == embeddable ]]; then
    if [[ $1 == --refresh-dependencies ]]; then
        exit 0
    fi
    printf "* What went wrong:\nCould not resolve all artifacts for configuration 'classpath'.\n> Could not resolve org.jetbrains.kotlin:kotlin-compiler-embeddable:2.4.0.\n"
    exit 1
fi
if [[ $MODE == plugin-missing ]]; then
    if [[ $1 == --refresh-dependencies ]]; then
        exit 0
    fi
    printf "* What went wrong:\nPlugin [id: 'org.jetbrains.kotlin.plugin.compose', version: '2.4.21', apply: false] was not found in any of the following sources:\n- Plugin Repositories (could not resolve plugin artifact)\n"
    exit 1
fi
if [[ $MODE == unrelated ]]; then
    printf "* What went wrong:\nCould not resolve all artifacts for configuration 'classpath'.\n> Could not resolve example:unrelated:2.4.0.\n"
    exit 1
fi
if [[ $MODE == retry-success && $1 == --refresh-dependencies ]]; then
    exit 0
fi
if [[ $MODE == rate-limit-success && $(wc -l < "$CALLS") == 2 ]]; then
    exit 0
fi
printf "* What went wrong:\nCould not resolve all artifacts for configuration 'classpath'.\n> Could not resolve org.jetbrains.kotlin:kotlin-stdlib:2.4.0.\n"
if [[ $MODE == rate-limit-* ]]; then
    printf '   > Received status code 429 from server: Too Many Requests\n'
fi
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
verify embeddable 0 2
verify plugin-missing 0 2
cat > "$work/sleep" <<'SH'
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$SLEEPS"
SH
chmod +x "$work/sleep"
export SLEEPS="$work/sleeps"
for mode in rate-limit-success rate-limit-failure; do
    status=0
    : > "$CALLS"
    : > "$SLEEPS"
    PATH="$work:$PATH" MODE="$mode" bash ci/run-android-gradle.sh "$work/gradle" "$work/$mode.log" \
        --project-dir android :app:assembleDebug > "$work/$mode.out" || status=$?
    if [[ "$mode" == rate-limit-success ]]; then
        test "$status" = 0
        test "$(cat "$SLEEPS")" = 20
        test "$(wc -l < "$CALLS")" = 2
        ! grep -q -- '--refresh-dependencies' "$CALLS"
        test "$(head -n 1 "$CALLS")" = "$(tail -n 1 "$CALLS")"
    else
        test "$status" = 1
        grep -Fq '::error title=Gradle repository status::HTTP 429' "$work/$mode.out"
        # Repeated rate limits earn one longer backoff, then a final attempt
        # that refreshes metadata to drop any poisoned POM from the cache.
        test "$(cat "$SLEEPS")" = $'20\n60'
        test "$(wc -l < "$CALLS")" = 4
        ! grep -q -- '--refresh-dependencies' <(head -n 3 "$CALLS")
        grep -q -- '--refresh-dependencies' <(tail -n 1 "$CALLS")
    fi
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
test "$(cat "$SLEEPS")" = 60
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
