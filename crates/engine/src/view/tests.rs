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
use crate::pipeline::fit;

fn at(scale: ViewScale, centre: [f32; 2]) -> View {
    View { scale, centre }
}

/// A 3:2 photo of 6000 × 4000 in bounds of 2400 × 1600: fitted at 0.4.
const EXTENT: [u32; 2] = [6000, 4000];
const BOUNDS: (u32, u32) = (2400, 1600);

#[test]
fn fit_places_the_whole_photo_as_pipeline_fit_does() {
    for (extent, bounds) in [
        ([6000, 4000], (2400, 1600)),
        ([6000, 4000], (1000, 1000)),
        ([4000, 6000], (2400, 1600)),
        ([9504, 6336], (2560, 1440)),
        ([9504, 6336], (1311, 977)),
        ([8256, 5504], (3840, 2160)),
        ([7008, 4672], (1, 1)),
        ([84, 62], (40, 40)),
        ([84, 62], (300, 200)),
        ([62, 84], (40, 40)),
        ([1088, 62], (640, 480)),
        ([400, 300], (2400, 1600)),
        ([5, 7000], (1920, 1080)),
    ] {
        for centre in [[0.5, 0.5], [0.0, 1.0], [0.9, 0.1]] {
            let fitted = place(extent, bounds, &at(ViewScale::Fit, centre));
            let (width, height) = fit((extent[0], extent[1]), bounds);
            assert_eq!(fitted.size, [width, height], "{extent:?} in {bounds:?}");
            let scale = fit_scale((extent[0], extent[1]), bounds);
            assert_eq!((fitted.shown, fitted.render), (scale, scale));
            let whole = [0.0, 0.0, f64::from(width), f64::from(height)];
            assert_eq!(fitted.visible, whole, "{extent:?} in {bounds:?}");
            assert_eq!(fitted.centre, [0.5, 0.5]);
        }
    }
}

#[test]
fn small_shows_the_fitted_frame_at_half() {
    let small = place(EXTENT, BOUNDS, &at(ViewScale::Small, [0.0, 0.0]));
    let fitted = place(EXTENT, BOUNDS, &View::default());
    assert_eq!(small.shown, fitted.shown / 2.0);
    assert_eq!(small.render, fitted.render);
    assert_eq!((small.size, small.visible), (fitted.size, fitted.visible));
    assert_eq!(small.centre, [0.5, 0.5]);
}

#[test]
fn fill_takes_the_larger_ratio() {
    // A 3:2 photo in a square panel: its height fills it, the middle of its width shows.
    let filled = place(EXTENT, (1000, 1000), &at(ViewScale::Fill, [0.5, 0.5]));
    assert_eq!(filled.shown, 0.25);
    assert_eq!(filled.render, 0.25);
    assert_eq!(filled.size, [1500, 1000]);
    assert_eq!(filled.visible, [250.0, 0.0, 1000.0, 1000.0]);
    assert_eq!(filled.centre, [0.5, 0.5]);
    // Its centre moves along the width alone.
    let left = place(EXTENT, (1000, 1000), &at(ViewScale::Fill, [0.0, 0.0]));
    assert_eq!(left.visible, [0.0, 0.0, 1000.0, 1000.0]);
    assert!((left.centre[0] - 1.0 / 3.0).abs() < 1e-6);
    assert_eq!(left.centre[1], 0.5);
}

#[test]
fn a_factor_is_clamped_to_fit_and_16() {
    let fitted = place(EXTENT, BOUNDS, &View::default());
    for factor in [0.01, 0.0, -1.0, f32::NAN, f32::INFINITY] {
        let view = at(ViewScale::Factor(factor), [0.5, 0.5]);
        assert_eq!(place(EXTENT, BOUNDS, &view), fitted, "{factor}");
    }
    // Above 16, 16.
    let most = place(EXTENT, BOUNDS, &at(ViewScale::Factor(40.0), [0.5, 0.5]));
    assert_eq!(most.shown, 16.0);
    assert_eq!(
        most,
        place(EXTENT, BOUNDS, &at(ViewScale::Factor(16.0), [0.5, 0.5]))
    );
    // As the session holds them.
    let held = |factor| at(ViewScale::Factor(factor), [0.5, 0.5]).normalized().scale;
    assert_eq!(held(f32::NAN), ViewScale::Fit);
    assert_eq!(held(-1.0), ViewScale::Fit);
    assert_eq!(held(40.0), ViewScale::Factor(16.0));
    assert_eq!(held(0.01), ViewScale::Factor(0.01));
}

#[test]
fn the_centre_is_clamped_at_every_edge_and_corner() {
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    for centre in [[0.0, 0.0], [1.0, 1.0], [0.0, 1.0], [1.0, 0.0]] {
        let placed = place(EXTENT, BOUNDS, &at(ViewScale::Factor(1.0), centre));
        let [x, y, width, height] = placed.visible;
        assert_eq!((width, height), (2400.0, 1600.0));
        // Touching the edges the centre asks for, and inside the photo.
        assert!(close(
            x,
            if centre[0] == 0.0 {
                0.0
            } else {
                6000.0 - width
            }
        ));
        assert!(close(
            y,
            if centre[1] == 0.0 {
                0.0
            } else {
                4000.0 - height
            }
        ));
        assert!(x >= 0.0 && y >= 0.0 && x + width <= 6000.0 && y + height <= 4000.0);
        // The centre as clamped is the visible rectangle's.
        let middle = [(x + width / 2.0) / 6000.0, (y + height / 2.0) / 4000.0];
        for (centre, middle) in placed.centre.into_iter().zip(middle) {
            assert!((f64::from(centre) - middle).abs() < 1e-6);
        }
    }
    // A centre outside the photo, or not a number, as the nearest inside.
    let outside = place(EXTENT, BOUNDS, &at(ViewScale::Factor(1.0), [-3.0, 7.0]));
    let corner = place(EXTENT, BOUNDS, &at(ViewScale::Factor(1.0), [0.0, 1.0]));
    assert_eq!(outside, corner);
    let nan = place(EXTENT, BOUNDS, &at(ViewScale::Factor(1.0), [f32::NAN, 0.5]));
    assert_eq!(nan.centre, [0.5, 0.5]);
}

#[test]
fn above_100_the_render_scale_is_1() {
    for factor in [2.0, 16.0] {
        let placed = place(EXTENT, BOUNDS, &at(ViewScale::Factor(factor), [0.5, 0.5]));
        assert_eq!(placed.render, 1.0);
        assert_eq!(placed.shown, f64::from(factor));
        assert_eq!(placed.size, EXTENT);
        let seen = [2400.0 / f64::from(factor), 1600.0 / f64::from(factor)];
        assert_eq!(placed.visible[2..], seen);
        assert_eq!(
            placed.visible[..2],
            [3000.0 - seen[0] / 2.0, 2000.0 - seen[1] / 2.0]
        );
    }
    // At 100%, one photo pixel per physical pixel; at 50%, rendered at 0.5.
    let full = place(EXTENT, BOUNDS, &at(ViewScale::Factor(1.0), [0.5, 0.5]));
    assert_eq!(
        (full.render, full.visible[2..].to_vec()),
        (1.0, vec![2400.0, 1600.0])
    );
    let half = place(EXTENT, BOUNDS, &at(ViewScale::Factor(0.5), [0.5, 0.5]));
    assert_eq!((half.render, half.size), (0.5, [3000, 2000]));
    assert_eq!(half.visible, [300.0, 200.0, 2400.0, 1600.0]);
}

#[test]
fn a_photo_smaller_than_the_panel_fits_at_1() {
    let extent = [400, 300];
    let fitted = place(extent, BOUNDS, &View::default());
    assert_eq!(
        (fitted.shown, fitted.render, fitted.size),
        (1.0, 1.0, extent)
    );
    assert_eq!(fitted.visible, [0.0, 0.0, 400.0, 300.0]);
    // 100% is Fit; Fill is above 1, its width whole and its height cropped.
    let full = place(extent, BOUNDS, &at(ViewScale::Factor(1.0), [0.2, 0.2]));
    assert_eq!(full, fitted);
    let filled = place(extent, BOUNDS, &at(ViewScale::Fill, [0.5, 0.0]));
    assert_eq!(
        (filled.shown, filled.render, filled.size),
        (6.0, 1.0, extent)
    );
    assert_eq!(filled.visible[..3], [0.0, 0.0, 400.0]);
    assert!((filled.visible[3] - 1600.0 / 6.0).abs() < 1e-9);
    assert_eq!(filled.centre[0], 0.5);
    assert!(filled.centre[1] > 0.0);
}

#[test]
fn a_quarter_turned_extent_swaps_its_sides() {
    let swap = |pair: [f64; 2]| [pair[1], pair[0]];
    for scale in [
        ViewScale::Small,
        ViewScale::Fit,
        ViewScale::Fill,
        ViewScale::Factor(0.5),
        ViewScale::Factor(1.0),
        ViewScale::Factor(3.0),
    ] {
        let level = place([6000, 4000], (2400, 1500), &at(scale, [0.2, 0.9]));
        let turned = place([4000, 6000], (1500, 2400), &at(scale, [0.9, 0.2]));
        assert_eq!((turned.shown, turned.render), (level.shown, level.render));
        assert_eq!(turned.size, [level.size[1], level.size[0]]);
        let [x, y, width, height] = level.visible;
        assert_eq!(turned.visible[..2], swap([x, y]), "{scale:?}");
        assert_eq!(turned.visible[2..], swap([width, height]), "{scale:?}");
        assert_eq!(turned.centre, [level.centre[1], level.centre[0]]);
    }
}

#[test]
fn a_fitted_frame_s_place_is_fit_s() {
    let framed = FramePlace::fitted(EXTENT, BOUNDS);
    assert_eq!(framed.scale, 0.4);
    assert_eq!((framed.origin, framed.extent), ([0, 0], EXTENT));
}

/// The region at 100% of `view` of `extent` in `BOUNDS`, with darktable's margin and no
/// limit.
fn region_of(extent: [u32; 2], view: &View) -> [u32; 4] {
    let placed = zoomed(extent, BOUNDS, view).expect("a detail");
    rendered(&placed, ANTICIPATE_MOVE, u64::MAX).expect("a region")
}

#[test]
fn the_detail_renders_past_fit() {
    let zoom = |scale| zoomed(EXTENT, BOUNDS, &at(scale, [0.5, 0.5]));
    for (scale, render) in [
        (ViewScale::Factor(0.5), 0.5),
        (ViewScale::Factor(1.0), 1.0),
        (ViewScale::Factor(3.0), 1.0),
    ] {
        let placed = zoom(scale).expect("a detail");
        assert_eq!(placed, place(EXTENT, BOUNDS, &at(scale, [0.5, 0.5])));
        assert_eq!(placed.render, render);
    }
    // Fit, Small, and Fill and factors no larger than Fit, at Fit: a photo of the
    // bounds' shape fills them at Fit.
    for scale in [
        ViewScale::Fit,
        ViewScale::Small,
        ViewScale::Fill,
        ViewScale::Factor(0.4),
        ViewScale::Factor(0.3),
    ] {
        assert_eq!(zoom(scale), None, "{scale:?}");
    }
    // A photo the bounds hold at 100% is rendered at 100% by its fitted frame.
    let small = zoomed([400, 300], BOUNDS, &at(ViewScale::Factor(4.0), [0.5, 0.5]));
    assert_eq!(small, None);
    for scale in [1.0, 0.5] {
        let placed = FramePlace::detail(EXTENT, [1536, 1024, 2880, 1920], scale);
        assert_eq!((placed.scale, placed.origin), (scale, [1536, 1024]));
    }
}

#[test]
fn fill_on_a_photo_of_another_shape_shows_its_shorter_side_whole() {
    // A landscape photo in a portrait panel, and a portrait one in a landscape panel:
    // Fill shows the photo's shorter side whole, at 0.6, and crops its longer side,
    // which the centre moves along; the detail renders it, its region holding it.
    for (extent, bounds, shorter) in [
        ([6000, 4000], (1600, 2400), 1),
        ([4000, 6000], (2400, 1600), 0),
    ] {
        let longer = 1 - shorter;
        let view = at(ViewScale::Fill, [0.9, 0.9]);
        let filled = place(extent, bounds, &view);
        assert_eq!((filled.shown, filled.render), (0.6, 0.6));
        assert_eq!(filled.size[shorter], 2400);
        assert_eq!(filled.size[longer], 3600);
        assert_eq!(filled.visible[shorter], 0.0);
        assert_eq!(filled.visible[shorter + 2], 2400.0);
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        assert!(close(filled.visible[longer + 2], 1600.0), "{filled:?}");
        assert!(close(filled.visible[longer], 3600.0 - 1600.0), "{filled:?}");
        assert_eq!(filled.centre[shorter], 0.5);
        assert!(filled.centre[longer] > 0.5);
        assert_eq!(zoomed(extent, bounds, &view), Some(filled));
        let region = rendered(&filled, ANTICIPATE_MOVE, u64::MAX).expect("a region");
        assert!(covers(region, filled.visible), "{region:?}");
        assert_eq!(region[shorter + 2], 2400, "{region:?}");
    }
}

#[test]
fn the_rendered_region_holds_the_visible_one_with_its_margin() {
    // 2400 × 1600 visible at 100%: 2880 × 1920, 1.2 times it, both multiples of 64,
    // its corner the grid's nearest to the centred one's, 1560 and 1040.
    let view = at(ViewScale::Factor(1.0), [0.5, 0.5]);
    let region = region_of(EXTENT, &view);
    assert_eq!(region, [1536, 1024, 2880, 1920]);
    assert!(covers(region, place(EXTENT, BOUNDS, &view).visible));
    // Any centre, and any zoom from 100% on, rendered at 1: 1.2 times the visible size
    // rounded up to the grid, but at least the visible size rounded outward from
    // anywhere, holding the visible rectangle; its corner on the grid where the margin
    // leaves room.
    for factor in [1.0, 1.5, 3.0, 16.0] {
        for centre in [[0.3, 0.6], [0.5137, 0.4821], [0.71, 0.29]] {
            let view = at(ViewScale::Factor(factor), centre);
            let placed = place(EXTENT, BOUNDS, &view);
            let region = region_of(EXTENT, &view);
            let [x, y, width, height] = region;
            let least = |seen: f64| seen.ceil() as u32 + 1;
            let want = |seen: f64| {
                let grown = ((seen * 1.2 - 1e-6) / 64.0).ceil() as u32 * 64;
                grown.max(least(seen))
            };
            let (seen_width, seen_height) = (placed.visible[2], placed.visible[3]);
            let sides = [want(seen_width), want(seen_height)];
            assert_eq!([width, height], sides, "{factor} at {centre:?}");
            assert!(covers(region, placed.visible), "{factor} at {centre:?}");
            if width - least(seen_width) >= 64 {
                assert_eq!(x % 64, 0, "{factor} at {centre:?}");
            }
            if height - least(seen_height) >= 64 {
                assert_eq!(y % 64, 0, "{factor} at {centre:?}");
            }
        }
    }
    // A covering region holds the visible rectangle whole; one a pixel short does not.
    let visible = [10.5, 20.0, 100.0, 50.0];
    assert!(covers([10, 20, 101, 50], visible));
    assert!(!covers([11, 20, 101, 50], visible));
    assert!(!covers([10, 20, 100, 50], visible));
    assert!(!covers([10, 21, 101, 50], visible));
}

#[test]
fn the_rendered_region_moves_inside_the_photo_at_its_edges() {
    let middle = region_of(EXTENT, &at(ViewScale::Factor(1.0), [0.5, 0.5]));
    for centre in [
        [0.0, 0.0],
        [1.0, 1.0],
        [0.0, 1.0],
        [1.0, 0.0],
        [0.0, 0.5],
        [1.0, 0.5],
        [0.5, 0.0],
        [0.5, 1.0],
        [0.25, 0.75],
    ] {
        let view = at(ViewScale::Factor(1.0), centre);
        let region = region_of(EXTENT, &view);
        let [x, y, width, height] = region;
        // The same size everywhere, inside the photo, holding the visible rectangle.
        assert_eq!([width, height], [middle[2], middle[3]], "{centre:?}");
        assert!(x + width <= 6000 && y + height <= 4000, "{centre:?}");
        assert!(covers(region, place(EXTENT, BOUNDS, &view).visible));
        // At an edge, against it.
        let edge = |at: f32, low: u32, high: u32| {
            if at == 0.0 {
                assert_eq!(low, 0, "{centre:?}");
            } else if at == 1.0 {
                assert_eq!(high, 0, "{centre:?}");
            }
        };
        edge(centre[0], x, 6000 - x - width);
        edge(centre[1], y, 4000 - y - height);
    }
    // The far edges are off the grid, where the photo's sides are.
    let corner = region_of(EXTENT, &at(ViewScale::Factor(1.0), [1.0, 1.0]));
    assert_eq!(corner, [3120, 2080, 2880, 1920]);
    // Across the photo, a fortieth of it at a time, every corner lies on the grid but
    // against the far edge.
    for step in 0..=40 {
        let view = at(ViewScale::Factor(1.0), [step as f32 / 40.0, 0.4]);
        let [x, y, ..] = region_of(EXTENT, &view);
        assert!(x % 64 == 0 || x == 3120, "{x}");
        assert_eq!(y % 64, 0);
    }
}

#[test]
fn the_rendered_region_shrinks_its_margin_to_bind() {
    // 4K bounds on the 7R V's photo, on a GPU that binds 128 MiB: 8 Mi pixels of
    // RGBA `f32`. At 1.2 the region, 4608 × 2624, would take about 11.5 Mi.
    let (extent, bounds) = ([9504, 6336], (3840, 2160));
    let view = at(ViewScale::Factor(1.0), [0.5, 0.5]);
    let placed = zoomed(extent, bounds, &view).expect("a detail");
    let limit = (128 << 20) / 16;
    let margin = rendered(&placed, ANTICIPATE_MOVE, u64::MAX).expect("a region");
    assert_eq!(margin[2..], [4608, 2624]);
    let bound = rendered(&placed, ANTICIPATE_MOVE, limit).expect("a region");
    let [_, _, width, height] = bound;
    assert!(u64::from(width) * u64::from(height) <= limit);
    assert!(width < margin[2] && height < margin[3]);
    assert!(covers(bound, placed.visible));
    // Here, at 1.0: the visible rectangle rounded up to the grid, and wide enough to
    // hold it rounded outward wherever it lies.
    assert_eq!(rendered(&placed, 1.0, limit), Some(bound));
    assert_eq!(bound[2..], [3841, 2176]);
    // Fewer pixels than that, refused.
    assert_eq!(rendered(&placed, ANTICIPATE_MOVE, 3840 * 2160), None);
    // A setting out of its range is taken at the nearer end; one not a number, as the
    // default.
    let unbound = |anticipate| rendered(&placed, anticipate, u64::MAX);
    assert_eq!(unbound(0.5), unbound(1.0));
    assert_eq!(unbound(3.0), unbound(2.0));
    assert_eq!(unbound(f64::NAN), Some(margin));
}

#[test]
fn a_photo_smaller_than_the_region_is_rendered_whole() {
    // 1.2 times 2400 × 1600 is more than the photo: the whole photo.
    let extent = [2600, 1700];
    for centre in [[0.5, 0.5], [0.0, 0.0], [1.0, 0.3]] {
        let view = at(ViewScale::Factor(1.0), centre);
        assert_eq!(region_of(extent, &view), [0, 0, 2600, 1700], "{centre:?}");
    }
    // One side whole, the other with its margin.
    let view = at(ViewScale::Factor(1.0), [0.25, 0.5]);
    assert_eq!(region_of([6000, 1000], &view), [64, 0, 2880, 1000]);
}

/// darktable's eight orientations, by their flip bits.
fn orientations() -> impl Iterator<Item = Orientation> {
    (0..8).map(Orientation::from_bits)
}

/// Points across the photo: its corners, its middle and some between.
const POINTS: [[f32; 2]; 7] = [
    [0.0, 0.0],
    [1.0, 0.0],
    [0.0, 1.0],
    [0.5, 0.5],
    [0.3, 0.7],
    [0.9, 0.1],
    [0.25, 0.6],
];

fn close_at(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5
}

#[test]
fn reoriented_round_trips_through_every_orientation() {
    for from in orientations() {
        for to in orientations() {
            for c in POINTS {
                let there = reoriented(c, from, to);
                let back = reoriented(there, to, from);
                assert!(close_at(back, c), "{from:?} to {to:?}: {c:?} {back:?}");
            }
        }
        // Through itself, nothing moves.
        for c in POINTS {
            assert!(close_at(reoriented(c, from, from), c), "{from:?}");
        }
    }
}

/// A quarter turn clockwise maps (x, y) to (1 − y, x) and a horizontal flip to
/// (1 − x, y); every one of darktable's four buttons, from every orientation, keeps the
/// centre on the scene's point it showed: the unturned image's point under it is the
/// same before and after.
#[test]
fn a_quarter_turn_maps_the_centre_onto_the_same_scene_point() {
    use apertrust_tools::processing::orientation::{ACTIONS, turn};
    let none = Orientation::default();
    let bits = |action| Orientation::from_bits(turn(action, 0).expect("a button"));
    for c in POINTS {
        let [x, y] = c;
        assert!(close_at(
            reoriented(c, none, bits("rotate_90_clockwise")),
            [1.0 - y, x]
        ));
        assert!(close_at(
            reoriented(c, none, bits("rotate_90_anticlockwise")),
            [y, 1.0 - x]
        ));
        let flipped = reoriented(c, none, bits("flip_horizontally"));
        assert!(close_at(flipped, [1.0 - x, y]));
        assert!(close_at(
            reoriented(c, none, bits("flip_vertically")),
            [x, 1.0 - y]
        ));
    }
    for start in 0..8 {
        let from = Orientation::from_bits(start);
        for action in ACTIONS {
            let to = Orientation::from_bits(turn(action, start).expect("a button"));
            for c in POINTS {
                let scene = from.backward(c);
                let mapped = reoriented(c, from, to);
                assert!(close_at(to.backward(mapped), scene), "{from:?} {action}");
            }
        }
    }
}
