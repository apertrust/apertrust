# Levels

## In short

Levels is the tool `levels` (decisions 135, 136, 150 and 151), version 1. It is darktable's rgb levels in the first pass (decision 2), a darktable tool with a page of Apertrust's own (decision 131). The person uses it to set the black, grey and white input levels of the light, on luma and on each colour channel. The tool works on layers and has no Auto. It is switched (decisions 32 and 115). The wireframe's board draws it (Simple tools · 10 · Levels).

### What the tool does

- **Four tabs, applied at once:** Luma, Red, Green and Blue. darktable's Mode choice goes. Each tab is one row, a graph with three handles (black, grey and white) over the channel's histogram. The handles are the controls, so there are no slider rows ([The graph](#the-graph)).
- **Two instances of one operation.** The tool drives up to two instances of `rgblevels` ([../ports/rgblevels.md](../ports/rgblevels.md)): instance 0 for Luma (darktable's linked channels, preserve colours luminance), and instance 1 for Red, Green and Blue together (independent channels). The person sees one tool, never its instances (decisions 140 and 150).
- **Under the graph,** the Black, Grey and White pickers, and Fit to photo with two area pickers ([The pickers](#the-pickers)).
- **Options,** an options group, closed and last on every tab, holds Works on (decision 151): Captured light, the default, at darktable's place, working 43, before the tone mapper; or Final tones, right after the tone mapper, at working 46.3 ([Options](#options)).
- **The tab** is Adjust in both built-in workspaces, after Haze Removal and before Curves (decisions 38 and 96).
- **A dot after a tab's name** shows its levels are off the defaults. Preserve colours changed alone shows none.

### The controls and their parameters

| Control id | Kind and range | Default | Parameter owned |
| --- | --- | --- | --- |
| `luma_black`, `luma_grey`, `luma_white` | Number, 0 to 1, step 0.02 | 0, 0.5 and 1 | instance 0's `levels_0_black`, `_grey` and `_white` |
| `red_black` … `red_white` | as Luma's | as Luma's | instance 1's `levels_0_*` |
| `green_black` … `green_white` | as Luma's | as Luma's | instance 1's `levels_1_*` |
| `blue_black` … `blue_white` | as Luma's | as Luma's | instance 1's `levels_2_*` |
| `works_on` | Choice: `captured_light`, `final_tones` | `captured_light` | none: the slot of both instances, working 43 or 46.3 |
| `preserve_colours` | Choice: `none`, `luminance`, `max_rgb`, `average_rgb`, `sum_rgb`, `norm_rgb`, `basic_power`; no row (decision 126) | `luminance` | instance 0's `preserve_colors` |

- The binding fixes instance 0 linked and instance 1 independent (`autoscale`).
- A script sends `SetControl { tool: "levels", control: "luma_grey", value: 0.4 }`, and `apertrust-cli edit --set levels.works_on=final_tones` sets Works on.

### Rules a change keeps

- **Off is a no-op.** Levels is off on a new photo, as darktable's rgb levels is. Any control written turns it on, until `Enable` turns it off, keeping its values, or its reset turns it off and clears them.
- **At its defaults it runs no instance,** Luma's included (decision 150), so it renders as no edit. Each instance runs only while one of its values is off darktable's defaults (black 0, grey 0.5, white 1). Luma's instance also runs while Preserve colours is off luminance. Rows L0 and L3 of the [invariants](#invariants) hold this.
- **Grey stays between black and white,** as darktable's handles keep it. The follow writes hold black at most white less 0.1, white at least black plus 0.1, and grey at least 0.05 from each. A drag keeps grey's share between them, as darktable's does (`levels::moved`). Row L4 holds this.
- **Values from darktable keep what darktable stored,** grey closer than 0.05 to black or white included. `unbind` refuses a level below 0 or above 1.
- **Pickers follow darktable's rule** (`color_picker_apply`), each reading the shown tab's channel at that tab's instance. A reading equal to the tab's last one writes nothing. Row L6 holds this.
- **Where no instance runs,** the histogram and the pickers read where `rgblevels` would run, at the slot Works on chooses (rows L7 and L8).
- **One owner per parameter** (decisions 4, 28 and 29). The tool owns all of `rgblevels`' parameters.

### Built and planned

- **Built:** the four tabs over two instances, the follow writes, the dot, Preserve colours kept with no row, the mapping table, each tab's graph and histogram, the pickers and Fit to photo, Works on, and rows L0 to L8.
- **Planned:** the import of darktable's edits (decision 51), with `rgblevels`' decoder of darktable's values; a second instance of the same setup waits for layers (decision 34, Phase 4). See [Phases](#phases) and [darktable's edits](#darktables-edits).

### Where the code and tests are

- `crates/tools/src/processing/levels.rs`: the definition, the binding and `levels::moved`. Its tests are in `crates/tools/src/processing/levels/tests.rs`.
- `crates/tools/tests/levels.rs`: the invariant rows, as the tests `l0_…` to `l8_…`.
- The operation: `crates/op/rgblevels`, specified in [../ports/rgblevels.md](../ports/rgblevels.md).
- The graph is `Widget::Levels` (`LevelsGraph` in `apertrust-ui`). The app draws the page from the definition ([gui.md](../gui.md)). How a tool's rows work is in [README.md](README.md).

### Checking a change

- `cargo test -p apertrust-tools --test levels` runs the rows. L0 to L4 and L6 to L8 run on CI's software GPUs. The corpus rows run with `APERTRUST_RAW_CORPUS` and are `#[ignore]`d.
- `cargo run --release -p apertrust-golden -- run levels-tabs` checks the three tabs together against darktable-cli. The other cases are `rgblevels`, `rgblevels-independent` and `levels-final-tones`, with `rgblevels-none`, `-max`, `-average`, `-sum`, `-norm` and `-power` for Preserve colours.

## Details

### Status

Tool `levels` (decisions 135, 136, 150 and 151), version 1. It works on layers and has no Auto.

It is darktable's rgb levels in the first pass (decision 2), a darktable tool with a page of Apertrust's own (decision 131). It has four tabs: Luma, Red, Green and Blue. Their levels all apply at once, so darktable's Mode choice goes ([The page](#the-page)). Its processing and stored values are darktable's, instance by instance. The wireframe's board draws it (Simple tools · 10 · Levels).

It drives up to two instances of one operation, `rgblevels` ([../ports/rgblevels.md](../ports/rgblevels.md)): 0 Luma's, then 1 for Red, Green and Blue together (decisions 140 and 150). Its Works on chooses their place (decision 151; [Options](#options)):

- **Captured light:** darktable's place, working 43, after Curves' and before the tone mapper (decision 22).
- **Final tones:** right after the tone mapper, at the operation's second slot, working 46.3.

Users see one tool, never its instances.

**Status:** built:

- the four tabs over two instances;
- their levels with grey held between black and white;
- the dot on a tab off its defaults;
- Preserve colours kept with no row;
- the mapping table;
- each tab's graph with its three handles and its histogram;
- the Black, Grey and White pickers and Fit to photo;
- Options, an options group holding Works on, Captured light or Final tones.

Planned: the import of darktable's edits (decision 51), with `rgblevels`' decoder of darktable's values.

- Its tab is Adjust in both built-in workspaces, after Haze Removal and before Curves (decisions 38 and 96).
- A tolerance marked proposed is open.
- Measures and test images are in [README.md](README.md).

**Switched** (decisions 32 and 115; [README.md](README.md), rule 4). darktable leaves rgb levels off on a new photo, so Levels is off until a control is written, then on until `Enable` turns it off, keeping its values, or its reset turns it off and clears them. On with every value at its default, it runs no instance, Luma's included (decision 150). So it renders as no edit. darktable's module turned on at its defaults blackens a pixel whose norm is 0 or less and rounds the darkest values to its table. Levels leaves them ([rgblevels](../ports/rgblevels.md#tool-binding-notes)).

### The page

#### The tabs

**Luma, Red, Green and Blue.** Every tab applies at once, in that order. Each tab is one of darktable's `rgblevels` setups:

| Tab | darktable | Instance |
| --- | --- | --- |
| Luma | RGB, linked channels; preserve colors: luminance | 0 |
| Red, Green, Blue | RGB, independent channels: R, G, B | 1 |

- **Each instance runs only while one of its values is off darktable's defaults** (decision 150): Luma's while one of its levels is, or Preserve colours is off luminance; Red, Green and Blue's while one of their nine levels is. darktable's defaults are black 0, grey 0.5 and white 1.
- **A tab whose levels are off the defaults shows a dot** after its name (`ProcessingTool::tab_set`); Preserve colours changed alone shows none.
- **Each tab is one row, the graph** ([The graph](#the-graph)), with no slider rows: the handles are the controls. The levels are also set by `SetControl` and the CLI's `--set`.

#### The levels

- **Black, grey and white** are darktable's `levels[c][0..2]`, as darktable stores them, from 0 to 1: the input that becomes black, the one that becomes middle grey, and the one that becomes white.
- **Grey stays between black and white,** as darktable's handles keep it (`_rgblevels_move_handle`, `rgblevels.c`). The tool's follow writes (`ProcessingTool::follow`) hold the level written within 0 to 1, black at most white less 0.1 and white at least black plus 0.1, and grey at least 0.05 from each. Grey, which a black or white written past it pushes, moves with them. A level written past its bound is held at it (`levels::held`).
- **A drag keeps grey's place** between black and white as either moves, from where the drag starts, as darktable's does (`_rgblevels_move_handle`): `levels::moved` applies darktable's rule to the handle's target and the share the drag captured, with darktable's gaps. The follow writes stay as they are for `SetControl` and `--set`, which have no drag to keep a share from; a level written alone is held between its neighbours.
- **Values imported** from darktable keep what darktable stored, grey closer than 0.05 to black or white included. A level below 0 or above 1, which darktable's pickers can store, is refused by `unbind` (`Unbound`, decision 51), since the levels hold 0 to 1.

#### The graph

`Widget::Levels`, a custom row of the tab's three levels, black, grey and white, in that order (`LevelsGraph` in `apertrust-ui`): darktable's rgb levels widget as the board draws it, a plot 96 points tall.

- **Drawing:** a sunken plot with a grid at quarters, the histogram behind it, black, grey and white as vertical lines, each with a handle under the plot in its tone, a triangle as darktable's. The handle chosen or dragged is drawn larger and edged in the accent, its value in percent at the plot's top right. The row is the page's full width, the end handles overflowing the plot a few points.
- **The histogram behind the graph,** as darktable draws it (`rgblevels.c:457-495`). It is `rgblevels`' `input_histogram` readout, one reading at the tool's input, as darktable counts its module's input (decisions 19 and 140): the input of the first instance planned.
  - The readout has histograms of 256 bins of red, green, blue and luminance, the working space's, as Luma's instance preserves it.
  - Each value falls in darktable's bin `(int)(255 v)` clamped to 0 to 255. Bin k is drawn from k / 256 to (k + 1) / 256, as Curves draws its own, so the last bin, what reaches 1, ends at the right edge.
  - The app asks for it once, the same on every tab, while the section is open ([engine.md](../engine.md#readouts)).
  - Each tab draws the channel its levels act on: luminance in grey on Luma, red, green or blue in its colour on its own tab (`levels::histogram`).
  - Every tab is drawn on one scale: the Scopes' histogram's peak of the four channels, the tallest bin but the ends, or the taller end where a channel has pixels only there. The scale is linear or logarithmic as the Scopes' histogram is, as darktable's graph follows its histogram's. So a channel keeps its height whatever the tab.
  - There is none while Levels is off.
- **Where no instance runs.** At its defaults Levels plans no instance (decision 150). So the viewport's plan counts the readout where `rgblevels` would run: after the first operation it runs past `rgblevels`' place, the slot Works on chooses (decision 151).
  - The count is from that operation's input, the place its pickers read (`place` in `session/pickers.rs`, in the edit's order, `edit::Bound::order`).
  - It uses `rgblevels`' own kernel and the name and key of its instance 0.
  - So moving a Luma level, which plans instance 0 at that place, counts nothing again. Moving a Red, Green or Blue level plans instance 1 there, which counts once more.
- **Dragging** a handle moves it to the pointer with the offset where it was grabbed; a press near no handle chooses and moves the nearest. Black and white carry grey with them in proportion; grey stays between them. One drag is one history step, the controls written as it goes and the step closed on release.
- **Keys:** the handle chosen is the one with focus; the arrows move it a step of the control, 0.02, Shift ten times, Ctrl a tenth (Option on the Mac), as a slider's. A key moves grey with black or white as a drag does.
- **A double-click** resets the tab's three levels to darktable's defaults, one step, as darktable's does.
- **Screen readers:** the plot is a group named by the tool and the tab ("Levels, Luma"); each handle is a slider ("Luma black") in percent, with AccessKit's step and set actions, reachable by Tab.
- **Where it sits:** the component reports where a handle was put and the share it keeps (`LevelsAction`); `levels::moved` in `apertrust-tools` makes the three levels, and the app writes them as controls, the handle first and grey after it, so the follow writes hold the new neighbours.

#### The pickers

Under the graph, two lines of `Row::Line` (decision 107), as the board draws them. Every picker reads the shown tab's channel at that tab's instance (decision 140): its own channel on Red, Green and Blue, luminance on Luma (`Space::Tone`; [pickers.md](../pickers.md#the-first-passs-pickers)). A pick writes the tab's levels as one history step; the first pick on a photo with Levels off turns it on, a step of its own, as any first write does.

- **Black, Grey and White,** a line of `LineStart::Spread`, each its word then its pipette across the line's width, point pickers (decision 105): a click sets the level and a drag moves it. A pick is darktable's rule (`color_picker_apply`, `rgblevels.c:774-838`):
  - black takes the reading unless it is above grey, then grey less `FLT_EPSILON`;
  - grey takes it only between black and white, otherwise it is left;
  - white takes it unless it is below grey, then grey plus `FLT_EPSILON`.

  A reading equal to the last one picked on the same tab writes nothing. Another tab's reads its own channel, so Grey on Green at the patch just picked on Red sets Green's grey. A level is held within 0 to 1. A pick keeps darktable's gaps, so it may leave grey nearer black or white than the handles and follow writes allow (L4 holds the follow writes; L6 the picks).
- **Fit to photo,** a line with its label then two area pickers at its end: Fit to an area (the area icon), darktable's auto region, and Whole photo (a wand icon button, its name in the tooltip), its auto, a one-shot pick over the whole photo that leaves no picker on (`Picker::once`, decision 107). Both set black to the darkest value and white to the brightest in the tab's channel, clamped to 0 to 1, and grey halfway between (`_auto_levels`, `rgblevels.c`), one history step. A region whose brightest value is not above its darkest writes nothing.
- **Where the instance does not run.** At its defaults a tab plans no instance (decision 150). So the engine reads a pick where `rgblevels` would run: at working 43 before the tone mapper, or at 46.3 right after it on Final tones (decision 151). No instance of it is planned (`place` in `session/pickers.rs`, in the edit's order, `edit::Bound::order`).

**Differences from darktable:**

- **The histogram:** darktable's linked setup draws red, green and blue overlaid, scaled to the tallest bin of the three, and its independent setup the channel, scaled to its own tallest bin; Luma draws luminance, what its levels act on, and every tab one scale, the Scopes' peak over the four channels.
- darktable reads the first channel for every tab. The tabs here read their own channel, luminance on Luma, which is what their graph and levels act on. darktable's one last reading (`last_picked_color`) is compared within the tab it was picked on.
- Luma reads luminance whatever Preserve colours holds, since Preserve colours has no row.
- darktable's auto levels skips samples below 0, so its black is the smallest non-negative sample, and a region of only negative samples gives black 1 and white 0. The picker's reduction gives the minimum and maximum of every sample, so a region with any negative sample fits black at 0 (the minimum clamped), and one with only negative samples, white at 0 too, writes nothing.
- A Fit whose maximum is not above its minimum writes nothing; darktable writes the equal levels.
- Moving a handle does not forget the last reading (`last_picked_color = -1`); picking again the same value after a move writes nothing.

#### Options

An options group (decision 100), closed and last under Fit to photo on every tab, one row, Works on (decision 151). It keeps the title Options, as Curves' does, darktable's rgb levels having no such section.

- **Works on**, a drop-down: Captured light, the default, before Dynamic Range at darktable's place, working 43, or Final tones, right after Dynamic Range, at `rgblevels`' second slot, working 46.3, after Curves' second (46.2).
  - Both instances move together, and a change rebuilds the plan.
  - Wherever they run, the histogram reads at the tool's input and each picker at its tab's instance's input, where it runs or would run. So on Final tones the histogram resembles Scopes'.
  - The header's tooltip says Works on · The light as captured or The finished picture, as the row chooses.
  - Its ids and options are Curves' (`levels::WORKS_ON`, `levels::PLACES`, Curves' own), its words Curves' but naming rgb levels, each option with its own tooltip in the list:
  - the row: "What the tool works on: the light the camera captured, before Dynamic Range, or the final tones you see, after it."
  - Captured light: "Before Dynamic Range, on the light as captured; highlights above the graph's top continue the curve. As darktable places rgb levels."
  - Final tones: "After Dynamic Range, on the tones the screen shows; the histogram then resembles Scopes'."
- **Choosing a place** is a control's change: it turns Levels on, as any does (decision 115), and on at every level's default it still plans no instance, so the photo stays as it was. A place switched while the tool stays off, by a paste or a preset's values, changes nothing.

#### Left out

- **darktable's Mode:** the tabs replace it.
- **Preserve colours' row:** Luma is luminance. An edit holding another of darktable's seven options, none included, keeps it and renders the same, with no control: `preserve_colours` is kept with no row (decision 126).

### Controls

The ids follow the labels (decision 136); a label repeated on several tabs takes the control's full name, the name its action and tooltip show (rule 5): "Luma black", "Red grey". The operation's parameters keep darktable's names (`--param` and the port spec).

| Control | Row | Kind and range | Default | Binds |
| --- | --- | --- | --- | --- |
| `luma_black`, `luma_grey`, `luma_white` | Luma's handles | Number, 0 to 1, step 0.02, darktable's shortcut step | 0, 0.5 and 1 | instance 0's `levels_0_black`, `_grey` and `_white` |
| `red_black` … `red_white` | Red's handles | As Luma's | As Luma's | instance 1's `levels_0_*` |
| `green_black` … `green_white` | Green's handles | As Luma's | As Luma's | instance 1's `levels_1_*` |
| `blue_black` … `blue_white` | Blue's handles | As Luma's | As Luma's | instance 1's `levels_2_*` |
| `works_on` | Works on, in the Options group, on every tab (decision 151) | Choice: `captured_light`, `final_tones` | `captured_light` | no parameter: the slot of both instances, working 43 or 46.3 |
| `preserve_colours` | None (decision 126) | Choice: `none`, `luminance`, `max_rgb`, `average_rgb`, `sum_rgb`, `norm_rgb`, `basic_power` | `luminance` | instance 0's `preserve_colors` |

- **Fixed by the binding:** instance 0 linked, instance 1 independent (`autoscale`).
- **Not kept:** the values a setup never reads, which render nothing (decision 51): a linked instance's green and blue levels, and the independent instance's preserve colours. The binding writes darktable's defaults there.
- **The binding** passes each level unchanged and binds every value of an instance while one of them is off its default, so Luma's levels at their defaults keep a Preserve colours changed alone.
- **From scripts:** `SetControl`, such as `{ tool: "levels", control: "luma_grey", value: 0.4 }`, with the follow writes the session adds; `--set levels.works_on=final_tones` from the CLI.

#### Sliders against darktable

Audited against darktable's `src/iop/rgblevels.c` ([README.md](README.md), Sliders against darktable). Its `gui_init` draws the graph, the Mode and Preserve colors lists, three pickers and the auto buttons, and no slider. Levels has none either: the graph's handles are the controls, and a test in the tool's source holds each tab to that one row.

### darktable's edits

A darktable edit's `rgblevels` instances import into Levels' tabs (decision 51), each by its setup, once `rgblevels`' decoder of darktable's values is built:

| darktable instance | Tab |
| --- | --- |
| Linked channels, preserve colours luminance, none, or max, average, sum, norm or basic power RGB | Luma, the preserve colours choice kept with no row |
| Independent channels | Red, Green and Blue |

- **The first instance of each setup** imports, in the edit's pipe order, with its levels.
- **A second instance of the same setup** waits for layers (decision 34, Phase 4).
- **An instance at darktable's defaults** imports as its tab at the defaults, which Levels does not run.
- **Its place in the edit's `iop_order_list`** sets Works on: Final tones where rgb levels runs after the tone mapper, Captured light otherwise (decision 151).
- **The values a setup never reads** are not kept ([Controls](#controls)); the round trip compares the values it reads (`check::round_trip`), each golden case's instances among them.

### Main controls

The four tabs' graphs with the Black, Grey and White pickers under them, and Fit to photo (decision 152; [README](README.md#the-rules), rule 16): every row but Options, an options group, which More (1) shows.

### Invariants

Every row reads the frame, colorout's output before it is rounded to 8 bits; synthetic images enter after demosaic, already in the working space. L0 to L2 are every switched tool's rows; L3, L4 and L6 to L8 Levels' own. Rows measured so far are in [Results](#results).

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| L0 | Off; every value at its default | Off untouched, kept, or turned off holding values; on with each value written at its default, alone and all together | `bind`; the plan's instances and cache keys; the frame | Instances, keys and frames as with no edit, `rgblevels` planned in neither; the defaults made explicit bind `rgblevels`' own | Exact | Ramp, sweep, the small raw through the export and the viewport; every corpus raw |
| L1 | A control moved and reset | Luma's black, grey and white, Red's white, Green's grey, Blue's black, and three tabs at once | Frame | Each move changes the frame; reset control by control, as no edit, the tool still on; the tool reset, as no edit | Exact | Sweep; the small raw through the viewport; the 90D |
| L2 | The order controls were set in | Three pairs, two on one tab and two across instances | Frame | The same whichever was set first | Exact | Sweep; the 90D |
| L3 | Which instances run | Each level moved alone and written at its default; each Preserve colours option alone; Luma's and Blue's together; Preserve colours with Green's | The plan's `rgblevels` instances | Instance 0 only with one of Luma's values off its default, Preserve colours included; 1 only with one of Red, Green and Blue's levels off its default | Exact | CPU |
| L4 | Grey between black and white | Each level written to 0, 0.05, 0.2, 0.45, 0.5, 0.55, 0.8, 0.95 and 1 over a grid of starting levels, on each tab, through the session; the graph's moves, a handle then grey, from the same starts | The stored levels | Each within 0 to 1; white at least black plus 0.1; grey at least 0.05 from each; the written level where it was put, or at its bound; after a graph move, the levels `levels::moved` makes, darktable's rule | Exact | CPU |
| L5 | Every tab at once | Luma's levels and Red, Green and Blue's together | Frame | As darktable's two rgb levels instances set up the same way, linked then independent | `Tolerance::DARKTABLE` | mire1.cr2 (`levels-tabs`) |
| L6 | A pick | Black, Grey and White on each tab, over starting levels and readings below, at, inside and past the others; both Fits over ranges; a reading repeated on its tab and on another; a picker the tool does not declare | The levels a pick writes, through the tool's `pick` and the session | darktable's rule restated: each level within 0 to 1, in order, a level where the rule puts it, a reading repeated on its tab or a fit of no range writing nothing, one repeated on another tab that tab's pick; a Fit's black and white the range clamped and grey halfway; what a pick stores `rgblevels::prepare` takes; a pick on a tab that plans no instance read where `rgblevels` would run | Exact | CPU |
| L7 | The histogram | Greys at each bin's centre, colours, values at and past 0 and 1, on the linked and the independent setup; the tool on at its defaults, then a level moved, then off | The readout's counts and key, through the pipeline and the session | Each value in darktable's bin of each channel, luminance with the working space's row; one reading at the tool's input whatever the tab; with no instance planned, counted where `rgblevels` would run, with the counts and key of its own; none while the tool is off | Exact | Synthetic; the small raw through the viewport |
| L8 | `works_on` | Captured light, chosen and left at its default; Final tones; each with Luma's levels moved, Red's, and Luma's and Blue's; Final tones at every level's default; the tool off holding them; switched while the tool stays off, as a paste of its values does | The plan's instances, their slots and order; the frame; the histogram and the pickers through the session | Captured light: the instances, slots and frame of the edit before Works on. Final tones: every instance planned at working 46.3, right after the tone mapper, in their numbers' order; at every default none, as no edit. Off: a no-op in either place. Switched while the tool stays off: the plan and frame unchanged. Choosing Works on in the row, as any control, turns the tool on. The histogram and each picker read where the instances run or would run | Exact | Sweep; the small raw through the viewport |

### Results

L0 to L4 and L6 to L8 run on CI's software GPUs and on the Apple M4 (Metal); L5 on the Apple M4 against darktable's macOS build of the reference release. The corpus rows are not run yet.

| Row | Result |
| --- | --- |
| L0 | Holds, exactly. Off, untouched, kept or holding values, and on at every default, frames as no edit on the ramp, the sweep and the small raw through the export and the viewport, each on one pipeline that `rgblevels` joins and leaves on the way; `rgblevels` planned in none of them. The defaults made explicit bind `rgblevels`' own |
| L1 | Holds, exactly, on the sweep through the export and the small raw through the viewport |
| L2 | Holds, exactly, on the sweep |
| L3 | Holds, exactly |
| L4 | Holds over 2,700 moves, and the graph's moves land where darktable's drag keeps them |
| L5 | Holds: `levels-tabs`, a mean ΔE2000 of 0.0047, p95 0.021 and a max of 0.080, no pixel over 2.3. Each tab alone, darktable's rgb levels set up as it: Luma, `rgblevels` (test 0054), 0.0010 and 0.029; Red, Green and Blue, `rgblevels-independent` (test 0055), 0.0016 and 0.018 ([the port's results](../ports/rgblevels.md#results)). Each case's instances come back from Levels' `unbind` then `bind` (`each_rgblevels_case_is_what_levels_binds`), every way of preserving colours among them, so the cases' ΔE is Levels' |
| L6 | Holds: each picker on each tab over every reading of the table, both Fits, and the session's reads of Luma, Red and Blue with no instance planned |
| L7 | Holds, exactly: every bin of the four channels on both setups, the hosted readout's counts and key equal to `rgblevels`' own (`crates/engine/src/pipeline/readouts/tests/rgblevels_histograms.rs`); the session's reading on at the defaults, kept when Luma's instance starts to run, none when off (`levels_histogram_is_read_where_rgblevels_would_run`); each tab's channel on one scale (`crates/app/src/tests/levels_histogram.rs`) |
| L8 | Holds, exactly, on the sweep through the export pipe: Captured light plans and renders as the edit with no Works on; Final tones plans every instance at working 46.3, after AgX and before output colour, moved levels rendering another frame there, and at every default none, as no edit; off, the plan and the frame are no edit's in either place; switched while the tool stays off, by `Edit::set_tool` as a paste does, neither changes (`l8_*`, `crates/tools/tests/levels.rs`). An instance at the second slot counts its input there, AgX's output (`an_instance_at_its_second_slot_counts_its_input_there`, `rgblevels_histograms.rs`); through the session, with no instance planned, the histogram is counted after the tone mapper and kept when Luma's instance starts to run there (`levels_histogram_is_read_where_works_on_places_rgblevels`), and Black on Luma reads AgX's output, as Curves' Luma picker reads it there (`levels_pickers_read_where_works_on_places_the_instances`, `crates/engine/src/session/tests/levels_pickers.rs`). Against darktable's rgb levels after AgX (`levels-final-tones`, [the port spec](../ports/rgblevels.md#results)), within `Tolerance::DARKTABLE`: a mean ΔE2000 of 0.0009 and a max of 0.025, no pixel over 2.3 |

### Phases

- **Built:**
  - Levels, its four tabs over two instances (decision 150), the follow writes, the dot, Preserve colours kept with no row and its mapping table;
  - each tab's graph with its three handles and its histogram, the Black, Grey and White pickers and Fit to photo;
  - Works on, Captured light or Final tones (decision 151; [Options](#options)), with the golden case `levels-final-tones`, rendered by darktable with an `iop_order_list` placing rgb levels after AgX;
  - rows L0 to L8 ([Results](#results)).
- **Planned:** `rgblevels`' decoder of darktable's values and the import of darktable's edits (decision 51), the module's place in the edit's `iop_order_list` setting Works on.
