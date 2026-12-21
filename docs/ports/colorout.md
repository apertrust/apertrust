# Port spec: output colour profile (colorout)

Source: darktable (the reference release, commit 20891f6c6f), `src/iop/colorout.c` (`commit_params()`, `process()` through `_transform_cmatrix_linear` and `_process_fastpath_apply_tonecurves`), with `src/common/colorspaces.c` (`_colorspaces_create_srgb_profile`, `_create_lcms_profile`). The reference is darktable's CPU path.

Status: ported.

- **Code:** the kernel is `slang/colorout.slang` in `crates/op/colorout`, its setup `src/lib.rs`.
- **Coverage:** sRGB, linear Rec2020 and linear Rec709 as output; other profiles and ICC files return `NotPorted`. It reports the pipe's output profile through `Operation::output_profile` (decision 26), sRGB's for a type without a matrix.
- **Checks:** unit tests, the engine's tests and the CLI's exports. darktable's sRGB export is its comparison, through Phase 1's exit test, `apertrust-golden pipeline`. That test holds colorout at its defaults against darktable-cli's 16-bit sRGB export. 27 of the corpus's 29 raws pass (Sony's two lossy ARWs wait for rawler's dither-seed fix).
- **Tool:** the Output colour profile tool owns both parameters (`docs/tools/output-colour-profile.md`), so `--param` sets neither. Its Export profile writes `type`, an edit choosing only sRGB until the display path converts from the edit's profile (decision 26), and it fixes `intent` at perceptual.

## Purpose

Takes the finished image from the working space, linear Rec2020, to the output's colour space and encoding: sRGB for the CLI's PNGs. Its settings belong to the Output colour profile tool, darktable's (decision 2).

## Pipeline

- **darktable position:** display 70.0 in the v5.0 order (`src/common/iop_order.c`), after finalscale (69.4) and the display-referred modules, before clahe (71.0), overexposed, rawoverexposed, dither, borders, watermark and gamma (78.0).
- **Domain:** display-referred; working RGB in, output RGB out, encoded with the output's tone curve.
- **Layer support:** background only.

## Parameters

darktable params version 5: `type` (profile type, default sRGB), `filename`, `intent`. Apertrust leaves out the file name. Both belong to the Output colour profile tool. It shows `type` as Export profile and fixes `intent`, which darktable shows only under a preference that is off by default. darktable's export overrides the type with the export's profile; the CLI uses colorout's.

**The pipe's output profile** (decision 26): colorout implements `Operation::output_profile(params)`. It returns the matrices to and from XYZ D50 of its `type`. The planner puts them into the image context for every operation's `prepare`, as darktable's `commit_params` publishes the pipe's output profile (`dt_ioppr_set_pipe_output_profile_info`). A type without a matrix reports sRGB's, which darktable puts in place of a profile without one, Lab's included, so the pipe always has a profile. Here that is every type `prepare` refuses as not ported. In an export with a profile of its own, that profile reaches colorout as its `type` for that export only, as darktable's export sets `p->type = pipe->icc_type`. The viewport and stills keep the edit's profile, never the display's, which darktable's darkroom uses (principle 2).

## Setup on the CPU

The matrix is XYZ D50 → output RGB after working RGB → XYZ D50. Both come from lcms profiles built as darktable builds them: the profile's primaries with `D65xyY`, Bradford-adapted to D50. sRGB and the working space share their white, so for them the adaptation cancels.

## Per pixel (`process`)

`out = curve(M · in)`: for sRGB, darktable's parametric curve (2.4, 1/1.055, 0.055/1.055, 1/12.92, 0.04045) inverted, `12.92 x` up to 0.0031308 and `1.055 x^(1/2.4) − 0.055` above; negative values clip to 0, as darktable's table does. Linear profiles have no curve. Alpha passes through.

**The live frame's gamut marks:** in the live frame's plans alone, where the session sets `ImageContext::marks_gamut`, the fourth channel is 1 where a channel of `M · in` is below 0, and 0 elsewhere. A channel below 0 is a colour outside the output profile's gamut, which sRGB's curve clips to 0 and a linear profile keeps. The colour is the same to the bit. The Viewer's out of gamut overlay reads it (`docs/gui.md`, The scopes). Its word in the parameters, after `curve`, was their padding. So the parameters, keys and output of an export, a thumbnail, a still and the golden harness are as they were.

## Deliberate differences

- **The curve itself, not darktable's table:** darktable samples the inverted curve in a table of 65536 and interpolates below 1, and above 1 extrapolates with an exponential fitted to the table's top; Apertrust evaluates the curve, which differs by about 1e-5 below 1 and slightly above it, where 8-bit output clips anyway.
- **No Lab before colorout.**
- **Only sRGB and linear Rec2020 and Rec709.**
- **No derivatives:** colorout has no continuous parameters.
- **The live frame's gamut marks,** which darktable's colorout does not write. darktable's gamut check (`DT_PROFILE_GAMUTCHECK`) paints those colours in the display pipe instead. It checks against the softproof profile, sRGB by default. Apertrust checks against the edit's output profile, and its Viewer draws its overlay from the mark, the colour unchanged.
- **The viewport's output profile is the edit's, never the display's** (decision 26, principle 2): darktable's darkroom publishes the display's profile as the pipe's, so filmic rgb and AgX's "export profile" map against the display there. Apertrust's viewport and stills keep the edit's profile, so the screen computes what the export does, and the display colour path converts from it.
- **The output profile's XYZ D50 to RGB matrix is inverted in f64:** `xyz_d50_to_rgb` is the f64 inverse of the profile's RGB to XYZ D50, rounded to f32. In darktable the f32 matrix is inverted with `mat3SSEinv` (`_colorspaces_get_matrix_from_profile`), so the two can differ in their last bits.

## Actions

darktable's actions for the module (decision 98), with their Apertrust ids. Built: the tool's own actions, its cursors and `tool-<tool>-enable`; the control, row, group, tab, picker, view and setting actions, and the tool node's elements, come with decision 98's generated actions (planned):

| darktable | Its default | Apertrust |
| --- | --- | --- |
| `output intent`, a dropdown, shown only with the preference `plugins/lighttable/export/force_lcms2` | none | not ported: the intent is fixed, owned with no control |
| `export profile`, a dropdown | none | `tool-output_colour_profile-control-export_profile` |

The module's own `show`, `reset` and `presets` elements are the node `tool-output_colour_profile`'s, and `enable` has no counterpart: the tool is always on, as darktable gives the module no button for it (decision 98); `focus` is not ported.

## Test plan

- **Unit tests:**
  - sRGB keeps white and has the curve.
  - Rec2020's red lies outside sRGB.
  - Linear Rec2020 out is the identity.
  - Only the live frame's parameters mark the gamut, an export's keeping their bytes.
  - Each ported type's `output_profile` matrices invert each other, both ways, within 4 f32 epsilons (the largest error 1.2e-7).
  - A type without a matrix, Lab, reports sRGB's.
- **In the engine:**
  - Every `prepare` sees colorout's profile, in the export and viewport pipes, and a plan without colorout sees `None`.
  - Changing `type` changes it.
  - Through sRGB, the live frame marks Rec2020's primaries and a red too bright as outside, its colour the export's to the bit, while the export clips them to 0 and passes alpha through (`crates/engine/tests/pipeline.rs`).
  - The session's live frame marks a photo's colours once its red is mixed out of gamut, and the photo's own context marks nothing (`session/tests/frames.rs`).
  - Every part of a tiled export, before its tiles and in a first round, sees the whole export's (`crates/engine/tests/tiles.rs`).
- **Against darktable:** `apertrust-golden pipeline`, the exit test, compares each corpus raw's sRGB export, colorout at sRGB and perceptual, with darktable-cli's; no golden case moves colorout's profile.
