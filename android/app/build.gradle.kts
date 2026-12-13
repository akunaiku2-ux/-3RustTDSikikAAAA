plugins {
    id("com.android.application") version "9.3.3"
}

android {
    namespace = "app.tgcloud.drive"
    compileSdk = 37
    buildToolsVersion = "37.0.0"

    defaultConfig {
        applicationId = "app.tgcloud.drive"
        minSdk = 26
        targetSdk = 37
        versionCode = 1
        versionName = "0.1.0-offline"
        ndk.abiFilters.add("arm64-v8a")
    }

    buildTypes.named("release") {
        isMinifyEnabled = true
        proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "bridge.pro")
    }

    sourceSets.named("main") {
        // The CI script stages this directory before Gradle starts; this SourceSet accepts a File.
        jniLibs.srcDir(layout.buildDirectory.dir("rust-libs").get().asFile)
    }
}

dependencies {
    implementation(files(layout.buildDirectory.file("rust-deps/jna.aar").get().asFile))
    implementation(files(layout.buildDirectory.file("rust-deps/coroutines.jar").get().asFile))
}

kotlin.sourceSets.named("main") {
    kotlin.srcDir(layout.buildDirectory.dir("rust-kotlin").get().asFile)
}
