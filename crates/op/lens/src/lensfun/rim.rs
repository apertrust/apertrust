// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2007 by Andrew Zabolotny (ported from libs/lensfun/mod-coord.cpp and
// libs/lensfun/mod-subpix.cpp)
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

//! Where distort mode's Newton inverses move a point, as lensfun decides it in double
//! (`docs/ports/lens-lensfun.md`, Built for distort mode). `ModifyCoord_UnDist_Poly3`,
//! `_Poly5`, `_PTLens` and `ModifyCoord_UnTCA_Poly3` move a point only where six Newton
//! steps bring the residual within `NEWTON_EPS` at a radius they keep, and the residual
//! depends on nothing but the point's radius `rd = sqrtf(x² + y²)` and the map's f32
//! terms. So lensfun's decision is a fixed function of `rd`'s bits, which this module
//! finds for every f32 radius up to the frame's: the radii where it changes, its
//! [`Edges`], each turned into the least squared radius `s = x² + y²` that reaches it, so
//! the kernel decides from `s`, rounded as lensfun rounds it, and not from its own f32
//! residual or the GPU's square root, which is not rounded correctly.
//!
//! Most radii need no search: below a radius where lensfun's first residual is within the
//! test, every point moves, and over a range where a bound on each step's residual
//! (Newton's method's quadratic convergence, with every rounding of lensfun's double
//! arithmetic bounded) reaches the test within six steps, every point moves too
//! ([`Inverse::converges_over`]). Every other f32 radius is tried, one by one, on as many
//! threads as the machine runs at once. The edges are kept for the last 24 searches, and a
//! plan the engine thread builds takes only those kept ([`Rim::kept`]), leaving each other
//! [`Search`] to a job (decision 179).

use std::sync::Arc;
#[cfg(test)]
use std::sync::{Mutex, MutexGuard, PoisonError};

use apertrust_lensfun::{CoordMap, Modifier, NEWTON_EPS, SubpixelMap, untca_poly3_radius};

use super::kept::Kept;

/// lensfun's last Newton step: at most six steps and seven residuals.
const NEWTON_STEPS: usize = 6;

/// The most f32 radii one inverse's search tries one by one: about four of f32's
/// binades, 1.1 to 1.2 s on one core of the Ryzen 7 8845HS in a release build, from a
/// radius of 1 on the GoPro Hero3+'s ptlens at 15 mm. Past it the kernel's own f32 test
/// decides, as it does for a radius past [`Edges::top`].
const MOST_TRIED: u64 = 1 << 25;

/// The fewest f32 radii a range holds before its bound is no longer tried, and its radii
/// are tried one by one.
const LEAST_BOUNDED: u32 = 1 << 12;

/// The f32 radii a thread tries at a time.
const PIECE: u32 = 1 << 16;

/// The largest radius TCA's inverse is decided up to, in lensfun's first coordinate
/// system: past it, where a projection sends a point eight times the frame's half-height
/// out, the kernel's f32 test decides.
const TCA_TOP: f32 = 16.0;

/// One of lensfun's Newton inverses with its f32 terms, as the callback holds them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Inverse {
    /// `ModifyCoord_UnDist_Poly3`: `1 / k1`.
    Poly3 {
        /// `1 / k1`, in f32.
        inv_k1: f32,
    },
    /// `ModifyCoord_UnDist_Poly5`.
    Poly5 {
        /// `k1`.
        k1: f32,
        /// `k2`.
        k2: f32,
    },
    /// `ModifyCoord_UnDist_PTLens`.
    PtLens {
        /// `a`.
        a: f32,
        /// `b`.
        b: f32,
        /// `c`.
        c: f32,
    },
    /// `ModifyCoord_UnTCA_Poly3` on one channel.
    Tca {
        /// `v`.
        v: f32,
        /// `c`.
        c: f32,
        /// `b`.
        b: f32,
    },
}

/// A polynomial's coefficients from the constant term up.
type Poly = [f64; 6];

/// Σ |cₖ| xᵏ, for x ≥ 0: the largest |p(u)| for |u| ≤ x can be.
fn sup_abs(p: &Poly, x: f64) -> f64 {
    p.iter().rev().fold(0.0, |sum, c| sum * x + c.abs())
}

/// p's derivative.
fn derivative(p: &Poly) -> Poly {
    let mut d = [0.0; 6];
    for k in 1..6 {
        d[k - 1] = k as f64 * p[k];
    }
    d
}

/// p's coefficients about `m`, the Taylor coefficients p⁽ʲ⁾(m) / j!.
fn about(p: &Poly, m: f64) -> Poly {
    let mut t = *p;
    // Repeated synthetic division by (u − m).
    for j in 0..6 {
        for k in (j..5).rev() {
            t[k] += m * t[k + 1];
        }
    }
    t
}

/// Bounds of |p| over [lo, hi]: the least it can be, from its value at the middle less
/// what its other Taylor terms can reach there (0 or less where p may vanish), and the
/// most, each with room for the rounding of this arithmetic.
fn bounds(p: &Poly, lo: f64, hi: f64) -> (f64, f64) {
    let (m, w) = ((lo + hi) / 2.0, (hi - lo) / 2.0);
    let t = about(p, m);
    let rest = sup_abs(&[0.0, t[1], t[2], t[3], t[4], t[5]], w);
    let slack = 1e-12 * sup_abs(p, lo.abs().max(hi.abs()));
    (t[0].abs() - rest - slack, t[0].abs() + rest + slack)
}

/// The rounding of one of lensfun's residuals or derivatives in double, at most, as a
/// fraction of the sum of its terms' magnitudes: each takes under ten operations of 2⁻⁵³.
const ROUNDING: f64 = 1.0 / (1u64 << 48) as f64;

/// An inverse's residual as lensfun's double arithmetic writes it, `f(ru) = P(ru) − Q`,
/// for bounds: `P`, the polynomial in `ru`; `Q`, `q · rd` within `beta` of it relatively
/// (poly3's `rd / k1` rounded to a float); and `g`, the derivative lensfun divides by,
/// whose coefficients it rounds to floats where `f′`'s are not.
struct Form {
    p: Poly,
    q: f64,
    beta: f64,
    g: Poly,
}

impl Inverse {
    /// The inverse a distort mode's coordinate map runs, if it is one.
    pub fn of_coordinates(map: &CoordMap) -> Option<Inverse> {
        match *map {
            CoordMap::UnDistPoly3 { inv_k1 } => Some(Inverse::Poly3 { inv_k1 }),
            CoordMap::UnDistPoly5 { k1, k2 } => Some(Inverse::Poly5 { k1, k2 }),
            CoordMap::UnDistPtLens { a, b, c } => Some(Inverse::PtLens { a, b, c }),
            _ => None,
        }
    }

    /// The inverses TCA's map runs on red and blue, if it is poly3's.
    pub fn of_tca(map: &SubpixelMap) -> Option<[Inverse; 2]> {
        match *map {
            SubpixelMap::UnTcaPoly3 {
                terms: [vr, vb, cr, cb, br, bb],
            } => Some([
                Inverse::Tca {
                    v: vr,
                    c: cr,
                    b: br,
                },
                Inverse::Tca {
                    v: vb,
                    c: cb,
                    b: bb,
                },
            ]),
            _ => None,
        }
    }

    /// Whether lensfun's inverse moves a point of radius `rd`, above 0: its Newton
    /// iteration in double converges within six steps to a radius it keeps, positive or
    /// zero for the distortion's, positive for TCA's, as `apertrust_lensfun`'s maps find
    /// it.
    pub fn moves(self, rd: f32) -> bool {
        let rd = f64::from(rd);
        match self {
            Inverse::Poly3 { inv_k1 } => CoordMap::UnDistPoly3 { inv_k1 }.undistorted_radius(rd),
            Inverse::Poly5 { k1, k2 } => CoordMap::UnDistPoly5 { k1, k2 }.undistorted_radius(rd),
            Inverse::PtLens { a, b, c } => {
                CoordMap::UnDistPtLens { a, b, c }.undistorted_radius(rd)
            }
            Inverse::Tca { v, c, b } => untca_poly3_radius(rd, v, c, b),
        }
        .is_some()
    }

    /// The residual's form for bounds, with the same values [`moves`](Self::moves) takes.
    fn form(self) -> Form {
        let wide = |v: f32| f64::from(v);
        match self {
            Inverse::Poly3 { inv_k1 } => {
                let inv = wide(inv_k1);
                let a = wide(((1.0 - 1.0 / inv) * inv) as f32);
                Form {
                    p: [0.0, a, 0.0, 1.0, 0.0, 0.0],
                    q: inv,
                    // The product in double, then rounded to a float.
                    beta: 1.0 / f64::from(1u32 << 24) + 1.0 / (1u64 << 52) as f64,
                    g: [a, 0.0, 3.0, 0.0, 0.0, 0.0],
                }
            }
            Inverse::Poly5 { k1, k2 } => Form {
                p: [0.0, 1.0, 0.0, wide(k1), 0.0, wide(k2)],
                q: 1.0,
                beta: 0.0,
                g: [1.0, 0.0, wide(3.0 * k1), 0.0, wide(5.0 * k2), 0.0],
            },
            Inverse::PtLens { a, b, c } => {
                let d = wide((1.0 - wide(a) - wide(b) - wide(c)) as f32);
                Form {
                    p: [0.0, d, wide(c), wide(b), wide(a), 0.0],
                    q: 1.0,
                    beta: 0.0,
                    g: [d, wide(2.0 * c), wide(3.0 * b), wide(4.0 * a), 0.0, 0.0],
                }
            }
            Inverse::Tca { v, c, b } => Form {
                p: [0.0, wide(v), wide(c), wide(b), 0.0, 0.0],
                q: 1.0,
                beta: 0.0,
                g: [wide(v), wide(2.0 * c), wide(3.0 * b), 0.0, 0.0, 0.0],
            },
        }
    }

    /// Whether lensfun's inverse moves every point whose radius lies in [lo, hi], lo above
    /// 0, by a bound on its iteration (a Newton–Kantorovich argument): the first residual
    /// is at most `ρ₀`; over the radii the iteration can reach, the derivative it divides
    /// by is at least `D₁` and the residual's second derivative at most `D₂`, so a step
    /// moves the radius at most `ρ / D₁` and leaves a residual of at most `D₂ / 2` times
    /// that squared, plus what the derivative's rounded terms and the rounding of
    /// lensfun's double arithmetic add. Where the bound falls within the test within six
    /// steps, the iteration stops there or before, at a radius above 0, which it keeps.
    /// False where the bound cannot show it, which says nothing of lensfun's decision.
    pub fn converges_over(self, lo: f32, hi: f32) -> bool {
        let form = self.form();
        let (lo, hi) = (f64::from(lo), f64::from(hi));
        let mut c = form.p;
        c[1] -= form.q;
        let d1 = derivative(&form.p);
        let d2 = derivative(&d1);
        let mut gamma = form.g;
        for (g, d) in gamma.iter_mut().zip(d1) {
            *g -= d;
        }
        let g_abs = form.g;
        let error = |x: f64| ROUNDING * (sup_abs(&form.p, x) + form.q.abs() * hi * 2.0);
        let rho0 = sup_abs(&c, hi) + form.beta * form.q.abs() * hi + error(hi);
        let limit = NEWTON_EPS * (1.0 - 1e-6);
        if rho0 < limit {
            return true;
        }
        let mut reach = 0.0f64;
        for _ in 0..8 {
            let (u_lo, u_hi) = (lo - reach, hi + reach);
            if u_lo <= 0.0 {
                return false;
            }
            let x = u_hi;
            let (least_g, _) = bounds(&form.g, u_lo, u_hi);
            let (_, most_d2) = bounds(&d2, u_lo, u_hi);
            let (_, most_d1) = bounds(&d1, u_lo, u_hi);
            let e_g = ROUNDING * sup_abs(&g_abs, x);
            let least = least_g - e_g;
            if least <= 0.0 {
                return false;
            }
            let linear = (sup_abs(&gamma, x) + e_g) / least * (1.0 + 1e-9) + 1e-15;
            // The rounding of the radius itself after a step, times the slope.
            let moved_radius = most_d1 * x * 2.0 / (1u64 << 53) as f64;
            let mut rho = rho0;
            let mut moved = 0.0;
            let mut converged = false;
            for _ in 0..NEWTON_STEPS {
                let h = rho / least * (1.0 + 1e-12);
                moved += h;
                rho = most_d2 / 2.0 * h * h + rho * linear + 2.0 * error(x) + moved_radius;
                rho *= 1.0 + 1e-12;
                if rho < limit {
                    converged = true;
                    break;
                }
            }
            if !converged {
                return false;
            }
            if moved <= reach {
                return true;
            }
            reach = moved * 2.0;
        }
        false
    }

    /// The largest power of two up to `top` below which lensfun's first residual is within
    /// the test for every radius, so every point there moves, by as little as rounding
    /// allows: a bound on the residual at `ru = rd` that grows with the radius. None where
    /// even 2⁻¹⁰⁰ is too large.
    fn floor(self, top: f32) -> Option<f32> {
        let form = self.form();
        let mut c = form.p;
        c[1] -= form.q;
        let limit = NEWTON_EPS * (1.0 - 1e-6);
        let mut r = 2.0f32.powi(top.log2().ceil() as i32);
        while r >= 2.0f32.powi(-100) {
            let x = f64::from(r);
            let error = ROUNDING * (sup_abs(&form.p, x) + form.q.abs() * x * 2.0);
            if sup_abs(&c, x) + form.beta * form.q.abs() * x + error < limit {
                return Some(r.min(top));
            }
            r /= 2.0;
        }
        None
    }
}

/// Where an inverse's decision changes, over the squared radii up to [`top`](Self::top):
/// a point whose `s = x² + y²`, rounded to f32 after each square as lensfun rounds it, is
/// at most `top` moves where an even number of the `thresholds` are at most `s`, and stays
/// where an odd number are.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Edges {
    /// The largest squared radius decided; past it, the kernel's f32 test decides.
    pub top: f32,
    /// The least squared radius of each run of radii with the other decision, in order.
    pub thresholds: Vec<f32>,
}

impl Edges {
    /// Whether a point of squared radius `s` moves, as the kernel decides it from these
    /// edges: `None` past [`top`](Self::top), where its f32 test decides.
    pub fn decides(&self, s: f32) -> Option<bool> {
        (s <= self.top).then(|| self.thresholds.partition_point(|&t| t <= s) % 2 == 0)
    }
}

/// The least f32 `s` whose square root, rounded correctly, is at least `rd`.
fn least_square(rd: f32) -> f32 {
    let mut s = (f64::from(rd) * f64::from(rd)) as f32;
    while s.sqrt() < rd {
        s = s.next_up();
    }
    while s > 0.0 && s.next_down().sqrt() >= rd {
        s = s.next_down();
    }
    s
}

/// The largest f32 `s` whose square root, rounded correctly, is at most `rd`.
fn most_square(rd: f32) -> f32 {
    let mut s = (f64::from(rd) * f64::from(rd)) as f32;
    while s.sqrt() > rd {
        s = s.next_down();
    }
    while s.next_up().sqrt() <= rd {
        s = s.next_up();
    }
    s
}

/// A run of f32 radii by their bits, from `lo` to `hi` inclusive, and what is known of
/// it: every point moves, or its radii to try one by one.
#[derive(Clone, Copy)]
struct Run {
    lo: u32,
    hi: u32,
    bounded: bool,
}

/// The runs of [lo, hi], by their bits, whose points the bound shows all move, and the
/// rest, in order: halved until the bound holds or a run is down to [`LEAST_BOUNDED`]
/// radii.
fn runs(inverse: Inverse, lo: u32, hi: u32, into: &mut Vec<Run>) {
    if inverse.converges_over(f32::from_bits(lo), f32::from_bits(hi)) {
        into.push(Run {
            lo,
            hi,
            bounded: true,
        });
    } else if hi - lo < LEAST_BOUNDED {
        into.push(Run {
            lo,
            hi,
            bounded: false,
        });
    } else {
        let mid = lo + (hi - lo) / 2;
        runs(inverse, lo, mid, into);
        runs(inverse, mid + 1, hi, into);
    }
}

/// The decisions over the radii of [lo, hi] by their bits: the first one, and the bits
/// of each radius where it changes.
fn tried(inverse: Inverse, lo: u32, hi: u32) -> (bool, Vec<u32>) {
    let first = inverse.moves(f32::from_bits(lo));
    let mut last = first;
    let mut changes = Vec::new();
    for bits in lo + 1..=hi {
        let moves = inverse.moves(f32::from_bits(bits));
        if moves != last {
            changes.push(bits);
            last = moves;
        }
    }
    (first, changes)
}

/// The radii, by their bits, where `inverse`'s decision changes from the one before, over
/// every radius above 0 up to `top`; `None` where more than 2²⁵ are to be tried
/// one by one.
pub fn radii(inverse: Inverse, top: f32) -> Option<Vec<u32>> {
    let floor = inverse.floor(top)?;
    let mut all = Vec::new();
    if floor < top {
        // Binade by binade above the floor, so each run's bound is taken over radii
        // within a factor of two.
        let mut lo = floor.to_bits() + 1;
        let end = top.to_bits();
        while lo <= end {
            let next = (f32::from_bits(lo) * 2.0).to_bits().min(end + 1);
            runs(inverse, lo, next - 1, &mut all);
            lo = next;
        }
    }
    let mut pieces = Vec::new();
    for (at, run) in all.iter().enumerate() {
        if run.bounded {
            continue;
        }
        let mut lo = run.lo;
        while lo <= run.hi {
            let hi = run.hi.min(lo.saturating_add(PIECE - 1));
            pieces.push((at, lo, hi));
            lo = hi + 1;
        }
    }
    let count: u64 = pieces
        .iter()
        .map(|&(_, lo, hi)| u64::from(hi - lo) + 1)
        .sum();
    if count > MOST_TRIED {
        return None;
    }
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let chunk = pieces.len().div_ceil(threads).max(1);
    let results: Vec<(bool, Vec<u32>)> = std::thread::scope(|scope| {
        let handles: Vec<_> = pieces
            .chunks(chunk)
            .map(|chunk| {
                scope.spawn(move || {
                    (chunk.iter())
                        .map(|&(_, lo, hi)| tried(inverse, lo, hi))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("a search's thread"))
            .collect()
    });
    let mut changes = Vec::new();
    let mut last = true;
    let mut piece = 0;
    for (at, run) in all.iter().enumerate() {
        if run.bounded {
            if !last {
                changes.push(run.lo);
                last = true;
            }
            continue;
        }
        while piece < pieces.len() && pieces[piece].0 == at {
            let (first, within) = &results[piece];
            if *first != last {
                changes.push(pieces[piece].1);
            }
            changes.extend_from_slice(within);
            last = if within.len() % 2 == 0 {
                *first
            } else {
                !*first
            };
            piece += 1;
        }
    }
    Some(changes)
}

/// How many searches, each an inverse to a top, are kept: the viewport's three and an
/// export's beside it, each at a few frame sizes, with room, so neither pushes out the
/// other's (decision 179).
const SEARCHES_KEPT: usize = 24;

/// What the searches found, by inverse and top's bits, for every caller.
static EDGES: Kept<(Inverse, u32), Option<Arc<Edges>>> = Kept::holding(SEARCHES_KEPT);

/// Each search run, by inverse and top's bits, for the tests that count them.
#[cfg(test)]
static SEARCHED: Mutex<Vec<(Inverse, u32)>> = Mutex::new(Vec::new());

/// How many times the search of `inverse` to `top` has run.
#[cfg(test)]
pub(crate) fn searched(inverse: Inverse, top: f32) -> usize {
    let key = (inverse, top.to_bits());
    searches_run().iter().filter(|run| **run == key).count()
}

/// [`SEARCHED`], held.
#[cfg(test)]
fn searches_run() -> MutexGuard<'static, Vec<(Inverse, u32)>> {
    SEARCHED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `inverse`'s [`Edges`] up to the radius `top`, searched now or kept, the latest kept
/// for each of the last 24 searches (`SEARCHES_KEPT`); `None` where too many radii are to
/// be tried ([`radii`]).
pub fn edges(inverse: Inverse, top: f32) -> Option<Arc<Edges>> {
    EDGES.get((inverse, top.to_bits()), |&(inverse, top)| {
        #[cfg(test)]
        searches_run().push((inverse, top));
        let top = f32::from_bits(top);
        let changes = radii(inverse, top)?;
        let mut thresholds: Vec<f32> = Vec::with_capacity(changes.len());
        for bits in changes {
            let s = least_square(f32::from_bits(bits));
            // Radii no squared radius reaches between two changes cancel out.
            if thresholds.last() == Some(&s) {
                thresholds.pop();
            } else {
                thresholds.push(s);
            }
        }
        Some(Arc::new(Edges {
            top: most_square(top),
            thresholds,
        }))
    })
}

/// What a search of `inverse` to `top` found, where one is kept, searching nothing:
/// `Some(None)` where too many radii were to be tried; `None` where none is kept.
pub fn kept(inverse: Inverse, top: f32) -> Option<Option<Arc<Edges>>> {
    EDGES.take(&(inverse, top.to_bits()))
}

/// One search of distort mode's decisions: an inverse's, up to the radius `top`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Search {
    pub inverse: Inverse,
    pub top: f32,
}

impl Search {
    /// Its [`Edges`], searched now or kept ([`edges`]).
    pub fn run(self) -> Option<Arc<Edges>> {
        edges(self.inverse, self.top)
    }

    /// The bytes that name it, a setup work's key (decision 179): the inverse's kind, its
    /// f32 terms and the top, little-endian.
    pub fn key(self) -> Vec<u8> {
        let (kind, terms): (u8, &[f32]) = match &self.inverse {
            Inverse::Poly3 { inv_k1 } => (0, std::slice::from_ref(inv_k1)),
            Inverse::Poly5 { k1, k2 } => (1, &[*k1, *k2]),
            Inverse::PtLens { a, b, c } => (2, &[*a, *b, *c]),
            Inverse::Tca { v, c, b } => (3, &[*v, *c, *b]),
        };
        let mut key = vec![kind];
        for term in terms.iter().chain([&self.top]) {
            key.extend_from_slice(&term.to_le_bytes());
        }
        key
    }

    /// The search `key` names ([`Self::key`]); `None` for bytes no search gives.
    pub fn of_key(key: &[u8]) -> Option<Search> {
        let (&kind, rest) = key.split_first()?;
        let (floats, []) = rest.as_chunks::<4>() else {
            return None;
        };
        let floats: Vec<f32> = floats
            .iter()
            .map(|bytes| f32::from_le_bytes(*bytes))
            .collect();
        let (inverse, top) = match (kind, &floats[..]) {
            (0, &[inv_k1, top]) => (Inverse::Poly3 { inv_k1 }, top),
            (1, &[k1, k2, top]) => (Inverse::Poly5 { k1, k2 }, top),
            (2, &[a, b, c, top]) => (Inverse::PtLens { a, b, c }, top),
            (3, &[v, c, b, top]) => (Inverse::Tca { v, c, b }, top),
            _ => return None,
        };
        Some(Search { inverse, top })
    }
}

/// `r` rounded up to an eighth of its binade, so a frame's radius a pixel more or less
/// keeps its search.
fn eighths(r: f32) -> f32 {
    let step = 2.0f32.powi(r.log2().floor() as i32) / 8.0;
    (r / step).ceil() * step
}

/// A point of lensfun's first coordinate system for pixel (x, y), as lensfun computes it.
fn normalized(modifier: &Modifier, x: f64, y: f64) -> [f32; 2] {
    [
        (x * modifier.norm_scale - modifier.center_x) as f32,
        (y * modifier.norm_scale - modifier.center_y) as f32,
    ]
}

/// lensfun's radius of a point, `sqrtf(x² + y²)`.
fn radius([x, y]: [f32; 2]) -> f32 {
    (x * x + y * y).sqrt()
}

/// The pixels whose positions bound the frame's radii: the frame's border, a pixel
/// outside the outer pixels, every pixel along it, and a grid of 65 × 65 inside it.
fn border_and_grid(modifier: &Modifier) -> Vec<[f64; 2]> {
    let (w, h) = (
        f64::from(modifier.width) + 1.0,
        f64::from(modifier.height) + 1.0,
    );
    let mut points = Vec::new();
    let across = modifier.width + 3;
    let down = modifier.height + 3;
    for i in 0..across {
        let x = f64::from(i) - 1.0;
        points.extend([[x, -1.0], [x, h]]);
    }
    for j in 0..down {
        let y = f64::from(j) - 1.0;
        points.extend([[-1.0, y], [w, y]]);
    }
    for j in 0..=64 {
        for i in 0..=64 {
            points.push([w * f64::from(i) / 64.0, h * f64::from(j) / 64.0]);
        }
    }
    points
}

/// The decisions distort mode's inverses take for one modifier, each where the
/// modifier has it: the distortion's, then TCA's on red and on blue.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rim {
    /// The distortion's, red's and blue's [`Edges`], `None` where the inverse is not
    /// there or too many radii are to be tried.
    pub edges: [Option<Arc<Edges>>; 3],
}

impl Rim {
    /// The decisions of `modifier`'s Newton inverses, each searched now or kept
    /// ([`Rim::searches`]).
    pub fn of(modifier: &Modifier) -> Rim {
        Rim {
            edges: Rim::searches(modifier).map(|search| search.and_then(Search::run)),
        }
    }

    /// The decisions of `modifier`'s Newton inverses kept, searching nothing, as a plan the
    /// engine thread builds takes them (decision 179), and the searches of those with none
    /// kept, whose edges are `None` meanwhile: the f32 test decides there, as
    /// `Rim::default()`'s does.
    pub fn kept(modifier: &Modifier) -> (Rim, Vec<Search>) {
        let mut missing = Vec::new();
        let edges = Rim::searches(modifier).map(|search| {
            let search = search?;
            kept(search.inverse, search.top).unwrap_or_else(|| {
                missing.push(search);
                None
            })
        });
        (Rim { edges }, missing)
    }

    /// The searches of `modifier`'s Newton inverses, where it has each: the distortion's up
    /// to the frame's largest radius, a pixel past its outer pixels, and TCA's on red and
    /// blue up to a sixteenth more than the largest radius its inverse meets on the frame's
    /// border and a grid inside it, at most 16, each rounded up to an eighth of its binade.
    pub fn searches(modifier: &Modifier) -> [Option<Search>; 3] {
        let mut searches = [None; 3];
        let distortion = (modifier.coord_maps().iter())
            .find_map(|callback| Inverse::of_coordinates(&callback.map));
        if let Some(inverse) = distortion {
            let (w, h) = (
                f64::from(modifier.width) + 1.0,
                f64::from(modifier.height) + 1.0,
            );
            let corners = [[-1.0, -1.0], [w, -1.0], [-1.0, h], [w, h]];
            let top = corners
                .iter()
                .map(|&[x, y]| radius(normalized(modifier, x, y)))
                .fold(0.0f32, f32::max);
            searches[0] = Some(Search {
                inverse,
                top: eighths(top),
            });
        }
        let tca =
            (modifier.subpixel_maps().iter()).find_map(|callback| Inverse::of_tca(&callback.map));
        if let Some([red, blue]) = tca {
            let mut top = 0.0f32;
            for [x, y] in border_and_grid(modifier) {
                let mut point = normalized(modifier, x, y);
                for callback in modifier.coord_maps() {
                    point = callback.map.apply(point);
                }
                let r = radius(point);
                if r.is_finite() {
                    top = top.max(r);
                }
            }
            let top = eighths((top * (1.0 + 1.0 / 16.0)).min(TCA_TOP));
            searches[1] = Some(Search { inverse: red, top });
            searches[2] = Some(Search { inverse: blue, top });
        }
        searches
    }

    /// The table's two rows for these decisions: how many thresholds each holds, then a
    /// 0 the kernel's arithmetic reads as an opaque zero; and the largest squared radius
    /// each decides, 0 where it decides none, since a point the inverse moves has a
    /// squared radius above 0, then 0.
    pub fn rows(&self) -> [[f32; 4]; 2] {
        let mut counts = [0.0; 4];
        let mut tops = [0.0; 4];
        for (at, edges) in self.edges.iter().enumerate() {
            if let Some(edges) = edges {
                counts[at] = edges.thresholds.len() as f32;
                tops[at] = edges.top;
            }
        }
        [counts, tops]
    }

    /// Every threshold, the distortion's, then red's, then blue's.
    pub fn thresholds(&self) -> impl Iterator<Item = f32> + '_ {
        self.edges
            .iter()
            .flatten()
            .flat_map(|edges| edges.thresholds.iter().copied())
    }
}

#[cfg(test)]
mod tests;
