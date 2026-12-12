// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2018-2026  darktable developers (ported from src/iop/toneequal.c)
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

//! Tone equalizer: setup for the `toneequal` kernel, ported from darktable's
//! `commit_params()`, `modify_roi_in()` and `get_channels_factors()`, with the band fit,
//! darktable's `pseudo_solve()` in f32, solved in f64 instead, and the mask's passes. The
//! curve and its fit are `apertrust-color`'s (`tone_equalizer`), which the tool's band
//! graph draws too (decision 65). See `docs/ports/toneequal.md`.

use apertrust_color::gaussian::Deriche;
use apertrust_color::tone_equalizer::{self, Curve};
pub use apertrust_color::tone_equalizer::{BAND_CENTRES, CURVE_CENTRES, fit};
use apertrust_plugin::{
    Binding, Histogram, NotPorted, Pass, PassKind, Percentile, PlaceStats, ReadoutPass,
    ReadoutPlace, Resource, Scratch,
};

/// darktable's `smoothing` slider, σ of the curve's Gaussians in EV: `√2^(1 + s)` for
/// `s` in -2.33 to 1.67, soft from -1 to 1, so 1 to 2. darktable's introspection gives
/// the field no range; the schema takes the slider's, its ends exactly as darktable's
/// `smoothing_callback` computes them in f32, `powf(M_SQRT2_F, 1.0f + s)`, correctly
/// rounded.
pub const SMOOTHING_MIN: f32 = 0.6306887;
pub const SMOOTHING_MAX: f32 = 2.5227547;

/// darktable `dt_iop_toneequalizer_filter_t`: how the mask is smoothed before the curve
/// reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    /// `DT_TONEEQ_NONE`, "no": the estimator per pixel, a tone curve by brightness.
    None,
    /// `DT_TONEEQ_AVG_GUIDED`, "averaged guided filter".
    AveragedGuided,
    /// `DT_TONEEQ_GUIDED`, "guided filter".
    Guided,
    /// `DT_TONEEQ_AVG_EIGF`, "averaged EIGF".
    AveragedEigf,
    /// `DT_TONEEQ_EIGF`, "EIGF", the exposure-independent guided filter, darktable's
    /// default.
    Eigf,
}

impl Filter {
    pub fn from_darktable(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::None),
            1 => Some(Self::AveragedGuided),
            2 => Some(Self::Guided),
            3 => Some(Self::AveragedEigf),
            4 => Some(Self::Eigf),
            _ => None,
        }
    }

    pub fn to_darktable(self) -> i32 {
        match self {
            Self::None => 0,
            Self::AveragedGuided => 1,
            Self::Guided => 2,
            Self::AveragedEigf => 3,
            Self::Eigf => 4,
        }
    }
}

/// darktable `dt_iop_luminance_mask_method_t` (`src/common/luminance_mask.h`): how a
/// pixel's RGB becomes its mask value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estimator {
    /// `DT_TONEEQ_MEAN`, "RGB average": `(R + G + B) / 3`.
    Average,
    /// `DT_TONEEQ_LIGHTNESS`, "HSL lightness": `(max + min) / 2`.
    Lightness,
    /// `DT_TONEEQ_VALUE`, "HSV value / RGB max": `max(R, G, B)`.
    Value,
    /// `DT_TONEEQ_NORM_1`, "RGB sum": `|R| + |G| + |B|`.
    Sum,
    /// `DT_TONEEQ_NORM_2`, "RGB euclidean norm", darktable's default.
    EuclideanNorm,
    /// `DT_TONEEQ_NORM_POWER`, "RGB power norm": `Σ|c|³ / Σc²`.
    PowerNorm,
    /// `DT_TONEEQ_GEOMEAN`, "RGB geometric mean": `|R·G·B|^(1/3)`.
    GeometricMean,
}

impl Estimator {
    pub const ALL: [Self; 7] = [
        Self::Average,
        Self::Lightness,
        Self::Value,
        Self::Sum,
        Self::EuclideanNorm,
        Self::PowerNorm,
        Self::GeometricMean,
    ];

    pub fn from_darktable(value: i32) -> Option<Self> {
        Self::ALL.get(usize::try_from(value).ok()?).copied()
    }

    pub fn to_darktable(self) -> i32 {
        Self::ALL.iter().position(|&e| e == self).expect("in ALL") as i32
    }
}

/// The module's settings: darktable params version 2, field for field.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// The bands' gains in EV, at mask -8 EV to 0 EV ([`BAND_CENTRES`]): darktable's
    /// `noise`, `ultra_deep_blacks`, `deep_blacks`, `blacks`, `shadows`, `midtones`,
    /// `highlights`, `whites` and `speculars`, whose names are not the bands' labels
    /// below -2 EV (`docs/ports/toneequal.md`, Parameters).
    pub bands: [f32; 9],
    /// The mask filter's diameter, percent of the image's longer side.
    pub blending: f32,
    /// σ of the curve's Gaussians, EV.
    pub smoothing: f32,
    /// The filter's edge refinement; its regularisation is the inverse.
    pub feathering: f32,
    /// The filter guide's posterisation step, EV; 0 off.
    pub quantization: f32,
    /// EV; the guided filter and EIGF only.
    pub contrast_boost: f32,
    /// EV the mask is moved by before the curve reads it.
    pub exposure_boost: f32,
    pub details: Filter,
    pub method: Estimator,
    pub iterations: i32,
}

impl Settings {
    /// darktable's defaults (its introspection's; it has no `reload_defaults`), its
    /// filter EIGF.
    pub fn defaults() -> Self {
        Self {
            bands: [0.0; 9],
            blending: 5.0,
            smoothing: std::f32::consts::SQRT_2,
            feathering: 1.0,
            quantization: 0.0,
            contrast_boost: 0.0,
            exposure_boost: 0.0,
            details: Filter::Eigf,
            method: Estimator::EuclideanNorm,
            iterations: 1,
        }
    }
}

/// Directions in band space, EV per unit, one per derivative output: the band gains
/// move by `t_k · directions[k]`, and the derivative entry points differentiate
/// against `t` at 0.
pub type Directions = [[f32; 9]; 4];

/// The four directions `prepare` chooses until a binding gives its own: the -6, -4,
/// -2 and 0 EV bands alone (`deep_blacks`, `shadows`, `highlights`, `speculars`).
pub const DEFAULT_DIRECTIONS: Directions = {
    let mut directions = [[0.0; 9]; 4];
    directions[0][2] = 1.0;
    directions[1][4] = 1.0;
    directions[2][6] = 1.0;
    directions[3][8] = 1.0;
    directions
};

/// Where the operation runs, for the mask's filter: darktable's radius comes from the
/// image at full resolution, the grid from the whole image at the pipe's scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometry {
    /// darktable's `piece->iwidth` and `iheight`, which its radius is measured on: the
    /// pipe's input at full resolution, for a raw its readout before rawprepare's crop.
    pub full: [u32; 2],
    /// Pixels at the pipe's scale per pixel at full resolution.
    pub scale: f32,
    /// The whole image at the pipe's scale, which the mask covers in every pipe
    /// (decision 15), or before a geometry that keeps part of it, as crop's window, that
    /// part (decision 16).
    pub whole: [u32; 2],
    /// The part of it the operation's input holds: all of it, or an export's tile.
    pub input: [u32; 2],
    /// Where `whole` lies in the operation's stage at the pipe's scale: 0 for the whole
    /// stage, the window's corner before such a geometry.
    pub corner: [u32; 2],
}

impl Geometry {
    /// The whole image at full resolution.
    pub fn full(width: u32, height: u32) -> Self {
        Self {
            full: [width, height],
            scale: 1.0,
            whole: [width, height],
            input: [width, height],
            corner: [0, 0],
        }
    }
}

/// What the kernel needs besides the image: the curve, and the mask. The correction for
/// a mask at `E` EV is darktable's curve, `clamp(Σ weights_j G_j, 0.25, 4)` with
/// `G_j = exp(-(E - ν_j)² · inverse_denominator)` for the [`CURVE_CENTRES`] ν_j.
#[derive(Debug, Clone, PartialEq)]
pub struct Prepared {
    pub weights: [f32; 8],
    /// `1 / (2σ²)`, σ the smoothing.
    pub inverse_denominator: f32,
    /// The derivative of `weights` along each of the directions.
    pub directions: [[f32; 8]; 4],
    pub mask: Mask,
    /// Whether `main` shows the mask in place of the curve's output: darktable's display of
    /// the exposure mask, the View `zones` (decision 107). Set by `prepare` from the image
    /// context, in the viewport's plans alone.
    pub zones: bool,
}

/// How the mask is built: darktable's `compute_luminance_mask()` settings, from
/// `commit_params()` and `modify_roi_in()`.
#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    pub method: Estimator,
    /// [`Filter::None`], [`Filter::AveragedEigf`] or [`Filter::Eigf`].
    pub filter: Filter,
    pub iterations: u32,
    /// darktable's `exposure_boost`, linear: `2^exposure_boost`.
    pub exposure_boost: f32,
    /// `luminance_mask()`'s fulcrum and contrast: 2^-4 and `2^contrast_boost` for
    /// EIGF, 0 and 1 for the others, which compensate no contrast.
    pub fulcrum: f32,
    pub contrast_boost: f32,
    /// The filter's regularisation, `1 / feathering`: darktable's `d->feathering`.
    pub feathering: f32,
    /// The guide's quantisation step, EV; 0 for none.
    pub quantization: f32,
    /// The part of the image the operation's input holds, [`Geometry::input`], which the
    /// readout counts.
    pub input: [u32; 2],
    /// The filter's grid; `None` without a filter.
    pub grid: Option<Grid>,
}

/// EIGF's grid (`fast_eigf_surface_blur()`) for the whole image at the pipe's scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// The whole image at the pipe's scale, W × H, or the window of it, and the part the
    /// input holds.
    pub whole: [u32; 2],
    pub input: [u32; 2],
    /// The window's corner in the stage at the pipe's scale, 0 without one.
    pub corner: [u32; 2],
    /// darktable's radius, truncated at full resolution, times the pipe's scale: EIGF's
    /// `sigma` (decision 15).
    pub sigma: f32,
    /// The grid, w × h: `(size_t)(W / scaling)` with `scaling = clamp(sigma, 1, 4)`, at
    /// least 1 on each side.
    pub size: [u32; 2],
    /// The Gaussian's σ on the grid, `max(sigma / scaling, 1)`, and its coefficients.
    pub grid_sigma: f32,
    pub deriche: Deriche,
}

impl Grid {
    /// The range pass's workgroups across, and in all.
    fn partials(&self) -> (u32, u32) {
        let [across, down] = self.size.map(|side| side.div_ceil(WORKGROUP));
        (across, across * down)
    }
}

/// darktable `modify_roi_in()`'s radius for `blending` percent of the longer side of
/// `full`, at full resolution: `(int)((diameter - 1) / 2)`.
pub fn radius(blending: f32, full: [u32; 2]) -> i32 {
    let diameter = blending / 100.0 * full[0].max(full[1]) as f32;
    ((diameter - 1.0) / 2.0) as i32
}

/// darktable `CONTRAST_FULCRUM`, 2^-4: where EIGF's contrast compensation pivots.
const CONTRAST_FULCRUM: f32 = 0.0625;

/// Bytes of `ToneEqualParams`, the curve, in the kernel's parameters after the pass
/// header.
pub const CURVE_SIZE: usize = 176;
/// Bytes of `MaskParams`, which follow it.
pub const MASK_SIZE: usize = 112;
/// Bytes of the kernel's parameters after the pass header.
pub const PARAMS_SIZE: usize = CURVE_SIZE + MASK_SIZE;

/// The kernels' workgroup side.
const WORKGROUP: u32 = 16;
/// The pixels across and down one invocation of the readouts counts, as `COUNT_BLOCK` in
/// the kernel.
const COUNT_BLOCK: u32 = 4;
/// The pixels across and down one workgroup of the readouts counts, as `COUNT_SIDE` in the
/// kernel.
const COUNT_SIDE: u32 = COUNT_BLOCK * WORKGROUP;

/// The scratch buffers, in the order of the kernel's bindings 10 to 17.
const SAMPLES: usize = 0;
const PARTIALS: usize = 1;
const RANGES: usize = 2;
const COLUMNS_GUIDE: usize = 3;
const COLUMNS_MASK: usize = 4;
const STATISTICS_GUIDE: usize = 5;
const STATISTICS_MASK: usize = 6;
const MASK: usize = 7;
const SCRATCH: usize = 8;
/// A scratch buffer the settings leave unused: bound, never read.
const UNUSED: u64 = 16;

impl Prepared {
    /// The output pass's parameters: little-endian `ToneEqualParams`, then `MaskParams`,
    /// in the kernel's field order.
    pub fn params(&self) -> Vec<u8> {
        let mut bytes = self.curve_params();
        bytes.extend(self.mask_params());
        debug_assert_eq!(bytes.len(), PARAMS_SIZE);
        bytes
    }

    /// The mask's passes' parameters: zeros in place of the curve, then `MaskParams`, so
    /// a band's change leaves them as they are (decision 15).
    pub fn whole_image_params(&self) -> Vec<u8> {
        let mut bytes = vec![0; CURVE_SIZE];
        bytes.extend(self.mask_params());
        bytes
    }

    fn curve_params(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(PARAMS_SIZE);
        let mut put = |word: [u8; 4]| bytes.extend_from_slice(&word);
        for vector in std::iter::once(self.weights).chain(self.directions) {
            for v in vector {
                put(v.to_le_bytes());
            }
        }
        put(self.inverse_denominator.to_le_bytes());
        put(u32::from(self.zones).to_le_bytes());
        for _ in 0..2 {
            put(0u32.to_le_bytes());
        }
        debug_assert_eq!(bytes.len(), CURVE_SIZE);
        bytes
    }

    fn mask_params(&self) -> Vec<u8> {
        let mask = &self.mask;
        let grid = mask.grid;
        let (across, partials) = grid.map_or((0, 0), |grid| grid.partials());
        let [width, height] = grid.map_or([0; 2], |grid| grid.whole);
        let [grid_width, grid_height] = grid.map_or([0; 2], |grid| grid.size);
        let [input_width, input_height] = mask.input;
        let [window_x, window_y] = grid.map_or([0; 2], |grid| grid.corner);
        let d = grid.map_or(Deriche::new(1.0), |grid| grid.deriche);
        let mut words: Vec<[u8; 4]> = Vec::with_capacity(MASK_SIZE / 4);
        let uint = |v: u32| v.to_le_bytes();
        let float = |v: f32| v.to_le_bytes();
        words.extend([
            uint(mask.method.to_darktable() as u32),
            uint(mask.filter.to_darktable() as u32),
            uint(mask.iterations),
            uint(u32::from(mask.quantization != 0.0)),
            float(mask.exposure_boost),
            float(mask.fulcrum),
            float(mask.contrast_boost),
            float(mask.feathering),
            float(mask.quantization),
            uint(across),
            uint(partials),
            uint(0),
            uint(width),
            uint(height),
            uint(grid_width),
            uint(grid_height),
            uint(input_width),
            uint(input_height),
            uint(window_x),
            uint(window_y),
        ]);
        words.extend([d.a0, d.a1, d.a2, d.a3, d.b1, d.b2, d.coefp, d.coefn].map(float));
        let bytes = words.concat();
        debug_assert_eq!(bytes.len(), MASK_SIZE);
        bytes
    }

    /// The passes, in order (`slang/toneequal.slang`): without a filter, `main` alone;
    /// with EIGF the mask's whole-image passes first, then `main`, which reads their
    /// result. Only the first whole-image pass reads the input, so they are one run, and
    /// an export's tiles take two rounds (decision 15).
    pub fn passes(&self) -> Vec<Pass> {
        let main = self.pass(
            "main",
            PassKind::PerPixel,
            None,
            &[
                (0, Resource::Input),
                (1, Resource::Output),
                (15, Resource::Scratch(STATISTICS_GUIDE)),
                (16, Resource::Scratch(STATISTICS_MASK)),
                (17, Resource::Scratch(MASK)),
            ],
        );
        let Some(grid) = self.mask.grid else {
            return vec![main];
        };
        let [w, h] = grid.size;
        let samples = Some([w, h]);
        let lines = |count: u32| Some([WORKGROUP, count.div_ceil(WORKGROUP)]);
        let scratch = |binding: u32, index: usize| (binding, Resource::Scratch(index));
        let whole = |entry_point, size, bindings: &[(u32, Resource)]| {
            self.pass(entry_point, PassKind::Reduction, size, bindings)
        };
        let iterating = self.mask.iterations > 1;
        let mut passes = Vec::new();
        if iterating {
            // The compensated mask at W × H, from the input; in a tile, its part.
            passes.push(whole(
                "eigf_mask",
                None,
                &[(0, Resource::Input), scratch(17, MASK)],
            ));
        }
        for iteration in 0..self.mask.iterations {
            passes.push(if iterating {
                whole(
                    "eigf_downsample_mask",
                    samples,
                    &[scratch(17, MASK), scratch(10, SAMPLES)],
                )
            } else {
                whole(
                    "eigf_downsample",
                    samples,
                    &[(0, Resource::Input), scratch(10, SAMPLES)],
                )
            });
            passes.extend([
                whole(
                    "eigf_range_partial",
                    samples,
                    &[scratch(10, SAMPLES), scratch(11, PARTIALS)],
                ),
                // One workgroup.
                whole(
                    "eigf_range",
                    Some([WORKGROUP, WORKGROUP]),
                    &[scratch(11, PARTIALS), scratch(12, RANGES)],
                ),
                whole(
                    "eigf_columns",
                    lines(w),
                    &[
                        scratch(10, SAMPLES),
                        scratch(12, RANGES),
                        scratch(13, COLUMNS_GUIDE),
                        scratch(14, COLUMNS_MASK),
                    ],
                ),
                whole(
                    "eigf_rows",
                    lines(h),
                    &[
                        scratch(12, RANGES),
                        scratch(13, COLUMNS_GUIDE),
                        scratch(14, COLUMNS_MASK),
                        scratch(15, STATISTICS_GUIDE),
                        scratch(16, STATISTICS_MASK),
                    ],
                ),
            ]);
            if iteration + 1 < self.mask.iterations {
                passes.push(whole(
                    "eigf_blend",
                    Some(grid.whole),
                    &[
                        scratch(15, STATISTICS_GUIDE),
                        scratch(16, STATISTICS_MASK),
                        scratch(17, MASK),
                    ],
                ));
            }
        }
        passes.push(main);
        passes
    }

    /// The readouts' passes: `mask_histogram` (decision 19), the mask at each pixel of the
    /// input as `main` computes it, counted into darktable's 512 bins; and `mask_at`
    /// (decision 139), the mask read at [`MASK_AT_PLACES`] places, a point's 3 × 3 read and
    /// each workgroup's count, sum, least and greatest of an area's zones. Both take 4 × 4
    /// pixels an invocation over the whole input, with the mask's uniforms alone, so a
    /// band's change leaves their keys alone.
    pub fn readouts(&self) -> Vec<ReadoutPass> {
        let [width, height] = self.mask.input;
        let size = Some([width.div_ceil(COUNT_BLOCK), height.div_ceil(COUNT_BLOCK)]);
        let bindings = [
            (0, Resource::Input),
            (15, Resource::Scratch(STATISTICS_GUIDE)),
            (16, Resource::Scratch(STATISTICS_MASK)),
            (17, Resource::Scratch(MASK)),
            (18, Resource::Readout),
        ];
        let readout = |id, bindings: &[(u32, Resource)], words| ReadoutPass {
            id,
            pass: Pass {
                params: self.whole_image_params(),
                ..self.pass(id, PassKind::PerPixel, size, bindings)
            },
            words,
        };
        let groups = width.div_ceil(COUNT_SIDE) * height.div_ceil(COUNT_SIDE);
        let (header, partial) = (MASK_AT_HEADER as u32, MASK_AT_PARTIAL as u32);
        let mask_at = [bindings.as_slice(), &[(19, Resource::ReadoutPlaces)]].concat();
        vec![
            readout(MASK_HISTOGRAM, &bindings, HISTOGRAM_BINS as u32),
            readout(
                MASK_AT,
                &mask_at,
                MASK_AT_PLACES * (header + groups * partial),
            ),
        ]
    }

    /// A pass of `entry_point` binding the uniforms and `bindings`: the output pass's
    /// parameters for `main`, the mask's alone for the whole-image passes.
    fn pass(
        &self,
        entry_point: &'static str,
        kind: PassKind,
        size: Option<[u32; 2]>,
        bindings: &[(u32, Resource)],
    ) -> Pass {
        let params = match kind {
            PassKind::Reduction => self.whole_image_params(),
            _ => self.params(),
        };
        Pass {
            entry_point,
            kind,
            params,
            tables: Vec::new(),
            bindings: [(2, Resource::Uniforms)]
                .iter()
                .chain(bindings)
                .map(|&(binding, resource)| Binding::new(binding, resource))
                .collect(),
            size,
            strips: None,
        }
    }

    /// The scratch buffers, in bytes, each in the order of the kernel's bindings 10 to
    /// 17: those the settings do not need are 16 bytes, bound and never read, so `main`
    /// binds the same buffers in every mode.
    pub fn scratch(&self) -> Vec<Scratch> {
        let mut bytes = [UNUSED; SCRATCH];
        if let Some(grid) = self.mask.grid {
            let cells = u64::from(grid.size[0]) * u64::from(grid.size[1]);
            let float2 = cells * 8;
            let (_, partials) = grid.partials();
            bytes[SAMPLES] = float2;
            bytes[PARTIALS] = u64::from(partials) * 32;
            bytes[RANGES] = 32;
            bytes[COLUMNS_GUIDE] = float2;
            bytes[STATISTICS_GUIDE] = float2;
            if self.mask.quantization != 0.0 {
                bytes[COLUMNS_MASK] = float2;
                bytes[STATISTICS_MASK] = float2;
            }
            if self.mask.iterations > 1 {
                bytes[MASK] = u64::from(grid.whole[0]) * u64::from(grid.whole[1]) * 4;
            }
        }
        bytes.map(|bytes| Scratch { bytes }).to_vec()
    }

    /// The correction for a mask at `exposure` EV, clamped to the curve's range, as the
    /// kernel computes it, in f64: for tests.
    pub fn correction(&self, exposure: f64) -> f64 {
        let curve = Curve {
            weights: self.weights,
            inverse_denominator: self.inverse_denominator,
        };
        curve.gain(exposure)
    }
}

const OPERATION: &str = "toneequal";

/// darktable's `commit_params` and `modify_roi_in` for the image `geometry` describes,
/// with the four default gradient directions.
pub fn prepare(settings: &Settings, geometry: &Geometry) -> Result<Prepared, NotPorted> {
    prepare_with_directions(settings, geometry, &DEFAULT_DIRECTIONS)
}

/// [`prepare`] with the derivative entry points' four directions in band space.
pub fn prepare_with_directions(
    settings: &Settings,
    geometry: &Geometry,
    directions: &Directions,
) -> Result<Prepared, NotPorted> {
    let mask = mask(settings, geometry)?;
    // darktable's linear gains, exp2f of the bands' EV, fitted as the module's graph draws
    // them. The schema's smoothing range never fails the fit; darktable's own message for a
    // curve that does is "the interpolation is unstable".
    let curve = Curve::new(&settings.bands, settings.smoothing).ok_or(UNSTABLE)?;
    let sigma = f64::from(settings.smoothing);
    let gains = settings.bands.map(|ev| f64::from(ev).exp2());
    // The weights are linear in the gains, so their derivative along a direction v is
    // the fit of ln 2 · gain_i · v_i.
    let mut along = [[0.0; 8]; 4];
    for (weights, direction) in along.iter_mut().zip(directions) {
        let rhs: [f64; 9] =
            std::array::from_fn(|i| std::f64::consts::LN_2 * gains[i] * f64::from(direction[i]));
        *weights = to_f32(tone_equalizer::fit(sigma, &rhs).ok_or(UNSTABLE)?);
    }
    Ok(Prepared {
        weights: curve.weights,
        inverse_denominator: curve.inverse_denominator,
        directions: along,
        mask,
        zones: false,
    })
}

/// A curve smoothing whose fit fails: none in the schema's range does.
const UNSTABLE: NotPorted = NotPorted {
    operation: OPERATION,
    what: "a curve smoothing whose fit fails",
};

/// The mask's settings, darktable's `commit_params()`, and for EIGF its grid: the radius
/// from the image at full resolution, truncated there as `modify_roi_in()` truncates it,
/// times the pipe's scale, unrounded, as EIGF's `sigma` (decision 15), and
/// `fast_eigf_surface_blur()`'s downscaling and σ on the grid from it.
fn mask(settings: &Settings, geometry: &Geometry) -> Result<Mask, NotPorted> {
    let (fulcrum, contrast_boost) = match settings.details {
        Filter::None | Filter::AveragedEigf => (0.0, 1.0),
        Filter::Eigf => (CONTRAST_FULCRUM, settings.contrast_boost.exp2()),
        Filter::Guided | Filter::AveragedGuided => {
            return Err(NotPorted {
                operation: OPERATION,
                what: "the guided filter",
            });
        }
    };
    let grid = (settings.details != Filter::None).then(|| {
        let sigma = radius(settings.blending, geometry.full) as f32 * geometry.scale;
        let scaling = sigma.clamp(1.0, 4.0);
        let grid_sigma = (sigma / scaling).max(1.0);
        // darktable's grid is empty below 4 pixels; at least 1, as master's OpenCL path.
        let size = geometry
            .whole
            .map(|side| ((side as f32 / scaling) as u32).max(1));
        Grid {
            whole: geometry.whole,
            input: geometry.input,
            corner: geometry.corner,
            sigma,
            size,
            grid_sigma,
            deriche: Deriche::new(grid_sigma),
        }
    });
    Ok(Mask {
        method: settings.method,
        filter: settings.details,
        iterations: settings.iterations.max(1) as u32,
        exposure_boost: settings.exposure_boost.exp2(),
        fulcrum,
        contrast_boost,
        feathering: 1.0 / settings.feathering,
        quantization: settings.quantization,
        input: geometry.input,
        grid,
    })
}

fn to_f32(values: [f64; 8]) -> [f32; 8] {
    values.map(|v| v as f32)
}

/// The readout of the mask's histogram, by its id: the tone equalizer's graph and its
/// Zones strip draw it, and Fit zones reads its percentiles (decisions 19 and 137).
pub const MASK_HISTOGRAM: &str = "mask_histogram";
/// The readout of the mask at places, by its id: the zone at the pointer and at a place a
/// click or a drag fixes, for the tool's Adjust on the photo (decision 139).
pub const MASK_AT: &str = "mask_at";
/// The places one pass of `mask_at` reads, the pointer's and the fixed one, as
/// `MASK_AT_PLACES` in the kernel.
pub const MASK_AT_PLACES: u32 = 2;
/// `mask_at`'s words for each place's kind and a point's read, as in the kernel.
const MASK_AT_HEADER: usize = 2;
/// `mask_at`'s words for each workgroup's count, sum, least and greatest of an area's
/// zones, as in the kernel.
const MASK_AT_PARTIAL: usize = 4;
/// The view of the mask, by its id: the Viewer shows darktable's display of the exposure
/// mask in grey while the tool's Show zones is on (decision 107; docs/ports/toneequal.md,
/// Mask display).
pub const ZONES: &str = "zones";
/// darktable's extended histogram, `2 * UI_SAMPLES` bins over -10 to +6 EV, which the
/// readout counts.
pub const HISTOGRAM_BINS: usize = 512;
/// darktable's `UI_SAMPLES`: the graph's bins over -8 to 0 EV.
pub const GRAPH_BINS: usize = 256;
/// The graph's range, darktable's bands' ends.
pub const GRAPH_RANGE: [f32; 2] = [-8.0, 0.0];
/// The percentiles darktable's wands and warnings read, its "deciles".
pub const FIRST_PERCENTILE: f32 = 0.05;
pub const LAST_PERCENTILE: f32 = 0.95;

/// darktable's `compute_log_histogram_and_stats` on the counts of its extended histogram:
/// the 5th and 95th percentiles, the first bin from each end where the population reaches
/// `(int)(N · 0.05f)` and `(int)(N · (1 − 0.95f))`, as EV by `16 k / 511 − 10`; and the
/// 512 bins remapped into the graph's 256 over -8 to 0 EV, each bin's EV from the same
/// formula, so the end bins hold what lies beyond. `None` for counts of another size.
pub fn mask_histogram(counts: &[u32]) -> Option<Histogram> {
    if counts.len() != HISTOGRAM_BINS {
        return None;
    }
    let pixels: u64 = counts.iter().map(|&count| u64::from(count)).sum();
    // darktable's int arithmetic, in i64 so no photo's pixels overflow it.
    let n = pixels as f32;
    let first = (n * FIRST_PERCENTILE) as i64;
    let last = (n * (1.0 - LAST_PERCENTILE)) as i64;
    let reaches = |bins: &mut dyn Iterator<Item = usize>, target: i64| {
        let mut population = 0i64;
        for k in bins {
            let before = population;
            population += i64::from(counts[k]);
            if before < target && target <= population {
                return k;
            }
        }
        0
    };
    // darktable's EV of a bin, in double, stored as a float.
    let ev = |k: usize| (16.0 * k as f64 / (HISTOGRAM_BINS - 1) as f64 - 10.0) as f32;
    let first_at = reaches(&mut (0..HISTOGRAM_BINS), first);
    let last_at = reaches(&mut (0..HISTOGRAM_BINS).rev(), last);
    let mut graph = vec![0u32; GRAPH_BINS];
    for (k, &count) in counts.iter().enumerate() {
        let at = ((ev(k) + 8.0) / 8.0 * GRAPH_BINS as f32) as i32;
        graph[at.clamp(0, GRAPH_BINS as i32 - 1) as usize] += count;
    }
    Some(Histogram {
        range: GRAPH_RANGE,
        channels: vec![graph],
        pixels,
        percentiles: vec![
            Percentile {
                share: FIRST_PERCENTILE,
                value: ev(first_at),
            },
            Percentile {
                share: LAST_PERCENTILE,
                value: ev(last_at),
            },
        ],
    })
}

/// `mask_at`'s counts decoded (decision 139): for each place, in order, a point's zone,
/// the `log2` of darktable's 3 × 3 read as its cursor takes it (`toneequal.c`,
/// `_luminance_from_module_buffer`), its three stats that one value; an area's pixels'
/// least, mean and greatest zone, its workgroups' partials folded in their order, the sum
/// in f64; `None` for a place missed, a point off the input, or an area with no pixel in
/// it. `None` for counts of a size no pass gives.
pub fn mask_at(words: &[u32]) -> Option<Vec<Option<PlaceStats>>> {
    let places = MASK_AT_PLACES as usize;
    let (header, partials) = words.split_at_checked(places * MASK_AT_HEADER)?;
    let (partials, []) = partials.as_chunks::<MASK_AT_PARTIAL>() else {
        return None;
    };
    if partials.is_empty() || !partials.len().is_multiple_of(places) {
        return None;
    }
    let groups = partials.len() / places;
    let read = |(place, &[kind, point]): (usize, &[u32; MASK_AT_HEADER])| match kind {
        ReadoutPlace::POINT => {
            let zone = f32::from_bits(point).log2();
            Some(PlaceStats {
                mean: zone,
                min: zone,
                max: zone,
            })
        }
        ReadoutPlace::AREA => {
            let mut count = 0u64;
            let (mut sum, mut min, mut max) = (0.0f64, f32::INFINITY, f32::NEG_INFINITY);
            for &[n, total, least, greatest] in &partials[place * groups..(place + 1) * groups] {
                if n == 0 {
                    continue;
                }
                count += u64::from(n);
                sum += f64::from(f32::from_bits(total));
                min = min.min(f32::from_bits(least));
                max = max.max(f32::from_bits(greatest));
            }
            (count > 0).then(|| PlaceStats {
                mean: (sum / count as f64) as f32,
                min,
                max,
            })
        }
        _ => None,
    };
    let (header, []) = header.as_chunks::<MASK_AT_HEADER>() else {
        unreachable!("split at a whole number of places");
    };
    Some(header.iter().enumerate().map(read).collect())
}

#[cfg(test)]
mod tests;
