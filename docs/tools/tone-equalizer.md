# Tone equalizer

## In short

The Tone equalizer is the tool `tone_equalizer`, version 2 (decision 136). It is darktable's tone equalizer in the first pass (decision 2), a darktable tool with a page of Apertrust's own (decisions 131 and 137). The person uses it to relight the scene: it brightens or darkens areas by how bright they are, as if the scene had been lit differently, for example to open shadows or hold back a bright sky. The tool works on layers, has no Auto and is switched (decision 32). Its processing and stored values are darktable's; only the page is Apertrust's.

### What the tool does

The page is one page with no tabs, top to bottom ([The page](#the-page)):

- **The nine bands,** −8 EV to +0 EV, each −2 to +2 EV, shown as sliders or as darktable's graph of the bands, chosen by the Show as switch. The graph draws the curve the operation renders, with the zones' histogram behind it. A drag on it moves the bands around the pointer's exposure, as one history step ([The bands' graph](#the-bands-graph)).
- **The line of Adjust on the photo,** under the bands (decision 139): the photo mode that reads the zone under the pointer and raises or lowers the tones there with the scroll ([Adjust on the photo](#adjust-on-the-photo)). In the graph's view it also shows Zone and Change.
- **Curve smoothing,** under the line, in both views.
- **Zones,** an options group, last and closed at first, which decides which band each part of the photo answers to. It holds the zones' histogram strip, Zone shift, Zone spread, Preserve details, Smoothing size, Follow edges, Brightness from, Smoothing passes and Zone steps. Its header carries two buttons that work with the group closed: Fit zones, a wand, and Show zones, an eye.
- **Presets,** built in (decision 106): Simple tone curve; Compress shadows and highlights and Contrast tone curve, each with Soft, Medium and Strong; and Fill light, eight of darktable's thirteen ([The page](#the-page)).
- **Where it is:** the Complete workspace's Adjust tab, after the tone mapper and before Local contrast (decision 38).

The tool drives one operation, `toneequal` ([../ports/toneequal.md](../ports/toneequal.md)), at darktable's place, camera RGB 24.0 (decision 22), and owns every one of its eighteen parameters; none is fixed. An unedited photo does not run it. It is planned while the tool is on, as in darktable, where the tone equalizer is off until the person turns it on.

### Its controls

Each control is one `toneequal` parameter, shown as darktable's slider shows it. Ids are the label in snake_case (decisions 136 and 137). The full table, with soft ranges, steps and when each row shows, is [Controls](#controls).

| Where | Control id | Range | Default | Parameter owned |
| --- | --- | --- | --- | --- |
| Page | `ev_minus_8` to `ev_0`, the nine bands | −2 to +2 EV | 0 | `noise`, `ultra_deep_blacks`, `deep_blacks`, `blacks`, `shadows`, `midtones`, `highlights`, `whites`, `speculars` |
| Page | `curve_smoothing` | −2.33 to 1.67 | 0 | `smoothing`, σ = √2^(1 + s) |
| Zones | `zone_shift` | −16 to +16 EV | 0 | `exposure_boost` |
| Zones | `zone_spread` | −16 to +16 EV | 0 | `contrast_boost` |
| Zones | `preserve_details` | `off`, `half`, `full`, `half_guided`, `full_guided` | Full | `details` |
| Zones | `smoothing_size` | 0.01 % to 100 % | 5 % | `blending` |
| Zones | `follow_edges` | 0.01 to 10000 | 1 | `feathering` |
| Zones | `brightness_from` | seven estimators | RGB euclidean norm | `method` |
| Zones | `smoothing_passes` | 1 to 20 | 1 | `iterations` |
| Zones | `zone_steps` | 0 to 2 EV | 0 | `quantization` |

- **Not parameters:** Fit zones (`fit_zones`) writes Zone shift and Zone spread as one change. Fit zone shift (`fit_zone_shift`) and Fit zone spread (`fit_zone_spread`) are the wands on those two rows and write one each. Show zones is the view `zones`, which no edit stores.
- **Main controls** (decision 152): the nine bands, as the graph or as sliders, with Adjust on the photo. More holds Curve smoothing and Zones ([Main controls](#main-controls)).
- **A script** sends `SetControl { tool: "tone_equalizer", control: "ev_minus_4", value: 0.5, done: true }`, and `apertrust-cli edit --set tone_equalizer.ev_minus_4=0.5` does the same.

### Rules a change keeps

- **Off is a no-op.** The tool is off on a new photo, as darktable's is, and renders nothing. Any write of a control turns it on, whatever the value. `Enable` turns it off, keeping its values; its reset turns it off and clears them; resetting one control leaves it on. Rows Q0 and Q2 of the [invariants](#invariants) hold this.
- **On at its defaults,** the operation runs at its own defaults, darktable's new instance (row Q6). Its first step, row Q1, is darktable's ripple of the zero bands' curve, −0.013 to +0.025 EV, which is darktable's behaviour.
- **The values are darktable's.** Each slider's range, soft range and step are darktable's, and `its_sliders_are_darktable_s` holds them. Row Q4 holds the tool's values to darktable's parameters.
- **Curve smoothing binds σ in f64,** as darktable's `smoothing_callback` does, rounded once to f32, so every platform binds the same σ. The slider's ends are the operation schema's limits, so the binding needs no clamp.
- **One owner per parameter** (decisions 4, 28 and 29). A fit writes only the controls it names and keeps each value within its control's range.
- **The filter's rows follow darktable's `show_guiding_controls`:** Off hides Zone spread, Smoothing size, Follow edges, Smoothing passes and Zone steps; the Half options hide Zone spread. A table-driven test checks every option.
- **The graph draws the curve the operation renders,** from `apertrust_color::tone_equalizer::Curve`, which the operation's setup uses too, also while the tool is off (decisions 31, 65 and 115).
- **A gesture is one history step:** a graph drag, a double-click reset of the nine bands, a Fit press and a run of scrolls on the photo each make one `Step`.
- **Fit zones and the wands refuse a stale reading,** and are drawn disabled until the zones' reading has come, while the tool is off, and from a press until a newer reading has come (`Readouts::computing`).
- **Show zones is a view,** never stored, with no history step, refused while the tool is off or hidden.
- **Version 2** plans the operation while the tool is on. A version 1 edit migrates on where a value was off its defaults, and drops its values otherwise (row Q7).

### Built and planned

- **Built:**
  - The bands as sliders and as the graph, and Curve smoothing.
  - The Zones group with Fit zones, Fit zone shift, Fit zone spread and Show zones, and the zones' histogram strip.
  - Adjust on the photo with its scroll and its marks, and eight presets.
  - Rows Q0 to Q4, Q6 and Q7.
- **Planned:**
  - The guided filter and the averaged guided filter, listed and drawn disabled until their follow-up (the spec's Planned); the three presets with the guided filter wait for it.
  - The two "mask blending" presets, which wait for layers, to get names without "mask".
  - Row Q5, each control on a layer (Phase 4).
  - Brightness from's options keep their names; their own tooltips are not built.
  - darktable's message for a failed fit, which a definition implies none for ([Gaps](#gaps)).

### Where the code and tests are

- `crates/tools/src/processing/tone_equalizer.rs`: the definition and binding; `tone_equalizer/fit.rs` the fits (`shift`, `spread`, `fit`), `tone_equalizer/on_photo.rs` the photo mode's marks, `tone_equalizer/tests.rs` the unit tests (for example `its_sliders_are_darktable_s`).
- `crates/tools/tests/tone_equalizer.rs`: the invariant rows, as `q0_…` to `q7_…`.
- The operation: `crates/op/toneequal`, specified in [../ports/toneequal.md](../ports/toneequal.md). The curve, the fit and the scroll's rule are in `crates/color/src/tone_equalizer.rs`.
- The widgets and the app: `crates/ui/src/components/equalizer.rs`, `crates/app/src/readouts.rs` and `crates/app/src/photo_modes/reading.rs`. The app draws the page from the definition ([gui.md](../gui.md)).
- Measures and test images are in [README.md](README.md).

### Checking a change

- `cargo test -p apertrust-tools --test tone_equalizer` runs the rows. The synthetic rows and Q4 run on CI's software GPUs. The corpus rows run with `APERTRUST_RAW_CORPUS` and the chart's with `APERTRUST_TEST_IMAGES`, both `#[ignore]`d.
- `cargo test -p apertrust-tools tone_equalizer` runs the unit tests beside the definition.
- `cargo run --release -p apertrust-golden -- run toneequal-eigf` checks the operation against darktable-cli. The other cases are `toneequal-average`, `toneequal-max`, `toneequal-power`, `toneequal-geomean`, `toneequal-smoothing` and `toneequal-eigf-iterations`.
- The tests of Adjust on the photo are listed under [Adjust on the photo](#adjust-on-the-photo); [Results](#results) gives what each row measured.

## Details

### Status

Tool `tone_equalizer`, version 2 (decision 136). It works on layers, has no Auto and is switched (decision 32).

Its header's tooltip says what it is for (`tool-tone_equalizer-description`, [gui.md](../gui.md#the-headers-tooltip)): "Relights the scene: brightens or darkens areas by how bright they are, as if you had lit it differently. Reach for it to open shadows or hold back a bright sky."

It is darktable's tone equalizer in the first pass (decision 2). It is a darktable tool with a page of Apertrust's own (decisions 131 and 137): one page with no tabs, the bands, then Zones, an options group, in photographers' words ([The page](#the-page)). Its processing and stored values are darktable's.

It drives one operation, `toneequal` ([../ports/toneequal.md](../ports/toneequal.md)), at darktable's place, camera RGB 24.0 (decision 22). An unedited photo does not run it: it is planned while the tool is on, as in darktable, where the tone equalizer is off until the user turns it on (decision 32). The tool owns every one of the operation's eighteen parameters; none is fixed.

**Status:** built, in `crates/tools/src/processing/tone_equalizer.rs`, the bands' graph with the zones' histogram behind it, the Zones group's strip in the sliders' view, Fit zones, Fit zone shift, Fit zone spread and Show zones included. The app draws it from its definition (`docs/gui.md`, Tool panels from definitions). Its tab is the Complete workspace's Adjust, after the tone mapper and before Local contrast, in [README.md](README.md)'s order (decision 38).

- Its rows are tests in `crates/tools/tests/tone_equalizer.rs`; [Results](#results) gives what they measured. The frame and definition tests hold every row in one place and Off and Half hiding theirs.
- The operation ports every luminance estimator and three of darktable's five filters: no filter, EIGF and averaged EIGF. The guided filter and the averaged guided filter are listed and drawn disabled until their follow-up (the spec's Planned).
- The [design choices](#design-choices) are settled.
- Its page is built (decisions 137 and 139): [The page](#the-page), with [Adjust on the photo](#adjust-on-the-photo).
- Measures and test images are in [README.md](README.md).

**Switched** (decision 32; [README.md](README.md), rule 4). The tone equalizer is off on a new photo, as darktable's tone equalizer is, and renders nothing. Any write of a control turns it on, whatever the value. The tool takes the values it kept, and darktable's defaults for the others it holds none for. It stays on until `Enable` turns it off, keeping its values, or its reset turns it off and clears them. Resetting one control leaves it on. Its defaults are darktable's, the operation's own, so its controls and binding are as they were: on at its defaults, the operation runs at its own defaults, darktable's new instance.

- **Version 2.** Version 1 planned the operation while a control was off its default. A version 1 edit migrates on where a value was off its defaults, its values as they were; its values are otherwise dropped, since they rendered nothing (row Q7).

### The page

The tone equalizer's page is the wireframe's board for the Tone equalizer: one page, the bands and then the Zones group. That makes it a darktable tool with a page of Apertrust's own in the first pass (decisions 2, 29, 131 and 134; decision 137). Its operation, its parameters, their ranges, defaults and bindings are as [Controls](#controls) has them, so no render or golden case changes and edits from darktable render as they did. Only the page is Apertrust's: names, row order, what shows where, tooltips and the zones' histogram strip. Where this page and the board differ, the board wins.

**The bands move the tones; Zones decides which band each part of the photo answers to.** The bands are what a person edits. Zones is an occasional set-up, best done before the bands move, and the tool works without it. That is how the tool computes, not what it does to the photo, so it is an options group, last on the page, closed at first, marked with the mark (decision 100).

**The page has one untitled tab and so no tabs.** Its strip's row holds the Show as switch alone at its right end, the line stopping before it. Every tool with Show as and one untitled tab draws it there (`docs/gui.md`, Show as). The header is unchanged. Its definition lists the tab as `ShowAsTab::UNTITLED`. These ways were set aside:

- a lone tab "Tones", which switches to nothing and repeats the tool's name;
- a switch only in ⋯, which hides the graph;
- a title row over the bands, which a plain group cannot carry buttons on.

**The bands,** top to bottom:

1. **The nine bands,** −8 EV to +0 EV, with nothing above them, as sliders by default, or as the graph ([The bands' graph](#the-bands-graph)), with the zones' histogram and its warnings behind them. The Show as switch on the strip's row chooses the view, kept in the settings (`docs/gui.md`, Show as); the page is its first user (`ProcessingDefinition::show_as`).
2. **The line of Adjust on the photo,** under the bands or the graph (decision 139). It holds the photo mode's button in both views. Before the button, in the graph's view alone, are Zone and Change at fixed places, which report what the graph marks ([Adjust on the photo](#adjust-on-the-photo)).
3. **Curve smoothing,** under the bands in both views.

**Zones,** the options group `zones` after them, closed at first, with the mark before its title. Its header holds two buttons, the group's `ends` (decisions 100 and 107): **Fit zones,** a wand (`End::Compute`, `ButtonIcon::Wand`), and **Show zones,** an eye (`End::View`). Both work with the group closed, Show zones drawn disabled while the tool is off and Fit zones until the zones' reading has come, and again from its press until a newer reading has. Pressing either neither opens nor closes the group. Zone shift and Zone spread each carry a wand of their own at the end of their row, as darktable's do (Fit zones, below). Its rows, top to bottom:

1. **The zones' histogram:** a read-only strip over the nine bands, −8 to 0 EV (`Widget::ZonesHistogram`). It is shown while the bands are sliders only (`Row::WhenView`), since the graph draws the same histogram behind the bands. It is the graph's histogram drawn alone, with no curve or nodes, the same readout and the same warning signs.
2. **Zone shift** and **Zone spread,** under the strip, so a fit can be watched as it moves, each with its own wand, **Fit zone shift** and **Fit zone spread** (`End::Compute` on the slider, `ButtonIcon::Wand`).
3. **Preserve details:** Off, Half, Full, Half, guided and Full, guided. The two guided ones are drawn disabled and refused until the guided filters are ported.
4. **Smoothing size and Follow edges,** under Preserve details, whose filter they set, then **Brightness from**, then **Smoothing passes and Zone steps.**

One group for now: splitting off the filter's rows can come later.

**Rows follow darktable's `show_guiding_controls`:**

| Preserve details | Hidden |
| --- | --- |
| Off | Zone spread, Smoothing size, Follow edges, Smoothing passes and Zone steps |
| Half, Half, guided | Zone spread |
| Full, Full, guided | None |

The definition holds it as two `Row::When`s over Preserve details, one for the Full options and one for every filter, and a table-driven test checks every option. So the Simple tone curve and Contrast tone curve presets, which set Off, leave a short Zones group, as darktable's do.

**Fit zones,** a `Compute` end item on the Zones group's header, is darktable's two wands, auto-adjust the average exposure and auto-adjust the contrast, as one change and one history step. It sets Zone shift first, then Zone spread, both from one reading, where darktable's contrast wand reads the zones counted again after the shift. With the Full filters it is an approximation of darktable's two clicks (`docs/ports/toneequal.md`, Deliberate differences). With Zone spread hidden, it sets Zone shift alone. It is worked out from the zones' histogram (decision 107), its action `fit_zones`: the app sends `Command::Compute`, and the session hands the tool's `apply` its latest reading of `mask_histogram`.

It is drawn disabled:

- until a reading has come;
- while the tool is off, where darktable's wands turn the module on;
- from its press until a reading counted through it has come. Its writes make the reading it started from stale, and the session would refuse a second press (`Readouts::computing`, cleared as well where the session refuses the press or its values change nothing, and with the photo).

The app asks for the reading while the section is open, the group open or not (`crates/app/src/readouts.rs`). The session refuses it while the reading is not current, as darktable's wands wait for the preview (`docs/engine.md`, Open questions, Auto). The values it writes are darktable's, unrounded.

**Fit zone shift** and **Fit zone spread,** `Compute` end items on the Zone shift and Zone spread sliders, each the wand of its slider, darktable's, with its action `fit_zone_shift` and `fit_zone_spread`: Fit zone shift is auto-adjust the average exposure alone and writes Zone shift only; Fit zone spread is auto-adjust the contrast alone, at the Zone shift it is given, with darktable's corrections for the guided filter and for EIGF by feathering, and writes Zone spread only. Each reads the zones as they are now, so Fit zone shift followed by Fit zone spread is darktable's two clicks exactly, where Fit zones' one reading approximates the second. Each is one history step with one Undo. It is drawn on the slider's quad, disabled while the tool is off, until the reading has come and from a press of any of the three until a newer one has. The session refuses it while the reading is not current, as Fit zones is. Each value is kept within its control's range. Zone spread's wand is on its row, so only with the Full options. They run the same `apply` as Fit zones (`crates/tools/src/processing/tone_equalizer/fit.rs`: `shift` and `spread`, Fit zones' `fit` the two in a row).

**Show zones,** a `View` end item on the group's header with the eye icon (decision 107), the view `zones`. It shows the zones on the photo in place of the render, darktable's display exposure mask (`docs/ports/toneequal.md`, Mask display). A label at the photo's top-left corner names it, "Tone equalizer: zones". The scopes and the clipping overlay read the zones while it is on, where darktable's histogram stays on the edit. It is view state: never stored, no history step, one view across the edit (`docs/session-protocol.md`, Views). It is drawn disabled, and the session refuses it, while the tool is off or hidden, where darktable's toggle turns the module on, as Fit zones is. It turns off when pressed again, on Esc, as another photo opens, and as the tool is turned off, reset or hidden.

**The warning,** where the zones' 5th percentile lies below −7.9 EV or their 95th above −0.1 EV, shows on the graph and on the strip with darktable's sign, in the warning colour. Its tooltip says which end and names the fix: "The photo's shadows go past the −8 EV band; Fit zones, in Zones, fits the zones to the bands", and "The photo's highlights go past the +0 EV band; …" for the other end. With Main controls first on and More closed, Zones is behind More, so the graph's warning says "in More › Zones" (decision 152, rule 5). It is the one explanation inline; the rest are tooltips.

**The tool's ⋯** holds Show as Sliders, a checked item while the bands show as sliders, the action `show_as_sliders` (`tool-tone_equalizer-show_as_sliders`).

**Adjust on the photo,** the tool's one photo mode, reads the zone under the pointer and raises or lowers the tones there with the scroll, darktable's on-photo editing with the module focused ([Adjust on the photo](#adjust-on-the-photo); decisions 124 and 139).

**Words,** British English the source, American English, Ukrainian and Polish (`tool-tone_equalizer-…` in the four `tools.ftl`). A tooltip gives darktable's own word after the effect, but for Curve smoothing's, darktable's own:

| Control | Tooltip |
| --- | --- |
| A band | "Raises or lowers the tones in the −3 EV zone.", by its band; the +0 EV band's ends "and above"; its full name, what screen readers say, adds darktable's word for the tones ("−4 EV, mid-tones") |
| Zone shift | "Slides the zones along the bands (darktable: mask exposure compensation)" |
| Zone spread | Spreads the zones over more bands or gathers them, darktable's word after it (mask contrast compensation) |
| Preserve details, Smoothing size, Follow edges, Brightness from, Smoothing passes, Zone steps | Their effect, then darktable's word: preserve details, smoothing diameter, edges refinement/feathering, luminance estimator, filter diffusion, mask quantization |
| Brightness from's options | Their names kept; their own tooltips are not built |
| Fit zones | What it sets, Zone shift then Zone spread |
| Fit zone shift, Fit zone spread | What each sets, Zone shift alone and Zone spread alone, from the photo (darktable: auto-adjust the average exposure, auto-adjust the contrast) |
| Show zones | What it shows on the photo |

The en-US file overrides one message, Zone steps' ("posterize", "quantization").

**Presets,** named by their result, built in first in the header's presets: Simple tone curve, Compress shadows and highlights (the group, with Soft, Medium and Strong under it; darktable's EIGF ones), Contrast tone curve (the same three), and Fill light (relight: fill-in) (decision 106; `docs/ports/toneequal.md`, Presets). Simple tone curve's Smoothing size is the control's default, darktable's 0 unread with no filter; the two "mask blending" presets wait for layers, to get names without "mask", and the three guided filter ones for that filter.

### Adjust on the photo

The tool's one photo mode, `adjust_on_the_photo` (decision 139), is an Adjust photo mode that reads (decision 124), darktable's cursor readout and scroll with the module focused (`toneequal.c`, `mouse_moved`, `scrolled`, `gui_post_expose`). Its design is the wireframe's Tone equalizer board, frames 1, 2 and 7 to 9.

- **The line,** built, under the bands or the graph, before Curve smoothing: one line per view (`Row::WhenView`).
  - The graph's has the readouts Zone and Change at fixed places, each a `ReadoutDef` of the photo mode's reading (`ReadoutDef::mode`), then the mode's button, an `End::Mode`, the pipette with an up-down arrow, `pick-tone-equalizer`. The readouts are `Row::Line`'s `readouts`, which Colour calibration's line uses too, their values from `ProcessingTool::readout` and `ModeReading::readouts`, their words in the four languages.
  - The sliders' has the button alone, so Adjust on the photo works there too, its scroll moving the band sliders.
  - The button is declared once in each view, which `ProcessingDefinition::check` allows for a mode's end and no other end.
  - Zone is the tone under the pointer, on the graph or, while Adjust on the photo is on, on the photo, else the one fixed, its mean zone, to 0.1 EV as darktable's cursor shows it. Change is the curve's correction there in EV, to 0.01 (`tone_equalizer::Curve`). Both show a dash with neither.
  - On the graph, whether or not the mode is on, the app has the tool's `readout` read the exposure under the pointer as a point's reading (`Equalizer::show_at`, `Page::zone_at`), so the engine knows nothing of the graph's hover.
- **The declaration,** built: `AdjustDef { id: "adjust_on_the_photo", operation: "toneequal", view: None, gestures: &[Click], secondary: &[], guides: None, reads: Some("mask_at"), scroll: true }`, and its cursor in the well's Pick group, beside the pickers, with no key, the pipette with an up-down arrow, `pick-tone-equalizer`, as its button's ([cursors.md](../cursors.md#photo-modes)). `AdjustDef::reads` and `scroll` are the check's: `ProcessingDefinition::check` refuses a mode that reads a readout of no places or of another operation, or has secondary gestures, and a reading mode's cursor outside Pick or another's outside Geometry (`crates/tools`).
- **What it reads:** the operation's readout `mask_at`, the zones as the bands see them, after Zone shift, Zone spread and the smoothing, at two points:
  - the pointer's while it is over the photo (`PhotoModeCommand::Pointer`), mapped back through the geometry each time it is read, so an undo of a crop reads what is now under a pointer held still;
  - one a click fixes (`Point`), kept by the session through the geometry as a picker's point and dropped as another photo opens.

  Each is darktable's 3 × 3 read of the mask ([engine.md](../engine.md#readouts-at-places)). A drag fixes nothing, so the drag on the photo is left free; darktable's on-photo editing has no area either (decision 139, Options considered). The readings ride in the `PhotoMode` fact. While the tool is off nothing is read, darktable's "? EV".
- **In the pipeline,** a readout of places: `ReadoutDecl { id, places }`, `Resource::ReadoutPlaces`, `ReadoutValue::Places` and `PlaceStats` in `apertrust-plugin`, every manifest's readouts a `ReadoutDecl`. The pipeline writes the places' block and keys the readout by it, so the key moves with a place and not with a parameter the readout does not read. A readout of no places is keyed as before (`crates/engine/src/pipeline/readouts.rs`). The operation's `mask_at` is an entry point in `toneequal.slang` with its WGSL, its `ReadoutPass` and its decode, which reads points alone.
- **In the session,** `Pointer` and `Point` for a reading mode, `Area` refused: the places are kept, the session makes its own ask, one sample-only render a turn, and `ModeReading` rides in the fact (`session/photo_mode.rs`, `session/readouts.rs`). A reading after a move needs no render of the frame; the places are kept through a rotation and read in a cropped photo's window, the fixed place dropped with the photo; counts another sample made are read back. `Pointer` is refused with no reading mode. A pointer's reading through the session takes 2.1 to 2.8 ms at the median on the M4 with the 7R V at 2400×1600.
- **Turning it on turns the tool on,** built, as a picker's `On` does (decision 32). On a live photo that takes a pick, a tool that is off is turned on, one step of source Auto, writing no band, through the session's one rule for a picker's tool (`Engine::turn_tool_on`), so the mode reads at once. Turned on with no photo, or on one open for viewing only, it leaves the tool as it is. Turning the mode off leaves the tool on.
- **On the graph,** built, the place shown, the pointer's while it is over the photo, else the fixed one's: a dashed line at its zone and a ring on the curve there, no band highlighted.
- **A scroll,** built, over the photo raises or lowers the tones under the pointer, `PhotoGesture::Scroll`, 0.25 EV a notch, Shift 1 EV.
  - The rule is darktable's `set_new_params_interactive`: a bump at the zone's place spread by the Gaussian of σ²/2, then the fit and its bounds. It is the same rule as the graph's drag, in `apertrust_color::tone_equalizer`, and reaches the tool as `OperationGesture::Scroll` with a `StepSize` and the tool's `gesture`.
  - A fit darktable refuses writes nothing, with darktable's message as the echo.
  - A run of scrolls is one history step, the photo mode its target (`session/photo_mode/scroll.rs`, `session/history.rs`). A scroll waits for its place's reading and is applied as it arrives, a moved place dropping it.
  - Ctrl+scroll (Cmd on the Mac) still zooms, A held still pans.
  - A mouse wheel's lines are notches. A trackpad's points are made notches by darktable's attenuation (`_scroll_attenuate`, `apertrust_ui::in_notches`, as the Tools panel's rows make them). They add up from one event to the next until they make a whole one, the system's momentum after the fingers lift counting for nothing.
  - While the tool is off, turned off with the mode on or the mode turned on before the photo opened, the first scroll turns it on, writing no band, as darktable's does.
- **↑ ↓,** built, on the fixed point, while its mark has the focus: what a scroll does, at its zone, Shift 1 EV and the sliders' fine key 0.1 EV.
- **On the photo,** darktable's exposure cursor at the pointer, the system pointer hidden (`Style::Tone`); a fixed point's ring and label (`Style::Pin`); a dash with nothing read. The tool's marks are built (`tone_equalizer/on_photo.rs`), `Shape::Pointer` and `Point` in `Style::Tone` and `Pin`, the zone as it is and after the change their `tones` (`Mark::tones`, with `PlaceRead` for `marks`); the overlay draws them (`Overlay::tone` and `pin`; [gui.md](../gui.md#on-photo-overlays)) in the Viewer, the system pointer hidden where the cursor is drawn (`Pointer::Hidden`), the overlays in the gallery (`apertrust_ui::overlay`). The app (`crates/app/src/photo_modes/reading.rs`, `crates/ui/src/components/equalizer.rs`):
  - sends the pointer once a frame and clears it on leaving;
  - makes a click fix a point and a drag nothing;
  - routes the plain and Shift scroll to the mode and ↑ ↓ to the focused mark;
  - draws the graph's reading (`EqualizerReading`: the dashed line and the ring) and the cursor's tooltip.
- **It ends** with Esc or another cursor, and stays on across photos, as every Adjust photo mode does.

**Tests:**

- **Pipeline:** the readout's key moves with a place and not with a parameter the readout does not read; a readout of no places is unchanged.
- **`mask_at`:** a point against darktable's 3 × 3 read of a CPU mask, with no filter, EIGF and averaged EIGF, at the edges and off the image, on every adapter.
- **The check:** a mode that reads a readout of no places, of another operation, or has secondary gestures is refused, as is a reading mode's cursor outside Pick or another's outside Geometry.
- **The session:**
  - a reading after a move with no render of the frame;
  - a turn's moves one sample;
  - the fixed point's after a click;
  - an area refused;
  - places kept through a rotation and read in a cropped photo's window;
  - the fixed place dropped with the photo;
  - none while the tool is off;
  - `Pointer` refused with no reading mode;
  - counts another sample made read back.
- **The scroll's rule:** the bands against darktable's for a table of zones, steps and smoothings; a refused fit writing nothing. In the session: a run of scrolls one step that Undo takes back whole, a scroll before its reading applied as it arrives, a moved place dropping it, the first scroll while off one `Enable` step.
- **The graph's drag:** its drag tests, unchanged by the shared rule.
- **The line:** Zone and Change for a reading and a dash for none; Colour calibration's line unchanged.
- **The marks:** the tool's marks for a point and for no reading.
- **The overlay:** snapshots over light, dark and busy photos, a tone above 0 EV hatched.
- **The app,** frame tests through the benches (decision 120):
  - the pointer sent and cleared;
  - a click fixing a point, a drag fixing nothing;
  - the scroll going to the mode, a trackpad's points adding up to notches, Ctrl+scroll zooming, the scroll round the photo not the mode's;
  - ↑ ↓ on the focused mark, Esc ending the mode, the pointer hidden;
  - the graph's marks and its hover reading, the mode on or off.
- **The mode's button and graph:** the definition's icon; turning the mode on while the tool is off is one step, the tool left on after it; the graph's point snapshot (`equalizer-point-reading`).

### Controls

Each control is one `toneequal` parameter, shown as darktable's slider shows it. The bands, Zone shift and Zone spread and the filter's settings are shown as they are. The curve's σ is shown as darktable's Curve smoothing slider shows it, `s` with σ = √2^(1 + s); the binding computes σ as darktable's `smoothing_callback` does, in f64, rounded once to f32.

Each slider is darktable's ([Sliders against darktable](#sliders-against-darktable)):

- Its range is darktable's hard range in the unit shown, what a value may hold.
- Its track spans darktable's soft range, widening to show a value beyond it until the row is reset, as darktable's does.
- Its step is darktable's, what `dt_bauhaus_slider_get_step` gives over the soft range, and 1 for Smoothing passes, a whole number.
- Every slider shows two decimals, as darktable's do, and Smoothing passes none.

Each control has its place, label and id (decisions 136 and 137), the label in snake_case; darktable's label and tab are given beside them. Where is the page, or the Zones group on it. Below −2 EV darktable's band names are not the bands' labels: `shadows` is the −4 EV band, labelled "mid-tones" in darktable's own words (`docs/ports/toneequal.md`, Parameters).

| Where | Control (id) | darktable's label and tab | Parameter | Range | Soft range (darktable's slider) | Step | Default | Shows |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Page | −8 EV, −7 EV, … −1 EV, +0 EV (`ev_minus_8` … `ev_0`) | the same, Simple | `noise`, `ultra_deep_blacks`, `deep_blacks`, `blacks`, `shadows`, `midtones`, `highlights`, `whites`, `speculars` | −2 to +2 EV each | the range | 0.01 EV | 0 | Always, as sliders or the graph |
| Page | Curve smoothing (`curve_smoothing`) | Curve smoothing, Advanced | `smoothing`, σ = √2^(1 + s) | −2.33 to 1.67, so σ 0.6306887 to 2.5227547 | −1 to 1, σ 1 to 2 | 0.01 | 0, σ = √2 | Always |
| Zones | Zone shift (`zone_shift`) | Mask exposure compensation, Advanced | `exposure_boost` | −16 to +16 EV | ±4 EV | 0.05 EV | 0 | Always |
| Zones | Zone spread (`zone_spread`) | Mask contrast compensation, Advanced | `contrast_boost` | −16 to +16 EV | ±2 EV | 0.01 EV | 0 | With Full or Full, guided, as darktable shows it; not with Off nor the Half ones, which ignore it |
| Zones | Preserve details (`preserve_details`) | Preserve details, Masking | `details` | Off, Half, Full, Half, guided, Full, guided (`off`, `half`, `full`, `half_guided`, `full_guided`; darktable's No, Averaged EIGF, EIGF, Averaged guided filter, Guided filter); the guided ones not ported, drawn disabled and refused | none | none | Full | Always |
| Zones | Smoothing size (`smoothing_size`) | Smoothing diameter, Masking | `blending` | 0.01 % to 100 % | 1 % to 45 % | 0.5 % | 5 % | With a filter: any but Off |
| Zones | Follow edges (`follow_edges`) | Edges refinement/feathering, Masking | `feathering` | 0.01 to 10000 | 0.1 to 50 | 0.5 | 1 | With a filter |
| Zones | Brightness from (`brightness_from`) | Luminance estimator, Masking | `method` | RGB average, HSL lightness, HSV value / RGB max (`hsv_value_rgb_max`), RGB sum, RGB euclidean norm, RGB power norm, RGB geometric mean, all ported | none | none | RGB euclidean norm | Always |
| Zones | Smoothing passes (`smoothing_passes`) | Filter diffusion, Masking | `iterations`, the nearest whole number | 1 to 20 | 1 to 5 | 1 | 1 | With a filter |
| Zones | Zone steps (`zone_steps`) | Mask quantisation, Masking | `quantization` | 0 to 2 EV | the range | 0.01 EV | 0 | With a filter |
| Zones | Fit zones (`fit_zones`), a `Compute` end item on the group's header | both wands as one change, on the compensations, Advanced | none: it writes Zone shift and Zone spread | none | none | none | none | Always |
| Zones | Fit zone shift (`fit_zone_shift`), a `Compute` end item on Zone shift's row | the wand on mask exposure compensation, auto-adjust the average exposure | none: it writes Zone shift | none | none | none | none | Always |
| Zones | Fit zone spread (`fit_zone_spread`), a `Compute` end item on Zone spread's row | the wand on mask contrast compensation, auto-adjust the contrast | none: it writes Zone spread | none | none | none | none | With Full or Full, guided, as Zone spread's row |
| Zones | Show zones, the view `zones`, a `View` end item on the group's header | Display exposure mask, under every tab | none: a view, which no edit stores (rule 10) | toggle | none | none | Off | Always |

#### Sliders against darktable

Audited against darktable's `src/iop/toneequal.c`, its params and `gui_init` ([README.md](README.md), Sliders against darktable). The rows are darktable's sliders under darktable's labels, the tool's in brackets, in its parameters' units: no slider has a factor or an offset (Smoothing size's "%" format gives none, its range being above ±10). `its_sliders_are_darktable_s`, in `crates/tools/src/processing/tone_equalizer/tests.rs`, holds the definition to this table and finds no difference.

| Sliders | Range | Soft range | Digits | Step |
| --- | --- | --- | --- | --- |
| The nine bands, −8 EV (blacks) to 0 EV (speculars), " EV" | −2 to 2 EV | none | 2 | 0.01 EV |
| Curve smoothing, a slider of no parameter, `smoothing` = √2^(1 + value) | −2.33 to 1.67 | −1 to 1 | 2 | 0.01 |
| Mask exposure compensation (`exposure_boost`; Zone shift), " EV", with Auto's wand | −16 to 16 EV | −4 to 4 EV | 2 | 0.05 EV |
| Mask contrast compensation (`contrast_boost`; Zone spread), " EV", with Auto's wand | −16 to 16 EV | −2 to 2 EV | 2 | 0.01 EV |
| Filter diffusion (`iterations`; Smoothing passes), a whole number | 1 to 20 | 1 to 5 | 0 | 1 |
| Smoothing diameter (`blending`; Smoothing size), "%" with no factor, its range above ±10 | 0.01 to 100 % | 1 to 45 % | 2 | 0.5 % |
| Edges refinement/feathering (`feathering`; Follow edges) | 0.01 to 10000 | 0.1 to 50 | 2 | 0.5 |
| Mask quantization (`quantization`; Zone steps), " EV" | 0 to 2 EV | none | 2 | 0.01 EV |

Smoothing passes' step is the 1 `dt_bauhaus_slider_from_params` gives an int; every other step is `dt_bauhaus_slider_get_step`'s over the soft range, or the range where there is none, since no float from params is given one (`testing::DarktableSlider::whole`).

**Curve smoothing's ends.** darktable's slider runs from −2.33 to 1.67, σ = √2^(−1.33) = 0.6306887 to √2^2.67 = 2.5227547, which are the operation's schema's limits exactly (`docs/ports/toneequal.md`, Parameters), so the binding needs no clamp. It computes `powf(M_SQRT2_F, 1.0f + s)` in f64 and rounds it once to f32, so every platform binds the same σ, the correctly rounded one. A value set where darktable's `gui_update` shows a stored σ, `logf(σ) / logf(√2) − 1`, binds σ back within one f32 step (Q4).

The promises, the tooltips, are darktable's in British English. darktable gives a band none, so a band's says which tones it corrects in darktable's words for them ("blacks" for −8 EV, "mid-tones" for −4 EV). Its full name, what screen readers say, adds them to the label ("−4 EV, mid-tones"). A script sends `SetControl { tool: "tone_equalizer", control: "ev_minus_4", value: 0.5, done: true }`, and `apertrust-cli edit --set tone_equalizer.ev_minus_4=0.5` does the same: half a stop more for the −4 EV band.

**Presets:** eight of darktable's thirteen, built in: simple tone curve; compress shadows and highlights with EIGF, soft, medium and strong; contrast tone curve, soft, medium and strong; and relight: fill-in ([The page](#the-page), Presets). The two mask blending ones and the three with the guided filter wait.

### Main controls

The nine bands, as the graph or as sliders, with Adjust on the photo, the widget keeping its bands in both views (decision 152; [README](README.md#the-rules), rule 16). More (2) holds Curve smoothing and Zones.

### Invariants

A switched tool's rows (decision 32; [README.md](README.md), Rows every table has). No control's unit is Apertrust's: curve smoothing is darktable's own slider for σ, an exact change of coordinates, and Q4 holds the tool's values to darktable's parameters through it.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| Q0 | None: the tool off, untouched or with every control kept, or turned off holding values | | The plan's instances and cache keys; the frame, on one pipeline that the tone equalizer joins and leaves on the way | Instances, keys and frames as with no edit | Exact | Ramp, sweep, the small raw through the export and the viewport; every corpus raw |
| Q1 | The first step | The tool on at darktable's defaults, the operation's (every band 0, EIGF on the euclidean norm): a control written at its default | The tone equalizer's output over its input on the ramp, in EV; the frame, ΔE2000 against no edit: all of it, inside the gamut and within 80 % of its saturation | darktable's behaviour: every pixel scaled by the zero bands' curve, darktable's ripple, −0.013 to +0.025 EV at the default smoothing (`docs/ports/toneequal.md`, Setup), as darktable's first step does | The frame measured and reported, without a bound (decision 22); the correction within the zero bands' curve's range, 5e-5 relative, the f32 rounding the port's own GPU test allows its curve | Ramp, sweep; the chart; every corpus raw |
| Q2 | Each control, moved and reset | The −3 EV band at 0 EV, a write at its default; the −4 EV band +1 EV; −8 EV −0.5 with +0 EV +0.75; Curve smoothing 0.5 with −5 EV +0.5; Zone shift −1 EV with Zone spread +0.5 EV; Preserve details Off on the RGB power norm; Half with Smoothing passes 2, Smoothing size 3 %, Follow edges 3 and Zone steps 0.5 EV; each reset control by control (`ResetControl`) and by the header's reset (`ResetTool`) | The plan; the frame | Each move changes the frame; reset control by control, the tool stays on and renders as Q1's; the tool's reset turns it off and renders as no edit, the tone equalizer leaving the plan | Exact | Ramp; the small raw through the viewport; 90D through the viewport and the export |
| Q3 | Two controls, in either order | The −4 EV band +1 EV and Zone shift −1 EV; Preserve details Off and the RGB power norm | Frame | The same whichever was set first | Exact | Sweep; 90D through the viewport and the export |
| Q4 | Every control, the darktable match | The values of darktable's tests 0080, 0129, 0131, 0133 and 0134 and the two cases edited from them, the golden cases `toneequal-eigf`, `-average`, `-max`, `-power`, `-geomean`, `-smoothing` and `-eigf-iterations`, as darktable's sliders show them, Curve smoothing as darktable's `gui_update` shows σ | The parameters the tool binds, against those the golden harness renders each case with (`golden::ports::plan_values`); and through the operation's setup, the kernel's inputs and its curve | darktable's parameters, and so the inputs the golden harness checks against darktable's render | Exact, but σ within two f32 steps; the curve within 1e-6 relative | The seven cases' parameters, on the CPU |
| Q5 | Each control on a layer, Phase 4 | Q2's moves on a full-mask layer at 100 % | Frame, inside the mask | As the same values on the background | As Q2 | Ramp |
| Q6 | On at darktable's defaults | Every control's default made explicit; the tool on at its defaults, and off | The parameters bound (`check::switched_defaults`); the plan | Its defaults bind the operation's own exactly; on at its defaults the tone equalizer is planned with no parameter set, darktable's new instance; off, it is not planned | Exact | The CPU, a colour raw's context and an image that is not a raw |
| Q7 | Version 1's edits | Version 1 entries read from `.apxmp`: the −4 EV band +1 EV; −8 EV −0.5 and +0 EV +0.75 with −3 EV at 0; Curve smoothing 0.5; and −1 EV at 0 alone, and nothing | The tool's state; the parameters bound | Those with a value off its default read on and bind what version 1 bound; the others read off, their values dropped, the tone equalizer not planned | Exact | The CPU |

Q4 is how the tool matches darktable. The golden cases check the operation against darktable-cli at the cases' settings, ΔE2000 means of 0.0002 to 0.0004 and maxima of at most 0.0015 (`docs/ports/toneequal.md`, Results). Q4 holds the tool's controls, set to those settings, to bind those parameters.

Its first step, Q1, is the operation's curve with every band at 0, the same in every mask setting, which the port holds to darktable's restated f32 solve within 2e-5 EV (`every_band_at_zero_ripples_as_darktables`).

### Results

Measured on the Apple M4 (Metal) by `crates/tools/tests/tone_equalizer.rs`. The synthetic rows and Q4 run on CI's software GPUs too; the corpus rows run with `APERTRUST_RAW_CORPUS` and the chart's with `APERTRUST_TEST_IMAGES`, both `#[ignore]`d.

| Row | Result |
| --- | --- |
| Q0 | Holds, exactly. Frames byte-identical to no edit, the tool off and untouched or with every control kept, or turned off holding values, on the ramp and the sweep, and on the small raw through the export and the viewport, each on one pipeline that the tone equalizer joins and leaves on the way. On all 31 corpus raws the pipeline takes, the same instances and cache keys as no edit |
| Q1 | darktable's ripple, every tone brightened or darkened by up to 1.8 %; ΔE2000 max 0.481, no pixel over 1.0 on any image (below) |
| Q2 | Holds, exactly, on the ramp and on the small raw through the viewport, and on the 90D through the viewport and the export: every move changes the frame, a write at the default among them; reset control by control, the tool renders as on at darktable's defaults; the tool's reset renders as no edit |
| Q3 | Holds, exactly, on the sweep and on the 90D through the viewport and the export |
| Q4 | Holds, exactly, on all seven cases: the parameters bound, the kernel's uniforms and the curve are the cases' (below) |
| Q6 | Holds |
| Q7 | Holds, exactly |

Q1 in detail, the first step as darktable's tone equalizer switched on at its defaults gives it:

- **The ramp's greys** are each scaled by darktable's zero-band curve: −0.0135 to +0.0253 EV, the curve's own range at the default smoothing, as the setup's f64 curve gives it.
- **The frame:** the ramp a mean ΔE2000 of 0.0297, max 0.319. The sweep a mean of 0.0511, max 0.457, none over 1.0, the same inside the gamut and within 80 % of its saturation (means 0.0526 and 0.0528), as the step is one gain per pixel whatever its colour.
- **The chart:** a mean of 0.1397, max 0.480.
- **The 31 corpus raws:** means of 0.0484 (Pentax K-3 Mark III) to 0.2266 (Canon EOS 7D Mark II), maxima of 0.254 to 0.481, no pixel over 1.0 on any.

Q4 in detail: the parameters bound are the cases' bit for bit, curve smoothing's round trip through darktable's slider included (σ = √2 reads 0 and binds nothing; 1.2 reads −0.47393 and binds 1.2 back). So the kernel's uniforms, the whole-image passes' among them, and the curve are the cases' exactly.

### In the panel

- **No tabs:** one page. Show zones, darktable's display of the exposure mask, is on the Zones group's header, and works with the group closed.
- **The bands** are the nine sliders, −8 EV at the top, each filled from 0, or the graph of the bands ([below](#the-bands-graph)), by the Show as switch alone on the strip's row. Under them is the line of Adjust on the photo, its button in both views with Zone and Change before it in the Graph view alone ([Adjust on the photo](#adjust-on-the-photo)). Curve smoothing follows. The switch is a radio group of two icon buttons, Sliders and Graph, its view kept in the settings with the tool's name (`[edit.show_as_sliders]`); the tool's ⋯ holds the same choice as the checked item Show as Sliders. It is never disabled: the page has one tab, which has both views.
- **Zones** is the last group, closed at first, with the mark before its title and Fit zones, a wand, and Show zones, an eye, at the end of its header, Show zones disabled while the tool is off.
  - Open, it starts with the zones' histogram, a strip with the warnings, while the bands show as sliders (the graph draws that histogram).
  - Zone shift follows, then Zone spread, shown only with the Full options. Each has a wand at the end of its row, Fit zone shift and Fit zone spread, drawn disabled while the tool is off and until the zones' reading has come.
  - Preserve details and Brightness from are dropdowns with every option, the two guided filters drawn disabled.
  - Smoothing size and Follow edges follow Preserve details, and Smoothing passes and Zone steps follow Brightness from. All four are hidden while Preserve details is Off, at once, as darktable hides them.
- **Tracks** span darktable's soft ranges, and widen to show a value typed or scripted beyond one, as darktable's do, until the row is reset.
- **Keyboard:** every slider row is a `SliderRow`, stepping by darktable's step, Shift ten steps and Ctrl a tenth, Option on the Mac, the value rounded to the decimals shown before it is sent.
- **While closed** the section shows its title and buttons; its presets button opens its presets ([gui.md](../gui.md#a-tools-presets)), and its options hold Reset, Copy Settings and Paste Settings, then the layout's items, Show as Sliders among them.

#### The bands' graph

The page's second view is darktable's graph of the bands: `Row::Custom` with `Widget::Equalizer` over the nine bands, drawn by the design system's `Equalizer` (`docs/gui.md`, The equalizer). It is a second view of the bands that stores nothing (decision 2).

**What it draws:**

- −8 EV to +0 EV across, +2 EV to −2 EV down, the black-to-white bars at its start and under it, and each band's node with its bar from the ground.
- The curve the operation renders through the bands (`ProcessingTool::curve`, decision 31), from the fit `apertrust-color` holds for the operation's setup and the graph alike (`tone_equalizer::Curve`, decision 65). So the curve drawn is the curve rendered, exactly.
- The same curve while the tool is off, through the values it keeps (decision 115), so the curve still goes through the nodes; darktable's ripple at the defaults.
- The curve in the warning colour where the fit fails, which over the smoothing range it never does.

**A drag** anywhere on it moves the bands around the pointer's exposure, as darktable's does:

1. Each step of the pointer raises every band by its rise (the graph's height being 4 EV) times a Gaussian of the band's distance from the exposure the pointer left. The Gaussian's standard deviation is σ²/2, σ the curve's smoothing (`ProcessingTool::curve_width`), with no limit.
2. Then every band is set to the correction at its node of the curve those bands give, which keeps it within ±2 EV, as darktable's `set_new_params_interactive` and `pixel_correction` do. Both steps are `apertrust_color::tone_equalizer::raise`, which the app hands the graph, the rule the scroll on the photo follows too ([Adjust on the photo](#adjust-on-the-photo)); the `Equalizer` takes it as its step from the app (`crates/ui`, `crates/app/src/tool_panel/curves.rs`).

So after a drag the nodes sit on the curve. +1 EV at −4 EV from flat bands sets 0.96, 0.65, 0.09 and 0.04 EV from the −4 EV band out, and −0.01 at the ends. The falloff alone gives 1, 0.61, 0.14, 0.01 and 0.0003. Under the pointer, a ring of radius σ/√2 on the curve shows how far a drag reaches, and the node in reach is drawn a point larger.

Every change while the pointer moves sets the bands whose value, rounded to the two decimals their sliders show, changes. The release, or the pointer leaving the graph, ends the gesture on each band it moved, as darktable's `area_enter_leave_notify` commits the drag, the bands' `done: true` writes sent together as one `Step { source: You }` (decision 78; [history.md](../history.md#what-makes-a-step)), so the drag is one history step. The pointer's last move before the release counts, as darktable's last motion does. A double-click resets the nine bands, as its tooltip, darktable's, says: nine `ResetControl`s sent as one `Step`, one history step. A middle-click on the graph shows Sliders, the change the Show as switch makes, as darktable's middle-click switches its two layouts (built, #1555).

**By keyboard** the graph is one focus stop:

- Page Up and Page Down choose a band, Home and End the first and the last.
- The arrows move it by 0.01 EV: Shift ten, Ctrl a tenth (Option on the Mac), but never less than the 0.01 EV its slider shows, as a slider row's keys.
- Delete resets it and Shift+Delete all nine, as one `Step`.
- Each band is a slider for screen readers, named as its own slider is.

**The zones' histogram** behind the bands, with darktable's warnings where the zones overflow them, is the engine's `mask_histogram` readout (decision 19). The app asks for it while the tool's section is open, whichever view the bands show and whether or not the Zones group is open. Fit zones on its header and the wands on Zone shift and Zone spread compute from it (`crates/app/src/readouts.rs`). Until a reading comes, and while the tool is off, the graph draws none and no warning. darktable's graph scales its histogram to `max_histogram`, which only grows until the mask's settings change. The widget scales each reading to its own tallest bin.

### Gaps

What darktable's page has or does that the panel does not yet:

1. **The fit's failure message,** darktable's "the interpolation is unstable, decrease the curve smoothing": a definition implies no message for it, and the f64 fit never meets it over the smoothing range. Were it to fail, the graph would draw the bands joined by straight lines in the warning colour, and the operation would refuse to prepare.

### Design choices

- **Control ids:** the page's labels in snake_case (decisions 136 and 137), [Controls](#controls) giving each; the bands' are `ev_minus_8` to `ev_0`, and `--param toneequal.PARAM` keeps darktable's parameter names.
- **Curve smoothing:** stored as darktable's slider shows it, `s`. The binding computes σ = √2^(1 + s) in f64, rounded once to f32, so every platform binds the same σ; the schema's limits are the slider's ends exactly, so no clamp is needed.
- **Smoothing passes:** a number from 1 to 20 shown without decimals, bound as the nearest whole number, darktable's integer field. The definition format has no whole-number kind of control.
- **The bands' labels and full names:** darktable's labels, "−8 EV" to "+0 EV", with its minus sign U+2212. The full name adds darktable's word for the tones, its `$DESCRIPTION` ("−8 EV, blacks"). The promise says which tones, since darktable has no tooltip.
- **Show zones:** no control, since no edit stores a view mode (rule 10); a `View` end item, `zones`, beside Fit zones, a `Compute` end item, on the Zones group's header (`Group::ends`); Fit zone shift and Fit zone spread are `Compute` end items on the two sliders (`Slider::end`).
- **The readout's row:** the band graph and the Zones strip (in the sliders' view) draw the tool's one readout, the first of `ProcessingDefinition::readouts`; `Row::Custom` names no readout, as no tool has two yet.
- **The filter's rows:** `Row::When`s over Preserve details, which sits between them: Zone spread above it for the Full options, Smoothing size and Follow edges below it, and Smoothing passes and Zone steps under Brightness from, for every filter, as darktable's `show_guiding_controls` has it.
- **Show as:** the page's one untitled tab lists itself in `ProcessingDefinition::show_as`, as `ShowAsTab::UNTITLED`, and holds both views' rows, the page drawing one by the view the app keeps (decision 137; `docs/gui.md`, Show as). The rows of one view only are `Row::WhenView`: the line of Adjust on the photo, one for each view; Curve smoothing is outside both, so it shows in either.
- **Row ids:** Q, for tone eQualizer, since E, C, B, P, T, W and H are taken.
- **The graph's row:** `Row::Custom` with `Widget::Equalizer` over the nine bands, as decision 19 has a custom row carry a readout. It is a second view of controls that have rows of their own, which `ProcessingDefinition::check` allows beside them: one equalizer a control at most, over number controls, the equalizer the only widget allowed so until another needs it. The curve is `ProcessingTool::curve` of the first band, and the drag's reach `ProcessingTool::curve_width`, a provided method.
- **The graph while the tool is off:** the curve its kept values give (decision 115), as on: `ProcessingTool::curve` gives the curve the operation renders with them, darktable's ripple at the defaults, Q1, as darktable's graph draws it (decision 31).
- **A drag's step:** darktable's: the bands raised by its falloff at the exposure the pointer left, with no limit, then each set to the correction at its node of the curve they give, which keeps it within ±2 EV. So a drag depends, as darktable's does, on how many steps the pointer took. The widget keeps the bands unrounded through the gesture, and the renderer rounds what it sends to the two decimals the sliders show. The falloff alone would leave the nodes off the curve, by up to 0.05 EV at the default smoothing and 0.24 EV at a smoothing of −1.
- **A fit that fails:** the bands joined by straight lines in the warning colour, darktable's orange, and a drag's step undone, ending the drag, as darktable's; the operation refuses to prepare. Over the smoothing range the f64 fit never fails. Where the tool's code panics instead, the graph draws no curve and a drag moves nothing.
- **The keys:** one focus stop, as the curve's, with the keys [above](#the-bands-graph). darktable's graph takes no keys.
- **What a screen reader hears of the warnings:** the graph's description says where the zones overflow the bands ("The photo's shadows go past the −8 EV band."), before the keys.
- **The reset:** a double-click, darktable's, resets the nine bands, each with `ResetControl`, which also releases their marks.
