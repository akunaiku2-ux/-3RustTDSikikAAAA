#!/usr/bin/env bash
# Publish a bounded, redacted failure report to the `ci-feedback` branch.
#
# The project's public job logs live on a host that some clients cannot reach, so a
# failing gate copies its own diagnostics into `reports/<run_id>.md` on one dedicated
# branch. Only the 30 newest reports are kept. The script never runs for pull requests
# from forks, never writes another repository, and refuses to run without an explicit
# report path.
set -Eeuo pipefail

report=${1:?Path to the failing step's log required}
shift || true
: "${GITHUB_REPOSITORY:?}" "${GITHUB_RUN_ID:?}" "${GITHUB_TOKEN:?}"
[[ $(id -u) -ne 0 ]] || { echo 'Refusing to run as root' >&2; exit 2; }
[[ -s "$report" ]] || { echo 'Empty report; nothing to publish' >&2; exit 0; }

branch=ci-feedback
limit=30
# Keep only diagnostics, drop progress spam, and redact anything token-like.
sanitize() {
    grep -a -E '(^error(\[[A-Z0-9]+\])?:|^warning:|^test .* FAILED|^---- .* stdout ----|panicked|^  left|^ right|assert|^note: |^help: |^[A-Za-z0-9_./-]+\.rs:[0-9]+:[0-9]+)' || true
}
redact() {
    sed -E \
        -e 's/(gh[pousr]_[A-Za-z0-9]{16,})/[REDACTED]/g' \
        -e 's/(eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,})/[REDACTED]/g' \
        -e 's/([0-9]{6,}:[A-Za-z0-9_-]{30,})/[REDACTED]/g'
}

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
git -C "$work" init --quiet --initial-branch="$branch"
git -C "$work" remote add origin "https://github.com/${GITHUB_REPOSITORY}.git"
git -C "$work" config user.name 'github-actions[bot]'
git -C "$work" config user.email '41898282+github-actions[bot]@users.noreply.github.com'
if git -C "$work" fetch --quiet --depth=1 origin "$branch"; then
    git -C "$work" reset --quiet --hard FETCH_HEAD
fi
mkdir -p "$work/reports"
{
    printf '# Run %s\n\n' "$GITHUB_RUN_ID"
    printf -- '- Workflow: `%s`\n' "${GITHUB_WORKFLOW:-unknown}"
    printf -- '- Job: `%s`\n' "${GITHUB_JOB:-unknown}"
    printf -- '- Commit: `%s`\n' "${GITHUB_SHA:-unknown}"
    printf -- '- Gate: `%s`\n\n' "${FAILED_GATE:-unknown}"
    printf '```\n'
    sanitize <"$report" | redact | head -200
    printf '```\n'
} >"$work/reports/${GITHUB_RUN_ID}.md"
# Keep the newest reports by run id; the numeric name sorts chronologically.
ls -1 "$work/reports" | sort -r | tail -n +$((limit + 1)) | while IFS= read -r old; do
    git -C "$work" rm --quiet "reports/$old" || rm -f "$work/reports/$old"
done
git -C "$work" add -A
git -C "$work" commit --quiet --message "ci: report for run ${GITHUB_RUN_ID}"
git -C "$work" push --quiet "https://x-access-token:${GITHUB_TOKEN}@github.com/${GITHUB_REPOSITORY}.git" \
    "HEAD:${branch}"
echo "Published reports/${GITHUB_RUN_ID}.md to ${branch}"
