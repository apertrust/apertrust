// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2018-2026  darktable developers (ported from src/iop/toneequal.c)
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

//! darktable's two wands at the reference release, `auto_adjust_exposure_boost` and
//! `auto_adjust_contrast_boost` (decisions 107 and 137), on the mask histogram's 5th and
//! 95th percentiles, each a function here: [`shift`] and [`spread`], and Fit zones, the two
//! as one change. Each undoes the current compensations on the percentiles, then solves
//! for the compensation that maps them to −7 and −1 EV about the contrast's fulcrum,
//! 2^−4. Fit zones solves Zone spread from the same reading as Zone shift, where
//! darktable's contrast wand, clicked after its exposure wand, reads a histogram counted
//! again after the change. Undone, both readings give
//! the mask's percentiles before either compensation only where the mask is the
//! compensations' mapping alone, away from its floor, `MIN_MASK`; with the Full filters
//! the filtered mask is not affine in the compensations, so there Zone spread approximates
//! darktable's two clicks (`docs/ports/toneequal.md`, Deliberate differences).

/// darktable's `CONTRAST_FULCRUM`, 2^−4.
const FULCRUM: f32 = 0.0625;

/// What Fit zones writes, in EV: Zone shift, and Zone spread where it is fitted too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Fitted {
    pub(super) shift: f32,
    pub(super) spread: Option<f32>,
}

/// The preserve-details filter, as the contrast wand's correction tells them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Filter {
    Eigf,
    Guided,
    Other,
}

/// The percentiles `first` and `last`, in EV, with the compensations `shift` and `spread`,
/// in EV, undone, as linear zones, with the mix the two wands both solve from and the sum
/// of the slopes it mixes.
struct Undone {
    first: f32,
    last: f32,
    mix: f32,
    slopes: f32,
}

impl Undone {
    fn new([first, last]: [f32; 2], [shift, spread]: [f32; 2]) -> Self {
        let (fd_new, ld_new) = (first.exp2(), last.exp2());
        let (e, c) = (shift.exp2(), spread.exp2());
        let first = ((fd_new - FULCRUM) / c + FULCRUM) / e;
        let last = ((ld_new - FULCRUM) / c + FULCRUM) / e;
        let s1 = FULCRUM - (-7.0f32).exp2();
        let s2 = (-1.0f32).exp2() - FULCRUM;
        Undone {
            first,
            last,
            mix: first * s2 + last * s1,
            slopes: s1 + s2,
        }
    }
}

/// darktable's exposure wand: Zone shift from the mask's 5th and 95th percentiles
/// `percentiles`, in EV, at the compensations `compensations`, [Zone shift, Zone spread] in
/// EV. None where the solve is not finite.
pub(super) fn shift(percentiles: [f32; 2], compensations: [f32; 2]) -> Option<f32> {
    let Undone { mix, slopes, .. } = Undone::new(percentiles, compensations);
    let shifted = (FULCRUM * slopes / mix).log2();
    shifted.is_finite().then_some(shifted)
}

/// darktable's contrast wand: Zone spread from the same readings and compensations as
/// [`shift`], at the Zone shift they hold, corrected for the filter `filter` with
/// feathering `feathering`. None where the percentiles leave nothing to solve: equal, or a
/// solve that is not finite.
pub(super) fn spread(
    percentiles: [f32; 2],
    compensations: [f32; 2],
    filter: Filter,
    feathering: f32,
) -> Option<f32> {
    let Undone {
        first, last, mix, ..
    } = Undone::new(percentiles, compensations);
    let c = compensations[1].exp2();
    let mut added = (mix / (FULCRUM * (last - first)) / c).log2();
    if !added.is_finite() {
        return None;
    }
    // darktable's heuristic: blur filters change the histogram as contrast is added in a
    // way hard to predict, corrected by a regression over a set of images.
    if added > 0.0 {
        match filter {
            Filter::Eigf => {
                let correction = -0.0276 + 0.01823 * feathering + (0.7566 - 1.0) * added;
                if feathering < 5.0 {
                    added += correction;
                } else if feathering < 10.0 {
                    added += correction * (2.0 - feathering / 5.0);
                }
            }
            Filter::Guided => added = 0.0235 + 1.1225 * added,
            Filter::Other => {}
        }
    }
    Some(compensations[1] + added)
}

/// Fit zones from the mask's 5th and 95th percentiles `first` and `last`, in EV, at the
/// compensations `shift` and `spread`, in EV: [`shift`], then, with `spread_too`,
/// [`spread`], both from the one reading. None where the percentiles leave nothing to
/// solve: equal, or a solve that is not finite.
pub(super) fn fit(
    percentiles: [f32; 2],
    compensations: [f32; 2],
    spread_too: bool,
    filter: Filter,
    feathering: f32,
) -> Option<Fitted> {
    let shifted = shift(percentiles, compensations)?;
    let spread = match spread_too {
        true => Some(spread(percentiles, compensations, filter, feathering)?),
        false => None,
    };
    Some(Fitted {
        shift: shifted,
        spread,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// darktable's wands mapped back: the compensations fitted put the percentiles at −7
    /// and −1 EV, the mask's mapping `((L · e − F) · c + F)`, over a table of percentiles
    /// and starting compensations that keep the mask above 0, with no filter's correction.
    #[test]
    fn fitted_zones_put_the_percentiles_at_minus_seven_and_minus_one_ev() {
        let map = |l: f32, shift: f32, spread: f32| {
            ((l * shift.exp2() - FULCRUM) * spread.exp2() + FULCRUM).log2()
        };
        for percentiles in [[-9.0, -2.0], [-6.5, -0.5], [-5.0, 1.0], [-8.0, -6.0]] {
            for start in [[0.0, 0.0], [1.5, 0.0], [-1.0, -0.4], [0.5, -0.6]] {
                // The percentiles as the mask shows them at the starting compensations.
                let [first, last] = percentiles.map(|p: f32| map(p.exp2(), start[0], start[1]));
                let fitted = fit([first, last], start, true, Filter::Other, 1.0).unwrap();
                let spread = fitted.spread.unwrap();
                let [low, high] = percentiles.map(|p: f32| map(p.exp2(), fitted.shift, spread));
                assert!((low + 7.0).abs() < 1e-3, "{percentiles:?} {start:?}: {low}");
                assert!(
                    (high + 1.0).abs() < 1e-3,
                    "{percentiles:?} {start:?}: {high}"
                );
                // Zone shift alone centres them as darktable's exposure wand does.
                let alone = fit([first, last], start, false, Filter::Other, 1.0).unwrap();
                assert_eq!((alone.shift, alone.spread), (fitted.shift, None));
            }
        }
    }

    /// The contrast wand's corrections are darktable's: EIGF's by feathering, below 5 whole
    /// and fading out by 10; the guided filter's linear; none where contrast is taken away.
    #[test]
    fn the_spread_is_corrected_as_darktable_corrects_it() {
        let percentiles = [-6.0, -2.0];
        let plain = fit(percentiles, [0.0, 0.0], true, Filter::Other, 1.0).unwrap();
        let added = plain.spread.unwrap();
        assert!(added > 0.0);
        let spread = |filter, feathering| {
            fit(percentiles, [0.0, 0.0], true, filter, feathering)
                .unwrap()
                .spread
                .unwrap()
        };
        let correction = |feathering: f32| -0.0276 + 0.01823 * feathering - 0.2434 * added;
        assert!((spread(Filter::Eigf, 1.0) - (added + correction(1.0))).abs() < 1e-6);
        let half = added + correction(7.5) * (2.0 - 7.5 / 5.0);
        assert!((spread(Filter::Eigf, 7.5) - half).abs() < 1e-6);
        assert_eq!(spread(Filter::Eigf, 10.0), added);
        assert!((spread(Filter::Guided, 1.0) - (0.0235 + 1.1225 * added)).abs() < 1e-6);
        // Contrast taken away: no correction.
        let wide = [-9.5, 0.5];
        let taken = fit(wide, [0.0, 0.0], true, Filter::Eigf, 1.0).unwrap();
        let plain = fit(wide, [0.0, 0.0], true, Filter::Other, 1.0).unwrap();
        assert!(taken.spread.unwrap() < 0.0);
        assert_eq!(taken.spread, plain.spread);
        // Nothing to solve where the percentiles meet.
        assert_eq!(
            fit([-4.0, -4.0], [0.0, 0.0], true, Filter::Other, 1.0),
            None
        );
    }

    /// Each wand alone gives what Fit zones writes for its slider, from the same reading:
    /// Zone shift from the exposure wand, Zone spread from the contrast wand.
    #[test]
    fn each_wand_alone_gives_its_sliders_part_of_fit_zones() {
        for percentiles in [[-9.0, -2.0], [-6.5, -0.5], [-5.0, 1.0]] {
            for start in [[0.0, 0.0], [1.5, 0.0], [-1.0, -0.4]] {
                for (filter, feathering) in [
                    (Filter::Other, 1.0),
                    (Filter::Eigf, 1.0),
                    (Filter::Eigf, 7.5),
                    (Filter::Guided, 1.0),
                ] {
                    let fitted = fit(percentiles, start, true, filter, feathering).unwrap();
                    assert_eq!(Some(fitted.shift), shift(percentiles, start));
                    assert_eq!(
                        fitted.spread,
                        spread(percentiles, start, filter, feathering)
                    );
                }
            }
        }
        // Nothing to solve where the percentiles meet, for the contrast wand alone.
        assert_eq!(spread([-4.0, -4.0], [0.0, 0.0], Filter::Other, 1.0), None);
    }
}
