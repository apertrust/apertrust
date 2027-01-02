# Vignetting

## In short

Vignetting is the tool `vignetting`, version 2. It is darktable's vignetting in the first pass (decision 2). The person uses it to darken or lighten the photo towards its edges, as a lens does, to draw the eye to the centre. The tool works on layers, has no Auto and is switched (decision 32). Its page has no tabs and no collapsible groups. It holds darktable's controls in `gui_init`'s order, the first two named Size and Feather for what they do to the photo (decision 163), the rest under darktable's labels in British spelling, with a plain group, Position / form, before the centres (decision 29).

The tool drives one operation, `vignette` ([../ports/vignette.md](../ports/vignette.md), ported without dithering's noise), which an unedited photo does not run. It is planned while the tool is on. The tool owns all eleven of the operation's parameters. `unbound`, which darktable shows no widget for, stays at the operation's default, on, darktable's. Its tab is the Complete workspace's Effects, first, before Grain (decision 38).

### The controls and what they own

Each control is one `vignette` parameter. The ranges are darktable's hard ranges, and the steps and decimals are darktable's ([Sliders against darktable](#sliders-against-darktable)).

| Control id | Label | Shown as | Range | Default | Parameter owned |
| --- | --- | --- | --- | --- | --- |
| `size` | Size | % | 0 % to 200 % | 80 % | `scale` |
| `feather` | Feather | % | 0 % to 200 % | 50 % | `falloff_scale` |
| `brightness` | Brightness | a number | −1 to 1 | −0.5 | `brightness` |
| `saturation` | Saturation | a number | −1 to 1 | −0.5 | `saturation` |
| `horizontal_centre` | Horizontal centre | half widths from the middle, right positive | −1 to 1 | 0 | `center_x` |
| `vertical_centre` | Vertical centre | half heights from the middle, down positive | −1 to 1 | 0 | `center_y` |
| `shape` | Shape | 0 a rectangle, 1 an ellipse, 2 a diamond, above a star | 0 to 5 | 1 | `shape` |
| `automatic_ratio` | Automatic ratio | a toggle | off or on | off | `autoratio` |
| `width_height_ratio` | Width/height ratio | below 1 the width over the height, above 1 two less the height over the width | 0 to 2 | 1 | `whratio` |
| `dithering` | Dithering | a list: Off, 8-bit output, 16-bit output | | Off | `dithering` |

- **Position / form** is a plain group holding the five rows from Horizontal centre on.
- **Dithering's noises** are listed disabled and refused: Off is the only option the operation takes (`docs/ports/vignette.md`, Dithering).
- **Main controls:** Size, Feather and Brightness. More (6) holds Saturation and the Position / form rows but Dithering (decision 152).
- **Presets:** darktable's lomo, built in as Lomo, first in the header's presets.
- **A script** sends `SetControl { tool: "vignetting", control: "brightness", value: -0.5, done: true }`, and `apertrust-cli edit --set vignetting.brightness=-0.5` does the same.

### Rules a change keeps

- **Off is a no-op.** The tool is off on a new photo, as darktable's is, and renders nothing. The operation is planned only while the tool is on, so frames, instances and cache keys are those of no edit (row V0 of the [invariants](#invariants)).
- **Any write of a control turns the tool on,** whatever the value. `Enable` turns it off and keeps its values. Its reset turns it off and clears them. Resetting one control leaves it on.
- **The binding sets a control only while it is off its default.** Every default is darktable's and the operation's own. On at its defaults, the operation runs at its own defaults, brightness and saturation −0.5 among them, darktable's new instance (V7).
- **The width/height ratio is unavailable while automatic ratio is on** (decision 30), as darktable's `gui_changed` makes it insensitive. The control keeps its value and acts again once automatic ratio is off (V6).
- **One owner per parameter.** All eleven parameters belong to this tool and no other tool binds them (decisions 4, 28 and 29).
- **The tool's values match darktable's.** Row V4 holds the controls set to the golden cases' values to bind darktable's parameters bit for bit, and the kernel's inputs to the golden harness's.
- **Version 2.** Version 1 started brightness and saturation at 0. A version 1 edit migrates on where either was off 0, and its values are otherwise dropped (row V8).
- **Ids are the labels' words in snake_case** (decision 136), bound to darktable's parameter names. Row ids are V, for Vignetting.

### Built and planned

- **Built:** the tool, its ten controls, its binding, its migration from version 1, its invariant rows and its panel.
- **Planned:** the vignette's outline on the image, with handles for its radii and centre (gap 1, [Gaps](#gaps)), and the layer row V5 (Phase 4).
- **Not ported:** Dithering's 8-bit and 16-bit noises ([Gaps](#gaps)).
- **The fall-off** is darktable's raised cosine for every vignette, smooth where the fade starts and ends: darktable's OpenCL path's, and its CPU path's with dithering on, where its CPU path without dithering is linear (`docs/ports/vignette.md`, Deliberate differences).

### Where the code and tests are

- `crates/tools/src/processing/vignetting.rs`: the definition and the binding. Its test `its_sliders_are_darktable_s` holds the sliders to darktable's.
- `crates/tools/tests/vignetting.rs`: the invariant rows.
- `crates/app/src/tool_panel/processing/tests.rs`: the panel's tests, `vignetting_draws_darktable_s_page_in_order` and `vignetting_s_ratio_is_drawn_disabled_while_automatic_ratio_is_on`.
- The operation: `crates/op/vignette`, specified in [../ports/vignette.md](../ports/vignette.md).
- The app draws the panel from the definition ([gui.md](../gui.md)). How a tool's rows work is in [README.md](README.md).

### Checking a change

- `cargo test -p apertrust-tools --test vignetting` runs the rows. The synthetic rows and V4 run on any GPU, software ones included. The corpus rows run with `APERTRUST_RAW_CORPUS` and are `#[ignore]`d.
- `cargo run --release -p apertrust-golden -- run vignette` checks the operation against darktable-cli. The golden cases are `vignette`, `vignette-autoratio`, `vignette-narrow`, `vignette-star`, `vignette-white` and `vignette-clip`. V4 covers the first five, and `vignette-clip` is out of the tool's reach, since it needs `unbound` off.

## Details

### Status

Tool `vignetting`, version 2. It works on layers, has no Auto and is switched (decision 32).

Its header's tooltip says what it does (`tool-vignetting-description`, [gui.md](../gui.md#the-headers-tooltip)): "Darkens or lightens the photo towards its edges." It adds when to reach for it (`tool-vignetting-when`): "To draw the eye to the centre."

It is darktable's vignetting in the first pass (decision 2). darktable's page has no tabs, collapsible sections or presets of its own but darktable's lomo, built in. Its controls are in `gui_init`'s order, the first two named Size and Feather for what they do to the photo (darktable: fall-off start and fall-off radius; decision 163), the rest under darktable's labels in British spelling, with the position / form label before the centres (decision 29).

It drives one operation, `vignette` ([../ports/vignette.md](../ports/vignette.md), ported without dithering's noise), which an unedited photo does not run. It is planned while the tool is on. The tool owns all eleven of the operation's parameters; `unbound`, which darktable shows no widget for, stays at the operation's default, on, darktable's.

**Status:** built, in `crates/tools/src/processing/vignetting.rs`. The app draws it from its definition (`docs/gui.md`, Tool panels from definitions). Its tab is the Complete workspace's Effects, first, before Grain, as [README.md](README.md) orders the tab (decision 38).

- Its rows are tests in `crates/tools/tests/vignetting.rs`, and the panel's in `crates/app/src/tool_panel/processing/tests.rs`; [Results](#results) gives what they measured.
- A choice marked proposed is open; the [design choices](#design-choices) are settled.
- Measures and test images are in [README.md](README.md).

**Switched** (decision 32; [README.md](README.md), rule 4). Vignetting is off on a new photo, as darktable's is, and renders nothing. Any write of a control turns it on, whatever the value. It keeps the values it holds and takes darktable's defaults for the others. It stays on until `Enable` turns it off, keeping its values, or its reset turns it off and clears them. Resetting one control leaves it on. So the binding sets each control off its default. On at its defaults, the operation runs at its own defaults, brightness and saturation −0.5 among them, darktable's new instance.

- **Version 2.** Version 1 started brightness and saturation at 0 and planned the vignette only while either was off 0, setting both. A version 1 edit migrates on where either was off 0, its values as they were and the other of the two written at 0, its version 1 default; its values are otherwise dropped, since they rendered nothing (row V8).

### Controls

Each control is one `vignette` parameter, shown as darktable's slider shows it, as it is ([Sliders against darktable](#sliders-against-darktable)):

- darktable's `dt_bauhaus_slider_set_format(…, "%")` on the radii adds a percent sign and no factor, their ranges reaching 200.
- Each range is darktable's hard range.
- Each step is darktable's, what `dt_bauhaus_slider_get_step` gives over that range, since `gui_init` sets no soft range.
- Each row's decimals are darktable's digits.

Control ids are the labels' words in snake_case (decision 136), bound to the operation's parameters, darktable's names, the centre's `center.x` and `center.y` there.

| Control | Parameter | Shown as | Range | Step | Decimals | Default |
| --- | --- | --- | --- | --- | --- | --- |
| Size (`size`) | `scale` | % | 0 % to 200 % | 1 % | 2 | 80 % |
| Feather (`feather`) | `falloff_scale` | % | 0 % to 200 % | 1 % | 2 | 50 % |
| Brightness (`brightness`) | `brightness` | a number | −1 to 1 | 0.01 | 3 | −0.5 |
| Saturation (`saturation`) | `saturation` | a number | −1 to 1 | 0.01 | 3 | −0.5 |
| *Position / form*, a plain group holding the rows after it | | | | | | |
| Horizontal centre (`horizontal_centre`) | `center_x` | a number, half widths from the middle, right positive | −1 to 1 | 0.01 | 3 | 0 |
| Vertical centre (`vertical_centre`) | `center_y` | a number, half heights from the middle, down positive | −1 to 1 | 0.01 | 3 | 0 |
| Shape (`shape`) | `shape` | a number: 0 a rectangle, 1 an ellipse, 2 a diamond, above a star | 0 to 5 | 0.05 | 2 | 1 |
| Automatic ratio (`automatic_ratio`) | `autoratio` | a toggle | off or on | | | off |
| Width/height ratio (`width_height_ratio`) | `whratio` | a number: below 1 the width over the height, above 1 two less the height over the width | 0 to 2 | 0.01 | 3 | 1 |
| Dithering (`dithering`) | `dithering` | a list: Off, 8-bit output and 16-bit output, the two noises not ported | | | | Off |

**Off until a control is written** ([README.md](README.md), rule 4). Every control starts at darktable's default, the operation's own, so the binding sets each only while it is off it. At brightness and saturation 0, once on, the vignette gives every pixel back with its values exactly: `col · (1 + w · 0)` and `col − (mv − col) · 0`, unclipped. The one exception is a −0.0, which the sum turns to +0.0.

**The width/height ratio is unavailable while automatic ratio is on** (decision 30), as darktable's `gui_changed` makes it insensitive, `gtk_widget_set_sensitive(g->whratio, !p->autoratio)`. Automatic ratio takes the vignette's ratio from the image's, so the control can change nothing ([V6](#invariants)). It is drawn disabled and keeps its value, which acts again once automatic ratio is off. The session reports it after every change, and the panel follows a pending change at once through the tool's `available`.

**Dithering** lists darktable's three options. Off, the operation's, is the one it takes. 8-bit and 16-bit output are not ported (`docs/ports/vignette.md`, Dithering), listed disabled and refused, so the row shows Off as darktable's untouched module does.

The promises, the tooltips, say in British English what each row does to the photo, in a photographer's words and close to darktable's meaning, never naming darktable (decision 172). Examples:

- "How far from the centre the vignette starts. Raise it to keep more of the photo clear."
- "How wide the fade is between the clear centre and the full vignette. Raise it for a softer edge."
- "Darkens the edges when negative, lightens them when positive."
- "Moves the middle of the vignette left or right of the photo's centre. Use it to follow an off-centre subject."
- "Shape factor: 0 produces a rectangle, 1 a circle or ellipse, 2 a diamond"
- "Gives the vignette the photo's own proportions, so it is oval on a wide photo. Turn it off to set the ratio yourself."

A script sends `SetControl { tool: "vignetting", control: "brightness", value: -0.5, done: true }`, and `apertrust-cli edit --set vignetting.brightness=-0.5` does the same.

**Presets:** darktable's lomo, built in as Lomo, first in the header's presets (size 40 % and feather 100 %, brightness −1, saturation +0.5, the ratio fixed at 1, shape 1; decision 106; `docs/ports/vignette.md`, Presets).

#### Sliders against darktable

Audited against darktable's `src/iop/vignette.c`, its params and `gui_init`, and against its panel as darktable draws it ([README.md](README.md), Sliders against darktable). darktable's panel shows:

- fall-off start 80.00% and fall-off radius 50.00%
- brightness and saturation −0.500
- position / form, then the centres +0.000
- shape 1.00
- the automatic ratio toggle
- width/height ratio 1.000
- dithering off

`its_sliders_are_darktable_s`, in `crates/tools/src/processing/vignetting.rs`, holds the definition to this table.

| Slider | darktable: range, soft range | Shown as | Digits | darktable's step, the control's | Differs |
| --- | --- | --- | --- | --- | --- |
| Size, Feather (darktable: fall-off start, fall-off radius) | 0 to 200; none | %, × 1 | 2, from params | 1 % | No |
| Brightness, saturation | −1 to 1; none | × 1 | 3, `gui_init` | 0.01 | No |
| Horizontal and vertical centre | −1 to 1; none | × 1 | 3, `gui_init` | 0.01 | No |
| Shape | 0 to 5; none | × 1 | 2, from params | 0.05 | No |
| Width/height ratio | 0 to 2; none | × 1 | 3, `gui_init` | 0.01 | No |

### Main controls

Size, Feather and Brightness (decision 152; [README](README.md#the-rules), rule 16). More (6) holds Saturation and Position / form's rows but Dithering, which offers nothing but off yet, so is neither counted nor shown by More.

### Invariants

A switched tool's rows (decision 32; [README.md](README.md), Rows every table has), and V6 for the width/height ratio under automatic ratio. V0's clause for brightness and saturation at 0 with the other controls moved is withdrawn: on, those controls act whatever the strengths hold.

No control's unit is Apertrust's: every value is darktable's parameter as it is, and V4 holds the tool's values to darktable's parameters.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| V0 | None: the tool off, untouched or with every control kept, or turned off holding values | | The plan's instances and cache keys; the frame, on one pipeline that the vignette joins and leaves on the way | Instances, keys and frames as with no edit | Exact | Ramp, sweep, the small raw through the export and the viewport; every corpus raw |
| V1 | The first step | The tool on at darktable's defaults, brightness and saturation −0.5: a control written at its default | Frame, ΔE2000 against no edit | darktable's behaviour, darktable's new instance darkening and desaturating towards the corners | Measured and reported, without a bound (decision 22) | Ramp, sweep, the small raw; every corpus raw |
| V2 | Each control, moved and reset | Brightness −0.5, a write at its default; size 40 % alone; saturation +0.3 with size 40 %; feather 100 % with brightness −1; the centre, the shape and a positive brightness; automatic ratio with saturation −0.43; every control at test 0045's values; each reset control by control (`ResetControl`) and by the header's reset (`ResetTool`) | The plan; the frame | Each move changes the frame; reset control by control, the tool stays on and renders as V1's; the tool's reset turns it off and renders as no edit, the vignette leaving the plan | Exact | Sweep; the small raw through the viewport; 90D through the viewport and the export |
| V3 | Two controls, in either order | Brightness −0.6 and size 40 %; saturation +0.3 and automatic ratio; brightness −0.81 and shape 3.7 | Frame | The same whichever was set first | Exact | Sweep; 90D through the viewport and the export |
| V4 | Every control, the darktable match | The values of the golden cases `vignette` (test 0045), `vignette-autoratio`, `vignette-narrow`, `vignette-star` and `vignette-white`: darktable's fields as they are, but dithering, which the cases set to 16 bits for darktable's raised cosine and the tool keeps off | The parameters the tool binds, and the kernel's inputs through the operation's `prepare` | darktable's parameters, and the inputs the golden harness checks against darktable's render | Bit for bit, every parameter and every settings word; the gradient slots, which only the derivative entry points read and the harness chooses per case, apart | The cases' parameters, on the CPU |
| V5 | Each control on a layer, Phase 4 | V2's moves on a full-mask layer at 100 % | Frame, inside the mask | As the same values on the background | As V2 | Sweep |
| V6 | Width/height ratio, while automatic ratio is on | 0.5 and 1.6, with brightness −0.6 | Whether it is available (`ProcessingTool::available`); the frame's pixels | Unavailable, and the same frame whatever it holds; with automatic ratio off, available, and the frames differ | Exact, the pixels | Sweep; the panel, on the CPU |
| V7 | On at darktable's defaults | Every control's default made explicit; the tool on at its defaults, and off | The parameters bound (`check::switched_defaults`); the plan | Its defaults bind the vignette's own exactly, `unbound` on among them; on at its defaults the vignette is planned with no parameter set, darktable's new instance; off, it is not planned | Exact | The CPU, a colour raw's context and an image that is not a raw |
| V8 | Version 1's edits | Version 1 entries read from `.apxmp`: saturation +0.3 with size 40 %; brightness −0.5; test 0045's strengths and shape; and size 40 % with automatic ratio, both strengths at 0, and nothing | The tool's state; the vignette's parameters, resolved over its schema | Those with a strength off 0 read on and bind what version 1 bound, the other strength 0 and `unbound` on; the others read off, their values dropped, the vignette not planned | Exact | The CPU |

V4 is how the tool matches darktable. The golden cases check the operation against darktable-cli at each case's settings, a ΔE2000 mean of 0.0010 and a max of 0.013 at most on the five cases V4 covers, darktable's 16-bit noise (`docs/ports/vignette.md`, Results). V4 holds the tool's controls set to those settings to bind those parameters.

The sixth case, `vignette-clip`, clips (`unbound` off), which the tool never does, so it is out of the tool's reach; a test says so, and that the five are every other vignette case.

### Results

Measured on the Apple M4 (Metal) by `crates/tools/tests/vignetting.rs`. The synthetic rows and V4 run on CI's software GPUs too; the corpus rows run with `APERTRUST_RAW_CORPUS`, `#[ignore]`d.

| Row | Result |
| --- | --- |
| V0 | Holds, exactly. Frames byte-identical to no edit, the tool off and untouched or with every control kept, or turned off holding values, on the ramp and the sweep, and on the small raw through the export and the viewport, each on one pipeline that the vignette joins and leaves on the way. On all 31 corpus raws the pipeline takes, the same instances and cache keys as no edit |
| V1 | Measured (below) |
| V2 | Holds, exactly, on the sweep and on the small raw through the viewport, and on the 90D through the viewport and the export: every move changes the frame, a write at the default among them; reset control by control, the tool renders as on at darktable's defaults; the tool's reset renders as no edit |
| V3 | Holds, exactly, on the sweep and on the 90D through the viewport and the export |
| V4 | Holds, bit for bit, on all five cases: every parameter the tool binds is darktable's field, and the kernel's twelve settings words are the golden harness's |
| V6 | Holds: unavailable while automatic ratio is on, the same pixels at 0.5 and 1.6; available with it off, and they differ (below) |
| V7 | Holds, exactly |
| V8 | Holds, exactly |

**V1:** darktable's new instance, brightness and saturation −0.5:

- On the ramp: a mean ΔE2000 of 0.111, max 2.26, 5.3 % of pixels over 1.0.
- On the sweep: a mean of 0.604, max 12.2, 17.1 % over 1.0.
- On the small raw: a mean of 1.31, max 13.5, 28.3 % over 1.0.
- On the 31 corpus raws through the export: means at most 1.45, the largest 20.4.

**V6 in the panel:** the panel draws the ratio disabled while the change is pending and once the session reports it, keeping 1.5, refusing a drag and Delete, and live again at once when automatic ratio goes off (`vignetting_s_ratio_is_drawn_disabled_while_automatic_ratio_is_on`).

### In the panel

- **No tabs and no collapsible groups:** darktable's controls one under another in its order, the plain group Position / form, darktable's section label, after Saturation, holding the rest (`vignetting_draws_darktable_s_page_in_order`).
- **Values** show darktable's digits, the radii with their unit, in the language's number format: "80.00%", the shape "1.00", the ratio "1.000". A slider whose range spans zero is signed, as darktable's is, zero included: brightness and saturation "−0.500" at rest, the centres "+0.000".
- **Automatic ratio** is a toggle row, **Dithering** a list, its two noises listed disabled.
- **The width/height ratio** is drawn disabled while automatic ratio is on, its value kept.
- **Keyboard:** every slider is a `SliderRow`, stepping by darktable's step, Shift ten steps and Ctrl a tenth, Option on the Mac, never less than the last decimal shown. The value is rounded to the decimals shown before it is sent.
- **While closed** the section shows its title and buttons; its presets button opens its presets ([gui.md](../gui.md#a-tools-presets)), and its options hold Reset, Copy Settings and Paste Settings, then the layout's items.

### Gaps

What darktable's page has or does that the panel does not yet:

1. **The vignette on the image.** darktable draws the vignette's outline over the image, with handles for its inner and outer radii and its centre that a drag moves, and Ctrl keeps the ratio (`gui_post_expose`, `mouse_moved`, `mouse_actions`). Apertrust's on-photo controls come later, their points mapped by the engine (decision 16).
2. **Dithering's noises,** not ported (`docs/ports/vignette.md`, Dithering).

### Design choices

- **Control ids:** the labels' English words in snake_case (decision 136), bound to the operation's parameters (`size` is `scale`, `feather` `falloff_scale`, `horizontal_centre` `center_x`, `vertical_centre` `center_y`, `automatic_ratio` `autoratio`, `width_height_ratio` `whratio`); the Output options' ids are `output_8_bit` and `output_16_bit`.
- **Switched** (decision 32): off until a control is written, every default darktable's, brightness and saturation −0.5 among them, and `unbound` at the operation's default, on. An untouched tool never changes the image.
- **Dithering:** a list with Off live and the two noises not ported, as Exposure's Mode lists its automatic option, so the row shows what darktable's does. Option ids are `off`, `output_8_bit` and `output_16_bit`, since an id starts with a letter, each the operation's choice at the same place. The map from option to choice comes with the noises' port; the binding sets none until then.
- **Rows:** a switched tool's, V0 to V4, V7 and V8, and V6. V4 covers the five cases the tool can reach; `vignette-clip` needs `unbound` as a control, which darktable does not show.
- **The panel's tests:** in `crates/app/src/tool_panel/processing/tests.rs`, beside every other tool's, since the renderer is the app's and `apertrust-tools` depends on neither egui nor the app. The session's availability report is tested on `testing::Sample` (decision 30).
- **Row ids:** V, for Vignetting.
- **The files' names:** by the tool's English name, `vignetting.rs` and this table, `vignetting.md`, apart from the operation's `vignette` (the `tool-bindings` skill).
