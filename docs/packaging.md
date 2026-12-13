# Packaging

How Apertrust becomes a package a person installs on macOS, Windows and Linux, and, experimental, on Android tablets: what each package holds, how to build one, and what is still missing (decisions 68 and 122). Android's APK is built outside cargo-packager, by Gradle (below, Android, experimental).

One tool builds every package, [cargo-packager](https://github.com/crabnebula-dev/cargo-packager), from one file, `packaging/Packager.toml`, but the `.rpm`, which cargo-packager does not make: [cargo-generate-rpm](https://github.com/cat-in-136/cargo-generate-rpm) builds it from `packaging/linux/rpm.toml`. `tools/package.sh` builds the release binaries for the computer it runs on, fills in the version and runs them. Both are build tools, installed on the machine that packages; nothing of them is compiled into Apertrust or shipped with it.

## The packages

| Platform | Package | What it holds |
| --- | --- | --- |
| macOS | `Apertrust.app` | `Contents/MacOS/apertrust` (the app) and `apertrust-cli`; `Contents/Resources/` with the icon, `LICENSE`, `CREDITS.md` and `licences/`; the bundle's `Info.plist` |
| macOS | `apertrust-<version>-macos-arm64.dmg` for Apple silicon and `apertrust-<version>-macos-x86_64.dmg` for Intel | The app and a link to Applications, with the icon as the volume's, in a window of Apertrust's own with a background (below), signed ad hoc; one image per architecture, so each download holds only its own code |
| Windows | `apertrust-<version>-windows-x64-setup.exe`, or `-windows-arm64-setup.exe` for Windows on Arm | An NSIS installer for the person installing, with no administrator's rights, into `%LOCALAPPDATA%\Programs\Apertrust`: both executables and the licences, a Start menu shortcut, the raw file types in Open With, the edit's as Apertrust's own, and an uninstaller (below, Windows) |
| Windows | `apertrust-<version>-windows-x64-portable.zip`, or `-windows-arm64-portable.zip` | An `Apertrust` folder with both executables and the licences, to run from anywhere |
| Linux | `apertrust-<version>-linux-x86_64.AppImage`, or `-linux-aarch64.AppImage` for Arm | The app and the CLI in `usr/bin`, the desktop file, the AppStream metadata, the MIME types, the icons and the licences (in `usr/lib/apertrust`) |
| Linux | `apertrust-<version>-linux-amd64.deb`, or `-linux-arm64.deb` for Arm | A Debian package for Debian, Ubuntu and their derivatives: the app and the CLI in `/usr/bin`, the rest in `/usr/share` (below, Linux) |
| Linux | `apertrust-<version>-linux-x86_64.rpm`, or `-linux-aarch64.rpm` | An RPM package for Fedora, RHEL 10 and openSUSE, with the same files |
| Linux | `apertrust-<version>-linux-x86_64.tar.gz`, or `-linux-aarch64.tar.gz` | The same laid out as a prefix (`bin/`, `share/applications`, `share/metainfo`, `share/mime/packages`, `share/icons/hicolor`, `share/doc/apertrust`), to copy into `~/.local` or `/usr/local` |

**The file names** are `<name>-<version>-<os>-<arch>[-<kind>].<ext>`, all lower case but the AppImage's extension, `.AppImage`, with `-` between every part: the name `apertrust`, or `apertrust-nightly` (below); the system `macos`, `windows` or `linux`; the architecture in the system's own words, `arm64` or `x86_64` on macOS, `x64` or `arm64` on Windows, `x86_64` or `aarch64` on Linux, but Debian's own, `amd64` or `arm64`, in the `.deb`, as its control file names it; and the kind on Windows, `setup` for the installer and `portable` for the zip. So `apertrust-0.2.0+615-macos-arm64.dmg`, `apertrust-nightly-0.2.0+615-linux-aarch64.AppImage`, `apertrust-0.2.0+615-linux-amd64.deb`, `apertrust-0.2.0+615-linux-x86_64.rpm`. cargo-packager has no template for its files' names, so `tools/package.sh` renames the disk image, the installer, the AppImage and the `.deb` it writes, mapping the target to `<os>-<arch>` in one function, and names the `.rpm`, the zip and the tarball itself.

**The licences** in every package: `LICENSE` (the GPL), `CREDITS.md` (every component with its licence, and the fonts' and icons' notices, which About also shows), `licences/OFL.txt` (the fonts' licence: the binary compiles IBM Plex Sans in, decision 64), `licences/LICENSE-Lucide` (the interface's icons) and `licences/components.md` (the full text of every component's licence, with the component's own notice where its crate publishes one, the Android app's Java libraries' too, which `tools/credits.sh` writes with cargo-about; [dependencies.md](dependencies.md#tracking-them)).

**Nothing else is bundled.** The app's data, the settings schema among it, is compiled into the binaries (decision 45), so no package has a data folder. On Linux the platform's libraries stay the system's (decision 5): the Vulkan loader and drivers, libwayland, libxkbcommon, the X11 libraries and libdbus are loaded at run time, left out of the AppImage and named as dependencies of the `.deb` and the `.rpm`.

**The version** is the build's (decision 44), as `--version` prints it, `0.2.0+12~gabc1234`. A package's own version is the release's three numbers and the count of commits, `0.2.0+615`, since installers take numbers only: the bundle's `CFBundleShortVersionString` is `0.2.0` and its `CFBundleVersion` `615`, the Windows executable's version resource `0.2.0.615` with the full version as its text, the `.deb`'s `Version` and the `.rpm`'s `Version` `0.2.0+615` (with the `Release` `1`), and the files are named with `0.2.0+615`. Both formats take it as it is: it has only digits, dots and `+`, and `~` for an alpha or a beta (below), never Debian's revision separator `-`, which RPM's version forbids; the script drops the build's `~gHASH` with the rest after the three numbers. A `+` sorts after, so `0.2.0+615` is newer than `0.2.0` to apt and to rpm alike, and newer than `0.2.0+614`. With `APERTRUST_VERSION` set, the version is the packager's and the package's is its leading `X.Y.Z`, which it must have.

**An alpha or a beta**, built from `release-X.Y.Za` or `release-X.Y.Zb` (decision 44), as `0.1.0a+12~gabc1234`, keeps its stage on Linux as `~a` or `~b` after the three numbers: the `.deb`'s and the `.rpm`'s `Version` `0.1.0~a+615`, and the AppImage, the `.deb`, the `.rpm` and the tarball named with it, `apertrust-0.1.0~a+615-linux-amd64.deb`. apt and rpm sort `0.1.0a` after `0.1.0`, so the release would look like a downgrade; `~` sorts before the version it follows, so `0.1.0~a+615`, `0.1.0~b+700`, `0.1.0+800` and `0.2.0~a+900` come in that order to both (`dpkg --compare-versions`, rpm's `rpm.vercmp`). The AppImage, with no version of its own but its name, takes the `.deb`'s, so every Linux file of a build names one version. macOS's and Windows' packages keep numbers only, their files' names too, `apertrust-0.1.0+615-macos-arm64.dmg`: the bundle's `0.1.0` and `615`, the installer's `0.1.0+615`, which NSIS reads as numbers alone, and the executable's `0.1.0.615` with the full version as its text; so `tools/install.sh` compares the bundle's version with the file's as before. Android's `versionName` is the full version, its `versionCode` the count. `tools/package.sh --check-versions`, which pre-commit runs when the script changes, checks the mapping on its cases.

## The metadata

In `packaging/`, beside the configuration:

- `macos/Info.plist`: the bundle's keys, merged over those cargo-packager writes: the name, the version, macOS 11 at least (the oldest that runs on Apple silicon, for both architectures), the photography category, the interface's languages (en-GB, uk, pl), and the raw document types, Apertrust an editor of them at the Alternate rank, so it is offered in Open With and never takes over the raws another app opens; and folders, as a viewer at the rank None, so a folder dropped on the Dock icon opens while Apertrust is never offered as a folder's app. Apertrust's own type, the edit (`.apxmp`), is exported as `org.apertrust.edit`, conforming to `public.xml` and `public.data`, with Apertrust its editor at the rank Owner, so a double-click opens it; its icon is macOS's own document page with the mark on it and the word APXMP under it, which macOS draws once the bundle is signed, as the script signs it ad hoc: `UTTypeIcons` names the badge, the icon set `EditBadge` of an asset catalog (`UTTypeIconBadgeName`, which Apple documents as the name of an icon set in the app's asset catalog), and the word (`UTTypeIconText`); the script compiles the catalog into `Contents/Resources/Assets.car`, which Packager.toml's `Assets.car` resource, left out on other platforms, puts in the bundle. Apertrust Nightly's bundle names the same badge, so the edit's icon is the same in both. Each type is the system's where macOS declares one; seven formats macOS does not name (ARI, CRM, DCS, KDC, MEF, QTK, X3F) are imported as `org.apertrust.raw-image.<extension>`. The binary embeds `crates/app/assets/macos/Info.plist` for a run without a bundle; its keys agree with these.
- `linux/org.apertrust.Apertrust.desktop`: the desktop entry, with the MIME types of every raw format and the edit's, `application/x-apertrust-edit`, its `Exec` passing `%F`, the files alone ([Opening a raw from the system](#opening-a-raw-from-the-system)); `Icon=`, `StartupWMClass=` and the window's app id, Wayland's and X11's window class alike, are the app's id, so the desktop finds the window's icon: by the file's name where it is the app id, and by `StartupWMClass` where it is not, as for the AppImage's, named after the binary.
- `linux/org.apertrust.Apertrust.metainfo.xml`: the AppStream metadata: the name, the summary, the GPL-3.0-or-later licence, the homepage and the repository.
- `linux/org.apertrust.Apertrust.mime.xml`: the MIME types for the five formats shared-mime-info does not name (ARI, CRM, DCS, ORI, QTK), and the edit's, `application/x-apertrust-edit`, an XML file named `*.apxmp`, which Apertrust is then the one app to declare, so a double-click opens its photo; installed as `share/mime/packages/org.apertrust.Apertrust.xml`.
- **Windows**: the executable's icon and version resource are compiled by the app's `build.rs` through winresource and the SDK's `rc.exe`. `windows/installer.nsi` is the installer's script, cargo-packager's own template at 0.11.8 with Apertrust's changes (below, Windows), which registers every raw extension in `Packager.toml`'s list, and the edit's, `.apxmp`, its second association.

**The file types are tested.** `crates/app/tests/packaging.rs` holds the bundle's document types, the desktop file's MIME types, the MIME package and the installer's extensions, in the config and as its template registers and removes them, to `apertrust_raw::extensions()`, the formats rawler decodes, so a rawler update that adds one fails until the packages open it too; and the edit's type, its document entry, its registration and its removal, and its MIME type in the MIME package and the desktop file. It also holds the app's id to be the same in every file.

**The disk image's window**, what Finder shows when the image is mounted, is Apertrust's in `packaging/macos/dmg`: a 660 × 400 point window on the dark theme's ground, the logo at the top, the app's icon and the Applications link side by side with a thin arrow between them, and "Drag Apertrust to Applications" under them. Finder draws the icons' labels in black over a background picture, in dark mode too, so each sits on a light plate. Its files:

- `background.svg`: the source, in the dark theme's tokens, with the layout in its comment; the logo is linked and the caption outlined, so it renders with no fonts. To change the words, set them as text, outline them with usvg and replace the path.
- `background.tiff`: the background at 1× (660 × 400, 72 dpi) and 2× (1320 × 800, 144 dpi) in one file, as Finder takes a background for Retina screens; written by `tools/build-dmg-background.sh`, which renders the SVG with resvg through the app's `dmg_background` example and joins the two with macOS's `tiffutil`. Run it on a Mac after the SVG or the logo changes and commit the TIFF.
- `layout.DS_Store`: Finder's view of the window: its size, icon view with no toolbar, icons of 128 points with labels of 13, the app at (170, 196) and Applications at (490, 196), and the background. `layout-nightly.DS_Store` is the same for Apertrust Nightly's image (below), its volume and its bundle named `Apertrust Nightly`. `generate.py` writes both from nothing, holding no path, user or disk of the machine that ran it; run it by hand when the layout changes, with `pip install ds_store==1.3.3 mac_alias==2.2.3` (both MIT) in a virtual environment, and commit the files, so packaging never needs Python.

`tools/package.sh` adds both to each image after cargo-packager makes it, with `hdiutil` alone: the image made writable, attached with no Finder window, given `.background/background.tiff` and `.DS_Store`, compressed again and signed again. The layout finds its background by the volume's name, so the volume is the product's, `Apertrust` or `Apertrust Nightly`, with no version, as cargo-packager names it; the script stops on any other.

**The icons** are rendered from the mark's SVGs by `tools/build-icons.sh` into `crates/app/assets/icons`, beside their sources and the window's icon, which the binary compiles from the same tree: the `.icns`, the `.ico` (16 to 256 px) and the hicolor tree, named after the app id ([its README](../crates/app/assets/icons/README.md)). Apertrust Nightly has a set of its own beside them, from its own SVGs, on a night plate; the Windows executable's `.ico`, and the window's icon, come from the build flag that names the app Apertrust Nightly. The edit's document icon on Windows, `apertrust-apxmp.ico`, is the executable's icon resource 2, beside the app's, 1 (`crates/app/build.rs`), Nightly's too; on macOS the system draws the edit's page and its text, and the badge on it is the mark alone, rendered from `apertrust-apxmp-macos-badge.svg` and its `-small` drawing into the icon set `EditBadge` of `png/macos/Assets.xcassets`, which `tools/package.sh` compiles with `actool` into `Assets.car` for the bundle; Apertrust Nightly's bundle takes the same badge, as its Windows executable takes the same edit icon.

## Windows

- **A windowed program.** `apertrust.exe` is built for Windows' window subsystem, in a release build and a debug one alike (`#![windows_subsystem = "windows"]`), so no console opens beside it from Explorer or the Start menu. `apertrust-cli.exe` stays a console program.
- **Its terminal.** Started from one, the app attaches to its console first thing (`AttachConsole(ATTACH_PARENT_PROCESS)`, in `apertrust-display`), before the log is set up, and points stdout and stderr at it where they have no handle; one redirected to a file or a pipe is kept. So `--version`, `-d`'s lines and its errors print there; started from Explorer, nothing is printed. cmd and PowerShell do not wait for a windowed program, so its lines come after their prompt; `start /wait apertrust --version` in cmd, or a pipe (`apertrust --version | more`), waits.
- **The install folder** is `%LOCALAPPDATA%\Programs\Apertrust`, Windows' place for a person's programs; `%LOCALAPPDATA%\Apertrust` is left to the cache folder (`docs/settings.md`).
- **Open With only.** For each raw extension, in `HKCU\Software\Classes`, the installer writes the ProgID `Apertrust.RawImage` (its name, icon and `shell\open\command`), the ProgID's name under `.<ext>\OpenWithProgids`, and the app's own entry, `Applications\apertrust.exe`, with its name, icon, command and the extensions under `SupportedTypes`. It never writes a raw extension's default value, so Apertrust is offered in Open With and becomes a type's default only when the person chooses it. Each `shell\open` verb, the ProgIDs' and the `Applications` entry's, has `MultiSelectModel` = `Document` ([decision 89](decisions/0089-one-instance-and-one-window-per-user-data-folder.md)): where the person makes Apertrust a type's default, Open on several files starts the app once per file, each start handing its file to the running instance. `Player` would invoke it once, its `%1` the first file alone. Windows shows a command-line verb with `Document` for up to 15 selected files and hides it past that, so larger selections go through Send To.
- **Send To.** Explorer offers Open With for one file alone, so the installer adds `Apertrust.lnk` (Apertrust Nightly's `Apertrust Nightly.lnk`) to the person's Send To folder (`%APPDATA%\Microsoft\Windows\SendTo`): Send To on several raws starts the app once with every file on its command line, without making it any type's default. Windows limits a command line to 32,767 characters, a few hundred files with typical paths, so a larger selection cannot all arrive this way. It is part of the file types' registration, not one of the shortcuts `/NS` or the Start menu page's "Do not create shortcuts" leaves out. Explorer offers it for any selection, folders included, and the app takes what it passes as a command line's paths: raws and edits open one photo, a folder opens folder mode, and anything else is refused with the alert. Windows 11 shows Send To under Show more options. The uninstaller removes it.
- **The edit, Apertrust's own.** `.apxmp` gets the ProgID `Apertrust.Edit`, named "Apertrust edit", its `DefaultIcon` the executable's document icon, `"<install folder>\apertrust.exe",-2`, and the same `shell\open\command`, which opens the edit's photo; the ProgID's name under `.apxmp\OpenWithProgids`, `.apxmp` in the `Applications` entry's `SupportedTypes`, and, as Apertrust owns the extension, `.apxmp`'s default value, `Apertrust.Edit`.
- **The uninstaller** removes exactly those: `.apxmp`'s default where it is still `Apertrust.Edit`, the ProgIDs' names from each `OpenWithProgids` (the key, and the extension's, only where nothing else is left in it), the ProgIDs, the `Applications` entry, the Start menu entry (in the folder chosen at install, which the installer's key keeps), the desktop shortcut, the Send To shortcut, the files it installed with the install folder once empty, the uninstall entry and the installer's own key. The person's settings and edits, elsewhere, stay. A default the person chose for a type is the system's to forget.

## Linux

The `.deb` and the `.rpm` install into `/usr`, from the tree `tools/package.sh` lays out for the tarball:

- `/usr/bin/apertrust` and `/usr/bin/apertrust-cli`;
- `/usr/share/applications/org.apertrust.Apertrust.desktop`, `/usr/share/metainfo/org.apertrust.Apertrust.metainfo.xml` and `/usr/share/mime/packages/org.apertrust.Apertrust.xml`;
- the icons in `/usr/share/icons/hicolor/<size>/apps/org.apertrust.Apertrust.png`, and the scalable `.svg`;
- the licences in `/usr/share/doc/apertrust/`: `LICENSE`, `CREDITS.md` and `licences/`.

cargo-packager's `.deb` also holds what it puts in every Linux package, the AppImage's too: the licences again in `/usr/lib/apertrust` and the icons again under the binary's name, `apertrust.png`. Its own desktop file, named after the binary, is turned off (`generateDesktopEntry = false`), since the desktop file must be named after the app id, which the window's Wayland app id and the metadata's `launchable` name; the AppImage takes ours under the binary's name, as cargo-packager links it at the AppImage's top.

**No maintainer scripts.** The system's triggers refresh the desktop, MIME and icon caches when either package installs or removes its files: dpkg's on Debian and Ubuntu (desktop-file-utils, shared-mime-info, hicolor-icon-theme), rpm's file triggers on Fedora, RHEL and openSUSE. The `.rpm` needs no shell (`require-sh = false`).

**Dependencies**, those the binaries link and those they load at run time ([0005](decisions/0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md)); `crates/app/tests/packaging.rs` holds the two lists to the same libraries, which the AppImage leaves out:

| Library | `.deb`: `Depends` (Ubuntu 22.04 and later, Debian 12 and later) | `.rpm`: `Requires` (Fedora, RHEL, openSUSE) |
| --- | --- | --- |
| glibc | `libc6 (>= 2.35)`, the newest version the binaries' symbols need, read with `objdump` | `libc.so.6(GLIBC_…)(64bit)` and `libm.so.6(GLIBC_…)(64bit)`, found by cargo-generate-rpm |
| libgcc | `libgcc-s1` | `libgcc_s.so.1()(64bit)`, found by cargo-generate-rpm |
| The Vulkan loader | `libvulkan1` | `libvulkan.so.1()(64bit)` |
| libwayland | `libwayland-client0` | `libwayland-client.so.0()(64bit)` |
| libxkbcommon | `libxkbcommon0`, `libxkbcommon-x11-0` | `libxkbcommon.so.0()(64bit)`, `libxkbcommon-x11.so.0()(64bit)` |
| The X11 libraries winit loads | `libx11-6`, `libx11-xcb1`, `libxcb1`, `libxcursor1`, `libxi6` | `libX11.so.6()(64bit)`, `libX11-xcb.so.1()(64bit)`, `libxcb.so.1()(64bit)`, `libXcursor.so.1()(64bit)`, `libXi.so.6()(64bit)` |
| libdbus, for the file dialogs' portal | `libdbus-1-3` | `libdbus-1.so.3()(64bit)` |
| A Vulkan driver, recommended | through `libvulkan1`, which recommends `mesa-vulkan-drivers \| vulkan-icd` | `Recommends: (mesa-vulkan-drivers or libvulkan_lvp or libvulkan_radeon or libvulkan_intel or libvulkan_nouveau)` |

- **Debian's names** are each library's package, the same from Ubuntu 22.04 and Debian 12 on. cargo-packager 0.11.8 writes `Depends` alone, no `Recommends`; libvulkan1's own recommendation brings a driver, which apt installs by default.
- **RPM's capabilities** name each library by its file, as rpm itself does, so one `.rpm` installs on Fedora, RHEL and openSUSE, whose packages of them are named differently. rpm marks every 64-bit library `(64bit)`, on aarch64 as on x86_64, so the list is the same for both.
- **The build base.** The nightly builds make the Linux packages in an Ubuntu 22.04 container: a binary needs the glibc it was linked against or newer, and Ubuntu 22.04's, 2.35, is the oldest of the systems the packages are for, so one package of each runs on Ubuntu 22.04 and later, Debian 12 and later, Fedora, openSUSE Leap 15.6 and Tumbleweed, and RHEL 10. RHEL 9's glibc is 2.34: the binaries need 2.35 for `hypot`, whose symbol glibc 2.35 versioned anew, so neither package installs there.

**Installing:**

```sh
# From where the package was downloaded, ~/Downloads here.
sudo apt install ~/Downloads/apertrust-*-linux-amd64.deb       # Debian, Ubuntu
sudo dnf install ~/Downloads/apertrust-*-linux-x86_64.rpm      # Fedora, RHEL 10
sudo zypper install --allow-unsigned-rpm ~/Downloads/apertrust-*-linux-x86_64.rpm   # openSUSE
```

`sudo apt remove apertrust`, `sudo dnf remove apertrust` or `sudo zypper remove apertrust` removes it. `tools/install.sh` downloads and installs the right one itself ([Installing with the script](#installing-with-the-script)).

**Checked** on x86_64 in containers of Ubuntu 22.04 and 24.04, Debian 12, Fedora 43, AlmaLinux 10 (RHEL 10's), and openSUSE Leap 15.6 and Tumbleweed: installed with its dependencies, both programs run, `apertrust-cli gpu` finds lavapipe, the Vulkan driver the dependencies brought (but on openSUSE, whose container images install no recommended package), the caches name its desktop file, MIME types and icons, and removing it removes its files and its desktop file's entries, Apertrust and Apertrust Nightly installed side by side.

## Apertrust Nightly

The nightly builds are Apertrust Nightly, a development build that installs and runs beside Apertrust: its own name, id, executables, package files and user data folder ([settings.md](settings.md), Development builds), so neither replaces the other.

**Which builds are Nightly:** the nightly packages are always Nightly; the nightly job says so explicitly. Every other build, from source or `cargo run`, stays Apertrust while no release tag exists, and becomes Nightly once one does: a build not on a release tag, when the history has one.

`tools/package.sh --nightly` packages it. The binaries are built with `APERTRUST_NIGHTLY=1`, which makes them name themselves Apertrust Nightly and keep their settings in its folder, and are copied as `apertrust-nightly` and `apertrust-nightly-cli`: the Windows installer registers Open With and finds a running app by the executable's name, and the tarball's `bin/` shares a prefix with Apertrust's. Its icon is its own, the Slider A on a night-indigo plate, so the Dock, the taskbar and the launcher never show two alike (`crates/app/assets/icons/README.md`): the `.icns`, the `.ico` and the hicolor files under its id take Apertrust's place through `nightly-identity.txt`, the executable's `.ico` and the window's icon follow the same build flag, and the Android APK takes its own foreground and background. The packaging files are given the identity `packaging/nightly-identity.txt` lists, each line a text and what replaces it; without `--nightly` they are used as they are. The Linux tree the script lays out names the MIME types, the icons and the licences' folder after Apertrust Nightly's id and name itself.

| Platform | Apertrust Nightly's packages |
| --- | --- |
| macOS | `apertrust-nightly-<version>-macos-arm64.dmg` and `apertrust-nightly-<version>-macos-x86_64.dmg`, the volume `Apertrust Nightly`, laid out by `layout-nightly.DS_Store`, holding `Apertrust Nightly.app`: the bundle id `org.apertrust.Apertrust.Nightly`, its name `Apertrust Nightly`, the executables `apertrust-nightly` and `apertrust-nightly-cli`, the edit's type at the rank Alternate, so it opens edits but never takes them from Apertrust |
| Windows | `apertrust-nightly-<version>-windows-x64-setup.exe` and `-windows-arm64-setup.exe`, installing into `%LOCALAPPDATA%\Programs\Apertrust Nightly` with its own uninstall entry, Start menu shortcut `Apertrust Nightly`, ProgIDs `Apertrust.Nightly.RawImage` and `Apertrust.Nightly.Edit`, the edit's in Open With alone, never `.apxmp`'s default, and Open With entry `Applications\apertrust-nightly.exe`; `apertrust-nightly-<version>-windows-x64-portable.zip` and `-windows-arm64-portable.zip`, an `Apertrust Nightly` folder |
| Linux | `apertrust-nightly-<version>-linux-x86_64.AppImage`, `-linux-amd64.deb`, `-linux-x86_64.rpm` and `-linux-x86_64.tar.gz`, and `-linux-aarch64` (`-linux-arm64.deb`) for Arm, each AppImage with its `.zsync` (below, Nightly builds), with `apertrust-nightly` and `apertrust-nightly-cli`, the desktop entry `org.apertrust.Apertrust.Nightly.desktop` (named Apertrust Nightly), the metadata `org.apertrust.Apertrust.Nightly.metainfo.xml`, the MIME types `org.apertrust.Apertrust.Nightly.xml`, the icons under its id, `org.apertrust.Apertrust.Nightly.png`, on the night plate, and the licences in `share/doc/apertrust-nightly`, so the `.deb` and the `.rpm` install beside Apertrust's with no file in common |

`crates/app/tests/packaging.rs` applies `nightly-identity.txt` to the files as the script does, and checks that each line still matches and that every package names Apertrust Nightly by its own id.

## Opening a raw from the system

Decision 46. A raw opened with Apertrust from the system, by Open With or a double-click, opens that photo alone, [one photo](library.md#one-photo), as `apertrust FILE` from a terminal, File › Open… and a drop do; several opened together open together. An edit, `IMG.ARW.apxmp`, opens its photo the same way, the name without its lower-case `.apxmp` (`sidecar::photo_for`); one whose photo is not beside it is refused with the alert, which names the photo. Each platform delivers them its own way:

- **macOS** sends Open With, a double-click and a drop on the Dock icon as an open-documents event, not arguments, at the launch or while the app runs; `apertrust-display` receives it (`receive_opened_files`). The bundle's document types, `CFBundleDocumentTypes` in `Info.plist`, declare the raw types, the edit's, and folders at the rank None, for the Dock icon alone. Files that come while the window is minimised bring it back and to the front. One selection may arrive as several events; the files of those that come before the app has finished looking at the first open together, and an event after that opens over them.
- **Windows:** the ProgID's and the `Applications` entry's `shell\open\command` pass `"%1"`, the file alone.
- **Android:** a file manager's or a gallery's open is an `ACTION_VIEW` intent, at the start or as a new intent; its URI, mapped to a path, opens that file alone (below, Android, Opening from another app).
- **Linux:** the desktop entry's `Exec` passes `%F`, every file chosen, alone; started from a menu it passes none, and nothing opens. Apertrust Nightly's entry declares the edit's type too, Linux having no rank to keep it from a desktop's default; where both are installed, a desktop that takes the first entry in its cache's order takes Apertrust's, `org.apertrust.Apertrust.desktop`.

The app takes the paths on its command line as a drop's, whoever passed them, Windows' Send To among them, whatever its selection holds, so it never needs to tell a launcher from a terminal: looked at off the interface's thread once the window is open, a file that opens nothing refused with an alert in the window, a launcher having no terminal, its reason also on stderr; `apertrust IMG.ARW.apxmp` from a terminal opens its photo, as a double-click on the edit does. **`--in-folder`**, which the registrations passed while Open With opened the photo's folder and a terminal the photo alone, is accepted and ignored, left out of `--help`, until the first release is tagged, so a desktop entry or a registration an earlier nightly build wrote still opens its files; it is removed in that release, whose registrations never passed it.

**A folder from the system** opens in folder mode from a drop on the Mac's Dock icon, from Windows' Send To, which Explorer offers for a folder as for any selection, and from a terminal, `apertrust FOLDER`. Neither Windows' registrations nor the Linux desktop entry declare folders (no `inode/directory`), so Apertrust is never offered in a folder's Open With or as its default app; a folder passed on the command line, as a script may give, opens it too.

`tests/packaging.rs` holds the desktop entry and both installer lines to passing the files alone, with no `--in-folder`, and the folder's document type to the rank None.

**One instance and one window per user data folder** ([decision 89](decisions/0089-one-instance-and-one-window-per-user-data-folder.md); [gui.md](gui.md#instances-and-windows)). On Windows and Linux a start that finds the app running on its user data folder hands its paths, already absolute, and its activation token to that instance through a named pipe or an abstract Unix socket, and exits; the instance opens them as an open from outside, replacing its window's place. By platform:

- **macOS:** LaunchServices sends Open With, a double-click and a Dock drop to the running app as the open-documents event, and activates it; there is no channel. A start of the binary that finds the lock held, from a terminal say, is refused on stderr with exit status 1. An instance on another user data folder takes an open-documents event LaunchServices delivers to it, as any instance does.
- **Windows:** Open With takes one file. Several come through Send To, one start with every file, or through Open where Apertrust is the type's default, one start per file, each handing off. A start that finds the instance hands off, calling `AllowSetForegroundWindow` so the instance may come to the front, and the instance joins the files, each arriving within 500 ms of the one before, into one open, so raws opened together open together while their hand-offs arrive less than 500 ms apart; a later one is an open of its own. While the instance is starting, every hand-off joins its own command line. The switch test opens 15 raws with Open, the most Explorer offers it for with `Document`, Apertrust the type's default, on Windows 11, the app closed and running, and records the largest gap between the hand-offs' arrivals at the instance, the gap the join times; Send To cannot stand in, being one start. Above 250 ms, Explorer's `DelegateExecute` verb replaces the join before the first release.
- **Linux:** the desktop entry passes every file in one start, which hands off with `XDG_ACTIVATION_TOKEN` on Wayland, or `DESKTOP_STARTUP_ID` on X11, so the compositor lets the window come forward.

Every user data folder is the same application: one app id, `org.apertrust.Apertrust`, one icon and one set of file associations, opens from outside reaching, on Windows and Linux, the instance on the folder a start with no `--user-data-dir` uses: `APERTRUST_USER_DATA_DIR`'s where the desktop session sets it, else the platform's. Apertrust Nightly, with its own identity, is the one separate application.

**Checked by hand** on each platform, since no test drives the system's opening:

- macOS: a double-click on a raw with the app closed and with it running; a double-click on an edit, and on one whose photo is gone; the edit's icon in Finder, the Apertrust mark on the page and the word APXMP under it, in Apertrust's bundle and in Apertrust Nightly's; Open With; raws and a folder dropped on the Dock icon; several raws from one folder and from two; a raw opened while the window is minimised, which brings it back; one opened under About or Settings, which opens once it closes.
- Windows: Open With and a double-click on a raw after installing, the registry's command passing the file alone; Send To on 20 raws opening them together in one window; Open on up to 15, Apertrust the type's default, doing the same (still to check, #346); a folder through Send To opening in folder mode; a raw opened while the app runs coming to the front; a double-click on an edit, its icon in Explorer; a file that opens nothing refused with the alert; after uninstalling, `.apxmp`'s default gone where it was still Apertrust's.
- Android: a raw opened from the system's Files app, browsing the tablet, its Images and its Downloads, and from Files by Google's Open with, the app closed and running; one from a cloud drive refused with the alert.
- Linux: a file manager's Open With with one file and several, a double-click on an edit opening its photo, and the app started from the menu with none; a file opened while the app runs coming to the front on GNOME and KDE, on Wayland and X11.

## Building one

[packaging/README.md](../packaging/README.md) is the short version: what each platform needs, the command, and how to try each package.

```sh
cargo install --locked cargo-packager --version 0.11.8   # once; the script checks the version
cargo install --locked cargo-generate-rpm --version 0.21.1   # once, on Linux; checked too
tools/package.sh                 # this platform's packages into target/package/<target>/out
tools/package.sh --nightly       # Apertrust Nightly's, as the nightly builds are
APERTRUST_VERSION=0.2.0 tools/package.sh                  # a packager's version
```

- **macOS**: Xcode's command-line tools (`lipo`, `codesign`, `hdiutil`) and Xcode itself, for `actool`, which compiles the edit's badge (its licence agreed and its first launch run, `sudo xcodebuild -runFirstLaunch`, or `actool` fails to start). The script packages each Apple target installed, a disk image for Apple silicon and one for Intel (`rustup target add aarch64-apple-darwin x86_64-apple-darwin` installs both); `--target aarch64-apple-darwin` or `--target x86_64-apple-darwin` packages one. The disk image is made without driving Finder, its window laid out by the committed `.DS_Store` (above); `--finder-layout` also has create-dmg arrange it in Finder first, which needs a logged-in session and may ask to let the terminal control Finder, and the committed layout then replaces its own.
- **Windows**: the MSVC toolchain with the Windows SDK, whose `rc.exe` compiles the resources, from Git Bash; the portable zip is written by PowerShell's `Compress-Archive`. An x64 or Arm system packages its own; `--target aarch64-pc-windows-msvc` names Arm's. From PowerShell, the script runs through Git's bash:

  ```powershell
  & "C:\Program Files\Git\bin\bash.exe" tools/package.sh --nightly
  ```
- **Linux**: an x86_64 or aarch64 system with `objdump` (binutils), which the `.deb`'s glibc is read with, and `ldd`, which cargo-generate-rpm finds the `.rpm`'s libraries with. The packages need the glibc they are built on or newer, so a build for others is made on the oldest system they are for, as the nightly builds are (above, Linux). The AppImage runs linuxdeploy without FUSE; in a container with no FUSE at all, `APPIMAGE_EXTRACT_AND_RUN=1` has linuxdeploy's AppImage plugin extract itself too.
- **What cargo-packager downloads** into its tools folder the first time: the create-dmg script, pinned by its commit, on macOS; NSIS and its plugins, checked by SHA-1, on Windows; linuxdeploy and its AppImage plugin on Linux. AppRun, the AppImage's launcher, `tools/package.sh` puts there first, from the same URL, checked by its SHA-256, with mode 0755: cargo-packager 0.11.8 gives the one it downloads 0764, which the AppDir's copy keeps as 0744, and appimagetool refuses an AppRun that others cannot run.

## The CLI

Every desktop package holds `apertrust-cli` beside the app; Android's APK holds none, the CLI there being a development build run over `adb` (decision 122):

- **macOS**: `Apertrust.app/Contents/MacOS/apertrust-cli`. To put it on the `PATH`: `ln -s /Applications/Apertrust.app/Contents/MacOS/apertrust-cli /usr/local/bin/apertrust-cli` (or a folder of one's own on the `PATH`).
- **Windows**: `apertrust-cli.exe` in the install folder, `%LOCALAPPDATA%\Programs\Apertrust`, or in the zip's folder; add the folder to the user's `Path` to run it anywhere.
- **Linux**: `/usr/bin/apertrust-cli` from the `.deb` or the `.rpm`, on the `PATH`; the tarball's `bin/apertrust-cli`. The AppImage starts the app; its CLI is in `usr/bin` once extracted with `--appimage-extract`.

Planned with MCP (Phase 6; decision 108): `apertrust-mcp`, the MCP server an agent's client launches, beside `apertrust-cli` in every package, in the same places. In Flatpak and the Snap the assistants' channel is a socket file in a runtime folder the sandbox shares, decided with the Flatpak and, for the Snap, with MCP itself (decision 144; [session-protocol.md](session-protocol.md#the-local-channel)).

## Android, experimental

The app runs on an Android tablet, experimental (decision 122, steps 1 to 4, and step 6's signed packages with their licences and opening from another app): an APK for arm64 (`arm64-v8a`) and Android 11 (API level 30) or later, its description saying it is experimental.

| APK | App id and name | Signed with |
| --- | --- | --- |
| `apertrust-<version>-android-arm64.apk` | `org.apertrust.Apertrust`, Apertrust | the release key the maintainer holds |
| `apertrust-nightly-<version>-android-arm64.apk` | `org.apertrust.Apertrust.Nightly`, Apertrust Nightly | Apertrust Nightly's own key |
| `apertrust-<version>-android-arm64-debug.apk`, `apertrust-nightly-<version>-android-arm64-debug.apk` | as above | the SDK's debug key, when no key is given, as contributors build it |

Apertrust Nightly is an app of its own, installing beside Apertrust, its library built with `APERTRUST_NIGHTLY=1` as the desktop's is (above, Apertrust Nightly). Each APK's `versionName` is the build's version (decision 44), and its `versionCode` the count of commits in the build's history, which rises with every build of main; the script refuses a shallow clone, which has no such count (`git fetch --unshallow --tags`). Each APK holds the licences every package ships in its assets, `assets/LICENSE`, `assets/CREDITS.md` and `assets/licences/` (above, The packages), and About shows `LICENSE` and `CREDITS.md`, compiled into the app, as on the desktop.

**Building it:** `tools/package.sh --android`, or `--android --nightly` for Apertrust Nightly, from any desktop platform, into `target/package/aarch64-linux-android/out/`. It needs:

- cargo-ndk 4.1.2 (`cargo install --locked cargo-ndk --version 4.1.2`), which the script checks, and the NDK, `ANDROID_NDK_HOME` or else `ANDROID_NDK_LATEST_HOME`, as GitHub's Ubuntu runner sets both; r30 is the one used;
- the SDK, `ANDROID_HOME`, with the platform `compileSdk` names and build-tools 35 or later, whose `zipalign` aligns for 16 KB pages, the newest installed used, and a JDK 17 or later (`JAVA_HOME`, Android Studio's `jbr` will do);
- Gradle, which the script downloads once into `external/gradle-<version>`, its SHA-256 checked, as `tools/fetch-slang.sh` does Slang's compiler. Every dependency Gradle fetches is checked against `packaging/android/gradle/verification-metadata.xml`'s SHA-256s, written by Gradle (`--write-verification-metadata sha256`) and holding `aapt2` for Linux, macOS and Windows; after a version changes, write it again and review its diff. Gradle retries a download up to 8 times from 2 s apart (`gradle.properties`), and the nightly build keeps its downloads between runs, saved even when a run fails, so Maven Central's 429s to GitHub's runners cost each run only what the last one lacked.

**What it does:**

1. cargo-ndk builds the app for `aarch64-linux-android` at API level 30, release. On Android the app's binary is linked as a shared object, `libapertrust.so`, for 16 KB pages, exporting only what GameActivity looks up by name (`crates/app/build.rs`), since cargo makes no `cdylib` of a binary's crate; decision 122 has this go once the app is a library. The script strips it with the NDK's `llvm-strip`: about 36 MB.
2. Gradle builds the project in `packaging/android/` with the Android Gradle Plugin, the library handed over as the `jniLibs` folder, the licences as the `assets` folder, laid out as `Packager.toml`'s resources are, and the app id, the name and the version as properties, into the APK, about 45 MB: with a key, its release build, unsigned; without, its debug build, signed with the debug key.
3. With a key, the build-tools' `zipalign -P 16` aligns the release build, the library, stored uncompressed, on a 16 KB page, and `apksigner` signs it, after aligning, as the signature covers the alignment.
4. `apksigner verify` checks the signature, and `zipalign -c -P 16` that the library is on a 16 KB page, which Android 15's devices with 16 KB pages need, failing the build otherwise.

**Signing it:** the key never enters the repository. The script takes it from the variables below, `APERTRUST_ANDROID_*` for Apertrust's and `APERTRUST_ANDROID_NIGHTLY_*` for Apertrust Nightly's; with no keystore named, it builds the debug APK. The password is not passed to the build's tools in their environment: the script unexports the variable as `--android` starts, before any tool runs, and exports it again only for `apksigner`, handing it the variable's name (`--ks-pass env:…`), never its value; unset, `apksigner` asks for it on the terminal. The script's own process still holds it in the environment it started with, readable by the user's other processes as any variable is; nothing writes it to a file or the log.

| Variable | What it names |
| --- | --- |
| `APERTRUST_ANDROID_KEYSTORE`, `APERTRUST_ANDROID_NIGHTLY_KEYSTORE` | The keystore, a file outside the repository |
| `APERTRUST_ANDROID_KEY_ALIAS`, `APERTRUST_ANDROID_NIGHTLY_KEY_ALIAS` | Its key's alias, `apertrust` and `apertrust-nightly` for the maintainer's; unset, the keystore's one key |
| `APERTRUST_ANDROID_KEYSTORE_PASS`, `APERTRUST_ANDROID_NIGHTLY_KEYSTORE_PASS` | Its password, optional: unset, `apksigner` asks for it |

```sh
APERTRUST_ANDROID_KEYSTORE=~/keys/apertrust.p12 APERTRUST_ANDROID_KEY_ALIAS=apertrust \
    tools/package.sh --android
APERTRUST_ANDROID_NIGHTLY_KEYSTORE=~/keys/apertrust-nightly.p12 \
    APERTRUST_ANDROID_NIGHTLY_KEY_ALIAS=apertrust-nightly tools/package.sh --android --nightly
```

An installed app's updates can never change their key: Android refuses an APK signed with another, the debug key's included, over it, so moving a tablet from a debug APK to the release one, or back, needs `adb uninstall org.apertrust.Apertrust` first, which deletes the app's settings, recents and cache, never the edits beside the photos. Apertrust Nightly's id is its own, so it installs beside either. The nightly builds sign Apertrust Nightly's APK with its key from the `nightly` environment and publish it in the `nightly` pre-release (Nightly builds); the release APK is signed by hand.

**The project** (`packaging/android/`):

| Part | Version | What it is |
| --- | --- | --- |
| Gradle | 9.9.3 | The build, from `tools/package.sh` |
| Android Gradle Plugin | 9.5.3 | `build.gradle.kts` |
| `androidx.games:games-activity` | 4.4.2 | GameActivity's Java side, of the 4.4 line whose C glue android-activity 0.6.1, pinned, compiles into the library (decision 5's exception for GameActivity); android-activity's README names 4.4.0, and 4.4.2 runs on the reference tablet |
| `androidx.appcompat:appcompat` | 1.8.0 | `AppCompatActivity`, which GameActivity extends, to compile `ApertrustActivity` |
| SDK levels | compile 37, target 36, minimum 30 | Android 11 is the least (decision 122) |

- **`ApertrustActivity`**, `org.apertrust.Apertrust.ApertrustActivity`, a subclass of GameActivity, which loads `libapertrust.so` and runs its `android_main`. It only forwards: `startForRust` starts an intent Rust built on the activity's thread, `onActivityResult` hands a system picker's result to its native method `picked`, and `onNewIntent` a new intent to `newIntent`, both of which Rust registers as it starts.
- **The manifest** names the app Apertrust, or Apertrust Nightly from `build.gradle.kts`, describes it as experimental (`android:description`, `res/values/strings.xml`), asks for All files access (`MANAGE_EXTERNAL_STORAGE`), which the person allows on the system's screen the start window opens, and declares Vulkan 1.1 required and large screens alone (`supports-screens`, at least 600 dp at the narrowest), for a store's listing, which stops no sideloaded install; the app itself refuses a phone or a device with less than 7 GiB of memory as it starts, with an alert saying what it needs. The activity handles its own configuration changes, rotation, size, keyboard, density, theme, language and font scale among them, so Android never recreates it under the running engine. It is offered for opening raws from other apps, `ACTION_VIEW` (below, Opening from another app). Backup and device transfer are off for every domain: `android:allowBackup="false"`, `android:dataExtractionRules` (`res/xml/data_extraction_rules.xml`) excluding every domain from `cloud-backup` and `device-transfer`, which Android 12 and later would otherwise do with `allowBackup` off, and `android:fullBackupContent` (`res/xml/backup_rules.xml`) excluding every domain for Android 11. A manufacturer's own transfer tool may still copy the app's data; what it copies is harmless on another tablet: the machine id is worked out there from that tablet's `ANDROID_ID`, and a folder record answers only where the same photos are (decision 122).
- **The launcher icon** is adaptive: the Slider A on the plate's cream, `ic_launcher` and `ic_launcher_round` in `res/mipmap-anydpi-v26`, the background a colour (`src/icon`) and the foreground `crates/app/assets/icons/android/mipmap-<density>/ic_launcher_foreground.png`, which `tools/build-icons.sh` renders from `svg/apertrust-android-foreground.svg` for mdpi to xxxhdpi. Apertrust Nightly's is the same drawing on night indigo: its background `src/icon-nightly` and its foregrounds in `android-nightly`, which `build.gradle.kts` takes for `-Pnightly=true`.

**Trying it** on a tablet over `adb`: push raws to a folder of the tablet's storage, allow All files access from the start window, or with `appops`, and open them with File › Open… or Open Folder…, or name one in the intent's `args` extra, the app's command line (flags naming a folder are refused there):

```sh
adb install -r target/package/aarch64-linux-android/out/apertrust-*-android-arm64*.apk
adb shell mkdir -p /sdcard/DCIM/test
adb push x.NEF /sdcard/DCIM/test/
adb shell appops set org.apertrust.Apertrust MANAGE_EXTERNAL_STORAGE allow   # default to ask again
adb shell am start -S -n org.apertrust.Apertrust/.ApertrustActivity \
    --es args "'-d perf /sdcard/DCIM/test/x.NEF'"
adb logcat -s RustStdoutStderr     # the log, the banner first with a domain on
```

The inner quotes keep the extra whole through `adb shell`; `-S` stops a running app first. Apertrust Nightly's commands name `org.apertrust.Apertrust.Nightly`, its activity still `org.apertrust.Apertrust.ApertrustActivity`: `-n org.apertrust.Apertrust.Nightly/org.apertrust.Apertrust.ApertrustActivity`. A folder's path opens that folder, as on the desktop; each edit is written beside its raw.

**Opening from another app** (decision 122, step 6): the manifest has two `ACTION_VIEW` filters for `content:` and `file:` URIs, checked against the decoder's extensions by `tests/packaging.rs`:

- the raw types the Linux desktop file declares (`image/x-adobe-dng` to `image/x-sony-arw`), which Android's own table knows in part and file managers send for the extensions it knows;
- for the extensions Android has no type for, CR3, IIQ, 3FR, X3F and the rest, `application/octet-stream`, the type a file manager gives those, and `application/x-director`, Android's for `.dcr`, each only with a path ending in one of those extensions, either case, so the app is never offered for any other unknown file. `pathPattern` is matched against the URI's decoded path, so it catches a file manager's URI that carries the name, the system Files app's when browsing the tablet, and not one with an id alone.

The URI is mapped to a path in Rust (`crates/app/src/android/opened.rs`), what each app sends and what is refused:

| URI | Sent by | Mapped to |
| --- | --- | --- |
| `file:///storage/…`, `file:///sdcard/…` | `adb`, older apps | the path |
| `content://com.android.externalstorage.documents/document/primary%3A…` | the system Files app, browsing the tablet, a card or a drive | the path, as a picker's choice |
| `content://com.android.providers.media.documents/document/image%3A<id>` (`video:`, `document:`) | the Files app's Images, Videos and Documents | the MediaStore item's `_data` |
| `content://com.android.providers.downloads.documents/document/msf%3A<id>`, `raw%3A<path>` | the Files app's Downloads | the MediaStore item's `_data`, the `raw:` path |
| `content://media/external/…/<id>` | galleries | its `_data` |
| `content://com.google.android.apps.nbu.files.provider/2/<id>` | Files by Google, a photo's ⋮ › Open with | its provider's `_data` |
| any other content URI, a cloud drive's | | its provider's `_data` where it gives one, else refused |

A path is taken only under `/storage` or `/sdcard`, never in the app's own folders. With All files access the file opens as a drop of it would, replacing the window's place; a URI with no path is refused with the alert a picker's choice from another provider gets, until a design for copying it is decided; without All files access the open is dropped, a warning logged. Known gaps: a raw Android has no type for is offered only where the URI carries its name, so not from the Files app's Downloads or Files by Google, which give an id, and only where the decoded path has one or two dots and the extension is all lower or all upper case, so not `…/2024.06.01/IMG_1.CR3` or `IMG_1.Cr3`; a new intent arriving before the main window is made, as the app starts, after its GPU is set up, is lost, GameActivity keeping no intent but the first for `getIntent()` to give.

To try it, with the app installed and All files access allowed, `-W` waiting for the activity:

```sh
adb shell mkdir -p /sdcard/Download/test
adb push x.ARW y.CR3 /sdcard/Download/test/
adb shell am start -W -a android.intent.action.VIEW -t image/x-sony-arw \
    -d file:///sdcard/Download/test/x.ARW -n org.apertrust.Apertrust/.ApertrustActivity
adb shell am start -W -a android.intent.action.VIEW -t application/octet-stream \
    -d "'content://com.android.externalstorage.documents/document/primary%3ADownload%2Ftest%2Fy.CR3'" \
    -n org.apertrust.Apertrust/.ApertrustActivity
adb shell am start -W -a android.intent.action.VIEW -t image/x-sony-arw \
    -d "'content://com.google.android.apps.docs.storage/document/acc%3D1%3Bdoc%3D9'" \
    -n org.apertrust.Apertrust/.ApertrustActivity       # refused, the alert
adb logcat -s RustStdoutStderr | grep viewed             # the app started with -d control
```

**What runs there now:** Standard sizes, the Toolbar's padding the desktop's until Touch mode; the interface within the status and navigation bars and the display cutout, the window drawn edge to edge; every dialog, alert and task window drawn inside the main window, the log window modal there for now and the jobs window a card under the jobs spinner, modal to nothing; the soft keyboard's text through GameActivity, its Done and composing underline still to come; the log on logcat, tagged `RustStdoutStderr` by android-activity, the banner's command line the intent's. Without All files access nothing opens, and the start window explains it with a button opening the system's screen for it; the app reads it again as it comes back. Open… opens the system's file picker and Open Folder…, Locate… and the Export and Import tools' folder buttons its folder picker, a choice on the tablet's storage, a card or a drive mapped to its path under `/storage`, one from another provider refused with an alert; since Android 11 the folder picker cannot choose the root of the tablet's storage, Downloads, or a card's or a drive's root as a whole, though any folder inside them. Import's sources are the volumes Android reports, the tablet's own storage among them; a card's and a USB drive's are untested ([#1050](https://github.com/apertrust/apertrust/issues/1050)). Settings and recents are kept in the app's files folder and the cache in its no-backup folder ([settings.md](settings.md#user-data-folders), [cache.md](cache.md#the-folder)). Settings › Processing shows no graphics card or API rows. Leaving the app and coming back keeps the photo and its edit, drawn again with no render; a slider dragged as the app is left keeps its change, one history step; as the app leaves the screen the engine frees what it can render again, `-d memory` logging it, and an export goes on as it comes back.

## Unsigned packages

The packages are not signed with a developer's certificate yet, so each system warns the first time:

- **macOS**: the app and the disk image are signed ad hoc (`codesign --sign -`), with the hardened runtime, and not notarised, so Gatekeeper refuses a downloaded copy as from an unidentified developer, or calls it damaged. The disk image itself is refused before it opens. Removing the download's quarantine from the image, before it is opened, always works, and the app copied out of it opens too: `xattr -d com.apple.quarantine ~/Downloads/apertrust*.dmg`; for an app already copied from a quarantined image, `xattr -dr com.apple.quarantine /Applications/Apertrust*.app`. For the unidentified developer alone, opening it once and then choosing Open Anyway in System Settings › Privacy & Security also works (macOS 15 and later), as does Control-clicking the app and choosing Open (macOS 14 and earlier).
- **Windows**: SmartScreen says "Windows protected your PC" for the installer and the executables: More info › Run anyway.
- **Linux**: no package is signed; make the AppImage executable (`chmod +x`) and run it. apt and dnf install a local `.deb` or `.rpm` without a signature; zypper asks for `--allow-unsigned-rpm`.

Apertrust Nightly's are the same, under its names: `/Applications/Apertrust Nightly.app`, `apertrust-nightly-*-linux-x86_64.AppImage`.

## Installing with the script

`tools/install.sh` installs or updates Apertrust on macOS or Linux from GitHub: the latest release by default, or with `--nightly` Apertrust Nightly, its only option. No release is published yet, so without `--nightly` it finds no `SHA256SUMS`, says so and stops.

```sh
curl -q --proto '=https' --proto-redir '=https' -fsSL https://raw.githubusercontent.com/apertrust/apertrust/main/tools/install.sh | bash -s -- --nightly
curl -q --proto '=https' --proto-redir '=https' -fsSL https://raw.githubusercontent.com/apertrust/apertrust/main/tools/install.sh | bash   # the latest release
```

`-q`, first, keeps a `~/.curlrc` from changing how the script is fetched, and `--proto` and `--proto-redir` keep it, redirects included, on HTTPS, as the script's own downloads are. A pipe reports bash's status, never curl's, so a download that fails (a 404, no network) looks like a success. For a script or an unattended run, download first and run it only if that worked:

```sh
curl -q --proto '=https' --proto-redir '=https' -fsSL https://raw.githubusercontent.com/apertrust/apertrust/main/tools/install.sh -o install.sh && bash install.sh --nightly
```

- **The package** is chosen from the release's `SHA256SUMS` ([Nightly builds](#nightly-builds)), the one file named `apertrust-<version>` or `apertrust-nightly-<version>` and this system's ending, its version starting with a digit so neither channel takes the other's; it is downloaded over https alone, redirects too, by a `curl -q` that reads no `.curlrc`, so a user's configuration cannot weaken that, giving up on a server that takes 30 s to connect or sends under 1 KB/s for a minute (a large download still moving is never cut off), and checked against its line (`shasum -a 256 -c` on macOS, `sha256sum -c` on Linux). A release's `SHA256SUMS` comes from `releases/latest/download/`, GitHub's newest release that is not a pre-release, the nightly's from `releases/download/nightly/`. With no file, none of this system's, or more than one, it stops and says why.
- **The version**: the package's, `X.Y.Z+N`, or on Linux an alpha's or a beta's `X.Y.Z~a+N` or `X.Y.Z~b+N`, its `~` and `+` published as `.` in the file's name and read back as they were. Before downloading, the script reads the version installed, from the app's `Info.plist` (`CFBundleShortVersionString`+`CFBundleVersion`, or the first alone where both are the same, as a packager's `APERTRUST_VERSION` makes them) on macOS, `dpkg-query` (installed and with no error, held or not) or `rpm -q` for the `.deb` or the `.rpm`, for the tarball the record the script writes once it has unpacked it whole, `doc/<package>/installed-version` in the data directory (the tarball row below), the package's version and the binary's `--version`, counted while the binary in `~/.local/bin` still prints that `--version` (its count of commits starts at the last release tag, the package's at the first commit), none where it cannot be read, and says what it does: `Installing Apertrust Nightly 0.0.0+392`, or `Updating Apertrust Nightly 0.0.0+380 → 0.0.0+392`; with the same version installed it says so and stops, changing nothing but, on macOS, where the installed executable has no build for this Mac's chip (read with `file`, part of macOS, an Intel-only app on Apple silicon): it replaces it, saying so, and an executable it cannot read is left to the version check; and, for the tarball, the menu and file types, refreshed again. Versions are compared as they are, never ordered, so the channel's current build installs over a newer one.
- **Running**: once the version decides it installs, it refuses while the app runs, `apertrust` or `apertrust-nightly`, and checks again just before installing: on macOS a process whose executable, as `ps` gives its path, is the app's, a bundle's wherever it is; on Linux a process of that name whose executable, in `/proc`, is the app's, so another program given a folder named `apertrust` is not taken for it.
- **macOS**: the disk image for the Mac's chip, `arm64` or `x86_64` from `uname -m`, `arm64` too for a shell under Rosetta (`sysctl.proc_translated`). Its quarantine is removed, since the packages are signed ad hoc and not notarised ([Unsigned packages](#unsigned-packages)); it is mounted read-only, the app's signature verified with `codesign --verify --deep --strict`, copied into a staging folder in `/Applications` and verified again, its quarantine removed, and only then put in place. The previous app is set aside in the staging folder and removed only once the new app is confirmed in place; it is put back if anything stops the install before, and if something appears at the app's path in between, the script stops and keeps the staging folder, with the new app and the previous one. sudo is asked for only where `/Applications` is not writable.
- **Linux**, by the package manager present, each architecture in its format's own words, sudo only where not root:

  | Found | Format | Architecture | Installed with |
  | --- | --- | --- | --- |
  | `apt-get` (Debian, Ubuntu) | `.deb` | `dpkg --print-architecture`: `amd64` or `arm64` | `apt-get install -y --allow-downgrades` as `env DEBIAN_FRONTEND=noninteractive` through sudo, with dpkg's `--force-confdef` and `--force-confold`, so that no question is asked |
  | `dnf` (Fedora, RHEL 10) | `.rpm` | `rpm --eval '%{_arch}'`: `x86_64` or `aarch64` | `dnf install -y`, then `dnf downgrade -y` where a newer one stays |
  | `zypper` (openSUSE) | `.rpm` | the same | `zypper --non-interactive install --allow-unsigned-rpm --oldpackage` |
  | none of them | `.tar.gz` | `uname -m`: `x86_64` or `aarch64` (`arm64` read as `aarch64`) | unpacked as the README does it, with no sudo: `bin/` into `~/.local/bin`, `share/` into the data directory, `$XDG_DATA_HOME` where that is an absolute path, else `~/.local/share`; then `update-desktop-database` and `update-mime-database` on it where present. The menu entry runs the program by its name, as the README's own steps leave it, so it needs `~/.local/bin` on the desktop session's `PATH`, as the terminal does; the script says when `~/.local/bin` is not on the `PATH`. A symlink for `~/.local/bin` or the data directory is followed, never replaced; one for a folder below them stops it before anything is unpacked |

  It never installs the AppImage.
- **Refused**: any other system than macOS and Linux, any other architecture, each naming what it found. Windows has its installer; nothing is uninstalled.
- **Unattended**: it asks nothing. sudo alone asks for a password, where one is needed, on the terminal; everything else runs with no stdin, since under `curl | bash` stdin is the script.
- **Its output**: a banner in a box, the logo's orange square with the name and the channel, then one line a step (the system, the architecture and the format with why, the package found, the download with curl's progress bar, the checksum, the install's own steps), each marked done, failed with its reason, or a warning, and a summary: what was installed, where, its version, the one it updated, and how to open it, the command by its full path, with a warning where the one on the `PATH` is another copy, an older tarball's in `~/.local/bin` say, which it never removes. A failure goes to stderr and ends with what was changed: nothing; on macOS the previous app put back, or where it is if it could not be; for the tarball, that `~/.local` may hold part of its files; for apt, dnf or zypper, that their output says whether they changed anything. Colour and the marks ✓, ✗ and ! only on a terminal, with `NO_COLOR` unset and `TERM` not `dumb`; otherwise `[ok]`, `[fail]` and `[warn]`.

## Nightly builds

`.github/workflows/nightly-builds.yml` builds Apertrust Nightly's packages each night at 00:00 UTC, each on its own platform, and publishes them as the `nightly` pre-release on GitHub, [releases/tag/nightly](https://github.com/apertrust/apertrust/releases/tag/nightly).

- **When**: only when main has changed since the commit the `nightly` tag points at. A run by hand from the Actions tab builds the same way, and its `force` input builds and publishes an unchanged main too. One run at a time; a second waits.
- **The jobs**: `check` compares main with the tag; then five desktop builds, each `tools/package.sh --nightly` with cargo-packager 0.11.8 (and cargo-generate-rpm 0.21.1 on Linux), and Android's, `tools/package.sh --android --nightly` with cargo-ndk 4.1.2, each from a full clone so the version is computed. Each uploads its packages as an artifact, kept seven days.

| Job | Runner | Files |
| --- | --- | --- |
| `macos` | `macos-26`, its Xcode 26 and macOS 26 SDK giving the app macOS 26's window look; it still runs from macOS 11 (`MACOSX_DEPLOYMENT_TARGET`) | Both chips' disk images, Intel's cross-built with `--target x86_64-apple-darwin` |
| `windows` | `windows-2025` | The x64 installer and zip |
| `windows-arm` | `windows-11-arm` | The arm64 installer and zip, with `--target aarch64-pc-windows-msvc`; rustup, pinned and checked by its SHA-256, is installed first should the image lack it |
| `linux` | `ubuntu-24.04`, in an `ubuntu:22.04` container | The x86_64 AppImage, its `.zsync`, the `.deb`, the `.rpm` and the tarball |
| `linux-arm` | `ubuntu-24.04-arm`, in an `ubuntu:22.04` container | The aarch64 AppImage, its `.zsync`, the `.deb`, the `.rpm` and the tarball |
| `android` | `ubuntu-24.04`, with the NDK, the SDK and the JDK its image ships | Apertrust Nightly's APK, `apertrust-nightly-<version>-android-arm64.apk`, signed with its key |

- **The Linux container** is Ubuntu 22.04's image, pinned by its digest, for its glibc (above, Linux). Its first step installs what the runner's image has and the container lacks, before the checkout, which needs git for a full clone: `ca-certificates`, `curl`, `git`, `build-essential`, `file` and `zsync` from apt, and rustup, pinned and checked by its SHA-256 as on Windows on Arm. git is told the checkout, owned by the runner's user and not the container's root, is safe, so the version is computed. `APPIMAGE_EXTRACT_AND_RUN=1` runs linuxdeploy, its plugin and appimagetool without FUSE.

- **Updates of the AppImage**: each Linux job embeds the AppImage's update information, `gh-releases-zsync|apertrust|apertrust|latest-pre|apertrust-nightly-*-linux-<arch>.AppImage.zsync` (`x86_64` or `aarch64`), and publishes `<AppImage>.zsync` beside it, so AppImageUpdate fetches only the blocks that changed. It names the latest pre-release, `latest-pre` in the AppImage update-information specification, rather than the tag `nightly`: Gear Lever ignores a fixed tag and asks GitHub for the latest release, which is never a pre-release. AppImageUpdate takes `latest-pre` from `2.0.0-alpha-1-20251018` and its `continuous` build; an earlier one treats any tag holding "latest" as the latest release and finds no update, so update `appimageupdatetool` first. A release of Apertrust must therefore not be a pre-release, or nightly AppImages would look there for a file of their name and find none (#151). After packaging, the job gives the AppImage its published name, its `+`, and an alpha's or a beta's `~`, a `.`, so the `.zsync`'s URL names the published file; extracts it with `--appimage-extract`, which leaves every folder 0700, and gives the folders 0755 and every file read access for all, so a user other than its builder can run it; and packs it again with appimagetool, `-u` and the update information, which writes the `.zsync` with zsyncmake (apt's `zsync`). appimagetool and its runtime are pinned to a release, appimagetool 1.9.1 and the type2 runtime 20251108, each checked against the SHA-256 the workflow holds. An AppImage downloaded while the files were named `apertrust-nightly_<version>_<arch>.AppImage` looks for a `.zsync` of that name, which the release no longer holds, so it finds no update: download the new AppImage once, and it updates from then on. In Gear Lever, one downloaded before its update information named `latest-pre` finds none either: download it once, or set its update source by hand (GitHub, `apertrust/apertrust`, the file name `apertrust-nightly-*-linux-<arch>.AppImage`, pre-releases allowed).
- **Android's key**: the `android` job runs in the repository's `nightly` environment, which deploys from main alone, and signs with its secrets: `ANDROID_NIGHTLY_KEYSTORE_BASE64`, the keystore in base64, decoded into the runner's temporary folder readable by the job's user alone and deleted as the job ends, whatever its result, and `ANDROID_NIGHTLY_KEYSTORE_PASSWORD`, given to the build's step alone; the key's alias, `apertrust-nightly`, is in the workflow. A run from another branch takes no environment, and without both secrets, there or in a fork, the job builds nothing and succeeds with a notice saying why, so the rest is still published: an APK signed with the runner's debug key, a new one each run, could never update an install.
- **Publishing**: once every desktop build has succeeded, `publish`, the one job that may write, makes the `nightly` release again: it deletes the release with its tag, then creates it through GitHub's Releases API on the commit built, with the night's files, titled `Nightly build <date>`. Beside them, `SHA256SUMS` gives each file's SHA-256 in `sha256sum`'s format (`<hash>  <file name>`), one line per file, written in this job from the files it uploads and replaced with them each night; `sha256sum -c --ignore-missing SHA256SUMS` (`shasum -a 256 -c --ignore-missing SHA256SUMS` on a Mac) checks a download beside it: its line in the output names the file with `OK`, and a renamed download is skipped, not checked; `tools/install.sh` chooses its package from it (above). The API makes the tag, since GitHub refuses the job's own token a `git push` of a tag whose commit changes workflow files. The release is missing for the minute between. The release's notes give the commit and the date, say that nightlies are untested development builds, and point to the README's [Installation](../README.md#installation) for installing and opening them unsigned; with an APK, they also say it is experimental, for tablets with Android 11 or later, and sideloaded. It is a pre-release, never the latest release. A file's version `+`, and an alpha's or a beta's `~`, is published as `.` (`apertrust-nightly-0.0.0.615-windows-x64-setup.exe`, `apertrust-nightly-0.1.0.a.615-linux-amd64.deb`), as GitHub would otherwise rename it.
- **On failure**: when a desktop build fails, nothing is published and the last nightly stays. When Android's fails, the rest is published without the APK (decision 122: an Android bug holds back no release): the `android` job, `continue-on-error`, shows as failed in the run, with its error in the run's summary, while the run itself passes. A run from another branch builds but never publishes.
- **What is not there**: tests, which CI runs on every push to main, signing of the desktop packages (above), and an APT or RPM repository: the `.deb` and the `.rpm` update when a newer one is installed by hand.

## Release notes

`RELEASE_NOTES.md`, at the repository's root, holds the notes of the release in development, filled as its pull requests merge, as darktable's are. At the release it becomes the release's description on GitHub and, planned, its page on apertrust.org.

- **A line per pull request** a person notices: one line, or two short sentences, for photographers, in the interface's words, ending with its pull request, `(#1234)`. CI, refactors and fixes of something no release had get none, so the first release has no Fixed.
- **Added after the merges, in batches:** a pull request of its own adds the lines of those merged since the last, "Add the latest merges to the release notes", so open pull requests never conflict over the file.
- **Sections by area**, each taking the pull requests its label gives: Highlights, Before you update, New tools (`port`), Editing (`scope: tools`), Viewer and interface (`scope: ui`), Library and import (`scope: library`), Export (`scope: export`), Speed and memory (`performance`, `scope: engine`), Cameras (`scope: raw`), Command line (`scope: cli`), Fixed (`bugfix`, `bug`), Known issues, Translations (`translation`), For packagers (`scope: packaging`), Installing, Thanks and Every change. A comment in each says what goes in it.
- **Before you update** is always filled, straight after the highlights: whether edits open and render as before, both ways, the first release saying instead whether Apertrust Nightly's edits open in it; each change to how a photo renders, from the pull requests labelled `baseline change`; what is removed or will be; and systems dropped or to be dropped. Known issues is always filled too, "None known." where there are none.
- **Every change** is one link, never a list: the milestone's merged pull requests for the first release, the comparison with the release before for each later one.
- **No changelog file:** each release's notes stay on its GitHub release and, planned, on apertrust.org, and git's history keeps the file's earlier versions.

### At the release

1. **Check every pull request has its line:** first give the milestone to any merged pull request without one, `gh pr list --state merged --search "no:milestone" --limit 1000`, so neither the check nor Every change misses it; then list the milestone's merged pull requests with their labels, `gh pr list --state merged --search "milestone:0.1" --limit 1000 --json number,title,labels`, and look at each whose number is not in the file, a label or none: its line is added, or it is left out where a person sees nothing of it.
2. **Fill** the opening, Highlights, Before you update, Cameras' rawler version, Known issues, Installing and Thanks; delete the other sections left empty and every comment.
3. **Publish** the file's text as the release's description, with a screenshot for each highlight; planned, the same on apertrust.org.
4. **Blank it** for the next release, in the first commit of its cycle: the sections and their comments again, under the next version's heading.

## Android, planned

What the later steps of decision 122 make of the APKs above (Android, experimental). Android is experimental, and its packages say so. cargo-packager has no Android target, so Android is the one platform it does not package.

- **The project:** a Gradle project in `packaging/android/`, packaged by the Android Gradle Plugin. cargo-ndk builds the app as `libapertrust.so` for `arm64-v8a` into its `jniLibs`, linked for 16 KB pages. `tools/package.sh --android` runs both, from any desktop platform with the Android SDK and NDK. Gradle runs on the machine that packages and ships nothing of its own.
- **What it holds:**
  - the app's library, and no CLI;
  - GameActivity's AndroidX library, `games-activity`, and the one Java class of Apertrust's own, `ApertrustActivity`, which starts an intent Rust built and forwards a picker's result and a new intent to Rust (the maintainer's exception to decision 5).
- **The manifest:**
  - the app id `org.apertrust.Apertrust`, or `org.apertrust.Apertrust.Nightly` for Apertrust Nightly, which installs beside it;
  - API level 30 at least, Vulkan 1.1 required;
  - large screens alone (`supports-screens`), which filters only a store's listing: a sideloaded APK still installs on a phone, and the app itself refuses a phone or a device with under 8 GB of memory at start;
  - `launchMode="singleTask"` and All files access (`MANAGE_EXTERNAL_STORAGE`);
  - backup and device transfer off, as the debug APK has them (above);
- **Publishing:** the release APK goes on GitHub's releases alone, named experimental there, once releases are published (Signing and notarisation, CI); Apertrust Nightly's is already in the nightly pre-release (Nightly builds). F-Droid is not planned. Google Play is decided once the app is in use: it allows All files access only for the uses it lists, so it would need the Storage Access Framework backend.

## Signing and notarisation, planned

- **macOS**: a Developer ID Application certificate (the Apple Developer Program) for `macos.signingIdentity`, and notarisation through `notarytool`, which cargo-packager runs once the certificate and an App Store Connect API key are given as `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_API_ISSUER`, `APPLE_API_KEY` and `APPLE_API_KEY_PATH`; the ticket is then stapled to the disk image.
- **Windows**: a code-signing certificate (an organisation's, or a cloud signing service's) for the installer and both executables, through `windows.certificateThumbprint` or `windows.signCommand`. An MSIX package for the Microsoft Store is planned beside the installer.
- **Linux**: Flatpak, through Flathub, with its runtime giving the platform's libraries; the desktop file, the metadata and the icons here are already named after the app id it needs. Beside it, the Snap's publishing (decision 144): the one name `apertrust`, registered in the Snap Store, nightlies published to `edge` and releases to `stable` from CI with a store token, and the store listing at the first release; the store signs each snap, so it needs no certificate of Apertrust's.
- **CI**: a release workflow for version tags, building every package on its own platform as the nightly builds do and publishing `SHA256SUMS` beside them the same way, for `tools/install.sh`, comes next.

## Known gaps

- **Android** (above): Touch mode (step 5) is still to build. Apertrust Nightly's signed APK installed beside the debug APK on the reference tablet and started; the release APK is untried there. The lifecycle (step 4) ran on the reference tablet, the TB710FU: leaving the app and coming back kept the photo and its edit with no render; a slider dragged as the app was left saved its change as one history step; leaving the screen freed 641 MiB of GPU memory, editing on return building it again; an export started just before Home finished in the background. A touch Android cancels while the app is on screen, a back swipe starting on a button among them, and freeing memory while zoomed past Fit are tested off the device and untried on the tablet. Import's sources are Android's volumes, untested on a card or a USB drive ([#1050](https://github.com/apertrust/apertrust/issues/1050)), but the card watch still reads the Linux mounts the process sees, unreadable ones logged as warnings every few seconds. The log window's Save to file… answers as a cancel. The soft keyboard covers the bottom of the window rather than the window giving way to it.

- **Windows is untested**: the installer, the Open With entries, the edit's type and icon, the uninstaller and the terminal attach wait for the first build on Windows.
- **The edit's badge on macOS** is untried in Finder: the icon set's `Contents.json` is written by hand, and the script checks that the compiled `Assets.car` holds `EditBadge`, but how Finder draws the page, the mark and APXMP waits for a hand check on a signed bundle.
- **The dark icon**: an `.icns` holds one appearance; macOS's dark and tinted icons need an asset catalog.
- **RHEL 9**, and any system with a glibc older than 2.35, installs neither the `.deb` nor the `.rpm` (above, Linux); the tarball's and the AppImage's binaries fail to start there too.
- **The `.rpm`'s folders**: cargo-generate-rpm 0.21.1 cannot make a package own a folder (its `dir` assets fail), so removing the package leaves `/usr/share/doc/apertrust` and its `licences` empty on Fedora, RHEL and openSUSE Leap.
- **Older Linux systems**: the desktop file relies on shared-mime-info for 24 of the formats, and an older release may lack some of the newer ones (CR3, NRW, IIQ among them); such files then do not offer Apertrust until it is updated.
