# 0164. Platform code only in platform modules

## Context

Apertrust runs on Windows, macOS, Linux and Android ([0006](0006-two-programs-on-three-desktop-platforms.md), [0122](0122-apertrust-on-android.md)). Code for one platform, behind `#[cfg(target_os = …)]` or `cfg!(…)`, is spread through ordinary files: 38 files have code for macOS alone and 34 for Windows alone. Busy files are among them: `crates/app/src/dialog_host.rs` has one line for macOS. So a reader can't tell where a platform's behaviour lives. CI can't tell which pull requests need a platform's tests ([0070](0070-ci-in-three-layers.md)), since a path list would have to name those busy files whole. Where does code for one platform go?

## Decision

1. **Code for one platform lives in three places only:**
   - **`apertrust-display`,** with `apertrust-gpu-memory` beside it, for the window and the native interface: menus, popups, pointers, alerts, the title bar, the screens and their colour;
   - **`apertrust-base`'s `platform` module** for the operating system's services: files, folders, volumes, processes, revealing a file;
   - **the app's `platform` module** for choices that belong to the app: where its windows go, the update installer, the package kind, the menus' wiring, the second start's channel to the running instance.

   Every other crate, the library, export and CLI among them, calls the base's functions and holds no code for one platform.
2. **One file per platform, and one per family.** A `platform` module is `platform.rs` and `platform/`, holding `macos.rs`, `windows.rs`, `linux.rs` and `android.rs`. What several share goes in a family file named for what they have in common, never copied into each: `unix.rs` (macOS, Linux and Android), `apple.rs` (macOS, and iOS should it come), `linux_kernel.rs` (Linux and Android), `desktop.rs` (macOS, Windows and Linux), or one named for the part several share. A platform's file re-exports the family files it belongs to. The module's root holds the only cfg lines, choosing the files.
3. **A platform module gives the same functions on every platform,** each one's body in that platform's file, so callers have no cfg. Where a platform has nothing to do, its function does nothing, or says it can't (rule 20: unsupported is never success).
4. **Platform modules stay thin:** they hold only what the operating system decides, such as the system call, the native widget, or the platform's convention as a value. The logic around it (choosing, merging, ordering, what to show) stays in shared code, which every platform's tests run.
5. **Tests that expect different things on different platforms** live in the platform module's tests, one file per platform, never as a cfg line inside a shared test.
6. **Outside the rule:** `#[cfg(test)]`, `cfg(debug_assertions)`, feature cfgs, `build.rs`, which runs on the host and has its own check (`tools/check-build-script-cfgs.py`), the binaries' entry points, such as the app's `android_main` ([0122](0122-apertrust-on-android.md)) and its `windows_subsystem` attribute, and an attribute that only sets a lint, `cfg_attr(not(target_os = "macos"), allow(dead_code, …))`, which changes no behaviour.
7. **A guard keeps it:** `tools/check-platform-paths.sh`, in pre-commit, which keeps CI's platform lists current ([0070](0070-ci-in-three-layers.md)), also fails on a platform cfg in a Rust source outside the three places and the exceptions, each cfg read whole however rustfmt splits it over lines. So the lists name the three places by glob, never a shared file for one cfg line in it.

## Options considered

- **Platform code where it is used:** what grew so far. A platform's behaviour is spread through busy files, and CI's path lists must name whole files to cover one line.
- **A `platform` module in every crate that needs one:** each crate grows its own small platform layer, a dozen in a year, with OS services written more than once.
- **One platform crate for everything:** the display crate would take files and processes, which the CLI and the engine's tests need without a window, and its `unsafe` would reach code that needs none.
- **Per-platform files without families:** what macOS and Linux share would be copied into each, and drift apart.

## Consequences

- [standards/code.md](../../standards/code.md#platform-code) states the rule, and AGENTS.md's rule 12 names it.
- CI tests macOS on a pull request by the paths it changes ([0070](0070-ci-in-three-layers.md)). Once the code has moved, the list is a few globs: the three places, the GPU side and the manifests.
- A one-line difference between platforms becomes a small function in two or three files.
- Moving the app's platform code touches `dialog_host.rs` and `menus.rs`, so it goes in when few pull requests are open against them.
- The file-system boundary, the base's modules every path goes through, gets tests that run on every platform for what ordinary code hides with no cfg: names that differ only in case, names stored decomposed (NFD) as macOS gives them back, CR LF, Windows' drive letters and backslashes, and paths past 260 characters.
