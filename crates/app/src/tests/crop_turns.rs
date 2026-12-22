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

//! Crop following Orientation's turns through the app's frame (decision 27;
//! `docs/tools/crop.md`, Orientation's turns): a turn with Crop on is one change of both
//! tools, Crop's frame shown at once on the same part of the photo; with Crop off the turn
//! writes Orientation alone; Orientation's reset moves no margin. The four turns in the
//! Geometry group's list of the cursors' well (decision 161; `docs/cursors.md`, The well)
//! run what their buttons run, follow the group's cursors with no separator, and are
//! disabled, with the reason, while the photo takes no edits or Orientation is hidden.

use apertrust_tools::processing::crop::{CROP, Crop};
use apertrust_tools::processing::orientation::{ACTIONS, ORIENTATION, Orientation};
use apertrust_tools::{Controls, ProcessingTool, PublishedValues};

use super::*;
use crate::testing::tool_panel::CROP_PORTRAIT as PORTRAIT;

/// Crop at 3:2 off centre on a 6000 × 4000 photo: 3600 × 2400 from 600, 500.
const OFF_CENTRE: [(&str, f32); 6] = [
    ("aspect_first_term", 3.0),
    ("aspect_second_term", 2.0),
    ("left", 10.0),
    ("right", 30.0),
    ("top", 12.5),
    ("bottom", 27.5),
];

/// The bench with Orientation's section open in the Geometry tab, the photo open and live
/// with Crop holding `set`, on or off, what the app sent so far looked at.
fn turning_bench(set: &[(&str, f32)], on: bool) -> Harness<'static, Bench> {
    turning_bench_of(photo_at(OPEN_PHOTO), set, on, false)
}

/// [`turning_bench`] with `photo` open and Orientation hidden where `hidden`.
fn turning_bench_of(
    photo: Photo,
    set: &[(&str, f32)],
    on: bool,
    hidden: bool,
) -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    let bench = harness.state_mut();
    bench.shell.choose_tab(GEOMETRY);
    bench.shell.set_section_open(ORIENTATION, true);
    bench.open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    harness.state().queue(Event::Opened(photo));
    let mut values = photo_values(0.0, harness.state().record.count());
    let at = values.tools.iter().position(|tool| tool.tool == CROP);
    let mut crop = crate::testing::tool_panel::crop(set);
    (crop.enabled, crop.off) = (on, !on);
    values.tools[at.expect("Crop among the tools")] = crop;
    // Orientation's buttons run on a live photo, as the session reports them.
    let orientation = values
        .tools
        .iter_mut()
        .find(|tool| tool.tool == ORIENTATION);
    let orientation = orientation.expect("Orientation among the tools");
    orientation.hidden = hidden;
    for action in &mut orientation.actions {
        action.available = true;
    }
    harness.state().queue(Event::Values(values));
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// `tool`'s values as the app shows them.
fn shown(harness: &Harness<'static, Bench>, tool: &str) -> Controls {
    let tools = &harness.state().mirror.values.tools;
    let state = tools.iter().find(|state| state.tool == tool);
    crate::mirror::pending::values(state.expect("the tool among the tools"))
}

/// `SetControls` on `tool` of `writes`, in their order.
fn set_together(tool: &str, writes: &Controls) -> Command {
    Command::SetControls {
        tool: tool.to_owned(),
        values: (writes.iter())
            .map(|(control, value)| (control.to_owned(), value.clone()))
            .collect(),
    }
}

/// Orientation's writes for `action` on the values the bench shows.
fn turn(harness: &Harness<'static, Bench>, action: &str) -> Controls {
    let image = harness.state().mirror.photo.image();
    let values = shown(harness, ORIENTATION);
    (Orientation.action(action, &values, &PublishedValues::new(), &image)).unwrap()
}

/// Rotating clockwise with a 3:2 crop on, off centre, is one change of both tools, as
/// darktable's `_crop_callback` adds both history items: Orientation's `SetControls` and
/// Crop's after it in one `Step`, which the session makes two steps in one batch, one
/// Undo taking both back. Crop's margins are shown turned at once, the frame on the same
/// part of the photo.
#[test]
fn rotating_with_a_crop_on_turns_the_frame_in_the_same_change() {
    let mut harness = turning_bench(&OFF_CENTRE, true);
    let orientation = turn(&harness, "rotate_90_clockwise");
    let crop_before = shown(&harness, CROP);
    let image = harness.state().mirror.photo.image();
    let margins = Crop
        .after_action(ORIENTATION, "rotate_90_clockwise", &crop_before, &image)
        .unwrap();
    harness.get_by_label("Rotate 90° clockwise").click();
    harness.run();
    let step = Command::Step {
        source: StepSource::You,
        note: None,
        commands: vec![
            set_together(ORIENTATION, &orientation),
            set_together(CROP, &margins),
        ],
    };
    assert_eq!(harness.state_mut().take_commands(), [step]);
    // Left takes Bottom's, Right Top's, Top Left's and Bottom Right's: the same part of the
    // photo, turned with it.
    let after = shown(&harness, CROP);
    let turned = ["left", "right", "top", "bottom"].map(|margin| after.number(margin));
    assert_eq!(turned, [27.5, 12.5, 10.0, 30.0]);
}

/// Crop on at −1:−1, as the CLI can leave it, takes the remembered terms in the turn's
/// change just before its own margins, so Orientation's step stays first in the batch.
#[test]
fn a_turn_with_crop_at_unset_terms_keeps_orientation_first() {
    let mut unset = OFF_CENTRE;
    (unset[0].1, unset[1].1) = (-1.0, -1.0);
    let mut harness = turning_bench(&unset, true);
    harness.get_by_label("Rotate 90° clockwise").click();
    harness.run();
    let sent = harness.state_mut().take_commands();
    let [Command::Step { commands, .. }] = sent.as_slice() else {
        panic!("{sent:?}");
    };
    let tools: Vec<&str> = (commands.iter())
        .map(|command| match command {
            Command::SetControl { tool, .. } | Command::SetControls { tool, .. } => tool.as_str(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(tools.first(), Some(&ORIENTATION), "{commands:?}");
    assert!(tools[1..].iter().all(|tool| *tool == CROP), "{commands:?}");
}

/// With Crop off, its margins kept, the turn writes Orientation alone, and Crop stays off
/// with its margins as they were.
#[test]
fn with_crop_off_a_turn_writes_orientation_alone() {
    let mut harness = turning_bench(&OFF_CENTRE, false);
    let orientation = turn(&harness, "rotate_90_clockwise");
    harness.get_by_label("Rotate 90° clockwise").click();
    harness.run();
    assert_eq!(
        harness.state_mut().take_commands(),
        [set_together(ORIENTATION, &orientation)]
    );
    let after = shown(&harness, CROP);
    let kept = ["left", "right", "top", "bottom"].map(|margin| after.number(margin));
    assert_eq!(kept, [10.0, 30.0, 12.5, 27.5]);
}

/// Orientation's reset, Delete on its focused Transform label, resets its orientation
/// alone: no margin moves, as darktable calls crop's handler from the buttons alone.
#[test]
fn orientation_s_reset_moves_no_margin() {
    let mut harness = turning_bench(&OFF_CENTRE, true);
    harness.get_by_label("Transform").focus();
    harness.run();
    harness.key_press(Key::Delete);
    harness.run();
    let reset = Command::ResetControl {
        tool: ORIENTATION.to_owned(),
        control: "transform".to_owned(),
    };
    assert_eq!(harness.state_mut().take_commands(), [reset]);
}

/// The Geometry group's list, named by its chevron: "Geometry settings" while Straighten
/// is its one cursor, "Geometry cursors and settings" once it has more.
fn list_name(harness: &Harness<'static, Bench>) -> String {
    let chevrons = harness.query_all_by_role(Role::Button);
    let names = chevrons.filter_map(|node| node.accesskit_node().label());
    let mut lists =
        names.filter(|name| name.starts_with("Geometry ") && name.ends_with("settings"));
    let name = lists.next().expect("Geometry's chevron");
    assert!(lists.next().is_none(), "one chevron");
    name.to_owned()
}

/// Geometry's list, opened from its chevron unless it is open already.
fn open_list(harness: &mut Harness<'static, Bench>) {
    if harness.query_by_role(Role::Menu).is_some() {
        return;
    }
    let name = list_name(harness);
    harness.get_by_role_and_label(Role::Button, &name).click();
    harness.run();
}

/// The open list's menu, the one that is open.
fn menu<'a>(harness: &'a Harness<'static, Bench>) -> egui_kittest::Node<'a> {
    harness.get_by_role(Role::Menu)
}

/// The line `name` of the open list, an item with an icon and no check.
fn line<'a>(harness: &'a Harness<'static, Bench>, name: &'a str) -> egui_kittest::Node<'a> {
    menu(harness).get_by_role_and_label(Role::MenuItem, name)
}

/// A turn's full name, as its button and its line say it.
fn name(action: &str) -> &'static str {
    match action {
        "rotate_90_anticlockwise" => "Rotate 90° anticlockwise",
        "rotate_90_clockwise" => "Rotate 90° clockwise",
        "flip_horizontally" => "Flip horizontally",
        "flip_vertically" => "Flip vertically",
        other => panic!("{other}"),
    }
}

/// Gives the four turns keys of the test's: they have none by default.
fn keyed(harness: &mut Harness<'static, Bench>) {
    let keys = [Key::F13, Key::F14, Key::F15, Key::F16];
    let shell = &mut harness.state_mut().shell;
    for (action, key) in ACTIONS.into_iter().zip(keys) {
        let shortcut = crate::actions::Shortcut {
            modifiers: Modifiers::COMMAND | Modifiers::SHIFT | Modifiers::ALT,
            key,
        };
        let id = crate::actions::tool_action(ORIENTATION, action);
        shell.keymap.set(&shell.registry, id, vec![shortcut]);
    }
}

/// Each turn chosen from Geometry's list sends what its button in the panel sends and leaves
/// what it leaves: with Crop off Orientation's change alone, with Crop on one `Step` of
/// Orientation's `SetControls` and Crop's margins turned with it, so one history step, the
/// values shown the same; it chooses no cursor. For the four turns, on an off-centre
/// landscape frame and a portrait one, with Crop on and off.
#[test]
fn a_turn_chosen_in_the_list_does_what_its_button_does() {
    let frames = [("off centre", OFF_CENTRE), ("portrait", PORTRAIT)];
    for (frame, set) in frames {
        for on in [true, false] {
            for action in ACTIONS {
                let onoff = if on { "on" } else { "off" };
                let case = format!("{action}, {frame}, crop {onoff}");
                let mut panel = turning_bench_of(photo_at(OPEN_PHOTO), &set, on, false);
                let before = shown(&panel, CROP);
                let image = panel.state().mirror.photo.image();
                panel.get_by_label(name(action)).click();
                panel.run();
                let mut well = turning_bench_of(photo_at(OPEN_PHOTO), &set, on, false);
                open_list(&mut well);
                line(&well, name(action)).click();
                well.run();

                let sent = panel.state_mut().take_commands();
                assert_eq!(well.state_mut().take_commands(), sent, "{case}");
                // The turn is one change: with Crop on, and its margins turned by it, both
                // tools' in one `Step`; else Orientation's alone.
                let follows = Crop.after_action(ORIENTATION, action, &before, &image);
                if frame == "off centre" {
                    assert!(follows.is_some(), "{case}: a frame off centre follows");
                }
                match (on && follows.is_some(), sent.as_slice()) {
                    (true, [Command::Step { commands, .. }]) => {
                        let tools: Vec<&str> = (commands.iter())
                            .map(|command| match command {
                                Command::SetControls { tool, .. } => tool.as_str(),
                                other => panic!("{case}: {other:?}"),
                            })
                            .collect();
                        assert_eq!(tools, [ORIENTATION, CROP], "{case}");
                    }
                    (false, [Command::SetControls { tool, .. }]) => {
                        assert_eq!(tool, ORIENTATION, "{case}");
                    }
                    (_, other) => panic!("{case}: {other:?}"),
                }
                for tool in [ORIENTATION, CROP] {
                    assert_eq!(shown(&well, tool), shown(&panel, tool), "{case}, {tool}");
                }
                let chosen =
                    |harness: &Harness<'static, Bench>| harness.state().shell.cursors.mode.chosen();
                assert_eq!(chosen(&well), cursors::Cursor::SELECT, "{case}");
                assert_eq!(chosen(&well), chosen(&panel), "{case}");
            }
        }
    }
}

/// A line that sent nothing would pass the comparison above as a pair of empty lists, and
/// two lines mixed up as the same turn: each of the four sends a change of Orientation of
/// its own.
#[test]
fn the_four_lines_send_four_different_changes() {
    let mut sent = Vec::new();
    for action in ACTIONS {
        let mut harness = turning_bench_of(photo_at(OPEN_PHOTO), &OFF_CENTRE, false, false);
        open_list(&mut harness);
        line(&harness, name(action)).click();
        harness.run();
        let commands = harness.state_mut().take_commands();
        let [Command::SetControls { tool, .. }] = commands.as_slice() else {
            panic!("{action}: {commands:?}");
        };
        assert_eq!(tool, ORIENTATION);
        sent.push(commands);
    }
    for (at, command) in sent.iter().enumerate() {
        assert!(!sent[..at].contains(command), "{}", ACTIONS[at]);
    }
}

/// The list holds Geometry's cursors, then the four turns in the order of the panel's
/// buttons straight after them, no separator and no heading, each with its name and its key.
#[test]
fn the_list_holds_the_cursors_then_the_four_turns_with_no_separator() {
    let mut harness = turning_bench_of(photo_at(OPEN_PHOTO), &OFF_CENTRE, false, false);
    keyed(&mut harness);
    harness.run();
    open_list(&mut harness);
    let list = menu(&harness);
    assert_eq!(list.query_all_by_role(Role::Splitter).count(), 0);
    assert_eq!(list.query_all_by_role(Role::Label).count(), 0);
    assert_eq!(list.query_all_by_role(Role::MenuItemRadio).count(), 0);
    let turns: Vec<(String, Option<String>)> = (list.query_all_by_role(Role::MenuItem))
        .map(|node| {
            let node = node.accesskit_node();
            let key = node.data().keyboard_shortcut().map(str::to_owned);
            (node.label().unwrap_or_default().to_owned(), key)
        })
        .collect();
    let state = harness.state();
    let words = apertrust_ui::translator(&harness.ctx);
    let wanted: Vec<(String, Option<String>)> = (ACTIONS.into_iter())
        .map(|action| {
            let id = crate::actions::tool_action(ORIENTATION, action);
            let key = state.shell.keymap.tip(id, OperatingSystem::Nix, &words);
            (name(action).to_owned(), key)
        })
        .collect();
    assert!(wanted.iter().all(|(_, key)| key.is_some()));
    assert_eq!(turns, wanted);
    // What stands before the turns are the group's cursors, nothing after them: the turns
    // are the list's last lines, one straight after another.
    let lines: Vec<Role> = (list.children_recursive())
        .map(|node| node.accesskit_node().role())
        .filter(|role| matches!(role, Role::MenuItem | Role::MenuItemCheckBox))
        .collect();
    let cursors = lines.iter().position(|role| *role == Role::MenuItem);
    let cursors = cursors.expect("the turns");
    assert_eq!(lines[cursors..], [Role::MenuItem; 4]);
    assert!(
        lines[..cursors]
            .iter()
            .all(|r| *r == Role::MenuItemCheckBox)
    );
}

/// The four lines are disabled while the photo is open for viewing only, and while
/// Orientation is hidden, each with its reason, and choosing one writes nothing; on the live
/// photo with Orientation shown none is.
#[test]
fn a_disabled_turn_writes_nothing_and_says_why() {
    let viewing = viewed_only(photo_at(OPEN_PHOTO));
    let cases = [
        (viewing, false, "open for viewing only"),
        (photo_at(OPEN_PHOTO), true, "Orientation hidden"),
    ];
    for (photo, hidden, reason) in cases {
        let mut harness = turning_bench_of(photo, &OFF_CENTRE, true, hidden);
        for action in ACTIONS {
            open_list(&mut harness);
            assert!(
                line(&harness, name(action)).accesskit_node().is_disabled(),
                "{reason}: {action}"
            );
            line(&harness, name(action)).click();
            harness.run();
        }
        assert_eq!(harness.state().commands(), [], "{reason}");
        open_list(&mut harness);
        for action in ACTIONS {
            line(&harness, name(action)).hover();
            harness.run();
            let tip = harness.query_by_label_contains(reason);
            assert!(tip.is_some(), "{reason}: {action}");
        }
    }
    let mut harness = turning_bench_of(photo_at(OPEN_PHOTO), &OFF_CENTRE, true, false);
    open_list(&mut harness);
    for action in ACTIONS {
        assert!(!line(&harness, name(action)).accesskit_node().is_disabled());
    }
}
