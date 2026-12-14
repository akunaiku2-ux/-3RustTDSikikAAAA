#!/usr/bin/env bash
# Publish a bounded, redacted failure report to the ci-feedback branch.
#
# Public job logs live on a host that some clients cannot reach, so a failing gate
# copies its own diagnostics into reports/<run_id>.md on one dedicated branch. Only
# the 30 newest reports are kept. The escaping/redaction order matters: the report
# is fenced, so filtering must not import log lines that break the fence. The script never runs for fork pull requests, never
# writes another repository, and refuses an empty or missing input.
set -Eeuo pipefail

report=${1:?Path to the failing step log required}
: "${GITHUB_REPOSITORY:?}" "${GITHUB_RUN_ID:?}" "${GITHUB_TOKEN:?}"
[[ -s "$report" ]] || { echo 'Empty report; nothing to publish' >&2; exit 0; }

branch=ci-feedback
limit=30

# The line filter lives in its own script so it can be tested offline.
sanitizer="$(dirname "$0")/sanitize-failure-log.sh"

redact() {
    sed -E \
        -e 's/gh[pousr]_[A-Za-z0-9]{16,}/[REDACTED]/g' \
        -e 's/eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}/[REDACTED]/g' \
        -e 's/[0-9]{6}:[A-Za-z0-9_-]{30,}/[REDACTED]/g' \
        -e "s#(https?://[^[:space:]'\"]*)\\?[^[:space:]'\"]*#\\1?[REDACTED]#g"
}

fence() {
    printf '%s\n' '```'
}

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
git -C "$work" init --quiet --initial-branch="$branch"
git -C "$work" remote add origin "https://github.com/${GITHUB_REPOSITORY}.git"
git -C "$work" config user.name 'github-actions[bot]'
git -C "$work" config user.email '41898282+github-actions[bot]@users.noreply.github.com'
git -C "$work" config core.hooksPath /dev/null
# Machine-local excludes file so `/tmp` in a diagnostic never lands in the report.
printf 'tmp/\n' > "$work/.git/info/exclude"
if git -C "$work" fetch --quiet --depth=1 origin "$branch" 2>/dev/null; then
    git -C "$work" reset --quiet --hard FETCH_HEAD
    echo "Base: existing ${branch} at $(git -C "$work" rev-parse --short=7 HEAD)"
else
    echo "Base: no ${branch} yet; starting a fresh one"
fi
mkdir -p "$work/reports"
git -C "$work" commit --quiet --allow-empty --message 'ci: initialize feedback reports'
{
    printf '# Run %s\n\n' "$GITHUB_RUN_ID"
    printf -- '- Workflow: %s\n' "${GITHUB_WORKFLOW:-unknown}"
    printf -- '- Job: %s\n' "${GITHUB_JOB:-unknown}"
    printf -- '- Commit: %s\n' "${GITHUB_SHA:-unknown}"
    printf -- '- Gate: %s\n\n' "${FAILED_GATE:-unknown}"
    fence
    bash "$sanitizer" <"$report" | redact | head -200
    fence
} >"$work/reports/${GITHUB_RUN_ID}.md"
# Numeric file names sort chronologically; keep the newest `limit` reports.
# Non-numeric names (manual probes, fixtures) are never counted and never kept:
# they are not real runs and they would sort ahead of the newest reports.
# `grep` returns 1 when nothing matches; under `pipefail` that would abort the
# publisher exactly when the directory is already clean.
{ ls -1 "$work/reports" | grep -E '^[0-9]+\.md$' || true; } | sort -r \
    | tail -n +$((limit + 1)) | while IFS= read -r old; do
    git -C "$work" rm --quiet "reports/$old" 2>/dev/null || rm -f "$work/reports/$old"
done
{ ls -1 "$work/reports" | grep -Ev '^[0-9]+\.md$' || true; } | while IFS= read -r stray; do
    git -C "$work" rm --quiet "reports/$stray" 2>/dev/null || rm -f "$work/reports/$stray"
done
git -C "$work" add -A
git -C "$work" commit --quiet --message "ci: report for run ${GITHUB_RUN_ID}" --allow-empty
if git -C "$work" diff --quiet FETCH_HEAD HEAD 2>/dev/null; then
    echo 'Report identical to the existing one; nothing pushed'
    exit 0
fi
git -C "$work" push --quiet \
    "https://x-access-token:${GITHUB_TOKEN}@github.com/${GITHUB_REPOSITORY}.git" "HEAD:${branch}"
echo "Published reports/${GITHUB_RUN_ID}.md to ${branch}"
