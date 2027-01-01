# Orientation

## In short

Orientation is the tool `orientation`, version 1. It is darktable's orientation in the first pass (decision 2). The person uses it to turn the photo a quarter turn at a time, or to mirror it, for example when a photo shows on its side. It works on the background only and has no Auto. Its page is darktable's but for the guides widget it leaves out: no tabs, sections or sliders, just the Transform row with darktable's four buttons (decision 29).

### The control and its buttons

| Control id | Label | Choices | Default | Parameter owned |
| --- | --- | --- | --- | --- |
| `transform` | Transform | darktable's nine orientations, shown only as the photo itself | Autodetect, on every photo | `orientation` |

- **The options** are `autodetect`, `no_rotation`, `flip_vertically`, `flip_horizontally`, `rotate_180`, `transpose`, `rotate_minus_90`, `rotate_90` and `transverse`, one to each of the operation's choices in order. The panel shows no list.
- **Autodetect** is darktable's default: the photo's own orientation from its EXIF data. An untouched photo shows the right way up and the tool sets nothing.
- **The four buttons** sit on the label's line, each an action (`ProcessingTool::action`) that writes the orientation from the one shown, auto read as the photo's own. Each is one `SetControls`, one change and one history step.

| Button id | Writes |
| --- | --- |
| `rotate_90_anticlockwise` | the columns shown flipped, then the axes swapped |
| `rotate_90_clockwise` | the rows shown flipped, then the axes swapped |
| `flip_horizontally` | the columns shown flipped |
| `flip_vertically` | the rows shown flipped |

- **Crop's frame moves with the photo.** Each button carries Crop's writes after its own, in the same change, so one Undo takes both back. Orientation knows nothing of Crop's controls: Crop lists the four buttons in `ProcessingDefinition::follows_actions` and gives its margins through `ProcessingTool::after_action`. A reset of the orientation and a script's write of it move no margin.
- **No guides widget.** darktable's Show guides row is left out, since the Toolbar's Guides is Apertrust's one guides overlay ([Deliberate differences](#deliberate-differences)).
- **Main controls:** Transform with its turns and flips. The tool is shown whole ([Main controls](#main-controls)).
- **The tab** is Geometry in both built-in workspaces, after Crop and before Lens Correction (decisions 38 and 96).

### Rules a change keeps

- **Every photo runs `flip`,** so the tool adds no operation and has no first step. At Autodetect `bind` returns nothing, and instances, keys and frames are those of no edit (row F0 of the [invariants](#invariants)). A photo the right way up has no orientation in its plan at all.
- **One owner per parameter.** The tool owns `orientation`. `--param flip.orientation=…` is refused.
- **The binding writes the orientation once it is off auto.** Autodetect writes nothing, and every other option writes `flip.orientation` as the operation's choice of the same index (row F3).
- **Off is a no-op** (decision 115): the tool is on by default, so its table has off rows. Off, the photo shows unturned whatever option the tool keeps, and the view follows it. See [Off (decision 115)](#off-decision-115).
- **Background only:** the tool is never offered on a layer, as it turns the whole image (row F4).
- **The Viewer's zoom keeps its centre on the same part of the photo** through each turn and flip, their undo and the tool turned off or on.
- **Ids follow the labels** (decision 136). The option ids differ from the operation's `auto`, `none`, `rotate_cw_90` and `rotate_ccw_90`, which are `autodetect`, `no_rotation`, `rotate_minus_90` and `rotate_90` here ([Design choices](#design-choices)).
- **Row ids are F,** for flip.

### Commands

- The buttons send `SetControls { tool: "orientation", values: [("transform", …)] }`.
- A script sends the same, or `SetControl`. `apertrust-cli edit --set orientation.transform=rotate_minus_90` does too. Neither moves Crop's frame.

### Built and planned

- **Built:** the tool, its nine options, its four buttons with Crop's frame following, its binding, its invariant rows and its panel. It is in the photo's right-click menu as Orientation ▸, after Background ▸.
- **Built:** its four buttons as cursors of the Geometry group (decision 161, [cursors.md](../cursors.md#the-groups)), orders 400 to 700 in the buttons' order, after Straighten, each with its button's icon and no key. Chosen, a turn's cursor stays chosen, the pointer over the photo is its icon, drawn as the whole pointer, and each click on the photo runs its action as the button does, Crop's frame following; a drag turns nothing. Where the action cannot run, it is disabled with its reason. The buttons in the Tools panel stay as they are.
- **Planned:** the header's "auto" label, once Apertrust's section header has a label. darktable's presets are left out: Reset and at most two presses of the buttons give each ([Gaps](#gaps), [Controls](#controls)).

### Where the code and tests are

- `crates/tools/src/processing/orientation.rs`: the definition, the binding and the buttons' actions.
- `crates/tools/tests/orientation.rs` and the tool's source: the invariant rows.
- `crates/tools/tests/on_by_default`: the off rows, called from the test file.
- The operation: `crates/op/flip`, specified in [../ports/flip.md](../ports/flip.md).
- Crop's side of the buttons: [crop.md](crop.md#orientations-turns).
- The turns' cursors: `crates/app/src/tests/turn_cursors.rs`, through the app's frame.

### Checking a change

- `cargo test -p apertrust-tools --test orientation` runs the rows. They run on CI's software GPUs too. The panel is tested in kittest.
- Row F5 holds the operation to the seven `flip-*` golden cases, each 0 ΔE2000. `cargo run --release -p apertrust-golden -- run flip-ccw` runs one case.
- The off row against darktable is `apertrust-golden pipeline --off orientation` on the Fujifilm X100VI's `DSCF0074.RAF`, which its EXIF turns.

## Details

### Status

Tool `orientation`, version 1. It works on the background only and has no Auto.

Its header's tooltip says what it does (`tool-orientation-description`, [gui.md](../gui.md#the-headers-tooltip)): "Turns the photo a quarter turn at a time, or mirrors it." It adds when to reach for it (`tool-orientation-when`): "When a photo shows on its side."

It is darktable's orientation in the first pass (decision 2), its page as darktable draws it but for the guides widget it leaves out ([Deliberate differences](#deliberate-differences)). It has no tabs, sections or sliders. It has its transform label, a reset label of the stored orientation, with darktable's four buttons on the same line: rotate 90° anticlockwise, rotate 90° clockwise, flip horizontally and flip vertically (`gui_init`, `flip.c:596`).

Its tab is Geometry in both built-in workspaces, after Crop and before Lens Correction, in the one order they share (decisions 38 and 96).

It drives one operation, `flip` (camera RGB 16, [../ports/flip.md](../ports/flip.md)), which every photo runs, so it adds no operation. It owns its one parameter, darktable's stored orientation. Its default is darktable's, auto: the photo's own orientation from its EXIF data, so an untouched photo shows the right way up and the tool sets nothing. A photo the right way up has no orientation in its plan at all (the port's Setup on the CPU).

**Status:** built, in `crates/tools/src/processing/orientation.rs`. The app draws it from its definition (`docs/gui.md`, Tool panels from definitions) in the Geometry tab of both built-in workspaces (decision 38).

- Its rows are tests in `crates/tools/tests/orientation.rs` and the tool's source; [Results](#results) gives what they measured.
- Every row is exact, so none has a proposed tolerance.
- Measures and test images are in [README.md](README.md).

### Controls

| Control | Parameter | Shown as | Default | Ported |
| --- | --- | --- | --- | --- |
| Transform (`transform`) | `orientation` | a line row starting with the control (`Row::Line`, `LineStart::Control`): the label, a double-click resetting it, and darktable's four buttons, icon `Action` end items | Autodetect, darktable's `reload_defaults`, on every photo | every value |

**The stored orientation** is darktable's `dt_image_orientation_t` from -1 (`src/common/image.h`), its options, one to each of the operation's choices in order: `autodetect`, `no_rotation`, `flip_vertically`, `flip_horizontally`, `rotate_180`, `transpose`, `rotate_minus_90`, `rotate_90` and `transverse`, by darktable's `$DESCRIPTION`s. The binding writes it once off auto. darktable shows it only as the photo itself; so does the panel, with no list.

**darktable's buttons**, inline after the label, each an action (`ProcessingTool::action`) that writes the orientation from the one shown, auto read as the photo's own, as darktable's do, a `SetControls` of the orientation, one change and one history step:

| Button | Icon | darktable | Writes |
| --- | --- | --- | --- |
| Rotate 90° anticlockwise (`rotate_90_anticlockwise`) | darktable's circular arrow, anticlockwise | `do_rotate(self, 0)`, `[` | the columns shown flipped (FLIP_Y where the axes swap, else FLIP_X), then the axes swapped |
| Rotate 90° clockwise (`rotate_90_clockwise`) | its mirror image | `do_rotate(self, 1)`, `]` | the rows shown flipped, then the axes swapped |
| Flip horizontally (`flip_horizontally`) | two triangles pointing away from a vertical axis, Lucide's `carets-from-axis-vertical` | `_flip_h` | the columns shown flipped |
| Flip vertically (`flip_vertically`) | the same from a horizontal axis, Lucide's `carets-from-axis-horizontal` | `_flip_v` | the rows shown flipped |

Each screen-reader name is the button's full name, darktable's `rotate 90 degrees CCW` and `CW` and its flips in British English; its tooltip says what the turn or mirror does to the photo.

**Crop's frame moves with the photo.** darktable's `_crop_callback` (`flip.c:511-523`) has crop's `_crop_handle_flip` move its margins. Each button here does the same: it carries Crop's writes after its own in the same change, wherever it runs, its key and the photo's Orientation ▸ included. Crop lists the four in `ProcessingDefinition::follows_actions` and gives its margins through `ProcessingTool::after_action` (decision 27; [crop.md](crop.md#orientations-turns)), so the frame keeps the same part of the photo. The change is a step of each tool in one batch, Orientation's first, which one Undo takes back, as darktable adds the flip's history item and then crop's. Orientation knows nothing of Crop's controls. A reset of the orientation and a script's write of it move no margin, as in darktable.

**The Viewer's zoom** keeps its centre on the same part of the photo through each turn and flip, their undo and the tool turned off or on, by its rocker or the History tab's rocker. Its mode is worked out again for the new shape ([gui.md](../gui.md#when-the-room-or-the-photo-changes)). `shown_bits` gives the app the orientation the frame shows, auto the photo's own.

**Commands.**

- The buttons send `SetControls { tool: "orientation", values: [("transform", …)] }`, the value their action computes, with Crop on and its frame moved a `Step` of it and Crop's `SetControls`; a script sends the same, or `SetControl`, and `apertrust-cli edit --set orientation.transform=rotate_minus_90` does too, neither moving Crop's frame.
- `--param flip.orientation=…` is refused, since the tool owns it.

**Presets:** none of darktable's are built in. darktable's are these (`init_presets`), each one stored orientation:

- auto, its auto-applied preset, the tool's default;
- no rotation;
- flip horizontally;
- flip vertically;
- rotate by -90 degrees;
- rotate by 90 degrees;
- rotate by 180 degrees.

Auto is Reset. Every other is two presses of the buttons at most, which also move Crop's frame with the photo where a preset would not. So they add nothing a person needs (`docs/ports/flip.md`, Tool binding notes). The header's presets hold the person's own. darktable's header shows "auto" after the module's name while the auto preset's orientation applies; Apertrust's section header shows no such label yet.

The words are darktable's label and button names in British English, capitalised as the other tools' are; Ukrainian and Polish from darktable's `uk.po` and `pl.po` at the tag. The promises are Apertrust's own, in a photographer's words and close to darktable's module description, "flip or rotate image by step of 90 degrees", and never naming it (decision 172): the row's "Turns the photo in quarter turns or mirrors it. Autodetect follows the way the camera was held.", and the buttons' "Turns the photo a quarter turn clockwise. Use it when the photo shows on its side.", drafts.

### Main controls

Transform with its turns and flips (decision 152; [README](README.md#the-rules), rule 16). Its page holds that one row, so the tool is shown whole.

### Invariants

The rows every first-pass table has (decision 22; [README.md](README.md), Rows every table has), but the first step, since every photo runs `flip`, and order, since the tool has one control; then auto on a turned raw, the binding, layers, darktable's match and the buttons.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| F0 | Transform at its default | Autodetect, written or kept | `bind`; the plan's instances and cache keys; the frame | `bind` returns nothing; instances, keys and frames as with no edit | Exact | The small Bayer raw and the sweep through the export and the viewport |
| F1 | Transform, moved and reset | Each of the seven turns, then reset by `ResetControl` and by `ResetTool`; No rotation | The frame | In the export, the untouched frame with darktable's buffer flip; in the viewport, not the untouched frame; once reset, the frame and its keys are no edit's; No rotation renders as the photo the right way up | Exact | The small Bayer raw and the sweep through the export and the viewport |
| F2 | Autodetect on a turned raw | The raw's EXIF orientation each of the seven turns | `bind`; the frame | `bind` returns nothing; the frame is the same raw the right way up with that orientation chosen | Exact | The small Bayer raw, through the export |
| F3 | The binding | Each of the nine options | `bind`'s settings | Autodetect writes nothing; every other option writes `flip.orientation` as the operation's choice of the same index, and nothing else | Exact | CPU, a colour raw's context and an image that is not a raw |
| F4 | On a layer | | The definition | Background only: never offered on a layer, as it turns the whole image | Exact | CPU |
| F5 | The darktable match | None | The definition's list; the operation's render | darktable's orientations in its enum's order; each orientation renders darktable's output bit for bit, the seven `flip-*` golden cases | Exact | CPU; mire1.cr2 |
| F6 | The buttons | Each of the four on each of the eight orientations, shown as itself and as auto on a photo whose EXIF gives it | `action`'s writes; the panel's change | darktable's `do_rotate`, `_flip_h` and `_flip_v` restated, one write of the orientation; four quarter turns or two mirrors come back; in the panel each button drawn and named, a click its action, a double-click on the label the orientation's reset | Exact | CPU; the panel in kittest |

F5's render is the port's: its golden cases are darktable-cli's renders of tests 0005 to 0007 and of test 0005 edited to the four other turns, each 0 ΔE2000. The whole-pipeline exit test runs auto on both sides, so the X100VI's raw, which its EXIF turns, is compared upright.

#### Off (decision 115)

A tool on by default, so its table has the off rows ([README.md](README.md#rows-every-table-has)), tests of `crates/tools/tests/on_by_default` called from its test file, and the golden harness's whole-pipeline case.

Off, the photo shows unturned whatever option the tool keeps, and the view follows it as through any turn: the session's `Open::orientation` and the app's `zoom::shown` read the tool's on state (`an_undo_a_redo_and_the_eye_turn_the_view`, `orientation_turned_off_shows_the_photo_unturned`).

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| Off | The tool turned off | At its defaults; holding every value it can move | The plan's instances and cache keys; the frame | As the default pipeline without its operations | Exact | The small raw through the export and the viewport; every corpus raw (instances and keys) |
| Off and on again | The tool turned off, then on | Holding every value it can move | Frame | As before it was turned off | Exact | The small raw through the export and the viewport |
| Reset when off | The tool's reset while it is off | Holding values | Frame | As no edit, the tool on | Exact | The small raw through the export and the viewport |
| darktable's match off | The tool turned off | At its defaults | Frame, ΔE2000 against darktable-cli with `flip` disabled in its history | The whole pipeline's bound (decision 62) | Mean ≤ 0.01; ≤ 0.01% over 2.3 | Fujifilm X100VI, `DSCF0074.RAF`, turned 270° (`apertrust-golden pipeline --off orientation`) |

Results:

- Off, Off and on again and Reset when off hold exactly on the small raw through the export and the viewport (`off_renders_as_the_default_pipeline_without_its_operations`).
- Their corpus run, `off_on_the_corpus`, waits for the corpus helper to skip the samples rawler cannot decode.
- darktable's match off holds: mean 0.001, max 13.68, 0.0004% over 2.3. Turning the tool off moves Apertrust's own render by not turned, 7728×5152 ([testing.md](../testing.md#tools-on-by-default-turned-off)).

### Results

Measured on the Apple M4 (Metal) by `crates/tools/tests/orientation.rs` and the tool's source; the rows run on CI's software GPUs too.

| Row | Result |
| --- | --- |
| F0 | Holds, exactly, through the export and the viewport |
| F1 | Holds, exactly, for all seven turns |
| F2 | Holds, exactly, for all seven turns |
| F3 | Holds for all nine options on both contexts |
| F4 | Holds |
| F5 | Holds: the options are darktable's nine in its order; every golden case 0 ΔE2000, mean and max |
| F6 | Holds for all four buttons on all eight orientations, as themselves and as auto; in the panel, the four buttons named and enabled, Rotate 90° clockwise reporting its action, which on auto writes rotate −90° (darktable's 5), and a double-click on Transform its reset |

### In the panel

- **No tabs:** the Transform row, its label and darktable's four buttons inline, and nothing else.
- **While closed** the section shows its title and buttons; its presets button opens its presets ([gui.md](../gui.md#a-tools-presets)), and its options hold Reset, Copy Settings and Paste Settings, then the layout's items.
- **In the photo's right-click menu** (decision 91; [gui.md](../gui.md#context-menus)): Orientation ▸, after Background ▸ (`VIEW`, 200), holding its four buttons in their order, each the registry's `tool-orientation-<button>` with its full name, as Rotate 90° clockwise is `tool-orientation-rotate_90_clockwise`. It is hidden while the photo takes no edits, and shown disabled while the photo waits to go live.

### Gaps

1. **The header's "auto" label** waits for a label in Apertrust's section header. darktable's presets are left out ([Controls](#controls), Presets).

### Deliberate differences

**No guides widget.** darktable's page ends with its guides widget, a per-module Show guides toggle with the global guide settings button (`IOP_FLAGS_GUIDES_WIDGET`, `dt_guides_init_module_widget`); the tool leaves it out, since the Toolbar's Guides is Apertrust's one guides overlay.

### Design choices

- **Control id:** `transform`, its label's id (decision 136), over the operation's parameter `orientation`, darktable's params field. The option ids follow the labels too: the operation's `auto`, `none`, `rotate_cw_90` and `rotate_ccw_90` are `autodetect`, `no_rotation`, `rotate_minus_90` and `rotate_90` here, the options bound to the choices by index.
- **The default:** auto, darktable's, rather than the photo's orientation itself: the edit holds nothing until the user turns the photo, and the photo's own orientation stays the camera's.
- **The buttons:** a line row starting with the control, its four buttons icon `Action` end items (decision 107), and `ProcessingTool::action`. That is the generic piece another tool's buttons reuse: a pure function of the values shown and the photo. Its writes are sent as `SetControls`, so there is no new command and no stored state.
- **Rows:** F0 to F6; no first step, since every photo runs `flip`, and no order row, since there is one control.
- **Row ids:** F, for flip.
- **In `TOOLS`:** after Rotate and Perspective, which follows White Balance, before Exposure.
