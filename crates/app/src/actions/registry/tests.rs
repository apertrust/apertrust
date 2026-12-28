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

use apertrust_ui::{Locale, Translator};
use eframe::egui::os::OperatingSystem;

use super::*;
use crate::actions::{Keymap, Selectable};
use crate::testing::actions::{PLATFORMS, everything, registry};

#[test]
fn every_action_s_name_exists_in_every_language() {
    for locale in [Locale::EnGb, Locale::EnUs, Locale::Uk, Locale::Pl] {
        let tr = Translator::new(locale);
        for action in ACTIONS {
            assert!(
                tr.has(action.message),
                "{} lacks {} for {}",
                locale.id(),
                action.message,
                action.id.0
            );
        }
        assert!(tr.has("key-space"));
    }
}

/// The rating's actions (decision 110) are checked from the active photo's rating, as
/// the menus show them: its stars, the reject while set, each label while on; Clear
/// Labels never. With no photo that takes a rating, or a modal dialog up, they rest.
#[test]
fn the_rating_s_actions_are_checked_from_the_active_photo_and_rest_without_one() {
    let mut state = everything();
    state.rating = Some(apertrust_engine::session::Rating {
        stars: 3,
        rejected: true,
        labels: 0b1_0001,
    });
    let checked =
        |id: ActionId, state: &State| registry().action(id).expect("registered").checked(state);
    let stars: Vec<_> = ActionId::RATING
        .iter()
        .map(|id| checked(*id, &state))
        .collect();
    let (on, off) = (Some(true), Some(false));
    assert_eq!(stars, [off, off, off, on, off, off]);
    assert_eq!(checked(ActionId::REJECT, &state), on);
    let labels: Vec<_> = ActionId::LABEL
        .iter()
        .map(|id| checked(*id, &state))
        .collect();
    assert_eq!(labels, [on, off, off, off, on]);
    assert_eq!(checked(ActionId::LABEL_CLEAR, &state), None);
    let every = || {
        ActionId::RATING
            .iter()
            .chain(&ActionId::LABEL)
            .chain(&[ActionId::REJECT])
    };
    for id in every() {
        assert!(
            registry().action(*id).expect("registered").enabled(&state),
            "{id:?}"
        );
    }
    for rests in [
        State {
            rating: None,
            ..state
        },
        State {
            modal: true,
            ..state
        },
    ] {
        for id in every() {
            assert!(
                !registry().action(*id).expect("registered").enabled(&rests),
                "{id:?}"
            );
        }
    }
}

/// Each workspace has its action, `workspace-<id>` (decision 96): the built-in ones
/// always, Complete then darktable, named by their messages; a person's own added once,
/// however often it is added, as the app adds each as it starts. None has a default key;
/// each chooses its workspace, checked while it is the one shown, on the main window
/// with no modal dialog over it.
#[test]
fn each_workspace_has_its_action_made_once() {
    let workspace_actions = |registry: &Registry| -> Vec<&'static str> {
        let made = registry.all().map(|a| (a.id.0, &a.emits));
        let made = made.filter(|(_, emits)| matches!(emits, Emit::Intent(Intent::Workspace(_))));
        made.map(|(id, _)| id).collect()
    };
    let mut registry = Registry::new();
    let made = workspace_actions(&registry);
    assert_eq!(made[..2], ["workspace-complete", "workspace-essentials"]);
    let own = registry.add_workspace("street");
    assert_eq!(own, registry.add_workspace("street"));
    assert_eq!(own.0, "workspace-street");
    let mut state = everything();
    for (id, message) in [
        ("complete", "workspace-complete"),
        ("essentials", "workspace-essentials"),
        ("street", "menu-workspace"),
    ] {
        let action = registry.action(workspace(id)).expect("registered");
        assert_eq!(action.message, message);
        assert!(action.keys.is_empty(), "{id}");
        assert_eq!(action.emits, Emit::Intent(Intent::Workspace(id)));
        assert_eq!(registry.named(action.id.0).map(|a| a.id), Some(action.id));
        state.workspace = action.id;
        assert_eq!(action.checked(&state), Some(true));
        state.workspace = workspace("elsewhere");
        assert_eq!(action.checked(&state), Some(false));
        assert!(action.enabled(&state));
        state.modal = true;
        assert!(!action.enabled(&state));
        state.modal = false;
        // `--conf` sets the workspace for the run: none can be chosen.
        state.workspace_given = true;
        assert!(!action.enabled(&state));
        state.workspace_given = false;
    }
    let ids = workspace_actions(&registry);
    assert_eq!(
        ids.iter().filter(|id| **id == "workspace-street").count(),
        1
    );
}

#[test]
fn ids_are_unique() {
    let ids: HashSet<ActionId> = ACTIONS.iter().map(|a| a.id).collect();
    assert_eq!(ids.len(), ACTIONS.len());
}

#[test]
fn actions_not_built_yet_never_run() {
    let state = everything();
    for action in ACTIONS.iter().filter(|a| matches!(a.emits, Emit::Later)) {
        assert!(!action.can_run(&state), "{}", action.id.0);
    }
    assert!(
        registry()
            .action(ActionId::RESET)
            .is_some_and(|a| a.can_run(&state))
    );
}

/// Reset rests on a photo open for viewing only, whose edit takes no change, even
/// where the edit holds something.
#[test]
fn reset_rests_on_a_photo_open_for_viewing_only() {
    let reset = registry().action(ActionId::RESET).unwrap();
    assert!(reset.enabled(&everything()));
    let viewing = State {
        view_only: true,
        ..everything()
    };
    assert!(!reset.enabled(&viewing));
}

#[test]
fn undo_and_redo_run_with_a_step_to_take_or_a_text_field_and_on_the_main_window() {
    let undo = registry().action(ActionId::UNDO).expect("declared");
    let redo = registry().action(ActionId::REDO).expect("declared");
    let mut state = everything();
    assert_eq!(undo.emits, Emit::Command(Command::Undo));
    assert_eq!(redo.emits, Emit::Command(Command::Redo));
    assert!(undo.enabled(&state) && redo.enabled(&state));
    // Each from its own side of the history.
    state.can.set(ActionId::UNDO, false);
    assert!(!undo.enabled(&state) && redo.enabled(&state));
    state.can.set(ActionId::REDO, false);
    assert!(!redo.enabled(&state));
    // A focused text field's own, whatever the history holds.
    state.text = true;
    assert!(undo.enabled(&state) && redo.enabled(&state));
    // Rest under a modal dialog, and while a dialog's own window has the focus, where
    // the Mac's items hold no key for them (`menus::bar::shown`).
    for rest in [
        State {
            modal: true,
            ..everything()
        },
        State {
            dialog_window: true,
            ..everything()
        },
    ] {
        assert!(!undo.enabled(&rest) && !redo.enabled(&rest));
    }
}

/// The Select menu's items send the session's selection commands, each disabled where
/// it would change nothing; Select All also runs for a focused text field, as Undo does.
#[test]
fn select_s_items_send_their_commands_and_rest_where_they_change_nothing() {
    let all = everything().select;
    // Each item, its command, and the state in which it alone would change nothing.
    let items = [
        (
            ActionId::SELECT_ALL,
            SelectionCommand::All,
            Selectable { all: false, ..all },
        ),
        (
            ActionId::SELECT_NONE,
            SelectionCommand::Clear,
            Selectable { none: false, ..all },
        ),
        (
            ActionId::INVERT_SELECTION,
            SelectionCommand::Invert,
            Selectable {
                invert: false,
                ..all
            },
        ),
        (
            ActionId::SELECT_UNEDITED,
            SelectionCommand::Unedited,
            Selectable {
                unedited: false,
                ..all
            },
        ),
        (
            ActionId::PREVIOUS_SELECTION,
            SelectionCommand::Previous,
            Selectable {
                previous: false,
                ..all
            },
        ),
    ];
    for (id, command, rests) in items {
        let item = registry().action(id).expect("declared");
        assert_eq!(item.emits, Emit::Command(Command::Selection(command)));
        let mut state = everything();
        assert!(item.enabled(&state), "{}", id.0);
        state.select = rests;
        assert!(!item.enabled(&state), "{}", id.0);
        state.text = true;
        assert_eq!(item.enabled(&state), id == ActionId::SELECT_ALL, "{}", id.0);
        let modal = State {
            modal: true,
            ..everything()
        };
        assert!(!item.enabled(&modal), "{}", id.0);
    }
    // Darktable's keys, but Invert Selection's Ctrl+I, which is Import's: Ctrl+Shift+I.
    let keymap = Keymap::defaults(registry(), OperatingSystem::Nix);
    let keys = |id| keymap.keys(id).to_vec();
    let ctrl = |modifiers, key| Shortcut { modifiers, key };
    assert_eq!(
        keys(ActionId::SELECT_ALL),
        [ctrl(Modifiers::COMMAND, Key::A)]
    );
    let shift = Modifiers::COMMAND.plus(Modifiers::SHIFT);
    assert_eq!(keys(ActionId::SELECT_NONE), [ctrl(shift, Key::A)]);
    assert_eq!(keys(ActionId::INVERT_SELECTION), [ctrl(shift, Key::I)]);
    assert!(keys(ActionId::SELECT_UNEDITED).is_empty());
    // Previous Selection on Ctrl+Shift+D, darktable's duplicate virgin's key (decision 90).
    assert_eq!(keys(ActionId::PREVIOUS_SELECTION), [ctrl(shift, Key::D)]);
}

/// Next Photo and Previous Photo move the active photo, each disabled with no photo to
/// go to, under a modal dialog, and while a dialog's own window has the focus.
#[test]
fn next_and_previous_photo_run_with_a_photo_to_go_to() {
    let next = registry().action(ActionId::NEXT_PHOTO).expect("declared");
    let previous = registry()
        .action(ActionId::PREVIOUS_PHOTO)
        .expect("declared");
    assert_eq!(next.emits, Emit::Intent(Intent::Step { next: true }));
    assert_eq!(previous.emits, Emit::Intent(Intent::Step { next: false }));
    let mut state = everything();
    assert!(next.enabled(&state) && previous.enabled(&state));
    state.can.set(ActionId::NEXT_PHOTO, false);
    assert!(!next.enabled(&state) && previous.enabled(&state));
    state.can.set(ActionId::PREVIOUS_PHOTO, false);
    assert!(!previous.enabled(&state));
    for rest in [
        State {
            modal: true,
            ..everything()
        },
        State {
            dialog_window: true,
            ..everything()
        },
    ] {
        assert!(!next.enabled(&rest) && !previous.enabled(&rest));
    }
}

#[test]
fn a_view_s_action_rests_while_a_dialog_is_open() {
    let mut state = everything();
    state.view = View::Edit;
    let peek = registry().action(ActionId::PEEK).expect("declared");
    let settings = registry().action(ActionId::SETTINGS).expect("declared");
    assert!(peek.enabled(&state) && settings.enabled(&state));
    state.dialog = true;
    assert!(peek.can_run(&state) && !peek.enabled(&state));
    assert!(settings.enabled(&state));
}

#[test]
fn every_action_that_opens_a_dialog_rests_while_a_modal_one_is_open() {
    let mut state = everything();
    let opening = [
        ActionId::ABOUT,
        ActionId::SETTINGS,
        ActionId::OPEN,
        ActionId::OPEN_FOLDER,
        ActionId::EXPORT,
        // Its overwrite question is an alert, which one dialog at a time keeps out.
        ActionId::EXPORT_AGAIN,
    ];
    let enabled = |id, state: &State| registry().action(id).expect("declared").enabled(state);
    assert!(opening.iter().all(|id| enabled(*id, &state)));
    // A sheet, as the dialog host reports it.
    (state.dialog, state.modal) = (true, true);
    for id in opening {
        assert!(!enabled(id, &state), "{id:?} rests under a modal dialog");
    }
    // Close Window too, as AppKit's does under a sheet; Quit still runs: it closes the
    // dialog first.
    assert!(!enabled(ActionId::CLOSE_WINDOW, &state));
    assert!(enabled(ActionId::QUIT, &state));
    // The open dialog and About are modal too, and the view's keys go on under the
    // open dialog, which takes them itself.
    (state.dialog, state.modal) = (false, true);
    for id in opening {
        assert!(!enabled(id, &state), "{id:?} rests under the open dialog");
    }
    // Settings' own window, with the focus beside a modal over the main window: Close
    // Window closes it, as AppKit's acts on the key window.
    (state.dialog, state.dialog_window) = (true, true);
    assert!(enabled(ActionId::CLOSE_WINDOW, &state));
    assert!(!enabled(ActionId::SETTINGS, &state));
}

#[test]
fn while_a_dialog_s_own_window_has_the_focus_the_main_window_s_items_rest() {
    let mut state = everything();
    state.view = View::Edit;
    let enabled = |id, state: &State| registry().action(id).expect("declared").enabled(state);
    let main_window = [
        ActionId::PANEL_TABS[0],
        ActionId::PANEL_TABS[4],
        ActionId::FULL_SCREEN,
        ActionId::RESET,
    ];
    let app_wide = [
        ActionId::ABOUT,
        ActionId::SETTINGS,
        ActionId::OPEN,
        ActionId::OPEN_FOLDER,
        ActionId::SCALE_UP,
        ActionId::SCALE_DOWN,
        ActionId::SCALE_RESET,
        ActionId::CLOSE_WINDOW,
        ActionId::QUIT,
    ];
    for id in main_window.iter().chain(&app_wide) {
        assert!(enabled(*id, &state), "{id:?}");
    }
    // Settings' window on the Mac, focused, as the app reports it: the view's keys
    // rest with it.
    (state.dialog, state.dialog_window) = (true, true);
    for id in main_window {
        assert!(!enabled(id, &state), "{id:?} acts on the main window");
    }
    assert!(!enabled(ActionId::PEEK, &state));
    // The interface's size scales every window; the rest are the app's.
    for id in app_wide {
        assert!(enabled(id, &state), "{id:?} acts on the app");
    }
}

#[test]
fn close_window_takes_cmd_w_on_the_mac_alone() {
    let mac = Keymap::defaults(registry(), OperatingSystem::Mac);
    assert_eq!(
        mac.keys(ActionId::CLOSE_WINDOW),
        [Shortcut {
            modifiers: Modifiers::COMMAND,
            key: Key::W,
        }]
    );
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        assert!(
            Keymap::defaults(registry(), os)
                .keys(ActionId::CLOSE_WINDOW)
                .is_empty()
        );
    }
    let close = registry().action(ActionId::CLOSE_WINDOW).expect("declared");
    assert_eq!(close.emits, Emit::Intent(Intent::CloseWindow));
}

/// File › Close: Ctrl+W on Windows and Linux, no key of its own on the Mac, where Cmd+W
/// is Close Window's; enabled with anything open, on the main window with no modal
/// dialog over it.
#[test]
fn close_takes_ctrl_w_off_the_mac_and_needs_something_open() {
    let ctrl_w = Shortcut {
        modifiers: Modifiers::COMMAND,
        key: Key::W,
    };
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        assert_eq!(
            Keymap::defaults(registry(), os).keys(ActionId::CLOSE),
            [ctrl_w]
        );
    }
    assert!(
        Keymap::defaults(registry(), OperatingSystem::Mac)
            .keys(ActionId::CLOSE)
            .is_empty()
    );
    let close = registry().action(ActionId::CLOSE).expect("declared");
    assert_eq!(close.emits, Emit::Intent(Intent::Close));
    let mut state = everything();
    assert!(close.enabled(&state));
    state.can.set(ActionId::CLOSE, false);
    assert!(!close.enabled(&state), "nothing open");
    state.can.set(ActionId::CLOSE, true);
    state.modal = true;
    assert!(!close.enabled(&state), "under a modal dialog");
    (state.modal, state.dialog, state.dialog_window) = (false, true, true);
    assert!(!close.enabled(&state), "Settings' window has the focus");
}

/// Open Recent's items: one per entry listed, each enabled only where its entry can be
/// opened, a missing one not; Clear Menu with any entry, missing or not.
#[test]
fn open_recent_s_items_follow_the_recents() {
    let enabled = |id, state: &State| registry().action(id).expect("declared").enabled(state);
    let mut state = everything();
    state.recents = [None; crate::recents::MOST];
    assert!(!enabled(ActionId::CLEAR_RECENT, &state), "nothing to clear");
    assert!(ActionId::OPEN_RECENT.iter().all(|id| !enabled(*id, &state)));
    state.recents[0] = Some(true);
    state.recents[1] = Some(false);
    assert!(enabled(ActionId::OPEN_RECENT[0], &state));
    assert!(!enabled(ActionId::OPEN_RECENT[1], &state), "missing");
    assert!(!enabled(ActionId::OPEN_RECENT[2], &state), "not listed");
    assert!(enabled(ActionId::CLEAR_RECENT, &state));
    state.modal = true;
    assert!(
        !enabled(ActionId::CLEAR_RECENT, &state),
        "under a modal dialog"
    );
    state.modal = false;
    for (i, id) in ActionId::OPEN_RECENT.iter().enumerate() {
        let recent = registry().action(*id).expect("declared");
        assert_eq!(recent.emits, Emit::Intent(Intent::OpenRecent(i)));
        assert!(recent.keys.is_empty());
        assert_eq!(recent.message, format!("action-open-recent-{}", i + 1));
    }
    // Opening one opens a folder: not under a modal dialog, as Open Folder….
    state.modal = true;
    assert!(!enabled(ActionId::OPEN_RECENT[0], &state));
}

#[test]
fn open_takes_the_command_key_with_o_and_runs_with_no_photo_open() {
    let en = Translator::new(Locale::EnGb);
    for (os, keys) in [
        (OperatingSystem::Windows, "Ctrl+O"),
        (OperatingSystem::Nix, "Ctrl+O"),
        (OperatingSystem::Mac, "Cmd+O"),
    ] {
        let keymap = Keymap::defaults(registry(), os);
        assert_eq!(keymap.tip(ActionId::OPEN, os, &en).as_deref(), Some(keys));
        assert_eq!(keymap.keys(ActionId::OPEN).len(), 1, "{os:?}");
    }
    let open = registry().action(ActionId::OPEN).expect("declared");
    assert_eq!(en.text(open.message), "Open…");
    assert_eq!(open.emits, Emit::Intent(Intent::Open));
    let mut state = everything();
    (state.photo, state.photos) = (false, 0);
    state.can.set(ActionId::RESET, false);
    assert!(open.enabled(&state));
    // Over the Settings dialog too.
    state.dialog = true;
    assert!(open.enabled(&state));
}

/// Export… reveals the tool with a photo open, view-only included, so the tool can say
/// why, or with a selection to export and none open.
#[test]
fn export_reveals_the_tool_with_a_photo_open_or_a_selection_to_export() {
    let export = registry().action(ActionId::EXPORT).expect("declared");
    let mut state = everything();
    (state.photo, state.exportable) = (true, false);
    assert!(export.enabled(&state));
    (state.photo, state.exportable) = (false, true);
    assert!(export.enabled(&state));
    state.exportable = false;
    assert!(!export.enabled(&state));
}

#[test]
fn export_again_is_ctrl_shift_e_and_needs_a_photo_to_export() {
    let en = Translator::new(Locale::EnGb);
    for os in PLATFORMS {
        let keys = Keymap::defaults(registry(), os)
            .keys(ActionId::EXPORT_AGAIN)
            .to_vec();
        let ctrl_shift_e = Shortcut {
            modifiers: Modifiers::COMMAND | Modifiers::SHIFT,
            key: Key::E,
        };
        assert_eq!(keys, [ctrl_shift_e], "{os:?}");
    }
    let again = registry().action(ActionId::EXPORT_AGAIN).expect("declared");
    assert_eq!(en.text(again.message), "Export Again");
    assert_eq!(again.emits, Emit::Intent(Intent::ExportAgain));
    let mut state = everything();
    assert!(again.enabled(&state));
    state.exportable = false;
    assert!(!again.enabled(&state));
}

#[test]
fn the_zoom_steps_only_where_it_has_somewhere_to_go() {
    let mut state = everything();
    state
        .checked
        .extend([(ActionId::ZOOM_FIT, true), (ActionId::ZOOM_100, false)]);
    state.can.set(ActionId::ZOOM_IN, false);
    state.can.set(ActionId::ZOOM_IN_ALL, false);
    let runs = |id, state: &State| registry().action(id).expect("declared").can_run(state);
    assert!(!runs(ActionId::ZOOM_IN, &state) && !runs(ActionId::ZOOM_IN_ALL, &state));
    assert!(runs(ActionId::ZOOM_OUT, &state) && runs(ActionId::ZOOM_OUT_ALL, &state));
    assert!(runs(ActionId::ZOOM_FIT, &state) && runs(ActionId::ZOOM_SMALL, &state));
    let fit = registry().action(ActionId::ZOOM_FIT).expect("declared");
    assert_eq!(fit.checked(&state), Some(true));
    let mut unfitted = state;
    unfitted.checked.set(ActionId::ZOOM_FIT, false);
    assert_eq!(fit.checked(&unfitted), Some(false));
    // Nothing moves on a photo not yet live, nor with none.
    for blocked in [
        State {
            waiting: true,
            ..state
        },
        State {
            photo: false,
            ..state
        },
    ] {
        for id in [ActionId::ZOOM_OUT, ActionId::ZOOM_FIT, ActionId::ZOOM_SMALL] {
            assert!(!runs(id, &blocked), "{}", id.0);
        }
    }
    // Every scale of the menu runs on a live photo, and Zoom to 100% is checked at it.
    for id in [ActionId::ZOOM_100, ActionId::ZOOM_FILL, ActionId::ZOOM_1600] {
        assert!(runs(id, &state), "{}", id.0);
    }
    let hundred = registry().action(ActionId::ZOOM_100).expect("declared");
    assert_eq!(hundred.checked(&state), Some(false));
    let mut at_100 = state;
    at_100.checked.set(ActionId::ZOOM_100, true);
    assert_eq!(hundred.checked(&at_100), Some(true));
    assert_eq!(hundred.emits, Emit::Intent(Intent::Zoom(ZoomStep::Hundred)));
}

#[test]
fn the_scale_steps_in_tenths_within_its_range() {
    assert_eq!(step_scale(1.0, true), 1.1);
    assert_eq!(step_scale(1.1, false), 1.0);
    assert_eq!(step_scale(1.04, true), 1.1);
    assert_eq!(step_scale(3.0, true), 3.0);
    assert_eq!(step_scale(0.5, false), 0.5);
    let mut state = everything();
    state.scale = 3.0;
    assert!(
        !registry()
            .action(ActionId::SCALE_UP)
            .is_some_and(|a| a.can_run(&state))
    );
    state.scale = 1.0;
    assert!(
        !registry()
            .action(ActionId::SCALE_RESET)
            .is_some_and(|a| a.can_run(&state))
    );
}

/// Decision 98: a tool's default shortcut is its action's key on every platform, read
/// from its text; one another action takes, another tool's or one of the actions made
/// before, is refused, as the cursors' registry refuses a key on two cursors.
#[test]
fn a_tool_s_default_shortcut_is_its_action_s_key_and_no_other_s() {
    use apertrust_tools::testing::Keyed;
    let made = tool_actions_of(&[&Keyed], &[], &PLATFORMS).expect("X is no other action's");
    let boost = (made.iter())
        .find(|action| action.id.0 == "tool-keyed-boost")
        .expect("Keyed's button");
    let keys: Vec<(Shortcut, Platforms)> = (boost.keys.iter())
        .map(|binding| (binding.shortcut, binding.on))
        .collect();
    assert_eq!(keys, [(Shortcut::parse("X").expect("X"), Platforms::All)]);
    let refused = Some(KeyError::Taken("X"));
    assert_eq!(
        tool_actions_of(&[&Keyed, &Keyed], &[], &PLATFORMS).err(),
        refused
    );
    assert_eq!(tool_actions_of(&[&Keyed], &made, &PLATFORMS).err(), refused);
}

/// A tool's default key is refused where it is one press with another action's on a
/// platform, not only where the two read the same: a Mac's Control+E beside an action's
/// Cmd+E is one press off the Mac, two keys on it. Each platform is checked on its own, the
/// built-in tools' on all of them, and a key an action has on the Mac alone never clashes
/// off it.
#[test]
fn a_tool_s_default_key_is_refused_where_it_is_one_press_on_a_platform() {
    use apertrust_tools::testing::KeyedControl;
    let beside = |on: Platforms| Action {
        id: ActionId("beside"),
        message: "beside",
        keys: Cow::Owned(vec![command(Key::E).only(on)]),
        scope: Scope::App,
        trigger: Trigger::Press,
        available: always,
        emits: Emit::Later,
    };
    let refused = Some(KeyError::Taken("Meta+E"));
    for (os, expected) in [
        (OperatingSystem::Mac, None),
        (OperatingSystem::Windows, refused.clone()),
        (OperatingSystem::Nix, refused.clone()),
    ] {
        let taken = [beside(Platforms::All)];
        let made = tool_actions_of(&[&KeyedControl], &taken, &[os]);
        assert_eq!(made.err(), expected, "{os:?}");
    }
    // Over every platform, one clash is enough.
    let taken = [beside(Platforms::All)];
    assert_eq!(
        tool_actions_of(&[&KeyedControl], &taken, &PLATFORMS).err(),
        refused
    );
    // An action's key on the Mac alone never clashes off it, and on it the keys differ.
    let taken = [beside(Platforms::Mac)];
    assert!(tool_actions_of(&[&KeyedControl], &taken, &PLATFORMS).is_ok());
    // A tool's key beside another tool's is checked the same way.
    let twice = tool_actions_of(
        &[&KeyedControl, &KeyedControl],
        &[],
        &[OperatingSystem::Nix],
    );
    assert_eq!(twice.err(), refused);
}

/// Decisions 91 and 107: every built tool's own actions are registry actions, one for
/// each action at a row's end and each item of a menu in its button's place, the menu
/// button none, `tool-<tool>-<action>`, with the tool's default keys, Crop's flip's X,
/// found by id beside the static ones; a button's runs as pressing it does, one
/// not ported never.
#[test]
fn every_tool_s_own_actions_are_registry_actions_found_by_id() {
    let ids: Vec<&str> = tool_actions().iter().map(|a| a.id.0).collect();
    assert_eq!(
        ids,
        [
            "tool-dynamic_range-agx_match_exposure",
            "tool-dynamic_range-agx_copy_from_before",
            "tool-white_balance-fix",
            "tool-lens_correction-automatic_scale",
            "tool-rotate_and_perspective-auto",
            "tool-orientation-rotate_90_anticlockwise",
            "tool-orientation-rotate_90_clockwise",
            "tool-orientation-flip_horizontally",
            "tool-orientation-flip_vertically",
            // A compute, run through the session: listed, never run here.
            "tool-tone_equalizer-fit_zones",
            "tool-tone_equalizer-fit_zone_shift",
            "tool-tone_equalizer-fit_zone_spread",
            "tool-crop-flip",
        ]
    );
    let every: Vec<&str> = registry().all().map(|a| a.id.0).collect();
    let unique: HashSet<&str> = every.iter().copied().collect();
    assert_eq!(unique.len(), every.len());
    assert!(every.len() >= ACTIONS.len() + tool_actions().len());
    let rotate = registry()
        .named("tool-orientation-rotate_90_clockwise")
        .expect("Rotate 90° clockwise");
    assert_eq!(registry().action(rotate.id).map(|a| a.id), Some(rotate.id));
    assert_eq!(
        rotate.message,
        "tool-orientation-action-rotate_90_clockwise-full"
    );
    assert!(rotate.keys.is_empty());
    assert_eq!(rotate.scope, Scope::View(View::Edit));
    assert_eq!(
        rotate.emits,
        Emit::Intent(Intent::ToolAction {
            tool: "orientation",
            action: "rotate_90_clockwise"
        })
    );
    // Only while the photo takes edits, with no modal dialog.
    assert!(rotate.enabled(&everything()));
    for rest in [
        State {
            editable: false,
            ..everything()
        },
        State {
            modal: true,
            ..everything()
        },
        State {
            dialog_window: true,
            ..everything()
        },
    ] {
        assert!(!rotate.enabled(&rest), "{rest:?}");
    }
    // Match Exposure runs, once ported (decision 107).
    let read = registry()
        .named("tool-dynamic_range-agx_match_exposure")
        .expect("Match Exposure");
    assert_eq!(
        read.emits,
        Emit::Intent(Intent::ToolAction {
            tool: "dynamic_range",
            action: "agx_match_exposure"
        })
    );
    assert!(read.enabled(&everything()));
    // Only while its tool's rule allows it, as the mirror reports it.
    let at = tool_actions()
        .iter()
        .position(|a| a.id == rotate.id)
        .unwrap();
    let ruled_out = State {
        tool_actions: !(1 << at),
        ..everything()
    };
    assert!(!rotate.enabled(&ruled_out));
    assert!(
        tool_actions().len() <= 64,
        "one bit each in State::tool_actions"
    );
}

#[test]
fn every_tool_action_has_its_words_in_every_language() {
    for locale in Locale::ALL {
        let tr = Translator::new(locale);
        for action in tool_actions() {
            assert!(tr.has(action.message), "{locale:?}: {}", action.message);
        }
    }
}

/// Decision 115: every tool that is not always on, switched or on by default, has
/// `tool-<tool>-enable`, generated from its definition, a registry action found by id
/// with no default keys, in the view's scope, turning it on or off as its rocker does;
/// an always-on tool has none.
/// It runs only while the photo takes edits, with no modal dialog.
#[test]
fn every_tool_not_always_on_has_an_action_turning_it_on_or_off_and_no_other_does() {
    for tool in apertrust_tools::TOOLS {
        let definition = tool.definition();
        let id = definition.tool.id;
        let found = registry().named(&format!("tool-{id}-enable"));
        assert_eq!(found.is_some(), !definition.always_on, "{id}");
        let Some(found) = found else {
            continue;
        };
        assert!(enable_actions().iter().any(|a| a.id == found.id), "{id}");
        assert_eq!(found.message, found.id.0);
        assert!(found.keys.is_empty(), "{id}");
        assert_eq!(found.scope, Scope::View(View::Edit));
        assert_eq!(found.trigger, Trigger::Press);
        assert_eq!(found.emits, Emit::Intent(Intent::Enable(id)));
    }
    assert_eq!(
        enable_actions().len(),
        (apertrust_tools::TOOLS.iter())
            .filter(|tool| !tool.definition().always_on)
            .count()
    );
    for always_on in [
        "raw_black_white_point",
        "demosaic",
        "input_colour_profile",
        "output_colour_profile",
    ] {
        assert!(
            registry()
                .named(&format!("tool-{always_on}-enable"))
                .is_none()
        );
    }
    assert!(registry().named("tool-exposure-enable").is_some());
    let vignetting = registry()
        .named("tool-vignetting-enable")
        .expect("Turn Vignetting on or off");
    assert!(vignetting.enabled(&everything()));
    for rest in [
        State {
            editable: false,
            ..everything()
        },
        State {
            modal: true,
            ..everything()
        },
        State {
            dialog_window: true,
            ..everything()
        },
    ] {
        assert!(!vignetting.enabled(&rest), "{rest:?}");
    }
}

/// Each `tool-<tool>-enable` is named in every language, after the tool's title as the
/// language spells it.
#[test]
fn every_enable_action_has_its_words_in_every_language() {
    for locale in Locale::ALL {
        let tr = Translator::new(locale);
        for action in enable_actions() {
            assert!(tr.has(action.message), "{locale:?}: {}", action.message);
        }
    }
    for (locale, tool, said) in [
        (Locale::EnGb, "vignetting", "Turn Vignetting on or off"),
        (
            Locale::EnGb,
            "colour_balance",
            "Turn Colour Balance on or off",
        ),
        (
            Locale::EnUs,
            "colour_balance",
            "Turn Color Balance on or off",
        ),
        (
            Locale::Uk,
            "vignetting",
            "Увімкнути або вимкнути: Віньєтування",
        ),
        (Locale::Pl, "vignetting", "Włącz lub wyłącz: Winietowanie"),
    ] {
        let action = registry().named(&format!("tool-{tool}-enable")).unwrap();
        assert_eq!(Translator::new(locale).text(action.message), said);
    }
}

/// Decision 143: a tool with an auto adjust has `tool-<tool>-auto_adjust`, generated from
/// its definition, with no default keys, in the view's scope, running its auto adjust as
/// its wand does while the photo takes edits; a tool with none has no such action, and
/// the built-in tools with one are Dynamic Range, White Balance, Exposure and Colour
/// calibration, in the order `TOOLS` lists them.
#[test]
fn a_tool_with_an_auto_adjust_has_an_action_running_it() {
    use apertrust_tools::testing::{Leveling, Lifting, Sample};
    let made = auto_adjust_actions_of(&[&Sample, &Lifting, &Leveling]);
    let ids: Vec<&str> = made.iter().map(|action| action.id.0).collect();
    assert_eq!(
        ids,
        ["tool-lifting-auto_adjust", "tool-leveling-auto_adjust"]
    );
    let lifting = &made[0];
    assert_eq!(lifting.message, lifting.id.0);
    assert!(lifting.keys.is_empty());
    assert_eq!(lifting.scope, Scope::View(View::Edit));
    assert_eq!(lifting.trigger, Trigger::Press);
    assert_eq!(lifting.emits, Emit::Intent(Intent::AutoAdjust("lifting")));
    assert!(lifting.enabled(&everything()));
    let viewing = State {
        editable: false,
        ..everything()
    };
    assert!(!lifting.enabled(&viewing));
    let built_in = auto_adjust_actions_of(apertrust_tools::TOOLS);
    let ids: Vec<&str> = built_in.iter().map(|action| action.id.0).collect();
    assert_eq!(
        ids,
        [
            "tool-dynamic_range-auto_adjust",
            "tool-white_balance-auto_adjust",
            "tool-exposure-auto_adjust",
            "tool-colour_calibration-auto_adjust"
        ]
    );
}

/// A tool with a tab that shows as sliders or as a graph has `tool-<tool>-show_as_sliders`,
/// checked while that tab shows its sliders, which its ⋯ item runs, in every
/// language; no other tool has one.
#[test]
fn a_tool_with_two_views_has_an_action_showing_its_tab_as_sliders() {
    let tools: Vec<&str> = show_as_tools().collect();
    assert_eq!(
        tools,
        ["tone_equalizer", "colour_balance", "colour_equalizer"]
    );
    let action = registry()
        .named("tool-tone_equalizer-show_as_sliders")
        .expect("Show as Sliders");
    assert!(show_as_actions().iter().any(|a| a.id == action.id));
    assert_eq!(action.message, "show-as-sliders");
    assert!(action.keys.is_empty());
    assert_eq!(action.scope, Scope::View(View::Edit));
    assert_eq!(action.emits, Emit::Intent(Intent::ShowAs("tone_equalizer")));
    // Checked from the tool's bit, whatever else is set.
    let sliders = State {
        shown_as_sliders: 1,
        ..everything()
    };
    let graph = State {
        shown_as_sliders: 0,
        ..everything()
    };
    assert_eq!(action.checked(&sliders), Some(true));
    assert_eq!(action.checked(&graph), Some(false));
    assert!(action.enabled(&everything()));
    for locale in Locale::ALL {
        assert!(Translator::new(locale).has(action.message), "{locale:?}");
    }
    assert!(
        registry()
            .named("tool-colour_balance-show_as_sliders")
            .is_some()
    );
    assert!(registry().named("tool-exposure-show_as_sliders").is_none());
}

#[test]
fn f10_opens_the_menu() {
    let f10 = Shortcut {
        modifiers: Modifiers::NONE,
        key: Key::F10,
    };
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        assert_eq!(
            Keymap::defaults(registry(), os).keys(ActionId::MENU),
            [f10],
            "{os:?}"
        );
    }
    assert!(
        Keymap::defaults(registry(), OperatingSystem::Mac)
            .keys(ActionId::MENU)
            .is_empty()
    );
    // Not over a dialog.
    let menu = registry().action(ActionId::MENU).expect("declared");
    let mut state = everything();
    assert!(menu.enabled(&state));
    state.dialog = true;
    assert!(!menu.enabled(&state));
}

/// Decision 98: the registry holds every action, in its order, each found by its id and
/// by its text: [`ACTIONS`], each tool's own, those turning each tool on or off, the
/// tools' wands', the tools' cursors', with their keys, and the built-in workspaces'; a
/// workspace added after them is held once, however often it is added.
#[test]
fn the_registry_holds_every_action_in_its_order_found_by_its_id() {
    let shown = |a: &Action| {
        let Action {
            id,
            message,
            keys,
            scope,
            trigger,
            emits,
            ..
        } = a;
        format!("{id:?} {message} {keys:?} {scope:?} {trigger:?} {emits:?}")
    };
    let made = (tool_actions().into_iter())
        .chain(enable_actions())
        .chain(auto_adjust_actions_of(apertrust_tools::TOOLS))
        .chain(show_as_actions())
        .chain(temperature_scale_actions())
        .chain(cursor_actions())
        .chain(crate::workspaces::builtin_ids().map(made_for));
    let expected: Vec<String> = (ACTIONS.iter().map(shown))
        .chain(made.map(|action| shown(&action)))
        .collect();
    let mut registry = Registry::new();
    let held: Vec<String> = registry.all().map(shown).collect();
    assert_eq!(held, expected);
    for action in registry.all() {
        assert_eq!(registry.action(action.id).map(|a| a.id), Some(action.id));
        assert_eq!(registry.named(action.id.0).map(|a| a.id), Some(action.id));
    }
    assert!(
        registry
            .named("tool-white_balance-cursor-spot")
            .is_some_and(|a| !a.keys.is_empty())
    );
    let street = registry.add_workspace("street");
    assert_eq!(registry.add_workspace("street"), street);
    assert_eq!(registry.all().count(), expected.len() + 1);
    let added = registry.named("workspace-street").expect("added");
    assert_eq!(added.message, "menu-workspace");
    assert_eq!(added.emits, Emit::Intent(Intent::Workspace("street")));
}
