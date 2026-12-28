# 0165. The Lensfun method: its database built in, and the lens from rawler's EXIF

## Context

Lens correction's second source is lensfun's database ([0025](0025-lens-correction.md)). lensfun is a C++ library on GLib, so its lookup, interpolation and models are ported, and its database read directly ([0005](0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md)). The port needs six answers:

- where the database comes from, which version, and where it lives;
- where the port of lensfun's library lives, and under which licence;
- what reads its XML;
- how Apertrust names the camera and the lens without Exiv2, whose lens tables darktable's lookup starts from;
- which method a new instance takes;
- how the per-pixel maps run on the GPU and still match darktable.

Lens correction follows darktable 5.8.0 (0166). darktable 5.8.0 builds against lensfun 0.3.4, which reads database version 1, and refuses 0.3.95 and later at compile time. Its macOS package bundles a version 1 snapshot taken from lensfun's update server when the package is built: 57 files with the timestamp 1796670971. Its Linux build reads the system's database and the person's own lensfun folder. The database is CC BY-SA 3.0 and the library LGPL-3.0. The spec is `docs/ports/lens-lensfun.md`.

## Decision

**The database is built in** (planned, awaiting the maintainer's approval of its licence, below):

- **Which:** darktable 5.8.0's macOS arm64 package's `share/lensfun/version_1`, the 56 XML files and `timestamp.txt`, unchanged: database version 1, 1,062 cameras and 1,582 lenses, 5,223,964 bytes of XML. It is the database the golden references read, so the lookups match darktable's exactly.
- **Where:** `data/lensfun/`, with the CC BY-SA 3.0 legal code beside it, each file's SHA-256 in `data/README.md` ([0045](0045-a-top-level-data-folder.md)). `apertrust-op-lens` embeds the files at build time and hands their bytes to the lensfun crate, which parses them once on first use. Nothing is downloaded, and no system database, update folder or person's lensfun folder is read.
- **Updates** come with a release: moving `data/lensfun/` to a newer snapshot is a reviewed data change, like `wb_presets.json`'s. It goes with the reference release, since it moves the golden references.
- **The licence:** the files are shipped unmodified, as a separate work under their own licence, credited in `CREDITS.md` and `licences/`. CC BY-SA 3.0 is not one of the licences compatible with GPLv3. So the database stays in its own files, an aggregate beside the GPL code, as darktable's packages and Linux distributions ship it. This waits on the maintainer's approval, which slice 11 needs.

**lensfun's library is ported into a crate of its own, `apertrust-lensfun`** (planned, `crates/lensfun`), so that it can later be published on its own:

- **No Apertrust dependency:** not `apertrust-base`, `apertrust-plugin` or `apertrust-color`. Its one dependency is quick-xml. Its layer rule in the root `Cargo.toml`'s `[workspace.metadata.crate-deps]` allows no workspace crate. The `apertrust-op-*` rule's `may` gains `apertrust-lensfun`, which lens correction alone uses.
- **No data:** the crate reads any version 1 database from the bytes it is given (`Database::from_files`). Apertrust's pinned copy stays in `data/lensfun/`, and the operation embeds it.
- **A plain Rust API,** lensfun 0.3.4's, in f32 as lensfun computes:
  - `Database`: the cameras, lenses and mounts in lensfun's sorted order, `find_cameras_ext(maker, model)`, `find_lenses(camera, maker, model, flags)`;
  - `Lens`: `interpolate_distortion`, `interpolate_tca`, `interpolate_vignetting`, `real_focal_length`, `guess_parameters`;
  - `Modifier::new(lens, crop, width, height)`: its coordinate constants; `initialize(focal, aperture, distance, scale, target, flags, reverse)`, the callbacks as data (which maps, in which order, their models and terms); the CPU maps for one pixel (`subpixel_geometry_distortion`, `vignetting_factor`); `auto_scale(reverse)`.
- **Modules,** one concept each: `database.rs` (the XML reader), `strings.rs` (`_lf_strcmp`, `_lf_mlstrcmp`, `lfFuzzyStrCmp`), `name.rs` (`GuessParameters`' three name patterns), `lookup.rs` (`FindCamerasExt` and `FindLenses` with mounts, crop factors and scores), `interpolate.rs`, `modifier.rs` (the coordinates, `Initialize`, the automatic scale) and `maps.rs` (every map and its inverse on the CPU, with the projections' domain flags).
- **The kernel stays in `apertrust-op-lens`** (`slang/lensfun.slang`). So does what joins the crate to Apertrust: defaults, `prepare`, uniforms, geometry and the tool's lists (`src/lensfun.rs`).
- **Tests** hold the crate to lensfun 0.3.4's results, dumped once by the development-only helper `tools/lensfun-dump/`, a short C++ program built against Homebrew's lensfun 0.3.4 on a developer's machine, outside the Cargo workspace, never built into Apertrust or shipped, and committed as text under `crates/lensfun/tests/`. It is a reference tool, as Exiv2's dump is; decision 5 is about what is compiled into Apertrust.
- **Its licence,** recommended: LGPL-3.0-or-later, lensfun's, each file with lensfun's copyright lines, LGPL's header and the port's own line. The crate can then be published as lensfun's code always was, and the combined program stays GPLv3. `deny.toml` already allows LGPL-3.0-or-later. That is an exception to the rule that every source file carries the GPLv3 header (AGENTS.md rule 42), and `tools/check-license-headers.sh` would accept LGPL's header under `crates/lensfun/`, a CI change of its own. Both wait on the maintainer's approval. The alternative is GPL-3.0-or-later files that keep lensfun's copyright line, which LGPL-3.0 allows and which needs no exception. The Slang port of lensfun's models in `apertrust-op-lens` is GPL-3.0-or-later with lensfun's copyright line either way. Decision 5 is not touched: the port is Rust, and no C or C++ is compiled in.

**The XML reader is the crate's own over quick-xml,** already a workspace dependency (MIT). Its events map one to one onto lensfun's GMarkup handlers in `database.cpp`. It reads version 1 alone, numbers as C's `atof` does, and keeps lensfun's sorted lists with their comparators and tie order, which decide the lookup's first match.

**The lens is named from rawler's EXIF,** with no Exiv2 tables:

- `apertrust-raw` gives the maker and model as written, rawler's lens name with darktable's renamings, the focal length, the aperture, the focus distance and the crop factor. The engine copies them into the image context as `Camera::exif_lens` (`ExifLens`, planned, settling [0024](0024-the-cameras-data-in-the-image-context.md)'s open point).
- The focus distance comes from Canon's, Nikon's, Olympus's and Sony's maker notes, and Panasonic's lens type as text, read through `tags.rs` where rawler's parsers reach them. Without a distance, 1000 m, as darktable's own fallback.
- Most of rawler's differences from Exiv2's names are the maker's prefix, which lensfun's lookup does not need. It searches with the maker unset, and its fuzzy match asks only that every searched word be in the database's name.
- A corpus test holds the camera and lens the lookup chooses from rawler's names against the choice from darktable's names, and the spec lists every raw where they differ.
- Where nothing is found, the operation makes no Lensfun correction and the tool says so. The person picks the camera and the lens from the database's lists, the lenses from the whole database where the camera is unknown, as darktable 5.8.0's page offers. The pick is stored in the edit's `camera` and `lens` and used as it is afterwards. A correction still needs a camera the database knows, since its crop factor comes from it.

**The default method stays darktable's:** embedded metadata where the raw carries corrections, else Lensfun (`reload_defaults`), with darktable's defaults for every Lensfun field, the automatic scale included.

**Two passes on the GPU,** `lensfun_vignette` and `lensfun_main` in `crates/op/lens/slang/lensfun.slang`, as the embedded method's (0167):

- lensfun's maps for each output pixel, computed exactly for that pixel, in lensfun's priority order: scale, the one or two projection maps, distortion, then TCA per channel. darktable 5.8.0 evaluates them on a coarse grid and interpolates the pixels between, within 0.01 px of lensfun's values, or 0.05 px where that is lensfun's own noise. The port's difference from darktable is that grid's error (0166).
- in correct mode, the input multiplied by lensfun's vignetting factor at each pixel after the manual vignette's gain, before the warp; in distort mode, the warp's output multiplied by it. No clamp at 0, as 5.8.0 multiplies by the factor itself.
- the bounds, the warp interpolator setting ([0123](0123-the-warp-interpolator-a-setting.md)) and `Geometry::tile_region`, as every warp's;
- **Domains, not NaN checks:** each projection map returns a validity flag, false exactly where lensfun's arithmetic gives NaN, which darktable's NaN checks turn to 0 (rule 25).
- Distort mode's Newton inverses run in fp32 where lensfun's are double.

**The shading warning:** where the method is Lensfun, the mode correct, vignetting asked for and done, and the camera applied its own shading compensation (`Camera::shading_compensation`, 0166), the operation reports that vignetting may be corrected twice, as 5.8.0's "vignetting may be overcorrected". The tool shows it.

**A text parameter's choices for its tool** (planned): `Operation::text_choices(param, params, image)` in `apertrust-plugin`. The lens crate answers it with the cameras, and with the lenses for the chosen camera or for the whole database. The session reports them with the tool's state, since `apertrust-tools` reaches no operation crate. The automatic scale reaches the tool through `Operation::computed("lensfun_autoscale")`.

**No gradient slot** for the Lensfun method ([0011](0011-a-differentiable-pipeline-and-matching-a-reference-photo.md)): the four embedded fine-tunes' derivatives are 0 under it.

## Options considered

- **Downloaded on first use,** pinned through the downloader ([0129](0129-downloads-pinned-files-through-one-downloader-on-rustls-with-ring.md)): the same pinned bytes, but no lens correction offline or before a download, and a question and a wait for 0.5 MB compressed.
- **Updated from lensfun's server:** new lenses between releases, but its "latest" is not a fixed URL (0129), and the same edit would render differently by the day its database was fetched, against the principle that an edit looks the same on every computer.
- **The system's database,** as darktable on Linux: differs per computer, and absent on macOS, Windows and Android.
- **lensfun's own repository at a commit** (version 2): needs converting to version 1, and is not byte for byte the database darktable's reference reads.
- **The library's port as modules of `apertrust-op-lens`:** fewer crates, but tied to the operation interface, so it could not be published on its own.
- **The crate holding the database:** a published crate would then pin a snapshot for every user, and Apertrust's data would leave `data/` ([0045](0045-a-top-level-data-folder.md)).
- **The `lensfun` crate on crates.io** (lensfun-rs 0.7.0, pure Rust, LGPL-3.0-or-later): it ports lensfun's development line, database version 2 and its calibration attributes and interpolation, not the 0.3.4 darktable 5.8.0 links. Its API corrects rows of pixels on the CPU and does not give a kernel its terms. It is beta, from one author, and a dependency of consequence.
- **roxmltree** (in the tree through usvg) or **xml-rs:** a DOM or a second XML library, where quick-xml is already used and its events follow lensfun's handlers.
- **Exiv2's lens tables ported:** thousands of entries per maker to keep in step, for names the lookup mostly does not need; Exiv2 itself is C++ ([0005](0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md)).
- **Lensfun first where it knows the lens:** a departure from darktable's default ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)), and calibrations from the camera maker are usually the better source for their own lenses.
- **darktable's coarse grid copied:** on the CPU it is per-pixel work for every plan; on the GPU its step needs a read back (0166).

## Consequences

- `docs/ports/lens-lensfun.md` holds the spec and its build tasks 11 to 20 and 22; `docs/ports/lens.md` points to it.
- `crates/lensfun` arrives with slice 11, with its layer rule, its line in `docs/crates.md` and its licence once approved.
- `data/lensfun/` and its rows in `data/README.md` arrive with slice 11, once the licence is approved; `licences/` and `CREDITS.md` credit the database and lensfun.
- `apertrust-plugin` gains `Camera::exif_lens`, `Camera::shading_compensation` and `Operation::text_choices`; `apertrust-raw`'s `tags.rs` the maker notes' focus distances, Panasonic's lens type and the shading compensation.
- `docs/dependencies.md` describes the database as built in, its licence an aggregate, the library's port as its own crate, and quick-xml's second user.
- Open: a person's own lens profiles, and a database newer than a release's (the spec's Open questions).
