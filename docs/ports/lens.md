# Port spec: lens correction (lens), embedded-metadata method

## Source

darktable 5.8.0, tag `release-5.8.0`, commit f3d053079a, ahead of the reference release (decisions 3 and 166). The reference is darktable's CPU path. Line numbers are at that tag.

- **The module:** `src/iop/lens.cc`: `_have_embedded_metadata()` (330), `legacy_params()` (430), `_init_vignette_spline()` (2243), `_calc_vignette_spline()` (2261), `_preprocess_vignette()` (2275), `_interpolate_linear_spline()` (2317), `_init_coeffs_md_v1()` (2340), `_get_autoscale_md_v1()` (2471), `_init_coeffs_md_v2()` (2498, Panasonic's branch at 2735), `_check_corrections_md()` (2847), `_commit_params_md()` (2882), `_tiling_callback_md()` (2948), `_distort_transform_md()` (2974), `_distort_backtransform_md()` (3020), `_distort_mask_md()` (3050), `_process_md()` (3093), `_modify_roi_in_md()` (3258), `process()` (3358), `tiling_callback()` (3507), `distort_transform()` (3527), `distort_backtransform()` (3545), `modify_roi_in()` (3584), `_get_method()` (3605), `commit_params()` (3624), `reload_defaults()` (3816), `gui_changed()` (4744), `gui_init()` (4869). Version 10 of the parameters (`DT_MODULE_INTROSPECTION`, 65), as at 5.6.2.
- **The metadata:** `src/common/exif.cc` (`_check_dng_opcodes()` 1678, `_check_lens_correction_data()` 1723, its Panasonic block at 1887, `_check_shading_compensation()` 2095, `dt_exif_img_check_additional_tags()` 2110), `src/common/dng_opcode.c` (`dt_dng_opcode_process_opcode_list_3()` 211) and `src/common/image.h` (`dt_image_correction_type_t` 157, `dt_image_correction_data_t` 167, `exif_shading_compensation` 296).
- **The warp interpolator:** `src/common/interpolation.c` (`_maketaps_bicubic()` 193, `_compute_upsampling_kernel()` 414, `dt_interpolation_compute_sample()` 502, `dt_interpolation_new()` 686, `_mirror()`), built with `-fno-fast-math -ffp-contract=off` (`src/CMakeLists.txt`, 1247), with its default from `data/darktableconfig.xml.in` (`plugins/lighttable/export/pixel_interpolator_warp`, 2852, bicubic).
- **Helpers:** `hypotf_refined()` from `src/common/math.h` (195), which returns `hypotf()`.
- **The OpenCL path:** `process_cl()` and `_process_cl_md()`, with `md_vignette`, `md_lens_correction` and `lens_man_vignette` in `data/kernels/basic.cl`.

**What 5.8.0 changed from 5.6.2 for this method** (`git log release-5.6.2..release-5.8.0 -- src/iop/lens.cc src/common/exif.cc src/common/dng_opcode.c src/common/interpolation.c`):

- Panasonic's RW2 distortion, a fifth type (47c223703e);
- `hypotf_refined` for `dt_fast_hypotf`, `fmaf` in the spline, the manual vignette's spline and the warp's positions, and the section's fast-math pragma removed (7f4c9078fc and the precision commits before it);
- the corrections done: chromatic aberration alone no longer reports distortion (6eca513300);
- DNG opcode payload sizes validated (e43fbf3f73), and OpcodeList3's GainMap read for demosaic and rawprepare (c7d98b58ea), which lens does not apply;
- the camera's shading compensation read (6cbfa5fe68), for the Lensfun method's warning;
- `dt_interpolation_compute_sample()` taking `floorf` and its border path from −1 (7e49ff48ec), which lens's clamped positions never reach (decision 166);
- the page's "use latest algorithm" a bauhaus toggle, and its message helpers (`dt_iop_clear_module_trouble_message`).

## Status

**Specified (decisions 25, 166 and 167); the operation is being built.** Fujifilm's corrections are read into the image context (Slices, 1), and so are Sony's (Slices, 7), a DNG's (Slices, 8), Olympus's (Slices, 9) and Panasonic's (Slices, 21). The operation's setup and geometry for them, 5.8.0's, are built in `apertrust-op-lens` (Slices, 2, 7, 8, 9 and 21), and so are its kernel in two passes and its registration (Slices, 4), and the manual vignette correction with the only manual vignette method (Slices, 10). Its five Fujifilm golden cases, two Sony ones, a DNG's, an Olympus one and two Panasonic ones are built, rendered by darktable 5.8.0, their input what darktable's module reads (decision 168), and pass (Slices, 5, 7, 8, 9 and 21; Golden results). The Lens Correction tool binds its embedded-metadata controls (Correction method, Corrections and Fine-tuning), Only manual vignette and the Manual vignette correction group's Strength, Radius and Steepness (`docs/tools/lens-correction.md`), and its Corrections done readout, Show vignette correction and Image scale's automatic scale are still to come. The readout's value reaches the tool as a computed value (decision 171; Setup, The corrections done).

This spec covers the embedded-metadata method only: darktable's `DT_IOP_LENS_METHOD_EMBEDDED_METADATA`, with the manual vignette correction that every method applies. The Lensfun method has a spec of its own, [lens-lensfun.md](lens-lensfun.md) (decision 165), whose build tasks follow this one's; it is marked here as the later part. darktable's module is large (4,702 lines of C++, three methods, two versions of the embedded algorithm), so the port is split into build tasks, listed in order under Slices.

**Golden cases:**

- built: darktable's tests 0145-lens-metadata-xtransIV-modversion-6 and 0146-lens-metadata-xtransIV-modversion-7 (`xtransIV.raf`, a Fujifilm X-T3 with a Sigma 18-50mm F2.8 DC DN), the only integration tests of the embedded method, two edited sidecars of test 0145, and six edited sidecars on raw.pixls.us corpus raws, two for Sony, one for a DNG, one for OM System and two for Panasonic, which darktable's test images do not cover (Test plan; decision 25).

darktable's integration tests at 5.8.0 (the submodule at 116004b927) still hold these two for the embedded method, their expected output unchanged since 5.6.2; no new test covers lens correction.

## Purpose

Lens correction removes a lens's optical flaws:

- barrel or pincushion **distortion**;
- transverse (lateral) **chromatic aberration**, where red and blue are imaged at slightly different sizes than green;
- **vignetting**, the darkening towards the corners.

The embedded-metadata method takes the corrections from the raw itself. Sony, Fujifilm and OM System (Olympus) cameras record the mounted lens's profile in the file, Panasonic's record their distortion, and a DNG can carry them as the WarpRectilinear and FixVignetteRadial opcodes.

Algorithmically, the metadata becomes, per channel, a piecewise-linear function of the normalised radius giving the input radius as a multiple of the output radius, and a piecewise-linear gain. Every output pixel samples each channel of the vignetting-corrected input at its own warped position with darktable's warp interpolator, bicubic by default. A user scale (and an automatic one) crops or extends the result, and fine-tunes from 0 to 2 scale each correction. A manual vignette correction, a radial gain shaped by strength, radius and steepness, applies first, in every method.

```mermaid
flowchart LR
    raw["Raw file:<br/>Sony, Fujifilm, Olympus,<br/>Panasonic tags<br/>or DNG OpcodeList3"] --> reader["apertrust-raw's reader"]
    reader --> ctx["Camera::lens_correction<br/>(image context)"]
    ctx --> setup["prepare: tables,<br/>automatic scale, tangents"]
    params["Parameters:<br/>fine-tunes, scale_md,<br/>manual vignette"] --> setup
    setup --> vignette["vignette:<br/>manual vignette gain,<br/>vignetting's divisor"]
    vignette --> kernel["main:<br/>per-channel bicubic warp"]
```

In Apertrust it is the operation behind the first pass's Lens correction tool, in the Complete workspace's Geometry tab (decisions 2 and 38; `docs/tools/README.md`, Lens correction). It is the first port that changes an image's geometry through the engine's maps (decision 16).

## Pipeline

- **darktable position:** 13.0 in the v5.0 order (`src/common/iop_order.c`, `v50_order`). It comes after demosaic (8.0), denoise (profiled) (9.0), bilateral (10.0), rotate pixels (11.0) and scale pixels (12.0), and before chromatic aberrations (`cacorrectrgb`, 13.5), haze removal (14.0), rotate and perspective (15.0) and orientation (16.0). The tests' sidecars use the v3.0 order (`iop_order_version` 2), which has it at 13.0 too.
- **Apertrust slot:** camera RGB 13, darktable's (decision 22), between denoise (profiled) (camera RGB 9, specified) and haze removal (camera RGB 14). Its row in `crates/operations/order.md`'s table, added with the kernel: `lens | camera RGB 13 | no | 13.0, after denoise (profiled), before chromatic aberrations and haze removal | Lens correction`.
- **Domain:** scene-referred, linear in and out.
- **Input and output:** RGBA in camera RGB (`default_colorspace()` is `IOP_CS_RGB`), white balanced by temperature, before the input colour profile. The output is in the same space and of the same size: lens has no `modify_roi_out`, so darktable's default keeps the input's size.
- **Assumes earlier modules:** demosaic. The corrections act on the camera's own red, green and blue, which is why the tool sits before colorin: per-channel warps do not commute with a matrix that mixes channels.
- **Layer support:** background only (`docs/tools/README.md`): it moves pixels, and its maps carry layers' masks (decision 16).
- **On by default:** no. darktable's lens correction is off until the user turns it on. `lens.cc` has no `init`, so `dt_iop_default_init` leaves `default_enabled` false, and no `init_presets`, so no workflow preset applies it (`_dev_auto_apply_presets` applies only presets marked auto-apply). Apertrust's manifest has `default_enabled` off.
- **darktable's tiling:** `_tiling_callback_md`: factor 4.5, maxbuf 1.5, overlap 4, align 1, with `IOP_FLAGS_TILING_FULL_ROI`, so darktable's tiling asks `modify_roi_in` for every tile's input. darktable-cli's export of the cases at `resourcelevel=reference` does not tile.

## Parameters

darktable params version 10, 356 bytes:

- `method`, `modify_flags`, `inverse` (enums, i32);
- `scale`, `crop`, `focal`, `aperture`, `distance` (f32);
- `target_geom` (enum);
- `camera[128]`, `lens[128]` (char);
- `tca_override` (gboolean);
- `tca_r`, `tca_b`, `cor_dist_ft`, `cor_vig_ft`, `cor_ca_r_ft`, `cor_ca_b_ft`, `scale_md_v1` (f32);
- `md_version` (enum);
- `scale_md` (f32);
- `has_been_set` (gboolean);
- `v_strength`, `v_radius`, `v_steepness` (f32);
- `reserved[2]` (f32).

The embedded-metadata method reads `method`, `modify_flags`, `cor_dist_ft`, `cor_vig_ft`, `cor_ca_r_ft`, `cor_ca_b_ft`, `md_version`, `scale_md`, `scale_md_v1` (version 1 only), `has_been_set` (in `commit_params`) and the manual vignette's `v_strength`, `v_radius` and `v_steepness`. Every other field is the Lensfun method's.

| Name | darktable field | Type | Range | Default | Meaning | Owner |
| --- | --- | --- | --- | --- | --- | --- |
| Correction method | `method` | choice | embedded metadata (0), Lensfun database (1), only manual vignette (2) | embedded metadata when the photo carries corrections, else Lensfun (`reload_defaults`) | which data correct the lens | Lens correction; the Lensfun method in [lens-lensfun.md](lens-lensfun.md) |
| Corrections | `modify_flags` | choice | none (0), all (7), distortion & TCA (5), distortion & vignetting (6), TCA & vignetting (3), only distortion (4), only TCA (1), only vignetting (2) | all; distortion & vignetting on a monochrome image | which corrections apply; bits TCA 1, vignetting 2, distortion 4 | Lens correction |
| Distortion | `cor_dist_ft` | f32 | 0 to 2 | 1 | fine-tune of the warp: 0 none, 1 the metadata's, 2 twice; for a DNG it scales the whole warp, its chromatic aberration included | Lens correction, Fine-tuning |
| Vignetting | `cor_vig_ft` | f32 | 0 to 2 | 1 | fine-tune of the vignetting correction | Lens correction, Fine-tuning |
| TCA red | `cor_ca_r_ft` | f32 | 0 to 2 | 1 | fine-tune of red's chromatic aberration (version 2; not DNG) | Lens correction, Fine-tuning |
| TCA blue | `cor_ca_b_ft` | f32 | 0 to 2 | 1 | fine-tune of blue's | Lens correction, Fine-tuning |
| Image scale | `scale_md` | f32 | 0.1 to 2 | 1 | the output's scale over the automatic scale; outside 0.1 to 2 `commit_params` uses 1 | Lens correction, Fine-tuning |
| Strength | `v_strength` | f32 | 0 to 1 | 0 | manual vignette correction's amount, shown as a percentage | Lens correction, Manual vignette correction |
| Radius | `v_radius` | f32 | 0 to 1 | 0.5 | radius of the uncorrected centre | Lens correction, Manual vignette correction |
| Steepness | `v_steepness` | f32 | 0 to 1 | 0.5 | steepness of the correction outside the radius | Lens correction, Manual vignette correction |
| Algorithm version | `md_version` | enum | version 1 (0), version 2 (1) | version 2 for a photo with corrections (`reload_defaults`) | the embedded algorithm: version 1 for edits made before darktable 4.4 | fixed: version 2 (Deliberate differences, 1) |
| Scale fine-tune | `scale_md_v1` | f32 | 0.9 to 1.1 | 1 | version 1's scale; outside its range an automatic scale | fixed: version 1 only |
| Set | `has_been_set` | gboolean | | false | darktable's bookkeeping: until a control changes, `commit_params` renders `reload_defaults`' values with the history's method | fixed: resolved by `ports/lens.rs` (Parameter versions) |
| Lensfun's | `inverse`, `scale`, `crop`, `focal`, `aperture`, `distance`, `target_geom`, `camera`, `lens`, `tca_override`, `tca_r`, `tca_b` | | | from the EXIF and lensfun's database | the Lensfun method ([lens-lensfun.md](lens-lensfun.md#parameters)) | Lens correction, the later part |
| | `reserved[2]` | f32 | | 0 | padding | none |

**The schema** (version 1, Apertrust's count), built:

- `method` and `modify_flags` as choices named from darktable's descriptions: `embedded_metadata`, `lensfun`, `only_vignette`; `none`, `all`, `distortion_tca`, `distortion_vignetting`, `tca_vignetting`, `distortion`, `tca`, `vignetting`;
- the four fine-tunes, `scale_md` and the manual vignette's three, with darktable's introspection ranges and defaults;
- `md_version`, `scale_md_v1` and `has_been_set` left out (fixed).

The schema holds Lensfun's fields under darktable's names, the camera's and the lens's names as text (decision 169, [lens-lensfun.md](lens-lensfun.md#parameters)). They are additions, so the version stays 1 (decision 43), and an edit saved before them takes them from the photo's defaults.

**Defaults from the image** (`Operation::defaults(image)`, as `reload_defaults`): `method` is `embedded_metadata` when the image context carries corrections and `lensfun` otherwise; `modify_flags` is `distortion_vignetting` on a monochrome image and `all` otherwise.

## Parameter versions

darktable's `legacy_params` migrates every version straight to 10. "Version 1 comes from ancient times and seems to be forgotten by now": it has no migration.

| Version | Change | Migration to 10 |
| --- | --- | --- |
| 2 | Lensfun only: `modify_flags` (lensfun's bits), `inverse`, `scale`, `crop`, `focal`, `aperture`, `distance`, `target_geom` (lensfun's type), `camera[52]`, `lens[52]`, `tca_override`, `tca_r`, `tca_b` | flags and lens type to darktable's enums; `tca_r` and `tca_b` swapped, as version 2 had them swapped; method Lensfun; fine-tunes, scales 1; `md_version` 2; `has_been_set` true; manual vignette 0, 0.5, 0.5 |
| 3 | `camera[128]`, `lens[128]` | as version 2, not swapped |
| 4, 5 | append `modified` | as version 3; `has_been_set` = `modified`, and `legacy_params` returns −1 when it is 0 |
| 6 | prepend `method`; enums darktable's own; append `cor_dist_ft`, `cor_vig_ft` before `modified` | kept; `cor_ca_*_ft` 1, `scale_md_v1` 1, `scale_md` 1; `md_version` 1 if the method is embedded metadata, else 2; `has_been_set` = `modified`, −1 when 0 |
| 7 | `modified` replaced by `cor_scale` | `scale_md_v1` = `cor_scale`; `md_version` as version 6; `has_been_set` false |
| 8 | append `cor_ca_r_ft`, `cor_ca_b_ft`, `scale_md_v1`, `md_version`, `scale_md` | kept; `has_been_set` false |
| 9 | append `has_been_set` | copied |
| 10 | append `v_strength`, `v_radius`, `v_steepness`, `reserved[2]` | current; the migrations above fill 0, 0.5, 0.5, 0 |

A return of −1 makes `dt_iop_legacy_params` report "auto init", which `dev_read_history` treats as success: it changes nothing but `has_been_set`.

**What the cases hold:**

- Test 0145 is version 6 with `method` embedded metadata, `modify_flags` all, both fine-tunes 1 and `modified` 0.
- Test 0146 is version 7 with `cor_scale` 0.97232.
- Both migrate to `md_version` 1 with `has_been_set` false. So `commit_params` ignores them and renders `reload_defaults`' values with the method kept: version 2, every correction, every fine-tune 1, `scale_md` 1, manual vignette off.
- Edited sidecars are version 10 with `has_been_set` true.

`ports/lens.rs` decodes versions 2 to 10 and applies the migration exactly ([lens-lensfun.md](lens-lensfun.md#parameter-versions)). A set edit holds its values, its camera's and lens's names among them, and a set edit of version 1 of the embedded algorithm is refused as not ported, as is one whose names are not UTF-8 or hold a control character. An edit not set holds only its method, and only when the method is not embedded metadata. The plan resolves the rest over `Operation::defaults` for the photo, `reload_defaults`: that is `commit_params`' defaults with `_get_method`'s fallback, since the photo's default method is embedded metadata exactly where it carries corrections and Lensfun where it does not. So the kernel gets what darktable renders.

## The metadata

### What darktable reads (`src/common/exif.cc`, `src/common/dng_opcode.c`)

On every raw darktable loads (`dt_imageio_open_rawspeed`, and LibRaw's loader for CR3), `dt_exif_img_check_additional_tags` reads the file's EXIF with Exiv2. It runs `_check_dng_opcodes`, then `_check_lens_correction_data`, which fill `dt_image_t::exif_correction_type` and `exif_correction_data` (`dt_image_correction_data_t`, a union by type). They are not kept in the library's database.

Each check overwrites the type when it finds its data, in this order: DNG opcodes, then Sony, Fujifilm, Olympus and Panasonic. Nothing resets it to none but a Fujifilm knot mismatch. The Sony, Fujifilm and Olympus checks need Exiv2 0.27.4 or later; Panasonic's does not. `_exif_read_exif_tag` finds a key and requires its value to be non-empty.

**Sony** (`CORRECTION_TYPE_SONY`; `sony.nc`, `distortion[16]`, `ca_r[16]`, `ca_b[16]`, `vignetting[16]`, all `short`):

- Tags 0x7037 DistortionCorrParams, 0x7035 ChromaticAberrationCorrParams and 0x7032 VignettingCorrParams, SSHORT, counts 17, 33 and 17 on every corpus ARW. All three come from `Exif.SubImage1` (the first SubIFD of IFD0, the ARW's raw image), or, if any is missing, all three from `Exif.Image` (IFD0, where darktable's own DNG export copies them).
- Valid when `nc = DistortionCorrParams[0]` is at most 16, `ChromaticAberrationCorrParams[0] = 2·nc` and `VignettingCorrParams[0] = nc`. Then `distortion[i] = D[i + 1]`, `ca_r[i] = C[i + 1]`, `ca_b[i] = C[nc + i + 1]`, `vignetting[i] = V[i + 1]` for i below nc.
- Units, from `_init_coeffs_md_v2`:
  - distortion is `1 + D · 2⁻¹⁴`, the input radius over the output radius;
  - chromatic aberration a factor `1 + C · 2⁻²¹` on red's and blue's;
  - vignetting a brightness `2^(0.5 − 2^(V · 2⁻¹³ − 1))`, 1 at V = 0.
- The knots are fixed: knot i at radius `(i + 0.5) / (nc − 1)`, the radius normalised to the half-diagonal.

**Fujifilm** (`CORRECTION_TYPE_FUJI`; `fuji.nc`, `cropf`, `knots[11]`, `distortion[11]`, `ca_r[11]`, `ca_b[11]`, `vignetting[11]`, `float`):

- Tags `Exif.Fujifilm.GeometricDistortionParams` (0xf00b), `ChromaticAberrationParams` (0xf00f) and `VignettingParams` (0xf010), SRATIONAL, in the RAF's own TIFF-like directory: the FujiIFD (0xf000) at the offset the RAF header holds at byte 100.
- `Exif.Fujifilm.CropMode` (0x104d, SHORT), in the Fujifilm maker note of the EXIF at the header's offset at byte 84.
- Exiv2's `toFloat` is the numerator over the denominator in f32, 0 for a denominator of 0.
- **X-Trans IV and V layout** (counts 19, 29, 19): nc 9. The knots are `D[1..9]`, which must equal `C[1..9]` and `V[1..9]` exactly, or the type becomes none. Distortion is `D[10..18]`, `ca_r` `C[10..18]`, `ca_b` `C[19..27]`, vignetting `V[10..18]`. The first value of each, as 3749/9, and the CA tag's last are not read.
- **X-Trans I to III layout** (counts 23, 31, 23): nc 11. The knots are `D[1..11]`. The CA tag lacks the first knot, 0, so knot 0 must be 0 in `D` and `V` and knots 1 to 10 must equal `C[1..10]`. Distortion is `D[12..22]`; `ca_r[0] = ca_b[0] = 0`, `ca_r[i] = C[i + 10]`, `ca_b[i] = C[i + 20]` for i from 1; vignetting `V[12..22]`.
- Any other counts: no Fujifilm correction (the GFX 50S's 17, 25 and 17).
- `cropf` = 1.25 when CropMode is 2 or 4 (the 1.25× crop modes), else 1, the tag missing included.
- Units:
  - distortion in percent, `1 + D / 100`;
  - chromatic aberration a factor `1 + C`;
  - vignetting the brightness in percent, `V / 100`.
- The knots are radii normalised to the half-diagonal, multiplied by `cropf`. On the X-Trans IV raws the last is 1506/1420 = 1.0606, past the corner.

**DNG** (`CORRECTION_TYPE_DNG`; `dng.planes`, `cwarp[3][6]`, `centre_warp[2]`, `cvig[5]`, `centre_vig[2]`, `has_warp`, `has_vignette`, `float`):

- Tag OpcodeList3 (51022) from `Exif.SubImage1`, or, if missing, `Exif.Image` (a DNG without a preview has its opcodes in IFD0), bytes as stored (`Exiv2::invalidByteOrder`). OpcodeList2, read beside it, holds the gain maps rawprepare applies, not lens correction's.
- The list is big-endian: a u32 count, then per opcode a u32 id, a u32 version, u32 flags and a u32 parameter size, then the parameters. `has_warp`, `has_vignette` and `has_gainmap` start false. 5.8.0 validates every size: a list shorter than its header, an opcode header past the buffer, or parameters past the buffer stop the parse, keeping what came before. The flags (optional, skippable for previews) are only logged.
- **WarpRectilinear** (id 1): u32 planes, which must be 1 or 3 (otherwise the parse stops); per plane six doubles, `kr0`, `kr1`, `kr2`, `kr3`, `kt0`, `kt1`; then the centre, two doubles; stored as floats. Parameters shorter than the planes need stop the parse. Sets `has_warp` and type DNG. darktable uses only `kr0` to `kr3`: the tangential `kt0`, `kt1` and the centre are ignored, the centre taken as the image's. A later WarpRectilinear replaces an earlier one.
- **FixVignetteRadial** (id 3): five doubles `k0` to `k4`, then the centre; shorter parameters stop the parse. Sets `has_vignette` and type DNG; the centre is ignored.
- **GainMap** (id 9), new in 5.8.0: kept for demosaic (a mosaic) or rawprepare (a linear DNG), which multiply it in after demosaic. It sets `has_gainmap` but not the type, so a DNG whose OpcodeList3 holds only a GainMap has no lens correction. It is not this port's: it joins demosaic's and rawprepare's ports at the project's move to 5.8.0 (decision 166). No corpus DNG's OpcodeList3 holds one.
- Units, from the DNG specification as darktable evaluates it, both with r normalised to the half-diagonal:
  - the warp is `kr0 + kr1 r² + kr2 r⁴ + kr3 r⁶`, the input radius over the output radius per plane (red, green, blue);
  - the vignetting gain is `1 + k0 r² + k1 r⁴ + k2 r⁶ + k3 r⁸ + k4 r¹⁰`, by which a pixel is multiplied.

**Olympus and OM System** (`CORRECTION_TYPE_OLYMPUS`; `olympus.has_dist`, `dist[4]`, `has_ca`, `ca[6]`, `float`):

- Tags 0x150a and 0x150c of the Olympus maker note's ImageProcessing IFD (0x2040), Exiv2's `Exif.OlympusIp.0x150a` and `0x150c`, FLOAT. They are unnamed in Exiv2 and ExifTool alike: Exiv2 lists them only with `-u`, ExifTool only with `-u` as `Olympus_ImageProcessing_0x150a`.
- 0x150a with count 4: `dist[i]` its values; `has_dist` when any of the first three is non-zero (no correction is "0 0 0 1"). 0x150c with count 6: `ca[i]`; `has_ca` when any is non-zero. Type Olympus when either holds.
- Units:
  - `dist[0..2]` are `dk2`, `dk4`, `dk6` and `dist[3]` is `drs`, the corner's radius: the input radius `Rin = Rout·drs·(1 + dk2 (Rout·drs)² + dk4 (Rout·drs)⁴ + dk6 (Rout·drs)⁶)`, both normalised to their corners;
  - `ca` is `car0`, `car2`, `car4`, `cab0`, `cab2`, `cab4`: red's input radius `Rin·((1 + car0) + car2 Rin² + car4 Rin⁴)`, blue's likewise;
  - no vignetting.

**Panasonic** (`CORRECTION_TYPE_PANASONIC`, new in 5.8.0; `panasonic.a`, `b`, `c`, `scale`, `float`):

- Tag 0x0119 of the RW2's IFD0, Exiv2's `Exif.PanasonicRaw.0x0119`, or `Exif.Image.0xf119` where darktable's own TIFF or DNG export copied it. Undefined, 32 bytes, read as sixteen little-endian `int16` `v[0..15]`.
- Valid when the low nibble of `v[7]` is 1 (distortion correction on). darktable does not check `v[12]`, 2500 by ExifTool's notes.
- `scale = 1 / (1 + v[5] / 32768)`, `a = v[8] / 32768`, `b = v[4] / 32768`, `c = v[11] / 32768`, in f32.
- Units: `Ru = Rd + scale · (a Rd³ + b Rd⁵ + c Rd⁷)`, with Rd the distorted (input) radius and Ru the undistorted (output) one, both normalised to the half-diagonal. No chromatic aberration or vignetting.

**The camera's shading compensation** (`dt_image_t::exif_shading_compensation`, new in 5.8.0; `_check_shading_compensation`): true where Panasonic's maker note tag 0x008a (`Exif.Panasonic.0x008a`) or Olympus's CameraSettings tag 0x050c (`Exif.OlympusCs.0x050c`, ShadingCompensation) has one value, 1. The camera then brightened the corners in the raw data itself. Only the Lensfun method's warning reads it ([lens-lensfun.md](lens-lensfun.md#the-shading-warning)).

### On the corpus

Read with Exiv2 0.28.9's command-line tool (`exiv2 -u -pv` with darktable's keys) on the 40 raw.pixls.us samples and darktable's five test images, applying darktable's checks by hand:

| Raw | darktable's type | Data |
| --- | --- | --- |
| Sony ILCE-7RM5, lossless large (FE 50mm F1.2 GM) | Sony | nc 16; vignetting up to 13312 (×2.06 at the last knot), distortion −79 to +168 |
| Sony ILCE-7RM5, lossless small | Sony | nc 16, as the large one; a 3-component image, not a mosaic |
| Sony ILCE-1 (FE 135mm F1.8 GM), lossy | Sony | nc 16, distortion up to 124, vignetting up to 2512 |
| Sony ILCE-6400 (E PZ 18-105mm F4 G OSS), lossy | Sony | nc 11, distortion up to 2156 (+13% at the last knot) |
| `hlrecovery.arw` (darktable's images) | none | distortion's nc 11, vignetting's 16: darktable's check fails |
| Fujifilm X-T5, X-H2S, X-E4, X100VI; `xtransIV.raf` (X-T3), `mire1-xtrans.raf` (X-T4) | Fujifilm, X-Trans IV and V layout | CropMode 0; the X100VI's distortion all 0, its lens fixed |
| Fujifilm GFX 50S | none | counts 17, 25, 17, a layout of 8 knots that darktable does not read |
| Leica Q2 DNG | DNG | WarpRectilinear, 3 planes (kr1 about −0.048, kr2 −0.098, kr3 0.055); no FixVignetteRadial |
| Google Pixel 4a DNG | DNG | WarpRectilinear, 1 plane, the identity (kr0 1, the rest 0); its OpcodeList2 holds four GainMaps, rawprepare's, not lens's |
| GoPro HERO5 Black GPR | DNG | WarpRectilinear in IFD0, 3 planes, chromatic aberration only (red ×1.00037, blue ×1.00019); rawler cannot decode GPR |
| OM System OM-1 Mark II (M.12-40mm F2.8) | Olympus | `dist` −0.0200, 0.0112, −0.0032, 1; `ca` non-zero |
| Olympus E-M1 Mark III, 80 MP high resolution (M.12-40mm F2.8) | Olympus | `dist` 0.0070, 0.0062, −0.0028, 0.98977; `ca` non-zero |
| Panasonic DC-GH6 | Panasonic | `a` 0.03088, `b` −0.01910, `c` 0.00348, `scale` 1.00098; `f(1)` = 1.0153; shading compensation off |
| Panasonic DC-S5M2, mechanical shutter and 96 MP high resolution | Panasonic | `a` 0.01001 and 0.01007, `b` −0.01135 and −0.01132, `c` −0.00372, `scale` 1.00512 and 1.00503; `f(1)` = 0.9949 and 0.9950; shading compensation on |
| The other DNGs (Adobe DNG Converter's EOS 5D Mark III pair, iPhone 12 Pro, Pentax K-1 Mark II, Leica M Monochrom), Canon, Nikon, Pentax PEF, Phase One, Samsung, Sigma, Hasselblad | none | the lossy DNG has OpcodeList2 only |

No corpus raw has a FixVignetteRadial opcode or the X-Trans I to III layout. `f(1)` is Panasonic's `1 + scale · (a + b + c)`, the corner's output radius over its input radius. The two Olympus raws' ShadingCompensation is 0. The Panasonic rows were decoded by hand from Exiv2 0.28.9's bytes, as darktable decodes them.

### The corrections in the image context

The corrections reach the operation through the image context (decision 25, amending decisions 21 and 24):

- `apertrust-raw` reads them into `RawImage::lens_correction`, an enum of darktable's types, each holding `dt_image_correction_data_t`'s values as darktable stores them: DNG's, Sony's, Fujifilm's, Olympus's and Panasonic's, the fifth, read now, and the shading compensation into `RawImage::shading_compensation` (decision 166).
- `apertrust-engine::raw` copies them to `apertrust_plugin::Camera::lens_correction: Option<LensCorrection>`, as it copies the other camera fields, and `Camera::shading_compensation: bool`.
- All the maths stays in the operation. The tool reads the corrections for darktable's conditions on its rows.
- The lens's identity, focal length, aperture and distance join with Lensfun's method, as `Camera::exif_lens` ([lens-lensfun.md](lens-lensfun.md#the-lenss-identity)).

Fujifilm's are read today (Slices, 1), Sony's (Slices, 7), a DNG's (Slices, 8), Olympus's (Slices, 9) and Panasonic's (Slices, 21), and the shading compensation (Lensfun's task 13). `crates/raw/tests/identity.rs` holds the flag of every corpus raw to Exiv2's dump: on for the two S5M2 raws, off for the GH6, both Olympus raws and every other raw.

### The reader in `apertrust-raw`

The reader is Apertrust's own, over rawler's public TIFF and maker-note parsers (decision 25), with no C or C++ (decision 5) and no new dependency. rawler 0.8.0 (LGPL-2.1) is already the decoder, so the tags come from the same bytes the decoder trusts, and the corpus test pins the values. It re-reads the file's IFDs once, a few milliseconds beside the decode.

| Type | What rawler offers | The reader |
| --- | --- | --- |
| DNG | Its decoder exposes its IFDs, `Decoder::ifd(WellKnownIFD::Root)`, `Raw` and `VirtualDngRawTags`, but darktable's keys name IFDs by place, not role: `Exif.SubImage1`, the first SubIFD, else `Exif.Image`, IFD0. `GenericTiffReader` over the file, the parse Sony's reader makes and shares, gives exactly those, the entry's UNDEFINED bytes as stored. rawler does not parse opcodes. | `GenericTiffReader`: the first SubIFD's OpcodeList3, else IFD0's, and a port of `dt_dng_opcode_process_opcode_list_3` with every size check, a GainMap's included, about 100 lines (built) |
| Sony | The ARW decoder parses the TIFF structure, the raw IFD with tags 0x7032 to 0x7037 included (named in `rawler::tags::ExifTag`), but implements no `Decoder::ifd`. Its TIFF parser is public: `rawler::formats::tiff::GenericTiffReader::new` over the file follows SubIFDs, and `IFD::get_entry` gives the SSHORT values, read as Exiv2's `toLong` reads them. | `GenericTiffReader`: the first SubIFD's three tags, else IFD0's, and darktable's check, every index checked, about 50 lines (built) |
| Fujifilm | rawler parses the FujiIFD into its RAF decoder's private IFD (`decoders::raf::parse_raf` is private) and names 0xf00b, 0xf00f and 0xf010 in the public `decoders::raf::FujiIFD`, CropMode in `RafMakernotes`. Its public `IFD::new_root_with_correction` reads the FujiIFD from the header's pointer as `parse_raf` does, and `IFD::parse_makernote` the Fujifilm maker note for CropMode. | The FujiIFD and maker note as `parse_raf` finds them, darktable's two layouts and the knot check, about 40 lines (built) |
| Olympus | `rawler::decoders::orf::parse_makernote(reader, exif_ifd)` is public and returns the maker note with its ImageProcessing IFD as a sub-IFD, for a note headed "OLYMPUS" or "OM SYSTEM", where 0x150a and 0x150c are FLOAT. It parses no CameraSettings IFD, where 0x050c is the shading compensation: that one is reached as `apertrust-raw`'s `olympus_directory` reaches it for the gradation (built, `tags.rs`). | `orf::parse_makernote` inside `catch_unwind`, for those two headers alone, about 40 lines: it slices the note unchecked and `assert!`s on an OM System note's byte order, so a panic there reads as no correction (built) |
| Panasonic | The RW2 decoder is built on `GenericTiffReader` over the file (RW2's header, `IIU`, is TIFF's with its own magic, which rawler's parse takes). IFD0 holds 0x0119, which `rawler::tags::TiffCommonTag` names `MaxSampleValue` by its number, so it is looked up by number; a TIFF or DNG that darktable exported holds the same bytes in IFD0's 0xf119. Exiv2 names an RW2's IFD0 PanasonicRaw and any other TIFF's Image, so darktable's two keys are an RW2's 0x0119 and another TIFF's 0xf119, never a TIFF's MaxSampleValue. The maker note, with 0x008a, is in the EXIF of the JPEG the RW2 embeds, and starts with "Panasonic" and three NULs, a header `IFD::parse_makernote` does not skip, so `IFD::new` reads the directory after it, its offsets from that EXIF's TIFF header. | `GenericTiffReader`, the parse the other readers share: an RW2's IFD0 0x0119, another TIFF's 0xf119, of 32 bytes of any type as Exiv2's `size()` counts them, written out as Exiv2's `copy` does, darktable's nibble check and arithmetic, about 40 lines (built); the shading flag from the maker note (built, `tags.rs`) |

Two details of rawler's Fujifilm parsing matter:

- Its SRATIONAL to f32 is Exiv2's arithmetic, `n as f32 / d as f32`, but infinite for a zero denominator, where Exiv2 gives 0. The reader gives 0 (Deliberate differences, 3).
- rawler files the 0xF000 directory under its entry's TIFF type, 13, not its tag, so the reader looks the three tags up below the second structure's root (`get_entry_recursive`), as Exiv2 finds them by key.

rawler implementing `Decoder::ifd` for ARW, RAF and ORF (the raw IFD, the FujiIFD and the maker notes) would shrink the readers to lookups, and `orf::parse_makernote` could return an error where it now panics. That request is to be filed upstream once Apertrust's repository is public; it is a release away, so it blocks nothing. Meanwhile the Olympus reader catches the panic itself.

exiftool-rs (decision 50's metadata library, GPL-3.0-or-later, on `deny.toml`'s list) is not used for this part. Its documented API (0.7.3) reads tags by name as print-converted strings; ExifTool names neither 0x150a nor 0x150c and gives OpcodeList3 as an unparsed blob, so the opcode parser would be needed anyway; and it would bring a large dependency for four tag groups. It can be reconsidered when the metadata spike reads maker notes for the rest of the app.

## Setup on the CPU (`commit_params`, `_commit_params_md`)

From the parameters and the image context's corrections, in `crates/op/lens/src/setup.rs`, `prepare`.

### Defaults and the identity

- **Defaults** (`commit_params`): `has_been_set` false renders the defaults with the method kept, `_get_method`: embedded metadata without corrections falls back to Lensfun. That is `ports/lens.rs`'s job (Parameter versions); Apertrust's edits always hold their values.
- **Monochrome:** the TCA bit is cleared from the data's flags (`dt_image_is_monochrome`). The tables come from the parameters' flags, so a monochrome image whose parameters ask for TCA keeps it in the tables, as in darktable.
- **No corrections or no flags:** `nc = 0` when the image has no corrections (`_have_embedded_metadata`), and `nc = 0` or `modify_flags` none copies the input to the output.

### Tables, version 2 (`_init_coeffs_md_v2`)

The setup builds knots `knots_dist[16]`, `knots_vig[16]`, values `cor_rgb[3][16]` and `vig[16]`, and `nc`, per type, in f32 as darktable computes them. `ft_d`, `ft_v`, `ft_r`, `ft_b` are the fine-tunes; the flags are the parameters'.

**Sony:**

- `nc` from the data. `knots_dist[i] = knots_vig[i] = (float)(i + 0.5) / (nc − 1)`.
- `cor_rgb[c][i] = ft_d · D[i] · 2⁻¹⁴ + 1` with distortion on, else 1.
- With TCA on, `cor_rgb[0][i] *= ft_r · R[i] · 2⁻²¹ + 1` and `cor_rgb[2][i] *= ft_b · B[i] · 2⁻²¹ + 1`.
- `vig[i] = 2^(0.5 − 2^(ft_v · V[i] · 2⁻¹³ − 1))` with vignetting on, else 1.

**Fujifilm:**

- A knot `(0, 1)` comes first when the first knot is above 0 (none for the X-Trans I to III layout, whose first knot is 0): `knots_in = 0`, `cor_rgb_in = 1`, CA 0, `knots_vig = 0`, `vig = 1`.
- Then, for each of the data's knots (there are `ncin` of them):
  - `knots_in = knots_vig = cropf · knot`;
  - `cor_rgb_in = ft_d · D / 100 + 1` (whatever the flags);
  - `cor_ca_r_in = ft_r · R`;
  - `cor_ca_b_in = ft_b · B`;
  - `vig = 1 − ft_v · (1 − V / 100)` with vignetting on, else 1.
- The distortion spline is then turned from the input's radius to the output's. For i from 0 to 15: `rin = i / 15`, `m = L(knots_in, cor_rgb_in, ncin, rin)`, `knots_dist[i] = rin / m`, `cor_rgb[c][i] = m` with distortion on, else 1. With TCA on, `cor_rgb[0][i] *= L(knots_in, cor_ca_r_in, ncin, rin) + 1`, and blue likewise. `nc = 16`.
- So the knots move with the distortion even while distortion is off, and the vignetting table keeps `ncin` (10) knots but is read with `nc = 16` (Precision).

**DNG:**

- `nc = 16`, `knots_dist[i] = knots_vig[i] = r = i / 15`, tables 1.
- With `has_warp` and distortion or TCA on, per plane: `r_cor = kr0 + kr1 r² + kr2 r⁴ + kr3 r⁶` (`powf(r, 2.0f)` and so on), `cor_rgb[c][i] = ft_d · (r_cor − 1) + 1`. One plane copies to all three.
- With `has_vignette` and vignetting on: `dvig = k0 r² + k1 r⁴ + k2 r⁶ + k3 r⁸ + k4 r¹⁰`, `vig[i] = 1 / (1 + ft_v · dvig)`.
- The TCA fine-tunes are not read: a DNG's chromatic aberration is in its warp.

**Olympus:**

- `drs, dk2, dk4, dk6` from `dist` with `has_dist`, else 1, 0, 0, 0; `car0, car2, car4, cab0, cab2, cab4` from `ca` with `has_ca`, else 0.
- `nc = 16`, `knots_dist[i] = knots_vig[i] = r = i / 15`.
- With distortion on: `rs2 = (r · drs)²`, `r_cor = drs · (1 + rs2 (dk2 + rs2 (dk4 + rs2 · dk6)))`, `cor_rgb[c][i] = ft_d · (r_cor − 1) + 1`; else 1.
- With TCA on and `r > 0`: `rd = cor_rgb[1][i] · r`, `rd2 = rd²`, `cor_rgb[0][i] += ft_r · rd · (car0 + rd2 (car2 + rd2 · car4)) / r`, and blue with `cab`.
- `vig[i] = 1`.

**Panasonic** (5.8.0):

- `nc = 16`, `knots_dist[i] = knots_vig[i] = r = (float)i / (float)(nc − 1)`.
- With distortion on, the input radius `rd` for the output radius `r` by two fixed-point steps from `rd = r`: `rd2 = rd · rd`, `rd4 = rd2 · rd2`, `rd6 = rd4 · rd2`, `f = 1 + scale · (a · rd2 + b · rd4 + c · rd6)`, then `rd = r / f` where `f > 1e-6`, else `r`. Then `dr = rd / r` where `r > 0`, else 1, and `cor_rgb[c][i] = ft_d · (dr − 1) + 1` for all three channels; else 1.
- `vig[i] = 1`. The TCA fine-tunes are not read; the three channels' tables are equal.

### The automatic scale and `scale_md`

The end of `_init_coeffs_md_v2`, for every type:

1. `iwd2 = 0.5 · W`, `iht2 = 0.5 · H`, with W × H the lens's input at full resolution: darktable's `img->p_width`, `p_height`, rawprepare's output; Apertrust's `ImageContext` width and height, the developed image before any geometry.
2. `srr = min(iwd2, iht2) / hypot(iwd2, iht2)`, `hypotf` in 5.8.0 (`hypotf_refined`), where 5.6.2 took `sqrtf(iwd2² + iht2²)`.
3. `scale` is the largest of `L(knots_dist, cor_rgb[c], nc, x)` over the three channels and `x = srr + (1 − srr) · k / 199`, k from 0 to 199 (`float` k, as darktable's loop counts).
4. `knots_dist[i] *= scale` and `cor_rgb[c][i] /= scale`, so the spline becomes `x ↦ f(x / scale) / scale`. `knots_vig` is not scaled.

darktable's comment calls it the scale that shows the largest visible image box after the correction, walking the radii from the shorter edge's midpoint to the corner.

On test 0145's X-T3 data, emulated in f32 at 6240 × 4160 (the case's real size comes with its render): `scale` 0.96804, the output corner sampling green at input radius 0.9528 and red and blue within 3·10⁻⁴ of it, the vignetting gain 1.93 at the corner.

**`scale_md`** is the parameter, or 1 outside 0.1 to 2.

### The linear spline

`L(xi, yi, n, x)` (`_interpolate_linear_spline`):

- `yi[0]` for `x < xi[0]`;
- otherwise the first segment i from 1 with `xi[i−1] ≤ x ≤ xi[i]`: `dydx = (yi[i] − yi[i−1]) / (xi[i] − xi[i−1])`, then `fmaf(x − xi[i−1], dydx, yi[i−1])`, one rounding for the product and the sum (5.8.0);
- past every segment, `yi[n−1]`.

### Version 1, not ported

`_init_coeffs_md_v1` and `_get_autoscale_md_v1`, recorded for completeness (Deliberate differences, 1):

- `scale = 1 / scale_md_v1`, or an automatic `scale_md_v1` when it lies outside 0.9 to 1.1: the largest of the splines at scale 1 over `x = 0.5 + 0.5 · k / 199`, 1 for a DNG.
- Sony: the version 2 tables times `scale`, chromatic aberration without fine-tunes, `vig` squared.
- Fujifilm: `knots = cropf · knot`, `cor_rgb = (ft_d · D / 100 + 1) · scale`, CA `× (C + 1)` without fine-tunes, `vig = (1 − ft_v (1 − V / 100))²`, `nc` the data's.
- DNG: version 2's tables times `scale`.
- Olympus: none (`nc = 0`).
- Panasonic: none (`nc = 0`); its branch is version 2's alone.
- No automatic scale of the knots.

### The manual vignette's spline

`_init_vignette_spline`, in f64, stored as f32: `spline[i] = v + mul · tanh(b · (1 − i / 511))` for i from 0 to 511, with `v = v_steepness`, `b = 1 + 10 · v_radius`, `mul = −v / tanh(b)`. It is 0 at the centre and `v` at the corner. Its strength is `2 · v_strength`. `ManualVignette::spline` builds it where the strength is above 0, and the kernel's table holds it after the splines' six rows, 2,048 bytes; the uniforms hold `2 · v_strength`, or 0 where it is off.

### The corrections done

`_check_corrections_md` is the module's readout, computed only in darktable's preview pipe:

- TCA when the flag is on and the three channels' tables differ anywhere;
- vignetting when the flag is on and `vig` differs from 1 by more than 1e-7 anywhere;
- distortion when the flag is on and green's table varies with the radius: some `cor_rgb[1][i]` differs from `cor_rgb[1][0]` by more than 1e-7 (5.8.0). Every table is divided by the automatic scale, so a constant green is a scaling, and chromatic aberration alone moves only red and blue. 5.6.2 reported distortion where any channel differed from 1, which the automatic scale made almost always true.

The readout shows the description of the `modify_flags` value with those bits ("all", "distortion & TCA", …).

The operation crate offers `corrections_done(params, image)`, a pure port of 5.8.0's `_check_corrections_md` (decision 25), and beside it the Lensfun method's shading warning, `shading_overcorrected(params, image)` ([lens-lensfun.md](lens-lensfun.md#the-shading-warning)), both built. Each reaches the tool through the session, which holds the operations, by its own path (decision 171, built):

- **The corrections done** is `Operation::computed("corrections_done")`, what `corrections_done` gives: the option of `modify_flags` whose bits they are, a whole number from 0 to 7, none where the embedded method refuses. The session reports it in `ToolState::computed` on each values report while its row shows, as it reports exposure's computed value.
- **The shading warning** is a note the Lensfun method's `prepare` returns, `shading_overcorrected`, which the session reports in `ToolState::notes` and which turns on the tool's warning line of its id ([lens-lensfun.md](lens-lensfun.md#tool-binding-notes)).

The renderer draws the words of that `modify_flags` option, the tool's readout row its own task. `apertrust-tools` stays free of operation crates (decision 28).

## Per pixel (`process`, `_process_md`)

At the pipe's scale s:

- `w2 = 0.5 · s · W`, `h2 = 0.5 · s · H` (darktable's `0.5f * roi_in->scale * piece->buf_in.width`, not half the scaled image's integer width);
- `ρ0 = 1 / hypot(w2, h2)`, and every radius below a `hypot` (5.8.0's `hypotf_refined`, which returns `hypotf`);
- `(X, Y)` is an output pixel's absolute position at the pipe's scale, `(x, y)` an input pixel's.

In processing order:

1. **Manual vignette** (`process`, `_preprocess_vignette`; every method, when `v_strength > 0`): for every input pixel of the input region, `ρ = hypot(x − w2, y − h2) · ρ0`. Then `g = max(0, 2 · v_strength · S(ρ))`, and the pixel becomes `(1 + g) · rgb`. `S` is the 512-entry spline read as `_calc_vignette_spline` reads it. From ρ ≥ 1 it is the last entry. Otherwise `t = ρ · 511`, `i = (int)t`, and the value is `fmaf(S[i+1] − S[i], t − trunc(t), S[i])`. Alpha is kept, or becomes `g` while the mask is shown (a darkroom view state, not ported).
2. **Nothing to do** (`!d->nc || modify_flags == NONE`): the output is the input region copied, after step 1.
3. **Vignetting** (with the vignetting flag on): for every input pixel of the input region, it takes the same `ρ` (`cx = x − w2`, with no `scale_md`). Then `sf = L(knots_vig, vig, nc, ρ)`, and all four channels are divided by `max(1e-4, sf)`, alpha included.
4. **Distortion and chromatic aberration** (always, once step 2 passed; with distortion and TCA off the tables are 1 and the warp is the image scale alone). For every output pixel, `cx = (X − w2) · (1 / scale_md)`, `cy` likewise, `ρ = ρ0 · hypot(cx, cy)`. Per channel c, alpha taking green's: `d = L(knots_dist, cor_rgb[c], nc, ρ)`, `xs = clamp(fmaf(d, cx, w2) − roi_in.x, 0, roi_in.width − 1)`, `ys` likewise. The channel is sampled at `(xs, ys)` of step 3's buffer by the warp interpolator (below). There is no clamp on the output: the bicubic's overshoot can leave small negatives near edges, which are kept.

**Two passes for the render, one for the derivatives** (decision 167), as darktable's two loops:

- **`vignette`,** per pixel over the input region: steps 1 (the manual vignette's gain, its 512-entry spline in the table after the splines' rows and `2 · v_strength` in the uniforms) and 3, into image-shaped scratch of the input region, 16 bytes a pixel, each value rounded as darktable's buffer rounds it. `prepare` leaves it out where neither applies (strength 0 and the vignetting flag off), and `main` then reads the input. Where step 2 copies (no knots, the flags none, or the only manual vignette method), `vignette` alone runs, step 1 into the output, with no knots and no flags in its uniforms, so the derivative entry points bound as it give 0, every fine-tune's derivative there.
- **`main`,** the warp: step 4 per channel from the scratch. It runs wherever step 2 does not copy, the manual vignette on or not: where the tables keep every position and every brightness, it is the identity at the manual vignette's strength 0 and runs no pass, but with the gain it runs, as darktable runs it, so the fine-tunes' derivatives are there.
- **`lens_forward_diff` and `lens_backward`,** the warp pass's derivative entry points, are bound as `main` is, as the engine binds an operation's derivatives (decision 11), so they read the scratch `main` samples. At each of the 48 taps a pixel they recompute step 3's brightness `sf` and its tangents, and move the tap's value `s = v / sf` by `−s · dsf / sf`, its derivative. So the four fine-tunes' derivatives are exact through both passes, and no tangent image is held. Their primal is `main`'s, bit for bit, since every tap's value is the one `main` reads.

The kernel binds the image `main` samples at binding 0, the input's place: the scratch, or the operation's input where `vignette` does not run. `vignette` writes the scratch at binding 1, the output's place. So both passes are image to image, and the derivative entry points, which read binding 0, take whichever `main` took.

Measured on the M4 (release build, median of 15 rounds of GPU time, Metal), on the X-T3's tables at darktable's defaults, before the refined hypot's residual moved to `square_residual`; a re-run on the M4 is pending:

| Pass | 26 MP (6240 × 4160) | 60 MP (9504 × 6336) |
| --- | --- | --- |
| `vignette` | 9.4 ms | 22.7 ms |
| `main`, from the scratch | 42.3 ms | 99 ms |
| Both, every correction | 52 ms | 122 ms |
| `main` alone, the warp without vignetting | 42 ms | 99 ms |

The kernel's first, one-pass form, to 5.6.2's arithmetic, took 137 and 320 ms with every correction and 36 and 85 ms for the warp alone. So two passes take 2.6 times less. The warp's 5.8.0 arithmetic, the refined hypot and the fused positions, costs it about 6 and 14 ms of the difference. The scratch is about 61 MB for a 2400 × 1600 viewport, and a tile's input region in a tiled export.

### The warp interpolator

`dt_interpolation_new(DT_INTERPOLATION_USERPREF_WARP)` takes darktable's preference "pixel interpolator (warp)": bicubic by default, with bilinear and lanczos2 its other choices. The golden harness's fresh configuration leaves it at bicubic. 5.8.0 builds `interpolation.c` without fast-math or contraction, so its sums are unfused, in the order below. `dt_interpolation_compute_sample` with bicubic (width 2):

- **Taps per axis** from `_compute_upsampling_kernel`: `f = ⌊t⌋ − 1`, first tap `u = t − f` in [1, 2), the four weights `k(u)`, `k(u − 1)`, `k(u − 2)`, `k(u − 3)` by `_maketaps_bicubic`. That is Keys' cubic with a = −0.5: for `|v| ≤ 1`, `((3v² − 5|v|) · |v| + 2) · 0.5`; else `(|v| · (5|v| − 8 − v²) + 4) · 0.5`. The norm is 1 by construction.
- **The sample** is `Σᵢ kv[i] · Σⱼ kh[j] · I(ix − 1 + j, iy − 1 + i)`, `ix = (int)floorf(xs)` in 5.8.0, summed in that order, times `1 / (normh · normv)`, which is 1.
- **At the borders** of the buffer, the region `roi_in` (in Apertrust the bounds in every tile, Geometry), rows and columns reflect without repeating the edge (`_mirror`: `−i` below 0, `2 · max − i` above `max`). The inside and border paths do the same arithmetic. 5.8.0's border path starts at `ix ≥ −1` where 5.6.2's started at 0.
- **The shared module** (`apertrust_color::interpolation`, decision 123) takes 5.8.0's `floorf` and its border path from −1, as rotate and perspective does. Lens correction's positions are clamped to `[0, width − 1]` first, where `floorf` and truncation agree and the −1 path is never reached, so its samples are the same under 5.6.2's code. The kernel sums one channel from `Pixel4c`'s taps and indices, `dt_interpolation_compute_sample`'s arithmetic, in `lens.slang`, for both methods.

With fine-tunes 0 and `scale_md` 1 every table is 1 and every position an integer, where the bicubic weights are exactly 1, 0, 0, 0: the output equals the input bit for bit on finite values.

## Geometry (`modify_roi_in`, `distort_transform`, `distort_backtransform`)

### darktable's maps for this method

- **No `modify_roi_out`:** the output has the input's size (darktable's default copies the region).
- **`_modify_roi_in_md`:** the input region is the output region, unless `nc = 0` or the flags are none. Otherwise, at the region's scale (`orig_w = scale · W`, `w2 = 0.5 · orig_w`):
  1. It sweeps the output region's top and bottom rows and left and right columns through all three channels' maps (step 4's `d · cx + w2`, without the clamp), for the bounding box `[xm, xM] × [ym, yM]`.
  2. With the interpolator's width `iw1` (2 for bicubic) and `iw2 = 2 · iw1`: `x = (int)(xm − iw1)`, `y = (int)(ym − iw1)`, `width = (int)(xM + iw2 − xm + 1)`, `height` likewise, each truncated as darktable's float-to-int assignments do.
  3. It clamps `x` to `[0, ⌊orig_w − 2⌋]`, `width` to `[1, ⌊orig_w⌋ − x]`, and `y` and `height` likewise.

  Sweeping the border is enough while each channel's map `ρ ↦ ρ · d(ρ)` increases with ρ: the map keeps rays from the centre and their order, so an interior point lands between two border points' images.
- **`_distort_backtransform_md`** (an output point to the input, at full resolution, `w2 = 0.5 · W`): green's map, `(d · cx + w2, d · cy + h2)`, with `cx = (px − w2) / scale_md` and the radius through `hypot`. The product and sum are written unfused here, where `_process_md` writes `fmaf`; darktable's release `-ffast-math` may fuse them, so `backward` matches the kernel's positions within the last bit, not bit for bit.
- **`_distort_transform_md`** (an input point to the output): a fixed-point iteration on green's map, starting at the point itself. Up to 10 times: `cx`, `cy` from the estimate, the residual `target − (d · cx + w2)` per axis; stop when both are under 0.5 pixels, else add the residual, times `scale_md` (Deliberate differences).
- **`_distort_mask_md`:** step 4 on one channel with green's map and `fmaf` positions, the result clipped to [0, 1]; for layers' masks (Phase 4).
- With `nc = 0` or no flags, the point maps return false (no change) and `distort_mask` copies.

### What the operation needs from the engine's geometry

From decision 16, with the bounds of decision 25:

- **`Operation::geometry(params, image)`** returns, for this method: `extent` the identity; `input_region` as `_modify_roi_in_md` at the pipe's scale with bicubic's margin; `backward` and `forward` as `_distort_backtransform_md` and `_distort_transform_md` at full resolution, in f32. At `nc = 0`, flags none, or fine-tunes 0 with `scale_md` 1 the geometry is the identity, which decision 16 lets run no pass. With the manual vignette's strength above 0 the operation still runs its gain, as a per-pixel pass.
- **`ImageDesc`'s extent and origin** (decision 16): the kernel needs the stage's full-resolution extent W × H and the pipe's scale (for `w2`, `h2` and `ρ0`), its output region's origin (`roi_out.x`, `.y`), and its input buffer's origin and size. A test holds the kernel's green positions to `backward` on a grid.
- **The edge box, the bounds** (decision 25; `docs/engine.md`, Geometry, The bounds). darktable clamps sample positions to its input region and mirrors at that region's edges, not the image's. Every tile and pipe clamps and mirrors at that same box, so a tiled export equals the untiled one and darktable's (details below). The bounds are a planned step of the engine's geometry, built before this port's kernel (Slices).
- **Interpolation** in the kernel from storage buffers, darktable's bicubic in fp32, never hardware filtering (decision 16), from the warp interpolator's shared Slang module (Slices, 3).
- **No strips** (decision 16). Export tiles go through the geometry, a tile's region inside the bounds. There is no `Operation::reach` (the manifest's radius 0): the geometry's region replaces darktable's tiling overlap of 4.
- **Drags** re-plan, since the distortion and TCA fine-tunes and `scale_md` move the region (decision 16); the vignetting fine-tune and the manual vignette do not. In the viewport the warp runs after the downscale at the viewport's scale; the viewport holds its fitted scale through a fine-tune drag and pads its first region, at Fit and zoomed (#1135; `docs/engine.md`, Geometry, Drags). With haze removal on, decision 15's full-resolution whole-image results run it at full resolution in their first round, the 100% view's round (`docs/engine.md`, Pipes), which this port extends to a geometry, planned at scale 1 as an export plans it.

**The bounds in detail.** In an untiled export darktable's region is `modify_roi_in` of the whole output: the sweep's box grown by the interpolator's width and truncated, which can end inside the image. Its left and top edges lie at least two pixels before every sample. Its last column and row lie between 0 and 2 pixels past the largest sample, so the samples nearest its right and bottom edges can read taps mirrored inside it.

So the bounds are `input_region` of the untiled output requirement at the pipe's scale: the whole output, or crop's window when a crop follows. The planner works them out and tells `prepare`.

A tile's input region holds the taps of its pixels' positions clamped to the bounds, and lies inside them. `_modify_roi_in_md` of the tile alone would not hold them, since its last column can stop one tap short (sweep extremes 10.9 and 20.1: column 21, the last tap 22). So the operation gives a tile's region with the bounds in hand.

## Neighbourhood and scale

- **Neighbourhood:** each output pixel reads a 4 × 4 neighbourhood per channel at its warped position, anywhere in the input region: a gather whose reach is the geometry's, not a radius.
- **Scale dependence:** none beyond the pipe's scale itself. Radii are normalised to the half-diagonal at that scale, and the tables do not depend on it. `w2`, `h2` are `0.5 · s · W`, so every pipe computes darktable's export at its scale (principle 2). darktable's preview pipe runs the same maths at its scale.
- **Tile overlap needed:** none fixed. The tile's input region comes back through the geometry with the bounds in hand. It must contain every tap once clamped to and mirrored at the bounds (decision 25; a test on the corpus' tables, tile grids off the workgroup grid included).
- **Region-of-interest changes:** above (Geometry).

## Precision and special values

- **fp64:** only the manual vignette's spline (`tanh` in double), computed on the CPU and stored as f32. The DNG's doubles are stored as floats when read, as darktable stores them.
- **f32 setup:** the tables, the automatic scale and the maps are computed in f32 in darktable's order, so they match to the last bit where the arithmetic is the same. `powf` (Sony's vignetting, the DNG's powers) is the platform's libm in both, and `hypot` is `f32::hypot`, the platform's `hypotf`, as `hypotf_refined` returns it. `fmaf` is `f32::mul_add` where darktable writes it (the spline, the manual vignette's spline, the positions). 5.8.0 removed the section's GCC fast-math pragma, which clang never honoured; lens.cc is still built with the release flags `-O3 -ffast-math -fno-finite-math-only`. So darktable may still turn `powf(2, x)` into `exp2f(x)` or fuse a product written unfused: differences in the last bits of the tables and positions, to measure with the cases.
- **In the kernel:** `hypot` is darktable's refined hypot from `hypotf_refined`'s comment (a square root and one Newton correction), which darktable found bit-identical to `hypotf`. darktable takes the correction's residual, a² + b² − h², from the squares' errors by `fma` and the sum's by Fast2Sum, which RADV and NVIDIA fold (decision 175); the kernel takes it from the masked split, `square_residual`, the halves' nine exact products in a fixed order, relying on no sum being exact. The hypot, computed on the GPU as the kernel computes it, the Newton step's `fma` and `0.5 / h` included, is then within a unit in the last place, and correctly rounded for all but 117 or 118 of the 1,572,864 pairs `apertrust-color`'s `tests/exact_product.rs` measures on the RTX 5060, the Radeon 780M and lavapipe, nearly all where both sides lie just below a power of 2 and close to each other; darktable's form with the squares' errors from `product_error` misses 116,487 on the RTX 5060 and 237,310 on the Radeon 780M, and none on lavapipe. `fma` stands where darktable writes `fmaf`, which holds where the GPU compiler keeps the order. Direct3D 12's `mad`, which naga emits for `fma`, may not fuse, and Metal compiles with fast math, which may contract the taps' sums, so positions there can differ in the last bit; the golden cases measure it on each. `square_residual` passes each of its partial sums through the run-time zero, so Metal does not regroup them.
- **Divisions darktable leaves unguarded:**
  - a spline segment of zero width (equal knots: Fujifilm's `rin / m` can repeat only for a degenerate profile);
  - Sony's knot for `nc = 1` (division by `nc − 1`, zero);
  - a Fujifilm rational with a zero denominator (Exiv2 reads 0, rawler infinity).

  The port takes the segment's start value, refuses `nc = 1` as no correction, and reads a zero denominator as 0, as Exiv2 does. The first and last change only inputs where darktable divides by zero; Sony's one knot darktable renders, its infinite knot making every spline its first value (Deliberate differences, 3).
- **Fujifilm's vignetting table** is read with `nc = 16` but holds `ncin` knots. Its entries past them are 0, from the pipe data's `calloc` (`init_pipe`), never written for the same image. A radius past the last knot then finds no segment and takes `vig[15] = 0`, so the pixel is divided by the floor, 1e-4.
  - On the X-Trans IV layout the last knot is 1.0606 and the radius at most 1, so it cannot happen. On the X-Trans I to III layout it would if the last knot lay inside the corner, which no corpus raw shows.
  - It is ported literally (decision 25): darktable renders it so, and 5.8.0 still does. Holding the last knot's value past it instead would depart from darktable where it brightens a corner ten thousand times.
  - The reader's corpus test holds that no corpus raw reaches it (`cropf` times the last knot at least 1). A raw that does would need a decision of its own; there is no upstream report until a raw shows it.
- **The floor 1e-4** on the vignetting divisor, kept.
- **NaN and infinity:** the embedded-metadata section compiles with `finite-math-only`; nothing checks for them. The kernel relies on none: the tables are finite once the setup's guards hold, positions are clamped to the box, and the divisor is at least 1e-4. Non-finite input stays where darktable leaves it, multiplied by a bicubic weight.
- **Negative input** passes through the gains and the interpolation; the output is not clipped.
- **Alpha:** darktable's CPU path divides alpha by the vignetting gain and samples it at green's position; the port does the same. The golden cases compare RGB.
- **Metadata bounds:** 5.8.0 validates every opcode's size (e43fbf3f73), and the reader ports that validation. darktable reads Sony's and Fujifilm's values by index without checking counts beyond the layouts; the reader checks every index, which changes only malformed files (Deliberate differences, 4).

## CPU and OpenCL differences in darktable

5.8.0 reworked the OpenCL kernels to the CPU's taps, summation order and precision (`_compute_single`, lanczos3's own taps, `dtcl_recip`), so most of 5.6.2's differences are gone:

- **`md_vignette`** keeps alpha; the CPU divides it too.
- **`md_lens_correction`** multiplies by `dtcl_recip(scale_md)`, OpenCL's reciprocal, where the CPU multiplies by `1 / scale_md`.
- The references are rendered on the CPU (`--disable-opencl`). darktable's own tests at 5.8.0 give the pixels allowed between its CPU and GPU renders in each test's `cpugpu.maxpix`.

## Deliberate differences

From decision 25:

1. **Version 1 of the embedded algorithm is not ported:** the schema has no field for it (Parameters), so no edit of Apertrust's holds it, and where darktable's parameters are decoded, an edit with `has_been_set` true and version 1 is refused as not ported (`ports/lens.rs`, Slices 5; the import's decoder). darktable gives every new instance version 2. It shows "use latest algorithm" only for an edit made with version 1. The import of darktable's edits leaves out the module of such an edit while version 1 is not ported (decision 51; `docs/tools/README.md`, rule 12). `ports/lens.rs` migrates versions 6 and 7 to it as darktable does, and the cases' `has_been_set` false then renders version 2.
2. **The Lensfun method is not in this part:** its own spec, [lens-lensfun.md](lens-lensfun.md), builds it (decisions 5 and 165). Both its modes render, correct and distort, its projections among them ([lens-lensfun.md](lens-lensfun.md#slices)). Embedded metadata on an image without corrections is `NotPorted` too: darktable sends it to Lensfun while `has_been_set` is false, and for a set edit copies the input unchanged (`_commit_params_md` with `nc` 0), where the port refuses it and reports it. The tool does not list it there (decision 30). An edit pasted from another photo that holds it keeps it, shown "Not available for this photo", and the tool binds nothing there, so the photo renders without it rather than the operation's refusal failing the whole render.
3. **Divisions guarded** where darktable divides by zero (Precision): a zero-width spline segment, Sony `nc = 1` (nothing corrected, where darktable's one knot is 0.5 / 0 and its splines give their first value everywhere: a constant scale of red and blue and a constant vignetting gain; every camera in the corpus records 11 or 16), a zero denominator read as 0.
4. **Bounds-checked metadata:** a malformed Sony or Fujifilm tag gives no correction where darktable can read past its values: for Sony, a tag with fewer values than its count says, whose missing values darktable asks Exiv2 for past its end, or a negative count, which darktable stores as it is. For Olympus, a maker note rawler's parser cannot read gives none where darktable reads it through Exiv2: an OM System note in big-endian order, which rawler asserts against and the reader catches, an older note headed `OLYMP\0`, which the reader does not pass to rawler, and a note whose byte order differs from the file's, which rawler reads in the file's. No corpus raw holds one. Opcode lists are validated as 5.8.0 validates them, but for one more check: a WarpRectilinear or FixVignetteRadial holding a value that is no finite f32 stops the parse there, unread, where darktable reads it and renders NaN, since the kernel takes none.
5. **Bicubic only in this part:** darktable's warp interpolator is a darktable preference, bicubic by default, which the harness keeps. The preference's other choices are bilinear and lanczos2, already in the shared module (`apertrust_color::interpolation`). They are the choices of the warp interpolator setting, `processing.warp_interpolator`. The session and the CLI put that setting in `ImageContext::warp_interpolator` (decision 123). Lens correction is to read it there, as every warp does. This is not a departure from any reference.

None departs from what darktable-cli exports reproducibly for the cases, so no setting only the harness reaches is needed (decision 15).

**One more, for points only: the point map's inverse converges at every scale.** `_distort_transform_md`'s fixed-point step is scaled by `scale_md`. The map stretches by about `1 / scale_md`, so darktable's own step oscillates at 0.5 and diverges below it, which the scale slider reaches (0.1 to 2), and pickers and markers would land away from their content. At scale 1, every edit's default, the step is darktable's. No pixel changes.

Two behaviours that could differ follow darktable: the clamping and mirroring at darktable's box, the bounds, rather than at the image's edges; and Fujifilm's table past its knots.

## Tool binding notes

The first pass's Lens correction tool mirrors darktable's page (`docs/tools/README.md`, Lens correction; decisions 2 and 29), in `gui_init`'s order:

- **Correction method** (`method`), always. Its choices are embedded metadata, Lensfun database and only manual vignette. That one is ported with the manual vignette: it is the same gain and a copy, so it costs no maths of its own, and the tool lists it (rule 8). darktable lists embedded metadata only while the photo carries corrections (`reload_defaults` rebuilds the list), and so does the tool (`ProcessingTool::options`, decision 30). On a photo without corrections it lists Lensfun database and only manual vignette. Its method is Lensfun, darktable's default there, which the tool binds.
- **Corrections** (`modify_flags`) and the **corrections done** readout (Setup, The corrections done), hidden for only manual vignette: darktable's eight options in its enum's order.
- **Embedded metadata:** "use latest algorithm" is not shown (rule 12).
- **Fine-tuning**, a collapsible group closed at first, under darktable's conditions (`gui_changed`):
  - Distortion (`cor_dist_ft`, 3 digits; darktable's tooltip "tune the warp and chromatic aberration correction"), shown unless the photo is a DNG without WarpRectilinear;
  - Vignetting (`cor_vig_ft`), shown unless it is a DNG without FixVignetteRadial, so it shows for Sony, Fujifilm and Olympus, though Olympus records no vignetting;
  - TCA red and TCA blue (`cor_ca_r_ft`, `cor_ca_b_ft`), shown unless the photo is a DNG. On a Panasonic raw darktable shows them and Vignetting too, though they change nothing there; the tool draws them disabled, as it does Olympus's Vignetting (`docs/tools/lens-correction.md`);
  - Image scale (`scale_md`, 4 digits) with its refresh quad, "automatic scale to available image size", which sets 1, the automatic scale being built into the tables.

  While Corrections is none, the fine-tunes and image scale are drawn disabled (decision 30), since they can change nothing.
- **Lensfun database** ([lens-lensfun.md](lens-lensfun.md#tool-binding-notes)): camera model and find camera, lens model and find lens (the two lens list rows, drawn), focal length, aperture and distance, target geometry, scale (Auto), mode, TCA override, TCA red and TCA blue. The tool binds all of them and draws target geometry, scale with its automatic scale, mode and TCA override with its two sliders, the two lens list rows and the line of typed fields for focal length, aperture and distance, its six warning lines drawn.
- **Manual vignette correction**, a collapsible group, under every method: Strength (`v_strength`, a percentage, with the showmask quad "show applied optical vignette correction mask", a view mode, not stored), Radius (`v_radius`, a percentage), Steepness (`v_steepness`, a percentage). The tool's three rows are built, each the parameter times 100; the showmask quad, the view Show vignette correction, is planned.

**What is an identity:** `modify_flags` none with manual vignette strength 0 (darktable copies). It is also every fine-tune 0 with `scale_md` 1 and strength 0 (every table 1, every position an integer: bit for bit on finite input). darktable's defaults for a new instance, every correction at 1, change the image.

**The tool's untouched state** is off. The tool is switched (decision 32), as every tool darktable leaves off on a new photo:

- off until a control is written;
- then on with `reload_defaults`' values for the photo: every correction (distortion and vignetting on a monochrome image), darktable's method, the fine-tunes at 1, the image scale at 1 and the manual vignette at darktable's defaults;
- its reset turns it off.

darktable has no presets for lens correction (no `init_presets`), and the tool has none.

## Actions

The tool's actions are its page's ([Actions and shortcuts](../tools/lens-correction.md#actions-and-shortcuts), decision 98): darktable registers no default key for the module, and the tool's rows have the actions of the controls built so far.

## Gradients

Under decision 11 (a slot only where the output pass's derivative entry points equal finite differences of whole renders): the four fine-tunes, `cor_dist_ft`, `cor_vig_ft`, `cor_ca_r_ft`, `cor_ca_b_ft`, in that order. The render runs in two passes, but the warp pass's derivative entry points recompute the vignetting pass's brightness and its tangents at each tap (decision 167; Per pixel), so each fine-tune is exact through both.

- **Structure:** the tables are the setup's, so `prepare` also computes their tangents and passes them in the uniforms, which `main` does not read. These are the derivative of every knot and value in each fine-tune through darktable's f32 setup, and the automatic scale's at its maximising sample and channel. The kernel's forward mode takes them through:
  - the spline lookup: its segment chosen by a `no_diff` search, then a differentiable linear interpolation of the entries it read (never a branch choosing which entries a differentiable function reads);
  - the positions;
  - the bicubic weights' derivative in position (Keys' cubic is C¹);
  - the vignetting's brightness at each tap, recomputed with its tangents, which move the scratch's value read there by its derivative.

  The backward entry point is each slot's forward derivative dotted with dLoss/dOutput, four forward sweeps, as grain's noise and denoise's non-local means do, rather than Slang's reverse mode through loops.
- **Not differentiated:**
  - `scale_md` (decision 25): a fifth slot would take one of these, and an optimiser over the image scale would need a slot of its own or RGB curve's slot substitution;
  - the manual vignette's three, in a 512-entry spline built in f64 on the CPU;
  - the method and flags (choices);
  - the input image: a gather's reverse mode is a scatter (`port-module`, Spatial modules), so its derivatives are not exported.
- **Non-smooth spots:** the spline's knots (piecewise linear in the radius, Fujifilm's knots moving with the distortion fine-tune), the automatic scale's maximum switching sample or channel, the positions' clamp to the box and the vignetting divisor's floor 1e-4. A DNG's TCA slots are 0, its TCA fine-tunes unread; an Olympus's vignetting slot is 0, as it records no vignetting; a Panasonic's vignetting and TCA slots are 0.
- **`--synthetic`:** the sweep needs an image context with corrections. `ports::synthetic_context` gives a colour raw of the sweep's size carrying the case's raw's corrections, `xtransIV.raf`'s for the Fujifilm cases, each ARW's for the Sony ones, the Leica Q2's for `lens-dng`, the OM-1 Mark II's for `lens-olympus` and the GH6's and the S5M2's for the Panasonic cases, with its mosaic's period, so it reads no image. Its tag values are copies of `apertrust-op-lens`'s `testing::x_t3`, `ilce_7rm5`, `ilce_6400`, `leica_q2`, `om_1_mark_ii`, `dc_gh6` and `dc_s5m2`, since the harness reaches operations only through `apertrust-operations` and an operation crate's `testing` feature serves its own tests; an ignored test, `the_synthetic_corrections_are_the_case_s_raw_s`, holds each lens case's copy to its raw's decode.
- **The cases' slots** (`ports/lens.rs`): the distortion's and the vignetting's fine-tunes. The TCA fine-tunes are named in no case. Per unit they move red's and blue's positions by about a tenth of a pixel at the corner, in either direction across the image, so the loss's derivative is what is left of per-pixel terms of both signs: 2.8 for TCA red on test 0145's image, whose pixels' terms reach ±8e-3. Finite differences of two f32 renders cannot resolve that total. At a step of 1e-3 red's positions move by about 1e-4 pixels, below their rounding, and at 0.1 the totals are still 2% and 10% off, on the case and on the sweep, while per pixel they agree within 2.2% at the 5th and 95th percentiles. So the GPU tests check them per pixel, wherever no position is clamped and no pixel's radius lies within the step's move of a distortion knot, a kink of the spline (`the_derivatives_are_finite_differences`), as the `golden-tests` skill checks a parameter the loss cannot resolve. The ILCE-6400's corners lie within 1e-3 of its knot 7 at the tests' distortion fine-tune 1.5 and scale 1.05, where the step's finite difference straddles the kink.
- **`lens-fuji-tca`'s step, 0.1** (`ports::gradient_step`): with only TCA on, the distortion's fine-tune moves only the knots of red's and blue's chromatic aberration, their positions by a few hundredths of a pixel per unit. A step of 1e-3 leaves that below two renders' rounding (32% off on the case, 170% on the sweep). Every other case's distortion but the OM-1's moves the positions by about 0.2 pixels at the corner per 1e-3, and takes the harness's step; the two Panasonic cases take it too, `lens-panasonic` at 3.6e-3 and `lens-panasonic-s5m2` at 9.5e-4.
- **`lens-olympus`'s step, 1e-2** (`ports::gradient_step`): the OM-1 Mark II's distortion is weak, so its fine-tune moves the corner's positions by about 0.02 pixels per 1e-3, a tenth of the others'. At the harness's step of 1e-3 the case's finite difference is 1.3% off (reverse mode 5.870e3 against 5.795e3), at the rounding of two renders, while forward and reverse mode agree within 2.7e-8 per pixel. Below 1e-2 the error wanders with that rounding, 6.6e-3 at 3e-4 and 2.1e-3 at 3e-3, and from 1e-2 on it is steady: 1.2e-3, 2.7e-4 and 4.1e-4 at 1e-2, 3e-2 and 1e-1, and on the sweep 1.4e-3, 8.9e-4 and 9.7e-4 at 1e-3, 3e-3 and 1e-2. 1e-2 is chosen for the margin.
- **`lens-dng`'s distortion on the sweep is skipped as sweep-blind** (`ports::sweep_blind`), 2.5e-2 off when measured: the Q2's warp on the 360 × 184 sweep moves pixels inwards and outwards of the sweep's ramps alike, so the loss's derivative is what is left of per-pixel terms of both signs, as with the TCA slots: −17.6, against the Fujifilm and Sony sweeps' −985 and −944, whose absolute gaps are as large or larger (Sony's 1.6 against the DNG's 0.45). Per pixel, reverse mode and finite differences agree as on the passing sweeps (the same 5th to 95th percentiles of the relative error, ±8.5e-2), and the automatic scale's maximum stays on the same sample through the step. The finite difference does not settle with the step: 29%, 3.7%, 4.9%, 3.2% and 11% off at 3e-4, 3e-3, 1e-2, 3e-2 and 1e-1. On the case's input, where the loss is 1.1e5, it passes at 2.6e-3, and the GPU tests hold the Q2's derivatives to finite differences per pixel away from the bounds and the knots (`the_derivatives_are_finite_differences`). So it is the check's limit on this sweep, not the derivative's: `gradient --synthetic` skips its finite differences and says why, still holding forward mode to reverse mode per pixel (2.7e-8), and the case keeps the harness's step.
- **`lens-panasonic-s5m2`'s distortion on the sweep is skipped as sweep-blind too** (`ports::sweep_blind`), 1.7 off when measured: the S5M2's pincushion is weak, 0.5% at the corner, and its automatic scale holds the corner, so on the sweep it moves pixels inwards and outwards of the ramps alike. The loss's derivative, −0.73, is what is left of per-pixel terms of both signs that reach ±6.4, and the gap is carried by a few pixels (the worst 1% carry twice the whole gap). Per pixel, reverse mode and finite differences agree: a median relative error of 1e-4, ±2.8e-2 at the 25th and 75th percentiles and ±0.18 at the 5th and 95th, from the positions' rounding at a move of a few thousandths of a pixel. The total does not settle with the step: 110%, 28%, 25%, 4.7% and 48% off at 3e-4, 3e-3, 1e-2, 3e-2 and 1e-1. On the case's input, where the loss's derivative is −7.5e4, it passes at the harness's step, 9.5e-4, and at 8.0e-4, 3.8e-4, 6.1e-5 and 4.3e-4 at 3e-3, 1e-2, 3e-2 and 1e-1; the GPU tests hold the GH6's and the S5M2's derivatives to finite differences per pixel (`the_derivatives_are_finite_differences`). So `gradient --synthetic` skips its finite differences and says why, still holding forward mode to reverse mode per pixel (2.6e-8), and the case keeps the harness's step. The GH6's barrel, three times as strong, passes on the sweep at 3.1e-3.

**Results** on the M4 (Metal), `gradient` on the case's input, darktable 5.8.0's input to the module (decision 168), and `gradient --synthetic` on the 360 × 184 sweep, relative error of reverse mode against finite differences; forward and reverse mode agree within 2.9e-8 per pixel in every row:

| Case | Step | `cor_dist_ft` | `cor_vig_ft` | Synthetic `cor_dist_ft` | Synthetic `cor_vig_ft` |
| --- | --- | --- | --- | --- | --- |
| `lens-fuji` | 1e-3 | 1.5e-3 | 7.9e-5 | 6.6e-6 | 5.3e-5 |
| `lens-fuji-v7` | 1e-3 | 1.5e-3 | 7.9e-5 | 6.6e-6 | 5.3e-5 |
| `lens-fuji-finetune` | 1e-3 | 1.0e-3 | 1.5e-4 | 1.9e-3 | 1.3e-4 |
| `lens-fuji-tca` | 0.1 | 1.1e-3 | 0 (no vignetting) | 3.9e-4 | 0 |
| `lens-vignette` | 1e-3 | 1.6e-4 | 7.1e-5 | 6.5e-4 | 4.7e-5 |
| `lens-sony` | 1e-3 | 1.1e-4 | 4.1e-5 | 1.7e-3 | 3.2e-5 |
| `lens-sony-11` | 1e-3 | 4.1e-4 | 5.0e-7 | 3.5e-4 | 1.6e-6 |
| `lens-dng` | 1e-3 | 2.6e-3 | 0 (no vignetting) | skipped, sweep-blind (2.5e-2) | 0 |
| `lens-olympus` | 1e-2 | 1.2e-3 | 0 (no vignetting) | 9.7e-4 | 0 |
| `lens-panasonic` | 1e-3 | 3.6e-3 | 0 (no vignetting) | 3.1e-3 | 0 |
| `lens-panasonic-s5m2` | 1e-3 | 9.5e-4 | 0 (no vignetting) | skipped, sweep-blind (1.7) | 0 |

## Test plan

### Golden cases

In `crates/golden/cases/`, rendered by darktable 5.8.0's darktable-cli (`Reference::Next`, decision 166), sidecars with the camera-RGB edit the tone equalizer's, haze removal's and denoise's cases use: colorin set to the linear Rec2020 input profile, an identity, so both renders stay camera RGB and the per-channel warps compare exactly.

| Case | Raw | What it holds |
| --- | --- | --- |
| `lens-fuji` | test 0145, `xtransIV.raf` | version 6, `has_been_set` false, so darktable's defaults: version 2, every correction, fine-tunes 1, scale 1. `disable: ["filmicrgb", "exposure"]`: the harness renders the input with only the module off, so every later operation must commute with it, and exposure's black offset (−0.000244 in the test) does not commute with the vignetting gain. The X-T3's orientation is normal, so the flip after it changes nothing. |
| `lens-fuji-v7` | test 0146, `xtransIV.raf` | version 7, the same settings by the same rule, under decision 2's rule to mirror darktable's own tests. `disable: ["filmicrgb", "exposure", "channelmixerrgb"]`, colour calibration mixing channels after colorin. |
| `lens-fuji-finetune` | `xtransIV.raf` | version 10, `has_been_set` true, distortion 1.5, vignetting 0.5, TCA red 2, TCA blue 0.5, image scale 1.05 |
| `lens-fuji-tca` | `xtransIV.raf` | only TCA, where Fujifilm's knots move with a distortion that is off |
| `lens-vignette` | `xtransIV.raf` | the manual vignette: strength 0.5, radius 0.3, steepness 0.7 |
| `lens-sony` | corpus ILCE-7RM5, lossless large | nc 16, strong vignetting; test 0145's lens entry, so darktable's defaults |
| `lens-sony-11` | corpus ILCE-6400 | nc 11, strong distortion; `lens-fuji-finetune`'s lens entry, its fine-tunes and image scale 1.05. Its lossy decode does not matter, since the case's input is darktable's render and only its metadata is read |
| `lens-dng` | corpus Leica Q2 | three warp planes, no vignetting; test 0145's lens entry, so darktable's defaults. The DNG's orientation is normal, and darktable takes its rawprepare and demosaic defaults |
| `lens-olympus` | corpus OM System OM-1 Mark II | distortion and chromatic aberration |
| `lens-panasonic` | corpus Panasonic DC-GH6 | Panasonic's distortion, barrel to 1.5% at the corner |
| `lens-panasonic-s5m2` | corpus Panasonic DC-S5M2, mechanical shutter | Panasonic's distortion, pincushion, a full-frame body |

- **Corpus raws** (decision 25): darktable's test images carry no valid Sony, DNG, Olympus or Panasonic data (`hlrecovery.arw` fails darktable's own Sony check). So the harness takes a case's raw from the raw.pixls.us corpus as well (Slices, 6). Their sidecars are written from test 0145's history with the same operations disabled, and flip too where the raw's orientation is not normal. The Sony ones leave out its rawprepare and demosaic entries, the X-T3's crop, levels and X-Trans method, so darktable takes its defaults for the ARW; both ARWs' orientation is normal.
- All run as one-instance plans (decision 15). `plan_context` gives the case's camera with its corrections, read from the case's raw by Apertrust's reader, and darktable's input size, the input PFM's, so the automatic scale sees darktable's W × H.
- **Tolerance:** every case takes `LENS` (`cases.rs`), a mean ΔE2000 of at most 0.001 and a max of 0.05 with no pixel over it (Golden results); Panasonic's two, measured, pass at it as the others do.

### Golden results

Rendered by darktable 5.8.0's official macOS arm64 package, run on the Apple M4 (Metal), before the refined hypot's residual moved to `square_residual`; a re-run on the M4 is pending. Each case's size is darktable's input to lens and the automatic scale's W × H: the Fujifilm cases' 6250 × 4168 (26 MP), `lens-vignette`'s among them, `lens-sony`'s 9568 × 6376 (61 MP), `lens-sony-11`'s 6026 × 4024 (24 MP), `lens-dng`'s 8368 × 5584 (47 MP), `lens-olympus`'s 5208 × 3912 (20 MP), `lens-panasonic`'s 5792 × 4352 (25 MP) and `lens-panasonic-s5m2`'s 6008 × 4008 (24 MP).

Each case's input is darktable's input to the module (decision 168): its render with lens off, with lens's input region, the bounds, replaced by darktable's render of that region alone, through a crop of it (`crates/golden/src/module_input.rs`).

| Case | Input region (the bounds) | Mean | Max | Over 0.05 | On the whole off render: mean, max, over 0.05 |
| --- | --- | --- | --- | --- | --- |
| `lens-fuji` | 6043 × 4163 at 103, 2 | below 0.0001 | 0.0115 | 0 | 0.0013, 17.56, 42,102 |
| `lens-fuji-v7` | 6043 × 4163 at 103, 2 | below 0.0001 | 0.0111 | 0 | 0.0013, 17.99, 42,174 |
| `lens-fuji-finetune` | 5695 × 3973 at 277, 97 | below 0.0001 | 0.0145 | 0 | 0.0023, 14.82, 53,257 |
| `lens-fuji-tca` | the whole image | below 0.0001 | 0.0011 | 0 | the same: its input is the off render |
| `lens-vignette` | 6043 × 4163 at 103, 2 | below 0.0001 | 0.0116 | 0 | not measured |
| `lens-sony` | 9565 × 6375 at 1, 0 | below 0.0001 | 0.0452 | 0 | 0.1708, 23.21, 42,415,570 |
| `lens-sony-11` | 5383 × 3596 at 321, 213 | below 0.0001 | 0.0050 | 0 | 0.1783, 15.32, 18,077,568 |
| `lens-dng` | 8008 × 5580 at 179, 1 | below 0.0001 | 0.0432 | 0 | 0.1974, 35.61, 31,660,910 |
| `lens-olympus` | 5195 × 3912 at 6, 0 | below 0.0001 | 0.0404 | 0 | 0.0029, 35.29, 37,968 |
| `lens-panasonic` | 5772 × 4352 at 9, 0 | below 0.0001 | 0.0045 | 0 | not measured |
| `lens-panasonic-s5m2` | the whole image | below 0.0001 | 0.0146 | 0 | the same: its input is the off render |

**Why the input is the region's render** (decision 168):

- With lens on, darktable's pipe asks demosaic only for lens's input region. darktable's X-Trans demosaic (Markesteijn, the tests' method) renders a region's outer 12 pixels differently from the same pixels of the whole image. In test 0145's region every pixel more than 12 from its edge equals the whole render's bit for bit, and 141,600 pixels within 12 differ, red and blue by up to 0.03 (2.4e-3 on average on the region's first column), green about seven times less.
- The output's pixels within about 11 of the image's edges sample those. On the whole off render they differ from darktable's by up to 17.6 ΔE2000, in red and blue, and the three cases fail at `LENS` and at `Tolerance::DARKTABLE` alike.
- `lens-fuji-tca`'s warp shrinks no side of the region, so its input is the off render, and so is `lens-panasonic-s5m2`'s: its pincushion's automatic scale holds the corner, so the output reads the whole input.
- On both Sony ARWs, darktable renders the region otherwise throughout, not only at its edges, in the pattern of its Bayer demosaic (the raw's default): green, and red at its own photosites, equal the whole render to about 1e-8 on average, while interpolated red and blue differ, by up to 0.21 and 0.29 on the 7RM5 and 0.12 and 0.04 on the 6400, 3e-4 on average. On the whole off render both cases are far off, by a mean of 0.17 and a max of 23 ΔE2000; on the region's render they pass at `LENS`. The Leica Q2's DNG, Bayer too, is the same: a mean of 0.20 and a max of 36 on the whole off render, and `LENS` on the region's. The OM-1 Mark II's ORF, Bayer too, differs on the whole off render only near the region's edges (37,968 pixels over 0.05, a max of 35), as the X-T3's does, and passes at `LENS` on the region's. Which step of darktable's pipe makes the region change the interpolation is not traced.
- Apertrust's own pipeline renders the region from the whole photo's demosaic, as crop's does (decision 128), so its render differs from darktable's there by the last column above.

**What is left, on darktable's input:** the last bits of each sample's position, from Metal's fast maths and fusing in the kernel, and from darktable's release build (`-ffast-math`) on the CPU. 5.5% of the output values equal darktable's bit for bit, the rest differ by at most 2.2e-5 (3.6e-4 relative, at a sharp edge), so the max ΔE2000 is 0.0145. The manual vignette's gain adds nothing measurable: `lens-vignette`, `lens-fuji`'s settings with a gain of up to 1.7 at the corner, reaches 0.0116 against `lens-fuji`'s 0.0115. `lens-sony`'s 0.0452 comes from the same last bits at 61 MP, where the corner's radius is 5,747 pixels, half as far again as the X-T3's, on the ARW's finest dark texture: its 111 pixels above a third of that max all lie in the frame's top right, at least 4 pixels from an edge, at values about 0.05 whose neighbours differ by as much. A move of a few thousandths of a pixel there gives it. `lens-dng`'s 0.0432 at 47 MP, its 95th percentile 0.0001, is the same last bits at a corner radius of 5,031 pixels, and `lens-olympus`'s 0.0404 at 20 MP the same on the OM-1's fine texture. The Panasonic cases, distortion alone in one table for the three channels, reach 0.0045 and 0.0146. `LENS` allows about three times the Fujifilm cases' max and a ninth over `lens-sony`'s, for GPUs that fuse differently (Direct3D 12's `mad`, Precision), and a mean a fiftieth of its max.

**Timing** at 26 MP on the M4, whole renders by GPU timestamps, the median of 100 after a 2-second warm-up, over three runs: every correction 65.5 to 66.7 ms, the engine's cut of the input to the region about 10 ms, `vignette` about 10 ms and `main` about 45 ms of it; only TCA, `main` alone with no cut, 43.5 to 45.7 ms. That matches the kernel's own timings above (Per pixel).

### Other tests

- **The reader** (`apertrust-raw`), on the corpus:
  - every raw's type and values equal Exiv2's dump above after darktable's checks: the GFX 50S and `hlrecovery.arw` none, the 7R V's two files nc 16, the ILCE-1's 16 and the ILCE-6400's 11, Sony's tags from the first SubIFD else IFD0 on a hand-made TIFF, the Pixel 4a's identity warp, the GPR's warp read though it does not decode, both ORFs' distortion and chromatic aberration, Olympus's tags from a hand-made ORF's maker note under both headers, replacing Sony's, the three RW2s' terms (the corner's `f(1)` as On the corpus gives it), and Panasonic's from a hand-made RW2's 0x0119 and the same bytes in a TIFF's 0xf119, replacing Sony's, with neither a TIFF's 0x0119 nor an RW2's 0xf119 read;
  - the shading compensation (`tests/identity.rs`): on for the two S5M2 raws, off for the GH6 and both Olympus raws, off for every other raw;
  - no Fujifilm raw's vignetting reaches past its last knot (`cropf` times the last knot at least 1; decision 25);
  - a synthetic FixVignetteRadial list and an X-Trans I to III layout read as darktable reads them;
  - truncated and malformed tags give none without a panic, an Olympus maker note cut short or an OM System one in big-endian order among them, where rawler's parse panics.
- **The manual vignette:** its spline restated from `_init_vignette_spline` to the bit, read as `_calc_vignette_spline` reads it; its gain per pixel on the GPU against its CPU form, with and without the vignetting; the only manual vignette method as one pass, its derivatives 0 through the engine; only manual vignette at strength 0 out of the plan.
- **The setup:** each type's tables restated from 5.8.0's arithmetic in f32, `hypot` and `mul_add` included (the X-T3's automatic scale among them); the corrections done with only TCA on reporting no distortion; fine-tunes 0 and `scale_md` 1 give tables of 1 for every type; `NotPorted` for version 1 and embedded metadata without corrections; `ports/lens.rs`' migrations of versions 6 and 7, `has_been_set` false resolving to the defaults, and `_get_method`'s fallback.
- **The maps:**
  - `backward` equals the kernel's green positions on a grid;
  - `forward` then `backward` returns within 0.5 pixels;
  - `input_region` of the whole output equals `_modify_roi_in_md`'s region, the bounds, restated in f32;
  - a tile's region contains every tap of every output pixel once clamped to and mirrored at the bounds, and lies inside them, for every corpus raw's tables and tile grids off the workgroup grid.
- **Invariants:**
  - identity bit for bit at fine-tunes 0 and scale 1, at flags none and on the Pixel 4a's warp;
  - the derivative entry points bound as the engine binds them, `main`'s bindings: the engine's two-pass render and both modes equal the tests' own dispatches bit for bit (decision 167);
  - finite output for zero, negative and very bright input, fine-tunes at 0 and 2, `scale_md` at 0.1 and 2 (positions clamped to the box);
  - a tiled export equal to the untiled one bit for bit (decision 16).
- **Gradients:** `gradient` and `gradient --synthetic` on every case, exit 0, `lens-dng`'s distortion skipped on the sweep, a limit of the check explained under Gradients.

## Slices

The port's build tasks, in order, each one deliverable, reviewed before the next starts. Fujifilm comes first because darktable's own tests cover it.

Dependencies on other work:

- the engine's geometry (decision 16), built, comes before task 2's `Geometry`;
- the engine's bounds (decision 25; `docs/engine.md`, Geometry), built, come before task 4's kernel;
- task 3's interpolator is built, shared with rotate and perspective, at 5.8.0's code.

```mermaid
flowchart TD
    t1["1. Fujifilm in the image context (built)"] --> t2["2. Setup for Fujifilm (built)"]
    t2 --> t4["4. Kernel and registration (built)"]
    t3["3. Warp interpolator (built)"] --> t4
    bounds["Engine: the bounds (built)"] --> t4
    t4 --> t5["5. Fujifilm golden cases (built)"]
    t5 --> t6["6. Harness: corpus cases"]
    t6 --> t7["7. Sony (built)"]
    t7 --> t8["8. DNG (built)"]
    t8 --> t9["9. Olympus (built)"]
    t9 --> t10["10. Manual vignette (built)"]
    t6 --> t21["21. Panasonic (built)"]
```

1. **Fujifilm's corrections in the image context** (built).
   - A `LensCorrection` type in `apertrust-raw` on `RawImage`: darktable 5.6.2's four types, each holding `dt_image_correction_data_t`'s values as read; Panasonic's, 5.8.0's fifth, joins with task 21.
   - The Fujifilm reader over rawler's public FujiIFD and maker-note parsers, with darktable's two layouts, knot check and `cropf`.
   - `Camera::lens_correction` in `apertrust-plugin` (decision 25), copied by the engine; `-d raw` logs the type read.
   - `crates/raw/tests/lens.rs` holds every corpus RAF and darktable's two X-Trans test images to Exiv2 0.28.9's dump (`crates/raw/tests/corpus/lens-exiv2.txt`), with darktable's arithmetic restated. The GFX 50S and every other raw give none. Every RAF's last knot times `cropf` is at least 1 (1506/1420 on all six).
   - `info` and the decoding corpus's `expected.txt` are unchanged.
   - Files: `crates/raw/src/{lib.rs, lens.rs}`, `crates/raw/tests/lens.rs`, `crates/raw/tests/corpus/lens-exiv2.txt`, `crates/plugin/src/image.rs`, `crates/engine/src/raw.rs`, and the tests that build a `Camera`.
2. **The operation's setup for Fujifilm** (built). The crate `apertrust-op-lens`:
   - its manifest (camera RGB 13, `default_enabled` off, differentiable, radius 0, provenance), schema version 1 (Parameters) and `defaults(image)`;
   - `commit`, `commit_params` with version 2's Fujifilm tables, the automatic scale and the tables' tangents by the four fine-tunes, computed once through dual numbers (`Dual`) whose values are darktable's f32 arithmetic;
   - `prepare`'s one pass, `main`: the uniforms (`Uniforms`, 1,360 bytes: `w2`, `h2`, `r` and `1 / scale_md`, the output's and the input's origins, the input's size, `nc`, the flags, the bounds, the interpolator, then each slot's tangents of the distortion's knots, the three channels' values and the vignetting's values) and one table (`Splines::bytes`, 384 bytes: the distortion's knots, red's, green's and blue's values, the vignetting's knots and values, rows of 16 f32); no pass where nothing changes;
   - `geometry`, the `LensGeometry`: identity extent, `input_region` as `_modify_roi_in_md`, `forward` and `backward` as the point maps, and a tile's region holding every tap clamped to and mirrored at the bounds; none where the warp moves no pixel;
   - `corrections_done(params, image)` for the tool's readout (Setup, The corrections done), the option of `modify_flags` the bits name;
   - `NotPorted` for Lensfun, embedded metadata without corrections, the other types and warp interpolators other than bicubic, until their tasks (only manual vignette and the manual vignette's strength above 0 were refused until task 10);
   - 5.8.0's arithmetic throughout: `f32::hypot` for every radius (the automatic scale's corner, `centre`'s `1 / hypot(w2, h2)`, the radii of `input_region`, `forward` and `backward`), the spline's last step `dx.mul_add(dydx, y0)` with the slope divided first, and `corrections_done`'s distortion where green varies from its first entry;
   - unit tests restating darktable 5.8.0's arithmetic over five profiles, every option of `modify_flags`, seven sets of fine-tunes and four sizes, the tangents against central differences, the corrections done on the photos' tables and on tables made by hand, the regions against `_modify_roi_in_md` restated at four scales, every tap of 37 × 23 tiles at `_process_md`'s fused positions, and forward then backward within half a pixel.

   The `Operation` implementation comes with the kernel (task 4), as rotate and perspective's did. Files: `crates/op/lens/{Cargo.toml, src/lib.rs, src/setup.rs, src/geometry.rs, src/spline.rs}` with their tests, the root `Cargo.toml` (`[workspace.dependencies]`).
3. **The warp interpolator** (built): darktable's bilinear, bicubic, lanczos2 and lanczos3, `_compute_upsampling_kernel`'s taps and `_mirror`, as a Slang module with its Rust reference, in `apertrust-color` (decision 65; `docs/engine.md`, Geometry, Interpolation). `dt_interpolation_compute_sample`, one channel at a stride, comes with task 4. Files: `crates/color/slang/interpolation.slang`, `crates/color/src/interpolation.rs`, `crates/color/src/lib.rs`.
4. **The kernel and registration** (built).
   - Two passes (Per pixel; decision 167): `vignette`, step 3 per input pixel into image-shaped scratch (step 1 joined it in task 10), left out where vignetting is off; `main`, step 4 per channel through the interpolator from the scratch, or from the input without it, clamped to and mirrored at the bounds from the uniforms, positions with 5.8.0's `fma`, radii with the refined hypot, the spline's last step fused.
   - The four slots' `lens_forward_diff` and `lens_backward` on the warp pass, bound as `main` is, recomputing step 3's brightness and its tangents at each tap (Per pixel).
   - Each channel `dt_interpolation_compute_sample`'s sum, from `Pixel4c`'s taps and indices, in `lens.slang` (decision 166).
   - The generated WGSL; `Lens`, the `Operation`, in `OPERATIONS` and `KERNELS`; order.md's row; crates.md's crate table.
   - Unit tests of the passes each setting gives, their bindings and scratch.
   - GPU tests, table-driven: the copy where nothing moves, through both passes; the vignetting's division; the maps against the kernel; finiteness at the ranges' ends; a tiled render equal to the untiled one and a tile's pixels reading nothing outside its region, on tile grids off the workgroup's; the derivatives against finite differences of the two-pass render; the engine's render and derivatives equal to the tests' dispatches; the identity out of the plan.
   - The timings at 26 and 60 MP on the M4 (Per pixel).

   Files: `crates/op/lens/{slang/lens.slang, generated/lens.wgsl, src/lib.rs, tests/*.rs}`, `crates/operations/{Cargo.toml, src/lib.rs}`, `crates/operations/order.md`, `docs/crates.md`. Out of scope: golden cases.
5. **Fujifilm's golden cases** (built; Golden results). `lens-fuji`, `lens-fuji-v7`, `lens-fuji-finetune` and `lens-fuji-tca`; the harness's 5.8.0 reference, `NEXT_VERSION`, `Reference::Next` and `DARKTABLE_NEXT_CLI`, with its version test (decision 166); `ports/lens.rs`' decoding of versions 6, 7 and 10 and `has_been_set`; `plan_values`, `perturbed_values` and `plan_context` with the raw's corrections and darktable's input size; the case's input at the module's region, `module_input.rs` (decision 168); `run`, `gradient`, `gradient --synthetic`; a timing at 26 MP on the M4; results into this spec. Files: `crates/golden/src/{cases.rs, darktable.rs, module_input.rs, pfm.rs, ports.rs, ports/lens.rs, render.rs, xmp.rs}`, `crates/golden/cases/lens-fuji*.xmp`, decision 168, `docs/testing.md`, this spec.
6. **The harness: cases on corpus raws** (decision 25): `Case`'s image found in the raw.pixls.us corpus as well as darktable's test images, and the `golden-tests` skill's line for it. Files: `crates/golden/src/{cases.rs, main.rs}`, `.claude/skills/golden-tests/SKILL.md`. Out of scope: lens cases.
7. **Sony** (built; Golden results).
   - The reader: the first SubIFD's three tags, else IFD0's, through `GenericTiffReader`, darktable's check, every index checked, with unit tests of the check, the shorts and the fallback on a hand-made TIFF, and the corpus's four ARWs and `hlrecovery.arw` held to Exiv2's dump. `expected.txt` is unchanged: its fingerprint holds no corrections.
   - The setup's tables, restated from `_init_coeffs_md_v2` to the bit over three ARWs' profiles, four sizes, seven sets of fine-tunes and every option of `modify_flags`, their tangents against central differences, and the maps, taps and GPU tests over every profile.
   - The cases `lens-sony` and `lens-sony-11`, each lens case's synthetic sweep with its raw's corrections, `run`, `gradient` and `gradient --synthetic`; results into this spec.

   Files: `crates/raw/src/{lens.rs, lens/sony.rs}`, `crates/raw/tests/{lens.rs, corpus/lens-exiv2.txt}`, `crates/op/lens/src/{setup.rs, testing.rs}` and its tests, `crates/golden/src/{cases.rs, ports.rs, ports/lens.rs}`, `crates/golden/cases/lens-sony*.xmp`, this spec.
8. **DNG** (built; Golden results).
   - The reader: the first SubIFD's OpcodeList3, else IFD0's, through Sony's `GenericTiffReader` parse, a port of `dt_dng_opcode_process_opcode_list_3` with 5.8.0's size checks, a GainMap's included, and a GainMap skipped. Unit tests on hand-made lists (one plane and three, a later warp replacing an earlier one, FixVignetteRadial alone and beside the warp, a GainMap or an unknown opcode skipped, every size that stops the parse) and on hand-made TIFFs (the SubIFD, else IFD0; Sony's tags replacing a DNG's opcodes). The corpus's Leica Q2, Pixel 4a and GoPro GPR held to Exiv2's dump, the GPR read though rawler cannot decode it.
   - The setup's tables, restated from `_init_coeffs_md_v2` to the bit over the Q2's warp, the Pixel 4a's identity, a synthetic FixVignetteRadial alone and beside the Q2's warp; the Pixel 4a's identity out of the plan; the maps, taps and GPU tests over the Q2 and the synthetic vignette.
   - The case `lens-dng`, its synthetic sweep with the Q2's corrections, `run`, `gradient` and `gradient --synthetic`; results into this spec.

   Files: `crates/raw/src/{lens.rs, lens/dng.rs, lens/sony.rs, lens/testing.rs}`, `crates/raw/tests/{lens.rs, corpus/lens-exiv2.txt}`, `crates/op/lens/src/{setup.rs, testing.rs}` and its tests, `crates/golden/src/{cases.rs, ports/lens.rs}`, `crates/golden/cases/lens-dng.xmp`, this spec.
9. **Olympus** (built; Golden results).
   - The reader: the Exif IFD's maker note, headed "OLYMPUS" or "OM SYSTEM", through `orf::parse_makernote` inside `catch_unwind`, its ImageProcessing IFD's 0x150a and 0x150c with darktable's counts and checks. Unit tests of the checks, and of hand-made ORFs: both headers, Olympus's tags replacing Sony's, a note without them, another maker's note, and the two notes on which rawler's parse panics. The corpus's OM-1 Mark II and E-M1 Mark III held to Exiv2's dump.
   - The setup's tables, restated from `_init_coeffs_md_v2` to the bit over both ORFs' profiles, chromatic aberration alone and distortion alone, four sizes, seven sets of fine-tunes and every option of `modify_flags`; their tangents against central differences; the maps, taps and GPU tests over the OM-1's profile.
   - The case `lens-olympus`, its synthetic sweep with the OM-1's corrections, `run`, `gradient` and `gradient --synthetic` at the step 1e-2 (Gradients); results into this spec.

   Files: `crates/raw/src/{lens.rs, lens/olympus.rs, lens/testing.rs}`, `crates/raw/tests/{lens.rs, corpus/lens-exiv2.txt}`, `crates/op/lens/src/{setup.rs, testing.rs}` and its tests, `crates/golden/src/{cases.rs, ports.rs, ports/lens.rs}`, `crates/golden/cases/lens-olympus.xmp`, this spec.
10. **The manual vignette and only manual vignette** (built; decision 25; Golden results).
   - `ManualVignette` in the setup: the 512-entry spline of `_init_vignette_spline` in f64, stored as f32, after the splines' rows in the table, and `2 · v_strength` in the uniforms; on where the strength is above 0, in both methods ported.
   - The gain in the `vignette` pass, the spline read with `fma` as `_calc_vignette_spline` reads it, before the vignetting's division; the pass runs with the gain even with the vignetting off. The derivative entry points need no change, the gain being in the scratch and in no slot, but where the `vignette` pass alone writes the output, with no knots, they give 0.
   - The only manual vignette method: no knots, no flags and no geometry, the gain then a copy as one pass, writing the output; its corrections done none, as `_commit_params_vig` sets them.
   - Unit tests: the spline and its reading restated from darktable to the bit over five settings, the passes and tables of every method and setting with the gain, and only manual vignette on photos with and without corrections. GPU tests: the gain per pixel against its CPU form, with and without the vignetting, at two scales and from a buffer off the stage's corner; the derivatives with the gain against finite differences; the engine's render and derivatives with it, and the gain alone with derivatives 0; only manual vignette at strength 0 out of the plan.
   - The case `lens-vignette`, `run`, `gradient` and `gradient --synthetic`; results into this spec.

   Files: `crates/op/lens/{src/lib.rs, src/setup.rs, src/testing.rs, slang/lens.slang, generated/lens.wgsl}` and its tests, `crates/golden/src/{cases.rs, ports/lens.rs}`, `crates/golden/cases/lens-vignette.xmp`, this spec.
21. **Panasonic** (new in 5.8.0; after task 6, numbered after Lensfun's tasks; built; Golden results).
   - The reader: an RW2's IFD0 0x0119, else another TIFF's 0xf119, through `GenericTiffReader`, 32 bytes as sixteen little-endian `int16`, darktable's nibble check and arithmetic, into `LensCorrection::Panasonic`. Unit tests of the check and the arithmetic, and of hand-made files: an RW2's 0x0119, the same bytes in a TIFF's 0xf119, Panasonic's replacing Sony's, correction off leaving Sony's, a TIFF's 0x0119 and an RW2's 0xf119 unread, a tag of 31 bytes. The corpus's GH6 and two S5M2 raws held to Exiv2's dump.
   - The setup's tables, restated from `_init_coeffs_md_v2` to the bit over the three RW2s' profiles, four sizes, seven sets of fine-tunes and every option of `modify_flags`; their tangents against central differences; the maps, taps and GPU tests over the GH6's and the S5M2's profiles.
   - The cases `lens-panasonic` and `lens-panasonic-s5m2`, their synthetic sweeps with the raws' corrections, `run`, `gradient` and `gradient --synthetic`, the S5M2's distortion sweep-blind (Gradients); results into this spec.
   - The tool's Vignetting, TCA red and TCA blue drawn disabled on a Panasonic raw, as Olympus's Vignetting is, with unit tests of the conditions and the reason.

   Files: `crates/raw/src/{lens.rs, lens/panasonic.rs}` and `crates/raw/tests/`, `crates/plugin/src/image.rs`, `crates/engine/src/raw.rs`, `crates/op/lens/src/{setup.rs, testing.rs}` and its tests, `crates/golden/src/{cases.rs, ports.rs, ports/lens.rs}`, `crates/golden/cases/lens-panasonic*.xmp`, `crates/tools/src/processing/lens_correction.rs` and its tests, this spec.

**Later:**

- the rest of the Lens correction tool (the Complete workspace's Geometry tab; switched, decision 32): the corrections done readout, computed by the operation crate and reported by the session, Show vignette correction at Strength's end and Image scale's automatic scale; its binding of the embedded method's controls, Only manual vignette and the manual vignette's three rows is built, since a port is done only with its tool;
- the Lensfun method and its database, build tasks 11 to 20 and 22 in [lens-lensfun.md](lens-lensfun.md#slices);
- the warp preference's bilinear and lanczos2;
- `distort_mask` for layers' masks (Phase 4).
