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

//! A geometry drag's hold of the fitted viewport and of the zoomed view's detail
//! (decision 16; `docs/engine.md`, Drags): the scale on screen kept while the fitted
//! scale stays within [`BAND`] of it, and the first region the start writes padded
//! ([`padded`]), the fitted viewport's downscale or the detail's copy or downscale, so a
//! step whose first geometry reads inside it keeps the start through its key; the buffers
//! after the start a quarter larger on each side ([`headroom`]), so a step whose images
//! grow is taken in place. A held detail's stages are at the zoom's scale itself, which the
//! rounding of their sizes would otherwise move at each step. [`Holding`] decides each
//! step's plan, which the session and `apertrust-cli preview --change` both use.

use apertrust_plugin::ImageDesc;

use super::*;
use crate::view::GRID;

/// How far the fitted scale may move from the held one, as a ratio of the held scale, before
/// the hold restarts at the fitted scale (decision 16).
pub const BAND: [f64; 2] = [0.8, 1.1];

/// The padded region's margin on each side: this share of the stage's longer side at the
/// held scale, about 150 pixels at 2400 (decision 16).
const MARGIN_SHARE: u32 = 16;

/// How much larger, on each side, the buffers after a held plan's start are than the
/// images it writes in them (decision 16): the most the band lets an image grow by.
const HEADROOM: f64 = 1.25;

/// How a geometry drag plans the fitted viewport or the detail (decision 16):
/// [`plan_held`]'s argument.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hold {
    /// The scale every stage is sized at, in place of the fitted one, or the detail's.
    pub scale: f64,
    /// The padded first region the last held plan's start wrote at `scale`, kept
    /// while it holds the region the first operation after the raw stage reads; `None`
    /// where the hold starts, or restarts, and the region is padded afresh.
    pub region: Option<[u32; 4]>,
}

/// The fitted viewport's or the detail's scale and the region its start writes, with
/// geometry ([`Plan::fitting`]; decision 16).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fitting {
    /// The scale its stages are sized at: the fitted scale, or the detail's, or a hold's.
    pub scale: f64,
    /// The region of the developed image at `scale` its start writes, x, y, width and
    /// height: the first region, padded where held.
    pub region: [u32; 4],
    /// Whether a hold planned it.
    pub held: bool,
}

/// The hold of a live fitted viewport, or of its detail, step by step through a geometry
/// drag (decision 16).
#[derive(Debug, Default)]
pub struct Holding {
    hold: Option<Hold>,
}

impl Holding {
    /// The scale held, while a hold is under way.
    pub fn scale(&self) -> Option<f64> {
        self.hold.map(|hold| hold.scale)
    }

    /// The plan this step renders, `fitted` being today's, and `previous` the plan the
    /// pipeline holds. Where `holding`, a step of a geometry drag in the fitted viewport:
    ///
    /// - a hold under way goes on at its scale while `fitted`'s stays within [`BAND`] of
    ///   it, and restarts at `fitted`'s otherwise;
    /// - with none, one starts where `fitted` changes `previous`'s scale or the region its
    ///   start writes, at `previous`'s scale, the one on screen, where `fitted`'s lies
    ///   within the band of it, else at `fitted`'s; a drag that changes neither keeps
    ///   `fitted`;
    /// - the plan `plan_at` makes for the hold is taken where it held, binds within
    ///   `limits`, passes the budget only where `fitted` already does, and tiles only where
    ///   `fitted` does; otherwise `fitted`, and the hold ends.
    ///
    /// Not `holding`, or with no `previous`, the pipeline discarded after a render that
    /// failed, the hold ends and the plan is `fitted`.
    pub fn plan(
        &mut self,
        holding: bool,
        previous: Option<&Plan>,
        fitted: Plan,
        limits: &Limits,
        plan_at: impl FnOnce(Hold) -> Result<Plan, PlanError>,
    ) -> Plan {
        let (Some(now), Some(previous)) = (fitted.fitting.filter(|_| holding), previous) else {
            self.hold = None;
            return fitted;
        };
        let restart = Hold {
            scale: now.scale,
            region: None,
        };
        let hold = match self.hold {
            Some(hold) if within_band(now.scale, hold.scale) => hold,
            Some(hold) => {
                tracing::debug!(target: "pipe", "hold: the fitted scale {:.4} leaves the band of {:.4}, held again at it", now.scale, hold.scale);
                restart
            }
            None => match previous.fitting {
                Some(before) if (before.scale, before.region) == (now.scale, now.region) => {
                    return fitted;
                }
                Some(before) if within_band(now.scale, before.scale) => Hold {
                    scale: before.scale,
                    region: None,
                },
                Some(_) | None => restart,
            },
        };
        let held = match plan_at(hold) {
            Ok(held) => held,
            Err(error) => {
                tracing::debug!(target: "pipe", "hold: falls back to the fitted plan: {error}");
                self.hold = None;
                return fitted;
            }
        };
        let why = if !held.fitting.is_some_and(|fitting| fitting.held) {
            Some("it did not hold")
        } else if held.bytes() > limits.budget && fitted.bytes() <= limits.budget {
            Some("it passes the budget")
        } else if !held.binds_within(limits) {
            Some("it passes a binding")
        } else if held.tiled.is_some() && fitted.tiled.is_none() {
            Some("it would tile")
        } else {
            None
        };
        if let Some(why) = why {
            tracing::debug!(target: "pipe", "hold: falls back to the fitted plan: {why}");
            self.hold = None;
            return fitted;
        }
        // The scale and region it holds are the held plan's: a detail's `plan_at` sizes its
        // stages at the zoom's scale.
        let (scale, region) = held
            .fitting
            .map_or((hold.scale, None), |f| (f.scale, Some(f.region)));
        if self.hold.is_none_or(|kept| kept.region != region) {
            tracing::debug!(target: "pipe", "hold: scale {scale:.4}, the start's region {region:?}");
        }
        self.hold = Some(Hold { scale, region });
        held
    }
}

/// Whether the fitted scale `fitted` lies within [`BAND`] of the held scale `held`.
fn within_band(fitted: f64, held: f64) -> bool {
    let ratio = fitted / held;
    (BAND[0]..=BAND[1]).contains(&ratio)
}

/// The region a held plan's start writes (decision 16), x, y, width and height of a
/// stage of `stage` pixels at the held scale, holding `tight`, the region the first
/// operation after the raw stage reads, its first geometry's taps included:
///
/// - `kept`, the last held plan's, where it still holds `tight`;
/// - else `kept` moved, its size kept, to be centred on `tight`, its corner on the grid
///   where the stage allows, so the start's buffer stays;
/// - else, or with none kept, `tight` grown on each side by a sixteenth of the stage's
///   longer side, each edge snapped outward to [`GRID`] and clipped to the stage.
pub(super) fn padded(tight: [u32; 4], stage: [u32; 2], kept: Option<[u32; 4]>) -> [u32; 4] {
    let holds = |region: [u32; 4]| within(region, stage) && inside(tight, region);
    if let Some(kept) = kept {
        if holds(kept) {
            return kept;
        }
        let grid = f64::from(GRID);
        let corner = |axis: usize| {
            let room = f64::from(stage[axis].saturating_sub(kept[axis + 2]));
            let centre = f64::from(tight[axis]) + f64::from(tight[axis + 2]) / 2.0;
            let at = centre - f64::from(kept[axis + 2]) / 2.0;
            ((at / grid).round() * grid).clamp(0.0, room) as u32
        };
        let moved = [corner(0), corner(1), kept[2], kept[3]];
        if holds(moved) {
            return moved;
        }
    }
    let margin = stage[0].max(stage[1]) / MARGIN_SHARE;
    let low = |start: u32| start.saturating_sub(margin) / GRID * GRID;
    let high = |end: u32, side: u32| (end + margin).div_ceil(GRID).saturating_mul(GRID).min(side);
    let [x, y, width, height] = tight;
    let [left, top] = [low(x), low(y)];
    let [right, bottom] = [high(x + width, stage[0]), high(y + height, stage[1])];
    [left, top, right - left, bottom - top]
}

/// A held plan's headroom (decision 16): every working buffer only operations after the
/// start write, its last cache point, the fitted viewport's downscale or the detail's copy
/// or downscale, and the edit cache, made a quarter larger on each side than the image it
/// was made for, so a step whose images grow within the band is taken in place. The edit
/// cache is at least as large as the largest of them, whose buffer it copies whole. The
/// scratch buffers of the operations after the start grow with the pixels, the square of a
/// side's headroom, so a whole-image pass's result that grows with a step's image (the
/// colour equalizer's guided filter) is taken in place as well. What the plan's operations
/// use of each, `work_used`, `scratch_used` and `edit_used`, is unchanged.
pub(super) fn headroom(plan: &mut Plan) {
    let Some(&start) = plan.cached.last() else {
        return;
    };
    let (before, after) = plan.operations.split_at(start + 1);
    let writes = |ops: &[PlannedOperation], index: usize| {
        ops.iter().any(|op| op.output == Buffer::Work(index))
    };
    let grown = |desc: ImageDesc| ImageDesc {
        width: (f64::from(desc.width) * HEADROOM).ceil() as u32,
        height: (f64::from(desc.height) * HEADROOM).ceil() as u32,
        ..desc
    };
    let mut edit = plan.edit_cache.map(grown);
    for (index, desc) in plan.work.iter_mut().enumerate() {
        if writes(before, index) || !writes(after, index) {
            continue;
        }
        *desc = grown(*desc);
        if let Some(edit) = &mut edit
            && edit.format == desc.format
            && edit.buffer_size() < desc.buffer_size()
        {
            *edit = *desc;
        }
    }
    let mut seen = vec![false; plan.scratch.len()];
    for &index in after.iter().flat_map(|op| &op.scratch) {
        if !std::mem::replace(&mut seen[index], true) {
            // A whole number of vec4s, as a binding needs a multiple of its element's size.
            let grown = (plan.scratch[index] as f64 * HEADROOM * HEADROOM).ceil() as u64;
            plan.scratch[index] = grown.next_multiple_of(16);
        }
    }
    plan.edit_used = plan.edit_cache;
    plan.edit_cache = edit;
}

#[cfg(test)]
mod tests;
