# Crop

## In short

Crop is the tool `crop`, version 1, switched. It is darktable's crop in the first pass (decision 2). The person uses it to change the framing: it keeps the part of the photo they choose, at an aspect or freehand. The tool works on the background only and has no Auto. It drives one operation, `crop` (camera RGB 24.5, [../ports/crop.md](../ports/crop.md)), off on a new photo as darktable's module is (decision 32).

### The page

- **In darktable's order:** the Aspect list with the frame's way up as its end item; Size, Apertrust's own; Show guides; and the Margins group, closed at first, as darktable's `plugins/darkroom/crop/expand_margins` is (`gui_init`, `crop.c:1252-1451`).
- **The tab** is Geometry in both built-in workspaces, after Rotate and Perspective and before Orientation (decisions 38 and 96).
- **On the photo,** the Crop photo mode edits the frame directly: a drag of a corner, an edge or the inside. The Crop button at the Aspect row's end and C turn it on ([On the photo](#on-the-photo), decision 124).
- **Crop's input** is the developed image after Orientation's turn. The tool's pure functions read it (`ProcessingDefinition::reads_stage`, `ImageContext::stage`), as darktable's GUI reads `dt_dev_get_processed_size`.

### The controls and what they bind

The tool owns all six of the operation's parameters. Ids are the labels' English words in snake_case (decision 136).

| Control id | Parameter | Shown as | Default | Range |
| --- | --- | --- | --- | --- |
| `left` | `cx = shown / 100` | a slider in Margins, % | 0, or the user crop's left × 100 | 0 to 99 − Right |
| `right` | `cw = 1 − shown / 100` | a slider in Margins, % | 0, or (1 − the user crop's right) × 100 | 0 to 99 − Left |
| `top` | `cy = shown / 100` | a slider in Margins, % | 0, or the user crop's top × 100 | 0 to 99 − Bottom |
| `bottom` | `ch = 1 − shown / 100` | a slider in Margins, % | 0, or (1 − the user crop's bottom) × 100 | 0 to 99 − Top |
| `aspect_first_term` | `ratio_d` | no row: the Aspect list and the flip write it | −1 | ±16,777,216, whole |
| `aspect_second_term` | `ratio_n` | no row: the Aspect list writes it | −1 | ±16,777,216, whole |

- **The Aspect list** (`aspect_ratio`) holds 23 aspects, darktable's 22 and 5.8's 1.91:1, each writing both terms and then the four margins at that aspect. It also takes typed text (`7:5`, `5/7`, `1.4`). **The flip** (`flip`) turns the frame's way up. **Size** (`size`) types the window's width and height in pixels as an export writes them.
- **Show guides** (`tools.crop.show_guides`) is a setting of the app, never in the edit.
- **−1:−1** is darktable's "not set yet". The operation renders it as Freehand, and the app fills it with the last aspect chosen.
- A script sends `SetControl`, and `apertrust-cli edit FILE --set crop.left=10` leaves the terms at −1:−1, rendered as Freehand, as darktable-cli does.
- **Presets:** darktable has none for crop.

### Rules a change keeps

- **Off is a no-op.** The tool is off on a new photo. Untouched or with every control kept, its instances, keys and frames are those of no edit (row X0 of the [invariants](#invariants)). The first write turns it on. Turned on at its defaults, it binds the operation's own (X7).
- **A margin is held away from its opposite** by darktable's 1 % (`MIN_CROP_SIZE`), so the two never pass each other. A value its opposite's move leaves outside is clamped in the same change, and one a script sends outside is refused (X9).
- **One owner per parameter.** The terms have no row but the Aspect list and the flip write them. Every write that moves the frame at an aspect writes every margin in one `SetControls`, so the session's follow writes leave them as written.
- **Crop follows Orientation's turns** (decision 27). Orientation's `SetControls` and Crop's go in one `Step`, so one Undo takes both back. Nothing is written for a whole frame, while Crop is off, or by Orientation's reset (X15).
- **The engine reads no settings** (decision 43). The app writes the remembered terms into the same change and history step as a crop's first write at −1:−1.
- **The frame on the photo runs no processing while dragged.** Under the `uncropped` view the margins feed no pass. Each drag's release that moves the frame is one history step. Leaving the photo mode commits nothing.
- **The tool's values match darktable's.** Row X4 holds the golden cases' values to bind darktable's parameters, to one f32 step.

### Built and planned

- **Built:** the tool, its binding, the follow writes, Size, the flip, the typed ratio, a DNG's user crop, Orientation's turns, the frame on the photo and its invariant rows. There are no gaps ([Gaps](#gaps)).
- **Built:** its well items (decision 161): the frame's way up, `flip` (order 100), and the Aspect row, `aspect_ratio` (200), in the Crop group's list, drawn by the app from the declaration ([cursors.md](../cursors.md#the-api)). The list shows Landscape orientation and Portrait orientation, one checked and X on the other, a separator and the 23 aspects with the one in use checked. They are the Crop cursor's options: an aspect writes what the Aspect row writes, the terms with the four margins and the last aspect remembered, as one change, and the other way up runs `flip` as X does; each choice, the line already checked included, then makes Crop the cursor chosen and turns its frame on, as its face and C do, the line checked writing nothing. The ways up are disabled in Freehand (`tool-crop-action-flip-unavailable`). The tests are `crates/app/src/tests/crop.rs`.
- **Planned:** the row X5, each control on a layer, comes with layers. The margins' actions `tool-crop-control-left`, `-right`, `-top` and `-bottom` come with decision 98's actions of every control.

### Where the code and tests are

- `crates/tools/src/processing/crop.rs`: the definition and the binding. The frame's maths are in `crop/frame.rs`, the frame on the photo in `crop/on_photo.rs`. The last aspect is the app's, in `crates/app/src/crop.rs`.
- The operation: `crates/op/crop`, specified in [../ports/crop.md](../ports/crop.md).
- `crates/tools/tests/crop.rs`: the invariant rows, as the tests `x0_…` to `x15_…`. The tool's source holds `its_sliders_are_darktable_s` and the gesture tests in `crop/on_photo/tests.rs`.
- The app's tests are `crates/app/src/tests/crop.rs`, `crop_turns.rs` and `crop_frame.rs`. The engine's are `crates/engine/src/session/tests/crop_frame.rs`.
- The app draws the page from the definition ([gui.md](../gui.md)). How a tool's rows work is in [README.md](README.md).

### Checking a change

- `cargo test -p apertrust-tools --test crop` runs the rows. The rows on the small raw run on CI's software GPUs. The corpus and 90D rows run with `APERTRUST_RAW_CORPUS` and are `#[ignore]`d.
- The app's and the engine's crop tests run with `cargo test --workspace`.
- `cargo run --release -p apertrust-golden -- run crop-3-2` checks the operation against darktable-cli. The golden cases are `crop-3-2`, `crop-3-2-whole`, `crop-freehand`, `crop-square-0094` and `crop-turned`.

## Details

### Status

Tool `crop`, version 1, switched. It works on the background only and has no Auto.

Its header's tooltip says what it does (`tool-crop-description`, [gui.md](../gui.md#the-headers-tooltip)): "Keeps the part of the photo you choose." It adds when to reach for it (`tool-crop-when`): "To trim the edges, or change the shape."

It is darktable's crop in the first pass (decision 2), its page in darktable's order: the Aspect list, its end the frame's way up; Size, Apertrust's own; Show guides; and the Margins group, closed at first, as darktable's `plugins/darkroom/crop/expand_margins` is (`gui_init`, `crop.c:1252-1451`). Its tab is Geometry in both built-in workspaces, after Rotate and Perspective and before Orientation, in the one order they share (decisions 38 and 96).

It drives one operation, `crop` (camera RGB 24.5, [../ports/crop.md](../ports/crop.md)), off on a new photo as darktable's module is (decision 32), and owns its six parameters. Its pure functions read crop's input, the developed image after Orientation's turn (`ProcessingDefinition::reads_stage`, `ImageContext::stage`), as darktable's GUI reads `dt_dev_get_processed_size`.

**Status:** built, in `crates/tools/src/processing/crop.rs`, its frame's maths in `crop/frame.rs`. The app draws it from its definition (`docs/gui.md`, Tool panels from definitions); the last aspect is the app's (`crates/app/src/crop.rs`). Its frame on the photo, the Crop photo mode, is `crop/on_photo.rs` ([On the photo](#on-the-photo)).

- Its rows are tests in `crates/tools/tests/crop.rs`, the tool's source and the app's `crates/app/src/tests/crop.rs` and `crop_turns.rs`; [Results](#results) gives what they measured.
- Every row is exact but X4 and X8, whose bounds are darktable's own, and X15, within the window's truncation to whole pixels and darktable's stored margins.
- Measures and test images are in [README.md](README.md).

### Controls

| Control | Parameter | Shown as | Default | Range |
| --- | --- | --- | --- | --- |
| Left (`left`) | `cx = shown / 100` | a slider in Margins, % | 0, or the user crop's left × 100 | 0 to 99 − Right |
| Right (`right`) | `cw = 1 − shown / 100`, darktable's factor −100 and offset 100 | a slider in Margins, % | 0, or (1 − the user crop's right) × 100 | 0 to 99 − Left |
| Top (`top`) | `cy = shown / 100` | a slider in Margins, % | 0, or the user crop's top × 100 | 0 to 99 − Bottom |
| Bottom (`bottom`) | `ch = 1 − shown / 100` | a slider in Margins, % | 0, or (1 − the user crop's bottom) × 100 | 0 to 99 − Top |
| `aspect_first_term` | `ratio_d` | no row: the Aspect list and the flip write it | −1 | ±16,777,216, whole |
| `aspect_second_term` | `ratio_n` | no row: the Aspect list writes it | −1 | ±16,777,216, whole |

- **The margins** are stored as shown, each from its own edge, and the binding converts back in f64, rounded once. A margin's range follows its opposite's, keeping darktable's 1 % (`MIN_CROP_SIZE`, `_update_sliders_and_limit`), so the two never pass each other: a value its opposite's move leaves outside is clamped in the same change, and one a script sends outside is refused.
- **Defaults:** the operation's for the photo in the units shown (`ProcessingTool::defaults`): the whole frame, or a DNG's DefaultUserCrop where darktable keeps one (`Camera::user_crop`, decision 24), as darktable's `reload_defaults` gives.
  - The tool stays off on a new photo.
  - Turned on, its frame starts there, fitted by the follow writes to the last aspect chosen where that is not Freehand, as `gui_update` then `_commit_box` fit it.
  - Its reset brings the margins back there and turns it off.
- **−1:−1** is darktable's "not set yet", which the operation renders as Freehand and darktable's GUI fills with the last aspect chosen ([The last aspect](#the-last-aspect)).

**The Aspect list** (`Row::Preset`, `aspect_ratio`): 23 aspects in darktable's sorted order. 22 are the reference release's; 1.91:1 (1080:566, `ratio_1_91_1`), between 1.85:1 and 2:1, follows darktable 5.8 ahead of it, and the rest of the tool's port does not move. Each writes `aspect_first_term` and `aspect_second_term`. The follow writes on them (`PresetRow::follows`) then write the four margins at that aspect, `_aspect_apply(GRAB_HORIZONTAL)` then `_commit_box`.

- The option shown is the one whose terms are `|aspect_first_term|` and `aspect_second_term`, as `gui_update` compares them. Else it is Custom, its terms alone, "173:10", where darktable's `%d:%d %2.2f` adds their ratio.
- The list takes typed text (`PresetRow::typed`): `x:y` or `x/y`, its terms' larger first, or a decimal through darktable's `_float_to_fract` and binary GCD. So `1.4` gives 7:5, written as both terms in one `SetControls`.
- Text darktable refuses sends nothing. The field is drawn in its error state with darktable's words until another change in the Tools panel, the focus leaves the row or another photo opens. An undo or redo leaves it.

**The frame's way up** (`flip`, the Aspect row's end item, `Face::Either`): a landscape frame is one whose window, in pixels of crop's input, is at least as wide as tall, else it is a portrait one. A press, or X, negates `ratio_d` and holds the frame at the turned aspect, darktable's `_event_key_swap` then `_commit_box`, as one `SetControls`. The flip is disabled in Freehand, and at −1:−1 only where the last aspect chosen is Freehand. A new crop shows the remembered aspect, and the flip, the button and X alike, turns it.

**Size** (`Row::Fields`, `size`, labelled "Size" at its start): the window's width and height in pixels as an export writes them before any resize, `apertrust_color::crop::window` on crop's input with the export's alignment. While the tool is off, it shows its defaults' window, a DNG's default user crop or else the whole photo.

- A width or height typed sets that side about the frame's centre and the other at the aspect. It is held to the photo, then aligned and clamped as `_commit_box` leaves it, every margin in one `SetControls`.
- In Freehand the other side is kept and its margins are not written. But while the tool is off, the margins its rocker kept are written back to its defaults', a DNG's default user crop or else the whole photo, as it shows.
- A value that is no whole number above 0 is refused.

**Show guides** (`tools.crop.show_guides`, a setting of the app, never in the edit): the Toolbar's guides inside the frame while Crop's photo mode is on, where this or the Toolbar's Guides is on (`AdjustDef::guides`).

#### The last aspect

darktable keeps the last aspect chosen in its darktablerc and writes it into a crop at −1:−1 as it shows the module (`gui_update`, `crop.c:1135-1139`). Apertrust keeps it in `tools.crop.aspect_first_term` and `aspect_second_term` (`docs/settings.md`, A tool's settings):

- **Written** as an Aspect option or a typed ratio changes the aspect, by the terms' magnitudes, so the flip is never remembered. The header's reset writes 1:0, the original image, its default too, where darktable's are 0:0, Freehand, as its `gui_reset` writes. A term `--conf` sets holds for that run, as every `--conf` setting does (decision 43): neither an Aspect option nor the reset changes it.
- **Shown:** a crop at −1:−1 shows the remembered terms, its Aspect option and flip worked out for them, and Size too while it is on. While it is off, Size stays its defaults' window, a DNG's default user crop or else the whole photo.
- **Read:** a crop's first write at −1:−1, a control's change, the flip, Size or the rocker turning it on, starts with the remembered terms in the same change and history step: `SetControl` of both before it in one `Step`, or added to its `SetControls` where it lacks them. An Aspect option writes its own terms, as does a typed ratio; a control's reset, the tool's reset and the tool turned off write none, as darktable's reset at the default changes nothing. The engine reads no settings (decision 43).
- **The CLI** reads none: `apertrust-cli edit FILE --set crop.left=10` leaves −1:−1, rendered as Freehand, as darktable-cli does.

#### Orientation's turns

Orientation's four buttons move the frame with the photo, so it keeps the same part of it, as darktable's `_crop_callback` (`flip.c:511-523`) calls crop's `_crop_handle_flip` (`crop.c:1235-1250`). Crop follows them (`ProcessingDefinition::follows_actions`, decision 27; rule 13): its `after_action` gives the margins after the turn, `turned`, wherever the button runs, its key and the photo's Orientation ▸ too.

| Orientation's action | Left | Right | Top | Bottom |
| --- | --- | --- | --- | --- |
| Flip horizontally (`flip_horizontally`) | Right's | Left's | kept | kept |
| Flip vertically (`flip_vertically`) | kept | kept | Bottom's | Top's |
| Rotate 90° clockwise (`rotate_90_clockwise`) | Bottom's | Top's | Left's | Right's |
| Rotate 90° anticlockwise (`rotate_90_anticlockwise`) | Top's | Bottom's | Right's | Left's |

- **darktable's table** maps the operation's fractions (`cx = 1 − cw` and the rest). On the margins as shown, each margin takes the one of the edge that turns to its own. So a turn and its inverse, and each mirror twice, give them back exactly.
- **Every margin is written,** in one `SetControls`, so the follow writes leave them as written. darktable's `_commit_box` returns at once inside the `gui_update` that follows (`DT_IN_GUI_UPDATE`), so its crop is stored as mapped, unaligned. The terms are kept: the frame and its input turn together. So a 3:2 frame on a landscape photo lies at 2:3 on the turned one, its way up turned.
- **One change:** Orientation's `SetControls` and Crop's in one `Step`, a step of each tool in one batch, Orientation's first, which one Undo takes back, as darktable adds the flip's history item and then crop's.
- **Nothing is written** for a whole frame, which darktable leaves alone (`crop.c:1238-1239`), nor while Crop is off, which a write would turn on; nor by Orientation's reset, nor a script's write of its orientation, which darktable never hands crop.

### On the photo

The frame is edited on the photo through Crop's Adjust photo mode `crop` (decision 124, [cursors.md](../cursors.md#photo-modes)). It has two doors:

- its cursor, **Crop**, the one cursor of the Toolbar well's Crop group, its face, on C (darktable's key for the module);
- its second door, the Crop button at the Aspect row's end, lit while it is on.

Apertrust has no focused tool: this replaces darktable's module focus (`commit_params`, `crop.c:625-632`; `gui_focus`).

- **Choosing it,** by its face, C or the button, turns it on and reveals the tool: its tab chosen, its section opened.
- **Leaving it** sends `Off`. These leave it:
  - its face or button again;
  - Esc with no drag under way (during one it gives the drag up and the mode stays on);
  - another cursor or photo mode;
  - another tool's control, preset, reset or rocker;
  - Crop's own reset, its ↺;
  - the whole edit's reset;
  - a style applied or cleared, or a copied edit applied;
  - Crop's own: Enter with nothing focused but the photo or the frame, or a double-click inside the frame.
- **Leaving commits nothing:** each drag was a step at its release. The mode stays on across photos, zooms, Crop's own controls, a control's reset among them, Undo and Redo, and is never saved.
- **The view:** crop's manifest lists `uncropped` in `photo_mode_views`; under it the live frame plans the photo whole, crop no pass, as darktable's focused pipe renders the whole image. An export, a thumbnail and the golden harness never get it.
- **A drag of the frame runs no processing.** Under that view the margins feed no pass, so each step plans the live frame as shown. At Fit and zoomed past it the session renders and publishes nothing, telling the step's values and marks at once ([engine.md](../engine.md#drags)). Leaving the photo mode changes the view, so the next frame is the cropped one.
- **The frame:** one `Outline` mark of the window's corners, `Style::Frame`, grabbing. Outside it the photo is darkened. Its handles are at the corners and edges, the grabbed one held while dragged.
  - In its centre it shows its size in full-size pixels, before any resize an export makes, "4797 × 3198 px".
  - Over the size it shows its aspect, as its option in the Aspect list reads before its name: "3:2", "9:7" for darktable's 45:35, "√2:1", "φ:1" or "1.85:1", the other way round once turned, "2:3".
  - A typed ratio shows its terms where both are whole numbers up to 99, else their ratio to two places.
  - In Freehand or at the original image it shows the frame's own ratio, "1.47:1" or "1:1.47", darktable's ratio without its brackets and spaces (`on_photo::aspect_words`; `tool-crop-frame-size`, `-aspect`, `-wide`, `-tall`, `-square`, `-root-two`, `-golden`).
  - While Crop is off the mark is its defaults', a DNG's default user crop or else the whole photo, with its size and ratio. A drag starts from it at the aspect the Aspect row shows, turning Crop on.
  - A new crop, at −1:−1, is the exception. It shows its frame at the last aspect chosen instead, as the terms its first drag writes first leave it, and until the session's marks follow those terms (the app's `crop::shown_marks`). So the press is read against the frame the drag starts from, and a drag outside that frame writes nothing.
- **The pointer,** from `frame_grab`, the same zones the drag reads: a resize pointer over a corner or an edge, within darktable's 30 points (0.45 of the frame while it is the whole photo). Inside it is the move pointer, and outside the arrow.

| Gesture | Keys at the press | What it does | darktable |
| --- | --- | --- | --- |
| Drag a corner or an edge | | Resizes it, held to the aspect, 1 % of the photo at least, grown at the aspect until no side is under 1 % of the photo's side along it once aligned, rather than the aspect lost, never past its edges | `mouse_moved`, `_aspect_apply` |
| Drag a corner or an edge | Shift | Scales about the centre, the proportions at the press kept | the `shift_hold` branch |
| Drag inside | | Moves it, stopped at the photo's edges | `GRAB_ALL` |
| Drag inside | Shift; Cmd or Ctrl; both | Only vertically; only horizontally; not at all | `shift_hold`, `ctrl_hold` |
| Drag outside | | Nothing | |
| Right-click, anywhere on the photo | | Resets the frame to the whole photo at the aspect, from its top left; where it is already, nothing, but for a new crop, whose right-click still writes the last aspect chosen, turning Crop on with a History step, the frame unmoved, as darktable's always adds a history item | secondary `button_pressed` |
| Arrows on the focused frame | Shift | Moves it a screen pixel, ten with Shift; nothing while a press on the photo is under way | |
| Esc during a drag | | Gives the drag up, the frame back, the photo mode on | |

- **Each drag's release** that moves the frame goes through `_commit_box`, as `button_released` does: one history step, merging as a slider's change does; its History line says the window's size, "4797 × 3198" (`ProcessingTool::summary`, `tool-crop-summary`). The keys are read at the press and kept for the drag.
- **Screen readers:** the frame is a node after the photo in the Tab order, "Crop frame", its value its words spoken, "4797 by 3198 pixels, 3:2" (`tool-crop-frame-size-spoken`); the arrows move it. A polite live region says what a drag's release changed, "Crop 4797 × 3198"; choosing and leaving are said as every cursor's.
- **Tests:**
  - The gestures, in `crop/on_photo/tests.rs`, against `mouse_moved` restated.
  - In the engine's `session/tests/crop_frame.rs`:
    - the view and a drag, a right-click, a drag outside the frame, a drag given up, one while Crop is off, a frame dragged far in one step;
    - a client's `Step` applying in order;
    - a drag and a drag given up rendering nothing;
    - the scopes asked with a step counting the frame shown;
    - quick margin changes under the frame merging within the review of the frame shown;
    - the photo mode turned off and an Exposure change rendering;
    - zoomed to 100% a drag, and a step with a pan inside the detail's margin, rendering nothing while an Exposure change renders the detail.
  - Through the app's frame, in `crates/app/src/tests/crop_frame.rs`:
    - choosing, leaving, a field's Enter, Esc, the right-click, a right-click and a key during a drag;
    - the last aspect;
    - a new crop's drag outside its frame writing nothing;
    - the frame's node and its words following a drag;
    - the pointer;
    - where the guides go (`App::guides_in_frame`, not their drawing);
    - the live region;
    - another tool's change ending it and Crop's own keeping it;
    - Crop's ↺ ending it, as another tool's does, and a control's reset keeping it (`reset_cursors.rs`).
  - The frame's snapshots at rest and dragged in both themes and zoomed, `crop-frame-*` (`photo_modes/tests.rs`).

### Sliders against darktable

| Control | Hard range | Soft range | Factor, offset | Digits shown |
| --- | --- | --- | --- | --- |
| Left (`left`) | 0 to 0.99 | follows Right | 100, 0 | 2 |
| Right (`right`) | 0.01 to 1 | follows Left | −100, 100, its track reversed | 2 |
| Top (`top`) | 0 to 0.99 | follows Bottom | 100, 0 | 2 |
| Bottom (`bottom`) | 0.01 to 1 | follows Top | −100, 100, reversed | 2 |

The hard ranges are `commit_params`' clamps; darktable's widgets declare 0 to 1 (`gui_init`, `crop.c:1417-1443`). `its_sliders_are_darktable_s` holds the definition to this table.

### Main controls

Aspect ratio with the frame's way up and the Crop mode (decision 152; [README](README.md#the-rules), rule 16). More (3) holds Size, Show guides and Margins.

### Invariants

A switched tool's rows ([README.md](README.md#rows-every-table-has)), then the flip, the margins' ranges, Size, the Aspect list, a typed ratio, the flip's button, a DNG's user crop and Orientation's turns. X5, on a layer, comes with layers.

| Row | What | Must | Tolerance | Images |
| --- | --- | --- | --- | --- |
| X0 | The tool off, untouched or with every control kept | Instances, keys and frames as with no edit | Exact | The small raw; every corpus raw, instances and keys (`#[ignore]`) |
| X1 | The first step: a control written at its default | darktable's new instance; the frame no edit's, its plan without crop | Exact | The small raw |
| X2 | Each control moved and reset: each margin to 10 %, 3:2, 16:9, a typed 7:5, the flip; reset control by control and by the header | Each changes the frame; one control's reset keeps the tool on; the header's reset turns it off, rendering as no edit | Exact | The small raw; the 90D (`#[ignore]`) |
| X3 | Two margins in either order, in Freehand | The same frame | Exact | The small raw; the 90D (`#[ignore]`) |
| X4 | The values of `crop-3-2`, `crop-freehand` and `crop-square-0094` set through the tool | The operation's parameters as the sidecars give them | One f32 step | CPU |
| X6 | Identity margins at any aspect | In the viewport a no-op; in an export a no-op but for an exact aspect's alignment: mire1 at 3:2 exports 3906 × 2602 from x 0, `modify_roi_in`'s unaligned corner | Exact | CPU; `crop-3-2-whole` |
| X7 | On at its defaults | Binds the operation's own (`check::switched_defaults`) | Exact | CPU |
| X8 | The flip twice | `aspect_first_term` back exactly; each press darktable's frame | darktable's alignment | CPU |
| X9 | A margin against its opposite | With Right at 30, Left's range ends at 69 and a value past it is refused, as a script's is; a sidecar's Left 80 and Right 30 clamped on reading to 69 and 19 | Exact | CPU |
| X10 | Size | The export's size before any resize at 3:2, 16:9, 7:5 and Freehand, upright and turned; 1920 typed at 16:9 gives 1920 × 1080 within the alignment, about the frame's centre; in Freehand a width keeps the height, Top and Bottom not written; 9000 held to the photo; 0, −5 and 1.5 refused | Exact | CPU |
| X11 | An Aspect option | 3:2 and 16:9 write darktable's margins, restated; the original image on a landscape and a portrait photo | Exact | CPU |
| X12 | A typed ratio | `7:5`, `5/7`, `1.4` and `1,4` give 7:5; `0:3` and `3:0` refused as "number:number", `abc` and `3:` as "a positive number"; in the panel nothing sent, the field in its error state | Exact | CPU; the panel in kittest |
| X13 | The flip's button | Its state the frame's way up, turning with each press; disabled in Freehand, and at −1:−1 with Freehand remembered; X runs it | Exact | CPU; the panel in kittest |
| X14 | A DNG's user crop | Off, crop not planned, the photo whole; the defaults made explicit bind the operation's own; turned on by its first write, the margins the user crop's, in Freehand unwritten, at 3:2 fitted as `_commit_box` fits them; the tool's reset brings them back and turns it off | Exact | CPU |
| X15 | Orientation's turns | After each of the four, at 3:2, 16:9, Freehand and −1:−1 on a landscape and a portrait photo, the export's window on the turned input, mapped back, is the window before; the margins `_crop_handle_flip`'s, which the follow writes leave; rotate clockwise then flip horizontally on `crop-freehand`'s frame bind what darktable's GUI stored after the same two buttons, `crop-turned`'s sidecar, within two f32 steps; a DNG's Crop left at its user crop (X14) turns from it; a turn and its inverse give them back exactly; with Crop off or a whole frame nothing is written and Crop stays off; in the app, a turn with Crop on one `Step` of both tools, the frame shown turned at once, with Crop off Orientation's write alone, and Orientation's reset no margin | The window's truncation to whole pixels and an exact aspect's alignment; darktable's stored margins two f32 steps; else exact | CPU; the app in kittest |

### Results

Measured on the Apple M4 (Metal) by `crates/tools/tests/crop.rs`, the tool's source and the app's tests; the rows on the small raw run on CI's software GPUs too.

| Row | Result |
| --- | --- |
| X0, X1, X2, X3 | Hold, exactly, on the small raw |
| X4 | Holds for `crop-3-2`, `crop-freehand` and `crop-square-0094`; `crop-square-0094`'s right edge one f32 step from the sidecar's, which no f32 margin reaches |
| X6 | Holds; `crop-3-2-whole` against darktable-cli: mean 0, max 0, 3906 × 2602, 3.7 ms a render (min 3.0) |
| X7 to X14 | Hold |
| X15 | Holds; the windows mapped back within the alignment, 2 400 × 3 597 after a quarter turn of 3 600 × 2 400 at 3:2. After darktable's two buttons on `crop-freehand`, the margins its GUI stored three exact and Left two f32 steps off, its f32 `1 − (1 − x)`; `crop-turned` against darktable-cli: mean 0, max 0, 1181 × 1813 of the turned 2602 × 3908 |

The golden cases of the port, through the operation: `crop-freehand` 0.8 to 1.7 ms a render, `crop-3-2` 3.0 ms, each mean 0 and max 0, on two runs; `crop-turned` 0.8 ms (min 0.4), mean 0 and max 0.

### In the panel

- **No tabs:** Aspect ratio, its end the frame's way up and the Crop button; Size; Show guides; Margins, closed at first.
- **While closed** the section shows its title; its options hold Reset, Copy Settings and Paste Settings, then the layout's items. darktable has no presets for crop.
- **Actions** (decision 98): `tool-crop-flip` on X, Apertrust's own default; the margins' `tool-crop-control-left`, `-right`, `-top` and `-bottom` come with decision 98's actions of every control (planned).

### Gaps

None.

### Deliberate differences

- **Aspect ratio,** the list's label, where darktable's is "aspect": the term photographers know. Its options read alike, the ratio first, the longer term first, then a name where one helps, "3:2, 35mm", with no ratio as a decimal after them, where darktable mixes ratios, print sizes and names, each with its decimal: Square, Freehand and Original image keep their names, and a typed ratio's Custom words are its terms alone, "173:10". darktable's 21:9 is 2.37:1 by its terms, so it reads "2.37:1, ultrawide". The frame on the photo names its aspect the same way, where darktable always shows the frame's own ratio to two places, in brackets with spaces round the colon, "(1.50 : 1)".
- **The last aspect starts at the original image,** and the header's reset sets it back to it, where darktable's starts at Freehand and its reset sets that: a new crop keeps the photo's own shape.
- **Size,** typed: darktable's crop has no size control.
- **A refused typed ratio** keeps the aspect, where darktable sets Freehand.
- **darktable's extra aspects,** which its darktablerc's `plugins/darkroom/clipping/extra_aspect_ratios` entries add to the list (`gui_init`, `crop.c:1303-1348`), are left out: the list is darktable's built-in aspects, and any other is typed.
- **A typed ratio's terms:** a negative term is refused with the zero's message, where darktable takes it. Terms past 2^24 (16,777,216) once reduced are refused, where darktable takes any `int`. That is the operation's range and every whole number an f32 holds exactly.
- **The flip** is a button at the Aspect row's end, its icon the frame's way up, where darktable's is the quad, with no default key; X is Apertrust's.
- **A frame at an aspect dragged to its least** grows at the aspect until no side is under 1 % of the photo's side along it once aligned. darktable's `_aspect_apply` and `_commit_box`'s alignment leave that side under 1 %. Here the margins' ranges keep 1 % between opposite edges, which would otherwise raise that side alone and lose the aspect.
- **Orientation's turns while Crop is off** leave the margins it keeps, a DNG's user crop among them, where darktable moves them and keeps the module off: in Apertrust a write turns a switched tool on (decision 32).
- **The frame on the photo** is a photo mode chosen by its cursor or button, where darktable shows it while the module has focus; Enter and a double-click inside it leave it, where darktable's double-click does nothing; Esc gives a drag up; the arrows move the focused frame.

### Design choices

- **Control ids:** the labels' English words in snake_case (decision 136), bound to the operation's parameters, darktable's names (`left` is `cx`, `right` `cw`, `top` `cy`, `bottom` `ch`, `aspect_first_term` `ratio_d` and `aspect_second_term` `ratio_n`), the margins stored as shown. The Aspect options' ids are their ratios, `ratio_16_9`, `ratio_sqrt2_1` and the rest.
- **Follow writes** (rule 13): a margin moved holds the frame at the aspect from that edge, `_aspect_apply` with its grab then `_commit_box`.
  - The moved margin itself is written back where the aspect moves it, as darktable's `_update_sliders_and_limit` does (`Rewrite::Any`, decision 126). Left set to 5 % at Square on a 6000 × 4000 photo goes back near 16.7 %, the frame 4000 × 4000.
  - The terms come from the horizontal grab. Nothing is written in Freehand.
  - They run in crop's input's pixels, in f64 where darktable computes in `double`.
- **The flip and Size at an aspect write every margin** they work out, in one `SetControls`, so the session's follow writes leave them as written; Size in Freehand writes the typed side's two margins alone, and while the tool is off the other side's kept margins too, back to its defaults', a DNG's default user crop or else the whole photo.
- **Row ids:** X, the next free letter.
- **In `TOOLS`:** last; the workspaces place it.
