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

//! The application menus (`docs/gui.md`, The menus and The menu bar; decision 39).
//!
//! One model, [`MENUS`]: menus of groups that lines separate, each entry an action of the
//! registry by id, a submenu, one of the Mac's own items, Open Recent's list, whose items
//! are the recents the app hands in ([`Recent`]), or View › Workspace's, the workspaces it
//! hands in ([`WorkspaceItem`]; [`Lists`]). It names actions as the
//! Toolbar's `TOOLBAR` does, so the registry still declares each action once: an item's
//! words are its action's message, Undo's and Redo's naming the step they would take back
//! or put back and the rating's and the labels' ending in the person's notes for them
//! ([`words`]), its key the keymap's first for the platform, and it is enabled
//! exactly when its action can run where it is ([`shown`]). Only actions the
//! registry declares are placed, drawn disabled until they are built; a later one joins the
//! tree when the registry declares it, and a menu with nothing to hold is left out, but for
//! the Mac's Window and Help menus, which AppKit fills (`docs/gui.md`, The menu bar).
//!
//! On the Mac the menus are the system's menu bar, built with muda once the window exists
//! ([`NativeMenus`]). Each frame the app hands it the keymap and the state, and it calls
//! muda only for what changed; a choice comes back through muda's event handler, down a
//! channel, and runs in `App::logic`, before the next frame or, while the window is
//! minimised or hidden, without one ([`runs`] says when). On Windows and Linux the same
//! model is the one menu of the Toolbar's menu button (decision 39), drawn by the popup
//! service ([`request`]); the id chosen in it runs as the Mac's choices do.

// Off the Mac the Mac's own parts are read only by the tests.
#![cfg_attr(
    not(target_os = "macos"),
    allow(
        dead_code,
        reason = "the Mac's own items and key repeats are the Mac's alone"
    )
)]

use std::sync::Arc;

use apertrust_ui::components::{BarOption, BrowserBarAction, RatingNotes};
use apertrust_ui::i18n::Args;
use apertrust_ui::{Translator, popup, translator};
use eframe::egui::{self, Rect, os::OperatingSystem};

use apertrust_tools::{MenuEntry, MenuItem, Section};

use crate::actions::{self, Action, ActionId, Focus, Keymap, Platforms, Shortcut, State, Trigger};

/// What the system does with a menu on the Mac.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// A menu of the app's own.
    Plain,
    /// The app menu, which macOS titles with the app's name, whatever its title says.
    App,
    /// The Window menu, where AppKit adds its tiling items and lists the windows.
    Window,
    /// The Help menu, where AppKit adds its search.
    Help,
}

/// A menu or a submenu.
pub struct Menu {
    /// Its title, a message id.
    pub title: &'static str,
    pub role: Role,
    /// The platforms that have it.
    pub on: Platforms,
    /// Its entries in groups, which lines separate.
    pub groups: &'static [&'static [Entry]],
}

/// One entry of a menu.
pub enum Entry {
    /// A registry action, on the platforms given.
    Action(ActionId, Platforms),
    Submenu(&'static Menu),
    /// One of the Mac's own items, which the system performs.
    System(System),
    /// Open Recent's list: an item for each recent the app hands in, newest first, each
    /// the registry's action for its place ([`ActionId::OPEN_RECENT`]), its words the
    /// recent's own. A menu holding it is built afresh on the Mac whenever what it shows
    /// changes.
    Recents,
    /// View › Workspace's list: an item for each workspace the app hands in, the built-in
    /// ones then a person's own, each its registry action, `workspace-<id>`, the one shown
    /// checked, its words the workspace's name. Built afresh on the Mac as Open Recent is.
    Workspaces,
}

/// One of Open Recent's entries as its item shows it: its words, the folder's name, and
/// its tip, the path and why it cannot be opened where it cannot, which the drawn menu
/// shows and the Mac's menus, which show no path, leave out; and its path, which a choice
/// of its item opens. Whether it can be chosen is its action's ([`State::recents`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recent {
    pub words: String,
    pub tip: String,
    pub path: std::path::PathBuf,
}

/// One of View › Workspace's items as the app hands it in: the workspace's action,
/// `workspace-<id>` (`actions::workspace`), and its name, a built-in's message in the
/// interface's language or a person's own workspace's name as its file writes it (decision
/// 96), with its tip, why it cannot be chosen where something says, which the drawn menu
/// shows. Whether it is checked is its action's ([`State::workspace`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceItem {
    pub id: ActionId,
    pub words: String,
    pub tip: Option<String>,
}

/// What the app hands in for the menus whose items it lists: Open Recent's recents and View
/// › Workspace's workspaces.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lists<'a> {
    pub recents: &'a [Recent],
    pub workspaces: &'a [WorkspaceItem],
}

/// What Undo and Redo would do, as History names the step, in the interface's language:
/// "Exposure", "Go to Step"; none where there is nothing to do or to name
/// (`history::steps`, from the session's `History`). And the person's notes for the
/// ratings and colour labels, which their actions' items carry ([`words`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Steps {
    pub undo: Option<String>,
    pub redo: Option<String>,
    pub notes: Arc<RatingNotes>,
}

/// `action`'s words as its item shows them: its message, but Undo and Redo name what they
/// would do, `steps` ("Undo Exposure", `menu-undo-step`; "Redo Go to Step",
/// `menu-redo-step`). With nothing to name, and while a text field has the focus, whose own
/// undo they then are, they read Undo and Redo alone (`docs/gui.md`, The editing items
/// follow focus). Export… and Export Again say how many photos they export while several
/// are selected ("Export 12 Photos…", `menu-export-photos`; "Export 12 Photos Again",
/// `menu-export-photos-again`), and Apply Edit how many it applies to ("Apply Edit to 12
/// Photos", `menu-apply-edit-photos`). A rating's, Reject's and a label's end in the
/// person's note for it, where `steps` has one ("3 stars · Print candidates", [`RatingNotes::noted`]);
/// their ids stay.
pub fn words(action: &Action, steps: &Steps, state: &State, tr: &Translator) -> String {
    if let Some(note) = rating_note(action.id, &steps.notes) {
        return RatingNotes::noted(tr.text(action.message), note, tr);
    }
    let (step, message) = match action.id {
        ActionId::UNDO => (&steps.undo, "menu-undo-step"),
        ActionId::REDO => (&steps.redo, "menu-redo-step"),
        ActionId::EXPORT | ActionId::EXPORT_AGAIN if state.exported > 1 => {
            let message = match action.id {
                ActionId::EXPORT => "menu-export-photos",
                _ => "menu-export-photos-again",
            };
            let mut args = Args::new();
            args.set("count", state.exported as f64);
            return tr.text_with(message, Some(&args));
        }
        ActionId::APPLY_EDIT if state.photos > 1 => {
            let mut args = Args::new();
            args.set("count", state.photos as f64);
            return tr.text_with("menu-apply-edit-photos", Some(&args));
        }
        _ => return tr.text(action.message),
    };
    match step {
        Some(step) if !state.text => {
            let mut args = Args::new();
            args.set("step", step.as_str());
            tr.text_with(message, Some(&args))
        }
        _ => tr.text(action.message),
    }
}

/// The person's note for the rating, the reject or the label action `id` sets, in
/// `notes`; none for any other action, and for No Stars and Clear Labels.
fn rating_note(id: ActionId, notes: &RatingNotes) -> Option<&str> {
    if id == ActionId::REJECT {
        return Some(&notes.reject);
    }
    let star = ActionId::RATING.iter().position(|rating| *rating == id);
    let label = ActionId::LABEL.iter().position(|label| *label == id);
    match (star, label) {
        (Some(stars), _) => (stars > 0).then(|| notes.star(stars as u8)),
        (_, Some(label)) => Some(&notes.labels[label]),
        _ => None,
    }
}

/// Whether `id`'s words follow the photo's history, the selection or the person's notes,
/// so the Mac's menus word its item again each frame rather than only when the language
/// changes.
fn names_a_step(id: ActionId) -> bool {
    matches!(
        id,
        ActionId::UNDO
            | ActionId::REDO
            | ActionId::EXPORT
            | ActionId::EXPORT_AGAIN
            | ActionId::APPLY_EDIT
    ) || rating_note(id, &RatingNotes::default()).is_some()
}

/// The Mac's own items, which muda predefines: macOS performs them, so they are not the
/// registry's actions, and they keep the system's keys (Cmd+H, Option+Cmd+H, Cmd+M).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Minimise,
    Zoom,
    BringAllToFront,
}

impl System {
    /// Its words, a message id.
    pub fn message(self) -> &'static str {
        match self {
            System::Services => "menu-services",
            System::Hide => "menu-hide-app",
            System::HideOthers => "menu-hide-others",
            System::ShowAll => "menu-show-all",
            System::Minimise => "menu-minimise",
            System::Zoom => "menu-zoom-window",
            System::BringAllToFront => "menu-bring-all-to-front",
        }
    }
}

const fn item(id: ActionId) -> Entry {
    Entry::Action(id, Platforms::All)
}

static PANEL_TAB: Menu = Menu {
    title: "menu-tools-panel-tab",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[&[
        item(ActionId::PANEL_TABS[0]),
        item(ActionId::PANEL_TABS[1]),
        item(ActionId::PANEL_TABS[2]),
        item(ActionId::PANEL_TABS[3]),
        item(ActionId::PANEL_TABS[4]),
        item(ActionId::PANEL_TABS[5]),
        item(ActionId::PANEL_TABS[6]),
        // After the twelve a workspace may show, chosen while it shows (decision 96).
        item(ActionId::PANEL_TAB_HIDDEN),
    ]],
};

/// View › Workspace: every workspace, Default, Essentials, then a person's own by name, the
/// one shown checked (decision 96); Restore Defaults ends it with the tab bar's menu.
static WORKSPACE: Menu = Menu {
    title: "menu-workspace",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[&[Entry::Workspaces]],
};

/// File › Open Recent: the recents, newest first, then Clear Menu, which alone is there
/// with none (`docs/gui.md`, File).
static OPEN_RECENT: Menu = Menu {
    title: "menu-open-recent",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[&[Entry::Recents], &[item(ActionId::CLEAR_RECENT)]],
};

static INTERFACE_SIZE: Menu = Menu {
    title: "menu-interface-size",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[&[
        item(ActionId::SCALE_UP),
        item(ActionId::SCALE_DOWN),
        item(ActionId::SCALE_RESET),
    ]],
};

static SORT_BY: Menu = Menu {
    title: "menu-sort-by",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[
        &[
            item(ActionId::SORT[0]),
            item(ActionId::SORT[1]),
            item(ActionId::SORT[2]),
            item(ActionId::SORT[3]),
        ],
        &[
            item(ActionId::SORT_ASCENDING),
            item(ActionId::SORT_DESCENDING),
        ],
    ],
};

static THUMBNAIL_SIZE: Menu = Menu {
    title: "menu-thumbnail-size",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[&[
        item(ActionId::THUMBNAILS[0]),
        item(ActionId::THUMBNAILS[1]),
        item(ActionId::THUMBNAILS[2]),
        item(ActionId::THUMBNAILS[3]),
    ]],
};

/// View › Background, which the Viewer's right-click menu lists too.
pub static BACKGROUND: Menu = Menu {
    title: "menu-background",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[&[
        item(ActionId::BACKGROUND[0]),
        item(ActionId::BACKGROUND[1]),
        item(ActionId::BACKGROUND[2]),
        item(ActionId::BACKGROUND[3]),
        item(ActionId::BACKGROUND[4]),
        item(ActionId::BACKGROUND[5]),
    ]],
};

/// Photo › Rating (decision 110): no stars to five, the rating checked, then Reject,
/// checked while set; the photo's and a thumbnail's menus hold it too ([`APP_ITEMS`]).
pub static RATING: Menu = Menu {
    title: "menu-rating",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[
        &[
            item(ActionId::RATING[0]),
            item(ActionId::RATING[1]),
            item(ActionId::RATING[2]),
            item(ActionId::RATING[3]),
            item(ActionId::RATING[4]),
            item(ActionId::RATING[5]),
        ],
        &[item(ActionId::REJECT)],
    ],
};

/// Photo › Colour Label (decision 110): the five, each checked while on, then Clear Labels;
/// the photo's and a thumbnail's menus hold it too ([`APP_ITEMS`]).
pub static COLOUR_LABEL: Menu = Menu {
    title: "menu-colour-label",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[
        &[
            item(ActionId::LABEL[0]),
            item(ActionId::LABEL[1]),
            item(ActionId::LABEL[2]),
            item(ActionId::LABEL[3]),
            item(ActionId::LABEL[4]),
        ],
        &[item(ActionId::LABEL_CLEAR)],
    ],
};

/// darktable's guide types, the one in use checked (decision 92).
const GUIDE_TYPES: &[Entry] = &[
    item(ActionId::GUIDE_TYPES[0]),
    item(ActionId::GUIDE_TYPES[1]),
    item(ActionId::GUIDE_TYPES[2]),
    item(ActionId::GUIDE_TYPES[3]),
    item(ActionId::GUIDE_TYPES[4]),
    item(ActionId::GUIDE_TYPES[5]),
    item(ActionId::GUIDE_TYPES[6]),
    item(ActionId::GUIDE_TYPES[7]),
    item(ActionId::GUIDE_TYPES[8]),
    item(ActionId::GUIDE_TYPES[9]),
];

/// View › Guides › Flip: darktable's four, the one in use checked, drawn disabled while
/// the type takes none.
static GUIDES_FLIP: Menu = Menu {
    title: "menu-guides-flip",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[&[
        item(ActionId::GUIDE_FLIPS[0]),
        item(ActionId::GUIDE_FLIPS[1]),
        item(ActionId::GUIDE_FLIPS[2]),
        item(ActionId::GUIDE_FLIPS[3]),
    ]],
};

/// View › Guides: Guides, checked while on, then the types and Flip (decision 92); » holds
/// it as Guides' submenu while Guides is folded under it.
pub static GUIDES: Menu = Menu {
    title: "menu-guides",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[
        &[item(ActionId::GUIDES)],
        GUIDE_TYPES,
        &[Entry::Submenu(&GUIDES_FLIP)],
    ],
};

/// Guides' own menu on the Toolbar (decision 92): darktable's types, then Flip, View ›
/// Guides' items but Guides itself, which the button's click is.
static GUIDES_OWN: Menu = Menu {
    title: "menu-guides",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[GUIDE_TYPES, &[Entry::Submenu(&GUIDES_FLIP)]],
};

/// A Toolbar action's own menu (decision 92, An action's own menu), declared as data, as
/// decision 91's menus are: its items, registry actions, a setting's choices among them
/// as a checked list; the menu » shows it as, the action first; and the line its tooltip
/// names it with, a message id.
pub struct ActionMenu {
    pub action: ActionId,
    /// What its right-click, Shift+F10 and the Menu key open, before the toolbar menu's
    /// entries.
    pub own: &'static Menu,
    /// What » holds for it, as a submenu.
    pub folded: &'static Menu,
    pub tip: &'static str,
}

/// The Toolbar's actions with a menu of their own: Guides' alone.
pub static ACTION_MENUS: [ActionMenu; 1] = [ActionMenu {
    action: ActionId::GUIDES,
    own: &GUIDES_OWN,
    folded: &GUIDES,
    tip: "toolbar-guides-menu",
}];

/// The menu of its own the Toolbar's item `id` has, if any.
pub fn action_menu(id: &str) -> Option<&'static ActionMenu> {
    ACTION_MENUS.iter().find(|menu| menu.action.0 == id)
}

/// Every registry action `menu` holds, its submenus' too, in order: the ids an item's
/// own menu may answer with under ».
pub fn held(menu: &'static Menu) -> Vec<ActionId> {
    let entries = menu.groups.iter().flat_map(|group| group.iter());
    entries
        .flat_map(|entry| match entry {
            Entry::Action(id, _) => vec![*id],
            Entry::Submenu(inner) => held(inner),
            Entry::System(_) | Entry::Recents | Entry::Workspaces => Vec::new(),
        })
        .collect()
}

/// The entries » holds for the Toolbar's item with `menu`, as the menu button's menu draws
/// them, with their keys ([`drawn`]).
pub fn folded(
    menu: &ActionMenu,
    os: OperatingSystem,
    keymap: &Keymap,
    state: &State,
    tr: &Translator,
) -> Vec<popup::Entry> {
    let (lists, steps) = (Lists::default(), Steps::default());
    drawn(menu.folded, os, keymap, state, lists, &steps, tr).entries
}

/// A History step's menu (decision 91), the app's alone: Go to Step and Show Tool, then
/// the rewrites, Compress up to Here and Truncate after Here.
static STEP: Menu = Menu {
    title: "context-menu-step",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[
        &[item(ActionId::STEP_GO_TO), item(ActionId::STEP_SHOW_TOOL)],
        &[item(ActionId::STEP_COMPRESS), item(ActionId::STEP_TRUNCATE)],
    ],
};

/// A job's row's menu in the jobs window (decision 91), the app's alone: Cancel, then Show
/// in Folder and Copy Error, which only an ended or running job's facts allow.
static JOB: Menu = Menu {
    title: "context-menu-job",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[
        &[item(ActionId::JOB_CANCEL)],
        &[
            item(ActionId::JOB_SHOW_IN_FOLDER),
            item(ActionId::JOB_COPY_ERROR),
        ],
    ],
};

static BROWSER_POSITION: Menu = Menu {
    title: "menu-browser-position",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[&[
        item(ActionId::BROWSER_POSITION[0]),
        item(ActionId::BROWSER_POSITION[1]),
        item(ActionId::BROWSER_POSITION[2]),
    ]],
};

/// View › Panels: the Toolbar's Toolbar Labels and Customise Toolbar…, which the toolbar
/// menu holds too (decision 92). Reset Toolbar is the customise mode's alone.
static PANELS: Menu = Menu {
    title: "menu-panels",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[&[
        item(ActionId::TOOLBAR_LABELS),
        item(ActionId::CUSTOMISE_TOOLBAR),
    ]],
};

/// View › Tools Panel Position, which the Tools panel's ⋮ lists as Position ▸.
static TOOLS_PANEL_POSITION: Menu = Menu {
    title: "menu-tools-panel-position",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[&[
        item(ActionId::TOOLS_PANEL_POSITION[0]),
        item(ActionId::TOOLS_PANEL_POSITION[1]),
    ]],
};

/// The menus as `docs/gui.md` (The tree) places them, macOS first, with only the actions
/// the registry declares; the few it declares that no menu holds are the tests' `LEFT_OUT`.
pub static MENUS: [Menu; 8] = [
    // The app menu, macOS only.
    Menu {
        title: "app-name",
        role: Role::App,
        on: Platforms::Mac,
        groups: &[
            // Apertrust's own About, never muda's predefined one, which shows macOS's panel.
            &[item(ActionId::ABOUT)],
            &[item(ActionId::SETTINGS)],
            &[Entry::System(System::Services)],
            &[
                Entry::System(System::Hide),
                Entry::System(System::HideOthers),
                Entry::System(System::ShowAll),
            ],
            // Never muda's predefined Quit, which would leave without the app's exit path.
            &[item(ActionId::QUIT)],
        ],
    },
    Menu {
        title: "menu-file",
        role: Role::Plain,
        on: Platforms::All,
        groups: &[
            &[
                item(ActionId::OPEN),
                item(ActionId::OPEN_FOLDER),
                Entry::Submenu(&OPEN_RECENT),
            ],
            &[
                item(ActionId::IMPORT),
                item(ActionId::EXPORT),
                item(ActionId::EXPORT_AGAIN),
            ],
            // Close; then Close Window on the Mac; Exit on Windows, Quit on Linux.
            &[
                item(ActionId::CLOSE),
                Entry::Action(ActionId::CLOSE_WINDOW, Platforms::Mac),
                Entry::Action(ActionId::QUIT, Platforms::NotMac),
            ],
        ],
    },
    Menu {
        title: "menu-edit",
        role: Role::Plain,
        on: Platforms::All,
        groups: &[
            // Cut, Copy and Paste are to follow as a group of their own.
            &[item(ActionId::UNDO), item(ActionId::REDO)],
            &[
                item(ActionId::COPY_EDIT),
                item(ActionId::APPLY_EDIT),
                item(ActionId::COPY_APPLY_PARTS),
                item(ActionId::SAVE_STYLE),
            ],
            &[item(ActionId::RESET), item(ActionId::DISCARD_HISTORY)],
            &[Entry::Action(ActionId::SETTINGS, Platforms::NotMac)],
        ],
    },
    Menu {
        title: "menu-photo",
        role: Role::Plain,
        on: Platforms::All,
        groups: &[
            &[item(ActionId::NEXT_PHOTO), item(ActionId::PREVIOUS_PHOTO)],
            &[Entry::Submenu(&RATING), Entry::Submenu(&COLOUR_LABEL)],
        ],
    },
    // The selection's (decision 37), darktable's select tool. Select All is an editing
    // item all the same, acting on a focused text field ([`edits_the_field`]).
    Menu {
        title: "menu-select",
        role: Role::Plain,
        on: Platforms::All,
        groups: &[
            &[
                item(ActionId::SELECT_ALL),
                item(ActionId::SELECT_NONE),
                item(ActionId::INVERT_SELECTION),
                item(ActionId::SELECT_UNEDITED),
            ],
            &[item(ActionId::PREVIOUS_SELECTION)],
        ],
    },
    Menu {
        title: "menu-view",
        role: Role::Plain,
        on: Platforms::All,
        groups: &[
            // The photo's zoom, which the viewer bar's zoom menu offers too.
            &[
                item(ActionId::ZOOM_IN),
                item(ActionId::ZOOM_OUT),
                item(ActionId::ZOOM_FIT),
                item(ActionId::ZOOM_100),
            ],
            // What is drawn over the photo.
            &[Entry::Submenu(&GUIDES)],
            // The browser bar's menus (`docs/gui.md`, The browser bar).
            &[
                Entry::Submenu(&SORT_BY),
                Entry::Submenu(&THUMBNAIL_SIZE),
                item(ActionId::SHOW_LABELS),
                Entry::Submenu(&BROWSER_POSITION),
                Entry::Submenu(&TOOLS_PANEL_POSITION),
            ],
            &[
                item(ActionId::SHOW_COLLECTIONS),
                Entry::Submenu(&PANEL_TAB),
                Entry::Submenu(&WORKSPACE),
                Entry::Submenu(&PANELS),
                Entry::Submenu(&INTERFACE_SIZE),
                Entry::Submenu(&BACKGROUND),
            ],
            // The jobs window, here on every platform: the Mac's Window menu keeps the
            // system's items alone.
            &[item(ActionId::SHOW_JOBS)],
            &[item(ActionId::FULL_SCREEN)],
        ],
    },
    // AppKit adds its tiling items and the windows' list.
    Menu {
        title: "menu-window",
        role: Role::Window,
        on: Platforms::Mac,
        groups: &[
            &[Entry::System(System::Minimise), Entry::System(System::Zoom)],
            &[Entry::System(System::BringAllToFront)],
        ],
    },
    // AppKit adds its search on the Mac; Keyboard Shortcuts joins it once the registry
    // declares it. About ends it on Windows and Linux.
    Menu {
        title: "menu-help",
        role: Role::Help,
        on: Platforms::All,
        groups: &[
            &[item(ActionId::SHOW_LOG)],
            &[Entry::Action(ActionId::ABOUT, Platforms::NotMac)],
        ],
    },
];

/// Whether `entry` has something to show on `os`.
fn holds(entry: &Entry, os: OperatingSystem) -> bool {
    match entry {
        Entry::Action(_, on) => on.includes(os),
        Entry::Submenu(menu) => present(menu, os),
        Entry::System(_) => os == OperatingSystem::Mac,
        Entry::Recents | Entry::Workspaces => true,
    }
}

/// Whether `menu` holds a list the app hands in, Open Recent's or View › Workspace's, so
/// its items follow it ([`Lists`]).
fn lists(menu: &Menu) -> bool {
    menu.groups
        .iter()
        .flat_map(|g| g.iter())
        .any(|e| matches!(e, Entry::Recents | Entry::Workspaces))
}

/// One item of a menu whose items follow a list the app hands in, or a line between two of
/// its groups.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Listed {
    Item {
        id: ActionId,
        words: String,
        tip: Option<String>,
        shown: Shown,
        /// Its check mark, where its action chooses one of a set ([`Action::checked`]).
        checked: Option<bool>,
    },
    Separator,
}

/// What `menu`, one that lists what the app hands in ([`lists`]), holds on `os` with
/// `lists`: its actions' items, each recent's, newest first, at most
/// [`ActionId::OPEN_RECENT`]'s, and each workspace's ([`shown`]), in groups that lines
/// separate, a group with nothing to hold left out with its line, so with no recents Open
/// Recent holds Clear Menu alone. Its submenus and the Mac's own items are never in it.
pub fn listed(
    menu: &'static Menu,
    os: OperatingSystem,
    keymap: &Keymap,
    state: &State,
    lists: Lists<'_>,
    tr: &Translator,
    focus: Focus,
) -> Vec<Listed> {
    let item = |id: ActionId, words: String, tip: Option<String>| Listed::Item {
        id,
        words,
        tip,
        shown: shown(id, keymap, state, focus),
        checked: actions::action(id).and_then(|action| action.checked(state)),
    };
    let mut listed = Vec::new();
    for group in groups(menu, os) {
        let mut items = Vec::new();
        for entry in group {
            match entry {
                Entry::Action(id, _) => {
                    let Some(action) = actions::action(*id) else {
                        continue;
                    };
                    items.push(item(*id, tr.text(action.message), None));
                }
                Entry::Recents => {
                    for (id, recent) in ActionId::OPEN_RECENT.iter().zip(lists.recents) {
                        let tip = Some(recent.tip.clone());
                        items.push(item(*id, recent.words.clone(), tip));
                    }
                }
                Entry::Workspaces => {
                    for workspace in lists.workspaces {
                        let tip = workspace.tip.clone();
                        items.push(item(workspace.id, workspace.words.clone(), tip));
                    }
                }
                Entry::Submenu(_) | Entry::System(_) => {}
            }
        }
        if items.is_empty() {
            continue;
        }
        if !listed.is_empty() {
            listed.push(Listed::Separator);
        }
        listed.extend(items);
    }
    listed
}

/// Whether `menu` is there on `os`: when it holds anything there, and on the Mac the
/// Window and Help menus always, since AppKit fills them.
pub fn present(menu: &Menu, os: OperatingSystem) -> bool {
    let filled = os == OperatingSystem::Mac && matches!(menu.role, Role::Window | Role::Help);
    menu.on.includes(os)
        && (filled
            || menu
                .groups
                .iter()
                .flat_map(|g| g.iter())
                .any(|e| holds(e, os)))
}

/// The menus there on `os`, in order.
pub fn menus(os: OperatingSystem) -> impl Iterator<Item = &'static Menu> {
    MENUS.iter().filter(move |menu| present(menu, os))
}

/// `menu`'s groups on `os`, each with only the entries there, and none left empty.
pub fn groups(menu: &'static Menu, os: OperatingSystem) -> Vec<Vec<&'static Entry>> {
    menu.groups
        .iter()
        .map(|group| group.iter().filter(|e| holds(e, os)).collect::<Vec<_>>())
        .filter(|group| !group.is_empty())
        .collect()
}

/// What an action's item shows, but for its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    /// Whether it can be chosen: exactly when its action can run where it is.
    pub enabled: bool,
    /// Its key: the first the keymap gives its action on the platform, unless the focused
    /// widget keeps it, so a native menu never takes what is typed into a field
    /// (`docs/gui.md`, Who owns the keys). The editing items keep theirs whatever has the
    /// focus, and act on a focused text field ([`edits_the_field`]), but hold none while a
    /// dialog's own window has the focus, so its own field takes them.
    pub key: Option<Shortcut>,
}

/// Whether `id`'s item is one of the editing items (decision 39), which keep their keys
/// while a text field has the focus and act on the field: Undo, Redo and Select All, which
/// Cut, Copy and Paste are to join.
pub fn edits_the_field(id: ActionId) -> bool {
    matches!(id, ActionId::UNDO | ActionId::REDO | ActionId::SELECT_ALL)
}

/// What `id`'s item shows with `keymap`, in `state`, while `focus` has the focus.
pub fn shown(id: ActionId, keymap: &Keymap, state: &State, focus: Focus) -> Shown {
    let edits = edits_the_field(id);
    Shown {
        enabled: actions::action(id).is_some_and(|a| a.enabled(state)),
        key: keymap.keys(id).first().copied().filter(|k| {
            if edits {
                !state.dialog_window
            } else {
                !focus.keeps(k.key, k.modifiers)
            }
        }),
    }
}

/// Whether choosing `id`'s item runs it: always when clicked or pressed, and when AppKit
/// performs its key equivalent again for a key held down (`repeat`), only for an action
/// that repeats, since the registry runs any other once a press.
pub fn runs(id: ActionId, repeat: bool) -> bool {
    actions::action(id).is_some_and(|a| !repeat || a.trigger == Trigger::Repeat)
}

/// The menu button's menu, hung from `anchor` (decision 39): the menus [`MENUS`] has on the
/// context's platform, each a submenu whose words carry its access key, and their items as
/// the Mac's show them ([`shown`]): the action's words, enabled exactly when it can run
/// where it is, and the keymap's first key as the platform spells it, whatever has the
/// focus, since the registry reads every key there and the menu only shows them; and a
/// check mark where the action turns something on or chooses one of a set. An item's id is
/// its action's ([`chosen`]). Open Recent lists `lists`' recents, each with its path in its
/// tip, and View › Workspace its workspaces; Undo and Redo name `steps` ([`words`]).
pub fn request(
    ctx: &egui::Context,
    keymap: &Keymap,
    state: &State,
    lists: Lists<'_>,
    steps: &Steps,
    anchor: Rect,
) -> popup::Request {
    let tr = translator(ctx);
    let os = ctx.os();
    let entries = menus(os)
        .map(|menu| drawn(menu, os, keymap, state, lists, steps, &tr).into())
        .collect();
    popup::Request::pull_down(anchor, tr.text("toolbar-menu"), entries)
}

/// Where a context menu opens (decision 91; `docs/gui.md`, Context menus): a place tools
/// add items to, or one of the app's alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The photo, a thumbnail or a tool's ⋯: the app's items and the tools', by section and
    /// order.
    Open(apertrust_tools::Place),
    /// The Viewer's surround, round the photo: View › Background's items alone
    /// (`docs/gui.md`, The background).
    Surround,
    /// A History step's line: Go to Step, Show Tool, Compress up to Here and Truncate after
    /// Here, the app's alone (`docs/history.md`, The History tab).
    Step,
    /// The Browser's empty space, between and after its cells, all of it with no photos:
    /// Select All and Select None, then the browser bar's options ([`browser_items`]).
    Browser,
    /// A job's row in the jobs window: Cancel, Show in Folder and Copy Error, the app's alone
    /// (`docs/gui.md`, The jobs window).
    Job,
    /// The Toolbar, anywhere on it (decision 92): the toolbar menu, the app's alone
    /// ([`toolbar_items`]).
    Toolbar,
    /// The Tools panel's tab bar, on a tab's icon or its empty end, and the Tools panel's
    /// empty space under a tab's last tool (decision 96): Add Tool ▸ for now, the app's
    /// alone, listing the workspace's tools, which [`tab_bar`] builds it from.
    TabBar,
}

/// What a context menu's items act on (decision 91).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// The active photo, with the point under the pointer in the photo's coordinates as
    /// pickers take them (`apertrust_tools::pick::Region::Point`, 0 to 1 across the photo
    /// as export renders it), none when the menu opens from the keys.
    Photo { point: Option<[f32; 2]> },
    /// A thumbnail's photo, which its menu selects as it opens: the selection, the active
    /// photo alone until several can be selected.
    Selection,
    /// The tool or utility whose ⋯ it is, by its id: only its own items join the menu.
    Tool(&'static str),
    /// The app itself, as the surround's items set its background and the Browser's its
    /// selection and layout.
    App,
    /// A History step, by its number, which names its menu to screen readers ("Step 3");
    /// its items act on it as `State::step` says they can.
    Step { number: usize },
    /// A job, by what its row's menu can do for it; its items act on it as `State::job`
    /// says they can.
    Job(actions::JobItems),
    /// The Toolbar, with the item its menu opened on, by its id in the workspace's list,
    /// which Customise Toolbar… starts selected; none on its empty areas (decision 92).
    Toolbar { item: Option<&'static str> },
}

/// The context menu at `place`, acting on `target`, hung from `anchor`, the point
/// right-clicked for a right-click (decision 91): the app's items there ([`APP_ITEMS`]) and
/// those tools and utilities add ([`added`]) together, by section and order, a line
/// wherever the section changes ([`built`]). The surround, the app's alone, holds View ›
/// Background's items, a History step's its own ([`STEP`]), a job's row its own ([`JOB`]),
/// and the Browser's empty space Select All, Select None and the browser bar's options
/// ([`browser_items`]), the Toolbar the toolbar menu ([`toolbar_items`]). Each item is its
/// action's, as the menu button's ([`shown`]); in the photo's, a thumbnail's and a job's
/// row's menus an item that cannot run is hidden, but in the first two shown disabled while
/// only the photo's not yet being live stops it, and no item shows its key ([`pared`]). In ⋯ and a step's menu an item that cannot run is drawn
/// disabled with its tip, as in a pull-down. Its items' ids are their actions' ([`chosen`]).
pub fn context(
    ctx: &egui::Context,
    place: Place,
    target: &Target,
    keymap: &Keymap,
    state: &State,
    anchor: Rect,
) -> popup::Request {
    let tools: Vec<_> = apertrust_tools::TOOLS
        .iter()
        .map(|tool| tool.definition())
        .collect();
    let added = match place {
        Place::Open(open) => added(open, target, &tools, apertrust_tools::utility::UTILITIES),
        Place::Surround
        | Place::Step
        | Place::Browser
        | Place::Job
        | Place::Toolbar
        | Place::TabBar => Vec::new(),
    };
    let (os, tr) = (ctx.os(), translator(ctx));
    // The rating's and the labels' items carry the person's notes.
    let steps = Steps {
        notes: apertrust_ui::components::rating_notes(ctx),
        ..Steps::default()
    };
    built(
        place,
        target,
        &added,
        keymap,
        state,
        &steps,
        (os, &tr),
        anchor,
    )
}

/// The entries of `tool`'s ⋯, its header's options (decisions 91 and 93): the app's
/// editing items first, Reset where it has ↺, then Copy Settings and Paste Settings on a
/// processing tool ([`APP_ITEMS`]), and the items it declares at `Place::Options` after
/// them, each its registry action's, built as [`context`] builds every menu, enabled from
/// `state`, an item that cannot run drawn disabled with its tip, each saying in its tip
/// what it does where the registry words it ([`actions::options_tip`]). Reset is enabled
/// as ↺ is by the header (`tool_panel::header::header`). None for a utility with no ↺
/// that declares none; the shell adds the layout's items after them ([`layout_items`]).
pub fn options(
    ctx: &egui::Context,
    tool: &'static str,
    keymap: &Keymap,
    state: &State,
) -> Vec<popup::Entry> {
    let place = Place::Open(apertrust_tools::Place::Options);
    context(
        ctx,
        place,
        &Target::Tool(tool),
        keymap,
        state,
        Rect::NOTHING,
    )
    .entries
}

/// A tab shown, as ⋯'s Move Tool to Tab ▸ and Show Tool in Tab ▸ list it: its name in the
/// interface's language, and whether it takes a tool, every tab but one still to come
/// (`layout::Workspace::receiving`).
pub struct TabItem {
    pub name: String,
    pub enabled: bool,
}

/// The layout's items in `tool`'s ⋯ (decisions 83 and 96), last, after its own: where
/// `state.section` says it is in a tab, Pin Tool, or Unpin Tool where it is pinned, Move
/// Tool Up and Move Tool Down, Move Tool to Tab ▸ with each of `tabs` by name and Remove
/// Tool; where it is hidden, Show Tool in Tab ▸ alone. Each item is its registry action's,
/// enabled as it can run: Move Tool Up is disabled first in its list, the pinned one or
/// the scrolling one, and Move Tool Down last, each saying so; a tab is disabled where it
/// holds the tool or takes none, the latter saying it comes in a later version; Remove
/// Tool says what it does, and for Export, which every workspace keeps, why it cannot.
/// None where the tool has no place in the workspace.
pub fn layout_items(
    ctx: &egui::Context,
    tool: &str,
    keymap: &Keymap,
    state: &State,
    tabs: &[TabItem],
) -> Vec<popup::Entry> {
    let Some(placing) = state.section else {
        return Vec::new();
    };
    let (os, tr) = (ctx.os(), translator(ctx));
    let steps = Steps::default();
    let item = |id: ActionId| action_item(id, keymap, state, &steps, os, &tr);
    let to_tab = |(i, tab): (usize, &TabItem)| {
        let mut item = item(*ActionId::SECTION_MOVE_TO_TAB.get(i)?)?;
        item.text = tab.name.clone();
        if !tab.enabled {
            let mut args = Args::new();
            args.set("tab", tab.name.as_str());
            item = item.tip(tr.text_with("panel-tab-later", Some(&args)));
        }
        Some(popup::Entry::from(item))
    };
    let tabs: Vec<popup::Entry> = tabs.iter().enumerate().filter_map(to_tab).collect();
    let title = if placing.hidden {
        "menu-section-show-in-tab"
    } else {
        "menu-section-move-to-tab"
    };
    let submenu = popup::Submenu::new(title, tr.text(title), tabs).into();
    if placing.hidden {
        return vec![submenu];
    }
    let mut entries = Vec::new();
    if let Some(mut pin) = item(ActionId::SECTION_PIN) {
        pin.text = tr.text(actions::section_words(ActionId::SECTION_PIN, placing));
        entries.push(pin.into());
    }
    // Move Tool Up and Move Tool Down, each disabled at its end of the tool's list, saying so.
    let list = if placing.pinned { "pinned" } else { "other" };
    let ends = [
        (
            ActionId::SECTION_MOVE_UP,
            placing.up,
            "section-move-up-first",
        ),
        (
            ActionId::SECTION_MOVE_DOWN,
            placing.down,
            "section-move-down-last",
        ),
    ];
    for (id, can, why) in ends {
        let Some(mut moves) = item(id) else {
            continue;
        };
        if !can {
            let mut args = Args::new();
            args.set("tool", crate::tool_panel::header::title(&tr, tool));
            args.set("list", list);
            moves = moves.tip(tr.text_with(why, Some(&args)));
        }
        entries.push(moves.into());
    }
    entries.push(submenu);
    if let Some(hide) = item(ActionId::SECTION_HIDE) {
        let tip = if placing.removable {
            let mut args = Args::new();
            args.set("tool", crate::tool_panel::header::title(&tr, tool));
            tr.text_with("section-hide-tip", Some(&args))
        } else {
            tr.text("section-hide-export")
        };
        entries.push(hide.tip(tip).into());
    }
    entries
}

/// The app's items first in the Tools panel's ⋮ (decision 96), before the tab bar's own:
/// Find Tool…, with its keys, and Show Hidden Tools, as the menu button's menu draws an
/// item ([`shown`]), Show Hidden Tools' tip `tip` where the dot on ⋮ or `--conf` says why
/// ("Hidden tools change this photo: Exposure"); then Workspace ▸, View › Workspace's
/// submenu with `workspaces`, the one shown checked, each item its `workspace-<id>`, so a
/// choice runs as the menu's does ([`chosen`]); then `add`, the tab bar's menu's Add Tool ▸
/// for the tab shown where it takes a tool ([`add_tool`]); then Position ▸, View › Tools
/// Panel Position's items, the one in use checked. The tab bar's menu's other items join
/// them with that menu.
pub fn tools_panel(
    ctx: &egui::Context,
    keymap: &Keymap,
    state: &State,
    tip: Option<&str>,
    workspaces: &[WorkspaceItem],
    add: Option<popup::Entry>,
) -> Vec<popup::Entry> {
    let (os, tr) = (ctx.os(), translator(ctx));
    let steps = Steps::default();
    let find = action_item(ActionId::FIND_TOOL, keymap, state, &steps, os, &tr);
    let item = action_item(ActionId::SHOW_HIDDEN_TOOLS, keymap, state, &steps, os, &tr);
    let item = item.map(|item| match tip {
        Some(tip) => item.tip(tip),
        None => item,
    });
    let lists = Lists {
        recents: &[],
        workspaces,
    };
    let workspace = drawn(&WORKSPACE, os, keymap, state, lists, &steps, &tr);
    let position = drawn(&TOOLS_PANEL_POSITION, os, keymap, state, lists, &steps, &tr);
    let position = popup::Submenu::new(
        "tools-panel-position",
        tr.text("tools-panel-position"),
        position.entries,
    );
    let entries = find.into_iter().chain(item).map(Into::into);
    let entries = entries.chain([workspace.into()]).chain(add);
    entries.chain([position.into()]).collect()
}

/// One tool Add Tool ▸ lists (decision 96): its id, its name in the interface's language,
/// and where it is, the name of the tab holding it, or Hidden.
pub struct AddTool {
    pub tool: &'static str,
    pub name: String,
    pub place: String,
}

/// What joins an Add Tool ▸ item's action and its tool in its id ([`add_tool`],
/// [`tool_added`]).
const ADDED: char = '/';

/// Add Tool ▸, the tab bar's menu's, in the Tools panel's ⋮ too (decision 96), adding to
/// the tab shown at `tab`: `tools` as `layout::Workspace::addable` lists them, under a
/// heading, drawn in `text_secondary`, wherever their place changes, the tab holding them
/// or Hidden. Each item runs `section-move-to-tab-<tab + 1>` on its tool, as its ⋯'s Move
/// Tool to Tab ▸ or Show Tool in Tab ▸ does, its id saying both ([`tool_added`]). With
/// nothing to list, an item drawn disabled, saying why.
pub fn add_tool(ctx: &egui::Context, tab: usize, tools: &[AddTool]) -> popup::Entry {
    let tr = translator(ctx);
    let title = "tab-add-tool";
    let action = ActionId::SECTION_MOVE_TO_TAB.get(tab).map(|id| id.0);
    let (Some(action), false) = (action, tools.is_empty()) else {
        let item = popup::Item::new(title, tr.text(title)).enabled(false);
        return item.tip(tr.text("tab-add-tool-none")).into();
    };
    let mut entries = Vec::new();
    let mut place = None;
    for tool in tools {
        if place != Some(&tool.place) {
            entries.push(popup::Entry::Heading(tool.place.clone()));
            place = Some(&tool.place);
        }
        let id = format!("{action}{ADDED}{}", tool.tool);
        entries.push(popup::Item::new(id, tool.name.as_str()).into());
    }
    popup::Submenu::new(title, tr.text(title), entries).into()
}

/// The tab, by its place among the tabs shown, and the tool of the Add Tool ▸ item `id`
/// ([`add_tool`]); none for any other item.
pub fn tool_added(id: &str) -> Option<(usize, &'static str)> {
    let (action, tool) = id.split_once(ADDED)?;
    let tab = (ActionId::SECTION_MOVE_TO_TAB.iter()).position(|id| id.0 == action)?;
    let tool = crate::layout::known()
        .into_iter()
        .find(|known| *known == tool)?;
    Some((tab, tool))
}

/// The tab bar's menu (decision 96; [`Place::TabBar`]), hung from `anchor`: `add`, its Add
/// Tool ▸ ([`add_tool`]). Find Tool…, Show Hidden Tools, Workspace ▸, Reset Tab and
/// Processing Order join it later, as ⋮ holds the first three already.
pub fn tab_bar(ctx: &egui::Context, add: popup::Entry, anchor: Rect) -> popup::Request {
    let tr = translator(ctx);
    let name = name(Place::TabBar, &Target::App, &tr);
    popup::Request::pull_down(anchor, name, vec![add])
}

/// Rating ▸'s actions in the photo's and a thumbnail's menus, as Photo › Rating holds them.
const RATING_ACTIONS: [&str; 7] = [
    ActionId::RATING[0].0,
    ActionId::RATING[1].0,
    ActionId::RATING[2].0,
    ActionId::RATING[3].0,
    ActionId::RATING[4].0,
    ActionId::RATING[5].0,
    ActionId::REJECT.0,
];

/// Colour Label ▸'s actions there, as Photo › Colour Label holds them.
const LABEL_ACTIONS: [&str; 6] = [
    ActionId::LABEL[0].0,
    ActionId::LABEL[1].0,
    ActionId::LABEL[2].0,
    ActionId::LABEL[3].0,
    ActionId::LABEL[4].0,
    ActionId::LABEL_CLEAR.0,
];

/// A rating's submenu at `place`, in Edit's section at `order` (decision 110), below a tool's
/// 200: the app's own global actions.
const fn rating_item(
    place: apertrust_tools::Place,
    order: u32,
    actions: &'static [&'static str],
    title: &'static str,
) -> MenuItem {
    MenuItem {
        place,
        section: Section::EDIT,
        order,
        entry: MenuEntry::Submenu { title, actions },
    }
}

/// The customise menu's Add ▸, its id, and what its items' ids start with before the item
/// they add ([`customise`], [`toolbar_added`]).
pub const TOOLBAR_ADD: &str = "toolbar-add";

/// The customise menu (decision 92; `docs/gui.md`, The customise mode), hung from `anchor`:
/// on an item, `state.toolbar_place`, Move Left, Move Right and Remove from Toolbar, a line;
/// then Add ▸, a line, Reset Toolbar, Toolbar Labels, checked while on, a line, and Done.
/// Every item is its registry action's, but Add ▸'s, each the mode's own id ([`add_entry`]);
/// none shows its keys, as context menus show none.
pub fn customise(
    keymap: &Keymap,
    state: &State,
    os: OperatingSystem,
    tr: &Translator,
    placed: &[&str],
    anchor: Rect,
) -> popup::Request {
    let steps = Steps::default();
    let item = |id: ActionId| -> Option<popup::Entry> {
        let item = action_item(id, keymap, state, &steps, os, tr)?;
        let item = popup::Item {
            shortcut: None,
            ..item
        };
        Some(item.into())
    };
    let mut entries: Vec<popup::Entry> = Vec::new();
    if state.toolbar_place.is_some() {
        let moves = [
            ActionId::TOOLBAR_MOVE_LEFT,
            ActionId::TOOLBAR_MOVE_RIGHT,
            ActionId::TOOLBAR_REMOVE,
        ];
        entries.extend(moves.into_iter().filter_map(item));
        entries.push(popup::Entry::Separator);
    }
    entries.push(add_entry(tr, placed));
    entries.push(popup::Entry::Separator);
    let rest = [ActionId::RESET_TOOLBAR, ActionId::TOOLBAR_LABELS];
    entries.extend(rest.into_iter().filter_map(item));
    entries.push(popup::Entry::Separator);
    entries.extend(item(ActionId::TOOLBAR_DONE));
    popup::Request::pull_down(anchor, tr.text("action-customise-toolbar"), entries)
}

/// Add ▸ (decision 92): what `placed`, the draft, does not hold of what can be placed, in
/// its order: the parts, a line, the app's own actions; a line, then a submenu for each tool
/// with an item not placed, titled by the tool's title; a line, then Space and Flexible
/// Space, always. A group left empty is left out with its line.
pub fn add_entry(tr: &Translator, placed: &[&str]) -> popup::Entry {
    use crate::toolbar::{self, Kind, Placeable};
    let open = |item: &&Placeable| item.kind == Kind::Spacing || !placed.contains(&item.id);
    let add = |item: &Placeable| -> popup::Entry {
        let id = format!("{TOOLBAR_ADD}{ADDED}{}", item.id);
        popup::Item::new(id, add_words(tr, item.id)).into()
    };
    let of = |kind: Kind| -> Vec<popup::Entry> {
        let items = toolbar::set().iter().filter(open);
        items.filter(|item| item.kind == kind).map(add).collect()
    };
    // A submenu per tool with an item left, in the set's order.
    let mut tools: Vec<&'static str> = Vec::new();
    for item in toolbar::set().iter().filter(open) {
        if let Kind::Tool(tool) = item.kind
            && !tools.contains(&tool)
        {
            tools.push(tool);
        }
    }
    let tools: Vec<popup::Entry> = (tools.into_iter())
        .map(|tool| {
            let id = format!("{TOOLBAR_ADD}{ADDED}tool-{tool}");
            let title = crate::tool_panel::header::title(tr, tool);
            popup::Submenu::new(id, title, of(Kind::Tool(tool))).into()
        })
        .collect();
    let groups = [of(Kind::Part), of(Kind::App), tools, of(Kind::Spacing)];
    let mut entries: Vec<popup::Entry> = Vec::new();
    for group in groups.into_iter().filter(|group| !group.is_empty()) {
        if !entries.is_empty() {
            entries.push(popup::Entry::Separator);
        }
        entries.extend(group);
    }
    popup::Submenu::new(TOOLBAR_ADD, tr.text("toolbar-add"), entries).into()
}

/// What Add ▸ calls the item `id`: a part or a spacing by its own words, Jobs Progress for
/// the jobs, since Jobs is View › Jobs's; an action by its message.
pub fn add_words(tr: &Translator, id: &str) -> String {
    match id {
        "jobs" => tr.text("toolbar-jobs-progress"),
        "save-state" => tr.text("toolbar-save-state"),
        "space" => tr.text("toolbar-space"),
        "flexible-space" => tr.text("toolbar-flexible-space"),
        id => crate::toolbar::words(id).map_or_else(|| id.to_owned(), |w| tr.text(w)),
    }
}

/// The item the Add ▸ item `id` adds ([`add_entry`]); none for any other item, or one
/// naming what cannot be placed.
pub fn toolbar_added(id: &str) -> Option<&'static str> {
    let (action, item) = id.split_once(ADDED)?;
    if action != TOOLBAR_ADD {
        return None;
    }
    let set = crate::toolbar::set().iter();
    set.map(|placed| placed.id).find(|placed| *placed == item)
}

/// The app's items in the places open to tools' (decision 91), declared as the tools'
/// are: the photo's and a thumbnail's Rating ▸ and Colour Label ▸ (decision 110), the
/// photo's Export… and Background ▸, View › Background's items as a submenu, a
/// thumbnail's Export…, and in a tool's ⋯ Reset, Copy Settings and Paste Settings, first,
/// as far as they apply to its tool ([`applies`]), each in Edit's section below order 200,
/// where a tool's own start. Copy Edit and Apply Edit join the photo's Edit section once
/// built, Show in Finder and Show in Folder once built; the photo's and a thumbnail's
/// Reset is History's. The app's are held to no other section's rule.
pub static APP_ITEMS: [MenuItem; 10] = [
    rating_item(
        apertrust_tools::Place::Photo,
        150,
        &RATING_ACTIONS,
        RATING.title,
    ),
    rating_item(
        apertrust_tools::Place::Photo,
        160,
        &LABEL_ACTIONS,
        COLOUR_LABEL.title,
    ),
    rating_item(
        apertrust_tools::Place::Thumbnail,
        150,
        &RATING_ACTIONS,
        RATING.title,
    ),
    rating_item(
        apertrust_tools::Place::Thumbnail,
        160,
        &LABEL_ACTIONS,
        COLOUR_LABEL.title,
    ),
    MenuItem {
        place: apertrust_tools::Place::Photo,
        section: Section::EXPORT,
        order: 100,
        entry: MenuEntry::Action(ActionId::EXPORT.0),
    },
    MenuItem {
        place: apertrust_tools::Place::Photo,
        section: Section::VIEW,
        order: 100,
        entry: MenuEntry::Submenu {
            title: BACKGROUND.title,
            actions: &[
                ActionId::BACKGROUND[0].0,
                ActionId::BACKGROUND[1].0,
                ActionId::BACKGROUND[2].0,
                ActionId::BACKGROUND[3].0,
                ActionId::BACKGROUND[4].0,
                ActionId::BACKGROUND[5].0,
            ],
        },
    },
    MenuItem {
        place: apertrust_tools::Place::Thumbnail,
        section: Section::EXPORT,
        order: 100,
        entry: MenuEntry::Action(ActionId::EXPORT.0),
    },
    MenuItem {
        place: apertrust_tools::Place::Options,
        section: Section::EDIT,
        order: 100,
        entry: MenuEntry::Action(ActionId::SECTION_RESET.0),
    },
    // Below 200, where a tool's own items in Edit's section start (decision 91).
    MenuItem {
        place: apertrust_tools::Place::Options,
        section: Section::EDIT,
        order: 110,
        entry: MenuEntry::Action(ActionId::SECTION_COPY_SETTINGS.0),
    },
    MenuItem {
        place: apertrust_tools::Place::Options,
        section: Section::EDIT,
        order: 120,
        entry: MenuEntry::Action(ActionId::SECTION_PASTE_SETTINGS.0),
    },
];

/// One item of a context menu with its actions by their registry ids, at its section and
/// order: an action alone, or a submenu's, under its title.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Added {
    section: Section,
    order: u32,
    /// A submenu's title, a message id; none for an action alone.
    title: Option<&'static str>,
    actions: Vec<String>,
}

impl Added {
    /// `item`, each of its actions' ids as `id` gives it.
    fn of(item: &MenuItem, id: &dyn Fn(&str) -> String) -> Added {
        let title = match item.entry {
            MenuEntry::Action(_) => None,
            MenuEntry::Submenu { title, .. } => Some(title),
        };
        Added {
            section: item.section,
            order: item.order,
            title,
            actions: item
                .entry
                .actions()
                .iter()
                .map(|action| id(action))
                .collect(),
        }
    }
}

/// The app's items at `place` for `target` ([`APP_ITEMS`]), those that apply to it
/// ([`applies`]).
fn app_items(place: apertrust_tools::Place, target: &Target) -> Vec<Added> {
    let items = APP_ITEMS
        .iter()
        .filter(|item| item.place == place && applies(item, target));
    items
        .map(|item| Added::of(item, &|id| id.to_string()))
        .collect()
}

/// Whether the app's `item` applies to `target`: in a tool's ⋯, Reset where its header
/// has ↺, every processing tool's and some utilities', and Copy Settings and Paste
/// Settings on a processing tool alone, a utility holding none of the photo's settings;
/// anywhere else, always.
fn applies(item: &MenuItem, target: &Target) -> bool {
    let Target::Tool(tool) = *target else {
        return true;
    };
    let utility = apertrust_tools::utility::utility(tool);
    match item.entry {
        MenuEntry::Action(id) if id == ActionId::SECTION_RESET.0 => {
            utility.is_none_or(|utility| utility.tool.reset != apertrust_tools::Reset::None)
        }
        MenuEntry::Action(id)
            if id == ActionId::SECTION_COPY_SETTINGS.0
                || id == ActionId::SECTION_PASTE_SETTINGS.0 =>
        {
            utility.is_none()
        }
        _ => true,
    }
}

/// The items `tools` and `utilities` add to `place` for `target`, by their registry actions'
/// ids: a tool's action is `tool-<tool>-<action>`, a utility's its own. In ⋯ only its own
/// tool's join.
fn added(
    place: apertrust_tools::Place,
    target: &Target,
    tools: &[&apertrust_tools::ProcessingDefinition],
    utilities: &[apertrust_tools::utility::UtilityDefinition],
) -> Vec<Added> {
    let joins = |id: &str| {
        place != apertrust_tools::Place::Options || matches!(target, Target::Tool(t) if *t == id)
    };
    let at = |items: &'static [MenuItem], id: &dyn Fn(&str) -> String| {
        let items = items.iter().filter(move |item| item.place == place);
        items.map(|item| Added::of(item, id)).collect::<Vec<_>>()
    };
    let tools = tools
        .iter()
        .filter(|tool| joins(tool.tool.id))
        .flat_map(|tool| {
            at(tool.tool.menus, &|action| {
                format!("tool-{}-{action}", tool.tool.id)
            })
        });
    let utilities = (utilities.iter())
        .filter(|utility| joins(utility.tool.id))
        .flat_map(|utility| at(utility.tool.menus, &|action| action.to_string()));
    tools.chain(utilities).collect()
}

/// [`context`]'s menu with the app's items at `place` and `added`, sorted by section and
/// order, a line wherever the section changes. An action the registry does not declare is
/// left out, and in a thumbnail's menu one that acts on one photo alone while several are
/// selected ([`ONE_PHOTO`]); so is a submenu left with none.
#[expect(
    clippy::too_many_arguments,
    reason = "the menu's place, target and state"
)]
fn built(
    place: Place,
    target: &Target,
    added: &[Added],
    keymap: &Keymap,
    state: &State,
    steps: &Steps,
    (os, tr): (OperatingSystem, &Translator),
    anchor: Rect,
) -> popup::Request {
    if let Place::Browser | Place::Toolbar = place {
        let entries = match (place, target) {
            // An item's own menu first, where its action has one (decision 92).
            (Place::Toolbar, Target::Toolbar { item }) => {
                let own = item.and_then(action_menu).map(|menu| {
                    let lists = Lists::default();
                    let drawn = drawn(menu.own, os, keymap, state, lists, steps, tr);
                    keyless(drawn.entries)
                });
                let mut entries = own.unwrap_or_default();
                if !entries.is_empty() {
                    entries.push(popup::Entry::Separator);
                }
                entries.extend(toolbar_items(keymap, state, os, tr));
                entries
            }
            (Place::Toolbar, _) => toolbar_items(keymap, state, os, tr),
            _ => browser_items(keymap, state, os, tr),
        };
        return popup::Request::pull_down(anchor, name(place, target, tr), entries);
    }
    let Place::Open(open) = place else {
        let lists = Lists::default();
        let entries = match place {
            // What its job allows, the rest hidden, as the photo's menu hides them.
            Place::Job => {
                let job = match target {
                    Target::Job(job) => Some(*job),
                    _ => None,
                };
                let state = State { job, ..*state };
                pared(
                    drawn(&JOB, os, keymap, &state, lists, steps, tr).entries,
                    false,
                )
            }
            // Its items list the workspace's tools, which [`tab_bar`] is handed.
            Place::TabBar => Vec::new(),
            _ => {
                let menu = match place {
                    Place::Step => &STEP,
                    _ => &BACKGROUND,
                };
                let mut entries = drawn(menu, os, keymap, state, lists, steps, tr).entries;
                // A step's items say what they do, as ⋯'s do (decision 93).
                for entry in entries.iter_mut().filter(|_| place == Place::Step) {
                    if let popup::Entry::Item(item) = entry
                        && let Some(tip) =
                            chosen(&item.id).and_then(|id| actions::options_tip(id, state))
                    {
                        item.tip = Some(tr.text(tip));
                    }
                }
                entries
            }
        };
        return popup::Request::pull_down(anchor, name(place, target, tr), entries);
    };
    let several = *target == Target::Selection && state.photos > 1;
    let options = open == apertrust_tools::Place::Options;
    let item = |id: &String| {
        let id = chosen(id).filter(|id| !(several && ONE_PHOTO.contains(id)))?;
        let item = action_item(id, keymap, state, steps, os, tr)?;
        // In ⋯ an item says what it does, as a pull-down's items do (decision 93).
        Some(match actions::options_tip(id, state).filter(|_| options) {
            Some(tip) => item.tip(tr.text(tip)),
            None => item,
        })
    };
    let all = app_items(open, target);
    let all = all.iter().chain(added).filter_map(|added| {
        let entry = match added.title {
            None => item(added.actions.first()?)?.into(),
            Some(title) => {
                let items = added.actions.iter().filter_map(item).map(Into::into);
                let items: Vec<popup::Entry> = items.collect();
                if items.is_empty() {
                    return None;
                }
                popup::Submenu::new(title, tr.text(title), items).into()
            }
        };
        Some((added.section, added.order, entry))
    });
    let mut items: Vec<(Section, u32, popup::Entry)> = all.collect();
    items.sort_by_key(|(section, order, _)| (*section, *order));
    let mut entries = Vec::new();
    let mut last = None;
    for (section, _, entry) in items {
        if last.is_some_and(|last| last != section) {
            entries.push(popup::Entry::Separator);
        }
        last = Some(section);
        entries.push(entry);
    }
    if let apertrust_tools::Place::Photo | apertrust_tools::Place::Thumbnail = open {
        // A photo open for viewing only never takes what waits for it to go live.
        entries = pared(entries, state.waiting && !state.view_only);
    }
    popup::Request::pull_down(anchor, name(place, target, tr), entries)
}

/// The Browser's own menu, on its empty space (decision 91): Select All and Select None,
/// a line, then the browser bar's options, built from the list the browser bar builds its
/// own from ([`BrowserBarAction::OPTIONS`]), so the two hold the same items: Show Labels,
/// then Position ▸. Each item is its registry action's, drawn disabled where it cannot
/// run, as the menu bar draws it: with no photos Show Labels rests, as View › Show Labels
/// does, where the browser bar's own menu keeps it. None shows its keys, as the browser
/// bar's and macOS's context menus show none.
fn browser_items(
    keymap: &Keymap,
    state: &State,
    os: OperatingSystem,
    tr: &Translator,
) -> Vec<popup::Entry> {
    let steps = Steps::default();
    let item = |id: ActionId| {
        let item = action_item(id, keymap, state, &steps, os, tr)?;
        Some(popup::Entry::Item(popup::Item {
            shortcut: None,
            ..item
        }))
    };
    let chosen = |action: &BrowserBarAction| chosen(action.id()).and_then(item);
    let mut entries: Vec<popup::Entry> = [ActionId::SELECT_ALL, ActionId::SELECT_NONE]
        .into_iter()
        .filter_map(item)
        .collect();
    entries.push(popup::Entry::Separator);
    entries.extend(
        BrowserBarAction::OPTIONS
            .iter()
            .filter_map(|option| match *option {
                BarOption::Choice(action) => chosen(&action),
                BarOption::Submenu { title, choices } => {
                    let items = choices.iter().filter_map(chosen).collect();
                    Some(popup::Submenu::new(title, tr.text(title), items).into())
                }
            }),
    );
    entries
}

/// The toolbar menu (decision 92), on a right-click anywhere on the Toolbar: Toolbar Labels,
/// checked while on, and Customise Toolbar…. Nothing in it changes the arrangement, which,
/// Reset Toolbar included, is the customise mode's alone. Each item is its registry
/// action's; none shows its keys, as context menus show none.
fn toolbar_items(
    keymap: &Keymap,
    state: &State,
    os: OperatingSystem,
    tr: &Translator,
) -> Vec<popup::Entry> {
    let steps = Steps::default();
    let item = |id: ActionId| {
        let item = action_item(id, keymap, state, &steps, os, tr)?;
        Some(popup::Item {
            shortcut: None,
            ..item
        })
    };
    let items = [ActionId::TOOLBAR_LABELS, ActionId::CUSTOMISE_TOOLBAR];
    items.into_iter().filter_map(item).map(Into::into).collect()
}

/// `entries` with no keys, as context menus show none, a submenu's too.
fn keyless(entries: Vec<popup::Entry>) -> Vec<popup::Entry> {
    (entries.into_iter())
        .map(|entry| match entry {
            popup::Entry::Item(item) => popup::Entry::Item(popup::Item {
                shortcut: None,
                ..item
            }),
            popup::Entry::Submenu(submenu) => popup::Entry::Submenu(popup::Submenu {
                entries: keyless(submenu.entries),
                ..submenu
            }),
            other => other,
        })
        .collect()
}

/// The actions a thumbnail's menu hides while several photos are selected, since they act
/// on one photo alone (decision 91): Reset, whose `Command::Reset` resets the open photo
/// only, until resetting several is decided.
const ONE_PHOTO: [ActionId; 1] = [ActionId::RESET];

/// The item `chosen` in a thumbnail's menu, unless `selected` photos are several and it
/// acts on one alone: a menu opened on one photo can outlast a selection grown while it was
/// open, and its stale Reset must not run.
pub(crate) fn chosen_on_thumbnail(chosen: ActionId, selected: usize) -> Option<ActionId> {
    (selected <= 1 || !ONE_PHOTO.contains(&chosen)).then_some(chosen)
}

/// What screen readers call the menu at `place`: the surround's is Background, as View ›
/// Background's submenu is; the Browser's empty space's Browser, as its list is; ⋯'s its
/// tool's or utility's options, as its button is; a History step's the step by its number,
/// "Step 3"; a job's row's Job; the Toolbar's Toolbar, as the panel is; the tab bar's the
/// Tools panel's tabs, as their list is.
fn name(place: Place, target: &Target, tr: &Translator) -> String {
    match (place, target) {
        (Place::Surround, _) => tr.text(BACKGROUND.title),
        (Place::Browser, _) => tr.text("browser"),
        // An item's own menu is named for it, as its submenu under » is.
        (Place::Toolbar, Target::Toolbar { item: Some(item) }) if action_menu(item).is_some() => {
            action_menu(item).map_or_default(|menu| tr.text(menu.folded.title))
        }
        (Place::Toolbar, _) => tr.text("toolbar"),
        (Place::Step, target) => {
            let mut args = Args::new();
            if let Target::Step { number } = target {
                args.set("number", *number);
            }
            tr.text_with(STEP.title, Some(&args))
        }
        (Place::Job, _) => tr.text(JOB.title),
        (Place::TabBar, _) => tr.text("tools-panel-tabs"),
        (Place::Open(apertrust_tools::Place::Photo), _) => tr.text("context-menu-photo"),
        (Place::Open(apertrust_tools::Place::Thumbnail), _) => tr.text("context-menu-thumbnail"),
        (Place::Open(apertrust_tools::Place::Options), target) => {
            let tool = match target {
                Target::Tool(id) if apertrust_tools::utility::utility(id).is_some() => {
                    tr.text(&format!("section-{id}"))
                }
                Target::Tool(tool) => tr.text(&apertrust_tools::messages::title(tool)),
                _ => String::new(),
            };
            let mut args = Args::new();
            args.set("section", tool);
            tr.text_with("section-options", Some(&args))
        }
    }
}

/// `entries` as the photo's and a thumbnail's menus show them (decision 91), as macOS's
/// context menus do: with no keys, and an item that cannot run hidden, unless the photo
/// `waits` to become live and nothing else stops it, no tip saying why
/// ([`actions::why_unavailable`]), when it is shown disabled, since it runs in a moment. A
/// submenu left with nothing is hidden too, and lines left at an end or beside another go.
fn pared(entries: Vec<popup::Entry>, waits: bool) -> Vec<popup::Entry> {
    let mut kept = Vec::new();
    for entry in entries {
        let entry = match entry {
            popup::Entry::Item(item) if !item.enabled && (!waits || item.tip.is_some()) => {
                continue;
            }
            popup::Entry::Item(item) => popup::Entry::Item(popup::Item {
                shortcut: None,
                ..item
            }),
            popup::Entry::Submenu(submenu) => {
                let entries = pared(submenu.entries, waits);
                if entries.iter().all(|e| matches!(e, popup::Entry::Separator)) {
                    continue;
                }
                popup::Entry::Submenu(popup::Submenu { entries, ..submenu })
            }
            popup::Entry::Separator => {
                if matches!(kept.last(), None | Some(popup::Entry::Separator)) {
                    continue;
                }
                popup::Entry::Separator
            }
            heading @ popup::Entry::Heading(_) => heading,
        };
        kept.push(entry);
    }
    if matches!(kept.last(), Some(popup::Entry::Separator)) {
        kept.pop();
    }
    kept
}

/// `id`'s item, as a menu shows it ([`shown`]): its words, enabled exactly when it can run
/// where it is, the keymap's first key, a check mark where it turns something on or
/// chooses one of a set, and why it cannot run where something says; none for an action
/// the registry does not declare.
fn action_item(
    id: ActionId,
    keymap: &Keymap,
    state: &State,
    steps: &Steps,
    os: OperatingSystem,
    tr: &Translator,
) -> Option<popup::Item> {
    let action = actions::action(id)?;
    let shown = shown(id, keymap, state, Focus::None);
    let mut item = popup::Item::new(id.0, words(action, steps, state, tr)).enabled(shown.enabled);
    if let Some(key) = shown.key {
        item = item.shortcut(key.spell(os, tr));
    }
    if let Some(on) = action.checked(state) {
        item = item.checked(on);
    }
    if let Some(why) = actions::why_unavailable(id, state) {
        item = item.tip(match why {
            actions::SET_BY_CONF => crate::tool_panel::utility::overridden(tr),
            why => tr.text(why),
        });
    }
    Some(item)
}

/// `menu` as a submenu of the menu button's menu, its id its title's message id; one that
/// lists what the app hands in holds `lists` ([`listed`]), and Undo and Redo name `steps`.
fn drawn(
    menu: &'static Menu,
    os: OperatingSystem,
    keymap: &Keymap,
    state: &State,
    lists: Lists<'_>,
    steps: &Steps,
    tr: &Translator,
) -> popup::Submenu {
    if self::lists(menu) {
        let listed = listed(menu, os, keymap, state, lists, tr, Focus::None);
        let entries = listed.into_iter().map(|listed| match listed {
            Listed::Item {
                id,
                words,
                tip,
                shown,
                checked,
            } => {
                let mut item = popup::Item::new(id.0, words).enabled(shown.enabled);
                if let Some(key) = shown.key {
                    item = item.shortcut(key.spell(os, tr));
                }
                if let Some(tip) = tip {
                    item = item.tip(tip);
                }
                if let Some(on) = checked {
                    item = item.checked(on);
                }
                item.into()
            }
            Listed::Separator => popup::Entry::Separator,
        });
        return popup::Submenu::new(menu.title, tr.text(menu.title), entries.collect());
    }
    let mut entries = Vec::new();
    for (i, group) in groups(menu, os).into_iter().enumerate() {
        if i > 0 {
            entries.push(popup::Entry::Separator);
        }
        for entry in group {
            match entry {
                Entry::Action(id, _) => {
                    entries.extend(action_item(*id, keymap, state, steps, os, tr).map(Into::into));
                }
                Entry::Submenu(inner) => {
                    entries.push(drawn(inner, os, keymap, state, lists, steps, tr).into());
                }
                // The Mac's alone, which `groups` leaves out elsewhere; the lists are in
                // menus of their own ([`listed`]).
                Entry::System(_) | Entry::Recents | Entry::Workspaces => {}
            }
        }
    }
    popup::Submenu::new(menu.title, tr.text(menu.title), entries)
}

/// The action of the item chosen in the menu button's menu, by its id.
pub fn chosen(id: &str) -> Option<ActionId> {
    actions::named(id).map(|a| a.id)
}

#[cfg(target_os = "macos")]
pub use mac::NativeMenus;

/// No native menus off the Mac: Windows and Linux will draw [`MENUS`] in the Toolbar.
#[cfg(not(target_os = "macos"))]
pub enum NativeMenus {}

#[cfg(not(target_os = "macos"))]
impl NativeMenus {
    pub fn install(_: &eframe::egui::Context) -> Option<NativeMenus> {
        None
    }

    pub fn chosen(&self) -> Vec<ActionId> {
        match *self {}
    }

    pub fn update(
        &mut self,
        _: &eframe::egui::Context,
        _: &Keymap,
        _: &State,
        _: Lists<'_>,
        _: &Steps,
    ) {
        match *self {}
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::str::FromStr;
    use std::sync::{Arc, mpsc};

    use apertrust_ui::{Locale, Translator, translator};
    use eframe::egui::{self, Key, os::OperatingSystem};
    use muda::accelerator::{Key as Logical, KeyAccelerator, Modifiers as Held, NamedKey};
    use muda::{
        CheckMenuItem, IsMenuItem, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu,
    };

    use super::{
        Entry, Listed, Lists, Role, Shown, Steps, System, groups, listed, lists, menus,
        names_a_step, runs, shown, words,
    };
    use crate::actions::{self, ActionId, Focus, Keymap, Shortcut, State};

    /// The Mac's menu bar, built from [`super::MENUS`] once the window exists, on the main
    /// thread, and handed to AppKit in place of winit's default menu.
    pub struct NativeMenus {
        /// Kept: dropping it would take the menu bar from AppKit.
        bar: muda::Menu,
        /// Each action's item, with what it shows now.
        items: Vec<Placed>,
        /// The menus whose items follow what the app hands in, Open Recent and View ›
        /// Workspace, each built afresh as what it shows changes.
        listing: Vec<Listing>,
        /// The menus' titles and the system's items, by their message ids.
        titles: Vec<(&'static str, Titled)>,
        /// The language the words are in.
        locale: Locale,
        /// The ids of the items chosen, from muda's event handler, each with whether a
        /// key's repeat chose it.
        chosen: mpsc::Receiver<(MenuId, bool)>,
        /// Whether a key muda refused has been reported.
        refused: bool,
    }

    /// An action's item, where it sits and what it shows.
    struct Placed {
        id: ActionId,
        item: ActionItem,
        menu: Submenu,
        position: usize,
        shown: Shown,
        words: String,
    }

    enum Titled {
        Menu(Submenu),
        System(PredefinedMenuItem),
    }

    enum ActionItem {
        Plain(MenuItem),
        Checked(CheckMenuItem),
    }

    impl ActionItem {
        fn as_item(&self) -> &dyn IsMenuItem {
            match self {
                Self::Plain(item) => item,
                Self::Checked(item) => item,
            }
        }

        fn set_text(&self, text: &str) {
            match self {
                Self::Plain(item) => item.set_text(text),
                Self::Checked(item) => item.set_text(text),
            }
        }

        fn set_enabled(&self, enabled: bool) {
            match self {
                Self::Plain(item) => item.set_enabled(enabled),
                Self::Checked(item) => item.set_enabled(enabled),
            }
        }

        fn set_key_accelerator(&self, key: Option<KeyAccelerator>) -> muda::Result<()> {
            match self {
                Self::Plain(item) => item.set_key_accelerator(key),
                Self::Checked(item) => item.set_key_accelerator(key),
            }
        }
    }

    /// A menu whose items follow what the app hands in, with what it shows now, none until
    /// it is first filled.
    struct Listing {
        menu: &'static super::Menu,
        submenu: Submenu,
        shown: Option<Vec<Listed>>,
        /// Its check items, each with whether it is checked now: muda toggles one as it is
        /// chosen, before the app hears of it, so each update puts every check back, as
        /// [`Placed`]'s are, a choice of the workspace shown changing nothing else.
        checks: Vec<(CheckMenuItem, bool)>,
    }

    impl Listing {
        /// Puts `listed` in place of its items: the actions', the recents' and the
        /// workspaces' items, by their actions' ids, one with a check mark as a check
        /// item, and the lines. A key muda cannot set is left out.
        fn fill(&mut self, listed: &[Listed]) -> muda::Result<()> {
            while self.submenu.remove_at(0).is_some() {}
            self.checks.clear();
            for listed in listed {
                match listed {
                    Listed::Item {
                        id,
                        words,
                        shown,
                        checked,
                        ..
                    } => {
                        let key = shown.key.and_then(key_equivalent);
                        let (enabled, id) = (shown.enabled, id.0);
                        if let Some(checked) = checked {
                            let item = CheckMenuItem::with_id(id, words, enabled, *checked, None);
                            if key.is_some() {
                                item.set_key_accelerator(key)?;
                            }
                            self.submenu.append(&item)?;
                            self.checks.push((item, *checked));
                        } else {
                            let item = MenuItem::with_id(id, words, enabled, None);
                            if key.is_some() {
                                item.set_key_accelerator(key)?;
                            }
                            self.submenu.append(&item)?;
                        }
                    }
                    Listed::Separator => {
                        self.submenu.append(&PredefinedMenuItem::separator())?;
                    }
                }
            }
            Ok(())
        }

        /// Puts each check item's mark back as last filled, whatever a choice of it did.
        fn recheck(&self) {
            for (item, checked) in &self.checks {
                item.set_checked(*checked);
            }
        }
    }

    impl NativeMenus {
        /// Builds the menu bar in the interface's language and hands it to AppKit, the
        /// Window and Help menus as such; None, with a warning, if muda fails. Its items
        /// rest, disabled and without keys, until the first [`NativeMenus::update`].
        pub fn install(ctx: &egui::Context) -> Option<NativeMenus> {
            let built = NativeMenus::build(ctx);
            if let Err(e) = &built {
                tracing::warn!(target: "gpu", "menu bar not built: {e}");
            }
            built.ok()
        }

        fn build(ctx: &egui::Context) -> muda::Result<NativeMenus> {
            let tr = translator(ctx);
            let (sender, chosen) = mpsc::channel();
            let mut built = NativeMenus {
                bar: muda::Menu::new(),
                items: Vec::new(),
                listing: Vec::new(),
                titles: Vec::new(),
                locale: tr.locale(),
                chosen,
                refused: false,
            };
            let mut roles = Vec::new();
            for menu in menus(OperatingSystem::Mac) {
                let submenu = built.submenu(menu, &tr)?;
                built.bar.append(&submenu)?;
                roles.push((menu.role, submenu));
            }
            built.bar.init_for_nsapp();
            // Once the bar is the app's: muda finds them in it.
            for (role, submenu) in &roles {
                match role {
                    Role::Window => submenu.set_as_windows_menu_for_nsapp(),
                    Role::Help => submenu.set_as_help_menu_for_nsapp(),
                    Role::App | Role::Plain => {}
                }
            }
            // A choice wakes egui as an engine event does, and runs after the next frame.
            let ctx = ctx.clone();
            MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
                // Now, while AppKit handles the key event the item answers, if any.
                let repeat = apertrust_display::handling_key_repeat();
                let _ = sender.send((event.id, repeat));
                ctx.request_repaint();
            })));
            Ok(built)
        }

        /// `menu` as a muda submenu, its entries in place, recorded for updates.
        fn submenu(
            &mut self,
            menu: &'static super::Menu,
            tr: &Translator,
        ) -> muda::Result<Submenu> {
            // muda leaves out the `&` of a top-level menu's access key on the Mac.
            let submenu = Submenu::new(tr.text(menu.title), true);
            // Filled by each update, as the lists change.
            if lists(menu) {
                self.listing.push(Listing {
                    menu,
                    submenu: submenu.clone(),
                    shown: None,
                    checks: Vec::new(),
                });
                self.titles
                    .push((menu.title, Titled::Menu(submenu.clone())));
                return Ok(submenu);
            }
            for (i, group) in groups(menu, OperatingSystem::Mac).into_iter().enumerate() {
                if i > 0 {
                    submenu.append(&PredefinedMenuItem::separator())?;
                }
                for entry in group {
                    match entry {
                        Entry::Action(id, _) => {
                            let words =
                                actions::action(*id).map_or(String::new(), |a| tr.text(a.message));
                            let item = MenuItem::with_id(id.0, &words, false, None);
                            let position = submenu.items().len();
                            submenu.append(&item)?;
                            self.items.push(Placed {
                                id: *id,
                                item: ActionItem::Plain(item),
                                menu: submenu.clone(),
                                position,
                                shown: Shown {
                                    enabled: false,
                                    key: None,
                                },
                                words,
                            });
                        }
                        Entry::Submenu(inner) => {
                            let inner = self.submenu(inner, tr)?;
                            submenu.append(&inner)?;
                        }
                        Entry::System(system) => {
                            let item = predefined(*system, &tr.text(system.message()));
                            submenu.append(&item)?;
                            self.titles.push((system.message(), Titled::System(item)));
                        }
                        // In menus of their own, filled by each update.
                        Entry::Recents | Entry::Workspaces => {}
                    }
                }
            }
            self.titles
                .push((menu.title, Titled::Menu(submenu.clone())));
            Ok(submenu)
        }

        /// The actions chosen from the menus since the last call, in order, but for a
        /// press action chosen by a key's repeat ([`runs`]). `App::logic` runs them, each
        /// only if it can still run where it is (`Shell::run`).
        pub fn chosen(&self) -> Vec<ActionId> {
            self.chosen
                .try_iter()
                .filter_map(|(id, repeat)| {
                    let action = actions::named(&id.0)?;
                    runs(action.id, repeat).then_some(action.id)
                })
                .collect()
        }

        /// Brings every item up to date with `keymap`, `state`, the focus and the
        /// language, calling muda only for what changed: a language chosen in Settings
        /// renames every menu, and while a widget has focus no item holds a key it keeps.
        /// Open Recent and View › Workspace list `lists`, each built afresh only when what
        /// it shows changes; Undo and Redo name `steps`.
        pub fn update(
            &mut self,
            ctx: &egui::Context,
            keymap: &Keymap,
            state: &State,
            lists: Lists<'_>,
            steps: &Steps,
        ) {
            let tr = translator(ctx);
            let renamed = tr.locale() != self.locale;
            for placed in &mut self.items {
                if !(renamed || names_a_step(placed.id)) {
                    continue;
                }
                let Some(action) = actions::action(placed.id) else {
                    continue;
                };
                let now = words(action, steps, state, &tr);
                if now != placed.words {
                    placed.item.set_text(&now);
                    placed.words = now;
                }
            }
            if renamed {
                self.locale = tr.locale();
                for (message, titled) in &self.titles {
                    match titled {
                        Titled::Menu(menu) => menu.set_text(tr.text(message)),
                        Titled::System(item) => item.set_text(tr.text(message)),
                    }
                }
            }
            let focus = Focus::of(ctx);
            for placed in &mut self.items {
                let now = shown(placed.id, keymap, state, focus);
                if let Some(checked) =
                    actions::action(placed.id).and_then(|action| action.checked(state))
                    && let Err(error) = placed.set_checked(checked)
                {
                    tracing::warn!(target: "gpu", "menu check for {} not set: {error}", placed.id.0);
                }
                if now.enabled != placed.shown.enabled {
                    placed.item.set_enabled(now.enabled);
                }
                if now.key != placed.shown.key
                    && let Err(e) = placed.set_key(now.key.and_then(key_equivalent))
                    && !self.refused
                {
                    tracing::warn!(target: "gpu", "menu key for {} not set: {e}", placed.id.0);
                    self.refused = true;
                }
                placed.shown = now;
            }
            let mac = OperatingSystem::Mac;
            for listing in &mut self.listing {
                let now = listed(listing.menu, mac, keymap, state, lists, &tr, focus);
                if listing.shown.as_ref() == Some(&now) {
                    listing.recheck();
                    continue;
                }
                if let Err(e) = listing.fill(&now)
                    && !self.refused
                {
                    tracing::warn!(target: "gpu", "{} not filled: {e}", listing.menu.title);
                    self.refused = true;
                }
                listing.shown = Some(now);
            }
        }
    }

    impl Placed {
        fn set_checked(&mut self, checked: bool) -> muda::Result<()> {
            if let ActionItem::Checked(item) = &self.item {
                item.set_checked(checked);
                return Ok(());
            }
            let item =
                CheckMenuItem::with_id(self.id.0, &self.words, self.shown.enabled, checked, None);
            item.set_key_accelerator(self.shown.key.and_then(key_equivalent))?;
            self.menu.remove(self.item.as_item())?;
            if let Err(error) = self.menu.insert(&item, self.position) {
                let _ = self.menu.insert(self.item.as_item(), self.position);
                return Err(error);
            }
            self.item = ActionItem::Checked(item);
            Ok(())
        }

        /// Gives the item `key` as its key equivalent, or none. Given none, muda 0.22 keeps
        /// the key equivalent it had (muda 0.22 leaves it in place), so the item is then put
        /// back in its place, which builds it afresh without one. That relies on AppKit
        /// only appending its own items to a menu (Edit's dictation, Window's tiling), so
        /// muda's index of the item among its children is still its index in the NSMenu.
        fn set_key(&self, key: Option<KeyAccelerator>) -> muda::Result<()> {
            let none = key.is_none();
            self.item.set_key_accelerator(key)?;
            if none {
                self.menu.remove(self.item.as_item())?;
                self.menu.insert(self.item.as_item(), self.position)?;
            }
            Ok(())
        }
    }

    fn predefined(system: System, words: &str) -> PredefinedMenuItem {
        let words = Some(words);
        match system {
            System::Services => PredefinedMenuItem::services(words),
            System::Hide => PredefinedMenuItem::hide(words),
            System::HideOthers => PredefinedMenuItem::hide_others(words),
            System::ShowAll => PredefinedMenuItem::show_all(words),
            System::Minimise => PredefinedMenuItem::minimize(words),
            System::Zoom => PredefinedMenuItem::zoom(words),
            System::BringAllToFront => PredefinedMenuItem::bring_all_to_front(words),
        }
    }

    /// `key` as an AppKit key equivalent: the logical key, which AppKit matches as the
    /// registry does, with Cmd for the command key and Control for a Mac's Control key.
    /// None for a key muda cannot express, or gets wrong, which then stays with the
    /// registry alone and its item shows none (`docs/gui.md`, Who owns the keys): the
    /// clipboard's and the browser's keys, and Forward Delete, which muda gives the Delete
    /// key's character.
    pub fn key_equivalent(key: Shortcut) -> Option<KeyAccelerator> {
        let m = key.modifiers;
        let mut held = Held::empty();
        for (on, modifier) in [
            (m.command || m.mac_cmd, Held::META),
            (m.ctrl, Held::CONTROL),
            (m.alt, Held::ALT),
            (m.shift, Held::SHIFT),
        ] {
            if on {
                held |= modifier;
            }
        }
        let character = |c: &str| Some(Logical::Character(c.to_owned()));
        let named = |n| Some(Logical::Named(n));
        let logical = match key.key {
            Key::ArrowDown => named(NamedKey::ArrowDown),
            Key::ArrowLeft => named(NamedKey::ArrowLeft),
            Key::ArrowRight => named(NamedKey::ArrowRight),
            Key::ArrowUp => named(NamedKey::ArrowUp),
            Key::Escape => named(NamedKey::Escape),
            Key::Tab => named(NamedKey::Tab),
            // The Mac's Delete key, which AppKit's menus write ⌫.
            Key::Backspace => named(NamedKey::Backspace),
            Key::Enter => named(NamedKey::Enter),
            Key::Insert => named(NamedKey::Insert),
            Key::Home => named(NamedKey::Home),
            Key::End => named(NamedKey::End),
            Key::PageUp => named(NamedKey::PageUp),
            Key::PageDown => named(NamedKey::PageDown),
            Key::Space => character(" "),
            Key::Colon => character(":"),
            Key::Comma => character(","),
            Key::Backslash => character("\\"),
            Key::Slash => character("/"),
            Key::Pipe => character("|"),
            Key::Questionmark => character("?"),
            Key::Exclamationmark => character("!"),
            Key::OpenBracket => character("["),
            Key::CloseBracket => character("]"),
            Key::OpenCurlyBracket => character("{"),
            Key::CloseCurlyBracket => character("}"),
            Key::Backtick => character("`"),
            Key::Minus => character("-"),
            Key::Period => character("."),
            Key::Plus => character("+"),
            Key::Equals => character("="),
            Key::Semicolon => character(";"),
            Key::Quote => character("'"),
            key => {
                let name = key.name();
                let first = name.chars().next()?;
                if name.len() == 1 && (first.is_ascii_uppercase() || first.is_ascii_digit()) {
                    character(&name.to_ascii_lowercase())
                } else if first == 'F' && name[1..].bytes().all(|b| b.is_ascii_digit()) {
                    NamedKey::from_str(name).ok().map(Logical::Named)
                } else {
                    None
                }
            }
        }?;
        Some(KeyAccelerator::new(held, logical))
    }
}

#[cfg(test)]
mod tests;
