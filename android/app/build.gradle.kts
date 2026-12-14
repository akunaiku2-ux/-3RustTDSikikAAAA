plugins {
    id("com.android.application") version "9.5.3"
    // AGP 9 compiles Kotlin itself; only the Compose compiler plugin is applied.
    // Its version sets the KGP version for this module, and matches the kotlinc
    // bundle used for the UniFFI-generated sources.
    id("org.jetbrains.kotlin.plugin.compose") version "2.4.21"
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
        versionName = "0.2.0-offline"
        ndk.abiFilters.add(buildAbi)
        // Compose passes the 64K method limit; minSdk 26 uses native multidex.
        multiDexEnabled = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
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

}

androidComponents.beforeVariants(androidComponents.selector().withBuildType("release")) {
    if (buildAbi != "arm64-v8a") it.enable = false
}

dependencies {
    // JNA ships inside the checksum-verified AAR staged by ci/stage-android-bridge.sh.
    implementation(files(layout.buildDirectory.file("rust-deps/jna.aar").get().asFile))
    // UniFFI's generated Kotlin suspends on kotlinx-coroutines; take one copy from Maven
    // (1.11.0 is the current stable release) rather than extracting it from a compiler zip.
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.11.0")

    // Compose BOM 2026.09.00 resolves Compose UI 1.12.x, which requires compileSdk 37
    // (Compose 1.13 requires 37.1). Versions are pinned, not dynamic.
    implementation(platform("androidx.compose:compose-bom:2026.09.00"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.13.0")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.11.0")

    testImplementation("junit:junit:4.13.2")
}
