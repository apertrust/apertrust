// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2020-2024  darktable developers (ported from src/common/illuminants.h)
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

//! Illuminants as darktable models them (`src/common/illuminants.h`): CIE 1931 2°
//! chromaticities of the standard lights, the daylight and Planckian loci, correlated
//! colour temperature, and the light a camera's white balance multipliers neutralise. In
//! `f32` like darktable, but where darktable computes in `f64`.
//!
//! Every chromaticity here is relative to darktable's pipeline, whose white is D50: a
//! camera's illuminant comes out Bradford-adapted from its matrix's D65 to D50, so
//! daylight reads about 5000 K (`docs/ports/channelmixerrgb.md`, Setup, 7).

use crate::adaptation::{BRADFORD_D50, BRADFORD_D65, BRADFORD_LMS_TO_XYZ, XYZ_TO_BRADFORD_LMS};
use crate::{Mat3, apply};

/// darktable `dt_illuminant_t`, by its values, as darktable's master has it at the commit
/// decision 27 names: 8 and 9 are the detection modes, which darktable compiles out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Illuminant {
    /// The pipeline's own D50 ("same as pipeline").
    Pipe,
    /// CIE A, incandescent.
    A,
    /// The CIE daylight locus at a temperature.
    D,
    /// Equal energy.
    E,
    /// A CIE fluorescent light.
    F,
    /// A CIE LED light.
    Led,
    /// The Planckian locus at a temperature.
    BlackBody,
    /// x and y as given.
    Custom,
    DetectSurfaces,
    DetectEdges,
    /// The light the camera's as-shot white balance neutralises.
    Camera,
    /// The light White balance's coefficients neutralise ("from the white balance
    /// module"), which the caller derives from what White balance applied
    /// ([`white_balance_illuminant_xy`]).
    FromWhiteBalance,
}

impl Illuminant {
    /// In darktable's order of values, 0 to 11.
    pub const ALL: [Self; 12] = [
        Self::Pipe,
        Self::A,
        Self::D,
        Self::E,
        Self::F,
        Self::Led,
        Self::BlackBody,
        Self::Custom,
        Self::DetectSurfaces,
        Self::DetectEdges,
        Self::Camera,
        Self::FromWhiteBalance,
    ];

    pub fn from_darktable(value: i32) -> Option<Self> {
        usize::try_from(value)
            .ok()
            .and_then(|i| Self::ALL.get(i).copied())
    }

    pub fn to_darktable(self) -> i32 {
        Self::ALL.iter().position(|&i| i == self).unwrap() as i32
    }
}

/// darktable's D50, `D50xyY`, the pipeline's white.
pub const D50_XY: [f32; 2] = [0.34567, 0.35850];
/// CIE A.
pub const A_XY: [f32; 2] = [0.44757, 0.40745];

/// The CIE fluorescent illuminants F1 to F12 (`fluorescent`).
pub const FLUORESCENT: [[f32; 2]; 12] = [
    [0.31310, 0.33727],
    [0.37208, 0.37529],
    [0.40910, 0.39430],
    [0.44018, 0.40329],
    [0.31379, 0.34531],
    [0.37790, 0.38835],
    [0.31292, 0.32933],
    [0.34588, 0.35875],
    [0.37417, 0.37281],
    [0.34609, 0.35986],
    [0.38052, 0.37713],
    [0.43695, 0.40441],
];

/// The CIE LED illuminants B1 to B5, BH1, RGB1, V1 and V2 (`led`).
pub const LED: [[f32; 2]; 9] = [
    [0.4560, 0.4078],
    [0.4357, 0.4012],
    [0.3756, 0.3723],
    [0.3422, 0.3502],
    [0.3118, 0.3236],
    [0.4474, 0.4066],
    [0.4557, 0.4211],
    [0.4560, 0.4548],
    [0.3781, 0.3775],
];

/// The temperatures darktable's loci cover, in K.
pub const TEMPERATURE_RANGE: (f32, f32) = (1667.0, 25000.0);

/// darktable `xy_to_CCT`: Hernández-Andrés, Lee and Romero's fit of the correlated
/// colour temperature, valid from 3000 K to 50000 K and returned however far off.
pub fn xy_to_cct(x: f32, y: f32) -> f32 {
    let n = (x - 0.3366) / (y - 0.1735);
    -949.86315
        + 6253.80338 * (-n / 0.92159).exp()
        + 28.70599 * (-n / 0.20039).exp()
        + 0.00004 * (-n / 0.07125).exp()
}

/// darktable `CCT_to_xy_daylight`: the CIE daylight locus from 4000 K to 25000 K. Outside
/// it, x is 0 and y −0.275, which darktable takes for "no daylight".
pub fn cct_to_xy_daylight(t: f32) -> [f32; 2] {
    let x = if (4000.0..=7000.0).contains(&t) {
        ((-4.6070e9 / t + 2.9678e6) / t + 0.09911e3) / t + 0.244063
    } else if t > 7000.0 && t <= 25000.0 {
        ((-2.0064e9 / t + 1.9018e6) / t + 0.24748e3) / t + 0.237040
    } else {
        0.0
    };
    [x, (-3.0 * x + 2.87) * x - 0.275]
}

/// darktable `CCT_to_xy_blackbody`: Kim et al.'s cubic splines of the Planckian locus,
/// from 1667 K to 25000 K; (0, 0) outside.
pub fn cct_to_xy_blackbody(t: f32) -> [f32; 2] {
    let x = if (1667.0..=4000.0).contains(&t) {
        ((-0.2661239e9 / t - 0.2343589e6) / t + 0.8776956e3) / t + 0.179910
    } else if t > 4000.0 && t <= 25000.0 {
        ((-3.0258469e9 / t + 2.1070379e6) / t + 0.2226347e3) / t + 0.240390
    } else {
        0.0
    };
    let y = if (1667.0..=2222.0).contains(&t) {
        ((-1.1063814 * x - 1.34811020) * x + 2.18555832) * x - 0.20219683
    } else if t > 2222.0 && t <= 4000.0 {
        ((-0.9549476 * x - 1.37418593) * x + 2.09137015) * x - 0.16748867
    } else if t > 4000.0 && t <= 25000.0 {
        ((3.0817580 * x - 5.87338670) * x + 3.75112997) * x - 0.37001483
    } else {
        0.0
    };
    [x, y]
}

/// darktable `illuminant_xy_to_XYZ`: an illuminant's XYZ at Y = 1.
pub fn illuminant_xy_to_xyz([x, y]: [f32; 2]) -> [f32; 3] {
    [x / y, 1.0, (1.0 - x - y) / y]
}

/// darktable `illuminant_xy_to_RGB`: an illuminant's colour for the screen, as color
/// calibration paints its swatch: its XYZ at Y = 1 ([`illuminant_xy_to_xyz`]) in linear
/// Rec709 D50 ([`crate::xyz_to_rec709_d50`]), divided by its largest channel, a negative
/// channel taken to 0. darktable hands cairo these numbers as they are.
pub fn illuminant_xy_to_rgb(xy: [f32; 2]) -> [f32; 3] {
    let rgb = crate::xyz_to_rec709_d50(illuminant_xy_to_xyz(xy));
    let largest = rgb[0].max(rgb[1]).max(rgb[2]);
    rgb.map(|c| (c / largest).max(0.0))
}

/// darktable `xy_to_uv`. Its comment says CIE 1960, but it is Judd's 1935 UCS scaled by
/// 12, with 1.882 where Judd's 0.15735 × 12 is 1.8882; and its `1.9116` is a `double`,
/// so that sum is taken in `f64`.
pub fn xy_to_uv([x, y]: [f32; 2]) -> [f32; 2] {
    let denominator = 12.0 * y - 1.882 * x + 2.9088;
    let u = (f64::from(5.5932f32 * x) + 1.9116 * f64::from(y)) as f32;
    let v = 7.8972 * y;
    [u / denominator, v / denominator]
}

/// darktable `CCT_reverse_lookup`: the temperature of the nearest of 65536 points, spaced
/// by the fourth power from 1667 K to 25000 K, on the daylight locus from 4000 K and the
/// Planckian below, by distance in xy. The first point wins a tie, where darktable's
/// threads may pick another.
pub fn cct_reverse_lookup(x: f32, y: f32) -> f32 {
    const SAMPLES: usize = 1 << 16;
    let (min, max) = TEMPERATURE_RANGE;
    let mut best = (f32::MAX, 0.0);
    for i in 0..SAMPLES {
        let step = (i as f32 / (SAMPLES - 1) as f32).powf(4.0);
        let t = min + step * (max - min);
        let [xb, yb] = if t >= 4000.0 {
            cct_to_xy_daylight(t)
        } else {
            cct_to_xy_blackbody(t)
        };
        let radius = ((xb - x) * (xb - x) + (yb - y) * (yb - y)).sqrt();
        if radius < best.0 {
            best = (radius, t);
        }
    }
    best.1
}

/// darktable `illuminant_to_xy`: the chromaticity of a standard illuminant, or `None`
/// where darktable keeps the stored x and y (custom, the detection modes, a camera with no
/// illuminant) or where the caller derives it (from White balance). Its `switch` falls
/// through: daylight outside its locus to the Planckian, the Planckian outside its range
/// to the camera. `fluorescent` and `led` index the tables.
pub fn illuminant_to_xy(
    illuminant: Illuminant,
    temperature: f32,
    fluorescent: usize,
    led: usize,
    camera: Option<[f32; 2]>,
) -> Option<[f32; 2]> {
    let found = |[x, y]: [f32; 2]| (x != 0.0 && y != 0.0).then_some([x, y]);
    let camera = || camera.and_then(found);
    let black_body = || found(cct_to_xy_blackbody(temperature)).or_else(camera);
    match illuminant {
        Illuminant::Pipe => Some(D50_XY),
        Illuminant::E => Some([1.0 / 3.0; 2]),
        Illuminant::A => Some(A_XY),
        Illuminant::F => FLUORESCENT.get(fluorescent).copied().and_then(found),
        Illuminant::Led => LED.get(led).copied().and_then(found),
        Illuminant::D => found(cct_to_xy_daylight(temperature)).or_else(black_body),
        Illuminant::BlackBody => black_body(),
        Illuminant::Camera => camera(),
        Illuminant::Custom
        | Illuminant::DetectSurfaces
        | Illuminant::DetectEdges
        | Illuminant::FromWhiteBalance => None,
    }
}

/// darktable `matrice_pseudoinverse` for a 3×3 matrix: `m (mᵀm)⁻¹`, by Gauss–Jordan on
/// the normal equations in `f32`, without pivoting. For an invertible `m` it is `m⁻ᵀ`.
pub fn pseudoinverse(m: &Mat3) -> Mat3 {
    let mut work = [[0.0f32; 6]; 3];
    for (i, row) in work.iter_mut().enumerate() {
        for (j, value) in row.iter_mut().enumerate() {
            *value = if j == i + 3 { 1.0 } else { 0.0 };
        }
        for j in 0..3 {
            for line in m {
                row[j] += line[i] * line[j];
            }
        }
    }
    for i in 0..3 {
        let pivot = work[i][i];
        for value in &mut work[i] {
            *value /= pivot;
        }
        for k in 0..3 {
            if k == i {
                continue;
            }
            let (factor, pivot_row) = (work[k][i], work[i]);
            for (value, pivot) in work[k].iter_mut().zip(pivot_row) {
                *value -= pivot * factor;
            }
        }
    }
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let mut out = 0.0;
            for k in 0..3 {
                out += work[j][k + 3] * m[i][k];
            }
            out
        })
    })
}

/// darktable `WB_coeffs_to_illuminant_xy`: the chromaticity of the light that white
/// balance multipliers `wb` neutralise, seen through `cam_to_xyz` (as
/// [`pseudoinverse`] gives it, transposed) under D65, then Bradford-adapted to D50 with
/// darktable's rounded constants.
pub fn white_balance_to_illuminant_xy(cam_to_xyz: &Mat3, wb: [f32; 3]) -> [f32; 2] {
    let m = cam_to_xyz;
    let xyz: [f32; 3] =
        std::array::from_fn(|c| m[0][c] / wb[0] + m[1][c] / wb[1] + m[2][c] / wb[2]);
    let lms = apply(&XYZ_TO_BRADFORD_LMS, xyz);
    let lms: [f32; 3] = std::array::from_fn(|c| BRADFORD_D50[c] * (lms[c] / BRADFORD_D65[c]));
    let [x, y, z] = apply(&BRADFORD_LMS_TO_XYZ, lms);
    // darktable divides by Y, then Y by itself: 1.
    let (x, z, y) = (x / y, z / y, 1.0);
    let sum = x + y + z;
    [x / sum, y / sum]
}

/// darktable `find_illuminant_xy_from_wb_coeffs`: the light white balance multipliers
/// `wb` neutralise, from the camera's XYZ to camera matrix under D65, or `None` when a
/// multiplier is not a normal, non-zero number or the light is not usable
/// ([`is_usable_illuminant_xy`]). The scale of `wb` cancels.
pub fn camera_illuminant_xy(xyz_to_camera: &Mat3, wb: [f32; 3]) -> Option<[f32; 2]> {
    if !wb.iter().all(|v| v.is_normal()) {
        return None;
    }
    let cam_to_xyz = pseudoinverse(xyz_to_camera);
    let xy = white_balance_to_illuminant_xy(&cam_to_xyz, wb);
    is_usable_illuminant_xy(xy).then_some(xy)
}

/// darktable `_is_usable_illuminant_xy`: whether CAT16, which colour calibration forces
/// for the lights it derives from multipliers, can adapt from `[x, y]`: x, y and z
/// positive, and every CAT16 cone response of its XYZ at Y = 1 too. A small multiplier
/// puts the light near a camera primary, possibly outside the spectral locus. Written as
/// positive tests, so NaN fails.
pub fn is_usable_illuminant_xy([x, y]: [f32; 2]) -> bool {
    let z = 1.0 - x - y;
    if !(x > 0.0 && y > 0.0 && z > 0.0) {
        return false;
    }
    let lms = apply(
        &crate::adaptation::XYZ_TO_CAT16_LMS,
        illuminant_xy_to_xyz([x, y]),
    );
    lms.iter().all(|&c| c > 0.0)
}

/// What White balance applied, as darktable's `dt_dev_wb_t` holds it (`pipe->wb`) for
/// [`white_balance_illuminant_xy`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppliedCoefficients {
    /// The coefficients it applied, 1 where it applied none.
    pub coefficients: [f32; 3],
    /// The camera's D65 coefficients.
    pub d65: [f64; 3],
    /// Whether the data are prepared for colour calibration: the late correction or
    /// Camera reference, whose coefficients are the camera's reference.
    pub prepared: bool,
}

/// darktable `_illuminant_xy_from_wb_or_D50` but for its D50 fallback, which the caller
/// takes on `None`: the light White balance's coefficients neutralise, colour
/// calibration's "from the white balance module". Prepared data (the late correction or
/// Camera reference) give it from the applied coefficients
/// ([`camera_illuminant_xy`]); unprepared data, whose coefficients take the place of the
/// camera's reference, from the as-shot multipliers rescaled by the D65 coefficients
/// over the applied ones (`_illuminant_xy_from_unprepared_wb`, through
/// `find_illuminant_xy_from_as_shot_coeffs`).
pub fn white_balance_illuminant_xy(
    xyz_to_camera: &Mat3,
    as_shot: [f32; 3],
    applied: &AppliedCoefficients,
) -> Option<[f32; 2]> {
    if applied.prepared {
        return camera_illuminant_xy(xyz_to_camera, applied.coefficients);
    }
    if !applied.coefficients.iter().all(|v| v.is_normal()) {
        return None;
    }
    let ratios: [f32; 3] =
        std::array::from_fn(|c| (applied.d65[c] / f64::from(applied.coefficients[c])) as f32);
    as_shot_illuminant_xy(xyz_to_camera, as_shot, ratios)
}

/// darktable `find_illuminant_xy_from_as_shot_coeffs`: the light the as-shot multipliers
/// neutralise, each times its correction ratio, or `None` where an as-shot multiplier is
/// not a normal number or [`camera_illuminant_xy`] finds none.
pub fn as_shot_illuminant_xy(
    xyz_to_camera: &Mat3,
    as_shot: [f32; 3],
    ratios: [f32; 3],
) -> Option<[f32; 2]> {
    if !as_shot.iter().all(|v| v.is_normal()) {
        return None;
    }
    camera_illuminant_xy(
        xyz_to_camera,
        std::array::from_fn(|c| as_shot[c] * ratios[c]),
    )
}

/// darktable `_check_if_close_to_daylight`: the correlated colour temperature of a
/// chromaticity, and the model darktable's defaults describe it with: daylight or
/// Planckian when either at that temperature lies within 0.005 in darktable's UCS
/// ([`xy_to_uv`]), whichever is nearer, a tie going to daylight; otherwise custom. Below
/// 3000 K, where `xy_to_cct`'s fit fails, the temperature is the reverse lookup's.
pub fn closest_cct_model(x: f32, y: f32) -> (f32, Illuminant) {
    let mut t = xy_to_cct(x, y);
    if t < 3000.0 && t > 1667.0 {
        t = cct_reverse_lookup(x, y);
    }
    let reference = xy_to_uv([x, y]);
    let distance = |illuminant| {
        let test = illuminant_to_xy(illuminant, t, FLUORESCENT.len(), LED.len(), None)
            .unwrap_or([0.0, 0.0]);
        let [u, v] = xy_to_uv(test);
        let (du, dv) = (u - reference[0], v - reference[1]);
        (du * du + dv * dv).sqrt()
    };
    let (daylight, black_body) = (distance(Illuminant::D), distance(Illuminant::BlackBody));
    let model = if black_body < 0.005 || daylight < 0.005 {
        if black_body < daylight {
            Illuminant::BlackBody
        } else {
            Illuminant::D
        }
    } else {
        Illuminant::Custom
    };
    (t, model)
}

#[cfg(test)]
mod tests;
