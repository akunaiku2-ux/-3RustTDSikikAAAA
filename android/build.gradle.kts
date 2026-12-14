// AGP 9 ships Kotlin support built in and runs Kotlin Gradle plugin 2.2.10
// unless the build pins another release. The Compose compiler plugin must
// match the Kotlin compiler version, so declare KGP 2.4.21 (same release as
// the compose plugin below) in this top-level plugins block: apply false
// loads it beside AGP in one classloader, which is the mechanism AGP
// documents for overriding the built-in Kotlin version. See
// https://kotl.in/gradle/agp-built-in-kotlin
plugins {
    id("com.android.application") version "9.5.3" apply false
    id("org.jetbrains.kotlin.android") version "2.4.21" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.21" apply false
}
