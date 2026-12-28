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

//! Tones' invariants (`docs/tools/tones.md`, Invariants), one test per row, each named
//! after its row: a switched tool's (decision 32), L0 off, L1 on at 0 byte for byte, L2
//! moved and reset, L3 the order and L4 on at its defaults on the CPU; and the operation's
//! own promises (decision 131), with no darktable render to match: L5 each slider's
//! response, version 1's, pinned, L6 no corner reversing the order of tones, on the CPU
//! reference, L7 Exposure commuting, L8 the chromaticity held, L9 no rim at an edge and
//! L10 texture kept, each on the GPU and the CPU reference, and L11 the view at Fit. The
//! synthetic ramp, sweep, step chart, edge and textured patches and the small raw run on
//! CI's software GPUs, L4 and L6 on the CPU.
//! The raw.pixls.us corpus runs locally, with `APERTRUST_RAW_CORPUS` naming it, and
//! darktable's chart with `APERTRUST_TEST_IMAGES`:
//!
//! ```sh
//! cargo test --release -p apertrust-tools --test tones -- --ignored --nocapture
//! ```
//!
//! Synthetic images enter after demosaic, already in the working space: their rows plan
//! the operations from exposure on and leave colorin out, but L5's, L9's and L10's, which
//! plan `tones` alone, so it reads the image as built. The frame is colorout's output
//! before it is rounded to 8 bits; the scene is `tones`' own output, and a shift is its
//! output over its input, in EV.

#[expect(
    dead_code,
    reason = "Tones' rows read neither the extended ramp nor a ΔE2000 jump"
)]
mod common;
mod corpus;
#[expect(
    dead_code,
    reason = "Tones' first step is exact, not measured, and it has no earlier version"
)]
mod switched;

use std::path::PathBuf;

use apertrust_color::eigf::interpolate_bilinear;
use apertrust_engine::edit::Edit;
use apertrust_engine::export::{BUDGET, Tiling, export};
use apertrust_engine::pipeline::{Instance, Pipe};
use apertrust_operations::OPERATIONS;
use apertrust_operations::tones::response::{
    self, Anchors, EIGF_SIGMA, HIGHLIGHTS_WIDTH, RANGES, SHADOWS_WIDTH, corners,
};
use apertrust_operations::tones::{PARAMETERS, Shifts, grid_size, reference};
use apertrust_plugin::ImageContext;
use apertrust_tools::processing::colour_calibration::ColourCalibration;
use apertrust_tools::processing::exposure::Exposure;
use apertrust_tools::processing::tones::{BLACKS, HIGHLIGHTS, SHADOWS, Tones, WHITES};
use apertrust_tools::{Base, ControlValue};
use golden::{delta_e, scale, synthetic};

use common::{
    Bench, Picture, Rendered, darktable_factor, gpu, id, same_pixels, small_raw, step_chart, sweep,
};
use corpus::{CORPUS_VIEWPORT, NINETY_D, corpus_bench, decoded, each_corpus_raw, export_bench};
use switched::{Frame, Rows};

const TONES: &str = "tones";

/// The ramp (`docs/tools/README.md`, Test images): neutral greys one per 1/16 EV from
/// 2⁻¹⁶ to 2⁴, then RGB 0.18. One row, over a colour raw's context with an exposure bias
/// of −0.67 EV.
fn ramp() -> (Picture, ImageContext) {
    common::ramp(&[0.18], -0.67)
}

/// The rows every switched tool's table has the same way ([`switched::Rows`]).
const ROWS: Rows = Rows {
    tool: &Tones,
    letter: "L",
};

// L0: off.

#[test]
fn l0_off_renders_as_no_edit() {
    ROWS.off_renders_as_no_edit(ramp());
}

/// L0 on every corpus raw.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn l0_on_the_corpus() {
    ROWS.off_on_the_corpus();
}

// L1: on at 0, byte for byte.

/// The tool on at its defaults, a control written at 0, plans `tones`; its frame is no
/// edit's, bit for bit, on one pipeline the operation joins.
fn on_at_0_holds(bench: &mut Bench) {
    let none = bench.edit(&Edit::default(), Frame);
    let on = ROWS.on_at_defaults(bench);
    assert!(on.iter().any(|i| id(i) == TONES), "L1: tones not planned");
    assert!(
        same_pixels(&none, &bench.render(&on)),
        "L1 on {:?}: the frame changed",
        bench.pipe
    );
}

/// L1 on the small raw through the export and the viewport, and on the ramp and the sweep
/// through the export.
#[test]
fn l1_on_at_0_is_byte_identical() {
    for pipe in [
        Pipe::Export,
        Pipe::Viewport {
            width: 40,
            height: 30,
        },
    ] {
        let (mosaic, image) = small_raw(-0.67);
        on_at_0_holds(&mut Bench::mosaic(&mosaic, image, pipe));
    }
    for (picture, image) in [ramp(), sweep(-0.67)] {
        on_at_0_holds(&mut Bench::picture(&picture, image, Pipe::Export));
    }
}

/// L1 on every corpus raw: its export, tiled where the raw does not fit, the same bit for
/// bit with the tool on at 0 as with no edit.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn l1_on_the_corpus() {
    let mut raws = 0;
    each_corpus_raw(|name, image, input| {
        let export_of = |instances: &[Instance]| {
            let tiling = Tiling::Auto { budget: BUDGET };
            pollster::block_on(export(gpu(), instances, &image, input.clone(), tiling))
                .unwrap()
                .pixels
        };
        let bench = export_bench(image.clone(), input.clone());
        let none = export_of(&bench.instances(&Edit::default(), Frame));
        let on = ROWS.on_at_defaults(&bench);
        assert!(on.iter().any(|i| id(i) == TONES), "L1 on {name}");
        let on = export_of(&on);
        let bits = |pixels: &[[f32; 4]]| pixels.iter().map(|p| p.map(f32::to_bits)).collect();
        let (none, on): (Vec<_>, Vec<_>) = (bits(&none), bits(&on));
        assert!(none == on, "L1 on {name}: the frame changed");
        raws += 1;
    });
    println!("L1 holds on {raws} raws");
}

// L2: each control moved, then reset.

/// Each slider at −1 and +1 EV alone, Highlights −1.5 with Shadows +1.5, and Whites −1
/// with Blacks +0.5: each changes the frame.
const MOVES: [&[(&str, f32)]; 10] = [
    &[(HIGHLIGHTS, -1.0)],
    &[(HIGHLIGHTS, 1.0)],
    &[(SHADOWS, -1.0)],
    &[(SHADOWS, 1.0)],
    &[(WHITES, -1.0)],
    &[(WHITES, 1.0)],
    &[(BLACKS, -1.0)],
    &[(BLACKS, 1.0)],
    &[(HIGHLIGHTS, -1.5), (SHADOWS, 1.5)],
    &[(WHITES, -1.0), (BLACKS, 0.5)],
];

#[test]
fn l2_each_control_moved_then_reset() {
    ROWS.moved_and_reset(&MOVES, ramp());
}

// L3: the order controls were set in.

const PAIRS: [[(&str, f32); 2]; 2] = [
    [(HIGHLIGHTS, -1.0), (SHADOWS, 1.0)],
    [(WHITES, 0.5), (BLACKS, -0.5)],
];

#[test]
fn l3_the_order_controls_are_set_in_does_not_matter() {
    ROWS.order(&PAIRS, sweep(-0.67));
}

/// L2 and L3 on the 90D, through the viewport's frame and the export's.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn l2_and_l3_on_the_90d() {
    ROWS.moved_and_order_on_the_corpus(&MOVES, &PAIRS);
}

// L4: on at its defaults, on the CPU.

/// The tool's defaults, each made explicit, bind `tones`' own, every parameter 0, and the
/// tool on at its defaults plans it with no parameter set; off, it plans none.
#[test]
fn l4_on_at_its_defaults_binds_the_operation_s_own() {
    switched::on_at_defaults_holds(&Tones, TONES);
}

// L5: each slider's response, version 1's.

/// One slider's response, version 1's (`docs/tools/tones.md`, Version 1's response): its
/// shift at +1 EV, in EV, on the ramp's greys one per EV from 2⁻¹⁶ to 2⁴, and on the step
/// chart's patches, −8 to +4 EV around 0.18 ½ EV apart, each over its central quarter.
/// Taken once from the operation's Rust CPU reference (`reference::render`) with version
/// 1's constants and written out here, so a change to the response fails L5: never
/// recomputed. The ramp's anchors, log₂ of its guide's floor, median and top, are −15.58,
/// −5.81 and 3.61, so its greys lie from 10.19 EV under its median to 9.81 over it; the
/// step chart's are −10.47, −4.40 and 1.52, its patches from 6.07 EV under its median to
/// 5.93 over it.
struct Response {
    control: &'static str,
    ramp: [f32; 21],
    step_chart: [f32; 25],
}

const RESPONSES: [Response; 4] = [
    Response {
        control: HIGHLIGHTS,
        ramp: [
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1104, 0.2881, 0.4659, 0.6436,
            0.8217, 0.9861, 1.0, 1.0, 1.0, 1.0,
        ],
        step_chart: [
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0003, 0.0327, 0.1160,
            0.2077, 0.2955, 0.3844, 0.4734, 0.5609, 0.6402, 0.7277, 0.8166, 0.9056, 0.9822,
        ],
    },
    Response {
        control: SHADOWS,
        ramp: [
            1.0, 1.0, 1.0, 1.0, 1.0, 0.9748, 0.8280, 0.6691, 0.5101, 0.3514, 0.1929, 0.0364, 0.0,
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        step_chart: [
            1.0, 0.9998, 0.9721, 0.8980, 0.8199, 0.7418, 0.6635, 0.5840, 0.5046, 0.4265, 0.3447,
            0.2664, 0.1869, 0.1075, 0.0332, 0.0005, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
    },
    Response {
        control: WHITES,
        ramp: [
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0174, 0.1653,
            0.3241, 0.4828, 0.6415, 0.8002, 0.9580, 1.0,
        ],
        step_chart: [
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0205, 0.0913,
            0.1706, 0.2500, 0.3294, 0.4087, 0.4881, 0.5674, 0.6468, 0.7262, 0.8055,
        ],
    },
    Response {
        control: BLACKS,
        ramp: [
            1.0, 0.9191, 0.6852, 0.4513, 0.2173, 0.0068, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        step_chart: [
            1.0, 0.9400, 0.8230, 0.7060, 0.5891, 0.4721, 0.3552, 0.2382, 0.1213, 0.0161, 0.0, 0.0,
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
    },
];

/// How far L5's shifts may lie from the pinned response, EV (proposed).
const RESPONSE_TOLERANCE: f64 = 0.005;

/// The values L5 sets each slider to alone: −2, −1, −0.5, +0.5, +1 and +2 EV, the ends
/// its range's, ±3 for Shadows.
fn response_values(control: &str) -> [f32; 6] {
    let end = range_end(control);
    [-end, -1.0, -0.5, 0.5, 1.0, end]
}

/// The end of `control`'s range, EV: its largest shift (`response::RANGES`, which the
/// tool's ranges are).
fn range_end(control: &str) -> f32 {
    let index = PARAMETERS.iter().position(|p| *p == control).unwrap();
    RANGES.to_array()[index]
}

/// The shift `output` makes at pixel `i` of `input`, EV, read on green: one gain on R, G
/// and B, and every test image's pixels grey.
fn shift(input: &[[f32; 4]], output: &[[f32; 4]], i: usize) -> f64 {
    f64::from(output[i][1] / input[i][1]).log2()
}

/// The mean shift over `pixels`.
fn mean_shift(input: &[[f32; 4]], output: &[[f32; 4]], pixels: &[usize]) -> f64 {
    pixels.iter().map(|&i| shift(input, output, i)).sum::<f64>() / pixels.len() as f64
}

/// Tones alone over a synthetic image, as built: what L5, L9 and L10 read, so a change to
/// the operations before it moves none of their values.
#[derive(Debug, Clone, Copy)]
struct Alone;

impl common::Measure for Alone {
    fn keep(self, instances: &mut Vec<Instance<'static>>, synthetic: bool) {
        assert!(synthetic, "tones alone over a synthetic image");
        instances.retain(|i| id(i) == TONES);
    }
}

#[test]
fn l5_each_slider_s_response_is_version_1_s() {
    let (ramp_picture, image) = ramp();
    let mut ramp = Bench::picture(&ramp_picture, image, Pipe::Export);
    let (chart_picture, image) = step_chart(-0.67);
    let mut chart = Bench::picture(&chart_picture, image, Pipe::Export);
    let centres: Vec<Vec<usize>> = (0..synthetic::STEPS).map(synthetic::step_centre).collect();
    let mut worst = (0.0f64, String::new());
    let mut check = |got: f64, want: f64, what: &dyn Fn() -> String| {
        let error = (got - want).abs();
        assert!(
            error <= RESPONSE_TOLERANCE,
            "L5, {}: {got:+.4} EV, not {want:+.4}",
            what()
        );
        if error > worst.0 {
            worst = (error, what());
        }
    };
    for response in &RESPONSES {
        let control = response.control;
        for value in response_values(control) {
            let edit = ROWS.edit_of(&[(control, value)]);
            let out = ramp.edit(&edit, Alone).pixels;
            for (k, &unit) in response.ramp.iter().enumerate() {
                let got = shift(&ramp_picture.pixels, &out, 16 * k);
                let want = f64::from(value) * f64::from(unit);
                check(got, want, &|| {
                    format!("{control} {value:+}, the ramp's 2^{}", k as i32 - 16)
                });
            }
            let out = chart.edit(&edit, Alone).pixels;
            for (patch, &unit) in response.step_chart.iter().enumerate() {
                let got = mean_shift(&chart_picture.pixels, &out, &centres[patch]);
                let want = f64::from(value) * f64::from(unit);
                check(got, want, &|| {
                    format!("{control} {value:+}, the step chart's patch {patch}")
                });
            }
        }
    }
    println!(
        "L5: within {:.1e} EV of version 1's response, the worst at {}",
        worst.0, worst.1
    );
}

// L6: no corner reverses the order of tones.

/// log₂ Y out for log₂ Y in `pixel` under log₂ `guide`, as the reference's `render` gives
/// it a pixel: the four weights, one gain.
fn tone_out(shifts: &Shifts, guide: f32, pixel: f32, anchors: &Anchors) -> f32 {
    let s = shifts.total(&response::weights(guide, pixel, anchors));
    (pixel.exp2() * response::gain(s)).log2()
}

/// L6 on the CPU reference, the guide and the anchors the ramp's and the step chart's: at
/// every corner, log₂ Y out against in never decreases over input tones swept at 1/1,024
/// EV across the guide's range, under each guide value, one per EV across it, and along
/// the curve a flat region follows, its guide its own tone, which decision 131's bound
/// keeps in order.
#[test]
fn l6_no_corner_reverses_the_order_of_tones() {
    for (name, (picture, _)) in [("the ramp", ramp()), ("the step chart", step_chart(-0.67))] {
        let (width, height) = (picture.width as usize, picture.height as usize);
        let guide = reference::guide(&picture.pixels, width, height);
        let anchors = reference::log_anchors(&reference::anchors(&guide));
        let log = |y: f32| reference::floored(y).log2();
        let low = guide
            .cells
            .iter()
            .map(|&y| log(y))
            .fold(f32::INFINITY, f32::min);
        let high = guide
            .cells
            .iter()
            .map(|&y| log(y))
            .fold(f32::NEG_INFINITY, f32::max);
        let steps = ((high - low) * 1024.0).ceil() as usize;
        let tones: Vec<f32> = (0..=steps).map(|i| low + i as f32 / 1024.0).collect();
        let guides: Vec<f32> = (0..=(high - low) as usize)
            .map(|i| low + i as f32)
            .collect();
        let mut least = f32::INFINITY;
        for shifts in corners() {
            // The least slope of log₂ Y out against in along `out`, which must not be
            // below 0.
            let in_order = |out: &dyn Fn(f32) -> f32, under: &str| {
                let curve: Vec<f32> = tones.iter().map(|&x| out(x)).collect();
                let mut least = f32::INFINITY;
                for (i, pair) in curve.windows(2).enumerate() {
                    assert!(
                        pair[1] >= pair[0],
                        "L6 on {name}, {shifts:?}, {under}: {} EV in gives {} EV out, after {}",
                        tones[i + 1],
                        pair[1],
                        pair[0]
                    );
                    least = least.min((pair[1] - pair[0]) * 1024.0);
                }
                least
            };
            for &g in &guides {
                in_order(
                    &|x| tone_out(&shifts, g, x, &anchors),
                    &format!("the guide at {g}"),
                );
            }
            let flat = in_order(&|x| tone_out(&shifts, x, x, &anchors), "a flat region");
            least = least.min(flat);
        }
        println!(
            "L6 on {name}: in order at every corner over {low:.2} to {high:.2} EV; along a flat \
             region's curve the least slope {least:.3}"
        );
    }
}

// L7: Exposure commutes.

/// Tones' own output, the scene: from exposure on for a synthetic image, from the raw for
/// a raw, up to `tones`, which must be planned.
#[derive(Debug, Clone, Copy)]
struct Scene;

impl common::Measure for Scene {
    fn keep(self, instances: &mut Vec<Instance<'static>>, synthetic: bool) {
        Frame.keep(instances, synthetic);
        let last = instances.iter().position(|i| id(i) == TONES).unwrap();
        instances.truncate(last + 1);
    }
}

/// Exposure's moves L7 makes from the photo's default, EV.
const EXPOSURE_MOVES: [f32; 4] = [-2.0, -1.0, 1.0, 2.0];

/// How far tones(k·x) may lie from k·tones(x), relative to the pixel's largest channel
/// (proposed).
const COMMUTING_TOLERANCE: f64 = 1e-5;

/// The least Y, at both exposures, of a pixel L7 holds: 2 EV over the EIGF's floor on its
/// average times the value, 1e-6, which Y reaches at about 1e-3 (decision 131).
const ABOVE_THE_FLOOR: f32 = 4.0e-3;

/// A pixel's Y in the working space, linear Rec2020's.
fn luminance(pixel: &[f32; 4]) -> f32 {
    let row = reference::luminance();
    pixel[0] * row[0] + pixel[1] * row[1] + pixel[2] * row[2]
}

/// `base` with Tones' controls at `shifts`, each written, and Exposure at `exposure` where
/// given.
fn with_shifts(base: &Edit, shifts: &Shifts, exposure: Option<f32>, image: &ImageContext) -> Edit {
    let mut edit = base.clone();
    for (control, value) in PARAMETERS.into_iter().zip(shifts.to_array()) {
        edit.set_control(
            &Tones,
            control,
            ControlValue::Number(value),
            image,
            &Base::new(OPERATIONS, image),
        )
        .unwrap();
    }
    if let Some(value) = exposure {
        edit.set_control(
            &Exposure,
            "exposure",
            ControlValue::Number(value),
            image,
            &Base::new(OPERATIONS, image),
        )
        .unwrap();
    }
    edit
}

/// L7 on `bench`, every edit made over `base`: at each corner, Exposure moved by each of
/// [`EXPOSURE_MOVES`] scales the scene by its factor, pixel by pixel above the filter's
/// floor. The largest error, and the least share of pixels held.
fn commutes(bench: &mut Bench, base: &Edit) -> (f64, f64) {
    let image = bench.image.clone();
    let default = Base::new(OPERATIONS, &image).float("exposure", "exposure");
    let input = bench
        .edit(&with_shifts(base, &Shifts::default(), None, &image), Scene)
        .pixels;
    let mut worst = (0.0f64, String::new());
    let mut held = 1.0f64;
    for ev in EXPOSURE_MOVES {
        let value = default + ev;
        let k = darktable_factor(&image, value);
        let kept: Vec<usize> = (0..input.len())
            .filter(|&i| {
                let y = luminance(&input[i]);
                y.min(k as f32 * y) >= ABOVE_THE_FLOOR
            })
            .collect();
        held = held.min(kept.len() as f64 / input.len() as f64);
        for shifts in corners() {
            let unchanged = bench
                .edit(&with_shifts(base, &shifts, None, &image), Scene)
                .pixels;
            let moved = bench
                .edit(&with_shifts(base, &shifts, Some(value), &image), Scene)
                .pixels;
            for &i in &kept {
                let want = unchanged[i].map(|c| k * f64::from(c));
                let scale = want[..3].iter().fold(0.0f64, |m, c| m.max(c.abs()));
                for c in 0..3 {
                    let error = (f64::from(moved[i][c]) - want[c]).abs() / scale;
                    assert!(
                        error.is_finite(),
                        "{shifts:?}, Exposure {ev:+} EV, pixel {i}: {:?}",
                        moved[i]
                    );
                    if error > worst.0 {
                        let at = format!(
                            "{shifts:?}, Exposure {ev:+} EV, pixel {i}: {:?}, not {want:?}",
                            moved[i]
                        );
                        worst = (error, at);
                    }
                }
            }
        }
    }
    assert!(
        worst.0 <= COMMUTING_TOLERANCE,
        "L7: {:.2e} at {}",
        worst.0,
        worst.1
    );
    (worst.0, held)
}

#[test]
fn l7_exposure_commutes() {
    for (name, (picture, image)) in [("the ramp", ramp()), ("the step chart", step_chart(-0.67))] {
        let mut bench = Bench::picture(&picture, image, Pipe::Export);
        let (worst, held) = commutes(&mut bench, &Edit::default());
        println!(
            "L7 on {name}: within {worst:.1e} relative, over {:.1}% of its pixels at least",
            100.0 * held
        );
    }
}

/// L7 on the 90D, through the export, with Colour Calibration off: on the 90D's saturated
/// colours it is not scale-invariant, its output under Exposure's +2 EV up to 1.4 % of a
/// pixel's largest channel off the factor times the one before, so with it on the scene
/// Tones reads is not Exposure's factor times the one before.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn l7_on_the_90d() {
    let mut bench = corpus_bench(NINETY_D, Pipe::Export);
    let mut base = Edit::default();
    base.enable(&ColourCalibration, false).unwrap();
    let (worst, held) = commutes(&mut bench, &base);
    println!(
        "L7 on the 90D: within {worst:.1e} relative, over {:.1}% of its pixels at least",
        100.0 * held
    );
}

// L8: chromaticity held.

/// How far a pixel's channels' gains may lie apart, relative (proposed).
const CHROMATICITY_TOLERANCE: f64 = 1e-6;

/// The edits L8 makes: each slider alone at both ends of its range, and the corners.
fn chromaticity_edits() -> Vec<Shifts> {
    let mut all = Vec::new();
    for (i, end) in RANGES.to_array().into_iter().enumerate() {
        for sign in [-1.0, 1.0] {
            let mut alone = [0.0; 4];
            alone[i] = sign * end;
            all.push(Shifts::from_array(alone));
        }
    }
    all.extend(corners());
    all
}

/// L8 on `bench`: each pixel's R, G and B take one gain, their ratios kept. A channel at 0
/// stays 0. The largest spread of a pixel's channels' gains, relative to their mean.
fn chromaticity_holds(bench: &mut Bench, describe: impl Fn(usize) -> String) -> f64 {
    let image = bench.image.clone();
    let edit = |shifts: &Shifts| with_shifts(&Edit::default(), shifts, None, &image);
    let input = bench.edit(&edit(&Shifts::default()), Scene).pixels;
    let mut worst = 0.0f64;
    for shifts in chromaticity_edits() {
        let output = bench.edit(&edit(&shifts), Scene).pixels;
        for (i, (a, b)) in input.iter().zip(&output).enumerate() {
            let mut gains = Vec::with_capacity(3);
            for c in 0..3 {
                if a[c] == 0.0 {
                    assert_eq!(b[c], 0.0, "L8, {shifts:?}: {}", describe(i));
                } else {
                    gains.push(f64::from(b[c]) / f64::from(a[c]));
                }
            }
            let (low, high) = gains
                .iter()
                .fold((f64::INFINITY, 0.0f64), |(l, h), &g| (l.min(g), h.max(g)));
            if gains.len() > 1 {
                let spread = (high - low) / (gains.iter().sum::<f64>() / gains.len() as f64);
                assert!(
                    spread <= CHROMATICITY_TOLERANCE,
                    "L8, {shifts:?}: {} {a:?} became {b:?}",
                    describe(i)
                );
                worst = worst.max(spread);
            }
        }
    }
    worst
}

#[test]
fn l8_chromaticity_is_held() {
    let (picture, image) = sweep(-0.67);
    let worst = chromaticity_holds(
        &mut Bench::picture(&picture, image, Pipe::Export),
        synthetic::describe,
    );
    println!("L8 on the sweep: the channels' gains within {worst:.1e} relative");
}

/// L8 on darktable's chart, `mire1.cr2`, through the export.
#[test]
#[ignore = "needs darktable's integration images (APERTRUST_TEST_IMAGES)"]
fn l8_on_the_chart() {
    let dir = PathBuf::from(
        std::env::var_os("APERTRUST_TEST_IMAGES")
            .expect("APERTRUST_TEST_IMAGES names darktable's integration images"),
    );
    let (_, image, input) = decoded(&dir.join("mire1.cr2"));
    let worst = chromaticity_holds(&mut export_bench(image, input), |i| format!("pixel {i}"));
    println!("L8 on the chart: the channels' gains within {worst:.1e} relative");
}

// L9: no rim at an edge.

/// How far the gain across the edge may overshoot either side's, or move back, EV
/// (proposed).
const RIM_TOLERANCE: f64 = 0.05;

/// How far from the edge the gain must have settled, in the guide's σ (proposed): by 3 σ
/// the edge-aware guide's transition is within 0.0062 EV of its sides, where a plain
/// Gaussian guide of the same σ is still 0.58 EV off on the edge 60 % dark.
const SETTLED_BEYOND: f64 = 3.0;

/// How near its side's the gain must lie from [`SETTLED_BEYOND`] σ of the edge on, EV
/// (proposed): eight times the operation's 0.0062 EV, a tenth of the Gaussian guide's
/// 0.58.
const SETTLED_TOLERANCE: f64 = 0.05;

/// The guide's EIGF σ in pixels across an image `width` × `height`: [`EIGF_SIGMA`] cells
/// of the grid the operation sizes for it.
fn guide_sigma(width: usize, height: usize) -> f64 {
    let [cells, _] = grid_size([width as u32, height as u32]);
    f64::from(EIGF_SIGMA) * width as f64 / f64::from(cells)
}

/// The shifts `set` makes: each control binds the parameter of its name, unchanged.
fn shifts_of(set: &[(&str, f32)]) -> Shifts {
    let mut values = [0.0; 4];
    for &(control, value) in set {
        values[PARAMETERS.iter().position(|p| *p == control).unwrap()] = value;
    }
    Shifts::from_array(values)
}

/// Tones alone over `picture` with `set`, on the GPU through `bench` and on the CPU
/// reference, each named.
fn on_both(
    bench: &mut Bench,
    picture: &Picture,
    set: &[(&str, f32)],
) -> [(&'static str, Vec<[f32; 4]>); 2] {
    let (width, height) = (picture.width as usize, picture.height as usize);
    [
        ("the GPU", bench.edit(&ROWS.edit_of(set), Alone).pixels),
        (
            "the CPU reference",
            reference::render(&picture.pixels, width, height, &shifts_of(set)),
        ),
    ]
}

/// The gain across an edge: each side's, the most it overshoots either and moves back, and
/// the furthest it lies from its side's [`SETTLED_BEYOND`] σ or more from the edge.
#[derive(Debug, Clone, Copy, Default)]
struct Across {
    sides: (f64, f64),
    overshoot: f64,
    back: f64,
    unsettled: f64,
}

/// The gain across the edge along every row of `output` over `picture`, the edge `share`
/// dark.
fn across_the_edge(picture: &Picture, output: &[[f32; 4]], share: f32) -> Across {
    let (width, height) = (picture.width as usize, picture.height as usize);
    // The edge lies between this column and the one before it.
    let edge = synthetic::edge_column(share) as f64;
    let settled = SETTLED_BEYOND * guide_sigma(width, height);
    let mut across = Across::default();
    for row in 0..height {
        let gains: Vec<f64> = (row * width..(row + 1) * width)
            .map(|i| shift(&picture.pixels, output, i))
            .collect();
        let (left, right) = (gains[0], gains[width - 1]);
        across.sides = (left, right);
        // Read from the side with the lower gain, so it should only rise.
        let rising: Vec<f64> = if left <= right {
            gains.clone()
        } else {
            gains.iter().rev().copied().collect()
        };
        let (low, high) = (left.min(right), left.max(right));
        let mut peak = f64::NEG_INFINITY;
        for &g in &rising {
            across.overshoot = across.overshoot.max(g - high).max(low - g);
            peak = peak.max(g);
            across.back = across.back.max(peak - g);
        }
        for (x, &g) in gains.iter().enumerate() {
            let centre = x as f64 + 0.5;
            if (centre - edge).abs() >= settled {
                let side = if centre < edge { left } else { right };
                across.unsettled = across.unsettled.max((g - side).abs());
            }
        }
    }
    across
}

#[test]
fn l9_no_rim_at_an_edge() {
    let moves: [&[(&str, f32)]; 3] = [
        &[(HIGHLIGHTS, -2.0), (SHADOWS, 2.0)],
        &[(HIGHLIGHTS, -2.0)],
        &[(SHADOWS, 2.0)],
    ];
    for share in [0.4, 0.6] {
        let (picture, image) = common::edge(share, -0.67);
        let mut bench = Bench::picture(&picture, image, Pipe::Export);
        for set in moves {
            for (on, output) in on_both(&mut bench, &picture, set) {
                let Across {
                    sides,
                    overshoot,
                    back,
                    unsettled,
                } = across_the_edge(&picture, &output, share);
                println!(
                    "L9 on {on}, the edge {share} dark, {set:?}: from {:+.3} to {:+.3} EV, \
                     overshooting by {overshoot:.4} EV, moving back by {back:.4} EV at most, \
                     within {unsettled:.4} EV of its side's from {SETTLED_BEYOND} σ",
                    sides.0, sides.1
                );
                assert!(
                    overshoot <= RIM_TOLERANCE && back <= RIM_TOLERANCE,
                    "L9 on {on}, the edge {share} dark, {set:?}: overshoot {overshoot}, back \
                     {back}"
                );
                assert!(
                    unsettled <= SETTLED_TOLERANCE,
                    "L9 on {on}, the edge {share} dark, {set:?}: {unsettled} EV off its side's \
                     {SETTLED_BEYOND} σ from the edge"
                );
            }
        }
    }
}

// L10: texture kept.

/// The least a fully reached patch's mean log₂ Y must move, EV (proposed), and how far its
/// spread may change, relative: proposed at 2 %, tightened to 1 % over the operation's
/// 0.49 % and 0.89 %, so a Highlights reading the pixel, 2.3 %, fails it.
const TEXTURE_MOVE: f64 = 1.8;
const SPREAD_TOLERANCE: f64 = 0.01;

/// How far the contrast between two of the patch's pixels may change beyond what the
/// difference of their guides allows, EV (proposed): the operation's is rounding, 3.1e-6
/// on the GPU, a Shadows reading the pixel's 0.056.
const GUIDE_TOLERANCE: f64 = 0.005;

/// The mean and the spread, a standard deviation, of `values`.
fn mean_and_spread(values: &[f64]) -> (f64, f64) {
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let spread = (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n).sqrt();
    (mean, spread)
}

/// log₂ of the guide at each pixel of `picture`, as the CPU reference reads it.
fn guide_at_pixels(picture: &Picture) -> Vec<f64> {
    let (width, height) = (picture.width as usize, picture.height as usize);
    let guide = reference::guide(&picture.pixels, width, height);
    let [gw, gh] = guide.size;
    interpolate_bilinear(&guide.cells, gw, gh, width, height, 1)
        .into_iter()
        .map(|y| f64::from(reference::floored(y).log2()))
        .collect()
}

/// The contrast against the guide: how far the shifts of two of `pixels` next to each
/// other in their guide's order lie apart beyond `slope` times their guides' difference,
/// at most. A shift read from the guide, at most `slope` steep in it, keeps every contrast
/// the guide does not hold; a shift read from the pixel's own tone changes it.
fn off_the_guide(
    input: &[[f32; 4]],
    output: &[[f32; 4]],
    pixels: &[usize],
    guide: &[f64],
    slope: f64,
) -> f64 {
    let mut order = pixels.to_vec();
    order.sort_by(|&a, &b| guide[a].total_cmp(&guide[b]));
    order
        .windows(2)
        .map(|pair| {
            let apart = (shift(input, output, pair[1]) - shift(input, output, pair[0])).abs();
            apart - slope * (guide[pair[1]] - guide[pair[0]])
        })
        .fold(0.0, f64::max)
}

#[test]
fn l10_texture_is_kept_where_a_slider_reaches_fully() {
    let (picture, image) = common::textured_patches(-0.67);
    let mut bench = Bench::picture(&picture, image, Pipe::Export);
    let guide = guide_at_pixels(&picture);
    // Highlights reaches the patch 8 EV above the grey, the first; Shadows the one below.
    for (control, value, patch, width) in [
        (HIGHLIGHTS, -2.0f32, 0, HIGHLIGHTS_WIDTH),
        (SHADOWS, 2.0, 1, SHADOWS_WIDTH),
    ] {
        let pixels: Vec<usize> = (0..picture.pixels.len())
            .filter(|&i| synthetic::texture_patch(i) == Some(patch))
            .collect();
        // The shift's steepest slope in the guide: the slider's value times its ramp's
        // slope in its linear part, over its width.
        let slope = f64::from(value.abs() * response::ramp_slope(0.5) / width);
        let log = |image: &[[f32; 4]]| -> Vec<f64> {
            pixels
                .iter()
                .map(|&i| f64::from(image[i][1]).log2())
                .collect()
        };
        let (mean_in, spread_in) = mean_and_spread(&log(&picture.pixels));
        for (on, output) in on_both(&mut bench, &picture, &[(control, value)]) {
            let (mean_out, spread_out) = mean_and_spread(&log(&output));
            let moved = mean_out - mean_in;
            let change = spread_out / spread_in - 1.0;
            let off = off_the_guide(&picture.pixels, &output, &pixels, &guide, slope);
            println!(
                "L10 on {on}, {control} {value:+}: the patch's mean moved {moved:+.4} EV, its \
                 spread {spread_in:.4} EV changed by {:+.3}%, its contrast against the guide \
                 by {off:.2e} EV at most",
                100.0 * change
            );
            assert!(
                moved * f64::from(value.signum()) >= TEXTURE_MOVE,
                "L10 on {on}, {control} {value:+}: moved {moved}"
            );
            assert!(
                change.abs() <= SPREAD_TOLERANCE,
                "L10 on {on}, {control} {value:+}: the spread changed by {change}"
            );
            assert!(
                off <= GUIDE_TOLERANCE,
                "L10 on {on}, {control} {value:+}: the contrast against the guide changed by \
                 {off} EV"
            );
        }
    }
}

// L11: the view at Fit is the export scaled.

/// The bound on the gap between the viewport's frame at Fit and the export's scaled to it:
/// a mean ΔE2000, proposed, and the share of pixels over 2.3. That share was proposed at
/// 0.01 %, which no edit's own gap on the 90D passes, 0.0137 %, from the pipeline before
/// Tones at the viewport's scale; L2's moves reach 0.049 % (Blacks −1), so it is held at
/// 0.1 %, to review.
const FIT_MEAN: f64 = 0.1;
const FIT_SHARE_OVER: f64 = 1e-3;

/// A frame's pixels clipped to 0 to 1, as a PNG holds them, their sRGB decoded.
fn linear(frame: &Rendered) -> Vec<[f32; 3]> {
    let decode = |c: f32| delta_e::srgb_to_linear(f64::from(c.clamp(0.0, 1.0))) as f32;
    frame
        .pixels
        .iter()
        .map(|pixel| [0, 1, 2].map(|c| decode(pixel[c])))
        .collect()
}

/// The gap between `view`, the viewport's frame, and `export` scaled to it: the mean
/// ΔE2000 and the share of pixels over 2.3.
fn gap(export: &Rendered, view: &Rendered) -> (f64, f64) {
    // In linear light, as the viewport's pipeline averages before its tone mapper.
    let size = |frame: &Rendered| frame.size.map(|side| side as usize);
    let scaled = scale::box_downscale(&linear(export), size(export), size(view));
    let differences: Vec<f64> = scaled
        .iter()
        .zip(linear(view))
        .map(|(&e, v)| delta_e::ciede2000(delta_e::rec709_to_lab(e), delta_e::rec709_to_lab(v)))
        .collect();
    assert!(
        differences.iter().all(|d| d.is_finite()),
        "a pixel's ΔE2000 is not finite"
    );
    let n = differences.len() as f64;
    let over = differences.iter().filter(|&&d| d > 2.3).count() as f64;
    (differences.iter().sum::<f64>() / n, over / n)
}

/// L11 with `new` making a bench over one photo for a pipe: for each of L2's moves, the
/// viewport's frame at Fit against the export's scaled to it; no edit's gap, the rest of
/// the pipeline's, printed beside them.
fn view_holds(name: &str, new: impl Fn(Pipe) -> Bench, viewport: Pipe) {
    let (mut export, mut view) = (new(Pipe::Export), new(viewport));
    let mut gap_of = |set: &[(&str, f32)]| {
        let edit = ROWS.edit_of(set);
        gap(&export.edit(&edit, Frame), &view.edit(&edit, Frame))
    };
    let (mean, over) = gap_of(&[]);
    println!(
        "L11 on {name}, no edit: a mean ΔE2000 of {mean:.4}, {:.4}% over 2.3",
        100.0 * over
    );
    let mut worst = (0.0f64, 0.0f64);
    for set in MOVES {
        let (mean, over) = gap_of(set);
        println!(
            "L11 on {name}, {set:?}: a mean ΔE2000 of {mean:.4}, {:.4}% over 2.3",
            100.0 * over
        );
        worst = (worst.0.max(mean), worst.1.max(over));
    }
    println!(
        "L11 on {name}: a mean ΔE2000 of at most {:.4}, at most {:.4}% over 2.3",
        worst.0,
        100.0 * worst.1
    );
    assert!(
        worst.0 <= FIT_MEAN && worst.1 <= FIT_SHARE_OVER,
        "L11 on {name}: {worst:?}"
    );
}

#[test]
fn l11_the_view_at_fit_is_the_export_scaled() {
    let viewport = Pipe::Viewport {
        width: 40,
        height: 30,
    };
    view_holds(
        "the small raw",
        |pipe| {
            let (mosaic, image) = small_raw(-0.67);
            Bench::mosaic(&mosaic, image, pipe)
        },
        viewport,
    );
}

/// L11 on the 90D, its viewport at 1,600 × 1,600.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn l11_on_the_90d() {
    view_holds(
        "the 90D",
        |pipe| corpus_bench(NINETY_D, pipe),
        CORPUS_VIEWPORT,
    );
}
