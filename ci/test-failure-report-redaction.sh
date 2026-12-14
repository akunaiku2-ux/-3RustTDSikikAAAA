#!/usr/bin/env bash
# A published report is public. Query strings and token-shaped strings must be
# gone before the fence is written, including inside Gradle's URL-rich block.
set -euo pipefail

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
# shellcheck disable=SC1091
eval "$(sed -n '/^redact() {/,/^}/p' ci/publish-failure-report.sh)"

cat > "$work/in" <<'LOG'
error: could not fetch https://repo.example/a.jar?token=fixture-private&sig=zzz
error: bot token 123456:ABCDEFGHIJKLMNOPQRSTUVWXYZ012345 leaked
error: github token ghp_abcdefghijklmnopqrstuvwx leaked
error: bare url https://repo.example/plain stayed intact
LOG
redact < "$work/in" > "$work/out"
! grep -Fq 'fixture-private' "$work/out"
! grep -Fq 'ABCDEFGHIJKLMNOPQRSTUVWXYZ012345' "$work/out"
! grep -Fq 'ghp_' "$work/out"
grep -Fq 'https://repo.example/plain stayed intact' "$work/out"
grep -Fq 'https://repo.example/a.jar?[REDACTED]' "$work/out"
echo 'Failure report redaction fixture passed'
