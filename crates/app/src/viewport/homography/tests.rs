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

const SQUARE: [[f64; 2]; 4] = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

/// A `width` × `height` rectangle's corners, top left first and clockwise.
fn rectangle(width: f64, height: f64) -> [[f64; 2]; 4] {
    [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]]
}

/// `corners` turned by `degrees` about `about`.
fn turned(corners: [[f64; 2]; 4], degrees: f64, about: [f64; 2]) -> [[f64; 2]; 4] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    corners.map(|[x, y]| {
        let (x, y) = (x - about[0], y - about[1]);
        [about[0] + x * cos - y * sin, about[1] + x * sin + y * cos]
    })
}

fn assert_near(a: [f64; 2], b: [f64; 2], what: &str) {
    assert!(
        (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6,
        "{what}: {a:?} against {b:?}"
    );
}

/// The quads the solve is checked over: each is a map from a 600 × 400 frame.
fn quads() -> Vec<(&'static str, [[f64; 2]; 4])> {
    let frame = rectangle(600.0, 400.0);
    vec![
        ("identity", frame),
        ("a shift", frame.map(|[x, y]| [x + 37.5, y - 12.25])),
        ("a rotation", turned(frame, 7.5, [300.0, 200.0])),
        (
            "a crop margin",
            [
                [-50.0, -20.0],
                [650.0, -20.0],
                [650.0, 420.0],
                [-50.0, 420.0],
            ],
        ),
        (
            "a keystone",
            [[80.0, 0.0], [520.0, 0.0], [600.0, 400.0], [0.0, 400.0]],
        ),
        (
            "a strong perspective",
            [[120.0, 40.0], [480.0, 10.0], [640.0, 390.0], [-30.0, 330.0]],
        ),
    ]
}

#[test]
fn each_of_the_four_points_lands_on_its_own() {
    let frame = rectangle(600.0, 400.0);
    for (name, quad) in quads() {
        let m = homography(frame, quad).expect(name);
        for (from, to) in frame.into_iter().zip(quad) {
            assert_near(apply(&m, from).expect(name), to, name);
        }
    }
}

#[test]
fn a_point_inside_follows_the_projective_map_and_not_an_affine_one() {
    // The frame's centre is where the diagonals cross, which a projective map keeps at
    // the crossing of the image's diagonals: in a keystone it is not the quad's mean.
    let frame = rectangle(600.0, 400.0);
    let quad = [[80.0, 0.0], [520.0, 0.0], [600.0, 400.0], [0.0, 400.0]];
    let m = homography(frame, quad).expect("a keystone");
    let crossing = |[a, b]: [[f64; 2]; 2], [c, d]: [[f64; 2]; 2]| {
        let (r, s) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
        let t = ((c[0] - a[0]) * s[1] - (c[1] - a[1]) * s[0]) / (r[0] * s[1] - r[1] * s[0]);
        [a[0] + t * r[0], a[1] + t * r[1]]
    };
    let diagonals = crossing([quad[0], quad[2]], [quad[1], quad[3]]);
    let centre = apply(&m, [300.0, 200.0]).expect("the centre");
    assert_near(centre, diagonals, "the diagonals' crossing");
    assert!(
        (centre[1] - 200.0).abs() > 1.0,
        "{centre:?} is no affine image: the quad's mean row is 200"
    );
}

#[test]
fn the_unit_square_solve_matches_a_general_pair_of_quads() {
    for (name, from) in quads() {
        for (other, to) in quads() {
            let m = homography(from, to).expect(name);
            for (a, b) in from.into_iter().zip(to) {
                assert_near(apply(&m, a).expect(name), b, &format!("{name} to {other}"));
            }
        }
    }
    let m = homography(SQUARE, SQUARE).expect("identity");
    assert_near(apply(&m, [0.25, 0.75]).unwrap(), [0.25, 0.75], "the square");
}

#[test]
fn the_inverse_undoes_the_map_and_a_product_is_one_map_after_the_other() {
    let frame = rectangle(600.0, 400.0);
    let a = homography(frame, turned(frame, 12.0, [300.0, 200.0])).unwrap();
    let b = homography(
        frame,
        [[120.0, 40.0], [480.0, 10.0], [640.0, 390.0], [-30.0, 330.0]],
    )
    .unwrap();
    let (back, both) = (inverse(&a).unwrap(), multiply(&b, &a));
    for point in [[10.0, 20.0], [300.0, 200.0], [599.0, 399.0]] {
        assert_near(
            apply(&back, apply(&a, point).unwrap()).unwrap(),
            point,
            "inverse",
        );
        let through = apply(&b, apply(&a, point).unwrap()).unwrap();
        assert_near(apply(&both, point).unwrap(), through, "product");
    }
}

#[test]
fn a_map_far_from_the_origin_has_an_inverse() {
    // A translation makes the entries large beside the map's scale, which says nothing of
    // whether it has an inverse.
    let frame = rectangle(2000.0, 1500.0);
    // A zoomed detail at 200 % near the right edge of a photo 100,000 pixels wide: each of
    // its pixels half a pixel of the image.
    let detail = frame.map(|[x, y]| [98_000.0 + x / 2.0, 40_000.0 + y / 2.0]);
    let maps = [
        (
            "10,000 pixels across",
            [[1.0, 0.0, 10_000.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        ),
        (
            "100,000 pixels across and down",
            [
                [1.0, 0.0, 100_000.0],
                [0.0, 1.0, 100_000.0],
                [0.0, 0.0, 1.0],
            ],
        ),
        (
            "a zoomed detail",
            homography(frame, detail).expect("a detail"),
        ),
    ];
    for (name, m) in maps {
        let product = multiply(&inverse(&m).expect(name), &m);
        for (row, entries) in product.iter().enumerate() {
            for (column, entry) in entries.iter().enumerate() {
                let identity = if row == column { 1.0 } else { 0.0 };
                assert!(
                    (entry - identity).abs() < 1e-9,
                    "{name}: {product:?} is not the identity"
                );
            }
        }
    }
}

#[test]
fn the_four_points_of_a_frame_far_from_the_origin_land_on_their_own() {
    let frame = rectangle(600.0, 400.0);
    let far = frame.map(|[x, y]| [x + 1_000_000.0, y + 1_000_000.0]);
    let m = homography(frame, far).expect("a shift of a million pixels");
    for (from, to) in frame.into_iter().zip(far) {
        assert_near(apply(&m, from).expect("a corner"), to, "a far corner");
    }
}

#[test]
fn degenerate_points_give_none() {
    let frame = rectangle(600.0, 400.0);
    // Three on a line, and all four on one.
    let line = [[0.0, 0.0], [100.0, 0.0], [200.0, 0.0], [0.0, 50.0]];
    assert!(homography(frame, line).is_none());
    assert!(homography(line, frame).is_none());
    assert!(homography(frame, [[5.0, 5.0]; 4]).is_none());
    assert!(inverse(&[[1.0, 2.0, 3.0], [2.0, 4.0, 6.0], [0.0, 0.0, 1.0]]).is_none());
}

#[test]
fn a_point_on_the_horizon_has_no_place() {
    let m = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.5, 0.0, -1.0]];
    assert!(apply(&m, [2.0, 7.0]).is_none());
    assert!(apply(&m, [1.0, 7.0]).is_some());
}
