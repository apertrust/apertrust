// The Android package's Gradle project (decision 122): tools/package.sh --android builds it,
// cargo-ndk building libapertrust.so first (docs/packaging.md, Android).

pluginManagement {
    repositories {
        google()
        mavenCentral()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "apertrust"
include(":app")
