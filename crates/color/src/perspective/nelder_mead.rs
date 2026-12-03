// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2016-2020  darktable developers (ported from src/iop/ashift_nmsimplex.c)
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
//
// darktable's `ashift_nmsimplex.c` is Michael F. Hutt's Nelder-Mead simplex, under this
// notice, which this port keeps:
//
// Copyright (c) 1997-2011 <Michael F. Hutt>
//
// Permission is hereby granted, free of charge, to any person obtaining
// a copy of this software and associated documentation files (the
// "Software"), to deal in the Software without restriction, including
// without limitation the rights to use, copy, modify, merge, publish,
// distribute, sublicense, and/or sell copies of the Software, and to
// permit persons to whom the Software is furnished to do so, subject to
// the following conditions:
//
// The above copyright notice and this permission notice shall be
// included in all copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
// EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
// MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
// NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE
// LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
// OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION
// WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

//! darktable's Nelder–Mead simplex (`ashift_nmsimplex.c:80-414`), in f64 with darktable's
//! coefficients (`ashift.c:83-85`) and its quirks kept, so a fit stops where darktable's
//! does: the constraint applied to the initial simplex's last vertex alone, and a shrink
//! that evaluates again only the worst and second worst vertices
//! (`docs/ports/ashift.md`, The automatic crop).

/// The reflection coefficient, darktable's `NMS_ALPHA`.
const ALPHA: f64 = 1.0;
/// The contraction coefficient, `NMS_BETA`.
const BETA: f64 = 0.5;
/// The expansion coefficient, `NMS_GAMMA`.
const GAMMA: f64 = 2.0;

/// Minimises `objective` from `start`, which it leaves at the best vertex found, as
/// darktable's `simplex` does: `scale` sizes the initial simplex, `constrain` keeps a
/// vertex inside the parameters' domain, and the fit stops once the standard deviation of
/// the vertices' values falls under `epsilon`. Returns the iterations used, from 1, or
/// `max_iterations + 1` where it never converged.
pub fn simplex(
    objective: impl Fn(&[f64]) -> f64,
    start: &mut [f64],
    epsilon: f64,
    scale: f64,
    max_iterations: usize,
    constrain: impl Fn(&mut [f64]),
) -> usize {
    let n = start.len();
    let nf = n as f64;
    // The initial simplex, one vertex the start, each other moved `along` its own axis
    // and `across` the others.
    let along = scale * (libm::sqrt(nf + 1.0) - 1.0 + nf) / (nf * libm::sqrt(2.0));
    let across = scale * (libm::sqrt(nf + 1.0) - 1.0) / (nf * libm::sqrt(2.0));
    let mut v: Vec<Vec<f64>> = (0..=n)
        .map(|i| {
            (0..n)
                .map(|j| match i {
                    0 => start[j],
                    _ if i - 1 == j => along + start[j],
                    _ => across + start[j],
                })
                .collect()
        })
        .collect();
    // darktable's loop leaves its index at n, so only the last vertex is constrained.
    constrain(&mut v[n]);
    let mut f: Vec<f64> = v.iter().map(|vertex| objective(vertex)).collect();

    let mut iteration = 1;
    while iteration <= max_iterations {
        // The largest value, the smallest, and the second largest.
        let mut vg = 0;
        for j in 0..=n {
            if f[j] > f[vg] {
                vg = j;
            }
        }
        let mut vs = 0;
        for j in 0..=n {
            if f[j] < f[vs] {
                vs = j;
            }
        }
        let mut vh = vs;
        for j in 0..=n {
            if f[j] > f[vh] && f[j] < f[vg] {
                vh = j;
            }
        }

        // The centroid of every vertex but the worst.
        let vm: Vec<f64> = (0..n)
            .map(|j| {
                let mut cent = 0.0;
                for (m, vertex) in v.iter().enumerate() {
                    if m != vg {
                        cent += vertex[j];
                    }
                }
                cent / nf
            })
            .collect();

        // Reflect the worst vertex.
        let mut vr: Vec<f64> = (0..n).map(|j| vm[j] + ALPHA * (vm[j] - v[vg][j])).collect();
        constrain(&mut vr);
        let fr = objective(&vr);

        if fr < f[vh] && fr >= f[vs] {
            v[vg].copy_from_slice(&vr);
            f[vg] = fr;
        }

        // A step further in that direction.
        if fr < f[vs] {
            let mut ve: Vec<f64> = (0..n).map(|j| vm[j] + GAMMA * (vr[j] - vm[j])).collect();
            constrain(&mut ve);
            let fe = objective(&ve);
            if fe < fr {
                v[vg].copy_from_slice(&ve);
                f[vg] = fe;
            } else {
                v[vg].copy_from_slice(&vr);
                f[vg] = fr;
            }
        }

        // A contraction, outside or inside, else a shrink towards the best vertex.
        if fr >= f[vh] {
            let mut vc: Vec<f64> = if fr < f[vg] && fr >= f[vh] {
                (0..n).map(|j| vm[j] + BETA * (vr[j] - vm[j])).collect()
            } else {
                (0..n).map(|j| vm[j] - BETA * (vm[j] - v[vg][j])).collect()
            };
            constrain(&mut vc);
            let fc = objective(&vc);
            if fc < f[vg] {
                v[vg].copy_from_slice(&vc);
                f[vg] = fc;
            } else {
                let best = v[vs].clone();
                for (row, vertex) in v.iter_mut().enumerate() {
                    if row != vs {
                        for (x, b) in vertex.iter_mut().zip(&best) {
                            *x = b + (*x - b) / 2.0;
                        }
                    }
                }
                constrain(&mut v[vg]);
                f[vg] = objective(&v[vg]);
                constrain(&mut v[vh]);
                f[vh] = objective(&v[vh]);
            }
        }

        // Converged once the values' standard deviation falls under epsilon.
        let mut sum = 0.0;
        for value in &f {
            sum += value;
        }
        let average = sum / (nf + 1.0);
        let mut s = 0.0;
        for value in &f {
            s += libm::pow(value - average, 2.0) / nf;
        }
        if libm::sqrt(s) < epsilon {
            break;
        }
        iteration += 1;
    }

    let mut vs = 0;
    for j in 0..=n {
        if f[j] < f[vs] {
            vs = j;
        }
    }
    start.copy_from_slice(&v[vs]);
    iteration
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bowl at (1, −2) converges there, well within its epsilon's reach.
    #[test]
    fn it_finds_a_bowl_s_minimum() {
        let mut start = [0.0, 0.0];
        let bowl = |p: &[f64]| (p[0] - 1.0).powi(2) + (p[1] + 2.0).powi(2);
        let used = simplex(bowl, &mut start, 1e-12, 0.5, 1000, |_| {});
        assert!(used <= 1000, "{used}");
        assert!((start[0] - 1.0).abs() < 1e-5, "{start:?}");
        assert!((start[1] + 2.0).abs() < 1e-5, "{start:?}");
    }

    /// Never converging, it reports one iteration more than it may take, as darktable's
    /// loop leaves its counter, which `do_crop` reads as a failure.
    #[test]
    fn without_converging_it_reports_one_past_its_limit() {
        let mut start = [0.0];
        let used = simplex(|p| -p[0], &mut start, 0.0, 0.5, 7, |_| {});
        assert_eq!(used, 8);
    }

    /// Rosenbrock's function in the counts darktable's comment gives for doubles: 63
    /// iterations, the comment's `fe < fr` rule, from (−1.2, 1) at scale 1, ε 1e-8.
    #[test]
    fn rosenbrock_s_valley_is_followed_to_its_end() {
        let mut start = [-1.2, 1.0];
        let rosenbrock = |p: &[f64]| 100.0 * (p[1] - p[0] * p[0]).powi(2) + (1.0 - p[0]).powi(2);
        let used = simplex(rosenbrock, &mut start, 1e-8, 1.0, 1000, |_| {});
        assert!(used < 1000, "{used}");
        assert!((start[0] - 1.0).abs() < 1e-2, "{start:?}");
        assert!((start[1] - 1.0).abs() < 1e-2, "{start:?}");
    }

    /// Only the initial simplex's last vertex is constrained, darktable's loop index left
    /// at n: a constraint that would move the first vertex leaves it where it is.
    #[test]
    fn the_constraint_takes_the_initial_simplex_s_last_vertex_alone() {
        let seen = std::cell::RefCell::new(Vec::new());
        let mut start = [-1.0, -1.0];
        simplex(
            |p| {
                seen.borrow_mut().push(p.to_vec());
                p[0] * p[0] + p[1] * p[1]
            },
            &mut start,
            f64::INFINITY,
            0.5,
            10,
            |p| p.iter_mut().for_each(|x| *x = x.abs()),
        );
        let seen = seen.borrow();
        // The start, unconstrained; the second vertex, unconstrained; the third, made
        // non-negative.
        assert_eq!(seen[0], [-1.0, -1.0]);
        assert!(seen[1][0] < 0.0 && seen[1][1] < 0.0, "{:?}", seen[1]);
        assert!(seen[2].iter().all(|x| *x >= 0.0), "{:?}", seen[2]);
    }
}
