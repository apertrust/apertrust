// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2026  Apertrust developers
//
// This library is free software: you can redistribute it and/or modify
// it under the terms of the GNU Lesser General Public License as
// published by the Free Software Foundation, version 3 of the License.
//
// This library is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Lesser General Public License for more details.
//
// You should have received a copy of the GNU Lesser General Public License
// along with this library.  If not, see <http://www.gnu.org/licenses/>.

use super::Projection;

/// Points over and beyond each map's domain, with the domains' edges at `dist`, `2 dist`
/// and `π dist` walked an ulp at a time.
fn points(dist: f32) -> Vec<[f32; 2]> {
    let mut points = Vec::new();
    for i in -40..=40 {
        for j in -40..=40 {
            points.push([i as f32 * dist / 10.0, j as f32 * dist / 10.0]);
        }
    }
    for edge in [
        dist,
        2.0 * dist,
        std::f32::consts::PI * dist,
        std::f32::consts::FRAC_PI_2 * dist,
    ] {
        let mut value = edge;
        for _ in 0..64 {
            value = value.next_down();
        }
        for _ in 0..128 {
            points.extend([
                [value, 0.0],
                [0.0, value],
                [-value, 0.0],
                [value, 1e-5 * dist],
            ]);
            let diagonal = value * std::f32::consts::FRAC_1_SQRT_2;
            points.extend([[diagonal, diagonal], [value, value]]);
            value = value.next_up();
        }
    }
    points
}

#[test]
fn every_projection_says_where_it_leaves_its_domain() {
    let mut outside = 0;
    for dist in [0.7_f32, 1.3, 2.9, 8.7] {
        let inv_dist = (1.0 / f64::from(dist)) as f32;
        for projection in Projection::ALL {
            for point in points(dist) {
                let [x, y] = projection.apply(point, dist, inv_dist);
                let finite = x.is_finite() && y.is_finite();
                assert_eq!(
                    projection.finite(point, dist, inv_dist),
                    finite,
                    "{} at {point:?}, dist {dist}: {x}, {y}",
                    projection.name()
                );
                outside += usize::from(!finite);
            }
        }
    }
    // The edges are reached: some points fall outside.
    assert!(outside > 0);
}
