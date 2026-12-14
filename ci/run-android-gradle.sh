#!/usr/bin/env bash
set -euo pipefail

# Retry only the known AGP buildscript resolution failure, at most once.
# A rate limit gets a brief backoff, not a full dependency refresh.
# Never retry offline builds, compilation or lint.
gradle=${1:?Path to the Gradle executable required}
log=${2:?Log path required}
shift 2

online=true
for arg in "$@"; do
    if [[ "$arg" == --offline ]]; then
        online=false
        break
    fi
done

run_gradle() {
    local output=$1
    shift
    if "$gradle" "$@" 2>&1 | tee "$output"; then
        return 0
    else
        local codes=("${PIPESTATUS[@]}")
        if (( codes[1] != 0 )); then
            # A failed log write must not be mistaken for a Gradle resolution error.
            return 74
        fi
        return "${codes[0]}"
    fi
}

if run_gradle "$log" "$@"; then
    exit 0
else
    first_status=$?
fi

if [[ "$online" == true && "$first_status" == 1 ]] &&
    grep -Fq "Could not resolve all artifacts for configuration 'classpath'." "$log" &&
    grep -Eq 'Could not (find|resolve) org\.jetbrains\.kotlin:kotlin-stdlib:2\.4\.0[.]([[:space:]]|$)' "$log" &&
    ! grep -Eq '(^e:|Execution failed for task)' "$log"; then
    retry_args=("$@")
    if grep -Eiq 'status( code)?[[:space:]]+429([^0-9]|$)' "$log"; then
        echo '::warning title=Gradle dependency resolution::Kotlin stdlib classpath resolution was rate-limited; waiting 20 seconds before one retry without refreshing metadata'
        sleep 20
    else
        echo '::warning title=Gradle dependency resolution::Kotlin stdlib 2.4.0 could not resolve on the buildscript classpath; retrying once with refreshed metadata'
        retry_args=(--refresh-dependencies "$@")
    fi
    if run_gradle "$log.retry" "${retry_args[@]}"; then
        exit 0
    else
        final_status=$?
    fi
    if [[ "$final_status" != 74 ]]; then
        python3 ci/gradle-diagnostic.py "$log.retry"
    fi
    exit "$final_status"
fi

# A repository rate limit can hit any artifact, not only the buildscript classpath.
# It is transient, so retry the same command once after a bounded pause. The pause
# is a minute because Maven Central rate limits are per-source and 30 seconds is
# demonstrably not enough to clear one. Compilation,
# lint and test failures are never retried.
if [[ "$online" == true && "$first_status" == 1 ]] &&
    grep -Eiq 'status( code)?[[:space:]]+429([^0-9]|$)' "$log" &&
    ! grep -Eq '(^e:|Execution failed for task)' "$log"; then
    echo '::warning title=Gradle repository status::A repository answered HTTP 429; waiting 60 seconds before one retry'
    sleep 60
    if run_gradle "$log.ratelimit" "$@"; then
        exit 0
    else
        first_status=$?
        log="$log.ratelimit"
    fi
fi

if [[ "$first_status" != 74 ]]; then
    python3 ci/gradle-diagnostic.py "$log"
fi
exit "$first_status"
