# 0121. A second Tools panel

## Context

The Tools panel holds every tab of the workspace on one side of the Viewer ([0038](0038-the-side-panels-tabs-by-editing-stage.md), [0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md)). On a large screen a person wants some of those tabs on the other side. The Photos and History tabs would sit on one side and the editing tabs on the other. darktable's darkroom does much the same: its utility modules are in the left panel and its processing modules in the right.

What constrains it:

- **Parts are named by their role,** never by where they sit or which matters more ([0095](0095-the-windows-parts-named-by-their-role.md)).
- **A workspace is the task's layout:** its tabs, their tools, the tools it hides and its toolbar, in its own file (96).
- **Every item is reachable without a drag or a right-click** ([0091](0091-context-menus-places-and-tools-items-as-actions.md); WCAG 2.2's 2.5.7, as 96 applies it).
- **A layout change is not an edit:** no history step, nothing in the sidecar ([0083](0083-the-side-panels-layout-dragged-and-floating.md)).
- **A section is drawn in one place a frame** (96's invariants).
- **The shell must give way in a narrow window,** down to the planned minimum of 500 points ([0039](0039-one-top-bar-native-menus-on-the-mac-one-menu-button-elsewhere.md)); Touch mode presents the same parts with its own layout adaptations ([0094](0094-one-interface-standard-and-touch-modes.md)).

## Decision

**An optional second Tools panel holds some of the workspace's tabs, on the side opposite the Tools panel.** What splits is tabs, with no split by kind of tool. Each tab shows in one panel or the other, and nothing forces processing tools on one side and utilities on the other. All of it is planned ([#985](https://github.com/apertrust/apertrust/issues/985)).

### What it is

- **The same kind of panel:** a tab bar with its ⋮, pinned sections over sections that scroll, the quiet scroll bar, an edge towards the Viewer that resizes it. Its tabs, tools and sections behave as in the Tools panel; a section moves to one of its tabs as to any tab.
- **Each tab in one panel.** The workspace keeps one order of its tabs; each panel shows its own tabs in that order. A tab moved across lands at its place in that order among the other panel's tabs.
- **Each panel has its own tab shown.** Choosing a tab in one leaves the other as it is.
- **The Hidden tab** is computed, never kept (96): it shows last in the Tools panel, and is never moved. The dot on ⋮ is the Tools panel's.

### Names

| Where | Words |
| --- | --- |
| Prose and labels | **the Tools panel** and **the second Tools panel**; neither says which matters more or where it sits |
| The toggle | **Second Tools Panel**, `second-tools-panel` |
| A tab's item | **Move to Other Panel**, `tab-move-to-other-panel` |
| Screen readers | the region **Second Tools panel**, its tab list "Second Tools panel tabs", its edge "Second Tools panel width" |
| Messages | `second-tools-panel`, `second-tools-panel-tabs`, `second-tools-panel-width`, `tab-move-to-other-panel`, in the four languages |

### Turning it on and off

**Second Tools Panel** is a checkable item, the action `second-tools-panel` with no default key, so a shortcut can be assigned. It is in two places:

- **View › Panels,** after Tools, with the other panels' items;
- **the tab bar's menu,** next to Move to Other Panel, in both panels' tab bars, and so in each panel's ⋮, which holds the same items.

Checked while it is on. It is drawn disabled where the workspace shows one tab ("This workspace has one tab"), and in Touch mode (below).

| Action | Does |
| --- | --- |
| Turned on, the first time in the workspace | It takes **the Photos tab and the History tab**, those of them the workspace shows, never every tab: in a workspace of those two alone, it takes History alone. A workspace with neither gives it its last tab |
| Turned on after that | It takes back the tabs it last held, skipping those the workspace no longer has; where the rest would empty the Tools panel, the one of them last in the workspace's order stays in the Tools panel; with none left, as the first time |
| Turned off | Its tabs return to the Tools panel, at the end of its tab bar, in their order; the split is remembered for the next time |

**The Tools panel always keeps at least one tab,** whichever way tabs leave it: the first turn-on, a remembered split restored, or Move to Other Panel (below). The second panel is never shown empty either.

### Move to Other Panel

The main way to split, an item of the tab bar's menu, on a right-click on a tab, or Shift+F10, the Menu key and AccessKit's ShowContextMenu on a focused tab; in ⋮ too.

- **It acts on** the tab whose icon the menu opened on; opened on the bar's empty end, the space under a tab's last tool, or ⋮, on the tab shown in that panel. The key, where one is assigned, acts on the tab shown in the panel holding the focus, else in the Tools panel.
- **With the second panel off,** it turns it on with that tab alone, on the side opposite the Tools panel, replacing the split remembered: the person asked for one tab. Second Tools Panel, in View › Panels and the tab bar's menu, is what brings back the tabs it last held.
- **With it on,** the tab moves across, to its place in the workspace's order among the other panel's tabs.
- **After the move,** the tab stays the one shown, now in the panel it joined; the panel it left shows the tab before it there, else its first. The focus goes to the tab's icon in its new panel, and a polite live region says "Photos moved to the second Tools panel" or "Photos moved to the Tools panel".
- **The second panel's last tab moved back closes it:** there is never an empty second panel. The panel is off, and that tab is what it last held.
- **The Tools panel's last tab:** the item is drawn disabled there, its tip "The Tools panel keeps at least one tab", by the rule above.
- **Dragging a tab onto the other panel's tab bar** is a second way, later, with no phase yet.

### Where it sits

- **Always opposite the workspace's Tools panel.** The workspace's layout names the Tools panel's side: its `[layout]`'s `tools_panel`, else the app-wide `tools_panel.position` ([0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md)). The second Tools panel takes the other side, so a switch of workspace may move both. View › Tools Panel Position and the Tools panel's ⋮'s Position ▸ move the Tools panel, and the second panel goes with it to the other side. The second panel's ⋮'s Position ▸ checks and sets its own side, and the Tools panel takes the other. Each writes the Tools panel's side into the current workspace's file.
- **The Browser in a column on its side:** each Tools panel takes the outer place at the window's edge, the Browser between it and the Viewer, as the Tools panel does today.
- **Its width** is its own, 240 to 600 points, 320 by default, kept app-wide in `settings.toml` as `tools_panel.second_width`, written once dragged, since a width suits a screen, not a task. Its edge has the Tools panel's edge's keys and double-click.
- **The two together never take more than half the window,** so the photo keeps the other half: a narrower window shows each narrower, in proportion to the widths kept and never under 240 points, without changing what is kept.

### A narrow window

- **Too narrow for both:** the two would need less than their 240 points each to stay within half the window. That is below about 960 points wide, more with the Browser in a column. They merge for the moment, by the rule the Tools panel follows today: the second panel's tabs show at the end of the Tools panel's tab bar, as while it is off. Nothing is written. Second Tools Panel stays checked, and Move to Other Panel is drawn disabled, "The window is too narrow for two Tools panels".
- **Wide enough again,** it splits as it was, each panel showing the tab it showed.
- **Nothing becomes unreachable:** every tab is in the one panel while merged.
- **When it applies:** the window's minimum is 960 by 600 pixels today. The fold comes at a larger interface size, or with the Browser in a column. Once the planned minimum of 500 points lands, it comes in any window ([0039](0039-one-top-bar-native-menus-on-the-mac-one-menu-button-elsewhere.md)).

### Keys and screen readers

- **F6** visits the regions in the order Toolbar, viewer bar, Viewer, Tools, Second Tools panel, Floating panels, Browser, whichever side each is on, so a person's keys never change with the layout. While the second panel is off or merged, F6 skips it.
- **Every part is reachable without a drag:** the toggle from View › Panels and the tab bar's menu, Move to Other Panel from a tab's menu by Shift+F10 and from ⋮, the edge by Tab and its keys.
- **The tab keys,** `panel-tab-1` to `panel-tab-12` (Ctrl+1 to Ctrl+5 the first five), and View › Tools Panel Tab follow the workspace's order of tabs, whichever panel holds the tab. So Ctrl+1 stays Photos in the Complete workspace however the panels are arranged, merged or split. A key chooses the tab in its panel and leaves the other panel as it is.
- **Actions on "the tab shown,"** Reset Tab, Processing Order, Add Tool ▸ from ⋮ and `tab-processing-order`, act on the tab shown in the panel whose menu ran them. For a key, they act in the panel holding the focus, else in the Tools panel.
- **Find Tool…** opens in the tab bar of the panel whose menu asked for it; its key, in the panel holding the focus, else in the Tools panel. Its results say each tool's tab, as now.
- **Revealing a tool,** by View › Collections (L), Export… (Ctrl+E), Add Tool ▸ or History's Shift-click, chooses the first tab holding it in the workspace's order, in whichever panel holds that tab. It leaves the other panel's tab as it is.

### A section in both panels

A section several tabs hold, as Scopes in the editing tabs, may be in the tab shown in each panel at once. It is drawn once, in the Tools panel's tab, and left out of the second panel's tab meanwhile, as a floating section is left out of its tab (83); choosing another tab in the Tools panel brings it back there.

### Kept per workspace

- **Whether it is on and which tabs it holds** are the workspace's, kept in its file as its tabs, their order and its hidden tools are (96):

  ```toml
  second_panel = { on = true, tabs = ["photos", "history"] }
  ```

  - `on`, false or absent, is off; `tabs` names the tabs it holds while on, or held last while off, each among the workspace's `[[tabs]]`; absent, the first time's Photos and History. An id the workspace does not show is skipped and kept, as any unknown id in the file is.
  - Written as every layout change is: whole, a second after the layout stands still, never for a file a newer build wrote (96).
- **Complete and Essentials ship with it off:** their bundled files write no `second_panel`. Workspace ▸'s Restore Defaults, deleting a built-in's file, turns it off.
- **`state.toml`** keeps the tab last shown in the second panel of each workspace, `[second_tab]` keyed by workspace id, beside `[tab]`.
- **A switch of workspace** shows that workspace's panels as it keeps them, the Tools panel's side from its layout (96); the widths are app-wide.

### Not an edit

Moving a tab and turning the panel on or off are layout changes: no session command, no history step, never undone by Undo, nothing in the sidecar. A script or an assistant sees nothing of it, as of every workspace (96).

### Touch mode

Touch mode shows one Tools panel only. The second panel's tabs show at the end of the Tools panel's, as while merged, and nothing is written. Second Tools Panel and Move to Other Panel are drawn disabled, "Touch mode shows one Tools panel".

### When

After decision 96's tab bar's menu (its step 5), in Phase 3 beside the floating panels, each step one pull request usable on its own (#985):

1. This record and the docs.
2. **The workspace model:** `second_panel` read and written with the workspace's file, the first time's tabs, each tab in one panel; nothing drawn yet.
3. **The panel drawn** on the side opposite the Tools panel, its tab bar, ⋮, width and edge, F6 and its name for screen readers; Second Tools Panel in View › Panels and the tab bar's menu, `second-tools-panel`, its words in the four languages.
4. **Move to Other Panel,** the last tab closing it; revealing a tool, Find Tool… and the actions on the tab shown finding their panel; a section shown in both drawn once.
5. **The narrow fold:** merged below the width for both, split again above it, nothing written.

## Options considered

- **Splitting by kind of tool,** a Tools panel and a Utilities panel, with processing tools on one side and utilities on the other. A workspace's tabs are already the unit a person arranges. A tab mixing both, as a person's own may, would have no side.
- **Primary and Secondary:** says which matters more, when either may hold the tabs a person uses most.
- **Left and Right:** stale when the panels change sides, against 95's names by role.
- **Kept app-wide,** not per workspace: the split suits the task, as the tabs do; Essentials, a few tabs, would split to no purpose.
- **Its tabs returned to their places in the workspace's order when it is turned off,** interleaved with the Tools panel's, they would scatter. At the end, together, they are where the person looks for them and in the order they had.
- **An empty second panel kept open** as a place to drop tabs: a panel of nothing, taking the photo's room; the toggle and Move to Other Panel bring it tabs.
- **The second panel hidden in a narrow window:** its tabs would be out of reach until the window widens; merged, every tab stays in the one panel.
- **A drag as the main way:** out of reach of the keyboard and of a person who has not found it; a menu item first, the drag later as a second way.
- **The toggle at the View menu's top level:** View's top level shows and sets what the Viewer and the Browser show; View › Panels already holds the window's panels' items, Tools among them, and stays as it is.
- **Free docking,** any section docked anywhere, at either side or edge of the window: a layout model of its own to learn, keep and restore. A section already moves to any tab and floats over the photo (83), and the tabs are what a person arranges.
- **The tab keys following the order shown,** the Tools panel's tabs then the second panel's. With the Photos and History tabs in the second panel, Photos, first in the Complete workspace, would move from Ctrl+1 to sixth, past the five keys. Ctrl+1 would then change meaning as the panel is turned on.
- **The panels trading sides** when the Tools panel's last tab is moved, so it shows where it was sent: a move that rearranges the whole window, where a disabled item with its tip says plainly why.
- **A fixed, larger width for the split,** as 1280 points: a second rule beside the half-window one the Tools panel already follows.
- **Move to Other Panel bringing back the remembered tabs too** when the panel is off: more than the person asked for; Second Tools Panel brings them back.
- **More than two panels, or a whole panel floating:** one more panel meets the need; a floating section already covers a tool over the photo (83).

## Consequences

- **`crates/app`:**
  - the layout model's second panel (`workspaces.rs`: `second_panel` read and written, each tab in one panel, the first time's tabs);
  - the shell drawing a second panel with its own tab bar, ⋮, `PanelEdge` and region;
  - the actions `second-tools-panel` and `tab-move-to-other-panel`, in View › Panels and the tab bar's menu;
  - F6's order;
  - the fold;
  - their messages in British and American English, Ukrainian and Polish.
- **`data/settings.schema.toml`:** `tools_panel.second_width`. **`state.toml`:** `[second_tab]`. **`data/workspaces/`:** no change; Complete and Essentials ship with it off.
- **Decision 96**'s workspace gains `second_panel`; **decision 95** names the second Tools panel; **decision 83**'s floating panels lie over neither Tools panel, F6 visiting them after both.
- **Docs:** [gui.md](../gui.md#the-second-tools-panel) describes it, with the shell's names and regions, View › Panels, the tab bar's menu, workspaces, the positions, F6, narrow windows and Touch mode; [settings.md](../settings.md) the width and `[second_tab]`; the roadmap's Phase 3 its steps.
- **The UI wireframe** gains boards for it, and the agent kit's `ui-conventions` skill the second Tools panel, once this lands.
- **A test** holds the invariants:
  - each tab of the workspace in one panel;
  - the Tools panel keeping at least one tab after a first turn-on, a remembered split restored and a move;
  - the second panel never shown empty;
  - a section drawn in one place a frame.
