# 0156. Auto adjust's light: grey pixels along the daylight locus

## Context

Colour calibration's auto adjust (decision [0143](0143-auto-adjust-a-wand-per-tool-and-one-toolbar-button-for-all.md)) was built as `AutoAdjust::Pick`, as White balance's was: its light picker read once over its default area, 2 % to 98 % of the photo, made neutral. That is grey-world. It fails wherever one colour fills the photo, a sunset, foliage, a red wall, a room under one lamp, and gives the opposite cast. A light picker is for a person to point at a surface they know is grey or white; auto adjust has no such surface.

darktable has no automatic estimate to follow: its colour calibration's two detection modes (`detect_surfaces`, `detect_edges`) are compiled out of the reference release and of master as "not good enough", and Apertrust's port refuses them as darktable does ([ports/channelmixerrgb.md](../ports/channelmixerrgb.md#illuminant-detection-picker-and-colour-checker)). So the estimate is Apertrust's own (decision [0131](0131-tones-a-tool-of-apertrusts-own.md)) and is tested without darktable. It must give the same light on every computer. It must also fit the auto adjust mechanism of decisions 143 and [0147](0147-tones-auto-adjust-all-four-sliders-from-the-photos-range.md): a request on a tool, written as ordinary values, one change, one Undo.

## Decision

**Both tools' auto adjust become one compute, `AutoAdjust::Compute("light_from_photo")`, over one estimator shared by the two.** The GPU counts the photo's raw chromaticities once. The CPU finds the light, along darktable's Planckian and daylight loci, under which the most of the photo comes out grey. Searching real lights only is what stops grey-world's casts. Built for both tools.

### The readout: `chroma_grid`, on `temperature`'s input

- **Where it reads:** a readout of the operation `temperature` (decision [0019](0019-scopes-and-readouts-counted-on-the-gpu.md)), counted at its input, rawprepare's output: the mosaic, black-subtracted and scaled so the white point is 1, before any coefficient is applied. There is nothing to divide out, so the reading does not depend on White balance's or Colour calibration's values. A change of either leaves its key. It is counted again only when the raw stage before it changes (a new photo, Raw black/white point).
- **What a sample is:** a cell of the mosaic, its colours' means. A Bayer cell is 2 × 2 photosites: red, the two greens' mean and blue. An X-Trans cell is 3 × 3, a third of the 6 × 6 pattern each way, holding two red, five green and two blue. A raw with no colour filter array but three colours, a linear DNG, has one pixel to a cell. A monochrome raw has no readout; temperature refuses a four-colour sensor before it.
- **What it leaves out,** on the GPU: a cell with any mean at or above 0.95 of white (clipped, its ratios lost), and one with any mean below 1/256 of white (near black, its ratios noise).
- **The grid:** each cell counted where its chromaticity falls, `u = ln(G/R)` and `v = ln(G/B)`, on a grid of 128 × 128 bins, each axis −1 to 3 in steps of 1/32. A cell outside the grid is strongly saturated and never grey under any light searched, so it is dropped. The range holds every corpus camera's locus from 2000 to 12000 K with 0.25 to spare each way, a test of its own.
- **Its weight:** `max(1, round(16 · √g))`, `g` the cell's green. Shot noise in a ratio falls as the square root of the signal, so a cell weighs as much as its ratios can be trusted: a bright one 16, one 8 EV down 1.
- **The pass:** at most 1024 cells on each axis, every k-th cell each way (`k = ⌈max(cells wide, cells high) / 1024⌉`). The grid is fixed by the mosaic's size, so every computer counts the same cells: 603,000 cells on a 61 MP Bayer raw (k = 5). It takes one cell an invocation, with integer atomics straight into the counts buffer and no workgroup memory (a 64 KiB grid does not fit a workgroup's 16 KiB). The buffer is 16,384 words of counts and one of the cells counted, 64 KiB, read back as every readout is. Integer sums are the same in any order; a cell whose ratio lies within a rounding of a bin's edge may fall in its neighbour on another GPU, which moves the estimate by far less than a mired.
- **Its pipe:** the fitted viewport pipe, as every readout's, outside its tiles. The raw stage runs at full resolution there, so the reading is the same at every zoom and window size, and at the export's photosites. Where the mosaic is bound in row windows (decision [0014](0014-row-strips-for-images-over-one-binding.md)) the pass takes them, its counts adding up. In a tiled viewport's raw stage it reads nothing, as a picker there does ([pickers.md](../pickers.md#memory-strips-and-failures)), and the run leaves the tool as it was.
- **White balance off** runs no `temperature`; its readout is then hosted at temperature's place, as decision [0150](0150-levels-four-tabs-over-two-rgblevels-instances.md) hosts Levels', reading the same rawprepare output.
- **Its value:** a new `ReadoutValue::Grid(Grid { range, size, counts, cells })` (`apertrust-plugin`), decoded by `temperature`'s `Operation::readout`.
- **Its cost bound:** 1 ms of GPU time on the M4 for a 61 MP raw of an ordinary scene. Where every cell falls in one bin, a flat grey frame, it takes 2 ms, its atomics then all on one word. An ignored test measures it in its step, as AgX's histogram is measured. It is counted only while asked: during a run, and while White balance's or Colour calibration's section is open. In practice that is once a photo, since no edit of either moves its key.

### The estimator: `apertrust_color::light_estimate`

- **Where:** `crates/color/src/light_estimate.rs`, beside `white_balance`, whose model it searches: pure Rust, no GPU, depending on nothing new (`apertrust-color` may depend on `apertrust-base` alone). It takes the grid's counts, range and size as plain data and the camera's `white_balance::Matrices`, and both tools call it.
- **The candidates:** lights in White balance's own model (`Matrices::coefficients(t, tint)`, darktable's: a black body below 4000 K, CIE daylight from 4000 K, through the camera's matrix the image context gives). The temperature runs from 2000 to about 11900 K (84 mired, 12000 K's rounded up), uniform in mired. `ln(tint)` runs from −0.1 to +0.1 (Tint −10 to +10 as the page shows it). Each candidate's grey falls at the inverse of its coefficients, `(ln(c_R / c_G), ln(c_B / c_G))` on the grid. A candidate whose coefficients leave White balance's sliders' 0 to 8 is not searched.
- **The search:** a coarse pass every 5 mired and every 0.02 of `ln(tint)`, then a fine one every mired and every 0.005 within 5 mired and 0.02 of the best. That is about 1,000 candidates, each scored over the bins within 3σ of its grey.
- **The score:** the grid's weight near the candidate's grey, `Σ w_b · exp(−d_b² / 2σ²)`, `d_b` the distance in `(u, v)` from bin `b`'s centre, σ = 0.04. The candidate with the highest score wins; ties go to the lower mired.
- **The confidence:** ready where the winner's score is at least 0.05 % of the weight counted, as the measurement set it, and at least 10,000 cells were counted. Otherwise there is no grey to trust: `NoEstimate`, and the tool's reason is "No neutral area found in the photo; pick one with the picker" (`tool-white_balance-auto_adjust-no_neutral`, `tool-colour_calibration-auto_adjust-no_neutral`).
- **What it returns:** `Estimate { temperature, tint, coefficients, share }`: the light in White balance's Temperature and Tint, its coefficients normalised to green 1, and the share of the weight its grey holds.
- **The starting values** (the thresholds, the weights, σ, the band) are tuned by the measurement below. Auto adjust writes ordinary values, so a retune changes no edit and needs no tool version.

### What each tool writes

- **White balance:** `red`, `green` and `blue` from the estimate's Temperature and Tint through its own Temperature and Tint view's inverse, as those sliders write them; Light follows as Custom, darktable's user modified, as it does when a coefficient moves.
- **Colour calibration:** the light the estimate's coefficients describe, through the path As shot in camera takes with the camera's own (`find_illuminant_xy_from_as_shot_coeffs` with `_get_d65_correction_ratios`, through what White balance applies). Then `_check_if_close_to_daylight` runs, as darktable hands its own detection's x and y to it: Light Daylight or Black body with its temperature where the light lies within 0.005 in CIE 1960 uv of either model, otherwise Custom with its x and y. The adaptation is left as it is. The Picker group's Target is the picker's alone; auto adjust aims at grey.
- **The two agree:** the light Colour calibration's auto adjust writes is the one White balance's coefficients describe to Colour calibration at From White balance. It is the same in x and y where it is written Custom, and within the snap's 0.005 in uv where it is written Daylight or Black body. Its x and y depend on what White balance applies, as From White balance's do; the light they describe in camera RGB does not. As built, the light found is written Daylight or Black body with that model's x and y at its temperature, as choosing the model writes them, where darktable's detection would keep its own. Its temperature is held to the control's range.
- **One change, one Undo,** of source Auto, the tool turned on where it is off (decision 143). The exclusion stays: the Toolbar's list checks one of the two, White balance by default.
- **The hand-back stays:** in the handed-over state White balance's wand stays enabled and hands the light back first, Colour calibration's Light set to From White balance through its own control. A compute is measured before anything is written (the reading needs nothing back), so the hand-back is written with White balance's own writes, or not at all where the estimator gives nothing.
- **Light's Auto is the same,** planned with the page over darktable 5.8 (decision [0027](0027-both-of-darktables-white-balances.md), item 3): White balance's Light option Auto runs this estimator as the wand does and writes the same coefficients. It is one history step of source Auto through `tool-white_balance-auto`. Light reads Auto in the session that made it and Custom once history is read again. So Auto means one thing in the tool. darktable's Auto is its "from image area" over the default box, grey-world: a deliberate difference, listed in `docs/ports/temperature.md`. Where the estimator returns `NoEstimate` the option is disabled with the wand's reason.
- **Nothing to trust, nothing written:** where the estimator returns `NoEstimate`, the light is left as it is and nothing is handed back.
- **Readiness:** `ProcessingTool::auto_adjust_ready` gains the tool's current readings. So the app, which asks `chroma_grid` while the section is open, shows the wand disabled with the no-neutral reason. The session's run skips the tool with the same rule, and tells the client why as a notice, since a closed section's reading is never asked for and the Toolbar's run cannot know it beforehand, `apply` and the readiness calling the one estimator. Without a colour matrix there is no locus to search: both wands are not ready with White balance's `no_matrix` reason. On a monochrome raw both are disabled with White balance's reason. Colour calibration's is not ready with its adaptation None, which darktable hides the light under: "Choose a method other than None to set the light" (`tool-colour_calibration-auto_adjust-no_adaptation`).

### The pickers stay

White balance's `spot` and Colour calibration's `light` pickers are unchanged: a person points them at a surface they know is neutral, and Colour calibration's still corrects toward its Target. Auto adjust no longer reads them.

### The mechanism, changed for it

- `ProcessingTool::apply` gains the image context, as `pick` has it: White balance needs the camera's matrix, Colour calibration what White balance applies.
- A tool may declare a readout of an operation it owns no parameter of where a tool listed before it, one its auto adjust excludes, declares the same readout: Colour calibration declares `temperature`'s `chroma_grid`, so the two read one count (`check`). The session hands that one count to every tool's readout asked of it, so both sections' wands and a run read it at once (`session/readouts.rs`).
- A compute takes its place in the run by the tool's own operation, not its first readout's (`AutoAdjust::operation`), so Colour calibration keeps its place after Exposure.
- A hand-back is allowed on an auto adjust that computes, not only one that picks.

### Tests

The estimate is Apertrust's own (decision 131), so it is tested without darktable:

- **The readout against its CPU reference** (`apertrust-op-temperature`, the count restated in Rust): on synthetic Bayer, X-Trans and three-colour mosaics and on three corpus raws, every count equal but cells within 1e-5 of a bin's edge. Each exclusion (clipped, near black, off the grid) is tested on its own. The key stays unmoved by White balance's and Colour calibration's values.
- **The estimator** (`apertrust-color`): the checks are:
  - Synthetic grids of a grey under 2500, 3200, 4300, 5500, 6500 and 9000 K, tints ±0.05, through three corpus cameras' matrices, are found within 1 mired and 0.005 of tint.
  - From 3800 to 4100 K, the model turns from black body to daylight at 4000 K, and two lights some 6 mired and 0.02 of tint apart give nearly one grey. There the coefficients must neutralise the grey within 1 % instead.
  - A grey that a larger saturated colour surrounds is still found.
  - No grey, and too few cells, give `NoEstimate`.
  - The same grid gives the same estimate, bit for bit.
  - Every corpus camera's locus is inside the grid's range.
- **The tools' invariant rows,** revised: White balance's W17 and W18 and Colour calibration's C9 and C10. The rows check that:
  - The wand writes what `apply` gives from the reading.
  - A second run writes the same.
  - It writes the same at any White balance, Colour calibration and Exposure. Colour calibration's, at another White balance, is the same light in camera RGB.
  - The hand-back and one Undo work.
  - Nothing is written on a grid with no grey.
  - The two tools' lights agree, as above.
- **No gradient check:** the readout is a count in the raw stage, which has no derivative entry points (decision [0021](0021-the-operation-interface.md)), and the estimator writes values, as a pick does.
- **The measurement,** built (`apertrust-golden white-balance-measure`, `tools/fetch-cube-plus-plus.py`): on a public set of raws with measured lights. It takes the angular error between the estimated light and the measured one in camera RGB: its median, mean and worst quarter. It does so for the camera's as-shot coefficients, grey-world as built, the estimator and the neutral area found and picked (Options considered). The results are recorded in both tool pages. The estimator meets a bar before its tools use it: a lower angular error than grey-world as built on the median and on the worst quarter. As-shot's errors are reported beside them, and whether the estimator must beat as-shot too is the maintainer's call once the numbers are in. The set is Cube++ (Ershov et al.), whose Canon 550D and 600D raws come with a SpyderCube's two lights per photo in its `gt.csv`, under CC BY 4.0, its licence checked before use. A subset is fetched file by file and never committed. The SpyderCube is masked out of the count as the set directs. The count is made with the CPU reference and checked once against the GPU's. NUS 8-camera is a second set once its terms are confirmed; Gehler-Shi's reprocessed set has no raws, and INTEL-TAU's terms are unknown. On 459 of Cube++'s raws the estimator meets the bar, once the least share is lowered to 0.05 %. It reaches a median of 1.58° and a worst quarter of 7.19°, against grey-world's 1.89° and 7.78° and as-shot's 4.27° and 16.48°. The neutral area found and picked does worse, 2.15° and 13.00°, and is not used ([tools/white-balance.md](../tools/white-balance.md#auto-adjust-on-cube)).

### Steps

One pull request each, each reviewed before the next:

1. This decision and the docs.
2. The estimator: `chroma_grid` in `temperature` with its CPU reference, `ReadoutValue::Grid`, `apertrust_color::light_estimate`, and their tests.
3. White balance's auto adjust from it: the mechanism's changes above, W17 and W18, the reason in the four languages.
4. Colour calibration's auto adjust from it: C9 and C10, its reason in the four languages.
5. The measurement on Cube++, its numbers in both tool pages, the starting values tuned.

Steps 3 and 4 merge only once step 5's numbers meet the bar.

## Options considered

- **Grey-world as built:** the default area's mean made neutral; wrong wherever one colour dominates, the failure this decision exists for.
- **darktable's compiled-out detection ported** (`detect_surfaces`, `detect_edges`): darktable disabled it as not good enough. It runs on the full pipe only, at that view's scale, its offsets in pixels, so the estimate moves with the zoom. Porting compiled-out code also mirrors nothing darktable ships.
- **Grey-edge,** the light from the photo's chromatic edges (Minkowski norms of its derivatives): a derivative pass at a fixed scale, sensitive to noise and demosaic, and not held to real lights. It can join the same readout later as a second statistic if the measurement shows it helps.
- **The grey-world mean projected onto the locus:** cheap and held to real lights, but still pulled by the dominant colour, only along the locus.
- **A learned model through ONNX Runtime** (decision [0011](0011-a-differentiable-pipeline-and-matching-a-reference-photo.md)): likely the most accurate, but it needs a model, its training data's licence and the AI runtime of Phase 5. It can come later behind the same compute, `light_from_photo`, with no change to either tool's page.
- **As shot only,** the wand writing the camera's own coefficients: the default already, so the wand would do nothing on a new photo.
- **Two readouts, one in each tool's operation:** Colour calibration's at its own input, the camera matrix inverted and the applied coefficients divided out; two counts for one measure, and a clip test after highlight reconstruction has changed what clipped. One count at temperature's input is simpler and exact.
- **The neutral area found and picked:** the photo counted in a coarse grid of cells that keep their place. The cells grey under the estimated light are joined into the best rectangle, and the tool's own picker is run over it and shown on the photo. So a person sees what was taken as neutral and can move it. Clearer to read, but one region is less robust than every grey pixel pooled, and it fails where no single region is grey. It is a candidate of the measurement: it replaces the pooled estimate only if it gives the better results there.
- **Light's Auto kept as darktable's,** a pick over the default box: two meanings of Auto in one tool, the option greying out the sunset the wand keeps.
- **The wand always ready, a run that finds no grey writing nothing silently:** a click that does nothing with no reason; the reading is cheap enough to show why first.

## Consequences

- **Decision 143**'s White balance and Colour calibration section names this decision; its mechanism's hand-back covers a compute. **Decision 147**'s `AutoAdjust::Compute` gains the image context in `apply` and the readings in `auto_adjust_ready`. **Decision 27**'s later "better Auto of Apertrust's own" is this, for the wands; Light's Auto option, planned with the page over darktable 5.8, is unchanged here.
- **The docs:** [tools/white-balance.md](../tools/white-balance.md) and [tools/colour-calibration.md](../tools/colour-calibration.md), their Auto adjust sections and rows W17, W18, C9 and C10; [tools/README.md](../tools/README.md), both tools' rows; [gui.md](../gui.md), the Photo menu's Auto adjust; [session-protocol.md](../session-protocol.md), `AutoAdjust`; [engine.md](../engine.md), its Readouts and its open question on Auto; [crates.md](../crates.md), the session's run and the tools' auto adjust; [ports/channelmixerrgb.md](../ports/channelmixerrgb.md) and [ports/temperature.md](../ports/temperature.md); [testing.md](../testing.md), the estimator's checks; [roadmap.md](../roadmap.md), the five steps.
- **The code, built:**
  - `ReadoutValue::Grid` (`apertrust-plugin`)
  - the readout `chroma_grid`, its kernel's entry point, its decode and its CPU reference (`apertrust-op-temperature`)
  - `light_estimate` (`apertrust-color`), its least share set by the measurement
  - `apply`'s image context, `auto_adjust_ready`'s readings, a compute's place (`AutoAdjust::operation`), a compute's hand-back, the readout of an excluded tool's operation, and both tools' `light_from_photo` with their reasons `tool-white_balance-auto_adjust-no_neutral`, `tool-colour_calibration-auto_adjust-no_neutral` and `tool-colour_calibration-auto_adjust-no_adaptation` (`apertrust-tools`)
  - a compute measured before its hand-back (`session/auto_adjust.rs`), one count handed to every tool's readout of it (`session/readouts.rs`)
  - the app asking `chroma_grid` while either tool's section is open
  - the measurement's subcommand, `white-balance-measure` (`apertrust-golden`), and the subset's fetch script, `tools/fetch-cube-plus-plus.py`
- **The code, planned:** the hosted readout with White balance off (`session/readouts.rs`).
