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

//! The level grid, through the app's frame (decision 182; `docs/gui.md`, On-photo
//! overlays): over the photo while Rotate and Perspective's Rotation slider is dragged and
//! for as long as Freehand rotation is on, 38 points a cell at any zoom, and the Guides
//! not drawn while it shows.

use apertrust_ui::Mode;
use egui::{PointerButton, Pos2};

use super::*;
use crate::app::cursors::GuidesAt;

const TOOL: &str = "rotate_and_perspective";

/// [`live`] with Rotate and Perspective's section open in the Geometry tab.
fn rotating() -> Harness<'static, Bench> {
    let mut harness = live(OperatingSystem::Nix, Mode::Standard);
    let shell = &mut harness.state_mut().shell;
    shell.choose_tab(GEOMETRY);
    shell.set_section_open(TOOL, true);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The slider labelled `label`, a point on its track a little in from its start.
fn on_track(harness: &Harness<'_, Bench>, label: &str) -> Pos2 {
    let row = harness.get_by_role_and_label(Role::Slider, label).rect();
    egui::pos2(row.center().x, row.center().y)
}

/// The pointer pressed on `label`'s track and moved `by` points along it, still held, each
/// move in a frame of its own.
fn hold_drag(harness: &mut Harness<'_, Bench>, label: &str, by: f32) -> Pos2 {
    let from = on_track(harness, label);
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness.hover_at(from);
    harness.run();
    harness.event(press(from, true));
    harness.run();
    let mut at = from;
    for _ in 0..4 {
        at += egui::vec2(by / 4.0, 0.0);
        harness.event(egui::Event::PointerMoved(at));
        harness.run();
    }
    at
}

/// The pointer let go at `at`.
fn release(harness: &mut Harness<'_, Bench>, at: Pos2) {
    harness.event(egui::Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    harness.run();
}

/// The `SetControl`s of `tool`'s sent since the last look, each control with whether it is
/// done.
fn sets(harness: &mut Harness<'_, Bench>, tool: &str) -> Vec<(String, bool)> {
    (harness.state_mut().take_commands().into_iter())
        .filter_map(|command| {
            let Command::SetControl {
                tool: of,
                control,
                done,
                ..
            } = command
            else {
                return None;
            };
            (of == tool).then_some((control, done))
        })
        .collect()
}

/// The grid's lines the last frame painted: the segments of the theme's
/// `overlay.level_grid_line` width.
fn grid_lines(harness: &Harness<'_, Bench>) -> Vec<[Pos2; 2]> {
    let width = apertrust_ui::theme(&harness.ctx).overlay.level_grid_line;
    (harness.output().shapes.iter())
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke } if stroke.width == width => Some(*points),
            _ => None,
        })
        .collect()
}

/// How many guide lines the last frame painted: the halos of the overlay's secondary line,
/// `overlay.halo` wide, which nothing else is drawn with while no photo mode has marks.
fn guide_lines(harness: &Harness<'_, Bench>) -> usize {
    let width = apertrust_ui::theme(&harness.ctx).overlay.halo;
    (harness.output().shapes.iter())
        .filter(|clipped| match &clipped.shape {
            egui::Shape::Path(path) => path.stroke.width == width,
            egui::Shape::LineSegment { stroke, .. } => stroke.width == width,
            _ => false,
        })
        .count()
}

/// Whether the grid shows, by the app's own question and by what the frame painted, which
/// must agree.
fn shows(harness: &Harness<'_, Bench>) -> bool {
    let asked = harness.state().level_grid();
    let painted = !grid_lines(harness).is_empty();
    assert_eq!(asked, painted, "the query and the frame agree");
    asked
}

/// The x of each vertical line the last frame painted, sorted, and the y of each horizontal.
fn columns_and_rows(harness: &Harness<'_, Bench>) -> (Vec<f32>, Vec<f32>) {
    let (mut columns, mut rows) = (Vec::new(), Vec::new());
    for [a, b] in grid_lines(harness) {
        if a.x == b.x {
            columns.push(a.x);
        } else {
            rows.push(a.y);
        }
    }
    columns.sort_by(f32::total_cmp);
    rows.sort_by(f32::total_cmp);
    (columns, rows)
}

/// The grid shows from the Rotation slider's first change to its release, by the pointer.
#[test]
fn the_grid_shows_during_a_rotation_drag_and_goes_at_the_release() {
    let mut harness = rotating();
    assert!(!shows(&harness));
    let at = hold_drag(&mut harness, "Rotation", 60.0);
    let sent = sets(&mut harness, TOOL);
    assert!(
        !sent.is_empty()
            && sent
                .iter()
                .all(|(control, done)| control == "rotation" && !done)
    );
    assert!(shows(&harness), "while the drag is held");
    release(&mut harness, at);
    assert_eq!(
        sets(&mut harness, TOOL).last().map(|(_, done)| *done),
        Some(true)
    );
    assert!(!shows(&harness), "after the release");
}

/// The popup's drag shows it too, until the popup closes keeping the value or putting it back.
#[test]
fn the_grid_shows_while_the_rotation_popup_follows_the_pointer() {
    for keep in [true, false] {
        let mut harness = rotating();
        let at = on_track(&harness, "Rotation");
        right_click_at(&mut harness, at);
        assert!(!shows(&harness), "a popup that has not moved");
        harness.hover_at(at + egui::vec2(-40.0, 0.0));
        harness.run();
        assert!(shows(&harness), "following the pointer, keep {keep}");
        if keep {
            let to = at + egui::vec2(-40.0, 0.0);
            for pressed in [true, false] {
                harness.event(egui::Event::PointerButton {
                    pos: to,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
        } else {
            harness.key_press(Key::Escape);
        }
        harness.run();
        assert!(!shows(&harness), "closed, keep {keep}");
    }
}

/// The grid shows for as long as Freehand rotation is on, with no drag, and goes as it ends.
#[test]
fn the_grid_shows_while_freehand_rotation_is_on() {
    let mut harness = rotating();
    told_on(&mut harness);
    assert!(shows(&harness));
    harness.run();
    assert!(shows(&harness), "still, a frame on");
    told(&mut harness, None);
    assert!(!shows(&harness));
    // A picker in its place shows none.
    told(&mut harness, Some((SPOT_PICKER, PhotoModeKind::Pick)));
    assert!(!shows(&harness));
}

/// A key step, a typed value and another slider's drag, Rotate and Perspective's own
/// included, show no grid.
#[test]
fn a_key_step_a_typed_value_and_another_slider_s_drag_show_none() {
    let mut harness = rotating();
    let slider = harness.get_by_role_and_label(Role::Slider, "Rotation");
    slider.focus();
    harness.run();
    harness.key_press(Key::ArrowUp);
    harness.run();
    assert_eq!(sets(&mut harness, TOOL), [("rotation".to_owned(), true)]);
    assert!(!shows(&harness), "a key step");
    harness.event(egui::Event::Text("3".to_owned()));
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(sets(&mut harness, TOOL), [("rotation".to_owned(), true)]);
    assert!(!shows(&harness), "a typed value");
    // Its other sliders, in Manual perspective, closed at first.
    harness
        .get_by_role_and_label(Role::Button, "Manual perspective")
        .click();
    harness.run();
    for other in ["Shear", "Lens shift (vertical)"] {
        let at = hold_drag(&mut harness, other, 40.0);
        let sent = sets(&mut harness, TOOL);
        assert!(
            !sent.is_empty() && sent.iter().all(|(_, done)| !done),
            "{other}: {sent:?}"
        );
        assert!(!shows(&harness), "{other}'s drag");
        release(&mut harness, at);
        sets(&mut harness, TOOL);
        assert!(!shows(&harness), "{other}'s release");
    }
}

/// A cell is 38 points a side at Fit, at 100 % and at Small, in windows of two sizes, at
/// one pixel to the point and two, and one line in each direction runs through the photo
/// area's middle, which at Fit in the first window is [`photo_rect`]'s.
#[test]
fn a_cell_is_38_points_at_any_zoom_size_and_density() {
    let pitch = apertrust_ui::theme(&live(OperatingSystem::Nix, Mode::Standard).ctx)
        .overlay
        .level_grid_pitch;
    assert_eq!(pitch, 38.0);
    for (size, scale) in [
        (egui::vec2(1200.0, 600.0), 1.0),
        (egui::vec2(1000.0, 800.0), 1.0),
        (egui::vec2(1000.0, 800.0), 2.0),
    ] {
        let settings = Settings::default();
        let mut harness = bench_in(OperatingSystem::Nix, &settings, size, scale);
        harness.state().open_sized(EXTENT);
        harness.state().frame_shown(EXTENT);
        harness.run();
        told_on(&mut harness);
        for zoomed in [
            zoom::Scale::Fit,
            zoom::Scale::Factor(1.0),
            zoom::Scale::Small,
        ] {
            harness.state_mut().shell.zoom.zoomed = zoomed_to(zoomed, [0.5, 0.5]);
            harness.run();
            let (columns, rows) = columns_and_rows(&harness);
            let case = format!("{size:?} at {scale}, {zoomed:?}: {columns:?} {rows:?}");
            assert!(columns.len() > 3 && rows.len() > 3, "{case}");
            for along in [&columns, &rows] {
                for pair in along.windows(2) {
                    assert!((pair[1] - pair[0] - pitch).abs() < 0.01, "{case}");
                }
            }
            if size.x == 1200.0 && zoomed == zoom::Scale::Fit {
                let middle = photo_rect().center();
                let through = |along: &[f32], at: f32| along.iter().any(|v| (v - at).abs() < 0.5);
                assert!(through(&columns, middle.x), "{case}: {middle:?}");
                assert!(through(&rows, middle.y), "{case}: {middle:?}");
            }
        }
    }
}

/// The Guides are drawn with no grid, and not while it shows, for either cause, and are
/// drawn again once it goes.
#[test]
fn the_guides_are_not_drawn_while_the_grid_shows() {
    let mut harness = rotating();
    harness.state_mut().shell.guides = true;
    harness.run();
    assert_eq!(harness.state().guides_drawn(), Some(GuidesAt::Photo));
    let drawn = guide_lines(&harness);
    assert!(drawn > 0);
    assert!(!shows(&harness));
    // Freehand rotation on.
    told_on(&mut harness);
    assert!(shows(&harness));
    assert_eq!(harness.state().guides_drawn(), None);
    assert_eq!(guide_lines(&harness), 0);
    told(&mut harness, None);
    assert_eq!(harness.state().guides_drawn(), Some(GuidesAt::Photo));
    assert_eq!(guide_lines(&harness), drawn);
    // Rotation's drag.
    let at = hold_drag(&mut harness, "Rotation", 60.0);
    assert!(shows(&harness));
    assert_eq!(harness.state().guides_drawn(), None);
    assert_eq!(guide_lines(&harness), 0);
    release(&mut harness, at);
    assert_eq!(harness.state().guides_drawn(), Some(GuidesAt::Photo));
    assert_eq!(guide_lines(&harness), drawn);
    // With the Guides off, nothing of either at rest.
    harness.state_mut().shell.guides = false;
    harness.run();
    assert_eq!(harness.state().guides_drawn(), None);
    assert_eq!(guide_lines(&harness), 0);
}
