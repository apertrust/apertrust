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

//! Crop's page through the app's frame (decision 120): the Aspect list's options and a
//! ratio typed in it, the frame's way up by its button and X, and Size typed, each one
//! change; a ratio refused sending nothing and saying why (`docs/tools/crop.md`, X12 and
//! X13).

use apertrust_tools::Typed;
use apertrust_tools::processing::crop::{CROP, Crop, FLIP};

use super::*;

/// Crop's Aspect row, as screen readers name it.
const ASPECT_ROW: &str = "Aspect";

/// The flip's button in its first state, a landscape frame.
const LANDSCAPE: &str = "Landscape: click for portrait (X)";

/// Crop at 3:2, 10 % from each edge of a 6000 × 4000 photo.
const AT_3_2: [(&str, f32); 6] = [
    ("ratio_d", 3.0),
    ("ratio_n", 2.0),
    ("cx", 10.0),
    ("cw", 10.0),
    ("cy", 10.0),
    ("ch", 10.0),
];

/// The bench with Crop's section open, first in the Geometry tab, the photo open from its
/// folder and live with Crop holding `set`, what the app sent so far looked at.
fn crop_bench(set: &[(&str, f32)]) -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    let bench = harness.state_mut();
    bench.shell.choose_tab(GEOMETRY);
    bench.shell.set_section_open(CROP, true);
    bench.open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
    report(&mut harness, set);
    harness.state_mut().forget_sent();
    harness
}

/// The session's values with Crop holding `set` on a 6000 × 4000 photo, through the last
/// command sent.
fn report(harness: &mut Harness<'static, Bench>, set: &[(&str, f32)]) {
    let mut values = photo_values(0.0, harness.state().record.count());
    let at = values.tools.iter().position(|tool| tool.tool == CROP);
    values.tools[at.expect("Crop among the tools")] = crate::testing::tool_panel::crop(set);
    harness.state().queue(Event::Values(values));
    harness.run();
}

/// `SetControls` on Crop of `writes`, in their order.
fn set_together(writes: &apertrust_tools::Controls) -> Command {
    Command::SetControls {
        tool: CROP.to_owned(),
        values: (writes.iter())
            .map(|(control, value)| (control.to_owned(), value.clone()))
            .collect(),
    }
}

/// The values Crop shows with `set`, every control.
fn shown(set: &[(&str, f32)]) -> apertrust_tools::Controls {
    let state = crate::testing::tool_panel::crop(set);
    crate::mirror::pending::values(&state)
}

/// `text` typed in the Aspect list, opened by a click, and Enter pressed.
fn type_in_aspect(harness: &mut Harness<'static, Bench>, text: &str) {
    harness
        .get_by_role_and_label(Role::ComboBox, ASPECT_ROW)
        .click();
    harness.run();
    harness.event(egui::Event::Text(text.to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
}

/// The Aspect list opened and `option` chosen in it.
fn choose_aspect(harness: &mut Harness<'static, Bench>, option: &str) {
    harness
        .get_by_role_and_label(Role::ComboBox, ASPECT_ROW)
        .click();
    harness.run();
    harness.get_by_label(option).click();
    harness.run();
}

/// The tool is first in the Default workspace's Geometry tab, after Scopes, which every
/// tab pins, its page drawn there.
#[test]
fn crop_is_first_in_the_geometry_tab() {
    let harness = crop_bench(&AT_3_2);
    let tools = default_tools(GEOMETRY);
    let first = tools.iter().find(|id| **id != scopes::ID);
    assert_eq!(first, Some(&CROP));
    harness.get_by_role_and_label(Role::ComboBox, ASPECT_ROW);
}

/// An Aspect option is one change, sent as the option for the session to write with the
/// frame it holds; the option already shown sends nothing.
#[test]
fn an_aspect_option_is_one_change() {
    let mut harness = crop_bench(&AT_3_2);
    choose_aspect(&mut harness, "16:9, HDTV  1.78");
    let chosen = Command::ApplyPreset {
        tool: CROP.to_owned(),
        preset: "aspect".to_owned(),
        option: "ratio_16_9".to_owned(),
    };
    assert_eq!(harness.state_mut().take_commands(), [chosen]);
    let mut harness = crop_bench(&AT_3_2);
    choose_aspect(&mut harness, "3:2, 4x6, 35mm  1.50");
    assert_eq!(harness.state().commands(), []);
}

/// A ratio typed in the Aspect list is its two terms, one change (X12).
#[test]
fn a_typed_ratio_is_one_change() {
    let mut harness = crop_bench(&AT_3_2);
    type_in_aspect(&mut harness, "7:5");
    let typed = Crop
        .typed("aspect", "7:5", &crate::testing::tool_panel::crop_photo())
        .unwrap();
    assert_eq!(harness.state().commands(), [set_together(&typed)]);
}

/// A ratio refused sends nothing; the row keeps darktable's words for why, its value in
/// its error state, its tooltip saying them while it has the focus (X12).
#[test]
fn a_refused_ratio_sends_nothing_and_says_darktable_s_words() {
    for (text, why, words) in [
        (
            "0:3",
            "pair",
            "Invalid ratio format. It should be \"number:number\".",
        ),
        (
            "abc",
            "positive",
            "Invalid ratio format. It should be a positive number.",
        ),
    ] {
        let mut harness = crop_bench(&AT_3_2);
        type_in_aspect(&mut harness, text);
        assert_eq!(harness.state().commands(), [], "{text}");
        assert_eq!(
            harness.state().panels.refused(CROP, "aspect"),
            Some(Typed(why)),
            "{text}"
        );
        harness
            .get_by_role_and_label(Role::ComboBox, ASPECT_ROW)
            .hover();
        harness.run();
        assert!(harness.query_by_label_contains(words).is_some(), "{text}");
    }
}

/// The flip's button and X each send its writes on the values shown, one change: the
/// term negated with every margin (X13).
#[test]
fn the_flip_s_button_and_x_each_send_one_change() {
    let image = crate::testing::tool_panel::crop_photo();
    let writes = (Crop.action(FLIP, &shown(&AT_3_2), &Default::default(), &image)).unwrap();
    let flipped = set_together(&writes);
    let mut harness = crop_bench(&AT_3_2);
    harness
        .get_by_role_and_label(Role::Button, LANDSCAPE)
        .click();
    harness.run();
    assert_eq!(
        harness.state_mut().take_commands(),
        std::slice::from_ref(&flipped)
    );
    let mut harness = crop_bench(&AT_3_2);
    press_in_frame(&mut harness, Modifiers::NONE, Key::X);
    harness.run();
    assert_eq!(harness.state_mut().take_commands(), [flipped]);
}

/// In Freehand the flip's button is drawn disabled and X sends nothing (X13).
#[test]
fn in_freehand_the_flip_sends_nothing() {
    let freehand = [("ratio_d", 0.0), ("ratio_n", 0.0), ("cx", 10.0)];
    let mut harness = crop_bench(&freehand);
    let button = harness.get_by_role_and_label(Role::Button, LANDSCAPE);
    assert!(button.accesskit_node().is_disabled());
    press_in_frame(&mut harness, Modifiers::NONE, Key::X);
    harness.run();
    assert_eq!(harness.state().commands(), []);
}

/// A width typed in Size is the four margins that give it, one change; a width that is
/// no whole number above 0 sends nothing (X10).
#[test]
fn a_size_typed_is_one_change() {
    let image = crate::testing::tool_panel::crop_photo();
    let writes = Crop
        .field("width", 3000.0, &shown(&AT_3_2), &image)
        .unwrap();
    for (typed, sent) in [("3000", vec![set_together(&writes)]), ("0", Vec::new())] {
        let mut harness = crop_bench(&AT_3_2);
        let width = harness.get_by(|node| {
            let label = node.label();
            node.role() == Role::TextInput && label.is_some_and(|label| label.contains("Width"))
        });
        width.focus();
        harness.run();
        harness.event(egui::Event::Text(typed.to_owned()));
        harness.run();
        harness.key_press(Key::Enter);
        harness.run();
        assert_eq!(harness.state_mut().take_commands(), sent, "{typed}");
    }
}

