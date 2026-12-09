# Tones

Tool `tones`, version 1. It is switched and has no Auto (decision 131).

Its header's tooltip says what it is for (`tool-tones-description`, [gui.md](../gui.md#the-headers-tooltip)): "Brightens or darkens the photo's highlights, shadows, whites and blacks, each placed by the photo's own range. Reach for it after Exposure."

It is a tool over an operation of Apertrust's own in the first pass, not a darktable module (decision 131): Highlights, Shadows, Whites and Blacks, four sliders a person uses without setup, the same on every photo. The Tone equalizer stays for the depth one level down.

It drives one operation of Apertrust's own, `tones`, in `crates/op/tones`, at working space 44.5: after RGB levels and before the tone mapper, scene-referred, so every slider acts on what the tone mapper receives. An unedited photo does not run it: it is planned while the tool is on. The tool owns the operation's four parameters; none is fixed.

**Status:** built for 0.1, its operation `tones` (`apertrust-op-tones`) and the tool in `crates/tools/src/processing/tones.rs`; planned, its rows tests in `crates/tools/tests/tones.rs` and its place in Essentials; the steps are [roadmap.md](../roadmap.md#tones)'s 131.1 to 131.6. Its tab is Adjust: in the Default workspace right after Exposure, built, and in Essentials in the Tone equalizer's place ([README.md](README.md#adjust)).

**Switched** (decision 32; [README.md](README.md), rule 4). Tones is off on a new photo and renders nothing. Any write of a control turns it on, whatever the value, with the values it kept and its defaults for the others it holds none for, until `Enable` turns it off, keeping its values, or its reset turns it off and clears them; resetting one control leaves it on. On with every slider at 0, it renders the photo byte for byte as it was (L1).

## Controls

One untitled tab, no groups, the four sliders in this order. Each control binds the `tones` parameter of its name, unchanged.

| Row | Control | Range and track | Step | Decimals | Default | Tooltip |
| --- | --- | --- | --- | --- | --- | --- |
| Highlights | `highlights` | −2 to +2 EV | 0.01 EV | 2 | 0 | Brightens or darkens the bright areas, keeping their texture |
| Shadows | `shadows` | −3 to +3 EV | 0.01 EV | 2 | 0 | Opens or deepens the dark areas, keeping their texture |
| Whites | `whites` | −2 to +2 EV | 0.01 EV | 2 | 0 | Moves the photo's brightest tones, to or from clipping |
| Blacks | `blacks` | −2 to +2 EV | 0.01 EV | 2 | 0 | Moves the photo's deepest tones, deeper or open |

- **The unit** is Apertrust's own: the shift in stops at the tones the slider is named for, so "+1 EV" means the same on every photo, as Exposure's and the Tone equalizer's EV do. The track spans the range; there is no soft range.
- **Shadows reaches ±3 EV,** the others ±2: the tuning spike found the maintainer's reference edits lifting the deepest shadows by up to 2.9 EV, and more range would buy little under the bound ([Version 1's response](#version-1s-response)). That range is to review.
- **Each slider is placed by the photo's own range,** its median, top and floor, read from the smoothed coarse guide, so moving Exposure never changes which tones a slider acts on, above the guide filter's floor some 7.5 EV under middle grey.
- **Reset:** a double-click or Delete on a row resets that control, the tool staying on; the header's ↺ turns the tool off and clears its values; the rocker keeps them while the tool is off.
- **Presets:** none in version 1.

A script sends `SetControl { tool: "tones", control: "shadows", value: 0.5, done: true }`, and `apertrust-cli edit --set tones.shadows=0.5` does the same: half a stop more in the photo's shadows.

## How it works

The operation's design is decision 131's; in short:

- **One gain a pixel,** 2 raised to the sum of the four shifts in stops, on R, G and B alike: the chromaticity stays exactly where it was and black stays black. Where every shift is 0 the gain is exactly 1.
- **Highlights and Shadows** read a region, not the pixel: a guide of the input's linear Y, box-averaged into a fixed grid, smoothed by the tone equalizer's EIGF filter on that linear Y, then taken to log₂. Inside a region the shift is one gain, so texture keeps its contrast; across an edge it changes over the guide's soft gradient, never as a rim. Shadows fades to 0 a little above the median, so its full move lifts the median too; Highlights starts at the median.
- **Whites and Blacks** act per pixel on its own log₂ Y: Whites moves the photo's top, by its full stops unless the top lies near the median, its ramp starting at least 0.5 EV above the median; Blacks its floor, its ramp starting at least 0.5 EV below it.
- **The four shifts add,** each weight reading the guide or the pixel as it came in.
- **The anchors,** the guide's median, top and floor, each found exactly among the grid's cells, place every weight, so the operation commutes with Exposure's gain. Where Whites and Blacks land on screen stays the tone mapper's.
- **Monotonic:** at every tone, the sum over every ramp live there, Highlights, Whites and the end of Shadows above the median and Shadows with Blacks below it, of each slider's largest shift times its ramp's slope stays under one; a single ramp is so wider than its slider's largest shift, and ramps may be narrower where their steep parts do not coincide. So no corner of the four sliders reverses the order of tones under one guide value. Pixels under different guides, either side of an edge, follow different curves and may swap order, as in any local tone adjustment; the edge-aware guide keeps that to edges, and L9 bounds the overshoot there.
- **A drag** of any slider reruns only the per-pixel pass; a change upstream reruns the guide on its fixed grid.

The tuning spike (131.1) set the grid's size, the ramps' shapes, positions and widths within that bound, and the anchors' percentiles against the maintainer's reference edits of eight reference raws: [Version 1's response](#version-1s-response) gives them. Once 0.1 ships, that response is version 1's, pinned by L5; a later retune is a new tool version, and an edit made with version 1 keeps version 1's maths.

## Version 1's response

The tuning spike set these constants against the maintainer's reference edits of eight raws (backlit, a portrait, snow, night, foliage, a sunset, high-key, flat overcast): each slider's half and full move, and Whites' and Blacks' half moves, compared band by band on display log₂ Y.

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

- **Shadows reaches past the median,** to 0 at m + 1.5, so its full move lifts the median as the reference edits do; that shape is to review.
- **The widths share the bound:** Shadows' end above the median overlaps Highlights and Whites, so a steeper Shadows would ask for wider Highlights and Whites, and a Highlights much wider than 6.25 EV, or a Whites than 7, no longer reaches the reference edits' full move at a photo's top within ±2. The spike chose the widths that fit the reference edits best with each slider's value held within its range.

- **The bound,** with each slider's largest shift, summed over every ramp live at each tone: 0.968 above the median and 0.944 below it. The operation's CPU test, `every_layout_of_the_anchors_keeps_the_bound` in `crates/op/tones/src/tests.rs`, holds every layout of the anchors, 0.5 to 12 EV from the median in 1/64 EV steps, to it at 1/1,024 EV.
- **Against the reference edits,** in display EV per tone band:
  - Each slider's value is held within its range. Highlights' mean error is 0.041 EV, Whites' 0.022, Shadows' 0.83 and Blacks' 0.78.
  - **Highlights:** the reference's full move fits about −2.1 to −2.9 EV at full weight. Highlights at −2 shifts a top 5 EV above the median by −1.67 EV.
  - **Whites:** at ±2 it shifts such a top by ±1.3 EV.
  - **Shadows:** the reference's full move lifts the median by 1 to 3 EV and the photo's floor by 2.5 to 2.9 EV. Shadows at +3 lifts the median by 0.55 EV and the floor, 2.3 to 3.5 EV under the median on these raws, by 1.6 to 2.2 EV. A steeper Shadows would need more of the bound than Highlights and Whites leave it.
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

## Invariants

A switched tool's rows (decision 32; [README.md](README.md), Rows every table has), with no darktable match: the operation is Apertrust's own, so L5 pins its response instead, and the operation's own tests hold the kernel to its Rust CPU reference and its derivatives to the gradient check ([testing.md](../testing.md#operations-of-apertrusts-own)). Every control's unit is Apertrust's, the EV shift at the tones it is named for.

**The operation's own tests** hold the kernel to its Rust CPU reference, every pixel within a proposed 1e-4 relative on each channel, of 1e-6 at least, today on synthetic scenes at three sizes, the sweep and the 90D (`crates/golden/tests/tones.rs`), the ramp, the step chart and the edge joining with the invariants table (131.5), and its derivatives to the gradient check ([testing.md](../testing.md#operations-of-apertrusts-own)). The radix select's anchors match the reference's sort bit for bit, and the guide is held to 1e-4 relative plus 2 × f32's epsilon times the brightest cell of its row and its column: the EIGF's recursive Gaussian carries the rounding of a line's brightest cells along it in absolute terms, a larger share of a cell many stops darker.

Two synthetic images join README's, each region at least four times the guide's widest filter:

- **The edge:** a flat dark area beside a flat bright one, 8 EV apart, in two versions, 40 % dark and 60 % bright, and 60 % dark and 40 % bright, so the median lies on the larger area and the other is in Highlights' or Shadows' full reach.
- **The textured patches:** a flat grey over 90 % of the frame, which holds the median, with two patches of noise of a known spread in log₂ Y, each 5 %, one 8 EV above the grey and one 8 EV below, in Highlights' and Shadows' full reach.

Tolerances marked proposed are open until the maintainer settles them with the tests.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| L0 | None: the tool off, untouched or with every control kept, or turned off holding values | | The plan's instances and cache keys; the frame, on one pipeline that `tones` joins and leaves on the way | Instances, keys and frames as with no edit | Exact | Ramp, sweep, the small raw through the export and the viewport; every corpus raw |
| L1 | The first step | The tool on at its defaults, every slider 0: a control written at 0 | The plan; the frame | `tones` planned; the frame byte-identical to no edit, the gain exactly 1 | Exact | Ramp, sweep, the small raw through the export and the viewport; every corpus raw |
| L2 | Each control, moved and reset | Each slider at −1 and +1 EV alone; Highlights −1.5 with Shadows +1.5; Whites −1 with Blacks +0.5; each reset control by control (`ResetControl`) and by the header's reset (`ResetTool`) | The plan; the frame | Each move changes the frame; reset control by control, the tool stays on and renders as L1's; the tool's reset turns it off and renders as no edit, `tones` leaving the plan | Exact | Ramp; the small raw through the viewport; 90D through the viewport and the export |
| L3 | Two controls, in either order | Highlights −1 and Shadows +1; Whites +0.5 and Blacks −0.5 | Frame | The same whichever was set first | Exact | Sweep; 90D through the viewport and the export |
| L4 | On at its defaults | Every control's default made explicit; the tool on at its defaults, and off | The parameters bound (`check::switched_defaults`); the plan | Its defaults bind the operation's own exactly, every parameter 0; on, `tones` is planned with no parameter set; off, it is not planned | Exact | The CPU, a colour raw's context and an image that is not a raw |
| L5 | Each slider's response | Each slider alone at −2, −1, −0.5, +0.5, +1 and +2 EV | Scene, in EV: each column's shift on the ramp, each patch's on the step chart, against the anchors | The response the Rust CPU reference gives with [Version 1's response](#version-1s-response)'s constants, its values written into L5's test, pinned once 0.1 ships | Proposed: 0.005 EV | Ramp, step chart |
| L6 | All four, monotonic | The 16 corners of the four sliders at their ranges' ends | Scene, log₂ Y out against in over input tones swept at 1/1,024 EV across the guide's range, the guide and anchors held fixed | Never decreasing under one guide value: no two input tones swap order | Exact | The CPU reference, its guide and anchors the ramp's and the step chart's |
| L7 | Exposure commutes | Exposure moved by −2, −1, +1 and +2 EV, with L6's corners | Scene, against L6's at Exposure unchanged, scaled by Exposure's factor for the move, (w₀ − b) / (w − b) as [exposure.md](exposure.md) gives it, a little closer to 1 than 2^v over a colour raw's black of −2⁻¹² | tones(k·x) = k·tones(x): the same tones moved, by the same shifts | Up to fp32 rounding, proposed 1e-5 relative, above the filter's floor | Ramp, step chart; 90D through the export |
| L8 | Chromaticity held | Each slider alone at its range's ends, and L6's corners | Chromaticity, the channel ratios | Unchanged at every pixel | Up to fp32 rounding, proposed 1e-6 relative | Sweep; the chart |
| L9 | No rim | Highlights −2 with Shadows +2, and each alone | Scene's gain along a line across the edge | Changes monotonically from one side's gain to the other's, overshooting neither by more than the bound | Proposed: 0.05 EV of overshoot | The edge |
| L10 | Texture kept | Highlights −2, Shadows +2, each alone | Scene, the mean and spread of log₂ Y inside the patch the slider reaches | Its mean moved by at least X; its spread as the input's | Proposed: X 1.8 EV; the spread within 2 % | The textured patches |
| L11 | The view at Fit | L2's moves | The viewport's frame at Fit against the export scaled to it | The same picture | Proposed: a mean ΔE2000 of 0.1, 0.01 % of pixels over 2.3 | 90D, the small raw |

## In the panel

- **No tabs and no groups:** the four sliders one under another, Highlights, Shadows, Whites, Blacks.
- **Values** show two decimals with their unit, signed, zero included, in the language's number format: "+0.00 EV" at rest.
- **Keyboard:** every slider is a `SliderRow`, stepping by 0.01 EV, Shift ten steps and Ctrl a tenth, Option on the Mac, never less than the last decimal shown.
- **While closed** the section shows its title and buttons; its options hold Reset, Copy Settings and Paste Settings, then the layout's items.
- **Words** in British English, the source, then American English, Ukrainian and Polish, in the same change.

## What waits

- Auto.
- Presets.
- Layers (Phase 4).

Its corpus baselines wait for testing.md's question on where the baselines are kept; L5's values, once its test is built (131.5, planned), are the baseline until then.
