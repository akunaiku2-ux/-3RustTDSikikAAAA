plugins {
    id("com.android.application") version "9.5.3"
}

val buildAbi = providers.environmentVariable("TG_ANDROID_TEST_ABI").orElse("arm64-v8a").get()
require(buildAbi == "arm64-v8a" || buildAbi == "x86_64")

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
        ndk.abiFilters.add(buildAbi)
    }

    // An emulator-only ABI build must not produce a release variant.
    buildTypes.named("release") {
        isMinifyEnabled = true
        proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "bridge.pro")
    }

    sourceSets.named("main") {
        // AGP built-in Kotlin reads Android source sets. Keep generated files under build/.
        kotlin.srcDir(layout.buildDirectory.dir("rust-kotlin").get().asFile)
        jniLibs.srcDir(layout.buildDirectory.dir("rust-libs").get().asFile)
    }
}

androidComponents.beforeVariants(androidComponents.selector().withBuildType("release")) {
    if (buildAbi != "arm64-v8a") it.enable = false
}

dependencies {
    implementation(files(layout.buildDirectory.file("rust-deps/jna.aar").get().asFile))
    implementation(files(layout.buildDirectory.file("rust-deps/coroutines.jar").get().asFile))
}
