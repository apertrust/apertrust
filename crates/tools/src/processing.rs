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

//! The processing tools, which edit the photo through operations (decision 93), one
//! module each, listed in [`TOOLS`](crate::TOOLS).

pub mod colour_balance;
pub mod colour_calibration;
pub mod colour_equalizer;
mod colour_profiles;
pub mod crop;
pub mod curves;
pub mod demosaic;
pub mod dynamic_range;
pub mod exposure;
pub mod grain;
pub mod haze_removal;
pub mod highlight_reconstruction;
pub mod input_colour_profile;
pub mod lens_correction;
pub mod levels;
pub mod orientation;
pub mod output_colour_profile;
pub mod primaries;
pub mod raw_black_white_point;
pub mod rotate_and_perspective;
pub mod soften;
pub mod tone_equalizer;
pub mod tones;
pub mod vignetting;
pub mod white_balance;
