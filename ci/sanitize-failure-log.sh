#!/usr/bin/env bash
# Reduce a failing step log to its diagnostic lines, then leave redaction to the
# caller. Kept separate from the publisher so the filtering is unit-testable
# without git, network access, or a GitHub token.
set -euo pipefail

# Gradle wraps the real cause in a "What went wrong" block whose lines carry no
# prefix, so that block is copied verbatim (bounded) rather than pattern-matched.
awk '
    /\* What went wrong/ { block = 1; print; next }
    block && /^(\* |BUILD FAILED|FAILURE:)/ { block = 0 }
    block { if (++lines <= 40) print; next }
    { print }
' | grep -a -E \
    -e '^[A-Za-z0-9_./-]+\.[A-Za-z0-9]+:[0-9]+:[0-9]+' \
    -e '^[[:space:]]*[0-9]*[[:space:]]*\|' \
    -e '^[[:space:]]*--> ' \
    -e '^[[:space:]]*[0-9]+ \|' \
    -e '^[[:space:]]*(error|warning|note|help)(\[[A-Za-z0-9_]+\])?:' \
    -e 'test .* FAILED' \
    -e '^\.\.\.' \
    -e '^ *= ' \
    -e '^FAILURE: ' \
    -e '^\* What went wrong' \
    -e '^\* Try' \
    -e '> Task .* FAILED' \
    -e 'Execution failed for task' \
    -e '^e: ' \
    -e '::error title=' \
    -e '^Stage [A-Za-z0-9-]+ failed' \
    -e "^A problem occurred" \
    -e "^Could not (resolve|download|GET|find|get)" \
    -e "^[[:space:]]*>.*(status code|Could not|already been|Unresolved|error:)" \
    -e '^[[:space:]]+> ' \
    || true
