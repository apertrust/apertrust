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

//! Rotate and perspective's Straighten cursor through the app's frame (decision 107;
//! `docs/tools/rotate-and-perspective.md`, Straighten): chosen from the well, its key and
//! the Rotation row's end item, its second door, lit while it is chosen; its line on the
//! photo setting Rotation once as it is let go.

use std::collections::BTreeMap;

use apertrust_tools::Controls;
use apertrust_tools::processing::rotate_and_perspective::RotateAndPerspective;
use apertrust_ui::i18n::Args;

use super::*;
use crate::app::straighten::STRAIGHTEN;

/// The line's node on the photo, as screen readers hear it.
const NAME: &str = "Straighten, Rotate and perspective";

/// Rotation as the session reports it, the tool off.
const ROTATION: f32 = 1.0;

/// A 6000 × 4000 photo's values, Rotate and perspective off at Rotation [`ROTATION`], its
/// output the frame, nothing after it to turn it, through the command `through`.
fn rotated(through: u64) -> Values {
    let mut values = photo_values(0.0, through);
    values.extent = [6000, 4000];
    let state = (values.tools.iter_mut())
        .find(|state| state.tool == "ashift")
        .expect("Rotate and perspective");
    for control in &mut state.controls {
        if control.control == "rotation" {
            control.value = ControlValue::Number(ROTATION);
        }
    }
    state.crop_area = Some([[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]]);
    values
}

/// The bench with a live 6000 × 4000 photo and its frame at Fit, its values [`rotated`],
/// on `os` with `settings`.
fn straighten_bench(os: OperatingSystem, settings: &Settings) -> Harness<'static, Bench> {
    let mut harness = bench_with(os, settings);
    harness.state().open_sized([6000, 4000]);
    harness.state().frame_shown([6000, 4000]);
    harness.run();
    let through = harness.state().record.count();
    harness.state().queue(Event::Values(rotated(through)));
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The cursor chosen.
fn chosen(harness: &Harness<'_, Bench>) -> cursors::Cursor {
    harness.state().shell.cursors.mode.chosen()
}

/// The Rotation sets sent since the last look, each with whether it is done.
fn rotations(harness: &mut Harness<'_, Bench>) -> Vec<(f32, bool)> {
    let commands = harness.state_mut().take_commands().into_iter();
    commands
        .filter_map(|command| match command {
            Command::SetControl {
                tool,
                control,
                value: ControlValue::Number(value),
                done,
            } if tool == "ashift" && control == "rotation" => Some((value, done)),
            _ => None,
        })
        .collect()
}

/// A line drawn from `from` by `by` points in three steps, ended by `end`'s events.
fn draw(harness: &mut Harness<'_, Bench>, from: egui::Pos2, by: egui::Vec2, end: Vec<egui::Event>) {
    frame(
        harness,
        [egui::Event::PointerMoved(from), pointer(from, true)],
    );
    for step in 1..=3 {
        let at = from + by * (step as f32 / 3.0);
        frame(harness, [egui::Event::PointerMoved(at)]);
    }
    frame(harness, end);
    harness.run();
}

fn esc() -> egui::Event {
    egui::Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

/// Straighten is chosen from its face in the well's Geometry group, which a second press
/// gives up for Select; from the Rotation row's end item, its second door, toggled on
/// while it is chosen and giving it up on a second press; and from a key Settings gives
/// it, having none of its own. Esc leaves it for Select.
#[test]
fn straighten_is_chosen_from_the_well_its_end_item_and_its_key() {
    let id = "tool-ashift-cursor-straighten";
    let settings = Settings {
        keys: BTreeMap::from([(id.to_owned(), vec!["Ctrl+Shift+U".to_owned()])]),
        ..Settings::default()
    };
    let mut harness = straighten_bench(OperatingSystem::Nix, &settings);
    // The well's face, a group of one, named with the key it was given.
    harness
        .get_by_role_and_label(Role::RadioButton, "Straighten, Ctrl+Shift+U")
        .click();
    harness.run();
    assert_eq!(chosen(&harness), STRAIGHTEN);
    harness
        .get_by_role_and_label(Role::RadioButton, "Straighten, Ctrl+Shift+U")
        .click();
    harness.run();
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);

    // The end item, its section open on the Geometry tab.
    let geometry = harness.state().shell.workspace.shown.position("geometry");
    harness.state_mut().shell.choose_tab(geometry.unwrap());
    let ashift = &RotateAndPerspective.definition().tool;
    if !harness.state().shell.section_open(ashift) {
        harness.state_mut().shell.toggle_section(ashift, false);
    }
    harness.run();
    let toggled = |harness: &Harness<'_, Bench>| {
        let button = harness.get_by_role_and_label(Role::Button, "Straighten");
        button.accesskit_node().toggled()
    };
    assert_eq!(toggled(&harness), Some(Toggled::False));
    harness
        .get_by_role_and_label(Role::Button, "Straighten")
        .click();
    harness.run();
    assert_eq!(chosen(&harness), STRAIGHTEN);
    assert_eq!(toggled(&harness), Some(Toggled::True));
    harness
        .get_by_role_and_label(Role::Button, "Straighten")
        .click();
    harness.run();
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
    assert_eq!(toggled(&harness), Some(Toggled::False));

    // The key Settings gives it; Esc back to Select.
    harness.key_press_modifiers(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::U);
    harness.run();
    assert_eq!(chosen(&harness), STRAIGHTEN);
    assert_eq!(toggled(&harness), Some(Toggled::True));
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
}

/// A line drawn with Straighten sets Rotation once as it is let go, done, as the tool
/// gives it from the values shown; the cursor stays chosen, and screen readers hear the
/// rotation applied. The next Esc leaves the cursor.
#[test]
fn a_line_sets_rotation_once_and_the_cursor_stays() {
    let mut harness = straighten_bench(OperatingSystem::Nix, &Settings::default());
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.choose_cursor(STRAIGHTEN, &ctx);
    harness.run();
    let area = harness.get_by_role_and_label(Role::Group, NAME).rect();
    let by = egui::vec2(100.0, 10.0);
    let from = area.center() - by / 2.0;
    draw(&mut harness, from, by, vec![pointer(from + by, false)]);
    let mut values = Controls::new();
    values.set("rotation", ControlValue::Number(ROTATION));
    let straight = [[1.0, 0.0], [0.0, 1.0]];
    let to = RotateAndPerspective::straighten(&values, [by.x, by.y], straight).unwrap();
    assert_eq!(rotations(&mut harness), [(to, true)]);
    assert_eq!(chosen(&harness), STRAIGHTEN);

    let words = apertrust_ui::Translator::new(apertrust_ui::Locale::EnGb);
    let degrees = |value: f32| {
        let mut args = Args::new();
        args.set("value", words.format_number(f64::from(value), 2, false));
        words.text_with("unit-degrees-value", Some(&args))
    };
    let mut args = Args::new();
    args.set("by", degrees(to - ROTATION));
    args.set("to", degrees(to));
    let said = words.text_with("straighten-applied", Some(&args));
    harness.get_by_role_and_label(Role::Status, &said);

    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
}

/// Esc while drawing gives the line up, nothing written, the cursor still chosen; a line
/// under 25 points writes nothing either.
#[test]
fn esc_or_a_short_line_writes_nothing() {
    let mut harness = straighten_bench(OperatingSystem::Nix, &Settings::default());
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.choose_cursor(STRAIGHTEN, &ctx);
    harness.run();
    let area = harness.get_by_role_and_label(Role::Group, NAME).rect();
    let from = area.center();
    let by = egui::vec2(100.0, 10.0);
    draw(&mut harness, from, by, vec![esc()]);
    frame(&mut harness, [pointer(from + by, false)]);
    harness.run();
    assert_eq!(rotations(&mut harness), []);
    assert_eq!(chosen(&harness), STRAIGHTEN);

    draw(
        &mut harness,
        from,
        egui::vec2(20.0, 5.0),
        vec![pointer(from + egui::vec2(20.0, 5.0), false)],
    );
    assert_eq!(rotations(&mut harness), []);
}

/// With the photo's group focused and no line drawn, Esc leaves the cursor for Select as
/// for any focused control, the first taking the focus and the next choosing Select: the
/// group keeps Esc only while a line is drawn.
#[test]
fn esc_with_the_group_focused_and_no_line_leaves_the_cursor() {
    let mut harness = straighten_bench(OperatingSystem::Nix, &Settings::default());
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.choose_cursor(STRAIGHTEN, &ctx);
    harness.run();
    harness.get_by_role_and_label(Role::Group, NAME).focus();
    harness.run();
    for _ in 0..2 {
        harness.key_press(Key::Escape);
        harness.run();
    }
    assert_eq!(chosen(&harness), cursors::Cursor::SELECT);
}
