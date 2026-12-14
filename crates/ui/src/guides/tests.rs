// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2012-2026  darktable developers (ported from src/gui/guides.c)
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

/// The photo the tests draw over: 300 by 200 points, wider than tall.
const SIZE: Vec2 = vec2(300.0, 200.0);

/// Whether `a` and `b` are the same lines, each point within a thousandth of a point.
fn same(a: &[Vec<Pos2>], b: &[Vec<Pos2>]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            a.len() == b.len() && (a.iter().zip(b)).all(|(a, b)| (*a - *b).length() < 1e-3)
        })
}

fn one(guide: Guide, flip: GuideFlip, size: Vec2) -> Vec<Vec<Pos2>> {
    let drawn = lines(guide, flip, size);
    assert_eq!(drawn.len(), 1, "{guide:?}");
    assert_eq!(drawn[0].opacity, 1.0, "{guide:?}");
    drawn.into_iter().next().unwrap().lines
}

fn segments(lines: &[[f32; 4]]) -> Vec<Vec<Pos2>> {
    (lines.iter())
        .map(|&[x0, y0, x1, y1]| line(x0, y0, x1, y1))
        .collect()
}

/// The setting's ids are darktable's names, rules of thirds and no flip its defaults.
#[test]
fn the_options_are_darktable_s_in_its_order_with_its_defaults() {
    let ids: Vec<&str> = Guide::OPTIONS.iter().map(|(_, id)| *id).collect();
    assert_eq!(
        ids,
        [
            "grid",
            "rules-of-thirds",
            "metering",
            "perspective",
            "diagonal-method",
            "harmonious-triangles",
            "golden-sections",
            "golden-spiral",
            "golden-spiral-sections",
            "golden-mean",
        ]
    );
    let order: Vec<Guide> = Guide::OPTIONS.iter().map(|(guide, _)| *guide).collect();
    assert_eq!(order, Guide::ALL);
    assert_eq!(Guide::default(), Guide::RulesOfThirds);
    let flips: Vec<&str> = GuideFlip::OPTIONS.iter().map(|(_, id)| *id).collect();
    assert_eq!(flips, ["none", "horizontally", "vertically", "both"]);
    assert_eq!(GuideFlip::default(), GuideFlip::None);
    let flipped: Vec<Guide> = Guide::ALL.into_iter().filter(|g| g.flips()).collect();
    assert_eq!(
        flipped,
        [
            Guide::HarmoniousTriangles,
            Guide::GoldenSections,
            Guide::GoldenSpiral,
            Guide::GoldenSpiralSections,
            Guide::GoldenMean,
        ]
    );
}

/// Two lines each way at the thirds, never flipped.
#[test]
fn the_rules_of_thirds_are_two_lines_each_way_at_the_thirds() {
    let expected = segments(&[
        [-50.0, -100.0, -50.0, 100.0],
        [50.0, -100.0, 50.0, 100.0],
        [-150.0, -100.0 / 3.0, 150.0, -100.0 / 3.0],
        [-150.0, 100.0 / 3.0, 150.0, 100.0 / 3.0],
    ]);
    for flip in GuideFlip::ALL {
        let drawn = one(Guide::RulesOfThirds, flip, SIZE);
        assert!(same(&drawn, &expected), "{flip:?}: {drawn:?}");
    }
}

/// Sixteen subdivisions each way at 0.3, then four cells each way at 0.5, between the
/// bounds truncated to whole points: a 301 by 201 photo's are ±150 and ±100.
#[test]
fn the_grid_is_its_subdivisions_then_its_cells_within_whole_bounds() {
    let drawn = lines(Guide::Grid, GuideFlip::Both, vec2(301.0, 201.0));
    assert_eq!(drawn.len(), 2);
    assert_eq!((drawn[0].opacity, drawn[1].opacity), (0.3, 0.5));
    assert_eq!(drawn[0].lines.len(), 30);
    let cells = segments(&[
        [-150.0, -50.0, 150.0, -50.0],
        [-150.0, 0.0, 150.0, 0.0],
        [-150.0, 50.0, 150.0, 50.0],
        [-75.0, -100.0, -75.0, 100.0],
        [0.0, -100.0, 0.0, 100.0],
        [75.0, -100.0, 75.0, 100.0],
    ]);
    assert!(same(&drawn[1].lines, &cells), "{:?}", drawn[1].lines);
    // The first subdivision each way, a sixteenth across.
    assert!(same(
        &drawn[0].lines[..1],
        &segments(&[[-150.0, -87.5, 150.0, -87.5]])
    ));
    assert!(same(
        &drawn[0].lines[15..16],
        &segments(&[[-131.25, -100.0, -131.25, 100.0]])
    ));
}

/// The scale's marks: 49 along x a 48th apart, 33 along y a 32nd apart, short (2 % of
/// the shorter side each way), middle, long and the middle lines across, then 16
/// crosses' 32 strokes off the middle lines.
#[test]
fn metering_is_two_scales_and_sixteen_crosses() {
    let drawn = one(Guide::Metering, GuideFlip::None, SIZE);
    assert_eq!(drawn.len(), 49 + 33 + 32);
    let (short, middle, long) = (4.0, 6.0, 9.0);
    // Along x: i = 0 long, 1 short, 4 middle, 12 long, 24 the middle line.
    let x = |i: f32| -150.0 + i * 6.25;
    let along = segments(&[
        [x(0.0), -long, x(0.0), long],
        [x(1.0), -short, x(1.0), short],
        [x(4.0), -middle, x(4.0), middle],
        [x(12.0), -long, x(12.0), long],
        [x(24.0), -100.0, x(24.0), 100.0],
    ]);
    let picked: Vec<Vec<Pos2>> = [0, 1, 4, 12, 24].map(|i| drawn[i].clone()).to_vec();
    assert!(same(&picked, &along), "{picked:?}");
    // Along y: i = 0 middle, C's -4 % 12 not being 0; 1 short; 4 long; 8 middle; 16
    // the middle line.
    let y = |i: f32| -100.0 + i * 6.25;
    let across = segments(&[
        [-middle, y(0.0), middle, y(0.0)],
        [-short, y(1.0), short, y(1.0)],
        [-long, y(4.0), long, y(4.0)],
        [-middle, y(8.0), middle, y(8.0)],
        [-150.0, y(16.0), 150.0, y(16.0)],
    ]);
    let picked: Vec<Vec<Pos2>> = [0, 1, 4, 8, 16].map(|i| drawn[49 + i].clone()).to_vec();
    assert!(same(&picked, &across), "{picked:?}");
    // The first cross, a sixth in each way, its arms half a short mark.
    let cross = segments(&[[-102.0, -200.0 / 3.0, -98.0, -200.0 / 3.0]]);
    assert!(same(&drawn[82..83], &cross), "{:?}", &drawn[82..83]);
}

/// Sixteen rays from the centre, a sixteenth of a turn apart, anticlockwise on screen,
/// each ending at the photo's edge.
#[test]
fn perspective_is_sixteen_rays_to_the_edges() {
    let drawn = one(Guide::Perspective, GuideFlip::Both, SIZE);
    assert_eq!(drawn.len(), 16);
    let ends = [
        (0, [150.0, 0.0]),
        (1, [150.0, -62.132]),
        (2, [100.0, -100.0]),
        (4, [0.0, -100.0]),
        (6, [-100.0, -100.0]),
        (8, [-150.0, 0.0]),
        (12, [0.0, 100.0]),
    ];
    for (i, [x, y]) in ends {
        let expected = line(0.0, 0.0, x, y);
        assert!(same(&drawn[i..=i], &[expected]), "{i}: {:?}", drawn[i]);
    }
}

/// The diagonals of a square at each end of the longer side, wide or tall.
#[test]
fn the_diagonal_method_crosses_a_square_at_each_end() {
    let wide = segments(&[
        [-150.0, -100.0, 50.0, 100.0],
        [-150.0, 100.0, 50.0, -100.0],
        [-50.0, -100.0, 150.0, 100.0],
        [-50.0, 100.0, 150.0, -100.0],
    ]);
    let drawn = one(Guide::DiagonalMethod, GuideFlip::Both, SIZE);
    assert!(same(&drawn, &wide), "{drawn:?}");
    let tall = segments(&[
        [-100.0, -150.0, 100.0, 50.0],
        [-100.0, 50.0, 100.0, -150.0],
        [-100.0, -50.0, 100.0, 150.0],
        [-100.0, 150.0, 100.0, -50.0],
    ]);
    let drawn = one(Guide::DiagonalMethod, GuideFlip::None, vec2(200.0, 300.0));
    assert!(same(&drawn, &tall), "{drawn:?}");
}

/// The diagonal and the two lines meeting it at a right angle, `dst` 133, the whole
/// part of h·cos(atan(w/h)) / cos(atan(h/w)); each flip mirrors them.
#[test]
fn harmonious_triangles_flip_as_asked() {
    let drawn = one(Guide::HarmoniousTriangles, GuideFlip::None, SIZE);
    let expected = segments(&[
        [-150.0, -100.0, 150.0, 100.0],
        [-17.0, -100.0, -150.0, 100.0],
        [150.0, -100.0, 17.0, 100.0],
    ]);
    assert!(same(&drawn, &expected), "{drawn:?}");
    for (flip, (sx, sy)) in [
        (GuideFlip::Horizontally, (-1.0, 1.0)),
        (GuideFlip::Vertically, (1.0, -1.0)),
        (GuideFlip::Both, (-1.0, -1.0)),
    ] {
        let mirrored: Vec<Vec<Pos2>> = (expected.iter())
            .map(|l| l.iter().map(|p| pos2(p.x * sx, p.y * sy)).collect())
            .collect();
        let drawn = one(Guide::HarmoniousTriangles, flip, SIZE);
        assert!(same(&drawn, &mirrored), "{flip:?}: {drawn:?}");
    }
}

/// The golden mean's rectangles as darktable works them out for 300 by 200.
#[test]
fn the_golden_rectangles_are_darktable_s() {
    let expected = [
        [-150.0, -100.0, 185.4102, 200.0],
        [35.4102, -23.6068, 115.5898, 123.6068],
        [78.5616, -100.0, 71.4384, 76.3932],
        [35.4102, -100.0, 43.1514, 47.2136],
        [35.4102, -52.7864, 26.669, 29.1796],
        [62.0792, -41.6408, 16.4824, 18.034],
        [68.3749, -52.7864, 10.1867, 11.1456],
    ];
    for (i, (r, [left, top, width, height])) in golden_rects(SIZE.x, SIZE.y)
        .iter()
        .zip(expected)
        .enumerate()
    {
        let got = [r.left, r.top, r.width, r.height];
        let close = (got.iter().zip([left, top, width, height])).all(|(a, b)| (a - b).abs() < 1e-3);
        assert!(close, "R{}: {got:?}", i + 1);
        assert_eq!((r.right, r.bottom), (r.left + r.width, r.top + r.height));
    }
}

/// Each golden guide's parts: four sections, seven spiral sections, eight arcs, and all
/// of them together; the sections where darktable draws them, the spiral's first arc,
/// from R1's bottom right to the photo's top left, and a flip mirroring them.
#[test]
fn the_golden_guides_draw_their_parts() {
    let count = |guide| one(guide, GuideFlip::None, SIZE).len();
    assert_eq!(count(Guide::GoldenSections), 4);
    assert_eq!(count(Guide::GoldenSpiralSections), 7);
    assert_eq!(count(Guide::GoldenSpiral), 8);
    assert_eq!(count(Guide::GoldenMean), 4 + 7 + 8);
    let sections = one(Guide::GoldenSections, GuideFlip::None, SIZE);
    let expected = segments(&[
        [-150.0, -23.6068, 151.0, -23.6068],
        [-150.0, 23.6068, 151.0, 23.6068],
        [35.4102, -100.0, 35.4102, 100.0],
        [-34.4102, -100.0, -34.4102, 100.0],
    ]);
    assert!(same(&sections, &expected), "{sections:?}");
    let spiral = one(Guide::GoldenSpiral, GuideFlip::None, SIZE);
    let first = &spiral[0];
    assert!(
        (first[0] - pos2(35.4102, 100.0)).length() < 1e-3,
        "{first:?}"
    );
    let last = first[first.len() - 1];
    assert!((last - pos2(-150.0, -100.0)).length() < 1e-3, "{last:?}");
    let flipped = one(Guide::GoldenSections, GuideFlip::Horizontally, SIZE);
    let mirrored: Vec<Vec<Pos2>> = (expected.iter())
        .map(|l| l.iter().map(|p| pos2(-p.x, p.y)).collect())
        .collect();
    assert!(same(&flipped, &mirrored), "{flipped:?}");
}

/// Each golden arc's segments stay within a quarter point of cairo's curve, on a photo
/// fitted at 300 by 200 points and on one 96,000 by 64,000, a 6000 by 4000 photo at
/// 1600%: each segment's middle, the curve's point halfway along its angle, is that
/// close to the chord. A quarter turn takes 32 at least.
#[test]
fn the_golden_arcs_stay_within_a_quarter_point_at_any_size() {
    for size in [SIZE, vec2(96_000.0, 64_000.0)] {
        for (i, ellipse) in spiral_arcs(size.x, size.y).iter().enumerate() {
            let points = arc(ellipse);
            let steps = points.len() - 1;
            let turn = ellipse.to - ellipse.from;
            let least = (turn / FRAC_PI_2 * ARC_STEPS as f32).ceil() as usize;
            assert!(
                steps >= least && steps <= ARC_MOST,
                "{size:?}, {i}: {steps}"
            );
            let error = (0..steps)
                .map(|k| {
                    let mid = ellipse.at(ellipse.from + turn * (k as f32 + 0.5) / steps as f32);
                    let (p, q) = (points[k], points[k + 1]);
                    let along = (q - p).normalized();
                    let off = mid - p;
                    (off - along * off.dot(along)).length()
                })
                .fold(0.0, f32::max);
            // f32's own rounding at 96,000 points is about a hundredth of a point.
            assert!(error <= ARC_ERROR + 0.02, "{size:?}, arc {i}: {error}");
        }
    }
}

/// Nothing over an empty photo.
#[test]
fn an_empty_photo_has_no_guides() {
    for guide in Guide::ALL {
        assert!(lines(guide, GuideFlip::None, Vec2::ZERO).is_empty());
    }
}

/// The guides are drawn at the theme's `overlay.guide_opacity`: the rules of thirds' halo
/// and line each at that fraction of the overlay's alpha, and the grid's at its own 30 %
/// and 50 % of it, within a step of rounding, so the photo shows through.
#[test]
fn the_guides_are_drawn_at_their_opacity() {
    use crate::theme::{Builtin, Theme};

    let ctx = egui::Context::default();
    crate::install(&ctx, Theme::builtin(Builtin::Dark));
    let theme = crate::theme(&ctx);
    let (c, opacity) = (&theme.colors, theme.overlay.guide_opacity);
    for (guide, groups) in [
        (Guide::RulesOfThirds, &[1.0][..]),
        (Guide::Grid, &[0.3, 0.5][..]),
    ] {
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let photo = Rect::from_min_size(pos2(0.0, 0.0), SIZE);
            draw(ui.painter(), photo, guide, GuideFlip::None);
        });
        let mut alphas: Vec<u8> = (output.shapes.iter())
            .map(|clipped| match &clipped.shape {
                egui::Shape::Path(path) => match path.stroke.color {
                    egui::epaint::ColorMode::Solid(colour) => colour.a(),
                    ref other => panic!("a solid line, not {other:?}"),
                },
                other => panic!("a line, not {other:?}"),
            })
            .collect();
        output.drop_without_applying_deltas();
        alphas.sort_unstable();
        alphas.dedup();
        let mut expected: Vec<f32> = (groups.iter())
            .flat_map(|group| [c.overlay_halo.a(), c.overlay_line.a()].map(|a| (a, group)))
            .map(|(alpha, group)| (f32::from(alpha) * opacity * group).round())
            .collect();
        expected.sort_by(f32::total_cmp);
        assert_eq!(alphas.len(), expected.len(), "{guide:?}: {alphas:?}");
        for (alpha, expected) in alphas.iter().zip(&expected) {
            assert!(
                (f32::from(*alpha) - expected).abs() <= 1.0,
                "{guide:?}: {alphas:?} against {expected:?}"
            );
        }
    }
}
