// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2011-2026  darktable developers (ported from src/iop/ashift.c,
// src/common/matrices.c and src/common/math.h)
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

//! Rotate and perspective's homography on the CPU (decision 125): darktable's
//! `_homography` (`src/iop/ashift.c:755-981`), with `mat3inv` (`src/common/matrices.c`),
//! `mat3mul` and `mat3mulv` (`src/common/math.h`), in f32. The homography and `mat3inv`
//! follow the order of arithmetic darktable's macOS arm64 build compiles them to, with its
//! fused multiply-adds and folded constants; `mat3mulv` its source's
//! (`docs/ports/ashift.md`, The homography, and Precision and special values).
//!
//! Its two users are rotate and perspective's operation, whose setup packs the inverse
//! and whose geometry maps regions and points by it, and its tool, whose automatic crop
//! fits the margins through it ([`crop()`], with darktable's Nelder–Mead, [`simplex`]),
//! moves the crop area through it ([`crop_adjust`]) and levels a line drawn on the photo
//! ([`straightening`]). The tool cannot depend on the operation's crate, so the maths
//! lives here (decision 65).
//!
//! Every function is generic over [`Real`], so the operation computes the matrices'
//! tangents through the same arithmetic with dual numbers; for `f32` it is darktable's.
//! The transcendental functions are the `libm` crate's, musl's maths, the same on every
//! platform, so the uniforms and the margins the tool writes are too.

use std::ops::{Add, Div, Mul, Neg, Sub};

mod crop;
mod nelder_mead;
mod params;
mod straighten;

pub use crop::{Fit, Margins, crop, crop_adjust};
pub use nelder_mead::simplex;
pub use params::{DEFAULT_F_LENGTH, MODES, Params, photo_lens};
pub use straighten::{LEAST_LINE, straightening};

/// A 3 × 3 matrix by rows, as darktable's `float[3][3]`.
pub type Matrix<T> = [[T; 3]; 3];

/// A number the homography is computed in: `f32`, or a dual number carrying its
/// tangents. Every operation of a dual's value is the `f32` one, so its value is the
/// `f32` homography's bit for bit.
pub trait Real:
    Copy
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
{
    /// A constant.
    fn of(value: f32) -> Self;
    /// Its value, which comparisons read.
    fn value(self) -> f32;
    /// `self · a + b` with one rounding, as a fused multiply-add.
    fn mul_add(self, a: Self, b: Self) -> Self;
    fn cos(self) -> Self;
    fn sin(self) -> Self;
    fn exp(self) -> Self;
    fn atan(self) -> Self;
    fn sqrt(self) -> Self;
}

impl Real for f32 {
    fn of(value: f32) -> Self {
        value
    }

    fn value(self) -> f32 {
        self
    }

    fn mul_add(self, a: Self, b: Self) -> Self {
        f32::mul_add(self, a, b)
    }

    fn cos(self) -> Self {
        libm::cosf(self)
    }

    fn sin(self) -> Self {
        libm::sinf(self)
    }

    fn exp(self) -> Self {
        libm::expf(self)
    }

    fn atan(self) -> Self {
        libm::atanf(self)
    }

    fn sqrt(self) -> Self {
        libm::sqrtf(self)
    }
}

/// What `_homography` takes besides the image's size: darktable's `dt_iop_ashift_data_t`
/// after `commit_params`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Correction<T> {
    /// The rotation about the centre, in degrees.
    pub rotation: T,
    pub lensshift_v: T,
    pub lensshift_h: T,
    pub shear: T,
    /// The focal length in 35 mm terms: 28 in the generic model, else the focal length
    /// times the crop factor.
    pub f_length_kb: T,
    /// The lens dependence, 0 to 100: 0 in the generic model.
    pub orthocorr: T,
    /// 1 in the generic model.
    pub aspect: T,
}

impl Correction<f32> {
    /// The correction with every value made a constant of `T`.
    pub fn lift<T: Real>(&self) -> Correction<T> {
        Correction {
            rotation: T::of(self.rotation),
            lensshift_v: T::of(self.lensshift_v),
            lensshift_h: T::of(self.lensshift_h),
            shear: T::of(self.shear),
            f_length_kb: T::of(self.f_length_kb),
            orthocorr: T::of(self.orthocorr),
            aspect: T::of(self.aspect),
        }
    }
}

/// darktable's `mat3mulv`: `m · v`, each component a sum of three products from 0, in
/// order.
pub fn mat3mulv<T: Real>(m: &Matrix<T>, v: [T; 3]) -> [T; 3] {
    m.map(|row| T::of(0.0) + row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
}

/// `a · b − c · d` with the first product fused, as darktable's build computes each of
/// `mat3inv`'s cofactors.
fn fused_difference<T: Real>(a: T, b: T, c: T, d: T) -> T {
    a.mul_add(b, -(c * d))
}

/// darktable's `mat3inv` as its macOS arm64 build computes it: the inverse by cofactors, each
/// `a · b − c · d` with `a · b` fused, the entry's sign folded into which product comes
/// first; `None` where the determinant is below 1e-7 in magnitude. The build divides 1
/// by the determinant in f32.
pub fn mat3inv<T: Real>(m: &Matrix<T>) -> Option<Matrix<T>> {
    let a = |y: usize, x: usize| m[y - 1][x - 1];
    let c11 = fused_difference(a(2, 2), a(3, 3), a(2, 3), a(3, 2));
    let c12 = fused_difference(a(1, 3), a(3, 2), a(1, 2), a(3, 3));
    let c13 = fused_difference(a(1, 2), a(2, 3), a(1, 3), a(2, 2));
    let det = c13.mul_add(a(3, 1), c11.mul_add(a(1, 1), c12 * a(2, 1)));
    if det.value().abs() < 1e-7 {
        return None;
    }
    let inv = T::of(1.0) / det;
    Some([
        [c11 * inv, c12 * inv, c13 * inv],
        [
            fused_difference(a(2, 3), a(3, 1), a(2, 1), a(3, 3)) * inv,
            fused_difference(a(1, 1), a(3, 3), a(1, 3), a(3, 1)) * inv,
            fused_difference(a(1, 3), a(2, 1), a(1, 1), a(2, 3)) * inv,
        ],
        [
            fused_difference(a(2, 1), a(3, 2), a(2, 2), a(3, 1)) * inv,
            fused_difference(a(1, 2), a(3, 1), a(1, 1), a(3, 2)) * inv,
            fused_difference(a(1, 1), a(2, 2), a(1, 2), a(2, 1)) * inv,
        ],
    ])
}

/// The identity matrix.
pub fn identity<T: Real>() -> Matrix<T> {
    let (one, zero) = (T::of(1.0), T::of(0.0));
    [[one, zero, zero], [zero, one, zero], [zero, zero, one]]
}

/// GLib's `CLAMP`: the upper bound for a value above it, else the lower for one below it.
fn clamp<T: Real>(x: T, low: f32, high: f32) -> T {
    if x.value() > high {
        T::of(high)
    } else if x.value() < low {
        T::of(low)
    } else {
        x
    }
}

/// `deg2radf`'s factor, `deg · π / 180`, as darktable's build folds it: π · (1 / 180),
/// each rounded to f32.
const DEG_TO_RAD: f32 = std::f32::consts::PI * (1.0 / 180.0);

/// `2 (fac − 1)` with `fac = 1 − orthocorr / 100`, as darktable's build folds it:
/// `orthocorr · −0.02`.
const LENS_DEPENDENCE: f32 = -0.02;

/// Step 3: the shear `[[1, s, 0], [s, 1, 0], [0, 0, 1]]` times `m`, the one product of
/// each entry fused onto the other term.
fn shear<T: Real>(s: T, m: &Matrix<T>) -> Matrix<T> {
    [
        std::array::from_fn(|j| m[1][j].mul_add(s, m[0][j])),
        std::array::from_fn(|j| m[0][j].mul_add(s, m[1][j])),
        m[2],
    ]
}

/// Steps 4 and 7: a lens shift's matrix times `m`, `e` being `exp(shift)`, `along` the
/// side the shift works along and `across` the other. The matrix is
/// `[[e, 0, 0], [p, q, c], [d, 0, 1]]` with `p = ½ (e − 1) along / across`,
/// `q = 2 e / (e + 1)`, `c = −½ (e − 1) along / (e + 1)` and `d = (e − 1) / across`. In
/// the middle row the build fuses `m₀₀ · p` onto `m₁₀ · q` in the first column and
/// `m₁ⱼ · q` onto `m₀ⱼ · p` in the others, then `m₂ⱼ · c` onto that.
fn lens_shift<T: Real>(e: T, along: T, across: T, m: &Matrix<T>) -> Matrix<T> {
    let one = T::of(1.0);
    let shifted = (e - one) * along;
    let p = shifted * T::of(0.5) / across;
    let q = (e + e) / (e + one);
    let c = shifted * T::of(-0.5) / (e + one);
    let d = (e - one) / across;
    let middle = |j: usize| {
        let pq = if j == 0 {
            m[0][j].mul_add(p, m[1][j] * q)
        } else {
            m[1][j].mul_add(q, m[0][j] * p)
        };
        m[2][j].mul_add(c, pq)
    };
    [
        m[0].map(|x| x * e),
        std::array::from_fn(middle),
        std::array::from_fn(|j| m[0][j].mul_add(d, m[2][j])),
    ]
}

/// Steps 5 and 8: a compression's matrix `[[1, 0, 0], [0, r, ½ side (1 − r)], [0, 0, 1]]`
/// times `m`.
fn compression<T: Real>(r: T, side: T, m: &Matrix<T>) -> Matrix<T> {
    let c = (T::of(1.0) - r) * (side * T::of(0.5));
    [
        m[0],
        std::array::from_fn(|j| m[2][j].mul_add(c, m[1][j] * r)),
        m[2],
    ]
}

/// A compression's factor as darktable's build computes it: `rad = fdb · (e − 1) / (e + 1)`
/// with `fdb = f / (14.4 + (along / across − 1) · 7.2)`, folded to
/// `(e − 1) f / ((7.2 along / across + 7.2) (e + 1))`; `α` its arctangent clamped to
/// ±1.5, `rt = sin(α / 2)`, and `max(0.1, rt² · dependence + 1)`, `dependence` being
/// [`LENS_DEPENDENCE`] times the lens dependence.
fn compression_factor<T: Real>(f_global: T, along: T, across: T, e: T, dependence: T) -> T {
    let one = T::of(1.0);
    let seven = T::of(7.2);
    let rad = (e - one) * f_global / ((along * seven / across + seven) * (e + one));
    let alpha = clamp(rad.atan(), -1.5, 1.5);
    let rt = (T::of(0.5) * alpha).sin();
    let r = (rt * rt).mul_add(dependence, one);
    // fmaxf(0.1, r).
    if r.value() < 0.1 { T::of(0.1) } else { r }
}

/// darktable's `_homography` forward (`ASHIFT_HOMOGRAPH_FORWARD`): the map from the input
/// stage, `width` × `height` at full resolution, to the output before the margins crop
/// it, in ten steps each multiplied on the left, in the order of darktable's macOS arm64 build,
/// which fuses each product into a sum where its source writes one, and folds constants
/// (`docs/ports/ashift.md`, Precision and special values).
pub fn homography<T: Real>(c: &Correction<T>, width: u32, height: u32) -> Matrix<T> {
    let (one, zero, half) = (T::of(1.0), T::of(0.0), T::of(0.5));
    let u = T::of(width as f32);
    let v = T::of(height as f32);

    let phi = c.rotation * T::of(DEG_TO_RAD);
    let cosi = phi.cos();
    let sini = phi.sin();
    let ascale = c.aspect.sqrt();

    let dependence = c.orthocorr * T::of(LENS_DEPENDENCE);
    let exppa_v = c.lensshift_v.exp();
    let r_v = compression_factor(c.f_length_kb, v, u, exppa_v, dependence);
    let exppa_h = c.lensshift_h.exp();
    let r_h = compression_factor(c.f_length_kb, u, v, exppa_h, dependence);

    // Steps 1 and 2: the swap to (y : x : 1), then the rotation about the centre, whose
    // offsets are `−½ v cos + ½ u sin + ½ v` and `−½ v sin − ½ u cos + ½ u`.
    let row0_offset = (-half * v).mul_add(cosi, (half * u).mul_add(sini, half * v));
    let row1_offset = (-half * v).mul_add(sini, -(half * u * cosi)) + half * u;
    let m = [
        [-sini, cosi, row0_offset],
        [cosi, sini, row1_offset],
        [zero, zero, one],
    ];
    let m = shear(c.shear, &m);
    // Steps 4 and 5: the vertical lens shift and the horizontal compression.
    let m = compression(r_v, u, &lens_shift(exppa_v, u, v, &m));
    // Step 6: back to (x : y : 1).
    let m = [m[1], m[0], m[2]];
    // Steps 7 and 8: the horizontal lens shift and the vertical compression.
    let m = compression(r_h, v, &lens_shift(exppa_h, v, u, &m));
    // Step 9: the aspect.
    let m = [
        m[0].map(|x| x * ascale),
        m[1].map(|x| x * (one / ascale)),
        m[2],
    ];

    // Step 10: the offset that makes the least corner coordinates 0, the corners visited
    // as darktable's loops do, with GLib's `MIN`, which takes the later of two equals,
    // each through `m` as the build's loop computes it: `m₀ x + (m₁ y + m₂)`, fused.
    let (mut umin, mut vmin) = (T::of(f32::MAX), T::of(f32::MAX));
    let last = |side: u32| side.saturating_sub(1) as f32;
    for y in [0.0, last(height)] {
        for x in [0.0, last(width)] {
            let (x, y) = (T::of(x), T::of(y));
            let p = m.map(|row| row[0].mul_add(x, row[1].mul_add(y, row[2])));
            let (pu, pv) = (p[0] / p[2], p[1] / p[2]);
            if pu.value() <= umin.value() {
                umin = pu;
            }
            if pv.value() <= vmin.value() {
                vmin = pv;
            }
        }
    }
    [
        std::array::from_fn(|j| (-umin).mul_add(m[2][j], m[0][j])),
        std::array::from_fn(|j| (-vmin).mul_add(m[2][j], m[1][j])),
        m[2],
    ]
}

/// darktable's `_homography` inverted (`ASHIFT_HOMOGRAPH_INVERTED`): the map from the
/// output back to the input, through `mat3inv`, the identity where that fails.
pub fn inverse_homography<T: Real>(c: &Correction<T>, width: u32, height: u32) -> Matrix<T> {
    mat3inv(&homography(c, width, height)).unwrap_or_else(identity)
}

/// A point `(x, y)` through `m`, divided by its w, as darktable's point maps do.
pub fn project(m: &Matrix<f32>, [x, y]: [f32; 2]) -> [f32; 2] {
    let p = mat3mulv(m, [x, y, 1.0]);
    [p[0] / p[2], p[1] / p[2]]
}

#[cfg(test)]
mod tests;
