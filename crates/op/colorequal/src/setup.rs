// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2022-2026  darktable developers (ported from src/iop/colorequal.c)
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

//! What darktable's `commit_params` and the start of `process` (`_prepare_process`)
//! derive from the parameters and the pipe's scale: the three hue curves as tables, the
//! working gamut's table, the saturation weights, the white and the filters' shifts,
//! sigmas and grids, and the passes over them. See `docs/ports/colorequal.md`.

#![allow(
    clippy::excessive_precision,
    reason = "constants are copied digit for digit from darktable"
)]

use std::f32::consts::PI;
use std::sync::{Mutex, OnceLock, PoisonError};

pub use apertrust_color::colour_equalizer::NODES;
use apertrust_color::colour_equalizer::periodic_rbf;
use apertrust_color::gaussian::Deriche;
use apertrust_color::{self as color, Mat3, WorkingProfile, ucs};
use apertrust_plugin::{
    Binding, ImageDesc, NotPorted, Pass, PassKind, Prepared, Resource, Scratch,
};

/// darktable `LUT_ELEM`: the entries of a hue-indexed table over [-π, π).
pub const LUT_SIZE: usize = color::GAMUT_LUT_SIZE;
/// darktable `SATSIZE`: the saturation weights' table holds `2 · SATSIZE + 1` entries.
pub const SATSIZE: usize = 4096;
/// darktable `SAT_EFFECT` and `BRIGHT_EFFECT`: how much a saturation or brightness
/// curve's departure from 1 changes the pixel.
pub const SAT_EFFECT: f32 = 2.0;
pub const BRIGHT_EFFECT: f32 = 8.0;
/// darktable `chroma_feathering` and `param_feathering`, `powf(10, -5)` and
/// `powf(10, -6)`: the guided filters' regularisation.
pub const CHROMA_FEATHERING: f32 = 1e-5;
pub const PARAM_FEATHERING: f32 = 1e-6;

/// The module's settings: darktable params version 4, field for field. The node
/// arrays are darktable's eight fields each, red, orange, yellow, green, cyan, blue,
/// lavender and magenta; hues and the node placement in degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    pub threshold: f32,
    pub smoothing_hue: f32,
    pub contrast: f32,
    pub white_level: f32,
    pub chroma_size: f32,
    pub param_size: f32,
    pub use_filter: bool,
    pub saturation: [f32; NODES],
    pub hue: [f32; NODES],
    pub brightness: [f32; NODES],
    pub hue_shift: f32,
}

impl Default for Settings {
    /// darktable's introspection defaults, which a new instance gets.
    fn default() -> Self {
        Self {
            threshold: 0.1,
            smoothing_hue: 1.0,
            contrast: 0.0,
            white_level: 1.0,
            chroma_size: 1.5,
            param_size: 1.0,
            use_filter: true,
            saturation: [1.0; NODES],
            hue: [0.0; NODES],
            brightness: [1.0; NODES],
            hue_shift: 0.0,
        }
    }
}

/// darktable `_init_satweights`: the logistic weight of a saturation, `2 · SATSIZE + 1`
/// entries for saturations -1 to 1, computed in f64 and stored as f32, steeper with the
/// contrast.
pub fn satweights(contrast: f32) -> Vec<f32> {
    let factor = -60.0 - 40.0 * f64::from(contrast);
    (-(SATSIZE as i32)..=SATSIZE as i32)
        .map(|i| {
            let val = 0.5 / SATSIZE as f64 * f64::from(i);
            (1.0 / (1.0 + (factor * val).exp())) as f32
        })
        .collect()
}

/// darktable `_get_satweight`: the weights' table interpolated at a saturation.
pub fn satweight(table: &[f32], sat: f32) -> f32 {
    let size = SATSIZE as f32;
    let isat = size * (1.0 + sat.clamp(-1.0, 1.0 - 1.0 / size));
    let base = isat.floor();
    let i = base as usize;
    table[i] + (isat - base) * (table[i + 1] - table[i])
}

/// The three curves as tables over hue, as `commit_params` builds them: saturation and
/// brightness clipped at 0, the hue's in radians.
#[derive(Debug, Clone, PartialEq)]
pub struct Curves {
    pub hue: Vec<f32>,
    pub saturation: Vec<f32>,
    pub brightness: Vec<f32>,
}

impl Curves {
    /// darktable `commit_params`' three `_periodic_RBF_interpolate` calls. The last
    /// settings' curves are kept, as a drag of another tool plans again with these
    /// unchanged, about a millisecond a plan.
    pub fn new(settings: &Settings) -> Self {
        static LAST: Mutex<Option<(Settings, Curves)>> = Mutex::new(None);
        let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
        match &*last {
            Some((kept, curves)) if kept == settings => curves.clone(),
            _ => {
                let curves = Self::build(settings);
                *last = Some((*settings, curves.clone()));
                curves
            }
        }
    }

    fn build(settings: &Settings) -> Self {
        let s = settings;
        Self {
            saturation: periodic_rbf(&s.saturation, PI, s.hue_shift, true),
            hue: periodic_rbf(
                &s.hue.map(color::deg_to_rad),
                hue_smoothing(s),
                s.hue_shift,
                false,
            ),
            brightness: periodic_rbf(&s.brightness, PI, s.hue_shift, true),
        }
    }
}

/// The hue curve's smoothing: `1.f / p->smoothing_hue * M_PI_F`.
fn hue_smoothing(settings: &Settings) -> f32 {
    1.0 / settings.smoothing_hue * PI
}

/// The derivative of each curve's table with respect to its red node (node 0), the
/// first three gradient slots (docs/ports/colorequal.md, Gradients): the
/// curve is linear in its nodes, so this is the curve through a 1 at red and 0 elsewhere,
/// per degree for the hue's, and 0 where the saturation or brightness curve is clipped.
pub fn red_node_derivatives(settings: &Settings, curves: &Curves) -> [Vec<f32>; 3] {
    let s = settings;
    let mut unit = [0.0; NODES];
    unit[0] = 1.0;
    let per_degree = color::deg_to_rad(1.0);
    let hue = periodic_rbf(&unit, hue_smoothing(s), s.hue_shift, false)
        .iter()
        .map(|w| w * per_degree)
        .collect();
    let unclipped = |nodes: &[f32; NODES]| periodic_rbf(nodes, PI, s.hue_shift, false);
    let held = |nodes: &[f32; NODES]| -> Vec<f32> {
        unclipped(&unit)
            .iter()
            .zip(unclipped(nodes))
            .map(|(&w, value)| if value < 0.0 { 0.0 } else { w })
            .collect()
    };
    debug_assert_eq!(curves.hue.len(), LUT_SIZE);
    [hue, held(&s.saturation), held(&s.brightness)]
}

/// What `_prepare_process` derives from the parameters and the pipe's scale, `scale`
/// pixels of the pipe per pixel at full resolution, 1 in an export: darktable's
/// `roi_in->scale / piece->iscale`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Process {
    /// The white's lightness L*, `Y_to_dt_UCS_L_star(exp2f(white_level))`.
    pub white: f32,
    /// The saturation weights' shifts: `sat_shift`, darktable's `d->threshold`, and
    /// `bright_shift`, raised with the brightest node and the effect radius.
    pub sat_shift: f32,
    pub bright_shift: f32,
    /// `gradient_amp`, the saturation gradient's gain.
    pub gradient_amp: f32,
    /// The Gaussians' σ at the pipe's scale: the prefilter's (`hue_sigma`), the guide's
    /// (`par_sigma`), the saturation's and its gradient's.
    pub hue_sigma: f32,
    pub par_sigma: f32,
    pub sat_sigma: f32,
    pub scharr_sigma: f32,
}

impl Process {
    pub fn new(settings: &Settings, scale: f32) -> Self {
        let s = settings;
        // commit_params: the inflection point, 6% at the default threshold.
        let threshold = -0.015 + 0.3 * sqr(5.0 * s.threshold);
        let max_brightness = s.brightness.iter().fold(1.0f32, |m, &v| m.max(v));
        let max_brightness_shift = 0.01 * max_brightness;
        let corr_max_brightness_shift = max_brightness_shift * 5.0f32.min(s.param_size.sqrt());
        Self {
            white: ucs::y_to_l_star(s.white_level.exp2()),
            sat_shift: threshold,
            bright_shift: threshold + corr_max_brightness_shift,
            gradient_amp: 4.0 * max_brightness.sqrt() * sqr(scale),
            hue_sigma: 0.5 * s.chroma_size * scale,
            par_sigma: 0.5 * s.param_size * scale,
            sat_sigma: 0.5f32.max(scale),
            scharr_sigma: 0.5f32.max(scale),
        }
    }
}

fn sqr(x: f32) -> f32 {
    x * x
}

/// darktable `_get_scaling`: a guided filter's downsampling, 1 to 4.
fn scaling(sigma: f32) -> f32 {
    1.0f32.max(4.0f32.min((sigma - 1.5).floor()))
}

/// A guided filter's grid, as `_prefilter_chromaticity` and `_guide_with_chromaticity`
/// downsample for speed: by `_get_scaling(sigma)`, 1 to 4, the Gaussians' σ on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// `ds_width` and `ds_height`, `(int)(width / scaling)`, at least 1.
    pub size: [u32; 2],
    /// `gsigma`, `MAX(0.2f, sigma / scaling)`.
    pub sigma: f32,
    /// Whether the grid is smaller than the image, which darktable calls `resized`.
    pub resized: bool,
    /// Whether the filter blurs the image's own buffers in place, as darktable does
    /// where its grid is not resized: the prefilter then mixes towards its blur of the
    /// chromaticity, and the guide blurs the hue correction and applies to the blurred
    /// chromaticity.
    pub in_place: bool,
}

impl Grid {
    /// darktable's grid for σ `sigma` on an image `whole` pixels across and down,
    /// blurring in place where it is the image.
    pub fn new(sigma: f32, whole: [u32; 2]) -> Self {
        let scaling = scaling(sigma);
        let size = whole.map(|side| ((side as f32 / scaling) as u32).max(1));
        let resized = size != whole;
        Self {
            size,
            sigma: 0.2f32.max(sigma / scaling),
            resized,
            in_place: !resized,
        }
    }

    /// The grid at a pipe's scale, σ `sigma` there, darktable's at that scale, blurring
    /// in place as the export does, where σ is `full_sigma`: in place only where the
    /// export's grid is the image (docs/ports/colorequal.md, Neighbourhood and scale).
    /// At scale 1, darktable's.
    pub fn scaled(sigma: f32, whole: [u32; 2], full_sigma: f32) -> Self {
        Self {
            in_place: scaling(full_sigma) == 1.0,
            ..Self::new(sigma, whole)
        }
    }

    fn pixels(&self) -> u64 {
        u64::from(self.size[0]) * u64::from(self.size[1])
    }
}

/// Bytes of the kernel's `ColorEqualParams`.
pub const PARAMS_SIZE: usize = 13 * 16;

/// The uniform block after the pass header, as `ColorEqualParams` lays it out; each
/// pass fills only what it reads (decision 15).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Uniforms {
    /// The whole image at the pipe's scale, and the grid a grid or line pass covers.
    size: [u32; 4],
    /// A line pass's axis (0 the columns, 1 the rows), a grid's `resized`, whether
    /// `main` reads the guided corrections, and whether a filter blurs in place
    /// (`Grid::in_place`).
    mode: [u32; 4],
    deriche_a: [f32; 4],
    deriche_b: [f32; 4],
    /// `sat_shift`, `bright_shift`, a filter's feathering, `gradient_amp`.
    shifts: [f32; 4],
    /// The white's L*.
    white: [f32; 4],
    /// The gradient slots' values: the red node of the hue, saturation and brightness
    /// curves, and the white level.
    slots: [f32; 4],
    rgb_to_xyz: Mat3,
    xyz_to_rgb: Mat3,
}

impl Uniforms {
    fn to_bytes(self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(PARAMS_SIZE);
        for word in self.size.iter().chain(&self.mode) {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        for value in [
            self.deriche_a,
            self.deriche_b,
            self.shifts,
            self.white,
            self.slots,
        ]
        .iter()
        .flatten()
        {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for row in self.rgb_to_xyz.iter().chain(&self.xyz_to_rgb) {
            for value in row.iter().chain(&[0.0]) {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        bytes
    }

    fn deriche(mut self, sigma: f32) -> Self {
        let d = Deriche::new(sigma);
        self.deriche_a = [d.a0, d.a1, d.a2, d.a3];
        self.deriche_b = [d.b1, d.b2, d.coefp, d.coefn];
        self
    }
}

/// The kernel's bindings, one per role a pass gives a scratch buffer (see
/// `slang/colorequal.slang`).
mod binding {
    pub const UV: u32 = 10;
    pub const GRID_UV: u32 = 11;
    pub const P1: u32 = 12;
    pub const P2: u32 = 13;
    pub const C1: u32 = 14;
    pub const C2: u32 = 15;
    pub const CORRECTIONS: u32 = 16;
    pub const WEIGHTS: u32 = 17;
    pub const SATURATION: u32 = 18;
    pub const LIGHTNESS: u32 = 19;
    pub const BRIGHTNESS: u32 = 20;
    pub const LINE2_IN: u32 = 21;
    pub const LINE2_OUT: u32 = 22;
    pub const LINE1_IN: u32 = 23;
    pub const LINE1_OUT: u32 = 24;
    pub const GRID_CORRECTIONS: u32 = 25;
    pub const GRID_BRIGHTNESS: u32 = 26;
}

/// The scratch buffers, by index in [`Prepared::scratch`] with the filter on.
mod scratch {
    /// The chromaticity U*′V*′ of the whole image, prefiltered in place: 8 bytes a pixel.
    pub const UV: usize = 0;
    /// The saturation, blurred in place: 4.
    pub const SATURATION: usize = 1;
    /// L*, then the saturation's gradient: 4.
    pub const LIGHTNESS: usize = 2;
    /// The hue and saturation corrections: 8.
    pub const CORRECTIONS: usize = 3;
    /// The brightness correction: 4.
    pub const BRIGHTNESS: usize = 4;
    /// The saturation weights, `sat_shift`'s and `bright_shift`'s: 8.
    pub const WEIGHTS: usize = 5;
    /// The Gaussians' columns, the largest grid's float2 or the image's float.
    pub const TEMP: usize = 6;
    /// The filters' grids: the chromaticity, the covariance's halves, then the
    /// coefficients (`a` in P1 and P2, `b` in C1); C1 and C2 also the guide's
    /// correlations.
    pub const GRID_UV: usize = 7;
    pub const P1: usize = 8;
    pub const P2: usize = 9;
    pub const C1: usize = 10;
    pub const C2: usize = 11;
    /// The guide's corrections on its grid, downsampled or copied, only when it does
    /// not blur in place.
    pub const GRID_CORRECTIONS: usize = 12;
    pub const GRID_BRIGHTNESS: usize = 13;
}

/// The tables' layout: each hue-indexed table [`LUT_SIZE`] long, `main`'s seven, the
/// corrections' three then the weights, the prefilter's the weights alone.
pub mod table {
    use super::LUT_SIZE;
    pub const HUE: usize = 0;
    pub const SATURATION: usize = LUT_SIZE;
    pub const BRIGHTNESS: usize = 2 * LUT_SIZE;
    pub const GAMUT: usize = 3 * LUT_SIZE;
    pub const RED_HUE: usize = 4 * LUT_SIZE;
    pub const RED_SATURATION: usize = 5 * LUT_SIZE;
    pub const RED_BRIGHTNESS: usize = 6 * LUT_SIZE;
    /// The saturation weights in the corrections' table.
    pub const WEIGHTS: usize = 3 * LUT_SIZE;
}

fn floats(values: &[&[f32]]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|part| part.iter())
        .flat_map(|v| v.to_le_bytes())
        .collect()
}

/// A pass of the kernel.
fn pass(
    entry_point: &'static str,
    kind: PassKind,
    uniforms: Uniforms,
    tables: Vec<Vec<u8>>,
    size: Option<[u32; 2]>,
    bindings: &[(u32, Resource)],
) -> Pass {
    Pass {
        entry_point,
        kind,
        params: uniforms.to_bytes(),
        tables,
        bindings: bindings
            .iter()
            .map(|&(binding, resource)| Binding::new(binding, resource))
            .collect(),
        size,
        strips: None,
        bands: false,
    }
}

/// A line pass's size: one invocation per line, in rows of 16.
fn lines(count: u32) -> Option<[u32; 2]> {
    Some([16, count.div_ceil(16)])
}

const INPUT: (u32, Resource) = (0, Resource::Input);
const OUTPUT: (u32, Resource) = (1, Resource::Output);
const UNIFORMS: (u32, Resource) = (2, Resource::Uniforms);
const TABLE: (u32, Resource) = (3, Resource::Table(0));

fn at(binding: u32, scratch: usize) -> (u32, Resource) {
    (binding, Resource::Scratch(scratch))
}

/// `dt_gaussian_mean_blur` of `buffer`, `grid` pixels, `channels` 1 or 2, at `sigma`, in
/// place: down its columns into the temporary buffer, then along its rows back.
fn blur(buffer: usize, grid: [u32; 2], channels: u32, sigma: f32, whole: [u32; 2]) -> [Pass; 2] {
    let (columns, rows, line_in, line_out) = match channels {
        1 => (
            "blur_columns1",
            "blur_rows1",
            binding::LINE1_IN,
            binding::LINE1_OUT,
        ),
        _ => (
            "blur_columns2",
            "blur_rows2",
            binding::LINE2_IN,
            binding::LINE2_OUT,
        ),
    };
    let uniforms = |axis: u32| {
        Uniforms {
            size: [whole[0], whole[1], grid[0], grid[1]],
            mode: [axis, 0, 0, 0],
            ..Uniforms::default()
        }
        .deriche(sigma)
    };
    [
        pass(
            columns,
            PassKind::Reduction,
            uniforms(0),
            Vec::new(),
            lines(grid[0]),
            &[UNIFORMS, at(line_in, buffer), at(line_out, scratch::TEMP)],
        ),
        // Its rows staged through workgroup memory, a group of 32 rows a row of the
        // dispatch (the kernel's `blur_rows2`).
        pass(
            rows,
            PassKind::Reduction,
            uniforms(1),
            Vec::new(),
            Some([16, 16 * grid[1].div_ceil(32)]),
            &[UNIFORMS, at(line_in, scratch::TEMP), at(line_out, buffer)],
        ),
    ]
}

/// What `prepare` builds the passes from: the settings' tables and values at the pipe's
/// scale, in the working space `profile`.
#[derive(Debug, Clone, PartialEq)]
pub struct Setup {
    pub curves: Curves,
    pub gamut: Vec<f32>,
    pub weights: Vec<f32>,
    pub process: Process,
    /// The prefilter's and the guide's grids.
    pub prefilter: Grid,
    pub guide: Grid,
    pub rgb_to_xyz_d65: Mat3,
    pub xyz_d65_to_rgb: Mat3,
}

/// The working gamut's table: linear Rec2020's, Apertrust's working space, is built once
/// per process, as colour balance rgb's is, about 2.5 ms a plan otherwise; any other
/// profile, which only tests use, builds its own on each call.
fn gamut(profile: &WorkingProfile, rgb_to_xyz_d65: &Mat3) -> Vec<f32> {
    static REC2020: OnceLock<Vec<f32>> = OnceLock::new();
    if *profile == WorkingProfile::linear_rec2020() {
        REC2020
            .get_or_init(|| ucs::gamut_lut(rgb_to_xyz_d65))
            .clone()
    } else {
        ucs::gamut_lut(rgb_to_xyz_d65)
    }
}

impl Setup {
    /// darktable `commit_params` and `_prepare_process` for an image `whole` pixels at
    /// the pipe's scale, `scale` pixels per pixel at full resolution.
    pub fn new(settings: &Settings, whole: [u32; 2], scale: f32, profile: &WorkingProfile) -> Self {
        let rgb_to_xyz_d65 = color::mul(&color::XYZ_D50_TO_D65_CAT16, &profile.rgb_to_xyz_d50);
        let process = Process::new(settings, scale);
        let full = Process::new(settings, 1.0);
        Self {
            curves: Curves::new(settings),
            gamut: gamut(profile, &rgb_to_xyz_d65),
            weights: satweights(settings.contrast),
            process,
            prefilter: Grid::scaled(process.hue_sigma, whole, full.hue_sigma),
            guide: Grid::scaled(process.par_sigma, whole, full.par_sigma),
            rgb_to_xyz_d65,
            xyz_d65_to_rgb: color::mul(&profile.xyz_d50_to_rgb, &color::XYZ_D65_TO_D50_CAT16),
        }
    }
}

/// The passes for `settings` on `input`, part of an image `whole` pixels at the pipe's
/// scale (all of it but in a tile of an export), at `scale` pixels of the pipe per pixel
/// at full resolution, in the working space `profile` (darktable's `process`). Every
/// setting is ported, so it always succeeds; the `Result` is the operation interface's.
#[expect(
    clippy::too_many_lines,
    reason = "darktable's set-up for colorequal, pass by pass in its order"
)]
pub fn prepare(
    settings: &Settings,
    input: &ImageDesc,
    whole: [u32; 2],
    scale: f32,
    profile: &WorkingProfile,
) -> Result<Prepared, NotPorted> {
    let setup = Setup::new(settings, whole, scale, profile);
    let s = settings;
    let p = &setup.process;
    let [red_hue, red_saturation, red_brightness] = red_node_derivatives(s, &setup.curves);
    let main_table = floats(&[
        &setup.curves.hue,
        &setup.curves.saturation,
        &setup.curves.brightness,
        &setup.gamut,
        &red_hue,
        &red_saturation,
        &red_brightness,
    ]);
    let main_uniforms = Uniforms {
        size: [whole[0], whole[1], 0, 0],
        mode: [0, 0, u32::from(s.use_filter), 0],
        white: [p.white, 0.0, 0.0, 0.0],
        slots: [s.hue[0], s.saturation[0], s.brightness[0], s.white_level],
        rgb_to_xyz: setup.rgb_to_xyz_d65,
        xyz_to_rgb: setup.xyz_d65_to_rgb,
        ..Uniforms::default()
    };
    let main = |uv: usize, corrections: usize, brightness: usize| {
        pass(
            "main",
            PassKind::PerPixel,
            main_uniforms,
            vec![main_table.clone()],
            None,
            &[
                INPUT,
                OUTPUT,
                UNIFORMS,
                TABLE,
                at(binding::UV, uv),
                at(binding::CORRECTIONS, corrections),
                at(binding::BRIGHTNESS, brightness),
            ],
        )
    };

    if !s.use_filter {
        // Per pixel, as darktable without its guided filter: `main` computes the
        // corrections itself and binds three placeholders where the guided `main` reads
        // its scratch, so both end in the same entry point and the derivative entry
        // points serve both.
        return Ok(Prepared {
            output: *input,
            passes: vec![main(0, 1, 2)],
            scratch: vec![Scratch { bytes: 16 }; 3],
            readouts: Vec::new(),
            notes: Vec::new(),
        });
    }

    let pixels = u64::from(whole[0]) * u64::from(whole[1]);
    let (prefilter, guide) = (setup.prefilter, setup.guide);
    let image_uniforms = Uniforms {
        size: [whole[0], whole[1], 0, 0],
        ..Uniforms::default()
    };
    let grid_uniforms = |grid: &Grid| Uniforms {
        size: [whole[0], whole[1], grid.size[0], grid.size[1]],
        mode: [0, u32::from(grid.resized), 0, u32::from(grid.in_place)],
        ..Uniforms::default()
    };

    let mut passes = vec![pass(
        "sample",
        PassKind::Reduction,
        Uniforms {
            rgb_to_xyz: setup.rgb_to_xyz_d65,
            ..image_uniforms
        },
        Vec::new(),
        None,
        &[
            INPUT,
            UNIFORMS,
            at(binding::UV, scratch::UV),
            at(binding::SATURATION, scratch::SATURATION),
            at(binding::LIGHTNESS, scratch::LIGHTNESS),
        ],
    )];
    passes.extend(blur(scratch::SATURATION, whole, 1, p.sat_sigma, whole));

    // STEP 2: _prefilter_chromaticity.
    let weights_table = floats(&[&setup.weights]);
    passes.push(pass(
        "prefilter_init",
        PassKind::Reduction,
        grid_uniforms(&prefilter),
        Vec::new(),
        Some(prefilter.size),
        &[
            UNIFORMS,
            at(binding::UV, scratch::UV),
            at(binding::GRID_UV, scratch::GRID_UV),
            at(binding::P1, scratch::P1),
            at(binding::P2, scratch::P2),
        ],
    ));
    for buffer in [scratch::GRID_UV, scratch::P1, scratch::P2] {
        passes.extend(blur(buffer, prefilter.size, 2, prefilter.sigma, whole));
    }
    passes.push(pass(
        "prefilter_coefficients",
        PassKind::Reduction,
        Uniforms {
            shifts: [0.0, 0.0, CHROMA_FEATHERING, 0.0],
            ..grid_uniforms(&prefilter)
        },
        Vec::new(),
        Some(prefilter.size),
        &[
            UNIFORMS,
            at(binding::GRID_UV, scratch::GRID_UV),
            at(binding::P1, scratch::P1),
            at(binding::P2, scratch::P2),
            at(binding::C1, scratch::C1),
        ],
    ));
    for buffer in [scratch::P1, scratch::P2, scratch::C1] {
        passes.extend(blur(buffer, prefilter.size, 2, prefilter.sigma, whole));
    }
    passes.push(pass(
        "prefilter_apply",
        PassKind::Reduction,
        Uniforms {
            shifts: [p.sat_shift, 0.0, 0.0, 0.0],
            ..grid_uniforms(&prefilter)
        },
        vec![weights_table],
        Some(whole),
        &[
            UNIFORMS,
            TABLE,
            at(binding::UV, scratch::UV),
            at(binding::GRID_UV, scratch::GRID_UV),
            at(binding::P1, scratch::P1),
            at(binding::P2, scratch::P2),
            at(binding::C1, scratch::C1),
            at(binding::SATURATION, scratch::SATURATION),
        ],
    ));

    // STEP 3: HSB, the saturation's gradient, the corrections and the weights.
    passes.push(pass(
        "corrections_pass",
        PassKind::Reduction,
        Uniforms {
            shifts: [p.sat_shift, p.bright_shift, 0.0, p.gradient_amp],
            white: [p.white, 0.0, 0.0, 0.0],
            ..image_uniforms
        },
        vec![floats(&[
            &setup.curves.hue,
            &setup.curves.saturation,
            &setup.curves.brightness,
            &setup.weights,
        ])],
        Some(whole),
        &[
            UNIFORMS,
            TABLE,
            at(binding::UV, scratch::UV),
            at(binding::SATURATION, scratch::SATURATION),
            at(binding::LIGHTNESS, scratch::LIGHTNESS),
            at(binding::CORRECTIONS, scratch::CORRECTIONS),
            at(binding::BRIGHTNESS, scratch::BRIGHTNESS),
            at(binding::WEIGHTS, scratch::WEIGHTS),
        ],
    ));
    passes.extend(blur(scratch::LIGHTNESS, whole, 1, p.scharr_sigma, whole));

    // STEP 4: _guide_with_chromaticity. Blurring in place, darktable blurs the
    // corrections themselves, the hue's included, which `main` then reads; otherwise
    // copies on the guide's grid.
    let (grid_corrections, grid_brightness) = if !guide.in_place {
        passes.push(pass(
            "guide_downsample",
            PassKind::Reduction,
            grid_uniforms(&guide),
            Vec::new(),
            Some(guide.size),
            &[
                UNIFORMS,
                at(binding::CORRECTIONS, scratch::CORRECTIONS),
                at(binding::BRIGHTNESS, scratch::BRIGHTNESS),
                at(binding::GRID_CORRECTIONS, scratch::GRID_CORRECTIONS),
                at(binding::GRID_BRIGHTNESS, scratch::GRID_BRIGHTNESS),
            ],
        ));
        (scratch::GRID_CORRECTIONS, scratch::GRID_BRIGHTNESS)
    } else {
        (scratch::CORRECTIONS, scratch::BRIGHTNESS)
    };
    passes.push(pass(
        "guide_init",
        PassKind::Reduction,
        grid_uniforms(&guide),
        Vec::new(),
        Some(guide.size),
        &[
            UNIFORMS,
            at(binding::UV, scratch::UV),
            at(binding::GRID_CORRECTIONS, grid_corrections),
            at(binding::GRID_BRIGHTNESS, grid_brightness),
            at(binding::GRID_UV, scratch::GRID_UV),
            at(binding::P1, scratch::P1),
            at(binding::P2, scratch::P2),
            at(binding::C1, scratch::C1),
            at(binding::C2, scratch::C2),
        ],
    ));
    for buffer in [
        scratch::GRID_UV,
        scratch::P1,
        scratch::P2,
        grid_corrections,
        scratch::C1,
        scratch::C2,
    ] {
        passes.extend(blur(buffer, guide.size, 2, guide.sigma, whole));
    }
    passes.extend(blur(
        grid_brightness,
        guide.size,
        1,
        0.1 * guide.sigma,
        whole,
    ));
    passes.push(pass(
        "guide_coefficients",
        PassKind::Reduction,
        Uniforms {
            shifts: [0.0, 0.0, PARAM_FEATHERING, 0.0],
            ..grid_uniforms(&guide)
        },
        Vec::new(),
        Some(guide.size),
        &[
            UNIFORMS,
            at(binding::GRID_UV, scratch::GRID_UV),
            at(binding::GRID_CORRECTIONS, grid_corrections),
            at(binding::GRID_BRIGHTNESS, grid_brightness),
            at(binding::P1, scratch::P1),
            at(binding::P2, scratch::P2),
            at(binding::C1, scratch::C1),
            at(binding::C2, scratch::C2),
        ],
    ));
    for buffer in [scratch::P1, scratch::P2, scratch::C1] {
        passes.extend(blur(buffer, guide.size, 2, guide.sigma, whole));
    }
    // The chromaticity the guide applies to: its blur, as darktable's in-place blur
    // leaves it, or the image's own, prefiltered.
    let base = if !guide.in_place {
        scratch::UV
    } else {
        scratch::GRID_UV
    };
    passes.push(pass(
        "guide_apply",
        PassKind::Reduction,
        grid_uniforms(&guide),
        Vec::new(),
        Some(whole),
        &[
            UNIFORMS,
            at(binding::GRID_UV, base),
            at(binding::P1, scratch::P1),
            at(binding::P2, scratch::P2),
            at(binding::C1, scratch::C1),
            at(binding::WEIGHTS, scratch::WEIGHTS),
            at(binding::LIGHTNESS, scratch::LIGHTNESS),
            at(binding::CORRECTIONS, scratch::CORRECTIONS),
            at(binding::BRIGHTNESS, scratch::BRIGHTNESS),
        ],
    ));

    // STEP 5.
    passes.push(main(scratch::UV, scratch::CORRECTIONS, scratch::BRIGHTNESS));

    let largest_grid = prefilter.pixels().max(guide.pixels());
    let mut buffers = vec![
        Scratch { bytes: 8 * pixels },
        Scratch { bytes: 4 * pixels },
        Scratch { bytes: 4 * pixels },
        Scratch { bytes: 8 * pixels },
        Scratch { bytes: 4 * pixels },
        Scratch { bytes: 8 * pixels },
        Scratch {
            bytes: (4 * pixels).max(8 * largest_grid),
        },
        Scratch {
            bytes: 8 * largest_grid,
        },
        Scratch {
            bytes: 8 * largest_grid,
        },
        Scratch {
            bytes: 8 * largest_grid,
        },
        Scratch {
            bytes: 8 * largest_grid,
        },
        Scratch {
            bytes: 8 * guide.pixels(),
        },
    ];
    if !guide.in_place {
        buffers.push(Scratch {
            bytes: 8 * guide.pixels(),
        });
        buffers.push(Scratch {
            bytes: 4 * guide.pixels(),
        });
    }
    Ok(Prepared {
        output: *input,
        passes,
        scratch: buffers,
        readouts: Vec::new(),
        notes: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
