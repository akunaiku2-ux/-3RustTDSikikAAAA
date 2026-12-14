#!/usr/bin/env bash
# The published failure report must contain the actual cause, not just progress
# noise, and must never leak a credential. These fixtures are the two log shapes
# that actually reached ci-feedback: Gradle/Android and Rust.
set -euo pipefail

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

cat > "$work/gradle.log" <<'LOG'
> Task :app:preBuild UP-TO-DATE
Starting a Gradle Daemon
FAILURE: Build failed with an exception.
* What went wrong:
A problem occurred configuring project ':app'.
> Could not resolve all artifacts for configuration 'classpath'.
   > Could not download kotlin-stdlib-jdk8-2.2.10.jar (org.jetbrains.kotlin:kotlin-stdlib-jdk8:2.2.10)
      > Could not get resource 'https://repo.maven.apache.org/maven2/x'.
         > Could not GET 'https://repo.maven.apache.org/maven2/x'. Received status code 429 from server: Too Many Requests
* Try:
> Run with --stacktrace option to get the stack trace.
BUILD FAILED in 42s
::error title=Android build::Stage gradle failed (line 70, exit 1)
LOG
bash ci/sanitize-failure-log.sh < "$work/gradle.log" > "$work/gradle.out"
for line in 'FAILURE: Build failed' '* What went wrong' \
    'A problem occurred configuring' 'Could not download kotlin-stdlib-jdk8' \
    'Received status code 429' 'Stage gradle failed'; do
    grep -Fq -- "$line" "$work/gradle.out"
done
! grep -Fq 'Starting a Gradle Daemon' "$work/gradle.out"
! grep -Fq 'BUILD FAILED' "$work/gradle.out"
! grep -Fq 'UP-TO-DATE' "$work/gradle.out"

cat > "$work/rust.log" <<'LOG'
   Compiling tg-core v0.1.0
error[E0596]: cannot borrow `queue` as mutable, as it is not declared as mutable
   --> crates/tg-core/tests/offline.rs:551:9
    |
551 |     let queue = Queue::open(&path)?;
test offline::prune_keeps_orphaned_folders ... FAILED
failures:
    offline::prune_keeps_orphaned_folders
LOG
bash ci/sanitize-failure-log.sh < "$work/rust.log" > "$work/rust.out"
for line in 'error[E0596]' 'crates/tg-core/tests/offline.rs:551:9' \
    'let queue = Queue::open' 'prune_keeps_orphaned_folders ... FAILED'; do
    grep -Fq -- "$line" "$work/rust.out"
done
! grep -Fq 'Compiling tg-core' "$work/rust.out"

# Redaction still applies after filtering.
{ echo 'error: token ghp_abcdefghijklmnopqrstuvwx leaked'; } \
    | bash ci/sanitize-failure-log.sh \
    | sed -E 's/gh[pousr]_[A-Za-z0-9]{16,}/[REDACTED]/g' > "$work/redact.out"
grep -Fq 'error: token [REDACTED] leaked' "$work/redact.out"
! grep -Fq 'ghp_' "$work/redact.out"

echo 'Sanitizer fixture passed'
