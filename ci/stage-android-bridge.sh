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
stage=kotlin-download
curl --fail --silent --show-error --location --retry 2 --max-time 120 \
    --output "$work/kotlin.zip" \
    https://github.com/JetBrains/kotlin/releases/download/v2.4.21/kotlin-compiler-2.4.21.zip
stage=verify-downloads
(
    cd "$work"
    printf '%s\n' \
        'b57125cb7d16253f0d65a80f7d3a4c3664effa711b8bdbb7f87fb572ce1624ed  jna.aar' \
        '7cc140e76daf416a0424a5557f99afd7ca89ebd463ea1101261e3e01c33e75cd  kotlin.zip' | sha256sum --check
)
stage=extract-jvm-runtime
install -m644 "$work/jna.aar" "$dest/jna.aar"
unzip -p "$work/kotlin.zip" kotlinc/lib/kotlinx-coroutines-core-jvm.jar > "$dest/coroutines.jar"
test -s "$dest/coroutines.jar"
