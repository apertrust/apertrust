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

use super::*;
use apertrust_ui::components::percent_label;

fn at(scale: Scale) -> Zoomed {
    Zoomed {
        scale,
        ..Zoomed::FIT
    }
}

/// A photo of 6000 × 4000 in a room of 4800 × 2700, as `docs/gui.md` has it.
const ROOM: Room = Room {
    extent: [6000, 4000],
    bounds: (4800, 2700),
};

#[test]
fn small_is_half_of_fit() {
    // A landscape photo and a portrait one, each in a landscape room.
    for (extent, fit) in [([6000, 4000], 0.4), ([4000, 6000], 1600.0 / 6000.0)] {
        let room = Room {
            extent,
            bounds: (2400, 1600),
        };
        let (scale, _) = room.modes();
        assert_eq!(scale, fit, "{extent:?}");
        let small = room.place(&at(Scale::Small)).shown;
        assert_eq!(small as f32, scale / 2.0, "{extent:?}");
    }
}

#[test]
fn fit_never_enlarges_a_small_photo() {
    let room = Room {
        extent: [800, 600],
        bounds: (2400, 1600),
    };
    assert_eq!(room.modes().0, 1.0);
}

#[test]
fn the_label_names_the_mode() {
    assert_eq!(at(Scale::Small).label(), Zoom::Small);
    assert_eq!(Zoomed::FIT.label(), Zoom::Fit);
    assert_eq!(at(Scale::Fill).label(), Zoom::Fill);
    assert_eq!(at(Scale::Factor(2.0)).label(), Zoom::Percent(200.0));
}

#[test]
fn a_factor_below_fit_reads_fit() {
    // 50% kept while the room grew until Fit is 67.5%: shown at Fit, and said so.
    let kept = at(Scale::Factor(0.5));
    assert_eq!(kept.label_in(Some(&ROOM)), Zoom::Fit);
    assert_eq!(kept.label_in(None), Zoom::Percent(50.0));
    let wide = Room {
        extent: [6000, 4000],
        bounds: (2400, 1600),
    };
    assert_eq!(kept.label_in(Some(&wide)), Zoom::Percent(50.0));
}

#[test]
fn the_label_reads_100_only_at_one_to_one() {
    assert_eq!(percent_label(99.6), 99);
    assert_eq!(percent_label(100.4), 101);
    assert_eq!(percent_label(100.0), 100);
    assert_eq!(percent_label(137.4), 137);
    assert_eq!(percent_label(49.5), 50);
}

#[test]
fn steps_go_in_order_of_scale_not_of_the_list() {
    let (fit, fill) = ROOM.modes();
    assert_eq!((fit, fill), (0.675, 0.8));
    // 50% falls below Fit, which it would show at: no step.
    let scales: Vec<Scale> = steps(fit, fill).into_iter().map(|(s, _)| s).collect();
    assert_eq!(
        scales,
        [
            Scale::Small,
            Scale::Fit,
            Scale::Fill,
            Scale::Factor(1.0),
            Scale::Factor(2.0),
            Scale::Factor(4.0),
            Scale::Factor(8.0),
            Scale::Factor(16.0),
        ]
    );
    // Zoom in from Small: Fit, then Fill, then 100%; each step changes the scale shown.
    let mut zoom = at(Scale::Small);
    let mut shown = ROOM.place(&zoom).shown;
    for next in [Scale::Fit, Scale::Fill, Scale::Factor(1.0)] {
        zoom = zoom.step(ZoomStep::In, &ROOM).expect("a step up");
        assert_eq!(zoom.scale, next);
        let now = ROOM.place(&zoom).shown;
        assert!(now > shown, "{next:?}");
        shown = now;
    }
    // And back down the same way, to Small, below which there is none.
    for next in [Scale::Fill, Scale::Fit, Scale::Small] {
        zoom = zoom.step(ZoomStep::Out, &ROOM).expect("a step down");
        assert_eq!(zoom.scale, next);
    }
    assert_eq!(zoom.step(ZoomStep::Out, &ROOM), None);
    let most = at(Scale::Factor(16.0));
    assert_eq!(most.step(ZoomStep::In, &ROOM), None);
    // Where Fit is under 50%, 50% is a step of its own.
    let wide = Room {
        extent: [6000, 4000],
        bounds: (2400, 1600),
    };
    let (fit, fill) = wide.modes();
    assert_eq!(step(fit, true, fit, fill), Some(Scale::Factor(0.5)));
    // 50% chosen where it falls below Fit is Fit, which it shows.
    let chosen = at(Scale::Small).step(ZoomStep::To(Scale::Factor(0.5)), &ROOM);
    assert_eq!(chosen, Some(Zoomed::FIT));
}

#[test]
fn a_step_starts_from_the_scale_shown() {
    // 50% kept while the room grew until Fit is 67.5%: shown at Fit, so Zoom in goes
    // on to Fill, never to Fit again.
    let kept = at(Scale::Factor(0.5));
    assert_eq!(ROOM.place(&kept).shown, 0.675);
    let up = kept.step(ZoomStep::In, &ROOM).map(|z| z.scale);
    assert_eq!(up, Some(Scale::Fill));
    let down = kept.step(ZoomStep::Out, &ROOM).map(|z| z.scale);
    assert_eq!(down, Some(Scale::Small));
}

#[test]
fn entries_within_one_percent_count_once() {
    // Fit at 50.2% and 50%: one entry, Fit, the earlier in the menu; Fill at 100.5% and
    // 100%: Fill.
    let scales: Vec<Scale> = steps(0.502, 1.005).into_iter().map(|(s, _)| s).collect();
    assert_eq!(
        scales,
        [
            Scale::Small,
            Scale::Fit,
            Scale::Fill,
            Scale::Factor(2.0),
            Scale::Factor(4.0),
            Scale::Factor(8.0),
            Scale::Factor(16.0),
        ]
    );
    // Fill at 100.5% is within half a percent of 100%, so no step from there.
    assert_eq!(step(1.0, true, 0.502, 1.005), Some(Scale::Factor(2.0)));
    assert_eq!(step(1.0, false, 0.502, 1.005), Some(Scale::Fit));
}

#[test]
fn fill_stops_at_1600() {
    let room = Room {
        extent: [100, 100],
        bounds: (2000, 1000),
    };
    let (fit, fill) = room.modes();
    assert_eq!((fit, fill), (1.0, 16.0));
    // Fill and 1600% count once, Fill kept, with nothing above it.
    assert_eq!(steps(fit, fill).last(), Some(&(Scale::Fill, 16.0)));
    assert_eq!(at(Scale::Fill).step(ZoomStep::In, &room), None);
    // The photo centred across, the surround either side, its label still Fill.
    let placed = room.place(&at(Scale::Fill));
    assert_eq!(placed.shown, 16.0);
    assert_eq!(placed.visible[2], f64::from(placed.size[0]));
    assert_eq!(placed.centre[0], 0.5);
    assert_eq!(at(Scale::Fill).label(), Zoom::Fill);
}

#[test]
fn z_toggles_100_and_fit() {
    let off_centre = Zoomed {
        scale: Scale::Fill,
        centre: [0.2, 0.5],
    };
    // 100% at the view's centre, as the room clamps it.
    let hundred = off_centre.step(ZoomStep::Hundred, &ROOM).expect("100%");
    let centre = ROOM.place(&off_centre).centre;
    let expected = Zoomed {
        scale: Scale::Factor(1.0),
        centre,
    };
    assert_eq!(hundred, expected);
    // At 100%, back to Fit, centred.
    assert_eq!(hundred.step(ZoomStep::Hundred, &ROOM), Some(Zoomed::FIT));
    // Even where Fit shows a small photo pixel for pixel, Z chooses 100%.
    let small = Room {
        extent: [800, 600],
        bounds: (2400, 1600),
    };
    let chosen = Zoomed::FIT.step(ZoomStep::Hundred, &small).expect("100%");
    assert_eq!(chosen.scale, Scale::Factor(1.0));
    assert_eq!(chosen.label(), Zoom::Percent(100.0));
}

#[test]
fn fit_and_small_centre_the_photo_and_a_scale_keeps_the_centre() {
    let moved = Zoomed {
        scale: Scale::Factor(2.0),
        centre: [0.3, 0.6],
    };
    assert_eq!(moved.step(ZoomStep::Fit, &ROOM), Some(Zoomed::FIT));
    let small = moved.step(ZoomStep::To(Scale::Small), &ROOM);
    assert_eq!(small, Some(at(Scale::Small)));
    let four = moved.step(ZoomStep::To(Scale::Factor(4.0)), &ROOM);
    assert_eq!(four.map(|z| z.centre), Some([0.3, 0.6]));
}

#[test]
fn a_move_at_fit_does_nothing() {
    let delta = egui::vec2(120.0, -80.0);
    assert_eq!(Zoomed::FIT.panned(delta, &ROOM), Zoomed::FIT);
    assert_eq!(at(Scale::Small).panned(delta, &ROOM), at(Scale::Small));
    // At 100% it moves against the delta, by the delta in photo pixels.
    let hundred = at(Scale::Factor(1.0)).panned(delta, &ROOM);
    let close = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() < 1e-6;
    let expected = [0.5 - 120.0 / 6000.0, 0.5 + 80.0 / 4000.0];
    assert!(close(hundred.centre, expected), "{:?}", hundred.centre);
    // At 200% by half as much of the photo, and never past an edge.
    let two = at(Scale::Factor(2.0)).panned(delta, &ROOM);
    let expected = [0.5 - 60.0 / 6000.0, 0.5 + 40.0 / 4000.0];
    assert!(close(two.centre, expected), "{:?}", two.centre);
    let far = at(Scale::Factor(1.0)).panned(egui::vec2(1e6, 0.0), &ROOM);
    assert!((far.centre[0] - 2400.0 / 6000.0).abs() < 1e-6, "{far:?}");
}

#[test]
fn a_key_moves_the_view_a_share_of_the_part_shown() {
    // At 100% the room shows 4800 of 6000 across and 2700 of 4000 down.
    let hundred = at(Scale::Factor(1.0));
    let placed = ROOM.place(&hundred);
    let [x, y] = panned(&placed, Direction::Left, PAN_STEP);
    assert!((x - (0.5 - 0.2 * 0.8)).abs() < 1e-6 && y == 0.5, "{x} {y}");
    let [x, y] = panned(&placed, Direction::Down, 1.0);
    assert!(x == 0.5 && (y - (0.5 + 0.675)).abs() < 1e-6, "{x} {y}");
    // Kept inside the edges, and at Fit nothing moves.
    let right = hundred.stepped(Direction::Right, 1.0, &ROOM);
    assert!((right.centre[0] - 0.6).abs() < 1e-6, "{right:?}");
    assert_eq!(Zoomed::FIT.stepped(Direction::Up, 1.0, &ROOM), Zoomed::FIT);
}

#[test]
fn a_mark_out_of_view_moves_the_view_just_enough() {
    // At 200% the room shows 0.4 of the width and 0.3375 of the height about the centre.
    let two = at(Scale::Factor(2.0));
    let placed = ROOM.place(&two);
    let inside = egui::Rect::from_min_max(egui::pos2(0.4, 0.4), egui::pos2(0.6, 0.6));
    assert_eq!(revealed(&placed, inside), [0.5, 0.5]);
    // Past the right edge by 0.05, and above the top by 0.01.
    let mark = egui::Rect::from_min_max(egui::pos2(0.6, 0.32), egui::pos2(0.75, 0.4));
    let [x, y] = revealed(&placed, mark);
    let top = 0.5 - 0.3375 / 2.0;
    assert!(
        (x - 0.55).abs() < 1e-5 && (y - (0.5 - (top - 0.32))).abs() < 1e-5,
        "{x} {y}"
    );
    // Larger than the part shown: centred on it.
    let wide = egui::Rect::from_min_max(egui::pos2(0.1, 0.45), egui::pos2(0.7, 0.55));
    assert!((revealed(&placed, wide)[0] - 0.4).abs() < 1e-5);
    // And kept inside the photo's edges.
    let corner = egui::Rect::from_min_max(egui::pos2(0.97, 0.97), egui::pos2(1.02, 1.02));
    let moved = two.revealing(corner, &ROOM);
    let [x, y] = moved.centre;
    assert!(
        (x - 0.8).abs() < 1e-5 && (y - (1.0 - 0.3375 / 2.0)).abs() < 1e-5,
        "{x} {y}"
    );
}

#[test]
fn the_zoom_menu_s_entries_are_steps() {
    let step = |zoom| chosen(ViewerBarAction::Zoom(zoom));
    assert_eq!(step(Zoom::Small), Some(ZoomStep::To(Scale::Small)));
    assert_eq!(step(Zoom::Fit), Some(ZoomStep::Fit));
    assert_eq!(step(Zoom::Fill), Some(ZoomStep::To(Scale::Fill)));
    assert_eq!(step(Zoom::Percent(100.0)), Some(ZoomStep::Hundred));
    assert_eq!(
        step(Zoom::Percent(400.0)),
        Some(ZoomStep::To(Scale::Factor(4.0)))
    );
    assert_eq!(chosen(ViewerBarAction::ZoomIn), Some(ZoomStep::In));
    assert_eq!(chosen(ViewerBarAction::ProofMargin), None);
}

#[test]
fn the_view_names_the_scale_and_the_centre() {
    let zoom = Zoomed {
        scale: Scale::Factor(4.0),
        centre: [0.25, 0.75],
    };
    let view = zoom.view();
    assert_eq!(view.scale, ViewScale::Factor(4.0));
    assert_eq!(view.centre, [0.25, 0.75]);
    assert_eq!(at(Scale::Small).view().scale, ViewScale::Small);
    assert_eq!(Zoomed::FIT.view(), View::default());
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

#[test]
fn a_notch_steps_1_1_under_200_and_2_from_200() {
    let fit = 0.2;
    for (from, up, to) in [
        (0.5, true, 0.55),
        (1.2, true, 1.32),
        (0.5, false, 0.5 / 1.1),
        (2.0, false, 2.0 / 1.1),
        (2.0, true, 4.0),
        (4.0, true, 8.0),
        (8.0, false, 4.0),
        (4.0, false, 2.0),
    ] {
        let stepped = notch(from, up, fit);
        assert!(close(stepped, to), "{from} {up}: {stepped}");
    }
    // At most 1600%, and down from Fit, or from Small below it, nowhere.
    assert_eq!(notch(16.0, true, fit), 16.0);
    assert_eq!(notch(12.0, true, fit), 16.0);
    assert_eq!(notch(fit, false, fit), fit);
    assert_eq!(notch(fit / 2.0, false, fit), fit / 2.0);
    // Up from Small, Fit: gestures never stop below it.
    assert_eq!(notch(fit / 2.0, true, fit), fit);
}

#[test]
fn a_notch_never_passes_fit_100_or_200() {
    let fit = 0.4;
    assert_eq!(notch(0.95, true, fit), 1.0);
    assert_eq!(notch(1.9, true, fit), 2.0);
    assert_eq!(notch(3.0, false, fit), 2.0);
    assert_eq!(notch(1.05, false, fit), 1.0);
    assert_eq!(notch(fit * 1.05, false, fit), fit);
    // From a snap point but for rounding, on past it.
    assert!(close(notch(1.0 - 1e-6, true, fit), 1.1));
}

#[test]
fn a_smooth_zoom_rests_on_a_snap_point_within_4_percent() {
    let fit = 0.4;
    assert_eq!(snapped(1.03, fit), 1.0);
    assert_eq!(snapped(0.97, fit), 1.0);
    assert_eq!(snapped(1.05, fit), 1.05);
    assert_eq!(snapped(2.07, fit), 2.0);
    assert_eq!(snapped(0.41, fit), fit);
    // A gesture moves on past a snap point it rests on: its own scale is unsnapped.
    let now = Instant::now();
    let mut gesture = Gesture::default();
    assert_eq!(gesture.zoom(0.98, 1.0, fit, now), 1.0);
    assert_eq!(gesture.zoom(1.0, 1.04, fit, now), 1.0);
    let on = gesture.zoom(1.0, 1.04, fit, now);
    assert!(close(on, 0.98 * 1.04 * 1.04), "{on}");
    // It ends after a tenth of a second with no zoom, and the next starts where the
    // scale shown is.
    let later = now + Gesture::IDLE + Duration::from_millis(1);
    assert!(close(gesture.zoom(1.5, 1.1, fit, later), 1.65));
    gesture.end();
    assert!(close(gesture.zoom(1.0, 1.1, fit, later), 1.1));
    // A resize that raises Fit above the gesture's scale starts it again from the scale
    // shown: 60% shown at Fit's 80% zooms on from 80%.
    let mut gesture = Gesture::default();
    assert!(close(gesture.zoom(0.6, 1.0, 0.4, now), 0.6));
    assert!(close(gesture.zoom(0.8, 1.05, 0.8, now), 0.84));
}

#[test]
fn gestures_stop_at_fit_and_16() {
    let (fit, now) = (0.4, Instant::now());
    assert_eq!(snapped(0.1, fit), fit);
    assert_eq!(snapped(20.0, fit), 16.0);
    let mut gesture = Gesture::default();
    assert_eq!(gesture.zoom(1.0, 0.1, fit, now), fit);
    // Its own scale stops there too, so zooming back in starts from Fit.
    assert!(close(gesture.zoom(fit, 1.2, fit, now), fit * 1.2));
    assert_eq!(gesture.zoom(fit, 100.0, fit, now), 16.0);
    assert!(close(gesture.zoom(16.0, 0.5, fit, now), 8.0));
    // From Small, out leaves it; in goes to Fit at least.
    let mut gesture = Gesture::default();
    assert_eq!(gesture.zoom(fit / 2.0, 0.9, fit, now), fit / 2.0);
    assert_eq!(gesture.zoom(fit / 2.0, 1.1, fit, now), fit);
}

#[test]
fn the_point_under_the_pointer_stays_still() {
    // A small linear congruential generator: the same values every run.
    let mut seed = 0x2545_f491_u32;
    let mut random = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1u32 << 24) as f32
    };
    let (fit, _) = ROOM.modes();
    let mut kept = 0;
    for _ in 0..1000 {
        let from = fit + random() * (8.0 - fit);
        let to = fit + random() * (16.0 - fit);
        let centre = [random(), random()];
        let zoom = Zoomed {
            scale: Scale::Factor(from),
            centre,
        };
        let before = ROOM.place(&zoom);
        // A point of the photo area: the room, or the photo where it is smaller.
        let area = [0, 1].map(|axis| {
            let side = [ROOM.bounds.0, ROOM.bounds.1][axis] as f32;
            side.min(ROOM.extent[axis] as f32 * from)
        });
        let d = egui::vec2((random() - 0.5) * area[0], (random() - 0.5) * area[1]);
        let photo = ROOM.extent.map(|side| side as f32);
        let point = [0, 1].map(|axis| before.centre[axis] + d[axis] / (photo[axis] * from));
        let zoomed = zoom.about(Scale::Factor(to), d, &ROOM);
        let unclamped = anchored(before.centre, d, ROOM.extent, from, to);
        let after = ROOM.place(&zoomed);
        assert_eq!(after.centre, zoomed.centre);
        for axis in [0, 1] {
            if (after.centre[axis] - unclamped[axis]).abs() > 1e-6 {
                continue;
            }
            let on_screen = (point[axis] - after.centre[axis]) * photo[axis] * to;
            let moved = (on_screen - d[axis]).abs();
            assert!(
                moved < 1.0,
                "{from} → {to} at {d:?}: {moved} on axis {axis}"
            );
            kept += 1;
        }
    }
    // Most anchors are not clamped.
    assert!(kept > 1000, "{kept}");
}

#[test]
fn middle_click_cycles_100_200_fit() {
    assert_eq!(middle_click(0.5), Scale::Factor(1.0));
    assert_eq!(middle_click(1.0), Scale::Factor(2.0));
    assert_eq!(middle_click(1.5), Scale::Factor(2.0));
    assert_eq!(middle_click(2.0), Scale::Fit);
    assert_eq!(middle_click(3.0), Scale::Fit);
}

#[test]
fn a_zoom_that_stops_on_fit_is_fit_and_on_1_is_100() {
    assert_eq!(scale_at(0.4, 0.4), Scale::Fit);
    assert_eq!(scale_at(1.0, 0.4), Scale::Factor(1.0));
    assert_eq!(
        Zoomed::FIT
            .about(Scale::Factor(1.0), egui::Vec2::ZERO, &ROOM)
            .label(),
        Zoom::Percent(100.0)
    );
}

#[test]
fn z_at_a_point_keeps_it_still() {
    // At Fit, 40% of the room's 2400 × 1600, the pointer 600 pixels right of the
    // middle: the photo's point there, 0.5 + 600 / (6000 × 0.4) across, stays under it
    // at 100%.
    let room = Room {
        extent: [6000, 4000],
        bounds: (2400, 1600),
    };
    let d = egui::vec2(600.0, 0.0);
    let hundred = Zoomed::FIT
        .step_about(ZoomStep::Hundred, d, &room)
        .expect("100%");
    let point = 0.5 + 600.0 / (6000.0 * 0.4);
    assert!(
        close(hundred.centre[0] + 600.0 / 6000.0, point),
        "{hundred:?}"
    );
    assert_eq!(hundred.centre[1], 0.5);
}

fn close_at(a: [f32; 2], b: [f32; 2]) -> bool {
    close(a[0], b[0]) && close(a[1], b[1])
}

/// The retained centre turns with what the session reports: a turn reported maps it
/// through the turns not yet applied, so two turns in flight end on the scene's point;
/// the photo's first sight, the same report again and another photo's first sight leave
/// it as it was, never clamped, never mapped.
#[test]
fn a_reported_turn_maps_the_retained_centre() {
    let (none, cw) = (Orientation::default(), Orientation::from_bits(turn_bits(0)));
    let half = Orientation::from_bits(turn_bits(turn_bits(0)));
    let at = |centre| Zoomed {
        scale: Scale::Factor(1.0),
        centre,
    };
    let mut reported = Reported::default();
    // Live: the carried 0.9 stays, though a landscape in 2400 shows 0.2 to 0.8.
    assert!(reported.unseen(2));
    let live = reported.follow(2, none, at([0.9, 0.5]));
    assert_eq!(live, at([0.9, 0.5]));
    assert!(!reported.unseen(2));
    // A quarter turn clockwise: (1 − 0.5, 0.9).
    let turned = reported.follow(2, cw, live);
    assert!(close_at(turned.centre, [0.5, 0.9]), "{turned:?}");
    // The same report again moves nothing; a pan in the portrait, 0.15 to the left, is
    // the person's, then the second turn maps it on: the scene's (0.8, 0.65), at (0.2,
    // 0.35) half round.
    assert_eq!(reported.follow(2, cw, turned), turned);
    let panned = at([0.35, 0.8]);
    let round = reported.follow(2, half, panned);
    assert!(close_at(round.centre, [0.2, 0.35]), "{round:?}");
    // With no pan, the two turns end on 0.2, the portrait between holding (0.5, 0.8).
    let mut reported = Reported::default();
    let live = reported.follow(3, none, at([0.8, 0.5]));
    let between = reported.follow(3, cw, live);
    assert!(close_at(between.centre, [0.5, 0.8]), "{between:?}");
    let round = reported.follow(3, half, between);
    assert!(close_at(round.centre, [0.2, 0.5]), "{round:?}");
    // Another photo, live in another orientation: no turn.
    assert!(reported.unseen(5));
    let other = reported.follow(5, cw, at([0.9, 0.5]));
    assert_eq!(other, at([0.9, 0.5]));
}

/// darktable's clockwise quarter turn from the orientation of `bits`.
fn turn_bits(bits: u8) -> u8 {
    apertrust_tools::processing::orientation::turn("rotate_90_clockwise", bits).expect("a button")
}

/// Orientation turned off leaves its operation out (decision 115): the photo shows
/// unturned, whatever option the tool keeps; on again, as the option says.
#[test]
fn orientation_turned_off_shows_the_photo_unturned() {
    let mut values = crate::testing::mirror::mirror().values.clone();
    let image = ImageContext::full(84, 62);
    let cw = turn_bits(0);
    let state = (values.tools.iter_mut())
        .find(|state| state.tool == orientation::ORIENTATION)
        .unwrap();
    let control = (state.controls.iter_mut())
        .find(|control| control.control == orientation::TRANSFORM)
        .unwrap();
    control.value = ControlValue::Choice(u32::from(cw) + 1);
    state.enabled = true;
    assert_eq!(shown(&values, &image), view::Orientation::from_bits(cw));
    let state = (values.tools.iter_mut())
        .find(|state| state.tool == orientation::ORIENTATION)
        .unwrap();
    state.enabled = false;
    assert_eq!(shown(&values, &image), view::Orientation::default());
}
