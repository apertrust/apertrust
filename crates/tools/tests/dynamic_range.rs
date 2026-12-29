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

//! AgX's invariants (`docs/tools/agx.md`, Invariants), one test per row, each named
//! after its row: A0 to A9, the rows a first-pass table has (decision 22) but the first
//! step, since every photo runs AgX, with the pivot's coordinates, what is not ported,
//! the pivot's range following the input range (decision 30), Fit margin, which binds
//! nothing, and the pickers; and A13, the auto adjust's declaration and readiness (A11
//! and A12 are the session's, in `crates/engine/src/session/tests/auto_adjust.rs`). The
//! synthetic ramp and sweep and the small raw run on CI's software GPUs, A3, A4's
//! parameters, A6 and A7 on the CPU. The raw.pixls.us corpus runs locally, with
//! `APERTRUST_RAW_CORPUS` naming it:
//!
//! ```sh
//! cargo test --release -p apertrust-tools --test agx -- --ignored --nocapture
//! ```
//!
//! Synthetic images enter after demosaic, already in the working space: their rows plan
//! the operations from exposure on and leave colorin out. Every row reads the frame,
//! colorout's output before it is rounded to 8 bits.

#[expect(
    dead_code,
    reason = "AgX's rows read neither the extended ramp nor a luminance"
)]
mod common;
mod corpus;
mod on_by_default;

use apertrust_engine::edit::{self, Edit, EditError};
use apertrust_engine::pipeline::{self, Instance, Limits, Pipe};
use apertrust_operations::OPERATIONS;
use apertrust_operations::agx::Agx as AgxOperation;
use apertrust_plugin::{ImageContext, ImageDesc, Kind, Operation, ParamValues, Value};
use apertrust_tools::pick::{PickKeys, Reading, Stats};
use apertrust_tools::processing::dynamic_range::{
    BASE_PRIMARIES, BASE_PRIMARIES_PARAM, BLACK, BLACK_PARAM, DynamicRange, FLAGS, PARAMETERS,
    PIVOT, PIVOT_PARAM, Parameter, SCALING, WHITE, WHITE_PARAM, pivot_ev,
};
use apertrust_tools::{
    Base, ControlError, ControlKind, ControlValue, Mark, ProcessingTool, Row, TOOLS,
};

use common::{BEFORE_THE_WORKING_SPACE, Bench, Picture, exact, id, jump, small_raw, sweep};
use corpus::{CORPUS_VIEWPORT, NINETY_D, corpus_bench, each_corpus_raw, export_bench};

/// The tool, and the operation it drives.
const DYNAMIC_RANGE: &str = "dynamic_range";
const AGX: &str = "agx";

/// The ramp (`docs/tools/README.md`, Test images): neutral greys one per 1/16 EV from
/// 2⁻¹⁶ to 2⁴, then RGB 0.18, mid-grey, the pivot's input. One row, over a colour raw's
/// context with an exposure bias of −0.67 EV.
fn ramp() -> (Picture, ImageContext) {
    common::ramp(&[0.18], -0.67)
}

/// What every row reads: the frame, colorout's output, from exposure on for a synthetic
/// image.
#[derive(Debug, Clone, Copy)]
struct Frame;

impl common::Measure for Frame {
    fn keep(self, instances: &mut Vec<Instance<'static>>, synthetic: bool) {
        instances.retain(|i| !(synthetic && BEFORE_THE_WORKING_SPACE.contains(&id(i))));
    }
}

/// A control's value: the base primaries by index, the toggles as 0 or 1, the numbers as
/// they are shown.
fn value_of(control: &str, value: f32) -> ControlValue {
    if control == BASE_PRIMARIES {
        ControlValue::Choice(value as u32)
    } else if FLAGS.iter().any(|(flag, _)| *flag == control) {
        ControlValue::Bool(value != 0.0)
    } else {
        ControlValue::Number(value)
    }
}

/// An edit with these controls set, in this order, each as the session sets it: a
/// number a moved range leaves outside clamped in the same change (decision 30).
fn edit_of(set: &[(&str, f32)]) -> Edit {
    let mut edit = Edit::default();
    for &(control, value) in set {
        change(&mut edit, control, value_of(control, value)).unwrap();
    }
    edit
}

/// `control` set to `value` as the session sets it, its range's moves clamped after.
fn change(edit: &mut Edit, control: &str, value: ControlValue) -> Result<(), EditError> {
    let before = edit.clone();
    let photo = common::photo();
    edit.set_control(
        &DynamicRange,
        control,
        value,
        &photo,
        &Base::new(OPERATIONS, &photo),
    )?;
    edit.clamp(&before, TOOLS, &photo, &Base::new(OPERATIONS, &photo))
}

impl Bench {
    fn set(&mut self, set: &[(&str, f32)]) -> common::Rendered {
        self.edit(&edit_of(set), Frame)
    }
}

/// The pipes the rows check on the small raw: the export's and the viewport's.
const PIPES: [Pipe; 2] = [
    Pipe::Export,
    Pipe::Viewport {
        width: 40,
        height: 30,
    },
];

// A0: every control at its default.

/// Edits that leave every control at its default: each written at its default, and each
/// kept there.
fn untouched() -> Vec<Edit> {
    let mut written = Edit::default();
    let mut kept = Edit::default();
    for control in DynamicRange.definition().controls {
        written
            .set_control(
                &DynamicRange,
                control.id,
                control.default(),
                &common::photo(),
                &Base::new(OPERATIONS, &common::photo()),
            )
            .unwrap();
        kept.keep(&DynamicRange, control.id, true).unwrap();
    }
    vec![written, kept]
}

/// A0 on one pipeline, as the session renders: no edit, then each untouched edit, every
/// frame as the first, its binding empty.
fn a0_holds(bench: &mut Bench) {
    let none = bench.edit(&Edit::default(), Frame);
    let base = Base::new(OPERATIONS, &bench.image);
    for edit in untouched() {
        let values = edit.tool(DYNAMIC_RANGE).unwrap();
        let defaults = DynamicRange.defaults(&bench.image, &Base::new(OPERATIONS, &bench.image));
        assert!(
            DynamicRange
                .bind(&values.off_defaults(&defaults), &bench.image, &base)
                .is_empty()
        );
        assert!(
            exact(&none, &bench.edit(&edit, Frame)),
            "A0 on {:?}",
            bench.pipe
        );
    }
}

#[test]
fn a0_every_control_at_its_default_renders_as_no_edit() {
    for pipe in PIPES {
        let (mosaic, image) = small_raw(-0.67);
        a0_holds(&mut Bench::mosaic(&mosaic, image, pipe));
    }
    for (picture, image) in [ramp(), sweep(-0.67)] {
        a0_holds(&mut Bench::picture(&picture, image, Pipe::Export));
    }
}

/// A0 on every corpus raw: the tool at its defaults, written or kept, plans the very
/// instances and cache keys no edit does, so the same frame.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn a0_on_the_corpus() {
    let mut raws = 0;
    each_corpus_raw(|name, image, input| {
        let bench = export_bench(image.clone(), input.clone());
        let keys = |instances: &[Instance]| -> Vec<(&str, u64)> {
            pipeline::plan(instances, &image, input.desc(), Pipe::Export, &Limits::NONE)
                .unwrap()
                .operations
                .iter()
                .map(|op| (op.id, op.key))
                .collect()
        };
        let none = keys(&bench.instances(&Edit::default(), Frame));
        for edit in untouched() {
            assert_eq!(keys(&bench.instances(&edit, Frame)), none, "A0 on {name}");
        }
        raws += 1;
    });
    println!("A0 holds on {raws} raws");
}

// A1: each control moved, then reset.

/// Moves on both tabs and in every group: the range, the pivot, the curve, the look, the
/// base primaries, the toggles and the primaries before and after tone mapping. Each
/// changes the frame.
const MOVES: [&[(&str, f32)]; 7] = [
    &[(WHITE, 8.0)],
    &[(PIVOT, 1.0)],
    &[("agx_contrast", 2.0), ("agx_shadow_roll_off", 2.5)],
    &[("agx_saturation", 140.0), ("agx_shadow_lift", 0.05)],
    &[(BASE_PRIMARIES, 5.0)],
    &[("agx_colour_adjustments", 1.0)],
    &[
        (BLACK, -8.0),
        ("agx_keep_s_shape", 1.0),
        ("agx_red_hue_shift", 10.0),
        ("agx_reverse_all", 1.0),
        ("agx_hue_back_all", 50.0),
    ],
];

/// Each move, then reset by `ResetControl` (a double-click or Delete) and by
/// `ResetTool` (the header's reset), on the bench's one pipeline.
fn a1_holds(bench: &mut Bench) {
    let none = bench.edit(&Edit::default(), Frame);
    for set in MOVES {
        let mut edit = edit_of(set);
        let moved = bench.edit(&edit, Frame);
        assert!(
            !common::same_pixels(&none, &moved),
            "{set:?} changes the frame"
        );
        for (control, _) in set {
            edit.reset_control(&DynamicRange, control).unwrap();
        }
        assert_eq!(edit, Edit::default());
        assert!(
            exact(&none, &bench.edit(&edit, Frame)),
            "{set:?}, reset control by control"
        );
        let mut edit = edit_of(set);
        bench.edit(&edit, Frame);
        edit.reset_tool(&DynamicRange);
        assert!(
            exact(&none, &bench.edit(&edit, Frame)),
            "{set:?}, the tool reset"
        );
    }
}

#[test]
fn a1_a_control_moved_and_reset_renders_as_no_edit() {
    let (picture, image) = sweep(-0.67);
    a1_holds(&mut Bench::picture(&picture, image, Pipe::Export));
    let (mosaic, image) = small_raw(-0.67);
    a1_holds(&mut Bench::mosaic(&mosaic, image, PIPES[1]));
}

// A2: the order controls were set in.

/// The pivot with the range it is relative to, the look with the curve, the base
/// primaries with a primary.
const PAIRS: [[(&str, f32); 2]; 3] = [
    [(WHITE, 8.0), (PIVOT, 1.0)],
    [("agx_gain", 1.2), (BLACK, -7.0)],
    [(BASE_PRIMARIES, 4.0), ("agx_green_fade", 40.0)],
];

/// One pipeline sets `first`, then both; another sets `second`, then both: the two
/// frames are the same, byte for byte.
fn a2_holds(new: impl Fn() -> Bench, [first, second]: [(&str, f32); 2]) {
    let mut one = new();
    one.set(&[first]);
    let one = one.set(&[first, second]);
    let mut other = new();
    other.set(&[second]);
    let other = other.set(&[second, first]);
    assert!(exact(&one, &other), "A2 with {first:?} and {second:?}");
}

#[test]
fn a2_controls_render_the_same_whichever_came_first() {
    let (picture, image) = sweep(-0.67);
    for pair in PAIRS {
        a2_holds(
            || Bench::picture(&picture, image.clone(), Pipe::Export),
            pair,
        );
    }
}

/// A0's sibling rows on the 90D: A1 and A2 through the viewport's frame and the
/// export's.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn a1_and_a2_on_the_corpus() {
    for pipe in [CORPUS_VIEWPORT, Pipe::Export] {
        a1_holds(&mut corpus_bench(NINETY_D, pipe));
        for pair in PAIRS {
            a2_holds(|| corpus_bench(NINETY_D, pipe), pair);
        }
    }
}

// A3: on a layer.

#[test]
fn a3_it_works_on_the_background_only() {
    let definition = DynamicRange.definition();
    assert!(
        !definition.layers,
        "the tone mapper's parameters are global"
    );
}

// A4: darktable's golden cases.

/// darktable `dt_iop_agx_params_t` version 7's fields, in its order: dynamic range
/// scaling, field 7, has no parameter, since only darktable's pickers read it.
const FIELDS: [&str; 36] = [
    "look_lift",
    "look_slope",
    "look_brightness",
    "look_saturation",
    "look_original_hue_mix_ratio",
    BLACK_PARAM,
    WHITE_PARAM,
    "dynamic_range_scaling",
    PIVOT_PARAM,
    "curve_pivot_y_linear_output",
    "curve_contrast_around_pivot",
    "curve_linear_ratio_below_pivot",
    "curve_linear_ratio_above_pivot",
    "curve_toe_power",
    "curve_shoulder_power",
    "curve_gamma",
    "auto_gamma",
    "curve_target_display_black_ratio",
    "curve_target_display_white_ratio",
    BASE_PRIMARIES_PARAM,
    "disable_primaries_adjustments",
    "red_inset",
    "red_rotation",
    "green_inset",
    "green_rotation",
    "blue_inset",
    "blue_rotation",
    "master_outset_ratio",
    "master_unrotation_ratio",
    "red_outset",
    "red_unrotation",
    "green_outset",
    "green_unrotation",
    "blue_outset",
    "blue_unrotation",
    "completely_reverse_primaries",
];

/// darktable's version 7 fields, by name: the case's own, or, for an older version, the
/// scene-referred defaults its `legacy_params` gives, which are the operation's.
fn darktable_params(case: &golden::cases::Case) -> Vec<(&'static str, Value)> {
    let params = golden::xmp::module_params(case.xmp, AGX).unwrap();
    if params.version < 7 {
        let defaults = AgxOperation.schema().defaults();
        return FIELDS
            .iter()
            .filter_map(|&name| Some((name, defaults.get(name)?)))
            .collect();
    }
    assert_eq!(params.version, 7, "{}", case.name);
    let words = params.bytes.as_chunks::<4>().0.to_vec();
    FIELDS
        .iter()
        .zip(words)
        .filter(|(name, _)| **name != "dynamic_range_scaling")
        .map(|(&name, word)| {
            let value = if name == BASE_PRIMARIES_PARAM {
                Value::Choice(u32::from_le_bytes(word))
            } else if FLAGS.iter().any(|(_, param)| *param == name) {
                Value::Bool(i32::from_le_bytes(word) != 0)
            } else {
                Value::Float(f32::from_le_bytes(word))
            };
            (name, value)
        })
        .collect()
}

/// The tool's controls set to darktable's parameters as darktable's sliders show them,
/// unrounded: each number times its factor, the pivot in EV over the case's range.
fn edit_for(darktable: &[(&'static str, Value)]) -> Edit {
    let field = |name: &str| {
        darktable
            .iter()
            .find(|(n, _)| *n == name)
            .unwrap()
            .1
            .clone()
    };
    let float = |name: &str| match field(name) {
        Value::Float(value) => value,
        other => panic!("{name} is {other:?}"),
    };
    let mut edit = Edit::default();
    for p in &PARAMETERS {
        let shown = ControlValue::Number(p.shown(float(p.param)));
        edit.set_control(
            &DynamicRange,
            p.control,
            shown,
            &common::photo(),
            &Base::new(OPERATIONS, &common::photo()),
        )
        .unwrap();
    }
    let pivot = pivot_ev(float(PIVOT_PARAM), float(BLACK_PARAM), float(WHITE_PARAM));
    edit.set_control(
        &DynamicRange,
        PIVOT,
        ControlValue::Number(pivot),
        &common::photo(),
        &Base::new(OPERATIONS, &common::photo()),
    )
    .unwrap();
    let Value::Choice(base) = field(BASE_PRIMARIES_PARAM) else {
        panic!("the base primaries are a choice");
    };
    edit.set_control(
        &DynamicRange,
        BASE_PRIMARIES,
        ControlValue::Choice(base),
        &common::photo(),
        &Base::new(OPERATIONS, &common::photo()),
    )
    .unwrap();
    for (control, param) in FLAGS {
        let Value::Bool(on) = field(param) else {
            panic!("{param} is a toggle");
        };
        edit.set_control(
            &DynamicRange,
            control,
            ControlValue::Bool(on),
            &common::photo(),
            &Base::new(OPERATIONS, &common::photo()),
        )
        .unwrap();
    }
    edit
}

/// The parameters of the golden cases the binding reaches from no value of its control:
/// none of the f32 values within 64 steps of darktable's value as its slider shows it
/// gives the parameter back through the binding's `value / factor`. A control stores the
/// value as shown (`docs/tools/README.md`, Sliders against darktable), and division by
/// 100 or by `RAD_2_DEG` steps over some f32s: 66.13 % gives 0.66129994 or 0.66130006,
/// never darktable's 0.6613. darktable reaches it because its slider rounds a value set
/// through it to its digits ([`stored_by_darktable`]), so the gap is the binding's. Each
/// binds one f32 step from darktable's.
const UNREACHABLE: [(&str, &str); 3] = [
    ("agx", "red_inset"),
    ("agx", "red_outset"),
    ("agx", "blue_unrotation"),
];

/// Whether some f32 value of the control within 64 steps of darktable's value as shown
/// binds to `param` exactly. The window brackets `param`, its ends binding below and above
/// it, so a value it lacks lies between two the binding gives from neighbouring values.
fn reachable(p: &Parameter, param: f32) -> bool {
    let shown = p.shown(param).to_bits();
    let window = shown - 64..=shown + 64;
    let [a, b] = [*window.start(), *window.end()].map(|bits| p.param(f32::from_bits(bits)));
    assert!(
        a.min(b) < param && param < a.max(b),
        "{}: the window binds {a} to {b}, not round {param}",
        p.param
    );
    window
        .into_iter()
        .any(|bits| p.param(f32::from_bits(bits)).to_bits() == param.to_bits())
}

/// The parameter darktable's slider stores for a value it shows, in f32 as darktable
/// computes it (`src/bauhaus/bauhaus.c`): `dt_bauhaus_slider_set_val` takes the parameter
/// `value / factor`, `dt_bauhaus_slider_set` places it in the visible range from `min` to
/// `max`, `_slider_set_normalized` rounds it to the slider's digits, `roundf(base · x) /
/// base` with `base` 10^digits × its factor, and places it again, and
/// `dt_bauhaus_slider_get` reads it back from that place. A drag takes the same rounding.
fn stored_by_darktable(p: &Parameter, (min, max): (f32, f32), digits: u8, shown: f32) -> f32 {
    let at = (p.param(shown).clamp(min, max) - min) / (max - min);
    let base = 10f32.powf(f32::from(digits)) * p.factor;
    let rounded = (base * (min + (max - min) * at.clamp(0.0, 1.0))).round() / base;
    let placed = (rounded - min) / (max - min);
    min + placed * (max - min)
}

/// The decimals the control's slider row shows, darktable's digits.
fn decimals(control: &str) -> u8 {
    DynamicRange
        .definition()
        .rows()
        .find_map(|row| match row {
            Row::Slider(slider) if slider.control == control => Some(slider.decimals),
            _ => None,
        })
        .unwrap()
}

/// A frame of the sweep through `agx` with these parameters, every other operation at
/// its defaults.
fn sweep_with(bench: &mut Bench, params: ParamValues) -> common::Rendered {
    let mut instances = bench.instances(&Edit::default(), Frame);
    instances.iter_mut().find(|i| id(i) == AGX).unwrap().params = params;
    bench.render(&instances)
}

/// A4: for each of AgX's golden cases, darktable's tests 0175 (`agx`), 0174 (params
/// version 4, which darktable replaces with its scene-referred defaults, `agx-default`),
/// 0186 (`agx-highlights`) and 0174's sidecar edited (`agx-edges`), the tool's controls
/// set to the case's values as darktable's sliders show them, unrounded, bind to the
/// case's parameters bit for bit, but the three [`UNREACHABLE`] ones, which the binding
/// reaches from no value of their control, where darktable's rounding to its digits
/// reaches them, and which bind one f32 step from darktable's; and through the
/// operation's `prepare` to the kernel inputs the golden harness checks against
/// darktable's render, bit for bit for the three cases with none of them. On the sweep the
/// tool's frame is the frame of darktable's parameters set directly: byte for byte for
/// those three, within the jump printed for `agx`. So the tool renders the cases' values
/// as the cases measure the port: ΔE2000 means of 0.0000 (`docs/ports/agx.md`).
#[test]
fn a4_the_golden_cases_values_bind_to_darktable_s_parameters_bit_for_bit() {
    let schema = AgxOperation.schema();
    let image = ImageContext::full(1, 1);
    let (picture, sweep_image) = sweep(-0.67);
    let mut bench = Bench::picture(&picture, sweep_image, Pipe::Export);
    let mut missed = Vec::new();
    for name in ["agx", "agx-default", "agx-highlights", "agx-edges"] {
        let case = golden::cases::find(name).unwrap();
        let darktable = darktable_params(case);
        assert_eq!(darktable.len(), schema.params.len(), "{name}");
        let edit = edit_for(&darktable);

        let instances = edit::instances(&edit, OPERATIONS, TOOLS, &image)
            .all()
            .unwrap();
        let instance = instances.iter().find(|i| id(i) == AGX).unwrap();
        let params = schema.resolve(&instance.params).unwrap();
        let mut set = 0;
        for (param, theirs) in darktable.iter().cloned() {
            let ours = params.get(param).unwrap();
            set += usize::from(instance.params.get(param).is_some());
            match (ours, theirs) {
                (Value::Float(a), Value::Float(b)) if a.to_bits() != b.to_bits() => {
                    let p = PARAMETERS.iter().find(|p| p.param == param).unwrap();
                    assert!(
                        a.to_bits().abs_diff(b.to_bits()) == 1 && !reachable(p, b),
                        "{name}: {param} is {a}, darktable's {b}"
                    );
                    // darktable's own slider reaches it from the value it shows. None of
                    // the three has a soft range, so the visible range is the schema's.
                    let Kind::Float { min, max, .. } = schema.param(param).unwrap().kind else {
                        panic!("{param} is a float");
                    };
                    let stored =
                        stored_by_darktable(p, (min, max), decimals(p.control), p.shown(b));
                    assert_eq!(stored.to_bits(), b.to_bits(), "{name}: {param}");
                    missed.push((name, param));
                }
                (a, b) => assert_eq!(a, b, "{name}: {param}"),
            }
        }

        let prepared = AgxOperation
            .prepare(&params, &image, &ImageDesc::rgba(1, 1))
            .unwrap();
        let theirs = golden::ports::kernel_inputs(case).unwrap().unwrap();
        assert_eq!(
            prepared.passes[0].tables, theirs.tables,
            "{name}: its tables"
        );
        let ours = sweep_with(&mut bench, instance.params.clone());
        let mut direct = ParamValues::new();
        for (param, value) in &darktable {
            direct.set(param, value.clone());
        }
        let direct = sweep_with(&mut bench, direct);
        if missed.iter().any(|(case, _)| *case == name) {
            let words = |b: &[u8]| b.as_chunks::<4>().0.to_vec();
            let worst = words(&prepared.passes[0].params)
                .into_iter()
                .zip(words(&theirs.params))
                .map(|(a, b)| {
                    let (a, b) = (f32::from_le_bytes(a), f32::from_le_bytes(b));
                    if a == b { 0.0 } else { (a - b).abs() / b.abs() }
                })
                .fold(0.0_f32, f32::max);
            let step = jump(&direct.pixels, &ours.pixels, |_| true);
            println!(
                "A4 {name}: {set} of {} parameters off their defaults, all but the three the binding's value / factor misses darktable's to the bit; the kernel's uniforms at most {worst:.1e} from the case's; on the sweep ΔE2000 mean {:.1e}, max {:.1e}",
                darktable.len(),
                step.mean,
                step.max
            );
            assert!(worst < 1e-6, "{name}: the kernel's uniforms, {worst:e}");
            assert!(step.max < 1e-3, "{name}: on the sweep, {step}");
        } else {
            assert_eq!(
                prepared.passes[0].params, theirs.params,
                "{name}: the kernel's uniforms"
            );
            assert!(exact(&ours, &direct), "{name}: on the sweep");
            println!(
                "A4 {name}: {set} of {} parameters off their defaults, every one darktable's to the bit, and the kernel's uniforms and the sweep's frame too",
                darktable.len()
            );
        }
    }
    assert_eq!(missed, UNREACHABLE);
}

// A5: the pivot in EV.

/// A5: the pivot is stored in EV and the range moves under it: the binding writes
/// `curve_pivot_x` as darktable's `_update_pivot_x` writes it when the range moves, so
/// the pivot keeps its exposure, inside the range, the last one clamped to white as the
/// range moves under it (A7), and the frame is the one darktable's parameters set
/// directly give, byte for byte.
#[test]
fn a5_the_pivot_keeps_its_exposure_as_the_range_moves() {
    let (picture, image) = ramp();
    let mut bench = Bench::picture(&picture, image.clone(), Pipe::Export);
    for (pivot, black, white) in [
        (0.0, -10.0, 8.0),
        (1.0, -6.0, 6.5),
        (-2.0, -12.0, 3.0),
        (5.0, -10.0, 4.0),
    ] {
        let set = [(PIVOT, pivot), (BLACK, black), (WHITE, white)];
        let edit = edit_of(&set);
        let ours = bench.edit(&edit, Frame);
        // darktable's parameters for the same range, its pivot kept at its exposure.
        let expected = (pivot.clamp(black, white) - black) / (white - black);
        let mut direct = bench.instances(&Edit::default(), Frame);
        let agx = direct.iter_mut().find(|i| id(i) == AGX).unwrap();
        agx.params = ParamValues::new();
        agx.params.set(PIVOT_PARAM, Value::Float(expected));
        agx.params.set(BLACK_PARAM, Value::Float(black));
        agx.params.set(WHITE_PARAM, Value::Float(white));
        let theirs = bench.render(&direct);
        assert!(exact(&ours, &theirs), "A5 at {set:?}");
    }
}

// A7: the pivot's range follows the input range.

/// A7: the pivot's range is the input range, as darktable's slider's (decision 30): a
/// black of −4 EV with the pivot at −5 EV stores the pivot at −4 EV, kept, in the same
/// change, and binds it there; a pivot of −5 EV is then refused; black back at −10 EV
/// leaves the pivot at −4 EV, as darktable's `_update_pivot_x` leaves it.
#[test]
fn a7_the_pivot_s_range_follows_the_input_range_and_a_move_clamps_it() {
    let number = ControlValue::Number;
    let mut edit = Edit::default();
    change(&mut edit, PIVOT, number(-5.0)).unwrap();
    edit.keep(&DynamicRange, PIVOT, false).unwrap();
    let pivot = |edit: &Edit| {
        let values = edit.tool(DYNAMIC_RANGE).unwrap();
        (values.number(PIVOT), values.mark(PIVOT))
    };
    assert_eq!(pivot(&edit), (Some(-5.0), None));
    change(&mut edit, BLACK, number(-4.0)).unwrap();
    assert_eq!(pivot(&edit), (Some(-4.0), Some(Mark::Kept)));
    let photo = common::photo();
    let instances = edit::instances(&edit, OPERATIONS, TOOLS, &photo)
        .all()
        .unwrap();
    let agx = instances.iter().find(|i| id(i) == AGX).unwrap();
    assert_eq!(agx.params.get(PIVOT_PARAM), Some(Value::Float(0.0)));
    let refused = change(&mut edit, PIVOT, number(-5.0)).unwrap_err();
    assert_eq!(
        refused,
        EditError::Control {
            tool: DYNAMIC_RANGE,
            source: ControlError::OutOfRange {
                control: PIVOT,
                value: -5.0,
                min: -4.0,
                max: 6.5
            }
        }
    );
    assert_eq!(pivot(&edit), (Some(-4.0), Some(Mark::Kept)));
    change(&mut edit, BLACK, number(-10.0)).unwrap();
    assert_eq!(pivot(&edit), (Some(-4.0), Some(Mark::Kept)));
}

// A6: what is not ported.

/// A6: the base primaries' export profile is refused as not ported, the edit as it was;
/// its option is listed.
#[test]
fn a6_what_is_not_ported_is_refused() {
    let mut edit = Edit::default();
    let refused = |result: Result<_, EditError>| match result {
        Err(EditError::Control {
            tool: DYNAMIC_RANGE,
            source,
        }) => source,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        refused(edit.set_control(
            &DynamicRange,
            BASE_PRIMARIES,
            ControlValue::Choice(0),
            &common::photo(),
            &Base::new(OPERATIONS, &common::photo()),
        )),
        ControlError::Unported {
            control: BASE_PRIMARIES,
            option: "export_profile"
        }
    );
    assert_eq!(edit, Edit::default());
}

// A8: Fit margin.

/// A8: Fit margin, which only the pickers read, moved to 20 % and reset changes
/// no parameter, no cache key and no frame, and is stored in the edit, read back as
/// written: its move writes nothing into the range, where darktable's rescales it.
#[test]
fn a8_fit_margin_is_stored_and_changes_nothing_else() {
    use apertrust_engine::sidecar;
    let (picture, image) = ramp();
    let mut bench = Bench::picture(&picture, image, Pipe::Export);
    let none = bench.edit(&Edit::default(), Frame);
    let mut edit = edit_of(&[(SCALING, 20.0)]);
    let values = edit.tool(DYNAMIC_RANGE).unwrap();
    assert_eq!(values.number(SCALING), Some(20.0));
    for id in [BLACK, WHITE, PIVOT] {
        assert_eq!(values.number(id), None, "{id}");
    }
    // No parameter of `agx` set, and, through `exact`, the plan's keys and the frame.
    let instances = bench.instances(&edit, Frame);
    let agx = instances.iter().find(|i| id(i) == AGX).unwrap();
    assert_eq!(agx.params.iter().count(), 0);
    assert!(exact(&none, &bench.edit(&edit, Frame)), "A8 at 20 %");
    let xml = sidecar::to_xml(&edit, OPERATIONS, TOOLS, "test");
    let read = sidecar::from_xml(&xml, OPERATIONS, TOOLS, &[]).unwrap();
    assert_eq!(read.edit, edit, "{xml}");
    edit.reset_control(&DynamicRange, SCALING).unwrap();
    assert_eq!(edit, Edit::default());
    assert!(exact(&none, &bench.edit(&edit, Frame)), "A8 reset");
}

// A9: the pickers on the ramp.

/// What AgX's pickers read: the image entering AgX, from exposure on for a synthetic image.
#[derive(Debug, Clone, Copy)]
struct Scene;

impl common::Measure for Scene {
    fn keep(self, instances: &mut Vec<Instance<'static>>, synthetic: bool) {
        Frame.keep(instances, synthetic);
        if let Some(end) = instances.iter().position(|i| id(i) == AGX) {
            instances.truncate(end);
        }
    }
}

/// darktable's statistics of `pixels`, an area of the image entering AgX, as its picker
/// reads them undenoised: the mean, in f64, and each channel's minimum and maximum.
fn reading(pixels: &[[f32; 4]]) -> Reading {
    let mut sum = [0.0_f64; 4];
    let (mut min, mut max) = ([f32::MAX; 4], [f32::MIN; 4]);
    for pixel in pixels {
        for c in 0..4 {
            sum[c] += f64::from(pixel[c]);
            min[c] = min[c].min(pixel[c]);
            max[c] = max[c].max(pixel[c]);
        }
    }
    Reading {
        input: Stats {
            mean: sum.map(|s| (s / pixels.len() as f64) as f32),
            min,
            max,
        },
        output: None,
        input_maximum: [1.0; 3],
        input_profile: None,
    }
}

/// `picker`'s pick of `area` at the tool's defaults, written into an edit as the session
/// writes it.
fn picked(picker: &str, area: &[[f32; 4]], image: &ImageContext) -> Edit {
    let values = DynamicRange.defaults(image, &Base::new(OPERATIONS, image));
    let keys = PickKeys::default();
    let reading = reading(area);
    let picked =
        (DynamicRange.pick(picker, &reading, &values, image, &[], None, None, keys)).unwrap();
    let mut edit = Edit::default();
    let declared = DynamicRange.definition().picker(picker).unwrap();
    edit.pick(
        &DynamicRange,
        declared,
        &picked.writes,
        image,
        &Base::new(OPERATIONS, image),
    )
    .unwrap();
    edit
}

/// `log2(v / 0.18) · 1.1`, in f64: an exposure at the default Fit margin,
/// +10 %.
fn scaled(v: f32) -> f64 {
    (f64::from(v) / 0.18).log2() * 1.1
}

/// A9 on the ramp (proposed tolerances, 1e-4 EV and 1e-4 output): a white pick over its
/// brightest EV writes `log2(max / 0.18) · 1.1` of its largest channel there, as the image
/// enters AgX; a black pick over its darkest EV the same of its smallest minimum; and a
/// Subject brightness pick over a flat grey keeps that grey's output in the frame where
/// it was before the pick, for the ramp's mid-grey and its 2⁻⁴.
#[test]
fn a9_the_pickers_write_darktable_s_values_on_the_ramp() {
    let (picture, image) = ramp();
    let mut bench = Bench::picture(&picture, image.clone(), Pipe::Export);
    let scene = bench.edit(&Edit::default(), Scene).pixels;
    let steps = common::RAMP_STEPS;
    let (brightest, darkest) = (&scene[steps - 16..steps], &scene[..16]);
    let largest = (brightest.iter())
        .flat_map(|p| p[..3].iter().copied())
        .fold(f32::MIN, f32::max);
    let smallest = (darkest.iter())
        .flat_map(|p| p[..3].iter().copied())
        .fold(f32::MAX, f32::min);
    let stored = |edit: &Edit, control: &str| {
        f64::from(edit.tool(DYNAMIC_RANGE).unwrap().number(control).unwrap())
    };
    let white = stored(&picked(WHITE, brightest, &image), WHITE);
    let black = stored(&picked(BLACK, darkest, &image), BLACK);
    let (want_white, want_black) = (scaled(largest), scaled(smallest));
    println!(
        "A9: white {white} for {want_white}, black {black} for {want_black}, from {largest} \
         and {smallest}"
    );
    assert!(
        (white - want_white).abs() <= 1e-4,
        "{white} for {want_white}"
    );
    assert!(
        (black - want_black).abs() <= 1e-4,
        "{black} for {want_black}"
    );
    // Neither is held at darktable's bounds, so the rule is what is measured.
    assert!(want_white < 20.0 && want_black > -20.0 && want_black < -0.1);

    let before = bench.edit(&Edit::default(), Frame).pixels;
    let mut off = 0.0_f32;
    // The appended mid-grey, and the ramp's 2⁻⁴.
    for at in [steps, 16 * 12] {
        let edit = picked("agx_subject_brightness", &scene[at..=at], &image);
        let values = edit.tool(DYNAMIC_RANGE).unwrap();
        assert!(
            values.number(PIVOT).is_some_and(|ev| ev != 0.0),
            "{values:?}"
        );
        let after = bench.edit(&edit, Frame).pixels;
        for c in 0..3 {
            let moved = (after[at][c] - before[at][c]).abs();
            off = off.max(moved);
            assert!(
                moved <= 1e-4,
                "pixel {at}: {:?} after {:?}",
                after[at],
                before[at]
            );
        }
    }
    println!("A9: Subject brightness's grey within {off:.1e} of its output before");
}

/// A13: Dynamic Range's auto adjust (decision 143) is `AutoAdjust::Pick` of Fit to photo's
/// picker, which writes White point, Black point and the subject kept within them, and
/// excludes no tool's. It is ready with AgX the method, at the defaults and with every
/// control moved, and not ready with any other method, the reason the message of its
/// words, where Fit to photo's picker still is.
#[test]
fn a13_auto_adjust_is_fit_to_photo_s_picker_and_ready_only_for_agx() {
    use apertrust_tools::processing::dynamic_range::{AUTO_ADJUST_METHOD, METHOD};
    use apertrust_tools::{AutoAdjust, Reason};
    let definition = DynamicRange.definition();
    let Some(AutoAdjust::Pick(picker)) = definition.auto_adjust else {
        panic!("A13: Dynamic range's auto adjust picks");
    };
    assert_eq!(picker.id, "agx_fit_to_photo");
    assert_eq!(picker.writes, [WHITE, BLACK, PIVOT]);
    assert!(definition.auto_adjust_excludes.is_empty());
    let (_, image) = ramp();
    let mut values = DynamicRange.defaults(&image, &Base::new(OPERATIONS, &image));
    assert_eq!(
        DynamicRange.auto_adjust_ready(&values, &image, &[], &[]),
        Ok(())
    );
    assert!(DynamicRange.picker_ready(picker.id, &[]));
    // Fit margin and White point moved off their defaults leave it ready.
    values.set(SCALING, ControlValue::Number(40.0));
    values.set(WHITE, ControlValue::Number(8.0));
    assert_eq!(
        DynamicRange.auto_adjust_ready(&values, &image, &[], &[]),
        Ok(())
    );
    // Sigmoid, the Method row's first option, chosen.
    let methods = definition.control(METHOD).unwrap();
    let ControlKind::Choice { options, .. } = &methods.kind else {
        panic!("A13: Method is a choice")
    };
    assert_eq!(options[0], "sigmoid");
    values.set(METHOD, ControlValue::Choice(0));
    assert_eq!(
        DynamicRange.auto_adjust_ready(&values, &image, &[], &[]),
        Err(Reason(AUTO_ADJUST_METHOD))
    );
    assert_eq!(AUTO_ADJUST_METHOD, "tool-dynamic_range-auto_adjust-method");
}

// Off (decision 115): the tool on by default turned off.

/// The off rows every tool on by default has ([`on_by_default::OffRows`]).
const OFF_ROWS: on_by_default::OffRows = on_by_default::OffRows {
    tool: &apertrust_tools::processing::dynamic_range::DynamicRange,
    letter: "A",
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
