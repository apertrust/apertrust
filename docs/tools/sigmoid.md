# Sigmoid

## In short

Sigmoid is the Sigmoid method of Dynamic Range, the tool `dynamic_range`. Its method `sigmoid` is the first on the tool's Method row, the simplest, before AgX (decision 142; [README.md](README.md#tone-mappers)). It is darktable's sigmoid in the first pass (decision 2). The person uses it to map the scene's light to the display with a smooth curve. It is a darktable method with a page of Apertrust's own (decisions 131 and 146): AgX's two tabs, Tones and Colours, so a switch of method reads the same. Its words are AgX's wherever the two mean the same ([agx.md](agx.md)), and its processing and stored values are darktable's.

A new photo starts on Sigmoid: it is the Default tone mapper's default (`engine.tone_mapper`, decision 142), as darktable's reference release's workflow is scene-referred (sigmoid).

The method drives one operation, `sigmoid` ([../ports/sigmoid.md](../ports/sigmoid.md)), and owns all 14 of its parameters, each with its control. Its defaults are the operation's, darktable's new instance, which is also its scene-referred default. So an untouched method sets nothing.

### The page and its controls

The page sits under the Method row, in two tabs, `sigmoid_tones` and `sigmoid_colours`. The tab selected stays across a switch of method. Ids are the English label in snake_case under the prefix `sigmoid_` (decisions 136 and 142). The operation's parameters keep darktable's names.

| Tab, group | Control id | Label | Range | Default | Parameter owned |
| --- | --- | --- | --- | --- | --- |
| Tones | `sigmoid_contrast` | Contrast | 0.1 to 10, soft 0.7 to 3 | 1.5 | `middle_grey_contrast` |
| Tones | `sigmoid_contrast_balance` | Contrast balance | −1 to 1 | 0 | `contrast_skewness` |
| Tones, Output | `sigmoid_output_white` | Output white | 20 to 1600 %, soft 50 to 100 % | 100 % | `display_white_target` |
| Tones, Output | `sigmoid_output_black` | Output black | 0 to 15 %, soft 0 to 1 % | 0.0152 % | `display_black_target` |
| Colours | `sigmoid_bright_colours` | Bright colours: Fade to white, Keep colour | two options | Fade to white | `color_processing` |
| Colours | `sigmoid_keep_hues` | Keep hues | 0 to 100 % | 100 % | `hue_preservation` |
| Colours | `sigmoid_<colour>_fade` | Red, Green and Blue fade | 0 to 99 %, soft 0 to 50 % | 0 % | `red_inset`, `green_inset`, `blue_inset` |
| Colours | `sigmoid_<colour>_hue_shift` | Red, Green and Blue hue shift | ±22.9° | 0° | `red_rotation`, `green_rotation`, `blue_rotation` |
| Colours | `sigmoid_restore` | Restore | 0 to 100 % | 0 % | `purity` |
| Colours | `sigmoid_base_primaries` | Base primaries: Working profile, Rec2020, Display P3, Adobe RGB (compatible), sRGB | five options | Working profile | `base_primaries` |

- **Tones** starts with the read-only strip of the curve over the photo's light ([The strip](#the-strip)), then Contrast, Contrast balance and Output, a closed group (`sigmoid_output`).
- **Colours** shows Bright colours first. Keep hues, the per-colour rows, Restore and Base primaries show only with Fade to white, where darktable's `gui_changed` shows them. Under Keep colour, Colours shows Bright colours alone. Their values are kept while hidden.
- **The tracks** of the fades and hue shifts are painted as AgX's same sliders are (`Track::AgxPurity` and `Track::AgxHue`), where darktable paints one stop of the colour.
- **Presets:** darktable's four, Neutral grey, ACES 100-nit like, Reinhard and Smooth, under the Sigmoid heading of the presets pull-down. Its scene-referred default is the method's defaults ([Presets](#presets)).
- **Main controls:** the Method row and Contrast. More (4) holds the curve's strip, Contrast balance, Output and the Colours tab (decision 152).

### Rules a change keeps

- **The method's controls bind only while Method holds Sigmoid.** The page shows Sigmoid's rows alone, `bind` binds Sigmoid's controls alone, and the plan runs `sigmoid` with `agx` left out. AgX's values wait in the edit for a switch back.
- **An untouched method sets nothing.** At the defaults `bind` returns nothing, and with Sigmoid chosen the plan runs `sigmoid` at its defaults (rows S0 and S9 of the [invariants](#invariants)).
- **The tool's values match darktable's.** S4 holds the golden cases' values and each range's ends to darktable's parameters bit for bit, and S8 holds the sliders to darktable's ranges, steps and digits.
- **The strip draws the operation's curve.** It uses the curve the operation's setup gives the kernel (`apertrust-color`'s `sigmoid_curve::Curve`, decision 125), so the two cannot differ. It stores nothing and sends nothing.
- **One owner per parameter.** All 14 belong to this method (decisions 4, 28 and 29).
- **Background only** until layers come (row S3, decision 33).
- **No Fit to photo:** darktable has none, since Contrast sets the range the curve takes. Auto adjust leaves Dynamic Range as it is while Sigmoid is the method (decision 143).

### Built and planned

- **Built:** the controls, the page, the mapping table (`sigmoid::MAPPING`, decision 51), the words, darktable's presets and the read-only strip of the curve.
- **Planned:** darktable's edits choosing the method: an edit with darktable's sigmoid on imports with Method at Sigmoid (decision 142; [Gaps](#gaps)).

### Where the code and tests are

- `crates/tools/src/processing/dynamic_range/sigmoid.rs`: the controls, page, mapping table and words, joined into Dynamic Range's definition (`dynamic_range.rs`).
- `crates/tools/src/processing/dynamic_range/sigmoid/tests.rs`: rows S0 to S8, one test each, such as `s8_its_sliders_are_darktable_s`.
- `crates/tools/tests/sigmoid.rs`: the rendered rows S9 to S11.
- `crates/app/src/tests/sigmoid_page.rs`: the frame tests of the page.
- `crates/ui`'s `SigmoidCurve` (`components/sigmoid_curve.rs`) draws the strip beside `AgxCurve`, sharing `components/strip.rs`.
- The operation: `crates/op/sigmoid`, specified in [../ports/sigmoid.md](../ports/sigmoid.md).

### Checking a change

- `cargo test -p apertrust-tools --test sigmoid` runs the rendered rows S9 to S11, and `cargo test -p apertrust-tools sigmoid` the binding rows S0 to S8 on the CPU. The rendered rows run on any GPU, software ones included.
- `cargo run --release -p apertrust-golden -- run sigmoid` checks the operation against darktable-cli. The golden cases include `sigmoid`, `sigmoid-no-hue-preservation`, `sigmoid-default`, `sigmoid-rgb-ratio` and `sigmoid-primaries`.
- The strip's tests are listed under [The strip](#the-strip). `apertrust-golden`'s GPU tests hold `apertrust-color`'s curve to the kernel's greys (`the_shared_curve_is_the_kernels`).

## Details

### Status

The Sigmoid method of Dynamic Range, the tool `dynamic_range`, its method `sigmoid` the first on the tool's Method row, the simplest, before AgX (decision 142; [README.md](README.md#tone-mappers)). It is darktable's sigmoid in the first pass (decision 2), a darktable method with a page of Apertrust's own (decisions 131 and 146): AgX's two tabs, Tones and Colours, so a switch of method reads the same, its words AgX's wherever the two mean the same ([agx.md](agx.md)), its processing and stored values darktable's. A new photo starts on it: it is the Default tone mapper's default (`engine.tone_mapper`, decision 142), as darktable's reference release's workflow is scene-referred (sigmoid).

It drives one operation, `sigmoid` ([../ports/sigmoid.md](../ports/sigmoid.md)), and owns all 14 of its parameters, each with its control. Its defaults are the operation's, darktable's new instance, which is also its scene-referred default, so an untouched method sets nothing.

**Status:** built. Its controls, page, mapping table and words are in `crates/tools/src/processing/dynamic_range/sigmoid.rs`, joined into Dynamic Range's definition (`dynamic_range.rs`), the tests beside them in `sigmoid/tests.rs`. The Method row's `sigmoid` option chooses it (decision 142): the page shows Sigmoid's rows alone while Method holds it, `bind` binds Sigmoid's controls alone, and the plan runs `sigmoid` with `agx` left out; AgX's values wait in the edit for a switch back. darktable's presets are in the pull-down under Sigmoid's heading. The frame tests are in `crates/app/src/tests/sigmoid_page.rs`, the rendered rows in `crates/tools/tests/sigmoid.rs`. The read-only strip of its curve is built ([The strip](#the-strip)). darktable's edits choosing the method are planned (decision 142).

### The page

The board's (decision 146), under the Method row, AgX's two tabs (`sigmoid_tones`, `sigmoid_colours`), the tab selected staying across a switch of method. Each tab's tooltip gives darktable's words: contrast, skew and display luminance for Tones; color processing, preserve hue and primaries for Colours.

**Tones,** top to bottom:

1. **The read-only strip:** the curve the operation renders, over the photo's light ([The strip](#the-strip)).
2. **Contrast.**
3. **Contrast balance.**
4. **Output** (`sigmoid_output`), closed at first: Output white, Output black.

**Colours,** top to bottom:

1. **Bright colours:** Fade to white, the default, or Keep colour.
2. With Fade to white only, with no group to open: **Keep hues;** Red fade, Red hue shift, Green fade, Green hue shift, Blue fade, Blue hue shift; **Restore;** **Base primaries** last.

Keep hues and the per-colour rows show where darktable's `gui_changed` shows preserve hue and the primaries section: for per channel alone, since RGB ratio reads neither. Under Keep colour, Colours shows Bright colours alone. Their values are kept while hidden.

The fades and hue shifts are painted as AgX's same sliders are ([agx.md](agx.md)). This departs from darktable's one stop of the colour (`SETUP_COLOR_COMBO`):

- Each fade is a ramp of its colour's purity, full at no fade and none at the soft range's end (`Track::AgxPurity` with `attenuate`).
- Each hue shift is a ramp of its colour's hue from −60° to +60° (`Track::AgxHue`, not reversed).

Sigmoid's inset and rotation move the primary as AgX's do (`dt_rotate_and_scale_primary`, the same in `sigmoid.c` and `agx.c`), so each ramp runs the way its value moves the colour.

#### The strip

The read-only strip at the top of Tones (`Widget::SigmoidCurve`) is Apertrust's own: darktable draws no graph for sigmoid. It is a `Row::Custom` naming no control, so it stores nothing and sends nothing. It shows what Contrast and Contrast balance do to the highlights and shadows, which darktable's page leaves to the eye.

It is AgX's strip ([agx.md](agx.md#the-strip)) for Sigmoid's curve: the same box, centre cross, histogram and line, with no labels and no dots. The design system's `SigmoidCurve` (`components/sigmoid_curve.rs`) draws it beside `AgxCurve` (`components/agx_curve.rs`). The two share the box, cross, histogram and line (`components/strip.rs`).

| What | How |
| --- | --- |
| The axis | −8 to +8 EV around middle grey, left to right (`apertrust-color`'s `sigmoid_curve::STRIP_EV`); the output from the foot to the top, 0 to the display's white |
| The curve | `apertrust-color`'s `sigmoid_curve::Curve`, the one the operation's setup gives the kernel (decision 125), from Contrast, Contrast balance, Output white and Output black, encoded by sRGB's transfer function, as a display shows it, sampled at 201 points. Output white is the curve's limit, so above 100 % the curve can leave the top of the box |
| The cross | AgX's centre cross, a horizontal and a vertical hairline in the `divider` colour; middle grey falls halfway across, on its vertical line |
| The photo's light | Behind the curve, the operation's `sigmoid_input_histogram` readout, filled in the graphs' histogram colour as AgX's; none until the engine has measured it |
| Input | None: no marks to drag, no click or focus. Its row has a tooltip saying what it shows, and to screen readers its name (`sigmoid-curve-tip` and `sigmoid-curve-name` in the four `ui.ftl`) |

The app asks the tool for the curve, `ProcessingTool::grey_strip`, from the values shown, a change pending included, so it redraws as Contrast or Output moves; Dynamic Range gives none while the method is AgX.

**The photo's light** is what the curve reads of each pixel: the operation's `sigmoid_input_histogram` readout (decision 19; [engine.md](../engine.md#readouts)), which Dynamic Range declares beside AgX's `input_histogram` and draws while Sigmoid is the method (`ProcessingTool::drawn_readout`); the app asks for it while the page shows and the section is open.

- **What it counts:** three counts a pixel either way.
  - With Fade to white, each channel of the rendering space, in the inset and rotated primaries the curve maps each channel in.
  - With Keep colour, the channels' mean, which the curve maps, counted three times.
  - Each is log-encoded on the strip's axis, `(log2(v / 0.1845) + 8) / 16`, held to 0 to 1.
- **Its bins:** 256 over the axis, the first and the last holding what lies beyond −8 and +8 EV.
- **When it is counted:** in the viewport, after the operation, when its key moves: the primaries before the curve, Base primaries, Bright colours, or anything upstream. The curve, Keep hues and Restore leave it, so a drag of Contrast redraws the curve over the same histogram.

The strip's tests:

- The curve it draws equals the operation's curve, encoded, at 181 inputs and four settings, middle grey halfway across (`the_strip_draws_the_curve_the_operation_renders`).
- It follows the four controls the curve reads and no other (`the_strip_follows_the_curve_s_controls_and_no_others`).
- `apertrust-color`'s curve equals the kernel's greys at 64 settings of Contrast, Contrast balance and Output, in both processings (`the_shared_curve_is_the_kernels`, `apertrust-golden`'s GPU tests).
- Its readout is Sigmoid's, declared and decoded on the strip's axis (`the_strip_s_histogram_is_sigmoid_s_readout_on_the_strip_s_axis`). It counts greys of known exposures each in its bin, in both processings and over sRGB's primaries, its key left by the curve (`pipeline/readouts/tests/sigmoid_input_histogram.rs`).
- The page's first row is redrawn as Contrast and Output white move, and not as Keep hues does, through the app's frame (`the_strip_is_first_and_follows_the_curve_s_controls`).
- The photo's light is behind it once Sigmoid's reading comes, never AgX's (`sigmoid_s_strip_draws_the_photo_s_light_behind_its_curve`).
- It is asked for under Sigmoid (`dynamic_range_asks_for_sigmoid_s_readout_under_sigmoid`).
- It is photographed in each theme, alone and over the light (`sigmoid-curve-dark`, `-light`, `sigmoid-curve-histogram-dark`, `-light`, and in the gallery).

### Controls

Each control is one `sigmoid` parameter, shown as darktable's slider shows it, through the method's mapping table (`sigmoid::MAPPING`, decision 51):

- A fade or Restore is the parameter times 100.
- A hue shift is in degrees, the parameter times darktable's f32 `RAD_2_DEG` (`Map::Factor`).
- The rest are as darktable stores them.

The id is the English label's in snake_case under the prefix `sigmoid_` (decisions 136 and 142). The operation's parameters keep darktable's names.

| Tab, group | Control (id) | darktable's label | Parameter | Shown as | Range | Step | Decimals | Default | Shows |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Tones | Contrast (`sigmoid_contrast`) | Contrast | `middle_grey_contrast` | × 1 | 0.1 to 10, soft 0.7 to 3 | 0.01 | 3 | 1.5 | Always |
| | Contrast balance (`sigmoid_contrast_balance`) | Skew | `contrast_skewness` | × 1 | −1 to 1 | 0.01 | 2 | 0 | Always |
| Colours | Bright colours (`sigmoid_bright_colours`): Fade to white (`fade_to_white`), Keep colour (`keep_colour`) | Color processing: per channel, RGB ratio | `color_processing` | 0, 1 | | | | Fade to white | Always |
| | Keep hues (`sigmoid_keep_hues`) | Preserve hue | `hue_preservation` | %, × 1 | 0 to 100 % | 1 % | 2 | 100 % | With Fade to white |
| | Red fade, Green fade, Blue fade (`sigmoid_<colour>_fade`) | Red attenuation (green, blue) | `red_inset`, `green_inset`, `blue_inset` | %, × 100 | 0 to 99 %, soft 0 to 50 % | 0.5 % | 1 | 0 % | With Fade to white |
| | Red hue shift, Green hue shift, Blue hue shift (`sigmoid_<colour>_hue_shift`) | Red rotation (green, blue) | `red_rotation`, `green_rotation`, `blue_rotation` | °, × `RAD_2_DEG` | ±22.9° (±0.4 rad) | 0.1° | 1 | 0° | With Fade to white |
| | Restore (`sigmoid_restore`) | Recover purity | `purity` | %, × 100 | 0 to 100 % | 1 % | 0 | 0 % | With Fade to white |
| | Base primaries (`sigmoid_base_primaries`): Working profile, Rec2020, Display P3, Adobe RGB (compatible), sRGB | Base primaries | `base_primaries` | 0 to 4 | | | | Working profile | With Fade to white |
| Tones, *Output* (`sigmoid_output`), collapsible | Output white (`sigmoid_output_white`) | Target white | `display_white_target` | %, × 1 | 20 to 1600 %, soft 50 to 100 % | 0.5 % | 2 | 100 % | Always |
| | Output black (`sigmoid_output_black`) | Target black | `display_black_target` | %, × 1 | 0 to 15 %, soft 0 to 1 % | 0.01 % | 4 | 0.0152 % | Always |

Some stored values are reached by no f32 number shown by its factor: about one fraction in six and one rotation in eleven on a grid of 1e-4. Such a value comes back one f32 step off, the nearest the slider can show (`mapping::shown`). darktable's own slider could not write it either. Of darktable's presets only smooth's blue rotation, `deg2radf(−3)`, is one.

#### Sliders against darktable

Audited against darktable's `src/iop/sigmoid.c` at the reference release, its params and `gui_init`. `s8_its_sliders_are_darktable_s` holds the definition to this table.

| Slider | darktable: range, soft range | Shown as | Digits | Step | Differs |
| --- | --- | --- | --- | --- | --- |
| Contrast (contrast) | 0.1 to 10; 0.7 to 3 | × 1 | 3, `gui_init` | 0.01 | No |
| Contrast balance (skew) | −1 to 1; none | × 1 | 2, from params | 0.01 | No |
| Keep hues (preserve hue) | 0 to 100; none | %, × 1 | 2, from params | 1 % | No |
| Fades (attenuations) | 0 to 0.99; 0 to 0.5 | %, × 100 | 1, `gui_init` | 0.5 % | No |
| Hue shifts (rotations) | ±0.4; none | °, × `RAD_2_DEG` | 1, `gui_init` | 0.1° | No |
| Restore (recover purity) | 0 to 1; none | %, × 100 | 0, `gui_init` | 1 % | No |
| Output white (target white) | 20 to 1600; 50 to 100 | %, × 1 | 2, from params | 0.5 % | No |
| Output black (target black) | 0 to 15; 0 to 1 | %, × 1 | 4, `gui_init` | 0.01 % | No |

#### Presets

darktable's `init_presets` at the reference release, each written on zeroed params, so every parameter it leaves alone is 0, and each setting every Sigmoid control (decision 106) and Method at Sigmoid. Its scene-referred default is left out: the method's defaults already are it.

| Preset | Contrast | Contrast balance | Bright colours | Keep hues | The per-colour rows | Output white, black |
| --- | --- | --- | --- | --- | --- | --- |
| Neutral grey (neutral gray) | 1.22 | 0.65 | Fade to white | 100 % | 0, Working profile | 100 %, 0.0152 % |
| ACES 100-nit like | 1.6 | −0.2 | Fade to white | 0 % | 0, Working profile | 100 %, 0.0152 % |
| Reinhard | 1.0 | 0 | Keep colour | 0 % | 0, Working profile | 100 %, 0.0152 % |
| Smooth | 1.5 | −0.2 | Fade to white | 0 % | fades 10, 10 and 15 %, hue shifts +2°, −1° and −3°, Restore 0 %, Rec2020 | 100 %, 0.0152 % |

Their files are `data/presets/dynamic_range/sigmoid-<id>.appreset`, written from darktable's presets by the app's test with `APERTRUST_BLESS=1`; their names, `preset-dynamic_range-sigmoid-<id>`, are "Sigmoid | Neutral grey" and the rest, listed under the Sigmoid heading, in four languages, darktable's translations where it has them.

### Main controls

Dynamic Range's main controls (decision 152; [README](README.md#the-rules), rule 16): the Method row, always one, and, for Sigmoid, Contrast. With Main controls first on, Sigmoid's Tones shows those alone and its tab bar goes, Colours hidden: More (4) holds the curve's strip, Contrast balance, Output and the Colours tab.

### Invariants

The rows every first-pass table has (decision 22; [README.md](README.md), Rows every table has), S0 to S8 at the binding: every one of them a test in `sigmoid/tests.rs`, named by its row, S6's ramps painted by `painted::agx_stops`, tested with AgX's. The rows that render, S9 to S11, choose the method first and run in `crates/tools/tests/sigmoid.rs` on CI's software GPUs.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| S0 | None: every control at its default, written there or not | | `bind`; darktable's defaults through `unbind` | `bind` returns nothing; darktable's new instance gives the definition's defaults | Exact | CPU |
| S1 | Each moved, then back | Contrast 2.2, Contrast balance +0.4, Bright colours Keep colour, Keep hues 0 %, Red fade 10 %, Green hue shift −1°, Restore 40 %, Base primaries sRGB, Output white 92 %, Output black 2.5 %; each back to its default | `bind` | Each sets its own parameter alone, through its factor; back, nothing | Exact | CPU |
| S2 | Order | Contrast, Blue fade, Base primaries and Output black, set forwards and backwards | `bind` | The same settings | Exact | CPU |
| S3 | On a layer | | The definition | Background only until layers come (decision 33) | Exact | CPU |
| S4 | The darktable match | The `sigmoid-primaries` and `sigmoid-rgb-ratio` cases' values, each range's ends | `unbind`, then `bind` (`check::round_trip`) | darktable's parameters bit for bit, every parameter read | Exact | CPU |
| S5 | What shows when | Bright colours | The definition's rows | Keep hues and the per-colour rows follow Bright colours at Fade to white alone; nothing else follows it | Exact | CPU |
| S6 | The per-colour tracks | | The definition's rows | Each fade on its primary's purity ramp, attenuating, and each hue shift on its primary's hue ramp, not reversed, both unfilled, as AgX's fades and hue shifts; nothing else painted | Exact | CPU |
| S7 | darktable's presets | Neutral grey, ACES 100-nit like, Reinhard and Smooth, as `init_presets` writes them | `unbind`, then `bind` | The controls the presets table gives; darktable's parameters back bit for bit, but smooth's blue rotation, which no degree shown reaches, one f32 step off | Exact, or one f32 step | CPU |
| S8 | The sliders | | The definition against darktable's `gui_init` | [Sliders against darktable](#sliders-against-darktable), each factor its mapping row's | Exact | CPU |
| S9 | At the defaults, chosen | Method Sigmoid | The plan's instances; the frame | `sigmoid` planned at its defaults, darktable's scene-referred default, and `agx` left out: the frame `sigmoid`'s at its defaults set directly | Exact | The sweep and the small raw through the export |
| S10 | Moved and reset, chosen | As S1, Restore with Red fade, since at no fade it has nothing to restore; each reset by `ResetControl` | The frame | Each move changes the frame; each reset renders as S9 | Exact | The sweep through the export; the small raw through the viewport |
| S11 | Order, chosen | Contrast with Blue fade, Base primaries with Output black | The frame | The same, whichever was set first | Exact | The sweep |

### Results

Measured on Linux (x86_64) by `cargo test -p apertrust-tools`, on the CPU, and S9 to S11 on the Radeon 780M (Vulkan); CI runs them on its software GPUs.

| Row | Result |
| --- | --- |
| S0 | Holds, exactly |
| S1 | Holds, exactly, for all ten moves |
| S2 | Holds, exactly |
| S3 | Holds: the definition works on the background only |
| S4 | Holds: both cases' values and each range's ends come back bit for bit |
| S5 | Holds |
| S6 | Holds: each fade `AgxPurity` attenuating, each hue shift `AgxHue` not reversed, of its primary, both unfilled |
| S7 | Holds: every preset's controls, and every parameter back bit for bit but smooth's blue rotation, −0.05235988 rad back as −0.052359875, one f32 step |
| S8 | Holds: no difference |
| S9 | Holds, exactly, on the sweep and the small raw: `sigmoid` planned with nothing set, no `agx` |
| S10 | Holds, exactly, for all nine moves on the sweep and the small raw |
| S11 | Holds, exactly |

### Gaps

1. **darktable's edits choosing the method** (decision 142, planned): an edit with darktable's sigmoid on imports with Method at Sigmoid.

### Deliberate differences

- **Its page** (decision 146): the names, tabs, group and row order above, Output white before Output black, Base primaries last on Colours. The parameters, ranges, soft ranges, digits, defaults and processing are darktable's.
- **The read-only strip** (decision 146; [The strip](#the-strip)): darktable draws no graph for sigmoid; the strip draws its curve over the photo's light.
- **The per-colour tracks** (decision 146): AgX's painted ramps of purity and hue, where darktable paints one stop of the colour.
- **No Fit to photo:** darktable has none, since Contrast sets the range the curve takes. Auto adjust leaves Dynamic Range as it is while Sigmoid is the method (decision 143).
