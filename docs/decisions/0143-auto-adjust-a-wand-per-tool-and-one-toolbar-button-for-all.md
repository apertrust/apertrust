# 0143. Auto adjust: a wand per tool and one Toolbar button for all

## Context

Many photos want the same first moves: the exposure set, then each tool that can measure the photo set from what it measures. darktable gives some modules a picker or a wand for this, one module at a time. Decision [0028](0028-tools-bound-to-operations.md) gave a definition a flag for an Auto, `ProcessingDefinition::auto: bool`. It has no button in the header, and the Photo menu's Auto is its only door. Every tool has it `false`, and how an Auto reads the photo was left open. Decision [0088](0088-exposures-page-as-redesigned.md) dropped Auto from Exposure, its automatic mode being its one automatic way.

The question is how a person adjusts a photo in one click with every tool that knows how. There must be no second way of working beside the tools' pickers and wands. It must also stay within the principles: an explicit request, visible as ordinary values, one undo away (principles 7 and 8). Built: the declaration, the session's command, the header's wand, the Toolbar's Auto adjust, and Exposure's, White Balance's, Colour Calibration's and Dynamic Range's auto adjust. Planned: the Photo menu's Auto adjust ▸.

## Decision

**Each tool that can adjust itself declares one auto adjust, run from a wand in its header. One Toolbar button runs every checked tool's auto adjust at once, as one change.** Auto adjust is a shortcut that speeds up the photographer's work. It replaces neither a tool's pickers nor its wands, and has no adjustment of its own. It writes the tool's controls exactly as the tool's own picker or wand would.

### What a person sees

- **The tool's wand.** A tool with auto adjust shows a wand button, Lucide's `wand-sparkles`, in its header, left of ↺. A click runs that tool's auto adjust as one change of source Auto, which one Undo reverts. It is drawn disabled, with its reason in its tooltip, while the tool cannot run it: before the photo is live, on a photo open for viewing only, and where the tool gives a reason.
- **The Toolbar's Auto adjust.** An item of the Toolbar, `auto-adjust`, one of the app's own actions, belonging to no tool ([0092](0092-the-toolbar.md)), in the Complete and Essentials workspaces' lists after Redo. A click runs the auto adjust of every checked tool that can run, as one change: in pipeline order, each tool measured on the render with the earlier tools' writes applied. It is disabled while no checked tool can run.
- **Its list.** A chevron after its face opens a list of every tool with auto adjust, in pipeline order, each with a check, as decision 92's own list, as Clipping warnings' is. Every tool is checked by default but one of two exclusive tools (below): White Balance is checked and Colour Calibration is not. It has no menu of its own: a right-click on it opens the toolbar menu, as on any item. In » it is a submenu, Auto adjust, a separator, then the checked items. The chevron opens the list while the face is disabled, so a tool can be checked when none checked can run. An unchecked tool's id is kept in `auto_adjust.skipped` in `settings.toml`, so a tool new to a build starts checked.
- **A tool the workspace hides** (in no tab; a floating one is not hidden) is left out of the Toolbar's run and out of its list, so a run adjusts no tool the person cannot see. The one write a run can still make to a hidden tool is White Balance's hand-back (below): Colour Calibration's Light set back to From White Balance where it holds a light of its own. Its check in `auto_adjust.skipped` is kept, so it comes back as it was once shown again; its own wand is unchanged, where the tool is shown, the Hidden tab included.
- **Two tools may exclude each other,** as White Balance and Colour Calibration do, both setting the photo's light: checking one in the list unchecks the other, so a run from the Toolbar sets the light once.
- **It overwrites, as the tool's pickers and wands do.** A tool set by hand is not skipped: auto adjust writes over the values there, as a pick does. It is an explicit request, one change, undone with one Undo (principles 7 and 8).
- **No default shortcut** for either. Every tool's wand is an action, `tool-<tool>-auto_adjust`, and the Toolbar's is `auto-adjust` ([0136](0136-ids-follow-the-interfaces-english-words.md), [0098](0098-actions-and-shortcuts-after-darktable.md)), so both can be given keys. `auto_adjust` is reserved as a tool's action id, as `tabs` is.
- **The Photo menu's Auto adjust ▸** lists each tool's `tool-<tool>-auto_adjust` by its title, generated from the definitions, each disabled while its wand is.

### The mechanism

- **`ProcessingDefinition::auto_adjust: Option<AutoAdjust>`** replaces decision 28's `auto: bool`. `AutoAdjust::Pick(&'static Picker)` reads one of the tool's declared pickers once over the picker's default area, darktable's 2 % to 98 % of the photo on each axis (`DEFAULT_AREA`). The area is never shown on the photo. So it writes exactly what that picker turned on at its default area writes. `AutoAdjust::Compute` is one of the tool's computes (`Command::Compute`, as the Tone Equalizer's Fit zones), worked out from its readouts. It is Tones' ([0147](0147-tones-auto-adjust-all-four-sliders-from-the-photos-range.md)): built as the shared API, with Tones' own compute planned. Later variants are added with the tools that need them.
- **`ProcessingTool::auto_adjust_ready`** gives the reason the tool cannot run its auto adjust now, from its values and its pickers' settings, as a message id its wand's tooltip shows; its default is ready. A `Pick` is also not ready where its picker is not (`ProcessingTool::picker_ready`).
- **One session command, `Command::AutoAdjust { tools }`:** each entry is a tool and its pickers' settings as the client keeps them. The session runs the tools in pipeline order. Each is measured on the render with the earlier ones' writes. A `Pick` reads its picker over its default area, as `PhotoModeCommand::Once` does. A tool not ready is skipped, and the client is told which and why, as a notice (`auto-adjust-skipped`), so a run that adjusts the other tools never leaves one unsaid. Every write is one completed change of source Auto, a step of each tool it writes, in one batch where there are several. So one Undo takes it back whole ([0078](0078-undo-redo-and-the-edits-history.md)). It never merges, and makes no step where nothing changes. A tool that is off is turned on as `Once` turns it on. A picker on is turned off first. A command on the edit before the last reading arrives ends it, as either ends a `Once`. It is refused as `Once` is: before the photo is live (`NotLive`), on a photo open for viewing only (`ViewOnly`), and for a tool `Hide` hides (`Hidden`). It is not on the edit, as `PhotoMode` is not, though its picks write it. Its access is `EditOpenPhoto`.
- **One place for the rule:** the wand sends the command with its one tool, the Toolbar with the checked ones.
- **`ProcessingDefinition::auto_adjust_excludes`,** the tools whose auto adjust excludes the tool's, each an `Excluded`. An `Excluded` holds the tool's id. Where the tool's auto adjust first hands something back to it, it also holds a `HandBack`: a choice control of that tool, the option it sets, and the reason the tool's picker is unavailable (`ProcessingTool::unavailable`) that the write ends. `ProcessingDefinition::check` holds each to an id of another tool, once, of a tool with an auto adjust. It holds a hand-back to an auto adjust that picks, or that computes (decision 156). `check::accept` holds an exclusion to both sides and a hand-back to an option of the other tool's control. The app and the session name no tool.
- **A hand-back** is written only where the tool's picker, or its compute, is unavailable for its reason. There it does not stop the auto adjust. The session first runs the other tool's control as a command (`SetControl`, with that tool's follow writes), a step of that tool in the run's change. It then runs the pick, so one Undo takes back both. A compute is measured first, and its hand-back is written with its own writes, or not at all where it writes nothing (decision 156).
- **A command naming both of two exclusive tools** runs both in the pipeline's order, as any other: the session refuses nothing, and the last one's pick is what holds.
- **Decision 28's Auto marks** on the values written are unchanged.
- **`auto_adjust.skipped`,** a list of tool ids in the settings schema, owned by the app, `["colour_calibration"]` by default, applying at once. It is chosen from the Toolbar item's list and is on no page of the Settings dialog, as `guides.type` is chosen from the Toolbar's Guides. An id no tool of this build has is kept.

### Exposure

Exposure's auto adjust is `AutoAdjust::Pick` of its `exposure` picker, read once over its default area toward Picker target: Middle grey by default, or Lightness or Reference as the person has chosen (decision 88). In Automatic mode the wand is disabled, its tooltip is "Automatic mode already sets the exposure", and it never switches the mode. With Reference chosen and no reference set it is disabled, as the picker is. This revises decision 88's "no Auto on Exposure". Automatic mode stays its one automatic mode. Auto adjust is a one-click pick of the picker's default area in Manual mode, a shortcut to what the picker already does, not a second mode.

### White Balance and Colour Calibration

Both set the photo's light, and only one of them does at a time (decision [0027](0027-both-of-darktables-white-balances.md), items 9 and 10), so each has an auto adjust and the two exclude each other:

- **Both are one compute over one estimator,** decision [0156](0156-auto-adjusts-light-grey-pixels-along-the-daylight-locus.md)'s: `AutoAdjust::Compute("light_from_photo")`, the light found among real lights, along darktable's Planckian and daylight loci, under which the most of the photo comes out grey, counted once on `temperature`'s input. Built for both, in place of a pick of each one's picker over its default area, grey-world, which failed where one colour filled the photo. Neither reads its picker: the `spot` and `light` pickers are for a person to point at a neutral surface.
- **White Balance's** writes its coefficients from the estimate's Temperature and Tint. Where Colour Calibration holds a light of its own, the handed-over state, its ◎ is disabled but its auto adjust is not. It hands the light back first: Colour Calibration's Light is set to From White Balance through Colour Calibration's own control, with its own writes in one change, one Undo for both. It hands nothing back where the estimator finds no grey. White Balance never writes Colour Calibration's illuminant itself.
- **Colour Calibration's** writes the light the estimate describes as Daylight, Black body or Custom (decision 156). It takes the light, so White Balance is handed over by decision 27's rules, with nothing more written.
- **Not ready** where the photo has no grey the estimator trusts, its reason saying so, and without a colour matrix, with White Balance's reason.
- **On a monochrome raw** White Balance's is disabled with its picker's reason, "No white balance on a monochrome sensor".
- **The Toolbar's list** checks White Balance and leaves Colour Calibration unchecked by default; checking one unchecks the other.

### Dynamic Range

Dynamic Range's auto adjust is `AutoAdjust::Pick` of its AgX method's `agx_fit_to_photo` picker, Fit to photo, darktable's auto tune levels: the picker read once over its default area. So it writes exactly what that picker turned on there writes: White point and Black point (and the subject, only where the new range clamps it), scaled by Fit margin. It ends the starting point an edit gets from the Toolbar. Exposure sets the middle, White Balance or Colour Calibration the light's colour, and Dynamic Range the ends. Run in pipeline order, it reads the photo after Exposure's and the light's writes, so the ends fit the photo as it is then rendered.

- **Not ready** while the method is not AgX (`ProcessingTool::auto_adjust_ready`, `tool-dynamic_range-auto_adjust-method`, "Only AgX can fit itself to the photo"): Fit to photo is AgX's, and Sigmoid's and Filmic's own fits come with those methods, each in its own issue. The reason shows while Sigmoid is the method.
- **Checked** in the Toolbar's list by default, last in the pipeline's order, excluding no tool.

Tones' auto adjust, all four sliders from its guide's histogram, is decision [0147](0147-tones-auto-adjust-all-four-sliders-from-the-photos-range.md)'s. Other tools get auto adjust later, each in its own issue.

### Steps

One pull request each, each reviewed before the next:

1. This decision and the docs.
2. The shared API: `ProcessingDefinition::auto_adjust`, `ProcessingTool::auto_adjust_ready`, `Command::AutoAdjust` and the header's wand.
3. Exposure's auto adjust.
4. The Toolbar's Auto adjust with its list and `auto_adjust.skipped`.
5. White Balance's and Colour Calibration's auto adjust.
6. Dynamic Range's auto adjust.

## Options considered

- **Keep decision 28's Auto flag, with the Photo menu as its one door:** nothing to find in the tool, and one tool at a time.
- **Auto adjust skipping a tool set by hand:** a request that does nothing where the person asked for it; the pickers and wands it stands for overwrite.
- **One step per tool on the Toolbar, or the tools measured on one render:** several undos for one click, and a later tool measured without the earlier writes it will be rendered with.
- **The Toolbar's run as an adjustment of its own,** a global auto beyond the tools': a second way to set each value, which the tools could not show or explain.
- **A `Pick` reading the whole photo,** 0 % to 100 % on each axis. The wand and the picker turned on at its default area are two doors to one measure. They would write slightly different values, the border's 2 % on each side changing the mean.
- **Exposure in Automatic mode switching to Manual:** a click that changes the mode the person chose.
- **Exposure ignoring Picker target:** a different answer from the tool's own picker.
- **White Balance's auto adjust disabled in the handed-over state,** as its ◎ is: a wand that does nothing where Colour Calibration holds a light, with no way back but the other tool's Light.
- **White Balance's auto adjust writing Colour Calibration's illuminant itself:** a tool writing another's parameter, which decision 27 keeps each tool from; the hand-back runs Colour Calibration's own control.
- **The session refusing both at once, or the app keeping both checked:** two lights set in one click, the second undoing the first; the list keeps one checked, and the session runs what it is sent.
- **The exclusion and the hand-back written in the app or the session:** tool ids in code that a new pair would have to change; both are declared with the tools.
- **The list as the face's own menu alone, or in Settings:** one click further away, and nowhere to see what the button will run.
- **The list on a right-click too, as a menu of its own on the item:** a second door to the same checks, and a right-click on the Toolbar that no longer opens the toolbar menu there. The chevron alone, as Clipping warnings', keeps decision 92's rule.
- **A command per entry point:** the wand and the Toolbar each with their own rule for readiness, order and the step.
- **Default shortcuts:** keys are scarce, and either is one click on screen.

## Consequences

- **Decision 28** names auto adjust where it named Auto, its open question on how Auto reads image statistics settled here; **decision 88** records Exposure's auto adjust; **decision 27**, item 9, White Balance's auto adjust handing the light back through Colour Calibration's control.
- **The docs:** [gui.md](../gui.md) holds the Photo menu's Auto adjust, the header's wand, and the Toolbar item with its list and menu; [tools/README.md](../tools/README.md) rule 10; [tools/exposure.md](../tools/exposure.md), [tools/white-balance.md](../tools/white-balance.md), [tools/colour-calibration.md](../tools/colour-calibration.md) and [tools/agx.md](../tools/agx.md) each tool's auto adjust; [pickers.md](../pickers.md) `Once` as auto adjust's read; [history.md](../history.md) and [session-protocol.md](../session-protocol.md) the command; [principles.md](../principles.md) principle 7's request on a tool; [roadmap.md](../roadmap.md) the six steps.
- **The code, built:** `AutoAdjust`, `ProcessingDefinition::auto_adjust` in place of `auto`, and `ProcessingTool::auto_adjust_ready` (`apertrust-tools`), the message `tool-<tool>-auto_adjust` in place of `tool-<tool>-auto`; `Command::AutoAdjust` (the engine); the wand in the section header and the icon `wand-sparkles` (`apertrust-ui`, the app); Exposure's auto adjust, its reason `tool-exposure-auto_adjust-automatic` (`apertrust-tools`); Dynamic Range's, its reason `tool-dynamic_range-auto_adjust-method` (`apertrust-tools`); White Balance's and Colour Calibration's, decision 156's compute, `ProcessingDefinition::auto_adjust_excludes` with `Excluded` and `HandBack`, held by `ProcessingDefinition::check` and `check::accept` (`apertrust-tools`), the hand-back run by `Command::AutoAdjust` (the engine), and the list's exclusive checks (the app); the Toolbar item (`apertrust-ui`, the app); `auto-adjust` after `redo` in `data/workspaces/complete.toml` and `essentials.toml`; `auto_adjust.skipped` in `data/settings.schema.toml`, `["colour_calibration"]` by default. **Planned:** the Photo menu's Auto adjust ▸ (the app).
