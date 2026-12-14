plugins {
    id("com.android.application") version "9.5.3"
    id("org.jetbrains.kotlin.plugin.compose")
}

val buildAbi = providers.environmentVariable("TG_ANDROID_TEST_ABI").orElse("arm64-v8a").get()
require(buildAbi == "arm64-v8a" || buildAbi == "x86_64")
val minifiedSmoke = providers.environmentVariable("TG_ANDROID_MINIFIED_SMOKE").orElse("0").get()
require(minifiedSmoke == "0" || (minifiedSmoke == "1" && buildAbi == "x86_64"))
val upgradeSmoke = providers.gradleProperty("tgSmokeVersionBump").isPresent
require(!upgradeSmoke || (buildAbi == "x86_64" && minifiedSmoke == "0")) {
    "Version bump is allowed only for the x86_64 debug upgrade fixture"
}

android {
    namespace = "app.tgcloud.drive"
    compileSdk = 37
    buildToolsVersion = "37.0.0"

    defaultConfig {
        applicationId = "app.tgcloud.drive"
        minSdk = 26
        targetSdk = 37
        versionCode = if (upgradeSmoke) 2 else 1
        versionName = "0.1.0-offline"
        ndk.abiFilters.add(buildAbi)
    }

    // An emulator-only ABI build must not produce a release variant.
    buildTypes.named("release") {
        isMinifyEnabled = true
        proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "bridge.pro")
    }

    if (minifiedSmoke == "1") {
        buildTypes.create("minifiedSmoke") {
            initWith(buildTypes.getByName("debug"))
            // Separate package and debug signing: never an update or release artifact.
            applicationIdSuffix = ".smoke"
            isMinifyEnabled = true
            isShrinkResources = true
            matchingFallbacks += "debug"
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "bridge.pro")
        }
    }

    sourceSets.named("main") {
        // AGP built-in Kotlin reads Android source sets. Keep generated files under build/.
        kotlin.srcDir(layout.buildDirectory.dir("rust-kotlin").get().asFile)
        jniLibs.srcDir(layout.buildDirectory.dir("rust-libs").get().asFile)
    }

    buildFeatures {
        compose = true
    }
}

androidComponents.beforeVariants(androidComponents.selector().withBuildType("release")) {
    if (buildAbi != "arm64-v8a") it.enable = false
}

dependencies {
    implementation(project(":core-designsystem"))
    implementation(files(layout.buildDirectory.file("rust-deps/jna.aar").get().asFile))
    implementation(platform("androidx.compose:compose-bom:2026.09.00"))
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
}
