// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2009-2026  darktable developers (ported from src/iop/temperature.c)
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

//! White Balance's invariants (`docs/tools/white-balance.md`, Invariants), one test per
//! row, each named after its row. The small raw runs on CI's software GPUs, the CPU rows
//! everywhere; the raw.pixls.us corpus runs locally, with `APERTRUST_RAW_CORPUS` naming
//! it:
//!
//! ```sh
//! cargo test --release -p apertrust-tools --test white_balance -- --ignored --nocapture
//! ```
//!
//! White Balance acts in the raw stage, which a synthetic picture in the working space
//! skips, so every rendering row runs the small raw, from its mosaic, and reads the frame,
//! colorout's output before it is rounded to 8 bits.

#[expect(
    dead_code,
    reason = "White balance's rows are exact and run the small raw alone"
)]
mod common;
#[expect(
    dead_code,
    reason = "White balance's corpus rows read each raw's context and plan, so they need no corpus bench"
)]
mod corpus;
mod on_by_default;

use apertrust_color::white_balance::{
    COEFFICIENT_MAX, Matrices, TEMPERATURE_RANGE, TINT_RANGE, temperature_to_xyz,
};
use apertrust_engine::edit::{self, Edit, Held};
use apertrust_engine::pipeline::{self, Instance, Limits, Pipe};
use apertrust_operations::OPERATIONS;
use apertrust_plugin::{ImageContext, ParamValues, Value, WhiteBalancePreset};
use apertrust_tools::processing::white_balance::{
    CAMERA_PRESET_NAMES, CAMERA_PRESETS, COEFFICIENTS, SETTINGS, SETTINGS_ROW, TEMPERATURE_TINT,
    WhiteBalance,
};
use apertrust_tools::{Base, ControlValue, Controls, Mark, Moment, ProcessingTool, Row, TOOLS};
use golden::cases::CASES;

use common::{Bench, Rendered, exact, id, raw_context, small_raw};
use corpus::each_corpus_raw;

const TOOL: &str = "white_balance";
/// The operation it drives.
const OPERATION: &str = "temperature";

/// What every rendering row reads: the frame, colorout's output.
#[derive(Debug, Clone, Copy)]
struct Frame;

impl common::Measure for Frame {
    fn keep(self, _: &mut Vec<Instance<'static>>, _: bool) {}
}

fn number(value: f32) -> ControlValue {
    ControlValue::Number(value)
}

/// Every operation's defaults for `image`, kept for the last photo asked, since the rows
/// ask for them on each move and building them resolves every operation.
fn base(image: &ImageContext) -> std::rc::Rc<Base> {
    thread_local! {
        static LAST: std::cell::RefCell<Option<(ImageContext, std::rc::Rc<Base>)>> =
            const { std::cell::RefCell::new(None) };
    }
    LAST.with_borrow_mut(|last| match last {
        Some((asked, base)) if asked == image => base.clone(),
        _ => {
            let base = std::rc::Rc::new(Base::new(OPERATIONS, image));
            *last = Some((image.clone(), base.clone()));
            base
        }
    })
}

/// The setting called `option`, as `preset` holds it.
fn setting(option: &str) -> ControlValue {
    ControlValue::Choice(SETTINGS.iter().position(|&o| o == option).unwrap() as u32)
}

/// The operation's parameter a control sets: its own name, but for Light's `preset`,
/// Emerald's `various` and Prepare for colour calibration's `late_correction`.
fn param(control: &str) -> &str {
    match control {
        "light" => "preset",
        "emerald" => "various",
        "prepare_for_colour_calibration" => "late_correction",
        other => other,
    }
}

/// The small raw through the viewport, where White Balance's moves show.
fn bench() -> Bench {
    let (mosaic, image) = small_raw(0.0);
    let viewport = Pipe::Viewport {
        width: 40,
        height: 30,
    };
    Bench::mosaic(&mosaic, image, viewport)
}

/// Every control as `edit` leaves it on `image`: its value over its default for the photo.
fn every(edit: &Edit, image: &ImageContext) -> Controls {
    let definition = WhiteBalance.definition();
    let mut values = WhiteBalance.defaults(image, &base(image));
    for (control, value) in edit.tool(TOOL).iter().flat_map(|set| set.values()) {
        values.set(definition.control(control).unwrap().id, value.clone());
    }
    values
}

fn coefficients(values: &Controls) -> [f32; 3] {
    COEFFICIENTS.map(|control| values.number(control))
}

/// `control`, a control or a coordinate of the view, set on `image` as the session sets it,
/// with its follow writes (decision 27).
fn set(edit: &mut Edit, held: &mut Held, control: &str, value: ControlValue, image: &ImageContext) {
    let before = edit.clone();
    if WhiteBalance.definition().coordinate(control).is_some() {
        edit.set_coordinate(held, &WhiteBalance, control, value, image, &base(image))
            .unwrap();
    } else {
        edit.set_control(&WhiteBalance, control, value, image, &base(image))
            .unwrap();
    }
    let set = edit::written(&WhiteBalance, control);
    edit.follow(&before, &WhiteBalance, set, image, &base(image))
        .unwrap();
}

/// `control` reset on `image` as the session resets it, with its follow writes.
fn reset(edit: &mut Edit, held: &mut Held, control: &str, image: &ImageContext) {
    let before = edit.clone();
    if WhiteBalance.definition().coordinate(control).is_some() {
        edit.reset_coordinate(held, &WhiteBalance, control, image, &base(image))
            .unwrap();
    } else {
        edit.reset_control(&WhiteBalance, control).unwrap();
    }
    let set = edit::written(&WhiteBalance, control);
    edit.follow(&before, &WhiteBalance, set, image, &base(image))
        .unwrap();
}

/// Settings' `option` applied, as the session applies it: the option's values, no follow
/// writes.
fn apply(edit: &mut Edit, option: &str, image: &ImageContext) {
    edit.apply_preset(&WhiteBalance, SETTINGS_ROW, option, image, &base(image))
        .unwrap();
}

/// What the operation renders an unedited `image` with, every parameter resolved.
fn operation_defaults(image: &ImageContext) -> ParamValues {
    let operation = apertrust_operations::operation(OPERATION).unwrap();
    operation
        .schema()
        .resolve_over(&operation.defaults(image), &ParamValues::new())
        .unwrap()
}

/// A control's value as its parameter holds it.
fn as_param(value: &ControlValue) -> Value {
    match value {
        ControlValue::Number(value) => Value::Float(*value),
        ControlValue::Choice(index) => Value::Choice(*index),
        ControlValue::Bool(on) => Value::Bool(*on),
        other => panic!("no White balance control holds {other:?}"),
    }
}

// W0: every control at its default.

/// Edits that leave every control at its default for `image`: each written at it, and
/// each kept there.
fn untouched(image: &ImageContext) -> Vec<Edit> {
    let controls = WhiteBalance.definition().controls;
    let defaults = WhiteBalance.defaults(image, &base(image));
    let mut written = Edit::default();
    let mut kept = Edit::default();
    for control in controls {
        let value = defaults.get(control.id).unwrap().clone();
        written
            .set_control(&WhiteBalance, control.id, value, image, &base(image))
            .unwrap();
        kept.keep(&WhiteBalance, control.id, true).unwrap();
    }
    vec![written, kept]
}

/// The tool's untouched values are the operation's own on `image`.
fn defaults_are_the_operation_s(image: &ImageContext) {
    let resolved = operation_defaults(image);
    let defaults = WhiteBalance.defaults(image, &base(image));
    for control in WhiteBalance.definition().controls {
        let default = as_param(defaults.get(control.id).unwrap());
        assert_eq!(
            resolved.get(param(control.id)),
            Some(default),
            "{}",
            control.id
        );
    }
}

#[test]
fn w0_every_control_at_its_default_renders_as_no_edit() {
    for pipe in [
        Pipe::Export,
        Pipe::Viewport {
            width: 40,
            height: 30,
        },
    ] {
        let (mosaic, image) = small_raw(0.0);
        let mut bench = Bench::mosaic(&mosaic, image.clone(), pipe);
        defaults_are_the_operation_s(&image);
        let none = bench.edit(&Edit::default(), Frame);
        let mut moved = Edit::default();
        moved
            .set_control(&WhiteBalance, "red", number(2.5), &image, &base(&image))
            .unwrap();
        bench.edit(&moved, Frame);
        for edit in untouched(&image) {
            let values = edit.tool(TOOL).unwrap();
            let off = values.off_defaults(&WhiteBalance.defaults(&image, &base(&image)));
            assert!(WhiteBalance.bind(&off, &image, &base(&image)).is_empty());
            assert!(exact(&none, &bench.edit(&edit, Frame)), "W0 on {pipe:?}");
        }
    }
}

// W1: each control moved, then reset.

/// What each move sets, as the session sets it: a coefficient, a temperature, a tint.
fn moves() -> Vec<(&'static str, ControlValue)> {
    vec![
        ("red", number(2.5)),
        ("green", number(1.2)),
        ("blue", number(0.9)),
        ("temperature", number(3500.0)),
        ("tint", number(-18.0)),
    ]
}

/// W1: each control moved as the session moves it changes the frame, and Settings'
/// camera reference; as shot, which the defaults hold, does not. Each renders as no edit
/// once the tool is reset, and once the controls it wrote are reset, control by control:
/// a coefficient, temperature or tint reset that way leaves its follow write, `preset`
/// user modified with the as-shot coefficients and the late correction it kept, which
/// darktable's master renders as the defaults.
#[test]
fn w1_a_control_moved_and_reset_renders_as_no_edit() {
    let mut bench = bench();
    let image = bench.image.clone();
    let none = bench.edit(&Edit::default(), Frame);
    for (control, value) in moves() {
        let (mut edit, mut held) = (Edit::default(), Held::default());
        set(&mut edit, &mut held, control, value, &image);
        let moved: Rendered = bench.edit(&edit, Frame);
        assert_ne!(none.pixels, moved.pixels, "{control} changes the frame");
        let mut reset_tool = edit.clone();
        reset_tool.reset_tool(&WhiteBalance);
        assert!(exact(&none, &bench.edit(&reset_tool, Frame)), "{control}");
        reset(&mut edit, &mut held, control, &image);
        let left = every(&edit, &image);
        assert_eq!(
            coefficients(&left),
            coefficients(&WhiteBalance.defaults(&image, &base(&image)))
        );
        assert_eq!(left.get("light"), Some(&setting("custom")), "{control}");
        assert!(exact(&none, &bench.edit(&edit, Frame)), "{control}");
    }
    for option in ["as_shot", "calibration_reference"] {
        let mut edit = Edit::default();
        apply(&mut edit, option, &image);
        let moved = bench.edit(&edit, Frame);
        assert_eq!(none.pixels == moved.pixels, option == "as_shot", "{option}");
        let mut held = Held::default();
        let row = WhiteBalance.definition().preset(SETTINGS_ROW).unwrap();
        for control in row.controls {
            reset(&mut edit, &mut held, control, &image);
        }
        assert_eq!(edit, Edit::default(), "{option}");
        assert!(exact(&none, &bench.edit(&edit, Frame)), "{option}");
    }
}

// W2: the order temperature and tint were set in.

/// Temperature then tint, and tint then temperature, the session holding the view's
/// other coordinate: the same coefficients, bit for bit, and the same frame.
#[test]
fn w2_temperature_and_tint_give_the_same_coefficients_whichever_came_first() {
    let mut one = bench();
    let image = one.image.clone();
    let both = |first: (&str, f32), second: (&str, f32)| {
        let (mut edit, mut held) = (Edit::default(), Held::default());
        set(&mut edit, &mut held, first.0, number(first.1), &image);
        set(&mut edit, &mut held, second.0, number(second.1), &image);
        edit
    };
    let a = both(("temperature", 4300.0), ("tint", -10.0));
    let b = both(("tint", -10.0), ("temperature", 4300.0));
    assert_eq!(a, b);
    let mut other = bench();
    assert!(exact(&one.edit(&a, Frame), &other.edit(&b, Frame)));
}

// W3: the view.

/// A grid of temperature and tint over their ranges, by `steps` each, ends included.
fn grid(steps: usize) -> impl Iterator<Item = [f64; 2]> {
    let (t0, t1) = TEMPERATURE_RANGE;
    let (k0, k1) = TINT_RANGE;
    (0..=steps).flat_map(move |i| {
        (0..=steps).map(move |j| {
            let (a, b) = (i as f64 / steps as f64, j as f64 / steps as f64);
            [t0 + (t1 - t0) * a, k0 + (k1 - k0) * b]
        })
    })
}

/// The tint the page shows for darktable's ratio, `−100·ln(tint)`, written here again so
/// the rows below keep to darktable's ratio and read the page's conversion through the
/// view alone.
fn shown_tint(ratio: f32) -> f32 {
    (-100.0 * f64::from(ratio).ln()) as f32
}

/// darktable's tint ratio for a tint the page shows.
fn ratio_of(shown: f32) -> f32 {
    (-f64::from(shown) / 100.0).exp() as f32
}

/// Temperature and tint as the tool's view gives them for `coefficients`, the rest at
/// `defaults`, the tool's for `image`, the tint as darktable's ratio.
fn viewed(coefficients: [f32; 3], defaults: &Controls, image: &ImageContext) -> [f32; 2] {
    let mut values = defaults.clone();
    for (control, value) in COEFFICIENTS.into_iter().zip(coefficients) {
        values.set(control, number(value));
    }
    let coordinates = WhiteBalance.view(TEMPERATURE_TINT, &values, image).unwrap();
    [coordinates[0], ratio_of(coordinates[1])]
}

/// The coefficients the view's inverse gives for a temperature and a tint, the tint as
/// darktable's ratio.
fn unviewed([temperature, tint]: [f32; 2], image: &ImageContext) -> [f32; 3] {
    let values = WhiteBalance
        .unview(TEMPERATURE_TINT, &[temperature, shown_tint(tint)], image)
        .unwrap();
    COEFFICIENTS.map(|control| match values.get(control) {
        Some(ControlValue::Number(value)) => *value,
        other => panic!("{control} is {other:?}"),
    })
}

/// The temperatures darktable's model gives twins across 4000 K, where its light switches
/// from a black body to daylight and Z/X steps down by 4 %: a coordinate there may come
/// back as its twin, with the same coefficients (`apertrust_color::white_balance`).
const TWINS: (f32, f32) = (3900.33, 4102.41);

/// Whether the coefficients lie in their sliders' 0 to 8, where the model is well
/// conditioned.
fn in_range(coefficients: [f32; 3]) -> bool {
    coefficients.iter().all(|&c| (0.0..=8.0).contains(&c))
}

/// Whether an edit can store the coefficients: each within its control's range, which
/// holds what temperature and tint give past the sliders' 8.
fn stored(coefficients: [f32; 3]) -> bool {
    let definition = WhiteBalance.definition();
    (COEFFICIENTS.into_iter().zip(coefficients)).all(|(control, c)| {
        definition
            .control(control)
            .unwrap()
            .check(&number(c))
            .is_ok()
    })
}

/// W3 on `image`, the worst of its round trips.
#[derive(Debug, Clone, Copy)]
struct RoundTrips {
    /// The coordinates', where the coefficients they give lie in their range: the
    /// temperature's in kelvin and relative to it, and the tint's.
    kelvin: f64,
    relative: f64,
    tint: f64,
    /// The as-shot coefficients' through the view and back, in `f32` units.
    units: f32,
}

/// W3's round trips on `image`, the twins across 4000 K left out unless `twins`.
fn round_trips(image: &ImageContext, twins: bool) -> RoundTrips {
    let defaults = WhiteBalance.defaults(image, &base(image));
    let (mut kelvin, mut relative, mut tint) = (0.0f64, 0.0f64, 0.0f64);
    for [t, k] in grid(60) {
        let coordinates = [t as f32, k as f32];
        let coefficients = unviewed(coordinates, image);
        if !in_range(coefficients) || (!twins && (TWINS.0..=TWINS.1).contains(&coordinates[0])) {
            continue;
        }
        let [back, back_tint] = viewed(coefficients, &defaults, image);
        kelvin = kelvin.max(f64::from((back - coordinates[0]).abs()));
        relative = relative.max(f64::from((back / coordinates[0] - 1.0).abs()));
        tint = tint.max(f64::from((back_tint - coordinates[1]).abs()));
    }
    let shot = coefficients(&defaults);
    let back = unviewed(viewed(shot, &defaults, image), image);
    let units = (0..3)
        .map(|c| (back[c] - shot[c]).abs() / shot[c].abs().max(1.0) / f32::EPSILON)
        .fold(0.0, f32::max);
    RoundTrips {
        kelvin,
        relative,
        tint,
        units,
    }
}

impl RoundTrips {
    /// What W3 holds in CI: the temperature within 1e-6 of itself, a few `f32` units of it,
    /// the tint within 1e-6, the coefficients within 4 `f32` units.
    fn hold(&self) -> bool {
        self.relative <= 1e-6 && self.tint <= 1e-6 && self.units <= 4.0
    }
}

/// The image contexts W3 to W5 run on without the corpus: the small raw's camera, and two
/// cameras of darktable's integration tests, the Canon EOS 40D and the Fujifilm X-T4.
fn cameras() -> Vec<ImageContext> {
    let with = |white_balance: Vec<f32>, matrix: [[f32; 3]; 3]| {
        let mut image = raw_context(8, 8, 0.0);
        let camera = image.camera.as_mut().unwrap();
        camera.white_balance = Some(white_balance);
        camera.xyz_to_camera = Some(matrix.map(|row| row.map(|v| v / 10000.0)));
        image
    };
    vec![
        raw_context(8, 8, 0.0),
        with(
            vec![2.115_234_4, 1.0, 1.398_437_5],
            [
                [6071.0, -747.0, -856.0],
                [-7653.0, 15365.0, 2441.0],
                [-2025.0, 2553.0, 7315.0],
            ],
        ),
        with(
            vec![1.9139073, 1.0, 2.1887417],
            [
                [13426.0, -6334.0, -1177.0],
                [-4244.0, 12136.0, 2371.0],
                [-580.0, 1303.0, 5980.0],
            ],
        ),
    ]
}

/// W3: temperature and tint, a view of the coefficients through darktable's model. Where
/// the coefficients a coordinate gives lie in their range, it comes back within 1e-6 of
/// its temperature and 1e-6 in tint, but for darktable's twins across 4000 K; and the
/// as-shot coefficients come back, normalised to green 1, within a few `f32` units.
#[test]
fn w3_temperature_and_tint_round_trip() {
    for image in cameras() {
        let trips = round_trips(&image, false);
        println!("W3: {trips:?}");
        assert!(trips.hold(), "{trips:?}");
    }
}

/// W3's proposed bound, 0.01 K and 1e-6 in tint, everywhere in the coordinates' ranges.
/// It fails twice: from 3900.33 K to 4102.41 K, where darktable's model gives a
/// temperature a twin across 4000 K with the same Z/X, so the view of its coefficients may
/// give the twin; and above about 20000 K, where an `f32` temperature steps by 0.002 K
/// and the coefficients' own rounding moves it by a few steps, 0.014 K at most, 6e-7 of
/// it (decision 30).
#[test]
#[ignore = "fails across 4000 K, darktable's twins, and above 20000 K by f32's steps (decision 30)"]
fn w3_temperature_and_tint_round_trip_to_0_01_k_everywhere() {
    for image in cameras() {
        let trips = round_trips(&image, true);
        assert!(trips.kelvin <= 0.01 && trips.tint <= 1e-6, "{trips:?}");
    }
}

// W4: darktable's model.

/// darktable's `_mul2temp`: `_mul2xyz`, then `_XYZ_to_temperature`'s bisection to 1 K,
/// the tint from the last temperature it tried, both clamped to their ranges. The last
/// temperature tried is given too.
fn darktable_mul2temp(matrices: &Matrices, coefficients: [f64; 3]) -> (f64, f64, f64) {
    let xyz = matrices.xyz(coefficients);
    let (mut max, mut min) = (TEMPERATURE_RANGE.1, TEMPERATURE_RANGE.0);
    let mut t = (max + min) / 2.0;
    let mut tried = t;
    let mut light = temperature_to_xyz(t);
    while max - min > 1.0 {
        tried = t;
        light = temperature_to_xyz(t);
        if light[2] / light[0] > xyz[2] / xyz[0] {
            max = t;
        } else {
            min = t;
        }
        t = (max + min) / 2.0;
    }
    let tint = (light[1] / light[0]) / (xyz[1] / xyz[0]);
    let (t, tint) = (
        t.clamp(TEMPERATURE_RANGE.0, TEMPERATURE_RANGE.1),
        tint.clamp(TINT_RANGE.0, TINT_RANGE.1),
    );
    (t, tint, tried)
}

/// darktable's `_temp2mul`, normalised as `_temp_tint_callback` does.
fn darktable_temp2mul(matrices: &Matrices, t: f64, tint: f64) -> [f64; 3] {
    let mut xyz = temperature_to_xyz(t);
    xyz[1] /= tint;
    let camera: [f64; 3] =
        std::array::from_fn(|k| (0..3).map(|i| matrices.xyz_to_camera[k][i] * xyz[i]).sum());
    let mul = camera.map(|c| 1.0 / c);
    [mul[0] / mul[1], 1.0, mul[2] / mul[1]]
}

/// W4: the view against darktable's `_mul2temp` and `_temp2mul` restated in `f64`: the
/// same coefficients from the same coordinates within 1e-9 relative, the same temperature
/// within darktable's 1 K bisection, and darktable's tint the model's at the temperature
/// it last tried, within 1e-6.
fn w4_holds(image: &ImageContext) {
    let matrices = Matrices::camera(&image.camera.as_ref().unwrap().xyz_to_camera.unwrap());
    for [t, k] in grid(40) {
        let ours = matrices.coefficients(t, k);
        let theirs = darktable_temp2mul(&matrices, t, k);
        for c in 0..3 {
            assert!(
                (ours[c] - theirs[c]).abs() <= 1e-9 * theirs[c].abs(),
                "{t} {k}"
            );
        }
        if !ours.iter().all(|&c| c > 0.0 && c <= 8.0) {
            continue;
        }
        let [our_t, _] = matrices.temperature_tint(ours);
        let (their_t, their_tint, tried) = darktable_mul2temp(&matrices, ours);
        assert!((our_t - their_t).abs() <= 1.0, "{t} {k}: {our_t} {their_t}");
        let at = apertrust_color::white_balance::tint_at(tried, matrices.xyz(ours));
        if (TINT_RANGE.0..=TINT_RANGE.1).contains(&at) {
            assert!((at - their_tint).abs() <= 1e-6, "{t} {k}");
        }
    }
}

#[test]
fn w4_the_view_is_darktable_s_model() {
    for image in cameras() {
        w4_holds(&image);
    }
}

/// W4's anchor, hard-coded numbers alone, so a wrong table entry, constant or
/// pseudoinverse cannot pass it as it would the restatement above, which calls the model:
/// the Fujifilm X-T50's as-shot coefficients in darktable's sidecar, under rawler's X-T50
/// D65 matrix, read 6311 K and tint 1.022 at darktable's digits, as darktable's
/// panel shows them; and 6311 K at tint 1.022 gives coefficients within the panel's
/// rounding of the sidecar's, pinned at the model's value.
#[test]
fn w4_the_x_t50_s_as_shot_reads_as_darktable_s_panel() {
    let mut image = raw_context(8, 8, 0.0);
    let camera = image.camera.as_mut().unwrap();
    camera.white_balance = Some(vec![2.1655629, 1.0, 1.5264901]);
    camera.xyz_to_camera = Some([
        [1.1809, -0.5358, -0.1141],
        [-0.4248, 1.2164, 0.2343],
        [-0.0514, 0.1097, 0.5848],
    ]);
    let defaults = WhiteBalance.defaults(&image, &base(&image));
    let [t, tint] = viewed(coefficients(&defaults), &defaults, &image);
    assert_eq!(
        (t.round(), (tint * 1000.0).round()),
        (6311.0, 1022.0),
        "{t} K, {tint}"
    );
    let given = unviewed([6311.0, 1.022], &image);
    let sidecar = [2.1655629f32, 1.0, 1.5264901];
    // Within the panel's rounding, half a kelvin and half a thousandth of tint, the red
    // and blue coefficients move by 0.0026 and 0.0009 at most.
    for c in 0..3 {
        assert!((given[c] - sidecar[c]).abs() <= 0.003, "{given:?}");
    }
    let pinned = [2.163_987_5f32, 1.0, 1.525_930_2];
    for c in 0..3 {
        assert!((given[c] - pinned[c]).abs() <= 1e-6, "{given:?}");
    }
}

// W5: Settings.

/// W5 on `image`: each option writes darktable's values and reads back; the label is the
/// mode, as darktable's master's `gui_update` names it; from image area is never given,
/// an option that turns the picker on; user modified writes back the memory the session
/// keeps, darktable's `mod_coeff`.
fn w5_holds(image: &ImageContext) {
    let camera = image.camera.as_ref().unwrap();
    let as_shot = coefficients(&WhiteBalance.defaults(image, &base(image)));
    // darktable's D65coeffs: from the colour matrix, else every one 1.
    let daylight = camera.xyz_to_camera.map_or([1.0; 3], |matrix| {
        apertrust_color::daylight_multipliers(&matrix).map(|v| v as f32)
    });
    let defaults = WhiteBalance.defaults(image, &base(image));
    let fourth = defaults.get("emerald").cloned();
    // The late correction as shot writes, on where the camera has a colour matrix.
    let late = Some(ControlValue::Bool(camera.xyz_to_camera.is_some()));
    assert_eq!(
        defaults.get("prepare_for_colour_calibration").cloned(),
        late
    );
    for (option, expected, various, late) in [
        ("as_shot", as_shot, fourth, late.clone()),
        ("calibration_reference", daylight, Some(number(1.0)), None),
    ] {
        let values = WhiteBalance.preset(SETTINGS_ROW, option, image).unwrap();
        assert_eq!(coefficients(&values), expected, "{option}");
        // All four, as `_temp_params_from_array` writes them.
        assert_eq!(values.get("emerald").cloned(), various, "{option}");
        assert_eq!(values.get("light"), Some(&setting(option)), "{option}");
        assert_eq!(
            values.get("prepare_for_colour_calibration").cloned(),
            late,
            "{option}"
        );
        let mut every = WhiteBalance.defaults(image, &base(image));
        for (control, value) in values.iter() {
            every.set(control, value.clone());
        }
        let matching = WhiteBalance.matching(SETTINGS_ROW, &every, image);
        assert_eq!(matching.as_deref(), Some(option), "{option}");
    }
    for option in ["picked_area", "custom"] {
        assert_eq!(WhiteBalance.preset(SETTINGS_ROW, option, image), None);
    }
    // From image area turns the picker on, which the session offers wherever the photo can
    // be edited.
    let row = WhiteBalance.definition().preset(SETTINGS_ROW).unwrap();
    assert_eq!(row.pickers, [("picked_area", "spot")]);
    assert!(WhiteBalance.definition().picker("spot").is_some());
    // User modified writes the session's memory back, darktable's `mod_coeff`: as the photo
    // opens, the defaults' four coefficients; after a move, the four it leaves; with the
    // late correction as as shot writes it.
    let opened = WhiteBalance.remember(Moment::Opened, &Controls::new(), &defaults, image);
    let user = WhiteBalance
        .recall(SETTINGS_ROW, "custom", &opened, image)
        .unwrap();
    assert_eq!(coefficients(&user), coefficients(&defaults));
    assert_eq!(user.get("emerald"), defaults.get("emerald"));
    assert_eq!(user.get("light"), Some(&setting("custom")));
    assert_eq!(user.get("prepare_for_colour_calibration").cloned(), late);
    let mut moved = defaults.clone();
    moved.set("blue", number(coefficients(&defaults)[2] + 0.25));
    let remembered = WhiteBalance.remember(Moment::Moved("blue"), &opened, &moved, image);
    let user = WhiteBalance
        .recall(SETTINGS_ROW, "custom", &remembered, image)
        .unwrap();
    assert_eq!(coefficients(&user), coefficients(&moved));
    // The label is the mode, whatever the coefficients: as shot at the defaults and with
    // red moved, user modified once `preset` says so, at the as-shot coefficients too.
    let label = |values: &Controls| WhiteBalance.matching(SETTINGS_ROW, values, image);
    assert_eq!(label(&defaults).as_deref(), Some("as_shot"));
    let mut moved = defaults.clone();
    moved.set("red", number(as_shot[0] + 0.01));
    assert_eq!(label(&moved).as_deref(), Some("as_shot"));
    let mut user = defaults.clone();
    user.set("light", setting("custom"));
    assert_eq!(label(&user).as_deref(), Some("custom"));
}

#[test]
fn w5_settings_writes_darktable_s_values_and_names_them() {
    for image in cameras() {
        w5_holds(&image);
        let mut without = image.clone();
        without.camera.as_mut().unwrap().xyz_to_camera = None;
        w5_holds(&without);
    }
}

// W6: follow writes.

/// W6: a coefficient, temperature and tint, each moved from as shot, write `preset`
/// user modified, kept, in the same change, the late correction left as it was. The
/// session's own test is
/// `a_white_balance_coefficient_writes_user_modified_and_a_setting_writes_none` in
/// `crates/engine/src/session/tests/gestures.rs`.
#[test]
fn w6_a_coefficient_temperature_or_tint_writes_user_modified() {
    let image = raw_context(8, 8, 0.0);
    for (control, value) in moves() {
        let (mut edit, mut held) = (Edit::default(), Held::default());
        set(&mut edit, &mut held, control, value, &image);
        let values = edit.tool(TOOL).unwrap();
        assert_eq!(values.get("light"), Some(&setting("custom")), "{control}");
        assert_eq!(values.mark("light"), Some(Mark::Kept), "{control}");
        let instances = edit::instances(&edit, OPERATIONS, TOOLS, &image)
            .all()
            .unwrap();
        let temperature = instances.iter().find(|i| id(i) == OPERATION).unwrap();
        assert_eq!(
            temperature.params.get("preset"),
            Some(Value::Choice(2)),
            "{control}"
        );
        assert_eq!(
            values.get("prepare_for_colour_calibration"),
            None,
            "{control}"
        );
    }
}

/// W6: `preset` set or reset by itself writes the coefficients Light's option writes, as
/// darktable's `_preset_tune_callback` does, so the stored coefficients are the ones as
/// shot and camera reference apply: after each step of each sequence set as the session
/// sets it, red at 2.1 then as shot first, on each camera with its matrix and without,
/// the operation's parameters hold as shot only with the as-shot coefficients and the
/// late correction as shot writes, and camera reference only with the D65 ones.
#[test]
fn w6_as_shot_and_camera_reference_hold_their_own_coefficients() {
    let (as_shot, d65) = (
        Some(setting("as_shot")),
        Some(setting("calibration_reference")),
    );
    let sequences: [&[(&str, Option<ControlValue>)]; 6] = [
        &[("red", Some(number(2.1))), ("light", as_shot.clone())],
        &[("blue", Some(number(0.9))), ("light", None)],
        &[
            ("temperature", Some(number(3500.0))),
            ("light", as_shot.clone()),
        ],
        &[("light", d65.clone()), ("light", as_shot.clone())],
        &[("light", d65), ("light", None)],
        &[("light", as_shot), ("tint", Some(number(-18.0)))],
    ];
    let mut images = cameras();
    images.extend(cameras().into_iter().map(|mut image| {
        image.camera.as_mut().unwrap().xyz_to_camera = None;
        image
    }));
    for image in images {
        let own = |option| {
            let values = WhiteBalance.preset(SETTINGS_ROW, option, &image).unwrap();
            (
                coefficients(&values).map(Value::Float),
                values.get("prepare_for_colour_calibration").map(as_param),
            )
        };
        let (as_shot, late) = own("as_shot");
        let (daylight, _) = own("calibration_reference");
        for sequence in sequences {
            let (mut edit, mut held) = (Edit::default(), Held::default());
            for (control, value) in sequence {
                match value {
                    Some(value) => set(&mut edit, &mut held, control, value.clone(), &image),
                    None => reset(&mut edit, &mut held, control, &image),
                }
                let instances = edit::instances(&edit, OPERATIONS, TOOLS, &image)
                    .all()
                    .unwrap();
                let set = &instances
                    .iter()
                    .find(|i| id(i) == OPERATION)
                    .unwrap()
                    .params;
                let operation = apertrust_operations::operation(OPERATION).unwrap();
                let params = (operation.schema())
                    .resolve_over(&operation.defaults(&image), set)
                    .unwrap();
                let bound = COEFFICIENTS.map(|control| params.get(control).unwrap());
                match params.get("preset") {
                    Some(Value::Choice(0)) => {
                        assert_eq!(bound, as_shot, "{sequence:?}");
                        assert_eq!(params.get("late_correction"), late, "{sequence:?}");
                    }
                    Some(Value::Choice(3)) => assert_eq!(bound, daylight, "{sequence:?}"),
                    _ => {}
                }
            }
        }
    }
}

// W7: darktable's match.

/// darktable's master `legacy_params` from version 4 (`temperature.c:190-211` at the
/// commit decision 27 names), restated on the params' bytes: the 20 bytes of version 4,
/// then `late_correction`, "as shot to reference" (4) as shot (0) with it, every other
/// preset as it was, those after it one lower, without it.
fn darktable_v4_to_v5(v4: &[u8]) -> Vec<u8> {
    let preset = i32::from_le_bytes(v4[16..20].try_into().unwrap());
    let (preset, late) = match preset {
        4 => (0, 1i32),
        later if later > 4 => (later - 1, 0),
        other => (other, 0),
    };
    [&v4[..16], &preset.to_le_bytes(), &late.to_le_bytes()].concat()
}

/// W7: the temperature parameters of every golden sidecar that has them, version 4 with
/// a `preset` darktable knows, migrated to version 5 as darktable's master migrates them,
/// set as the tool's controls, bind exactly darktable's. Test 0174's, darktable's
/// scene-referred default, "as shot to reference", becomes as shot with the late
/// correction.
#[test]
fn w7_each_golden_sidecar_s_values_bind_darktable_s_parameters() {
    let image = raw_context(8, 8, 0.0);
    let mut sidecars = 0;
    for case in CASES {
        // darktable migrates an older sidecar's with `preset` unknown, which no control
        // holds; version 4's alone are W7's.
        let Ok(params) = golden::xmp::module_params(case.xmp, OPERATION) else {
            continue;
        };
        if params.version != 4 {
            continue;
        }
        assert_eq!(params.bytes.len(), 20, "{}", case.name);
        // darktable's own buttons may store version 4's `preset` as unknown too,
        // `DT_IOP_TEMP_UNKNOWN`, −1, which no control holds either.
        let v4 = i32::from_le_bytes(params.bytes[16..20].try_into().unwrap());
        if v4 == -1 {
            continue;
        }
        let v5 = darktable_v4_to_v5(&params.bytes);
        let word = |i: usize| <[u8; 4]>::try_from(&v5[4 * i..4 * i + 4]).unwrap();
        let preset = i32::from_le_bytes(word(4));
        let preset = (apertrust_operations::temperature::DARKTABLE_PRESETS.iter())
            .position(|value| *value == preset)
            .unwrap() as u32;
        let late = i32::from_le_bytes(word(5)) != 0;
        if case.name == "channelmixerrgb-default" {
            assert_eq!((v4, preset, late), (4, 0, true), "test 0174");
        }
        // Each control, the operation's parameter it sets and darktable's value.
        let theirs: Vec<(&str, &str, ControlValue)> = vec![
            ("red", "red", number(f32::from_le_bytes(word(0)))),
            ("green", "green", number(f32::from_le_bytes(word(1)))),
            ("blue", "blue", number(f32::from_le_bytes(word(2)))),
            ("light", "preset", ControlValue::Choice(preset)),
            (
                "prepare_for_colour_calibration",
                "late_correction",
                ControlValue::Bool(late),
            ),
        ];
        let mut edit = Edit::default();
        for (name, _, value) in &theirs {
            edit.set_control(&WhiteBalance, name, value.clone(), &image, &base(&image))
                .unwrap();
        }
        let instances = edit::instances(&edit, OPERATIONS, TOOLS, &image)
            .all()
            .unwrap();
        let instance = instances.iter().find(|i| id(i) == OPERATION).unwrap();
        let operation = instance.operation;
        let ours = operation
            .schema()
            .resolve_over(&operation.defaults(&image), &instance.params)
            .unwrap();
        for (_, param, value) in &theirs {
            assert_eq!(
                ours.get(param),
                Some(as_param(value)),
                "{}: {param}",
                case.name
            );
        }
        sidecars += 1;
    }
    println!("W7 holds on {sidecars} sidecars");
    assert!(sidecars >= 1);
}

/// W8: background only, as the raw stage: the tool never offers itself on a layer.
#[test]
fn w8_it_works_on_the_background_only() {
    let definition = WhiteBalance.definition();
    assert!(!definition.layers);
}

/// W9: temperature and tint are unavailable without the camera's colour matrix (decision
/// 30), the coefficients and the setting available, and Settings offers as shot, camera
/// reference and as shot to reference with a matrix or without, as darktable does;
/// Emerald, a four-colour sensor's `various`, which darktable shows on such a sensor alone
/// and temperature does not port, is a control not ported in no row, Settings writing it.
#[test]
fn w9_temperature_and_tint_need_the_camera_s_matrix() {
    let with = raw_context(8, 8, 0.0);
    let mut without = with.clone();
    without.camera.as_mut().unwrap().xyz_to_camera = None;
    let definition = WhiteBalance.definition();
    for (image, matrix) in [(&with, true), (&without, false)] {
        let values = WhiteBalance.defaults(image, &base(image));
        for id in ["temperature", "tint"] {
            assert_eq!(WhiteBalance.available(id, &values, image), matrix, "{id}");
        }
        for control in definition.controls {
            assert!(WhiteBalance.available(control.id, &values, image));
        }
        let offered: Vec<&str> = SETTINGS
            .into_iter()
            .filter(|option| WhiteBalance.preset(SETTINGS_ROW, option, image).is_some())
            .collect();
        assert_eq!(offered, ["as_shot", "calibration_reference"]);
    }
    let various = definition.control("emerald").unwrap();
    assert!(various.unported);
    assert!(
        definition
            .rows()
            .all(|row| !row.controls().contains(&"emerald"))
    );
    assert!(
        definition
            .preset(SETTINGS_ROW)
            .unwrap()
            .controls
            .contains(&"emerald")
    );
    assert!(matches!(
        definition.tool.tabs[0].rows.last(),
        Some(Row::Group(apertrust_tools::Group {
            id: "raw_multipliers",
            kind: apertrust_tools::GroupKind::Collapsible,
            ..
        }))
    ));
}

// W13: the fallback.

/// W13: a colour raw with no as-shot multipliers and no colour matrix takes the camera's
/// first white balance preset entry, whatever its name and tuning, its first three
/// channels over green's, the fourth green's, as darktable's `_find_coeffs`; without
/// presets darktable's 2, 1, 1.5. The presets are not read where the raw records its
/// as-shot multipliers or has a matrix. The tool's defaults are the operation's on each,
/// and camera reference without a matrix is darktable's 1, 1, 1.
#[test]
fn w13_without_multipliers_or_a_matrix_the_first_preset_entry_is_as_shot() {
    let entry = |name: &str, tuning, channels| WhiteBalancePreset {
        name: name.to_owned(),
        tuning,
        channels,
    };
    let presets = [
        entry("daylight", -9, [3.0, 1.2, 2.4, 0.0]),
        entry("daylight", 0, [2.0, 1.0, 1.5, 0.0]),
        entry("cloudy", 0, [2.25, 1.0, 1.25, 0.0]),
    ];
    let camera = |white_balance: Option<Vec<f32>>, matrix: bool, listed: bool| {
        let mut image = raw_context(8, 8, 0.0);
        let camera = image.camera.as_mut().unwrap();
        camera.white_balance = white_balance;
        if !matrix {
            camera.xyz_to_camera = None;
        }
        if listed {
            camera.white_balance_presets = presets.clone().into();
        }
        image
    };
    let as_shot = |image: &ImageContext| {
        defaults_are_the_operation_s(image);
        let defaults = WhiteBalance.defaults(image, &base(image));
        (coefficients(&defaults), defaults.number("emerald"))
    };
    let first = [(3.0f64 / 1.2) as f32, 1.0, (2.4f64 / 1.2) as f32];
    assert_eq!(as_shot(&camera(None, false, true)), (first, 1.0));
    assert_eq!(as_shot(&camera(None, false, false)), ([2.0, 1.0, 1.5], 1.0));
    // The as-shot multipliers, and daylight's from the matrix, come first.
    let recorded = Some(vec![1.8, 1.0, 1.6]);
    assert_eq!(
        as_shot(&camera(recorded.clone(), false, true)),
        as_shot(&camera(recorded, false, false))
    );
    assert_eq!(
        as_shot(&camera(None, true, true)),
        as_shot(&camera(None, true, false))
    );
    assert_ne!(as_shot(&camera(None, true, true)).0, first);
    // Camera reference without a matrix: 1, 1, 1, presets or none.
    for listed in [true, false] {
        let image = camera(None, false, listed);
        let reference = WhiteBalance
            .preset(SETTINGS_ROW, "calibration_reference", &image)
            .unwrap();
        assert_eq!(coefficients(&reference), [1.0; 3]);
    }
}

// W15: the picker.

/// W15: a pick on a grey patch of a synthetic raw, White Balance's pick of the patch's
/// reading, its means per CFA colour at temperature's input as the session measures them,
/// makes temperature's output over the patch neutral, R = G = B, within 1e-5 relative. The
/// patch lies under a light that leaves red, green and blue at their own levels, in a
/// gradient the area leaves out, every mean above darktable's 0.001 floor and every
/// coefficient inside 0 to 8, where the invariant holds.
#[test]
fn w15_a_pick_on_a_grey_patch_makes_it_neutral() {
    use apertrust_engine::compute::GpuImage;
    use apertrust_engine::pipeline::Pipeline;
    use apertrust_tools::pick::{PickKeys, Reading, Stats};

    let (width, height) = (32u32, 32u32);
    let patch = 8..24u32;
    // Red, green and blue of the grey under the light, of the raw's 4000.
    let levels = [1180u16, 2410, 1730];
    let colour = |x: u32, y: u32| [0, 1, 1, 2][((y % 2) * 2 + x % 2) as usize];
    let mosaic: Vec<u16> = (0..width * height)
        .map(|i| {
            let (x, y) = (i % width, i / width);
            if patch.contains(&x) && patch.contains(&y) {
                levels[colour(x, y)]
            } else {
                (300 + 100 * x + 7 * y) as u16
            }
        })
        .collect();
    let image = raw_context(width, height, 0.0);
    // The area's reading at temperature's input, rawprepare's value over the white, per
    // colour, as the session's `picker_mosaic` measures it.
    let (mut sum, mut count) = ([0f64; 3], [0u32; 3]);
    for y in patch.clone() {
        for x in patch.clone() {
            let c = colour(x, y);
            sum[c] += f64::from(mosaic[(y * width + x) as usize]) / 4000.0;
            count[c] += 1;
        }
    }
    let [r, g, b] = std::array::from_fn(|c| (sum[c] / f64::from(count[c])) as f32);
    let stats = Stats {
        mean: [r, g, b, 0.0],
        min: [r, g, b, f32::MAX],
        max: [r, g, b, -f32::MAX],
    };
    let reading = Reading {
        input: stats,
        output: None,
        input_maximum: [1.0; 3],
        input_profile: None,
    };
    let values = WhiteBalance.defaults(&image, &base(&image));
    let picked = WhiteBalance
        .pick(
            "spot",
            &reading,
            &values,
            &image,
            &[],
            None,
            None,
            PickKeys::default(),
        )
        .unwrap();
    let mut edit = Edit::default();
    let picker = WhiteBalance.definition().picker("spot").unwrap();
    edit.pick(&WhiteBalance, picker, &picked.writes, &image, &base(&image))
        .unwrap();
    assert_eq!(
        edit.tool(TOOL).and_then(|values| values.get("light")),
        Some(&setting("picked_area"))
    );
    // The raw stage as far as temperature, at full resolution.
    let instances: Vec<Instance> = edit::instances(&edit, OPERATIONS, TOOLS, &image)
        .all()
        .unwrap()
        .into_iter()
        .filter(|instance| matches!(id(instance), "rawprepare" | "temperature"))
        .collect();
    assert_eq!(instances.len(), 2);
    let gpu = common::gpu();
    let input = GpuImage::upload_mosaic(gpu, width, height, &mosaic).unwrap();
    let plan = pipeline::plan(
        &instances,
        &image,
        input.desc(),
        Pipe::Export,
        &Limits::of(gpu),
    )
    .unwrap();
    let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, input)).unwrap();
    pipeline.render(gpu).unwrap();
    let output = pipeline.output().download_mosaic(gpu).unwrap();
    let (mut low, mut high) = ([f64::MAX; 3], [f64::MIN; 3]);
    for y in patch.clone() {
        for x in patch.clone() {
            let (c, v) = (colour(x, y), f64::from(output[(y * width + x) as usize]));
            (low[c], high[c]) = (low[c].min(v), high[c].max(v));
        }
    }
    let lowest = low.into_iter().fold(f64::MAX, f64::min);
    let highest = high.into_iter().fold(f64::MIN, f64::max);
    let off = highest / lowest - 1.0;
    println!("W15: R, G and B within {off:.2e} of each other, {lowest} to {highest}");
    assert!(off <= 1e-5, "W15: {off:e} relative, {low:?} to {high:?}");
}

// W19: temperature and tint past the coefficients' sliders.

/// A colour raw under the Canon EOS 5D Mark III's colour matrix, rawler's: every end and
/// corner of temperature's and tint's ranges gives coefficients of 0 or more, and tint's
/// magenta end a red past the sliders' 8 at every temperature.
fn past_eight() -> ImageContext {
    let mut image = raw_context(8, 8, 0.0);
    let camera = image.camera.as_mut().unwrap();
    camera.white_balance = Some(vec![2.0, 1.0, 1.5]);
    camera.xyz_to_camera = Some([
        [0.6722, -0.0635, -0.0963],
        [-0.4287, 1.2460, 0.2028],
        [-0.0908, 0.2162, 0.5668],
    ]);
    image
}

/// W19: Temperature and Tint at the ends of their ranges and at its corners, on
/// [`past_eight`]'s camera, each set as the session sets it, are applied, never refused:
/// the coefficients those coordinates give, unclamped as darktable's `_temp_tint_callback`
/// stores them, red past 8 on the magenta end, and the operation's parameters the same.
/// Temperature and tint read back as set.
#[test]
fn w19_temperature_and_tint_past_the_sliders_are_applied_and_read_back() {
    let image = past_eight();
    let (cool, warm) = (TEMPERATURE_RANGE.0 as f32, TEMPERATURE_RANGE.1 as f32);
    // The shown tint's ends: +200 magenta, −84 green.
    let (magenta, green) = (200.0, -84.0);
    let cases = [
        (cool, 0.0, false),
        (warm, 0.0, false),
        (5000.0, magenta, true),
        (5000.0, green, false),
        (cool, magenta, true),
        (cool, green, false),
        (warm, magenta, true),
        (warm, green, false),
    ];
    for (temperature, tint, past) in cases {
        let (mut edit, mut held) = (Edit::default(), Held::default());
        set(
            &mut edit,
            &mut held,
            "temperature",
            number(temperature),
            &image,
        );
        set(&mut edit, &mut held, "tint", number(tint), &image);
        let values = every(&edit, &image);
        let given = WhiteBalance
            .unview(TEMPERATURE_TINT, &[temperature, tint], &image)
            .unwrap();
        let case = format!("{temperature} K, tint {tint}");
        assert_eq!(coefficients(&values), coefficients(&given), "{case}");
        println!("W19: {case}: {:?}", coefficients(&values));
        assert_eq!(values.number("red") > 8.0, past, "{case}: {values:?}");
        let written = edit.tool(TOOL).unwrap();
        let off = written.off_defaults(&WhiteBalance.defaults(&image, &base(&image)));
        let bound = WhiteBalance.bind(&off, &image, &base(&image));
        // Green, 1 at the defaults too, sets nothing.
        let set: Vec<_> = (bound.iter())
            .filter(|setting| COEFFICIENTS.contains(&setting.param))
            .map(|setting| (setting.param, setting.value.clone()))
            .collect();
        let want: Vec<_> = ["red", "blue"]
            .map(|control| (control, Value::Float(values.number(control))))
            .into();
        assert_eq!(set, want, "{case}");
        let back = WhiteBalance
            .view(TEMPERATURE_TINT, &values, &image)
            .unwrap();
        assert!(
            (back[0] - temperature).abs() <= 1e-6 * temperature,
            "{case}: {back:?}"
        );
        // A thousandth of the shown tint, 1e-5 of darktable's ratio, as W16 holds it.
        assert!((back[1] - tint).abs() <= 1e-3, "{case}: {back:?}");
    }
}

/// W19: a red past 8 that temperature and tint give renders as it is stored: `temperature`
/// multiplies each red photosite by it, unclamped, as darktable's does.
#[test]
fn w19_a_coefficient_past_8_renders_unclamped() {
    use apertrust_engine::compute::GpuImage;
    use apertrust_engine::pipeline::Pipeline;

    let (width, height) = (8u32, 8u32);
    let image = past_eight();
    let (mut edit, mut held) = (Edit::default(), Held::default());
    set(&mut edit, &mut held, "temperature", number(5000.0), &image);
    set(&mut edit, &mut held, "tint", number(200.0), &image);
    let red = every(&edit, &image).number("red");
    assert!(red > 8.0, "{red}");
    println!("W19: red {red} rendered");
    // Low enough that no photosite reaches the white times the coefficient.
    let mosaic: Vec<u16> = (0..width * height).map(|i| 10 + i as u16).collect();
    let instances: Vec<Instance> = edit::instances(&edit, OPERATIONS, TOOLS, &image)
        .all()
        .unwrap()
        .into_iter()
        .filter(|instance| matches!(id(instance), "rawprepare" | "temperature"))
        .collect();
    let gpu = common::gpu();
    let input = GpuImage::upload_mosaic(gpu, width, height, &mosaic).unwrap();
    let plan = pipeline::plan(
        &instances,
        &image,
        input.desc(),
        Pipe::Export,
        &Limits::of(gpu),
    )
    .unwrap();
    let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, input)).unwrap();
    pipeline.render(gpu).unwrap();
    let output = pipeline.output().download_mosaic(gpu).unwrap();
    // The raw's pattern, red at the top left of each 2 × 2, its white 4000.
    for y in (0..height).step_by(2) {
        for x in (0..width).step_by(2) {
            let at = (y * width + x) as usize;
            let want = f64::from(mosaic[at]) / 4000.0 * f64::from(red);
            let got = f64::from(output[at]);
            assert!(
                (got - want).abs() <= 1e-5 * want,
                "{x}, {y}: {got} for {want}"
            );
        }
    }
}

// The corpus, locally.

/// W0, W3, W4 and W5 on every corpus raw, every temperature at its as-shot tint in range,
/// as `crates/tools/tests/builtin.rs` holds the view, and the reach of temperature and
/// tint on each camera: the coefficients the corners of their ranges give, which lie
/// outside the sliders' 0 to 8 on every one, and the share of the grid the session
/// refuses, its coefficients negative or past the operation's bound.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn w_rows_on_the_corpus() {
    let mut raws = 0;
    each_corpus_raw(|name, image, input| {
        defaults_are_the_operation_s(&image);
        let keys = |edit: &Edit| -> Vec<(&str, u64)> {
            let instances = edit::instances(edit, OPERATIONS, TOOLS, &image)
                .all()
                .unwrap();
            pipeline::plan(
                &instances,
                &image,
                input.desc(),
                Pipe::Export,
                &Limits::NONE,
            )
            .unwrap()
            .operations
            .iter()
            .map(|op| (op.id, op.key))
            .collect()
        };
        let none = keys(&Edit::default());
        for edit in untouched(&image) {
            assert_eq!(keys(&edit), none, "W0 on {name}");
        }
        let trips = round_trips(&image, false);
        assert!(trips.hold(), "W3 on {name}: {trips:?}");
        // builtin.rs's check for the view: every temperature at the as-shot tint.
        let defaults = WhiteBalance.defaults(&image, &base(&image));
        let [_, tint] = viewed(coefficients(&defaults), &defaults, &image);
        for step in 0..=100 {
            let t = TEMPERATURE_RANGE.0
                + (TEMPERATURE_RANGE.1 - TEMPERATURE_RANGE.0) * step as f64 / 100.0;
            let given = unviewed([t as f32, tint], &image);
            assert!(in_range(given), "{name}: {t} K at tint {tint}: {given:?}");
        }
        w4_holds(&image);
        w5_holds(&image);
        let shot = viewed(coefficients(&defaults), &defaults, &image);
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        let mut corners = Vec::new();
        let (mut outside, mut refused, mut points) = (0, 0, 0);
        // The tints at which every temperature gives coefficients in range.
        let mut whole: Vec<f64> = Vec::new();
        for [t, k] in grid(60) {
            let given = unviewed([t as f32, k as f32], &image);
            for c in given {
                (low, high) = (low.min(c), high.max(c));
            }
            points += 1;
            outside += usize::from(!in_range(given));
            refused += usize::from(!stored(given));
            let corner = (t == TEMPERATURE_RANGE.0 || t == TEMPERATURE_RANGE.1)
                && (k == TINT_RANGE.0 || k == TINT_RANGE.1);
            if corner && !in_range(given) {
                corners.push(format!("{t} K {k}"));
            }
        }
        for [_, k] in grid(60).take(61) {
            let every = grid(60)
                .filter(|&[_, tint]| tint == k)
                .all(|[t, tint]| in_range(unviewed([t as f32, tint as f32], &image)));
            if every {
                whole.push(k);
            }
        }
        let band = match (whole.first(), whole.last()) {
            (Some(a), Some(b)) => format!("{a:.3} to {b:.3}"),
            _ => "none".to_owned(),
        };
        println!(
            "{name}: as shot {:.0} K, tint {:.3}; coefficients {low:.3} to {high:.3}, {:.0} % of the grid outside 0 to 8, {:.0} % refused; every temperature in range for tints {band}; corners outside: {}",
            shot[0],
            shot[1],
            100.0 * outside as f64 / points as f64,
            100.0 * refused as f64 / points as f64,
            if corners.is_empty() {
                "none".to_owned()
            } else {
                corners.join(", ")
            }
        );
        raws += 1;
    });
    println!("W0, W3, W4, W5 and the as-shot tint's temperatures hold on {raws} raws");
}

// W10 to W12: the camera's presets.

/// The `preset` control's own options, before the camera's presets: Settings' four, then
/// the one not ported, the operation's `unknown`.
const OWN: [&str; 5] = [
    "as_shot",
    "picked_area",
    "custom",
    "calibration_reference",
    "unknown",
];

/// darktable's file, as `dt_wb_presets_init` reads it: each camera's make, model and
/// entries, names lowercased, a missing tuning 0.
fn file_cameras() -> Vec<(String, String, Vec<WhiteBalancePreset>)> {
    let file: serde_json::Value =
        serde_json::from_str(include_str!("../../../data/wb_presets.json")).unwrap();
    let mut cameras = Vec::new();
    for maker in file["wb_presets"].as_array().unwrap() {
        for model in maker["models"].as_array().unwrap() {
            let entries = model["presets"].as_array().unwrap().iter().map(|entry| {
                let channels = entry["channels"].as_array().unwrap();
                WhiteBalancePreset {
                    name: entry["name"].as_str().unwrap().to_lowercase(),
                    tuning: entry["tuning"].as_i64().unwrap_or(0) as i32,
                    channels: std::array::from_fn(|c| channels[c].as_f64().unwrap()),
                }
            });
            cameras.push((
                maker["maker"].as_str().unwrap().to_owned(),
                model["model"].as_str().unwrap().to_owned(),
                entries.collect(),
            ));
        }
    }
    cameras
}

/// A raw whose camera is `make` `model` with `entries` as its presets.
fn with_presets(make: &str, model: &str, entries: &[WhiteBalancePreset]) -> ImageContext {
    let mut image = raw_context(8, 8, 0.0);
    let camera = image.camera.as_mut().unwrap();
    camera.make = make.to_owned();
    camera.model = model.to_owned();
    camera.white_balance_presets = entries.to_vec().into();
    image
}

/// The position of the first entry of each preset `_generate_preset_combo` lists: an
/// entry whose name is not the previous one's, 50 at most.
fn darktable_list(entries: &[WhiteBalancePreset]) -> Vec<usize> {
    let mut found = Vec::new();
    let mut name: Option<&str> = None;
    for (i, entry) in entries.iter().enumerate() {
        if found.len() >= 50 {
            break;
        }
        if name != Some(entry.name.as_str()) {
            name = Some(&entry.name);
            found.push(i);
        }
    }
    found
}

/// What `_preset_tune_callback` writes into the parameters at a tuning of 0 for the preset
/// whose first entry is at `first`, `_temp_params_from_array`'s four floats, or none where
/// it finds neither an entry at 0 nor two around it and leaves the coefficients as they
/// are.
fn darktable_at_zero(entries: &[WhiteBalancePreset], first: usize) -> Option<[f32; 4]> {
    let name = &entries[first].name;
    let (min, mut max) = (first, first);
    if entries[first].tuning != 0 {
        let mut last = entries[first].tuning;
        let mut i = first + 1;
        while i < entries.len() && entries[i].name == *name {
            if entries[i].tuning > last {
                max = i;
                last = entries[i].tuning;
            }
            i += 1;
        }
    }
    let same = |i: usize| i < entries.len() && entries[i].name == *name;
    let mut i = min;
    while i <= max && same(i) {
        if entries[i].tuning == 0 {
            return Some(entries[i].channels.map(|c| c as f32));
        }
        i += 1;
    }
    let mut i = min + 1;
    while i <= max && same(i) {
        let (a, b) = (&entries[i - 1], &entries[i]);
        if a.tuning < 0 && b.tuning > 0 {
            // `dt_wb_preset_interpolate` at the tuning 0, the fourth left 0.
            let t = (f64::from(-a.tuning) / f64::from(b.tuning - a.tuning)).clamp(0.0, 1.0);
            let at = |k: usize| (1.0 / ((1.0 - t) / a.channels[k] + t / b.channels[k])) as f32;
            return Some([at(0), at(1), at(2), 0.0]);
        }
        i += 1;
    }
    None
}

/// `preset` as the tool's choice for the camera preset `id`.
fn camera_option(id: &str) -> ControlValue {
    let options = match WhiteBalance.definition().control("light").unwrap().kind {
        apertrust_tools::ControlKind::Choice { options, .. } => options,
        _ => unreachable!(),
    };
    ControlValue::Choice(options.iter().position(|&o| o == id).unwrap() as u32)
}

/// The id of the camera preset called `name`.
fn id_of(name: &str) -> &'static str {
    let at = CAMERA_PRESET_NAMES.iter().position(|&n| n == name).unwrap();
    CAMERA_PRESETS[at]
}

/// W12: every name in darktable's file is an id of `CAMERA_PRESETS`, one to one; on every
/// model the file lists the camera lists one option per name in the file's order, 50 at
/// most, under its maker and model, and the five Settings options with them for `preset`;
/// a camera the file lacks, and an image that is not a raw, list none.
#[test]
fn w12_the_list_is_darktable_s_on_every_model() {
    assert_eq!(CAMERA_PRESET_NAMES.len(), CAMERA_PRESETS.len());
    let distinct = |names: &[&str]| {
        names
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    };
    assert_eq!(distinct(&CAMERA_PRESET_NAMES), CAMERA_PRESET_NAMES.len());
    assert_eq!(distinct(&CAMERA_PRESETS), CAMERA_PRESETS.len());
    let cameras = file_cameras();
    let mut in_file = std::collections::BTreeSet::new();
    for (make, model, entries) in &cameras {
        in_file.extend(entries.iter().map(|entry| entry.name.as_str()));
        let image = with_presets(make, model, entries);
        let listed = WhiteBalance.listed(SETTINGS_ROW, &Controls::new(), &image);
        let expected: Vec<&str> = (darktable_list(entries).into_iter())
            .map(|i| id_of(&entries[i].name))
            .collect();
        let ids: Vec<&str> = listed.iter().map(|listed| listed.id.as_str()).collect();
        assert_eq!(ids, expected, "{make} {model}");
        for listed in &listed {
            assert_eq!(
                listed.label,
                apertrust_tools::ListedLabel::Message {
                    id: CAMERA_PRESETS.iter().find(|id| **id == listed.id).unwrap(),
                    args: Vec::new(),
                },
                "{make} {model}"
            );
        }
        assert_eq!(
            WhiteBalance.listed_heading(SETTINGS_ROW, &image),
            Some(format!("{make} {model}"))
        );
        // `preset` lists the tool's own five and these, by their place in its options.
        let options = WhiteBalance.options("light", &image);
        assert_eq!(options[..OWN.len()], OWN, "{make} {model}");
        let mut listed_options: Vec<&str> = options[OWN.len()..].to_vec();
        listed_options.sort_unstable_by_key(|o| CAMERA_PRESETS.iter().position(|id| id == o));
        let mut sorted: Vec<&str> = expected.clone();
        sorted.sort_unstable_by_key(|o| CAMERA_PRESETS.iter().position(|id| id == o));
        assert_eq!(listed_options, sorted, "{make} {model}");
        assert!(expected.len() <= 50, "{make} {model}");
        assert!(expected.len() <= CAMERA_PRESETS.len());
    }
    // Every name darktable's file gives is one of the 90.
    let names: std::collections::BTreeSet<&str> = CAMERA_PRESET_NAMES.into_iter().collect();
    assert_eq!(in_file, names);
    // No camera, a camera the file lacks, an image that is not a raw.
    for image in [
        raw_context(8, 8, 0.0),
        with_presets("Nowhere", "Nothing", &[]),
        ImageContext::full(8, 8),
    ] {
        assert!(
            WhiteBalance
                .listed(SETTINGS_ROW, &Controls::new(), &image)
                .is_empty()
        );
        assert_eq!(WhiteBalance.listed_heading(SETTINGS_ROW, &image), None);
        assert_eq!(WhiteBalance.options("light", &image), OWN);
    }
}

/// W10: each preset a camera lists writes what `_preset_tune_callback` writes at a tuning
/// of 0 (the untuned entry's three channels as `f32`, else its interpolation, `various` 1,
/// and `preset` the preset; `preset` alone where darktable leaves the coefficients, and
/// nothing where a coefficient is outside the control's 0 to a million), written into an edit
/// the operation binds to its `camera` preset and read back as that preset, and setting
/// `preset` by itself writes the same coefficients.
#[test]
fn w10_each_camera_preset_writes_darktable_s_values_and_reads_back() {
    let (mut checked, mut left, mut interpolated, mut outside) = (0, 0, 0, 0);
    for (n, (make, model, entries)) in file_cameras().iter().enumerate() {
        let image = with_presets(make, model, entries);
        let as_shot = coefficients(&WhiteBalance.defaults(&image, &base(&image)));
        for first in darktable_list(entries) {
            let preset = id_of(&entries[first].name);
            let option = camera_option(preset);
            let expected = darktable_at_zero(entries, first);
            let in_range = |c: [f32; 4]| c[..3].iter().all(|c| (0.0..=COEFFICIENT_MAX).contains(c));
            let given = WhiteBalance.preset(SETTINGS_ROW, preset, &image);
            let label = format!("{make} {model}: {preset}");
            match expected {
                Some(c) if !in_range(c) => {
                    outside += 1;
                    assert_eq!(given, None, "{label}");
                    continue;
                }
                Some(c) => {
                    let values = given.clone().expect(&label);
                    assert_eq!(coefficients(&values), [c[0], c[1], c[2]], "{label}");
                    assert_eq!(values.get("emerald"), Some(&number(1.0)), "{label}");
                    assert_eq!(values.get("light"), Some(&option), "{label}");
                    assert_eq!(values.iter().count(), 5, "{label}");
                    interpolated += usize::from(entries[first].tuning != 0);
                }
                None => {
                    left += 1;
                    let values = given.clone().expect(&label);
                    assert_eq!(values.iter().count(), 1, "{label}");
                    assert_eq!(values.get("light"), Some(&option), "{label}");
                }
            }
            checked += 1;
            // Setting `preset` by itself writes the coefficients, as the callback does.
            let (mut edit, mut held) = (Edit::default(), Held::default());
            set(&mut edit, &mut held, "light", option.clone(), &image);
            let stored = every(&edit, &image);
            assert_eq!(stored.get("light"), Some(&option), "{label}");
            assert_eq!(
                coefficients(&stored),
                expected.map_or(as_shot, |c| [c[0], c[1], c[2]]),
                "{label}"
            );
            // Written whole, read back as the preset, even where its coefficients are as
            // shot's or camera reference's: master's `gui_update` labels as shot and
            // camera reference by their mode alone and matches a saved camera preset.
            let mut values = WhiteBalance.defaults(&image, &base(&image));
            for (control, value) in given.unwrap().iter() {
                values.set(control, value.clone());
            }
            let matching = WhiteBalance.matching(SETTINGS_ROW, &values, &image);
            if expected.is_some() {
                assert_eq!(matching.as_deref(), Some(preset), "{label}");
            }
            // Only the first model of each ten goes through the operation's parameters.
            if n % 10 != 0 {
                continue;
            }
            let mut edit = Edit::default();
            edit.apply_preset(&WhiteBalance, SETTINGS_ROW, preset, &image, &base(&image))
                .unwrap();
            let instances = edit::instances(&edit, OPERATIONS, TOOLS, &image)
                .all()
                .unwrap();
            let temperature = instances.iter().find(|i| id(i) == OPERATION);
            let params = &temperature.unwrap().params;
            assert_eq!(params.get("preset"), Some(Value::Choice(5)), "{label}");
        }
    }
    println!(
        "W10: {checked} presets, {interpolated} of them starting at another tuning, {left} leaving the coefficients, {outside} outside the control's range"
    );
    assert!(
        checked > 4000 && interpolated > 0,
        "{checked} {interpolated}"
    );
}

/// W10 on the cases darktable's file has none of: a preset whose entries leave the tuning of
/// 0 out and lie on one side of it, where the callback finds no two around 0 and leaves the
/// coefficients, so only `preset` is written, as the option and as `preset` set alone; one
/// that has two around 0, interpolated in `f64`; one past the sliders' 8, which darktable
/// stores unclamped and the option writes as it is; and one outside the control's range,
/// which the option refuses.
#[test]
fn w10_a_preset_darktable_leaves_the_coefficients_for_writes_preset_alone() {
    let entry = |name: &str, tuning, red: f64| WhiteBalancePreset {
        name: name.to_owned(),
        tuning,
        channels: [red, 1.0, 1.5, 0.0],
    };
    let entries = [
        entry("daylight", -3, 2.0),
        entry("daylight", -1, 2.2),
        entry("cloudy", -4, 1.5),
        entry("cloudy", 2, 3.0),
        entry("shade", 0, 9.0),
        entry("sunny", 0, 2.0 * f64::from(COEFFICIENT_MAX)),
        entry("flash", -2, 2.0),
        entry("flash", 2, 3.0),
    ];
    let image = with_presets("Maker", "Model", &entries);
    let as_shot = coefficients(&WhiteBalance.defaults(&image, &base(&image)));
    // Daylight: -3 and -1, none at 0 and none around it.
    let values = WhiteBalance
        .preset(SETTINGS_ROW, "daylight", &image)
        .unwrap();
    assert_eq!(values.iter().count(), 1);
    assert_eq!(values.get("light"), Some(&camera_option("daylight")));
    let (mut edit, mut held) = (Edit::default(), Held::default());
    set(
        &mut edit,
        &mut held,
        "light",
        camera_option("daylight"),
        &image,
    );
    assert_eq!(coefficients(&every(&edit, &image)), as_shot);
    // Cloudy: -4 and 2, 1/((1 - t)/a + t/b) at t = 2/3.
    let values = WhiteBalance.preset(SETTINGS_ROW, "cloudy", &image).unwrap();
    let t = 4.0f64 / 6.0;
    let red = (1.0 / ((1.0 - t) / 1.5 + t / 3.0)) as f32;
    assert_eq!(values.number("red"), red);
    assert_eq!(
        values.number("blue"),
        (1.0 / ((1.0 - t) / 1.5 + t / 1.5)) as f32
    );
    // Flash: -2 and 2, halfway.
    let values = WhiteBalance.preset(SETTINGS_ROW, "flash", &image).unwrap();
    assert_eq!(values.number("red"), (1.0 / (0.5 / 2.0 + 0.5 / 3.0)) as f32);
    // Shade is at 0 and past the sliders' 8, which the control holds.
    let values = WhiteBalance.preset(SETTINGS_ROW, "shade", &image).unwrap();
    assert_eq!(values.number("red"), 9.0);
    // Sunny is past the control's range.
    assert_eq!(WhiteBalance.preset(SETTINGS_ROW, "sunny", &image), None);
}

/// W10 on the Olympus C5050Z's two presets with a coefficient past 8, White fluorescent and
/// Incandescent, whose entries at +7 hold 8.094203 and 8.066667: darktable's file, which
/// has no Finetune here, applies each at its untuned entry, as `_preset_tune_callback` at 0
/// does; and given as the entry at 0, as a file with no tuning would, the coefficients are
/// stored as darktable stores them, unclamped, as `f32`, and read back as the preset.
#[test]
fn w10_the_c5050z_s_presets_past_8_are_applied_unclamped() {
    let cameras = file_cameras();
    let (make, model, entries) = cameras
        .iter()
        .find(|(_, model, _)| model == "C5050Z")
        .unwrap();
    for (name, untuned, past) in [
        ("white fluorescent", [1.0, 1.07563, 3.151_261], 8.094_203),
        ("incandescent", [1.0, 1.094_017, 3.123_932], 8.066_667),
    ] {
        let preset = id_of(name);
        let label = format!("{make} {model}: {preset}");
        let image = with_presets(make, model, entries);
        let values = WhiteBalance.preset(SETTINGS_ROW, preset, &image).unwrap();
        assert_eq!(coefficients(&values), untuned.map(|c| c as f32), "{label}");
        // The +7 entry as the preset's one entry at 0.
        let at_7 = entries
            .iter()
            .find(|entry| entry.name == name && entry.tuning == 7)
            .unwrap();
        assert_eq!(at_7.channels[2], past, "{label}");
        let only = WhiteBalancePreset {
            tuning: 0,
            ..at_7.clone()
        };
        let image = with_presets(make, model, &[only]);
        let values = WhiteBalance.preset(SETTINGS_ROW, preset, &image).unwrap();
        let expected = [0, 1, 2].map(|c| at_7.channels[c] as f32);
        assert_eq!(coefficients(&values), expected, "{label}");
        assert!(expected[2] > 8.0, "{label}");
        assert_eq!(values.get("light"), Some(&camera_option(preset)), "{label}");
        let mut every = WhiteBalance.defaults(&image, &base(&image));
        for (control, value) in values.iter() {
            every.set(control, value.clone());
        }
        let matching = WhiteBalance.matching(SETTINGS_ROW, &every, &image);
        assert_eq!(matching.as_deref(), Some(preset), "{label}");
    }
}

/// W11: a preset darktable's edit holds at a tuning other than 0 (the coefficients of an
/// entry at another tuning, `preset` the preset), set as the tool's controls, reads user
/// modified, as Custom, keeps the coefficients as darktable stored them, and binds the
/// operation's own, so the render is darktable's; no late correction runs.
#[test]
fn w11_a_finetuned_preset_reads_user_modified_and_binds_darktable_s_coefficients() {
    let mut tried = 0;
    for (make, model, entries) in file_cameras().iter() {
        let image = with_presets(make, model, entries);
        let untuned: Vec<[f32; 3]> = (darktable_list(entries).into_iter())
            .filter_map(|first| darktable_at_zero(entries, first))
            .map(|c| [c[0], c[1], c[2]])
            .collect();
        let as_shot = coefficients(&WhiteBalance.defaults(&image, &base(&image)));
        for entry in entries.iter().filter(|entry| entry.tuning != 0) {
            let stored = [0, 1, 2].map(|c| entry.channels[c] as f32);
            let near = |other: &[f32; 3]| (0..3).all(|c| (other[c] - stored[c]).abs() < 1e-5);
            if !stored.iter().all(|c| (0.0..=8.0).contains(c))
                || untuned.iter().any(near)
                || near(&as_shot)
            {
                continue;
            }
            let preset = id_of(&entry.name);
            let mut values = WhiteBalance.defaults(&image, &base(&image));
            for (control, value) in COEFFICIENTS.iter().zip(stored) {
                values.set(control, number(value));
            }
            values.set("light", camera_option(preset));
            let matching = WhiteBalance.matching(SETTINGS_ROW, &values, &image);
            assert_eq!(
                matching.as_deref(),
                Some("custom"),
                "{make} {model}: {preset}"
            );
            assert_eq!(coefficients(&values), stored);
            let mut edit = Edit::default();
            for (control, value) in values.iter() {
                edit.set_control(&WhiteBalance, control, value.clone(), &image, &base(&image))
                    .unwrap();
            }
            let instances = edit::instances(&edit, OPERATIONS, TOOLS, &image)
                .all()
                .unwrap();
            let set = &instances
                .iter()
                .find(|i| id(i) == OPERATION)
                .unwrap()
                .params;
            let operation = apertrust_operations::operation(OPERATION).unwrap();
            let params = (operation.schema())
                .resolve_over(&operation.defaults(&image), set)
                .unwrap();
            let bound = COEFFICIENTS.map(|control| params.get(control).unwrap());
            assert_eq!(bound, stored.map(Value::Float), "{make} {model}: {preset}");
            assert_eq!(params.get("preset"), Some(Value::Choice(5)));
            tried += 1;
            break;
        }
    }
    println!("W11: {tried} finetuned presets");
    assert!(tried > 50, "{tried}");
}

// Off (decision 115): the tool on by default turned off.

/// The off rows every tool on by default has ([`on_by_default::OffRows`]).
const OFF_ROWS: on_by_default::OffRows = on_by_default::OffRows {
    tool: &apertrust_tools::processing::white_balance::WhiteBalance,
    letter: "W",
};

#[test]
fn off_renders_as_the_default_pipeline_without_its_operations() {
    OFF_ROWS.off_renders_as_the_default_pipeline_without_its_operations();
}

#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn off_on_the_corpus() {
    OFF_ROWS.off_on_the_corpus();
}

/// White Balance off (decision 115) is a plain skip, as darktable's master's disabled
/// `temperature` is (`_wb_from_params` with `piece->enabled` false): no `temperature` in
/// the plan, and the image reaching colorin asks for no late correction, whatever the
/// tool holds, its default late correction or none.
#[test]
fn off_plans_no_temperature_and_no_late_correction() {
    let (mosaic, image) = small_raw(0.0);
    let camera = image.camera.as_ref().unwrap();
    let input = apertrust_engine::compute::GpuImage::upload_mosaic(
        common::gpu(),
        camera.width,
        camera.height,
        &mosaic,
    )
    .unwrap();
    // What the plan of `edit` runs, and whether it leaves colorin the late correction.
    let planned = |edit: &Edit| -> (Vec<&'static str>, bool) {
        let instances = edit::instances(edit, OPERATIONS, TOOLS, &image)
            .all()
            .unwrap();
        let plan = pipeline::plan(
            &instances,
            &image,
            input.desc(),
            Pipe::Export,
            &Limits::NONE,
        )
        .unwrap();
        let ids: Vec<&str> = plan.operations.iter().map(|op| op.id).collect();
        let late = plan.image.applied_white_balance.completes_late_correction();
        (ids, late)
    };
    let (on, late) = planned(&Edit::default());
    assert!(on.contains(&OPERATION) && late, "{on:?}");
    let without: Vec<&str> = on.iter().copied().filter(|id| *id != OPERATION).collect();
    for late_correction in [true, false] {
        let mut off = Edit::default();
        off.set_control(
            &WhiteBalance,
            "prepare_for_colour_calibration",
            ControlValue::Bool(late_correction),
            &image,
            &base(&image),
        )
        .unwrap();
        off.enable(&WhiteBalance, false).unwrap();
        let (ids, late) = planned(&off);
        assert_eq!(ids, without, "{late_correction}");
        assert!(!late, "{late_correction}");
    }
}

/// W18: White Balance's auto adjust (decisions 143 and 156) is the compute
/// `light_from_photo` over `temperature`'s `chroma_grid`, its picker not read: on a reading
/// grey under a light it writes the coefficients its Temperature and Tint sliders write
/// for the light the estimator finds, and nothing on a reading with no grey, where it is
/// not ready with `no_neutral`; without a colour matrix it is not ready with `no_matrix`,
/// and where the reading cannot come as the mosaic is over one binding with
/// `too_large`; before a reading, or with one that cannot come as `temperature` is not
/// planned, it is ready. It excludes Colour Calibration's both ways, and in
/// the handed-over state its compute is unavailable for the reason that hands the light
/// back, Colour Calibration's Light set to From White Balance, an option that control
/// offers; on a monochrome raw the picker's reason stops it, nothing handed back.
#[test]
fn w18_auto_adjust_computes_the_light_from_the_photo_and_hands_it_back() {
    use apertrust_color::light_estimate::{self, Counts, LightEstimate};
    use apertrust_plugin::{CatSource, ReadoutValue};
    use apertrust_tools::processing::colour_calibration::{ColourCalibration, ILLUMINANTS};
    use apertrust_tools::processing::white_balance::{
        AUTO_ADJUST_NO_NEUTRAL, AUTO_ADJUST_TOO_LARGE, CHROMA_GRID, LIGHT_FROM_PHOTO,
    };
    use apertrust_tools::{AutoAdjust, HandBack, NoReading, OperationReadout, Reason};
    let definition = WhiteBalance.definition();
    assert_eq!(
        definition.auto_adjust,
        Some(AutoAdjust::Compute(LIGHT_FROM_PHOTO))
    );
    assert_eq!(
        definition.readouts,
        [OperationReadout {
            id: CHROMA_GRID,
            operation: OPERATION,
        }]
    );
    assert!(definition.computes().any(|id| id == LIGHT_FROM_PHOTO));
    assert!(definition.excludes("colour_calibration"));
    assert!(ColourCalibration.definition().excludes(TOOL));
    let image = raw_context(1, 1, 0.0);
    let values = WhiteBalance.defaults(&image, &base(&image));
    let matrices = Matrices::camera(&image.camera.as_ref().unwrap().xyz_to_camera.unwrap());
    let ready = |image: &ImageContext, readings: &[(&str, &ReadoutValue)]| {
        let come: Vec<_> = (readings.iter())
            .map(|&(id, value)| (id, Ok(value)))
            .collect();
        WhiteBalance.auto_adjust_ready(&values, image, &[], &come)
    };
    let apply = |image: &ImageContext, readings: &[(&str, &ReadoutValue)]| {
        WhiteBalance.apply(LIGHT_FROM_PHOTO, readings, &[], &values, image)
    };
    // A grey under each light, found and written as the sliders write it.
    for (t, tint) in [(3200.0, 1.0), (5500.0, 0.97), (8000.0, 1.03)] {
        let [r, _, b] = matrices.coefficients(t, tint);
        let reading = common::chroma_grid_at(r.ln(), b.ln(), 20_000);
        let readings = [(CHROMA_GRID, &reading)];
        assert_eq!(ready(&image, &readings), Ok(()), "{t} K");
        let ReadoutValue::Grid(grid) = &reading else {
            unreachable!()
        };
        let counts = Counts {
            counts: &grid.counts,
            range: grid.range,
            size: grid.size,
            cells: grid.cells,
        };
        let LightEstimate::Estimate(light) = light_estimate::estimate(&counts, &matrices) else {
            panic!("{t} K: no light found");
        };
        let shown = -100.0 * light.tint.ln();
        let expected = WhiteBalance
            .unview(
                TEMPERATURE_TINT,
                &[light.temperature as f32, shown as f32],
                &image,
            )
            .unwrap();
        let writes = apply(&image, &readings).expect("its writes");
        assert_eq!(writes, expected, "{t} K");
        let written: std::collections::BTreeSet<_> = writes.iter().map(|(id, _)| id).collect();
        assert_eq!(written, COEFFICIENTS.into(), "{t} K");
        // Another compute writes nothing.
        assert_eq!(
            WhiteBalance.apply("other", &readings, &[], &values, &image),
            None
        );
    }
    // A reading with no grey, strongly saturated, and none at all.
    let saturated = common::chroma_grid_at(2.5, -0.8, 20_000);
    let none = [(CHROMA_GRID, &saturated)];
    assert_eq!(ready(&image, &none), Err(Reason(AUTO_ADJUST_NO_NEUTRAL)));
    assert_eq!(apply(&image, &none), None);
    assert_eq!(ready(&image, &[]), Ok(()));
    assert_eq!(apply(&image, &[]), None);
    // A reading that cannot come, as with White Balance off: ready, since its run turns
    // the tool on, which plans `temperature`; but not on a mosaic too large to measure.
    let absent = |why| [(CHROMA_GRID, Err(why))];
    assert_eq!(
        WhiteBalance.auto_adjust_ready(&values, &image, &[], &absent(NoReading::NotPlanned)),
        Ok(())
    );
    assert_eq!(
        WhiteBalance.auto_adjust_ready(&values, &image, &[], &absent(NoReading::TooLarge)),
        Err(Reason(AUTO_ADJUST_TOO_LARGE))
    );
    let known = apertrust_ui::i18n::message_ids();
    assert!(known.iter().any(|id| id == AUTO_ADJUST_TOO_LARGE));
    // Without a colour matrix there is no locus to search.
    let mut no_matrix = image.clone();
    no_matrix.camera.as_mut().unwrap().xyz_to_camera = None;
    let [r, _, b] = matrices.coefficients(5000.0, 1.0);
    let grey = common::chroma_grid_at(r.ln(), b.ln(), 20_000);
    let grey = [(CHROMA_GRID, &grey)];
    let no_matrix_reason = "tool-white_balance-unavailable-no_matrix";
    assert_eq!(ready(&no_matrix, &grey), Err(Reason(no_matrix_reason)));
    assert_eq!(apply(&no_matrix, &grey), None);
    // The hand-back, in the handed-over state alone.
    let why = |image: &ImageContext| WhiteBalance.unavailable(LIGHT_FROM_PHOTO, &values, image);
    assert_eq!(why(&image), None);
    assert_eq!(definition.hand_back(why(&image)), None);
    let handed = ImageContext {
        cat_source: CatSource::OwnLight,
        ..image.clone()
    };
    let back = HandBack {
        control: "light",
        option: "from_white_balance",
        ends: "handed_over",
    };
    assert_eq!(
        definition.hand_back(why(&handed)),
        Some(("colour_calibration", &back))
    );
    assert!(ILLUMINANTS.contains(&back.option));
    assert_eq!(ready(&handed, &grey), Ok(()));
    // On a monochrome raw, the picker's reason, nothing handed back.
    let mut monochrome = image;
    monochrome.camera.as_mut().unwrap().cfa = None;
    let monochrome_reason = "tool-white_balance-unavailable-monochrome";
    assert_eq!(ready(&monochrome, &grey), Err(Reason(monochrome_reason)));
    assert_eq!(why(&monochrome), Some("monochrome"));
    assert_eq!(definition.hand_back(why(&monochrome)), None);
    assert_eq!(apply(&monochrome, &grey), None);
    let known = apertrust_ui::i18n::message_ids();
    for reason in [AUTO_ADJUST_NO_NEUTRAL, no_matrix_reason, monochrome_reason] {
        assert!(known.iter().any(|id| id == reason), "{reason}");
    }
}
