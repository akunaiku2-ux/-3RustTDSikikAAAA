#!/usr/bin/env bash
set -euo pipefail

kind=${1:?probe name}
elf=${2:?ELF path}
: "${ANDROID_HOME:?Android SDK is required}"
objdump="$ANDROID_HOME/ndk/29.0.14206865/toolchains/llvm/prebuilt/linux-x86_64/bin/llvm-objdump"
"$objdump" -f "$elf" | grep -F 'architecture: aarch64'
"$objdump" -p "$elf" | tee elf-layout.txt | awk '
    $1 == "LOAD" { segments++; if ($NF !~ /^2\*\*[0-9]+$/ || substr($NF, 4) + 0 < 14) bad = 1 }
    END { exit (!segments || bad) }
'
bytes=$(stat -c '%s' "$elf")
needed=$(awk '$1 == "NEEDED" { print $2 }' elf-layout.txt | paste -sd ',' -)
{
    printf '# F2 spike: %s\n\n' "$kind"
    printf -- '- Run: %s/%s/actions/runs/%s\n' "$GITHUB_SERVER_URL" "$GITHUB_REPOSITORY" "$GITHUB_RUN_ID"
    printf -- '- Commit: `%s`\n' "$GITHUB_SHA"
    printf -- '- Android arm64 `%s`: %s bytes, ELF LOAD alignment ≥16 KiB\n' "${elf##*/}" "$bytes"
    printf -- '- Dynamic dependencies: `%s`\n' "$needed"
} > spike-report.md
printf '::notice title=F2 Android ELF::%s: %s bytes; NEEDED %s\n' "$kind" "$bytes" "$needed"
cat spike-report.md >> "$GITHUB_STEP_SUMMARY"
