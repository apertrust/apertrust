// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2016-2026  darktable developers (ported from src/iop/ashift.c)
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

//! Rotate and perspective's setup: what `process` computes before its loop
//! (`ashift.c:3511-3533`), packed for the kernel, and the inverse homography's tangents
//! for its derivatives (`docs/ports/ashift.md`, Setup on the CPU and Gradients).

use apertrust_color::perspective::{Correction, Matrix, inverse_homography};

use apertrust_color::dual::{Dual, SLOTS};

/// The kernel's uniforms after the pass header, `AshiftParams` in the kernel: 304 bytes.
/// The tangents are uniforms rather than a table, since `main` reads none of them and
/// every binding of a pass is one its entry point uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Uniforms {
    /// The inverse homography on the input stage at full resolution, by rows.
    pub inverse: Matrix<f32>,
    /// The clip offset at the pipe's scale, `cx` and `cy`.
    pub clip: [f32; 2],
    /// darktable's `roi_in->scale` and `roi_out->scale`, both the pipe's.
    pub scale_in: f32,
    pub scale_out: f32,
    /// The output region's corner in its stage at the pipe's scale, darktable's
    /// `roi_out.x` and `.y`.
    pub output_origin: [u32; 2],
    /// The input buffer's corner in the input stage at the pipe's scale, and its size.
    pub input_origin: [u32; 2],
    pub input_size: [u32; 2],
    /// `apertrust_color::interpolation::Interpolator` as its index.
    pub interpolator: u32,
    /// The region positions are clamped to and taps mirrored at, x, y, width, height
    /// (decision 25).
    pub bounds: [u32; 4],
    /// The inverse homography's derivative by each slot ([`tangents`]).
    pub tangents: [Matrix<f32>; SLOTS],
}

/// A matrix's rows as four little-endian floats each, the fourth 0.
fn rows(matrix: &Matrix<f32>) -> impl Iterator<Item = u8> + '_ {
    matrix
        .iter()
        .flat_map(|row| [row[0], row[1], row[2], 0.0])
        .flat_map(f32::to_le_bytes)
}

impl Uniforms {
    /// The bytes, little-endian: three rows of four floats, the fourth 0; the clip
    /// offset and the two scales; both origins; the input's size, the interpolator and 0,
    /// the kernel's run-time zero for the masked split (decision 175); the bounds; then
    /// each slot's tangent, three rows of four floats.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(304);
        bytes.extend(rows(&self.inverse));
        for value in [self.clip[0], self.clip[1], self.scale_in, self.scale_out] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        let words = [
            self.output_origin[0],
            self.output_origin[1],
            self.input_origin[0],
            self.input_origin[1],
            self.input_size[0],
            self.input_size[1],
            self.interpolator,
            // The masked split's run-time zero.
            0,
        ];
        for word in words.into_iter().chain(self.bounds) {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        for tangent in &self.tangents {
            bytes.extend(rows(tangent));
        }
        bytes
    }
}

/// The inverse homography's derivative by each slot, rotation, the vertical and the
/// horizontal lens shift and the shear, computed with dual numbers through the same f32
/// arithmetic as the homography: Steps 1 to 10 and `mat3inv`. Zero where the inverse
/// falls back to the identity.
pub fn tangents(correction: &Correction<f32>, input: [u32; 2]) -> [Matrix<f32>; SLOTS] {
    let mut lifted = correction.lift::<Dual>();
    lifted.rotation = Dual::slot(correction.rotation, 0);
    lifted.lensshift_v = Dual::slot(correction.lensshift_v, 1);
    lifted.lensshift_h = Dual::slot(correction.lensshift_h, 2);
    lifted.shear = Dual::slot(correction.shear, 3);
    let inverse = inverse_homography(&lifted, input[0], input[1]);
    std::array::from_fn(|slot| inverse.map(|row| row.map(|entry| entry.tangent[slot])))
}
