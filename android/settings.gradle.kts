pluginManagement {
    repositories {
        google {
            content {
                // AGP's buildscript uses Kotlin stdlib from its canonical
                // repository; do not let a failing mirror of it block this
                // module. Filtering (not exclusiveContent) keeps the root
                // buildscript free to declare its own repositories.
                excludeGroup("org.jetbrains.kotlin")
            }
        }
        mavenCentral()
        gradlePluginPortal()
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
