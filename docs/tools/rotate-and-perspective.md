# Rotate and Perspective

## In short

### What the tool is

Rotate and Perspective is the tool `rotate_and_perspective`, version 1. It is darktable's rotate and perspective in the first pass (decision 2), working on the background only ([Status](#status)). The person uses it to level a tilted photo and straighten lines that converge. Its header's tooltip says: "Levels a tilted photo and straightens lines that converge. Reach for it when a horizon slopes or buildings lean back."

- **Its page** has no tabs, in an order of its own, a deliberate departure from darktable's `gui_init`: the structure a person draws first, the sliders it sets after.
- **Its tab** is Geometry in both built-in workspaces, first, before Crop, Orientation and Lens Correction (decisions 38 and 96).
- **The operation** is `ashift` (camera RGB 15, [../ports/ashift.md](../ports/ashift.md)). An unedited photo does not run it. It is planned while the tool is on and not at its identity.
- **Switched** (decision 32): the tool is off on a new photo, as darktable's is, and renders nothing. Any write of a control turns it on, whatever the value, with darktable's defaults for the other controls. `Enable` turns it off and keeps its values. Its reset turns it off and clears them. Resetting one control leaves it on.

### The controls

The page holds these controls in this order. The full table, with soft ranges, steps, digits and when each shows, is in [Controls](#controls).

| Control id | Label | Range | Default | Parameter owned |
| --- | --- | --- | --- | --- |
| `rotation` | Rotation, with Freehand rotation at its end | −180° to 180°, soft −10° to 10°, shown times −1 | 0° | `rotation` |
| `automatic_cropping` | Automatic cropping: Off, Largest area, Original format | three options | Largest area | none: the tool's alone |
| `lens_shift_vertical` | Lens shift (vertical) | −2 to 2, soft −1 to 1 | 0 | `lensshift_v` |
| `lens_shift_horizontal` | Lens shift (horizontal) | −2 to 2, soft −1 to 1 | 0 | `lensshift_h` |
| `shear` | Shear | −0.5 to 0.5, soft −0.2 to 0.2 | 0 | `shear` |
| `lens_model` | Lens model: Generic, Specific | two options | Generic | `mode` |
| `focal_length` | Focal length, Specific only | 1 to 2000 mm | the photo's, else 28 mm | `f_length` |
| `crop_factor` | Crop factor, Specific only | 0.5 to 10 | the photo's, else 1 | `crop_factor` |
| `aspect_adjust` | Aspect adjust, Specific only | 0.5 to 2 | 1 | `aspect` |

- **Manual perspective** is a collapsible group, closed at first, holding the rows from Lens shift (vertical) on.
- **Structure** is a line row, Vertical, Horizontal and Rectangle with Auto, drawn disabled in 0.1 with the tooltip "Coming in a later version."
- **Controls with no row:** the margins `left_edge`, `right_edge`, `top_edge` and `bottom_edge`, written only by the follow writes and the crop drag, and `orthocorr`, Lens dependence, fixed at 100 ([Controls](#controls)).
- **Main controls:** none. The tool is always shown whole ([Main controls](#main-controls)).
- **Presets:** none. darktable's module has no `init_presets`.
- **From a script:** `SetControl { tool: "rotate_and_perspective", control: "rotation", value: -1.14, done: true }` and `apertrust-cli edit --set rotate_and_perspective.rotation=-1.14` both set darktable's 1.14.

### Rules a change keeps

- **Off is a no-op** (J0). On at its defaults the homography is the identity and the automatic crop starts at its optimum, the whole image, so the tool on and untouched renders as no edit (J1).
- **The tool owns every parameter of `ashift` but `orthocorr`,** which is fixed at 100. `--param` and `Command::Set` refuse it (`EditError::Optional`, J13).
- **Background only** (J5): never offered on a layer, as it changes the image's geometry.
- **Every change of a control refits the crop margins** through `ProcessingTool::follow`, in the same change, on the CPU by `apertrust_color::perspective` (decision 125), never from pixels ([Follow writes](#follow-writes)). The margins are a function of the controls and the photo's size alone, bit for bit (J7). A failed fit gives full margins, Automatic cropping Off and one notice, "Automatic cropping failed."
- **The margins are stored in the edit,** so the edit stores what the export crops, as darktable's history does.
- **The lens shifts' labels swap** by darktable's `isflipped` test, reproduced, while the photo is turned a quarter after the tool (J10). Their ids stay `lens_shift_vertical` and `lens_shift_horizontal`.
- **Focal length, Crop factor and Aspect adjust** show only for the Specific model (J9).
- **While Freehand rotation is on, the Viewer shows the photo uncropped,** the operation's margins full in the viewport alone. An export, a thumbnail and a still always crop, and the edit's margins are untouched (J8, [The uncropped view](#the-uncropped-view)).
- **A level grid shows over the photo** while Rotation is dragged and for as long as Freehand rotation is on ([gui.md](../gui.md#the-level-grid)).
- **The marks** on the photo share one language, and no hue tells line kinds apart ([On the photo](#on-the-photo)).
- **Control ids** are the labels' English words in snake_case (decision 136), bound to darktable's parameter names ([Design choices](#design-choices)).

### The Freehand rotation cursor

Freehand rotation is a `Mode` at the end of the Rotation row and a cursor of the Geometry group, two doors to its Adjust photo mode (decisions 104, 107 and 124). Its three gestures are in [Freehand rotation](#freehand-rotation):

- **A drag inside the crop area** moves it, in Original format alone.
- **A drag elsewhere** rotates the photo about its centre by the angle the pointer sweeps. The pointer there is the cursor's own icon, drawn as the whole pointer with its hotspot at the icon's centre, since the drag turns the photo about its centre and not about the pointer's tip.
- **A right-drag** along a line that should be level or upright sets Rotation, as darktable's does. A drag under 25 points changes nothing.

Each gesture is one change, its release one history step. A rotation merges with the change before it as Rotation's slider does, and a drag of the crop area, writing four margins, never merges. Esc with no drag under way, a second press of the button, another cursor or a picker ends it.

### Built and planned

- **Built:**
  - The tool, its page, its controls and the automatic crop's follow writes (#522), in `apertrust-tools`.
  - Its warp interpolator setting (decision 123, #525).
  - Freehand rotation's Adjust photo mode with its uncropped view (#523, decision 124), and its gestures and marks (#524).
  - In the app, its drags and right press sent, its marks drawn and named to screen readers, its tooltip and the rotation said (#524).
  - Straighten's cursor in the Geometry group after Freehand rotation's, drawn disabled, saying it comes in a later version (`ToolCursor::unported`).
- **To come:**
  - The angle beside the pointer while dragging, the echo and the viewer bar's words.
  - Structure's cursors, Auto and Loupe, in the 0.2 follow-up (#526).
  - Straighten, the automatic straightening, after 0.1: its photo mode, and its button at Rotation's end after Freehand rotation's.
  - Crop's straighten line writing this tool's Rotation, with crop's port, Phase 3 ([Gaps](#gaps)).
- **Open:** the [Open questions](#open-questions) end this page, and the port's are in [../ports/ashift.md](../ports/ashift.md#open-questions).

### Where the code and tests are

- `crates/tools/src/processing/rotate_and_perspective.rs`: the tool, its controls and rows. `rotate_and_perspective/freehand_rotation.rs` holds Freehand rotation's gestures and marks.
- `crates/tools/tests/rotate_and_perspective.rs` and `crates/tools/src/processing/rotate_and_perspective/tests.rs`: the rows J0 to J3, J6, J7, J9 and J13.
- `crates/tools/src/processing/rotate_and_perspective/freehand_rotation/tests.rs`, `crates/engine/src/session/tests/photo_gestures.rs` and `crates/app/src/tests/freehand_rotation_gestures.rs`: row J11, with its 25-point threshold in the app's. `crates/engine/src/session/tests/values.rs` holds part of J10.
- `crates/op/ashift`: the operation. `apertrust_color::perspective` (`crates/color/src/perspective.rs`) does the crop fit.

### Checking a change

- `cargo test -p apertrust-tools --test rotate_and_perspective` runs the binding rows, and `cargo test -p apertrust-tools rotate_and_perspective` the tests in the tool's source.
- **The golden cases** `ashift`, `ashift-bilinear`, `ashift-lanczos2`, `ashift-lanczos3`, `ashift-crop`, `ashift-specific`, `ashift-rotate` and `ashift-xtrans` check the operation against darktable-cli, as `cargo run --release -p apertrust-golden -- run ashift` does for one ([../ports/ashift.md](../ports/ashift.md#test-plan)). Row J4 holds the tool's parameters to them.
- **A slider's range, step or digits** is held to darktable's by a test in the tool's source, through `testing::slider_differences` ([Sliders against darktable](#sliders-against-darktable)).
- **New words** go into the English source, then Ukrainian and Polish, in the same change ([Words](#words)).

## Details

### Status

Tool `rotate_and_perspective`, version 1. It works on the background only and is switched (decision 32).

Its header's tooltip says what it does (`tool-rotate_and_perspective-description`, [gui.md](../gui.md#the-headers-tooltip)): "Straightens converging lines and levels the horizon." It adds when to reach for it (`tool-rotate_and_perspective-when`): "When buildings lean back, or a horizon slopes." An Apertrust draft; darktable's module description is "rotate or distort perspective", "corrective or creative".

It is darktable's rotate and perspective in the first pass (decision 2), one page with no tabs in its own order, a deliberate departure from `gui_init`'s: the structure a person draws first, the sliders it sets after. Its tab is Geometry in both built-in workspaces, first, before Crop, Orientation and Lens Correction, in the one order they share (decisions 38 and 96). Find Tool matches darktable's aliases too, "rotation|keystone|distortion|crop|reframe" (`ashift.c:116-119`).

It drives one operation, `ashift` (camera RGB 15, [../ports/ashift.md](../ports/ashift.md)), which an unedited photo does not run; it is planned while the tool is on and not at its identity. The tool owns every parameter of it but `orthocorr`, Lens dependence, which darktable never shows (`gtk_widget_set_no_show_all`), fixed at 100 (rule 12).

**Status:** built:

- The tool, its page, its controls and the automatic crop's follow writes (#522), in `apertrust-tools`.
- Its warp interpolator setting (decision 123, #525).
- Freehand rotation's Adjust photo mode with its uncropped view (#523, decision 124), turned on and off by its button at Rotation's end and its cursor in the well's Geometry group.
- Its gestures and marks, the crop area and the line, in the tool (`freehand_rotation.rs`, #524).
- In the app, its drags and right press sent, its marks drawn and named to screen readers, its tooltip and the rotation said (#524).
- The Structure line, drawn disabled, saying it comes in a later version.
- Straighten's cursor, the Geometry group's second, drawn disabled the same way.

To come: the angle beside the pointer while dragging, the echo and the viewer bar's words; Structure's cursors, Auto and Loupe in the 0.2 follow-up (#526); Straighten, the automatic straightening, after 0.1.

- Its rows are tests in `crates/tools/tests/rotate_and_perspective.rs` and beside the tool's source, `crates/tools/src/processing/rotate_and_perspective/tests.rs`:
  - J0 to J3, J6, J7, J9 and J13 are built there.
  - J10 is the session's (`crates/engine/src/session/tests/values.rs`) and the panel's.
  - J4 is the golden cases' and the operation's.
  - J5 is the definition's.
  - J11 is the tool's (`rotate_and_perspective/freehand_rotation/tests.rs`), the session's (`crates/engine/src/session/tests/photo_gestures.rs`) and the app's, its 25-point threshold among them (`crates/app/src/tests/freehand_rotation_gestures.rs`).
  - J8 and J12 are with their sub-issues and the operation's tests.
- A choice marked proposed is open; the [design choices](#design-choices) are settled.
- Measures and test images are in [README.md](README.md).

**Switched** (decision 32; [README.md](README.md), rule 4). Rotate and Perspective is off on a new photo, as darktable's is, and renders nothing. Any write of a control turns it on, whatever the value. It keeps the values it has and uses darktable's defaults for the others. It stays on until one of two things happens:

- `Enable` turns it off, keeping its values.
- Its reset turns it off and clears them.

Resetting one control leaves it on. On at its defaults the homography is the identity and the automatic crop starts at its optimum, the whole image. So the tool on and untouched is to render as no edit, which [J1](#invariants) holds.

### Controls

One page, in this order (#135's Scope; the wireframe's [Rotate and Perspective board](https://claude.ai/artifact/V4r2xReSqn344AQstUgeiK#page-rotate-perspective)):

| Control | Parameter | Shown as | Range | Soft range | Step | Decimals | Default | When |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Rotation (`rotation`), its end item Freehand rotation, a `Mode` | `rotation` | degrees, times −1 | −180° to 180° | −10° to 10° | 0.1° | 2 | 0° | always |
| Automatic cropping (`automatic_cropping`) | none: the tool's alone | a list: Off, Largest area, Original format | | | | | Largest area | always |
| *Structure*, a line row: Vertical, Horizontal and Rectangle, each a `Mode`, then Auto, a `Compute` | none | icon buttons; Auto a text button, its word (the board's icon beside it planned) | | | | | none chosen | always; drawn disabled until the 0.2 follow-up, each tooltip its words, then "Coming in a later version." |
| *Manual perspective*, a collapsible group, closed at first, holding the rows after it | | | | | | | | always |
| Lens shift (vertical) (`lens_shift_vertical`) | `lensshift_v` | a number | −2 to 2 | −1 to 1 | 0.01 | 3 | 0 | always |
| Lens shift (horizontal) (`lens_shift_horizontal`) | `lensshift_h` | a number | −2 to 2 | −1 to 1 | 0.01 | 3 | 0 | always |
| Shear (`shear`) | `shear` | a number | −0.5 to 0.5 | −0.2 to 0.2 | 0.001 | 3 | 0 | always |
| Lens model (`lens_model`) | `mode` | a list: Generic, Specific | | | | | Generic | always |
| Focal length (`focal_length`) | `f_length` | mm, on darktable's log curve | 1 to 2000 mm | 10 to 1000 mm | 3% of the value | 0 | the photo's, else 28 mm | Specific (`Row::When`) |
| Crop factor (`crop_factor`) | `crop_factor` | a number | 0.5 to 10 | 1 to 2 | 0.01 | 2 | the photo's, else 1 | Specific |
| Aspect adjust (`aspect_adjust`) | `aspect` | a number, on darktable's `log2_curve` | 0.5 to 2 | none | 0.01 | 2 | 1 | Specific |

**Controls with no row:**

- **The margins** `left_edge`, `right_edge`, `top_edge` and `bottom_edge`, fractions of the output's width and height, written only by the follow writes and the crop drag, which `check` accepts for a control the tool's `follow` writes, declared in `ProcessingDefinition::followed` (decision 126).
- **The lines:** darktable's `last_drawn_lines`, `last_drawn_lines_count` and `last_quad_lines` are the structure cursors' lines in the original image's coordinates. They have no control in 0.1 and are stored nowhere. The 0.2 follow-up adds them as controls of this kind, how they are stored still open ([port](../ports/ashift.md#open-questions), 2).
- **Lens dependence** (`orthocorr`), fixed at 100, darktable's default: `--param` and `Command::Set` refuse it, as every parameter of an operation an unedited photo does not run (`EditError::Optional`).

**Not on the page:** darktable's "perspective" section label, its fit row, its count of lines and its show guides row; the Toolbar's Guides action shows the composition guides. **Loupe** (Off, 1.5×, 2× or 4×, 2× by default) is a setting of the app, never in the edit. It comes with the structure cursors in the 0.2 follow-up, its home a row here or the Geometry group's settings still open ([Open questions](#open-questions)).

**The lens model's rows.** Focal length, Crop factor and Aspect adjust show only for the Specific model, as darktable's `specifics` box (`ashift.c:5295`, `5651`). In the Generic model the operation reads none of the three ([port](../ports/ashift.md#parameters)).

**The lens shifts' labels swap** by darktable's test, reproduced: Lens shift (vertical) reads Lens shift (horizontal) and the other way round while `isflipped` holds (`ashift.c:3452-3476`, `5792-5819`).

- **The test** maps the tool's input diagonal, (0, 0) to (W, H), through every later geometry, Orientation's turn and mirror. It holds where the angle α between the diagonal and its image is within 90° ± 45°, `|((α + π) mod π) − π/2| < π/4`.
- **On a 3:2 photo** the quarter turns and both mirrors swap the labels, and transpose, transverse and the half turn do not. Past an aspect of 1 + √2, about 2.414:1, the mirrors no longer swap them and transpose and transverse do.
- **Until a photo's first render,** the photo's orientation decides, as darktable's `reload_defaults` does (5699-5708): only a quarter turn, clockwise or anticlockwise, swaps them.
- **Their ids** stay `lens_shift_vertical` and `lens_shift_horizontal`, the parameters' `lensshift_v` and `lensshift_h`.
- **Built:** the session reports the turn with the tool's state (`ToolState::turned`). It works the turn out from the plan's geometries after `ashift`, from the photo's own quarter turn where they cannot be worked out, and from the app's state before the session's first report (`turned_by_exif`). Each slider declared `Slider::turned` then reads `tool-rotate_and_perspective-control-<control>-label-turned` and `-full-turned`.

**Presets:** none. darktable's module has no `init_presets`.

**Commands.** A script sends `SetControl { tool: "rotate_and_perspective", control: "rotation", value: -1.14, done: true }`, the value as shown, the binding writing darktable's 1.14; `apertrust-cli edit --set rotate_and_perspective.rotation=-1.14` sets the same control, with the follow writes below. The cursors' and Apply's writes are `SetControl`s too, a drag's steps one change and its release one history step, merging with the change before it as any control's change does.

### Follow writes

darktable's `gui_changed` recomputes the margins on every change of a control (`ashift.c:5273-5297`). The tool does it through `ProcessingTool::follow` (rule 13), in the same change, on the CPU by `apertrust_color::perspective` (decision 125). It works from the controls and the operation's input size scaled so its longer side is 1500 pixels, never up, never from pixels ([port](../ports/ashift.md#deliberate-differences)):

- a change of Rotation, a lens shift, Shear, Lens model, Focal length, Crop factor, Aspect adjust or Automatic cropping, and the writes of the Freehand rotation cursor and Apply, run darktable's `do_crop`;
- **Off** gives full margins;
- **Largest area** fits the crop's centre and its aspect, **Original format** its centre alone, the photo's own aspect kept;
- **a failed fit** gives full margins and Automatic cropping Off, as darktable's does. Its follow writes may set that fallback even when the change was to Automatic cropping itself (decision 126). It also gives the notice "Automatic cropping failed.", once, as darktable logs it: the session's `Event::Notice`, said over the photo for a status message's time (decision 118), never text in the panel.

The follow writes' margins are a function of the controls and the photo's size alone, so they come out the same, bit for bit, whatever order and path reached the controls ([J7](#invariants)). The crop drag in Original format (below) moves the margins until the next change of a control, which fits again from the centre, as darktable's does.

### The uncropped view

The tool's controls are on the photo while one of its Adjust photo modes is on (decision 124), in place of darktable's focus: Freehand rotation in 0.1, Vertical, Horizontal and Rectangle with the 0.2 follow-up. While Freehand rotation is on, the Viewer shows the photo uncropped, the operation's margins full in the viewport alone. [The crop area](#on-the-photo) is drawn over it while the tool is on. Off, it has none until the first gesture turns it on. An export, a thumbnail and a still always crop, and the edit's margins are untouched. darktable shows the same while its module has focus (`commit_params`, `ashift.c:5609-5620`).

Freehand rotation is declared `{ id: "freehand_rotation", operation: "ashift", view: Some("uncropped"), level_grid: true }` in `ProcessingDefinition::adjust`. The session gives the view to the viewport's plans while it is on. The app sends `PhotoModeCommand::On` naming it from its button and its cursor, and `Off` as it ends ([session-protocol.md](../session-protocol.md#photo-modes)). Built.

There is no toggle of its own. Esc with no drag under way, a second press of Freehand rotation's button or another cursor chosen, a picker's among them, crops the photo again.

### Sliders against darktable

Audited against darktable's `src/iop/ashift.c` at the reference release, its params (271-290) and `gui_init` (5962-6020), and against its panel ([README.md](README.md), Sliders against darktable). A test in the tool's source holds the definition to this table through `testing::slider_differences`.

| Slider | darktable: range, soft range | Shown as | Digits | darktable's step, the control's | Differs |
| --- | --- | --- | --- | --- | --- |
| Rotation | −180 to 180; −10 to 10 | °, × −1 | 2, from params | 0.1° | No |
| Lens shift (vertical), (horizontal) | −2 to 2; −1 to 1 | × 1 | 3, `gui_init` | 0.01 | No |
| Shear | −0.5 to 0.5; −0.2 to 0.2 | × 1 | 3, from params | 0.001 | No |
| Focal length | 1 to 2000; 10 to 1000 | mm, × 1, darktable's log curve (`dt_bauhaus_slider_set_log_curve`) | 0, `gui_init` | a key moves the value by 3% (`_curve_log10`'s `0.97`), never less than 1 mm | No |
| Crop factor | 0.5 to 10; 1 to 2 | × 1 | 2, from params | 0.01 | No |
| Aspect adjust | 0.5 to 2; none | × 1, darktable's `log2_curve`: the track's position `log2(aspect) / 2 + 0.5` | 2, from params | 0.01 | No |

Lens dependence, never shown, would be 0 to 100 %, 2 digits, step 1.

### Words

darktable's labels and option names from its catalogue, in British English, capitalised as the other tools' are. The tooltips say what a control does in a photographer's words and never name darktable (decision 172): the ones marked Apertrust's are its own, the rest darktable's sentences that already say it plainly, a tooltip's lines joined into sentences with a full stop. Ukrainian and Polish from darktable's `uk.po` and `pl.po` at the tag, and for Apertrust's tooltips translated from its English; the words marked Apertrust's are drafts, awaiting native review like every locale's.

| English | Ukrainian | Polish | Source |
| --- | --- | --- | --- |
| Rotate and Perspective | Обертання та перспектива | Obrót i perspektywa | darktable's name |
| Rotation | Обертання | Obrót | label |
| Turns the photo to level a sloping horizon or make upright lines vertical. | Повертає знімок, щоб вирівняти похилий горизонт чи випрямити вертикальні лінії. | Obraca zdjęcie, by wyprostować pochylony horyzont albo pionowe linie. | Apertrust's tooltip |
| Freehand rotation | Довільне обертання | Obrót swobodny | Apertrust's |
| Drag to turn the photo. Right-drag along a line that should be level or upright to set the angle. In Original format, dragging inside the crop area moves the crop. | Перетягніть, щоб повернути знімок. Перетягніть правою кнопкою вздовж лінії, яка має бути горизонтальною чи вертикальною, щоб задати кут. В оригінальному форматі перетягування всередині області кадрування переміщує її. | Przeciągnij, by obrócić zdjęcie. Przeciągnij prawym przyciskiem wzdłuż linii, która ma być pozioma lub pionowa, by ustawić kąt. W oryginalnym formacie przeciąganie wewnątrz obszaru kadrowania przesuwa go. | Apertrust's (`docs/cursors.md`), Freehand rotation's tooltip |
| Straighten | Вирівняти | Wyprostuj | Apertrust's, the automatic straightening's cursor |
| Straightens the photo automatically. | Автоматично вирівнює фото. | Automatycznie prostuje zdjęcie. | Apertrust's, Straighten's tooltip, after which comes "Coming in a later version" |
| Crop area; Line | Область кадрування; Лінія | Obszar kadrowania; Linia | Apertrust's, the marks' names to screen readers, each with where it lies, "from 25%, 20% to 75%, 80%" |
| Automatic cropping | Автоматичне кадрування | Automatyczne kadrowanie | label |
| Off, Largest area, Original format | Вимкнено, Найбільший розмір, Оригінальний формат | Wyłączony, Największy obszar, Oryginalny format | options |
| Cuts away the empty corners a correction leaves. Largest area keeps as much of the photo as it can; Original format keeps the photo's proportions. | Обрізає порожні кути, які лишає корекція. «Найбільший розмір» зберігає якомога більше знімка; «Оригінальний формат» зберігає його пропорції. | Odcina puste narożniki, które zostawia korekcja. „Największy obszar” zachowuje jak najwięcej zdjęcia; „Oryginalny format” zachowuje jego proporcje. | Apertrust's tooltip |
| Structure | Структура | Struktura | label |
| Vertical, Horizontal, Rectangle | Вертикально, Горизонтально, Прямокутник | W pionie, W poziomie, Prostokąt | darktable's button names |
| Auto | Авто | Auto | darktable's button name |
| Finds the straight lines in the photo for you. Ctrl+click looks harder for edges, Shift+click for fine detail, both together for both. | Сам знаходить прямі лінії на знімку. Ctrl+клік пильніше шукає контури, Shift+клік — дрібні деталі, обидва разом — і те, і те. | Sam znajduje proste linie na zdjęciu. Ctrl+klik szuka dokładniej krawędzi, Shift+klik drobnych szczegółów, oba razem — jednego i drugiego. | Apertrust's tooltip |
| Apply | Застосувати | Zastosuj | Apertrust's |
| Automatically correct for vertical perspective distortion. Ctrl+click to only fit rotation, Shift+click to only fit lens shift. | Автоматично коригувати вертикальні спотворення перспективи. Ctrl+клік — лише обертання, Shift+клік — лише зміщення об'єктива. | Automatycznie popraw pionowe zniekształcenie perspektywy. Kliknięcie z Ctrl, żeby dopasować tylko obrót, kliknięcie z Shift, żeby dopasować tylko przesunięcie obiektywu. | Apply's tooltip on Vertical; Horizontal's and Rectangle's are darktable's other two fits' |
| Manual perspective | Ручна підгонка | Ręczna perspektywa | group |
| Lens shift (vertical), Lens shift (horizontal) | Зміщення об'єктива (вертикально), Зміщення об'єктива (горизонтально) | Przesunięcie obiektywu (w pionie), Przesunięcie obiektywu (w poziomie) | darktable's label as `reload_defaults` sets it, "lens shift (%s)" |
| Straightens parallel lines that converge in one direction, as when the camera was tilted up at a building or angled at a wall. | Випрямляє паралельні лінії, що сходяться в одному напрямку, як-от коли камеру нахилили вгору на будівлю або спрямували на стіну під кутом. | Prostuje równoległe linie zbiegające się w jednym kierunku, np. gdy aparat był skierowany w górę na budynek lub pod kątem na ścianę. | Apertrust's tooltip |
| Straightens parallel lines that converge in one direction, as when the camera was tilted up at a building or angled at a wall. | Випрямляє паралельні лінії, що сходяться в одному напрямку, як-от коли камеру нахилили вгору на будівлю або спрямували на стіну під кутом. | Prostuje równoległe linie zbiegające się w jednym kierunku, np. gdy aparat był skierowany w górę na budynek lub pod kątem na ścianę. | Apertrust's, Lens shift (horizontal)'s tooltip |
| Shear | Корекція по діагоналі | Nachylenie | label |
| Slants the photo sideways along one diagonal. Use it to square up shapes the other sliders leave leaning. | Нахиляє знімок убік уздовж однієї діагоналі. Скористайтеся, щоб випрямити форми, які інші повзунки лишають перекошеними. | Przechyla zdjęcie na bok wzdłuż jednej przekątnej. Użyj, by wyprostować kształty, które inne suwaki zostawiają skośne. | Apertrust's tooltip |
| Lens model | Модель об'єктива | Model obiektywu | label |
| Generic, Specific | Загальна, Уточнена | Ogólny, Specyficzny | options |
| Generic assumes an average lens. Specific uses the focal length and crop factor below for a more exact correction. | «Загальна» припускає типовий об'єктив. «Уточнена» використовує нижче фокусну відстань і кроп-фактор для точнішої корекції. | „Ogólny” zakłada przeciętny obiektyw. „Specyficzny” używa poniższej ogniskowej i mnożnika ogniskowej dla dokładniejszej korekcji. | Apertrust's tooltip |
| Focal length | Фокусна відстань | Ogniskowa | label |
| The focal length the photo was taken at, read from the photo when recorded. Set it by hand if the result looks off. | Фокусна відстань, з якою знято знімок; береться зі знімка, якщо її записано. Задайте вручну, якщо результат виглядає неправильно. | Ogniskowa, przy której zrobiono zdjęcie, odczytana ze zdjęcia, jeśli jest zapisana. Ustaw ją ręcznie, jeśli wynik wygląda źle. | Apertrust's tooltip |
| Crop factor | Кроп-фактор | Mnożnik ogniskowej | label |
| How much smaller your sensor is than full frame (1.5 for APS-C, 2 for Micro Four Thirds). It often has to be set by hand. | У скільки разів ваш сенсор менший за повний кадр (1,5 для APS-C, 2 для Micro Four Thirds). Часто його доводиться задавати вручну. | Ile razy matryca jest mniejsza od pełnej klatki (1,5 dla APS-C, 2 dla Micro Four Thirds). Często trzeba go ustawić ręcznie. | Apertrust's tooltip |
| Aspect adjust | Регулювання співвідношення сторін | Modyfikacja proporcji | label |
| Stretches the photo wider or taller to restore proportions after a strong correction. | Розтягує знімок ширше чи вище, щоб відновити пропорції після сильної корекції. | Rozciąga zdjęcie wszerz lub wzwyż, by przywrócić proporcje po silnej korekcji. | Apertrust's tooltip |
| Automatic cropping failed. | Не вдалося автоматично обрізати. | Automatyczne kadrowanie nieudane. | notice |
| Not enough structure for automatic correction. Minimum { $lines } lines in each relevant direction. | Недостатньо структури для автоматичної корекції. Мінімально необхідна кількість ліній у кожному відповідному напрямку: { $lines }. | Zbyt mało struktury dla automatycznej korekcji. Minimum to { $lines } linii w każdym znaczącym kierunku. | notice, 0.2, `MINIMUM_FITLINES` 2 |
| Automatic correction failed, please correct manually. | Не вдалося виконати автоматичне виправлення. Виправте вручну. | Automatyczna korekcja nieudana, proszę skorygować ręcznie. | notice, 0.2 |
| Could not detect structural data in image. | Не вдалося виявити структурні дані на зображенні. | Nie udało się wykryć danych strukturalnych w obrazie. | notice, 0.2 |
| rotation, keystone, distortion, crop, reframe | the English words, darktable's `uk.po` leaving them untranslated | rotacja, pochylenie, dystorsja, kadrowanie, przesunięcie | darktable's aliases, for Find Tool |
| Rotation adjusted by 1.20° to 3.40° | Обертання скориговано на 1.20° до 3.40° | Obrót doregulowany o 1.20° do 3.40° | the Freehand rotation cursor's echo (decision 118), darktable's toast |

darktable's Ukrainian catalogue also has "Корекція по вертикалі" and "Корекція по горизонталі" for the lens shifts' params descriptions, which darktable's panel never shows: `reload_defaults` and `_event_draw` set the labels from "lens shift (%s)". Polish's "w poziomie i pionie" for darktable's fit both has no row here.

### Main controls

None: the tool is always shown whole, Main controls first or not (decision 152; [README](README.md#the-rules), rule 16).

### Invariants

A switched tool's rows (decision 32; [README.md](README.md), Rows every table has), then the margins, the uncropped view, the lens model's rows, the labels, Freehand rotation, the insane-data case and the fixed parameter.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| J0 | None: the tool off, untouched or with every control kept, or turned off holding values | | The plan's instances and cache keys; the frame | Instances, keys and frames as with no edit | Exact | Ramp, sweep, the small raw through the export and the viewport; every corpus raw |
| J1 | The first step | The tool on at darktable's defaults: a control written at its default, Automatic cropping at Largest area | The plan; the margins; the frame | The homography is the identity and the crop fit keeps full margins within 1e-4, so `ashift` is not planned and the frame is no edit's, a bound in place of the measurement a switched tool's first step takes ([README.md](README.md), Rows every table has), since the crop fit starts at its optimum, the whole image | Exact | The small raw through the export and the viewport |
| J2 | Each control, moved and reset | Rotation −1.14°, and 0°, a write at its default; Lens shift (vertical) 0.087; Lens shift (horizontal) −0.111; Shear 0.06; Specific with Focal length 100 mm and Aspect adjust 1.2; Automatic cropping Off, Largest area and Original format with Rotation 3°; each reset control by control (`ResetControl`) and by the header's reset (`ResetTool`) | The plan; the margins; the frame | Each move off the identity changes the frame; reset control by control, the tool stays on and renders as J1's; the tool's reset turns it off and renders as no edit, `ashift` leaving the plan | Exact | Sweep; the small raw through the viewport; 90D through the viewport and the export |
| J3 | Two controls, in either order | Rotation −2° and Lens shift (vertical) 0.3; Shear 0.1 and Automatic cropping Original format | The margins; the frame | The same, the margins bit for bit, whichever was set first | Exact | CPU, the margins; 90D through the export |
| J4 | Every control, the darktable match | The values of darktable's tests 0018, 0110, 0111 and 0112, migrated from version 4 as `legacy_params` does, and the edited sidecars' | The parameters the tool binds; the uniforms `prepare` gives from them | darktable's parameters, and so the inputs the golden harness checks against darktable's render | Bit for bit, the gradient slots apart | The cases' parameters, on the CPU |
| J5 | On a layer | | The definition | Background only: never offered on a layer, as it changes the image's geometry | Exact | CPU |
| J6 | On at darktable's defaults | Every control's default made explicit; the tool on at its defaults, and off | The parameters bound (`check::switched_defaults`); the plan | Its defaults bind `ashift`'s defaults for the photo exactly, the focal length and crop factor the photo's, else 28 mm and 1, `orthocorr` 100; off, `ashift` is not planned | Exact | CPU: a colour raw's context with and without a focal length and crop factor, and an image that is not a raw |
| J7 | The margins for given controls | Rotation 3° with each crop mode; both lens shifts at their soft ends; Specific at 2000 mm; settings whose fit fails | The margins the follow writes store; Automatic cropping | Off: full. Largest area and Original format: `apertrust_color::perspective`'s fit for the controls and the operation's input size, bit for bit, whatever order and path reached the controls. A failed fit: full margins, Automatic cropping Off and one notice | Exact | CPU |
| J8 | The uncropped view | Freehand rotation chosen with Rotation 3° and Largest area, then left by Esc | The viewport's extent and frame; the export; the edit | While it is chosen the viewport uncropped, the operation's margins full; left, cropped again; the export cropped throughout; the edit's margins unchanged | Exact | The small raw through the viewport and the export |
| J9 | The lens model's rows | Generic and Specific; in Generic, Focal length, Crop factor and Aspect adjust moved | Which rows show (`Row::When`); the frame | The three rows only in Specific; in Generic their values leave the frame as it was | Exact | CPU; the small raw |
| J10 | The lens shifts' labels | Each of Orientation's eight on a 3:2 and a 3:1 photo, and before the first render a raw its EXIF turns a quarter and one it mirrors | The two labels | Swapped exactly where darktable's test holds: on 3:2 the quarter turns and both mirrors, not transpose, transverse or the half turn; on 3:1 the quarter turns, transpose and transverse, not the mirrors or the half turn; before the first render only for the quarter turn | Exact | CPU |
| J11 | The Freehand rotation cursor | Right-drags of 30 points at −50°, −10°, 0°, 30°, 46° and 89° on the frame, with Orientation turned and not; a right-drag of 20 points; drags outside the crop area sweeping −5° and 5° about the centre, with Orientation turned, mirrored and not; in Original format, a drag inside the crop area, and one leaving a rectangle under 1% | The rotation written; the margins; the history | A right-drag: darktable's `_calculate_straightening` restated, the line taken back to the tool's output, then levelled or set upright, whichever is nearer, under 25 points nothing, and no photo menu. A drag outside: Rotation changed by the angle swept, the photo turning with the pointer on screen. A drag inside: darktable's `crop_adjust` restated, the rectangle under 1% refused. Each one change, its release one history step of source You, merging with the change before it as any control's change does, the margins following | Exact | CPU; the app's frame tests |
| J12 | Insane data | Settings whose output is under 4 pixels wide or high | The plan; the frame; `-d pipe` | `ashift` runs no pass and the frame is as at the identity; `-d pipe` reports it | Exact | CPU; the small raw |
| J13 | Lens dependence | `--param ashift.orthocorr=50`; `Command::Set` of it | The answer; the parameter bound | Refused, as a parameter of an operation an unedited photo does not run (`EditError::Optional`); never set, so at 100 | Exact | CPU |

J4 is how the tool matches darktable; the golden cases check the operation against darktable-cli at each case's settings ([port](../ports/ashift.md#test-plan)). J1 holds the claim that darktable's new instance is an identity: at its defaults the crop fit starts at its optimum, the whole image.

### On the photo

From the wireframe's [Rotate and Perspective board](https://claude.ai/artifact/V4r2xReSqn344AQstUgeiK#page-rotate-perspective). Every action on the photo is a cursor of its own: Crop (C, built) in the well's Crop group, and in its Geometry group Freehand rotation, Straighten, then Vertical, Horizontal and Rectangle (decisions 104 and 107). Their buttons on the tool's rows are second doors to them. None of the five has a default key. Straighten, the automatic straightening, comes after 0.1: its cursor is drawn disabled, saying so, and has no photo mode yet. The Geometry group also holds Orientation's four turns after Straighten, cursors each click on the photo turning it once (decision 161). Straighten's button at the Rotation row's end comes with it (#2131): the slider holds one end item.

**The marks** are the on-photo overlays' one language:

- White at 80%, 1 point over a 3-point black halo at 40%.
- Hovered or dragged: 2 over 6.
- Dashed 4 on 4, the secondary weight, for a structure line beyond its end circles, to the photo's edges.
- Circles for points.

No hue tells line kinds apart, where darktable's green, blue and red do. Each cursor holds only its own lines, so its name says what they are. The keyboard focus is the one colour, an amber ring.

**The crop area,** while Freehand rotation is on: the photo outside it darkened and its outline drawn, as darktable's `gui_post_expose` (`ashift.c:4130-4198`). In Original format a drag inside it moves it, darktable's `crop_adjust`:

- Its centre follows, its aspect is the photo's and its size the largest that fits.
- A rectangle under 1% of the photo is refused.
- Live, each move is a change. Released, it is one history step, which, of four margins, never merges with the one before it.

In Largest area and Off it cannot move.

**The level grid** (decision 182) helps put a horizon or an edge level or upright:

- It shows while Rotation is dragged, by the pointer, by touch or in its popup, from the first change to the release or the popup's cancel, and for as long as Freehand rotation is on, not only during its drags. A key step, a typed value and the other sliders' drags, Manual perspective's included, show nothing.
- Its cells are squares of 38 points at every zoom and photo size, level and upright with the screen, never turned with the photo, cut to the photo area the Viewer shows.
- Its line is the overlay's white over its black, thinner than a mark's (0.6 points over 1.8), at the Guides' opacity, so it reads on a dark photo as on a bright one.
- While it shows, the Toolbar's Guides are not drawn, and they come back when it goes.
- The tool declares it for Freehand rotation (`AdjustDef::level_grid`); the Rotation slider's drag is named in the app ([gui.md](../gui.md#the-level-grid)).

#### Freehand rotation

A `Mode` at the end of the Rotation row and a cursor of the Geometry group, two doors to its Adjust photo mode (decisions 104, 107 and 124). Each sends `On`, and `Off` when pressed again. The button is lit and the cursor chosen exactly while the session says it is on, whoever turned it on.

- **It ends** with Esc (but for a drag, which the first Esc gives up), another cursor, a picker, another tool's control or the tool's own reset, its ↺.
- **It stays on** through another photo, its section collapsing, the tool turned off and a control's reset.
- **Built,** with its three gestures and its marks in the tool, through the session's `Gesture`, each reading its points in the operation's output, and in the app its drags, right press and marks (#524).

While it is on, the photo is uncropped with its crop area ([The uncropped view](#the-uncropped-view)).

- **A drag inside the crop area** moves it, in Original format alone, as darktable's `crop_adjust` ([the crop area](#on-the-photo)).
- **A drag elsewhere,** over the photo or the Viewer around it, rotates the photo about its centre: Rotation changes by the angle the pointer sweeps about the photo's centre on screen, taken back to the tool's output as a line is, so a turned or mirrored photo still turns with the pointer, held to −180° to 180°. Live, each move a change; released, one history step, the margins following, merging with the change before it as Rotation's slider does. In Largest area and Off, where the crop area cannot move, a drag anywhere rotates. Apertrust's own gesture: darktable's module rotates only by its slider and its line.
- **A right-drag,** Control-drag on the Mac, a long press then a drag on touch, along a line that should be level or upright. On release Rotation is set so that the line is level, or upright where it is nearer vertical, darktable's right-drag (`_calculate_straightening`, `ashift.c:4070-4110`; `button_released`, 5060-5072).
  - It is one history step, the margins following, merging with the change before it as Rotation's slider does.
  - A drag under 25 points changes nothing: the app, which measures points, sends its release as a drag of no length.
  - A right press never opens the photo's menu while Freehand rotation is on. It is the cursor's own gesture, as a structure cursor's right-click is (decision 107).
- **While dragging,** a line with a circle at each end and its angle beside the pointer, "1.20°", as darktable's; a rotation with Rotation's value beside the pointer.
- **The echo** names either gesture's change, "Rotation adjusted by 1.20° to 3.40°", darktable's toast, while the tool is out of sight (decision 118).
- **The viewer bar** says "Freehand rotation · drag to rotate · right-drag along a line that should be level or upright · Esc when done". In Original format it says "Freehand rotation · drag inside the crop to move it, outside to rotate · right-drag along a line that should be level or upright · Esc when done".
- **Keys:** Esc during a drag gives the drag up, Freehand rotation staying on. Otherwise Esc leaves the cursor wherever the focus is, the well showing Select and the photo cropped again. A field being typed in or an open list keeps the first Esc. A second press of the button does the same. Scroll, pinch and A held zoom and pan, as with every cursor.
- **Pickers:** turning Freehand rotation on ends a picker on, and a picker turning on ends Freehand rotation; one photo mode on at a time (decision 124).
- **Across photos,** Freehand rotation stays on, as darktable's focus does, until one of these:
  - Esc with no drag under way.
  - Its button or its face again.
  - Another cursor or picker.
  - Another tool's change.
  - The whole edit's reset, a style applied or cleared, or a copied edit applied.

#### Vertical, Horizontal and Rectangle

The 0.2 follow-up (#526): drawn disabled in 0.1.

- **Choosing one** puts its lines on the photo: Vertical two upright lines at a third and two thirds of the width, Horizontal two level lines at a third and two thirds of the height, Rectangle four corners at the thirds. Where the cursor was used on this photo before, its lines are where they were left. Nothing is fitted yet.
- **While one is chosen** the Viewer shows the photo uncorrected, its Adjust photo mode's `uncorrected` view (decision 124), with its lines, so they can be laid on the photo's own edges; once it is left, corrected.
- **A line** is solid between its two end circles (hollow, 14 points across, a 2-point dot at the centre) and dashed beyond them to the photo's edges, so its fit along the whole edge can be judged. Nothing is drawn from scratch: a cursor has only its two lines, or its four corners.
- **Hovering or dragging an end circle** grows it to 64 points with the loupe at the Loupe setting, the photo under it magnified and a fine crosshair where the dot was. With Loupe Off it only takes the thick weight.
- **Dragging an end** moves it, a line keeping its kind: Vertical's stay within 45° of upright, Horizontal's within 45° of level. **Dragging a line's middle** moves it whole, its angle kept; on Rectangle, an edge and its two corners.
- **Apply**, a plate of white text on 60% black between the lines, or Enter, fits the cursor's direction, one history step: Vertical the vertical, Horizontal the horizontal, Rectangle both. With lines of both kinds on the photo, Vertical and Horizontal fit both, with all the lines. Ctrl fits the rotation only, Shift the lens shift only, as darktable's fit variants; on Rectangle Ctrl+Shift fits the rotation and lens shifts without the shear. Its tooltip lists them. A failed fit leaves the photo as it was, with darktable's notice.
- **Right-click on the photo, or a long press on touch,** puts the cursor's lines back at their starting places, removing nothing: the cursor's own gesture, decision 107's exception to decision 91's photo context menu, as Crop's frame reset is.
- **Esc** leaves the cursor without fitting, the well showing Select and the Viewer the photo corrected as it stands.
- **Keyboard:** Tab moves the focus through the ends and Apply; the arrows move a focused end one screen pixel, ten with Shift; Enter applies.
- **The viewer bar:** "Vertical · drag each end onto an edge that should be upright · Apply or Enter fits · Esc leaves"; Horizontal's "both lines on edges that should be level"; Rectangle's "drag each corner onto the facade's corner · Apply or Enter fits both directions".

**Auto**, on the Structure row, is no cursor. It finds lines as darktable's structure detection does and fits the kind chosen, or the one used last, its icon showing which (Vertical on a new photo). It is one history step, with nothing on the photo to place. Ctrl adds darktable's edge enhancement, Shift its detail enhancement, both both. The Photo menu's Auto › Rotate and Perspective runs `tool-rotate_and_perspective-auto_vertical`.

#### Screen readers and actions

| Element | Name | Description, or action id |
| --- | --- | --- |
| Rotation | Rotation, 0.00 degrees | A slider; `tool-rotate_and_perspective-control-rotation`; on the Mac Option+[, Option+] and Option+R, darktable's Alt keys; on Windows and Linux Ctrl+[, Ctrl+] and Ctrl+R (decision 98) |
| Freehand rotation | Freehand rotation | A toggle, pressed while its cursor is chosen; `tool-rotate_and_perspective-cursor-freehand_rotation` |
| Straighten | Straighten, a cursor, disabled | Its line in the Geometry group's list, saying "Coming in a later version"; `tool-rotate_and_perspective-cursor-straighten` |
| Automatic cropping | Automatic cropping, Largest area | A list; `tool-rotate_and_perspective-control-automatic_cropping` |
| Vertical, Horizontal, Rectangle | Vertical, a cursor, not chosen | Toggles, each its cursor's door; `tool-rotate_and_perspective-cursor-vertical`, `-horizontal`, `-rectangle` |
| Auto | Auto, vertical | `tool-rotate_and_perspective-auto`, on the current kind; `tool-rotate_and_perspective-auto_vertical`, `_horizontal`, `_rectangle`; each with Ctrl `_edges`, Shift `_detail`, both `_edges_detail` |
| Manual perspective's rows | Lens shift (vertical), and the rest | `tool-rotate_and_perspective-control-lens_shift_vertical`, `-lens_shift_horizontal`, `-shear`, `-lens_model`, `-focal_length`, `-crop_factor`, `-aspect_adjust` |
| A line | Vertical line 1 | Its ends focusable while its cursor is chosen |
| An end | Vertical line 1, top end | The arrows move it; Horizontal's "left end", Rectangle's "top-left corner" |
| Apply | Apply, fit vertical | `tool-rotate_and_perspective-apply`; Ctrl `tool-rotate_and_perspective-apply_rotation`; Shift `tool-rotate_and_perspective-apply_lensshift`; Rectangle's Ctrl+Shift `tool-rotate_and_perspective-apply_rotation_lensshift`; Enter |
| Photo › Auto › Rotate and Perspective | Rotate and Perspective | A menu item; runs `tool-rotate_and_perspective-auto_vertical` |

darktable's own mouse actions map to these gestures in the [port](../ports/ashift.md#tool-binding-notes).

### In the panel

- **No tabs:** Rotation with Freehand rotation at its end, Automatic cropping, the Structure line, then Manual perspective, a collapsible group closed at first.
- **Values** show darktable's digits in the language's number format: Rotation "+0.00°", the lens shifts "+0.000", Shear "+0.000", Focal length "28 mm", Crop factor "1.00", Aspect adjust "1.00". A slider whose range spans zero is signed, as darktable's is.
- **The chosen cursor's button** is lit in the accent, as Crop's is; Auto takes the icon of the kind chosen or used last.
- **Keyboard:** every slider is a `SliderRow`, stepping by darktable's step, Shift ten steps and Ctrl a tenth, Option on the Mac, never less than the last decimal shown.
- **While closed** the section shows its title and buttons; its options hold Reset, Copy Settings and Paste Settings, then the layout's items.
- **In the photo's right-click menu:** nothing; while a structure cursor is chosen the right-click is that cursor's reset ([Vertical, Horizontal and Rectangle](#vertical-horizontal-and-rectangle)).

### Gaps

What darktable's page has or does that the tool does not, in 0.1:

1. **Structure and the fits,** drawn disabled until the 0.2 follow-up, Loupe with them.
2. **darktable's free drawing** of up to 50 lines and its found lines' selection by clicks and Shift-drags: Apertrust's structure cursors hold two lines a direction, and Auto's found lines are not shown ([Open questions](#open-questions)).
3. **Straighten's button** at Rotation's end, after Freehand rotation's: the slider takes one end item (decision 107), so it comes with the automatic straightening itself.
4. **darktable's filter** switching later cropping modules off while its module has focus (`operation_tags_filter`), and Crop's straighten line writing this tool's Rotation: with crop's port, Phase 3.

### Open questions

Their options are in the [port's](../ports/ashift.md#open-questions):

1. Settled: Freehand rotation's drag inside the crop area moves it in Original format (decision 124; [Freehand rotation](#freehand-rotation)).
2. How the structure cursors' lines are stored in the edit, and a darktable edit with more drawn lines.
3. Whether each drag of a line's end is a history step, as darktable's release is, or merges into Apply.
4. Settled: the structure cursors' uncorrected view is each one's Adjust photo mode's declared view, `uncorrected` (decision 124); where their lines are kept for each photo is settled with the 0.2 follow-up.
5. Loupe's home: a row of this tool or the Geometry group's settings.
6. Whether Auto's found lines are shown and editable.
7. Which fit Vertical's and Horizontal's Apply run with lines of both kinds.
8. Where the lens shifts' label swap reads the turn after the tool.
9. Whether Largest area writes Crop's margins once crop is ported.
10. Snapping a dragged end to an edge, and an amount slider for a partial correction: not in the first pass.

### Design choices

- **Control ids:** the labels' English words in snake_case (decision 136), bound to the operation's parameters, darktable's names:
  - `automatic_cropping` is `cropmode`.
  - `lens_shift_vertical` is `lensshift_v` and `lens_shift_horizontal` is `lensshift_h`.
  - `lens_model` is `mode`, `focal_length` is `f_length` and `aspect_adjust` is `aspect`.
  - The margins `left_edge`, `right_edge`, `top_edge` and `bottom_edge` are `cl`, `cr`, `ct` and `cb`.
- **Switched** (decision 32): off until a control is written; on, darktable's new instance, the focal length and crop factor the photo's and Automatic cropping Largest area on every new edit, never remembered per computer.
- **The margins** are controls with no row, written by follow writes and the crop drag, so the edit stores what the export crops, as darktable's history does.
- **The order:** the structure first, the sliders it sets after, a deliberate departure from `gui_init`'s.
- **Rows:** J0 to J13.
- **Row ids:** J, the next free letter: H, which #510's brief names, is the Colour Equalizer's.
- **The files' names:** by the tool's English name, `rotate_and_perspective.rs` and this page, apart from the operation's `ashift`.
