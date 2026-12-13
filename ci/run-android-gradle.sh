#!/usr/bin/env bash
set -euo pipefail

# Run the exact build once, then refresh dependency metadata once only for the
# recurring AGP buildscript resolution failure. Never retry compilation or lint.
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
    echo '::warning title=Gradle dependency resolution::Kotlin stdlib 2.4.0 could not resolve on the buildscript classpath; retrying once with refreshed metadata'
    if run_gradle "$log.retry" --refresh-dependencies "$@"; then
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
