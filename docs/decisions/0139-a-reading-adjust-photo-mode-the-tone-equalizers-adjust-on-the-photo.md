# 0139. A reading Adjust photo mode: the Tone equalizer's Adjust on the photo

## Context

darktable's tone equalizer, with its module focused, reads the zone under the pointer and raises or lowers the tones there with the scroll wheel (`toneequal.c`, `mouse_moved`, `scrolled`, `gui_post_expose`). The preview pipe keeps the module's luminance mask (`thumb_preview_buf`). The cursor reads it at the pointer, mapped back through the modules after crop (`_get_point`), as a 3 × 3 Gaussian of the mask (`get_luminance_from_buffer`), then `log2`. A scroll re-reads that zone and writes a smooth bump into the nine bands (`set_new_params_interactive`), 0.25 EV a notch, 1 EV with Shift and 0.1 EV with Ctrl. While the module is off it shows "? EV", and the first scroll only turns the module on. The cursor shows the tone's grey before and after the change, a crosshair, a level line, an arc for the change and the zone as a label.

Apertrust has no focused tool. Its Tone equalizer offers the same as one Adjust photo mode, Adjust on the photo ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md), [0137](0137-the-tone-equalizers-page-as-redesigned-tones-and-zones.md)). The pointer reads its zone onto the graph and a Zone and Change readout. A scroll raises or lowers the tones there, and a run of scrolls is one history step. A click fixes a tone, which ↑ ↓ then act on. darktable's cursor is drawn on the photo.

Four things in the design so far do not yet cover this:

- Adjust photo modes measure nothing ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)).
- A readout has no argument ([0019](0019-scopes-and-readouts-counted-on-the-gpu.md), left open).
- A gesture's change of several controls never merges ([0078](0078-undo-redo-and-the-edits-history.md)).
- A scroll over the photo pans with every cursor ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md)).

This decision settles how the code carries it. The UX itself is the issue's and the wireframe's.

## Decision

**An Adjust photo mode may read.** It names a readout of its operation's, one that takes places. While it is on, the session keeps its places, as a picker keeps its point: the pointer's place, and one fixed point. The operation's readout is measured at those places, on the GPU, at the operation's place in the live viewport pipe. The readings go out in the `PhotoMode` fact. A scroll is a gesture the tool turns into writes, worked from the reading at the scroll's place. Its declaration, the reading on the GPU, the session's places and readings, the scroll in the tool and the session, the line's readouts, the tool's marks, the overlay's drawing of them and the app's part, the pointer, the click, the scroll, ↑ ↓ and the graph's reading, are built (#1474).

### The declaration

- `AdjustDef::reads: Option<&'static str>`: the id of a readout the mode's operation's manifest lists as taking places (below). It is not one of the tool's `ProcessingDefinition::readouts`, the whole-image readouts a client asks for by the tool and a compute reads every one of. `None` for a mode that reads nothing, as Straighten and Crop's frame.
- `AdjustDef::scroll: bool`: the mode takes the scroll over the photo, and ↑ ↓ on its fixed place ([Scroll and keys](#scroll-and-keys)). A mode that takes it reads, since a scroll acts on the reading at its place.
- A reading mode's click is its fixed place, never a tool gesture. Its `gestures` list `Click` alone: a click fixes a point, sent as the pickers' `Point` ([The session](#the-session)), never as `Gesture`. A drag fixes nothing, so a drag on the photo is left free.
- The checks hold the rest:
  - `check::accept`: `reads` names a readout of the mode's own operation that takes places, by its manifest (`ToolError::ModeReadout`);
  - `ProcessingDefinition::check`: a reading mode declares no secondary gestures, and `Click` and nothing else (`DefinitionError::ReadingGestures`);
  - `ProcessingDefinition::check`: a mode that takes the scroll reads (`DefinitionError::ScrollReads`);
  - `ProcessingDefinition::check`: a reading mode's cursor is in the Pick group, beside the pickers, since it reads the photo under the pointer; every other Adjust photo mode's stays in Geometry.
- **The Tone equalizer's mode:** `AdjustDef { id: "adjust_on_the_photo", operation: "toneequal", view: None, gestures: &[Click], secondary: &[], guides: None, reads: Some("mask_at"), scroll: true }`. Its button, an `End::Mode`, ends the line under the bands or the graph, before Curve smoothing, in both views, declared once in each (`Row::WhenView`); the graph's line has the readouts Zone and Change before it, the sliders' none, since they report what the graph marks. Its cursor is in the well's Pick group, with no key.

### The reading on the GPU

- **A readout that takes places** ([0019](0019-scopes-and-readouts-counted-on-the-gpu.md)): its operation's manifest lists it with how many places one pass reads. `Manifest::readouts` entries become `ReadoutDecl { id, places }`, 0 for a whole-image readout such as `mask_histogram`.
- **Its pass** binds `Resource::ReadoutPlaces`, a uniform block the engine writes. Each place is a box in the operation's input pixels at the pipe's scale, with its kind:
  - a point is the pixel it falls in;
  - an area is darktable's picker box, at least one pixel, which the interface takes though the Tone equalizer's mode sends points alone;
  - a place that misses the image is marked so, and reads nothing.
- **The places' bytes join the readout's key,** a whole-image result's key ([0015](0015-whole-image-passes.md)). So a new place counts again, and a band's change does not.
- **The pass's size and words** cover its largest place, the whole input, as `prepare` gives them. Its invocations outside every place do no work, still reaching the reduction's barriers.
- **`Operation::readout`** decodes the words into `ReadoutValue::Places(Vec<Option<PlaceStats>>)`, one per place, in order. `PlaceStats { mean, min, max }` is in the readout's unit. The decode adds up the pass's partials in a fixed order and touches no pixel, as the histogram's percentiles do.
- **`toneequal`'s `mask_at`**, two places, the pointer's and the fixed one: a `mask_at` entry point in `toneequal.slang`. It computes each pixel's mask with `mask_value`, as `main` and `mask_histogram` compute it: after Zone shift, Zone spread and the EIGF smoothing, from the operation's input and its whole-image results.
  - **A point** is darktable's `get_luminance_from_buffer`: the 3 × 3 Gaussian of the mask round the pixel, the edges clamped as darktable clamps them. The decode takes its `log2`.
  - **An area** gives the least, mean and greatest of its pixels' zones, `log2` of each pixel's mask. The mode fixes no area ([Options considered](#options-considered)).
  - The mean, minimum and maximum come from per-workgroup partials, which the decode folds in a fixed order.
- **Where and when, the pickers' path** ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md); [pickers.md](../pickers.md#when-it-runs)):
  - **Where:** the fitted viewport pipe alone, at every zoom, never in an export, a tile or a still.
  - **`On`** makes the operation the edited instance, its input captured into the edit cache, as a picker's `On` does.
  - **A render that runs the operation** with a changed key counts the readout in its encoder, after the operation's last pass.
  - **A place moved with no edit** runs a sample-only render after the turn's commands: one a turn whatever the number of moves, so a turn's moves coalesce to the last. The edit cache is given back to the operation's input, which the readout's pass binds; the operation's whole-image passes run only where the scratch has lost their result, and its other passes are skipped, since the pass reads only the input and those results.
  - **Readback:** the readouts' staging pair, never waited for.
  - **A lowered render** (decision 132) counts nothing, as for every readout.
- **The fixed place is kept in the original image's coordinates,** the pickers' `Place` (decision 79): mapped back from the photo through every geometry's `backward`, and forward through those before the operation into its input. So it stays on the same part of the scene as the photo is rotated or cropped. **The pointer's is kept in the photo's coordinates,** as the client sends it, and mapped back through every geometry each turn it is measured, so an edit or a history move that changes the geometry reads what is now under a pointer held still, with no new `Pointer`; darktable's `_get_point` maps only the geometries after crop.
- **The budget:** a reading within 16 ms of its command after the downscale, the moved picker area's budget. The pickers' moved area at Exposure's input, reading the edit cache, took 1.4 to 1.7 ms median on the M4 with the 7R V at 2400×1600 ([pickers.md](../pickers.md#cost)). `mask_at`'s moved place, the pipeline's sample-only render from the edit cache with darktable's defaults (EIGF), took 1.9 to 2.3 ms median to the GPU done and 2.3 to 2.7 ms to its counts read back, on the M4 at 2400×1600. Through the session, a pointer's move with the 7R V at 2400×1600 on the M4 took 3.2 to 4.7 ms median from its `Pointer` command to the fact with its reading, in three runs of 50 moves after 10. On lavapipe it is still to be measured.
- **While the tool is off** its operation is not planned, so there is no reading: the readings are `None`, darktable's "? EV". Planning the operation for the reading alone would break [0032](0032-tools-off-until-first-touched.md)'s rule that an off tool leaves the photo untouched.

### The session

- **Places through the pickers' commands,** accepted for a reading Adjust photo mode:
  - `PhotoModeCommand::Point { at, .. }` fixes a point;
  - `Area` is refused, `NotPick`, as for every Adjust photo mode: a drag fixes nothing;
  - `PhotoModeCommand::Pointer { at: Option<[f32; 2]> }`, new, is the pointer over the photo. `None` means the pointer has left the photo or the Viewer. It is refused, `NoGesture`, with no reading mode on.
  - The places are view state: no step, nothing written. `Point` stays refused, `NotPick`, while an Adjust photo mode that reads nothing is on.
  - `Switch` and `Reset` stay refused, `NotPick`, for every Adjust photo mode. `Once` naming one is refused too.
- **The fixed place lasts** until another click replaces it, the mode turns off, or another photo opens, since it names a tone of this photo; a picker's place, by contrast, is kept for the session. The pointer's goes with it, until the next `Pointer`. The mode itself stays on across photos ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)).
- **The readout is the session's own ask** while the mode is on, beside a client's `Readouts`. Its reading goes into the fact, never `Event::Readout`. A place's stats are shown only while its newest reading was counted at that place and the operation is planned. Counts another sample-only render made, as a tool picker's without its output, are read back in the same turn.
- **The fact:** `PhotoModeOn` gains `reading: Option<ModeReading>` for a reading mode:

  ```rust
  pub struct ModeReading {
      /// As `Frame::through` counts them: the commands applied when the newest reading
      /// that arrived was counted, 0 before the first.
      pub through: u64,
      /// The pointer's place while it is over the photo.
      pub pointer: Option<PlaceReading>,
      /// The point a click fixed.
      pub fixed: Option<PlaceReading>,
      /// The tool's readouts that show the reading (`ReadoutDef::mode`), of the place shown.
      pub readouts: Vec<ReadoutState>,
  }
  pub struct PlaceReading {
      /// The point, as drawn, in the photo's coordinates.
      pub at: [f32; 2],
      /// `None` until read, while the tool is off, or where the place misses the image.
      pub stats: Option<PlaceStats>,
  }
  ```

  - **The place shown** is `ModeReading::shown()`, one function for the session and the app: the pointer's while it is over the photo, else the fixed one's, else none, the issue's dash.
  - **When the fact goes out:** as a reading arrives, as a place moves, and after each change of the tool, since Change follows the bands.

### Scroll and keys

- **The gesture:** `PhotoGesture::Scroll { at: Option<[f32; 2]>, steps: i32, size: StepSize }`.
  - `steps` are the notches, positive raising. The app counts them as the zoom does: a wheel's line one notch, a trackpad's scroll gathered into notches.
  - `size` is `Normal`, `Coarse` or `Fine`. The client maps its own modifiers onto it, so the tool reads no platform's keys.
  - `at` is the pointer, which also moves the pointer's place. `None` acts on the fixed place.
  - Each scroll is one completed change, sent with `done: true`.
- **The tool's write:** `OperationGesture::Scroll { reading: PlaceStats, steps, size }`, through the tool's pure `ProcessingTool::gesture`.
  - The tool sees no point, only the reading at the place.
  - For the Tone equalizer it is darktable's `set_new_params_interactive`: from the bands as they are, a bump of `steps × step` EV at the reading's mean, where the step is 0.25, 1 or 0.1. The bump's spread is the Gaussian of σ²/2, σ the curve's smoothing. Then the fit and its bounds.
  - That one rule lives in `apertrust_color::tone_equalizer`, and the band graph's drag uses it too ([One place per rule](#consequences)).
  - A fit darktable refuses writes nothing, with darktable's message as the echo ([0118](0118-notices-over-the-photo-states-where-they-live.md)).
- **A scroll whose place has no current reading waits for it.** Its steps are kept, with any later steps at the same place added, and applied as one change as the reading arrives, as a pick is applied as its reading arrives. A move of the place before then drops them, as darktable drops a scroll it cannot read.
- **A scroll while the tool is off** turns it on, one step, as `Enable { on: true }` makes, and writes no band. This is darktable's first scroll, which turns the module on and reads nothing until its preview has run. The reading then follows.
- **Refused** as a drag is: `NoGesture` with no mode on that takes the scroll, or `at: None` with no fixed place; `NotLive`, `ViewOnly` and `Hidden`.
- **One history step for a run:** a scroll's change has its photo mode as its target ([0078](0078-undo-redo-and-the-edits-history.md)).
  - So consecutive scrolls and ↑ ↓ of one mode merge by the 10 s and 2 s rule, whatever bands each writes, as a slider nudged by the wheel does.
  - A pointer move between them is no command on the edit, so it does not split them.
  - A drag's change keeps the controls it writes as its target.
  - darktable's own undo takes each scroll back alone (its `scrolled` has no target), while its history shows one item. Apertrust merges as that history shows it.
- **The scroll over the photo** while a mode that takes it is on:
  - The plain scroll and Shift+scroll are the mode's, Shift its coarse step, darktable's. They no longer pan.
  - Ctrl+scroll (Cmd+scroll on the Mac) and the pinch still zoom.
  - A held and Alt with the arrows still pan.
  - Over the Viewer around the photo the scroll pans as ever.
  - The fine step comes from the keys alone, since Ctrl+scroll stays the zoom.
  - Every other cursor and photo mode keeps the scroll for panning ([cursors.md](../cursors.md#on-the-photo)).
- **↑ ↓** are the mode's while its fixed place's mark has the keyboard's focus, as a picker's area takes the arrows. Each press is a `Scroll { at: None, steps: ±1 }`, Shift `Coarse`, and the sliders' fine key `Fine`: Ctrl, or Option on the Mac. The focus moves to the mark as a click fixes it. Elsewhere the arrows keep their meaning.

### What it shows

- **Marks:** `ProcessingTool::marks` gains `read: &[PlaceRead]`, each the place in the operation's output, `Placed::Pointer` or `Point`, with its stats. The tool returns the marks, which the session maps forward as every mark ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)).
- **New in the closed lists:**
  - `Shape::Pointer`, drawn at the live pointer while it is over the photo, the system pointer hidden, so it never lags a round trip. A held pan's hand replaces it.
  - `Shape::Point([f32; 2])`.
  - `Style::Tone`: darktable's exposure cursor, its sizes in points at every zoom. An outer disc of 16 points in the grey of the tone as it is, hatched above 0 EV; an inner disc of 8 in the grey after the change; a crosshair and a level line; an arc at the left, 45° a EV, rising for a raise; the label on a plate shaded from the tone after, its text darktable's `match_color_to_background`. Each grey is `(2^EV)^(1/2.2)`, darktable's.
  - `Style::Pin`: a fixed tone, the tone's discs in a white ring, with its label, as the wireframe draws it.
- **The tones a mark shows:** `Mark::tones: Option<Tones { before, after }>`, in EV, which `Tone` and `Pin` read. These greys are the photo's own tones, which the overlay may draw ([gui.md](../gui.md#on-photo-overlays)). With no reading the discs stay empty and the label is a dash.
- **The words:** a mark's label, the zone "−6.3 EV", is the tool's `MarkLabel`, translated by the client.
- **The readouts on the line:**
  - `Row::Line` takes `readouts: &[ReadoutDef]`, each at a fixed place, as wide as its widest text and number in every language. Colour calibration's line holds one.
  - `ReadoutDef::mode: Option<&'static str>` marks a readout of a photo mode's reading. Its value comes from `ProcessingTool::readout`, which gains `reading: Option<&PlaceStats>`, the place shown. It goes out in `ModeReading::readouts`, a dash while the mode is off or nothing is shown.
  - A readout with no `mode` goes out with the tool's state, as now.
  - The Tone equalizer's two: `zone`, the place's mean, and `change`, the curve's correction there in EV (`tone_equalizer::Curve`).
- **The graph:** the app hands `Equalizer` the zone at the place shown, its mean, as the dashed line and a ring on the curve. It does this for the tool whose mode the fact shows. The widget draws numbers on its axis and knows no tool.

## Options considered

- **A point or an area, a click fixing a point and a drag an area,** its range shaded on the graph and labelled with its darkest to brightest zones:
  - darktable's on-photo editing has no area: it reads the tone under the pointer and scrolls it.
  - An area does nothing a point cannot: a scroll or ↑ ↓ on it moves the bands at its average zone, as a point at that tone does.
  - Its range readout, "−1.8 to −0.4 EV", is what the zones' histogram and Show zones already show.
  - It is one gesture more to learn, where a drag on the photo is left free.
- **The mask kept as an image in the viewport,** darktable's `thumb_preview_buf`, each move a probe of it:
  - 15 MB at 2400×1600 while the mode is on, and a full-image pass each time the mask's key changes.
  - A second path beside the readouts' and the pickers'.
  - The time to a reading is the same readback either way. The probe's GPU time is the one saving, about 0.08 ms to a sample render's 1 to 2 ms, neither near the 16 ms budget.
- **The client asks `Readouts` with a point,** and sends the zone with its scroll:
  - The client would keep the fixed place through the geometry, against the rule that points go through the engine.
  - A script could hand the tool any zone.
- **A Pick photo mode with a scroll:** a picker ends as its tool changes and as another photo opens, and applies each reading as a pick. The mode must stay on through its own writes and across photos, and a reading here writes nothing.
- **Hover and click as `PhotoGesture`s** the tool reads: a place is state the session keeps and measures, not a write ([0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md) kept `Point` and `Area` out of `Gesture` for that reason).
- **The session composing the marks from its places:**
  - Simpler for the session, but a second drawer of a tool's marks beside `marks`.
  - The tool would give its numbers and words through a second function anyway.
- **Zone and Change in `ToolState`:** a values report on every pointer move, of view state that belongs to the photo mode.
- **Each scroll a step, darktable's undo:** a run of scrolls would be a dozen steps in History, against the issue and darktable's own history item.
- **A scroll at a place not yet read dropped,** darktable's way: a scroll in the same frame as the move that reached the place would be lost, and that is common at 60 frames a second.
- **Its cursor in Geometry,** with every other Adjust photo mode's, or a group of its own: it reads the photo under the pointer as a picker does, so it sits with the pickers.
- **`reads` naming one of the tool's `ProcessingDefinition::readouts`:** a compute waits for a reading of every one of those, and a reading at places comes only while the mode is on.
- **A fixed place kept across photos:** a place is the photo's, in its own coordinates; on another photo it marks nothing in particular. The mode stays on, its fixed place dropped with the photo.
- **The tool planned for reading while off:** the mask would need the operation's passes in the frame, against [0032](0032-tools-off-until-first-touched.md).

## Consequences

- **[0019](0019-scopes-and-readouts-counted-on-the-gpu.md)**: a readout may take places, settling its open "readout with an argument".
- **[0124](0124-photo-modes-pick-adjust-and-mask-one-on-at-a-time.md)**: an Adjust photo mode may read, its cursor in Pick. `PhotoGesture` gains `Scroll`, and `PhotoModeCommand` gains `Pointer`. `Point` is taken by a reading mode. The marks' closed lists grow.
- **[0078](0078-undo-redo-and-the-edits-history.md)**'s merge rule ([history.md](../history.md#merging-consecutive-changes)): a scroll's target is its photo mode.
- **[0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md)**'s scroll ([cursors.md](../cursors.md#on-the-photo)): a mode that takes the scroll has it over the photo.
- **[0137](0137-the-tone-equalizers-page-as-redesigned-tones-and-zones.md)**'s step 6 is this.
- **The docs:** [pickers.md](../pickers.md), [session-protocol.md](../session-protocol.md#photo-modes), [engine.md](../engine.md#readouts), [gui.md](../gui.md#on-photo-overlays) and [tools/tone-equalizer.md](../tools/tone-equalizer.md#adjust-on-the-photo) describe it.
- **One place per rule:**
  - darktable's `set_new_params_interactive` moves into `apertrust_color::tone_equalizer`, which the tool's scroll calls.
  - The band graph's drag calls it through the app, the `Equalizer` widget taking it as its step, as it takes `settle` now, so the drag and the scroll are one rule.
  - The cursor's greys are one function of the overlay.
- **Tests:**
  - `mask_at` at a point against darktable's 3 × 3 read of a CPU mask, and an area's least, mean and greatest against a CPU count, on every adapter, CI's software GPUs included.
  - A key with places, a band change counting nothing, and a moved place a sample-only render.
  - In the session: places kept through a rotation, a scroll waiting for its reading, the first scroll while off turning the tool on, and a run of scrolls one step that Undo takes back whole.
  - The tool's write against darktable's bands for a table of zones, steps and smoothings.
  - In the app: the marks' snapshots, the scroll going to the mode and Ctrl+scroll zooming, and ↑ ↓ on the focused mark.
- **Built with #1474**, one commit each, in [tools/tone-equalizer.md](../tools/tone-equalizer.md#adjust-on-the-photo)'s order.
- **The cursor's group:** Pick, beside the pickers, for a mode that reads ([The declaration](#the-declaration)).
