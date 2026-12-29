# Primaries

## In short

Primaries is the tool `primaries`, version 2. It is darktable's rgb primaries in the first pass (decision 2). The person uses it to move the red, green and blue primaries, which shifts every colour made of them, for broad, smooth colour grading. The tool works on layers, has no Auto and is switched (decision 32). Its page has no tabs, sections or presets, only eight sliders in `gui_init`'s order under darktable's labels in British spelling (decision 29). Its tab is the Complete workspace's Adjust, last, after Colour Equalizer (decision 38).

The tool drives one operation, `primaries` ([../ports/primaries.md](../ports/primaries.md)), which an unedited photo does not run. The operation is planned while the tool is on, as in darktable, where rgb primaries is off until the user turns it on. The tool owns all eight of the operation's parameters, and none is fixed.

### The eight controls

Each control is one `primaries` parameter, shown as darktable's slider shows it, with one decimal. Each range is darktable's hard range in the unit shown. The track spans the soft range, and each step is darktable's ([Sliders against darktable](#sliders-against-darktable)).

| Control id | Label | Shown as | Range | Soft range | Step | Default | Parameter owned |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `red_hue` | Red hue | degrees | −180° to 180° | ±20° | 0.1° | 0° | `red_hue` |
| `red_purity` | Red purity | %, 100 × purity − 100 | −99 % to +400 % | −50 % to +50 % | 1 % | 0 % | `red_purity` |
| `green_hue` | Green hue | degrees | as Red hue's | ±20° | 0.1° | 0° | `green_hue` |
| `green_purity` | Green purity | as Red purity's | as Red purity's | −50 % to +50 % | 1 % | 0 % | `green_purity` |
| `blue_hue` | Blue hue | degrees | as Red hue's | ±20° | 0.1° | 0° | `blue_hue` |
| `blue_purity` | Blue purity | as Red purity's | as Red purity's | −50 % to +50 % | 1 % | 0 % | `blue_purity` |
| `tint_hue` | Tint hue | degrees, from the red primary's direction | −180° to 180° | the range | 1° | 0° | `achromatic_tint_hue` |
| `tint_purity` | Tint purity | %, 100 × purity | 0 % to 99 % | 0 % to 20 % | 0.1 % | 0 % | `achromatic_tint_purity` |

- **A hue** turns its primary about the white. **A purity** moves it towards the white or past the gamut's edge. **The tint** moves the white towards its hue by its purity, so greys take that hue.
- **Main controls:** Red, Green and Blue hue and purity. More (2) holds Tint hue and Tint purity (decision 152).
- **Presets:** none, as darktable has none for this module.
- **A script** sends `SetControl { tool: "primaries", control: "red_hue", value: 10, done: true }`, and `apertrust-cli edit --set primaries.red_hue=10` does the same.

### Rules a change keeps

- **Off is a no-op.** The tool is off on a new photo and renders nothing. The operation is planned only while the tool is on, so frames, instances and cache keys are those of no edit (row P0 of the [invariants](#invariants)).
- **Any write of a control turns the tool on,** whatever the value. `Enable` turns it off and keeps its values. Its reset turns it off and clears them. Resetting one control leaves it on.
- **The binding sets a control only while it is off its default.** Every default is darktable's and the operation's own. On at its defaults, the operation runs at its own defaults, darktable's new instance (P7).
- **The binding converts back as darktable's slider does,** `(value − offset) / factor` in f32. So 180° binds 3.1415925, one f32 step inside darktable's π, the same turn.
- **The tint's hue changes nothing while its purity is 0** (P6), and stays enabled there, as darktable's does.
- **One owner per parameter.** All eight belong to this tool and no other tool binds them (decisions 4, 28 and 29).
- **The tool's values match darktable's.** Row P4 holds the controls set to the golden case's values to bind darktable's parameters, and the kernel's inputs to the golden harness's.
- **Version 2.** Version 1 planned the operation while a control was off its default. A version 1 edit migrates on where a value was off its defaults. The tint's values, saved under `achromatic_tint_hue` and `achromatic_tint_purity`, are left out with a warning, since decision 136 renames ids with no migration until the first release (row P8).
- **The tracks are darktable's,** painted by `painted::stops` (P9, [Design choices](#design-choices)).
- **Ids** are the labels' words in snake_case (decision 136), bound to darktable's parameter names but for the tint's. Row ids are P, for Primaries.

### Built and planned

- **Built:** the tool, its eight controls, its binding, its migration from version 1, its painted tracks, its invariant rows and its panel.
- **Planned:** the layer row P5, each control on a layer (Phase 4).
- **Not yet:** hues past ±180° across the renderer. darktable wraps a typed hue outside ±180° back onto the turn, and Apertrust's slider rows clamp it to the range's end ([Gaps](#gaps)).

### Where the code and tests are

- `crates/tools/src/processing/primaries.rs`: the definition and the binding. Its test `its_sliders_are_darktable_s` holds the sliders to darktable's, and the binding's factor and offset to darktable's.
- `crates/tools/tests/primaries.rs`: every invariant row.
- `crates/app/src/tool_panel/processing/tests.rs`: the panel's tests `primaries_draws_darktable_s_eight_sliders_in_order` and `primaries_paints_its_tracks_and_a_purity_follows_its_hue`.
- The operation: `crates/op/primaries`, specified in [../ports/primaries.md](../ports/primaries.md).
- The app draws the panel from the definition ([gui.md](../gui.md)). How a tool's rows work is in [README.md](README.md).

### Checking a change

- `cargo test -p apertrust-tools --test primaries` runs the rows. The synthetic rows and P4 run on any GPU, software ones included. The corpus rows run with `APERTRUST_RAW_CORPUS` and the chart's with `APERTRUST_TEST_IMAGES`, both `#[ignore]`d.
- `cargo run --release -p apertrust-golden -- run primaries` checks the operation against darktable-cli: a ΔE2000 mean of 0.0000, max 0.0002 ([Invariants](#invariants)).

## Details

### Status

Tool `primaries`, version 2. It works on layers, has no Auto and is switched (decision 32).

Its header's tooltip says what it is for (`tool-primaries-description`, [gui.md](../gui.md#the-headers-tooltip)): "Shifts the red, green and blue the photo's colours are built from, which moves every colour made of them. Reach for it for broad, smooth colour grading."

It is darktable's rgb primaries in the first pass (decision 2). darktable's page has no tabs, sections or presets, only eight sliders, here in `gui_init`'s order under darktable's labels in British spelling (decision 29).

It drives one operation, `primaries` ([../ports/primaries.md](../ports/primaries.md)), which an unedited photo does not run. The operation is planned while the tool is on, as in darktable, where rgb primaries is off until the user turns it on (decision 32). The tool owns all eight of the operation's parameters; none is fixed.

**Status:** built, in `crates/tools/src/processing/primaries.rs`. The app draws it from its definition (`docs/gui.md`, Tool panels from definitions). Its tab is the Complete workspace's Adjust, last, after Colour Equalizer (decision 38).

- Its rows are tests in `crates/tools/tests/primaries.rs`; [Results](#results) gives what they measured.
- A choice marked proposed is open; the [design choices](#design-choices) are settled.
- Measures and test images are in [README.md](README.md).

**Switched** (decision 32; [README.md](README.md), rule 4). Primaries is off on a new photo, as darktable's rgb primaries is, and renders nothing. Any write of a control turns it on, whatever the value. It keeps the values it holds and takes darktable's defaults for the others. It stays on until `Enable` turns it off, keeping its values, or its reset turns it off and clears them. Resetting one control leaves it on. Its defaults are darktable's, the operation's own, so its controls and binding are as they were. On at its defaults, the operation runs at its own defaults, darktable's new instance.

- **Version 2.** Version 1 planned the operation while a control was off its default. A version 1 edit migrates on where a value was off its defaults, its values as they were. The exception is the tint's, saved as `achromatic_tint_hue` and `achromatic_tint_purity`. The rename to `tint_hue` and `tint_purity` leaves them out with a warning, as decision 136 renames ids with no migration until the first release. The edit's values are otherwise dropped, since they rendered nothing (row P8).

### Controls

Each control is one `primaries` parameter, shown as darktable's slider shows it, with darktable's factor and offset and its one decimal:

- a hue, in radians, as degrees, times 180/π as darktable's f32 `RAD_2_DEG` holds it;
- a primary's purity as 100 times the parameter less 100, so 1, a primary on the gamut's edge, is 0 %;
- the tint's purity as 100 times the parameter.

The binding goes back as darktable's slider does with a typed value, `(value − offset) / factor` in f32. Each range is darktable's hard range in the unit shown; 180° binds 3.1415925, one f32 step inside darktable's π, the same turn.

Each step is darktable's, what `dt_bauhaus_slider_get_step` gives over the soft range, since these sliders set none. The soft range is the span its track shows, as darktable's does ([Sliders against darktable](#sliders-against-darktable)). Control ids are the labels' English words (decision 136), as Design choices says.

| Control | Parameter | Shown as | Range | Soft range: the track's span | Step | Default |
| --- | --- | --- | --- | --- | --- | --- |
| Red hue (`red_hue`) | `red_hue` | degrees | −180° to 180° | ±20° | 0.1° | 0° |
| Red purity (`red_purity`) | `red_purity` | %, 100 × purity − 100 | −99 % to +400 % (0.01 to 5) | −50 % to +50 % | 1 % | 0 % (1) |
| Green hue (`green_hue`) | `green_hue` | degrees | as Red hue's | ±20° | 0.1° | 0° |
| Green purity (`green_purity`) | `green_purity` | as Red purity's | as Red purity's | −50 % to +50 % | 1 % | 0 % (1) |
| Blue hue (`blue_hue`) | `blue_hue` | degrees | as Red hue's | ±20° | 0.1° | 0° |
| Blue purity (`blue_purity`) | `blue_purity` | as Red purity's | as Red purity's | −50 % to +50 % | 1 % | 0 % (1) |
| Tint hue (`tint_hue`) | `achromatic_tint_hue` | degrees, from the red primary's direction | −180° to 180° | the range | 1° | 0° |
| Tint purity (`tint_purity`) | `achromatic_tint_purity` | %, 100 × purity | 0 % to 99 % (0 to 0.99) | 0 % to 20 % | 0.1 % | 0 % |

A hue turns its primary about the white, and a purity moves it towards the white or past the gamut's edge. The tint moves the white towards its hue by its purity, a fraction of the way to the gamut's edge, so greys take that hue.

The promises, the tooltips, say in British English what each row does: a primary's hue "Shifts red towards yellow or magenta" and the like, its purity "Makes colours built from red more saturated (+) or paler (−).", and the tint's "The colour that greys and whites are tinted towards. It changes nothing while Tint purity is 0." and "How strongly greys and whites take the tint's colour." A script sends `SetControl { tool: "primaries", control: "red_hue", value: 10, done: true }`, and `apertrust-cli edit --set primaries.red_hue=10` does the same.

**The tint's hue changes nothing while its purity is 0** (row P6), and stays enabled there, as darktable's does: darktable draws it as any other slider.

**Presets:** none: darktable has none for this module.

#### Sliders against darktable

Audited against darktable's `src/iop/primaries.c`, its params, `_setup_hue_slider`, `_setup_purity_slider` and `gui_init` ([README.md](README.md), Sliders against darktable). darktable's side is in its parameters' units, with the factor and offset its slider shows them by; Apertrust's is the table above, in the units shown. `its_sliders_are_darktable_s`, in `crates/tools/src/processing/primaries.rs`, holds the definition to this table, and the binding's factor and offset to darktable's.

| Sliders | darktable: range, soft range | Shown as | Digits | darktable's step, the control's | Differs |
| --- | --- | --- | --- | --- | --- |
| Red, green and blue hue | −π to π; ±`deg2radf(20)` | °, × `RAD_2_DEG` | 1 | 0.1° | No |
| Red, green and blue purity | 0.01 to 5; 0.5 to 1.5 | %, × 100 − 100 | 1 | 1 % | No |
| Tint hue | −π to π; none | °, × `RAD_2_DEG` | 1 | 1° | No |
| Tint purity | 0 to 0.99; 0 to 0.2 | %, × 100 | 1 | 0.1 % | No |

The tracks span the soft ranges: a hue's ±20°, a primary's purity −50 % to +50 %, the tint's purity 0 % to 20 %. A value typed or scripted beyond widens the track to show it, until the row is reset, as darktable's does.

The soft range also keeps a drag away from the hues that put the three primaries on one line, as darktable's does. At a purity of 0 %, red turned past +120.7° or −114.5° renders black (`docs/ports/primaries.md`, Precision), which only a typed or scripted value reaches.

### Main controls

Red, Green and Blue hue and purity (decision 152; [README](README.md#the-rules), rule 16). More (2) holds Tint hue and Tint purity.

### Invariants

A switched tool's rows (decision 32; [README.md](README.md), Rows every table has), and P6 for the tint's hue. No control's unit is Apertrust's: degrees and the percentages are darktable's own display of its parameters, and P4 holds the tool's values to darktable's parameters.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| P0 | None: the tool off, untouched or with every control kept, or turned off holding values | | The plan's instances and cache keys; the frame, on one pipeline that rgb primaries joins and leaves on the way | Instances, keys and frames as with no edit | Exact | Ramp, sweep, the small raw through the export and the viewport; every corpus raw |
| P1 | The first step | The tool on at darktable's defaults, the operation's: a control written at its default | Frame, ΔE2000 against no edit: all of it, inside the gamut and within 80 % of its saturation | darktable's behaviour: at its defaults the operation's matrix leaks red into blue and green, B + 0.0024 (R − B) and G + 0.000025 (R − G), greys untouched, as darktable's does (`docs/ports/primaries.md`, Per pixel) | Measured and reported, without a bound (decision 22) | Ramp, sweep; the chart; every corpus raw |
| P2 | Each control, moved and reset | Red hue 0°, a write at its default; red hue +10°; Green purity +25 %; Blue hue −15° with Blue purity −30 %; Tint hue 120° with Tint purity 10 %; all eight at test 0152's values as its sliders show them; each reset control by control (`ResetControl`) and by the header's reset (`ResetTool`) | The plan; the frame | Each move changes the frame; reset control by control, the tool stays on and renders as P1's; the tool's reset turns it off and renders as no edit, rgb primaries leaving the plan | Exact | Sweep; the small raw through the viewport; 90D through the viewport and the export |
| P3 | Two controls, in either order | Red hue 9.5° and Tint purity 13.4 %; Green purity +23.5 % and Blue hue 13.1° | Frame | The same whichever was set first | Exact | Sweep; 90D through the viewport and the export |
| P4 | Every control, the darktable match | The values of darktable's test 0152-rgb-primaries, the golden case `primaries`: each field × factor + offset, unrounded | The parameters the tool binds, and the kernel's inputs through the operation's `prepare` | darktable's parameters, and so the inputs the golden harness checks against darktable's render | One f32 step on a parameter and on a setting's uniform word; 2.4e-7, two f32 steps of 1, on a matrix entry; every other word exact | The case's parameters, on the CPU |
| P5 | Each control on a layer, Phase 4 | P2's moves on a full-mask layer at 100 % | Frame, inside the mask | As the same values on the background | As P2 | Sweep |
| P6 | Tint hue, while Tint purity is 0 | −180°, −33.2°, 90°, 180° | The frame's pixels, against the first step's | The same: the white moves by the tint's purity alone, so the matrix is the defaults' | Exact, the pixels; the cache keys differ, as the parameter does | Sweep |
| P7 | On at darktable's defaults | Every control's default made explicit; the tool on at its defaults, and off | The parameters bound (`check::switched_defaults`); the plan | Its defaults bind the operation's own exactly; on at its defaults rgb primaries is planned with no parameter set, darktable's new instance; off, it is not planned | Exact | The CPU, a colour raw's context and an image that is not a raw |
| P8 | Version 1's edits | Version 1 entries read from `.apxmp`, the tint's values synthetic ones under its current ids, `tint_hue` and `tint_purity`, since a version 1 tint saved under the old ids is left out (Version 2, above): Red hue +10°; Tint hue 120° and Tint purity 10 % with Green purity 0 %; Tint hue −33.2° alone; and Red purity 0 % alone, and nothing | The tool's state; the parameters bound | Those with a value off its default read on and bind what version 1 bound; the others read off, their values dropped, rgb primaries not planned | Exact | The CPU |
| P9 | Its tracks | A hue's from 0° to 180°, a primary's purity and the tint's, the hue 0°, and a purity at another hue | The stops of `painted::stops`, and the panel's snapshot | darktable's arithmetic, restated by hand: a hue's first stop the primary brought into the sRGB hull and 0.4 towards white; a purity's first near white and the stops from a fifth of the range on one colour, the primary; a purity's last stop following its hue | 0.03 a channel, the Bradford adaptation's | None, the colours' own maths |

P4 is how the tool matches darktable. The golden case checks the operation against darktable-cli at the case's settings, a ΔE2000 mean of 0.0000, max 0.0002 (`docs/ports/primaries.md`), and P4 holds the tool's controls set to those settings to bind those parameters.

Its first step, P1, is the operation's own behaviour at its defaults, which the port matched to darktable's render of them within a mean ΔE2000 of 0.0000, max 0.0002, a local check (`docs/ports/primaries.md`, Per pixel).

### Results

Measured on the Apple M4 (Metal) by `crates/tools/tests/primaries.rs`. The synthetic rows and P4 run on CI's software GPUs too; the corpus rows run with `APERTRUST_RAW_CORPUS` and the chart's with `APERTRUST_TEST_IMAGES`, both `#[ignore]`d.

| Row | Result |
| --- | --- |
| P0 | Holds, exactly. Frames byte-identical to no edit, the tool off and untouched or with every control kept, or turned off holding values, on the ramp and the sweep, and on the small raw through the export and the viewport, each on one pipeline that rgb primaries joins and leaves on the way. On all 31 corpus raws the pipeline takes, the same instances and cache keys as no edit |
| P1 | Greys stay where they were; colours with far more red than blue move a little, as darktable's first step moves them (below) |
| P2 | Holds, exactly, on the sweep and on the small raw through the viewport, and on the 90D through the viewport and the export: every move changes the frame, a write at the default among them; reset control by control, the tool renders as on at darktable's defaults; the tool's reset renders as no edit |
| P3 | Holds, exactly, on the sweep and on the 90D through the viewport and the export |
| P4 | Holds: six of the eight parameters exactly, two one f32 step off (below) |
| P6 | Holds, exactly, at each of the four hues |
| P7 | Holds |
| P8 | Holds, exactly, the tint under its current ids; an edit saved as `achromatic_tint_hue` or `achromatic_tint_purity` leaves them out with a warning, as no migration renames them (decision 136) |
| P9 | Holds (`painted::tests`; the panel's snapshot, `primaries_paints_its_tracks_and_a_purity_follows_its_hue`) |

P1's ΔE2000 against P0:

| Image | Mean | Max | Notes |
| --- | --- | --- | --- |
| Ramp | 0.0000 | | the defaults' matrix keeps every row's sum at 1 |
| Sweep | 0.0177 | 0.571 | none over 1.0 |
| Sweep, inside the gamut | 0.0153 | 0.570 | |
| Sweep, within 80 % of the gamut's saturation | 0.0110 | 0.179 | |
| Chart | 0.0253 | 0.380 | none over 1.0 |
| The 31 corpus raws | 0.0078 (Fujifilm X100VI) to 0.0675 (Nikon D5100) | 0.659, the largest, on the Nikon Z 9 | no pixel over 1.0 |

P4 in detail: six of the eight parameters bind darktable's exactly. The tint's hue and red's purity, set to 33.200005° and −15.699997 %, bind one f32 step from darktable's, from the f32 round trip of field to control and back. That is acceptable, since darktable's own slider rounds a value to its displayed grid. The kernel's matrix is within 2.2e-8 of the golden case's in every entry, the settings' words within one step, every other word the same.

### In the panel

- **No tabs and no group labels:** darktable's eight sliders, one under another, in its order.
- **Tracks** are painted as darktable paints them, filled from 0 ([Design choices](#design-choices)):
  - a hue's in the colours its primary turns through;
  - the tint's from red's direction;
  - a purity's from white to its primary at the hue set, so it changes as that hue moves.
- **Values** show one decimal with their unit, in the language's number format: "+9.5°", "−15.7%". A slider whose range spans zero is signed, as darktable's is, zero included: "+0.0°".
- **Keyboard:** every row is a `SliderRow`, stepping by darktable's step, Shift ten steps and Ctrl a tenth, Option on the Mac. A step is never less than 0.1, the decimal shown, as darktable's `min_visible`. The step grows as a widened track's span does, as darktable's zoom step makes it. The value is rounded to the decimal shown before it is sent.
- **While closed** the section shows its title and buttons; its presets button opens its presets ([gui.md](../gui.md#a-tools-presets)), and its options hold Reset, Copy Settings and Paste Settings, then the layout's items.

### Gaps

What darktable's page has or does that the panel does not yet:

1. **Hues past ±180°,** across the renderer. darktable wraps a hue outside ±180° back onto the turn: a typed value, and the tint's hue's key and scroll steps, since its slider spans the whole turn. Apertrust's slider rows clamp a value to the range's end.

### Design choices

- **Control ids:** the labels' English words in snake_case (decision 136): darktable's parameter names, but for the tint's, `tint_hue` and `tint_purity`, bound to `achromatic_tint_hue` and `achromatic_tint_purity`.
- **Units:** stored as shown, with darktable's slider factor and offset, the binding converting back in f32 as darktable's slider does.
- **Ranges:** darktable's hard ranges in the units shown, so every value darktable's sliders take when typed fits.
- **Steps and decimals:** darktable's: its computed steps over the soft ranges, and one decimal.
- **Tracks:** darktable's, `_paint_hue_slider` and `_paint_purity_slider`. They have 20 stops across the control's whole range, whatever part its soft range shows of it, as the baseline cuts them.
  - A hue's stops are the primary rotated by the value at each stop, brought into the sRGB hull and 0.4 towards white.
  - A purity's stops run from white to the primary at the hue's current value, `min(low + stop × range, 1)` in the parameter's units, over a fifth of the range for the tint's.
  - The colours are the working profile's, linear Rec2020, to sRGB, taken as the display, as the pickers' patches and the lightness ramp are. A wide-gamut display's profile is not used.
  - They are opaque, as the lightness ramp's, where darktable draws them at 0.4 opacity.
  - The filled part is drawn over them as other painted tracks' is.
- **Row ids:** P, for Primaries; C is Colour Calibration's.
- **Row P6:** that the tint's hue changes nothing while its purity is 0, measured exactly.
- **The files' names:** by the tool's English name, `primaries.rs` and this page, `primaries.md`, as the operation's `primaries` is (the `tool-bindings` skill).
