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
//! which chooses it once for the gesture and plans each step at it, as the session and
//! `apertrust-cli preview --change` both do.
//!
//! [`Pipeline::drag_cost`]: super::Pipeline::drag_cost

use std::f64::consts::FRAC_1_SQRT_2;

use super::{CHUNK_BOUND, Pipe, Plan, PlanError};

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

/// How `scale`, one of [`DRAG_SCALES`], is written: `1/√2`, `1/2`, `1/(2√2)` or `1/4`; any
/// other scale as a number.
pub fn scale_name(scale: f64) -> String {
    let names = ["1/√2", "1/2", "1/(2√2)", "1/4"];
    (DRAG_SCALES.iter().zip(names))
        .find_map(|(&of, name)| (of == scale).then(|| name.to_owned()))
        .unwrap_or_else(|| format!("{scale:.4}"))
}

/// A slider drag's scale at Fit through its gesture (decision 132): undecided until a
/// step's passes all have times, then the fitted scale or a lower one, held until the
/// gesture ends.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Lowering {
    /// A pass the step reruns has no time yet: the steps render at the fitted scale.
    #[default]
    Undecided,
    /// Within the budget, or no scale would halve the step: the fitted scale.
    Fitted,
    /// This scale of the fitted scale's sides.
    Lowered(f64),
}

impl Lowering {
    /// The scale of the fitted scale's sides its steps render at, while lowered.
    pub fn scale(self) -> Option<f64> {
        match self {
            Lowering::Lowered(scale) => Some(scale),
            Lowering::Undecided | Lowering::Fitted => None,
        }
    }

    /// The plan a step of the gesture renders, `fitted` the plan of the viewport's bounds:
    ///
    /// - lowered, the plan `lower` makes at its scale, the viewport's bounds times it
    ///   ([`lowered`]);
    /// - undecided, `fitted`, unless `cost` gives the step's cost by its passes' last times
    ///   for it, `fitted` as `hold` takes it, which `choose` then turns into the gesture's
    ///   scale, [`drag_scale`] outside the tests;
    /// - otherwise `fitted`.
    ///
    /// Each plan goes through `hold`, decision 16's hold through a geometry drag, which is
    /// handed the lowered plan as the fitted one, so one scale is held. Where `lower`
    /// fails, the gesture stays at the fitted scale.
    pub fn plan(
        &mut self,
        fitted: Plan,
        mut hold: impl FnMut(Plan) -> Plan,
        lower: impl Fn(f64) -> Result<Plan, PlanError>,
        cost: impl FnOnce(&Plan) -> Option<DragCost>,
        choose: impl FnOnce(DragCost) -> Option<f64>,
    ) -> Plan {
        let lowered = |lowering: &mut Self, scale: f64| match lower(scale) {
            Ok(plan) => Some(plan),
            Err(error) => {
                tracing::debug!(target: "pipe", "drag: stays at the fitted scale: {error}");
                *lowering = Lowering::Fitted;
                None
            }
        };
        if let Some(scale) = self.scale() {
            return match lowered(self, scale) {
                Some(plan) => hold(plan),
                None => hold(fitted),
            };
        }
        let held = hold(fitted);
        if *self != Lowering::Undecided {
            return held;
        }
        let Some(cost) = cost(&held) else {
            return held;
        };
        let scale = choose(cost);
        tracing::debug!(target: "pipe", "drag: {:.2} ms a step, {:.2} ms of it at full resolution: {}", cost.total_ms(), cost.full_ms, scale.map_or_else(|| "the fitted scale".to_owned(), |scale| format!("lowered to {scale:.4} of the fitted scale, predicted {:.2} ms", cost.at(scale))));
        *self = scale.map_or(Lowering::Fitted, Lowering::Lowered);
        match scale.and_then(|scale| lowered(self, scale)) {
            Some(plan) => hold(plan),
            None => held,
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

    /// A case: the state before, the step's cost, whether `lower` plans, then the bounds
    /// planned and the state after, and its name.
    type Case = (
        Lowering,
        Option<DragCost>,
        bool,
        (u32, u32),
        Lowering,
        &'static str,
    );

    /// Each state plans its step: undecided with no cost and decided fitted at the fitted
    /// scale, a choice and a decided scale at the lowered one, and a lowered plan that
    /// fails at the fitted scale from then on.
    #[test]
    fn a_lowering_plans_each_step_at_its_scale() {
        const BOUNDS: (u32, u32) = (100, 60);
        let (undecided, fitted, low) = (
            Lowering::Undecided,
            Lowering::Fitted,
            Lowering::Lowered(0.25),
        );
        let quarter = lowered(BOUNDS, 0.25);
        let cost = Some(DragCost {
            full_ms: 0.0,
            scaled_ms: 100.0,
        });
        let cases: &[Case] = &[
            (undecided, None, true, BOUNDS, undecided, "no times yet"),
            (undecided, cost, true, quarter, low, "the choice"),
            (fitted, cost, true, BOUNDS, fitted, "decided fitted"),
            (low, None, true, quarter, low, "decided lowered, held"),
            (undecided, cost, false, BOUNDS, fitted, "the choice fails"),
            (low, None, false, BOUNDS, fitted, "a held scale fails"),
        ];
        for &(from, cost, plans, bounds, to, case) in cases {
            let mut lowering = from;
            let lower = |scale| match plans {
                true => Ok(viewport(lowered(BOUNDS, scale))),
                false => Err(PlanError::TileInput(Format::Rgba)),
            };
            let plan = lowering.plan(
                viewport(BOUNDS),
                |plan| plan,
                lower,
                |_| cost,
                |_| Some(0.25),
            );
            assert_eq!(viewport_bounds(plan.pipe), Some(bounds), "{case}");
            assert_eq!(lowering, to, "{case}");
        }
    }
}
