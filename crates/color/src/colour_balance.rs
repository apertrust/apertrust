// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2020-2026  darktable developers (ported from src/iop/colorbalancergb.c
// and src/common/gamut_mapping.h)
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

//! Color balance rgb's hues and the colours darktable paints its sliders in
//! (`src/iop/colorbalancergb.c`): the angle between the hues its sliders show and
//! Filmlight Yrg's, and a wheel's chroma track (`paint_chroma_slider`), on sRGB,
//! darktable's fallback without a display profile.
//!
//! Shared by the operation's setup (`apertrust-op-colorbalancergb`), the Colour balance
//! tool's pickers, and the app, which paints the chroma track (decision 65).

use crate::{
    LMS_2006_TO_XYZ_D65, Mat3, XYZ_D50_TO_REC709, XYZ_D65_TO_D50_CAT16, apply, deg_to_rad,
    make_ych, mul, rad_to_deg, srgb_transfer, ych_to_xyz,
};

/// darktable `DT_BAUHAUS_SLIDER_MAX_STOPS`: the colour stops darktable paints a slider's
/// track with, evenly spaced over the slider's whole range.
pub const TRACK_STOPS: usize = 20;

/// darktable `ANGLE_SHIFT`: Filmlight Yrg puts red at 330°, so the sliders show a hue
/// 30° on (`colorbalancergb.c:48`).
const ANGLE_SHIFT: f32 = -30.0;

/// darktable `CONVENTIONAL_DEG_TO_YRG_RAD`: a hue in degrees as the sliders show it, as
/// Filmlight Yrg's hue, in radians.
pub fn yrg_hue(degrees: f32) -> f32 {
    deg_to_rad(degrees + ANGLE_SHIFT)
}

/// darktable `YRG_RAD_TO_CONVENTIONAL_DEG`: Filmlight Yrg's hue `radians` in degrees as
/// the sliders show it.
pub fn conventional_hue(radians: f32) -> f32 {
    rad_to_deg(radians) - ANGLE_SHIFT
}

/// darktable `paint_chroma_slider` (`colorbalancergb.c:1363-1389`): a wheel's chroma
/// track at the hue `degrees` its Hue shows, as encoded sRGB, at its [`TRACK_STOPS`]
/// stops over the chroma's whole range, 0 to 1 (0 % to 100 %): no chroma at the start,
/// white, to the hue at its chroma, held where sRGB's channels would go negative.
pub fn chroma_track(degrees: f32) -> [[f32; 3]; TRACK_STOPS] {
    let hue = yrg_hue(degrees);
    let most = max_chroma_without_negatives(&lms_to_srgb(), hue.cos(), hue.sin());
    std::array::from_fn(|i| {
        let stop = i as f32 / (TRACK_STOPS - 1) as f32;
        ych_to_srgb(stop.min(most), hue)
    })
}

/// darktable `prepare_RGB_Yrg_matrices`'s output matrix for sRGB: CIE 2006 LMS to XYZ
/// D65, CAT16 to D50, then linear sRGB.
fn lms_to_srgb() -> Mat3 {
    mul(
        &XYZ_D50_TO_REC709,
        &mul(&XYZ_D65_TO_D50_CAT16, &LMS_2006_TO_XYZ_D65),
    )
}

/// darktable `_YchToRGB` (`colorbalancergb.c:1340-1361`): `chroma` at Yrg's hue `hue` and
/// a luminance of 0.75, as encoded sRGB, scaled so its brightest channel is 1, a negative
/// one held at 0.
fn ych_to_srgb(chroma: f32, hue: f32) -> [f32; 3] {
    let xyz = apply(
        &XYZ_D65_TO_D50_CAT16,
        ych_to_xyz(make_ych(0.75, chroma, hue)),
    );
    let linear = apply(&XYZ_D50_TO_REC709, xyz);
    let brightest = linear[0].max(linear[1]).max(linear[2]);
    linear.map(|c| srgb_transfer((c / brightest).max(0.0)))
}

/// darktable `Ych_max_chroma_without_negatives` (`gamut_mapping.h:109-116`): the most
/// chroma at the hue of cosine `cos_h` and sine `sin_h` before a channel of the RGB that
/// `lms_to_rgb` gives goes negative.
fn max_chroma_without_negatives(lms_to_rgb: &Mat3, cos_h: f32, sin_h: f32) -> f32 {
    (lms_to_rgb.iter())
        .map(|row| clip_chroma_black(row, cos_h, sin_h))
        .fold(f32::MAX, f32::min)
}

/// darktable `_clip_chroma_black` (`gamut_mapping.h:86-106`): the chroma at which the
/// channel whose row of the LMS to RGB matrix is `coeffs` reaches 0, `f32::MAX` where it
/// never does.
fn clip_chroma_black(coeffs: &[f32; 3], cos_h: f32, sin_h: f32) -> f32 {
    let denominator = coeffs[0] * (0.979381443298969 * cos_h + 0.391752577319588 * sin_h)
        + coeffs[1] * (0.0206185567010309 * cos_h + 0.608247422680412 * sin_h)
        - coeffs[2] * (cos_h + sin_h);
    if denominator == 0.0 {
        return f32::MAX;
    }
    let numerator = -0.427506877216495
        * (coeffs[0] + 0.856492345150334 * coeffs[1] + 0.554995960637719 * coeffs[2]);
    let chroma = numerator / denominator;
    if chroma >= 0.0 { chroma } else { f32::MAX }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The track's ends at three hues, against darktable's `paint_chroma_slider` worked
    /// in f64 from its source's constants: white without chroma, and at 100 % the hue
    /// held where a channel would go negative, red at 0°, a yellow green at 120° and an
    /// azure at 240°.
    #[test]
    fn a_chroma_track_runs_from_white_to_its_hue_as_darktable_paints_it() {
        let white = [1.0, 0.99996, 0.99977];
        for (degrees, end) in [
            (0.0, [1.0, 0.0, 0.11328]),
            (120.0, [0.47837, 1.0, 0.0]),
            (240.0, [0.0, 0.70683, 1.0]),
        ] {
            let track = chroma_track(degrees);
            for (got, want) in [(track[0], white), (track[TRACK_STOPS - 1], end)] {
                for c in 0..3 {
                    assert!(
                        (got[c] - want[c]).abs() < 2e-4,
                        "{degrees}°: {got:?}, darktable's {want:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_hue_turns_into_yrg_and_back() {
        for degrees in [0.0, 30.0, 200.0, 359.0] {
            assert!((conventional_hue(yrg_hue(degrees)) - degrees).abs() < 1e-3);
        }
        // Red, at 0° on the sliders, is Yrg's 330°.
        assert!((yrg_hue(0.0) - deg_to_rad(-30.0)).abs() < 1e-6);
    }
}
