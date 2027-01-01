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
use apertrust_color::gaussian::{Deriche, short_blur_weights};
use apertrust_color::{self as color, Mat3, WorkingProfile, ucs};
use apertrust_plugin::{
    Binding, ImageDesc, Interim, NotPorted, Pass, PassKind, Prepared, Resource, Scratch,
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
pub const PARAMS_SIZE: usize = 16 * 16;

/// The uniform block after the pass header, as `ColorEqualParams` lays it out; each
/// pass fills only what it reads (decision 15).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Uniforms {
    /// The whole image at the pipe's scale, and the grid a grid or line pass covers.
    size: [u32; 4],
    /// A line pass's axis (0 the columns, 1 the rows), a grid's `resized` or a short
    /// blur's radius, whether `main` reads the guided corrections, and whether a filter
    /// blurs in place (`Grid::in_place`).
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
    /// The whole image at the pipe's scale, and the whole grid of a grid pass.
    whole: [u32; 4],
    /// Where `size` starts: in the whole image, and in the whole grid; 0 but in a zoomed
    /// round's area (decision 99).
    corner: [u32; 4],
    /// The area `store` writes, x, y, width and height in the whole image.
    area: [u32; 4],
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
        for word in self.whole.iter().chain(&self.corner).chain(&self.area) {
            bytes.extend_from_slice(&word.to_le_bytes());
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
    pub const LINE2_IN_B: u32 = 27;
    pub const LINE2_OUT_B: u32 = 28;
    pub const LINE2_IN_C: u32 = 29;
    pub const LINE2_OUT_C: u32 = 30;
}

/// A zoomed round's area (decision 99; docs/ports/colorequal.md, Neighbourhood and scale):
/// the window the working scratch is laid out as, the area grown by the reach, and the
/// area whose results it stores, each x, y, width and height in the whole image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Window {
    image: [u32; 4],
    area: [u32; 4],
}

/// The window of a grid `grid` cells of an image `whole` pixels that a layout of `image`
/// of the image holds: from the cell at or before its first pixel to the one at or after
/// its end, so a window at the image's edge is at the grid's.
fn grid_window(image: [u32; 4], whole: [u32; 2], grid: [u32; 2]) -> [u32; 4] {
    let axis = |at: u32, length: u32, whole: u32, cells: u32| {
        let scaled = |pixel: u32| u64::from(pixel) * u64::from(cells);
        let from = scaled(at) / u64::from(whole);
        let to = scaled(at + length).div_ceil(u64::from(whole));
        (from as u32, (to - from) as u32)
    };
    let (x, width) = axis(image[0], image[2], whole[0], grid[0]);
    let (y, height) = axis(image[1], image[3], whole[1], grid[1]);
    [x, y, width, height]
}

/// The scratch buffers' contents with the filter on, each by the index of the buffer in
/// [`Prepared::scratch`] it starts in, its own ([`Places`]).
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
    // Buffer 6 starts with no contents: the recursion's columns, the largest grid's
    // float2 or the image's float.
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
    /// How many there are, buffer 6 counted.
    pub const COUNT: usize = 14;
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
        frozen_in_drag: false,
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

/// The recursion's `dt_gaussian_mean_blur` of `buffer`, `grid` pixels, `channels` 1 or
/// 2, at `sigma`: down its columns into the free buffer `temp`, then along its rows into
/// `to`, which is `buffer` itself but where a frozen layout keeps them apart ([`Places`]).
fn blur(
    (buffer, to): (usize, usize),
    grid: [u32; 2],
    channels: u32,
    sigma: f32,
    whole: [u32; 2],
    temp: usize,
) -> [Pass; 2] {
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
            &[UNIFORMS, at(line_in, buffer), at(line_out, temp)],
        ),
        // Its rows staged through workgroup memory, a group of 32 rows a row of the
        // dispatch (the kernel's `blur_rows2`).
        pass(
            rows,
            PassKind::Reduction,
            uniforms(1),
            Vec::new(),
            Some([16, 16 * grid[1].div_ceil(32)]),
            &[UNIFORMS, at(line_in, temp), at(line_out, to)],
        ),
    ]
}

/// The largest radius the short blur runs in one pass of 16 × 16 tiles, the kernel's
/// `SHORT_TILE_MAX_RADIUS`, which sizes its workgroup memory; beyond it, in two passes.
/// The tile computes its halo's columns again for each tile, so at radius 11 it is about
/// twice as slow as the two passes.
pub const SHORT_TILE_MAX_RADIUS: usize = 4;

/// The most float2 buffers of one σ the short blur takes in one pass.
const SHORT_GROUP: usize = 3;

/// Where the scratch buffers' contents are, pass by pass. A buffer is free where it
/// holds nothing a later pass reads: before the contents a pass writes there, and after
/// their last read. The short blur reads one buffer and writes another, so it writes
/// into a free buffer, and a blurred buffer the tile wrote moves there: the passes after
/// bind it there. Each of [`scratch`]'s contents starts in its own buffer, as large as on
/// the recursion alone, and moves only into a free buffer at least as large, so the short
/// blur takes no more scratch than the recursion did; a buffer is added only where none is
/// free.
///
/// In a slow drag's frozen layout (decision 176, [`Frozen`]) it also keeps apart the
/// results of the passes marked [`Pass::frozen_in_drag`] that a pass not frozen reads.
#[derive(Debug, Clone)]
struct Places {
    /// The buffer each of [`scratch`]'s contents is in, by its index, or `None` while a
    /// later pass reads nothing of it.
    at: [Option<usize>; scratch::COUNT],
    /// The buffers' sizes in bytes.
    bytes: Vec<u64>,
    /// Whether the pass being laid out is frozen through a slow drag, in both layouts.
    freezing: bool,
    /// How many contents each short blur takes to a pass, in order: recorded in the
    /// ordinary layout, and followed in the frozen one, so both have the same passes.
    groups: Vec<usize>,
    /// The frozen layout's state; `None` in the ordinary layout.
    frozen: Option<Frozen>,
}

/// The frozen layout's state in [`Places`] (decision 176): a buffer that holds a frozen
/// pass's result when a pass not frozen reads it is kept, so no later pass writes it or
/// takes it as free, and no pass not frozen writes it anywhere in the plan, since a frozen
/// pass takes for new contents only a buffer none has written. A drag's frozen step,
/// which runs only the passes not frozen, then finds every such result where the full
/// render left it.
#[derive(Debug, Clone)]
struct Frozen {
    /// The next of [`Places::groups`] a short blur takes.
    group: usize,
    /// Per buffer: whether a pass not frozen writes it.
    rerun_writes: Vec<bool>,
    /// Per buffer: whether it keeps a frozen result a pass not frozen reads.
    kept: Vec<bool>,
    /// Per contents: whether a frozen pass wrote them last.
    by_frozen: [bool; scratch::COUNT],
}

impl Places {
    /// The places in `buffers`, of the frozen layout where `groups` gives the ordinary
    /// layout's groups of the short blur.
    fn new(buffers: &[Scratch], groups: Option<Vec<usize>>) -> Self {
        let frozen = groups.is_some().then(|| Frozen {
            group: 0,
            rerun_writes: vec![false; buffers.len()],
            kept: vec![false; buffers.len()],
            by_frozen: [false; scratch::COUNT],
        });
        Self {
            at: [None; scratch::COUNT],
            bytes: buffers.iter().map(|b| b.bytes).collect(),
            freezing: false,
            groups: groups.unwrap_or_default(),
            frozen,
        }
    }

    /// A new buffer of `bytes`.
    fn push(&mut self, bytes: u64) -> usize {
        self.bytes.push(bytes);
        if let Some(frozen) = &mut self.frozen {
            frozen.rerun_writes.push(false);
            frozen.kept.push(false);
        }
        self.bytes.len() - 1
    }

    fn is_kept(&self, buffer: usize) -> bool {
        self.frozen.as_ref().is_some_and(|f| f.kept[buffer])
    }

    fn is_free(&self, buffer: usize) -> bool {
        !self.at.contains(&Some(buffer)) && !self.is_kept(buffer)
    }

    /// Whether the pass being laid out takes `buffer` for new contents: in the frozen
    /// layout, a frozen pass only one that no pass not frozen writes.
    fn takes(&self, buffer: usize) -> bool {
        match &self.frozen {
            Some(frozen) if self.freezing => !frozen.rerun_writes[buffer],
            _ => true,
        }
    }

    /// The free buffers of at least `bytes` the pass being laid out takes, the smallest
    /// first.
    fn free(&self, bytes: u64) -> Vec<usize> {
        let mut free: Vec<usize> = (0..self.bytes.len())
            .filter(|&b| self.bytes[b] >= bytes && self.is_free(b) && self.takes(b))
            .collect();
        free.sort_by_key(|&b| (self.bytes[b], b));
        free
    }

    /// The smallest free buffer of at least `bytes`, or a new one where none is free.
    fn spare(&mut self, bytes: u64) -> usize {
        self.free(bytes)
            .first()
            .copied()
            .unwrap_or_else(|| self.push(bytes))
    }

    /// The short blur's next group of contents: `ordinary` in the ordinary layout, which
    /// records it, and the ordinary layout's in the frozen one.
    fn group(&mut self, ordinary: usize) -> usize {
        match &mut self.frozen {
            None => {
                self.groups.push(ordinary);
                ordinary
            }
            Some(frozen) => {
                frozen.group += 1;
                self.groups[frozen.group - 1]
            }
        }
    }

    /// That the pass being laid out writes `buffer`, `contents` where they are what it
    /// writes there.
    fn wrote(&mut self, contents: Option<usize>, buffer: usize) {
        let freezing = self.freezing;
        if let Some(frozen) = &mut self.frozen {
            debug_assert!(!frozen.kept[buffer], "a kept frozen result written");
            frozen.rerun_writes[buffer] |= !freezing;
            if let Some(contents) = contents {
                frozen.by_frozen[contents] = freezing;
            }
        }
    }

    /// The buffer `contents` are in, for a pass that reads them. In the frozen layout,
    /// where a frozen pass wrote them and this pass is not frozen, the buffer is kept.
    fn of(&mut self, contents: usize) -> usize {
        let buffer = self.at[contents].expect("contents written before a pass reads them");
        let freezing = self.freezing;
        if let Some(frozen) = &mut self.frozen
            && !freezing
            && frozen.by_frozen[contents]
        {
            debug_assert!(
                !frozen.rerun_writes[buffer],
                "a frozen result in a buffer a pass not frozen writes"
            );
            frozen.kept[buffer] = true;
        }
        buffer
    }

    /// The buffer of `contents` for a pass that reads them and writes them in place.
    fn update(&mut self, contents: usize) -> usize {
        let buffer = self.of(contents);
        self.wrote(Some(contents), buffer);
        buffer
    }

    /// The buffer a blur that has read `contents` writes them back into, `bytes` of them:
    /// where they are, or in the frozen layout, where the pass may not write there, the
    /// smallest free buffer not among `busy`, where they then are.
    fn rewrite(&mut self, contents: usize, bytes: u64, busy: &[usize]) -> usize {
        let at = self.of(contents);
        let buffer = if self.is_kept(at) || !self.takes(at) {
            let free = self.free(bytes).into_iter().find(|b| !busy.contains(b));
            free.unwrap_or_else(|| self.push(bytes))
        } else {
            at
        };
        self.at[contents] = Some(buffer);
        self.wrote(Some(contents), buffer);
        buffer
    }

    /// The buffer a pass writes `contents` into, `bytes` of them: where they are, or
    /// their own buffer where it is free, or the smallest free one.
    fn write(&mut self, contents: usize, bytes: u64) -> usize {
        if let Some(buffer) = self.at[contents] {
            self.wrote(Some(contents), buffer);
            return buffer;
        }
        let own = contents < self.bytes.len()
            && self.is_free(contents)
            && self.takes(contents)
            && self.bytes[contents] >= bytes;
        let buffer = if own { contents } else { self.spare(bytes) };
        self.at[contents] = Some(buffer);
        self.wrote(Some(contents), buffer);
        buffer
    }

    /// `contents` no later pass reads, their buffers free.
    fn release(&mut self, contents: &[usize]) {
        for &c in contents {
            self.at[c] = None;
        }
    }

    /// The buffers, at their sizes.
    fn scratch(&self) -> Vec<Scratch> {
        self.bytes
            .iter()
            .map(|&bytes| Scratch::new(bytes))
            .collect()
    }
}

/// `pass`, frozen through a slow drag where the pass `places` lays out is.
fn laid_out(mut pass: Pass, places: &Places) -> Pass {
    pass.frozen_in_drag = places.freezing;
    pass
}

/// `dt_gaussian_mean_blur` of each of `contents`, `grid` pixels, `channels` 1 or 2, at
/// `sigma`, as the passes after see it in place. Up to [`SHORT_BLUR_MAX_SIGMA`], the short
/// blur ([`short_blur_weights`]): up to a radius of [`SHORT_TILE_MAX_RADIUS`] in one pass
/// of tiles into free buffers, where the contents then are; beyond it, down the columns
/// into free buffers and along the rows back. Float2 contents run up to [`SHORT_GROUP`]
/// to a pass, as many as there are free buffers for. A radius of 0 and a weight of 1
/// change nothing and run no pass. Above that σ, the recursion's passes ([`blur`]).
///
/// A pass is frozen through a slow drag where every one of the contents it blurs is
/// among `freezes` (decision 176).
///
/// [`SHORT_BLUR_MAX_SIGMA`]: apertrust_color::gaussian::SHORT_BLUR_MAX_SIGMA
fn blurs(
    places: &mut Places,
    (contents, freezes): (&[usize], &[usize]),
    grid: [u32; 2],
    channels: u32,
    sigma: f32,
    whole: [u32; 2],
) -> Vec<Pass> {
    let bytes = u64::from(grid[0]) * u64::from(grid[1]) * 4 * u64::from(channels);
    let frozen = |group: &[usize]| group.iter().all(|c| freezes.contains(c));
    let Some(weights) = short_blur_weights(sigma) else {
        places.freezing = frozen(contents);
        let temp = places.spare(bytes);
        let mut passes = Vec::new();
        for &c in contents {
            places.freezing = frozen(&[c]);
            let from = places.of(c);
            places.wrote(None, temp);
            let to = places.rewrite(c, bytes, &[temp]);
            let pair = blur((from, to), grid, channels, sigma, whole, temp);
            passes.extend(pair.map(|pass| laid_out(pass, places)));
        }
        return passes;
    };
    if weights == [1.0] {
        return Vec::new();
    }
    let radius = weights.len() - 1;
    let uniforms = Uniforms {
        size: [whole[0], whole[1], grid[0], grid[1]],
        mode: [0, radius as u32, 0, 0],
        ..Uniforms::default()
    };
    let table = floats(&[&weights]);
    let tile = radius <= SHORT_TILE_MAX_RADIUS;
    // The two passes' workgroups are 64 × 4 (the kernel's short_columns* and
    // short_rows*), and the engine dispatches a group per 16 × 16 of a pass's size.
    let two_pass_size = [16 * grid[0].div_ceil(64), 16 * grid[1].div_ceil(4)];
    let short = |entry: &'static str, size: [u32; 2], bindings: Vec<(u32, Resource)>| {
        let mut all = vec![UNIFORMS, TABLE];
        all.extend(bindings);
        pass(
            entry,
            PassKind::Reduction,
            uniforms,
            vec![table.clone()],
            Some(size),
            &all,
        )
    };
    let (ins, outs): (&[u32], &[u32]) = match channels {
        1 => (&[binding::LINE1_IN], &[binding::LINE1_OUT]),
        _ => (
            &[binding::LINE2_IN, binding::LINE2_IN_B, binding::LINE2_IN_C],
            &[
                binding::LINE2_OUT,
                binding::LINE2_OUT_B,
                binding::LINE2_OUT_C,
            ],
        ),
    };
    let most = if channels == 1 { 1 } else { SHORT_GROUP };

    let mut passes = Vec::new();
    let mut rest = contents;
    while !rest.is_empty() {
        let count = places.group(rest.len().min(most).min(places.free(bytes).len().max(1)));
        let (group, after) = rest.split_at(count);
        rest = after;
        places.freezing = frozen(group);
        let free = places.free(bytes);
        let (columns, rows, one_pass) = match (channels, count) {
            (1, _) => ("short_columns1", "short_rows1", "short_tile1"),
            (_, 1) => ("short_columns2", "short_rows2", "short_tile2"),
            (_, 2) => ("short_columns2x2", "short_rows2x2", "short_tile2x2"),
            _ => ("short_columns2x3", "short_rows2x3", "short_tile2x3"),
        };
        let sources: Vec<usize> = group.iter().map(|&c| places.of(c)).collect();
        let mut targets: Vec<usize> = free.iter().take(count).copied().collect();
        while targets.len() < count {
            targets.push(places.push(bytes));
        }
        for &target in &targets {
            places.wrote(None, target);
        }
        let bind = |from: &[usize], to: &[usize]| -> Vec<(u32, Resource)> {
            (0..count)
                .flat_map(|i| [at(ins[i], from[i]), at(outs[i], to[i])])
                .collect()
        };
        if tile {
            passes.push(laid_out(
                short(one_pass, grid, bind(&sources, &targets)),
                places,
            ));
            for (&c, &to) in group.iter().zip(&targets) {
                places.at[c] = Some(to);
                places.wrote(Some(c), to);
            }
        } else {
            let columns = short(columns, two_pass_size, bind(&sources, &targets));
            passes.push(laid_out(columns, places));
            let back: Vec<usize> = (group.iter())
                .map(|&c| places.rewrite(c, bytes, &targets))
                .collect();
            let rows = short(rows, two_pass_size, bind(&targets, &back));
            passes.push(laid_out(rows, places));
        }
    }
    passes
}

/// The scratch buffers the recursion alone takes, for an image of `pixels` and the two
/// filters' grids, each of [`scratch`]'s contents in its own: the image's, each filter's
/// grid (the larger's where both use one), and the guide's own. The short blur starts
/// from these and adds one only where no buffer is free ([`Places`]).
fn recursion_scratch(pixels: u64, prefilter: &Grid, guide: &Grid) -> Vec<Scratch> {
    let largest_grid = prefilter.pixels().max(guide.pixels());
    let mut buffers = vec![
        Scratch::new(8 * pixels),
        Scratch::new(4 * pixels),
        Scratch::new(4 * pixels),
        Scratch::new(8 * pixels),
        Scratch::new(4 * pixels),
        Scratch::new(8 * pixels),
        // Free at first: the recursion's columns.
        Scratch::new((4 * pixels).max(8 * largest_grid)),
        Scratch::new(8 * largest_grid),
        Scratch::new(8 * largest_grid),
        Scratch::new(8 * largest_grid),
        Scratch::new(8 * largest_grid),
        Scratch::new(8 * guide.pixels()),
    ];
    if !guide.in_place {
        buffers.push(Scratch::new(8 * guide.pixels()));
        buffers.push(Scratch::new(4 * guide.pixels()));
    }
    buffers
}

/// How far beyond a place, in pixels at the pipe's scale `scale`, the results `main` reads
/// there reach into the input, the guided filters' chains summed (decision 99;
/// docs/ports/colorequal.md, Neighbourhood and scale): the saturation's blur; the
/// prefilter's two blurs on its grid; the gradient, a pixel, and its blur; and the
/// guide's two blurs on its grid from the corrections. A grid smaller than the image
/// counts each of its cells as its downsampling and one more pixel, and adds three cells
/// for its downsampling's and upsampling's nodes. `None` where any Gaussian takes the
/// recursion, whose every value depends on its whole line; 0 without the filter, which
/// has no whole-image passes.
pub fn whole_image_reach(settings: &Settings, scale: f32) -> Option<u32> {
    if !settings.use_filter {
        return Some(0);
    }
    let p = Process::new(settings, scale);
    let radius = |sigma: f32| short_blur_weights(sigma).map(|weights| weights.len() as u32 - 1);
    // A grid's two chained blurs of `chain` cells, in pixels of the image.
    let on_grid = |sigma: f32, chain: u32| {
        let cells = scaling(sigma) as u32;
        if cells > 1 {
            (chain + 3) * (cells + 1)
        } else {
            chain
        }
    };
    let saturation = radius(p.sat_sigma)?;
    let gradient = saturation + 1 + radius(p.scharr_sigma)?;
    let prefilter_sigma = 0.2f32.max(p.hue_sigma / scaling(p.hue_sigma));
    let prefilter = on_grid(p.hue_sigma, 2 * radius(prefilter_sigma)?);
    let corrections = prefilter.max(saturation + 1);
    let guide_sigma = 0.2f32.max(p.par_sigma / scaling(p.par_sigma));
    let guide = radius(guide_sigma)?;
    let guide = on_grid(p.par_sigma, guide.max(radius(0.1 * guide_sigma)?) + guide);
    Some((corrections + guide).max(gradient))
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
///
/// The guided filters' whole-image passes are marked frozen through a slow drag
/// (decision 176), but for those that make the image a filter applies to, which its
/// apply would otherwise read stale (docs/ports/colorequal.md, The frozen layout).
/// With
/// `drag_freeze`, the scratch is laid out as the frozen layout: the same passes, with
/// other scratch bindings and sizes. Told a zoomed round's `area` (decision 99), `input`
/// that area's window, the passes write the results `main` reads only there, in their
/// buffers laid out as the whole image, and lay their other scratch out as the window.
pub fn prepare(
    settings: &Settings,
    input: &ImageDesc,
    whole: [u32; 2],
    scale: f32,
    profile: &WorkingProfile,
    (drag_freeze, area): (bool, Option<[u32; 4]>),
) -> Result<Prepared, NotPorted> {
    let laid_out =
        |groups, window| laid_out_passes(settings, input, whole, scale, profile, groups, window);
    let (ordinary, groups) = laid_out(None, None);
    if let Some(area) = area.filter(|_| settings.use_filter) {
        let image = input.region();
        let (windowed, _) = laid_out(None, Some(Window { image, area }));
        return Ok(stored(windowed, &ordinary, image, area, whole));
    }
    if !drag_freeze || !settings.use_filter {
        return Ok(ordinary);
    }
    Ok(laid_out(Some(groups), None).0)
}

/// The scratch buffers `prepared`'s `main` reads, the prefiltered chromaticity, the
/// corrections and the brightness correction, by index.
fn read_by_main(prepared: &Prepared) -> [usize; 3] {
    let main = (prepared.passes.iter())
        .find(|pass| pass.entry_point == "main")
        .expect("main");
    [binding::UV, binding::CORRECTIONS, binding::BRIGHTNESS].map(|role| {
        let bound = (main.bindings.iter()).find(|bound| bound.binding == role);
        match bound.map(|bound| bound.resource) {
            Some(Resource::Scratch(index)) => index,
            _ => unreachable!("main binds its scratch at {role}"),
        }
    })
}

/// A zoomed round area's plan (decision 99): `windowed`, its passes over the window
/// `image` of the whole image, its scratch the window's, renumbered around the buffers
/// `main` reads in `ordinary`, the whole image's plan, which take their places there at
/// their sizes, so the detail binds the buffers it holds at the same indices; `main`
/// reading those, and after the passes, `store`, which copies the area's results into
/// them. Its scratch counts as many as `ordinary`'s at least, the indices neither takes
/// a buffer of 16 bytes no pass binds.
fn stored(
    mut windowed: Prepared,
    ordinary: &Prepared,
    image: [u32; 4],
    area: [u32; 4],
    whole: [u32; 2],
) -> Prepared {
    let held = read_by_main(ordinary);
    let working = read_by_main(&windowed);
    let renumbered: Vec<usize> = (0..)
        .filter(|index| !held.contains(index))
        .take(windowed.scratch.len())
        .collect();
    let count = (ordinary.scratch.len())
        .max(renumbered.last().map_or(0, |&last| last + 1))
        .max(held.iter().max().map_or(0, |&last| last + 1));
    let mut scratch = vec![Scratch::new(16); count];
    for (&to, buffer) in renumbered.iter().zip(&windowed.scratch) {
        scratch[to] = Scratch {
            interim: Interim::None,
            ..*buffer
        };
    }
    for &index in &held {
        scratch[index] = ordinary.scratch[index];
    }
    for pass in &mut windowed.passes {
        let main = pass.entry_point == "main";
        for bound in &mut pass.bindings {
            if let Resource::Scratch(index) = bound.resource {
                let held_at = working.iter().position(|&read| read == index);
                bound.resource = Resource::Scratch(match held_at {
                    Some(role) if main => held[role],
                    _ => renumbered[index],
                });
            }
        }
    }
    let [uv, corrections, brightness] = working.map(|index| renumbered[index]);
    let uniforms = Uniforms {
        size: [image[2], image[3], 0, 0],
        whole: [whole[0], whole[1], 0, 0],
        corner: [image[0], image[1], 0, 0],
        area,
        ..Uniforms::default()
    };
    let store = pass(
        "store",
        PassKind::Reduction,
        uniforms,
        Vec::new(),
        Some([area[2], area[3]]),
        &[
            UNIFORMS,
            at(binding::LINE2_IN, uv),
            at(binding::LINE2_OUT, held[0]),
            at(binding::LINE2_IN_B, corrections),
            at(binding::LINE2_OUT_B, held[1]),
            at(binding::LINE1_IN, brightness),
            at(binding::LINE1_OUT, held[2]),
        ],
    );
    let main = (windowed.passes.iter()).position(|pass| pass.entry_point == "main");
    let main = main.expect("main");
    windowed.passes.insert(main, store);
    windowed.scratch = scratch;
    windowed
}

/// [`prepare`]'s passes, of the frozen layout where `groups` gives the ordinary layout's
/// groups of the short blur, their working scratch laid out as `window` where there is one,
/// and the groups they took.
#[expect(
    clippy::too_many_lines,
    reason = "darktable's set-up for colorequal, pass by pass in its order"
)]
fn laid_out_passes(
    settings: &Settings,
    input: &ImageDesc,
    whole: [u32; 2],
    scale: f32,
    profile: &WorkingProfile,
    groups: Option<Vec<usize>>,
    window: Option<Window>,
) -> (Prepared, Vec<usize>) {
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
        let prepared = Prepared {
            output: *input,
            passes: vec![main(0, 1, 2)],
            scratch: vec![Scratch::new(16); 3],
            readouts: Vec::new(),
            notes: Vec::new(),
            deferred: Vec::new(),
        };
        return (prepared, Vec::new());
    }

    // The working scratch's layout: the whole image, or a zoomed round area's window of
    // it, and each grid's window there, its cells where the whole grid has them.
    let image = window.map_or([0, 0, whole[0], whole[1]], |window| window.image);
    let laid = [image[2], image[3]];
    let pixels = u64::from(laid[0]) * u64::from(laid[1]);
    let windowed = |grid: Grid| {
        let at = grid_window(image, whole, grid.size);
        let laid = Grid {
            size: [at[2], at[3]],
            ..grid
        };
        (laid, [at[0], at[1], grid.size[0], grid.size[1]])
    };
    let (prefilter, prefilter_at) = windowed(setup.prefilter);
    let (guide, guide_at) = windowed(setup.guide);
    let image_uniforms = Uniforms {
        size: [laid[0], laid[1], 0, 0],
        whole: [whole[0], whole[1], 0, 0],
        corner: [image[0], image[1], 0, 0],
        ..Uniforms::default()
    };
    // A grid pass's: its grid's window, where in the whole grid that starts, and its size.
    let grid_uniforms = |(grid, at): (&Grid, [u32; 4])| Uniforms {
        size: [laid[0], laid[1], grid.size[0], grid.size[1]],
        mode: [0, u32::from(grid.resized), 0, u32::from(grid.in_place)],
        whole: [whole[0], whole[1], at[2], at[3]],
        corner: [image[0], image[1], at[0], at[1]],
        ..Uniforms::default()
    };

    let mut places = Places::new(&recursion_scratch(pixels, &prefilter, &guide), groups);
    let (image2, image1) = (8 * pixels, 4 * pixels);
    let (prefilter2, guide2, guide1) = (
        8 * prefilter.pixels(),
        8 * guide.pixels(),
        4 * guide.pixels(),
    );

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
            at(binding::UV, places.write(scratch::UV, image2)),
            at(
                binding::SATURATION,
                places.write(scratch::SATURATION, image1),
            ),
            at(binding::LIGHTNESS, places.write(scratch::LIGHTNESS, image1)),
        ],
    )];
    passes.extend(blurs(
        &mut places,
        (&[scratch::SATURATION], &[]),
        laid,
        1,
        p.sat_sigma,
        laid,
    ));

    // STEP 2: _prefilter_chromaticity. Its means, covariance and coefficients freeze
    // through a slow drag, but for its mean of the chromaticity where it blurs in place,
    // which is what it applies to (decision 176).
    let weights_table = floats(&[&setup.weights]);
    let prefilter_means: &[usize] = if prefilter.in_place {
        &[scratch::P1, scratch::P2]
    } else {
        &[scratch::GRID_UV, scratch::P1, scratch::P2]
    };
    places.freezing = !prefilter.in_place;
    let init = pass(
        "prefilter_init",
        PassKind::Reduction,
        grid_uniforms((&prefilter, prefilter_at)),
        Vec::new(),
        Some(prefilter.size),
        &[
            UNIFORMS,
            at(binding::UV, places.of(scratch::UV)),
            at(binding::GRID_UV, places.write(scratch::GRID_UV, prefilter2)),
            at(binding::P1, places.write(scratch::P1, prefilter2)),
            at(binding::P2, places.write(scratch::P2, prefilter2)),
        ],
    );
    passes.push(laid_out(init, &places));
    passes.extend(blurs(
        &mut places,
        (
            &[scratch::GRID_UV, scratch::P1, scratch::P2],
            prefilter_means,
        ),
        prefilter.size,
        2,
        prefilter.sigma,
        laid,
    ));
    places.freezing = true;
    let coefficients = pass(
        "prefilter_coefficients",
        PassKind::Reduction,
        Uniforms {
            shifts: [0.0, 0.0, CHROMA_FEATHERING, 0.0],
            ..grid_uniforms((&prefilter, prefilter_at))
        },
        Vec::new(),
        Some(prefilter.size),
        &[
            UNIFORMS,
            at(binding::GRID_UV, places.of(scratch::GRID_UV)),
            at(binding::P1, places.update(scratch::P1)),
            at(binding::P2, places.update(scratch::P2)),
            at(binding::C1, places.write(scratch::C1, prefilter2)),
        ],
    );
    passes.push(laid_out(coefficients, &places));
    // The coefficients: `a` in P1 and P2, `b` in C1.
    let a_and_b = [scratch::P1, scratch::P2, scratch::C1];
    passes.extend(blurs(
        &mut places,
        (&a_and_b, &a_and_b),
        prefilter.size,
        2,
        prefilter.sigma,
        laid,
    ));
    places.freezing = false;
    passes.push(pass(
        "prefilter_apply",
        PassKind::Reduction,
        Uniforms {
            shifts: [p.sat_shift, 0.0, 0.0, 0.0],
            ..grid_uniforms((&prefilter, prefilter_at))
        },
        vec![weights_table],
        Some(laid),
        &[
            UNIFORMS,
            TABLE,
            at(binding::UV, places.update(scratch::UV)),
            at(binding::GRID_UV, places.of(scratch::GRID_UV)),
            at(binding::P1, places.of(scratch::P1)),
            at(binding::P2, places.of(scratch::P2)),
            at(binding::C1, places.of(scratch::C1)),
            at(binding::SATURATION, places.of(scratch::SATURATION)),
        ],
    ));
    places.release(&[scratch::GRID_UV, scratch::P1, scratch::P2, scratch::C1]);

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
        Some(laid),
        &[
            UNIFORMS,
            TABLE,
            at(binding::UV, places.of(scratch::UV)),
            at(binding::SATURATION, places.of(scratch::SATURATION)),
            at(binding::LIGHTNESS, places.update(scratch::LIGHTNESS)),
            at(
                binding::CORRECTIONS,
                places.write(scratch::CORRECTIONS, image2),
            ),
            at(
                binding::BRIGHTNESS,
                places.write(scratch::BRIGHTNESS, image1),
            ),
            at(binding::WEIGHTS, places.write(scratch::WEIGHTS, image2)),
        ],
    ));
    places.release(&[scratch::SATURATION]);
    passes.extend(blurs(
        &mut places,
        (&[scratch::LIGHTNESS], &[]),
        laid,
        1,
        p.scharr_sigma,
        laid,
    ));

    // STEP 4: _guide_with_chromaticity. Blurring in place, darktable blurs the
    // corrections themselves, the hue's included, which `main` then reads; otherwise
    // copies on the guide's grid. Its means and coefficients freeze through a slow drag,
    // but for those of the image's own corrections and, where it blurs in place, its
    // mean of the chromaticity, which is what it applies to (decision 176).
    let (grid_corrections, grid_brightness) = if !guide.in_place {
        places.freezing = true;
        let downsample = pass(
            "guide_downsample",
            PassKind::Reduction,
            grid_uniforms((&guide, guide_at)),
            Vec::new(),
            Some(guide.size),
            &[
                UNIFORMS,
                at(binding::CORRECTIONS, places.of(scratch::CORRECTIONS)),
                at(binding::BRIGHTNESS, places.of(scratch::BRIGHTNESS)),
                at(
                    binding::GRID_CORRECTIONS,
                    places.write(scratch::GRID_CORRECTIONS, guide2),
                ),
                at(
                    binding::GRID_BRIGHTNESS,
                    places.write(scratch::GRID_BRIGHTNESS, guide1),
                ),
            ],
        );
        passes.push(laid_out(downsample, &places));
        (scratch::GRID_CORRECTIONS, scratch::GRID_BRIGHTNESS)
    } else {
        (scratch::CORRECTIONS, scratch::BRIGHTNESS)
    };
    let guide_means: &[usize] = if guide.in_place {
        &[scratch::P1, scratch::P2, scratch::C1, scratch::C2]
    } else {
        &[
            scratch::GRID_UV,
            scratch::P1,
            scratch::P2,
            scratch::GRID_CORRECTIONS,
            scratch::C1,
            scratch::C2,
        ]
    };
    places.freezing = !guide.in_place;
    let init = pass(
        "guide_init",
        PassKind::Reduction,
        grid_uniforms((&guide, guide_at)),
        Vec::new(),
        Some(guide.size),
        &[
            UNIFORMS,
            at(binding::UV, places.of(scratch::UV)),
            at(binding::GRID_CORRECTIONS, places.of(grid_corrections)),
            at(binding::GRID_BRIGHTNESS, places.of(grid_brightness)),
            at(binding::GRID_UV, places.write(scratch::GRID_UV, guide2)),
            at(binding::P1, places.write(scratch::P1, guide2)),
            at(binding::P2, places.write(scratch::P2, guide2)),
            at(binding::C1, places.write(scratch::C1, guide2)),
            at(binding::C2, places.write(scratch::C2, guide2)),
        ],
    );
    passes.push(laid_out(init, &places));
    passes.extend(blurs(
        &mut places,
        (
            &[
                scratch::GRID_UV,
                scratch::P1,
                scratch::P2,
                grid_corrections,
                scratch::C1,
                scratch::C2,
            ],
            guide_means,
        ),
        guide.size,
        2,
        guide.sigma,
        laid,
    ));
    passes.extend(blurs(
        &mut places,
        (&[grid_brightness], &[scratch::GRID_BRIGHTNESS]),
        guide.size,
        1,
        0.1 * guide.sigma,
        laid,
    ));
    places.freezing = true;
    let coefficients = pass(
        "guide_coefficients",
        PassKind::Reduction,
        Uniforms {
            shifts: [0.0, 0.0, PARAM_FEATHERING, 0.0],
            ..grid_uniforms((&guide, guide_at))
        },
        Vec::new(),
        Some(guide.size),
        &[
            UNIFORMS,
            at(binding::GRID_UV, places.of(scratch::GRID_UV)),
            at(binding::GRID_CORRECTIONS, places.of(grid_corrections)),
            at(binding::GRID_BRIGHTNESS, places.of(grid_brightness)),
            at(binding::P1, places.update(scratch::P1)),
            at(binding::P2, places.update(scratch::P2)),
            at(binding::C1, places.update(scratch::C1)),
            at(binding::C2, places.of(scratch::C2)),
        ],
    );
    passes.push(laid_out(coefficients, &places));
    places.release(&[scratch::C2]);
    if !guide.in_place {
        places.release(&[scratch::GRID_CORRECTIONS, scratch::GRID_BRIGHTNESS]);
    }
    passes.extend(blurs(
        &mut places,
        (&a_and_b, &a_and_b),
        guide.size,
        2,
        guide.sigma,
        laid,
    ));
    // The chromaticity the guide applies to: its blur, as darktable's in-place blur
    // leaves it, or the image's own, prefiltered.
    let base = if !guide.in_place {
        scratch::UV
    } else {
        scratch::GRID_UV
    };
    places.freezing = false;
    passes.push(pass(
        "guide_apply",
        PassKind::Reduction,
        grid_uniforms((&guide, guide_at)),
        Vec::new(),
        Some(laid),
        &[
            UNIFORMS,
            at(binding::GRID_UV, places.of(base)),
            at(binding::P1, places.of(scratch::P1)),
            at(binding::P2, places.of(scratch::P2)),
            at(binding::C1, places.of(scratch::C1)),
            at(binding::WEIGHTS, places.of(scratch::WEIGHTS)),
            at(binding::LIGHTNESS, places.of(scratch::LIGHTNESS)),
            at(binding::CORRECTIONS, places.update(scratch::CORRECTIONS)),
            at(binding::BRIGHTNESS, places.update(scratch::BRIGHTNESS)),
        ],
    ));

    // STEP 5.
    let read = [scratch::UV, scratch::CORRECTIONS, scratch::BRIGHTNESS].map(|c| places.of(c));
    passes.push(main(read[0], read[1], read[2]));

    // What `main` reads, the prefiltered chromaticity and the guided filter's corrections,
    // grids of the whole image at the pipe's scale: the zoomed interim resamples the fitted
    // pipeline's while the detail's round runs (decision 99; docs/ports/colorequal.md, The
    // zoomed interim).
    let mut scratch = places.scratch();
    for (buffer, channels) in read.into_iter().zip([2, 2, 1]) {
        scratch[buffer].interim = Interim::Resample {
            width: whole[0],
            height: whole[1],
            channels,
        };
    }
    let prepared = Prepared {
        output: *input,
        passes,
        scratch,
        readouts: Vec::new(),
        notes: Vec::new(),
        deferred: Vec::new(),
    };
    (prepared, places.groups)
}

#[cfg(test)]
mod tests;
