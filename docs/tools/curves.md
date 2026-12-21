# Curves

## In short

### What the tool is

Curves is the tool `curves` (decisions 135, 136 and 140), version 1. It works on layers and has no Auto. It is darktable's rgb curve in the first pass (decision 2), with a page of Apertrust's own (decision 131): five tabs, Luma, RGB, Red, Green and Blue, whose curves all apply at once. So darktable's Mode choice goes ([Status](#status)). Its processing and stored values are darktable's, instance by instance.

- **The operation** is `rgbcurve` ([../ports/rgbcurve.md](../ports/rgbcurve.md)), run as up to three instances: 0 for Luma's, 1 for RGB's, then 2 for Red, Green and Blue together (decision 140). The person sees one tool, never its instances.
- **Where it runs:** at darktable's place, working 42, before Levels' rgb levels and the tone mapper (decision 22), or right after the tone mapper, at its second slot, working 46.2, as its Works on chooses (decision 151).
- **Where it is shown:** the Adjust tab in both built-in workspaces, after Levels and before Colour balance (decisions 38 and 96).
- **Switched** (decisions 32 and 115): darktable leaves rgb curve off on a new photo, so Curves is off until a control is written. Then it is on until `Enable` turns it off, keeping its values, or its reset turns it off and clears them.
- **On at its defaults,** with every curve straight, it runs Luma's instance at `rgbcurve`'s own defaults and nothing else (decision 140). A tool that is off leaves the photo untouched, and one turned on renders as darktable's module turned on.

### The five curves and their controls

Each tab is one of darktable's `rgbcurve` setups ([The tabs](#the-tabs)):

| Tab | darktable | Instance |
| --- | --- | --- |
| Luma | RGB, linked channels; preserve colors: luminance | 0 |
| RGB | RGB, linked channels; preserve colors: none | 1 |
| Red, Green, Blue | RGB, independent channels: R, G, B | 2 |

The controls, in full in [Controls](#controls) (the ids follow the labels, decision 136):

| Control id | Row | Range or choices | Default | Binds |
| --- | --- | --- | --- | --- |
| `luma`, `rgb` | Luma's and RGB's curve | points, `x,y` pairs from 0 to 1, 2 to 20 of them, 0.0025 or more apart in x | (0, 0) and (1, 1) | instance 0's and instance 1's curve 0 |
| `red`, `green`, `blue` | Each tab's curve | as `luma` | as `luma` | instance 2's curves 0, 1 and 2 |
| `luma_curve_shape`, `rgb_curve_shape`, `red_curve_shape`, `green_curve_shape`, `blue_curve_shape` | Each tab's Curve shape | `smooth`, `balanced`, `no_overshoot` | `no_overshoot` | the instance's `curve_type` |
| `luma_middle_grey_in_centre`, `rgb_middle_grey_in_centre`, `channels_middle_grey_in_centre` | Middle grey in the centre, one for Red, Green and Blue | on or off | off | the instance's `compensate_middle_grey` |
| `works_on` | Works on, first in the Options group | `captured_light`, `final_tones` | `captured_light` | no parameter: the slot of all three instances |
| `preserve_colours` | none (decision 126) | `luminance`, `max_rgb`, `average_rgb`, `sum_rgb`, `norm_rgb`, `basic_power` | `luminance` | instance 0's `preserve_colors` |

- **Under each curve** are two pickers, Point and Area (`point` and `area`), and the Input and Output readout. The Options group is closed and last on every tab ([Under the curve](#under-the-curve)).
- **Main controls:** the five curves with the readout, Point and Area under them. More (1) holds Options ([Main controls](#main-controls)).
- **Presets:** darktable's ten, built in. A preset sets the Luma tab, and the other tabs go straight ([Presets](#presets)).
- **From scripts:** `SetControl` with the whole list, ends included, such as `{ tool: "curves", control: "luma", value: [[0, 0], [0.25, 0.2], [0.75, 0.8], [1, 1]] }`.

### Rules a change keeps

- **Off is a no-op** (T0). At the defaults, with every curve straight, instances, keys and frames are as on at darktable's defaults, `rgbcurve`'s instance 0 at its own defaults and no other.
- **Luma's instance runs while the tool is on.** RGB's and Red, Green and Blue's run only while one of their values is off darktable's defaults (decision 140, T23). That means a curve off the straight line, or a Curve shape or Middle grey in the centre changed. A curve is straight while it is the identity.
- **A straight curve in a channel setup is not a no-op:** RGB's and Red, Green and Blue's instances turn negative channels to 0, as darktable's do. So such an instance that starts or stops running changes only pixels with a negative channel.
- **A tab whose curve is off the straight line shows a dot** after its name (`ProcessingTool::tab_set`). A Curve shape or Middle grey in the centre changed alone shows none.
- **A curve keeps two to 20 points,** each 0.0025 or more from its neighbours in x. An end is never removed: a double-click, a right-click or Delete on it resets it to its corner (T8, T11).
- **The binding passes each curve's points unchanged** as its instance's nodes (decision 31). Values a setup never reads are not kept, and `preserve_colours` keeps the other five options with no row (decision 126).
- **Turning Middle grey in the centre on or off** moves every point of its instance's curves to the new scale, so the photo does not change (T26). A point the new scale brings within 0.0025 of its neighbour is dropped, which can change it.
- **Works on moves all three instances together,** and a change rebuilds the plan (T30). The histogram reads at the tool's input and each picker at its tab's instance's input.
- **The rendered curve is not the line drawn.** `rgbcurve` runs its interpolation through the linearised nodes, as darktable's render does. The render is held to darktable's (decision 2) ([Results](#results)).
- **The pickers' assisted selection** selects the point within 0.025 of the picked tone, or adds one there. Adding a point reshapes the neighbouring segments by at most 0.063 of the axis (T7).

### Built and planned

- **Built:**
  - The five tabs over three instances, movable ends, the dot on a tab off the straight line, and the Options group with Works on first, Captured light or Final tones.
  - The mapping table, `rgbcurve`'s decoder of darktable's values, and the pickers, Point and Area, with the Input and Output readout and the histograms behind the curve.
  - darktable's presets, built in.
  - Rows T0, T1, T4 to T8, T11, T16, T17 and T21 to T30 ([Results](#results)), and the golden case `curves-final-tones`.
- **Planned:**
  - The import of darktable's edits (decision 51; [darktable's edits](#darktables-edits)).
  - The module's place in the edit's `iop_order_list` setting Works on.
- **Phase 4:** layers, with T20 ([Phases](#phases)).

### Where the code and tests are

- `crates/tools/src/processing/curves.rs`: the tool, with its tests beside it in `curves/tests.rs`.
- `crates/tools/tests/curves.rs`: the rows, one test each, such as `t30_off_is_a_no_op_in_either_place`.
- `crates/op/rgbcurve`: the operation.
- `crates/engine/src/pipeline/readouts/tests/rgbcurve_histograms.rs`, `crates/engine/src/session/tests/readouts.rs` and `crates/app/src/tests/curves_histograms.rs`: the histograms (T28).
- `crates/app/src/presets/tests/builtins.rs`: the presets (T29).

### Checking a change

- `cargo test -p apertrust-tools --test curves` runs the rows, and `cargo test -p apertrust-tools curves` the tests in the tool's source. They run on CI's software GPUs too ([Results](#results)).
- **Where a row fails,** its proposed bound stays in an ignored test while it is open, and CI checks the parts that hold. T4's bound with sum and norm is kept so (decision 30).
- **The golden cases** `curves-luma`, `curves-rgb`, `curves-channels`, `curves-tabs` and `curves-final-tones` check the operation against darktable, as `cargo run --release -p apertrust-golden -- run curves-tabs` does for one ([the port spec](../ports/rgbcurve.md#curves-tabs)).
- **A tolerance marked proposed** is open ([Invariants](#invariants)).

## Details

### Status

Tool `curves` (decisions 135, 136 and 140), version 1. It works on layers and has no Auto.

It is darktable's rgb curve in the first pass (decision 2), a darktable tool with a page of Apertrust's own (decision 131). It has five tabs, Luma, RGB, Red, Green and Blue, whose curves all apply at once, so darktable's Mode choice goes ([The page](#the-page)). Its processing and stored values are darktable's, instance by instance. The wireframe's board draws it (Simple tools · 8 · Curves).

It drives up to three instances of one operation, `rgbcurve` ([../ports/rgbcurve.md](../ports/rgbcurve.md)). They run at darktable's place, working 42, before Levels' rgb levels and the tone mapper (decision 22), or right after the tone mapper, at its second slot, working 46.2, as its Works on chooses (decision 151; [Options](#options)). The instances are 0 for Luma's, 1 for RGB's, then 2 for Red, Green and Blue together (decision 140). Users see one tool, never its instances.

**Status:** built:

- The five tabs over three instances, movable ends, and the dot on a tab off the straight line.
- The Options, an options group with Works on first, Captured light or Final tones.
- The mapping table and `rgbcurve`'s decoder of darktable's values.
- The pickers, Point and Area, under the curve, each reading the tab shown and marking its reading on the curve, and the Input and Output readout.
- The histograms behind the curve.
- darktable's presets, built in ([Presets](#presets)).

Planned: the import of darktable's edits (decision 51).

- Its tab is Adjust in both built-in workspaces, after Levels and before Colour balance (decisions 38 and 96).
- A tolerance marked proposed is open.
- Measures and test images are in [README.md](README.md).

**Switched** (decisions 32 and 115; [README.md](README.md), rule 4). darktable leaves rgb curve off on a new photo, so Curves is off until a control is written. Then it is on until `Enable` turns it off, keeping its values, or its reset turns it off and clears them. On with every value at its default, every curve straight, it runs Luma's instance at `rgbcurve`'s own defaults, darktable's new instance, and nothing else (decision 140). So a tool that is off leaves the photo untouched, and one turned on renders as darktable's module turned on.

### The page

#### The tabs

**Luma, RGB, Red, Green and Blue.** Every tab applies at once, in that order. Each tab is one of darktable's `rgbcurve` setups:

| Tab | darktable | Instance |
| --- | --- | --- |
| Luma | RGB, linked channels; preserve colors: luminance | 0 |
| RGB | RGB, linked channels; preserve colors: none | 1 |
| Red, Green, Blue | RGB, independent channels: R, G, B | 2 |

- **Luma's instance runs while the tool is on; RGB's and Red, Green and Blue's only while one of their values is off darktable's defaults** (decision 140): a curve off the straight line, a Curve shape or their Middle grey in the centre changed. A curve is straight while it is the identity: its first point at (0, 0) and every point on the diagonal, x equal to y. Red, Green and Blue's instance runs while any of the three tabs is off its defaults.
- **A straight curve in a channel setup is not a no-op:** RGB's and Red, Green and Blue's instances turn negative channels to 0 (the port's [identity curve](../ports/rgbcurve.md#tool-binding-notes)), as darktable's do. So such an instance that starts or stops running with a straight curve, by its Curve shape or Middle grey in the centre, changes only pixels with a negative channel.
- **A tab whose curve is off the straight line shows a dot** after its name (`ProcessingTool::tab_set`); a Curve shape or Middle grey in the centre changed alone shows none.

#### The graph

- **Movable ends at the very corners** (decision 31). Each curve starts with two points, at (0, 0) and (1, 1), stored like the rest and movable like the rest, as darktable's nodes are.
- **Points:** 2 to 20 a curve, `rgbcurve`'s nodes, each 0.0025 or more from its neighbours in x, darktable's `DT_IOP_RGBCURVE_MIN_X_DISTANCE`.
- **Gestures** are the Curve widget's ([gui.md](../gui.md#the-curve)): press on the curve to add a point, drag to move one, double-click, right-click or Delete to remove one, Shift+Delete to reset the curve to its two points at the corners.
  - **An end is never removed:** a double-click, a right-click or Delete on it resets it to its corner, as darktable's right-click on an end node does (`rgbcurve.c:1406-1416`). So a curve always keeps two points.
  - **A point let go on an end point, or within a thousandth of the plot's width of it, or past it, is removed** on release, as it would only sit beside the end. While the button is down it moves as usual.
- **What it draws** is darktable's graph (`rgbcurve.c`, `minmax_curve` over `curve_nodes`; decision 31), through `ProcessingTool::curve`, on the axes the tab's Middle grey in the centre sets. Past the last point it goes on by the power law fitted to the curve's tail, as darktable's graph draws it (`rgbcurve.c`, `dt_iop_eval_exp`), not by the last segment's cubic, which a cubic spline lets swing away from the point.
- **The histograms behind the curve,** as darktable draws them (`rgbcurve.c:884-926`):
  - **The reading** is `rgbcurve`'s `input_histogram` readout, one reading at the tool's input, as darktable counts its module's input (decisions 19 and 140). It is the input of the first instance planned, Luma's while Curves is on, wherever Works on places it (decision 151).
  - **What it holds:** histograms of 256 bins of red, green, blue and luminance, counted on both of the curves' axes, linear and middle grey compensated, eight in all. The app asks for it once, the same on every tab ([engine.md](../engine.md#readouts)).
  - **What each tab draws** is its channels of it on its own curve's axis, the compensated set while its instance's Middle grey in the centre is on, the linear one while it is off (`curves::histograms`):
    - Luma: luminance, in grey.
    - RGB: luminance in grey, then red, green and blue over it, each in the scopes' colour.
    - Red, Green and Blue: that channel, in its colour.
  - **The colours** are faint, at 0.2 as darktable paints its histograms. The curve, its points and the grid stay over them.
  - **One scale:** every tab draws on the Scopes' histogram's peak, the tallest bin but the two ends where clipped pixels pile up, of every histogram some tab draws reaching the top (`curves::histograms_drawn`). So a channel keeps its height as the tab changes. The scale is the Scopes' histogram's, linear or logarithmic, as darktable's follows its histogram module's, following it at once.
  - **When:** they are drawn only while Curves is on, as darktable draws them only while the module is enabled. Off or untouched, no instance runs and the reading is none.

#### Under the curve

- **The Input and Output readout** for the point under the pointer, or the one selected while the plot has focus or a pick's choice holds; a dash with neither. The labels never move, and the values sit in fixed boxes. In percent to a tenth, "Input 56.0%", on the curve's axes, at the line's start, the pickers at its end (`LineStart::CurveReadout`); it replaces the widget's own readout over the plot.
- **Two pickers, icons only, their names in tooltips:** the two modes of darktable's "show color" picker, Point and Area, each a picker of one kind (decision 105). Only one is on at a time.
  - **Point** reads one spot.
  - **Area** reads a box, at the box's average. Its darkest to brightest tones are shaded on the curve, with a line at the average. They are the minimum and maximum of the tab's tone over the box, which the reduction measures in the tab's tone, as it measures a converted space ([pickers.md](../pickers.md#the-kernel)).
  - **Assisted selection,** Apertrust's own: each picker selects the curve point at the picked tone, or adds one there, ready to drag or nudge with ↑ and ↓. Adding a point reshapes the segments beside it slightly, which is accepted: at most 0.063 of the axis, measured on T4's curves with No overshoot (T7).
    - **Selects** the point within 0.025 of the tone on the axis, the nearest; and where the tone is outside the ends, or the curve holds 20 points, the nearest point.
    - **Adds** one strictly between the ends at the height the curve renders there, so the photo moves the least. With Middle grey in the centre on, `rgbcurve` runs through the nodes made linear, which the line drawn does not (below). So the point may sit a little off the line drawn before it, which then runs through it. On the straight line the curve stays straight.
    - **A drag leaves one point,** where it ends: a pick first takes out the point the last pick added while nothing has moved it, exactly at the last tone and exactly at the curve's height there without it.
      Any later pick does the same, so two clicks on the photo in a row leave one point, the second's; a point added by a pick stays once it is moved.
    - **Turning a picker on** applies its first reading, at the last or default box, as every picker's does (decision 79): it turns Curves on (decision 32) and adds or selects a point there, one history step.
    - **Stays on** while the curve is worked, as darktable's show color is keep-active (`rgbcurve.c:1502`), so a point picked can be dragged with the picker on.
    - **The tab shown** goes with `On` as its channel, and a tab chosen while one is on sends `Channel`. So the next pick reads at the new tab's instance. The mark stays on the curve it was read for until then.
    - **The point chosen** is chosen on the curve, ready for ↑ and ↓ and for Page Up and Page Down once the plot has focus, by a click or Tab. A pick takes no focus: it stays on the photo, where the arrows move the picker's point or area ([pickers.md](../pickers.md), decision 79's keys).
  - **What they read:** on Red, Green and Blue that channel alone; on Luma and RGB the working space's luminance, as darktable's pickers read it in every linked setup. They read at the input of the shown tab's instance, at its place whether or not it runs (decision 140), on the curve's axes.
  - **On:** only the icon turns the accent colour, with no plate behind it.

#### Options

An options group (decision 100), closed and last under the pickers on every tab, three rows, Works on first (decision 151). It keeps the title Options, which is Apertrust's own, darktable's rgb curve having no such section:

| Curves | darktable | Default | Belongs to |
| --- | --- | --- | --- |
| Curve shape: Smooth, Balanced, No overshoot | interpolation method: cubic spline, centripetal spline, monotonic spline | No overshoot (monotonic), darktable's | The tab: each of the five has its own |
| Middle grey in the centre | compensate middle gray | Off, darktable's | The instance: Luma's, RGB's, and one Red, Green and Blue share |

- **Works on** (decision 151), first in the group, a drop-down: Captured light, the default, before Dynamic range at darktable's place, working 42, or Final tones, right after Dynamic range, at `rgbcurve`'s second slot, working 46.2. All three instances move together, and a change rebuilds the plan; wherever they run, the histogram reads at the tool's input and each picker at its tab's instance's input, so on Final tones the histogram resembles Scopes'. The header's tooltip says Works on · The light as captured or The finished picture, as the row chooses. Its tooltips:
  - the row: "What the tool works on: the light the camera captured, before Dynamic range, or the final tones you see, after it."
  - Captured light: "Before Dynamic range, on the light as captured; highlights above the graph's top continue the curve. As darktable places rgb curve."
  - Final tones: "After Dynamic range, on the tones the screen shows; the histogram then resembles Scopes'."
- **Curve shape per tab** keeps every `curve_type` darktable's setups read: a linked instance's first, an independent one's three. darktable's interpolation list writes an instance's three at once; Curves writes the shown tab's.
- **Middle grey in the centre per instance,** as darktable stores `compensate_middle_grey` once an instance. On Red, Green and Blue it is the same row, and the same value, on each tab.
- **Turning Middle grey in the centre on or off** moves every point of its instance's curves to the new scale, as darktable's `gui_changed` does, so the photo does not change: Luma's curve, RGB's, or Red, Green and Blue's three. The ends at 0 and 1 stay exact. A point the new scale brings closer than 0.0025 to the one before it is dropped, where darktable keeps it, since a curve never holds points closer than the gap. It takes a point within 0.0025 of an end, or two points that close, to happen.

#### Left out

- **darktable's Mode:** the tabs replace it.
- **Preserve colours' other five options,** max RGB, average RGB, sum RGB, norm RGB and basic power: Luma is luminance. An edit holding one of them keeps it and renders the same, with no control: `preserve_colours` is kept with no row (decision 126).
- **The "create curve" picker.**

#### Presets

darktable's ten (`init_presets`), built in at the top of the header's presets pull-down (decision 106; `docs/ports/rgbcurve.md`, Presets): contrast compression; linear (gamma 1.0); contrast medium and high, linear and gamma 2.2; non-contrast curves gamma 2.0, gamma 0.5, logarithm base 2 and exponential base 2. Each is darktable's one linked instance preserving colours by luminance, with middle grey compensated, so it is the Luma tab's: its curve, Curve shape and Middle grey in the centre, and preserve colours, read by the tool's own `unbind`. A preset sets the whole tool, as every preset does (decision 106), so the RGB, Red, Green and Blue tabs go straight, at their defaults, and Works on returns to Captured light, darktable's place.

### Controls

The ids follow the labels (decision 136); a label repeated on several tabs takes the control's full name, the name its action and tooltip show (rule 5). The operation's parameters keep darktable's names (`--param` and the port spec).

| Control | Row | Kind and range | Default | Binds |
| --- | --- | --- | --- | --- |
| `luma` | Luma's curve | Curve points, `x,y` pairs from 0 to 1, 2 to 20 of them, x increasing, 0.0025 or more apart | (0, 0) and (1, 1) | instance 0's curve 0 |
| `rgb` | RGB's curve | As `luma` | As `luma` | instance 1's curve 0 |
| `red`, `green`, `blue` | Each tab's curve | As `luma` | As `luma` | instance 2's curves 0, 1 and 2 |
| `luma_curve_shape` | Luma's Curve shape | Choice: `smooth`, `balanced`, `no_overshoot` | `no_overshoot` | instance 0's `curve_type[0]`: `cubic_spline`, `catmull_rom`, `monotone_hermite` |
| `rgb_curve_shape` | RGB's Curve shape | As `luma_curve_shape` | As `luma_curve_shape` | instance 1's `curve_type[0]` |
| `red_curve_shape`, `green_curve_shape`, `blue_curve_shape` | Each tab's Curve shape | As `luma_curve_shape` | As `luma_curve_shape` | instance 2's `curve_type[0]`, `[1]` and `[2]` |
| `luma_middle_grey_in_centre` | Luma's Middle grey in the centre | Boolean | Off | instance 0's `compensate_middle_grey` |
| `rgb_middle_grey_in_centre` | RGB's | Boolean | Off | instance 1's `compensate_middle_grey` |
| `channels_middle_grey_in_centre` | One row on each of Red, Green and Blue, its full name "Channels' middle grey in the centre" | Boolean | Off | instance 2's `compensate_middle_grey` |
| `works_on` | Works on, first in the Options group, on every tab (decision 151) | Choice: `captured_light`, `final_tones` | `captured_light` | no parameter: the slot of all three instances, working 42 or 46.2 |
| `preserve_colours` | None (decision 126) | Choice: `luminance`, `max_rgb`, `average_rgb`, `sum_rgb`, `norm_rgb`, `basic_power` | `luminance` | instance 0's `preserve_colors` |

- **Pickers:** `point` and `area`.
- **Fixed by the binding:** instance 0 linked; instance 1 linked, preserving colours by none; instance 2 independent.
- **Not kept:** the values a setup never reads, which render nothing (decision 51): a linked instance's green and blue curves, their nodes, node counts and interpolations, and the independent instance's preserve colours. The binding writes darktable's defaults there.
- **The binding** passes each curve's points as its instance's nodes, unchanged (decision 31). It binds:
  - every value of Luma's instance while the tool is on, so a straight Luma curve keeps its Curve shape, Middle grey in the centre and preserve colours;
  - every value of RGB's or Red, Green and Blue's instance while one of them is off its default (decision 140).
- **From scripts:** `SetControl` with the whole list, ends included, such as `{ tool: "curves", control: "luma", value: [[0, 0], [0.25, 0.2], [0.75, 0.8], [1, 1]] }`. The edit stores points as `x,y` pairs.

#### Sliders against darktable

Audited against darktable's `src/iop/rgbcurve.c` ([README.md](README.md), Sliders against darktable). Its `gui_init` draws the curve, three lists (the mode, the interpolation and preserve colours) and a toggle, and no slider. Curves has none either, so there is nothing to compare. A test in the tool's source holds the definition to that.

### darktable's edits

A darktable edit's `rgbcurve` instances import into Curves' tabs (decision 51), each by its setup:

| darktable instance | Tab |
| --- | --- |
| Linked channels, preserve colours luminance, or max, average, sum, norm or basic power RGB | Luma, the preserve colours choice kept with no row |
| Linked channels, preserve colours none | RGB |
| Independent channels | Red, Green and Blue |

- **The first instance of each setup** imports, in the edit's pipe order, with its curves, Curve shapes and Middle grey in the centre.
- **A second instance of the same setup** waits for layers (decision 34, Phase 4). Until then it is left out as decision 51's `Instance`.
- **An instance on whose values are all darktable's defaults,** its curves straight, in the RGB or the Red, Green and Blue setup, imports as its tab at the defaults. Curves does not run that. darktable's instance turns negative channels to 0 and Curves keeps them. That departure is in pixels with a negative channel alone, named neither as left out nor as reordered (decision 51).
- **An instance off,** beside instances on, is dropped quietly, never listed as left out: it renders nothing, and Curves has one on state for all its tabs. Curves imports off, with the values of the first instance of each setup, only where every instance imported is off.
- **A curve whose nodes are closer than 0.0025,** as darktable keeps them after Middle grey in the centre is turned off, or not in increasing x, is not a curve Curves holds: `unbind` refuses it as a value no control holds (`Unbound`, decision 51), a value left out.
- **The values a setup never reads** are not kept ([Controls](#controls)); the round trip compares the values it reads (decision 51).
- **An edit whose instances run in another order** than Luma, RGB, then Red, Green and Blue imports with them marked reordered.
- **A blended instance** is left out as decision 51's `Blend`.

### Main controls

The five curves, with the readout, Point and Area under them (decision 152; [README](README.md#the-rules), rule 16). More (1) holds Options.

### Invariants

Rows that measure the tool's output against its input plan the tool's operations alone on the test image, with no AgX before them, so the curve sees the ramp as it is. Rows that measure the frame run the whole pipeline, AgX included, as an edit does. T0 to T20 hold the Luma tab, and each other tab where its row says so; T21 on cover the tabs together. Rows measured so far are in [Results](#results).

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| T0 | Off; every value at its default | Off untouched, kept, or turned off holding values; on with every curve straight and every other value at its default | `bind`; the plan's instances and cache keys; the frame | Off: instances, keys and frames as with no edit. At the defaults: instances, keys and frames as on at darktable's defaults, `rgbcurve`'s instance 0 at its own defaults and no other | Exact | Every image |
| T1 | Luma's first step | `rgbcurve` at the identity, linked, luminance, explicit | Tool output against its input; frame, ΔE2000 against T0's | No pixel changes beyond the curve's precision | Tool output within 1e-5, relative above 1; frame max ≤ 0.01 (proposed) | Every image |
| T4 | `luma` | darktable's presets "contrast medium (linear)", "contrast high (linear)" and "contrast compression", and one point at (0.25, 0.35) | Tool output: each pixel's luminance on the axis | Renders through each point, and between points as the curve's CPU twin | 2e-4 at the points, 1e-4 between them, in axis units (proposed) | Ramp; 90D |
| T5 | `luma` | As T4 | Tool output: each pixel's RGB over its input's | One factor per pixel: hue and saturation are kept | Channel spread ≤ 1e-6 relative, on pixels with luminance over 1e-6 (proposed) | Sweep; chart |
| T6 | Each curve, No overshoot | Any curve whose points rise left to right | Tool output, on the ramp | Tones keep their order; nothing overshoots between points | Exact order | Ramp |
| T7 | Adding a point | A point on the straight line; a point on each of T4's curves at x 0.1, 0.5 and 0.9, by a press and by each picker | Tool output, before and after | On the straight line, no change. On a curve, the curve moves by at most the bound anywhere, as the interpolation reshapes the neighbouring segments, which is accepted | 1e-5; with No overshoot 0.063 of the axis, measured; with Smooth and Balanced to measure | Ramp |
| T8 | Removing a point | Remove one by double-click, by right-click and by letting it go on an end, then undo each; remove every point but the two ends; double-click each end, moved and not | Frame; the points | Undo restores it; with only the ends left at the corners, T0's straight curve, on; an end double-clicked returns to its corner and is never removed, so a curve keeps two points | Exact | Ramp |
| T11 | Points, as commands | One point, 21 points, x out of order or closer than 0.0025, a coordinate outside 0 to 1 | The command's result; `bind` | Refused, and the widget never sends them; `bind` never returns nodes `rgbcurve`'s `prepare` refuses | Exact | CPU |
| T16 | Extremes | Curves to 0 and to 1, points 0.0025 apart, a step from 0 to 1, ends moved to the opposite corners | Frame | Finite everywhere | No NaN or infinity | Sweep; extended ramp |
| T17 | `preserve_colours` | Each of the six options with T4's curves, set by `SetControl` | Tool output: the option's measure of each pixel, before and after, read in f64 | The curve acts on that measure, as `rgbcurve` evaluates it on linear values. Sum and norm measure a grey v as 3v and √3·v, so with them a grey renders C(3v)/3 and C(√3·v)/√3, not the curve drawn, and T4 cannot hold | Within 1e-5, relative, on pixels whose measure is over 1e-6 (proposed); T4's and T5's own | Ramp; sweep |
| T20 | The curves on a layer, Phase 4 | T4's curves on a full-mask layer at 100 % | Tool output inside the mask | Changes the image as the same curves do on the background | As T4 | Ramp |
| T21 | The ends | Black end to (0, 0.1); white end to (1, 0.9) and to (0.9, 1), on each tab | Tool output on the extended ramp | On RGB, Red, Green and Blue, black renders at the black end's y. On Luma, the norm-based setup, a pixel whose norm is 0 is left unchanged, so black stays black, as darktable's `n > 0` test leaves it (`rgbcurve.c:1925-1936`), and a grey above 0 renders at the curve's y. Past the white end the curve extends by `rgbcurve`'s fit, as darktable's does | 1e-5 of the axis (proposed) | Extended ramp |
| T22 | Every tab at once | `luma`, `rgb` and `red` set together | Tool output | As darktable's three rgb curve instances set up the same way, in Luma's, RGB's, then Red, Green and Blue's order | `Tolerance::DARKTABLE` (proposed) | Ramp; sweep; chart |
| T23 | Which instances run | Each tab alone off the straight line; each tab's Curve shape and each Middle grey in the centre changed alone, the curves straight; a curve with its first point at (0.1, 0.1) and every point on the diagonal | The plan's instances, their parameters and cache keys | Instance 0 while the tool is on, every value of it bound, a straight curve's Curve shape, Middle grey and preserve colours included; 1 only with one of RGB's values off its default; 2 only with one of Red, Green and Blue's off its default; a first point off (0, 0) is off the straight line | Exact | CPU; ramp |
| T24 | `red`, `green`, `blue` | Each moved alone | Tool output | Changes its own channel; the other two keep theirs, but negative values, which go to 0 as darktable's straight curves take them in that setup | 1e-6 relative on non-negative values (proposed) | Sweep |
| T25 | `rgb` | T4's curves | Tool output, each channel | Each channel follows the curve | As T4 | Ramp; sweep |
| T26 | Each instance's Middle grey in the centre | Turned on and off with its curves set; `channels_middle_grey_in_centre` from each of the Red, Green and Blue tabs | The points; the frame before and after | Every point of the instance's curves moves to the new scale, the other instances' none; the frame is unchanged, but where RGB's or Red, Green and Blue's instance starts or stops with straight curves, where only pixels with a negative channel change, as T24 says; the three tabs show one value | 1e-5 relative (proposed) | Ramp; sweep |
| T27 | Each tab's Curve shape | Each of the three options with T4's curves, on each tab | Tool output, on the ramp; the bound values | Through each point, and between them as darktable's interpolation, by the CPU twin; only the tab's own `curve_type` changes | As T4 | Ramp |
| T28 | The histograms | Each instance's setup, Middle grey in the centre on and off, Luma at its defaults and bent, the tool on and off | The readout against a CPU count of the tool's input | Eight histograms of 256 bins, red, green, blue and luminance on the curves' linear and middle grey compensated axes, every pixel in a bin of each; one reading at the tool's input whatever the tab, Luma's curve and any Middle grey in the centre; each tab drawing the set on its own curve's axis; none while the tool is off | Exact counts, a pixel on a bin's edge either side | Ramp; sweep |
| T29 | A darktable preset | Each preset, applied with every other tab off the straight line | The values | The Luma tab's values as the preset's; the RGB, Red, Green and Blue tabs straight, at their defaults | Exact | CPU |
| T30 | `works_on` | Captured light, chosen and left at its default; Final tones; each with Luma straight, Luma bent, and three tabs bent; the tool off holding them; switched while the tool stays off, as a paste of its values does | The plan's instances, their slots and order; the frame | Captured light: the instances, slots and frame of the edit before Works on. Final tones: every instance planned at working 46.2, right after the tone mapper, in their numbers' order. Off: a no-op in either place. Switched while the tool stays off: the plan and frame unchanged. Choosing Works on in the row, as any control, turns the tool on | Exact | Ramp |

### Results

T0 to T17 were measured on the Apple M4 (Metal) on the Luma curve, through `rgbcurve` and its binding, with the six preserve colours options; T7 again and T21 to T27, the other tabs, the movable ends and the Options, on an RTX 5060 (Vulkan); T28 on the M4. T29 is checked on the CPU, by the app's tests of the built-in presets. T30 on the M4. They run on CI's software GPUs too. The corpus raws and the chart the rows name are not run yet.

Where a row fails, its proposed bound stays in an ignored test while it is open, and CI checks the parts of it that hold; the bound itself is unchanged (decision 30).

| Row | Result |
| --- | --- |
| T0 | Holds, exactly. Off, untouched, kept or holding values, frames, instances and cache keys as with no edit on the ramp and the sweep, and on a small synthetic Bayer raw through the export and the viewport pipes. `bind` sets nothing for the default written out and for points on the diagonal at luminance, which render as on at darktable's defaults, and for the controls kept at their defaults, which leave it off, as no edit; each on one pipeline that `rgbcurve` joins and leaves on the way. The defaults made explicit bind `rgbcurve`'s own |
| T1 | Holds. The tool's output within 1.9e-6 of its input on the ramp, 2.6e-6 on the extended ramp and 1.1e-6 on the sweep, relative above 1. The frame against no edit, with `rgbcurve` before AgX at darktable's 42 (decision 22): a max ΔE2000 of 7.2e-5 on the small raw, 3.9e-5 on the ramp, 9.4e-5 on the sweep |
| T4 | Holds on the ramp with luminance, max RGB, average RGB and basic power. **With sum RGB and norm RGB it fails**, as T17 says it must (below) |
| T5 | Holds on the sweep with every option, for T4's curves: a channel spread of at most 1.2e-7 |
| T6 | Holds on the ramp, for T4's curves and a steep S: every grey's output in order, and none past the heights of the points either side |
| T7 | Holds, by a point added and by each picker. On the straight line, the tool's output within 1e-5 of the straight curve's, 2.4e-6 by the pickers. On a curve, with No overshoot, at most 0.0623 of the axis (below), within the bound of 0.063, the same by the pickers, which add where the point added does or select a point within reach |
| T8 | Holds, exactly: removing the only point between the ends renders as the straight curve; setting it again, as Undo does, renders as before; resetting the control leaves it on at darktable's defaults, and resetting the tool renders as no edit |
| T11 | Holds: one point, 21 points, x out of order or 0.002 apart, a coordinate outside 0 to 1 and NaN are refused; 20 points, with every preserve colours option, bind to nodes `rgbcurve`'s setup takes. The widget's own tests hold that it never sends what is refused |
| T16 | Holds: curves to 0 and to 1 between their ends, a falling curve, points the gap apart, a step from 0 to 1 and the ends at the opposite corners, with every preserve colours option, render finite at the tool's output and in the frame, on the sweep and the extended ramp |
| T17 | Holds with every option: each option's measure of the output is the curve of its measure of the input within 5.0e-7 on the ramp and 5.7e-7 on the sweep, but luminance, 3.5e-6 on the sweep's out-of-gamut blues (hue 250°, saturation 1.1), where luminance's terms nearly cancel in the kernel's f32. It is T4 that sum and norm fail |
| T21 | Holds: on RGB, Red, Green and Blue black renders at the black end's y and white at the white end's, within 1e-5, the other channels unchanged; on Luma black stays black and the darkest grey of the ramp rises; past the white end the curve renders finite |
| T22 | Holds against darktable's three rgb curve instances set up the same way (`curves-tabs`, below), within `Tolerance::DARKTABLE`: a mean ΔE2000 of 0.0039 and a max of 0.099, no pixel over 2.3. Each tab alone: Luma 0.0015 and 0.037, RGB 0.0036 and 0.052, Red, Green and Blue 0.0029 and 0.028 ([the port's results](../ports/rgbcurve.md#curves-tabs)). On mire1.cr2; the ramp, the sweep and the chart are not run |
| T23 | Holds, exactly: instance 0 while the tool is on, every value of it bound; 1 and 2 only with one of their values off its default; a first point at (0.1, 0.1) is off the straight line |
| T24 | Holds on the sweep: the other two channels within 6.0e-7, relative, up to 1, and 1.1e-6 above it, where `rgbcurve` extends the straight curve by its fit |
| T25 | Holds on the ramp and the sweep for T4's curves: each channel within 7.1e-7 of the rendered curve |
| T26 | Holds: the frame before and after turning each instance's Middle grey in the centre on or off within 2.4e-6, relative; the other instances' points unmoved; the three channel tabs show one value |
| T27 | Holds for the bound values: each option on each tab sets only that tab's `curve_type`. Rendering through the points is measured with No overshoot alone, by T4 and T25 |
| T28 | Holds, exactly, on the ramp and the sweep: the input's counts on both axes against a CPU count, a pixel within 2e-3 of a bin's edge on its axis taken either side, one count whose key each instance's setup, Luma's, RGB's and Red, Green and Blue's, with its curves bent, Middle grey in the centre off and on, leaves (`crates/engine/src/pipeline/readouts/tests/rgbcurve_histograms.rs`); each tab's set on its own curve's axis (`each_tab_draws_the_histograms_on_its_own_curve_s_axis`, `crates/tools/src/processing/curves/tests.rs`; `a_tab_draws_the_histograms_on_its_own_curve_s_axis`, `crates/app/src/tests/curves_histograms.rs`); through the session, none while the tool is untouched, and one reading at the tool's input with Luma at its defaults, unchanged and not counted again once Luma's curve bends (`curves_histogram_is_read_at_the_tool_s_input`, `crates/engine/src/session/tests/readouts.rs`) |
| T29 | Holds, exactly, for each of the ten: applied over an edit with every control at another value, every other tab bent, each control is the preset's, the Luma tab's darktable's through `unbind` and the others straight (`a_built_in_preset_applied_over_an_edit_sets_every_control` and `each_built_in_preset_reads_back_to_its_darktable_preset_control_by_control`, `crates/app/src/presets/tests/builtins.rs`) |
| T30 | Holds, exactly, on the ramp through the export pipe: Captured light plans and renders as the edit with no Works on; Final tones plans every instance at working 46.2, after AgX and before output colour, and a bent Luma curve renders another frame there; off, the plan and the frame are no edit's in either place; switched while the tool stays off, by `Edit::set_tool` as a paste does, neither changes (`t30_*`, `crates/tools/tests/curves.rs`). Wherever the instances run, the histogram reads at the input of the first (`an_instance_at_its_second_slot_counts_its_input_there`, `crates/engine/src/pipeline/readouts/tests/rgbcurve_histograms.rs`) and each picker at its tab's instance (`curves_pickers_read_where_works_on_places_the_instances`, `crates/engine/src/session/tests/pickers.rs`). Against darktable's rgb curve after AgX (`curves-final-tones`, [the port spec](../ports/rgbcurve.md#curves-tabs)), within `Tolerance::DARKTABLE`: a mean ΔE2000 of 0.0022 and a max of 0.462, no pixel over 2.3 |

**The rendered curve is not the line drawn.** `rgbcurve` makes the nodes linear (`uncompensate_middle_grey`) and runs its interpolation through them, as darktable's render does. So, read back on lightness axes, the rendered curve bends near black, where a small lightness range is a tiny linear one. With one point at (0.47, 0.72) and middle grey compensated, it leaves black at slope 2.7 and has turned to 1.4 by lightness 0.09. The line drawn passes through each point and the ends, and between them it differs from the rendered curve, most near black. The render is held to darktable's (decision 2); making it as the line is shown is for after the migration. T4 measures the rendered curve.

**T4 in detail.** The curves are darktable's "contrast medium (linear)", "contrast high (linear)" and "contrast compression", and the one point at (0.25, 0.35).

- With luminance, max RGB, average RGB and basic power: at most 8.9e-8 of the axis off at the points, the ends included, and 1.8e-7 between them, against the rendered curve.
- With sum RGB and norm RGB: the worst of each curve is 0.073 to 0.19 of the axis with sum and 0.044 to 0.10 with norm, both largest on contrast high.

**T7 in detail.** Adding a point re-derives its neighbours' monotone Hermite tangents, so the segments beside it reshape.

- At most 0.0623 of the axis on contrast compression at 0.5, 0.050 and 0.046 on the one point at 0.5 and 0.9, and 0.0100023 on contrast high at 0.9.
- At 0.1, at most 0.0065 on every curve; at 0.9, at most 0.0064 on the other three. Medium and high have a point at 0.5 already.
- By the pickers the same, but where a point is within reach of the tone, which they select, adding nothing: medium's and high's points at 0.08, 0.5 and 0.92, and compression's near 0.1.

T4's bound with sum and norm is kept in an ignored test; CI checks T4 with the four other options.

### Deliberate differences

- **Luminance under the channels** ([The graph](#the-graph)): darktable's linked channels draw red, green and blue, added together, and its independent channels the channel shown. Curves draws luminance in grey on Luma, as its curve reads it, and luminance under red, green and blue on RGB; Red, Green and Blue each draw their channel, as darktable's do. Each is drawn over the others at 0.2 rather than added.
- **One scale for every tab** ([The graph](#the-graph)): darktable's linked channels scale to the tallest bin of the three, and its independent channels each to its own tallest bin. Curves scales every tab to one peak, the Scopes' histogram's rule over every histogram some tab draws, so a channel is drawn at one height whichever tab shows it.

### Phases

- **Built:**
  - Curves, its five tabs over three instances (decision 140) with movable ends, the dot and the Options, an options group.
  - Its mapping table and `rgbcurve`'s decoder of darktable's values.
  - Its pickers, read at each tab's instance in its tone, marked on the curve, the point chosen, and the readout.
  - The histograms behind the curve, one reading at the tool's input on one scale for every tab.
  - Rows T0, T1, T4 to T8, T11, T16, T17 and T21 to T30 ([Results](#results)).
  - darktable's presets, built in.
  - Works on, Captured light or Final tones (decision 151; [Options](#options)), with the golden case `curves-final-tones`, rendered by darktable with an `iop_order_list` placing rgb curve after AgX.
- **Planned:** the import of darktable's edits as above (decision 51), the module's place in the edit's `iop_order_list` setting Works on.
- **Phase 4:** layers, with T20.
