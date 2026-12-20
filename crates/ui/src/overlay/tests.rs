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

/// A frame's handles: each corner's angle runs along its two edges inward from the
/// corner, each edge's bar along its edge about its middle, and on a frame smaller
/// than two arms they reach its middle and no further.
#[test]
fn a_frame_s_handles_lie_on_its_corners_and_edges() {
    use super::Grip;
    let frame = Rect::from_min_max(pos2(10.0, 20.0), pos2(110.0, 80.0));
    assert_eq!(
        Grip::TopLeft.points(frame, 12.0),
        [pos2(10.0, 32.0), pos2(10.0, 20.0), pos2(22.0, 20.0)]
    );
    assert_eq!(
        Grip::BottomRight.points(frame, 12.0),
        [pos2(110.0, 68.0), pos2(110.0, 80.0), pos2(98.0, 80.0)]
    );
    assert_eq!(
        Grip::Top.points(frame, 12.0),
        [pos2(48.0, 20.0), pos2(72.0, 20.0)]
    );
    assert_eq!(
        Grip::Left.points(frame, 12.0),
        [pos2(10.0, 38.0), pos2(10.0, 62.0)]
    );
    let small = Rect::from_min_max(pos2(0.0, 0.0), pos2(10.0, 16.0));
    assert_eq!(
        Grip::TopRight.points(small, 12.0),
        [pos2(10.0, 8.0), pos2(10.0, 0.0), pos2(5.0, 0.0)]
    );
}

use egui::{Color32, Event, Key, Modifiers, PointerButton, Rect, Shape, pos2, vec2};

use super::{
    Gaps, Labelled, Near, Overlay, Weight, badge_place, centred_place, dashes, label_place,
    outside, snap, square_ends,
};
use crate::theme::contrast;
use crate::{Builtin, Theme};

/// The focus rings on the photo follow the components' (`FocusVisible`): shown at first
/// and after a key, hidden after a press of the pointer.
#[test]
fn a_press_hides_the_rings_on_the_photo_and_a_key_brings_them_back() {
    let ctx = egui::Context::default();
    crate::install(&ctx, Theme::builtin(Builtin::Dark));
    let ring = crate::theme(&ctx).colors.focus_ring;
    let rings = |events: Vec<Event>| {
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| {
            let photo = Rect::from_min_size(pos2(0.0, 0.0), vec2(180.0, 110.0));
            let overlay = Overlay::new(ui.painter(), photo, 1.0);
            let area = Rect::from_min_max(pos2(0.1, 0.2), pos2(0.5, 0.8));
            overlay.focus_rect(area, Weight::Normal);
            overlay.focus_circle(pos2(0.75, 0.5), 16.0, Weight::Normal);
        });
        let count = output
            .shapes
            .iter()
            .filter(|clipped| match &clipped.shape {
                Shape::Rect(rect) => rect.stroke.color == ring,
                Shape::Circle(circle) => circle.stroke.color == ring,
                _ => false,
            })
            .count();
        output.drop_without_applying_deltas();
        count
    };
    assert_eq!(rings(Vec::new()), 2);
    let press = Event::PointerButton {
        pos: pos2(40.0, 40.0),
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    };
    assert_eq!(rings(vec![press]), 0);
    let tab = Event::Key {
        key: Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    assert_eq!(rings(vec![tab]), 2);
}

/// The held handle is drawn after the others, so on a frame of 10 × 16 points, where the
/// Top and Left bars reach the top-left corner, its held look stays on top.
#[test]
fn the_held_handle_is_drawn_over_the_others() {
    let ctx = egui::Context::default();
    crate::install(&ctx, Theme::builtin(Builtin::Dark));
    let held = crate::theme(&ctx).colors.overlay_held;
    let output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let photo = Rect::from_min_size(pos2(0.0, 0.0), vec2(100.0, 160.0));
        let overlay = Overlay::new(ui.painter(), photo, 1.0);
        let frame = Rect::from_min_max(pos2(0.0, 0.0), pos2(0.1, 0.1));
        overlay.grips(frame, Some(super::Grip::TopLeft));
    });
    let last = output.shapes.last().map(|clipped| match &clipped.shape {
        Shape::Path(path) => path.stroke.color.clone(),
        other => panic!("a line, not {other:?}"),
    });
    output.drop_without_applying_deltas();
    assert_eq!(last, Some(egui::epaint::ColorMode::Solid(held)));
}

/// darktable's line reads on any ground (`docs/gui.md`, On-photo overlays): over every
/// grey from black to white, its white stands at least 2:1 from its own black, and the
/// white or the black at least 2:1 from the ground. Their least, 2.4:1 and 2.3:1, are
/// over white and over a grey of 146.
#[test]
fn the_line_reads_over_white_black_and_every_grey_between() {
    for which in Builtin::ALL {
        let c = Theme::builtin(which).colors;
        for v in 0..=255u8 {
            let ground = Color32::from_gray(v);
            let halo = ground.blend(c.overlay_halo);
            let line = halo.blend(c.overlay_line);
            let own = contrast(line, halo);
            let against = contrast(line, ground).max(contrast(halo, ground));
            assert!(own >= 2.0, "{which:?} over {v}: {own:.2}");
            assert!(against >= 2.0, "{which:?} over {v}: {against:.2}");
        }
    }
}

/// The part of the photo shown in the placement tests, and a label 60 by 16 points.
const SHOWN: Rect = Rect {
    min: pos2(0.0, 0.0),
    max: pos2(400.0, 300.0),
};
const LABEL: egui::Vec2 = vec2(60.0, 16.0);
const GAPS: Gaps = Gaps {
    apart: 4.0,
    inside: 6.0,
};

/// An area's label by the area from `min` to `max`, its handles 5 points past it and
/// nothing else round it.
fn by_area(min: egui::Pos2, max: egui::Pos2) -> Rect {
    let near = Near::Area {
        rect: Rect::from_min_max(min, max),
        handle: 5.0,
        clear: 5.0,
    };
    label_place(near, LABEL, SHOWN, GAPS)
}

#[test]
fn an_area_s_label_sits_above_its_top_left_handle() {
    let label = by_area(pos2(100.0, 100.0), pos2(200.0, 200.0));
    // Left with the handle's outer edge; its bottom 4 over the handle's top.
    assert_eq!(label.min, pos2(95.0, 100.0 - 5.0 - 4.0 - 16.0));
    // Focused, 4 over the ring instead.
    let near = Near::Area {
        rect: Rect::from_min_max(pos2(100.0, 100.0), pos2(200.0, 200.0)),
        handle: 5.0,
        clear: 9.0,
    };
    let focused = label_place(near, LABEL, SHOWN, GAPS);
    assert_eq!(focused.max.y, 100.0 - 9.0 - 4.0);
}

#[test]
fn an_area_s_label_goes_below_near_the_top_and_right_aligns_near_the_right() {
    let below = by_area(pos2(100.0, 10.0), pos2(200.0, 100.0));
    assert_eq!(below.min, pos2(95.0, 100.0 + 5.0 + 4.0));
    let right = by_area(pos2(350.0, 100.0), pos2(390.0, 200.0));
    assert_eq!(right.max.x, 395.0);
    assert_eq!(right.max.y, 100.0 - 5.0 - 4.0);
    // Both at the top right corner.
    let both = by_area(pos2(350.0, 10.0), pos2(390.0, 100.0));
    assert_eq!((both.max.x, both.min.y), (395.0, 109.0));
}

#[test]
fn an_area_s_label_goes_inside_its_corner_where_nothing_else_fits() {
    // As tall as the part shown: no room above or below.
    let tall = by_area(pos2(100.0, 10.0), pos2(200.0, 290.0));
    assert_eq!(tall.min, pos2(100.0 + 5.0 + 6.0, 10.0 + 5.0 + 6.0));
    // As wide: no room left-aligned or right-aligned.
    let wide = by_area(pos2(2.0, 100.0), pos2(398.0, 200.0));
    assert_eq!(wide.min, pos2(2.0 + 11.0, 100.0 + 11.0));
    // A zoomed area's corner past the part shown: the label inside its edge.
    let zoomed = by_area(pos2(-100.0, -100.0), pos2(300.0, 290.0));
    assert_eq!(zoomed.min, pos2(0.0, 0.0));
}

#[test]
fn a_point_s_label_sits_past_its_reach_then_flips_left_near_the_edge() {
    let near = |x: f32| Near::Point {
        at: pos2(x, 150.0),
        reach: 16.0,
    };
    let right = label_place(near(100.0), LABEL, SHOWN, GAPS);
    assert_eq!(right.min, pos2(100.0 + 16.0 + 4.0, 150.0 - 8.0));
    let left = label_place(near(350.0), LABEL, SHOWN, GAPS);
    assert_eq!(left.max.x, 350.0 - 16.0 - 4.0);
    assert_eq!(left.center().y, 150.0);
    // On the top edge, moved down inside it.
    let top = Near::Point {
        at: pos2(100.0, 0.0),
        reach: 16.0,
    };
    assert_eq!(label_place(top, LABEL, SHOWN, GAPS).min, pos2(120.0, 0.0));
}

#[test]
fn the_badge_sits_below_right_of_the_pointer_and_flips_near_the_edges() {
    let badge = |x, y| badge_place(pos2(x, y), 12.0, 0.0, 12.0, SHOWN);
    assert_eq!(badge(100.0, 100.0).min, pos2(112.0, 112.0));
    assert_eq!(badge(390.0, 100.0).min, pos2(366.0, 112.0));
    assert_eq!(badge(100.0, 290.0).min, pos2(112.0, 266.0));
    assert_eq!(badge(390.0, 290.0).min, pos2(366.0, 266.0));
}

/// A marked badge flips across once its mark, past its square's end edge, would leave the
/// part shown, and down by its square alone, the mark reaching nothing below it.
#[test]
fn a_marked_badge_flips_across_by_its_mark() {
    let right = SHOWN.right();
    let bottom = SHOWN.bottom();
    let badge = |x, y| badge_place(pos2(x, y), 12.0, 2.0, 12.0, SHOWN);
    // Its square fits to the end, its mark not: across; down by its square, as a plain one.
    assert_eq!(badge(right - 25.0, 100.0).min.x, right - 25.0 - 24.0);
    assert_eq!(badge(right - 26.0, 100.0).min.x, right - 26.0 + 12.0);
    assert_eq!(badge(100.0, bottom - 24.0).min.y, bottom - 24.0 + 12.0);
}

/// A label is drawn by its mark only while the mark shows in the part of the photo shown.
#[test]
fn a_mark_s_label_is_not_drawn_while_the_mark_is_out_of_view() {
    let ctx = egui::Context::default();
    crate::install(&ctx, Theme::builtin(Builtin::Dark));
    let mut drawn = Vec::new();
    let output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let photo = Rect::from_min_size(pos2(-400.0, 0.0), vec2(800.0, 300.0));
        let overlay = Overlay::new(ui.painter(), photo, 1.0);
        let shown = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0));
        for area in [
            Rect::from_min_max(pos2(0.1, 0.3), pos2(0.3, 0.6)),
            Rect::from_min_max(pos2(0.6, 0.3), pos2(0.8, 0.6)),
        ] {
            let mark = Labelled::Area {
                area,
                focused: false,
            };
            drawn.push(overlay.mark_label(mark, "Exposure", shown).is_some());
        }
        let point = Labelled::Point(pos2(0.2, 0.5));
        drawn.push(overlay.mark_label(point, "Exposure", shown).is_some());
    });
    output.drop_without_applying_deltas();
    assert_eq!(drawn, [false, true, false]);
}

/// A frame's words sit in its centre, moved inside the part shown, 6 points from its
/// edges, where the centre is near or past one, and drawn only while the frame shows.
#[test]
fn a_frame_s_words_sit_in_its_centre_inside_the_part_shown() {
    let shown = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 300.0));
    let size = vec2(80.0, 30.0);
    let centred = centred_place(pos2(200.0, 150.0), size, shown, 6.0);
    assert_eq!(centred.center(), pos2(200.0, 150.0));
    let past = centred_place(pos2(420.0, -10.0), size, shown, 6.0);
    assert_eq!(past.min, pos2(314.0, 6.0));
    let near = centred_place(pos2(10.0, 290.0), size, shown, 6.0);
    assert_eq!(near.min, pos2(6.0, 264.0));

    let ctx = egui::Context::default();
    crate::install(&ctx, Theme::builtin(Builtin::Dark));
    let mut drawn = Vec::new();
    let output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let photo = Rect::from_min_size(pos2(-400.0, 0.0), vec2(800.0, 300.0));
        let overlay = Overlay::new(ui.painter(), photo, 1.0);
        let lines = ["4179 × 2786 px".to_owned(), "3:2".to_owned()];
        for area in [
            Rect::from_min_max(pos2(0.1, 0.3), pos2(0.3, 0.6)),
            Rect::from_min_max(pos2(0.6, 0.3), pos2(0.8, 0.6)),
        ] {
            drawn.push(overlay.centred_label(area, &lines, shown));
        }
    });
    output.drop_without_applying_deltas();
    assert_eq!(drawn[0], None);
    let words = drawn[1].expect("the frame shows");
    // The frame runs from 80 to 240 across, 90 to 180 down, on screen.
    assert!((words.center().x - 160.0).abs() < 1.0, "{words:?}");
    assert!((words.center().y - 135.0).abs() < 1.0, "{words:?}");
}

#[test]
fn a_line_falls_on_pixel_centres_or_edges_by_its_width() {
    let at = pos2(10.2, 7.9);
    // One pixel wide at 1×: the pixel's centre, as darktable's round(x + 0.5) - 0.5.
    assert_eq!(snap(at, 1.0, 1.0), pos2(10.5, 7.5));
    // Two pixels wide, selected at 1× or normal at 2×: the pixel's edge.
    assert_eq!(snap(at, 2.0, 1.0), pos2(10.0, 8.0));
    assert_eq!(snap(at, 1.0, 2.0), pos2(10.0, 8.0));
}

#[test]
fn an_end_is_square_half_the_width_past_the_point_less_egui_s_feather() {
    // At 1×, egui's feather takes half a pixel of the cap's 1.5 points.
    let ends = square_ends(&[pos2(0.0, 0.0), pos2(10.0, 0.0)], 3.0, 1.0);
    assert_eq!(ends, vec![pos2(-1.0, 0.0), pos2(11.0, 0.0)]);
    let ends = square_ends(&[pos2(0.0, 0.0), pos2(10.0, 0.0)], 3.0, 2.0);
    assert_eq!(ends, vec![pos2(-1.25, 0.0), pos2(11.25, 0.0)]);
}

#[test]
fn a_dash_runs_on_round_a_corner() {
    // A 6-point square dashed 4 on 4: the third dash turns a corner.
    let square = [
        pos2(0.0, 0.0),
        pos2(6.0, 0.0),
        pos2(6.0, 6.0),
        pos2(0.0, 6.0),
    ];
    assert_eq!(
        dashes(&square, true, 4.0, 4.0),
        vec![
            vec![pos2(0.0, 0.0), pos2(4.0, 0.0)],
            vec![pos2(6.0, 2.0), pos2(6.0, 6.0)],
            vec![pos2(2.0, 6.0), pos2(0.0, 6.0), pos2(0.0, 4.0)],
        ]
    );
}

/// The area of the polygon through `points`, by the shoelace.
fn area(points: &[egui::Pos2]) -> f32 {
    let n = points.len();
    let twice: f32 = (0..n)
        .map(|i| {
            let (a, b) = (points[i], points[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    twice.abs() / 2.0
}

/// The pieces outside a crop area cover the photo but the area, each part once: a
/// tilted quad inside the photo, either way round, and one past its edge.
#[test]
fn the_dimmed_pieces_cover_the_photo_outside_the_outline_once() {
    let photo = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0));
    let tilted = [
        pos2(60.0, 40.0),
        pos2(250.0, 60.0),
        pos2(240.0, 170.0),
        pos2(50.0, 150.0),
    ];
    let mut reversed = tilted;
    reversed.reverse();
    for outline in [tilted, reversed] {
        let pieces = outside(photo, &outline);
        let dimmed: f32 = pieces.iter().map(|piece| area(piece)).sum();
        let expected = 300.0 * 200.0 - area(&outline);
        assert!((dimmed - expected).abs() < 0.01, "{dimmed} {expected}");
    }
    // Half past the right-hand edge: only the part inside the photo is kept clear.
    let past = [
        pos2(200.0, 50.0),
        pos2(400.0, 50.0),
        pos2(400.0, 150.0),
        pos2(200.0, 150.0),
    ];
    let dimmed: f32 = outside(photo, &past).iter().map(|p| area(p)).sum();
    assert!(
        (dimmed - (60_000.0 - 100.0 * 100.0)).abs() < 0.01,
        "{dimmed}"
    );
    // No outline keeps nothing, and nor does one of no area, a crop area whose left and
    // right margins met at the photo's edge, or a point: the photo dimmed once.
    assert_eq!(outside(photo, &[]).len(), 1);
    let met = [
        pos2(300.0, 50.0),
        pos2(300.0, 50.0),
        pos2(300.0, 150.0),
        pos2(300.0, 150.0),
    ];
    // The same off the grid, as a crop area's margins times the photo's size give.
    let off = [
        pos2(213.37, 41.13),
        pos2(213.37, 41.13),
        pos2(213.37, 187.91),
        pos2(213.37, 187.91),
    ];
    for outline in [met, off, [pos2(100.0, 100.0); 4]] {
        let dimmed: f32 = outside(photo, &outline).iter().map(|p| area(p)).sum();
        assert!((dimmed - 60_000.0).abs() < 0.01, "{outline:?}: {dimmed}");
    }
}
