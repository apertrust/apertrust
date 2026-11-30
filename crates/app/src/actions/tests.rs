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

use apertrust_ui::Locale;

use super::*;

const PLATFORMS: [OperatingSystem; 3] = [
    OperatingSystem::Mac,
    OperatingSystem::Windows,
    OperatingSystem::Nix,
];

/// A state in which everything built can run.
pub(crate) fn everything() -> State {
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
        select: Selectable {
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
        tabs: first_tabs(7),
        hidden_tab: Some(false),
        show_hidden: false,
        scale: 1.5,
        zoom_in: true,
        zoom_out: true,
        fitted: true,
        at_100: false,
        zoomed: true,
        dialog: false,
        modal: false,
        dialog_window: false,
        full_screen: false,
        toolbar_labels: true,
        toolbar_kept: false,
        customising: false,
        toolbar_place: None,
        panel_tab: 0,
        workspace: workspace(crate::layout::DEFAULT),
        workspace_given: false,
        show_hidden_given: false,
        panel_position: ToolsPanelPosition::Right,
        panel_position_given: false,
        section: None,
        step: None,
        job: None,
        browser: crate::settings::BrowserSettings::default(),
        shown: true,
        background: Some(Background::Dark),
        // A type that takes a flip, so every flip can run.
        guides: true,
        guide: apertrust_ui::guides::Guide::GoldenMean,
        guide_flip: apertrust_ui::guides::GuideFlip::None,
        escape_kept: false,
    }
}

/// Every pair of default keys of different actions, in `scopes`, that one press can be.
fn conflicts(os: OperatingSystem, scopes: [Scope; 2]) -> HashSet<(ActionId, ActionId)> {
    let keymap = Keymap::defaults(os);
    let keys: Vec<(ActionId, Scope, Shortcut)> = ACTIONS
        .iter()
        .flat_map(|a| keymap.keys(a.id).iter().map(|k| (a.id, a.scope, *k)))
        .filter(|(_, scope, _)| scopes.contains(scope))
        .collect();
    let mut found = HashSet::new();
    for (i, (a, scope_a, key_a)) in keys.iter().enumerate() {
        for (b, scope_b, key_b) in &keys[i + 1..] {
            let one_scope = scopes[0] == scopes[1] || scope_a != scope_b;
            if a != b && one_scope && conflict(*key_a, *key_b, os) {
                found.insert((*a, *b));
            }
        }
    }
    found
}

/// The default keys that are one press on some keyboard, each settled by the matching
/// rules (`docs/gui.md`, The default keyboard map): on Czech and Slovak keyboards the 1
/// key types +, and the number row's digit wins, so Ctrl+1 chooses the first tab there,
/// and Ctrl+= zooms in; on a US keyboard Ctrl++ is Ctrl+Shift+=, and the key naming
/// Shift exactly wins, zooming every photo; on German keyboards Shift+0 types =, and the
/// digit wins, fitting every photo.
const ACCEPTED: [(ActionId, ActionId); 3] = [
    (ActionId::PANEL_TABS[0], ActionId::ZOOM_IN),
    (ActionId::ZOOM_IN, ActionId::ZOOM_IN_ALL),
    (ActionId::ZOOM_IN_ALL, ActionId::ZOOM_FIT_ALL),
];

/// The accepted overlaps between actions of `scopes`, either way round.
fn accepted(scopes: [Scope; 2]) -> HashSet<(ActionId, ActionId)> {
    let scope = |id| action(id).expect("declared").scope;
    ACCEPTED
        .into_iter()
        .filter(|&(a, b)| {
            let theirs = [scope(a), scope(b)];
            theirs == scopes || theirs == [scopes[1], scopes[0]]
        })
        .collect()
}

#[test]
fn no_two_default_keys_in_one_scope_are_one_press() {
    for os in PLATFORMS {
        for scope in [Scope::App, Scope::View(View::Edit)] {
            let found = conflicts(os, [scope, scope]);
            assert_eq!(found, accepted([scope, scope]), "{os:?} in {scope:?}");
        }
    }
}

#[test]
fn no_view_key_hides_an_app_key_by_default() {
    // The narrowest scope wins, so a view key that is one press with an app key hides
    // it; but Ctrl+1 on a Czech keyboard, where the digit wins.
    let scopes = [Scope::App, Scope::View(View::Edit)];
    for os in PLATFORMS {
        let found = conflicts(os, scopes);
        assert_eq!(found, accepted(scopes), "{os:?}");
    }
}

#[test]
fn conflicts_follow_the_matching_rules() {
    let key = |modifiers, key| Shortcut { modifiers, key };
    let (windows, mac) = (OperatingSystem::Windows, OperatingSystem::Mac);
    let command = Modifiers::COMMAND;
    let command_shift = Modifiers::COMMAND.plus(Modifiers::SHIFT);
    // Off a Mac, Ctrl and Command are one key.
    let ctrl_e = key(Modifiers::CTRL, Key::E);
    assert!(conflict(ctrl_e, key(command, Key::E), windows));
    assert!(!conflict(ctrl_e, key(command, Key::E), mac));
    // An extra Shift is allowed on +.
    assert!(conflict(
        key(command, Key::Plus),
        key(command_shift, Key::Plus),
        windows
    ));
    // + with Shift is the = key with Shift, where + needs Shift, but = alone is not +.
    assert!(conflict(
        key(command, Key::Plus),
        key(command_shift, Key::Equals),
        windows
    ));
    assert!(conflict(
        key(command_shift, Key::Equals),
        key(command, Key::Plus),
        mac
    ));
    assert!(!conflict(
        key(command, Key::Plus),
        key(command, Key::Equals),
        windows
    ));
    assert!(!conflict(
        key(command, Key::Equals),
        key(command_shift, Key::Equals),
        windows
    ));
    // German types = on Shift+0, but not on 0 alone.
    assert!(conflict(
        key(command_shift, Key::Equals),
        key(command_shift, Key::Num0),
        windows
    ));
    assert!(!conflict(
        key(command, Key::Equals),
        key(command, Key::Num0),
        windows
    ));
    assert!(!conflict(
        key(command, Key::E),
        key(command_shift, Key::E),
        windows
    ));
    // AZERTY's ' is on the 4 key; Dvorak's is on Q, which is not read.
    assert!(conflict(
        key(command, Key::Quote),
        key(command, Key::Num4),
        windows
    ));
    assert!(!conflict(
        key(command, Key::Quote),
        key(command, Key::Q),
        windows
    ));
    assert!(!conflict(
        key(command, Key::Comma),
        key(command, Key::Num1),
        windows
    ));
    // Control+Cmd+F, Control+F and Cmd+F are three presses on a Mac.
    let control_command = Modifiers::CTRL.plus(Modifiers::MAC_CMD);
    assert!(!conflict(
        key(control_command, Key::F),
        key(command, Key::F),
        mac
    ));
    assert!(!conflict(
        key(Modifiers::CTRL, Key::F),
        key(command, Key::F),
        mac
    ));
    assert!(!conflict(
        key(Modifiers::CTRL, Key::F),
        key(control_command, Key::F),
        mac
    ));
}

#[test]
fn the_keys_kept_for_later_features_are_free() {
    let kept = [
        Key::Backslash,
        Key::J,
        Key::O,
        Key::W,
        Key::B,
        Key::M,
        Key::S,
        Key::C,
    ];
    for os in PLATFORMS {
        let keymap = Keymap::defaults(os);
        for action in &ACTIONS {
            for key in keymap.keys(action.id) {
                let plain = key.modifiers == Modifiers::NONE || key.modifiers == Modifiers::SHIFT;
                assert!(
                    !(plain && kept.contains(&key.key)),
                    "{} takes {:?}, kept for later",
                    action.id.0,
                    key.key
                );
            }
        }
    }
}

#[test]
fn every_action_s_name_exists_in_every_language() {
    for locale in [Locale::EnGb, Locale::EnUs, Locale::Uk, Locale::Pl] {
        let tr = Translator::new(locale);
        for action in &ACTIONS {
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
    let checked = |id: ActionId, state: &State| action(id).expect("registered").checked(state);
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
        assert!(action(*id).expect("registered").enabled(&state), "{id:?}");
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
            assert!(!action(*id).expect("registered").enabled(&rests), "{id:?}");
        }
    }
}

/// Each workspace has its action, `workspace-<id>` (decision 96): the built-in ones
/// always, Default then darktable, named by their messages; a person's own made once,
/// the first time it is asked for, as the app asks as it starts. None has a default key;
/// each chooses its workspace, checked while it is the one shown, on the main window
/// with no modal dialog over it.
#[test]
fn each_workspace_has_its_action_made_once() {
    let made: Vec<&str> = workspace_actions().iter().map(|a| a.id.0).collect();
    assert_eq!(made[..2], ["workspace-default", "workspace-essentials"]);
    let own = workspace("street");
    assert_eq!(own, workspace("street"));
    assert_eq!(own.0, "workspace-street");
    let mut state = everything();
    for (id, message) in [
        ("default", "workspace-default"),
        ("essentials", "workspace-essentials"),
        ("street", "menu-workspace"),
    ] {
        let action = action(workspace(id)).expect("registered");
        assert_eq!(action.message, message);
        assert!(action.keys.is_empty(), "{id}");
        assert_eq!(action.emits, Emit::Intent(Intent::Workspace(id)));
        assert_eq!(named(action.id.0).map(|a| a.id), Some(action.id));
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
    let ids: Vec<&str> = workspace_actions().iter().map(|a| a.id.0).collect();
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
    assert!(action(ActionId::RESET).is_some_and(|a| a.can_run(&state)));
}

/// Reset rests on a photo open for viewing only, whose edit takes no change, even
/// where the edit holds something.
#[test]
fn reset_rests_on_a_photo_open_for_viewing_only() {
    let reset = action(ActionId::RESET).unwrap();
    assert!(reset.enabled(&everything()));
    let viewing = State {
        view_only: true,
        ..everything()
    };
    assert!(!reset.enabled(&viewing));
}

#[test]
fn undo_and_redo_run_with_a_step_to_take_or_a_text_field_and_on_the_main_window() {
    let undo = action(ActionId::UNDO).expect("declared");
    let redo = action(ActionId::REDO).expect("declared");
    let mut state = everything();
    assert_eq!(undo.emits, Emit::Command(Command::Undo));
    assert_eq!(redo.emits, Emit::Command(Command::Redo));
    assert!(undo.enabled(&state) && redo.enabled(&state));
    // Each from its own side of the history.
    state.undo = false;
    assert!(!undo.enabled(&state) && redo.enabled(&state));
    state.redo = false;
    assert!(!redo.enabled(&state));
    // A focused text field's own, whatever the history holds.
    state.text = true;
    assert!(undo.enabled(&state) && redo.enabled(&state));
    // Rest under a modal dialog, and while a dialog's own window has the focus, where
    // the Mac's items hold no key for them (`menus::shown`).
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
        let item = action(id).expect("declared");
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
    let keymap = Keymap::defaults(OperatingSystem::Nix);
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
    let next = action(ActionId::NEXT_PHOTO).expect("declared");
    let previous = action(ActionId::PREVIOUS_PHOTO).expect("declared");
    assert_eq!(next.emits, Emit::Intent(Intent::Step { next: true }));
    assert_eq!(previous.emits, Emit::Intent(Intent::Step { next: false }));
    let mut state = everything();
    assert!(next.enabled(&state) && previous.enabled(&state));
    state.next = false;
    assert!(!next.enabled(&state) && previous.enabled(&state));
    state.previous = false;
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

/// Copy Edit and Apply Edit keep Ctrl+Shift+C and Ctrl+Shift+V, Cmd on the Mac, each
/// running its intent while it can run (`styles::can_copy`, `styles::can_apply`) and
/// resting otherwise, under a modal dialog and in a dialog's own window too.
#[test]
fn copy_and_apply_edit_keep_their_keys() {
    let en = Translator::new(Locale::EnGb);
    for (id, key, intent, keys) in [
        (ActionId::COPY_EDIT, Key::C, Intent::CopyEdit, "C"),
        (ActionId::APPLY_EDIT, Key::V, Intent::ApplyEdit, "V"),
    ] {
        let edit = action(id).expect("declared");
        assert_eq!(edit.emits, Emit::Intent(intent), "{}", id.0);
        for os in PLATFORMS {
            let mac = os == OperatingSystem::Mac;
            let keymap = Keymap::defaults(os);
            let tip = if mac {
                format!("Shift+Cmd+{keys}")
            } else {
                format!("Ctrl+Shift+{keys}")
            };
            assert_eq!(keymap.tip(id, os, &en), Some(tip), "{os:?}");
            let shift = Modifiers::COMMAND.plus(Modifiers::SHIFT);
            let press = |state: &State| {
                let mut events = vec![key_event(key, held(shift, mac))];
                take_presses(&mut events, &keymap, state, Focus::None, mac)
            };
            assert_eq!(press(&everything()), [id], "{os:?}");
            for rest in [
                State {
                    copy: false,
                    apply: false,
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
                assert!(press(&rest).is_empty(), "{os:?}: {}", id.0);
            }
        }
    }
}

/// Ctrl+A in a focused text field is the field's, selecting its text, never the
/// photos; chosen from a menu there, Select All hands the field egui's own Ctrl+A.
#[test]
fn ctrl_a_in_a_text_field_selects_its_text_not_the_photos() {
    for os in PLATFORMS {
        let mac = os == OperatingSystem::Mac;
        let keymap = Keymap::defaults(os);
        let state = everything();
        let ctrl_a = || vec![key_event(Key::A, held(Modifiers::COMMAND, mac))];
        let mut events = ctrl_a();
        let pressed = take_presses(&mut events, &keymap, &state, Focus::Text, mac);
        assert!(pressed.is_empty(), "{os:?}: {pressed:?}");
        assert_eq!(events, ctrl_a(), "{os:?}: left to the field");
        let mut events = ctrl_a();
        let pressed = take_presses(&mut events, &keymap, &state, Focus::None, mac);
        assert_eq!(pressed, [ActionId::SELECT_ALL], "{os:?}");
        let [press, _] = field_keys(ActionId::SELECT_ALL, os).expect("Select All's");
        assert_eq!(press, ctrl_a()[0], "{os:?}");
    }
}

/// A plain Escape after a focused field stays the field's, choosing no cursor; an
/// Escape with a modifier the user bound still runs its action.
#[test]
fn a_kept_escape_holds_back_only_the_plain_key() {
    for os in PLATFORMS {
        let mac = os == OperatingSystem::Mac;
        let (keymap, warnings) = Keymap::load(os, &overrides(&[("show-log", &["Ctrl+Esc"])]));
        assert!(warnings.is_empty(), "{os:?}: {warnings:?}");
        let state = State {
            escape_kept: true,
            ..everything()
        };
        let plain = || vec![key_event(Key::Escape, Modifiers::NONE)];
        let mut events = plain();
        let pressed = take_presses(&mut events, &keymap, &state, Focus::None, mac);
        assert!(pressed.is_empty(), "{os:?}: {pressed:?}");
        assert_eq!(events, plain(), "{os:?}: left to the field");
        let mut events = vec![key_event(Key::Escape, held(Modifiers::COMMAND, mac))];
        let pressed = take_presses(&mut events, &keymap, &state, Focus::None, mac);
        assert_eq!(pressed, [ActionId::SHOW_LOG], "{os:?}");
    }
}

#[test]
fn a_text_field_is_handed_egui_s_own_undo_and_redo_keys() {
    let press = |id, os| field_keys(id, os).map(|[press, _]| press);
    let key = |modifiers| egui::Event::Key {
        key: Key::Z,
        physical_key: Some(Key::Z),
        pressed: true,
        repeat: false,
        modifiers,
    };
    let mac = Modifiers::MAC_CMD.plus(Modifiers::COMMAND);
    let ctrl = Modifiers::CTRL.plus(Modifiers::COMMAND);
    let shift = Modifiers::SHIFT;
    let os = OperatingSystem::Mac;
    assert_eq!(press(ActionId::UNDO, os), Some(key(mac)));
    assert_eq!(press(ActionId::REDO, os), Some(key(mac.plus(shift))));
    let os = OperatingSystem::Windows;
    assert_eq!(press(ActionId::UNDO, os), Some(key(ctrl)));
    assert_eq!(press(ActionId::REDO, os), Some(key(ctrl.plus(shift))));
    assert_eq!(field_keys(ActionId::RESET, os), None);
    // Whatever keys the user gave them: the field's are egui's.
    let [_, release] = field_keys(ActionId::UNDO, os).expect("Undo's");
    assert!(matches!(release, egui::Event::Key { pressed: false, .. }));
}

#[test]
fn a_view_s_action_rests_while_a_dialog_is_open() {
    let mut state = everything();
    state.view = View::Edit;
    let peek = action(ActionId::PEEK).expect("declared");
    let settings = action(ActionId::SETTINGS).expect("declared");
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
    let enabled = |id, state: &State| action(id).expect("declared").enabled(state);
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
    let enabled = |id, state: &State| action(id).expect("declared").enabled(state);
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
    let mac = Keymap::defaults(OperatingSystem::Mac);
    assert_eq!(
        mac.keys(ActionId::CLOSE_WINDOW),
        [Shortcut {
            modifiers: Modifiers::COMMAND,
            key: Key::W,
        }]
    );
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        assert!(Keymap::defaults(os).keys(ActionId::CLOSE_WINDOW).is_empty());
    }
    let close = action(ActionId::CLOSE_WINDOW).expect("declared");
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
        assert_eq!(Keymap::defaults(os).keys(ActionId::CLOSE), [ctrl_w]);
    }
    assert!(
        Keymap::defaults(OperatingSystem::Mac)
            .keys(ActionId::CLOSE)
            .is_empty()
    );
    let close = action(ActionId::CLOSE).expect("declared");
    assert_eq!(close.emits, Emit::Intent(Intent::Close));
    let mut state = everything();
    assert!(close.enabled(&state));
    state.opened = false;
    assert!(!close.enabled(&state), "nothing open");
    state.opened = true;
    state.modal = true;
    assert!(!close.enabled(&state), "under a modal dialog");
    (state.modal, state.dialog, state.dialog_window) = (false, true, true);
    assert!(!close.enabled(&state), "Settings' window has the focus");
}

/// Open Recent's items: one per entry listed, each enabled only where its entry can be
/// opened, a missing one not; Clear Menu with any entry, missing or not.
#[test]
fn open_recent_s_items_follow_the_recents() {
    let enabled = |id, state: &State| action(id).expect("declared").enabled(state);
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
        let recent = action(*id).expect("declared");
        assert_eq!(recent.emits, Emit::Intent(Intent::OpenRecent(i)));
        assert!(recent.keys.is_empty());
        assert_eq!(recent.message, format!("action-open-recent-{}", i + 1));
    }
    // Opening one opens a folder: not under a modal dialog, as Open Folder….
    state.modal = true;
    assert!(!enabled(ActionId::OPEN_RECENT[0], &state));
}

#[test]
fn shortcuts_are_spelt_the_platform_s_way() {
    let en = Translator::new(Locale::EnGb);
    let spell = |id, os| Keymap::defaults(os).tip(id, os, &en);
    let windows = OperatingSystem::Windows;
    let mac = OperatingSystem::Mac;
    assert_eq!(
        spell(ActionId::SETTINGS, windows).as_deref(),
        Some("Ctrl+,")
    );
    assert_eq!(spell(ActionId::SETTINGS, mac).as_deref(), Some("Cmd+,"));
    // Redo as each platform shows it first.
    assert_eq!(spell(ActionId::REDO, windows).as_deref(), Some("Ctrl+Y"));
    assert_eq!(
        spell(ActionId::REDO, OperatingSystem::Nix).as_deref(),
        Some("Ctrl+Shift+Z")
    );
    assert_eq!(spell(ActionId::REDO, mac).as_deref(), Some("Shift+Cmd+Z"));
    assert_eq!(
        spell(ActionId::FULL_SCREEN, mac).as_deref(),
        Some("Ctrl+Cmd+F")
    );
    assert_eq!(
        spell(ActionId::FULL_SCREEN, windows).as_deref(),
        Some("F11")
    );
    assert_eq!(
        spell(ActionId::ZOOM_OUT, windows).as_deref(),
        Some("Ctrl+−")
    );
    assert_eq!(
        spell(ActionId::PREVIOUS_REGION, windows).as_deref(),
        Some("Shift+F6")
    );
    assert_eq!(
        spell(ActionId::PREVIOUS_PHOTO, mac).as_deref(),
        Some("Delete")
    );
    assert_eq!(spell(ActionId::RESET, windows), None);
    let uk = Translator::new(Locale::Uk);
    assert_eq!(
        Keymap::defaults(windows)
            .tip(ActionId::NEXT_PHOTO, windows, &uk)
            .as_deref(),
        Some("Пробіл")
    );
    // Ctrl+Y redoes only where Ctrl+Y is the custom.
    assert_eq!(Keymap::defaults(windows).keys(ActionId::REDO).len(), 2);
    assert_eq!(
        Keymap::defaults(OperatingSystem::Nix)
            .keys(ActionId::REDO)
            .len(),
        2
    );
    assert_eq!(Keymap::defaults(mac).keys(ActionId::REDO).len(), 1);
}

#[test]
fn open_takes_the_command_key_with_o_and_runs_with_no_photo_open() {
    let en = Translator::new(Locale::EnGb);
    for (os, keys) in [
        (OperatingSystem::Windows, "Ctrl+O"),
        (OperatingSystem::Nix, "Ctrl+O"),
        (OperatingSystem::Mac, "Cmd+O"),
    ] {
        let keymap = Keymap::defaults(os);
        assert_eq!(keymap.tip(ActionId::OPEN, os, &en).as_deref(), Some(keys));
        assert_eq!(keymap.keys(ActionId::OPEN).len(), 1, "{os:?}");
    }
    let open = action(ActionId::OPEN).expect("declared");
    assert_eq!(en.text(open.message), "Open…");
    assert_eq!(open.emits, Emit::Intent(Intent::Open));
    let mut state = everything();
    (state.photo, state.edited, state.photos) = (false, false, 0);
    assert!(open.enabled(&state));
    // Over the Settings dialog too.
    state.dialog = true;
    assert!(open.enabled(&state));
}

/// Export… reveals the tool with a photo open, view-only included, so the tool can say
/// why, or with a selection to export and none open.
#[test]
fn export_reveals_the_tool_with_a_photo_open_or_a_selection_to_export() {
    let export = action(ActionId::EXPORT).expect("declared");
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
        let keys = Keymap::defaults(os).keys(ActionId::EXPORT_AGAIN).to_vec();
        let ctrl_shift_e = Shortcut {
            modifiers: Modifiers::COMMAND | Modifiers::SHIFT,
            key: Key::E,
        };
        assert_eq!(keys, [ctrl_shift_e], "{os:?}");
    }
    let again = action(ActionId::EXPORT_AGAIN).expect("declared");
    assert_eq!(en.text(again.message), "Export Again");
    assert_eq!(again.emits, Emit::Intent(Intent::ExportAgain));
    let mut state = everything();
    assert!(again.enabled(&state));
    state.exportable = false;
    assert!(!again.enabled(&state));
}

#[test]
fn modifiers_match_exactly_but_for_the_shift_a_symbol_needs() {
    let ctrl_e = Shortcut {
        modifiers: Modifiers::COMMAND,
        key: Key::E,
    };
    let windows_ctrl = Modifiers::CTRL.plus(Modifiers::COMMAND);
    let mac_cmd = Modifiers::MAC_CMD.plus(Modifiers::COMMAND);
    assert!(ctrl_e.matches(Key::E, windows_ctrl, false));
    assert!(ctrl_e.matches(Key::E, mac_cmd, true));
    // A Mac's Control is not its Command, and Alt and Shift must match.
    assert!(!ctrl_e.matches(Key::E, Modifiers::CTRL, true));
    assert!(!ctrl_e.matches(Key::E, windows_ctrl.plus(Modifiers::ALT), false));
    assert!(!ctrl_e.matches(Key::E, windows_ctrl.plus(Modifiers::SHIFT), false));
    // Option+L types ¬ on a Mac: not L.
    let l = Shortcut {
        modifiers: Modifiers::NONE,
        key: Key::L,
    };
    assert!(l.matches(Key::L, Modifiers::NONE, true));
    assert!(!l.matches(Key::L, Modifiers::ALT, true));
    // Ctrl++ is Ctrl+Shift+= on a US keyboard.
    let plus = Shortcut {
        modifiers: Modifiers::COMMAND,
        key: Key::Plus,
    };
    assert!(plus.matches(Key::Plus, windows_ctrl.plus(Modifiers::SHIFT), false));
    // Control+Cmd+F on a Mac is not Cmd+F, and Cmd+F is not it.
    let full = Shortcut {
        modifiers: Modifiers::CTRL.plus(Modifiers::MAC_CMD),
        key: Key::F,
    };
    assert!(full.matches(Key::F, mac_cmd.plus(Modifiers::CTRL), true));
    assert!(!full.matches(Key::F, mac_cmd, true));
    let cmd_f = Shortcut {
        modifiers: Modifiers::COMMAND,
        key: Key::F,
    };
    assert!(!cmd_f.matches(Key::F, mac_cmd.plus(Modifiers::CTRL), true));
}

#[test]
fn a_focused_widget_keeps_its_own_keys() {
    assert!(Focus::Control.keeps(Key::ArrowLeft, Modifiers::NONE));
    assert!(Focus::Control.keeps(Key::Space, Modifiers::NONE));
    assert!(!Focus::Control.keeps(Key::H, Modifiers::NONE));
    assert!(!Focus::Control.keeps(Key::Num1, Modifiers::COMMAND));
    assert!(Focus::Text.keeps(Key::H, Modifiers::NONE));
    assert!(Focus::Text.keeps(Key::Z, Modifiers::COMMAND));
    assert!(!Focus::Text.keeps(Key::Comma, Modifiers::COMMAND));
    assert!(!Focus::Text.keeps(Key::F6, Modifiers::NONE));
    assert!(!Focus::Text.keeps(Key::F11, Modifiers::NONE));
    assert!(!Focus::None.keeps(Key::ArrowLeft, Modifiers::NONE));
}

/// A focused control keeps the arrows with Ctrl on Windows and Linux, its tenth of a
/// step, Shift with it too, but no other key with Ctrl and no arrow with the Mac's Cmd
/// or Control.
#[test]
fn a_focused_control_keeps_the_arrows_with_ctrl_for_their_tenth() {
    let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
    for key in [
        Key::ArrowLeft,
        Key::ArrowRight,
        Key::ArrowUp,
        Key::ArrowDown,
    ] {
        assert!(Focus::Control.keeps(key, ctrl));
        assert!(Focus::Control.keeps(key, ctrl | Modifiers::SHIFT));
        assert!(Focus::Control.keeps(key, Modifiers::ALT));
        assert!(!Focus::Control.keeps(key, Modifiers::MAC_CMD | Modifiers::COMMAND));
        assert!(!Focus::Control.keeps(key, Modifiers::CTRL));
        assert!(!Focus::None.keeps(key, ctrl));
    }
    assert!(!Focus::Control.keeps(Key::Home, ctrl));
    assert!(!Focus::Control.keeps(Key::PageUp, ctrl));
}

#[test]
fn a_focused_control_keeps_insert_and_plus_for_the_curve() {
    assert!(Focus::Control.keeps(Key::Insert, Modifiers::NONE));
    assert!(Focus::Control.keeps(Key::Plus, Modifiers::NONE));
    // + needs Shift on a US keyboard.
    assert!(Focus::Control.keeps(Key::Plus, Modifiers::SHIFT));
    // Ctrl++ still zooms the photo.
    assert!(!Focus::Control.keeps(Key::Plus, Modifiers::COMMAND));
    // Czech and Slovak keyboards type + on the 1 key: the curve still gets it, and Ctrl
    // with it is still the first tab.
    let state = everything();
    for os in PLATFORMS {
        let keymap = Keymap::defaults(os);
        let mac = os == OperatingSystem::Mac;
        let czech = |modifiers, typed| Press {
            key: Key::Plus,
            physical: Some(Key::Num1),
            modifiers,
            typed,
        };
        let plain = czech(Modifiers::NONE, Some("+"));
        assert!(press_action(&keymap, &state, Focus::Control, &plain, mac).is_none());
        let tab = press_action(
            &keymap,
            &state,
            Focus::Control,
            &czech(Modifiers::COMMAND, None),
            mac,
        );
        assert_eq!(tab.map(|a| a.id), Some(ActionId::PANEL_TABS[0]), "{os:?}");
    }
}

/// The action a press of `key` with `modifiers` held, on the `physical` key, runs with a
/// photo open, as `os` matches it.
fn pressed(os: OperatingSystem, key: Key, physical: Key, modifiers: Modifiers) -> Option<ActionId> {
    pressed_on(Focus::None, os, key, physical, modifiers)
}

/// As [`pressed`], with `focus` the focused widget's kind.
fn pressed_on(
    focus: Focus,
    os: OperatingSystem,
    key: Key,
    physical: Key,
    modifiers: Modifiers,
) -> Option<ActionId> {
    let keymap = Keymap::defaults(os);
    let mac = os == OperatingSystem::Mac;
    let press = Press {
        key,
        physical: Some(physical),
        modifiers: held(modifiers, mac),
        typed: None,
    };
    press_action(&keymap, &everything(), focus, &press, mac).map(|a| a.id)
}

/// Each arrow with the pan action Alt with it runs, and the one Shift+Alt with it runs.
const PANS: [(Key, ActionId, ActionId); 4] = [
    (Key::ArrowLeft, ActionId::PAN_LEFT, ActionId::PAN_PAGE_LEFT),
    (
        Key::ArrowRight,
        ActionId::PAN_RIGHT,
        ActionId::PAN_PAGE_RIGHT,
    ),
    (Key::ArrowUp, ActionId::PAN_UP, ActionId::PAN_PAGE_UP),
    (Key::ArrowDown, ActionId::PAN_DOWN, ActionId::PAN_PAGE_DOWN),
];

/// Alt with the arrows, Option on the Mac, move a zoomed photo's view, Shift+Alt a whole
/// view, each repeating while held and opening no menu on Windows and Linux; the
/// arrows alone stay Next Photo and Previous Photo.
#[test]
fn alt_arrows_pan_and_plain_arrows_change_the_photo() {
    for os in PLATFORMS {
        for (key, step, page) in PANS {
            assert_eq!(pressed(os, key, key, Modifiers::ALT), Some(step), "{os:?}");
            assert_eq!(pressed(os, key, key, PAN_PAGE), Some(page), "{os:?}");
            let alt = Shortcut {
                modifiers: Modifiers::ALT,
                key,
            };
            assert!(!opens_menu(alt, os), "{os:?}");
            for id in [step, page] {
                assert_eq!(action(id).expect("declared").trigger, Trigger::Repeat);
            }
        }
        let right = pressed(os, Key::ArrowRight, Key::ArrowRight, Modifiers::NONE);
        assert_eq!(right, Some(ActionId::NEXT_PHOTO), "{os:?}");
        let left = pressed(os, Key::ArrowLeft, Key::ArrowLeft, Modifiers::NONE);
        assert_eq!(left, Some(ActionId::PREVIOUS_PHOTO), "{os:?}");
    }
}

/// A focused section header, a control, keeps Alt+↑ and Alt+↓ to move itself (decision
/// 83): they never pan the photo while it has the focus.
#[test]
fn a_focused_header_keeps_alt_up_and_down() {
    for os in PLATFORMS {
        for key in [Key::ArrowUp, Key::ArrowDown] {
            let kept = pressed_on(Focus::Control, os, key, key, Modifiers::ALT);
            assert_eq!(kept, None, "{os:?}");
        }
    }
}

/// A focused text field keeps every Alt with an arrow, Shift's too: they move and select
/// by word there.
#[test]
fn a_text_field_keeps_alt_arrows() {
    for os in PLATFORMS {
        for (key, ..) in PANS {
            for modifiers in [Modifiers::ALT, PAN_PAGE] {
                let kept = pressed_on(Focus::Text, os, key, key, modifiers);
                assert_eq!(kept, None, "{os:?}");
            }
        }
    }
}

#[test]
fn ctrl_equals_minus_and_zero_zoom_the_photo_not_the_interface() {
    let command = Modifiers::COMMAND;
    for os in PLATFORMS {
        let keymap = Keymap::defaults(os);
        for id in [
            ActionId::SCALE_UP,
            ActionId::SCALE_DOWN,
            ActionId::SCALE_RESET,
        ] {
            assert!(keymap.keys(id).is_empty(), "{os:?}: {}", id.0);
        }
        let zooms = [
            (Key::Equals, command, ActionId::ZOOM_IN),
            (Key::Minus, command, ActionId::ZOOM_OUT),
            (Key::Num0, command, ActionId::ZOOM_FIT),
            // The Shift forms, every photo; with one, as the plain ones.
            (
                Key::Minus,
                command.plus(Modifiers::SHIFT),
                ActionId::ZOOM_OUT_ALL,
            ),
            (
                Key::Num0,
                command.plus(Modifiers::SHIFT),
                ActionId::ZOOM_FIT_ALL,
            ),
            (Key::Z, Modifiers::SHIFT, ActionId::ZOOM_100_ALL),
            (Key::Z, Modifiers::NONE, ActionId::ZOOM_100),
        ];
        for (key, modifiers, id) in zooms {
            assert_eq!(
                pressed(os, key, key, modifiers),
                Some(id),
                "{os:?}: {}",
                id.0
            );
        }
    }
    // Each Shift form does what its plain action does.
    for (all, one) in [
        (ActionId::ZOOM_IN_ALL, ActionId::ZOOM_IN),
        (ActionId::ZOOM_OUT_ALL, ActionId::ZOOM_OUT),
        (ActionId::ZOOM_FIT_ALL, ActionId::ZOOM_FIT),
        (ActionId::ZOOM_100_ALL, ActionId::ZOOM_100),
    ] {
        let emits = |id| &action(id).expect("declared").emits;
        assert_eq!(emits(all), emits(one), "{}", all.0);
    }
}

#[test]
fn ctrl_plus_on_a_us_keyboard_runs_zoom_in_all() {
    // Shift and the = key type +: the shortcut naming Shift exactly wins over Ctrl++'s
    // extra Shift.
    let command_shift = Modifiers::COMMAND.plus(Modifiers::SHIFT);
    for os in PLATFORMS {
        let us = pressed(os, Key::Plus, Key::Equals, command_shift);
        assert_eq!(us, Some(ActionId::ZOOM_IN_ALL), "{os:?}");
        // As some platforms report it, the key under the +.
        let equals = pressed(os, Key::Equals, Key::Equals, command_shift);
        assert_eq!(equals, Some(ActionId::ZOOM_IN_ALL), "{os:?}");
        // Ctrl+= is one photo's.
        let one = pressed(os, Key::Equals, Key::Equals, Modifiers::COMMAND);
        assert_eq!(one, Some(ActionId::ZOOM_IN), "{os:?}");
        // German types = with Shift on the 0 key: the digit wins.
        let german = pressed(os, Key::Equals, Key::Num0, command_shift);
        assert_eq!(german, Some(ActionId::ZOOM_FIT_ALL), "{os:?}");
    }
}

#[test]
fn ctrl_plus_where_plus_has_its_own_key_runs_zoom_in() {
    // German, Spanish and Nordic keyboards type + on a key of its own, without Shift.
    for os in PLATFORMS {
        let own = pressed(os, Key::Plus, Key::CloseBracket, Modifiers::COMMAND);
        assert_eq!(own, Some(ActionId::ZOOM_IN), "{os:?}");
        // The numeric keypad's +, with Shift too: a key of its own, never the = key.
        let keypad = pressed(os, Key::Plus, Key::Plus, Modifiers::COMMAND);
        assert_eq!(keypad, Some(ActionId::ZOOM_IN), "{os:?}");
        let shift = Modifiers::COMMAND.plus(Modifiers::SHIFT);
        let keypad = pressed(os, Key::Plus, Key::Plus, shift);
        assert_eq!(keypad, Some(ActionId::ZOOM_IN), "{os:?}");
    }
}

#[test]
fn the_zoom_steps_only_where_it_has_somewhere_to_go() {
    let state = State {
        zoom_in: false,
        zoom_out: true,
        fitted: true,
        at_100: false,
        ..everything()
    };
    let runs = |id, state: &State| action(id).expect("declared").can_run(state);
    assert!(!runs(ActionId::ZOOM_IN, &state) && !runs(ActionId::ZOOM_IN_ALL, &state));
    assert!(runs(ActionId::ZOOM_OUT, &state) && runs(ActionId::ZOOM_OUT_ALL, &state));
    assert!(runs(ActionId::ZOOM_FIT, &state) && runs(ActionId::ZOOM_SMALL, &state));
    let fit = action(ActionId::ZOOM_FIT).expect("declared");
    assert_eq!(fit.checked(&state), Some(true));
    assert_eq!(
        fit.checked(&State {
            fitted: false,
            ..state
        }),
        Some(false)
    );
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
    let hundred = action(ActionId::ZOOM_100).expect("declared");
    assert_eq!(hundred.checked(&state), Some(false));
    let at_100 = State {
        at_100: true,
        ..state
    };
    assert_eq!(hundred.checked(&at_100), Some(true));
    assert_eq!(hundred.emits, Emit::Intent(Intent::Zoom(ZoomStep::Hundred)));
}

#[test]
fn only_a_digit_under_a_symbol_is_read_from_its_physical_key() {
    // AZERTY: ' on the 4 key.
    assert_eq!(digit_under(Key::Quote, Some(Key::Num4)), Some(Key::Num4));
    // Dvorak: ' where QWERTY has Q.
    assert_eq!(digit_under(Key::Quote, Some(Key::Q)), None);
    // QWERTZ: Z where QWERTY has Y.
    assert_eq!(digit_under(Key::Z, Some(Key::Y)), None);
    assert_eq!(digit_under(Key::Num4, Some(Key::Num4)), None);
    assert_eq!(digit_under(Key::Quote, None), None);
    // The numeric keypad's 4 with Num Lock off is ←, not a symbol.
    assert_eq!(digit_under(Key::ArrowLeft, Some(Key::Num4)), None);
}

#[test]
fn a_letter_typing_another_key_s_character_is_not_that_letter() {
    // AltGr on Polish and German keyboards.
    assert!(typed_elsewhere(Key::E, "ę"));
    assert!(typed_elsewhere(Key::L, "ł"));
    assert!(typed_elsewhere(Key::Q, "@"));
    assert!(typed_elsewhere(Key::E, "€"));
    assert!(typed_elsewhere(Key::M, "µ"));
    // The letter itself, with or without Shift.
    assert!(!typed_elsewhere(Key::E, "e"));
    assert!(!typed_elsewhere(Key::E, "E"));
    // Another alphabet's letter on that key: Ukrainian, Greek, Hebrew.
    assert!(!typed_elsewhere(Key::E, "у"));
    assert!(!typed_elsewhere(Key::E, "ε"));
    assert!(!typed_elsewhere(Key::E, "ק"));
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
    assert!(!action(ActionId::SCALE_UP).is_some_and(|a| a.can_run(&state)));
    state.scale = 1.0;
    assert!(!action(ActionId::SCALE_RESET).is_some_and(|a| a.can_run(&state)));
}

#[test]
fn f6_cycles_through_the_regions_that_have_something_to_focus() {
    let rect = |y: f32| egui::Rect::from_min_size(egui::pos2(0.0, y), egui::vec2(100.0, 10.0));
    let regions = [rect(0.0), rect(10.0), rect(20.0), rect(30.0)];
    let widget = |n: u64, y: f32| {
        (
            egui::Id::unique(n),
            egui::Rect::from_min_size(egui::pos2(5.0, y + 2.0), egui::vec2(5.0, 5.0)),
        )
    };
    // Nothing to focus in the viewer bar (region 1).
    let widgets = [
        widget(1, 0.0),
        widget(2, 0.0),
        widget(3, 20.0),
        widget(4, 30.0),
    ];
    let id = egui::Id::unique;
    assert_eq!(next_region(&regions, &widgets, None, true), Some(id(1)));
    assert_eq!(next_region(&regions, &widgets, None, false), Some(id(4)));
    assert_eq!(
        next_region(&regions, &widgets, Some(id(2)), true),
        Some(id(3))
    );
    assert_eq!(
        next_region(&regions, &widgets, Some(id(3)), true),
        Some(id(4))
    );
    assert_eq!(
        next_region(&regions, &widgets, Some(id(4)), true),
        Some(id(1))
    );
    assert_eq!(
        next_region(&regions, &widgets, Some(id(3)), false),
        Some(id(1))
    );
    assert_eq!(
        next_region(&regions, &widgets, Some(id(1)), false),
        Some(id(4))
    );
    assert_eq!(next_region(&regions, &[], None, true), None);
}

fn key(modifiers: Modifiers, key: Key) -> Shortcut {
    Shortcut { modifiers, key }
}

fn overrides(entries: &[(&str, &[&str])]) -> BTreeMap<String, Vec<String>> {
    entries
        .iter()
        .map(|(id, keys)| (id.to_string(), keys.iter().map(|k| k.to_string()).collect()))
        .collect()
}

#[test]
fn every_key_round_trips_through_the_text_form_on_every_platform() {
    let command = Modifiers::COMMAND;
    let sets = [
        Modifiers::NONE,
        Modifiers::SHIFT,
        Modifiers::ALT,
        Modifiers::ALT.plus(Modifiers::SHIFT),
        command,
        command.plus(Modifiers::SHIFT),
        command.plus(Modifiers::ALT),
        command.plus(Modifiers::ALT).plus(Modifiers::SHIFT),
        // As egui reports Ctrl off a Mac, and Cmd on one.
        Modifiers::CTRL.plus(command),
        Modifiers::MAC_CMD.plus(command),
        // A Mac's Control key, alone and with Cmd: Control+Cmd+F.
        Modifiers::CTRL,
        Modifiers::CTRL.plus(Modifiers::MAC_CMD),
        Modifiers::CTRL.plus(Modifiers::SHIFT),
    ];
    for os in PLATFORMS {
        for &k in Key::ALL {
            for modifiers in sets {
                let shortcut = key(modifiers, k);
                let text = shortcut.text(os);
                let back = Shortcut::parse(&text).unwrap_or_else(|| panic!("{text}"));
                assert_eq!(back.text(os), text, "{os:?}");
                // The same press, whatever egui's own form.
                assert!(conflict(shortcut, back, os), "{os:?}: {text}");
            }
        }
    }
}

#[test]
fn the_text_form_is_the_same_on_every_platform() {
    let redo = key(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z);
    for os in PLATFORMS {
        assert_eq!(redo.text(os), "Ctrl+Shift+Z");
        assert_eq!(key(Modifiers::COMMAND, Key::Comma).text(os), "Ctrl+Comma");
        assert_eq!(key(Modifiers::COMMAND, Key::Plus).text(os), "Ctrl+Plus");
        assert_eq!(key(Modifiers::NONE, Key::F6).text(os), "F6");
    }
    let full_screen = key(Modifiers::CTRL.plus(Modifiers::MAC_CMD), Key::F);
    assert_eq!(full_screen.text(OperatingSystem::Mac), "Ctrl+Meta+F");
    // Off a Mac, egui's Ctrl is Ctrl.
    let ctrl_e = key(Modifiers::CTRL.plus(Modifiers::COMMAND), Key::E);
    assert_eq!(ctrl_e.text(OperatingSystem::Windows), "Ctrl+E");
    assert_eq!(ctrl_e.text(OperatingSystem::Nix), "Ctrl+E");
}

#[test]
fn the_text_form_forgives_what_a_person_types() {
    let command_shift = Modifiers::COMMAND.plus(Modifiers::SHIFT);
    for (text, expected) in [
        ("Ctrl+Shift+Z", Some(key(command_shift, Key::Z))),
        ("shift + ctrl + z", Some(key(command_shift, Key::Z))),
        ("Cmd+Shift+Z", Some(key(command_shift, Key::Z))),
        ("Ctrl+,", Some(key(Modifiers::COMMAND, Key::Comma))),
        ("Ctrl++", Some(key(Modifiers::COMMAND, Key::Plus))),
        ("Ctrl + +", Some(key(Modifiers::COMMAND, Key::Plus))),
        ("Ctrl+Shift++", Some(key(command_shift, Key::Plus))),
        ("+", Some(key(Modifiers::NONE, Key::Plus))),
        ("Option+pageup", Some(key(Modifiers::ALT, Key::PageUp))),
        (
            "Meta+Ctrl+F",
            Some(key(Modifiers::CTRL.plus(Modifiers::COMMAND), Key::F)),
        ),
        ("f11", Some(key(Modifiers::NONE, Key::F11))),
        ("", None),
        ("Ctrl+", None),
        ("Hyper+Z", None),
        ("Ctrl+Shift+Zed", None),
    ] {
        assert_eq!(Shortcut::parse(text), expected, "{text:?}");
    }
}

#[test]
fn overrides_round_trip_through_the_text_form_on_every_platform() {
    let shift_ctrl = Modifiers::COMMAND.plus(Modifiers::SHIFT);
    for os in PLATFORMS {
        let mut keymap = Keymap::defaults(os);
        keymap.set(ActionId::UNDO, vec![key(Modifiers::COMMAND, Key::K)]);
        keymap.set(
            ActionId::REDO,
            vec![key(shift_ctrl, Key::K), key(shift_ctrl, Key::Z)],
        );
        keymap.set(ActionId::QUIT, Vec::new());
        keymap.set(ActionId::FULL_SCREEN, vec![key(Modifiers::NONE, Key::F12)]);
        // Set back to its defaults, an action has no override.
        let settings = keymap.keys(ActionId::SETTINGS).to_vec();
        keymap.set(ActionId::SETTINGS, settings);
        assert_eq!(
            keymap.overrides().keys().collect::<Vec<_>>(),
            ["full-screen", "quit", "redo", "undo"],
            "{os:?}"
        );
        assert_eq!(keymap.overrides()["redo"], ["Ctrl+Shift+K", "Ctrl+Shift+Z"]);
        let (loaded, warnings) = Keymap::load(os, keymap.overrides());
        assert!(warnings.is_empty(), "{os:?}: {warnings:?}");
        assert_eq!(loaded.overrides(), keymap.overrides(), "{os:?}");
        for action in &ACTIONS {
            assert_eq!(
                loaded.keys(action.id),
                keymap.keys(action.id),
                "{os:?}: {}",
                action.id.0
            );
        }
    }
}

#[test]
fn an_override_that_clashes_in_its_scope_is_refused() {
    let os = OperatingSystem::Windows;
    // Ctrl+Q quits; H peeks in Edit, where the app's keys work too.
    let wanted = overrides(&[("settings", &["Ctrl+Q"]), ("import", &["H"])]);
    let (keymap, warnings) = Keymap::load(os, &wanted);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings[0].contains("quit"), "{}", warnings[0]);
    assert_eq!(
        keymap.keys(ActionId::SETTINGS),
        [key(Modifiers::COMMAND, Key::Comma)]
    );
    assert_eq!(
        keymap.keys(ActionId::IMPORT),
        [key(Modifiers::COMMAND, Key::I)]
    );
    // Kept as written, for a file another platform shares.
    assert_eq!(keymap.overrides(), &wanted);

    // Two overrides on one press are both refused.
    let wanted = overrides(&[("undo", &["Ctrl+K"]), ("redo", &["Ctrl+K"])]);
    let (keymap, warnings) = Keymap::load(os, &wanted);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert_eq!(
        keymap.keys(ActionId::UNDO),
        Keymap::defaults(os).keys(ActionId::UNDO)
    );

    // Taking a key another override frees is no clash.
    let wanted = overrides(&[("undo", &["Ctrl+Y"]), ("redo", &["Ctrl+Shift+Z"])]);
    let (keymap, warnings) = Keymap::load(os, &wanted);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        keymap.keys(ActionId::UNDO),
        [key(Modifiers::COMMAND, Key::Y)]
    );

    // Nor is a clash the defaults have: Ctrl++ with Ctrl+1 on Czech keyboards.
    let wanted = overrides(&[("zoom-in", &["Ctrl+Plus", "Ctrl+K"])]);
    let (keymap, warnings) = Keymap::load(os, &wanted);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(keymap.keys(ActionId::ZOOM_IN).len(), 2);

    // A refused override's action keeps its defaults, which another override then
    // clashes with: both are refused.
    let wanted = overrides(&[("settings", &["Ctrl+Q"]), ("export", &["Ctrl+Comma"])]);
    let (keymap, warnings) = Keymap::load(os, &wanted);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert_eq!(
        keymap.keys(ActionId::EXPORT),
        [key(Modifiers::COMMAND, Key::E)]
    );

    // A view's keys work with the app's.
    let edit = Scope::View(View::Edit);
    assert!(together(edit, Scope::App) && together(Scope::App, edit));
}

#[test]
fn an_override_is_kept_as_it_was_read() {
    // A Mac's Control+Cmd+F, read on Linux as Ctrl+F, and a person's own spelling.
    let wanted = overrides(&[("full-screen", &["Ctrl+Meta+F"]), ("undo", &["ctrl + k"])]);
    let (keymap, warnings) = Keymap::load(OperatingSystem::Nix, &wanted);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(keymap.overrides(), &wanted);
    let mut keymap = keymap;
    keymap.set(ActionId::UNDO, vec![key(Modifiers::COMMAND, Key::J)]);
    assert_eq!(keymap.overrides()["undo"], ["Ctrl+J"]);
    assert_eq!(keymap.overrides()["full-screen"], ["Ctrl+Meta+F"]);
}

#[test]
fn a_clipboard_key_is_refused_since_no_action_ever_sees_it() {
    let windows = OperatingSystem::Windows;
    for text in ["Ctrl+C", "Ctrl+X", "Ctrl+V", "Copy"] {
        for os in PLATFORMS {
            let shortcut = Shortcut::parse(text).expect("a key");
            assert!(clipboard(shortcut, os), "{text} on {os:?}");
        }
    }
    for text in [
        "Ctrl+Insert",
        "Shift+Insert",
        "Shift+Delete",
        "Ctrl+Shift+Delete",
    ] {
        let shortcut = Shortcut::parse(text).expect("a key");
        assert!(clipboard(shortcut, windows), "{text}");
        assert!(!clipboard(shortcut, OperatingSystem::Nix), "{text}");
    }
    // Copy edit's Ctrl+Shift+C is no clipboard key, nor is any default.
    assert!(!clipboard(
        key(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::C),
        windows
    ));
    for os in PLATFORMS {
        let keymap = Keymap::defaults(os);
        for action in &ACTIONS {
            for &k in keymap.keys(action.id) {
                assert!(!clipboard(k, os), "{}: {}", action.id.0, k.text(os));
            }
        }
    }
    let wanted = overrides(&[("export", &["Ctrl+X"])]);
    let (keymap, warnings) = Keymap::load(windows, &wanted);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(
        keymap.keys(ActionId::EXPORT),
        [key(Modifiers::COMMAND, Key::E)]
    );
}

#[test]
fn an_override_naming_no_action_or_no_key_is_kept_unused() {
    let os = OperatingSystem::Mac;
    let wanted = overrides(&[("teleport", &["Ctrl+T"]), ("undo", &["Ctrl+Nope"])]);
    let (keymap, warnings) = Keymap::load(os, &wanted);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert_eq!(
        keymap.keys(ActionId::UNDO),
        Keymap::defaults(os).keys(ActionId::UNDO)
    );
    assert_eq!(keymap.overrides(), &wanted);
}

/// Decisions 91 and 107: every built tool's own actions are registry actions, one for
/// each action at a row's end and each item of a menu in its button's place, the menu
/// button none, `tool-<tool>-<action>`, with no default keys, found by id beside the
/// static ones; a button's runs as pressing it does, one not ported never.
#[test]
fn every_tool_s_own_actions_are_registry_actions_found_by_id() {
    let ids: Vec<&str> = tool_actions().iter().map(|a| a.id.0).collect();
    assert_eq!(
        ids,
        [
            "tool-agx-read_exposure",
            "tool-agx-primaries_blender_like",
            "tool-agx-primaries_smooth",
            "tool-agx-primaries_unmodified",
            "tool-agx-set_from_above",
            "tool-flip-rotate_ccw",
            "tool-flip-rotate_cw",
            "tool-flip-flip_horizontally",
            "tool-flip-flip_vertically",
        ]
    );
    let every: Vec<&str> = all().map(|a| a.id.0).collect();
    let unique: HashSet<&str> = every.iter().copied().collect();
    assert_eq!(unique.len(), every.len());
    assert!(every.len() >= ACTIONS.len() + tool_actions().len());
    let rotate = named("tool-flip-rotate_cw").expect("Rotate 90° clockwise");
    assert_eq!(action(rotate.id).map(|a| a.id), Some(rotate.id));
    assert_eq!(rotate.message, "tool-flip-action-rotate_cw-full");
    assert!(rotate.keys.is_empty());
    assert_eq!(rotate.scope, Scope::View(View::Edit));
    assert_eq!(
        rotate.emits,
        Emit::Intent(Intent::ToolAction {
            tool: "flip",
            action: "rotate_cw"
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
    // Read exposure runs, once ported (decision 107).
    let read = named("tool-agx-read_exposure").expect("Read exposure");
    assert_eq!(
        read.emits,
        Emit::Intent(Intent::ToolAction {
            tool: "agx",
            action: "read_exposure"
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
        let found = named(&format!("tool-{id}-enable"));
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
    for always_on in ["rawprepare", "demosaic", "colorin", "colorout"] {
        assert!(named(&format!("tool-{always_on}-enable")).is_none());
    }
    assert!(named("tool-exposure-enable").is_some());
    let vignetting = named("tool-vignette-enable").expect("Turn Vignetting on or off");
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
        (Locale::EnGb, "vignette", "Turn Vignetting on or off"),
        (
            Locale::EnGb,
            "colorbalancergb",
            "Turn Colour balance RGB on or off",
        ),
        (
            Locale::EnUs,
            "colorbalancergb",
            "Turn Color balance RGB on or off",
        ),
        (
            Locale::Uk,
            "vignette",
            "Увімкнути або вимкнути: Віньєтування",
        ),
        (Locale::Pl, "vignette", "Włącz lub wyłącz: Winietowanie"),
    ] {
        let action = named(&format!("tool-{tool}-enable")).unwrap();
        assert_eq!(Translator::new(locale).text(action.message), said);
    }
}

/// A tool's action takes keys from the settings file as any action does, and only one
/// that clashes with none.
#[test]
fn a_tool_s_action_takes_keys_from_settings() {
    let os = OperatingSystem::Nix;
    let rotate = named("tool-flip-rotate_cw").unwrap().id;
    assert!(Keymap::defaults(os).keys(rotate).is_empty());
    let wanted = overrides(&[("tool-flip-rotate_cw", &["Ctrl+Alt+R"])]);
    let (keymap, warnings) = Keymap::load(os, &wanted);
    assert!(warnings.is_empty(), "{warnings:?}");
    let key = Shortcut::parse("Ctrl+Alt+R").unwrap();
    assert_eq!(keymap.keys(rotate), [key]);
    assert_eq!(keymap.overrides(), &wanted);
    // Undo's own keys clash with Undo.
    let (keymap, warnings) = Keymap::load(os, &overrides(&[("tool-flip-rotate_cw", &["Ctrl+Z"])]));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(keymap.keys(rotate).is_empty());
}

#[test]
fn f10_opens_the_menu() {
    let f10 = Shortcut {
        modifiers: Modifiers::NONE,
        key: Key::F10,
    };
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        assert_eq!(Keymap::defaults(os).keys(ActionId::MENU), [f10], "{os:?}");
    }
    assert!(
        Keymap::defaults(OperatingSystem::Mac)
            .keys(ActionId::MENU)
            .is_empty()
    );
    // Not over a dialog.
    let menu = action(ActionId::MENU).expect("declared");
    let mut state = everything();
    assert!(menu.enabled(&state));
    state.dialog = true;
    assert!(!menu.enabled(&state));
}

#[test]
fn alt_with_a_letter_is_kept_from_actions() {
    let alt = |key| Shortcut {
        modifiers: Modifiers::ALT,
        key,
    };
    let nix = OperatingSystem::Nix;
    assert!(opens_menu(alt(Key::F), nix));
    assert!(opens_menu(alt(Key::Q), nix));
    // Only Alt alone, and only a letter.
    assert!(!opens_menu(alt(Key::F4), nix));
    assert!(!opens_menu(alt(Key::ArrowLeft), nix));
    let alt_shift = Shortcut {
        modifiers: Modifiers::ALT | Modifiers::SHIFT,
        key: Key::F,
    };
    assert!(!opens_menu(alt_shift, nix));
    assert!(opens_menu(alt(Key::F), OperatingSystem::Windows));
    assert!(!opens_menu(alt(Key::F), OperatingSystem::Mac));
    // No default key takes one.
    let keymap = Keymap::defaults(nix);
    for a in &ACTIONS {
        assert!(
            !keymap.keys(a.id).iter().any(|k| opens_menu(*k, nix)),
            "{}",
            a.id.0
        );
    }
    // Nor may the user's.
    let overrides = BTreeMap::from([("settings".to_owned(), vec!["Alt+E".to_owned()])]);
    let (keymap, warnings) = Keymap::load(nix, &overrides);
    assert_eq!(
        warnings,
        ["keys.settings: Alt+E opens the menus; default keys kept"]
    );
    assert_eq!(
        keymap.keys(ActionId::SETTINGS),
        Keymap::defaults(nix).keys(ActionId::SETTINGS)
    );
    let (keymap, warnings) = Keymap::load(OperatingSystem::Mac, &overrides);
    assert!(warnings.is_empty());
    assert_eq!(keymap.keys(ActionId::SETTINGS), [alt(Key::E)]);
}

#[test]
fn f10_is_kept_for_the_menu() {
    let f10 = Shortcut {
        modifiers: Modifiers::NONE,
        key: Key::F10,
    };
    let nix = OperatingSystem::Nix;
    let overrides = BTreeMap::from([("full-screen".to_owned(), vec!["F10".to_owned()])]);
    let (keymap, warnings) = Keymap::load(nix, &overrides);
    assert_eq!(
        warnings,
        ["keys.full-screen: F10 opens the menus; default keys kept"]
    );
    assert_eq!(
        keymap.keys(ActionId::FULL_SCREEN),
        Keymap::defaults(nix).keys(ActionId::FULL_SCREEN)
    );
    // Even once the menu has other keys.
    let overrides = BTreeMap::from([
        ("menu".to_owned(), vec!["F9".to_owned()]),
        ("full-screen".to_owned(), vec!["F10".to_owned()]),
    ]);
    let (keymap, warnings) = Keymap::load(nix, &overrides);
    assert_eq!(
        warnings,
        ["keys.full-screen: F10 opens the menus; default keys kept"]
    );
    assert_eq!(keymap.keys(ActionId::MENU)[0].key, Key::F9);
    // The menu's own may be F10 again; Windows keeps it too, and on the Mac it is free.
    let overrides = BTreeMap::from([("menu".to_owned(), vec!["F10".to_owned()])]);
    assert!(Keymap::load(nix, &overrides).1.is_empty());
    let overrides = BTreeMap::from([("full-screen".to_owned(), vec!["F10".to_owned()])]);
    let (_, warnings) = Keymap::load(OperatingSystem::Windows, &overrides);
    assert_eq!(
        warnings,
        ["keys.full-screen: F10 opens the menus; default keys kept"]
    );
    let (keymap, warnings) = Keymap::load(OperatingSystem::Mac, &overrides);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(keymap.keys(ActionId::FULL_SCREEN), [f10]);
}

fn key_event(key: Key, modifiers: Modifiers) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    }
}
