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

//! What the crate's tests share: darktable's test 0018 and its photo's size.

use apertrust_color::perspective::Correction;

use crate::DEFAULT_F_LENGTH;

/// darktable's test 0018-perspective-corr, generic model.
pub(crate) const TEST_0018: Correction<f32> = Correction {
    rotation: 1.14,
    lensshift_v: 0.087,
    lensshift_h: -0.111,
    shear: 0.06,
    f_length_kb: DEFAULT_F_LENGTH,
    orthocorr: 0.0,
    aspect: 1.0,
};

/// `mire1.cr2`'s developed size.
pub(crate) const SIZE: [u32; 2] = [3908, 2602];
