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

//! The operation trait, and what `prepare` gives the engine.

use apertrust_base::wire::Id;
use serde::{Deserialize, Serialize};

use crate::darktable::{DarktableParams, DarktableParamsError};
use crate::{
    AppliedWhiteBalance, CatSource, Extent, ImageContext, ImageDesc, Kernel, Manifest, Note,
    OutputProfile, ParamValues, ReadoutPass, ReadoutValue, Schema, TextChoices, Value,
};

/// The contract between the engine and an operation (architecture decisions 20 and 21). The engine plans and runs the pipeline through it alone.
pub trait Operation: Send + Sync {
    fn manifest(&self) -> &'static Manifest;

    fn schema(&self) -> &'static Schema;

    /// The WGSL whose entry points the operation's passes run.
    fn kernel(&self) -> &'static Kernel;

    /// The parameter values an unedited image starts from: the schema's defaults,
    /// unless they depend on the image, as a raw's crop and levels, its as-shot white
    /// balance or its CFA do.
    fn defaults(&self, _image: &ImageContext) -> ParamValues {
        self.schema().defaults()
    }

    /// The schema's values of darktable's parameters for the module the operation ports,
    /// at any version darktable can store, migrated through darktable's `legacy_params`
    /// chain as darktable would (decision 51). Each operation decodes them in its crate's
    /// `src/darktable.rs`; the default, for an operation without a decoder, refuses with
    /// [`DarktableParamsError::NoDecoder`].
    fn darktable_params(
        &self,
        _params: &DarktableParams,
    ) -> Result<ParamValues, DarktableParamsError> {
        Err(DarktableParamsError::NoDecoder {
            operation: self.manifest().id,
        })
    }

    /// Turns parameter values into the passes to dispatch on `input`, with their
    /// uniforms, tables and scratch buffers, and the image they produce, as darktable's
    /// `commit_params` does. `params` hold a value for every parameter in the schema,
    /// checked against it ([`Schema::resolve`]). It refuses with [`PrepareError`], for
    /// what the port does not cover or what this install lacks.
    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError>;

    /// Runs setup work a `prepare` left out where [`ImageContext::defer_setup`] was set,
    /// one of [`Prepared::deferred`] (decision 179), on a job's worker, and keeps the result
    /// where this operation's next `prepare` finds it: no GPU and nothing returned, the
    /// session planning the live frame again once it has run. The default does nothing, for
    /// an operation that never defers.
    fn run_setup(&self, _work: &SetupWork) {}

    /// The profile `params` write the pipe's output in, as colorout reports its `type`'s
    /// (decision 26): the planner asks every instance before any `prepare` and hands the
    /// last answer to every `prepare` as [`ImageContext::output_profile`]. `None`, the
    /// default, for an operation that does not write the output. One that does answers
    /// for a profile without a matrix too, with sRGB's, as darktable does.
    fn output_profile(&self, _params: &ParamValues) -> Option<OutputProfile> {
        None
    }

    /// The profile `params` read the camera's RGB in on `image`, as its RGB to XYZ D50,
    /// f32 by rows: darktable's `matrix_in` of the pipe's input profile, which colorin
    /// sets from its `type` (`dt_ioppr_set_pipe_input_profile_info`, decision 26). The
    /// session hands it to a tool's pick with its reading, as Exposure's picker reads its
    /// area through it. `None`, the default, for an operation that does not read the
    /// input, and where `params` give no profile the operation renders.
    fn input_profile(&self, _params: &ParamValues, _image: &ImageContext) -> Option<[[f32; 3]; 3]> {
        None
    }

    /// What `params` have temperature apply to `image`, darktable's `pipe->wb`, which
    /// its `commit_params` sets (`_wb_from_params`, decision 27): the planner asks every
    /// instance before any `prepare`, whether it runs a pass or not, and hands the last
    /// answer to every `prepare` as [`ImageContext::applied_white_balance`]. `None`, the
    /// default, for an operation that does not white balance.
    fn applied_white_balance(
        &self,
        _params: &ParamValues,
        _image: &ImageContext,
    ) -> Option<AppliedWhiteBalance> {
        None
    }

    /// Where `params` have colour calibration take the light it adapts from on `image`,
    /// darktable's `_cat_proxy_source` (decision 27): the session asks every instance of
    /// the edit and hands the most of their answers to the tools as
    /// [`ImageContext::cat_source`]. `None`, the default, for an operation that does not
    /// adapt.
    fn cat_source(&self, _params: &ParamValues, _image: &ImageContext) -> Option<CatSource> {
        None
    }

    /// Whether an export may run the whole-image passes `params` prepare after demosaic
    /// in a first round of tiles (decision 15): every one of them that reads the input
    /// writes only the part of its scratch that the tile it runs in owns, so the tiles
    /// together build what one run over the whole image would. `false`, the default,
    /// runs the operations up to it over the whole image instead.
    fn tiles_whole_image_passes(&self, _params: &ParamValues) -> bool {
        false
    }

    /// How many pixels past its right and bottom edges each tile of such a first round
    /// reads, at the pipe's scale, so that each result its whole-image passes place at a
    /// tile's pixel is computed in that tile from pixels it holds (decision 15): 1, the
    /// default, a grid sample's next node, as the tone equalizer's; for Tones its widest
    /// cell. Asked with what `prepare` is given in the untiled plan, whose
    /// [`ImageContext::whole_image`] of `input` the round's tiles cut.
    fn first_round_overlap(
        &self,
        _params: &ParamValues,
        _image: &ImageContext,
        _input: &ImageDesc,
    ) -> u32 {
        1
    }

    /// How far beyond a place, in pixels at the pipe's scale, the results the whole-image
    /// passes `params` prepare give their later passes there reach into the input, all
    /// those passes together, on `image` (decision 99): with one, a zoomed detail's round
    /// runs area by area, the part the detail reads first and the rest in the background.
    /// `None`, the default, says they depend on the whole stage, and its round covers it at
    /// once. Asked only of an operation that tiles its whole-image passes
    /// ([`Self::tiles_whole_image_passes`]), since each area is a first round's tile, which
    /// still reads past its right and bottom edges by [`Self::first_round_overlap`]. Apart
    /// from the reach of its other passes, which decides every pipe's tiles.
    ///
    /// An operation answers only for the parameters and scales at which its kernels hold
    /// three things: each value reads only input within the reach; grids, lengths and
    /// branches come from the whole stage or the window ([`ImageContext::whole_image`],
    /// [`ImageContext::window`]), never from the area; and each value is computed in an
    /// order fixed relative to its own place, never by a running sum or a recursion along
    /// a line, whose rounding depends on where the line starts. Told an area
    /// ([`ImageContext::round_area`]), its whole-image passes then write every value of the
    /// area bit for bit as over the whole stage. A statistic of the whole image rules it
    /// out: such an operation answers `None`.
    fn whole_image_reach(&self, _params: &ParamValues, _image: &ImageContext) -> Option<u32> {
        None
    }

    /// Whether the viewport computes the whole-image results `params` prepare at full
    /// resolution (decision 15), for an operation whose estimate is not scale-invariant,
    /// as haze removal's is: where it can, the planner then gives `prepare` the
    /// full-resolution image as [`ImageContext::full_resolution`], which its whole-image
    /// passes bind as [`Resource::FullResolution`], and the operation downscales what its
    /// later passes read per pixel by the viewport's own box filter. An export at a size
    /// without high quality resampling resamples after the last such operation, which
    /// so runs at full resolution there (decision 15). `false`, the default, computes
    /// them at the pipe's scale, as every pipe does.
    fn whole_image_at_full_resolution(&self, _params: &ParamValues) -> bool {
        false
    }

    /// Whether the whole-image passes `params` prepare cover [`ImageContext::window`]
    /// where the planner gives one, laying their scratch out as the window and placing
    /// each pixel at its corner, as darktable's export computes them on the region a
    /// geometry after them asks for (decision 16). The planner refuses whole-image passes
    /// before a geometry that keeps part of their stage from an operation that answers
    /// `false`, the default, as they would cover the stage.
    fn whole_image_covers_window(&self, _params: &ParamValues) -> bool {
        false
    }

    /// Whether `prepare` with `params` reads the raw's histogram,
    /// [`ImageContext::raw_histogram`] (decision 87): the engine counts it on the GPU,
    /// once per photo, only while an operation answers true, so an operation that does
    /// not read it costs nothing. `false`, the default.
    fn reads_raw_histogram(&self, _params: &ParamValues) -> bool {
        false
    }

    /// Whether `prepare` with `params` can give a note (decision 171), so that a values
    /// report plans the edit for its notes only where one can come. The default answers
    /// whether the manifest lists any ([`Manifest::notes`]); an operation whose notes come
    /// with some of its parameters' values alone says so from them, as lens correction
    /// does for its Lensfun method. One whose manifest lists none gives none.
    fn can_note(&self, _params: &ParamValues) -> bool {
        !self.manifest().notes.is_empty()
    }

    /// A number its setup computes from `params` on `input` for its tool's panel, by id,
    /// as `prepare` would compute it: exposure's `computed_exposure`, the exposure its
    /// automatic mode applies, darktable's "computed EC" (decision 87). `None`, the
    /// default, where it computes none, as for an id it does not know.
    fn computed(
        &self,
        _id: &str,
        _params: &ParamValues,
        _image: &ImageContext,
        _input: &ImageDesc,
    ) -> Option<f32> {
        None
    }

    /// The readout `id`'s counts, `words` as its [`ReadoutPass`] left them, decoded into
    /// plain data for its tool's panel (decision 19): it adds up counts and never touches a
    /// pixel. `None`, the default, for an id it does not measure.
    fn readout(&self, _id: &str, _words: &[u32]) -> Option<ReadoutValue> {
        None
    }

    /// The choices of the text parameter `param` for its tool on `image` while the
    /// parameters hold `params`, resolved over the photo's defaults (decision 171): those
    /// that match the photo, then every one, or with `typed` those a typed name finds.
    /// Asked only when a client shows the list, never with the tool's state. `Ok(None)`,
    /// the default, for a parameter with no choices; `Err` where this install lacks what
    /// the list comes from, as lensfun's database for lens correction's cameras and lenses.
    fn text_choices(
        &self,
        _param: &str,
        _params: &ParamValues,
        _image: &ImageContext,
        _typed: Option<&str>,
    ) -> Result<Option<TextChoices>, Unavailable> {
        Ok(None)
    }

    /// The other parameters a choice of the text parameter `param` writes, for the value
    /// `params` now hold, resolved over the photo's defaults (decision 171): lens
    /// correction's camera writes its crop factor, and its lens the automatic scale and,
    /// for a prime, its focal length, as darktable's GUI writes them. The session writes
    /// them through the tool's binding in the change that sets the choice. None, the
    /// default.
    fn text_chosen(
        &self,
        _param: &str,
        _params: &ParamValues,
        _image: &ImageContext,
    ) -> Vec<(Id, Value)> {
        Vec::new()
    }

    /// How the operation moves pixels with `params` (decision 16); `None`, the default,
    /// for one that leaves every pixel where it is. An operation that returns one runs
    /// after the raw stage, and its `prepare` gets the input region its
    /// [`Geometry::input_region`] asked for, or in a tile its [`Geometry::tile_region`],
    /// with the bounds in [`ImageDesc::bounds`] and its output region in
    /// [`ImageContext::output_region`] (decision 25), and returns an image of the output
    /// region's size, or no passes at all when its map is a translation of that region,
    /// which then is its output, its origin moved. The planner places either in its stage.
    fn geometry(&self, _params: &ParamValues, _image: &ImageContext) -> Option<Box<dyn Geometry>> {
        None
    }
}

/// How an operation that moves pixels maps its image (decision 16): darktable's four
/// hooks (`src/develop/imageop.h`) as pure CPU functions, in f32 where they compute, so
/// that sizes match darktable's. The planner sizes the stages and works regions backward
/// through them; the operation's kernel evaluates the same map per pixel. A region is x,
/// y, width and height; a point (x, y), pixel (i, j) covering i to i + 1 and j to j + 1.
///
/// Its operation's `prepare` is told where it runs (decision 25): its output region as
/// [`ImageContext::output_region`], and on its input's description the bounds,
/// [`ImageDesc::bounds`], `input_region` of what the untiled plan of the same pipe and
/// scale asks of its output, which a warp clamps its positions to and mirrors its taps at
/// in every tile and pipe alike. Untiled, at an export's size too, its input is the
/// bounds; in a tile it is [`Geometry::tile_region`]. No other operation's `prepare` is
/// told an output region, and every other description's bounds are its own region.
pub trait Geometry: Send + Sync {
    /// Its output's extent at full resolution, from its input's: darktable's
    /// `modify_roi_out` at scale 1.
    fn extent(&self, input: [u32; 2]) -> [u32; 2];

    /// The region of `input` at the pipe's scale that `output`, a region of its output
    /// at that scale, needs, its interpolator's margin included and clipped to `input`:
    /// darktable's `modify_roi_in`.
    fn input_region(&self, input: &Extent, output: [u32; 4]) -> [u32; 4];

    /// The region of `input` at the pipe's scale that `output`, a tile's region of its
    /// output at that scale, needs, with `bounds` in hand, the region of `input` the
    /// untiled plan reads ([`ImageDesc::bounds`], decision 25): it holds every tap of every
    /// pixel of the tile once the taps are clamped and mirrored at the bounds, and lies
    /// inside them; the planner refuses one that leaves them. darktable's `modify_roi_in`
    /// of the tile alone can stop a tap short of that. By default
    /// [`Geometry::input_region`] of the tile clipped to the bounds, right for a map
    /// without interpolation, as orientation's; an interpolating geometry overrides it, its
    /// region reaching as far past each position as its taps do: up to the interpolator's
    /// width and one more, where darktable's truncated index shifts the taps of a position
    /// in (−1, 0).
    fn tile_region(&self, input: &Extent, output: [u32; 4], bounds: [u32; 4]) -> [u32; 4] {
        clipped(self.input_region(input, output), bounds)
    }

    /// Where a point of its input, at full resolution, lies in its output, or `None`
    /// where it has no image there, as outside a crop: darktable's `distort_transform`.
    /// `input` is the input's extent.
    fn forward(&self, input: [u32; 2], point: [f32; 2]) -> Option<[f32; 2]>;

    /// Where a point of its output comes from in its input: darktable's
    /// `distort_backtransform`.
    fn backward(&self, input: [u32; 2], point: [f32; 2]) -> Option<[f32; 2]>;

    /// Whether it is a permutation of whole pixels with no interpolation, a quarter turn
    /// or a mirror, its `extent` its own inverse: an export at a size may then resample
    /// on either side of it, in the stage its place gives (decision 16). `false`, the
    /// default, for a map that interpolates or crops.
    fn whole_pixels(&self) -> bool {
        false
    }

    /// Whether it is a projective map, a homography of the plane, so that the images of
    /// four points define it: a rotation, a keystone, a turn, a mirror or a crop's
    /// translation. Then a frame's four corners, taken back through it and forward through
    /// the same geometry with other parameters, place that frame in the new output, as a
    /// geometry drag's placement does (decision 181). `false`, the default, for a map that
    /// bends lines, as a lens's distortion.
    fn projective(&self) -> bool {
        false
    }

    /// Whether it makes any region of its output, the whole output among them, from its
    /// bounds alone, for an input of `input` at full resolution: a warp that clamps its
    /// positions to its bounds and mirrors its taps at them, as rotate and perspective's,
    /// does; a map whose output is only the image of what it reads, a crop's translation
    /// or a turn, does not. An export at a size makes the whole stage before its resample
    /// where every geometry before it does or is of whole pixels, so the whole-image
    /// passes there cover the stage they are laid out as (decision 153). No default:
    /// every geometry answers.
    fn makes_any_region(&self, input: [u32; 2]) -> bool;
}

/// The part of `region` inside `bounds`, both x, y, width and height: empty, at the
/// bounds' nearer edge, where they do not meet.
fn clipped(region: [u32; 4], bounds: [u32; 4]) -> [u32; 4] {
    let [[x, width], [y, height]] = [0, 1].map(|axis| {
        let (from, to) = (region[axis], region[axis] + region[axis + 2]);
        let (low, high) = (bounds[axis], bounds[axis] + bounds[axis + 2]);
        let start = from.clamp(low, high);
        [start, to.clamp(start, high) - start]
    });
    [x, y, width, height]
}

/// What an operation runs, and what it produces.
#[derive(Debug, Clone, PartialEq)]
pub struct Prepared {
    /// The image the operation writes to its output.
    pub output: ImageDesc,
    /// The passes, in order. Each dispatches one invocation per pixel of its
    /// [`Pass::size`], the output's unless it says otherwise.
    pub passes: Vec<Pass>,
    /// Buffers the passes share, each of the size in bytes the operation chooses
    /// ([`Scratch::bytes`]).
    pub scratch: Vec<Scratch>,
    /// Its readouts' passes, one for each of [`Manifest::readouts`] it measures with these
    /// parameters (decision 19), which the engine plans in the viewport alone, after its
    /// whole-image passes; empty for most.
    pub readouts: Vec<ReadoutPass>,
    /// What it tells about this render (decision 171), each one of [`Manifest::notes`]:
    /// a correction its parameters ask that the photo or the install keeps it from
    /// applying, or a warning. They depend on the parameters and the photo alone, never
    /// on the input's description or the fields the planner sets for one plan, and change
    /// no pass. Empty for most.
    pub notes: Vec<Note>,
    /// The setup work it left out where [`ImageContext::defer_setup`] is set (decision 179),
    /// the passes rendering as they can without it, which a job runs through
    /// [`Operation::run_setup`]. Empty for most, and wherever `defer_setup` is false.
    pub deferred: Vec<SetupWork>,
}

/// Setup work that may take long, which `prepare` left out of a plan the engine thread
/// builds (decision 179): plain data, the operation's own bytes naming the work, enough for
/// its [`Operation::run_setup`] to run it, and what the session's job is deduplicated by
/// with the operation's id.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SetupWork {
    pub key: Vec<u8>,
}

impl Prepared {
    /// One per-pixel pass whose output has the input's size and format.
    pub fn per_pixel(input: &ImageDesc, params: Vec<u8>, tables: Vec<Vec<u8>>) -> Self {
        Self {
            output: *input,
            passes: vec![Pass::per_pixel(params, tables)],
            scratch: Vec::new(),
            readouts: Vec::new(),
            notes: Vec::new(),
            deferred: Vec::new(),
        }
    }
}

/// One dispatch of one entry point of the operation's kernel.
#[derive(Debug, Clone, PartialEq)]
pub struct Pass {
    pub entry_point: &'static str,
    pub kind: PassKind,
    /// The uniform block after the pass header, as little-endian bytes.
    pub params: Vec<u8>,
    /// Read-only tables, bound where `bindings` says.
    pub tables: Vec<Vec<u8>>,
    /// Exactly the resources the entry point uses: wgpu refuses a bind group with more.
    pub bindings: Vec<Binding>,
    /// The pixels the pass runs over, one invocation each, width and height: the
    /// operation's output when `None`. A demosaic's passes run over its input, larger
    /// than the declared crop it writes (decision 21).
    pub size: Option<[u32; 2]>,
    /// How the engine may run the pass in row strips, when its input or output is
    /// larger than the GPU binds at once (decision 14); `None` when it needs its images
    /// whole, which then must fit. A pass that binds neither image, only scratch, may
    /// take strips too: it runs in bands of its rows wherever its operation's output
    /// would, each as many rows as a strip binding that image's rows has.
    pub strips: Option<Strips>,
    /// Whether the kernel takes its rows of invocations from the header, its first at
    /// the origin's row and as many as its height, its images bound whole, so the engine
    /// may run it in bands of its rows: a live render's row strips of a pass longer than
    /// its bound (decision 112). A pass that takes `strips` can too, whatever this says;
    /// this is for one that needs its images whole, as demosaic's.
    pub bands: bool,
    /// Whether a slow slider drag upstream may keep the pass's result from an earlier
    /// render rather than run it again (decision 176): a pass that computes from the whole
    /// image, as a guided filter's means, covariances and coefficients and the blurs
    /// between them, never one that makes the per-pixel guide or applies the coefficients
    /// to it. Only a pass among the operation's whole-image passes may say so, and one that
    /// binds no output, which the planner holds, and only where its port measured that
    /// freezing pays; the same in both of its scratch layouts
    /// ([`ImageContext::drag_freeze`]). False by default.
    pub frozen_in_drag: bool,
}

impl Pass {
    /// A per-pixel pass of the kernel's `main` entry point, bound as every kernel's
    /// `main` is: input at 0, output at 1, uniforms at 2, tables from 3.
    pub fn per_pixel(params: Vec<u8>, tables: Vec<Vec<u8>>) -> Self {
        let mut bindings = vec![
            Binding::new(0, Resource::Input),
            Binding::new(1, Resource::Output),
            Binding::new(2, Resource::Uniforms),
        ];
        bindings.extend((0..tables.len()).map(|i| Binding::new(3 + i as u32, Resource::Table(i))));
        Self {
            entry_point: "main",
            kind: PassKind::PerPixel,
            params,
            tables,
            bindings,
            size: None,
            strips: None,
            bands: false,
            frozen_in_drag: false,
        }
    }
}

/// How a pass splits into row strips (decision 14). Each strip is one dispatch over a
/// band of the pass's rows of invocations, with a window of its input and output
/// buffers bound: the rows the strip reads and writes. The kernel adds the header's
/// origin to its invocation's row and indexes the whole image less the header's
/// `input_base` and `output_base`, so a strip computes exactly what the whole image
/// would. Scratch buffers stay whole: a pass that binds only scratch, as highlights'
/// dilation of its masks, is a band of its rows with no window, which its kernel finds
/// from the header's origin alone, and its `rows` say how many rows of its operation's
/// output a row of its invocations stands for, so its bands are as large as that
/// image's strips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strips {
    /// Rows of the operation's output image each row of invocations covers: 1 for a pass
    /// per photosite, more for a pass that adds up blocks of them. The rows of its input
    /// lie where the two images' sensor origins put them.
    pub rows: u32,
    /// A strip's rows of invocations are a multiple of this: the workgroup's 16 for a
    /// pass that writes a partial result per workgroup at its index, so each workgroup
    /// adds up what it does over the whole image.
    pub granularity: u32,
    /// Rows of its input above and below a strip's own that the pass reads.
    pub halo: u32,
}

impl Strips {
    /// A pass that reads and writes only its own photosite.
    pub const PER_PIXEL: Self = Self {
        rows: 1,
        granularity: 1,
        halo: 0,
    };
}

/// A resource at one binding of group 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Binding {
    pub binding: u32,
    pub resource: Resource,
}

impl Binding {
    pub fn new(binding: u32, resource: Resource) -> Self {
        Self { binding, resource }
    }
}

/// What a binding holds. By convention, input is binding 0, output 1, uniforms 2,
/// tables 3 to 7, derivatives 8 and 9, and scratch buffers 10 and up, then a readout's
/// counts and its places.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum Resource {
    Input,
    Output,
    Uniforms,
    /// The pass's table with this index.
    Table(usize),
    /// The operation's scratch buffer with this index.
    Scratch(usize),
    /// In the viewport, the full-resolution image its downscale read, for the
    /// whole-image passes of an operation whose estimate the viewport computes at full
    /// resolution ([`Operation::whole_image_at_full_resolution`], decision 15), which
    /// `prepare` binds only while [`ImageContext::full_resolution`](crate::ImageContext)
    /// gives it.
    FullResolution,
    /// A readout's counts buffer, which only its [`ReadoutPass`] binds (decision 19): the
    /// plan's own, never one of the operation's scratch buffers.
    Readout,
    /// The places a readout of places measures at (decision 139), a uniform block the
    /// engine writes ([`ReadoutPlace::block`](crate::ReadoutPlace::block)), which only its
    /// [`ReadoutPass`] binds, where its [`ReadoutDecl`](crate::ReadoutDecl) has places.
    ReadoutPlaces,
}

/// A buffer an operation's passes share. Its size is the operation's to choose: a
/// demosaic's planes have its input's size, while its output is the smaller declared
/// crop (decision 21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scratch {
    pub bytes: u64,
    /// What the zoomed view's interim frame takes for it while a round over the whole image
    /// runs, where the operation's passes after its whole-image ones bind it (decision 99):
    /// [`Interim::None`] unless its port opts in.
    pub interim: Interim,
}

impl Scratch {
    /// `bytes` of it, with no interim.
    pub const fn new(bytes: u64) -> Self {
        Self {
            bytes,
            interim: Interim::None,
        }
    }

    /// `bytes_per_pixel` for every pixel of `image`.
    pub fn per_pixel(image: &ImageDesc, bytes_per_pixel: u32) -> Self {
        Self::new(u64::from(image.width) * u64::from(image.height) * u64::from(bytes_per_pixel))
    }
}

/// What a scratch buffer holds for the zoomed view's interim frame (decision 99;
/// `docs/plugins.md`, The zoomed interim): while a detail's round over the whole image
/// runs, the detail is rendered first with each buffer the operation's later passes bind
/// taken from the fitted pipeline's result of the same edit. A port declares it only where
/// such a result stands for the exact one, as a guided filter's coefficients or a blurred
/// mask do, never for a pyramid.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Interim {
    /// A grid of `f32` values, `width` by `height`, its `channels` interleaved, covering
    /// the whole-image stage: the engine resamples the fitted pipeline's bilinearly to the
    /// detail's.
    Resample {
        width: u32,
        height: u32,
        channels: u32,
    },
    /// A value that does not depend on the scale, as a statistic: the engine copies it.
    Copy,
    /// No interim: the detail waits for the round.
    #[default]
    None,
}

/// What a pass reads besides the pixel it writes (`docs/engine.md`, Regions).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PassKind {
    /// Only that pixel, so the engine can fuse it with its neighbours.
    PerPixel,
    /// Pixels within this radius, at full resolution.
    Spatial { radius: u32 },
    /// Part of computing a statistic of the whole image into the operation's scratch
    /// buffers, where its later passes read it with no readback: the passes that
    /// prepare its input, those writing a partial result per workgroup, and the one
    /// combining them (WGSL has no float atomics). They cover the whole image (decision
    /// 15), in row strips when it is larger than the GPU binds at once, each workgroup
    /// writing its partial result at its index in the whole image, so the statistic is
    /// the whole image's (decision 14). The viewport keeps their result while their
    /// input and their own uniforms and tables stay the same, and runs only the passes
    /// after them (decision 15), so none of them writes the output, and a pass after
    /// them writes only scratch they do not write.
    Reduction,
}

/// A setting combination the port does not cover yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
#[error("{operation}: {what} is not ported yet")]
pub struct NotPorted {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub operation: Id,
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub what: Id,
}

/// Why [`Operation::prepare`] refuses (decision 170).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PrepareError {
    /// A setting combination the port does not cover yet.
    #[error(transparent)]
    NotPorted(#[from] NotPorted),
    /// Ported, but this install lacks what it needs to run.
    #[error(transparent)]
    Unavailable(#[from] Unavailable),
}

/// What an operation needs and this install lacks: a file it ships missing or not the
/// build's, or a platform that does not provide it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
#[error("{operation}: {what} cannot run: {why}")]
pub struct Unavailable {
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub operation: Id,
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub what: Id,
    pub why: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map that reads its output region moved by (-3, 2).
    struct Shift;

    impl Geometry for Shift {
        fn extent(&self, input: [u32; 2]) -> [u32; 2] {
            input
        }

        fn input_region(&self, _: &Extent, [x, y, width, height]: [u32; 4]) -> [u32; 4] {
            [x.saturating_sub(3), y + 2, width, height]
        }

        fn forward(&self, _: [u32; 2], point: [f32; 2]) -> Option<[f32; 2]> {
            Some(point)
        }

        fn backward(&self, _: [u32; 2], point: [f32; 2]) -> Option<[f32; 2]> {
            Some(point)
        }

        fn makes_any_region(&self, _: [u32; 2]) -> bool {
            false
        }
    }

    #[test]
    fn a_tiles_region_is_by_default_its_input_region_clipped_to_the_bounds() {
        let input = Extent {
            full: [40, 30],
            scaled: [40, 30],
            scale: 1.0,
        };
        let bounds = [2, 4, 30, 20];
        // Inside the bounds, the input region itself.
        assert_eq!(
            Shift.tile_region(&input, [10, 6, 8, 5], bounds),
            [7, 8, 8, 5]
        );
        // Past their left and bottom edges, clipped to them.
        assert_eq!(
            Shift.tile_region(&input, [3, 20, 8, 5], bounds),
            [2, 22, 6, 2]
        );
        // Wholly outside them, empty at their nearer edge.
        assert_eq!(
            Shift.tile_region(&input, [35, 26, 4, 3], bounds),
            [32, 24, 0, 0]
        );
    }

    #[test]
    fn a_refusal_says_whether_the_port_or_the_install_lacks_it() {
        let not_ported: PrepareError = NotPorted {
            operation: "lens",
            what: "warp interpolators other than bicubic",
        }
        .into();
        assert_eq!(
            not_ported.to_string(),
            "lens: warp interpolators other than bicubic is not ported yet"
        );
        let unavailable: PrepareError = Unavailable {
            operation: "lens",
            what: "the Lensfun method",
            why: "lensfun's database is unavailable".to_owned(),
        }
        .into();
        assert_eq!(
            unavailable.to_string(),
            "lens: the Lensfun method cannot run: lensfun's database is unavailable"
        );
    }
}
