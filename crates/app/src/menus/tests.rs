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

use std::collections::HashSet;
use std::sync::Arc;

use apertrust_tools::{MenuEntry, MenuItem, Section};
use apertrust_ui::components::RatingNotes;
use apertrust_ui::{Locale, Translator, popup, translator};
use eframe::egui::{self, Key, Modifiers, Rect, os::OperatingSystem};

use super::bar::*;
use super::context::*;
use super::toolbar::*;
use super::*;
use crate::actions::{self, ACTIONS, Focus, Keymap, Shortcut, State, Trigger, View};
use crate::testing::actions::registry;

const PLATFORMS: [OperatingSystem; 3] = [
    OperatingSystem::Mac,
    OperatingSystem::Windows,
    OperatingSystem::Nix,
];

/// The actions the registry declares that no menu holds, on purpose (`docs/gui.md`, The
/// menu bar, Rules): the Edit view's, since the layouts' items join only once there are
/// two layouts; F6's, which move the focus as Tab does; and H's peek, held, while a
/// menu item is a press; the menu button's menu's own, which opens the menu it would be
/// in; and Restart, Settings' Restart now's for now (decision 82); and the eighth to
/// the twelfth tab's, which only a workspace of more tabs than the Default's has, until
/// Tools Panel Tab lists the tabs a workspace shows (decision 96); and the zoom's
/// scales but Fit and 100%, the viewer bar's zoom menu's alone, and its Shift forms and
/// the pan actions, keys alone (`docs/gui.md`, View); and a job's row's menu's, which act
/// on its job alone (decision 91); and the cursors', the well's and their keys' alone
/// (decision 104); and the toolbar menu's Hide, which acts on its item alone (decision
/// 92).
const LEFT_OUT: [ActionId; 69] = [
    ActionId::EDIT_VIEW,
    ActionId::NEXT_REGION,
    ActionId::PREVIOUS_REGION,
    ActionId::PEEK,
    ActionId::MENU,
    ActionId::RESTART,
    // History's ⋯ items, which its ⋯ holds alone (decision 93).
    ActionId::COMPRESS_HISTORY,
    ActionId::TRUNCATE_HISTORY,
    ActionId::CREATE_STYLE,
    // A History step's menu's, which act on its step alone (decision 91).
    ActionId::STEP_GO_TO,
    ActionId::STEP_SHOW_TOOL,
    ActionId::STEP_COMPRESS,
    ActionId::STEP_TRUNCATE,
    // A job's row's menu's, which act on its job alone, its ✕ and buttons doing the
    // same (decision 91).
    ActionId::JOB_CANCEL,
    ActionId::JOB_SHOW_IN_FOLDER,
    ActionId::JOB_COPY_ERROR,
    ActionId::PANEL_TABS[7],
    ActionId::PANEL_TABS[8],
    ActionId::PANEL_TABS[9],
    ActionId::PANEL_TABS[10],
    ActionId::PANEL_TABS[11],
    // The Tools panel's ⋮ holds them, and the tab bar's menu will (decision 96).
    ActionId::FIND_TOOL,
    ActionId::SHOW_HIDDEN_TOOLS,
    // A section's layout, in its ⋯ and on its header's keys and screen readers'
    // actions, acting on that section (decisions 83 and 96).
    ActionId::SECTION_PIN,
    ActionId::SECTION_MOVE_UP,
    ActionId::SECTION_MOVE_DOWN,
    ActionId::SECTION_MOVE_TO_TAB[0],
    ActionId::SECTION_MOVE_TO_TAB[1],
    ActionId::SECTION_MOVE_TO_TAB[2],
    ActionId::SECTION_MOVE_TO_TAB[3],
    ActionId::SECTION_MOVE_TO_TAB[4],
    ActionId::SECTION_MOVE_TO_TAB[5],
    ActionId::SECTION_MOVE_TO_TAB[6],
    ActionId::SECTION_MOVE_TO_TAB[7],
    ActionId::SECTION_MOVE_TO_TAB[8],
    ActionId::SECTION_MOVE_TO_TAB[9],
    ActionId::SECTION_MOVE_TO_TAB[10],
    ActionId::SECTION_MOVE_TO_TAB[11],
    ActionId::SECTION_HIDE,
    ActionId::SECTION_SHOW,
    // A tool's ⋯'s editing items, which its ⋯ holds alone (decision 91).
    ActionId::SECTION_RESET,
    ActionId::SECTION_COPY_SETTINGS,
    ActionId::SECTION_PASTE_SETTINGS,
    ActionId::ZOOM_SMALL,
    ActionId::ZOOM_FILL,
    ActionId::ZOOM_50,
    ActionId::ZOOM_200,
    ActionId::ZOOM_400,
    ActionId::ZOOM_800,
    ActionId::ZOOM_1600,
    ActionId::ZOOM_IN_ALL,
    ActionId::ZOOM_OUT_ALL,
    ActionId::ZOOM_FIT_ALL,
    ActionId::ZOOM_100_ALL,
    ActionId::PAN_LEFT,
    ActionId::PAN_RIGHT,
    ActionId::PAN_UP,
    ActionId::PAN_DOWN,
    ActionId::PAN_PAGE_LEFT,
    ActionId::PAN_PAGE_RIGHT,
    ActionId::PAN_PAGE_UP,
    ActionId::PAN_PAGE_DOWN,
    // The cursors, chosen from the well and their keys (decision 104), Pan held.
    ActionId::CURSOR_SELECT,
    ActionId::CURSOR_PAN,
    // The customise menu's own, which act on the Toolbar's customise mode alone
    // (decision 92).
    ActionId::TOOLBAR_MOVE_LEFT,
    ActionId::TOOLBAR_MOVE_RIGHT,
    ActionId::TOOLBAR_REMOVE,
    ActionId::TOOLBAR_DONE,
    ActionId::RESET_TOOLBAR,
];

/// The actions only the Mac's menus hold: Close Window, since Windows and Linux close
/// the window with its caption's close button (`docs/gui.md`, Windows and Linux).
const MAC_ONLY: [ActionId; 1] = [ActionId::CLOSE_WINDOW];

/// The actions `menu` holds on `os`, its submenus' included, in order.
fn placed_in(menu: &'static Menu, os: OperatingSystem, ids: &mut Vec<ActionId>) {
    for entry in groups(menu, os).into_iter().flatten() {
        match entry {
            Entry::Action(id, _) => ids.push(*id),
            Entry::Submenu(inner) => placed_in(inner, os, ids),
            Entry::System(_) => {}
            // Every place, whatever the recents hold.
            Entry::Recents => ids.extend(ActionId::OPEN_RECENT),
            // The built-in workspaces', there whatever files a person writes.
            Entry::Workspaces => {
                ids.extend(crate::layout::builtin_ids().map(actions::workspace));
            }
        }
    }
}

fn placed(os: OperatingSystem) -> Vec<ActionId> {
    let mut ids = Vec::new();
    for menu in menus(os) {
        placed_in(menu, os, &mut ids);
    }
    ids
}

/// Every menu and submenu, wherever it is there.
fn every_menu() -> Vec<&'static Menu> {
    fn walk(menu: &'static Menu, found: &mut Vec<&'static Menu>) {
        found.push(menu);
        for entry in menu.groups.iter().flat_map(|g| g.iter()) {
            if let Entry::Submenu(inner) = entry {
                walk(inner, found);
            }
        }
    }
    let mut found = Vec::new();
    for menu in &MENUS {
        walk(menu, &mut found);
    }
    found
}

/// A state in which everything built can run.
fn everything() -> State {
    State {
        view: View::Edit,
        photo: true,
        rating: Some(Default::default()),
        waiting: false,
        editable: true,
        tool_actions: u64::MAX,
        view_only: false,
        edited: true,
        styles: true,
        copy: true,
        apply: true,
        undo: true,
        redo: true,
        compress: true,
        truncate: true,
        discard: true,
        unreadable: false,
        discard_why: None,
        exportable: true,
        text: false,
        select: actions::Selectable {
            all: true,
            none: true,
            invert: true,
            unedited: true,
            previous: true,
        },
        next: true,
        previous: true,
        photos: 2,
        exported: 2,
        opened: true,
        recents: [Some(true); crate::recents::MOST],
        tabs: actions::first_tabs(5),
        hidden_tab: Some(false),
        show_hidden: false,
        scale: 1.5,
        zoom_in: true,
        zoom_out: true,
        fitted: true,
        at_100: false,
        zoomed: false,
        dialog: false,
        modal: false,
        dialog_window: false,
        full_screen: false,
        toolbar_labels: true,
        toolbar_kept: true,
        customising: false,
        toolbar_place: None,
        panel_tab: 0,
        workspace: actions::workspace(crate::layout::DEFAULT),
        workspace_given: false,
        show_hidden_given: false,
        panel_position: apertrust_ui::components::ToolsPanelPosition::Right,
        panel_position_given: false,
        section: None,
        step: None,
        job: None,
        browser: crate::settings::BrowserSettings::default(),
        shown: true,
        background: Some(apertrust_ui::Background::Dark),
        // A type that takes a flip, so every flip can run.
        guides: true,
        guide: apertrust_ui::guides::Guide::GoldenMean,
        guide_flip: apertrust_ui::guides::GuideFlip::None,
        escape_kept: false,
    }
}

#[test]
fn every_item_is_a_declared_action_placed_once_and_never_held() {
    for os in PLATFORMS {
        let ids = placed(os);
        let unique: HashSet<ActionId> = ids.iter().copied().collect();
        assert_eq!(unique.len(), ids.len(), "{os:?}: placed twice in {ids:?}");
        for id in ids {
            let action = registry()
                .action(id)
                .unwrap_or_else(|| panic!("{} undeclared", id.0));
            assert_ne!(action.trigger, Trigger::Hold, "{os:?}: {} is held", id.0);
        }
    }
}

#[test]
fn every_action_is_placed_or_left_out_on_purpose() {
    for os in PLATFORMS {
        let ids = placed(os);
        for action in ACTIONS {
            let placed = ids.contains(&action.id);
            let off_mac = os != OperatingSystem::Mac && MAC_ONLY.contains(&action.id);
            let left_out = LEFT_OUT.contains(&action.id) || off_mac;
            assert!(placed != left_out, "{os:?}: {}", action.id.0);
        }
    }
    for id in LEFT_OUT {
        assert!(registry().action(id).is_some(), "{} undeclared", id.0);
    }
}

#[test]
fn settings_and_quit_sit_where_each_platform_puts_them() {
    let menu_of = |os, id| {
        menus(os)
            .find(|menu| {
                let mut ids = Vec::new();
                placed_in(menu, os, &mut ids);
                ids.contains(&id)
            })
            .map(|menu| menu.title)
    };
    let mac = OperatingSystem::Mac;
    assert_eq!(menu_of(mac, ActionId::ABOUT), Some("app-name"));
    assert_eq!(menu_of(mac, ActionId::SETTINGS), Some("app-name"));
    assert_eq!(menu_of(mac, ActionId::QUIT), Some("app-name"));
    assert_eq!(menu_of(mac, ActionId::CLOSE_WINDOW), Some("menu-file"));
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        assert_eq!(menu_of(os, ActionId::ABOUT), Some("menu-help"));
        assert_eq!(menu_of(os, ActionId::SETTINGS), Some("menu-edit"));
        assert_eq!(menu_of(os, ActionId::QUIT), Some("menu-file"));
    }
}

/// Help › Show Log on every platform, first, and enabled whether or not a log is kept:
/// the window says why it is empty.
#[test]
fn show_log_opens_help_on_every_platform() {
    for os in PLATFORMS {
        let help = menus(os)
            .find(|menu| menu.title == "menu-help")
            .expect("a Help menu");
        let mut ids = Vec::new();
        placed_in(help, os, &mut ids);
        assert_eq!(ids.first(), Some(&ActionId::SHOW_LOG), "{os:?}");
        let keymap = Keymap::defaults(registry(), os);
        let item = shown(
            ActionId::SHOW_LOG,
            registry(),
            &keymap,
            &everything(),
            Focus::None,
        );
        assert!(item.enabled, "{os:?}");
    }
    let action = registry().action(ActionId::SHOW_LOG).expect("declared");
    assert_eq!(
        action.emits,
        actions::Emit::Intent(actions::Intent::ShowLog)
    );
    let words = apertrust_ui::Translator::new(apertrust_ui::Locale::EnGb);
    assert_eq!(words.text(action.message), "Show Log");
}

/// Help › Show Log stays enabled under a modal dialog on every platform, as the log
/// window opens beside any dialog: under a sheet or an alert, the log is in reach.
#[test]
fn show_log_stays_enabled_under_a_modal_dialog() {
    for os in PLATFORMS {
        let keymap = Keymap::defaults(registry(), os);
        let mut state = everything();
        state.dialog = true;
        state.modal = true;
        assert!(
            registry()
                .action(ActionId::SHOW_LOG)
                .expect("declared")
                .enabled(&state),
            "{os:?}"
        );
        let holding: Vec<_> = menus(os)
            .filter(|menu| {
                let mut ids = Vec::new();
                placed_in(menu, os, &mut ids);
                ids.contains(&ActionId::SHOW_LOG)
            })
            .map(|menu| menu.title)
            .collect();
        assert_eq!(holding, ["menu-help"], "{os:?}");
        let item = shown(ActionId::SHOW_LOG, registry(), &keymap, &state, Focus::None);
        assert!(item.enabled, "{os:?}");
    }
}

/// View › Jobs on every platform, never in the Mac's Window menu, with Ctrl+Shift+J as
/// each platform spells it, and enabled whatever is open, as the jobs window opens
/// beside any dialog.
#[test]
fn view_jobs_is_in_view_on_every_platform_with_its_key_and_always_enabled() {
    for os in PLATFORMS {
        let holding: Vec<_> = menus(os)
            .filter(|menu| {
                let mut ids = Vec::new();
                placed_in(menu, os, &mut ids);
                ids.contains(&ActionId::SHOW_JOBS)
            })
            .map(|m| m.title)
            .collect();
        assert_eq!(holding, ["menu-view"], "{os:?}");
        let keymap = Keymap::defaults(registry(), os);
        let mut state = everything();
        state.dialog = true;
        state.modal = true;
        state.dialog_window = true;
        let item = shown(
            ActionId::SHOW_JOBS,
            registry(),
            &keymap,
            &state,
            Focus::None,
        );
        assert!(item.enabled, "{os:?}");
        let words = Translator::new(Locale::EnGb);
        let key = item.key.map(|k| k.spell(os, &words));
        let spelt = if os == OperatingSystem::Mac {
            "Shift+Cmd+J"
        } else {
            "Ctrl+Shift+J"
        };
        assert_eq!(key.as_deref(), Some(spelt), "{os:?}");
    }
    let action = registry().action(ActionId::SHOW_JOBS).expect("declared");
    assert_eq!(
        action.emits,
        actions::Emit::Intent(actions::Intent::ShowJobs)
    );
    // In the menu button's menu, under View, with its words in every language.
    for locale in Locale::ALL {
        let menu = drawn_menu(locale, &everything());
        let view = tops(&menu)
            .into_iter()
            .find(|s| s.id == "menu-view")
            .expect("View");
        let item = items(&view.entries)
            .into_iter()
            .find(|item| item.id == ActionId::SHOW_JOBS.0)
            .unwrap_or_else(|| panic!("{}: not under View", locale.id()));
        let words = Translator::new(locale);
        assert_eq!(item.text, words.text("action-show-jobs"));
        assert!(item.enabled);
        assert_eq!(item.shortcut.as_deref(), Some("Ctrl+Shift+J"));
    }
    let en = Translator::new(Locale::EnGb);
    assert_eq!(en.text(action.message), "Jobs");
}

#[test]
fn export_again_follows_export_in_file_on_every_platform() {
    for os in PLATFORMS {
        let file = menus(os)
            .find(|menu| menu.title == "menu-file")
            .expect("File is there");
        let mut ids = Vec::new();
        placed_in(file, os, &mut ids);
        let export = ids.iter().position(|id| *id == ActionId::EXPORT);
        let again = ids.iter().position(|id| *id == ActionId::EXPORT_AGAIN);
        assert_eq!(again, export.map(|at| at + 1), "{os:?}");
        // In Export's group, with no line between them.
        let group: Vec<ActionId> = groups(file, os)
            .into_iter()
            .map(|group| {
                group
                    .into_iter()
                    .filter_map(|entry| match entry {
                        Entry::Action(id, _) => Some(*id),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
            .find(|group| group.contains(&ActionId::EXPORT))
            .expect("Export's group");
        assert!(group.contains(&ActionId::EXPORT_AGAIN), "{os:?}");
    }
}

#[test]
fn open_comes_first_in_file_on_every_platform() {
    for os in PLATFORMS {
        let file = menus(os)
            .find(|menu| menu.title == "menu-file")
            .expect("File is there");
        let mut ids = Vec::new();
        placed_in(file, os, &mut ids);
        assert_eq!(ids.first(), Some(&ActionId::OPEN), "{os:?}");
        // A group of its own, Open Folder… and Open Recent after it.
        let first: Vec<_> = groups(file, os)[0]
            .iter()
            .map(|entry| match entry {
                Entry::Action(id, _) => id.0,
                Entry::Submenu(menu) => menu.title,
                _ => panic!("an action or a submenu"),
            })
            .collect();
        assert_eq!(first, ["open", "open-folder", "menu-open-recent"], "{os:?}");
        // Close starts File's last group, Close Window or Quit after it.
        let last = groups(file, os).pop().expect("groups");
        assert!(
            matches!(last[0], Entry::Action(ActionId::CLOSE, _)),
            "{os:?}"
        );
        assert_eq!(last.len(), 2, "{os:?}");
    }
}

fn recent(words: &str, tip: &str) -> Recent {
    Recent {
        words: words.to_owned(),
        tip: tip.to_owned(),
        path: std::path::PathBuf::from(tip.lines().last().unwrap_or_default()),
    }
}

/// Open Recent's items as `os` lists them, with `recents` and `state`.
fn open_recent(os: OperatingSystem, state: &State, recents: &[Recent]) -> Vec<Listed> {
    let tr = Translator::new(Locale::EnGb);
    let keymap = Keymap::defaults(registry(), os);
    let lists = Lists {
        recents,
        workspaces: &[],
    };
    listed(
        &OPEN_RECENT,
        os,
        registry(),
        &keymap,
        state,
        lists,
        &tr,
        Focus::None,
    )
}

/// Open Recent the same on every platform: each recent's words, newest first, a missing
/// one disabled, then a line and Clear Menu; with none, Clear Menu alone and disabled.
#[test]
fn open_recent_lists_the_recents_then_clear_menu_on_every_platform() {
    let mut state = everything();
    state.recents = [None; crate::recents::MOST];
    state.recents[0] = Some(true);
    state.recents[1] = Some(false);
    let recents = [
        recent("Wedding", "/photos/Wedding"),
        recent("Gone", "This folder is no longer there.\n/photos/Gone"),
    ];
    for os in PLATFORMS {
        let shown = |enabled| Shown { enabled, key: None };
        let item = |id: ActionId, words: &str, tip: Option<&str>, enabled| Listed::Item {
            id,
            words: words.to_owned(),
            tip: tip.map(str::to_owned),
            shown: shown(enabled),
            checked: None,
        };
        assert_eq!(
            open_recent(os, &state, &recents),
            [
                item(
                    ActionId::OPEN_RECENT[0],
                    "Wedding",
                    Some("/photos/Wedding"),
                    true
                ),
                item(
                    ActionId::OPEN_RECENT[1],
                    "Gone",
                    Some(&recents[1].tip),
                    false
                ),
                Listed::Separator,
                item(ActionId::CLEAR_RECENT, "Clear menu", None, true),
            ],
            "{os:?}"
        );
        state.recents = [None; crate::recents::MOST];
        assert_eq!(
            open_recent(os, &state, &[]),
            [item(ActionId::CLEAR_RECENT, "Clear menu", None, false)],
            "{os:?}"
        );
        state.recents[0] = Some(true);
        state.recents[1] = Some(false);
    }
}

/// View › Workspace the same on every platform, after Tools Panel Tab: the workspaces the
/// app hands in, each its action, `workspace-<id>`, with its words, the one shown
/// checked, as the Mac's bar fills it and the menu button draws it.
#[test]
fn view_workspace_lists_the_workspaces_the_one_shown_checked() {
    let mut registry = Registry::new();
    let travel = registry.add_workspace("travel");
    let mut workspaces = builtin_workspaces();
    workspaces.push(WorkspaceItem {
        id: travel,
        words: "Travel".to_owned(),
        tip: None,
    });
    let mut state = everything();
    state.workspace = travel;
    let lists = Lists {
        recents: &[],
        workspaces: &workspaces,
    };
    let tr = Translator::new(Locale::EnGb);
    for os in PLATFORMS {
        let view = menus(os).find(|m| m.title == "menu-view").expect("View");
        let submenus: Vec<&str> = groups(view, os)
            .into_iter()
            .flatten()
            .filter_map(|entry| match entry {
                Entry::Submenu(menu) => Some(menu.title),
                _ => None,
            })
            .collect();
        let at = submenus.iter().position(|t| *t == "menu-tools-panel-tab");
        assert_eq!(submenus.get(at.unwrap() + 1), Some(&"menu-workspace"));
        let keymap = Keymap::defaults(&registry, os);
        let shown = listed(
            &WORKSPACE,
            os,
            &registry,
            &keymap,
            &state,
            lists,
            &tr,
            Focus::None,
        );
        let items: Vec<(&str, &str, bool, Option<bool>)> = shown
            .iter()
            .map(|listed| match listed {
                Listed::Item {
                    id,
                    words,
                    shown,
                    checked,
                    ..
                } => (id.0, words.as_str(), shown.enabled, *checked),
                Listed::Separator => panic!("a line"),
            })
            .collect();
        assert_eq!(
            items,
            [
                ("workspace-default", "Default", true, Some(false)),
                ("workspace-essentials", "Essentials", true, Some(false)),
                ("workspace-travel", "Travel", true, Some(true)),
            ],
            "{os:?}"
        );
        // Under a modal dialog, none can be chosen.
        state.modal = true;
        let shown = listed(
            &WORKSPACE,
            os,
            &registry,
            &keymap,
            &state,
            lists,
            &tr,
            Focus::None,
        );
        assert!(shown.iter().all(|listed| matches!(
            listed,
            Listed::Item { shown, .. } if !shown.enabled
        )));
        state.modal = false;
    }
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(&registry, OperatingSystem::Nix);
    let menu = request(
        &ctx,
        &registry,
        &keymap,
        &state,
        lists,
        &Steps::default(),
        Rect::NOTHING,
    );
    let drawn = items(&menu.entries);
    let travel = drawn
        .iter()
        .find(|i| i.id == "workspace-travel")
        .expect("Travel");
    assert_eq!(
        (travel.text.as_str(), travel.checked),
        ("Travel", Some(true))
    );
    assert_eq!(
        chosen(&registry, "workspace-travel"),
        Some(actions::workspace("travel"))
    );
}

/// View › Tools Panel Position follows Browser Position on every platform, Left and
/// Right, the one in use checked, and the Tools panel's ⋮ lists the same items as
/// Position ▸ after Workspace ▸; where `--conf` sets the place for this run each is
/// disabled, its tip saying so, as a Settings row does.
#[test]
fn tools_panel_position_follows_browser_position_the_one_in_use_checked() {
    use apertrust_ui::components::ToolsPanelPosition;
    for os in PLATFORMS {
        let view = menus(os).find(|m| m.title == "menu-view").expect("View");
        let submenus: Vec<&str> = groups(view, os)
            .into_iter()
            .flatten()
            .filter_map(|entry| match entry {
                Entry::Submenu(menu) => Some(menu.title),
                _ => None,
            })
            .collect();
        let at = submenus.iter().position(|t| *t == "menu-browser-position");
        let next = submenus.get(at.expect("Browser Position") + 1);
        assert_eq!(next, Some(&"menu-tools-panel-position"), "{os:?}");
    }
    let mut state = everything();
    state.panel_position = ToolsPanelPosition::Left;
    let positions = |menu: &popup::Request| {
        let all = items(&menu.entries);
        ActionId::TOOLS_PANEL_POSITION.map(|id| {
            let item = all.iter().find(|i| i.id == id.0).expect("in the menu");
            (
                item.text.clone(),
                item.enabled,
                item.checked,
                item.tip.clone(),
            )
        })
    };
    let menu = drawn_menu(Locale::EnGb, &state);
    let view = tops(&menu)[4];
    let submenu = view.entries.iter().find_map(|entry| match entry {
        popup::Entry::Submenu(s) if s.id == "menu-tools-panel-position" => Some(s),
        _ => None,
    });
    assert_eq!(submenu.expect("there").text, "Tools Panel Position");
    assert_eq!(
        positions(&menu),
        [
            ("Left".to_owned(), true, Some(true), None),
            ("Right".to_owned(), true, Some(false), None),
        ]
    );
    assert_eq!(
        chosen(registry(), "tools-panel-position-right"),
        Some(ActionId::TOOLS_PANEL_POSITION[1])
    );
    // The Tools panel's ⋮: Find Tool…, Show Hidden Tools, Workspace ▸, Add Tool ▸,
    // drawn disabled with nothing to list, saying why, then Position ▸.
    let ctx = egui::Context::default();
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let add = Some(add_tool(&ctx, 0, &[]));
    let options = tools_panel(
        &ctx,
        registry(),
        &keymap,
        &state,
        None,
        &builtin_workspaces(),
        add,
    );
    let Some(popup::Entry::Item(add)) = options.iter().rev().nth(1) else {
        panic!("no Add Tool: {options:?}");
    };
    assert_eq!(add.text, "Add Tool");
    assert!(!add.enabled);
    assert_eq!(
        add.tip.as_deref(),
        Some("Every tool is in this tab already")
    );
    let last = options.last().expect("items");
    let popup::Entry::Submenu(position) = last else {
        panic!("not a submenu: {last:?}");
    };
    assert_eq!(position.text, "Position");
    let words: Vec<(&str, Option<bool>)> = items(&position.entries)
        .iter()
        .map(|item| (item.text.as_str(), item.checked))
        .collect();
    assert_eq!(words, [("Left", Some(true)), ("Right", Some(false))]);
    // Given by `--conf`: neither can be chosen, and each says why.
    state.panel_position_given = true;
    let why = Some("Set by --conf for this run".to_owned());
    assert_eq!(
        positions(&drawn_menu(Locale::EnGb, &state)),
        [
            ("Left".to_owned(), false, Some(true), why.clone()),
            ("Right".to_owned(), false, Some(false), why),
        ]
    );
}

/// The menu button's Open Recent: the recents' words with their paths in the tips, a
/// missing one disabled, each chosen by its place's action.
#[test]
fn the_drawn_open_recent_holds_the_recents_with_their_paths() {
    let mut state = everything();
    state.recents = [None; crate::recents::MOST];
    state.recents[0] = Some(true);
    state.recents[1] = Some(false);
    let recents = [
        recent("Wedding", "/photos/Wedding"),
        recent("Selects — Lisbon", "/photos/Lisbon/Selects"),
    ];
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let steps = Steps::default();
    let lists = Lists {
        recents: &recents,
        workspaces: &[],
    };
    let menu = request(
        &ctx,
        registry(),
        &keymap,
        &state,
        lists,
        &steps,
        Rect::NOTHING,
    );
    let file = tops(&menu)[0];
    let submenu = file
        .entries
        .iter()
        .find_map(|e| match e {
            popup::Entry::Submenu(s) if s.id == "menu-open-recent" => Some(s),
            _ => None,
        })
        .expect("Open Recent in File");
    assert_eq!(submenu.text, "Open Recent");
    assert_eq!(
        submenu.entries,
        [
            popup::Item::new("open-recent-1", "Wedding")
                .tip("/photos/Wedding")
                .into(),
            popup::Item::new("open-recent-2", "Selects — Lisbon")
                .tip("/photos/Lisbon/Selects")
                .enabled(false)
                .into(),
            popup::Entry::Separator,
            popup::Item::new("clear-recent", "Clear menu").into(),
        ]
    );
    assert_eq!(
        chosen(registry(), "open-recent-2"),
        Some(ActionId::OPEN_RECENT[1])
    );
    assert_eq!(
        chosen(registry(), "clear-recent"),
        Some(ActionId::CLEAR_RECENT)
    );
    // Close, with Linux's Ctrl+W, before Quit.
    let close = file
        .entries
        .iter()
        .find_map(|e| match e {
            popup::Entry::Item(item) if item.id == "close" => Some(item),
            _ => None,
        })
        .expect("Close in File");
    assert_eq!(close.text, "Close");
    assert_eq!(close.shortcut.as_deref(), Some("Ctrl+W"));
    assert!(close.enabled);
}

#[test]
fn a_menu_with_nothing_to_hold_is_left_out_but_the_mac_s_window_and_help() {
    let titles = |os| menus(os).map(|m| m.title).collect::<Vec<_>>();
    assert_eq!(
        titles(OperatingSystem::Mac),
        [
            "app-name",
            "menu-file",
            "menu-edit",
            "menu-photo",
            "menu-select",
            "menu-view",
            "menu-window",
            "menu-help"
        ]
    );
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        assert_eq!(
            titles(os),
            [
                "menu-file",
                "menu-edit",
                "menu-photo",
                "menu-select",
                "menu-view",
                "menu-help"
            ]
        );
    }
    // No group is left empty, nor two lines in a row.
    for os in PLATFORMS {
        for menu in every_menu() {
            assert!(groups(menu, os).iter().all(|g| !g.is_empty()));
        }
    }
}

#[test]
fn every_title_and_system_item_has_words_in_every_language() {
    let mut ids: Vec<&str> = every_menu().iter().map(|m| m.title).collect();
    for menu in every_menu() {
        for entry in menu.groups.iter().flat_map(|g| g.iter()) {
            if let Entry::System(system) = entry {
                ids.push(system.message());
            }
        }
    }
    for locale in [Locale::EnGb, Locale::EnUs, Locale::Uk, Locale::Pl] {
        let tr = Translator::new(locale);
        for id in &ids {
            assert!(tr.has(id), "{} lacks {id}", locale.id());
        }
    }
    // The app's name is never translated.
    assert_eq!(
        Translator::new(Locale::Uk).text("menu-hide-app"),
        "Приховати Apertrust"
    );
}

#[test]
fn an_item_holds_no_key_the_focused_widget_keeps() {
    let state = everything();
    let mac = OperatingSystem::Mac;
    let keymap = Keymap::defaults(registry(), mac);
    let key = |id, focus| shown(id, registry(), &keymap, &state, focus).key;
    let command = |k| Shortcut {
        modifiers: Modifiers::COMMAND,
        key: k,
    };
    // A value field keeps every plain key, but not Cmd+, nor Cmd+Q; Undo and Redo keep
    // Cmd+Z and Shift+Cmd+Z, which act on the field (decision 39).
    assert_eq!(key(ActionId::UNDO, Focus::None), Some(command(Key::Z)));
    assert_eq!(key(ActionId::UNDO, Focus::Text), Some(command(Key::Z)));
    let shift = Shortcut {
        modifiers: Modifiers::COMMAND.plus(Modifiers::SHIFT),
        key: Key::Z,
    };
    assert_eq!(key(ActionId::REDO, Focus::Text), Some(shift));
    // Select All keeps Cmd+A, which selects the field's text; Select None leaves the
    // field Shift+Cmd+A.
    assert_eq!(
        key(ActionId::SELECT_ALL, Focus::Text),
        Some(command(Key::A))
    );
    assert_eq!(key(ActionId::SELECT_NONE, Focus::Text), None);
    assert_eq!(key(ActionId::SHOW_COLLECTIONS, Focus::Text), None);
    assert_eq!(key(ActionId::NEXT_PHOTO, Focus::Text), None);
    assert_eq!(
        key(ActionId::SETTINGS, Focus::Text),
        Some(command(Key::Comma))
    );
    assert_eq!(key(ActionId::QUIT, Focus::Text), Some(command(Key::Q)));
    // A slider keeps Space, the next photo's, but not Cmd+Z.
    assert_eq!(key(ActionId::NEXT_PHOTO, Focus::Control), None);
    assert_eq!(key(ActionId::UNDO, Focus::Control), Some(command(Key::Z)));
    // A dialog's own window with the focus: Undo and Redo hold none, so its own field
    // takes Cmd+Z, and the rest are as they were.
    let in_dialog = State {
        dialog_window: true,
        ..everything()
    };
    assert_eq!(
        shown(ActionId::UNDO, registry(), &keymap, &in_dialog, Focus::Text).key,
        None
    );
    assert_eq!(
        shown(ActionId::REDO, registry(), &keymap, &in_dialog, Focus::None).key,
        None
    );
    assert_eq!(
        shown(ActionId::QUIT, registry(), &keymap, &in_dialog, Focus::None).key,
        Some(command(Key::Q))
    );
    // Whatever the focus, an item holds exactly the action's first key that it does
    // not keep, but the editing items, which keep theirs.
    for os in PLATFORMS {
        let keymap = Keymap::defaults(registry(), os);
        for id in placed(os) {
            for focus in [Focus::None, Focus::Control, Focus::Text] {
                let first = keymap.keys(id).first().copied();
                let expected = if edits_the_field(id) {
                    first
                } else {
                    first.filter(|k| !focus.keeps(k.key, k.modifiers))
                };
                assert_eq!(
                    shown(id, registry(), &keymap, &state, focus).key,
                    expected,
                    "{}",
                    id.0
                );
            }
        }
    }
}

#[test]
fn an_item_is_enabled_exactly_when_its_action_can_run_where_it_is() {
    let keymap = Keymap::defaults(registry(), OperatingSystem::Mac);
    let mut state = everything();
    let enabled = |id, state: &State| shown(id, registry(), &keymap, state, Focus::None).enabled;
    assert!(enabled(ActionId::RESET, &state));
    assert!(enabled(ActionId::SETTINGS, &state));
    // Declared, not built: drawn disabled.
    assert!(!enabled(ActionId::COPY_APPLY_PARTS, &state));
    // Copy Edit and Apply Edit, while the edit can be copied and the copy applied
    // (`styles::can_copy`, `styles::can_apply`).
    assert!(enabled(ActionId::COPY_EDIT, &state) && enabled(ActionId::APPLY_EDIT, &state));
    let nothing = State {
        copy: false,
        apply: false,
        ..state
    };
    assert!(!enabled(ActionId::COPY_EDIT, &nothing));
    assert!(!enabled(ActionId::APPLY_EDIT, &nothing));
    // Save Edit as Style… and History's Create a Style…, while the edit makes one
    // (`styles::can_create`), resting under a modal dialog.
    for id in [ActionId::SAVE_STYLE, ActionId::CREATE_STYLE] {
        let action = registry().action(id).expect("declared");
        assert!(action.enabled(&state), "{}", id.0);
        let no_style = State {
            styles: false,
            ..state
        };
        let modal = State {
            modal: true,
            ..state
        };
        assert!(
            !action.enabled(&no_style) && !action.enabled(&modal),
            "{}",
            id.0
        );
    }
    // Next Photo, with a photo to go to.
    assert!(enabled(ActionId::NEXT_PHOTO, &state));
    state.next = false;
    assert!(!enabled(ActionId::NEXT_PHOTO, &state));
    state.edited = false;
    assert!(!enabled(ActionId::RESET, &state));
    // Undo and Redo, from the photo's history.
    assert!(enabled(ActionId::UNDO, &state) && enabled(ActionId::REDO, &state));
    state.undo = false;
    assert!(!enabled(ActionId::UNDO, &state) && enabled(ActionId::REDO, &state));
    // Discard History…, from the photo's history, resting under a modal dialog.
    assert!(enabled(ActionId::DISCARD_HISTORY, &state));
    state.modal = true;
    assert!(!enabled(ActionId::DISCARD_HISTORY, &state));
    state.modal = false;
    state.discard = false;
    assert!(!enabled(ActionId::DISCARD_HISTORY, &state));
    // Where it would ask and the platform shows no alert, the drawn item says why.
    state.discard_why = Some("history-discard-no-alert");
    let tip = |state: &State| {
        let menu = drawn_menu_naming(Locale::EnGb, state, &Steps::default());
        let edit = tops(&menu)[1];
        (edit.entries.iter())
            .find_map(|e| match e {
                popup::Entry::Item(item) if item.id == ActionId::DISCARD_HISTORY.0 => {
                    Some((item.enabled, item.tip.clone()))
                }
                _ => None,
            })
            .expect("in Edit")
    };
    let (enabled_now, why) = tip(&state);
    assert!(!enabled_now);
    assert!(why.is_some_and(|why| why.contains("can’t be shown here")));
    state.discard_why = None;
    assert_eq!(tip(&state).1, None);
    for os in PLATFORMS {
        for id in placed(os) {
            let action = registry().action(id).expect("declared");
            assert_eq!(enabled(id, &state), action.enabled(&state), "{}", id.0);
        }
    }
}

/// Export… and Export Again say how many photos they export while several are
/// selected, in each language's plural; with one, their own words. The count is what
/// the export takes, not what is selected: a view-only photo left out is not counted.
#[test]
fn export_and_export_again_name_the_photos_while_several_are_selected() {
    let named = |locale, exported, id| {
        let state = State {
            photos: 12,
            exported,
            ..everything()
        };
        let action = registry().action(id).expect("declared");
        words(action, &Steps::default(), &state, &Translator::new(locale))
    };
    let (export, again) = (ActionId::EXPORT, ActionId::EXPORT_AGAIN);
    assert_eq!(named(Locale::EnGb, 1, export), "Export…");
    assert_eq!(named(Locale::EnGb, 1, again), "Export Again");
    assert_eq!(named(Locale::EnGb, 2, export), "Export 2 Photos…");
    assert_eq!(named(Locale::EnGb, 12, again), "Export 12 Photos Again");
    assert_eq!(named(Locale::EnUs, 12, export), "Export 12 Photos…");
    assert_eq!(named(Locale::Uk, 3, export), "Експортувати 3 знімки…");
    assert_eq!(
        named(Locale::Uk, 12, again),
        "Експортувати ще раз 12 знімків"
    );
    assert_eq!(named(Locale::Pl, 2, export), "Eksportuj 2 zdjęcia…");
    assert_eq!(named(Locale::Pl, 12, again), "Eksportuj ponownie 12 zdjęć");
    // Worded again each frame on the Mac, as the selection changes.
    assert!(names_a_step(export) && names_a_step(again));
}

/// Apply Edit says how many photos it applies to while several are selected, in each
/// language's plural (decision 37); with one, its own words.
#[test]
fn apply_edit_names_how_many_photos_it_applies_to() {
    let named = |locale, photos| {
        let state = State {
            photos,
            ..everything()
        };
        let action = registry().action(ActionId::APPLY_EDIT).expect("declared");
        words(action, &Steps::default(), &state, &Translator::new(locale))
    };
    assert_eq!(named(Locale::EnGb, 1), "Apply edit");
    assert_eq!(named(Locale::EnGb, 2), "Apply Edit to 2 Photos");
    assert_eq!(named(Locale::EnGb, 12), "Apply Edit to 12 Photos");
    assert_eq!(named(Locale::EnUs, 12), "Apply Edit to 12 Photos");
    assert_eq!(named(Locale::Uk, 1), "Застосувати обробку");
    assert_eq!(named(Locale::Uk, 3), "Застосувати обробку до 3 знімків");
    assert_eq!(named(Locale::Uk, 21), "Застосувати обробку до 21 знімка");
    assert_eq!(named(Locale::Pl, 2), "Zastosuj edycję do 2 zdjęć");
    assert_eq!(named(Locale::Pl, 12), "Zastosuj edycję do 12 zdjęć");
    // Worded again each frame on the Mac, as the selection changes.
    assert!(names_a_step(ActionId::APPLY_EDIT));
    // Its item in the Edit menu.
    let state = State {
        photos: 12,
        ..everything()
    };
    let menu = drawn_menu_naming(Locale::EnGb, &state, &Steps::default());
    let item = edit_item(&menu, ActionId::APPLY_EDIT);
    assert_eq!(item, ("Apply Edit to 12 Photos".to_owned(), true));
}

/// The words of `id`'s item in `menu`'s Edit.
fn edit_item(menu: &popup::Request, id: ActionId) -> (String, bool) {
    let edit = tops(menu)[1];
    assert_eq!(edit.id, "menu-edit");
    edit.entries
        .iter()
        .find_map(|e| match e {
            popup::Entry::Item(item) if item.id == id.0 => Some((item.text.clone(), item.enabled)),
            _ => None,
        })
        .expect("in Edit")
}

#[test]
fn undo_and_redo_name_the_step_unless_a_text_field_has_the_focus() {
    let mut state = everything();
    let steps = Steps {
        undo: Some("Exposure".to_owned()),
        redo: Some("Go to Step".to_owned()),
        ..Steps::default()
    };
    let item = |locale, state: &State, steps: &Steps, id| {
        edit_item(&drawn_menu_naming(locale, state, steps), id)
    };
    let named = |locale, state: &State, id| item(locale, state, &steps, id).0;
    assert_eq!(named(Locale::EnGb, &state, ActionId::UNDO), "Undo Exposure");
    assert_eq!(
        named(Locale::EnGb, &state, ActionId::REDO),
        "Redo Go to Step"
    );
    assert_eq!(
        named(Locale::Uk, &state, ActionId::UNDO),
        "Скасувати: Exposure"
    );
    assert_eq!(
        named(Locale::Pl, &state, ActionId::REDO),
        "Ponów: Go to Step"
    );
    // Nothing to name: Undo alone, and disabled with nothing to undo.
    state.undo = false;
    let nothing = Steps::default();
    let undo = item(Locale::EnGb, &state, &nothing, ActionId::UNDO);
    assert_eq!(undo, ("Undo".to_owned(), false));
    // A text field with the focus: its own undo, whatever the photo's history holds.
    state.text = true;
    assert_eq!(
        item(Locale::EnGb, &state, &steps, ActionId::UNDO),
        ("Undo".to_owned(), true)
    );
    assert_eq!(named(Locale::EnGb, &state, ActionId::REDO), "Redo");
    // The Mac's items take the same words.
    let tr = Translator::new(Locale::EnGb);
    let undo = registry().action(ActionId::UNDO).expect("declared");
    assert_eq!(words(undo, &steps, &state, &tr), "Undo");
    state.text = false;
    assert_eq!(words(undo, &steps, &state, &tr), "Undo Exposure");
    let reset = registry().action(ActionId::RESET).expect("declared");
    assert_eq!(words(reset, &steps, &state, &tr), "Reset");
    assert!(names_a_step(ActionId::REDO) && !names_a_step(ActionId::RESET));
}

#[test]
fn a_key_held_down_runs_again_only_an_action_that_repeats() {
    // Control+Cmd+F held: full screen once, not on every repeat; Cmd+= held: larger
    // each time.
    assert!(runs(registry(), ActionId::FULL_SCREEN, false));
    assert!(!runs(registry(), ActionId::FULL_SCREEN, true));
    assert!(!runs(registry(), ActionId::QUIT, true));
    assert!(runs(registry(), ActionId::SCALE_UP, true));
    assert!(!runs(registry(), ActionId("no-such-action"), false));
}

#[cfg(target_os = "macos")]
#[test]
fn every_default_key_of_a_placed_item_is_a_key_equivalent() {
    // None is left without one on purpose yet.
    let os = OperatingSystem::Mac;
    let keymap = Keymap::defaults(registry(), os);
    for id in placed(os) {
        if let Some(key) = keymap.keys(id).first() {
            assert!(
                mac::key_equivalent(*key).is_some(),
                "{}: {}",
                id.0,
                key.text(os)
            );
        }
    }
}

#[cfg(target_os = "macos")]
#[test]
fn key_equivalents_carry_the_mac_s_modifiers_and_the_logical_key() {
    use muda::accelerator::{Key as Logical, Modifiers as Held};
    let equivalent = |modifiers, key| {
        mac::key_equivalent(Shortcut { modifiers, key }).map(|k| (k.modifiers(), k.key().clone()))
    };
    let character = |c: &str| Logical::Character(c.to_owned());
    assert_eq!(
        equivalent(Modifiers::COMMAND, Key::Comma),
        Some((Held::META, character(",")))
    );
    assert_eq!(
        equivalent(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z),
        Some((Held::META | Held::SHIFT, character("z")))
    );
    // Control+Cmd+F, full screen.
    assert_eq!(
        equivalent(Modifiers::CTRL.plus(Modifiers::MAC_CMD), Key::F),
        Some((Held::CONTROL | Held::META, character("f")))
    );
    assert_eq!(
        equivalent(Modifiers::COMMAND, Key::Num1),
        Some((Held::META, character("1")))
    );
    assert_eq!(
        equivalent(Modifiers::NONE, Key::Space),
        Some((Held::empty(), character(" ")))
    );
    assert!(equivalent(Modifiers::NONE, Key::F11).is_some());
    // What muda cannot express, or gets wrong, stays with the registry.
    assert_eq!(equivalent(Modifiers::NONE, Key::Delete), None);
    assert_eq!(equivalent(Modifiers::NONE, Key::Copy), None);
    assert_eq!(equivalent(Modifiers::NONE, Key::BrowserBack), None);
}

/// The menu button's menu as Linux draws it, in `locale`, with `state`.
fn drawn_menu(locale: Locale, state: &State) -> popup::Request {
    drawn_menu_naming(locale, state, &Steps::default())
}

/// The menu button's menu as Linux draws it, in `locale`, with `state`, Undo and Redo
/// naming `steps`.
fn drawn_menu_naming(locale: Locale, state: &State, steps: &Steps) -> popup::Request {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, locale);
    request(
        &ctx,
        registry(),
        &Keymap::defaults(registry(), OperatingSystem::Nix),
        state,
        Lists {
            recents: &[],
            workspaces: &builtin_workspaces(),
        },
        steps,
        Rect::NOTHING,
    )
}

/// View › Workspace's built-in items as the app hands them in, in British English.
fn builtin_workspaces() -> Vec<WorkspaceItem> {
    let en = Translator::new(Locale::EnGb);
    crate::layout::builtin_ids()
        .map(|id| WorkspaceItem {
            id: actions::workspace(id),
            words: en.text(&format!("workspace-{id}")),
            tip: None,
        })
        .collect()
}

/// The submenus at the top of `menu`.
fn tops(menu: &popup::Request) -> Vec<&popup::Submenu> {
    menu.entries
        .iter()
        .map(|entry| match entry {
            popup::Entry::Submenu(submenu) => submenu,
            other => panic!("not a menu at the top: {other:?}"),
        })
        .collect()
}

/// Every item in `entries`, its submenus' included.
fn items(entries: &[popup::Entry]) -> Vec<&popup::Item> {
    entries
        .iter()
        .flat_map(|entry| match entry {
            popup::Entry::Item(item) => vec![item],
            popup::Entry::Submenu(submenu) => items(&submenu.entries),
            popup::Entry::Separator | popup::Entry::Heading(_) => Vec::new(),
        })
        .collect()
}

#[test]
fn the_menu_on_linux_holds_the_menus_with_items_as_the_registry_has_them() {
    let mut state = everything();
    state.edited = false;
    state.full_screen = true;
    state.panel_tab = 2;
    let menu = drawn_menu(Locale::EnGb, &state);
    assert_eq!(menu.name, "Menu");
    let titles: Vec<(&str, &str)> = tops(&menu)
        .iter()
        .map(|s| (s.id.as_str(), s.text.as_str()))
        .collect();
    assert_eq!(
        titles,
        [
            ("menu-file", "&File"),
            ("menu-edit", "&Edit"),
            ("menu-photo", "&Photo"),
            ("menu-select", "&Select"),
            ("menu-view", "&View"),
            ("menu-help", "&Help"),
        ]
    );
    // File: Open…, Import and Export, Quit, in groups that lines separate.
    let file = tops(&menu)[0];
    let separators = |s: &popup::Submenu| {
        s.entries
            .iter()
            .filter(|e| **e == popup::Entry::Separator)
            .count()
    };
    assert_eq!(separators(file), 2);
    assert_eq!(
        file.entries[0],
        popup::Item::new("open", "Open…").shortcut("Ctrl+O").into()
    );
    let all = items(&menu.entries);
    let find = |id: ActionId| {
        *all.iter()
            .find(|item| item.id == id.0)
            .unwrap_or_else(|| panic!("{} not in the menu", id.0))
    };
    // Built and able to run: enabled. Declared but not built, or unable to run: there,
    // disabled.
    assert!(find(ActionId::EXPORT).enabled);
    assert!(!find(ActionId::RESET).enabled);
    assert!(find(ActionId::SETTINGS).enabled);
    // The keys as Linux spells them, the first of each, whatever has the focus.
    assert_eq!(
        find(ActionId::NEXT_PHOTO).shortcut.as_deref(),
        Some("Space")
    );
    assert_eq!(
        find(ActionId::REDO).shortcut.as_deref(),
        Some("Ctrl+Shift+Z")
    );
    assert_eq!(find(ActionId::RESET).shortcut, None);
    // Check marks for what is on and the chosen one of a set; none for a command.
    assert_eq!(find(ActionId::FULL_SCREEN).checked, Some(true));
    assert_eq!(find(ActionId::PANEL_TABS[2]).checked, Some(true));
    assert_eq!(find(ActionId::PANEL_TABS[0]).checked, Some(false));
    assert_eq!(find(ActionId::QUIT).checked, None);
    // Every item is its action's, as the registry has it, and the menus' order; Open
    // Recent, given no recents, holds Clear Menu alone. Two photos selected: Export…
    // and Export Again say so.
    assert_eq!(find(ActionId::EXPORT).text, "Export 2 Photos…");
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let en = Translator::new(Locale::EnGb);
    let ids: Vec<&str> = all.iter().map(|item| item.id.as_str()).collect();
    let placed: Vec<&str> = placed(OperatingSystem::Nix)
        .iter()
        .filter(|id| !ActionId::OPEN_RECENT.contains(id))
        .map(|id| id.0)
        .collect();
    assert_eq!(ids, placed);
    for item in all {
        let id = chosen(registry(), &item.id).expect("an action's id");
        let action = registry().action(id).expect("declared");
        let named = words(action, &Steps::default(), &state, &en);
        assert_eq!(item.text, named, "{}", id.0);
        assert_eq!(item.enabled, action.enabled(&state), "{}", id.0);
        let key = keymap
            .keys(id)
            .first()
            .map(|k| k.spell(OperatingSystem::Nix, &en));
        assert_eq!(item.shortcut, key, "{}", id.0);
        assert_eq!(item.checked, action.checked(&state), "{}", id.0);
    }
    // With a dialog open, the view's items rest.
    state.dialog = true;
    let menu = drawn_menu(Locale::EnGb, &state);
    let next = items(&menu.entries)
        .into_iter()
        .find(|item| item.id == ActionId::NEXT_PHOTO.0)
        .expect("there");
    assert!(!next.enabled);
}

/// Select, between Photo and View on every platform, holds the selection's items, a
/// line, then Previous Selection, with their keys and enabled states as the registry
/// has them; Edit holds none of them.
#[test]
fn select_holds_the_selection_s_items_between_photo_and_view() {
    const SELECTION: [ActionId; 4] = [
        ActionId::SELECT_ALL,
        ActionId::SELECT_NONE,
        ActionId::INVERT_SELECTION,
        ActionId::SELECT_UNEDITED,
    ];
    for os in PLATFORMS {
        let titles: Vec<&str> = menus(os).map(|m| m.title).collect();
        let at = |title| titles.iter().position(|t| *t == title);
        let select = at("menu-select").expect("Select");
        assert_eq!(at("menu-photo"), Some(select - 1), "{os:?}");
        assert_eq!(at("menu-view"), Some(select + 1), "{os:?}");
        let menu = menus(os).find(|m| m.title == "menu-select").expect("there");
        let groups: Vec<Vec<ActionId>> = groups(menu, os)
            .iter()
            .map(|group| {
                (group.iter())
                    .map(|entry| match entry {
                        Entry::Action(id, _) => *id,
                        _ => panic!("{os:?}: Select holds actions alone"),
                    })
                    .collect()
            })
            .collect();
        assert_eq!(
            groups,
            [SELECTION.to_vec(), vec![ActionId::PREVIOUS_SELECTION]],
            "{os:?}"
        );
        let edit = menus(os).find(|m| m.title == "menu-edit").expect("Edit");
        let mut in_edit = Vec::new();
        placed_in(edit, os, &mut in_edit);
        assert!(
            (SELECTION.iter().chain([&ActionId::PREVIOUS_SELECTION]))
                .all(|id| !in_edit.contains(id)),
            "{os:?}: {in_edit:?}"
        );
    }
    // The Mac's: the registry's keys and enabled states.
    let mac = Keymap::defaults(registry(), OperatingSystem::Mac);
    let state = everything();
    let shift = Modifiers::COMMAND.plus(Modifiers::SHIFT);
    let key = |modifiers, key| Some(Shortcut { modifiers, key });
    let mac_items = [
        (ActionId::SELECT_ALL, key(Modifiers::COMMAND, Key::A), true),
        (ActionId::SELECT_NONE, key(shift, Key::A), true),
        (ActionId::INVERT_SELECTION, key(shift, Key::I), true),
        (ActionId::SELECT_UNEDITED, None, true),
        (ActionId::PREVIOUS_SELECTION, key(shift, Key::D), true),
    ];
    for (id, key, enabled) in mac_items {
        let shown = shown(id, registry(), &mac, &state, Focus::None);
        assert_eq!(shown, Shown { enabled, key }, "{}", id.0);
    }
    // The ☰'s: Select, third, its items and line as the Mac's, its keys spelt as Linux
    // spells them; each item disabled where it would change nothing.
    let rests = State {
        select: actions::Selectable::default(),
        ..everything()
    };
    for (state, built) in [(everything(), true), (rests, false)] {
        let menu = drawn_menu(Locale::EnGb, &state);
        let select = tops(&menu)[3];
        assert_eq!(
            (select.id.as_str(), select.text.as_str()),
            ("menu-select", "&Select")
        );
        let line = |e: &popup::Entry| -> (String, Option<String>, bool) {
            match e {
                popup::Entry::Item(item) => {
                    (item.text.clone(), item.shortcut.clone(), item.enabled)
                }
                popup::Entry::Separator => ("—".to_owned(), None, false),
                popup::Entry::Heading(text) => panic!("a heading in Select: {text}"),
                popup::Entry::Submenu(s) => panic!("a submenu in Select: {}", s.id),
            }
        };
        let lines: Vec<_> = select.entries.iter().map(line).collect();
        let at = |text: &str, key: Option<&str>, enabled| {
            (text.to_owned(), key.map(str::to_owned), enabled)
        };
        assert_eq!(
            lines,
            [
                at("Select all", Some("Ctrl+A"), built),
                at("Select none", Some("Ctrl+Shift+A"), built),
                at("Invert selection", Some("Ctrl+Shift+I"), built),
                at("Select unedited", None, built),
                at("—", None, false),
                at("Previous selection", Some("Ctrl+Shift+D"), built),
            ]
        );
    }
}

#[test]
fn each_top_level_menu_has_an_access_key_of_its_own_in_every_language() {
    let state = everything();
    // AltGr types these on a Polish keyboard, so Alt cannot.
    const ALTGR: &str = "ąćęłńóśźż";
    for locale in Locale::ALL {
        let menu = drawn_menu(locale, &state);
        let mut keys = HashSet::new();
        for submenu in tops(&menu) {
            let key = submenu
                .access_key()
                .unwrap_or_else(|| panic!("{}: {} has none", locale.id(), submenu.id));
            let key = key.to_lowercase().next().unwrap_or(key);
            assert!(keys.insert(key), "{}: {key} twice", locale.id());
            assert!(!ALTGR.contains(key), "{}: {key}", locale.id());
            assert_eq!(menu.access_key(key), Some(submenu.id.as_str()));
        }
        // The Mac's Window menu too, which Windows and Linux do not have.
        let tr = Translator::new(locale);
        let window = popup::Submenu::new("menu-window", tr.text("menu-window"), vec![]);
        let key = window.access_key().expect("Window has one");
        assert!(menu.access_key(key).is_none(), "{}: {key}", locale.id());
    }
    assert_eq!(
        drawn_menu(Locale::Uk, &state).access_key('ф'),
        Some("menu-file")
    );
    assert_eq!(
        drawn_menu(Locale::Pl, &state).access_key('M'),
        Some("menu-help")
    );
    // Select's: S in English, и in Ukrainian (В being Window's), a in Polish (Z being
    // Photo's).
    for (locale, key) in [
        (Locale::EnGb, 's'),
        (Locale::EnUs, 's'),
        (Locale::Uk, 'и'),
        (Locale::Pl, 'a'),
    ] {
        let menu = drawn_menu(locale, &state);
        assert_eq!(menu.access_key(key), Some("menu-select"), "{}", locale.id());
    }
    // The file's word as a term has no `&`: only the menu's title carries it.
    let en = Translator::new(Locale::EnGb);
    assert_eq!(en.text("menu-file"), "&File");
}

/// The sheet's footer buttons' access keys (`docs/gui.md`, Sheets, Keys): each its own,
/// no top-level menu's, Window's included, and typed without AltGr, in every language:
/// the Import sheet's primary button's and Close's.
#[test]
fn the_sheet_s_footer_buttons_have_access_keys_no_menu_has_in_any_language() {
    const FOOTER: [&str; 2] = ["import-primary", "sheet-close"];
    const ALTGR: &str = "ąćęłńóśźż";
    let state = everything();
    for locale in Locale::ALL {
        let menu = drawn_menu(locale, &state);
        let tr = Translator::new(locale);
        let key_of = |id: &str| {
            let words = popup::Submenu::new(id, tr.text(id), vec![]);
            let key =
                (words.access_key()).unwrap_or_else(|| panic!("{}: {id} has none", locale.id()));
            key.to_lowercase().next().unwrap_or(key)
        };
        let window = key_of("menu-window");
        let mut keys = HashSet::new();
        for id in FOOTER {
            let key = key_of(id);
            assert!(keys.insert(key), "{}: {key} twice", locale.id());
            assert!(!ALTGR.contains(key), "{}: {key}", locale.id());
            assert!(menu.access_key(key).is_none(), "{}: {key}", locale.id());
            assert_ne!(key, window, "{}", locale.id());
        }
    }
}

#[test]
fn a_choice_names_its_action_by_id() {
    assert_eq!(chosen(registry(), "settings"), Some(ActionId::SETTINGS));
    assert_eq!(
        chosen(registry(), ActionId::PANEL_TABS[3].0),
        Some(ActionId::PANEL_TABS[3])
    );
    assert_eq!(chosen(registry(), "no-such-action"), None);
}

use apertrust_tools::{
    Place as Open, ProcessingDefinition, Reset, ToolDefinition, utility::UtilityDefinition,
};

/// The item naming `action` at `place`, in the section `section` at `order`.
const fn at(place: Open, section: u32, order: u32, action: &'static str) -> MenuItem {
    MenuItem {
        place,
        section: Section(section),
        order,
        entry: MenuEntry::Action(action),
    }
}

/// Every built-in tool's definition.
fn definitions() -> Vec<&'static ProcessingDefinition> {
    let tools = apertrust_tools::TOOLS.iter();
    tools.map(|tool| tool.definition()).collect()
}

fn leak(items: &[MenuItem]) -> &'static [MenuItem] {
    Box::leak(items.to_vec().into_boxed_slice())
}

/// A tool with nothing but `id` and the items it adds to context menus.
fn tool(id: &'static str, menus: &[MenuItem]) -> &'static ProcessingDefinition {
    let menus = leak(menus);
    Box::leak(Box::new(ProcessingDefinition {
        tool: ToolDefinition {
            id,
            tabs: &[],
            before: &[],
            after: &[],
            reset: Reset::Tool,
            presets: true,
            open_at_first: false,
            menus,
            toolbar: &[],
            cursors: &[],
            lives: apertrust_tools::Lives::ToolsPanel,
        },
        version: 1,
        layers: false,
        auto: false,
        switched: false,
        always_on: false,
        copy_safe: true,
        in_styles: false,
        publishes: &[],
        controls: &[],
        preset_rows: &[],
        views: &[],
        pickers: &[],
        facts: None,
    }))
}

/// Decision 91: every utility's items are within a tool's limits, each a registry
/// action, and those of the photo's and a thumbnail's menus in the menu bar on every
/// platform, so none is reached by a right-click alone; ⋯'s are reached in ⋯
/// (decision 93). Every tool's names its action in the registry.
#[test]
fn every_utility_s_item_is_within_the_limits_and_in_the_menu_bar() {
    let in_menus = |action: &str| {
        chosen(registry(), action)
            .is_some_and(|id| PLATFORMS.iter().all(|os| placed(*os).contains(&id)))
    };
    // What the check refuses: an action in no menu, one the registry lacks.
    assert!(in_menus(ActionId::RESET.0));
    assert!(!in_menus(ActionId::RESTART.0));
    assert!(!in_menus("no-such-action"));
    for utility in apertrust_tools::utility::UTILITIES {
        assert_eq!(
            apertrust_tools::check_menus(utility.tool.menus),
            Ok(()),
            "{}",
            utility.tool.id
        );
        for item in utility.tool.menus {
            for action in item.entry.actions() {
                let id = utility.tool.id;
                assert!(
                    chosen(registry(), action).is_some(),
                    "{id}: {action} is no registry action"
                );
                let reached = item.place == Open::Options || in_menus(action);
                assert!(reached, "{id}: {action}");
            }
            // A tool's sections, History's Reset alone first in Edit's.
            let reset = (utility.tool.id, item.section, item.order, item.entry)
                == ("history", Section::EDIT, 100, MenuEntry::Action("reset"));
            if !reset {
                let placed = apertrust_tools::check_section(item);
                assert_eq!(placed, Ok(()), "{}: {item:?}", utility.tool.id);
            }
        }
    }
    // History adds Reset alone to the photo's and a thumbnail's menus, and its ⋯ holds
    // its four.
    let history = apertrust_tools::utility::utility("history").unwrap();
    let at = |place| {
        (history.tool.menus.iter())
            .filter(|item| item.place == place)
            .map(|item| item.entry)
            .collect::<Vec<_>>()
    };
    for place in [Open::Photo, Open::Thumbnail] {
        assert_eq!(
            at(place),
            [MenuEntry::Action(ActionId::RESET.0)],
            "{place:?}"
        );
    }
    let options = [
        ActionId::COMPRESS_HISTORY,
        ActionId::TRUNCATE_HISTORY,
        ActionId::CREATE_STYLE,
        ActionId::DISCARD_HISTORY,
    ];
    assert_eq!(at(Open::Options), options.map(|id| MenuEntry::Action(id.0)));
    assert_eq!(history.tool.menus.len(), 6);
    for tool in definitions() {
        for action in tool.tool.menus.iter().flat_map(|item| item.entry.actions()) {
            let id = format!("tool-{}-{action}", tool.tool.id);
            assert!(
                chosen(registry(), &id).is_some(),
                "{id} is no registry action"
            );
        }
    }
}

/// What tools and utilities add to a place: each item there with its section and
/// order, the tools' as their registry actions; in ⋯ only its own tool's.
#[test]
fn tools_and_utilities_add_their_items_at_their_places() {
    let first = tool(
        "first",
        &[
            at(Open::Photo, 1000, 200, "auto"),
            at(Open::Options, 1000, 100, "auto"),
            at(Open::Photo, 5000, 100, "pick"),
        ],
    );
    let second = tool("second", &[at(Open::Thumbnail, 2000, 200, "level")]);
    let utilities = [UtilityDefinition {
        tool: ToolDefinition {
            id: "history",
            tabs: &[],
            before: &[],
            after: &[],
            reset: Reset::None,
            presets: false,
            open_at_first: false,
            menus: leak(&[
                at(Open::Photo, 1000, 100, "reset"),
                at(Open::Options, 4000, 100, "reset"),
            ]),
            toolbar: &[],
            cursors: &[],
            lives: apertrust_tools::Lives::ToolsPanel,
        },
        icon: "grid",
        measures: None,
        titles: &[],
        open: &[],
        rows_shown: false,
        tips: &[],
    }];
    let tools = [first, tool("none", &[]), second];
    let ids = |place, target: Target| -> Vec<(u32, u32, String)> {
        let added = added(place, &target, &tools, &utilities).into_iter();
        added
            .map(|item| (item.section.0, item.order, item.actions.join(",")))
            .collect()
    };
    let id = |section, order, action: &str| (section, order, action.to_string());
    assert_eq!(
        ids(Open::Photo, Target::Photo { point: None }),
        [
            id(1000, 200, "tool-first-auto"),
            id(5000, 100, "tool-first-pick"),
            id(1000, 100, "reset"),
        ]
    );
    assert_eq!(
        ids(Open::Thumbnail, Target::Selection),
        [id(2000, 200, "tool-second-level")]
    );
    assert_eq!(
        ids(Open::Options, Target::Tool("first")),
        [id(1000, 100, "tool-first-auto")]
    );
    assert_eq!(
        ids(Open::Options, Target::Tool("history")),
        [id(4000, 100, "reset")]
    );
    assert!(ids(Open::Options, Target::Tool("second")).is_empty());
}

/// A tool's ⋯ as the app builds it (decision 91): the app's editing items first, Reset
/// where its header has ↺ and Copy Settings and Paste Settings on a processing tool
/// alone, drawn disabled with their tip; then its own, History's four. Reset waits for
/// the header to enable it as ↺ is (`tool_panel::header::header`).
#[test]
fn a_tool_s_options_begin_with_the_app_s_items_that_apply_to_it() {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let state = everything();
    let ids = |tool| {
        let entries = options(&ctx, tool, registry(), &keymap, &state);
        let menu = popup::Request::pull_down(Rect::NOTHING, "", entries);
        lines(&menu)
            .into_iter()
            .map(|(id, ..)| id)
            .collect::<Vec<_>>()
    };
    let editing = [
        "section-reset",
        "section-copy-settings",
        "section-paste-settings",
    ];
    assert_eq!(ids("exposure"), editing);
    assert_eq!(
        ids("history"),
        [
            "section-reset",
            "-",
            "compress-history",
            "truncate-history",
            "create-style",
            "-",
            "discard-history"
        ]
    );
    assert_eq!(ids("export"), ["section-reset"]);
    assert!(ids("scopes").is_empty());
    assert!(ids("collections").is_empty());
    let entries = options(&ctx, "exposure", registry(), &keymap, &state);
    for item in items(&entries).into_iter().skip(1) {
        assert!(!item.enabled, "{}", item.id);
        assert_eq!(
            item.tip.as_deref(),
            Some("Coming in a later version"),
            "{}",
            item.id
        );
    }
}

/// Decision 91: the app's items in ⋯ sit in Edit's section below order 200, where a
/// tool's own may start, so no tool's item there falls between them or clashes with
/// one. 200 is where `check_section` lets a tool's item in Edit's section start.
#[test]
fn the_app_s_options_items_sit_in_edit_below_a_tool_s() {
    let tool_s = |order| apertrust_tools::check_section(&at(Open::Options, 1000, order, "a"));
    assert!(tool_s(200).is_ok());
    assert!(tool_s(199).is_err());
    let below = |item: &MenuItem| item.section == Section::EDIT && item.order < 200;
    let options = APP_ITEMS.iter().filter(|item| item.place == Open::Options);
    let ids: Vec<&str> = options
        .clone()
        .flat_map(|item| item.entry.actions().iter().copied())
        .collect();
    assert_eq!(
        ids,
        [
            ActionId::SECTION_RESET.0,
            ActionId::SECTION_COPY_SETTINGS.0,
            ActionId::SECTION_PASTE_SETTINGS.0
        ]
    );
    for item in options {
        assert!(below(item), "{item:?}");
    }
}

/// The menu lists the app's items and the added ones together by section, then order,
/// a line wherever the section changes: a tool's item may sit between two of the
/// app's sections, or before them all.
#[test]
fn a_menu_sorts_its_items_by_section_and_order_with_a_line_between_sections() {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let added = |section, order, action: &str| Added {
        section: Section(section),
        order,
        title: None,
        actions: vec![action.into()],
    };
    let menu = built(
        Place::Open(Open::Photo),
        &Target::Photo { point: None },
        &[
            added(5000, 100, "undo"),
            added(1000, 200, "redo"),
            added(1000, 100, "reset"),
            added(2500, 100, "show-log"),
        ],
        registry(),
        &Keymap::defaults(registry(), OperatingSystem::Nix),
        &State {
            photos: 1,
            ..everything()
        },
        &Steps::default(),
        (OperatingSystem::Nix, &translator(&ctx)),
        Rect::NOTHING,
    );
    let ids: Vec<String> = lines(&menu).into_iter().map(|(id, ..)| id).collect();
    assert_eq!(
        ids,
        [
            "reset",
            "menu-rating",
            "menu-colour-label",
            "redo",
            "-",
            "export",
            "-",
            "show-log",
            "-",
            "menu-background",
            "-",
            "undo"
        ]
    );
}

/// Every item's section and order at a place, the app's and those `tools` and
/// `utilities` add, that another item there has too.
fn clashes(
    place: Open,
    target: Target,
    tools: &[&ProcessingDefinition],
    utilities: &[UtilityDefinition],
) -> Vec<(Section, u32)> {
    let app = (APP_ITEMS.iter())
        .filter(|item| item.place == place)
        .map(|item| (item.section, item.order));
    let added = added(place, &target, tools, utilities).into_iter();
    let mut keys: Vec<_> = app
        .chain(added.map(|item| (item.section, item.order)))
        .collect();
    keys.sort();
    let twice = keys.windows(2).filter(|pair| pair[0] == pair[1]);
    twice.map(|pair| pair[0]).collect()
}

/// Decision 91: no two items in one place share a section and an order, the app's and
/// every tool's and utility's together, so their order is never left to chance; in ⋯
/// each tool's own with the app's.
#[test]
fn no_two_items_in_a_place_share_a_section_and_an_order() {
    let tools = definitions();
    let utilities = apertrust_tools::utility::UTILITIES;
    let mut targets = vec![
        (Open::Photo, Target::Photo { point: None }),
        (Open::Thumbnail, Target::Selection),
    ];
    let ids = (tools.iter().map(|definition| definition.tool.id))
        .chain(utilities.iter().map(|u| u.tool.id));
    targets.extend(ids.map(|id| (Open::Options, Target::Tool(id))));
    for (place, target) in targets {
        let clashes = clashes(place, target, &tools, utilities);
        assert!(clashes.is_empty(), "{place:?} {target:?}: {clashes:?}");
    }
    // What the check refuses: a tool's item where the app's Export… is.
    let export = tool("export", &[at(Open::Photo, 2000, 100, "send")]);
    assert_eq!(
        clashes(Open::Photo, Target::Photo { point: None }, &[export], &[]),
        [(Section::EXPORT, 100)]
    );
}

/// `groups`, each a group of actions' ids, as the context menu at `place` on `target`
/// shows them with `state`, on Linux in British English: each a section of its own,
/// after the app's.
fn context_menu(place: Open, target: Target, groups: &[&[&str]], state: &State) -> popup::Request {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let mut added = Vec::new();
    for (section, group) in (5000..).step_by(1000).zip(groups) {
        for (order, id) in (100..).step_by(100).zip(group.iter()) {
            added.push(Added {
                section: Section(section),
                order,
                title: None,
                actions: vec![id.to_string()],
            });
        }
    }
    built(
        Place::Open(place),
        &target,
        &added,
        registry(),
        &Keymap::defaults(registry(), OperatingSystem::Nix),
        state,
        &Steps::default(),
        (OperatingSystem::Nix, &translator(&ctx)),
        Rect::NOTHING,
    )
}

/// Each entry of `menu` as (id, enabled, key shown), a line as `-`.
fn lines(menu: &popup::Request) -> Vec<(String, bool, bool)> {
    menu.entries
        .iter()
        .map(|entry| match entry {
            popup::Entry::Item(item) => (item.id.clone(), item.enabled, item.shortcut.is_some()),
            popup::Entry::Separator => ("-".into(), true, false),
            popup::Entry::Heading(text) => (text.clone(), false, false),
            popup::Entry::Submenu(submenu) => (submenu.id.clone(), true, false),
        })
        .collect()
}

/// Decision 91: in the photo's and a thumbnail's menus, the app's items with them, an item
/// that cannot run is hidden, and its group with it, unless the photo is not yet live,
/// when it is shown disabled, but for one something else stops, its tip saying why
/// (`actions::why_unavailable`; Discard History…'s missing alert stands in, though no
/// tool adds it here); no item shows its key. ⋯ draws one disabled, with its tip, and
/// keys.
#[test]
fn the_photo_s_menu_hides_what_cannot_run_shows_what_waits_disabled_and_no_keys() {
    let groups: &[&[&str]] = &[&["undo", "redo"], &["discard-history"]];
    let line = |id: &str, enabled| (id.to_string(), enabled, false);
    let sep = || line("-", true);
    let bg = || line("menu-background", true);
    // No rating, so its submenus show only while the photo opens, their items disabled.
    let one = State {
        photos: 1,
        rating: None,
        ..everything()
    };
    let cannot = State {
        edited: false,
        undo: false,
        redo: false,
        discard: false,
        discard_why: Some("history-discard-no-alert"),
        ..one
    };
    // While the photo just made active opens, which no export takes yet.
    let waiting = State {
        photo: false,
        waiting: true,
        exportable: false,
        ..cannot
    };
    let none = State {
        waiting: false,
        ..waiting
    };
    let photo = Target::Photo { point: None };
    let cases = [
        (
            Open::Photo,
            photo,
            &one,
            vec![
                line("export", true),
                sep(),
                bg(),
                sep(),
                line("undo", true),
                line("redo", true),
                sep(),
                line("discard-history", true),
            ],
        ),
        (
            Open::Photo,
            photo,
            &cannot,
            vec![line("export", true), sep(), bg()],
        ),
        (
            Open::Photo,
            photo,
            &waiting,
            vec![
                line("menu-rating", true),
                line("menu-colour-label", true),
                sep(),
                line("export", false),
                sep(),
                bg(),
                sep(),
                line("undo", false),
                line("redo", false),
            ],
        ),
        (Open::Photo, photo, &none, vec![bg()]),
        (
            Open::Thumbnail,
            Target::Selection,
            &one,
            vec![
                line("export", true),
                sep(),
                line("undo", true),
                line("redo", true),
                sep(),
                line("discard-history", true),
            ],
        ),
        (
            Open::Thumbnail,
            Target::Selection,
            &cannot,
            vec![line("export", true)],
        ),
        (
            Open::Thumbnail,
            Target::Selection,
            &waiting,
            vec![
                line("menu-rating", true),
                line("menu-colour-label", true),
                sep(),
                line("export", false),
                sep(),
                line("undo", false),
                line("redo", false),
            ],
        ),
        (Open::Thumbnail, Target::Selection, &none, vec![]),
    ];
    for (place, target, state, expected) in cases {
        let menu = context_menu(place, target, groups, state);
        assert_eq!(lines(&menu), expected, "{place:?} {state:?}");
    }
    let groups: &[&[&str]] = &[&["undo", "redo"], &["reset"], &["discard-history"]];
    let options = State {
        redo: false,
        discard: false,
        discard_why: Some("history-discard-no-alert"),
        ..everything()
    };
    let menu = context_menu(Open::Options, Target::Tool("history"), groups, &options);
    let keyed = |id: &str, enabled, key| (id.to_string(), enabled, key);
    // Reset first, the app's, enabled by the header as its ↺ is (`tool_panel::header::header`).
    assert_eq!(
        lines(&menu),
        [
            keyed("section-reset", false, false),
            sep(),
            keyed("undo", true, true),
            keyed("redo", false, true),
            sep(),
            keyed("reset", true, false),
            sep(),
            keyed("discard-history", false, false),
        ]
    );
    let discard = items(&menu.entries)
        .into_iter()
        .find(|item| item.id == "discard-history")
        .unwrap();
    assert!(discard.tip.is_some());
    assert_eq!(menu.name, "History options");
}

/// A thumbnail's menu opened on one photo, chosen once several are selected, runs no
/// item that acts on one photo alone; the rest run, and Reset with one selected.
#[test]
fn a_stale_reset_from_a_thumbnail_s_menu_runs_not_once_several_are_selected() {
    assert_eq!(chosen_on_thumbnail(ActionId::RESET, 3), None);
    assert_eq!(
        chosen_on_thumbnail(ActionId::RESET, 1),
        Some(ActionId::RESET)
    );
    assert_eq!(
        chosen_on_thumbnail(ActionId::EXPORT, 3),
        Some(ActionId::EXPORT)
    );
}

/// The rating's and the labels' items, in the menu bar and a thumbnail's menu, end in the
/// person's notes for them; with none their words are unchanged, and their ids always.
#[test]
fn the_rating_s_and_the_labels_items_end_in_the_person_s_notes() {
    let mut notes = RatingNotes::default();
    notes.stars[2] = "Print candidates".to_owned();
    notes.labels[4] = "Sent to client".to_owned();
    let tr = Translator::new(Locale::EnGb);
    let state = everything();
    let noted = Steps {
        notes: Arc::new(notes.clone()),
        ..Steps::default()
    };
    let said = |id: ActionId, steps: &Steps| {
        let action = registry().action(id).expect("declared");
        words(action, steps, &state, &tr)
    };
    // The menu bar's: their words, then the note; none with none, and their ids kept.
    assert_eq!(
        said(ActionId::RATING[3], &noted),
        "3 stars · Print candidates"
    );
    assert_eq!(
        said(ActionId::LABEL[4], &noted),
        "Purple label · Sent to client"
    );
    assert_eq!(said(ActionId::RATING[2], &noted), "2 stars");
    assert_eq!(said(ActionId::RATING[0], &noted), "No stars");
    let none = Steps::default();
    assert_eq!(said(ActionId::RATING[3], &none), "3 stars");
    assert_eq!(said(ActionId::LABEL[4], &none), "Purple label");
    // A thumbnail's menu, from the notes the context holds.
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    apertrust_ui::components::set_rating_notes(&ctx, notes);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let one = State {
        photos: 1,
        exported: 1,
        ..everything()
    };
    let place = Place::Open(Open::Thumbnail);
    let menu = context(
        &ctx,
        place,
        &Target::Selection,
        registry(),
        &keymap,
        &one,
        Rect::NOTHING,
    );
    let items: Vec<(String, String)> = (menu.entries.iter())
        .filter_map(|entry| match entry {
            popup::Entry::Submenu(submenu) => Some(submenu.entries.iter()),
            _ => None,
        })
        .flatten()
        .filter_map(|entry| match entry {
            popup::Entry::Item(item) => Some((item.id.clone(), item.text.clone())),
            _ => None,
        })
        .collect();
    let item = |id: ActionId| {
        let found = items.iter().find(|(each, _)| each == id.0);
        found.map(|(_, text)| text.as_str())
    };
    assert_eq!(
        item(ActionId::RATING[3]),
        Some("3 stars · Print candidates")
    );
    assert_eq!(
        item(ActionId::LABEL[4]),
        Some("Purple label · Sent to client")
    );
    assert_eq!(item(ActionId::LABEL[0]), Some("Red label"));
}

/// The photo's and a thumbnail's menus as the app opens them (decision 91), by section:
/// History's Reset in Edit's, the app's Export… in Export's and, on the photo,
/// Background ▸ in View's. Reset is hidden from a thumbnail's while several photos are
/// selected, since it acts on one photo alone.
#[test]
fn the_photo_s_and_a_thumbnail_s_menus_hold_reset_export_and_background_in_order() {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let open = |place, target: Target, state: &State| {
        let place = Place::Open(place);
        context(
            &ctx,
            place,
            &target,
            registry(),
            &keymap,
            state,
            Rect::NOTHING,
        )
    };
    let words = |menu: &popup::Request| -> Vec<String> {
        let line = |entry: &popup::Entry| match entry {
            popup::Entry::Item(item) => item.text.clone(),
            popup::Entry::Submenu(submenu) => format!("{} ▸", submenu.text),
            popup::Entry::Heading(text) => text.clone(),
            popup::Entry::Separator => "-".into(),
        };
        menu.entries.iter().map(line).collect()
    };
    let one = State {
        photos: 1,
        exported: 1,
        ..everything()
    };
    let photo = Target::Photo {
        point: Some([0.5, 0.5]),
    };
    let menu = open(Open::Photo, photo, &one);
    assert_eq!(menu.name, "Photo");
    assert_eq!(
        words(&menu),
        [
            "Reset",
            "Rating ▸",
            "Colour Label ▸",
            "-",
            "Export…",
            "-",
            "Background ▸",
            "Orientation ▸"
        ]
    );
    // Orientation's buttons, in their order, as its submenu.
    let orientation = match menu.entries.last() {
        Some(popup::Entry::Submenu(submenu)) => submenu,
        other => panic!("not Orientation ▸: {other:?}"),
    };
    let buttons: Vec<&str> = (orientation.entries.iter())
        .map(|entry| match entry {
            popup::Entry::Item(item) => item.id.as_str(),
            other => panic!("not a button's: {other:?}"),
        })
        .collect();
    assert_eq!(
        buttons,
        [
            "tool-flip-rotate_ccw",
            "tool-flip-rotate_cw",
            "tool-flip-flip_horizontally",
            "tool-flip-flip_vertically"
        ]
    );
    // On a photo open for viewing only, neither Reset, the rating nor Orientation's
    // buttons can run, and they go, their submenus with them.
    let viewing = State {
        editable: false,
        view_only: true,
        rating: None,
        ..one
    };
    let menu = open(Open::Photo, photo, &viewing);
    assert_eq!(words(&menu), ["Export…", "-", "Background ▸"]);
    // Nor while it loads: what waits for it to go live would never run there.
    let loading = State {
        waiting: true,
        ..viewing
    };
    let menu = open(Open::Photo, photo, &loading);
    assert_eq!(words(&menu), ["Export…", "-", "Background ▸"]);
    let menu = open(Open::Thumbnail, Target::Selection, &one);
    assert_eq!(menu.name, "Thumbnail");
    assert_eq!(
        words(&menu),
        ["Reset", "Rating ▸", "Colour Label ▸", "-", "Export…"]
    );
    // Several selected: a thumbnail's acts on them, and Reset on one alone; the photo's
    // on the active photo, as Edit › Reset does.
    let several = State {
        photos: 2,
        exported: 2,
        ..one
    };
    let menu = open(Open::Thumbnail, Target::Selection, &several);
    assert_eq!(
        words(&menu),
        ["Rating ▸", "Colour Label ▸", "-", "Export 2 Photos…"]
    );
    let menu = open(Open::Photo, photo, &several);
    assert_eq!(words(&menu)[0], "Reset");
    // Nothing to reset: hidden.
    let unedited = State {
        edited: false,
        ..one
    };
    let menu = open(Open::Photo, photo, &unedited);
    let rating = ["Rating ▸", "Colour Label ▸", "-"];
    let rest = ["Export…", "-", "Background ▸", "Orientation ▸"];
    assert_eq!(words(&menu), [&rating[..], &rest[..]].concat());
}

/// One line of a menu as a test reads it: its words, whether enabled, its check mark,
/// its key and its tip.
type Line = (String, bool, Option<bool>, Option<String>, Option<String>);

/// The lines of `entries`, a submenu by its words and a line as `—`.
fn guide_lines(entries: &[popup::Entry]) -> Vec<Line> {
    (entries.iter())
        .map(|entry| match entry {
            popup::Entry::Item(item) => (
                item.text.clone(),
                item.enabled,
                item.checked,
                item.shortcut.clone(),
                item.tip.clone(),
            ),
            popup::Entry::Submenu(submenu) => (submenu.text.clone(), true, None, None, None),
            popup::Entry::Separator | popup::Entry::Heading(_) => {
                ("—".to_owned(), false, None, None, None)
            }
        })
        .collect()
}

/// Decision 92: View › Guides ▸, right after the zoom, holds Guides, checked while on
/// with its key G, a line, darktable's ten types, the one in use checked, a line, then
/// Flip ▸ with darktable's four, drawn disabled with why while the type takes none.
#[test]
fn view_guides_holds_guides_darktable_s_types_and_flip() {
    use apertrust_ui::guides::{Guide, GuideFlip};
    let tr = Translator::new(Locale::EnGb);
    for os in PLATFORMS {
        let view = menus(os).find(|m| m.title == "menu-view").expect("View");
        let groups = groups(view, os);
        assert!(matches!(groups[1][..], [Entry::Submenu(menu)] if menu.title == "menu-guides"));
        let keymap = Keymap::defaults(registry(), os);
        let mut state = everything();
        state.guides = false;
        state.guide = Guide::GoldenSpiral;
        state.guide_flip = GuideFlip::Vertically;
        let lists = Lists::default();
        let steps = Steps::default();
        let guides = drawn(&GUIDES, os, registry(), &keymap, &state, lists, &steps, &tr);
        assert_eq!(guides.text, "Guides");
        let lines = guide_lines(&guides.entries);
        let words: Vec<&str> = lines.iter().map(|line| line.0.as_str()).collect();
        assert_eq!(
            words,
            [
                "Guides",
                "—",
                "Grid",
                "Rules of thirds",
                "Metering",
                "Perspective",
                "Diagonal method",
                "Harmonious triangles",
                "Golden sections",
                "Golden spiral",
                "Golden spiral sections",
                "Golden mean (all guides)",
                "—",
                "Flip",
            ],
            "{os:?}"
        );
        assert_eq!(lines[0].2, Some(false));
        assert_eq!(lines[0].3.as_deref(), Some("G"));
        let checked: Vec<&str> = (lines.iter())
            .filter(|line| line.2 == Some(true))
            .map(|line| line.0.as_str())
            .collect();
        assert_eq!(checked, ["Golden spiral"]);
        let popup::Entry::Submenu(flip) = &guides.entries[13] else {
            panic!("no Flip ▸");
        };
        let flips = guide_lines(&flip.entries);
        let expected = |enabled: bool, tip: Option<&str>| {
            ["None", "Horizontally", "Vertically", "Both"].map(|words| {
                let checked = Some(words == "Vertically");
                (
                    words.to_owned(),
                    enabled,
                    checked,
                    None,
                    tip.map(str::to_owned),
                )
            })
        };
        assert_eq!(flips, expected(true, None), "{os:?}");
        // Rules of thirds takes no flip: each disabled, saying why.
        state.guide = Guide::RulesOfThirds;
        let guides = drawn(&GUIDES, os, registry(), &keymap, &state, lists, &steps, &tr);
        let popup::Entry::Submenu(flip) = &guides.entries[13] else {
            panic!("no Flip ▸");
        };
        let why = "Only harmonious triangles and the golden guides flip";
        assert_eq!(guide_lines(&flip.entries), expected(false, Some(why)));
    }
}

/// The photo's Background ▸ is View › Background's items, in its order, so the two
/// never differ.
#[test]
fn the_photo_s_background_submenu_is_view_background_s_items() {
    let background = APP_ITEMS.iter().find_map(|item| match item.entry {
        MenuEntry::Submenu { title, actions } if title == BACKGROUND.title => Some(actions),
        _ => None,
    });
    let mut menu_bar = Vec::new();
    placed_in(&BACKGROUND, OperatingSystem::Nix, &mut menu_bar);
    let menu_bar: Vec<&str> = menu_bar.iter().map(|id| id.0).collect();
    assert_eq!(background, Some(&menu_bar[..]));
}

/// A line or a submenu left with nothing by hidden items goes with them, and every
/// key with them.
#[test]
fn a_context_menu_drops_the_lines_and_submenus_its_hidden_items_leave() {
    let item = |id: &str, enabled| {
        popup::Entry::from(popup::Item::new(id, id).enabled(enabled).shortcut("Ctrl+K"))
    };
    let submenu = |entries| popup::Entry::from(popup::Submenu::new("sub", "Sub", entries));
    let entries = vec![
        popup::Entry::Separator,
        item("gone", false),
        popup::Entry::Separator,
        submenu(vec![item("gone-too", false), popup::Entry::Separator]),
        popup::Entry::Separator,
        item("kept", true),
        popup::Entry::Separator,
        submenu(vec![item("inner", true)]),
        popup::Entry::Separator,
    ];
    let kept = pared(entries.clone(), false);
    assert_eq!(
        kept,
        [
            popup::Item::new("kept", "kept").into(),
            popup::Entry::Separator,
            submenu(vec![popup::Item::new("inner", "inner").into()]),
        ]
    );
    // Waiting, the disabled items stay, still without keys.
    let waiting = pared(entries, true);
    assert_eq!(items(&waiting).len(), 4);
    assert!(items(&waiting).iter().all(|item| item.shortcut.is_none()));
}

/// Decision 91's cap: the photo's and a thumbnail's menus, with every item every tool
/// and utility adds there shown, hold at most 16 items, a submenu one, its own children
/// held by `MOST_IN_SUBMENU`. An item past it needs a decision.
#[test]
fn the_photo_s_and_a_thumbnail_s_menus_hold_at_most_16_items() {
    for (place, target) in [
        (
            Open::Photo,
            Target::Photo {
                point: Some([0.5, 0.5]),
            },
        ),
        (Open::Thumbnail, Target::Selection),
    ] {
        let tools = definitions();
        let added = added(place, &target, &tools, apertrust_tools::utility::UTILITIES);
        // The app's own submenus within the submenu's cap, as a tool's are checked.
        let most = apertrust_tools::MOST_IN_SUBMENU;
        for item in app_items(place, &target) {
            assert!(item.actions.len() <= most, "{place:?}: {item:?}");
        }
        let all = app_items(place, &target).into_iter().chain(added);
        let count = all.count();
        assert!(count <= 16, "{place:?} holds {count} items");
    }
}

/// A History step's menu (decision 91), named by its step: Go to Step and Show Tool,
/// a line, then Compress up to Here and Truncate after Here, each with no key and its
/// tip, enabled from the step: none without one, as from the keys; Go to Step not on
/// the end, Truncate after Here not with nothing after it, and the three that change
/// the edit not while the photo takes none, Show Tool still opening the tool.
#[test]
fn a_step_s_menu_holds_its_four_items_enabled_from_the_step() {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let target = Target::Step { number: 3 };
    let open = |state: &State| {
        context(
            &ctx,
            Place::Step,
            &target,
            registry(),
            &keymap,
            state,
            Rect::NOTHING,
        )
    };
    let lines = |menu: &popup::Request| -> Vec<(String, bool)> {
        let line = |entry: &popup::Entry| match entry {
            popup::Entry::Item(item) => {
                assert!(item.shortcut.is_none() && item.tip.is_some(), "{item:?}");
                (item.text.clone(), item.enabled)
            }
            popup::Entry::Separator => ("-".into(), true),
            other => panic!("not a step's item: {other:?}"),
        };
        menu.entries.iter().map(line).collect()
    };
    let line = |words: &str, enabled| (words.to_owned(), enabled);
    let stepping = actions::Stepping {
        end: false,
        tool: true,
        truncate: true,
    };
    let on = State {
        step: Some(stepping),
        ..everything()
    };
    let menu = open(&on);
    assert_eq!(menu.name, "Step 3");
    assert_eq!(
        lines(&menu),
        [
            line("Go to Step", true),
            line("Show Tool", true),
            line("-", true),
            line("Compress up to Here", true),
            line("Truncate after Here", true),
        ]
    );
    let enabled = |state: &State| -> Vec<bool> {
        let menu = open(state);
        let items = lines(&menu).into_iter().filter(|(words, _)| words != "-");
        items.map(|(_, enabled)| enabled).collect()
    };
    let at_end = State {
        step: Some(actions::Stepping {
            end: true,
            truncate: false,
            ..stepping
        }),
        ..on
    };
    assert_eq!(enabled(&at_end), [false, true, true, false]);
    let no_tool = State {
        step: Some(actions::Stepping {
            tool: false,
            ..stepping
        }),
        ..on
    };
    assert_eq!(enabled(&no_tool), [true, false, true, true]);
    // Open for viewing only, or not yet live: no edit taken, so nothing compresses.
    let viewing = State {
        editable: false,
        view_only: true,
        compress: false,
        truncate: false,
        ..on
    };
    assert_eq!(enabled(&viewing), [false, true, false, false]);
    let modal = State { modal: true, ..on };
    assert_eq!(enabled(&modal), [false; 4]);
    assert_eq!(enabled(&everything()), [false; 4]);
}

/// A job's row's menu (decision 91), named Job: Cancel, a line, then Show in Folder,
/// worded as the platform's file manager is, and Copy Error, each shown only where its
/// job allows it and with no key, whatever else the state says; none where it allows
/// nothing, as for a row with no menu.
#[test]
fn a_job_s_menu_holds_only_what_its_job_allows() {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let tr = translator(&ctx);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let show = tr.text(crate::reveal::FILE_MANAGER.show_message());
    let open = |cancel, show, copy, state: &State| {
        let target = Target::Job(actions::JobItems { cancel, show, copy });
        context(
            &ctx,
            Place::Job,
            &target,
            registry(),
            &keymap,
            state,
            Rect::NOTHING,
        )
    };
    let lines = |menu: &popup::Request| -> Vec<String> {
        let line = |entry: &popup::Entry| match entry {
            popup::Entry::Item(item) => {
                assert!(item.enabled && item.shortcut.is_none(), "{item:?}");
                item.text.clone()
            }
            popup::Entry::Separator => "-".into(),
            other => panic!("not a job's item: {other:?}"),
        };
        menu.entries.iter().map(line).collect()
    };
    let all = open(true, true, true, &everything());
    assert_eq!(all.name, "Job");
    assert_eq!(lines(&all), ["Cancel", "-", show.as_str(), "Copy Error"]);
    // The main window's state stops none of them: the jobs window is beside any dialog.
    let modal = State {
        modal: true,
        dialog: true,
        dialog_window: true,
        ..everything()
    };
    // What the job allows, Cancel, Show in Folder and Copy Error, and the menu.
    type Case<'a> = ((bool, bool, bool), &'a [&'a str]);
    let cases: [Case; 5] = [
        ((true, false, false), &["Cancel"]),
        ((true, true, false), &["Cancel", "-", show.as_str()]),
        ((false, true, false), &[show.as_str()]),
        ((false, false, true), &["Copy Error"]),
        ((false, true, true), &[show.as_str(), "Copy Error"]),
    ];
    for ((cancel, shows, copy), expected) in cases {
        for state in [everything(), modal] {
            let menu = open(cancel, shows, copy, &state);
            assert_eq!(lines(&menu), expected, "{cancel} {shows} {copy}");
        }
    }
    assert!(open(false, false, false, &everything()).entries.is_empty());
    // From anywhere else, with no job, none of them runs.
    for id in [
        ActionId::JOB_CANCEL,
        ActionId::JOB_SHOW_IN_FOLDER,
        ActionId::JOB_COPY_ERROR,
    ] {
        let action = registry().action(id).expect("declared");
        assert!(!action.enabled(&everything()), "{}", id.0);
        assert!(action.keys.is_empty(), "{}", id.0);
    }
}

/// The surround's menu is View › Background's items alone, as it was before the
/// places: each background checked as chosen, enabled, with no line, named Background.
#[test]
fn the_surround_s_menu_is_view_background_s_items() {
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let state = everything();
    let anchor = Rect::from_min_size(egui::pos2(30.0, 40.0), egui::Vec2::ZERO);
    let menu = context(
        &ctx,
        Place::Surround,
        &Target::App,
        registry(),
        &keymap,
        &state,
        anchor,
    );
    let tr = translator(&ctx);
    let background = drawn(
        &BACKGROUND,
        OperatingSystem::Nix,
        registry(),
        &keymap,
        &state,
        Lists::default(),
        &Steps::default(),
        &tr,
    );
    assert_eq!(
        menu,
        popup::Request::pull_down(anchor, "Background", background.entries)
    );
    let words: Vec<(&str, Option<bool>)> = menu
        .entries
        .iter()
        .map(|entry| match entry {
            popup::Entry::Item(item) if item.enabled && item.shortcut.is_none() => {
                (item.text.as_str(), item.checked)
            }
            other => panic!("not a background's item: {other:?}"),
        })
        .collect();
    assert_eq!(
        words,
        [
            ("Black", Some(false)),
            ("Very dark", Some(false)),
            ("Dark", Some(true)),
            ("Medium", Some(false)),
            ("Light", Some(false)),
            ("White", Some(false)),
        ]
    );
}

/// Each line of `menu` as (id, words, enabled, checked, tip), a line between groups as
/// `-`; none may show its keys.
#[allow(
    clippy::type_complexity,
    reason = "a line's parts, as the test reads them"
)]
fn toolbar_lines(
    menu: &popup::Request,
) -> Vec<(String, String, bool, Option<bool>, Option<String>)> {
    (menu.entries.iter())
        .map(|entry| match entry {
            popup::Entry::Item(item) => {
                assert!(item.shortcut.is_none(), "{} shows its keys", item.id);
                let (id, text) = (item.id.clone(), item.text.clone());
                (id, text, item.enabled, item.checked, item.tip.clone())
            }
            popup::Entry::Separator => ("-".into(), String::new(), false, None, None),
            other => panic!("not a toolbar menu's: {other:?}"),
        })
        .collect()
}

/// The toolbar menu opened on `item`, with `state` on `os`, in British English.
fn toolbar_menu(item: Option<&'static str>, state: &State, os: OperatingSystem) -> popup::Request {
    let ctx = egui::Context::default();
    ctx.set_os(os);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(registry(), os);
    let target = Target::Toolbar { item };
    context(
        &ctx,
        Place::Toolbar,
        &target,
        registry(),
        &keymap,
        state,
        Rect::NOTHING,
    )
}

/// Decision 92: on Guides, the toolbar menu opens Guides' own menu first, named Guides:
/// darktable's ten types, the one in use checked, a line, Flip ▸ with its four, a line,
/// then the toolbar menu's entries, Toolbar Labels first. None shows its keys. Elsewhere
/// on the Toolbar it is the toolbar menu alone.
#[test]
fn guides_opens_its_own_menu_then_the_toolbar_menu() {
    use apertrust_ui::guides::{Guide, GuideFlip};
    let mut state = everything();
    state.guide = Guide::Perspective;
    state.guide_flip = GuideFlip::Both;
    for os in PLATFORMS {
        let menu = toolbar_menu(Some("guides"), &state, os);
        assert_eq!(menu.name, "Guides");
        let lines = guide_lines(&menu.entries);
        let words: Vec<&str> = lines.iter().map(|line| line.0.as_str()).collect();
        assert_eq!(
            words,
            [
                "Grid",
                "Rules of thirds",
                "Metering",
                "Perspective",
                "Diagonal method",
                "Harmonious triangles",
                "Golden sections",
                "Golden spiral",
                "Golden spiral sections",
                "Golden mean (all guides)",
                "—",
                "Flip",
                "—",
                "Toolbar labels",
                "Customise toolbar…",
            ],
            "{os:?}"
        );
        let checked: Vec<&str> = (lines.iter())
            .filter(|line| line.2 == Some(true))
            .map(|line| line.0.as_str())
            .collect();
        assert_eq!(checked, ["Perspective", "Toolbar labels"]);
        assert!(lines.iter().all(|line| line.3.is_none()), "keys shown");
        // Perspective takes no flip: Flip's four are disabled, keyless, saying why.
        let popup::Entry::Submenu(flip) = &menu.entries[11] else {
            panic!("no Flip ▸");
        };
        assert_eq!(flip.entries.len(), 4);
        for line in guide_lines(&flip.entries) {
            assert!(!line.1 && line.3.is_none(), "{line:?}");
            assert!(line.4.is_some(), "{line:?}");
        }
        // The Toolbar's empty area and an item without one: the toolbar menu alone.
        for item in [None, Some("undo")] {
            let menu = toolbar_menu(item, &state, os);
            assert_eq!(menu.name, "Toolbar");
            assert!(!(guide_lines(&menu.entries).iter()).any(|line| line.0 == "Grid"));
        }
    }
}

/// Decision 92 (and 91): every item of an action's own menu on the Toolbar, and of what
/// » holds for it, is reachable without a right-click, in the menu bar on every platform;
/// » holds the action itself first.
#[test]
fn every_item_of_an_action_s_own_menu_is_in_the_menu_bar() {
    for os in PLATFORMS {
        let placed = placed(os);
        for menu in &ACTION_MENUS {
            let own = held(menu.own);
            assert!(!own.is_empty());
            for id in own.iter().chain(&held(menu.folded)) {
                assert!(placed.contains(id), "{os:?}: {} is in no menu", id.0);
            }
            assert_eq!(held(menu.folded).first(), Some(&menu.action));
            assert!(!own.contains(&menu.action), "{}", menu.action.0);
        }
    }
}

/// The ids of `entries`, a line `-`, a submenu its own id.
fn ids(entries: &[popup::Entry]) -> Vec<String> {
    (entries.iter())
        .map(|entry| match entry {
            popup::Entry::Item(item) => item.id.clone(),
            popup::Entry::Submenu(submenu) => submenu.id.clone(),
            _ => "-".to_owned(),
        })
        .collect()
}

/// Decision 92: the customise menu on an item holds Move Left, Move Right and Remove
/// from Toolbar, a line, Add ▸, a line, Reset Toolbar, Toolbar Labels, a line and Done;
/// on empty space the first three are left out. Move Left rests on the first item and
/// Move Right on the last. No item shows its keys.
#[test]
fn the_customise_menu_holds_its_items_in_order() {
    let tr = Translator::new(Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let anchor = Rect::NOTHING;
    let placed = ["import", "undo"];
    let state = |place| State {
        customising: true,
        modal: true,
        dialog: true,
        toolbar_place: place,
        ..everything()
    };
    let on = |place| {
        let request = customise(
            registry(),
            &keymap,
            &state(place),
            OperatingSystem::Nix,
            &tr,
            &placed,
            anchor,
        );
        request.entries
    };
    let item = on(Some((0, 2)));
    assert_eq!(
        ids(&item),
        [
            "toolbar-move-left",
            "toolbar-move-right",
            "toolbar-remove",
            "-",
            TOOLBAR_ADD,
            "-",
            "reset-toolbar",
            "toolbar-labels",
            "-",
            "toolbar-done",
        ]
    );
    let enabled = |entries: &[popup::Entry], id: &str| {
        entries
            .iter()
            .any(|entry| matches!(entry, popup::Entry::Item(item) if item.id == id && item.enabled))
    };
    assert!(!enabled(&item, "toolbar-move-left"));
    assert!(enabled(&item, "toolbar-move-right"));
    assert!(enabled(&item, "toolbar-remove"));
    assert!(enabled(&item, "toolbar-done"));
    assert!(enabled(&item, "toolbar-labels"));
    let last = on(Some((1, 2)));
    assert!(enabled(&last, "toolbar-move-left"));
    assert!(!enabled(&last, "toolbar-move-right"));
    let empty = on(None);
    assert_eq!(
        ids(&empty),
        [
            TOOLBAR_ADD,
            "-",
            "reset-toolbar",
            "toolbar-labels",
            "-",
            "toolbar-done"
        ]
    );
    let keyless = (item.iter()).all(|entry| match entry {
        popup::Entry::Item(item) => item.shortcut.is_none(),
        _ => true,
    });
    assert!(keyless);
    // Reset rests under `--conf workspace`, saying why; Done still runs.
    let given = State {
        workspace_given: true,
        ..state(None)
    };
    let request = customise(
        registry(),
        &keymap,
        &given,
        OperatingSystem::Nix,
        &tr,
        &placed,
        anchor,
    );
    assert!(!enabled(&request.entries, "reset-toolbar"));
    assert!(enabled(&request.entries, "toolbar-done"));
}

/// Decision 92: Add ▸ lists what is not placed in the set's order, the parts, the app's
/// actions, a submenu per tool with items left, then the two spacings, always; what is
/// placed is left out, and a group left empty with its line, so with everything placed
/// it holds the spacings alone. No platform lists a menu button.
#[test]
fn add_lists_what_is_not_placed() {
    let tr = Translator::new(Locale::EnGb);
    let entries = |placed: &[&str]| match add_entry(&tr, placed) {
        popup::Entry::Submenu(submenu) => submenu.entries,
        other => panic!("{other:?}"),
    };
    let added = |entries: &[popup::Entry]| -> Vec<&'static str> {
        let mut found = Vec::new();
        for entry in entries {
            match entry {
                popup::Entry::Item(item) => found.extend(toolbar_added(&item.id)),
                popup::Entry::Submenu(submenu) => {
                    let inner = submenu.entries.iter().filter_map(|entry| match entry {
                        popup::Entry::Item(item) => toolbar_added(&item.id),
                        _ => None,
                    });
                    found.extend(inner);
                }
                _ => {}
            }
        }
        found
    };
    let set: Vec<&'static str> = crate::toolbar::set().iter().map(|p| p.id).collect();
    let nothing = entries(&[]);
    assert_eq!(added(&nothing), set, "everything, in the set's order");
    assert!(!added(&nothing).contains(&"menu-button"));
    let placed = ["undo", "jobs", "import", "tool-flip-rotate_cw", "space"];
    let some = added(&entries(&placed));
    for id in ["undo", "jobs", "import", "tool-flip-rotate_cw"] {
        assert!(!some.contains(&id), "{id} is placed");
    }
    assert!(some.contains(&"space") && some.contains(&"flexible-space"));
    assert!(
        some.contains(&"tool-flip-rotate_ccw"),
        "Orientation keeps its submenu"
    );
    let everything: Vec<&str> = set.clone();
    let all = entries(&everything);
    assert_eq!(
        ids(&all),
        ["toolbar-add/space", "toolbar-add/flexible-space"]
    );
    // Every tool's submenu holds that tool's items and no other.
    for entry in &nothing {
        if let popup::Entry::Submenu(submenu) = entry {
            let tool = submenu.id.trim_start_matches("toolbar-add/tool-");
            for entry in &submenu.entries {
                let popup::Entry::Item(item) = entry else {
                    continue;
                };
                let id = toolbar_added(&item.id).expect("an item of the set");
                let placed = crate::toolbar::set().iter().find(|p| p.id == id).unwrap();
                let of = matches!(placed.kind, crate::toolbar::Kind::Tool(t) if t == tool);
                assert!(of, "{id} is not {tool}'s");
            }
        }
    }
    assert_eq!(toolbar_added("toolbar-add/menu-button"), None);
    assert_eq!(toolbar_added("toolbar-add/undo"), Some("undo"));
}

/// Decision 92: the toolbar menu, named Toolbar, holds Toolbar Labels, checked while the
/// labels are on, and Customise Toolbar…, enabled, the same on an item, on the empty
/// areas and on the menu button: no Hide and no Reset Toolbar, since arranging and its
/// reset are the customise mode's alone. None shows keys.
#[test]
fn the_toolbar_menu_holds_its_items_as_their_states_say() {
    let line = |id: &str, text: &str, enabled, checked, tip: &Option<String>| {
        (
            id.to_owned(),
            text.to_owned(),
            enabled,
            checked,
            tip.clone(),
        )
    };
    let rest = |labels| {
        vec![
            line(
                "toolbar-labels",
                "Toolbar labels",
                true,
                Some(labels),
                &None,
            ),
            line("customise-toolbar", "Customise toolbar…", true, None, &None),
        ]
    };
    for labels in [true, false] {
        let state = State {
            toolbar_labels: labels,
            ..everything()
        };
        // On Undo, on Linux, and on the empty areas, as on the menu button: the two.
        let menu = toolbar_menu(Some("undo"), &state, OperatingSystem::Nix);
        assert_eq!(menu.name, "Toolbar");
        assert_eq!(toolbar_lines(&menu), rest(labels));
        let menu = toolbar_menu(None, &state, OperatingSystem::Windows);
        assert_eq!(toolbar_lines(&menu), rest(labels));
    }
    // On the Mac, on a tool's item and on the save state, the same two.
    let state = everything();
    for item in ["tool-flip-rotate_cw", "save-state"] {
        let mac = toolbar_menu(Some(item), &state, OperatingSystem::Mac);
        assert_eq!(toolbar_lines(&mac), rest(state.toolbar_labels), "{item}");
    }
    // Under a modal dialog nothing runs: Toolbar Labels rests.
    let modal = State {
        modal: true,
        ..everything()
    };
    let lines = toolbar_lines(&toolbar_menu(Some("undo"), &modal, OperatingSystem::Nix));
    let ids: Vec<&str> = lines.iter().map(|(id, ..)| id.as_str()).collect();
    assert_eq!(ids, ["toolbar-labels", "customise-toolbar"]);
    assert!(
        lines.iter().all(|(_, _, enabled, ..)| !enabled),
        "{lines:?}"
    );
}

/// Decision 92: Reset Toolbar is the customise mode's alone: in its menu, enabled only
/// while the draft differs from the default or the workspace's file holds a list, and
/// disabled, saying why, while `--conf` sets the workspace, as Workspace ▸'s items are;
/// at rest it never runs.
#[test]
fn reset_toolbar_runs_only_while_customising_with_something_to_reset() {
    let tr = Translator::new(Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Mac);
    let reset = |state: &State| {
        let request = customise(
            registry(),
            &keymap,
            state,
            OperatingSystem::Mac,
            &tr,
            &[],
            Rect::NOTHING,
        );
        let line = (request.entries.into_iter()).find_map(|entry| match entry {
            popup::Entry::Item(item) if item.id == "reset-toolbar" => Some(item),
            _ => None,
        });
        let item = line.expect("Reset Toolbar");
        (item.enabled, item.tip)
    };
    let customising = State {
        customising: true,
        modal: true,
        dialog: true,
        ..everything()
    };
    assert_eq!(reset(&customising), (true, None));
    let none = State {
        toolbar_kept: false,
        ..customising
    };
    assert_eq!(reset(&none), (false, None));
    let at_rest = registry().action(ActionId::RESET_TOOLBAR).unwrap();
    assert!(
        !at_rest.enabled(&everything()),
        "Reset Toolbar runs at rest"
    );
    for kept in [true, false] {
        let given = State {
            toolbar_kept: kept,
            workspace_given: true,
            ..customising
        };
        let (enabled, tip) = reset(&given);
        assert!(!enabled, "kept {kept}");
        let tip = tip.expect("why");
        assert!(tip.contains("--conf"), "{tip}");
    }
}

/// Decision 92: View › Panels, in View on every platform, holds the toolbar menu's
/// Toolbar Labels, checked from the state, and Customise Toolbar…, so each is reached
/// without a right-click (decision 91); no Reset Toolbar, the customise mode's alone, and
/// no Show Menu Button, since nothing hides the menu button.
#[test]
fn view_panels_holds_the_toolbar_menu_s_items() {
    let ctx = egui::Context::default();
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let tr = translator(&ctx);
    for os in PLATFORMS {
        let view = menus(os).find(|menu| menu.title == "menu-view").unwrap();
        let held = groups(view, os).into_iter().flatten();
        assert!(
            held.into_iter()
                .any(|entry| matches!(entry, Entry::Submenu(menu) if menu.title == "menu-panels")),
            "{os:?}"
        );
        let keymap = Keymap::defaults(registry(), os);
        let state = State {
            toolbar_labels: false,
            ..everything()
        };
        let steps = Steps::default();
        let panels = drawn(
            &PANELS,
            os,
            registry(),
            &keymap,
            &state,
            Lists::default(),
            &steps,
            &tr,
        );
        assert_eq!(panels.text, "Panels");
        let lines: Vec<(String, bool, Option<bool>, Option<String>)> = (panels.entries.iter())
            .map(|entry| match entry {
                popup::Entry::Item(item) => (
                    item.id.clone(),
                    item.enabled,
                    item.checked,
                    item.tip.clone(),
                ),
                other => panic!("{other:?}"),
            })
            .collect();
        let expected = vec![
            ("toolbar-labels".into(), true, Some(false), None),
            ("customise-toolbar".into(), true, None, None),
        ];
        assert_eq!(lines, expected, "{os:?}");
    }
}

/// Decision 91: the Browser's own menu, on its empty space, is Select All and Select
/// None, a line, then the browser bar's options menu exactly as the browser bar builds
/// its own, both from `BrowserBarAction::OPTIONS`. Compared as each is built, the bar's
/// as its right-click hands it to the popup service, so neither can drift from the
/// other.
#[test]
fn the_browser_s_menu_is_select_all_select_none_then_the_browser_bar_s_options() {
    use std::sync::{Arc, Mutex};

    use apertrust_ui::Theme;
    use apertrust_ui::components::{Browser, BrowserPosition, Thumb};
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    /// A popup service that takes every request, keeping them.
    struct Recording(Mutex<Vec<popup::Request>>);

    impl popup::Service for Recording {
        fn takes(&self, _: &popup::Request) -> bool {
            true
        }

        fn open(&self, _: egui::Id, request: popup::Request) {
            self.0.lock().unwrap().push(request);
        }
    }

    let state = State {
        browser: crate::settings::BrowserSettings {
            labels: false,
            position: BrowserPosition::Right,
            ..crate::settings::BrowserSettings::default()
        },
        ..everything()
    };
    let recording = Arc::new(Recording(Mutex::new(Vec::new())));
    let service = recording.clone();
    let browser = state.browser;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(900.0, 360.0))
        .with_os(OperatingSystem::Nix)
        .with_context_setup(move |ctx| {
            apertrust_ui::install(ctx, Theme::default());
            popup::install(ctx, service.clone());
        })
        .build_ui(move |ui| {
            let thumb = |_| Thumb {
                name: "IMG_0001.ARW",
                edited: false,
                status: None,
                selected: false,
                picture: None,
                no_preview: false,
                rating: None,
            };
            Browser::new(3, None, thumb)
                .labels(browser.labels)
                .position(browser.position)
                .show(ui);
        });
    harness.run();
    let at = harness
        .get_by_role_and_label(egui::accesskit::Role::Toolbar, "Browser bar")
        .rect()
        .center();
    harness.hover_at(at);
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.run();
    let bar = recording.0.lock().unwrap().last().cloned();
    let bar = bar.expect("the browser bar's options menu");

    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let menu = context(
        &harness.ctx,
        Place::Browser,
        &Target::App,
        registry(),
        &keymap,
        &state,
        Rect::NOTHING,
    );
    assert_eq!(menu.name, "Browser");
    let (select, options) = menu.entries.split_at(3);
    assert_eq!(options, bar.entries);
    // Each line's id, words, whether it is enabled and checked, and whether it shows
    // keys, a submenu's after it.
    fn flat(entries: &[popup::Entry]) -> Vec<(String, String, bool, Option<bool>, bool)> {
        let mut lines = Vec::new();
        for entry in entries {
            match entry {
                popup::Entry::Item(item) => lines.push((
                    item.id.clone(),
                    item.text.clone(),
                    item.enabled,
                    item.checked,
                    item.shortcut.is_some(),
                )),
                popup::Entry::Separator => {
                    lines.push(("-".into(), String::new(), false, None, false));
                }
                popup::Entry::Heading(text) => {
                    lines.push(("#".into(), text.clone(), false, None, false));
                }
                popup::Entry::Submenu(submenu) => {
                    let (id, text) = (submenu.id.clone(), submenu.text.clone());
                    lines.push((id, text, true, None, false));
                    lines.extend(flat(&submenu.entries));
                }
            }
        }
        lines
    }
    let line = |id: &str, text: &str, checked| {
        let enabled = id != "-";
        (id.to_owned(), text.to_owned(), enabled, checked, false)
    };
    // Select's two, enabled as Select's items are, then Show Labels and Position ▸, as
    // they stand, with no keys shown.
    assert_eq!(
        flat(select),
        [
            line("select-all", "Select all", None),
            line("select-none", "Select none", None),
            ("-".into(), String::new(), false, None, false),
        ]
    );
    assert_eq!(
        flat(options),
        [
            line("show-labels", "Show labels", Some(false)),
            line("browser-position", "Position", None),
            line("browser-position-left", "Left", Some(false)),
            line("browser-position-right", "Right", Some(true)),
            line("browser-position-bottom", "Bottom", Some(false)),
        ]
    );
}
