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
//! writes Orientation alone; Orientation's reset moves no margin.

use apertrust_tools::processing::crop::{CROP, Crop};
use apertrust_tools::processing::orientation::{ORIENTATION, Orientation};
use apertrust_tools::{Controls, ProcessingTool, PublishedValues};

use super::*;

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
    let mut harness = bench(OperatingSystem::Nix);
    let bench = harness.state_mut();
    bench.shell.choose_tab(GEOMETRY);
    bench.shell.set_section_open(ORIENTATION, true);
    bench.open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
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
    for action in &mut orientation.expect("Orientation among the tools").actions {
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
