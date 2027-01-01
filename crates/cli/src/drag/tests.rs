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

use apertrust_operations::ashift::Ashift;

use super::*;

/// `--change`'s value as the CLI reads it.
fn parsed(value: &str) -> Result<(String, f32, f32), String> {
    change(value).map(|change| (change.target.to_string(), change.from, change.to))
}

#[test]
fn change_takes_a_number_parameter() {
    assert_eq!(
        parsed("ashift.rotation=0.5:3"),
        Ok(("ashift.rotation".to_owned(), 0.5, 3.0))
    );
    assert_eq!(
        parsed("ashift.cl=0.04:0.04"),
        Ok(("ashift.cl".to_owned(), 0.04, 0.04))
    );
    assert_eq!(
        parsed("ashift.rotation=-3:3"),
        Ok(("ashift.rotation".to_owned(), -3.0, 3.0))
    );
}

#[test]
fn change_refuses_what_names_no_such_parameter() {
    for (value, refusal) in [
        ("nothing.rotation=0:1", "no operation nothing"),
        ("ashift.nothing=0:1", "ashift has no parameter nothing"),
        ("ashift.mode=0:1", "ashift.mode is no number"),
        ("ashift.rotation=0:200", "200"),
        ("ashift.rotation=a:1", "FROM:TO"),
        ("ashift.rotation=1", "FROM:TO"),
        ("ashift.rotation", "OPERATION.PARAM=FROM:TO"),
        ("rotation=0:1", "OPERATION.PARAM"),
    ] {
        let error = parsed(value).expect_err(value);
        assert!(error.contains(refusal), "{value}: {error}");
    }
}

#[test]
fn a_drag_is_its_steps_and_the_release() {
    let steps = steps(20);
    assert_eq!(steps.len(), 21);
    for (k, step) in steps[..20].iter().enumerate() {
        assert_eq!(
            *step,
            Step {
                fraction: (k + 1) as f32 / 20.0,
                done: false
            }
        );
    }
    assert_eq!(
        steps[20],
        Step {
            fraction: 1.0,
            done: true
        }
    );
    // With no steps, the release alone.
    assert_eq!(
        super::steps(0),
        [Step {
            fraction: 1.0,
            done: true
        }]
    );
}

/// Each step sets every change on its operation's instance, the operation joining once
/// where the photo leaves it out.
#[test]
fn each_step_sets_its_values_on_one_instance() {
    let changes = [
        change("ashift.rotation=0.5:3").unwrap(),
        change("ashift.cl=0.1:0.1").unwrap(),
    ];
    let without = Vec::new();
    let with = vec![Instance {
        operation: &Ashift,
        params: ParamValues::new(),
        number: 0,
        second_slot: false,
    }];
    for base in [&without, &with] {
        let sent: Vec<(f32, f32)> = (steps(4).iter())
            .map(|step| {
                let instances = instances(base, &changes, step.fraction);
                assert_eq!(instances.len(), 1);
                let params = &instances[0].params;
                (params.float("rotation"), params.float("cl"))
            })
            .collect();
        assert_eq!(
            sent,
            [
                (1.125, 0.1),
                (1.75, 0.1),
                (2.375, 0.1),
                (3.0, 0.1),
                (3.0, 0.1)
            ]
        );
    }
}

/// The drag's cost line names the scale `drag_scale` chooses, with the cost it predicts
/// there, or the fitted scale, or that a pass has no time yet.
#[test]
fn the_cost_line_names_the_scale_the_drag_would_take() {
    let cost = |full_ms, scaled_ms| Some(DragCost { full_ms, scaled_ms });
    for (cost, line) in [
        (
            cost(0.0, 113.0),
            "113.00 ms, 0.00 ms at full resolution and 113.00 ms at the viewport's scale: 1/4 of the fitted scale, predicted 7.06 ms",
        ),
        (
            cost(5.0, 30.0),
            "35.00 ms, 5.00 ms at full resolution and 30.00 ms at the viewport's scale: 1/(2√2) of the fitted scale, predicted 8.75 ms",
        ),
        (
            cost(0.0, 7.3),
            "7.30 ms, 0.00 ms at full resolution and 7.30 ms at the viewport's scale: the fitted scale",
        ),
        (None, "no cost yet, a pass it reruns has no time"),
    ] {
        assert_eq!(cost_and_scale(cost, true), line);
    }
}

/// With `engine.lower_slow_drags` off the cost line says the drag stays at the fitted
/// scale, and none is chosen for a cost it would lower.
#[test]
fn lowering_off_keeps_a_slow_drag_at_the_fitted_scale() {
    let cost = DragCost {
        full_ms: 0.0,
        scaled_ms: 113.0,
    };
    let line = cost_and_scale(Some(cost), false);
    assert_eq!(
        line,
        "113.00 ms, 0.00 ms at full resolution and 113.00 ms at the viewport's scale: the fitted scale, lowering is off"
    );
    assert_eq!(chosen(true, cost), Some(0.25));
    assert_eq!(chosen(false, cost), None);
}

/// The choice line names the gesture's choice, exact, frozen, frozen and lowered, or
/// lowered alone, with its frozen cost and what freezes, or why nothing does (decision
/// 176).
#[test]
fn the_choice_line_names_the_choice_and_its_frozen_cost() {
    let cost = |full_ms, scaled_ms| DragCost { full_ms, scaled_ms };
    let chosen = |lowering, frozen, freezing: &[usize]| DragChosen {
        lowering,
        exact: cost(5.0, 40.0),
        frozen,
        freezing: freezing.to_vec(),
    };
    let frozen = Some(cost(5.0, 24.0));
    for (chosen, names, freezes, line) in [
        (
            chosen(Lowering::Frozen(None), Some(cost(1.0, 9.0)), &[3]),
            &["colorequal"][..],
            true,
            "frozen at the fitted scale: 10.00 ms a step with colorequal frozen, 1.00 ms of it at full resolution",
        ),
        (
            chosen(Lowering::Frozen(Some(0.5)), frozen, &[3]),
            &["colorequal"],
            true,
            "frozen and lowered to 1/2 of the fitted scale: 29.00 ms a step with colorequal frozen, 5.00 ms of it at full resolution, predicted 11.00 ms",
        ),
        (
            chosen(Lowering::Fitted, Some(cost(1.0, 9.0)), &[3]),
            &["colorequal"],
            true,
            "exact at the fitted scale: within the budget, nothing frozen; 10.00 ms a step with colorequal frozen",
        ),
        (
            chosen(Lowering::Lowered(0.5), Some(cost(5.0, 26.0)), &[3]),
            &["colorequal"],
            true,
            "lowered to 1/2 of the fitted scale: freezing would lower it no less, nothing frozen; 31.00 ms a step with colorequal frozen",
        ),
        (
            chosen(Lowering::Lowered(0.5), None, &[]),
            &[],
            true,
            "lowered to 1/2 of the fitted scale: nothing freezes",
        ),
        (
            chosen(Lowering::Fitted, None, &[]),
            &[],
            false,
            "exact at the fitted scale: freezing is off",
        ),
    ] {
        assert_eq!(choice_line(Some(&chosen), names, freezes), line);
    }
    assert_eq!(
        choice_line(None, &[], true),
        "no choice yet, a pass it reruns has no time"
    );
}

/// The last step's frame against the release's: their ΔE2000 where both are at the fitted
/// scale, none between equal frames; not compared where the step was lowered.
#[test]
fn the_last_step_s_frame_is_compared_with_the_release_s_at_the_same_size() {
    let frame = |width, height, value| Frame {
        width,
        height,
        pixels: vec![[value, value, value, 1.0]; (width * height) as usize],
    };
    let release = frame(4, 2, 0.5);
    assert_eq!(
        compared(&frame(4, 2, 0.5), &release).unwrap(),
        "ΔE2000 mean 0.0000, p95 0.0000, worst 0.0000"
    );
    // Grey a fiftieth brighter, every pixel the same distance.
    assert_eq!(
        compared(&frame(4, 2, 0.52), &release).unwrap(),
        "ΔE2000 mean 1.9055, p95 1.9055, worst 1.9055"
    );
    assert_eq!(
        compared(&frame(2, 1, 0.5), &release).unwrap(),
        "not compared, 2×1 against 4×2: the step was lowered"
    );
}

/// A step on trial says so, and the step that ends it whether the step it was judged on
/// paid, with the choice the gesture keeps where it did not; a step whose choice took an
/// earlier drag's verdict says whether that trial paid, with the choice it keeps where it
/// did not, or nothing where its plan failed; a step of no trial says nothing.
#[test]
fn a_step_says_what_it_did_to_the_trial() {
    let trying = Lowering::Trying {
        scale: 0.25,
        frozen: true,
        fitted_ms: 100.0,
        steady: false,
    };
    let (kept, frozen) = (Lowering::Frozen(Some(0.25)), Lowering::Frozen(None));
    let undecided = Lowering::Undecided;
    #[rustfmt::skip]
    let cases = [
        (undecided, trying, None, ", on trial"),
        (trying, trying, None, ", on trial"),
        (trying, kept, None, ", its trial paid"),
        (trying, frozen, None, ", its trial did not pay: frozen at the fitted scale"),
        (kept, kept, None, ""),
        (undecided, Lowering::Fitted, None, ""),
        (undecided, kept, Some(true), ", its earlier trial paid"),
        (undecided, Lowering::Lowered(0.5), Some(true), ", its earlier trial paid"),
        (undecided, frozen, Some(false), ", its earlier trial did not pay: frozen at the fitted scale"),
        (undecided, Lowering::Fitted, Some(false), ", its earlier trial did not pay: exact at the fitted scale"),
        // The plan at the scale failed: exact at the fitted scale, no verdict taken.
        (undecided, Lowering::Fitted, Some(true), ""),
    ];
    for (before, after, recalled, said) in cases {
        assert_eq!(
            trial(before, after, recalled),
            said,
            "{before:?}, {after:?}"
        );
    }
}

/// A drag's trials are kept by the parameters it moves, all of them, as the session keeps
/// them by the tool dragged: the same changes share them, others do not.
#[test]
fn a_drag_s_trials_are_kept_by_what_it_moves() {
    let exposure = change("exposure.exposure=0:2").unwrap();
    let other = change("exposure.black=0:0.1").unwrap();
    let both = [exposure.clone(), other.clone()];
    let (exposure, other) = ([exposure], [other]);
    assert_eq!(dragged(&exposure), "exposure.exposure");
    let again = [change("exposure.exposure=0:2").unwrap()];
    assert_eq!(dragged(&exposure), dragged(&again));
    assert_ne!(dragged(&exposure), dragged(&other));
    assert_eq!(dragged(&both), "exposure.exposure, exposure.black");
}
