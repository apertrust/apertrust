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

//! The Tone Equalizer's invariants (`docs/tools/tone-equalizer.md`, Invariants), one
//! test per row, each named after its row: a switched tool's (decision 32), Q0 off, Q1
//! the first step, on at darktable's defaults, Q2 moved and reset, Q3 the order, Q4 the
//! darktable match, Q6 on at darktable's defaults on the CPU and Q7 version 1's edits; Q5,
//! on a layer, waits for Phase 4. The synthetic ramp and sweep run on CI's software GPUs,
//! Q4, Q6 and Q7 on the CPU. The raw.pixls.us corpus runs locally, with
//! `APERTRUST_RAW_CORPUS` naming it, and darktable's chart with `APERTRUST_TEST_IMAGES`:
//!
//! ```sh
//! cargo test --release -p apertrust-tools --test tone_equalizer -- --ignored --nocapture
//! ```
//!
//! Synthetic images enter after demosaic, already in the working space: their rows plan
//! the operations from exposure on and leave colorin out, so the tone equalizer, in camera
//! RGB in a raw's pipeline, reads them in the working space. Every row reads the frame,
//! colorout's output before it is rounded to 8 bits, clipped to 0 to 1 as a PNG holds it,
//! but Q1's correction, which reads the tone equalizer's own output.

#[expect(
    dead_code,
    reason = "The Tone equalizer's rows read neither the extended ramp nor a luminance"
)]
mod common;
mod corpus;
mod switched;
mod uniforms;

use apertrust_engine::edit::{self, Edit};
use apertrust_engine::pipeline::{Instance, Pipe};
use apertrust_operations::OPERATIONS;
use apertrust_operations::toneequal::{self, Geometry, ToneEqual};
use apertrust_plugin::{ImageContext, Operation, Value};
use apertrust_tools::Base;
use apertrust_tools::processing::tone_equalizer::{
    BANDS, BRIGHTNESS_FROM, CURVE_SMOOTHING, PRESERVE_DETAILS, SMOOTHING_PASSES, ToneEqualizer,
};
use apertrust_tools::{ControlValue, TOOLS};
use golden::synthetic;

use common::{Bench, Picture, id, jump, sweep};
use switched::{Frame, Rows};
use uniforms::{apart, words};

/// The operation, which keeps darktable's name, and the tool's id.
const TONE_EQUALIZER: &str = "toneequal";
const TOOL: &str = "tone_equalizer";

/// The ramp (`docs/tools/README.md`, Test images): neutral greys one per 1/16 EV from
/// 2⁻¹⁶ to 2⁴, then RGB 0.18. One row, over a colour raw's context with an exposure bias
/// of −0.67 EV.
fn ramp() -> (Picture, ImageContext) {
    common::ramp(&[0.18], -0.67)
}

/// The sweep's saturation at pixel `index`: 1 is a pure hue with one channel at 0, the
/// gamut's edge.
fn saturation(index: usize) -> f32 {
    synthetic::SATURATIONS[(index / synthetic::HUES) % synthetic::SATURATIONS.len()]
}

/// The rows every switched tool's table has the same way ([`switched::Rows`]).
const ROWS: Rows = Rows {
    tool: &ToneEqualizer,
    letter: "Q",
};

/// The image leaving the operations up to `last`, from exposure on: Q1's correction is
/// the tone equalizer's output over exposure's.
#[derive(Debug, Clone, Copy)]
struct Through(&'static str);

impl common::Measure for Through {
    fn keep(self, instances: &mut Vec<Instance<'static>>, synthetic: bool) {
        Frame.keep(instances, synthetic);
        let last = instances.iter().position(|i| id(i) == self.0).unwrap();
        instances.truncate(last + 1);
    }
}

// Q0: off.

#[test]
fn q0_off_renders_as_no_edit() {
    ROWS.off_renders_as_no_edit(ramp());
}

// Q1: the first step, on at darktable's defaults, measured and reported without a bound
// (decision 22).

/// The zero bands' curve at the default smoothing, darktable's ripple: its least and
/// largest gain over the mask's range, −8 EV to 0 EV, from the setup's own curve in f64.
fn ripple() -> (f64, f64) {
    let prepared = toneequal::prepare(&toneequal::Settings::defaults(), &Geometry::full(8, 8))
        .expect("darktable's defaults are ported");
    (0..=8000)
        .map(|k| prepared.correction(-8.0 + f64::from(k) / 1000.0))
        .fold((f64::INFINITY, 0.0), |(low, high), c| {
            (low.min(c), high.max(c))
        })
}

/// The first step on the ramp: every grey's correction, the tone equalizer's output over
/// its input, lies on darktable's zero-band curve; and the frame's jump on the ramp and
/// on the sweep: all of it, inside the gamut (a saturation of at most 1) and within 80% of
/// it.
#[test]
fn q1_the_first_step_is_measured() {
    let (picture, image) = ramp();
    let mut bench = Bench::picture(&picture, image, Pipe::Export);
    let input = bench.edit(&Edit::default(), Through("exposure"));
    let output = bench.instances(
        &switched::on_at_defaults(&ToneEqualizer, &bench.image),
        Through(TONE_EQUALIZER),
    );
    let output = bench.render(&output);
    let gains: Vec<f64> = input
        .pixels
        .iter()
        .zip(&output.pixels)
        .flat_map(|(a, b)| (0..3).map(move |c| (a[c], b[c])))
        .filter(|&(a, _)| a > 1e-30)
        .map(|(a, b)| f64::from(b) / f64::from(a))
        .collect();
    let low = gains.iter().copied().fold(f64::INFINITY, f64::min);
    let high = gains.iter().copied().fold(0.0, f64::max);
    let (least, largest) = ripple();
    println!(
        "Q1 on the ramp: the greys' correction {:+.4} to {:+.4} EV; darktable's ripple {:+.4} to {:+.4} EV",
        low.log2(),
        high.log2(),
        least.log2(),
        largest.log2()
    );
    // One gain per pixel, on the curve: within the f32 rounding the operation's own GPU
    // test allows its curve, 2e-5 relative and 32 steps of the terms it adds up
    // (`every_band_at_zero_ripples_as_darktables`), here 5e-5 in all.
    assert_eq!(gains.len(), 3 * picture.pixels.len());
    assert!(
        low >= least * (1.0 - 5e-5) && high <= largest * (1.0 + 5e-5),
        "Q1: {low} to {high} outside darktable's ripple, {least} to {largest}"
    );

    let jumps = |bench: &mut Bench| {
        let untouched = bench.edit(&Edit::default(), Frame);
        let first = ROWS.on_at_defaults(bench);
        let first = bench.render(&first);
        let of = |limit: f32| jump(&untouched.pixels, &first.pixels, |i| saturation(i) <= limit);
        [of(f32::INFINITY), of(1.0), of(0.8)]
    };
    let [greys, ..] = jumps(&mut bench);
    let (picture, image) = sweep(-0.67);
    let [whole, gamut, inside] = jumps(&mut Bench::picture(&picture, image, Pipe::Export));
    for (what, step) in [
        ("on the ramp", greys),
        ("on the sweep", whole),
        ("on the sweep, inside the gamut", gamut),
        ("on the sweep, within 80% of the gamut's saturation", inside),
    ] {
        println!("Q1 {what}: {step}");
        assert!(
            step.pixels > 0 && step.mean.is_finite() && step.max.is_finite(),
            "Q1 {what}: {step}"
        );
    }
}

/// Q1 on darktable's chart, `mire1.cr2`.
#[test]
#[ignore = "needs darktable's integration images (APERTRUST_TEST_IMAGES)"]
fn q1_on_the_chart() {
    ROWS.first_step_on_the_chart();
}

/// Q1 on every corpus raw the pipeline takes.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn q1_on_the_corpus() {
    ROWS.first_step_on_the_corpus();
}

// Q2: each control moved, then reset.

/// Moves on every tab, and a write of a band at its default, which turns the tool on:
/// each changes the frame, as the first step at least does.
const MOVES: [&[(&str, f32)]; 7] = [
    &[("ev_minus_3", 0.0)],
    &[("ev_minus_4", 1.0)],
    &[("ev_minus_8", -0.5), ("ev_0", 0.75)],
    &[(CURVE_SMOOTHING, 0.5), ("ev_minus_5", 0.5)],
    &[("zone_shift", -1.0), ("zone_spread", 0.5)],
    // Off, on the power norm.
    &[(PRESERVE_DETAILS, 0.0), (BRIGHTNESS_FROM, 5.0)],
    // Half (averaged EIGF), with its settings.
    &[
        (PRESERVE_DETAILS, 1.0),
        (SMOOTHING_PASSES, 2.0),
        ("smoothing_size", 3.0),
        ("follow_edges", 3.0),
        ("zone_steps", 0.5),
    ],
];

#[test]
fn q2_a_control_moved_and_reset_renders_as_on_and_the_tool_reset_as_no_edit() {
    ROWS.moved_and_reset(&MOVES, ramp());
}

// Q3: the order controls were set in.

const PAIRS: [[(&str, f32); 2]; 2] = [
    [("ev_minus_4", 1.0), ("zone_shift", -1.0)],
    [(PRESERVE_DETAILS, 0.0), (BRIGHTNESS_FROM, 5.0)],
];

#[test]
fn q3_controls_render_the_same_whichever_came_first() {
    ROWS.order(&PAIRS, sweep(-0.67));
}

/// Q2 and Q3 on the 90D, through the viewport's frame and the export's.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn q2_and_q3_on_the_corpus() {
    ROWS.moved_and_order_on_the_corpus(&MOVES, &PAIRS);
}

/// Q0 on every corpus raw.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn q0_on_the_corpus() {
    ROWS.off_on_the_corpus();
}

// Q4: darktable's golden cases.

/// Q4: the tool's controls set to the values of the tone equalizer's golden cases,
/// darktable's tests 0080, 0129, 0131, 0133 and 0134 and the two edited from them, as
/// darktable's sliders show them, bind to the parameters the harness renders each case
/// with and, through the operation's setup, to the same kernel inputs, which the golden
/// harness checks against darktable's render: ΔE2000 means of 0.0002 to 0.0004
/// (`docs/ports/toneequal.md`, Results). Curve smoothing's round trip through darktable's
/// slider, `gui_update`'s log over log √2 less 1 and back, is the one step that can move a
/// bit; the curve it gives is held within 1e-6 relative.
#[test]
fn q4_the_golden_cases_values_bind_to_darktable_s_parameters() {
    let schema = ToneEqual.schema();
    let (width, height) = (3908, 2602);
    let image = ImageContext::full(width, height);
    let cases: Vec<_> = golden::cases::CASES
        .iter()
        .filter(|case| case.operation == TONE_EQUALIZER)
        .collect();
    assert_eq!(cases.len(), 7);
    for case in cases {
        let name = case.name;
        let darktable = golden::xmp::module_params(case.xmp, TONE_EQUALIZER).unwrap();
        // darktable's fields, in its order, are the schema's: nine bands, blending,
        // smoothing, feathering, quantization, contrast_boost and exposure_boost (f32),
        // then details, method and iterations (i32).
        let fields = words(&darktable.bytes);
        let field = |param: &str| {
            let i = schema.params.iter().position(|p| p.name == param).unwrap();
            fields[i]
        };
        let float = |param: &str| f32::from_le_bytes(field(param));
        let int = |param: &str| i32::from_le_bytes(field(param));
        let mut edit = Edit::default();
        let mut set = |control: &str, value: ControlValue| {
            edit.set_control(
                &ToneEqualizer,
                control,
                value,
                &common::photo(),
                &Base::new(OPERATIONS, &common::photo()),
            )
            .unwrap();
        };
        // Each control with darktable's parameter it shows.
        let floats = [
            (BANDS[0], "noise"),
            (BANDS[1], "ultra_deep_blacks"),
            (BANDS[2], "deep_blacks"),
            (BANDS[3], "blacks"),
            (BANDS[4], "shadows"),
            (BANDS[5], "midtones"),
            (BANDS[6], "highlights"),
            (BANDS[7], "whites"),
            (BANDS[8], "speculars"),
            ("zone_shift", "exposure_boost"),
            ("zone_spread", "contrast_boost"),
            ("smoothing_size", "blending"),
            ("follow_edges", "feathering"),
            ("zone_steps", "quantization"),
        ];
        for (control, param) in floats {
            set(control, ControlValue::Number(float(param)));
        }
        // darktable's slider shows σ as `s`, its `gui_update`'s log over log √2 less 1.
        let sigma = float("smoothing");
        let s = sigma.ln() / std::f32::consts::SQRT_2.ln() - 1.0;
        set(CURVE_SMOOTHING, ControlValue::Number(s));
        set(
            SMOOTHING_PASSES,
            ControlValue::Number(int("iterations") as f32),
        );
        set(BRIGHTNESS_FROM, ControlValue::Choice(int("method") as u32));
        // darktable's no, averaged guided filter, guided filter, averaged EIGF and EIGF,
        // as the page lists them: Off, Half, Full, Half, guided and Full, guided.
        let filter = [0, 3, 4, 1, 2][int("details") as usize];
        set(PRESERVE_DETAILS, ControlValue::Choice(filter));

        let instances = edit::instances(&edit, OPERATIONS, TOOLS, &image)
            .all()
            .unwrap();
        let instance = instances.iter().find(|i| id(i) == TONE_EQUALIZER).unwrap();
        let ours = schema.resolve(&instance.params).unwrap();
        let theirs = schema
            .resolve(&golden::ports::plan_values(case).unwrap().unwrap())
            .unwrap();
        for param in schema.params {
            let (a, b) = (ours.get(param.name), theirs.get(param.name));
            match (&a, &b) {
                (&Some(Value::Float(a)), &Some(Value::Float(b))) if param.name == "smoothing" => {
                    assert!(
                        (a - b).abs() <= 2.0 * f32::EPSILON * b,
                        "{name}: σ is {a}, darktable's {b}"
                    );
                    if a != b {
                        println!("Q4 {name}: σ {a}, darktable's {b}");
                    }
                }
                _ => assert_eq!(a, b, "{name}: {}", param.name),
            }
        }

        let geometry = Geometry::full(width, height);
        let ours = toneequal::prepare(&toneequal::settings(&ours), &geometry).unwrap();
        let theirs = toneequal::prepare(&toneequal::settings(&theirs), &geometry).unwrap();
        let (our_passes, their_passes) = (ours.passes(), theirs.passes());
        assert_eq!(our_passes.len(), their_passes.len(), "{name}");
        let mut worst = 0.0_f32;
        for (a, b) in our_passes.iter().zip(&their_passes) {
            assert_eq!(a.entry_point, b.entry_point, "{name}");
            assert_eq!(a.tables, b.tables, "{name}: {}", a.entry_point);
            assert_eq!(a.params.len(), b.params.len(), "{name}: {}", a.entry_point);
            for (x, y) in words(&a.params).into_iter().zip(words(&b.params)) {
                worst = worst.max(apart(x, y));
            }
        }
        let curve = (0..=800)
            .map(|k| -8.0 + f64::from(k) / 100.0)
            .map(|e| (ours.correction(e) / theirs.correction(e) - 1.0).abs())
            .fold(0.0, f64::max);
        assert!(curve <= 1e-6, "{name}: the curve {curve:e} apart");
        println!(
            "Q4 {name}: the kernel's uniforms at most {worst:.1e} from the case's, the curve {curve:.1e}"
        );
    }
}

// Q6: on at darktable's defaults, on the CPU.

/// The tool's defaults, each made explicit, bind the tone equalizer's own, and the
/// tool on at its defaults plans it with no parameter set, darktable's new instance;
/// off, it plans none.
#[test]
fn q6_on_at_darktable_s_defaults_binds_the_operation_s_defaults() {
    switched::on_at_defaults_holds(&ToneEqualizer, TONE_EQUALIZER);
}

// Q7: version 1's edits.

/// Edits version 1 saved, read as a photo opens them, bind the parameters version 1
/// bound: the tone equalizer planned where a value was off its default, with what the
/// binding gives those values, and not planned, the tool off, where none was.
#[test]
fn q7_version_1_s_edits_bind_what_they_bound() {
    let image = common::photo();
    for (saved, values) in [
        (&[("ev_minus_4", "1")][..], &[("ev_minus_4", 1.0)][..]),
        (
            &[
                ("ev_minus_8", "-0.5"),
                ("ev_0", "0.75"),
                ("ev_minus_3", "0"),
            ],
            &[("ev_minus_8", -0.5), ("ev_0", 0.75)],
        ),
        (&[(CURVE_SMOOTHING, "0.5")], &[(CURVE_SMOOTHING, 0.5)]),
    ] {
        let edit = switched::version_1(TOOL, saved);
        assert!(edit.is_on(&ToneEqualizer), "{saved:?}");
        let params = switched::bound(&edit, TONE_EQUALIZER, &image).expect("planned");
        let then = switched::bound(&ROWS.edit_of(values), TONE_EQUALIZER, &image).unwrap();
        assert_eq!(params, then, "{saved:?}");
        assert!(params.iter().next().is_some(), "{saved:?}");
    }
    for saved in [&[("ev_minus_1", "0")][..], &[]] {
        let edit = switched::version_1(TOOL, saved);
        assert!(!edit.is_on(&ToneEqualizer), "{saved:?}");
        assert!(edit.is_empty(), "{saved:?}");
        assert!(
            switched::bound(&edit, TONE_EQUALIZER, &image).is_none(),
            "{saved:?}"
        );
    }
}
