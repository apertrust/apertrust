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

    /// The plan a step of the gesture renders, `fitted` the plan of the viewport's bounds:
    ///
    /// - decided lowered or frozen, the plan `at` makes at its scale, the viewport's bounds
    ///   times it ([`lowered`]), `None` the fitted scale, in the frozen layout where frozen;
    ///   while a lower scale is a trial whose last step was steady, once `judge`'s `cost`
    ///   gives the cost of that plan as `hold` takes it, its `keep` is asked with the GPU
    ///   time of the step one level sharper and this one's, and where it says no the
    ///   gesture goes one level sharper for good, to `fitted` or, frozen, to its plan in
    ///   the frozen layout; the verdict is added to its `trials`;
    /// - undecided, `fitted`, unless `choose` gives the gesture's choice for it, `fitted`
    ///   as `hold` takes it, by the step's cost by its passes' last times
    ///   ([`Lowering::choose`]); `None` while a pass has no time; a lower scale it gives,
    ///   frozen or not, is a trial, unless `judge`'s `trials` hold its verdict, which the
    ///   gesture then takes at once;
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
        judge: DragJudge<'_, impl FnOnce(&Plan) -> Option<DragCost>, impl FnOnce(f64, f64) -> bool>,
    ) -> Plan {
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
                return hold(fitted);
            };
            let held = hold(plan);
            let Lowering::Trying {
                scale,
                frozen,
                fitted_ms,
                steady,
            } = *self
            else {
                return held;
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
                return held;
            }
            let Some(step_ms) = cost(&held).map(DragCost::total_ms) else {
                return held;
            };
            let paid = keep(fitted_ms, step_ms);
            trials.remember(Lowering::judged(scale, frozen, true), paid);
            *self = Lowering::judged(scale, frozen, paid);
            tracing::debug!(target: "pipe", "drag: {step_ms:.2} ms a step on trial, {fitted_ms:.2} ms one level sharper: {}", self.name());
            if paid {
                return held;
            }
            return match self.approximate().then(|| planned(self)).flatten() {
                Some(plan) => hold(plan),
                None => hold(fitted),
            };
        }
        let held = hold(fitted);
        if *self != Lowering::Undecided {
            return held;
        }
        let Some(chosen) = choose(&held) else {
            return held;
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
            return held;
        }
        match planned(self) {
            Some(plan) => hold(plan),
            None => held,
        }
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
mod tests {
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
    /// scale, a choice at the lowered one on trial, frozen or not, a trial kept where its
    /// step pays and left for the fitted scale where it does not, a decided scale at the
    /// lowered one, frozen in the frozen layout at its scale, and a plan that fails exact
    /// at the fitted scale from then on.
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
            (undecided, Some(frozen_low), None, true, quarter, true, frozen_trying, "frozen, lowered, on trial"),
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
            let plan = lowering.plan(viewport(BOUNDS), |plan| plan, at, choose, judge);
            assert_eq!(viewport_bounds(plan.pipe), Some(bounds), "{case}");
            assert_eq!(frozen_layout.get(), in_frozen_layout, "{case}");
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
            let plan = state.plan(viewport(BOUNDS), |plan| plan, at, choose, judge);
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
        let second = |first_ms: f64, second_ms: f64| {
            move |k: usize| if k == 2 { first_ms } else { second_ms }
        };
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
}
