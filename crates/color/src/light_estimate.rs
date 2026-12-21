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

//! The light a photo was taken under, estimated from its raw chromaticities (decision
//! 156), Apertrust's own, which White balance's and Colour calibration's auto adjust
//! share: among the lights of White balance's model ([`Matrices::coefficients`], a black
//! body below 4000 K and CIE daylight from it, through the camera's matrix), from 2000 to
//! about 11900 K, 84 mired, uniform in mired and `ln(tint)` within ±0.1, the one under
//! which the most of the photo's weight comes out grey.
//!
//! A light's grey falls at the inverse of its coefficients, `(ln(c_R / c_G), ln(c_B /
//! c_G))` on the grid of temperature's `chroma_grid`, `ln(G/R)` across and `ln(G/B)` down.
//! Its score is the grid's weight near that point, `Σ w · exp(−d² / 2σ²)` over the bins
//! whose centres lie within 3σ, σ = 0.04. A coarse search every 5 mired and every 0.02 of
//! `ln(tint)`, then a fine one every mired and every 0.005 within 5 mired and 0.02 of the
//! best, about 1,000 candidates; the highest score wins, ties going to the lower mired,
//! then the lower tint. A light whose coefficients leave the sliders' 0 to 8 is not
//! searched. Where the winner holds under 0.05 % of the weight, or fewer than 10,000
//! cells were counted, there is no grey to trust. The search's own `exp` and `log` are
//! `libm`'s, the same on every computer; a candidate's coefficients are
//! [`Matrices::coefficients`]', whose black body, below 4000 K, takes the standard
//! library's `exp` and `powi`, which may differ in the last bit from one platform to
//! another.

use crate::white_balance::{COEFFICIENT_SLIDER, Matrices};

/// The temperatures searched, in mired: 12000 K's, rounded up, to 2000 K's.
const MIRED: (i32, i32) = (84, 500);
/// `ln(tint)` searched, in steps of [`TINT_STEP`]: ±0.1.
const TINT: (i32, i32) = (-20, 20);
/// The fine search's step of `ln(tint)`; the coarse one's is four of them.
const TINT_STEP: f64 = 0.005;
/// The coarse search's steps, in mired and in [`TINT_STEP`]s.
const COARSE: (i32, i32) = (5, 4);
/// How far the fine search reaches either side of the coarse search's best, in mired and
/// in [`TINT_STEP`]s, every mired and every step.
const FINE: (i32, i32) = (5, 4);
/// The score's spread, in `ln` of a ratio.
pub const SIGMA: f64 = 0.04;
/// The bins a score reads, those whose centres lie within this many [`SIGMA`]s.
const REACH: f64 = 3.0;
/// The least share of the weight counted the winner's score must hold, set by the
/// measurement on Cube++ (`apertrust-golden white-balance-measure`, decision 156): under a
/// light warmer than the search's 2000 K the winner, at 2000 K, mostly holds 0.07 % to
/// 0.9 % of the weight yet lies within 2° to 6° of the light, where the camera's as-shot
/// light there was 20° to 32° off; a photo with no grey holds next to none.
pub const LEAST_SHARE: f64 = 0.0005;
/// The fewest cells counted an estimate is made from.
pub const LEAST_CELLS: u64 = 10_000;

/// A photo's raw chromaticities counted, as `chroma_grid` decodes them: counts over square
/// bins of `ln(G/R)` across and `ln(G/B)` down.
#[derive(Debug, Clone, Copy)]
pub struct Counts<'a> {
    /// Each bin's weight, row by row: `size[0]` × `size[1]`.
    pub counts: &'a [u32],
    /// The first bin's lower edge and the last's upper one, on both axes.
    pub range: [f32; 2],
    /// The bins across and down.
    pub size: [u32; 2],
    /// The cells counted.
    pub cells: u64,
}

/// The light found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    /// White balance's Temperature, in K.
    pub temperature: f64,
    /// White balance's Tint, its model's ratio, 1 neutral.
    pub tint: f64,
    /// The coefficients that neutralise it, green 1.
    pub coefficients: [f64; 3],
    /// The share of the weight counted its grey holds, its score over the weight.
    pub share: f64,
}

/// What the estimate gives.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LightEstimate {
    Estimate(Estimate),
    /// No grey to trust: the winner holds too little of the weight, too few cells were
    /// counted, or no light searched is within the operation's coefficients.
    NoEstimate,
}

/// A light searched, in mired and in [`TINT_STEP`]s of `ln(tint)`, with its coefficients
/// and score.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Scored {
    mired: i32,
    tint: i32,
    coefficients: [f64; 3],
    score: f64,
}

/// The light under which the most of `counts` comes out grey, through the camera's
/// `matrices`.
pub fn estimate(counts: &Counts, matrices: &Matrices) -> LightEstimate {
    let [across, down] = counts.size.map(|n| n as usize);
    let weight: u64 = counts.counts.iter().map(|&w| u64::from(w)).sum();
    if counts.counts.len() != across * down || counts.cells < LEAST_CELLS || weight == 0 {
        return LightEstimate::NoEstimate;
    }
    let score = |mired, tint| scored(counts, matrices, mired, tint);
    let coarse = (lattice(MIRED, COARSE.0))
        .flat_map(|mired| lattice(TINT, COARSE.1).map(move |tint| (mired, tint)))
        .filter_map(|(mired, tint)| score(mired, tint));
    let Some(best) = winner(coarse) else {
        return LightEstimate::NoEstimate;
    };
    let near = |at: i32, reach: i32, (low, high): (i32, i32)| {
        (at - reach).max(low)..=(at + reach).min(high)
    };
    let fine = near(best.mired, FINE.0, MIRED)
        .flat_map(|mired| near(best.tint, FINE.1, TINT).map(move |tint| (mired, tint)))
        .filter_map(|(mired, tint)| score(mired, tint));
    let best = winner(fine).unwrap_or(best);
    let share = best.score / weight as f64;
    if share < LEAST_SHARE {
        return LightEstimate::NoEstimate;
    }
    LightEstimate::Estimate(Estimate {
        temperature: 1e6 / f64::from(best.mired),
        tint: libm::exp(f64::from(best.tint) * TINT_STEP),
        coefficients: best.coefficients,
        share,
    })
}

/// Every `step`-th value from `low` to `high`.
fn lattice((low, high): (i32, i32), step: i32) -> impl Iterator<Item = i32> {
    (low..=high).step_by(step as usize)
}

/// The candidate with the highest score of `scored`, ties going to the lower mired, then
/// to the lower tint.
fn winner(scored: impl Iterator<Item = Scored>) -> Option<Scored> {
    scored.reduce(|best, next| {
        let better = next.score > best.score
            || (next.score == best.score && (next.mired, next.tint) < (best.mired, best.tint));
        if better { next } else { best }
    })
}

/// The light at `mired` and `tint` steps of `ln(tint)` scored on `counts`; `None` where
/// its coefficients leave White balance's sliders' 0 to 8.
fn scored(counts: &Counts, matrices: &Matrices, mired: i32, tint: i32) -> Option<Scored> {
    let t = 1e6 / f64::from(mired);
    let coefficients = matrices.coefficients(t, libm::exp(f64::from(tint) * TINT_STEP));
    // White balance's sliders' 0 to 8.
    let (low, high) = (
        f64::from(COEFFICIENT_SLIDER.0),
        f64::from(COEFFICIENT_SLIDER.1),
    );
    if !coefficients.iter().all(|&c| c >= low && c <= high) {
        return None;
    }
    let grey = [libm::log(coefficients[0]), libm::log(coefficients[2])];
    Some(Scored {
        mired,
        tint,
        coefficients,
        score: score(counts, grey),
    })
}

/// The weight of `counts` near `grey`: each bin's whose centre lies within [`REACH`] σ of
/// it, by a Gaussian of its distance, σ [`SIGMA`].
fn score(counts: &Counts, grey: [f64; 2]) -> f64 {
    let [low, high] = counts.range.map(f64::from);
    let [across, down] = counts.size;
    let reach = REACH * SIGMA;
    // The bins on each axis whose centres lie within reach of the grey.
    let bins = |at: f64, bins: u32| {
        let step = (high - low) / f64::from(bins);
        let first = ((at - reach - low) / step - 0.5).ceil().max(0.0);
        let last = ((at + reach - low) / step - 0.5)
            .floor()
            .min(f64::from(bins) - 1.0);
        let centre = move |i: u32| low + (f64::from(i) + 0.5) * step;
        let span = if first <= last {
            first as u32..last as u32 + 1
        } else {
            0..0
        };
        span.map(move |i| (i, centre(i) - at))
    };
    let mut score = 0.0;
    for (row, dv) in bins(grey[1], down) {
        for (column, du) in bins(grey[0], across) {
            let d2 = du * du + dv * dv;
            let w = counts.counts[(row * across + column) as usize];
            if d2 <= reach * reach && w > 0 {
                score += f64::from(w) * libm::exp(-d2 / (2.0 * SIGMA * SIGMA));
            }
        }
    }
    score
}

#[cfg(test)]
mod tests;
