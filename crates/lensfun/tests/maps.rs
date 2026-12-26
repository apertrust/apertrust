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

//! Every map's arithmetic for one point, held to lensfun 0.3.4's own functions called on a
//! table of points: `fixtures/maps.txt`, written by the development-only helper
//! `tools/lensfun-dump/` (`docs/ports/lens-lensfun.md`, The models). The twenty projections
//! at three focal lengths, on a grid, at lensfun's stand-ins and at each map's edges;
//! distortion and its inverse for each model, TCA and its inverse, the scale and
//! vignetting's multiplier, at moderate and strong terms.
//!
//! A point must be finite where lensfun's is, NaN where it is NaN and the same infinity,
//! and [`Projection::finite`] must say which. A finite point must be lensfun's within what
//! f32 arithmetic allows: clang fuses multiply-adds on arm64, so a sum of squares, say,
//! rounds once in lensfun and twice in the port, which moves an intermediate by an ulp.
//! The tolerance is therefore the map's own sensitivity at the point: how far the port's
//! result moves when the point moves by up to two ulps, plus 4 ε of the result. An ulp is
//! the point's, of its larger coordinate, not each coordinate's own: a map rounds `x² + y²`
//! or an angle at the scale of the whole point, so a coordinate at or near 0 carries noise
//! of an ε of the other, and the platform's libm leaves different noise there (glibc's and
//! Apple's differ by 1.7·10⁻⁷ on the orthographic projection's latitude at `[-2.1, 0]`).

mod common;

use apertrust_lensfun::{ColourMap, CoordMap, Projection, SubpixelMap};
use common::{float, lines};

/// A map of the fixture, by lensfun's name for its function and its data.
enum Map {
    Coord(CoordMap),
    Subpixel(SubpixelMap),
    Colour(ColourMap),
}

fn map(name: &str, data: &[f32]) -> Map {
    if let Some(projection) = Projection::ALL.into_iter().find(|p| p.name() == name) {
        return Map::Coord(CoordMap::Geometry {
            projection,
            dist: data[0],
            inv_dist: data[1],
        });
    }
    let terms6 = || -> [f32; 6] { data.try_into().unwrap() };
    match name {
        "ModifyCoord_Scale" => Map::Coord(CoordMap::Scale { factor: data[0] }),
        "ModifyCoord_Dist_Poly3" => Map::Coord(CoordMap::DistPoly3 { k1: data[0] }),
        "ModifyCoord_UnDist_Poly3" => Map::Coord(CoordMap::UnDistPoly3 { inv_k1: data[0] }),
        "ModifyCoord_Dist_Poly5" => Map::Coord(CoordMap::DistPoly5 {
            k1: data[0],
            k2: data[1],
        }),
        "ModifyCoord_UnDist_Poly5" => Map::Coord(CoordMap::UnDistPoly5 {
            k1: data[0],
            k2: data[1],
        }),
        "ModifyCoord_Dist_PTLens" => Map::Coord(CoordMap::DistPtLens {
            a: data[0],
            b: data[1],
            c: data[2],
        }),
        "ModifyCoord_UnDist_PTLens" => Map::Coord(CoordMap::UnDistPtLens {
            a: data[0],
            b: data[1],
            c: data[2],
        }),
        "ModifyCoord_TCA_Linear" => Map::Subpixel(SubpixelMap::TcaLinear {
            kr: data[0],
            kb: data[1],
        }),
        "ModifyCoord_UnTCA_Linear" => Map::Subpixel(SubpixelMap::UnTcaLinear {
            kr: data[0],
            kb: data[1],
        }),
        "ModifyCoord_TCA_Poly3" => Map::Subpixel(SubpixelMap::TcaPoly3 { terms: terms6() }),
        "ModifyCoord_UnTCA_Poly3" => Map::Subpixel(SubpixelMap::UnTcaPoly3 { terms: terms6() }),
        "ModifyColor_Vignetting_PA" | "ModifyColor_DeVignetting_PA" => Map::Colour(ColourMap {
            terms: [data[0], data[1], data[2]],
            step: data[3],
            to_diagonal: data[4],
            reverse: name == "ModifyColor_Vignetting_PA",
        }),
        other => panic!("not a map: {other}"),
    }
}

/// The ulp of a point's larger coordinate: `pair` is the point, its two coordinates.
fn ulp_of(pair: &[f32]) -> f32 {
    let scale = pair[0].abs().max(pair[1].abs());
    scale.next_up() - scale
}

/// The result of 4 ε of it.
const RESULT_EPSILONS: f32 = 4.0;

/// How far `f` moves from `f(point)` when the point moves by up to two ulps along each axis:
/// what a rounding of one of the map's intermediates does. `point` is one or more points of
/// two coordinates each, and each moves by the ulp of its own larger coordinate.
fn sensitivity<const N: usize>(point: &[f32], f: impl Fn(&[f32]) -> [f32; N]) -> [f32; N] {
    let at = f(point);
    let mut spread = [0.0_f32; N];
    for axis in 0..point.len() {
        let pair = axis - axis % 2;
        let ulp = ulp_of(&point[pair..pair + 2]);
        for steps in [-2.0, -1.0, 1.0, 2.0] {
            let mut moved = point.to_vec();
            moved[axis] += steps * ulp;
            for (s, (a, b)) in spread.iter_mut().zip(at.iter().zip(f(&moved))) {
                if a.is_finite() && b.is_finite() {
                    *s = s.max((a - b).abs());
                }
            }
        }
    }
    spread
}

/// The port's result against lensfun's at one point, each difference beyond its tolerance
/// added to `failures`; returns the largest difference in units of the tolerance.
fn check<const N: usize>(
    failures: &mut Vec<String>,
    what: &str,
    ours: [f32; N],
    theirs: &[f32],
    spread: [f32; N],
) -> f32 {
    let mut worst = 0.0_f32;
    for i in 0..N {
        let (a, b) = (ours[i], theirs[i]);
        if !b.is_finite() || !a.is_finite() {
            if !((a.is_nan() && b.is_nan()) || a == b) {
                failures.push(format!("{what}: {ours:?} where lensfun's is {theirs:?}"));
            }
            continue;
        }
        let tolerance = spread[i] + RESULT_EPSILONS * f32::EPSILON * b.abs() + f32::MIN_POSITIVE;
        if (a - b).abs() > tolerance {
            failures.push(format!(
                "{what}: {ours:?} where lensfun's is {theirs:?}, coordinate {i} beyond {tolerance}"
            ));
        }
        worst = worst.max((a - b).abs() / tolerance);
    }
    worst
}

#[test]
fn every_map_computes_as_lensfun_s() {
    let mut current: Option<(String, Map)> = None;
    let mut points = 0;
    let mut finite_checked = 0;
    let mut outside = 0;
    let mut exact = 0;
    let mut worst = 0.0_f32;
    let mut failures = Vec::new();
    for fields in lines(include_str!("fixtures/maps.txt")) {
        if fields[0] == "map" {
            let data: Vec<f32> = fields[2..].iter().map(|f| float(f)).collect();
            current = Some((fields[1..].join(" "), map(fields[1], &data)));
            continue;
        }
        assert_eq!(fields[0], "=");
        let (name, map) = current.as_ref().unwrap();
        let numbers: Vec<f32> = fields[1..].iter().map(|f| float(f)).collect();
        points += 1;
        match map {
            Map::Coord(map) => {
                let (point, theirs) = ([numbers[0], numbers[1]], &numbers[2..]);
                let what = format!("{name} at {point:?}");
                let ours = map.apply(point);
                exact += usize::from(
                    ours.iter()
                        .zip(theirs)
                        .all(|(a, b)| a.to_bits() == b.to_bits()),
                );
                let spread = sensitivity(&point, |p| map.apply([p[0], p[1]]));
                worst = worst.max(check(&mut failures, &what, ours, theirs, spread));
                if let CoordMap::Geometry {
                    projection,
                    dist,
                    inv_dist,
                } = *map
                {
                    let finite = theirs.iter().all(|v| v.is_finite());
                    if projection.finite(point, dist, inv_dist) != finite {
                        failures.push(format!("{what}: finite is not {finite}: {theirs:?}"));
                    }
                    finite_checked += 1;
                    outside += usize::from(!finite);
                }
            }
            Map::Subpixel(map) => {
                let point: [[f32; 2]; 3] = [
                    [numbers[0], numbers[1]],
                    [numbers[2], numbers[3]],
                    [numbers[4], numbers[5]],
                ];
                let what = format!("{name} at {point:?}");
                let flat = |p: &[f32]| {
                    let rgb = map.apply([[p[0], p[1]], [p[2], p[3]], [p[4], p[5]]]);
                    *rgb.as_flattened().first_chunk::<6>().unwrap()
                };
                let ours = flat(&numbers[..6]);
                let spread = sensitivity(&numbers[..6], flat);
                worst = worst.max(check(&mut failures, &what, ours, &numbers[6..], spread));
            }
            Map::Colour(map) => {
                let point = [numbers[0], numbers[1]];
                let what = format!("{name} at {point:?}");
                // lensfun's pixel of 0.5 times the multiplier, clamped at 0, doubled.
                let factor = |p: &[f32]| {
                    let product = 0.5 * f64::from(map.multiplier([p[0], p[1]]));
                    [if product < 0.0 {
                        0.0
                    } else {
                        product as f32 * 2.0
                    }]
                };
                let spread = sensitivity(&point, factor);
                worst = worst.max(check(
                    &mut failures,
                    &what,
                    factor(&point),
                    &numbers[2..],
                    spread,
                ));
            }
        }
    }
    eprintln!(
        "{points} points, {finite_checked} of them a projection's and {outside} of those \
         outside its domain; {exact} coordinate points bit for bit; the largest difference is \
         {worst} of its tolerance"
    );
    assert!(
        failures.is_empty(),
        "{} of {points} points differ from lensfun's:\n{}",
        failures.len(),
        failures.join("\n")
    );
    assert_eq!((points, finite_checked, outside), (6_690, 5_946, 60));
}
