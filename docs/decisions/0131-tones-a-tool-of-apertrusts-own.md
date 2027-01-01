# 0131. Tones, a tool of Apertrust's own

## Context

The first pass mirrors darktable: one tool per darktable module, as darktable has it ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)). Exposure's page already departs from darktable's ([0088](0088-exposures-page-as-redesigned.md)). Two questions: may the first pass hold tools of Apertrust's own design, and the first with an operation of its own, Tones: how is it built?

Tones is four sliders, Highlights, Shadows, Whites and Blacks, the controls a photographer reaches for first after Exposure, for 0.1, the first numbered release. darktable has no module of that shape:

- **The tone equalizer** works on bands at fixed mask EV, so what counts as a highlight moves with Exposure, and its mask compensations are the setup a person must do first.
- **RGB levels'** white is a linear scale, per channel or by a norm, which shifts colour.

The constraints:
- an unedited photo, the golden cases and Phase 1's exit test must not change;
- every engineering rule holds (GPU-resident, fp32, no CPU code path);
- each parameter has one owning tool ([0004](0004-tools-for-people-operations-for-algorithms.md)) and no control sets several;
- a tool that is off leaves the photo untouched ([0032](0032-tools-off-until-first-touched.md)).

## Decision

### Tools of Apertrust's own design in the first pass

**Beside the darktable modules as [0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md) mirrors them, the first pass holds tools of Apertrust's own design, of two kinds.** Each is decided on its own: its name, page, controls and place are product choices, recorded as a decision and given a page in `docs/tools/`.

| | A darktable tool with a page of Apertrust's own | A tool over an operation of Apertrust's own |
| --- | --- | --- |
| What is Apertrust's | Its page | Its page, controls and operation |
| What stays darktable's | Its controls, stored values and processing | Nothing |
| The first | Exposure ([0088](0088-exposures-page-as-redesigned.md)), then the Tone Equalizer ([0137](0137-the-tone-equalizers-page-as-redesigned-tones-and-zones.md)), Colour Balance ([0138](0138-colour-balances-page-as-redesigned-master-colour-grading-and-zones.md)), AgX ([0141](0141-agxs-page-as-redesigned-tones-and-colours.md)) and Sigmoid's method ([0146](0146-sigmoids-page-tones-and-colours.md)) | Tones, below |
| On an unedited photo | As darktable's module runs | Not run: the tool is switched, off on a new photo ([0032](0032-tools-off-until-first-touched.md), [0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)) |
| Tested | Against darktable, as every port | Without darktable: its operation against its own CPU reference, by its tool's invariants table, by the gradient check and, once it ships, by Apertrust's baselines ([testing.md](../testing.md#operations-of-apertrusts-own)) |
| The migration's end | Counts, as its darktable module | Counts neither way: it neither waits for the end nor delays it |

- **So nothing darktable is compared with changes:** the default pipeline, every golden case, Phase 1's exit test and the import of darktable's edits ([0051](0051-importing-darktables-edits.md)) stay as they are.
- **Every other rule of tools holds:** one owning tool per parameter, no control setting several parameters, a tool off untouched, operations never in the interface.
- **A simpler tool beside a deeper darktable one:** a tool over an operation of Apertrust's own may cover a task a darktable tool covers in more depth. The simple tool serves the common case and the darktable tool sits one level down. Neither drives the other's parameters.

### Tones

**A switched processing tool over an operation of Apertrust's own, id `tones`, shown as "Tones", version 1,** off on a new photo, over one operation, `tones`, in `crates/op/tones` (`apertrust-op-tones`). Built for 0.1; the page is [tools/tones.md](../tools/tones.md).

**Its page:** one untitled tab, no groups, four sliders in this order.

| Row | Control | Range and track | Step, decimals | Default |
| --- | --- | --- | --- | --- |
| Highlights | `highlights` | −2 to +2 EV | 0.01 EV, 2 | 0 |
| Shadows | `shadows` | −3 to +3 EV | 0.01 EV, 2 | 0 |
| Whites | `whites` | −2 to +2 EV | 0.01 EV, 2 | 0 |
| Blacks | `blacks` | −2 to +2 EV | 0.01 EV, 2 | 0 |

- **Shadows reaches ±3 EV,** the others ±2: the tuning spike found the maintainer's reference edits lifting the deepest shadows by up to 2.9 EV, and more range would buy little under the bound below.
- **In EV,** as Exposure and the Tone Equalizer are: each value is the shift in stops at the tones its slider is named for, so "+1 EV" means the same on every photo.
- **Each control binds the parameter of its name,** unchanged; the tool owns all four, and none is fixed.
- **Switched:** any write of a control turns it on, with the values it kept and its defaults for the rest. Resetting one control leaves it on. The header's ↺ turns it off and clears its values. Its rocker turns it off keeping them.
- **No presets or actions** in version 1. Its auto adjust is decision [0147](0147-tones-auto-adjust-all-four-sliders-from-the-photos-range.md)'s.

**The operation, at working space 44.5:** after RGB levels (43) and before the tone mappers, sigmoid (45.3) and AgX (45.5), between darktable's basecurve (44) and filmic (45), both left out. It is scene-referred, so all four sliders act on what the tone mapper receives, and its luminance Y is the working space's own, linear Rec2020's. An operation of Apertrust's own takes a number between the darktable operations around its place ([0022](0022-pipeline-order-and-the-default-pipeline.md)).

**One gain a pixel.** The four sliders give four shifts in stops at the pixel; their sum s gives one gain, 2^s, applied to R, G and B alike. The chromaticity stays exactly where it was, and black stays black.

- **Only the Y that feeds the guide and the weights is sanitised,** floored at a small positive value before its logarithm. The gain multiplies the input's RGB as it is, negative channels included.
- **Where every shift is 0 the gain is exactly 1,** since WGSL's `exp2` does not promise 1 at 0, so the tool on at 0 renders the photo byte for byte; its derivative is still ln 2 · 2^s.

**The guide,** what Highlights and Shadows read:

- the input's linear Y, box-averaged into a grid of fixed size on its long edge, 1,024 cells as the tuning spike set it ([tools/tones.md](../tools/tones.md#version-1s-response));
- smoothed on that linear Y by the tone equalizer's EIGF filter, which moves to `apertrust-color` as a helper two operations share ([0065](0065-names-and-crates.md)), in a move commit of its own;
- then taken to log₂.
- **Linear, not log, inside the filter:** the EIGF normalises its variance by the average times the value. So it is invariant to a gain on linear data, where Exposure acts, and not to the shift that gain makes in log₂ Y. Its floor on that product is 1e-6, reached where Y is about 1e-3, some 7.5 EV under middle grey. That is the one place the invariance ends.
- The grid's size is fixed, not the pipe's, so the view at Fit and the export read nearly the same guide.

**The anchors:** the guide's median, its top, a high percentile, and its floor, a low percentile, each found exactly among the grid's cells by radix select, as haze removal's quantiles are, in whole-image passes into scratch with no readback ([0015](0015-whole-image-passes.md)). Read from the smoothed coarse guide, a small highlight barely moves them.

- **Exact under a gain:** a gain keeps the cells' order, so each anchor is the same cell, its log₂ moved by the gain's stops up to fp32 rounding; no bin edge moves a percentile.
- **Every weight sits relative to the anchors,** so the operation commutes with a gain, tones(k·x) = k·tones(x) up to fp32 rounding, above the filter's floor. Moving Exposure never changes which tones a slider acts on, and the sliders need no setup.

**The four shifts:**

- **Each shift is the slider's stops times a weight,** a smooth ramp from 0 to 1 over stops of tone. Every weight reads the guide or the pixel as it came in, and the four shifts add.
- **Shadows and Highlights** are region shifts, their weights read on the guide at the pixel's place. Shadows is full well below the median and fades to 0 a little above it, 1.5 EV in version 1, so its full move also lifts the median; Highlights is 0 at the median and rises to full above it.
- **Shadows falls short of the reference edits' mid-shadow lift, and version 1 keeps it so.** At +3 it lifts the median by 0.55 EV, where the reference edits lift it by 1 to 3 EV. Under the bound, a materially stronger Shadows needs wider Highlights and Whites: at 10 EV wide each, Shadows' mean error falls from 0.83 to 0.62 EV, but Highlights −2 shifts a top 5 EV above the median by −1.0 EV, where it shifts it by −1.67 now. Highlights and Whites fit the reference edits within 0.05 EV, so they keep their reach. A stronger mid-shadow lift is the Tone Equalizer's, one level down.
- **Inside a region** the shift is one gain, so its texture keeps its contrast; across an edge the shift changes over the guide's soft gradient, never as a rim.
- **Whites and Blacks** are per-pixel shifts on the pixel's own log₂ Y. Whites moves the photo's brightest tones. Its weight is 0 until at least 0.5 EV above the median. It is full from the top, or from further up where the top lies near the median, 7.5 EV above it in version 1 (below; version 1's in [tools/tones.md](../tools/tones.md#version-1s-response)). Tones above that point shift by the full amount, and those between the top and it by part of it. Blacks does the same downwards from the floor: up opens the deepest tones by a gain, with no veil; down deepens them toward the tone mapper's toe.
- **Never reversing.** Since the shifts add, a tone's slope out against in is 1 plus each slider's stops times its weight's slope, so ramps that overlap are bounded together, all of them wherever they overlap. Above the median Highlights, Whites and the end of Shadows overlap; below it Shadows and Blacks. **The bound,** at every log₂ Y value x, with R each slider's largest shift, the end of its range, summed over every ramp live at x:
  - R_H × |w_H′(x)| + R_S × |w_S′(x)| + R_W × |w_W′(x)| < 1 above the median;
  - R_S × |w_S′(x)| + R_B × |w_B′(x)| < 1 below it.

  The bound holds the curve each pixel follows at its guide value: pixels under the same guide never swap order. Highlights and Shadows read the guide, not the pixel, so two pixels under different guides, either side of an edge, follow different curves. A dark pixel in a bright region may end brighter than a brighter pixel in a dark one, as in any local tone adjustment. The edge-aware guide keeps that to edges, and the no-rim row bounds the overshoot there.
- **The widths follow from the bound.** A single ramp, whatever its shape, rises by 1 with its slope under 1 / R, so it is more than R EV wide. The bare minimum is 2 EV for a slider of ±2. Ramps may each be steep where the others are flat, so they may be narrower wherever their steep parts do not coincide. Ramps sharing the bound trade widths, a steeper Shadows asking for wider Highlights and Whites. Where the top lies closer to the median than Whites' ramp needs, the ramp runs past the top, and Blacks' past the floor likewise.
- **The spike set the ramps' shapes, positions and widths within the bound** ([tools/tones.md](../tools/tones.md#version-1s-response)), and a CPU test, `every_layout_of_the_anchors_keeps_the_bound`, holds every layout to it pointwise, sampled finely over the guide's range.
- **The tone mapper's business:** Whites and Blacks move the photo's own top and floor in scene stops; where they land on screen is still the tone mapper's (AgX's White point and Black point, sigmoid's targets). Whites up pushes the top past the tone mapper's white, and Whites down pulls clipped highlights back inside it. Tones never reads or writes another tool's controls, so it works the same under every tone mapper.

**Four passes:** the grid, the EIGF filter and the statistic, whole-image passes into scratch, then the main pass per pixel, which takes log₂ of the guide.

- **A drag reruns the main pass alone:** none of the four sliders is in the guide's or the statistic's uniforms, so their results stay cached. The main pass takes about 1.4 ms at a 2,400 × 1,600 viewport on the Apple M4, as any per-pixel pass does there, before fusion.
- **A change upstream,** Exposure or White Balance, reruns the guide on its fixed grid. At the fitted viewport, whose size is the window's, that cost does not grow with the photo's size; an export's box average still reads every pixel. On the M4 its passes take about 1 ms at a grid of 1,024; the Radeon 780M and lavapipe are still to measure.

**Derivatives:** the kernel exports `tones_backward` and `tones_forward_diff`. The guide and the anchors are held constant (`no_diff`), as the tone equalizer's mask is; derivatives flow to the four sliders and the input's RGB, and the gradient check runs as for every operation.

**Tuning and versions:**

- **A spike first,** before any of the build. It runs on about eight reference raws (backlit, a portrait, snow, night, foliage, a sunset, high-key, flat overcast), against the maintainer's reference edits of them. It sets the grid's size, the ramps' shapes, positions and widths within the bound, and the anchors' percentiles, and it times the guide.
- **Fixed as version 1 once 0.1 ships.** Its response, L5's values, is pinned then, the baseline for its maths.
- **A later retune is a new tool version.** The operation keeps each released response, chosen by a parameter its tool binds from the version an edit was made with. So an edit made with version 1 renders with version 1's maths for good. Version 1 has one response and no such parameter. The parameter comes with the first retune.

**Its place:** the Adjust tab, after Dynamic Range in the one order the built-in workspaces share. Essentials shows it and hides the Tone Equalizer; Complete, for darktable users, shows the Tone Equalizer and hides Tones, which sits in no tab there. Built, the workspaces' data files changed with the build ([0038](0038-the-side-panels-tabs-by-editing-stage.md), [0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md)). Tones is the simple tool, and the Tone Equalizer the depth one level down.

**Tests,** with row letter L ([tools/tones.md](../tools/tones.md#invariants)):
- the kernel against its Rust CPU reference;
- a switched tool's rows, off and on at 0 byte-identical;
- each slider's response pinned on the ramp and the step chart;
- monotonic at all 16 corners of the four sliders;
- Exposure commuting with the operation up to fp32;
- chromaticity held;
- on a step edge, a gain changing monotonically across it, its overshoot bounded;
- texture kept inside a region the slider moves fully;
- the view at Fit against the export scaled to it, within a ΔE2000 bound.

**What waits:** presets; layers (Phase 4). Corpus baselines wait for testing.md's question on where the baselines after the migration are kept.

## Options considered

- **Only the darktable modules in the first pass, Tones named as one more exception:** every later tool of Apertrust's own design would change decision 2 again. A rule with its two kinds and their conditions serves each of them.
- **Tones over the Tone Equalizer and RGB levels:** Highlights and Shadows driving the tone equalizer's bands, Whites and Blacks RGB levels' white and black. No new kernel is needed, and the processing is already matched to darktable. But the tone equalizer's eighteen parameters and RGB levels' have their owners ([0004](0004-tools-for-people-operations-for-algorithms.md)). So it needs a second owner, a second instance outside layers ([0034](0034-layers-masked-tool-instances-in-a-fixed-order.md)), or Tones and the Tone Equalizer as alternatives, one per edit. Shadows would write several bands, one control setting several parameters. The bands sit at fixed mask EV, so what counts as a highlight moves with Exposure, short of the mask compensations' setup. RGB levels' white is a linear scale, per channel or by a norm, which shifts colour. The work also splits across camera RGB 24 and working 43.
- **Presets and actions on the Tone Equalizer's page,** such as compress shadows and highlights or fill light. They fit every rule and change no processing, but they are not four sliders. darktable's own presets come with the presets' phase 2 regardless.
- **Waiting for the migration's end:** the same design, missing 0.1.
- **Fixed wide ramps,** each wide enough that the sum of the ramps' steepest slopes keeps the bound wherever they lie: too soft, Shadows reaching its full effect only far below the median.
- **Shadows fading to 0 at the median,** where Highlights starts, so the two never overlap. The maintainer's reference edits lift the median itself by 1 to 3 EV with their Shadows. Such a ramp cannot follow that at any range, and its mean error against them was about half again as large.
- **Region shifts applied in turn,** Highlights reading the guide as Shadows has shifted it: the slopes would compose rather than add, and the bound that keeps tones in order would depend on the sliders' values.
- **Fixed placement,** each slider's weights at fixed stops around middle grey: what counts as a highlight moves with Exposure, and Highlights reaches too little on a low-contrast photo. Adapted to each photo's median, top and floor, the sliders need no setup.
- **Anchors from the full-resolution image:** a small specular would move the top, and with it what Whites and Highlights reach.
- **Whites and Blacks bound to the tone mapper's white and black:** those are AgX's, sigmoid's and filmic rgb's controls, different in each and owned already.
- **A gain per channel:** it shifts hue where one gain keeps the chromaticity.
- **The EIGF on log₂ Y:** its normalisation by the average times the value makes it invariant to a gain in linear data, not to a shift in log. It degenerates near log₂ Y = 0, so Exposure would change what the sliders act on.
- **Anchors from a histogram's bins:** a gain that is not a whole number of bins moves a percentile within its bin; selecting the cells exactly keeps every anchor's cell under any gain.
- **At the tone equalizer's place, camera RGB 24:** luminance there is the camera's, not the working space's, and colour balance rgb, rgb curve and rgb levels would act after it on what the tone mapper receives.
- **Reading the guide at the pipe's scale:** the view at Fit and the export would place regions differently; a fixed grid keeps them alike, and its cost flat at the fitted viewport.

## Consequences

- **Decision 2** allows tools of Apertrust's own design in the first pass, of the two kinds, the migration's end counting darktable's modules alone; **29 and 88** read Exposure as a darktable tool with a page of Apertrust's own; **22** gives an operation of Apertrust's own a number between darktable's; **38 and 96** list Tones in the Complete and Essentials workspaces.
- **The docs:** [principles.md](../principles.md), principles 5 and 6 and the first pass; [testing.md](../testing.md#operations-of-apertrusts-own), how an operation of Apertrust's own is tested; [tools/README.md](../tools/README.md), the rules, the Adjust tab, Essentials, the owners and row letter L; [tools/tones.md](../tools/tones.md), the tool's page and invariants; [gui.md](../gui.md), the workspaces' lists; [engine.md](../engine.md#order), the order's rule; [crates.md](../crates.md), `apertrust-op-tones`; [roadmap.md](../roadmap.md#tones), steps 131.1 to 131.6; the rules on tools and on darktable as the reference, [standards/tools.md](../../standards/tools.md) and [standards/darktable.md](../../standards/darktable.md).
- **The code:** built, the EIGF filter moved to `apertrust-color`, the radix select shared there with haze removal, and `apertrust-op-tones`, its manifest at working 44.5 and its row in `crates/operations/order.md`; `crates/tools/src/processing/tones.rs` with its words in the four languages; the workspaces' data files; and its invariants' tests, `crates/tools/tests/tones.rs`.
- **Unchanged:** the default pipeline, every golden case, Phase 1's exit test and the import of darktable's edits.
- **The agent kit's skills** that say every first-pass tool is a darktable module (`new-plugin`, `tool-bindings`, `port-module`) follow in a pull request to the kit.
