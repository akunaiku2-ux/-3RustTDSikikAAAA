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

# Two known, bounded failure classes: a missing Kotlin stdlib on the AGP buildscript
# classpath, and a 429 from a dependency repository during resolution. Neither is a code
# failure; retry once with a short backoff and let a real failure surface.
classpath_failure=false
rate_limited=false
if [[ "$online" == true && "$first_status" == 1 ]] &&
    ! grep -Eq '(^e:|Execution failed for task)' "$log"; then
    if grep -Fq "Could not resolve all artifacts for configuration 'classpath'." "$log" &&
        grep -Eq 'Could not (find|resolve) org\.jetbrains\.kotlin:kotlin-stdlib:2\.4\.0[.]([[:space:]]|$)' "$log"; then
        classpath_failure=true
    fi
    if grep -Fq "Could not resolve all" "$log" &&
        grep -Eiq 'status( code)?[[:space:]]+429([^0-9]|$)' "$log"; then
        rate_limited=true
    fi
fi
if [[ "$classpath_failure" == true || "$rate_limited" == true ]]; then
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

if [[ "$first_status" != 74 ]]; then
    python3 ci/gradle-diagnostic.py "$log"
fi
exit "$first_status"
