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

use apertrust_ui::components::RatingNotes;
use apertrust_ui::i18n::Args;
use apertrust_ui::{Translator, popup, translator};
use eframe::egui::{self, Rect, os::OperatingSystem};

use crate::actions::{self, Action, ActionId, Focus, Keymap, Platforms, Shortcut, State, Trigger};

mod context;
mod panel;
mod toolbar;

pub(crate) use context::chosen_on_thumbnail;
pub use context::{Place, Target, context};
pub use panel::{
    AddTool, TabItem, add_tool, layout_items, options, tab_bar, tool_added, tools_panel,
};
pub use toolbar::{action_menu, add_words, customise, folded, held, toolbar_added};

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
/// checked while set; the photo's and a thumbnail's menus hold it too
/// ([`APP_ITEMS`](context::APP_ITEMS)).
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
/// the photo's and a thumbnail's menus hold it too ([`APP_ITEMS`](context::APP_ITEMS)).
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

/// What joins an Add Tool ▸ item's action and its tool in its id ([`add_tool`],
/// [`tool_added`]).
const ADDED: char = '/';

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
mod mac;

#[cfg(test)]
mod tests;
