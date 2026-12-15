# 0142. Tone mapping: one tool with a Method row

## Context

darktable's AgX, sigmoid and filmic rgb do one job: each turns the light the camera caught into a picture a screen or a print can show. One runs per edit ([0033](0033-one-tone-mapper-per-edit.md)). As tools of their own they would need four headers named for one job, Tone mapping (Spektrafilm) at 26 characters the panel's longest title, and a rule across four tools that only one is used. The wireframe's board draws them as one tool, Tone mapping, whose first row chooses the method.

AgX is the only tone mapper ported as a tool. Sigmoid's and filmic rgb's operations are ported; Spektrafilm comes after the reference release. Nothing is released, so ids can still change with no migration ([0136](0136-ids-follow-the-interfaces-english-words.md)).

## Decision

**One tool, Tone mapping, named for its job, with the tone mappers as its methods.** It is built now, with AgX its one method, and takes AgX's place: on by default ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)), background only until layers, in the Adjust tab after Exposure ([0038](0038-the-side-panels-tabs-by-editing-stage.md)). Sigmoid, Filmic and Spektrafilm each join as a method when ported.

**The Method row:** a segmented choice (`ChoiceStyle::Segmented`), the first row under the header, above the tabs, with no label. Its options are the methods ported, listed from the simplest to the most advanced, so the simplest is met first: Sigmoid, two main sliders, then AgX. AgX stays the default wherever it stands on the row. Filmic and Spektrafilm, as they are ported, take their places by the same rule.

- **Each segment's tooltip** says what the method is for, then darktable's module.
- **The segments are sized to their names,** the spare room shared; at the Tools panel's narrowest, 240 points, their padding tightens to 5 points, and where a translation makes the names too long for the room the row falls back to a list (planned with the second method).
- **Spektrafilm's segment** is dimmed until its film data is downloaded, its tooltip saying so (planned with its port).

**Under the Method row, the chosen method's page and nothing else.** AgX's is decision [0141](0141-agxs-page-as-redesigned-tones-and-colours.md)'s, its two tabs Tones and Colours; Sigmoid's decision [0146](0146-sigmoids-page-one-page-and-two-closed-groups.md)'s, one page with two closed groups.

**How `method` is held: a control of the tool alone** ([0126](0126-controls-of-a-tool-alone-and-controls-with-no-row.md)).

- `method` is a choice control of `tone_mapping`, its options the methods ported, its default `agx`. It is stored in the edit with the tool's other values, through the same commands, history, `.apxmp`, presets and copy and paste, and binds no operation parameter. While AgX is the only method, `bind` binds AgX's controls without reading it; with the second method it reads it to choose which method's controls it binds (planned).
- **Its default stays `agx`,** so an edit holding no `method` is AgX's, now and after other methods come. While AgX is the only option nothing writes it.
- **Each method's controls are controls of the one tool,** under the method's prefix (below). The tool owns every parameter of its methods' operations (`ProcessingTool::owns`), and `bind` binds only the chosen method's controls; the others stay in the edit untouched, so a switch back restores them.
- **Only the chosen method's operation runs,** at its own place in the pipe: AgX working 45.5, sigmoid 45.3, filmic rgb 46.0 ([0022](0022-pipeline-order-and-the-default-pipeline.md)). With the second method, the plan leaves out the operation of every method not chosen, as `edit::instances` leaves out the operations of a tool turned off ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)), and each tab belongs to one method, shown while `method` holds it, as `Row::When` shows rows (planned).

**Switching method** (planned with the second method):

- one change of `method`, one history step, "Tone mapping: AgX → Sigmoid";
- each method keeps its own values, so a switch back restores them;
- presets listed under their method's heading in the presets pull-down.

**darktable's edits** (planned): darktable's `agx` imports onto Tone mapping with the method AgX once the `agx` operation decodes darktable's parameters ([0051](0051-importing-darktables-edits.md)). With the second method, whichever tone mapper the edit has on, the first unblended one in pipe order ([0051](0051-importing-darktables-edits.md)), becomes the method, and any other is left out as decision 51 reports it, `ToneMapper`, or `Blend` for a blended one.

**Layers** (planned with layers, [0033](0033-one-tone-mapper-per-edit.md)): a layer choosing its own tone mapper chooses its Method.

**The Default tone mapper setting,** Settings › Processing › New edits › Default tone mapper, is decided and built with the second method: with one option it would set nothing.

- **What it sets:** the method a photo's edit starts on, AgX by default. An edit already made keeps its method, and so does a darktable edit.
- **Its options:** the methods ported, Spektrafilm dimmed until its data is downloaded.
- **darktable's equivalent** is its workflow preference, auto-apply pixel workflow defaults. Its display-referred (legacy) and none are left out: the legacy tone tools are not included (`docs/tools/README.md`, rule 9), and none would leave the scene's light unmapped on screen.

**The ids** ([0136](0136-ids-follow-the-interfaces-english-words.md)):

- the tool `tone_mapping`, in place of `agx`; its control `method`, with the options `sigmoid` and `agx`, and `filmic` and `spektrafilm` in their places as they are ported;
- **every id of a method's page carries the method's prefix,** since the methods share labels such as Contrast and Look: AgX's controls (`agx_white_point`, `agx_contrast`, `agx_curve_gamma`, …), tabs (`agx_tones`, `agx_colours`), groups (`agx_look`, `agx_curve`, …), preset row (`agx_colour_style`), pickers (`agx_fit_to_photo`, `agx_white_point`, …), warnings (`agx_highlight_roll_off`, `agx_shadow_roll_off`) and actions (`agx_match_exposure`, `agx_copy_from_before`). A choice's or preset row's options keep theirs: `agx_colour_style`'s `blender_like`, `agx_base_primaries`' `rec2020`;
- everything built from them follows: `--set tone_mapping.agx_white_point=8`, `.apxmp`'s names, `tool-tone_mapping-…` action and Fluent ids, `tools.tone_mapping.*` settings;
- the operations keep darktable's names: `agx`, `--param agx.range_white_relative_ev`, `crates/op/agx`.

The tool's version stays 1. Before the first release the rename has no migration ([0136](0136-ids-follow-the-interfaces-english-words.md)).

## Options considered

- **Each tone mapper a tool of its own, as darktable has them:** four titles for one job, the longest 26 characters, a rule across four tools that only one is used, and a setting deciding which tool the Adjust tab shows.
- **Keep the tool AgX until a second method is ported:** every AgX id, action, Fluent message and test would be renamed a second time, after more is built on them.
- **`method` as a preset row,** which stores nothing and shows the option whose values the tool holds: two methods at their defaults hold the same values, so the edit could not say which it uses.
- **The method read from which operation's values are off their defaults:** an edit on Sigmoid at its defaults would read as AgX.
- **`method` as a field of the edit outside the tool's controls:** a second path through commands, history, the sidecar, presets and copy and paste, where a control of the tool alone already has all of them.
- **A switch clearing the other method's values:** a switch back would lose a person's work; the values left render nothing.
- **Method ids with no prefix:** AgX's Contrast and Sigmoid's would share `contrast`, and AgX's Look group filmic rgb's Look tab.
- **The Default tone mapper built now:** one option, nothing to choose.

## Consequences

- **Decisions 2, 33, 135, 136 and 141** say the tone mappers are one tool's methods, Filmic a method, and the ids `tone_mapping` and `agx_…`; [tools/README.md](../tools/README.md) lists Tone mapping in AgX's row and states its rules; [tools/agx.md](../tools/agx.md) is the AgX method's page; [engine.md](../engine.md) (The tone mapper) and [roadmap.md](../roadmap.md) give the plan.
- **The steps,** one pull request each, a commit per piece, each reviewed before the next:
  1. This record and the docs.
  2. The tool: `tone_mapping` in place of `agx`, the Method row of one segment, `method` a control of the tool alone, AgX's ids under `agx_`, the words in the four languages, the workspaces' tool lists, `pipeline --off tone_mapping`, the frame and definition tests; then every doc that describes the built tool by its old ids (`docs/crates.md`, `docs/gui.md`, `docs/history.md`, `docs/pickers.md`, `docs/testing.md`, `docs/session-protocol.md`).
  3. Planned, with the second method: switching, the plan leaving out the methods not chosen, a tab per method, presets under method headings, the segments' narrow fallback, darktable's other tone mappers imported as the method, and the Default tone mapper setting.
- **Unchanged:** the `agx` operation, its parameters, every golden case and every render.
