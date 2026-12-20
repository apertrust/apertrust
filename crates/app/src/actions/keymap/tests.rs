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

use super::*;
use crate::actions::{ACTIONS, View};
use crate::testing::actions::{PLATFORMS, key, overrides, registry};

/// Every pair of default keys of different actions, in `scopes`, that one press can be: the
/// declared actions' and those made as the app starts, the tools' own and the cursors'.
fn conflicts(os: OperatingSystem, scopes: [Scope; 2]) -> HashSet<(ActionId, ActionId)> {
    let keymap = Keymap::defaults(registry(), os);
    let keys: Vec<(ActionId, Scope, Shortcut)> = registry()
        .all()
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
    let scope = |id| registry().action(id).expect("declared").scope;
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
        Key::O,
        Key::W,
        Key::B,
        Key::M,
        Key::S,
        Key::C,
    ];
    for os in PLATFORMS {
        let keymap = Keymap::defaults(registry(), os);
        for action in ACTIONS {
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
fn overrides_round_trip_through_the_text_form_on_every_platform() {
    let shift_ctrl = Modifiers::COMMAND.plus(Modifiers::SHIFT);
    for os in PLATFORMS {
        let mut keymap = Keymap::defaults(registry(), os);
        keymap.set(
            registry(),
            ActionId::UNDO,
            vec![key(Modifiers::COMMAND, Key::K)],
        );
        keymap.set(
            registry(),
            ActionId::REDO,
            vec![key(shift_ctrl, Key::K), key(shift_ctrl, Key::Z)],
        );
        keymap.set(registry(), ActionId::QUIT, Vec::new());
        keymap.set(
            registry(),
            ActionId::FULL_SCREEN,
            vec![key(Modifiers::NONE, Key::F12)],
        );
        // Set back to its defaults, an action has no override.
        let settings = keymap.keys(ActionId::SETTINGS).to_vec();
        keymap.set(registry(), ActionId::SETTINGS, settings);
        assert_eq!(
            keymap.overrides().keys().collect::<Vec<_>>(),
            ["full-screen", "quit", "redo", "undo"],
            "{os:?}"
        );
        assert_eq!(keymap.overrides()["redo"], ["Ctrl+Shift+K", "Ctrl+Shift+Z"]);
        let (loaded, warnings) = Keymap::load(registry(), os, keymap.overrides());
        assert!(warnings.is_empty(), "{os:?}: {warnings:?}");
        assert_eq!(loaded.overrides(), keymap.overrides(), "{os:?}");
        for action in ACTIONS {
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
    let (keymap, warnings) = Keymap::load(registry(), os, &wanted);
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
    let (keymap, warnings) = Keymap::load(registry(), os, &wanted);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert_eq!(
        keymap.keys(ActionId::UNDO),
        Keymap::defaults(registry(), os).keys(ActionId::UNDO)
    );

    // Taking a key another override frees is no clash.
    let wanted = overrides(&[("undo", &["Ctrl+Y"]), ("redo", &["Ctrl+Shift+Z"])]);
    let (keymap, warnings) = Keymap::load(registry(), os, &wanted);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        keymap.keys(ActionId::UNDO),
        [key(Modifiers::COMMAND, Key::Y)]
    );

    // Nor is a clash the defaults have: Ctrl++ with Ctrl+1 on Czech keyboards.
    let wanted = overrides(&[("zoom-in", &["Ctrl+Plus", "Ctrl+K"])]);
    let (keymap, warnings) = Keymap::load(registry(), os, &wanted);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(keymap.keys(ActionId::ZOOM_IN).len(), 2);

    // A refused override's action keeps its defaults, which another override then
    // clashes with: both are refused.
    let wanted = overrides(&[("settings", &["Ctrl+Q"]), ("export", &["Ctrl+Comma"])]);
    let (keymap, warnings) = Keymap::load(registry(), os, &wanted);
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
    let (keymap, warnings) = Keymap::load(registry(), OperatingSystem::Nix, &wanted);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(keymap.overrides(), &wanted);
    let mut keymap = keymap;
    keymap.set(
        registry(),
        ActionId::UNDO,
        vec![key(Modifiers::COMMAND, Key::J)],
    );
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
        let keymap = Keymap::defaults(registry(), os);
        for action in ACTIONS {
            for &k in keymap.keys(action.id) {
                assert!(!clipboard(k, os), "{}: {}", action.id.0, k.text(os));
            }
        }
    }
    let wanted = overrides(&[("export", &["Ctrl+X"])]);
    let (keymap, warnings) = Keymap::load(registry(), windows, &wanted);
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
    let (keymap, warnings) = Keymap::load(registry(), os, &wanted);
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert_eq!(
        keymap.keys(ActionId::UNDO),
        Keymap::defaults(registry(), os).keys(ActionId::UNDO)
    );
    assert_eq!(keymap.overrides(), &wanted);
}

/// A hidden action's keys are fixed (`Action::hidden`): the Guide's screenshot layout keeps
/// Ctrl+Alt+Shift+L, Cmd+Option+Shift+L on the Mac, whatever settings give it, or none;
/// the override is kept unused, as one naming no action is.
#[test]
fn a_hidden_action_s_keys_cannot_be_changed() {
    let guide = registry().action(ActionId::GUIDE_LAYOUT).unwrap();
    assert!(guide.hidden());
    let fixed = Shortcut::parse("Ctrl+Alt+Shift+L").unwrap();
    for os in PLATFORMS {
        for keys in [&["Ctrl+Alt+G"][..], &[]] {
            let wanted = overrides(&[("guide-layout", keys)]);
            let (keymap, warnings) = Keymap::load(registry(), os, &wanted);
            assert_eq!(warnings.len(), 1, "{os:?}: {warnings:?}");
            assert_eq!(keymap.keys(ActionId::GUIDE_LAYOUT), [fixed], "{os:?}");
            assert_eq!(keymap.overrides(), &wanted);
        }
    }
}

/// A tool's action takes keys from the settings file as any action does, and only one
/// that clashes with none.
#[test]
fn a_tool_s_action_takes_keys_from_settings() {
    let os = OperatingSystem::Nix;
    let rotate = registry()
        .named("tool-orientation-rotate_90_clockwise")
        .unwrap()
        .id;
    assert!(Keymap::defaults(registry(), os).keys(rotate).is_empty());
    let wanted = overrides(&[("tool-orientation-rotate_90_clockwise", &["Ctrl+Alt+R"])]);
    let (keymap, warnings) = Keymap::load(registry(), os, &wanted);
    assert!(warnings.is_empty(), "{warnings:?}");
    let key = Shortcut::parse("Ctrl+Alt+R").unwrap();
    assert_eq!(keymap.keys(rotate), [key]);
    assert_eq!(keymap.overrides(), &wanted);
    // Undo's own keys clash with Undo.
    let (keymap, warnings) = Keymap::load(
        registry(),
        os,
        &overrides(&[("tool-orientation-rotate_90_clockwise", &["Ctrl+Z"])]),
    );
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(keymap.keys(rotate).is_empty());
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
    let keymap = Keymap::defaults(registry(), nix);
    for a in ACTIONS {
        assert!(
            !keymap.keys(a.id).iter().any(|k| opens_menu(*k, nix)),
            "{}",
            a.id.0
        );
    }
    // Nor may the user's.
    let overrides = BTreeMap::from([("settings".to_owned(), vec!["Alt+E".to_owned()])]);
    let (keymap, warnings) = Keymap::load(registry(), nix, &overrides);
    assert_eq!(
        warnings,
        ["keys.settings: Alt+E opens the menus; default keys kept"]
    );
    assert_eq!(
        keymap.keys(ActionId::SETTINGS),
        Keymap::defaults(registry(), nix).keys(ActionId::SETTINGS)
    );
    let (keymap, warnings) = Keymap::load(registry(), OperatingSystem::Mac, &overrides);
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
    let (keymap, warnings) = Keymap::load(registry(), nix, &overrides);
    assert_eq!(
        warnings,
        ["keys.full-screen: F10 opens the menus; default keys kept"]
    );
    assert_eq!(
        keymap.keys(ActionId::FULL_SCREEN),
        Keymap::defaults(registry(), nix).keys(ActionId::FULL_SCREEN)
    );
    // Even once the menu has other keys.
    let overrides = BTreeMap::from([
        ("menu".to_owned(), vec!["F9".to_owned()]),
        ("full-screen".to_owned(), vec!["F10".to_owned()]),
    ]);
    let (keymap, warnings) = Keymap::load(registry(), nix, &overrides);
    assert_eq!(
        warnings,
        ["keys.full-screen: F10 opens the menus; default keys kept"]
    );
    assert_eq!(keymap.keys(ActionId::MENU)[0].key, Key::F9);
    // The menu's own may be F10 again; Windows keeps it too, and on the Mac it is free.
    let overrides = BTreeMap::from([("menu".to_owned(), vec!["F10".to_owned()])]);
    assert!(Keymap::load(registry(), nix, &overrides).1.is_empty());
    let overrides = BTreeMap::from([("full-screen".to_owned(), vec!["F10".to_owned()])]);
    let (_, warnings) = Keymap::load(registry(), OperatingSystem::Windows, &overrides);
    assert_eq!(
        warnings,
        ["keys.full-screen: F10 opens the menus; default keys kept"]
    );
    let (keymap, warnings) = Keymap::load(registry(), OperatingSystem::Mac, &overrides);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(keymap.keys(ActionId::FULL_SCREEN), [f10]);
}
