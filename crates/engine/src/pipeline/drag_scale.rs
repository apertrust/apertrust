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
//! whole-image results (decision 176), made once for the gesture, a lower scale on trial
//! until a steady step at it has times ([`pays`]), which plans each step as it says, as
//! the session and `apertrust-cli preview --change` both do.
//!
//! [`Pipeline::drag_cost`]: super::Pipeline::drag_cost

use std::f64::consts::FRAC_1_SQRT_2;

use super::{CHUNK_BOUND, DragChosen, DragTrials, Pipe, Plan, PlanError};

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
/// scale with the side more than the pixels, is dropped. A frozen and lowered step is
/// held to the frozen step at the fitted scale.
pub const DRAG_GAIN: f64 = 0.25;

/// Whether a lowered step of `lowered_ms` GPU time pays against the fitted step's
/// `fitted_ms`, by [`DRAG_GAIN`].
pub fn pays(fitted_ms: f64, lowered_ms: f64) -> bool {
    lowered_ms <= fitted_ms * (1.0 - DRAG_GAIN)
}

/// What judges a gesture's trial (decision 132, A trial first): `cost`, the cost of the
/// step on trial by the times the step before it left, its frozen passes left out; `keep`,
/// whether a step of that GPU time pays against the step one level sharper, [`pays`]
/// outside the tests; and `trials`, what the tool's earlier drags' trials found, which a
/// gesture recalls before trying a choice and adds its own verdict to.
#[derive(Debug)]
pub struct DragJudge<'a, Cost, Keep> {
    cost: Cost,
    keep: Keep,
    trials: DragTrials<'a>,
}

impl<'a, Cost, Keep> DragJudge<'a, Cost, Keep>
where
    Cost: FnOnce(&Plan) -> Option<DragCost>,
    Keep: FnOnce(f64, f64) -> bool,
{
    /// The judge of a trial by `cost` and `keep`, with the tool's `trials`.
    pub fn new(cost: Cost, keep: Keep, trials: DragTrials<'a>) -> Self {
        Self { cost, keep, trials }
    }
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
/// at either, held until the gesture ends. A lower scale, frozen or not, is a trial until a
/// steady step at it has times: it is kept if it [`pays`], else the gesture goes one level
/// sharper, to the fitted scale, frozen where it was. A trial's outcome holds for the
/// tool's next drags while the edit's operations and the bounds hold ([`DragTrials`]).
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Lowering {
    /// A pass the step reruns has no time yet: the steps render exactly at the fitted
    /// scale.
    #[default]
    Undecided,
    /// Within the budget, or no scale would halve the step, and nothing freezes: exact at
    /// the fitted scale.
    Fitted,
    /// On trial: at this scale of the fitted scale's sides, in the frozen layout where
    /// `frozen`, until a steady step at it has times, then judged against `fitted_ms`, the
    /// GPU time of the step one level sharper by the passes' last times, the exact step at
    /// the fitted scale or, frozen, the frozen step there, less its frozen passes.
    /// `steady` says whether the step planned last at it is steady: a lowered step from the
    /// first, a frozen one from the second, since the first runs every pass.
    Trying {
        scale: f64,
        frozen: bool,
        fitted_ms: f64,
        steady: bool,
    },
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
            Lowering::Trying { frozen, .. } => frozen,
            Lowering::Undecided | Lowering::Fitted | Lowering::Lowered(_) => false,
        }
    }

    /// The gesture's choice: the lower one a trial tries, any other itself.
    pub fn choice(self) -> Lowering {
        match self {
            Lowering::Trying { scale, frozen, .. } => Lowering::judged(scale, frozen, true),
            Lowering::Undecided | Lowering::Fitted | Lowering::Lowered(_) | Lowering::Frozen(_) => {
                self
            }
        }
    }

    /// The choice `chosen` as the gesture's first step takes it: a lower scale, exact or
    /// frozen, on trial against the step one level sharper, by the costs it was made
    /// from; any other as it is, its cost a measured one.
    fn trial(chosen: &DragChosen) -> Lowering {
        match chosen.lowering {
            Lowering::Lowered(scale) => Lowering::Trying {
                scale,
                frozen: false,
                fitted_ms: chosen.exact.total_ms(),
                steady: true,
            },
            Lowering::Frozen(Some(scale)) => Lowering::Trying {
                scale,
                frozen: true,
                fitted_ms: chosen.frozen.unwrap_or(chosen.exact).total_ms(),
                steady: false,
            },
            choice @ (Lowering::Undecided
            | Lowering::Fitted
            | Lowering::Frozen(None)
            | Lowering::Trying { .. }) => choice,
        }
    }

    /// What a trial at `scale`, `frozen` or not, becomes: kept where it `paid`, else one
    /// level sharper, at the fitted scale, frozen where it was.
    fn judged(scale: f64, frozen: bool, paid: bool) -> Lowering {
        match (frozen, paid) {
            (false, true) => Lowering::Lowered(scale),
            (false, false) => Lowering::Fitted,
            (true, true) => Lowering::Frozen(Some(scale)),
            (true, false) => Lowering::Frozen(None),
        }
    }

    /// Whether its steps render approximately, lowered or frozen: a tool's picker and the
    /// readouts then measure nothing (decisions 132 and 176).
    pub fn approximate(self) -> bool {
        self.scale().is_some() || self.frozen()
    }

    /// The plan a step of the gesture renders, `fitted` making the plan of the viewport's
    /// bounds:
    ///
    /// - decided lowered or frozen, the plan `at` makes at its scale, the viewport's bounds
    ///   times it ([`lowered`]), `None` the fitted scale, in the frozen layout where frozen;
    ///   while a lower scale is a trial whose last step was steady, once `judge`'s `cost`
    ///   gives the cost of that plan as `hold` takes it, its `keep` is asked with the GPU
    ///   time of the step one level sharper and this one's, and where it says no the
    ///   gesture goes one level sharper for good, to `fitted`'s plan or, frozen, to its
    ///   plan in the frozen layout; the verdict is added to its `trials`;
    /// - undecided, `fitted`'s plan, unless `choose` gives the gesture's choice for it, that
    ///   plan as `hold` takes it, by the step's cost by its passes' last times
    ///   ([`Lowering::choose`]); `None` while a pass has no time; a lower scale it gives,
    ///   frozen or not, is a trial, unless `judge`'s `trials` hold its verdict, which the
    ///   gesture then takes at once;
    /// - otherwise `fitted`'s plan.
    ///
    /// Each plan goes through `hold`, decision 16's hold through a geometry drag, which is
    /// handed the lowered plan as the fitted one, so one scale is held. Where `at` fails,
    /// the gesture stays exact at the fitted scale. `fitted` is called only for a plan the
    /// step renders or chooses from: a lowered or frozen step that keeps its scale and
    /// layout never makes the fitted plan. Its error is the step's.
    pub fn plan(
        &mut self,
        fitted: impl FnOnce() -> Result<Plan, PlanError>,
        mut hold: impl FnMut(Plan) -> Plan,
        at: impl Fn(Option<f64>, bool) -> Result<Plan, PlanError>,
        choose: impl FnOnce(&Plan) -> Option<DragChosen>,
        judge: DragJudge<'_, impl FnOnce(&Plan) -> Option<DragCost>, impl FnOnce(f64, f64) -> bool>,
    ) -> Result<Plan, PlanError> {
        let DragJudge {
            cost,
            keep,
            mut trials,
        } = judge;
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
                return Ok(hold(fitted()?));
            };
            let held = hold(plan);
            let Lowering::Trying {
                scale,
                frozen,
                fitted_ms,
                steady,
            } = *self
            else {
                return Ok(held);
            };
            // The first frozen step runs every pass to fill the frozen results: the step
            // after it is the steady one its trial is judged on.
            if !steady {
                *self = Lowering::Trying {
                    scale,
                    frozen,
                    fitted_ms,
                    steady: true,
                };
                return Ok(held);
            }
            let Some(step_ms) = cost(&held).map(DragCost::total_ms) else {
                return Ok(held);
            };
            let paid = keep(fitted_ms, step_ms);
            trials.remember(Lowering::judged(scale, frozen, true), paid);
            *self = Lowering::judged(scale, frozen, paid);
            tracing::debug!(target: "pipe", "drag: {step_ms:.2} ms a step on trial, {fitted_ms:.2} ms one level sharper: {}", self.name());
            if paid {
                return Ok(held);
            }
            return Ok(match self.approximate().then(|| planned(self)).flatten() {
                Some(plan) => hold(plan),
                None => hold(fitted()?),
            });
        }
        let held = hold(fitted()?);
        if *self != Lowering::Undecided {
            return Ok(held);
        }
        let Some(chosen) = choose(&held) else {
            return Ok(held);
        };
        let choice = Lowering::trial(&chosen);
        *self = match choice {
            Lowering::Trying { scale, frozen, .. } => match trials.recall(choice.choice()) {
                Some(paid) => {
                    let found = Lowering::judged(scale, frozen, paid);
                    tracing::debug!(target: "pipe", "drag: {}, as its trial found", found.name());
                    found
                }
                None => choice,
            },
            Lowering::Undecided | Lowering::Fitted | Lowering::Lowered(_) | Lowering::Frozen(_) => {
                choice
            }
        };
        if !self.approximate() {
            return Ok(held);
        }
        Ok(match planned(self) {
            Some(plan) => hold(plan),
            None => held,
        })
    }

    /// How it is written in a log line: `exact at the fitted scale`, `lowered to 1/4 of the
    /// fitted scale`, `frozen at the fitted scale`, `frozen and lowered to 1/4 of the
    /// fitted scale`, a trial's choice with `, on trial`; `undecided`.
    pub fn name(self) -> String {
        let of = |scale| format!("{} of the fitted scale", scale_name(scale));
        match self {
            Lowering::Undecided => "undecided".to_owned(),
            Lowering::Fitted => "exact at the fitted scale".to_owned(),
            Lowering::Lowered(scale) => format!("lowered to {}", of(scale)),
            Lowering::Trying { scale, frozen, .. } => {
                format!("{}, on trial", Lowering::judged(scale, frozen, true).name())
            }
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
mod tests;
