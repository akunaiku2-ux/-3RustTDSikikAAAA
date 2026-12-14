pluginManagement {
    repositories {
        google()
        val central = mavenCentral()
        gradlePluginPortal()
        // AGP's buildscript uses Kotlin stdlib from its canonical repository.
        // Do not let failures at non-authoritative mirrors block this module.
        exclusiveContent {
            forRepositories(central)
            filter {
                includeModule("org.jetbrains.kotlin", "kotlin-stdlib")
            }
        }
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "TG Cloud"
include(":app")
include(":core-designsystem")
