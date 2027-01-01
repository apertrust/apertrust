# Tones

## In short

### What the tool is

Tones is the tool `tones`, version 1, over `tones`, an operation of Apertrust's own in `crates/op/tones` (decision 131; [Status](#status)). It is not a darktable module. The person gets four sliders, Highlights, Shadows, Whites and Blacks, usable without setup and the same on every photo. The Tone Equalizer stays for the depth one level down.

- **What it is for:** its header's tooltip (`tool-tones-description`) says: "Brightens or darkens the photo's highlights, shadows, whites and blacks, each placed by the photo's own range. Reach for it after Exposure."
- **Where it runs:** at working space 44.5, after RGB levels and before the tone mapper, scene-referred, so every slider acts on what the tone mapper receives. An unedited photo does not run it: it is planned while the tool is on.
- **Where it is shown:** in the Adjust tab, after Dynamic Range, in the one order the built-in workspaces share. Essentials shows it and hides the Tone Equalizer; Complete hides it and shows the Tone Equalizer ([README.md](README.md#adjust)).
- **Switched** (decision 32): it is off on a new photo and renders nothing. Any write of a control turns it on, whatever the value. `Enable` turns it off and keeps its values. The tool's reset turns it off and clears them. Resetting one control leaves it on.

### The four sliders

The tool has one untitled tab with no groups. Each control binds the `tones` parameter of its name, unchanged, and the tool owns all four ([Controls](#controls)).

| Control id | Label | Range | Step | Default | Parameter owned |
| --- | --- | --- | --- | --- | --- |
| `highlights` | Highlights | −2 to +2 EV | 0.01 EV | 0 | `highlights` |
| `shadows` | Shadows | −3 to +3 EV | 0.01 EV | 0 | `shadows` |
| `whites` | Whites | −2 to +2 EV | 0.01 EV | 0 | `whites` |
| `blacks` | Blacks | −2 to +2 EV | 0.01 EV | 0 | `blacks` |

- **The unit** is Apertrust's own: the shift in stops at the tones the slider is named for, so "+1 EV" means the same on every photo. The track spans the range, with no soft range.
- **Presets:** none in version 1.
- **Main controls:** none. The tool is always shown whole ([Main controls](#main-controls)).
- **From a script:** `SetControl { tool: "tones", control: "shadows", value: 0.5, done: true }` and `apertrust-cli edit --set tones.shadows=0.5` both give half a stop more in the photo's shadows.

### Rules a change keeps

- **Off is a no-op.** With the tool off, the plan has no `tones` instance and the frame is as with no edit, whatever values the tool holds (L0).
- **On at 0 is exact.** With every slider at 0, the operation's gain is exactly 1 and the frame is byte for byte as without it (L1).
- **One owner per parameter.** All four of the operation's parameters belong to this tool, and none is fixed.
- **One gain a pixel.** The gain is 2 raised to the sum of the four shifts in stops, on R, G and B alike. Chromaticity stays exactly where it was, and black stays black (L8).
- **The sliders are placed by the photo's own range:** its median, top and floor, read from the smoothed coarse guide. Above the guide filter's floor, some 7.5 EV under middle grey, moving Exposure never changes which tones a slider acts on, so the operation commutes with Exposure's gain (L7).
- **The four shifts never reverse the order of tones** under one guide value, at any corner of the four sliders (L6, [monotonic](#how-it-works)).
- **Version 1's response is pinned** once 0.1 ships (L5). A later retune is a new tool version, and an edit made with version 1 keeps version 1's maths.
- **No darktable match:** the operation is Apertrust's own, so L5 pins its response instead of a golden against darktable.

### How the operation works

- **Highlights and Shadows** read a region of the guide, not the pixel, so texture keeps its contrast and an edge shows no rim (L9, L10).
- **Whites and Blacks** act per pixel on its own log₂ Y, Whites moving the photo's top and Blacks its floor.
- **The guide** is the input's linear Y, box-averaged into a fixed grid of 1,024 cells on the long edge and smoothed by the tone equalizer's EIGF filter.
- **A drag** of any slider reruns only the per-pixel pass. A change upstream reruns the guide.
- **An export in tiles** builds the grid in a first round, then the tiles again through the gain. The tiled grid is the untiled one bit for bit (decision 15).
- **The constants** of the ramps, the grid and the anchors are in [Version 1's response](#version-1s-response).

### Built and planned

- **Built** for 0.1: the operation `tones` (`apertrust-op-tones`), the tool and its four sliders, and the invariants L0 to L11 with their [Results](#results). The steps are [roadmap.md](../roadmap.md#tones)'s 131.1 to 131.6.
- **Planned:**
  - Auto adjust, which writes all four sliders from the photo's range (decision 147; [Auto adjust](#auto-adjust)), with its rows L12 and L13.
  - Presets.
  - Layers (Phase 4) ([What waits](#what-waits)).
- **Open:** the tolerances marked proposed in [Invariants](#invariants) are to review. Corpus baselines wait for testing.md's question on where the baselines are kept.

### Where the code and tests are

- `crates/tools/src/processing/tones.rs`: the tool, its controls and rows.
- `crates/tools/tests/tones.rs`: the invariant rows L0 to L11, one test each (for example `l1_on_at_0_is_byte_identical`, `l5_each_slider_s_response_is_version_1_s`).
- `crates/op/tones`: the operation. Its own tests, `crates/op/tones/src/tests.rs`, hold the bound (`every_layout_of_the_anchors_keeps_the_bound`).
- `crates/golden/tests/tones.rs`: the kernel against its Rust CPU reference on synthetic scenes ([Invariants](#invariants)).

### Checking a change

- `cargo test -p apertrust-tools --test tones` runs the rows. The synthetic rows and L4 and L6 run on CI's software GPUs too.
- **The corpus rows** run with `APERTRUST_RAW_CORPUS` naming the raw corpus, and the chart's with `APERTRUST_TEST_IMAGES`. Both are `#[ignore]`d without them: add `-- --ignored`.
- **A change to the response** changes version 1's maths, so it is a new tool version, never an edit of L5's values ([Version 1's response](#version-1s-response)).
- **Every new string** is in British English, the source, then American English, Ukrainian and Polish, in the same change ([In the panel](#in-the-panel)).

## Details

### Status

Tool `tones`, version 1. It is switched (decision 131). Its auto adjust writes all four sliders from the photo's range, planned ([Auto adjust](#auto-adjust); decision 147).

Its header's tooltip says what it is for (`tool-tones-description`, [gui.md](../gui.md#the-headers-tooltip)): "Brightens or darkens the photo's highlights, shadows, whites and blacks, each placed by the photo's own range. Reach for it after Exposure."

It is a tool over an operation of Apertrust's own in the first pass, not a darktable module (decision 131): Highlights, Shadows, Whites and Blacks, four sliders a person uses without setup, the same on every photo. The Tone Equalizer stays for the depth one level down.

It drives one operation of Apertrust's own, `tones`, in `crates/op/tones`, at working space 44.5: after RGB levels and before the tone mapper, scene-referred, so every slider acts on what the tone mapper receives. An unedited photo does not run it: it is planned while the tool is on. The tool owns the operation's four parameters; none is fixed.

**Status:** built for 0.1, its operation `tones` (`apertrust-op-tones`), the tool in `crates/tools/src/processing/tones.rs` and its rows, tests in `crates/tools/tests/tones.rs`, [Results](#results) giving what they measured; the steps are [roadmap.md](../roadmap.md#tones)'s 131.1 to 131.6. Its tab is Adjust, after Dynamic Range in the one order the built-in workspaces share: Essentials shows it and hides the Tone Equalizer, Complete hides it and shows the Tone Equalizer ([README.md](README.md#adjust)).

**Switched** (decision 32; [README.md](README.md), rule 4). Tones is off on a new photo and renders nothing. Any write of a control turns it on, whatever the value. It keeps the values it has and uses its defaults for the others. It stays on until one of two things happens:

- `Enable` turns it off, keeping its values.
- Its reset turns it off and clears them.

Resetting one control leaves it on. On with every slider at 0, it renders the photo byte for byte as it was (L1).

### Controls

One untitled tab, no groups, the four sliders in this order. Each control binds the `tones` parameter of its name, unchanged.

| Row | Control | Range and track | Step | Decimals | Default | Tooltip |
| --- | --- | --- | --- | --- | --- | --- |
| Highlights | `highlights` | −2 to +2 EV | 0.01 EV | 2 | 0 | Brightens or darkens the bright areas, keeping their texture |
| Shadows | `shadows` | −3 to +3 EV | 0.01 EV | 2 | 0 | Opens or deepens the dark areas, keeping their texture |
| Whites | `whites` | −2 to +2 EV | 0.01 EV | 2 | 0 | Pushes the photo's brightest tones towards clipping (+) or pulls them back (−) |
| Blacks | `blacks` | −2 to +2 EV | 0.01 EV | 2 | 0 | Opens the photo's deepest tones (+) or deepens them (−) |

- **The unit** is Apertrust's own: the shift in stops at the tones the slider is named for, so "+1 EV" means the same on every photo, as Exposure's and the Tone Equalizer's EV do. The track spans the range; there is no soft range.
- **Shadows reaches ±3 EV,** the others ±2: the tuning spike found the maintainer's reference edits lifting the deepest shadows by up to 2.9 EV, and more range would buy little under the bound ([Version 1's response](#version-1s-response)).
- **Each slider is placed by the photo's own range,** its median, top and floor, read from the smoothed coarse guide. So moving Exposure never changes which tones a slider acts on, above the guide filter's floor some 7.5 EV under middle grey.
- **Reset:** a double-click or Delete on a row resets that control, the tool staying on; the header's ↺ turns the tool off and clears its values; the rocker keeps them while the tool is off.
- **Presets:** none in version 1.

A script sends `SetControl { tool: "tones", control: "shadows", value: 0.5, done: true }`, and `apertrust-cli edit --set tones.shadows=0.5` does the same: half a stop more in the photo's shadows.

### How it works

The operation's design is decision 131's; in short:

- **One gain a pixel,** 2 raised to the sum of the four shifts in stops, on R, G and B alike: the chromaticity stays exactly where it was and black stays black. Where every shift is 0 the gain is exactly 1.
- **Highlights and Shadows** read a region, not the pixel: a guide of the input's linear Y, box-averaged into a fixed grid, smoothed by the tone equalizer's EIGF filter on that linear Y, then taken to log₂. Inside a region the shift is one gain, so texture keeps its contrast; across an edge it changes over the guide's soft gradient, never as a rim. Shadows fades to 0 a little above the median, so its full move lifts the median too; Highlights starts at the median.
- **Whites and Blacks** act per pixel on its own log₂ Y: Whites moves the photo's top, by its full stops unless the top lies near the median, its ramp starting at least 0.5 EV above the median; Blacks its floor, its ramp starting at least 0.5 EV below it.
- **The four shifts add,** each weight reading the guide or the pixel as it came in.
- **The anchors,** the guide's median, top and floor, each found exactly among the grid's cells, place every weight, so the operation commutes with Exposure's gain. Where Whites and Blacks land on screen stays the tone mapper's.
- **Monotonic:** at every tone, the sum over every ramp live there of each slider's largest shift times its ramp's slope stays under one.
  - The ramps live above the median are Highlights, Whites and the end of Shadows; those below it are Shadows and Blacks.
  - A single ramp is so wider than its slider's largest shift, and ramps may be narrower where their steep parts do not coincide.
  - So no corner of the four sliders reverses the order of tones under one guide value.
  - Pixels under different guides, either side of an edge, follow different curves and may swap order, as in any local tone adjustment. The edge-aware guide keeps that to edges, and L9 bounds the overshoot and the transition's width there.
- **A drag** of any slider reruns only the per-pixel pass; a change upstream reruns the guide on its fixed grid.
- **An export in tiles** builds the grid in a first round of them (decision 15):
  - Each cell is computed whole by the tile holding its first pixel.
  - The tiles reach past their right and bottom edges by the widest cell, eleven pixels at 61 MP.
  - Then the EIGF and the anchors run once, and the tiles run again through the gain.
  - The tiled grid is the untiled one bit for bit. Only the raw stage runs whole before the tiles, so a 61 MP export binding 128 MiB at once, as on lavapipe, renders in 20 tiles a round.

The tuning spike (131.1) set the grid's size, the ramps' shapes, positions and widths within that bound, and the anchors' percentiles against the maintainer's reference edits of eight reference raws: [Version 1's response](#version-1s-response) gives them. Once 0.1 ships, that response is version 1's, pinned by L5; a later retune is a new tool version, and an edit made with version 1 keeps version 1's maths.

### Version 1's response

The tuning spike set these constants against the maintainer's reference edits of eight raws (backlit, a portrait, snow, night, foliage, a sunset, high-key, flat overcast). It compared each slider's half and full move, and Whites' and Blacks' half moves, band by band on display log₂ Y.

**The guide:**

- **Grid:** 1,024 cells on the long edge. 512 fits the reference edits as well; 2,048 costs twice the guide's time for nothing.
- **EIGF:** σ of 32 cells, about 3 % of the long edge, with feathering 1 and one iteration. Its statistics are taken on the grid downsampled by 4.
- **Sampling:** bilinear, at the pixel's place. Bicubic overshoots at hard edges by several stops of shift.
- **The floor on Y:** 2⁻¹⁶. No pixel of the eight raws comes within 3.5 EV of it.
- **The limit on Y:** 10⁶, the most of Y the guide and the weights see, so the grid's sums and log₂ stay finite; real scenes stay far inside it. The gain still multiplies the pixel as it is.

**The anchors:** the floor is the cells' 0.5th percentile, the top their 99.5th, and the gap between the median and Whites' and Blacks' ramps is 0.5 EV.

**The ramps:** one shape for all four, linear with eased ends. Its first and last tenth of the width are quadratic, so the weight and its slope are continuous, and its steepest slope is 1.11 / width. Over log₂ Y, with the floor f, the median m and the top t:

| Slider | Reads | 0 at | Full at | Width | Range |
| --- | --- | --- | --- | --- | --- |
| Highlights | the guide | m | m + 6.25 | 6.25 EV | ±2 EV |
| Shadows | the guide | m + 1.5 | m − 5.5 | 7 EV | ±3 EV |
| Whites | the pixel | the top's end − 7 | the top's end, max(t, m + 7.5) | 7 EV | ±2 EV |
| Blacks | the pixel | the floor's start + 4.75 | the floor's start, min(f, m − 5.25) | 4.75 EV | ±2 EV |

- **Shadows reaches past the median,** to 0 at m + 1.5, so its full move lifts the median as the reference edits do. Ending it at the median would leave the reference edits out of reach at any range.
- **The widths share the bound:** Shadows' end above the median overlaps Highlights and Whites, so a steeper Shadows would ask for wider Highlights and Whites. A Highlights much wider than 6.25 EV, or a Whites than 7, no longer reaches the reference edits' full move at a photo's top within ±2. The spike chose the widths that fit the reference edits best with each slider's value held within its range.

- **The bound,** with each slider's largest shift, summed over every ramp live at each tone: 0.968 above the median and 0.944 below it. The operation's CPU test, `every_layout_of_the_anchors_keeps_the_bound` in `crates/op/tones/src/tests.rs`, holds every layout of the anchors, 0.5 to 12 EV from the median in 1/64 EV steps, to it at 1/1,024 EV.
- **Against the reference edits,** in display EV per tone band:
  - Each slider's value is held within its range. Highlights' mean error is 0.041 EV, Whites' 0.022, Shadows' 0.83 and Blacks' 0.78.
  - **Highlights:** the reference's full move fits about −2.1 to −2.9 EV at full weight. Highlights at −2 shifts a top 5 EV above the median by −1.67 EV.
  - **Whites:** at ±2 it shifts such a top by ±1.3 EV.
  - **Shadows:** the reference's full move lifts the median by 1 to 3 EV and the photo's floor by 2.5 to 2.9 EV. Shadows at +3 lifts the median by 0.55 EV and the floor, 2.3 to 3.5 EV under the median on these raws, by 1.6 to 2.2 EV. A steeper Shadows would need more of the bound than Highlights and Whites leave it. Version 1 keeps this shortfall: with Highlights and Whites 10 EV wide, Shadows' mean error falls to 0.62 EV, but Highlights −2 shifts a top 5 EV above the median by −1.0 EV, against −1.67, a worse trade than the lift it buys. A stronger mid-shadow lift is the Tone Equalizer's.
  - **Blacks:** the reference reaches up toward the median too. Its half move shifts the floor by −1.3 EV down and +1.3 to +1.7 EV up; Blacks at −2 shifts it by −0.7 to −1.3 EV.
- **Across edges,** at Highlights −2 with Shadows +3, 0.4 % of pixel pairs a stop or more apart going in swap order, 0.02 % of those two stops apart.

**Timings on the Apple M4,** at grid 1,024, the median of three runs:

| Viewport | A slider's drag, per frame | Its main pass | An Exposure drag with Tones on, per frame | Without Tones |
| --- | --- | --- | --- | --- |
| 1,067 × 1,600 | 3.4 ms | 0.65 ms | 6.5 ms | 5.0 ms |
| 2,400 × 1,600 | 7.6 ms | 1.4 ms | 11.7 ms | 7.7 ms |

- **A slider's drag** reruns the main pass, which costs what any per-pixel pass costs at that size, then the tone mapper and the output profile.
- **The guide's passes** take about 1 ms on the GPU. The radix select's counting is the largest part at grid 2,048.
- **The Radeon 780M and lavapipe** are still to measure.

### Main controls

None: the tool is always shown whole, Main controls first or not (decision 152; [README](README.md#the-rules), rule 16).

### Invariants

A switched tool's rows (decision 32; [README.md](README.md), Rows every table has), with no darktable match. The operation is Apertrust's own, so L5 pins its response instead. The operation's own tests hold the kernel to its Rust CPU reference and its derivatives to the gradient check ([testing.md](../testing.md#operations-of-apertrusts-own)). Every control's unit is Apertrust's, the EV shift at the tones it is named for.

**The operation's own tests** hold the kernel to its Rust CPU reference, every pixel within a proposed 1e-4 relative on each channel, of 1e-6 at least. They run on synthetic scenes at three sizes: the sweep, the step chart, both edges, the textured patches and the 90D (`crates/golden/tests/tones.rs`). They hold its derivatives to the gradient check ([testing.md](../testing.md#operations-of-apertrusts-own)).

- **The radix select's anchors** match the reference's sort bit for bit.
- **The guide** is held to 1e-4 relative plus 2 × f32's epsilon times the brightest cell of its row and its column. The EIGF's recursive Gaussian carries the rounding of a line's brightest cells along it in absolute terms, a larger share of a cell many stops darker.

Two synthetic images join README's ([Test images](README.md#test-images)), built with the step chart in `golden::synthetic`, each region at least four times the guide's EIGF σ, 32 of its 1,024 cells, across:

- **The edge** (`edge`): a flat dark area beside a flat bright one, 0.18 × 2⁻⁴ and 0.18 × 2⁴, 8 EV apart. It comes in two versions, 40 % dark and 60 % bright, and 60 % dark and 40 % bright. The median lies on the larger area, and the other is in Highlights' or Shadows' full reach.
- **The textured patches** (`textured_patches`): a flat grey of 0.5 over 90 % of the frame, which holds the median. It has two square patches of noise uniform in log₂ Y over ±3 EV, a spread of √3 EV, each 5 %. One is 8 EV above the grey and one 8 EV below, in Highlights' and Shadows' full reach, the noise from a fixed seed. The bright patch's noise straddles the place Highlights' weight becomes full, so a Highlights that read the pixel rather than the guide would change its spread.

L5, L9 and L10 plan `tones` alone over their synthetic images, so it reads each as built; the other synthetic rows plan the operations from Exposure on.

Tolerances marked proposed are open until the maintainer settles them with the tests.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| L0 | None: the tool off, untouched or with every control kept, or turned off holding values | | The plan's instances and cache keys; the frame, on one pipeline that `tones` joins and leaves on the way | Instances, keys and frames as with no edit | Exact | Ramp, sweep, the small raw through the export and the viewport; every corpus raw |
| L1 | The first step | The tool on at its defaults, every slider 0: a control written at 0 | The plan; the frame | `tones` planned; the frame byte-identical to no edit, the gain exactly 1 | Exact | Ramp, sweep, the small raw through the export and the viewport; every corpus raw |
| L2 | Each control, moved and reset | Each slider at −1 and +1 EV alone; Highlights −1.5 with Shadows +1.5; Whites −1 with Blacks +0.5; each reset control by control (`ResetControl`) and by the header's reset (`ResetTool`) | The plan; the frame | Each move changes the frame; reset control by control, the tool stays on and renders as L1's; the tool's reset turns it off and renders as no edit, `tones` leaving the plan | Exact | Ramp; the small raw through the viewport; 90D through the viewport and the export |
| L3 | Two controls, in either order | Highlights −1 and Shadows +1; Whites +0.5 and Blacks −0.5 | Frame | The same whichever was set first | Exact | Sweep; 90D through the viewport and the export |
| L4 | On at its defaults | Every control's default made explicit; the tool on at its defaults, and off | The parameters bound (`check::switched_defaults`); the plan | Its defaults bind the operation's own exactly, every parameter 0; on, `tones` is planned with no parameter set; off, it is not planned | Exact | The CPU, a colour raw's context and an image that is not a raw |
| L5 | Each slider's response | Each slider alone at −2, −1, −0.5, +0.5, +1 and +2 EV, Shadows' ends at its range's, ±3 | Scene, in EV: the shift of each of the ramp's greys one per EV from 2⁻¹⁶ to 2⁴, and each step-chart patch's mean over its central quarter, against the anchors | The response the Rust CPU reference gives with [Version 1's response](#version-1s-response)'s constants, its values written into L5's test, one table per slider of its shift at +1 EV (`RESPONSES`), pinned once 0.1 ships | Proposed: 0.005 EV | Ramp, step chart |
| L6 | All four, monotonic | The 16 corners of the four sliders at their ranges' ends | Scene, log₂ Y out against in over input tones swept at 1/1,024 EV across the guide's range, the anchors held fixed: under each guide value, one per EV across the range, and along the curve a flat region follows, its guide its own tone | Never decreasing: no two input tones swap order | Exact | The CPU reference, its guide and anchors the ramp's and the step chart's |
| L7 | Exposure commutes | Exposure moved by −2, −1, +1 and +2 EV, with L6's corners | Scene, against L6's at Exposure unchanged, scaled by Exposure's factor for the move, (w₀ − b) / (w − b) as [exposure.md](exposure.md) gives it, a little closer to 1 than 2^v over a colour raw's black of −2⁻¹² | tones(k·x) = k·tones(x): the same tones moved, by the same shifts | Up to fp32 rounding, proposed 1e-5 relative to the pixel's largest channel, above the filter's floor: pixels whose Y is at least 4e-3 at both exposures, 2 EV over it | Ramp, step chart; 90D through the export, Colour Calibration off, as it is not scale-invariant on the 90D's saturated colours |
| L8 | Chromaticity held | Each slider alone at its range's ends, and L6's corners | Chromaticity, the channel ratios | Unchanged at every pixel | Up to fp32 rounding, proposed 1e-6 relative | Sweep; the chart |
| L9 | No rim | Highlights −2 with Shadows +2, and each alone | Scene's gain along each row of the image, a line across the edge | Changes monotonically from one side's gain to the other's, overshooting neither by more than the bound; from 3 σ of the edge on, σ the guide's EIGF σ at the image's size, 10 of the edge's 320 pixels, within the bound of its side's, so a guide that blurs across the edge fails | Proposed: 0.05 EV, of overshoot or of a move back; 0.05 EV from its side's, 3 σ from the edge and further | The edge, both versions; on the GPU and the CPU reference |
| L10 | Texture kept | Highlights −2, Shadows +2, each alone | Scene, inside the patch the slider reaches: the mean and spread of log₂ Y, and the contrast against the guide, how far the shifts of two pixels next to each other in their guides' order lie apart beyond the slider's steepest slope in the guide times the difference of their guides, log₂ of the guide as the CPU reference reads it | Its mean moved by at least X; its spread as the input's; the shift read from the guide, never the pixel's own tone, so every contrast the guide does not hold is kept | Proposed: X 1.8 EV; the spread within 2 %, tightened to 1 %; the contrast against the guide within 0.005 EV | The textured patches; on the GPU and the CPU reference |
| L11 | The view at Fit | L2's moves | The viewport's frame at Fit against the export's scaled to it by the engine's box filter, in linear light | The same picture | Proposed: a mean ΔE2000 of 0.1; 0.1 % of pixels over 2.3, proposed at 0.01 %, which the 90D's gap with no edit already exceeds, to review | 90D, the small raw |
| L12 | Auto adjust (decision 147; planned) | Run from the tool off, and again after it; at Exposure −2, 0 and +2 EV; on the ramp, the step chart, the textured patches and the small raw | The four values written; the history | The values `apply` gives from the `guide_histogram` reading; the tool on; one change of source Auto, one Undo taking it back; a second run writing nothing new; the same values at each Exposure | Exact for the values against `apply`; proposed 1/32 EV, the readout's bin, across Exposure | Ramp, step chart, textured patches, the small raw |
| L13 | Auto adjust's `apply` (decision 147; planned) | Synthetic histograms: at the targets, the top and floor each moved 1 and 3 EV past them, the bright and dark tones crowded toward each end | The four values | 0 on all four at the targets; Whites, Blacks, Highlights and Shadows each moving the way its statistic asks, never past its range | Exact | None: the histograms alone |

### Results

Measured on the Apple M4 (Metal) by `crates/tools/tests/tones.rs`. The synthetic rows and L4 and L6 run on CI's software GPUs too; the corpus rows run with `APERTRUST_RAW_CORPUS` and the chart's with `APERTRUST_TEST_IMAGES`, both `#[ignore]`d. Each proposed tolerance's measured worst is beside it, for the maintainer to settle.

| Row | Result |
| --- | --- |
| L0 | Holds, exactly, on the ramp, the sweep and the small raw through the export and the viewport, each on one pipeline `tones` joins and leaves; on all 31 corpus raws the pipeline takes, the same instances and cache keys as no edit |
| L1 | Holds, exactly: `tones` planned and the frame bit for bit no edit's on the ramp, the sweep and the small raw through the export and the viewport, and through the export on all 31 corpus raws |
| L2 | Holds, exactly, on the ramp, the small raw through the viewport, and the 90D through the viewport and the export |
| L3 | Holds, exactly, on the sweep and on the 90D through the viewport and the export |
| L4 | Holds, exactly |
| L5 | Holds: every shift within 1.5e-4 EV of version 1's response, against the proposed 0.005 EV, the worst Shadows at +3 on the step chart's patch at −4.5 EV. The anchors, log₂ of the guide's floor, median and top: the ramp's −15.58, −5.81 and 3.61, the step chart's −10.47, −4.40 and 1.52 |
| L6 | Holds, exactly, at every corner, under each guide value and along a flat region's curve, whose least slope out against in is 0.168 on the ramp and 0.032 on the step chart, the bound's 1 − 0.968 |
| L7 | Holds: within 8.3e-6 relative on the ramp and 8.9e-6 on the step chart, against the proposed 1e-5, over the 57 % and 72 % of their pixels above the floor at Exposure −2 EV; within 3.8e-6 on the 90D, over 99.6 % of its pixels. With Colour Calibration on, the 90D's scene before `tones` is itself up to 1.4 % of a saturated pixel's largest channel off Exposure's factor at +2 EV, Colour Calibration not scale-invariant on saturated colours, so the 90D's row turns it off |
| L8 | Holds: each pixel's channels' gains within 1.2e-7 relative of each other on the sweep and on the chart, against the proposed 1e-6 |
| L9 | Holds: on both edges, at Highlights −2 with Shadows +2 and each alone, the gain along every row changes monotonically from one side's to the other's, overshooting by less than 1e-4 EV and never moving back, against the proposed 0.05 EV; from 3 σ of the edge on, within 0.0051 EV of its side's 40 % dark and 0.0062 EV 60 % dark, against the proposed 0.05 EV. 40 % dark, the dark side's shift +2 EV and the bright side's, at the median, +0.361; 60 % dark, the dark side's +0.371 and the bright side's −2. The CPU reference gives the same. A plain Gaussian guide of the same σ in the reference's place, its EIGF with no edge-awareness, still changes monotonically and overshoots by nothing, but lies 0.58 EV off its side's at 3 σ on the edge 60 % dark, with Shadows +2 alone or with Highlights −2 |
| L10 | Holds: Highlights −2 moves the bright patch's mean log₂ Y by −1.995 EV and its spread of 1.72 EV by −0.49 %; Shadows +2 the dark patch's by +1.990 EV and its spread by −0.89 %; against the proposed 1.8 EV and the spread's 1 %, tightened from the proposed 2 % towards what the operation gives. The contrast against the guide within 9.1e-7 EV on the bright patch and 3.1e-6 EV on the dark one, 3e-7 on the CPU reference, against the proposed 0.005 EV; the CPU reference's means and spreads the same as the GPU's |
| L11 | Holds: the small raw at most 0.0050 mean ΔE2000, no pixel over 2.3; the 90D at 1,600 × 1,600 at most 0.090 (Highlights −1.5 with Shadows +1.5), against the proposed 0.1, and at most 0.049 % of pixels over 2.3 (Blacks −1), over the proposed 0.01 %, so held at 0.1 %. With no edit the 90D's gap is 0.055 and 0.0137 % over 2.3 already, the pipeline before Tones at the viewport's scale |

L10's bright texture straddles the place Highlights' weight becomes full. Reading the pixel instead of the guide, Highlights' ramp alone would change the patch's spread by about 2.3 %, over L10's 1 %.

- **The dark patch** has its noise in Shadows' full reach but for its top 0.5 EV, where Shadows' ramp eases in. A Shadows reading the pixel would change its spread by about 0.15 %, which the spread does not catch.
- **A dark patch raised** to straddle that ramp's start, as the bright one straddles Highlights', would not catch it either. The guide's EIGF keeps part of a strong texture and its linear mean leans to the bright end, so the guide reaches further into the ramp than the pixels do.
- **The operation changes the spread more** than a per-pixel Shadows would: −1.6 %, −2.5 % and −3.6 % against −0.6 %, −1.1 % and −2.0 % with the patch 7.75, 7.5 and 7.25 EV below the grey (Shadows +2).
- **So L10 also measures the contrast against the guide.** A shift read from the guide, never steeper in it than the slider's ramp, gives two pixels under nearly the same guide nearly the same shift, whatever their own tones.
- **A Shadows reading the pixel** lifts a dark pixel under a bright guide fully and a bright one under the same guide less. Its shifts lie up to 0.056 EV apart beyond what their guides allow, over the bound's 0.005 EV. A Highlights reading the pixel lies 0.25 EV apart.

### Auto adjust

Planned (decision 147). Tones' auto adjust is `AutoAdjust::Compute`, the tool's compute `fit_to_photo`, worked out by `Tones::apply` from the operation's `guide_histogram` readout: its guide's cells counted by log₂ Y in bins of 1/32 EV, as the Tone Equalizer's `mask_histogram` counts. It writes all four sliders as one change of source Auto, which one Undo reverts, over what is there, turning the tool on.

- **From** the wand in the header, left of ↺, and the Toolbar's Auto adjust ([gui.md](../gui.md#auto-adjust)), checked there by default, with no default key: `tool-tones-auto_adjust`, its tooltip "Set the highlights, shadows, whites and blacks from the photo"; the Photo menu's Auto Adjust ▸ when it is built. The compute has no end item on the page.
- **Whites** moves the top (the 99.5th percentile) toward a target distance above the median, **Blacks** the floor (the 0.5th) toward one below it; **Highlights** follows the spread of the tones between the median and the top, **Shadows** of those between the floor and the median. Each value is held within its slider's range, not rounded to its step. A photo at the targets gets 0 on all four.
- **The statistics, the functions and the targets** come from a tuning spike against the reference edits of the eight raws that tuned version 1 (147.2), with each slider's mean error against them.
- **It reads what Tones receives,** the operation's input, so a second run writes what the first did, and, relative to the median, the same at any Exposure, to the bin.
- **In a Toolbar run** it follows Exposure and the light and comes before Dynamic Range's Fit to photo, which fits White point and Black point to the range Tones leaves. With Sigmoid as the method, which has no fit, Tones' Whites and Blacks are the only automatic setting of the ends.
- **Its maths is not stored:** it writes ordinary values, so a retune changes no edit and needs no tool version.
- **Tests:** L12 and L13 ([Invariants](#invariants)).

### In the panel

- **No tabs and no groups:** the four sliders one under another, Highlights, Shadows, Whites, Blacks.
- **Values** show two decimals with their unit, signed, zero included, in the language's number format: "+0.00 EV" at rest.
- **Keyboard:** every slider is a `SliderRow`, stepping by 0.01 EV, Shift ten steps and Ctrl a tenth, Option on the Mac, never less than the last decimal shown.
- **While closed** the section shows its title and buttons; its options hold Reset, Copy Settings and Paste Settings, then the layout's items.
- **Words** in British English, the source, then American English, Ukrainian and Polish, in the same change.

### What waits

- Auto adjust (decision 147; [Auto adjust](#auto-adjust)).
- Presets.
- Layers (Phase 4).

Its corpus baselines wait for testing.md's question on where the baselines are kept; L5's values, pinned in its test, are the baseline until then.
