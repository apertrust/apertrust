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

//! What a photo's drags' trials found, through the planner (decision 132, A trial first):
//! kept while the fitted plan has the operations and the bounds they were made in, and
//! taken by the tool's next drag with no trial.

use apertrust_plugin::{Format, ImageContext, ImageDesc};

use super::{instance, plan, raw_chain};
use crate::pipeline::{
    DragChosen, DragCost, DragJudge, DragMemory, Instance, Lowering, Pipe, Plan, pays,
};

/// The fitted plan of the raw chain, its last operation left out where `fewer`, in a
/// viewport of `width` by 6.
fn fitted(fewer: bool, width: u32) -> Plan {
    fitted_of([12, 8], fewer, width)
}

/// [`fitted`] of a photo of `size`.
fn fitted_of(size: [u32; 2], fewer: bool, width: u32) -> Plan {
    let chain = raw_chain();
    let kept = if fewer { &chain[..3] } else { &chain[..] };
    let instances: Vec<Instance> = kept.iter().map(|op| instance(op)).collect();
    let sensor = ImageDesc::new(size[0], size[1], Format::Mosaic16);
    let pipe = Pipe::Viewport { width, height: 6 };
    plan(
        &instances,
        &ImageContext::full(size[0], size[1]),
        sensor,
        pipe,
    )
    .unwrap()
}

/// A trial is recalled for the tool's next drags while the operations, the bounds and the
/// stage are those it was made in, the fitted plan made again; forgotten, every tool's,
/// once any changes, and not recalled when they change back.
#[test]
fn a_trial_is_kept_until_the_operations_the_bounds_or_the_stage_change() {
    let low = Lowering::Lowered(0.25);
    let tried = |memory: &mut DragMemory, tool| memory.of(tool).recall(low);
    let ids = |plan: &Plan| plan.operations.iter().map(|op| op.id).collect::<Vec<_>>();
    assert_eq!(
        ids(&fitted(false, 5)),
        ids(&fitted(false, 6)),
        "the bounds alone"
    );
    let cases = [
        (fitted(true, 6), "an operation fewer"),
        (fitted(false, 5), "other bounds"),
        (fitted_of([8, 12], false, 6), "another stage"),
    ];
    for (changed, case) in cases {
        let mut memory = DragMemory::default();
        memory.within(&fitted(false, 6));
        memory.of("exposure").remember(low, false);
        memory.of("tone").remember(low, true);
        memory.within(&fitted(false, 6));
        assert_eq!(tried(&mut memory, "exposure"), Some(false), "{case}: kept");
        assert_eq!(tried(&mut memory, "tone"), Some(true), "{case}: kept");
        memory.within(&changed);
        assert_eq!(tried(&mut memory, "exposure"), None, "{case}: forgotten");
        assert_eq!(tried(&mut memory, "tone"), None, "{case}: forgotten");
        memory.within(&fitted(false, 6));
        assert_eq!(tried(&mut memory, "exposure"), None, "{case}: back again");
    }
}

/// A choice tried again replaces what was found of it, and each choice is its own.
#[test]
fn a_trial_tried_again_replaces_the_one_before() {
    let (low, half) = (Lowering::Lowered(0.25), Lowering::Lowered(0.5));
    let mut memory = DragMemory::default();
    memory.within(&fitted(false, 6));
    let mut trials = memory.of("exposure");
    trials.remember(low, false);
    trials.remember(half, true);
    trials.remember(low, true);
    assert_eq!(trials.recall(low), Some(true));
    assert_eq!(trials.recall(half), Some(true));
    assert_eq!(trials.recall(Lowering::Frozen(Some(0.25))), None);
}

/// The states of a drag of `tool` in four steps from undecided, whose times choose
/// `choice` against an exact step of 200 ms and a frozen one of 100 ms, each step on trial
/// costing `step_ms`, judged by [`pays`] with what `memory` holds of the tool's trials.
fn dragged(memory: &mut DragMemory, tool: &str, choice: Lowering, step_ms: f64) -> Vec<Lowering> {
    let ms = |scaled_ms| DragCost {
        full_ms: 0.0,
        scaled_ms,
    };
    let mut state = Lowering::Undecided;
    let mut states = Vec::new();
    for _ in 0..4 {
        let choose = |_: &Plan| {
            Some(DragChosen {
                lowering: choice,
                exact: ms(200.0),
                frozen: Some(ms(100.0)),
                freezing: Vec::new(),
            })
        };
        let judge = DragJudge::new(|_| Some(ms(step_ms)), pays, memory.of(tool));
        state
            .plan(
                || Ok(fitted(false, 6)),
                |plan| plan,
                |_, _| Ok(fitted(false, 6)),
                choose,
                judge,
            )
            .unwrap();
        states.push(state);
    }
    states
}

/// The tool's next drag to a lower choice its trial judged takes the verdict at its first
/// step, kept or one level sharper, with no trial, though its steps would now judge it the
/// other way; a drag of another tool, or to another choice, is tried afresh.
#[test]
fn the_next_drag_takes_a_trial_s_verdict_with_no_trial() {
    let (low, frozen_low) = (Lowering::Lowered(0.25), Lowering::Frozen(Some(0.25)));
    let cases = [
        (low, 1000.0, Lowering::Fitted),
        (low, 1.0, low),
        (frozen_low, 1000.0, Lowering::Frozen(None)),
        (frozen_low, 1.0, frozen_low),
    ];
    let trying = |state: &Lowering| matches!(state, Lowering::Trying { .. });
    for (choice, step_ms, verdict) in cases {
        let mut memory = DragMemory::default();
        memory.within(&fitted(false, 6));
        let states = dragged(&mut memory, "exposure", choice, step_ms);
        assert!(trying(&states[0]), "{choice:?}: the trial, {states:?}");
        assert_eq!(states[3], verdict, "{choice:?}: the trial");
        let states = dragged(&mut memory, "exposure", choice, 1001.0 - step_ms);
        assert_eq!(states, [verdict; 4], "{choice:?}: the next drag");
        for (tool, other) in [("tone", choice), ("exposure", Lowering::Lowered(0.5))] {
            let states = dragged(&mut memory, tool, other, step_ms);
            assert!(trying(&states[0]), "{choice:?}: {tool}, {other:?}");
        }
    }
}
