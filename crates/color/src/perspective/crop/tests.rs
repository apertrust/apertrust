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

/// One fit and darktable's answer: the controls as `commit_params` reads them, the
/// image's size, the fit, and the margins, `None` where darktable's fit fails.
struct Case {
    correction: Correction<f32>,
    size: [u32; 2],
    fit: Fit,
    margins: Option<[f32; 4]>,
    /// How far each margin may lie from darktable's: 1e-6, the last bits the C library's
    /// trigonometry and `libm`'s differ by; more where those bits move the simplex's path.
    within: f32,
}

/// The generic model's correction: a focal length of 28, no lens dependence, aspect 1.
const fn generic(rotation: f32, lensshift_v: f32, lensshift_h: f32, shear: f32) -> Correction<f32> {
    Correction {
        rotation,
        lensshift_v,
        lensshift_h,
        shear,
        f_length_kb: 28.0,
        orthocorr: 0.0,
        aspect: 1.0,
    }
}

/// The specific model's: the focal length in 35 mm terms, lens dependence 100.
const fn specific(
    [rotation, lensshift_v, lensshift_h, shear]: [f32; 4],
    f_length_kb: f32,
    aspect: f32,
) -> Correction<f32> {
    Correction {
        rotation,
        lensshift_v,
        lensshift_h,
        shear,
        f_length_kb,
        orthocorr: 100.0,
        aspect,
    }
}

const fn case(
    correction: Correction<f32>,
    size: [u32; 2],
    fit: Fit,
    margins: Option<[f32; 4]>,
) -> Case {
    Case {
        correction,
        size,
        fit,
        margins,
        within: 1e-6,
    }
}

/// darktable's own `do_crop`, `crop_fitness`, `crop_constraint` and `simplex` at the
/// reference release, compiled from its source in its order of arithmetic, with no
/// contraction, around the homography of darktable 5.6.2's own macOS arm64 build
/// (`__homography` in its `libashift.so`, called through `dlopen` at its offset from
/// `distort_transform` by a harness run from the app's layout so its libraries load), whose order
/// `apertrust_color::perspective` follows, and run on each case with the C library's
/// maths: the margins it writes, `%.9g`, or `None` where it fails.
/// Test 0018's values on `mire1.cr2`'s developed size, the rotations the port spec
/// names, both lens shifts at their soft ends, the specific model at 2000 mm, and
/// settings whose fit takes one iteration or fails.
const DARKTABLE: [Case; 17] = [
    case(
        generic(1.14, 0.087, -0.111, 0.06),
        [3908, 2602],
        Fit::Largest,
        Some([0.0814378411, 0.991168559, 0.0125075066, 0.893472195]),
    ),
    case(
        generic(1.14, 0.087, -0.111, 0.06),
        [3908, 2602],
        Fit::Original,
        Some([0.0976757109, 0.991038561, 0.0125024514, 0.895330608]),
    ),
    case(
        generic(0.0, 0.0, 0.0, 0.0),
        [6000, 4000],
        Fit::Largest,
        Some([4.47591128e-6, 0.999995172, 0.0, 1.0]),
    ),
    case(
        generic(0.0, 0.0, 0.0, 0.0),
        [6000, 4000],
        Fit::Original,
        Some([2.23795564e-6, 0.999997735, 2.19726553e-6, 0.999997795]),
    ),
    case(
        generic(1.0, 0.0, 0.0, 0.0),
        [6000, 4000],
        Fit::Largest,
        Some([0.011205961, 0.988796532, 0.0252382513, 0.974754572]),
    ),
    case(
        generic(10.0, 0.0, 0.0, 0.0),
        [6000, 4000],
        Fit::Largest,
        Some([0.0798503458, 0.920150876, 0.190484837, 0.80946368]),
    ),
    case(
        generic(45.0, 0.0, 0.0, 0.0),
        [6000, 4000],
        Fit::Largest,
        Some([0.260864347, 0.665059924, 0.339046717, 0.734840214]),
    ),
    case(
        generic(180.0, 0.0, 0.0, 0.0),
        [6000, 4000],
        Fit::Largest,
        Some([0.0, 0.999828517, 0.0, 0.999750137]),
    ),
    case(
        generic(10.0, 0.0, 0.0, 0.0),
        [6000, 4000],
        Fit::Original,
        Some([0.129695833, 0.85933727, 0.178817496, 0.82367152]),
    ),
    case(
        generic(45.0, 0.0, 0.0, 0.0),
        [6000, 4000],
        Fit::Original,
        Some([0.260001034, 0.739998937, 0.339900643, 0.659899235]),
    ),
    // The specific model's homography differs from darktable's build's in the last places,
    // its `expf` and `atanf` being musl's where darktable's are macOS's, so the simplex
    // takes another path and stops 3.4e-5 away.
    Case {
        within: 4e-5,
        ..case(
            specific([3.0, 0.3, -0.2, 0.1], 160.0, 1.25),
            [6000, 4000],
            Fit::Largest,
            Some([0.195394129, 0.955109775, 0.0472774729, 0.910183609]),
        )
    },
    case(
        generic(3.0, 1.0, 1.0, 0.0),
        [6000, 4000],
        Fit::Largest,
        Some([0.566312492, 0.91610992, 0.397069216, 0.822877347]),
    ),
    case(
        generic(3.0, -1.0, -1.0, 0.0),
        [6000, 4000],
        Fit::Largest,
        Some([0.0871260986, 0.423166484, 0.161876097, 0.604324758]),
    ),
    case(
        specific([0.0, 2.0, 0.0, 0.0], 2000.0, 1.0),
        [6000, 4000],
        Fit::Largest,
        Some([0.245593935, 0.754539549, 0.0, 0.56773448]),
    ),
    case(
        generic(0.0, 2.0, 2.0, 0.5),
        [6000, 4000],
        Fit::Largest,
        None,
    ),
    case(
        specific([0.0, -2.0, 2.0, -0.5], 20000.0, 2.0),
        [6000, 4000],
        Fit::Largest,
        Some([0.928748071, 0.948436975, 0.0270909853, 0.0915132388]),
    ),
    case(
        specific([90.0, -2.0, 2.0, -0.5], 20000.0, 0.5),
        [6000, 4000],
        Fit::Original,
        Some([0.999986231, 0.999994814, 6.75498723e-6, 1.23247974e-5]),
    ),
];

/// darktable's margins for every case, within each case's bound.
#[test]
fn the_margins_are_darktable_s() {
    for (at, case) in DARKTABLE.iter().enumerate() {
        let [width, height] = case.size;
        let ours = crop(&case.correction, width, height, case.fit);
        let ours = ours.map(|m| [m.cl, m.cr, m.ct, m.cb]);
        match (ours, case.margins) {
            (Some(ours), Some(theirs)) => {
                for (a, b) in ours.iter().zip(theirs) {
                    assert!(
                        (a - b).abs() <= case.within,
                        "case {at}: {ours:?}, darktable's {theirs:?}"
                    );
                }
            }
            (ours, theirs) => assert_eq!(ours, theirs, "case {at}"),
        }
    }
}

/// At the identity the fit starts at its optimum, the whole image, and keeps it within
/// darktable's `_isneutral` tolerance, 1e-4, so the operation stays out of the plan.
#[test]
fn at_the_identity_the_margins_are_full_within_1e_4() {
    for fit in [Fit::Largest, Fit::Original] {
        for [width, height] in [[6000, 4000], [4000, 6000], [3908, 2602], [100, 100]] {
            let margins = crop(&generic(0.0, 0.0, 0.0, 0.0), width, height, fit).unwrap();
            let full = Margins::FULL;
            for (a, b) in [
                (margins.cl, full.cl),
                (margins.cr, full.cr),
                (margins.ct, full.ct),
                (margins.cb, full.cb),
            ] {
                assert!(
                    (a - b).abs() < 1e-4,
                    "{fit:?} on {width} × {height}: {margins:?}"
                );
            }
        }
    }
}

/// Original format keeps the input's aspect: the rectangle's width over its height in
/// the output's pixels is the input's.
#[test]
fn original_format_keeps_the_input_s_aspect() {
    let correction = generic(10.0, 0.0, 0.0, 0.0);
    let [width, height] = [6000, 4000];
    let m = crop(&correction, width, height, Fit::Original).unwrap();
    // The output's extent: the corners through the homography.
    let h = homography(&correction, width, height);
    let corners = [[0.0, 0.0], [0.0, 4000.0], [6000.0, 4000.0], [6000.0, 0.0]]
        .map(|[x, y]| super::super::project(&h, [x, y]));
    let span = |axis: usize| {
        let values = corners.map(|c| c[axis]);
        values.iter().copied().fold(f32::MIN, f32::max)
            - values.iter().copied().fold(f32::MAX, f32::min)
    };
    let aspect = ((m.cr - m.cl) * span(0)) / ((m.cb - m.ct) * span(1));
    assert!((aspect - 1.5).abs() < 1e-3, "{aspect}");
}

/// The same controls give the same margins bit for bit, whatever came before.
#[test]
fn the_fit_is_a_function_of_its_inputs() {
    let correction = generic(-2.0, 0.3, 0.0, 0.0);
    let first = crop(&correction, 6000, 4000, Fit::Largest);
    crop(&generic(45.0, 0.0, 0.0, 0.0), 6000, 4000, Fit::Original);
    assert_eq!(crop(&correction, 6000, 4000, Fit::Largest), first);
}

/// The margins as an array, darktable's order.
fn edges(m: Margins) -> [f32; 4] {
    [m.cl, m.cr, m.ct, m.cb]
}

/// `ours` within `within` of `theirs`, margin by margin.
fn near(ours: [f32; 4], theirs: [f32; 4], within: f32) -> bool {
    ours.iter()
        .zip(theirs)
        .all(|(a, b)| (a - b).abs() <= within)
}

/// `crop_adjust` at the identity, worked out by hand from darktable's arithmetic: the
/// output is the input, 6000 × 4000, and the rectangle of its aspect centred where asked
/// is as large as its diagonals reach, the nearest edge stopping it. At the centre the
/// whole image; a quarter across, the left edge stops it, half as wide and as high.
#[test]
fn crop_adjust_at_the_identity_is_darktable_s_rectangle() {
    let identity = generic(0.0, 0.0, 0.0, 0.0);
    let cases = [
        ([0.5, 0.5], [0.0, 1.0, 0.0, 1.0]),
        ([0.25, 0.5], [0.0, 0.5, 0.25, 0.75]),
        ([0.5, 0.25], [0.25, 0.75, 0.0, 0.5]),
        ([0.75, 0.75], [0.5, 1.0, 0.5, 1.0]),
    ];
    for (centre, margins) in cases {
        let ours = edges(crop_adjust(&identity, 6000, 4000, centre).unwrap());
        assert!(near(ours, margins, 1e-5), "{centre:?}: {ours:?}");
    }
}

/// darktable's 1% floor: a rectangle whose area is under 1% of the input's is refused, the
/// margins left as they were, and one over it is taken. At the identity a rectangle
/// centred 2% from the left edge is 4% wide and high, 0.16% of the image; 6% from it, 12%
/// and 1.44%. On the edge there is no room at all, nor where the turn leaves a corner
/// outside the image.
#[test]
fn crop_adjust_refuses_a_rectangle_under_1_percent_of_the_input() {
    let identity = generic(0.0, 0.0, 0.0, 0.0);
    assert_eq!(crop_adjust(&identity, 6000, 4000, [0.02, 0.5]), None);
    let taken = crop_adjust(&identity, 6000, 4000, [0.06, 0.5]).unwrap();
    assert!(
        near(edges(taken), [0.0, 0.12, 0.44, 0.56], 1e-5),
        "{taken:?}"
    );
    assert_eq!(crop_adjust(&identity, 6000, 4000, [0.0, 0.5]), None);
    let rotated = generic(10.0, 0.0, 0.0, 0.0);
    assert_eq!(crop_adjust(&rotated, 6000, 4000, [0.01, 0.01]), None);
}

/// Moved to the centre original format's fit found, `crop_adjust` gives the fit's margins
/// again, as darktable's drag that does not move leaves the crop as `do_crop` left it: the
/// same diagonals from the same centre, for corrections that turn, shift and shear.
#[test]
fn crop_adjust_at_the_fit_s_centre_gives_the_fit_s_margins() {
    for correction in [
        generic(10.0, 0.0, 0.0, 0.0),
        generic(1.14, 0.087, -0.111, 0.06),
        generic(-3.0, 0.3, 0.0, 0.0),
        specific([3.0, 0.3, -0.2, 0.1], 160.0, 1.25),
    ] {
        let fitted = crop(&correction, 1500, 1000, Fit::Original).unwrap();
        let centre = [0.5 * (fitted.cl + fitted.cr), 0.5 * (fitted.ct + fitted.cb)];
        let moved = crop_adjust(&correction, 1500, 1000, centre).unwrap();
        assert!(
            near(edges(moved), edges(fitted), 1e-4),
            "{correction:?}: {moved:?} from {fitted:?}"
        );
    }
}

/// Moved off the fit's centre, the rectangle keeps the input's aspect in the output's
/// pixels and is smaller than the fit's, the largest of that aspect anywhere.
#[test]
fn crop_adjust_keeps_the_input_s_aspect_and_never_beats_the_fit() {
    let correction = generic(10.0, 0.0, 0.0, 0.0);
    let [width, height] = [1500, 1000];
    let fitted = crop(&correction, width, height, Fit::Original).unwrap();
    let moved = crop_adjust(&correction, width, height, [0.45, 0.55]).unwrap();
    let h = homography(&correction, width, height);
    let corners = [[0.0, 0.0], [0.0, 1000.0], [1500.0, 1000.0], [1500.0, 0.0]]
        .map(|[x, y]| super::super::project(&h, [x, y]));
    let span = |axis: usize| {
        let values = corners.map(|c| c[axis]);
        values.iter().copied().fold(f32::MIN, f32::max)
            - values.iter().copied().fold(f32::MAX, f32::min)
    };
    let aspect = ((moved.cr - moved.cl) * span(0)) / ((moved.cb - moved.ct) * span(1));
    assert!((aspect - 1.5).abs() < 1e-3, "{aspect}");
    assert!(
        moved.cr - moved.cl < fitted.cr - fitted.cl,
        "{moved:?} {fitted:?}"
    );
}
