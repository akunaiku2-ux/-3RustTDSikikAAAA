// AGP 9 ships Kotlin support built in and runs Kotlin Gradle plugin 2.2.10
// unless the build pins another release. The Compose compiler plugin must
// match the Kotlin compiler version, so pin KGP 2.4.21 (the compose plugin
// version below) on the buildscript classpath, next to AGP, where both load
// from one classloader. See https://kotl.in/gradle/agp-built-in-kotlin
buildscript {
    repositories {
        mavenCentral()
    }
    dependencies {
        classpath("org.jetbrains.kotlin:kotlin-gradle-plugin:2.4.21")
    }
}

plugins {
    id("com.android.application") version "9.5.3" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.21" apply false
}
