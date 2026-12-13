# F4 Android build evidence

`49081108502` failed at bridge-artifact retrieval (HTTP error). The same digest-verified JNA AAR can be extracted from the pin's public codeload archive; CI checks its original SHA256 before use. First separate push job `150976329966` reached Kotlin compilation, then failed; diagnostic detail is being isolated. Do not use either run as an installation artifact.

`49081878896` rejected `kotlin.sourceSets.named("main")` in AGP's built-in Kotlin configuration. The PR companion `49081882127` instead failed fetching `kotlin-stdlib:2.4.0` at plugin configuration. The next input uses the Android source-set Kotlin directory, not the standalone Kotlin plugin's source-set container. Host verify remained green.


[`ded4105`, PR run 49082250628](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49082250628) passed host verification, Android cross-build, Gradle build/lint/test and debug APK verification (arm64 only; 16 KiB ELF and ZIP alignment; size and debug signature checks). Artifact `tg-cloud-arm64-v8a-debug` ID `16662477998`: APK 4,421,746 B, Rust 2,699,736 B, JNA 176,520 B. This is build evidence, not a successful device installation or startup.

`58b2deb` introduced the debug-only x86_64 variant, keeping the ARM64 verifier unchanged. First emulator run `49082828620` failed in teardown while removing the temporary AVD. `8dc904c` waits for emulator shutdown and preserves the assertion exit status. The [re-run on the new commit](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49083341718) passed startup and process reopen, with report artifact `16663057772`.

On the same commit, [CI 49083341702](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49083341702) passed Rust fmt/Clippy/tests/build and ARM64 APK verification. Artifact `16663126830`: APK 4,424,024 B, Rust 2,702,016 B, JNA 176,520 B; no ARM64 runtime proof.

`5f23b64` [push 49084951623](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49084951623) and [PR 49084957720](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49084957720) passed host and APK checks. Push artifact `16663938343`: APK 4,424,960 B, Rust 2,702,952 B, JNA 176,520 B. This confirms packaging the v6 schema, not native ARM64 execution.

`94e9d2b` [PR CI 49086305044](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49086305044) passed Rust with snapshot fixture tests and ARM64 APK verification (artifact `16663904375`; APK 4,425,458 B, Rust 2,703,448 B, JNA 176,520 B). The initial independent [push run](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49086301435/attempts/1) passed Rust but could not resolve `kotlin-stdlib:2.4.0` during Gradle configuration; the [second attempt](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49086301435/attempts/2) passed without changing dependencies or verification. Separate [API 35 x86_64 startup smoke](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49086301433) passed (report `16664921700`); neither APK verification nor the smoke exercises snapshot uploads on Android.
