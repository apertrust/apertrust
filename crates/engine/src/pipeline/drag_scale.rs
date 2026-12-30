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

//! The lower scale a slow slider drag at Fit takes (decision 132; `docs/engine.md`, The
//! live frame in bounded submissions): a step's cost by its passes' last GPU times,
//! [`Pipeline::drag_cost`], the scale that cost gives, [`drag_scale`], and [`Lowering`],
//! the gesture's choice, [`Lowering::choose`], with whether it freezes a heavy operation's
//! whole-image results (decision 176), made once for the gesture, which plans each step
//! as it says, as the session and `apertrust-cli preview --change` both do.
//!
//! [`Pipeline::drag_cost`]: super::Pipeline::drag_cost

use std::f64::consts::FRAC_1_SQRT_2;

use super::{CHUNK_BOUND, DragChosen, Pipe, Plan, PlanError};

/// The GPU time a drag's step may take at the fitted scale, in milliseconds: one frame at
/// 60 Hz. A drag whose step costs no more stays at the fitted scale.
pub const DRAG_BUDGET: f64 = 16.7;

/// The GPU time a lowered step aims for, in milliseconds: about one chunk
/// ([`CHUNK_BOUND`]), so it leaves the window its frame.
pub const DRAG_TARGET: f64 = CHUNK_BOUND;

/// The scales a drag may take, as fractions of the fitted scale's sides, largest first:
/// 1/√2, 1/2, 1/(2√2) and 1/4, each half the pixels of the one before.
pub const DRAG_SCALES: [f64; 4] = [FRAC_1_SQRT_2, 0.5, FRAC_1_SQRT_2 / 2.0, 0.25];

/// What a drag's step costs on the GPU at the fitted scale, in milliseconds, by its
/// passes' last times: the passes at full resolution, which no scale shortens (the raw
/// stage, demosaic and the viewport's downscale, where the drag's tool binds one of
/// them), and those at the viewport's scale, which scale with their pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DragCost {
    pub full_ms: f64,
    pub scaled_ms: f64,
}

impl DragCost {
    /// The step's cost at the fitted scale.
    pub fn total_ms(self) -> f64 {
        self.full_ms + self.scaled_ms
    }

    /// The step's predicted cost at `scale` of the fitted scale's sides: the passes at
    /// full resolution keep their cost, the rest scale with their pixels.
    pub fn at(self, scale: f64) -> f64 {
        self.full_ms + self.scaled_ms * scale * scale
    }
}

/// The scale of the fitted scale's sides a drag whose step costs `cost` renders at, or
/// `None` where it stays at the fitted scale: within [`DRAG_BUDGET`], or where even the
/// smallest scale would not halve the step, its cost in passes at full resolution.
/// Otherwise the largest of [`DRAG_SCALES`] whose predicted cost is within
/// [`DRAG_TARGET`], else the smallest.
pub fn drag_scale(cost: DragCost) -> Option<f64> {
    drag_scale_within(cost, DRAG_BUDGET, DRAG_TARGET)
}

/// [`drag_scale`] with `budget` and `target` in place of [`DRAG_BUDGET`] and
/// [`DRAG_TARGET`], as the tests set them low.
pub(crate) fn drag_scale_within(cost: DragCost, budget: f64, target: f64) -> Option<f64> {
    let smallest = DRAG_SCALES[DRAG_SCALES.len() - 1];
    if cost.total_ms() <= budget || cost.at(smallest) > cost.total_ms() / 2.0 {
        return None;
    }
    let within = DRAG_SCALES
        .into_iter()
        .find(|&scale| cost.at(scale) <= target);
    Some(within.unwrap_or(smallest))
}

/// How much shorter a lowered step's GPU time must be than the fitted one's for the
/// drag to keep its lower scale: a quarter, so a scale that does not pay, passes that
/// scale with the side more than the pixels, is dropped.
pub const DRAG_GAIN: f64 = 0.25;

/// Whether a lowered step of `lowered_ms` GPU time pays against the fitted step's
/// `fitted_ms`, by [`DRAG_GAIN`].
pub fn pays(fitted_ms: f64, lowered_ms: f64) -> bool {
    lowered_ms <= fitted_ms * (1.0 - DRAG_GAIN)
}

/// How `scale`, one of [`DRAG_SCALES`], is written: `1/√2`, `1/2`, `1/(2√2)` or `1/4`; any
/// other scale as a number.
pub fn scale_name(scale: f64) -> String {
    let names = ["1/√2", "1/2", "1/(2√2)", "1/4"];
    (DRAG_SCALES.iter().zip(names))
        .find_map(|(&of, name)| (of == scale).then(|| name.to_owned()))
        .unwrap_or_else(|| format!("{scale:.4}"))
}

/// A slider drag's choice through its gesture (decisions 132 and 176): undecided until a
/// step's passes all have times, then exact at the fitted scale or a lower one, or frozen
/// at either, held until the gesture ends. A lower scale is a trial until a step at it has
/// times: it is kept if it [`pays`], else the gesture returns to the fitted scale.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Lowering {
    /// A pass the step reruns has no time yet: the steps render exactly at the fitted
    /// scale.
    #[default]
    Undecided,
    /// Within the budget, or no scale would halve the step, and nothing freezes: exact at
    /// the fitted scale.
    Fitted,
    /// Exact at this scale of the fitted scale's sides, chosen from a fitted step of
    /// `fitted_ms` and not yet timed.
    Trying { scale: f64, fitted_ms: f64 },
    /// Exact at this scale of the fitted scale's sides, shown to pay.
    Lowered(f64),
    /// Frozen (decision 176): planned in the frozen layout, so a heavy operation after the
    /// drag's tool keeps its frozen passes' results from the gesture's first frozen step,
    /// at the fitted scale, or where `Some` at this scale of its sides.
    Frozen(Option<f64>),
}

impl Lowering {
    /// The gesture's choice from its step's `exact` cost and, where an operation would
    /// freeze, its `frozen` cost, the step's less those operations' frozen passes, both by
    /// the passes' last times (decision 176, The choice):
    ///
    /// 1. within `budget`, exact at the fitted scale;
    /// 2. else, where an operation would freeze, frozen at the fitted scale where the
    ///    frozen cost is within `budget`, else at the scale `scale` gives for the frozen
    ///    cost, the fitted one where it gives none;
    /// 3. but only where that scale is sharper than the one decision 132 gives the exact
    ///    cost, or that gives none: a freeze that lowers the drag no less costs its first
    ///    step and its release the layout's change and gains nothing seen;
    /// 4. otherwise decision 132's choice from the exact cost.
    ///
    /// `scale` is [`drag_scale`] outside the tests, none where slow drags are not lowered.
    pub fn choose(
        exact: DragCost,
        frozen: Option<DragCost>,
        budget: f64,
        scale: impl Fn(DragCost) -> Option<f64>,
    ) -> Lowering {
        if exact.total_ms() <= budget {
            return Lowering::Fitted;
        }
        let lowered = scale(exact);
        let Some(frozen) = frozen else {
            return lowered.map_or(Lowering::Fitted, Lowering::Lowered);
        };
        let at = (frozen.total_ms() > budget)
            .then(|| scale(frozen))
            .flatten();
        match lowered {
            Some(lowered) if at.unwrap_or(1.0) <= lowered => Lowering::Lowered(lowered),
            _ => Lowering::Frozen(at),
        }
    }

    /// The scale of the fitted scale's sides its steps render at, while lowered, frozen or
    /// not.
    pub fn scale(self) -> Option<f64> {
        match self {
            Lowering::Lowered(scale) | Lowering::Trying { scale, .. } => Some(scale),
            Lowering::Frozen(scale) => scale,
            Lowering::Undecided | Lowering::Fitted => None,
        }
    }

    /// Whether its steps are planned in the frozen layout (decision 176).
    pub fn frozen(self) -> bool {
        match self {
            Lowering::Frozen(_) => true,
            Lowering::Undecided
            | Lowering::Fitted
            | Lowering::Lowered(_)
            | Lowering::Trying { .. } => false,
        }
    }

    /// Whether its steps render approximately, lowered or frozen: a tool's picker and the
    /// readouts then measure nothing (decisions 132 and 176).
    pub fn approximate(self) -> bool {
        self.scale().is_some() || self.frozen()
    }

    /// The plan a step of the gesture renders, `fitted` the plan of the viewport's bounds:
    ///
    /// - decided lowered or frozen, the plan `at` makes at its scale, the viewport's bounds
    ///   times it ([`lowered`]), `None` the fitted scale, in the frozen layout where frozen;
    ///   while a lower scale is a trial, once `cost` gives the cost of that plan as `hold`
    ///   takes it, `keep` is asked with the fitted step's GPU time and this one's, and the
    ///   gesture returns to `fitted` where it says no;
    /// - undecided, `fitted`, unless `choose` gives the gesture's choice for it, `fitted`
    ///   as `hold` takes it, by the step's cost by its passes' last times
    ///   ([`Lowering::choose`]); `None` while a pass has no time; a lower scale it gives
    ///   is a trial;
    /// - otherwise `fitted`.
    ///
    /// Each plan goes through `hold`, decision 16's hold through a geometry drag, which is
    /// handed the lowered plan as the fitted one, so one scale is held. Where `at` fails,
    /// the gesture stays exact at the fitted scale.
    pub fn plan(
        &mut self,
        fitted: Plan,
        mut hold: impl FnMut(Plan) -> Plan,
        at: impl Fn(Option<f64>, bool) -> Result<Plan, PlanError>,
        choose: impl FnOnce(&Plan) -> Option<DragChosen>,
        cost: impl FnOnce(&Plan) -> Option<DragCost>,
        keep: impl FnOnce(f64, f64) -> bool,
    ) -> Plan {
        let planned = |lowering: &mut Self| match at(lowering.scale(), lowering.frozen()) {
            Ok(plan) => Some(plan),
            Err(error) => {
                tracing::debug!(target: "pipe", "drag: stays exact at the fitted scale: {error}");
                *lowering = Lowering::Fitted;
                None
            }
        };
        if self.approximate() {
            let Some(plan) = planned(self) else {
                return hold(fitted);
            };
            let held = hold(plan);
            let Lowering::Trying { scale, fitted_ms } = *self else {
                return held;
            };
            let Some(lowered_ms) = cost(&held).map(DragCost::total_ms) else {
                return held;
            };
            tracing::debug!(target: "pipe", "drag: {lowered_ms:.2} ms a step lowered, {fitted_ms:.2} ms fitted");
            if keep(fitted_ms, lowered_ms) {
                *self = Lowering::Lowered(scale);
                return held;
            }
            *self = Lowering::Fitted;
            return hold(fitted);
        }
        let held = hold(fitted);
        if *self != Lowering::Undecided {
            return held;
        }
        let Some(chosen) = choose(&held) else {
            return held;
        };
        *self = match chosen.lowering {
            Lowering::Lowered(scale) => Lowering::Trying {
                scale,
                fitted_ms: chosen.exact.total_ms(),
            },
            choice => choice,
        };
        if !self.approximate() {
            return held;
        }
        match planned(self) {
            Some(plan) => hold(plan),
            None => held,
        }
    }

    /// How it is written in a log line: `exact at the fitted scale`, `lowered to 1/4 of the
    /// fitted scale`, `lowered to 1/4 of the fitted scale, on trial`, `frozen at the fitted
    /// scale`, `frozen and lowered to 1/4 of the
    /// fitted scale`; `undecided`.
    pub fn name(self) -> String {
        let of = |scale| format!("{} of the fitted scale", scale_name(scale));
        match self {
            Lowering::Undecided => "undecided".to_owned(),
            Lowering::Fitted => "exact at the fitted scale".to_owned(),
            Lowering::Lowered(scale) => format!("lowered to {}", of(scale)),
            Lowering::Trying { scale, .. } => format!("lowered to {}, on trial", of(scale)),
            Lowering::Frozen(None) => "frozen at the fitted scale".to_owned(),
            Lowering::Frozen(Some(scale)) => format!("frozen and lowered to {}", of(scale)),
        }
    }
}

/// The bounds `bounds` at `scale` of their sides, each rounded, at least a pixel: those a
/// lowered drag's viewport pipe fits the photo in.
pub fn lowered(bounds: (u32, u32), scale: f64) -> (u32, u32) {
    let side = |side: u32| ((f64::from(side) * scale).round() as u32).max(1);
    (side(bounds.0), side(bounds.1))
}

/// The bounds `pipe`, a viewport pipe, fits the photo in; `None` for any other pipe.
pub fn viewport_bounds(pipe: Pipe) -> Option<(u32, u32)> {
    match pipe {
        Pipe::Viewport { width, height } => Some((width, height)),
        Pipe::Export | Pipe::Resampled(_) | Pipe::Tile { .. } | Pipe::Detail { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use apertrust_plugin::{Format, ImageContext, ImageDesc};

    use super::super::{BAND, Limits, plan};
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

    /// An empty viewport plan of `bounds`.
    fn viewport((width, height): (u32, u32)) -> Plan {
        let input = ImageDesc::new(width, height, Format::Rgba);
        let image = ImageContext::full(width, height);
        let pipe = Pipe::Viewport { width, height };
        plan(&[], &image, input, pipe, &Limits::NONE).unwrap()
    }

    /// A case: the state before, the gesture's choice where a step's passes have times,
    /// the cost of the step planned by them, whether `at` plans, then the bounds planned,
    /// whether in the frozen layout, the state after, and its name.
    type Case = (
        Lowering,
        Option<Lowering>,
        Option<DragCost>,
        bool,
        (u32, u32),
        bool,
        Lowering,
        &'static str,
    );

    /// Each state plans its step: undecided with no times and decided exact at the fitted
    /// scale, a choice at the lowered one on trial, a trial kept where its step pays and
    /// left for the fitted scale where it does not, a decided scale at the lowered one,
    /// frozen in the frozen layout at its scale, and a plan that fails exact at the fitted
    /// scale from then on.
    #[test]
    fn a_lowering_plans_each_step_as_it_chose() {
        const BOUNDS: (u32, u32) = (100, 60);
        let (undecided, fitted, low) = (
            Lowering::Undecided,
            Lowering::Fitted,
            Lowering::Lowered(0.25),
        );
        let trying = Lowering::Trying {
            scale: 0.25,
            fitted_ms: 100.0,
        };
        let (frozen, frozen_low) = (Lowering::Frozen(None), Lowering::Frozen(Some(0.25)));
        let quarter = lowered(BOUNDS, 0.25);
        let ms = |scaled_ms| {
            Some(DragCost {
                full_ms: 0.0,
                scaled_ms,
            })
        };
        #[rustfmt::skip]
        let cases: &[Case] = &[
            (undecided, None, None, true, BOUNDS, false, undecided, "no times yet"),
            (undecided, Some(low), None, true, quarter, false, trying, "the choice, on trial"),
            (undecided, Some(fitted), None, true, BOUNDS, false, fitted, "chosen exact"),
            (undecided, Some(frozen), None, true, BOUNDS, true, frozen, "chosen frozen"),
            (undecided, Some(frozen_low), None, true, quarter, true, frozen_low, "frozen, lowered"),
            (fitted, Some(low), None, true, BOUNDS, false, fitted, "decided fitted"),
            (trying, None, None, true, quarter, false, trying, "a trial with no times yet"),
            (trying, None, ms(75.0), true, quarter, false, low, "a trial that pays, at its edge"),
            (trying, None, ms(75.1), true, BOUNDS, false, fitted, "a trial that does not pay"),
            (trying, None, ms(100.0), true, BOUNDS, false, fitted, "a pass no scale shortens"),
            (low, None, ms(100.0), true, quarter, false, low, "decided lowered, held"),
            (frozen, None, None, true, BOUNDS, true, frozen, "decided frozen, held"),
            (frozen_low, None, None, true, quarter, true, frozen_low, "frozen, lowered, held"),
            (undecided, Some(low), None, false, BOUNDS, false, fitted, "the choice fails"),
            (undecided, Some(frozen), None, false, BOUNDS, false, fitted, "the freeze fails"),
            (low, None, None, false, BOUNDS, false, fitted, "a held scale fails"),
            (trying, None, None, false, BOUNDS, false, fitted, "a trial's scale fails"),
            (frozen_low, None, None, false, BOUNDS, false, fitted, "a held freeze fails"),
        ];
        for &(from, choice, cost, plans, bounds, in_frozen_layout, to, case) in cases {
            let mut lowering = from;
            let frozen_layout = std::cell::Cell::new(false);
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
                    frozen: None,
                    freezing: Vec::new(),
                })
            };
            let plan = lowering.plan(viewport(BOUNDS), |plan| plan, at, choose, |_| cost, pays);
            assert_eq!(viewport_bounds(plan.pipe), Some(bounds), "{case}");
            assert_eq!(frozen_layout.get(), in_frozen_layout, "{case}");
            assert_eq!(lowering, to, "{case}");
        }
    }
}
