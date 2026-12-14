pluginManagement {
    repositories {
        google()
        mavenCentral()
        // Maven Central rate-limits the shared runner IP on the hottest JVM
        // artifacts (kotlin-stdlib, annotations) during busy windows. Serve
        // exactly those modules from the Gradle Plugin Portal's mirror, a
        // different service, and let the CI retry cover a portal hiccup.
        exclusiveContent {
            forRepositories(gradlePluginPortal())
            filter {
                includeModule("org.jetbrains.kotlin", "kotlin-stdlib")
                includeModule("org.jetbrains", "annotations")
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
// The F2 spike probes copy this file into a minimal project that contains
// only their fixture app, so the design-system module may be absent there.
if (file("core-designsystem").isDirectory) {
    include(":core-designsystem")
}
