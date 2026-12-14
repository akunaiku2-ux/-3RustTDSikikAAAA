#!/usr/bin/env bash
set -euo pipefail

# Retry only buildscript classpath resolution failures, never compilation or
# lint. A rate limit backs off without refreshing metadata (twice if it
# repeats); other resolution hiccups get one retry with refreshed metadata.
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

classpath_failure() {
    grep -Fq "Could not resolve all artifacts for configuration 'classpath'." "$1" &&
        ! grep -Eq '(^e:|Execution failed for task)' "$1"
}

kotlin_classpath_artifact() {
    # Any Kotlin artifact on the buildscript classpath, including plugin markers.
    grep -Eq 'Could not (find|resolve) org[.]jetbrains[.]kotlin([.][a-z]+)*:[^:[:space:]]+:[0-9]+[.][0-9]+[.][0-9]+[.]?([[:space:]]|$)' "$1"
}

rate_limited() {
    grep -Eiq 'status( code)?[[:space:]]+429([^0-9]|$)' "$1"
}

retryable_failure() {
    if classpath_failure "$1" && { kotlin_classpath_artifact "$1" || rate_limited "$1"; }; then
        return 0
    fi
    # A Kotlin plugin marker that fails to resolve is a transient lookup
    # problem in practice; retry it once with refreshed metadata.
    grep -Fq "was not found in any of the following sources" "$1" &&
        grep -Eq 'org[.]jetbrains[.]kotlin' "$1" &&
        ! grep -Eq '(^e:|Execution failed for task)' "$1"
}

if run_gradle "$log" "$@"; then
    exit 0
else
    first_status=$?
fi

if [[ "$online" == true && "$first_status" == 1 ]] && retryable_failure "$log"; then
    retry_args=("$@")
    if rate_limited "$log"; then
        echo '::warning title=Gradle dependency resolution::Buildscript classpath resolution was rate-limited; waiting 20 seconds before one retry without refreshing metadata'
        sleep 20
    else
        echo '::warning title=Gradle dependency resolution::Kotlin plugin classpath could not resolve; retrying once with refreshed metadata'
        retry_args=(--refresh-dependencies "$@")
    fi
    if run_gradle "$log.retry" "${retry_args[@]}"; then
        exit 0
    else
        final_status=$?
    fi
    # A repeated rate limit on the retry gets one longer backoff as a last attempt.
    if [[ "$final_status" == 1 ]] && classpath_failure "$log.retry" && rate_limited "$log.retry"; then
        echo '::warning title=Gradle dependency resolution::Buildscript classpath is still rate-limited; waiting 60 seconds for the final attempt'
        sleep 60
        if run_gradle "$log.retry" "${retry_args[@]}"; then
            exit 0
        else
            final_status=$?
        fi
    fi
    # A rate-limited attempt can leave a poisoned POM in the cache; the final
    # attempt refreshes metadata so a truncated download is fetched again.
    if [[ "$final_status" == 1 ]] && retryable_failure "$log.retry" &&
        [[ " ${retry_args[*]} " != *" --refresh-dependencies "* ]]; then
        echo '::warning title=Gradle dependency resolution::Rate-limited metadata may be stale; retrying once with refreshed dependencies'
        if run_gradle "$log.retry" --refresh-dependencies "${retry_args[@]}"; then
            exit 0
        else
            final_status=$?
        fi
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
