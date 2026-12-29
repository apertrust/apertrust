# 0115. Turning a tool on and off: a rocker at its header's start

## Context

A switched tool ([0032](0032-tools-off-until-first-touched.md)) that is off shows darktable's defaults exactly as the same tool on at them does. The header's ↺ is the only visible difference, and it is enabled on every untouched tool an unedited photo runs too, so it means nothing about the on state. Screen readers hear "Not applied"; nobody else is told. Nor can a person turn a tool off and back on to see what it does without losing its values: no tool is off with its values kept, and no action turns a tool on or off ([0098](0098-actions-and-shortcuts-after-darktable.md)). The History tab's eye, held, is a peek of the view alone (`Hide`, [0078](0078-undo-redo-and-the-edits-history.md)), never a state of the edit: a second sign of a tool not shown, beside its being off, that means something else.

darktable at the reference release ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)) puts an on/off button first in every processing module's header. Switching a module off keeps its parameters (`_gui_off_callback`, `src/develop/imageop.c:1097-1145`), each toggle is a history item, and consecutive changes of one module replace the top item (`_dev_add_history_item_ext`, `src/develop/develop.c:1249-1300`). Its `enable` element, of the toggle effects, is the module's action (`_action_elements`, `imageop.c:4126-4133`). Its users' complaints are about the button's legibility, on and off told apart by grey tone alone even in the high-contrast theme, never about having one.

darktable has three kinds of processing module, by two flags each module sets for the image (`hide_enable_button` and `default_enabled`, both false until it does, `dt_iop_load_module_by_so`, `imageop.c:360` and `:382`) and its workflow's auto-applied presets:

- **Always on, with no on/off button** (`hide_enable_button`): rawprepare, demosaic, colorin and colorout. The button is drawn insensitive (`imageop.c:3266`) and its action refused (`_enable_module_callback`, `:3423-3426`).
- **On by default, with a button:** temperature, highlights and flip (`default_enabled` on a raw), and exposure, channelmixerrgb and the tone mapper, which the scene-referred workflow's auto-applied presets turn on. Turning one off skips it in the pipe (`piece->enabled`, `src/develop/pixelpipe_hb.c:522`) and is a history item, its parameters kept; its reset reloads its defaults and turns it on (`_gui_reset_callback`, `imageop.c:2307-2343`, `dt_dev_add_history_item(…, TRUE)` at `:2338`).
- **Off by default:** every other module.

The questions are:

- which tools can be turned off;
- how a processing tool's header shows whether the tool is applied;
- how a person turns it on and off keeping its values;
- what the edit, the sidecar, the session, the history, the actions and the CLI hold for it;
- what a utility's header shows in the same place.

## Decision

**Three kinds of processing tool, darktable's:** always on, on by default and off by default (switched).

**A slot at the start of every tool's header, in place of the chevron:**

- A processing tool's rocker shows and sets whether the tool is applied, keeping its values while it is off. It is fixed for a tool that is always on.
- A utility's own icon, which is no button.

The History tab shows the same rocker on a step's line. It is the header rocker's second control, a toggle of the same on state.

It comes in the steps under [Consequences](#consequences). Built:

- 115.1: a switched tool off with its values kept, and `Command::Enable` in the engine.
- 115.2: the rocker and the header's slot in the design system.
- 115.5: the three kinds in the engine and the tools.
- 115.3's first part: the rockers in every processing tool's header, utilities' icons (`UtilityDefinition::icon`), ↺ following `edited` and the screen readers' words.
- 115.3's second part: the History tab's rocker, the header's `Rocker` sending `Enable` on every tool that is not always on, and `tool-<tool>-enable` for each such tool, its toggle sending the same.
- 115.4: the CLI's `--enable` and `--disable`.

### The three kinds

| Kind | darktable | Tools | Rocker | `Enable` |
| --- | --- | --- | --- | --- |
| **Always on** | `hide_enable_button`: no on/off button | Raw Black/White Point, Demosaic, Input Colour Profile, Output Colour Profile | Fixed, I; no button | Refused (`AlwaysOn`) |
| **On by default** | `default_enabled`, or its workflow's auto-applied preset, with a button | White Balance, Highlight Reconstruction, Orientation, Exposure, Colour Calibration, the tone mapper (AgX) | On at first; Off once turned off | Turns it on or off |
| **Off by default** (switched, [0032](0032-tools-off-until-first-touched.md)) | Neither | Every other: Curves, Tone Equalizer, Colour Balance, Colour Equalizer, Primaries, Haze Removal, Vignetting, Soften, Grain | Off at first; On once touched | Turns it on or off |

- **The definition** says it in two flags, as darktable's two: `ProcessingDefinition::switched`, as now, darktable's `default_enabled` false with no auto-applied preset; and `ProcessingDefinition::always_on`, new, darktable's `hide_enable_button`. A tool with neither is on by default. `check::accept` refuses a tool both switched and always on. A test holds `always_on` to the four modules darktable sets `hide_enable_button` on for a colour raw, `switched` to the modules it leaves off, and the rest to the six it has on by default or its workflow applies.
- **The photo's kind sets them,** as darktable's flags are set per image ([0111](0111-images-other-than-raws-opened-and-edited-as-darktable-does.md)). On an image that is not a raw:
  - White Balance, Highlight Reconstruction, Exposure, Colour Calibration and the tone mapper are switched.
  - Raw Black/White Point and Demosaic, always on, are unavailable and not run. Their rocker is Off with no button, as darktable draws a module with `hide_enable_button` and `default_enabled` false (`dt_iop_gui_set_enable_button_icon`, `imageop.c:1259`).

  darktable's exceptions for a monochrome raw, temperature's and highlights' button hidden, come with monochrome raws.
- **The photo can set a tool on by default off by default** ([0174](0174-a-tools-default-on-state-per-photo-highlight-reconstruction-off-where-nothing-is-clipped.md), planned): `ProcessingTool::off_by_default(image)`, `None` for every tool but Highlight Reconstruction, which is off by default on a raw with no clipped photosite while Raw Black/White Point is untouched. It is the tool's default, decided as the photo opens, with no history step and no edit entry. Off by its photo's default, it behaves as one turned off; only the person turns it on, by its rocker, `Enable` or a write of one of its controls.
- **A tool on by default that is off skips its operations,** as darktable's pipe skips a module that is off: `edit::instances` leaves out each operation it owns a parameter of, as it does for a tool the history leaves not applied (0078), never running it at its defaults. It keeps its values. So it adds nothing of its own whatever it holds (0032), the photo rendering as the default pipeline without its operations. White Balance off is a plain skip too, coefficients 1 and no late correction, as darktable's master's disabled `temperature` is ([0027](0027-both-of-darktables-white-balances.md)).
- **Its reset turns it back on,** as darktable's does: `ResetTool`, its ↺, clears its values and marks and turns it on; `Reset` turns every tool on by default on. A tool its photo sets off by default is reset to that default, off (0174, planned). A switched tool's reset still turns it off (0032).

### The slot

- **Its place:** the first thing in the header, before the title, where the chevron was. Every title starts at the same edge, whatever fills the slot.
- **Its size:** 24 × 34 points, the whole slot the rocker's target, so a click aimed at the header never toggles the tool. In Touch mode the slot is 44 × 48 points, in a header 48 high ([0094](0094-one-interface-standard-and-touch-modes.md)).
- **The rest of the header,** but for its buttons, still opens and closes the tool on a click, as now, with no tint under the pointer, as before. A click on the rocker never opens or closes the tool.

### A processing tool's rocker

**Its drawing:** 18 × 12 points, drawn by fill alone as the Switch is, with no outline. It is a track, and on it a paddle two thirds as wide (12 points), flush, the track's full height. The track and the paddle are rounded on every corner, 2 of the 12 units, nearly square, the paddle's inner edge too.

The track follows the Switch's: `sunken` while Off and `button` while On, `sunken_hover` and `button_hover` under the pointer, `button_pressed` while held down, and `sunken` disabled. It differs from the Switch's in two states:

- Off under the pointer, `sunken_hover` where the Switch's stays `sunken`.
- Disabled On, `sunken` where the Switch's is `button`, on which the disabled paddle would not reach 3:1.

The rocker responds as the header's buttons at its end, ↺, presets and ⋯, the icon buttons ([0081](0081-icon-only-buttons-draw-no-plates-on-is-the-filled-icon.md)):

- No plate in any state.
- The paddle at rest is in `text` while the tool is applied, On or Fixed. It is in a dimmer neutral grey (`rocker`) while it is Off, so the tools applied stand out down the panel at a glance.
- `text_strong` under the pointer, `accent_text` while held down and `text_disabled` disabled.
- High contrast's edge round the slot under the pointer, and the focus ring round the slot.

A setting, Accent colour on rockers (`accent_colour_on_rockers`, General, off by default), draws the On paddle of a processing tool's header rocker in the accent instead: `accent` at rest and focused, `accent_hover` under the pointer, `accent_pressed` held down, `text_disabled` disabled, with the I in `text_on_accent`, `rocker_mark` while disabled. The track, high contrast's outline, the Off and Fixed forms and History's rockers are as above.

High contrast, whose plates have an edge, draws the rocker as an outline in the paddle's colour over a black ground (`rocker_ground`), the paddle rounded on every corner as in the other themes. `Theme::check` holds the paddle to 3:1 on its track in each state of each built-in theme.

| Form | Drawn | Mark |
| --- | --- | --- |
| **On** | The paddle on the right, on a `button` track | **I** |
| **Off** | On mirrored: the paddle on the left, on a `sunken` track, its corners as On's, O on it, a ring in I's stroke and colour | **O** |
| **Fixed** | Filled end to end in `text`, at full strength; no button, so it never reads as disabled | **I** |

The paddle's side and the mark carry the state, never colour or brightness alone; brightness only makes it quicker to read. While the photo takes no edits (none open, opening, or open for viewing only) the rocker shows its state and takes no click, as every control of the tool.

**Its states,** with ↺ beside them:

| State | Rocker | ↺ |
| --- | --- | --- |
| Off with no control off its default: a switched tool not touched or turned off at its defaults, or a tool on by default turned off at its defaults | Off, O | Disabled |
| On at its defaults | On, I | Disabled |
| On, edited | On, I | Enabled |
| Turned off, holding the person's changes | Off, O | Enabled |
| A tool on by default the history leaves not applied: Exposure, Colour Calibration or the tone mapper, with no step up to the end ([0078](0078-undo-redo-and-the-edits-history.md)) | Off, O; a click turns it on | As its values say |
| An always-on tool | Fixed, I | As its values say |
| An always-on tool the photo does not run: Raw Black/White Point and Demosaic on an image that is not a raw (0111) | Off, O, no button | Disabled |

**↺ is enabled exactly while the tool holds the person's changes,** a control off its default for the photo, whether the tool is on or off (`ToolState::edited`, below). It is disabled on:

- a tool on at its defaults, which the rocker turns off;
- a tool on by default turned off at its defaults, which the rocker turns on;
- an untouched always-on tool.

What ↺ does:

- A switched tool's ↺ turns it off and its values back to their defaults (0032).
- One on by default's turns it on at its defaults, darktable's reset. Planned: one its photo sets off by default is reset to that default, off (0174).
- An always-on tool's takes its values back to their defaults.

**A click,** or Space on the focused rocker:

- **on a tool that is off** turns it on: at darktable's defaults if it holds no values, else with its kept values. Writing one of its controls does the same (0032), so a slider never moves without effect.
- **on a tool that is on** turns it off and keeps its values, so the export and every render leave it out.
- **on a tool on by default that the history leaves not applied** turns it on. This is a change as any other: with the end among the default steps, it drops the later steps as decision 78 says, a step of the tool turning it on.
- Each click is a history step; toggles of one tool in a row merge into one step, dropped where it ends where it started ([History](#history)).

**Focus:** the rocker is a focus stop of its own, before the header's own toggle, in the order drawn; Space toggles it. A rocker that is no button, fixed or Off on an always-on tool the photo does not run, is no focus stop.

**Screen readers:** the rocker is a toggle button with one name whatever its state, "Apply <Tool>" ("Apply Vignetting"). Its pressed state, on or off, is announced apart from the name (AccessKit's `toggled`). Its description is "Applied at its defaults", "Applied with your changes", "Not applied" or "Turned off; your changes are kept". A click is announced politely. The rocker says the state, so the header's own description no longer starts with "Not applied" (`section-not-applied`), except for an always-on tool the photo does not run, whose rocker is no button. A fixed rocker is not a button: it is read with the header, whose description says "Always applied".

### A utility's icon

- **Each utility shows its own 16-point icon** in the slot, in `text_secondary`: no button, no hover plate, and a click on it opens and closes the tool as the rest of the header does.
- **The icons** are those the Toolbar and the tab bar already use for Collections, Filters, Keywords, Metadata, Styles, Export, Scopes, History, the Colour picker and the rest. A utility without one gets one from the design system's icons, a new one from Lucide as they are ([0064](0064-licences-gplv3-darktables-provenance-and-bundled-fonts.md)). Each is named by its icon's name in its `UtilityDefinition` (`UtilityDefinition::icon`, [0093](0093-one-tool-model-processing-tools-and-utility-tools.md)), as a toolbar item names its icon ([0092](0092-the-toolbar.md)). A test holds every utility to an icon the design system has.
- **The Import sheet's Import tool** shows its icon there too; nothing in a sheet edits a photo, so it has no rocker.
- **Screen readers:** the icon is decoration, hidden from the tree; the header reads as now.

### The edit and the sidecar

- **A tool that is not always on may be off holding values,** kept for when it is turned on again: `ToolValues::enabled` is its on state, independent of its values. A tool with no entry is in its kind's default state, off if switched, on if on by default. A tool off is a no-op whatever it holds: `edit::instances` never binds it, leaving a switched tool's optional operations out of the plan and a tool on by default's operations out of it, and a tool turned on again binds the values it kept.
- **The `.apxmp`,** for a switched tool: `apertrust:enabled="false"` on the entry of one that is off and holds a value off its defaults; one off with none writes no `enabled`, as now, and one on writes `"true"`, as now ([0048](0048-the-apxmp-format.md)). A file without `false` reads as today: a switched tool with a value off its defaults and no `enabled` is read as on, with a warning, as no build writes it so.
- **The `.apxmp`, for a tool on by default:** `apertrust:enabled="false"` on its entry while it is off, whether or not its values are at their defaults. While on, it writes no `enabled`, and a file without it reads as on, as every file written before. `true` there reads as on. A tool its photo sets off by default (0174, planned) writes `enabled` only where its state differs from that default: `"true"` while on, nothing while off. On such a photo a file without `enabled` reads as that default, off. `enabled` on an always-on tool, or holding anything but `true` or `false`, is a newer build's.
- **No version rises.** Today's builds already read `enabled` holding anything but `true`, or on a tool they do not switch, as a newer build's. They open the photo for viewing only (`Newer::Enabled`) rather than dropping it at their next save. A preset holding it is parked, and a style is applied without that entry ([0106](0106-presets-and-styles-as-appreset-and-apstyle-files.md)). An addition older builds hold back raises nothing (0048).
- **Presets and styles** hold an entry as the `.apxmp` writes it. So one made from a tool turned off holds `enabled="false"`, and applying it turns the tool off with its values, as a darktable style can carry a module switched off.
- **darktable's edits** ([0051](0051-importing-darktables-edits.md), planned): a module darktable's history has off with its parameters is imported as its tool off with its values kept, switched or on by default; an always-on module is never off in darktable.

### The session

- **`Command::Enable { tool, on }`,** a command on the edit, its access `EditOpenPhoto` ([0108](0108-agents-through-apertrust-mcp-joining-the-apps-session.md)), as `SetControl`'s and `ResetTool`'s, so assistants and scripts turn a tool on and off as a person does; allowed in a `Step`:
  - `on: true` turns a tool that is off on, with its kept values and darktable's defaults for every control not set;
  - `on: false` turns a tool that is on off, keeping its values and marks;
  - a tool already so, as `ToolState::enabled` reports it, changes nothing and makes no step. So `on: false` on a tool on by default that the history leaves not applied changes nothing. `on: true` there is a change as any other, one step of the tool, which drops the later steps where the end lies below the last (0078);
  - refused for an unknown tool (`UnknownTool`), for an always-on tool (`AlwaysOn`, `NotSwitched` renamed), and as every command on the edit is while the photo opens or is open for viewing only;
  - it turns its tool's picker off, as every command on the picker's tool does ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)).
- **The other commands keep their rules** (0032), with the kept values:
  - A write of a control of an off tool, a preset row's option (`ApplyPreset`), a pick or a picker turned on turns the tool on with its kept values, whatever its kind, as darktable's `dt_iop_gui_changed` turns a module on.
  - `ResetControl` and `Keep` leave it on or off as it is.
  - `ResetTool` clears its values and marks and turns a switched tool off and a tool on by default on.
  - `Reset` turns every switched tool off and every tool on by default on.
  - Planned: both reset a tool its photo sets off by default to that default, off (0174).
  - `SetTool` turns it on or off as `values` says, off holding its values and marks.
  - `CancelGesture` puts its on state back with its values.
- **`ToolState`** reports:
  - `always_on`, in place of `switched`: whether the tool is always on for the photo, its definition's `always_on` as the photo's kind makes it (0111). The rocker reads it for Fixed, or Off with no button, against On and Off. Whether a tool is off or on by default is its kind's default, which the rocker needs no field for;
  - `enabled`, as now: whether the tool renders. It is false for a tool off, a tool on by default the history leaves not applied, and an always-on tool the photo does not run. The header's rocker, the History tab's rocker and `tool-<tool>-enable` read it: what renders at the history's position, as darktable shows its modules at its history's start;
  - `off`: whether the edit holds the tool off, apart from the history: a switched tool not on, or a tool on by default turned off. A tool the history leaves not applied, at Original say, is not `enabled` but not `off`. Copy Edit, Create a Style…, Save as Preset… and the presets' match read it. It is what the edit itself holds, so none of them saves a tool off that the history alone leaves not applied;
  - `edited`: whether a control differs from its default for the photo, the tool on or off. So a tool turned off holding the person's changes is not `always_on`, not `enabled`, `off` and `edited`.
- **`Values::edited`** counts a switched tool that is on or holds values, and a tool on by default that is off or holds values.
- **`Hide`, `ToolState::hidden` and the picker's `Hidden` refusal stay,** view only, for H's planned peek at the photo without the section under the pointer; the History tab's rocker sends `Enable` ([History](#history)). `Hide` shows a tool as its reset leaves it: a switched tool off, and every other at its defaults, its operations still planned, as the reset of a tool on by default leaves it on.

### History

- **An `Enable` is one step of its tool,** its entry the tool's whole state after it, `enabled` and values. The History tab's tooltip gives it a row of its own: the tool's on state before → after.
- **Toggles of one tool in a row merge.** An `Enable`'s change merges into the step before it when that step is an `Enable`'s step of the same tool. The rule is decision 78's rule for a control's change, but for its times:
  - the same source, no note and no batch, an Assistant step only as that rule lets one merge;
  - the log's last and the end, made by the session's previous command on the edit with nothing between;
  - never into an `Enable`'s step whose change dropped later steps, so off and on after a click on an earlier step stay two steps and Undo can still bring the dropped steps back.

  No time counts, as darktable's history replaces its top item for the same module whatever the time.
- **A merged on/off step that ends where it began is dropped,** with its undo record, so flicking a tool off and on to compare leaves no step, and Undo then takes back the change before it. This differs from a control's merged step, which stays (0078).
- **An `Enable` never merges with a control's change,** either way, so turning a tool off after moving its slider leaves two steps.
- **The History tab's rocker** on a step's line of a tool that is not always on is the header's rocker, the same `Rocker` in the same states. It is its second control, a toggle of that tool's on state.
  - A click, or Space or Enter while it has the focus, sends the same `Enable { tool, on }`. So it is saved in the edit, followed by the export, undone as any step, and merges by the rule above.
  - While a tool is off, its name is struck through on its lines.
  - There is none on a step of an always-on tool, whose rocker is fixed and no button. There is none on a step after the history's end, which does not apply, nor on Reset's line, a group's line or Original.
  - While the photo takes no edits it shows the state and takes no click.
  - To screen readers it is the header's rocker: named "Apply <Tool>", its pressed state the tool's on state, described by the tool's state.

### Actions

- **`tool-<tool>-enable`,** one per processing tool that is not always on, generated from its definition as decision 98 generates the rest. It is of the `toggle` kind. Its effects are darktable's `enable` element's (toggle, on, off and their ctrl- and right- forms, each the plain one). It is owned by the tool's node in the actions tree where darktable lists its `enable` element, and has no default key. Its effects send `Enable`, a change (0098). An always-on tool has none, as darktable refuses its `enable` element on a module with no button.
- **`enable` is reserved** as an action id, as `tabs` is: no end item may take it, and the tools' check refuses it.
- **Importing darktable's shortcuts** maps `iop/<module>/enable` onto `tool-<tool>-enable`, and drops it for an always-on module. darktable's left-click fallback on a module's node, which acts on its `enable` element, is not ported. A fallback acts on its own action's elements, and `enable` is an action of its own.

### The CLI

- **`apertrust-cli edit --enable TOOL` and `--disable TOOL`,** each a step of the tool in the run's change, as `--set` makes one, in the order given; an always-on tool is refused, as `Enable` is.
- **`edit` lists** a tool that is off and holds values as `<tool>: off`, its values after it, and a tool on by default that is off at its defaults as `<tool>: off`.

## Options considered

- **darktable's power glyph,** a filled disc while on and the outline glyph while off. darktable's own glyph is the one its users cannot read, on and off apart by tone. A filled disc fixes that, but a fixed tool's filled glyph looks like an on one that takes no click. The rocker's third form, filled end to end, says fixed in a shape of its own, and its I and O say the state in a second way.
- **A switch,** the built `Switch`, 26 × 14, after the title. About 30 points of title would be lost at the Tools panel's 240 (139 down to about 109), and many more titles cut. A column of twenty switches makes the panel a settings page. It is also not darktable's sign.
- **A dot after the title,** a mark alone: no way to turn a tool off and on; dots are the kept markers' and a closed group's already.
- **An eye on the header,** a tap hiding the tool in the view and a hold peeking (the History tab's eye is no view: it sets the edit's own on state, as the rocker does). It mixes a fact of the edit with a view, leaving two "not visible" signs that mean different things. A latched view lets the screen differ from the export. An eye also means "applied" in some editors and "shown" in others.
- **One grey for every form:** On and Off are then mirror images, told apart only by the paddle's side and a mark at 18 × 12 points, too slow to read down a column of tools.
- **A dimmed title, or a dimmed or shaded section:** dimmed reads as disabled, as if the tool could not be used now.
- **A change bar at the header's start edge,** decision 32 kept, the comparison in ⋯ and on holds. It has no switch, which is what the tester asked for. A leading bar reads as selection or focus, and the latched view is two clicks deep.
- **Decision 32 kept whole,** no tool off with its values: a tool's effect cannot be compared without losing its values.
- **Two kinds, every tool that is not switched fixed.** These tools could not be turned off: Exposure, White Balance, Colour Calibration, the tone mapper, Highlight Reconstruction and Orientation. darktable's button turns each off, and its users compare the photo without the tone mapper or the scene-referred exposure.
- **Every tool switchable, the four always-on ones too:** darktable gives rawprepare, demosaic, colorin and colorout no button, and a photo without its demosaic or its colour profiles is no image an edit means.
- **A tool on by default that is off running at its defaults:** not darktable's off, which skips the module; Exposure at its defaults still adds the scene-referred +0.7 EV and a DNG's baseline exposure, so off would look on.
- **One enum in place of `switched`** (always on, on by default, off by default): there is no flag pair to refuse. But every definition and every read of `switched` changes, where darktable's own model is two flags and `always_on` adds one field.
- **`always_on` derived from the operations,** the raw stage, colorin and colorout: darktable states it per module, as decision 32 refuses deriving `switched` from the manifests.
- **`ToolState` reporting `switched` beside `always_on`:** the rockers and the action need only whether a tool is always on and whether it renders. What the edit holds, `off`, is told apart from the history's position without the kind. A client that needs the kind reads it from the definition.
- **↺ enabled on a tool on by default turned off at its defaults,** since darktable's reset is always available and turns it on. The rocker turns it on, and ↺ stays kept for the person's values, as on a switched tool on at its defaults.
- **A tool on by default writing `false` only while it holds values, as a switched one:** a file without `enabled` reads it as on, so its off at its defaults would be lost.
- **`enable` as an element of the tool's node, `tool-<tool>`,** darktable's own form: a menu item and a Toolbar item run an action at its default element and effect ([0091](0091-context-menus-places-and-tools-items-as-actions.md), [0092](0092-the-toolbar.md)), the node's being `show`, so neither could name it.
- **A name that changes with the state,** "<Tool>, on" and "<Tool>, off": a toggle's name stays the same while its pressed state says on or off (WAI-ARIA's switch pattern), so a screen reader would say the state twice.
- **↺ enabled on a tool on at its defaults,** since its reset would change the render: the rocker turns it off already, and ↺ is kept for undoing the person's changes.
- **A tool on by default drawn fixed, or Off with no button, while the history's end lies before its default step:** its I would say the tool is applied where the photo shows it is not. A click there is a change as any other, a step of the tool (0078).
- **darktable's left-click fallback for `enable` ported,** running `tool-<tool>-enable`: a fallback acts on its own action's elements, and `enable` is an action of its own.
- **The History tab's eye kept as a held peek of the view, beside the rocker:** two signs of a tool not shown, one the edit's and one the view's, that mean different things. The rocker and the eye compare a tool's effect through the edit, a flick off and on leaving no step.
- **Toggles merging by decision 78's 10 s and 2 s:** a look at the photo longer than 2 s between two flicks would leave two steps.
- **Keeping a merged on/off step that ends where it began,** as a control's: every comparison would leave a line in History that changes nothing.
- **Raising the `.apxmp`'s version, or the tool's:** older builds already hold `enabled="false"` back, opening the photo for viewing only.
- **`Enable` at `Person`,** not offered to agents, as History's `GoTo` and `Compress` are not ([0108](0108-agents-through-apertrust-mcp-joining-the-apps-session.md)). An agent already turns a tool on through its controls and off, clearing it, through `ResetTool`, both `EditOpenPhoto`. So holding back the one command that keeps the values protects nothing and stops an assistant comparing a tool's effect.

## Consequences

- Other decisions change with this one:
  - **[0032](0032-tools-off-until-first-touched.md)** states the three kinds, a tool off with its values kept, `Enable`, `ToolState::always_on` and `edited` as above, and the rocker in place of "the panel shows nothing more". A switched tool's reset still turns it off and clears it.
  - **[0028](0028-tools-bound-to-operations.md)** lists `Enable` among the commands.
  - **[0078](0078-undo-redo-and-the-edits-history.md)** gains an `Enable`'s step and its merge, and the History tab's rocker sending `Enable` in place of `Hide`. A default step is a step like any other, as darktable's. A change with the end among the default steps drops it, leaving Exposure, Colour Calibration or the tone mapper not applied (step 9.10).
  - **[0093](0093-one-tool-model-processing-tools-and-utility-tools.md)** gains the header's slot and `UtilityDefinition::icon`.
  - **[0098](0098-actions-and-shortcuts-after-darktable.md)** gains `tool-<tool>-enable` in place of deviation 11.
  - **[0048](0048-the-apxmp-format.md)** and **[0106](0106-presets-and-styles-as-appreset-and-apstyle-files.md)** gain `enabled="false"`.
  - **[0051](0051-importing-darktables-edits.md)** imports darktable's modules off as off with their values.
  - **[0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md)** gains a hidden tool on by default that is off changing the photo.
- **The steps,** each one pull request, reviewed before the next: built, 115.1, 115.2, 115.5, 115.3 and 115.4:
  1. **115.1, the engine** (built): the off-with-values state in the edit, `Enable`, `NotSwitched`, `ToolState::switched` and `edited`, the sidecar's `false`, the step and its merge. Tests: off with values kept renders as off and keeps them; on again restores them; toggles in a row one step, one ending where it began none; the sidecar round-trips and an old sidecar reads as today; `Enable` in a `Step`, refused on a tool not switched.
  2. **115.2, the design system** (built): a `Rocker` component, its three forms, hover, focus and Touch size, and the section header's leading slot in place of the chevron (`Section::show_header`), with its own response; the gallery and snapshots in each theme.
  3. **115.5, the three kinds, in the engine and the tools** (built), before the rest of 115.3:
     - `ProcessingDefinition::always_on` on Raw Black/White Point, Demosaic, Input Colour Profile and Output Colour Profile, `check::accept` refusing it with `switched`, and the test holding the kinds to darktable's.
     - A tool on by default off with its values kept, its operations left out of the plan, White Balance's with no late correction since the move from darktable's master (0027). Its reset and `Reset` turn it on.
     - `EditError::NotSwitched` renamed `AlwaysOn` and refused for always-on tools alone.
     - `ToolState::switched` replaced by `always_on`, and `ToolState::off`, the edit's own on state apart from the history, which Copy Edit, Create a Style…, Save as Preset… and the presets' match read.
     - `Values::edited`.
     - The sidecar's `false` for a tool on by default, and `enabled` on an always-on tool a newer build's.
     - The History tooltip's on/off row for every tool that is not always on.
     - `Enable` on a tool the history leaves not applied.

     What 115.1 built changes with it (#829): `Edit::enable` refusing every tool not switched, `Edit::is_on`, `switch_on` and `tidy`, the sidecar's `switch` and `enabled`, and history's on/off row, each reading `switched` alone.

     Tests:
     - Each tool on by default turned off renders byte-identical to the default pipeline without its operations, its plan and cache keys too. It keeps its values, and on again renders as before.
     - Its `ResetTool` turns it on.
     - `enabled="false"` round-trips at its defaults and with values, and a file without it reads as on.
     - `Enable` is refused on the four always-on tools alone.
     - `Enable` on a tool the history leaves not applied.
     - Six golden pipeline cases, one per tool on by default turned off: White Balance, Highlight Reconstruction, Orientation, Exposure, Colour Calibration and AgX. Each is compared with darktable-cli's render with that module disabled in its history, within the whole pipeline's tolerance ([testing.md](../testing.md#tools-on-by-default-turned-off)). White Balance's reference is the exception: `temperature` on at coefficients 1, user modified, with no late correction, which is what darktable's master applies with it off.
  4. **115.3, the app** (built):
     - processing tools' rockers and utilities' icons in `tools::Head`;
     - a click as `Enable`, ↺ following `edited`, and `tool-<tool>-enable`;
     - the History tab's rocker sending `Enable` in place of `Hide`, and its tool's lines struck through while it is off;
     - the screen readers' words in the four locales.

     The rocker and the header's words:
     - The rocker is Fixed only where `ToolState::always_on`.
     - It is Off with no button only for an always-on tool the photo does not run.
     - It is On or Off as a button for every other tool, a tool on by default the history leaves not applied among them.
     - "Always applied" is for always-on tools alone.

     Built:
     - the rockers, as above, the utilities' icons, ↺ following `edited` and the screen readers' words;
     - the History tab's rocker on every tool that is not always on, switched or on by default, on its steps up to the history's end. It is shown under the pointer or with the focus alone, never at rest, the tool on or off;
     - `tool-<tool>-enable` for every tool that is not always on, its toggle alone, its other effects with decision 98's actions.

     Tests:
     - A click on the rocker toggles and never opens the tool. A click on the header opens it and never toggles.
     - Space on the focused rocker.
     - The names.
     - A fixed rocker taking no click.
     - Exposure's rocker turning it off and on.
     - The History tab's rocker toggling the tool, named and described as the header's, its lines struck through while off, and none on an always-on tool, Reset's line, a group's line or Original.
  5. **115.4, the CLI** (built): `edit --enable` and `--disable`, refused for an always-on tool, and what [tools/README.md](../tools/README.md) and [crates.md](../crates.md) say of them.
- **Each tool's invariant table** gains its off rows ([tools/README.md](../tools/README.md#rows-every-table-has)):
  - A switched tool off with any values renders byte-identical to no edit. Turned off and on again, it renders as before.
  - A tool on by default off with any values renders byte-identical to the default pipeline without its operations. Turned off and on again, it renders as before. Its reset renders as no edit.
- **Out of this decision:** a latched view-only hide; a filter of applied tools, as darktable's active modules group; the light and high-contrast themes' look, checked in step 115.2 against the wireframe's board; darktable's monochrome exceptions.
- The agent kit's `ui-conventions` and `tool-bindings` skills are to state the rocker, the three kinds and the off state with values kept.
