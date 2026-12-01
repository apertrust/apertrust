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

use eframe::egui::{Key, Modifiers, os::OperatingSystem};

use crate::actions::{Keymap, Shortcut};
use crate::menus::mac;
use crate::testing::actions::registry;
use crate::testing::menus::placed;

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
