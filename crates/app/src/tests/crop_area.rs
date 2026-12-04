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

//! Rotate and perspective's crop area on the photo, through the app's frame (decision 124;
//! `docs/tools/rotate-and-perspective.md`, On the photo): drawn while the tool is on and
//! shown on the photo, moved in Original format by Select's drag and the arrows.

use apertrust_tools::Controls;
use apertrust_tools::processing::rotate_and_perspective::{MARGINS, RotateAndPerspective};

use super::*;

/// The crop area's edges, left, top, right and bottom, as the session reports them.
const EDGES: [f32; 4] = [0.1, 0.2, 0.7, 0.9];
const LARGEST_AREA: u32 = 1;
const ORIGINAL_FORMAT: u32 = 2;
const NAME: &str = "Crop area, Rotate and perspective";

/// A 6000 × 4000 photo's values with Rotate and perspective on at Automatic cropping
/// `cropmode`, its margins [`EDGES`], nothing after it to move its crop area, through the
/// command `through`.
fn cropped(cropmode: u32, through: u64) -> Values {
    let mut values = photo_values(0.0, through);
    values.extent = [6000, 4000];
    with_crop(values, cropmode, EDGES, |at| at)
}

/// `values` with Rotate and perspective on at Automatic cropping `cropmode`, its margins
/// `edges`, left, top, right and bottom, its crop area's corners in the frame where
/// `to_frame` takes a point of its output.
fn with_crop(
    mut values: Values,
    cropmode: u32,
    edges: [f32; 4],
    to_frame: impl Fn([f32; 2]) -> [f32; 2],
) -> Values {
    let state = (values.tools.iter_mut())
        .find(|state| state.tool == "ashift")
        .expect("Rotate and perspective");
    state.enabled = true;
    state.off = false;
    let [cl, ct, cr, cb] = edges;
    for control in &mut state.controls {
        control.value = match control.control {
            "cropmode" => ControlValue::Choice(cropmode),
            "cl" => ControlValue::Number(cl),
            "ct" => ControlValue::Number(ct),
            "cr" => ControlValue::Number(cr),
            "cb" => ControlValue::Number(cb),
            _ => continue,
        };
    }
    state.crop_area = Some([[cl, ct], [cl, cb], [cr, cb], [cr, ct]].map(to_frame));
    values
}

/// The bench with a live 6000 × 4000 photo and its frame at Fit, Rotate and perspective
/// on at Automatic cropping `cropmode` and shown on the photo where `shown`.
fn crop_bench(cropmode: u32, shown: bool) -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state().open_sized([6000, 4000]);
    harness.state().frame_shown([6000, 4000]);
    harness.run();
    if shown {
        let ctx = harness.ctx.clone();
        harness.state_mut().show_on_photo("ashift", &ctx);
        harness.run();
    }
    let through = harness.state().record.count();
    harness
        .state()
        .queue(Event::Values(cropped(cropmode, through)));
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The crop area's node, the photo area it takes its presses in.
fn crop_area(harness: &Harness<'_, Bench>) -> egui::Rect {
    harness.get_by_role_and_label(Role::Group, NAME).rect()
}

/// Where `at`, fractions of the frame, is on the screen, the photo at Fit filling `area`.
fn on_screen(area: egui::Rect, [x, y]: [f32; 2]) -> egui::Pos2 {
    area.min + egui::vec2(x * area.width(), y * area.height())
}

/// The margins sent since the last look, each with its value and whether it is done; and
/// the cancels.
fn sent(harness: &mut Harness<'_, Bench>) -> (Vec<(String, f32, bool)>, usize) {
    let mut margins = Vec::new();
    let mut cancels = 0;
    for command in harness.state_mut().take_commands() {
        match command {
            Command::SetControl {
                tool,
                control,
                value: ControlValue::Number(value),
                done,
            } if tool == "ashift" => margins.push((control, value, done)),
            Command::CancelGesture { tool } if tool == "ashift" => cancels += 1,
            _ => {}
        }
    }
    (margins, cancels)
}

/// A drag of Select's from `from` by `by` points, in three steps, ended by `end`'s events.
fn drag(harness: &mut Harness<'_, Bench>, from: egui::Pos2, by: egui::Vec2, end: Vec<egui::Event>) {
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

/// Shown on the photo with the tool on, the crop area is there, its value its edges; with
/// Show on photo off, or the tool off, it is not.
#[test]
fn the_crop_area_shows_while_the_tool_is_on_and_shown_on_the_photo() {
    let harness = crop_bench(ORIGINAL_FORMAT, true);
    let node = harness.get_by_role_and_label(Role::Group, NAME);
    let value = node.accesskit_node().value();
    assert_eq!(value.as_deref(), Some("from 10%, 20% to 70%, 90%"));

    let harness = crop_bench(ORIGINAL_FORMAT, false);
    assert!(harness.query_by_role_and_label(Role::Group, NAME).is_none());

    let mut harness = crop_bench(ORIGINAL_FORMAT, true);
    let through = harness.state().record.count();
    let mut values = cropped(ORIGINAL_FORMAT, through);
    let state = values
        .tools
        .iter_mut()
        .find(|s| s.tool == "ashift")
        .unwrap();
    state.enabled = false;
    harness.state().queue(Event::Values(values));
    harness.run();
    assert!(harness.query_by_role_and_label(Role::Group, NAME).is_none());
}

/// The area is drawn where the session's corners put it on the photo, at Fit and at 100%,
/// with Orientation's quarter turn after the tool and without: the move pointer shows
/// just inside each corner and not just outside it.
#[test]
fn the_crop_area_is_drawn_where_its_corners_say() {
    use apertrust_tools::processing::orientation::ORIENTATIONS;
    let clockwise = ORIENTATIONS
        .iter()
        .position(|o| *o == "rotate_cw_90")
        .unwrap() as u32;
    // Near the middle, so each corner is in sight at 100% too.
    let edges = [0.48, 0.47, 0.52, 0.53];
    let fit = zoom::Zoomed::FIT;
    let hundred = zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]);
    for turned in [false, true] {
        for zoomed in [fit, hundred] {
            let mut harness = crop_bench(ORIGINAL_FORMAT, true);
            let through = harness.state().record.count();
            let image = harness.state().mirror.photo.image();
            // Orientation's turn of the tool's output into the frame, or none.
            let to_frame: fn([f32; 2]) -> [f32; 2] = if turned {
                |[x, y]| [1.0 - y, x]
            } else {
                |at| at
            };
            let choice = if turned { clockwise } else { 1 };
            let values = oriented(choice, false, through, &image);
            let values = with_crop(values, ORIGINAL_FORMAT, edges, to_frame);
            let extent = values.extent;
            harness.state().queue(Event::Values(values));
            harness.state().frame_shown(extent);
            harness.state_mut().shell.zoom.zoomed = zoomed;
            harness.run();
            let area = crop_area(&harness);
            // The whole photo on the screen: the area at Fit; at 100% a physical pixel a
            // pixel, about the area's middle.
            let whole = if zoomed == fit {
                area
            } else {
                let size = egui::vec2(extent[0] as f32, extent[1] as f32);
                egui::Rect::from_center_size(area.center(), size / harness.ctx.pixels_per_point())
            };
            let [cl, ct, cr, cb] = edges;
            let screen = [[cl, ct], [cl, cb], [cr, cb], [cr, ct]]
                .map(to_frame)
                .map(|[x, y]| whole.min + egui::vec2(x * whole.width(), y * whole.height()));
            let middle = screen
                .iter()
                .fold(egui::Vec2::ZERO, |sum, at| sum + at.to_vec2())
                / 4.0;
            for corner in screen {
                let inward = (middle.to_pos2() - corner).normalized() * 4.0;
                for (at, inside) in [(corner + inward, true), (corner - inward, false)] {
                    frame(&mut harness, [egui::Event::PointerMoved(at)]);
                    let cursor = harness.output().platform_output.cursor_icon;
                    assert_eq!(
                        cursor == egui::CursorIcon::Move,
                        inside,
                        "turned {turned}, {zoomed:?}, at {at:?}: {cursor:?}"
                    );
                }
            }
        }
    }
}

/// In Original format a drag from inside the area moves its centre with the pointer: each
/// step the four margins `crop_adjust` gives there, not done, then the last done once, as
/// one history step.
#[test]
fn a_drag_inside_moves_the_crop_area_in_original_format() {
    let mut harness = crop_bench(ORIGINAL_FORMAT, true);
    let area = crop_area(&harness);
    let centre = [0.4, 0.55];
    let by = egui::vec2(60.0, -30.0);
    let from = on_screen(area, centre);
    drag(&mut harness, from, by, vec![pointer(from + by, false)]);
    let (margins, cancels) = sent(&mut harness);
    assert_eq!(cancels, 0);
    assert_eq!(margins.len() % 4, 0, "{margins:?}");
    assert!(margins.len() >= 8, "{margins:?}");
    let done: Vec<bool> = margins.iter().map(|(.., done)| *done).collect();
    assert_eq!(done.iter().filter(|done| **done).count(), 1, "{margins:?}");
    assert_eq!(done.last(), Some(&true));
    // The last four, the centre moved by the drag, as the tool gives them.
    let mut values = Controls::new();
    let state = cropped(ORIGINAL_FORMAT, 0);
    let state = state.tools.iter().find(|s| s.tool == "ashift").unwrap();
    for control in &state.controls {
        values.set(control.control, control.value.clone());
    }
    let moved = [
        centre[0] + by.x / area.width(),
        centre[1] + by.y / area.height(),
    ];
    let image = harness.state().mirror.photo.image();
    let expected = RotateAndPerspective::crop_at(&values, &image, moved).unwrap();
    for ((control, value, _), id) in margins[margins.len() - 4..].iter().zip(MARGINS) {
        assert_eq!(control, id);
        let theirs = expected.number(id);
        assert!((value - theirs).abs() < 1e-3, "{id}: {value} {theirs}");
    }
}

/// A drag from outside the area moves nothing, nor does one in Largest area, darktable's
/// area moving in Original format alone.
#[test]
fn a_drag_outside_or_in_largest_area_moves_nothing() {
    let by = egui::vec2(60.0, 0.0);
    let mut harness = crop_bench(ORIGINAL_FORMAT, true);
    let from = on_screen(crop_area(&harness), [0.05, 0.05]);
    drag(&mut harness, from, by, vec![pointer(from + by, false)]);
    assert_eq!(sent(&mut harness), (Vec::new(), 0));

    let mut harness = crop_bench(LARGEST_AREA, true);
    let from = on_screen(crop_area(&harness), [0.4, 0.55]);
    drag(&mut harness, from, by, vec![pointer(from + by, false)]);
    assert_eq!(sent(&mut harness), (Vec::new(), 0));
}

/// Esc during a drag gives it up: the session puts the tool back (`CancelGesture`), and
/// the release completes nothing.
#[test]
fn esc_gives_a_drag_up() {
    let mut harness = crop_bench(ORIGINAL_FORMAT, true);
    let from = on_screen(crop_area(&harness), [0.4, 0.55]);
    let by = egui::vec2(60.0, 0.0);
    let esc = egui::Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    drag(&mut harness, from, by, vec![esc]);
    frame(&mut harness, [pointer(from + by, false)]);
    harness.run();
    let (margins, cancels) = sent(&mut harness);
    assert_eq!(cancels, 1);
    assert!(margins.iter().all(|(.., done)| !done), "{margins:?}");
}

/// A held during a drag gives it up, as Select stops taking the press: the session puts
/// the tool back (`CancelGesture`), and the release completes nothing, no history step.
#[test]
fn a_held_gives_a_drag_up() {
    let mut harness = crop_bench(ORIGINAL_FORMAT, true);
    let from = on_screen(crop_area(&harness), [0.4, 0.55]);
    let by = egui::vec2(60.0, 0.0);
    drag(&mut harness, from, by, Vec::new());
    harness.key_down(Key::A);
    harness.run();
    frame(&mut harness, [pointer(from + by, false)]);
    harness.key_up(Key::A);
    harness.run();
    let (margins, cancels) = sent(&mut harness);
    assert!(!margins.is_empty(), "the drag moved the area");
    assert_eq!(cancels, 1);
    assert!(margins.iter().all(|(.., done)| !done), "{margins:?}");
}

/// The centre of the area the last four margins of `margins` give, fractions of the
/// tool's output.
fn centre_of(margins: &[(String, f32, bool)]) -> [f32; 2] {
    let edge = |id: &str| {
        let found = margins.iter().rev().find(|(control, ..)| control == id);
        found.map(|(_, value, _)| *value).expect(id)
    };
    [
        (edge("cl") + edge("cr")) / 2.0,
        (edge("ct") + edge("cb")) / 2.0,
    ]
}

/// After a drag the area has the focus: Left moves its centre left a screen pixel, then
/// Shift+Left ten, each the four margins with the last done.
#[test]
fn the_arrows_move_the_focused_crop_area() {
    let mut harness = crop_bench(ORIGINAL_FORMAT, true);
    let area = crop_area(&harness);
    let from = on_screen(area, [0.4, 0.55]);
    let by = egui::vec2(30.0, 0.0);
    drag(&mut harness, from, by, vec![pointer(from + by, false)]);
    let (margins, _) = sent(&mut harness);
    let mut centre = centre_of(&margins);
    // A screen pixel, as a fraction of the photo at Fit across.
    let pixel = 1.0 / harness.ctx.pixels_per_point() / area.width();
    for (modifiers, pixels) in [(Modifiers::NONE, 1.0), (Modifiers::SHIFT, 10.0)] {
        harness.key_press_modifiers(modifiers, Key::ArrowLeft);
        harness.run();
        let (margins, _) = sent(&mut harness);
        let done: Vec<bool> = margins.iter().map(|(.., done)| *done).collect();
        assert_eq!(done, [false, false, false, true], "{modifiers:?}");
        let moved = centre_of(&margins);
        let left = centre[0] - moved[0];
        assert!(
            (left - pixels * pixel).abs() < 1e-4,
            "{modifiers:?}: {left}"
        );
        assert!(
            (moved[1] - centre[1]).abs() < 1e-4,
            "{modifiers:?}: {moved:?}"
        );
        centre = moved;
    }
}
