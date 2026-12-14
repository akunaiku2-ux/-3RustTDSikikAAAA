#!/usr/bin/env bash
set -euo pipefail

# Retry only the known AGP buildscript resolution failure, at most once.
# A rate limit gets a brief backoff, not a full dependency refresh.
# Never retry offline builds, compilation or lint.
gradle=${1:?Path to the Gradle executable required}
log=${2:?Log path required}
shift 2

# Maven Central throttles hosted runners; route downloads through Google's documented
# mirror. An init script applies to every build on this machine and changes no project file.
init_dir="${GRADLE_USER_HOME:-$HOME/.gradle}/init.d"
mirror_init=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)/gradle/maven-central-mirror.gradle
mkdir -p "$init_dir"
cp "$mirror_init" "$init_dir/maven-central-mirror.gradle"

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
# classpath, and a 429 from a dependency repository. Maven Central answers the Compose
# plugin's POM requests with 429 often enough that the message is sometimes only
# "Could not resolve org.jetbrains.kotlin:<plugin>:<version>" with no status line, so a
# buildscript-classpath failure that names no artifact as missing is treated the same way.
# A real failure still surfaces after exactly one retry.
classpath_failure=false
silent_resolution_failure=false
rate_limited=false
if [[ "$online" == true && "$first_status" == 1 ]] &&
    ! grep -Eq '(^e:|Execution failed for task)' "$log"; then
    if grep -Fq "Could not resolve all artifacts for configuration 'classpath'." "$log"; then
        if grep -Eq 'Could not (find|resolve) org\.jetbrains\.kotlin:(kotlin-stdlib|kotlin-gradle-plugin|plugin\.compose)[^ ]*' "$log"; then
            classpath_failure=true
        elif ! grep -Fq 'Could not find' "$log"; then
            # No artifact is reported missing, so this is a transient resolution failure.
            classpath_failure=true
            silent_resolution_failure=true
        fi
    fi
    # A 429 or a 5xx while downloading a dependency is the repository failing, not the
    # code: a 503 from Google Maven on a Compose AAR is the same class of noise.
    if grep -Eq 'Could not (resolve|download|GET)' "$log" &&
        grep -Eiq 'status( code)?[[:space:]]+(429|5[0-9]{2})([^0-9]|$)' "$log"; then
        rate_limited=true
    fi
fi
# One bounded retry for a repository failure. Two classes count:
#   * a buildscript-classpath artifact that did not resolve (rate-limited Kotlin plugins),
#   * any artifact download that received HTTP 429 or 5xx.
# Both are infrastructure noise, not a code fault; retry once after a short backoff with the
# same arguments. Compilation, lint and test failures are never retried. If the retry meets
# the same repository failure the run stops with exit 75 and says plainly that it must be
# re-run, rather than looking like a test failure.
repo_failure=false
if [[ $rate_limited == true ]]; then
    repo_failure=true
elif [[ $classpath_failure == true ]]; then
    repo_failure=true
fi
if [[ "$repo_failure" == true ]]; then
    retry_args=("$@")
    if [[ $silent_resolution_failure == true ]]; then
        echo '::warning title=Gradle repository status::A repository did not resolve a buildscript artifact; waiting 30 seconds before one retry'
        sleep 30
    elif [[ $classpath_failure == true ]] &&
        ! grep -Eiq 'status( code)?[[:space:]]+(429|5[0-9]{2})([^0-9]|$)' "$log"; then
        echo '::warning title=Gradle repository status::A buildscript classpath artifact did not resolve; retrying once with refreshed metadata'
        retry_args=(--refresh-dependencies "$@")
    else
        echo '::warning title=Gradle repository status::A repository answered HTTP 429 or 5xx; waiting 30 seconds before one retry'
        sleep 30
    fi
    if run_gradle "$log.retry" "${retry_args[@]}"; then
        exit 0
    else
        final_status=$?
    fi
    if [[ "$final_status" != 74 ]]; then
        python3 ci/gradle-diagnostic.py "$log.retry"
        if grep -Eiq 'status( code)?[[:space:]]+(429|5[0-9]{2})([^0-9]|$)' "$log.retry" ||
            [[ $silent_resolution_failure == true ]]; then
            printf '::warning title=Gradle repository::still rate-limited after the single retry; this run did not build\n'
            printf '::notice title=Gradle repository::dependency resolution is infrastructure, not a code failure; re-run this job\n'
            exit 75
        fi
    fi
    exit "$final_status"
fi

if [[ "$first_status" != 74 ]]; then
    python3 ci/gradle-diagnostic.py "$log"
fi
exit "$first_status"
