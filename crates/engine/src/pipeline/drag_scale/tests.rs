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

use std::cell::Cell;

use apertrust_plugin::{Format, ImageContext, ImageDesc};

use super::super::{BAND, DragMemory, Limits, plan};
use super::*;

/// Each cost gives its scale: the fitted scale within the budget, at its edge too,
/// and where even 1/4 would not halve the step; else the largest scale within the
/// target, at its edge too, or 1/4.
#[test]
fn a_drag_s_cost_gives_its_scale() {
    let [root_half, half, root_eighth, quarter] = DRAG_SCALES.map(Some);
    let cases: &[(f64, f64, Option<f64>, &str)] = &[
        (0.0, 7.3, None, "an Exposure drag, within the budget"),
        (0.0, DRAG_BUDGET, None, "at the budget"),
        (DRAG_BUDGET, 0.0, None, "at the budget, at full resolution"),
        (0.0, 20.0, root_half, "1/√2 within the target"),
        (0.0, 40.0, half, "1/2 within the target"),
        (0.0, 48.0, half, "1/2 at the target"),
        (0.0, 48.1, root_eighth, "1/2 just past the target"),
        (5.0, 30.0, root_eighth, "1/(2√2) within the target"),
        (0.0, 113.0, quarter, "the colour equalizer"),
        (0.0, 200.0, quarter, "past the target even at 1/4"),
        (14.0, 16.0, quarter, "1/4 just halves the step"),
        (14.5, 16.0, None, "1/4 would not halve the step"),
        (230.0, 10.0, None, "White balance, at full resolution"),
    ];
    for &(full_ms, scaled_ms, expected, case) in cases {
        let cost = DragCost { full_ms, scaled_ms };
        assert_eq!(drag_scale(cost), expected, "{case}: {cost:?}");
    }
}

/// The scales run from the largest down, each half the pixels of the one before.
#[test]
fn each_scale_halves_the_pixels_of_the_one_before() {
    for pair in DRAG_SCALES.windows(2) {
        let ratio = (pair[1] * pair[1]) / (pair[0] * pair[0]);
        assert!((ratio - 0.5).abs() < 1e-12, "{pair:?}");
    }
}

/// Every scale lies outside decision 16's band, so a lowered geometry drag's first
/// step starts its hold afresh at the lowered scale.
#[test]
fn every_scale_lies_outside_the_hold_s_band() {
    const { assert!(DRAG_SCALES[0] < BAND[0]) };
}

/// The viewport the gestures' tests plan.
const BOUNDS: (u32, u32) = (100, 60);

/// An empty viewport plan of `bounds`.
fn viewport((width, height): (u32, u32)) -> Plan {
    let input = ImageDesc::new(width, height, Format::Rgba);
    let image = ImageContext::full(width, height);
    let pipe = Pipe::Viewport { width, height };
    plan(&[], &image, input, pipe, &Limits::NONE).unwrap()
}

/// A case: the state before, the gesture's choice where a step's passes have times,
/// the cost of the step planned by them, whether `at` plans, then the bounds planned,
/// whether in the frozen layout, whether the fitted plan was made, the state after, and
/// its name.
type Case = (
    Lowering,
    Option<Lowering>,
    Option<DragCost>,
    bool,
    (u32, u32),
    bool,
    bool,
    Lowering,
    &'static str,
);

/// Each state plans its step: undecided with no times and decided exact at the fitted
/// scale, a choice at the lowered one on trial, frozen or not, a trial kept where its
/// step pays and left for the fitted scale where it does not, a decided scale at the
/// lowered one, frozen in the frozen layout at its scale, and a plan that fails exact
/// at the fitted scale from then on. A step that keeps a lower scale or the frozen
/// layout never makes the fitted plan; every other does.
#[test]
fn a_lowering_plans_each_step_as_it_chose() {
    let (undecided, fitted, low) = (
        Lowering::Undecided,
        Lowering::Fitted,
        Lowering::Lowered(0.25),
    );
    let trying = Lowering::Trying {
        scale: 0.25,
        frozen: false,
        fitted_ms: 100.0,
        steady: true,
    };
    let (frozen, frozen_low) = (Lowering::Frozen(None), Lowering::Frozen(Some(0.25)));
    let frozen_trying = Lowering::Trying {
        scale: 0.25,
        frozen: true,
        fitted_ms: 100.0,
        steady: false,
    };
    let frozen_steady = Lowering::Trying {
        scale: 0.25,
        frozen: true,
        fitted_ms: 100.0,
        steady: true,
    };
    let quarter = lowered(BOUNDS, 0.25);
    let ms = |scaled_ms| {
        Some(DragCost {
            full_ms: 0.0,
            scaled_ms,
        })
    };
    #[rustfmt::skip]
    let cases: &[Case] = &[
        (undecided, None, None, true, BOUNDS, false, true, undecided, "no times yet"),
        (undecided, Some(low), None, true, quarter, false, true, trying, "the choice, on trial"),
        (undecided, Some(fitted), None, true, BOUNDS, false, true, fitted, "chosen exact"),
        (undecided, Some(frozen), None, true, BOUNDS, true, true, frozen, "chosen frozen"),
        (undecided, Some(frozen_low), None, true, quarter, true, true, frozen_trying, "frozen, lowered, on trial"),
        (fitted, Some(low), None, true, BOUNDS, false, true, fitted, "decided fitted"),
        (trying, None, None, true, quarter, false, false, trying, "a trial with no times yet"),
        (frozen_trying, None, None, true, quarter, true, false, frozen_steady, "a frozen trial's first step"),
        (trying, None, ms(75.0), true, quarter, false, false, low, "a trial that pays, at its edge"),
        (trying, None, ms(75.1), true, BOUNDS, false, true, fitted, "a trial that does not pay"),
        (trying, None, ms(100.0), true, BOUNDS, false, true, fitted, "a pass no scale shortens"),
        (low, None, ms(100.0), true, quarter, false, false, low, "decided lowered, held"),
        (frozen, None, None, true, BOUNDS, true, false, frozen, "decided frozen, held"),
        (frozen_low, None, None, true, quarter, true, false, frozen_low, "frozen, lowered, held"),
        (undecided, Some(low), None, false, BOUNDS, false, true, fitted, "the choice fails"),
        (undecided, Some(frozen), None, false, BOUNDS, false, true, fitted, "the freeze fails"),
        (low, None, None, false, BOUNDS, false, true, fitted, "a held scale fails"),
        (trying, None, None, false, BOUNDS, false, true, fitted, "a trial's scale fails"),
        (frozen_low, None, None, false, BOUNDS, false, true, fitted, "a held freeze fails"),
    ];
    for &(from, choice, cost, plans, bounds, in_frozen_layout, made, to, case) in cases {
        let mut lowering = from;
        let frozen_layout = Cell::new(false);
        let at = |scale: Option<f64>, frozen: bool| match plans {
            true => {
                frozen_layout.set(frozen);
                Ok(viewport(
                    scale.map_or(BOUNDS, |scale| lowered(BOUNDS, scale)),
                ))
            }
            false => Err(PlanError::TileInput(Format::Rgba)),
        };
        let choose = |_: &Plan| {
            choice.map(|lowering| DragChosen {
                lowering,
                exact: ms(100.0).unwrap(),
                frozen: ms(100.0).filter(|_| lowering.frozen()),
                freezing: Vec::new(),
            })
        };
        let mut memory = DragMemory::default();
        let judge = DragJudge::new(|_| cost, pays, memory.of("sample"));
        let fitted_made = Cell::new(false);
        let fitted = || {
            fitted_made.set(true);
            Ok(viewport(BOUNDS))
        };
        let plan = lowering
            .plan(fitted, |plan| plan, at, choose, judge)
            .unwrap();
        assert_eq!(viewport_bounds(plan.pipe), Some(bounds), "{case}");
        assert_eq!(frozen_layout.get(), in_frozen_layout, "{case}");
        assert_eq!(fitted_made.get(), made, "{case}");
        assert_eq!(lowering, to, "{case}");
    }
}

/// The gesture's choice from an exact step of 200 ms and a frozen one of 100 ms.
fn chosen(lowering: Lowering) -> DragChosen {
    let ms = |scaled_ms| DragCost {
        full_ms: 0.0,
        scaled_ms,
    };
    DragChosen {
        lowering,
        exact: ms(200.0),
        frozen: Some(ms(100.0)),
        freezing: Vec::new(),
    }
}

/// A gesture of `steps` steps from undecided whose first chooses `lowering`, the kth
/// step's cost by the times the step before left `cost(k)`, and its trial judged by
/// [`pays`]: the state after each step, the bounds the last planned, whether in the
/// frozen layout, and how many times the choice was asked for.
fn gesture(
    lowering: Lowering,
    steps: usize,
    cost: impl Fn(usize) -> f64,
) -> (Vec<Lowering>, (u32, u32), bool, usize) {
    let mut memory = DragMemory::default();
    let mut state = Lowering::Undecided;
    let (mut states, mut last, asked) = (Vec::new(), (BOUNDS, false), Cell::new(0));
    for k in 1..=steps {
        let frozen_layout = Cell::new(false);
        let at = |scale: Option<f64>, frozen: bool| {
            frozen_layout.set(frozen);
            let bounds = scale.map_or(BOUNDS, |scale| lowered(BOUNDS, scale));
            Ok(viewport(bounds))
        };
        let choose = |_: &Plan| {
            asked.set(asked.get() + 1);
            Some(chosen(lowering))
        };
        let step = |_: &Plan| {
            Some(DragCost {
                full_ms: 0.0,
                scaled_ms: cost(k),
            })
        };
        let judge = DragJudge::new(step, pays, memory.of("sample"));
        let fitted = || Ok(viewport(BOUNDS));
        let plan = state.plan(fitted, |plan| plan, at, choose, judge).unwrap();
        states.push(state);
        last = (viewport_bounds(plan.pipe).unwrap(), frozen_layout.get());
    }
    (states, last.0, last.1, asked.get())
}

/// Each of the four choices against a step that pays, one at the edge and one that does
/// not: a lower one, exact or frozen, is on trial until a steady step at it has times,
/// the first lowered step or the second frozen one, then kept where that step is a
/// quarter faster than the step one level sharper, the exact 200 ms or the frozen
/// 100 ms, else one level sharper; the fitted scale, exact or frozen, has no trial.
#[test]
fn a_lower_choice_is_kept_only_where_its_steady_step_pays() {
    let quarter = Some(0.25);
    let (low, frozen_low) = (Lowering::Lowered(0.25), Lowering::Frozen(quarter));
    let (fitted, frozen) = (Lowering::Fitted, Lowering::Frozen(None));
    #[rustfmt::skip]
    let cases: &[(Lowering, f64, Lowering, &str)] = &[
        (fitted, 100.0, fitted, "exact, fitted, fast"),
        (fitted, 150.1, fitted, "exact, fitted, slow"),
        (low, 100.0, low, "lowered, pays"),
        (low, 150.0, low, "lowered, at the edge"),
        (low, 150.1, fitted, "lowered, does not pay"),
        (frozen, 50.0, frozen, "frozen, fitted, fast"),
        (frozen, 75.1, frozen, "frozen, fitted, slow"),
        (frozen_low, 50.0, frozen_low, "frozen and lowered, pays"),
        (frozen_low, 75.0, frozen_low, "frozen and lowered, at the edge"),
        // It would pay against the exact step.
        (frozen_low, 75.1, frozen, "frozen and lowered, does not pay"),
    ];
    for &(choice, step_ms, expected, case) in cases {
        let (states, bounds, in_frozen_layout, _) = gesture(choice, 4, |_| step_ms);
        // On trial up to the step its judge reads the times of.
        let tried = match choice {
            Lowering::Lowered(_) => 1,
            Lowering::Frozen(Some(_)) => 2,
            Lowering::Undecided
            | Lowering::Fitted
            | Lowering::Frozen(None)
            | Lowering::Trying { .. } => 0,
        };
        for (k, state) in states.iter().enumerate() {
            match k < tried {
                true => {
                    assert!(matches!(state, Lowering::Trying { .. }), "{case}: {k}");
                    assert_eq!(state.choice(), choice, "{case}: {k}");
                }
                false => assert_eq!(*state, expected, "{case}: {k}"),
            }
        }
        let at = expected
            .scale()
            .map_or(BOUNDS, |scale| lowered(BOUNDS, scale));
        assert_eq!(bounds, at, "{case}");
        assert_eq!(in_frozen_layout, expected.frozen(), "{case}");
    }
}

/// A frozen trial is judged by the times of the second frozen step, the first steady
/// one, never by the first's, which ran every pass to fill the frozen results.
#[test]
fn a_frozen_trial_is_judged_on_its_second_frozen_step() {
    let frozen_low = Lowering::Frozen(Some(0.25));
    // The step after the first frozen one reads the first's times.
    let second =
        |first_ms: f64, second_ms: f64| move |k: usize| if k == 2 { first_ms } else { second_ms };
    let (states, ..) = gesture(frozen_low, 4, second(10.0, 100.0));
    assert_eq!(states[3], Lowering::Frozen(None), "the second does not pay");
    let (states, ..) = gesture(frozen_low, 4, second(1000.0, 10.0));
    assert_eq!(states[3], frozen_low, "the second pays");
}

/// A trial steps back at most once and never forward again: a lower scale that did not
/// pay stays one level sharper however fast the later steps, one that paid stays
/// lowered however slow, and the choice is asked for once.
#[test]
fn a_trial_steps_back_at_most_once() {
    let (low, frozen_low) = (Lowering::Lowered(0.25), Lowering::Frozen(Some(0.25)));
    let cases = [
        (low, 1000.0, 1.0, Lowering::Fitted),
        (low, 1.0, 1000.0, low),
        (frozen_low, 1000.0, 1.0, Lowering::Frozen(None)),
        (frozen_low, 1.0, 1000.0, frozen_low),
    ];
    for (choice, judged_ms, later_ms, expected) in cases {
        let cost = |k: usize| if k <= 3 { judged_ms } else { later_ms };
        let (states, .., asked) = gesture(choice, 8, cost);
        assert!(
            states[2..].iter().all(|&state| state == expected),
            "{choice:?}: {states:?}"
        );
        assert_eq!(asked, 1, "{choice:?}");
    }
}
