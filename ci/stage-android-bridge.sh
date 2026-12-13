#!/usr/bin/env bash
set -euo pipefail

work=${1:?scratch directory}
dest=android/app/build/rust-deps
mkdir -p "$dest"
curl --fail --silent --show-error --location --retry 2 --max-time 120 \
    --header 'Accept: application/vnd.github.raw+json' --output "$work/jna.aar" \
    'https://api.github.com/repos/java-native-access/jna/contents/dist/jna.aar?ref=1a91122853f6ab6f1fb2a4a284a6cf2ed8af0a4d'
curl --fail --silent --show-error --location --retry 2 --max-time 120 \
    --output "$work/kotlin.zip" \
    https://github.com/JetBrains/kotlin/releases/download/v2.4.21/kotlin-compiler-2.4.21.zip
(
    cd "$work"
    printf '%s\n' \
        'b57125cb7d16253f0d65a80f7d3a4c3664effa711b8bdbb7f87fb572ce1624ed  jna.aar' \
        '7cc140e76daf416a0424a5557f99afd7ca89ebd463ea1101261e3e01c33e75cd  kotlin.zip' | sha256sum --check
)
install -m644 "$work/jna.aar" "$dest/jna.aar"
unzip -p "$work/kotlin.zip" kotlinc/lib/kotlinx-coroutines-core-jvm.jar > "$dest/coroutines.jar"
test -s "$dest/coroutines.jar"
