// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2020-2026  darktable developers (ported from src/iop/sigmoid.c)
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

//! Sigmoid: setup for the `sigmoid` kernel, ported from darktable's `commit_params()` and
//! `_calculate_adjusted_primaries()`. See `docs/ports/sigmoid.md`.
//!
//! The curve is `apertrust-color`'s `sigmoid_curve`, which Dynamic range's Sigmoid draws on
//! its strip too (decision 125), its fit in the f32 arithmetic of darktable's release
//! build (Precision). The matrices are computed in f64 and rounded once.

use apertrust_color::sigmoid_curve::{CurveSettings, STRIP_EV};
use apertrust_color::{self as color, Mat3, Mat3d, RgbSpace};
use apertrust_plugin::{Histogram, ReadoutPass};

pub use apertrust_color::sigmoid_curve::{Curve, MIDDLE_GREY, PaperExposure};

/// The colour processing (darktable `dt_iop_sigmoid_methods_type_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorProcessing {
    /// The curve on each channel, over inset and rotated primaries, with the middle
    /// channel's hue restored as far as the hue preservation says: darktable's default.
    PerChannel,
    /// The curve on the channels' mean, which scales the pixel, then its chroma compressed
    /// into the display's range.
    RgbRatio,
}

impl ColorProcessing {
    pub fn from_darktable(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::PerChannel),
            1 => Some(Self::RgbRatio),
            _ => None,
        }
    }

    /// darktable's value, the inverse of [`Self::from_darktable`].
    pub fn to_darktable(self) -> i32 {
        match self {
            Self::PerChannel => 0,
            Self::RgbRatio => 1,
        }
    }
}

/// The space whose primaries the per-channel processing insets and rotates (darktable
/// `dt_iop_sigmoid_base_primaries_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BasePrimaries {
    WorkingProfile,
    Rec2020,
    DisplayP3,
    AdobeRgb,
    Srgb,
}

impl BasePrimaries {
    pub const ALL: [Self; 5] = [
        Self::WorkingProfile,
        Self::Rec2020,
        Self::DisplayP3,
        Self::AdobeRgb,
        Self::Srgb,
    ];

    pub fn from_darktable(value: i32) -> Option<Self> {
        usize::try_from(value)
            .ok()
            .and_then(|i| Self::ALL.get(i).copied())
    }

    /// darktable's value, the inverse of [`Self::from_darktable`].
    pub fn to_darktable(self) -> i32 {
        Self::ALL.iter().position(|&b| b == self).unwrap() as i32
    }
}

/// The module's settings: darktable params version 3, field for field. The targets and
/// the hue preservation are percentages and the rotations radians, as darktable stores
/// them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub middle_grey_contrast: f32,
    pub contrast_skewness: f32,
    pub display_white_target: f32,
    pub display_black_target: f32,
    pub color_processing: ColorProcessing,
    pub hue_preservation: f32,
    /// Red, green, blue.
    pub inset: [f32; 3],
    pub rotation: [f32; 3],
    pub purity: f32,
    pub base_primaries: BasePrimaries,
}

impl Default for Settings {
    /// darktable's defaults, its introspection's: what a new instance gets (sigmoid has
    /// no `reload_defaults`) and what its auto-applied "scene-referred default" preset
    /// stores.
    fn default() -> Self {
        Self {
            middle_grey_contrast: 1.5,
            contrast_skewness: 0.0,
            display_white_target: 100.0,
            display_black_target: 0.0152,
            color_processing: ColorProcessing::PerChannel,
            hue_preservation: 100.0,
            inset: [0.0; 3],
            rotation: [0.0; 3],
            purity: 0.0,
            base_primaries: BasePrimaries::WorkingProfile,
        }
    }
}

impl Settings {
    /// The fields the curve reads.
    pub fn curve(&self) -> CurveSettings {
        CurveSettings {
            middle_grey_contrast: self.middle_grey_contrast,
            contrast_skewness: self.contrast_skewness,
            display_white_target: self.display_white_target,
            display_black_target: self.display_black_target,
        }
    }
}

/// The matrices of darktable's `_calculate_adjusted_primaries`, in f64, as `M · v`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrices {
    pub pipe_to_base: Mat3d,
    pub base_to_rendering: Mat3d,
    /// 0 where the outbound matrix is singular, which darktable refuses to invert.
    pub rendering_to_pipe: Mat3d,
}

impl Matrices {
    /// `working` is the pipeline's working space. Only the per-channel processing uses
    /// them.
    pub fn new(s: &Settings, working: &RgbSpace) -> Self {
        // darktable `_get_base_profile`: the working profile, or one of darktable's
        // built-in profiles, which for Rec2020 is the working profile's own entry.
        let base = match s.base_primaries {
            BasePrimaries::WorkingProfile => *working,
            BasePrimaries::Rec2020 => RgbSpace::LINEAR_REC2020,
            BasePrimaries::DisplayP3 => RgbSpace::DISPLAY_P3,
            BasePrimaries::AdobeRgb => RgbSpace::ADOBE_RGB,
            BasePrimaries::Srgb => RgbSpace::SRGB,
        };

        let base_out = color::inverse_d(&base.rgb_to_xyz_d50());
        // darktable skips the conversion when the base profile is the working profile.
        let (pipe_to_base, base_to_pipe) = if base == *working {
            (color::IDENTITY_D, color::IDENTITY_D)
        } else {
            let pipe_to_base = color::mul_d(&base_out, &working.rgb_to_xyz_d50());
            (pipe_to_base, color::inverse_d(&pipe_to_base))
        };

        // Base RGB read as coordinates over the base primaries, each rotated about the
        // white and moved towards it to `scaling` of its distance to the gamut's edge.
        let chromaticities = base.chromaticities();
        let to_rendering = |scaling: [f64; 3]| -> Mat3d {
            let primaries = std::array::from_fn(|i| {
                color::rotate_and_scale_primary(
                    &chromaticities,
                    scaling[i],
                    f64::from(s.rotation[i]),
                    i,
                )
            });
            let custom_to_xyz =
                color::rgb_to_xyz_from_chromaticities(primaries, chromaticities.white);
            color::mul_d(&base_out, &custom_to_xyz)
        };
        // Inbound: the inset primaries. Outbound: the inverse of the same construction with
        // the insets reduced by the purity, which restores that much purity; the rotation
        // stays.
        let base_to_rendering = to_rendering(s.inset.map(|v| 1.0 - f64::from(v)));
        // darktable inverts with `mat3SSEinv`, which refuses a singular matrix and leaves
        // `rendering_to_base` uninitialised: the white on the line through two outbound
        // primaries, turned opposite each other, or the three on one line. The setup
        // renders black there (docs/ports/sigmoid.md, Precision).
        let rendering_to_base = color::checked_inverse_d(&to_rendering(
            s.inset.map(|v| 1.0 - f64::from(s.purity) * f64::from(v)),
        ))
        .unwrap_or([[0.0; 3]; 3]);
        let rendering_to_pipe = color::mul_d(&base_to_pipe, &rendering_to_base);

        Self {
            pipe_to_base,
            base_to_rendering,
            rendering_to_pipe,
        }
    }
}

/// Everything the kernel needs, kept apart so the gradient check can move the curve's
/// coefficients in the kernel's own units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Prepared {
    pub color_processing: ColorProcessing,
    pub matrices: Matrices,
    pub curve: Curve,
    /// The hue preservation as a fraction, clamped to [0, 1] as darktable does.
    pub hue_preservation: f32,
}

/// The size of `SigmoidParams` in the kernel, after the 48-byte pass header.
pub const PARAMS_SIZE: usize = 208;

/// darktable `commit_params`, with the matrices `process()` builds.
pub fn prepare(settings: &Settings, working: &RgbSpace) -> Prepared {
    Prepared {
        color_processing: settings.color_processing,
        matrices: Matrices::new(settings, working),
        curve: Curve::new(&settings.curve()),
        hue_preservation: (0.01 * settings.hue_preservation).clamp(0.0, 1.0),
    }
}

impl Prepared {
    /// Little-endian `SigmoidParams`, field by field in the kernel's order. It sits at
    /// offset 48 of the uniform, after the pass header the engine writes. The input's size
    /// and the strip's axis, which only the readout reads, are 0.
    pub fn params(&self) -> Vec<u8> {
        let mut out = Uniform::default();
        let m = &self.matrices;
        for matrix in [m.pipe_to_base, m.base_to_rendering, m.rendering_to_pipe] {
            out.matrix(matrix);
        }
        let c = &self.curve;
        out.vec4([
            c.white_target,
            c.black_target,
            c.log2_paper_exposure,
            c.film_fog,
        ]);
        out.f32(c.film_power);
        out.f32(c.paper_power);
        out.f32(self.hue_preservation);
        out.u32(self.color_processing.to_darktable() as u32);
        out.f32(c.film_overflow);
        out.f32(c.film_underflow);
        out.u32(c.paper().to_kernel());
        out.readout(None);
        debug_assert_eq!(out.0.len(), PARAMS_SIZE);
        out.0
    }

    /// The readout's pass (decision 19): [`INPUT_HISTOGRAM`], what the curve reads of each
    /// pixel, the rendering space's channels per channel and the channels' mean with RGB
    /// ratio, log-encoded over the axis of Dynamic range's strip, [`STRIP_EV`] around middle
    /// grey, counted into [`HISTOGRAM_BINS`] bins, 4 × 4 pixels an invocation over the
    /// whole input, `input` wide and high, with [`Self::readout_params`], so the curve and
    /// the way back from the rendering space leave its key alone.
    pub fn readouts(&self, input: [u32; 2]) -> Vec<ReadoutPass> {
        let params = self.readout_params(input);
        let words = HISTOGRAM_BINS as u32;
        vec![ReadoutPass::input_count(
            INPUT_HISTOGRAM,
            params,
            input,
            COUNT_BLOCK,
            words,
        )]
    }

    /// `SigmoidParams` as the readout reads it: the matrices into the rendering space, the
    /// colour processing, the input's size, `input`, and the strip's axis, zeros elsewhere.
    pub fn readout_params(&self, input: [u32; 2]) -> Vec<u8> {
        let mut out = Uniform::default();
        let m = &self.matrices;
        for matrix in [m.pipe_to_base, m.base_to_rendering] {
            out.matrix(matrix);
        }
        // The matrix back to working RGB and the curve's coefficients.
        for _ in 0..4 {
            out.vec4([0.0; 4]);
        }
        // The powers and the hue preservation, then the colour processing.
        for _ in 0..3 {
            out.f32(0.0);
        }
        out.u32(self.color_processing.to_darktable() as u32);
        // Where the curve breaks down.
        out.f32(0.0);
        out.f32(0.0);
        out.u32(0);
        out.readout(Some(input));
        debug_assert_eq!(out.0.len(), PARAMS_SIZE);
        out.0
    }
}

/// The readout of the curve's input, by its id: the histogram Dynamic range's Sigmoid strip
/// draws behind the curve (decision 19). Its id is its own, apart from AgX's
/// `input_histogram`, since one tool declares both.
pub const INPUT_HISTOGRAM: &str = "sigmoid_input_histogram";
/// Its bins over the strip's axis, from 0 at its left to 1 at its right, as
/// `HISTOGRAM_BINS` in the kernel.
pub const HISTOGRAM_BINS: usize = 256;
/// The pixels across and down one invocation of its count, as `COUNT_BLOCK` in the kernel.
const COUNT_BLOCK: u32 = 4;

/// `sigmoid_input_histogram`'s counts decoded: its one channel, three counts a pixel in
/// their bins, darkest first, each bin's centre from `0.5 / 256` to `255.5 / 256` of the
/// strip's axis, the ends holding what lies beyond; the pixels counted, a third of the
/// counts; no percentiles. `None` for counts of another size.
pub fn input_histogram(counts: &[u32]) -> Option<Histogram> {
    Histogram::of_counts(counts, HISTOGRAM_BINS, 3)
}

#[derive(Default)]
struct Uniform(Vec<u8>);

impl Uniform {
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    fn vec4(&mut self, v: [f32; 4]) {
        debug_assert_eq!(self.0.len() % 16, 0, "vec4 must sit at a 16-byte offset");
        for c in v {
            self.f32(c);
        }
    }

    /// A matrix by rows, each a vec4.
    fn matrix(&mut self, matrix: Mat3d) {
        let matrix: Mat3 = color::to_f32(matrix);
        for row in matrix {
            self.vec4([row[0], row[1], row[2], 0.0]);
        }
    }

    /// The last five words: the input's size and the strip's axis, the log2 of its left's
    /// scene value and its span in EV, where the readout reads them, else zeros; and the
    /// padding.
    fn readout(&mut self, input: Option<[u32; 2]>) {
        let [left, right] = STRIP_EV;
        let [width, height] = input.unwrap_or([0, 0]);
        let axis = input.map_or([0.0; 2], |_| [MIDDLE_GREY.log2() + left, right - left]);
        self.u32(width);
        self.u32(height);
        self.f32(axis[0]);
        self.f32(axis[1]);
        self.f32(0.0);
    }
}

#[cfg(test)]
mod tests;
