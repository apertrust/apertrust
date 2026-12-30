# 0088. Exposure's page as redesigned

## Context

Exposure is the tool most edits touch first. The first pass gives each tool darktable's page ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md), [0029](0029-a-tool-is-darktables-page.md)), and darktable's exposure page has a Mode list; Compensate camera exposure and Highlight preservation mode; Exposure with darktable's picker; Percentile, Target level and the computed exposure in automatic mode ([0087](0087-the-raws-histogram-counted-once-for-an-operation-that-reads-it.md)); Black level correction; and the Area exposure mapping group, whose area mode (correction or measure), input and target patches and Lightness say neither what a pick will do nor what it did. Under decisions 29 and 30 its two camera rows would be drawn disabled on photos where they can never act, and Auto ([0028](0028-tools-bound-to-operations.md)) would be a second automatic way beside automatic mode.

The wireframe's board for the Exposure tool designs a page that explains itself. Taking it departs from darktable's page, making Exposure a darktable tool with a page of Apertrust's own in the first pass ([0131](0131-tones-a-tool-of-apertrusts-own.md)), and from decisions 29 and 30's rule that a control that cannot act is drawn disabled, never hidden. What an edit stores and how a photo renders do not change, so the migration's comparisons are untouched.

## Decision

**Exposure's page is the board's.** Exposure is a darktable tool with a page of Apertrust's own in the first pass ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md), [0131](0131-tones-a-tool-of-apertrusts-own.md)). It takes the place of [0029](0029-a-tool-is-darktables-page.md)'s darktable page. Its controls, their ids, ranges, defaults and bindings, its operation and its processing stay darktable's: no tool version, operation, edit or golden case changes. Built in six steps, the last its check against the board ([tools/exposure.md](../tools/exposure.md#the-page-as-redesigned)). The page, top to bottom:

- **Mode** is a segmented switch, Manual | Automatic, in place of darktable's list. On an image that is not a raw the photo lists Manual alone (`ProcessingTool::options`, [0030](0030-controls-as-darktables.md)), and the switch draws Automatic disabled, its tooltip "Automatic needs a raw photo's histogram"; Manual stays selectable. Holding Manual there, the session reports Mode unavailable, a choice whose photo lists only the option it holds ([0030](0030-controls-as-darktables.md)), and the switch says so option by option rather than dimming whole: Manual drawn chosen as anywhere, Automatic disabled with its reason. An edit pasted there holding Automatic shows Automatic chosen and disabled, as an option the photo does not list, until Manual is chosen; it renders as manual mode meanwhile (decision 87). This is the one segmented choice listed per photo, an exception to decision 30's "a list, never segments".
- **In manual mode:**
  - **Undo exposure compensation −⅔ EV** and **Undo highlight protection +1.0 EV**, labels with the photo's value. They are darktable's Compensate camera exposure and Highlight preservation mode under photographers' words. Each is hidden where the photo gives it nothing to do (below). They come first, above Exposure, as darktable's stack has them.
  - **Exposure**, its picker on its quad. The picker's tooltip and its hint in the viewer bar say what a pick will do, by the Picker target: "Make an area middle grey", "Set the exposure so an area reaches a lightness of L 92 %" (the hint: "Make an area L 92 %"), "Match an area to IMG_2041 (L 62 %)".
- **In automatic mode:** Percentile as **Meter at**, Target level as **Place at**, each tooltip saying what the row measures or sets, and decision 87's computed value as **Exposure applied**. Meter at shows darktable's two decimals, "50.00%", as a slider's value does ([0030](0030-controls-as-darktables.md)), the median named in its tooltip; no word follows a slider's value.
- **Black level correction**, in both modes, a plain slider with darktable's four decimals ([0030](0030-controls-as-darktables.md)), its tooltip "Recovers clipped near-black colours when lowered slightly. Do not use it to deepen blacks: use Black point in Dynamic Range with AgX."
- **The Picker group**, in manual mode, last on the page and closed at first, in place of Area exposure mapping: **Target**, a choice, Middle grey, the default; Lightness, its slider under it, 0 to 100 %, its track darktable's ramp of greys; Reference, the reference row under it. Each option has a tooltip saying what it does. A dot marks the closed group while Target is not Middle grey, its tooltip naming what a pick makes of the area. The setting is `tools.exposure.picker_target`.

**The panel explains nothing in text.** Explanations are tooltips and results are one-line readouts. Only the pick's warnings show inline, one line each in the warning colour, shown only after a pick that needs them. Two are independent: a pick of clipped pixels that also falls short shows both, the clipped line first, since clipping is why it reads short. The third is a pick declined, which writes nothing, alone:

- "The area has clipped pixels", its tooltip "Its lightness reads low: pick an area with no clipped highlights";
- "Exposure at +18 EV: the area is L 12 %, not 50 %". Its tooltip says what limited the pick ("Exposure reached its end of +18 EV"). "Black level was moved to keep black below white" is added only where the pick moved the black;
- "The area is too dark: Exposure is unchanged", its tooltip "Pick an area that is not black", or "The target is black: Exposure is unchanged", its tooltip "Choose a target lighter than L 0 %", where darktable 5.8.0 declines the pick, the area's or the target's Y at most 1e-5.

**Gone from the page:** the Area exposure mapping group, its area mode and patches, and darktable's measure mode.

**Two pickers.**

- **`exposure`** always sets the exposure, toward the target's L: 50 for Middle grey, the Lightness setting, or the reference's. darktable's arithmetic and its black margin are unchanged (E50), so Middle grey picks exactly what Lightness at 50 picks. That arithmetic leaves the black aside, as darktable's does. So the area lands on its target only while the black the operation holds is 0. A colour raw's own black or any Black level correction moves it off by what the black moves it (an area of 0.05 toward 0.184 with a black of 0.01 lands 0.27 EV short).
- **`reference`**, on the Reference row: an area of the exposure operation's input that writes no control. It measures the area by measure mode's arithmetic and hands its L back in `Shown::settings`; the app keeps it with the open photo's path.
- **The reference** stays until it is set again, across photos, folders and restarts. Its row shows:
  - its patch, "L 62 % · IMG_2041" or "· this photo", the name dimmed once the file is gone (checked off the interface's thread as a photo opens and as the setting changes);
  - "none" with none set, and "measuring…" while picking;
  - its picker;
  - ⋯ with Clear Reference and Set Reference from an Area.
- **With Reference chosen and none set,** Exposure's picker is disabled, "Set a reference first, with the picker on the Reference row", and the session refuses its `On`.
- **Clear Reference while that picker is on,** or Reference chosen while it is on with none set: the app sends the settings as `Settings`. The session finds the picker no longer ready, applies nothing and turns it off, as the picker that is on turns off when it cannot go on. Its button is then drawn disabled, with a tooltip saying why, and the next `On` is refused with `NotReady`.

**Settings, none in an edit** ([0043](0043-settings-and-apertrusts-folders.md)), each `owner = "tool:exposure"`:

- `tools.exposure.picker_target`, a choice of `apertrust_tools::processing::exposure::PickerTarget` (`middle_grey`, `lightness`, `reference`), `middle_grey` by default;
- `tools.exposure.lightness`, as it is;
- `tools.exposure.reference_lightness`, a number, 0 to 100 %, one decimal, optional, and `tools.exposure.reference_photo`, text, optional, the source photo's path: the reference, two settings set and cleared together, since the schema has no record kind;
- `tools.exposure.area_mode` removed; an old key in a settings file stays an unknown key.

**Exposure's two camera rows are hidden where the photo gives them nothing to do,** an exception to [0029](0029-a-tool-is-darktables-page.md) and [0030](0030-controls-as-darktables.md)'s "drawn disabled, never hidden" for these two rows alone. Every other control a photo cannot use stays drawn disabled, Temperature and Tint without the camera's matrix among them; another tool's row hidden this way is a decision of its own.

- **`ProcessingTool::visible(control, image) -> bool`**, provided as true, reads the photo alone, never the values, so a row never comes or goes as the person edits. Exposure hides Undo exposure compensation where the camera recorded no bias (`camera_bias(image) == 0`) and Undo highlight protection where the camera held nothing back (`highlight_bias(image) == 0`). A hidden control keeps its value and its binding; on that photo it changes nothing (E31, E33).
- **darktable hides only one of the two.** At the reference release it shows Compensate camera exposure on every photo, as "compensate camera exposure (+0.0 EV)" where there is no bias. It hides only Highlight preservation mode, where `_get_highlight_bias` is 0 (`exposure.c`, `gui_update`). Hiding Undo exposure compensation, like writing its bias in thirds below, is part of this exception, not darktable's behaviour.
- **`ProcessingTool::available` stays** for everything else: a control that the values or the state disable is drawn disabled.
- **The session** computes it as the photo opens and again where its decode's context replaces the metadata's, beside `options`, under `catch_unwind`, and reports it as `ControlState::visible`, true on a panic, with a warning. The renderer skips the row, and screen readers find no node for it.

**Labels with the photo's value: `ProcessingTool::label_value(control, image) -> Option<LabelValue>`,** `None` by default, computed as the photo opens and again where its decode's context replaces the metadata's and reported as `ControlState::label_value`, `None` on a panic.

- `LabelValue { value: f32, unit: Unit, format: ValueFormat }`, plain data. `ValueFormat::Thirds` writes the camera's bias as the camera does, "−⅔", "+1⅓", "0", with one decimal where it is not a third or a half ("+0.7"); `ValueFormat::Decimals(n)` writes n decimals, signed ("+1.0").
- Exposure gives the values its operation takes off and gives back: `camera_bias(image)` in thirds, `highlight_bias(image)` with one decimal. darktable writes both with one decimal, `%+.1f` and `%.1f` unsigned; the thirds and the sign on Undo highlight protection's value are the board's, part of this exception.
- The app draws `tool-<tool>-control-<control>-label-value`, with `$value` in the language's number format, after the label in `text_secondary`, "Undo exposure compensation −⅔ EV" (`ToggleRow::value`). Screen readers hear the label and the value.

**A picker's words by a setting: `Picker::words_by: Option<&'static str>`.** It is the choice setting whose option chooses the picker's tooltip and its hint in the viewer bar, `tool-<tool>-picker-<picker>-promise-<option>` and `-hint-<option>`. The button's name is its promise. The suffixes `-no-photo` and `-this-photo` are for an option that shows a reference whose photo is not known or is the open one. The viewer bar reads "Exposure · Make an area middle grey". `ProcessingDefinition::check` holds it to a choice `Row::Setting` of the tool.

**Whether a picker can start: `ProcessingTool::picker_ready(picker, settings) -> bool`,** true by default, from the tool's settings alone. Exposure's `exposure` is not ready while the target is `reference` and `reference_lightness` has no value. The app draws a picker not ready disabled, its `-unavailable` tooltip saying why; the session refuses its `On` (`SessionError::Refused`, reason `NotReady`), so a script cannot pick toward no reference.

**Rows.**

- **`Row::WhenSetting { setting, is, rows }`:** rows shown while a choice setting holds one of `is`, as `Row::When` does for a control; `ProcessingDefinition::check` holds `setting` to a choice `Row::Setting` of the tool.
- **`Row::Reference { picker, values, photo }`:** the reference row. It names:
  - its picker;
  - the number settings holding the reference's values, its L alone or its L, h and c;
  - the text setting holding its photo's path.

  It joins `Row::pickers()`. A tool's settings, which a picker's `settings` must name, are its `Row::Setting`s and the settings a `Row::Reference` names.
- **`Row::PickWarnings { picker }`:** the warning lines of the last pick of a picker that writes controls.
- **The rows with no control** are `Row::Setting`, a line row with no control at its start, its end items pickers or actions ([0107](0107-packed-lines-one-line-row-with-end-items.md)), `Row::Computed` ([0087](0087-the-raws-histogram-counted-once-for-an-operation-that-reads-it.md)), `Row::Reference` and `Row::PickWarnings`. Colour Calibration's Picker group uses `Row::Reference` and `Row::WhenSetting` too, and `Row::Patches` is gone (decision 27).

**What a pick shows.**

- `Shown` gains `warnings: PickWarnings { clipped: bool, short: Option<Short { exposure, reached, target, black }>, declined: Option<Declined> }`, each warning on its own, the first two possible at once; `black` is whether the pick moved the black; `declined` is `DarkArea` or `BlackTarget`, a pick that wrote nothing.
- `Reading` gains `input_maximum: [f32; 3]`, what each channel of the operation's input reaches where the sensor saturated (`ImageDesc::maximum`), which the session fills in.
- Exposure's pick works out the area's L at the exposure written, the black the operation holds included; `short` where Exposure is held at ±18 EV and the area falls short of its target; `clipped` where some channel's maximum over the area reaches 0.99 × that channel's `input_maximum`.
- The app keeps each tool's `warnings` cleared by the commands that change the tool's values from outside a pick. For a picker with a `Row::PickWarnings`, the live region says its warnings first, then each control the pick changed as every picker's does.

**Automatic mode is Exposure's one automatic mode; auto adjust is a one-click pick** ([0143](0143-auto-adjust-a-wand-per-tool-and-one-toolbar-button-for-all.md)). Decision 28's Auto as a second automatic way is dropped, with its row E51 and its message `tool-exposure-auto`. Exposure's auto adjust is its picker read once over its default area, darktable's 2 % to 98 % of the photo on each axis, toward Picker target. It writes exactly what the picker turned on there writes, and is never shown on the photo. It runs from the wand in its header and the Toolbar's Auto adjust, and, planned, the Photo menu's Auto adjust ▸. In Automatic mode the wand is disabled ("Automatic mode already sets the exposure") and never switches the mode. With Reference chosen and no reference set it is disabled, as the picker is. It is a shortcut to what the picker already does in Manual mode, not a second mode beside Automatic.

**Words and access.** British English is the source; American English, Ukrainian and Polish follow in the same change. Each picker is a toggle button named by its action; Esc ends a pick; Picker target is a choice row, a combo box to screen readers; the pick's warnings are a polite live region.

**The design system** gains these, each with gallery snapshots:
- `ToggleRow::value`;
- a `Segmented` option drawn disabled with its reason as the tooltip. While the photo lists only the option it holds, that option is drawn as anywhere and the others are disabled with their reasons;
- a tooltip per option in `Choice`'s list, and the chosen option's on the closed row;
- a one-line warning row with the warning sign;
- `ReferenceRow`.

**Tests.** E0, E3 and E14 unchanged prove the render did not change. New rows, their tolerances proposed: E52, Middle grey equals Lightness at 50, exact; E53, Reference matches across two photos with biases 0 and −0.67 EV, the area at the reference's L within 0.01 EV with Black level correction at 0 on both, as E50 holds; E54, the reference picker writes nothing, exact. E51 goes.

## Options considered

- **darktable's page as it is:** the area mode's two meanings for one button and the input and target patches say neither what a pick will do nor what it did. Measure mode is the reference row's picker under another name.
- **The redesign after the migration:** it changes no stored value and no render, so nothing the migration compares waits for it, and Exposure is the tool most edits start with.
- **Picker target beside Area exposure mapping:** two places that choose one target.
- **The reference in the edit:** it would be lost on the next photo, the use it exists for, and would put another photo's measure into this one's edit.
- **One record setting for the reference:** the schema has no record kind; two settings set and cleared together need nothing new.
- **Rows the photo rules out drawn disabled,** as decisions 29 and 30 have them: a row that can never act on this photo invites a click that does nothing; darktable already hides Highlight preservation mode there.
- **A declarative condition on the image context** (`Row::WhenImage`): decision 30 rejected a condition language for availability, and the bounds that make a bias zero are the tool's code (`camera_bias`, `highlight_bias`).
- **Visibility from the values too:** rows that come and go as the person edits; `Row::When` already covers modes.
- **The label's value in each control's label message:** a message per photo value cannot be checked against the definition; one id with `$value` serves every tool and lets each language place it.
- **Clipped at a fixed 1.0:** the input's maximum differs by photo and by the raw stage's settings; the operation's input's own maximum, channel by channel, is the bound, since white balance lifts each channel's differently.
- **Readiness enforced by the app alone:** a script could pick toward no reference.
- **The whole Mode switch dimmed on an image that is not a raw:** an edit pasted there holding Automatic could not be set back to Manual.
- **One warning per pick** (`Option<PickWarning>`): a clipped area that also falls short would show only one of the two, and clipping is often why it falls short.
- **The pick corrected for Black level correction:** departs from darktable's arithmetic, which every pick has followed (E50).
- **Auto beside automatic mode,** a statistic of its own: two automatic ways that answer differently. Auto adjust is the picker's own answer, disabled in Automatic mode (0143).
- **Auto adjust switching Automatic mode to Manual:** a click that changes the mode the person chose.

## Consequences

- **The docs** describe the redesign as built: [tools/exposure.md](../tools/exposure.md#the-page-as-redesigned) holds the page, its steps and its rows; [gui.md](../gui.md) the rows and the components; [pickers.md](../pickers.md) the two pickers, the settings, `Shown`, `Reading` and `picker_ready`; [tools/README.md](../tools/README.md) rule 5's pages of Apertrust's own; [ports/exposure.md](../ports/exposure.md) closes its open question on hiding and labels; [engine.md](../engine.md) and [events.md](../events.md) give `ControlState::visible` and `label_value` and the refusal `NotReady`; [crates.md](../crates.md) lists the planned code; [roadmap.md](../roadmap.md) lists the six steps in Phase 2. Decisions 2, 29, 30, 79 and 131 point here, and the first-pass rule in [standards/tools.md](../../standards/tools.md) names it.
- **The code**, built: `ProcessingTool::visible` and `label_value` (`apertrust-tools`), `ControlState::visible` and `label_value` (the engine), `ToggleRow::value`, after the label with no brackets (`apertrust-ui`), the renderer skipping hidden rows, Exposure's options by photo, and `Segmented`'s disabled options, `enabled` and `promise`; `Row::WhenSetting`, `Picker::words_by`, `PickerTarget`, `AreaMode` and the mapping removed (`apertrust-tools`), `Choice::option_tips` (`apertrust-ui`), the settings schema's `tools.exposure.picker_target` and the four locales' words for it; `ProcessingTool::picker_ready`, `Row::Reference` and the `reference` picker (`apertrust-tools`), `NotReady` (the engine), `ReferenceRow` (`apertrust-ui`), the app's reference row, `ToolSettings` with optional and text settings and the photo-gone check, and the schema's two reference settings. Built too: `Row::PickWarnings`, `Shown::warnings` with `Short::black` (`apertrust-tools`), `Reading::input_maximum` (the engine), `WarningRow` (`apertrust-ui`), the app's warning lines and their words in the live region, and the four locales' words for them.
- **Unchanged:** the edit, the tool's version, the operation and every golden case; Colour Calibration's Picker group (decision 27) took the same pieces and `Row::Patches` went.
- **Every other darktable tool** keeps darktable's page until the migration ends; another redesign before then is a decision of its own, under [0131](0131-tones-a-tool-of-apertrusts-own.md)'s rule.
