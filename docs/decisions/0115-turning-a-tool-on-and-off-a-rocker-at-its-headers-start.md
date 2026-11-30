# 0115. Turning a tool on and off: a rocker at its header's start

## Context

A switched tool ([0032](0032-tools-off-until-first-touched.md)) that is off shows darktable's defaults exactly as the same tool on at them does. The header's ↺ is the only visible difference, and it is enabled on every untouched tool every photo runs too, so it means nothing about the on state. Screen readers hear "Not applied"; nobody else is told. Nor can a person turn a tool off and back on to see what it does without losing its values: no tool is off with its values kept, and no action turns a tool on or off ([0098](0098-actions-and-shortcuts-after-darktable.md)). The History tab's eye, held, is a peek of the view alone (`Hide`, [0078](0078-undo-redo-and-the-edits-history.md)), never a state of the edit: a second sign of a tool not shown, beside its being off, that means something else.

darktable at the reference release ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)) puts an on/off button first in every processing module's header. Switching a module off keeps its parameters (`_gui_off_callback`, `src/develop/imageop.c:1097-1145`), each toggle is a history item, and consecutive changes of one module replace the top item (`_dev_add_history_item_ext`, `src/develop/develop.c:1249-1300`). Its `enable` element, of the toggle effects, is the module's action (`_action_elements`, `imageop.c:4126-4133`). Its users' complaints are about the button's legibility, on and off told apart by grey tone alone even in the high-contrast theme, never about having one.

The question: how a processing tool's header shows whether the tool is applied, how a person turns it on and off keeping its values, what the edit, the sidecar, the session, the history, the actions and the CLI hold for it, and what a utility's header shows in the same place.

## Decision

**A slot at the start of every tool's header, in place of the chevron:** a processing tool's rocker, which shows and sets whether the tool is applied, keeping its values while it is off; a utility's own icon, which is no button. The History tab's eye becomes the rocker's second control, a toggle of the same on state, no longer a held peek. All of it is planned, in the steps under [Consequences](#consequences). Built: 115.1, a switched tool off with its values kept and `Command::Enable` in the engine; 115.2, the rocker and the header's slot in the design system; 115.3's first part, the rockers in every processing tool's header, utilities' icons (`UtilityDefinition::icon`), ↺ following `edited` and the screen readers' words; its next, `tool-<tool>-enable` for each switched tool, its toggle sending `Enable` as the rocker does.

### The slot

- **Its place:** the first thing in the header, before the title, where the chevron was. Every title starts at the same edge, whatever fills the slot.
- **Its size:** 24 × 30 points, the whole slot the rocker's target, with its own hover plate, so a click aimed at the header never toggles the tool. In Touch mode the target is 44 points ([0094](0094-one-interface-standard-and-touch-modes.md)).
- **The rest of the header,** but for its buttons, still opens and closes the tool on a click, as now, a hover tint on the header saying so. A click on the rocker never opens or closes the tool.

### A processing tool's rocker

**Its drawing:** 15 × 12 points with nearly square corners, 2 of its 12 units, its paddle two thirds (10 points) and its blank one third (5). Neutral greys only, never the accent, one grey for every line. The inner edge between paddle and blank is straight in every state.

| Form | Drawn | Mark |
| --- | --- | --- |
| **On** | The paddle filled, on the right | **I** |
| **Off** | The paddle hollow, on the left; it shares the rocker's outline, so only its inner edge, a straight divider, is drawn | **O** |
| **Fixed** | Filled end to end, at full strength; no button, so it never reads as disabled | **I** |

The shape, filled or hollow, and the mark carry the state, never colour or brightness alone. While the photo takes no edits (none open, opening, or open for viewing only) the rocker shows its state and takes no click, as every control of the tool.

**Its states,** with ↺ beside them:

| State | Rocker | ↺ |
| --- | --- | --- |
| Off with no control off its default: not touched, a tool darktable leaves off, or turned off at its defaults | Off, O | Disabled |
| On at its defaults | On, I | Disabled |
| On, edited | On, I | Enabled |
| Turned off, holding the person's changes | Off, O | Enabled |
| A tool every photo runs | Fixed, I | As its values say |
| A tool every photo runs, the history's end before its default step ([0078](0078-undo-redo-and-the-edits-history.md)) | Off, O, still no button: the history leaves it out, not the edit | As its values say |

**↺ is enabled exactly while the tool holds the person's changes,** a control off its default for the photo, whether the tool is on or off (`ToolState::edited`, below): disabled on a tool on at its defaults, which the rocker turns off, and on an untouched tool every photo runs. It is unchanged in what it does: it turns the tool off and its values back to their defaults (0032).

**A click,** or Space on the focused rocker:

- **on a tool that is off** turns it on: at darktable's defaults if it was never touched, else with its kept values. Writing one of its controls does the same (0032), so a slider never moves without effect.
- **on a tool that is on** turns it off and keeps its values, so the export and every render leave it out.
- Each click is a history step; toggles of one tool in a row merge into one step, dropped where it ends where it started ([History](#history)).

**Focus:** the rocker is a focus stop of its own, before the header's own toggle, in the order drawn; Space toggles it. A fixed rocker is no focus stop.

**Screen readers:** the rocker is a toggle button with one name whatever its state, "Apply <Tool>" ("Apply Vignetting"), its pressed state, on or off, announced apart from the name (AccessKit's `toggled`), its description "Applied at its defaults", "Applied with your changes", "Not applied" or "Turned off; your changes are kept". A click is announced politely. The rocker says the state, so the header's own description no longer starts with "Not applied" (`section-not-applied`), but for a tool every photo runs while the history's end lies before its default step, whose rocker is no button. A fixed rocker is not a button: it is read with the header, whose description says "Always applied".

### A utility's icon

- **Each utility shows its own 16-point icon** in the slot, in `text_secondary`: no button, no hover plate, and a click on it opens and closes the tool as the rest of the header does.
- **The icons** are those the Toolbar and the tab bar already use for Collections, Filters, Keywords, Metadata, Styles, Export, Scopes, History, the Colour picker and the rest; a utility without one gets one from the design system's icons, a new one from Lucide as they are ([0064](0064-licences-gplv3-darktables-provenance-and-bundled-fonts.md)). Each is named by its icon's name in its `UtilityDefinition` (`UtilityDefinition::icon`, [0093](0093-one-tool-model-processing-tools-and-utility-tools.md)), as a toolbar item names its icon ([0092](0092-the-toolbar.md)); a test holds every utility to an icon the design system has.
- **The Import sheet's Import tool** shows its icon there too; nothing in a sheet edits a photo, so it has no rocker.
- **Screen readers:** the icon is decoration, hidden from the tree; the header reads as now.

### The edit and the sidecar

- **A switched tool off may hold values,** kept for when it is turned on again: `ToolValues::enabled` and the values are independent while the tool is switched. A tool off is a no-op whatever it holds: `edit::instances` never binds a tool that is off, and a tool turned on again binds the values it kept.
- **The `.apxmp`** writes `apertrust:enabled="false"` on the entry of a switched tool that is off and holds a value off its defaults; one off with none writes no `enabled`, as now, and one on writes `"true"`, as now ([0048](0048-the-apxmp-format.md)). A file without `false` reads as today: a switched tool with a value off its defaults and no `enabled` is read as on, with a warning, as no build writes it so.
- **No version rises:** today's builds already read `enabled` holding anything but `true` as a newer build's, opening the photo for viewing only (`Newer::Enabled`) rather than dropping it at their next save, and a preset holding it is parked, a style applied without that entry ([0106](0106-presets-and-styles-as-appreset-and-apstyle-files.md)). An addition older builds hold back raises nothing (0048).
- **Presets and styles** hold an entry as the `.apxmp` writes it, so one made from a tool turned off with its values holds `enabled="false"` with them, and applying it turns the tool off with them, as a darktable style can carry a module switched off.
- **darktable's edits** ([0051](0051-importing-darktables-edits.md), planned): a module darktable's history has off with its parameters is imported as its tool off with its values kept.

### The session

- **`Command::Enable { tool, on }`,** a command on the edit, its access `EditOpenPhoto` ([0108](0108-agents-through-apertrust-mcp-joining-the-apps-session.md)), as `SetControl`'s and `ResetTool`'s, so assistants and scripts turn a tool on and off as a person does; allowed in a `Step`:
  - `on: true` turns a switched tool that is off on, with its kept values and darktable's defaults for every control not set;
  - `on: false` turns a switched tool that is on off, keeping its values and marks;
  - a tool already so changes nothing and makes no step;
  - refused for an unknown tool (`UnknownTool`), for a tool the photo does not switch (`NotSwitched`, new), whatever the photo's kind makes it ([0111](0111-images-other-than-raws-opened-and-edited-as-darktable-does.md)), and as every command on the edit is while the photo opens or is open for viewing only;
  - it turns its tool's picker off, as every command on the picker's tool does ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)).
- **The other commands keep their rules** (0032), with the kept values: a write of a control of an off tool, a preset row's option (`ApplyPreset`), a pick or a picker turned on, turns it on with its kept values; `ResetControl` and `Keep` leave it on or off as it is; `ResetTool` clears its values and marks and turns it off; `Reset` turns every tool off; `SetTool` turns it on or off as `values` says, off holding its values and marks; `CancelGesture` puts its on state back with its values.
- **`ToolState`** reports:
  - `switched`, new: whether the photo switches the tool, its definition's `switched` as the photo's kind makes it (0111), which the rocker reads for On and Off against Fixed;
  - `enabled`, as now: whether the tool renders;
  - `edited`: whether a control differs from its default for the photo, the tool on or off. So a tool turned off holding the person's changes is `switched`, not `enabled`, and `edited`.
- **`Values::edited`** counts a switched tool that is on or holds values.
- **`Hide`, `ToolState::hidden` and the picker's `Hidden` refusal stay,** view only, for H's planned peek at the photo without the section under the pointer; the History tab's eye stops sending `Hide` and sends `Enable` ([History](#history)).

### History

- **An `Enable` is one step of its tool,** its entry the tool's whole state after it, `enabled` and values. The History tab's tooltip gives it a row of its own, the tool's on state before → after.
- **Toggles of one tool in a row merge:** an `Enable`'s change merges into the step before it when that step is an `Enable`'s step of the same tool, by decision 78's rule for a control's change but for its times: the same source, no note and no batch, an Assistant step only as that rule lets one merge, the log's last and the end, made by the session's previous command on the edit with nothing between, and never into an `Enable`'s step whose change dropped later steps, so off and on after a click on an earlier step stay two steps and Undo can still bring the dropped steps back. No time counts, as darktable's history replaces its top item for the same module whatever the time.
- **A merged on/off step that ends where it began is dropped,** with its undo record, so flicking a tool off and on to compare leaves no step, and Undo then takes back the change before it. This differs from a control's merged step, which stays (0078).
- **An `Enable` never merges with a control's change,** either way, so turning a tool off after moving its slider leaves two steps.
- **The History tab's eye** on a step's line of a switched tool is a toggle of that tool's on state, the rocker's second control: a click, or Space or Enter while it has the focus, sends the same `Enable { tool, on }`, so it is saved in the edit, followed by the export, undone as any step, and merges by the rule above. While a tool is off, its name is struck through on its lines. No eye on a step of a tool every photo runs, whose rocker is fixed and no button, nor on Reset's line, a group's line or Original. While the photo takes no edits it shows the state and takes no click. To screen readers it is a toggle button named as the rocker, "Apply <Tool>", its pressed state the tool's on state.

### Actions

- **`tool-<tool>-enable`,** one per processing tool, generated from its definition as decision 98 generates the rest, of the `toggle` kind, its effects darktable's `enable` element's (toggle, on, off and their ctrl- and right- forms, each the plain one), owned by the tool's node in the actions tree where darktable lists its `enable` element; no default key. Its effects send `Enable`, a change (0098). On a tool the photo does not switch it is not active, and says so.
- **`enable` is reserved** as an action id, as `tabs` is: no end item may take it, and the tools' check refuses it.
- **Importing darktable's shortcuts** maps `iop/<module>/enable` onto `tool-<tool>-enable`. darktable's left-click fallback on a module's node, which acts on its `enable` element, is not ported: a fallback acts on its own action's elements, and `enable` is an action of its own.

### The CLI

- **`apertrust-cli edit --enable TOOL` and `--disable TOOL`,** each a step of the tool in the run's change, as `--set` makes one, in the order given; a tool the photo does not switch is refused, as `Enable` is.
- **`edit` lists** a switched tool off with its values as `<tool>: off`, its values after it.

## Options considered

- **darktable's power glyph,** a filled disc while on and the outline glyph while off: darktable's own glyph is the one its users cannot read, on and off apart by tone; a filled disc fixes that, but a fixed tool's filled glyph looks like an on one that takes no click, where the rocker's third form, filled end to end, says fixed in a shape of its own, and its I and O say the state in a second way.
- **A switch,** the built `Switch`, 26 × 14, after the title: about 30 points of title lost at the Tools panel's 240 (139 down to about 109), many more titles cut; a column of twenty switches makes the panel a settings page; not darktable's sign.
- **A dot after the title,** a mark alone: no way to turn a tool off and on; dots are the kept markers' and a closed group's already.
- **An eye on the header,** a tap hiding the tool in the view and a hold peeking (the History tab's eye is no view: it sets the edit's own on state, as the rocker does): it mixes a fact of the edit with a view, leaving two "not visible" signs that mean different things, and a latched view lets the screen differ from the export; an eye means "applied" in some editors and "shown" in others.
- **A dimmed title, or a dimmed or shaded section:** dimmed reads as disabled, as if the tool could not be used now.
- **A change bar at the header's start edge,** decision 32 kept, the comparison in ⋯ and on holds: no switch, which is what the tester asked for; a leading bar reads as selection or focus; the latched view two clicks deep.
- **Decision 32 kept whole,** no tool off with its values: a tool's effect cannot be compared without losing its values.
- **Every tool switchable, as darktable lets Exposure be turned off:** the tools every photo runs would need an off state of the edit beside the history's end before their default steps, a change of its own; they stay fixed (0032).
- **`enable` as an element of the tool's node, `tool-<tool>`,** darktable's own form: a menu item and a Toolbar item run an action at its default element and effect ([0091](0091-context-menus-places-and-tools-items-as-actions.md), [0092](0092-the-toolbar.md)), the node's being `show`, so neither could name it.
- **A name that changes with the state,** "<Tool>, on" and "<Tool>, off": a toggle's name stays the same while its pressed state says on or off (WAI-ARIA's switch pattern), so a screen reader would say the state twice.
- **↺ enabled on a tool on at its defaults,** since its reset would change the render: the rocker turns it off already, and ↺ is kept for undoing the person's changes.
- **A tool every photo runs drawn fixed while the history's end lies before its default step:** its I would say the tool is applied where the photo shows it is not.
- **darktable's left-click fallback for `enable` ported,** running `tool-<tool>-enable`: a fallback acts on its own action's elements, and `enable` is an action of its own.
- **The History tab's eye kept as a held peek of the view, beside the rocker:** two signs of a tool not shown, one the edit's and one the view's, that mean different things; the rocker and the eye compare a tool's effect through the edit, a flick off and on leaving no step.
- **Toggles merging by decision 78's 10 s and 2 s:** a look at the photo longer than 2 s between two flicks would leave two steps.
- **Keeping a merged on/off step that ends where it began,** as a control's: every comparison would leave a line in History that changes nothing.
- **Raising the `.apxmp`'s version, or the tool's:** older builds already hold `enabled="false"` back, opening the photo for viewing only.
- **`Enable` at `Person`,** not offered to agents, as History's `GoTo` and `Compress` are not ([0108](0108-agents-through-apertrust-mcp-joining-the-apps-session.md)): an agent already turns a tool on through its controls and off, clearing it, through `ResetTool`, both `EditOpenPhoto`, so holding back the one command that keeps the values protects nothing and stops an assistant comparing a tool's effect.

## Consequences

- **[0032](0032-tools-off-until-first-touched.md)** states a tool off with its values kept, `Enable`, `ToolState::switched` and `edited` as above, the rocker in place of "the panel shows nothing more", and its reset still turning the tool off and clearing it; **[0028](0028-tools-bound-to-operations.md)** lists `Enable` among the commands; **[0078](0078-undo-redo-and-the-edits-history.md)** an `Enable`'s step and its merge, and the eye sending `Enable` in place of `Hide`; **[0093](0093-one-tool-model-processing-tools-and-utility-tools.md)** the header's slot and `UtilityDefinition::icon`; **[0098](0098-actions-and-shortcuts-after-darktable.md)** `tool-<tool>-enable` in place of deviation 11; **[0048](0048-the-apxmp-format.md)** and **[0106](0106-presets-and-styles-as-appreset-and-apstyle-files.md)** `enabled="false"`; **[0051](0051-importing-darktables-edits.md)** darktable's modules off imported off with their values.
- **The steps,** each one pull request, reviewed before the next:
  1. **115.1, the engine:** the off-with-values state in the edit, `Enable`, `NotSwitched`, `ToolState::switched` and `edited`, the sidecar's `false`, the step and its merge. Tests: off with values kept renders as off and keeps them; on again restores them; toggles in a row one step, one ending where it began none; the sidecar round-trips and an old sidecar reads as today; `Enable` in a `Step`, refused on a tool not switched.
  2. **115.2, the design system:** a `Rocker` component, its three forms, hover, focus and Touch size, and the section header's leading slot in place of the chevron (`Section::show_header`), with its own response; the gallery and snapshots in each theme.
  3. **115.3, the app:** processing tools' rockers and utilities' icons in `tools::Head`, a click as `Enable`, ↺ following `edited`, `tool-<tool>-enable`, the History tab's eye sending `Enable` in place of `Hide` and its tool's lines struck through while it is off, the screen readers' words in the four locales. Tests: a click on the rocker toggles and never opens the tool; a click on the header opens it and never toggles; Space on the focused rocker; the names; a fixed rocker taking no click; the eye toggling the tool, a toggle to screen readers, its lines struck through while off, and none on a tool every photo runs, Reset's line, a group's line or Original.
  4. **115.4, the CLI and the docs:** `edit --enable` and `--disable`, and what [tools/README.md](../tools/README.md), [gui.md](../gui.md) and [history.md](../history.md) say of what is built; where they say the eye sends or holds `Hide`, or that a view is view state as the History tab's eye, [session-protocol.md](../session-protocol.md), [engine.md](../engine.md), [events.md](../events.md), [history.md](../history.md), [crates.md](../crates.md), [pickers.md](../pickers.md), [cursors.md](../cursors.md), [tools/README.md](../tools/README.md), [tools/orientation.md](../tools/orientation.md), [gui.md](../gui.md) and [0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md) say it of H's peek, or of `Hide`.
- **Each switched tool's invariant table** gains its off row extended: off with any values renders byte-identical to no edit, and turned off and on again renders as before ([tools/README.md](../tools/README.md#rows-every-table-has)).
- **Out of this decision:** a latched view-only hide; a filter of applied tools, as darktable's active modules group; the light and high-contrast themes' look, checked in step 115.2 against the wireframe's board.
- The agent kit's `ui-conventions` and `tool-bindings` skills are to state the rocker and the off state with values kept.
