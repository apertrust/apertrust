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

//! The gradient check's finite differences: which renders one parameter's take, and
//! how their losses make its derivative.

use anyhow::{Result, bail};

use crate::cases::Case;
use crate::ports;

/// One render of a parameter's finite differences: the parameter moved by `steps`
/// times the step, its loss weighted by `weight`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Probe {
    pub steps: f32,
    pub weight: f64,
}

const fn probe(steps: f32, weight: f64) -> Probe {
    Probe { steps, weight }
}

/// Central: the parameter a step either side.
const CENTRAL: [Probe; 2] = [probe(1.0, 1.0), probe(-1.0, -1.0)];
/// One-sided above a lower bound, to second order as the central ones.
const ABOVE: [Probe; 3] = [probe(0.0, -3.0), probe(1.0, 4.0), probe(2.0, -1.0)];
/// One-sided below an upper bound, to second order as the central ones.
const BELOW: [Probe; 3] = [probe(0.0, 3.0), probe(-1.0, -4.0), probe(-2.0, 1.0)];

/// The renders gradient parameter `index` of `case` takes: central where a step either
/// side stays in the parameter's range (`ports::perturbed_in_range`), and at a bound
/// one-sided into it, so that no render takes a value the operation's setup refuses.
pub fn probes(case: &Case, index: usize, step: f32) -> Result<&'static [Probe]> {
    let inside = |steps: f32| ports::perturbed_in_range(case, index, steps * step);
    Ok(if inside(1.0)? && inside(-1.0)? {
        &CENTRAL
    } else if inside(1.0)? && inside(2.0)? {
        &ABOVE
    } else if inside(-1.0)? && inside(-2.0)? {
        &BELOW
    } else {
        bail!(
            "{}: gradient parameter {index} has no room in its range for a step of {step}",
            case.name
        )
    })
}

/// The derivative per pixel from each probe's weight and its render's per-pixel loss.
/// Central, the difference of the two losses over twice the step.
pub fn derivative(losses: &[(f64, Vec<f64>)], step: f32) -> Vec<f64> {
    let pixels = losses.first().map_or(0, |(_, loss)| loss.len());
    let mut sum = vec![0.0; pixels];
    for (weight, loss) in losses {
        for (total, value) in sum.iter_mut().zip(loss) {
            *total += weight * value;
        }
    }
    let twice = 2.0 * f64::from(step);
    sum.into_iter().map(|total| total / twice).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases;

    fn derivative_of(probes: &[Probe], f: impl Fn(f64) -> f64, x: f64, step: f32) -> f64 {
        let losses: Vec<_> = probes
            .iter()
            .map(|p| (p.weight, vec![f(x + f64::from(p.steps * step))]))
            .collect();
        derivative(&losses, step)[0]
    }

    #[test]
    fn every_probe_set_is_exact_for_a_quadratic() {
        let f = |x: f64| 3.0 * x * x - 2.0 * x + 1.0;
        for probes in [&CENTRAL[..], &ABOVE, &BELOW] {
            let d = derivative_of(probes, f, 0.5, 1e-3);
            assert!((d - 1.0).abs() < 1e-9, "{probes:?}: {d}");
        }
    }

    #[test]
    fn central_differences_are_the_losses_difference() {
        let (plus, minus) = (vec![0.3, -1.25, 7.0], vec![0.1, -1.0, 7.0]);
        let step = 1e-3;
        let expected: Vec<f64> = plus
            .iter()
            .zip(&minus)
            .map(|(p, m)| (p - m) / (2.0 * f64::from(step)))
            .collect();
        let losses = [(1.0, plus), (-1.0, minus)];
        assert_eq!(derivative(&losses, step), expected);
    }

    #[test]
    fn a_black_point_at_0_steps_only_above_it() {
        // rgblevels-average's black is 0, the lowest darktable's levels allow.
        let case = cases::find("rgblevels-average").unwrap();
        assert_eq!(probes(case, 0, 1e-3).unwrap(), &ABOVE);
        assert_eq!(probes(case, 1, 1e-3).unwrap(), &CENTRAL);
        // rgblevels's black is above 0 by more than a step.
        let case = cases::find("rgblevels").unwrap();
        assert_eq!(probes(case, 0, 1e-3).unwrap(), &CENTRAL);
    }
}
