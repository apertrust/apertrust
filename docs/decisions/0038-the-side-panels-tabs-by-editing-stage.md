# 0038. The Tools panel's tabs, by editing stage

## Context

Which tabs does the Complete workspace's Tools panel have, which tool goes in which, and in what order?

darktable's darkroom shows its modules in groups. Its default "workflow: scene-referred" preset (`src/libs/modulegroups.c` at the reference release) groups them by the kind of processing, base, color, correct and effect, and its right panel lists each group's modules in pipeline order, the last at the top. Those groups do not follow the order people edit in, so a normal edit crosses every tab. White balance and exposure are in base, colour in color, denoise and lens correction in correct, then back to base for the tone mapper and local contrast. Within a tab the first tool of an edit is at the bottom.

The first pass mirrors darktable's modules ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)), in Apertrust's own interface (principles, What we will not build). Tabs are display order only: what a tab lists never changes the processing order ([0022](0022-pipeline-order-and-the-default-pipeline.md), [0083](0083-the-side-panels-layout-dragged-and-floating.md)).

## Decision

**The Complete workspace's tabs are Photos, Adjust, Detail, Geometry, Effects, Raw and History, grouped by editing stage so that a normal edit stays in one tab.** The Complete workspace is the one shown where settings name none. It is a workspace as [0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md) has them, and these lists are its defaults. No built-in workspace keeps darktable's module groups: a person who wants them writes them as a workspace of their own, a file.

### The Complete workspace's tabs

- **Order:** Photos first ([0037](0037-one-view-the-photos-tab.md)), the five editing tabs, History last. Ctrl+1 to Ctrl+5 reach Photos to Effects. Raw and History have no default key, since Ctrl+6 is Ctrl+− on French AZERTY keyboards, whose 6 key types −; the settings file's `keys` table can give each one (`panel-tab-6`, `panel-tab-7`; planned, any tab's by position up to `panel-tab-12`, [0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md)).
- **What each holds,** top to bottom in editing order, the order a person reaches for them:
  - Adjust: White balance, Colour calibration, Exposure, Dynamic range ([0142](0142-dynamic-range-one-tool-with-a-method-row.md)), Tone equalizer, Local contrast, Haze removal, Levels ([0150](0150-levels-four-tabs-over-two-rgblevels-instances.md)), Curves, Colour balance, Colour equalizer, Primaries, and Tones ([0131](0131-tones-a-tool-of-apertrusts-own.md)) in no tab, so hidden;
  - Detail: Denoise (profiled), Sharpen, Diffuse or sharpen, Retouch (retouch layers, Phase 4: [0074](0074-masks-ported-from-darktables-master.md));
  - Geometry: Lens correction, Rotate and perspective, Crop, Orientation, Chromatic aberrations;
  - Effects: Vignetting, Grain, Soften, Bloom;
  - Raw, in processing order: Raw black/white point, Highlight reconstruction, Demosaic, Input colour profile, Output colour profile.
- **Why these groups:**
  - Adjust holds light and colour together, because a scene-referred edit interleaves them: the white balances, exposure, the tone mapper, then contrast and colour.
  - Detail holds what works at the scale of pixels, Geometry what changes the frame and corrects the lens, Effects the finishing looks.
  - Raw holds the raw stage's tools and the colour profiles, set up rather than edited and rarely touched, in a tab of their own, out of the way; their processing order is how they are set up.
- **Display order only.** The processing order stays the pipeline's whatever a tab lists. These lists are the Complete workspace's defaults: a person can reorder, pin, move, hide and float sections on screen ([0083](0083-the-side-panels-layout-dragged-and-floating.md), [0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md)), and the Tools panel's ⋮ › Processing Order sorts a tab's tools into pipeline order.
- **Labels:** one plain word each, Apertrust's own, in British English and sentence case: Adjust, Detail, Geometry, Effects, Raw; American English has the same words. Ukrainian and Polish translations follow, reviewed as every translation is.
- **Ids,** as settings keep the tab: `adjust`, `detail`, `geometry`, `effects` and `raw`, beside `photos` and `history`; their messages are `tab-` and the id.
- **Icons:** one colour, in Lucide's style, drawn at 22 points, outlines only, the chosen tab's in `accent_text`; drawn with the wireframe. Lucide's: Photos `images`, Adjust `sliders-horizontal`, Detail `focus`, Geometry `drafting-compass`, Effects `sparkles`, Raw `film` and History `rotate-ccw-clock`.
- **Complete opens on Adjust.** A tab id kept for it that this build does not know, or one drawn disabled, opens Adjust with a warning. The id stays in `state.toml` ([0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md)) until a tab is chosen. darktable's ids are `base`, `color`, `correct` and `effect`, which earlier builds kept for the Edit view, and `library`, which they kept for Photos. In the Complete workspace they are such ids, never given to another tab.
- **Scopes** are pinned over the five editing tabs' tools by default, in neither the Photos tab nor History; Layers join them when they come.
- **No quick access panel and no active-modules tab.** darktable's module search is Find Tool…, planned, which finds any tool by its name or darktable's, hidden ones too ([0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md)).
- **A tab with nothing behind it yet** is drawn disabled in its place, saying it is to come, with no key.
- **Styles** go in the Photos tab, as darktable's styles module is the lighttable's.

### darktable's groups

A person who wants darktable's "workflow: scene-referred" groups writes them as a workspace of their own, `<user data>/workspaces/<id>.toml` ([0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md)). It has:

- tabs with darktable's ids: `base`, `color`, `correct` and `effect`;
- the titles it writes;
- darktable's shapes among the icons it can name (`base`, `color`, `correct`, `effect`).

## Options considered

- **darktable's groups as the Complete workspace's tabs:** a normal edit switches tab at every stage, and each tab reads bottom to top.
- **A built-in darktable workspace with darktable's groups:** not shipped; a person's own workspace file holds them.
- **Tabs by stage with light and colour apart:** a scene-referred edit still crosses tabs, white balance, exposure and colour calibration going back and forth.
- **One long list of every tool:** too long at more than 60 tools once the migration ends.
- **The raw stage's tools as a collapsed group at the bottom of Adjust:** they would still lengthen the tab every edit uses; a tab of their own keeps them out of the way.
- **Other names for Geometry:** "Crop", "Lens" and "Frame" each name one tool or one cause and miss the others, and "Frame" reads as a border; "Shape" is vague and meets the masks' shapes. Geometry names what every tool there changes: where the pixels land.
- **Names borrowed from one editor's layout:** Apertrust's interface is its own, not a lookalike (principles); each name is a plain word.
- **History beside Photos:** it would take a key from an editing tab.
- **Opening on another tab:** Adjust holds the tools every edit starts with.

## Consequences

- `data/workspaces/complete.toml`, embedded by the app, holds the Complete workspace's lists, the defaults the layout shown starts from ([0083](0083-the-side-panels-layout-dragged-and-floating.md), [0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md)); a test holds them as recorded here and each first-pass tool in exactly one of its tabs. A tool added to `OPERATIONS` gets its tab in this record and in [tools/README.md](../tools/README.md).
- The tab ids, labels and icons in four languages: `tab-adjust` to `tab-raw` in Fluent, an icon for each tab, Lucide's: `photos`, `sliders`, `detail`, `compass`, `sparkles`, `raw` and `history`, the settings schema's tab ids.
- A tool page names its tab from [tools/README.md](../tools/README.md).
