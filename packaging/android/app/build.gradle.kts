// The app's package: GameActivity's library, ApertrustActivity, and libapertrust.so, which
// tools/package.sh --android builds with cargo-ndk and hands over as the `jniLibs` property,
// a folder holding arm64-v8a/libapertrust.so (decision 122; docs/packaging.md, Android).

plugins {
    id("com.android.application")
}

android {
    namespace = "org.apertrust.Apertrust"
    compileSdk = 37

    defaultConfig {
        applicationId = "org.apertrust.Apertrust"
        // Android 11: Vulkan 1.1 on every 64-bit device, and All files access.
        minSdk = 30
        targetSdk = 36
        versionCode = 1
        // The build's, from tools/package.sh; the release's version code is step 6's.
        versionName = providers.gradleProperty("versionName").orNull ?: "0.0.0"
        ndk {
            abiFilters += "arm64-v8a"
        }
    }

    sourceSets {
        getByName("main") {
            // The launcher icon's foreground at each density, rendered by
            // tools/build-icons.sh from the app icon's SVGs.
            res.directories.add(
                rootDir.resolve("../../crates/app/assets/icons/android").path,
            )
            jniLibs.directories.add(
                providers.gradleProperty("jniLibs").orNull
                    ?: error("tools/package.sh --android gives the jniLibs folder"),
            )
        }
    }

    packaging {
        jniLibs {
            // Stripped already, by tools/package.sh with the NDK's llvm-strip.
            keepDebugSymbols += "**/*.so"
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    // GameActivity's Java side, of the 4.4 line whose C glue android-activity 0.6.1
    // compiles: its README names 4.4.0; 4.4.2, the line's latest, runs on the reference
    // tablet.
    implementation("androidx.games:games-activity:4.4.2")
    // AppCompatActivity, which GameActivity extends, for compiling ApertrustActivity:
    // games-activity brings it at run time alone.
    implementation("androidx.appcompat:appcompat:1.8.0")
}
