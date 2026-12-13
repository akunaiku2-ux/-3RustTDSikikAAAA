# F4 Android build evidence

`49081108502` failed at bridge-artifact retrieval (HTTP error). The same digest-verified JNA AAR can be extracted from the pin's public codeload archive; CI checks its original SHA256 before use. First separate push job `150976329966` reached Kotlin compilation, then failed; diagnostic detail is being isolated. Do not use either run as an installation artifact.

`49081878896` rejected `kotlin.sourceSets.named("main")` in AGP's built-in Kotlin configuration. The PR companion `49081882127` instead failed fetching `kotlin-stdlib:2.4.0` at plugin configuration. The next input uses the Android source-set Kotlin directory, not the standalone Kotlin plugin's source-set container. Host verify remained green.


[`ded4105`, PR run 49082250628](https://github.com/akunaiku2-ux/-3RustTDSikikAAAA/actions/runs/49082250628) passed host verification, Android cross-build, Gradle build/lint/test and debug APK verification (arm64 only; 16 KiB ELF and ZIP alignment; size and debug signature checks). Artifact `tg-cloud-arm64-v8a-debug` ID `16662477998`: APK 4,421,746 B, Rust 2,699,736 B, JNA 176,520 B. This is build evidence, not a successful device installation or startup.
