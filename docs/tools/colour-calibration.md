# Colour calibration

Tool `colour_calibration`, version 2. Background only. Its auto adjust is its picker read once over its default area ([Auto adjust](#auto-adjust)).

Its header's tooltip says what it is for (`tool-colour_calibration-description`, [gui.md](../gui.md#the-headers-tooltip)): "Sets the colour of the light, mixes the colour channels, or turns the photo black and white as film would. Reach for it to remove a colour cast."

It is darktable's color calibration with its page in two tabs, Adaptation and Mixer, in place of its seven (decision 27; [README.md](README.md), Colour calibration), over the processing of darktable's master at 19b8bd7bcd, ahead of 5.8.0's tag: it follows White balance's light unless a light is chosen here (From White balance, its default on a colour raw). Its Adaptation tab's page, darktable's CAT tab, becomes Apertrust's own with the page over darktable 5.8 ([The page over darktable 5.8](#the-page-over-darktable-58), planned). It owns every parameter of its operation, `channelmixerrgb` (working 28.5, `docs/ports/channelmixerrgb.md`). It covers the light the photo is adapted for, a channel mix, a camera calibration's matrix and a black and white conversion. The raw-stage white balance is White balance's ([white-balance.md](white-balance.md)), as in darktable.

Every colour raw runs the operation (decision 27), so the tool adds none. It has no first step, and at its defaults it sets nothing and leaves the plan, the cache keys and the frame as they were.

**Status:** built, its two tabs, in `crates/tools/src/processing/colour_calibration.rs`. It is in `TOOLS` after Exposure. The app draws it from its definition (`docs/gui.md`, Tool panels from definitions). Its tab is the Complete workspace's Adjust, after White balance and before Exposure (decision 38).

- As shot is darktable master's `reload_defaults`: From White balance where the camera's light resolves, unsnapped ([As shot](#as-shot)).
- The adaptation is unavailable while as shot in camera or From White balance is chosen, through `ProcessingTool::available` of the values (decision 30).
- Its picker, `light`, on the Adaptation tab's readout row beside the CCT and the light's colour, is darktable's `_auto_set_illuminant` in correction mode, toward the Picker group's Target, with a `reference` picker beside it that measures as darktable's measure mode does; the group's settings live and kept in settings ([The picker](#the-picker), [The Picker group](#the-picker-group); decisions 27 and 79).
- Its auto adjust is built ([Auto adjust](#auto-adjust); decision 143): C9 is the session's, in `crates/engine/src/session/tests/auto_adjust.rs`.
- Every other row below is a test in `crates/tools/tests/colour_calibration.rs`; [Results](#results) gives what they measured.
- Every row is exact or darktable's own match. One proposed bound is open (decision 30): C5's on the hue, which fails at low chroma.
- The [design choices](#design-choices) are settled. Measures and test images are in [README.md](README.md).

## Controls

Each control is darktable's parameter as it is:

- **No transfer function,** darktable's hard range and darktable's default, which is the operation's for the photo. On a colour raw that is CAT16 and As shot, From White balance ([below](#as-shot)), and the identity mixer, every weight 0, no normalisation, which `Operation::defaults` never changes.
- **darktable's soft range,** the span its track shows, and darktable's step, what `dt_bauhaus_slider_get_step` gives over the soft range: 0.01 for every mixer slider, with darktable's three decimals there ([Sliders against darktable](#sliders-against-darktable)).
- **Two content tabs,** Adaptation and Mixer, in place of darktable's seven notebook pages. Adaptation, id `adaptation`, is darktable's CAT tab. Mixer, id `mixer`, holds darktable's R, G, B, Colourfulness, Brightness and Grey tabs as six collapsible groups, Red, Green, Blue, Colourfulness, Brightness and Black & white, ids `red`, `green`, `blue`, `colourfulness`, `brightness` and `black_and_white`, in darktable's order, closed at first, each open or closed as the app keeps it, with a dot while closed and any of its controls set, and darktable's four rows each. The colour checker's group sits last on the Adaptation tab, where darktable draws its section under the notebook, below every page.
- **A choice's options are darktable's labels.** Their ids, which edits and scripts write, are Method's `best`, `classic`, `original`, `simple`, `none`; Light's `no_correction`, `tungsten`, `daylight`, `equal_energy`, `fluorescent`, `led`, `black_body`, `custom`, `as_shot`, `from_white_balance`; the F sources' `f1` to `f12`; the LED sources' `b1` to `b5`, `bh1`, `rgb1`, `v1`, `v2`.

| Tab: group | Control | Parameter | Kind and range | Default |
| --- | --- | --- | --- | --- |
| Adaptation | `light`: Light | `illuminant` | Choice: No correction (D50), Tungsten, Daylight, Equal energy, Fluorescent, LED (LED light), Black body, Custom, As shot, From White balance (darktable's same as pipeline (D50), A (incandescent), D (daylight), E (equi-energy), F (fluorescent), Planckian (black body), custom, as shot in camera, and master's "from the white balance module"), darktable's ten (the detection modes, compiled out, are not listed), all ported, bound by darktable's values, as shot in camera's 10 and From White balance's 11; darktable lists the last two on a colour raw only (`reload_defaults`), Apertrust on every photo until a choice's options can follow the photo; hidden with adaptation none | As shot: From White balance where the camera's own light resolves, else custom, D or Planckian as `_check_if_close_to_daylight` describes darktable's stored 0.333, 0.333 |
| Adaptation | The readout row: the CCT, the illuminant's colour and the picker, on one line, under Light: the colour a square before the text, the picker at the end | None: computed from the values (`ProcessingTool::readout`, `_update_approx_cct`: "≈ N K (daylight)", "≈ N K (black body)" or "≈ N K, no exact match", or "No kelvin fits this light" (darktable's "CCT: N K" with daylight, black body or invalid, or "CCT: undefined"), each with darktable's tooltip, its option names changed; the swatch `illuminant_xy_to_RGB`) | A line row (`Row::Line`) with a readout and the `light` picker at its end; hidden with adaptation none | — |
| Adaptation | `fluorescent_type`: Fluorescent type | `illum_fluo` | Choice: F1 (Daylight 6430 K) – medium CRI to F12 (Tuned RGB 3000 K) – low CRI, darktable's twelve labels; shown for Fluorescent | F3 |
| Adaptation | `led_type`: LED type | `illum_led` | Choice: B1 (Blue 2733 K) to B5, BH1, RGB1, V1 (Violet 2724 K), V2, darktable's nine, with darktable's table (V1's entry, which looks wrong against CIE 015:2018, kept under the mirror rule); shown for LED | B5 |
| Adaptation | `temperature`: Temperature | `temperature` | Number, 1667 to 25000 K, the track over 3000 to 7000, 0 decimals, stepping by 1 mired, as darktable master's, on the temperature track White balance's Temperature has; shown for Daylight and Black body | The light's correlated colour temperature |
| Adaptation | `hue`, `chroma`: Hue, Chroma, coordinates of the view `hue_chroma` of `x` and `y` | — | Hue 0 to 360°, no soft range, 1 decimal, step 1, on the hue track with no fill; chroma 0 to 300 %, the track over 0 to 100, 1 decimal, step 1, a saturation track, drawn plain until the design system draws one; shown for custom | As shot's |
| Adaptation | `x`, `y`: no rows of their own, the view shows them | `x`, `y` | Number: x −0.1 to 1.2 and y 0.0001 to 2, the operation's, widened to hold every hue and chroma (decision 27) | The camera's own light, at its as-shot coefficients |
| Adaptation | `method`: Method, after the light's rows | `adaptation` | Choice: Best (CAT16), Classic (Bradford), Original (Bradford), Simple (XYZ), None (darktable's CAT16 (CIECAM16), linear Bradford (ICC v4), non-linear Bradford, XYZ, none (bypass)), all ported, Best first as the wireframe lists them, bound by darktable's values; unavailable while `light` is as shot in camera or From White balance, which force CAT16, as `gui_changed` makes it insensitive (decision 30); it still takes a value | CAT16 |
| Adaptation | `gamut_compression`: Gamut compression | `gamut` | Number, 0 to 12, the track over 0 to 4, 2 decimals, step 0.05 | 1 |
| Adaptation | `clip_out_of_range_colours`: Clip out-of-range colours | `clip` | Toggle | On |
| Adaptation: Picker, a collapsible group, closed at first ([The Picker group](#the-picker-group)) | `picker_target`: Target, then under Colour `target_lightness`, `target_hue` and `target_chroma`: Lightness, Hue and Chroma, under Reference the reference row, and `include_the_mixer`: Include the Mixer | None: darktable's settings for its picker (`darkroom/modules/channelmixerrgb/use_mixing`, `lightness`, `hue`, `chroma`), never in an edit (rule 12), kept in `settings.toml` as `tools.colour_calibration.<setting>` and sent with the pickers' `On` and `Settings`; darktable's area mode goes, the reference's picker measuring in its place; the closed group marked while Target is not Neutral (`ProcessingTool::group_active`, darktable's "(active)") | Neutral, colour, reference; lightness 0 to 100, hue 0 to 360° with no fill, chroma 0 to 128, each 1 decimal; toggle | Neutral, 50, 0°, 0, on |
| Mixer: Red | `red_from_red`, `red_from_green`, `red_from_blue`: From red, From green, From blue | `red_0`, `red_1`, `red_2` | Number, −2 to 2 (darktable's `COLOR_MIN` to `COLOR_MAX`), step 0.01, three decimals | 1, 0, 0 |
| Mixer: Red | `red_balanced`: Balanced | `normalize_R` | Toggle | Off |
| Mixer: Green | `green_from_red`, `green_from_green`, `green_from_blue`; `green_balanced` | `green_0` to `green_2`; `normalize_G` | As Red | 0, 1, 0; off |
| Mixer: Blue | `blue_from_red`, `blue_from_green`, `blue_from_blue`; `blue_balanced` | `blue_0` to `blue_2`; `normalize_B` | As Red | 0, 0, 1; off |
| Mixer: Colourfulness | `colourfulness_red`, `colourfulness_green`, `colourfulness_blue`; `colourfulness_balanced` | `saturation_0` to `saturation_2`; `normalize_sat` | Number, −2 to 2, its track over −1 to 1, step 0.01, three decimals; toggle | 0; off |
| Mixer: Brightness | `brightness_red`, `brightness_green`, `brightness_blue`; `brightness_balanced` | `lightness_0` to `lightness_2`; `normalize_light` | As Colourfulness | 0; off |
| Mixer: Black & white | `black_and_white_red`, `black_and_white_green`, `black_and_white_blue`; `black_and_white_balanced` | `grey_0` to `grey_2`; `normalize_grey` | As Colourfulness, its track over 0 to 1 | 0; off |
| Adaptation, last: Calibrate with a colour checker, a collapsible group, closed at first | Chart, Optimise for, Patch scale | None: darktable's settings for its colour checker, kept in its darktablerc (`darkroom/modules/channelmixerrgb/colorchecker`, `optimization`, `safety`), never in an edit (rule 12). Each is a `Row::Setting`, drawn disabled at darktable's default until the colour checker is built | darktable's seven charts; none, neutral, saturated, skin and soil, foliage, sky and water colours, average ΔE, maximum ΔE; 0 to 1, three decimals | The first chart, none, 0.5 |

"From red, green and blue" and Red, Green and Blue are the adaptation space's channels, CAT16's LMS by default, not working RGB's, as in darktable (`docs/ports/channelmixerrgb.md`, Parameters). A script sends `SetControl { tool: "colour_calibration", control: "black_and_white_green", value: 1 }`, and `apertrust-cli edit --set colour_calibration.black_and_white_green=1` makes a photo grey. `--param channelmixerrgb.grey_1` is refused, since the tool owns it.

**Owned with no control:**

- `version`, darktable's saturation algorithm, at version 3. darktable shows its combobox only for an edit made with an older algorithm (`gui_update` hides it at version 3). No Apertrust edit is one: versions 1 and 2 are not ported, so the import of darktable's edits leaves out a module holding one (`NotPorted`, decision 51). Rule 12 leaves such a control out, its parameter at darktable's current value.
- `checker_box_set` and `checker_box_0` to `checker_box_7`, the colour checker's frame that darktable master's version 4 keeps in the edit, at darktable's defaults, unset and zeros, until the colour checker is built; it changes nothing the operation renders.

The tool owns them, so no other path sets them.

**The Adaptation tab** (decision 27). Its rows show as darktable's `_update_illuminants` shows them:

- with adaptation none, every illuminant row and the readout row, with the picker, hide;
- Fluorescent type shows for Fluorescent, LED type for LED, temperature for Daylight and Black body, hue and chroma for Custom;
- none of them shows for same as pipeline, A, E, as shot in camera and From White balance.

An edit that holds one of its parameters as an operation parameter, set through the engine's unowned-parameter path (decision 28's `--param`, `Command::Set`), loses it with a warning as the edit is read.

- **The stored light** is `x` and `y`, read by custom and as the camera's fallback; `temperature` is read by D and Planckian, the sources by F and LED, as shot in camera reads the camera's light at every `prepare`, and From White balance the light of the coefficients White balance applied, from the image context, each forcing CAT16.
- **Hue and chroma** are darktable's `dt_xyY_to_Lch` at Y 1 and `dt_Lch_to_xyY` at L 100, CIE Luv relative to D50: `view` and `unview`, in `f64`, inverting each other to rounding. At chroma 0 the hue has no meaning; it holds where it was while the session holds the view, as darktable's slider stays.
- **The widened `x` and `y`.** darktable's chroma reaches 300, past darktable's own bounds on `x` and `y`: x + y passes 0.9999 from chroma 103.6 at hue 79°, y passes 1 from 217.5, x goes below 0 from 272.0. So the operation's `x` runs from −0.1 to 1.2 and `y` from 0.0001 to 2, holding the sliders' reach, x −0.050 to 1.096 and y 0.112 to 1.879. `prepare` still scales a pair whose sum passes 0.9999 back onto it (`docs/ports/channelmixerrgb.md`, Deliberate differences).
- **Follow writes** ([README.md](README.md), rule 13) are darktable's `gui_changed` and `_illum_xy_callback`:
  - Choosing an illuminant, an F or LED source or a temperature writes `x` and `y` to the light it describes (`illuminant_to_xy`), unless the illuminant is custom, as shot in camera or From White balance. It writes `temperature` to the light's correlated colour temperature (`_check_if_close_to_daylight`), unless it is D, Planckian, as shot in camera or From White balance.
  - Editing hue or chroma writes `temperature` (`xy_to_CCT`, `CCT_reverse_lookup` below 3000 K).
  - Choosing as shot in camera first writes `x` and `y` from the camera, its as-shot coefficients through what White balance applies (`find_illuminant_xy_from_as_shot_coeffs` with `_get_d65_correction_ratios`), the temperature `_check_if_close_to_daylight` gives it, and the adaptation CAT16. Choosing From White balance writes the same from the light of what White balance applies (`_illuminant_xy_from_wb_or_D50`; [below](#as-shot)).
  - Each is in the same change as the control: one render, and the change's one history step and write once it completes, a gesture's follow writes sharing its one at its end. Each is kept unless it writes the control's default for the photo, which resets it, and none rewrites the control the command set (`ProcessingTool::follow`, applied by `Edit::follow`).
- **Leaving a light.** A switch from daylight to custom keeps the light, as in darktable, and so does leaving as shot in camera or From White balance. darktable reads the camera's or White balance's light again then, which choosing it wrote already: `ProcessingTool::follow` is given the values after the change, not the illuminant before it ([Design choices](#design-choices)). With the features Apertrust has, the two differ only where a script moved `x`, `y` or the adaptation while as shot in camera was chosen. darktable reaches two more:
  - a preset, a style or a pasted edit that sets as shot in camera over another light, which leaving it then replaces with the camera's; none of Apertrust's built-in presets and styles sets it;
  - a white balance changed while as shot in camera or From White balance is chosen, which leaving it then reads again through what White balance applies now; Apertrust keeps the light written when it was chosen. White balance reaches this, and its page records it as a gap (`white-balance.md`, Gaps).

  The render agrees with darktable's either way, since `prepare` reads both lights from what White balance applied (`docs/ports/channelmixerrgb.md`, Setup on the CPU, 7). What differs is the light written into `x`, `y` and `temperature`, which leaving either for custom, D or Planckian then keeps.
- **Not mirrored:** darktable's memory of the last daylight and Planckian temperatures of its session (`last_daylight_temperature`, `last_bb_temperature`, reset to the default when the photo opens), which no edit stores. Choosing D or Planckian takes the stored temperature, the last light's (principle 5's first pass).
- **A temperature a follow write stores** is held to the control's range, 1667 to 25000 K, as the operation's defaults hold one. darktable stores the correlated colour temperature whatever it is, which only modes that do not read it reach.

### As shot

As shot, the default illuminant on a colour raw, is darktable master's `reload_defaults` (`docs/ports/channelmixerrgb.md`, Defaults): From White balance, with the camera's own light at its as-shot coefficients in `x` and `y`, unsnapped, its correlated colour temperature, and CAT16. Where that light does not resolve (no matrix, as-shot coefficients that are not normal, or a light CAT16 cannot adapt from), it is darktable's stored 0.333, 0.333, described as daylight or Planckian where either lies within 0.005 in darktable's UCS, and as custom otherwise. So an unedited photo's Adaptation page and render are darktable master's, and the controls' defaults are the operation's (C0).

It also decides what a reset of the illuminant gives (C1): From White balance, whose follow writes take `x`, `y`, the temperature and the adaptation back to the default light, so a move reset control by control leaves the edit untouched.

**The tool's White balance light** is the light of what White balance applies. The session puts what White balance applies in the image context it hands the tools (`ImageContext::applied_white_balance`), the value the operations read, from the edit's instances (decision 27), so the follow writes, the readout and the measure pick read the light the render reads (`docs/ports/channelmixerrgb.md`, Setup on the CPU, 7), as shot in camera's through the same correction ratios. As shot, the defaults, stays the light at the as-shot coefficients, as darktable's `reload_defaults` takes it.

**An edit of version 1** keeps every value it stores, as darktable's `legacy_params` from version 3 copies them: From White balance comes after every option it can hold, and the colour checker's frame takes its default. One that moved the temperature, the hue or the chroma without storing the illuminant holds `x` or `y` and no `light`: it rendered version 1's As shot, custom, D or Planckian, at that light, so `migrate` writes the illuminant custom and the light renders as it did, where From White balance would ignore it. One that changed only the adaptation holds `method` and no `light`: `migrate` writes custom too, at the defaults' light, so the adaptation it chose still applies, where From White balance would force CAT16. An untouched light, the illuminant left at As shot with no `x` or `y`, now renders From White balance's unsnapped light, where version 1 rendered it snapped to daylight or Planckian, at most 0.005 apart in darktable's UCS: `migrate` has no photo to pin the old default to.

**What the panel does not draw yet,** each a gap of the renderer or of a feature still to be built:

- as shot in camera and From White balance listed on a colour raw only, as darktable's `reload_defaults` lists them: a choice's options do not follow the photo yet, so they are listed on every photo, and on one with no camera's light as shot in camera renders the stored light and From White balance D50's, through CAT16;
- hue's track painted round the hues and chroma's from grey to the hue's colour, the temperature's along the loci, and the area mapping target's tracks, which painted tracks will bring (the tool panel's row kinds); plain meanwhile;
- the Picker group's Hue unit, which darktable's slider shows in °: the settings schema declares none for it, so screen readers are told the number alone;
- the colour checker's ΔE readout and its Validate, Recompute and Accept buttons, and the chart's frame on the photo, which need on-photo controls (decision 16); Accept will write this tool's mixer and illuminant as one history step;
- darktable's tab tooltips, "output R", "output G", "output B", "output colorfulness", "output brightness" and "output gray": a definition's tab has no words but its title;
- darktable's sliders painted with the colours each input gives (`_update_RGB_colors`): the tracks are plain;
- the colour checker's settings kept in settings, which come with the colour checker;

### The picker

The picker's arithmetic is darktable's, and the Picker group ([The Picker group](#the-picker-group)) sets what it aims at: darktable's area mode and patches are gone, the correction `light` and the measure mode a picker of its own, `reference`.

`light`, darktable's `dt_color_picker_new(self, DT_COLOR_PICKER_AREA, NULL)` (`channelmixerrgb.c:4898`): an area of `channelmixerrgb`'s input, working RGB, its button at the end of the readout row, its tooltip what a pick does toward the Picker group's Target ([The Picker group](#the-picker-group)). It writes `light`, `x`, `y` and `temperature` and reads the Picker group's settings. Its pick is darktable's `_auto_set_illuminant` (`:4556-4808`) on the area's mean, through the working profile to XYZ D50:

- **Correction:** the target's LCh (Neutral's L 50 and chroma 0, Colour's three sliders, or the reference's L, h and c) to XYZ at Y 1, with Include the Mixer on through the pseudo-inverse of the mixer (rows R, G and B, each over `max(NORM_MIN, sum)` with its Balanced on); the area's XYZ at Y 1; the illuminant's cone response `D50 · LMS / LMS_target` in the adaptation's cone space, then its `x` and `y`. It writes the illuminant custom, `x`, `y` and the temperature `_check_if_close_to_daylight` gives; darktable sets no bound, and the session holds each to its control's range, as for every pick. A light changes an area's chromaticity, not its luminance, so the area lands on the target only where it has the target's lightness and the mix keeps it. Even then darktable's arithmetic leaves a gap: it brings the target and the area to Y 1 but not the light, whose Y comes out a little off 1 (0.9928 for (60, 20, 40°) under Bradford), and the render rebuilds the light from `x` and `y` at Y 1, scaling the area's luminance by it; Bradford's luminance row weighs the third cone, CAT16's barely does. Non-linear Bradford's power on the third cone is outside the correction, which solves a linear adaptation.
- **The reference picker,** darktable's measure mode as a picker of its own, `reference`: it writes no control, and measures the light the values describe (as shot in camera's and From White balance's adapted by CAT16, through what White balance applies), the area adapted from it as `chroma_adapt_pixel` adapts it and, with Include the Mixer, mixed, handed back as the reference's L, h and c (`Shown::settings`), each held to its setting's range as darktable's sliders hold them, which the app keeps as the reference with the open photo's name.
- **A change of the settings** the picker reads, the target's or Include the Mixer, applies the latest reading again, darktable's `_spot_settings_changed_callback` (`:4318-4350`), through `PhotoModeCommand::Settings`, which the app sends as a setting's gesture ends; a reference reading applied again hands no values back.
- **With adaptation none** the readout row's picker hides with its row, as darktable's `_update_illuminants` hides it, and is not offered (`ProcessingTool::available`): the session refuses its `On` (`NotReady`), and one on is turned off as Method changes. The Reference row's picker stays offered.

The readout row's text is darktable's `_update_approx_cct` (`:3994-4054`) of the light the values describe, the same light; its swatch `illuminant_xy_to_RGB` of it, painted with those numbers as the screen's values, as cairo paints them. Both follow every change of the values, as the session reports them (`ToolState::readouts`).

### Sliders against darktable

Audited against darktable's `src/iop/channelmixerrgb.c`, its params and `gui_init`'s `NOTEBOOK_PAGE` ([README.md](README.md), Sliders against darktable). Every slider shows its parameter as it is, with no factor or format, and three digits (`dt_bauhaus_slider_set_digits(…, 3)`, and `dt_bauhaus_slider_new_with_range`'s for the patch scale). `its_sliders_are_darktable_s`, in `crates/tools/src/processing/colour_calibration/tests.rs`, holds the definition to this table.

| Sliders | darktable: range, soft range | Digits | darktable's step | Apertrust: range, track | Decimals, step | Differs |
| --- | --- | --- | --- | --- | --- | --- |
| Mixer's Red, Green and Blue groups' From red, From green and From blue | −2 to 2; none | 3 | 0.01 | −2 to 2; the range | 3; 0.01 | No |
| Mixer's Colourfulness and Brightness groups' Red, Green and Blue | −2 to 2; −1 to 1 | 3 | 0.01 | −2 to 2; −1 to 1 | 3; 0.01 | No |
| Mixer's Black & white group's Red, Green and Blue | −2 to 2; 0 to 1 | 3 | 0.01 | −2 to 2; 0 to 1 | 3; 0.01 | No |
| Patch scale, the colour checker's setting | 0 to 1; none | 3 | 0.01 | 0 to 1; the range | 3; 0.01 | No |
| CAT: Temperature | 1667 to 25000 K; 3000 to 7000 | 0 | 1 K | 1667 to 25000 K; 3000 to 7000 | 0; 1 | No |
| CAT: Hue | 0 to 360°; none | 1 | 1° | 0 to 360°; the range | 1; 1 | No |
| CAT: Chroma | 0 to 300 % (`set_hard_max`); 0 to 100 | 1 | 1 % | 0 to 300 %; 0 to 100 | 1; 1 | No |
| CAT: Gamut compression | 0 to 12; 0 to 4 | 2 | 0.05 | 0 to 12; 0 to 4 | 2; 0.05 | No |
| CAT: the Picker group's Lightness, Hue and Chroma under Colour, the tool's settings, darktable's area colour mapping's | 0 to 100 %, 0 to 360°, 0 to 128; none | 1 | 1 | the same | 1; 1 | No |

The Colourfulness, Brightness and Black & white groups' tracks span darktable's soft ranges; a value typed or scripted beyond one widens the track to show it until the row is reset. The Adaptation tab's rows are read from `gui_init`, as the table gives them, and `its_sliders_are_darktable_s` holds them too, with no difference.

## The page over darktable 5.8

Decision 27, planned over the processing of darktable's master at 19b8bd7bcd, ahead of 5.8.0's tag (decisions 3 and 27). White balance is where you set the light; Colour calibration follows it, unless you choose a light here yourself. The processing is master's, built: `channelmixerrgb` version 4, "from the white balance module" its default illuminant, with the colour checker's frame ([white-balance.md](white-balance.md#the-move-from-darktables-master), its task 13); the lock is the page's. Temperature steps by 1 mired (task 14, built). Only the page is Apertrust's own (decision 131, its first kind), and an action writes only this tool's parameters, opening White balance where it is needed.

**The Adaptation tab's order,** built: Light first, then the readout row with its swatch a square before the text, then the light's own rows, then Method, where darktable puts its adaptation first.

**Light's list,** with separators between the groups:

1. From White balance, darktable 5.8's "from the white balance module", listed only for a colour raw with a matrix;
2. As shot;
3. Daylight, Black body, Tungsten, Equal energy, Fluorescent, LED, Custom;
4. No correction (D50).

**While following White balance:**

- The readout row reads "Following White balance" with the light's swatch and ◎. There is no kelvin: the CCT moves into its tooltip, so the page never shows a second kelvin beside White balance's Temperature.
- Method shows Best (CAT16), disabled, as darktable 5.8 forces CAT16.
- ◎'s tooltip says what a pick does, by the Picker group's target (below). A pick hands the light over: White balance then shows its handed-over state, Light reading From Colour calibration (built; [white-balance.md](white-balance.md#the-page-over-darktable-58)).

**While owning a light,** the rows and the CCT readout are darktable's, as now. Choosing Light › From White balance hands the light back (built); White balance never writes this tool's light.

**The doubled state's warning** (built): "⚠ White balance applied twice" sits under Light in the doubled state, White balance's Prepare for Colour calibration unchecked ([white-balance.md](white-balance.md#the-page-over-darktable-58)), its end item **Show Tool** opening White balance, whose own warning has Fix. There is no dismiss button; the warning is announced once as the photo opens. It replaces darktable 5.6.2's "white balance module error", which is not mirrored.

**Copy and paste:** at From White balance, the tool follows each photo's White balance; with its own light, a paste carries the light.

### The Picker group

**Built.** darktable's area colour mapping becomes a collapsible **Picker** group, as Exposure's picker settings ([exposure.md](exposure.md#the-page-as-redesigned); decision 88). The processing is darktable's `_auto_set_illuminant`, unchanged ([The picker](#the-picker)), so C8 and the golden cases stand as they are.

- **The group's place:** closed at first, at the end of the Adaptation tab, after Clip out-of-range colours and before Calibrate with a colour checker, where darktable draws its section.
- **No area mode, no patches,** and no input L, h and c lines. The picker ◎ on the readout row always corrects toward the group's Target.
- **Target,** the group's first row, a choice, each option with a tooltip, the closed row's the chosen option's:
  - **Neutral**, the default: darktable's default target, L 50 % and chroma 0.
  - **Colour**, showing darktable's three sliders under it (`Row::WhenSetting`): **Lightness** (0 to 100 %), **Hue** (0 to 360°, no fill) and **Chroma** (0 to 128), each one decimal, darktable's ranges and defaults (50, 0, 0), all three kept whichever option is chosen. Inside the group they need no "Target" in their names; the light's own Hue and Chroma sit above, outside it.
  - **Reference**, a reference row under it (`Row::Reference`) with its own picker, `reference`: an area of the operation's input, writing no control, measured as darktable's measure mode measures (the light the values describe, the area adapted from it and, with Include the Mixer, mixed), its L, h and c handed back in `Shown::settings`. The app keeps them with the open photo's name across photos, folders and restarts; the row shows its patch, its values and the name, and its ⋯ clears it, as Exposure's Reference row does.
- **With Reference chosen and none set,** the readout row's picker is disabled, "Set a reference first, with the picker on the Reference row" (`ProcessingTool::picker_ready`), and the session refuses its `On` (`NotReady`). Clearing the reference while it is on turns it off, as Exposure's does.
- **Include the Mixer** is the group's last row, for every target, its tooltip "Works out the pick with the Mixer's mix taken into account.": darktable's Take channel mixing into account.
- **The closed group is marked while Target is not Neutral,** as darktable's "(active)" title (`ProcessingTool::group_active`), its tooltip naming the target.
- **The picker's tooltip says what a pick does,** by the target (`Picker::words_by`): "Make an area neutral", "Give an area hue 40°, chroma 20", "Match an area to IMG_2041" (with no photo known, the reference's hue and chroma; "this photo" on the photo it was measured on), the viewer bar's hint the same: a light changes an area's hue and chroma, not its lightness, so the words promise those alone, the target's Lightness still entering the correction as darktable's does. A reference not yet set gives no words; the picker says to set one. While following White balance it will add that Colour calibration then holds the light, with the handed-over state (planned).
- **A change of the target** or of its sliders picks the last area again toward it, through `Settings`, as darktable's `_spot_settings_changed_callback` does in correction mode.
- **Kept in settings, never in an edit,** each `owner = "tool:colour_calibration"`, named by decision 136's rule: `tools.colour_calibration.picker_target` (`neutral`, the default, `colour`, `reference`); `target_lightness`, `target_hue`, `target_chroma`; `include_the_mixer` (on by default); `reference_lightness`, `reference_hue`, `reference_chroma` and `reference_photo`, set and cleared together, none until set. `area_mode` goes; an old key in a settings file stays an unknown key.
- **Calibrate with a colour checker** stays last, closed and drawn disabled, until the colour checker is built.
- **What went:** `Row::Patches`, the design system's `Patches` and `pick::AreaMode`, which no other tool used; `Row::Reference` names the reference's settings, L alone for Exposure, L, h and c here.

The page's order on the Adaptation tab: Light and its rows, the readout row with ◎, Method, Gamut compression, Clip out-of-range colours, the Picker group, then Calibrate with a colour checker.

**Tests,** through the app's frame (decision 120): a pick handing over and From White balance handing back, the readout and Method while following, and the warning with Show Tool; each Target, its pick against darktable's correction toward that target, the Reference row's measure against measure mode's arithmetic, the picker disabled with no reference, the closed group marked, and the tooltip's words.

## Auto adjust

Built (decision 143). Colour calibration's auto adjust is `AutoAdjust::Pick` of its `light` picker, on the Adaptation tab's readout row: the picker read once over its default area, darktable's 2 % to 98 % of the photo on each axis, never shown on the photo, its pick toward the Picker group's Target, Neutral by default, a Colour or the Reference, exactly as the picker turned on at its default area writes ([The picker](#the-picker)). It overwrites the light, as the picker does.

- **From** the wand in the header, left of ↺, and the Toolbar's Auto adjust ([gui.md](../gui.md#auto-adjust)), with no default key: `tool-colour_calibration-auto_adjust`, its tooltip "Set the light from the photo"; the Photo menu's Auto Adjust ▸ is planned.
- **Exclusive with White balance's** (`ProcessingDefinition::auto_adjust_excludes`): both set the photo's light, so the Toolbar's list checks one of them at most, Colour calibration unchecked by default.
- **It takes the light:** its pick writes a light of its own, so White balance is handed over by decision 27's rules, its Light reading From Colour calibration, with nothing more written. It hands nothing back.
- **Toward Reference with no reference set** it is disabled, as the picker is (`picker_ready`).
- **With adaptation none** it writes nothing, its picker not offered ([The picker](#the-picker)).

## Main controls

On Adaptation, the Method row, always a main control, Light with the readout and its picker, and the light's own rows, Fluorescent type, LED type, Temperature, or Hue and Chroma; on Mixer, Black & white alone (decision 152; [README](README.md#the-rules), rule 16). The warning line under Light shows whenever it warns. More (8) holds Gamut compression, Clip out-of-range colours, Picker, and the Mixer's Red, Green, Blue, Colourfulness and Brightness; Calibrate with a colour checker is not built yet and not counted.

## Invariants

A first-pass table (decision 22): the rows every table has, and darktable's match. The tool adds no operation, so it has no first step, and no control changes a unit, so no row bounds one.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| C0 | None: every control at its default, written or kept | | `bind`; the tool's defaults against the operation's for the photo; the plan's instances and cache keys; the frame | `bind` returns nothing; every default is the operation's; instances, keys and frames as with no edit | Exact | Ramp, sweep; the small raw through the export and the viewport; every corpus raw (defaults, instances and keys) |
| C1 | Each control, moved and reset, as the session does both, with their follow writes | A weight in each group; a weight with its Balanced on the Green, Colourfulness, Brightness and Black & white groups; every mixer control at once; on the Adaptation tab same as pipeline, A, D, D with the adaptation XYZ and with none, E, Planckian at 3200 K, F11, LED B1, gamut compression 4, and 0 with clipping off; each reset by `ResetControl` and by `ResetTool`; and the moves From White balance ignores, the adaptation XYZ and none and a custom light's `x` and `y` | Frame | Changes when moved, but for the moves From White balance ignores, which render as no edit; as C0 once reset | Exact | Sweep (the mixer's), whose synthetic light is D50's; the small raw through the viewport (all) |
| C2 | Order | Two controls, each set first, as the session sets them, with their follow writes: From green in Red with Blue in Colourfulness, Red in Black & white with its Balanced, Red in Brightness with From blue in Green, D with gamut compression, the adaptation XYZ with clipping off, F with From green in Red | Frame | The same whichever came first | Exact | Sweep |
| C3 | On a layer | | The definition | Background only: never offered on a layer (Phase 4 adds layers) | Exact | CPU |
| C4 | darktable's match | Each `channelmixerrgb` golden case's parameters, the Adaptation tab's with the mixer, colourfulness, brightness, grey and normalisations, set as the tool's controls | The parameters the edit renders | darktable's own for the case, `version` included, so the case's render against darktable is the tool's | Exact; the cases' `Tolerance::DARKTABLE` | CPU; the fourteen golden cases |
| C5 | The Adaptation tab's view | Hue across 0 to 360° and chroma across 0 to 300 %; the defaults on every corpus raw | `view` of `unview`; `unview` of `view`; the builtin grid | Each back where it was; every grid point gives `x` and `y` within their ranges | 1e-4 % in chroma and in the hue's arc, its error in degrees times the chroma, as radians, and a few `f32` units in `x` and `y` (proposed); a bound of 1e-4° on the hue itself, proposed too, fails below a chroma of 12 % | CPU |
| C6 | Follow writes | Every illuminant from every other, an F and an LED source, a temperature, hues and chromas through both of darktable's temperatures, the fit and the reverse lookup; as shot in camera and From White balance chosen and left; a hue moved and reset | `x`, `y`, `temperature`, `method`; the change | darktable's `gui_changed` and `_illum_xy_callback` restated: the same parameters, in one change (the session has no history yet), the control set never rewritten; a hue moved and reset leaves the edit untouched | Exact | CPU, session |
| C7 | The Adaptation tab's rows | Each illuminant; adaptation none; as shot in camera and From White balance | The rows shown, the readout row among them; `available` | darktable master's `_update_illuminants`: each row shown or hidden exactly when darktable shows or hides it, in the wireframe's order; the adaptation unavailable with as shot in camera and From White balance, the readout row's picker with adaptation none | Exact | CPU |
| C8 | The picker | A correction pick of a flat patch of colour at its target's lightness, toward (50, 0, 0°) and (60, 20, 40°), under each adaptation; then a measure pick of the patch with the light it wrote | The patch at `channelmixerrgb`'s output, as Lab D50 through the working profile; the target the measure pick hands back | Lands on the target; the measure pick gives back what the patch renders at | ΔE2000 0.5 (proposed); 0.1 in L, C and h (proposed) | Flat synthetic patches, `channelmixerrgb` alone |
| C9 | Auto adjust (decision 143) | Run from the defaults toward Neutral and toward a Colour at L 60, h 40°, c 20 | The light written; White balance's state | The values the `light` picker turned on at its default area writes, toward each; White balance handed over after it | Exact | The session's synthetic raw |
| C10 | Auto adjust's declaration (decision 143) | Toward Neutral, a Colour, a reference set and none | `auto_adjust`, `auto_adjust_excludes`, `picker_ready` | The `light` picker; White balance excluded both ways, nothing handed back; ready but toward Reference with none set | Exact | CPU |

C4 is how the darktable match is covered: each control is its parameter, so the fourteen `channelmixerrgb` cases (`docs/ports/channelmixerrgb.md`, Results) check the tool's render, among them `channelmixerrgb` (test 0085: a normalised mixer, colourfulness and brightness), `-grey` (darktable's HP5+ grey weights, normalised) and `-bypass` (mixing in working RGB). Their Adaptation tab settings are this tool's controls too: the `-camera` case's as shot in camera, `-default`'s Planckian fallback, `-daylight`'s D at 4422 K, the adaptations of `-bradford`, `-linear-bradford` and `-xyz`, `-unclipped`'s clipping, the custom ones, and the three `-from-wb` cases' From White balance, at White balance's defaults, after a move and without the late correction.

### Off (decision 115)

A tool on by default, so its table has the off rows ([README.md](README.md#rows-every-table-has)), tests of `crates/tools/tests/on_by_default` called from its test file, and the golden harness's whole-pipeline case.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| Off | The tool turned off | At its defaults; holding every value it can move | The plan's instances and cache keys; the frame | As the default pipeline without its operations | Exact | The small raw through the export and the viewport; every corpus raw (instances and keys) |
| Off and on again | The tool turned off, then on | Holding every value it can move | Frame | As before it was turned off | Exact | The small raw through the export and the viewport |
| Reset when off | The tool's reset while it is off | Holding values | Frame | As no edit, the tool on | Exact | The small raw through the export and the viewport |
| darktable's match off | The tool turned off | At its defaults | Frame, ΔE2000 against darktable-cli with `channelmixerrgb` disabled in its history | The whole pipeline's bound (decision 62) | Mean ≤ 0.01; ≤ 0.01% over 2.3 | Canon EOS 90D (`apertrust-golden pipeline --off colour_calibration`) |

Results: Off, Off and on again and Reset when off hold exactly on the small raw through the export and the viewport (`off_renders_as_the_default_pipeline_without_its_operations`); their corpus run, `off_on_the_corpus`, waits for the corpus helper to skip the samples rawler cannot decode. darktable's match off holds: mean 0.001, max 0.57, 0% over 2.3; turning the tool off moves Apertrust's own render by mean 1.96, 35% over 2.3 ([testing.md](../testing.md#tools-on-by-default-turned-off)).

## Results

Measured on the Apple M4 (Metal) by `crates/tools/tests/colour_calibration.rs`; the synthetic and CPU rows run on CI's software GPUs too, the corpus rows with `APERTRUST_RAW_CORPUS`, `#[ignore]`d.

| Row | Result |
| --- | --- |
| C0 | Holds, exactly. `bind` sets nothing with every control written at its default for the photo or kept there, and every default, the Adaptation tab's As shot among them, is the operation's, bit for bit, on an image that is not a raw, colour raws with a white balance under three matrices (the sample's, the Canon EOS 40D's of darktable's test 0174 and another, each From White balance at its camera's light), with none and with no matrix, and a monochrome raw. The operation's defaults are darktable master's own on the 29 samples the exit test compares (`docs/ports/channelmixerrgb.md`, Results, The defaults). Frames byte-identical to no edit on the ramp and the sweep, and on the small raw through the export and the viewport, each on one pipeline that a moved control passes through first. On all 31 corpus raws the pipeline takes, the defaults are the operation's and the instances and cache keys those of no edit (the Leica M Monochrom is among the nine the pipeline does not take yet, so a monochrome raw's defaults are checked on its image context alone) |
| C1 | Holds, exactly (below) |
| C2 | Holds, exactly, for the six pairs |
| C3 | Holds: the definition works on the background only, with no Auto |
| C4 | Holds, exactly, on all fourteen cases, the Adaptation tab's parameters with the mixer's: the edit renders darktable's parameters for each. The cases themselves pass `Tolerance::DARKTABLE` against darktable's master (`apertrust-golden run`, with the widened `x` and `y`): ΔE2000 means of 0.0000 to 0.0001 and maxima of 0.0002 to 0.0036, but for the two `-from-wb` cases at White balance's own coefficients, means of 0.023 and maxima of 0.070, rawler's Canon 40D matrix four decimals from darktable's; no pixel over 2.3, as the port measured. The gradient check passes on every case, and on the synthetic sweep but for one parameter, an understood gap (`docs/ports/channelmixerrgb.md`, Gradients) |
| C5 | The view holds, within its bound on the hue's arc; the proposed bound on the hue itself fails below a chroma of 12 % and stays in an `#[ignore]`d test, open (decision 30; below) |
| C6 | Holds, exactly: every case is darktable's `gui_changed` and `_illum_xy_callback` restated, but for decision 27's two differences, its session memory and an unclamped temperature (below) |
| C7 | Holds, exactly: for each of the five adaptations and ten illuminants the Adaptation tab shows what `_update_illuminants` shows, the readout row with every adaptation but none, and every control is available but the adaptation with as shot in camera and From White balance, as `gui_changed`'s `gtk_widget_set_sensitive` makes it, and Light with adaptation none, whose id the readout row's picker shares: that picker is offered only with an adaptation, the Reference row's always; the session refuses the readout row's `On` with adaptation none and turns one on off as Method becomes none (`colour_calibration_s_light_picker_is_refused_and_turned_off_with_no_adaptation`). Along changes as the session makes them, the adaptation starts unavailable at From White balance, a custom light makes it available, choosing as shot in camera unavailable again, a value then set is still taken, and leaving it makes it available again; the session reports the same after each change (`a_control_s_follow_writes_are_one_change_with_it`) |
| C8 | Holds for ΔE2000 0.5, at most 0.41 (non-linear Bradford at (60, 20, 40°)), CAT16 0.005; and the measure pick gives back what the patch renders at within 0.0093. Against the target itself it is darktable's arithmetic under both Bradfords, 0.18 in L and 1.21° in h, as darktable lands the patch (below) |
| C9 | Holds, exactly: the light the auto adjust writes is the picker's at its default area toward both targets, and White balance ends handed over |
| C10 | Holds, exactly |
| By hand | To be filled by the maintainer: the reference release's GUI on the 7R V and the X-T5 at the same areas, the illuminant's `x`, `y` and temperature written and the CCT text, against Apertrust's |

C8 in detail (`crates/tools/tests/colour_calibration.rs`):

- **The correction,** identity mixer, Include the Mixer on, gamut compression and clipping at their defaults: toward (50, 0, 0°) ΔE2000 0.0145 under linear Bradford, 0.0019 CAT16, 0.0143 non-linear Bradford, 0.0000 XYZ; toward (60, 20, 40°) 0.165, 0.0048, 0.406 and 0.0051. Under linear Bradford the patch lands at L 59.82, as darktable's own arithmetic restated in f64 lands it, with its constants or exactly consistent ones: the light the correction solves for has Y 0.9928, not 1, and the render rebuilds it from `x` and `y` at Y 1, so the area's luminance scales by 0.9928 (CAT16's light comes out at Y 0.99999). Under non-linear Bradford its hue lands at 41.2°, darktable's restated in f64 41.19°: the power on its third cone is outside the correction, which solves a linear adaptation.
- **The measure pick** gives back what the patch renders at within 0.0093 in L, C and h. Against the target itself, CAT16 within 0.005 and XYZ 0.000; linear Bradford 0.18 in L and non-linear Bradford 1.21° in h, the gaps the correction leaves above, so there it gives back where darktable lands the patch, not the target.
- **A mix** changes the area's luminance, which no light gives back, so darktable's correction maps the chromaticity alone: with a mix and with the same mix normalised, the patch lands on the target's chroma and hue at the lightness the mix gives it within ΔE2000 0.42, its L moved by up to 1.91 (`c8_a_mix_keeps_the_target_s_chromaticity`).
- **The pick against darktable's arithmetic** restated in f64 (`crates/tools/src/processing/colour_calibration/tests.rs`): correction within 1.4e-7 in `x` and `y` over the four adaptations, three areas, two targets, three mixers and channel mixing on and off; a neutral target gives the area's own chromaticity within 5.8e-5. `chroma_adapt_pixel` is darktable's restated within 2.5e-7 of the largest channel, and the kernel's adaptation within 4.5e-5 (`c8_chroma_adapt_pixel_is_the_kernel_s_adaptation`).
- **The readout:** D65's light reads daylight at 6504 K; a Planckian 5000 K black body (McCamy's fit reads 5015 K); a Planckian 3000 K daylight, since darktable's daylight below 4000 K is the Planckian and a tie goes to daylight; a light far from both loci invalid; one beyond 25000 K or below 1667 K undefined.

C1 in detail:

- **What holds.** Made as the session makes them, with their follow writes, each of the ten mixer moves changes the sweep's frame and the small raw's, and each of the eleven CAT moves the small raw's. Each renders as no edit once the tool is reset, and once its controls are reset one by one, the edit then untouched: a reset of the illuminant returns to From White balance, whose follow writes take `x`, `y`, the temperature and the adaptation back to their defaults, as darktable's `gui_changed` does (`c1_a_control_moved_and_reset_renders_as_no_edit`).
- **The moves From White balance ignores,** the adaptation XYZ and none and a custom light's `x` and `y`, render as no edit, as in darktable, which forces CAT16 and reads White balance's light (`c1_from_white_balance_ignores_the_adaptation_and_a_custom_light`).

C5 in detail:

- Over hue by 0.5° and chroma by 0.5 % (433,321 points), chroma comes back within 6.1e-5 % and the hue's arc, the hue's error times the chroma, within 4.8e-5 %.
- The hue comes back within 9.2e-5° from a chroma of 12 %, but 1.1e-3° at 1 % and 2.2e-3° at 0.5 %, where the rounding of `x` and `y` to `f32` turns a short radius. So the proposed 1e-4° fails below 12 %; CI checks the arc, the chroma and the hue from 12 %.
- `x` and `y` come back within 1.2 `f32` units. Every coordinate of the builtin grid gives `x` and `y` in their ranges, chroma 300 reaching x −0.050 to 1.096 and y 0.112 to 1.879.
- On all 31 corpus raws the defaults lie in the coordinates' ranges, from a chroma of 4.4 % (Fujifilm X100VI) to 91.5 % (Phase One IQ3 100MP), and come back within 4 `f32` units.

C6 in detail: all 100 changes of the illuminant from one to another after the defaults, as shot in camera and From White balance among them, chosen and left; F7 on F, V1 on LED, 6500 K on daylight and 2700 K on Planckian; a hue and two chromas on a custom light; and as shot in camera chosen after XYZ and left. `x`, `y`, the temperature and the adaptation are darktable's restated in each.

- At hue 40° and chroma 80 %, `xy_to_CCT` gives 2758 K and the reverse lookup takes over.
- At hue 0° and chroma 150 %, it gives 1249 K, below 1667 K: `_illum_xy_callback` looks up 2794 K, while `_check_if_close_to_daylight`, choosing custom from daylight with that light, keeps 1249 K, held to 1667 K.
- A temperature set on a custom light is never rewritten, and every write is kept but one of the control's default, which resets it: a hue moved and reset leaves the edit untouched.
- Through the session (`a_control_s_follow_writes_are_one_change_with_it`), choosing daylight writes its light into `x` and `y`, renders once and saves once, and a tool's wrong follow write (`testing::Following`) refuses the whole change.

## Design choices

- **The saturation algorithm:** not shown, `version` owned at 3. darktable hides the combobox at version 3 (`gui_update`), and rule 12 leaves out a control darktable shows only for an older edit.
- **The colour checker's settings:** drawn disabled at darktable's defaults by a row of the definition format, `Row::Setting`: no control, nothing an edit stores, words of its own (`tool-<tool>-setting-<setting>-…`), the kind giving the widget. The Picker group's settings use it too, kept in settings ([The Picker group](#the-picker-group)).
- **Control ids:** the labels' English words in snake_case (decision 136), `<group>_from_red`, `_from_green`, `_from_blue` in the Red, Green and Blue groups and `<group>_red`, `_green`, `_blue` in the Colourfulness, Brightness and Black & white groups, and each group's `<group>_balanced`, by the group's English name (`colourfulness_red` for `saturation_0`), so a script reads as the panel does. darktable's `normalize_R` is no snake_case id.
- **Row ids:** C, for Colour calibration.
- **The Adaptation tab's ids:** the controls take the labels' English words (`fluorescent_type`, `led_type`, `gamut_compression`, `clip_out_of_range_colours`), their parameters darktable's (`illum_fluo`, `illum_led`, `gamut`, `clip`). The options take short ids of darktable's labels (`no_correction`, `black_body`, `as_shot`, `original`, `none`), Light bound by darktable's value. The tool's settings are `picker_target`, `include_the_mixer`, `target_lightness`, `target_hue`, `target_chroma` and the reference's `reference_lightness`, `reference_hue`, `reference_chroma` and `reference_photo`, apart from the view's `hue` and `chroma` ([The Picker group](#the-picker-group)).
- **Leaving as shot in camera:** the camera's light is not read again. `ProcessingTool::follow` is given the values after the change (decision 27), and choosing as shot in camera already wrote the camera's light and CAT16, so leaving it gives darktable's light in every state the features Apertrust has reach ([Follow writes](#controls), above). Mirroring darktable where a script moved `x`, `y` or the adaptation would need `follow` to be given the control's previous value, as darktable's `gui_changed(self, w, previous)` is: an interface change.
- **Hue or chroma's temperature:** written whenever `x` or `y` moves, as `_illum_xy_callback` writes it whenever the view is edited, whatever the illuminant. darktable's GUI shows the view for custom only, so a script moving `x` under daylight moves the temperature daylight reads.
- **A temperature out of the control's range:** held to 1667 to 25000 K, as the operation's defaults hold one, so a follow write is always one the control takes.
- **Follow writes refused:** the tool's failure, `EditError::FollowFailed`: the whole change is refused and the edit stays as it was, as with a preset's option its tool gets wrong.
- **A follow write of a control's default:** resets the control, value and mark, as a reset does, so a change and its reset leave the edit untouched (a hue moved and reset).
- **Where the grey runs:** at darktable's position, in the same instance as the Adaptation tab's adaptation, as built. With layers (Phase 4) the choice is between a second, background-only instance for the grey after every layer's, an exception to decision 34 and the likelier choice, since darktable's film presets assume it, and measuring the masks before the grey (`docs/ports/channelmixerrgb.md`, Pipeline). It decides how the presets apply.
- **The follow writes' test tool:** `testing::Following`, Sample with a grain that writes its size, or a wrong write, for the engine's tests. Sample itself is unchanged, so the tests that drive it keep their meaning.

## Phases

- **Built (Phase 2):** the two tabs, Adaptation and Mixer with its six groups, and the Adaptation tab with follow writes and the widened `x` and `y`, with C0 to C7 (decision 27); C7's availability through `ProcessingTool::available` of the values (decision 30); the picker, its readout row and the Picker group, with C8 (decisions 27 and 79). The app's pending display applies no follow writes yet: it shows a follow write once the session reports it.
- **Built with decision 143:** its auto adjust, with C9 and C10 ([Auto adjust](#auto-adjust)).
- **Built, the move from darktable's master:** the processing of `channelmixerrgb` version 4, From White balance the default, the tool's version 2 (White balance's [Build](white-balance.md#build), task 13).
- **With on-photo controls:** the colour checker: its frame on the photo, the ΔE readout, Validate, Recompute and Accept, its settings kept in settings, and rows for what Accept writes. darktable closes the section on every `gui_update`, and opening it starts profiling (`_start_profiling_callback`: the module takes focus, turns on and frames the chart on the preview). So the group's open state there is the colour checker's, not only the panel's. Open until the colour checker is built: whether opening the group starts it, as in darktable, or a button does, and whether the group then stays closed after every change as darktable's does.
- **Built:** darktable's presets, the monochrome films, the basic channel mixer and the three channel swaps, built in first in the header's presets (decision 106; `docs/ports/channelmixerrgb.md`, Presets).
- **Phase 4:** the grey where it runs with layers ([Design choices](#design-choices), Where the grey runs).
- **Built with the move from darktable's master,** ahead of 5.8.0's tag: the Adaptation tab's order, its Picker group in place of the area colour mapping ([The Picker group](#the-picker-group)), handing the light over and back, the doubled state's warning, and Method disabled while the light follows White balance, which forces CAT16 (decision 27). The rest of [The page over darktable 5.8](#the-page-over-darktable-58), the "Following White balance" readout among it, is planned.
