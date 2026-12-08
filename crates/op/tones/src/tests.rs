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

use apertrust_plugin::Kind;

use super::*;
use crate::response::{
    Anchors, BLACKS_WIDTH, GAP, HIGHLIGHTS_WIDTH, RANGES, SHADOWS_END, SHADOWS_WIDTH, WHITES_WIDTH,
    Weights, bound, gain, ramp, ramp_slope, slopes, weights,
};

/// A scene's median, log₂ Y: middle grey's.
const MEDIAN: f32 = -2.47;

/// A layout of the anchors with the floor `below` EV under the median and the top `above`
/// EV over it.
fn layout(below: f32, above: f32) -> Anchors {
    Anchors {
        floor: MEDIAN - below,
        median: MEDIAN,
        top: MEDIAN + above,
    }
}

#[test]
fn the_schema_is_four_shifts_at_0_in_the_decided_ranges() {
    let ranges: Vec<_> = SCHEMA
        .params
        .iter()
        .map(|param| match param.kind {
            Kind::Float { default, min, max } => (param.name, default, min, max),
            _ => panic!("{} is not a float", param.name),
        })
        .collect();
    assert_eq!(
        ranges,
        [
            ("highlights", 0.0, -RANGES.highlights, RANGES.highlights),
            ("shadows", 0.0, -RANGES.shadows, RANGES.shadows),
            ("whites", 0.0, -RANGES.whites, RANGES.whites),
            ("blacks", 0.0, -RANGES.blacks, RANGES.blacks),
        ]
    );
    assert_eq!(settings(&SCHEMA.defaults()), Shifts::default());
}

#[test]
fn values_round_trip_through_the_shifts() {
    let shifts = Shifts {
        highlights: -1.5,
        shadows: 2.75,
        whites: 0.25,
        blacks: -2.0,
    };
    assert_eq!(settings(&SCHEMA.resolve(&values(&shifts)).unwrap()), shifts);
}

#[test]
fn the_ramp_eases_into_its_line_and_out_of_it() {
    // Continuous, with a continuous slope, at both ends of each eased part.
    for u in [0.0, crate::response::EASE, 1.0 - crate::response::EASE, 1.0] {
        let (below, above) = (u - 1e-4, u + 1e-4);
        assert!((ramp(above) - ramp(below)).abs() < 1e-3, "a step at {u}");
        assert!(
            (ramp_slope(above) - ramp_slope(below)).abs() < 2e-3,
            "a kink at {u}"
        );
    }
    assert_eq!(ramp(0.0), 0.0);
    assert_eq!(ramp(1.0), 1.0);
    assert!((ramp(0.5) - 0.5).abs() < 1e-6);
    assert!((ramp_slope(0.5) - 1.0 / 0.9).abs() < 1e-6);
}

/// Where each weight is 0 and where it is full, as the table of `docs/tools/tones.md`,
/// Version 1's response, puts them, on a layout whose top and floor lie past the ramps'
/// ends and on one whose ramps run past them.
#[test]
fn each_weight_runs_from_0_to_1_where_the_response_puts_it() {
    let check = |a: &Anchors, guide: f32, pixel: f32, want: Weights| {
        let got = weights(guide, pixel, a);
        for ((name, got), want) in PARAMETERS.iter().zip(got.to_array()).zip(want.to_array()) {
            assert!(
                (got - want).abs() < 1e-6,
                "{name} is {got}, not {want}, at guide {guide}, pixel {pixel}, {a:?}"
            );
        }
    };
    for a in [layout(8.0, 9.0), layout(1.0, 1.5)] {
        let m = a.median;
        let whites_full = a.top.max(m + GAP + WHITES_WIDTH);
        let blacks_full = a.floor.min(m - GAP - BLACKS_WIDTH);
        // Highlights: 0 at the median, full 6.25 EV above it.
        assert_eq!(weights(m, m, &a).highlights, 0.0);
        assert_eq!(weights(m + HIGHLIGHTS_WIDTH, m, &a).highlights, 1.0);
        // Shadows: 0 at the median + 1.5, full 7 EV below that.
        assert_eq!(weights(m + SHADOWS_END, m, &a).shadows, 0.0);
        assert_eq!(weights(m + SHADOWS_END - SHADOWS_WIDTH, m, &a).shadows, 1.0);
        // Whites: full at the top's end, 0 7 EV below it.
        assert_eq!(weights(m, whites_full, &a).whites, 1.0);
        assert_eq!(weights(m, whites_full - WHITES_WIDTH, &a).whites, 0.0);
        // Blacks: full at the floor's start, 0 4.75 EV above it.
        assert_eq!(weights(m, blacks_full, &a).blacks, 1.0);
        assert_eq!(weights(m, blacks_full + BLACKS_WIDTH, &a).blacks, 0.0);
        // At the median, only Shadows' end is live.
        let at_median = Weights {
            shadows: 1.0 - ramp((SHADOWS_WIDTH - SHADOWS_END) / SHADOWS_WIDTH),
            ..Weights::default()
        };
        check(&a, m, m, at_median);
    }
}

/// A sweep of greys and colours, out-of-gamut and black among them, from 2⁻²⁰ to 64, with
/// alpha varying: `width` × `height` pixels of RGBA.
fn sweep(width: usize, height: usize) -> Vec<[f32; 4]> {
    (0..width * height)
        .map(|i| {
            let (x, y) = (
                (i % width) as f32 / width as f32,
                (i / width) as f32 / height as f32,
            );
            let level = (-20.0 + 26.0 * y).exp2();
            let hue = std::f32::consts::TAU * x;
            let rgb = [hue.cos(), (hue - 2.1).cos(), (hue + 2.1).cos()]
                .map(|c| level * (1.0 + 1.2 * x * c));
            let rgb = if i % 53 == 0 { [0.0; 3] } else { rgb };
            [rgb[0], rgb[1], rgb[2], (i % 7) as f32 / 6.0]
        })
        .collect()
}

/// A scene whose every cell's Y lies above the EIGF's floor on the product of the average
/// and the value, 10⁻⁶, about 2⁻¹⁰ of Y, under every gain the tests below take, down to
/// ¼: from about 2⁻⁶·⁵ to 2⁴·⁵, with an edge, a flat area and colours.
fn scene(width: usize, height: usize) -> Vec<[f32; 4]> {
    (0..width * height)
        .map(|i| {
            let (u, v) = (
                (i % width) as f32 / width as f32,
                (i / width) as f32 / height as f32,
            );
            let ev = if u > 0.7 && v < 0.4 {
                3.5
            } else {
                -5.0 + 8.0 * u + 1.5 * (7.0 * v).sin()
            };
            let y = ev.exp2();
            let rgb = match i % 3 {
                0 => [y, y, y],
                1 => [1.3 * y, y, 0.7 * y],
                _ => [0.6 * y, 1.1 * y, 1.2 * y],
            };
            [rgb[0], rgb[1], rgb[2], 1.0]
        })
        .collect()
}

/// The 16 corners of the four sliders at their ranges' ends.
fn corners() -> impl Iterator<Item = Shifts> {
    (0..16).map(|corner| {
        let [h, s, w, b] = std::array::from_fn(|i| {
            let end = RANGES.to_array()[i];
            if corner >> i & 1 == 0 { -end } else { end }
        });
        Shifts {
            highlights: h,
            shadows: s,
            whites: w,
            blacks: b,
        }
    })
}

/// The gains the commuting tests take, Exposure's moves of −2 to +2 EV.
const GAINS: [f32; 4] = [0.25, 0.5, 2.0, 4.0];

#[test]
fn at_every_shift_0_the_gain_is_exactly_1() {
    assert_eq!(gain(0.0), 1.0);
    assert_eq!(gain(-0.0), 1.0);
    let a = layout(6.0, 6.0);
    for step in -4096..=4096 {
        let x = MEDIAN + step as f32 / 256.0;
        let w = weights(x, x, &a);
        assert_eq!(gain(Shifts::default().total(&w)), 1.0, "at {x}");
    }
    // The reference's output is its input, bit for bit.
    let (width, height) = (180, 92);
    let pixels = sweep(width, height);
    let out = reference::render(&pixels, width, height, &Shifts::default());
    let bits = |p: &[[f32; 4]]| p.iter().map(|c| c.map(f32::to_bits)).collect::<Vec<_>>();
    assert_eq!(bits(&out), bits(&pixels));
}

/// tones(k·x) = k·tones(x) above the filter's floor (decision 131): every anchor and
/// weight moves with the gain, at the 16 corners.
#[test]
fn the_reference_commutes_with_a_gain() {
    // A strip, so its grid, 1,024 cells across, is a few dozen down.
    let (width, height) = (128, 6);
    let pixels = scene(width, height);
    let mut largest = 0.0f32;
    for shifts in corners() {
        let base = reference::render(&pixels, width, height, &shifts);
        for k in GAINS {
            let scaled: Vec<_> = pixels
                .iter()
                .map(|&[r, g, b, a]| [k * r, k * g, k * b, a])
                .collect();
            let out = reference::render(&scaled, width, height, &shifts);
            for (i, (got, want)) in out.iter().zip(&base).enumerate() {
                for c in 0..3 {
                    let want = k * want[c];
                    let error = (got[c] - want).abs() / want.abs();
                    assert!(
                        error <= 1e-5,
                        "{shifts:?}, gain {k}, pixel {i}: {}, not {want}",
                        got[c]
                    );
                    largest = largest.max(error);
                }
            }
        }
    }
    eprintln!("commuting with a gain within {largest:.2e} relative");
}

/// The anchors are the same cells of the guide under every gain, their values moved by it.
#[test]
fn the_anchors_are_the_same_cells_under_a_gain() {
    // A strip, so its grid, 1,024 cells across, is a few dozen down.
    let (width, height) = (128, 6);
    let pixels = scene(width, height);
    let base = reference::anchors(&reference::guide(&pixels, width, height));
    for k in GAINS {
        let scaled: Vec<_> = pixels
            .iter()
            .map(|&[r, g, b, a]| [k * r, k * g, k * b, a])
            .collect();
        let found = reference::anchors(&reference::guide(&scaled, width, height));
        for (got, want) in found.iter().zip(&base) {
            assert_eq!(got.cell, want.cell, "gain {k}");
            let error = (got.value - k * want.value).abs() / (k * want.value);
            assert!(
                error <= 1e-6,
                "gain {k}: {} for {}",
                got.value,
                k * want.value
            );
        }
    }
}

/// Decision 131's bound, permanent: on every layout of the anchors, the top and the floor
/// each 0.5 to 12 EV from the median in 1/64 EV steps, at every tone x from 20 EV under
/// the median to 20 over it at 1/1,024 EV, each slider's largest shift times its weight's
/// slope, summed over every ramp live at x, stays under 1. Above the median only the top
/// places a ramp (Highlights and Shadows the median, Whites the top) and below it only the
/// floor (Blacks), so the layouts with the floor and the top equally far cover every pair.
/// The analytic slopes are held to finite differences of the weights on the way.
#[test]
fn every_layout_of_the_anchors_keeps_the_bound() {
    let (mut above, mut below) = (0.0f32, 0.0f32);
    let mut worst_slope = 0.0f32;
    for step in 32..=768 {
        let d = step as f32 / 64.0;
        let a = layout(d, d);
        for i in -20 * 1024..=20 * 1024 {
            let x = MEDIAN + i as f32 / 1024.0;
            let b = bound(x, &a);
            if x >= MEDIAN {
                above = above.max(b);
            } else {
                below = below.max(b);
            }
            // The slopes against central differences, on a sparser grid of tones.
            if i % 61 == 0 {
                let h = 1.0 / 4096.0;
                let fd = |f: fn(&Weights) -> f32, guide: bool| {
                    let at = |x: f32| {
                        let (g, p) = if guide { (x, MEDIAN) } else { (MEDIAN, x) };
                        f(&weights(g, p, &a))
                    };
                    (at(x + h) - at(x - h)) / (2.0 * h)
                };
                let s = slopes(x, x, &a);
                let differences = [
                    (s.highlights, fd(|w| w.highlights, true)),
                    (s.shadows, fd(|w| w.shadows, true)),
                    (s.whites, fd(|w| w.whites, false)),
                    (s.blacks, fd(|w| w.blacks, false)),
                ];
                for (analytic, numeric) in differences {
                    worst_slope = worst_slope.max((analytic - numeric).abs());
                }
            }
        }
    }
    eprintln!(
        "the bound: {above:.4} above the median, {below:.4} below it; \
         slopes within {worst_slope:.2e} of finite differences"
    );
    assert!(above < 1.0, "the bound above the median is {above}");
    assert!(below < 1.0, "the bound below the median is {below}");
    // `docs/tools/tones.md`, Version 1's response, states both.
    assert!(
        (above - 0.968).abs() < 5e-4,
        "{above}, not the documented 0.968"
    );
    assert!(
        (below - 0.944).abs() < 5e-4,
        "{below}, not the documented 0.944"
    );
    assert!(worst_slope < 2e-3, "an analytic slope off by {worst_slope}");
}
