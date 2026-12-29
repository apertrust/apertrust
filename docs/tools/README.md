# Tools

## In short

A tool is what a person works with in the Tools panel: one header, one page and one ⋯. An operation is one engine algorithm and never appears in the UI, so a tool is a layer over its operation (decision 4). In the first pass most tools are darktable's own: one tool per darktable module Apertrust includes, under darktable's name and with darktable's controls (decision 2: rewrite first, improve later). Beside them are tools of Apertrust's own design, each decided on its own (decision 131). Once the whole project is migrated, Apertrust evolves on its own. See [Where the tools come from](#where-the-tools-come-from).

### Two kinds of tool

| Kind | Is | darktable's |
| --- | --- | --- |
| **Processing tool** | Edits the photo through the operations it binds; its controls are what the edit stores | processing module (iop) |
| **Utility tool** | Edits nothing of its own, with no controls and no operation; it holds settings, view state or the photo's metadata | utility module (lib) |

A processing tool is a `ProcessingDefinition` with the trait `ProcessingTool`, drawn by the app's renderer with no code of its own. A utility is a `UtilityDefinition` with the trait `UtilityTool`. Both embed the `ToolDefinition` every tool shares, from which the app draws the header and ⋯ ([Processing tools and utilities](#processing-tools-and-utilities)).

### Rules every tool keeps

The numbered rules are in [The rules](#the-rules), and `standards/tools.md` holds the short form. The ones a change meets first:

- **A tool that is off is a no-op,** whatever values it holds, held by an invariant test (rule 4, decision 32). A tool is always on, on by default, or off by default and switched: off until a command writes one of its controls ([Switched tools](#switched-tools)).
- **Each operation parameter has at most one owning tool.** Depth comes from inside that tool, its tabs and groups, never from a second tool (decisions 4, 28 and 29; [Owners by operation](#owners-by-operation)).
- **Ids are English labels in snake_case, British spelling,** for a tool, a control and an option, and everything built from them. Until the first release a relabel renames the id in the same change, with no migration. Operations and their parameters keep darktable's names (rule 1, decision 136).
- **A tool's title is a name in title case in English** (Colour Calibration, Tone Equalizer, Rotate and Perspective, by the menu items' rule), and its id is unchanged. A tool's name written inside a row, a tooltip or a warning is in title case too; the rest of rows, groups, tabs, buttons and tooltips stays in sentence case, and Ukrainian and Polish keep sentence case (decision 162).
- **A tool takes no right-click.** Its presets are the header's presets button and its menu the header's ⋯. It adds items to menus and the toolbar only as data, and every item is reachable without a right-click (rule 14, decisions 91 to 93).
- **Controls are darktable's, every one it shows,** in its order, under its labels and ranges, and no control sets several parameters (rule 3, decision 29). A control not ported is drawn disabled.
- **The page is darktable's,** with sections as plain groups, collapsible groups and options groups (rule 5). A tool of Apertrust's own says on its page what it has instead.
- **Every value darktable can store survives its tool:** `bind(unbind(p)) == p`, held by `check::round_trip` (rule 15, decision 51, planned).
- **Main controls come first** where the workspace says so, the rest behind More (n) (rule 16, decision 152).
- **Words:** say "tool", never "module", for what a person works with; "mask" only for a layer's mask; an MCP tool is always "MCP tool" (rule 27 of `AGENTS.md`). A tooltip says what the control does to the photo in a photographer's words, close to darktable's meaning, and never names darktable, nor gives darktable's word beside a label Apertrust renamed (decision 172).

### The tools

The Complete workspace's tabs group the tools by editing stage. A built tool has a page here, and a planned tool's operation may have a port spec in [ports/](../ports/). [The tools by tab](#the-tools-by-tab) has every tool's operation, slot, layers and status.

| Tab | Built | Planned |
| --- | --- | --- |
| Adjust | [White Balance](white-balance.md), [Colour Calibration](colour-calibration.md), [Exposure](exposure.md), Dynamic Range ([AgX](agx.md) and [Sigmoid](sigmoid.md)), [Tones](tones.md) (Essentials' alone, hidden in Complete), [Tone Equalizer](tone-equalizer.md), [Haze Removal](haze-removal.md), [Levels](levels.md), [Curves](curves.md), [Colour Balance](colour-balance.md), [Colour Equalizer](colour-equalizer.md), [Primaries](primaries.md) | Local contrast; Filmic and Spektrafilm as methods of Dynamic Range |
| Detail | none | Denoise (profiled), Sharpen, Diffuse or sharpen, Retouch |
| Geometry | [Lens Correction](lens-correction.md) (the embedded method), [Rotate and Perspective](rotate-and-perspective.md), [Crop](crop.md), [Orientation](orientation.md) | Chromatic aberrations; the rest of Lens Correction ([its row](#geometry)) |
| Effects | [Vignetting](vignetting.md), [Grain](grain.md), [Soften](soften.md) | Bloom |
| Raw | [Raw Black/White Point](raw-black-white-point.md), [Highlight Reconstruction](highlight-reconstruction.md), [Demosaic](demosaic.md), [Input Colour Profile](input-colour-profile.md), [Output Colour Profile](output-colour-profile.md) | none |
| Photos and History | Collections, Styles, Export, History | Filters, Keywords and Metadata (Phase 3); Snapshots |
| Pinned over the editing tabs | Scopes | Layers (Phase 4) |

The Essentials workspace shows a smaller set of the same tools ([The Essentials workspace](#the-essentials-workspace)). Each workspace's tabs and tools are kept in its own file in `data/workspaces/`.

### How a tool is defined and bound

- **The definition** lists the tool's tabs, groups, rows and controls. Rows include sliders, choices, toggles, lines with end items such as pickers and actions, and custom rows, all drawn by one page drawer.
- **The binding** turns the controls' values into the operation's parameters through pure functions. Each tool declares one mapping table (`ProcessingDefinition::mapping`). Its `bind` and `unbind` are derived from it, and only logic beyond it is written by hand: follow writes (`ProcessingTool::follow`), ranges that move with other controls (`ProcessingTool::range`), options listed per photo (`ProcessingTool::options`), pickers and actions.
- **The edit stores** each tool's values with its version. Operation parameters are derived from them, and old edits keep their look through versioned migrations ([Fixed parameters](#fixed-parameters)).
- **The tool's page** lists its controls, defaults and invariants. Each page holds an invariants table, one row per test, and a slider table audited against darktable ([Invariants](#invariants), [Sliders against darktable](#sliders-against-darktable)).
- **A whole new tool,** with its operation, is walked through in [new-processing-tool.md](../contributing/new-processing-tool.md), and the `tool-bindings` skill covers the bindings.

### Where the code lives

- `crates/tools` (`apertrust-tools`) holds the definitions, with no egui, wgpu, engine or operation crate. A processing tool is `src/processing/<id>.rs`, named after its English name in snake case, and the built tools are listed in `TOOLS` in `src/lib.rs`. A utility is in `src/utility/`, listed in `utility::UTILITIES`.
- `crates/tools/src/check.rs` holds the checks every definition passes, and `src/main_controls.rs` what More (n) shows.
- `crates/tools/tests/<id>.rs` holds each tool's invariant tests.
- The app draws the Tools panel in `crates/app/src/tool_panel.rs` and `crates/app/src/tool_panel/`, and More in `crates/app/src/more.rs`. The trait `UtilityTool` is in the app.
- `data/workspaces/complete.toml` and `essentials.toml` list each workspace's tabs and tools.
- A tool's page is `docs/tools/<name>.md`; [darktable-mapping.md](darktable-mapping.md) is generated from the bindings by a test.

### Built and planned

- **Built:** the tools in the table above, the utilities Scopes, History, Collections and Export, and Styles. Every processing tool is drawn from its definition. Switched tools, the on and off rocker, presets from the one pull-down, follow writes, pickers, auto adjust for four tools and main controls first are built.
- **Planned:**
  - the import of darktable's edits and the mapping tables of every tool (decision 51, step 51.5);
  - the Detail tab's tools, and Filmic and Spektrafilm as Dynamic Range's methods;
  - the Toolbar drawn from a workspace's list, and floating tools (Phase 3);
  - layers on every tool (Phase 4), and Tones' auto adjust (decision 147).

  The roadmap holds the order ([roadmap.md](../roadmap.md)).

### Checking a change

- Each tool has CPU tests in `crates/tools/tests/<id>.rs`: ownership, rows and messages, the empty binding, range sweeps and transfer functions. Run them with `cargo test -p apertrust-tools`.
- A tool that is off renders byte-identical to no edit; `check::switched_defaults` holds a switched tool's defaults to its operations'. A tool on by default is also held by the golden harness: `cargo run --release -p apertrust-golden -- pipeline --off TOOL`.
- A change to a mapping shows in the diff of `darktable-mapping.md`: `APERTRUST_BLESS=1 cargo test -p apertrust-tools --test darktable_mapping` rewrites it, and the review reads the diff.
- App behaviour is tested through the benches (`App::with`), never by driving the real GUI.
- The row ids and the test images each invariant names are in [Row ids](#row-ids) and [Test images](#test-images).

## Details

### Where the tools come from

The tools users edit with. In the first pass most are darktable's own: one tool per darktable module Apertrust includes, under darktable's name and with darktable's controls (decision 2: rewrite first, improve later).

Beside them are tools of Apertrust's own design, each decided on its own, of two kinds (decision 131):

- **A darktable tool with a page of Apertrust's own:**
  - Exposure, its page redesigned over darktable's controls (decision 88);
  - the Tone Equalizer, its one page with the options group Zones (decision 137);
  - Colour Balance, its two tabs Master and Colour grading with the options group Tonal ranges under both (decision 138);
  - AgX, its two tabs Tones and Colours (decision 141), the AgX method's page of Dynamic Range (decision 142);
  - Sigmoid, the Sigmoid method's, one page with two closed groups (decision 146);
  - Curves, its five curves on five tabs applied at once (decisions 135 and 140);
  - Vignetting, darktable's page with its first two rows named Size and Feather (decision 163).
- **A tool over an operation of Apertrust's own:** Tones, four sliders.

Once the whole project is migrated (decision 2), Apertrust evolves on its own.

- A built tool's controls, defaults and invariants are on its page here.
- What each operation ports, and how, is in its spec in [ports/](../ports/).
- How each tool's controls map to darktable's module parameters, for the import of darktable's edits, is in [darktable-mapping.md](darktable-mapping.md), generated from the bindings by a test.
- A darktable tool still to build takes its controls from darktable's source at the reference release: the params struct's `$DESCRIPTION`s, `gui_init`, `gui_changed` and `gui_update` for when a row shows, and `init_presets` for its presets.

### Processing tools and utilities

Every tool in the Tools panel has one header, one page and one ⋯, and is one of two kinds (decisions 4 and 93):

| Kind | Is | darktable's | Examples |
| --- | --- | --- | --- |
| **Processing tool** | Edits the photo through the operations it binds; its controls are what the edit stores | processing module (iop) | Exposure, AgX, Colour Calibration |
| **Utility tool**, "utility" for short | Edits nothing of its own, with no controls and no operation; it holds settings, view state or the photo's metadata | utility module (lib) | Collections, Export, Scopes, History |

- **Built:**
  - A processing tool is a `ProcessingDefinition` with the trait `ProcessingTool` in `apertrust-tools`, drawn by the app's renderer with no code of its own.
  - A utility is a `UtilityDefinition` in `utility::UTILITIES`: Scopes, History, Collections and Export. It has the trait `UtilityTool` in the app.
  - A utility's page is made of the same rows, never one that edits (`UtilityDefinition::check`). Its own widgets are custom rows its module draws. One page drawer draws every tool's page.
  - Scopes has one custom row, its graph with its buttons. History has one, its steps. Collections has two, its recents line and its Folders. Export's setting rows name the `export.*` keys with their own words, in groups, beside its custom rows (step 93.6).
  - Both kinds embed the `ToolDefinition` every tool shares, from which the app draws every tool's header and ⋯ alike:
    - ↺ as its `reset` says;
    - presets where `presets` holds, a utility's drawn disabled until its presets are built;
    - ⋯: the app's items, Reset first and on a processing tool Copy Settings and Paste Settings, drawn disabled until built, then its declared items, then the layout's (decisions 91 and 93).
- **A tool's default state comes from its declaration,** `ToolDefinition::open_at_first` (decision 93): every processing tool starts closed; Collections, Scopes and History start open, and Export closed, Export… and Ctrl+E opening it. Once the person opens or closes a tool, that state, kept in settings, wins.
- **Presets** (decision 93; [gui.md](../gui.md#one-tool-model)): every tool's from the one pull-down processing tools and utilities share, each preset an `.appreset` file (decision 106): built for processing tools and Export, planned for Import.
- "Section" names only the Tools panel's block a tool is shown in, a header with its body.

### The tools by tab

Every ported operation keeps darktable's place, darktable's v5.0 order throughout (decision 22; `src/common/iop_order.c`; [engine.md](../engine.md), Order). The tone equalizer is at camera RGB 24.0, and rgb curve and rgb levels at 42 and 43, before the tone mapper. Curves runs rgb curve as up to three instances at its place, in a fixed order (decision 140).

Curves and Levels are the one choice of place (decision 151). Each has a Works on row, first in its Options group. Captured light, the default, puts it at darktable's place. Final tones puts it right after Dynamic Range, at their second slots, 46.2 and 46.3.

An operation of Apertrust's own takes a number between darktable's around its place: `tones` at working 44.5, after RGB levels and before the tone mappers (decision 131).

The Complete workspace's tabs are Photos, Adjust, Detail, Geometry, Effects, Raw and History (decision 38). They group the tools by editing stage, so that a normal edit stays in one tab, between Apertrust's own Photos and History, with no quick access panel or active-modules tab.

- Each tab lists its tools top to bottom in editing order, the order a person reaches for them. Raw, the raw stage's tools and the colour profiles, lists them in processing order.
- The lists are display order only: the processing order stays the pipeline's whatever a tab lists.
- These lists are the Complete workspace's defaults. `data/workspaces/complete.toml` holds them for the built tools.
- A test holds them to decision 38's lists. It also holds each tool the Complete workspace places in a tab to exactly one of them, a tool hidden by default in Edit, as the Colour picker will be, excepted.
- A tab with no tool built yet, Detail for now, is drawn disabled, saying it is to come.

Each workspace's tabs, each tab's tools and the tools it hides are kept in the workspace's own file.

- A person is to reorder, pin, move, hide and float sections on screen, never the processing order. The ways are a tool's ⋯ (Pin Tool, Move Tool to Tab ▸, Remove Tool, and Show Tool in Tab ▸ for a hidden tool), a drag of its header, keys and screen readers' actions.
- A tool in no tab of a workspace is hidden. It is still reached from the Hidden tab and by Find Tool…, which matches a tool's name and darktable's (decisions 83 and 96).
- Built: Phase 2's steps 1 to 4 and 6. Planned: steps 5 and 7, floating in Phase 3.

A new tool goes into its default tab where the workspace has one, else it is hidden. How the bar looks and behaves is [gui.md](../gui.md)'s (The Tools panel).

No built-in workspace keeps darktable's scene-referred groups; a person who wants them writes them as a workspace of their own (decisions 38 and 96). Essentials, a built-in workspace of a few tools, is [below](#the-essentials-workspace).

The tables below are in the Complete workspace's order:

- **Built** means the tool is in `apertrust-tools`'s `TOOLS` and in the app; the details are on its page.
- **Switched** means a tool darktable leaves off on a new photo, or a tool over an operation of Apertrust's own ([rule 4](#the-rules)); every other tool is on by default or always on, as rule 4 lists them.
- A **slot** is darktable's, the stage, then the order number, or for an operation of Apertrust's own the number its decision gives it between darktable's.

#### Adjust

Light and colour together, since a scene-referred edit interleaves them. Dynamic Range holds the tone mappers as its methods, Sigmoid and AgX now, Filmic and Spektrafilm as they are ported, its Method row choosing the edit's ([Tone mappers](#tone-mappers)). darktable's color harmonizer is not in the first pass. The Complete workspace opens on this tab.

| Tool | darktable module | Operation, slot | Layers | Status | Docs |
| --- | --- | --- | --- | --- | --- |
| White Balance | white balance | `temperature`, raw 3 | Background only | Built, its picker from Light's ◎ and Pick an area… (decision 79), Tint shown as −100·ln(tint), painted tracks, As shot in the tooltips and the Temperature Scale in ⋯, a preference; the camera's presets under Light, with no Finetune, and Light's first view (decision 27); the move of its processing from darktable's master, then the rest of the page over darktable 5.8, designed (decision 27), to build; auto adjust, built as a compute over an estimator of Apertrust's own, the light along the daylight locus under which the most of the photo is grey (decision 156), handing the light back first (decision 143) | [page](white-balance.md), [port](../ports/temperature.md) |
| Colour Calibration | color calibration | `channelmixerrgb`, working 28.5 | Background only, until layers | Built, two tabs, Adaptation with follow writes and its picker and Mixer with six groups; runs on every colour raw (decision 27); auto adjust, the compute it shares with White Balance (decisions 143 and 156) | [page](colour-calibration.md), [port](../ports/channelmixerrgb.md) |
| Exposure | exposure | `exposure`, camera RGB 21 | Yes | Built, every control ported, automatic mode with its computed EC readout (decision 87); Contrast and Pivot left for Colour Balance; auto adjust, its picker over its default area (decision 143) | [page](exposure.md), [port](../ports/exposure.md) |
| Dynamic Range | AgX, sigmoid, filmic rgb, its methods | `agx`, working 45.5; with their methods `sigmoid`, 45.3, and `filmicrgb`, 46.0, the chosen method's alone | Background; on layers when they come, as a replacement | Built with its Method row, Sigmoid and AgX, switching between them, and the `agx_` and `sigmoid_` ids (decision 142), its auto adjust Fit to photo's picker over its default area, for the AgX method (decision 143); Sigmoid's page (decision 146), AgX's two tabs, Tones and Colours, the tab selected staying across a switch, with the read-only strip of its curve over the photo's light on Tones, and darktable's presets of both under their method's heading; Filmic planned (Phase 3); their operations ported, sigmoid every mode and filmic rgb v3 to v7. AgX, the method of an edit holding none, with its five pickers, its actions and the curve's warnings; its page Tones and Colours (decision 141), with the read-only strip of its curve, Fit to photo and Contrast first on Tones, Match Exposure in ⋯, Colour style and the per-colour tracks painted as darktable paints them | pages: [agx](agx.md), [sigmoid](sigmoid.md), ports: [agx](../ports/agx.md), [sigmoid](../ports/sigmoid.md), [filmicrgb](../ports/filmicrgb.md) |
| Tones | none: Apertrust's own (decision 131) | `tones`, working 44.5 | With layers (Phase 4) | Built, switched: Highlights, Shadows, Whites and Blacks; its auto adjust, all four from its guide's histogram, planned (decision 147) | [page](tones.md) |
| Tone Equalizer | tone equalizer | `toneequal`, camera RGB 24.0 | Yes | Built, switched (decision 32), its page the bands and the Zones options group (decision 137), Show zones its view; Adjust on the photo, its scroll and the pointer's zone (decision 139); the guided filters to come | [page](tone-equalizer.md), [port](../ports/toneequal.md) |
| Local contrast | local contrast | `bilat`, display 54 | Yes | Operation ported, both modes; tool planned (Phase 3), switched | [port](../ports/bilat.md) |
| Haze Removal | haze removal | `hazeremoval`, camera RGB 14 | Yes | Built, switched at darktable's 0.2 (decision 32) | [page](haze-removal.md), [port](../ports/hazeremoval.md) |
| Levels | rgb levels | `rgblevels`, working 43, up to two instances (decision 150), or 46.3 on Final tones (decision 151) | Yes | Built, switched: four tabs, Luma, Red, Green and Blue, applied at once, grey held between black and white, each tab's graph with its three handles and its histogram, its Black, Grey and White pickers and Fit to photo, Works on | [page](levels.md), [port](../ports/rgblevels.md) |
| Curves | rgb curve | `rgbcurve`, working 42, up to three instances (decision 140), or 46.2 on Final tones (decision 151) | Yes | Built, switched: five tabs, Luma, RGB, Red, Green and Blue, applied at once, movable ends, Point and Area pickers, Works on | [page](curves.md), [port](../ports/rgbcurve.md) |
| Colour Balance | color balance rgb | `colorbalancergb`, working 41.5 | Yes | Built, switched (decision 32), with its six pickers; its page Master and Colour grading with the Tonal ranges options group under both (decision 138), Colour grading's colour wheels or its sliders by the Show as switch, opening in Wheels, its tracks painted as darktable paints them, Fit white point, a one-shot picker, a wand on Tonal ranges' header, the tonal ranges' graph and the Show eyes | [page](colour-balance.md), [port](../ports/colorbalancergb.md) |
| Colour Equalizer | color equalizer | `colorequal`, working 41.2 | Yes | Built, switched (decision 32), darktable's page in its default layout, the graph first, or each tab's nodes as sliders by Show as, in photographers' words (decision 134), darktable's presets; the mask displays and the pickers' quads to come | [page](colour-equalizer.md), [port](../ports/colorequal.md) |
| Primaries | rgb primaries | `primaries`, working 28.9 | Yes | Built, switched (decision 32), its tracks painted | [page](primaries.md), [port](../ports/primaries.md) |

- **Tones** is the simple tool for the four tones a person moves first, the Tone Equalizer the depth one level down (decision 131). Neither drives the other's parameters.
- **Colour Calibration's** Black & white group, on its Mixer tab, is darktable's grey tab, black and white: any grey weight off 0 makes the photo grey.
- **Local contrast,** once on, starts at darktable's local laplacian filter, detail 125 %, highlights and shadows 50 % and midtone range 0.5.
- **Curves** is darktable's rgb curve with a page of Apertrust's own (decision 131).
  - Each tab is one of darktable's setups. Luma's, RGB's and Red, Green and Blue's instances run in that order.
  - Each runs only while one of its values is off darktable's defaults, but Luma's runs while the tool is on (decision 140).
  - Each curve's ends start at (0, 0) and (1, 1) and move like the rest (decision 31). Its graph is darktable's (decision 22).
- **The colour equalizer** has no untouched value at darktable's defaults, so it is switched (decision 32).

#### Detail

What works at the scale of pixels: noise, sharpness and spots. darktable's raw chromatic aberrations (`cacorrect`) is left out, since every change would rerun demosaic; its hot pixels, liquify, raster mask and astrophoto denoise are not in the first pass.

| Tool | darktable module | Operation, slot | Layers | Status | Docs |
| --- | --- | --- | --- | --- | --- |
| Denoise (profiled) | denoise (profiled) | `denoiseprofile`, camera RGB 9 | Yes | Planned (Phase 2), switched | [port](../ports/denoiseprofile.md) |
| Sharpen | sharpen | `sharpen`, working 35 | Yes | Planned (Phase 3), switched | none |
| Diffuse or sharpen | diffuse or sharpen | `diffuse`, working, between 28.5 and 29 | Yes | Planned (Phase 3) | none |
| Retouch | retouch | `retouch`, camera RGB 20 | Retouch layers themselves | Planned (Phase 4) as retouch layers, heal and clone, ported from darktable's master (decision 74) | [layers](../layers.md#retouch-layers) |

- **Sharpen,** once on, starts at darktable's radius 2, amount 0.5 and threshold 0.5.
- **Diffuse or sharpen** is one tool, darktable's. It has darktable's presets (lens deblur, local contrast, dehaze, bloom and others), but not its two "sharpen demosaicing" ones (no AA filter and AA filter). In darktable's manual those are used on an instance moved before input colour, but tools keep their place in the pipeline, layers included (decision 34). Demosaic's capture sharpening does that job at that place, as darktable has it.
- **darktable's retouch** is not a tool of the first pass: it is ported as retouch layers, heal and clone, with layers in Phase 4 ([layers.md](../layers.md#retouch-layers), decisions 34 and 74).

#### Geometry

What changes the frame and corrects the lens: where the pixels land.

| Tool | darktable module | Operation, slot | Layers | Status | Docs |
| --- | --- | --- | --- | --- | --- |
| Lens Correction | lens correction | `lens`, camera RGB 13 | Background only | Built in part, switched, not safe to copy and not in styles: Correction method, Corrections and the embedded method's Fine-tuning group (Distortion, Vignetting, TCA red, TCA blue, Image scale), listing Embedded metadata only on a raw that carries corrections, Only manual vignette, which hides Corrections and Fine-tuning, and Lensfun database drawn disabled; the fine-tunes shown and enabled by the kind of corrections the raw records; and the Manual vignette correction group under every method, with Strength, Radius and Steepness; and the Lensfun method's binding with its Target geometry, Scale with its automatic scale, Mode, TCA override, TCA red and TCA blue rows, and its Camera model and Lens model rows, each a lens list row with its searchable list and its Focal length, Aperture and Distance line of typed fields (the crop factor bound but without a row, the method gated: Lensfun database stays drawn disabled and binds nothing), and the Lensfun method's six warning lines, five under Lens model and the shading warning under Corrections, which the tools' check holds to the operation's notes (decision 171). Planned (Phase 3), each its own pull requests: Image scale's automatic scale, the Corrections done readout and Show vignette correction at Strength's end; lifting the gate (the database shipped as files beside the program, lensfun's library a crate of its own, decision 165). Its operation's setup for Fujifilm, Sony, DNG, Olympus and Panasonic, the manual vignette and only manual vignette, and its kernel built, in two passes, and registered, its golden cases built on tests 0145 and 0146, two Sony corpus raws, a DNG corpus raw, an OM System corpus raw and two Panasonic corpus raws and passing ([port](../ports/lens.md#golden-results)); ported from darktable 5.8.0, ahead of the reference release (decisions 25, 166 and 167) | [page](lens-correction.md), [port](../ports/lens.md), [Lensfun](../ports/lens-lensfun.md) |
| Rotate and Perspective | rotate and perspective | `ashift`, camera RGB 15 | Background only | Built, switched: its page, its sliders and choices, the automatic crop's follow writes, the session's uncropped view, Freehand rotation turned on and off by its button and its cursor, and its gestures and crop area, sent and drawn by the app; its Straighten cursor, the automatic straightening, and its structure cursors and Auto the 0.2 follow-up, drawn disabled | [page](rotate-and-perspective.md), [port](../ports/ashift.md) |
| Crop | crop | `crop`, camera RGB 24.5 | Background only | Built, switched: its page, the Aspect list with typed ratios and the frame's way up, Size typed, Show guides kept, the Margins group, the last aspect kept across photos, and its frame on the photo, the Crop cursor and photo mode | [page](crop.md), [port](../ports/crop.md) |
| Orientation | orientation | `flip`, camera RGB 16 | Background only | Built, darktable's page without its guides widget; runs on every photo at auto, the photo's own orientation; presets left out | [page](orientation.md), [port](../ports/flip.md) |
| Chromatic aberrations | chromatic aberrations | `cacorrectrgb`, camera RGB 13.5 | Background only | Planned (Phase 3) | none |

- **Crop** has no angle of its own, as darktable's crop has none: its straighten line writes Rotate and Perspective's rotation.
- **Chromatic aberrations** keeps darktable's advanced parameters on its main page, in a plain group (decisions 29 and 100).

#### Effects

The finishing looks. darktable's contrast equalizer, framing, enlarge canvas, graduated density, composite, watermark, censorize and blurs are not in the first pass.

| Tool | darktable module | Operation, slot | Layers | Status | Docs |
| --- | --- | --- | --- | --- | --- |
| Vignetting | vignetting | `vignette`, display 68 | Yes | Built, switched at darktable's −0.5 (decision 32), without dithering | [page](vignetting.md), [port](../ports/vignette.md) |
| Grain | grain | `grain`, display 65 | Background only | Built, switched at darktable's 25 % (decision 32) | [page](grain.md), [port](../ports/grain.md) |
| Soften | soften | `soften`, display 66 | Yes | Built, switched at darktable's 50 % (decision 32) | [page](soften.md), [port](../ports/soften.md) |
| Bloom | bloom | `bloom`, display 61 | Yes | Operation ported; tool planned (Phase 3), switched | [port](../ports/bloom.md) |

- **Bloom** blooms every pixel above about L 89.4 even at strength 0, so it has no untouched value; once on it starts at darktable's 20 %, 90 % and 25 %.

#### Raw

The raw stage's tools and the colour profiles, set up rather than edited and rarely touched, in a tab of their own, out of the way, in processing order.

| Tool | darktable module | Operation, slot | Layers | Status | Docs |
| --- | --- | --- | --- | --- | --- |
| Raw Black/White Point | raw black/white point | `rawprepare`, raw 1 | Background only | Built; its levels start at the raw's own, flat field correction not ported | [page](raw-black-white-point.md), [port](../ports/rawprepare.md) |
| Highlight Reconstruction | highlight reconstruction | `highlights`, raw 4 | Background only | Built; inpaint opposed ported, the threshold starting at the photo's own | [page](highlight-reconstruction.md), [port](../ports/highlights.md) |
| Demosaic | demosaic | `demosaic`, raw 8 | Background only | Built; RCD and Markesteijn 1-pass ported, the method listing the sensor's methods | [page](demosaic.md), [port](../ports/demosaic.md) |
| Input Colour Profile | input color profile | `colorin`, camera RGB 28 | Background only | Built; the photo's own matrix and the linear Rec709 and Rec2020 inputs ported, the working profile linear Rec2020, gamut clipping to all four profiles | [page](input-colour-profile.md), [port](../ports/colorin.md) |
| Output Colour Profile | output color profile | `colorout`, display 70 | Background only | Built; an edit chooses sRGB only until the display converts from the edit's profile (decision 26) | [page](output-colour-profile.md), [port](../ports/colorout.md) |

- **Demosaic** keeps capture sharpening, in the raw stage, as darktable has it.
- **Input Colour Profile** owns every colorin parameter, the camera profile included.

#### The Essentials workspace

A built-in workspace beside Complete (decision 96), `data/workspaces/essentials.toml`, id `essentials`, chosen from View › Workspace, for photographers coming from commercial raw editors, with every tool a proper edit needs in a more familiar layout. It has Complete's tabs but Raw, shows some of Complete's tools, and Tones, which Complete hides, in Complete's order, and opens on Adjust.

| Tab | Tools, top to bottom |
| --- | --- |
| Photos | Collections, pinned; Metadata, Styles, Export |
| Adjust | Scopes, pinned; White Balance, Exposure, Dynamic Range, Tones, Haze Removal, Levels, Curves, Colour Balance, Colour Equalizer |
| Detail | Scopes, pinned; drawn disabled until its first tool |
| Geometry | Scopes, pinned; Lens Correction, Rotate and Perspective, Crop, Orientation |
| Effects | Scopes, pinned; Vignetting, Grain |
| History | History |

Complete shows the tools Essentials leaves out, Colour Calibration, the Tone Equalizer, Primaries, Soften and the Raw tab's, and hides Tones, the one tool Essentials shows that it does not (decision 131).

Essentials shows each tool's main controls first, the rest behind More (n), and Complete every control: Main controls first is on in Essentials and off in Complete, fixed for both (rule 16; decision 152).

Every other tool is in no tab, so hidden: a workspace decides only what is shown, and a hidden tool is still processed. A tool's ⋯ › Remove Tool hides it the same way (built with step 4), its edit staying, and Show Tool in Tab ▸ brings it back; Remove Tool is disabled for Export, which every workspace keeps, and, once floating panels come (Phase 3), for a floating tool until it docks (decision 96).

#### Photos, History and shared sections

- **Photos,** Apertrust's own tab, first (decisions 37, 38, 73 and 90): Collections, pinned, with Folders in folder mode (Phase 2) and Albums and Smart albums (Phase 5); Filters, Keywords and Metadata (Phase 3); Styles (built); then Export, last (built for the selection, else the active photo, its groups and Summary included; its presets Phase 3).
- **Styles** are darktable's styles, bundles of module values with no parameters of their own: the styles applied to the photo, then the person's styles as a tree ([gui.md](../gui.md#the-styles-tool)). Applying one is one change, or a layer with opacity (Phase 4). It is in the Photos tab because darktable's styles module is a lighttable module.
- **Export** is a utility, darktable's export module row for row ([gui.md](../gui.md#the-export-tool), decision 90): built for the selection, else the active photo, it edits nothing, its values the `export.*` settings, never the edit. Its groups, built: Storage options and Format options always open, as darktable's section labels, Global options collapsible and open at first, Metadata and Multi-preset export collapsible and closed. Its header has ↺, presets and ⋯, and no preset row: the preset in use, or Custom, is the Summary's Preset row, the Summary being a group after Multi-preset export, open at first. It stays in every workspace, so Export… and Ctrl+E always reveal it. Import is no tool: it is the Import sheet's ([gui.md](../gui.md#the-import-sheet), decision 86).
- **History,** Apertrust's own tab, last (decision 38): Snapshots, planned, then the edit's history ([history.md](../history.md#the-history-tab)), with no Scopes. The Colour picker, darktable's color picker utility, is hidden by default, in no tab of Edit, so in the Hidden tab and found by Find Tool… (decision 96), its tab to be decided ([pickers.md](../pickers.md#the-colour-picker), decision 79, planned).
- **Scopes** (decision 19): pinned over the tools of every editing tab, in neither the Photos tab nor History, as darktable's histogram sits over its groups. Its drags send Exposure's commands, so nothing is owned twice.
- **Layers** (Phase 4): Apertrust's own model, pinned in the editing tabs. A layer's mask, opacity and blend mode become the blend settings of each instance it adds; it owns no operation parameter.
- **AI denoise and AI erase** are Apertrust's own models (Phase 6), not darktable's; their tab is decided with their design.

### The rules

Port specs, tool pages and code cite these by number.

1. **One darktable module, one tool.** Each darktable module Apertrust includes is one tool, under darktable's name in British spelling. "RGB" is left out where it only tells darktable's module from an older one Apertrust does not include. Colour Balance RGB is named Colour Balance. Filmic RGB is Filmic, a method of Dynamic Range, planned. RGB primaries is Primaries. RGB curve is Curves, its five curves applied at once. RGB levels is Levels, its four tabs applied at once (decisions 135 and 150). Its id, and each control's and option's, is its English label in snake_case, British spelling, renamed with its label until the first release and permanent from it. The operation and its parameters keep darktable's names (decision 136). Every tool's ids follow its labels. Operations never appear in the UI: a tool is a layer over its operation (decisions 4 and 28). The tone mappers are the exception to one module, one tool: darktable's AgX, sigmoid and filmic rgb are one tool, Dynamic Range, each a method of it (decision 142; [Tone mappers](#tone-mappers)).
   - **A tool over an operation of Apertrust's own** (decision 131) has its own name, id, page and controls, decided on its own with its page here: Tones, id `tones`, over its operation `tones`. It is switched (rule 4), so an unedited photo never runs it. The rules below hold for it as for any tool, but where a rule says darktable's, its own page says what it has instead. A darktable tool with a page of Apertrust's own, as Exposure and the Tone Equalizer, keeps darktable's name, controls and processing (rule 5), its ids its own labels' (decision 136).
2. **Both white balances, with darktable's processing** (decision 27). White Balance is darktable's white balance over the raw-stage `temperature`, so a drag reruns demosaic (decision 12). Colour Calibration is darktable's color calibration over two tabs, Adaptation and Mixer. Their page is Apertrust's own: White Balance is where you set the light, and Colour Calibration follows it unless a light is chosen there, with the move of their processing from darktable's master, ahead of 5.8.0's tag (planned).
3. **Controls are darktable's, every one it shows** (decision 29).
   - In darktable's order, under its labels and ranges, ported or not, but for the words decision 134 changes: "mask", and the colour equalizer's labels in photographers' words; a control not ported is drawn disabled.
   - A fixed change of unit is allowed: a percentage for a factor, degrees for radians (decision 30).
   - Sliders are darktable's, soft ranges included (decision 30), and a range darktable moves with other controls moves with them (`ProcessingTool::range`, decision 30).
   - No control sets several parameters.
   - A control may be the tool's alone, stored with its values and binding no parameter, as Rotate and Perspective's Automatic cropping and its structure cursors' lines (decision 126).
4. **A tool that is off is untouched** (decision 32): it adds nothing of its own, whatever values it holds. Each tool is one of darktable's three kinds ([below](#switched-tools); decision 115):
   - **Always on:** Raw Black/White Point, Demosaic, Input Colour Profile and Output Colour Profile, which darktable gives no on/off button (`ProcessingDefinition::always_on`, darktable's `hide_enable_button`). It starts at the photo as first shown, the operation's defaults for it, is untouched there, and is never off.
   - **On by default:** White Balance, Highlight Reconstruction, Orientation, Exposure, Colour Calibration and the tone mapper, which darktable has on by default or its workflow turns on, with an on/off button. It starts at the photo as first shown and is untouched there; `Enable` turns it off keeping its values, its operations then skipped as darktable's pipe skips a module off, and its reset turns it back on at its defaults, as darktable's does. White Balance off is a plain skip too, coefficients 1 and no late correction, as darktable's master's disabled `temperature` is (decision 27). Planned: a tool on by default may be off by default on a photo, as its `ProcessingTool::off_by_default(image)` says, with no history step; it then behaves as one turned off, only the person turning it on, and its reset leaves it off. Highlight Reconstruction is off by default on a raw with no clipped photosite while Raw Black/White Point is untouched (decision 174).
   - **Off by default:** a tool darktable leaves off on a new photo, Curves among them, and a tool over an operation of Apertrust's own, as Tones (decision 131), is **switched**.
     - It is off until a command writes one of its controls.
     - Then it is on, with the values it kept and darktable's defaults for the rest, until `Enable` turns it off, keeping its values (decision 115), or its reset turns it off and clears them.
     - Resetting one control leaves it on.
   - **A tool's defaults for the photo are its operations'** (decision 173). A default the operation works out from more than the image context, as Lens Correction's automatic scale from lensfun's database, is read from `base`, every operation's defaults that the session builds once a photo and the binding gets too (`ProcessingTool::defaults(image, base)`). A value equal to its default is untouched and follows each photo; any other is kept.
   - The **rocker** at the start of its header, in place of the chevron (decision 115), shows whether it is applied, by shape and mark. A click turns it on or off, keeping its values, one history step. Off with any values, it is still untouched. An always-on tool has a fixed rocker and is never off. Its reset is available while a control is off its default, on or off. Nothing else shows that it is off: no dimming.
5. **darktable's page, as darktable has it** (decisions 2 and 29). There is no Advanced controls toggle in the first pass; main controls (rule 16) are not one, since every row stays on the page and reachable.
   - A processing tool starts closed, as darktable's processing modules start collapsed, and so does Export. Collections, Scopes and History start open. Each is declared in its `ToolDefinition` (`open_at_first`, decision 93). A tool's open state, once the person changes it, is kept in settings, never in the edit.
   - darktable's section labels are **plain groups**, each a title over the rows it holds, always open (decision 100).
   - Each of darktable's collapsible sections is a **collapsible group**, closed at first, but for a group a utility declares open at first, as the Export tool's Global options (decision 90). Its open state is kept in settings, never in the edit. A plain group may sit inside a collapsible one; no other group sits inside a group.
   - A processing tool's own settings are **options groups** (decision 100). They are the rows that change how it computes rather than what it does to the photo.
     - They are collapsible groups named by what they hold, marked before the title by their declaration (`GroupKind::Options`).
     - They come last in their tab's page, after its feature groups, together. The Tone Equalizer's Zones is among them, the first with header buttons, Fit zones and Show zones.
     - A tool never shows the word "Options" or "Advanced" for them. The Colour Equalizer's Options and Curves' are the two exceptions: each keeps the title Options, the Colour Equalizer's darktable's own, Curves' Apertrust's, darktable's rgb curve having no such section.
   - A group that is the first row of a tool's body, a tab or a group draws no space above it. So every tool's first row is 4 points under its header, or 8 under its tab strip, whatever the row (decision 100).
   - **Every darktable tab is a content tab**, in darktable's order, masking, masks, options and advanced included. Rows darktable shows under every tab show whichever tab is chosen.
   - **Rows follow darktable's conditions.** A row darktable shows only in one mode is hidden otherwise. Rows of one view of a tab that offers Show as, as the Tone Equalizer's Zone and Change, which report what its graph marks, are `Row::WhenView`, shown in that view alone. A control that cannot act in the current state is drawn disabled, never hidden (decision 30). There are two exceptions: Exposure's two camera rows, hidden where the photo gives them nothing to do (`ProcessingTool::visible`, decision 88), and rows behind More where the workspace shows main controls first (rule 16). Hiding any other row needs a decision of its own. One parameter shown under two labels by mode has one row per mode.
   - **A page of Apertrust's own** (decision 131): a tool over an operation of Apertrust's own has its own, as Tones' one untitled tab of four sliders ([tones.md](tones.md#controls)). A darktable tool may have one too, its controls, bindings and processing staying darktable's.
     - **Exposure's** page is redesigned (decision 88). A Manual | Automatic switch replaces the Mode list, and Picker target with a reference replaces Area exposure mapping and measure mode. It adds warnings after a pick and labels with the camera's value, and has auto adjust in place of Auto (decision 143) ([exposure.md](exposure.md#the-page-as-redesigned)).
     - **Curves'** page (decisions 135 and 140; built) has five tabs, Luma, RGB, Red, Green and Blue. Each is one of darktable's rgb curve setups, applied at once, so darktable's Mode goes. The page has:
       - movable ends;
       - the Input and Output readout and the Point and Area pickers under the curve;
       - Curve shape, one a tab, and Middle grey in the centre, one an instance, in Options, an options group, closed (decision 100);
       - the histograms behind the curve, one reading at the tool's input on one scale for every tab;
       - preserve colours kept with no row (decision 126);
       - the create curve picker left out ([curves.md](curves.md#the-page)).
     - **The Tone Equalizer's** page (decision 137) is one page: the nine bands as sliders or the graph, and Curve smoothing, then Zones. Zones is an options group with Fit zones and Show zones on its header. It holds the settings of the zones under photographers' names, shown as darktable shows them. Its operation and stored values are darktable's ([tone-equalizer.md](tone-equalizer.md#the-page)).
     - **Colour Balance's** page (decision 138; built, its tracks painted as darktable paints them, with Fit white point, the tonal ranges' graph and the colour wheels, the Show eyes to come) has two tabs. Master has Vibrance, Chroma, Saturation and Brightness, with the per-range and rarer rows in closed groups. Colour grading has four colour wheels or their sliders by the Show as switch. Under both is Tonal ranges, an options group with Fit white point, a wand, on its header, the saturation formula, the ranges' graph and Show eyes, and White and pivot. Its operation and stored values are darktable's ([colour-balance.md](colour-balance.md#the-page)).
     - **AgX's** page (decision 141; built, with Colour style, the read-only strip and the painted tracks) has two tabs. Tones has the read-only strip, Fit to photo, Contrast, White point and Black point and the two roll-offs, then Look, with Saturation and Keep hues, and Curve closed. Colours has Colour style, a preset row over darktable's primaries presets, then the per-colour rows with no group to open, their tracks painted as darktable paints them. Match Exposure is in ⋯. Its operation and stored values are darktable's ([agx.md](agx.md#the-page)).
     - **Colour Calibration's** Adaptation tab takes a Picker group, Neutral, Colour or Reference, in place of Area colour mapping, built (decision 27; [colour-calibration.md](colour-calibration.md#the-picker-group)).
6. **Lossless views** (decision 2). Where darktable shows the same stored values twice, the second is a second row, an exact, invertible change of coordinates the tool gives ([below](#lossless-views)). Nothing is stored twice.
7. **Presets are darktable's,** from `init_presets`, in the menu of the header's presets button.
   - Applying one is one change and one history step.
   - darktable's auto-applied workflow presets are Apertrust's defaults already.
   - A preset that sets a fixed parameter or a mode not ported is left out, and the tool's page says so.
8. **A choice lists darktable's options for the photo** (decisions 29 and 30; `ProcessingTool::options`).
   - The definition holds every option darktable lists on some photo, each with an id from its label (decision 136); a photo lists those darktable lists for it.
   - An option not ported is drawn disabled, and choosing it is refused. So is an option the photo does not list.
   - An edit from another photo that holds one keeps it, shown last, chosen and disabled, "Not available for this photo".
   - Options darktable lists on no photo, kept only for old darktable edits, are not listed. Once its processing is ported, the tool still holds such an option where an imported edit carries it (rule 15); until then the import leaves out the module holding it, naming it (decision 51).
9. **Left out:** every module darktable marks deprecated, and modules that do another's job: colour zones (the colour equalizer's), monochrome (colour calibration's grey), base curve and the other display-referred legacy tone tools. Tone mappers are the exception: they are one tool, Dynamic Range, each a method of it ([Tone mappers](#tone-mappers)). An imported darktable edit that has one of these on leaves it out, saying it is never ported and naming the tool darktable points to instead, where it names one (decision 51).
10. **Quads, pickers and wands** are darktable's (decision 29).
    - They are a picker on a row, a showmask view mode and an Auto quad that computes one control. A view mode is named "Show" and what it shows, "mask" naming only a layer's mask and a tool's tonal map being its Zones (decision 134).
    - Each is an action that writes controls, a picker that writes only settings, as Exposure's Reference picker (decision 88), or a view. None is stored.
    - A picker is declared in `ProcessingDefinition::pickers` with darktable's flags and applied by `ProcessingTool::pick` ([pickers.md](../pickers.md), decision 79).
    - A tool that can adjust itself declares one auto adjust (`ProcessingDefinition::auto_adjust`, decision 143; built, Exposure's the first, then White Balance's, Colour Calibration's and Dynamic Range's). It is one of its own pickers read once over its default area, or one of its computes, `AutoAdjust::Compute`, worked out from its readouts (Tones', planned, decision 147). It runs from a wand in its header left of ↺ and from the Toolbar's Auto adjust. It writes the controls as that picker or wand would, over what is there, and adds no adjustment of its own.
    - A collapsible or options group's header may carry buttons too: a wand, which fits the group's options to the photo and writes only controls of rows inside its group, and an eye (decisions 100 and 107; `Group::ends`, of `Compute`, a one-shot `Picker` and `View` alone). It is a compute of the tool, run as a line's is, never by its Auto adjust.
    - Readouts and read-only graphs are drawn as darktable shows them.
    - **darktable's packed lines are one line row** (decision 107; [gui.md](../gui.md#line-rows-and-end-items)): `Row::Line { start, readout, end }`. Its start is nothing, a label, a control or a warning (`LineStart::Warning`, built, shown with the first of its warnings on and hidden while none is; decision 27). A slider's quad is its `end`, which choice, toggle and setting rows carry too.
      - Built: lines of any shape, a toggle's end items after its switch, and a slider's picker, warning, mode, view or compute with an icon (the Tone Equalizer's wands on Zone shift and Zone spread).
      - Built too: a preset row's (`Row::Preset { end }`, drawn in the choice row's quad place by `Choice::end`).
      - Planned: the end items of control choice and setting rows.
    - **End items are a closed list:**
      - `Picker` (built), turned on and off, or read once where its picker is declared one-shot (`Picker::once`, built), as Colour Balance's Fit white point, a wand on its Tonal ranges group's header, and Levels' Fit to photo.
      - `Action` (built, `ActionEnd`), a pure `ProcessingTool::action` with an icon or a text (`Face`). It may be a menu of the tool's actions (`ActionEnd::menu`, built). It may also be one small button for one action between two states, drawn with the icon of the state `ProcessingTool::action_on` gives (`Face::Either`, built, drawn by `EndItem::Either`, its state reported as `ActionState::on`, each state's words `tool-<tool>-action-<action>-first` and `-second`; Crop's frame's way up).
      - `Compute`, a result the tool's operation computes from the photo that the tool's `apply` writes as one change, shaped like a pick, an action of the tool's.
      - `Mode`, a cursor of the tool's (decision 104), its words the cursor's.
      - Both `Compute` and `Mode` are declared (`End::Compute` and `ComputeEnd`, `End::Mode` and `ModeEnd`, built) and drawn disabled, saying they come in a later version, until their tool's computes and cursors are built. `check` refuses one not marked unported, except a `Mode` naming one of the tool's Adjust photo modes, as Freehand rotation's, and a `Compute` of a tool that declares readouts, as the tone equalizer's Fit zones, or that reads what an operation computes (`ComputeEnd::computed`), which are built. A `ToolCursor` of a photo mode not built yet is marked `unported` and drawn disabled the same way, as Straighten's.
      - `View`, a mask on the photo.
      - `Warning`, a read-only sign. `Warning` (built) is a slider's alone.
      - `Show` (built), Show Tool, another tool shown, its section opened (decision 27).
      - Each but a picker follows the tool's pure availability rule, extended to end items, so an action is never called as a control is (built, `ToolState::actions`). A picker's stays `ProcessingTool::picker_ready`.
    - **An action reads only its own tool's values and the photo,** and named facts another tool publishes from its own pure function (built: `ActionEnd::reads`, `ProcessingDefinition::publishes`, `ProcessingTool::publish`), as AgX's Match Exposure reads Exposure's `effective_exposure`; never the whole edit's values.
    - **A Ctrl or Shift variant is an action of its own,** with its own id, the button running the plain one and the modifier the variant, the tooltip listing the keys. A gesture's keys on the photo stay the gesture's.
    - **One view across the edit,** view state as H's planned peek (`Hide`): never stored, no history step, never exported, turned off by another view, Esc, a press, another photo or its tool's reset or turning off (built: `End::View` and `Command::ShowView`, the Tone Equalizer's Show zones first). **Every mode on the photo is a cursor,** its button a second door to it.
    - **A warning** (built, `ProcessingTool::warning`) sits in the quad's place before a slider's value while the tool's pure check reports it, its message the tooltip; its place stays reserved so the value never moves.
    - **Two or three compact controls may share one line,** `Row::Fields`, folding into labelled rows when narrow: a processing tool's are values it works out (`FieldOf::Worked`, built; Crop's Size), each `ProcessingTool::worked` on its values and the photo, a value typed in one written through `ProcessingTool::field` as its controls, one change with their follow writes, or refused as a typed preset row's text is (rule 13); **a tab strip may end with pickers or actions.**
11. **Layers** replace darktable's instances and per-module masks (decision 34; [layers.md](../layers.md)). A tool works on layers unless the tables above say background only.
12. **darktable's interface settings** (decision 29).
    - darktable's own settings for a tool, kept in darktablerc and never in an edit, are rows of the tool (`Row::Setting`), kept in `settings.toml` under `[tools.<module>]` once what uses them is built (decision 43).
    - A control darktable shows only under a preference that is off by default, or only for an edit made with an older algorithm, is not shown; its parameter stays at darktable's default or current value. An imported darktable edit holding another value keeps it where its operation renders it (rule 15); otherwise the import leaves out the module holding it (decision 51).
13. **Follow writes** (decision 27). Where darktable's GUI writes other parameters with a control, to keep one quantity consistent (colour calibration's illuminant writing `x`, `y` and the temperature; White Balance's coefficients writing `preset`), the tool gives those writes (`ProcessingTool::follow`) and the session applies them in the same change.
    - A preset row's option takes no follow writes: it writes its values itself, to some or all of the row's controls, the rest keeping their values (`ProcessingTool::preset`). There are two exceptions.
      - An option that turns a picker on (`PresetRow::pickers`) writes nothing and leaves the writing to the pick.
      - A row that declares `PresetRow::follows` has its option take the follow writes of each control whose value it changed. They run after the option, in the same change. A write that leaves a value as it was takes none, as darktable's callback for Crop's aspect sets the frame at it (built, Crop's Aspect).
    - A preset row may take typed text, as darktable's editable combobox does (built, Crop's Aspect). The row declares the refusals of its parser (`PresetRow::typed`, each refusal's words `tool-<tool>-preset-<preset>-refused-<refusal>`).
      - Every character typed is kept but a space before any, and filters the options by their words.
      - Enter with text that is no enabled option's words, whatever the case, hands it to the tool's parser (`ProcessingTool::typed`). The app sends the controls it gives as one `SetControls`, one change, their follow writes run once after all are written.
      - Text the parser refuses sends nothing. The row's value is drawn in its error state with the refusal's words as its tooltip while the row has the focus, until another change, the focus leaves the row or another photo opens (`Panels::refused`).
      - Where no option matches, a row that says its own Custom (`PresetRow::custom`, built) shows the tool's words for the values (`ProcessingTool::custom`), as Crop's "9:7  1.29".
    - A range that follows other controls clamps a value it leaves outside in the same change (decision 30).
    - Where darktable's GUI writes a module's parameters after another module's button, as Orientation's four buttons move crop's margins (`_crop_callback`), the tool follows that action.
      - It lists the action in `ProcessingDefinition::follows_actions`, an `ActionRef` of another tool's, never its own.
      - It gives its writes through `ProcessingTool::after_action`, from its values and the photo before the action, its own controls alone.
      - They go wherever the action runs, its button, its key or a menu item, in the same change, a step of each tool in one batch.
      - A tool that is off follows nothing, and a reset or a script's write of the acting tool's control runs none.
    - A control the tool's `follow` writes may have no row, as Rotate and Perspective's margins. The definition lists it in `ProcessingDefinition::followed`, which `check` accepts in place of a row and `check::sweep` holds `follow` to.
      - An entry may declare a rewrite of the control while following it. One kind is a fallback: the one option a follow write may set that choice to, as Rotate and Perspective's crop mode set off by a failed fit, darktable's. It is said once, as it is taken, by its notice, `tool-<tool>-control-<control>-fallback`, over the photo.
      - The other kind is any value after a change of that control alone (`Rewrite::Any`), as Crop's margins, a margin the aspect moves written back with the rest, as darktable's `_update_sliders_and_limit` does.
      - No other rewrite of the followed control is allowed (decision 126).
    - darktable's session memory, values its GUI keeps but no edit stores, is not mirrored. The one exception is White Balance's user-modified coefficients, which its Settings' user modified writes back: the session keeps them for the open photo (`ProcessingTool::remember` and `recall`, decision 27).
14. **Menus and the toolbar** (decisions 91 and 92; [gui.md](../gui.md#context-menus)). A tool takes no right-click: its header, body and controls open no context menu. A control keeps its own gesture (a slider's fine control, a picker button's area), and a cursor of the tool may have its own on the photo. While a structure cursor of Rotate and Perspective is chosen, a right-click on the photo resets its lines, the photo's menu not opening (decision 107, planned).
    - Its own menu is its header's ⋯, its presets the header's presets button.
      - In a Tools panel tool, ⋯ ends with the app's layout items, which a tool never declares, the Import tool taking none: Pin Tool or Unpin Tool, Move Tool Up and Move Tool Down, Move Tool to Tab ▸ and Remove Tool, or Show Tool in Tab ▸ alone for a hidden tool (decisions 83 and 96).
      - Move Tool Up and Move Tool Down, as Alt+↑ and Alt+↓ on its focused header, move it one place in its list. So do its custom actions, which are in the accessibility tree and reach screen readers once AccessKit's platform adapters pass custom actions on.
      - Remove Tool takes it out of the workspace's tabs, never out of the edit.
      - Help, last, opens the tool's page in the Apertrust Guide, in a Tools panel tool's ⋯, never the Import tool's, the Import sheet's Help being its footer's button, topic `import`. Its topic is `tools/processing/<id>` or `tools/utility/<id>`, from its kind and id, unless `ToolDefinition::help` overrides it (decision 97, planned).
    - It may add items to the photo's and a thumbnail's right-click menus, at most two each, and to its own ⋯, at most four. Each menu opens through the menu builder.
      - The items are declared in `ToolDefinition::menus`. Each is one of its own actions (an `Action` end item, decision 107; a variant, planned), or for a utility a registry action it names, as History's `reset`, or a submenu of up to eight of them.
      - An item is placed by its `section` (from `EDIT` up to, not including, `LAYOUT`, and in `EDIT` from order 200, after Reset, History's Reset itself alone at `(EDIT, 100)`) and `order`, as the app's own items are.
      - The registry holds each of a processing tool's actions as `tool-<tool>-<action>`, generated as the app starts. A utility names a registry action that already exists. Orientation's Orientation ▸ is the first.
      - A tool with nothing to add declares nothing, its ⋯ then holding the app's layout items alone, which every tool of the Tools panel's ⋯ ends with. A utility declares its items in `utility::UTILITIES`, in the same `ToolDefinition::menus`, as History's Reset and its ⋯'s four (decision 93).
      - Collections is the one exception for now: its ⋯'s Show in Finder and, for a photo opened alone, Open This Folder are not registry actions yet, so the app hands them to its header itself.
    - Every item it adds is reachable without a right-click, and each one in the photo's or a thumbnail's menu is listed on the tool's page.
    - It offers its actions for the toolbar (decision 92; [gui.md](../gui.md#customising-the-toolbar)): those of its own actions it chooses, in `ToolDefinition::toolbar` (decision 93).
      - A processing tool offers up to two, of its own actions. A utility offers any number, the registry actions it names.
      - Each has an icon of `apertrust-ui`'s by name, an icon `Action` end item's action taking its button's (decision 107).
      - The app lists them with the rest of what can be placed. An offered action is on the toolbar only where a person places it, once the Toolbar is drawn from a workspace's list (planned).
15. **Every value darktable can store survives its tool** (decision 51, planned). Each tool declares one mapping table in its own module (`ProcessingDefinition::mapping`). Each row pairs a control with the darktable `module.parameter` it binds, and gives its transfer: `Map::Same`; `Map::Factor`, darktable's slider factor, a percentage of a fraction or radians in degrees, a stored value no f32 number shown by it reaches coming back one f32 step off, as darktable's own slider could not write it either (Sigmoid's); `Map::View`, a pair of pure functions, Apertrust's value to darktable's and back; or `Map::Choice`, its options against darktable's stored values. The tool's `bind` and its `unbind`, which the import of darktable's edits uses, are both derived from that table, and only logic beyond it is written by hand, such as follow writes or values from the photo.
    - Every parameter value a ported module can store, at every version its operation's decoder reads, comes back unchanged: `bind(unbind(p)) == p`, held by `check::round_trip` in each tool's tests. There are two exceptions.
      - A value whose processing is not ported (`NotPorted`). The import leaves out its module, naming it, until it is ported.
      - A value the module's setup never reads, which renders nothing and which the tool does not keep, as a linked rgb curve instance's green and blue curves and an independent one's preserve colours in Curves (decision 51).
    - A page of Apertrust's own (decision 131) may regroup, relabel or hide controls, but never lose a value darktable can store.
    - [darktable-mapping.md](darktable-mapping.md), generated by a test from the bindings (from every tool's table once step 51.5 is built), is the import's contract, and its diff shows any change to a mapping in review.

16. **Main controls first** (decision 152, for 0.1; [gui.md](../gui.md#main-controls-first)). Each processing tool declares its main controls once, in its definition (`ToolDefinition::main_controls`, built), the same in every workspace, chosen for photographers coming from commercial raw editors: what they reach for there is a main control. An empty list means the tool is always shown whole, and a utility declares none. A workspace with Main controls first on shows only those, the rest behind More (n) at the tool's foot, which shows them in their places and becomes Less; ⋯ › Show All Controls is the same state. Each tool's page lists its main controls, in its Main controls section.
    - **The ids** are of controls, a preset row or a coordinate among them, as White Balance's Light and Temperature. They are also of groups, a line's label among them, as AgX's Fit to photo, and of widgets (`Widget::id`), every row of the tool drawing one, as Curves' `curve` on its five tabs. `ProcessingDefinition::check` refuses three lists. One has an id no row of the page shows (`MainControlUnknown`). One has an options group or an id only inside one (`MainControlOptions`). One leaves out the Method row, the control `method`, where the tool has one (`MainControlsMethod`).
    - **What shows** is `main_controls::MainControls::of(tool, values, image)` (built), which the panel draws from, so More (n) follows the tool's mode and method and the photo.
      - It gives which rows and tabs show, whether the tab strip does, and n, by the rules below. It also gives which rows More adds (`shows_with_more`, `shows_tab_with_more`), exactly n lines.
      - Warning lines, pick warnings, a line's readouts and a computed value always show (rule 5).
      - A line with nothing at its start shows with the row above it, whose controls its pickers and modes act on: Levels' pickers under the graph, Curves' Point and Area under the curve, the Tone Equalizer's Adjust on the photo under the bands.
      - A row not built yet (rule 6) is one of these:
        - a control not ported;
        - a choice with no option but its default ported, as Vignetting's Dithering;
        - a setting the settings do not keep yet;
        - a line whose every item is not ported;
        - the guides.
      - Such a row, and a row the photo hides (`ProcessingTool::visible`), as Exposure's camera rows, is neither counted nor shown by More.
      - Rows shown only for a tab chosen, a view or a setting count as the values show them.
      - Its table of every built tool in each of its modes and methods is in `main_controls/tests.rs`.
    1. **More (n)** counts the lines More adds: a hidden row is one, and so is a closed group or a hidden tab.
    2. **n = 0:** no More line and no Show All Controls; the tool is shown whole.
    3. **A tab** shows while it holds a main control; with one tab left the tab bar goes.
    4. **· N changed,** after the dot on More's line, counts edit values only, not settings such as Picker target or Show guides.
    5. **Never hidden:** warning lines, pick warnings, and readouts after a pick.
    6. **Rows not built yet** (drawn disabled) are hidden while main controls come first, and not counted. Once built, they go behind More.
    7. **A row that chooses which rows show** (a mode) is shown while it is off its default. A tool's Method row is always a main control.
    8. **Options groups** are never main controls. A feature group is a main control or not, whole.
    9. **A widget** that names controls (colour wheels, a graph) keeps them all, so its Sliders view shows the same controls.
    10. **Words:** More (n), Less, Show All Controls, Main controls first. Never Simple, Basic, Advanced, Expert or "trim".

#### Switched tools

A switched tool's life, by rule 4:

```mermaid
stateDiagram-v2
    [*] --> Off: a new photo
    Off --> On: a command writes one of its controls
    On --> On: a control moved, or one control reset
    On --> Off: the tool's reset
    On --> Kept: turned off, its values kept
    Kept --> On: turned on, or a control written
    Kept --> Off: the tool's reset
```

Off, it renders as no edit, and so does Kept, off with the values it keeps ([0115](../decisions/0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)). On, every control it was not given takes darktable's default, or the value it kept.

Built for the Tone Equalizer, Colour Balance, Primaries, Haze Removal, Vignetting, Soften and Grain, each at version 2, and Crop, switched from its first version (`ProcessingDefinition::switched`). A version 1 edit of the tools switched at version 2 migrates on where it rendered something, its values as they were (but for a control renamed since, which decision 136 renames with no migration until the first release: Primaries' tint, left out with a warning), and off, its values dropped, where it rendered nothing. The other tools marked switched in the tables are switched as they are built. Curves is switched from its first version.

**A tool on by default** (decision 115):

```mermaid
stateDiagram-v2
    [*] --> On: a new photo
    On --> On: a control moved or reset, or the tool's reset
    On --> Off: turned off, its values kept
    Off --> On: turned on, a control written, or the tool's reset
```

Planned (decision 174): a photo whose `ProcessingTool::off_by_default` answers starts the tool Off, as its default, and the tool's reset takes it back there; a control written or turning it on still takes it On.

Off, it renders as the default pipeline without its operations, with any values it keeps, written `apertrust:enabled="false"`. Planned: off by its photo's default writes no `enabled`, and on there writes `"true"` (decision 174). **An always-on tool** has no off state: it is on at its defaults, or edited, and its reset takes it back to its defaults.

#### Fixed parameters

A parameter with no editing meaning and no darktable widget is fixed at darktable's value, owned by its tool with no control ([Owners by operation](#owners-by-operation)). `--param` and `Command::Set` refuse it: `EditError::Fixed` for an operation an unedited photo runs, `EditError::Optional` for one it does not, as Rotate and Perspective's `orthocorr`, refused as every parameter of such an operation is.

**Edits** store each tool's values with its version. Operation parameters are derived from them by the bindings, and old edits keep their look through versioned migrations (decisions 4, 28 and 43). Until the first release a relabelled control renames its id in the same change, with no migration; from it, a rename is a new version with its migration (decision 136).

#### Tone mappers

The tone mappers are one tool, Dynamic Range (`dynamic_range`), each a method of it: Sigmoid and AgX now, Filmic and Spektrafilm as they are ported (decisions 33 and 142). It sits in the Adjust tab after Exposure (decision 38), on by default (decision 115).

- **The Method row,** a segmented choice with no label, is its first row, above the tabs.
  - It has one segment per method ported, from the simplest to the most advanced: Sigmoid then AgX, Filmic and Spektrafilm taking their places by the same rule as they are ported. AgX is the default wherever it stands.
  - Each segment's tooltip says what the method is for and what it gives.
  - Under it is the chosen method's page and nothing else, each the same two tabs, Tones and Colours. The tab selected stays across a switch, and each tab's tooltip says what it holds, in plain words.
  - AgX's page is [agx.md](agx.md), Sigmoid's [sigmoid.md](sigmoid.md) (decisions 141 and 146).
- **`method`** is a control of the tool alone (decision 126), stored with the tool's values and binding no parameter; an edit holding none is AgX's. A reset of the tool keeps the edit's `method`, as darktable's reset of sigmoid stays on sigmoid, every other control back at its default. The binding binds only the chosen method's controls, so only its operation runs, at its own place; the others keep their values in the edit, and a switch back restores them.
- **A method's ids** carry its prefix, as `agx_white_point` (decision 136, rule 7): methods share labels such as Contrast.
- The background has one tone mapper, its parameters global, on by default on a raw until turned off (decision 115), on an image that is not a raw once touched (decision 111).
- **A switch** is one change of `method`, one history step, its line "Dynamic Range" and its tooltip "Method, AgX to Sigmoid".
  - Each method's presets are listed under its heading in the presets pull-down. Each sets `method` and its method's controls and leaves the other methods' values as they are.
  - A person's preset holding several methods' values sets each it holds.
- **The Default tone mapper** (Settings › Processing › New edits, `engine.tone_mapper`), built, is the method a new edit starts on, Sigmoid unless set, as darktable's reference release's workflow, scene-referred (sigmoid). It is recorded in the photo's default steps, so an edit already made keeps its own and one holding no method is AgX's. The Toolbar's Auto adjust leaves Dynamic Range as it is on Sigmoid (decision 146), where a new photo now starts.
- **Planned:** darktable's edit's tone mapper on becoming the Method, with the import of darktable's edits ([roadmap](../roadmap.md) step 51.7); the segments falling back to a list where a translation makes their names too long; Spektrafilm's segment dimmed until its film data is downloaded.
- **Planned with layers:** a layer may choose its own method, which replaces the background's within its mask, never stacked on it, so a pixel is tone-mapped once; darktable's masked tone-mapper instances import onto such layers (decision 33).

#### Owners by operation

Each operation parameter has at most one owning tool, and gets one as its tool is built (decisions 4 and 28). For the ported operations, and those specified:

| Operation | Slot | Owner | Fixed, or without an owner |
| --- | --- | --- | --- |
| rawprepare | raw 1 | Raw Black/White Point | the crop margins, not shown (rule 12) |
| temperature | raw 3 | White Balance | none (`various` not ported, which Light writes) |
| highlights | raw 4 | Highlight Reconstruction | none |
| demosaic | raw 8 | Demosaic | none |
| hazeremoval | camera RGB 14 | Haze Removal | none |
| ashift | camera RGB 15 | Rotate and Perspective | `orthocorr`, at 100, its widget never shown (rule 12) |
| flip | camera RGB 16 | Orientation | none |
| exposure | camera RGB 21 | Exposure | none |
| toneequal | camera RGB 24.0 | Tone Equalizer | none |
| crop | camera RGB 24.5 | Crop | none |
| colorin | camera RGB 28 | Input Colour Profile | `intent`, `blue_mapping` (no widget) |
| channelmixerrgb | working 28.5 | Colour Calibration, every parameter (decision 27) | `version`, at 3 (rule 12) |
| primaries | working 28.9 | Primaries | none |
| colorequal | working 41.2 | Colour Equalizer | none |
| colorbalancergb | working 41.5 | Colour Balance | none |
| rgbcurve | working 42, or 46.2 (decision 151) | Curves, each parameter of its three instances (decision 140) | each instance's setup: `curve_autoscale`, and `preserve_colors` on RGB's |
| rgblevels | working 43, or 46.3 (decision 151) | Levels, each parameter of its two instances (decision 150) | each instance's setup: `autoscale` |
| tones | working 44.5 | Tones (decision 131) | none |
| sigmoid | working 45.3 | Dynamic Range, its Sigmoid method (decisions 142 and 146) | none |
| agx | working 45.5 | Dynamic Range, its AgX method (decision 142) | none |
| filmicrgb | working 46.0 | none | every parameter: Filmic, a method of Dynamic Range, planned (decision 142) |
| bilat | display 54 | none | every parameter: Local contrast, planned |
| bloom | display 61 | none | every parameter: Bloom, planned |
| grain | display 65 | Grain | `channel` (no widget) |
| soften | display 66 | Soften | none |
| vignette | display 68 | Vignetting | `unbound` (no widget) |
| colorout | display 70 | Output Colour Profile | `intent`, not shown (rule 12) |

#### Lossless views

darktable draws some stored values twice:

- the tone equalizer's bands, as sliders and as a curve;
- the colour equalizer's hues, as sliders and as a curve;
- colour calibration's illuminant, as its type's controls and as hue and chroma;
- White Balance's coefficients, as temperature and tint.

In the first pass:

- **Built:** Colour Calibration's hue and chroma of `x` and `y`, and White Balance's temperature and tint of its coefficients (decision 27). The tone equalizer's graph shows the bands themselves, the identity view, so it is a custom row naming the band controls (`Widget::Equalizer`), with no coordinates of its own; the colour equalizer's graphs show its nodes so (`Widget::HueCurve`).

How a view with coordinates works ([engine.md](../engine.md), Preset rows and lossless views):

```mermaid
flowchart LR
    S["Stored controls<br>(in the edit)"] -- "view" --> C["Coordinates<br>(shown, never stored)"]
    C -- "unview" --> S
```

- The tool gives it, as pure methods of `ProcessingTool`: the coordinates from the stored values (`view`) and back (`unview`).
- A coordinate is addressed like a control, and the session reports every view's coordinates with the values. Nothing is stored under a coordinate's id.
- Marks and reset belong to the stored controls. Once every coordinate is back at its default, the stored values are reset exactly.
- A view with fewer coordinates than controls (temperature and tint over three coefficients) writes the controls as darktable's GUI does, normalised. A view may read the camera, through the photo's image context.

### Invariants

Each tool's page holds its invariants table (decision 28; the `tool-bindings` skill). It says what each control changes, what stays fixed, what zero means, and the control's range and response.

It then lists one row per invariant, and each row is a test in `crates/tools/tests/<file>.rs`, named, as the tool's source `crates/tools/src/processing/<file>.rs` is, after its English name in snake case, which is its id (decision 136): White Balance's in `white_balance.rs`, Vignetting's in `vignetting.rs`. A control whose rows cannot be tested is not yet defined.

The tables come before the bindings. A tolerance or a choice that a page marks as proposed is still open. A page with open questions ends with them and their options.

A first-pass darktable tool's table needs only the rows every table has (below) and the darktable match (decision 22). A tool over an operation of Apertrust's own has no darktable match: its table pins its operation's own response, and its operation is tested against its own reference ([testing.md](../testing.md#operations-of-apertrusts-own); decision 131).

#### Rows every table has

- **Defaults:** the tool at its defaults renders byte-identical to no edit, on every image.
- **First step,** for a tool that adds an operation: the operation added at the tool's own defaults, against the untouched render: darktable's behaviour, measured and reported without a bound (decision 22).
- **Moved and reset:** a control moved and then reset renders byte-identical to no edit.
- **Order:** the same values set in any order render byte-identical.
- **On a layer** (Phase 4): a control on a full-mask layer at full opacity changes the image as the same value does on the background.

**A switched tool** ([rule 4](#the-rules), decision 32) has these in place of the defaults, first step and moved-and-reset rows, numbered after the tool's last, a withdrawn row's number left unused, and no row at zero for its controls:

- **Off:** untouched, with controls only kept, or turned off holding values (decision 115), the tool renders byte-identical to no edit, its plan and cache keys too, on every image. Planned: turned off and on again, it renders as before it was turned off.
- **On at darktable's defaults:** the tool's defaults, each made explicit, bind its operations' defaults for the photo exactly (`check::switched_defaults`, on the CPU), so the tool on and untouched is darktable's new instance.
- **First step:** the tool on at darktable's defaults, against no edit: darktable's behaviour, measured and reported without a bound.
- **Moved and reset:** each control moved, then the tool's reset (`ResetTool`), renders byte-identical to no edit, the tool off; each moved control reset alone (`ResetControl`) leaves the tool on, rendering as on at darktable's defaults.
- **An older edit,** once, for a tool that became switched: its earlier version's edits, migrated, bind the parameters they bound before.
- **Order** and **on a layer**, as above.

**A tool on by default** ([rule 4](#the-rules), decision 115) has the rows every table has, and these after its last, its tests' `off_renders_as_the_default_pipeline_without_its_operations` and `off_on_the_corpus` (`crates/tools/tests/on_by_default`), and the golden harness's `pipeline --off TOOL`:

- **Off:** turned off, with its defaults or holding values, the tool renders byte-identical to the default pipeline without its operations, its plan and cache keys too, on every image. Turned off and on again, it renders as before it was turned off.
- **Reset when off:** the tool off holding values, then its reset (`ResetTool`), renders byte-identical to no edit, the tool on.
- **darktable's match off:** the whole pipeline with the tool off against darktable-cli's with its module disabled, but White Balance's, `temperature` on at coefficients 1, user modified, with no late correction, what darktable's master applies with it off ([testing.md](../testing.md#tools-on-by-default-turned-off)).

Every tool also has the CPU tests the `tool-bindings` skill lists under "Testing a module": ownership, rows and messages, the empty binding, range sweeps and transfer functions.

#### Row ids

A letter per tool and a number:

| Letter | Tool |
| --- | --- |
| H | Colour Equalizer |
| A | AgX |
| D | Demosaic |
| O | Output Colour Profile |
| E | Exposure |
| C | Colour Calibration |
| Q | Tone Equalizer |
| B | Colour Balance |
| P | Primaries |
| Z | Haze Removal |
| G | Grain |
| S | Soften |
| V | Vignetting |
| R | Raw Black/White Point |
| K | Highlight Reconstruction |
| T | Curves |
| W | White Balance |
| J | Rotate and Perspective |
| X | Crop |
| L | Tones |
| N | Lens Correction |

A test's name starts with its row's id, such as `e4_exposure_scales_every_pixel_alike`. Ids are permanent: a dropped row leaves its number unused.

### Sliders against darktable

A first-pass darktable tool's sliders are darktable's (rule 3, decision 30); a tool over an operation of Apertrust's own records its own on its page, its table its own definition's. Each darktable tool's page records them, audited against darktable's params and `gui_init`, and a test in the tool's source holds its definition to that table through `testing::slider_differences`. It compares every slider row and number setting with darktable's (`testing::DarktableSlider`: the hard range, the soft range, the factor and offset it shows by, its digits, its reciprocal step, its curve). What is compared, in the units shown:

- **The range** a value may hold, the control's: darktable's hard range, the params' `$MIN` and `$MAX`, times the factor plus the offset. A typed value, a script or a preset may reach it.
  - Where darktable's parameters hold more than its slider takes, as White Balance's coefficients hold what temperature and tint give past the sliders' 8, the row carries darktable's hard range (`Slider::hard`). A drag, a key and a typed value keep to it, the control holding more, and that is what is compared.
  - Where darktable's `gui_changed` moves it with other controls, as AgX's Subject exposure's spans Black point to White point, the range, the track and the step are compared for given values. That is done through `ProcessingTool::range`, at the tool's defaults and, in the tool's own test, at others. The definition's range is then the widest any values give (decision 30).
- **The track's span at rest:** darktable's soft range (`dt_bauhaus_slider_set_soft_range`), `Slider::soft`, else the range. The track widens to show a value beyond it, and keeps that span until the row is reset, as darktable's `dt_bauhaus_slider_set` widens its visible range. A drag and the keys stay inside the span shown (`docs/gui.md`, How the rows are laid out).
- **The factor and offset:** `dt_bauhaus_slider_set_factor` and `_offset`, or the factor of 100 that `dt_bauhaus_slider_set_format(…, "%")` gives a slider whose hard maximum is within ±10, taking two of its digits. A tool stores the value as shown, and its binding converts back.
- **The decimals:** darktable's digits as `gui_init` leaves them; `dt_bauhaus_slider_from_params` gives a float `max(2, −⌊log₁₀(top / 100) + 0.1⌋)`, top the smaller of the hard range's width and its larger end's size.
- **The step:** what a key moves.
  - At rest, for a slider given none, as every float from params is, `dt_bauhaus_slider_get_step` gives 1 in the parameter's units where the soft range's top reaches 100. Otherwise it gives a hundredth of the top in the units shown, taken to the power of ten at or just below it (within a tenth of a decade above). It is times 5 where that hundredth lies more than half a decade above the power: 0.04 EV gives 0.05, 0.2 % gives 0.1 %.
  - Once the track widens, the step is darktable's for the span shown, as its zoom step (`bauhaus/zoom_step`, on by default) makes it, never less than the step at rest.
  - A key's move, Ctrl's tenth included (Option's on the Mac), is never less than the last decimal shown, darktable's `min_visible`. A drag or a typed value rounds to the decimals shown instead, as darktable's `_slider_set_normalized` rounds to its digits.
  - A whole number from params, an int, steps by the 1 `dt_bauhaus_slider_from_params` gives it (`testing::DarktableSlider::whole`), as the tone equalizer's Smoothing passes does.
  - A reciprocal step, darktable master's `dt_bauhaus_slider_set_step_reciprocal`, moves `1 / value` by its amount in place of the step, a temperature in kelvin by 1 mired with 1e-6 (`Slider::mired_steps`, `testing::DarktableSlider::mired_steps`), as White Balance's and Colour Calibration's Temperature do.
- **The curve:** where a value sits along the track, `Slider::curve`, linear unless darktable's `gui_init` gives another: `Curve::Log10` for `dt_bauhaus_slider_set_log_curve`, `Curve::Custom` for a module's own through `dt_bauhaus_slider_set_curve`, restated in the tool's source (`testing::DarktableSlider::curve`; `docs/gui.md`, How the rows are laid out). `Curve::Temperature` is the one that is not darktable's: it marks White Balance's and Colour Calibration's Temperature, which the person's Temperature Scale places along the track (`TemperatureScale`, `edit.temperature_scale`), and is darktable's linear curve wherever no scale is given, so the table needs no entry for it. Two curves are the same where they place every value alike, bit for bit, so a tool's own curve and its restatement in the table are written identically.

### Test images

| Name | What it is | Runs |
| --- | --- | --- |
| Ramp | Neutral greys in linear Rec2020, one column per 1/16 EV from 2⁻¹⁶ to 2⁴, with RGB 0.18 and 0.1744 among them; "extended" adds greys up to 2⁶ | CI's software GPUs |
| Sweep | The golden harness's synthetic sweep (`apertrust-golden`, `synthetic::sweep`): 360 hues, 23 saturations from neutral to beyond the gamut (negative channels included) and 8 levels from 0.001 to 4. It moves to a crate both can use | CI |
| Step chart | Flat grey patches 1/2 EV apart, from −8 to +4 EV around RGB 0.18, 25 of them, five across and five down, each 64 pixels square (`golden::synthetic::step_chart`). Each patch is at least four times the widest spatial filter's diameter, and is read over its central quarter (`step_centre`). For operations with a neighbourhood, such as the tone equalizer's mask. Tones' guide meets it in part: its grid holds 1,024 cells on the long edge whatever the image's size, so a patch is 205 cells, 6.4 times the EIGF's σ of 32 cells, 3.2 times a diameter of 2σ | CI |
| Corpus | The 29 raw.pixls.us samples of Phase 1's exit test. Rows name the ones they need: Canon EOS 90D (exposure bias −0.67 EV), Nikon Z 6 (bias 0), Fujifilm X-T5 (X-Trans), Sony ILCE-1 (bias +1 EV) | Locally, `#[ignore]` |
| Chart | `mire1.cr2` from darktable's integration images: a colour chart with saturated patches, test 0083's input | Locally |
| Edge | A flat dark area beside a flat bright one, 0.18 × 2⁻⁴ and 0.18 × 2⁴, 8 EV apart, the dark one the left 40 % or 60 % of the frame, so the median lies on the larger (`golden::synthetic::edge`; [tones.md](tones.md#invariants)) | CI |
| Textured patches | A flat grey of 0.5 over 90 % of the frame, with two square patches of noise uniform in log₂ Y over ±3 EV, a spread of √3 EV, each 5 % of it, 8 EV above and below the grey, the noise from a fixed seed (`golden::synthetic::textured_patches`) | CI |

"Every image" means all of them.

- Synthetic images enter after demosaic, already in the working space and white balanced.
- A test plans the operations its row needs, from exposure on, and leaves colorin out; a test that picks operations names them (decision 28).
- Colour Calibration, which every colour raw runs (decision 27), adapts a synthetic image from the pipeline's own illuminant, D50, unless the edit sets one: the camera's, a raw's default, would balance it a second time.
- The image context is a colour raw's, with an exposure bias of 0 or −0.67 EV as the row says, so relative controls are tested over a base that is not zero.

### Where rows measure

| Measure | Read from |
| --- | --- |
| Scene | The image entering the tone mapper: linear Rec2020 RGBA f32, read back from a plan that ends before AgX |
| Tool output | The image leaving the tool's last operation, against the image entering its first. Used where a row is about the tool's own maths rather than the light it changes, as Curves' rows are |
| Frame | The export pipe's output before rounding to 8 bits, as the exit test reads it. Exact rows check the viewport pipe's frame too |
| EV | log₂ of a grey's luminance, from the working space's luminance row, relative to the grey the row names |
| ΔE2000 | Per pixel between two frames, in the output profile, as `apertrust-golden pipeline` computes it: the mean, the share of pixels over a threshold, the max |
| Chromaticity | Yrg's (r, g), colour balance rgb's own space, or the channel ratios where the row says so |
| Exact | Byte for byte: the frames' bytes, and `bind`'s output, the plan's instances and its cache keys, equal |
