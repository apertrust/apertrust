# Dependencies

## In short

This document says how a dependency is chosen and tracked, which libraries Apertrust builds on and why, and under what licence. Decision 5 rules every choice: no C or C++ library is compiled into Apertrust or shipped with it unless no Rust option exists, and the maintainer grants an exception. Every licence must be compatible with GPLv3.

### The rules a change keeps

- **Rust first** (decision 5). Libraries the platform provides, loaded at run time, are outside the rule; [standards/licences.md](../standards/licences.md#rust-not-c-or-c) lists them. The maintainer's exceptions are ONNX Runtime, loaded at run time (decision 60), ring, compiled in for downloads (decision 129), and GameActivity's glue on Android, compiled in (decision 122) ([Choosing one](#choosing-one)).
- **A compatible licence.** `cargo deny check` checks every licence against `deny.toml`; run it before you add a dependency.
- **Maintained, and real.** Prefer a crate with a history of releases and an active maintainer, and check that the crate exists on crates.io under that exact name, since AI tools sometimes suggest crates that do not exist.
- **Explained.** Say in the pull request why the dependency is needed and which others you considered.
- **One version.** Shared versions live in the root `Cargo.toml`, under `[workspace.dependencies]`.
- **Run `tools/credits.sh` after a dependency changes.** It writes `CREDITS.md` and `licences/components.md`; CI runs `tools/credits.sh --check` and fails when either is out of date or a component has no text ([Tracking them](#tracking-them)).
- **A crate that publishes no licence file with its notice** has the notice committed in `licences/notices/`, named by `licences/notices.toml`.
- **Every source file starts with the GPLv3 header,** and a file that ports darktable code keeps darktable's copyright line ([standards/licences.md](../standards/licences.md#the-licence-header)).
- **Build tools are never compiled into Apertrust or shipped,** though their licences are still GPLv3-compatible.

### What each area uses

| Area | Dependency | Detail |
| --- | --- | --- |
| Raw decoding | rawler (LGPL-2.1, pure Rust), pinned by a corpus test on 40 samples (decision 23) | [Raw decoding: rawler](#raw-decoding-rawler) |
| Lens correction | lensfun's database, shipped as files beside the program, and its models, ported to Rust over quick-xml and run in a Slang kernel; the database's reader, its read from the package, checked by hash, its lookup, its interpolation and modifier with their maps on the CPU, and its render on the GPU in correct and distort mode built, the tool's rows planned (decisions 5 and 165) | [Lens correction](#lens-correction-lensfuns-database-and-models) |
| Colour management | moxcms behind a small interface in `apertrust-color`, to be validated against lcms2 in CI, never shipped | [Colour management](#colour-management-moxcms-validated-against-lcms2) |
| Metadata | XMP by `apertrust-library`'s `xmp` module on quick-xml; EXIF by rawler (decision 50) | [Metadata](#metadata-xmp-by-apertrusts-own-layer-exif-by-rawler) |
| Images other than raws | A Rust decoder per format in `apertrust-raw`, by tier; planned (decision 111) | [Images other than raws, planned](#images-other-than-raws-planned) |
| Volumes and free space | `sysinfo` 0.40.4 (decision 85) | [sysinfo](#the-volumes-and-their-free-space-sysinfo) |
| System clipboard | arboard and smithay-clipboard, through eframe | [Clipboard](#the-system-clipboard-arboard-and-smithay-clipboard) |
| GNOME's window frame | sctk-adwaita, through winit (decision 39) | [Frame](#the-window-frame-on-gnome-sctk-adwaita) |
| The window's shadow on Wayland | rustix (decision 39) | [Shadow](#the-main-windows-shadow-on-wayland-rustix) |
| The X11 screen's profile | x11rb and zbus (decision 26) | [Profile](#the-x11-screens-profile-x11rb-and-zbus) |
| The GPU's memory budget | ash, objc2-metal and libc (decision 117) | [Budget](#the-gpus-memory-budget-ash-objc2-metal-and-libc) |
| Android's platform calls | jni (decision 122) | [jni](#androids-platform-calls-jni) |
| Downloads | ureq, rustls with ring, webpki-roots, sha2 and zip (decision 129) | [Downloads](#downloads-ureq-rustls-with-ring-and-webpki-roots) |
| Updates | minisign-verify, the version list's signature checked (decision 149) | [Updates](#updates-minisign-verify) |
| The session protocol's wire | serde and serde_json (decision 108) | [serde](#the-session-protocol-on-the-wire-serde-and-serde_json) |

### The tools beside the build

cargo-packager builds every package, cargo-generate-rpm the `.rpm`, and cargo-about the components' licences. `ds_store` and `mac_alias` write the disk image's layout, winresource the Windows resource script, and resvg and png the icon files (decision 68; [packaging.md](packaging.md)).

### Where it is held

- **`deny.toml`:** the licences allowed and the sources refused, such as git dependencies; webpki-roots' CDLA-Permissive-2.0 is allowed with the downloader's code (decision 129).
- **`about.toml`** and `tools/licences.hbs`: cargo-about's configuration and template, run offline by `tools/credits.sh`; `tools/credits-notices.py` adds the committed notices.
- **`.github/dependabot.yml`:** weekly updates to the crates and the GitHub Actions, with egui's crates (`egui*` and `eframe`), wgpu's and naga in one pull request.
- **The root `Cargo.toml`:** `[workspace.dependencies]` and `[workspace.metadata.crate-deps]`, whose rules `tools/check-crate-deps.py` checks.
- **Read first:** [standards/licences.md](../standards/licences.md) before adding a dependency, a font or an icon.

### Built and planned

- **Built:** every library above, except the ones marked planned.
- **Planned:** the decoders for images other than raws, tier by tier (decision 111); the colour-management validation gate in CI; XMP's typed handling of the standard schemas and embedding in exports.
- **Open:** the HEIF and HEIC decoder, chosen after a spike (decision 111).

### Checking a change

- `cargo deny check` for the licences and sources.
- `tools/credits.sh --check` for `CREDITS.md` and `licences/components.md`.
- `tools/check-crate-deps.py` for the crate dependency layers.

## Details

### Choosing one

- **Rust first.** No C or C++ library is compiled into Apertrust or shipped with it unless no Rust option exists (architecture decision 5). Libraries the platform provides, loaded at run time, are outside the rule; [standards/licences.md](../standards/licences.md#rust-not-c-or-c) lists them. The maintainer's exceptions:
  - ONNX Runtime, loaded at run time (decision 60);
  - ring, rustls's cryptography provider for downloads, compiled in (decision 129, [Downloads](#downloads-ureq-rustls-with-ring-and-webpki-roots));
  - and GameActivity's glue on Android, compiled in, with AndroidX's `games-activity` and one Java class of Apertrust's own (decision 122).
- **A compatible licence.** Every licence must be compatible with GPLv3. `cargo deny check` checks it against `deny.toml`; run it before you add a dependency.
- **Maintained.** Prefer a crate with a history of releases and an active maintainer.
- **Real.** Check that the crate exists on [crates.io](https://crates.io) under that exact name before you add it. AI tools sometimes suggest crates that do not exist, or names close to real ones.
- **Explained.** Say in the pull request why the dependency is needed and which others you considered.
- **One version.** Shared versions live in the root `Cargo.toml`, under `[workspace.dependencies]`.

### Tracking them

- Dependabot proposes updates to the crates and to the GitHub Actions each week (`.github/dependabot.yml`), egui's crates (`egui*` and `eframe`), wgpu's and naga in one pull request. That is because egui's only build at one version, egui-wgpu shares wgpu's device, and naga checks the kernels at wgpu's own version. A major wgpu or naga is left out: it changes wgpu's API and needs an egui-wgpu on it, so it is done by hand.
- `CREDITS.md` lists every component from `Cargo.lock`, and `licences/components.md` holds the full texts of their licences, each with the component's own notice where its crate publishes one. Run `tools/credits.sh` after a dependency changes, which writes both. CI runs `tools/credits.sh --check`, which fails when either is out of date or a component has no text.
- **The texts** are cargo-about's, from `about.toml` and the template `tools/licences.hbs`.
  - Each licence appears once for every distinct text its components give (a notice is part of the text), with the components under it.
  - A component whose crate publishes no licence file gets the licence's standard text, whose line for the holder is a placeholder, so Apertrust supplies the notice (**Notices**, below).
  - cargo-about runs offline, so the texts are the crates' files as `Cargo.lock` pins them, the same on every machine.
  - `about.toml` accepts `deny.toml`'s licences, MIT first, then Apache-2.0, for a crate under either.
  - It clarifies, by their checksums, the licence files cargo-about does not recognise or reads wrongly (rawler's, ring's, chrono's, libm's, the windows-rs crates' and a few more).
  - It adds the notices a few crates keep in a file of their own beside the licence (siphasher's `COPYING`, rustix's and linux-raw-sys' `COPYRIGHT`, parking's `LICENSE-THIRD-PARTY`, r-efi's `AUTHORS`). So an update that changes one of those files stops the script until it is checked again.
  - Of r-efi's `AUTHORS` only the two sections that hold its licence and notices are pinned, so an update of r-efi wants the rest of that file read.
  - cargo-about takes every workspace crate's dependencies, so it also gives the texts of the few crates only the tests use, whose features cargo resolves with the rest.
  - The Android app's Java libraries, all Apache-2.0 with no NOTICE file, are listed by hand in the template, with Apache 2.0's text as AndroidX ships it. Whoever changes the dependencies in `packaging/android/app/build.gradle.kts` updates that list.
- **Notices.** The crates whose package has no licence file with their copyright notice (egui's, accesskit's, objc2's, jni's and ndk's among them) have it committed in `licences/notices/`, one file for each upstream repository, named by `licences/notices.toml`.
  - `tools/credits-notices.py` puts it in `licences/components.md` in place of the standard text, or of a text with no holder line (ntapi's), which a mapped crate gets the same way.
  - Each file starts with a header of `# ` lines, left out of the text, with its source URL and the commit the crate was published from (its `.cargo_vcs_info.json`). The text that follows is the upstream licence file as it is there. Where upstream has no licence text with a notice, it is the standard text with the holder its own files or manifests name, which the header says.
  - They are committed, not fetched, so the script stays offline and the same on every machine, which cargo-about's `git` clarifications would not.
  - `tools/credits.sh --check` fails for a crate under a text with a placeholder that no entry names (not for one under a text with no holder line, which many crates ship), and for an entry whose crate has neither. So a new crate is noticed and a notice goes when a release ships its own file.
  - Asking upstream to publish its licence file in the crate would end the need.

### Build tools

Used to build Apertrust, never compiled into it or shipped with it, so decision 5 does not reach them; their licences are still GPLv3-compatible.

- **cargo-packager** 0.11.8 (MIT or Apache-2.0), installed with `cargo install --locked cargo-packager --version 0.11.8`, which `tools/package.sh` checks: it builds every package from `packaging/Packager.toml` (decision 68; [packaging.md](packaging.md)). Rejected: a script per platform, cargo-dist, cargo-bundle and Tauri's bundler (the decision's options).
- **cargo-generate-rpm** 0.21.1 (MIT), installed on Linux with `cargo install --locked cargo-generate-rpm --version 0.21.1`, which `tools/package.sh` checks. It builds the `.rpm` from `packaging/linux/rpm.toml`, which cargo-packager does not make, in Rust with the `rpm` crate, so packaging needs neither rpmbuild nor a spec file. It finds the libraries the binaries link with `ldd` (decision 68; [packaging.md](packaging.md#linux)). Rejected: rpmbuild with a spec file (rpm's own build tools on the machine that packages, and another description of the app).
- **cargo-about** 0.9.3 (MIT or Apache-2.0), installed with `cargo install --locked cargo-about --version 0.9.3 --features cli` (its binary needs the `cli` feature), which `tools/credits.sh` checks: it writes the components' licences in full, `licences/components.md` ([Tracking them](#tracking-them)). It is Embark Studios', who make cargo-deny, one of the checks already; pre-commit cannot install it with its feature, so CI installs it before pre-commit runs (`.github/workflows/ci.yml`, `CARGO_ABOUT`). Rejected: a script of Apertrust's own gathering the files, and SPDX's standard texts alone, which leave out each component's notice.
- **ds_store** 1.3.3 and **mac_alias** 2.2.3 (both MIT), Python packages that `packaging/macos/dmg/generate.py` uses to write the disk image's `layout.DS_Store` from nothing. The script is run by hand only when the window's layout changes. The file is committed, so packaging never needs Python, and nothing of them is shipped ([packaging.md](packaging.md)).
- **winresource** 0.1.34 (MIT), a build dependency of the app on Windows only, without its `toml` feature: it writes the icon and version resource script and runs the Windows SDK's own `rc.exe`, so nothing but MSVC's toolchain is needed. Build dependencies are not shipped, so `CREDITS.md` does not list it.
- **resvg** and **png** render the app icon's files in the app's `icons` example (`tools/build-icons.sh`) and the disk image's background in its `dmg_background` example (`tools/build-dmg-background.sh`), both already the interface's and the export's dependencies.

### The main libraries

The choices behind the libraries that shape the image, the system clipboard's and the session protocol's serialization, and downloads, each under decision 5's rule.

#### Raw decoding: rawler

Raw decoding uses rawler, a decoder in Rust from the dnglab project (decision 23).

- **Against RawSpeed,** darktable's decoder, on 40 raw.pixls.us samples: rawler decoded 36 and RawSpeed 29. Wherever both decode a mosaic, the raw values are identical, apart from Sony's lossy ARWs, where both dither Sony's tone curve but seed the dither from different bits of each row.
- **Canon CR3:** rawler reads it; RawSpeed cannot, and darktable uses LibRaw for it.
- **Golden tests** of ports take darktable's own renders as input, so the decoder adds nothing to their ΔE.
- **Licence and build:** rawler is LGPL-2.1, compatible with GPLv3, and pure Rust, so it builds wherever Rust does, Windows with MSVC included.
- **Metadata:** it also reads EXIF, ratings and lenses from maker notes; the metadata spike checks how far that goes.
- **A corpus test** pins its output on the 40 samples, so each rawler update is deliberate.
- Rejected: RawSpeed through FFI (a C++ build with CMake, pugixml and OpenMP, no MSVC, no CR3) and LibRaw (C++).

#### Lens correction: lensfun's database and models

Distortion, chromatic aberration and vignetting corrections use lensfun's lens database and correction models. Under decision 5 they are not called through FFI: lensfun 0.3.4's lookup and interpolation are ported to Rust in a crate of their own, `apertrust-lensfun`, with no Apertrust dependency, and its models run in a Slang kernel, in Phase 3 (decision 165; `docs/ports/lens-lensfun.md`). The `lensfun` crate on crates.io ports lensfun's development line, database version 2, not the 0.3.4 darktable links, and is not used.

- **It is what darktable's lens correction module uses,** so corrections match darktable in the golden tests and the same database applies.
- **The database ships as files beside the program** (decision 165): darktable 5.8.0's macOS package's version 1 snapshot, 56 XML files, unchanged in `data/lensfun/` and in each package's resources folder, read at run time by `apertrust-op-lens`'s `lensfun::database`, as darktable's packages ship it. The binary holds each file's name and SHA-256, never its contents, and a file missing or changed makes the Lensfun method unavailable. Nothing is downloaded or read from the system, so the same build renders a lens the same way on every computer. New lenses arrive with a release that moves the snapshot forward.
- **Its reader** is Apertrust's own, `apertrust-lensfun`'s `database` module, over quick-xml: quick-xml's second user after the XMP layer (Metadata, below), so no new dependency.
- **The licences:** the database is CC BY-SA 3.0, which is not among the licences compatible with GPLv3. It is shipped unmodified as a separate work under its own licence and credited, in files beside the program rather than in the binary, an aggregate beside the GPL code, as darktable's packages and Linux distributions ship it. The library's LGPL-3.0 code is ported into `apertrust-lensfun` under LGPL-3.0-only, lensfun's own, with lensfun's copyright lines and LGPL's header: the one exception to the GPLv3 header rule (decision 165).
- **Embedded corrections come first.** Correction data some cameras store in their raws is supported alongside lensfun, as in darktable's lens module, including how it chooses between the two sources; the tool lets the user pick the source (`docs/ports/lens.md`).
- **Where the embedded data comes from:** Fujifilm's FujiIFD and maker note, Sony's raw IFD, a DNG's OpcodeList3, Olympus's and OM System's maker note and Panasonic's IFD0, read now. `apertrust-raw` reads them over rawler's public TIFF and maker-note parsers, with darktable's checks, into the image context's `Camera::lens_correction`, as darktable stores them; the operation computes everything from them (decision 25).
- **Why not lensfun itself:** it needs GLib, and darktable asks it for corrected coordinates on the CPU, on a coarse grid it then uploads for its GPU path (5.8.0). Porting the lookup keeps the database, and the models on the GPU keep the pipeline GPU-resident and differentiable.

#### Colour management: moxcms, validated against lcms2

The pure-Rust moxcms is used behind a small colour-management interface in `apertrust-color`. lcms2 is the reference it is validated against in CI, never shipped (decision 5).

- **Built:** moxcms 0.8.1, the version `image` brings already, a dependency of `apertrust-color` alone, and of the app's tests, where it reads an ICC file and makes the display's transform (`display::DisplayTransform`, decision 26). It is tested against known values with profiles moxcms writes in the test. **Planned:** the validation gate below.

- Per-pixel conversion runs on the GPU: in the engine's own kernels for the pipe, and in the viewport's shader for the display, the app converting the interface's colours on the CPU (decision 26). The library parses ICC profiles (camera input, display, export) and builds transforms, so correctness on real-world profiles matters more than speed.
- Pure Rust means no C dependency on three platforms or in Flatpak.
- moxcms is pre-1.0 with breaking releases; lcms2 has decades of production use, darktable's included.
- **The validation gate:** CI runs both libraries on a corpus of real profiles (camera, calibrated display, printer, ICC v4 LUT-based) and compares the transforms. Golden tests catch any difference against darktable, which uses lcms2. Profiles where moxcms fails are fixed upstream.
- Both licences (BSD or Apache, and MIT) are compatible with GPLv3.

#### Metadata: XMP by Apertrust's own layer, EXIF by rawler

The app reads and writes XMP and tags (decision 50). It needs:

- EXIF reading;
- maker-note lens identification for lensfun, which takes rawler's lens names (decision 165);
- embedded raw previews;
- XMP sidecars read and written (its own edits, ratings, labels and keywords, including those in darktable's XMP files);
- metadata in exported files.

darktable does all of it through exiv2, a C++ library that decision 5 keeps out.

**XMP** is a conformant layer of Apertrust's own, `apertrust-library`'s `xmp` module, next to `sidecar`, on quick-xml. Its tree, its reader and its writer are [library.md](library.md#the-xmp-layer)'s; here, what it takes on and leaves out.

- **It refuses,** naming the line, what lies outside XMP's subset: typed RDF nodes, `parseType="Literal"` and `"Collection"`, and an unqualified element or attribute.
- **It writes exiv2's compact form:** the declarations and the simple, unqualified properties as attributes, the rest as elements, a struct as a nested `rdf:Description`, laid out as the committed `.apxmp` fixtures are. A sidecar has no packet wrapper, as darktable's has none. It writes through the safe write, and not at all when nothing changed.
- **Checked** against darktable's own `.xmp` files and packets other tools wrote, cross-checked locally with ExifTool's and exiv2's command-line tools, as the golden harness runs darktable-cli; neither is a dependency.
- **Planned:**
  - the standard schemas' typed handling (`dc:subject`, `xmp:Rating`, `xmp:Label`, `lr:hierarchicalSubject`) and darktable's namespace with its history, with ratings and keywords in Phase 3 (the layer reads and keeps them as any property meanwhile);
  - embedding in exports (JPEG's APP1 with Extended XMP, PNG's iTXt, DNG's tag 700) with Export's metadata.

**EXIF** is read by `apertrust-raw` from rawler's metadata (decisions 24 and 56), which also gives the camera's identification ([plugins.md](plugins.md#the-cameras-names)), ratings and lens names. A pure-Rust writer for exports is chosen with Export's metadata; exiv2 would need an exception to decision 5.

**The metadata spike** round-trips the XMP layer over darktable's `.xmp` files and packets other tools wrote, and reads its output back with ExifTool and exiv2. It passes when every property and unknown namespace is kept; ratings, labels and keywords read back the same in ExifTool, exiv2, darktable and commercial raw editors; and lens identification and orientation from rawler match exiv2's. Its fallback is exiv2, which would need an exception to decision 5.

**Not used:**

- exiftool-rs, ExifTool's Perl run by an interpreter in Rust that compiles in PCRE2 and zlib;
- Adobe's XMP Toolkit and rexiv2, both C++;
- xmpkit, young, with one maintainer and unproven conformance;
- typst's `xmp_writer`, which only writes;
- RDF/XML crates such as oxrdfxml, which give triples without XMP's order, languages or canonical form.

#### Images other than raws, planned

Decision 111: Apertrust opens the images darktable reads, each through a Rust decoder in `apertrust-raw`, added with its tier and checked with `cargo deny check` then. The versions are those current on crates.io when the decision was recorded.

| Tier | Format | Crate | Licence | Note |
| --- | --- | --- | --- | --- |
| 1 | JPEG | jpeg-decoder 0.3.2 or zune-jpeg 0.5.15 | MIT OR Apache-2.0; MIT OR Apache-2.0 OR Zlib | Both in the tree already (the export's tests; `image` through rawler and eframe); the one nearer libjpeg-turbo's decode, darktable's, is taken. EXIF and XMP through rawler's `formats::jfif` |
| 1 | ICC profiles | moxcms 0.8.1 | BSD-3-Clause OR Apache-2.0 | Decision 26's, a dependency of `apertrust-color` since the display's transform |
| 2 | TIFF | tiff 0.11.3 | MIT | In the tree through `image` |
| 2 | PNG | png 0.18.1 | MIT OR Apache-2.0 | Already a dependency |
| 3 | WebP | image-webp 0.2.4 | MIT OR Apache-2.0 | |
| 3 | JPEG XL | jxl-oxide 0.12.6 | MIT OR Apache-2.0 | In the tree through rawler |
| 3 | AVIF | rav1d 1.1.0, avif-parse 2.1.0 | BSD-2-Clause; MPL-2.0 | rav1d with its `asm` feature off, so no assembler or C toolchain builds it; libavif's YUV to RGB conversion ported |
| 4 | OpenEXR | exr 1.74.3 | BSD-3-Clause | No unsafe code |
| 5 | JPEG 2000 | hayro-jpeg2000 0.5.0 | Apache-2.0 OR MIT | |
| 5 | GIF | gif 0.14.2 | MIT OR Apache-2.0 | |

Radiance HDR, PFM, binary PNM, QOI and BMP are read by Apertrust's own code, ports of darktable's loaders where it has one.

- **HEIF and HEIC,** tier 6, choose their decoder after a spike comparing the pure-Rust `heic` crate with libheif on phones' photos. The options are:
  - `heic`, AGPL-3.0-only (or a commercial licence), which `deny.toml` does not allow yet;
  - the platform's decoders, which differ by platform, with none on Linux;
  - libheif with libde265, which would need an exception to decision 5;
  - or none (decision 111).
- **Not used:**
  - GraphicsMagick, ImageMagick and libvips (C, darktable's catch-all for formats no photographer's workflow needs);
  - the `image` crate as the one decoder (its AVIF is dav1d, C);
  - libjpeg-turbo, libtiff, libpng, libwebp, libjxl, libavif, OpenJPEG and OpenEXR, darktable's, all C or C++.

#### The volumes and their free space: sysinfo

Import's Source lists the cards and drives mounted, and its preview the destination's free space (decision 85), through `sysinfo` 0.40.4 (MIT). It is a dependency of `apertrust-library` and the app, its default features off and only `disk` and `system` on (`crates/library/src/volumes.rs`; `system` the app's, below). `linux-netdevs` is off: with it, `sysinfo` would ask Linux's CIFS and NFS mounts, a NAS's, for their space and identity as it lists them, a call that never returns for a hard mount whose server is down. The library reads those mounts from the mount table and asks them itself, on threads of its own, through the base's `fs::mount_table` and `fs::ask_mount`, rustix's `statvfs` ([below](#the-main-windows-shadow-on-wayland-rustix)).

- **What it gives,** on macOS, Linux and Windows alike: each volume's name, mount point, removable flag and free and total space, so the library holds no `unsafe` of its own and the CLI has the free space too.
- **Rust over the system's own calls:**
  - on macOS through the objc2 bindings to IOKit and Core Foundation, frameworks the OS provides, `objc2-io-kit` (Zlib OR Apache-2.0 OR MIT) the one crate it adds besides itself;
  - on Linux `/proc/mounts` and `statvfs` through `libc`;
  - on Windows the `windows` crate the tree has already.

  Nothing in C is compiled in.
- **What Apertrust tells of them,** as its own pure rules tested on every system:
  - the system's own volumes left out (macOS's `/System/Volumes/*` and Time Machine's snapshots, Linux's boot, snap, run-time and virtual file systems);
  - a Linux volume, where `sysinfo` gives the device's name, and one with no label named by its mount point's last part, a Windows drive by its letter.
- **Where it stops:** it reads the volumes when asked, not as they come and go; those notifications (20c) and Eject stay in `apertrust-display`'s platform code.
- **The system's name and version.** `apertrust` (the app) also reads `sysinfo`'s `system` part for one call, `System::long_os_version()`, which Help › Report a Bug… puts in the bug form's `os` field (`crates/app/src/help.rs`); the part adds `ntapi` and `winapi` on Windows.
- **Not used:** the volumes through `apertrust-display`'s own FFI on three systems, for what `sysinfo` gives in Rust; `fs4` and `fs2`, which give a path's free space but no list of the volumes.

#### The system clipboard: arboard and smithay-clipboard

Copy and paste reach the system clipboard through eframe's `clipboard` feature, which brings egui-winit's arboard and, on Wayland, smithay-clipboard, both Rust, over the platform's own clipboard and, on Linux, libwayland and the X11 libraries loaded at run time.

#### The window frame on GNOME: sctk-adwaita

With Use the system's title bar on, GNOME on Wayland, which draws no decorations, gets winit's Adwaita frame without a title through winit's `wayland-csd-adwaita-notitle` feature. It is a dependency of the app on Linux alone that unifies into eframe's winit (decision 39; [gui.md](gui.md#windows-and-linuxs-frames)). It brings sctk-adwaita 0.10.1 (MIT), all Rust, which draws the frame on the CPU into a Wayland buffer. It uses tiny-skia 0.11.4 and tiny-skia-path 0.11.4 (BSD-3-Clause), a second version beside the 0.12 resvg brings the design system, and arrayref and strict-num, already in the tree.

- **Not used:** `wayland-csd-adwaita`, the frame with its title, whose ab_glyph brings ttf-parser, which `cargo deny` refuses as unmaintained; the window's title is drawn nowhere in it, kept for the taskbar, the overview and screen readers.

#### The main window's shadow on Wayland: rustix

Decision 39; [gui.md](gui.md#the-main-windows-shadow-on-wayland). `apertrust-display` draws the main window's shadow on Wayland into shared-memory buffers, a memfd made through rustix 1.1.6 (Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT), the workspace's version with its `fs` feature, which `apertrust-base` uses already. So it is a direct dependency of `apertrust-display` on Linux alone and adds nothing to the tree. `apertrust-base` takes it on Linux for `statvfs` too, a network mount's free space, which the library asks through `fs::ask_mount` (`volumes::asked`), a safe call. The surfaces go through wayland-client, which the crate has already, over the platform's libwayland loaded at run time.

- **Not used:** smithay-client-toolkit's shared-memory pool, which would make it a direct dependency pinned to winit's exact version; a patched winit from a fork, a git dependency `deny.toml`'s `unknown-git` refuses and off crates.io.

#### The X11 screen's profile: x11rb and zbus

Decision 26; [gui.md](gui.md#display-colour). On X11 `apertrust-display` reads the ICC profile of the screen a window is on, on Linux alone, through crates already in the tree, so nothing more is built or shipped:

- **x11rb 0.13.2** (MIT OR Apache-2.0), winit's, all Rust, with its `randr` feature, which winit turns on already. It reads the root window's `_ICC_PROFILE` atoms, RandR's monitors and the atoms' `PropertyNotify`, over a connection of its own, x11rb's `RustConnection`. That connection talks to the X server over its socket and loads no libxcb.
- **zbus 5.19.0** (MIT), AccessKit's, all Rust, its default features off and only `async-io` on, AccessKit's own. It asks colord for the profile of an output over the system bus, each call given 5 s.
  - Its async calls run to their end with async-io 2.6.0's `block_on` (Apache-2.0 OR MIT), the executor zbus's `async-io` brings, so its `blocking-api` stays off.
  - zbus's own `block_on` is never used: it is hidden from its documentation and switched to tokio where that feature is on.
- **Not used:** libxcb's or Xlib's calls over winit's own connection, `unsafe` FFI for what x11rb gives in Rust; libcolord, C over GLib; zbus 6, which AccessKit's Linux bridge is not on yet.

#### The GPU's memory budget: ash, objc2-metal and libc

Decision 117. `apertrust-gpu-memory` reads each Vulkan heap's size, budget and usage (`VK_EXT_memory_budget`) through wgpu's hal layer, with ash 0.38 (MIT OR Apache-2.0) for Vulkan's types and calls. It is the version wgpu-hal brings already, so nothing more is built or shipped, on Linux and Windows alone.

On macOS it reads the Metal device's working set and allocations with objc2-metal 0.3.2 (Zlib OR Apache-2.0 OR MIT), and the system's page counts with libc 0.2 (MIT OR Apache-2.0). Both are in the tree already, through wgpu-hal and the standard library.

- **Not used:**
  - amdgpu's sysfs counters, AMD on Linux alone, every process's use together;
  - wgpu's `MemoryBudgetThresholds`, which fails an allocation past a share of the budget but reports nothing to plan with;
  - `kern.memorystatus_level`, and free and inactive pages, which moved by under half of what another program took on the M4, where free, file-backed and purgeable pages moved by all of it until macOS began to compress.

#### Android's platform calls: jni

Decision 122; [crates.md](crates.md#android-experimental). On Android, `apertrust-display`'s `android` module asks the activity what native code cannot read otherwise: the intent's `args` extra, the insets, the no-backup folder and `ANDROID_ID`. It does so through jni 0.22.4 (MIT OR Apache-2.0), all Rust. jni works over the virtual machine Android runs the app in. It acts on the activity android-activity 0.6.2 (MIT OR Apache-2.0) hands the app. android-activity and webbrowser bring jni into the tree already, so it adds nothing. Both are dependencies of `apertrust-display` on Android alone, its `unsafe` the crate's, an FFI crate. android-activity's GameActivity glue, which its build script compiles, is decision 5's exception for Android.

- **Not used:** JNI's calls written by hand over jni-sys, more `unsafe` for the same calls; a Java class of Apertrust's own for each read, which decision 122 keeps to forwarding what native code cannot receive.

#### Downloads: ureq, rustls with ring, and webpki-roots

Decision 129. Every download, the sample photos first and later the models and acceleration packs, is a checked file:

- its URL is fixed to a release or a commit;
- its size and SHA-256 are known before it starts, pinned in the build for a model, read from the release's `SHA256SUMS` and a `HEAD` for the sample photos, taken from the signed version list for an update's package (decision 149).

It is fetched by `apertrust-base`'s `download` module, built, behind its `download` feature, so only the crates that download build these: `apertrust-library`, for the sample photos, `apertrust-engine`, for an update's package (decision 149), and through them the app and the command line:

| Crate | Licence | Why |
| --- | --- | --- |
| ureq 3 | MIT OR Apache-2.0 | Blocking HTTP with no async runtime, run on a job's thread; default features off, `rustls-no-provider` and `rustls-webpki-roots` on, the latter bringing webpki-roots, since its default `rustls` brings aws-lc-rs |
| rustls 0.23 | Apache-2.0 OR ISC OR MIT | TLS in Rust; default features off, `ring` on, its provider set in one place |
| ring 0.17 | Apache-2.0 AND ISC | rustls's cryptography provider: C and assembly from BoringSSL, compiled with the target's C compiler and headers, Windows on Arm's with clang; the maintainer's exception to decision 5 |
| webpki-roots 1 | CDLA-Permissive-2.0 | Mozilla's trusted certificates (MPL-2.0) built into the binary, the same on every platform and nothing more on Android; updated with each release |
| sha2 | MIT OR Apache-2.0 | The SHA-256 a file is checked against |
| zip 9 | MIT | The sample photos' zip, default features off and `deflate-flate2` alone, over the `flate2` already in the tree on its default backend in Rust, miniz_oxide, which the library names since `deflate-flate2` leaves the backend to its user; its defaults bring bzip2 and zstd, C libraries |

- **ring's provider is deprecated by rustls** since 0.23.48, for its lack of post-quantum key exchange, so TLS agrees on a classical one; the downloader allows the deprecation in its one place that sets the provider.
- **ring is reversible:** rustls takes its provider as a setting, so graviola, a provider in pure Rust (x86-64 and arm64 only), could replace it in one place and end the exception.
- **Not used:**
  - aws-lc-rs, rustls's default provider, a large C library built with CMake;
  - native-tls, the system's OpenSSL on Linux and a vendored one on Android;
  - the platform's HTTP through FFI, with none on Linux;
  - `rustls-platform-verifier`, whose Android part is Java and Kotlin beyond decision 122's one forwarding class;
  - reqwest, an async runtime for a few downloads.

#### Updates: minisign-verify

Decision 149. The version list a check for updates reads is used only where its minisign signature verifies against a key the channel trusts, through `apertrust-base`'s `update` module, behind its `update` feature, over the downloader above:

| Crate | Licence | Why |
| --- | --- | --- |
| minisign-verify 0.3 | MIT | minisign's signatures verified, post-quantum SLH-DSA among them; no dependencies of its own |

- **Not used:** `cargo-packager-updater`, which brings reqwest beside ureq (decision 149, Options considered).

#### The session protocol on the wire: serde and serde_json

The session protocol's types derive serde's `Serialize` and `Deserialize` (decision 108; [session-protocol.md](session-protocol.md#where-it-lives)). So serde, with its `derive` and `rc` features, is a plain dependency, behind no feature, of the seven crates whose types the protocol carries: the engine, base, plugin, raw, tools, library and export. The design system had it already. `rc` serializes the `Arc` fields: a thumbnail's pixels, the vectorscope's colours and the history's steps. Each is read back as an `Arc` of its own. serde_json (MIT OR Apache-2.0) is a dev-dependency of the engine and base alone, for the round-trip tests, shipped in no build. The MCP adapter is to make it a dependency of its own (decision 108).

### Licences

Decision 64. Porting darktable code makes the project GPLv3, chosen deliberately. The ported files keep darktable's copyright lines and provenance after the migration too. The code was written from darktable's source, whatever it later becomes. darktable's data files ship verbatim in `data/` under the same licence, each one's provenance in `data/README.md` (decision 45).

- **Dependencies** must pass `cargo deny check`, every licence compatible with GPLv3 ([Choosing one](#choosing-one)).
- **webpki-roots' CDLA-Permissive-2.0** is allowed in `deny.toml` with the downloader's code (decision 129): a permissive data licence on Mozilla's certificate list, which is itself MPL-2.0.
- **Bundled fonts** are the one other licence: OFL-1.1, the files unmodified and shipped with their licence text; the icons, derived from Lucide, keep its ISC and MIT notices.
- **Every source file** starts with the GPLv3 header, and a file that ports darktable code keeps darktable's copyright line ([standards/licences.md](../standards/licences.md#the-licence-header)).
