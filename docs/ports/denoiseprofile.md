# Port spec: denoise (profiled) (denoiseprofile)

Source: darktable (the reference release, commit 20891f6c6f):

- `src/iop/denoiseprofile.c` (`legacy_params_to11()`, `legacy_params()`, `reload_defaults()`, `commit_params()`, `process()`, `process_wavelets()`, `process_nlmeans()`, `process_variance()`) and their helpers:
  - `compute_wb_factors()`, `set_up_conversion_matrices()`, `invert_matrix()`;
  - `precondition_v2()`, `precondition_Y0U0V0()`, `backtransform_v2()`, `backtransform_Y0U0V0()`, `variance_stabilizing_xform()`;
  - `nlmeans_norm()`, `nlmeans_scattering()`, `nlmeans_precondition()`, `nlmeans_backtransform()`;
  - the `infer_*_from_profile()` and `dt_iop_denoiseprofile_get_auto_profile()`;
- helpers from `src/common/eaw.c` (`eaw_dn_decompose()`, `dn_weight()`, `eaw_synthesize()`, `accumulate()`);
- `src/common/nlmeans_core.c` (`nlmeans_denoise()`, `define_patches()`, `scatter()`, `init_column_sums()`);
- `src/common/noiseprofiles.c` (`dt_noiseprofile_get_matching()`, `dt_noiseprofile_interpolate()`, `dt_noiseprofile_generic`);
- `src/common/math.h` (`dt_fast_mexp2f()`, `fast_mexp2f()`, `dt_log2f()`);
- `src/gui/draw.h` and `src/common/curve_tools.c` (`dt_draw_curve_calc_values()`, `CurveDataSample()`, Catmull-Rom);
- the data file `data/noiseprofiles.json`.

The OpenCL path is `process_cl()` with `data/kernels/denoiseprofile.cl`. The reference is darktable's CPU path.

Status: **specified, not yet ported.** darktable's module is large (3,798 lines of C, two denoising algorithms, two colour modes and a third, diagnostic mode), so the port is split into slices, build tasks in order (Slices). Built so far: the camera's identity in the image context (slice 1) and the export's tiles sized beside held whole-image scratch (slice 5). The design rests on architecture decisions 13, 15, 24 and 32.

Golden cases planned (darktable tests on `mire1.cr2`, a Canon EOS 40D at ISO 1600, 3908×2602, colorin made an identity so both renders are camera RGB):

- 0013-denoiseprofile-wavelets (wavelets, Y0U0V0, params version 10);
- 0143-denoiseprofiled-wave-rgb (wavelets, RGB, version 11);
- 0027-denoiseprofile-nlmeans (non-local means, version 10).

All three autodetect the profile, which for this raw is an exact ISO match.

## Purpose

Denoise (profiled) removes sensor noise using a model of the camera's noise measured at each ISO: noise of variance a·x + b at signal x, Poissonian (photon) noise plus Gaussian (read) noise. A variance-stabilising transform (a generalised Anscombe transform, darktable's "v2" with an extra exponent, the shadows setting) makes the noise level the same everywhere, so one threshold fits the whole image. Then one of two methods runs:

- an edge-aware à-trous wavelet decomposition is soft-thresholded scale by scale, each threshold from the band's measured variance (BayesShrink);
- each pixel becomes a weighted mean of pixels whose surrounding patches look alike (non-local means).

The inverse transform, with a bias correction, brings the image back. The wavelets can work on RGB or on Y0U0V0, a luminance and two colour-difference channels weighted by the white balance, so luma and chroma noise are treated apart, which is darktable's default.

In Apertrust it is the operation behind the first pass's Denoise (profiled) tool, in the Complete workspace's Detail tab (decisions 2 and 38; `docs/tools/README.md`, Denoise (profiled)).

## Pipeline

- **darktable position:** 9.0 in the v5.0 order (`src/common/iop_order.c`, `v50_order`), the first operation after demosaic (8.0), before bilateral (10.0), lens correction (13.0) and haze removal (14.0). The tests' sidecars use the v3.0 order (`iop_order_version` 2), which has it at the same place.
- **Apertrust slot:** camera RGB 9, darktable's (decision 22), between demosaic (raw 8) and haze removal (camera RGB 14). A row in `crates/operations/order.md`'s table: `denoiseprofile | camera RGB 9 | no | 9.0, first after demosaic | Denoise (profiled)`.
- **Domain:** scene-referred, linear in and out.
- **Input and output:** RGBA, `default_colorspace()` `IOP_CS_RGB`: camera RGB, demosaiced and white balanced by temperature; output in the same space.
- **Assumes earlier modules:** demosaic, and temperature. Temperature's coefficients (`piece->pipe->dsc.temperature.coeffs`, Apertrust's `ImageDesc::white_balance`) set the transform's per-channel noise scale and the Y0U0V0 matrix. The noise model is the raw's, so nothing between the sensor and this module may change levels (rawprepare's normalisation is assumed, exposure comes later). The profile needs the camera's make, model and ISO (The noise profiles).
- **Layer support:** yes (`docs/tools/README.md`). darktable's wavelet thresholds come from the instance's own input, so an instance on a layer measures its own input.
- **darktable's tiling:** `tiling_callback()`: overlap `P + K_scattered` for non-local means (below). For wavelets it is `1 << max_scale`, 128 at full resolution, with each tile measuring its own band variances. darktable-cli's export of the tests' 10 MP image with `resourcelevel=reference` (8 GB) does not tile, since the wavelets' working set, factor 5 of 16 bytes a pixel, is 0.8 GB.

## Parameters

darktable params version 12, 416 bytes:

- `radius`, `nbhood`, `strength`, `shadows`, `bias`, `scattering`, `central_pixel_weight`, `overshooting` (f32);
- `a[3]`, `b[3]` (f32);
- `mode` (enum, i32);
- `x[6][7]`, `y[6][7]` (f32: channels all, R, G, B, Y0, U0V0; seven bands, coarse to fine);
- `wb_adaptive_anscombe`, `fix_anscombe_and_nlmeans_norm`, `use_new_vst` (gboolean, i32);
- `wavelet_color_mode` (enum, i32);
- `compensate_hilite_pres` (gboolean).

| Name | darktable field | Type | Range | Default | Meaning | Owner |
| --- | --- | --- | --- | --- | --- | --- |
| Profile | `a[3]`, `b[3]` | f32 ×6 | > 0 for `a` | the image's auto profile, `a[0] = −1` | the noise model's Poissonian (`a`) and Gaussian (`b`) parts per channel; processing reads only `a[1]` and `b[1]`, green's; `a[0] = −1` asks `commit_params` to look the profile up again | Denoise (profiled) |
| Compensate highlight preservation | `compensate_hilite_pres` | bool | | the photo has a whole-EV highlight preservation shift | look the profile up at the ISO shifted down by it | Denoise (profiled), shown only with such a shift |
| Whitebalance-adaptive transform | `wb_adaptive_anscombe` | bool | | true | per-channel white balance coefficients in the transform, or their mean | Denoise (profiled) |
| Mode | `mode` | choice | non-local means (0), non-local means auto (3), wavelets (1), wavelets auto (4), compute variance (2) | wavelets | the algorithm; the auto modes infer patch size, scattering, shadows and bias from the profile | Denoise (profiled); compute variance not ported |
| Patch size | `radius` | f32 | 0 to 12 (soft 8) | `infer_radius(a[1])`, 1.0 for the schema | non-local means' patch radius P = ⌈radius × scale⌉ | Denoise (profiled), non-local means |
| Search radius | `nbhood` | f32 | 1 to 30 | 7 | non-local means' search window K = ⌊nbhood⌋ patches each way | Denoise (profiled), non-local means |
| Scattering | `scattering` | f32 | 0 to 20 (soft 1) | `infer_scattering(a[1])`, 0 for the schema | spreads the search window's offsets without adding any | Denoise (profiled), non-local means |
| Central pixel weight | `central_pixel_weight` | f32 | 0 to 10 (soft 1) | 0.1 | extra weight of the patch centre in the patch distance | Denoise (profiled), non-local means |
| Colour mode | `wavelet_color_mode` | choice | RGB (0), Y0U0V0 (1) | Y0U0V0 | the channels the wavelets threshold | Denoise (profiled), wavelets |
| Wavelet curves | `y[6][7]` | f32 ×42 | 0 to 1 | 0.5 | per channel and band, the threshold's force | Denoise (profiled), wavelets, one content tab per channel |
| Wavelet curve nodes | `x[6][7]` | f32 ×42 | | k/6 | the bands' places on the curve | fixed: darktable's GUI moves only `y`, so `x` is always k/6 |
| Adjust autoset parameters | `overshooting` | f32 | 0.001 to 1000 (soft 4) | 1 | gain on `a[1]` before the auto modes infer their settings | Denoise (profiled), auto modes |
| Strength | `strength` | f32 | 0.001 to 1000 (soft 4) | 1 | the noise level the thresholds and weights assume, relative to the profile's | Denoise (profiled) |
| Preserve shadows | `shadows` | f32 | 0 to 1.8 | `infer_shadows(a[1])`, 1 for the schema | the transform's exponent p; lower denoises dark areas harder | Denoise (profiled), not the auto modes |
| Bias correction | `bias` | f32 | −1000 to 100 (soft −10 to 10) | `infer_bias(a[1])`, 0 for the schema | the inverse transform's bias term | Denoise (profiled), not the auto modes |
| Fix various bugs in algorithm | `fix_anscombe_and_nlmeans_norm` | bool | | true | off: the pre-2.6 white balance weights and patch norm | fixed: on, a new instance's (Deliberate differences, 1) |
| Upgrade profiled transform | `use_new_vst` | bool | | true | off: the plain generalised Anscombe transform | fixed: on, a new instance's (Deliberate differences, 1) |

**Defaults from the image** (`reload_defaults()`, Apertrust's `Operation::defaults(image)`): darktable looks the profile up for the image (`compensate_hilite_pres` from the photo's shift). It stores its `a` and `b` with `a[0] = −1` when it was found or interpolated. It sets `radius = infer_radius(a[1])`, `scattering = infer_scattering(a[1])`, `shadows = infer_shadows(a[1])` and `bias = infer_bias(a[1])`. For mire1 at ISO 1600, `a[1] = 3.2148e-5`: radius 1, scattering 0.0964, shadows 1.1345, bias −0, the values all three tests store.

**The schema** (version 1, Apertrust's count):

- every field above under darktable's name;
- the curves as `y_<channel>_<band>` (`all`, `r`, `g`, `b`, `y0`, `u0v0`; bands 0 to 6);
- `x` left out (fixed);
- the two compatibility flags left out (fixed on);
- the profile as `profile_auto` (bool, default true) with `profile_a` and `profile_b` (green's, the only values processing reads), used while `profile_auto` is off (decision 24). On the reference release's file no two profiles of a camera share green's values while differing elsewhere, so they identify the chosen profile as darktable's six do.

`profile_a` is above 0 (1e-12 at least); `profile_b` may be negative (806 of the 8,151 profiles, down to −6.05e-4). Defaults as `reload_defaults`: `profile_auto` on when the lookup found or interpolated a profile, off on the generic one, and `profile_a` and `profile_b` the lookup's green values either way, so turning Auto off keeps the render. The introspection's ranges become hard limits, the soft ranges the tool's.

## Parameter versions

| Version | Change | Migration (`legacy_params_to11`, `legacy_params`) |
| --- | --- | --- |
| 1 | `radius`, `strength`, `a[3]`, `b[3]` | to 4: mode non-local means; curves for four channels (all, R, G, B) and five bands, x = b/4, y = 0.5; `a[0] = −1` if `a` and `b` equal the image's auto profile |
| 2, 3 | add `mode` | to 4 as version 1, the mode kept |
| 4 | add `x[4][5]`, `y[4][5]` | to 5: `nbhood` 7 |
| 5 | add `nbhood` | to 6: `scattering` 0 |
| 6 | add `scattering` | to 7: `central_pixel_weight` 0, `fix_anscombe_and_nlmeans_norm` false, `wb_adaptive_anscombe` true |
| 7 | add `central_pixel_weight`, `wb_adaptive_anscombe`, `fix_anscombe_and_nlmeans_norm` | to 8: `shadows` 1, `bias` 0, `use_new_vst` false, `overshooting` 1 |
| 8 | add `shadows`, `bias`, `overshooting`, `use_new_vst` | to 9: seven bands, x = b/6, y = 0, then the five old bands' y into bands 2 to 6 (the two new coarsest bands get no denoising) |
| 9 | seven bands | to 10: from the defaults, the old fields kept; channels Y0 and U0V0 added with y = 0.5; `wavelet_color_mode` RGB |
| 10 | add the Y0 and U0V0 curves and `wavelet_color_mode` | to 11: in wavelets or wavelets auto with Y0U0V0, `strength /= 2.5`, since version 11 multiplies it by 2.5 in the algorithm |
| 11 | the same layout as 10 | to 12: `compensate_hilite_pres` false |
| 12 | add `compensate_hilite_pres` | current |

`ports/denoiseprofile.rs` migrates the versions the cases hold, 10 and 11, through to 12 exactly as darktable does. Test 0013's strength 1.0 becomes 0.4 (wavelets, Y0U0V0), the algorithm's 2.5 making it 1.0 again. Test 0027's (non-local means) and test 0143's (version 11, RGB) are unchanged. All three get `compensate_hilite_pres` false.

## The noise profiles

**The data.** `data/noiseprofiles.json` at the reference release: 1.8 MB, version 0, 436 models under their makers, 8,641 profiles, each `{name, iso, a[3], b[3]}` and optionally `skip`. It is darktable's, GPL like the rest of darktable, so Apertrust can ship it under its own GPL-3.0-or-later with its provenance.

**How Apertrust ships it** (decisions 24 and 45): the file verbatim at `data/noiseprofiles.json`, the repository's top-level data folder, darktable's own path. It is 1,813,484 bytes at the reference release, git blob ef75add7a2, SHA-256 d206530db4921482cd73aa4ad9bb53561b33f50d6499664298bb14520734afb3, with its entry in `data/README.md` and a test in the denoise crate holding the checksum. The denoise crate alone embeds it with `include_str!` and parses it once, on first use, into a map from (maker, model) to profiles sorted by ISO, behind a `OnceLock`. Verbatim keeps a later release's file a copy, its diff reviewable against darktable's. Parsing uses `serde_json` (MIT OR Apache-2.0, pure Rust; it brings `itoa` and `ryu`, while `memchr` and `serde_core` are already in the lock), a dependency within the rules. `cargo deny check` runs when it is added, and `tools/credits.sh` regenerates `CREDITS.md`. The file is not converted to TOML or Rust: that would need a converter, which needs a JSON parser of its own, and trust that its numbers are darktable's.

**Lookup, as darktable does** (`dt_noiseprofile_get_matching`, `dt_iop_denoiseprofile_get_auto_profile`):

1. The first maker entry whose `maker` is a substring of the image's maker, then the model whose `model` equals the image's model exactly. Its profiles without `skip: true`, as doubles converted to f32, are sorted by ISO (`g_list_sort`, stable, after the list was built by prepending, so of two profiles with one ISO the later in the file comes first).
2. The ISO: `int iso = exif_iso` (truncated), shifted right by the highlight preservation shift when `compensate_hilite_pres` is on (`iso >>= shift`, `shift = max(⌊exif_highlight_preservation⌋, 0)`).
3. Walking the sorted profiles, one with exactly that ISO is the profile. Otherwise, between the last profile below and the first above, `t = clamp((iso − iso₁) / (iso₂ − iso₁), 0, 1)` in f32 and `a = (1 − t) a₁ + t a₂`, `b` likewise (`dt_noiseprofile_interpolate`).
4. No camera, no model, or an ISO below the lowest or above the highest profile: darktable's generic Poissonian profile, `a = 1e-4`, `b = 0` for every channel, and the auto flag stays unset.

**Names.** darktable matches its own canonical names, rawspeed's camera IDs (`canonical_make`, `canonical_model` from `cameras.xml`), never an alias. Apertrust's decoder gives rawler's `clean_make` and `clean_model`, where an alias (the EOS Digital Rebel XTi for the EOS 400D) has the alias's own clean name. Measured on darktable's file against rawler 0.8.0's camera files:

- 384 of the 436 profiled models equal a rawler camera's clean make and model;
- 69 rawler aliases lead to a profiled canonical model, which only a map from rawler's alias to its camera's `clean_model` reaches;
- 8 profiled models equal only an alias's clean name in rawler (the Nikon D800E, seven Panasonics), and darktable's canonical name may be the other;
- 44 profiled names match no rawler name:
  - some naming differs (darktable's `Z 6_2`, `Z 7_2`, `Z6_3`, `Z50_2`, `Z5_2` against rawler's `Z 6 2` and `Z 5 II`; maker `OM System` against rawler's `OM Digital Solutions`);
  - the rest rawler does not know by that name (phones and other DNGs, Ricoh GR, Pentax K-01 to K-500, several GFX).

On the raw.pixls.us corpus (40 samples; darktable's names from rawspeed's `cameras.xml` at darktable's submodule commit c835b05a, EXIF ISO by exiftool), rawler's names give the same profile as darktable's on 34. Of the other six, five are files neither knows (phone DNGs, a GoPro GPR, a Hasselblad 3FR, a Sigma X3F; generic on both). One, the OM-1 Mark II, finds its ISO 200 profile in darktable and the generic one with rawler's maker.

**The names Apertrust uses** (decisions 24 and 27): the image context's camera carries darktable's `camera_model` as `model`, the main camera's clean name with an alias resolved, and darktable's `camera_alias` as `alias`, the name the file's camera has. `apertrust-raw` resolves aliases from rawler's own data. rawler embeds its camera files as `rawler::decoders::CAMERAS_TOML` and parses them with `toml` 0.8.23, already a workspace dependency. So `apertrust-raw` parses them once, lazily, to map each alias to its camera's main clean model, keyed as rawler matched the file. There is no generated table, and nothing to regenerate when rawler updates. darktable's spellings that differ from rawler's (Nikon's `Z 6_2`, `Z 7_2`, `Z6_3`, `Z50_2`, `Z5_2`; maker `OM System`; Fujifilm's `GFX100S` and `GFX100 II`) are a hand-written list in `apertrust-raw`, applied to `make`, `model` and `alias` there, so the image context's names are darktable's. The lookup tries the alias (the D800E and the Panasonics darktable profiles under their own names), then the model (the 69 aliases and the renamed cameras), the maker by darktable's substring rule. Tests:

- every rename's target is a profiled model;
- every profiled darktable model a rawler camera reaches resolves;
- on the corpus, where present, all 40 agree with darktable's choice.

The alias resolution is checked against rawspeed's `cameras.xml` at c835b05a, of rawler's 120 aliases:

- 119 have rawspeed's alias name (Minolta's `ALPHA 7D` is rawspeed's `Alpha 7D`);
- 89 resolve to rawspeed's main model;
- the other 31 are cameras the two group differently, which the lookup's alias first reaches. They are the D800E, the FinePix S6000fd, the Phase One P25+, the Dynax 7D and 27 Panasonics: rawspeed's G8 is rawler's G80, its FZ82 rawler's FZ80, its own DC-G95, DMC-GX85 and DMC-FZ2000 are rawler's aliases.

None of the corpus's 40 samples is an alias. If rawler kept an alias's main name itself, the parse of its camera files could go.

**ISO** (decision 24). darktable reads `exif_iso` (`src/common/exif.cc`) through Exiv2's `isoSpeed`. That tries the standard and maker-note ISO tags in order, takes the second value of a two-value ISOSpeedRatings (Nikon's Lo and Hi modes), and at 65535 or with no tag takes the tag Exif.Photo.SensitivityType names. Then, at 0 or 65535, darktable takes Pentax's maker-note ISO or, for the EXIF makers `SONY` and `Canon` only, RecommendedExposureIndex. rawler has ISOSpeedRatings (its first value), ISOSpeed, RecommendedExposureIndex and SensitivityType, and no maker notes.

Apertrust's `iso`, in `apertrust-raw`, follows darktable's rule as far as those reach:

- ISOSpeedRatings when its first value is above 0, its second value where the file holds two, which rawler's IFDs show only in a DNG, otherwise its first;
- at 65535 or missing, the tag SensitivityType names, in Exiv2 0.28's `isoSpeed` order (`easyaccess.cpp`, the same in 0.28.3 and 0.28.5): the first present of the tags its value names, whatever their value, for:
  - 1 StandardOutputSensitivity;
  - 2 RecommendedExposureIndex;
  - 3 ISOSpeed;
  - 4 RecommendedExposureIndex or StandardOutputSensitivity;
  - 5 ISOSpeed or StandardOutputSensitivity;
  - 6 ISOSpeed or RecommendedExposureIndex;
  - 7 all three in that order;
  - StandardOutputSensitivity never found, since rawler does not read it, so the rating stays;
- then, at 0 or 65535, RecommendedExposureIndex for the makers `SONY` and `Canon`, as the file's EXIF spells them;
- 0 when none.

Maker-note ISOs and StandardOutputSensitivity stay recorded differences until the metadata reader (decision 5's exiftool-rs) reads them.

**Highlight preservation** (`_check_highlight_preservation` in `src/common/exif.cc`): darktable estimates it from maker notes: Canon's Auto Lighting Optimizer, Fujifilm's DR100/200/400, Nikon's Active D-Lighting and HLG, Olympus's gradation, Pentax's dynamic range expansion, and from 5.8.0 Canon's Highlight Tone Priority. Only a whole EV counts (Fujifilm DR200 and DR400, Nikon HLG and Active D-Lighting extra high, Pentax's expansion, Canon's Highlight Tone Priority). `apertrust-raw` reads the value as darktable does, into the image context's `Camera::highlight_preservation` ([exposure.md](exposure.md#the-held-back-exposure-_check_highlight_preservation)), Pentax's as none as darktable reads it through Exiv2 0.28. This operation does not use it yet, so the shift is 0 and the toggle's default off (Deliberate differences, 6).

**Where it runs.** The profile is the operation's data, so the database and the lookup live in its crate. `prepare` and `defaults` look the profile up from the image context, whose `Camera` carries `make`, `model`, `alias` and `iso` (decision 24), filled by the engine's `raw::image_context` from `apertrust-raw`. A crate function, `profiles(camera)`, lets the tool list a camera's profiles later. How the list reaches the tool, which depends on no operation crate, is the tool builder's design.

## Setup on the CPU (`commit_params`, `process_*` set-up)

From the parameters and the image, in `crates/op/denoiseprofile/src/setup.rs`, `prepare`:

- **Profile.** `profile_auto` (darktable's `a[0] == −1`): the lookup above; else `profile_a`, `profile_b`. Processing reads `a = a[1]`, `b = b[1]` only.
- **Auto modes.** In non-local means auto and wavelets auto, with `g = a × overshooting`:
  - `radius = min((unsigned)(1 + 15000 g + 300000 g²), 8)`;
  - `scattering = min(3000 g, 1)`;
  - `shadows = min(max(0.1 − 0.1 ln g, 0.7), 1.8)`;
  - `bias = −max(5 + 0.5 ln g, 0)`.

  The `0.1` and `0.5` are doubles in darktable, so these run in f64 and are stored as f32. Otherwise the parameters are as set.
- **Wavelet forces** (`dt_draw_curve_calc_values` over a Catmull-Rom curve through the seven `(x, y)` of each channel, sampled at the seven `k/6`, `CurveDataSample`): `force[ch][k] = ⌊clamp(curve(k/6), 0, 1) × 65535 + 0.5⌋ / 65536`. With `x` fixed at `k/6`, `curve(k/6) = y[ch][k]`, so `force = ⌊clamp(y, 0, 1) × 65535 + 0.5⌋ / 65536`: 0.5 stays 0.5, 1 becomes 65535/65536. Apertrust evaluates darktable's curve with `apertrust_color::curve`'s Catmull-Rom, so the sampling is darktable's.
- **White balance factors** (`compute_wb_factors`, with `fix_anscombe_and_nlmeans_norm` on): `c` the input's `white_balance`, `m = (c₀ + c₁ + c₂)/3`.
  - `wb = c` when `wb_adaptive_anscombe` and `m ≠ 0`;
  - `(1, 1, 1)` when `m = 0` (darktable's JPEGs; Apertrust's descriptor is 1 before temperature, so a non-raw gets `wb = (1, 1, 1)` the same way);
  - otherwise `(m, m, m)`.
- **Scale.** Wavelets: `s = min(roi_in->scale / piece->iscale, 1)`; non-local means: `s = min(min(roi_in->scale, 2) / max(iscale, 1), 1)`. Both are the image context's `scale` in Apertrust (at most 1).
- **The transform's exponent and gain:** `p_c = max(shadows + 0.1 ln(s / wb_c), 0)` per channel, with the unscaled `wb` (f64 arithmetic, as darktable's `0.1` is a double); `compensate_p = 0.05 / 0.05^shadows`; `A = a × compensate_p`, `B = b`.

**Wavelets only** (`process_wavelets`):

- **Scales:** `supp0 = min(257, 0.2 × max(W, H))` with W × H the full-resolution input (darktable's `piece->buf_in` times `iscale`), `i0 = log2((supp0 − 1)/2)`. N, `max_scale`, is the first n in 0 to 6 with `1 − (log2(((4·2ⁿ + 1)/s − 1)/2) − 1 + 0.5) / i0 < 0`, else 7. In darktable `dt_log2f` is `log2f` on glibc and `logf(f)/logf(2)` elsewhere, and it is only compared with 0. For mire1 at full resolution N = 7 (dilations 1 to 64); at s = 1/4, N = 5. Band of scale n: `N − 1 − n`, so a scale keeps its physical frequency's curve at every pipe scale.
- **Small images:** W or H below `2^N` at the pipe's scale: the output is the input.
- **Y0U0V0 matrices** (`set_up_conversion_matrices(wb)`, unscaled `wb`):
  - row 0 `√3 (1/wb₀ + 1/wb₁ + 1/wb₂) / wb_c`;
  - row 1 `(0.5, 0, −0.5) / √(0.25 wb₀² + 0.25 wb₂²)`;
  - row 2 `(0.25, −0.5, 0.25) / √(0.0625 wb₀² + 0.25 wb₁² + 0.0625 wb₂²)`;
  - `R` its inverse by cofactors in f32 (`invert_matrix`);
  - if the determinant is 0, row 0 becomes `1/(3 σ_Y0)`, `σ_Y0 = √((wb₀² + wb₁² + wb₂²)/9)`, and is inverted again.
- **Strength:** `cs = 2.5` in Y0U0V0, 1 in RGB; `k = strength × cs × s`; `M' = M / k`, `R' = R × k`, `wb' = wb × k`.
- **Per scale n:** `σₙ = varf^n` with `varf = √(2 + 2·16 + 36)/16 = √70/16 ≈ 0.5229` (`powf` in f32), `σₙ²`, `1/σₙ²`; the force's factor `adjtₙ`:
  - RGB, `8 · 4 force[all][band]² · 4 force[c][band]²` per channel;
  - Y0U0V0, `8 · 4 force[Y0][band]²` for channel 0 and `8 · 4 force[U0V0][band]²` for 1 and 2.
- **Backtransform's bias:** `bias' = bias − 0.5 ln(s)`.

**Non-local means only** (`process_nlmeans`, `nlmeans_denoise`):

- `P = ⌈radius × s⌉`; `K = (int)nbhood`; `scattering` as set in an export at any scale (`nlmeans_scattering` changes K and the scattering only for darktable's fast, preview, thumbnail and canvas pipes; Apertrust keeps the export's rule in every pipe, decision 15).
- `norm = 0.045 / (2P + 1)²` (`nlmeans_norm`); `cpw' = central_pixel_weight × s`; `cp = cpw' × (2P + 1)²` (`compute_center_pixel_norm`).
- `wb' = wb × strength × s` (no 2.5).
- **The offsets** (`define_patches`, `scatter`), computed on the CPU in f64 exactly as darktable's doubles. For row index i and column index j, each from −K to K, row-major: `r = scatter(i, j)`, `c = scatter(j, i)`, `scatter(u, v) = (int)(s × ((|u|³ + 7|u|√|v|) sgn(u) × scattering / 6 + u))`. There are `(2K + 1)²` offsets, duplicates kept, as a table of int pairs (up to 3,721). Their largest |r| or |c| is the search reach `R`: 14 for test 0027 (K 7, scattering 0.0964).

## Wavelets (`process_wavelets`, `eaw_dn_decompose`, `eaw_synthesize`)

Per pixel, then over the image, in processing order:

1. **Transform** (`precondition_v2` for RGB, `precondition_Y0U0V0`):
   - RGB: `Tc = 2 · max(inc / wb'c + B, 0)^(1 − pc/2) / ((2 − pc) √A)`.
   - Y0U0V0: `tc = max(inc + B, 0)^(1 − pc/2) · 2 / ((2 − pc) √A)`, no division by the white balance, then `T = M' t`.
2. **Decomposition**, n = 0 to N − 1, `c₀ = T` (`eaw_dn_decompose`): `cₙ₊₁(x) = Σ f_i f_j w(x, y) cₙ(y) / Σ f_i f_j w(x, y)` over `y = x + 2ⁿ (i, j)`, with i, j from −2 to 2. Coordinates are clamped to the image (nearest pixel), and `f = (1, 4, 6, 4, 1)/16`. There is one weight for all channels, `w = fast_mexp2f(max(0, 0.02 · |cₙ(x) − cₙ(y)|² / σₙ² − 9))`, with the squared distance over the three channels (`dn_weight`). The band is `dₙ = cₙ − cₙ₊₁`, and its sum of squares over every pixel of the image at the pipe's scale, `Sₙ` per channel.
3. **Thresholds** (`variance_stabilizing_xform`): `thrₙ,c = adjtₙ,c · σₙ² / √max(1e-6, Sₙ,c / (npixels − 1) − σₙ²)`.
4. **Synthesis** (`eaw_synthesize`, `accumulate`): `O = Σₙ soft(dₙ, thrₙ) + c_N`, `soft(d, t) = max(d − t, 0) + min(d + t, 0)`; boost 1.
5. **Inverse transform** (`backtransform_v2`, `backtransform_Y0U0V0`):
   - RGB: `x = max(Oc, 0)`; `z = (x + √max(x² + bias', 0)) · √A (2 − pc) / 4`; `outc = wb'c (z^(1/(1 − pc/2)) − B)`.
   - Y0U0V0: `r = R' O`; `x = max(rc, 0)`; `z = (x + √max(x² + bias' · wb'c, 0)) · √A (2 − pc) / 4`; `outc = z^(1/(1 − pc/2)) − B`.

With `bias' = 0` and every threshold 0, steps 1 and 5 are each other's inverse for non-negative input, and the à-trous decomposition reconstructs exactly. So the operation is an identity only in that limit, which `strength → 0` approaches without reaching (Tool binding notes).

**`fast_mexp2f`** (`src/common/math.h`), darktable's deliberately kept low-precision 2^−x: `k0 = 1065353216.0f + x · (−8388608.0f)` in f32 (the product is exact, a power of two; the sum rounds to a multiple of 64), then `bitcast<f32>((int)(k0 ≥ 8388608.0f ? k0 : 0))`. Piecewise linear in x, `1 − x/2` on [0, 1], halving its slope each octave. WGSL's f32 add and multiply are correctly rounded and its float-to-int conversion truncates, so the kernel reproduces it bit for bit.

## Non-local means (`process_nlmeans`, `nlmeans_denoise`)

1. **Transform** (`nlmeans_precondition`, `precondition_v2`): `Tc = 2 · max(inc / wb'c + B, 0)^(1 − pc/2) / ((2 − pc) √A)`, RGB only (non-local means has no Y0U0V0).
2. **Weights:** for each offset q = (r, c) of the table with x + q inside the image (an offset whose partner is outside is skipped, contributing nothing):
   - the patch distortion `D = Σ_{u ∈ [−P, P]²} Σ_ch (T(x + u) − T(x + u + q))²`. It counts only the u where both x + u and x + u + q lie inside the image. darktable reaches this with column sums slid down each 72 × 60 chunk (`init_column_sums` and the row updates). A column contributes only while both its pixels are inside, a row only while both its rows are. Chunks change the sums' rounding, not their terms;
   - `diss = (D + cp · Σ_ch (T(x) − T(x + q))²) / (1 + cpw')`;
   - `w = dt_fast_mexp2f(max(0, diss · norm − 2))`, the integer variant: `bitcast<f32>(k0 ≥ 0x800000 ? k0 : 0)`, `k0 = 0x3f800000 + (int)(x · (−8388608.0f))`. The offset (0, 0) always weighs 1.
3. **Mean:** `U(x) = Σ_q w T(x + q) / Σ_q w`, over the three channels.
4. **Inverse transform** (`nlmeans_backtransform`, `backtransform_v2`): RGB's, with `wb'` and `bias'`.

## Compute variance (`process_variance`)

A profiling aid: the output is the input, and the variance of the transformed image per channel (`sum_rec`, `variance_rec`) goes to three labels in the module. darktable offers it only behind the preference `plugins/darkroom/denoiseprofile/show_compute_variance_mode`, and its OpenCL path refuses it. Not ported: `prepare` returns `NotPorted` (Deliberate differences, 2).

## GPU plan

Every pass is `[numthreads(16, 16, 1)]`, one invocation per pixel of what it writes. `pow0` throughout, after the `max(…, 0)` darktable takes.

**Wavelets**: scratch `C0`, `C1` (the coarse levels, ping-ponged) and `A` (the accumulated thresholded bands), each an RGBA image of the whole image at the pipe's scale; `Pp`, the per-workgroup partial sums, ⌈W/16⌉·⌈H/16⌉ float4; `S`, the N band sums, one float4 each.

| Pass | Kind | Size | Reads | Writes |
| --- | --- | --- | --- | --- |
| `precondition` | whole-image | the input (a tile's region in an export's first round) | the input pixel | `C0` at the pixel's absolute position; `A = 0` |
| `decompose`, n = 0 to N − 1 | whole-image | the whole image | `cₙ`'s 5×5 taps at dilation 2ⁿ; for n ≥ 1, `cₙ₋₁(x)`, `cₙ(x)` and `Sₙ₋₁` | `cₙ₊₁` over `cₙ₋₁`'s buffer; for n ≥ 1, `A(x) += soft(cₙ₋₁(x) − cₙ(x), thrₙ₋₁)`; the workgroup's partial sum of `dₙ²` into `Pp` |
| `combine`, n = 0 to N − 1 | whole-image | one workgroup | `Pp` | `Sₙ` |
| `main` | per pixel | the output | `A`, `c_N`, `c_{N−1}`, `S_{N−1}`, the input's alpha | the pixel: `O = A + soft(c_{N−1} − c_N, thr_{N−1}) + c_N`, inverted |

Each `decompose` reads `cₙ₋₁` and writes `cₙ₊₁` at its own pixel only, and the taps it reads are in the other buffer, so folding scale n − 1's synthesis into scale n's decomposition is race-free and saves N passes. There are 2N + 2 passes: 16 for mire1. Uniform blocks:

- `precondition`'s holds the transform (`p`, `A`, `B`, `wb'`, `M'`, the mode);
- each `decompose`'s holds its dilation, `1/σₙ²`, the previous scale's `σ²` and `adjt`, the pixel count;
- `main`'s holds the inverse (`bias'`, `R'`, `wb'`, `p`, `A`, `B`) and the last scale's `σ²` and `adjt`.

Only `main` reads the bias, so a bias drag reruns one pass once whole-image results are keyed apart (decision 15, planned). The forces reach the `decompose` passes, which then rerun, as in darktable.

**Memory** (decision 15): 48 bytes a pixel of scratch, as darktable's own working set is 80 bytes a pixel with input and output: 480 MB for a 10 MP image, 2.9 GB at 61 MP, over a 2 GB budget. It stays RGBA, counted in the plan and never refused where it binds; a tiled export holds it across its rounds and sizes its tiles without it, logging the total under `-d memory` where it exceeds the budget. On lavapipe each image above 8.4 MP binds only once decision 15's image-shaped scratch in row strips is built (the decomposition's halo is 2·2ⁿ rows, at most 128), refused until then, naming the pass. Three f32 a pixel (36 bytes, 2.2 GB) waits for decision 12's packed-RGB measurement.

**Non-local means**: scratch `T`, an RGBA image of the operation's input region.

| Pass | Kind | Size | Reads | Writes |
| --- | --- | --- | --- | --- |
| `nlm_precondition` | per pixel, binding scratch, so never fused (decision 13) | the input region | the input pixel | `T` |
| `main` | spatial, radius P + R | the output | `T` within P + R; the input's alpha; the offset table | the pixel |

The structure is left to the port (decision 13). The preferred one drops `nlm_precondition` and its 16 bytes a pixel of `T`. `main` then recomputes the transform from the input at each tap. That gives the same values bit for bit, and it is the structure the derivatives take (Gradients). The two passes stay if they measure faster at 10 MP on the M4. Either way each pixel's patch sums run in an order fixed relative to that pixel, so a tile starting anywhere gives the untiled result (Neighbourhood and scale). `main` keeps darktable's per-offset structure inside a workgroup. For each offset, the 16×16 tile's squared differences over its (16 + 2P)² footprint go into workgroup memory (each counted only when both pixels are inside the image). They are box-summed along rows into a (16 + 2P) × 16 array. Then each invocation sums its column of 2P + 1 and accumulates its weight and weighted pixel in registers. At P = 12, that is 6.4 KB and 2.5 KB of workgroup memory, under WebGPU's 16 KB. It is about (16 + 2P)²/256 differences per pixel per offset, against (2P + 1)² for a gather pixel by pixel. Barriers in the offset loop are reached by the whole workgroup. Its speed is to be measured (slice 8's timings, decision 15).

## Neighbourhood and scale

- **Wavelets:** whole-image passes (decision 15), at the pipe's scale in every pipe, never over a visible region. The decomposition's support grows to ±254 pixels at N = 7. darktable's own scale handling is the processing at the pipe's scale (principle 2). That means fewer scales below full resolution (N from s, bands keeping their frequencies), `strength × s` in the transform and `−0.5 ln s` in the bias. The manifest's radius is 0, as for the other whole-image operations. **Tiles:** it is one run, with its only input-reading pass per pixel and writing only the pixels of its own tile, so the operation opts in (`tiles_whole_image_passes`, decision 15). Every tile of an export's first round runs `precondition`, the last tile the decomposition, and the last round `main`. The 100% view and decision 15's full-resolution whole-image results come with the engine's.
- **Non-local means:** spatial, radius `P + R`, the offsets scaled by s inside `scatter` and P by `⌈radius × s⌉`, as darktable's export pipe does at any scale. At test 0027's settings `P + R = 16`. At darktable's soft limits (patch size 8, search radius 30, scattering 1) it is about 4,700. darktable's overlap is the same `P + K_scattered`, from the parameters. Apertrust's tiles grow by the manifests' radii, fixed, and only before demosaic, which writes exactly the tile: no operation after demosaic gets a grown input yet. Decision 13: the operation declares `Operation::reach(params, image)` = P + R at the pipe's scale, from the same setup function `prepare` uses for the offset table. Export tiles are worked backward through it, demosaic writing the tile grown by the reach, once regions are worked backward after demosaic (slice 9). Where no tile size fits the grown regions, the operations up to denoise run whole, as darktable's tiling gives up. Until slice 9, that fallback always applies, so non-local means' exports run untiled up to it. On lavapipe a reach above about 1,400 px is refused above 8.4 MP, an accepted exception on decision 7's list. The remedy, which comes with this port, is the offsets in groups. The kernel reads absolute coordinates, treats only the image's edges as edges (header's full size, not the region) and sums in an order fixed relative to each pixel.
- **The viewport:** both run after the downscale, at the viewport's scale, as darktable's preview pipe does, by darktable's export rule at that scale (decision 15). Non-local means keeps K and scales P and the offsets, never darktable's darkroom K = max(min(4, K), K·s) or preview K = min(3, K). Slice 8 times a frame at the defaults and the soft range's top, and a miss of the frame budget is decided then.

  Decision 15's full-resolution whole-image results for haze removal will run denoise at full resolution in their first round whenever haze removal is on and something upstream changes, a denoise drag included. That is the 100% view's round, planned in the engine before the Denoise (profiled) tool ships (decision 15; `docs/engine.md`, Pipes). Until then haze removal's viewport estimates at its own scale while denoise is planned. Slices 6 and 8 time denoise at full resolution at 10 and 61 MP on the M4. If a step with haze removal on takes longer than a frame, the remedy is decided then (decision 15). The options are the estimate held through an upstream drag, the estimate at the pipe's scale while dragging, or the cost accepted.

## Precision and special values

- **fp64 in darktable:** the `0.1 · logf(…)` of the exponent, the auto modes' `infer_*`, `scatter`'s offsets and `− 0.5 · logf(s)`: computed on the CPU in f64 as darktable's doubles, stored as f32, so nothing fp64 reaches a kernel.
- **Sums:** darktable sums each band's squares per thread in f32 (four threads, `reduction(+: sum_sq)`), Apertrust per workgroup then in one workgroup, also f32: rounding in the last bits of the thresholds, to measure.
- **The exponent:** `p ≥ 2` makes `(2 − p)` zero or negative. `p ≤ shadows ≤ 1.8` while every white balance coefficient is at least the scale s; a coefficient below `s/e²` could reach 2, which darktable divides by. The setup clamps p below 2 (1.99) so no kernel divides by zero, a departure only where darktable's output is not finite.
- **Square roots:** `√max(x² + bias', 0)` and `√A`: A > 0 from the schema's limit on the profile (`profile_a` ≥ 1e-12); the strength's minimum 0.001 keeps `k` > 0.
- **Negative and huge input:** `max(… + B, 0)` before every power, as darktable; no NaN checks (WGSL may assume none), and the output stays finite for finite input. The CPU path does not clamp the output: `− B` can leave dark pixels slightly negative, kept.
- **Determinism:** `fast_mexp2f` and `dt_fast_mexp2f` bit-exact (above); the force quantisation darktable's.

## CPU and OpenCL differences in darktable

- **Non-local means:** the OpenCL path (`USE_NEW_IMPL_CL 0`) is a different implementation, old bucket kernels accumulating each offset and its mirror, with their own edge handling. darktable's test 0027 allows 620,000 pixels between its CPU and GPU renders (`cpugpu.maxpix`), against 1,000 for 0013 and 130 for 0143. Apertrust follows the CPU's `nlmeans_core.c`.
- **Wavelets:** the OpenCL path decomposes every scale first, then synthesises coarse to fine, reading the band sums back to the host (`reduce_first`, `reduce_second`); it clamps the transform's and the inverse's results at 0 (`fmax`), which the CPU does not. Apertrust follows the CPU, its sums staying on the GPU (decision 15).
- **Compute variance:** CPU only.

## Deliberate differences

1. **darktable's compatibility paths are not ported:**
   - `use_new_vst` off (the plain generalised Anscombe transform, `precondition` and `backtransform`);
   - `fix_anscombe_and_nlmeans_norm` off (the norm `0.015/(2P + 1)`, and white balance factors from `processed_maximum`, weighted 2, 1, 2 for the wavelets).

   darktable sets both on for every new instance and shows their toggles only while off, for edits made before darktable 2.6 and 3.0, whose denoise the import of darktable's edits leaves out, naming it (`NotPorted`, decision 51). `prepare` returns `NotPorted` for either off, with a test. The migrations in `ports/denoiseprofile.rs` keep them only as far as the cases need, which have both on.
2. **Compute variance is not ported** (above): `NotPorted`, with a test.
3. **The band variances are always the whole image's** at the pipe's scale. darktable measures them per tile when it tiles the module (low memory, or a large image under its limits) and over the region its darkroom's full pipe renders at 100%. So its result there depends on its tiling. darktable-cli's export of the cases does not tile. Apertrust's tiled export equals its untiled one bit for bit (decision 13).
4. **Sums in a GPU reduction** rather than four threads' f32 sums: rounding, measured with the cases.
5. **Profiles by rawler's names and EXIF:** canonical names through rawler's own alias data and `apertrust-raw`'s renames (decisions 24 and 27), the ISO from rawler's EXIF by darktable's rule. Where they disagree with darktable's, a camera can get another profile or the generic one, so another result. The disagreements are:
   - a name the renames miss;
   - Nikon's Lo and Hi ISOs where rawler's IFDs give no count, which is every raw but a DNG;
   - maker-note ISOs;
   - StandardOutputSensitivity.

   On the corpus, 34 of 40 agree, five more find none on either side, and the sixth (OM System) is fixed by the renames.
6. **No highlight preservation shift** yet: the decoder reads the value into `Camera::highlight_preservation`, but this operation does not use it. `compensate_hilite_pres` is ported, its shift 0 and its default off, so a Fujifilm DR200 or DR400, or a Nikon in HLG, gets the profile of its recorded ISO, where darktable's default halves (or quarters) it.
7. **`p` clamped below 2** where darktable divides by zero (Precision).

None departs from what darktable-cli exports reproducibly for the cases, so no setting only the harness reaches is needed (decision 15).

## Tool binding notes

The first pass's Denoise (profiled) tool mirrors darktable's page (`docs/tools/README.md`, Denoise (profiled); decisions 2 and 29), in darktable's order:

1. Profile (the auto entry, "found ISO n", "interpolated ISO n" or "generic poissonian", then the camera's profiles by name);
2. Compensate highlight preservation (only with a shift);
3. Whitebalance-adaptive transform;
4. Mode;
5. for non-local means Patch size, Search radius, Scattering and Central pixel weight (non-local means auto hides the first three);
6. for wavelets Colour mode and the wavelet curve, one content tab per channel (all, R, G, B in RGB; Y0, U0V0 in Y0U0V0);
7. Adjust autoset parameters (the auto modes);
8. Strength;
9. Preserve shadows and Bias correction (not the auto modes).

The compatibility toggles and compute variance are not shown. The tool is planned.

- **Profile:** choosing a camera's profile copies its `a` and `b` and turns `profile_auto` off, as darktable's `profile_callback` copies them; the auto entry turns it on. The list needs the camera's profiles from the session (`profiles(camera)`, decision 24); copying green's `a` and `b` is all the schema stores.
- **The curve:** dragging moves `y` near the pointer with a Gaussian of the pointer's radius, `y ← (1 − f) y + f · y_mouse`, `f = exp(−(x_mouse − x_k)² / r²)` (darktable's `denoiseprofile_motion_notify`); `x` never moves.
- **Switched** (decision 32): the operation has no identity setting, so the Denoise (profiled) tool is untouched while off, as darktable's is. Its controls default to darktable's (`reload_defaults`, Strength 1), any change turns it on with them, and its reset turns it off.
- **Strength 0:** darktable's minimum is 0.001, and `k = strength × cs × s` divides the transform, so the operation is undefined at 0. As strength → 0 the thresholds → 0, and the weights of every non-zero offset → 0 (exactly 0 once `diss · norm − 2` exceeds 126, by `dt_fast_mexp2f`). The bias term vanishes against `x²`, so the output tends to the input without reaching it.
- **Presets:** darktable's "wavelets: chroma only": wavelets, Y0U0V0, strength 1.2, shadows 0, bias 0, the profile automatic, every curve 0.5 but Y0's at 0, central pixel weight 0.1, adjust autoset 1, compensate highlight preservation off. `reload_defaults`'s values are the tool's defaults, which it starts from once on (decision 32), so no preset holds them.

## Actions

None yet: the operation has no tool, so no darktable action of its module is ported (decision 98).

## Gradients

Decision 11: a slot only where the output pass's derivative entry points equal finite differences of whole renders.

- **Wavelets:** `bias` alone. It enters only `main`. Strength, shadows, the profile and the white balance reach `precondition` and every band's variance, and the forces the `decompose` passes, all whole-image, so their slots are undeclared.
- **Non-local means:** `strength`, `shadows`, `bias`, `central_pixel_weight`, four slots, exact by a restructure: `main`'s derivative entry points recompute the transform from the input for every tap rather than reading `T` from scratch, so the patch distances' dependence on strength and shadows is differentiated too. Patch size, search radius and scattering change integer offsets, piecewise constant: no slots.
- **Structure:** `main`'s loops are long (9 to 3,721 offsets), so, as grain's noise does, the derivative is forward mode through the loop (`fwd_diff` of the per-offset body). The backward entry point is each slot's forward derivative dotted with dLoss/dOutput, four forward sweeps, rather than Slang's reverse mode with checkpoints written at a run-time index (decision 10). `fast_mexp2f` and `dt_fast_mexp2f` get a `[ForwardDerivative]`: the slope of their octave, `−2^(−⌊x⌋ − 1)`.
- **Non-smooth spots:**
  - `max(·, 0)` before the powers and in the weights;
  - the soft thresholds' kinks at ±thr;
  - `fast_mexp2f`'s octave corners;
  - `√max(x² + bias' · wb', 0)`, whose derivative in the bias is unbounded where its argument nears 0 (dark pixels whose denoised value is at most 0).

  The bias's check may need its own step there (`ports::gradient_step`), or a GPU test at a negative bias, which the cases do not have (theirs is −0).
- Derivatives with respect to the input image are not exported (a gather's reverse mode is a scatter; `port-module`, Spatial modules).

## Test plan

- **Golden cases** (`crates/golden/cases/`, sidecars copied with the camera-RGB edit the tone equalizer's and haze removal's cases use: colorin set to the linear Rec2020 input profile, an identity):
  - `denoiseprofile-wavelets`: test 0013, version 10, wavelets Y0U0V0, strength 1 (0.4 migrated), shadows 1.1345, bias −0, curves 0.5; `disable: ["basecurve"]`, a display-referred curve after colorin.
  - `denoiseprofile-wavelets-rgb`: test 0143, version 11, wavelets RGB, strength 4; nothing to disable.
  - `denoiseprofile-nlmeans`: test 0027, version 10, non-local means, patch size 2, search radius 7, scattering 0.0964, central pixel weight 0.1; nothing to disable.
  - Edited, for what the tests lack: test 0013 with wavelets auto and adjust autoset 2 (the auto modes' inference); test 0027 with non-local means auto. Each says what changed.
  - All run as one-instance plans (decision 15). The harness's plan gives the operation an input descriptor with white balance 1. The cases need darktable's `dsc.temperature.coeffs`, the sidecar's temperature coefficients (2.115, 1, 1.398), in it. That takes a hook in the harness, `ports::plan_input(case, desc)`, beside `plan_context` (decision 15; slice 6), and `plan_context` with the raw's camera, make, model, alias and ISO included, which it gets from `raw::image_context`.
- **Tolerance:** `Tolerance::DARKTABLE`, unless a measurement argues otherwise.
- **Invariants:**
  - finite output for zero, negative, very bright and huge input;
  - the small-image identity;
  - the operation's output tends to its input as strength → 0, an operation invariant only, since the tool is untouched while off (decision 32);
  - the forces' quantisation and the auto modes' inference equal darktable's restated in Rust;
  - migrations of versions 10 and 11 as darktable's.
- **Profiles:**
  - the EOS 40D at ISO 1600 is darktable's profile exactly;
  - an ISO between two profiles interpolates as darktable does in f32;
  - below the lowest, above the highest and an unknown camera give the generic profile;
  - `skip` entries are left out;
  - two profiles at one ISO resolve as darktable's sort does;
  - every profiled model a rawler camera reaches, by alias or model in darktable's spelling, resolves;
  - the corpus agreement above as a test where the corpus is present.
- **`NotPorted`:** compute variance, `use_new_vst` off, `fix_anscombe_and_nlmeans_norm` off.
- **Tiles** (`crates/engine/tests/tiles.rs`):
  - wavelets in an export of several tiles equal the untiled export bit for bit, two rounds, with the tile search sizing tiles beside their scratch (decision 15);
  - non-local means likewise once slice 9 is built, at tiles that start off the workgroup grid, and before it through the untiled fallback.
- **Gradients:** `gradient` and `gradient --synthetic` on every case, exit 0.
- **The viewport:** decision 15's target against the export downscaled, measured per mode, the first measurement the baseline.

## Slices

What the port takes, as build tasks in order, each one deliverable, reviewed before the next starts. The engine tasks (5, 7 and 9) are a developer's and can run beside the port's in a worktree of their own; the rest are the porter's.

1. **The camera's identity** (decision 24), built: `Camera` has `make`, `model`, `alias` and `iso`; `apertrust-raw` resolves aliases from `rawler::decoders::CAMERAS_TOML` and reads the ISO by darktable's rule (The noise profiles, ISO); the engine copies them across; displays show the alias.
2. **The noise profiles** (decisions 24 and 45). The crate `apertrust-op-denoiseprofile` with its data and lookup only:
   - darktable's file verbatim, its parser (serde_json);
   - darktable's matching, sort and interpolation in f32;
   - the generic profile, `profiles(camera)` and the auto profile with its found, interpolated or generic name;
   - the tests in the Test plan's Profiles line, the checksum among them.

   Files: `crates/op/denoiseprofile/{Cargo.toml, src/lib.rs, src/profiles.rs}`, `data/noiseprofiles.json` and its entry in `data/README.md` (decision 45), CREDITS.md's darktable paragraph naming the noise profiles, the root `Cargo.toml` (`members`, `serde_json` under `[workspace.dependencies]`), `Cargo.lock`, `CREDITS.md` (`tools/credits.sh`); `cargo deny check` before the commit. Out of scope: the operation, its schema and kernels.
3. **Wavelets: schema, defaults and setup.**
   - The manifest (camera RGB 9, `default_enabled` off, provenance).
   - The schema version 1 (decision 24's profile fields; no `x`, no compatibility flags).
   - `defaults(image)` as `reload_defaults`.
   - `prepare`'s CPU side for wavelets and wavelets auto in both colour modes (Setup on the CPU, Wavelets only).
   - `NotPorted` for compute variance and the compatibility paths, and `tiles_whole_image_passes` on.
   - Unit tests restating darktable's arithmetic (forces, auto inference, matrices, scales, p's clamp).

   Files: `crates/op/denoiseprofile/src/{lib.rs, setup.rs}`. Out of scope: the kernel, non-local means.
4. **Wavelets: the kernel and registration.**
   - `precondition`, `decompose`, `combine` and `main` in Slang with `bias`'s derivative entry points.
   - The generated WGSL.
   - `OPERATIONS` and `KERNELS`.
   - order.md's row (`denoiseprofile | camera RGB 9 | no | 9.0, first after demosaic | Denoise (profiled)`).
   - The crate's entry in `docs/crates.md`.

   Files: `crates/op/denoiseprofile/{slang/denoiseprofile.slang, generated/denoiseprofile.wgsl, src/lib.rs}`, `crates/operations/{Cargo.toml, src/lib.rs}`, `crates/operations/order.md`, `docs/crates.md`. Out of scope: golden cases.
5. **Engine: tiles sized beside held whole-image scratch** (decision 15), built with haze removal's single run (`docs/engine.md`, Tiling, Whole-image scratch the export holds). The export's tile search:
   - leaves out the whole-image scratch the export holds;
   - logs the total over the budget;
   - refuses held scratch no tile can bind, naming its pass.

   It is tested on haze removal's scratch.
6. **The wavelets' golden cases.**
   - Cases 0013 and 0143 and the edited auto case.
   - `ports/denoiseprofile.rs`'s migrations of versions 10 and 11 to 12, `plan_values`, `perturbed_values` and `plan_input` (decision 15) at `main.rs`'s two plan call sites.
   - `run`, `gradient` and `gradient --synthetic`.
   - The tiled export against untiled (after task 5).
   - The viewport target's first measurement.
   - A timing at 10 and 61 MP on the M4 at full resolution (decision 15).
   - Results into this spec.

   Files: `crates/golden/src/{cases.rs, ports.rs, ports/denoiseprofile.rs, main.rs}`, `crates/golden/cases/denoiseprofile-*.xmp`, `crates/engine/tests/tiles.rs` or the operation's own GPU test, this spec, and a line in the `golden-tests` skill for `plan_input`.
7. **Engine: the reach and the untiled fallback** (decision 13, the interim). `Operation::reach` with its default from the manifest's radius times the scale; `split` ending the whole part after an operation after demosaic whose reach is above 0; a test with a spatial test operation after demosaic whose tiled export equals the untiled one through the fallback. Files: `crates/plugin/src/operation.rs` (and `PassKind::Spatial`'s documentation), `crates/engine/src/pipeline/regions.rs`, `crates/engine/tests/tiles.rs`. Out of scope: regions after demosaic.
8. **Non-local means** and its auto mode.
   - The offset table and `reach` from one setup function.
   - `main` (the transform recomputed per tap, or `nlm_precondition` into scratch if measured faster at 10 MP on the M4), darktable's edge rules, sums in an order fixed relative to each pixel.
   - The four slots' forward-mode derivatives and `fast_mexp2f`'s `[ForwardDerivative]`.
   - Case 0027 and the auto case.
   - A timing at 10 and 61 MP on the M4 at full resolution and of a viewport frame at the defaults and at the soft range's top (decision 15).

   Files: `crates/op/denoiseprofile/{src/setup.rs, src/lib.rs, slang/denoiseprofile.slang, generated/denoiseprofile.wgsl}`, `crates/golden/src/{cases.rs, ports.rs, ports/denoiseprofile.rs}`, `crates/golden/cases/denoiseprofile-nlmeans*.xmp`, this spec (results, timings). Its exports run untiled up to it until task 9.
9. **Engine: regions backward after demosaic** (decision 13), on decision 16's `ImageDesc` extent and origin, regions and buffers per instance and the pass header's origin and full size per instance:
   - each instance told its output region;
   - the backward walk through each reach;
   - demosaic writing its grown region;
   - the tile search over grown regions with the fallback past spatial operations;
   - tests on the CPU for regions and, on the GPU, a spatial test operation tiled against untiled at tiles off the workgroup grid, and a reach larger than the image.

   Files: `crates/plugin/src/{image.rs, operation.rs}`, `crates/engine/src/{pipeline/regions.rs, pipeline/builder.rs, export.rs}`, `crates/op/demosaic/src/*` if its region handling needs it, `crates/engine/tests/{tiles.rs, pipeline.rs}`, `docs/engine.md` (Regions' as-built paragraph). Out of scope: geometry.
10. **Non-local means in tiles:** its tiled export equals the untiled one bit for bit, and the lavapipe bound measured with `--max-binding 128`. Files: the operation's GPU test or `crates/engine/tests/tiles.rs`, this spec.

**Later:**

- the highlight preservation shift, from the image context's `Camera::highlight_preservation`, which the decoder now reads;
- maker-note ISOs with the metadata reader;
- decision 15's image-shaped scratch in row strips, needed before the Denoise (profiled) tool ships so the wavelets bind on lavapipe above 8.4 MP;
- the tool itself, switched as decision 32 has it.
