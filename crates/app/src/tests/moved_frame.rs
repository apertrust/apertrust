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

//! A geometry drag's placement of the last frame in the Viewer through the app's real frame
//! (decision 181): the frame is drawn moved at once, black outside the photo's outline and
//! its edge pixels in a sliver it does not reach inside it, a placement naming another
//! frame is ignored, and the exact frame of a later step replaces it, drawn as before. The
//! placement is never a frame: nothing says Rendering… for it. An Adjust photo mode's marks
//! follow the placement's until the fact of its step comes. The drawing's geometry is
//! `viewport`'s and `moved`'s own tests'.

use super::*;
use crate::crop::FRAME;
use crate::testing::tool_panel::{crop, crop_photo};
use apertrust_engine::session::photo_modes::Mark;
use apertrust_engine::view::{Moved, View};
use apertrust_tools::processing::crop::{CROP, on_photo};

const EXTENT: [u32; 2] = [3000, 2000];
const RED: [f32; 4] = [0.8, 0.2, 0.2, 1.0];
const BLUE: [f32; 4] = [0.2, 0.2, 0.8, 1.0];
const BLACK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

/// The pixels of `harness`'s frame, drawn, within an 8-bit step of `colour`, sRGB-encoded as
/// a frame's are: their count and the columns they lie in.
fn painted(harness: &mut Harness<'_, Bench>, colour: [f32; 4]) -> (usize, Option<(u32, u32)>) {
    let drawn = harness.render().expect("drawn");
    let width = drawn.width() as usize;
    let (pixels, _) = drawn.as_raw().as_chunks::<4>();
    let wanted = [0, 1, 2].map(|c| (colour[c] * 255.0).round() as u8);
    let near = |pixel: &[u8; 4]| pixel.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= 1);
    let columns: Vec<u32> = (pixels.iter().enumerate())
        .filter(|(_, pixel)| near(pixel))
        .map(|(at, _)| (at % width) as u32)
        .collect();
    let span = columns.iter().min().zip(columns.iter().max());
    (columns.len(), span.map(|(a, b)| (*a, *b)))
}

/// The placement of the frame numbered `frame` at the step after it that shifts it right by
/// `across` pixels of the photo at full resolution, the photo's outline with it.
fn shifted(frame: u64, across: f64) -> Moved {
    let [w, h] = EXTENT.map(f64::from);
    let corners = [
        [across, 0.0],
        [w + across, 0.0],
        [w + across, h],
        [across, h],
    ];
    Moved {
        through: frame + 1,
        frame,
        extent: EXTENT,
        corners,
        overview: None,
        outline: corners,
        marks: Vec::new(),
    }
}

/// `harness`, drawing a red frame of the photo, and that frame's number.
fn drawn() -> (Harness<'static, Bench>, u64) {
    let mut harness = bench_drawing_the_photo(egui::vec2(1000.0, 600.0), 1.0);
    harness.state().open_sized(EXTENT);
    harness.state().frame_drawn(EXTENT, |_, _| RED);
    harness.run();
    let through = harness
        .state()
        .mirror
        .frame
        .as_ref()
        .expect("a frame")
        .through;
    (harness, through)
}

#[test]
fn a_placement_draws_the_last_frame_moved_and_black_outside_the_photo_where_it_does_not_reach() {
    let (mut harness, through) = drawn();
    let (whole, span) = painted(&mut harness, RED);
    let (first, last) = span.expect("the photo");
    assert!(whole > 100_000, "the photo drawn: {whole} pixels");
    let (unmoved, _) = painted(&mut harness, BLACK);
    // Half of the photo's width to the right, its outline with it: the right half of the
    // photo area shows it, the left half black, as the exact frame has it, not the surround.
    harness
        .state()
        .queue(Event::Moved(shifted(through, 1500.0)));
    harness.run();
    let (moved, span) = painted(&mut harness, RED);
    let (from, to) = span.expect("the moved frame");
    let middle = (first + last) / 2;
    assert!(
        from >= middle - 2 && to <= last,
        "columns {from} to {to} of {first} to {last}"
    );
    assert!(
        (moved as f64 - whole as f64 / 2.0).abs() < whole as f64 * 0.03,
        "{moved} of {whole} pixels: half of the photo"
    );
    let (black, span) = painted(&mut harness, BLACK);
    let black = black - unmoved;
    assert!(
        (black as f64 - whole as f64 / 2.0).abs() < whole as f64 * 0.03,
        "{black} of {whole} pixels more black: the other half, at {span:?}"
    );
    let surround = apertrust_ui::theme(&harness.ctx).colors.photo_surround;
    let left = pixel(&mut harness, first + (middle - first) / 2);
    assert_eq!(left[..3], [0, 0, 0], "black, not the surround {surround:?}");
    // It is the frame shown, moved: no new frame, and nothing says Rendering….
    let frame = harness
        .state()
        .mirror
        .frame
        .as_ref()
        .expect("a frame")
        .through;
    assert_eq!(frame, through);
    assert!(harness.query_by_label("Rendering…").is_none());
}

/// `harness`'s frame, drawn, its pixels from `first` to `last` on every row.
fn columns(harness: &mut Harness<'_, Bench>, (first, last): (u32, u32)) -> Vec<[u8; 4]> {
    let drawn = harness.render().expect("drawn");
    (0..drawn.height())
        .flat_map(|row| (first..=last).map(move |column| (column, row)))
        .map(|(column, row)| drawn.get_pixel(column, row).0)
        .collect()
}

#[test]
fn a_sliver_the_moved_frame_does_not_reach_inside_the_photo_takes_its_edge_pixels() {
    // The frame red, but for its left column, green.
    let mut harness = bench_drawing_the_photo(egui::vec2(1000.0, 600.0), 1.0);
    harness.state().open_sized(EXTENT);
    let edged = |x: u32, _: u32| if x == 0 { GREEN } else { RED };
    harness.state().frame_drawn(EXTENT, edged);
    harness.run();
    let through = harness
        .state()
        .mirror
        .frame
        .as_ref()
        .expect("a frame")
        .through;
    let (whole, span) = painted(&mut harness, RED);
    let (first, last) = span.expect("the photo");
    let (unmoved, _) = painted(&mut harness, BLACK);
    // The frame moved a quarter of the photo to the right, the photo's outline the whole
    // output, as a crop reaching where the frame was cut: the quarter on the left is the
    // frame's left edge, green, never black nor the surround.
    let moved = Moved {
        outline: shifted(through, 0.0).corners,
        ..shifted(through, 750.0)
    };
    harness.state().queue(Event::Moved(moved));
    harness.run();
    let (green, span) = painted(&mut harness, GREEN);
    let (from, to) = span.expect("the sliver");
    let quarter = first + (last - first) / 4;
    assert!(
        from <= first + 1 && to.abs_diff(quarter) <= 3,
        "green from {from} to {to}, the photo {first} to {last}"
    );
    assert!(
        (green as f64 - whole as f64 / 4.0).abs() < whole as f64 * 0.03,
        "{green} of {whole} pixels green: a quarter"
    );
    assert_eq!(painted(&mut harness, BLACK).0, unmoved, "no more black");
    let surround = apertrust_ui::theme(&harness.ctx).colors.photo_surround;
    let left = pixel(&mut harness, first + (quarter - first) / 2);
    assert_ne!(left[..3], surround.to_array()[..3], "not the surround");
}

#[test]
fn a_frame_with_no_placement_draws_as_before_a_moved_one() {
    let (mut harness, through) = drawn();
    let (_, span) = painted(&mut harness, RED);
    let span = span.expect("the photo");
    let before = columns(&mut harness, span);
    harness
        .state()
        .queue(Event::Moved(shifted(through, 1500.0)));
    harness.run();
    assert_ne!(columns(&mut harness, span), before, "the frame moved");
    // The exact frame of the step, the same pixels, at its own place: drawn bit for bit as
    // the frame before the placement.
    harness.state_mut().change_edit();
    harness.state().frame_drawn(EXTENT, |_, _| RED);
    harness.run();
    assert!(columns(&mut harness, span) == before, "drawn as before");
    assert!(
        harness
            .state()
            .mirror
            .frame
            .as_ref()
            .unwrap()
            .moved
            .is_none()
    );
}

#[test]
fn a_placement_that_changes_the_extent_sends_no_view() {
    let (mut harness, through) = drawn();
    harness.state_mut().take_commands();
    // A step of a crop narrowing the photo: the placement gives the step's own extent.
    for (step, width) in [2400u32, 1800, 1200].into_iter().enumerate() {
        let mut moved = shifted(through, 0.0);
        moved.through = through + 1 + step as u64;
        moved.extent = [width, EXTENT[1]];
        harness.state().queue(Event::Moved(moved));
        harness.run();
        let placed = harness.state().mirror.placed().map(|moved| moved.extent);
        assert_eq!(placed, Some([width, EXTENT[1]]), "step {step}");
        let sent = harness.state_mut().take_commands();
        assert!(
            !sent.iter().any(|c| matches!(c, Command::View(_))),
            "step {step}: {sent:?}"
        );
    }
}

#[test]
fn the_values_of_a_step_s_exact_frame_send_the_view_held_again_once() {
    let (mut harness, through) = drawn();
    harness.state_mut().take_commands();
    let views = |sent: Vec<Command>| -> Vec<View> {
        (sent.into_iter())
            .filter_map(|command| {
                let Command::View(view) = command else {
                    return None;
                };
                Some(view)
            })
            .collect()
    };
    for (step, width) in [2400u32, 1800].into_iter().enumerate() {
        let mut moved = shifted(through, 0.0);
        moved.through = through + 1 + step as u64;
        moved.extent = [width, EXTENT[1]];
        harness.state().queue(Event::Moved(moved));
        harness.run();
        assert_eq!(
            views(harness.state_mut().take_commands()),
            [],
            "step {step}"
        );
        // The values of the step's exact frame confirm its extent: the view goes again,
        // once, the view the app holds, here Fit as the session holds it. The session passes
        // over a view equal to the one held as it reads
        // the drag's next steps between a frame's chunks (decision 181), so a repeat per
        // exact frame leaves the drag's placements flowing.
        let values = Values {
            extent: [width, EXTENT[1]],
            ..photo_values(0.0, harness.state().record.count())
        };
        harness.state().queue(Event::Values(values));
        harness.run();
        let sent = views(harness.state_mut().take_commands());
        assert_eq!(sent, [View::default()], "step {step}");
        harness.run();
        assert_eq!(
            views(harness.state_mut().take_commands()),
            [],
            "step {step}"
        );
    }
}

#[test]
fn a_placement_of_another_frame_is_ignored() {
    let (mut harness, through) = drawn();
    let (whole, _) = painted(&mut harness, RED);
    for other in [through + 7, through.saturating_sub(1)] {
        harness.state().queue(Event::Moved(shifted(other, 1500.0)));
        harness.run();
        assert!(
            harness
                .state()
                .mirror
                .frame
                .as_ref()
                .unwrap()
                .moved
                .is_none()
        );
        assert_eq!(
            painted(&mut harness, RED).0,
            whole,
            "placement of frame {other}"
        );
    }
}

#[test]
fn the_exact_frame_of_a_later_step_replaces_the_moved_one() {
    let (mut harness, through) = drawn();
    let (whole, _) = painted(&mut harness, RED);
    harness
        .state()
        .queue(Event::Moved(shifted(through, 1500.0)));
    harness.run();
    assert!(painted(&mut harness, RED).0 < whole * 6 / 10);
    // The step's frame, at its own place: drawn whole, the moved frame gone. Each frame
    // counts the commands sent before it.
    harness.state_mut().change_edit();
    harness.state().frame_drawn(EXTENT, |_, _| BLUE);
    harness.run();
    let frame = harness.state().mirror.frame.as_ref().expect("a frame");
    let (unmoved, next) = (frame.moved.is_none(), frame.through);
    assert!(unmoved && next > through);
    assert!(painted(&mut harness, BLUE).0 > whole * 9 / 10);
    assert_eq!(painted(&mut harness, RED).0, 0);
    // A frame that lands plain is drawn at its own place until a placement of the session's
    // names it, and then where that puts it.
    harness.state_mut().change_edit();
    harness.state().frame_drawn(EXTENT, |_, _| RED);
    harness.run();
    let placed = harness.state().mirror.frame.as_ref().unwrap().through;
    assert!(placed > next);
    harness
        .state()
        .queue(Event::Moved(shifted(placed, -1500.0)));
    harness.run();
    let (left, span) = painted(&mut harness, RED);
    assert!(left < whole * 6 / 10 && span.is_some());
}

/// Crop at 3:2, `left` and `right` % in from its sides and 10 % from the top and bottom.
fn crop_at(left: f32, right: f32) -> [(&'static str, f32); 6] {
    [
        ("aspect_first_term", 3.0),
        ("aspect_second_term", 2.0),
        ("left", left),
        ("right", right),
        ("top", 10.0),
        ("bottom", 10.0),
    ]
}

/// Crop's frame on the photo at `set`, as the session marks it.
fn crop_marks(set: &[(&str, f32)]) -> Vec<Mark> {
    let values = crate::mirror::pending::values(&crop(set));
    on_photo::marks(Some(&values), &crop_photo())
}

/// The session tells Crop's frame on through the first `through` commands, its marks
/// `marks`.
fn told_frame(harness: &mut Harness<'_, Bench>, through: u64, marks: Vec<Mark>) {
    let on = PhotoModeOn {
        mode: FRAME,
        kind: PhotoModeKind::Adjust,
        marks,
        reading: None,
    };
    let on = Some(on);
    harness.state().queue(Event::PhotoMode { through, on });
    harness.run();
}

/// Crop's frame on the screen: its node's box less the 5 points it reaches past it.
fn frame_rect(harness: &Harness<'_, Bench>) -> egui::Rect {
    (harness.get_by_role_and_label(Role::Group, "Crop frame"))
        .rect()
        .shrink(5.0)
}

#[test]
fn a_placement_s_marks_move_crop_s_frame_until_the_fact_of_its_step_comes() {
    let (mut harness, through) = drawn();
    // Crop on at 3:2, 10 % in from each edge, its frame on the photo as the session tells.
    let mut values = Values {
        extent: EXTENT,
        ..photo_values(0.0, through)
    };
    let at = values.tools.iter().position(|tool| tool.tool == CROP);
    values.tools[at.expect("Crop among the tools")] = crop(&crop_at(10.0, 10.0));
    harness.state().queue(Event::Values(values));
    told_frame(&mut harness, through, crop_marks(&crop_at(10.0, 10.0)));
    let before = frame_rect(&harness);
    // The step places the frame where it lies, and Crop's left edge 30 % in: the frame
    // follows the placement's marks.
    let moved = Moved {
        marks: crop_marks(&crop_at(30.0, 10.0)),
        ..shifted(through, 0.0)
    };
    let step = moved.through;
    harness.state().queue(Event::Moved(moved));
    harness.run();
    let placed = frame_rect(&harness);
    assert!(
        placed.left() > before.left() + before.width() * 0.2
            && (placed.right() - before.right()).abs() < 1.0,
        "{placed:?} against {before:?}: the left edge a fifth of the photo further in"
    );
    // The fact of the step: its own marks, as before the placement.
    told_frame(&mut harness, step, crop_marks(&crop_at(10.0, 30.0)));
    let told = frame_rect(&harness);
    assert!(
        (told.left() - before.left()).abs() < 1.0
            && told.right() < before.right() - before.width() * 0.2,
        "{told:?} against {before:?}: the right edge a fifth of the photo further in"
    );
}

const GREEN: [f32; 4] = [0.2, 0.8, 0.2, 1.0];

/// The pixel of `harness`'s frame drawn at the row through the middle of the window and at
/// `column`.
fn pixel(harness: &mut Harness<'_, Bench>, column: u32) -> [u8; 4] {
    let drawn = harness.render().expect("drawn");
    let row = drawn.height() / 2;
    drawn.get_pixel(column, row).0
}

/// Whether `count` is about half of `whole`: the slider's tooltip may cover a part of the
/// photo while it is dragged.
fn half(count: usize, whole: usize) -> bool {
    (count * 20 >= whole * 7) && (count * 20 <= whole * 11)
}

/// Whether `pixel` is nearer the blue frame than the green one.
fn bluer(pixel: [u8; 4]) -> bool {
    pixel[2] > pixel[1]
}

#[test]
fn an_exact_frame_blends_in_lined_up_with_the_moved_one_and_the_copy_follows_the_next_placement() {
    // Each step of the window is 30 ms, so a blend's 100 ms takes several.
    let mut harness = bench_drawing_the_photo_stepping(egui::vec2(1000.0, 600.0), 1.0, 0.03);
    harness
        .ctx
        .global_style_mut(|style| style.animation_time = 0.1);
    harness.state_mut().shell.set_section_open("exposure", true);
    harness.state().open_sized(EXTENT);
    harness.state().frame_drawn(EXTENT, |_, _| RED);
    harness.run();
    let (whole, span) = painted(&mut harness, RED);
    let (first, last) = span.expect("the photo");
    let width = last - first;
    let at = |fraction: f64| first + (f64::from(width) * fraction) as u32;
    assert!(whole > 100_000);
    // A drag of a control: its first step's frame is a cut, and is copied as it is drawn.
    let slider = (harness.get_by_role_and_label(Role::Slider, "Exposure"))
        .rect()
        .center();
    harness.hover_at(slider);
    harness.run();
    harness.event(pointer(slider, true));
    harness.run();
    harness.event(egui::Event::PointerMoved(slider + egui::vec2(40.0, 0.0)));
    harness.run();
    harness.state().frame_drawn(EXTENT, |_, _| BLUE);
    harness.step();
    assert!(painted(&mut harness, BLUE).0 > whole * 9 / 10, "a cut");
    let blue = harness
        .state()
        .mirror
        .frame
        .as_ref()
        .expect("a frame")
        .through;
    // Time passes, and the next step: the session places the blue frame for it, moved right
    // by half of the photo's width.
    for _ in 0..4 {
        harness.step();
    }
    harness.event(egui::Event::PointerMoved(slider + egui::vec2(80.0, 0.0)));
    harness.run();
    let step = harness.state().record.count();
    harness.state().queue(Event::Moved(Moved {
        through: step,
        ..shifted(blue, 1500.0)
    }));
    harness.step();
    let (_, span) = painted(&mut harness, BLUE);
    assert!(
        span.is_some_and(|(from, _)| from >= at(0.5) - 2),
        "the moved frame: {span:?}"
    );
    // The step's exact frame lands at its own place, over the moved frame, which fades out
    // where it was: the right half, in blue at its full strength, and the green frame under.
    harness.state().frame_drawn(EXTENT, |_, _| GREEN);
    harness.step();
    let green = harness
        .state()
        .mirror
        .frame
        .as_ref()
        .expect("a frame")
        .through;
    assert!(green > blue && green == step);
    let now = harness.ctx.input(|input| input.time);
    assert!(harness.state().blend.outgoing(now).is_some(), "it blends");
    let (count, span) = painted(&mut harness, BLUE);
    assert!(
        span.is_some_and(|(from, _)| from >= at(0.5) - 2),
        "lined up: {span:?}"
    );
    let alpha = harness.state().blend.outgoing(now).map(|out| out.alpha);
    assert!(half(count, whole), "{count} of {whole} at alpha {alpha:?}");
    let (count, span) = painted(&mut harness, GREEN);
    assert!(
        span.is_some_and(|(_, to)| to < at(0.5) + 2),
        "under the left half: {span:?}"
    );
    assert!(half(count, whole), "green {count} of {whole}");
    // The green frame is then placed for the next step, a sixth of the photo to the right.
    // The copy moves with it by the same homography: from 0.5 to two thirds.
    harness.state().queue(Event::Moved(Moved {
        through: step + 1,
        ..shifted(green, 500.0)
    }));
    harness.step();
    let now = harness.ctx.input(|input| input.time);
    assert!(
        harness.state().blend.outgoing(now).is_some(),
        "it still blends"
    );
    let middle = pixel(&mut harness, at(0.58));
    assert!(
        !bluer(middle),
        "green where the copy no longer reaches: {middle:?}"
    );
    let right = pixel(&mut harness, at(0.85));
    assert!(
        bluer(right),
        "the copy, a third of the way across: {right:?}"
    );
    let outside = pixel(&mut harness, at(0.05));
    assert!(
        outside[1] < 100 && outside[2] < 100,
        "outside the photo: {outside:?}"
    );
}

/// A drag of Exposure's slider whose first step's frame, blue, is drawn, and then placed
/// for the next step, moved right by half of the photo's width: the harness, and that step's
/// number.
fn blue_frame_placed() -> (Harness<'static, Bench>, u64) {
    let mut harness = bench_drawing_the_photo_stepping(egui::vec2(1000.0, 600.0), 1.0, 0.03);
    harness
        .ctx
        .global_style_mut(|style| style.animation_time = 0.1);
    harness.state_mut().shell.set_section_open("exposure", true);
    harness.state().open_sized(EXTENT);
    harness.state().frame_drawn(EXTENT, |_, _| RED);
    harness.run();
    let slider = (harness.get_by_role_and_label(Role::Slider, "Exposure"))
        .rect()
        .center();
    harness.hover_at(slider);
    harness.run();
    harness.event(pointer(slider, true));
    harness.run();
    harness.event(egui::Event::PointerMoved(slider + egui::vec2(40.0, 0.0)));
    harness.run();
    harness.state().frame_drawn(EXTENT, |_, _| BLUE);
    harness.step();
    // Rendered, so the copy of the frame is made as its window frame paints.
    assert!(painted(&mut harness, BLUE).0 > 100_000);
    let blue = harness
        .state()
        .mirror
        .frame
        .as_ref()
        .expect("a frame")
        .through;
    for _ in 0..4 {
        harness.step();
    }
    harness.event(egui::Event::PointerMoved(slider + egui::vec2(80.0, 0.0)));
    harness.run();
    let step = harness.state().record.count();
    harness.state().queue(Event::Moved(Moved {
        through: step,
        ..shifted(blue, 1500.0)
    }));
    harness.step();
    assert!(painted(&mut harness, BLUE).0 > 0);
    (harness, step)
}

#[test]
fn a_frame_that_lands_for_a_newer_step_than_the_older_frame_was_placed_for_is_a_cut() {
    // The control: the step's own frame blends in over the moved one.
    let (mut harness, _) = blue_frame_placed();
    harness.state().frame_drawn(EXTENT, |_, _| GREEN);
    harness.step();
    let now = harness.ctx.input(|input| input.time);
    assert!(harness.state().blend.outgoing(now).is_some(), "it blends");
    // The frame of that step landing with its own placement, for a later step the older
    // frame was never placed for: nothing to line the copy up with, a cut.
    let (mut harness, step) = blue_frame_placed();
    harness.state().frame_drawn(EXTENT, |_, _| GREEN);
    let green = harness.state().record.count();
    harness.state().queue(Event::Moved(Moved {
        through: step + 3,
        ..shifted(green, 500.0)
    }));
    harness.step();
    let now = harness.ctx.input(|input| input.time);
    assert!(harness.state().blend.outgoing(now).is_none(), "a cut");
    assert_eq!(
        painted(&mut harness, BLUE).0,
        0,
        "no blue over the green frame"
    );
}
