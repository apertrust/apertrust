# Port spec: lens correction (lens), Lensfun method

## Source

darktable 5.8.0, tag `release-5.8.0`, commit f3d053079a, ahead of the reference release (decisions 3 and 166), and lensfun 0.3.4, tag `v0.3.4`, commit 101c745e84, the library darktable 5.8.0's packages link. The reference is darktable's CPU path, which calls lensfun's plain C++ code on arm64 (its SSE paths are x86 only). darktable's line numbers are at its tag.

- **darktable's module:** `src/iop/lens.cc`: `_lenstype_to_lensfun_lenstype()` (335), `_modflags_to_lensfun_mods()` (360), `_modflags_from_lensfun_mods()` (371), `_shading_overcorrected()` (383), `_lenstype_from_lensfun_lenstype()` (405), `legacy_params()` (430), `_get_modifier()` (1012), `_get_autoscale_lf()` (1059), the grid (`_lens_grid_eval()` 1116, `_lens_grid_build()` 1151, `_lens_grid_row()` 1273, `_lens_grids()` 1333), `_process_lf()` (1396), `_tiling_callback_lf()` (1836), `_distort_transform_lf()` (1851), `_distort_backtransform_lf()` (1892), `_distort_mask_lf()` (1933), `_modify_roi_in_lf()` (2015), `_commit_params_lf()` (2123), `process()` (3358), `_get_method()` (3605), `commit_params()` (3624), `init_global()` (3699), `_lens_sanitize()` (3785), `reload_defaults()` (3816), `_camera_set()` (4095), `_camera_autosearch_clicked()` (4293), `_lens_set()` (4362), `_lens_menusearch_clicked()` (4641), `_lens_autosearch_clicked()` (4665), `_autoscale_pressed_lf()` (4693), `_display_errors()` (4705), `gui_changed()` (4744), `gui_update()` (5129).
- **darktable's EXIF:** `src/common/exif.cc`, `_exif_decode_exif_data()` (2244): the maker, the model, the lens's name, the focal length, the aperture, the focus distance and the crop factor that `reload_defaults` reads; `_check_shading_compensation()` (2095), the warning's flag ([lens.md](lens.md#what-darktable-reads-srccommonexifcc-srccommondng_opcodec)).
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

**What 5.8.0 changed from 5.6.2 for this method:**

- lensfun asked for single pixels on a coarse grid, refined until accurate, the pixels between interpolated, on the CPU and in OpenCL alike (5f7cdf1511 and its follow-ups; Per pixel);
- vignetting as a factor that multiplies the pixel, so no clamp at 0 (Per pixel);
- the warning "vignetting may be overcorrected" (c58886691b; The shading warning);
- the page usable when nothing is recognised (00f5274700): its controls stay sensitive, the camera and lens buttons show the EXIF's names, and the lens is searched for without a camera, on every mount (Tool binding notes);
- the camera and lens menus as popovers (075fabcfed), a GUI change only;
- the stored camera and lens names terminated before use, which only malformed edits reach.

## Status

**Specified (decisions 165 and 166); slices 11 to 18 and 23 built.** `apertrust-lensfun` (`crates/lensfun`) reads lensfun's database and searches it as lensfun 0.3.4 does (The lookup), interpolates a lens's calibrations at a photo's settings, and restates lensfun's modifier on the CPU: its constants, its callbacks as data, each map for one point and the automatic scale (The models); `apertrust-raw` reads the lens's identity and the shading flag, which the engine copies into the image context (The lens's identity); and `data/lensfun/` holds darktable 5.8.0's copy of it, credited. `apertrust-op-lens` reads it once from the package's resources, each file checked against the hash its build holds (`lensfun::database`), and every package carries it in its `lensfun/` folder (The database). The operation's defaults for a photo, its schema's Lensfun fields, the camera's and the lens's names among them as text parameters (decision 169), and the automatic scale are built (Defaults, Parameters). The render is built in correct mode, lensfun's twenty projection maps among its maps: the setup, both passes, their derivative entry points and the geometry (Setup on the CPU, Per pixel, Geometry). Eight golden cases hold it to darktable 5.8.0's render, darktable-cli reading the same database, and pass (Test plan, Golden results). Distort mode is not ported yet: `prepare` refuses it as `NotPorted`. It refuses the method where lensfun's database is unavailable as `NotPorted` too, to become `Unavailable` (decision 170, task 24, planned). It follows the embedded method's first ten build tasks ([lens.md](lens.md#slices)), which build the operation crate, its kernel and its manual vignette. Its own build tasks are listed under Slices: 11 to 20, 22 and 23.

**Where the code goes.** lensfun's library is ported into a crate of its own, `apertrust-lensfun` (`crates/lensfun`), with no dependency on any Apertrust crate, so it can later be published on its own (decision 165). `apertrust-op-lens` holds what joins it to Apertrust: reading the database from the package's resources folder, the defaults, `prepare`, the uniforms, the geometry and the tool's lists (`src/lensfun.rs` and its modules, the setup in `src/lensfun/setup.rs`, the maps in `src/geometry.rs`), and the kernel's passes. An operation has one kernel, whose derivative entry points the engine binds by its name (`lens_backward`, `lens_forward_diff`), so the passes are entry points of `slang/lens.slang`, generated into `generated/lens.wgsl`, and lensfun's maps a module beside it, `slang/common/lensfun.slang`.

**Why a spec of its own.** The embedded method's spec ([lens.md](lens.md)) is about 10,000 words. This method brings a second library to port, a database, a lookup and an EXIF reading of its own, and darktable's tests reach it through other cases. The two specs share one operation: its pipeline slot, its parameter table and versions, its interpolator, its manual vignette and its tool binding stay in `lens.md`, and this spec gives only what the Lensfun method adds.

## Purpose

The Lensfun method corrects distortion, transverse chromatic aberration (TCA) and vignetting from lensfun's database of lens calibrations, for any camera and lens the database knows, where the embedded method needs the raw to carry its own corrections. It can also convert the lens's projection (a fisheye to rectilinear, say), scale the result, and run backwards to add a lens's flaws instead of removing them.

Algorithmically:

- the setup finds the camera by its maker and model and the lens by its name, among the lenses whose mount fits the camera;
- it interpolates the lens's calibrations at the photo's focal length, and for vignetting at its aperture and distance too;
- every output pixel's position goes through lensfun's chain of coordinate maps (scale, projection, distortion, then TCA per channel) to a position in the input;
- each channel is sampled there by the warp interpolator, from the input multiplied by lensfun's vignetting factor and the manual vignette's gain in a pass before (correct mode).

```mermaid
flowchart LR
    exif["apertrust-raw's EXIF:<br/>maker, model, lens,<br/>focal, aperture, distance"] --> defaults["defaults(image):<br/>camera, lens, scale"]
    db["lensfun's database<br/>(data/lensfun/, beside the program)"] --> lookup["apertrust-lensfun:<br/>lookup: camera, lens"]
    defaults --> lookup
    params["Parameters:<br/>camera, lens, focal,<br/>aperture, distance, mode,<br/>geometry, scale, TCA"] --> lookup
    lookup --> interp["interpolated calibrations"]
    interp --> setup["prepare: the modifier's<br/>constants and callbacks"]
    setup --> vig["lensfun_vignette:<br/>manual vignette,<br/>lensfun's factor"]
    vig --> kernel["lensfun_main:<br/>chain of maps per channel,<br/>the warp"]
```

## The reference build's lensfun and database

- **lensfun 0.3.4.** darktable 5.8.0 refuses lensfun 0.3.95 and later at compile time (`lens.cc` 60, `#error Lensfun 0.3.95 and later development snapshots are not supported`), so every build uses 0.3.x. The macOS arm64 package bundles Homebrew's 0.3.4 (`Contents/Resources/lib/liblensfun.1.dylib`, current version 0.3.4). The Linux AppImage builds on Ubuntu's `liblensfun1`, 0.3.4, and Windows on MSYS2's lensfun.
- **Database version 1.** lensfun 0.3.4's `LF_MAX_DATABASE_VERSION` is 1. lensfun's own repository now writes version 2. Its converter (`tools/update_database/xml_converter.py`) makes version 1 from it by dropping the ACM models and moving the `real-focal` attribute into a `<real-focal-length>` element.
- **The snapshot.** darktable's packaging runs `lensfun-update-data` when it builds the package, which downloads the latest version 1 snapshot from lensfun's server. The macOS package copies it into `Contents/Resources/share/lensfun/version_1`.
  - In darktable 5.8.0's arm64 package that snapshot is 57 files: 56 XML files, every one `<lensdatabase version="1">`, and `timestamp.txt`, holding 1796670971, 7 December 2026.
  - Its XML files are 5,223,964 bytes together (541,948 gzipped), 1,062 `<camera>` and 1,582 `<lens>` entries.
  - Concatenated in name order they hash to SHA-256 bb512dd94fbb294cdbda6da40b0be6f68c3cadb9a6ca36ded74977d0b4c2e19d.
  - The Linux and Windows packages take whatever snapshot is current on their build day.
- **Where darktable loads it** (`init_global`):
  - On Linux and Windows, `lfDatabase::Load()` first. lensfun's `Load()` reads one of three folders by their timestamps: the system's (`/usr/share/lensfun/version_1`), the system's updates (`/var/lib/lensfun-updates/version_1`) or the user's updates (`~/.local/share/lensfun/updates/version_1`). It then also reads the user's own folder, `~/.local/share/lensfun`, where a person's own profiles go. darktable falls back to its own data folder only when that finds nothing.
  - On macOS, always its package's `version_1` folder, set as lensfun's `HomeDataDir` before `Load()`. `Load()` still reads the newest of Homebrew's compiled-in folder and the two update folders first, and the package's folder last.
  - A lens read twice keeps the later one: `AddLens` replaces an entry equal by maker, model and crop factor (`_lf_ptr_array_insert_unique` with `_lf_lens_compare`).
- **On the reference machine** (the M4), darktable-cli also loads Homebrew's lensfun 0.3.4 database of February 2022 and a user update folder before its own package's. A lens in both keeps the package's calibration. The golden harness therefore renders with the package's database alone (Test plan).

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

**The schema** (version 1, Apertrust's count, [lens.md](lens.md#parameters)): the fields above with darktable's names (decision 136), the choices named from darktable's descriptions:

- `inverse`: `correct`, `distort`;
- `target_geom`: `unknown`, `rectilinear`, `fisheye`, `panoramic`, `equirectangular`, `orthographic`, `stereographic`, `equisolid`, `thoby`. darktable's `unknown` (0) is kept for an imported edit but never offered by the tool: lensfun adds no projection map for an unknown target (The projection), where `rectilinear` would add one for a lens of another type, a fisheye's among them;
- `camera` and `lens` as text (decision 169), each `Kind::Text { default: "", max_bytes: 127 }`: at most 127 bytes of UTF-8, as darktable's `char[128]` without its terminator, and no control character. `defaults(image)` gives the photo's names. A name from a caller that is too long is refused; one from a saved edit is cut at the last character boundary within 127 bytes, as `lensfun::defaults::fixed` cuts the EXIF's with the same cut (`apertrust_plugin::text::cut`). Decoding darktable's entry, each name is read up to its first NUL.

The Lensfun fields are additions, so the version stays 1 (decision 43). An edit saved before them holds none, and the plan resolves each over `defaults(image)`, so it renders as it did: its method is never Lensfun, since Lensfun was not offered.

**Built** (`crates/op/lens/src/lib.rs`): the schema with every field above, still version 1. `defaults(image)` writes the photo's names (`lensfun::defaults::Defaults`), each ended before a control character, which the EXIF can hold and a text parameter cannot, and the automatic scale searches by the parameters' names, so a stored name is the one searched for. `crop`, `focal`, `aperture` and `distance` take any finite float, as darktable's introspection gives a `float` without `$MIN` and `$MAX` (`-G_MAXFLOAT` to `G_MAXFLOAT`). Lens Correction owns every Lensfun field and holds them at the operation's values for the photo (`ProcessingTool::fixed`), the names the photo's, until its Lensfun rows are built. An edit saved before them holds none of them, so the plan resolves each over `defaults(image)`, and its passes read none of them: a test holds that it renders the same whatever they are (`an_edit_saved_before_the_lensfun_fields_takes_them_from_the_defaults_and_renders_as_before`).

## Parameter versions

`lens.md`'s table holds every version's migration (Parameter versions). For this method:

- **Versions 2 to 5** store lensfun's own `modify_flags` bits and lens type. `legacy_params` turns them into darktable's: `_modflags_from_lensfun_mods` keeps distortion, TCA and vignetting, and drops geometry and scale, which darktable always asks for. Test 0096's 59 is TCA, vignetting, distortion, geometry and scale, so all three corrections.
- **Version 2** stores `tca_r` and `tca_b` swapped; the migration swaps them back.
- **Versions 2 and 3** migrate set (`has_been_set` true); **versions 4 to 6** with `modified` 0, and 7 and 8 always, migrate to `has_been_set` false. `commit_params` then renders `reload_defaults`' values with the history's method (Defaults).
- **Version 8's** migration does not copy `md_version`, which its calloc leaves 0, version 1; `has_been_set` false makes it unread.
- **darktable's four tests** that enable the method are all unset: 0096 (version 5, `modified` 0), 0097 (version 6, `modified` 0), 0103 (version 7) and 0151 (version 9, `has_been_set` 0). So each renders the defaults darktable finds for its raw, the stored camera, lens and values unread.

**Built** (`crates/golden/src/ports/lens.rs`): `ports/lens.rs` decodes every version `legacy_params` migrates, 2 to 10, as it migrates them: lensfun's bits through `_modflags_from_lensfun_mods`, its lens type through `_lenstype_from_lensfun_lenstype`, version 2's TCA swapped and its 52-byte names. An entry not set holds only its method, and the plan resolves the rest over `defaults(image)`, as darktable does. A set entry holds its Lensfun numbers, choices and names beside the rest, a set Lensfun entry's too. Each name is read up to its first NUL as UTF-8 and cut to 127 bytes; bytes that are not UTF-8, or a control character, refuse the entry, naming the field. Tests hold the arithmetic, test 0096's 59 among it, each version's fields at their darktable offsets, the four tests' entries, test 0151's set with its names, and the names' reading and refusals.

## The lens's identity

`reload_defaults` reads seven values darktable takes from the EXIF through Exiv2 (`_exif_decode_exif_data`). Apertrust reads them in `apertrust-raw` over rawler (`crates/raw/src/exif.rs`, `tags.rs`; decision 5 keeps Exiv2 out), and the engine copies them into the image context (`crates/engine/src/raw.rs`): the focal length and the crop factor as `Camera::focal_length` and `Camera::crop_factor`, which other operations read too, and the rest as `Camera::exif_lens` (`ExifLens`, `crates/plugin/src/image.rs`):

| Value | darktable (Exiv2) | Apertrust (rawler) |
| --- | --- | --- |
| Maker | `Exif.Image.Make` as written | `Exif::make_written`, the same |
| Model | `Exif.Image.Model` as written | `Exif::model_written`, the same |
| Lens | Canon's LensType or LensModel, Pentax's, Panasonic's and Olympus's lens types, Nikon's lens id, then `Exiv2::lensName()`, LensModel as the last resort; with darktable's renamings ([variables.md](variables.md#the-exif-fields)) | Panasonic's LensType where its maker note holds one, even empty, as darktable's chain takes it; else rawler's name from the lens ids it resolves in maker notes, else LensModel; with darktable's renamings, the Sigma prefix by LensMake as written |
| Focal length | `Exiv2::focalLength` | the same tags, as far as rawler reads them |
| Aperture | FNumber, else ApertureValue | the same |
| Focus distance | Nikon's lens data, Olympus's and Canon's maker notes, `subjectDistance`, Sony's FocusPosition2 | in darktable's order through `tags.rs`: Olympus's FocusInfo FocusDistance, Canon's FileInfo FocusDistanceUpper and Lower (an upper of 0 or less giving 0), else its ShotInfo SubjectDistance; then SubjectDistance; then Sony's enciphered tag 0x9402 FocusPosition2 with FocalLengthIn35mmFilm. Nikon's lens data is enciphered, and rawler deciphers it only inside its private NEF parser, so it is left absent |
| Crop factor | from the 35 mm focal length, the focal plane resolution or darktable's table | `Exif::crop_factor`, darktable's arithmetic (`cropfactors.rs`) |

**What is lost, and why it matters less than it seems.** Most of the names that differ from darktable's (variables.md, The EXIF fields) differ by Exiv2's maker prefix: "Canon EF 50mm f/1.4 USM" where rawler says "EF 50mm f/1.4 USM". The lookup does not need it:

- darktable searches lenses with the maker unset (`FindLenses(camera, NULL, lens)`);
- lensfun's fuzzy match without `LF_SEARCH_LOOSE` asks that every word of the searched name be in the database's name, not the reverse. The database names lenses with their maker ("Canon EF 50mm f/1.4 USM"), so rawler's shorter name matches the same entry;
- the words are split by character class, so "EF100mm" (Canon's LensModel) reads as "ef", "100", "mm", as "EF 100mm" does.

The score of a match is `200 × words matched / (words searched + words in the entry)`, so a shorter name scores lower. Where two entries tie or swap places, the lens chosen could differ from darktable's; on the corpus none does.

**The measure** is the corpus test `crates/raw/tests/identity.rs`, run with the raw corpus. For every corpus raw darktable-cli 5.8.0 exports, it runs the lookup as `reload_defaults` does (the name cut by `_lens_sanitize`, the first camera `FindCamerasExt` finds, `FindLenses` on it, a fixed-lens camera's retry and shortest model) on Apertrust's names and on the `$(EXIF.LENS)` darktable-cli gives, `tests/corpus/identity-darktable.txt`, and compares the camera and lens chosen. They agree on every raw but five:

- the 5D Mark II's sRAW: rawler gives no name, so every EF lens matches and the first is taken, the Canon EF 100-300mm f/4.5-5.6 USM, where Exiv2's "Unknown Lens (169)" finds none;
- the 5D Mark IV: LensModel's "24-70mm" chooses the Canon EF 24-70mm f/2.8L USM, where Exiv2's two candidate names joined by "*OR*" find none;
- the K-1 Mark II: Pentax's LensType is an id that needs Exiv2's table, which is not ported, so no name, and the mount's first lens, the HD Pentax-D FA 21mm, where darktable's name chooses the 24-70mm;
- the K-3 Mark III: rawler names the Sigma 18-200mm, which chooses it, where Exiv2's "Unknown (0x0821)" finds none;
- the NX1: rawler's name, darktable's "NX 16-50mm F2-2.8 S" and two words more, has words the database's name lacks and finds none, where darktable's chooses the Samsung NX 16-50mm f/2-2.8 S.

The GH6's lens is its maker note's LensType, which chooses darktable's lens. A fixed-lens camera's empty name finds its own lens, as darktable means it to (the X100VI, the RX100 III). The S5M2, the ILCE-1 and the EOS M50 find no lens from either name.

**The focus distance**, which only vignetting reads and only where a lens has calibrations at several distances, is darktable-cli's `$(EXIF.FOCUS.DISTANCE)` to two decimals on every corpus raw it exports but seven: the six Nikons, whose lens data is out of reach, and `bayer4.crw`, a CRW, whose maker note has no TIFF structure for `tags.rs` to read. Without a distance it is 1000 m, darktable's own fallback.

**The shading flag** is `_check_shading_compensation`'s rule: Panasonic's maker-note tag 0x008a, else Olympus's CameraSettings 0x050c, on where it holds one value and that value is 1. A Panasonic raw's maker note is in the JPEG its RW2 embeds, after a 12-byte header that rawler's `parse_makernote` does not skip, so `tags.rs` reads it by its offset. The corpus test holds it to Exiv2 0.28.9's dump of both tags, `tests/corpus/shading-exiv2.txt`, the version darktable 5.8.0's macOS package bundles: on for the two DC-S5M2 raws alone, off for the GH6, the OM-1 Mark II and the E-M1 Mark III, which carry the tag at 0.

**What the person does then.** Where the lookup finds no camera or no lens, the operation makes no Lensfun correction and says so, as darktable's "camera/lens not found" does. The tool reports it (decision 30; rule 20). The person picks the camera and the lens by hand from the database's lists, as in darktable's module (Tool binding notes); in 5.8.0 a lens is searched for by its name on every mount where the camera is unknown. A pick is stored in the edit's `camera` and `lens` and never depends on the EXIF again. A correction still needs a camera the database knows: `_commit_params_lf` takes the crop factor from it, and without one `_process_lf` copies, whatever lens is picked. darktable 5.8.0's message says scale, target geometry and the TCA override work without a profile; in its render they do not, and the tool does not claim it (rule 20).

## Defaults (`reload_defaults`)

`Operation::defaults(image)` computes, from `ExifLens` and the database:

1. `lens` = `_lens_sanitize(lens name)`: cut before the first " or " or " (", unless that is at the very start, where the name is kept whole even if the other comes later.
2. `camera` = the model; `crop` = the EXIF's crop factor; `aperture`, `focal` from the EXIF; `scale` 1; `modify_flags` all, or distortion and vignetting on a monochrome image; `distance` the EXIF's, or 1000 where it is 0; `target_geom` rectilinear.
3. Where the maker or the model is set: the cameras `FindCamerasExt(maker, model, 0)`. darktable truncates the model at its second space into a local `model` and then never uses it; the port does not truncate.
4. With a camera, its first:
   - the lenses `FindLenses(camera, NULL, lens, 0)`;
   - where none is found and the camera's mount starts with a lower-case letter (a fixed-lens camera), the lens is cleared and searched again with no name;
   - where the lens is then empty on a fixed-lens camera, it becomes the found lens with the shortest model name, the first of equal length;
   - `target_geom` becomes the chosen lens's type, the first found's where the lens has a name or the camera an interchangeable lens: so with no name on an interchangeable-lens camera, the mount's first lens's type, the name staying empty;
   - `crop` becomes the camera's crop factor, and `scale` the automatic scale (The automatic scale) for the lens's name, 1 where it is empty.
5. `method` is `embedded_metadata` where the image carries corrections, else `lensfun` (decision 165 keeps darktable's choice), whatever the lookup found.

The automatic scale here is `_get_autoscale_lf` for the defaults: the first lens a second `FindLenses(camera, NULL, lens, 0)` finds by the final name, which for a fixed lens's shortest name need not be the lens chosen, with the corrections the defaults ask for, `_modflags_to_lensfun_mods(modify_flags)` (all three, or distortion and vignetting on a monochrome image, with the geometry and the scale) within `LF_MODIFY_ALL`, the target the defaults' and correct mode, at the full-resolution input size `W × H`, darktable's `p_width × p_height`, `ImageContext::width × height`.

**Without the database** (`lensfun::database` unavailable), the defaults are those darktable gives when no camera is found: the EXIF's names, crop factor, focal length, aperture and distance, scale 1, rectilinear, and the method as above. darktable never runs without one: `init_global` always makes an `lfDatabase`, empty where `Load` fails, which finds no camera, so its early return for no database is never taken.

**Built** (`crates/op/lens/src/lensfun/defaults.rs`): `reload_defaults(database, image)`, `sanitize`, `fixed` (ended before a control character, then the text parameters' cut to 127 bytes on a character's boundary), `autoscale` and `lensfun_mods`; `defaults(image)` in `src/lib.rs` writes them into the schema's values with the method. Held to lensfun 0.3.4's answers by `src/lensfun/defaults/tests.rs`: `tools/lensfun-dump/`'s `defaults` command restates `reload_defaults`, `_lens_sanitize` and `_get_autoscale_lf` from the tag in C++ over Homebrew's lensfun 0.3.4 and writes, for the 25 photos of `crates/op/lens/tests/fixtures/defaults.tsv`, the camera found, the lens, the target geometry, the crop factor, the corrections, the distance and the automatic scale with the lens it is computed for (`defaults.txt`). The port gives the same for all 25, the scale bit for bit: an interchangeable-lens camera with rawler's lens name, Exiv2's, portrait, a name cut by " or " and " (", names starting with them, a fisheye, no name, a name that finds none; a fixed-lens camera with no name, a name that finds none and its own lens's name; the Ricoh Caplio GX's two lenses of the shortest name's length; a fixed fisheye; no distance; monochrome; the maker alone, the model alone, neither, and an unknown camera. On the M4 a release build's `defaults(image)` takes about 0.3 ms on the table's photos, at most 1.2 ms, the database already read; the plan asks for it once per instance it plans.

## The database

**Where it is:** `data/lensfun/`, the 56 XML files and `timestamp.txt` of darktable 5.8.0's macOS arm64 package, unchanged, with the Creative Commons BY-SA 3.0 legal code beside them (decisions 45 and 165). Each package carries the same files, unmodified, in a `lensfun/` folder of its resources, beside `package-kind`: `Contents/Resources/lensfun/` on macOS, `lensfun\` beside `apertrust.exe` on Windows, `share/<name>/lensfun/` of the prefix on Linux, the APK's assets on Android ([packaging.md](../packaging.md#the-packages)). A build run from the repository, `cargo run`, the tests and the golden harness among them, reads `data/lensfun/` itself. `apertrust-base`'s `folders::resources` finds the folder, its platform part in base's `platform` module (decision 164): the package's resources folder where it holds `package-kind` (`folders::package_resources`, where the app reads its package's kind too), else the repository's `data/`. The Android app's assets are no folder, and nothing reads them yet, so on Android the database is unavailable, saying so.

**Why files, not embedded:** the database is CC BY-SA 3.0, which is not on the list of licences compatible with GPLv3 (only BY-SA 4.0 is, one way). Shipped unmodified, as a separate work under its own licence and credited, in files beside the program and read at run time, it stays an aggregate beside the GPL code rather than part of a combined work with it. darktable's packages do the same: its Windows package installs lensfun's `share/lensfun/version_1` (`cmake/windows-macros.cmake`), its macOS bundle copies Homebrew's `share/lensfun` (`packaging/macosx/3_make_hb_darktable_package.sh`), `src/iop/lens.cc` loads it at run time, and Linux distributions ship it as a package of its own. It is the one exception to decision 45.

**Held to the build:** `apertrust-op-lens`'s build script writes each XML file's name and SHA-256 from `data/lensfun/` into a table the crate compiles in (`lensfun::FILES`, 56 rows in name order); the binary holds no file's contents. On first use, `lensfun::database` (`src/lensfun.rs`) reads each listed file from the resources folder's `lensfun/`, checks its hash and hands the bytes to `apertrust_lensfun::Database::from_files`, once, shared from then on. A file the table does not list is never read, `timestamp.txt` and `COPYING` among them. A file missing or changed makes the database unavailable (`lensfun::Unavailable`, naming the file), and stays so for the run; so does no resources folder, as on Android, which reads no assets yet. The method then makes no Lensfun correction and its `prepare` refuses, so the CLI and the MCP server report an error, never a render that succeeded (AGENTS.md rule 20). Today the refusal is `NotPorted`, "lens: the Lensfun method without lensfun's database is not ported yet", which is wrong: the method is ported. Planned (decision 170, task 24): `PrepareError::Unavailable { operation: "lens", what: "the Lensfun method", why }`, `why` the `lensfun::Unavailable`'s text, so they say "lens: the Lensfun method cannot run: lensfun's database is unavailable: cannot read its file slr-nikon.xml in …: No such file or directory (os error 2)". With the tool's Lensfun rows (task 20 and the rows' own tasks, planned), the tool says why too. darktable renders the photo uncorrected instead, its empty database finding no camera; whether the app does so beside the tool's notice is decided with those rows, and the CLI and the MCP server refuse either way. So one build renders an edit the same on every computer, decision 45's reason. The embedded method reads nothing from the database. Nothing is downloaded, and no system database, lensfun update folder or person's lensfun folder is read.

**The reader** is `apertrust-lensfun`'s own, over quick-xml, in `crates/lensfun/src/database.rs` (decision 165). It is driven by events, as lensfun's GMarkup parser is, and restates `database.cpp`'s element handlers:

- `<lensdatabase version="1">`: a file of a version above 1, lensfun 0.3.4's `LF_MAX_DATABASE_VERSION`, or below 0, its `LF_MIN_DATABASE_VERSION`, is refused, as lensfun refuses it; a file with no version reads as version 0, and is read;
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
    - `<crop mode left right top bottom>`, `<field_of_view focal fov>` (lensfun 0.3.4's spelling: `<field-of-view>` is an unknown element there, so an error) and `<real-focal-length focal real-focal>`.

Numbers are read as C's `atof` reads them in the C locale: the longest leading prefix `strtod` takes, hexadecimal, `inf` and `nan` included, 0 where there is none, rounded from double to float where lensfun stores a float. Text arrives as GMarkup delivers it, once at each `<` inside the root, entities and line ends replaced, and lensfun strips its leading space, tab, newline and carriage return; trailing white space stays. A `lang` attribute holds only until the next text. Each camera and lens goes into its sorted list through a restatement of `_lf_ptr_array_insert_unique` and lensfun's comparators. So the lists keep lensfun's order, ties included, which decides the lookup's first match. `GuessParameters` fills a lens's focal and aperture range where the file gives none (below); lensfun calls it from `lfLens::Check` as each lens is read, so it is part of the reader, `crates/lensfun/src/name.rs` with it.

**Built:** `Database::from_files(files)` takes each file's name and bytes and reads them in the order given. darktable 5.8.0's copy reads as 52 mounts, 1,062 cameras and 1,582 lenses, in 38 to 39 ms on the M4 (Apple M4, macOS, a release build, the bytes already in memory; about 415 ms in a debug build). Read in either file order it gives the same lists, since no two entries of the copy compare equal. Its every field and its order were compared once, dumped as text, with lensfun 0.3.4's own reading of the same files (Homebrew's library), and were the same line for line, as were a set of malformed and edge-case files, each refused by both or read the same by both. A file lensfun refuses makes `from_files` refuse the whole database, naming the file, its line and column (Deliberate differences, 6).

## The lookup

**Strings** (`auxfun.cpp`):

- `_lf_strcmp`: ignores leading space, folds runs of white space to one, compares lower-cased characters, and ignores trailing space.
- `_lf_mlstrcmp`: `_lf_strcmp` against each language's variant, 0 on the first equal one.
- `lfFuzzyStrCmp::Split`, by C's character classes in the C locale, where a byte above 127 is an other character:
  - skips white space;
  - takes a word of digits and dots, a run of punctuation, or a run of other characters;
  - drops a word of one punctuation mark or one letter "f", but not "+" or "*";
  - case-folds each word (`g_utf8_casefold`) and keeps the words sorted (`strcmp`).
- `Compare(match)`: counts the pattern's words found in the match's sorted words, in one merge-like walk. With all words required, the default, it returns 0 as soon as a pattern word is missing. Otherwise it returns `score × 200 / (pattern words + match words)`, integer arithmetic. Against a multi-language string it takes the best variant, stopping at 100. A pattern or a match with no words scores 0.
- **Case folding** is GLib's: its lower case, `g_unichar_tolower`, then its 254 foldings that differ from it (`strings/casefold.rs`: "ß" to "ss", final sigma to sigma, "µ" to "μ", Cherokee's and the rest). GLib lower-cases only uppercase and titlecase letters, so the Roman numerals Ⅰ to Ⅿ and the circled letters Ⓐ to Ⓩ keep their case, where Rust's `to_lowercase` changes them; `_lf_strcmp` uses the same lower case. A test holds the lower case, the folding and GLib's white space for every code point to GLib 2.90.1's, dumped by the helper.

**Cameras** (`FindCamerasExt(maker, model, 0)`): every camera whose maker and model both match, each fuzzily with all words required (an empty one matching all), scored by the sum of the two scores. They are sorted by score, highest first, by `_lf_ptr_array_insert_sorted`, which places a tie by its binary search; the port restates it. With neither given, every camera matches at score 0, in the order those ties make.

**Lenses** (`FindLenses(camera, NULL, name, 0)`): a pattern lens with the name as its model, the camera's mount and crop factor, and `GuessParameters()`'s focal and aperture range from the name. Then each database lens is scored by `_lf_lens_compare_score`, which returns 0 (no match) on the first failing test:

- **Type:** a pattern of known type must equal the lens's; the pattern's is unknown here.
- **Crop factor:** 0 where the camera's is above 0.01 and below 0.96 times the calibration's. Otherwise 2, 4, 6, 8, 10, 5 or 3, as the camera's is at least 1.41, 1.31, 1.21, 1.11, 1.01, 1 or 0.96 times the lens's, and nothing below. The products are in double, lensfun's float times a double constant, so a camera's 1.41, a float just below it, scores 4 against a lens of 1.
- **Focal and aperture ranges, aspect ratio:** for each of the pattern's minimum and maximum focal lengths, minimum and maximum apertures and aspect ratio, where both are set: 0 if their ratio, a float, is at most 0.99 or at least 1.01, doubles, else 10 more. The pattern's maximum aperture and aspect ratio are 0 here, so only the name's numbers count.
- **Mount:** where the lens lists mounts and the pattern has a mount or compatible ones, the lens must have one of the pattern's (10 more), else one of the compatible mounts (9 more). The compatible mounts are the camera mount's `<compat>` list, one level deep and without the pattern's own, collected by `_lf_add_compat_mounts` in `_lf_strcmp`'s order. A fixed-lens camera's mount, in lower case, has no `<mount>` entry and so none. Mount names compare by `_lf_strcmp`. With no camera there is no mount test.
- **Maker:** where both are set, equal by `_lf_mlstrcmp` (10 more); darktable leaves the pattern's unset.
- **Model:** where both are set, the fuzzy score, all words required, times 4, divided by 10, at least 1.

Lenses scoring above 0 are sorted by score by the same sorted insert. darktable's render takes the first (`lens[0]`). Its menus search with `LF_SEARCH_SORT_AND_UNIQUIFY`: one entry for each name, sorted by focal range, aperture, maker and model (`_lf_compare_lens_details`). A later entry of the same name with a better score takes the earlier one's place in the list, which is not sorted again.

**With no camera** the pattern has no mount and no crop factor. A name then finds its matches on every mount. With no name as well, every lens scores 0 and the search finds nothing: darktable 5.8.0's lens menu for an unknown camera is empty, though its message says the lens button lists the whole database, and its find lens, with the EXIF's name, lists that name's matches (Tool binding notes).

**Built** (`crates/lensfun/src/{lookup.rs, strings.rs, sorted.rs}`): `Database::find_cameras_ext(maker, model, flags)`, `find_lenses(camera, maker, model, flags)` and `find_mount(name)`, each list of `Found` entries with lensfun's scores, `Search::LOOSE` and `Search::SORT_AND_UNIQUIFY` as lensfun's flags. Held to lensfun 0.3.4's own answers on the shipped database, written by the development-only helper `tools/lensfun-dump/` (decision 165) into `crates/lensfun/tests/fixtures/`:

- `lookup.txt`: 211 queries, every list entry for entry in lensfun's order with its scores, and each search's pattern. They are every corpus raw's maker and model as written with rawler's lens name, and Exiv2's where it differs, and darktable's test images; makers and models fuzzy, loose, translated, in odd case, spacing and punctuation, empty and missing; lenses on their own mount, a compatible one, a fixed-lens camera's and none; each crop factor band, its bound and just below it; the names' three patterns; makers by translation; single letters and punctuation; ties, among them every camera at score 0, and one name at two crop factors uniquified; darktable's menus.
- `names.txt`: `GuessParameters` on every lens model of the database alone, 1,582.
- `unicode.txt`: GLib's lower case, folding and white space, every code point that changes.

The port gives the same answer to every query. A change to a crop band's bound, a tie's place, the uniquifying's replacement or the crop factor's double arithmetic each makes the test fail, as tried by hand.

**The name's numbers** (`GuessParameters`, `_lf_parse_lens_name`): unless the name holds "adapter", "reducer", "booster", "extender" or "converter", lensfun's three POSIX patterns are tried in order: "18-55mm f/3.5-5.6", "1:3.5-5.6 18-55mm" and "3.5-5.6/18-55". The first match fills the minimum and maximum focal and the minimum aperture. Where the name gives none, the ranges come from the lens's calibrations. The port restates the three patterns as a small parser of their own (`crates/lensfun/src/name.rs`, built with the reader), since the `regex` crate is not in the tree. A test holds it, on every lens name of the database, to lensfun's results (`names.txt`, The lookup).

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

  A calibration closer than 0.0001 is taken as it is. Where the closest is farther than 1, there is no vignetting correction. The weights are `|1 / dist^3.5|`: the power is `powf`'s, in f32, since C++ picks the float overload for `pow (float, float)`, and the reciprocal is in double.

  The first model is the first calibration's, even `none`: lensfun skips a calibration only where a model other than `none` is already taken and the calibration has another.
- **Real focal length** (`InterpolateRealFocal`, else `InterpolateFov`) the same way as distortion, for the projection maps alone.

All in f32 as lensfun computes, with the divisions into double constants (`4.0 / aperture`, `0.1 / distance`) in double, as C promotes them.

**Built** (`crates/lensfun/src/interpolate.rs`): `Lens::interpolate_distortion`, `interpolate_tca`, `interpolate_vignetting`, `interpolate_fov` and `interpolate_real_focal`. `tests/interpolate.rs` holds them to lensfun 0.3.4's own answers (`tests/fixtures/interpolate.txt`, written by `tools/lensfun-dump/`): 282 focal-length queries and 1,817 vignetting queries over 22 lenses of the shipped database and the synthetic lenses of `tests/fixtures/synthetic.xml`. Those cover every model, calibrations at the focal length, between, outside on one side and alone, out of order, of a second model, with zero terms, and vignetting at its 0.0001 and 1 cut-offs. The model, focal length, aperture and distance match exactly. The terms lie within 1.5 ε of the largest term that enters them, on the M4; the test allows 4 ε.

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

- **The factor** (5.8.0, `_lens_grid_eval`): darktable asks lensfun to correct pixels of 0.5 and doubles the result. In correct mode that is `ModifyColor_DeVignetting_PA`'s `1.0f / c`, multiplied by 0.5 in double and stored as a float, so exactly `1 / c` rounded to f32; in distort mode `ModifyColor_Vignetting_PA`'s `c`. lensfun clamps each corrected pixel below at 0 (`clampd`), so the factor is 0 where `c` is negative: some calibrations give that at the frame's corners, the RF 24-50mm's at 24 mm and f/4.5 a `c` of about −0.044. At a `c` of exactly 0 lensfun's factor is infinite and the port's 0 (rule 25).
- **Correct:** each input pixel's red, green and blue are multiplied by the factor in f32 (`out[c] *= vig[c]`). Negative input stays negative. Alpha is untouched.
- **Distort:** each output pixel's red, green and blue are multiplied by `c` the same way.

darktable 5.8.0 asks for the factor at single pixels on its grid (Per pixel), and only at step 1 for whole rows, where lensfun steps `r²` along the row (`r² += 2 · ns · x + ns²`). The port computes `r²` directly per pixel. Where darktable's grid falls back to step 1, the two differ by at most 7.4·10⁻⁵ of the gain on a 6000 × 4000 and a 9504 × 6336 image with the EF 100mm Macro's strongest terms, emulated in f32 on the CPU.

**Built** (`crates/lensfun/src/{modifier.rs, maps.rs}`): `Modifier::new(lens, crop, width, height)` with lensfun's constants in f64, `Modifier::initialize(lens, &Settings)` adding the callbacks as data (`CoordMap`, `SubpixelMap`, `ColourMap`, each with its priority, lensfun's name and its floats), `apply_subpixel_geometry_distortion` and `apply_color_modification` for one pixel, `auto_scale`, and `Projection`'s twenty maps with their domain flags; the automatic scale as below. `tests/modifier.rs` holds 164 modifiers to lensfun's (`tests/fixtures/modifier.txt`): the golden lenses in both modes at landscape, portrait, odd and one- and two-pixel sizes, crop factors other than the calibration's, every flag set, scales 1, other and 0, and every pair of lens types, with their callbacks, positions at seven by seven pixels and the corners, factors and automatic scale. `tests/maps.rs` holds every map to lensfun's function on 6,690 points (`tests/fixtures/maps.txt`): the twenty projections at three focal lengths on a grid, at the stand-ins and at their edges, distortion and TCA forward and inverse at moderate and strong terms, the scale and both vignetting maps. 6,326 of the coordinate points match bit for bit on the M4, and the rest within what a rounding of the map's input moves its result: two ulps of the point's larger coordinate, since a map rounds at the scale of the whole point, and a coordinate near 0 carries a libm's noise, which differs between platforms.

## The automatic scale (`GetAutoScale`)

On the CPU, for `defaults(image)` and the tool's automatic scale (`_get_autoscale_lf`, `_autoscale_pressed_lf`):

- a modifier at the full-resolution `W × H` with the corrections the parameters ask for, the geometry and the scale (`_modflags_to_lensfun_mods`), `scale` 1, the parameters' target and `inverse`, for the first lens the lens's name finds on the camera, 1 with no name or none found;
- 1.001 where a TCA callback is set, else 1, and that alone where no coordinate map is set;
- otherwise, for the eight directions of the image's corners and edge midpoints, `GetTransformedDistance` finds by Newton's method (step 0.0001, doubled when the residual barely moves, at most 50 steps) the radius whose image lies on the original edge;
- the scale is the largest `distance / found radius`, at least 0.01, times 1.001, times the TCA factor, inverted for distort mode. A direction that does not converge gives −1, so its negative ratio never wins.

It is offered to the tool through `Operation::computed("lensfun_autoscale", …)`, as exposure's computed value is (decision 87), so the tool's automatic scale writes what `prepare` would use. **Built** (`lensfun_autoscale` in `src/lib.rs`): darktable's tool computes it for the camera the stored model alone finds (`FindCamerasExt(NULL, camera, 0)`), or none, which widens the lens's search to every mount; the port does so with the parameters' names, `camera` and `lens` (Parameters), and their corrections, mode, crop factor, focal length, aperture, distance and target. `None` where the database is unavailable. The defaults clamp it to Scale's range, 0.1 to 2 (Deliberate differences, 7); the computed value is lensfun's.

## Setup on the CPU (`commit_params`, `_commit_params_lf`)

In `crates/op/lens/src/lensfun/setup.rs`, `prepare`, over `apertrust-lensfun`'s API:

1. `has_been_set` false renders `defaults(image)` with the method kept; embedded metadata without corrections becomes Lensfun (`_get_method`).
2. **The camera:** `FindCamerasExt(NULL, camera, 0)`, by model alone, its first. With one, the crop factor is its. Without one, there is no correction: `d->crop` stays 0, and `_process_lf` copies.
3. **The lens:** `FindLenses(camera, NULL, lens, 0)`, its first, copied; with TCA override, its TCA replaced. Without a lens, or a lens with no maker, there is no correction.
4. **The interpolated calibrations** at `focal`, `aperture`, `distance`, and the callbacks `Initialize` would add, as data: which maps are on, in which order, their models and terms.
5. **NaN checks** (`do_nan_checks`): on unless the target is rectilinear or equals the lens's type.
6. **The modifier's constants** at the pipe's scale, from `s · W` and `s · H` truncated.
7. **The corrections done:** `_modflags_from_lensfun_mods` of what `Initialize` added, through the same hook as the embedded method's (lens.md, The corrections done).

**Built** (`crates/op/lens/src/lensfun/setup.rs`): `commit(database, params, image)` gives `Committed`, the lens found and copied with the override's TCA, the camera's crop factor or 0, `Initialize`'s settings and the manual vignette; `Committed::copies` is `_process_lf`'s bypass and `Committed::modifier(size, flip)` is `_get_modifier` at `size` truncated to `int`, the mode flipped where asked. `Table::of(modifier)` writes the callbacks of correct mode into the kernel's table: the frame and what rounding it to f32 left, devignetting's terms, which maps are on, the distortion's terms and TCA's, the one or two projection maps with their `dist` and `inv_dist`, and the second map's image of the first's constant stand-in for infinity (Per pixel); `prepare` adds whether the NaN checks are on (`Committed::nan_checks`). It gives `None` for any other callback, so distort mode's inverses or vignetting's reverse never reaches the kernel. `prepare` refuses those as `NotPorted`, and the method where lensfun's database is unavailable. darktable computes the corrections done from the lens it found whether or not its render copies, and so does the port. Unit tests (`src/lensfun/setup/tests.rs`) hold which maps each test lens gives, each map's terms in its place in the table and the manual vignette's spline after them, the passes for every kind of setting with their uniforms, the projection maps and the NaN checks for every target from a rectilinear lens and from a fisheye, with the frame's rounding and the stand-in's image, the output region at the pipe's scale, the refusals, the TCA override, a monochrome photo's missing TCA, the bypass for no camera, no lens, no maker and no crop factor, the corrections done, and that the embedded method's fine-tunes and image scale change nothing.

## Per pixel (`process`, `_process_lf`)

**darktable 5.8.0's grid** (`_lens_grids`, `_lens_grid_build`, `_lens_grid_row`), on its CPU path and in OpenCL alike:

- lensfun is asked for every `step`-th pixel of the output region (coordinates) and of the input region (correct mode's vignetting) or the output region (distort mode's), from `step = 8`, one pixel per call: a whole row's coordinates are off by up to about 0.3 px from single pixels', darktable's comment says. The grid is `gw = ((width − 1) / step + 3) & ~1` by `gh = (height − 1) / step + 2` points.
- Before filling a coordinate grid, its edge points are checked; a non-finite one drops the step to 1. So does a non-finite point inside.
- At every fourth cell on both axes, the mean of its four corners is compared with lensfun's value at the cell's centre. The step is halved while the largest error exceeds 0.01 px (vignetting: 10⁻⁴). An error that does not halve with the step is lensfun's own noise (its Newton iterations in distort mode), and is accepted up to 0.05 px.
- The pixels between are interpolated bilinearly with `mixf`, first down the rows, then across. At step 1 lensfun is asked for every pixel, coordinates one at a time, vignetting a row at a time.

**The port computes every pixel exactly** (decisions 165 and 166): lensfun's maps and its vignetting at the pixel itself, as the grid approximates them. The difference is the grid's error, within the tolerances above at the cells it checks. Each pixel's `x` is `X · NormScale − CenterX` directly, as a single-pixel call computes it, so there is no drift along a row to reproduce.

At the pipe's scale, in two passes (decision 167), `lensfun_vignette` and `lensfun_main` in `crates/op/lens/slang/lens.slang`, beside the embedded method's, over the maps of `slang/common/lensfun.slang`:

1. **Nothing to do** (no lens, no maker or no crop factor): the output is the input region copied, after the manual vignette's gain.
2. **Correct** (`inverse` false):
   - `lensfun_vignette`, for each input pixel: `(1 + g) · rgb` with the manual vignette's gain `g` ([lens.md](lens.md#per-pixel-process-_process_md), step 1), then red, green and blue times lensfun's factor `fl(1 / c)`, 0 where `c` is not positive, at that pixel where vignetting is on, in darktable's order and rounding, into image-shaped scratch;
   - `lensfun_main`, for each output pixel `(X, Y)` and each channel:
   - `x = X · NormScale − CenterX`, `y = Y · NormScale − CenterY`;
   - the coordinate maps on, in priority order (scale, the one or two projection maps, distortion), the same for the three channels;
   - TCA on red and blue;
   - back to pixels; a channel whose position the projection's domain makes invalid (NaN in lensfun) is written 0 where NaN checks are on;
   - otherwise each coordinate minus the input region's origin, clamped to `[0, width − 1]` and `[0, height − 1]` of the bounds. With NaN checks off, a NaN position is clamped to the last column and row, as `fminf` returns its other operand;
   - each channel sampled from the scratch by the warp interpolator, or from the input where neither gain applies and `prepare` leaves `lensfun_vignette` out;
   - alpha sampled at green's position. darktable writes alpha only for its mask view and leaves it unwritten otherwise; the golden cases compare RGB.
3. **Distort** (`inverse` true):
   - `lensfun_vignette` with the manual vignette's gain alone, where its strength is above 0;
   - `lensfun_main`: the positions as in step 2 through the reverse maps (distortion's and TCA's Newton inverses in f32, the scale last), each channel sampled, then the output's red, green and blue times `c` at the output pixel where vignetting is on.

**Domains instead of NaN checks.** A kernel must not test for NaN (rule 25). Each projection map in Slang returns its position and a flag, false exactly where lensfun's arithmetic gives a value that is not finite, and NaN checks use the flag. Three of the twenty maps can leave their domain for a finite point: `OrthographicERect` and `EquisolidERect`, whose `asin` of `r · inv_dist` (halved for equisolid) passes 1 just inside `r < dist` (`2 dist`), since `inv_dist` is rounded to f32; and `ERectStereographic`, whose divisor `1 + cos(lat) · cos(lon)` is 0 where the f32 cosines round to 1 and −1. The others' divisors stay away from 0 and their `asin` arguments within 1; `atan2 (0, 0)` is 0, not NaN. `Projection::finite` (`crates/lensfun/src/maps.rs`) tells it by comparisons alone; its tests hold it to the finiteness of the map's own result on a grid and at each domain edge walked an ulp at a time, and to lensfun's own results.

**The projections in f32.** lensfun computes most of its projection maps in double; the kernel restates each in f32 in forms that keep its precision where a direct restatement would lose it, each checked against `apertrust-lensfun`'s map on the GPU (Built for correct mode):

- the maps from equirectangular start from the direction `(cos a · sin φ, sin a, cos a · cos φ)` of the latitude `a` and longitude `φ`, which lensfun's folds of the polar angle leave as it is, so a point near the equator keeps its cosine; `ERectRect` is `(d · tan φ, d · tan a / cos φ)` and `ERectOrthographic` `d · (vx, vy)`;
- `OrthographicERect` takes `cos θ = √((1 − s)(1 + s))` of `s = r / d`, `EquisolidERect` the half angle, `ThobyERect` its `asin` as `atan2(ρ, √((k₁ − ρ)(k₁ + ρ)))`, each exact near the domain's rim; `StereographicERect` `atan2(4x, 4 − ρ²)` with the difference fused and `asin(4y / (4 + ρ²))`; `ERectEquisolid`'s divisor `2 (cos²(φ/2) cos²(λ/2) + sin²(φ/2) sin²(λ/2))`, exact near the antipode;
- each map's domain flags as above, and its stand-ins for infinity, `1.6e16`, marked so the distortion after them follows lensfun's f32 arithmetic: where a product or a sum there would overflow f32, comparisons tell, and the position is not finite, as lensfun's is, so darktable's NaN checks black it;
- where the first map of a conversion through equirectangular gives a constant stand-in, `ThobyERect`'s `(1.6e16, 1.6e16)` beyond the model's rim or `StereographicERect`'s `(0, 1.6e16)` at the centre, lensfun's second map takes the sine and tangent of 10¹⁶ radians, which it reduces in double and f32 cannot. That image is one point for every such pixel, so the setup computes it once with `apertrust-lensfun`'s map and the kernel reads it (`Table::stand_in`), and darktable's flat colour beyond a Thoby rim is the port's too. `StereographicERect`'s other stand-in, for the longitude alone where `cos c` and `x` both vanish, two points of a circle, keeps the stand-in (Deliberate differences);
- `X · NormScale − CenterX` is lensfun's double rounded once: each double is two floats, the frame's rounding and what it left, the first product fused. On the image's centre lines, where it nearly cancels, a projection near its pole multiplies the result by millions, and the f32 frame alone would move such a pixel by tens of pixels.

**Distort's Newton inverses** run in f32, where lensfun's run in double; both stop at a residual of 10⁻⁵. Their difference is measured with the cases (Precision).

**Built for correct mode** (`crates/op/lens/slang/lens.slang`, `slang/common/lensfun.slang`): `lensfun_vignette` and `lensfun_main` take the embedded method's uniforms with no knots and no flags, so the embedded passes' own work is off and the derivative entry points, bound as `lensfun_main`, give 0. The table holds the modifier in the first 96 floats, where the embedded method's splines are, and the manual vignette's spline at the same place as the embedded method's. Where no map moves a pixel, `lensfun_vignette` alone writes the output; where darktable copies, it applies the manual vignette's gain alone, bit for bit as the only manual vignette method does. GPU tests (`crates/op/lens/tests/gpu/lensfun.rs`) run over the test lenses (`testing::LENSFUN_LENSES`: ptlens, poly3 and poly5 distortion, linear TCA, poly3 TCA with and without its square roots, devignetting, crop factors equal to the calibration's, above it and far above it, and a fisheye at its own projection), at 97 × 63, 61 × 113 and 6000 × 4000, image scales 1 and 1.1 and pipe scales 1 and 0.5. On the M4 the positions lie within 1.4·10⁻³ px of `apertrust-lensfun`'s `ApplySubpixelGeometryDistortion` over 903,747 channel positions, three ulps of a coordinate near 6,000 pixels (the test allows 2·10⁻³), and the factors within 4.9·10⁻⁷ of `ApplyColorModification`'s, relative, over 317,880 channels (the test allows 10⁻⁶).

The projections' GPU tests (`tests/gpu/projections.rs`) take a lens of every projection, the database's Distagon T* 2.8/21 (rectilinear), Zenitar 16mm (fisheye), EF 8-15mm (equisolid) and Samyang 12mm (stereographic) and the synthetic panoramic, equirectangular, orthographic and Thoby lenses of `apertrust-lensfun`'s tests (`testing::synthetic_lensfun`), each to every other target darktable offers, so all twenty maps, at image scale 1 and at one that carries the frame past each map's domain, on a 301 × 199 photo whole at pipe scales 1 and 0.5 and on a 6000 × 4000 frame at its corner, centre and edge at 1 and 0.25. On the M4, over 41,207,250 channel coordinates inside the bounds, the positions lie within 0.0175 px of lensfun's (the test allows 0.02), the worst where lensfun sends the point 10¹⁴ px away on its other axis. The maps take their trigonometry from `apertrust-color`'s `trig.slang`, never the GPU's builtins, so that tolerance no longer rests on a platform's builtins (Precision and special values): WGSL lets a builtin err by thousands of units in the last place, and a map near its pole magnifies that into pixels, as Mesa 24 and 25's `asin` on CI's lavapipe put a pixel of the Distagon to stereographic 0.21 px from lensfun's. The exactness of the frame's rounding and of the domain flags of `OrthographicERect` and `EquisolidERect`, which take a product's exact error from `fma`, rests on `fma` being fused, as Metal fuses it; on D3D12, where WGSL's `fma` becomes HLSL's `mad`, it may not be. `trig.slang`'s bounds hold whether its `fma`s are fused or not, and where a compiler folds its reduction. 14,784,148 coordinates lensfun sends past the bounds are clamped as darktable clamps them. Every one of the 193,788 channels lensfun gives no finite position is under the NaN checks, and 193,554 of them, infinite on both axes, are 0; the other 234, where lensfun's position passes f32's largest value on one axis alone and the kernel's stays finite, lie at an edge, all in one setting, the Distagon to orthographic at image scale 0.45 (the test allows 500, each infinite on one axis alone). No setting of the table gives a channel no finite position with the checks off, which are off only for a rectilinear target or the lens's own type, whose maps are bounded; there the kernel would take the bounds' last column and row, as darktable does for a NaN or +∞. Where lensfun's own position jumps for an input moved by a sixty-fourth of a pixel, at a pole or on a centre line past one, the kernel's lies among the jump's clamped ends (147 coordinates); past 10²⁰ px, where every direction meets at a pole and lensfun's number has no image at it, the kernel's channel is black or at an edge as lensfun's is, and of 399,726 such channels none is black where lensfun's position is finite (the test allows a thousandth; Deliberate differences). A tiled render equals the untiled one bit for bit, black channels among them, over ten lens and target pairs, both image scales, the small photos at pipe scales 1 and 0.5 and the large frame at 0.125, and tile grids off the workgroup's; a tile's pixels read only its region, poisoned outside, which is smaller than the bounds for most tiles where both projections are radial; a target other than the lens's own projects at flags none, and the lens's own copies; the output stays finite for zero, negative and very bright input.

Measured on the M4 (release build, median of 15 rounds of GPU time, Metal), on the Lumix 14-45mm, ptlens, TCA poly3 with its square roots and devignetting, at every correction; the EF 70-200mm, poly3 and devignetting with no TCA, is within a millisecond at 26 MP and 1.5 ms at 61 MP:

| Pass | 26 MP (6240 × 4160) | 61 MP (9568 × 6376) |
| --- | --- | --- |
| `lensfun_vignette` | 9.4 ms | 22.8 ms |
| `lensfun_main`, from the scratch | 39.9 ms | 96.5 ms |
| Both, every correction | 49 ms | 119 ms |
| `lensfun_main` alone, the warp without vignetting | 39.8 ms | 94 ms |

Through a projection the passes take the same time: the EF 8-15mm on a 40D, equisolid to rectilinear at its automatic scale, every correction, `lensfun_vignette` 8.9 ms and `lensfun_main` 35.2 ms at 26 MP, 21.0 ms and 85.3 ms at 61 MP, where the same lens at its own projection takes 8.9 and 35.7 ms, and 22.6 and 83.9 ms. The gathers dominate, not the maps' trigonometry.

## Geometry (`modify_roi_in`, `distort_transform`, `distort_backtransform`)

**`_modify_roi_in_lf`**, the input region, at the pipe's scale:

1. The output region's four edges, one pixel at a time, through `ApplySubpixelGeometryDistortion` with every correction the parameters ask for (`LF_MODIFY_ALL` as the filter), all three channels.
2. The bounding box of the finite results. A bound that is not finite or falls outside the image is replaced: `xm` by 0, `xM` by `orig_w`, `ym` by 0, `yM` by `orig_h`. `xM` must lie in `[1, orig_w)` to stand.
3. `x = max(0, xm − iw)`, `width = min(orig_w − x, xM − x + iw)`, `y` and `height` likewise, with `iw` the interpolator's width (2 for bicubic), each truncated to an integer. This method's margin is one width; the embedded method's is two.
4. Clamped: `x` to `[0, ⌊orig_w − 2⌋]`, `width` to `[1, ⌈orig_w⌉ − x]`, `y` and `height` likewise.

The sweep runs on the CPU, where NaN can be tested. Sweeping only the edges assumes each map keeps rays from the centre in order, as the embedded method's does. A fisheye-to-rectilinear conversion can fold, and a panoramic or equirectangular projection is not radial at all. The tile tests below hold the region on every case's maps.

**`_distort_backtransform_lf`** (an output point to the input, at full resolution): the point through the forward maps, `W × H` at full resolution, every correction but TCA on a monochrome image, read as darktable reads lensfun's buffer, `buf[0]` and `buf[3]`: red's x and green's y. **`_distort_transform_lf`** (input to output) builds the modifier with `reverse` flipped and does the same. Each returns false, no change, where there is no lens.

**Built** (`crates/op/lens/src/geometry.rs`, `LensfunGeometry`): the maps on the CPU through `apertrust-lensfun`'s modifier, built for each call at the size it asks for, as darktable builds one; `tile_region` from the same border sweep at the pipe's scale, a pixel wider on each side for the kernel's fused arithmetic, then the taps clamped to and mirrored at the bounds, as the embedded method's. The border bounds the interior only while each map keeps the order of points along a ray from the lens's centre, as the radial maps do until a distortion polynomial turns back. At a small scale the polynomial is read far beyond its calibration and can turn back within the frame, the EF 100-400mm II with its 1.4× extender at 140 mm and scale 0.1 among the test lenses, so `tile_region` checks every pixel's radius along a ray out to the tile's farthest pixel and takes the whole of the bounds where the order breaks. Through a projection the argument holds only where both projections are radial, the lens's and the target's each rectilinear, fisheye, orthographic, stereographic, equisolid or Thoby, so that every map sends a ray from the centre along itself; then the radius is checked along eight rays, the axes and the diagonals, each finite and growing, and otherwise, a panoramic or equirectangular projection on either side, the tile's region is the whole of the bounds. `lensfun::geometry` gives none where the render copies, moves no pixel or is not ported. Unit tests (`src/geometry/tests/lensfun.rs`) hold `input_region` to `_modify_roi_in_lf` restated line by line in C's types over every test lens at two image scales, four pipe scales and five regions; a tile's region to every tap of its pixels at three pipe scales and 37 × 23 tiles, and at scales 0.1, 0.25 and 2 in 37 × 23 and 128 × 128 tiles, the extender among the lenses; through every projection, each lens type to every target at both of its image scales, `input_region` to `_modify_roi_in_lf` at two pipe scales and three regions, and a tile's region to every tap, a channel black under the NaN checks left out; `backward` and `forward` to red's x and green's y of the modifier in each mode; and forward then backward within a pixel. That round trip comes back within 0.3 px at image scale 1 and 0.55 px at 1.1 at the corners of a 6001 × 4000 photo (the RX100 III, its corner sent 800 px out): distort mode undoes the distortion by Newton's iteration and applies TCA's inverse after the other maps, where correct mode applies TCA last, and red's x carries the difference.

**What it needs from the engine** is what the embedded method needs ([lens.md](lens.md#what-the-operation-needs-from-the-engines-geometry)): `Operation::geometry` with the identity extent, `input_region` as above, `forward` and `backward`, and `Geometry::tile_region` with the bounds. A drag of `scale`, `focal`, `target_geom`, the mode or the TCA override re-plans, since each moves the region. `aperture` and `distance` move only vignetting and do not.

## Neighbourhood and scale

- **Neighbourhood:** a gather per channel at each warped position, anywhere in the input region, as wide as the warp interpolator's taps: 4 × 4 for bicubic, the one the kernel samples with ([lens.md](lens.md#the-warp-interpolator)).
- **Scale:** the modifier is built at the pipe's scale from `s · W` truncated, and lensfun's coordinates are normalised to it, so each pipe computes darktable's export at its scale.
- **Tile overlap:** none fixed; a tile's region comes from `tile_region` with the bounds.

## Precision and special values

- **f32 as lensfun.** lensfun's forward maps are f32, with `sqrt` and the projections' trigonometry from libm (some in double, as C++ overloads pick them). The kernel's are fp32, and its trigonometry is `trig.slang`'s, not the GPU's builtins: sin and cos within 3 units of 2⁻²⁴ · max(|f(x)|, |x · f′(x)|), what rounding the result or the argument changes them by, and tan's backward error within 4 units of 2⁻²⁴ · |x|, for `|x| ≤ 4096`; atan within 3 units in the last place, asin and atan2 within 4; from operations WGSL holds to a few units (`crates/color/tests/trig.rs`). The maps take sin, cos and tan of the frame's points times `inv_dist`, at most the 35 mm frame's half-diagonal over the 35 mm-equivalent focal length and the image scale (30 for a fisheye of 7.5 mm equivalent at darktable's least scale, 0.1), and of angles within [−π, π]. Past 4096 sin and cos stay within [−1, 1] and tan finite. The measures hold whether a compiler fuses multiply-adds or not, and where it reassociates and folds the reduction's two parts into one, as Mesa does on CI's lavapipe, which marks nothing in naga's SPIR-V exact; a bound in units in the last place near sin's, cos's and tan's zeros would not, and Mesa's fold put sin(−3955.2651) at −2.4·10⁻⁴ against −1.4·10⁻⁵. The bounds are measured on the M4 and in strict f32, fused, unfused and with those folds, and a GPU whose division uses all of WGSL's 2.5 units may pass one by a unit or two. Positions differ from lensfun's in the last bits, more in the projection maps. A platform's builtins may be far looser, and the projections magnify their error near a pole: Mesa 24 and 25 lower `asin` to a polynomial that errs by 3.4·10⁻⁴ at 0.89, which moved a pixel of the Distagon to stereographic by 0.21 px on lavapipe. Homebrew's lensfun is built with clang's default `-ffp-contract=on`, which fuses multiply-adds on arm64, and Slang's output may fuse others. The cases measure the effect.
- **Newton in double** (distort mode, the automatic scale): the automatic scale is CPU code and keeps double. The kernel's inverses run in fp32 (rule 25).
- **darktable's grid** is not reproduced: the port's maps and factors are exact per pixel, darktable's within 0.01 px and 10⁻⁴ of them at the cells it checks (Per pixel).
- **The centre lines:** lensfun's `X · NormScale − CenterX` is computed in double, so a pixel on the image's centre line gives a residual of about 10⁻¹⁷. The kernel rounds it from two floats each (Per pixel), so it gives that residual too, which a projection near its pole multiplies by millions. A map that sends the coordinate to a `1.6e16` stand-in multiplies it further, so the second coordinate of a point at infinity is noise in lensfun; far outside the image, the bounds clamp it; the modifier's CPU test compares such points on their dominant axis alone.
- **Measured on the CPU** (the M4, against Homebrew's lensfun 0.3.4): the modifier's constants exactly; its callbacks' data within 1.2 ε; positions within 0.008 px on images up to 6,000 pixels; vignetting factors within 1.8 ε times the polynomial's conditioning; the automatic scale within 3.3·10⁻⁵ of lensfun's, whose own Newton tolerance is 10⁻³.
- **NaN and infinity:** inputs are finite at the operation's boundary. Positions that would be NaN are handled by the domain flags. A stand-in (`1.6e16`) whose distortion overflows f32 in lensfun is not finite in the kernel too, told by comparisons; other huge positions are clamped to the bounds.
- **Poles:** past a projection's domain, at the pole where every direction meets, lensfun's position is the rounding of its trigonometry: which side of a centre line a point lands on, or whether a stand-in overflows, follows the sign of a residue. The kernel's lands past the frame there too, and the GPU tests bound it (Built for correct mode).
- **Negative input** passes through: 5.8.0 multiplies by lensfun's factor and clamps nothing.
- **The setup's guards** are darktable's and lensfun's: a `poly3` inverse with `k₁ = 0` and a linear TCA inverse with a zero term add no callback, and vignetting farther than 1 adds none.

## CPU and OpenCL differences in darktable

- `_process_cl_lf` builds the same grids on the CPU and uploads them, and its kernels interpolate them as `_lens_grid_row` does (`_lens_grid_sample`), so both paths compute the same positions and factors.
- Its distortion kernels write 0 for a non-finite position under `do_nan_checks`, as the CPU path does.
- The references are rendered on the CPU (`--disable-opencl`).

## Deliberate differences

1. **The database is pinned to the build** (decision 165): Apertrust reads only its own pinned copy, the files its binary holds the hashes of, never a system database, update folder or a person's lensfun folder. darktable on Linux reads the system's and the person's. Every computer with the same build renders the same lens the same way.
2. **Maps and vignetting computed per pixel,** not on darktable's coarse grid: within the grid's own tolerances, 0.01 px (0.05 px where lensfun's values are noisy) and 10⁻⁴ of the gain (decision 166).
3. **Distort mode's Newton in fp32** where lensfun's is in double.
4. **Case folding for names** restated, held to GLib 2.90.1's on every code point; a GLib of another Unicode version may fold a character assigned since differently.
5. **The lens name from rawler** (The lens's identity): where it differs from Exiv2's, the defaults can choose another lens or none, as the corpus test lists. An edit's stored `camera` and `lens` are used as they are, so an imported darktable edit with `has_been_set` true renders the lens darktable chose.
6. **A file lensfun refuses refuses the whole database.** lensfun's `Load` keeps what it read before the error; `from_files` returns the error instead, naming the file, its line and column, so the method is unavailable rather than working from part of a file. A file cut off inside an element is the exception: lensfun never ends its parse, so neither refuses it, and the entries before the cut are read; the hashes the binary holds refuse such a copy. The pinned copy reads without error.
7. **The default scale within 0.1 to 2.** darktable stores lensfun's automatic scale as it is; Apertrust's parameters are checked against their range, darktable's slider's, so `defaults(image)` clamps it there. lensfun's scale leaves it only for distortion far beyond any lens of the table's.
8. **Names cut on a character's boundary.** darktable copies at most 127 bytes of a name, which can cut a UTF-8 character in two; the port keeps at most 127 bytes and drops a character that would straddle them. The defaults end the EXIF's name before a control character, which a text parameter cannot hold (decision 169), as darktable's ends at a NUL. Only a name longer than 127 bytes, or one holding a control character, differs.
9. **Past a projection's pole**, lensfun's position is the noise of its trigonometry, and the port's its own: on the centre lines through a pole, where lensfun rounds `atan2`'s angle to f32 and takes its sine in double, the kernel takes the exact direction, so a pixel's clamped position can be another edge's; and beyond 10²⁰ px, a channel can lie at an edge where lensfun's position passes f32's largest value on one axis alone and darktable's NaN checks black it, or be black where lensfun's position is finite. Both lie past the frame's domain, where the lens recorded nothing, and only in settings that show it: the GPU tests count 147 such coordinates of 56 million, 234 channels at an edge of the 193,788 lensfun gives no finite position, and none black of the 399,726 channels past 10²⁰ px (Built for correct mode). `StereographicERect`'s stand-in for the longitude alone, on two points of a circle, is kept where lensfun's next map takes the sine of 10¹⁶ radians.

## Tool binding notes

The Lens correction tool's page is written separately (`docs/tools/`). This method needs from the operation:

- **The parameters** above, bound one owner each (decision 29).
- **The lists** for the camera and the lens, which the tool cannot build: `apertrust-tools` reaches no operation crate (the root `Cargo.toml`'s `[workspace.metadata.crate-deps]`). A new hook, `Operation::text_choices(param, params, image)`, returns a text parameter's choices for its tool (planned, decision 165), and the session reports them with the tool's state:
  - `camera`: every camera of the database, maker and model, or those `FindCamerasExt` finds for the default model, darktable's "find camera";
  - `lens`: the lenses for the chosen camera by `FindLenses(camera, NULL, name, LF_SEARCH_SORT_AND_UNIQUIFY)`, with no name for the whole list (darktable's lens menu) or the default lens's (its "find lens"); with no camera found, none, as darktable 5.8.0's menu: its message promises the whole database, but its search finds no lens with neither a camera nor a name (The lookup); a typed name, as its find lens, lists that name's matches on every mount (decision 165);
  - with each lens, the values its focal length and aperture lists offer: its focal range and calibrated focal lengths, and its minimum aperture, as `_lens_set` fills darktable's lists.
  - with each choice, the values darktable writes with it: a camera's crop factor (`crop`, `_camera_set`), and a lens's automatic scale for the chosen camera at the full-resolution size (`scale`, `_lens_menu_select`) and, for a prime, its focal length (`focal`, `_lens_set`). The session writes them as follow writes in the change that sets the choice, since the tool's `follow` cannot read the database.
- **The automatic scale:** `computed("lensfun_autoscale")` (built, The automatic scale), for Scale's end, a compute end item: the session works it out for the current camera and lens and passes it to the tool's `apply` with the readings (planned).
- **What went wrong:** camera not found, lens not found, or a correction asked for that the lens has no calibration for (the corrections done); and the shading warning (The shading warning).
- **The names shown** where nothing is found (5.8.0's `_camera_set`, `_lens_set`): the EXIF's maker and model for the camera, the stored or the EXIF's lens name for the lens, each with a tooltip saying it is not in the database and can be picked by hand. The tool shows them from `ExifLens`.
- **Rows while nothing is found:** 5.8.0 keeps the corrections, target geometry, scale, mode and TCA override sensitive while the camera or lens is unknown, though its render copies the input then. Under decision 30 a control that can change nothing is drawn disabled, so the tool's page decides how these rows read until a camera and a lens are found or picked ([the tool's page](../tools/README.md)).

## The shading warning

5.8.0 warns "vignetting may be overcorrected" (`_shading_overcorrected`, `_display_errors`) where all of these hold:

- the instance is on, its method Lensfun, its mode correct, and its corrections ask for vignetting;
- the camera applied its own shading compensation (`Camera::shading_compensation`, [lens.md](lens.md#what-darktable-reads-srccommonexifcc-srccommondng_opcodec));
- the corrections done include vignetting, so the lens has a vignetting calibration at these settings.

Its tooltip tells the person to leave vignetting out of the corrections, or turn shading compensation off in the camera for later shots. It takes the place of "camera/lens not found" while it holds. It changes no pixel.

The operation crate computes it with the corrections done, as a pure function of the parameters, the image and the database (`shading_overcorrected(params, image)`), and the session reports it with the tool's state, as it reports the corrections done (lens.md, The corrections done). On the corpus the two Panasonic DC-S5M2 raws have shading compensation on; both carry embedded corrections, so the warning shows only once a person picks the Lensfun method for them.

## Gradients

No slot (decision 11). The embedded method's four fine-tunes are not read by this method, so their derivatives are 0 under it; `lens_forward_diff` and `lens_backward` return 0 for the Lensfun method: its passes carry no knots. Tests hold both to 0 through the engine and at the ranges' ends, and the fine-tunes to changing nothing the method renders, so the finite differences are 0 too. The kernel stays differentiable-friendly. `scale`, `focal`, `tca_r` and `tca_b` could become slots if an optimiser needs them, each a decision of its own.

## Test plan

### Golden cases

Sidecars as the embedded method's: colorin set to the linear Rec2020 input profile, the operations after lens disabled where they do not commute (lens.md, Golden cases). Rendered by darktable 5.8.0's darktable-cli (`Reference::Next`, decision 166). Test 0096's expected output changed between 5.6.2 and 5.8.0, the grid's effect among others; tests 0145 and 0146's did not.

| Case | Raw | What it holds |
| --- | --- | --- |
| `lensfun-rx100` | test 0096, `hlrecovery.arw` | version 5 with `modified` 0, so the defaults: the DSC-RX100M3, a fixed lens found with an empty name ("DSC-RX100 III & compatibles", crop 2.73), 8.8 mm f/5.6, distance 1000; `ptlens`, TCA `poly3`, vignetting interpolated between f/5 and f/8, the automatic scale 1.002001 |
| `lensfun-40d` | test 0151, `mire1.cr2` | version 9, `has_been_set` false (0 in its entry), so the defaults, as test 0097's: Canon EOS 40D, its stored lens "Canon EF 100mm f/2.8 Macro USM" unread, 100 mm f/8, 3.32 m, every correction, the automatic scale 1.00346780. lensfun's search finds the Canon EF 100mm f/2.8L Macro IS USM calibrated at crop 1.605 first (score 83, the Macro USM's 81: its crop band scores 10 where the Macro USM's scores 2), so the render takes its `ptlens` and TCA `poly3`, and it has no vignetting calibration. Its profiled denoise, before lens, stays on |
| `lensfun-40d-defaults` | test 0097, `mire1.cr2`, lens alone | version 6, `has_been_set` false: the defaults from the EXIF. Exiv2 names the lens "Canon EF 100mm f/2.8 Macro USM", and Canon's maker note gives 3.32 m; this case holds Apertrust's EXIF to that. rawler's "EF 100mm f/2.8 Macro USM" finds the same lens first, the L Macro IS at 1.605. Its profiled denoise is off too |
| `lensfun-poly3` | test 0097, edited, `mire1.cr2` | version 10, set: the camera "Canon EOS 40D", the lens "Canon EF 70-300mm f/4.5-5.6 DO IS USM", calibrated at crop 1, at 120 mm f/8 and 5 m, every correction, its automatic scale 1.00385988: distortion `poly3` interpolated between 100 and 130 mm, TCA `poly3` with no square-root terms (the calibration has no `cr` or `cb`), vignetting interpolated over focal length, aperture and distance |
| `lensfun-tca-override` | test 0097, edited, `mire1.cr2` | version 10, set: the EF 100mm at 100 mm f/8 and 3.32 m, every correction, TCA override 1.0005 and 0.9995, its automatic scale: distortion `ptlens` and TCA `linear` |
| `lensfun-fisheye` | test 0097, edited, `mire1.cr2` | version 10, set: the lens "Canon EF 8-15mm f/4L Fisheye USM", equisolid, calibrated at crop 1, at 15 mm f/8 and 3.32 m, to rectilinear, every correction, its automatic scale 0.91229570: lensfun's maps from rectilinear to equirectangular and from it to equisolid, then `ptlens` distortion, TCA `poly3` and vignetting; the NaN checks off |
| `lensfun-to-fisheye` | test 0097, edited, `mire1.cr2` | version 10, set: the EF 100mm at 100 mm f/8 and 3.32 m to fisheye, every correction, its automatic scale 1.00937963: lensfun's map from fisheye to rectilinear before `ptlens` and TCA `poly3`, with the NaN checks on, though no pixel of the frame leaves the map's domain |
| `lensfun-distort` | `mire1.cr2` | the EF 100mm in distort mode (task 19) |
| `lensfun-scale` | test 0097, edited, `mire1.cr2` | version 10, set: the EF 100mm with only distortion, scale 0.9, so a band at every edge of the output samples outside the input, its positions clamped to the bounds' last column and row |

- Tests 0097, 0103 and 0151 enable lens with `has_been_set` false; the sigmoid and almost-all cases already render them once the operation is ported.
- `poly5` is in 5 of the database's 6,320 distortion calibrations, none on a test raw's mount; it is held by the CPU restatement alone.
- "The EF 100mm" of the cases below `lensfun-40d` is the lens the 40D's search finds, the L Macro IS at 1.605, with no vignetting calibration.
- **`lensfun-poly3`'s lens.** On the 40D the name "Canon EF 50mm f/1.8" finds its calibration at crop 1.267 first, `ptlens` and no TCA or vignetting (score 85, the `poly3` calibration at crop 1.613 scoring 84: its crop band scores 6 where 1.613's scores 5), and the EF 50mm f/1.4 USM's `poly3` calibration interpolates vignetting over two distances with the same terms. The EF 70-300mm DO's calibration has `poly3` at nine focal lengths, TCA `poly3` at six, and vignetting at six focal lengths, four apertures each and up to four distances, so one case holds the spline over focal length, `poly3` TCA without its square-root terms and vignetting interpolated over distance, a calibration at crop 1 on a camera of 1.622 among them. The lens has no `cr` and `cb` in `data/lensfun/slr-canon.xml`, and no case has them: the square-root path of `poly3` TCA is held only by the GPU tests against `apertrust-lensfun` (Built for correct mode).
- **No corpus case:** the two raws reach the models the cases above hold, not every model the kernel renders in correct mode (`poly5` distortion and `poly3` TCA's square-root terms stay with the GPU tests and the CPU restatement), and a set entry on `mire1.cr2` reaches any lens of the database, as the cases above do. A corpus raw whose own lens has calibrations at its settings would add darktable's defaults from another maker's EXIF, whose choices the lookup's corpus test already holds to darktable's (`crates/raw/tests/identity.rs`).
- **The edge's clamp:** `lensfun-scale` samples outside the input in a band about 5 % of the width or the height wide at each side: 2,055,946 of its 20,337,232 green coordinates lie outside the image, clamped to it on both sides alike, which task 16's GPU tests held only to `apertrust-lensfun`.
- **The database darktable reads** (`DarktableCli::pinning_lensfun`; `crates/golden/src/darktable/lensfun.rs`): a case whose lens entry renders the Lensfun method (`ports::reads_lensfun`) renders only once darktable's package database is checked to be the build's: every XML file of the package's `share/lensfun/version_1` equal byte for byte to the resources folder's file of the same name, the files the build holds the hashes of (`lensfun::FILES`), none more and none fewer, and both `timestamp.txt` files equal (1796670971). Each render sets `XDG_DATA_HOME` to an empty folder of its own, so lensfun reads neither the person's update folder nor the person's own. darktable's library has Homebrew's data folder compiled in (`/opt/homebrew/Cellar/lensfun/0.3.4/share/lensfun`), which no variable moves, so where `/usr/bin/sandbox-exec` is there, as on macOS, darktable-cli runs under a profile that denies reading Homebrew's lensfun folders on Apple silicon and on Intel, `/usr/share/lensfun` and `/var/lib/lensfun-updates`. Where it is not, as on Linux, a Lensfun case refuses to render while one of those folders exists, naming it. The package's database is found in a macOS app's `Contents/Resources`, or beside the program's own folder, as an AppImage's `usr/bin` has it; an AppImage run through a wrapper script, as the golden-tests skill sets it up, holds it elsewhere, and is refused, naming where it was looked for. The folder list and the refusal cover macOS's and Linux's folders only: the Linux AppImage's database and the Windows package's compiled-in folder are follow-up #2263. The render cache's key holds darktable's version, not the database's content, which is safe while `data/lensfun/` must equal 5.8.0's package; an update of the database needs the cached renders cleared. A test (`the_sandbox_keeps_homebrew_s_lensfun_database_out`) renders test 0097's history with a set entry naming the Carl Zeiss Distagon T* 2,8/21 ZE, which Homebrew's copy of February 2022 holds and darktable 5.8.0's does not: under the profile, lens finds no lens and copies its input, bit for bit the render with lens off; without it, Homebrew's calibration corrects the chart. It is ignored, run on macOS with Homebrew's lensfun installed, `DARKTABLE_NEXT_CLI` naming darktable 5.8.0's darktable-cli and `APERTRUST_TEST_IMAGES` the folder of test images: `cargo test --release -p apertrust-golden --lib the_sandbox_keeps_homebrew_s_lensfun_database_out -- --ignored`.
- **Tolerance:** `LENSFUN` (`cases.rs`), a mean ΔE2000 of at most 0.002 and a max of 0.1 with no pixel over it, for the five cases on `mire1.cr2` at the lens's own projection; `LENSFUN_RX100`, a mean of 0.005 and a max of 0.4, for `lensfun-rx100`; `LENSFUN_FISHEYE`, a mean of 0.015 and a max of 0.4, for `lensfun-fisheye`; and `LENSFUN_TO_FISHEYE`, a mean of 0.002 and a max of 0.15, for `lensfun-to-fisheye`; each from the measurements below (Golden results); `Tolerance::DARKTABLE`, a mean of 0.767 and a max of 2.3, would hide a position error of a tenth of a pixel.

### Golden results

Rendered by darktable 5.8.0's official macOS arm64 package, reading its package's database alone, run on the Apple M4 (Metal), the only machine the `lensfun-*` cases are measured on. Each case's input is darktable's input to the module (decision 168), its input region rendered alone, but for `lensfun-scale`'s, which reads the whole image.

| Case | Size | Mean | p99 | Max | Tolerance (mean, max) | Grid's miss of lensfun's positions, max (mean) | On the grid's nodes: max |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `lensfun-rx100` | 5492 × 3672 | 0.0025 | 0.0132 | 0.2925 | 0.005, 0.4 | 2.9·10⁻³ px (1.1·10⁻³) | 0.0346 |
| `lensfun-40d` | 3908 × 2602 | 0.0007 | 0.0050 | 0.0539 | 0.002, 0.1 | 9.8·10⁻⁴ px (2.0·10⁻⁴) | 0.0229 |
| `lensfun-40d-defaults` | 3908 × 2602 | 0.0008 | 0.0053 | 0.0537 | 0.002, 0.1 | 9.8·10⁻⁴ px (2.0·10⁻⁴) | 0.0223 |
| `lensfun-poly3` | 3908 × 2602 | 0.0008 | 0.0053 | 0.0571 | 0.002, 0.1 | 9.8·10⁻⁴ px (2.0·10⁻⁴) | 0.0315 |
| `lensfun-tca-override` | 3908 × 2602 | 0.0009 | 0.0052 | 0.0607 | 0.002, 0.1 | 9.8·10⁻⁴ px (1.9·10⁻⁴) | 0.0285 |
| `lensfun-fisheye` | 3908 × 2602 | 0.0073 | 0.0346 | 0.2731 | 0.015, 0.4 | 4.2·10⁻³ px (1.4·10⁻³) | 0.0253 |
| `lensfun-to-fisheye` | 3908 × 2602 | 0.0009 | 0.0055 | 0.0676 | 0.002, 0.15 | 9.8·10⁻⁴ px (1.1·10⁻⁴) | 0.0293 |
| `lensfun-scale` | 3908 × 2602 | 0.0005 | 0.0033 | 0.0369 | 0.002, 0.1 | 1.2·10⁻³ px (1.5·10⁻⁴) | 0.0099 |

**What is left is darktable's grid** (decision 166). darktable-cli's `-d perf` reports a grid of step 8 for the coordinates of every case, and for vignetting where a case has it, never refined. Restated on the CPU over `apertrust-lensfun`'s modifier at each case's settings, `_lens_grid_build`'s nodes and `_lens_grid_row`'s `mixf` miss lensfun's own positions by the column above, at most 2.9·10⁻³ px on the RX100 III, whose 1-inch sensor's barrel distortion bends most between nodes, and 1.2·10⁻³ px on the 40D's lenses, well within the grid's own 0.01 px; its vignetting factors by at most 1.5·10⁻⁶ of the gain. On the nodes themselves, every eighth pixel of every eighth row, darktable's positions are lensfun's, and the ΔE2000 there is the last bits the embedded method's cases show, from the GPU's fusing and darktable's release build: at most 0.035. Between the nodes the same cases reach the maxima above: on `lensfun-rx100` no pixel on a node exceeds 0.05. The RX100's harbour scene has sharp edges between highlights and deep shadows, where a shift of a few thousandths of a pixel moves a dark pixel's ΔE2000 most; the 40D's chart reaches a max of 0.057 by the same miss of a thousandth. `lensfun-scale`'s clamped band agrees as well as its inside: a mean of 0.0002 and a max of 0.016 in the outer 90 columns and 60 rows, against 0.0004 and 0.037 inside.

**The fisheye's grid.** On `lensfun-fisheye` darktable's grid is still of step 8, its check at the cells' centres finding at most 4.2·10⁻³ px, within its 0.01 px, but the conversion from equisolid bends the positions between the nodes seven times as much as on the 40D's other lenses: a mean miss of 1.4·10⁻³ px. On the nodes the case's ΔE2000 is the other cases', a mean of 0.0008 and a max of 0.025; between them its mean is 0.0074 and its max 0.27, on the chart's sharp edges, and all 24,209 pixels above 0.05 lie between nodes. `lensfun-to-fisheye`'s grid misses by the 40D's 9.8·10⁻⁴ px, but the conversion stretches the chart's edges towards the frame's edges, where its max reaches 0.0676 between the nodes, its three pixels above 0.05 none on a node.

**The tolerances** take the largest measured mean and max with room for GPUs that fuse differently, as `LENS` does: `LENSFUN`'s max about 1.6 times the largest of its five cases and its mean about twice; `LENSFUN_RX100`'s max about 1.4 times the case's and its mean about twice; `LENSFUN_FISHEYE`'s max about 1.5 times its case's and `LENSFUN_TO_FISHEYE`'s about 2.2 times, and their means about twice.

**Gradients:** `gradient` and `gradient --synthetic` pass on all eight, the Lensfun method's derivatives 0 by reverse and forward mode and by finite differences alike (Gradients).

**Timing** at the cases' size on the M4, whole renders by GPU timestamps, the median of `run`'s rounds: `lensfun-rx100`'s three passes (the cut to the region, `lensfun_vignette` and `lensfun_main`) 44.5 ms at 20 MP; the 40D cases' two passes about 19.6 ms at 10 MP, `lensfun-poly3`'s three 23.3 ms, `lensfun-fisheye`'s three 20.2 ms and `lensfun-to-fisheye`'s two 19.0 ms, and `lensfun-scale`'s `lensfun_main` alone, distortion only with no cut, 14.4 ms.

### Other tests

- **The database:** each file's SHA-256 against `data/README.md`'s, and the build's table against both; 1,062 cameras and 1,582 lenses read; a sample of entries field by field against the XML; the parse time on the M4 reported. `apertrust-lensfun`'s own tests read `data/lensfun/` and small files written in the tests. `apertrust-op-lens`'s (`src/lensfun/tests.rs`) read it through `lensfun::database` from the repository's `data/`, once, and copies of it with a file removed or changed, each unavailable, naming the file. `apertrust-base`'s hold the resources folder to the package's where it holds `package-kind` and to the repository's otherwise.
- **The lookup** (built): `FindCamerasExt`'s and `FindLenses`' lists in order, with their scores, for a table of queries covering each of their paths and every corpus raw's names, `GuessParameters` for every lens name of the database, and GLib's case folding for every code point. All against lensfun 0.3.4's own results, written by the development-only helper `tools/lensfun-dump/` and committed as text in `crates/lensfun/tests/fixtures/` (The lookup).
- **The defaults** (built, `crates/op/lens/src/lensfun/defaults/tests.rs`): `_lens_sanitize` over names with " or ", " (", either at the start, both and none; the 127-byte cut on one-, two-, three- and four-byte characters and the end before a control character; `reload_defaults` on the 25 photos of the fixture against lensfun's answers, a test that the table still reaches each of its paths, the same photos without the database, an image that is not a raw, every default in the schema's range with the method from the photo's corrections, the computed automatic scale following the corrections and the mode and searching by the stored names, and an edit saved before the Lensfun fields rendering the same whatever its Lensfun fields hold, its names among them. `ports/lens.rs`'s decoding of every version (Parameter versions).
- **The corpus identity** (built, `crates/raw/tests/identity.rs`): the lookup's choices from Apertrust's names against darktable's, the focus distance against darktable-cli's and the shading flag against Exiv2's dump, the differences listed (The lens's identity). The decodes have unit tests in `tags.rs` and `exif.rs`, the engine's copy in `raw.rs`.
- **Interpolation** (built): each model's terms at focal lengths between, on, below and above the calibrations, and vignetting over `(f, a, d)` grids, against lensfun's values, dumped by the same helper (Interpolation of the calibrations).
- **The trigonometry** (built, `crates/color/tests/trig.rs`): `trig.slang`'s sin, cos, tan, asin, atan and atan2 on the GPU against f64 over a dense sweep of each domain, the f32s nearest every multiple of π/2 up to 4096 included, each within its bound in its measure (Precision and special values), and past 4096 sin and cos within [−1, 1] and tan finite. On the M4 the worst are sin 1.9, cos 1.7, tan 3.2, atan 2.5, asin 3.3 and atan2 3.1 units; the same arithmetic in Rust's strict f32, fused or not and with the reduction, the inverse functions' constants and cos's compensation folded as a compiler that reassociates may fold them, gives at most sin 2.4, cos 2.1, tan 2.8, atan 2.5, asin 2.3 and atan2 2.9.
- **The maps:** every distortion, TCA and projection map's CPU restatement in f32 against lensfun's on a grid, and the domain flags against the results' finiteness (built, The models); the kernel's positions and factors against lensfun's single-pixel values dumped by the development-only helper (Slices, 14), and against darktable's grid within its tolerances; `backward` against the modifier's red x and green y; `forward` then `backward` within a pixel where both exist, lensfun's own round trip (Geometry); `input_region` against `_modify_roi_in_lf`.
- **Tiles:** a tile's region holds every tap clamped to the bounds and lies inside them, for every case's maps and tile grids off the workgroup grid; a tiled export equals the untiled one bit for bit.
- **Invariants:** with the manual vignette off, no lens or no camera copies the input, and flags none and scale 1 with the target geometry the lens's own is the identity bit for bit; with it on, no lens applies the manual vignette alone; a target geometry other than the lens's still projects at flags none, since `_modflags_to_lensfun_mods` always asks for the geometry; finite output for zero, negative and very bright input in both modes, negative input kept negative.
- **The shading warning:** each of its conditions, alone false, turns it off; the two S5M2 raws with the Lensfun method and a lens with vignetting calibrations turn it on.
- **Gradients:** `gradient` exits 0 on every case, the Lensfun method's derivatives 0.

## Slices

The Lensfun method's build tasks, after the embedded method's first ten ([lens.md](lens.md#slices)), in order, each one deliverable reviewed before the next. The operation crate, its two-pass kernel, the single-channel sample and the manual vignette all exist by then. Tasks 11, 12 and 14 build `apertrust-lensfun`, which depends on no Apertrust crate; the others join it to the operation. Task 21 is the embedded method's Panasonic.

```mermaid
flowchart TD
    e10["10. Manual vignette (embedded slices)"] --> t11["11. Database and reader"]
    t11 --> t12["12. Lookup"]
    t12 --> t13["13. The lens's identity"]
    t12 --> t14["14. Interpolation and the modifier"]
    t13 --> t15["15. Defaults and the schema's fields"]
    t14 --> t15
    t15 --> t23["23. Text parameters and the names"]
    t23 --> t16["16. Kernel: correct mode"]
    t16 --> t17["17. Golden cases"]
    t17 --> t18["18. Projections"]
    t18 --> t19["19. Distort mode"]
    t19 --> t20["20. Lists for the tool"]
    t20 --> t22["22. The shading warning"]
    t18 --> t24["24. The unavailable refusal"]
```

11. **The crate, the database and its reader** (built). `crates/lensfun` (`apertrust-lensfun`): `Cargo.toml` with quick-xml alone and `license = "LGPL-3.0-only"`, LGPL's header in each file, the root `Cargo.toml`'s `members` and its `[workspace.metadata.crate-deps]` rule (no workspace crate; the `apertrust-op-*` rule's `may` gains it), `docs/crates.md`'s entry. `src/{lib.rs, database.rs}`: `Database::from_files`, the quick-xml reader, the sorted lists and their comparators. `data/lensfun/` with 5.8.0's 57 files and `COPYING` (CC BY-SA 3.0), `data/README.md`'s rows, `licences/` and `CREDITS.md` naming lensfun's database, its library and their contributors. In `apertrust-op-lens`, `build.rs`'s table of names and SHA-256s and `src/lensfun.rs`'s read, hash check and lazy parse; in `apertrust-base`, `folders::resources` and its platform part; each package's `lensfun/` (`packaging/Packager.toml`'s resources, `packaging/linux/rpm.toml`, the snap's own copy beside its kind, the APK's assets, `licences/LGPL-3.0.txt` in each package's licences, `docs/packaging.md`). Tests: hashes, held to `data/README.md`'s table, counts, sample entries, parse time, a file missing and a file changed each making the database unavailable, naming the file, a file the table does not list never read, and the parse done once. Out of scope: the lookup.
12. **The lookup** (built). `crates/lensfun/src/{strings.rs, strings/casefold.rs, lookup.rs}`: `_lf_mlstrcmp`, `lfFuzzyStrCmp` with GLib's case folding (`_lf_strcmp` and `GuessParameters`' three patterns are built with the reader), `FindMount`, `FindCamerasExt`, `FindLenses` with compatible mounts and scores; `sorted`'s `_lf_ptr_array_find_sorted`. The development-only helper `tools/lensfun-dump/`, a short C++ program built by hand against Homebrew's lensfun 0.3.4 on a developer's machine, outside the Cargo workspace, never built into Apertrust or shipped, with the queries it answers (`queries.tsv`) and how to build it (`README.md`). Its fixtures, committed as text in `crates/lensfun/tests/fixtures/`: the ordered lookup lists, the names' numbers and GLib's case folding, held by `tests/lookup.rs` and `strings`' tests (The lookup). lensfun's own `lenstool` writes corrected images, not these lists and maps. Out of scope: EXIF; task 14's dumps.
13. **The lens's identity and the shading flag** (built). `ExifLens` and `Camera::shading_compensation` in `crates/plugin/src/image.rs`, filled by the engine from `apertrust-raw`. The focus distance from Canon's, Olympus's and Sony's maker notes (Nikon's is out of rawler's public parsers' reach), Panasonic's lens type, and the shading compensation from Panasonic's 0x008a and Olympus's 0x050c, through `crates/raw/src/tags.rs`. The corpus test of the lookup's choices from rawler's names against darktable's, of the focus distance against darktable-cli's, and of the shading flag against Exiv2's dump. Files: `crates/raw/src/{exif.rs, tags.rs, lib.rs}`, `crates/raw/tests/{identity.rs, corpus/identity-darktable.txt, corpus/shading-exiv2.txt}`, `crates/plugin/src/image.rs`, `crates/engine/src/raw.rs`, this spec's results. Out of scope: defaults.
14. **Interpolation and the modifier** (built). `crates/lensfun/src/{interpolate.rs, modifier.rs, maps.rs}`: the three interpolations, the real focal length, the modifier's constants and `initialize`'s callbacks as data, every map's CPU restatement in f32 for one pixel (forward, inverse, the twenty projections with their domain flags), the vignetting factor, the automatic scale, against lensfun's values. `tools/lensfun-dump/`'s `interpolate`, `modifier` and `maps` commands write them into `crates/lensfun/tests/fixtures/{interpolate.txt, modifier.txt, maps.txt}`, the first two from the queries beside them (`interpolate.tsv`, `modifier.tsv`), with `synthetic.xml`'s lenses for the paths the shipped database does not reach; `tests/{interpolate.rs, modifier.rs, maps.rs}` hold the port to them. Out of scope: the kernel.
15. **Defaults and the schema's Lensfun fields** (built). `defaults(image)` as `reload_defaults` (`src/lensfun/defaults.rs`), the schema's Lensfun fields, `camera` and `lens` with task 23; `ports/lens.rs`' versions 2 to 10; `computed("lensfun_autoscale")`; Lens Correction owning the Lensfun fields, fixed at the photo's values. `tools/lensfun-dump/`'s `defaults` command and its fixture, `crates/op/lens/tests/fixtures/defaults.{tsv,txt}`, hold the defaults to lensfun's answers. `prepare` still refuses the method as `NotPorted`. Files: `crates/op/lens/src/{lib.rs, lensfun.rs, lensfun/defaults.rs}`, `crates/golden/src/ports/lens.rs`, `crates/tools/src/processing/lens_correction.rs`.
16. **The kernel, correct mode** (built). `lensfun_vignette` (the manual vignette and lensfun's factor per input pixel) and `lensfun_main` (scale, distortion and TCA per output pixel, exact, through the bounds); their derivative entry points, returning 0; `prepare`'s `NotPorted` replaced for correct mode with no projection; `Geometry` for the method (`input_region`, `forward`, `backward`, `tile_region`); the generated WGSL; GPU tests of the maps against `apertrust-lensfun`'s, tiles and invariants; a timing at 26 and 61 MP on the M4. Files: `crates/op/lens/{slang/lens.slang, slang/common/lensfun.slang, generated/lens.wgsl, src/geometry.rs, src/lensfun/setup.rs, tests/gpu/lensfun.rs}`. Out of scope: distort mode, still `NotPorted`.
17. **Golden cases** (built; Golden results). `lensfun-rx100`, `lensfun-40d`, `lensfun-40d-defaults`, `lensfun-poly3`, `lensfun-tca-override`, `lensfun-scale`, rendered by 5.8.0 (`Reference::Next`), `lensfun-scale` the edge's clamp; the harness's database checks, `XDG_DATA_HOME` and the sandbox, `ports::reads_lensfun` choosing the cases that need them, and the test that the sandbox keeps Homebrew's database out; the synthetic sweep's identity of the two raws; `LENSFUN` and `LENSFUN_RX100` from the measured difference from darktable's grid; results into this spec. Files: `crates/golden/src/{cases.rs, darktable.rs, darktable/lensfun.rs, ports.rs, ports/lens.rs, render.rs}` and their tests, `crates/golden/cases/lensfun-*.xmp`, this spec.
18. **Projections** (built). The twenty maps in Slang with their domain flags and stand-ins, the f32 forms and the frame's rounding from two floats (Per pixel), the NaN checks, the setup's image of a constant stand-in; `LensfunGeometry`'s tile region through a projection; GPU tests of the positions against `apertrust-lensfun`'s over every lens type to every target, tiles and invariants; `lensfun-fisheye` and `lensfun-to-fisheye` with `LENSFUN_FISHEYE` and `LENSFUN_TO_FISHEYE`; a timing at 26 and 61 MP on the M4. Files: `crates/op/lens/{slang/lens.slang, slang/common/lensfun.slang, generated/lens.wgsl, src/geometry.rs, src/lensfun/setup.rs, src/testing.rs, tests/gpu/projections.rs}`, `crates/golden/src/cases.rs`, `crates/golden/cases/lensfun-{fisheye,to-fisheye}.xmp`, this spec. Out of scope: distort mode, still `NotPorted`.
19. **Distort mode.** The reverse maps' Newton inverses in fp32, vignetting on the output, `lensfun-distort`.
20. **The lists for the tool.** `Operation::text_choices` in `apertrust-plugin`, the lens crate's answer for `camera` and `lens` (none where the camera is unknown, a typed name's matches on every mount), the session's report of them with the tool's state, each choice's values written with it as follow writes, and the computed automatic scale passed to a compute end's `apply`. Files: `crates/plugin/src/operation.rs`, `crates/op/lens/src/{lib.rs, lensfun.rs}`, the engine's session module for tool state, `docs/plugins.md`. Out of scope: the tool's rows, which its own tasks build.
22. **The shading warning** (new in 5.8.0). `shading_overcorrected(params, image)` in the operation crate, its report with the tool's state beside the corrections done, and its unit tests (The shading warning). Files: `crates/op/lens/src/{lib.rs, lensfun.rs}`, the engine's session module for tool state. Out of scope: the tool's row for it.
23. **Text parameters and the names** (decision 169; built), after 15 and before 16, which the golden cases of 17 need for a set entry's names. In `apertrust-plugin`: `Kind::Text { default, max_bytes }`, `Value::Text(String)` with `Value` no longer `Copy`, `ParamValues::text`, `ParamError::TooLong`, and `Param::check`, `parse`, `text` and `clamp` for text; the check and the cut on a character boundary in `src/params/text.rs`. `apertrust_tools::Setting` no longer `Copy`, and every caller the compiler names. The lens schema's `camera` and `lens`, still version 1, written by `defaults(image)`, with `lensfun::defaults::fixed` the plugin's cut; the automatic scale searching by the parameters' names; Lens Correction fixing both at the photo's names. `ports/lens.rs` decoding darktable's names up to the first NUL, a set Lensfun entry no longer refused for them. Tests: the check, the cut and the round trip in `params.rs`; a sidecar's parameter text with `&`, `<`, `"`, a multi-byte character and exactly 127 bytes read back equal; the decoder's names at each version. Files: `crates/plugin/src/{params.rs, params/text.rs}`, `crates/tools/src/{lib.rs, mapping.rs, check.rs, processing/lens_correction.rs}`, `crates/engine/src/sidecar.rs` and the engine's other callers, `crates/op/lens/src/{lib.rs, lensfun/defaults.rs}`, `crates/golden/src/ports/lens.rs`, `docs/plugins.md`, this spec. Out of scope: `ControlKind::Text` and `ControlValue::Text`, which come with the tool's Lensfun rows, and `Operation::text_choices` (task 20).
24. **The unavailable refusal** (decision 170). In `apertrust-plugin`: `PrepareError { NotPorted, Unavailable }` and `Unavailable { operation, what, why }` in `src/operation.rs`, re-exported, `prepare` returning `PrepareError`, and every `impl Operation`'s signature the compiler names. In the engine: `PlanError::Unavailable` and `From<PrepareError>` in `pipeline/plan.rs`, and a sample of it in `session/tests/protocol.rs`. In the lens crate: `lensfun::prepare` and `prepare_with` refusing as unavailable. Tests: both messages; a plan whose operation refuses as unavailable gives `PlanError::Unavailable`; each of `lensfun::Unavailable`'s four causes refuses as unavailable with its text in `why` and no "not ported" in the message; distort mode and the other warp interpolators still `NotPorted`. Files: `crates/plugin/src/{operation.rs, lib.rs}`, `crates/engine/src/pipeline/plan.rs`, `crates/op/lens/src/lensfun/{setup.rs, setup/tests.rs}`, `crates/op/lens/src/lib.rs`, the operation crates' and test operations' `prepare`. Out of scope: the tool's words for it, which come with the Lensfun rows.

**Later:** `distort_mask` for layers' masks (Phase 4); a database newer than the reference's, which moves with the reference release (decision 165); publishing `apertrust-lensfun` on its own, under a name of its own.
