# 0122. Apertrust on Android

## Context

Can the app, not only a remote client of it, run on an Android tablet, and what does it take? Decision 94 made Touch mode the default on Android without saying how Apertrust gets there. Decision 58 made tablets remote clients of an engine on another computer.

The engine has already run on a tablet. `apertrust-cli` builds for `aarch64-linux-android` at API level 24 with cargo-ndk, with no C or C++ compiled in, and runs over `adb shell`. That run was on a Lenovo TB710FU: a Snapdragon 8 Gen 3 with an Adreno 750, 12 GB of memory and Android 16. The results:

- **Limits:** the GPU binds 128 MiB at once, as lavapipe does, so the raw stage runs in row strips and the rest in tiles ([0014](0014-row-strips-for-images-over-one-binding.md)), with nothing in the engine changed.
- **Correctness:** the 27 raws the whole-pipeline test passes, exported by the same build on the tablet and on an RTX 5060, meet the exit bar against each other. Each has a mean ΔE2000 of 0.0001 or less, and at most 0.0004% of its pixels are over 2.3.
- **Speed:** on the Sony 7R V's 61 MP raw at 2400×1600, an exposure change takes 13.9 to 14.3 ms from its command to done. A full-size export takes 2.27 to 2.31 s with compiling and reading back, 0.60 s of it rendering.
- **Memory:** the 2048 MiB default budget held for every raw of the corpus.

The app is not built for Android: winit's Android backend, android-activity, needs one of two activities chosen as a feature, and the app crate is being reorganised by concept ([0119](0119-code-organised-by-concept-for-people-to-read.md)).

What constrains the design:

- no C or C++ compiled in or shipped without an exception ([0005](0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md));
- screen readers and the keyboard in the principles' quality bar ([0036](0036-the-design-system.md));
- the machine id never stored ([0047](0047-where-edits-live-and-what-the-sidecar-holds.md));
- folders as the library's unit, the sidecar beside the photo ([0046](0046-sidecars-are-the-truth-folder-mode-library-and-project.md), [0101](0101-folders-first-libraries-optional.md));
- one instance per user data folder ([0089](0089-one-instance-and-one-window-per-user-data-folder.md));
- the packages built by one tool ([0068](0068-packages-built-by-cargo-packager.md));
- the refusals of a 128 MiB binding, accepted for software GPUs alone ([0007](0007-a-software-gpu-instead-of-a-cpu-path.md)).

## Decision

**Android tablets are an experimental platform for the app and the CLI, the engine running on the tablet's own GPU.** Built: steps 1 to 4 and 6 of the build steps below, with opening from another app only by a URI that maps to a path. Step 5, Touch mode, is built in part.

### The platform

- **Devices:** arm64 (`arm64-v8a`) alone, Android 11 (API level 30) at least, with Vulkan 1.1. Android requires Vulkan 1.1 of every 64-bit device launched with Android 10 or later. API level 30 is also where All files access starts (below). The CLI keeps API level 24, which is enough for a program run over `adb`.
- **Tablets alone, refused at start otherwise:** a screen whose smallest width is at least 600 dp, with at least 8 GB of memory, until a phone's layout is designed ([0094](0094-one-interface-standard-and-touch-modes.md)).
  - **The check** runs as the app starts, before the engine opens. It reads the smallest width from the configuration (`smallestScreenWidthDp`). It reads the memory from `ActivityManager.MemoryInfo.totalMem`, which must be at least 7 GiB, what an 8 GB tablet reports after the share its firmware keeps. A device that fails either gets an alert saying it is not supported, with the requirements: a tablet, its screen at least 600 dp across at its narrowest, and 8 GB of memory. The app then ends.
  - **The manifest declares large screens alone** (`supports-screens`), for a store's filter later. It only filters a store's listing: an APK from GitHub's releases still installs on a phone, so the check at start is the limit.
- **Vulkan alone,** through wgpu's primary backends, never GL ([0082](0082-hardware-acceleration-the-backends-the-graphics-card-and-the-api-as-settings.md)). A device with no Vulkan 1.1 adapter gets an alert saying so at the start, and the app ends.
- **Experimental:**
  - The docs and the packages say so. The principles' first-class platforms stay Windows, macOS and Linux.
  - A bug found only on Android never holds back a release.
  - CI's clippy checks the app and the CLI for `aarch64-linux-android` on every pull request. No test runs on a device in CI, and the golden harness cannot run on a tablet.
  - Each release is checked by hand on a reference tablet. The 27 raws are exported there and on another GPU and compared at the exit bar. Then a short list is run: open, edit, leave and come back, reopen with the same look, export.
  - Making Android a supported platform is a later decision, taken once the build steps below and decision 15's windows (next section) are built.

### The engine on the tablet

**The session runs in the app's process on the tablet's GPU,** as on the desktop. A tablet is no longer only a remote client: the measured tablet edits a 61 MP raw at 14 ms a change. A remote engine, `apertrust-cli serve`, stays an option for any client later ([0058](0058-a-native-engine-every-client-through-the-session-protocol.md)).

**A 128 MiB binding is a hardware GPU's limit now.** Decision 7's refusals there, accepted for software GPUs, would reach a tablet. Some of them are already lifted by planned work, which Android's promotion to supported waits for: decision 15's image-shaped scratch bound in windows, and the transposed line passes, planned before Phase 3's exit. Those lift the refusals of:

- local contrast, bloom and soften;
- the colour equalizer's guided filter, from 16.8 MP;
- filmic rgb's highlight reconstruction and denoise's wavelets, from 8.4 MP;
- haze removal.

The refusals left are accepted on a tablet as on a software GPU:

- a viewport over 8.4 MP, more than a tablet's screen;
- the tone equalizer's smoothing typed below about 0.1% of the image;
- non-local means near the top of its soft range;
- a raw whose highlight masks pass 300 MP.

**The memory budget** is decision 117's reading wherever the driver has `VK_EXT_memory_budget`, and 2048 MiB elsewhere, which held for every raw on the 12 GB tablet. Whether Adreno's and Mali's drivers give the reading is measured with `apertrust-cli -d memory gpu` on the device once decision 117 is built. Decision 112's bounded submissions apply as on the desktop.

### How the app starts

- **eframe on winit, on android-activity's GameActivity backend** (eframe's `android-game-activity`, enabled for Android alone). The app crate gains an `android_main` entry, which hands the `AndroidApp` to eframe's options; `main` stays the desktop's.
- **The entry and its exception to the unsafe rule:**
  - android-activity finds `android_main` only by its unmangled name, so the app crate exports it with `#[unsafe(no_mangle)]` under `#[expect(unsafe_code, reason = …)]`. That is the one unsafe attribute in the app, which is no FFI crate.
  - cargo builds no `cdylib` from a binary's crate, so the app's `build.rs` links the binary for Android as the shared object GameActivity loads, `libapertrust.so`, exporting only GameActivity's entries.
  - Once the app crate's reorganisation by concept lands (#868), the app becomes a library with a small binary. The entry then moves into a tiny FFI crate building the `cdylib`, and both the exception and the link workaround go.
- **Why GameActivity:**
  - **Screen readers:** AccessKit's Android adapter works only with GameActivity, and eframe refuses its `accesskit` feature with NativeActivity.
  - **Typing:** the soft keyboard's text, composed in Ukrainian or Polish as in English, arrives only through GameActivity's text input. winit 0.30 drops those text events. So the app reads android-activity's text input state each frame and gives egui the text itself, until winit does.
- **What it compiles and bundles,** the maintainer's exception to decision 5 ([0005](0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md)):
  - android-activity's build script compiles GameActivity's C++ and C glue, from the Android Games SDK vendored in the crate (Apache-2.0), with the NDK's clang, and links the NDK's libc++ statically;
  - the package bundles AndroidX's `games-activity` library and what it depends on (Java, Apache-2.0);
  - one small Java class of Apertrust's own, `ApertrustActivity`, a subclass of GameActivity, only forwards. It starts on the activity's thread an intent Rust built, a picker's or All files access's screen. It hands Rust the two things native code cannot receive: a system picker's result and a new intent. It holds no other logic.
- **No command line:**
  - Logs go to logcat through liblog, a library the platform provides, the banner among them ([0044](0044-logging-the-banner-and-versions.md)).
  - The activity's intent extra `args` is read as the desktop's command line, so `adb shell am start -n org.apertrust.Apertrust/.ApertrustActivity --es args "-d perf"` turns on a debug domain for one run.
  - Flags naming folders are refused there (next section).

### Folders, settings and the machine id

- **The user data folder** is the app's files folder, `Context.getFilesDir()` (`/data/user/0/<app id>/files`), from android-activity's internal data path. No flag or variable chooses another, and the app never reads `APERTRUST_USER_DATA_DIR`; the CLI under `adb` still does ([0043](0043-settings-and-apertrusts-folders.md)).
- **The cache folder** is `cache` in the app's no-backup folder, `Context.getNoBackupFilesDir()`, not Android's cache folder. The system deletes files in its cache folder when storage runs low, and decision 76's kept kinds (offline thumbnails, recorded indexes) must never be lost that way. Settings › Storage clears it as on the desktop ([0076](0076-the-cache-kinds-limits-and-control.md)).
- **Backup and transfer are off** for every domain:
  - `android:allowBackup="false"`;
  - `android:dataExtractionRules`, excluding every domain from both `cloud-backup` and `device-transfer`, since Android 12 and later can copy an app's data from device to device even with `allowBackup` off;
  - `android:fullBackupContent`, excluding every domain, for Android 11.
- **What that guarantees:** nothing leaves the tablet through Android's backup or its own transfer unasked. A manufacturer's own transfer tool may still copy the app's data to a new tablet, and what it carries is harmless there:
  - the machine id is never stored but worked out from `ANDROID_ID`, which differs on each device, so the new tablet's clocks carry its own id (below);
  - a folder record holds a path and a volume's id, never a machine. On the new tablet it is found as decision 101 finds a folder: by its last path, then by its volume's id and the path below it, with the photos' fingerprints confirming. So it answers only where the same photos are at that place, copied by the same transfer. Otherwise its folder is away, with Locate…, and the record is never deleted on its own ([0101](0101-folders-first-libraries-optional.md));
  - settings and Open Recent come along as they are, a recent whose folder is not there showing Not found.
- **Settings and `state.toml` are written as the app leaves the screen (winit's `Suspended`),** as the desktop writes them on exit, since Android ends a process without one.
- **The machine id** comes from `ANDROID_ID`, read through JNI and handed to the library as the system's id before its first clock. Since Android 8 it is a 64-bit value for each app signing key, user and device, reset by a factory reset. It is hashed as on the desktop, with the files folder in place of the home folder, and never stored. A generated id kept in the files folder would break decision 47's rule, and a copy of the folder, by a manufacturer's transfer tool say, would give two tablets one id. The CLI under `adb`, with no app context, keeps a random id each run.

### Opening photos

- **Real paths, with All files access** (`MANAGE_EXTERNAL_STORAGE`). The library's file access stays `std::fs` and `apertrust-base`'s safe write. So the sidecar sits beside the raw, folders are the unit as decision 101 has them, and a card or a USB drive is a folder under `/storage/<volume>` that Import reads as on the desktop ([0085](0085-import-in-folder-mode.md)).
  - The start window explains the permission and opens the system's screen for it. Without it, nothing opens, and the start window says why.
  - Whether a USB drive's volume is reached by path is checked by [#1050](https://github.com/apertrust/apertrust/issues/1050); where it is not, it is a known gap.
- **The system's pickers choose,** in place of rfd's dialogs ([0041](0041-dialogs-as-native-modal-windows.md)): Open Folder… opens the folder picker, `ACTION_OPEN_DOCUMENT_TREE`, and Open… the file picker, `ACTION_OPEN_DOCUMENT`. `ApertrustActivity` starts them and forwards their results to Rust.
  - A choice from Android's external storage provider is mapped to its path: `primary` to the running user's primary storage (`/storage/emulated/<user>`), a volume's id to `/storage/<id>`.
  - A folder or a file another provider gives, a cloud drive or another app, is refused, saying to choose one on the tablet, its card or a drive.
- **Import needs no picker for cards and drives.** Its sources are the volumes Android reports. They come from `StorageManager.getStorageVolumes()` with each one's directory and description, read through JNI in `apertrust-display`'s Android module, as the desktop's Import shows the cards and drives it finds. It reads `DCIM` from the one chosen ([0085](0085-import-in-folder-mode.md)).
- **The known gap:** from Android 11 the folder picker cannot choose the root of the tablet's storage, Downloads, or a card's or a drive's root as a whole. Any folder inside them can be chosen, and Import covers cards and drives by listing them.
- **The Storage Access Framework as a storage backend** (document trees, persisted URI permissions, files read through descriptors) is not built. It would come only with Google Play, which allows All files access only for the uses it lists and is decided once the app is in use (Packaging). It would be decision 54's storage interface with a second backend under layer 1, listing through `DocumentsContract` and a safe write without an atomic replace.
- **Opening from another app** (`ACTION_VIEW` with a content URI, which may have no path and no folder for its sidecar), step 6. The manifest offers the app for the raw types by MIME type, and by the name's extension where a file manager gives a raw type Android does not know as `application/octet-stream`. A URI that maps to a path on the tablet's storage, a card or a drive opens as a drop of that file would, at the start or as a new intent. Any other is refused with the picker's alert until a design for copying it is decided.
  - Mapped in Rust, pure and tested:
    - a `file://` path;
    - the external storage provider's documents as a picker's;
    - the downloads provider's `raw:` path;
    - the media and downloads providers' documents to the MediaStore item they stand for;
    - any other provider's item by the path its provider gives, its `_data` column, MediaStore's and Files by Google's.

    A path is taken only under `/storage` or `/sdcard`.
- **The library's code does not change,** and nor does Import's, beyond its sources.

### One instance, and the lifecycle

- **One process and one activity,** `launchMode="singleTask"`. Android gives one process per app id, so the app takes no `instance.lock` and serves no hand-off channel there. An open from outside arrives as a new intent and replaces the window's place, as decision 89 has it. The assistants' channel and `apertrust-mcp` are not built for Android ([0108](0108-agents-through-apertrust-mcp-joining-the-apps-session.md)).
- **The surface comes and goes; the engine stays.** When Android takes the window away, winit reports Suspended and eframe drops the surface; on Resumed it makes a new one. The engine's device, its session, its pipelines and the photo's buffers live through it. The first frame after resuming draws from the session's display buffer, with no render ([0017](0017-threads-and-the-engines-session.md), [0018](0018-one-submit-gate-for-the-engine-and-the-window.md)).
- **As the app leaves the screen (winit's `Suspended`),** a gesture under way ends as a cancelled touch, so its change completes and the session saves it as it saves every completed change; settings and state are written.
- **In the background** Android may freeze the process or end it at any time. A job freezes with it and continues on return. An export running in the background, in a foreground service with its notification (`mediaProcessing` from Android 15), is a later step.
- **As the app leaves the screen,** which the app takes as winit's `Suspended` (android-activity's `TerminateWindow`; winit 0.30 drops `Pause` and `Stop`), the app sends the session `Command::FreeMemory`. It frees what the engine can render again: the edit cache, cache points and the zoomed view's detail. It keeps the raw stage's output and the frame shown. The command is `Access::Person`, refused from an assistant's connection, so an agent cannot make the session drop what the person's frames render from. Leaving the screen is the one trigger that holds on every version. From Android 14 the system calls `onTrimMemory` only with `TRIM_MEMORY_UI_HIDDEN` and `TRIM_MEMORY_BACKGROUND`, both after the app has left the screen. It never calls `onLowMemory`.
- **Memory pressure while in use is best effort.** GameActivity hands every `onTrimMemory` to android-activity as `LowMemory`, with no level, and the app sends the same command on it. Only Android 11 to 13 still deliver the running levels (`TRIM_MEMORY_RUNNING_*`) while the app is on screen. On every version the engine stays within its memory budget while in use, decision 117's reading or 2048 MiB ([0117](0117-the-memory-budget-measured-from-the-gpu.md)), rather than waiting for a callback.

### The interface

- **Touch mode by default** (decision 94), over the whole window.
  - The Toolbar sits below the status bar, and the content stays within the system bars' insets, drawn edge to edge as Android 15 and later ask.
  - Standard stays a choice, for a tablet with a keyboard cover and a trackpad.
- **Android's sizes are followed** (decision 94):
  - Display size through the density, which winit reads as the scale, a point a dp;
  - Font size: each of the design system's type tokens is converted from sp through `TypedValue.applyDimension(COMPLEX_UNIT_SP, size, displayMetrics)`. That call applies Android 14's non-linear curve from API level 34, and the linear `Configuration.fontScale` before it. It is read through JNI as the app starts and again as Android's configuration changes (android-activity's `ConfigChanged`). It scales the type tokens alone, and layout sizes stay in dp. Rows and controls grow with their text, and the layouts are photographed at its largest step, 200%.
- **What the desktop has natively is drawn or left out:**
  - no native menu bar: the menu button, as on Windows and Linux ([0039](0039-one-top-bar-native-menus-on-the-mac-one-menu-button-elsewhere.md));
  - popups drawn ([0040](0040-popup-menus-native-on-the-mac-drawn-elsewhere.md));
  - no window frame or caption buttons;
  - every dialog, alert and task window inside the main window, as Touch mode draws them ([0114](0114-import-inside-the-main-window-or-in-a-window-of-its-own.md));
  - the file dialogs replaced by the system's pickers, and Import's sources by the volumes Android reports (above).
- **A hardware keyboard and a trackpad** work through winit's key and pointer events, the shortcuts included. A pen acts as a finger at first; its pressure and hover come later.
- **Settings › Processing › Hardware acceleration** hides its graphics card and API rows on Android, where there is one GPU and one API.
- **Android's platform calls live in `apertrust-display`,** a module of its own reached through JNI (the `jni` crate): `ANDROID_ID`, the memory for the check at start, the volumes Android reports, the pickers, All files access's state and screen, the insets and the text sizes Font size gives. No new crate is needed, since `apertrust-display` is already the app's platform FFI crate ([0065](0065-names-and-crates.md)).

### Packaging

- **A Gradle project in `packaging/android/`.** The Android Gradle Plugin packages it, and cargo-ndk builds `libapertrust.so` into its `jniLibs`. `tools/package.sh --android` runs it from any desktop platform with the Android SDK and NDK. cargo-packager has no Android target, so Android is decision 68's one platform outside its one tool. Gradle runs on the machine that packages and ships nothing of its own.
- **The packages:**
  - `apertrust-<version>-android-arm64.apk`, named experimental where it is published and in its description;
  - Apertrust Nightly's own, `apertrust-nightly-<version>-android-arm64.apk`, the app `org.apertrust.Apertrust.Nightly`, installing beside Apertrust's `org.apertrust.Apertrust`;
  - the native library linked for 16 KB pages, which Android 15's devices may use.
- **The version:**
  - `versionName` is the build's version ([0044](0044-logging-the-banner-and-versions.md));
  - `versionCode` is the number of commits in the build's history, which rises with every build of main.
- **The licences** go in the package's assets, as every package ships them, and About shows them.
- **Where they are published:** the APKs go on GitHub's releases and in the nightly pre-release alone, signed with a release key the maintainer holds. Apertrust Nightly has a key of its own. An installed app's updates can never change their key. The keys never enter the repository. `tools/package.sh --android` signs with the keystore its variables name. With none, it builds the debug APK, signed with the SDK's debug key, as contributors do. The nightly builds sign Apertrust Nightly's with its key from a GitHub environment that deploys from main alone, and publish none without it. F-Droid is not planned. Google Play is decided once the app is in use, since it would need the Storage Access Framework backend (Opening photos).

### The build steps

Each step is a pull request of its own. Steps 1 and 2 start as soon as the app crate's reorganisation by concept lands (decision 119), so code that assumes a desktop is caught as it is written. Steps 3 to 6 come in the mobile phase, after Phase 3.

| Step | What it builds | Size |
| --- | --- | --- |
| 1 | The app starts on a tablet. It shows a raw whose path is given in the `args` extra, in Standard sizes, as a debug APK from the Gradle project, logging to logcat. GameActivity's text input is bridged; dialogs and alerts are drawn inside the window; a phone or a device with too little memory refused at start; `apertrust-display`'s desktop-only code is left out on Android; CI's clippy checks the app and the design system for Android, with the NDK installed for android-activity's build script | L |
| 2 | Folders, settings, the cache folder, backup and device transfer off, `ANDROID_ID` as the machine id, settings written as the app leaves the screen (winit's `Suspended`) | M |
| 3 | All files access, explained and asked for; the system's folder and file pickers for Open Folder… and Open…, their choices mapped to paths; the volumes Android reports as Import's sources, `DCIM` read from a card and a USB drive | M |
| 4 | The lifecycle: the surface dropped and made again with the engine kept, the save as the app leaves the screen (winit's `Suspended`), the command that frees memory as the app leaves the screen and, best effort, on `LowMemory`, jobs across the background | M |
| 5 | Touch mode, decision 94's whole design, which the desktop's touch screens share; Android's Font size scaling the type tokens | L |
| 6 | Packaging: a release APK signed with the maintainer's key, labelled experimental, `versionCode`, Apertrust Nightly, the licences, opening a photo from another app | M |

## Options considered

- **NativeActivity,** android-activity's other backend: its glue is in Rust and the activity ships with Android, so it needs no C, no Java and no exception. Rejected because eframe refuses AccessKit with it, so no screen reader works. It also gives no soft-keyboard text beyond the ASCII key events some keyboards send, and no system picker's result without a Java class.
- **NativeActivity with a Java class of Apertrust's own** giving the soft keyboard an `InputConnection`: no C or C++, but more Java than GameActivity's, written and kept by Apertrust, and still no AccessKit.
- **Tablets as remote clients alone,** as decision 58 had them: a second computer and frame streaming for every edit, where the measured tablet edits locally at 14 ms a change.
- **The Storage Access Framework from the start:** decision 54's storage interface with a second backend, listing through a content provider, and a safe write with no atomic replace, the largest step for the same folders that paths reach.
- **MediaStore:** it lists media, not the sidecars beside them, and gives no write beside a raw.
- **Photos copied into the app's own storage:** away from the person's folders, and deleted with the app.
- **A machine id generated and kept in the files folder:** decision 47 keeps no id, and a copy of the folder gives two tablets one id.
- **Android's cache folder for the disk cache:** the system clears it as storage runs low, losing decision 76's kept kinds.
- **cargo-apk:** deprecated by its authors in favour of xbuild. **xbuild:** marked unmaintained. Neither builds the AndroidX dependency GameActivity needs.
- **cargo-packager:** it has no Android target.
- **API level 24 for the app, as the CLI has it:** Vulkan 1.0 drivers of uneven quality, and no All files access before API level 30.
- **Phones now, or allowed to start but unsupported:** they need the phone's layout, a separate design (decision 94).
- **Phones refused only by the manifest's screen declarations:** those filter a store's listing and set compatibility, but an APK from GitHub's releases still installs and starts on a phone.
- **A folder chooser of the app's own,** drawn over the volumes and their folders, to reach the roots the system's folder picker refuses. It is more code, unlike the system's dialog people know, and has accessibility of its own to build. It serves roots rarely wanted, since Import lists cards and drives.
- **`allowBackup="false"` alone:** Android 12 and later can still copy the app's data in a device-to-device transfer.
- **Android supported from its first release, or first-class:** a device runner in CI, and a release held back by bugs only Android has, before the engine's remedies for a 128 MiB binding are built.
- **F-Droid, or Google Play now:** F-Droid builds and signs from source on its own servers; Play needs the Storage Access Framework backend and a review of All files access whose outcome cannot be known before the app is in use.
- **A crate of its own for Android's FFI:** `apertrust-display` is already the app's platform FFI crate (decision 65).

## Consequences

- **Records changed:**
  - **Decision 5:** the maintainer's exception for GameActivity's glue, AndroidX's `games-activity` and `ApertrustActivity`, beside ONNX Runtime's, which decision 60 now calls one of two.
  - **Decision 6:** Android tablets are an experimental platform.
  - **Decision 7:** its acceptance reaches a hardware GPU that binds 128 MiB, once the planned remedies are built.
  - **Decision 58:** a tablet runs the engine itself; the browser stays a remote client.
  - **Decision 94:** where the engine runs on a tablet is settled here.
  - **Decision 68:** Android is packaged by Gradle.
  - **Decision 43:** Android's folders are the app's own.
  - **Decision 47:** `ANDROID_ID` is Android's system id.
  - **Decision 89:** Android has no lock and no hand-off.
- **Code, built:**
  - in `crates/app`: `android_main` and eframe's `android-game-activity` for Android, the text input bridge, settings saved as the app leaves the screen (winit's `Suspended`) and the surface's return;
  - in `apertrust-display`: an `android` module;
  - in `apertrust-base`: Android's folders;
  - in `apertrust-library`: a system id handed in;
  - in the engine: a session command that frees memory;
  - `packaging/android/` with `ApertrustActivity`, and `tools/package.sh --android`.
- **CI:** clippy for Android covers the app and `apertrust-ui` from step 1, which needs the NDK on the runner, since android-activity's build script compiles GameActivity's glue under `cargo check` too. No device tests.
- **The agent kit:** the `desktop-architecture` skill names Android's entry, its folders and its lifecycle once step 1 lands, a pull request to the kit.
