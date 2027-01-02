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

//! A pipe's plan (`docs/engine.md`, Planning): its operations in order with their passes,
//! dispatches and buffers, plain data made without a GPU but for the limits it must fit
//! ([`Limits::of`]), and the entry points that make it.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use apertrust_base::wire::Id;
use apertrust_plugin::{
    AppliedWhiteBalance, CatSource, Format, ImageContext, ImageDesc, Interim, Kernel, NotPorted,
    Note, Operation, OutputProfile, ParamError, ParamValues, Pass, PipeKind, PrepareError,
    Resource, SetupWork, Slot, Stage, Unavailable,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::*;
use crate::gpu::GpuContext;

/// darktable's finalscale place, display 69.4 between vignette and colorout, where an
/// export at a size resamples with high quality resampling or above a scale of 1
/// (decision 56).
pub const FINALSCALE: Slot = Slot {
    stage: Stage::Display,
    order: 69.4,
};

/// The GPU memory a render may take before it tiles, the engine's budget by default
/// (decision 12).
pub const BUDGET: u64 = 2 << 30;

/// What a plan must fit (decision 14): the GPU's limits, which a plan never exceeds, and
/// the engine's memory budget, beyond which an export tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The most bytes of a storage buffer a kernel binds at once: wgpu's
    /// `max_storage_buffer_binding_size`. A pass whose image is larger runs in row
    /// strips, binding a window of it each, if it says how ([`Strips`]).
    ///
    /// [`Strips`]: apertrust_plugin::Strips
    pub binding: u64,
    /// The largest buffer the GPU makes: `max_buffer_size`.
    pub buffer: u64,
    /// The offset of a bound window is a multiple of this many bytes:
    /// `min_storage_buffer_offset_alignment`.
    pub offset_alignment: u32,
    /// The GPU memory a render may take before an export tiles (decision 12).
    pub budget: u64,
    /// Whether a viewport tiles whatever its plan's size (decision 14): a slow drag's
    /// lowered or frozen step where the fitted plan tiles, so the step never runs
    /// demosaic's scratch at full resolution the fitted plan gave up (decision 132), and
    /// every plan of a photo whose untiled plan found no GPU memory.
    pub tile_viewport: bool,
}

impl Limits {
    /// No limits: every pass runs whole, as a GPU that binds anything runs it.
    pub const NONE: Self = Self {
        binding: u64::MAX,
        buffer: u64::MAX,
        offset_alignment: 256,
        budget: u64::MAX,
        tile_viewport: false,
    };

    /// The device's limits, with the engine's budget.
    pub fn of(gpu: &GpuContext) -> Self {
        let limits = gpu.device.limits();
        Self {
            binding: limits.max_storage_buffer_binding_size,
            buffer: limits.max_buffer_size,
            offset_alignment: limits.min_storage_buffer_offset_alignment,
            budget: BUDGET,
            tile_viewport: false,
        }
    }
}

/// An operation to run, with the parameters an edit sets; the rest keep the
/// operation's defaults for the image.
#[derive(Clone)]
pub struct Instance<'a> {
    pub operation: &'a dyn Operation,
    pub params: ParamValues,
    /// Which of the operation's instances it is (decision 140): 0 its first, the only one
    /// but where a tool binds several, which run one after another at the operation's
    /// slot in their numbers' order.
    pub number: u32,
    /// Whether it runs at its operation's second slot, after the tone mappers, where the
    /// manifest declares one ([`Manifest::second_slot`]) and its tool chooses it, as Curves'
    /// Works on Final tones does for every instance of `rgbcurve` (decision 151); otherwise
    /// at its first.
    ///
    /// [`Manifest::second_slot`]: apertrust_plugin::Manifest::second_slot
    pub second_slot: bool,
}

impl Instance<'_> {
    /// Where it runs: its operation's second slot while it is placed there and the
    /// manifest declares one, else its first (decision 151).
    pub fn slot(&self) -> Slot {
        self.operation.manifest().slot_at(self.second_slot)
    }
}

/// An export at a size other than full resolution (decision 56;
/// `docs/ports/finalscale.md`): the size `apertrust-export`'s `size` computes, and where
/// darktable resamples it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Resample {
    /// The output image: `floor(scale × W)` by `floor(scale × H)` of the image W × H at
    /// full resolution, as darktable rounds it in double.
    pub output: [u32; 2],
    /// darktable's export scale in f32, as its pipe's region of interest holds it: the
    /// scale the resample's plans take, and every operation after it sees. At 1, where a
    /// double scale such as 0.99999999 rounds to 1 in f32 but its output is a pixel short
    /// of the image, darktable's resample copies (`copymode`): the planner cuts the
    /// output's part of the image out instead of resampling it.
    pub scale: f32,
    /// Whether it resamples at finalscale's place ([`FINALSCALE`]), every operation
    /// before it at full resolution, rather than where the raw stage ends, or after haze
    /// removal while it is planned (decision 15), every later operation at the export's
    /// scale: darktable's `hq_process`, high quality resampling or a scale above 1.
    pub finalscale: bool,
}

/// Which render a plan is for (`docs/engine.md`, Pipes).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pipe {
    /// The whole image at full resolution: export and the CLI.
    Export,
    /// The whole image at an export's size (decision 56): resampled where the raw stage
    /// ends, or after haze removal while it is planned (decision 15), every later
    /// operation at the export's scale, or at finalscale's place, every operation before
    /// it at full resolution. The input is the export's at full resolution.
    Resampled(Resample),
    /// The image fitted into `width` × `height` physical pixels. The raw stage and
    /// demosaic run at full resolution and their result is downscaled once; every later
    /// operation runs at the viewport's size (decision 12).
    Viewport { width: u32, height: u32 },
    /// One tile of an export: `region`, x, y, width and height of the output image at
    /// full resolution, the developed image's or, after an operation that moves pixels,
    /// the last one's output (decision 16), from an input that holds the whole image as
    /// far as the operations before the tiles took it. The plan first copies the part of
    /// the input the tile's operations need, the region they read grown by their radii
    /// (decision 13). In an export at a size, `region` is the output image's at its
    /// scale, and `resample` the export's: the tile resamples at its place, walked back
    /// through the resample's plans to the part of the image at full resolution the
    /// operations before it make, unless its input is past that place already, an RGBA
    /// image of the export's scale (decision 56).
    Tile {
        region: [u32; 4],
        resample: Option<Resample>,
    },
    /// The zoomed view's detail (decision 99; `docs/engine.md`, The zoomed view): `region`,
    /// x, y, width and height of the output image at `scale`, after every geometry, from
    /// an input another pipeline holds and the plan reads in place ([`Plan::keyed_on`]):
    /// demosaic's image at full resolution, or in a tiled viewport the raw stage's output,
    /// the mosaic its tiles copy from ([`Pipeline::detail_source`]). Up to its start it is
    /// planned as a tile of an export, its region walked back through every geometry and
    /// cut out by the engine's `region` copy, a cache point; from a mosaic the copy grown
    /// by demosaic's reach and aligned to the colour pattern, then demosaiced, its image a
    /// cache point too. Below 1 its start is instead the viewport's box downscale of the
    /// region, with the footprints of the whole output at `scale`, `at_scale(extent,
    /// scale)`, so its pixels are the fitted viewport's at that scale: from demosaic's
    /// image read in place, or from a mosaic after demosaicing the photosites its
    /// footprints cover, grown by demosaic's reach. After its start, as the viewport, at
    /// `scale`, with an edit cache and whole-image keys. Its operations see
    /// [`PipeKind::Viewport`]. From demosaic's image the raw stage's instances are left
    /// out, as its input is past them; from a mosaic the instances are taken as given,
    /// those after it ([`detail_instances`]), as an export's tiles take theirs. Refused
    /// ([`PlanError::Detail`]) at a scale above 1 or not above 0, and with an operation
    /// after demosaic that reaches past its pixel. An operation with whole-image passes
    /// keeps them all in the plan, which renders the region alone:
    /// [`crate::detail::Results`] leaves them out and binds their result, computed over
    /// the whole image at `scale` in a round of its own. `scale` is an `f64`, as
    /// [`crate::view::Placement::render`] is, so the output at it is the one the view
    /// places.
    Detail { region: [u32; 4], scale: f64 },
}

/// Which image buffer an operation reads or writes: the pipe's input, or a working
/// buffer of the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Buffer {
    Input,
    Work(usize),
}

/// One dispatch of a pass: the whole of it, or a strip of its rows with a window of each
/// image it binds (decision 14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dispatch {
    /// The first row of the pass's invocations it runs, and how many rows: the pass
    /// header's origin and height.
    pub rows: [u32; 2],
    /// The part of the input's and the output's buffers it binds; `None` binds all of
    /// it.
    pub input: Option<Window>,
    pub output: Option<Window>,
}

/// A range of a buffer bound to a kernel, in bytes: its offset is a multiple of the
/// GPU's offset alignment, its size of 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub offset: u64,
    pub size: u64,
}

impl Window {
    /// The 32-bit word it starts at, for the pass header.
    pub(super) fn base(window: Option<Self>) -> u32 {
        window.map_or(0, |w| (w.offset / 4) as u32)
    }
}

/// One operation of the plan, prepared.
#[derive(Debug, Clone)]
pub struct PlannedOperation {
    pub id: &'static str,
    /// Its instance's number (decision 140): 0 for an operation's first instance and the
    /// engine's own passes, more for a later instance of one a tool binds several of.
    pub instance: u32,
    pub kernel: &'static Kernel,
    pub input: Buffer,
    pub output: Buffer,
    /// The image the operation writes; every pass dispatches one invocation per pixel
    /// of it.
    pub output_desc: ImageDesc,
    pub passes: Vec<Pass>,
    /// How each pass dispatches: once over all of it, or once per row strip.
    pub dispatches: Vec<Vec<Dispatch>>,
    /// The operation's scratch buffers, as indices into [`Plan::scratch`].
    pub scratch: Vec<usize>,
    /// Per scratch buffer of the operation, in its own order, what the zoomed view's
    /// interim frame takes for it (`Scratch::interim`; decision 99).
    pub interim: Vec<Interim>,
    /// Pixels at the operation's scale per pixel at full resolution: 1 up to the
    /// viewport's downscale, the viewport's scale after it.
    pub scale: f32,
    /// Where its output starts in its stage's image at its scale, for the pass header: a
    /// tile's corner after the raw stage, which places its images on the sensor itself,
    /// or with geometry its output region's (decision 16).
    pub origin: [u32; 2],
    /// Its stage's image at full resolution, for the pass header's full size: the
    /// developed image, or after an operation that moves pixels, that operation's output,
    /// its own included (decision 16).
    pub extent: [u32; 2],
    /// What its output depends on: its own prepared bytes, its instance's number and
    /// every earlier operation's. A cache point holds valid data while its key matches
    /// (decision 12).
    pub key: u64,
    /// Whether the operation said an export may run its whole-image passes in a first
    /// round of tiles ([`Operation::tiles_whole_image_passes`]; decision 15).
    pub tiles_whole_image_passes: bool,
    /// How far past its right and bottom edges each tile of that first round reads
    /// ([`Operation::first_round_overlap`]; decision 15): 1 for every operation but Tones.
    pub first_round_overlap: u32,
    /// How far the whole-image results its later passes read at a place reach into its
    /// input, where it tiles its whole-image passes ([`Operation::whole_image_reach`];
    /// decision 99): the zoomed detail then runs its round area by area. `None` where they
    /// depend on the whole stage.
    pub whole_image_reach: Option<u32>,
    /// In the viewport pipe, its whole-image passes and their key, which a render skips
    /// while the operation's scratch holds their result (decision 15); `None` without
    /// them, and in an export, whose rounds of tiles hold the result by construction.
    pub whole_image: Option<WholeImage>,
    /// In a plan of the frozen layout (`ImageContext::drag_freeze`; decision 176), outside
    /// a tiled viewport's tiles, the key of the results of its passes marked
    /// [`Pass::frozen_in_drag`], which a drag's step keeps while its scratch holds it;
    /// `None` without such a pass, and in every other plan.
    pub frozen: Option<Frozen>,
    /// In the viewport, the buffer its passes bind as [`Resource::FullResolution`], the
    /// full-resolution image the downscale read, for an operation whose whole-image
    /// results the viewport computes at full resolution (decision 15); `None` for every
    /// other operation.
    pub full_resolution: Option<Buffer>,
    /// The window of its stage it was told, `ImageContext::window`: the part the whole
    /// output needs, where a geometry after it keeps part of its stage (decision 16),
    /// which an export's first round of its whole-image passes covers; `None` otherwise.
    pub window: Option<[u32; 4]>,
    /// In the fitted viewport pipe, outside its tiles, its readouts' passes (decision 19),
    /// which a render dispatches after its last pass while a client asks for them and their
    /// key has changed, and after them those of an instance the plan does not run whose
    /// input is this one's (`Plan::host_readouts`, decision 150); none in every other
    /// pipe.
    pub readouts: Vec<PlannedReadout>,
    /// Whether its own readouts were left out of [`Self::readouts`] as its input is larger
    /// than one binding, which a readout's pass binds whole (decision 14), so none of their
    /// readings can come.
    pub readouts_too_large: bool,
    /// What its `prepare` told about this render (decision 171), the same in each tile of
    /// a tiled plan; [`Plan::notes`] gives each instance's once.
    pub notes: Vec<Note>,
}

/// A readout's pass in the fitted viewport (decision 19; `docs/engine.md`, Readouts), with
/// its counts buffer's size and its key.
#[derive(Debug, Clone)]
pub struct PlannedReadout {
    /// One of its operation's `Manifest::readouts`.
    pub id: &'static str,
    /// Its operation and its instance's number: the planned operation's own, or for one
    /// counted where its operation does not run, that operation's and instance's
    /// (`Plan::host_readouts`, decision 150).
    pub operation: &'static str,
    pub instance: u32,
    /// The kernel its pass is an entry point of: its operation's.
    pub kernel: &'static Kernel,
    pub pass: Pass,
    /// Its counts buffer's size, in 32-bit words.
    pub words: u32,
    /// How many places its pass reads, as its manifest declares it (decision 139); 0 for a
    /// whole-image readout.
    pub places: u32,
    /// What its counts depend on, a whole-image result's (decision 15): its operation's
    /// input's key, the operation's ID, version, scale and origin, its whole-image result's
    /// key, and the pass's own bytes. A band of the tone equalizer leaves it, a mask setting
    /// or a change upstream moves it. The places a readout of places is asked at join it
    /// in the pipeline (decision 139).
    pub key: u64,
}

impl PlannedOperation {
    /// The rows of invocations its pass `index` runs and the multiple of rows a strip of it
    /// keeps, where a live render can cut that pass into row strips (decision 112): it takes
    /// strips or bands (`Pass::strips`, `Pass::bands`, a pass in bands keeping no multiple)
    /// and is dispatched once, binding its images whole, as each strip binds them.
    pub fn cuttable_rows(&self, index: usize) -> Option<[u32; 2]> {
        let pass = &self.passes[index];
        let granularity =
            (pass.strips.map(|strips| strips.granularity)).or(pass.bands.then_some(1))?;
        match self.dispatches[index].as_slice() {
            [whole] if whole.input.is_none() && whole.output.is_none() => {
                Some([whole.rows[1], granularity])
            }
            _ => None,
        }
    }

    /// Whether its pass `index` is of its full-resolution part, run over the whole image at
    /// scale 1 (decision 15).
    pub(crate) fn at_full_resolution(&self, index: usize) -> bool {
        (self.whole_image)
            .and_then(|whole| whole.full_resolution)
            .is_some_and(|part| index < part.passes)
    }
}

/// An operation's whole-image passes in the viewport, and the key of their result
/// (decision 15): its passes up to its last whole-image one, keyed on their input's key
/// and their own prepared bytes, never on its later passes', so a change to those alone
/// leaves the result in its scratch, and a render runs only the passes after them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WholeImage {
    /// How many of the operation's passes, from its first, make the result.
    pub passes: usize,
    /// What the result depends on: the input's key, the operation's ID, version and
    /// scale, its output image, those passes' entry points, kinds, sizes, bindings,
    /// uniforms and tables, and its scratch buffers' sizes; no origin, since they cover
    /// the whole image, and no row strips, which change only how they dispatch.
    pub key: u64,
    /// For an operation prepared with the full-resolution image the viewport's downscale
    /// read, the part of those passes that runs over it, kept on its own key, so a new
    /// viewport size runs only the passes after it (decision 15); `None` for every
    /// other operation, and for one whose part depends on the viewport's size.
    pub full_resolution: Option<FullResolutionPart>,
}

/// An operation's whole-image passes up to the last that binds
/// [`Resource::FullResolution`], and the key of their result (decision 15): nothing in
/// it holds the viewport's size, so their result outlives a resize, while the rest of
/// the whole-image passes, which bring it to the viewport's size, run again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FullResolutionPart {
    /// How many of the operation's passes, from its first, make the part's result.
    pub passes: usize,
    /// What it depends on: the full-resolution image's key, the operation's ID and
    /// version, scale 1, those passes' entry points, kinds, sizes, bindings, uniforms and
    /// tables, and the sizes of the scratch buffers they bind.
    pub key: u64,
}

/// The operations of a pipe in order, with their buffers: plain data, built without a
/// GPU.
#[derive(Debug, Clone)]
pub struct Plan {
    pub pipe: Pipe,
    pub image: ImageContext,
    pub input: ImageDesc,
    pub operations: Vec<PlannedOperation>,
    /// The working buffers' images: operations alternate between them, and one is
    /// reused whenever its size and format fit, it is not the operation's input and no
    /// cache point owns it.
    pub work: Vec<ImageDesc>,
    /// The largest image the plan's operations write in each working buffer: the
    /// buffer's own, but for a viewport's tiles, whose buffers have room for a tile a
    /// footprint and a colour pattern larger (decision 14). A pipeline takes a plan whose images its buffers
    /// hold.
    pub work_used: Vec<ImageDesc>,
    /// The scratch buffers' sizes in bytes.
    pub scratch: Vec<u64>,
    /// The bytes the plan's operations use of each scratch buffer, as `work_used`.
    pub scratch_used: Vec<u64>,
    /// The operations whose outputs are cache points, kept between renders in buffers
    /// of their own: in the viewport pipe, the full-resolution image the raw stage ends
    /// with and its downscale (`docs/engine.md`, Caching).
    pub cached: Vec<usize>,
    /// The image of the cache point at the edited operation's input, the viewport's;
    /// `None` for the export pipe. It is the largest image after its start, and holds any
    /// of them by bytes, since after a geometry they need not all be its size: a quarter
    /// turn swaps the sides (decision 16).
    pub edit_cache: Option<ImageDesc>,
    /// The largest image the plan keeps in the edit cache, where its buffer is larger: a
    /// held plan's, made with headroom (decision 16). `None` where it is `edit_cache`. A
    /// pipeline takes a plan whose largest image its edit cache holds.
    pub edit_used: Option<ImageDesc>,
    /// The operations of the viewport's tiles, when it has them (decision 14): per tile,
    /// its copy, the raw stage's operations after the last reduction, and its downscale.
    /// No render restarts inside them, and none keeps an input of theirs.
    pub tiled: Option<Range<usize>>,
    /// In an export at a size, the operations its resample adds (decision 56): its own,
    /// its copy of the output's part of the image at a scale of 1, or none where that is
    /// the whole image; every later operation runs at the export's scale, and every
    /// earlier one at full resolution (decision 15). Empty at the start in a tile whose
    /// input is past it; `None` in every other plan.
    pub resample: Option<Range<usize>>,
    /// In the fitted viewport or the detail with geometry, its scale and the region its
    /// start writes, held or not (decision 16); `None` in every other plan.
    pub fitting: Option<Fitting>,
    /// The notes of each instance left out of the plan as it has nothing to do (decision
    /// 171): its operation, its instance's number and its notes, after how many of
    /// [`Self::operations`] it comes, so [`Plan::notes`] keeps pipeline order.
    pub left_out_notes: Vec<(usize, &'static str, u32, Vec<Note>)>,
    /// The setup work its operations' `prepare` left out (decision 179), each with its
    /// operation, once however many tiles prepare it, those of an instance left out of the
    /// plan among them; empty where [`ImageContext::defer_setup`] is false.
    pub deferred: Vec<Deferred>,
}

/// Setup work an operation's `prepare` left out of a plan the engine thread builds
/// (decision 179): the operation's id and the work, which the session runs as a job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deferred {
    pub operation: &'static str,
    pub work: SetupWork,
}

impl Plan {
    /// Where the result is, and what it is: the last operation's output, or the input
    /// if nothing runs.
    pub fn output(&self) -> (Buffer, ImageDesc) {
        self.operations
            .last()
            .map_or((Buffer::Input, self.input), |op| {
                (op.output, op.output_desc)
            })
    }

    /// Each instance's notes (decision 171), with its operation and its instance's number,
    /// in pipeline order: once, however many tiles of the plan prepare it, and those of an
    /// instance left out of the plan as it has nothing to do among them.
    pub fn notes(&self) -> Vec<(&'static str, u32, &Note)> {
        let planned = self.operations.iter().enumerate();
        let mut left_out = self.left_out_notes.iter().peekable();
        let mut given: Vec<(&'static str, u32, &[Note])> = Vec::new();
        for (index, op) in planned {
            while let Some((_, id, instance, notes)) =
                left_out.next_if(|(after, ..)| *after <= index)
            {
                given.push((id, *instance, notes));
            }
            given.push((op.id, op.instance, &op.notes));
        }
        given.extend(left_out.map(|(_, id, instance, notes)| (*id, *instance, &notes[..])));
        let mut noted: Vec<(&'static str, u32)> = Vec::new();
        let mut notes = Vec::new();
        for (id, instance, these) in given {
            if these.is_empty() || noted.contains(&(id, instance)) {
                continue;
            }
            noted.push((id, instance));
            notes.extend(these.iter().map(|note| (id, instance, note)));
        }
        notes
    }

    /// The output's stage at full resolution: the developed image, or the last geometry's
    /// output (decision 16).
    pub fn extent(&self) -> [u32; 2] {
        self.operations
            .last()
            .map_or([self.image.width, self.image.height], |op| op.extent)
    }

    /// The plan of a pipe whose input another pipeline holds, a detail's demosaic image
    /// (decision 99), its keys chained from `source`, the key of what that input holds:
    /// every operation's, and every whole-image result's. A plan is made from
    /// descriptions alone, which say nothing of what an image holds, so without it a
    /// change of the raw stage would leave the detail's cache points looking valid.
    pub fn keyed_on(mut self, source: u64) -> Self {
        let chained = |key: u64| {
            let mut hasher = DefaultHasher::new();
            (source, key).hash(&mut hasher);
            hasher.finish()
        };
        for op in &mut self.operations {
            op.key = chained(op.key);
            if let Some(whole) = &mut op.whole_image {
                whole.key = chained(whole.key);
                if let Some(part) = &mut whole.full_resolution {
                    part.key = chained(part.key);
                }
            }
        }
        self
    }

    /// Every pass of every operation, in dispatch order.
    pub fn passes(&self) -> impl Iterator<Item = (&PlannedOperation, &Pass)> {
        self.operations
            .iter()
            .flat_map(|op| op.passes.iter().map(move |pass| (op, pass)))
    }

    /// The key of `op`'s whole-image result at full resolution, where this plan is an
    /// untiled viewport's and the zoomed view's detail borrows that result in place of a
    /// round of its own (decision 99): its full-resolution part's (decision 15), or all
    /// its whole-image passes' where the viewport runs at scale 1, a photo no larger than
    /// the bounds. `None` for every other operation and plan.
    pub(crate) fn lends(&self, op: &PlannedOperation) -> Option<u64> {
        if !matches!(self.pipe, Pipe::Viewport { .. }) || self.tiled.is_some() {
            return None;
        }
        let whole = op.whole_image?;
        match whole.full_resolution {
            Some(part) => Some(part.key),
            None if op.scale == 1.0 => Some(whole.key),
            None => None,
        }
    }

    /// The GPU memory its buffers take: the input, the working and scratch buffers and
    /// the edit cache.
    pub fn bytes(&self) -> u64 {
        self.buffers().sum()
    }

    /// The size of each buffer the plan needs, in bytes.
    fn buffers(&self) -> impl Iterator<Item = u64> + '_ {
        self.work
            .iter()
            .chain(&self.edit_cache)
            .map(ImageDesc::buffer_size)
            .chain(self.scratch.iter().copied())
            .chain([self.input.buffer_size()])
    }

    /// Whether the GPU can run the plan within `limits`: no buffer larger than it makes,
    /// none bound larger than it binds, and all of them within the budget.
    pub fn fits(&self, limits: &Limits) -> bool {
        self.bytes() <= limits.budget && self.binds_within(limits)
    }

    /// Whether the GPU can run the plan at all: no buffer larger than it makes, none
    /// bound larger than it binds.
    pub fn binds_within(&self, limits: &Limits) -> bool {
        self.buffers().all(|bytes| bytes <= limits.buffer)
            && self
                .oversized_binding(limits.binding, self.input.buffer_size())
                .is_none()
    }

    /// Where the plan binds more at once than `limits` allow, the most they allow over
    /// the first binding past it: how much smaller that binding must be, as a detail's
    /// region shrinks by (decision 99). `None` where every binding fits.
    pub(crate) fn binding_ratio(&self, limits: &Limits) -> Option<f64> {
        let limit = limits.binding.min(limits.buffer);
        let (_, _, bytes) = self.oversized_binding(limit, self.input.buffer_size())?;
        Some(limit as f64 / bytes as f64)
    }

    /// The GPU memory the viewport's tiles take of their own: the buffers every tile
    /// shares and their operations' scratch buffers, not the viewport image.
    pub(super) fn tile_bytes(&self) -> u64 {
        let Some(tiled) = &self.tiled else {
            return 0;
        };
        let operations = &self.operations[tiled.clone()];
        let viewport = operations.last().map(|op| op.output);
        let mut work: Vec<usize> = operations
            .iter()
            .filter(|op| Some(op.output) != viewport)
            .filter_map(|op| match op.output {
                Buffer::Work(index) => Some(index),
                Buffer::Input => None,
            })
            .collect();
        let mut scratch: Vec<usize> = operations
            .iter()
            .flat_map(|op| op.scratch.iter().copied())
            .collect();
        for indices in [&mut work, &mut scratch] {
            indices.sort_unstable();
            indices.dedup();
        }
        work.iter()
            .map(|&index| self.work[index].buffer_size())
            .chain(scratch.iter().map(|&index| self.scratch[index]))
            .sum()
    }

    /// The first binding of more than `limit` bytes, with its operation and entry point:
    /// a window where the pass binds one, otherwise the whole buffer, the input's being
    /// `input_bytes`.
    pub(super) fn oversized_binding(
        &self,
        limit: u64,
        input_bytes: u64,
    ) -> Option<(&'static str, &'static str, u64)> {
        self.operations
            .iter()
            .find_map(|op| self.oversized_in(op, 0, limit, input_bytes))
    }

    /// The last operation whose pass binds more of its input at once than `limit` bytes,
    /// with that pass's entry point and the bytes: in a tile, the one whose input region
    /// grew past the binding, every operation before it computing that region too, as a
    /// geometry's whose pixels sample across its input (decision 16).
    pub(crate) fn oversized_input(&self, limit: u64) -> Option<(&'static str, &'static str, u64)> {
        let input_bytes = self.input.buffer_size();
        self.operations.iter().rev().find_map(|op| {
            let whole = match op.input {
                Buffer::Input => input_bytes,
                Buffer::Work(index) => self.work[index].buffer_size(),
            };
            (op.passes.iter().zip(&op.dispatches)).find_map(|(pass, dispatches)| {
                let reads = (pass.bindings.iter())
                    .any(|binding| matches!(binding.resource, Resource::Input));
                let largest = (dispatches.iter())
                    .map(|dispatch| dispatch.input.map_or(whole, |window| window.size))
                    .max()
                    .unwrap_or(0);
                (reads && largest > limit).then_some((op.id, pass.entry_point, largest))
            })
        })
    }

    /// [`Self::oversized_binding`] among the passes a render from operation `first` runs
    /// that skips the first `skipped[op]` passes of each, as a still that reads cached
    /// results does.
    pub(super) fn oversized_binding_from(
        &self,
        first: usize,
        skipped: &[usize],
        limit: u64,
        input_bytes: u64,
    ) -> Option<(&'static str, &'static str, u64)> {
        (self.operations.iter().zip(skipped))
            .skip(first)
            .find_map(|(op, &skip)| self.oversized_in(op, skip, limit, input_bytes))
    }

    /// `op`'s first binding of more than `limit` bytes, with its entry point, past its
    /// first `skip` passes.
    fn oversized_in(
        &self,
        op: &PlannedOperation,
        skip: usize,
        limit: u64,
        input_bytes: u64,
    ) -> Option<(&'static str, &'static str, u64)> {
        let whole = |buffer: Buffer| match buffer {
            Buffer::Input => input_bytes,
            Buffer::Work(index) => self.work[index].buffer_size(),
        };
        op.passes
            .iter()
            .zip(&op.dispatches)
            .skip(skip)
            .find_map(|(pass, dispatches)| {
                let largest = dispatches
                    .iter()
                    .flat_map(|dispatch| {
                        pass.bindings.iter().map(|binding| match binding.resource {
                            Resource::Input => dispatch.input.map_or(whole(op.input), |w| w.size),
                            Resource::Output => {
                                dispatch.output.map_or(whole(op.output), |w| w.size)
                            }
                            Resource::Table(index) => pass.tables[index].len() as u64,
                            Resource::Scratch(index) => self.scratch[op.scratch[index]],
                            Resource::FullResolution => op.full_resolution.map_or(0, whole),
                            // A readout's counts and places, which its own pass alone
                            // binds.
                            Resource::Uniforms | Resource::Readout | Resource::ReadoutPlaces => 0,
                        })
                    })
                    .max()
                    .unwrap_or(0);
                (largest > limit).then_some((op.id, pass.entry_point, largest))
            })
    }

    /// The first operation outside the viewport's tiles that binds more than the GPU
    /// binds at once, or writes a buffer larger than it makes: its index, and the bytes
    /// and the limit.
    pub(super) fn oversized_outside_tiles(&self, limits: &Limits) -> Option<(usize, u64, u64)> {
        let input = self.input.buffer_size();
        if input > limits.buffer {
            return Some((0, input, limits.buffer));
        }
        self.oversized_among(limits, false)
    }

    /// Whether every operation inside the tiles binds within `limits` and writes buffers
    /// the GPU makes: what smaller tiles can change.
    pub(super) fn tiles_bind(&self, limits: &Limits) -> bool {
        self.oversized_among(limits, true).is_none()
    }

    /// The first operation inside the tiles, or outside them, that binds more than the
    /// GPU binds at once, or writes a buffer larger than it makes: its index, and the
    /// bytes and the limit.
    fn oversized_among(&self, limits: &Limits, inside: bool) -> Option<(usize, u64, u64)> {
        let input = self.input.buffer_size();
        let tiled = self.tiled.clone().unwrap_or_default();
        self.operations.iter().enumerate().find_map(|(index, op)| {
            if tiled.contains(&index) != inside {
                return None;
            }
            if let Some((_, _, bytes)) = self.oversized_in(op, 0, limits.binding, input) {
                return Some((index, bytes, limits.binding));
            }
            let output = match op.output {
                Buffer::Work(work) => self.work[work].buffer_size(),
                Buffer::Input => 0,
            };
            op.scratch
                .iter()
                .map(|&scratch| self.scratch[scratch])
                .chain([output])
                .find(|&bytes| bytes > limits.buffer)
                .map(|bytes| (index, bytes, limits.buffer))
        })
    }

    /// Keeps only the passes of operation `id` that `keep` accepts, with their dispatches:
    /// each round of an export's tiles runs part of an operation with whole-image passes
    /// (decision 15). Keys stay as planned: an export's tiles have no cache points, and
    /// skip whole-image passes by leaving them out, never by their key.
    pub(crate) fn retain_passes(&mut self, id: &str, keep: impl Fn(&Pass) -> bool) {
        for op in self.operations.iter_mut().filter(|op| op.id == id) {
            let kept: Vec<(Pass, Vec<Dispatch>)> = std::mem::take(&mut op.passes)
                .into_iter()
                .zip(std::mem::take(&mut op.dispatches))
                .filter(|(pass, _)| keep(pass))
                .collect();
            (op.passes, op.dispatches) = kept.into_iter().unzip();
            op.whole_image = None;
        }
    }

    /// Makes each scratch buffer of operation `id` that none of its passes binds take no
    /// memory, and returns the others, as indices into its own: a detail that binds an
    /// operation's whole-image result, its whole-image passes left out
    /// ([`Self::retain_passes`]), holds only the scratch its later passes read (decision
    /// 99).
    pub(crate) fn drop_unbound_scratch(&mut self, id: &str) -> Vec<usize> {
        let Some(op) = self.operations.iter().find(|op| op.id == id) else {
            return Vec::new();
        };
        let bound = bound_scratch(&op.passes);
        for (own, &index) in op.scratch.iter().enumerate() {
            if !bound.contains(&own) {
                self.scratch[index] = 0;
                self.scratch_used[index] = 0;
            }
        }
        bound
    }

    /// Whether the edit cache may keep the input of operation `op` (decision 12): the
    /// plan has one, `op` is not the first, no cache point holds that input already, it
    /// is not inside the viewport's tiles, whose buffers every tile shares, the edit
    /// cache holds its bytes, whatever its width and height (decision 16), and `op` runs
    /// a pass, where the copies happen: a geometry with none writes nothing, its output
    /// its input's buffer (decision 16).
    pub(super) fn edit_cache_takes(&self, op: usize) -> bool {
        let Some(edit) = self.edit_cache else {
            return false;
        };
        let cached_input = self
            .cached
            .iter()
            .any(|&c| self.operations[c].output == self.operations[op].input);
        let in_tiles = self.tiled.as_ref().is_some_and(|t| t.contains(&op));
        let holds = |input: &ImageDesc| {
            input.format == edit.format && input.buffer_size() <= edit.buffer_size()
        };
        op > 0
            && !cached_input
            && !in_tiles
            && holds(&self.operations[op - 1].output_desc)
            && !self.operations[op].passes.is_empty()
    }

    /// The largest image the plan keeps in the edit cache: `edit_used`, else
    /// `edit_cache`'s.
    pub(crate) fn edit_cache_used(&self) -> Option<ImageDesc> {
        self.edit_used.or(self.edit_cache)
    }

    /// Whether `other` runs the same passes, with the same bindings, over buffers in the
    /// same roles, so a pipeline built for this plan can run it once its buffers are
    /// large enough (decision 13): only sizes, uniforms and tables may differ.
    pub(super) fn same_shape(&self, other: &Plan) -> bool {
        // The same number of dispatches, binding windows of the same images; the rows
        // and windows may differ.
        let dispatch_shape = |dispatches: &[Dispatch]| {
            dispatches
                .iter()
                .map(|d| (d.input.is_some(), d.output.is_some()))
                .collect::<Vec<_>>()
        };
        let same_op = |a: &PlannedOperation, b: &PlannedOperation| {
            (a.id, a.input, a.output, &a.scratch, a.full_resolution)
                == (b.id, b.input, b.output, &b.scratch, b.full_resolution)
                && a.output_desc.format == b.output_desc.format
                && a.passes.len() == b.passes.len()
                && a.readouts.len() == b.readouts.len()
                && a.readouts.iter().zip(&b.readouts).all(|(p, q)| {
                    (
                        p.operation,
                        p.instance,
                        p.id,
                        p.words,
                        p.places,
                        p.pass.entry_point,
                        &p.pass.bindings,
                        p.pass.params.len(),
                    ) == (
                        q.operation,
                        q.instance,
                        q.id,
                        q.words,
                        q.places,
                        q.pass.entry_point,
                        &q.pass.bindings,
                        q.pass.params.len(),
                    )
                })
                && a.dispatches
                    .iter()
                    .zip(&b.dispatches)
                    .all(|(p, q)| dispatch_shape(p) == dispatch_shape(q))
                && a.passes.iter().zip(&b.passes).all(|(p, q)| {
                    (
                        p.entry_point,
                        p.kind,
                        &p.bindings,
                        p.params.len(),
                        p.tables.len(),
                    ) == (
                        q.entry_point,
                        q.kind,
                        &q.bindings,
                        q.params.len(),
                        q.tables.len(),
                    )
                })
        };
        let pipe = |pipe: Pipe| match pipe {
            Pipe::Tile { resample, .. } => Pipe::Tile {
                region: [0; 4],
                resample,
            },
            Pipe::Viewport { .. } => Pipe::Viewport {
                width: 0,
                height: 0,
            },
            Pipe::Detail { scale, .. } => Pipe::Detail {
                region: [0; 4],
                scale,
            },
            Pipe::Export | Pipe::Resampled(_) => pipe,
        };
        pipe(self.pipe) == pipe(other.pipe)
            && (self.image.width, self.image.height, &self.image.camera)
                == (other.image.width, other.image.height, &other.image.camera)
            && self.input == other.input
            && self.work.len() == other.work.len()
            && self.scratch.len() == other.scratch.len()
            && self.cached == other.cached
            && self.tiled == other.tiled
            && self.edit_cache.is_some() == other.edit_cache.is_some()
            && self.operations.len() == other.operations.len()
            && self
                .operations
                .iter()
                .zip(&other.operations)
                .all(|(a, b)| same_op(a, b))
    }
}

#[derive(Debug, Error, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum PlanError {
    #[error("{operation}: {source}")]
    Param {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        source: ParamError,
    },
    #[error(transparent)]
    NotPorted(#[from] NotPorted),
    /// An operation ported but lacking what this install should give it (decision 170).
    #[error(transparent)]
    Unavailable(#[from] Unavailable),
    #[error("{operation} runs in the {stage:?} stage, but its input is {format:?}")]
    Format {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        stage: Stage,
        format: Format,
    },
    #[error("{operation}: a pass binds {resource:?}, which it does not have")]
    Binding {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        resource: Resource,
    },
    #[error("{operation} prepares a readout {readout} its manifest does not declare")]
    Readout {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        readout: Id,
    },
    #[error("{operation} leaves an empty image, {desc}")]
    Empty {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        desc: Box<ImageDesc>,
    },
    #[error("a tile cannot start from a {0:?} image")]
    TileInput(Format),
    #[error("{operation} changes its {what} from one tile of the viewport to another")]
    TileShape {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        what: Id,
    },
    #[error(
        "{operation} made {desc} for the viewport's tile at {region:?}, not that part of the image"
    )]
    TileRegion {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        desc: Box<ImageDesc>,
        region: [u32; 4],
    },
    #[error("{operation}: {what}")]
    Geometry {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        what: Id,
    },
    #[error(
        "{operation} {} {desc} where the plan asks for {}×{} at {},{}",
        if *made { "made" } else { "got" },
        region[2],
        region[3],
        region[0],
        region[1]
    )]
    Region {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        /// Whether `desc` is what it made, or what it was given.
        made: bool,
        desc: Box<ImageDesc>,
        region: [u32; 4],
    },
    #[error(
        "{operation} needs {:.1} MiB at the {width}×{height} viewport's size, more than the GPU allows ({:.1} MiB){}",
        mebibytes(*bytes),
        mebibytes(*limit),
        if *smaller_fits { ": a smaller viewport fits" } else { "" }
    )]
    Viewport {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        width: u32,
        height: u32,
        bytes: u64,
        limit: u64,
        /// Whether what does not fit is the viewport image, which a smaller viewport
        /// makes smaller.
        smaller_fits: bool,
    },
    /// A pass marked frozen through a drag that is not one of its operation's whole-image
    /// passes, or that binds the operation's output (decision 176).
    #[error(
        "{operation}: pass {pass} is marked frozen in a drag but is not a whole-image pass, or binds the output"
    )]
    Frozen {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        pass: Id,
    },
    /// A detail the zoomed view cannot render yet (decision 99): an operation after
    /// demosaic that reaches past its pixel, a scale above 1 or not above 0, or a region
    /// outside its input.
    #[error("{operation}: {what}")]
    Detail {
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        operation: Id,
        #[serde(deserialize_with = "apertrust_base::wire::id")]
        what: Id,
    },
}

impl From<PrepareError> for PlanError {
    fn from(error: PrepareError) -> Self {
        match error {
            PrepareError::NotPorted(error) => Self::NotPorted(error),
            PrepareError::Unavailable(error) => Self::Unavailable(error),
        }
    }
}

/// Plans the instances in pipeline order for `pipe` (decisions 20 and 21): each
/// operation's parameters are resolved over its defaults for the image and prepared for
/// the image it receives, with the pipe's output profile the instances report in its
/// image context, or where none reports one, the profile `image` brings, as an export's
/// parts before and inside its tiles bring the whole export's (decision 26), and its
/// output goes to a working buffer, so the input stays untouched for the next render.
/// The viewport pipe downscales the image once, before the first operation after the raw
/// stage, tile by tile when its full resolution does not fit (decision 14). A pass that
/// binds an image larger than `limits` allows runs in row strips, if it can; whether the
/// whole plan fits is [`Plan::fits`]'s to say. With an operation that moves pixels,
/// every operation after the raw stage makes the region of its stage's image the next
/// one reads (decision 16; `docs/engine.md`, Geometry).
pub fn plan(
    instances: &[Instance],
    image: &ImageContext,
    input: ImageDesc,
    pipe: Pipe,
    limits: &Limits,
) -> Result<Plan, PlanError> {
    plan_as(instances, image, input, pipe, limits, None)
}

/// How a detail's region plans its operations below 1 (decision 99), which its
/// whole-image plan and its rounds, planned with the operations up to the one whose
/// results they are, follow ([`plan_as`]): whether it offers an operation that computes
/// its whole-image results at full resolution demosaic's image, the scale its
/// operations run at, [`ImageContext::scale`], and the one its stages are sized at. A
/// geometry after that operation, which those plans leave out, leaves the region's at
/// the detail's scale, and its scale taken from the output's width after the geometry,
/// as it leaves the fitted viewport's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct AsRegion {
    pub(crate) full_resolution: bool,
    pub(crate) scale: f32,
    /// The scale its stages are sized at ([`detail_fitted`]).
    pub(crate) fitted: f64,
}

impl AsRegion {
    /// How `region`, a detail's plan, plans its operations.
    pub(crate) fn of(region: &Plan) -> Self {
        let scale = match region.pipe {
            Pipe::Detail { scale, .. } => scale,
            _ => 1.0,
        };
        let last = region.operations.last();
        Self {
            full_resolution: (region.operations.iter()).any(|op| op.full_resolution.is_some()),
            scale: last.map_or(1.0, |op| op.scale),
            fitted: last.map_or(scale, |op| {
                detail_fitted(op.output_desc.extent, scale, None)
            }),
        }
    }
}

/// [`plan`], a detail below 1 planning its operations as `as_region` says.
///
/// [`plan`]: fn@plan
pub(crate) fn plan_as(
    instances: &[Instance],
    image: &ImageContext,
    input: ImageDesc,
    pipe: Pipe,
    limits: &Limits,
    as_region: Option<AsRegion>,
) -> Result<Plan, PlanError> {
    planned(instances, image, input, pipe, limits, as_region, None)
}

/// [`plan`] of the fitted viewport or the detail `pipe` through a geometry drag (decision
/// 16; `docs/engine.md`, Drags): every stage at `hold`'s scale in place of the fitted
/// one, or the detail's, the start, the viewport's downscale or the detail's copy or
/// downscale, writing the first region padded ([`Hold::region`]), and the buffers after it
/// a quarter larger on each side. Its [`Plan::fitting`] says whether the hold took: only
/// with geometry, and only in those pipes; any other plan is [`plan`]'s.
///
/// [`plan`]: fn@plan
pub fn plan_held(
    instances: &[Instance],
    image: &ImageContext,
    input: ImageDesc,
    pipe: Pipe,
    limits: &Limits,
    hold: Hold,
) -> Result<Plan, PlanError> {
    planned(instances, image, input, pipe, limits, None, Some(hold))
}

/// [`plan_as`], through a geometry drag's `hold` where one is given.
fn planned(
    instances: &[Instance],
    image: &ImageContext,
    input: ImageDesc,
    pipe: Pipe,
    limits: &Limits,
    as_region: Option<AsRegion>,
    hold: Option<Hold>,
) -> Result<Plan, PlanError> {
    let hold = hold.filter(|_| matches!(pipe, Pipe::Viewport { .. } | Pipe::Detail { .. }));
    let mut ordered = in_pipeline_order(instances);
    // What White balance applied, from every instance, those of the raw stage a detail
    // leaves out too, as darktable's pipe keeps it (decision 27).
    let applied_white_balance = applied_white_balance(&ordered, image)?;
    ordered = shown_view(ordered, image)?;
    if let Pipe::Detail { scale, .. } = pipe {
        ordered = after_demosaic(ordered, &input, scale)?;
    }
    // The profile is `prepare`'s alone (decision 26): neither the instances' defaults
    // nor their geometry see it. The pipe's kind every instance sees (decision 16).
    let bare = ImageContext {
        output_profile: None,
        pipe: match pipe {
            Pipe::Export | Pipe::Resampled(_) | Pipe::Tile { .. } => PipeKind::Export,
            Pipe::Viewport { .. } | Pipe::Detail { .. } => PipeKind::Viewport,
        },
        ..image.clone()
    };
    let output_profile = output_profile(&ordered, &bare)?.or(image.output_profile);
    let regions = regions(&ordered, &bare, &input, pipe, as_region, hold)?;
    if let Some(regions) = &regions {
        let [x, y, width, height] = regions.region;
        let [full_width, full_height] = regions.start.full;
        let line = format!(
            "geometry: from {full_width}×{full_height}, scale {:.3}, reading {width}×{height} at {x},{y}",
            regions.start.scale
        );
        // An export's tiles at trace level, as their plans are.
        if matches!(pipe, Pipe::Tile { .. }) {
            tracing::trace!(target: "pipe", "{line}");
        } else {
            tracing::debug!(target: "pipe", "{line}");
        }
    }
    let image = &ImageContext {
        output_profile,
        applied_white_balance,
        ..bare
    };
    let at = Planning {
        ordered: &ordered,
        image,
        input,
        pipe,
        limits,
        regions: regions.as_ref(),
        as_region,
        held: hold.is_some() && regions.is_some(),
    };
    let (whole, lines) = build(&at, None)?;
    if let Some(tiled) = detail_tiles(&at, &whole)? {
        return Ok(tiled);
    }
    let viewport = match pipe {
        Pipe::Viewport { width, height } => viewport_split(&whole, limits).map(|(split, full)| {
            let fitted = match &regions {
                Some(regions) => (regions.start.scaled[0], regions.start.scaled[1]),
                None => fit((full.width, full.height), (width, height)),
            };
            // The split is an operation of the plan; the tiles count instances, of which
            // one that runs no pass, as orientation at no rotation, has none.
            let id = whole.operations[split].id;
            let split = (ordered.iter())
                .position(|instance| instance.operation.manifest().id == id)
                .unwrap_or(split);
            (split, full, fitted)
        }),
        Pipe::Export | Pipe::Resampled(_) | Pipe::Tile { .. } | Pipe::Detail { .. } => None,
    };
    let Some((split, full, (fitted_width, fitted_height))) = viewport else {
        log(&whole, &lines);
        log_full_resolution(&whole, limits);
        return Ok(whole);
    };
    // The largest tiles, halving from 8192 pixels of the image, whose plan the GPU can
    // run and whose own buffers stay within what the plan's others leave of the budget,
    // but never less than a sixteenth of demosaic's image (`tiles_floor`); the smallest
    // tried otherwise, which the pipeline then refuses with the binding that does not fit.
    let source = [full.width, full.height];
    let output = [fitted_width, fitted_height];
    // The viewport's own size, for its errors: with geometry, the frame, not the
    // developed image at its scale (decision 16).
    let [frame_width, frame_height] = regions
        .as_ref()
        .map_or(output, |regions| [regions.output[2], regions.output[3]]);
    // With geometry the viewport image is the first region alone, which the operations
    // after the raw stage read, where that is less than the output (decision 16);
    // otherwise the whole output.
    let region = regions.as_ref().and_then(Regions::first_region);
    let [.., width, height] = region.unwrap_or([0, 0, fitted_width, fitted_height]);
    // The viewport image is bound whole, by every tile and every later operation: no
    // tile size helps when it does not fit, a smaller viewport does.
    let viewport = ImageDesc {
        width,
        height,
        ..full
    };
    let limit = limits.binding.min(limits.buffer);
    if viewport.buffer_size() > limit {
        return Err(PlanError::Viewport {
            operation: DOWNSCALE.name,
            width: frame_width,
            height: frame_height,
            bytes: viewport.buffer_size(),
            limit,
            smaller_fits: true,
        });
    }
    let mut edge = 8192;
    loop {
        let tiling = Tiling {
            split,
            full,
            output,
            tiles: match region {
                Some(region) => region_tiles(source, output, region, edge),
                None => viewport_tiles(source, output, edge),
            },
            region,
        };
        let (plan, lines) = build(&at, Some(&tiling))?;
        let tiled = plan.tiled.clone().expect("a tiled viewport");
        // What does not fit outside the tiles no tile size helps. After them, the
        // viewport image fits, as checked above, so it is a table or a scratch buffer
        // of an operation at the viewport's size; before them, in the raw stage, the
        // pipeline refuses the plan, naming the pass.
        let outside = plan.oversized_outside_tiles(limits);
        if let Some((op, bytes, limit)) = outside
            && op >= tiled.end
        {
            return Err(PlanError::Viewport {
                operation: plan.operations[op].id,
                width: frame_width,
                height: frame_height,
                bytes,
                limit,
                smaller_fits: false,
            });
        }
        let others = plan.bytes() - plan.tile_bytes();
        let within = tiles_floor(limits.budget.saturating_sub(others), full.buffer_size());
        if outside.is_some()
            || edge <= SMALLEST_TILE
            || (plan.binds_within(limits) && plan.tile_bytes() <= within)
        {
            log(&plan, &lines);
            if plan.binds_within(limits) {
                let largest = |axis: usize| {
                    tiling
                        .tiles
                        .iter()
                        .map(|tile| tile.source[axis + 2])
                        .max()
                        .unwrap_or(0)
                };
                tracing::debug!(
                    target: "pipe",
                    "viewport: demosaic in {} tiles, up to {}×{}",
                    tiling.tiles.len(),
                    largest(0),
                    largest(1)
                );
            }
            return Ok(plan);
        }
        edge /= 2;
    }
}

/// Of `ordered`, in pipeline order, those the View on shows (decision 107;
/// [`ImageContext::view`]): for a view shown alone ([`ViewDef::alone`](apertrust_plugin::ViewDef::alone)), every one up to
/// and with the view's operation, and after it those that move pixels alone, as
/// darktable's pass-through display skips every module after the one shown but those that
/// distort (`pixelpipe_hb.c`, `dt_pipe_mask_display`). All of them with no View on, or
/// one the rest of the pipe renders, as Colour balance's views of its ranges.
fn shown_view<'b, 'a>(
    ordered: Vec<&'b Instance<'a>>,
    image: &ImageContext,
) -> Result<Vec<&'b Instance<'a>>, PlanError> {
    let Some(view) = &image.view else {
        return Ok(ordered);
    };
    let shown = (ordered.iter()).position(|i| i.operation.manifest().id == view.operation);
    let Some(shown) = shown else {
        return Ok(ordered);
    };
    let views = ordered[shown].operation.manifest().views;
    if !(views.iter()).any(|declared| declared.id == view.view && declared.alone) {
        return Ok(ordered);
    }
    let mut kept = ordered[..=shown].to_vec();
    for instance in &ordered[shown + 1..] {
        let params = resolve(instance, image)?;
        if instance.operation.geometry(&params, image).is_some() {
            kept.push(instance);
        }
    }
    Ok(kept)
}

/// The instances a detail at `scale` from `input` runs (decision 99): from demosaic's
/// image, those after the raw stage, which made it; from the raw stage's output, a float
/// mosaic, those given ([`from_source`]). Refused where it cannot render them: at a
/// scale above 1 or not above 0, from an input that is neither, or with an operation
/// after demosaic that reaches past its pixel, whose region would have to grow by its
/// reach and be cut back after it.
fn after_demosaic<'a, 'b>(
    ordered: Vec<&'b Instance<'a>>,
    input: &ImageDesc,
    scale: f64,
) -> Result<Vec<&'b Instance<'a>>, PlanError> {
    let refuse = |operation, what| Err(PlanError::Detail { operation, what });
    if !(scale > 0.0 && scale <= 1.0) {
        return refuse("the detail", "a scale above 1 or not above 0");
    }
    let demosaiced = input.format == Format::Rgba && !input.extent.contains(&0);
    if !demosaiced && input.format != Format::Mosaic {
        return refuse(
            "the detail",
            "its input is neither demosaic's image nor the raw stage's output",
        );
    }
    let after = from_source(ordered, input);
    if let Some(reaching) = (after.iter())
        .filter(|instance| instance.operation.manifest().slot.stage != Stage::Raw)
        .find(|instance| instance.operation.manifest().radius > 0)
    {
        return refuse(
            reaching.operation.manifest().id,
            "an operation after demosaic that reaches past its pixel is not rendered past Fit yet",
        );
    }
    Ok(after)
}

/// Of `instances`, those a detail from `input` runs (decision 99): from demosaic's image,
/// those after the raw stage; from the raw stage's output, a mosaic, every one, the
/// caller having left out those that made it ([`detail_instances`]), as an export's
/// tiles are planned from the instances in them.
pub(crate) fn from_source<'b, 'a: 'b>(
    instances: impl IntoIterator<Item = &'b Instance<'a>>,
    input: &ImageDesc,
) -> Vec<&'b Instance<'a>> {
    let mosaic = input.format.is_mosaic();
    (instances.into_iter())
        .filter(|instance| mosaic || instance.operation.manifest().slot.stage != Stage::Raw)
        .collect()
}

/// Of `instances`, those a detail over the source `fitted` keeps runs (decision 99),
/// `fitted` a viewport's plan: those after the operations that made its first cache
/// point, the source ([`Pipeline::detail_source`]). Untiled, every one after the raw
/// stage, demosaic's image being the source; tiled, demosaic and any raw-stage instance
/// the tiles run, then every later one, as an export divides the instances before its
/// tiles from those in them.
pub fn detail_instances<'a>(instances: &[Instance<'a>], fitted: &Plan) -> Vec<Instance<'a>> {
    let made = fitted
        .cached
        .first()
        .map_or(&[][..], |&op| &fitted.operations[..=op]);
    (instances.iter())
        .filter(|instance| (made.iter()).all(|op| op.id != instance.operation.manifest().id))
        .cloned()
        .collect()
}

/// The context a detail over the source `fitted` keeps is planned with (decision 99),
/// `image` the photo's: what White balance applied, the fitted plan's, since the
/// detail's instances ([`detail_instances`]) start after temperature (decision 27).
pub fn detail_image(image: &ImageContext, fitted: &Plan) -> ImageContext {
    ImageContext {
        applied_white_balance: fitted.image.applied_white_balance,
        ..image.clone()
    }
}

/// The pipe's output profile (decision 26): the last answer of the instances in
/// pipeline order, each asked with its parameters, colorout from its `type`; `None`, the
/// working profile, when none answers, as in a plan without colorout.
fn output_profile(
    ordered: &[&Instance],
    image: &ImageContext,
) -> Result<Option<OutputProfile>, PlanError> {
    let mut profile = None;
    for instance in ordered {
        let params = resolve(instance, image)?;
        profile = instance.operation.output_profile(&params).or(profile);
    }
    Ok(profile)
}

/// `instances` in pipeline order, each at the slot it runs at (decision 151), the
/// instances of one operation in their numbers' order at its slot (decision 140).
fn in_pipeline_order<'b, 'a>(instances: &'b [Instance<'a>]) -> Vec<&'b Instance<'a>> {
    let mut ordered: Vec<&Instance> = instances.iter().collect();
    ordered.sort_by(|a, b| (a.slot().pipeline_order(&b.slot())).then(a.number.cmp(&b.number)));
    ordered
}

/// What White balance applies in `instances`, as a plan of them finds it
/// ([`applied_white_balance`]): what the session hands the tools (decision 27).
pub(crate) fn applied_white_balance_in(
    instances: &[Instance],
    image: &ImageContext,
) -> Result<AppliedWhiteBalance, PlanError> {
    applied_white_balance(&in_pipeline_order(instances), image)
}

/// What White balance applied (decision 27), darktable's `pipe->wb`: the last answer of
/// the instances in pipeline order, each asked with its parameters, temperature's; where
/// none answers the context's own, neutral for a photo's and its whole plan's for a part
/// of it planned after temperature, an export's tile or a detail's round.
fn applied_white_balance(
    ordered: &[&Instance],
    image: &ImageContext,
) -> Result<AppliedWhiteBalance, PlanError> {
    let mut applied = image.applied_white_balance;
    for instance in ordered {
        let params = resolve(instance, image)?;
        if let Some(answer) = instance.operation.applied_white_balance(&params, image) {
            applied = answer;
        }
    }
    Ok(applied)
}

/// Where Colour calibration takes the light it adapts from in `instances`, darktable's
/// `_cat_source` (decision 27): the most of every instance's answer
/// ([`Operation::cat_source`]), each asked with its parameters; none where none answers.
/// What the session hands the tools for White balance's page.
pub(crate) fn cat_source_in(
    instances: &[Instance],
    image: &ImageContext,
) -> Result<CatSource, PlanError> {
    let mut source = CatSource::None;
    for instance in instances {
        let params = resolve(instance, image)?;
        if let Some(answer) = instance.operation.cat_source(&params, image) {
            source = source.max(answer);
        }
    }
    Ok(source)
}

/// The pipe's input profile (decision 26), darktable's `pipe->input_profile_info`: the
/// answer of the instance that gives one, colorin from its `type`, asked with its
/// parameters; `None` where none answers, as in a pipe without colorin.
pub(crate) fn input_profile(
    instances: &[Instance],
    image: &ImageContext,
) -> Result<Option<[[f32; 3]; 3]>, PlanError> {
    let mut profile = None;
    for instance in instances {
        let params = resolve(instance, image)?;
        profile = instance.operation.input_profile(&params, image).or(profile);
    }
    Ok(profile)
}

/// The image `instances` make of the photo `image` describes, at full resolution: the
/// developed image through each geometry's extent, as [`Plan::extent`] finds it once
/// planned (decision 16), with no plan.
pub fn extent(instances: &[Instance], image: &ImageContext) -> Result<[u32; 2], PlanError> {
    let maps = geometries(instances, image)?;
    Ok(maps
        .last()
        .map_or([image.width, image.height], |(input, geometry)| {
            geometry.extent(*input)
        }))
}

/// Whether `instance` moves pixels of the photo `image` describes with its parameters, an
/// operation after the raw stage that returns a geometry for them (decision 16): what a
/// drag of its tool re-plans for at each step, and why such a drag never freezes (decision
/// 176). An instance whose parameters do not resolve moves none.
pub fn moves_pixels(instance: &Instance, image: &ImageContext) -> bool {
    instance.operation.manifest().slot.stage != Stage::Raw
        && resolve(instance, image)
            .is_ok_and(|params| instance.operation.geometry(&params, image).is_some())
}

/// An operation's map of the pixels it moves, with its input's extent at full
/// resolution (decision 16).
pub type Map = ([u32; 2], Box<dyn apertrust_plugin::Geometry>);

/// The maps of the operations among `instances` that move pixels, in their order, each
/// with its input's extent at full resolution, from the developed image on (decision
/// 16): what [`extent`] sizes the photo with, and what a colour picker's region goes
/// through ([`crate::picker::Geometries`]).
pub(crate) fn geometries(
    instances: &[Instance],
    image: &ImageContext,
) -> Result<Vec<Map>, PlanError> {
    geometries_from(instances, image, [image.width, image.height])
}

/// [`geometries`] of `instances` starting from an image of `extent` at full resolution, a
/// stage after the developed image: those after a photo mode's operation, from its output
/// (decision 124).
pub(crate) fn geometries_from(
    instances: &[Instance],
    image: &ImageContext,
    extent: [u32; 2],
) -> Result<Vec<Map>, PlanError> {
    let maps = instance_geometries(instances, image, extent)?;
    Ok(maps.into_iter().map(|(_, map)| map).collect())
}

/// [`geometries_from`]'s maps, each with the place among `instances` of the instance that
/// makes it: what a geometry drag's placement compares two edits' geometries by (decision
/// 181).
pub(crate) fn instance_geometries(
    instances: &[Instance],
    image: &ImageContext,
    mut extent: [u32; 2],
) -> Result<Vec<(usize, Map)>, PlanError> {
    let mut maps = Vec::new();
    for (at, instance) in instances.iter().enumerate() {
        if instance.operation.manifest().slot.stage == Stage::Raw {
            continue;
        }
        let params = resolve(instance, image)?;
        if let Some(geometry) = instance.operation.geometry(&params, image) {
            let input = extent;
            extent = geometry.extent(input);
            maps.push((at, (input, geometry)));
        }
    }
    Ok(maps)
}

/// An instance's parameters over its defaults for the image. The defaults never see the
/// pipe's output profile (decision 26) or what White balance applied (decision 27), which
/// `prepare` reads, and the tools the second, never the defaults, so they are the same
/// when the planner asks for either and when it prepares the instance.
pub(super) fn resolve(instance: &Instance, image: &ImageContext) -> Result<ParamValues, PlanError> {
    let operation = instance.operation;
    let image = ImageContext {
        output_profile: None,
        applied_white_balance: AppliedWhiteBalance::NEUTRAL,
        ..image.clone()
    };
    operation
        .schema()
        .resolve_over(&operation.defaults(&image), &instance.params)
        .map_err(|source| PlanError::Param {
            operation: operation.manifest().id,
            source,
        })
}
