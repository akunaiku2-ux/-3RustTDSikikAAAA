plugins {
    id("com.android.application") version "9.3.3"
}

android {
    namespace = "app.tgcloud.platformprobe"
    compileSdk = 37
    buildToolsVersion = "37.0.0"
    defaultConfig {
        applicationId = "app.tgcloud.platformprobe"
        minSdk = 26
        targetSdk = 37
    }
}
