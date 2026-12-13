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
        versionName = "0.1.0-bootstrap"
        ndk.abiFilters.add("arm64-v8a")
    }

    sourceSets.named("debug") {
        // The CI script stages this directory before Gradle starts; this SourceSet accepts a File.
        jniLibs.srcDir(layout.buildDirectory.dir("rust-libs").get().asFile)
    }
}
