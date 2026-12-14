#!/usr/bin/env bash
set -euo pipefail

work=${1:?scratch directory}
dest=android/app/build/rust-deps
mkdir -p "$dest"
stage=jna-download
trap 'printf "::error title=Bridge artifact::Stage %s failed (exit %s)\n" "$stage" "$?"' ERR
jna_commit=1a91122853f6ab6f1fb2a4a284a6cf2ed8af0a4d
# Use the immutable codeload snapshot, not the shared runner's API quota.
curl --fail --silent --show-error --location --retry 2 --max-time 120 \
    --output "$work/jna.tar.gz" "https://codeload.github.com/java-native-access/jna/tar.gz/$jna_commit"
tar -xzOf "$work/jna.tar.gz" "jna-$jna_commit/dist/jna.aar" > "$work/jna.aar"
stage=verify-download
printf '%s\n' \
    'b57125cb7d16253f0d65a80f7d3a4c3664effa711b8bdbb7f87fb572ce1624ed  jna.aar' | (
    cd "$work" && sha256sum --check --status
)
# Coroutine runtime now comes from Maven (kotlinx-coroutines-android), so the
# Kotlin compiler distribution is no longer downloaded here.
stage=stage-jna
install -m644 "$work/jna.aar" "$dest/jna.aar"
