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

use crate::testing::tool_panel::{Panel, panel, untouched};
use crate::tool_panel::*;
use apertrust_engine::session::ControlValue;
use apertrust_tools::ProcessingTool;
use apertrust_tools::processing::colour_balance::ColourBalance;
use apertrust_ui::components::ShownAs;
use egui::accesskit::Role;
use egui::{Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

/// The wheels' name for screen readers.
const WHEELS: &str = "Colour balance, colour wheels";
/// The board's frame, and each wheel's centre on it, as the component draws them.
const WIDTH: f32 = 296.0;
const CENTRES: [(f32, f32); 4] = [(74.0, 76.0), (222.0, 76.0), (74.0, 208.0), (222.0, 208.0)];
/// The arcs' radius, and how far the luminance arc rises over its whole span.
const ARC: f32 = 47.0;
const ARC_HEIGHT: f32 = 2.0 * ARC * 0.819_152;

/// Colour balance's section open on Colour grading, shown as the app opens it: its wheels.
fn grading() -> Harness<'static, Panel> {
    let tool: &'static dyn ProcessingTool = &ColourBalance;
    let mut harness = panel(tool, untouched(tool));
    harness.set_size(egui::vec2(400.0, 1000.0));
    harness.state_mut().shown = ShownAs::Graph;
    harness.run();
    harness
        .get_by_role_and_label(Role::Tab, "Colour grading")
        .click();
    harness.run();
    harness.run();
    harness.state_mut().changes.clear();
    harness
}

/// Where the point `radius` board units from wheel `k`'s centre at `degrees` lies,
/// counter-clockwise from the right.
fn on(harness: &Harness<'_, Panel>, k: usize, radius: f32, degrees: f32) -> Pos2 {
    let frame = harness
        .get_by_role_and_label(Role::RadioGroup, WHEELS)
        .rect();
    let (sin, cos) = degrees.to_radians().sin_cos();
    let at = vec2(CENTRES[k].0 + radius * cos, CENTRES[k].1 - radius * sin);
    frame.min + at * frame.width() / WIDTH
}

/// How many board units a screen point is.
fn scale(harness: &Harness<'_, Panel>) -> f32 {
    harness
        .get_by_role_and_label(Role::RadioGroup, WHEELS)
        .rect()
        .width()
        / WIDTH
}

/// Moves the pointer along `path`, the button down from its first point to its last.
fn drag(harness: &mut Harness<'static, Panel>, path: &[Pos2]) {
    harness.hover_at(path[0]);
    harness.step();
    harness.drag_at(path[0]);
    harness.step();
    for &p in &path[1..] {
        harness.hover_at(p);
        harness.step();
    }
    harness.drop_at(path[path.len() - 1]);
    harness.step();
    harness.step();
}

/// Which of the four wheels' Hue rows the page shows.
fn hue_rows(harness: &Harness<'_, Panel>) -> [bool; 4] {
    [
        "Global hue",
        "Shadows hue",
        "Mid-tones hue",
        "Highlights hue",
    ]
    .map(|name| {
        harness
            .query_by_role_and_label(Role::Slider, name)
            .is_some()
    })
}

/// A change's control, value and whether it ends its gesture.
fn set(change: &Change) -> (&'static str, f32, bool) {
    match change {
        Change::Set {
            tool: "colour_balance",
            control,
            value: ControlValue::Number(value),
            done,
        } => (*control, *value, *done),
        other => panic!("not a wheel's value: {other:?}"),
    }
}

#[test]
fn colour_grading_shows_the_wheels_over_the_selected_wheel_s_rows() {
    let mut harness = grading();
    // Shadows selected at first, its rows alone under the wheels, its hue picker with them.
    assert!(
        harness
            .query_by_role_and_label(Role::RadioGroup, WHEELS)
            .is_some()
    );
    assert_eq!(hue_rows(&harness), [false, true, false, false]);
    // A click on another wheel selects it, the app's own state: no value changes.
    harness
        .get_by_role_and_label(Role::RadioButton, "Highlights")
        .click();
    harness.run();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Wheel {
            tool: "colour_balance",
            wheel: 3
        }]
    );
    assert_eq!(harness.state().panels.wheel("colour_balance"), 3);
    assert_eq!(hue_rows(&harness), [false, false, false, true]);
}

#[test]
fn show_as_switches_between_the_wheels_and_the_four_groups() {
    let mut harness = grading();
    harness
        .get_by_role_and_label(Role::RadioButton, "Show as Sliders")
        .click();
    harness.run();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::ShowAs {
            tool: "colour_balance",
            shown: ShownAs::Sliders
        }]
    );
    assert!(
        harness
            .query_by_role_and_label(Role::RadioGroup, WHEELS)
            .is_none()
    );
    assert_eq!(hue_rows(&harness), [true; 4]);
    harness
        .get_by_role_and_label(Role::RadioButton, "Show as Wheels")
        .click();
    harness.run();
    harness.run();
    assert_eq!(hue_rows(&harness), [false, true, false, false]);
}

#[test]
fn a_drag_of_a_wheel_s_point_sets_its_hue_and_chroma_as_one_step() {
    let mut harness = grading();
    // Global's point, at no chroma, dragged straight up two thirds of the way to the ring.
    let centre = on(&harness, 0, 0.0, 0.0);
    let s = scale(&harness);
    drag(
        &mut harness,
        &[
            centre,
            centre - vec2(0.0, 10.0 * s),
            centre - vec2(0.0, 20.0 * s),
        ],
    );
    let changes = &harness.state().changes;
    assert_eq!(
        changes[0],
        Change::Wheel {
            tool: "colour_balance",
            wheel: 0
        }
    );
    // While dragged, Global's Hue and Chroma, never done; on release both, one step.
    let (last, moving) = changes[1..].split_last().unwrap();
    assert!(!moving.is_empty());
    for change in moving {
        let (control, _, done) = set(change);
        assert!(
            matches!(control, "global_hue" | "global_chroma"),
            "{control}"
        );
        assert!(!done);
    }
    let Change::Step(released) = last else {
        panic!("the release as one step: {changes:?}");
    };
    let released: Vec<_> = released.iter().map(set).collect();
    let [("global_hue", hue, true), ("global_chroma", chroma, true)] = released[..] else {
        panic!("{released:?}");
    };
    // Up is 90°, the ring's 0° turned 15°; Chroma two thirds of its slider's span, 0 to 1.
    assert!((hue - 75.0).abs() < 1.0, "{hue}");
    assert!((chroma - 2.0 / 3.0).abs() < 0.03, "{chroma}");
}

#[test]
fn a_drag_of_a_wheel_s_arc_sets_its_one_control() {
    let mut harness = grading();
    // Highlights' luminance arc, from its middle up a quarter of its height, half the way
    // to its top: from 0 over its slider's span of −50 to 50, to 25.
    let at = on(&harness, 3, ARC, 0.0);
    let up = at - vec2(0.0, ARC_HEIGHT / 4.0 * scale(&harness));
    drag(&mut harness, &[at, at - vec2(0.0, 5.0), up]);
    let changes = &harness.state().changes;
    assert_eq!(
        changes[0],
        Change::Wheel {
            tool: "colour_balance",
            wheel: 3
        }
    );
    let set: Vec<_> = changes[1..].iter().map(set).collect();
    assert!(
        set.iter()
            .all(|&(control, _, _)| control == "highlights_luminance"),
        "{set:?}"
    );
    let dones = set.iter().filter(|&&(_, _, done)| done).count();
    assert_eq!(dones, 1, "{set:?}");
    let &(_, value, done) = set.last().unwrap();
    assert!(done);
    assert!((value - 25.0).abs() < 1.0, "{value}");
}

#[test]
fn a_double_click_on_a_wheel_resets_its_three_controls_as_one_step() {
    let mut harness = grading();
    // Half a second on, so the tab's click makes no double-click; then two clicks.
    for _ in 0..30 {
        harness.step();
    }
    for _ in 0..2 {
        harness
            .get_by_role_and_label(Role::RadioButton, "Highlights")
            .click();
        harness.step();
    }
    harness.step();
    let reset = |control| Change::Reset {
        tool: "colour_balance",
        control,
    };
    assert_eq!(
        harness.state().changes,
        [
            Change::Wheel {
                tool: "colour_balance",
                wheel: 3
            },
            Change::Step(vec![
                reset("highlights_luminance"),
                reset("highlights_hue"),
                reset("highlights_chroma"),
            ]),
        ]
    );
}
