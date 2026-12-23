# 0091. Context menus: places, and tools' items as actions

## Context

A right-click menu helps in a few common places: the photo, a thumbnail, and later a History step, a layer or a job's row. Tools want to add items there, History's Reset first, and whatever belongs to a tool should stay in that tool's code. Three things constrain how:

- `apertrust-tools` has no egui and no app types ([0028](0028-tools-bound-to-operations.md)).
- The Mac's native menus run nothing and answer with the id chosen ([0040](0040-popup-menus-native-on-the-mac-drawn-elsewhere.md)).
- Every command a person can give is an action of the registry, so that its keys, its menu items and its buttons agree ([0036](0036-the-design-system.md)).

A tool's section already has its own buttons: reset, presets and options (⋯). A slider's right-click is darktable's fine control ([0042](0042-numbers-shown-typed-and-stored.md)).

## Decision

**Context menus open only in named places, and tools add items to them as data.** Every item is a registry action, the app builds every menu, and no tool runs code in a menu.

**The places.** `Place`, in `apertrust-tools`, names the places open to tools' items and no other: `Photo`, `Thumbnail` and `Options`. A tool's or a utility's item can name no other place, since its type has none. The app's own list is `menus::Place`: `Open(apertrust_tools::Place)` for those three, and one variant for each place of the app's alone, added with its place's menu, `Surround` first.

- Open to tools' items: `Photo` (the photo in the Viewer), `Thumbnail` (a Browser cell, and a cell in Photo when several photos show), and `Options` (a tool's own ⋯, in its own section only).
- The app's alone, each built with its feature:
  - the surround, `Place::Surround` (built: View › Background's items);
  - the browser bar (built: Show Labels, Position ▸);
  - Collections' folder rows (built);
  - the Browser's empty area, `Place::Browser` (built: Select All, Select None, a separator, then the browser bar's options, read from the list the browser bar builds its own from);
  - a History step, `Place::Step` (built): Go to Step, Show Tool, Compress up to Here and Truncate after Here;
  - the jobs window's rows, `Place::Job` (built): Cancel, Show in Folder and Copy Error;
  - the Tools panel's tab bar, `Place::TabBar`, on a tab's icon or its empty end, and the Tools panel's empty space under a tab's last tool: Find Tool…, Show Hidden Tools, Workspace ▸, Add Tool ▸, Reset Tab, Processing Order and Workspace ▸'s Restore Defaults, the same items in the Tools panel's ⋮ ([0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md); built with Add Tool ▸ alone, the rest planned);
  - a layer (Phase 4), the scopes.
- Another place opens to tools' items only by a decision of its own, which adds it to `apertrust-tools`' `Place`.
- The Toolbar, `Toolbar`, is the app's alone. A right-click anywhere on it, on an item or its empty areas, opens the toolbar menu, built ([0092](0092-the-toolbar.md)). The system's window menu stays on the system's own key and on the menu button's right-click ([0039](0039-one-top-bar-native-menus-on-the-mac-one-menu-button-elsewhere.md)).

**A tool takes no right-click.**

- Its header, its body and its controls open no context menu.
- Its presets come from the header's presets button.
- Its own menu is the header's options button, ⋯, a pull-down from that button.
- Shift+F10 and the Menu key on a focused header open nothing; Tab reaches ⋯.
- A control keeps its own gesture, which is never a menu: a slider's right-click opens darktable's fine control (42), and a picker button's takes an area ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)).
- A tool's cursor on the photo may keep a right-click of its own, an exception to this rule and to the photo's menu. While a structure cursor of Rotate and Perspective is chosen, a right-click on the photo, or a long press on touch, resets that cursor's lines to their starting positions. Crop's cursor is to reset its frame the same way ([0107](0107-packed-lines-one-line-row-with-end-items.md), rule 7; planned).
- The rows of a list a tool shows are items of their own and may have a menu, as a place does: Collections' folders, the Keywords list ([0073](0073-the-photos-tabs-tools-browse-first-filters-in-folder-mode.md)), History's steps and layers. The Colour picker's stored samples keep darktable's right-click load and store (79).

**Every item is an action** of the registry (36). So it can be given keys, it is in the menu bar or its tool too, it is enabled and checked from the state, and the native menu only reports which was chosen.

- A tool's own actions are registry actions, generated as the app starts from every tool's definition. There is one for each `Action` end item of its rows, and a menu's items stand in their button's place (`actions::tool_actions`, [0107](0107-packed-lines-one-line-row-with-end-items.md)). Planned, one for each of its variants. Each action:
  - they are made once into the shell's `actions::Registry` after the static `ACTIONS`, and every lookup by id finds them (`Registry::action`, `named`, `all`): the keymap, the keys settings keep, the context menus and the Mac's menus;
  - its id is `tool-<tool>-<action>`, under which settings keep its keys;
  - its words are the action's full name, `tool-<tool>-action-<action>-full`;
  - its default keys are its tool's default shortcuts on it, Crop's flip on X ([0098](0098-actions-and-shortcuts-after-darktable.md)), and it works in the view's scope;
  - it is available while the photo takes edits (live, not open for viewing only), on the main window, with no modal dialog over it;
  - it is available only while its tool's own availability rule allows it, as the mirror reports it with the changes pending shown, so it and its button never disagree ([0107](0107-packed-lines-one-line-row-with-end-items.md)); planned, its variants too;
  - one that runs, a button's, runs as pressing the button does: `Intent::ToolAction`, then `Change::Action` on the tool's values the mirror holds, `ProcessingTool::action`, and one `SetControls` of the controls it writes, one change and one history step;
  - an unported one (`ActionEnd::unported`), drawn disabled until what it runs is built, is listed and never runs.
- A utility's items are the registry actions it already has, as History's Reset is `reset`.

**Tools declare their items as data.** Every item, a tool's, a utility's or the app's, is a `MenuItem { place: Place, section: Section, order: u32, entry: MenuEntry }`, so the app's items and the tools' are placed by one rule.

- `MenuEntry::Action(id)` is one action. `MenuEntry::Submenu { title, actions }` is a submenu of actions, one level deep: `title` a message id, `actions` at least one, each once, in order. A submenu counts as one item towards its place's limit. A submenu a tool declares holds at most eight actions (`MOST_IN_SUBMENU`), which `check_menus` checks. The app's own submenus are not bound by it. They are built from what the app lists: Background ▸, Workspace ▸, and a tool's ⋯'s Move Tool to Tab ▸ and Show Tool in Tab ▸ with up to twelve tabs ([0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md)).
- A processing tool: `ToolDefinition::menus: &'static [MenuItem]` in its `ProcessingDefinition`, each action one of the tool's own, a submenu's children included.
- A utility: `ToolDefinition::menus` in its `UtilityDefinition`, in `utility::UTILITIES`, each action the registry action that runs it.
- Both are one field, `ToolDefinition::menus`, of the parent every tool's definition embeds ([0093](0093-one-tool-model-processing-tools-and-utility-tools.md)). Built with the shared ⋯ (step 93.3), its items at `Place::Options` are the tool's ⋯, before the layout's, History's Compress History, Truncate History, Create a Style… and Discard History… among them, Truncate History an item of its own.
- The app: `menus::APP_ITEMS`, each action a registry action's id.
- **Background ▸** is the app's `Submenu { title: "menu-background", actions: [View › Background's ids] }`, and an app test keeps its actions equal to the menu bar's `menus::BACKGROUND`, in its order.
- A submenu's children follow the item rules below: each hidden or shown disabled as an item is, and none shows its keys. A submenu left with no child shown is hidden.
- **`section`** says which section of the menu an item is in. `Section` is a set of named constants, in `apertrust-tools` and shared by the app and the tools, whose value sets the section's place in a menu, 1000 apart: `Section::EDIT` 1000, `EXPORT` 2000, `VIEW` 3000, `HISTORY` 4000, and `LAYOUT` 9000 for ⋯'s layout items, last.
  - A tool's or a utility's item takes a section from `EDIT` up to, not including, `LAYOUT`, a named one or a value of its own. Below `EDIT` and from `LAYOUT` up are the app's. So its items fall between the app's editing items and the layout's, which stay last.
  - In `EDIT`, order 100 is Reset's, the app's in ⋯ and History's on the photo and a thumbnail, so a tool's or a utility's item there takes order 200 or more and Reset stays first.
  - `check_section` holds a tool's items to both rules, refusing the section (`DefinitionError::MenuSection`) or the order (`MenuOrder`); an app test holds the utilities to the same, History's Reset alone at `(EDIT, 100)`. The app's own items are exempt.
- **`order`** places an item within its section, 100 apart (100, 200, 300 and on), lower first.
- The gaps leave room to put an item between two others without renumbering them.
- A tool with nothing to add declares nothing.
- `ProcessingDefinition::check` refuses these through `check_menus`:
  - an item that names none of the tool's actions (`UnknownMenuAction`);
  - an action listed twice in one place, a submenu's children included (`DuplicateMenuItem`);
  - a submenu of no action or of more than eight (`SubmenuItems`);
  - more than two items in one place among `Photo` and `Thumbnail`, or more than four in `Options` (`MenuItems`).

  It checks the section rules through `check_section`. An app test holds the utilities' items to the same limits and to actions the registry declares, each in the menu bar on every platform.
- A picker is no item: a picker cursor turns its tool's picker on, and a click or drag on the photo is that picker's ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md)). While a picker is on, the photo's right-click is the picker's, resetting an area, and its menu does not open.

**How a menu is built.** The app builds every menu, `menus::context(place, target)`, from the app's items for the place and the items tools and utilities add. The surround's is View › Background's items alone, read from `menus::BACKGROUND`.

1. Every item for the place, the app's and those tools add, is sorted by `(section, order)`.
2. A separator falls wherever `section` changes. A section with no item shown, empty or all hidden, leaves no line.
3. A test fails on two items with the same `(section, order)` in one menu, whoever declares them. It builds each menu as it would show: the photo's and a thumbnail's, with every tool's and utility's items for the place, and each tool's and utility's ⋯, the app's items with that one's own. Two tools may use the same `(section, order)` in their own ⋯, which never show together.
4. In the photo's and a thumbnail's menus, an item whose action cannot run on the target is hidden, as macOS's context menus hide what does not apply, whatever stops it. One that waits only for the photo to become live, as a photo just made active does, is shown disabled, since it runs in a moment. ⋯ is a pull-down from a button, and is no context menu. It keeps the pull-down's rule: an item that cannot run is drawn disabled with its tip, as Move Tool to Tab ▸ draws the tab a tool is in (83, [0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md)).
5. A submenu goes one level deep. The photo's and a thumbnail's menus show no keys, as macOS's context menus show none.
6. A test holds the photo's menu and a thumbnail's, with every item of every tool shown, to at most 16 items, a submenu counting as one, its own children held to eight (`MOST_IN_SUBMENU`). An item that would pass that needs a decision.
7. An item added to the photo's or a thumbnail's menu is something people see, so its tool's page lists it.

**What an item acts on**, `Target`:

- On the photo: the active photo, with the point under the pointer in the photo's coordinates as pickers take them (79), or no point when the menu opens from the keys. An action that needs a point is hidden without one. Export… there is File › Export…'s: it reveals the Export tool, whose button exports the selection, and its words say how many.
- On a thumbnail: the selection, which always holds its photo. Opening its menu, by a right-click or from the keys on its focused cell, opens its photo first unless it is the active one ([0037](0037-one-view-the-photos-tab.md)): a photo in the selection keeps it, one outside it is selected alone. So Reset, which acts on the active photo alone, acts on the photo the menu was opened on, and while several photos are selected it is hidden, as any item that acts on one photo alone is. Export… stays shown with several selected, saying how many ("Export 12 Photos…"); it reveals the Export tool, whose button exports the selection.
- In ⋯: its tool.
- On the surround and the Browser's empty area: the app.

**Opening.**

- A right-click opens a menu, and so does a Control-click on the Mac. On a focused element, Shift+F10, the Menu key and AccessKit's ShowContextMenu open it too (`components::context_menu`).
- It opens at the pointer, or under the element from the keys: native on the Mac, drawn elsewhere (40). In Touch mode a long press on touch and pen opens it. This is the first step of the long press's ordered rule, before a control's own secondary gesture and then its tooltip ([0094](0094-one-interface-standard-and-touch-modes.md)). A tool's header, which opens none, shows its tooltip.
- While a picker is on, the photo's right-click is the picker's (79). While a structure cursor is chosen, it is that cursor's (107, planned). Later it is a mask's while one is being drawn. The photo's menu opens only when nothing on the photo takes the right-click.
- The photo is no focus stop in Phase 2, so its menu has no key. Every item in it is in the menu bar too.

**While a menu is open** (`context_popup`):

- **A drawn menu opened while its photo waits** to go live, as a thumbnail's does on the photo it has just made active, shows the items that wait disabled. Once the photo is live it is rebuilt in place, at the same anchor and with the same opener, so they are enabled without the menu reopening.
- **The photo's and a thumbnail's act on the photo asked for as they opened.** Another photo may become the one asked for while a menu is open, by a drop, Open… or an open asked for earlier. Then the menu is dismissed, taking no answer, so it never acts on a photo other than its own.
- **The Mac's native menu is modal:** nothing changes while it is open, and it keeps what it opened with until it closes.

**Every item is reachable without a right-click:** in the menu bar, in its tool's section or ⋯, in the Tools panel's ⋮ for the tab bar's, or by its keys. A right-click menu is a shortcut and never the only way. A tool's action has its row or button by construction, and a test holds every utility's item to a menu bar item.

**The places' items now:**

| Place | The app's items | Tools' items | The menu reads |
| --- | --- | --- | --- |
| The photo | Export… (`EXPORT`, 100); Background ▸ (`VIEW`, 100); Show in Finder joining once folder mode can reveal a photo | History's Reset (`EDIT`, 100); Orientation's Orientation ▸ (`VIEW`, 200), its four buttons: rotate 90° anticlockwise, rotate 90° clockwise, flip horizontally and flip vertically | Reset, a separator, Export…, a separator, Background ▸, Orientation ▸ |
| A thumbnail | Export… (`EXPORT`, 100); Show in Folder once built | History's Reset (`EDIT`, 100), hidden while several photos are selected, since it acts on one photo | Reset, a separator, Export… |
| ⋯ | Reset, then Copy Settings and Paste Settings with Copy and Apply Parts (Phase 3), in `EDIT`; the layout's items ([0083](0083-the-side-panels-layout-dragged-and-floating.md), [0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md): Pin Tool or Unpin Tool, Move Tool to Tab ▸ and Remove Tool, or Show Tool in Tab ▸ alone for a hidden tool) in `LAYOUT` | The tool's own, in a section of its choosing between them; History's are Compress History, Truncate History, Create a Style… and Discard History…, each an item of its own ([0093](0093-one-tool-model-processing-tools-and-utility-tools.md)) | none |

Discard History… is in no context menu: it stays in Edit and History's ⋯ ([0078](0078-undo-redo-and-the-edits-history.md)).

**The first slice** is built:

- in `apertrust-tools`: `Place` (`Photo`, `Thumbnail`, `Options`), `Section`, `MenuItem`, `MenuEntry` with its submenus, `MOST_IN_SUBMENU`, `ToolDefinition::menus`, `check_menus` and `check_section` with their `DefinitionError`s; `UTILITIES` in a `utility` module, moved from `about`;
- in the app:
  - the generated `tool-<tool>-<action>` actions (`actions::tool_actions`), run through `Intent::ToolAction` and `tool_action`;
  - `menus::Place` with `Surround`, the surround's menu built by `menus::context` too;
  - `Target`, `menus::APP_ITEMS` and `menus::context(place, target)`;
  - the photo's right-click menu (`viewer_menu`), a picker on taking the right-click first, and a thumbnail's from the Browser's cell (`CellMenu`), both through `context_popup`, with its two behaviours while a menu is open;
- the items: History's Reset in both menus, and Orientation ▸ on the photo, after Background ▸, the first submenu a tool adds;
- the tests:
  - the limits and the section rules;
  - the menus' size;
  - a repeated `(section, order)` in one menu;
  - Background ▸ equal to View › Background;
  - every item reachable elsewhere;
  - the photo's and a thumbnail's menus as they read;
  - the generated actions' ids, words, availability and keys.

⋯ is built through `menus::context` (decision 93's step 93.3, `menus::options`). Its order is:
1. the app's items first: Reset where the tool has ↺, enabled and run as ↺ is, then Copy Settings and Paste Settings on a processing tool, drawn disabled with their tip until built;
2. each tool's declared items;
3. the layout's last.

The Browser's empty area has its menu too (`Place::Browser`). The other places come later.

## Options considered

- **A tool builds its menu with a callback.** That needs egui or app types in `apertrust-tools` (28). It cannot be shown as the Mac's native menu, which runs nothing (40). It gives its items no keys, no place in the menu bar and nothing a script sees.
- **The app hard-codes every place's items, and tools add none.** The simplest, but a tool's items would live in `menus.rs`, away from the tool.
- **Only the focused tool adds items to the photo's menu, or tools' items go under a Tools ▸ submenu.** Shorter menus, but an item moves with the focus or hides a level down. The limit per tool and the test of the whole menu keep it short instead.
- **A context menu on a tool's header or its controls.** The header already has its presets button and ⋯, and a slider's right-click is its fine control (42). A menu there would give one gesture two meanings on a tool.
- **The app's groups first, then one group per tool in pipeline order, then the utilities.** A tool's item could never sit beside the app's items it belongs with, as History's Reset beside Export… and the edit's other commands.
- **Submenus the app's alone.** A tool with a row of related buttons, as Orientation's four, would need an item each, past its limit of two, or leave some out. A submenu of its own actions keeps them together as one item.
- **A submenu naming a menu-bar submenu by its title's id,** its children read from it. One list for Background ▸, but no form a tool could use, since its actions are in no menu-bar submenu. Listing the children in the item, as a tool's are, with a test holding Background ▸ to View › Background, gives every submenu one form.
- **Every place in `apertrust-tools`' `Place`, a check refusing a tool's item in the app's.** A test would catch what the type rules out as it compiles, and the tools' crate would name places it never uses.
- **Tools' sections unbounded, or a sort that puts `LAYOUT` last whatever the values.** The first breaks "layout last"; the second hides a rule in the sort. A range below `LAYOUT` says it in the check.
- **A single weight number for each item, with bands of it for the separators.** One number would do, but the rule for where a separator falls would be hidden in its value. Two fields say it plainly: `section` for the line, `order` within it.
- **The words.** "Order", lower first, rather than "weight" or "priority", whose direction is ambiguous: a heavier item could sink or rise, and a higher priority could come first or last.

## Consequences

- `apertrust-tools`: `Place`, `Section`, `MenuItem`, `MenuEntry`, `MOST_IN_SUBMENU`, `ToolDefinition::menus`, `check_menus` and `check_section`. It also has the `DefinitionError`s for an item that names no action, one repeated, a submenu of none or too many, too many in a place, a section outside `EDIT` up to `LAYOUT` and an `EDIT` order under 200. `UTILITIES` is in a `utility` module.
- The app:
  - the generated tool actions in `actions.rs`, found by every lookup by id;
  - `menus::Place` and `Target`;
  - `menus::context(place, target)` for every context menu, the surround's included;
  - the photo's right-click in `viewer.rs`, and a thumbnail's from the Browser (`app/browser.rs`);
  - the app's own items as `MenuItem`s, `menus::APP_ITEMS`;
  - tests of the limits, of the menu's size, of a repeated `(section, order)` in one menu, of Background ▸ against View › Background, and of every item being reachable elsewhere.
- `apertrust-ui`: the Browser reports a cell's right-click and its menu keys, with the cell (`BrowserOutput::menu`), and its empty area's right-click, and the menu keys on the browser bar's Sort, Zoom or, in Touch mode, ⋯, as its own menu (`BrowserOutput::space_menu`). It still holds no tool types.
- The engine and the session protocol are unchanged: an item runs an action that already sends its command.
- Decision 92's tools' items on the toolbar are these generated actions.
- Decisions 83 and 86 no longer open anything on a right-click on a section's header.
- No item picks at the pointer: a picker cursor turns its tool's picker on at the area it holds, and a click or drag there is the live picker's ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md), [0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md)). So a tool's menu entries stay its own actions and submenus, and the photo's menu holds no "Set … from Here" item.
- Settled by [0107](0107-packed-lines-one-line-row-with-end-items.md): a processing tool's generated action is available by the tool's own pure rule, extended to its end items, as its button is, AgX's Set from above the first, unavailable while Reverse all is on.
