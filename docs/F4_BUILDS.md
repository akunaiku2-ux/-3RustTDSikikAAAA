# F4 Android build evidence

`49081108502` failed at bridge-artifact retrieval (HTTP error). The same digest-verified JNA AAR can be extracted from the pin's public codeload archive; Ci checks its original SHA256 before use. First separate push job `150976329966` reached Kotlin compilation, then failed; diagnostic detail is being isolated. Do not use either run as an installation artifact.

`49081878896` rejected `kotlin.sourceSets.named("main")` in AGP's built-in Kotlin configuration. The PR companion `49081882127` instead failed fetching `kotlin-stdlib:2.4.0` at plugin configuration. The next input uses the Android source-set Kotlin directory, not the standalone Kotlin plugin's source-set container. Host verify remained green.
