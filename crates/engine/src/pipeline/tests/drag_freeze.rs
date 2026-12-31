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

//! A slow drag's frozen passes through the planner (decision 176): the frozen key in a
//! plan of the frozen layout alone, holding while only the operation's input changes, the
//! refusal of a frozen pass that is not a whole-image pass, every other plan as it was,
//! the operations a step would freeze, and the gesture's choice, exact, frozen, or frozen
//! and lowered.

use apertrust_plugin::{Binding, Format, ImageContext, ImageDesc, Pass, Resource, Scratch};

use super::{Fake, TWO_MIB, instance, plan, raw_chain, statistic, tiled_chain};
use crate::pipeline::drag_freeze::freezing;
use crate::pipeline::{
    DRAG_BUDGET, DRAG_SCALES, DragCost, Instance, Lowering, Pipe, Plan, PlanError,
    PlannedOperation, detail_instances, drag_scale, frozen_after,
};

const VIEWPORT: Pipe = Pipe::Viewport {
    width: 6,
    height: 6,
};

/// The raw chain, its tone with a guided filter's shape ([`guided`]), frozen where
/// `frozen`, `main` with `uniforms`; exposure before it at `upstream`, and tone's scratch
/// of `bytes` each.
fn chain(frozen: bool, uniforms: u8, upstream: f32, bytes: u64) -> [Fake; 4] {
    let [prepare_raw, demosaic, mut exposure, mut tone] = raw_chain();
    exposure.image_default = Some(upstream);
    guided(&mut tone, frozen, uniforms, bytes);
    [prepare_raw, demosaic, exposure, tone]
}

/// Gives `tone` a guided filter's shape: coefficients from the input into scratch 0,
/// frozen where `frozen`, their apply into scratch 1, then `main` with `uniforms`, its
/// scratch of `bytes` each.
fn guided(tone: &mut Fake, frozen: bool, uniforms: u8, bytes: u64) {
    tone.scratch = vec![Scratch { bytes }; 2];
    tone.passes = vec![
        Pass {
            frozen_in_drag: frozen,
            ..statistic(true)
        },
        Pass {
            bindings: vec![
                Binding::new(2, Resource::Uniforms),
                Binding::new(10, Resource::Scratch(0)),
                Binding::new(11, Resource::Scratch(1)),
            ],
            ..statistic(false)
        },
        Pass {
            bindings: [Binding::new(11, Resource::Scratch(1))]
                .into_iter()
                .chain(Pass::per_pixel(Vec::new(), Vec::new()).bindings)
                .collect(),
            ..Pass::per_pixel(vec![uniforms], Vec::new())
        },
    ];
}

/// Plans `chain` for `pipe`, its image context's `drag_freeze` as given.
fn planned(chain: &[Fake; 4], pipe: Pipe, drag_freeze: bool) -> Result<Plan, PlanError> {
    let instances: Vec<Instance> = chain.iter().map(|op| instance(op)).collect();
    let image = ImageContext {
        drag_freeze,
        ..ImageContext::full(12, 8)
    };
    plan(
        &instances,
        &image,
        ImageDesc::new(12, 8, Format::Mosaic16),
        pipe,
    )
}

/// The planned tone.
fn tone(plan: &Plan) -> &PlannedOperation {
    plan.operations.iter().find(|op| op.id == "tone").unwrap()
}

/// Each operation's key, whole-image result and frozen key.
fn keys(plan: &Plan) -> Vec<(&'static str, u64, Option<u64>, Option<u64>)> {
    (plan.operations.iter())
        .map(|op| {
            let whole = op.whole_image.map(|whole| whole.key);
            (op.id, op.key, whole, op.frozen.map(|frozen| frozen.key))
        })
        .collect()
}

#[test]
fn a_frozen_layout_keys_its_frozen_passes_on_the_operations_own_bytes() {
    let frozen = |chain: &[Fake; 4]| tone(&planned(chain, VIEWPORT, true).unwrap()).frozen;
    let base = planned(&chain(true, 1, 0.0, 64), VIEWPORT, true).unwrap();
    // Only the operation that marks a frozen pass has the key.
    for op in &base.operations {
        assert_eq!(op.frozen.is_some(), op.id == "tone", "{}", op.id);
    }
    let key = tone(&base).frozen.unwrap();
    // A change before it moves its input's key and its whole-image result's, never the
    // frozen key: a drag of exposure freezes it.
    let upstream = planned(&chain(true, 1, 0.5, 64), VIEWPORT, true).unwrap();
    assert_ne!(tone(&upstream).whole_image, tone(&base).whole_image);
    assert_eq!(tone(&upstream).frozen, Some(key));
    // Its scratch sizes, in which the frozen layout differs from the ordinary one, do not
    // move it either.
    assert_eq!(frozen(&chain(true, 1, 0.0, 128)), Some(key));
    // Its own uniforms, a rerun pass's: a drag of its own tool never freezes it.
    assert_ne!(frozen(&chain(true, 2, 0.0, 64)), Some(key));
}

/// A step's frozen operations, which its cost leaves out: in a plan of the frozen layout
/// the tone's alone, and only for a drag of an operation before it; none in the ordinary
/// layout, whatever the drag.
#[test]
fn a_step_freezes_the_frozen_operations_after_the_one_dragged() {
    let chain = chain(true, 1, 0.0, 64);
    let frozen = planned(&chain, VIEWPORT, true).unwrap();
    let ordinary = planned(&chain, VIEWPORT, false).unwrap();
    let at = (frozen.operations.iter())
        .position(|op| op.id == "tone")
        .expect("the tone");
    for from in 0..frozen.operations.len() {
        let expected = if from < at { vec![at] } else { Vec::new() };
        assert_eq!(frozen_after(&frozen, from), expected, "frozen, from {from}");
        assert!(
            frozen_after(&ordinary, from).is_empty(),
            "ordinary, from {from}"
        );
    }
}

/// A White balance drag before it moves the white balance and `maximum` its image carries
/// at every step, as temperature and colorin set them; the operation reads the same
/// pixels' place and size, so it freezes.
#[test]
fn a_change_upstream_to_the_images_description_keeps_the_frozen_key() {
    let base = planned(&chain(true, 1, 0.0, 64), VIEWPORT, true).unwrap();
    let mut balanced = chain(true, 1, 0.0, 64);
    let desc = balanced[1].output.unwrap();
    balanced[1].output = Some(ImageDesc {
        maximum: [2.0, 1.0, 1.5],
        white_balance: [2.1, 1.0, 1.4],
        ..desc
    });
    let balanced = planned(&balanced, VIEWPORT, true).unwrap();
    // It reaches the tone's output, as the colour equalizer passes its input's on.
    let maximum = |plan: &Plan| tone(plan).output_desc.maximum;
    assert_ne!(maximum(&balanced), maximum(&base));
    assert_eq!(tone(&balanced).frozen, tone(&base).frozen);
}

/// Only the fitted viewport freezes: a tiled one freezes nothing, nor does the zoomed
/// view's detail, though both keep the tone's whole-image result by key.
#[test]
fn a_tiled_viewport_and_a_detail_plan_no_frozen_key() {
    let image = ImageContext {
        drag_freeze: true,
        ..ImageContext::full(1000, 700)
    };
    let sensor = ImageDesc::new(1000, 700, Format::Mosaic16);
    let [prepare_raw, demosaic, exposure, mut tone_op] = tiled_chain();
    guided(&mut tone_op, true, 1, 64);
    let chain = [prepare_raw, demosaic, exposure, tone_op];
    let instances: Vec<Instance> = chain.iter().map(|op| instance(op)).collect();
    let pipe = Pipe::Viewport {
        width: 300,
        height: 200,
    };
    let tiled = super::super::plan(&instances, &image, sensor, pipe, &TWO_MIB).unwrap();
    assert!(tiled.tiled.is_some());
    assert!(tone(&tiled).whole_image.is_some());
    assert_eq!(tone(&tiled).frozen, None);
    // The untiled viewport of the same chain freezes it.
    let fitted = plan(&instances, &image, sensor, pipe).unwrap();
    assert!(fitted.tiled.is_none());
    assert!(tone(&fitted).frozen.is_some());
    let source = fitted.operations[fitted.cached[0]].output_desc;
    let after = detail_instances(&instances, &fitted);
    let detail = Pipe::Detail {
        region: [100, 100, 256, 256],
        scale: 1.0,
    };
    let detail = plan(&after, &image, source, detail).unwrap();
    assert!(tone(&detail).whole_image.is_some());
    assert_eq!(tone(&detail).frozen, None);
}

#[test]
fn a_tiled_viewport_freezes_no_raw_stage_operation_before_its_tiles() {
    // Raw preparation runs whole, before the split the tiles start at, but the viewport is
    // still tiled: it plans no frozen key there either.
    let image = ImageContext {
        drag_freeze: true,
        ..ImageContext::full(1000, 700)
    };
    let sensor = ImageDesc::new(1000, 700, Format::Mosaic16);
    let [mut prepare_raw, demosaic, exposure, tone_op] = tiled_chain();
    prepare_raw.scratch = vec![Scratch { bytes: 64 }];
    prepare_raw.passes.insert(
        0,
        Pass {
            frozen_in_drag: true,
            ..statistic(true)
        },
    );
    let chain = [prepare_raw, demosaic, exposure, tone_op];
    let instances: Vec<Instance> = chain.iter().map(|op| instance(op)).collect();
    let pipe = Pipe::Viewport {
        width: 300,
        height: 200,
    };
    let tiled = super::super::plan(&instances, &image, sensor, pipe, &TWO_MIB).unwrap();
    let tiles = tiled.tiled.clone().expect("a tiled viewport");
    let raw = tiled
        .operations
        .iter()
        .position(|op| op.id == "rawprepare")
        .unwrap();
    assert!(
        !tiles.contains(&raw),
        "raw preparation runs before the tiles"
    );
    assert_eq!(tiled.operations[raw].frozen, None);
}

/// The operations a step from exposure would freeze, as `freezing` names them in `plan`'s
/// frozen layout beside its ordinary one, within `budget` bytes, zoomed where `zoomed`.
fn would_freeze(pipe: Pipe, from: &str, budget: u64, zoomed: bool) -> Vec<&'static str> {
    let ordinary = planned(&chain(true, 1, 0.0, 64), pipe, false).unwrap();
    let frozen = planned(&chain(true, 1, 0.0, 64), pipe, true).unwrap();
    let from = (ordinary.operations.iter()).position(|op| op.id == from);
    let at = |at: usize| frozen.operations[at].id;
    freezing(&ordinary, &frozen, from.unwrap(), budget, zoomed)
        .into_iter()
        .map(at)
        .collect()
}

/// A step freezes the operations after its first with a frozen key, within the budget the
/// frozen layout's buffers are counted in, and zoomed none whose whole-image result the
/// detail borrows: here tone's, at scale 1 in a viewport the photo fits undownscaled.
#[test]
fn a_step_freezes_what_follows_its_first_operation_within_the_budget() {
    let fits = Pipe::Viewport {
        width: 16,
        height: 16,
    };
    let fitted = planned(&chain(true, 1, 0.0, 64), fits, true).unwrap();
    assert!(fitted.lends(tone(&fitted)).is_some());
    let downscaled = planned(&chain(true, 1, 0.0, 64), VIEWPORT, true).unwrap();
    assert_eq!(downscaled.lends(tone(&downscaled)), None);
    let bytes = downscaled.bytes();
    for (pipe, from, budget, zoomed, freezes) in [
        (VIEWPORT, "exposure", bytes, false, &["tone"][..]),
        (VIEWPORT, "exposure", bytes, true, &["tone"]),
        (fits, "exposure", u64::MAX, false, &["tone"]),
        // The detail borrows tone's result zoomed.
        (fits, "exposure", u64::MAX, true, &[]),
        // A drag of tone's own tool, the first it binds.
        (VIEWPORT, "tone", bytes, false, &[]),
        // The frozen layout past the budget.
        (VIEWPORT, "exposure", bytes - 1, false, &[]),
    ] {
        let case = format!("{pipe:?} from {from} within {budget}, zoomed {zoomed}");
        assert_eq!(would_freeze(pipe, from, budget, zoomed), freezes, "{case}");
    }
}

#[test]
fn without_drag_freeze_a_plan_is_as_it_was() {
    let ordinary = keys(&planned(&chain(false, 1, 0.0, 64), VIEWPORT, false).unwrap());
    assert!(ordinary.iter().all(|&(.., frozen)| frozen.is_none()));
    // A pass marked frozen moves no key of an ordinary plan, nor its whole-image result's.
    let marked = planned(&chain(true, 1, 0.0, 64), VIEWPORT, false).unwrap();
    assert_eq!(keys(&marked), ordinary);
    // With nothing marked, the frozen layout's plan is the ordinary one.
    let asked = planned(&chain(false, 1, 0.0, 64), VIEWPORT, true).unwrap();
    assert_eq!(keys(&asked), ordinary);
    // An export keeps no result by key, frozen or whole-image.
    let export = planned(&chain(true, 1, 0.0, 64), Pipe::Export, true).unwrap();
    assert_eq!(tone(&export).frozen, None);
}

#[test]
fn the_planner_refuses_a_frozen_pass_that_is_not_a_whole_image_pass() {
    let mut late = chain(false, 1, 0.0, 64);
    late[3].passes[2].frozen_in_drag = true;
    // In every plan, as the passes are the same in both layouts.
    for (pipe, drag_freeze) in [(VIEWPORT, true), (VIEWPORT, false), (Pipe::Export, false)] {
        assert!(
            matches!(
                planned(&late, pipe, drag_freeze),
                Err(PlanError::Frozen {
                    operation: "tone",
                    pass: "main",
                })
            ),
            "{pipe:?}, {drag_freeze}"
        );
    }
}

/// The gesture's choice from a table of exact and frozen costs (decision 176): exact
/// within the budget, frozen at the fitted scale where its frozen cost is within it,
/// frozen and lowered by the frozen cost otherwise, but only where that scale is sharper
/// than decision 132's for the exact cost, which is chosen where it is not and where
/// nothing freezes; with slow drags not lowered, frozen or exact at the fitted scale.
#[test]
fn the_choice_is_exact_frozen_or_frozen_and_lowered() {
    let scaled = |scaled_ms| DragCost {
        full_ms: 0.0,
        scaled_ms,
    };
    let [root_half, half, root_eighth, quarter] = DRAG_SCALES;
    let (fitted, frozen) = (Lowering::Fitted, Lowering::Frozen(None));
    type Choice = (f64, Option<f64>, bool, Lowering, &'static str);
    let cases: &[Choice] = &[
        (
            7.3,
            Some(5.0),
            true,
            fitted,
            "an Exposure drag alone, within the budget",
        ),
        (DRAG_BUDGET, Some(1.0), true, fitted, "exact at the budget"),
        (45.0, Some(12.0), true, frozen, "frozen within the budget"),
        (
            45.0,
            Some(DRAG_BUDGET),
            true,
            frozen,
            "frozen at the budget",
        ),
        (
            45.0,
            Some(20.0),
            true,
            Lowering::Frozen(Some(root_half)),
            "frozen, lowered less than exact",
        ),
        (
            45.0,
            Some(29.0),
            true,
            Lowering::Lowered(half),
            "frozen, lowered no less: lowered alone",
        ),
        (
            200.0,
            Some(90.0),
            true,
            Lowering::Frozen(Some(root_eighth)),
            "frozen, at 1/(2√2) against 1/4",
        ),
        (
            200.0,
            Some(150.0),
            true,
            Lowering::Lowered(quarter),
            "frozen, at 1/4 as exact: lowered alone",
        ),
        (
            45.0,
            None,
            true,
            Lowering::Lowered(half),
            "nothing freezes: decision 132's",
        ),
        (
            7.3,
            None,
            true,
            fitted,
            "nothing freezes, within the budget",
        ),
        (45.0, Some(29.0), false, frozen, "frozen, never lowered"),
        (45.0, None, false, fitted, "nothing freezes, never lowered"),
    ];
    for &(exact, frozen_ms, lowers, expected, case) in cases {
        let scale = |cost| drag_scale(cost).filter(|_| lowers);
        let choice = Lowering::choose(scaled(exact), frozen_ms.map(scaled), DRAG_BUDGET, scale);
        assert_eq!(choice, expected, "{case}");
    }
    // Where a frozen step's cost is in passes at full resolution, no scale halves it.
    let full = DragCost {
        full_ms: 20.0,
        scaled_ms: 5.0,
    };
    let choice = Lowering::choose(scaled(45.0), Some(full), DRAG_BUDGET, drag_scale);
    assert_eq!(choice, frozen, "frozen, its cost at full resolution");
}

/// Lowered or frozen, a step is approximate; undecided or exact at the fitted scale,
/// not.
#[test]
fn only_a_lowered_or_frozen_gesture_is_approximate() {
    let cases = [
        (Lowering::Undecided, false, false),
        (Lowering::Fitted, false, false),
        (Lowering::Lowered(0.5), true, false),
        (Lowering::Frozen(None), true, true),
        (Lowering::Frozen(Some(0.5)), true, true),
    ];
    for (lowering, approximate, frozen) in cases {
        assert_eq!(lowering.approximate(), approximate, "{lowering:?}");
        assert_eq!(lowering.frozen(), frozen, "{lowering:?}");
    }
}
