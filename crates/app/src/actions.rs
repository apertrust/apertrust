// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.

//! The actions registry and the keyboard map (`docs/gui.md`, Keyboard and actions).
//!
//! Every action is declared once, in [`ACTIONS`]: its id, its name (a message id), its
//! default keys, its scope, when it can run and what it emits, a command for the engine's
//! session or an intent for the interface. The Toolbar's buttons, the Tools panel's tabs,
//! the sections' peeking and the tooltips all read it, and [`read`] turns the frame's keys
//! into actions before any widget is drawn; no widget handles a shortcut.
//!
//! **Scopes.** The focused widget keeps its own keys first (a slider its arrows, a text
//! field everything it types or edits with), then the view's actions, then the app's: the
//! narrowest wins. A key whose action can't run does nothing, even where a wider scope
//! binds it too.
//!
//! **Keys** match egui's logical key, so a shortcut follows the character printed on the
//! key: Ctrl+Z is the key labelled Z on a German keyboard too. A letter egui has no name
//! for, as every Cyrillic and Greek one, arrives as its physical key (egui-winit puts it in
//! the logical key's place), so Ctrl+Я on a Ukrainian keyboard is Ctrl+Z. On the number
//! row the digit comes first, since layouts disagree about the symbols on it: French AZERTY
//! types `'` on the 4 key, so Ctrl+4 arrives as Ctrl+' and is taken as Ctrl+4. Letters
//! under symbols are not read by their physical key, since Dvorak puts `'` where QWERTY has
//! Q and Ctrl+' must not quit. Ctrl is Cmd on macOS ([`Modifiers::COMMAND`]). Alt and
//! Shift must match, so Option letters on a Mac never fire a shortcut, but for an extra
//! Shift on a symbol that needs it on many layouts; a shortcut naming Shift exactly wins
//! over that allowance, so Ctrl++ on a US keyboard, which is Ctrl+Shift+=, zooms every
//! photo, and Ctrl+= one.
//!
//! **AltGr** is no modifier egui sees: winit drops Ctrl and Alt while it is held on Windows,
//! and on Linux it is a modifier of its own. So AltGr+E, which types ę on a Polish
//! keyboard, arrives as a plain E, since egui-winit does not report AltGr. A letter's shortcut is
//! therefore skipped when the same press typed something else: a Latin letter not its
//! own, as ę or ł, or no letter at all, as @ or €. A letter of another alphabet, as у on a
//! Ukrainian keyboard, is that key's own letter and still runs it.
//!
//! **The user's keys** come from settings (`settings`): [`Keymap::load`] puts them in
//! place of the defaults, refusing any that would clash, and [`Shortcut::text`] writes
//! them the same way on every platform.
//!
//! [`ACTIONS`]: registry::ACTIONS
//! [`Modifiers::COMMAND`]: eframe::egui::Modifiers::COMMAND

mod alt_alone;
mod dispatch;
mod focus;
mod intern;
mod keymap;
mod registry;
mod shortcut;

pub use alt_alone::AltAlone;
pub use dispatch::{Focus, field_keys, read, read_from_dialog};
pub use focus::{focusable, next_region, next_widget, set_viewer_bar, tab, viewer_focused};
pub use intern::intern;
pub use keymap::{Bound, Keymap, PLATFORMS, conflict};
pub(crate) use registry::declared;
#[cfg(test)]
pub use registry::{ACTIONS, SCALES, tool_actions};
pub use registry::{
    ALL_CLOSED, ALL_OPEN, Action, ICONS, NO_FILES, Registry, SET_BY_CONF, ask_files, browser_icon,
    files, grid_icon, help_runs, options_tip, panel_tip, show_as_tools, step_scale, tool_action,
    tool_action_bits, tools_panel_icon, why_unavailable, workspace,
};
pub use shortcut::{Binding, Platforms, Shortcut};

use apertrust_engine::session::Command;
use apertrust_tools::help::Topic;
use apertrust_ui::Background;
use apertrust_ui::components::{BrowserBarAction, ToolsPanelPosition};
use apertrust_ui::guides::{Guide, GuideFlip};

use crate::help::Feedback;
use crate::rating::Rate;
use crate::zoom::{Direction, ZoomStep};

/// An action's id, stable so that settings can keep the keys a user gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ActionId(pub &'static str);

/// An id hashes and compares as its text, so the registry finds an action by the text that
/// names it ([`Registry::named`]).
impl std::borrow::Borrow<str> for ActionId {
    fn borrow(&self) -> &str {
        self.0
    }
}

impl ActionId {
    pub const ABOUT: ActionId = ActionId("about");
    pub const CHECK_FOR_UPDATES: ActionId = ActionId("check-for-updates");
    /// Help › Apertrust Guide: the Guide's start page (decision 97).
    pub const GUIDE: ActionId = ActionId("guide");
    /// Help › Welcome…: the first-start assistant shown again in the start window, what is
    /// open closed first (decision 155; `welcome`).
    pub const WELCOME: ActionId = ActionId("welcome");
    /// Help › Get Sample Photos…: the sample photos opened, got first where they are not
    /// there (decision 129; `samples`).
    pub const SAMPLE_PHOTOS: ActionId = ActionId("get-sample-photos");
    /// Help, last in the browser bar's options, the Tools panel's ⋮ and the toolbar menu,
    /// each its own place's page of the Guide (decision 97).
    pub const HELP: ActionId = ActionId("help");
    /// The Toolbar's Learn: its panel of the Apertrust Guide's main places, opened or
    /// closed (decision 97; `learn`).
    pub const LEARN: ActionId = ActionId("learn");
    /// Help › Report a Bug…: the repository's bug form, in the system's browser.
    pub const REPORT_BUG: ActionId = ActionId("report-bug");
    /// Help › Suggest an Idea…: the repository's idea form, in the system's browser.
    pub const SUGGEST_IDEA: ActionId = ActionId("suggest-idea");
    /// Help › Show Log: the log window.
    pub const SHOW_LOG: ActionId = ActionId("show-log");
    /// View › Jobs: the jobs window.
    pub const SHOW_JOBS: ActionId = ActionId("show-jobs");
    /// A job's row's menu in the jobs window (decision 91): Cancel, `CancelJob` as the row's
    /// ✕ sends; Show in Folder, its first file written shown in the platform's file manager
    /// as the row's Show in Finder does; Copy Error, its failure copied as the row says it.
    /// Each acts on the job whose menu chose it ([`State::job`]).
    pub const JOB_CANCEL: ActionId = ActionId("job-cancel");
    pub const JOB_SHOW_IN_FOLDER: ActionId = ActionId("job-show-in-folder");
    pub const JOB_COPY_ERROR: ActionId = ActionId("job-copy-error");
    pub const SETTINGS: ActionId = ActionId("settings");
    /// Workspace ▸ › Customise Workspace…: the visual editor for workspaces (decision 96),
    /// the last item of the submenu View › Workspace and the Tools panel's ⋮ share.
    pub const CUSTOMISE_WORKSPACE: ActionId = ActionId("customise-workspace");
    pub const OPEN: ActionId = ActionId("open");
    pub const OPEN_FOLDER: ActionId = ActionId("open-folder");
    /// File › Open Recent's items by place, newest first, whatever they hold.
    pub const OPEN_RECENT: [ActionId; crate::recents::MOST] = [
        ActionId("open-recent-1"),
        ActionId("open-recent-2"),
        ActionId("open-recent-3"),
        ActionId("open-recent-4"),
        ActionId("open-recent-5"),
        ActionId("open-recent-6"),
        ActionId("open-recent-7"),
        ActionId("open-recent-8"),
        ActionId("open-recent-9"),
        ActionId("open-recent-10"),
    ];
    /// Open Recent's Clear Menu.
    pub const CLEAR_RECENT: ActionId = ActionId("clear-recent");
    pub const IMPORT: ActionId = ActionId("import");
    pub const EXPORT: ActionId = ActionId("export");
    pub const EXPORT_AGAIN: ActionId = ActionId("export-again");
    pub const RESET: ActionId = ActionId("reset");
    /// Edit › Discard History… and the History section's ⋯ item: asks, then
    /// `Command::DiscardHistory` (decision 78).
    pub const DISCARD_HISTORY: ActionId = ActionId("discard-history");
    /// The History section's ⋯ items (decision 93): Compress History, which asks first unless
    /// the History end is at the last step, then `Command::Compress`; `Command::Truncate`,
    /// and Create a Style…, its dialog (`styles`, decision 106).
    pub const COMPRESS_HISTORY: ActionId = ActionId("compress-history");
    pub const TRUNCATE_HISTORY: ActionId = ActionId("truncate-history");
    pub const CREATE_STYLE: ActionId = ActionId("create-style");
    /// The Scopes section's ⋯ item Show Clipping Marks: the graph's clipping marks on or off,
    /// kept as `scopes.clipping_marks` (decision 93).
    pub const SCOPES_CLIPPING_MARKS: ActionId = ActionId("scopes-clipping-marks");
    /// Edit › Save Edit as Style…: Create a Style…'s dialog, from the Edit menu.
    pub const SAVE_STYLE: ActionId = ActionId("save-style");
    /// A History step's menu (decision 91): Go to Step, `Command::GoTo` of the step; Show
    /// Tool, its tool's section revealed, as Shift-click on it does; Compress up to Here and
    /// Truncate after Here, `Command::Compress` and `Command::Truncate` with the step. Each
    /// acts on the step whose menu chose it ([`State::step`]).
    pub const STEP_GO_TO: ActionId = ActionId("history-step-go-to");
    pub const STEP_SHOW_TOOL: ActionId = ActionId("history-step-show-tool");
    pub const STEP_COMPRESS: ActionId = ActionId("history-step-compress");
    pub const STEP_TRUNCATE: ActionId = ActionId("history-step-truncate");
    pub const UNDO: ActionId = ActionId("undo");
    pub const REDO: ActionId = ActionId("redo");
    pub const COPY_EDIT: ActionId = ActionId("copy-edit");
    pub const APPLY_EDIT: ActionId = ActionId("apply-edit");
    pub const COPY_APPLY_PARTS: ActionId = ActionId("copy-apply-parts");
    /// The Select menu's items, darktable's select all, select none, invert selection and
    /// select untouched: the session's `SelectionCommand`s `All`, `Clear`, `Invert` and
    /// `Unedited` (decision 37; `selection::edit`).
    pub const SELECT_ALL: ActionId = ActionId("select-all");
    pub const SELECT_NONE: ActionId = ActionId("select-none");
    pub const INVERT_SELECTION: ActionId = ActionId("invert-selection");
    pub const SELECT_UNEDITED: ActionId = ActionId("select-unedited");
    /// Select › Previous Selection: the selection as it was before its last change, one
    /// level back (decision 90), sent as `SelectionCommand::Previous`.
    pub const PREVIOUS_SELECTION: ActionId = ActionId("previous-selection");
    pub const EDIT_VIEW: ActionId = ActionId("view-edit");
    /// View › Collections: the first tab holding Collections.
    pub const SHOW_COLLECTIONS: ActionId = ActionId("show-collections");
    /// The Tools panel's tabs by position, whatever the workspace puts in them: one for
    /// each tab a workspace shows, which a compile-time assert beside the app's
    /// `workspaces::MOST_TABS` holds them to (decision 96).
    pub const PANEL_TABS: [ActionId; 12] = [
        ActionId("panel-tab-1"),
        ActionId("panel-tab-2"),
        ActionId("panel-tab-3"),
        ActionId("panel-tab-4"),
        ActionId("panel-tab-5"),
        ActionId("panel-tab-6"),
        ActionId("panel-tab-7"),
        ActionId("panel-tab-8"),
        ActionId("panel-tab-9"),
        ActionId("panel-tab-10"),
        ActionId("panel-tab-11"),
        ActionId("panel-tab-12"),
    ];
    /// The Tools panel's Hidden tab, chosen while it shows, after the twelve (decision 96).
    pub const PANEL_TAB_HIDDEN: ActionId = ActionId("panel-tab-hidden");
    /// Find Tool…, in the Tools panel's ⋮: the tab bar becomes a search field and the tools
    /// found take the tab's place, or, open, the search closes (decision 96).
    pub const FIND_TOOL: ActionId = ActionId("find-tool");
    /// Show Hidden Tools, in the Tools panel's ⋮: the Hidden tab shown last and chosen, or
    /// taken away (decision 96).
    pub const SHOW_HIDDEN_TOOLS: ActionId = ActionId("tools-panel-show-hidden");
    /// Expand All Tools and Collapse All Tools, in the tab bar's menu and the Tools panel's
    /// ⋮: every section of the tab shown open, or closed (decision 96).
    pub const EXPAND_ALL_TOOLS: ActionId = ActionId("expand-all-tools");
    pub const COLLAPSE_ALL_TOOLS: ActionId = ActionId("collapse-all-tools");
    /// A section's layout (decisions 83 and 96), each acting on the section whose header has
    /// the focus, or in ⋯ on its own: Pin Tool or Unpin Tool, in ⋯.
    pub const SECTION_PIN: ActionId = ActionId("section-pin");
    /// Move Tool Up and Move Tool Down, one place in its list, as Alt+↑ and Alt+↓ on its
    /// header do; in no menu.
    pub const SECTION_MOVE_UP: ActionId = ActionId("section-move-up");
    pub const SECTION_MOVE_DOWN: ActionId = ActionId("section-move-down");
    /// Move Tool to Tab ▸'s items by the tab's position, or Show Tool in Tab ▸'s for a
    /// hidden tool, in ⋯.
    pub const SECTION_MOVE_TO_TAB: [ActionId; 12] = [
        ActionId("section-move-to-tab-1"),
        ActionId("section-move-to-tab-2"),
        ActionId("section-move-to-tab-3"),
        ActionId("section-move-to-tab-4"),
        ActionId("section-move-to-tab-5"),
        ActionId("section-move-to-tab-6"),
        ActionId("section-move-to-tab-7"),
        ActionId("section-move-to-tab-8"),
        ActionId("section-move-to-tab-9"),
        ActionId("section-move-to-tab-10"),
        ActionId("section-move-to-tab-11"),
        ActionId("section-move-to-tab-12"),
    ];
    /// Remove Tool, in ⋯: out of every tab into `hidden`, its edit staying.
    pub const SECTION_HIDE: ActionId = ActionId("section-hide");
    /// Show Tool in Tab, for keys and screen readers: a hidden tool to its first default tab
    /// shown.
    pub const SECTION_SHOW: ActionId = ActionId("section-show");
    /// A tool's ⋯'s Reset (decision 91): its header's ↺, run there by the header
    /// (`tool_panel::header::pressed`) and enabled as ↺ is, never by the registry, so no
    /// key runs it; a tool's reset from the keys is decision 98's.
    pub const SECTION_RESET: ActionId = ActionId("section-reset");
    /// A processing tool's ⋯'s Copy Settings and Paste Settings (decision 91), drawn
    /// disabled until they are built.
    pub const SECTION_COPY_SETTINGS: ActionId = ActionId("section-copy-settings");
    pub const SECTION_PASTE_SETTINGS: ActionId = ActionId("section-paste-settings");
    /// A tool's ⋯'s Help, last (decision 97): the Apertrust Guide's page of the tool whose
    /// header has the focus, or in ⋯ its own.
    pub const SECTION_HELP: ActionId = ActionId("section-help");
    pub const SCALE_UP: ActionId = ActionId("scale-up");
    pub const SCALE_DOWN: ActionId = ActionId("scale-down");
    pub const SCALE_RESET: ActionId = ActionId("scale-reset");
    /// View › Touch Mode: `interface.mode` switched between Touch and Standard (decision 94).
    pub const TOUCH_MODE: ActionId = ActionId("touch-mode");
    pub const NEXT_REGION: ActionId = ActionId("next-region");
    pub const PREVIOUS_REGION: ActionId = ActionId("previous-region");
    /// The menu button's menu, where the menus are drawn (decision 39).
    pub const MENU: ActionId = ActionId("menu");
    /// The Toolbar's words under its icons, on or off (decision 92), in View › Panels and
    /// the toolbar menu.
    pub const TOOLBAR_LABELS: ActionId = ActionId("toolbar-labels");
    /// Customise Toolbar…: the main window into the Toolbar's customise mode (decision 92).
    pub const CUSTOMISE_TOOLBAR: ActionId = ActionId("customise-toolbar");
    /// The customise menu's own (decision 92), available only while customising, with no
    /// default keys: the selected item one place along, taken out, and Done.
    pub const TOOLBAR_MOVE_LEFT: ActionId = ActionId("toolbar-move-left");
    pub const TOOLBAR_MOVE_RIGHT: ActionId = ActionId("toolbar-move-right");
    pub const TOOLBAR_REMOVE: ActionId = ActionId("toolbar-remove");
    pub const TOOLBAR_DONE: ActionId = ActionId("toolbar-done");
    /// Reset Toolbar: the workspace's file's `toolbar` list taken out, the Toolbar its
    /// build's default again (decision 92).
    pub const RESET_TOOLBAR: ActionId = ActionId("reset-toolbar");
    pub const FULL_SCREEN: ActionId = ActionId("full-screen");
    /// The Apertrust Guide's screenshot layout, hidden ([`Action::hidden`]): the window at
    /// 1280 × 800 points, centred, the Tools panel and the Browser as they start, the
    /// photo at Fit (`guide_layout`).
    pub const GUIDE_LAYOUT: ActionId = ActionId("guide-layout");
    /// File › Close: the folder or photo open.
    pub const CLOSE: ActionId = ActionId("close");
    /// File › Close Window, the Mac's alone: the key window, a dialog's or the main one.
    pub const CLOSE_WINDOW: ActionId = ActionId("close-window");
    pub const QUIT: ActionId = ActionId("quit");
    /// Quits as Quit does and starts the app again with what is open (decision 82):
    /// Settings' Restart now, in no menu yet.
    pub const RESTART: ActionId = ActionId("restart");
    pub const PEEK: ActionId = ActionId("peek");
    /// A held, darktable's force-pan (decision 104): a drag pans while it is down, whatever
    /// the cursor or photo mode.
    pub const PAN: ActionId = ActionId("pan");
    /// The cursors (decision 104): Select, chosen by Esc where nothing focused keeps it; a
    /// tool's are made as the app starts ([`Registry::new`]).
    pub const CURSOR_SELECT: ActionId = ActionId("cursor-select");
    pub const NEXT_PHOTO: ActionId = ActionId("next-photo");
    /// The rating's global actions (decision 110), owned by no tool, on every selected photo
    /// as one batch (decision 109): no stars to five, the reject, each colour label, red to
    /// purple, and Clear Labels (`rating`).
    pub const RATING: [ActionId; 6] = [
        ActionId("rating-0"),
        ActionId("rating-1"),
        ActionId("rating-2"),
        ActionId("rating-3"),
        ActionId("rating-4"),
        ActionId("rating-5"),
    ];
    pub const REJECT: ActionId = ActionId("reject");
    pub const LABEL: [ActionId; 5] = [
        ActionId("label-red"),
        ActionId("label-yellow"),
        ActionId("label-green"),
        ActionId("label-blue"),
        ActionId("label-purple"),
    ];
    pub const LABEL_CLEAR: ActionId = ActionId("label-clear");
    pub const PREVIOUS_PHOTO: ActionId = ActionId("previous-photo");
    /// The photo's zoom, View's items and the viewer bar's zoom menu's: in, out, Fit and
    /// 100%.
    pub const ZOOM_IN: ActionId = ActionId("zoom-in");
    pub const ZOOM_OUT: ActionId = ActionId("zoom-out");
    pub const ZOOM_FIT: ActionId = ActionId("zoom-fit");
    pub const ZOOM_100: ActionId = ActionId("zoom-100");
    /// The zoom menu's other scales, with no default keys.
    pub const ZOOM_SMALL: ActionId = ActionId("zoom-small");
    pub const ZOOM_FILL: ActionId = ActionId("zoom-fill");
    pub const ZOOM_50: ActionId = ActionId("zoom-50");
    pub const ZOOM_200: ActionId = ActionId("zoom-200");
    pub const ZOOM_400: ActionId = ActionId("zoom-400");
    pub const ZOOM_800: ActionId = ActionId("zoom-800");
    pub const ZOOM_1600: ActionId = ActionId("zoom-1600");
    /// The Shift forms, every photo shown together (Phase 3's cells); with one photo they
    /// do what the plain ones do.
    pub const ZOOM_IN_ALL: ActionId = ActionId("zoom-in-all");
    pub const ZOOM_OUT_ALL: ActionId = ActionId("zoom-out-all");
    pub const ZOOM_FIT_ALL: ActionId = ActionId("zoom-fit-all");
    pub const ZOOM_100_ALL: ActionId = ActionId("zoom-100-all");
    /// Alt with the arrows, Option on the Mac: a zoomed photo's view moved a fifth of the
    /// part shown, and with Shift a whole one (`docs/gui.md`, Panning), in no menu.
    pub const PAN_LEFT: ActionId = ActionId("pan-left");
    pub const PAN_RIGHT: ActionId = ActionId("pan-right");
    pub const PAN_UP: ActionId = ActionId("pan-up");
    pub const PAN_DOWN: ActionId = ActionId("pan-down");
    pub const PAN_PAGE_LEFT: ActionId = ActionId("pan-page-left");
    pub const PAN_PAGE_RIGHT: ActionId = ActionId("pan-page-right");
    pub const PAN_PAGE_UP: ActionId = ActionId("pan-page-up");
    pub const PAN_PAGE_DOWN: ActionId = ActionId("pan-page-down");
    /// The browser bar's Sort menu and View › Sort By: the key, then the direction.
    pub const SORT: [ActionId; 4] = [
        ActionId("sort-capture-time"),
        ActionId("sort-file-name"),
        ActionId("sort-edited"),
        ActionId("sort-rating"),
    ];
    pub const SORT_ASCENDING: ActionId = ActionId("sort-ascending");
    pub const SORT_DESCENDING: ActionId = ActionId("sort-descending");
    /// The browser bar's Zoom menu and View › Thumbnail Size, smallest first.
    pub const THUMBNAILS: [ActionId; 4] = [
        ActionId("thumbnails-small"),
        ActionId("thumbnails-medium"),
        ActionId("thumbnails-large"),
        ActionId("thumbnails-extra-large"),
    ];
    /// The browser bar's Labels and View › Show Labels: the thumbnails' captions.
    pub const SHOW_LABELS: ActionId = ActionId("show-labels");
    /// The Browser shown or hidden: the Toolbar's Browser and View › Panels › Browser
    /// (decision 37).
    pub const BROWSER: ActionId = ActionId("browser");
    /// Grid, the Browser covering the Viewer: the Toolbar's Grid and View › Grid
    /// (`docs/gui.md`, Grid).
    pub const BROWSER_GRID: ActionId = ActionId("browser-grid");
    /// The browser bar's options menu and View › Browser Position: left, right, bottom.
    pub const BROWSER_POSITION: [ActionId; 3] = [
        ActionId("browser-position-left"),
        ActionId("browser-position-right"),
        ActionId("browser-position-bottom"),
    ];
    /// The Tools panel shown or hidden: the Toolbar's Tools and View › Panels › Tools
    /// (`docs/gui.md`, Hiding the Tools panel).
    pub const TOOLS_PANEL: ActionId = ActionId("tools-panel");
    /// The Tools panel's ⋮ and View › Tools Panel Position: left, right.
    pub const TOOLS_PANEL_POSITION: [ActionId; 2] = [
        ActionId("tools-panel-position-left"),
        ActionId("tools-panel-position-right"),
    ];
    /// View › Background and the Viewer's right-click menu, black to white.
    pub const BACKGROUND: [ActionId; 6] = [
        ActionId("background-black"),
        ActionId("background-very-dark"),
        ActionId("background-dark"),
        ActionId("background-medium"),
        ActionId("background-light"),
        ActionId("background-white"),
    ];
    /// Clipping Warnings, J: all three of the photo's clipping overlays on, or all three
    /// off where all three are on (`docs/gui.md`, View).
    pub const CLIPPING: ActionId = ActionId("clipping");
    /// Each clipping overlay alone on or off, highlights and shadows as the Scopes' corner
    /// toggles turn them, out of gamut, which they have no toggle for, by this alone.
    pub const CLIPPING_HIGHLIGHTS: ActionId = ActionId("clipping-highlights");
    pub const CLIPPING_SHADOWS: ActionId = ActionId("clipping-shadows");
    pub const CLIPPING_GAMUT: ActionId = ActionId("clipping-gamut");
    /// The Toolbar's Auto adjust: the auto adjust of every checked tool that can run, as one
    /// change (decision 143; `docs/gui.md`, Auto adjust).
    pub const AUTO_ADJUST: ActionId = ActionId("auto-adjust");
    /// Guides, on or off: darktable's guide lines over the photo, the type and flip
    /// `guides.type` and `guides.flip` say (decision 92).
    pub const GUIDES: ActionId = ActionId("guides");
    /// View › Guides' types, darktable's ten in its order, each chosen and the guides
    /// turned on.
    pub const GUIDE_TYPES: [ActionId; 10] = [
        ActionId("guides-grid"),
        ActionId("guides-rules-of-thirds"),
        ActionId("guides-metering"),
        ActionId("guides-perspective"),
        ActionId("guides-diagonal-method"),
        ActionId("guides-harmonious-triangles"),
        ActionId("guides-golden-sections"),
        ActionId("guides-golden-spiral"),
        ActionId("guides-golden-spiral-sections"),
        ActionId("guides-golden-mean"),
    ];
    /// View › Guides › Flip's choices, darktable's four.
    pub const GUIDE_FLIPS: [ActionId; 4] = [
        ActionId("guides-flip-none"),
        ActionId("guides-flip-horizontally"),
        ActionId("guides-flip-vertically"),
        ActionId("guides-flip-both"),
    ];
}

/// The old views enum, from before the one view (decision 37), to become the
/// Viewer's layouts: only Edit is left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Edit,
}

/// Where an action's keys work: everywhere, or in one view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    App,
    View(View),
}

/// How a key runs its action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    /// Once per press.
    Press,
    /// On the press, and again while the key repeats.
    Repeat,
    /// For as long as the key is held.
    Hold,
}

/// What an action does.
// A command is far larger than an intent where a path is (a Windows `PathBuf`), but every
// action lives in the static [`ACTIONS`], where a `Box` cannot be built.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub enum Emit {
    /// A command for the engine's session.
    Command(Command),
    /// A change to the interface's own state, applied after the frame.
    Intent(Intent),
    /// Nothing yet: the action is listed so that its keys are kept and shown, and it is
    /// never available until it is built.
    Later,
}

/// A change to the interface's own state (`docs/gui.md`, A frame).
#[derive(Clone, Debug, PartialEq)]
pub enum Intent {
    About,
    /// Help › Check for Updates…: the version list looked up now, whatever `updates.check`
    /// says, and the answer told in an alert (decision 149; `update`).
    CheckForUpdates,
    /// Help: the Apertrust Guide's page of this topic, or its start page for none, opened
    /// in the system's browser, asked first unless its address was agreed to (decision 97;
    /// `help`).
    Help(Option<Topic>),
    /// Help › Report a Bug… or Suggest an Idea…: that issue form of the repository opened
    /// in the system's browser, asked first as Help asks (`help::Feedback`).
    Feedback(Feedback),
    /// Learn's panel of the Apertrust Guide's main places opened, or closed where it is
    /// open (decision 97; `learn`).
    Learn,
    /// Get Sample Photos…: Apertrust Sample Photos opened, asked first and got where it is
    /// not there (decision 129; `samples`).
    GetSamples,
    /// Help › Welcome…: what is open closed, the first-start assistant shown again in the
    /// start window, the settings as they are chosen (decision 155; `welcome`).
    Welcome,
    /// The log window, opened or brought to the front (`log_window`).
    ShowLog,
    /// The jobs window, opened or brought to the front as the spinner's click does, so it
    /// never closes itself (`jobs`).
    ShowJobs,
    Settings,
    /// The platform's open dialog, for one or more raws (`dialogs`).
    Open,
    /// The platform's folder dialog: the folder chosen is opened as the library's folder.
    OpenFolder,
    /// Open Recent's entry at this place, newest first, opened as Open Folder… opens one.
    OpenRecent(usize),
    /// Clear Menu: the recents emptied.
    ClearRecent,
    /// File › Close: what is open closed, its edit saved, and nothing open after it.
    Close,
    /// Import…: opens the Import window (decisions 86 and 113; `import`).
    Import,
    /// Export…: reveals the Export tool in the Photos tab (`export`).
    Export,
    /// The export with the settings as last kept, with no dialog (`export_again`).
    ExportAgain,
    /// Next Photo, or Previous Photo where false: the active photo moves through the
    /// selection, or the folder or the photos opened alone (`selection::step`).
    Step {
        next: bool,
    },
    /// A rating's action on the active photo (`rating`).
    Rate(Rate),
    /// Discard History, asked first unless the setting says not to (`alerts`).
    DiscardHistory,
    /// Compress History, asked first unless the History end is at the last step (`alerts`).
    CompressHistory,
    /// Create a Style…'s dialog, over the tools the active photo's edit touches (`styles`).
    CreateStyle,
    /// Copy Edit: the active photo's edit kept for the run, the Viewer saying so
    /// (`styles::Copied`).
    CopyEdit,
    /// Apply Edit: the edit copied applied to the active photo, or to every selected photo
    /// as one batch (`Command::ApplyEdit`).
    ApplyEdit,
    View(View),
    PanelTab(usize),
    /// The Hidden tab chosen, while it shows (decision 96).
    HiddenTab,
    /// Show Hidden Tools turned on, the Hidden tab shown last and chosen, or off, it gone
    /// and the tab shown before it shown again (decision 96).
    ShowHiddenTools,
    /// Expand All Tools: every section of the tab shown opened, for this run and the next
    /// (decision 96).
    ExpandAllTools,
    /// Collapse All Tools: every section of the tab shown closed, a closed tool's picker
    /// turned off as its own close turns it off.
    CollapseAllTools,
    /// Find Tool… opened, the search field in the tab bar's place, or closed, the tab shown
    /// before it as it was (decision 96).
    FindTool,
    /// View › Collections: the first tab holding Collections chosen, nothing where it is
    /// chosen.
    ShowCollections,
    ScaleUp,
    ScaleDown,
    ScaleReset,
    /// `interface.mode` switched between Touch and Standard, at once (decision 94).
    TouchMode,
    NextRegion,
    PreviousRegion,
    /// The menu button's menu, opened at its top, or closed where it is open.
    Menu,
    /// Toolbar Labels turned on or off, `toolbar.labels`, at once (decision 92).
    ToolbarLabels,
    /// The workspace's file's `toolbar` list taken out, the Toolbar its build's default
    /// again (decision 92); while customising, the draft made the default.
    ResetToolbar,
    /// Customise Workspace…: the visual editor for workspaces opened (decision 96).
    CustomiseWorkspace,
    /// The main window into the Toolbar's customise mode (decision 92).
    CustomiseToolbar,
    /// The customise mode's selected item one place to the start, or to the end; taken out;
    /// and Done, the draft written.
    ToolbarMoveLeft,
    ToolbarMoveRight,
    ToolbarRemove,
    ToolbarDone,
    FullScreen,
    /// The window and its panels set to the Apertrust Guide's screenshot layout
    /// (`guide_layout`).
    GuideLayout,
    /// The main window, which ends the app as Quit does; a dialog's own window is the
    /// app's to close (`run_action`, in the app's `main`).
    CloseWindow,
    Quit,
    /// Quit, then the app started again (`restart`): the app turns it into Quit as it runs
    /// it, having noted the restart, so the quit path's own runs of Quit keep it.
    Restart,
    /// Held, never applied: the sections read it ([`Keys::held`]) and peek.
    ///
    /// [`Keys::held`]: dispatch::Keys::held
    Peek,
    /// Held, never applied: A, read as [`Keys::held`], pans by a drag while it is down
    /// (decision 104).
    ///
    /// [`Keys::held`]: dispatch::Keys::held
    PanHeld,
    /// The cursor chosen, which decides what a press on the photo does (decision 104):
    /// its key, its face in the well or its line in its group's list.
    Cursor(crate::cursors::Cursor),
    /// The Browser's sort, its direction, the thumbnails' size or where the panel is, as
    /// the browser bar's menus choose them, or its Labels turned on or off.
    BrowserBar(BrowserBarAction),
    /// The Browser shown or hidden, `browser.shown` (decision 37).
    Browser,
    /// Grid on or off, the Browser covering the Viewer, `browser.grid` in `state.toml`
    /// (`docs/gui.md`, Grid).
    BrowserGrid,
    /// The Tools panel shown or hidden, `tools_panel.shown` (`docs/gui.md`, Hiding the
    /// Tools panel).
    ToolsPanel,
    /// Where the Tools panel is, as its ⋮ and View › Tools Panel Position choose it.
    ToolsPanelPosition(ToolsPanelPosition),
    /// The background behind the photo (`docs/gui.md`, The background).
    Background(Background),
    /// The photo's clipping overlays turned on or off, kept with the scopes' view
    /// (`ScopeView`).
    Clipping(ClipWarning),
    /// The Scopes' graph's clipping marks turned on or off, kept with the scopes' view
    /// (`ScopeView::clipping_marks`).
    ScopesClippingMarks,
    /// The guides over the photo turned on or off (decision 92).
    Guides,
    /// The guide type chosen, `guides.type`, and the guides turned on.
    GuideType(Guide),
    /// The guides' flip chosen, `guides.flip`.
    GuideFlip(GuideFlip),
    /// A move of the photo's zoom (`docs/gui.md`, The zoom).
    Zoom(ZoomStep),
    /// A zoomed photo's view moved in `direction`, a fifth of the part shown, or the whole
    /// of it where `page` (`docs/gui.md`, Panning).
    Pan {
        direction: Direction,
        page: bool,
    },
    /// A tool's own action, run as pressing its button does ([`tool_actions`]).
    ///
    /// [`tool_actions`]: registry::tool_actions
    ToolAction {
        tool: &'static str,
        action: &'static str,
    },
    /// A tool that is not always on turned on or off, its values kept, as its header's
    /// rocker turns it, its action made as the app starts ([`Registry::new`]; decision 115).
    Enable(&'static str),
    /// A processing tool's auto adjust, run as its wand runs it, its action made as the app
    /// starts ([`Registry::new`]; decision 143).
    AutoAdjust(&'static str),
    /// The Toolbar's Auto adjust ([`ActionId::AUTO_ADJUST`]): every checked tool's auto adjust
    /// that can run, in one command (decision 143).
    AutoAdjustChecked,
    /// The tool's tabs with two views shown as sliders, or as their second view where they
    /// are shown as sliders: ⋯ › Show as Sliders, its action made as the app starts
    /// ([`Registry::new`]); view state, never part of the edit (decision 137).
    ShowAs(&'static str),
    /// ⋯ › Temperature Scale's item for a scale, in White Balance and Colour Calibration: the
    /// scale chosen, where a temperature sits along its slider's track, kept in settings and
    /// the same for both tools, view state, never part of the edit; its actions made as the
    /// app starts ([`Registry::new`]).
    TemperatureScale(apertrust_tools::TemperatureScale),
    /// View › Workspace's item for the workspace of this id: it shown in the Tools panel,
    /// on the tab last shown in it, and kept in settings ([`workspace`]; decision 96).
    Workspace(&'static str),
    /// A move of the section whose header has the focus, or whose ⋯ chose it (decisions
    /// 83 and 96): display order only, never the edit.
    Section(SectionMove),
    /// Help for the tool whose header has the focus, or whose ⋯ chose it: the Apertrust
    /// Guide's page of its topic, as [`Intent::Help`] opens it (decision 97).
    SectionHelp,
    /// Help for what has the focus (decision 97): a tool's header, its tool's page; in a
    /// place's menu, the browser bar's options, the Browser's own menu, the Tools panel's ⋮
    /// or the toolbar menu, the place's page, run on its place by that menu
    /// (`Shell::place_help`).
    HelpHere,
    /// One of a History step's menu's items, run on the step whose menu chose it (decision
    /// 91; `Shell::step_menu`).
    HistoryStep(StepItem),
    /// One of a job's row's menu's items, run on the job whose menu chose it by the jobs
    /// window (decision 91; `jobs::Window`).
    Job(JobItem),
}

/// Which of the photo's clipping overlays an action turns on or off ([`Intent::Clipping`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipWarning {
    /// All three on, or all three off where all three are on: Clipping Warnings.
    All,
    Highlights,
    Shadows,
    Gamut,
}

/// What an item of a History step's menu does to its step ([`Intent::HistoryStep`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepItem {
    GoTo,
    ShowTool,
    Compress,
    Truncate,
}

/// The History step a step's menu acts on ([`State::step`]; `history::stepping`): what each
/// of its items can do there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stepping {
    /// Whether it is the end, where Go to Step changes nothing.
    pub end: bool,
    /// Whether it has a tool the app knows, which Show Tool opens.
    pub tool: bool,
    /// Whether a step follows it, which Truncate after Here drops, a default one among them.
    pub truncate: bool,
}

/// What an item of a job's row's menu does to its job ([`Intent::Job`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JobItem {
    Cancel,
    ShowInFolder,
    CopyError,
}

/// What a job's row's menu can do for its job ([`State::job`]; `jobs::Mirror::items`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JobItems {
    /// Whether it is queued or running and can be stopped, as its ✕ shows.
    pub cancel: bool,
    /// Whether it has written a file, which Show in Folder shows in its folder.
    pub show: bool,
    /// Whether it failed, saying why, which Copy Error copies.
    pub copy: bool,
}

/// What a layout action does to its section ([`Intent::Section`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionMove {
    /// Pins it in its tab, or unpins it.
    Pin,
    Up,
    Down,
    /// Moves it to the tab shown at this position, out of `hidden` for a hidden tool.
    ToTab(usize),
    /// Takes it out of every tab into `hidden`.
    Hide,
    /// Moves a hidden tool to its first default tab shown.
    Show,
}

/// Where the section a layout action acts on is ([`State::section`]): what each of the
/// layout's actions can do to it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Placing {
    /// Whether it is hidden, in no tab shown: only Show Tool in Tab can run.
    pub hidden: bool,
    /// Whether it is pinned in its tab, which names Pin Tool's item Unpin Tool.
    pub pinned: bool,
    /// Whether a tool of its list is above it, and below it.
    pub up: bool,
    pub down: bool,
    /// Whether it can be hidden: every tool but Export (decision 90).
    pub removable: bool,
    /// Whether it can move to each tab shown, by position: one that can be chosen and does
    /// not hold it.
    pub tabs: [bool; 12],
    /// Whether Show Tool in Tab has a tab to move it to.
    pub show: bool,
}

/// What the actions' availability depends on, as the app is this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub view: View,
    pub photo: bool,
    /// Whether the photo asked for, opening or open, is not yet live, its values taking
    /// changes and its frames coming (decision 77), as a photo just made active is: the
    /// photo's and a thumbnail's menus then show an item that cannot run yet disabled, not
    /// hidden (decision 91; `menus::context`).
    pub waiting: bool,
    /// Whether the photo open takes edits: live and not open for viewing only, as a tool's
    /// buttons need (decisions 77 and 91).
    pub editable: bool,
    /// The tools' own actions ([`tool_actions`]) their tools' rules allow now, as the
    /// mirror reports them with the pending changes shown, bit `i` for the `i`th in the
    /// tools' order (`apertrust_tools::TOOLS`), so a shortcut and its button never disagree
    /// (decision 107; [`tool_action_bits`]).
    ///
    /// [`tool_actions`]: registry::tool_actions
    pub tool_actions: u64,
    /// The tools whose tabs with two views show as sliders now, bit `i` for the `i`th tool
    /// with such a tab (`registry::show_as_tools`), each one's ⋯ › Show as Sliders checked
    /// ([`Action::checked`]).
    pub shown_as_sliders: u64,
    /// The Temperature Scale in use, which each scale's ⋯ item in White Balance and Colour
    /// calibration shows checked ([`Action::checked`]).
    pub temperature_scale: apertrust_tools::TemperatureScale,
    /// The actions whose own fact, one the frame alone knows, lets them run: Undo where the
    /// history has a step to undo, Close where anything is open. An action whose
    /// availability reads such a fact asks for its own id, with the facts every action
    /// shares; the shell puts in its own (`Shell::state`), the app the mirror's
    /// (`App::shell_state`, `history::Options::can`).
    pub can: ActionSet,
    /// The toggles that are on, as Full Screen and Guides, and Zoom to Fit and Zoom to 100%
    /// where the zoom is there, each shown checked ([`Action::checked`]). One of a set is
    /// checked from the fact that chooses it, as the tab shown or the background.
    pub checked: ActionSet,
    /// Whether the photo open is open for viewing only (decision 43): a newer Apertrust
    /// wrote its edit, or part of its history cannot be read. Reset rests, as every change
    /// of its edit does.
    pub view_only: bool,
    /// Whether the photo open is open for viewing only because part of its history cannot
    /// be read, which Discard History's tip says it starts afresh.
    pub unreadable: bool,
    /// Why Discard History… cannot run where only the platform's missing alert stops it,
    /// as its items say ([`why_unavailable`]): a message's
    /// id, `history::discard_why`'s.
    pub discard_why: Option<&'static str>,
    /// Why Compress History cannot run where only the platform's missing alert stops it,
    /// as its items say ([`why_unavailable`]): a message's id, `history::compress_why`'s.
    pub compress_why: Option<&'static str>,
    /// Whether the platform shows no alert, so a History step's Compress up to Here, which
    /// asks first where steps follow the step, rests there ([`why_unavailable`]); the app's
    /// to set.
    pub no_alert: bool,
    /// Why Get Sample Photos… cannot run, as its item says ([`why_unavailable`]): a
    /// message's id, `samples::why_not`'s.
    pub samples_why: Option<&'static str>,
    /// Why the Toolbar's Auto adjust cannot run, as its item says ([`why_unavailable`]): a
    /// message's id, `auto_adjust::why_not`'s; none where it can, or where only a dialog
    /// holds it.
    pub auto_adjust_why: Option<&'static str>,
    /// Whether the photo open can be exported: one open for viewing only is left out, as the
    /// Export tool leaves it, so File › Export Again rests.
    pub exportable: bool,
    /// Whether a text field of the main window has the focus: Undo and Redo act on it, as
    /// the Mac's Edit menu does (decision 39), whatever the photo's history holds.
    pub text: bool,
    /// What the Select menu's items would change, from the mirror (`selection::selectable`).
    pub select: Selectable,
    /// The rating the rating's actions act from (decision 110, `selection::rateable`): the
    /// active photo's where it can be rated, open, not for viewing only, or with no photo
    /// open the rating the folder's selected photos share; none else, and the rating's
    /// actions rest.
    pub rating: Option<apertrust_engine::session::Rating>,
    /// The photos selected: the active one alone until several can be (decision 91 hides
    /// what acts on one photo alone from a thumbnail's menu while several are).
    pub photos: usize,
    /// How many photos an export takes, which Export… and Export Again name while more
    /// than one (`selection::exported_count`).
    pub exported: usize,
    /// Whether an update waits and the Toolbar shows its Update button, which Check for
    /// Updates… then names Update Available… for (decision 149).
    pub update_waiting: bool,
    /// The recents Open Recent lists, newest first, by place: whether each can be opened,
    /// none where the list holds no entry there. One found missing cannot.
    pub recents: [Option<bool>; crate::recents::MOST],
    /// The Tools panel's tabs, by position: whether each can be chosen. One with nothing
    /// behind it yet cannot, so its key is unavailable (decision 38), and nor can one the
    /// workspace does not show.
    pub tabs: [bool; 12],
    /// Whether the Hidden tab shows, and whether it is the tab chosen: None while it does
    /// not show (decision 96).
    pub hidden_tab: Option<bool>,
    /// The interface's scale: egui's zoom factor.
    pub scale: f32,
    /// The interface's mode: Touch mode always shows the Toolbar's labels, so Toolbar
    /// Labels rests in it (decision 94).
    pub mode: apertrust_ui::Mode,
    /// Whether the photo is zoomed past Fit, so it overflows the room and its view can move:
    /// the pan actions' state (`docs/gui.md`, Panning).
    pub zoomed: bool,
    /// A modal dialog is open, or a dialog's window has the focus: the view's keys rest,
    /// and focus stays in the dialog.
    pub dialog: bool,
    /// A modal dialog is open over the main window, a sheet or a modal window of the dialog
    /// host's, the open dialog or About, or the Toolbar's customise mode: every action that opens a dialog, a file
    /// dialog or About rests, so one dialog is open at a time, and so does Close Window, but
    /// in a dialog's own window with the focus (decision 41).
    pub modal: bool,
    /// A dialog's own window has the focus, a sheet's never: Settings' on the Mac, or a task
    /// window, modal (decision 113): the items that act on the main window or its photo
    /// rest, as AppKit rests an item whose target is not in the key window's responder
    /// chain, and Close Window closes that window.
    pub dialog_window: bool,
    /// A task or a dialog is open inside the main window (decision 114), which holds it as
    /// a dialog's own window would ([`State::dialog_window`]), its Toolbar at rest.
    pub inside: bool,
    /// Whether the Toolbar's customise mode is on (decision 92): a modal state whose own
    /// actions run while every other that opens a dialog rests.
    pub customising: bool,
    /// While customising, the item the customise menu acts on, by its place, and how many
    /// the list holds; none on empty space.
    pub toolbar_place: Option<(usize, usize)>,
    /// The Tools panel's tab shown, by position, whose item is shown checked.
    pub panel_tab: usize,
    /// The workspace shown, by its action ([`workspace`]), whose item is shown checked.
    pub workspace: ActionId,
    /// Whether `--conf` sets `workspace` for this run: no workspace can be chosen then, as
    /// the settings store refuses the setting's change (decision 43).
    pub workspace_given: bool,
    /// Where the Tools panel is, whose item is shown checked.
    pub panel_position: ToolsPanelPosition,
    /// Whether `--conf` sets `tools_panel.position` for this run: the Tools panel cannot
    /// move then, as the settings store refuses the change.
    pub panel_position_given: bool,
    /// Whether `--conf` sets `browser.position` for this run: the Browser cannot move then,
    /// as it stays where the setting puts it in every workspace.
    pub browser_position_given: bool,
    /// Whether the Tools panel is shown, whose item is shown checked, as it is while the
    /// panel is a bottom sheet ([`State::sheet`]).
    pub panel_shown: bool,
    /// Whether `--conf` sets `tools_panel.shown` for this run: the Tools panel can be
    /// neither hidden nor shown then, as the settings store refuses the change.
    pub panel_shown_given: bool,
    /// Whether the Tools panel is a bottom sheet, in Touch mode's portrait (decision 94):
    /// always shown, it can be neither hidden nor shown then.
    pub sheet: bool,
    /// Where the section the layout's actions act on is: the one whose header has the
    /// focus, or in ⋯ its own; none where none has, and they cannot run.
    pub section: Option<Placing>,
    /// Whether the Viewer has the focus, the photo's stop or a control of the viewer bar,
    /// as `help` needs to open its page ([`viewer_focused`]).
    pub viewer: bool,
    /// The History step whose menu is open, which its items act on; none elsewhere, and
    /// they cannot run (decision 91).
    pub step: Option<Stepping>,
    /// The job whose row's menu is being built, which its items act on; none elsewhere, and
    /// they cannot run (decision 91).
    pub job: Option<JobItems>,
    /// How the Browser shows the folder, whose items are shown checked.
    pub browser: crate::settings::BrowserSettings,
    /// Whether `--conf` sets `browser.shown` for this run: the Browser can be neither
    /// hidden nor shown then, as the settings store refuses the change.
    pub browser_given: bool,
    /// Whether Grid is on, the Browser covering the Viewer, whose item is shown checked.
    pub grid: bool,
    /// Whether the Browser shows photos: its browser bar's items rest without any.
    pub shown: bool,
    /// The background behind the photo, whose item is shown checked; None for a theme's
    /// own surround that is none of the six.
    pub background: Option<Background>,
    /// The guide type and flip in use, whose items are shown checked (decision 92).
    pub guide: Guide,
    pub guide_flip: GuideFlip,
    /// Whether `--conf` sets `guides.type` for this run: the type cannot change then, as the
    /// settings store refuses the change.
    pub guide_type_given: bool,
    /// Whether `--conf` sets `guides.flip` for this run: the flip cannot change then.
    pub guide_flip_given: bool,
    /// Whether `--conf` sets `edit.temperature_scale` for this run: the scale cannot change
    /// then, as the settings store refuses the change.
    pub temperature_scale_given: bool,
    /// Whether a widget had the keys as the last frame ended, a focused control, a field,
    /// an open list or Find Tool…'s search: Escape is then theirs, left in the input for
    /// them, egui having taken the focus from them as the frame began (decision 104).
    pub escape_kept: bool,
}

/// Every action a fact is told of ([`State::can`], [`State::checked`]), each at its bit of
/// an [`ActionSet`].
const FACTS: [ActionId; 36] = [
    ActionId::RESET,
    ActionId::ZOOM_IN,
    ActionId::ZOOM_IN_ALL,
    ActionId::ZOOM_OUT,
    ActionId::ZOOM_OUT_ALL,
    ActionId::RESET_TOOLBAR,
    ActionId::SHOW_HIDDEN_TOOLS,
    ActionId::EXPAND_ALL_TOOLS,
    ActionId::COLLAPSE_ALL_TOOLS,
    ActionId::UNDO,
    ActionId::REDO,
    ActionId::CREATE_STYLE,
    ActionId::SAVE_STYLE,
    ActionId::COPY_EDIT,
    ActionId::APPLY_EDIT,
    ActionId::CLOSE,
    ActionId::NEXT_PHOTO,
    ActionId::PREVIOUS_PHOTO,
    ActionId::COMPRESS_HISTORY,
    ActionId::STEP_COMPRESS,
    ActionId::TRUNCATE_HISTORY,
    ActionId::DISCARD_HISTORY,
    ActionId::ZOOM_FIT,
    ActionId::ZOOM_100,
    ActionId::FULL_SCREEN,
    ActionId::TOOLBAR_LABELS,
    ActionId::GUIDES,
    ActionId::CLIPPING,
    ActionId::CLIPPING_HIGHLIGHTS,
    ActionId::CLIPPING_SHADOWS,
    ActionId::CLIPPING_GAMUT,
    ActionId::SCOPES_CLIPPING_MARKS,
    ActionId::TOUCH_MODE,
    ActionId::GUIDE,
    ActionId::SAMPLE_PHOTOS,
    ActionId::AUTO_ADJUST,
];

const _: () = assert!(FACTS.len() <= u64::BITS as usize);

/// The actions for which one fact holds ([`State::can`], [`State::checked`]): a bit for each of [`FACTS`], so
/// the state the app builds each frame holds it with no allocation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActionSet(u64);

impl ActionSet {
    /// The actions of `facts`, each with whether its fact holds, holding those for which it
    /// does.
    pub fn of(facts: impl IntoIterator<Item = (ActionId, bool)>) -> Self {
        let mut set = Self::default();
        set.extend(facts);
        set
    }

    /// Whether the fact holds for `id`; never for an action no fact is told of.
    pub fn contains(&self, id: ActionId) -> bool {
        bit(id).is_some_and(|bit| self.0 & bit != 0)
    }

    /// Says whether the fact holds for `id`, one of [`FACTS`].
    pub fn set(&mut self, id: ActionId, holds: bool) {
        let bit = bit(id);
        debug_assert!(bit.is_some(), "no fact is told of {id:?}");
        let bit = bit.unwrap_or(0);
        if holds {
            self.0 |= bit;
        } else {
            self.0 &= !bit;
        }
    }
}

/// `id`'s bit of an [`ActionSet`], where it is one of [`FACTS`].
fn bit(id: ActionId) -> Option<u64> {
    (FACTS.iter().position(|&fact| fact == id)).map(|at| 1 << at)
}

/// Each action with whether its fact holds, which replaces what the set said of it.
impl Extend<(ActionId, bool)> for ActionSet {
    fn extend<T: IntoIterator<Item = (ActionId, bool)>>(&mut self, facts: T) {
        for (id, holds) in facts {
            self.set(id, holds);
        }
    }
}

/// The actions, the fact holding for each; one no fact is told of, as a test's every
/// action, left out.
#[cfg(test)]
impl FromIterator<ActionId> for ActionSet {
    fn from_iter<T: IntoIterator<Item = ActionId>>(ids: T) -> Self {
        let facts = ids.into_iter().filter(|&id| bit(id).is_some());
        Self::of(facts.map(|id| (id, true)))
    }
}

/// Whether each of the Select menu's items would change the selection
/// ([`State::select`]); one that would not is drawn disabled.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selectable {
    /// Select All: a photo of the folder open is not selected.
    pub all: bool,
    /// Select None: a photo other than the active one is selected.
    pub none: bool,
    /// Invert Selection: a folder is open with photos, the session's collection.
    pub invert: bool,
    /// Select Unedited: a photo of the folder open has no edit, as its cell's pencil says.
    pub unedited: bool,
    /// Previous Selection: the session keeps an earlier selection, a folder or photos
    /// opened alone are open, and no Previous Selection sent waits to be told.
    pub previous: bool,
}

/// Whether each of the Tools panel's tabs can be chosen, by position, where the first
/// `shown` can, as tests give [`State::tabs`].
#[cfg(test)]
pub fn first_tabs(shown: usize) -> [bool; 12] {
    std::array::from_fn(|i| i < shown)
}

/// The scopes active in `state`, narrowest first.
fn scopes(state: &State) -> impl Iterator<Item = Scope> {
    (!state.dialog)
        .then_some(Scope::View(state.view))
        .into_iter()
        .chain([Scope::App])
}
