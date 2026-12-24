# 0165. The Lensfun method: its database built in, and the lens from rawler's EXIF

## Context

Lens correction's second source is lensfun's database ([0025](0025-lens-correction.md)). lensfun is a C++ library on GLib, so its lookup, interpolation and models are ported, and its database read directly ([0005](0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md)). The port needs five answers:

- where the database comes from, which version, and where it lives;
- what reads its XML;
- how Apertrust names the camera and the lens without Exiv2, whose lens tables darktable's lookup starts from;
- which method a new instance takes;
- how the per-pixel maps run on the GPU and still match darktable.

darktable 5.6.2 builds against lensfun 0.3.4, which reads database version 1. Its macOS package bundles a version 1 snapshot taken from lensfun's update server when the package is built: 57 files with the timestamp 1790258417. Its Linux build reads the system's database and the person's own lensfun folder. The database is CC BY-SA 3.0 and the library LGPL-3.0. The spec is `docs/ports/lens-lensfun.md`.

## Decision

**The database is built in** (planned, awaiting the maintainer's approval of its licence, below):

- **Which:** darktable 5.6.2's macOS arm64 package's `share/lensfun/version_1`, the 56 XML files and `timestamp.txt`, unchanged: database version 1, 1,057 cameras and 1,569 lenses, 5,171,397 bytes of XML. It is the database the golden references read, so the lookups match darktable's exactly.
- **Where:** `data/lensfun/`, with the CC BY-SA 3.0 legal code beside it, each file's SHA-256 in `data/README.md` ([0045](0045-a-top-level-data-folder.md)). `apertrust-op-lens` embeds the files at build time and parses them once on first use. Nothing is downloaded, and no system database, update folder or person's lensfun folder is read.
- **Updates** come with a release: moving `data/lensfun/` to a newer snapshot is a reviewed data change, like `wb_presets.json`'s. It goes with the reference release, since it moves the golden references.
- **The licence:** the files are shipped unmodified, as a separate work under their own licence, credited in `CREDITS.md` and `licences/`. CC BY-SA 3.0 is not one of the licences compatible with GPLv3. So the database stays in its own files, an aggregate beside the GPL code, as darktable's packages and Linux distributions ship it. The ported library code is LGPL-3.0, which GPLv3 code may take in: each ported file keeps lensfun's copyright line beside darktable's. Both wait on the maintainer's approval, which slice 11 needs.

**The XML reader is Apertrust's own over quick-xml,** already a workspace dependency (MIT), in `crates/op/lens/src/lensfun/database.rs`. Its events map one to one onto lensfun's GMarkup handlers in `database.cpp`. It reads version 1 alone, numbers as C's `atof` does, and keeps lensfun's sorted lists with their comparators and tie order, which decide the lookup's first match.

**The lookup is lensfun 0.3.4's, ported** in `crates/op/lens/src/lensfun/`:

- `strings.rs`: `_lf_strcmp`, `_lf_mlstrcmp` and the fuzzy match `lfFuzzyStrCmp`;
- `name.rs`: `GuessParameters`' three name patterns, as a parser of its own;
- `lookup.rs`: `FindCamerasExt` and `FindLenses` with mounts, crop factors and scores;
- `interpolate.rs` and `modifier.rs`: the interpolations, the modifier's coordinates, the maps on the CPU and the automatic scale.

Tests hold them to lensfun 0.3.4's results, dumped once by Homebrew's `lenstool` on a developer's machine. That is a reference tool, as Exiv2's dump is, never built into Apertrust.

**The lens is named from rawler's EXIF,** with no Exiv2 tables:

- `apertrust-raw` gives the maker and model as written, rawler's lens name with darktable's renamings, the focal length, the aperture, the focus distance and the crop factor. The engine copies them into the image context as `Camera::exif_lens` (`ExifLens`, planned, settling [0024](0024-the-cameras-data-in-the-image-context.md)'s open point).
- The focus distance comes from Canon's, Nikon's, Olympus's and Sony's maker notes, and Panasonic's lens type as text, read through `tags.rs` where rawler's parsers reach them. Without a distance, 1000 m, as darktable's own fallback.
- Most of rawler's differences from Exiv2's names are the maker's prefix, which lensfun's lookup does not need. It searches with the maker unset, and its fuzzy match asks only that every searched word be in the database's name.
- A corpus test holds the camera and lens the lookup chooses from rawler's names against the choice from darktable's names, and the spec lists every raw where they differ.
- Where nothing is found, the operation makes no Lensfun correction and the tool says so. The person picks the camera and the lens from the database's lists. The pick is stored in the edit's `camera` and `lens` and used as it is afterwards.

**The default method stays darktable's:** embedded metadata where the raw carries corrections, else Lensfun (`reload_defaults`), with darktable's defaults for every Lensfun field, the automatic scale included.

**One pass on the GPU,** `lensfun_main` in `crates/op/lens/slang/lensfun.slang`, as [0025](0025-lens-correction.md)'s embedded pass:

- lensfun's maps per output pixel, in its priority order: scale, the one or two projection maps, distortion, then TCA per channel;
- each tap divided by lensfun's vignetting gain at its own pixel, after the manual vignette's gain, and clamped at 0 as lensfun's buffer is;
- the bounds, the warp interpolator setting ([0123](0123-the-warp-interpolator-a-setting.md)) and `Geometry::tile_region`, as every warp's;
- **the column table:** lensfun steps `x` along a row by adding `NormScale` in f32. That drifts up to 0.12 px across a 6000-pixel row and 0.25 px across a 9504-pixel one, f32 emulated on the CPU. `prepare` computes the sequence once from the untiled output's first column into a storage buffer the kernel reads by absolute column, one f32 a column. So tiles and pipes keep darktable's positions.
- **Domains, not NaN checks:** each projection map returns a validity flag, false exactly where lensfun's arithmetic gives NaN, which darktable's NaN checks turn to 0 (rule 25).
- vignetting's `r²` is computed per pixel, where lensfun steps it along the row: at most 7.4·10⁻⁵ of the gain. Distort mode's Newton inverses run in fp32 where lensfun's are double.

**A text parameter's choices for its tool** (planned): `Operation::text_choices(param, params, image)` in `apertrust-plugin`. The lens crate answers it with the cameras and the lenses for the chosen camera, and the session reports them with the tool's state, since `apertrust-tools` reaches no operation crate. The automatic scale reaches the tool through `Operation::computed("lensfun_autoscale")`.

**No gradient slot** for the Lensfun method ([0011](0011-a-differentiable-pipeline-and-matching-a-reference-photo.md)): the four embedded fine-tunes' derivatives are 0 under it.

## Options considered

- **Downloaded on first use,** pinned through the downloader ([0129](0129-downloads-pinned-files-through-one-downloader-on-rustls-with-ring.md)): the same pinned bytes, but no lens correction offline or before a download, and a question and a wait for 0.5 MB compressed.
- **Updated from lensfun's server:** new lenses between releases, but its "latest" is not a fixed URL (0129), and the same edit would render differently by the day its database was fetched, against the principle that an edit looks the same on every computer.
- **The system's database,** as darktable on Linux: differs per computer, and absent on macOS, Windows and Android.
- **lensfun's own repository at a commit** (version 2): needs converting to version 1, and is not byte for byte the database darktable's reference reads.
- **roxmltree** (in the tree through usvg) or **xml-rs:** a DOM or a second XML library, where quick-xml is already used and its events follow lensfun's handlers.
- **Exiv2's lens tables ported:** thousands of entries per maker to keep in step, for names the lookup mostly does not need; Exiv2 itself is C++ ([0005](0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md)).
- **Lensfun first where it knows the lens:** a departure from darktable's default ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)), and calibrations from the camera maker are usually the better source for their own lenses.
- **Positions from `x₀ + i · NormScale`:** simpler, but up to 0.25 px from darktable's at 61 MP, enough to show at edges.
- **A pass for vignetting, then the warp:** one more full pass and 16 bytes a pixel of scratch, as [0025](0025-lens-correction.md) weighed for the embedded method.

## Consequences

- `docs/ports/lens-lensfun.md` holds the spec and its build tasks 11 to 20; `docs/ports/lens.md` points to it.
- `data/lensfun/` and its rows in `data/README.md` arrive with slice 11, once the licence is approved; `licences/` and `CREDITS.md` credit the database and lensfun.
- `apertrust-plugin` gains `Camera::exif_lens` and `Operation::text_choices`; `apertrust-raw`'s `tags.rs` the maker notes' focus distances and Panasonic's lens type.
- `docs/dependencies.md` describes the database as built in, its licence an aggregate, and quick-xml's second user.
- Open: a person's own lens profiles, and a database newer than a release's (the spec's Open questions).
