# 0152. Main controls first

## Context

A tool is darktable's page, every control darktable shows, in its tabs and groups ([0029](0029-a-tool-is-darktables-page.md)). For a photographer coming from commercial raw editors that is a lot to read: Colour calibration, Vignetting or Colour balance show many rows, and the few they would reach for sit among the rest. The Essentials workspace ([0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md)) already shows fewer tools; it should also show fewer rows in each tool.

What constrains it:

- **Nothing out of reach.** A row a person cannot find is a row they cannot fix, and a hidden value that changes the photo with nothing on screen breaks "what you see is true" ([0001](0001-what-apertrust-is-the-principles.md)). [0029](0029-a-tool-is-darktables-page.md) has no Advanced toggle for that reason.
- **One tool, one look.** A tool should look the same wherever it shows, so what a person learns in one workspace holds in the next.
- **Interface state only.** Which rows show never changes the edit or the render ([0029](0029-a-tool-is-darktables-page.md), [0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md)).

## Decision

**Each processing tool declares its main controls, and a workspace with Main controls first on shows only those, with the rest behind More (n) at the tool's foot.** Essentials has it on, Complete off. For 0.1: built.

**Main controls are global.** Each tool declares them once, in its definition, the same in every workspace. They are chosen for photographers coming from commercial raw editors: what they reach for there is a main control. A workspace only says whether its tools show main controls first or every control.

- **The field** (built): `ToolDefinition::main_controls: &'static [&'static str]`, beside `tabs`, `before` and `after`, the ids of the controls, groups and widgets shown first. An empty list means the tool is always shown whole; a utility declares none.
- **`ProcessingDefinition::check` refuses,** each with a `DefinitionError` of its own: an id the tool does not declare; an options group; a tool with a Method row that leaves the Method row out.
- **A pure helper** in `apertrust-tools`, given the tool's definition and values, says which rows show and what More (n) counts, following the rules below. The app draws from it, so the count follows the tool's mode and method.
- **Each tool's page,** `docs/tools/<tool>.md`, lists its main controls in a section of its own.

**A workspace's one switch,** Main controls first, `main_controls_first` in its file (built):

- `main_controls_first = true` or `false`; a file that leaves it out reads it as off, so the file's `version` does not change.
- **Built in:** `data/workspaces/essentials.toml` on, `complete.toml` off. Both are fixed: in Customise Workspace the toggle is disabled for a built-in workspace, its tooltip saying why. A person's own workspace has it either way.
- **In Customise Workspace,** a toggle row, Main controls first, under the Workspace choice, its tooltip "Each tool shows its main controls first; More shows the rest." It is set in the window's draft and written at Done, as the window's other rows are.
- **New Workspace…** starts with it off; **Duplicate Workspace…** keeps it; **Export Workspace…** writes it and **Import Workspace…** reads it.

**More and Less** (built):

- **The line.** A tool showing main controls ends in a line, More (n), at its foot, after every row it shows. Pressing it shows the other rows in their places, and the line becomes Less, after the tool's last row, its options groups included.
- **Changed rows.** While More is closed, a hidden row holding an edit value off its default adds a dot and "· N changed" to the line: "More (5) · 2 changed". Whatever changed it counts: a style, a preset, a paste, Auto adjust or a darktable edit.
- **The menu route.** The tool's ⋯ has a checked Show All Controls, the same state as More and Less. It works on a closed tool too. It is an item of the ⋯ with an id of its own that the Tools panel handles, not a registry action.
- **The open state** is kept per tool, app-wide, as a group's open state is ([0029](0029-a-tool-is-darktables-page.md)): a tool opened once stays open in every workspace with Main controls first on. It is never in the edit or the workspace.
- **Tabs.** A hidden tab is drawn only while More is open. Where the tab chosen is hidden, the first tab shown is drawn, and the choice is kept for when More opens.
- **Screen readers.** The line is a button, named "More, 5 hidden, 2 changed" or "Less", with a focus stop after the tool's last row.

**Every control stays reachable:**

- More shows the rest in place, and Show All Controls does the same from ⋯.
- Find Tool… reaching a hidden control opens its tool's More.
- A control's action and its keys ([0098](0098-actions-and-shortcuts-after-darktable.md)) work whether the control is shown or not.
- A reveal (a pick warning, Show Tool) opens More where it has to.
- **Built so far:** Find Tool… matches tools by name, never a control, so it opens no More: a tool it shows keeps its More as it was, for the search alone while it is open. Show Tool shows a tool and no row of it, and no reveal names a hidden row yet; the first that does opens More.

**The rules:**

1. **More (n)** counts the lines More adds: a hidden row is one, and so is a closed group or a hidden tab.
2. **n = 0:** no More line and no Show All Controls; the tool is shown whole.
3. **A tab** shows while it holds a main control; with one tab left, the tab bar goes.
4. **· N changed** counts edit values only, not settings such as Picker target or Show guides.
5. **Never hidden:** warning lines, pick warnings, and readouts after a pick. Where a warning points at a hidden row, it names the route: while the Tone equalizer's Zones is hidden, its graph's warning points to More › Zones.
6. **Rows not built yet,** drawn disabled, are hidden while main controls come first, and not counted. Once built, they go behind More.
7. **A row that chooses which rows show** (a mode) is shown while it is off its default. A tool's Method row is always a main control.
8. **Options groups** are never main controls. A feature group is a main control or not, whole.
9. **A widget** that names controls (colour wheels, a graph) keeps them all, so its Sliders view, under Show as, shows the same controls.
10. **Words:** More (n), Less, Show All Controls, Main controls first. The interface never calls this, its switch or its levels Simple, Basic, Advanced or Expert, and never says "trim".

**Later, not in 0.1:**

- **Choosing which controls are main in the app,** a tool's Customise mode. When it comes, it changes them for the person everywhere, never per workspace.
- **Shift on More,** and the tab bar menu's Show All Controls in Tab.
- **A closed tool's tooltip** naming what it hides.

## Options considered

- **A per-workspace list of main controls,** each workspace's file keeping the rows each tool shows as differences from the tool's. The same tool would look different from one workspace to the next, so what a person learns in one would not hold in another. Every workspace file would grow a table per tool and a rule for rows a later build adds. One switch per workspace over one global list keeps a tool's look the same everywhere, and a person's own choice, once it comes, applies everywhere too.
- **An Advanced toggle,** app-wide or per tool, the rest hidden behind it: a mode the person has to know exists, which names their level, and behind which a changed value is out of sight. [0029](0029-a-tool-is-darktables-page.md) keeps none. Main controls are not one: nothing is out of reach, since More shows the rest in place, says what it hides and what of it is changed, and Find Tool… and the keys reach every control.
- **Main controls first without More,** a workspace locked to the main controls. The day a photo needs a hidden row, the only way forward is a switch somewhere else. A hidden row changed by a style, preset, paste or Auto adjust would change the photo with nothing on screen to say so. Find Tool… and the keys would no longer reach every control.
- **Hidden rows drawn disabled or dimmed** in place of More: the page stays as long, which is what main controls are for.
- **More's open state per workspace or per photo:** a tool opened once would close again on a switch or the next photo; per tool, app-wide, as a group's open state, it stays as the person left it.
- **Choosing main controls in the app for 0.1:** a Customise mode for each tool is a feature of its own; declared lists ship first, and the mode comes later, changing them everywhere.
- **The switch named Simple tools, or the levels Basic and Advanced:** words that judge the person and say nothing of what the switch does. Main controls first says what it shows.

## Consequences

- **[0029](0029-a-tool-is-darktables-page.md)** keeps darktable's page whole: main controls only choose which of its rows show first, in a workspace that asks for it, and hiding a row behind More is the decision of its own that 29 asks for.
- **[0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md):** a workspace holds one more key, `main_controls_first`, and Customise Workspace one more row.
- **[0100](0100-groups-plain-and-collapsible-one-parent.md):** a page's three levels are unchanged; More sits after them, the options groups last before it.
- `apertrust-tools`: `ToolDefinition::main_controls`, its refusals in `check` with one test each, and the helper. A table holds them: every built tool in each of its modes and methods, giving what shows and n. Each tool's list is in its definition and on its page.
- `crates/app`: `Workspace::main_controls_first` in `workspaces.rs`, read, written, duplicated, exported and imported. The same step adds:
  - its toggle row in Customise Workspace
  - the More line, Show All Controls in ⋯ and the open state in the Tools panel, tested through the benches ([0120](0120-tests-drive-the-apps-real-frame.md)), with snapshots of a tool closed, open and with changed hidden rows in the themes and the pseudo-locale
  - their words in British and American English, Ukrainian and Polish
- `data/workspaces/essentials.toml` and `complete.toml` gain the key, with its line in `data/README.md`.
- [gui.md](../gui.md#workspaces) and [tools/README.md](../tools/README.md#the-rules) describe it; the roadmap lists it under 0.1.
