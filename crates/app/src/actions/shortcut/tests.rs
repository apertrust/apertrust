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

use apertrust_ui::Locale;

use super::*;
use crate::actions::keymap::conflict;
use crate::actions::{ActionId, Keymap};
use crate::testing::actions::{PLATFORMS, key, registry};

#[test]
fn shortcuts_are_spelt_the_platform_s_way() {
    let en = Translator::new(Locale::EnGb);
    let spell = |id, os| Keymap::defaults(registry(), os).tip(id, os, &en);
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
        Keymap::defaults(registry(), windows)
            .tip(ActionId::NEXT_PHOTO, windows, &uk)
            .as_deref(),
        Some("Пробіл")
    );
    // Ctrl+Y redoes only where Ctrl+Y is the custom.
    assert_eq!(
        Keymap::defaults(registry(), windows)
            .keys(ActionId::REDO)
            .len(),
        2
    );
    assert_eq!(
        Keymap::defaults(registry(), OperatingSystem::Nix)
            .keys(ActionId::REDO)
            .len(),
        2
    );
    assert_eq!(
        Keymap::defaults(registry(), mac).keys(ActionId::REDO).len(),
        1
    );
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
