# 0147. Tones' auto adjust: all four sliders from the photo's range

## Context

Tones has four sliders, Highlights, Shadows, Whites and Blacks, each placed by the photo's own range ([0131](0131-tones-a-tool-of-apertrusts-own.md)): its median, its floor and its top, read from the operation's smoothed guide. Version 1 has no Auto. Decision [0143](0143-auto-adjust-a-wand-per-tool-and-one-toolbar-button-for-all.md) gives each tool that can adjust itself one auto adjust, a wand in its header and an entry in the Toolbar's Auto adjust, but builds only `AutoAdjust::Pick`, a picker read once over its default area. A picker's reduction gives an area's mean, minimum and maximum. Tones needs the spread of the whole photo's tones, which no pick gives.

A person who presses a wand on a tool of four sliders expects all four set. Dynamic range's auto adjust, Fit to photo, also sets the photo's ends: it runs after Tones in the pipeline (working 45.5 against Tones' 44.5) and reads what Tones gives it.

## Decision

**Tones gets an auto adjust that writes all four sliders from the photo's range, worked out from a readout of its own operation by a compute, `AutoAdjust::Compute`.** Planned.

### What a person sees

- **The wand** in Tones' header, left of ↺, as every auto adjust's (decision 143), its tooltip "Set the highlights, shadows, whites and blacks from the photo" (`tool-tones-auto_adjust`). One click writes the four sliders as one change of source Auto, which one Undo reverts. Tones is switched and off on a new photo: the click turns it on, as a one-shot pick turns its tool on.
- **The Toolbar's Auto adjust** lists Tones in pipeline order, after Colour calibration and before Dynamic range, checked by default, while the workspace shows Tones. Where a workspace hides it, as Complete does, the run and the list leave it out (decision 143), and its check is kept.
- **The Photo menu's Auto adjust ▸** lists it with the others, when that menu is built.
- **It overwrites,** as every auto adjust does: values set by hand are written over.

### What it writes

- **Whites** from where the top lies above the median, **Blacks** from where the floor lies below it: each moves its end toward a target distance from the median.
- **Highlights** from the spread of the tones between the median and the top, **Shadows** from those between the floor and the median. A photo whose bright tones crowd toward the top gets Highlights pulled down. One with deep shadows gets Shadows lifted.
- **Each value is held within its slider's range** and is not rounded to its step, as the Tone equalizer's Fit zones' are not.
- **The statistics, each slider's function of them and the targets** are set by a tuning spike against the reference edits of the eight reference raws that tuned version 1 (decision 131's spike). A photo already at the targets gets 0 on all four.
- **It reads what Tones receives,** never what it gives. The readout is of the operation's input, so a second run writes what the first wrote. Set relative to the median, it writes the same values at any Exposure, to the readout's bin.
- **Its maths is not stored.** Auto adjust writes ordinary values, so a later retune changes no edit and needs no tool version; the tool's response stays version 1's.

### Beside Dynamic range's Fit to photo

Both may run in one Toolbar run, in pipeline order, each measured on the render with the earlier tools' writes (decision 143): Exposure sets the middle, Tones shapes the photo's range, and Fit to photo fits Dynamic range's White point and Black point to the range Tones leaves, taking up what Tones' ±2 EV on Whites and Blacks cannot reach. Neither excludes the other. With Sigmoid as Dynamic range's method, which has no fit, Tones' Whites and Blacks are the only automatic setting of the ends.

### The mechanism

- **`AutoAdjust::Compute(&'static str)`,** decision 143's later variant: one of the tool's computes (decision 107), its readings the tool's readouts (decision 19), worked out by the tool's pure `ProcessingTool::apply`. A compute may have no end item on any row where the wand is its only door, as Tones', `fit_to_photo`, has none; its id is never `auto_adjust`, which decision 143 reserves for the wand's action.
- **In `Command::AutoAdjust`,** the session runs a `Compute` entry as it runs a `Pick`, in the pipeline's order. A tool that is off is turned on as `Once` turns it on. Its readouts are measured on the render with the earlier tools' writes, whether or not its section is open, and `apply` is given the current readings. Its writes are held for the run's one change, as a pick's are. A tool whose readings give nothing to write is skipped and left as it was, and the client is told so with the tool's reason (decision 143), whether or not its section is open.
- **The readout,** `guide_histogram`, a declaration of the operation `tones`: its guide's cells counted by log₂ Y in bins of 1/32 EV, as the Tone equalizer's `mask_histogram` counts. From it `apply` finds the median, the floor and the top at the anchors' percentiles (0.5th and 99.5th), to the bin, and the spike's other statistics.
- **Readiness:** ready wherever the photo takes edits; `auto_adjust_ready` keeps its default.

### Tests

Two invariant rows of Tones', with the build. One checks the auto adjust: it writes what `apply` gives from the readout, is idempotent, gives the same at Exposure −2, 0 and +2 to the bin, and keeps each value within its range. The other checks `apply` alone, on synthetic histograms: 0 on all four at the targets, each slider moving the way its statistic asks. The spike's report gives each slider's mean error against the reference edits.

### Steps

One pull request each, each reviewed before the next:

1. This decision and the docs.
2. The tuning spike: the statistics, each slider's function and the targets, against the reference edits, on the operation's CPU reference.
3. The readout: `guide_histogram` in the operation `tones`.
4. The shared API: `AutoAdjust::Compute` and the session's run of it, with a test tool's compute.
5. Tones' auto adjust: its compute, its `apply`, its words in the four languages and its invariant rows.

## Options considered

- **Highlights and Shadows alone, leaving the ends to Fit to photo:** a wand on four sliders that leaves two at 0, and nothing setting the ends while Sigmoid is the method. Running in pipeline order, the two tools do not fight.
- **`AutoAdjust::Pick` over the default area:** a picker gives an area's mean, minimum and maximum, not the spread of the tones; Highlights and Shadows need the distribution.
- **Reading the operation's anchors as they are,** the floor, median and top it already selects: they say where the ends are, nothing about the tones between them.
- **An Auto quad on each slider** (rule 10): four buttons for one job; one may come later for a slider alone, on top of the wand.
- **Whites and Blacks set from Dynamic range's white and black point:** Tones' answer depending on another tool's values and method.
- **Values rounded to the sliders' 0.01 EV:** a rule of its own beside Fit zones', which writes unrounded values.
- **Unchecked in the Toolbar's list by default:** Tones is part of the starting point the Toolbar gives, Exposure's middle and Dynamic range's ends with its range between.

## Consequences

- **Decision 131** gives Tones its auto adjust here; its "No Auto" is gone. **Decision 143** gains `AutoAdjust::Compute`, the later variant it left for the tools that need it.
- **The docs:** [tools/tones.md](../tools/tones.md), its Auto adjust and its two invariant rows; [tools/README.md](../tools/README.md), Tones' row and rule 10; [gui.md](../gui.md), the Toolbar's Auto adjust and the Photo menu's Auto adjust ▸; [roadmap.md](../roadmap.md), the five steps.
- **The code, built:** `AutoAdjust::Compute` (`apertrust-tools`); a `Compute` entry in `Command::AutoAdjust`'s run (`session/auto_adjust.rs`, the engine). **Planned:** the readout `guide_histogram` (`apertrust-op-tones`); Tones' compute `fit_to_photo` and `apply` (`crates/tools/src/processing/tones.rs`); `tool-tones-auto_adjust` in the four languages.
