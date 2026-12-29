# 0096. Workspaces as files, hidden tools and finding a tool

## Context

[0038](0038-the-side-panels-tabs-by-editing-stage.md) gives the Complete workspace fixed tabs, and [0083](0083-the-side-panels-layout-dragged-and-floating.md) lets a person reorder, pin and move a tool on screen, display order only. Five things that layout needs are settled here:

- **Which tabs a workspace has.** Tabs were the build's: a person could not add one, name it or give it an icon.
- **A tool a person never uses.** Every tool in a tab of the Complete workspace leaves no way to clear it of the tools a person never uses.
- **Finding a tool.** With more than 60 tools once the migration ends, a person has to know which tab holds one; darktable's module search was left for later (38).
- **Where workspaces are kept.** A workspace is a set of lists a person may want to copy, share or write by hand, and settings keys are permanent unless migrated ([0095](0095-the-windows-parts-named-by-their-role.md)).
- **Where the panels' positions are kept.** The Tools panel's side and the Browser's position are the task's as much as the tabs are: culling wants the Browser along the bottom; editing wants it at the side, beside the photo.

darktable at the reference release:
- Its module group presets (`src/libs/modulegroups.c`) each hold groups with a name, an icon and a list of modules, whether the search box shows, and a quick access panel.
- They are kept in `data.db` as one string per preset. Each is a whole copy that a new release's modules never join. They reach a person's preset only through search or the active-modules group.
- Its search box (`_lib_modulegroups_update_iop_visibility`) matches a module's name, its aliases ("search modules by name or tag", `dt_iop_get_localized_aliases`) and an instance's name. It is case-folded and works across every module whatever the group. It deselects the group's button while it has text. It has no default key.

A workspace is interface state, never the edit's ([0037](0037-one-view-the-photos-tab.md), 83); every item a menu holds is reachable without a right-click ([0091](0091-context-menus-places-and-tools-items-as-actions.md)); Export stays in every workspace ([0090](0090-export-as-a-photos-tab-tool.md)).

## Decision

**A workspace is kept in a file of its own.** It is its tabs, each tab's tools, the tools it hides, its toolbar, whether its tools show main controls first and its panels' positions. Complete and Essentials are built in, each a file in the repository's `data/workspaces/`. A person adds more by writing a file. A tool may be in no tab of a workspace. Then it is hidden, and still reachable from the Hidden tab and by Find Tool…. This is darktable's module group presets in Apertrust's shell. Built: Phase 2's steps 1 to 4 and 6 and each workspace's panel positions. Planned: steps 5 and 7 and Phase 3's, below.

### What a workspace holds

| Part | Holds |
| --- | --- |
| Its tabs | In order, each an id, a title and an icon |
| Each tab's tools | Its pinned tools, top first, then the rest, top first (83) |
| The tools it hides | Tools in no tab of it, shown only in the Hidden tab |
| Its toolbar | The Toolbar's items in order ([0092](0092-the-toolbar.md), built) |
| The tools that float | Each with the tab it left (83, Phase 3) |
| The second Tools panel | Whether it is on and the tabs it holds, `second_panel` ([0121](0121-a-second-tools-panel.md), planned) |
| Main controls first | Whether each tool shows its main controls first, the rest behind More, `main_controls_first` ([0152](0152-main-controls-first.md), built) |
| Its panels' positions | The Tools panel's side and the Browser's position, `[layout]` ([The panels' positions](#the-panels-positions)) |

A workspace does not hold these:
- the Tools panels' widths;
- the Browser's columns and rows;
- a floating panel's place;
- a section's open state;
- which tools' More is open;
- which controls are a tool's main ones ([0152](0152-main-controls-first.md));
- the theme or the keys.

They suit a screen or a person, not a task, and stay app-wide in `settings.toml`. Nor does it hold whether the Tools panel and the Browser show, nor the browser bar's thumbnail size, sort and labels. Never a photo or an edit.

### Built in

- **Complete,** id `complete`, `data/workspaces/complete.toml`, the one shown where settings name none: 38's tabs and lists, Photos, Adjust, Detail, Geometry, Effects, Raw and History, Scopes pinned in the five editing tabs, Tones in none of them, so hidden ([0131](0131-tones-a-tool-of-apertrusts-own.md)). Every tool shows every control: Main controls first is off. It opens on Adjust.
- **Essentials,** id `essentials`, `data/workspaces/essentials.toml`, for photographers coming from commercial raw editors, not only beginners: every tool a proper edit needs, in a more familiar layout. Complete's tabs but Raw, Photos, Adjust, Detail, Geometry, Effects and History, with the same ids and icons, Collections pinned in Photos and Scopes over the four editing tabs, and the tools Essentials shows in Complete's order: Photos (Collections, Metadata, Styles, Export); Adjust (White Balance, Exposure, Dynamic Range, Tones, Haze Removal, Levels, Curves, Colour Balance, Colour Equalizer); Geometry (Rotate and Perspective, Crop, Orientation, Lens Correction); Effects (Vignetting, Grain); History. Detail, drawn disabled until its first tool, gains Denoise and Sharpen with theirs. Every other tool is in no tab, so hidden: a workspace decides only what is shown, and a hidden tool is still processed. Main controls first is on, so each tool shows its main controls first, the rest behind More ([0152](0152-main-controls-first.md), built). It opens on Adjust.
- **One order for both:** the two list their tools in the same order and differ only in which tools they show, display only, the processing never changing. Adjust runs light first (White Balance, Exposure), then range and contrast (Dynamic Range), then fine tone (Tones, Tone Equalizer, Haze Removal, Levels, Curves), then colour (Colour Balance, Colour Equalizer, Primaries); Detail runs Denoise before Sharpen; Geometry straightens, then frames: Rotate and Perspective, then Crop on the straightened photo, since Rotate and Perspective's auto-crop changes the frame; then the tools set once and rarely touched again, Orientation and Lens Correction, which mostly applies the raw's own corrections; then Chromatic aberrations, once built. Each tab lists its tools in the order a person works through it, and Geometry's tools after Crop are set once, so they go below the two a person works with. A planned tool joins both files at its place in the issue that builds it.
- **No darktable workspace:** a person who wants darktable's module groups writes them as a workspace of their own (38).
- **Photos,** for culling, in Phase 3 ([gui.md](../gui.md#workspaces)); **Map** with the map.
- **A built-in workspace is a data file,** `data/workspaces/<id>.toml`, in the format below. The app embeds it at build time (decision 45). It is read by the same reader as a person's own (`Layout::defaults`, plain data with no egui) and never from an installed folder. It is the one source of the workspace: nothing of its tabs or tools is in code. It lists no `seen`, its lists being its defaults.

  In the user data folder it has no file until a person first changes it, when its file is written whole. **Restore Defaults** in Workspace ▸ deletes the file, so the one shipped applies again. A built-in workspace nobody changed follows each build's defaults. Once its file exists, a later build's new tools still reach it (below). Its reordered defaults do not until Workspace ▸'s Restore Defaults.

### The workspace's file

**One file per workspace, `<user data>/workspaces/<id>.toml`,** one format for a built-in's and a person's own; the id is the file's name, lower-case letters, digits and hyphens. `complete.toml` and `essentials.toml` are the built-ins' changed copies; any other is a person's own.

```toml
version = 1
name = "Portraits"                      # a person's own; a built-in's name is Fluent's
hidden = ["vignette", "grain"]
seen = ["collections", "export", "scopes", "history", "temperature", "exposure", "…"]
toolbar = ["import", "export", "undo", "redo", "flexible-space", "cursors"]   # decision 92
second_panel = { on = true, tabs = ["photos", "history"] }   # decision 121, planned
main_controls_first = true              # decision 152

[[tabs]]
id = "photos"

[[tabs]]
id = "skin"
title = "Skin"
icon = "adjust"

[[tabs]]
id = "history"

[pinned]
skin = ["scopes"]

[order]
photos = ["collections", "export"]
skin = ["white_balance", "exposure", "colour_balance"]
history = ["history"]

[floating]                              # decision 83, Phase 3
scopes = "skin"

[layout]
tools_panel = "right"                   # left | right
browser = "bottom"                      # left | right | bottom
```

- **`version`,** the file format's own, independent of `settings.toml`'s, migrated as `settings.toml` is.
  - A newer version's file is read for what this build knows and never overwritten. A person may still move its tools for the session. The first move in it this run says so once, in one line over the Tools panel's sections, "A newer Apertrust saved this layout, so changes to it won't be kept". It is not a dialog. (Import Workspace… refuses such a file, in an alert, rather than add one that could be neither renamed nor deleted.)
  - A file that is not TOML is set aside as `<id>.toml.bak`, with a warning. The built-in's defaults then apply, or a person's own is not listed.
- **`name`:** a person's own workspace's name, as written, the same in every language; its id where it has none. A built-in's name is its message, `workspace-complete` and `workspace-essentials`, translated: neither its bundled file nor a changed copy writes a `name`, and one written there is never shown.
- **`tabs`,** an array of tables in order, each `id`, `title` and `icon`:
  - a tab id a build knows, a tab of a built-in workspace's (Complete's and Essentials', `photos`, `history` among them), takes its title from Fluent by its id (`tab-<id>`). It takes its icon from that built-in's file, so its words follow the language. A `title` or `icon` written for it overrides them. A built-in's bundled file writes the id and the icon, never a title. The copy the app writes names an icon only where it differs from the bundled file's, so a later build's new icon reaches it.
  - A person's own tab has the `title` written, the same in every language. Its icon is given by name, one of `apertrust-ui`'s icons as a toolbar item's is (92). With no title its id shows. With no icon or an unknown one it gets Lucide's `square`.
  - `hidden` is reserved, the Hidden tab's id. At most 12 of the file's tabs show, `panel-tab-1` to `panel-tab-12` choosing them by position; a tab past them is not shown, with a warning, and stays in the file. Such a tab counts as absent: the tools only it holds are in no tab, so they show in the Hidden tab and Find Tool… reaches them, without being written into `hidden`, and a new tool is never placed there. The Hidden tab is not one of them: shown, it comes after them, a thirteenth at most, chosen by its own `panel-tab-hidden`. A workspace whose file lists no tab is refused, with a warning: a built-in's defaults apply, or a person's own is not listed.
- **`second_panel`** (planned, [0121](0121-a-second-tools-panel.md)): `on`, with false or absent being off, and `tabs`, the tabs the second Tools panel holds while on, or held last while off, by id. An id the workspace does not show is skipped and kept. Absent, it holds the Photos and History tabs the first time it is turned on. Complete's and Essentials' bundled files write none.
- **`main_controls_first`** (built, [0152](0152-main-controls-first.md); nothing in the Tools panel uses it yet): `true` or `false`, absent being off, so the file's `version` does not change, written back wherever the file is written. Essentials' bundled file writes it on and Complete's off, and both are fixed: Customise Workspace's toggle is disabled for a built-in, and a built-in reads its bundled value whatever a changed copy says. A new workspace starts with it off, a duplicate keeps it, and Export Workspace… and Import Workspace… carry it.
- **`[layout]`**: the panels' positions, every key optional ([The panels' positions](#the-panels-positions)).
- **`[pinned]` and `[order]`,** keyed by tab id, each a list of tool ids, top first: a tab's pinned tools and the rest (83). A list for a tab id `tabs` lacks is skipped and kept.
- **`hidden`,** the tools the workspace hides; **`seen`,** every tool the build that wrote the file knew, so a new build's new tool is told from one hidden.
- **Written whole** (built in step 4), through the safe write, on a thread of its own. It is written once the layout has stood still for a second after any change, a drop included. It is also written at once when another workspace is chosen and on exit, as settings are.

  The file is read as the app starts. Each write reads it again first. Where it changed on disk since, the person's change is applied to it as it is then, so a hand edit made meanwhile is kept.

  - A tool id or tab id this build does not know keeps its place. A list for a tab the file no longer lists is never changed.
  - A move between tabs is skipped where the tab it left no longer holds the tool and another tab shown does, so no tool is in two tabs. Where the edit hid it, the move is applied, placing it once.
  - Remove Tool still hides a tool wherever a hand edit put it.
  - A write that fails, or finds the file listing no tab for a moment, is tried again with the next move, at the next switch and on exit.
  - A file a newer Apertrust wrote after this one read it is left as it is. The app treats the workspace as a newer build's from then on, saying so in its one line at once.
  - A file damaged since it was read is set aside and written from the last write, or a built-in's bundled file. A write that fails is then tried again with its moves.
  - A person's own file set aside before its first write this run has neither a last write nor a bundled file. Its moves are kept until a valid file is put back at its path. They are then taken at the next switch of workspace, the next move or on exit.
  - A built-in's file deleted by hand while the app runs is written from its bundled file with the moves not yet written, as if it had never been written.

  The file is written in `toml`'s pretty form, one list item a line. A comment written in it by hand does not survive a write. Opening and closing the app writes nothing.

  A file a person adds by hand while the app runs is read at the next start. A workspace the visual editor makes (Phase 3) is registered at once, its `workspace-<id>` made then, so it can be chosen without a restart.

### The layout shown

Worked out when the workspace is read and after each change, never per frame (83):

1. Each tab takes its `pinned` and `order` lists. An id in both stays pinned, and one twice in a list keeps its first place. An id the build does not know or a tool of the Import sheet's ([0086](0086-import-in-a-window-of-the-dialog-host.md)) is skipped and kept.
2. A tool `hidden` names is in no tab, whatever the lists say, but Export; where a hand-edited file also lists it in `[floating]`, `hidden` wins and the floating record is dropped at the next write.
3. **A new tool,** one of the Tools panel's that neither `seen`, `hidden` nor any tab's lists name, goes into each tab shown whose id is one of its default tabs, if the workspace has one. It is placed after its nearest preceding neighbour in that tab's default list (83's rule). Otherwise it is hidden. Its default tabs are the workspace's own defaults for a built-in, and Complete's for a person's own. So a tool new in Adjust joins any workspace with a tab `adjust`. Scopes, new in several tabs, goes into each.
4. **A tool in no tab** after these steps, that `seen` names, is hidden as if `hidden` named it, and written there at the next write: a hand edit that drops a tool from every list hides it. A floating section is never hidden this way: it stays floating, and docks at its default place where the tab it left no longer holds it (83). A tool only a tab past the twelfth holds is shown in the Hidden tab but not written into `hidden`.
5. **Export** is never hidden: `hidden` naming it is ignored. If it is in no tab shown, or in none but one past the twelfth, it goes to the end of the Photos tab's scrolling list where the Photos tab is among the tabs shown. Otherwise it goes to the end of the first tab shown that holds tools, else of the first tab, as the other fallbacks go. So Ctrl+E always reaches it.

With no file, a built-in workspace is its defaults. A person's own needs only `tabs` and its lists: a tool it names nowhere, in `seen`, `hidden` or a tab's lists, is new and goes by step 3.

### The panels' positions

Built ([#425](https://github.com/apertrust/apertrust/issues/425)). **Switching workspace puts the panels where the workspace says,** from its `[layout]`. It holds positions only; the panels' sizes stay app-wide.

- **Its keys:** `tools_panel`, the Tools panel's side, `left` or `right`, and `browser`, the Browser's position, `left`, `right` or `bottom`. An unknown value is skipped with a warning, as another key's is.
- **The built-ins' files write their own layout:** Complete and Essentials the Tools panel at the right and the Browser at the left; the Photos workspace (Phase 3) the Browser at the bottom.
- **A key left out** takes the app-wide setting of the same meaning, `tools_panel.position` or `browser.position`, which stays the default for a workspace that says nothing. A hand-written workspace without `[layout]` lays the window out as before. Nothing moves an app-wide value into a workspace's file.
- **A change made in the window** writes its key into the current workspace's file: Position ▸ in the Tools panel's ⋮, View › Tools Panel Position, View › Browser Position or the browser bar's options menu. It follows the file's write rules ([The workspace's file](#the-workspaces-file)): written whole a second after the last change, at once on switching and on exit, never over a newer build's file. These changes no longer write `tools_panel.position` and `browser.position`. Dragging an edge still writes the app-wide width, columns or rows.
- **`--conf`** still sets `tools_panel.position` and `browser.position` for the run, over every workspace's layout, the items that change them drawn disabled, the Browser's position items among them.
- **Restore Defaults** acts on a built-in workspace alone and brings its positions back with its tabs, by deleting its file. It is disabled for a person's own workspace, which has no defaults and is never deleted or reset by it, and for a file a newer Apertrust wrote.
- **In the Customise Workspace window,** two rows at the foot of its left column, each a `Segmented` of icons, the chosen segment's icon its `-filled` variant, its name in the tooltip and accessible name: **Tools panel,** Left (`tools-panel-left`) and Right (`tools-panel-right`); **Browser,** Left (`browser-left`), Right (`browser-right`) and Bottom (`browser-bottom`). They edit the workspace the window edits, as its tabs are: set in the draft, written once at Done into its `[layout]`, dropped by Cancel and Esc, put back by Restore Defaults. A row `--conf` sets is drawn disabled, "Set by --conf for this run". Sizes are not in the window, nor in the workspace.

### Invariants

Held by the operations and unit-tested:
- a tool at most once in a tab, `pinned` and `order` never sharing an id;
- every tool of the Tools panel in a tab of the workspace or hidden in it, never both;
- Export in a tab of every workspace;
- no import tool in any tab, in the Hidden tab or in search;
- a section drawn in one place a frame.

83's invariant that every tool is in a tab of the Complete workspace is gone.

### Hidden tools and the Hidden tab

- **The Hidden tab** is computed, not kept: the workspace's hidden tools, processing tools in pipeline order, first at the top, as the Complete workspace's Raw lists them, then utilities in its order. Its id is `hidden`, its title Hidden (`tab-hidden`), its icon Lucide's `eye-off`. Nothing in it is pinned or reordered.
- **Show Hidden Tools,** a checked item, `tools-panel-show-hidden`, app-wide in `settings.toml` (`tools_panel.show_hidden`, off), shows it last in the tabs and chooses it; unchecked, it goes, and the tab shown before it is shown again. Shown with nothing hidden, it says "No hidden tools in this workspace." It is chosen by a click, by `panel-tab-hidden` and from Tools Panel Tab's list, after the twelve tabs a file may show, so it never pushes one out.
- **A tool is moved out** to a tab by ⋯ › Show Tool in Tab ▸ or a drop on a tab's icon, which takes it out of `hidden`. A drop on the Hidden tab's icon, or ⋯ › Remove Tool, hides a tool.
- **The dot.** While a hidden processing tool changes the photo and the Hidden tab is not shown, a dot, `accent` and 6 points as the Toolbar's Import… carries ([0085](0085-import-in-folder-mode.md)), sits at the top end of the Tools panel's ⋮. A tool changes the photo in one of three cases ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)):
  - it is on, for a tool darktable leaves off (decision 32);
  - any of its controls is off the value the photo's default steps give it, for one that is not switched;
  - it is off, for one on by default.

  Utilities never change the photo. The ⋮ button's tooltip, and Show Hidden Tools' tip in its menu, say "Hidden tools change this photo: Exposure, Vignetting". Screen readers hear it as ⋮'s description, and once, politely, as it appears. Choosing Show Hidden Tools shows the Hidden tab and chooses it.
- **What reveals a tool reveals a hidden one** in the Hidden tab, shown for the moment while Show Hidden Tools is off: View › Collections (L) where Collections is hidden, History's Shift-click on a hidden tool's step. Ctrl+E has Export, never hidden.

### Finding a tool

- **Find Tool… is a capability, not a tool:** a registry action, `find-tool`, on Ctrl+Shift+F (Cmd+Shift+F on a Mac), and a temporary state of the Tools panel. It has no `ToolDefinition` and no section, is never in a tab and is never hidden. It opens from its key, the tab bar's menu and the Tools panel's ⋮.
- **Opening:** the tab bar's row becomes the search field, in the same place and at the tab bar's height, with tab names or without (56 points with them, 36 without). The focus is in it, with a search icon at its start and ✕ at its end. The tabs are gone while it shows, so their keys and Tools Panel Tab's items do nothing. The tab shown's sections, the pinned ones too, give way to the results.
- **An empty field** shows no list: a hint, centred in `text_secondary`, "Type a tool's name."
- **The results** are the tools' own sections, closed, their headers as everywhere (↺, presets, ⋯). After the title, in `text_secondary`, where it lives: its tab's name, or `eye-off` and Hidden. Opening one gives the real tool, usable there, sending what it sends in a tab; a hidden one's ⋯ holds Show Tool in Tab ▸. Every tool of the Tools panel can be found, hidden ones included, each once, a tool in several tabs (Scopes) named by the first; never an import tool.
- **Matching,** case- and accent-insensitive, and the order, best first:
  1. tools whose name in the interface's language starts with the text;
  2. tools whose name has a word starting with it;
  3. tools matched by their British English name, their darktable module's name or one of darktable's aliases for it, as darktable's search matches them (`dt_iop_get_localized_name`, `dt_iop_get_localized_aliases`), each tool's `.search` attribute in Fluent from darktable's own strings and translations.

  Within each group, processing tools in pipeline order, then utilities. Nothing in a result is highlighted, since a synonym, not the name, may be what matched.
- **Nothing matches:** the hint's place says "No tool matches "…"." with the text typed.
- **Keys:** typing filters at once; ↓ from the field goes to the first result's header, ↑ and ↓ move between the results' headers; Return opens or closes the focused result, and Return in the field opens the first. Esc closes search at once and brings back the tab shown before, with its sections as they were; Esc in an open list or a value field inside a result closes only that. Ctrl+Shift+F again, or ✕, closes it too. Search stays open while a tool found there is used, so a change made there needs no step back.
- **A hidden tool used from search stays hidden;** the dot says whether it changes the photo.
- **A floating tool** (Phase 3) is listed as its header alone, marked Floating; choosing it brings its floating panel to the front, so no section is drawn twice.
- **Screen readers:** the field is a search box named "Find a tool"; after each keystroke a polite live region says how many tools match ("3 tools"); each result's description says where it lives, "in Adjust" or "hidden".
- **Ctrl+Shift+F** is Find Tool's, which nothing else uses. Ctrl+F is kept for View › Search Photos…, planned, searching photos being the more important search, and stays unassigned until it is built.

### The tab bar's menu

- **`Place::TabBar`,** a place of the app's alone (91). A right-click anywhere on the tab bar, on a tab's icon or its empty end, opens it. So do Shift+F10 and the Menu key on a focused tab. A right-click on the Tools panel's empty space under a tab's last tool also opens it, for the tab shown, so both places offer the same items. A right-click on a tool's header or its rows opens nothing there (91). Built, holding Add Tool ▸, Expand All Tools and Collapse All Tools until the rest join them.
- **Its items:** Find Tool…, Show Hidden Tools, Workspace ▸, ending in Restore Defaults, a line and Customise Workspace… (in this menu both planned, step 5; Customise Workspace… is built in View › Workspace and the Tools panel's ⋮); then Add Tool ▸, a line, Expand All Tools and Collapse All Tools, Reset Tab and Processing Order (83). Opened on a tab's icon, Add Tool ▸, Expand All Tools, Collapse All Tools, Reset Tab and Processing Order act on that tab, elsewhere on the tab shown; Reset Tab and Processing Order are disabled on the Hidden tab, and Reset Tab on a tab of a person's own, which has no defaults; Processing Order, which only sorts a tab's processing tools, works there.
- **Add Tool ▸** (built) lists every tool of the Tools panel the tab does not hold, never an import tool.
  - Under a heading in `text_secondary` for each tab holding them, the first holding one, in the tabs' order, come the tools there in Find Tool…'s order: processing tools in pipeline order, then utilities.
  - Then under Hidden come the hidden ones, in the same order.

  Choosing one runs its `section-move-to-tab-<n>` with the tab as its target. ⋯'s Move Tool to Tab ▸ does the same for a tool in another tab, and Show Tool in Tab ▸ for a hidden one. It is the same workspace change, out of `hidden` for a hidden tool, placed as a drop on the tab's icon places it (83), with no action id of its own.

  The tab is then shown, where it was opened on another tab's icon too, and the tool's section opens and scrolls into view. It is drawn disabled with nothing to list, its tooltip "Every tool is in this tab already", and is not offered on the Hidden tab. A tab still to come opens no menu.
- **Expand All Tools and Collapse All Tools** (built) are registry actions, `expand-all-tools` and `collapse-all-tools`, with no default keys, in the tab bar's menu after a line and in ⋮ after Add Tool ▸. They open or close every tool's section in the tab, processing tools and utilities, pinned ones too. The tab is the one the menu opened on, else the tab shown, the Hidden tab included. While Find Tool… is open they act on the tools it lists, for the search alone, and other tabs' sections keep their state.

  Expand All Tools ignores Open one processing tool at a time (`tools_panel.single_tool`), since it asks for every section open. Collapse All Tools turns off the picker of every tool it closes, as the tool's own close does (104).

  Each is drawn disabled where the tab has nothing to do, "Every tool in this tab is open" or "Every tool in this tab is closed". Their tooltips say "Expand every tool in this tab" and "Collapse every tool in this tab".
- **Workspace ▸** lists every workspace, Complete, Essentials, then a person's own by name, the current one checked. Each runs `workspace-<id>`, an action made as the app starts from the workspaces it reads, as tools' actions are (91), with no default keys. Settings keep a key by that id. After the workspaces and Restore Defaults (planned, step 5) come a line, then **Customise Workspace…** (`customise-workspace`), last. It opens the visual editor (Customise Workspace, below). It is enabled while `--conf` sets `workspace`, which stops switching, never editing. It is disabled under a modal dialog.
- **Restore Defaults** (planned, step 5: the menu item and its `restore-workspace` action; the visual editor's own Restore Defaults button is built, below). It is the item of Workspace ▸ before the line and Customise Workspace…, in View › Workspace and the Tools panel's ⋮ (`restore-workspace`, its full name "Restore the workspace's defaults" for the keys' list, screen readers and its tooltip). It acts on the current workspace alone: it deletes a built-in's file and applies its defaults.

  It is disabled in three cases:
  - for a built-in with no file;
  - for a file a newer build wrote, which this build never overwrites or removes;
  - for a person's own workspace, which has no defaults and is never deleted or reset. Its tooltip says "Your own workspace has no defaults".

  Its words name what comes back, and never what is lost, so it never reads as removing a workspace.
- **The Tools panel's ⋮** holds the same items, so none needs a right-click, then its own: Show Tab Names and Dock All Floating Panels (Phase 3); Customise Workspace… is in its Workspace ▸.

### ⋯ on a tool

The layout's items, last in ⋯ in `LAYOUT` (91), for a tool and a utility alike. Their words carry "Tool", so each reads on its own in the keymap and a list of shortcuts.

| Item | Does | Disabled when |
| --- | --- | --- |
| Pin Tool, or Unpin Tool | To the end of the tab's pinned list, or the top of its scrolling list | none |
| Move Tool Up, Move Tool Down | One place in its list, the tab's pinned list or its scrolling one, as Alt+↑ and Alt+↓ | Move Tool Up first in its list, Move Tool Down last, each saying so: "Exposure is already at the top" |
| Move Tool to Tab ▸ each tab by name | As a drop on its icon (83) | The tab it is in, one already holding it, a tab still to come (as Detail before its first tool); a tab the person emptied takes one |
| Remove Tool | Takes it out of every tab of the workspace into `hidden`, so it is hidden: its edit stays and it is still processed | Export, with "Export stays in every workspace"; a floating section, until it docks (83) |
| Show Tool in Tab ▸ each tab by name, for a hidden tool, alone in place of the four above | Moves it there, out of `hidden` | A tab still to come |
| Float, or Dock (planned, Phase 3) | Floats it near the Tools panel's top, or returns it to the place it left (83) | none |
| Position ▸ Top Left, Top Right, Bottom Left, Bottom Right, on a floating panel (planned, Phase 3) | Moves the panel to that corner (83) | none |

- **Remove Tool** takes the tool out of the workspace's tabs, never out of the edit. Its tooltip says so: "Takes Exposure out of this workspace's tabs. Its edit stays; Show Hidden Tools shows it." Show Tool in Tab ▸, or a drag from the Hidden tab to a tab's icon (step 7), brings it back. Taking a tool out of the edit is deleting an instance, which is layers' ([0034](0034-layers-masked-tool-instances-in-a-fixed-order.md)), not this menu's.
- **A hidden tool** has nothing in a tab to pin, move or remove, so its ⋯'s layout items are Show Tool in Tab ▸ alone.
- **A workspace a newer Apertrust wrote:** the layout actions built still work for the session but are not saved. The first move in it this run says once, in one line over the Tools panel's sections, that a newer Apertrust saved the layout so changes to it won't be kept, as its file is never written (The workspace's file).
- **Reordering within a tab is in ⋯:** Move Tool Up and Move Tool Down, as well as dragging the header (step 7). Also Alt+↑ and Alt+↓ on a focused header, and screen readers' Move Tool Up and Move Tool Down (83). These are the single-pointer alternative to a drag that WCAG 2.2's 2.5.7, Dragging Movements, asks for. So every layout move has a menu route: within a tab, between tabs, pinning and hiding. Each moves the tool one place in its own list, never across the band between the pinned list and the scrolling one, which Pin Tool and Unpin Tool cross. Not shown for a hidden tool, nor for a floating one (Phase 3).
- **Keys:** on a focused header Alt+↑ and Alt+↓ (Option on a Mac), 83's, Alt alone, since Alt+Shift with the arrows moves a floating panel. **The focus** after a move follows 83's rule:
  - a tool moved to another tab gives the focus to that tab's icon, or to » where the tab is folded under it;
  - a tool hidden gives it to the next header in its tab, else the one before, else the tab's icon, or ⋮ where the tab, left empty, is drawn disabled;
  - a tool pinned or unpinned keeps it, on its header in its new list.

  A tool moved out of the tab shown is no longer the one with the focus, so a key bound to a layout action later in the frame acts on nothing.

  These are the registry's actions, with no default keys, each on the tool whose header has the focus. Their ids are 83's, each `section-` and so never one of the generated `tool-<tool>-<action>`. Their words are the same in ⋯, the keymap and screen readers' actions:

  | Id | Words | Acts |
  | --- | --- | --- |
  | `section-pin` | Pin Tool, or Unpin Tool | Pins or unpins it in its tab |
  | `section-move-up`, `section-move-down` | Move Tool Up, Move Tool Down | One place in its list, as Alt+↑ and Alt+↓ |
  | `section-move-to-tab-1` to `-12` | In ⋯ each tab's name under Move Tool to Tab ▸, or Show Tool in Tab ▸ for a hidden tool; in the keymap Move Tool to Tab 1 to 12 | Moves it to that tab, out of `hidden` for a hidden tool |
  | `section-hide` | Remove Tool | Takes it out of every tab into `hidden` |
  | `section-show` | Show Tool in Tab | Moves a hidden tool to its first default tab among the tabs shown, else the first tab shown that holds tools, never a tab past the twelfth; for keys and screen readers |
  | `section-float`, `section-dock` (Phase 3) | Float, Dock | 83's |

  `section-hide` keeps its id: it names what the action does to the workspace's file, its `hidden`, and "remove" in an id would read as deleting an instance, which layers will need.
- **Screen readers:** the header gains, in the AccessKit tree, the custom actions Move Tool Up, Move Tool Down, Pin Tool or Unpin Tool, and Remove Tool or Show Tool in Tab. A polite live region says what happened ("Exposure moved to 3 of 12 in Adjust", "Exposure pinned in Adjust", "Vignetting hidden", "Vignetting shown in Effects"), in every language's messages. The custom actions are in the AccessKit tree, offered only where they can do something and never under a modal dialog. But AccessKit 0.25's platform adapters do not pass custom actions to VoiceOver, NVDA or Orca. So they reach screen readers once the adapters do. Meanwhile Alt+↑ and Alt+↓ and ⋯ serve a screen reader's user.
- **Layout moves are not edits:** no step in the history, never undone by Undo (83); none reaches the session.

### Switching

View › Workspace ▸ and the tab bar's menu's Workspace ▸. A switch changes the Tools panel and the Toolbar: the Viewer, the selection, the keys and what they act on stay. The tab shown is the one last shown in that workspace; a section's open state is the same in every workspace.

### Where the rest is kept

- **`settings.toml`** keeps:
  - `workspace`, the current one's id (`complete` by default; an id with no workspace opens Complete with a warning, kept until another is chosen);
  - `tools_panel.show_hidden`;
  - the positions' app-wide defaults, `tools_panel.position` and `browser.position`, which a workspace's `[layout]` overrides key by key and the window never writes;
  - the Tools panel's width and the Browser's columns and rows;
  - as now, the sections' open state and the collapsible groups, `[edit.sections]` and `[edit.groups]`, the same in every workspace.

  83's `[workspaces.<id>]` tables are not in it: none is built, so nothing migrates.
- **`state.toml`** keeps the tab last shown in each workspace, `[tab]` keyed by workspace id (`complete = "adjust"`). Planned, it also keeps the tab last shown in its second Tools panel, `[second_tab]` ([0121](0121-a-second-tools-panel.md)). It sits beside the recents, since it changes with every tab chosen and is state, not a setting. `settings.toml`'s `edit.tab` stays in the schema. It is read only where `state.toml` holds no tab for Complete, for its move there, and never written, as `library.recent_folders` moved. It stays in the file as an earlier build wrote it. Neither file's version rises.

### When

Phase 2, in this order, each step one pull request usable on its own:

1. **The workspace model** (built): `workspaces/<id>.toml` as above (tabs with id, title and icon; pinned and order per tab; hidden; seen; version), Complete built in, its file `data/workspaces/complete.toml`, a person's own workspaces defined by writing a file; `settings.toml`'s `workspace`; the tab last shown in `state.toml`. The workspace's file is read, never written: nothing in this step changes a layout.
2. **Switching** (built): View › Workspace, and Essentials built in, `data/workspaces/essentials.toml`. The workspaces are read once as the app starts, each `workspace-<id>` made then. A switch works out the layout from what was read, with no file read. Until step 3, a tool a workspace leaves out of every tab, Essentials' or a person's own, is reached in one of two ways. One is switching to a workspace that shows it. Complete's shipped lists place every tool, though a person's changed `complete.toml` may hide it too. The other is editing the file.
3. **Hidden tools** (built):
  - a tool in no tab;
  - the Hidden tab with Show Hidden Tools;
  - Show Hidden Tools in the Tools panel's ⋮, so every hidden tool can be reached from this step on;
  - the dot on ⋮ while a hidden tool changes the photo;
  - `panel-tab-hidden` in View › Tools Panel Tab;
  - View › Collections and History's Shift-click revealing a hidden tool in the Hidden tab.
4. **⋯'s layout items** (built): Pin Tool or Unpin Tool, Move Tool to Tab ▸ and Remove Tool, and for a hidden tool Show Tool in Tab ▸ alone, so a hidden tool comes back before dragging exists; Alt+↑ and Alt+↓ on a focused header and the registry's `section-*` actions, which with ⋯ are the routes a person has today. Also in this step are screen readers' custom actions (83's), Move Tool Up and Move Tool Down among them, in the AccessKit tree and reaching screen readers once AccessKit's platform adapters pass custom actions on. Writing the workspace's file, as below, makes this the first step that changes a layout. Move Tool Up and Move Tool Down in ⋯, the single-pointer route for reordering within a tab.
5. **The tab bar's menu,** on a right-click, on the Tools panel's empty space under a tab's last tool too, and in ⋮ beside step 3's Show Hidden Tools. It holds Find Tool…, Show Hidden Tools, Workspace ▸, Add Tool ▸, Reset Tab and Processing Order. Workspace ▸ is the app's own submenu, as Background ▸ is, listing every workspace as View › Workspace does. Decision 91's limit of eight is for a tool's declared submenus. Workspace ▸ ends in Restore Defaults (planned), deleting a built-in workspace's file, a line and Customise Workspace… (built).

  Built: the menu with Add Tool ▸, Expand All Tools and Collapse All Tools, on the tab bar, its keys and the empty space, and the same three in ⋮. Workspace ▸ is in ⋮ already, built ahead of this step. The step adds it to the right-click menu.
6. **Search** (built): Find Tool… (Ctrl+Shift+F), the field in the tabs' place, the tabs disabled, the list empty until typing, hidden tools found too, Esc back to the tab.
7. **Dragging a header,** as 83 designs it: reorder, pin by a drop in the pinned area, move to another tab through its icon.

**Each workspace's panel positions** (built, [#425](https://github.com/apertrust/apertrust/issues/425)), one pull request on step 4's file writing: `[layout]` read and written, the panels placed on switching, the position changes routed to the workspace, and the Customise Workspace window's two rows.

Phase 3:

- **Floating panels,** 83's step 5.
- **The rest of the visual editor for workspaces:** a tab's removal. Its window is built (Customise Workspace, below). It has a tab's icon, chosen in it from 40 (the seven the built-in tabs use and 33 Lucide icons the app uses nowhere else, in a grid popup; [gui.md](../gui.md#customise-workspace)). It also has the ⋯ menu's New Workspace…, Duplicate Workspace…, Rename…, Delete…, Import Workspace… and Export Workspace…. A workspace of one's own is made, copied, renamed, deleted, imported from a file and exported to one there alone, with no item in View › Workspace or the tab bar's menu.
- **The Photos workspace** for culling (37; [gui.md](../gui.md#workspaces)).
- **Each workspace's own toolbar** (92), kept in the workspace's file: the list, the overflow with the window's minimum width, the labels and its menu built.

## Options considered

- **Reset Workspace,** as the item was first named: read as able to delete or empty any workspace, a person's own included. **Restore** alone does not say what comes back; **Restore Original Workspace** says it at twice the length; **Restore Original Workspaces,** every built-in at once, acts on more than the workspace in front of the person. Restore Defaults inside Workspace ▸ takes its meaning from the submenu, its full name saying it elsewhere.
**Where workspaces are kept:**

- **In `settings.toml`, under `[workspaces.<id>]`** (83's plan): a person's own workspace whole among the app's settings, hard to copy or share, every new key permanent unless migrated, and the file's version tied to the layout's. A file per workspace is copied, shared and deleted as a file, and versioned alone.
- **As presets,** darktable's module group presets in `data.db`: a whole copy kept as one string, which never gains a later release's modules, so a person's preset loses each new tool to search. A file of its own, with `seen`, places a new tool in its default tab.
- **A built-in's file holding only what changed,** each tab's lists written only once they change, as 83 had. Each build's reordered defaults would reach the tabs nobody changed. The cost is a file that reads as neither the workspace nor its difference, and `seen` written for every tab shown. Written whole, the file is the workspace; Workspace ▸'s Restore Defaults brings the defaults back.
- **The tab last shown in the workspace's file:** a write at every tab chosen, to a file a person may share. `state.toml` already keeps what changes as the app is used.

**Where the panels' positions are kept:**

- **The positions app-wide in `settings.toml`,** the same in every workspace, as suiting a screen or a person rather than a task. But where the panels sit is the task, culling and editing wanting opposite places. Each switch would leave the panels where the last task put them, to be moved back by hand.
- **The sizes per workspace too,** the Tools panel's width and the Browser's columns and rows. A size suits a screen, not a task, and a workspace made on a large screen would open too wide on a small one. The position is what the task changes.
- **Only in the workspace, with no app-wide default:** a hand-written workspace would need every key; a key left out taking the app-wide setting keeps every file without `[layout]` working as before.

**Hidden tools:**

- **Every tool in a tab of the Complete workspace** (83): no way to clear it of the tools a person never uses, short of a workspace of their own.
- **Hidden derived from the lists alone,** with no `hidden`: a hand edit that drops a tool by mistake could not be told from one meant, and the file would not say what it hides. Both are kept: `hidden` for what is meant, `seen` for what is new.
- **A new tool always hidden in a changed workspace,** as darktable's presets leave a new module in no group: a new build's tool would vanish from everyone's Complete workspace after one change. Placed by its default tab, it shows where the workspace's tabs expect it, and hidden only where the workspace has none.
- **A new tool at the end of the first tab,** where none of its default tabs is in the workspace (83): it clutters a tab the person chose; the Hidden tab and the dot say it is there.
- **The Hidden tab always shown:** a tab for what the person chose not to see; Show Hidden Tools and the dot reach it when it matters.
- **Show Hidden Tools per workspace, or for the run only:** it suits the person, as Tab Names does, and a switch should not make a tab appear or go; kept app-wide.

**Search:**

- **darktable's always-shown search box:** a row of the panel for a task of a moment, beside the tabs it filters.
- **Results filtering the tab shown:** a tool in another tab or hidden is the one most worth finding.
- **The tool shown in its tab on Esc,** or the Hidden tab shown when a hidden tool was used: Esc should give back what the person had; the dot says whether a hidden tool changed the photo.
- **Results in one fixed order,** processing order alone: the tool whose name starts with the text would sit among the rest; names first, then words, then darktable's, puts the likely one at the top.
- **Find Tool… as a utility with a section of its own:** a tool that edits nothing and shows only other tools would have a place in a tab, a header and a way to be hidden. A search needs none of these.
- **Find Tool… on Ctrl+F,** Search Photos… taking another key: Ctrl+F is the key everyone knows for finding, and searching photos is the more important search, so it keeps Ctrl+F.
- **A Tools panel scope for Ctrl+F,** finding a tool with the focus in the panel and photos elsewhere: one key meaning two things by where the focus is, against one scope for the view (37).

**⋯'s layout items:**

- **Only Pin Tool or Unpin Tool in ⋯, the rest by dragging:** moving a tool to another tab and hiding it would need a drag. That is out of reach of the keyboard and screen readers and of a person who has not found the drag. A hidden tool could not come back before step 7.
- **Remove Tool resetting the tool and turning it off:** a layout item that changes the photo, against display order only (83), and an edit lost to tidying a tab. Reset is already ⋯'s first item, and taking a tool out of the edit is deleting an instance, layers' ([0034](0034-layers-masked-tool-instances-in-a-fixed-order.md)).
- **`section-remove` for Remove Tool's id:** "remove" in an id reads as deleting an instance; `section-hide` names what it does to the file.

**Customise Workspace** (built; [gui.md](../gui.md#customise-workspace)): the visual editor for workspaces, a modal dialog of the host (41) opened by Workspace ▸'s last item, `customise-workspace`.

- **The window:** the window holds these parts:
  - the Workspace choice;
  - the tabs, each with a grip, its icon, its name and the number of its tools, the Hidden tab among them, and Add Tab, at most 12;
  - the tab chosen's Name and tools, each with a grip, a pin button and a remove button (Export's disabled), and Add Tool;
  - Restore Defaults, enabled for a built-in with a file that is not a newer build's, which puts the bundled layout in the draft;
  - Cancel and Done.

  The window is 700 points wide and as tall as the Settings dialog. Every part is a component of it or the app's tree row.
- **Main controls first** (built, [0152](0152-main-controls-first.md)): a toggle row under the Workspace choice, its tooltip "Each tool shows its main controls first; More shows the rest.", set in the draft and written at Done, disabled for a built-in workspace with its tooltip saying why.
- **What it changes:** it uses three kinds of move:
  - one `Move::Arrange` for the tabs (their order, names and the layout they show);
  - `Move::Add` and `Move::Remove` for a tool in a tab, a tool in several tabs allowed;
  - the layout's own moves for pinning, ordering and showing a hidden tool.

  So the rules of where a tool may go are the layout's alone.
- **When:** nothing is written until Done. Done writes the workspace once through its writer, the file's tabs now written from the layout. After Restore Defaults with nothing changed since, Done instead deletes the built-in workspace's file through the writer (`Move::Restore`, ordered after the moves pending, so a later write does not bring it back). It never deletes a newer build's or a person's own file. The workspace follows its bundled file again. The Tools panel's and the Browser's places are app-wide, so the window does not set them: View › Tools Panel Position and Browser Position keep them. Cancel, Escape and closing drop the draft.

## Consequences

- **Decision 83** keeps its layout operations, display order only, its drag, its ⋯ and its floating panels; its storage, `hidden`, new-tool placement, invariants, Customise Workspace and plan are this record's. **Decision 38**'s lists are the built-in workspaces' defaults and its "search may come later" is Find Tool…. **Decision 37**'s workspace is this one. **Decision 90**'s Export is never hidden. **Decision 91** gains the app's place `TabBar`. **Decision 92**'s `toolbar` list is kept in the workspace's file. **Decision 121**'s second Tools panel sits opposite the workspace's Tools panel.
- `data/workspaces/`: the built-in workspaces' files, `complete.toml` and `essentials.toml`, embedded by the app, each with its line in `data/README.md` and a test holding it to its lists, Complete's decision 38's, and to the invariants.
- `crates/app`:
  - `workspaces.rs` (the model, the file's reading and writing, resolving, the operations);
  - the tabs drawn by id through one dispatcher, `panel-tab-1` to `-12`;
  - `workspace-<id>` and the new actions with their messages in four languages;
  - the Hidden tab, the dot, the search field and list;
  - `Place::TabBar`.
- `apertrust-ui`: the search field in the tab bar's place, `eye-off`, `square`, the dot on an icon button (as the Toolbar's).
- `data/workspaces/complete.toml` and `essentials.toml` gain their `[layout]`, and `crates/app` reads and writes it, places the panels on switching, routes the position changes to the workspace rather than `Settings`.
- `data/settings.schema.toml`: `workspace`, `tools_panel.show_hidden`, `edit.tab` read only for its move; `state.toml`'s `[tab]`.
- Fluent: `tab-hidden`, `workspace-complete`, `workspace-essentials`, Find Tool's and the layout items' words, each tool's `.search` with darktable's names and aliases.
- The Colour picker, hidden by default ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)), is a tool in no tab of the Complete workspace: in the Hidden tab and found by search until its tab is decided.
- The agent kit's `ui-conventions` and `desktop-architecture` skills: a tool's ⋯ with Pin Tool, Move Tool Up and Move Tool Down, Move Tool to Tab ▸ and Remove Tool, the Hidden tab, the workspace's file.
