# 0144. A Snap on Linux beside Flatpak

## Context

Linux's packages are an AppImage, a `.deb`, an `.rpm` and a tarball, with Flatpak planned through Flathub ([0068](0068-packages-built-by-cargo-packager.md)). Ubuntu's App Center lists only snaps, so an Ubuntu user finds none of these there, and the Snap Store gives install statistics, which no other Linux channel does. A snap must hold the same app as the other packages, run its GPU code on the system's drivers, and keep the single-instance hand-off ([0089](0089-one-instance-and-one-window-per-user-data-folder.md)) and the user data folder ([0043](0043-settings-and-apertrusts-folders.md)) working under strict confinement.

## Decision

**Apertrust gets a Snap on Linux beside the planned Flatpak, never instead of it.**

- **The recipe** is `packaging/linux/snap/snapcraft.yaml`, in this repository, with no separate repository. `tools/package.sh --snap` builds it from the tarball the script already makes, through snapcraft's `dump` plugin, so the snap holds the same files as the other Linux packages, for x86_64 and aarch64 as the tarball. Its file is named as [0068](0068-packages-built-by-cargo-packager.md)'s rule names the others, `apertrust-<version>-linux-amd64.snap` and `-linux-arm64.snap` in the store's words, its version the `.deb`'s.
- **Confinement:** strict, base `core24`. The GPU and Vulkan come from the `gpu-2404` interface (its wrapper in the app's `command-chain`), beside the `opengl`, `wayland`, `x11`, `desktop`, `home`, `removable-media` and `network` plugs. The binaries are the ones built on Ubuntu 22.04 (glibc 2.35), which run on core24's glibc 2.39; nothing is compiled for the snap.
- **One name, its channels the stages:** the snap is `apertrust`, its apps `apertrust` and `apertrust.apertrust-cli` on every channel. Nightlies go to `edge`, Apertrust Nightly's build of grade `devel`, carrying its binaries, desktop id, icons and settings folder as its other packages do; alphas and betas to `beta`; releases to `stable`. A person moves between them with `snap refresh apertrust --edge` or `--stable`. The store's icon is Apertrust's on every channel.
- **The hand-off's socket:** strict confinement lets a snap bind only abstract names under its own prefix, so inside a snap (where `SNAP_INSTANCE_NAME` is set) the abstract socket of [0089](0089-one-instance-and-one-window-per-user-data-folder.md) is `snap.<SNAP_INSTANCE_NAME>.apertrust-<uid>-<hash>`. Everything else about the hand-off is unchanged.
- **The folders:** the last link of each app's command chain sets `XDG_CONFIG_HOME` and `XDG_CACHE_HOME` under `$SNAP_USER_COMMON`, after the `gnome` extension's launcher has pointed the first at the per-revision `$HOME`, so the platform's user data folder and cache folder land there and are not copied at every refresh, as the per-revision `$HOME` (`$SNAP_USER_DATA`) would be. They remain the platform's default folders, so the window's title names no folder and the cache stays apart from the user data ([0043](0043-settings-and-apertrusts-folders.md), [0076](0076-the-cache-kinds-limits-and-control.md)). A snap's settings, recents and cache are therefore separate from the `.deb`'s or the AppImage's.
- **The home folder:** in a strict snap `$HOME` is `$SNAP_USER_DATA`, and snapd gives the real home as `SNAP_REAL_HOME`; the code reads the home through one function, `apertrust_base::fs::home_dir`, which returns `SNAP_REAL_HOME` where set and not empty and the platform's home otherwise, so Import's and Export's Home, the folders' `~` and the machine id (which a refresh would otherwise change) are the person's. The `gnome` extension's launcher writes `user-dirs.dirs` and `user-dirs.locale`, with the real home in them, into `$SNAP_USER_DATA/.config`, and the last link of the command chain copies them to the new `XDG_CONFIG_HOME` at each launch, so Pictures, Desktop and Downloads are found.
- **Nightlies on `edge`:** the nightly builds' `snap` and `snap-arm` jobs pack the snap from the Linux job's tarball with `tools/package.sh --snap-from`, whose name gives the version, architecture and identity, snapcraft building on the runner (`SNAPCRAFT_BUILD_ENVIRONMENT=host`, an Ubuntu 24.04 like `core24`), and release it with `snapcraft upload --release=edge`. The token, `SNAPCRAFT_STORE_CREDENTIALS` in the `nightly` environment, which deploys from main alone, is limited to `apertrust` and `edge`; without it the snap is packed and attached to the nightly release, not uploaded. A failed snap job holds back no release ([packaging.md](../packaging.md#nightly-builds)).
- **Planned, not built:** releases to `stable` from CI with a store token of their own, and the store listing at the first release. The assistants' channel in a snap ([0108](0108-agents-through-apertrust-mcp-joining-the-apps-session.md)) is decided with that feature.

## Options considered

- **Flatpak alone:** reaches most distributions through Flathub, but not Ubuntu's App Center, and gives no install counts.
- **Two names, `apertrust` and `apertrust-nightly`,** as the other packages install Apertrust Nightly beside Apertrust: a second name to register and a second store page, its install counts split, where the store's channels are the way snaps carry a release's stages. Both side by side stay the AppImage's and the `.deb`'s.
- **A Snap instead of Flatpak:** Flathub is where Fedora's, openSUSE's and most other desktops' users look; the Snap Store is Ubuntu's.
- **The recipe in a repository of its own,** built by Launchpad's snap builders: a second place describing the app, drifting from `packaging/`.
- **snapcraft building from source** (its Rust plugin): binaries other than the other packages', linked against core24's glibc, and a second build to keep working.
- **Classic confinement:** needs the store's manual approval, which an image editor does not qualify for, and gives up the sandbox.
- **Base `core22`:** an older base, and `gpu-2404` and its Mesa are core24's.
- **`APERTRUST_USER_DATA_DIR` and `APERTRUST_CACHE_DIR` in the snap's environment:** the folder would count as given, so the title would end with its name and the cache would follow [0043](0043-settings-and-apertrusts-folders.md)'s rules for a given folder.
- **The folders in the per-revision `$HOME`:** snapd copies `$SNAP_USER_DATA` at every refresh, a thumbnail cache of gigabytes included.

## Consequences

- `packaging/linux/snap/snapcraft.yaml` and `tools/package.sh --snap`, which needs snapcraft on the machine that packages, as cargo-packager and cargo-generate-rpm are ([0068](0068-packages-built-by-cargo-packager.md)). snapcraft runs only there, and Mesa's drivers come from the `mesa-2404` snap through `gpu-2404`, loaded at run time and never shipped in Apertrust's snap, so [0005](0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md) does not reach either.
- The app's `instance` module names its abstract socket with the snap's prefix when `SNAP_INSTANCE_NAME` is set, tested as a pure function of the environment.
- snapd exports only a snap's desktop file and its icon, so a raw opens from the file manager through the desktop file's MIME types, which the system's own MIME database defines, but the edit's type, `application/x-apertrust-edit`, is not registered from a snap.
- `removable-media` is not connected automatically until the store grants it; until then a card under `/media` is reached after `snap connect apertrust:removable-media`.
- [packaging.md](../packaging.md) describes the built snap; [roadmap.md](../roadmap.md) holds what is left of its publishing.
