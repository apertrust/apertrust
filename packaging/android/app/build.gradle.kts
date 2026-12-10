// The app's package: GameActivity's library, ApertrustActivity, and libapertrust.so, which
// tools/package.sh --android builds with cargo-ndk and hands over as the `jniLibs` property,
// a folder holding arm64-v8a/libapertrust.so (decision 122; docs/packaging.md, Android).
// The script also gives the licences as the `assets` folder, the version, and `nightly` for
// Apertrust Nightly.

plugins {
    id("com.android.application")
}

// Apertrust Nightly (tools/package.sh --android --nightly): an app id and a name of its
// own, so that it installs beside Apertrust.
val nightly = providers.gradleProperty("nightly").orNull == "true"

android {
    namespace = "org.apertrust.Apertrust"
    compileSdk = 37

    defaultConfig {
        applicationId = if (nightly) "org.apertrust.Apertrust.Nightly" else "org.apertrust.Apertrust"
        manifestPlaceholders["label"] = if (nightly) "Apertrust Nightly" else "Apertrust"
        // Android 11: Vulkan 1.1 on every 64-bit device, and All files access.
        minSdk = 30
        targetSdk = 36
        // The build's, from tools/package.sh: the count of commits in its history, which
        // rises with every build of main, and its version (decision 44).
        versionCode = providers.gradleProperty("versionCode").orNull?.toInt() ?: 1
        versionName = providers.gradleProperty("versionName").orNull ?: "0.0.0"
        ndk {
            abiFilters += "arm64-v8a"
        }
    }

    sourceSets {
        getByName("main") {
            // The launcher icon's foreground at each density, rendered by
            // tools/build-icons.sh from the app icon's SVGs, and its background colour;
            // Apertrust Nightly's are its own, on the night plate.
            res.directories.add(
                rootDir.resolve(
                    "../../crates/app/assets/icons/" + if (nightly) "android-nightly" else "android",
                ).path,
            )
            res.directories.add(file(if (nightly) "src/icon-nightly/res" else "src/icon/res").path)
            jniLibs.directories.add(
                providers.gradleProperty("jniLibs").orNull
                    ?: error("tools/package.sh --android gives the jniLibs folder"),
            )
            // The licences every package ships, laid out by tools/package.sh as
            // Packager.toml's resources are: LICENSE, CREDITS.md and licences/.
            assets.directories.add(
                providers.gradleProperty("assets").orNull
                    ?: error("tools/package.sh --android gives the assets folder"),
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
