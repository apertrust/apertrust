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

use super::{Bracket, bracket, hermite};

#[test]
fn the_spline_runs_from_its_second_point_to_its_third() {
    assert_eq!(hermite(Some(7.0), 2.0, 5.0, Some(-3.0), 0.0), 2.0);
    assert_eq!(hermite(Some(7.0), 2.0, 5.0, Some(-3.0), 1.0), 5.0);
}

#[test]
fn the_tangents_are_catmull_rom_s_or_the_chord_where_a_neighbour_is_missing() {
    // Points on a line stay on it either way.
    assert_eq!(hermite(Some(-1.0), 1.0, 3.0, Some(5.0), 0.25), 1.5);
    assert_eq!(hermite(None, 1.0, 3.0, None, 0.5), 2.0);
    // A step: Catmull-Rom's outer tangent (y4 − y2) / 2 is 0.5, the chord y3 − y2 is 1.
    assert_eq!(hermite(Some(0.0), 0.0, 1.0, Some(1.0), 0.5), 0.5);
    assert_eq!(hermite(Some(0.0), 0.0, 1.0, None, 0.5), 0.4375);
    assert_eq!(hermite(None, 0.0, 1.0, Some(1.0), 0.5), 0.5625);
}

fn slots(calibrations: &[f32], focal: f32) -> Option<Bracket<'_, f32>> {
    bracket(calibrations, focal, |&f| f)
}

#[test]
fn the_two_nearest_on_each_side_fill_the_slots_in_any_order() {
    // Slots 1 and 0 hold the nearest and next nearest above, 2 and 3 below.
    let Some(Bracket::Between(spline)) = slots(&[50.0, 10.0, 40.0, 20.0, 30.0, 15.0], 25.0) else {
        panic!("25 lies between calibrations");
    };
    assert_eq!(
        spline.map(|s| s.copied()),
        [Some(40.0), Some(30.0), Some(20.0), Some(15.0)]
    );

    let Some(Bracket::Between(spline)) = slots(&[30.0, 20.0], 25.0) else {
        panic!("25 lies between calibrations");
    };
    assert_eq!(
        spline.map(|s| s.copied()),
        [None, Some(30.0), Some(20.0), None]
    );
}

#[test]
fn a_calibration_at_the_focal_length_or_alone_on_one_side_is_taken() {
    assert!(matches!(
        slots(&[10.0, 20.0, 30.0], 20.0),
        Some(Bracket::Taken(&20.0))
    ));
    assert!(matches!(
        slots(&[10.0, 20.0, 30.0], 35.0),
        Some(Bracket::Taken(&30.0))
    ));
    assert!(matches!(
        slots(&[10.0, 20.0, 30.0], 5.0),
        Some(Bracket::Taken(&10.0))
    ));
    assert!(slots(&[], 5.0).is_none());
}
