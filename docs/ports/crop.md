# Port spec: crop

Source: darktable (the reference release, commit 20891f6c6f), `src/iop/crop.c` (`modify_roi_out()`, `modify_roi_in()`, `distort_transform()`, `distort_backtransform()`, `_get_crop_offset()`, `_reduce_aligners()`, `commit_params()`, `process()`, `legacy_params()`, `reload_defaults()`), with `dt_iop_copy_image_roi` from `src/common/imagebuf.c`, `dt_pipe_is_export` and `dt_pipe_is_thumb` from `src/develop/pixelpipe_hb.h`, and `_check_usercrop` from `src/common/exif.cc`. The OpenCL path is `dt_opencl_enqueue_copy_image` in `process_cl()`. The reference is darktable's CPU path.

Status: ported in Slang (`crates/op/crop`), as an operation with its manifest, schema, `prepare` and `geometry` (`Crop`, `CropGeometry`), its sizes in `apertrust_color::crop`, shared with its tool. It is in `OPERATIONS`, off on a new photo, as darktable's is (decision 32). Its tool, Crop ([../tools/crop.md](../tools/crop.md)), owns its six parameters. Every window is a translation of its input region, so `prepare` returns no pass and the kernel runs only in its own test. Its default margins are a DNG's DefaultUserCrop where darktable keeps one, else 0, 0, 1, 1.

## Purpose

Keeps a rectangle of the photo, the frame, and drops the rest: the Geometry tab's Crop tool (`docs/tools/README.md`). Algorithmically a window of whole pixels, no interpolation: each output pixel is the input pixel at the window's corner plus its own place. An optional aspect, two integers, trims an export to an exact ratio by at most a few pixels.

## Pipeline

- **darktable position:** 24.5 in the v5.0 order, after the tone equalizer (24.0), before input colour (28.0) (decision 22).
- **Apertrust slot:** camera RGB 24.5, darktable's place.
- **Domain:** scene-referred: it moves linear values and computes nothing.
- **Input and output:** RGBA in camera RGB (`IOP_CS_RGB` by darktable's `default_colorspace`, `crop.c:163`); every channel moves with its pixel, alpha included.
- **Assumes earlier modules:** demosaic. darktable's `IOP_TAG_DISTORT | IOP_TAG_CROPPING` (`crop.c:152`): every later operation sees the cropped image, its size and its positions, and every earlier one is asked for the window alone (Neighbourhood and scale).
- **Layer support:** background only: it changes the image's geometry, which a layer cannot.

darktable's flags (`crop.c:145`): `IOP_FLAGS_ALLOW_TILING`, `IOP_FLAGS_TILING_FULL_ROI`, `IOP_FLAGS_ONE_INSTANCE`, `IOP_FLAGS_ALLOW_FAST_PIPE`, `IOP_FLAGS_GUIDES_SPECIAL_DRAW`, `IOP_FLAGS_GUIDES_WIDGET` and `IOP_FLAGS_CROP_EXPOSER`. One instance, as the schema's one operation per edit has it; the guides switch is the tool's Show guides row, which shows the Toolbar's guides inside the frame while Crop's photo mode is on (`AdjustDef::guides`).

## Operation

| Manifest field | Value |
| --- | --- |
| `id` | `crop` |
| `version` | 1 |
| `slot` | camera RGB, 24.5 (decision 22) |
| `domain` | scene |
| `layers` | false |
| `differentiable` | false: no continuous parameter a gradient flows through (Gradients) |
| `radius` | 0 |
| `default_enabled` | false: darktable leaves it off on a new photo (decision 32) |
| `provenance` | darktable, commit 20891f6c6f; `src/iop/crop.c`, `src/common/imagebuf.c` |

## Parameters

darktable params version 3 (`DT_MODULE_INTROSPECTION(3, dt_iop_crop_params_t)`, `crop.c:44`), `dt_iop_crop_params_t` (`crop.c:61`), under darktable's names:

| Name | darktable field | Type | Range | Default | darktable's `$DESCRIPTION` | Owner |
| --- | --- | --- | --- | --- | --- | --- |
| `cx` | `cx` | float | 0 to 1 | 0 | left | Crop |
| `cy` | `cy` | float | 0 to 1 | 0 | top | Crop |
| `cw` | `cw` | float | 0 to 1 | 1 | right | Crop |
| `ch` | `ch` | float | 0 to 1 | 1 | bottom | Crop |
| `ratio_n` | `ratio_n` | int | −16,777,216 to 16,777,216 | −1 | | Crop |
| `ratio_d` | `ratio_d` | int | −16,777,216 to 16,777,216 | −1 | | Crop |

- **The margins** are fractions of the input's width and height. `cw` and `ch` are the right and bottom edges, not a width and height.
- **The aspect** is `ratio_d`:`ratio_n`, `ratio_d` the larger term. It is negative where the frame is turned against the input's orientation (darktable's flip, `_event_key_swap`, `crop.c:1181`). The pairs mean:
  - 0:0 is freehand.
  - ±1:0 is the original image's ratio.
  - Any other pair is a defined ratio (`commit_params`, `crop.c:640`).
  - −1:−1, the default, is darktable's "not set yet", which its GUI replaces with the last aspect chosen (`gui_update`, `crop.c:1130`).

  The operation reads the aspect only for an export's alignment (Setup). There −1:−1 aligns to nothing, as freehand does: `_reduce_aligners` gives 1:1, which is not exact.
- **The ints' range.** darktable gives them none. ±2²⁴ holds every one of the tool's 23 aspects, darktable's 22 (`crop.c:1266`) and 5.8's 1.91:1 (below), the largest the golden cut's 16180340, and every value an f32 control holds exactly, which the tool needs (deliberate differences).

## Parameter versions

| Version | Layout | Here |
| --- | --- | --- |
| 1 | `cx`, `cy`, `cw`, `ch`, `ratio_n`, `ratio_d` | read as version 3: `legacy_params` (`crop.c:208`) copies the same 24 bytes into version 2 with `aligned` false, which version 3 then copies back |
| 2 | version 1 and `aligned` | refused: its step to version 3 (`crop.c:220`) corrects "original image" squares from bad edits by the image's size and orientation as darktable loads it. The import of darktable's edits will need it (decision 51) |
| 3 | as version 1 | current |

Version 1 is darktable's own in its integration tests 0094, 0095 and 0103.

## Defaults (`reload_defaults`)

darktable's (`crop.c:882`) take the margins from the image's `usercrop`, top, left, bottom and right. That is a DNG's DefaultUserCrop: tag 0xc7b5 of `Exif.SubImage1`, else of `Exif.Image`, four floats. They are kept only where they differ from 0, 0, 1, 1 and leave more than 5% each way (`_check_usercrop`, `exif.cc:886`). Otherwise the margins are 0, 0, 1, 1. `ratio_n` and `ratio_d` are −1.

Apertrust's are darktable's. `apertrust-raw` reads the tag from the raw's IFD, else the first IFD, with the same checks, into `Camera::user_crop` (decision 24). `defaults` sets `cx` to its left, `cy` to its top, `cw` to its right and `ch` to its bottom, with −1:−1. On a photo with none, the defaults are the schema's 0, 0, 1, 1 and −1:−1. The fractions apply to crop's input, the image after orientation, as they are: no turn for the DNG's Orientation, nothing relative to its DefaultCrop, as darktable applies them. The operation stays off on a new photo, so only the frame it starts from changes.

## Setup on the CPU (`commit_params`)

- **Clamps** (`crop.c:634`): `cx` and `cy` to 0…0.99, `cw` and `ch` to 0.01…1 (`MIN_CROP_SIZE`, `crop.c:46`). A box whose right edge lies left of its left edge is not clamped further; `modify_roi_out`'s `MAX(4, …)` then gives it 4 pixels.
- **`d->aspect`** (`crop.c:643`) is computed from the ratio, the sensor's ratio for ±1:0, but read only by `modify_roi_out`'s debug print and the `keep_aspect` sizes it prints (`crop.c:541`): not ported.
- **The focused branch** (`crop.c:625`): darktable renders the whole image while the module has focus, in its darkroom's pipes. Apertrust has no focused tool: Crop's Adjust photo mode takes its place, its view `uncropped`, listed in the manifest's `photo_mode_views`, under which `geometry` returns `None`, so the live frame alone plans the photo whole (`docs/tools/crop.md`, On the photo).
- **`prepare`** returns no pass and no scratch: its output is its input region, its origin moved (`docs/engine.md`, Geometry, The interface). It refuses no setting.
- **An identity leaves the plan:** where the window is the whole input in this pipe, `geometry` returns `None`, and `prepare`'s output, its input, is no change, so the planner leaves crop out, as it leaves orientation at no rotation. Margins at 0, 0, 1, 1 with an exact aspect still trim an export (below), which is then no identity there.

## The window (`modify_roi_out`)

`apertrust_color::crop::window(input, frame, ratio, export)`, at full resolution on the input's extent, in f32 as darktable computes it (`crop.c:517`):

1. `px = (float)W · cx`, `py = (float)H · cy`, `odx = (float)W · (cw − cx)`, `ody = (float)H · (ch − cy)`;
2. `x = max(0, (int)px)`, `y = max(0, (int)py)`, `width = max(4, (int)odx)`, `height = max(4, (int)ody)`;
3. **in an export, with both terms non-zero** (`crop.c:535`), the alignment:
   - `align_w` is `ratio_d` where `width ≥ height`, else `ratio_n`, and `align_h` is the other (`crop.c:557`);
   - `_reduce_aligners` (`crop.c:305`) takes their absolute values, at least 1, and divides both by 7, 6, 5, 4, 3 and 2 in turn while each divides. The alignment is exact where both end at 16 or less and one above 1;
   - where exact, `dw = width mod align_w` and `dh = height mod align_h`, then `x += dw / 2`, `y += dh / 2`, `width = max(4, width − dw)` and `height = max(4, height − dh)` (`crop.c:560`);
4. **inside the input** (deliberate differences): where `max(4, …)` would carry the window past the input's edge, `x` and `y` are pulled back so it ends there.

darktable's exact aspects among the 23: 5:4, 14:11, 45:35 (9:7), 4:3, 7:5, 3:2, 16:10 (8:5), 16:9, 2:1 and 300:100 (3:1). Not exact, so never aligned: square, 10:8 in print (2445:2032), 8.5×11 (110:85, 22:17), ISO 216, the golden cut, widescreen (185:100, 37:20), 1.91:1 (1080:566), CinemaScope, 21:9, anamorphic and 65:24.

**Only an export aligns,** as darktable's `dt_pipe_is_export(…) || dt_pipe_is_thumb(…)`: `export` is `ImageContext::pipe == PipeKind::Export`, and the viewport's window is never trimmed. Apertrust's rendered thumbnails are the viewport's plans, so they do not align (deliberate differences).

## Geometry (`CropGeometry`, decision 16)

- **`extent`:** `window`'s width and height.
- **`input_region`,** `modify_roi_in` (`crop.c:576`): the output region moved by the window's corner at the pipe's scale, its size kept. The corner is `x + (float)(W · scale) · cx`, truncated toward zero as C's `int += float` truncates it, then clamped to `0…floor(W · scale)`. In darktable `W · scale` is the input's full size times `roi_out->scale` in f32, not the planner's rounded `Extent::scaled`. The port takes darktable's, so at scale 1 the corner is `window`'s exactly, unaligned. Then it is pulled back to lie inside `Extent::scaled` (deliberate differences).
- **The aligned corner.** In an export the alignment moves the window's corner by `dw / 2` and `dh / 2`. In darktable, `modify_roi_in` reads from `cx` and `cy` alone, so its export of an aligned window starts at the unaligned corner. The port does the same: `input_region` adds `cx` and `cy`'s corner, never the alignment's shift, which then shows only in `extent`, as in darktable's output.
- **`forward` and `backward`,** `distort_transform` and `distort_backtransform` (`crop.c:463`, `crop.c:485`): less and plus the window's corner on the input's extent at full resolution. The corner comes from `_get_crop_offset` (`crop.c:451`), which runs `modify_roi_out` on `buf_in`, so in an export the offset includes the alignment's `dw / 2`. `forward` returns `None` outside the window, as `Geometry::forward` asks. In darktable, `distort_transform` returns the point unclipped.
- **`whole_pixels`:** false: it crops, so an export at a size through it is planned at the export's scale, or at full resolution with high quality (decision 16).
- **`makes_any_region`:** false: a window runs no pass, its output its input region moved, so an export at a size makes only what the resample reads after it (decision 153).

## Per pixel (`process`)

darktable's `process` (`crop.c:594`) is `dt_iop_copy_image_roi`, which copies the input region to the output whole where the two are the same size, as `modify_roi_in` makes them (`imagebuf.c:188`); OpenCL copies the image. A translation: `prepare` returns no pass, and the planner hands the input's buffer on as the output's, its origin moved (`docs/engine.md`, Geometry, The interface).

The kernel, `main` in `crop.slang`, is kept as decision 20 gives every operation crate its kernel: each output pixel of its region at the header's origin reads the input pixel `backward` names, less the input region's origin, all four channels. `prepare` never returns it; it runs in the engine's test against the CPU maps (Test plan), and later as a mask's warp with layers (decision 34, darktable's `distort_mask`).

## Neighbourhood and scale

- **Neighbourhood radius:** none; the manifest's radius is 0.
- **Scale dependence:** the window is worked out at full resolution and its corner at the pipe's scale by `modify_roi_in`'s arithmetic. It runs after the viewport's downscale, as every geometry does, and the downscale writes only the region crop's input region asks for (`docs/engine.md`, Geometry, What is built).
- **Tile overlap needed:** none. A tile's input region comes back through `input_region`.
- **What earlier operations see:** the window. Whole-image passes before crop, the tone equalizer's and haze removal's, cover it, as darktable's export computes them on the `roi_in` crop's `modify_roi_in` passes upstream (`docs/engine.md`, Whole-image passes before a crop).
- **What later operations see:** the cropped image, its extent their stage, as darktable's `buf_in`: vignetting centres itself on the crop.
- **The session's frame** (`Values::extent`) is the viewport's window, unaligned, the frame the viewport fits, the plan's extent on the live context, where an export's context would give the aligned window. An export's size is the export's own (`export.rs`, `output_extent`). A picked area lies in the photo as the export renders it (`picker::Geometries`), up to 7 pixels at full resolution from the viewport's window where an exact aspect trims it.

## Precision and special values

None. It moves bits and computes nothing per pixel: the window's f32 products and truncations are darktable's; no fp64, no division; NaN and infinity move as they are.

## CPU and OpenCL differences in darktable

None: both copy the input region whole.

## Deliberate differences

- **The window is the photo's pixels there** (decision 128). In darktable the pipe asks demosaic for the window alone, which it interpolates without the neighbours outside it. So darktable's export with crop differs from its export without crop within 4 pixels of the window's edge. With RCD from an odd column it differs across the whole window (on the D5100 below, 0.927 8-bit levels over 54% of the window's pixels). Apertrust's planner asks demosaic for the window with its margin, as for a tile, so its window is its export without crop cut there. The golden cases and the exit test compare it with darktable's render without crop, cut to the window.
- **A window inside the input.** Where `MAX(4, …)` or a box under 4 pixels would carry darktable's window past the input's edge (an input under 400 pixels at `cx` 0.99), darktable would read past its buffer. The port pulls the corner back so the window ends at the edge. `input_region` does the same at a scale, where darktable's corner can end a pixel past `Extent::scaled`.
- **Thumbnails do not align.** darktable aligns its thumbnail pipe as it does an export; Apertrust's thumbnails are the viewport's plans, unaligned: at most 15 pixels of the full-resolution window, at a thumbnail's scale under a pixel.
- **The ints' range** is ±2²⁴, where darktable's has none: every aspect darktable lists, and every one its typed ratio makes from a control, lies inside it.
- **Orientation's turns swap the shown margins exactly** (`after_action`), so a turn and its inverse give them back. In darktable, `_crop_handle_flip` computes an f32 `1 − x` at each turn and can land a few f32 steps away. After rotate 90 degrees CW then flip horizontally on `crop-freehand`'s frame, darktable stores Left two f32 steps from Apertrust's, the window the same (`crop-turned`).
- **`d->aspect` and `keep_aspect`** are not ported: they feed only a debug print.
- **Version 2 parameters** are refused, until the import of darktable's edits (decision 51).

## Tool binding notes

The Crop tool owns all six parameters ([../tools/crop.md](../tools/crop.md)), switched, as darktable leaves the module off on a new photo (decision 32).

- **The Aspect list** is darktable's 22 aspects at the reference release (`gui_init`, `crop.c:1266-1290`) and 1.91:1 (1080:566). That one option follows darktable 5.8 (`release-5.8.0`, `crop.c:1350`), added by commit e09e0628c8, its label settled by ff3cab3805 and 1ca7a648c2. The rest of the port stays at the reference release.
- **The units:** each margin is shown in percent from its own edge. Left and Top are `cx` and `cy` by 100. Right and Bottom are `cw` and `ch` by darktable's factor −100 and offset 100. The terms are shown as they are, whole numbers.
- **The follow writes** (rule 13):
  - A margin moved holds the frame at the aspect from that edge: `_aspect_apply` with the edge's grab (`crop.c:772`), then `_commit_box` (`crop.c:324`). Every margin is written back, the moved one too, as `_update_sliders_and_limit` does (decision 126).
  - Either term, written by an Aspect option or a typed ratio, writes the four margins from `GRAB_HORIZONTAL`.
  - Nothing is written in Freehand, at −1:−1 or where `_aspect_ratio_get` gives no aspect.

  They work in crop's input's pixels, `ImageContext::stage`, as darktable's `dt_dev_get_processed_size`.
- **The flip:** `ratio_d` negated and the frame held at the turned aspect by `_event_key_swap`'s grab, then `_commit_box` (`crop.c:1181-1199`), every margin written.
- **Orientation's turns:** `_crop_handle_flip` (`crop.c:1235-1250`) is the handler crop registers in `gui_init` (`crop.c:1447-1448`). Orientation's `_crop_callback` calls it after its four buttons (`flip.c:511-523`). It is Crop's `after_action` on those four actions (`ProcessingDefinition::follows_actions`, decision 27). Each margin as shown takes the one of the edge that turns to its own, darktable's mapping of the fractions. Every margin is written and the terms are kept. Nothing is written for a whole frame, as its early return. In darktable, `gui_update` after it runs `gui_changed`, whose `_commit_box` returns at once inside `dt_iop_gui_update` (`DT_IN_GUI_UPDATE`), so the margins are stored as mapped, unaligned. Sent in the turn's change, a step of each tool in one batch, as darktable adds the flip's history item and then crop's.
- **The typed ratio:** `_event_aspect_presets_changed`'s parser for text no option matches (`crop.c:939-1007`), its terms' larger first, a decimal through `_float_to_fract` and the binary GCD; refused text keeps the aspect, where darktable sets Freehand.
- **−1:−1:** the tool's default, which the app shows at the last aspect chosen and writes with a crop's first change, as `gui_update` does (`crop.c:1135-1139`). The exceptions:
  - An Aspect option or a typed ratio writes its own terms.
  - A control's reset, the tool's reset or the tool turned off writes none.

  The CLI writes none, as darktable-cli has no GUI to write it.
- **What is an identity:** 0, 0, 1, 1 at freehand, or at an aspect that is not exact; at an exact aspect an export still aligns. **darktable's defaults for a new instance:** the margins from DefaultUserCrop or 0, 0, 1, 1, and −1:−1.

## Actions

darktable's actions for the module (decision 98), with their Apertrust ids:

| darktable | Its default | Apertrust |
| --- | --- | --- |
| the module, shown and focused | C (`crop.c:1450`) | the Crop cursor, `tool-crop-cursor-crop`, on C |
| `aspect` | none | `tool-crop-preset_row-aspect_ratio` |
| the aspect's quad, `flip` | none | `tool-crop-flip`, on X, Apertrust's own default |
| `margins`, the collapsible section | none | its group's action, with decision 98's widget actions |
| `left`, `right`, `top`, `bottom` | none | `tool-crop-control-left`, `-right`, `-top`, `-bottom` |
| `mouse_actions`: drag on the borders, Shift+drag keeping the ratio | | the Crop cursor's gestures: a drag on a corner or an edge, Shift scaling about the centre (`crop/on_photo.rs`) |

## Gradients

None, an understood gap as the raw stage's are. A window has no continuous parameter a gradient flows through, its edges whole pixels by `(int)` truncation. So the kernel exports neither `crop_backward` nor `crop_forward_diff` (`Kernel::derivatives` false, the manifest's `differentiable` false). `apertrust-golden gradient` reports the cases as having no gradient port. Its derivative with respect to its input image is the window itself. That comes with the derivatives with respect to images, which no operation exports yet.

## Test plan

- **Golden cases.** darktable's integration tests have no case for crop alone, so three cases' sidecars are Apertrust's, test 0000-nop's history with a crop entry at version 3, on `mire1.cr2` (3908×2602), and two are darktable's own, `crop-square-0094`'s and `crop-turned`'s:
  - `crop-3-2`: a 3:2 window whose export alignment trims both sides;
  - `crop-freehand`: a window off centre at 0:0, which the alignment leaves;
  - `crop-square-0094`: test 0094-highlight-segmentation's sidecar on its image, its crop entry darktable's own at version 1, a 1:1 window, which is not exact.
  - `crop-turned`: `crop-freehand`'s frame after Orientation's rotate 90 degrees CW then flip horizontally, pressed in darktable's GUI. Its sidecar is as darktable wrote it, with crop's margins moved by `_crop_handle_flip` (`crop.c:1235`). The window is 1181 by 1813, on the turned photo, 2602 by 3908, the tool's X15 (mean 0, max 0 on the Apple M4);
  - `crop-3-2-whole`: the whole frame at 3:2, which only the export's alignment trims, 3908 by 2602 to 3906 by 2602. It is read from x 0, as `modify_roi_in` takes the unaligned frame's corner. It is the tool's X6 (mean 0, max 0 on the Apple M4).

  Each runs as a one-instance plan, its output's size taken from the plan. **Expected output:** the case's input, darktable's render without crop, cut to the window (decision 128), once darktable's render with crop is found there. A render with crop is found there when its size is the window's and its interior, 4 pixels in, is nearer the input at the window's corner than one pixel off in any direction (`ports::crop`, with its tests). **Tolerance:** none, mean and max ΔE2000 0 (`cases::CROP`).
- **The exit test** (`apertrust-golden pipeline --add crop-3-2`, `--add crop-freehand`): both sides crop the raw to its declared image, as with a warp added, so the fractions apply to the same image. In darktable's history crop is left out. The harness cuts its render to the window, compared whole within the exit bar (decision 128).
- **`apertrust_color::crop`:** the window against `modify_roi_out` restated, in the viewport and in an export, both orientations and turned ratios; `_reduce_aligners` on the 23 aspects; −1:−1 and freehand never aligning; a window inside a small input.
- **The operation** (`crates/op/crop`): the clamps; the input region against `modify_roi_in` at scales 1, 0.5 and 0.137, inside the input; `forward` and `backward` the corner and each other's inverse, `None` outside; an identity leaving the plan; no pass; the defaults, the schema's and a DNG's user crop (`defaults_take_a_dngs_user_crop`).
- **The user crop** (`apertrust-raw`): darktable's checks on the values alone (`user_crop_is_darktables_check`), and the tag read from DNGs rawler's writer makes, in the raw's IFD, in the first IFD of one with no preview, and absent (`a_dngs_default_user_crop_is_read`). No raw.pixls.us DNG carries one darktable keeps: the Leica Q2's is 0, 0, 1, 1.
- **The engine** (`crates/engine/tests/geometry.rs`):
  - the kernel against `backward` on the CPU, bit for bit;
  - an export through crop the input windowed on the CPU, Bayer and X-Trans, whole and tiled, bit for bit;
  - the viewport of a cropped photo its export downscaled.

## Golden results

On a Radeon 780M (RADV, Vulkan), against darktable-cli 5.6.2's official Linux x86-64 AppImage, each case's expected output darktable's render without crop cut to the window, darktable's render with crop found at that window first (decision 128):

| Case | Input | Window | Mean | Max | Over max | Verdict |
| --- | --- | --- | --- | --- | --- | --- |
| `crop-3-2` | 3908×2602 | 3516×2344 | 0 | 0 | 0 | PASS |
| `crop-freehand` | 3908×2602 | 1813×1181 | 0 | 0 | 0 | PASS |
| `crop-square-0094` | 5492×3672 | 2360×2360 | 0 | 0 | 0 | PASS |

Against darktable's render with crop on, before decision 128, the interior matched bit for bit and every pixel over the max lay within 4 pixels of the window's edge (23,885 on `crop-freehand`), where darktable's demosaic interpolates without neighbours.

**The exit test,** `pipeline --add crop-freehand` and `--add crop-3-2` on the same machine. With each:

- 27 of the 29 raws pass;
- every mean ΔE2000 is 0.001;
- the most over 2.3: 0.0006%, the X100VI's;
- the large ones run in up to 12 tiles;
- the A1 and A6400 fail as they do without crop, on their lossy ARWs' dither seed (decision 23).

Against darktable's render with crop on, the D5100 failed `crop-freehand` at a mean of 0.278, its window starting on an odd column, where RCD changes darktable's whole window (deliberate differences).

**A DNG's user crop,** `apertrust-golden crop-default` on a Pixel 4a DNG (4016×3008) with its `DefaultUserCrop` set by `exiftool -DefaultUserCrop="0.1 0.25 0.9 0.75"`, on the same machine and darktable. It compares darktable's history entry for crop with no parameters, which darktable fills with the module's defaults for the image, and Apertrust's Crop turned on at its defaults. Both windows are 2008×2406 at (1004, 300) of the 4016×3008 render. On darktable's side the crop equals its render without crop cut there, past a 12-pixel edge:

- mean ΔE2000 of 9e-11 and a max of 3.5e-5;
- 65 of the 4.8 million pixels differ in one channel by 1.2e-7, a step of an f32 near 1, which the crop cases' max of 0 would count as over, so the command's tolerance is 1e-4.

Within 11 pixels of the window's edge the two renders differ, as they do in the cases above, with the Pixel 4a's demosaic reaching further in than 4. With the left edge at 0.2, column 803, the whole window differs, as the D5100's does on `crop-freehand`: RCD from an odd column (deliberate differences). The window's size and place still match, and the command fails on its pixels.

## Open questions

1. **The viewport's window and the export's** differ by an exact aspect's alignment, up to 15 pixels of the full-resolution window, as darktable's darkroom and export do. Crop's tool shows the export's size in its Size fields.
