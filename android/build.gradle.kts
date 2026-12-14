plugins {
    // Declared at the top level so Gradle aligns AGP's built-in Kotlin with the
    // Compose compiler version it ships alongside (AGP 9 documents this
    // alignment for Kotlin plugins >= 2.2.10).
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.21" apply false
}
