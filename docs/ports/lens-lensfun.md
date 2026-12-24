# Port spec: lens correction (lens), Lensfun method

## Source

darktable at the reference release, commit 20891f6c6f, and lensfun 0.3.4, tag `v0.3.4`, commit 101c745e84, the library darktable 5.6.2's packages link. The reference is darktable's CPU path, which calls lensfun's plain C++ code on arm64 (its SSE paths are x86 only).

- **darktable's module:** `src/iop/lens.cc`: `_lenstype_to_lensfun_lenstype()`, `_modflags_to_lensfun_mods()`, `_modflags_from_lensfun_mods()`, `_lenstype_from_lensfun_lenstype()`, `legacy_params()`, `_get_modifier()`, `_get_autoscale_lf()`, `_process_lf()`, `_tiling_callback_lf()`, `_distort_transform_lf()`, `_distort_backtransform_lf()`, `_distort_mask_lf()`, `_modify_roi_in_lf()`, `_commit_params_lf()`, `_get_method()`, `commit_params()`, `process()`, `init_global()`, `_lens_sanitize()`, `reload_defaults()`, `_camera_set()`, `_lens_set()`, `_camera_autosearch_clicked()`, `_lens_menusearch_clicked()`, `_lens_autosearch_clicked()`, `_autoscale_pressed_lf()`, `gui_changed()`.
- **darktable's EXIF:** `src/common/exif.cc`, `_exif_decode_exif_data()`: the maker, the model, the lens's name, the focal length, the aperture, the focus distance and the crop factor that `reload_defaults` reads.
- **lensfun's library** (`libs/lensfun/`):
  - `database.cpp`: `Load()`, the XML reader (`_xml_start_element`, `_xml_end_element`, `_xml_text`), `FindCamerasExt()`, `FindLenses()`, `_lf_add_compat_mounts()`, `AddCamera()`, `AddLens()`;
  - `lens.cpp`: `lens_name_regex`, `_lf_parse_lens_name()`, `GuessParameters()`, `InterpolateDistortion()`, `InterpolateTCA()`, `__vignetting_dist()`, `InterpolateVignetting()`, `InterpolateFov()`, `InterpolateRealFocal()`, `__insert_spline()`, `__parameter_scales()`, `_lf_lens_compare_score()`, `_lf_lens_compare()`, `_lf_lens_name_compare()`, `_lf_lens_parameters_compare()`;
  - `auxfun.cpp`: `lfFuzzyStrCmp` (`Split`, `Compare`), `_lf_strcmp()`, `_lf_mlstrcmp()`, `_lf_interpolate()`, `_lf_ptr_array_insert_sorted()`, `_lf_ptr_array_insert_unique()`, `_lf_read_database_timestamp()`;
  - `modifier.cpp`: the constructor `lfModifier::lfModifier()`, `Initialize()`, `GetRealFocalLength()`, `get_hugin_focal_correction()`;
  - `mod-coord.cpp`: `AddCoordCallbackDistortion()`, `AddCoordCallbackScale()`, `AddCoordCallbackGeometry()`, `GetAutoScale()`, `GetTransformedDistance()`, `AutoscaleResidualDistance()`, every `ModifyCoord_Dist_*`, `ModifyCoord_UnDist_*`, `ModifyCoord_Scale` and `ModifyCoord_Geom_*`;
  - `mod-subpix.cpp`: `AddSubpixelCallbackTCA()`, `ApplySubpixelGeometryDistortion()`, `ModifyCoord_TCA_*`, `ModifyCoord_UnTCA_*`;
  - `mod-color.cpp`: `AddColorCallbackVignetting()`, `ApplyColorModification()`, `apply_multiplier()`, `ModifyColor_Vignetting_PA()`, `ModifyColor_DeVignetting_PA()`;
  - `lensfunprv.h`: `clampd()`, `NEWTON_EPS`.
- **The warp interpolator:** as the embedded method's ([lens.md](lens.md#the-warp-interpolator)).
- **The OpenCL path:** `_process_cl_lf()`, with `lens_distort_bilinear`, `lens_distort_bicubic`, `lens_distort_lanczos2`, `lens_distort_lanczos3` and `lens_vignette` in `data/kernels/basic.cl`.

## Status

**Specified (decision 165); not ported.** It follows the embedded method's ten build tasks ([lens.md](lens.md#slices)), which build the operation crate, its kernel and its manual vignette. Its own build tasks are listed under Slices, from 11.

**Why a spec of its own.** The embedded method's spec ([lens.md](lens.md)) is about 10,000 words. This method brings a second library to port, a database, a lookup and an EXIF reading of its own, and darktable's tests reach it through other cases. The two specs share one operation: its pipeline slot, its parameter table and versions, its interpolator, its manual vignette and its tool binding stay in `lens.md`, and this spec gives only what the Lensfun method adds.

## Purpose

The Lensfun method corrects distortion, transverse chromatic aberration (TCA) and vignetting from lensfun's database of lens calibrations, for any camera and lens the database knows, where the embedded method needs the raw to carry its own corrections. It can also convert the lens's projection (a fisheye to rectilinear, say), scale the result, and run backwards to add a lens's flaws instead of removing them.

Algorithmically:

- the setup finds the camera by its maker and model and the lens by its name, among the lenses whose mount fits the camera;
- it interpolates the lens's calibrations at the photo's focal length, and for vignetting at its aperture and distance too;
- every output pixel's position goes through lensfun's chain of coordinate maps (scale, projection, distortion, then TCA per channel) to a position in the input;
- each channel is sampled there by the warp interpolator, each tap divided by lensfun's vignetting gain at its own pixel after the manual vignette's gain.

```mermaid
flowchart LR
    exif["apertrust-raw's EXIF:<br/>maker, model, lens,<br/>focal, aperture, distance"] --> defaults["defaults(image):<br/>camera, lens, scale"]
    db["lensfun's database<br/>(data/lensfun/, built in)"] --> lookup["lookup: camera, lens"]
    defaults --> lookup
    params["Parameters:<br/>camera, lens, focal,<br/>aperture, distance, mode,<br/>geometry, scale, TCA"] --> lookup
    lookup --> interp["interpolated calibrations"]
    interp --> setup["prepare: the modifier's<br/>constants, column table"]
    setup --> kernel["lensfun_main, one pass:<br/>chain of maps per channel,<br/>vignetting at each tap"]
```

## The reference build's lensfun and database

- **lensfun 0.3.4.** darktable 5.6.2 refuses lensfun 0.3.95 and later at compile time (`#error Lensfun 0.3.95 and later development snapshots are not supported`), so every build uses 0.3.x. The macOS arm64 package bundles Homebrew's 0.3.4 (`Contents/Resources/lib/liblensfun.1.dylib`, current version 0.3.4). The Linux AppImage builds on Ubuntu's `liblensfun1`, 0.3.4, and Windows on MSYS2's lensfun.
- **Database version 1.** lensfun 0.3.4's `LF_MAX_DATABASE_VERSION` is 1. lensfun's own repository now writes version 2. Its converter (`tools/update_database/xml_converter.py`) makes version 1 from it by dropping the ACM models and moving the `real-focal` attribute into a `<real-focal-length>` element.
- **The snapshot.** darktable's packaging runs `lensfun-update-data` when it builds the package, which downloads the latest version 1 snapshot from lensfun's server. The macOS package copies it into `Contents/Resources/share/lensfun/version_1`.
  - In darktable 5.6.2's arm64 package that snapshot is 57 files: 56 XML files and `timestamp.txt`, holding 1790258417, 24 September 2026.
  - Its XML files are 5,171,397 bytes together (537,647 gzipped), 1,057 cameras and 1,569 lenses.
  - Concatenated in name order they hash to SHA-256 30c99c844d855c447ddbe6f4e0484a900b822a7e59f7a58c97c59dad1a34b45a.
  - The Linux and Windows packages take whatever snapshot is current on their build day.
- **Where darktable loads it** (`init_global`):
  - On Linux and Windows, `lfDatabase::Load()` first. lensfun's `Load()` reads one of three folders by their timestamps: the system's (`/usr/share/lensfun/version_1`), the system's updates (`/var/lib/lensfun-updates/version_1`) or the user's updates (`~/.local/share/lensfun/updates/version_1`). It then also reads the user's own folder, `~/.local/share/lensfun`, where a person's own profiles go. darktable falls back to its own data folder only when that finds nothing.
  - On macOS, always its package's `version_1` folder, set as lensfun's `HomeDataDir` before `Load()`. `Load()` still reads the newest of Homebrew's compiled-in folder and the two update folders first, and the package's folder last.
  - A lens read twice keeps the later one: `AddLens` replaces an entry equal by maker, model and crop factor (`_lf_ptr_array_insert_unique` with `_lf_lens_compare`).
- **On the reference machine** (the M4), darktable-cli 5.6.2 also loads Homebrew's lensfun 0.3.4 database of February 2022 and a user update folder of August 2026 before its own package's. A lens in both keeps the package's calibration. The golden harness therefore renders with the package's database alone (Test plan).

## Parameters

The Lensfun method reads, of darktable's params version 10 ([lens.md](lens.md#parameters)): `method`, `modify_flags`, `inverse`, `scale`, `focal`, `aperture`, `distance`, `target_geom`, `camera`, `lens`, `tca_override`, `tca_r`, `tca_b`, `has_been_set`, and the manual vignette's three. `crop` is stored but not read when rendering: the render takes the camera's crop factor from the database.

| Name | darktable field | Type | Range | Default (`reload_defaults`) | Meaning |
| --- | --- | --- | --- | --- | --- |
| Mode | `inverse` | choice | correct (0), distort (1) | correct | correct the lens's flaws, or add them |
| Scale | `scale` | f32 | 0.1 to 2 | the automatic scale (The automatic scale) | the output's magnification; 1 none |
| Crop factor | `crop` | f32 | | the camera's in the database, else the EXIF's | stored; the render reads the camera's |
| Focal length | `focal` | f32 | | the EXIF's | the focal length the calibrations are interpolated at, in mm |
| Aperture | `aperture` | f32 | | the EXIF's | the f-number vignetting is interpolated at |
| Focus distance | `distance` | f32 | | the EXIF's, 1000 where it is 0 | the distance in m vignetting is interpolated at |
| Target geometry | `target_geom` | choice | rectilinear (1), fisheye (2), panoramic (3), equirectangular (4), orthographic (5), stereographic (6), equisolid angle (7), Thoby fisheye (8) | the lens's own type, rectilinear where none is found | the projection of the output |
| Camera | `camera` | text, 127 bytes | | the EXIF's model | the camera's name the lookup searches by |
| Lens | `lens` | text, 127 bytes | | the EXIF's lens name after `_lens_sanitize`, or a fixed lens's shortest name | the lens's name the lookup searches by |
| TCA override | `tca_override` | bool | | off | replace the database's TCA by the two values below |
| TCA red | `tca_r` | f32 | 0.99 to 1.01 | 1 | red's linear TCA term |
| TCA blue | `tca_b` | f32 | 0.99 to 1.01 | 1 | blue's |

**The schema** (version 2, Apertrust's count; version 1 is the embedded method's, [lens.md](lens.md#parameters)): the fields above with darktable's names (decision 136), the choices named from darktable's descriptions:

- `inverse`: `correct`, `distort`;
- `target_geom`: `unknown`, `rectilinear`, `fisheye`, `panoramic`, `equirectangular`, `orthographic`, `stereographic`, `equisolid`, `thoby`. darktable's `unknown` (0) is kept for an imported edit but never offered by the tool: lensfun adds no projection map for an unknown target (The projection), where `rectilinear` would add one for a lens of another type, a fisheye's among them;
- `camera` and `lens` as text, each at most 127 bytes of UTF-8, as darktable's `char[128]`.

The migration from version 1 fills every Lensfun field with `defaults(image)`'s values, so an edit made before the Lensfun port renders as it did: its method is never Lensfun, since Lensfun was not offered.

## Parameter versions

`lens.md`'s table holds every version's migration (Parameter versions). For this method:

- **Versions 2 to 5** store lensfun's own `modify_flags` bits and lens type. `legacy_params` turns them into darktable's: `_modflags_from_lensfun_mods` keeps distortion, TCA and vignetting, and drops geometry and scale, which darktable always asks for. Test 0096's 59 is TCA, vignetting, distortion, geometry and scale, so all three corrections.
- **Version 2** stores `tca_r` and `tca_b` swapped; the migration swaps them back.
- **Versions 4 to 6** with `modified` 0, and 7 and 8 always, migrate to `has_been_set` false. `commit_params` then renders `reload_defaults`' values with the history's method (Defaults). So tests 0096, 0097 and 0103 render the defaults darktable finds for their raws, and only test 0151 renders its stored camera, lens and values.

`ports/lens.rs` decodes versions 5, 6, 7 and 9 for these cases, beside the embedded method's 6, 7 and 10, and resolves `has_been_set` false to `defaults(image)` as darktable does.

## The lens's identity

`reload_defaults` reads seven values darktable takes from the EXIF through Exiv2 (`_exif_decode_exif_data`). Apertrust reads them in `apertrust-raw` over rawler (`crates/raw/src/exif.rs`, `tags.rs`; decision 5 keeps Exiv2 out), and the engine copies them into the image context as `Camera::exif_lens` (`ExifLens`, planned, `crates/plugin/src/image.rs`):

| Value | darktable (Exiv2) | Apertrust (rawler) |
| --- | --- | --- |
| Maker | `Exif.Image.Make` as written | `Exif::make_written`, the same |
| Model | `Exif.Image.Model` as written | `Exif::model_written`, the same |
| Lens | Canon's LensType or LensModel, Pentax's, Panasonic's and Olympus's lens types, Nikon's lens id, then `Exiv2::lensName()`, LensModel as the last resort; with darktable's renamings ([variables.md](variables.md#the-exif-fields)) | rawler's name from the lens ids it resolves in maker notes, else LensModel, with darktable's renamings |
| Focal length | `Exiv2::focalLength` | the same tags, as far as rawler reads them |
| Aperture | FNumber, else ApertureValue | the same |
| Focus distance | Nikon's lens data, Olympus's and Canon's maker notes, `subjectDistance`, Sony's FocusPosition2 | SubjectDistance; Canon's, Nikon's, Olympus's and Sony's maker-note values through `tags.rs` where rawler's parsers reach them (Slices, 13) |
| Crop factor | from the 35 mm focal length, the focal plane resolution or darktable's table | `Exif::crop_factor`, darktable's arithmetic (`cropfactors.rs`) |

**What is lost, and why it matters less than it seems.** The lens name differs from darktable's on 16 of the 32 corpus raws both read (variables.md, The EXIF fields). Most differences are Exiv2's maker prefix: "Canon EF 50mm f/1.4 USM" where rawler says "EF 50mm f/1.4 USM". The lookup does not need it:

- darktable searches lenses with the maker unset (`FindLenses(camera, NULL, lens)`);
- lensfun's fuzzy match without `LF_SEARCH_LOOSE` asks that every word of the searched name be in the database's name, not the reverse. The database names lenses with their maker ("Canon EF 50mm f/1.4 USM"), so rawler's shorter name matches the same entry;
- the words are split by character class, so "EF100mm" (Canon's LensModel) reads as "ef", "100", "mm", as "EF 100mm" does.

The score of a match is `200 × words matched / (words searched + words in the entry)`, so a shorter name scores lower. Where two entries tie or swap places, the lens chosen can differ from darktable's. The remaining differences are real gaps:

- Panasonic's and Pentax's lens types, which rawler does not read: no name, so no lens found. Panasonic's LensType is ASCII text in its maker note, which `tags.rs` can read (Slices, 13). Pentax's is an id that needs Exiv2's table, which is not ported.
- Exiv2's "Unknown Lens (169)" where rawler names the lens: Apertrust finds a lens darktable does not.
- The focus distance on 14 of the 32, which only vignetting reads, and only where a lens has calibrations at several distances. Without it the distance is 1000 m, darktable's own fallback.

**The measure** is a corpus test (Slices, 13): for every corpus raw, the camera and lens Apertrust's lookup chooses from rawler's names, against the choice from darktable's names, the `$(EXIF.LENS)` values darktable-cli gives in the variables corpus test. A raw where they differ is listed in this spec with its reason.

**What the person does then.** Where the lookup finds no camera or no lens, the operation makes no Lensfun correction and says so, as darktable's "camera/lens not found" does. The tool reports it (decision 30; rule 20). The person picks the camera and the lens by hand from the database's lists, as in darktable's module (Tool binding notes). A pick is stored in the edit's `camera` and `lens` and never depends on the EXIF again.

## Defaults (`reload_defaults`)

`Operation::defaults(image)` computes, from `ExifLens` and the database:

1. `lens` = `_lens_sanitize(lens name)`: cut before the first " or " or " (", unless that is at the very start.
2. `camera` = the model; `crop` = the EXIF's crop factor; `aperture`, `focal` from the EXIF; `scale` 1; `modify_flags` all, or distortion and vignetting on a monochrome image; `distance` the EXIF's, or 1000 where it is 0; `target_geom` rectilinear.
3. Where the maker or the model is set: the cameras `FindCamerasExt(maker, model, 0)`. darktable truncates the model at its second space into a local `model` and then never uses it; the port does not truncate.
4. With a camera, its first:
   - the lenses `FindLenses(camera, NULL, lens, 0)`;
   - where none is found and the camera's mount starts with a lower-case letter (a fixed-lens camera), the lens is cleared and searched again with no name;
   - where the lens is then empty on a fixed-lens camera, it becomes the found lens with the shortest model name, the first of equal length;
   - `target_geom` becomes the chosen lens's type;
   - `crop` becomes the camera's crop factor, and `scale` the automatic scale (The automatic scale).
5. `method` is `embedded_metadata` where the image carries corrections, else `lensfun` (decision 165 keeps darktable's choice).

The automatic scale here is computed with every correction asked for (`LF_MODIFY_ALL`), at the full-resolution input size `W × H`, darktable's `p_width × p_height`.

## The database

**Where it is:** `data/lensfun/`, the 56 XML files and `timestamp.txt` of darktable 5.6.2's macOS arm64 package, unchanged, with the Creative Commons BY-SA 3.0 legal code beside them (decisions 45 and 165). `apertrust-op-lens` embeds them at build time and parses them once, on first use, in `crates/op/lens/src/lensfun/database.rs`. Nothing is read from an installed folder, a system database or a person's lensfun folder.

**The reader** is Apertrust's own, over quick-xml (decision 165). It is driven by events, as lensfun's GMarkup parser is, and restates `database.cpp`'s element handlers:

- `<lensdatabase version="1">`: a file of another version is refused, as lensfun refuses one above its maximum;
- `<mount>`: `<name>`, `<compat>`;
- `<camera>`: `<maker>` and `<model>` (each with optional `lang`, kept as lensfun's multi-language strings), `<variant>`, `<mount>`, `<cropfactor>`;
- `<lens>`:
  - `<maker>`, `<model>` (with `lang`), `<mount>` (any number), `<cropfactor>`;
  - `<aspect-ratio>`: "3:2" or a number, 1.5 where it is missing;
  - `<type>`: rectilinear where it is missing;
  - `<center x y>`, `<focal min max value>`, `<aperture min max>`;
  - `<calibration>`, holding:
    - `<distortion model focal a b c k1 k2>`, models `poly3`, `poly5` and `ptlens`;
    - `<tca model focal kr kb vr vb cr cb br bb>`, models `linear` and `poly3`;
    - `<vignetting model focal aperture distance k1 k2 k3>`, model `pa`;
    - `<crop mode left right top bottom>`, `<field-of-view focal fov>` and `<real-focal-length focal real-focal>`.

Numbers are read as C's `atof` reads them in the C locale: the longest leading decimal prefix, 0 where there is none. Text is trimmed as GMarkup delivers it. Each camera and lens goes into its sorted list through a restatement of `_lf_ptr_array_insert_unique` and lensfun's comparators. So the lists keep lensfun's order, ties included, which decides the lookup's first match. `GuessParameters` fills a lens's focal and aperture range where the file gives none (below).

## The lookup

**Strings** (`auxfun.cpp`):

- `_lf_strcmp`: ignores leading space, folds runs of white space to one, compares lower-cased characters, and ignores trailing space.
- `_lf_mlstrcmp`: `_lf_strcmp` against each language's variant, 0 on the first equal one.
- `lfFuzzyStrCmp::Split`:
  - skips white space;
  - takes a word of digits and dots, a run of punctuation, or a run of other characters;
  - drops a word of one punctuation mark or one letter "f", but not "+" or "*";
  - case-folds each word (`g_utf8_casefold`) and keeps the words sorted (`strcmp`).
- `Compare(match)`: counts the pattern's words found in the match's sorted words, in one merge-like walk. With all words required, the default, it returns 0 as soon as a pattern word is missing. Otherwise it returns `score × 200 / (pattern words + match words)`, integer arithmetic. Against a multi-language string it takes the best variant, stopping at 100.
- The port's case folding is Rust's `to_lowercase` plus GLib's full folding for the characters where they differ ("ß", final sigma and the other `CaseFolding.txt` F entries); a test holds the database's every name to GLib's folding, dumped once.

**Cameras** (`FindCamerasExt(maker, model, 0)`): every camera whose maker and model both match, each fuzzily with all words required (an empty one matching all), scored by the sum of the two scores. They are sorted by score, highest first, by `_lf_ptr_array_insert_sorted`, which places a tie by its binary search; the port restates it.

**Lenses** (`FindLenses(camera, NULL, name, 0)`): a pattern lens with the name as its model, the camera's mount and crop factor, and `GuessParameters()`'s focal and aperture range from the name. Then each database lens is scored by `_lf_lens_compare_score`, which returns 0 (no match) on the first failing test:

- **Type:** a pattern of known type must equal the lens's; the pattern's is unknown here.
- **Crop factor:** 0 where the camera's is below 0.96 times the calibration's. Otherwise 2, 4, 6, 8, 10, 5 or 3, as the camera's is at least 1.41, 1.31, 1.21, 1.11, 1.01, 1 or 0.96 times the lens's.
- **Focal and aperture ranges, aspect ratio:** for each of the pattern's minimum and maximum focal lengths, minimum and maximum apertures and aspect ratio, where both are set: 0 if their ratio is outside 0.99 to 1.01, else 10 more.
- **Mount:** where the lens lists mounts, it must share one with the pattern (10 more) or with the camera mount's compatible mounts, `<compat>`, collected by `_lf_add_compat_mounts` (9 more).
- **Maker:** where both are set, equal by `_lf_mlstrcmp` (10 more); darktable leaves the pattern's unset.
- **Model:** the fuzzy score, all words required, times 4, divided by 10, at least 1.

Lenses scoring above 0 are sorted by score by the same sorted insert. darktable's render takes the first (`lens[0]`). Its menus search with `LF_SEARCH_SORT_AND_UNIQUIFY`: one entry for each name, the best-scored kept, sorted by focal range, aperture, maker and model (`_lf_compare_lens_details`).

**The name's numbers** (`GuessParameters`, `_lf_parse_lens_name`): unless the name holds "adapter", "reducer", "booster", "extender" or "converter", lensfun's three POSIX patterns are tried in order: "18-55mm f/3.5-5.6", "1:3.5-5.6 18-55mm" and "3.5-5.6/18-55". The first match fills the minimum and maximum focal and the minimum aperture. Where the name gives none, the ranges come from the lens's calibrations. The port restates the three patterns as a small parser of their own (`crates/op/lens/src/lensfun/name.rs`), with a test over every lens name in the database against lensfun's results, dumped once with Homebrew's lensfun 0.3.4 (`lenstool`'s search), since the `regex` crate is not in the tree.

## Interpolation of the calibrations

Per lens, at the parameters' focal length `f` (`lens.cpp`):

- **Distortion and TCA** (`InterpolateDistortion`, `InterpolateTCA`):
  - Only the first model met counts; calibrations of another model are skipped.
  - A calibration at exactly `f` is taken as it is.
  - Otherwise `__insert_spline` keeps the two nearest below `f` and the two nearest above it.
  - With none on one side, the nearest on the other is taken as it is.
  - Otherwise each term is interpolated with `t = (f − f₁) / (f₂ − f₁)` by `_lf_interpolate`. That is a cubic Hermite with Catmull-Rom tangents, `(y₃ − y₁)/2` and `(y₄ − y₂)/2`, or `y₃ − y₂` where an outer point is missing.
  - Each term is first multiplied by its calibration's focal length and the result divided by `f` (`__parameter_scales`). For TCA, the first two terms (`kr`, `kb`, or `vr`, `vb`) are not scaled.
- **Vignetting** (`InterpolateVignetting`): inverse distance weighting with power 3.5 over every calibration of the first model. The distance between `(f, a, d)` and a calibration's is the Euclidean distance of:
  - the focal lengths as fractions of the lens's range;
  - `4 / aperture`;
  - `0.1 / distance`.

  A calibration closer than 0.0001 is taken as it is. Where the closest is farther than 1, there is no vignetting correction. The weights are `|1 / dist^3.5|`, in f32 with `pow` in double.
- **Real focal length** (`InterpolateRealFocal`, else `InterpolateFov`) the same way as distortion, for the projection maps alone.

All in f32 as lensfun computes, `pow` in double.

## The modifier's coordinates

`lfModifier(lens, crop, w, h)` with darktable's `w`, `h` the lens's input size at the pipe's scale, `(int)(s · W)` and `(int)(s · H)`, truncated as `_get_modifier`'s `int` parameters truncate them:

- `Width = max(w − 1, 1)`, `Height` likewise; `size = min(Width, Height)`; `image_aspect = max / min`;
- `AspectRatioCorrection = √(lens aspect² + 1)`;
- `cc = 1 / √(image_aspect² + 1) · lens crop / crop · AspectRatioCorrection`, where crop is the camera's;
- `NormScale = 2 / size · cc`, `NormUnScale = size / 2 / cc`;
- `CenterX = (Width / size + lens centre x) · cc`, `CenterY` likewise;
- `NormalizedInMillimeters = √(36² + 24²) / 2 / AspectRatioCorrection / lens crop`;
- `MaxX = Width / 2 · NormScale`, `MaxY` likewise, for the automatic scale.

A pixel `(X, Y)` becomes `(X · NormScale − CenterX, Y · NormScale − CenterY)`. The maps work there, in lensfun's first coordinate system, where 1 is half the shorter side of the calibration's sensor. A result `(u, v)` becomes the pixel `((u + CenterX) · NormUnScale, (v + CenterY) · NormUnScale)`. Vignetting's polynomial takes its radius in the second system, where 1 is the half-diagonal: its coordinates times `1 / AspectRatioCorrection`.

## The models

`Initialize(lens, F32, focal, aperture, distance, scale, target_geom, mods, reverse)` adds callbacks, each only where its calibration interpolates and its bit is asked for. `reverse` is `inverse`, or its opposite for `distort_transform`. `mods` is darktable's flags as lensfun's (`_modflags_to_lensfun_mods`), with geometry and scale always set and TCA cleared on a monochrome image.

**The coordinate maps,** applied to all three channels' positions, lowest priority first:

| Priority | Correct (`reverse` false) | Distort (`reverse` true) |
| --- | --- | --- |
| 100 | scale: × `1 / scale`, where `scale ≠ 1` | |
| 250 | | distortion's inverse, by Newton (below) |
| 500 | projection: lens type to target | projection: target to lens type |
| 750 | distortion | |
| 900 | | scale: × `scale` |

**Distortion,** on `r² = x² + y²` in f32:

- `poly3`: `× (1 − k₁ + k₁ r²)`;
- `poly5`: `× (1 + k₁ r² + k₂ r⁴)`;
- `ptlens`: `r = √r²`, `× (a r³ + b r² + c r + d)` with `d = 1 − a − b − c`.

Its inverses solve the same polynomial for the undistorted radius by Newton's method in double. They start at `r_d`, stop when `|f| < 1e-5`, and give up after 6 steps, which leaves the point as it is. `poly3`'s inverse is refused when `k₁` is 0, and needs `1 / k₁`. A negative solution leaves the point too.

**The projection** (`AddCoordCallbackGeometry(from, to, focal)`):

- Nothing where the two types are equal or either is unknown.
- The data are `focal / NormalizedInMillimeters` and its inverse. `focal` comes from `GetRealFocalLength(lens, f)`: the interpolated real focal length where the lens has one; otherwise the focal length its field of view gives, or `f`, times `get_hugin_focal_correction`. `Initialize` then divides it by that correction, which is `1 − k₁` for `poly3`, `1 − a − b − c` for `ptlens` and 1 otherwise.
- Direct maps for rectilinear, fisheye, panoramic and equirectangular among themselves.
- The other pairs go through equirectangular: one map from equirectangular to the target, then one from the lens's type to equirectangular, so two callbacks at priority 500, in that order.
- The twenty `ModifyCoord_Geom_*` functions are ported each as written: their `tan`, `atan`, `atan2`, `sin`, `cos`, `asin` and `acos`, their `1.6e16` stand-ins for infinity, and their branches.

**TCA,** applied after every coordinate map, red and blue only:

- `linear`: red's position × `kr`, blue's × `kb`; the inverse divides by them, refused where a term is 0;
- `poly3`: `× (b r² + c r + v)` per channel, `r` the channel's own radius, with the `c = 0` branch that skips the root; its inverse by Newton in double, as distortion's.

**TCA override** (`tca_override`, lensfun 0.3.4's path): the lens's TCA calibrations are replaced by one `linear` calibration at focal 0 with `kr = tca_r`, `kb = tca_b`. Since `f > 0`, interpolation finds it above `f` alone and takes it as it is.

**Vignetting** (`pa`): `c = 1 + k₁ r² + k₂ r⁴ + k₃ r⁶`, `r²` from the pixel's coordinates in the second system.

- **Correct:** each input pixel is multiplied by `1 / c` (`ModifyColor_DeVignetting_PA`). `1.0f / c` is a float, the product is taken in double and stored as a float, so it is the correctly rounded f32 product. The result is clamped below at 0 (`clampd` with an upper bound of 0, meaning none for floats), so negative input becomes 0 wherever vignetting applies. Alpha is untouched (`LF_CR_4(RED, GREEN, BLUE, UNKNOWN)`).
- **Distort:** each output pixel is multiplied by `c` (`ModifyColor_Vignetting_PA`), clamped the same way.

lensfun steps `x` and `r²` along a row incrementally (`r² += 2 · ns · x + ns²`). The port computes `r²` directly per pixel. On a 6000 × 4000 and a 9504 × 6336 image with the EF 100mm Macro's strongest terms, the two differ by at most 7.4·10⁻⁵ of the gain, emulated in f32 on the CPU.

## The automatic scale (`GetAutoScale`)

On the CPU, for `defaults(image)` and the tool's automatic scale (`_get_autoscale_lf`, `_autoscale_pressed_lf`):

- a modifier at the full-resolution `W × H` with every correction asked for, `scale` 1 and the parameters' `inverse`;
- 1.001 where a TCA callback is set, else 1, and that alone where no coordinate map is set;
- otherwise, for the eight directions of the image's corners and edge midpoints, `GetTransformedDistance` finds by Newton's method (step 0.0001, doubled when the residual barely moves, at most 50 steps) the radius whose image lies on the original edge;
- the scale is the largest `distance / found radius`, at least 0.01, times 1.001, times the TCA factor, inverted for distort mode. A direction that does not converge gives −1, so its negative ratio never wins.

It is offered to the tool through `Operation::computed("lensfun_autoscale", …)`, as exposure's computed value is (decision 87), so the tool's automatic scale writes what `prepare` would use.

## Setup on the CPU (`commit_params`, `_commit_params_lf`)

In `crates/op/lens/src/lensfun/setup.rs`, `prepare`:

1. `has_been_set` false renders `defaults(image)` with the method kept; embedded metadata without corrections becomes Lensfun (`_get_method`).
2. **The camera:** `FindCamerasExt(NULL, camera, 0)`, by model alone, its first. With one, the crop factor is its. Without one, there is no correction: `d->crop` stays 0, and `_process_lf` copies.
3. **The lens:** `FindLenses(camera, NULL, lens, 0)`, its first, copied; with TCA override, its TCA replaced. Without a lens, or a lens with no maker, there is no correction.
4. **The interpolated calibrations** at `focal`, `aperture`, `distance`, and the callbacks `Initialize` would add, as data: which maps are on, in which order, their models and terms.
5. **NaN checks** (`do_nan_checks`): on unless the target is rectilinear or equals the lens's type.
6. **The modifier's constants** at the pipe's scale, from `s · W` and `s · H` truncated.
7. **The column table:** lensfun starts each output row at `x₀ = roi_out.x · NormScale − CenterX` and adds `NormScale` once per pixel (`ApplySubpixelGeometryDistortion`'s `x += NormScale`), in f32. Across a row that drifts from `x₀ + i · NormScale`:

   | Image | Most drift across a row |
   | --- | --- |
   | 5472 × 3648 | 0.055 px |
   | 6000 × 4000 | 0.119 px |
   | 9504 × 6336 | 0.252 px |

   These are f32 emulated on the CPU. `prepare` computes the sequence once in f32 from the untiled output requirement's first column (the bounds' output side, `ImageContext::output_region` of the untiled plan). The kernel reads it from a storage buffer by absolute column, so every tile and pipe sees darktable's untiled values. The table is one f32 a column: 38 KB at 9504 columns. `y` is computed per row directly, as darktable calls lensfun one row at a time.
8. **The corrections done:** `_modflags_from_lensfun_mods` of what `Initialize` added, through the same hook as the embedded method's (lens.md, The corrections done).

## Per pixel (`process`, `_process_lf`)

At the pipe's scale, in one pass, `lensfun_main` in `crates/op/lens/slang/lensfun.slang`, beside the embedded method's `main` (decision 25's one-pass rule):

1. **Nothing to do** (no lens, no maker or no crop factor): the output is the input region copied, after the manual vignette's gain.
2. **Correct** (`inverse` false), for each output pixel `(X, Y)` and each channel:
   - `x` from the column table, `y = Y · NormScale − CenterY`;
   - the coordinate maps on, in priority order (scale, the one or two projection maps, distortion), the same for the three channels;
   - TCA on red and blue;
   - back to pixels; a channel whose position the projection's domain makes invalid (NaN in lensfun) is written 0 where NaN checks are on;
   - otherwise each coordinate minus the input region's origin, clamped to `[0, width − 1]` and `[0, height − 1]` of the bounds. With NaN checks off, a NaN position is clamped to the last column and row, as `fminf` returns its other operand;
   - each tap of the warp interpolator reads `max(0, I · (1 + g) · (1 / c))`:
     - `I` is the input pixel;
     - `g` is the manual vignette's gain at that pixel ([lens.md](lens.md#per-pixel-process-_process_md), step 1);
     - `c` is lensfun's vignetting at that pixel, where vignetting is on.

     Each multiplication is rounded as darktable's buffers round it, and the clamp follows lensfun's `clampd`. Without vignetting, the tap is `I · (1 + g)`, unclamped.
   - Alpha is sampled at green's position. darktable writes alpha only for its mask view and leaves it unwritten otherwise; the golden cases compare RGB.
3. **Distort** (`inverse` true), for each output pixel:
   - the positions as in step 2 through the reverse maps (distortion's and TCA's Newton inverses in f32, the scale last);
   - each channel sampled from the manually vignetted input;
   - then the output multiplied by `c` at the output pixel, clamped below at 0, where vignetting is on.

**Domains instead of NaN checks.** A kernel must not test for NaN (rule 25). Each projection map in Slang returns its position and a flag, false exactly where lensfun's arithmetic gives NaN: a square root or `asin` of a value outside its domain, an `atan2` of (0, 0) where it matters. NaN checks use the flag. A CPU test restates each map in f32 with lensfun's NaNs and holds the flag to `is_nan` on a grid for every pair of types.

**Distort's Newton inverses** run in f32, where lensfun's run in double; both stop at a residual of 10⁻⁵. Their difference is measured with the cases (Precision).

## Geometry (`modify_roi_in`, `distort_transform`, `distort_backtransform`)

**`_modify_roi_in_lf`**, the input region, at the pipe's scale:

1. The output region's four edges, one pixel at a time, through `ApplySubpixelGeometryDistortion` with every correction the parameters ask for (`LF_MODIFY_ALL` as the filter), all three channels.
2. The bounding box of the finite results. A bound that is not finite or falls outside the image is replaced: `xm` by 0, `xM` by `orig_w`, `ym` by 0, `yM` by `orig_h`. `xM` must lie in `[1, orig_w)` to stand.
3. `x = max(0, xm − iw)`, `width = min(orig_w − x, xM − x + iw)`, `y` and `height` likewise, with `iw` the interpolator's width (2 for bicubic), each truncated to an integer. This method's margin is one width; the embedded method's is two.
4. Clamped: `x` to `[0, ⌊orig_w − 2⌋]`, `width` to `[1, ⌈orig_w⌉ − x]`, `y` and `height` likewise.

The sweep runs on the CPU, where NaN can be tested. Sweeping only the edges assumes each map keeps rays from the centre in order, as the embedded method's does. A fisheye-to-rectilinear conversion can fold. The tile test below holds the region on every case's maps.

**`_distort_backtransform_lf`** (an output point to the input, at full resolution): green's position through the forward maps, `W × H` at full resolution, every correction but TCA on a monochrome image. **`_distort_transform_lf`** (input to output) builds the modifier with `reverse` flipped and does the same. Each returns false, no change, where there is no lens.

**What it needs from the engine** is what the embedded method needs ([lens.md](lens.md#what-the-operation-needs-from-the-engines-geometry)): `Operation::geometry` with the identity extent, `input_region` as above, `forward` and `backward`, and `Geometry::tile_region` with the bounds. It adds one storage buffer, the column table. A drag of `scale`, `focal`, `target_geom`, the mode or the TCA override re-plans, since each moves the region. `aperture` and `distance` move only vignetting and do not.

## Neighbourhood and scale

- **Neighbourhood:** a gather of 4 × 4 taps per channel at each warped position, anywhere in the input region.
- **Scale:** the modifier is built at the pipe's scale from `s · W` truncated, and lensfun's coordinates are normalised to it, so each pipe computes darktable's export at its scale. The column table is computed for each plan.
- **Tile overlap:** none fixed; a tile's region comes from `tile_region` with the bounds.

## Precision and special values

- **f32 as lensfun.** lensfun's forward maps are f32, with `sqrt` and the projections' trigonometry from libm (some in double, as C++ overloads pick them). The kernel's are fp32 and the GPU's: positions differ in the last bits, more in the projection maps. Homebrew's lensfun is built with clang's default `-ffp-contract=on`, which fuses multiply-adds on arm64, and Slang's output may fuse others. The cases measure the effect.
- **Newton in double** (distort mode, the automatic scale): the automatic scale is CPU code and keeps double. The kernel's inverses run in fp32 (rule 25).
- **The row drift** is reproduced by the column table; vignetting's own drift is not (The models).
- **NaN and infinity:** inputs are finite at the operation's boundary. Positions that would be NaN are handled by the domain flags. Huge positions (`1.6e16`) are clamped to the bounds.
- **Negative input:** with vignetting on, every tap is clamped at 0, as lensfun's buffer is (correct mode); in distort mode the output is clamped. Without vignetting, negatives pass through.
- **The setup's guards** are darktable's and lensfun's: a `poly3` inverse with `k₁ = 0` and a linear TCA inverse with a zero term add no callback, and vignetting farther than 1 adds none.

## CPU and OpenCL differences in darktable

- `_process_cl_lf` asks lensfun for every pixel's three positions on the CPU and uploads them, about 1.4 GB a render at 60 MP (dependencies.md). It also computes the vignetting gains on the CPU into a buffer the `lens_vignette` kernel multiplies by. The positions and gains are lensfun's either way.
- Its distortion kernels write 0 for a non-finite position under `do_nan_checks`, as the CPU path does.
- The references are rendered on the CPU (`--disable-opencl`).

## Deliberate differences

1. **The database is built in** (decision 165): Apertrust reads only its own pinned copy, never a system database, update folder or a person's lensfun folder. darktable on Linux reads the system's and the person's. Every computer with the same build renders the same lens the same way.
2. **Vignetting's `r²` computed per pixel,** not stepped along a row: at most 7.4·10⁻⁵ of the gain.
3. **Distort mode's Newton in fp32** where lensfun's is in double.
4. **Case folding for names** restated, held to GLib's on the database's names; a name outside them may fold differently in a rare character.
5. **The lens name from rawler** (The lens's identity): where it differs from Exiv2's, the defaults can choose another lens or none, as the corpus test lists. An edit's stored `camera` and `lens` are used as they are, so an imported darktable edit with `has_been_set` true renders the lens darktable chose.

## Tool binding notes

The Lens correction tool's page is written separately (`docs/tools/`). This method needs from the operation:

- **The parameters** above, bound one owner each (decision 29).
- **The lists** for the camera and the lens, which the tool cannot build: `apertrust-tools` reaches no operation crate (the root `Cargo.toml`'s `[workspace.metadata.crate-deps]`). A new hook, `Operation::text_choices(param, params, image)`, returns a text parameter's choices for its tool (planned, decision 165), and the session reports them with the tool's state:
  - `camera`: every camera of the database, maker and model, or those `FindCamerasExt` finds for the default model, darktable's "find camera";
  - `lens`: the lenses for the chosen camera by `FindLenses(camera, NULL, name, LF_SEARCH_SORT_AND_UNIQUIFY)`, with no name for the whole list (darktable's lens menu) or the default lens's (its "find lens");
  - with each lens, the values its focal length and aperture lists offer: its focal range and calibrated focal lengths, and its minimum aperture, as `_lens_set` fills darktable's lists.
- **The automatic scale:** `computed("lensfun_autoscale")`.
- **What went wrong:** camera not found, lens not found, or a correction asked for that the lens has no calibration for (the corrections done).

## Gradients

No slot (decision 11). The embedded method's four fine-tunes are not read by this method, so their derivatives are 0 under it; `lens_forward_diff` and `lens_backward` return 0 for the Lensfun method, and a test holds that to finite differences. The kernel stays differentiable-friendly. `scale`, `focal`, `tca_r` and `tca_b` could become slots if an optimiser needs them, each a decision of its own.

## Test plan

### Golden cases

Sidecars as the embedded method's: colorin set to the linear Rec2020 input profile, the operations after lens disabled where they do not commute (lens.md, Golden cases).

| Case | Raw | What it holds |
| --- | --- | --- |
| `lensfun-rx100` | test 0096, `hlrecovery.arw` | version 5 with `modified` 0, so the defaults: the DSC-RX100M3, a fixed lens found with an empty name ("DSC-RX100 III & compatibles", crop 2.73), 8.8 mm f/5.6, distance 1000; `ptlens` and TCA `poly3` |
| `lensfun-40d` | test 0151, `mire1.cr2` | version 9, `has_been_set` true: Canon EOS 40D, Canon EF 100mm f/2.8 Macro USM, 100 mm f/8, 3.32 m, every correction, scale 1.00347; `ptlens`, TCA `poly3`, vignetting interpolated over distance |
| `lensfun-40d-defaults` | test 0097's lens entry alone, `mire1.cr2` | version 6, `has_been_set` false: the defaults from the EXIF. Exiv2 names the lens "Canon EF 100mm f/2.8 Macro USM", and Canon's maker note gives 3.32 m; this case holds Apertrust's EXIF to that |
| `lensfun-poly3` | `mire1.cr2` | Canon EF 50mm f/1.8 at 50 mm f/8: distortion `poly3` |
| `lensfun-tca-override` | `mire1.cr2` | the EF 100mm with TCA override 1.0005 and 0.9995: TCA `linear` |
| `lensfun-fisheye` | `mire1.cr2` | Canon EF 8-15mm f/4L Fisheye USM at 15 mm, equisolid to rectilinear |
| `lensfun-to-fisheye` | `mire1.cr2` | the EF 100mm, rectilinear to fisheye, with NaN checks on |
| `lensfun-distort` | `mire1.cr2` | the EF 100mm in distort mode |
| `lensfun-scale` | `mire1.cr2` | the EF 100mm with only distortion, scale 0.9 |

- Tests 0097 and 0103 enable lens with `has_been_set` false; the sigmoid and almost-all cases already render them once the operation is ported.
- `poly5` is in 5 of the database's 6,320 distortion calibrations, none on a test raw's mount; it is held by the CPU restatement alone.
- A corpus case joins once the lookup's corpus test (Slices, 13) names a raw whose lens has calibrations of its own.
- **The database darktable reads:** the harness runs darktable-cli with `XDG_DATA_HOME` pointing at an empty folder, so no user update folder is read. It refuses to render a Lensfun case where Homebrew's lensfun 0.3.4 data folder or `/var/lib/lensfun-updates` exists, naming the folder, so the reference reads its package's database alone, the copy in `data/lensfun/`. It checks the package's `timestamp.txt` against `data/lensfun/timestamp.txt`.
- **Tolerance:** `Tolerance::DARKTABLE`, unless a measurement argues otherwise.

### Other tests

- **The database:** each file's SHA-256 against `data/README.md`'s; 1,057 cameras and 1,569 lenses read; a sample of entries field by field against the XML; the parse time on the M4 reported.
- **The lookup:** for every camera model in the database, `FindCamerasExt`'s first; for every lens name in the database and every corpus raw's EXIF name, `FindLenses`' list in order. Both against lensfun 0.3.4's own results, dumped once by the development-only helper (Slices, 12) and committed as text beside the test.
- **The corpus identity** (Slices, 13): rawler's names against darktable's, lens by lens, the differences listed.
- **Interpolation:** each model's terms at focal lengths between, on, below and above the calibrations, against a restatement in f32, and vignetting over `(f, a, d)` grids, against lensfun's values dumped with the lookup's.
- **The maps:** every distortion, TCA and projection map against a CPU restatement in f32 on a grid; the domain flags against NaN; `backward` against the kernel's green positions with the column table; `forward` then `backward` within 0.5 pixels where both exist; `input_region` against `_modify_roi_in_lf`.
- **Tiles:** a tile's region holds every tap clamped to the bounds and lies inside them, for every case's maps and tile grids off the workgroup grid; a tiled export equals the untiled one bit for bit.
- **Invariants:** no lens or no camera copies the input; flags none and scale 1 with the manual vignette off is the identity bit for bit; finite output for zero, negative and very bright input in both modes.
- **Gradients:** `gradient` exits 0 on every case, the Lensfun method's derivatives 0.

## Slices

The Lensfun method's build tasks, after the embedded method's ten ([lens.md](lens.md#slices)), in order, each one deliverable reviewed before the next. The operation crate, its kernel module, the interpolator's single-channel sample and the manual vignette all exist by then.

```mermaid
flowchart TD
    e10["10. Manual vignette (embedded slices)"] --> t11["11. Database and reader"]
    t11 --> t12["12. Lookup"]
    t12 --> t13["13. The lens's identity"]
    t12 --> t14["14. Interpolation and the modifier"]
    t13 --> t15["15. Defaults and schema 2"]
    t14 --> t15
    t15 --> t16["16. Kernel: correct mode"]
    t16 --> t17["17. Golden cases"]
    t17 --> t18["18. Projections"]
    t18 --> t19["19. Distort mode"]
    t19 --> t20["20. Lists for the tool"]
```

11. **The database and its reader.** `data/lensfun/` with the 57 files and `COPYING` (CC BY-SA 3.0), `data/README.md`'s rows, `licences/` and `CREDITS.md` naming lensfun's database and its contributors. `crates/op/lens/src/lensfun/{mod.rs, database.rs}`: the quick-xml reader, the sorted lists and their comparators, the embedding, a lazy parse. Tests: hashes, counts, sample entries, parse time. Out of scope: the lookup. Waits on the licence answer (decision 165).
12. **The lookup.** `crates/op/lens/src/lensfun/{strings.rs, name.rs, lookup.rs}`: `_lf_strcmp`, `_lf_mlstrcmp`, `lfFuzzyStrCmp`, `GuessParameters`' three patterns, `FindCamerasExt`, `FindLenses` with mounts and scores. A dump of lensfun 0.3.4's results by `lenstool` for the tests, its script in `tools/` (it runs Homebrew's lensfun on a developer's machine and is never built into Apertrust). Out of scope: EXIF.
13. **The lens's identity.** `ExifLens` in `crates/plugin/src/image.rs`, filled by the engine from `apertrust-raw`. The focus distance from Canon's, Nikon's, Olympus's and Sony's maker notes and Panasonic's lens type through `crates/raw/src/tags.rs`, where rawler's parsers reach them. The corpus test of the lookup's choices from rawler's names against darktable's. Files: `crates/raw/src/{exif.rs, tags.rs}`, `crates/raw/tests/`, `crates/plugin/src/image.rs`, `crates/engine/src/raw.rs`, this spec's results. Out of scope: defaults.
14. **Interpolation and the modifier.** `crates/op/lens/src/lensfun/{interpolate.rs, modifier.rs}`: the three interpolations, the real focal length, the modifier's constants, every map's CPU restatement in f32 (forward, inverse, the twenty projections with their domain flags), the automatic scale, the column table, against lensfun's dumped values. Out of scope: the kernel.
15. **Defaults and schema version 2.** `defaults(image)` as `reload_defaults`, the schema's Lensfun fields and the migration from version 1, `ports/lens.rs`' versions 5, 6, 7 and 9, `computed("lensfun_autoscale")`, `prepare`'s `NotPorted` replaced for correct mode with no projection. Files: `crates/op/lens/src/{lib.rs, setup.rs, lensfun/setup.rs}`, `crates/golden/src/ports/lens.rs`.
16. **The kernel, correct mode.** `lensfun_main` with scale, distortion, TCA and vignetting at each tap through the column table and the bounds; `Geometry` for the method (`input_region`, `forward`, `backward`, `tile_region`); the generated WGSL; GPU tests of the maps, tiles and invariants; a timing at 26 and 61 MP on the M4. Files: `crates/op/lens/{slang/lensfun.slang, generated/lensfun.wgsl, src/geometry.rs, tests/*.rs}`. Out of scope: projections and distort mode, still `NotPorted`.
17. **Golden cases.** `lensfun-rx100`, `lensfun-40d`, `lensfun-40d-defaults`, `lensfun-poly3`, `lensfun-tca-override`, `lensfun-scale`; the harness's database checks and `XDG_DATA_HOME`; results into this spec. Files: `crates/golden/src/{cases.rs, darktable.rs, ports/lens.rs}`, `crates/golden/cases/lensfun-*.xmp`, this spec.
18. **Projections.** The twenty maps in Slang with their flags, NaN checks, `lensfun-fisheye` and `lensfun-to-fisheye`.
19. **Distort mode.** The reverse maps' Newton inverses in fp32, vignetting on the output, `lensfun-distort`.
20. **The lists for the tool.** `Operation::text_choices` in `apertrust-plugin`, the lens crate's answer for `camera` and `lens`, the session's report of them with the tool's state. Files: `crates/plugin/src/operation.rs`, `crates/op/lens/src/lib.rs`, the engine's session module for tool state, `docs/plugins.md`. Out of scope: the tool's rows, which its own tasks build.

**Later:** `distort_mask` for layers' masks (Phase 4); a database newer than the reference's, which moves with the reference release (decision 165).

## Open questions

1. **May the database be shipped?** lensfun's database is CC BY-SA 3.0, which is not on the list of licences compatible with GPLv3 (only BY-SA 4.0 is, one way). Shipped unmodified, as a separate work under its own licence and credited, it is an aggregate beside GPL code, as darktable's packages and Linux distributions ship it. Decision 165 recommends that, embedded in the binary; the maintainer approves it, with the port of lensfun's LGPL-3.0 code into GPL-3.0-or-later files that keep lensfun's copyright line. Slice 11 waits on the answer.
2. **A person's own lens profiles.** darktable on Linux reads `~/.local/share/lensfun`, where people put profiles they calibrated; on macOS it does not. A folder of a person's own profiles would make the same edit render differently on another computer. Offer it, and how the edit then says which profile it used, is a product question for after the first pass.
3. **Newer databases.** New lenses reach Apertrust only with a release that moves `data/lensfun/` forward, which also moves the golden references. Whether an update between releases is wanted, and how an edit keeps its rendering through one, is a product question.
