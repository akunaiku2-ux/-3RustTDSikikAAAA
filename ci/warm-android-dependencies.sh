#!/usr/bin/env bash
set -euo pipefail

# Resolve Gradle's buildscript and app classpaths before the real build. Maven Central
# throttles bursts of POM requests; resolving once up front means a 429 lands on a cheap,
# retryable step instead of on compile or lint output. Nothing is compiled or installed.
gradle=${1:?Path to the Gradle executable required}
log=${2:?Log path required}

tasks=(:app:dependencies --configuration debugRuntimeClasspath)
if bash ci/run-android-gradle.sh "$gradle" "$log" \
    --console=plain --no-daemon --project-dir android "${tasks[@]}" > /dev/null; then
    echo '::notice title=Android dependencies::buildscript and debug runtime classpaths resolved before the build'
    exit 0
fi
echo '::warning title=Android dependencies::pre-resolution did not complete; the build will resolve dependencies itself'
exit 0
