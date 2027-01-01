// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2016-2020  darktable developers (ported from src/develop/format.h)
// Copyright (C) 2009-2026  darktable developers (ported from src/develop/develop.c)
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

//! What an operation knows about the image: its data format at each stage, and the
//! camera's metadata.

use std::fmt;
use std::sync::Arc;

use apertrust_base::settings::Choice;
use serde::{Deserialize, Serialize};

use crate::RawHistogram;

/// How a buffer holds the image (`docs/engine.md`, Data).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    /// The mosaic as decoded: one 16-bit value per photosite, two to a 32-bit word.
    Mosaic16,
    /// The mosaic as one `f32` per photosite.
    Mosaic,
    /// Four `f32` per pixel, alpha passing through.
    Rgba,
}

impl Format {
    /// Bytes a buffer of `pixels` needs, rounded up to whole 32-bit words.
    pub fn buffer_size(self, pixels: u64) -> u64 {
        match self {
            Format::Mosaic16 => (pixels * 2).next_multiple_of(4),
            Format::Mosaic => pixels * 4,
            Format::Rgba => pixels * 16,
        }
    }

    pub fn is_mosaic(self) -> bool {
        matches!(self, Format::Mosaic16 | Format::Mosaic)
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Format::Mosaic16 => "16-bit mosaic",
            Format::Mosaic => "mosaic",
            Format::Rgba => "RGBA",
        })
    }
}

/// The image a pass reads or writes: its size and format, the part of its stage it is,
/// and what earlier operations did to it that later ones need, as darktable's buffer
/// descriptor carries it (`dt_iop_buffer_dsc_t`, decision 21).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ImageDesc {
    pub width: u32,
    pub height: u32,
    pub format: Format,
    /// Where the image's top-left pixel sits on the sensor, in photosites at full
    /// resolution: (0, 0) for the readout, rawprepare's crop corner after it. For a
    /// mosaic it fixes each photosite's filter colour and row and column parity, as
    /// darktable's shifted filter pattern does (decision 21).
    pub sensor_origin: [u32; 2],
    /// The value each of red, green and blue reaches where the sensor saturates:
    /// darktable's `processed_maximum`, 1 after rawprepare, times the white balance
    /// coefficients after temperature.
    pub maximum: [f32; 3],
    /// The white balance coefficients this image carries, 1 before temperature, the
    /// camera's D65 ones once colorin completes the late correction: darktable's
    /// `dsc.temperature.coeffs`. What White balance applied stays in the image context
    /// ([`ImageContext::applied_white_balance`]).
    pub white_balance: [f32; 3],
    /// rawprepare's black, its four levels averaged and rounded, and its white point, in
    /// raw units, as its parameters set them: darktable's `dsc.rawprepare`, which
    /// exposure's automatic mode turns a raw value into EV with (decision 87). 0 before
    /// rawprepare, and on an image that is not a raw.
    pub raw_black: u32,
    pub raw_white: u32,
    /// Its stage's image at full resolution (decision 16): the developed image, or after
    /// an operation that moves pixels, that operation's output. The planner sets it for
    /// every RGBA image; a mosaic's is (0, 0), since it lies on the sensor, in no stage.
    pub extent: [u32; 2],
    /// Its stage's image at the pipe's scale (decision 15), which whole-image passes
    /// cover: `extent` up to the viewport's downscale or an export's resample, the fitted
    /// size after the downscale, with geometry each stage's [`Extent::scaled`], and after
    /// the resample its output, darktable's `floor(scale × W)` by `floor(scale × H)`. The
    /// planner sets it for every RGBA image; a mosaic's is (0, 0), as its `extent` is.
    pub scaled_extent: [u32; 2],
    /// Where its top-left pixel lies in its stage's image at the pipe's scale (decision
    /// 16): (0, 0) for the whole image, a region's corner otherwise, so the image is the
    /// region `origin`, `width` and `height`. The planner sets it for every RGBA image; a
    /// mosaic's is (0, 0), since `sensor_origin` places it.
    pub origin: [u32; 2],
    /// The region of its stage at the pipe's scale a warp clamps its positions to and
    /// mirrors its taps at, x, y, width and height (decision 25). On the input a geometry's
    /// `prepare` gets, the region the untiled plan of the same pipe and scale gives it as
    /// its input, [`Geometry::input_region`] of the untiled requirement, the same in every
    /// tile and pipe; untiled, at an export's size too, it is the image's own region.
    /// Every other description carries its own region here, as [`ImageDesc::region`] gives
    /// it. It is hashed into no key: a geometry that reads it puts it in its uniforms.
    ///
    /// [`Geometry::input_region`]: crate::Geometry::input_region
    pub bounds: [u32; 4],
}

impl fmt::Display for ImageDesc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}×{} {}", self.width, self.height, self.format)
    }
}

impl ImageDesc {
    /// An image whose top-left pixel is the sensor's, untouched by any operation, and
    /// which, in RGBA, is its stage's whole image, at full resolution.
    pub const fn new(width: u32, height: u32, format: Format) -> Self {
        let extent = match format {
            Format::Rgba => [width, height],
            Format::Mosaic16 | Format::Mosaic => [0, 0],
        };
        Self {
            width,
            height,
            format,
            sensor_origin: [0, 0],
            maximum: [1.0; 3],
            white_balance: [1.0; 3],
            raw_black: 0,
            raw_white: 0,
            extent,
            scaled_extent: extent,
            origin: [0, 0],
            bounds: [0, 0, width, height],
        }
    }

    /// The part of its stage's image at the pipe's scale it holds: x, y, width, height.
    pub fn region(&self) -> [u32; 4] {
        [self.origin[0], self.origin[1], self.width, self.height]
    }

    /// darktable `dt_iop_get_processed_maximum`: the largest channel's maximum, at
    /// least 1.
    pub fn processed_maximum(&self) -> f32 {
        self.maximum.into_iter().fold(1.0, f32::max)
    }

    pub const fn rgba(width: u32, height: u32) -> Self {
        Self::new(width, height, Format::Rgba)
    }

    /// Whether a buffer for `other` can hold this image: the same size and format,
    /// wherever on the sensor it sits.
    pub fn fits(&self, other: &ImageDesc) -> bool {
        (self.width, self.height, self.format) == (other.width, other.height, other.format)
    }

    pub fn buffer_size(&self) -> u64 {
        self.format
            .buffer_size(u64::from(self.width) * u64::from(self.height))
    }
}

/// A stage's image, as a [`Geometry`](crate::Geometry) maps regions of it (decision 16).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Extent {
    /// The image at full resolution.
    pub full: [u32; 2],
    /// The image at the pipe's scale: `full` times the scale, rounded once by the planner
    /// for every stage, so that the sides a quarter turn swaps stay equal.
    pub scaled: [u32; 2],
    /// Pixels at the pipe's scale per pixel at full resolution, as the pass header has it.
    pub scale: f32,
}

/// Which render a pipe makes, as its operations see it (decision 16): darktable's pipe
/// type, for the pipes Apertrust has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PipeKind {
    /// An export at full resolution, whole or tile by tile.
    Export,
    /// The viewport, fitted to its panel, and the stills, which are its plans: its
    /// operations after its downscale are never tiled.
    Viewport,
}

/// What an operation knows about the image it runs on, besides its parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageContext {
    /// The developed image at full resolution: after the raw's crop.
    pub width: u32,
    pub height: u32,
    /// Pixels at the pipe's scale per pixel at full resolution, at most 1.
    pub scale: f32,
    /// The part of the developed image the pipe produces, at full resolution: x, y,
    /// width, height. The whole image, but for a tile of a tiled export (decision 13).
    pub region: [u32; 4],
    /// Which render the pipe makes, which the planner sets (decision 16).
    pub pipe: PipeKind,
    /// The camera's metadata, for a raw; `None` for an image that is not one.
    pub camera: Option<Camera>,
    /// The pipe's output profile, for `prepare` alone: what colorout reports through
    /// [`Operation::output_profile`](crate::Operation::output_profile), which the planner
    /// asks every instance before any `prepare`; `None`, the working profile, when no
    /// instance of the pipe reports one (decision 26). `defaults` never sees it.
    pub output_profile: Option<OutputProfile>,
    /// In the viewport, for `prepare` alone and only for an operation that opts in
    /// through [`Operation::whole_image_at_full_resolution`](crate::Operation), the
    /// full-resolution image its downscale read, which its whole-image passes may bind as
    /// [`Resource::FullResolution`](crate::Resource) to compute their results at full
    /// resolution (decision 15). `None` everywhere else, and where the viewport cannot
    /// give it: its full resolution in tiles, or an operation between it and the
    /// downscale.
    pub full_resolution: Option<ImageDesc>,
    /// The raw's histogram, for `prepare` alone, once the engine has counted it: it
    /// counts it on the GPU, once per photo, only while an operation reads it
    /// ([`Operation::reads_raw_histogram`](crate::Operation)), and hands it to every
    /// `prepare` from then on (decision 87). `None` on an image that is not a raw, and
    /// until an operation asks; an operation that reads it renders without it as it can,
    /// exposure's automatic mode as manual mode.
    pub raw_histogram: Option<RawHistogram>,
    /// For `prepare` alone, for an instance whose operation returns a
    /// [`Geometry`](crate::Geometry), the region of its stage at the pipe's scale that it
    /// writes, x, y, width and height: darktable's `roi_out`, which a warp's positions
    /// start from (decision 25). The planner sets it per instance; `None` for every other
    /// instance, and outside a plan.
    pub output_region: Option<[u32; 4]>,
    /// The warp interpolator setting's choice, `processing.warp_interpolator`, darktable's
    /// "pixel interpolator (warp)", which every operation that warps samples its input with
    /// and widens its input region by (decision 123): one value for every warp of the
    /// plan, which the session and the CLI set from the setting. Bicubic, darktable's
    /// default, where nothing sets it.
    pub warp_interpolator: WarpInterpolator,
    /// For `prepare` alone, the region of its input's stage at the pipe's scale that the
    /// pipe's whole output, untiled, needs, x, y, width and height, where that is less
    /// than the stage: before a geometry that keeps part of it, as crop's window
    /// (decision 16). Whole-image passes cover it, not the stage, as darktable's export
    /// computes them on its `roi_in`, and only an operation that answers
    /// [`Operation::whole_image_covers_window`](crate::Operation) is planned with them
    /// there. The planner sets it per instance. A first round's plans, which leave out
    /// the geometries after their operation, are planned with the window the whole plan
    /// gives their last stage, which the planner works back through any geometry they
    /// hold, as orientation's turn before the tone equalizer; `None` where the output
    /// needs the whole stage, and outside a plan.
    pub window: Option<[u32; 4]>,
    /// The Adjust photo mode on (decision 124): its operation and the view it asks of it,
    /// set by the session in the viewport's plans alone, never in an export's, a
    /// thumbnail's, a still's or the golden harness's, where darktable gives a module's
    /// pipe its focus (`dt_iop_has_focus`). The operation reads its view through
    /// [`ImageContext::photo_mode_view`] and gives it the meaning it declares, as rotate
    /// and perspective takes its margins full under `uncropped`. `None` with no Adjust
    /// photo mode on.
    #[serde(default)]
    pub photo_mode: Option<PhotoModeView>,
    /// The View on (decision 107): the operation that shows it and its word, set by the
    /// session in the viewport's plans alone, as [`Self::photo_mode`] is. The operation
    /// reads it through [`ImageContext::view_of`] and shows the view in place of its
    /// output, as the tone equalizer its zones under `zones`; for a view shown alone
    /// ([`ViewDef::alone`](crate::ViewDef::alone)) the planner leaves out every operation
    /// after it but those that move pixels, as darktable's pass-through display skips every
    /// module after the one shown but those that distort (`pixelpipe_hb.c`,
    /// `dt_pipe_mask_display`). `None` with no View on.
    #[serde(default)]
    pub view: Option<OperationView>,
    /// For colorout's `prepare` alone: whether the pipe's output marks the colours outside
    /// the output profile's gamut in its fourth channel, 1 where a channel of the output's
    /// linear RGB is below 0, which a tone curve clips to 0, else 0, for the Viewer's out of
    /// gamut overlay (`docs/gui.md`, The scopes). Set by the session in the live frame's
    /// plans alone, as [`Self::photo_mode`] is; `false` in an export's, a thumbnail's, a
    /// still's and the golden harness's, whose fourth channel passes through.
    #[serde(default)]
    pub marks_gamut: bool,
    /// For `prepare` alone: whether it lays out its scratch as the frozen layout of a slow
    /// slider drag (decision 176), every result of its passes marked
    /// [`Pass::frozen_in_drag`](crate::Pass::frozen_in_drag) that a later pass reads in a
    /// buffer of its own, which no pass not frozen writes or takes as a free one. Its
    /// passes are those of the ordinary layout, in the same order with the same bytes:
    /// only their scratch bindings and the scratch sizes differ, and the two render the
    /// same frame bit for bit. Set in the viewport plan of a drag that freezes alone,
    /// outside a tiled viewport; `false` in every other plan, an export's, its rounds', a
    /// detail's, a still's, a thumbnail's and the golden harness's.
    #[serde(default)]
    pub drag_freeze: bool,
    /// For `prepare` alone: whether it leaves out setup work that may take long (decision
    /// 179), using what its operation has kept, rendering as it can without the rest and
    /// listing what it left out in [`Prepared::deferred`](crate::Prepared::deferred), which
    /// a job then runs through [`Operation::run_setup`](crate::Operation::run_setup). Set
    /// in every plan the engine thread builds: the live viewport's, its tiles', the zoomed
    /// detail's and its rounds', the live photo's rendered thumbnail's and the values
    /// report's plan of the notes. `false`, the default, in an export's plans, the golden
    /// harness's, the CLI's own renders and the tests', whose `prepare` does the work
    /// itself, so a plan that forgets to set it is slow, never inexact.
    #[serde(default)]
    pub defer_setup: bool,
    /// For a tool's pure functions alone, a tool that reads it
    /// (`ProcessingDefinition::reads_stage`): the size at full resolution of the stage its
    /// first operation reads, as the edit's operations before it leave the developed image
    /// in an export, Crop's input after Orientation's turn. The session sets it on the
    /// context it hands that tool and reports it with the tool's state, which the app sets
    /// on its own copy for the tool's calls. `None` in every plan: `prepare`, `defaults`
    /// and `geometry` never read it.
    #[serde(default)]
    pub stage: Option<[u32; 2]>,
    /// What White balance applied, for `prepare`: darktable's `pipe->wb`, which
    /// temperature's `commit_params` sets for the whole pipe and the operations after it
    /// read, past colorin too (decisions 21 and 27). The planner asks every instance
    /// ([`Operation::applied_white_balance`](crate::Operation::applied_white_balance))
    /// before any `prepare`, and hands the answer on; neutral, as darktable's
    /// `dt_dev_wb_set_neutral`, where none answers. The session finds it the same way
    /// for the context it hands the tools, whose pure functions read it as darktable's
    /// GUI reads `dt_dev_get_gui_wb`: Colour calibration's lights. `defaults` never reads
    /// it.
    #[serde(default)]
    pub applied_white_balance: AppliedWhiteBalance,
    /// For a tool's pure functions alone: where Colour calibration takes the light it
    /// adapts from, as the edit's instances give it, darktable's `_cat_source`, which
    /// temperature's GUI asks through `dt_dev_cat_overrides_wb` (decision 27). The session
    /// finds it ([`Operation::cat_source`](crate::Operation::cat_source)) for the context
    /// it hands the tools, as it finds [`Self::applied_white_balance`]: White balance's
    /// page reads it for its handed-over and doubled states. [`CatSource::None`] in every
    /// plan: `prepare`, `defaults` and `geometry` never read it.
    #[serde(default)]
    pub cat_source: CatSource,
    /// For `prepare` alone, in a zoomed detail's round run area by area (decision 99), for
    /// the operation whose round it is, which declares a whole-image reach
    /// ([`Operation::whole_image_reach`](crate::Operation::whole_image_reach)): the area of
    /// its stage, or of its window, at the pipe's scale, x, y, width and height, whose
    /// values its whole-image passes compute. They write the held results, the buffers its
    /// later passes bind, only within the area and at their places in the layout of the
    /// whole stage or window, as without an area. Its input is the area grown by the reach
    /// on every side and by the first round's overlap to the right and below, as large for
    /// every area of the round, moved rather than shrunk at the stage's or the window's
    /// edges ([`round_window`]), and its working scratch, every other buffer, is laid out
    /// as that input. The planner tells it to the round's operation alone, the last of the
    /// round's plan. `None` everywhere else, a round over the whole stage at once among
    /// them, and in every pipe but the detail's rounds.
    #[serde(default)]
    pub round_area: Option<[u32; 4]>,
}

/// The input of an area's round (decision 99, [`ImageContext::round_area`]): an area of
/// `edge` pixels a side at most, `area`, grown by `reach` on every side and by `overlap`
/// to the right and below, as large for every area of the round however small the area,
/// and moved rather than shrunk to lie inside `within`, the stage or its window, all x, y,
/// width and height at the pipe's scale. It holds every pixel the area's values read.
pub fn round_window(
    area: [u32; 4],
    edge: u32,
    reach: u32,
    overlap: u32,
    within: [u32; 4],
) -> [u32; 4] {
    let axis = |start: u32, from: u32, length: u32| {
        let grown = edge.saturating_add(reach.saturating_mul(2));
        let size = grown.saturating_add(overlap).min(length);
        let at = start
            .saturating_sub(reach)
            .clamp(from, from + length - size);
        (at, size)
    };
    let [x, y, ..] = area;
    let [wx, wy, width, height] = within;
    let (left, columns) = axis(x, wx, width);
    let (top, rows) = axis(y, wy, height);
    [left, top, columns, rows]
}

/// Where Colour calibration takes the light it adapts from, darktable's
/// `dt_dev_cat_source_t` (`src/develop/develop.h`, darktable's master at the commit
/// decision 27 names): ordered, the most of every instance's answer describing the whole
/// pipe, as darktable's `_cat_source` takes it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CatSource {
    /// No instance adapts: darktable's `DT_DEV_CAT_NONE`.
    #[default]
    None,
    /// An instance adapts from a light of its own, so White balance no longer sets the
    /// light: darktable's `DT_DEV_CAT_OWN_ILLUMINANT`, `dt_dev_cat_overrides_wb`.
    OwnLight,
    /// An instance adapts from the light White balance applied: darktable's
    /// `DT_DEV_CAT_FROM_WB`.
    FromWhiteBalance,
}

/// What White balance applied to the image, as darktable's `dt_dev_wb_t` holds it
/// (`src/develop/format.h`, darktable's master at the commit decision 27 names): the
/// coefficients temperature multiplied the mosaic by, the camera's D65 ones it is
/// measured against, and the two modes the operations after it read.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AppliedWhiteBalance {
    /// The coefficients of red, green and blue temperature applied, 1 where it applied
    /// none: darktable's `coeffs`.
    pub coefficients: [f32; 3],
    /// The camera's D65 coefficients, an image constant, as temperature's
    /// `reload_defaults` finds them: darktable's `D65coeffs`, in f64 as darktable keeps
    /// them.
    pub d65: [f64; 3],
    /// Whether colorin is to complete the late correction, from the applied coefficients
    /// to the D65 ones: darktable's `late_correction`.
    pub late_correction: bool,
    /// Whether temperature is in its Camera reference mode: darktable's
    /// `camera_reference`.
    pub camera_reference: bool,
    /// Whether temperature ran over the image: darktable's `dsc.temperature.enabled`,
    /// which `dt_dev_wb_late_correction` reads with `late_correction`.
    pub ran: bool,
}

impl AppliedWhiteBalance {
    /// darktable's `dt_dev_wb_set_neutral`: nothing applied, nothing to complete.
    pub const NEUTRAL: Self = Self {
        coefficients: [1.0; 3],
        d65: [1.0; 3],
        late_correction: false,
        camera_reference: false,
        ran: false,
    };

    /// darktable's `dt_dev_wb_late_correction`: whether an operation after temperature
    /// completes the late correction, only where temperature ran.
    pub fn completes_late_correction(&self) -> bool {
        self.ran && self.late_correction
    }

    /// darktable's `dt_dev_wb_get_rgb_correction` with `apply` set: the ratios that take
    /// the image balanced with the applied coefficients to the D65 ones, each D65
    /// coefficient over the applied one in f64, then rounded to f32, as darktable's, or 1
    /// where the applied one is not above 1e-6.
    pub fn correction(&self) -> [f32; 3] {
        [0, 1, 2].map(|c| {
            let coefficient = self.coefficients[c];
            if coefficient > 1e-6 {
                (self.d65[c] / f64::from(coefficient)) as f32
            } else {
                1.0
            }
        })
    }

    /// [`Self::correction`] where the late correction is to be completed
    /// ([`Self::completes_late_correction`]), else 1 in every channel.
    pub fn late_correction_ratios(&self) -> [f32; 3] {
        if self.completes_late_correction() {
            self.correction()
        } else {
            [1.0; 3]
        }
    }

    /// Whether the data are prepared for colour calibration: the late correction or
    /// Camera reference, whose coefficients are the camera's reference, as colour
    /// calibration's `_illuminant_xy_from_wb_or_D50` asks.
    pub fn prepared(&self) -> bool {
        self.late_correction || self.camera_reference
    }

    /// Whether the data are at the camera's reference, colour calibration's
    /// `_dev_is_D65_chroma`: the late correction, or the coefficients within 1e-5 of the
    /// D65 ones.
    pub fn at_reference(&self) -> bool {
        self.late_correction
            || (0..3).all(|c| (self.coefficients[c] - self.d65[c] as f32).abs() < 1e-5)
    }

    /// Colour calibration's `_get_d65_correction_ratios` for a colour raw: 1 where the
    /// data are at the camera's reference ([`Self::at_reference`]); otherwise
    /// [`Self::correction`], where the D65 ones are valid and some coefficient exceeds 1,
    /// else 1.
    pub fn d65_correction_ratios(&self) -> [f32; 3] {
        let at_reference = self.at_reference();
        let valid = self.d65.iter().all(|&v| v > 0.0);
        let changed = self.coefficients.iter().any(|&v| v > 1.0);
        if !at_reference && valid && changed {
            self.correction()
        } else {
            [1.0; 3]
        }
    }
}

impl Default for AppliedWhiteBalance {
    fn default() -> Self {
        Self::NEUTRAL
    }
}

/// An Adjust photo mode's operation and view in a plan ([`ImageContext::photo_mode`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhotoModeView {
    /// The operation whose controls the photo mode puts on the photo, by its id.
    pub operation: String,
    /// A word of that operation's
    /// [`Manifest::photo_mode_views`](crate::Manifest::photo_mode_views), or none.
    pub view: Option<String>,
}

/// A View's operation and word in a plan ([`ImageContext::view`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationView {
    /// The operation that shows it, by its id.
    pub operation: String,
    /// A word of that operation's [`Manifest::views`](crate::Manifest::views).
    pub view: String,
    /// The checkerboard a view that lays the render over one draws where what it shows
    /// does not reach, as Colour balance's views of its ranges (decision 138); the others
    /// read none.
    #[serde(default)]
    pub checkerboard: Checkerboard,
}

/// A View's checkerboard (decisions 107 and 138): darktable's mask display's two colours
/// and its squares' side, which the app takes from its theme in place of darktable's
/// settings (decision 107, rule 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Checkerboard {
    /// The colour of the squares beside the first one, darktable's first colour, in sRGB.
    pub light: [u8; 3],
    /// The first square's colour, at the image's top-left, darktable's second, in sRGB.
    pub dark: [u8; 3],
    /// A square's side in the pipe's pixels, the theme's points at the screen's scale, as
    /// darktable's `DT_PIXEL_APPLY_DPI`; at least 2, as darktable's.
    pub size: u32,
}

impl Default for Checkerboard {
    /// darktable's defaults (`colorbalancergb.c`, `gui_init`): white and its 0.18 grey, in
    /// sRGB #FFFFFF and #767676, 8 pixels a square.
    fn default() -> Self {
        Self {
            light: [255; 3],
            dark: [118; 3],
            size: 8,
        }
    }
}

/// darktable's warp interpolators, in its `dt_interpolation_type` order (decision 123):
/// plain data here, `apertrust_color::interpolation::Interpolator` in a warp's setup, and
/// the options of the setting `processing.warp_interpolator` by darktable's names.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WarpInterpolator {
    Bilinear,
    /// darktable's default.
    #[default]
    Bicubic,
    Lanczos2,
    Lanczos3,
}

impl Choice for WarpInterpolator {
    const OPTIONS: &'static [(WarpInterpolator, &'static str)] = &[
        (WarpInterpolator::Bilinear, "bilinear"),
        (WarpInterpolator::Bicubic, "bicubic"),
        (WarpInterpolator::Lanczos2, "lanczos2"),
        (WarpInterpolator::Lanczos3, "lanczos3"),
    ];
}

impl ImageContext {
    /// An image that is not a raw, exported at full resolution.
    pub fn full(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            scale: 1.0,
            region: [0, 0, width, height],
            pipe: PipeKind::Export,
            camera: None,
            output_profile: None,
            full_resolution: None,
            raw_histogram: None,
            output_region: None,
            warp_interpolator: WarpInterpolator::Bicubic,
            window: None,
            photo_mode: None,
            view: None,
            marks_gamut: false,
            drag_freeze: false,
            defer_setup: false,
            stage: None,
            applied_white_balance: AppliedWhiteBalance::NEUTRAL,
            cat_source: CatSource::None,
            round_area: None,
        }
    }

    /// This context for a tool that reads the stage its first operation reads, with
    /// `stage` set ([`Self::stage`]): borrowed as it is where `stage` is `None`.
    pub fn with_stage(&self, stage: Option<[u32; 2]>) -> std::borrow::Cow<'_, ImageContext> {
        match stage {
            Some(_) => std::borrow::Cow::Owned(ImageContext {
                stage,
                ..self.clone()
            }),
            None => std::borrow::Cow::Borrowed(self),
        }
    }

    /// The view the Adjust photo mode on asks of `operation` ([`ImageContext::photo_mode`]):
    /// `None` where no Adjust photo mode is on, or it is another operation's, or it asks
    /// for none.
    pub fn photo_mode_view(&self, operation: &str) -> Option<&str> {
        let on = self.photo_mode.as_ref()?;
        (on.operation == operation)
            .then_some(on.view.as_deref())
            .flatten()
    }

    /// The View `operation` shows in place of its output ([`ImageContext::view`]): `None`
    /// where no View is on, or it is another operation's.
    pub fn view_of(&self, operation: &str) -> Option<&str> {
        let on = self.view.as_ref()?;
        (on.operation == operation).then_some(on.view.as_str())
    }

    /// The whole image at the pipe's scale that a whole-image pass covers and lays its
    /// scratch out as: its input's stage, after a geometry that geometry's output
    /// (decision 16), as the planner gives it in every pipe, `scaled_extent` (decision
    /// 15). A tile of an export holds the part of it at its `origin`, which the pass
    /// header's origin carries to the kernel.
    pub fn whole_image(&self, input: &ImageDesc) -> [u32; 2] {
        input.scaled_extent
    }
}

/// An output profile as the matrices between its linear RGB and XYZ D50, f32 by rows:
/// what darktable's filmic rgb reads of the pipe's output profile
/// (`dt_ioppr_get_pipe_output_profile_info`, decision 26).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OutputProfile {
    /// Linear RGB to XYZ D50: darktable's `matrix_in`.
    pub rgb_to_xyz_d50: [[f32; 3]; 3],
    /// XYZ D50 to linear RGB: darktable's `matrix_out`.
    pub xyz_d50_to_rgb: [[f32; 3]; 3],
}

/// A raw's metadata, as the decoder reports it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    /// The camera's maker, as darktable's `camera_maker` (decision 24).
    pub make: String,
    /// The camera's model, as darktable's `camera_model`: an alias resolved to the
    /// camera it is another name for.
    pub model: String,
    /// The name the file's camera has, as darktable's `camera_alias`: `model`, unless
    /// the camera is an alias of another.
    pub alias: String,
    /// The whole sensor readout, the mosaic as uploaded.
    pub width: u32,
    pub height: u32,
    /// The colour filter array; `None` for a monochrome sensor.
    pub cfa: Option<Pattern<u32>>,
    /// Black level per position of a repeating pattern.
    pub black: Pattern<f32>,
    pub white: f32,
    /// As-shot multipliers per CFA colour, green 1; `None` if the file records none.
    pub white_balance: Option<Vec<f32>>,
    /// XYZ to camera RGB under D65, by rows; `None` if the decoder has none.
    pub xyz_to_camera: Option<[[f32; 3]; 3]>,
    /// Whether `xyz_to_camera` is the raw's own, a DNG's, as darktable derives its
    /// embedded matrix (`d65_color_matrix`) from the file's tags; false where it is the
    /// decoder's camera table's, darktable's standard matrix, or there is none.
    pub embedded_matrix: bool,
    /// The active area, every valid photosite, which rawprepare keeps: x, y, width,
    /// height on the readout.
    pub crop: [u32; 4],
    /// The manufacturer's declared image, inside the active area, which demosaic
    /// writes: x, y, width, height on the readout (decision 23).
    pub declared: [u32; 4],
    /// The exposure compensation set on the camera, in EV; 0 if unrecorded.
    pub exposure_bias: f32,
    /// The ISO the photo was taken at, as darktable's `exif_iso`; 0 if unrecorded.
    pub iso: f32,
    /// A DNG's LinearResponseLimit: the fraction of the white point up to which the
    /// sensor responds linearly; 1 if unrecorded, as darktable takes it.
    pub linear_response_limit: f32,
    /// A DNG's DefaultUserCrop after darktable's checks (`_check_usercrop`, decision 24):
    /// top, left, bottom and right as fractions of the image, from which crop's defaults
    /// start, as darktable's `usercrop`; `None` where the raw has none they keep.
    #[serde(default)]
    pub user_crop: Option<[f32; 4]>,
    /// The corrections the raw records for its lens, as darktable reads them, its
    /// `exif_correction_type` and `exif_correction_data` (decision 25); `None` where
    /// darktable finds none: a DNG's, Sony's, Fujifilm's, Olympus's or Panasonic's.
    pub lens_correction: Option<LensCorrection>,
    /// The exposure the camera held back from the raw in a highlight-preserving mode, in
    /// EV, as darktable's `exif_highlight_preservation` estimates it from the maker notes
    /// (decision 24); 0 where they record none.
    pub highlight_preservation: f32,
    /// How far a DNG says its raw data is to be brightened, in EV, as darktable 5.8.0's
    /// `dng_baseline_exposure` reads it (decision 24): BaselineExposure plus
    /// BaselineExposureOffset, each where it holds one value, clamped to ±10; 0 where
    /// neither is recorded or their sum is not finite. Exposure adds it to its default.
    #[serde(default)]
    pub baseline_exposure: f32,
    /// How the photo is to be turned upright, as darktable's `dt_image_t::orientation`
    /// holds it, from the EXIF Orientation tag (`dt_image_orientation_to_flip_bits`): its
    /// flip bits, 1 flipping the rows (`ORIENTATION_FLIP_Y`), 2 the columns
    /// (`ORIENTATION_FLIP_X`) and 4 swapping the axes after them
    /// (`ORIENTATION_SWAP_XY`); 0 where the raw records none.
    pub orientation: u8,
    /// The focal length the photo was taken at, in mm, as darktable's `exif_focal_length`
    /// (`src/common/exif.cc`); 0 where the raw records none.
    pub focal_length: f32,
    /// The crop factor of the camera's sensor, as darktable's `exif_crop`, from the
    /// 35 mm equivalent focal length, the focal plane's resolution, Olympus's sensor
    /// diagonal or darktable's table by model (`src/common/exif.cc`); 0 where none is
    /// found.
    pub crop_factor: f32,
    /// darktable's white balance presets for the camera (decisions 24 and 27), its entries
    /// in the order of darktable's `data/wb_presets.json`; empty for a camera the file does
    /// not list, and for an image that is not a raw.
    #[serde(default)]
    pub white_balance_presets: Arc<[WhiteBalancePreset]>,
    /// What the EXIF says of the camera and the lens for the Lensfun method: the names
    /// lensfun's database is searched by, and the aperture and focus distance its defaults
    /// take (`docs/ports/lens-lensfun.md`, The lens's identity).
    #[serde(default)]
    pub exif_lens: ExifLens,
    /// Whether the camera applied its own shading compensation, brightening the corners in
    /// the raw data, as darktable's `exif_shading_compensation`: Panasonic's maker note tag
    /// 0x008a or Olympus's CameraSettings tag 0x050c, one value, 1. A Lensfun vignetting
    /// correction then corrects the corners a second time.
    #[serde(default)]
    pub shading_compensation: bool,
}

/// What darktable's lens correction reads from the EXIF to find the camera and the lens in
/// lensfun's database and to set its defaults (`reload_defaults`), each empty or 0 where
/// the raw records none, as darktable's image holds them. The focal length and the crop
/// factor it reads are [`Camera::focal_length`] and [`Camera::crop_factor`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ExifLens {
    /// The camera's maker as the EXIF writes it, trimmed, darktable's `exif_maker`, which
    /// the database's cameras are searched by: not [`Camera::make`], darktable's own name.
    pub maker: String,
    /// The camera's model as the EXIF writes it, trimmed, darktable's `exif_model`.
    pub model: String,
    /// The lens's name, darktable's `exif_lens`: Panasonic's lens type, else rawler's name
    /// from the lens data it resolves, else LensModel, with darktable's renamings.
    pub lens: String,
    /// The f-number, darktable's `exif_aperture`.
    pub aperture: f32,
    /// The focus distance in m, darktable's `exif_focus_distance`, from Canon's, Olympus's
    /// and Sony's maker notes or SubjectDistance; Nikon's lens data is not read.
    pub focus_distance: f32,
}

/// One entry of the camera's white balance presets, darktable's `dt_wb_data` without its
/// make and model. A preset is the run of entries of one name, one per fine tuning the file
/// gives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WhiteBalancePreset {
    /// The preset's name, lowercased as darktable's reader lowercases it: "daylight",
    /// "5000k".
    pub name: String,
    /// The fine tuning the entry is at, in darktable's steps; 0 where the file gives none.
    pub tuning: i32,
    /// The multipliers of red, green, blue and the fourth colour, as the file gives them:
    /// green not normalised, the fourth 0 on a three-colour sensor.
    pub channels: [f64; 4],
}

/// A lens's corrections as the raw records them: darktable's `dt_image_correction_data_t`
/// by its type, each value as darktable stores it after its checks (`src/common/exif.cc`).
/// Lens correction computes every table from them (decision 25).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum LensCorrection {
    Sony(SonyCorrection),
    Fujifilm(FujifilmCorrection),
    Dng(DngCorrection),
    Olympus(OlympusCorrection),
    Panasonic(PanasonicCorrection),
}

/// A Sony raw's DistortionCorrParams, ChromaticAberrationCorrParams and
/// VignettingCorrParams, darktable's `sony`: knot i lies at radius (i + 0.5) / (nc − 1)
/// of the half-diagonal.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SonyCorrection {
    /// The knots, at most 16; every array is 0 past them.
    pub nc: u32,
    /// The input radius over the output radius is 1 + distortion · 2⁻¹⁴.
    pub distortion: [i16; 16],
    /// Red's radius factor, 1 + ca_r · 2⁻²¹.
    pub ca_r: [i16; 16],
    /// Blue's radius factor, 1 + ca_b · 2⁻²¹.
    pub ca_b: [i16; 16],
    /// The brightness, 2^(0.5 − 2^(vignetting · 2⁻¹³ − 1)).
    pub vignetting: [i16; 16],
}

/// A RAF's GeometricDistortionParams, ChromaticAberrationParams and VignettingParams,
/// from its FujiIFD, darktable's `fuji`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FujifilmCorrection {
    /// The knots: 9 in the X-Trans IV and V layout, 11 in the X-Trans I to III one; every
    /// array is 0 past them.
    pub nc: u32,
    /// The knots' scale: 1.25 in the camera's 1.25× crop modes, else 1.
    pub cropf: f32,
    /// The radii, normalised to the half-diagonal before `cropf`.
    pub knots: [f32; 11],
    /// The input radius over the output radius is 1 + distortion / 100.
    pub distortion: [f32; 11],
    /// Red's radius factor, 1 + ca_r.
    pub ca_r: [f32; 11],
    /// Blue's radius factor, 1 + ca_b.
    pub ca_b: [f32; 11],
    /// The brightness, in percent.
    pub vignetting: [f32; 11],
}

/// A DNG's OpcodeList3, its last WarpRectilinear and FixVignetteRadial, darktable's `dng`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DngCorrection {
    /// WarpRectilinear's planes, 1 or 3.
    pub planes: u32,
    /// Per plane, kr0 to kr3, kt0 and kt1: the input radius over the output radius is
    /// kr0 + kr1 r² + kr2 r⁴ + kr3 r⁶, r normalised to the half-diagonal.
    pub cwarp: [[f32; 6]; 3],
    /// WarpRectilinear's centre, which darktable does not read.
    pub centre_warp: [f32; 2],
    /// FixVignetteRadial's k0 to k4: the gain is 1 + k0 r² + k1 r⁴ + k2 r⁶ + k3 r⁸ + k4 r¹⁰.
    pub cvig: [f32; 5],
    /// FixVignetteRadial's centre, which darktable does not read.
    pub centre_vig: [f32; 2],
    pub has_warp: bool,
    pub has_vignette: bool,
}

/// An Olympus or OM System raw's maker note tags 0x150a and 0x150c, of its ImageProcessing
/// directory, darktable's `olympus`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OlympusCorrection {
    /// Whether `dist` corrects anything: one of its first three values is not 0.
    pub has_dist: bool,
    /// dk2, dk4, dk6 and drs, the corner's radius.
    pub dist: [f32; 4],
    /// Whether `ca` corrects anything: one of its values is not 0.
    pub has_ca: bool,
    /// car0, car2, car4, cab0, cab2 and cab4.
    pub ca: [f32; 6],
}

/// A Panasonic raw's DistortionInfo, tag 0x0119 of an RW2's IFD0, darktable's `panasonic`
/// (new in 5.8.0): the output radius is `Ru = Rd + scale · (a Rd³ + b Rd⁵ + c Rd⁷)` for the
/// input radius `Rd`, both normalised to the half-diagonal.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PanasonicCorrection {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub scale: f32,
}

/// Values repeating from the top-left of the mosaic, row by row: a CFA's colours (0
/// red, 1 green, 2 blue) or black levels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pattern<T> {
    pub width: u32,
    pub height: u32,
    pub values: Vec<T>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An area's input: grown by its reach on every side and its overlap to the right and
    /// below, as large for a small area at the far edge as for a whole one, and moved, not
    /// shrunk, at the edges of what it lies within, a window here; a stage no larger than
    /// that is the input whole.
    #[test]
    fn an_areas_input_is_grown_by_its_reach_and_moved_at_the_edges() {
        let within = [10, 20, 300, 200];
        // In the middle: grown by 5 on every side and by 1 more to the right and below.
        assert_eq!(
            round_window([110, 84, 64, 64], 64, 5, 1, within),
            [105, 79, 75, 75]
        );
        // At the window's corner: moved inside it, as large.
        assert_eq!(
            round_window([10, 20, 64, 64], 64, 5, 1, within),
            [10, 20, 75, 75]
        );
        // A narrower last area at the far edges: as large again, ending at the edges.
        assert_eq!(
            round_window([266, 212, 44, 8], 64, 5, 1, within),
            [235, 145, 75, 75]
        );
        // A reach past the window: the window whole.
        assert_eq!(round_window([10, 20, 64, 64], 64, 200, 1, within), within);
    }

    /// A camera's data read without `user_crop`, as written before it was added, has none.
    #[test]
    fn a_camera_without_a_user_crop_has_none() {
        let camera = Camera {
            make: "Leica".to_owned(),
            model: "Q2".to_owned(),
            alias: "Q2".to_owned(),
            width: 8,
            height: 6,
            cfa: None,
            black: Pattern {
                width: 1,
                height: 1,
                values: vec![0.0],
            },
            white: 4000.0,
            white_balance: None,
            xyz_to_camera: None,
            embedded_matrix: false,
            crop: [0, 0, 8, 6],
            declared: [0, 0, 8, 6],
            exposure_bias: 0.0,
            iso: 0.0,
            linear_response_limit: 1.0,
            user_crop: Some([0.1, 0.05, 0.9, 0.95]),
            lens_correction: None,
            highlight_preservation: 0.0,
            baseline_exposure: 0.0,
            orientation: 0,
            focal_length: 0.0,
            crop_factor: 0.0,
            exif_lens: Default::default(),
            shading_compensation: false,
            white_balance_presets: Arc::default(),
        };
        let mut json = serde_json::to_value(&camera).unwrap();
        let read: Camera = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(read, camera);
        json.as_object_mut().unwrap().remove("user_crop");
        let read: Camera = serde_json::from_value(json).unwrap();
        assert_eq!(read.user_crop, None);
    }

    #[test]
    fn a_whole_image_pass_covers_its_inputs_stage_at_the_pipes_scale() {
        // An image made outside a plan is its stage's whole image at full resolution.
        assert_eq!(ImageDesc::rgba(3908, 2602).scaled_extent, [3908, 2602]);
        assert_eq!(ImageDesc::new(8, 6, Format::Mosaic).scaled_extent, [0, 0]);
        let export = ImageContext::full(3908, 2602);
        assert_eq!(
            export.whole_image(&ImageDesc::rgba(3908, 2602)),
            [3908, 2602]
        );
        // A tile at (200, 160) of its stage, and one of a quarter turn's stage.
        let tile = ImageDesc {
            origin: [200, 160],
            extent: [3908, 2602],
            scaled_extent: [3908, 2602],
            ..ImageDesc::rgba(100, 80)
        };
        assert_eq!(export.whole_image(&tile), [3908, 2602]);
        let turned = ImageDesc {
            extent: [2602, 3908],
            scaled_extent: [2602, 3908],
            ..tile
        };
        assert_eq!(export.whole_image(&turned), [2602, 3908]);
        // After an export's resample, the output: the D5100 at 640, 639 × 423 by
        // darktable's double floor, of which a tile holds a part (decision 15).
        let at_size = ImageContext {
            scale: (640.0f64 / 4928.0) as f32,
            ..ImageContext::full(4928, 3264)
        };
        let resampled = ImageDesc {
            origin: [320, 200],
            extent: [4928, 3264],
            scaled_extent: [639, 423],
            ..ImageDesc::rgba(64, 48)
        };
        assert_eq!(at_size.whole_image(&resampled), [639, 423]);
        // In the viewport the input is all of its stage at the pipe's scale, even where
        // the scale, taken from the width, rounds back to 1 while the height is smaller.
        let viewport = ImageContext {
            pipe: PipeKind::Viewport,
            ..ImageContext::full(100, 200)
        };
        let input = ImageDesc {
            extent: [100, 200],
            scaled_extent: [100, 199],
            ..ImageDesc::rgba(100, 199)
        };
        assert_eq!(viewport.whole_image(&input), [100, 199]);
    }
}
