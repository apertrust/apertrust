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

//! The Sigmoid method's rendered invariants (`docs/tools/sigmoid.md`, Invariants), one
//! test per row, each named after its row: S9 to S11, with Method at Sigmoid; S0 to S8
//! are the binding's, beside it in `sigmoid/tests.rs`. The synthetic sweep and the small
//! raw run on CI's software GPUs.
//!
//! Synthetic images enter after demosaic, already in the working space: their rows plan
//! the operations from exposure on and leave colorin out. Every row reads the frame,
//! colorout's output before it is rounded to 8 bits.

#[expect(
    dead_code,
    reason = "Sigmoid's rows read neither the ramps nor a luminance"
)]
mod common;

use apertrust_engine::edit::Edit;
use apertrust_engine::pipeline::{Instance, Pipe};
use apertrust_operations::OPERATIONS;
use apertrust_operations::agx::Agx;
use apertrust_operations::sigmoid::Sigmoid;
use apertrust_plugin::{Operation, ParamValues};
use apertrust_tools::processing::dynamic_range::sigmoid::{
    BASE_PRIMARIES, BRIGHT_COLOURS, CONTRAST, CONTRAST_BALANCE, KEEP_HUES, OUTPUT_BLACK,
    OUTPUT_WHITE, RESTORE,
};
use apertrust_tools::processing::dynamic_range::{DynamicRange, METHOD};
use apertrust_tools::{Base, ControlValue};

use common::{BEFORE_THE_WORKING_SPACE, Bench, exact, id, small_raw, sweep};

/// The Method row's Sigmoid option.
const SIGMOID: ControlValue = ControlValue::Choice(0);

/// What every row reads: the frame, colorout's output, from exposure on for a synthetic
/// image.
#[derive(Debug, Clone, Copy)]
struct Frame;

impl common::Measure for Frame {
    fn keep(self, instances: &mut Vec<Instance<'static>>, synthetic: bool) {
        instances.retain(|i| !(synthetic && BEFORE_THE_WORKING_SPACE.contains(&id(i))));
    }
}

/// A control's value: the choices by index, the rest as they are shown.
fn value_of(control: &str, value: f32) -> ControlValue {
    if [BRIGHT_COLOURS, BASE_PRIMARIES].contains(&control) {
        ControlValue::Choice(value as u32)
    } else {
        ControlValue::Number(value)
    }
}

/// An edit with Method at Sigmoid, then these controls set, in this order, as the
/// session sets them.
fn sigmoid_with(set: &[(&str, f32)]) -> Edit {
    let photo = common::photo();
    let mut edit = Edit::default();
    edit.set_control(
        &DynamicRange,
        METHOD,
        SIGMOID,
        &photo,
        &Base::new(OPERATIONS, &photo),
    )
    .unwrap();
    for &(control, value) in set {
        let value = value_of(control, value);
        edit.set_control(
            &DynamicRange,
            control,
            value,
            &photo,
            &Base::new(OPERATIONS, &photo),
        )
        .unwrap();
    }
    edit
}

// S9: Sigmoid chosen, at its defaults.

/// S9 on one pipeline: Method at Sigmoid plans `sigmoid` with nothing set, so at
/// darktable's defaults, and no `agx`; its frame is the one of the untouched edit's
/// instances with `agx` swapped for `sigmoid` at its defaults, set directly.
fn s9_holds(bench: &mut Bench) {
    let chosen = sigmoid_with(&[]);
    let instances = bench.instances(&chosen, Frame);
    let ids: Vec<&str> = instances.iter().map(id).collect();
    assert!(ids.contains(&Sigmoid.manifest().id), "{ids:?}");
    assert!(!ids.contains(&Agx.manifest().id), "{ids:?}");
    let sigmoid = instances.iter().find(|i| id(i) == Sigmoid.manifest().id);
    assert_eq!(sigmoid.unwrap().params, ParamValues::default());

    let mut direct = bench.instances(&Edit::default(), Frame);
    let agx = direct.iter().position(|i| id(i) == Agx.manifest().id);
    direct[agx.expect("an untouched edit runs AgX")] = Instance {
        operation: &Sigmoid,
        params: ParamValues::default(),
        number: 0,
        second_slot: false,
    };
    let direct = bench.keep(direct, Frame);
    assert!(
        exact(&bench.edit(&chosen, Frame), &bench.render(&direct)),
        "S9 on {:?}",
        bench.pipe
    );
}

#[test]
fn s9_sigmoid_chosen_at_its_defaults_runs_sigmoid_alone() {
    let (picture, image) = sweep(-0.67);
    s9_holds(&mut Bench::picture(&picture, image, Pipe::Export));
    let (mosaic, image) = small_raw(-0.67);
    s9_holds(&mut Bench::mosaic(&mosaic, image, Pipe::Export));
}

// S10: each control moved, then reset, Sigmoid chosen.

/// S1's moves, Restore with a fade for it to bring back: at no fade it has nothing to
/// restore. Each changes the frame.
const MOVES: [&[(&str, f32)]; 9] = [
    &[(CONTRAST, 2.2)],
    &[(CONTRAST_BALANCE, 0.4)],
    &[(BRIGHT_COLOURS, 1.0)],
    &[(KEEP_HUES, 0.0)],
    &[("sigmoid_green_hue_shift", -1.0)],
    &[("sigmoid_red_fade", 10.0), (RESTORE, 40.0)],
    &[(BASE_PRIMARIES, 4.0)],
    &[(OUTPUT_WHITE, 92.0)],
    &[(OUTPUT_BLACK, 2.5)],
];

/// Each move, then reset by `ResetControl` (a double-click or Delete), renders as S9's
/// frame, on the bench's one pipeline.
fn s10_holds(bench: &mut Bench) {
    let chosen = sigmoid_with(&[]);
    let defaults = bench.edit(&chosen, Frame);
    for set in MOVES {
        let mut edit = sigmoid_with(set);
        let moved = bench.edit(&edit, Frame);
        assert!(
            !common::same_pixels(&defaults, &moved),
            "{set:?} changes the frame"
        );
        for (control, _) in set {
            edit.reset_control(&DynamicRange, control).unwrap();
        }
        assert_eq!(edit, chosen);
        assert!(
            exact(&defaults, &bench.edit(&edit, Frame)),
            "{set:?}, reset control by control"
        );
    }
}

#[test]
fn s10_a_control_moved_and_reset_renders_as_sigmoid_at_its_defaults() {
    let (picture, image) = sweep(-0.67);
    s10_holds(&mut Bench::picture(&picture, image, Pipe::Export));
    let (mosaic, image) = small_raw(-0.67);
    let viewport = Pipe::Viewport {
        width: 40,
        height: 30,
    };
    s10_holds(&mut Bench::mosaic(&mosaic, image, viewport));
}

// S11: the order controls were set in, Sigmoid chosen.

/// S2's controls, in pairs.
const PAIRS: [[(&str, f32); 2]; 2] = [
    [(CONTRAST, 2.2), ("sigmoid_blue_fade", 20.0)],
    [(BASE_PRIMARIES, 4.0), (OUTPUT_BLACK, 2.5)],
];

#[test]
fn s11_controls_render_the_same_whichever_came_first() {
    let (picture, image) = sweep(-0.67);
    for [first, second] in PAIRS {
        let bench = || Bench::picture(&picture, image.clone(), Pipe::Export);
        let mut one = bench();
        one.edit(&sigmoid_with(&[first]), Frame);
        let one = one.edit(&sigmoid_with(&[first, second]), Frame);
        let mut other = bench();
        other.edit(&sigmoid_with(&[second]), Frame);
        let other = other.edit(&sigmoid_with(&[second, first]), Frame);
        assert!(exact(&one, &other), "S11 with {first:?} and {second:?}");
    }
}
