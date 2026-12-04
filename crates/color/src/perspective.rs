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
//! `mat3mul` and `mat3mulv` (`src/common/math.h`), in f32 and darktable's order of
//! arithmetic (`docs/ports/ashift.md`, The homography).
//!
//! Its two users are rotate and perspective's operation, whose setup packs the inverse
//! and whose geometry maps regions and points by it, and its tool, whose automatic crop
//! fits the margins through it (planned). The tool cannot depend on the operation's
//! crate, so the maths lives here (decision 65).
//!
//! Every function is generic over [`Real`], so the operation computes the matrices'
//! tangents through the same arithmetic with dual numbers; for `f32` it is darktable's.
//! The transcendental functions are the `libm` crate's, musl's maths, the same on every
//! platform, so the uniforms and the margins the tool writes are too.

use std::ops::{Add, Div, Mul, Neg, Sub};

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

/// darktable's `mat3mul`: `a · b`, each entry a sum of three products from 0, in order.
pub fn mat3mul<T: Real>(a: &Matrix<T>, b: &Matrix<T>) -> Matrix<T> {
    std::array::from_fn(|k| {
        std::array::from_fn(|i| {
            T::of(0.0) + a[k][0] * b[0][i] + a[k][1] * b[1][i] + a[k][2] * b[2][i]
        })
    })
}

/// darktable's `mat3inv`: the inverse by cofactors, `None` where the determinant is
/// below 1e-7 in magnitude. darktable divides 1 by the determinant in double and stores
/// the quotient as f32, which is f32's correctly rounded division.
pub fn mat3inv<T: Real>(m: &Matrix<T>) -> Option<Matrix<T>> {
    let a = |y: usize, x: usize| m[y - 1][x - 1];
    let det = a(1, 1) * (a(3, 3) * a(2, 2) - a(3, 2) * a(2, 3))
        - a(2, 1) * (a(3, 3) * a(1, 2) - a(3, 2) * a(1, 3))
        + a(3, 1) * (a(2, 3) * a(1, 2) - a(2, 2) * a(1, 3));
    if det.value().abs() < 1e-7 {
        return None;
    }
    let inv = T::of(1.0) / det;
    Some([
        [
            inv * (a(3, 3) * a(2, 2) - a(3, 2) * a(2, 3)),
            -inv * (a(3, 3) * a(1, 2) - a(3, 2) * a(1, 3)),
            inv * (a(2, 3) * a(1, 2) - a(2, 2) * a(1, 3)),
        ],
        [
            -inv * (a(3, 3) * a(2, 1) - a(3, 1) * a(2, 3)),
            inv * (a(3, 3) * a(1, 1) - a(3, 1) * a(1, 3)),
            -inv * (a(2, 3) * a(1, 1) - a(2, 1) * a(1, 3)),
        ],
        [
            inv * (a(3, 2) * a(2, 1) - a(3, 1) * a(2, 2)),
            -inv * (a(3, 2) * a(1, 1) - a(3, 1) * a(1, 2)),
            inv * (a(2, 2) * a(1, 1) - a(2, 1) * a(1, 2)),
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

/// A lens shift's matrix, Steps 4 and 7: `e` is `exp(shift)`, `along` the side the shift
/// works along and `across` the other.
fn lens_shift<T: Real>(e: T, along: T, across: T) -> Matrix<T> {
    let (one, zero, half, two) = (T::of(1.0), T::of(0.0), T::of(0.5), T::of(2.0));
    [
        [e, zero, zero],
        [
            half * ((e - one) * along) / across,
            two * e / (e + one),
            -half * ((e - one) * along) / (e + one),
        ],
        [(e - one) / across, zero, one],
    ]
}

/// A compression's matrix, Steps 5 and 8.
fn compression<T: Real>(r: T, side: T) -> Matrix<T> {
    let (one, zero) = (T::of(1.0), T::of(0.0));
    [
        [one, zero, zero],
        [zero, r, T::of(0.5) * side * (one - r)],
        [zero, zero, one],
    ]
}

/// A compression's factor: `rad = fdb · (e − 1) / (e + 1)`, `α` its arctangent clamped to
/// ±1.5, `rt = sin(α / 2)`, and `max(0.1, 2 (fac − 1) rt² + 1)`.
fn compression_factor<T: Real>(f_global: T, ratio: T, e: T, fac: T) -> T {
    let one = T::of(1.0);
    let fdb = f_global / (T::of(14.4) + (ratio - one) * T::of(7.2));
    let rad = fdb * (e - one) / (e + one);
    let alpha = clamp(rad.atan(), -1.5, 1.5);
    let rt = (T::of(0.5) * alpha).sin();
    let r = T::of(2.0) * (fac - one) * rt * rt + one;
    // fmaxf(0.1, r).
    if r.value() < 0.1 { T::of(0.1) } else { r }
}

/// darktable's `_homography` forward (`ASHIFT_HOMOGRAPH_FORWARD`): the map from the input
/// stage, `width` × `height` at full resolution, to the output before the margins crop
/// it, in ten steps each multiplied on the left in darktable's order.
pub fn homography<T: Real>(c: &Correction<T>, width: u32, height: u32) -> Matrix<T> {
    let (one, zero, half) = (T::of(1.0), T::of(0.0), T::of(0.5));
    let u = T::of(width as f32);
    let v = T::of(height as f32);

    // deg2radf: deg · π / 180.
    let phi = c.rotation * T::of(std::f32::consts::PI) / T::of(180.0);
    let cosi = phi.cos();
    let sini = phi.sin();
    let ascale = c.aspect.sqrt();

    let f_global = c.f_length_kb;
    let horifac = one - c.orthocorr / T::of(100.0);
    let exppa_v = c.lensshift_v.exp();
    let r_v = compression_factor(f_global, v / u, exppa_v, horifac);
    let vertifac = one - c.orthocorr / T::of(100.0);
    let exppa_h = c.lensshift_h.exp();
    let r_h = compression_factor(f_global, u / v, exppa_h, vertifac);

    let swap = [[zero, one, zero], [one, zero, zero], [zero, zero, one]];
    let steps = [
        // Step 2: the rotation about the centre, in (y : x : 1).
        [
            [cosi, -sini, -half * v * cosi + half * u * sini + half * v],
            [sini, cosi, -half * v * sini - half * u * cosi + half * u],
            [zero, zero, one],
        ],
        // Step 3: the shear.
        [
            [one, c.shear, zero],
            [c.shear, one, zero],
            [zero, zero, one],
        ],
        // Step 4: the vertical lens shift.
        lens_shift(exppa_v, u, v),
        // Step 5: the horizontal compression.
        compression(r_v, u),
        // Step 6: back to (x : y : 1).
        swap,
        // Step 7: the horizontal lens shift.
        lens_shift(exppa_h, v, u),
        // Step 8: the vertical compression.
        compression(r_h, v),
        // Step 9: the aspect.
        [
            [one * ascale, zero, zero],
            [zero, one / ascale, zero],
            [zero, zero, one],
        ],
    ];
    // Step 1, the swap to (y : x : 1), is the first matrix.
    let m = steps.iter().fold(swap, |m, step| mat3mul(step, &m));

    // Step 10: the offset that makes the least corner coordinates 0, the corners visited
    // as darktable's loops do, with GLib's `MIN`, which takes the later of two equals.
    let (mut umin, mut vmin) = (T::of(f32::MAX), T::of(f32::MAX));
    let last = |side: u32| side.saturating_sub(1) as f32;
    for y in [0.0, last(height)] {
        for x in [0.0, last(width)] {
            let p = mat3mulv(&m, [T::of(x), T::of(y), one]);
            let (pu, pv) = (p[0] / p[2], p[1] / p[2]);
            if pu.value() <= umin.value() {
                umin = pu;
            }
            if pv.value() <= vmin.value() {
                vmin = pv;
            }
        }
    }
    let offset = [[one, zero, -umin], [zero, one, -vmin], [zero, zero, one]];
    mat3mul(&offset, &m)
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
