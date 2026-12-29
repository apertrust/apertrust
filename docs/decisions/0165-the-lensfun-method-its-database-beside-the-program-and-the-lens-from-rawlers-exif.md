# 0165. The Lensfun method: its database beside the program, and the lens from rawler's EXIF

## Context

Lens correction's second source is lensfun's database ([0025](0025-lens-correction.md)). lensfun is a C++ library on GLib, so its lookup, interpolation and models are ported, and its database read directly ([0005](0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md)). The port needs six answers:

- where the database comes from, which version, and where it lives;
- where the port of lensfun's library lives, and under which licence;
- what reads its XML;
- how Apertrust names the camera and the lens without Exiv2, whose lens tables darktable's lookup starts from;
- which method a new instance takes;
- how the per-pixel maps run on the GPU and still match darktable.

Lens correction follows darktable 5.8.0 (0166). darktable 5.8.0 builds against lensfun 0.3.4, which reads database version 1, and refuses 0.3.95 and later at compile time. Its macOS package bundles a version 1 snapshot taken from lensfun's update server when the package is built: 57 files with the timestamp 1796670971, copied from Homebrew's `share/lensfun` (`packaging/macosx/3_make_hb_darktable_package.sh`). Its Windows package installs lensfun's `share/lensfun/version_1` (`cmake/windows-macros.cmake`). Linux distributions ship the database as a package of its own, and darktable's Linux build reads it and the person's own lensfun folder. Every one of them reads the files at run time (`src/iop/lens.cc`, where the database is loaded). The database is CC BY-SA 3.0 and the library LGPL-3.0. The spec is `docs/ports/lens-lensfun.md`.

## Decision

**The database ships as files beside the program,** read at run time:

- **Which:** darktable 5.8.0's macOS arm64 package's `share/lensfun/version_1`, the 56 XML files and `timestamp.txt`, unchanged: database version 1, 1,062 cameras and 1,582 lenses, 5,223,964 bytes of XML. It is the database the golden references read, so the lookups match darktable's exactly.
- **In the repository:** `data/lensfun/`, with the CC BY-SA 3.0 legal code beside it, each file's SHA-256 in `data/README.md` ([0045](0045-a-top-level-data-folder.md)).
- **In each package:** the same files and the legal code, unmodified, in a `lensfun/` folder of the package's resources: `Contents/Resources/lensfun/` in the macOS bundle, `lensfun\` beside `apertrust.exe` on Windows, `share/<name>/lensfun/` of the prefix on Linux (`/usr/share/<name>/lensfun/` from the `.deb` and the `.rpm`, or `XDG_DATA_HOME`'s `<name>/lensfun/` where the tarball's installer puts `share/` there), the APK's assets on Android, which nothing reads yet, so the method is unavailable there, saying so. These are the folders that hold `package-kind` (`docs/packaging.md`).
- **The binary holds only their names and hashes,** never their contents: `apertrust-op-lens`'s build script writes each file's name and SHA-256 from `data/lensfun/` into a table the crate compiles in. On first use, `src/lensfun.rs` reads each listed file from the resources folder, checks its hash, and hands the bytes to the lensfun crate, which parses them once. A file the table does not list is never read.
- **Where the resources folder is:** `apertrust-base`'s `folders` module finds it (`folders::resources`), its platform part in base's `platform` module ([0164](0164-platform-code-only-in-platform-modules.md)), so the app, the CLI and the MCP server find the same files: the package's resources folder where it holds `package-kind`, which the app reads its package's kind from too. A build run from the repository, `cargo run`, the tests and the golden harness among them, reads the repository's `data/lensfun/`, whose path the build knows.
- **A file missing or changed** makes the Lensfun method unavailable. As where the lookup finds no lens, the operation makes no Lensfun correction. Its `prepare` refuses as `Unavailable` (decision 170). It is to render the photo without the correction instead, as darktable's does, with a note that says why, naming the file (decision 171, planned). The tool is to show it on its rows, and the CLI and the MCP server to report it as a warning, so it is never silent. The embedded method reads nothing from the database and is never affected.
- **The same edit renders the same with one build on every computer,** or without the Lensfun corrections with a note naming the file: the hash check refuses any database but the one the build was made with. That is decision 45's reason for embedding data, kept by other means; this is the one exception to decision 45.
- **Nothing else is read:** nothing is downloaded, and no system database, lensfun update folder or person's lensfun folder is read.
- **Updates** come with a release: moving `data/lensfun/` to a newer snapshot is a reviewed data change, like `wb_presets.json`'s. It goes with the reference release, since it moves the golden references.
- **Later, planned** (#2241): a database update between releases and a person's own lensfun profiles, each recorded by the edit that uses it, so the edit still renders the same on every computer.
- **The licence:** CC BY-SA 3.0 is not one of the licences compatible with GPLv3. The files are shipped unmodified, as a separate work under their own licence, credited in `CREDITS.md` and `licences/`. Kept as files beside the program and read at run time, they stay an aggregate beside the GPL code, not part of a combined work with it, as darktable's packages and Linux distributions ship them.

**lensfun's library is ported into a crate of its own, `apertrust-lensfun`** (`crates/lensfun`), so that it can later be published on its own:

- **No Apertrust dependency:** not `apertrust-base`, `apertrust-plugin` or `apertrust-color`. Its one dependency is quick-xml. Its layer rule in the root `Cargo.toml`'s `[workspace.metadata.crate-deps]` allows no workspace crate. The `apertrust-op-*` rule's `may` gains `apertrust-lensfun`, which lens correction alone uses.
- **No data:** the crate reads any version 1 database from the bytes it is given (`Database::from_files`). Apertrust's pinned copy stays in `data/lensfun/`, and the operation reads it from the package's resources folder.
- **A plain Rust API,** lensfun 0.3.4's, in f32 as lensfun computes:
  - `Database`: the cameras, lenses and mounts in lensfun's sorted order, `find_cameras_ext(maker, model)`, `find_lenses(camera, maker, model, flags)`;
  - `Lens`: `interpolate_distortion`, `interpolate_tca`, `interpolate_vignetting`, `interpolate_fov`, `interpolate_real_focal`, `guess_parameters`;
  - `Modifier::new(lens, crop, width, height)`: its coordinate constants; `initialize(lens, settings)`, the settings being the focal length, aperture, distance, scale, target, flags and `reverse`, the callbacks as data (which maps, in which order, their models and terms); `real_focal_length(lens, focal)`; the CPU maps for one pixel (`apply_subpixel_geometry_distortion`, `apply_color_modification`); `auto_scale(reverse)`.
- **Modules,** one concept each: `database.rs` (the XML reader), `strings.rs` (`_lf_strcmp`, `_lf_mlstrcmp`, `lfFuzzyStrCmp`), `name.rs` (`GuessParameters`' three name patterns), `lookup.rs` (`FindCamerasExt` and `FindLenses` with mounts, crop factors and scores), `interpolate.rs`, `modifier.rs` (the coordinates, `Initialize`, the automatic scale) and `maps.rs` (every map and its inverse on the CPU, with the projections' domain flags).
- **The kernel stays in `apertrust-op-lens`** (`slang/lensfun.slang`). So does what joins the crate to Apertrust: defaults, `prepare`, uniforms, geometry and the tool's lists (`src/lensfun.rs`).
- **Tests** hold the crate to lensfun 0.3.4's results, dumped once by the development-only helper `tools/lensfun-dump/`, a short C++ program built against Homebrew's lensfun 0.3.4 on a developer's machine, outside the Cargo workspace, never built into Apertrust or shipped, and committed as text under `crates/lensfun/tests/`. It is a reference tool, as Exiv2's dump is; decision 5 is about what is compiled into Apertrust. Its source carries the GPLv3 header, so `.cpp` joins the files rule 42 and the header check cover.
- **Its licence is LGPL-3.0-only,** lensfun 0.3.4's own: its README gives the GNU Lesser General Public License, version 3, without "or later". Each file carries lensfun's copyright lines, LGPL's header and the port's own line. The crate can then be published as lensfun's code always was, and the combined program stays GPLv3. It is the one exception to the rule that every source file carries the GPLv3 header (AGENTS.md rule 42): `tools/check-license-headers.sh` expects LGPL's header under `crates/lensfun/` and accepts it nowhere else, its text in [standards/licences.md](../../standards/licences.md#the-licence-header), and `deny.toml` allows LGPL-3.0-only. Before the crate is first published, the maths of `mod-coord.cpp`, which lensfun says it borrowed from PanoTools (GPL-2.0-or-later), is checked to be formulas and not copied code. The Slang port of lensfun's models in `apertrust-op-lens` is GPL-3.0-or-later with lensfun's copyright line. Decision 5 is not touched: the port is Rust, and no C or C++ is compiled in.

**The XML reader is the crate's own over quick-xml,** already a workspace dependency (MIT). Its events map one to one onto lensfun's GMarkup handlers in `database.cpp`. It reads version 1 alone, numbers as C's `atof` does, and keeps lensfun's sorted lists with their comparators and tie order, which decide the lookup's first match.

**The lens is named from rawler's EXIF,** with no Exiv2 tables:

- `apertrust-raw` gives the maker and model as written, rawler's lens name with darktable's renamings, the focal length, the aperture, the focus distance and the crop factor. The engine copies them into the image context, the focal length and the crop factor as `Camera`'s own, the rest as `Camera::exif_lens` (`ExifLens`), settling [0024](0024-the-cameras-data-in-the-image-context.md)'s open point.
- The focus distance comes from Canon's, Olympus's and Sony's maker notes, and Panasonic's lens type as text, read through `tags.rs` where rawler's parsers reach them. Nikon's, in its enciphered lens data, is out of their reach and left absent. Without a distance, 1000 m, as darktable's own fallback.
- Most of rawler's differences from Exiv2's names are the maker's prefix, which lensfun's lookup does not need. It searches with the maker unset, and its fuzzy match asks only that every searched word be in the database's name.
- A corpus test holds the camera and lens the lookup chooses from rawler's names against the choice from darktable's names, and the spec lists every raw where they differ.
- Where nothing is found, the operation makes no Lensfun correction and the tool says so. The person picks the camera and the lens from the database's lists, as darktable 5.8.0's page offers. Where the camera is unknown the lens list is empty, as darktable's is, since lensfun finds no lens with neither a camera nor a name, and a typed lens name finds its matches on every mount, as darktable's find lens does. The pick is stored in the edit's `camera` and `lens` and used as it is afterwards. A correction still needs a camera the database knows, since its crop factor comes from it.

**The default method stays darktable's:** embedded metadata where the raw carries corrections, else Lensfun (`reload_defaults`), with darktable's defaults for every Lensfun field, the automatic scale included.

**Two passes on the GPU,** `lensfun_vignette` and `lensfun_main` in `crates/op/lens/slang/lensfun.slang`, as the embedded method's (0167):

- lensfun's maps for each output pixel, computed exactly for that pixel, in lensfun's priority order: scale, the one or two projection maps, distortion, then TCA per channel. darktable 5.8.0 evaluates them on a coarse grid and interpolates the pixels between, within 0.01 px of lensfun's values, or 0.05 px where that is lensfun's own noise. The port's difference from darktable is that grid's error (0166).
- in correct mode, the input multiplied by lensfun's vignetting factor at each pixel after the manual vignette's gain, before the warp; in distort mode, the warp's output multiplied by it. No clamp at 0, as 5.8.0 multiplies by the factor itself.
- the bounds, the warp interpolator setting ([0123](0123-the-warp-interpolator-a-setting.md)) and `Geometry::tile_region`, as every warp's;
- **Domains, not NaN checks:** each projection map returns a validity flag, false exactly where lensfun's arithmetic gives NaN, which darktable's NaN checks turn to 0 (rule 25).
- Distort mode's Newton inverses run in fp32 where lensfun's are double.

**The shading warning:** where the method is Lensfun, the mode correct, vignetting asked for and done, and the camera applied its own shading compensation (`Camera::shading_compensation`, 0166), the operation reports that vignetting may be corrected twice, as 5.8.0's "vignetting may be overcorrected". The tool shows it.

**A text parameter's choices for its tool** (planned): `Operation::text_choices` in `apertrust-plugin`, as decision 171 shapes it. The lens crate answers it with the cameras, and with the lenses for the chosen camera or for a typed name on every mount. A client asks the session for them when it shows a list, since `apertrust-tools` reaches no operation crate. The automatic scale reaches the tool through `Operation::computed("lensfun_autoscale")`.

**No gradient slot** for the Lensfun method ([0011](0011-a-differentiable-pipeline-and-matching-a-reference-photo.md)): the four embedded fine-tunes' derivatives are 0 under it.

## Options considered

- **Embedded in the binary,** as decision 45 embeds every other data file: no folder to find and no file that can go missing, but CC BY-SA 3.0 content compiled into the GPL program is a combined work rather than an aggregate, which darktable's packages avoid by shipping the files beside the program.
- **Read from the package with no hash check:** simpler, but a distribution or a person could change a file, and one edit would render differently on two computers with one build (decision 45's reason).
- **Downloaded on first use,** pinned through the downloader ([0129](0129-downloads-pinned-files-through-one-downloader-on-rustls-with-ring.md)): the same pinned bytes, but no lens correction offline or before a download, and a question and a wait for 0.5 MB compressed.
- **Updated from lensfun's server:** new lenses between releases, but its "latest" is not a fixed URL (0129), and the same edit would render differently by the day its database was fetched, against the principle that an edit looks the same on every computer.
- **The system's database,** as darktable on Linux: differs per computer, and absent on macOS, Windows and Android.
- **lensfun's own repository at a commit** (version 2): needs converting to version 1, and is not byte for byte the database darktable's reference reads.
- **The crate under GPL-3.0-or-later,** with lensfun's copyright line, which LGPL-3.0 allows: no exception to the header rule, but only GPL projects could reuse a published crate.
- **LGPL-3.0-or-later:** lensfun gave version 3 alone, so the port cannot add "or later".
- **The library's port as modules of `apertrust-op-lens`:** fewer crates, but tied to the operation interface, so it could not be published on its own.
- **The crate holding the database:** a published crate would then pin a snapshot for every user, and Apertrust's data would leave `data/` ([0045](0045-a-top-level-data-folder.md)).
- **The `lensfun` crate on crates.io** (lensfun-rs 0.7.0, pure Rust, LGPL-3.0-or-later): it ports lensfun's development line, database version 2 and its calibration attributes and interpolation, not the 0.3.4 darktable 5.8.0 links. Its API corrects rows of pixels on the CPU and does not give a kernel its terms. It is beta, from one author, and a dependency of consequence.
- **roxmltree** (in the tree through usvg) or **xml-rs:** a DOM or a second XML library, where quick-xml is already used and its events follow lensfun's handlers.
- **Exiv2's lens tables ported:** thousands of entries per maker to keep in step, for names the lookup mostly does not need; Exiv2 itself is C++ ([0005](0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md)).
- **Lensfun first where it knows the lens:** a departure from darktable's default ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)), and calibrations from the camera maker are usually the better source for their own lenses.
- **darktable's coarse grid copied:** on the CPU it is per-pixel work for every plan; on the GPU its step needs a read back (0166).

## Consequences

- `docs/ports/lens-lensfun.md` holds the spec and its build tasks 11 to 20 and 22; `docs/ports/lens.md` points to it.
- `crates/lensfun` holds the port, with its layer rule, its entry in `docs/crates.md` and its LGPL-3.0-only licence and headers; its database reader, its lookup, the interpolation and the modifier are built (slices 11, 12 and 14).
- `data/lensfun/` holds the database, with its rows in `data/README.md`; `licences/` and `CREDITS.md` credit the database and lensfun. `apertrust-op-lens`'s build script writes the table of hashes, `lensfun::database` reads and checks the files, and `apertrust-base`'s `folders::resources` finds them (slice 11).
- Each package carries `lensfun/` in its resources folder, and `licences/LGPL-3.0.txt` in its licences: `packaging/Packager.toml`'s resources, `packaging/linux/rpm.toml`, the snap beside its own kind, the zip, the tarball and the APK's assets, copied by `tools/package.sh` (`docs/packaging.md`). The data folder decision 45 keeps out of packages gains this one exception.
- `apertrust-plugin` gains `Camera::exif_lens`, `Camera::shading_compensation` and `Operation::text_choices` and `text_chosen` (decision 171); `apertrust-raw`'s `tags.rs` the maker notes' focus distances, Panasonic's lens type and the shading compensation.
- `docs/dependencies.md` describes the database as files beside the program, checked by hash, its licence an aggregate, the library's port as its own crate, and quick-xml's second user.
- Open: a person's own lens profiles, and a database newer than a release's (the spec's Open questions).
