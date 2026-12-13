plugins {
    id("com.android.application") version "9.3.3"
}

android {
    namespace = "app.tgcloud.probe"
    compileSdk = 37
    buildToolsVersion = "37.0.0"

    defaultConfig {
        applicationId = "app.tgcloud.probe"
        minSdk = 26
        targetSdk = 37
        ndk.abiFilters.add("arm64-v8a")
    }

    buildTypes.named("debug") {
        isMinifyEnabled = true
        proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "bridge.pro")
    }
}

dependencies {
    implementation(files("libs/jna.aar", "libs/kotlinx-coroutines-core-jvm.jar"))
}
