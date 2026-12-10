// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2010-2026  darktable developers (ported from src/iop/channelmixerrgb.c)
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

//! Color calibration: setup for the `channelmixerrgb` kernel, ported from darktable's
//! `commit_params()` and the part of `process()` that runs once per image. See
//! `docs/ports/channelmixerrgb.md`, Setup on the CPU.

use apertrust_color::illuminants::{self, AppliedCoefficients, D50_XY, FLUORESCENT, LED};
use apertrust_color::{Adaptation, Illuminant, Mat3, WorkingProfile, mul};
use apertrust_plugin::{AppliedWhiteBalance, NotPorted};

/// darktable `dt_iop_channelmixer_rgb_version_t`: the colourfulness algorithm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    /// "version 1 (2020)", for old edits.
    V1,
    /// "version 2 (2021)", for old edits.
    V2,
    /// "version 3 (Apr 2021)", every new edit's.
    V3,
}

impl Version {
    pub const ALL: [Self; 3] = [Self::V1, Self::V2, Self::V3];

    pub fn from_darktable(value: i32) -> Option<Self> {
        usize::try_from(value)
            .ok()
            .and_then(|i| Self::ALL.get(i).copied())
    }
}

/// The module's settings: darktable params version 4, field for field, without the
/// arrays' unused fourth elements.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// The mixer's rows: output channel `i` is `row_i · input`, in the adaptation space.
    pub red: [f32; 3],
    pub green: [f32; 3],
    pub blue: [f32; 3],
    /// Colourfulness, brightness and the grey weights, per channel of the adaptation
    /// space.
    pub saturation: [f32; 3],
    pub lightness: [f32; 3],
    pub grey: [f32; 3],
    pub normalize_r: bool,
    pub normalize_g: bool,
    pub normalize_b: bool,
    pub normalize_sat: bool,
    pub normalize_light: bool,
    pub normalize_grey: bool,
    pub illuminant: Illuminant,
    /// F1 to F12 as 0 to 11.
    pub illum_fluo: u32,
    /// B1 to B5, BH1, RGB1, V1, V2 as 0 to 8.
    pub illum_led: u32,
    pub adaptation: Adaptation,
    /// The custom illuminant, CIE 1931 2°, relative to the pipeline's D50.
    pub x: f32,
    pub y: f32,
    /// For the daylight and Planckian illuminants, in K.
    pub temperature: f32,
    /// Gamut compression; 0 is none.
    pub gamut: f32,
    /// Clip negative RGB from gamut.
    pub clip: bool,
    pub version: Version,
    /// Whether the colour checker's frame is stored, and its four corners, x then y, as
    /// fractions of the image's width and height: version 4's, which nothing renders.
    pub checker_box_set: bool,
    pub checker_box: [f32; 8],
}

impl Settings {
    /// darktable's defaults before it looks at the image: `init`'s identity mixer and
    /// the introspection defaults (daylight at 5003 K, CAT16, gamut 1, clipping).
    pub const DEFAULT: Self = Self {
        red: [1.0, 0.0, 0.0],
        green: [0.0, 1.0, 0.0],
        blue: [0.0, 0.0, 1.0],
        saturation: [0.0; 3],
        lightness: [0.0; 3],
        grey: [0.0; 3],
        normalize_r: false,
        normalize_g: false,
        normalize_b: false,
        normalize_sat: false,
        normalize_light: false,
        normalize_grey: false,
        illuminant: Illuminant::D,
        illum_fluo: 2,
        illum_led: 4,
        adaptation: Adaptation::Cat16,
        x: 0.333,
        y: 0.333,
        temperature: 5003.0,
        gamut: 1.0,
        clip: true,
        version: Version::V3,
        checker_box_set: false,
        checker_box: [0.0; 8],
    };
}

/// What the camera's illuminant and the light from White balance need (Setup, 7): the
/// camera's XYZ to camera matrix under D65, its as-shot multipliers, and what White
/// balance applied, darktable's `pipe->wb`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraWhite {
    pub xyz_to_camera: Mat3,
    pub as_shot: [f32; 3],
    /// Its D65 coefficients the camera's, whether White balance ran or not, as darktable's
    /// `pipe->wb` keeps them.
    pub applied: AppliedWhiteBalance,
}

impl CameraWhite {
    /// darktable `_get_d65_correction_ratios`: 1 where the data are at the camera's
    /// reference (`_dev_is_D65_chroma`: the late correction, or the applied coefficients
    /// within 1e-5 of the D65 ones); otherwise the D65 coefficients over the applied ones,
    /// where the D65 ones are valid and some applied coefficient exceeds 1, else 1.
    pub fn correction_ratios(&self) -> [f32; 3] {
        let wb = &self.applied;
        let at_reference = wb.late_correction
            || (0..3).all(|c| (wb.coefficients[c] - wb.d65[c] as f32).abs() < 1e-5);
        let valid = wb.d65.iter().all(|&v| v > 0.0);
        let changed = wb.coefficients.iter().any(|&v| v > 1.0);
        if !at_reference && valid && changed {
            wb.correction()
        } else {
            [1.0; 3]
        }
    }

    /// As shot in camera's light, darktable `find_illuminant_xy_from_as_shot_coeffs` with
    /// [`Self::correction_ratios`]: the light the as-shot multipliers neutralise, as the
    /// pipeline sees it.
    pub fn illuminant_xy(&self) -> Option<[f32; 2]> {
        illuminants::as_shot_illuminant_xy(
            &self.xyz_to_camera,
            self.as_shot,
            self.correction_ratios(),
        )
    }

    /// From White balance's light, darktable `_illuminant_xy_from_wb_or_D50` but for its
    /// D50 fallback: the light White balance's coefficients neutralise
    /// ([`illuminants::white_balance_illuminant_xy`]).
    pub fn white_balance_xy(&self) -> Option<[f32; 2]> {
        let wb = &self.applied;
        illuminants::white_balance_illuminant_xy(
            &self.xyz_to_camera,
            self.as_shot,
            &AppliedCoefficients {
                coefficients: wb.coefficients,
                d65: wb.d65,
                prepared: wb.late_correction || wb.camera_reference,
            },
        )
    }
}

/// The largest x + y `prepare` passes on: beyond 1 the illuminant's Z would be negative
/// (the spec's Design choices, 3). A pair past it is scaled back onto it.
pub const MAX_XY_SUM: f32 = 0.9999;

/// What a negative luminance-weighted distance in gamut mapping gives at the
/// compression, as darktable's `powf` does: possible only with clipping off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NegativeDistance {
    /// Not a whole number: `powf` gives NaN, and darktable's clamps then return D50.
    Neutral,
    /// An odd whole number: a negative power.
    Odd,
    /// An even whole number: a positive power.
    Even,
}

/// What the kernel needs besides the image: `ChannelMixerParams`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prepared {
    pub to_lms: Mat3,
    pub mix_to_xyz: Mat3,
    pub cone: Mat3,
    pub to_space: Mat3,
    pub from_space: Mat3,
    pub to_rgb: Mat3,
    pub d50: [f32; 3],
    pub saturation: [f32; 3],
    pub lightness: [f32; 3],
    pub grey: [f32; 3],
    /// The illuminant's chromaticity, which the kernel converts and differentiates.
    pub x: f32,
    pub y: f32,
    pub compression: f32,
    pub clip: bool,
    pub adaptation: Adaptation,
    pub apply_grey: bool,
    pub negative_distance: NegativeDistance,
}

/// The kernel's uniform block after the pass header: 24 `float4`s.
pub const PARAMS_SIZE: usize = 384;

impl Prepared {
    /// Little-endian `ChannelMixerParams`, field by field in the kernel's order.
    pub fn params(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(PARAMS_SIZE);
        let mut put = |value: [u8; 4]| bytes.extend_from_slice(&value);
        let mut vec3 = |v: [f32; 3]| {
            for c in [v[0], v[1], v[2], 0.0] {
                put(c.to_le_bytes());
            }
        };
        for matrix in [
            &self.to_lms,
            &self.mix_to_xyz,
            &self.cone,
            &self.to_space,
            &self.from_space,
            &self.to_rgb,
        ] {
            for row in matrix {
                vec3(*row);
            }
        }
        for v in [self.d50, self.saturation, self.lightness, self.grey] {
            vec3(v);
        }
        let clip_min = if self.clip { 0.0 } else { -f32::MAX };
        for v in [self.x, self.y, self.compression, clip_min] {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        let negative = match self.negative_distance {
            NegativeDistance::Neutral => 0u32,
            NegativeDistance::Odd => 1,
            NegativeDistance::Even => 2,
        };
        for v in [
            self.adaptation.to_darktable() as u32,
            u32::from(self.apply_grey),
            negative,
            0,
        ] {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        debug_assert_eq!(bytes.len(), PARAMS_SIZE);
        bytes
    }
}

fn not_ported(what: &'static str) -> NotPorted {
    NotPorted {
        operation: "channelmixerrgb",
        what,
    }
}

/// darktable's normalisation of a mixer row: by its sum, unless that is 0, where
/// darktable divides by zero.
fn normalised(row: [f32; 3], normalize: bool) -> [f32; 3] {
    if normalize && normalisable(row) {
        let sum = row[0] + row[1] + row[2];
        row.map(|v| v / sum)
    } else {
        row
    }
}

/// The smallest sum of three weights, as a fraction of their sizes added up, that
/// normalisation divides by: about eight times `f32`'s rounding of the sum, so a smaller
/// one is rounding noise around 0.
pub const NORMALISE_MIN: f32 = 1e-6;

/// Whether darktable's normalisation of these weights, a division by their sum, is
/// done: darktable divides whenever the sum is not 0, by zero for the mixer's rows and
/// not for the grey weights. Apertrust leaves weights whose sum is within
/// [`NORMALISE_MIN`] of their sizes unnormalised, as darktable does grey weights that
/// sum to 0, so the kernel's gains stay within 1e6.
fn normalisable(weights: [f32; 3]) -> bool {
    let sum = weights[0] + weights[1] + weights[2];
    let sizes = weights[0].abs() + weights[1].abs() + weights[2].abs();
    sum.abs() > NORMALISE_MIN * sizes
}

/// The illuminant's chromaticity for these settings, as `commit_params` and
/// `_get_pipe_illuminant` find it: from White balance, its light, or D50 where none
/// resolves (`_illuminant_xy_from_wb_or_D50`); otherwise darktable `illuminant_to_xy`,
/// falling back to the stored x and y. The camera's and White balance's come from
/// `camera`, or are unknown without it.
pub fn illuminant_xy(settings: &Settings, camera: Option<&CameraWhite>) -> [f32; 2] {
    if settings.illuminant == Illuminant::FromWhiteBalance {
        return camera
            .and_then(CameraWhite::white_balance_xy)
            .unwrap_or(D50_XY);
    }
    let camera_xy = camera.and_then(CameraWhite::illuminant_xy);
    illuminants::illuminant_to_xy(
        settings.illuminant,
        settings.temperature,
        settings.illum_fluo as usize,
        settings.illum_led as usize,
        camera_xy,
    )
    .unwrap_or([settings.x, settings.y])
}

/// darktable `commit_params` and `_get_pipe_illuminant`: the settings, in the working
/// space `profile`, as the kernel's inputs. `camera` is what the camera's illuminant and
/// White balance's light need, `None` for an image without a camera's matrix or white
/// balance, where the camera's falls back to the stored x and y and White balance's to
/// D50, as in darktable.
pub fn prepare(
    settings: &Settings,
    profile: &WorkingProfile,
    camera: Option<&CameraWhite>,
) -> Result<Prepared, NotPorted> {
    let s = settings;
    if s.version != Version::V3 {
        return Err(not_ported(
            "the colourfulness of versions 1 and 2, for old darktable edits",
        ));
    }
    if matches!(
        s.illuminant,
        Illuminant::DetectSurfaces | Illuminant::DetectEdges
    ) {
        return Err(not_ported(
            "illuminant detection, which darktable compiles out",
        ));
    }
    if s.illum_fluo as usize >= FLUORESCENT.len() || s.illum_led as usize >= LED.len() {
        return Err(not_ported(
            "fluorescent or LED illuminants past darktable's",
        ));
    }

    let mix = [
        normalised(s.red, s.normalize_r),
        normalised(s.green, s.normalize_g),
        normalised(s.blue, s.normalize_b),
    ];
    let mean = |v: [f32; 3]| (v[0] + v[1] + v[2]) / 3.0;
    let sat_offset = if s.normalize_sat {
        mean(s.saturation)
    } else {
        0.0
    };
    let light_offset = if s.normalize_light {
        mean(s.lightness)
    } else {
        0.0
    };
    let grey_norm = if s.normalize_grey && normalisable(s.grey) {
        s.grey[0] + s.grey[1] + s.grey[2]
    } else {
        1.0
    };

    // darktable forces CAT16 for the lights it derives from multipliers, through
    // `_check_if_close_to_daylight`.
    let adaptation = if matches!(
        s.illuminant,
        Illuminant::Camera | Illuminant::FromWhiteBalance
    ) {
        Adaptation::Cat16
    } else {
        s.adaptation
    };

    let [mut x, mut y] = illuminant_xy(s, camera);
    if x + y > MAX_XY_SUM {
        let scale = MAX_XY_SUM / (x + y);
        (x, y) = (x * scale, y * scale);
    }

    let rgb_to_xyz = profile.rgb_to_xyz_d50;
    let xyz_to_rgb = profile.xyz_d50_to_rgb;
    let cone = adaptation.xyz_to_lms();
    // darktable `_loop_switch`'s matrices, and where its second and third switches go.
    let (to_lms, mix_to_xyz, to_space, from_space) = match adaptation {
        Adaptation::LinearBradford | Adaptation::Cat16 => (
            mul(&cone, &rgb_to_xyz),
            mul(&adaptation.lms_to_xyz(), &mix),
            cone,
            adaptation.lms_to_xyz(),
        ),
        Adaptation::FullBradford => (
            rgb_to_xyz,
            mul(&adaptation.lms_to_xyz(), &mix),
            cone,
            adaptation.lms_to_xyz(),
        ),
        Adaptation::Xyz => (rgb_to_xyz, mix, cone, cone),
        Adaptation::Rgb => (
            apertrust_color::adaptation::IDENTITY,
            mul(&rgb_to_xyz, &mix),
            xyz_to_rgb,
            rgb_to_xyz,
        ),
    };

    let compression = if s.gamut == 0.0 { 0.0 } else { 1.0 / s.gamut };
    if !compression.is_finite() {
        return Err(not_ported("gamut too small for a finite compression"));
    }
    let negative_distance = if compression.fract() != 0.0 {
        NegativeDistance::Neutral
    } else if (compression / 2.0).fract() == 0.0 {
        NegativeDistance::Even
    } else {
        NegativeDistance::Odd
    };

    Ok(Prepared {
        to_lms,
        mix_to_xyz,
        cone,
        to_space,
        from_space,
        to_rgb: xyz_to_rgb,
        d50: adaptation.d50(),
        saturation: s.saturation.map(|v| -v + sat_offset),
        lightness: s.lightness.map(|v| v - light_offset),
        grey: s.grey.map(|v| v / grey_norm),
        x,
        y,
        compression,
        clip: s.clip,
        adaptation,
        apply_grey: s.grey.iter().any(|&v| v != 0.0),
        negative_distance,
    })
}

/// What darktable's `reload_defaults` looks at in the image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DefaultsFor<'a> {
    /// An image that is not a raw: darktable's introspection defaults, with the module
    /// off.
    NotRaw,
    /// A monochrome raw: darktable's plain channel mixer.
    MonochromeRaw,
    /// A colour raw (darktable's `dt_image_is_matrix_correction_supported`), with what
    /// its camera's illuminant needs, if it has a matrix and as-shot multipliers.
    ColourRaw(Option<&'a CameraWhite>),
}

/// The settings an unedited image starts from, as darktable's `reload_defaults` gives them
/// (the spec's Defaults; decision 27). A colour raw stores the light its as-shot
/// multipliers neutralise in x and y (`find_illuminant_xy_from_as_shot_coeffs` with no
/// correction), or darktable's 0.333, 0.333 where none resolves; its correlated colour
/// temperature as `_check_if_close_to_daylight` gives it; CAT16; and the illuminant From
/// White balance where the light resolves, unsnapped, else the model
/// `_check_if_close_to_daylight` describes the stored light with: daylight or Planckian
/// where either lies within 0.005 of it in darktable's UCS, custom otherwise. A monochrome
/// raw gets darktable's plain channel mixer, the pipeline's illuminant without adaptation;
/// any other image the introspection defaults.
pub fn image_defaults(image: DefaultsFor) -> Settings {
    let mut settings = Settings::DEFAULT;
    let camera = match image {
        DefaultsFor::NotRaw => return settings,
        DefaultsFor::MonochromeRaw => {
            settings.illuminant = Illuminant::Pipe;
            settings.adaptation = Adaptation::Rgb;
            return settings;
        }
        DefaultsFor::ColourRaw(camera) => camera,
    };
    let light = camera.and_then(|camera| {
        illuminants::as_shot_illuminant_xy(&camera.xyz_to_camera, camera.as_shot, [1.0; 3])
    });
    if let Some([x, y]) = light {
        (settings.x, settings.y) = (x, y);
    }
    let (temperature, model) = illuminants::closest_cct_model(settings.x, settings.y);
    let (min, max) = illuminants::TEMPERATURE_RANGE;
    settings.illuminant = if light.is_some() {
        Illuminant::FromWhiteBalance
    } else {
        model
    };
    settings.temperature = temperature.clamp(min, max);
    settings.adaptation = Adaptation::Cat16;
    settings
}

/// darktable's D50 chromaticity, the `pipe` illuminant.
pub const PIPE_XY: [f32; 2] = D50_XY;

#[cfg(test)]
mod tests;
