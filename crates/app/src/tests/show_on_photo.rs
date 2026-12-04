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

//! Show on photo (decision 124): a tool's controls on the photo, one tool's at a time,
//! the app's view state for the run.

use std::collections::BTreeMap;

use super::*;
use crate::testing::actions::registry;

/// Show on photo is off at start. `tool-ashift-show-on-photo` has no default key, O being
/// kept for the mask overlay; a key Settings gives it turns Rotate and perspective's on,
/// which stays on as another photo opens and another tab of the Tools panel is chosen,
/// until the key turns it off.
#[test]
fn show_on_photo_is_off_at_start_and_kept_across_photos_and_tabs() {
    let id = "tool-ashift-show-on-photo";
    let keymap = Keymap::defaults(registry(), OperatingSystem::Windows);
    assert!(keymap.keys(actions::on_photo("ashift")).is_empty());
    let settings = Settings {
        keys: BTreeMap::from([(id.to_owned(), vec!["Ctrl+Shift+Y".to_owned()])]),
        ..Settings::default()
    };
    let (_, warnings) = Keymap::load(registry(), OperatingSystem::Windows, &settings.keys);
    assert_eq!(warnings, Vec::<String>::new());
    let mut harness = bench_with(OperatingSystem::Windows, &settings);
    harness.state().open_photo();
    harness.run();
    let shown = |harness: &Harness<'_, Bench>| harness.state().shell.on_photo();
    assert_eq!(shown(&harness), None);
    let press = |harness: &mut Harness<'_, Bench>| {
        harness.key_press_modifiers(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Y);
        harness.run();
    };
    press(&mut harness);
    assert_eq!(shown(&harness), Some("ashift"));

    harness.state().open_photo_at("/photos/b.ARW");
    harness.run();
    assert_eq!(shown(&harness), Some("ashift"));
    harness.state_mut().shell.choose_tab(HISTORY);
    harness.run();
    assert_eq!(shown(&harness), Some("ashift"));

    press(&mut harness);
    assert_eq!(shown(&harness), None);
}

/// A click on Rotate and perspective's header toggle turns its Show on photo on, the
/// toggle then pressed, and its ⋯'s Show on Photo, checked, turns it off again.
#[test]
fn the_header_s_toggle_and_options_item_turn_show_on_photo_on_and_off() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state().open_photo();
    harness.run();
    let geometry = harness.state().shell.workspace.shown.position("geometry");
    harness.state_mut().shell.choose_tab(geometry.unwrap());
    harness.run();
    let name = "Show Rotate and perspective on photo";
    harness.get_by_role_and_label(Role::Button, name).click();
    harness.run();
    assert_eq!(harness.state().shell.on_photo(), Some("ashift"));
    let toggle = harness.get_by_role_and_label(Role::Button, name);
    assert_eq!(toggle.accesskit_node().toggled(), Some(Toggled::True));

    harness
        .get_by_label("Rotate and perspective options")
        .click();
    harness.run();
    let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Show on Photo");
    assert_eq!(item.accesskit_node().toggled(), Some(Toggled::True));
    item.click();
    harness.run();
    assert_eq!(harness.state().shell.on_photo(), None);
}

/// White balance's picker on, Rotate and perspective's Show on photo turning on turns it
/// off before the session is told, as darktable's module losing focus does; turning it off
/// leaves a picker on as it is (`docs/pickers.md`, Turning off).
#[test]
fn another_tool_s_show_on_photo_turning_on_turns_a_picker_off() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state().open_photo();
    harness.run();
    let picker_on = |harness: &mut Harness<'_, Bench>| {
        harness.key_press(Key::K);
        harness.run();
        assert_eq!(harness.state().mirror.pickers.active(), Some(SPOT_PICKER));
        harness.state_mut().take_commands();
    };
    let show = |harness: &mut Harness<'_, Bench>| -> Vec<Command> {
        let ctx = harness.ctx.clone();
        harness.state_mut().show_on_photo("ashift", &ctx);
        harness.run();
        let commands = harness.state_mut().take_commands().into_iter();
        (commands.filter(|c| matches!(c, Command::Picker(_) | Command::OnPhoto { .. }))).collect()
    };
    picker_on(&mut harness);
    let ashift = Some("ashift".to_owned());
    assert_eq!(
        show(&mut harness),
        [
            Command::Picker(PickerCommand::Off),
            Command::OnPhoto { tool: ashift }
        ]
    );
    assert_eq!(harness.state().mirror.pickers.active(), None);
    picker_on(&mut harness);
    assert_eq!(show(&mut harness), [Command::OnPhoto { tool: None }]);
    assert_eq!(harness.state().mirror.pickers.active(), Some(SPOT_PICKER));
}

/// The app tells the session the tool shown once per change, and never as a photo opens
/// or a frame passes: the session keeps it across photos.
#[test]
fn the_session_is_told_once_per_change() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state().open_photo();
    harness.run();
    let sent = |harness: &mut Harness<'_, Bench>| -> Vec<Command> {
        let commands = harness.state_mut().take_commands().into_iter();
        commands
            .filter(|command| matches!(command, Command::OnPhoto { .. }))
            .collect()
    };
    assert_eq!(sent(&mut harness), []);
    let ashift = Some("ashift".to_owned());
    let run = |harness: &mut Harness<'_, Bench>| {
        let ctx = harness.ctx.clone();
        harness.state_mut().show_on_photo("ashift", &ctx);
        harness.run();
    };
    run(&mut harness);
    assert_eq!(sent(&mut harness), [Command::OnPhoto { tool: ashift }]);
    harness.state().open_photo_at("/photos/b.ARW");
    harness.run();
    assert_eq!(sent(&mut harness), []);
    run(&mut harness);
    assert_eq!(sent(&mut harness), [Command::OnPhoto { tool: None }]);
}
