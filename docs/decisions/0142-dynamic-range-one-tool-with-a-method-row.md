# 0142. Dynamic Range: one tool with a Method row

## Context

darktable's AgX, sigmoid and filmic rgb do one job: each turns the light the camera caught into a picture a screen or a print can show. One runs per edit ([0033](0033-one-tone-mapper-per-edit.md)). As tools of their own they would need four headers named for one job, Tone mapping (Spektrafilm) at 26 characters the panel's longest title, and a rule across four tools that only one is used. The wireframe's board draws them as one tool whose first row chooses the method.

The tool needs a name that people find. "Tone mapping" is darktable's and colour science's term. But people coming from commercial raw editors have no tool by that name. There the step hides in the camera profile, and they look for dynamic range and for recovering highlights. Beside it, Tones and the Tone Equalizer would make three tools whose names start with "Tone".

AgX is the only tone mapper ported as a tool. Sigmoid's and filmic rgb's operations are ported; Spektrafilm comes after the reference release. Nothing is released, so ids can still change with no migration ([0136](0136-ids-follow-the-interfaces-english-words.md)).

## Decision

**One tool, Dynamic Range, named for its job, with the tone mappers as its methods.** It is built as `dynamic_range`, with Sigmoid and AgX its methods, and takes AgX's place. It is on by default ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)), background only until layers, in the Adjust tab after Exposure ([0038](0038-the-side-panels-tabs-by-editing-stage.md)). Filmic and Spektrafilm each join as a method when ported.

**The name, Dynamic Range:** the job is fitting the scene's light into what a screen or a print can show, and the methods' rows are about that range: AgX's Fit to photo, White point and Black point in EV, its strip, Contrast and the roll-offs; Sigmoid's Contrast and Output white and black. Photographers know the term, and it sets the tool apart from Tones and the Tone Equalizer.

- **Its header's tooltip** says it is the photo's base rendering, how the scene's light fits the screen, the part of a camera profile it takes.
- **Find Tool…'s aliases** keep the earlier and darktable's words and add those of people from commercial raw editors: tone mapping, tone mapper, filmic, AgX, sigmoid, profile, look, film, highlight recovery.
- **"Tone mapper"** still names the kind of operation in the docs and the code; AgX's Fit margin row keeps its label, though darktable calls it dynamic range scaling.

**The Method row:** a segmented choice (`ChoiceStyle::Segmented`), the first row under the header, above the tabs, with no label. Its options are the methods ported, listed from the simplest to the most advanced, so the simplest is met first: Sigmoid, two main sliders, then AgX. AgX stays the default wherever it stands on the row. Filmic and Spektrafilm, as they are ported, take their places by the same rule.

- **Each segment's tooltip** says what the method is for, then darktable's module.
- **The segments are sized to their names,** the spare room shared. At the Tools panel's narrowest, 240 points, their padding tightens to 5 points. Where a translation makes the names too long for the room, the row falls back to a list (planned).
- **Spektrafilm's segment** is dimmed until its film data is downloaded, its tooltip saying so (planned with its port).

**Under the Method row, the chosen method's page and nothing else.** AgX's is decision [0141](0141-agxs-page-as-redesigned-tones-and-colours.md)'s, its two tabs Tones and Colours; Sigmoid's decision [0146](0146-sigmoids-page-tones-and-colours.md)'s, the same two tabs, so a switch of method reads the same; the tab selected stays across a switch.

**How `method` is held: a control of the tool alone** ([0126](0126-controls-of-a-tool-alone-and-controls-with-no-row.md)).

- `method` is a choice control of `dynamic_range`, its options the methods ported, its default `agx`. It is stored in the edit with the tool's other values, through the same commands, history, `.apxmp`, presets and copy and paste, and binds no operation parameter. `bind` reads it to choose which method's controls it binds.
- **Its default stays `agx`,** so an edit holding no `method` is AgX's, now and after other methods come. Only a switch writes it, or a new photo's default step on another method (the Default tone mapper setting, below).
- **A reset of the tool keeps the edit's `method`,** as darktable's reset of sigmoid stays on sigmoid: every other control goes back to its default and the tool turns on ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)).
- **A reset of the whole edit goes back to a new photo's edit,** on the Default tone mapper's method (below), whatever method the edit held, as darktable's reset of the history applies the workflow's defaults again: History's Reset, a style applied in Replace mode and the CLI's `edit --clear`, each to the edit a new photo's default steps fold to, `history::Defaults::edit`. A Replace on several photos says so in its notice where its reset moved some to the method, and the style sets none of its own: "Warm film applied to 40 photos; 12 moved from AgX to Sigmoid, the default tone mapper", or "12 moved to Sigmoid, the default tone mapper" where they came from more than one method. It says nothing for one photo, whose Method row shows the change, nor for Reset Edit.
- **Each method's controls are controls of the one tool,** under the method's prefix (below). The tool owns every parameter of its methods' operations (`ProcessingTool::owns`), and `bind` binds only the chosen method's controls; the others stay in the edit untouched, so a switch back restores them.
- **Only the chosen method's operation runs,** at its own place in the pipe: AgX working 45.5, sigmoid 45.3, filmic rgb 46.0 ([0022](0022-pipeline-order-and-the-default-pipeline.md)). The plan leaves out the operation of every method not chosen, as `edit::instances` leaves out the operations of a tool turned off ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)). The tool names the chosen one's (`ProcessingTool::runs`). Each tab belongs to one method, shown while `method` holds it (`ProcessingTool::tabs`).

**Switching method:**

- one change of `method`, one history step, its line "Dynamic Range" and its tooltip "Method, AgX to Sigmoid";
- each method keeps its own values, so a switch back restores them;
- presets listed under their method's heading in the presets pull-down. A method's preset sets `method` and that method's controls, and leaves the other methods' values as they are, so it too keeps each method's own. A person's preset holding several methods' values sets each it holds.

**darktable's edits** (planned): darktable's `agx` imports onto Dynamic Range with the method AgX once the `agx` operation decodes darktable's parameters ([0051](0051-importing-darktables-edits.md)). Whichever tone mapper the edit has on, the first unblended one in pipe order ([0051](0051-importing-darktables-edits.md)), becomes the method. Any other is left out, as decision 51 reports it: `ToneMapper`, or `Blend` for a blended one. This comes with the import's gate, roadmap step 51.7.

**Layers** (planned with layers, [0033](0033-one-tone-mapper-per-edit.md)): a layer choosing its own tone mapper chooses its Method.

**The Default tone mapper setting,** Settings › Processing › New edits › Default tone mapper, `engine.tone_mapper`, built.

- **What it sets:** the method a photo with no edit starts on, Sigmoid by default. darktable's reference release ships its workflow preference at scene-referred (sigmoid), so a new photo's base look is darktable's default one. Sigmoid's is the simpler page. A new photo's default steps record it, Dynamic Range's holding `method` except for AgX. So the edit its first change writes keeps it whatever the setting says later. An edit already made keeps its method, and one holding none stays AgX's. So does a darktable edit. The Toolbar's Auto adjust leaves Dynamic Range as it is on Sigmoid ([0146](0146-sigmoids-page-tones-and-colours.md)), where a new photo now starts.
- **Its options:** the methods ported, in the Method row's order, Sigmoid then AgX; Spektrafilm dimmed until its data is downloaded (planned with its port).
- **Who reads it:** the binaries, as decision 43 has engine settings. The app hands it to its session as it starts and at each change (`Command::ToneMapper`), for the next photo with no edit. The CLI's `export`, `preview` and `edit` read it, `--conf engine.tone_mapper=sigmoid` among them. The golden harness reads no setting, so its renders and every golden case stay as they are.
- **darktable's equivalent** is its workflow preference, auto-apply pixel workflow defaults. Its display-referred (legacy) and none are left out: the legacy tone tools are not included (`docs/tools/README.md`, rule 9), and none would leave the scene's light unmapped on screen.

**The ids** ([0136](0136-ids-follow-the-interfaces-english-words.md)):

- the tool `dynamic_range`, in place of `agx`; its control `method`, with the options `sigmoid` and `agx`, and `filmic` and `spektrafilm` in their places as they are ported;
- **every id of a method's page carries the method's prefix,** since the methods share labels such as Contrast and Look: AgX's controls (`agx_white_point`, `agx_contrast`, `agx_curve_gamma`, …), tabs (`agx_tones`, `agx_colours`), groups (`agx_look`, `agx_curve`, …), preset row (`agx_colour_style`), pickers (`agx_fit_to_photo`, `agx_white_point`, …), warnings (`agx_highlight_roll_off`, `agx_shadow_roll_off`) and actions (`agx_match_exposure`, `agx_copy_from_before`). A choice's or preset row's options keep theirs: `agx_colour_style`'s `blender_like`, `agx_base_primaries`' `rec2020`;
- everything built from them follows: `--set dynamic_range.agx_white_point=8`, `.apxmp`'s names, `tool-dynamic_range-…` action and Fluent ids, `tools.dynamic_range.*` settings;
- the operations keep darktable's names: `agx`, `--param agx.range_white_relative_ev`, `crates/op/agx`.

The tool's version stays 1: before the first release its ids change with no migration ([0136](0136-ids-follow-the-interfaces-english-words.md)).

## Options considered

- **Each tone mapper a tool of its own, as darktable has them:** four titles for one job, the longest 26 characters. A rule across four tools that only one is used. A setting that decides which tool the Adjust tab shows.
- **The name Tone mapping:** exact for darktable users, jargon to people from commercial raw editors, and the third tool named "Tone" beside Tones and the Tone Equalizer.
- **Base look:** close to a camera profile's idea of a starting rendering, and the Method row reads well as a choice of look. But the rows are about range, not a look, and "look" already names styles, AgX's Look group and colour grading.
- **Rendering:** plain but vague, saying nothing of what the rows do.
- **Contrast and range:** names what Essentials shows but not the methods' colour rows, AgX's Colours tab and Sigmoid's hue rows.
- **Keep the tool AgX until a second method is ported:** every AgX id, action, Fluent message and test would be renamed a second time, after more is built on them.
- **`method` as a preset row,** which stores nothing and shows the option whose values the tool holds: two methods at their defaults hold the same values, so the edit could not say which it uses.
- **The method read from which operation's values are off their defaults:** an edit on Sigmoid at its defaults would read as AgX.
- **`method` as a field of the edit outside the tool's controls:** a second path through commands, history, the sidecar, presets and copy and paste, where a control of the tool alone already has all of them.
- **A switch clearing the other method's values:** a switch back would lose a person's work; the values left render nothing.
- **Method ids with no prefix:** AgX's Contrast and Sigmoid's would share `contrast`, and AgX's Look group filmic rgb's Look tab.

## Consequences

- **Decisions 2, 33, 135, 136 and 141** say the tone mappers are one tool's methods, Filmic a method, and the ids `dynamic_range` and `agx_…`; [tools/README.md](../tools/README.md) lists Dynamic Range in AgX's row and states its rules; [tools/agx.md](../tools/agx.md) is the AgX method's page; [engine.md](../engine.md) (The tone mapper) and [roadmap.md](../roadmap.md) give the plan.
- **The steps,** one pull request each, a commit per piece, each reviewed before the next:
  1. This record and the docs.
  2. Built: the tool in place of `agx`. It has these parts:

     - the Method row of one segment, with `method` a control of the tool alone
     - AgX's ids under `agx_`
     - the words in the four languages
     - the workspaces' tool lists
     - `pipeline --off dynamic_range`
     - the frame and definition tests

     Then every doc that describes the built tool by its ids changes: `docs/crates.md`, `docs/gui.md`, `docs/history.md`, `docs/pickers.md`, `docs/testing.md` and `docs/session-protocol.md`.
  3. With Sigmoid, the second method: switching, the plan leaving out the methods not chosen, each method's page with the two tabs Tones and Colours, and presets under method headings, built; the segments' narrow fallback planned.
  4. Built: the Default tone mapper setting. Planned: darktable's other tone mappers imported as the method, in roadmap step 51.7, the import's gate.
  5. Built: the name Dynamic Range, `dynamic_range`, its words and Find Tool…'s aliases, and every doc and id that names the tool.
- **Unchanged:** the `agx` operation, its parameters, every golden case and every render.
