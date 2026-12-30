<!-- markdownlint-disable MD033: HTML centres the logo and the badges, and swaps the logo for dark mode on GitHub -->
<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="crates/app/assets/icons/svg/apertrust-logo-dark.svg">
    <img src="crates/app/assets/icons/svg/apertrust-logo.svg" alt="Apertrust" width="440">
  </picture>
</h1>
<p align="center">
  <a href="https://github.com/apertrust/apertrust/actions/workflows/ci.yml"><img src="https://github.com/apertrust/apertrust/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="https://github.com/apertrust/apertrust/actions/workflows/codeql.yml"><img src="https://github.com/apertrust/apertrust/actions/workflows/codeql.yml/badge.svg?branch=main" alt="CodeQL"></a>
  <a href="https://sonarcloud.io/summary/new_code?id=apertrust_apertrust"><img src="https://sonarcloud.io/api/project_badges/measure?project=apertrust_apertrust&amp;metric=alert_status" alt="SonarQube Cloud quality gate"></a>
  <a href="CONTRIBUTING.md"><img src="https://img.shields.io/badge/DCO-signed--off-green" alt="DCO: every commit signed off"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/apertrust/apertrust" alt="Licence: GPL-3.0"></a>
  <a href="https://github.com/apertrust/apertrust/releases/tag/nightly"><img src="https://img.shields.io/github/release-date-pre/apertrust/apertrust?label=nightly" alt="Nightly build"></a>
  <a href="#requirements"><img src="https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-blue" alt="Platforms: macOS, Windows, Linux"></a>
  <a href="rust-toolchain.toml"><img src="https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2Fapertrust%2Fapertrust%2Fmain%2Frust-toolchain.toml&amp;query=%24.toolchain.channel&amp;label=rust&amp;color=orange" alt="Rust version"></a>
</p>
<!-- markdownlint-enable MD033 -->

> ⚠️ **Early alpha.** Apertrust began as an experiment, to see how far AI coding agents could go in rewriting an application as complex as an open-source raw editor, and it is quickly growing into something worth trying. Expect rough edges and changes between builds, and keep copies of your photos and edits.

**A free raw photo editor that shows its work**

Every tool says what it is for, and every edit says what it changed. The picture you see is the picture you export once you let go of a slider, the same on every computer and after every update, and its quality is measured rather than claimed. When Apertrust helps, it sets ordinary sliders and tells you why. It starts simple, with a good picture on opening and a few clear tools, and the full depth of each tool is there, one level down, when you want it.

It runs on your own computer, on macOS, Windows and Linux: no account, no cloud, no telemetry. The original file is never touched; your edit is a readable file beside it, with its whole history.

![Apertrust with a sunset over a canyon in the Viewer, the Browser's thumbnails on the left, and the Tools panel's Adjust tab on the right: Scopes' histogram above White Balance, Colour Calibration, Exposure, Dynamic Range, Tones and Tone Equalizer](docs/images/window.webp)

## Principles

1. **Show the work.** Every tool says what it does and when to use it, in plain words, with the technical facts underneath. Every change appears in the history, saying what it changed.
2. **Proven, not claimed.** Image quality is measured against a reference on every change, never judged by eye. An edit looks the same on every computer and after every update; a deliberate change to how photos render is a reviewed, recorded decision.
3. **Every control keeps its promise.** What each control changes, what it leaves alone and what its default does are written down and tested. A tool that is off leaves the photo untouched.
4. **Grow, never strip.** A good picture and a few clear tools first; depth inside the same tool, never removed to make things simpler. One clear way to do each thing.
5. **Help sets sliders, and you decide.** Auto, matching a photo, keeping a series consistent or an instruction in words all end as ordinary slider values in the history, with a note saying why, one undo away. Sliders you set yourself stay as you set them.
6. **Your work is yours.** Edits live beside the photo, saved as you go. Everything runs on your machine; AI runs locally, and the editor is complete without it.
7. **The project shows its work too.** Every change to the code is checked against references and tested invariants, every decision is recorded with its reasons, and AI assistance in development is disclosed, with a person accountable for every line.

When they conflict: picture quality wins over convenience, predictable over clever, and your own choice over automation.

## Built on darktable

Apertrust's processing starts from [darktable](https://www.darktable.org/)'s colour science and tools, ported to the GPU and checked against darktable's own renders until they match, with darktable's copyright and provenance kept in every ported file. Once that migration is complete, at the end of Phase 3, Apertrust's own renders become its reference and it evolves its own way. Nothing of darktable is loaded or linked.

## Status

Early development, in Phase 2: the desktop app. [docs/roadmap.md](docs/roadmap.md) has the details, phase by phase.

- **The engine** renders raw files through the eight processing steps every photo needs, and matches darktable's render at a mean ΔE2000 of about 0.001 on 27 of the 29 comparable raw.pixls.us samples. Two lossy Sony formats wait for a decoder fix.
- **The desktop app** opens and edits one photo with the tools migrated from darktable, saves the edit after each change, shows the scopes and opens a folder. It exports the open photo through the Export tool of the Photos tab.
- **The command line** edits, exports JPEG and PNG at darktable's sizes with file names from darktable's variables, and lists a folder.
- **Platforms:** macOS (Metal), Windows (Direct3D 12) and Linux (Vulkan) pass CI, with software GPUs where there is no hardware one.

## Requirements

| | Systems | Graphics |
| --- | --- | --- |
| macOS | 11 or later, on Apple silicon or Intel | Metal |
| Windows | 64-bit, on x64 or Arm | Direct3D 12, or Vulkan |
| Linux | x86_64 or aarch64, with glibc 2.35 or later for the packages: Ubuntu 22.04, Debian 12, Fedora, openSUSE and RHEL 10, and later | Vulkan |

- **A GPU** does the processing, with 2 GB of its memory for photos by default (Settings › Processing). Without a hardware GPU, Apertrust runs on a software one, lavapipe on Linux or WARP on Windows, which works but is much slower.
- **Building from source** needs Rust, which rustup installs at the version `rust-toolchain.toml` names ([Building](#building)).

## Installation

Releases and the nightly builds, Apertrust Nightly, are on the [Releases page](https://github.com/apertrust/apertrust/releases). Nightlies are untested development builds. Neither is signed with a developer's certificate yet, so each system warns the first time you open it.

On a Mac or a Linux computer, one command downloads Apertrust Nightly's package for it, checks it and installs or updates it, the steps below done for you; without `--nightly` it installs the latest release, once one is published:

```sh
curl -fsSL https://raw.githubusercontent.com/apertrust/apertrust/main/tools/install.sh | bash -s -- --nightly
```

In a script, download it first (`curl -fsSLO …/install.sh && bash install.sh --nightly`), so a failed download stops it; [docs/packaging.md](docs/packaging.md#installing-with-the-script) has the details.

To install a package yourself, the commands below assume the download is in `~/Downloads`; use its own folder where it went elsewhere:

- **macOS** refuses the disk image as from an unidentified developer, or says it "is damaged and can't be opened".
  - Before opening the disk image, remove its quarantine, then drag Apertrust into Applications:

    ```sh
    xattr -d com.apple.quarantine ~/Downloads/apertrust*.dmg
    ```

  - If the app still won't open, remove the app's quarantine too:

    ```sh
    xattr -dr com.apple.quarantine /Applications/Apertrust*.app
    ```

  - Without Terminal: open it once, then choose Open Anyway in System Settings › Privacy & Security (on macOS 14 and earlier, Control-click it and choose Open).
  - **Updates:** once installed, the app updates itself. Check for Updates…, or the Toolbar's Update button, offers Update and Restart, which downloads the new version, puts it in place of the app and opens it. An app run from the disk image, or one another user installed, offers the download page instead.
- **Windows** shows SmartScreen's "Windows protected your PC".
  - **The installer:** choose More info, then Run anyway.
  - **The portable zip:** unblock it before extracting, or each program in it warns again: right-click › Properties › Unblock.
  - **Smart App Control,** where Windows 11 has it on, blocks unsigned apps with no Run anyway.
  - **Updates:** once installed with the installer, the app updates itself. Check for Updates…, or the Toolbar's Update button, offers Update and Restart, which downloads the new installer, quits, runs it and opens the app again. An install for all users, which needs an administrator, offers the download page instead, as the portable zip does.
- **Linux** has no warning to pass.
  - **The .deb,** on Debian, Ubuntu and their derivatives: `sudo apt install ~/Downloads/apertrust*-linux-amd64.deb` (`-linux-arm64.deb` on Arm).
  - **The .rpm,** on Fedora, RHEL 10 and openSUSE: `sudo dnf install ~/Downloads/apertrust*-linux-x86_64.rpm`, or `sudo zypper install --allow-unsigned-rpm ~/Downloads/apertrust*-linux-x86_64.rpm` (`-linux-aarch64.rpm` on Arm).
  - **The AppImage:** make it executable and run it. If it names FUSE as it fails, install `libfuse2` (`libfuse2t64` on Ubuntu 24.04). Apertrust Nightly's AppImage updates with [AppImageUpdate](https://github.com/AppImageCommunity/AppImageUpdate).

    ```sh
    chmod +x ~/Downloads/apertrust*-linux-*.AppImage
    ```

  - **The tarball** installs into `~/.local`, with a menu entry and Open With for raw files:

    ```sh
    mkdir -p ~/.local
    tar -xzf ~/Downloads/apertrust*-linux-*.tar.gz -C ~/.local --strip-components=1
    update-desktop-database ~/.local/share/applications
    update-mime-database ~/.local/share/mime
    ```

## Agents

An MCP client, such as an AI assistant on your computer, can edit a photo with Apertrust through `apertrust-mcp`, which every desktop package installs beside the app. The assistant reads the tools, opens a raw, renders it and, with `--access edit`, edits it through the same tools you use, each request one line in the photo's history, saved beside the raw.

It runs a session of its own with `--headless`, holding its user data folder while the client keeps it running, so Apertrust cannot start on that folder meanwhile. Give it a folder of its own with `--user-data-dir`: its edits still go in the `.apxmp` beside each raw, where Apertrust finds them. A client's configuration on Linux, where the `.deb`, the `.rpm` and the tarball put `apertrust-mcp` on the `PATH`:

```json
{
  "mcpServers": {
    "apertrust": {
      "command": "apertrust-mcp",
      "args": ["--headless", "--access", "edit", "--user-data-dir", "~/.apertrust-mcp"]
    }
  }
}
```

From the snap the command is `apertrust.apertrust-mcp`, with a folder the snap may write, `~/snap/apertrust/common/mcp`. On macOS the command is `/Applications/Apertrust.app/Contents/MacOS/apertrust-mcp`, and on Windows `%LOCALAPPDATA%\Programs\Apertrust\apertrust-mcp.exe` written out in full.

Without `--access edit` it only reads. Joining the Apertrust window you have open, so you see the edits live, is planned ([docs/session-protocol.md](docs/session-protocol.md#agents)).

## How it works

- **Engine:** a GPU pipeline, on Vulkan, Metal or Direct3D 12, that uploads the raw once and keeps every intermediate image on the GPU. Without a hardware GPU it runs on a software one, more slowly.
- **Processing:** darktable's algorithms, migrated one by one to GPU kernels. During the migration each is checked against darktable's own output by ΔE2000 before it is accepted; after it, against Apertrust's own renders.
- **Gradients:** every kernel is differentiable, so Apertrust can work out which slider values reach a goal, rather than guessing.

## Dependencies

Apertrust is built on Rust libraries, and adds a C or C++ library only where no Rust one exists. Every licence is compatible with GPLv3, which `cargo deny check` checks on every change. The main ones:

| Library | For |
| --- | --- |
| [wgpu](https://wgpu.rs/) | The GPU: Vulkan, Metal and Direct3D 12 |
| [Slang](https://shader-slang.org/) | Writing the kernels, compiled to WGSL; a build tool, not shipped |
| [rawler](https://github.com/dnglab/dnglab) | Decoding raws, in Rust |
| [moxcms](https://github.com/awxkee/moxcms) | Colour management (ICC profiles), validated against lcms2 |
| [egui](https://github.com/emilk/egui) | The interface |

Everything shipped, with its licence, is listed in [CREDITS.md](CREDITS.md); [docs/dependencies.md](docs/dependencies.md) says how each is chosen and why these.

## Building

You need Rust (rustup installs the version in `rust-toolchain.toml`) and a GPU, or a software Vulkan or Direct3D adapter.

```sh
cargo build --release --workspace
cargo test --workspace
cargo run --release -p apertrust-cli -- info photo.ARW                          # the raw's metadata
cargo run --release -p apertrust-cli -- edit photo.ARW --set exposure.exposure=0.5   # save an edit beside the raw
cargo run --release -p apertrust-cli -- export photo.ARW -o photo.jpg            # render to an sRGB JPEG (or .png), from the saved edit
cargo run --release -p apertrust -- photo.ARW                                    # the desktop app
```

- **Diagnostics:** add `-d perf`, or `-d all`, for timings and other diagnostics.
- **Kernels:** the generated WGSL is committed, so building needs no Slang compiler. `tools/build-kernels.sh` regenerates it after a kernel changes.
- **Checks:** [CONTRIBUTING.md](CONTRIBUTING.md#checks) lists the checks a change must pass. [pre-commit](https://pre-commit.com) runs all but the tests: install it with `pipx install pre-commit` (or `uv tool install pre-commit`, or `brew install pre-commit`), then run `pre-commit run --all-files` for the quick checks and `pre-commit run --hook-stage manual --all-files` for every check, clippy and the API docs too. The tests run with `cargo test --workspace`.
- **API docs:** `tools/build-api-docs.sh --open` builds the API docs from the code into `target/doc`.

## Contributing

Apertrust is in early development, and contributions are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) has the details; in short:

- **Open an issue first** for a feature, a darktable port or any large change, so the scope is agreed before the code. A small fix needs none.
- **One small change per pull request,** linked to its issue, with the checks passing.
- **Sign off every commit** (`git commit -s`), certifying the [Developer Certificate of Origin](https://developercertificate.org/).
- **AI-assisted work is welcome** under the same rules, with you accountable for every line ([AI_POLICY.md](AI_POLICY.md)).

## Documentation

- [docs/principles.md](docs/principles.md): what Apertrust is and how it should feel to use.
- [docs/roadmap.md](docs/roadmap.md): what is built and what comes next, phase by phase.
- [docs/architecture.md](docs/architecture.md): the design in overview, linking each area's document.
- [docs/decisions/](docs/decisions/README.md): every decision behind it.
- [docs/engine.md](docs/engine.md): the processing pipeline.
- [docs/tools/README.md](docs/tools/README.md): the editing tools, one per darktable module, which are built, and the rules they follow.
- [CONTRIBUTING.md](CONTRIBUTING.md): how to contribute, and the checks a change must pass.
- [AI_POLICY.md](AI_POLICY.md): how AI-assisted contributions are treated.
- [SECURITY.md](SECURITY.md): how to report a vulnerability privately.
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md): the Contributor Covenant, which everyone taking part follows.
- [GOVERNANCE.md](GOVERNANCE.md): who decides, and how roles may grow.
- [docs/dependencies.md](docs/dependencies.md): how a dependency is chosen and tracked.

## Licence

GPL-3.0-or-later; see [LICENSE](LICENSE). Apertrust ports code from darktable, which is also GPL. The bundled IBM Plex Sans and IBM Plex Mono fonts are under the SIL Open Font License 1.1. The logo's letters are set in Fraunces, also under the SIL Open Font License, and outlined, so the font itself is not shipped.
