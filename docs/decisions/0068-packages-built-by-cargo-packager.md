# 0068. Packages built by cargo-packager

## Context

Apertrust has to be installable on macOS, Windows and Linux, as its programs: the app, the CLI and later `apertrust-mcp` ([0006](0006-two-programs-on-three-desktop-platforms.md), [0108](0108-agents-through-apertrust-mcp-joining-the-apps-session.md)). In the end that means a signed app bundle, an installer and a Linux package, each with its icon, version, file types and licences. Each platform has its own formats and tools. Three questions follow:

- How are the packages built?
- With what installer on Windows?
- From how many descriptions of the app?

## Decision

**One tool, cargo-packager, from one file, `packaging/Packager.toml`,** and for the one format it does not make, the `.rpm`, cargo-generate-rpm from `packaging/linux/rpm.toml`. Both are in Rust, cargo-packager under MIT and Apache-2.0 and cargo-generate-rpm under MIT, and run only on the machine that packages: nothing of them is compiled into Apertrust or shipped with it, so decision 5 does not reach them. `tools/package.sh`:

- builds the release binaries for its own platform (on macOS each architecture apart, one disk image for Apple silicon and one for Intel, so each download holds only its own code);
- fills the config's placeholders (the repository's path, the version, the binaries' folder);
- runs it.

Each platform's package is built on that platform.

**The packages:**

- **macOS**: `Apertrust.app` and a disk image, the app and the CLI in `Contents/MacOS`, macOS 11 at least, signed ad hoc with the hardened runtime until a Developer ID and notarisation come.
- **Windows**: an NSIS installer for the person installing, needing no administrator, and a portable zip.
- **Linux**: an AppImage, a `.deb`, an `.rpm` and a tarball laid out as a prefix. The `.deb` and the `.rpm` install into `/usr` from the tarball's tree. They depend on the libraries the app loads at run time, by Debian's package names and by RPM's library capabilities, so one `.rpm` serves Fedora, RHEL and openSUSE. Flatpak follows, through Flathub, and a Snap beside it, built by snapcraft from the tarball ([0144](0144-a-snap-on-linux-beside-flatpak.md)).

**The Linux packages are built on Ubuntu 22.04** (glibc 2.35), in a container on the runner, not on the runner's newer system. A binary needs the glibc it was linked against or newer, so the oldest base of the systems they are for gives one package of each that runs on:

- Ubuntu 22.04 and later;
- Debian 12 and later;
- Fedora, openSUSE and RHEL 10.

RHEL 9, with glibc 2.34, is left out.

**The file names:** `<name>-<version>-<os>-<arch>[-<kind>].<ext>`, all lower case but `.AppImage`, `-` between every part, each platform's own words for its architecture: `apertrust-<version>-macos-arm64.dmg` and `-macos-x86_64.dmg`, `-windows-x64-setup.exe` and `-windows-arm64-setup.exe`, `-windows-x64-portable.zip` and `-windows-arm64-portable.zip`, `-linux-x86_64.AppImage` and `-linux-aarch64.AppImage` (with its `.zsync` for Apertrust Nightly), `-linux-amd64.deb` and `-linux-arm64.deb` in Debian's words, `-linux-x86_64.rpm` and `-linux-aarch64.rpm` in RPM's, `-linux-x86_64.tar.gz` and `-linux-aarch64.tar.gz`; Apertrust Nightly's the same with the name `apertrust-nightly`. cargo-packager has no template for its files' names, so the script renames what it writes.

Every package ships the GPL, `CREDITS.md`, the components' licences in full (`licences/components.md`), the fonts' OFL and Lucide's licence, and nothing else: data is compiled in ([0045](0045-a-top-level-data-folder.md)), and the platform's libraries stay the system's ([0005](0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md)).

**NSIS, not WiX, on Windows:** a per-user install without administrator's rights, file associations in cargo-packager's script, and an installer that builds from Linux and macOS too. An MSI is for managed deployments, which can come later; MSIX, for the Microsoft Store, is planned beside the installer.

**The metadata lives beside the config and is tested:**

- `packaging/macos/Info.plist` (merged over the keys cargo-packager writes);
- the Linux desktop file, AppStream metadata and MIME types, named after the app id `org.apertrust.Apertrust`;
- the Windows executable's icons and version resource, compiled by the app's build script through winresource and the SDK's `rc.exe`.

Every platform's file types are held to the extensions rawler decodes by a test, and the edit's type to its registrations below. The icons are rendered from the mark's SVGs by a Rust example, with no system tool, and committed beside them.

**`.apxmp` is the one type Apertrust owns.** Raws are offered in Open With and never taken from the app that opens them; the edit beside a photo is Apertrust's own format, and opening one opens its photo.

- **macOS:** the bundle exports `org.apertrust.edit`, conforming to `public.xml` and `public.data`, its icon the system's document page with the text APXMP (`UTTypeIconText`, no icon file), and Apertrust is its editor at the rank Owner.
- **Windows:** the installer makes the ProgID `Apertrust.Edit` `.apxmp`'s default, its icon the executable's icon resource 2 (`apertrust.exe,-2`); the uninstaller clears that default only while it is still `Apertrust.Edit`.
- **Apertrust Nightly** opens edits but never takes them: the rank Alternate on macOS, and `Apertrust.Nightly.Edit` in Open With alone on Windows.

**One application for every user data folder** ([0089](0089-one-instance-and-one-window-per-user-data-folder.md)): the app id, icon, Dock and taskbar grouping and file associations are the same whatever `--user-data-dir` says; a separate application is Apertrust Nightly's model alone, with its own identity. The Windows installer's open verb has `MultiSelectModel=Document`, so Open on several files, where Apertrust is the type's default, starts the app once per file, each start handing its file to the running instance; Explorer offers Open With for one file alone, and a Send To shortcut takes several on one command line.

**The version is the build's** ([0044](0044-logging-the-banner-and-versions.md)): the package's is the release's three numbers with the count of commits, since installers take numbers only, and the full version stays in the binaries' banner and the Windows version resource's text. `0.2.0+615` is a valid version for Debian and for RPM as it is, newer than `0.2.0` to both. Linux's packages write an alpha's or a beta's stage as `~a` or `~b` after the three numbers, `0.1.0~a+615`, which both sort before the release; macOS's and Windows' keep numbers only ([0044](0044-logging-the-banner-and-versions.md), [docs/packaging.md](../packaging.md)).

## Options considered

- **A script per platform** (`hdiutil` and `codesign` on macOS, a WiX or Inno Setup project on Windows, `appimagetool` on Linux), as LightCraft packages its builds. It gives full control, but three descriptions of one app that drift, and every format's details written by hand.
- **cargo-dist:** made for command-line tools' archives and shell installers, with release automation for GitHub; no app bundle, disk image or AppImage of its own.
- **cargo-bundle:** the tool cargo-packager descends from, little maintained, with no NSIS or AppImage.
- **Tauri's bundler:** the same lineage as cargo-packager, but tied to Tauri's configuration and CLI.
- **WiX:** MSI packages, needing Windows and the WiX toolset to build, and administrator's rights for the usual per-machine install.
- **Inno Setup:** a good installer, but not one cargo-packager builds, so a second description of the app.
- **MSIX now:** the Store's format, which needs a signing certificate to install at all; later.
- **One universal macOS image** (both architectures joined by `lipo`): one download for every Mac, but twice the size for each.
- **cargo-deb** for the `.deb`: a fuller Debian package (`Recommends`, maintainer scripts), but a second description of the app beside cargo-packager's, which makes one already.
- **rpmbuild with a spec file** for the `.rpm`: rpm's own tool, but a C program needing rpm's build tools on the machine that packages, and a third description of the app.
- **The Linux packages built on the runner's system** (Ubuntu 24.04, glibc 2.39): no container, but packages that need glibc 2.39, leaving out Ubuntu 22.04, Debian 12 and openSUSE Leap 15.6.
- **The Linux packages built on a hosted `ubuntu-22.04` runner:** the same glibc and no container, but GitHub changes the runner's image weekly and is retiring it; the container's image, pinned by digest, does not change.

## Consequences

- `cargo install --locked cargo-packager --version 0.11.8` on a machine that packages, and on Linux `cargo install --locked cargo-generate-rpm --version 0.21.1`; the script checks both versions, and a new one is adopted deliberately, with the config checked against it.
- cargo-packager downloads its helpers the first time on each platform (the create-dmg script, NSIS, linuxdeploy), from pinned addresses; those builds need the network once.
- cargo-packager 0.11.8's quirks are worked around in the config and the script:
  - `--binaries-dir` is ignored, so the folder is in the config;
  - a config file with no `name` makes it look for a `Cargo.toml` beside it;
  - its packages' file names are its own, so the script gives each its name after packaging;
  - its desktop file would be named after the binary, not the app id, so it is off and each Linux package takes ours;
  - its `.deb` has no `Recommends` (libvulkan1's own brings a Vulkan driver), and holds the licences again in `/usr/lib/apertrust` and the icons again under the binary's name, as its AppImage does.
- cargo-generate-rpm reads a Cargo manifest, so the script writes the filled-in `rpm.toml` as the `Cargo.toml` of a folder of its own; it cannot own a folder, so removing the `.rpm` leaves `/usr/share/doc/apertrust` empty.
- No package of Apertrust Nightly has a file in common with Apertrust's, so the `.deb`s and `.rpm`s install side by side: its icons and MIME types on Linux are named after its own id.
- The Linux packages' build runs in a container pinned by digest, which installs the tools the runner's image has: git, the compiler and linker, rustup, file and zsync ([packaging.md](../packaging.md), Nightly builds).
- The installer's script is Apertrust's own, `packaging/windows/installer.nsi`: cargo-packager 0.11.8's template with:
  - the per-user folder `%LOCALAPPDATA%\Programs\Apertrust`;
  - the raw types registered under Open With alone (cargo-packager's makes Apertrust their default handler);
  - `.apxmp`'s default `Apertrust.Edit`;
  - the open verb's `MultiSelectModel=Document` ([0089](0089-one-instance-and-one-window-per-user-data-folder.md));
  - a Send To shortcut;
  - an uninstaller that removes them (cargo-packager's leaves them behind).
  - A new cargo-packager's template is compared with it.
- The Windows app is a windowed program, so no console opens beside it; started from a terminal it attaches to that terminal's console, so `--version`, `-d` logs and errors print there ([packaging.md](../packaging.md), Windows). The CLI stays a console program.
- The nightly builds package Apertrust Nightly, which installs beside Apertrust, each package on its own platform (`tools/package.sh --nightly`, `nightly-builds.yml`).
- Android's package is outside cargo-packager, which has no Android target: a Gradle project in `packaging/android/` with cargo-ndk, run by `tools/package.sh --android` ([0122](0122-apertrust-on-android.md)).
- A release builds every desktop package on its own platform, and the snaps, from a `release-X.Y.Z` tag, by the same jobs as the nightly builds (`release.yml` and `packages.yml`), and is drafted on GitHub. Android's release APK waits for its release key.
- Planned: a Developer ID and notarisation on macOS, a code-signing certificate on Windows, Flatpak on Linux, and the Snap's publishing to the Snap Store ([0144](0144-a-snap-on-linux-beside-flatpak.md); [packaging.md](../packaging.md)).
