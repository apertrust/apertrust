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

//! What rotate and perspective's operation and tool both read of its parameters: the
//! photo's lens as darktable's `reload_defaults` takes it, and the correction darktable's
//! `commit_params` gives the homography, written once for both (decision 119).

use super::Correction;

/// darktable's `DEFAULT_F_LENGTH`: the focal length of a photo that records none, and the
/// generic model's.
pub const DEFAULT_F_LENGTH: f32 = 28.0;

/// The lens model's options, darktable's `dt_iop_ashift_mode_t`: the operation's choices
/// and the tool's, so `Params::specific` is the second.
pub const MODES: [&str; 2] = ["generic", "specific"];

/// The parameters `commit_params` reads for the homography, as an edit stores them: the
/// rotation darktable's parameter, so the tool's control negated.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub rotation: f32,
    pub lensshift_v: f32,
    pub lensshift_h: f32,
    pub shear: f32,
    /// The specific lens model, darktable's `ASHIFT_MODE_SPECIFIC`; else the generic.
    pub specific: bool,
    pub f_length: f32,
    pub crop_factor: f32,
    pub orthocorr: f32,
    pub aspect: f32,
}

impl Params {
    /// darktable's `commit_params` (`ashift.c:5590-5628`), as `do_crop` reads its
    /// parameters too (2668-2676): the generic model takes a focal length of 28, no lens
    /// dependence and an aspect of 1, the specific model the focal length times the crop
    /// factor.
    pub fn correction(&self) -> Correction<f32> {
        Correction {
            rotation: self.rotation,
            lensshift_v: self.lensshift_v,
            lensshift_h: self.lensshift_h,
            shear: self.shear,
            f_length_kb: if self.specific {
                self.f_length * self.crop_factor
            } else {
                DEFAULT_F_LENGTH
            },
            orthocorr: if self.specific { self.orthocorr } else { 0.0 },
            aspect: if self.specific { self.aspect } else { 1.0 },
        }
    }
}

/// The photo's focal length and crop factor as darktable's `reload_defaults` takes them
/// (`ashift.c:5679-5687`) from the camera's, 0 for none: each where it lies in (0, 1e6]
/// and (0, 1000], else 28 and 1, then held to its parameter's range, 1 to 2000 and 0.5 to
/// 10, which darktable's may leave (a deliberate difference).
pub fn photo_lens(focal_length: f32, crop_factor: f32) -> (f32, f32) {
    let f_length = if focal_length > 0.0 && focal_length <= 1_000_000.0 {
        focal_length
    } else {
        DEFAULT_F_LENGTH
    };
    let crop_factor = if crop_factor > 0.0 && crop_factor <= 1000.0 {
        crop_factor
    } else {
        1.0
    };
    (f_length.clamp(1.0, 2000.0), crop_factor.clamp(0.5, 10.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_photo_s_lens_is_darktable_s_held_to_the_ranges() {
        assert_eq!(photo_lens(24.0, 1.6), (24.0, 1.6));
        assert_eq!(photo_lens(0.0, 0.0), (DEFAULT_F_LENGTH, 1.0));
        assert_eq!(photo_lens(-5.0, 2000.0), (DEFAULT_F_LENGTH, 1.0));
        assert_eq!(photo_lens(5000.0, 500.0), (2000.0, 10.0));
        assert_eq!(photo_lens(0.5, 0.1), (1.0, 0.5));
    }

    #[test]
    fn the_generic_model_reads_no_lens() {
        let params = Params {
            rotation: 1.0,
            lensshift_v: 0.1,
            lensshift_h: -0.2,
            shear: 0.05,
            specific: false,
            f_length: 100.0,
            crop_factor: 1.6,
            orthocorr: 100.0,
            aspect: 1.25,
        };
        let generic = params.correction();
        assert_eq!(
            (generic.f_length_kb, generic.orthocorr, generic.aspect),
            (28.0, 0.0, 1.0)
        );
        let specific = Params {
            specific: true,
            ..params
        }
        .correction();
        assert_eq!(
            (specific.f_length_kb, specific.orthocorr, specific.aspect),
            (100.0 * 1.6, 100.0, 1.25)
        );
        assert_eq!(
            (specific.rotation, specific.lensshift_v, specific.shear),
            (1.0, 0.1, 0.05)
        );
    }
}
