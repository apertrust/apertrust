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

use apertrust_ui::{Locale, Translator};

use super::*;
use crate::actions::keymap::opens_menu;
use crate::actions::registry::PAN_PAGE;
use crate::actions::{Emit, Intent, Keymap};
use crate::testing::actions::{PLATFORMS, bound, everything, overrides, registry, without};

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
        let edit = registry().action(id).expect("declared");
        assert_eq!(edit.emits, Emit::Intent(intent), "{}", id.0);
        for os in PLATFORMS {
            let mac = os == OperatingSystem::Mac;
            let keymap = Keymap::defaults(registry(), os);
            let tip = if mac {
                format!("Shift+Cmd+{keys}")
            } else {
                format!("Ctrl+Shift+{keys}")
            };
            assert_eq!(keymap.tip(id, os, &en), Some(tip), "{os:?}");
            let shift = Modifiers::COMMAND.plus(Modifiers::SHIFT);
            let press = |state: &State| {
                let mut events = vec![key_event(key, held(shift, mac))];
                take_presses(&mut events, bound(&keymap), state, Focus::None, mac)
            };
            assert_eq!(press(&everything()), [id], "{os:?}");
            for rest in [
                without(everything(), &[ActionId::COPY_EDIT, ActionId::APPLY_EDIT]),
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
        let keymap = Keymap::defaults(registry(), os);
        let state = everything();
        let ctrl_a = || vec![key_event(Key::A, held(Modifiers::COMMAND, mac))];
        let mut events = ctrl_a();
        let pressed = take_presses(&mut events, bound(&keymap), &state, Focus::Text, mac);
        assert!(pressed.is_empty(), "{os:?}: {pressed:?}");
        assert_eq!(events, ctrl_a(), "{os:?}: left to the field");
        let mut events = ctrl_a();
        let pressed = take_presses(&mut events, bound(&keymap), &state, Focus::None, mac);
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
        let (keymap, warnings) =
            Keymap::load(registry(), os, &overrides(&[("show-log", &["Ctrl+Esc"])]));
        assert!(warnings.is_empty(), "{os:?}: {warnings:?}");
        let state = State {
            escape_kept: true,
            ..everything()
        };
        let plain = || vec![key_event(Key::Escape, Modifiers::NONE)];
        let mut events = plain();
        let pressed = take_presses(&mut events, bound(&keymap), &state, Focus::None, mac);
        assert!(pressed.is_empty(), "{os:?}: {pressed:?}");
        assert_eq!(events, plain(), "{os:?}: left to the field");
        let mut events = vec![key_event(Key::Escape, held(Modifiers::COMMAND, mac))];
        let pressed = take_presses(&mut events, bound(&keymap), &state, Focus::None, mac);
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
        let keymap = Keymap::defaults(registry(), os);
        let mac = os == OperatingSystem::Mac;
        let czech = |modifiers, typed| Press {
            key: Key::Plus,
            physical: Some(Key::Num1),
            modifiers,
            typed,
        };
        let plain = czech(Modifiers::NONE, Some("+"));
        assert!(press_action(bound(&keymap), &state, Focus::Control, &plain, mac).is_none());
        let tab = press_action(
            bound(&keymap),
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
    let keymap = Keymap::defaults(registry(), os);
    let mac = os == OperatingSystem::Mac;
    let press = Press {
        key,
        physical: Some(physical),
        modifiers: held(modifiers, mac),
        typed: None,
    };
    press_action(bound(&keymap), &everything(), focus, &press, mac).map(|a| a.id)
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
                assert_eq!(
                    registry().action(id).expect("declared").trigger,
                    Trigger::Repeat
                );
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
        let keymap = Keymap::defaults(registry(), os);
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
        let emits = |id| &registry().action(id).expect("declared").emits;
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

#[test]
fn tab_goes_region_by_region_skipping_one_with_nothing_to_focus() {
    let rect = |y: f32| egui::Rect::from_min_size(egui::pos2(0.0, y), egui::vec2(100.0, 10.0));
    let regions = [rect(0.0), rect(10.0), rect(20.0), rect(30.0)];
    let widget = |n: u64, y: f32| {
        (
            egui::Id::unique(n),
            egui::Rect::from_min_size(egui::pos2(5.0, y + 2.0), egui::vec2(5.0, 5.0)),
        )
    };
    // Met out of the regions' order, as egui meets its side panels before the panel
    // drawn last: the Toolbar's second last. Nothing in region 1; the fifth outside every
    // region, met after the fourth, the Browser's.
    let widgets = [
        widget(1, 0.0),
        widget(3, 20.0),
        widget(4, 30.0),
        widget(5, 50.0),
        widget(2, 0.0),
    ];
    let id = egui::Id::unique;
    let tab =
        |focused: Option<u64>, forward| next_widget(&regions, &widgets, focused.map(id), forward);
    assert_eq!(tab(None, true), Some(id(1)));
    assert_eq!(tab(None, false), Some(id(5)));
    assert_eq!(tab(Some(1), true), Some(id(2)));
    assert_eq!(tab(Some(2), true), Some(id(3)));
    assert_eq!(tab(Some(3), true), Some(id(4)));
    assert_eq!(tab(Some(4), true), Some(id(5)));
    assert_eq!(tab(Some(5), true), Some(id(1)));
    assert_eq!(tab(Some(1), false), Some(id(5)));
    assert_eq!(tab(Some(3), false), Some(id(2)));
    // Shift+F6 from the fifth goes back from the Browser, as from the fourth.
    let f6 = next_region(&regions, &widgets, Some(id(5)), false);
    assert_eq!(f6, Some(id(3)));
    assert_eq!(next_widget(&regions, &[], None, true), None);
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
