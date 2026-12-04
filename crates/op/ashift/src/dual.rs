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

//! Forward-mode dual numbers for the homography's tangents: a value in f32, computed
//! exactly as the f32 homography computes it, and its derivative by each of the four
//! parameters the derivative entry points take (`docs/ports/ashift.md`, Gradients).

use std::ops::{Add, Div, Mul, Neg, Sub};

use apertrust_color::perspective::Real;

/// The slots, in order: rotation, the vertical and the horizontal lens shift, the shear.
pub const SLOTS: usize = 4;

/// A value and its derivative by each slot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dual {
    pub value: f32,
    pub tangent: [f32; SLOTS],
}

impl Dual {
    /// The slot `slot`'s own value: its derivative by itself 1, by the others 0.
    pub fn slot(value: f32, slot: usize) -> Self {
        let mut tangent = [0.0; SLOTS];
        tangent[slot] = 1.0;
        Self { value, tangent }
    }

    /// The tangent scaled by `factor`, the chain rule's step.
    fn chain(value: f32, factor: f32, tangent: [f32; SLOTS]) -> Self {
        Self {
            value,
            tangent: tangent.map(|t| factor * t),
        }
    }
}

impl Add for Dual {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self {
            value: self.value + other.value,
            tangent: std::array::from_fn(|i| self.tangent[i] + other.tangent[i]),
        }
    }
}

impl Sub for Dual {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Self {
            value: self.value - other.value,
            tangent: std::array::from_fn(|i| self.tangent[i] - other.tangent[i]),
        }
    }
}

impl Mul for Dual {
    type Output = Self;
    #[expect(clippy::suspicious_arithmetic_impl, reason = "the product rule")]
    fn mul(self, other: Self) -> Self {
        Self {
            value: self.value * other.value,
            tangent: std::array::from_fn(|i| {
                self.tangent[i] * other.value + self.value * other.tangent[i]
            }),
        }
    }
}

impl Div for Dual {
    type Output = Self;
    #[expect(clippy::suspicious_arithmetic_impl, reason = "the quotient rule")]
    fn div(self, other: Self) -> Self {
        let value = self.value / other.value;
        Self {
            value,
            tangent: std::array::from_fn(|i| {
                (self.tangent[i] - value * other.tangent[i]) / other.value
            }),
        }
    }
}

impl Neg for Dual {
    type Output = Self;
    fn neg(self) -> Self {
        Self {
            value: -self.value,
            tangent: self.tangent.map(|t| -t),
        }
    }
}

impl Real for Dual {
    fn of(value: f32) -> Self {
        Self {
            value,
            tangent: [0.0; SLOTS],
        }
    }

    fn value(self) -> f32 {
        self.value
    }

    fn mul_add(self, a: Self, b: Self) -> Self {
        Self {
            value: self.value.mul_add(a.value, b.value),
            tangent: std::array::from_fn(|i| {
                self.tangent[i] * a.value + self.value * a.tangent[i] + b.tangent[i]
            }),
        }
    }

    // Each value through f32's own `Real`, so it is the f32 homography's bit for bit.
    fn cos(self) -> Self {
        let x = self.value;
        Self::chain(Real::cos(x), -Real::sin(x), self.tangent)
    }

    fn sin(self) -> Self {
        let x = self.value;
        Self::chain(Real::sin(x), Real::cos(x), self.tangent)
    }

    fn exp(self) -> Self {
        let value = Real::exp(self.value);
        Self::chain(value, value, self.tangent)
    }

    fn atan(self) -> Self {
        let x = self.value;
        Self::chain(Real::atan(x), 1.0 / (1.0 + x * x), self.tangent)
    }

    fn sqrt(self) -> Self {
        let value = Real::sqrt(self.value);
        Self::chain(value, 0.5 / value, self.tangent)
    }
}
