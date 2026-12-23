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

use apertrust_tools::Place as Open;
use apertrust_ui::components::RatingNotes;
use apertrust_ui::{Locale, Translator, popup, translator};
use eframe::egui::{self, Key, Modifiers, Rect, os::OperatingSystem};

use super::*;
use crate::actions::{self, ACTIONS, Bound, Focus, Keymap, Shortcut, State, Trigger};
use crate::help::Feedback;
use crate::menus::chosen;
use crate::menus::context::{Place, Target, context};
use crate::menus::panel::{add_tool, tools_panel};
use crate::testing::actions::{bound, registry, without};
use crate::testing::menus::{PLATFORMS, everything, guide_lines, items, placed, placed_in};

/// The actions the registry declares that no menu holds, on purpose (`docs/gui.md`, The
/// menu bar, Rules): the Edit view's, since the layouts' items join only once there are
/// two layouts; F6's, which move the focus as Tab does; and H's peek, held, while a
/// menu item is a press; the menu button's menu's own, which opens the menu it would be
/// in; and Restart, Settings' Restart now's for now (decision 82); and the zoom's
/// scales but Fit and 100%, the viewer bar's zoom menu's alone, and its Shift forms and
/// the pan actions, keys alone (`docs/gui.md`, View); and a job's row's menu's, which act
/// on its job alone (decision 91); and the cursors', the well's and their keys' alone
/// (decision 104); and the toolbar menu's Hide, which acts on its item alone (decision
/// 92).
const LEFT_OUT: [ActionId; 74] = [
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
    // The Scopes' ⋯ item, which its ⋯ holds alone (decision 93).
    ActionId::SCOPES_CLIPPING_MARKS,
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
    // The Tools panel's ⋮ holds them, and the tab bar's menu will (decision 96).
    ActionId::FIND_TOOL,
    ActionId::SHOW_HIDDEN_TOOLS,
    ActionId::EXPAND_ALL_TOOLS,
    ActionId::COLLAPSE_ALL_TOOLS,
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
    // Help in a tool's ⋯ and in a place's menu, each on its own tool or place; Help ›
    // Apertrust Guide opens the Guide (decision 97).
    ActionId::SECTION_HELP,
    ActionId::HELP,
    // Learn's panel hangs from its Toolbar button; Help › Apertrust Guide opens the
    // Guide's start page in the menus (decision 97).
    ActionId::LEARN,
    // The Toolbar's Auto adjust, which the Photo menu's Auto Adjust ▸ will list beside the
    // tools' own (decision 143).
    ActionId::AUTO_ADJUST,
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
    // Each clipping overlay alone, highlights and shadows as the Scopes' corner toggles set
    // them: the Toolbar button's list's items, placeable for a key; View holds Clipping
    // Warnings, all three.
    ActionId::CLIPPING_HIGHLIGHTS,
    ActionId::CLIPPING_SHADOWS,
    ActionId::CLIPPING_GAMUT,
    // The cursors, chosen from the well and their keys (decision 104), Pan held.
    ActionId::CURSOR_SELECT,
    ActionId::PAN,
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
            // A hidden action is in no menu (`Action::hidden`).
            let left_out = LEFT_OUT.contains(&action.id) || action.hidden() || off_mac;
            assert!(placed != left_out, "{os:?}: {}", action.id.0);
        }
    }
    for id in LEFT_OUT {
        assert!(registry().action(id).is_some(), "{} undeclared", id.0);
    }
}

/// View › Tools Panel Tab holds the workspace's tabs, then Hidden (decision 96): the tabs
/// are the app's list, one item for each, so a workspace of fewer tabs than the twelve it
/// may show has none past its last.
#[test]
fn tools_panel_tab_lists_the_tabs_the_app_hands_in_then_hidden() {
    let entries: Vec<&Entry> = PANEL_TAB.groups.iter().flat_map(|g| g.iter()).collect();
    assert!(matches!(
        entries[..],
        [
            Entry::PanelTabs,
            Entry::Action(ActionId::PANEL_TAB_HIDDEN, _)
        ]
    ));
    let tr = Translator::new(Locale::EnGb);
    let tabs: Vec<String> = ["Photos", "Adjust", "Raw", "History"]
        .map(str::to_owned)
        .to_vec();
    for os in PLATFORMS {
        let keymap = Keymap::defaults(registry(), os);
        let mut state = everything();
        state.panel_tab = 1;
        state.hidden_tab = Some(false);
        let lists = Lists {
            tabs: &tabs,
            ..Lists::default()
        };
        let shown = listed(
            &PANEL_TAB,
            os,
            bound(&keymap),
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
                Listed::Separator => panic!("a line in Tools Panel Tab on {os:?}"),
            })
            .collect();
        // The tabs by name, the one shown checked, then Hidden: no item past the fourth.
        assert_eq!(
            items,
            [
                ("panel-tab-1", "Photos", true, Some(false)),
                ("panel-tab-2", "Adjust", true, Some(true)),
                ("panel-tab-3", "Raw", true, Some(false)),
                ("panel-tab-4", "History", true, Some(false)),
                ("panel-tab-hidden", "Hidden Tab", true, Some(false)),
            ],
            "{os:?}"
        );
        // Each tab keeps the key of its place, whatever its name.
        let keys: Vec<Option<Shortcut>> = shown
            .iter()
            .map(|listed| match listed {
                Listed::Item { shown, .. } => shown.key,
                Listed::Separator => None,
            })
            .collect();
        let defaults: Vec<Option<Shortcut>> = ActionId::PANEL_TABS[..4]
            .iter()
            .map(|id| keymap.keys(*id).first().copied())
            .collect();
        assert_eq!(keys[..4], defaults[..], "{os:?}");
        assert!(keys[0].is_some() && keys[3].is_some(), "{os:?}");
        // The items follow the list handed in: another workspace's tabs, fewer.
        let two = &tabs[..2];
        let lists = Lists {
            tabs: two,
            ..Lists::default()
        };
        let again = listed(
            &PANEL_TAB,
            os,
            bound(&keymap),
            &state,
            lists,
            &tr,
            Focus::None,
        );
        assert_eq!(again.len(), 3, "{os:?}");
        assert_ne!(again, shown, "{os:?}");
        // With none handed in, Hidden alone.
        let none = listed(
            &PANEL_TAB,
            os,
            bound(&keymap),
            &state,
            Lists::default(),
            &tr,
            Focus::None,
        );
        assert_eq!(none.len(), 1, "{os:?}");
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
    assert_eq!(menu_of(mac, ActionId::CHECK_FOR_UPDATES), Some("app-name"));
    assert_eq!(menu_of(mac, ActionId::SETTINGS), Some("app-name"));
    assert_eq!(menu_of(mac, ActionId::QUIT), Some("app-name"));
    assert_eq!(menu_of(mac, ActionId::CLOSE_WINDOW), Some("menu-file"));
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        assert_eq!(menu_of(os, ActionId::ABOUT), Some("menu-help"));
        assert_eq!(menu_of(os, ActionId::CHECK_FOR_UPDATES), Some("menu-help"));
        assert_eq!(menu_of(os, ActionId::SETTINGS), Some("menu-edit"));
        assert_eq!(menu_of(os, ActionId::QUIT), Some("menu-file"));
    }
}

/// Help › Apertrust Guide, Welcome…, Get Sample Photos…, Show Log, then Report a Bug… and Suggest an
/// Idea…, on every platform, first, Check for Updates… and About after them on Windows and
/// Linux, in the app menu on the Mac; Show Log enabled
/// whether or not a log is kept: the window says why it is empty.
#[test]
fn the_guide_welcome_the_sample_photos_show_log_and_the_forms_open_help_on_every_platform() {
    for os in PLATFORMS {
        let help = menus(os)
            .find(|menu| menu.title == "menu-help")
            .expect("a Help menu");
        let mut ids = Vec::new();
        placed_in(help, os, &mut ids);
        let first = [
            ActionId::GUIDE,
            ActionId::WELCOME,
            ActionId::SAMPLE_PHOTOS,
            ActionId::SHOW_LOG,
            ActionId::REPORT_BUG,
            ActionId::SUGGEST_IDEA,
        ];
        assert_eq!(ids.get(..6), Some(&first[..]), "{os:?}");
        let last: &[ActionId] = if os == OperatingSystem::Mac {
            &[]
        } else {
            &[ActionId::CHECK_FOR_UPDATES, ActionId::ABOUT]
        };
        assert_eq!(ids.get(6..), Some(last), "{os:?}");
        let keymap = Keymap::defaults(registry(), os);
        let item = shown(
            ActionId::SHOW_LOG,
            bound(&keymap),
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
    for (id, form, name) in [
        (ActionId::REPORT_BUG, Feedback::Bug, "Report a Bug…"),
        (ActionId::SUGGEST_IDEA, Feedback::Idea, "Suggest an Idea…"),
    ] {
        let action = registry().action(id).expect("declared");
        assert_eq!(
            action.emits,
            actions::Emit::Intent(actions::Intent::Feedback(form))
        );
        assert!(action.keys.is_empty(), "no default key");
        assert_eq!(words.text(action.message), name);
    }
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
        let item = shown(ActionId::SHOW_LOG, bound(&keymap), &state, Focus::None);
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
        let item = shown(ActionId::SHOW_JOBS, bound(&keymap), &state, Focus::None);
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
        // Close starts File's last group, Close Window after it on the Mac, Quit on
        // Windows and Linux.
        let last: Vec<_> = groups(file, os)
            .pop()
            .expect("groups")
            .into_iter()
            .map(|entry| match entry {
                Entry::Action(id, _) => *id,
                _ => panic!("an action"),
            })
            .collect();
        let after = if os == OperatingSystem::Mac {
            ActionId::CLOSE_WINDOW
        } else {
            ActionId::QUIT
        };
        assert_eq!(last, [ActionId::CLOSE, after], "{os:?}");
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
        tabs: &[],
    };
    listed(
        &OPEN_RECENT,
        os,
        bound(&keymap),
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
                item(ActionId::CLEAR_RECENT, "Clear Menu", None, true),
            ],
            "{os:?}"
        );
        state.recents = [None; crate::recents::MOST];
        assert_eq!(
            open_recent(os, &state, &[]),
            [item(ActionId::CLEAR_RECENT, "Clear Menu", None, false)],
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
        tabs: &[],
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
            Bound {
                registry: &registry,
                keymap: &keymap,
            },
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
                Listed::Separator => ("-", "-", false, None),
            })
            .collect();
        assert_eq!(
            items,
            [
                ("workspace-complete", "Complete", true, Some(false)),
                ("workspace-essentials", "Essentials", true, Some(false)),
                ("workspace-travel", "Travel", true, Some(true)),
                // A line, then Customise Workspace…, last.
                ("-", "-", false, None),
                ("customise-workspace", "Customise Workspace…", true, None),
            ],
            "{os:?}"
        );
        // Under a modal dialog, none can be chosen.
        state.modal = true;
        let shown = listed(
            &WORKSPACE,
            os,
            Bound {
                registry: &registry,
                keymap: &keymap,
            },
            &state,
            lists,
            &tr,
            Focus::None,
        );
        let items: Vec<(&str, bool)> = shown
            .iter()
            .map(|listed| match listed {
                Listed::Item { id, shown, .. } => (id.0, shown.enabled),
                Listed::Separator => ("-", false),
            })
            .collect();
        assert_eq!(
            items,
            [
                ("workspace-complete", false),
                ("workspace-essentials", false),
                ("workspace-travel", false),
                ("-", false),
                ("customise-workspace", false),
            ],
            "{os:?}"
        );
        state.modal = false;
    }
    let ctx = egui::Context::default();
    ctx.set_os(OperatingSystem::Nix);
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(&registry, OperatingSystem::Nix);
    let menu = request(
        &ctx,
        Bound {
            registry: &registry,
            keymap: &keymap,
        },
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
    // drawn disabled with nothing to list, saying why, Expand All Tools and Collapse All
    // Tools, then Position ▸.
    let ctx = egui::Context::default();
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let add = Some(add_tool(&ctx, 0, &[]));
    let options = tools_panel(
        &ctx,
        bound(&keymap),
        &state,
        None,
        &builtin_workspaces(),
        add,
    );
    let Some(popup::Entry::Item(add)) = options.iter().rev().nth(3) else {
        panic!("no Add Tool: {options:?}");
    };
    assert_eq!(add.text, "Add Tool");
    assert!(!add.enabled);
    assert_eq!(
        add.tip.as_deref(),
        Some("Every tool is in this tab already")
    );
    let all: Vec<&str> = options[options.len() - 3..options.len() - 1]
        .iter()
        .map(|entry| match entry {
            popup::Entry::Item(item) => item.id.as_str(),
            other => panic!("not an item: {other:?}"),
        })
        .collect();
    assert_eq!(all, ["expand-all-tools", "collapse-all-tools"]);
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
        tabs: &[],
    };
    let menu = request(&ctx, bound(&keymap), &state, lists, &steps, Rect::NOTHING);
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
            popup::Item::new("clear-recent", "Clear Menu").into(),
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
    let key = |id, focus| shown(id, bound(&keymap), &state, focus).key;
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
        shown(ActionId::UNDO, bound(&keymap), &in_dialog, Focus::Text).key,
        None
    );
    assert_eq!(
        shown(ActionId::REDO, bound(&keymap), &in_dialog, Focus::None).key,
        None
    );
    assert_eq!(
        shown(ActionId::QUIT, bound(&keymap), &in_dialog, Focus::None).key,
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
                    shown(id, bound(&keymap), &state, focus).key,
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
    let enabled = |id, state: &State| shown(id, bound(&keymap), state, Focus::None).enabled;
    assert!(enabled(ActionId::RESET, &state));
    assert!(enabled(ActionId::SETTINGS, &state));
    // Declared, not built: drawn disabled.
    assert!(!enabled(ActionId::COPY_APPLY_PARTS, &state));
    // Copy Edit and Apply Edit, while the edit can be copied and the copy applied
    // (`styles::can_copy`, `styles::can_apply`).
    assert!(enabled(ActionId::COPY_EDIT, &state) && enabled(ActionId::APPLY_EDIT, &state));
    let nothing = without(state, &[ActionId::COPY_EDIT, ActionId::APPLY_EDIT]);
    assert!(!enabled(ActionId::COPY_EDIT, &nothing));
    assert!(!enabled(ActionId::APPLY_EDIT, &nothing));
    // Save Edit as Style… and History's Create a Style…, while the edit makes one
    // (`styles::can_create`), resting under a modal dialog.
    for id in [ActionId::SAVE_STYLE, ActionId::CREATE_STYLE] {
        let action = registry().action(id).expect("declared");
        assert!(action.enabled(&state), "{}", id.0);
        let no_style = without(state, &[id]);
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
    state.can.set(ActionId::NEXT_PHOTO, false);
    assert!(!enabled(ActionId::NEXT_PHOTO, &state));
    state.can.set(ActionId::RESET, false);
    assert!(!enabled(ActionId::RESET, &state));
    // Undo and Redo, from the photo's history.
    assert!(enabled(ActionId::UNDO, &state) && enabled(ActionId::REDO, &state));
    state.can.set(ActionId::UNDO, false);
    assert!(!enabled(ActionId::UNDO, &state) && enabled(ActionId::REDO, &state));
    // Discard History…, from the photo's history, resting under a modal dialog.
    assert!(enabled(ActionId::DISCARD_HISTORY, &state));
    state.modal = true;
    assert!(!enabled(ActionId::DISCARD_HISTORY, &state));
    state.modal = false;
    state.can.set(ActionId::DISCARD_HISTORY, false);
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
    assert_eq!(named(Locale::EnGb, 1), "Apply Edit");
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
    state.can.set(ActionId::UNDO, false);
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
        bound(&Keymap::defaults(registry(), OperatingSystem::Nix)),
        state,
        Lists {
            recents: &[],
            workspaces: &builtin_workspaces(),
            tabs: &twelve_tabs(),
        },
        steps,
        Rect::NOTHING,
    )
}

/// The tabs of a workspace of the most tabs, "Tab 1" to "Tab 12", for the tests that
/// need every place of View › Tools Panel Tab filled.
fn twelve_tabs() -> Vec<String> {
    (1..=ActionId::PANEL_TABS.len())
        .map(|n| format!("Tab {n}"))
        .collect()
}

/// View › Workspace's built-in items as the app hands them in, in British English.
fn builtin_workspaces() -> Vec<WorkspaceItem> {
    let en = Translator::new(Locale::EnGb);
    crate::workspaces::builtin_ids()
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

#[test]
fn the_menu_on_linux_holds_the_menus_with_items_as_the_registry_has_them() {
    let mut state = everything();
    state.can.set(ActionId::RESET, false);
    state.checked.set(ActionId::FULL_SCREEN, true);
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
        // A tab's item reads its name, as the app hands it in.
        let named = match ActionId::PANEL_TABS.iter().position(|tab| *tab == id) {
            Some(place) => twelve_tabs()[place].clone(),
            None => words(action, &Steps::default(), &state, &en),
        };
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
        let shown = shown(id, bound(&mac), &state, Focus::None);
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
                popup::Entry::Heading(text) | popup::Entry::Group(text) => {
                    panic!("a heading in Select: {text}")
                }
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
                at("Select All", Some("Ctrl+A"), built),
                at("Select None", Some("Ctrl+Shift+A"), built),
                at("Invert Selection", Some("Ctrl+Shift+I"), built),
                at("Select Unedited", None, built),
                at("—", None, false),
                at("Previous Selection", Some("Ctrl+Shift+D"), built),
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
        "3 Stars · Print candidates"
    );
    assert_eq!(
        said(ActionId::LABEL[4], &noted),
        "Purple Label · Sent to client"
    );
    assert_eq!(said(ActionId::RATING[2], &noted), "2 Stars");
    assert_eq!(said(ActionId::RATING[0], &noted), "No Stars");
    let none = Steps::default();
    assert_eq!(said(ActionId::RATING[3], &none), "3 Stars");
    assert_eq!(said(ActionId::LABEL[4], &none), "Purple Label");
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
        bound(&keymap),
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
        Some("3 Stars · Print candidates")
    );
    assert_eq!(
        item(ActionId::LABEL[4]),
        Some("Purple Label · Sent to client")
    );
    assert_eq!(item(ActionId::LABEL[0]), Some("Red Label"));
}

/// Decision 92: View › Guides ▸, right after the zoom and Clipping Warnings, holds Guides,
/// checked while on with its key G, a line, darktable's ten types, the one in use checked,
/// a line, then Flip ▸ with darktable's four, drawn disabled with why while the type takes
/// none.
#[test]
fn view_guides_holds_guides_darktable_s_types_and_flip() {
    use apertrust_ui::guides::{Guide, GuideFlip};
    let tr = Translator::new(Locale::EnGb);
    for os in PLATFORMS {
        let view = menus(os).find(|m| m.title == "menu-view").expect("View");
        let groups = groups(view, os);
        assert!(matches!(
            groups[1][..],
            [Entry::Action(ActionId::CLIPPING, _), Entry::Submenu(menu)]
                if menu.title == "menu-guides"
        ));
        let keymap = Keymap::defaults(registry(), os);
        let mut state = everything();
        state.checked.set(ActionId::GUIDES, false);
        state.guide = Guide::GoldenSpiral;
        state.guide_flip = GuideFlip::Vertically;
        let lists = Lists::default();
        let steps = Steps::default();
        let guides = drawn(&GUIDES, os, bound(&keymap), &state, lists, &steps, &tr);
        assert_eq!(guides.text, "Guides");
        let lines = guide_lines(&guides.entries);
        let words: Vec<&str> = lines.iter().map(|line| line.0.as_str()).collect();
        assert_eq!(
            words,
            [
                "Guides",
                "—",
                "Grid",
                "Rules of Thirds",
                "Metering",
                "Perspective",
                "Diagonal Method",
                "Harmonious Triangles",
                "Golden Sections",
                "Golden Spiral",
                "Golden Spiral Sections",
                "Golden Mean (All Guides)",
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
        assert_eq!(checked, ["Golden Spiral"]);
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
        let guides = drawn(&GUIDES, os, bound(&keymap), &state, lists, &steps, &tr);
        let popup::Entry::Submenu(flip) = &guides.entries[13] else {
            panic!("no Flip ▸");
        };
        let why = "Only harmonious triangles and the golden guides flip";
        assert_eq!(guide_lines(&flip.entries), expected(false, Some(why)));
    }
}

/// Decision 92: View › Panels, in View on every platform, holds Browser, checked while the
/// Browser is shown (decision 37), then the toolbar menu's Toolbar Labels, checked from the
/// state, and Customise Toolbar…, so each is reached without a right-click (decision 91);
/// no Reset Toolbar, the customise mode's alone, and no Show Menu Button, since nothing
/// hides the menu button.
#[test]
fn view_panels_holds_the_browser_and_the_toolbar_menu_s_items() {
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
        let mut state = everything();
        state.checked.set(ActionId::TOOLBAR_LABELS, false);
        let steps = Steps::default();
        let panels = drawn(
            &PANELS,
            os,
            bound(&keymap),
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
            ("browser".into(), true, Some(true), None),
            ("tools-panel".into(), true, Some(true), None),
            ("toolbar-labels".into(), true, Some(false), None),
            ("customise-toolbar".into(), true, None, None),
        ];
        assert_eq!(lines, expected, "{os:?}");
    }
}
