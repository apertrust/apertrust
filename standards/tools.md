# Tools and operations

How a tool is defined, named and bound to its operations. The design is in [docs/tools/README.md](../docs/tools/README.md), with each tool's page and invariants; the `tool-bindings`, `new-plugin` and `ui-conventions` skills walk through the work, and [docs/contributing/new-processing-tool.md](../docs/contributing/new-processing-tool.md) through a whole tool.

## Tools and operations

- **A tool is what a person sees and works with,** everything in the Tools panel, with one header, one page and one ⋯; **an operation is one engine algorithm,** usually a darktable port (decision 4). Operations never appear in the UI.
- **A tool is a processing tool,** which edits the photo through operations (darktable's processing module), **or a utility tool,** "utility" for short, which edits nothing of its own (darktable's utility module), such as Collections, History, Scopes, Export or the Colour picker.
- **"Section"** names only the Tools panel's block, a header with its body (decision 93).
- **In the code** (decision 93), built: `ToolDefinition`, the parent, embedded in `ProcessingDefinition` and `UtilityDefinition`, and the trait `ProcessingTool` in `apertrust-tools`; the trait `UtilityTool` in the app; every tool's header, page and ⋯ drawn from its `ToolDefinition`; and a utility's page of the same rows, never one that edits, its own widgets as `Row::Custom`.
- **A utility's presets,** those of the settings it stores, its custom rows' included, are in the pull-down every tool's presets share: built for processing tools and Export, planned for Import. `apertrust-tools` names Export's `export.*` settings by key, never depending on `apertrust-export`.
- **A tool has one place,** declared with it: the Tools panel or the Import sheet, whose one tool is Import. Export is a utility of the Tools panel, last in the Photos tab, darktable's export module with its sections as groups (decision 90). The Import tool never appears in the Tools panel, nor the Tools panel's tools in the sheet (decision 86).

## Words

- **"Module"** names only darktable's own things (its modules, source, identifiers, module groups and quoted strings, the manifest's `darktable_module`) and the languages' own (Rust's `mod`, Slang's `module`, wgpu's and naga's `ShaderModule` and `Module`). Porting a darktable module yields an operation and a tool. Prose says tool; an identifier is written as it is in the code.
- **An MCP tool** is always written "MCP tool".
- **"Mask"** in the interface names only a layer's mask and the Mask photo mode: a tool's own tonal map is Zones, and a show-mask button is named "Show" and what it shows (decision 134).

## Ids

Ids follow the interface's English words (decision 136).

- A tool's, control's and option's id, and everything built from it (`--set TOOL.CONTROL`, `.apxmp`'s names, `tool-<tool>-…` action ids, Fluent message ids), is its English label in snake_case, British spelling.
- A tool's title is a name, written in title case in English (Colour Calibration, Rotate and Perspective) and in sentence case in Ukrainian and Polish; its id is as before, and everything else the tool shows stays in sentence case, a tool's name inside it written as the title is (decision 162).
- Until the first release a label change renames its id in the same change, with no migration; from it, a rename is a tool version with its migration.
- Operations and their parameters keep darktable's names (`--param OP.PARAM`, `crates/op/<id>`).
- Every tool's ids follow its labels, AgX's under the tool `dynamic_range` and the prefix `agx_` of its method (decision 142).

## Owners and depth

- **Each operation parameter has at most one owning tool;** until a tool owns it, a parameter of an operation an unedited photo runs is set only through `Command::Set` and `--param` (decisions 4 and 28).
- **Depth comes from inside that tool,** its tabs and collapsible groups, never from a second tool; there is no Advanced controls toggle in the first pass (decision 29).
- **Every value darktable can store survives its tool** (decision 51, planned; [docs/tools/README.md](../docs/tools/README.md), rule 15).
  - Each tool declares one mapping table in its own module, each control against its darktable `module.parameter` with its transfer, from which its `bind` and its `unbind` for the import of darktable's edits are derived, only logic beyond the table written by hand.
  - `bind(unbind(p)) == p` for every value a ported module can store, but a value its setup never reads, which renders nothing and is not kept, held by `check::round_trip`; a page of Apertrust's own never loses one.
  - Each operation's crate decodes darktable's blobs at every version (`Operation::darktable_params`).

## The first pass and Apertrust's own tools

- **In the first pass a tool is one darktable module,** its parameters the controls under darktable's labels, but for a parameter with no editing meaning and no darktable widget, fixed at darktable's value and owned with no control (decision 4).
- **Tools of Apertrust's own design** join them, each decided on its own, of two kinds (decision 131):
  - **a darktable tool with a page of Apertrust's own,** its controls, stored values and processing darktable's and compared with darktable: Exposure's page, redesigned, its two camera rows hidden where the photo gives them nothing to do (decision 88; [exposure.md](../docs/tools/exposure.md)); the Tone Equalizer's, the bands and the Zones group (decision 137; [tone-equalizer.md](../docs/tools/tone-equalizer.md)); Colour Balance's, Master, Colour grading and the Tonal ranges group (decision 138; [colour-balance.md](../docs/tools/colour-balance.md)); AgX's, Tones and Colours, built with its read-only strip of the curve and its per-colour tracks painted as darktable paints them (decision 141; [agx.md](../docs/tools/agx.md)), the AgX method's page of Dynamic Range (decision 142); and Sigmoid's, the same two tabs, Tones and Colours, the Sigmoid method's page (decision 146; [sigmoid.md](../docs/tools/sigmoid.md));
  - **a tool over an operation of Apertrust's own,** switched, so an unedited photo never runs it, as Tones, four sliders over `tones` ([tones.md](../docs/tools/tones.md)).
- **White Balance** (over `temperature`) and **Colour Calibration** (with its CAT tab) are both darktable's (decision 27).
- **The tone mappers are one tool, Dynamic Range** (`dynamic_range`), its first row a segmented Method row choosing the edit's method (decisions 33 and 142):
  - Sigmoid and AgX now, simplest first; Filmic and Spektrafilm as they are ported;
  - a new photo starts on the Default tone mapper's (`engine.tone_mapper`, Sigmoid unless set), and AgX is the method of an edit holding none;
  - `method` is a control of the tool alone, driving the chosen method's operation, each method's ids under its prefix, as `agx_white_point`.

## Off and on

- **A tool that is off is a no-op,** whatever values it holds, covered by an invariant test (decision 32).
- **The rocker** at the start of its header, in place of the chevron, built in the app (decision 115), turns it on or off keeping its values, through `Command::Enable { tool, on }`, one history step, toggles of one tool in a row merging. A utility shows its own icon there, no button.
- **A tool is one of darktable's three kinds** (decision 115):
  - **off by default, switched:** a tool darktable leaves off on a new photo, a raw or another image (decision 111), is off until a command writes one of its controls, whatever the value, or its picker is turned on, then on with darktable's defaults for the rest; its reset turns it off and clears its values;
  - **on by default:** White Balance, Highlight Reconstruction, Orientation, Exposure, Colour Calibration and the tone mapper, untouched at its defaults, turned off by `Enable` with its values kept, its operations then skipped as darktable's pipe skips a module off, and back on by its reset;
  - **always on:** Raw Black/White Point, Demosaic, Input and Output Colour Profile, which darktable gives no on/off button (`ProcessingDefinition::always_on`), untouched at its defaults, `Enable` refused, its rocker fixed: it is never turned off.

## Right-click and menus

- **A tool takes no right-click:** its presets come from its header's presets button, its own menu is its header's ⋯, and a control keeps its own gesture (a slider's fine control), as Rotate and Perspective's cursors do on the photo, Freehand rotation's right-drag drawing its line and the structure cursors' right-click resetting their lines, rather than opening the photo's menu (decisions 107 and 124, planned).
- **It adds items to menus and the toolbar only as data:** the photo's and a thumbnail's right-click menus and its ⋯ through `ToolDefinition::menus` (decision 93), actions for the toolbar through `ToolDefinition::toolbar` (decision 92; the Toolbar drawn from it planned). Each is one of its own actions, which the registry holds as `tool-<tool>-<action>`, or for a utility a registry action it names, as History's `reset`, or in a menu a submenu of them.
- **The app builds every menu,** and every item is reachable without a right-click (decision 91, its first slice built; [docs/gui.md](../docs/gui.md), Context menus).

## Actions and shortcuts

- **Every control and row of a tool is an action,** generated from its definition as darktable's bauhaus widgets are, one per control (`tool-<tool>-control-<control>`, acting on the row the current mode shows) and the rest, with darktable's elements and effects; a tool's author writes nothing for shortcuts (decision 98, planned).
- **Built:** its default shortcuts are plain data in `ToolDefinition::shortcuts`, each an `apertrust_tools::ShortcutDef` naming one of its own actions and a key, which the app's registry makes that action's default key, refusing one another action takes (Crop's `flip` on X).
- **`tool-<tool>-enable`** turns on or off a processing tool that is not always on, as its rocker does (decision 115; [docs/gui.md](../docs/gui.md), Actions after darktable).
