# White Balance

## In short

### What the tool is

White Balance is the tool `white_balance`, version 2. The person uses it to set the colour of the light the photo was taken in, so white comes out white (`tool-white_balance-description`, [gui.md](../gui.md#the-headers-tooltip)). It is darktable's white balance module over the raw-stage operation `temperature` (raw 3, [../ports/temperature.md](../ports/temperature.md); decision 27). Every raw runs the operation, so the tool adds none.

- **The page** is Apertrust's own over darktable's processing (decisions 27 and 131). White Balance is where the light is set, and Colour Calibration follows it unless the person chooses a light there. The processing is darktable 5.8's, ported from master ahead of its tag ([The move, from darktable's master](#the-move-from-darktables-master)).
- **Where it is shown:** the Complete workspace's Adjust tab, first, before Colour Calibration (decision 38). It works on the background only (row W8).
- **A change runs the raw stage and demosaic again** (decision 12). The light the photo is adapted for is Colour Calibration's Adaptation tab's, From White Balance by default, so a move here changes the photo.
- **Auto adjust** is a compute over an estimator of Apertrust's own: the light along the daylight locus under which the most of the photo comes out grey (decisions 143 and 156; [Auto adjust](#auto-adjust)). It is exclusive with Colour Calibration's.

### The page and its controls

Light is a preset row with the picker ◎ at its end. Temperature and Tint sit under it with no label above, and the closed group Raw multipliers holds the coefficients. There is no Finetune and no button bar. [Controls](#controls) has every row and what it shows when.

| Control id | Label | Range or choices | Default | Operation parameter |
| --- | --- | --- | --- | --- |
| `light_presets` | Light, with the picker `spot` at its end | As shot, Pick an area…, the camera's presets, Custom, Calibration reference (ids `as_shot`, `picked_area`, `custom`, `calibration_reference`, then darktable's 90 preset names) | As shot | none of its own: it writes `red`, `green`, `blue`, `emerald` and `light` |
| `temperature` | Temperature | 1901 to 25000 K, 1 mired a step | As shot's | none: a view of `red`, `green` and `blue` |
| `tint` | Tint, shown as −100·ln(tint) | −84 to +200, 0 neutral, + more magenta | As shot's | none: the same view |
| `red`, `green`, `blue` | Red, Green, Blue, in Raw multipliers | 0 to 8 on the slider, 0 to 1,000,000 held | The as-shot coefficient over green | `red`, `green`, `blue` |
| `prepare_for_colour_calibration` | Prepare for Colour Calibration, in Raw multipliers | on or off | On with a colour matrix, off without | `late_correction` |

- **`light`** has no row of its own: Light shows it. A camera preset is written as the operation's `camera` in `preset`. **`emerald`** is not ported and takes only its default.
- **Temperature and Tint** are darktable's model of the coefficients through the camera matrix. They are a lossless view, with nothing stored under them, and are unavailable on a photo without a colour matrix.
- **Temperature's track** is on the person's Temperature Scale, a preference in ⋯ (Temperature Scale ▸: Two-Part, the default, Logarithmic or Even), not part of the edit. It moves where a temperature sits along the track, the track's colours with it, and nothing else ([Design choices](#design-choices)).
- **Light's options** write the coefficients and `light` as they are, with no follow writes. Moving a coefficient, Temperature or Tint writes `light` Custom (user modified) in the same change.
- **The main controls** (decision 152) are Light with its picker, Temperature and Tint. More (1) holds Raw multipliers ([Main controls](#main-controls)).
- **A warning line under Tint** shows whenever it warns, with its Fix action in the doubled state ([The page over darktable 5.8](#the-page-over-darktable-58)).

### Rules a change keeps

- **At its defaults the tool sets nothing.** `bind` returns nothing, and the plan, the cache keys and the frame are as with no edit (row W0).
- **Off is a plain skip** (decision 115). `temperature` leaves the plan, so nothing is applied: coefficients 1 and no late correction, as darktable master's disabled module (`off_plans_no_temperature_and_no_late_correction`, [Off](#off-decision-115)). On, at any coefficients, it runs its pass.
- **One owner per parameter.** The tool owns every `temperature` parameter. `--param temperature.red` is refused, and an edit that holds one that way drops it with a warning.
- **Temperature and Tint commute.** They describe one quantity with the coefficients, so they set it last-wins, and either order gives the same coefficients (row W2).
- **The values are darktable's.** The model is `apertrust_color::white_balance`, held to darktable's `_mul2temp` and `_temp2mul` (row W4), the sliders are darktable's but for Tint's scale, and darktable's sidecars bind to its own parameters (row W7).
- **The coefficients hold more than the sliders show.** Temperature and Tint can reach coefficients past 8, which the parameters hold up to the operation's 1,000,000 and the operation renders. The session refuses a coordinate that gives a negative coefficient or one past a million.
- **User modified's memory is the session's.** It holds one set of coefficients per open photo, never in the edit or its history ([User modified's memory](#user-modifieds-memory)).
- **A pick writes what darktable's `color_picker_apply` writes,** and no follow write runs after it. It is one step of source Auto ([The picker](#the-picker)).
- **White Balance never writes Colour Calibration's illuminant.** In the handed-over state Light reads From Colour Calibration, and the auto adjust hands the light back first.
- **Rows that cannot work are disabled, saying why.** A monochrome raw has every row disabled with its reason, and a photo without a colour matrix has Temperature and Tint disabled with theirs.

### Built and planned

- **Built:**
  - the tool with rows W0 to W9, the picker (W15), Tint as shown, the painted tracks and As shot in the tooltips (W16);
  - the camera's presets with no Finetune (W10 to W13);
  - the move from darktable's master (tasks 9 to 14);
  - the page over darktable 5.8 but for Light's Auto: the first view, Light's list, Raw multipliers, the handed-over state, the doubled state with Fix, and the page without a colour matrix and on a monochrome raw;
  - the auto adjust with rows W17 and W18, measured on Cube++.
- **Planned:**
  - Light's Auto, which runs the same estimator as the wand;
  - the estimator's readout hosted while White Balance is off;
  - the check against darktable 5.8.0 at its tag;
  - coefficients that are negative or past a million, which the session still refuses;
  - the CLI's coordinates in `--set` and its `--preset`;
  - the Photo menu's Auto Adjust ▸;
  - Copy Edit leaving White Balance out (`ProcessingDefinition::copy_safe`) until Copy Edit and Apply Edit check the camera;
  - the hand checks against darktable's panel (W14 and the picker's), left to the maintainer;
  - the corpus run `off_on_the_corpus`, waiting for the corpus helper.

### Where the code and tests are

- `crates/tools/src/processing/white_balance.rs`: the definition, with `white_balance/camera_presets.rs` and the unit tests in `white_balance/tests.rs`.
- `crates/tools/tests/white_balance.rs`: the rows, the corpus's in `w_rows_on_the_corpus`.
- `crates/engine/src/session/tests/auto_adjust.rs`: row W17. `crates/app/src/tests/white_balance.rs`: the page's frame tests.
- `crates/color/src/white_balance.rs`: darktable's model of temperature and tint. `crates/color/src/light_estimate.rs`: the auto adjust's estimator.
- The operation: `crates/op/temperature`, specified in [../ports/temperature.md](../ports/temperature.md).
- The camera's presets: `data/wb_presets.json`, darktable's file read by `crates/raw/src/white_balance_presets.rs`.
- `crates/golden/src/white_balance_measure.rs`: the estimator's measurement on Cube++.

### Checking a change

- `cargo test -p apertrust-tools --test white_balance` runs the rows. On the raw.pixls.us corpus, set `APERTRUST_RAW_CORPUS` and run `cargo test -p apertrust-tools --test white_balance on_the_corpus -- --ignored` (31 colour raws). A bare `--ignored` also runs W3, which is known to fail.
- `cargo test -p apertrust-engine w17` runs the auto adjust's session rows.
- `cargo run --release -p apertrust-golden -- raw-run` compares the raw stage with darktable-cli, `--reference master` against darktable's master and `--reference next` against 5.8.0.
- `cargo run --release -p apertrust-golden -- pipeline --off white_balance` checks the tool turned off, on the Canon EOS 90D.
- `cargo run --release -p apertrust-golden -- white-balance-measure` measures the estimator on the Cube++ raws fetched by `tools/fetch-cube-plus-plus.py`.

## Details

### Status

Tool `white_balance`, version 2. Background only. Its auto adjust is a compute over an estimator of Apertrust's own, the light along the daylight locus under which the most of the photo comes out grey ([Auto adjust](#auto-adjust); decision 156); Light's Auto comes with the page over darktable 5.8.

Its header's tooltip says what it is for (`tool-white_balance-description`, [gui.md](../gui.md#the-headers-tooltip)): "The colour of the light the photo was taken in, so white comes out white."

It is darktable's white balance module as its page has it, over the raw-stage `temperature` operation (raw 3, `docs/ports/temperature.md`; decision 27). Every raw runs the operation, so the tool adds none. It has no first step, and at its defaults it sets nothing and leaves the plan, the cache keys and the frame as they were.

A change runs the raw stage and demosaic again (decision 12; `docs/engine.md`, Pipes). The light the photo is adapted for is Colour Calibration's Adaptation tab's (`colour-calibration.md`), as in darktable's scene-referred workflow. At its default, From White Balance, it is the light of the coefficients this tool applies, so a move here changes the photo, as in darktable's master.

Its page is Apertrust's own over darktable's processing (decision 27; decision 131, its first kind): White Balance is where you set the light, and Colour Calibration follows it, unless you choose a light there yourself. Four pieces are built over the reference release: Tint shown as −100·ln(tint), the painted tracks, As shot in Temperature's and Tint's tooltips and the Temperature Scale of Temperature's track. The rest follows the move of its processing from darktable's master, ahead of 5.8.0's tag, which makes White Balance the place to set the light ([The page over darktable 5.8](#the-page-over-darktable-58)).

**Status:** built, in `crates/tools/src/processing/white_balance.rs` (decision 27), after Demosaic in `TOOLS`. The app draws it from its definition (`docs/gui.md`, Tool panels from definitions). Its tab is the Complete workspace's Adjust, first, before Colour Calibration (decision 38). darktable's model of temperature and tint is `apertrust_color::white_balance`. Its id is its operation's ([README.md](README.md), rule 1).

- A first-pass table (decision 22): the rows every table has, and darktable's match.
- Every row is a test in `crates/tools/tests/white_balance.rs`, the corpus's in `w_rows_on_the_corpus`; [Results](#results) gives what they measured.
- One proposed bound fails where darktable's own model does: W3's 0.01 K, kept as an ignored test (decision 30). A coefficient reset control by control leaves darktable's own state, as built, which renders as no edit (W1).
- Its auto adjust is a compute over decision 156's estimator ([Auto adjust](#auto-adjust)): W17 is the session's, in `crates/engine/src/session/tests/auto_adjust.rs`, W18 a test in `crates/tools/tests/white_balance.rs`.
- Its picker is built (decision 79, [The picker](#the-picker)). Its button ◎ at Light's end and Light's Pick an area… turn it on. Its pick sets the coefficients that make the area neutral, where every channel's mean is above darktable's 0.001 floor and every coefficient inside 0 to 8 (W15).
- Temperature and tint reach coefficients past the sliders' 0 to 8 on every corpus camera. The coefficients hold them, as darktable's parameters do, up to the operation's 1,000,000, and the operation renders them as stored (W19); the sliders keep darktable's 0 to 8. The session still refuses a coordinate that gives a negative coefficient or one past a million ([Gaps](#gaps)).
- The [design choices](#design-choices) are settled.
- Measures and test images are in [README.md](README.md).

### Controls

Each control is darktable's parameter as it is, its default the operation's for the photo (`Operation::defaults`, darktable's scene-referred `reload_defaults` at the master commit decision 27 names). On a raw, the default is the as-shot coefficients over green, as shot, with the late correction where the camera has a colour matrix and without it otherwise. On an image that is not a raw, which Apertrust does not open yet, every coefficient is 1, as shot, with no late correction.

darktable's page, top to bottom: the button bar, Settings, Finetune, the SCENE ILLUMINANT TEMP label with Temperature and Tint, and the closed Channel coefficients group, which Apertrust calls Raw multipliers. As built, the page over darktable 5.8 (decision 27): Light, darktable's Settings renamed, with its picker ◎ at its end and the camera's presets among its options ([below](#the-cameras-presets)), then Temperature and Tint with no label above them, and the group. There is no Finetune and no button bar: Light's options and ◎ take its place.

The sections below name Light's options by darktable's words where they describe its code: from image area, user modified and camera reference, which the page shows as Pick an area…, Custom and Calibration reference.

| Control | Row | Kind and range | Default | Parameter |
| --- | --- | --- | --- | --- |
| `light_presets` | Light, a preset row (`Row::Preset`), first, the picker `spot` at its end (`End::Picker`, ◎); its list as `PresetRow::layout` sets it: As shot, Pick an area…, the camera's heading and presets, Custom, a separator, Calibration reference | Not stored: options `as_shot` (as shot), `picked_area` (Pick an area…, darktable's from image area), `custom` (Custom, user modified) and `calibration_reference` (Calibration reference, camera reference), each writing `red`, `green`, `blue`, `emerald` and `light`, as shot and user modified `prepare_for_colour_calibration` too; then, under a heading with the camera's maker and model, the camera's presets (`PresetRow::listed`, the photo's listed by `ProcessingTool::listed`, each id one of darktable's 90 names'), each writing the same five, or `light` alone (decision 27) | Shows "as shot" | None |
| `temperature` | Under Light, with no label above: a coordinate of the view `temperature_tint` of `red`, `green` and `blue` | 1901 to 25000 K, no soft range, 0 decimals, stepping by 1 mired, as darktable master's; its track painted blue at the left to amber at the right, a value placed along it by the person's Temperature Scale; its tooltip ending with the photo's As shot value ("As shot: 5139 K"); unavailable without a colour matrix | As shot's | None |
| `tint` | In the same group: the view's other coordinate | Shown as −100·ln(tint) of darktable's tint (0.135 to 2.326, below 1 magenta): −84 to +200, 0 neutral, + more magenta, no soft range, 0 decimals, step 1, about darktable's 0.01; a lossless view, nothing stored under it; its track painted green to magenta; its tooltip ending with the photo's As shot value; unavailable without a colour matrix | As shot's | None |
| `red`, `green`, `blue` | The Raw multipliers collapsible group, closed at first, before Prepare for Colour Calibration | Number, 0 to 1,000,000, holding what temperature and tint give past 8 as darktable's parameters do; its slider darktable's 0 to 8 (`Slider::hard`), which a drag, a key and a typed value keep to, no soft range, 3 decimals, step 0.1; a coefficient past 8 shows as itself, "10.815", the handle at the track's end, where darktable's slider shows 8.000 | The as-shot coefficient over green, held to 0 to 8 | `red`, `green`, `blue` |
| `emerald` | None of its own: Emerald, which darktable shows on a four-colour sensor alone; Light writes it | Number, 0 to 1,000,000, as the operation's `various`, 3 decimals; not ported (`Control::unported`), so it takes only its default, temperature porting no four-colour sensor | The fourth as-shot coefficient, or 1, which it is on every corpus raw | `various` |
| `light` | None of its own: Light shows it with the coefficients | Choice: darktable's four, `as_shot`, `picked_area`, `custom`, `calibration_reference`, then darktable's camera presets by name, 90 ids from darktable's names (`CAMERA_PRESETS`, decisions 27 and 136), the photo listing its camera's (`ProcessingTool::options`); darktable stores a camera preset's position in its list instead. One more is not ported (`Control::unported`), never offered or written: the operation's `unknown`, darktable's stored coefficients with no mode | `as_shot` | `preset`, a camera preset written as the operation's `camera` |
| `prepare_for_colour_calibration` | Prepare for Colour Calibration, a toggle (`Row::Toggle`) ending the Raw multipliers group; disabled, not hidden, while Light is Calibration reference (`ProcessingTool::available`), its tooltip then "Calibration reference needs no preparation." (`ProcessingTool::unavailable`, reported as `ToolState::unavailable`) | Bool; Light's as shot and user modified write it on where the camera has a colour matrix | On with a colour matrix, off without | `late_correction` |

**Light** writes what darktable's `_preset_tune_callback` writes, all four coefficients (`_temp_params_from_array`) and `light`:

- `as_shot`: the as-shot coefficients, `light` as shot and the late correction as the defaults hold it, so colorin completes it (decision 21).
- `calibration_reference`: the camera's D65 coefficients (`_calculate_bogus_daylight_wb`, the temperature port's daylight multipliers, Emerald's 1, darktable's being no number on a three-colour sensor) and `light` camera reference, which never takes the late correction; it is left as it is.
- `picked_area`, from image area, turns the picker on as an area ([The picker](#the-picker)), as darktable's `_preset_tune_callback` presses the picker's button (`temperature.c:1921-1924` at the commit decision 27 names). It is an option that turns a picker on (`PresetRow::pickers`), never applied: `ProcessingTool::preset` gives `None`, so `ApplyPreset` refuses it. It is offered wherever the photo can be edited, as a picker button is. Chosen while the picker is on, it does nothing, as darktable presses the button only when it is not active. Any other option turns the picker off, as `dt_iop_color_picker_reset` does (`:1900-1901`), since the session turns a tool's picker off when `ApplyPreset` changes its tool. A pick stores it (After a pick, below). A script turns the picker on with `PhotoModeCommand::On`.
- `custom`, user modified: the four coefficients darktable's panel last remembered for the open photo (`mod_coeff`, `_preset_tune_callback`, `temperature.c:1925-1929` at the commit decision 27 names). Also `light` user modified and the late correction as as shot writes it, as one step like the other options. The memory is the session's, one per open photo, never in the edit or its history, gone as the photo closes (decision 27; [User modified's memory](#user-modifieds-memory)).

As shot, camera reference and user modified are offered on every photo, as darktable lists them. Without a colour matrix, camera reference writes darktable's D65 coefficients then, every one 1, darktable's own. Its `reload_defaults` looks for the camera's Daylight preset there, but compares the file's names, which its reader lowercases, with "Daylight" and "DirectSunlight", so it never finds one (decision 27).

**Its label** is the mode, as master's `gui_update` names it (`temperature.c:1341-1447` at the commit decision 27 names), the tool overriding `matching`:

- as shot and camera reference by the stored `light` alone, whatever the coefficients, which they never apply (`_own_coeffs`);
- where the stored `light` is one of the camera's presets, that preset if its coefficients match (decision 27, [below](#the-cameras-presets));
- user modified otherwise, from image area while its pick holds it (After a pick).

darktable's stored coefficients with no mode, `preset` unknown, take as shot or camera reference where they equal the photo's within `dt_dev_equal_chroma`'s 1e-5; the tool never holds them (`light` above), and the operation applies them so.

**After a pick** (decision 79, [pickers.md](../pickers.md#the-first-passs-pickers)), Light shows "Pick an area…", the `light` the pick stored, as darktable's combobox shows it at once (`temperature.c:2062` at the commit decision 27 names): `matching` names `picked_area` while the stored `light` is `picked_area`, before its other checks. That lasts only in the session it was picked. Whenever darktable redraws the module, which it does when history is read again, not when the module is expanded, its `gui_update` labels it by the rules above. From image area is no mode of its own there, so a pick reads "Custom" (`DT_IOP_TEMP_USER`, `:1447`), whatever its coefficients:

- **When:** whenever history's saved state is read again, as darktable redraws the module then:
  - as the photo opens;
  - after Undo, Redo or a `GoTo`;
  - after Compress, Truncate and Discard History;
  - as a newer file is taken in.

  It never happens right after a pick or a Light change. A photo open for viewing only is redrawn too, in the session alone, which never writes it.
- **The stored setting** from image area becomes user modified, as darktable sets `p->preset` (`:1447`; `ProcessingTool::redrawn`, applied by the session's `Edit::redraw`). It goes into the session's edit and is saved only with White Balance's own next change, as darktable's parameters reach its history only with the module's next history item. Another tool's change is measured from the fold as read and leaves White Balance's step alone. It is never a history step of its own, and nothing is written on open (decision 77). Any other stored setting is left as it is, as the label only names it.

An option writes its values as they are, with no follow writes, as `_preset_tune_callback` writes its parameters without `gui_changed`.

**Temperature and tint** are darktable's model of the coefficients (`_mul2temp`, `_XYZ_to_temperature`, `_temp2mul`), a view ([README.md](README.md), rule 6) with two coordinates over three coefficients whose scale the model drops:

- `view`:
  - CAM = 1 / coefficient (0 where a coefficient is not positive);
  - XYZ = CAM_to_XYZ · CAM, through the camera's colour matrix as darktable's `dt_colorspaces_conversion_matrices_xyz` takes it (a DNG's embedded matrix where valid, else the camera's XYZ to camera matrix, inverted by darktable's pseudoinverse);
  - the temperature is the one between 1901 and 25000 K whose spectrum's XYZ has the same Z/X;
  - tint is that spectrum's Y/X over the coefficients'.
- A temperature's spectrum: over darktable's CIE 1931 2° observer (`src/external/cie_colorimetric_tables.c`, 380 to 780 nm):
  - a black body below 4000 K (Planck's law with darktable's two constants);
  - CIE daylight from 4000 K (S0 + m1 S1 + m2 S2 at the daylight locus's chromaticity, which darktable takes from lcms2's `cmsWhitePointFromTemp`; restated in Rust, with no lcms2, decision 5).

  Its XYZ is scaled to a largest component of 1.
- `unview`: that spectrum's XYZ with Y divided by tint, CAM = XYZ_to_CAM · XYZ, and the coefficients 1 / CAM over green's, so green is 1, as darktable's `_temp_tint_callback` writes them. `emerald` is left as stored: darktable writes 1 / 0 into it on a three-colour sensor, where nothing reads it.
- darktable bisects the temperature to 1 K. The view bisects to convergence in `f64`, so its round trip holds (W3). It reads darktable's temperature at darktable's 0 decimals but within a kelvin of a rounding. darktable clamps the read-back to the two ranges. The view reports where the coefficients put it, the field showing the value and the track at its end (rule 6).
- darktable's model is not monotone at 4000 K, where the light changes from a black body to daylight: Z/X rises with the temperature but steps down there, from 0.638165 just below to 0.611897 at it. So the temperatures from 3900.33 to 4102.41 K come in twins with the same Z/X, and the coefficients either gives read back as one of the two, as in darktable.
- On a photo without a colour matrix, temperature and tint are unavailable (decision 30), saying so ([The page over darktable 5.8](#the-page-over-darktable-58)), the coefficients' rows still there. The session reports the coordinates so (`CoordinateState::available`). The view reads the coefficients through sRGB's matrix meanwhile, darktable's for an image that is not a raw.

The view reads the camera, so the session's `Photo` carries the photo's image context to the app, whose pending display computes the view with the same context as the session (decision 27; `docs/engine.md`, Preset rows and lossless views).

**Tint as shown** (decision 27, the page's own): −100·ln(tint) of darktable's tint above, from −84 (2.326) to +200 (0.135), 0 neutral and + more magenta, a whole number with a step of 1, about darktable's 0.01. It is a lossless view of the same stored coefficients, nothing stored under it. Every stored tint in darktable's range shows and reads back as itself. One outside it, which coefficients far from any light give, a negative one among them, shows at the range's end, as darktable's slider clamps it (W16). `SetControl` on `tint` takes the shown scale, as the row does; `--param` and the stored coefficients are darktable's.

**The painted tracks** (decision 27): Temperature's runs blue at the left to amber at the right, the effect a move has on the photo; Tint's green to magenta, the colour alone saying which way, with no letters at the ends. They are painted always, the page being Apertrust's own, where darktable paints its tracks only under its coloured-sliders preference.

**As shot in the tooltips** (decision 27): Temperature's and Tint's tooltips end with the photo's As shot value, "As shot: 5139 K" and Tint's in its shown scale, read through the view from the as-shot coefficients. As shot is their default, and a double-click returns there, as a reset does.

**Light's tooltip** says what it is for: "The light the photo was taken in. Pick an area that should be neutral, or drag Temperature and Tint." Each option has one of its own (`PresetLayout::tips`): As shot "The camera's white balance for this photo. Pasted onto another photo, it uses that photo's own."; Pick an area… "Drag over something that should be white or grey."; a camera preset "The camera's own Cloudy setting."; Custom "Your own balance; brings back your last values for this photo."; Calibration reference "Sets the camera's reference light (normally daylight, D65) and leaves the scene's light to Colour Calibration." ◎'s says "Make an area neutral: drag over something white or grey", with its key, K. The header's says, after what the tool is for, "Colour Calibration follows it unless you set the light there."

**The binding** sets each control's parameter as it is, nothing at the defaults; a camera preset in `light` it writes as the operation's `camera` (decision 27).

**Follow writes** ([README.md](README.md), rule 13), each in the same change and history step:

- moving `red`, `green`, `blue`, temperature or tint writes `light` user modified, as darktable's `gui_changed` and `_temp_tint_callback` do;
- setting `light` itself, or resetting it, to as shot or camera reference writes the four coefficients Light's option writes, as darktable's `_preset_tune_callback` does, as shot the late correction too;
- from image area and user modified write none, their coefficients a pick's and the session's memory, which Light's options bring.

As shot and camera reference apply the photo's own coefficients whatever is stored, so these writes only keep the stored ones showing what is applied, as master's `gui_update` shows them (`:1364-1371`).

#### User modified's memory

darktable's panel keeps the coefficients a person last set, `g->mod_coeff`, with whether it has set them yet (`mod_temp` other than `-FLT_MAX`), and user modified writes them back. Apertrust mirrors that memory in the session, one per open photo, never in the edit or its history (decision 27). It does so through two hooks of `ProcessingTool` the session calls, `remember` and `recall`, at master's moments (`temperature.c` at the commit decision 27 names):

- **As the photo opens** (`Moment::Opened`, `change_image`, `:2374`): forgotten, not set (`_forget_user_modified_wb`, `:2188-2193`). The memory holds the defaults' four coefficients until the redraw that follows fills it, where master holds 1s, which nothing reads before that redraw.
- **Redrawn** (`Moment::Redrawn`, `gui_update`, `:1449-1454`), wherever `redrawn` runs, as the photo opens and whenever history's saved state is read again. Where the label works out as user modified, or the memory is not set yet, the four coefficients the edit holds now are set; otherwise the memory is left as it is. So Undo and Redo keep the coefficients last set while they land on As shot, Calibration reference or a camera preset the label finds, and Custom then gives them back.
- **A coefficient, Emerald, temperature or tint moved** (`Moment::Moved`, `gui_changed`, `:1845`, and `_temp_tint_callback`, `:1821-1830`), set or reset by a command: the four coefficients the move leaves, set. Temperature and tint leave them normalised to green 1, as `unview` writes them. A coefficient's move leaves them as it is, as `gui_changed` copies the parameters. Prepare for Colour Calibration moves none, as `gui_changed` returns for its checkbox.
- **User modified chosen** (`recall`): the memory's four coefficients and `light` user modified, one `ApplyPreset`, which turns the picker off as any option other than from image area does.
- **Reset of White Balance** (`Moment::Reset`, `ResetTool`): forgotten, as darktable's reset button runs the module's `gui_reset` (`:2385`), then redrawn, so the memory holds the coefficients the reset leaves, the as-shot ones.
- **Reset of the edit** (`Reset`, where it changes the edit): a redraw alone, as darktable reads history again after discarding it, so a memory already set is kept.

A pick and another option move no memory, as darktable's callbacks for them leave `mod_coeff` alone. A refused `Step` and a cancelled gesture put the memory back as they put the edit back. Where a newer file was taken in during the gesture, the edit the cancel puts back is rebased on it and its memory redrawn with it. darktable's presets menu runs `gui_update` too. So applying a tool preset from it, when that command comes, redraws White Balance's memory as Undo does.

**Commands.**

- A script sends `SetControl { tool: "white_balance", control: "temperature", value: 5500 }`: the session holds tint, writes the three coefficients and `light` user modified.
- `ApplyPreset { tool: "white_balance", preset: "light_presets", option: "calibration_reference" }` gives camera reference; `option: "custom"` the coefficients the session remembers.
- `apertrust-cli edit --set white_balance.red=2.1` sets a coefficient and `light` user modified, as `SetControl` does.
- `--param temperature.red` is refused, since the tool owns it, and a value an edit holds that way is dropped with a warning.
- `PhotoMode(On { mode: Tool { tool: "white_balance", mode: "spot" }, area: true, .. })` turns the picker on, as Light's from image area does; `ApplyPreset` of `picked_area` is refused.

#### The picker

`spot`, darktable's "from image area" (`dt_color_picker_new_with_cst(self, DT_COLOR_PICKER_AREA, NULL, IOP_CS_NONE)`, `temperature.c:2219-2220` at the commit decision 27 names). It is:

- an area, never switched to a point on the photo, which would read one photosite, a Ctrl-click there a plain click (decision 105);
- not denoised;
- read at `temperature`'s input in no space of its own, so the mosaic per CFA colour (`Space::Operation`);
- not keep-active;
- writing `red`, `green`, `blue` and `light`, reading no setting.

Its places: Light's ◎, a button at the row's end (`End::Picker`), and Light's Pick an area… in the list, a second door (`PresetRow::pickers`, which the check counts as no place of its own where the row ends in the picker). Its words: `tool-white_balance-picker-spot-label` "Pick an area", which the viewer bar shows as "White Balance · Pick an area" with the area sentence, and `-promise` "Pick an area that should be neutral grey".

**Its pick** (`ProcessingTool::pick`, darktable's `color_picker_apply`, `temperature.c:2043-2064`), on the reading's input mean `m`, one channel per CFA colour:

- `g = m[1] > 0.001 ? 1 / m[1] : 1`;
- each of red, green and blue `clamp(((m[c] > 0.001) ? 1 / m[c] : 1) / g, 0, 8)`, darktable's own bound;
- then green 1, and `light` `picked_area`, so Light reads Pick an area… ([After a pick](#controls)).

**Where neutrality is not reached:** a channel whose mean is 0.001 or below takes 1 in place of its inverse. A coefficient past 0 to 8 is held at the bound, as darktable's rule does. So such an area does not come out neutral. W15 holds where every mean is above the floor and every coefficient inside the bound.

Nothing else is written, and no follow write runs after it ([pickers.md](../pickers.md#what-a-pick-writes)); an area with no red photosite writes nothing, as darktable returns on an empty reading. A pick is one step of source Auto, undoable as any change. The raw stage runs at full resolution, so the mean is over the export's photosites, not darktable's downscaled preview ([pickers.md](../pickers.md#the-scale)); a picker whose operation runs in tiles reads nothing.

**From the well** (decision 104; built, 104.6): the White Balance picker cursor, `tool-white_balance-cursor-spot` on K, its icon `pick-white-balance` (the pipette with a thermometer), turns `spot` on as Light's from image area does, the same `PhotoModeCommand::On`. The pick applies at once from the area the picker holds. Then it follows the area live as it is moved or drawn anew on the mosaic at full resolution, writing the coefficients and from image area as above. The cursor stays chosen while the picker is on ([cursors.md](../cursors.md#a-cursor), [pickers.md](../pickers.md#on-the-photo)). Where the operation runs in a tiled viewport's tiles it reads nothing and writes nothing, as the picker does.

**Deliberate differences:**

- darktable writes the fourth coefficient too. Emerald (`emerald`) is not ported and stays as it is: nothing reads it on a three-colour sensor, and temperature ports no four-colour one.
- Choosing from image area in darktable stores `picked_area` with the old coefficients and adds a history item before the picker is pressed (`_preset_tune_callback`: `_update_preset`, `:1911`, the picker pressed, `:1921-1924`, then `dt_dev_add_history_item`, `:2040`). Apertrust writes nothing until the pick; the end state is the same.
- Only `picked_area` is redrawn ([After a pick](#controls)), where master's `gui_update` (`:1361-1447` at the commit decision 27 names) writes back what it labels `unknown`, which the tool never holds. It also writes back user modified into a stored camera preset the coefficients no longer match. Such a preset reads Custom here too, its stored `light` left as it is; the render is the same.

#### The camera's presets

Decision 27, with no Finetune, built ([Build](#build)). It follows darktable's `src/iop/temperature.c` (`_generate_preset_combo`, `_preset_tune_callback`, `gui_update`, `_find_coeffs`, `reload_defaults`) and `src/common/wb_presets.c` (`dt_wb_presets_init`, `dt_wb_preset_interpolate`), read at the reference release. The X-T5, a D850 and the X-E4 are still to be checked against darktable's panel by hand (W14).

**No Finetune** (decision 27). darktable's Finetune slider tunes a camera preset by whole steps of a mired; Temperature gives the same steps in kelvin, and the row would appear and disappear with the preset. A preset applies at its untuned entry, and an edit whose coefficients are a preset's at another tuning, as a darktable edit finetuned in its panel, reads as plain coefficients, user modified (Custom), its render unchanged.

**The data** (built). darktable's `data/wb_presets.json`, carried verbatim at `data/wb_presets.json` (decision 45) and parsed once by `apertrust-raw` as darktable's reader reads it:

- each preset's name lowercased (`g_utf8_strdown`);
- a missing `tuning` read as 0;
- the four channels as the file gives them, in the file's order.

`apertrust-raw` looks the decoded camera up by darktable's names, its `make` and `alias`, then its `make` and `model`, exactly, as darktable matches `camera_maker` and `camera_model` with `strcmp`. Where darktable's spelling differs from rawler's (Nikon's `Z 6_2`, `OM System`, Fujifilm's `GFX100S`; decision 27, [plugins.md](../plugins.md#the-cameras-names)), `apertrust-raw` writes darktable's names (task 2). It gives the camera's entries with the decode (`RawImage::white_balance_presets`), and the engine copies them into the image context, `Camera::white_balance_presets`.

The file lists 486 models of 16 makers, 20,345 entries and 90 names. rawler's names reach 438 of the models, 20 of them corpus cameras (22 samples). darktable's spellings bring 12 more, 450 in all, the OM-1 Mark II of the corpus among them (21 corpus cameras, 23 samples). rawler knows none of the other 36.

**The ids.** The `light` control's options are darktable's four, then the one not ported, then darktable's 90 names, each an id from its name (`CAMERA_PRESETS`; decision 136), in the order the file first gives them.

- An id is the name with each run of characters other than a to z and 0 to 9 replaced by one underscore, and none at the ends: `cool white fluorescent` is `cool_white_fluorescent`, `high temp. mercury-vapor fluorescent` is `high_temp_mercury_vapor_fluorescent`, `flash (auto mode)` is `flash_auto_mode`, `black & white` is `black_white`.
- A kelvin preset, a number then `k`, is `kelvin_` and the number: `5000k` is `kelvin_5000`.
- A test holds the list to the file's names, one to one.

darktable's master stores the list's position (5 on, after the four and the camera's heading), which names another preset on another camera or with another file. The id means the camera's Daylight on every photo, as decision 30 has a choice's options. The binding writes the operation's `preset` as `camera`, an option standing for darktable's positions 5 on, which applies the stored coefficients with the late correction as stored, as master's `_wb_from_params` reads `preset` only for As shot and Camera reference. An id the photo's camera does not list is kept, as decision 30 keeps a choice's option.

**Their words.** Each id's label in sentence case and British spelling (Daylight, Cool white fluorescent, High temp. mercury-vapour fluorescent, Flash (auto mode)); a kelvin preset its temperature with K (2500 K). They are `tool-white_balance-preset-light_presets-listed-<id>`, the listed option's label (`ListedLabel::Message`), and `tool-white_balance-control-light-option-<id>`, in en-GB, uk and pl, darktable's own Ukrainian and Polish translations of its standard names a reference for the drafts.

**The list** (`ProcessingTool::listed`, darktable's `_generate_preset_combo`, on a raw): one listed option per name, its id the name's and its label the name's words. They come in the order the camera's entries give the names, each name's entries contiguous in the file (a test holds it). There are at most 50, which no camera reaches (the Coolpix P1000 has 44). After the four, the panel draws a heading with the camera's maker and model, darktable's combobox section `camera_maker camera_model`, then the options; nothing when the camera has no presets. `ProcessingTool::options("light")` gives the four and these.

**A preset's untuned entry.** A preset's entries run from its lowest tuning to its highest; 1,280 of the file's presets have tunings, in 177 models, and 381 of them have gaps between their tunings. A preset whose first entry's tuning is 0 has no tunings, whatever follows: the DiMAGE A1's Shade, at 0 then 2. Two runs are odd: the EOS 77D's Flash, from −9 up to 0 and back down to −9, and the DMC-G2's Cloudy, at 0 twice.

**Applying preset P** (`ProcessingTool::preset`, darktable's `_preset_tune_callback` at a tuning of 0) writes `red`, `green`, `blue`, `emerald` and `light`:

1. among P's entries from its lowest to its highest, the first whose tuning is 0: its first three channels, each as `f32`;
2. else two consecutive entries of P with tunings a < 0 < b: darktable's `dt_wb_preset_interpolate` in `f64`, for each of the three, then `f32`, with
   - c = 1 / ((1 − s) / c_a + s / c_b);
   - s = clamp((0 − a) / (b − a), 0, 1);
3. else the coefficients as they are, so only `light` changes, as darktable's callback leaves them (its `break`, commented "hysteresis"; reported upstream): the option writes `light` alone, and the row's other controls keep their values ([engine.md](../engine.md#a-photos-options)).

Green is the file's, not normalised: 207 entries, of 135 presets, have green other than 1. `emerald` is 1, Emerald being a control not ported that takes only its default, where darktable writes the fourth channel, 0, which nothing reads on a three-colour sensor. `light` is P. A coefficient past the sliders' 8 is stored as it is, as darktable stores a preset unclamped; only one outside the control's 0 to 1,000,000 gives `None`, which the option refuses, and no preset of the file does. The Olympus C5050Z's White fluorescent and Incandescent have 8.094 and 8.067 in blue at +7, which only a Finetune would apply and the tool has none. Given at 0, as a file with no tuning would, they are applied as they are (W10). It runs no follow writes, as `_preset_tune_callback` runs without `gui_changed`.

**The label** (`ProcessingTool::matching`, master's `gui_update` at a tuning of 0, comparing the first three coefficients as `f32` within 1e-5, `dt_dev_equal_chroma`):

1. `light` as shot or camera reference: that mode, whatever the coefficients;
2. `light` a camera preset: what applying it writes, above, equal: that preset; else, as for any other `light`, user modified.

On 56 of the file's 486 models two presets write the same coefficients (the X100S's Daylight and Underwater). On 108 two presets' entries meet at some tuning. So the stored name tells them apart, as darktable's stored position does, and the coefficients alone could not. Master tries the stored preset first, then every preset of the list, for a saved camera preset its own tunings do not match; with no finetune, Apertrust's label tries the stored one alone. This design is checked against master's `gui_update` when the camera's presets are built ([Build](#build), task 8).

**The operation's fallback** (`_find_coeffs`, built). A raw with no usable as-shot multipliers and no colour matrix takes the camera's first entry, whatever its name and tuning (an EOS R5's Daylight at −9). Its first three channels over green's, the fourth green's, come before darktable's 2, 1, 1.5: `apertrust_color::as_shot_multipliers` takes `white_balance_presets`' first entry, so the operation's defaults and the tool's agree (W13). No corpus raw lacks a matrix.

A script sends `ApplyPreset { tool: "white_balance", preset: "light_presets", option: "cloudy" }` for the camera's Cloudy.

#### Sliders against darktable

Read from darktable's `src/iop/temperature.c` (`gui_init`; the params' `$MIN` and `$MAX`), with the step `dt_bauhaus_slider_get_step` gives a slider created with none ([README.md](README.md), Sliders against darktable). The tool's source holds its definition to this table through `testing::slider_differences`, and only Tint differs, shown in a scale of the page's own (decision 27). Temperature's track places a value by the person's Temperature Scale, which the table does not see: `Curve::Temperature` places a value as darktable's linear curve does until the app gives it a scale. The coefficients step by 0.1: `dt_bauhaus_slider_get_step` over 0 to 8 gives 8 / 100, 0.08, whose power of ten is 0.1, under the half-decade that would make it 0.05.

| Slider | darktable: range, soft range | Digits | darktable's step | Apertrust: range, track | Decimals, step | Differs |
| --- | --- | --- | --- | --- | --- | --- |
| Temperature | 1901 to 25000 K; none | 0 | 1 K | 1901 to 25000 K; the range, painted blue to amber | 0; 1 | Only where a value sits along its track, on the Temperature Scale; its track painted (decision 27) |
| Tint | 0.135 to 2.326; none | 3 | 0.01 | Shown as −100·ln(tint): −84 to +200; the range, painted green to magenta | 0; 1, about darktable's 0.01 | Shown in the page's scale, + magenta, a lossless view of the same stored value (decision 27) |
| Red, Green, Blue | 0 to 8; none | 3 | 0.1 | 0 to 8, the row's hard range (`Slider::hard`), the control holding up to 1,000,000; the range | 3; 0.1 | No; the control holds what temperature and tint give past 8, as darktable's parameters do |
| Emerald | 0 to 8; none, a four-colour sensor only | 3 | 0.1 | None | None | Not ported |

### The page over darktable 5.8

Decision 27, after the move from darktable's master. Built: the first view, Light's list, Raw multipliers with Prepare for Colour Calibration, the handed-over state, the doubled state, and the page without a colour matrix and on a monochrome raw (below); planned: Auto. White Balance is where you set the light; Colour Calibration follows it, unless you choose a light there yourself. The page always says which tool sets the light, and the other tool never shows a second, different kelvin. Only the page is Apertrust's own (decision 131, its first kind): the processing is darktable 5.8's, ported from master ahead of its tag, and an action writes only this tool's parameters, opening Colour Calibration where it is needed.

**The first view** (built) is Light, Temperature, Tint and the closed Raw multipliers group. The layout never jumps: there is no readout row and no Finetune, and no label above Temperature and Tint. Light is darktable's Settings (`light`), renamed, with the picker ◎ at its end, making an area neutral. darktable's button bar goes: its buttons are Light's options and ◎.

**Light's list** (built but for Auto), top to bottom:

1. From Colour Calibration, only in the handed-over state (below);
2. As shot;
3. Auto;
4. Pick an area…;
5. under a heading with the camera's model, the camera's presets ([The camera's presets](#the-cameras-presets));
6. Custom, darktable's user modified;
7. a separator;
8. Calibration reference.

In the session that made it, a pick reads "Pick an area…" and an Auto "Auto". Once history is read again, both read Custom, as darktable relabels `picked_area`.

**Auto** runs the auto adjust's estimator ([Auto adjust](#auto-adjust); decision 156), where darktable's Auto is its "from image area" over its default box. It gives the same coefficients the wand writes, one history step of source Auto, through the action `tool-white_balance-auto`, the processing unchanged. It is disabled, with the wand's reason, where the estimator finds nothing grey.

**Temperature** is darktable's coefficient model through the camera matrix (`temperature_tint`), 1901 to 25000 K, the number nearest the camera's own and the only kelvin on screen. It steps by 1 mired, as darktable master's does (built, task 14).

**Raw multipliers** (closed) holds Red, Green and Blue (sliders of 0 to 8, 3 decimals) and **Prepare for Colour Calibration** (`prepare_for_colour_calibration`). It moves here from darktable's first view, since only 5.6 edits and the D65-screen workaround turn it off. It is on by default where the camera has a colour matrix, as the operation's defaults have it. In Calibration reference it is disabled, not hidden, its tooltip "Calibration reference needs no preparation."; its tooltip otherwise says to leave it on and to turn it off only for coefficients measured on a D65 screen.

**The handed-over state** (built but for Auto), while Colour Calibration adapts from a light of its own and no instance follows White Balance (darktable 5.8's `dt_dev_cat_overrides_wb`):

- Light reads From Colour Calibration, listed first and only then (`PresetLayout::only_matching`), applying nothing.
- Temperature, Tint and the coefficients keep their numbers, disabled, their tooltip "The light is set in Colour Calibration. These values only prepare the raw for demosaic."
- As shot, Custom and Calibration reference stay enabled; Auto, Pick an area…, the presets and ◎ are disabled, Pick an area… and ◎ with the same reason, that the light is set in Colour Calibration, and ◎'s cursor on the Toolbar cannot be chosen, saying why.
- Choosing Light › From White Balance in Colour Calibration hands the light back. White Balance never writes Colour Calibration's illuminant.
- How it is known: each `channelmixerrgb` instance says where it takes its light (`Operation::cat_source`, darktable's `_cat_proxy_source`). The session puts the most of them in the image context it hands the tools (`ImageContext::cat_source`, darktable's `_cat_source`). White Balance's `available`, `unavailable`, `matching` and `preset` read it. The session reports each disabled row's reason (`ToolState::unavailable`), a picker's availability with the actions (`ToolState::actions`) and the camera presets it cannot apply (`PresetState::listed_unavailable`).

**The doubled state** (built) cannot be reached from the first view on a camera with a colour matrix: every Light option and slider keeps `prepare_for_colour_calibration` on, as darktable 5.8 sets it when leaving Camera reference. There only unchecking Prepare for Colour Calibration reaches it, and older edits, migrated from 5.6 and earlier with it off, render as saved.

- One warning row sits under Tint: "⚠ White Balance applied twice" when Colour Calibration owns the light, "⚠ Not prepared for Colour Calibration" when it follows.
- Its end item is **Fix**, which checks Prepare for Colour Calibration: one step, undone at once. Its tooltip is 5.8's caveat in a photographer's words, never naming darktable (decision 172): "Turns on Prepare for Colour Calibration so the light is corrected once. Colours change; Undo brings them back. Leave it if these multipliers were measured on a D65 screen."
- There is no dismiss button. The warning is announced once as the photo opens.
- Colour Calibration shows its own, with Show Tool ([colour-calibration.md](colour-calibration.md#the-page-over-darktable-58)).
- How it is known: White Balance ran with coefficients off the camera's reference, neither prepared nor at the D65 ones (darktable 5.8's `_dev_is_D65_chroma`, `AppliedWhiteBalance::at_reference`). Then it is applied twice while Colour Calibration adapts from a light of its own, and not prepared while it follows White Balance outside Calibration reference. These are darktable 5.8's `wb_applied_twice` and `wb_unprepared` (`white_balance::doubled`, from the image context the session hands the tools). The row is a warning line (`LineStart::Warning`), Fix the action `fix`, `tool-white_balance-fix` in the registry.

These replace darktable 5.6.2's trouble messages, which are not mirrored.

**Without a colour matrix** (built), Temperature and Tint are unavailable, their tooltip "Needs a colour profile for this camera; none is available yet." (`no_matrix`). Light offers As shot, Auto (planned), Pick an area…, Custom and Calibration reference, none of the camera's presets. darktable lists them there too; the decision leaves them out. The coefficients and Prepare for Colour Calibration stay enabled but where the states above disable them: Calibration reference disables Prepare. Where Colour Calibration sets the light, as its default does on such a camera, the handed-over state comes first and disables the coefficients. Prepare is off there by default, as darktable's, so the doubled state's warning shows from the first view unless the as-shot coefficients are the camera's reference.

**On a monochrome raw** (built) every row is disabled, Light and ◎ among them, each saying "No white balance on a monochrome sensor" (`monochrome`), and Light offers nothing. A raw with no colour filter array is read as monochrome, as Highlight Reconstruction reads it.

**Tests,** through the app's frame (decision 120): each state of the page; a pick in Colour Calibration handing over, and From White Balance handing back; Fix in one step, undone at once; Auto as one step of source Auto.

#### The move, from darktable's master

Ported from darktable's master at commit 19b8bd7bcd (`5.7.0+2603~g19b8bd7bcd`), ahead of 5.8.0's tag and of the rest of the project (decisions 3 and 27): `temperature` version 5, what it applied carried in the image context, off a plain skip, `channelmixerrgb` version 4 and 1-mired steps are built (tasks 9 to 14), and the lock with the page's handed-over state. Its golden cases render with darktable's official nightly build of that commit; every other check, the exit test included, stays on the reference release. At 5.8.0's tag the port is checked against the release with the port-module skill's steps for an upstream change. Its tasks are 9 to 14 in [Build](#build).

- `temperature` version 5 with `late_correction`, and its migration from version 4. "As shot to reference" is gone: As shot and Calibration reference apply the image's own coefficients.
- `channelmixerrgb` version 4, "from the white balance module" its default illuminant, with the colour checker's frame (built); the lock, as the handed-over state (built).
- colorin and highlight reconstruction read the coefficients White Balance applied, carried in the image context past colorin with White Balance's mode, as darktable's `pipe->wb` is (decision 21).
- Colour Calibration's follow writes, readout and measure pick read it too, the session putting it in the image context it hands the tools, as darktable's GUI reads `dt_dev_get_gui_wb` (built).
- White Balance off is a plain skip, coefficients 1 and no late correction ([Off](#off-decision-115)), the reference release's hand-off of the late correction while off gone.
- Temperature steps by 1 mired, here and in Colour Calibration (built).
- **Copy and paste:** As shot and Calibration reference carry the mode, so each photo uses its own coefficients; presets, Custom, Auto and picks carry the numbers. A plain paste carries White Balance only between raws of one camera model, or between non-raws. Colour Calibration at From White Balance follows each photo's White Balance; with its own light, it carries the light. Planned: Copy Edit leaves White Balance out (`ProcessingDefinition::copy_safe`) until Copy Edit and Apply Edit check the camera.

### Auto adjust

Decision 143, its estimate decision 156's. Built as `AutoAdjust::Compute("light_from_photo")`, over one estimator of Apertrust's own (decision 131) that Colour Calibration shares, reading the same count ([Colour Calibration](colour-calibration.md#auto-adjust)), never its picker, which stays for a person to point at a neutral surface ([The picker](#the-picker)). It replaces the pick of the `spot` picker over its default area, grey-world, which gave the opposite cast wherever one colour filled the photo.

- **What it reads:** `temperature`'s readout `chroma_grid`, the photo's mosaic cells at the operation's input, before any coefficient.
  - The cells are counted by ln(G/R) and ln(G/B) in 128 × 128 bins.
  - Clipped, near-black and strongly saturated cells are left out.
  - Each is weighted by the square root of its green.

  It does not move with this tool's values, so it is counted again only when the raw stage before it changes (a new photo, or Raw Black/White Point). It is counted while the section is open, for the wand's state, and during a run. With White Balance off, a run turns it on first, as it turns on any tool it adjusts, so the readout is counted. The wand is drawn ready until a reading comes, and with White Balance off. Where the mosaic is larger than one storage binding, the readout reads nothing (decision 14) and the session says so ([engine.md](../engine.md#readouts)). The readout hosted at its place with the tool off is planned.
- **What it finds** (`apertrust_color::light_estimate`): among the lights of this tool's own model, the one under which the most of the photo's weight comes out grey. The lights run from 2000 to about 11900 K, 84 mired, along the Planckian locus below 4000 K and daylight from it, with Tint −10 to +10.
- **What it writes** (`ProcessingTool::apply`, with the image context): the coefficients its Temperature and Tint give, as those sliders write them, normalised to green 1, Light following as Custom. It overwrites the coefficients and Light, as the picker does.
- **Not ready** (`ProcessingTool::auto_adjust_ready`, with the reading) where the photo has no grey the estimate trusts, "No neutral area found in the photo; pick one with the picker" (`tool-white_balance-auto_adjust-no_neutral`); where the reading cannot come as the mosaic is larger than one storage binding, "No light measured: the photo is too large for the graphics card" (`tool-white_balance-auto_adjust-too_large`); and without a colour matrix, Temperature and Tint's reason. Nothing is written then, and a run that reads no grey writes nothing.
- **From** the wand in the header, left of ↺, and the Toolbar's Auto adjust ([gui.md](../gui.md#auto-adjust)), with no default key: `tool-white_balance-auto_adjust`, its tooltip "Set the white balance from the photo"; the Photo menu's Auto Adjust ▸ is planned. Light's Auto, with the page over darktable 5.8, runs the same estimator (decision 156).
- **Exclusive with Colour Calibration's** (`ProcessingDefinition::auto_adjust_excludes`): both set the photo's light, so the Toolbar's list checks one of them at most, White Balance by default.
- **In the handed-over state** ([The page over darktable 5.8](#the-page-over-darktable-58), item 9) ◎ is disabled but the wand is not. It hands the light back first, Colour Calibration's Light set to From White Balance through that tool's own control, with its follow writes. Then it writes its own: one change, a step of each tool in one batch, which one Undo takes back whole (`HandBack`, ending the compute's `handed_over`). The photo is measured first, and nothing is handed back where the estimate gives nothing. White Balance never writes Colour Calibration's illuminant itself.
- **On a monochrome raw** the wand is disabled with the rows' reason, "No white balance on a monochrome sensor."
- **Measured** on 459 Cube++ raws against the light their SpyderCube measured (decision 156): a median angular error of 1.58° and a worst quarter of 7.19°. Grey-world as built gives 1.89° and 7.78°, and the camera's as-shot light 4.27° and 16.48° ([Results](#auto-adjust-on-cube)).

### Main controls

Light with its picker, Temperature and Tint (decision 152; [README](README.md#the-rules), rule 16); the warning line under Tint shows whenever it warns. More (1) holds Raw multipliers.

### Invariants

A first-pass table (decision 22): the rows every table has, and darktable's match. The tool adds no operation, so it has no first step. The coefficients, temperature, tint and the setting describe one quantity, the coefficients and their provenance, so they set it last-wins ([README.md](README.md), rule 13); W2 holds the pair that must commute.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| W0 | None: every control at its default, written or kept | | `bind`; the tool's defaults against the operation's for the photo; the plan's instances and cache keys; the frame | `bind` returns nothing; every default is the operation's; instances, keys and frames as with no edit | Exact | The small raw through the export and the viewport; every corpus raw (defaults, instances and keys) |
| W1 | Each control, moved and reset | Each coefficient, temperature and tint, and each Light option; each reset by `ResetControl` and by `ResetTool` | Frame | Changes when moved, Light's as shot, the defaults, excepted; as W0 once reset by `ResetTool`, and once an option's controls are reset; a coefficient, temperature or tint reset control by control as W0 too, its follow write, user modified at the as-shot coefficients with the late correction kept, left as darktable's is | Exact | The small raw through the viewport |
| W2 | Order | Temperature then tint, and tint then temperature | `red`, `green`, `blue`; frame | The same coefficients whichever came first, the session holding the other coordinate | Exact | CPU, session; the small raw |
| W3 | The view | Temperature across 1901 to 25000 K and tint across 0.135 to 2.326, but for darktable's twins from 3900.33 to 4102.41 K; each corpus camera's as-shot coefficients | `view` of `unview` where the coefficients lie in the sliders' 0 to 8; `unview` of `view` | Each coordinate back where it was; the coefficients back normalised to green 1 | 1e-6 of the temperature and 1e-6 in tint; 4 `f32` units in each coefficient (proposed: 0.01 K everywhere) | CPU: the small raw's camera, the 40D and the X-T4; every corpus camera |
| W4 | darktable's model | The coordinates of W3 | `view` and `unview` against darktable's `_mul2temp` and `_temp2mul` restated in `f64`, its 1 K bisection included | The same coefficients from the same coordinates; the same temperature within darktable's 1 K bisection and the same tint at it | 1e-9 relative in the coefficients; 1 K; 1e-6 in tint | CPU: the same cameras |
| W5 | Light | Each option, on every corpus raw; with and without a colour matrix | The values written; `matching` | darktable's: as shot the as-shot coefficients with the late correction where the camera has a matrix, camera reference the D65 ones, every one 1 without a matrix, all four coefficients with its `light`; `matching` the mode, so it names each, as shot still with a moved coefficient while `light` says as shot, and user modified wherever `light` is user modified, its memory at the as-shot coefficients included; from image area never applied, an option that turns the picker on (`PresetRow::pickers`); user modified available on every photo, writing the memory's four coefficients, its `light` and the late correction as as shot writes it, the memory following darktable's `mod_coeff` | Exact | CPU: the same cameras, and each without its matrix; every corpus raw |
| W6 | Follow writes | A coefficient, temperature and tint, each moved from as shot; `light` set or reset by itself, after them or after camera reference; a Light option | `light`; the coefficients; the operation's parameters | `light` user modified, kept, in the same change and history step, the late correction left as it was, as darktable's `_update_preset` keeps it; `light` set to as shot or camera reference writes its option's coefficients, as shot its late correction too, so as shot and camera reference hold the photo's own coefficients; an option writes none | Exact | CPU, session; the synthetic raw and the three cameras, each with its matrix and without |
| W7 | darktable's match | The temperature parameters of darktable's golden sidecars at version 4 with a known `preset` (test 0174's "as shot to reference", and the coefficients the integration tests store), migrated to version 5 as darktable's master migrates them and set as the tool's controls | The parameters the edit binds | darktable master's own for the sidecar, test 0174's as shot with the late correction, so the raw stage's `raw-run` against darktable is the tool's | Exact | CPU; the golden sidecars |
| W8 | On a layer | | The definition | Background only: never offered on a layer, as the raw stage | Exact | CPU |
| W9 | Availability | A photo without a colour matrix; a three-colour sensor | `available`; the session's coordinates; Light's options | Temperature and tint unavailable without a matrix (decision 30), the coefficients and Light available, Light offering as shot and camera reference with a matrix or without, as darktable; Emerald not ported, in no row | Exact | CPU, session |
| W13 | The fallback | A colour raw with no as-shot multipliers and no matrix, with and without presets | The defaults; Light's camera reference | The camera's first entry over green's, then 2, 1, 1.5 without presets, the tool's defaults the operation's; camera reference 1, 1, 1, darktable's, whose daylight lookup never matches | Exact | CPU |
| W15 | The picker | A pick on a grey patch, flat in each CFA colour at its own level under the light, in a gradient the area leaves out, from the patch's reading at `temperature`'s input; every channel's mean above darktable's 0.001 floor and every coefficient it gives inside 0 to 8 | `temperature`'s output over the patch, the mosaic | Neutral: R = G = B, where those hold | 1e-5 relative | GPU: a synthetic 32 × 32 raw through `rawprepare` and `temperature` |
| W16 | Tint as shown | 101 tints across 0.135 to 2.326 at six temperatures, on each of the tests' image contexts with a colour matrix, those whose coefficients fall outside 0 to 8 left out; a tint outside the range | The shown value, −100·ln(tint), and the tint it reads back as | Each stored tint back as itself; 0 at a tint of 1, + where the tint is below 1; one outside the range, a negative one among them, at the range's end | The tint within 1e-5 of itself, relative; the coefficients within 1e-4 after a second round trip | CPU |
| W17 | Auto adjust (decisions 143 and 156) | Run from the defaults on a mosaic grey under 4500 K; again; at another White Balance, Exposure and Colour Calibration; from the handed-over state, Colour Calibration at Daylight; on a mosaic with no grey, from the handed-over state | The coefficients and Light written; Colour Calibration's Light; the history; one Undo | The coefficients `apply` gives from `chroma_grid`'s reading, Light Custom, the light within a mired of 4500 K, one step of source Auto; the same on a second run, with no step, and at the other White Balance, Exposure and Colour Calibration; nothing written, nothing handed back and no step, with no grey. From the handed-over state Colour Calibration's Light From White Balance, White Balance holding the compute's writes, a step of each tool of source Auto in one batch, one Undo restoring both | Exact | The session's synthetic raws, 256 × 192 |
| W18 | Auto adjust's declaration (decisions 143 and 156) | The defaults, readings grey under 3200, 5500 and 8000 K, the handed-over state, a monochrome raw, a photo without a colour matrix, a reading with no grey, one that cannot come as `temperature` is not planned, one that cannot come as the mosaic is over one binding, and none | `auto_adjust`, `readouts`, `apply`, `auto_adjust_excludes`, `hand_back` of the compute's reason, `auto_adjust_ready` | The compute `light_from_photo` over `temperature`'s `chroma_grid`; on a grey, the coefficients the sliders write for the light the estimator finds, and ready; not ready with `no_neutral` on the reading with no grey, writing nothing, and with `no_matrix` without a matrix; not ready with `too_large` where the mosaic is over one binding; ready with no reading and with one that cannot come as `temperature` is not planned, which its run makes come; Colour Calibration excluded both ways; in the handed-over state the hand-back to Colour Calibration's Light at From White Balance, an option it has; on a monochrome raw the rows' reason and nothing handed back | Exact | CPU |
| W19 | Past the sliders | Temperature and tint at their ends, the other at 0 or 5000 K, and at the four corners, on a camera whose red passes 8 at tint's magenta end, the Canon EOS 5D Mark III's matrix | The coefficients stored and bound; `view` of them; `temperature`'s output | Applied, never refused: the coefficients `unview` gives, unclamped as darktable's `_temp_tint_callback` stores them, red past 8 at +200, the operation's parameters the same; temperature and tint read back as set; each red photosite multiplied by the red stored | 1e-6 of the temperature, 1e-3 in the shown tint; 1e-5 relative in the output | CPU; GPU: an 8 × 8 synthetic raw through `rawprepare` and `temperature` |

The camera's presets (decision 27), W13 the fallback among them; W10 to W12 are tests against a restatement of darktable's functions in the test, over `data/wb_presets.json` as the test reads it, W14 a hand check:

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| W10 | Light's camera presets | Each preset the camera lists; then written into an edit and read back | The values written; `matching` | darktable's `_preset_tune_callback` at tuning 0: the untuned entry's three channels as `f32`, else its interpolation, `emerald` 1, `light` the preset; `matching` the preset, read back the same | Exact | CPU: every model the file lists, as an image context of its own; the corpus raws the file lists; synthetic runs with a gap, the EOS 77D's descending Flash and the DMC-G2's twin Cloudy |
| W11 | A finetuned preset | The temperature parameters darktable stores for a finetuned preset, its tuned entry's coefficients and `light` the preset, set as the tool's controls | `matching`; the operation's parameters | user modified (Custom), and the coefficients bound as darktable stored them, so the render is darktable's | Exact | CPU: one entry at another tuning for each model darktable's file lists |
| W12 | The list | | `listed`; `options("light")` | darktable's `_generate_preset_combo` on every model: one option per name in the file's order, at most 50; the tool's own five and those for `light`; nothing on a camera the file lacks; every name an id of `CAMERA_PRESETS`, one to one | Exact | CPU: every model the file lists |
| W14 | darktable's panel | The X-T5, a D850 and the X-E4, copied out of the corpus | The list and its heading; the coefficients after Daylight, then Cloudy | Apertrust's list and coefficients as darktable's panel shows them at Finetune 0 | Screenshots, recorded in Results | darktable with a configuration folder of its own (`--configdir`), one instance |

Where `unview` at a point of the two ranges gives a coefficient past the sliders' 8, the coefficients hold it, as darktable's parameters do, and the operation renders it (W19). Where it gives a negative one, or one past the operation's 1,000,000, the session refuses the coordinates (`EditError::Coordinate`), as it refuses any coordinate that puts a control outside its own. Negative ones come from darktable's ranges on every camera (Results, the reach).

#### Off (decision 115)

A tool on by default, so its table has the off rows ([README.md](README.md#rows-every-table-has)), tests of `crates/tools/tests/on_by_default` called from its test file, and the golden harness's whole-pipeline case.

White Balance off is a plain skip, as every tool on by default off is: `temperature` is left out of the plan, so nothing is applied, coefficients 1 and no late correction, as darktable's master's disabled module applies nothing (`_wb_from_params` with `piece->enabled` false). The reference release's disabled module still handed colorin the late correction for "as shot to reference"; that hand-off is gone. On, at any coefficients, unit ones among them, `temperature` runs its pass and stays planned, so Pick an area… still reads the mosaic. `off_plans_no_temperature_and_no_late_correction` pins it: no `temperature` in the plan and no late correction for colorin, whatever late correction the tool holds. The exit test's `--off white_balance` writes White Balance off to the reference release as `temperature` on at coefficients 1, user modified, which is what master applies.

| Row | Control | Moved to | Measured | Must | Tolerance | Images |
| --- | --- | --- | --- | --- | --- | --- |
| Off | The tool turned off | At its defaults; holding every value it can move | The plan's instances and cache keys; the frame | As the default pipeline without its operations | Exact | The small raw through the export and the viewport; every corpus raw (instances and keys) |
| Off and on again | The tool turned off, then on | Holding every value it can move | Frame | As before it was turned off | Exact | The small raw through the export and the viewport |
| Reset when off | The tool's reset while it is off | Holding values | Frame | As no edit, the tool on | Exact | The small raw through the export and the viewport |
| darktable's match off | The tool turned off | At its defaults | Frame, ΔE2000 against darktable-cli with `temperature` at coefficients 1, user modified, in its history, what master applies off | The whole pipeline's bound (decision 62) | Mean ≤ 0.01; ≤ 0.01% over 2.3 | Canon EOS 90D (`apertrust-golden pipeline --off white_balance`) |

Results: Off, Off and on again and Reset when off hold exactly on the small raw through the export and the viewport (`off_renders_as_the_default_pipeline_without_its_operations`). Their corpus run, `off_on_the_corpus`, waits for the corpus helper to skip the samples rawler cannot decode. darktable's match off holds: mean 0.001, max 3.92, 0% over 2.3, on the Apple M4. Turning the tool off moves Apertrust's own render by mean 20.2, every pixel over 2.3 ([testing.md](../testing.md#tools-on-by-default-turned-off)).

### Results

Run on the M4: `cargo test -p apertrust-tools --test white_balance`, and on the raw.pixls.us corpus with `APERTRUST_RAW_CORPUS` and `--ignored` (31 colour raws).

| Row | Result |
| --- | --- |
| W0 | Holds, exactly: every control written at its default, or kept there, binds nothing and renders the untouched frame through the export and the viewport; on every corpus raw the tool's defaults are the operation's, and the plan's instances and cache keys are the untouched edit's |
| W1 | Holds, exactly: a reset control by control renders as no edit, as darktable's master does (below) |
| W2 | Holds, exactly: 4300 K then tint 1.1, and the reverse, give the same edit and the same frame |
| W3 | Holds within the CI bounds on the small raw's camera, the 40D, the X-T4 and every corpus camera; the proposed 0.01 K fails twice, kept in `w3_temperature_and_tint_round_trip_to_0_01_k_everywhere` (below) |
| W4 | Holds, on the three cameras and every corpus camera, anchored by hard-coded numbers (below) |
| W5 | Holds, exactly, on the three cameras, each with and without its matrix, and every corpus raw: as shot writes the as-shot coefficients with the late correction where there is a matrix, camera reference the D65 ones, every one 1 without a matrix, all four with its `light`, and `matching` names each back by the mode, as shot still with red moved while `light` says as shot, user modified wherever `light` says so; from image area gives nothing, turning the picker on; user modified writes the memory's four coefficients, user modified and the late correction, from the defaults as the photo opens, a move, and a redraw that reads user modified (`remember` and `recall`) |
| W6 | Holds, exactly: a coefficient, temperature and tint each write `light` user modified, kept, in the same change, the late correction not written. Through the session (`a_white_balance_coefficient_writes_user_modified_and_a_setting_writes_none`), red at 2.5 writes user modified in one change and one write, and camera reference then reads camera reference, no follow write turning it into user modified. `light` set or reset by itself writes its option's coefficients, the four Light writes, and nothing for from image area and user modified, on every image context of the unit tests (`a_coefficient_writes_user_modified_and_the_setting_its_coefficients`); after each step of six sequences set as the session sets them, red at 2.1 then as shot first, the operation's parameters hold as shot only with the as-shot coefficients and as shot's late correction, and camera reference only with the D65 ones, on the three cameras with their matrices and without (`w6_as_shot_and_camera_reference_hold_their_own_coefficients`) |
| W7 | Holds, exactly, on the six golden sidecars whose `temperature` is at version 4: migrated as master's `legacy_params` (`temperature.c:190-211`), the tool's controls bind darktable's parameters, test 0174's as shot with the late correction. darktable's master migrates test 0174's sidecar so: its render of the sidecar as it is, version 4 at "as shot to reference", is byte for byte its render with that entry at version 5, as shot with the late correction, and differs without the late correction. Older versions, which darktable migrates with `light` unknown, and a version 4 sidecar whose `light` darktable stores as unknown, `crop-turned`'s, are left out |
| W8 | Holds: background only |
| W9 | Holds, exactly: without a colour matrix temperature and tint are unavailable, through `available` and in the session's report, the coefficients and Light available, Light offering as shot and camera reference with a matrix or without; Emerald is a control not ported, in no row, which Light writes |
| W10 | Holds, exactly, on every model of darktable's file: its 4,082 listed presets write the untuned entry's three channels as `f32` (1,286 of them start at another tuning, whose entry at 0 or interpolation is found as `_preset_tune_callback` finds it), `emerald` 1 and `light`; setting `light` alone writes the same coefficients, the operation binds `camera`, and each reads back as itself, as master's `gui_update` matches a saved camera preset. The file has no preset whose callback leaves the coefficients, none outside 0 to 1,000,000 and none past 8 at its untuned entry, so those paths are held by presets of the test's own (`w10_a_preset_darktable_leaves_the_coefficients_for_writes_preset_alone`), and the C5050Z's two presets with a coefficient past 8 at +7 by `w10_the_c5050z_s_presets_past_8_are_applied_unclamped` |
| W11 | Holds, exactly: on 178 finetuned presets, one entry at another tuning for each model that has one, the coefficients as darktable stored them with `light` the preset read user modified and bind the operation's own, with `camera` |
| W12 | Holds, exactly, on all 486 models: one option per name in the file's order, at most 50, under `maker model`; `options("light")` the tool's own five and those; none on a camera the file lacks, no camera or an image that is not a raw; the file's 90 names the ids of `CAMERA_PRESETS` one to one |
| W13 | Holds, exactly: without as-shot multipliers or a matrix the defaults are the first preset entry over green's, an entry at tuning −9 among them, and 2, 1, 1.5 without presets; the multipliers and the matrix come first; the tool's defaults are the operation's; camera reference 1, 1, 1 (`w13_without_multipliers_or_a_matrix_the_first_preset_entry_is_as_shot`) |
| W14 | Not run: it needs darktable's panel, a hand check for the maintainer |
| W15 | Holds: R, G and B over the patch within 9.9e-8 of each other on the M4 (`w15_a_pick_on_a_grey_patch_makes_it_neutral`), against the bound of 1e-5 |
| W16 | Holds: every stored tint shows and reads back as itself. The painted tracks are snapshots in the dark and the light theme, and the tooltips name the photo's As shot value (`the_tint_view_round_trips_every_stored_value`, `a_tint_outside_the_range_shows_at_its_end` and `an_edit_s_stored_coefficients_are_unchanged_by_the_view_and_its_inverse` in `crates/tools/src/processing/white_balance/tests.rs`; `slider-tracks-dark` and `slider-tracks-light` in `crates/ui/tests/slider.rs`; `white_balance_s_temperature_and_tint_tooltips_end_with_the_as_shot_value` in the app) |
| W17 | Holds, exactly: the coefficients the auto adjust writes are `apply`'s from the reading, the light found 4504.5 K for 4500 K; the same on a second run and at the other values; from the handed-over state Colour Calibration ends From White Balance, one batch of two steps of source Auto, which one Undo takes back whole; on the green mosaic nothing written and no step (`w17_white_balance_s_auto_adjust_writes_what_its_compute_gives_from_the_reading`, `w17_white_balance_s_auto_adjust_hands_the_light_back_with_its_writes_as_one_change`, `w17_white_balance_s_auto_adjust_writes_nothing_where_the_photo_holds_no_grey`) |
| W18 | Holds, exactly (`w18_auto_adjust_computes_the_light_from_the_photo_and_hands_it_back`); in the app the wand follows the reading, disabled with `no_neutral` on one with no grey (`the_wand_is_disabled_where_the_reading_holds_no_grey`) |
| W19 | Holds: at every end and corner the coordinates are applied, red 21.8, 90.0 and 3390 at +200 from 1901 K, 5000 K and 25000 K, and read back as set; the output's red is the input times the red stored, 90.0 (`w19_temperature_and_tint_past_the_sliders_are_applied_and_read_back`, `w19_a_coefficient_past_8_renders_unclamped`). In the app a red of 10.815 shows as itself, the handle at the track's end, and a drag and a typed 12 stop at 8 (`a_coefficient_past_its_slider_shows_as_itself_and_its_slider_keeps_to_0_to_8`) |

**The picker in detail.** The pick against darktable's `color_picker_apply` restated, in `white_balance/tests.rs`:

- means 0.2, 0.4 and 0.3 give 2, 1 and 1.333…;
- a red mean of 0.0005 with green 0.4 gives red 0.4;
- a green mean at or below 0.001 normalises by 1;
- a coefficient above 8 is held at 8;
- `light` is `picked_area` and Emerald is not written.

Through the session (`white_balance_s_picker_reads_from_image_area_then_user_modified_when_shown_again`), on the synthetic raw: `On` applies the first reading as one step of source Auto, the coefficients darktable's rule gives for the mosaic's means, Light reading Pick an area…; Undo then Redo, and the photo reopened, read Custom. The file holds `picked_area` through the close and the reopening, and through a change of Exposure, which is one Exposure step alone, until White Balance's own next step saves `custom`. As shot applied while the picker is on turns it off. A newer file another program wrote with White Balance's red and as shot, taken in while the redraw is not yet saved, keeps its White Balance (`a_redraw_not_yet_saved_never_replaces_a_newer_file_s_white_balance`).

**The hand check against darktable** is to come, the maintainer's. In darktable 5.6.2's panel, pick the same areas on the corpus' 7R V and X-T5 and record the coefficients beside Apertrust's here. It has no bound, since darktable picks on its downscaled preview and Apertrust on the photo at full resolution ([pickers.md](../pickers.md#the-scale)).

**W1 in detail.** Each coefficient, temperature 3500 K and tint 1.2 change the frame, and so does camera reference; as shot, the defaults, does not. `ResetTool` gives the untouched frame, and so does an option once the controls it writes are reset.

A coefficient, temperature or tint reset control by control leaves its follow write, `light` user modified with the as-shot coefficients and the late correction kept. That is darktable master's own state then, labelled user modified, which renders as the defaults: the untouched frame.

**W3 in detail.** On the three cameras, the temperature comes back within 0.0078, 0.0098 and 0.0137 K, at most 6.0e-7 of itself, the tint within 1.2e-7, and the as-shot coefficients within 0.52 `f32` units (the X-T4's; the others exactly). The proposed 0.01 K fails twice:

- across 4000 K, where darktable's twins read back as each other;
- above about 20000 K, where an `f32` temperature steps by 0.002 K and the coefficients' own rounding moves it a few steps.

**W4 in detail.** It is anchored by hard-coded numbers alone (`w4_the_x_t50_s_as_shot_reads_as_darktable_s_panel`), since the restatement below calls the model.

- The Fujifilm X-T50's as-shot coefficients in darktable's sidecar, 2.1655629, 1 and 1.5264901, under rawler's X-T50 D65 matrix, read 6310.66 K and tint 1.02166: darktable's panel's 6311 K and 1.022 at its digits.
- 6311 K at tint 1.022 gives 2.16399, 1 and 1.52593, within the panel's rounding of the sidecar's (0.003), pinned to 1e-6.
- An independent restatement of `_temp2mul` matched the model to 6e-13.
- Over a 41 × 41 grid of the two ranges, the coefficients are darktable's `_temp2mul` within 1e-9 relative. Where they lie in 0 to 8, the temperature is darktable's `_mul2temp` within its 1 K bisection, and the tint darktable's at the temperature its bisection last tried within 1e-6.

**The reach** of temperature and tint, on each corpus camera (`w_rows_on_the_corpus` prints it):

- darktable's ranges reach coefficients past the sliders' 0 to 8 on every one, from −21,828 (the Pixel 4a) to 1,405,910 (the D850). They are 10 to 28 % of a 61 × 61 grid of the two ranges, the corners 1901 K and 25000 K at tint 0.135 among them.
- The coefficients hold those up to the operation's 1,000,000.
- The session refuses the rest, a negative coefficient or one past a million. That is 0 to 20 % of the grid by camera, none on the 5D Mark III, the 5D Mark IV, the M50 and the Phase One IQ3 ([Gaps](#gaps)).
- Every temperature gives coefficients in 0 to 8 only for tints from 0.39 to 0.79 up to 1.96 to 2.33, by camera; on the Phase One IQ3, from 1.267.

As-shot readings, for instance: the 5D Mark III 3584 K at tint 0.970, the X-T5 5828 K at 1.015, the Phase One IQ3 4569 K at 1.300.

#### Auto adjust on Cube++

The numbers are derived from [Cube++](https://github.com/Visillect/CubePlusPlus) (Ershov et al., "The Cube++ Illumination Estimation Dataset", IEEE Access 8, 2020), under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

Decision 156's measurement, on the M4, with the least share at 0.05 %: `apertrust-golden white-balance-measure` over the 459 raws of `tools/fetch-cube-plus-plus.py` (Canon EOS 550D and 600D, all of them photos Cube++ gives one light). The measure is the angular error in camera RGB between each light and the one the photo's SpyderCube measured, its corner masked ([testing.md](../testing.md#estimators-of-apertrusts-own)). The estimator's error on a photo where it finds no grey is the as-shot light's, which it leaves; 2 of the 459.

| Photos | Light | Median | Mean | Best 25 % | Worst 25 % |
| --- | --- | --- | --- | --- | --- |
| All 459 | As shot | 4.27° | 6.93° | 1.45° | 16.48° |
| | Grey-world as built | 1.89° | 3.15° | 0.39° | 7.78° |
| | **The estimator** | **1.58°** | **2.78°** | 0.40° | **7.19°** |
| | The neutral area found and picked | 2.15° | 4.57° | 0.42° | 13.00° |
| EOS 550D, 242 | As shot | 3.45° | 6.58° | 1.17° | 16.71° |
| | Grey-world as built | 2.37° | 3.63° | 0.48° | 8.96° |
| | The estimator | 1.75° | 3.10° | 0.39° | 8.11° |
| EOS 600D, 217 | As shot | 4.96° | 7.33° | 2.00° | 16.19° |
| | Grey-world as built | 1.59° | 2.61° | 0.33° | 6.37° |
| | The estimator | 1.43° | 2.42° | 0.41° | 6.12° |
| Indoor, 160 | Grey-world as built | 1.52° | 2.41° | 0.44° | 5.64° |
| | The estimator | 1.09° | 1.92° | 0.37° | 4.77° |
| Outdoor, 240 | Grey-world as built | 2.17° | 3.24° | 0.33° | 7.74° |
| | The estimator | 1.54° | 2.80° | 0.42° | 7.02° |
| Place unknown, 54 | Grey-world as built | 2.30° | 4.70° | 0.57° | 12.71° |
| | The estimator | 3.51° | 5.00° | 0.46° | 13.01° |
| Night, 5 | Grey-world as built | 3.22° | 5.28° | 1.86° | 15.74° |
| | The estimator | 3.13° | 5.26° | 1.61° | 15.18° |

- **The bar is met:** the estimator's median and worst quarter are below grey-world's, overall and on each camera, and below the as-shot light's in every group. Where the place is unknown, 54 photos, a third of them under lamps warmer than 2000 K, grey-world does better.
- **At the starting values** the estimator gave a median of 1.60° but a worst quarter of 9.88°, above grey-world's 7.78°. At a least share of 1 % it found no grey on 16 photos, 14 of them under a light warmer than its search's 2000 K end, which kept the as-shot light, 20° to 32° off. Lowered to 0.05 % it gives 2000 K there, 2° to 6° off. Two still give none: `20_2771`, with no grey, and `21_4416`, under a light of 1901 K beyond the search's end, as shot 31.6° off.
- **Tuning,** each value alone, tried on the subset's even ids and judged on its odd ones (`--half`), the photos that set the least share apart found first on a run over all 459. The values tried:
  - the least share 0, 0.05 %, 0.1 %, 0.25 %, 0.5 %, 2 % and 4 %;
  - σ 0.02, 0.03, 0.05, 0.06, 0.08 and 0.12;
  - Tint's band ±0.03, ±0.05, ±0.075 and ±0.15;
  - the weight flat and linear in green;
  - the fewest cells 1,000 and 100,000.

  The least share and σ moved the worst quarter, through the same photos: a wider σ gives the 2000 K light a larger share. On the even ids 0.05 % did better than any σ, 7.10° against 7.30° at σ 0.12 (whose median rose to 1.71°), none at all only better still. On the odd ids, 222 photos, it moved the worst quarter from 8.31° to 7.25°, the median staying at 1.67°, against grey-world's 1.91° and 8.52° there. On the even ids the worst quarter is level with grey-world's, 7.10° against 7.07°. So the least share is 0.05 % and σ stays 0.04. Tint's band at ±0.05 and the flat weight moved a worst quarter by a quarter of a degree or less, not clearly. The fewest cells moved nothing.
- **The neutral area found and picked** (decision 156's option):
  - the photo in 24 × 16 regions;
  - a region grey where 30 % of its weight lies within 3σ of the estimator's grey;
  - the largest rectangle of grey regions;
  - the picker's mean over it.

  It finds no such region on 98 photos, which keep the as-shot light. It loses to the estimator on the median and the worst quarter at every setting tried, so the estimator stays.
- **The GPU's count** is the CPU reference's on three of the photos, but for 2 to 6 bins of 16,384 that edge cells move, by at most 36 of 2.3 million in weight; the same estimate.

### Design choices

- **Emerald (`emerald`):** a control not ported, in no row, which Light writes with the other three, as `_temp_params_from_array` writes all four. Emerald shows in darktable on a four-colour sensor alone, temperature ports none, and a row drawn disabled on every photo would show what darktable never does. Light writes the fourth as-shot coefficient, or 1, and camera reference 1, darktable's D65 fourth being no number on a three-colour sensor. The picker leaves it as it is where darktable's pick writes it too, a deliberate difference ([The picker](#the-picker)).
- **`light`:** a control in no row of its own, shown by Light, which writes it. `ProcessingDefinition::check` allows a control in no row when a placed preset row writes it.
- **User modified and from image area set by a command:** `SetControl` of `light` to either writes no coefficients, the edit keeping those it holds, where darktable's Settings writes the remembered `mod_coeff` or turns the picker on; `follow` sees neither the session's memory nor the picker. Only the API and scripts reach it, the app's Light sending `ApplyPreset`, `recall` and the picker, and the render is the same but for user modified's coefficients.
- **Light's options and follow writes:** none. `ApplyPreset` writes the option's values as they are, as `_preset_tune_callback` does without `gui_changed`.
- **User modified's memory:** mirrored in the session, one per open photo, as darktable's panel keeps `mod_coeff` (decision 27); the session calls the tool's `remember` at darktable's moments and `recall` for the option, so White Balance's rules stay in `white_balance.rs`.
- **The view's matrix without one:** sRGB's, darktable's for an image that is not a raw, so the view is always given. The session reports the coordinates unavailable (`CoordinateState::available`, from `ProcessingTool::available` on the coordinate's own id).
- **The twins across 4000 K:** the view's bisection finds one of a twin pair, as darktable's does; W3 leaves the band out and says why.
- **W3's bound in CI:** 1e-6 of the temperature, since `f32` steps by 0.002 K above 20000 K; the proposed 0.01 K kept ignored.
- **Coefficients the ranges reach that are negative or past 1,000,000:** reported, the ranges darktable's, the coordinates refused by the session. Narrowing the ranges is ruled out by decision 30, and clamping would store other values than darktable's. `builtin.rs` exempts `temperature.temperature_tint` from its grid by id and holds every temperature in range at a colour raw's as-shot tint instead, which holds on the corpus too. The whole grid is an ignored test until the operation takes every coefficient darktable's model reaches ([Gaps](#gaps)).
- **A coefficient past 8 shows as itself:** a coefficient Temperature and Tint store past the sliders' 8 shows its value, "10.815", the handle at the track's end, where darktable's `dt_bauhaus_slider_set` clamps it to the hard range and shows 8.000. A key step or a scroll on such a value writes 8, as on darktable's slider showing 8.000.
- **A coordinate's availability:** reported by the session with each coordinate, a control it moves available and the tool's `available` for its id. The app draws the row disabled where either says no.
- **The Temperature Scale** (`edit.temperature_scale`; `Curve::Temperature`, `TemperatureScale`): darktable's Temperature runs from 1901 to 25000 K on a track even in kelvin, which presses everyday light into its left edge, 5000 K at 13 % and 6500 K at 20 %. ⋯ › Temperature Scale ▸ chooses where a value sits along the track, the one in use checked:
  - **Two-Part,** the default: even from 1901 to 7000 K over the left half, logarithmic from 7000 to 25000 K over the right: 3200 K at 13 %, 5000 K at 30 %, 6500 K at 45 %, 10000 K at 64 %.
  - **Logarithmic:** each 1 % of the track multiplies the temperature by the same factor: 20 %, 38 %, 48 % and 64 % at the same four.
  - **Even,** darktable's: the same kelvin for each 1 %: 6 %, 13 %, 20 % and 35 %.

  It is a departure from darktable, and a preference, not the edit: the range (1901 to 25000 K), the values stored, the keys' and steps' 1 mired, typing a value, the picker and As shot are what they were, and the photo, its history and its presets are the same under all three. It is kept in settings and is one for both sliders, White Balance's and Colour Calibration's. The handle, a drag's and a click's value, the fill and the painted track's colours follow it: each place along the track has the colour of the value there, so a temperature's colour is under it whatever the scale, and the band stretches as the scale changes.

### Gaps

What is not built yet, and what brings it:

- **The camera's presets against darktable's panel (W14):** the X-T5, a D850 and the X-E4, copied out of the corpus, in darktable 5.6.2's panel beside Apertrust's list and coefficients: a hand check, not yet made. Camera reference without a colour matrix is not among the presets: its 1, 1, 1 is darktable's own, whose fallback to the camera's Daylight preset never matches.
- **The page over darktable 5.8:** Light's first view, Raw multipliers with Prepare for Colour Calibration, the handed-over state, the doubled state's warning and the page without a colour matrix and on a monochrome raw are built; Auto, with the move ([above](#the-page-over-darktable-58)). darktable 5.6.2's trouble messages, "white balance applied twice" here and "white balance module error" on Colour Calibration, are not mirrored: the doubled state's warnings replace them.
- **Painted tracks:** built for Temperature and Tint, always painted. darktable's coloured-sliders preference ("no color" by default; a click on SCENE ILLUMINANT TEMP cycles it) is not offered.
- **A monochrome raw:** darktable shows "white balance disabled for camera" in place of the controls; the page over darktable 5.8 draws every row disabled, its tooltip "No white balance on a monochrome sensor" (decision 27). The pipeline takes no monochrome raw yet, and a linear raw, which has no colour filter array either, reads as monochrome until the image context tells the two apart. A four-colour sensor's labels (cyan, yellow, green, magenta, reordered) and Emerald wait with temperature's port of one.
- **Leaving Colour Calibration's as shot in camera or From White Balance after a White Balance change:** choosing either writes the light of what White Balance applies, as darktable's `gui_changed` does. Colour Calibration's readout and measure pick read it (decision 27). Leaving either for custom, D or Planckian keeps the light written when it was chosen, where darktable reads it again through what White Balance applies now: `ProcessingTool::follow` sees the illuminant after the change, not the one before (`colour-calibration.md`, Leaving a light). The render agrees either way.
- **The CLI:** `apertrust-cli edit` takes no coordinate in `--set` and has no `--preset` yet.
- **The reach:** darktable's operation takes any coefficient its model reaches, negative ones included, rendered by the same multiplication, its parameters' `$MIN` and `$MAX` being the sliders' and not a check. Built: the coefficients hold what temperature and tint give past 8, up to the operation's 1,000,000 (W19). Planned: negative ones and those past a million, which the session still refuses ([Results](#results), the reach). A camera preset is held to the control's range too, so one past 8 is applied as stored, the Olympus C5050Z's Incandescent and White fluorescent at +7 among them where given at 0 (W10).
- **The pending display** shows a Light option, and the label a coefficient's follow write gives, once the session reports them, a report behind the sliders (`docs/gui.md`, Showing a chosen option before the session reports it).

### Phases

Decision 27's four steps, in [the roadmap](../roadmap.md):

1. **Built:** the tool with W0 to W9, and its picker with W15 ([pickers.md](../pickers.md#the-plan), 79.8); over the reference release, Tint as shown, the painted tracks and As shot in the tooltips, with W16.
2. **The camera's presets,** with no Finetune (its tasks in [Build](#build)), independent of the move.
3. **The move, from darktable's master,** ahead of 5.8.0's tag (decisions 3 and 27; [The move](#the-move-from-darktables-master)), its tasks 9 to 14 in [Build](#build).
4. **The page over darktable 5.8** ([below](#the-page-over-darktable-58)).

Its auto adjust, with W17 and W18, is built with decision 143 and its compute over decision 156's estimator with that decision's third step ([Auto adjust](#auto-adjust)), measured on Cube++ with its fifth ([Results](#auto-adjust-on-cube)). Its readout hosted while White Balance is off is planned.

### Build

Decision 27's tasks, each one deliverable reviewed before the next that needs it: tasks 1 to 8 built, W14 of task 8 left to a hand check, and tasks 9 to 14. Tasks 1 to 4 and 5 to 7 are two independent lines, and 8 needs 3, 4, 6 and 7. Tasks 9 to 14 are the move, from darktable's master ([above](#the-move-from-darktables-master)), a third line independent of the first two; the page needs 8 and the move. Every task leaves the exit test passing on the reference release, darktable's side given the moved operations' parameters as 5.6.2's equivalents (decision 62).

```mermaid
flowchart LR
    T1["Task 1: The file and its reader"] --> T2["Task 2: darktable's spellings"] --> T3["Task 3: The presets in the image context"] --> T4["Task 4: The operation's fallback"]
    T5["Task 5: Preset rows with a photo's options"] --> T6["Task 6: The session's listed options"] --> T7["Task 7: The panel"]
    T3 --> T8["Task 8: White Balance's camera presets"]
    T9["Task 9: The master darktable-cli"] --> T10["Task 10: The applied white balance"] --> T11["Task 11: temperature version 5"] --> T12["Task 12: Off a plain skip"]
    T11 --> T13["Task 13: channelmixerrgb version 4"]
    T14["Task 14: 1-mired steps"]
    T8 --> P["The page"]
    T12 --> P
    T13 --> P
    T14 --> P
    T4 --> T8
    T6 --> T8
    T7 --> T8
```

1. **The file and its reader** (built): `data/wb_presets.json`, its row in `data/README.md` and a sentence in CREDITS.md's darktable paragraph; `apertrust-raw`'s `white_balance_presets.rs`, with `apertrust_raw::WhiteBalancePreset { name, tuning, channels }` and `RawImage::white_balance_presets`, the camera's entries found as [The data](#the-cameras-presets) says.
   - Tests:
     - the SHA-256 and the size;
     - 16 makers, 486 models, 20,345 entries and 90 names, counted by the reader and in the text;
     - at most 44 names a model;
     - each name's entries contiguous;
     - the X-T5's entries by hand, its untuned ones with no `tuning` read as 0;
     - darktable's reading rules on a file of its shape;
     - a camera found by its alias, then its model, exactly;
     - every corpus camera by the names rawler decodes it to, and rawler's whole camera list (450 models reached with darktable's spellings, four by the alias: the FinePix S6000fd, D800E, DC-TZ96 and DMC-GX85);
     - on the corpus (`--ignored`), its 23 samples of 21 cameras with presets and no other.
   - The parse, logged under `-d perf`: 10 to 13 ms in release on the M4 and 110 to 140 ms in a debug build, so no build script.
2. **darktable's spellings** (built).
   - Deliver, in `apertrust-raw`'s identity, darktable's spellings where they differ from rawler's, applied to `make`, `model` and `alias`, keyed by rawler's clean make and name:
     - Fujifilm `GFX 100S` and `GFX 100 II` as `GFX100S` and `GFX100 II`;
     - Nikon `Z 5 II`, `Z 50 II`, `Z 6 2`, `Z 6 3` and `Z 7 2` as `Z5_2`, `Z50_2`, `Z 6_2`, `Z6_3` and `Z 7_2`;
     - maker `OM Digital Solutions` as `OM System`;
     - Minolta `DYNAX 7D` as `Dynax 7D`.
   - Tests: each entry's source is a name rawler's camera files give (`CAMERAS_TOML`) and its target a make and model task 1's reader finds; `crates/raw/tests/corpus/expected.txt` blessed again, its diff the OM-1 Mark II's line alone; the corpus's samples with presets 23, of 21 cameras, the OM-1 Mark II's among them, in `tests/corpus.rs` and `white_balance_presets/tests.rs`, and rawler's names reaching 450 of the file's models.
   - Files: `crates/raw/src/identity.rs`, `crates/raw/src/lib.rs`, `crates/raw/tests/corpus/expected.txt`.
   - Out of scope: the presets in the image context, the denoise crate.
3. **The presets in the image context** (built): `apertrust_plugin::WhiteBalancePreset` and `Camera::white_balance_presets: Arc<[WhiteBalancePreset]>`, empty by default and where serde finds none, copied entry for entry by `apertrust-engine::raw::image_context`, every `Camera` built in tests given it; a test holds the copy.
4. **The operation's fallback** (built): `apertrust_color::as_shot_multipliers` taking the camera's first preset entry, the operation's `defaults` and the tool's both taking it from `apertrust_color::as_shot_coefficients`; the tool's `daylight` doc comment corrected; `docs/ports/temperature.md` exact. Tests: W13, and the operation's own.
5. **Preset rows with a photo's options** ([engine.md](../engine.md#a-photos-options)). Built.
   - Deliver in `apertrust-tools`:
     - `PresetRow::listed`;
     - `ProcessingTool::listed` with its `Listed` entries and their labels;
     - `light` and the provided `matching` over listed ids;
     - an option writing some of the row's controls;
     - `ProcessingDefinition::check` taking a row with no options of its own where it lists;
     - `testing::Sample` gaining listed entries, the worked example.
   - Out of scope: the session, the panel, White Balance's presets.
6. **The session's listed options.** Built.
   - Deliver `PresetState::listed`, computed as the photo opens and after every change and guarded as `matching` is; `ApplyPreset` with a listed id, refusing one the photo does not list (`EditError::NotListed`).
   - Tests with `testing::Sample`.
   - Out of scope: the app, the CLI's `--preset`, White Balance.
7. **The panel.** Built.
   - Deliver:
     - built: the renderer drawing a preset row's own options, then `PresetState::listed`, a text label as given and a message label in the client's numbers;
     - built: `mirror::pending::Pending::show` following `listed` and `matching` on the values shown;
     - built: `apertrust_ui::components::Choice`'s heading entry (`heading_before`; darktable's combobox section: drawn left-aligned in the list, not selectable, skipped by the keys and the pointer, a label to AccessKit), in the gallery and its snapshots (`dropdown-heading`);
     - built: the heading with the camera's maker and model before the listed options, from `ProcessingTool::listed_heading` on the photo's image context, reported as `PresetState::heading` and drawn by the preset row.
   - Out of scope: White Balance's data.
8. **White Balance's camera presets.** Built, but for W14.
   - Deliver `CAMERA_PRESETS`, the `light` control's options, the operation's `preset` gaining `camera` with the binding writing it, Light's `camera`, `options("light")`, `listed`, `light` for a camera preset, `matching` as [above](#the-cameras-presets), the words in three languages.
   - Tests: W10, W11, W12; W14, darktable's panel on copies of the X-T5, a D850 and the X-E4, a hand check, its results and screenshots to go in Results.
   - Files: `crates/tools/src/processing/white_balance.rs`, `crates/tools/tests/white_balance.rs`, `crates/op/temperature/src/lib.rs` (`PRESETS`), `crates/ui/locales/{en-GB,uk,pl}/tools.ftl`, this file's Results.
   - Out of scope: the picker, the CLI.
9. **The master darktable-cli in the harness** (built; decision 27; [testing.md](../testing.md#the-golden-image-harness-during-the-migration)).
   - Deliver: `MASTER_VERSION` (`5.7.0+2603~g19b8bd7bcd`, as the nightly's darktable-cli reports it) and `MASTER_COMMIT` beside `REFERENCE_VERSION` in `crates/golden/src/darktable.rs`; `DARKTABLE_MASTER_CLI` naming it, with no default location; a case declaring its reference, the release or master, checked against its constant and hashed into the cache key; a configuration folder of its own for master's darktable-cli, whose library schema differs; `raw-run --reference master`. [standards/testing.md](../../standards/testing.md#the-golden-image-harness) names the variable.
   - Tests: the version check refuses each darktable-cli as the other; a case's cache key differs between the two references; the harness's end-to-end check (`--ignored`) with both.
   - Files: `crates/golden/src/darktable.rs`, the case table, `raw-run`, `docs/testing.md`, `standards/testing.md`.
   - Out of scope: any case on master, the equivalences, the operations. Then a pull request to the agent kit: the `golden-tests` skill's second darktable-cli, and the `port-module` skill's source step for a port from a master commit.
10. **The applied white balance in the image context** (built; decision 21).
    - Deliver: what White Balance applied, carried past colorin as darktable's `pipe->wb`: the coefficients, the D65 ones, the late correction, Camera reference and whether White Balance ran. All are computed from `temperature`'s parameters as `_wb_from_params` computes it. colorin completes the late correction as D65 over the applied coefficients, and only where White Balance ran (`dt_dev_wb_late_correction`). Highlight Reconstruction's inpaint opposed correction is the same. At `temperature` version 4 every state the tools reach renders as now. The preset "as shot to reference" with coefficients other than the as-shot ones, which no tool's control writes but `Command::Set` and `SetTool` can, renders as master does.
    - Tests: for each version 4 preset at the as-shot coefficients, colorin's and highlight reconstruction's corrections exactly as now; one with other coefficients taking D65 over them; `raw-run` and `pipeline` unchanged on the corpus.
    - Files: `crates/plugin/src/image.rs` (the type), the engine's image context, `crates/op/temperature`, `crates/op/colorin`, `crates/op/highlights`, `docs/plugins.md`, the three port specs.
    - Out of scope: `temperature` version 5, Off, colorin's and highlight reconstruction's other changes on master.
11. **`temperature` version 5** (built).
    - Deliver: `late_correction`; "as shot to reference" gone, and the migration from version 4 as darktable's `legacy_params`; As shot and Camera reference applying the photo's own coefficients; stored coefficients with no preset taking their mode where they equal the photo's; the defaults As shot with the late correction on for a colour raw with a matrix. The tool's version 2 with its migration; Light without "as shot to reference"; `prepare_for_colour_calibration` owned by White Balance with no control until the page, as shot and user modified writing it on where the camera has a colour matrix, camera presets and picks keeping the stored one. The harness writes As shot with the late correction to darktable 5.6.2 as "as shot to reference". The spec's header and the manifest's provenance name the commit.
    - Tests: the migration of every version 4 preset; W1, W5, W6 and W7 updated, W7 against darktable master's migration of test 0174's sidecar; `raw-run --reference master` on the corpus for As shot with and without the late correction, Camera reference and user coefficients with it, highlight reconstruction off on both sides; the exit test on the reference release.
    - Files: `crates/op/temperature`, `crates/tools/src/processing/white_balance.rs`, `crates/tools/tests/white_balance.rs`, the harness's equivalence for `temperature`, `docs/ports/temperature.md`, this file.
    - Out of scope: Off, `channelmixerrgb`, the page's rows, 1-mired steps.
12. **White Balance off a plain skip** (built).
    - Deliver: off, `temperature` is skipped with coefficients 1 and no late correction; `ProcessingTool::off`, which only White Balance implements, removed, with decision 115's mentions of it. The harness writes White Balance off to darktable 5.6.2 as `temperature` on at coefficients 1, user modified.
    - Tests: the Off rows; `off_plans_no_temperature_but_hands_colorin_its_late_correction` replaced by one pinning no late correction; `pipeline --off white_balance` on the EOS 90D.
    - Files: `crates/tools/src/lib.rs`, `crates/tools/src/processing/white_balance.rs`, the engine's planner tests, the harness, `docs/testing.md`, this file's Off, decision 115.
    - Out of scope: everything else of the move.
13. **`channelmixerrgb` version 4** (built).
    - Deliver: `checker_box` and its migration from version 3, owned with no control; From White Balance, its light from the applied coefficients each run, through the D65 ones without the late correction, D50 where none resolves; As shot in camera resolved each run; CAT16 forced for both; the default From White Balance for a colour raw whose as-shot light resolves, unsnapped; gamut compression at 1 as the plain distance. The tool's version 2 with its migration, From White Balance among Illuminant's options. The harness writes From White Balance to darktable 5.6.2 as a custom light at its coordinates under CAT16. The spec's header and the manifest's provenance name the commit.
    - Tests: the migration; the eleven cases and new ones rendered on master: From White Balance at the defaults, after a White Balance change and without the late correction; the defaults' check on the 29 exit samples against master; C0 to C8 updated; the exit test on the reference release.
    - Files: `crates/op/channelmixerrgb`, `crates/color` (the light from the coefficients), `crates/tools/src/processing/colour_calibration.rs` and its tests, the golden cases and the harness's equivalence, `docs/ports/channelmixerrgb.md`, `colour-calibration.md`.
    - Out of scope: the page, the lock, the colour checker.
14. **1-mired steps** (built).
    - Deliver: Temperature in White Balance and in Colour Calibration steps by 1 mired, as master's `gui_init` sets them.
    - Tests: `testing::slider_differences` against master's sliders.
    - Files: the two tools' definitions, and the slider's step where it takes no mired step yet.
    - Out of scope: the page.

**The page** follows, decision 27's step 4 ([The page over darktable 5.8](#the-page-over-darktable-58)), with the lock, its tasks written before it starts. Copy and paste's White Balance rule comes with a camera check in Copy Edit and Apply Edit; until then Copy Edit leaves White Balance out.
