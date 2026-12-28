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

//! Curves' invariants (`docs/tools/curves.md`, Invariants), one test per row, each named
//! after its row: T0, T1, T4 to T8, T11, T16 and T17 on the Luma tab, T4 and T5 for each
//! Preserve colours option, T21, T23 to T27 on the tabs together, and T30, Works on
//! (decision 151); and a switched tool's (decision 32): T0 off and on at darktable's
//! defaults. The synthetic ramp and sweep run on CI's software GPUs:
//!
//! ```sh
//! cargo test --release -p apertrust-tools --test curves -- --nocapture
//! ```
//!
//! Synthetic images enter after demosaic, already in the working space. A row that reads
//! the tool's output plans RGB curve's instances alone on the image, so the curves see the
//! image as it is, and compares it with the image; a row that reads the frame runs the
//! pipeline from exposure on, leaving colorin out, RGB curve before AgX as in darktable
//! (decision 22), or after it on Final tones (decision 151), and reads colorout's output
//! before it is rounded to 8 bits.

#[expect(
    dead_code,
    reason = "Curves' rows read neither Tones' synthetic images nor a frame's size"
)]
mod common;
mod corpus;
#[expect(
    dead_code,
    reason = "Curves' rows read neither darktable's chart nor the corpus nor older edits"
)]
mod switched;

use apertrust_color::RgbNorm;
use apertrust_engine::edit::{self, Edit};
use apertrust_engine::pipeline::{Instance, Pipe};
use apertrust_operations::OPERATIONS;
use apertrust_operations::rgbcurve;
use apertrust_plugin::{ImageContext, ParamValues};
use apertrust_tools::pick::{PickKeys, Reading, Stats};
use apertrust_tools::processing::curves::{
    self, BLUE, BLUE_SHAPE, CAPTURED_LIGHT, CHANNELS_MIDDLE_GREY, CORNERS, Curves, FINAL_TONES,
    GREEN, GREEN_SHAPE, LUMA, LUMA_MIDDLE_GREY, LUMA_SHAPE, LUMINANCE, LumaCurve, NORMS, PLACES,
    PRESERVE, RED, RED_SHAPE, RGB, RGB_MIDDLE_GREY, RGB_SHAPE, WORKS_ON,
};
use apertrust_tools::{Base, ControlValue, MAX_POINTS, MIN_GAP, ProcessingTool, TOOLS};
use golden::synthetic;

use common::{
    BEFORE_THE_WORKING_SPACE, Bench, Jump, Picture, Rendered, exact, extended_ramp, id, jump,
    profile, raw_context, same_pixels, small_raw, sweep,
};
use switched::Rows;

/// The rows every switched tool's table has the same way ([`switched::Rows`]).
const ROWS: Rows = Rows {
    tool: &Curves,
    letter: "T",
};

/// The ramp (`docs/tools/README.md`, Test images): neutral greys one per 1/16 EV from
/// 2⁻¹⁶ to 2⁴, then the greys whose lightness is each of `lightness`, as the curve's axis
/// reads them. One row.
fn ramp_with(lightness: &[f32]) -> (Picture, ImageContext) {
    let then: Vec<f32> = lightness
        .iter()
        .map(|&x| profile().uncompensate_middle_grey(x))
        .collect();
    common::ramp(&then, 0.0)
}

fn ramp() -> (Picture, ImageContext) {
    ramp_with(&[])
}

/// What a row reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Measure {
    /// RGB curve's output, its instances planned alone on the image.
    Tool,
    /// The output, colorout's.
    Frame,
}

impl common::Measure for Measure {
    fn keep(self, instances: &mut Vec<Instance<'static>>, synthetic: bool) {
        match self {
            Measure::Tool => instances.retain(|i| id(i) == RGB_CURVE),
            Measure::Frame => {
                instances.retain(|i| !(synthetic && BEFORE_THE_WORKING_SPACE.contains(&id(i))))
            }
        }
    }
}

const RGB_CURVE: &str = "rgbcurve";

impl Bench {
    /// The first step (row T1): Luma's instance at its own defaults, the identity, linked,
    /// preserving colours by luminance, with middle grey in the centre as darktable's
    /// presets have it, the binding's output with each value explicit, over an unedited
    /// photo.
    fn first_step(&self, measure: Measure) -> Vec<Instance<'static>> {
        let mut params = ParamValues::new();
        for setting in curves::luma(&CORNERS, LUMINANCE) {
            assert_eq!(setting.instance, 0);
            params.set(setting.param, setting.value.clone());
        }
        let mut instances = edit::instances(&Edit::default(), OPERATIONS, TOOLS, &self.image)
            .all()
            .unwrap();
        instances.push(Instance {
            operation: apertrust_operations::operation(RGB_CURVE).unwrap(),
            params,
            number: 0,
            second_slot: false,
        });
        self.keep(instances, measure)
    }

    /// The Luma curve through `points`, middle grey in the centre, preserving colours by
    /// option `preserve`.
    fn curve(&mut self, points: &[[f32; 2]], preserve: u32, measure: Measure) -> Rendered {
        self.edit(&curve_edit(points, preserve), measure)
    }
}

/// `control` set to `value` in `edit`, with its follow writes, as the session sets it.
fn set(edit: &mut Edit, control: &str, value: ControlValue) {
    let before = edit.clone();
    let image = common::photo();
    edit.set_control(
        &Curves,
        control,
        value,
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
    let written = [Curves.definition().control(control).unwrap().id];
    edit.follow(
        &before,
        &Curves,
        &written,
        &image,
        &Base::new(OPERATIONS, &image),
    )
    .unwrap();
}

/// An edit with the Luma curve through `points`, middle grey in the centre as darktable's
/// presets have it, preserving colours by option `preserve` when it is not the default.
fn curve_edit(points: &[[f32; 2]], preserve: u32) -> Edit {
    let mut edit = Edit::default();
    set(&mut edit, LUMA_MIDDLE_GREY, ControlValue::Bool(true));
    set(&mut edit, LUMA, ControlValue::Points(points.to_vec()));
    if preserve != LUMINANCE {
        set(&mut edit, PRESERVE, ControlValue::Choice(preserve));
    }
    edit
}

/// An edit with each of `set` written, as a script writes them, with no follow write.
fn edit_of(set: &[(&str, ControlValue)]) -> Edit {
    let mut edit = Edit::default();
    for (control, value) in set {
        edit.set_control(
            &Curves,
            control,
            value.clone(),
            &common::photo(),
            &Base::new(OPERATIONS, &common::photo()),
        )
        .unwrap();
    }
    edit
}

/// A working-space pixel's luminance, from the working space's luminance row, as the
/// curve's luminance norm reads it.
fn luminance(pixel: [f32; 4]) -> f32 {
    let row = profile().rgb_to_xyz_d50[1];
    row[0] * pixel[0] + row[1] * pixel[1] + row[2] * pixel[2]
}

/// Where a pixel's luminance sits on the curve's axis: its lightness, 0.5 at middle grey.
fn axis(pixel: [f32; 4]) -> f32 {
    profile().compensate_middle_grey(luminance(pixel))
}

/// darktable's presets the rows draw (`rgbcurve.c`, `init_presets`), in lightness as they
/// store them, with one point at (0.25, 0.35), each with its ends at the corners.
const CURVES: [(&str, &[[f32; 2]]); 4] = [
    (
        "contrast medium (linear)",
        &[
            [0.0, 0.0],
            [0.08, 0.06],
            [0.17, 0.14],
            [0.5, 0.5],
            [0.83, 0.86],
            [0.92, 0.94],
            [1.0, 1.0],
        ],
    ),
    (
        "contrast high (linear)",
        &[
            [0.0, 0.0],
            [0.08, 0.04],
            [0.17, 0.11],
            [0.5, 0.5],
            [0.83, 0.89],
            [0.92, 0.96],
            [1.0, 1.0],
        ],
    ),
    (
        "contrast compression",
        &[
            [0.0, 0.0],
            [0.003862, 0.007782],
            [0.076613, 0.156182],
            [0.169355, 0.290352],
            [0.774194, 0.773852],
            [1.0, 1.0],
        ],
    ),
    ("one point", &[[0.0, 0.0], [0.25, 0.35], [1.0, 1.0]]),
];

/// Preserve colours' option called `name`.
fn option(name: &str) -> u32 {
    NORMS.iter().position(|norm| *norm == name).unwrap() as u32
}

/// The options whose measure of a grey is its value, so greys render as the rendered
/// curve, and the two whose measure is a multiple of it: sum, 3 v, and norm, √3 v.
const GREYS_AS_DRAWN: [&str; 4] = ["luminance", "max_rgb", "average_rgb", "basic_power"];
const GREYS_SCALED: [&str; 2] = ["sum_rgb", "norm_rgb"];

/// A straight curve with points on the diagonal.
const DIAGONAL: [[f32; 2]; 4] = [[0.0, 0.0], [0.25, 0.25], [0.5, 0.5], [1.0, 1.0]];

// T0: every tab at the identity.

/// Edits whose every value is at its default: Luma's curve written out at its default,
/// and RGB's, Red's, Green's and Blue's straight curves with points on the diagonal, which
/// run no instance of their own, and the controls kept untouched.
fn straight_edits() -> Vec<Edit> {
    let mut edits = vec![edit_of(&[(LUMA, ControlValue::Points(CORNERS.to_vec()))])];
    for curve in [RGB, RED, GREEN, BLUE] {
        edits.push(edit_of(&[(curve, ControlValue::Points(DIAGONAL.to_vec()))]));
    }
    let mut kept = Edit::default();
    for control in [LUMA, RGB, PRESERVE] {
        kept.keep(&Curves, control, true).unwrap();
    }
    edits.push(kept);
    edits
}

/// The tool on at darktable's defaults on `bench`'s image, through Luma's instance at
/// `rgbcurve`'s own defaults.
fn on_at_defaults(bench: &mut Bench) -> Rendered {
    let on = switched::on_at_defaults(&Curves, &bench.image);
    bench.edit(&on, Measure::Frame)
}

/// T0 on one pipeline, as the session renders: no edit, then RGB curve joining and
/// leaving the plan, then each edit at the defaults: on, as the tool on at darktable's
/// defaults; the controls kept alone, off, as no edit.
fn t0_holds(bench: &mut Bench) {
    let none = bench.edit(&Edit::default(), Measure::Frame);
    let joined = bench.first_step(Measure::Frame);
    bench.render(&joined);
    let on = on_at_defaults(bench);
    let base = Base::new(OPERATIONS, &bench.image);
    for edit in straight_edits() {
        if let Some(values) = edit.tool("curves") {
            let values = values
                .off_defaults(&Curves.defaults(&bench.image, &Base::new(OPERATIONS, &bench.image)));
            let bound = Curves.bind(&values, &bench.image, &base);
            assert!(
                bound.iter().all(|setting| setting.instance == 0),
                "{edit:?}"
            );
        }
        let expected = if edit.is_on(&Curves) { &on } else { &none };
        let straight = bench.edit(&edit, Measure::Frame);
        assert!(
            same_pixels(expected, &straight),
            "T0 on {:?}: {edit:?}",
            bench.pipe
        );
    }
}

/// T0, a switched tool's row 0: off, untouched, kept or holding values, it renders as
/// no edit.
#[test]
fn t0_off_renders_as_no_edit() {
    ROWS.off_renders_as_no_edit(ramp());
}

/// T0 on every corpus raw: off plans the very instances and cache keys no edit does.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn t0_on_the_corpus() {
    ROWS.off_on_the_corpus();
}

/// T0 on at darktable's defaults, on the CPU: the defaults made explicit bind RGB curve's
/// own, and on at them it plans `rgbcurve`'s instance 0 with no parameter set.
#[test]
fn t0_on_at_darktable_s_defaults_binds_the_operation_s_defaults() {
    switched::on_at_defaults_holds(&Curves, RGB_CURVE);
}

/// T0's edits at the defaults, on: as the tool on at darktable's defaults.
#[test]
fn t0_every_value_at_its_default_renders_as_on_at_darktable_s_defaults() {
    for pipe in [
        Pipe::Export,
        Pipe::Viewport {
            width: 40,
            height: 30,
        },
    ] {
        let (mosaic, image) = small_raw(0.0);
        t0_holds(&mut Bench::mosaic(&mosaic, image, pipe));
    }
    for (picture, image) in [ramp(), sweep(0.0)] {
        t0_holds(&mut Bench::picture(&picture, image, Pipe::Export));
    }
}

// T1: the Luma curve's first step.

#[test]
fn t1_the_luma_curve_s_first_step_changes_no_pixel_beyond_the_curve_s_precision() {
    // The tool's output against its input: within 1e-5, relative above 1.
    for (name, (picture, image)) in [
        ("the ramp", ramp()),
        ("the extended ramp", extended_ramp(0.0)),
        ("the sweep", sweep(0.0)),
    ] {
        let mut bench = Bench::picture(&picture, image, Pipe::Export);
        let first = bench.first_step(Measure::Tool);
        let output = bench.render(&first);
        let mut worst = 0.0_f32;
        for (before, after) in picture.pixels.iter().zip(&output.pixels) {
            for c in 0..3 {
                let error = (after[c] - before[c]).abs() / before[c].abs().max(1.0);
                worst = worst.max(error);
            }
        }
        println!("T1 on {name}, the tool's output: at most {worst:.2e} off its input");
        assert!(worst <= 1e-5, "T1 on {name}: {worst:e}");
    }
    // The frame against the untouched frame: a max ΔE2000 of 0.01.
    let frames = |bench: &mut Bench| {
        let untouched = bench.edit(&Edit::default(), Measure::Frame);
        let first = bench.first_step(Measure::Frame);
        let first = bench.render(&first);
        jump(&untouched.pixels, &first.pixels, |_| true)
    };
    let (mosaic, image) = small_raw(0.0);
    let mut benches = vec![("the small raw", Bench::mosaic(&mosaic, image, Pipe::Export))];
    for (name, (picture, image)) in [("the ramp", ramp()), ("the sweep", sweep(0.0))] {
        benches.push((name, Bench::picture(&picture, image, Pipe::Export)));
    }
    for (name, mut bench) in benches {
        let Jump { max, mean, .. } = frames(&mut bench);
        println!("T1 on {name}, the frame: ΔE2000 mean {mean:.2e}, max {max:.2e}");
        assert!(max <= 0.01, "T1 on {name}: a max ΔE2000 of {max}");
    }
}

// T4 to T7 and T17: the Luma curve's points, on the tool's output; T4, T5 and T17 for
// each Preserve colours option.

/// Each grey the curve's output: where its input sits on the axis, and where its output
/// does.
fn on_the_axis(input: &Picture, output: &Rendered) -> Vec<(f32, f32)> {
    input
        .pixels
        .iter()
        .zip(&output.pixels)
        .map(|(&before, &after)| (axis(before), axis(after)))
        .collect()
}

/// T4 with Preserve colours on `norm`, for each of T4's curves on the ramp, with greys at
/// each node's input: the most a grey renders off each node, and off the rendered curve
/// between them, in axis units.
fn rendered_as_the_curve(norm: &str) -> Vec<(&'static str, f32, f32)> {
    let mut results = Vec::new();
    for (name, points) in CURVES {
        let nodes = points;
        let xs: Vec<f32> = nodes.iter().map(|node| node[0]).collect();
        let (picture, image) = ramp_with(&xs);
        let mut bench = Bench::picture(&picture, image, Pipe::Export);
        let output = bench.curve(points, option(norm), Measure::Tool);
        let drawn = LumaCurve::new(points).unwrap();
        let measured = on_the_axis(&picture, &output);
        // Through each node, at the greys whose lightness is each node's input.
        let mut at_nodes = 0.0_f32;
        for (&(_, y), node) in measured[measured.len() - nodes.len()..].iter().zip(nodes) {
            at_nodes = at_nodes.max((y - node[1]).abs());
        }
        // Between them as the rendered curve, wherever the ramp's greys fall.
        let mut between = 0.0_f32;
        for &(x, y) in &measured {
            if (0.0..=1.0).contains(&x) {
                between = between.max((y - drawn.at(x)).abs());
            }
        }
        println!(
            "T4 with {norm}, {name}: at most {at_nodes:.1e} off at the points, {between:.1e} between them"
        );
        results.push((name, at_nodes, between));
    }
    results
}

/// T4's bound, 2e-4 at the points and 1e-4 between them, with each of `norms`.
fn t4_holds(norms: &[&str]) {
    let mut failures = Vec::new();
    for norm in norms {
        for (name, at_nodes, between) in rendered_as_the_curve(norm) {
            if at_nodes > 2e-4 || between > 1e-4 {
                failures.push(format!(
                    "{norm}, {name}: {at_nodes} at the points, {between} between"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "T4: {failures:#?}");
}

#[test]
fn t4_luma_points_render_as_the_rendered_curve() {
    t4_holds(&GREYS_AS_DRAWN);
}

/// T4 with Preserve colours on sum or norm. Their measure of a grey v is 3v and √3·v, so
/// the grey renders C(3v)/3 and C(√3·v)/√3, not C(v), the rendered curve. Measured
/// on T4's curves, the worst of each: 0.073 to 0.19 of the axis off with sum, 0.044 to
/// 0.10 with norm, both largest on contrast high (docs/tools/curves.md, Results).
#[test]
#[ignore = "fails its bound with Preserve colours on sum and norm, whose greys do not render as the rendered curve: the user decides (docs/tools/curves.md, T4 and T17)"]
fn t4_luma_points_render_as_the_rendered_curve_with_sum_and_norm() {
    t4_holds(&GREYS_SCALED);
}

#[test]
fn t5_luma_points_scale_each_pixel_s_channels_alike_whatever_the_norm() {
    let (picture, image) = sweep(0.0);
    let mut bench = Bench::picture(&picture, image, Pipe::Export);
    let mut failures = Vec::new();
    for (preserve, norm) in NORMS.iter().enumerate() {
        for (name, points) in CURVES {
            let output = bench.curve(points, preserve as u32, Measure::Tool);
            let mut worst = (0.0_f64, 0);
            for (i, (before, after)) in picture.pixels.iter().zip(&output.pixels).enumerate() {
                if luminance(*before) <= 1e-6 {
                    continue;
                }
                // A channel at 0 stays 0 whatever the factor.
                let factors: Vec<f64> = (0..3)
                    .filter(|&c| before[c] != 0.0)
                    .map(|c| f64::from(after[c]) / f64::from(before[c]))
                    .collect();
                for c in (0..3).filter(|&c| before[c] == 0.0) {
                    assert_eq!(after[c], 0.0, "T5, {name}: {}", synthetic::describe(i));
                }
                let (low, high) = factors
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), &f| {
                        (l.min(f), h.max(f))
                    });
                let spread = (high - low) / high.abs().max(low.abs());
                if spread > worst.0 {
                    worst = (spread, i);
                }
            }
            println!(
                "T5 with {norm}, {name}: a channel spread of at most {:.1e}, at {}",
                worst.0,
                synthetic::describe(worst.1)
            );
            if worst.0 > 1e-6 {
                failures.push(format!(
                    "{norm}, {name}: {:e} at {}",
                    worst.0,
                    synthetic::describe(worst.1)
                ));
            }
        }
    }
    assert!(failures.is_empty(), "T5: {failures:#?}");
}

/// The norm RGB curve preserves colours by for Preserve colours' option `preserve`, as
/// the binding sets it.
fn norm_of(preserve: u32) -> RgbNorm {
    curves::luma(&CORNERS, preserve)
        .into_iter()
        .find_map(|setting| match (setting.param, setting.value) {
            ("preserve_colors", apertrust_plugin::Value::Choice(choice)) => {
                RgbNorm::from_darktable(choice as i32)
            }
            _ => None,
        })
        .unwrap()
}

/// An option's measure of a pixel (`RgbNorm::of`), read in f64, so that rounding the
/// measure here, where luminance's terms nearly cancel on colours beyond the gamut, does
/// not count against the row.
fn measure(norm: RgbNorm, pixel: [f32; 4]) -> f64 {
    let [r, g, b] = [pixel[0], pixel[1], pixel[2]].map(f64::from);
    let row = profile().rgb_to_xyz_d50[1].map(f64::from);
    let squares = r * r + g * g + b * b;
    match norm {
        RgbNorm::Luminance => row[0] * r + row[1] * g + row[2] * b,
        RgbNorm::Max => r.max(g).max(b),
        RgbNorm::Average | RgbNorm::None => (r + g + b) / 3.0,
        RgbNorm::Sum => r + g + b,
        RgbNorm::Norm => squares.sqrt(),
        RgbNorm::Power if squares > 0.0 => (r * r * r + g * g * g + b * b * b) / squares,
        RgbNorm::Power => 0.0,
    }
}

/// T17's bound: an option's measure of the output within 1e-5 of the curve of its
/// measure of the input, relative, on pixels whose measure is over 1e-6.
#[test]
fn t17_the_curve_acts_on_the_measure_each_option_names() {
    let mut failures = Vec::new();
    for (image_name, (picture, image)) in [("the ramp", ramp()), ("the sweep", sweep(0.0))] {
        let mut bench = Bench::picture(&picture, image, Pipe::Export);
        for (preserve, option) in NORMS.iter().enumerate() {
            let norm = norm_of(preserve as u32);
            for (name, points) in CURVES {
                let output = bench.curve(points, preserve as u32, Measure::Tool);
                let curve = LumaCurve::new(points).unwrap();
                let mut worst = (0.0_f64, 0);
                for (i, (before, after)) in picture.pixels.iter().zip(&output.pixels).enumerate() {
                    let input = measure(norm, *before);
                    if input <= 1e-6 {
                        continue;
                    }
                    let want = f64::from(curve.linear(input as f32));
                    let error = (measure(norm, *after) - want).abs() / want.abs().max(1e-6);
                    if error > worst.0 {
                        worst = (error, i);
                    }
                }
                let at = if image_name == "the sweep" {
                    synthetic::describe(worst.1)
                } else {
                    format!("grey {}", worst.1)
                };
                println!(
                    "T17 with {option}, {name}, on {image_name}: the measure at most {:.1e} off the curve, at {at}",
                    worst.0
                );
                if worst.0 > 1e-5 {
                    failures.push(format!(
                        "{option}, {name}, on {image_name}: {:e} at {at}",
                        worst.0
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "T17: {failures:#?}");
}

/// Curves whose points rise from left to right: T4's and a steep S.
fn rising() -> Vec<(&'static str, &'static [[f32; 2]])> {
    let mut curves = CURVES.to_vec();
    curves.push((
        "a steep S",
        &[[0.0, 0.0], [0.4, 0.1], [0.6, 0.9], [1.0, 1.0]],
    ));
    curves
}

/// How far a rendered value may stray from where the curve puts it through the measure
/// alone: f32's rounding of the luminance read back and of its lightness.
const ROUNDING: f32 = 1e-6;

#[test]
fn t6_rising_points_keep_tones_in_order_with_nothing_overshooting() {
    let (picture, image) = ramp();
    let mut bench = Bench::picture(&picture, image, Pipe::Export);
    for (name, points) in rising() {
        let output = bench.curve(points, LUMINANCE, Measure::Tool);
        // The ramp's greys rise, so their outputs must not fall.
        for (i, pair) in output.pixels.windows(2).enumerate() {
            assert!(
                luminance(pair[1]) >= luminance(pair[0]),
                "T6, {name}: grey {} renders darker than the grey before it",
                i + 1
            );
        }
        // Between two points, the ends among them, the curve stays between their heights.
        let nodes = points;
        let mut worst = 0.0_f32;
        for (x, y) in on_the_axis(&picture, &output) {
            let Some(segment) = nodes.windows(2).find(|w| (w[0][0]..=w[1][0]).contains(&x)) else {
                continue;
            };
            let (low, high) = (segment[0][1], segment[1][1]);
            worst = worst.max(low - y).max(y - high);
        }
        println!("T6, {name}: overshoots by at most {worst:.1e}");
        assert!(worst <= ROUNDING, "T6, {name}: overshoots by {worst}");
    }
}

#[test]
fn t7_a_point_added_on_the_identity_changes_nothing() {
    // On the identity a point is on the diagonal, so the curve stays straight: the tool's
    // output is its input, within 1e-5, relative above 1.
    let (picture, image) = ramp();
    let mut bench = Bench::picture(&picture, image, Pipe::Export);
    for x in [0.1, 0.5, 0.9] {
        let added = bench.curve(&[[0.0, 0.0], [x, x], [1.0, 1.0]], LUMINANCE, Measure::Tool);
        let worst = picture
            .pixels
            .iter()
            .zip(&added.pixels)
            .flat_map(|(before, after)| {
                (0..3).map(move |c| (after[c] - before[c]).abs() / before[c].abs().max(1.0))
            })
            .fold(0.0_f32, f32::max);
        println!("T7 on the identity at {x}: at most {worst:.1e} off");
        assert!(worst <= 1e-5, "T7 on the identity at {x}: {worst}");
    }
}

/// The most a point added on T4's curves, on the rendered curve, at x 0.1, 0.5 and 0.9 moves
/// the curve on the ramp, in axis units: each curve's name, the x and the move. Where a
/// curve already has a point closer than the gap, there is none to add.
fn points_added_on_curves() -> Vec<(&'static str, f32, f32)> {
    let (picture, image) = ramp();
    let mut bench = Bench::picture(&picture, image, Pipe::Export);
    let mut moves = Vec::new();
    for (name, points) in CURVES {
        let before = bench.curve(points, LUMINANCE, Measure::Tool);
        let drawn = LumaCurve::new(points).unwrap();
        for x in [0.1_f32, 0.5, 0.9] {
            if points.iter().any(|p| (p[0] - x).abs() < MIN_GAP) {
                continue;
            }
            let mut added = points.to_vec();
            added.insert(added.partition_point(|p| p[0] < x), [x, drawn.at(x)]);
            let after = bench.curve(&added, LUMINANCE, Measure::Tool);
            let moved = before
                .pixels
                .iter()
                .zip(&after.pixels)
                .map(|(&b, &a)| (axis(a) - axis(b)).abs())
                .fold(0.0_f32, f32::max);
            println!("T7, {name}, a point at {x}: the curve moves at most {moved:.2e}");
            moves.push((name, x, moved));
        }
    }
    moves
}

/// T7's bound with No overshoot: adding a point re-derives the monotone Hermite tangents
/// of its neighbours, so the segments beside it reshape, by at most 0.0623 of the axis, as
/// measured: on contrast compression at 0.5; 0.050 and 0.046 on the one-point curve at 0.5
/// and 0.9 (docs/tools/curves.md, Results). The bound is the measure rounded up.
#[test]
fn t7_adding_a_point_on_a_curve_moves_it_within_its_bound() {
    let failures: Vec<_> = points_added_on_curves()
        .into_iter()
        .filter(|&(_, _, moved)| moved > 0.063)
        .collect();
    assert!(failures.is_empty(), "T7: {failures:?}");
}

/// The points each picker leaves on the Luma curve through `points`, with middle grey in the
/// centre, picking the grey whose lightness is `x`: Point's and Area's.
fn picked_points(points: &[[f32; 2]], x: f32) -> Vec<Vec<[f32; 2]>> {
    let image = common::photo();
    let mut values = Curves.defaults(&image, &Base::new(OPERATIONS, &image));
    values.set(LUMA_MIDDLE_GREY, ControlValue::Bool(true));
    values.set(LUMA, ControlValue::Points(points.to_vec()));
    let v = profile().uncompensate_middle_grey(x);
    let stats = Stats {
        mean: [v; 4],
        min: [v; 4],
        max: [v; 4],
    };
    let reading = Reading {
        input: stats,
        output: None,
        input_maximum: [1.0; 3],
        input_profile: None,
    };
    [curves::POINT, curves::AREA]
        .map(|picker| {
            let picked = Curves
                .pick(
                    picker,
                    &reading,
                    &values,
                    &image,
                    &[],
                    Some(LUMA),
                    None,
                    PickKeys::default(),
                )
                .expect("a pick");
            match picked.writes.get(LUMA) {
                Some(ControlValue::Points(added)) => added.clone(),
                _ => points.to_vec(),
            }
        })
        .to_vec()
}

#[test]
fn t7_a_point_each_picker_adds_on_the_identity_changes_nothing() {
    let (picture, image) = ramp();
    let mut bench = Bench::picture(&picture, image, Pipe::Export);
    for x in [0.1, 0.5, 0.9] {
        for added in picked_points(&CORNERS, x) {
            assert_eq!(added.len(), 3, "{added:?}");
            let after = bench.curve(&added, LUMINANCE, Measure::Tool);
            let worst = picture
                .pixels
                .iter()
                .zip(&after.pixels)
                .flat_map(|(before, after)| {
                    (0..3).map(move |c| (after[c] - before[c]).abs() / before[c].abs().max(1.0))
                })
                .fold(0.0_f32, f32::max);
            println!("T7 by a picker on the identity at {x}: at most {worst:.1e} off");
            assert!(
                worst <= 1e-5,
                "T7 by a picker on the identity at {x}: {worst}"
            );
        }
    }
}

#[test]
fn t7_a_point_each_picker_adds_on_a_curve_moves_it_within_its_bound() {
    let (picture, image) = ramp();
    let mut bench = Bench::picture(&picture, image, Pipe::Export);
    let mut failures = Vec::new();
    for (name, points) in CURVES {
        let before = bench.curve(points, LUMINANCE, Measure::Tool);
        for x in [0.1_f32, 0.5, 0.9] {
            for added in picked_points(points, x) {
                let after = bench.curve(&added, LUMINANCE, Measure::Tool);
                let moved = before
                    .pixels
                    .iter()
                    .zip(&after.pixels)
                    .map(|(&b, &a)| (axis(a) - axis(b)).abs())
                    .fold(0.0_f32, f32::max);
                println!("T7 by a picker, {name}, at {x}: the curve moves at most {moved:.2e}");
                if moved > 0.063 {
                    failures.push((name, x, moved));
                }
            }
        }
    }
    assert!(failures.is_empty(), "T7 by a picker: {failures:?}");
}

// T8: removing a point.

#[test]
fn t8_removing_a_point_and_putting_it_back_renders_as_before() {
    let (picture, image) = ramp();
    let mut bench = Bench::picture(&picture, image, Pipe::Export);
    let none = bench.edit(&Edit::default(), Measure::Frame);
    let first = bench.first_step(Measure::Frame);
    let straight = bench.render(&first);
    let one = [[0.0, 0.0], [0.25, 0.35], [1.0, 1.0]];
    let bent = bench.curve(&one, LUMINANCE, Measure::Frame);
    assert!(
        !same_pixels(&straight, &bent),
        "the point changes the frame"
    );
    // Removing the only point between the ends leaves them, the straight curve.
    let mut edit = curve_edit(&one, LUMINANCE);
    set(&mut edit, LUMA, ControlValue::Points(CORNERS.to_vec()));
    let removed = bench.edit(&edit, Measure::Frame);
    assert!(same_pixels(&straight, &removed), "removed");
    // Putting it back, as undo will, renders as before; resetting the control, the curve's
    // Shift+Delete, leaves it straight, and the header's reset turns the tool off, as no
    // edit.
    set(&mut edit, LUMA, ControlValue::Points(one.to_vec()));
    assert!(exact(&bent, &bench.edit(&edit, Measure::Frame)), "put back");
    edit.reset_control(&Curves, LUMA).unwrap();
    assert!(exact(&removed, &bench.edit(&edit, Measure::Frame)), "reset");
    // Every point but the ends removed, the ends at the corners: the straight curve.
    let mut edit = curve_edit(CURVES[0].1, 2);
    set(&mut edit, LUMA, ControlValue::Points(CORNERS.to_vec()));
    assert_eq!(
        edit.tool("curves").and_then(|values| values.points(LUMA)),
        Some(&CORNERS[..])
    );
    bench.edit(&edit, Measure::Frame);
    edit.reset_tool(&Curves);
    assert_eq!(edit, Edit::default());
    assert!(
        exact(&none, &bench.edit(&edit, Measure::Frame)),
        "tool reset"
    );
}

// T11: points as commands.

#[test]
fn t11_points_the_operation_cannot_take_are_refused_and_never_bound() {
    let set = |points: Vec<[f32; 2]>| {
        Edit::default().set_control(
            &Curves,
            LUMA,
            ControlValue::Points(points),
            &common::photo(),
            &Base::new(OPERATIONS, &common::photo()),
        )
    };
    // The most points, 20, RGB curve's nodes, the ends among them.
    let twenty: Vec<[f32; 2]> = (0..MAX_POINTS)
        .map(|k| {
            let x = k as f32 * 0.003;
            [x, (x * 10.0).min(1.0)]
        })
        .collect();
    let mut twenty_one = twenty.clone();
    twenty_one.push([0.9, 0.9]);
    for refused in [
        twenty_one,
        Vec::new(),
        vec![[0.5, 0.5]],
        vec![[0.6, 0.5], [0.4, 0.7]],
        vec![[0.5, 0.5], [0.502, 0.6]],
        vec![[0.0, 0.0], [0.5, 1.2]],
        vec![[-0.1, 0.0], [1.0, 1.0]],
        vec![[0.0, 0.0], [0.5, f32::NAN]],
    ] {
        assert!(set(refused.clone()).is_err(), "{refused:?}");
    }
    // What is taken binds to nodes RGB curve's setup takes.
    let image = raw_context(8, 8, 0.0);
    let base = Base::new(OPERATIONS, &image);
    let operation = apertrust_operations::operation(RGB_CURVE).unwrap();
    for (preserve, points) in [
        twenty,
        vec![[0.0, 0.0], [0.5, 0.5], [0.503, 0.6], [1.0, 1.0]],
        vec![[0.0, 0.0], [0.2, 0.0], [0.3, 1.0], [1.0, 1.0]],
        CURVES[2].1.to_vec(),
        vec![[0.0, 0.0], [EDGE, 1.0], [BELOW_ONE, 0.0], [1.0, 1.0]],
        vec![[0.1, 0.9], [0.9, 0.1]],
    ]
    .into_iter()
    .enumerate()
    {
        let edit = curve_edit(&points, preserve as u32);
        let values = edit.tool("curves").unwrap();
        let settings = Curves.bind(
            &values.off_defaults(&Curves.defaults(&image, &Base::new(OPERATIONS, &image))),
            &image,
            &base,
        );
        let mut params = ParamValues::new();
        for setting in settings.iter().filter(|setting| setting.instance == 0) {
            params.set(setting.param, setting.value.clone());
        }
        let resolved = operation.schema().resolve(&params).unwrap();
        rgbcurve::prepare(&rgbcurve::settings(&resolved), profile())
            .unwrap_or_else(|error| panic!("{points:?}: {error:?}"));
    }
}

// T16: extremes.

/// Just past the gap, exactly in f32: 41/16384. 0.0025 added to most x falls a hair
/// short of it, as 0.5025 does after 0.5.
const EDGE: f32 = 41.0 / 16384.0;
/// The gap's width below the end at 1, and above 0.5, exactly.
const BELOW_ONE: f32 = 1.0 - EDGE;
const PAST_HALF: f32 = 0.5 + EDGE;

#[test]
fn t16_extreme_curves_render_finite() {
    // Curves to 0 and to 1 between their ends, one that falls, points the gap apart, a
    // step from 0 to 1, and ends moved to the opposite corners.
    let extremes: [&[[f32; 2]]; 6] = [
        &[[0.0, 0.0], [EDGE, 0.0], [BELOW_ONE, 0.0], [1.0, 1.0]],
        &[[0.0, 0.0], [EDGE, 1.0], [BELOW_ONE, 1.0], [1.0, 1.0]],
        &[[0.0, 0.0], [EDGE, 1.0], [BELOW_ONE, 0.0], [1.0, 1.0]],
        &[[0.0, 0.0], [0.5, 0.2], [PAST_HALF, 0.8], [1.0, 1.0]],
        &[[0.0, 0.0], [0.5, 0.0], [PAST_HALF, 1.0], [1.0, 1.0]],
        &[[0.0, 1.0], [1.0, 0.0]],
    ];
    const {
        assert!(EDGE >= MIN_GAP && EDGE < 0.002_51);
        assert!(1.0 - BELOW_ONE >= MIN_GAP && PAST_HALF - 0.5 >= MIN_GAP);
    };
    for (name, (picture, image)) in [
        ("the sweep", sweep(0.0)),
        ("the extended ramp", extended_ramp(0.0)),
    ] {
        let mut bench = Bench::picture(&picture, image, Pipe::Export);
        for points in extremes {
            for preserve in 0..NORMS.len() as u32 {
                for measure in [Measure::Tool, Measure::Frame] {
                    let output = bench.curve(points, preserve, measure);
                    let at = output
                        .pixels
                        .iter()
                        .position(|p| !p.iter().all(|v| v.is_finite()));
                    assert_eq!(
                        at, None,
                        "T16 on {name}, {points:?}, {}, {measure:?}",
                        NORMS[preserve as usize]
                    );
                }
            }
        }
    }
}

// T21 to T27: the tabs together.

/// Each grey of `picture` through `edit`'s curves, the tool's output.
fn tool_output(edit: &Edit, (picture, image): &(Picture, ImageContext)) -> Rendered {
    let mut bench = Bench::picture(picture, image.clone(), Pipe::Export);
    bench.edit(edit, Measure::Tool)
}

#[test]
fn t21_the_ends_move_black_and_white() {
    // The ramp, then black and white, the greys whose lightness is 0 and 1.
    let ramp = ramp_with(&[0.0, 1.0]);
    let n = ramp.0.pixels.len();
    let (black, white) = (n - 2, n - 1);
    let lifted = ControlValue::Points(vec![[0.0, 0.1], [1.0, 1.0]]);
    let lowered = ControlValue::Points(vec![[0.0, 0.0], [1.0, 0.9]]);
    // On RGB, Red, Green and Blue black renders at the black end's y, white at the white
    // end's, the curves on linear values with Middle grey in the centre off.
    for (curve, channels) in [
        (RGB, &[0, 1, 2][..]),
        (RED, &[0]),
        (GREEN, &[1]),
        (BLUE, &[2]),
    ] {
        for (end, at, want) in [(&lifted, black, 0.1), (&lowered, white, 0.9)] {
            let output = tool_output(&edit_of(&[(curve, end.clone())]), &ramp);
            for c in 0..3 {
                let expected = if channels.contains(&c) {
                    want
                } else {
                    ramp.0.pixels[at][c]
                };
                let got = output.pixels[at][c];
                assert!(
                    (got - expected).abs() <= 1e-5,
                    "T21, {curve}, channel {c}: {got} for {expected}"
                );
            }
        }
    }
    // On Luma, the norm-based setup, black stays black, as darktable's `n > 0` test
    // leaves it, and a grey above it renders at the curve's height.
    let output = tool_output(&edit_of(&[(LUMA, lifted)]), &ramp);
    assert_eq!(output.pixels[black][..3], [0.0; 3]);
    assert!(output.pixels[0][0] > 0.09, "{:?}", output.pixels[0]);
    // Past the white end the curve extends by its fit, finite.
    let past = ControlValue::Points(vec![[0.0, 0.0], [0.9, 1.0]]);
    let output = tool_output(&edit_of(&[(RGB, past)]), &extended_ramp(0.0));
    assert!(output.pixels.iter().flatten().all(|v| v.is_finite()));
}

/// The numbers of `rgbcurve`'s instances `edit` plans, in order.
fn planned(edit: &Edit) -> Vec<u32> {
    let image = common::photo();
    let instances = edit::instances(edit, OPERATIONS, TOOLS, &image)
        .all()
        .unwrap();
    (instances.iter())
        .filter(|instance| id(instance) == RGB_CURVE)
        .map(|instance| instance.number)
        .collect()
}

#[test]
fn t23_luma_s_instance_runs_while_the_tool_is_on_and_the_others_off_their_defaults() {
    let bent = ControlValue::Points(vec![[0.0, 0.0], [0.25, 0.35], [1.0, 1.0]]);
    let diagonal = ControlValue::Points(DIAGONAL.to_vec());
    let off_black = ControlValue::Points(vec![[0.1, 0.1], [1.0, 1.0]]);
    let smooth = ControlValue::Choice(0);
    let on = ControlValue::Bool(true);
    for (set, runs) in [
        (vec![(LUMA, diagonal.clone())], &[0][..]),
        (vec![(LUMA_SHAPE, smooth.clone())], &[0]),
        (vec![(RGB, diagonal.clone())], &[0]),
        (vec![(RED, diagonal)], &[0]),
        (vec![(RGB, bent.clone())], &[0, 1]),
        (vec![(RGB_SHAPE, smooth.clone())], &[0, 1]),
        (vec![(RGB_MIDDLE_GREY, on.clone())], &[0, 1]),
        (vec![(RED, bent.clone())], &[0, 2]),
        (vec![(GREEN, bent.clone())], &[0, 2]),
        (vec![(BLUE, bent.clone())], &[0, 2]),
        (vec![(RED_SHAPE, smooth.clone())], &[0, 2]),
        (vec![(GREEN_SHAPE, smooth.clone())], &[0, 2]),
        (vec![(BLUE_SHAPE, smooth)], &[0, 2]),
        (vec![(CHANNELS_MIDDLE_GREY, on)], &[0, 2]),
        // A first point off (0, 0), every point on the diagonal, is off the straight line.
        (vec![(BLUE, off_black)], &[0, 2]),
        (
            vec![(LUMA, bent.clone()), (RGB, bent.clone()), (GREEN, bent)],
            &[0, 1, 2],
        ),
    ] {
        assert_eq!(planned(&edit_of(&set)), runs, "T23: {set:?}");
    }
    // Luma's instance binds every value, a straight curve's Curve shape, Middle grey in
    // the centre and preserve colours among them.
    let image = common::photo();
    let params =
        |set: &[(&str, ControlValue)]| switched::bound(&edit_of(set), RGB_CURVE, &image).unwrap();
    let straight = params(&[(PRESERVE, ControlValue::Choice(1))]);
    for param in [
        "curve_type_0",
        "compensate_middle_grey",
        "preserve_colors",
        "curve_num_nodes_0",
    ] {
        assert!(straight.get(param).is_some(), "T23: {param}");
    }
}

#[test]
fn t24_a_channel_s_curve_changes_its_own_channel_alone() {
    let sweep = sweep(0.0);
    let bent = ControlValue::Points(vec![[0.0, 0.0], [0.25, 0.4], [1.0, 1.0]]);
    for (c, curve) in [RED, GREEN, BLUE].into_iter().enumerate() {
        let output = tool_output(&edit_of(&[(curve, bent.clone())]), &sweep);
        let mut changed = false;
        // The worst relative error up to 1, and above it, where the straight curves
        // extend by their fitted power, 1 within f32's rounding.
        let (mut within, mut above) = (0.0_f32, 0.0_f32);
        for (before, after) in sweep.0.pixels.iter().zip(&output.pixels) {
            for other in (0..3).filter(|&other| other != c) {
                // Negative values go to 0, as darktable's straight curves take them.
                let want = before[other].max(0.0);
                let error = (after[other] - want).abs() / want.abs().max(1e-6);
                if want <= 1.0 {
                    within = within.max(error);
                } else {
                    above = above.max(error);
                }
            }
            changed |= (after[c] - before[c]).abs() > 1e-3;
        }
        println!("T24, {curve}: the other channels {within:.1e} off up to 1, {above:.1e} above");
        assert!(
            within <= 1e-6 && above <= 1e-5,
            "T24, {curve}: {within}, {above}"
        );
        assert!(changed, "T24: {curve} changes nothing");
    }
}

#[test]
fn t25_the_rgb_curve_takes_each_channel_through_it() {
    let sweep = sweep(0.0);
    for (name, points) in CURVES {
        let edit = edit_of(&[
            (RGB_MIDDLE_GREY, ControlValue::Bool(true)),
            (RGB, ControlValue::Points(points.to_vec())),
        ]);
        let output = tool_output(&edit, &sweep);
        let curve = LumaCurve::new(points).unwrap();
        let mut worst = 0.0_f32;
        for (before, after) in sweep.0.pixels.iter().zip(&output.pixels) {
            for c in 0..3 {
                let want = curve.linear(before[c].max(0.0));
                worst = worst.max((after[c] - want).abs() / want.abs().max(1e-3));
            }
        }
        println!("T25, {name}: each channel at most {worst:.1e} off the curve");
        assert!(worst <= 1e-5, "T25, {name}: {worst}");
    }
}

#[test]
fn t26_middle_grey_in_the_centre_moves_the_points_and_not_the_photo() {
    let ramp = ramp();
    let sweep = sweep(0.0);
    let medium = ControlValue::Points(CURVES[0].1.to_vec());
    for (toggle, curves) in [
        (LUMA_MIDDLE_GREY, &[LUMA][..]),
        (RGB_MIDDLE_GREY, &[RGB]),
        (CHANNELS_MIDDLE_GREY, &[RED, GREEN, BLUE]),
    ] {
        let mut edit = Edit::default();
        for curve in [LUMA, RGB, RED, GREEN, BLUE] {
            set(&mut edit, curve, medium.clone());
        }
        let before = edit.clone();
        for image in [&ramp, &sweep] {
            let off = tool_output(&before, image);
            set(&mut edit, toggle, ControlValue::Bool(true));
            let on = tool_output(&edit, image);
            let mut worst = 0.0_f32;
            for (a, b) in off.pixels.iter().zip(&on.pixels) {
                for c in 0..3 {
                    worst = worst.max((a[c] - b[c]).abs() / a[c].abs().max(1e-3));
                }
            }
            println!("T26, {toggle}: the output moves at most {worst:.1e}");
            assert!(worst <= 1e-5, "T26, {toggle}: {worst}");
            set(&mut edit, toggle, ControlValue::Bool(false));
        }
        // Its own curves moved, the others none.
        set(&mut edit, toggle, ControlValue::Bool(true));
        let values = edit.tool("curves").unwrap();
        for curve in [LUMA, RGB, RED, GREEN, BLUE] {
            let moved = values.get(curve) != Some(&medium);
            assert_eq!(moved, curves.contains(&curve), "T26, {toggle}: {curve}");
        }
    }
}

#[test]
fn t27_a_tab_s_curve_shape_sets_its_own_curve_type_alone() {
    let image = common::photo();
    let bent = ControlValue::Points(CURVES[0].1.to_vec());
    let all = [LUMA, RGB, RED, GREEN, BLUE].map(|curve| (curve, bent.clone()));
    let base = |shape: Option<(&str, u32)>| {
        let mut set = all.to_vec();
        if let Some((control, option)) = shape {
            set.push((control, ControlValue::Choice(option)));
        }
        let edit = edit_of(&set);
        let instances = edit::instances(&edit, OPERATIONS, TOOLS, &image)
            .all()
            .unwrap();
        let mut types = Vec::new();
        for instance in instances
            .iter()
            .filter(|instance| id(instance) == RGB_CURVE)
        {
            let resolved = instance
                .operation
                .schema()
                .resolve(&instance.params)
                .unwrap();
            for c in 0..3 {
                types.push(resolved.get(&format!("curve_type_{c}")));
            }
        }
        types
    };
    let untouched = base(None);
    for (k, shape) in [LUMA_SHAPE, RGB_SHAPE, RED_SHAPE, GREEN_SHAPE, BLUE_SHAPE]
        .into_iter()
        .enumerate()
    {
        for option in 0..2 {
            let changed: Vec<usize> = (base(Some((shape, option))).iter().zip(&untouched))
                .enumerate()
                .filter(|(_, (a, b))| a != b)
                .map(|(i, _)| i)
                .collect();
            // Luma's and RGB's first curve, then Red, Green and Blue's three.
            let own = [0, 3, 6, 7, 8][k];
            assert_eq!(changed, [own], "T27, {shape} {option}");
        }
    }
}

// T30: Works on, Captured light or Final tones (decision 151).

/// Each instance `edit` plans: its operation, its number and the slot it runs at.
fn placed(edit: &Edit) -> Vec<(&'static str, u32, String)> {
    let image = common::photo();
    let instances = edit::instances(edit, OPERATIONS, TOOLS, &image)
        .all()
        .unwrap();
    (instances.iter())
        .map(|instance| (id(instance), instance.number, instance.slot().to_string()))
        .collect()
}

/// A curve bent through (0.25, 0.35).
fn bent() -> ControlValue {
    ControlValue::Points(vec![[0.0, 0.0], [0.25, 0.35], [1.0, 1.0]])
}

/// Edits on with each set of instances: Luma's straight, Luma's bent, and all three bent.
fn on_edits() -> Vec<Vec<(&'static str, ControlValue)>> {
    vec![
        vec![(LUMA, ControlValue::Points(CORNERS.to_vec()))],
        vec![(LUMA, bent())],
        vec![(LUMA, bent()), (RGB, bent()), (GREEN, bent())],
    ]
}

/// `set` with Works on at `place` after it.
fn at_place(set: &[(&'static str, ControlValue)], place: u32) -> Edit {
    let mut set = set.to_vec();
    set.push((WORKS_ON, ControlValue::Choice(place)));
    edit_of(&set)
}

/// Captured light, chosen or left at its default, plans the very instances, slots and keys
/// and renders the very frame of the edit as it was before Works on.
#[test]
fn t30_captured_light_renders_exactly_as_before() {
    let (picture, image) = ramp();
    let mut bench = Bench::picture(&picture, image, Pipe::Export);
    for set in on_edits() {
        let (before, captured) = (edit_of(&set), at_place(&set, CAPTURED_LIGHT));
        assert_eq!(placed(&captured), placed(&before), "T30: {set:?}");
        let frame = bench.edit(&before, Measure::Frame);
        assert!(
            exact(&frame, &bench.edit(&captured, Measure::Frame)),
            "T30: {set:?}"
        );
    }
}

/// Final tones runs every instance planned at `rgbcurve`'s second slot, right after AgX,
/// in their numbers' order, so a bent curve renders another frame.
#[test]
fn t30_final_tones_runs_every_instance_right_after_the_tone_mapper() {
    let (picture, image) = ramp();
    let mut bench = Bench::picture(&picture, image, Pipe::Export);
    let around = |edit: &Edit| -> Vec<(&'static str, u32, String)> {
        let kept = ["rgbcurve", "agx", "colorout"];
        (placed(edit).into_iter())
            .filter(|(operation, _, _)| kept.contains(operation))
            .collect()
    };
    let at = |operation, number, slot: &str| (operation, number, slot.to_owned());
    for (set, numbers) in on_edits().into_iter().zip([&[0][..], &[0], &[0, 1, 2]]) {
        let moved = (numbers.iter()).map(|&number| at(RGB_CURVE, number, "working space 46.2"));
        let mut expected = vec![at("agx", 0, "working space 45.5")];
        expected.extend(moved);
        expected.push(at("colorout", 0, "display 70"));
        let final_tones = at_place(&set, FINAL_TONES);
        assert_eq!(around(&final_tones), expected, "T30: {set:?}");
    }
    let set = [(LUMA, bent())];
    let captured = bench.edit(&at_place(&set, CAPTURED_LIGHT), Measure::Frame);
    let finished = bench.edit(&at_place(&set, FINAL_TONES), Measure::Frame);
    assert!(!same_pixels(&captured, &finished), "T30");
}

/// Off, holding a bent curve on either place, the tool plans and renders as no edit.
#[test]
fn t30_off_is_a_no_op_in_either_place() {
    let (picture, image) = ramp();
    let mut bench = Bench::picture(&picture, image, Pipe::Export);
    let none = bench.edit(&Edit::default(), Measure::Frame);
    for place in [CAPTURED_LIGHT, FINAL_TONES] {
        for set in on_edits() {
            let mut edit = at_place(&set, place);
            edit.enable(&Curves, false).unwrap();
            assert_eq!(placed(&edit), placed(&Edit::default()), "T30: {set:?}");
            assert!(
                exact(&none, &bench.edit(&edit, Measure::Frame)),
                "T30: {}, {set:?}",
                PLACES[place as usize]
            );
        }
    }
}

/// The tool off, its place switched while it stays off, as a paste of its values does
/// (`Edit::set_tool`): the plan and the frame do not change. Choosing a place in the row is
/// a control's change, which turns the tool on as any does (decision 115).
#[test]
fn t30_a_place_switched_while_the_tool_stays_off_changes_nothing() {
    let (picture, image) = ramp();
    let mut bench = Bench::picture(&picture, image, Pipe::Export);
    for set in on_edits() {
        let mut edit = at_place(&set, CAPTURED_LIGHT);
        edit.enable(&Curves, false).unwrap();
        let off = bench.edit(&edit, Measure::Frame);
        let mut values = edit.tool("curves").unwrap().clone();
        values.set(WORKS_ON, ControlValue::Choice(FINAL_TONES));
        let mut switched = edit.clone();
        switched
            .set_tool(
                &Curves,
                &values,
                &common::photo(),
                &Base::new(OPERATIONS, &common::photo()),
            )
            .unwrap();
        assert!(!switched.is_on(&Curves), "T30: {set:?}");
        assert_ne!(switched, edit, "T30: {set:?}");
        assert_eq!(placed(&switched), placed(&edit), "T30: {set:?}");
        assert!(
            exact(&off, &bench.edit(&switched, Measure::Frame)),
            "T30: {set:?}"
        );
    }
}
