# Tone equalizer

Tool `tone_equalizer`, version 2 (decision 136). It works on layers, has no Auto and is switched (decision 32).

Its header's tooltip says what it is for (`tool-tone_equalizer-description`, [gui.md](../gui.md#the-headers-tooltip)): "Relights the scene: brightens or darkens areas by how bright they are, as if you had lit it differently. Reach for it to open shadows or hold back a bright sky."

It is darktable's tone equalizer in the first pass (decision 2), a darktable tool with a page of Apertrust's own (decisions 131 and 137): two tabs, Tones and Zones, in photographers' words ([The page](#the-page)), its processing and stored values darktable's.

It drives one operation, `toneequal` ([../ports/toneequal.md](../ports/toneequal.md)), at darktable's place, camera RGB 24.0 (decision 22). An unedited photo does not run it: it is planned while the tool is on, as in darktable, where the tone equalizer is off until the user turns it on (decision 32). The tool owns every one of the operation's eighteen parameters; none is fixed.

**Status:** built, in `crates/tools/src/processing/tone_equalizer.rs`, the Tones tab's graph of the bands included but for the zones' histogram ([Gaps](#gaps), 1); Fit zones and Show zones are drawn, disabled, until their steps. The app draws it from its definition (`docs/gui.md`, Tool panels from definitions). Its tab is the Default workspace's Adjust, after the tone mapper and before Local contrast, in [README.md](README.md)'s order (decision 38).

- Its rows are tests in `crates/tools/tests/tone_equalizer.rs`; [Results](#results) gives what they measured.
- The operation ports every luminance estimator and three of darktable's five filters: no filter, EIGF and averaged EIGF. The guided filter and the averaged guided filter are listed and drawn disabled until their follow-up (the spec's Planned).
- The [design choices](#design-choices) are settled.
- Its page is built but for the zones' histogram, Fit zones, Show zones and the on-photo editing (decision 137): [The page](#the-page), in six steps, the first two built.
- Measures and test images are in [README.md](README.md).

**Switched** (decision 32; [README.md](README.md), rule 4). The tone equalizer is off on a new photo, as darktable's tone equalizer is, and renders nothing. Any write of a control turns it on, whatever the value, with the values it kept and darktable's defaults for the others it holds none for, until `Enable` turns it off, keeping its values, or its reset turns it off and clears them; resetting one control leaves it on. Its defaults are darktable's, the operation's own, so its controls and binding are as they were: on at its defaults, the operation runs at its own defaults, darktable's new instance.

- **Version 2.** Version 1 planned the operation while a control was off its default. A version 1 edit migrates on where a value was off its defaults, its values as they were; its values are otherwise dropped, since they rendered nothing (row Q7).

## The page

The tone equalizer's page is the wireframe's board for the Tone equalizer, two tabs, Tones and Zones, making it a darktable tool with a page of Apertrust's own in the first pass (decisions 2, 29, 131 and 134; decision 137). Its operation, its parameters, their ranges, defaults and bindings are as [Controls](#controls) has them, so no render or golden case changes and edits from darktable render as they did. Only the page is Apertrust's: names, tabs, row order, what shows where, tooltips and, planned, the zones' histogram strip. Where this page and the board differ, the board wins.

**Tones moves the bands; Zones decides which band each part of the photo answers to.** The bands are what a person edits. Zones is an occasional set-up, best done before the bands move, and the tool works without it.

**Tones,** top to bottom:

1. **The nine bands,** −8 EV to +0 EV, with nothing above them, as sliders by default, or as the graph ([The bands' graph](#the-bands-graph)), with the zones' histogram and its warnings from step 3. The Show as switch at the tab strip's end chooses the view, kept in the settings (`docs/gui.md`, Show as); Tones is its first user (`ProcessingDefinition::show_as`).
2. **Curve smoothing,** under the bands in both views.

**Zones,** top to bottom:

1. **Fit zones and Show zones,** one line row with no start, a text button for Fit zones and an eye for Show zones among its end items (decision 107), both drawn disabled until their steps.
2. **The zones' histogram,** planned, step 3: a read-only strip over the nine bands, −8 to 0 EV: the Tones graph's histogram drawn alone, with no curve or nodes, the same readout and the same warning signs.
3. **Zone shift** and **Zone spread,** under the line and the strip, so a manual fit can be watched as it moves.
4. **Preserve details:** Off, Half, Full, Half, guided and Full, guided. The two guided ones are drawn disabled and refused until the guided filters are ported.
5. **Smoothing size and Follow edges,** under Preserve details, whose filter they set, then **Brightness from**, then **Smoothing passes and Zone steps.**

On Zones the Show as switch stays in place, disabled, its tooltip "This tab has one view".

**Rows follow darktable's `show_guiding_controls`:**

| Preserve details | Hidden |
| --- | --- |
| Off | Zone spread, Smoothing size, Follow edges, Smoothing passes and Zone steps |
| Half, Half, guided | Zone spread |
| Full, Full, guided | None |

The definition holds it as two `Row::When`s over Preserve details, one for the Full options and one for every filter, and a table-driven test checks every option. So the Simple tone curve and Contrast tone curve presets, which set Off, leave a short Zones tab, as darktable's do.

**Fit zones,** built as a disabled `Compute` end item, is darktable's two wands, auto-adjust the average exposure and auto-adjust the contrast, as one change and one history step: Zone shift first, then Zone spread from the shifted zones; with Zone spread hidden, Zone shift alone. It is worked out from the zones' histogram (decision 107), its action `fit_zones`.

**Show zones,** built as a disabled action end item with the eye icon, becomes a `View` end item (decision 107), the view `zones`: it shows the zones on the photo in place of the render, darktable's display exposure mask (`docs/ports/toneequal.md`, Mask display). It is view state: never stored, no history step, one view across the edit.

**The warning,** planned with the histogram, where the zones' 5th percentile lies below −7.9 EV or their 95th above −0.1 EV, shows on the graph and on the strip with darktable's sign, in the warning colour. Its tooltip says which end, and from step 4 on names the fix: "The photo's shadows go past the −8 EV band; Fit zones, on the Zones tab, fits the zones to the bands", and "The photo's highlights go past the +0 EV band; …" for the other end. It is the one explanation inline; the rest are tooltips.

**The tool's ⋯** holds Show as Sliders, a checked item while Tones shows its sliders, the action `show_as_sliders` (`tool-tone_equalizer-show_as_sliders`).

**Scrolling on the photo,** step 6, raises or lowers the tone under the pointer in both views, and the pointer reads out its zone: darktable's on-photo editing with the module focused, an Adjust photo mode here (decision 124).

**Words,** British English the source, American English, Ukrainian and Polish (`tool-tone_equalizer-…` in the four `tools.ftl`). A tooltip gives darktable's own word after the effect, but for Curve smoothing's, darktable's own:

| Control | Tooltip |
| --- | --- |
| A band | "Raises or lowers the tones in the −3 EV zone.", by its band; the +0 EV band's ends "and above"; its full name, what screen readers say, adds darktable's word for the tones ("−4 EV, mid-tones") |
| Zone shift | "Slides the zones along the bands (darktable: mask exposure compensation)" |
| Zone spread | Spreads the zones over more bands or gathers them, darktable's word after it (mask contrast compensation) |
| Preserve details, Smoothing size, Follow edges, Brightness from, Smoothing passes, Zone steps | Their effect, then darktable's word: preserve details, smoothing diameter, edges refinement/feathering, luminance estimator, filter diffusion, mask quantization |
| Brightness from's options | Their names kept; their own tooltips are not built |
| Fit zones | What it sets, Zone shift then Zone spread |
| Show zones | What it shows on the photo |

The en-US file overrides one message, Zone steps' ("posterize", "quantization").

**Presets,** named by their result when the presets menu comes: Compress shadows and highlights · soft, medium and strong (darktable's EIGF ones), Fill light (relight: fill-in), Simple tone curve and Contrast tone curve · soft, medium and strong. The two "mask blending" presets get names without "mask" then; the three guided filter ones wait for that filter.

**Steps,** one pull request each, each reviewed before the next, each leaving the tool usable:

1. **Built:** decision 137 and this page.
2. **Built:** the page: Tones and Zones, the rows moved, renamed, ordered and shown as above, the ids renamed ([Controls](#controls)), the words in the four languages, the band graph's warnings without "mask"; the frame and definition tests, every row in one place, Off and Half hiding their rows; and the Show as switch, the Tones tab its first user, in commits of their own.
3. The zones' histogram: the `mask_histogram` readout, on the Tones graph and on the Zones strip with the warnings ([Gaps](#gaps), 1).
4. Fit zones, the `Compute` end item over that readout, and the warnings' tooltip naming it ([Gaps](#gaps), 2).
5. Show zones, the `View` end item and the Viewer's view of the zones ([Gaps](#gaps), 3).
6. Scrolling on the photo and the pointer's zone, with Adjust photo modes ([Gaps](#gaps), 4).

## Controls

Each control is one `toneequal` parameter, shown as darktable's slider shows it. The bands, Zone shift and Zone spread and the filter's settings are shown as they are. The curve's σ is shown as darktable's Curve smoothing slider shows it, `s` with σ = √2^(1 + s); the binding computes σ as darktable's `smoothing_callback` does, in f64, rounded once to f32.

Each slider is darktable's ([Sliders against darktable](#sliders-against-darktable)):

- Its range is darktable's hard range in the unit shown, what a value may hold.
- Its track spans darktable's soft range, widening to show a value beyond it until the row is reset, as darktable's does.
- Its step is darktable's, what `dt_bauhaus_slider_get_step` gives over the soft range, and 1 for Smoothing passes, a whole number.
- Every slider shows two decimals, as darktable's do, and Smoothing passes none.

Each control has its tab, label and id (decisions 136 and 137), the label in snake_case; darktable's label and tab are given beside them. Below −2 EV darktable's band names are not the bands' labels: `shadows` is the −4 EV band, labelled "mid-tones" in darktable's own words (`docs/ports/toneequal.md`, Parameters).

| Tab | Control (id) | darktable's label and tab | Parameter | Range | Soft range (darktable's slider) | Step | Default | Shows |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Tones | −8 EV, −7 EV, … −1 EV, +0 EV (`ev_minus_8` … `ev_0`) | the same, Simple | `noise`, `ultra_deep_blacks`, `deep_blacks`, `blacks`, `shadows`, `midtones`, `highlights`, `whites`, `speculars` | −2 to +2 EV each | the range | 0.01 EV | 0 | Always, as sliders or the graph |
| Tones | Curve smoothing (`curve_smoothing`) | Curve smoothing, Advanced | `smoothing`, σ = √2^(1 + s) | −2.33 to 1.67, so σ 0.6306887 to 2.5227547 | −1 to 1, σ 1 to 2 | 0.01 | 0, σ = √2 | Always |
| Zones | Zone shift (`zone_shift`) | Mask exposure compensation, Advanced | `exposure_boost` | −16 to +16 EV | ±4 EV | 0.05 EV | 0 | Always |
| Zones | Zone spread (`zone_spread`) | Mask contrast compensation, Advanced | `contrast_boost` | −16 to +16 EV | ±2 EV | 0.01 EV | 0 | With Full or Full, guided, as darktable shows it; not with Off nor the Half ones, which ignore it |
| Zones | Preserve details (`preserve_details`) | Preserve details, Masking | `details` | Off, Half, Full, Half, guided, Full, guided (`off`, `half`, `full`, `half_guided`, `full_guided`; darktable's No, Averaged EIGF, EIGF, Averaged guided filter, Guided filter); the guided ones not ported, drawn disabled and refused | — | — | Full | Always |
| Zones | Smoothing size (`smoothing_size`) | Smoothing diameter, Masking | `blending` | 0.01 % to 100 % | 1 % to 45 % | 0.5 % | 5 % | With a filter: any but Off |
| Zones | Follow edges (`follow_edges`) | Edges refinement/feathering, Masking | `feathering` | 0.01 to 10000 | 0.1 to 50 | 0.5 | 1 | With a filter |
| Zones | Brightness from (`brightness_from`) | Luminance estimator, Masking | `method` | RGB average, HSL lightness, HSV value / RGB max (`hsv_value_rgb_max`), RGB sum, RGB euclidean norm, RGB power norm, RGB geometric mean, all ported | — | — | RGB euclidean norm | Always |
| Zones | Smoothing passes (`smoothing_passes`) | Filter diffusion, Masking | `iterations`, the nearest whole number | 1 to 20 | 1 to 5 | 1 | 1 | With a filter |
| Zones | Zone steps (`zone_steps`) | Mask quantisation, Masking | `quantization` | 0 to 2 EV | the range | 0.01 EV | 0 | With a filter |
| Zones | Fit zones (`fit_zones`), a `Compute` end item, drawn disabled until step 4 | the two wands, on the compensations, Advanced | none: it writes Zone shift and Zone spread | — | — | — | — | Always |
| Zones | Show zones (`show_zones`), an action end item drawn disabled until step 5, then the view `zones`, a `View` end item | Display exposure mask, under every tab | none: a view, which no edit stores (rule 10) | toggle | — | — | Off | Always |

### Sliders against darktable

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

**Presets:** none yet. darktable's thirteen (simple tone curve; mask blending for all purposes and for people with backlight; compress shadows and highlights with EIGF, strong, medium or soft; contrast tone curve, soft, medium or strong; relight: fill-in) come with the header's presets menu (Phase 3); its three with the guided filter wait for that filter.

## Invariants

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

## Results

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

## In the panel

- **Tabs:** Tones and Zones, Tones shown at first; the tab shown is the app's for the run. No display of the exposure mask shows under either.
- **Tones** is the nine sliders, −8 EV at the top, each filled from 0, or the graph of the bands ([below](#the-bands-graph)), by the Show as switch at the tab strip's end, then Curve smoothing. The switch is a radio group of two icon buttons, Sliders and Graph, its view kept in the settings with the tool's name (`[edit.show_as_sliders]`); the tool's ⋯ holds the same choice as the checked item Show as Sliders. On Zones it is disabled, its tooltip "This tab has one view".
- **Zones** opens with Fit zones, a text button, and Show zones, an eye, on one line, both disabled. Zone shift follows, then Zone spread, shown only with the Full options. Preserve details and Brightness from are dropdowns with every option, the two guided filters drawn disabled; Smoothing size and Follow edges follow Preserve details, and Smoothing passes and Zone steps follow Brightness from, all four hidden while Preserve details is Off, at once, as darktable hides them.
- **Tracks** span darktable's soft ranges, and widen to show a value typed or scripted beyond one, as darktable's do, until the row is reset.
- **Keyboard:** every slider row is a `SliderRow`, stepping by darktable's step, Shift ten steps and Ctrl a tenth, Option on the Mac, the value rounded to the decimals shown before it is sent.
- **While closed** the section shows its title and buttons; its presets button opens its presets ([gui.md](../gui.md#a-tools-presets)), and its options hold Reset, Copy Settings and Paste Settings, then the layout's items, Show as Sliders among them.

### The bands' graph

The Tones tab's second view is darktable's graph of the bands: `Row::Custom` with `Widget::Equalizer` over the nine bands, drawn by the design system's `Equalizer` (`docs/gui.md`, The equalizer). It is a second view of the bands that stores nothing (decision 2).

**What it draws:**

- −8 EV to +0 EV across, +2 EV to −2 EV down, the black-to-white bars at its start and under it, and each band's node with its bar from the ground.
- The curve the operation renders through the bands (`ProcessingTool::curve`, decision 31), from the fit `apertrust-color` holds for the operation's setup and the graph alike (`tone_equalizer::Curve`, decision 65). So the curve drawn is the curve rendered, exactly.
- The same curve while the tool is off, through the values it keeps (decision 115), so the curve still goes through the nodes; darktable's ripple at the defaults.
- The curve in the warning colour where the fit fails, which over the smoothing range it never does.

**A drag** anywhere on it moves the bands around the pointer's exposure, as darktable's does:

1. Each step of the pointer raises every band by its rise (the graph's height being 4 EV) times a Gaussian of the band's distance from the exposure the pointer left. The Gaussian's standard deviation is σ²/2, σ the curve's smoothing (`ProcessingTool::curve_width`), with no limit.
2. Then every band is set to the correction at its node of the curve those bands give (`ProcessingTool::curve` again), which keeps it within ±2 EV, as darktable's `set_new_params_interactive` and `pixel_correction` do.

So after a drag the nodes sit on the curve. +1 EV at −4 EV from flat bands sets 0.96, 0.65, 0.09 and 0.04 EV from the −4 EV band out, and −0.01 at the ends, where the falloff alone gives 1, 0.61, 0.14, 0.01 and 0.0003. Under the pointer, a ring of radius σ/√2 on the curve shows how far a drag reaches, and the node in reach is drawn a point larger.

Every change while the pointer moves sets the bands whose value, rounded to the two decimals their sliders show, changes. The release, or the pointer leaving the graph, ends the gesture on each band it moved, as darktable's `area_enter_leave_notify` commits the drag, the bands' `done: true` writes sent together as one `Step { source: You }` (decision 78; [history.md](../history.md#what-makes-a-step)), so the drag is one history step. The pointer's last move before the release counts, as darktable's last motion does. A double-click resets the nine bands, as its tooltip, darktable's, says: nine `ResetControl`s sent as one `Step`, one history step.

**By keyboard** the graph is one focus stop:

- Page Up and Page Down choose a band, Home and End the first and the last.
- The arrows move it by 0.01 EV: Shift ten, Ctrl a tenth (Option on the Mac), but never less than the 0.01 EV its slider shows, as a slider row's keys.
- Delete resets it and Shift+Delete all nine, as one `Step`.
- Each band is a slider for screen readers, named as its own slider is.

**The zones' histogram** behind the bands, with darktable's warnings where the zones overflow them, waits for the engine's `mask_histogram` readout (decision 19). Until it comes the graph draws none and no warning.

## Gaps

What darktable's page has or does that the panel does not yet:

1. **The bands' graph's histogram,** step 3 of [The page](#the-page), drawn on the Zones strip too. The graph is built ([In the panel](#in-the-panel)), but the histogram of the luminance mask behind it, with darktable's warning signs where the zones overflow −8 or 0 EV, waits for the engine. The histogram is decided (decision 19; `docs/engine.md`, Readouts): the operation's `mask_histogram` readout, its 256 bins over −8 to 0 EV and its 5th and 95th percentiles, which the definition is to declare (`ProcessingDefinition::readouts`) and the graph's row to name. The widget takes them already (`MaskHistogram`: the bins, their range in EV and the two percentiles), and the renderer hands it `None` until the readout comes. darktable's graph scales its histogram to `max_histogram`, which only grows until the mask's settings change; the widget scales each reading to its own tallest bin, which the readout's task may revisit.
2. **Fit zones,** step 4: darktable's wands on its mask exposure and contrast compensations, Zone shift and Zone spread here, "auto-adjust the average exposure" and "auto-adjust the contrast", as one `Compute` end item (decision 107; [The page](#the-page)), drawn disabled until then. They solve for the compensations from the mask histogram's percentiles, which come with the `mask_histogram` readout (decision 19); what Fit zones does while the reading is not current is left to its build (`docs/engine.md`, Open questions, Auto).
3. **Show zones,** step 5: darktable's Display exposure mask, a toggle with the showmask icon, is an eye at the end of Fit zones' line on the Zones tab, drawn disabled as an action end item since the mask preview, a view mode (`docs/ports/toneequal.md`, Planned), is not built and no end item is a `View` yet; it becomes a `View` end item with the Viewer's view of the zones (decision 137).
4. **The on-photo editing,** step 6: darktable offers with the module focused: the cursor's readout of the mask's exposure, and scrolling over the photo to raise or lower the tones under it, which writes a smooth bump into the bands (`docs/ports/toneequal.md`, Tool binding notes). Both need on-photo controls (decision 16), shown in Apertrust while an Adjust photo mode of the tool's is on, since it has no focused tool (decision 124, planned); the cursor's readout will be a readout with an argument (decision 19).
5. **The tool's tooltip,** darktable's "relight the scene as if the lighting was done directly on the scene": a definition implies no message for the tool's own tooltip. Nor does darktable's message when the curve's fit fails, "the interpolation is unstable, decrease the curve smoothing", which the f64 fit never meets over the smoothing range; were it to fail, the graph would draw the bands joined by straight lines in the warning colour, and the operation would refuse to prepare.

## Design choices

- **Control ids:** the page's labels in snake_case (decisions 136 and 137), [Controls](#controls) giving each; the bands' are `ev_minus_8` to `ev_0`, and `--param toneequal.PARAM` keeps darktable's parameter names.
- **Curve smoothing:** stored as darktable's slider shows it, `s`. The binding computes σ = √2^(1 + s) in f64, rounded once to f32, so every platform binds the same σ; the schema's limits are the slider's ends exactly, so no clamp is needed.
- **Smoothing passes:** a number from 1 to 20 shown without decimals, bound as the nearest whole number, darktable's integer field. The definition format has no whole-number kind of control.
- **The bands' labels and full names:** darktable's labels, "−8 EV" to "+0 EV", with its minus sign U+2212. The full name adds darktable's word for the tones, its `$DESCRIPTION` ("−8 EV, blacks"). The promise says which tones, since darktable has no tooltip.
- **Show zones:** no control, since no edit stores a view mode (rule 10); an action end item drawn disabled, as Fit zones is a `Compute` end item, both on the Zones tab's first line, whose row has no start.
- **The filter's rows:** `Row::When`s over Preserve details, which sits between them: Zone spread above it for the Full options, Smoothing size and Follow edges below it, and Smoothing passes and Zone steps under Brightness from, for every filter, as darktable's `show_guiding_controls` has it.
- **Show as:** the Tones tab lists itself in `ProcessingDefinition::show_as` and holds both views' rows, the page drawing one by the view the app keeps (decision 137; `docs/gui.md`, Show as); the Zones tab has one view.
- **Row ids:** Q, for tone eQualizer, since E, C, B, P, T, W and H are taken.
- **The graph's row:** `Row::Custom` with `Widget::Equalizer` over the nine bands, as decision 19 has a custom row carry a readout. It is a second view of controls that have rows of their own, which `ProcessingDefinition::check` allows beside them: one equalizer a control at most, over number controls, the equalizer the only widget allowed so until another needs it. The curve is `ProcessingTool::curve` of the first band, and the drag's reach `ProcessingTool::curve_width`, a provided method.
- **The graph while the tool is off:** the curve its kept values give (decision 115), as on: `ProcessingTool::curve` gives the curve the operation renders with them, darktable's ripple at the defaults, Q1, as darktable's graph draws it (decision 31).
- **A drag's step:** darktable's: the bands raised by its falloff at the exposure the pointer left, with no limit, then each set to the correction at its node of the curve they give, which keeps it within ±2 EV. So a drag depends, as darktable's does, on how many steps the pointer took. The widget keeps the bands unrounded through the gesture, and the renderer rounds what it sends to the two decimals the sliders show. The falloff alone would leave the nodes off the curve, by up to 0.05 EV at the default smoothing and 0.24 EV at a smoothing of −1.
- **A fit that fails:** the bands joined by straight lines in the warning colour, darktable's orange, and a drag's step undone, ending the drag, as darktable's; the operation refuses to prepare. Over the smoothing range the f64 fit never fails. Where the tool's code panics instead, the graph draws no curve and a drag moves nothing.
- **The keys:** one focus stop, as the curve's, with the keys [above](#the-bands-graph). darktable's graph takes no keys.
- **What a screen reader hears of the warnings:** the graph's description says where the zones overflow the bands ("The photo's shadows go past the −8 EV band."), before the keys.
- **The reset:** a double-click, darktable's, resets the nine bands, each with `ResetControl`, which also releases their marks.
