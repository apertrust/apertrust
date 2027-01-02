# Colour pickers

## In short

A colour picker reads the colour of a point or an area of the photo. A tool's picker turns what it reads into the tool's controls. Exposure's sets the exposure that maps the area to a target lightness. White Balance's sets the coefficients that make the area neutral. A tool's picker has two doors: its button in the tool, and its cursor in the Toolbar's well ([cursors.md](cursors.md)).

The Colour picker is a tool of its own. It shows what the photo holds under a point or an area, the live sample, and keeps numbered stored samples to compare.

Both are one API: the session's commands and events, a measurement on the GPU, and a tool's declaration of its pickers with what its pick writes. [Decision 79](decisions/0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md) records the design, with the options considered. The session's other commands and events are in [session-protocol.md](session-protocol.md) and [events.md](events.md), history's steps in [history.md](history.md).

Every client of a session sends the same commands and receives the same readings ([What it serves](#what-it-serves)).

### The rules a change keeps

- **One picker is on at a time.** It is a photo mode of the Pick kind, so a picker on means no Adjust photo mode is on, and the other way round ([decision 124](decisions/0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md); [The model](#the-model)).
- **A region is in the photo's coordinates:** 0 to 1 across the photo as export renders it, (0, 0) its top left. The session keeps it in the original image's coordinates and maps it to each buffer ([Regions](#regions)).
- **The pipeline stays on the GPU.** A tool's picker is measured at its operation's place in the live viewport pipe, and only 48 bytes a region come back. Exports, stills, tiles, golden cases and derivative passes never measure ([Measuring on the GPU](#measuring-on-the-gpu)).
- **The kernel is `fp32`,** with no NaN checks and no write at a run-time index except through `set_at` and `add_at` (decision 10; [The kernel](#the-kernel)).
- **The session applies a tool's pick, no client does.** It calls the tool's `ProcessingTool::pick`, a pure function, and applies what it returns as a change of source Auto. A drag's readings are one gesture and one step ([What a pick writes](#what-a-pick-writes)).
- **A pick never feeds back on its own write.** A reading measured because an edit changed the operation's input is sent and never applied.
- **A pick writes only the controls its picker lists in `writes`.** A value is held to the parameter's hard limits, a hue wraps onto its turn, and a value that is not finite is not written.
- **A picker turns off** when its tool changes by any command other than its own picks (unless the picker is `keep`), when its tool turns off, when another photo opens, and when another photo mode turns on ([Turning off](#turning-off)).
- **A picker never costs the frame.** A reduction the GPU refuses makes the session render the frame again without pickers and turn them off for the session, reported once as `SessionError::Pickers` ([Memory, strips and failures](#memory-strips-and-failures)).
- **A picker that takes one kind keeps it on the photo** (decision 105). An area picker is never a point and a point picker never an area, and the session refuses `Switch` and the other kind with `OneKind` ([On the photo](#on-the-photo)).
- **A press is a click while the pointer stays within 6 points of where it went down,** by distance alone.
- **A tool declares each picker in exactly one place,** and `ProcessingDefinition::check` holds the declaration ([Declaring pickers](#declaring-pickers)).
- **A tool's picker is refused** on a photo open for viewing only and while `Hide` hides a tool from the view. The Colour picker's picker works on both ([Commands](#commands)).
- **Everything can be reached by keyboard.** The picker's point or area is a node of its own, with keys that move, resize, reset and end it ([Accessibility](#accessibility)).

### The kinds of picker

| Kind | Where it appears | What it does |
| --- | --- | --- |
| A tool's picker | A quad on a slider, a button on a line of pickers or at the end of a preset row, and a cursor in the Toolbar's well. Built for Exposure, White Balance, Colour Calibration, Colour Balance, AgX, Curves and Levels | Reads its operation's input, or its output too, and writes the tool's controls as one change |
| A one-shot picker | A wand or a text button on a line or a group's header: Colour Balance's Fit white point, Levels' Whole photo | Reads the whole photo with `PhotoModeCommand::Once`, applies the pick and is off again, never lit |
| A picker that measures a setting | The Reference row: Exposure's and Colour Calibration's `reference` pickers | Writes no control. It hands back the area's L, or its L, h and c, as the tool's settings |
| The Colour picker | A utility tool, hidden by default (planned, 79.16), with its cursor group in the well | Shows the live sample and the stored samples of the frame under the active picker |

Each tool's pickers and what each writes are in [The first pass's pickers](#the-first-passs-pickers), those still to come in [Later tools](#later-tools).

### How a pick travels

1. **The person turns a picker on** with its button or its cursor, and the app sends `PhotoModeCommand::On` with the keys held and the tool's settings. A press or a drag on the photo sends `Point` or `Area`, a region in the photo's coordinates. A script sends the same commands, or `Once` for one reading.
2. **The session maps the region** back through the geometry to the original image's coordinates, then forward to the operation's buffer, and makes a box of at least one pixel ([Regions](#regions)).
3. **A render, or a sample-only render, records the reduction** right after the operation's last pass: `picker_rgba` or `picker_mosaic`, then `picker_combine`. A sample-only render needs no frame, so a region change with no edit publishes none ([When it runs](#when-it-runs)).
4. **The reading comes back** through the staging pair in `readback.rs` and goes out as `Event::Picker`. The frame's reading, which the Colour picker shows, is measured separately on the frame.
5. **The session calls `ProcessingTool::pick`** with the `Reading`, the tool's values, its settings, the channel tab, its last reading and the keys. The writes it returns become one change of source Auto, one step of history.
6. **The client sees the result** in the events that follow: `Values`, `History` and `Frame`. The app draws the marks over the photo and says the change to screen readers.

### Its code

- **`apertrust-tools`:** `Picker`, `PickerKind`, `Space`, `End::Picker(id)`, `ProcessingTool::pick`, `Reading`, `Picked`, `Shown`, `Region` and `PickKeys` in its `definition` and `pick` modules; each tool's pickers and `pick` in the tool's own file; the tools' settings in `settings`, generated by its `build.rs`.
- **`apertrust-engine`:** `crates/engine/slang/picker.slang`, the reduction kernel; `picker::Reducer`, which dispatches it; the `picker` module's regions; `crates/engine/src/readback.rs`, the staging pair shared with the scopes and readouts; the session's `session/pickers.rs` and `session/photo_mode.rs`.
- **`apertrust-ui`:** `overlay`, `PickerButton` and the picker's marks, with the pickers' pointers in `pointer`.
- **The app:** `pickers.rs` (the mirror, the marks, the commands on the photo, focus, the live region), `tool_panel/` (the quads and rows), `settings/tool.rs` (`ToolSettings`).
- **`apertrust-color`:** the colour conversions the picks use, such as `xyz_to_ych` and the AgX curve.

The full table is in [Where the code lives](#where-the-code-lives).

### Built and planned

- **Built:** the Colour picker's own picker; the reduction at an operation, in the raw stage too; `ProcessingTool::pick`; the picker button, the marks, the pointer and the keys; the pickers of seven tools; the one-shot pick; the cursor doors (decision 104); the click's rules (105.1 to 105.4); and the photo modes (decision 124).
- **Planned:** stored samples (79.14), Restrict the scopes to the selection (79.15), the Colour picker tool (79.16), and a picker with both kinds taking a point from a click and an area from a drag (105.5). Later, with their tools: Dynamic Range's Filmic pickers and the Colour Equalizer's (Phase 3), Colour Calibration's colour checker (Phase 3), blending's pickers (Phase 4), and picking by coordinates through the MCP (Phase 6).

The state by step is in [Status](#status), the steps in [The plan](#the-plan).

### Checking a change

- **The kernel:** `cargo test -p apertrust-engine --test picker` reduces synthetic frames and mosaics on the GPU against darktable's work restated, to the bit.
- **The session:** `cargo test -p apertrust-engine --lib pickers` drives every command with `testing::Sample`'s three pickers and the real tools.
- **A tool's pick:** `cargo test -p apertrust-tools` holds each pick against darktable's `color_picker_apply` restated in f64 (the tool's `tests.rs`, and `crates/tools/tests/` for the golden rows such as `exposure.rs`).
- **The design system and the app:** `cargo test -p apertrust-ui --test picker` and `cargo test -p apertrust pickers` cover the button, the marks, the pointer's table and the keys.
- **The budgets:** two ignored measurements, `cargo test --release -p apertrust-engine --test picker -- --ignored --nocapture` for the frame samples and `cargo test --release -p apertrust-engine --lib -- moved_area --ignored --nocapture` for a moved area ([Cost](#cost)).
- **Each step's tests** are listed in [Tests](#tests).

## Details

### Status

[Decision 79](decisions/0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md) records the design, with the options considered. The steps are in [The plan](#the-plan).

**Built,** by step of [The plan](#the-plan):

- **79.1:** the Colour picker's own picker through the session.
  - `Command::PhotoMode` with `On`, `Point`, `Area`, `Switch`, `Reset` and `Off`, and `Event::Picker` with its frame part.
  - Its region kept in the original image's coordinates through the geometry.
  - The reduction's `picker_rgba` and `picker_combine` on the frame.
  - The staging pair the scopes share, `readback.rs`.
  - `Region`, `Stats` and `PickKeys` in `apertrust-tools`.
- **79.2:** `apertrust-tools`'s side.
  - [Declaring pickers](#declaring-pickers), `ProcessingDefinition::pickers` with their checks, a slider's `End::Picker(id)`, a line of pickers (`Row::Line`) and `ProcessingTool::pick`.
  - `testing::Sample`'s three pickers.
  - Exposure's, Colour Balance's six and AgX's four slider pickers, declared and named by their quads. Their picks were built with 79.7, 79.10 and 79.11.
- **79.3:** the engine's side of tool pickers.
  - The reduction at an operation's input and output in the live viewport pipe, `picker_mosaic` per CFA colour, denoise, and buffers larger than one binding read in row windows.
  - `On`'s capture with the operation as the edited instance, and sample-only renders.
  - A pick applied through `ProcessingTool::pick` as one change, a drag's one gesture, and the tool's last reading.
  - Turning off, `Settings` and `Channel`.
  - The pickers' buffers counted in the plan's memory.
  - The moved area's budgets, measured on the M4.
- **79.4:** the design system's on-photo overlay primitives ([gui.md](gui.md#on-photo-overlays)).
- **79.5:** the design system's `PickerButton` and `PickerMarks` ([The picker button](#the-picker-button), [On the photo](#on-the-photo)), in the gallery.
- **79.6:** the app's side, driven by `testing::Sample`.
  - The quads and rows of pickers drawn with their state, and the marks over the photo.
  - The viewer bar's words, and the pointer's and the keys' tables.
  - The keys taken before the app's actions, focus and the live region.
  - A tool's pickers are drawn once its pick is built.
- **79.7:** Exposure's picker, the first a person can use.
  - Its pick (`Exposure::pick`) and its settings in the settings schema (`tools.exposure.*`, `apertrust-tools`'s `settings`), sent with `On` and `Settings`.
  - It picks toward Picker target's lightness (decision 88): Middle grey, Lightness or a reference.
  - Its tooltip and its hint in the viewer bar follow Picker target (`Picker::words_by`).
  - Lightness is shown under Picker target while it is chosen (`Row::WhenSetting`). The reference row is shown while Reference is chosen.
  - The `reference` picker measures an area's L across photos (`Row::Reference`).
  - Exposure's picker waits for a reference to be set (`ProcessingTool::picker_ready`, `NotReady`).
  - Its warnings sit under Picker target (`Row::PickWarnings`, `Shown::warnings`, `Reading::input_maximum`).
  - Its page has no area mode, measure mode or patches. `Row::Patches` went with Colour Calibration's Picker group (decision 27; [tools/colour-calibration.md](tools/colour-calibration.md#the-picker-group)).
- **79.8:** White Balance's picker, `spot`.
  - It is turned on by Light's ◎, its end item, and by Pick an area…, an option that turns a picker on (`PresetRow::pickers`).
  - Its pick is darktable's `color_picker_apply` on the mosaic's means (`WhiteBalance::pick`).
  - Light reads Pick an area… after a pick.
  - Once the tool is redrawn, Light reads Custom, or As shot or Calibration reference where the picked coefficients match one within 1e-5. The tool is redrawn as the photo opens and after Undo, Redo or a `GoTo` (`ProcessingTool::redrawn`, `Edit::redraw`). That change is not yet a step.
- **79.9:** Colour Calibration's picker, `light`.
  - It sits on the Adaptation tab's readout row, which shows darktable's CCT text and the light's colour beside it (`Row::Line::readout`, `ProcessingTool::readout`, `ToolState::readouts`).
  - Its pick is darktable's `_auto_set_illuminant` in correction mode, toward the Picker group's Target (`ColourCalibration::pick`).
  - A `reference` picker beside it, on the group's Reference row, measures as darktable's measure mode does.
  - The Picker group is live and closed at first, with its settings in the settings schema (`tools.colour_calibration.*`).
  - The readout picker waits while a Reference has none set (`ProcessingTool::picker_ready`).
  - The closed group's dot shows while Target is not Neutral (`ProcessingTool::group_active`).
- **79.10:** Colour Balance's six pickers (`ColourBalance::pick`), darktable's `color_picker_apply`.
  - The four hues' quads write a wheel's hue and chroma from the area's Ych. They write the opposite hue unless `command` is held.
  - The white and contrast grey fulcrums' quads work through `apertrust-color`'s `xyz_to_ych`.
- **79.11:** AgX's five pickers, Dynamic Range's (`DynamicRange::pick`), darktable's `color_picker_apply`.
  - The quads on White point and Black point, and Fit to photo (a line with the `agx_fit_to_photo` picker), write the exposures from the area's extremes. They scale them by Fit margin and keep the pivot at its exposure.
  - Fit margin is now a live control, and the margin of the pickers and Match Exposure alone.
  - The quads on Subject exposure and Subject brightness write the output through `apertrust-color`'s AgX curve (`agx_curve`).
- **79.12:** Curves' Point and Area (`Curves::pick`).
  - They read at the shown tab's `rgbcurve` instance (`ProcessingTool::picker_instance`) in its tone (`Space::Tone`, `ProcessingTool::tone`).
  - The tab is sent as `On`'s channel, and a tab chosen while a picker is on is sent as `Channel` (`pickers::channel`).
  - Each pick selects the curve point at its tone, or adds one.
  - The reading is marked on the curve and that point is chosen there, with the focus left on the photo (`Shown::curve`, `Curve::reading`, `Curve::choose`).
  - The Input and Output readout of the point at hand sits at the start of their line (`LineStart::CurveReadout`).
- **79.13:** Levels' pickers and Fit to photo ([The plan](#the-plan)).
- **79.17:** the engine's side of the one-shot pick, `PhotoModeCommand::Once`, for scripts, the MCP and assistants.
  - `Region::pressed`, which the app's press on the photo makes its new area with ([A one-shot pick](#a-one-shot-pick)).
  - The app sends `Once` from a one-shot picker's button over the whole photo (`Picker::once`), Colour Balance's Fit white point the first (decision 138).
- **Decision 104** ([cursors.md](cursors.md#the-plan)).
  - 104.5: the well shows the picker that is on. Esc works wherever the focus is, and A held pans over a picker. The crosshair, and on and off said to screen readers with the reason, and the app's turn-offs for no focused tool.
  - 104.6: the picker cursor as the button's second door, sending the same `On`. White Balance's, Exposure's two, Colour Calibration's and Colour Balance's four hue pickers' have one. A tool's advanced pickers, as Colour Balance's two fulcrums', have none.
  - 104.7: the label on the area and the pointer's badge ([On the photo](#on-the-photo)).
- **[Decision 105](decisions/0105-picker-gestures-a-click-within-6-points-the-pickers-own-kinds.md)'s 105.1 to 105.4:**
  - A press on the photo is a click while within 6 points, by distance alone, and egui's long press is no right-click.
  - A picker that takes one kind keeps it on the photo, with no switch from its Ctrl-click or Space, and the viewer bar's words follow its kinds.
  - A click's area is a fixed size on screen, its size at Fit.
  - The session keeps a picker that takes one kind to it.
- **[Decision 124](decisions/0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md):**
  - The pickers' commands are named as the photo modes' they are: `Command::PhotoMode`, `PhotoModeCommand` and `PhotoModeRef`.
  - A picker is one photo mode on at a time with the Adjust ones.
  - `Event::PhotoMode` says which is on, beside `Event::Picker`'s readings, and the app's well follows it.

**Planned,** in Phase 2, in the pull requests of [The plan](#the-plan):

- each other tool's pick;
- stored samples;
- the other spaces;
- the Colour picker tool;
- 105.5: a picker with both kinds taking a point from a click and an area from a drag ([On the photo](#on-the-photo), [Commands](#commands)).

The rows darktable gives the pickers' settings are drawn disabled (`Row::Setting`, an unported `Action` end item).

### What it serves

| Client | What it needs |
| --- | --- |
| A tool's pickers | Exposure, White Balance, Colour Calibration, Colour Balance, Dynamic Range's AgX method, Curves and Levels in the first pass, then its Filmic method and the Colour Equalizer; each reads its operation's input, or its output too, and writes its controls as one step. Curves' Point and Area, darktable's show colour's two modes, select the curve point at the picked tone or add one there, the add written as one step, and draw the reading on its graph (decision 135; [tools/curves.md](tools/curves.md#under-the-curve)) |
| The Colour picker | darktable's color picker utility: the colour under a point or an area of the photo as it is shown, the live sample and stored samples, statistics and colour modes, samples shown on the photo, the scopes restricted to the area |
| Pickers that only show | blending's "show colour", the Colour Equalizer's hue: drawn on the tool's graph, writing nothing. |
| Later | Blending's pickers on a layer (Phase 4), in LCh, HSL or JzCzhz; Colour Calibration's colour checker, its patches' means; the assistant and MCP, picking an area by its coordinates |

Every client of a session uses the same commands and receives the same readings. The app's mouse and keys are one way to send them; a script names a point in the photo's coordinates and gets the same values and the same step.

### darktable's pickers

The reference release's design, which Apertrust mirrors (decision 2):

- **One active picker** (`color_picker_proxy.c:54-58`): `darktable.lib->proxy.colorpicker.picker_proxy` is a module's picker or the color picker utility's, never two. Turning one on turns the one before it off (`:166-172`); a click on the active one turns it off (`:237-252`).
- **A picker's kinds** (`color_picker_proxy.h:34-44`): `DT_COLOR_PICKER_POINT`, `_AREA` or both; `_DENOISE`, a B-spline blur before sampling, 4-channel images only; `_IO`, the module's output measured as well as its input. A picker with both kinds turns on as an area with Ctrl held or the right button, else as a point (`color_picker_proxy.c:177-193`).
- **Its colour space,** `picker_cst` (`color_picker_proxy.h:51-56`): the module's own, LCh for Lab modules or HSL for RGB ones, set by blending; `dt_color_picker_new_with_cst` fixes another, JzCzhz for the colour equalizer and none for white balance, which then reads whatever the pipe holds there, the raw mosaic included (`temperature.c:2082-2090`).
- **Turning one on:**
  - turns its module on (`color_picker_proxy.c:174-175`);
  - takes the picker's last point or area, or the default, the photo's centre or 2 % to 98 % of it (`:194-210`, `lib.c:1602-1612`);
  - gives the module focus (`:225-229`);
  - forces the next reading to be applied (`:235`).
- **Where it measures** (`pixelpipe_hb.c:1182-1198`, `:1568-1588`):
  - in the preview pipe, a downscaled whole image, so an area outside the visible part still measures;
  - only for the focused module while it is enabled;
  - its input and, for `_IO`, its output, each in `picker_cst`;
  - then `DT_SIGNAL_CONTROL_PICKERDATA_READY`.
- **What it measures** (`color_picker.c:456-565`):
  - per channel, the mean, the minimum and the maximum over the box;
  - on a mosaic, per CFA colour (`:277-305`);
  - in a converted space, a fourth channel holding the third moved half a turn, so a hue round 0 has a minimum and a maximum (`_update_stats_4ch`, `:46-57`);
  - denoised first with `blur_2D_Bspline` at one scale (`:476-502`).
- **The box** (`color_picker.c:394-454`): the point or area is kept in the original image's coordinates. Its four corners are mapped forward to the module's input or output and sorted. The two lowest and the two highest are averaged on each axis. The box is at least one pixel and clamped to the image. One wholly outside the image measures nothing (`:443-444`).
- **When a reading is applied** (`color_picker_proxy.c:288-328`): only when the point or area moved since the last, at the picker's start, or after its colour space changed (`_record_point_area`, `:76-104`). A reading after an edit elsewhere is measured and shown, never applied.
- **When a picker turns off:**
  - another picker turned on;
  - the module changed from its GUI (`dt_iop_gui_changed`, `imageop.c:3997-4006`) or was redrawn (`gui_update`, as `exposure.c:683`), unless the picker is "keep-active" (`color_picker_proxy.c:127`), as rgb curve's show color is (`rgbcurve.c:1502`);
  - the module lost focus (`imageop.c:2414-2416`);
  - another image opened (`darkroom.c:1100-1102`). The utility's picker turns off on any focus change unless "restrict scope to selection" is on (`imageop.c:2393-2395`).
- **The color picker utility** (`libs/colorpicker.c`) samples the gamma module's input, the display-referred frame, for the active picker, its primary sample, and each of its "live samples", the stored samples here (`pixelpipe_hb.c:1113-1172`, `:3017-3027`): RGB in the display profile, converted to the histogram profile and to Lab.

### The model

```mermaid
flowchart LR
    subgraph session["Session (view state, never in the edit)"]
        A["The active picker<br/>a tool's, or the Colour picker's"]
        L["Stored samples<br/>each locked or not"]
        R["Each picker's last point and area"]
    end
    A -->|"tool picker"| M["Reduction at its operation's<br/>input and output, in the viewport pipe"]
    A --> F["Reduction on the frame"]
    L --> F
    M --> P["ProcessingTool::pick → one change, source Auto"]
    M --> E1["Event::Picker"]
    F --> E1
    F --> E2["Event::Samples"]
```

- **One active picker** per session, as darktable has it: a tool's, named by its tool and its id, or the Colour picker's (`PhotoModeRef::ColourPicker`, darktable's primary picker with no module). It is the photo mode on, of the Pick kind ([decision 124](decisions/0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)): one photo mode is on at a time, a picker or an Adjust photo mode such as Freehand rotation, so a picker on means no Adjust photo mode is.
- **The live sample** is what the active picker measures on the frame, darktable's primary sample; **stored samples** are darktable's "live samples": areas or points copied from the active picker, numbered, each measured on every frame unless locked, any number, coexisting with the active picker. The interface uses the wireframe's words, live and stored; darktable's code names the second kind live samples.
- **Both are view state:** the session keeps them, as it keeps what the scopes count and, for the open photo alone, the tools `Hide` hides from the view. Nothing is saved in the edit. They stay across photos for the session's life, as darktable keeps its "live samples" across images. The active picker turns off as another photo opens.
- **A tool picker measures twice:** at its operation's place, for the tool; and on the frame, for the Colour picker, which shows the colour under the active picker whichever picker it is, as darktable's utility shows its primary sample.

### Regions

**The photo's coordinates.** Every command and event names a point or an area in the photo's coordinates. They run from 0 to 1 across the photo as export renders it, after crop and the geometry. (0, 0) is the top left, x runs to the right and y down. They do not depend on the zoom, the window or the photo's size, so a script and the app name the same place.

**Kept in the original image's coordinates,** as darktable keeps them (`color_picker.c:307-330`): the session maps a point, or an area's four corners, back through every geometry's `backward` (decision 16) to demosaic's output at full resolution, 0 to 1, clamped. So an area stays on the same part of the scene when the photo is rotated, cropped or flipped later, as in darktable.

**Mapped forward where it is measured,** as `dt_color_picker_box` maps it (`color_picker.c:394-454`):

- The four corners go through each geometry up to the operation: darktable's `DT_DEV_TRANSFORM_DIR_BACK_INCL` for the input and `_EXCL` for the output. They are the same for every operation with a picker, none of which has a geometry of its own.
- The corners are sorted, and the two lowest and the two highest are averaged on each axis.
- The result is scaled to the buffer's pixels at its pipe's scale, made at least one pixel wide and high, and clamped to the buffer.

 An area wholly outside the buffer measures nothing. A point is the one pixel it falls in.

**Shown as drawn,** as `dt_color_picker_transform_box` draws it (`color_picker.c:350-391`): the event gives each region forward-mapped to the photo's coordinates, an area as the average of its sorted corners. A client then draws a rectangle on the frame with no geometry of its own (the `desktop-architecture` skill: points go through the engine).

```rust
/// In the photo's coordinates, 0 to 1.
pub enum Region {
    Point([f32; 2]),
    /// Left, top, right, bottom.
    Area([f32; 4]),
}
```

**Defaults,** darktable's (`lib.c:1602-1612`): a point at the photo's centre, an area from 2 % to 98 % of it on each axis, mapped back as any region is.

**Built** (79.1, `apertrust_engine::picker`): `Geometries` maps a point back and forward through every operation that moves pixels, each at its input's extent at full resolution, which today is orientation's `flip` alone; a geometry that gives a point no place leaves it where it is. `Place` keeps a point, or an area's four corners, in the original image's coordinates, and gives the region as drawn; `pixels` makes darktable's box in a buffer from it, its sides truncated toward zero as C converts a float, so a point on the photo's right or bottom edge falls in no pixel and measures nothing, as in darktable. Each picker's point and area are kept for the session's life, across photos, as darktable keeps its pickers' places. 79.3 maps a tool picker's region forward through the geometries before its operation only, into the operation's stage. Then `boxed` makes the box in the operation's buffer. After the downscale the box is at the pipe's scale and held to the buffer's region. In the raw stage it is on the sensor, from the declared area's corner to the mosaic's own.

### Measuring on the GPU

#### Where

**A tool's picker measures at its operation's place in the live viewport pipe:** the operation's input, and with `output` its output, in the buffers the viewport's plan already holds, never a host copy of the image. Only a small result comes back: three statistics of four channels, 48 bytes a region.

- **The instance** is the tool's for the channel tab it shows (`ProcessingTool::picker_instance`, decision 140), 0 for a tool that drives one: Curves' pickers read at Luma's `rgbcurve` instance, 0, on Luma, at RGB's, 1, on RGB, and at Red, Green and Blue's, 2, on those tabs, from `On`'s `channel` and each `Channel` after it. An instance that does not run is read at its place all the same: the input of the operation planned after it, which is the input it would have.
- **The operation's input or output buffer** is what the reduction reads, right after the operation's last pass in the render's encoder, while both are intact. The planner writes an operation's output into a buffer that is not its input (engine.md, Planning), and nothing writes either before the next operation runs.
- **Its colour space** is the stage's: the mosaic in the raw stage, camera RGB, the working space, as each operation's slot names it (decision 21). A picker's `space` converts each pixel before its statistics, as `picker_cst` does ([The kernel](#the-kernel)).
- **The frame samples,** the Colour picker's, read the display buffer the frame was copied into, after colorout and before any rounding to 8 bits, as the scopes count it (decision 19): darktable's gamma input in its preview pipe (`pixelpipe_hb.c:3017-3027`). In a zoomed view, past Fit, they read the fitted pipeline's frame, `Frame::overview`, which the scopes count then (decision 99), never the visible region alone, so their values are the same at every zoom. While a tool's view is on they read the edit's own frame beside it, as the scopes count it ([engine.md](engine.md#scopes), decision 107). Denoised where the sample is: the active picker's with its picker's denoise, a stored sample with the denoise it was copied with (`libs/colorpicker.c:613`, `pixelpipe_hb.c:1154`). Today the frame is sRGB, which is darktable's default display and histogram profile, so its values are both darktable's `display` and `scope` RGB.

#### The scale

**The fitted viewport's,** darktable's preview pipe's place in Apertrust (decision 63: the export's processing at the view's scale, never darktable's preview shortcuts):

- **After the downscale** (every operation after demosaic: Exposure, Colour Calibration, the tone mapper, Colour Balance, the curves): at the viewport's size, 2400×1600 for a full-screen photo, which is darktable's preview pipe's role.
- **In the raw stage** (White Balance over `temperature`): at full resolution, since the raw stage runs there in every pipe (decision 12). White Balance's mean is then the export's photosites' mean over the area, where darktable's is its preview's downscaled mosaic's. The two agree but for the area's edges. A minimum or a maximum, which White Balance does not read, would differ more.
- **A zoomed view** still measures the fitted whole image, built past Fit. While zoomed past Fit, the fitted viewport pipeline keeps rendering beside the detail pipeline that draws the visible region (decision 99, [engine.md](engine.md#the-zoomed-view)). So it holds every buffer a picker reads at Fit, with the same exception, a tiled viewport's raw-stage tiles ([Memory, strips and failures](#memory-strips-and-failures)). Its frame, `Frame::overview`, is the one the frame samples read. An area outside the visible part measures, as darktable's preview pipe does, and a pick gives the same values at every zoom.
- **Exports, stills, tiles, golden cases and derivative passes** never measure: pickers are the live viewport's, as readouts are.

#### The kernel

The engine's own kernel, `crates/engine/slang/picker.slang`, one for every operation, as the scopes' kernel is for every frame (in `pipeline::KERNELS` for the naga test). It is no operation's pass: no derivatives, no golden case, no fusion.

| Entry point | Reads | Writes |
| --- | --- | --- |
| `picker_rgba` | An RGBA `f32` buffer and up to 64 boxes in its pixels, with each box's space and denoise flag | Per box and per workgroup: the sum, minimum and maximum of each of four channels |
| `picker_mosaic` | The mosaic, its CFA pattern (Bayer `filters` or the X-Trans 6×6) and the boxes | The same per CFA colour, with each colour's count |
| `picker_combine` | The partials | Per box: the mean, minimum and maximum, in a fixed order |

- **Statistics** are darktable's `_update_stats_by_ch` (`color_picker.c:35-44`): the mean is the sum over the box's pixels divided by their number, or on a mosaic each CFA colour's over its own count (`:299-304`); the minimum and the maximum are exact.
- **The sums** are pairwise, a tree in workgroup memory. Then one workgroup a box adds its workgroups' partials, each invocation those 256 apart in their index order, and then the 256 as a tree again. The result never depends on scheduling. On the CPU the same tree gives the same bits. Across GPUs `f32` addition is correctly rounded, but a backend that contracts or reorders adds may differ by a few units in the last place, which no pick's write can feel. The kernel writes each box's sum, and the engine divides it by the box's pixels on the CPU, as darktable's `acc / (float)size`, since a GPU's division need only be within 2.5 ulp.
- **Denoise** (`DT_COLOR_PICKER_DENOISE`) is darktable's `blur_2D_Bspline` at one scale (`color_picker.c:480-502`, `src/common/bspline.h`): the 5×5 B-spline, weights 1, 4, 6, 4, 1 over 16 on each axis, its edges as darktable's, negatives kept. darktable blurs the whole image first. The kernel blurs only the box's pixels, reading two pixels round them, which gives the same values.
- **Spaces,** darktable's `dt_color_picker_helper` (`color_picker.c:505-543`): `Space::Operation`, the stage's own values; `Space::Lch` for a Lab stage (`dt_Lab_2_LCH`); `Space::Hsl` for an RGB one (`dt_RGB_2_HSL`); `Space::Jzczhz` for an RGB one through the working profile's matrix to XYZ D50, D65, JzAzBz and JzCzhz (`:59-82`). In each converted space the fourth channel is the third moved half a turn, `[2] < 0.5 ? [2] + 0.5 : [2] − 0.5`, as `_update_stats_4ch` makes it (`:53`): the hue in LCh and JzCzhz, but L in HSL, whose third channel is lightness. Built with Curves' pickers (79.12): `Space::Tone` for an RGB stage. It gives the stage's three channels and, as the fourth, the tone the tool's tab reads. The tone is the weighted sum of the three that `ProcessingTool::tone` gives for the channel tab shown, and the session hands it to the reduction with each reading (Curves' working profile's luminance on Luma and RGB). So the minimum and maximum over an area are the tone's own, which no channel's extrema give. On Red, Green and Blue the tab's channel is read among the three. In `Space::Operation` the fourth channel is the stage's own fourth, and on a mosaic the fourth CFA colour's. A mosaic is read per CFA colour only (`:547-556`). The spaces other than `Operation` come with their first picker ([The plan](#the-plan)).
- **Rules:** `fp32`; no write at a run-time index, the four channels through `set_at` and `add_at` (decision 10); no NaN checks, the operations before it sanitising their outputs; the `slang-kernels` skill's "A count" adapted to sums, minima and maxima.
- **Built** (79.1): `picker_rgba` and `picker_combine`, in the buffer's own values with no denoise, the frame's case. Each invocation adds 4 × 4 pixels 16 apart, so a workgroup covers 64 × 64 of one box; each box's workgroups follow the last box's in one dispatch, as many across as the device allows, then down. The uniforms hold the pass header, then the boxes, each its bounds and its first workgroup, workgroups across, count and flags. The sums, and so the means, the minima and the maxima, are the CPU's restatement's to the bit on the M4.
- **Built** (79.12): the tone, `Space::Tone`'s, a reduction's weights of red, green and blue in its uniforms after the pattern, and the fourth channel of each RGBA pixel, after its denoise, their sum where they are asked for.
- **Built** (79.3): `picker_mosaic`.
  - Each photosite is added to its CFA colour's channel by `add_at` and `set_at`. Its colour comes from the pattern at the mosaic's place on the sensor, Bayer or X-Trans, from the uniforms.
  - The engine counts each colour's photosites in the box on the CPU from the pattern, darktable's `weights`. A colour with none has a mean of 0 and the minimum and maximum the kernel starts from, as darktable's.
  - Denoise, a box's flag, blurs each pixel the box reads from the 25 around it, clamped to the buffer, before its statistics. It is within 4 units in the last place of the restatement on the M4, where a GPU may fuse the multiply-adds.

  One reduction reads up to two buffers, an operation's input and output, each its own pair of passes, its results after the last's. The sums of a mosaic's boxes are the restatement's to the bit; dispatched across and down, under a test's cap on workgroups across, they are the same bits as in one row.

**Several boxes in one dispatch:** the tool picker's one box at its operation, and on the frame the active picker's and every unlocked stored sample's, so the frame is read once however many samples there are. Colour Calibration's colour checker will read its patches the same way, up to its chart's patches in one dispatch.

#### When it runs

A reading has a key, as a readout's does (decision 19): what it reads, the box in that buffer's pixels, its space and denoise. A reading runs only while its key differs from the last one measured.

- **A render** that rewrites the picked operation's input or output (a change at or before the operation) dispatches the tool picker's reduction in the same encoder after the operation's last pass. A render that restarts after the operation, as a drag of a later tool does, leaves its key unchanged and measures nothing at the operation.
- **A render at a slow drag's lower scale** (decision 132) measures no tool picker: its key and reading stay the last fitted render's, and the render that settles the drag at the fitted scale measures again. A picker command ends the lowering, its turn rendering the fitted plan first, so no sample-only render reads a lowered plan. The frame samples measure the lowered frame, as the scopes count it.
- **A region change with no edit** needs no frame, since the frame is unchanged. The session runs a sample-only render, from the newest cache point at or before the operation through the operation, then the reduction. It publishes no frame, as a readout asked without a current reading does (decision 19).
  - **Turning a tool's picker on makes its operation the edited instance** (engine.md, Caching), as darktable focuses the module (`color_picker_proxy.c:228`). `On` runs a capture: its sample-only render copies the operation's input into the edit cache, as the first render after a change does. After the downscale an input reading of a moved area then reads the edit cache directly, with no pass of the pipeline, and an output reading runs the operation's own passes from it.
  - **The override lasts** until another operation's key changes, which makes that operation the edited instance as any change does. After a rebuild, which captures nothing (engine.md, A rebuild keeps what still holds), the first moved area renders from the newest cache point at or before the operation, and captures again.
  - **Sample-only renders submit as frames do,** through `Pipeline::writes` and the submit gate, one turn each, behind the live frame and before background stills.
  - **In the raw stage** there is no edit cache: White Balance's moved area reruns rawprepare from the uploaded mosaic, then measures temperature's input.
  - **Built** (79.3, `Pipeline::render_probing` and `Pipeline::sample`): the key hashes the operation's input key, and its output key with `output`, each box, denoise and `output`. A render that runs the operation records the reduction right after its last pass, its readback's copy with it, in the chunk of the operation's last pass, as a frame is cut into bounded submissions (decision 112, [engine.md](engine.md#the-live-frame-in-bounded-submissions)). A sample-only render reads the edit cache with no pass where it holds the operation's input and only the input is read. Otherwise it runs from the newest cache point before the operation, or from the edit cache where it holds the input of the operation or of one before it. It runs up to the operation, and through it where its output is read. It captures the operation's input where the edit cache takes it, and changes no cache point after the last operation it ran. Before it, `Pipeline::sample_writes` cancels a still that reads what it writes, as `Pipeline::writes` does before a frame. It is not waited for: its reading arrives as a frame's does. Where the last render did not render the plan as it is, it runs nothing, and the next frame measures.
- **The frame samples** are measured in two cases. After each frame, while the active picker or an unlocked stored sample is there: in a submission of their own, after the frame's copy and the scopes' count (decision 19). And on a region or sample change on the frame shown, with no render. Built for the active picker: the frame shown is measured again after a picker command that moved its region in a batch that publishes no frame, none rendered or the render failed.
- **A locked stored sample** is not measured again; the session keeps its last reading.

**Readback** is the scopes' and the readouts': the results are copied into whichever of the pickers' two staging buffers is free, mapped and polled between commands, and never waited for. The latest replaces the last while both are busy, so the last reading always arrives. The helper the scopes, readouts and pickers share is `crates/engine/src/readback.rs`, built, with the scopes' `Meter` and the pickers' `Reducer` on it. A frame never waits for a reading. The session keeps two reducers, the frame's and the operation's, each with its own buffers and staging pair. So a reading at the operation waiting for a staging buffer is never replaced by the frame's. The operation's reducer records its copy in the render's encoder (`Readback::record`) and maps it once the encoder is submitted (`Readback::sent`).

#### Memory, strips and failures

- **Buffers:** the boxes' uniforms, the partials and the results, the session's own, counted in the plan's memory as a readout's counts buffer is. The partials take 48 bytes a workgroup. They hold at most the frame's 64 boxes in one dispatch, about 2.9 MB at 2400×1600, which also holds one box over a 61 MP mosaic at 64 × 64 photosites a workgroup. More boxes take more dispatches. Built (79.3):

  - Each reducer grows its partials to what a reduction needs: 45 KB for the whole 2400×1600 frame and 715 KB for one box over the 7R V's mosaic. The input's and output's reductions share them.
  - The viewport is planned within `engine.memory_budget` less `picker::reserved`, the two reducers' most for the viewport's size and the photo's mosaic. That most is made of:
    - the frame's partials for 64 boxes over the whole frame;
    - the operation's partials for one box over the larger of the frame and the mosaic;
    - their results and staging pairs;
    - their uniform blocks, one a dispatch, at worst a window a row of workgroups for the operation's input and output.

    It is about 4.1 MB at 2400×1600 for the 7R V. A compile as a photo opens plans within the same. The reducers' partials and uniform blocks only grow, never shrinking for a smaller photo, so after a larger one the reserve counts up to about 1 MB less than they hold.
- **Strips:** a buffer larger than one binding, as the 61 MP mosaic on lavapipe, is bound in row windows. Each window's workgroups write their partials at their index in the whole box, so the result is the whole box's (decision 14). Every buffer after the downscale is at the viewport's size, so a picker there never reads a tile. Built (79.3): a tiled viewport (decision 14) runs the raw stage's operations from its split on once a tile, in the tiles' own buffers. That happens on lavapipe with a 61 MP raw, or within a small memory budget. So a picker whose operation lies in the tiles, as temperature does where no whole-image pass keeps the raw stage whole, gives no reading at its operation. Its reading is sent with no tool part, nothing is applied, and the session logs it under `pipe`. Windows go box by box, in strips of whole workgroups' rows. Each strip is a dispatch over the window of the rows it reads, a denoised box's two rows either side included, with its offset aligned to the device's. A window that cannot hold one workgroup's rows refuses the reduction. Opened to bind 256 KiB, a mosaic and an RGBA buffer, denoised and not, give the bits they give bound whole.
- **Failures:** a reduction the GPU refuses, inside the frame's submission, makes the session render that frame again without pickers, then turns pickers off for the session, reported once as `SessionError::Pickers`; a mapping that fails does the same. A picker never costs the frame, as the scopes and readouts never do.
  - **Built for the frame samples,** in a submission of their own: a reducer that cannot be made, a reduction the GPU refuses or a mapping that fails turns the pickers off for the session. It is reported once as `SessionError::Pickers`, followed by a `Picker` with no reading where one was on. The frame is published all the same, and `On` is refused from then on with the same error.
  - **Built (79.3) at the operation:**
    - A render whose submission the GPU refuses is rendered again from a new pipeline without the reduction, only where one was in it.
    - Where that one renders, the reduction was to blame and the pickers turn off.
    - Where it fails too, or no reduction was in the submission, the error is the frame's and the pickers stay as they were.
    - A reduction whose windows cannot bind, a sample-only render the GPU refuses, or a mapping that fails turns them off the same way, the frame unaffected.
    - A pick that is refused turns the picker off ([What a pick writes](#what-a-pick-writes)).

#### Cost

The frame samples measured in 79.1, the moved area's budgets in 79.3, both on the M4:

- **Frame samples,** measured on the M4 at 2400×1600 with both passes' GPU timestamps, the median of 50 after 10 to warm up, in two runs (`cargo test --release -p apertrust-engine --test picker -- --ignored --nocapture`):
  - a box over the whole frame, its 61 MB read once: 0.98 and 0.99 ms of GPU time (min 0.96);
  - the default area: 0.95 and 1.12 ms (min 0.91);
  - a 5 % area: 0.09 ms;
  - a point: 0.08 ms, the two passes' fixed cost. A reading is picked up 1.8 to 1.9 ms after its submission for the whole frame, 0.4 ms for a point, when nothing else runs. A whole frame costs half again the scopes' totals pass, 0.64 ms, for the tree's barriers and three statistics where the scopes count.
- **The budgets:** a moved area's reading within 16 ms of its command after the downscale, and within 50 ms in the raw stage. Measured on the M4 with the 7R V's 61 MP raw (`7RM5-LosslessCompressedLarge.ARW`) at 2400×1600. Each run is 50 moves of an area of 90 % to 96 % of the photo on each side, after 10 to warm up. Each move is timed from the command to its reading at the operation, picked up as the session's thread picks it up. There are two runs (`cargo test --release -p apertrust-engine --lib -- moved_area --ignored --nocapture`):

| Moved area | Median | Min | Max |
| --- | --- | --- | --- |
| Exposure's input, after the downscale: the edit cache read with no pass | 1.38 and 1.68 ms | 0.13 ms | 2.10 ms |
| temperature's input, in the raw stage: rawprepare from the uploaded mosaic, then about 52 MP of photosites read | 8.98 and 10.04 ms | 8.55 ms | 10.51 ms |

- **Within both,** so the raw stage keeps no cache point for a picker's operation: a moved area reruns rawprepare each time.
- **White Balance's pick,** once applied, changes the coefficients. That change reruns the raw stage and demosaic at full resolution, about 240 ms at 61 MP on the M4, as any White Balance change does (engine.md, Where the viewport's scale applies).

### Through the session

#### Commands

A picker is a photo mode of the Pick kind (decision 124; [session-protocol.md](session-protocol.md#photo-modes)). One command family turns every photo mode on and off, a Freehand rotation's as a picker's, and it carries the pickers' commands. Turning a picker on ends an Adjust photo mode that is on, as turning one on ends a picker. The commands are `Command::PhotoMode(PhotoModeCommand)` and `Command::Samples(SamplesCommand)`.

Built: `Command::PhotoMode` with `On`, `Point`, `Area`, `Switch`, `Reset` and `Off` for `PhotoModeRef::ColourPicker` (79.1), and for `PhotoModeRef::Tool` with `On`'s `settings` and `channel`, `Settings` and `Channel` (79.3), as below. `Samples` is planned (79.14).

Neither is a command on the edit (`on_edit`). They are view state, as `Scopes` and `Readouts` are, so they end no gesture. `On` is refused before the photo is live and, for a tool's picker, on a photo open for viewing only and while `Hide` hides a tool from the view (below). The Colour picker's picker and `Samples` work on a photo open for viewing only. A pick's own write is a change on the edit ([What a pick writes](#what-a-pick-writes)).

```rust
pub enum PhotoModeRef {
    /// A tool's picker, by the tool's id and the picker's id in its definition; or one of
    /// its Adjust photo modes (decision 124).
    Tool { tool: &'static str, mode: &'static str },
    /// The Colour picker's own picker, darktable's primary picker with no module.
    ColourPicker,
    // Planned with layers: Mask { layer, shape }.
}

/// The keys held, which some modules read as darktable reads `dt_key_modifier_state`.
pub struct PickKeys {
    /// Ctrl, Cmd on the Mac.
    pub command: bool,
    pub shift: bool,
}

pub enum PhotoModeCommand {
    On { mode: PhotoModeRef, area: bool, keys: PickKeys, settings: Vec<(&'static str, ControlValue)>, channel: Option<&'static str> },
    Point { at: [f32; 2], done: bool, keys: PickKeys },
    Area { from: [f32; 2], to: [f32; 2], done: bool, keys: PickKeys },
    Switch,
    Reset,
    Settings { tool: &'static str, settings: Vec<(&'static str, ControlValue)> },
    Channel { channel: Option<&'static str> },
    Off,
    /// A tool's picker on for one reading of `region`, applied, then off.
    Once { mode: PhotoModeRef, region: Region, keys: PickKeys, settings: Vec<(&'static str, ControlValue)>, channel: Option<&'static str> },
    /// A gesture of the Adjust photo mode on (decision 124).
    Gesture { gesture: PhotoGesture, done: bool },
    /// The pointer over the photo, for an Adjust photo mode that reads (decision 139).
    Pointer { at: Option<[f32; 2]> },
}
```

| Command | What it does |
| --- | --- |
| `On { mode, area, keys, settings, channel }` | Turns the picker on, the photo mode on before it off, a picker or an Adjust photo mode (decision 124). A picker with both kinds takes an area with `area`, else a point; one kind, that kind. It starts at the picker's last point or area this session, else the default. Its tool is turned on, as darktable's is, and its operation becomes the edited instance. `settings` are the tool's picker settings ([A tool's settings](#a-tools-settings)); `channel` is the channel tab the tool shows, Levels' and Curves'. Its first reading is applied, one completed change |
| `Point { at, done, keys }` | The active picker's point moved, a click or a drag's step; `done` on the release |
| `Area { from, to, done, keys }` | The active picker's area from one corner to the other, a drag's step or its release; any order of corners |
| `Switch` | For a picker that takes both kinds: point to area or back, each at its last place, darktable's Ctrl-click on the photo (`darkroom.c:4017-4034`), which the app sends from the photo until 105.5 (decision 105); a completed change. Refused for a picker that takes one kind (below) |
| `Reset` | The picker's default for its kind: the default area, darktable's right-click on the photo with an area (`darkroom.c:4125-4132`), or the default point, which Delete alone reaches, darktable's right-click doing nothing with a point; a completed change |
| `Settings { tool, settings }` | The tool's picker settings changed: kept, and the tool's latest reading measured applied again where its pick reads them, as Exposure's target lightness in correction mode applies again (`exposure.c:1154-1176`). The session keeps each tool's latest reading after its picker turns off, for the photo, as darktable keeps `picked_color`; with none, nothing is applied |
| `Channel { channel }` | The channel tab the active picker's tool shows changed, as the client sends `settings`; kept for its next pick, applying nothing, as darktable's tab switch applies nothing (`rgblevels.c:756-766`) |
| `Off` | The active picker off; its point and area kept for its next `On` |
| `Once { mode, region, keys, settings, channel }` | A one-shot pick, a tool's picker on for one reading of `region`, a click's point read as darktable's click reads it, its pick applied, then off, one completed change and one step where it changes the edit, none where it changes nothing; its picker's own point and area untouched ([A one-shot pick](#a-one-shot-pick)) |

- **Built,** in the details:
  - `Point` and `Area` set the active picker's point or area and make it measure that kind, its other place kept.
  - `Switch` changes the kind, for a picker that takes both and the Colour picker's.
  - A tool's picker that takes one kind keeps it (decision 105's 105.3). Its `Switch`, a `Point` for an area picker and an `Area` for a point picker are refused (below). darktable's Ctrl-click on the photo differs: it switches the primary sample whatever its picker (`darkroom.c:4017-4034`).
  - `Once` is unchanged: it reads one region once and moves no picker's kind.
  - `On` for the picker already on starts it again, its first reading applied.
  - `Off` with no picker on changes nothing and sends nothing. `Channel` with none on changes nothing.
  - `Settings` with no reading of the tool kept, or none whose picker reads a setting named, applies nothing.
- **Refused,** each as `SessionError::Refused` with the command's number:
  - `On` before the photo is live (`NotLive`).
  - `On` for a tool's picker on a photo open for viewing only (`ViewOnly`), as commands on the edit are (decision 77).
  - `On` while `Hide`, for H's planned peek, hides a tool (`Hidden`, decision 78: it would read the view and write the edit; [history.md](history.md#commands)).
  - A picker no tool declares, or whose operation the plan lacks after its tool is turned on (`UnknownPhotoMode`).
  - A point or area command, `Switch` or `Reset` with no picker on (`NoPicker`), or with an Adjust photo mode on (`NotPick`, decision 124). The exception is `Point` while the Adjust photo mode on reads: it takes it as its fixed place, and `Area` is still refused (decision 139; [session-protocol.md](session-protocol.md#photo-modes)).
  - `On` or `Settings` naming settings the tool's pickers do not read (`UnknownSetting`).
  - `On` for a picker its tool says is not ready for the settings sent (`NotReady`, `ProcessingTool::picker_ready`, decision 88), as Exposure's toward a reference with none set.
  - `On` for a picker its tool does not offer over the edit as it stands (`ProcessingTool::available`) is `NotReady` too. A picker that is on and that a command on another tool takes away turns off as that command lands. White Balance's does so once Colour Calibration adapts from a light of its own.
  - `Switch` for a tool's picker that takes one kind, and `Point` for an area picker or `Area` for a point picker (`OneKind { takes }`, decision 105). The error names the kind the picker takes: "the colour picker takes only an area". The picker's kind and place are left as they were, nothing is read or applied and a drag under way goes on. `NoPicker` comes first.
- **The region** is in the photo's coordinates, clamped to 0 to 1. A drag sends its steps with `done: false` and its release with `done: true`; the session makes the steps one gesture.
- **An Adjust photo mode that reads** (decision 139; [session-protocol.md](session-protocol.md#photo-modes)) takes `Point` as the point it fixes, and `Pointer` as the pointer's, no picker's, and refuses `Area` (`NotPick`).
  - The fixed point is kept in the original image's coordinates, as a picker's point is ([Regions](#regions)).
  - The pointer's is kept in the photo's, and mapped back through the live frame's geometries each time it is measured.
  - Each is mapped forward into its operation's input as each plan holds it, by the box a picker's point makes there.
  - Each is read by its tool's readout, not by this reduction, with one sample-only render a turn where a place moved with no edit.
- **Keys** ride with every command that can apply a reading, so a tool reads them as darktable reads the modifiers when its reading arrives: Colour Balance's hue picker takes the colour itself with `command`, else its opposite (`colorbalancergb.c:1289-1290`). On the photo a Ctrl-click is a plain click carrying `command`, for every picker (decision 105; built for a picker that takes one kind, 105.2; one with both still sends `Switch` until 105.5).

```rust
pub enum SamplesCommand {
    Add,
    Lock { id: u32, locked: bool },
    Load { id: u32 },
    Store { id: u32 },
    Remove { id: u32 },
    Clear,
}
```

| Command | What it does, after `libs/colorpicker.c` |
| --- | --- |
| `Add` | The active picker's point or area as a new stored sample, unlocked, last in the list, with the active picker's denoise (`_add_sample`, `:597-673`, `:613`); refused with no picker on, as darktable's add button is insensitive then (`:268-269`) |
| `Lock { id, locked }` | A sample locked keeps its reading and is no longer measured (`:527-531`) |
| `Load { id }` | darktable's first right-click on a sample's patch (`:539-582`): the sample's place into the Colour picker's own picker, turning it on whenever it is not the active one, a tool's picker on then being turned off; the sample marked loaded. On the photo, a right-click on a sample while samples are shown loads its place into the active picker instead, whichever it is, only where its kind is one that picker takes (`darkroom.c:4087-4123`) |
| `Store { id }` | darktable's second right-click while a sample is loaded (`:543-558`, `:573-582`): the Colour picker's place into the sample, then the Colour picker's picker turned off |
| `Remove { id }` | The sample gone (`:508-521`) |
| `Clear` | Every sample gone and the Colour picker's picker off, its reset (`gui_reset`, `:887-929`) |

**Ids and numbers.** `id` is a sample's stable handle in commands and events, counting from 1 in the session and never reused. The number shown beside a sample, and in its accessibility names, is its place in the list, from 1, as darktable lists them, so removing one renumbers those after it.

#### Events

Two facts ([decision 59](decisions/0059-one-event-system.md)), each its whole topic:

```rust
/// Fact::Picker. `None` while no picker is on.
pub struct PickerReading {
    /// As `Frame::through` counts them, every command the session had applied when it measured: the frame's, and any after it that rendered nothing.
    pub through: u64,
    pub mode: PhotoModeRef,
    /// As drawn, in the photo's coordinates.
    pub region: Region,
    /// A module picker's statistics at its operation; `None` for the Colour picker's.
    pub tool: Option<ToolReading>,
    /// The frame's colour under the region; `None` until measured, or where the region misses the frame.
    pub frame: Option<FrameReading>,
}

pub struct ToolReading {
    /// `None` where the region misses the operation's image, as darktable's empty box.
    pub input: Option<Stats>,
    /// With the picker's `output` only.
    pub output: Option<Stats>,
    /// What the module's pick made of the reading for its panel; `None` where it made nothing.
    pub picked: Option<Shown>,
}

/// darktable's `lib_colorpicker_stats`: per channel, in the picker's space, the fourth
/// channel a hue moved half a turn where the space has a hue, else the stage's alpha,
/// or on a mosaic the fourth CFA colour.
pub struct Stats {
    pub mean: [f32; 4],
    pub min: [f32; 4],
    pub max: [f32; 4],
}

/// darktable's `display`, `scope` and `lab` of a sample: mean, min and max.
pub struct FrameReading {
    /// The frame's RGB, as the window shows it and the scopes count it.
    pub rgb: [[f32; 3]; 3],
    /// Each of the three converted to Lab D50, as darktable converts mean, min and max.
    pub lab: [[f32; 3]; 3],
}

/// Fact::Samples: every stored sample, in the order added; its number shown is its place here.
pub struct StoredSample {
    pub id: u32,
    pub region: Region,
    pub locked: bool,
    pub frame: Option<FrameReading>,
}
```

- **Built:** `Event::Picker` with `through`, `mode`, `region` and `frame` (79.1), and `tool` (79.3); `Event::Samples` comes with stored samples (79.14). `through` is every command the session had applied when it measured: the frame's, and any after it that rendered nothing, so a reading of the frame shown after a move includes the move. A command that changes nothing brings no reading with a newer `through`, so a client must not wait for one. A reading goes out when its region, its tool part or its frame part differs from the last sent. The tool part and the frame part arrive apart, each in a reading carrying the latest of the other. So after a move one may carry the other's part of the last region until its own arrives. A tool part's `picked` is what the last reading applied made, kept by the readings an edit caused. A `Picker` with no reading goes out in the batch that turns the picker off, its `through` every command applied then. So a client knows a picker it just turned on was turned off again before its first reading. The same holds as another photo opens before that photo's events, when the readings on their way are dropped.
- **`Event::Picker { through, reading: Option<PickerReading> }`** is sent when a picker turns on, once its first reading arrives; after each reading that changed its tool part or its frame part; and with no reading as it turns off. During a drag of another tool the frame part changes every frame, so a reading follows each frame while a picker is on, about 200 bytes.
- **`Event::Samples(Vec<StoredSample>)`** is sent after each command that changes the list and after each frame that changed an unlocked sample's reading.
- **Order:** a reading after the `Frame` it measured, as the scopes' readings come, and before the `Values` of the change a pick applies. Readings of a photo that closed never arrive.
- **The types** live in `apertrust_engine::picker` and `apertrust_tools::pick`, re-exported by the session: plain data that moves into `apertrust-protocol` unchanged. `Region`, `PickKeys`, `Stats` and `Shown` are `apertrust-tools`'s, since `ProcessingTool::pick` takes and gives them.

#### Turning off

The session turns the active picker off, sending a `Picker` with no reading and a `PhotoMode` with none on or the photo mode now on, when:

- `Off`, or `On` for another photo mode, a picker or an Adjust photo mode (decision 124);
- another photo opens, or the photo closes (`darkroom.c:1100-1102`);
- its tool changes by any command other than its own picks, as `dt_iop_gui_changed` and `gui_update` reset it, unless the picker is `keep`, darktable's "keep-active". Such a command is a control set, reset or kept, a preset, `ResetTool`, `Reset`, Undo, Redo or a `GoTo` that changes it;
- its tool turns off, since darktable picks only while the module is enabled (`pixelpipe_hb.c:1194-1196`).

Built (79.3, and Undo, Redo, `GoTo` and the history's rewrites with decision 104's 104.5): each turns it off where it changes the picker's tool. A command on the edit that names the picker's tool turns it off once applied, never one that is refused. Those commands are `SetControl`, `SetControls`, `ResetControl`, `ResetTool`, `SetTool`, `Keep`, `ApplyPreset`, `CancelGesture` and `Enable` (decision 115), and `Reset`. So does each such command inside a `Step`, once the `Step` is applied, its end through the `Step`. A switched tool turns off only through such a command, so that covers it. `Set`, of an operation's parameter, names no tool.

**Focus is the client's,** as the desktop-architecture skill has it: Apertrust has no focused tool. In place of darktable's module losing focus (`imageop.c:2414-2416`), the app sends `Off` in these cases:

- While a tool's picker is on, when another tool's control changes, or when the picker's own tool's section is collapsed in the Tools panel. The section is collapsed by its header, or by another's opening while Open one processing tool at a time is on ([gui.md](gui.md#one-tool-model)). This holds whichever door turned the picker on (decision 104).
- While the Colour picker's picker is on, when any tool's control changes, unless Restrict scope is on, as darktable's any focus change (`imageop.c:2393-2395`). It also sends `Off` when the Colour picker's own section is collapsed, Restrict scope or not.

That is one rule for every picker, with Restrict scope the Colour picker's opt-out from other tools' changes. Planned, the Colour picker's with its section (79.16). A script that never focuses keeps the picker through focus changes. The session's own turn-offs above still end it.

An Adjust photo mode turned on, by its cursor or its button, as Rotate and Perspective's Freehand rotation, ends the picker in the session as any `On` does. A picker turning on ends an Adjust photo mode, and an advanced picker leaves the well on Select where the Adjust photo mode's cursor was chosen. One photo mode is on at a time (decision 124; [cursors.md](cursors.md#photo-modes)). Only a picker ends as its section collapses: an Adjust photo mode stays on through it. An Adjust photo mode ends on another tool's write and on its own tool's reset, as [cursors.md](cursors.md#photo-modes) says.

#### What a pick writes

**The session applies a tool's reading itself,** on the engine thread, as the reading arrives: it calls the tool's `pick`, a pure function as `bind` is, and applies what it returns to the edit. Every client gets the same write; no client runs tool code.

- **Which readings apply,** darktable's `_record_point_area` rule (`color_picker_proxy.c:76-104`, `:305-327`):
  - the first reading after `On`;
  - the reading after each `Point`, `Area`, `Switch`, `Reset` or `Load` that moves the place;
  - the reading after a `Point` or `Area` that leaves the place where it was with other keys than the latest reading's, as a Ctrl-click on a one-kind picker's area does (decision 105);
  - after `Settings`, its last reading again;
  - a `Once`'s one reading ([A one-shot pick](#a-one-shot-pick)). A reading measured because an edit changed the operation's input is sent, never applied, so a pick never feeds back on its own write.
- **A pick is a change of source Auto** ([history.md](history.md#merging-consecutive-changes)), its target the picker. A drag's readings are one gesture: each `done: false` region's pick is a gesture's change and the `done: true` region's completes it, one step, merged with a quick repeat on the same picker as a control's change is (decision 78). `On`, `Switch`, `Reset`, `Load` and `Settings` are completed changes, and so is `Once`, its turning on of the tool included, with no target, so it never merges. Where a release's region equals the last measured and it carries the latest reading's keys, no new reading is due, and the session completes the gesture with the values already written. With other keys a reading is due, as for a press with other keys.
- **It counts as the `PhotoMode` command that asked for it** for `through` and merging: the `Values` after it includes that command, and its step joins the gesture that command continues ([history.md](history.md#merging-consecutive-changes)).
- **A switched tool turns on** with the pick, as with any write of its controls (decision 32). It also turns on with `On` itself where the tool is off, as darktable turns the module on with its picker. That is the first step of a picker that only shows.
- **A value a pick gives that is not finite,** as `log2` of zero or less where darktable's rule has no floor, is not written. The pick's other writes and what it shows stand, so the readout still follows the area, as darktable reads it before it sets anything (`exposure.c:885-897`). A pick left with nothing to write makes no step.
- **A gesture under way is closed as a step** when the picker turns off or fails mid-drag, as any other command on the edit ends a gesture as completed (decision 42).
- **A picked value is stored as darktable stores it:** each tool's own rules apply, as in its `color_picker_apply` ([The first pass's pickers](#the-first-passs-pickers)), with no limit to a slider's soft range. The one bound is the parameter's hard limits, darktable's `$MIN` and `$MAX`, the control's range that the session already holds every value to (decisions 21 and 30). A value darktable's rule leaves past them is held at the nearer limit. A hue is wrapped onto its turn instead, the same angle. A value beyond the soft range shows as any value set from outside does: the track widens to it, its handle at the end, and the value field shows the true value, as darktable's `dt_bauhaus_slider_set` does ([gui.md](gui.md#how-the-rows-are-laid-out)).
- **Refused writes** write nothing and turn the picker off, reported as `SessionError::Refused` naming the command that asked for the reading. A tool's picker cannot turn on while the photo is open for viewing only, nor while `Hide` hides a tool from the view. A tool's picker that is on measures nothing and applies no reading while a tool is hidden, since it would read the view and write the edit. Its reading due waits until all tools are shown. The Colour picker's can turn on there, and its readings are sent.
- **A reading measured before a change** that the picker's tool has since received is dropped, since that change turned the picker off.
- **Every completing command is answered** (79.6):
  - A tool picker's `On`, `Switch`, `Reset` or a move's release gets a `Saved` through it once its drag is complete, released with no reading of it to come.
  - `Settings` is answered at once where no change of the edit's own is unsaved, whether it applies a pick or not. The answer is the pick's write. Where it wrote nothing, the edit is reported held, as after a cancel, or written again where its last write failed. While a change of the edit's own is unsaved, as a slider's gesture under way, the answer is that change's save.
  - A picker turned off or failing answers one still owed the same way. A write handed over while a command's pick is still to come is through the command before it, never answering it early. So the app waits for each as for any completed change, Saving… showing and Quit waiting to report a failed write, and none is left waiting. The Colour picker's commands write nothing and are never waited for.
- **Built** (79.3, and since the history is saved, 9.5): what a picker wrote is made one step of source Auto where the session saves it. Each drag's picks are handed to the writer below, and `On`, `Switch`, `Reset` and `Settings` save theirs. A step is unmerged with a quick repeat until a pick's own gesture and target come ([history.md](history.md#what-makes-a-step)). A pick is written as a change with no follow writes (`Edit::pick`), each control kept; a drag's `done: false` picks leave the edit unsaved and the release's saves it, as a slider's gesture is saved; `On`, `Switch`, `Reset` and `Settings` save theirs. A pick also ends a slider's gesture under way. Each drag is saved once, on its release, never merged with the next. `On` and a move after a release begin a drag, and each reading to apply carries its drag's number. A drag's picks are handed to the writer once it is released and no reading of it is still to come. So a release with nothing on its way saves at once, and one whose reading misses the image or whose pick is dropped saves what the drag wrote. A later drag's pick saves an earlier drag's first, as `On` and `Settings` save a drag under way before their own change. A release that the next drag's first step replaces in the same batch is not measured: its drag is saved with the writes its steps made. Readings are handed over in the order of the commands they measured, each waiting for any measured before it still on its way. So a release that needs no GPU never overtakes its drag's step, and the last reading sent carries the latest region. A reading to apply that waits for a staging buffer and is replaced by a newer one passes its application on where the newer has none. A GPU error that drops the readings on their way keeps the newest application among them for the next measurement, which stands for all of them. If the frame fails without the pickers too, the error is the frame's. If the frame renders once the pickers' reduction is left out, the pickers were to blame and are off for the session instead, as under Failures (`Engine::pickers_fail`). A picker that was on then gets a `Picker` with no reading, and nothing is asked again. A pick that panics, writes a control outside its picker's `writes`, or gives a value its control cannot take or an option the photo does not list is the tool's failure, `EditError::PickFailed`, refused as above. From `Settings`, the command is refused and the tool's picker is turned off where it is on. A hue, a control in degrees over a whole turn, wraps; every other number is held to the range the tool's values give its control now. The session keeps two readings of each tool for the photo, cleared as another opens or it closes:

  - **Its latest measured** while its picker was on, applied or not. It is darktable's `picked_color`, which every run of the pipe overwrites (`pixelpipe_hb.c:1574-1580`). `Settings` applies it again as Exposure's settings callback does (`exposure.c:1171-1175`), the reading then sent with what the pick showed.
  - **Its last applied,** with the channel tab it was read on. It is passed to `pick` as `last` while that tab is shown, as darktable's rgb levels' `last_picked_color` is (`rgblevels.c:788-796`). It is recorded only once a pick is written, so a write the edit refuses leaves it as it was.

  The tools' settings, each tool's as the client last sent them, last for the session.

#### A tool's settings

Some pickers read darktable's own settings, kept in its darktablerc and never in an edit, or Apertrust's: Exposure's Picker target, Lightness and the reference's L, Colour Calibration's Picker target, Include the Mixer, target L, h and c and the reference's L, h and c (tools rule 12; decision 27). They become settings in `settings.toml` under `[tools.<module>]`, declared in the settings schema with `owner = "tool:<id>"` (decision 43), and their rows name those settings in place of their `Row::Setting` kinds.

- The engine reads no settings file, so the client sends their values with `On` and `Settings`, as a command that uses a setting carries its value (decision 43).
- **A pick that measures** writes no control: it returns the settings it measured in `Shown::settings`, as darktable's measure modes write their target sliders and darktablerc (`exposure.c:900-934`), and the app keeps them in its settings. Exposure's measure mode is gone (decision 88); its `reference` picker measures this way, and so does Colour Calibration's Reference row's picker, darktable's measure mode, handing back its L, h and c (decision 27). A reference's values come with the open photo's path, which the app keeps beside it.
- **`Settings` hands none back:** its pick applies the latest reading again by the settings the client has just sent, `Shown::settings` empty, as darktable's settings callback runs Exposure's pick again (`exposure.c:1170-1175`). A change of Picker target or Lightness picks the last area again toward the new target.
- **Built** (79.7, and decision 88's third step), Exposure's: `tools.exposure.picker_target` (Picker target: `middle_grey`, the default, `lightness` or `reference`, `apertrust_tools::processing::exposure::PickerTarget`) and `tools.exposure.lightness` (0 to 100 %, one decimal, 50 % by default, darktable's `darkroom/modules/exposure/lightness`), generated by the `apertrust-tools` crate's `build.rs` into `apertrust_tools::settings::registry`. Each `Row::Setting` finds its setting by its id, `tools.<module>.<setting>` (`settings::setting`), and a test holds the two to agree: kind, range, step, decimals, options and default. `tools.exposure.area_mode` went with measure mode; an old key in a settings file stays as an unknown key, read as nothing and left as it is. The app's store reads them with its own (`settings::ToolSettings`).
  - A setting that one `--conf` gives keeps its value for the run, its row disabled and a measured value refused.
  - Their other rows are live, with or without a photo. A change is kept at once. Where a picker of the tool reads it, the change is sent as `Settings` with the settings the tool's pickers read, as a gesture ends. A setting no picker reads, as Crop's Show guides and last aspect, is the app's alone (`ToolSettings::of`).
  - A press on the picker sends those settings with `On`.
  - A measured setting is kept as the user's own, taken once from the reading whose pick measured it (`pickers::Picked`).
- **Built** (79.9, and decision 27's Picker group), Colour Calibration's, under decision 136's names: `tools.colour_calibration.picker_target` (Target: `neutral`, the default, `colour` or `reference`, `apertrust_tools::processing::colour_calibration::PickerTarget`), `include_the_mixer` (on by default, darktable's `use_mixing`), `target_lightness` (0 to 100, 50), `target_hue` (0 to 360°, 0) and `target_chroma` (0 to 128, 0), each with one decimal, darktable's `darkroom/modules/channelmixerrgb/lightness`, `hue` and `chroma`. The reference's settings are `reference_lightness`, `reference_hue`, `reference_chroma` and `reference_photo`. They are none until set, and are set and cleared together (`ToolSettings::set_reference`, `clear_reference`). They are kept and sent as Exposure's are. darktable's area mode and its `channel_mixing` key went. An old key in a settings file stays an unknown key. The crate's `build.rs` generates both tools' settings into one registry (`codegen::build_all`).
- **A setting's rows:** rows may follow a choice setting, shown while it holds one of the options named (`Row::WhenSetting { setting, is, rows }`), as `Row::When` follows a control: Exposure's Lightness under Picker target while Lightness is chosen. `ProcessingDefinition::check` holds the setting to a choice `Row::Setting` of the tool, shown wherever the rows are, and the rows to hold no control, since what shows on the edit never follows the app's settings. An option still to come is listed disabled, "Coming in a later version", marked in its kind's `unported`.
- **A reference** (decision 88, `Row::Reference { picker, values, photo }`) is made of settings of the tool. They are optional numbers holding an area's L, or its L, h and c in that order, and an optional text holding the path of the photo it was measured on.
  - They are set together as the row's picker hands the values back and the app adds the open photo's path.
  - They are cleared together from the row's ⋯, and kept across photos, folders and restarts: all or none.
  - So none changes where `--conf` gives one. The row, its picker and ⋯ are then drawn disabled, "Set by --conf for this run".
  - Values measured with no photo open come with no path.

  One with no path, as `--conf` gives, shows its values alone, its picker's words the option's `-no-photo` ones (`messages::picker_option_no_photo`); one measured on the open photo says "this photo" in them (`picker_option_this_photo`). Built, Exposure's: `tools.exposure.reference_lightness` (0 to 100 %, one decimal) and `tools.exposure.reference_photo`, none until set. The app sends the L with the tool's settings and never the path. It asks whether the photo is still there off the interface's thread, as each photo opens and as a reference is set (`pickers::ReferencePhotos`), and dims the name once it is gone.

#### A one-shot pick

Built (79.17), the session's side and `Region::pressed`. It is one command for a client that names a region and wants one pick: a script, the MCP or an assistant. The tool's picker reads the region, its pick is applied, and the picker is off again. That is one completed change and one history step where the tool or its values change, and none where nothing does. The reading it applies is the one that pressing the picker's button, clicking or dragging the photo there and pressing the button again applies for that region, with nothing left on. The button's way also applies a first reading at the picker's held area, which `Once` does not. The app sends it from a one-shot picker's button alone (`Picker::once`), over the whole photo ([Declaring pickers](#declaring-pickers)), as Colour Balance's Fit white point: its picker cursors are doors to `On` ([cursors.md](cursors.md)). A tool's auto adjust of the `Pick` kind (decision 143) reads its picker the same way over its default area, darktable's 2 % to 98 % that `On` starts at. So it writes what the picker turned on there writes, inside `Command::AutoAdjust` rather than as a `Once` of its own:
- each tool's read is in pipeline order, on the render with the earlier tools' writes;
- the next is started as the one before it is handled;
- the steps each would make are held for the run's end, so all of them are one change;
- it is refused for `Once`'s reasons ([gui.md](gui.md#auto-adjust); the session's `session/auto_adjust.rs`).

```rust
PhotoModeCommand::Once {
    /// A tool's picker: the Colour picker's writes nothing and is refused, and so is an Adjust photo mode (`NotPick`).
    mode: PhotoModeRef,
    /// In the photo's coordinates, clamped to 0 to 1: a click's point or a drag's area.
    region: Region,
    keys: PickKeys,
    settings: Vec<(&'static str, ControlValue)>,
    channel: Option<&'static str>,
}
```

One command, not a sequence of the others: `On` applies a first reading at the picker's last place before any move, and `Off` drops the reading on its way. So a client would have to wait for it between them. The sequence would also move the picker's kept place, draw its marks and move the focus for a moment.

- **What it reads:** an area as sent, whatever the picker's kinds, as `Area` reads it. A point reads as a plain click there reads in darktable. For a point picker, and one with both kinds, it is the point. For an area picker, it is the area a press elsewhere starts on the photo. That area is 2 % of the photo's width each way of the point, as tall in the photo's pixels, and clamped to the photo (`darkroom.c:4064-4073`, darktable's `dx` of 0.02 and `dy` scaled by the processed width over the height). One function in `apertrust-tools`' `pick`, `Region::pressed(at, aspect)`, makes that area for `Once`, darktable's 2 % of the photo at every zoom. The app's press keeps that area's size at Fit on screen at every zoom (decision 105, [On the photo](#on-the-photo)), through `Region::around` beside it, so the two are the same area at Fit. The region is mapped back through the geometry and forward to the operation as every picker's is ([Regions](#regions)). It is measured in the fitted viewport pipe at every zoom ([The scale](#the-scale)) by a sample-only render at its operation, as `On`'s first reading is. No frame part is measured.
- **What it writes:** what the tool's `pick` gives for that reading, as the picker's first reading after `On` writes, by the settings and channel sent with it ([What a pick writes](#what-a-pick-writes)). Its tool is turned on where it is off, or applied where the history's end lies among the default steps, as `On` turns it on. The turning on and the pick's writes are one completed change of source Auto, one step of its tool. Planned with MCP (decision 108): from an agent, the change is of source Assistant with the request's note, `Once` carrying the source and note it sends. The turning on is held until the pick is written or found to write nothing. So it is a step of its own only where a command comes first (Ended early, below). Where the pick writes nothing, the step holds the turning on alone. Where it neither turns the tool on nor writes, there is no step.
- **The step has no target,** as `Reset`'s has none ([history.md](history.md#merging-consecutive-changes)): two one-shots never merge, since each is one deliberate press, and one Undo takes back each that makes a step.
- **Then it is off:** once its reading is applied, arrives with nothing to apply, or misses what it reads, as in a tiled viewport's raw stage ([Memory, strips and failures](#memory-strips-and-failures)). The picker's own point and area are left as they were, so its next `On` starts where the person left it.
- **Its events,** in the batch its reading arrives in: `Event::Picker` with its reading, its region as drawn and its tool part with what the pick showed (`ToolReading::picked`), so the tool's warnings follow it as they follow any pick, with no frame part. Then come the change's `Values` and `History`, then its `Frame`, then `Event::Picker` with no reading. A client that keeps only a fact's latest value misses the reading, and with it the warnings, though not the change it wrote.
- **Answered** as `On` is: a `Saved` through it once its write is handed over, or the edit reported held where it wrote nothing ([What a pick writes](#what-a-pick-writes)).
- **Refused,** writing nothing, with `On`'s reasons:
  - before the photo is live (`NotLive`);
  - on a photo open for viewing only (`ViewOnly`);
  - while `Hide` hides a tool from the view (`Hidden`);
  - for the Colour picker's picker, one no tool declares or one whose operation the plan lacks (`UnknownPhotoMode`);
  - for settings its tool's pickers do not read (`UnknownSetting`);
  - for a picker not ready with the settings sent (`NotReady`);
  - once the pickers have failed (`SessionError::Pickers`).
- **It turns a picker on off first,** as `On` does. A one-shot still waiting for its reading is among them, and then writes nothing but its turning on. So a second one-shot sent before the first's reading arrives is the one read. Planned with MCP (decision 108), an agent's `Once` never turns the person's live picker off: it is refused, `PhotoModeInUse`, while a picker another client turned on is on, and, `GestureUnderway`, while another client's gesture is under way ([session-protocol.md](session-protocol.md#gestures)). Already waiting for its reading when another client's gesture begins, it is ended by that gesture's first change, as a command on the edit ends one early: its reading never writes, so the person's drag is never split. Where a command of the person's on the edit leaves it on and its reading then writes, it splits as below where it turned its tool on, both steps the agent's. The agent's Undo takes back the pick alone, its newest change. The turning on stays, under the person's change, for the person to undo. That is the one case where an agent's request takes more than one Undo ([history.md](history.md#commands)). With its tool on already, its pick is its one step. Ended outright first (`Off`, another photo, a close), its reading never writes: its turning on, where it turned its tool on, is its one step, and otherwise it makes none.
- **Ended early** as any picker is ([Turning off](#turning-off)): `Off`, another photo, a close, a second one-shot, or a command on the edit naming its tool before its reading arrives ends it, what it turned on a step of its own, as a picker's gesture under way is. Undo, Redo, a `GoTo`, Compress, Truncate and Discard History end it too, before they act, so its reading never writes over the edit they leave. Any other command on the edit before then makes its turning on a step of its own too, before that command's and never taken into it. The one-shot stays on, and its pick is a step of its own where it writes once its reading arrives.

**Against the live picker:** `On`, a click or drag at the same place and `Off`, as the button or the cursor and the photo send them, read the same region. A click's region at Fit is the app's click's area, `Region::pressed`'s (decision 105), and the values written are those of the reading. The button's way differs in two cases:
- its first reading is at the picker's kept place, applied before the click (Exposure's black level among what it writes);
- a click on a kept area's corner moves that corner instead of starting a new area.

### The tool side

#### Declaring pickers

A tool's definition lists its pickers, each darktable's `dt_color_picker_new` call:

```rust
pub struct Picker {
    /// snake_case and unique among the module's pickers, a namespace of their own: one on
    /// a slider's quad takes its control's id, as Exposure's `exposure`.
    pub id: &'static str,
    /// The operation whose input, and with `output` output, it reads: one the module owns
    /// a parameter of.
    pub operation: &'static str,
    /// darktable's POINT, AREA or POINT_AREA.
    pub kind: PickerKind,
    /// DT_COLOR_PICKER_DENOISE.
    pub denoise: bool,
    /// DT_COLOR_PICKER_IO.
    pub output: bool,
    /// darktable's picker_cst.
    pub space: Space,
    /// darktable's "keep-active": stays on when its module changes.
    pub keep: bool,
    /// The controls its pick may write; empty for one that only shows.
    pub writes: &'static [&'static str],
    /// The module's settings its pick reads.
    pub settings: &'static [&'static str],
    /// The choice setting whose option chooses its tooltip and its hint in the viewer bar.
    pub words_by: Option<&'static str>,
}

pub enum PickerKind { Point, Area, PointArea }
pub enum Space { Operation, Lch, Hsl, Jzczhz }
```

- **`ProcessingDefinition::pickers`** holds them. `ProcessingDefinition::check` holds each to its tool:
  - `writes` are among its controls and `settings` among its settings, each once;
  - `words_by` is a choice setting of the tool;
  - each picker is in exactly one place, a row or a drawn preset row's option that turns it on, and a row of pickers holds at least one;
  - a one-shot picker is on a line's end or a collapsible or options group's header, an icon or a text, with no cursor.

   `check::accept`, which knows the operations, holds the rest: the operation one the tool owns a parameter of, and a mosaic, the raw stage's, read only in `Space::Operation` with no denoise (darktable's denoise is 4-channel only).
- **Where its button sits:** a `Picker` end item (decision 107, [gui.md](gui.md#line-rows-and-end-items)), at a slider's end, on a line row (`Row::Line`) or at the end of a preset row (`Row::Preset { end }`, White Balance's Light). A picker declared one-shot (`Picker::once`, its face an icon or a text, as an action's) is never left on. Its press sends `PhotoModeCommand::Once` over the whole photo with the settings its tool's pickers read, as `On` sends them ([A one-shot pick](#a-one-shot-pick)). Its button is never lit. Examples are Colour Balance's Fit white point, a wand on the header of its Tonal ranges group (a group's `ends`, which works with the group closed). Another is Levels' Fit to photo, Whole photo, a wand on its line (built, with Levels):
  - **A slider's `end`, `End::Picker(id)`** (`Slider::end`), and on a preset row where a tool needs one (`Row::Preset { end }`, `End::Picker`): darktable's quad (`dt_color_picker_new` on a bauhaus widget, `color_picker_proxy.c:411-427`). Its tooltip is `picker-tip`, "Pick colour from the photo", where the tool sets none;
  - **A line of pickers, `Row::Line { start, readout, end }`.**
    - Its `start` is `LineStart::None`, a `Label(id)` or Curves' `CurveReadout`, the Input and Output of the point at hand on its curve.
    - Its `end` holds the `Picker` end items. Levels' Black, Grey and White are a `LineStart::Spread` line, each its label then its button across the line's width ([gui.md](gui.md#line-rows-and-end-items)).
    - A line has an optional label at the start, or a readout in its place, and the picker buttons at the row's end, darktable's toggle buttons packed in a box (`:394-410`). Examples are AgX's Fit to photo, Curves' Point and Area under its curve, and Colour Calibration's readout row.

    A readout (`ReadoutDef { id, texts, decimals, swatch }`) is a text and a swatch the tool computes from its values with `ProcessingTool::readout`, pure as `view` is. It gives one of its texts with its number, and the swatch's colour (`pick::Readout`). The session reports it with the tool's state (`ToolState::readouts`), and the app draws it, the swatch a square before the text. Its words are `tool-<tool>-readout-<id>-<text>`, its number `$value`, with `-promise`, and the swatch's `tool-<tool>-readout-<id>-swatch`. `ProcessingDefinition::check` holds the row to no label beside a readout, a readout to texts each named once, and its id to be unique among the tool's readouts.
  - **`PresetRow::pickers`**, an option of a preset row that turns a picker on instead of writing values, as an option id and a picker id: White Balance's Light's `picked_area`, Pick an area…, as darktable's `_preset_tune_callback` presses the picker's button (`temperature.c:1921-1924` at the commit decision 27 names). `ProcessingDefinition::check` holds the option to be the row's, once, and the picker to be the tool's. It counts the option as the picker's place while the row is drawn. The exception is a row whose own `end` holds the picker: that is the picker's place then, and the option is a second door. The session lists the option as available wherever the photo can be edited (`PresetState::available`), and `ApplyPreset` refuses it, `ProcessingTool::preset` giving `None`. The app sends `On` as an area for it, and nothing while that picker is on. It draws the option disabled where its picker cannot be pressed, saying why as its button does (`Page::picker_blocked`). A script sends `PhotoModeCommand::On` itself.
- **Its words by a setting** (`Picker::words_by`, decision 88): where a pick does something different by a setting's option, its tooltip and its hint in the viewer bar say what. The messages are `tool-<tool>-picker-<picker>-promise-<option>` and `-hint-<option>` in place of `-promise`. Each of the tool's number settings is a variable of its id in the language's numbers, with its decimals only where it has them. Exposure's examples are "Make an area middle grey", "Make an area L 92 %". The viewer bar names the picker by its hint, "Exposure · Make an area middle grey". Each option of the setting has a tooltip of its own in the list, `tool-<tool>-setting-<setting>-option-<option>-promise` (`Choice::option_tips`).
- **`ProcessingTool::pick`,** a provided method that gives nothing for a picker the tool does not run:

```rust
fn pick(
    &self,
    picker: &str,
    reading: &Reading,           // input and, with `output`, output Stats
    values: &Controls,           // every control, the edit's over the defaults
    image: &ImageContext,        // the camera's matrices and the pipe's profiles
    settings: &[(&str, ControlValue)],
    channel: Option<&str>,       // the channel tab the module shows
    last: Option<&Reading>,      // the module's last reading applied
    keys: PickKeys,
) -> Option<Picked>;

pub struct Reading {
    pub input: Stats,
    /// With the picker's `output` only.
    pub output: Option<Stats>,
    /// Each channel of the operation's input where the sensor saturated, the session's.
    pub input_maximum: [f32; 3],
    /// The pipe's input profile, RGB to XYZ D50, the session's; `None` without colorin.
    pub input_profile: Option<[[f32; 3]; 3]>,
}

pub struct Picked {
    /// Each control it writes with its value, within `writes`.
    pub writes: Controls,
    /// What its panel shows of the reading.
    pub shown: Shown,
}

pub struct Shown {
    /// The module's settings a pick measured, as a measure mode sets them.
    pub settings: Vec<(&'static str, ControlValue)>,
    /// Clipped pixels, a pick held short of its target, and a pick declined.
    pub warnings: PickWarnings,
    /// Where the tone read sits on one of the tool's curves.
    pub curve: Option<CurveMark>,
}

```

- **A reading** always holds the input: a region that misses the operation's image measures nothing ([Events](#events), `ToolReading::input`), and nothing is picked from it.
- **The settings' values** are `ControlValue`s, as a `Row::Setting`'s kind is a control's.

Pure, as `bind` and `follow` are, so the tool's tests drive it with readings and no GPU. **The tool's last reading** is darktable's rgb levels' `last_picked_color` (`rgblevels.c:80`, `:788-796`), one per module, shared by its pickers. The session keeps each tool's last reading applied, for the photo, cleared as a photo opens. It passes it as `last` while the tab it was read on is shown, since each tab reads its own channel (`channel`). Apart from it the session keeps darktable's per-module `picked_color`, the latest reading measured, applied or not, which `Settings` applies again ([What a pick writes](#what-a-pick-writes)). The tool's follow writes (decision 27) do not run after a pick: a pick writes what darktable's `color_picker_apply` writes, every control it keeps consistent included, as a preset row's option does.

**Built with Exposure's redesign** (decision 88):

- **`ProcessingTool::picker_ready(picker, settings) -> bool`,** provided as true, from the tool's settings alone: whether the picker can start. The app draws one not ready disabled, its `-unavailable` tooltip saying why (`messages::picker_unavailable`), and the session refuses its `On` (`SessionError::Refused`, reason `NotReady`), so a script cannot start it either; a tool that panics there is taken as not ready. A `Settings` can leave the picker that is on not ready, as Exposure's Clear Reference does while its picker is on toward the reference. It then applies nothing and turns the picker off, reported as any picker turning off is. The picker's button is then drawn disabled with its reason, and the next `On` is refused with `NotReady`.
- **`Row::Reference { picker, values, photo }`,** a reference kept in settings ([A tool's settings](#a-tools-settings)): its picker writes no control (`ProcessingDefinition::check`, `ReferenceWrites`), it joins `Row::pickers()`, and the settings it names are the tool's, which a picker may read. Its picker's words include `-hint`, the viewer bar's name of it, "Exposure · Drag over the area to keep as the reference" (`messages::picker_hint`), and its row's words are shared (`messages::REFERENCE`).
- **`Row::PickWarnings { picker }`,** the last pick's warning lines ([gui.md](gui.md#the-rows)), naming a picker of the tool that writes controls, once (`ProcessingDefinition::check`, `PickWarnings`); its words are shared (`messages::PICK_WARNINGS`) but for the picker's own on a black moved (`messages::short_black`).
- **`Shown`** has `warnings: PickWarnings { clipped: bool, short: Option<Short { exposure, reached, target, black }>, declined: Option<Declined> }`, the first two independent, so a pick can give both; `black` says the pick moved the black too, which the short warning's tooltip adds. `declined` says the pick wrote nothing and why, `DarkArea` or `BlackTarget`, as Exposure's declines an area or a target darktable 5.8.0 finds too dark; its line comes first, naming the control left unchanged. The app keeps them per tool, cleared by the commands that change the tool's values from outside a pick (`Picked::clears`). For a picker with a `Row::PickWarnings`, the live region says the warnings first, then each control the pick changed (`pickers::pick_warning_words`, `pickers::said`).
- **`Reading`** has `input_maximum: [f32; 3]`, what each of red, green and blue of the operation's input reaches where the sensor saturated (`ImageDesc::maximum`), which the session fills in from the plan as it measures.
- **`Shown`** has `curve: Option<CurveMark { curve, low, mean, high, point }>`, built with Curves' pickers (79.12). It holds the tab's curve control, the darkest, average and brightest tone read on its axis (one tone for a point), and the input of the point the pick selected or added. The panel marks that point on the curve and selects it.
- **`Reading`** has `input_profile: Option<[[f32; 3]; 3]>`, the pipe's input profile's RGB to XYZ D50, darktable's `matrix_in` of `pipe->input_profile_info`: what colorin reports for the profile the edit chose (`Operation::input_profile`, decision 26), which the session fills in from the plan's instances as it measures; `None` without colorin. Exposure's picker reads its area through it.

#### The first pass's pickers

Each tool's picker, as the reference release declares and applies it. Every one reads its operation's input in the operation's own space unless the table says otherwise.

| Tool | Picker id | darktable's widget and kind | Writes, from the reading | Source |
| --- | --- | --- | --- | --- |
| Exposure | `exposure` | Quad on Exposure; area | Correction: Exposure `−log2(Y / Y_target)` of the mean's luminance Y, through the input profile's matrix to XYZ and made grey of its L, against the grey of the target lightness, plus the camera's bias where Undo exposure compensation is on, less the held-back exposure where Undo highlight protection is on, which the operation takes off and gives back again, unbounded by darktable; nothing written where it equals the stored value; Black, where the black the operation holds is at or above the new white `2^−e`, set to white − 0.01 (`_exposure_set_white`, `:763-779`), written as Black level correction over the photo's own black. The target lightness is Picker target's: L 50 for Middle grey, the Lightness setting for Lightness, the reference's L for Reference, the picker not ready with none set (decision 88). darktable's measure mode is gone, to the `reference` picker. Exposure's pick fills its warnings, `clipped` at 0.99 × `input_maximum` in any one channel and `short` held at ±18 EV (decision 88) | `exposure.c:866-973`, `:1211-1218`, `:763-779` |
| Exposure (decision 88) | `reference` | The Reference row's picker; area | None: measure mode's lightness of the area at the current exposure, held to 0 to 100, handed back as `reference_lightness` | `exposure.c:900-934` |
| White Balance | `spot` | Light's ◎ at the end of its row, and "Pick an area…" in its list (decision 27); area; space none, so the mosaic per CFA colour | Each coefficient `(1 / mean) / (1 / green's mean)`, held by darktable's own rule to 0 to 8, a mean of 0.001 or below taken as giving 1, green 1; `light` `picked_area`. The area comes out neutral only while every mean is above that floor and every coefficient inside 0 to 8 | `temperature.c:2043-2064`, `:2213-2226`, `:1921-1924`, at the commit decision 27 names |
| Colour Calibration | `light` | A toggle on the Adaptation tab's readout row; area | Correction: the illuminant `custom`, its x and y `D50 ∘ LMS / LMS_target` in the adaptation's LMS, each Y-normalised, the target first through the inverse mixer with Include the Mixer on (`:4286-4410`), and the temperature `_check_if_close_to_daylight` gives for them; no bound of darktable's own; toward the Picker group's Target, Neutral, Colour or a reference, always correcting, and disabled toward a reference with none set. Its `reference` picker, on the Reference row, writes nothing: it hands the L, h and c the area gives back as the reference (darktable's measure mode), no patches | `channelmixerrgb.c:4161-4421`, `:4486-4489` |
| Colour Balance | `global_hue`, `shadows_hue`, `mid_tones_hue`, `highlights_hue` | Quads on the four hues; area | The hue the opposite of the area's, its own with `command`: `atan2` of the mean's Ych in degrees plus the tool's 30° shift, plus 180° for the opposite, so −150° to 390°, which darktable stores as it is and Apertrust wraps onto 0° to 360°; the chroma the mean's chroma times its luminance, unbounded by darktable. Ych through the working profile | `colorbalancergb.c:1278-1338`, `:1875-1953` |
| Colour Balance | `white_point`, `contrast_pivot` | Quads; area | White point `log2` of the maximum's luminance (darktable's white fulcrum); Contrast pivot the mean's luminance (its contrast grey fulcrum); neither bounded by darktable | `colorbalancergb.c:1324-1333`, `:2019-2024` |
| Dynamic Range, AgX | `agx_white_point`, `agx_black_point` | Quads on White point and Black point; area, denoised | `log2(max(ε, v) / 0.18)` of the channels' largest maximum, or of the smallest minimum, floored at AgX's `_epsilon` first (`agx.c:1110`, `:1126`), scaled by 1 + Fit margin, held by darktable's own rule to −20 to −0.1 EV for black and 0.1 to 20 EV for white; then the pivot kept at its exposure, held within the new range (`_update_pivot_x`); Curve y gamma left alone, as Keep S-shape leaves it (`agx.c:2657-2690`; `docs/tools/agx.md`, deliberate difference 3; decision 63) | `agx.c:1103-1133`, `:1021-1040`, `:2043-2057` |
| Dynamic Range, AgX | `agx_fit_to_photo` | Fit to photo, a toggle at the end of a line of its own; area, denoised | Both at once; Curve y gamma left alone, as above | `agx.c:1135-1160`, `:2072` |
| Dynamic Range, AgX | `agx_subject_exposure`, `agx_subject_brightness` | Quads on Subject exposure and Subject brightness; area, denoised | The pivot at `log2(max(ε, Y) / 0.18)` of the mean's luminance through the working profile, floored at `_epsilon` (`:1178`), held by darktable's rule within black and white relative exposure; with Subject brightness, also the output the curve made from the values before the pick gives at the new pivot's place, raised to the curve's gamma, the one darktable's `gui_changed` keeps in `p->curve_gamma`, so the curve's linear output there, before the look, stays what it was; Curve y gamma left alone, as above | `agx.c:1171-1220`, `:1823-1840` |
| Curves | `point` | An icon under the curve, its name in the tooltip, only the icon in the accent colour while on; a point; read at the input of the shown tab's instance (decision 140): that channel on Red, Green and Blue, luminance on Luma and RGB | The curve point at the picked tone selected, or one added there, ready to drag or nudge, the segments beside it reshaping by at most 0.062 of the axis (Curves' T7); the graph marks the reading | darktable's show color, `rgbcurve.c:1496-1503`, `:930-1035`; [tools/curves.md](tools/curves.md#under-the-curve) |
| Curves | `area` | As `point`, an area | As `point`, at the area's average; its darkest to brightest tones shaded on the curve, the minimum and maximum of the tab's tone in `Space::Tone` on Luma and RGB, of its channel on Red, Green and Blue, a line at the average | As `point`; darktable shades the red channel's range on a linked curve |
| Levels | `black`, `grey`, `white` | Black, Grey and White, each its word then its pipette across a line (`LineStart::Spread`, decision 107); point | The shown tab's channel at its instance (decision 140): its own on Red, Green and Blue, luminance on Luma, where darktable reads the first channel for every tab (`*self->picked_color`, `:786`); its mean applied only when it differs from the tool's last one picked (`last`, `:788-796`): black takes it unless it is above grey, then grey − `FLT_EPSILON`; grey takes it only if it lies between black and white, otherwise it is left unchanged; white takes it unless it is below grey, then grey + `FLT_EPSILON`; a step only when a level changed (`:832-837`) | `rgblevels.c:774-838`, `:1068-1077`; [tools/levels.md](tools/levels.md#the-pickers) |
| Levels | `fit_area`, `whole_photo` | Fit to photo's line: Fit to an area, an area picker, and Whole photo, a one-shot pick over the whole photo (`Picker::once`) | Black the shown channel's minimum and white its maximum, each clamped to 0 to 1, grey halfway (`_auto_levels`); nothing where the maximum is not above the minimum | `_auto_levels`, `_auto_levels_callback` and the region button, `rgblevels.c`; [tools/levels.md](tools/levels.md#the-pickers) |

- **AgX's Fit margin** is the margin of the pickers and Match Exposure only (`docs/tools/agx.md`, Gaps 2; decision 63): it scales the range a pick or Match Exposure writes and writes nothing itself.
- **White Balance's Light** shows "Pick an area…" after a pick, as darktable's combobox shows it at once (`temperature.c:2062` at the commit decision 27 names). Its stored `light` is `picked_area`. Choosing "Pick an area…" turns the picker on, as darktable's `_preset_tune_callback` does (`:1921-1924`). That holds only in the session it was picked.
  - Whenever history's saved state is read again, as darktable redraws the module, the label is the mode, as master's `gui_update` names it (`:1341-1459`). That happens as the photo opens and after Undo, Redo or a `GoTo`.
  - From image area is no mode of its own there, so a picked balance reads Custom, darktable's user modified (`:1446-1447`), whatever its coefficients.
  - The stored `light` is Custom too, in the session's edit. It is saved only with White Balance's own next change, never as a step of its own, and nothing is written on open (`docs/tools/white-balance.md`, After a pick).
- **Levels' picked point** is stored by darktable's rule above, with no other bound than its parameter's 0 to 1, as `docs/ports/rgblevels.md`'s Tool binding notes state. A tab that plans no instance (Levels at its defaults) is read where its operation would run.

#### Later tools

| Tool | Pickers | Brings |
| --- | --- | --- |
| Dynamic Range's Filmic | Grey, white and black of the scene, and Auto tune levels, darktable's quad on an empty combobox used as a label, a line row with its label and the picker at its end as AgX's (decision 107); area, denoised (`filmicrgb.c:4365-4420`, `:2701-2714`) | Nothing new |
| Colour Equalizer | Range shift's quad (darktable's node placement), point or area, denoised, in JzCzhz, keep-active, showing the hue on the graph; White point's (darktable's white level), area (`colorequal.c:3003-3012`, `:3094`, `:2541-2560`) | `Space::Jzczhz` |
| Blending (Phase 4) | Show colour, point or area, output too, keep-active, and set the range from the area, each in the blend space (`blend_gui.c:2578-2595`, `:1757`) | `Space::Lch` and `Space::Hsl`; a layer's instance in `PhotoModeRef` |
| Colour Calibration's colour checker | Its patches' means through the chart's frame | Many boxes in one reading |

**Layers** (Phase 4) add the instance to `PhotoModeRef::Tool`: a layer and an instance, as history's entries gain them, the reading taken at that instance's place.

### The picker button

A component of `apertrust-ui`, `PickerButton`, an `IconButton` toggle that draws no engine type: the renderer hands it whether it is on and enabled, and it reports what was pressed.

- **Its look:** Lucide's `pipette`, its icon 14 points as every icon in a tool's rows (`IconButton::in_row`). It is 18 by 18 in a slider or choice row (before the value or the option, gui.md, How the rows are laid out) and in a line of pickers.
  - A picker may name an icon of its own in its place, `Picker::icon`, one of `ButtonIcon`'s. Curves' Area and Levels' Fit to an area use the pipette with a frame's four corners (`PickArea`), so an area picker tells apart from a point picker.
  - Otherwise a picker with a cursor in the well shows its cursor's icon (`pickers::badge`, the one lookup the pointer's badge uses too). These are White Balance's thermometer, Exposure's star and triangle, Colour Calibration's two bars and Colour Balance's hue pickers' discs, each filled to say its tones. So the button and the cursor, two doors to one picker, look alike.
  - A picker with neither, Curves' Point and every other, is the pipette.
  - While on, a marked icon is itself in the accent, with no plate, as it has no filled form.
  - darktable's rgb curve's create-curve picker, which Curves leaves out, draws its set-values shape (`dtgtk_cairo_paint_colorpicker_set_values`).
- **Its states:** an icon button's, with no plate (decision 81; gui.md, Checkboxes, text buttons and icon buttons):
  - off: the outlined pipette in secondary text;
  - under the pointer: the same in `text_strong`;
  - held down: in `accent_text`;
  - on, while picking: the filled pipette (`pick-filled`) in `accent_text`, under the pointer too;
  - disabled: dimmed, on a photo not yet live and, for a tool's picker, on a photo open for viewing only, with the tooltip saying why;
  - focused: the focus ring.
- **One of two doors** (built, decision 104's 104.5 and 104.6): the picker's cursor in the Toolbar's well is the other ([cursors.md](cursors.md)). Both send the same `On`; the button is on and the well's face chosen exactly while the picker is on, and either turns it off. Both show the same icon where the picker has a cursor with one of its own. Both are in the accent while on: the button shows its filled pipette, or the cursor's icon itself where that has no filled form, and the face shows its icon with a heavier stroke.
- **Its tooltip** is the tool's own words for what a pick does, in a photographer's words and never naming darktable (decision 172): "Sets White point from the brightness of an area you pick." For a picker with both kinds, it ends with darktable's "ctrl+click or right-click to select an area". On a quad it ends with "ctrl+click to select an area" (`colorequal.c:3010-3011`). It reads Cmd-click on the Mac. Where darktable's own tooltip already holds that line (`rgbcurve.c:1500-1501`, `libs/colorpicker.c:778`), the tool's message holds only its first line and the button adds the rest.

| The user | `PickerAction` | Command |
| --- | --- | --- |
| Clicks it while off | `On { area: false }` | `On`: a point, or the picker's one kind |
| Right-clicks a toggle button, or Ctrl-clicks either (Cmd-click on the Mac), Ctrl alone held | `On { area: true }` | `On` as an area where the picker has both |
| Right- or middle-clicks a quad | As a click | |
| Clicks it while on | `Off` | `Off` |
| Space or Enter while focused | As a click | |
| Shift+F10 or the Menu key while focused | `On { area: true }`, on a quad too | As above |

- **A toggle button and a quad** press as darktable's do. Its toggle button (`dtgtk_togglebutton`) takes a right-click as an area (`color_picker_proxy.c:178-179`); its quad takes every mouse button alike, the bauhaus quad calling back with no event (`:259-263`, `:422-424`), so there only Ctrl picks an area. Ctrl must be held alone, as `dt_modifier_is` compares the whole mask: Ctrl+Shift is a click. The keyboard's Shift+F10 and Menu key pick an area on both, as the app's keyboard way to one.

**Built** (79.5, `apertrust_ui::components`): `PickerButton::new(name, on)`, with `tip` (by default `picker-tip`, "Pick colour from the photo"), `point_or_area` (the tooltip's `picker-tip-area`, or `picker-tip-area-quad` on a quad, Ctrl or Cmd by the platform), `quad`, `disabled(why)`, `shortcut` and `state`; `show` gives its `Response` and a `PickerAction`, `On { area }` or `Off`. Any press while on is `Off`, a right-click, Shift+F10 or the Menu key included, as darktable's press on the active toggle button or quad (`color_picker_proxy.c:237-252`). It draws as an `IconButton` toggle (decision 81), the pipette or the icon given with `icon`. On, it is the filled pipette (`pick-filled`), or the given icon itself where it has no filled form, in `accent_text`, with no plate. At rest, under the pointer, held down, focused and disabled, it has an icon button's states. To AccessKit it is a button with its toggled state, its tooltip its description, disabled with no focus while disabled.

**Built** (79.6, the app's `tool_panel/`): a slider's `End::Picker(id)` is a `PickerButton` in its quad mode (`SliderRow::picker`, reported as `SliderAction::Picker`), and a line of pickers its label at the start and toggle `PickerButton`s at the row's end. Each is on while the mirror shows its picker on. Its full name is `tool-<tool>-picker-<picker>-full` and its tooltip `-promise` (`messages::picker`). It is disabled in these cases:
- On a photo opening, saying "Opening IMG_2041…". Within 150 ms of a switch it is drawn as on a live photo, taking no input (`Mirror::inert`).
- For a tool's picker, on a photo open for viewing only, saying which version wrote its edit.
- With the row, where its slider is.

A press sends `On` with the keys held, or `Off` for the picker on, and shows the picker on or off at once, before the session answers. The panel draws a tool's pickers only once its pick is built (`tool_panel::picker_rows::PICKING`, each tool joining with its pick: Exposure's, 79.7), so a quad with nothing behind it is never drawn. `On` carries the tool's settings as the app keeps them, and the tab shown as its channel for a picker that reads the tab's tone (`pickers::channel`, Curves' two), none for any other.

On a Mac, Control-click is the right-click, as everywhere in the app (gui.md, Popups). Turning a picker on moves the keyboard focus to the photo, as darktable gives the centre view the focus (`lib.c:1590`, `:1598`). Turned on from outside its section, by the Colour picker's Pick colour action, it is to open its tool's section if it is closed (planned with 79.16; a tool's own button sits in its open section). Turned on from the well, a tool's picker neither scrolls to nor opens its tool's section: the label on its area and the pointer's badge say whose it is (decision 104). The renderer lights every quad from the mirror's `PhotoMode` fact, its reading from the `Picker` fact, and the app sends the settings the tool's pickers read with `On`.

### On the photo

The Viewer draws the active picker over the frame, and the stored samples once they are built (planned, steps 79.14 and 79.16), and turns the pointer into commands, from the regions in the photo's coordinates that the events carry. Every mark is drawn with the design system's on-photo overlay, one line and two handles for every mark on the photo ([gui.md, On-photo overlays](gui.md#on-photo-overlays)), as the wireframe's Pickers frame draws them; the app owns the commands.

**The picker's marks,** darktable's `_darkroom_pickers_draw` (`darkroom.c:331-470`) in that language:

| Mark | Drawn as |
| --- | --- |
| The active picker's area | Its rectangle, the normal weight, with a square handle on each corner, stroked |
| A stored area | Its rectangle, secondary, dashed 4 on 4 |
| The active picker's point | A circle of radius 4 half-pixels, 16 points at Fit, with a crosshair through it of the same reach; at its centre its sampled colour |
| A stored point | The crosshair alone, its arms 5 half-pixels, 20 points at Fit, with its sampled colour at its centre |
| The sample under the pointer in the Colour picker's list | Its lines twice as thick; a point's crosshair twice as large and its centre a disc of twice the half-pixel; an area the same size, solid rather than dashed |

- **Sizes are in points,** darktable's logical pixels, as the overlay's are ([gui.md](gui.md#on-photo-overlays)).
- **The half-pixel** is half a frame pixel measured in points, rounded, never less than 4 points, as darktable's `half_px`, so the marks keep their size at Fit and grow only once a frame pixel spans 9 points or more.
- **The centre,** darktable's rule (`darkroom.c:458-465`):
  - while a frame pixel spans under 7 points, its half rounding below 4, a disc of radius 4 points;
  - from 7 points on, a square one frame pixel wide whose top edge runs through the point, showing the very pixel sampled;
  - for the sample under the pointer, a disc of twice the half-pixel.
- **The sampled colour** is the sample's frame mean, or the statistic the Colour picker shows: with the mask's display colour, the only colour the overlay puts on the photo.
- **When:** the active picker while it is on; the stored samples while Show samples on the photo is on, else only the one under the pointer in the list (`darkroom.c:801-829`). Nothing is drawn while the photo is not live (decision 77).
- **Built** (79.5): `PickerMarks::new(PickerPlace)`, `Point { at, colour }` or `Area(rect)` in the photo's coordinates, `focused`, and `paint` on the photo's `Overlay`. It draws the active area and the active point as the table does. When focused, it draws the overlay's ring round the area with its handles, or round the point's reach (`Overlay::focus_rect`, `focus_circle`). Stored samples' marks come with them (79.14, 79.16).
- **The label on the area** (built, 104.7): the active area or point carries a small label naming its tool, "White Balance", "Exposure". Where the tool has more than one picker a person can turn on, it reads "Tool · picker" as the viewer bar's `picker-bar-name` gives it, "Exposure · Reference". Where the picker's name, in the words shown, repeats the tool's, the name is written once: Exposure's own picker's label is "Exposure", not "Exposure · Exposure". Colour Balance's four hue pickers read "Colour Balance · Global hue", "Shadows hue", "Mid-tones hue" and "Highlights hue". A picker's cursor in the Toolbar's well is named by this label too (`cursors::tool_name`, [cursors.md](cursors.md#actions-and-words)). The label is a Fluent message of its own, `picker-area-label`, with the same arguments. It is `Overlay::label`'s small text in `overlay_line` over `overlay_halo`, with no interface colour. For an area it sits outside it, above the top-left corner handle, left-aligned with the handle's outer edge and 4 points above it. While the area has the focus, it sits 4 points above the focus ring. For a point it sits 4 points right of its reach, centred on it. Near the edge of the part shown it moves below the bottom-left handle, right-aligns to the right-hand handles, or for a point flips to the left. Where none fits, it goes inside the top-left corner, 6 points past the handle, kept inside the part shown where that corner is past its edge. It follows the area as dragged and is no target for a press. It is not drawn while the photo is not live or the area lies wholly outside the part shown. It is decorative to screen readers, the area's node carrying the name.
- **The pointer** (decision 130's 130.3; built): over the photo while a picker is on, before a press, the picker's own icon, `Pointer::Picker`: its cursor's icon, or the pipette, drawn as the whole pointer in the system pointer's size and palette, so it never trails the pointer and says which picker is on before the pick. Its hotspot is just past the pipette's tip, at the bottom left, and the hotspot pixel and the ring round it hold nothing, so the pixel being picked is never covered. It is the same for a click and a drag, since every picker in the well takes an area, and it never flips, since the hotspot at the bottom left reaches every edge of the photo ([gui.md, Pointers](gui.md#pointers)). While a new area is drawn, from the press past 6 points until the release, it is the crosshair alone, `Precise { badge: None }`, the label naming the picker. Over a corner of the area, and while one is dragged, it is that corner's diagonal resize pointer, `Resize(NorthWest)`, `NorthEast`, `SouthEast` or `SouthWest`, the one then moving. On Windows and Linux through egui; on the Mac through `apertrust-display`'s own `NSCursor`, unless a 240 fps video, a hand check still to do, sees AppKit's resets, where the Mac would keep the system crosshair and the overlay's badge.
- **The overlay's badge, the fallback** (built, 104.5, 104.7 and 130.3): it is used where no pointer image can be made, Touch mode, the web client, Windows' Inverted pointers, `--safe-mode` and `interface.system_pointers` among them ([gui.md](gui.md#the-pointers-fallback)). It is the system crosshair with the picker's cursor icon beside it, stroked in `overlay_line` over `overlay_halo` (`Overlay::icon`). It flips to the other side near the photo's right or bottom edge, before its drawing, a picker cursor's mark included, would leave it; the pointer's own icon has no flip. Its size and its offset from the hotspot come from the system pointer's box, half of it each, on Windows `CursorBaseSize` × the scale, in the frame's points, so it follows the pointer's size and never Interface size. It is hidden while the area is dragged, the label then doing its work.
- **The viewer bar,** while a picker is on, says which picker it is and how to use it, as the wireframe's Pickers frame has it. It is the situational part of a bar that holds no status (decision 118), and never a notice over the photo.

**The viewer bar's words,** Fluent messages in `ui.ftl`, Ctrl written Cmd on the Mac by the app's modifier rule:

| Part | Message | British English | In Touch mode, the message's id with `-touch` (decision 94) |
| --- | --- | --- | --- |
| Its start: the tool and the control or picker | `picker-bar-name` | "{ $tool } · { $picker }": "Colour Calibration · Illuminant", "Levels · Grey" | The same, with no `-touch` |
| An area picker | `picker-bar-area` | "Click for a small area, or drag one. Drag a corner to resize. Right-click resets the area. Esc ends." | "Tap for a small area, or drag one. Drag a corner to resize. Long-press resets the area. Done ends." |
| A point picker, after its own sentence | `picker-bar-point` | "{ $what } Esc ends." | "{ $what } Done ends.", its sentence the picker's `-what-touch` message ("Tap or drag the point on a neutral grey.") |
| A picker with both kinds, measuring a point | `picker-bar-both-point` | "Click for a point, drag for an area. Esc ends." | "Tap for a point, drag for an area. Done ends." |
| A picker with both kinds, measuring an area | `picker-bar-both-area` | "Click for a point, drag for an area. Drag a corner to resize. Right-click resets the area. Esc ends." | "Tap for a point, drag for an area. Drag a corner to resize. Long-press resets the area. Done ends." |

- **Done,** a text button after the words, in both modes, is the visible Esc, which Touch mode's words name. It sends `Off` as Esc does, choosing Select in the well. The focus goes back to the picker's button, or to the well's face where the well turned it on (planned, decision 94). It is a pull request of its own and needs nothing of Touch mode.
- **The words follow the picker's declared kinds** (decision 105). Built with 105.2: an area picker's and a point picker's are as the table has them, with `picker-bar-point-what` gone, since no area picker is ever a point. Until 105.5, a picker with both kinds says how to switch. Measuring an area it uses `picker-bar-both-area`, "Drag an area on the photo. Ctrl-click switches to a point. Right-click resets the area. Esc ends.", measuring a point `picker-bar-both-point` "{ $what } Ctrl-click switches to an area. Esc ends.", and in Touch mode, where a finger has no Ctrl, "Drag an area on the photo. Long-press resets the area. Done ends." and "{ $what } Done ends.".
- **The words follow the mode** (built, decision 94): in Touch mode the viewer bar takes each message's `-touch` and a point picker's `-what-touch`, in every locale (`pickers::bar_words`, its `Hands` a finger's by `apertrust_ui::mode`, a pointer's in Standard). They name Done before its button is built.

- **The picker's own sentence** names what to pick, as its row's tooltip does, as Colour Calibration's "Pick the illuminant from a neutral area of the photo". A point picker's is its `tool-<tool>-picker-<picker>-what` message, as Levels' black, grey and white have (`DT_COLOR_PICKER_POINT`, `rgblevels.c:1069`). The example is Levels' grey picker, "Levels · Grey" with "Click or drag the point on a neutral grey." A picker with both kinds, as the Colour picker, says the both kinds' words, with no sentence of its own.
- **The picker's name** is its control's full name where it sits in a quad ("Exposure", "Global hue"), else its row's or its button's words ("Illuminant", "Fit to photo", "Grey point"), `tool-<tool>-picker-<picker>-label`.
- **The Colour picker's own picker** names "Colour picker" alone.

**The pointer,** darktable's `button_pressed`, `mouse_moved` and `button_released` (`darkroom.c:3815-3948`, `:3984-4140`), while a picker is on, by the kinds the picker declares (decision 105, planned; built, as the Built list below says):

- **A click or a drag.** A press is a click while the pointer stays within 6 points of where it went down, egui's `max_click_dist`. It is judged by distance alone however long it is held, never by egui's 0.8 s click time. Past those points it is a drag until the release, wherever the pointer goes after. Until then nothing follows the pointer: what the press sent stays. The threshold is in points on the screen at every zoom, never in the photo's pixels: it measures the hand, not the image.
- **The click's area** is the size on screen that darktable's area has at Fit, at every zoom. Its half side across is 2 % of the photo's width at Fit, in points, and as tall on screen. It is round the press and clamped to the photo. At Fit it is `Region::pressed`'s area; zoomed in, it covers the same patch of the screen, not a share of the photo. The app works it out from the view and sends it as `Area`; `Once` keeps `Region::pressed`.

| The user | An area picker | A point picker | A picker with both kinds |
| --- | --- | --- | --- |
| Presses elsewhere than below and lets go within the threshold, a click | `Area`, the click's area round the press, `done: false` on the press, so the tool follows at once; the release `done: true` | `Point { at }` at the press, `done: false`; the release `done: true` | `Point` at the press, `done: false`; the release `done: true`; its area kept as the other kind's place |
| Presses elsewhere and drags past the threshold | `Area` from the press to the pointer, at least one frame pixel each way, each step `done: false`, the release `done: true` | The point follows the pointer, each step `done: false`, the release `done: true` | `Area` from the press to the pointer, as an area picker's |
| Presses within 6 points of a corner of the area shown | That corner taken, the opposite one held; past the threshold `Area` from the held corner to the pointer, the release `done: true`; let go within it, nothing sent | – | The same, while it measures an area |
| Presses on the point's mark, within its circle | – | As any press: the point there | While it measures a point, the point taken: past the threshold it follows the pointer, no area drawn; let go within it, nothing sent |
| Ctrl-clicks (Cmd-click on the Mac) | A click, `command` in its keys, read by the pick as darktable reads the modifier: Colour Balance's hue picker takes the colour itself | A click, `command` in its keys | A click, `command` in its keys: no switch |
| Right-clicks, with Show samples on the photo on, on a stored sample of a kind the picker takes | `Load { id }`, within `max(26, round(3 × zoom))` points of a point sample, `zoom` the points a frame pixel spans, so the reach grows with the zoom (`darkroom.c:4108-4113`), or inside an area sample | The same | The same |
| Right-clicks otherwise | `Reset` | Nothing | `Reset` while it measures an area; nothing on a point |
| Holds a press still | With a mouse or a trackpad, nothing more; in Standard mode egui's long press on a touch screen, a secondary click, is no right-click either, so it never resets the area | The same | The same |
| Long-presses in Touch mode, a touch held still within the threshold | As a right-click: `Load` on a stored sample (with them, 79.14), else `Reset`, in place of the click's area's release, so the lift sends nothing more (decision 94) | As a right-click: `Load` on a stored sample, else nothing, the point let go there as a release lets it go | As a right-click |

- **A picker never changes kind on the photo.** An area picker is never a point and a point picker never an area, so White Balance never reads one photosite. A picker with both kinds goes from one to the other by the gesture alone. Its button still chooses the kind it starts as ([The picker button](#the-picker-button)).
- **A stray click replaces the area** on a picker that writes, as in darktable: the area is drawn again by hand, and Undo takes back the values only, turning the picker off as any change of its tool does. A click moving the area and keeping its size is an [open question](#open-questions).

- **While a picker is on its cursor is the chosen one,** from either door ([cursors.md](cursors.md#a-cursor), decision 104), and the photo is the picker's. A right-click is the picker's too, and the photo's menu does not open then (gui.md, Context menus).
- The photo does not pan while a picker takes its drags; in a zoomed view, dragging past the view's edge scrolls it, as darktable's does (`darkroom.c:3895-3902`). Holding A pans over the picker, darktable's force-pan, and gives the photo back to it on release, the picker still on. The pointer is the picker's own icon (decision 130; built), the corner's diagonal resize pointer over a corner's handle and while it is dragged, the crosshair alone while a new area is drawn, and the hands, the badge gone, while A is held.
- **What is drawn follows the pointer at once:** the app draws the area or point it sent until a reading includes it, as the panel shows a pending value (gui.md, The renderer). So the drag never waits for a reading.

**Keys,** with the picker's point or area focused on the photo: Apertrust's own, darktable having none there, following the quality bar's "everything can be reached by keyboard". While its node has the focus, it takes these keys before the app's actions, so the arrows, Space and Backspace move the picker rather than going to the next or previous photo (gui.md, Next Photo and Previous Photo; Who owns the keys):

| Key | Does |
| --- | --- |
| Arrow keys | Move the point, or the whole area, one frame pixel; Shift ten |
| Alt+arrow keys | Move an area's right or bottom edge one frame pixel, growing or shrinking it; Shift+Alt ten |
| Space | Nothing: no switch on the photo (decision 105; built for a picker that takes one kind, 105.2; one with both still `Switch` until 105.5). The node keeps it, so Space never goes to the next photo while picking |
| Delete or Backspace | `Reset`, the picker back to its default point or area |
| Esc | `Off`, which chooses Select in the well; the focus back to the picker's button, or to the well's face where the well turned it on |

Each press is a completed change, so a held arrow's repeats merge into one step, as a slider's do (decision 78). **Esc ends the picker wherever the focus is**, not only while its node has it: a field being typed in or an open list keeps the first Esc, the next turning the picker off.

**Built** (79.6, the app's `pickers.rs`):

- **The marks** are `PickerMarks` on the photo's overlay at the frame's zoom. They show the region the reading gives or, until a reading includes it, the one the app sent. Nothing is drawn before a picker's first reading, or while the photo is not live. A point's centre is the reading's frame mean.
- **The pointer's table** as above:
  - A corner is taken where the press is strictly within 6 points of the area's nearest edge on each axis, as darktable's `MIN(dx0, dx1) < hx` (`darkroom.c:4050-4062`).
  - On the Mac, Control-click is the right-click, resetting an area.
  - A picker that takes one kind keeps it. A Ctrl-click (Cmd-click on the Mac) is a plain press carrying `command`: it makes the click's area, takes a corner or moves the point as a press without it does. Space does nothing (105.2).
  - On a picker with both kinds, Ctrl-click and Space switch (to change with 105.5).
  - A press is a click while the pointer stays within 6 points of where it went down (`CLICK`, egui's `max_click_dist`), by distance alone however long it is held. What the press sent stays until then. Past those points it is a drag to the release. The view moves past the area's edge only by a drag.
  - In Standard mode, egui's long press on a touch screen is no right-click: only the secondary button resets an area (105.1). In Touch mode the long press is the secondary press: the press it held ends there, and an area is reset in place of its release (`resets`, decision 94).
  - A new area's half side is 2 % of the photo's width, and as tall on screen, clamped to the photo. Its size on screen is the size at Fit at every zoom: `Region::around` at `PRESSED` times the photo's width at Fit over its width shown. So at Fit it is `Region::pressed`'s to the bit (`OnPhoto::fitted`, 105.4). A drag from the press makes it at least a frame pixel each way.
  - A corner taken and let go where it was sends nothing.
  - A right-click on a point does nothing.
  - Stored samples' `Load` comes with them (79.14).
- **The keys' table** as above, while the picker's node on the photo has the keyboard's focus: the focused widget keeps the arrows, Space, Delete, Backspace and Esc from the app's actions (gui.md, Who owns the keys). Egui moves no focus on them. A move holds the area inside the photo at its size. A resize keeps it at least a frame pixel. Alt with the arrows on a point does nothing.
- **Focus:** turning a picker on moves the focus to its node on the photo, once its first reading shows it; a press on the photo takes the focus too; Esc gives it back to the picker's button.
- **The label and the badge** (104.7): The label is `pickers::label`: the tool's title, or `picker-area-label` where the tool declares more than one picker (a preset row's included) and the picker's name is not the title. The badge is `pickers::badge`, the cursor's icon or the pipette. Both are drawn by `on_photo`. The label uses `Overlay::mark_label` at the region shown. The badge is the picker's pointer itself where `Shown::badge_in_pointer` says so (130.3). Otherwise it uses `Overlay::badge` at the system pointer's size while the pointer is over the photo area. It is hidden while an area is dragged.
- **The viewer bar's words** take the place of the values under the cursor ([gui.md](gui.md#the-viewer-bar)). The built ones are as the note under the table above has them, with how left out where it does not fit. The Colour picker's come with the Colour picker tool (79.16).

### Accessibility

- **The button** is a toggle button to AccessKit. It is named by its action, its full name, or, where its words follow a setting, what a pick will do ("Make an area middle grey", "Match an area to IMG_2041 (L 62 %)"). A picker that cannot start is named by why not. The button is pressed while on, its keys are its shortcuts, and its tooltip is its description.
- **The picker on the photo** is a node of its own while a picker is on, a slider-like group named "Picker area, Exposure" or "Picker point, Colour picker". Its value is the region in percent of the photo ("point at 52%, 40%", "area from 10%, 12% to 30%, 25%"). Increment and Decrement move it along x as → and ← do. The custom actions Move up and Move down move it along y. Its keys are as described. The custom actions are in the AccessKit tree but reach no screen reader until AccessKit's platform adapters pass them on (0.25's do not); ↑ and ↓ move it meanwhile.
- **Turning on and off is said** politely.
  - "White Balance on" is said as it turns on, from either door.
  - As it turns off where the person did not ask, the reason is said: "White Balance off: Temperature changed", "Exposure off: another photo". The app names the reason from what turned it off. A reason lasts only until the session answers the command it came from.
  - Another picker replacing it is said with both in one announcement.
  - The well, the pointer, the area and its label change in the same frame.
- **The reading is read out** through a polite live region, once a reading follows a move or a pick and the pointer or the keys have rested half a second. It says the Colour picker's value in its colour mode ("mean RGB 128, 120, 99"). For a tool's pick it says what the pick changed ("Exposure +0.84 EV"), from the `Values` that follow.
- **The Colour picker's rows** are labelled rows. Each sample's patch is a toggle button "Lock sample 2". Its value text is read with its mode. Its remove button is "Remove sample 2". The number is its place in the list ([Commands](#commands), Ids and numbers).
- **Colour is never the only cue:** the swatches carry their values as text, and the area's lines are drawn light over dark, visible on any photo.
- **Built** (79.6): the button and the picker on the photo, as above. The live region is a polite status. It says each control the pick changed against the values as its gesture began, with its value as its row writes it ("Exposure +0.84 EV", `picker-said-control`). Where the pick changed none, it says the frame's mean as RGB 0 to 255 ("mean RGB 128, 120, 99", `picker-said-rgb`). It speaks once a reading through the last move or press has come and the picker has rested half a second.

### The Colour picker

darktable's color picker utility (`src/libs/colorpicker.c`, in the darkroom's left panel with its history and snapshots, position 800), as the wireframe's Pickers frame has it. It is a utility tool of the Tools panel, hidden by default, in no tab of Edit. So it is in the Hidden tab and found by Find Tool… (decision 96). Its tab is to be decided. It is closed when shown and kept open or closed with the other sections (decision 38). Its rows, darktable's (`:696-865`) in the frame's order and words, top to bottom:

1. **The header,** the section's, with the picker button in it, one of the picker's two doors, the other the Colour picker's own group in the Toolbar's well, on Shift+K (decision 104's 104.8; [cursors.md](cursors.md#the-groups)): darktable's picker button. Its kind is chosen as darktable's is: a click for a point, right-click or Ctrl-click (Cmd-click on the Mac) for an area (`:775-779`). Its tooltip is darktable's but for its last line: "Turn on colour picker / Ctrl+click or right-click to select an area / Click the photo for a point, drag for an area" (decision 105). With it comes a Point | Area choice for the live sample, the keyboard's way to the other kind, sending `Switch` while the picker is on (decision 105, with 79.16). Whether it and the well's Start as are one setting is settled with the tool.
2. **One row of two choices:** the statistic, Mean, Min or Max, then the colour mode, darktable's eight: RGB, RGB %, Lab, LCh, HSL, HSV, Hex and None (`:754-773`).
3. **The live sample:** a patch 52 points square and its values beside it, one channel per line, in IBM Plex Mono and selectable (`:786-815`). A click on the patch shows and hides darktable's large patch above the rows, hidden by default (`ui_last/colorpicker_large`, `:272-283`).
4. **Add sample,** a plate button (`Button`), enabled only while a picker is on (`:816-821`, `:268-269`).
5. **The stored samples,** numbered by their place in the list, from 1, one row each, in a `section_list` (`:597-673`). A row has:
   - its number;
   - a small patch: a click locks it, with a lock drawn on it; a right-click loads it into the active picker, or stores the picker's place into it, with a store mark drawn on it while loaded;
   - its values;
   - × to remove it.
6. **Two checkboxes:** Show samples on the photo, darktable's "display samples on image/vectorscope" (`:830-840`), and Restrict the scopes to the selection, darktable's "restrict scope to selection" (`:842-853`).

- **Values,** darktable's `_update_sample_label` (`:188-259`) from the reading's statistic: RGB, each channel of `rgb` times 255 rounded; RGB %, times 100 with one decimal; Lab, L clamped to 0 to 100 and two decimals; LCh, from Lab, h in degrees; HSL and HSV, from `rgb`, hue in degrees and the rest in percent; Hex, `0x` and the three bytes clamped; None, "◎". The patch is the statistic's `rgb` as the screen shows it.
- **The tooltip** of a value, darktable's (`:356-425`): a table of mean, min and max as RGB with their swatches and hex, Lab, and the colour's name from the mean's LCh (`Lch_to_color_name`, `src/common/color_vocabulary.c`, restated in `apertrust-color`).
- **Hovering a sample's row** marks it on the photo, as darktable's `selected_sample` (`:476-506`).
- **Restrict the scopes to the selection** makes the scopes count only the Colour picker's point or area while its picker is on, as darktable's histogram does (`src/libs/histogram.c:115-160`): `Command::Scopes` gains the restriction, and the scopes' kernel counts within the frame's rectangle it maps to. With it on, another tool's control changing leaves the Colour picker's picker on ([Turning off](#turning-off)).
- **Show samples on the photo** also marks each stored sample's mean on the vectorscope, as darktable's checkbox does (`src/libs/scopes/vectorscope.c:622-640`). The mark is placed on the plane by the scopes' own `Plane` (decision 19). Curves' graph is to draw the stored samples too, as `rgbcurve.c:936-990` does.
- **Its reset** in the header sends `SamplesCommand::Clear` and sets Mean, RGB and Show samples off (`gui_reset`).
- **Its settings,** darktable's `ui_last/colorpicker_*`: the statistic, the colour mode, the large patch, Show samples and Restrict the scopes, in `settings.toml` under `[colour_picker]`, declared in the settings schema; the stored samples last only for the session, as darktable's do.
- **Actions,** darktable's: Pick colour (the button, a toggle), Add sample, Show samples and Restrict the scopes, each bindable in Settings › Shortcuts, with no default keys, as darktable has none.

### Against darktable

| darktable 5.6.2 | Apertrust | Why |
| --- | --- | --- |
| Measured in the preview pipe, downscaled throughout, the mosaic included | In the fitted viewport pipe: after the downscale at the viewport's size, in the raw stage at full resolution | Decision 63: the export's processing at the view's scale; White Balance's mean is the photosites the export reads |
| Measured on the CPU, or copied from the GPU to the host for it (`_pixelpipe_picker_cl`, `pixelpipe_hb.c:1008-1106`) | Reduced on the GPU, 48 bytes a region read back | GPU-resident pipeline (decision 8) |
| A picker's reading applied by the GUI's callback | Applied by the session through `ProcessingTool::pick`, the same for every client | Every client through the session protocol (decision 58) |
| Each applied reading its own undo record (`dt_dev_add_history_item` with no target) | A drag's readings one gesture, one step of source Auto, merged as a control's | Decision 78 |
| No keys on the photo for a picker | With its point or area focused: arrows move it, Alt+arrows resize an area, Delete resets it, Esc turns it off; the region a node for screen readers | The quality bar: everything can be reached by keyboard |
| Ctrl-click on the photo switches every picker between point and area, whatever kinds it declares (`darkroom.c:4017-4034`) | No switch on the photo (decision 105): a picker that takes one kind keeps it, a Ctrl-click a plain click carrying `command`, and the session refuses `Switch`, and a `Point` or `Area` of the other kind, for it | darktable's manual limits the switch to "modules where both modes are available"; a point on an area picker reads one photosite of the mosaic, or one pixel's noise |
| On a picker with both kinds, the kind kept until a Ctrl-click switches it | A click picks a point and a drag draws an area (decision 105, planned, with 79.16); the Colour picker tool's Point \| Area choice the keyboard's way | An area, the right sample for skin, needs no hidden modifier; these pickers write nothing |
| Any motion after a press drags (`mouse_moved`, `darkroom.c:3843-3858`) | A click while the pointer stays within 6 points, by distance alone; egui's long press is no right-click in Standard mode, and the right-click in Touch mode (decisions 105 and 94) | A click's jitter no longer replaces its area with one a pixel wide; a still finger resets it only in Touch mode, where a long press is the secondary press |
| A click's area 2 % of the photo's width each way, at every zoom (`darkroom.c:4064-4073`) | The same at Fit, and that size on screen at every zoom (decision 105, planned); `Once` keeps darktable's | Zoomed in, a click picks the patch pointed at, not a share of the photo past the view |
| The utility in the darkroom's left panel, with the history | A utility tool of the Tools panel, hidden by default, its place to be decided | One Tools panel (decision 38) |
| A picked value stored as its tool's rule gives it, past a parameter's `$MIN` or `$MAX` where the rule has no bound | Held at the nearer hard limit | Every stored value within its parameter's range (decisions 21 and 30) |
| Colour Balance's picked hue stored from −150° to 390° | Wrapped onto 0° to 360°, the same angle | Within the hue's hard limits, the render unchanged |
| A reading applied only where the point or box differs from the last applied (`_record_point_area`, `color_picker_proxy.c:76-104`), so a Ctrl-click to the same box applies nothing | `Switch` always applies the reading of the kind it switches to | Point and area are each kept in the original image's coordinates, so the other kind's place is always another region; a client never needs to know which differs |
| The box dragged on the photo padded by one full pipe's pixel on each side (`darkroom.c:3844-3858`) | At least one frame pixel each way, in the photo's coordinates | The app draws the fitted frame and knows no other pipe's pixels; the session maps the region to each buffer's pixels and makes every box at least one pixel ([Regions](#regions)) |
| A picker turned on only by its button | Also by its cursor in the Toolbar's well, the same `On`, the cursor chosen exactly while the picker is on | Decision 104: one place showing what a press on the photo does, for every owner |
| Turning a picker on gives its module focus (`color_picker_proxy.c:225-229`), and it turns off as the module loses focus (`imageop.c:2414-2416`) | No focused tool: turned on from the well, it leaves the Tools panel as it is; it turns off when another tool's control changes, another cursor is chosen, an Adjust photo mode's among them, or its own tool's section is collapsed | A cursor is a quick action; the area's label and the pointer's badge say whose picker it is |
| No label on the area | The active area or point labelled with its tool, and its picker where the tool has several | With the tool out of view, the photo still says whose picker it is |
| The default arrow over the photo while a picker is on | The picker's own icon as the pointer, its hotspot just past the pipette's tip (decision 130; built) | The pointer shows whose picker is on and where it picks, and never covers the pixel picked |
| A pick only by the live picker | Also a one-shot pick (`Once`) of one step, for scripts, the MCP and assistants | One command for a client that names a region, rather than `On`, a move and `Off` |
| A click on the active picker's button turns it off (`color_picker_proxy.c:237-252`) | `On` for the active picker restarts it, its first reading applied; 79.6's app sends `Off` for that press | Every client turns a picker off by saying so; a script that sends `On` again gets a reading again |
| The Colour picker's button at the end of its statistic and colour mode row (`libs/colorpicker.c:772-775`) | In the section's header | The wireframe's layout |
| "Live samples", "display samples on image/vectorscope", "restrict scope to selection" | Stored samples, numbered; Show samples on the photo; Restrict the scopes to the selection | The wireframe's words; the behaviour darktable's, the vectorscope's marks included |

### Where the code lives

| Part | Where |
| --- | --- |
| `Picker`, `PickerKind`, `Space`, `End::Picker(id)` on a slider or a `Row::Line`, `ProcessingTool::pick`, `Reading`, `Stats`, `Picked`, `Shown`, `Region`, `PickKeys`; `ProcessingDefinition::check`'s rules | `apertrust-tools`, its `definition` and a `pick` module |
| Each tool's pickers and `pick` | `apertrust-tools`, the tool's file |
| `Patch::of_lch`; the tools' settings' statics | `apertrust-tools`' `definition` and `pick`; its `settings`, generated by its `build.rs` from the settings schema |
| The reduction kernel | `crates/engine/slang/picker.slang`, its WGSL generated beside it; `picker::Reducer` dispatches it |
| The active picker, stored samples, regions mapped through the geometry, keys, sample-only renders, applying a pick, the events | `apertrust-engine`'s `picker` module, its types, regions and reduction, and the session's `session/pickers.rs` |
| The staging pair | `crates/engine/src/readback.rs`, shared with the scopes and readouts |
| The one photo mode on, of every kind, and `Event::PhotoMode` | The session's `session/photo_mode.rs` (decision 124) |
| The on-photo overlay's primitives | `apertrust-ui`'s `overlay` ([gui.md](gui.md#on-photo-overlays)) |
| `PickerButton`, the picker's marks, the Colour picker's rows | `apertrust-ui`'s components, in the gallery |
| The quads and rows drawn | The app's `tool_panel/` |
| The picker's mirror, its marks and commands on the photo, focus, the viewer bar's words, the live region, each tool's last pick's warnings and a pick's measured settings (`Picked`) | The app's `pickers.rs`, drawn from its Viewer |
| The tools' settings kept and their rows | The app's `settings/tool.rs` (`ToolSettings`) and `tool_panel/page.rs` |
| The Colour picker tool | The app's `colour_picker` module (planned) |
| A one-shot pick: `Region::pressed`; `PhotoModeCommand::Once` | `apertrust-tools`' `pick`; the session's `session/pickers.rs` |
| The label on the area and the overlay's badge, the fallback | `apertrust-ui`'s `overlay` (`Overlay::mark_label`, `icon` and `badge`) and the app's `pickers.rs` |
| The picker's pointer, the crosshair for an area drawn and the corners' resize pointers | `apertrust_ui::pointer`, asked for by `pickers.rs`, settled by the app's `pointers.rs`; on the Mac set by `apertrust_display::pointer`, built (decision 130) |
| The colour's name | `apertrust-color` |

### Tests

Built with 79.1:

- **The kernel** (`crates/engine/tests/picker.rs`):
  - synthetic RGBA frames reduced on the GPU against `_color_picker_work_4ch` restated with the kernel's tree, the mean, the minimum and the maximum to the bit. The boxes are one pixel at the corners and inside, a row, a column, odd sizes across workgroups' edges, the whole buffer, the buffer's edges, and 64 boxes in one dispatch and one of them alone;
  - darktable's box for a point and an area, a point on the right or bottom edge measuring nothing.
- **The session** (`session/tests/pickers.rs`):
  - every command on the frame shown, each reading's region and the frame's own statistics under it;
  - `On` taking each kind's last place after `Off`;
  - a reading not sent again when nothing changed;
  - coordinates clamped;
  - a reading after the frame it measured, never waited for, and after its `Frame` through a session's thread;
  - `On` refused with no photo and before live, for a tool's picker, and a move, switch or reset with no picker on;
  - the Colour picker's picker on a view-only photo;
  - off as another photo opens and as it closes, the readings on their way dropped, its place kept;
  - an area through every orientation, measured where it lies, and a point set on a turned photo mapped back;
  - a refused reduction turning the pickers off once, the frames going on.

Built with 79.3:

- **The kernel** (`crates/engine/tests/picker.rs`, and `picker.rs`'s own):
  - a mosaic's boxes per Bayer and X-Trans colour, each colour's photosites counted from the mosaic's place on the sensor, against `_color_picker_work_1ch` restated with the kernel's tree, to the bit;
  - denoise against `blur_2D_Bspline` restated, within 4 units in the last place;
  - a mosaic and an RGBA buffer, denoised and not, on a device binding 256 KiB, read in row windows, equal to the same buffers bound whole;
  - an operation's input and output in one reduction, each in its own place;
  - workgroups dispatched across and down under a cap on workgroups across, the same bits as in one row;
  - each colour's count against counting every photosite;
  - a region's box in a viewport buffer and in the mosaic.
- **The session** (`session/tests/pickers.rs`, with `testing::Sample`'s three pickers, Colour Balance's and a picker on temperature of the test's own):
  - `On` with no edit, a sample-only render publishing no frame, its first reading applied, then the change's values and frame, then the reading that frame measured at the operation, sent and not applied;
  - each move applied;
  - an upstream turn's reading never applied;
  - a sample-only reading equal to a render's, bit for bit, at exposure's input and output, and from the edit cache after a move;
  - a drag's steps unsaved and its release, with no move, saving once;
  - turning off mid-drag saving;
  - a switched tool turned on by `On`;
  - the picker off as its tool changes, a `Step`'s `SetTool` or `ResetTool` on it included, kept with `keep` and as another tool changes, a `Step` on two tools ending only a picker that does not keep;
  - the channel shown and the keys held as the pick reads them, a channel change applying nothing, a value past the hard limit held there;
  - `On` refused for an unknown picker, an unknown setting and, for a tool's picker, on a view-only photo;
  - the raw stage's mosaic per CFA colour against the synthetic mosaic, an empty fourth colour, a move rerunning rawprepare with no frame;
  - a release while a reading to apply is on its way saving once, with that reading, and one while only an edit's reading is on its way saving at once, the next drag's first step a step either way;
  - a picker on temperature in a tiled viewport with no highlight reconstruction reading nothing and applying nothing;
  - two steps on their way at a release saving once, nothing left to save;
  - a release whose area misses the image completing the drag's change, and one whose drag's step is still on its way waiting for it, the last reading sent the release's region;
  - a release and the next drag's first step in one batch saved apart;
  - a GPU error dropping a release that missed, the next render completing the drag;
  - `Settings` applying the latest reading measured, not the last applied, and sending its reading;
  - a refused `Settings` pick turning the picker off with the last reading kept, through a test tool with a setting;
  - `Settings` mid-drag saving the drag's step first;
  - a waiting reading replaced passing its application on;
  - a GPU error rendering again without the reduction only where one was in the render.
- **Measured** (ignored, with the corpus): the moved area's budgets of [Cost](#cost).

Built with 79.5 (`crates/ui/tests/picker.rs`):

- the button's click, right-click, Ctrl-click, Space, Enter, Shift+F10 and the Menu key, each reported, any of them while on `Off`;
- Ctrl alone picking an area, the Mac's Cmd and Control too, Ctrl+Shift a click;
- on a quad, a right- or middle-click a click, Ctrl-click (with any button) and Shift+F10 an area, its tooltip's quad hint;
- its AccessKit node toggled, its description the tooltip, in each language and with Cmd on the Mac;
- disabled, no press reported and the reason its description;
- the gallery's Pickers section photographed at twice the size, dark and light (`picker-dark`, `picker-light`).

Built with 79.6 (the app's `pickers/tests.rs`, `tool_panel/picker_rows/tests.rs`, `mirror/tests.rs` and `tests/keys.rs`, and `apertrust-ui`'s `picker.rs` and `shell.rs` tests):

- `testing::Sample`'s three pickers in a scene wired as the app wires them, the quad's and the row's buttons on, off and pressed, a right-click and Ctrl-click with the keys held, the focus moving to the photo;
- a point's drag and an area's by its corner, strictly within 6 points, or drawn anew, Ctrl-click and a right-click on the photo, the Mac's Control-click a right-click;
- every key of the table, Esc giving the focus back;
- screen readers' Increment and Move down;
- the live region waiting for the rest and the reading, and forgetting as the picker changes or turns off;
- the focus given back lasting two frames;
- the mirror's part through refusals, a picker turned off before its first reading, another photo and a close;
- a pick waited for until its `Saved`, a release answered by `Saved` alone leaving a slider's drag after it unaffected;
- in the engine, a pick that writes nothing answered with a `Saved` through it, and the end's `through` after `Off`, a change of its tool, a failure, another photo and a close;
- the bar's words;
- with the picker's node focused, the arrows, Space, Backspace and Delete reaching it and not Next Photo, Previous Photo or an action bound to them;
- the panel's pickers disabled saying why, and none drawn for a tool whose pick is not built;
- a slider's picker quad and the viewer bar's words in the design system;
- Sample's rows of pickers, its quad on, beside the marks, photographed at twice the size, `pickers-dark` and `pickers-light`.

Built with 79.7:

- Exposure's pick against darktable's arithmetic restated in f64 on readings made for the test (`crates/tools/src/processing/exposure/tests.rs`). The correction is tested on an image that is not a raw and on colour raws with biases 0, −0.67 and +1.3 EV, compensated and not, at target lightnesses 18, 50, 72.5 and 100 %, within 1e-4 EV;
- an area of colour made grey of its L first;
- nothing written where the exposure is already the one picked;
- a black at or above the new white put 0.01 below it, over a colour raw's own black too;
- a target of 0 not finite and an area of black past +18 EV;
- the black the exposure operation's;
- the area read through the input profile the edit chose, darktable's rule for the photo's own matrix, linear Rec709 and linear Rec2020 (the session's `exposure_s_pick_reads_through_the_input_profile_the_edit_chose`), and nothing picked with no profile. Middle grey picking exactly what Lightness at 50 picks, whatever Lightness holds (E52);
- a pick toward the reference exactly Lightness's at its L, and none with no reference set;
- the reference picker handing back measure mode's L within 1e-3 and writing nothing (E54);
- `picker_ready` false toward Reference with none set. E50 and E53 (`crates/tools/tests/exposure.rs`) render each pick;
- the session refuses `On` with `NotReady`, turns the picker off as `Settings` clears the reference, and makes no step for the reference picker's pick (`exposure_s_picker_waits_for_a_reference…`, `the_reference_picker_hands_its_lightness_back…`);
- `Short` at ±18 EV with the L reached and the black moved, and `clipped` at 0.99 × one channel's `input_maximum` alone and not at 0.98 (`crates/tools/src/processing/exposure/tests.rs`);
- `input_maximum` in the session's reading (`a_reading_carries_its_operation_s_input_maximum`);
- the app's warning rows, the live region's words and the snapshots `exposure-pick-warning-*` ([tools/exposure.md](tools/exposure.md#results));
- the tools' settings declared as their rows (`crates/tools/src/settings.rs`);
- `Settings` re-applied with no settings handed back (the session's `settings_apply_the_latest_reading…`);
- a value that is not finite, Exposure's at a 0 % target, left out, and the same reading at 50 % writing Exposure (`a_value_a_pick_gives_that_is_not_finite…`);
- the picker button and marks to AccessKit and in the gallery (`crates/ui/tests/picker.rs`, `picker-dark`, `picker-light`);
- Picker target and Lightness live in the app:
  - each option's tooltip, and every option to be chosen;
  - Lightness shown while chosen, in percent, on darktable's ramp of greys;
  - the quad's tooltip and the viewer bar by the target;
  - photographs at Middle grey and at Lightness (`exposure-middle-grey-dark`, `exposure-lightness-dark`; `crates/app/src/tool_panel/picker_rows/tests.rs`, `pickers/tests.rs`);
- measured settings taken once and the warnings gone at undo, redo, a history move and a reset (`crates/app/src/pickers/tests.rs`);
- `settings.toml`'s `[tools.exposure]` read and written byte for byte, an old `area_mode` key left alone.

Built with 79.9:

- `chroma_adapt_pixel`, `xyz_to_rec709_d50` and `illuminant_xy_to_rgb` against darktable's formulas restated in f64 (`apertrust-color`), and the adaptation against the `channelmixerrgb` kernel's (`c8_chroma_adapt_pixel_is_the_kernel_s_adaptation`);
- Colour Calibration's readout, CCT and swatch;
- its correction pick against `_auto_set_illuminant` restated in f64 within 1e-5 in `x` and `y` over every adaptation, three mixers and channel mixing on and off;
- the closed Picker group's dot while its target is not Neutral (`crates/tools/src/processing/colour_calibration/tests.rs`);
- C8 (`crates/tools/tests/colour_calibration.rs`, [tools/colour-calibration.md](tools/colour-calibration.md#results));
- the Picker group's settings declared as their rows (`crates/tools/src/settings.rs`);
- the session's `On` writing the light in one step and the readout following the illuminant (`session/tests/pickers.rs`);
- the Picker group open with a colour target and with a reference, photographed (`colour-calibration-picker-dark`, `-light`, `colour-calibration-picker-reference-dark`, `-light`).

Built with 79.10:

- darktable's `XYZ_to_Ych` against its formula restated in f64 (`apertrust-color`);
- Colour Balance's pick against `color_picker_apply` and `pipe_RGB_to_Ych` restated in f64 (`crates/tools/src/processing/colour_balance/tests.rs`):
  - each hue picker's opposite hue and, with `command`, its own, on red, green, blue, a skin tone and a cyan, within 4.0e-5° of the bound of 1e-4°, from −150° to 390° before the session wraps it;
  - the chroma within 8.6e-7 relative;
  - a neutral area's chroma 0 and darktable's hue for none, 30° and 210°;
  - White point within 3.5e-7 relative from a maximum that is not the mean, and Contrast pivot within 4.6e-8;
  - each picker writing only its `writes`, an unknown picker nothing;
- B8 (`crates/tools/tests/colour_balance.rs`, [tools/colour-balance.md](tools/colour-balance.md#results));
- the session's `On` turning the tool on and writing its own hue with `command`, darktable's below 0° wrapped onto 0° to 360°, then the opposite (`session/tests/pickers.rs`);
- White point of an area black at the operation's input writing nothing and making no step;
- the app's six quads and a press sending `On` with the keys held (`colour_balance_draws_its_six_pickers…`), and the Colour grading tab with its quads photographed (`colour-balance-pickers-dark`, `-light`).

Built with 79.11:

- AgX's pick against `color_picker_apply` restated in f64 (`crates/tools/src/processing/dynamic_range/tests.rs`):
  - black and white from minima and maxima that differ by channel at Fit margin −50 %, 0, +10 % and +200 %, within 1.4e-6 EV of the bound of 1e-5;
  - Fit to photo writing both;
- a minimum of 0 or below floored at `_epsilon` and each of darktable's four bounds reached;
- the pivot written only where the new range clamps it;
- the pivot picker's luminance through the working profile held to the range;
- Subject brightness from the curve before the pick, with Keep S-shape on and off, within 7.7e-8 EV and 4.9e-8 in the parameter, Curve gamma never written;
- an unknown picker nothing;
- A8 and A9 (`crates/tools/tests/dynamic_range.rs`, [tools/agx.md](tools/agx.md#results));
- the session's Fit to photo one step of source Auto, its exposures darktable's within 1e-5 EV of the reading it measured, the pivot clamped and kept;
- Fit margin's `SetControl` writing nothing into the range and scaling the next pick's (`agx_s_auto_tune_levels_writes_both_exposures…`);
- the app's five pickers and a press sending `On` with the keys held (`agx_draws_its_five_pickers…`), and the Tones tab photographed (`agx-tones-pickers-dark`, `-light`).

Planned, with each part:

- **The kernel:** each space against darktable's conversions restated, the hue's fourth channel included.
- **Regions:**
  - the default point and area;
  - corners mapped back and forward through orientation's `flip` (the first geometry) as darktable's sort-and-average gives them, then through each geometry as it lands;
  - an area outside the image measuring nothing;
  - a point the pixel it falls in.
- **The session:**
  - a drag one step of source Auto, merged with a quick repeat (history's 9.1);
  - the picker off after Undo, Redo and a `GoTo` that change its tool;
  - each tool's own bounds and a hue wrapped, with its pick;
  - a non-finite pick dropped with no step;
  - the first moved area after a rebuild capturing again;
  - a refused reduction at the operation rendering the frame again without it;
  - stored samples added, locked, loaded, stored into and removed.
- **Each tool's pick:** pure tests from readings to writes, each against darktable's `color_picker_apply` restated, the reading darktable's own on a fixed area where one was recorded: W-rows for White Balance, and each tool's page's rows.
- **By hand against darktable:** each tool's pick on the corpus' 7R V and X-T5 at the same areas in darktable 5.6.2's GUI. The values written are recorded in the tool's page's Results, with no bound, as the scale differs ([The scale](#the-scale)).
- **The app:**
  - each tool's pickers drawn as its pick lands;
  - stored samples' marks and `Load` on the photo;
  - the Colour picker's rows, values in every colour mode, and their snapshots.
  - Built with decision 104's 104.7:
    - the area's label in snapshots over light, dark and busy photos, at each edge and the corner's fallback, focused, and at interface sizes 100 % and 200 %, its placement and words unit-tested;
    - the badge and its flip.
  - Built with decision 130's 130.3 (the app's `tests/pointers.rs`), through the app's frame with a Windows and a Wayland environment:
    - a picker on, a pointer image over the photo and none elsewhere, the icon `Crosshair`, and no overlay badge;
    - during an area's drag no image and `Move` (over a corner, `pickers/tests.rs`);
    - A held, the hands and no badge;
    - with a Mac environment, the images at 1x and 2x handed to the Mac's route every frame and none to egui, nothing as egui's shape changes off the photo, and a release as art goes off under the pointer;
    - with no art, the overlay's badge at the system pointer's size at boxes of 24 and 48 and at interface sizes 100 % and 200 %, whatever Interface size ([gui.md](gui.md#pointers-tests)).
  - Built with 104.5 and 104.6:
    - Esc from any focus but a typed field or an open list;
    - A held panning over a picker and giving it back;
    - the right-click's reset;
    - the announcements with their reasons;
    - a picker cursor's face, list item and key sending its picker's `On`, and its face again `Off` ([cursors.md](cursors.md#tests)).
- **The gestures** (decision 105, with each step of [The plan](#the-plan)):
  - a point's mark taken and let go within the threshold sending nothing;
  - on a picker with both kinds, a click a `Point`, a drag an `Area`, a press on the point's mark moving it, no `Switch` from the photo.

Built with 79.17, the one-shot pick:

- **The tools** (`pick.rs`): `Region::pressed` against darktable's new box restated (`darkroom.c:4064-4073`) at landscape, portrait, square and wide sizes, clamped at the edges; the app's press on the photo makes its new area with it, its test unchanged.
- **The session** (`session/tests/pickers.rs`, and `history.rs` for the default steps):
  - with `testing::Sample`, a click with an area picker reading the area a press there starts and writing what the tool's `pick` gives for that reading, one step of source Auto answered by a `Saved` through it;
  - the events in order, `Picker` with its reading and no frame part, `Values`, `History`, `Frame`, then `Picker` with none;
  - the picker off and its own area still the default for its next `On`;
  - a point read as a point by a picker that takes points, an area as sent in any corner order, a point outside the photo clamped, a picker on turned off first;
  - a pick that writes nothing making no step, writing no file and answered held;
  - two quick one-shots two steps, one Undo each;
  - Colour Balance, off, turned on by its White fulcrum picker on an area black at its input, whose pick writes nothing: one step holding the turning on alone, held until then, with Undo turning it off;
  - a switched test tool, off, whose pick writes: one step holding both;
  - ended before its reading by `Off`, another photo, a close, a second one-shot or a command on the edit naming its tool: the turning on is a step of its own, and the command's step comes after it;
  - ended by a command on another tool only so far: the turning on is saved as a step of its own, and the pick is a step of its own once its reading arrives;
  - an Undo before its reading, of a tool it turned on or one already on, ending it, its reading writing nothing and Redo putting back what the Undo took, and Compress, Truncate and Discard History ending it too;
  - the pickers failing with its turning on held sending the step it made;
  - a move, switch or reset while only a one-shot is on refused (`NoPicker`);
  - with the end among the default steps, the turning on and Exposure's pick one step, not two;
  - a point on a photo turned clockwise reading the part of the scene it read upright, and what `On` and a move there read, bit for bit;
  - an area picker's click on the turned photo's shape;
  - refused, writing nothing and making no step:
    - before the photo is live;
    - for an unknown picker, a tool the session lacks, the Colour picker's picker or an unknown setting;
    - while a tool is hidden;
    - for a picker not ready;
    - on a photo open for viewing only;
  - White Balance's on the synthetic raw writing the neutral coefficients of W15's rule and `picked_area`, and Exposure's, one step each.

Built with 105.1 (the app's `pickers/tests.rs`):

- on an area picker, a press moved 5 or exactly 6 points and released a click, with the click's area sent on the press and again done on the release;
- on an area picker, a press moved 7 points a drag from the press, still a drag back at the press, at least a frame pixel each way;
- a press held still for 1.25 s a click;
- a corner taken and let go within the threshold sending nothing, and past it the area from the opposite corner;
- a point staying at the press within it and following the pointer past it;
- `CLICK` egui's default `max_click_dist`, `dragging` false at 5.9 and 6 points and true at 6.1;
- `resets` true for the secondary button on an area, false for egui's long press and on a point.

Built with 105.2 (the app's `pickers/tests.rs` and `tests/keys.rs`):

- on the area picker a Ctrl-click a click carrying `command`, the click's area, and on the Mac Cmd-click the same, Control-click still `Reset`;
- on a picker with both kinds Ctrl-click and Cmd-click still `Switch`, and a right-click on its point nothing;
- a point picker's Ctrl-click and Cmd-click moving the point with `command`, and Space on it, and on the area picker, sending nothing, and on a point picker never reaching Next Photo;
- the viewer bar's words of an area picker, of a point picker (a test tool's), and of a picker with both kinds by what it measures, Cmd on the Mac.

Built with 105.4 (`pick.rs` and the app's `pickers/tests.rs`):

- `Region::around` at darktable's share equal to `Region::pressed` to the bit at landscape, portrait, square and wide sizes, clamped at the edges, and of other half sides clamped at each edge;
- the click's area at Fit `Region::pressed`'s exactly;
- the click's area at 200 % and 800 % as many points wide and as tall on screen within 0.01 point, a half or an eighth of the share;
- the click's area at 800 % near the photo's corner clamped to it.

Built with 105.3 (`session/tests/pickers.rs`): with the area picker on, `Switch` and a `Point` refused with `OneKind { takes: Area }`, no reading, values or step following and nothing written, the picker still on and, on again, at its area; `Switch` refused mid-drag, the drag's next step and release one step; with a point picker of the test's own on, an `Area` and `Switch` refused with `OneKind { takes: Point }`; `Switch` on a picker with both kinds, a tool's and the Colour picker's, reading a point; `Switch` with no picker on still `NoPicker`; `OneKind`'s words for each kind; `Once`'s point on the area picker still read as `Region::pressed`.

Built with Touch mode (the app's `pickers/tests.rs` and `tests/touch_photo.rs`):

- `resets` true for egui's long press on an area in Touch mode alone;
- on the photo in Touch mode a long press sending the click's area then `Reset` and nothing on the lift, a point let go there, and in Standard the click's area done on the lift;
- through the app's frame, with the photo live and White Balance's picker on:
  - a long press resetting the area with no menu open;
  - a double-tap the picker's two clicks and no zoom;
  - the viewer bar's words a finger's in Touch mode and a pointer's in Standard;
- `bar_words`' Touch words of every kind in British English, Ukrainian and Polish.

### The plan

Phase 2 ([roadmap.md](roadmap.md#pickers)), one pull request each, each reviewed before the next that needs it.
- 79.1, 79.2 and 79.4 can start at once, 79.4 before any mark is drawn on the photo.
- Switched tools (decision 32) come before the pickers of tools that are switched.
- A pick's own step, of source Auto, follows history's 9.1. Until then a pick joins the next step, as `Set` does.

| # | Delivers | Touches | Out of scope |
| --- | --- | --- | --- |
| 79.1 | Built: the reduction kernel, `picker_rgba` and `picker_combine`, on the frame; `Region`, `Stats` and `PickKeys` in `apertrust-tools`; `PhotoModeCommand` for `PhotoModeRef::ColourPicker` alone, with `On`, `Point`, `Area`, `Switch`, `Reset` and `Off`; regions mapped through orientation; `Event::Picker` with its frame part; the staging pair shared as `readback.rs`; the frame samples' cost measured at 2400×1600 on the M4 | tools, engine | tool pickers, stored samples, the app |
| 79.2 | Built: `apertrust-tools`'s side: `Picker`, `ProcessingDefinition::pickers`, a slider's picker and a line of pickers (`End::Picker(id)`, decision 107), `ProcessingTool::pick` with its `channel` and `last`, `Picked` and `Shown`, `check`'s rules, `testing::Sample`'s pickers; the built definitions' quads naming their pickers | tools | the engine, every real tool's pick |
| 79.3 | Built: the engine's side: the reduction at an operation's input and output, `picker_mosaic`, denoise, row windows; `On`'s capture and the operation as the edited instance; sample-only renders through `Pipeline::sample_writes`, as frames through `Pipeline::writes`; applying a pick as a gesture, the tool's last reading; turning off; `Settings` and `Channel`; the moved area's budgets measured on the M4 | engine | other spaces, the app |
| 79.4 | Built: the design system's on-photo overlay primitives ([gui.md](gui.md#on-photo-overlays)): the line in its three weights, the square and circle handles, the sampled-colour centre and the focus ring on the photo, in points over a photo's rectangle, in the gallery with snapshots over light, dark and busy photos | ui | every mark on the photo |
| 79.5 | Built: `PickerButton` with its states, keys and AccessKit, and the picker's marks, `PickerMarks`, drawn with 79.4's primitives, in the gallery with snapshots | ui | the app |
| 79.6 | Built: the app: quads and lines of pickers drawn with their state, the marks over the photo, the viewer bar's words and their messages, the pointer's and the keys' tables, the keys taken before the app's actions, focus, the live region; driven by `testing::Sample` | app | real tools |
| 79.7 | Built: Exposure's picker: its pick, its settings in the settings schema, Picker target with Middle grey and Lightness (decision 88); E50 and E52 | tools, app, settings schema | Auto |
| 79.8 | Built: White Balance's picker: `spot` turned on by Light's Pick an area… (`PresetRow::pickers`) and its ◎ at the row's end (`Row::Preset { end }`, decision 27), its pick, the label Custom when history is read again (`ProcessingTool::redrawn`); W15 and its rows on the tool's page | tools, engine, app | Auto (decision 27) | |
| 79.9 | Built: Colour Calibration's picker: the readout row with CCT and the swatch (`Row::Line::readout`, `ToolState::readouts`), the Picker group's settings and closed-group dot, its pick toward the target and its `reference` picker; C8 | tools, engine, app, settings schema | the colour checker |
| 79.10 | Built: Colour Balance's six pickers, `command` for the colour itself; B8 | tools, color, engine's tests, app | the mask display |
| 79.11 | Built: AgX's five pickers, Fit margin as White point's, Black point's and Fit to photo's margin, Fit to photo as a line of pickers, the curve in `apertrust-color`; A8 and A9 | color, tools, engine's tests, app | Match Exposure, Show curve, Reset primaries, Copy from before |
| 79.12 | Built: Curves' two pickers, Point and Area, read at each tab's instance in its tone (`Space::Tone`), the reading marked on the curve and the point the pick selected or added chosen, and the Input and Output readout (decisions 135 and 140) | tools, engine, ui, app | blending, the histogram |
| 79.13 | Built: Levels' three pickers and its Fit to photo, Whole photo, darktable's auto, a one-shot pick over the whole photo, and Fit to an area, its auto region, an area picker (decisions 107 and 150); each read at the shown tab's instance, also where none is planned (the engine's `place` falls back to where the operation would run); `LineStart::Spread` for the three pickers' line; L6 | tools, engine, ui, app | the histogram |
| 79.14 | `SamplesCommand` and `Event::Samples`: stored samples measured on the frame, locked, loaded, stored into, removed and cleared | engine | the app |
| 79.15 | Restrict the scopes to the selection: `Command::Scopes` gaining the Colour picker's point or area, the scopes' kernel counting within it | engine | the app |
| 79.16 | The Colour picker, a utility tool, hidden by default, its place to be decided: the header's picker button, with its cursor group in the well (decision 104's 104.8), the statistic and colour mode, the live sample with its 52-point patch and its Point \| Area choice (decision 105's 105.5), Add sample, numbered stored samples, Show samples on the photo with the vectorscope's and Curves' marks, Restrict the scopes, its settings and actions | ui, app, settings schema | blending |
| 79.17 | Built: the one-shot pick ([A one-shot pick](#a-one-shot-pick)): `Region::pressed` in the tools; `PhotoModeCommand::Once` in the session, with its tests, for scripts, the MCP and assistants; decision 104's 104.1; then `Picker::once` and the app's button, with Colour Balance's Fit white point (decision 138) | tools, engine, app | the cursors |
| 105.1 | Built: the threshold (decision 105): a press a click while within 6 points, by distance alone, for every picker's press, corner and point; egui's long press not a right-click | app | the kinds' rules, the click's area |
| 105.2 | Built: a picker that takes one kind keeps it on the photo: no `Switch` from its Ctrl-click or Space, the Ctrl-click a click with `command`; the viewer bar's area and point words, `picker-bar-point-what` gone | app, ui's locales | the session, pickers with both kinds |
| 105.3 | Built: the session keeps a picker that takes one kind to it: `Switch`, a `Point` for an area picker and an `Area` for a point picker refused, `SessionError::OneKind` | engine | the app |
| 105.4 | Built: the click's area a fixed size on screen: its size at Fit at every zoom, worked out from the view; `Once` and `Region::pressed` unchanged | tools, app | the threshold |
| 105.5 | A picker with both kinds: a click a point, a drag an area, a press on the point's mark moving it, no switch on the photo; its viewer bar words; with the Colour picker tool (79.16), its Point and Area choice | app, ui's locales | the section's other rows |

105.1 comes first; 105.2 and 105.4 follow it, 105.3 after 105.2, so the app never sends what the session refuses; 105.5 with 79.16.

The viewer bar's Done (decision 94) is a pull request of its own, needing nothing else; the long press's reset and Touch mode's words are built with Touch mode.

**Later, with their tools:** Dynamic Range's Filmic pickers (Phase 3); the colour equalizer's, with `Space::Jzczhz`, after its tool (Phase 3); Colour Calibration's colour checker, many boxes in one reading (Phase 3); masks' overlays on 79.4's primitives and blending's pickers, with `Space::Lch` and `Space::Hsl` and a layer's instance in `PhotoModeRef` (Phase 4); picking by coordinates through MCP (Phase 6).

### Open questions

- **A click on an area picker moving the area,** keeping its size, in place of a new click's area round the press. It would keep a drawn area through a stray click and answer a click's size at every zoom too. It departs from darktable's press. Tried in the UX pass after Phase 3 ([roadmap.md](roadmap.md#the-ux-pass)). Meanwhile a stray click replaces the area, which is drawn again by hand (decision 105).
- **The Colour picker's Point | Area choice and the well's Start as:** one setting or two, settled with the Colour picker tool (79.16).
