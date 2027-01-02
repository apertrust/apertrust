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

//! The pipeline (`docs/engine.md`): a plan of operation passes for a pipe, and the GPU
//! resources that run it. Five pipes: export, the whole image at full resolution; an
//! export at a size, resampled as darktable resamples it (decision 56); the viewport,
//! whose raw stage and demosaic run at full resolution and whose later operations run at
//! the viewport's size (decision 12); a tile of an export (decision 13); and the zoomed
//! view's detail, a region of the image at a scale (decision 99). One dispatch per pass,
//! or one per row strip when an image it binds is larger than the GPU binds at once
//! (decision 14), or, in a live render, when the pass is longer than a submission's bound
//! and can be cut (decision 112, `pipeline/chunks.rs`). A render restarts from the newest
//! cache point a change leaves valid (decision 12), in the viewport skipping the
//! whole-image passes whose result their scratch still holds (decision 15), and in a
//! slow drag's frozen layout the frozen passes whose result it holds (decision 176), and
//! a pipeline rebuilt over the same input keeps its compiled kernels and the cache points
//! and whole-image results that still hold (decision 28).

mod builder;
mod chunks;
mod describe;
mod drag_freeze;
mod drag_memory;
mod drag_scale;
mod hold;
mod kernels;
mod plan;
mod readouts;
mod regions;
mod spare;
mod still;
mod trim;

pub(crate) use builder::bound_scratch;
use builder::{AtSize, AxisAt, Planning, build, resample_place};
#[cfg(test)]
use builder::{full_resolution_part, row_bytes};
pub use chunks::{
    CHUNK_BOUND, Chunking, MOST_STRIPS, UNTIMED_MS_PER_MPIXEL, chunks, strip_rows, untimed_ms,
};
use chunks::{Chunked, Part, Strip, TOUCH, Touched, Unit};
pub(crate) use chunks::{Chunks, InFlight, Parts, PassTimes};
pub(crate) use describe::mebibytes;
use describe::{MESSAGE, count, describe, log, log_full_resolution, pack, pass_lines};
pub use drag_freeze::{DragChoice, DragChosen, Frozen, frozen_after, frozen_operations};
pub use drag_memory::{DragMemory, DragTrials};
pub(crate) use drag_scale::drag_scale_within;
pub use drag_scale::{
    DRAG_BUDGET, DRAG_GAIN, DRAG_SCALES, DRAG_TARGET, DragCost, DragJudge, Lowering, drag_scale,
    lowered, pays, scale_name, viewport_bounds,
};
pub use hold::{BAND, Fitting, Hold, Holding};
use hold::{headroom, padded};
pub use kernels::{DOWNSCALE, KERNELS, REGION, RESAMPLE};
pub(crate) use kernels::{Kernels, compile, scratch_buffer, scratch_size};
use kernels::{Resources, bind_group, uniform_block, workgroups};
use plan::resolve;
pub(crate) use plan::{
    AsRegion, applied_white_balance_in, cat_source_in, from_source, geometries, geometries_from,
    input_profile, instance_geometries, plan_as,
};
pub use plan::{
    BUDGET, Buffer, Deferred, Dispatch, FINALSCALE, FullResolutionPart, Instance, Limits, Map,
    Pipe, Plan, PlanError, PlannedOperation, PlannedReadout, Resample, WholeImage, Window,
    detail_image, detail_instances, extent, moves_pixels, plan, plan_held,
};
pub(crate) use readouts::Asked;
use readouts::{CompiledReadout, CountedKeys};
#[cfg(test)]
use regions::ViewportTile;
use regions::{
    Regions, Staged, Tiling, detail_fitted, detail_scale, detail_tiles, footprints, inside,
    region_tiles, regions, tiles_floor, viewport_split, viewport_tiles, within,
};
pub(crate) use regions::{
    SMALLEST_TILE, at_scale, detail_bytes, detail_within, fit, fit_scale, fitted_beside,
    reads_the_whole_image, runs, split, takes_a_first_round,
};
pub(crate) use spare::Spare;
#[cfg(test)]
pub(crate) use still::{EDITING_QUIET, TEST_BAND_BYTES};
pub(crate) use still::{LastChange, Sources, Still, StillError};
pub(crate) use trim::Trimmed;

use std::ops::Range;
use std::time::Instant;

use apertrust_plugin::{Format, ImageDesc, Pass, Resource};
use wgpu::util::DeviceExt;

use crate::compute::{
    ComputeError, DERIVATIVE_IN_BINDING, DERIVATIVE_OUT_BINDING, GpuImage, GpuTimer, Timings,
};
use crate::gpu::GpuContext;

/// The compiled passes a render runs, by their indices, in order, given whether each runs.
fn ran(runs: &[bool]) -> Vec<usize> {
    (runs.iter().enumerate())
        .filter_map(|(pass, &runs)| runs.then_some(pass))
        .collect()
}

/// The keys of the whole-image results an operation's scratch buffers hold: all its
/// whole-image passes' (decision 15), its full-resolution part's (decision 15), and its
/// frozen passes' (decision 176).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Results {
    whole: Option<u64>,
    full_resolution: Option<u64>,
    frozen: Option<u64>,
}

impl Results {
    /// What the scratch of `op` holds once all its passes have run, or skipped its
    /// whole-image passes whose results these keys held.
    fn of(op: &PlannedOperation) -> Self {
        let whole = op.whole_image;
        Self {
            whole: whole.map(|whole| whole.key),
            full_resolution: whole
                .and_then(|whole| whole.full_resolution)
                .map(|part| part.key),
            frozen: op.frozen.map(|frozen| frozen.key),
        }
    }

    /// What the scratch of `op` holds once a drag's step has skipped its frozen passes
    /// (decision 176): their results alone, still those of the render that ran them. Its
    /// other passes have rewritten what its whole-image keys describe, so the next render
    /// with no frozen key runs every pass.
    fn frozen(op: &PlannedOperation) -> Self {
        Self {
            frozen: op.frozen.map(|frozen| frozen.key),
            ..Self::default()
        }
    }

    /// Whether a render of a plan of the frozen layout skips the frozen passes of `op`
    /// (decision 176): its scratch holds the results of its plan's frozen key, and not
    /// those of all its whole-image passes, which decision 15's key skips whole.
    fn freezes(&self, op: &PlannedOperation) -> bool {
        let held = |key: Option<u64>, of: Option<u64>| key.is_some() && key == of;
        held(op.frozen.map(|frozen| frozen.key), self.frozen)
            && !held(op.whole_image.map(|whole| whole.key), self.whole)
    }

    /// Whether a render skips pass `index` of an operation whose whole-image passes are
    /// `whole`: it is one of them, or of their full-resolution part, whose result these
    /// hold.
    fn skip(&self, whole: Option<WholeImage>, index: usize) -> bool {
        let Some(whole) = whole else {
            return false;
        };
        let part = whole.full_resolution;
        (index < whole.passes && self.whole == Some(whole.key))
            || part
                .is_some_and(|part| index < part.passes && self.full_resolution == Some(part.key))
    }
}

/// What a pipeline rebuilt over the same input takes from the one it replaces (decision
/// 28): the input, every compiled kernel, the buffer of each cache point of the new plan
/// that an old one holds with the same key at the same size, the edit cache's too, the
/// scratch buffers of each operation whose whole-image result an old one holds with the
/// same key (decision 15), or of its full-resolution part only, those that part binds
/// (decision 15), and for every other working and scratch buffer an old one the size it
/// makes, or in a slider drag's step any old one at least that size, for its memory only
/// ([`Reuse`]). Everything else is freed before the new pipeline makes its buffers.
struct Kept {
    input: GpuImage,
    kernels: Kernels,
    /// Per working buffer of the new plan, the buffer it takes over, if any.
    work: Vec<Option<GpuImage>>,
    /// Per scratch buffer of the new plan, the buffer it takes over, if any.
    scratch: Vec<Option<wgpu::Buffer>>,
    /// Per cache point of the new plan, the key its buffer holds already.
    held: Vec<Option<u64>>,
    /// Per operation of the new plan, the keys of the whole-image results its scratch
    /// buffers hold already.
    results: Vec<Results>,
    edit: Option<EditCache>,
    /// The keys the old pipeline's readouts were counted at (decision 19).
    counted: CountedKeys,
}

/// Which old buffers a rebuild keeps for the buffers of its new plan that hold nothing
/// yet, so that the first render after it does not pay for wgpu clearing new buffers at
/// their first use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reuse {
    /// An old buffer the size the new plan makes.
    Same,
    /// Any old buffer at least that size, the smallest that fits, once every buffer of
    /// that size has gone to a buffer of its own size: a slider drag's step, whose lower
    /// scale or frozen layout (decisions 132 and 176) the release leaves for the fitted
    /// plan's buffers again.
    Larger,
}

impl Reuse {
    /// Whether an old buffer of `size` bytes serves a new one of `made` bytes.
    fn serves(self, size: u64, made: u64) -> bool {
        match self {
            Self::Same => size == made,
            Self::Larger => size >= made,
        }
    }
}

/// The index of the smallest of `old`'s buffers that serves one of `made` bytes, as
/// `reuse` says, where `size` gives a buffer's bytes, or `None` for a buffer it cannot
/// take at all.
fn smallest_serving<T>(
    old: &[Option<T>],
    made: u64,
    reuse: Reuse,
    size: impl Fn(&T) -> Option<u64>,
) -> Option<usize> {
    (old.iter().enumerate())
        .filter_map(|(index, buffer)| Some((index, size(buffer.as_ref()?)?)))
        .filter(|&(_, bytes)| reuse.serves(bytes, made))
        .min_by_key(|&(_, bytes)| bytes)
        .map(|(index, _)| index)
}

/// Gives each empty slot of `slots`, of `made` bytes, one of `old`'s buffers, which
/// `size` gives the bytes of for a slot or refuses: first one of its own size, then,
/// where `reuse` is [`Reuse::Larger`], the smallest larger one, the largest slots first,
/// so a small slot never takes a buffer a larger one needed.
fn fill<T>(
    slots: &mut [Option<T>],
    made: &[u64],
    old: &mut [Option<T>],
    reuse: Reuse,
    size: impl Fn(&T, usize) -> Option<u64>,
) {
    let mut order: Vec<usize> = (0..slots.len()).collect();
    order.sort_by_key(|&slot| std::cmp::Reverse(made[slot]));
    for pass in [Reuse::Same, reuse] {
        for &slot in &order {
            if slots[slot].is_none() {
                let serving = smallest_serving(old, made[slot], pass, |buffer| size(buffer, slot));
                slots[slot] = serving.and_then(|index| old[index].take());
            }
        }
    }
}

impl Kept {
    /// Only the input, for a pipeline built from nothing.
    fn nothing(input: GpuImage, plan: &Plan) -> Self {
        Self {
            input,
            kernels: Kernels::default(),
            work: plan.work.iter().map(|_| None).collect(),
            scratch: plan.scratch.iter().map(|_| None).collect(),
            held: vec![None; plan.cached.len()],
            results: vec![Results::default(); plan.operations.len()],
            edit: None,
            counted: Vec::new(),
        }
    }

    /// Takes the scratch buffers `held` holds for the operations of `plan` they belong to,
    /// in place of any other.
    fn hold(&mut self, plan: &Plan, held: &Held) {
        for (id, buffers) in held {
            for op in plan.operations.iter().filter(|op| op.id == *id) {
                assert_eq!(op.scratch.len(), buffers.len(), "{id}'s scratch buffers");
                let held = op.scratch.iter().zip(buffers);
                for (&index, buffer) in held.filter_map(|(i, b)| Some((i, b.as_ref()?))) {
                    assert_eq!(
                        buffer.size(),
                        scratch_size(plan.scratch[index]),
                        "{id} holds a scratch buffer of another size"
                    );
                    self.scratch[index] = Some(buffer.clone());
                }
            }
        }
    }

    /// The bytes of GPU memory it hands over, for the memory domain.
    fn bytes(&self) -> u64 {
        let work = self
            .work
            .iter()
            .flatten()
            .map(|image| image.buffer().size());
        let scratch = self.scratch.iter().flatten().map(wgpu::Buffer::size);
        let edit = self.edit.iter().map(|edit| edit.buffer.buffer().size());
        work.chain(scratch).chain(edit).sum()
    }
}

/// Whether `old` and `plan` are plans of the same photo, as `Plan::same_shape` asks: the
/// pass header carries its size, so only then does a buffer move from one to the other.
fn same_image(old: &Plan, plan: &Plan) -> bool {
    (old.image.width, old.image.height, &old.image.camera)
        == (plan.image.width, plan.image.height, &plan.image.camera)
}

/// What `plan`'s cache points take of `old`'s, out of `work`, `old`'s working buffers,
/// whose cache points hold the keys `held` (decision 28): each cache point of `plan` whose
/// key one of `old`'s holds gets that buffer, where both are the same photo's and the
/// buffer is exactly the size `plan` makes for it. Per working buffer of `plan`, the buffer
/// it takes over, and per cache point of `plan`, the key it holds already.
fn cache_points(
    old: &Plan,
    held: &[Option<u64>],
    work: &mut [Option<GpuImage>],
    plan: &Plan,
) -> (Vec<Option<GpuImage>>, Vec<Option<u64>>) {
    let mut kept: Vec<Option<GpuImage>> = plan.work.iter().map(|_| None).collect();
    let mut kept_held = vec![None; plan.cached.len()];
    let same_image = same_image(old, plan);
    for (kept_key, &op) in kept_held.iter_mut().zip(&plan.cached) {
        let new = &plan.operations[op];
        let (true, Buffer::Work(to)) = (same_image, new.output) else {
            continue;
        };
        let from = old
            .cached
            .iter()
            .zip(held)
            .find(|&(_, &key)| key == Some(new.key))
            .map(|(&c, _)| old.operations[c].output);
        let Some(Buffer::Work(from)) = from else {
            continue;
        };
        if let Some(image) = work[from].take_if(|image| image.sized_for(&plan.work[to])) {
            kept[to] = Some(image);
            *kept_key = Some(new.key);
        }
    }
    (kept, kept_held)
}

/// Scratch buffers an export holds across its tiles and rounds (decision 15), or a detail
/// across its renders (decision 99): an operation's, by its ID, in its own order, which
/// every pipeline that runs it binds in place of its own; `None` where it makes its own.
pub(crate) type Held = [(&'static str, Vec<Option<wgpu::Buffer>>)];

/// Which derivative entry point [`Pipeline::derivative`] dispatches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Derivative {
    /// Reverse mode, `<kernel>_backward`.
    Backward,
    /// Forward mode, `<kernel>_forward_diff`.
    ForwardDiff,
}

/// A plan's GPU resources: its compiled kernels, its passes with their uniforms, tables
/// and bind groups, the buffers they read and write, and its cache points.
pub struct Pipeline {
    plan: Plan,
    input: GpuImage,
    work: Vec<GpuImage>,
    scratch: Vec<wgpu::Buffer>,
    /// Each entry point the plan runs, and those of the plans before it over the same
    /// input.
    kernels: Kernels,
    passes: Vec<CompiledPass>,
    /// Its readouts' passes, in the fitted viewport alone (decision 19).
    readouts: Vec<CompiledReadout>,
    timer: Option<GpuTimer>,
    /// The key each cache point's buffer holds, in [`Plan::cached`]'s order; `None`
    /// until it is first written.
    held: Vec<Option<u64>>,
    /// Per operation, the keys of the whole-image results its scratch buffers hold
    /// ([`WholeImage`]); none until its whole-image passes run.
    results: Vec<Results>,
    /// The cache point at the edited operation's input.
    edit: Option<EditCache>,
    /// Each operation's key at the last render, with its frozen key where it rendered in
    /// the frozen layout ([`Self::layout`]).
    rendered: Vec<(u64, Option<u64>)>,
    /// The work and scratch buffers it made that no render has used yet, by index, which a
    /// render in parts touches first, each in a step of its own.
    unused: Unused,
    /// Per compiled pass, its GPU time in milliseconds in the last render that ran it, by
    /// its timestamps; `None` until one has, and again once its dispatches change size in
    /// one submission, where under a bound it keeps its time scaled
    /// ([`Chunking::resized_time`]).
    times: Vec<Option<f64>>,
    /// The times the pipelines before it measured, by pass, carried through each rebuild
    /// and taken where its passes match (decision 112): those of passes it does not run
    /// too, so a later rebuild that runs them again takes them, as a release after a
    /// lowered drag takes the fitted pipeline's. A pass's time a render measures replaces
    /// its entry at the next rebuild.
    carried: PassTimes,
    /// How [`Self::render`] submits.
    chunking: Chunking,
    /// The submissions [`Self::render`] took last.
    chunks: usize,
    /// The passes [`Self::render`] cut into row strips last, each with its strips'
    /// count, in order (decision 112).
    cut: Vec<(&'static str, usize)>,
    /// For a test: the next render cut before each pass, and this called once its first
    /// chunk is submitted, before the next.
    #[cfg(test)]
    hold: Option<Box<dyn FnOnce() + Send>>,
    /// For a test: the submit gate's turns the last render's chunks took.
    #[cfg(test)]
    turns: Vec<u64>,
    /// For a test: how many kernels it compiled as it was built, those it was given apart.
    #[cfg(test)]
    compiled: usize,
    /// For a test: how many of its operation's own passes the last sample that ran passes
    /// ran.
    #[cfg(test)]
    sampled_own: usize,
}

/// A pipeline's work and scratch buffers that it made and no render has used yet.
#[derive(Default)]
struct Unused {
    work: Vec<bool>,
    scratch: Vec<bool>,
}

/// A copy of the edited operation's input at the viewport's size, so that while one
/// operation's parameters change, every render starts at it (`docs/engine.md`, Caching).
struct EditCache {
    buffer: GpuImage,
    /// The operation whose input it holds, and that input's key.
    held: Option<(usize, u64)>,
}

struct CompiledPass {
    /// Its operation, as an index into [`Plan::operations`].
    op: usize,
    /// Its place among its operation's passes.
    index: usize,
    label: &'static str,
    /// Its entry point, as an index into the pipeline's compiled kernels.
    kernel: usize,
    tables: Vec<wgpu::Buffer>,
    /// One per dispatch: the whole pass, or each of its row strips.
    dispatches: Vec<CompiledDispatch>,
    /// The row strips a live render cuts it into, where its time passes the bound
    /// (decision 112): none until one does.
    strips: Vec<Strip>,
}

struct CompiledDispatch {
    uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    workgroups: (u32, u32),
}

impl CompiledPass {
    /// What the pass is taken to cost before it has a time ([`untimed_ms`]).
    fn untimed_ms(&self) -> f64 {
        untimed_ms(self.groups())
    }

    /// The workgroups its dispatches run, all together.
    fn groups(&self) -> u64 {
        (self.dispatches.iter())
            .map(|dispatch| u64::from(dispatch.workgroups.0) * u64::from(dispatch.workgroups.1))
            .sum()
    }

    /// Whether its last time still holds for `pass` of `op` dispatched as `dispatches`:
    /// a pass whose dispatches change size, as at a new viewport size, keeps only its time
    /// scaled by its workgroups under a bound, and none in one submission
    /// ([`Chunking::resized_time`]; decision 112).
    fn keeps_time(&self, op: &PlannedOperation, pass: &Pass, dispatches: &[Dispatch]) -> bool {
        self.dispatches.len() == dispatches.len()
            && (self.dispatches.iter().zip(dispatches))
                .all(|(compiled, dispatch)| compiled.workgroups == workgroups(op, pass, dispatch))
    }
}

/// What a render's submission ran, for the bookkeeping and the timings after it.
struct Submitted {
    /// Each operation's key as it ran.
    keys: Vec<u64>,
    /// The operation it began at.
    first: usize,
    /// The operation whose input the edit cache took.
    capture: Option<usize>,
    /// Whether each compiled pass ran.
    runs: Vec<bool>,
    /// The passes that ran, in order.
    names: Vec<&'static str>,
    /// Per operation, whether it skipped its frozen passes, a drag's step (decision 176).
    froze: Vec<bool>,
}

/// A render's chunks submitted ([`Pipeline::submit_chunks`]): what its timings need once
/// the GPU has done them.
pub(crate) struct Recording {
    first: usize,
    runs: Vec<bool>,
    names: Vec<&'static str>,
    /// Each timestamp slot's pass, by its place among `names`: one slot a pass, or one a
    /// row strip of a pass cut into strips (decision 112).
    slots: Vec<usize>,
    copied: Option<wgpu::Buffer>,
    start: Instant,
    /// Its chunks, as ranges over `slots`.
    chunks: Vec<Range<usize>>,
}

/// A tool's colour picker's measurement at its operation in a live render (decision
/// 79): recorded right after the operation's last pass, given the buffers of its input
/// and its output, while both are intact ([`Pipeline::render_probing`]).
pub(crate) struct Probe<'a> {
    /// The operation, as an index into [`Plan::operations`].
    pub(crate) op: usize,
    #[allow(clippy::type_complexity, reason = "a recording given two buffers")]
    pub(crate) record:
        Box<dyn FnOnce(&mut wgpu::CommandEncoder, &wgpu::Buffer, &wgpu::Buffer) + 'a>,
}

impl Recording {
    /// Each timestamp slot's pass, by its name.
    fn slot_names(&self) -> Vec<&'static str> {
        self.slots.iter().map(|&at| self.names[at]).collect()
    }

    /// The buffer its last chunk copies its timestamps into, for a caller that maps it
    /// itself before [`Pipeline::mapped_timings`]; `None` without timestamp queries.
    pub(crate) fn timestamps(&self) -> Option<&wgpu::Buffer> {
        self.copied.as_ref()
    }
}

/// The copies between the edit cache and an operation's input a render records before
/// that operation's passes.
#[derive(Debug, Clone, Copy)]
struct Copies {
    /// The operation whose input the edit cache gives back.
    restore: Option<usize>,
    /// The operation whose input the edit cache takes.
    capture: Option<usize>,
}

/// How a sample-only render runs ([`Pipeline::sample`]).
#[derive(Debug, Clone, Copy)]
enum Sampling {
    /// Reading the edit cache alone, which holds the operation's input.
    EditCache,
    /// Running the passes from operation `first` with `copies`.
    Passes { first: usize, copies: Copies },
}

impl Sampling {
    /// The operation whose input it captures into the edit cache.
    fn capture(self) -> Option<usize> {
        match self {
            Sampling::EditCache => None,
            Sampling::Passes { copies, .. } => copies.capture,
        }
    }
}

impl Pipeline {
    /// Compiles the plan's passes over `input`, which must be the plan's input image,
    /// or fails if the GPU cannot make or bind the buffers the plan needs.
    pub async fn new(gpu: &GpuContext, plan: Plan, input: GpuImage) -> Result<Self, ComputeError> {
        Self::holding(gpu, plan, input, &[]).await
    }

    /// [`Self::new`], taking `kernels`, compiled for earlier photos, so it compiles only
    /// what they lack.
    pub(crate) async fn with_kernels(
        gpu: &GpuContext,
        plan: Plan,
        input: GpuImage,
        kernels: Kernels,
    ) -> Result<Self, ComputeError> {
        Self::holding_with(gpu, plan, input, &[], kernels).await
    }

    /// [`Self::holding`], taking `kernels`, as [`Self::with_kernels`] does.
    pub(crate) async fn holding_with(
        gpu: &GpuContext,
        plan: Plan,
        input: GpuImage,
        held: &Held,
        kernels: Kernels,
    ) -> Result<Self, ComputeError> {
        let spare = Spare::default();
        Self::holding_spare(gpu, plan, input, held, kernels, spare, Reuse::Same).await
    }

    /// Its compiled kernels, for the next photo's pipeline, the rest freed.
    pub(crate) fn into_kernels(self) -> Kernels {
        self.kernels
    }

    /// [`Self::new`], binding the scratch buffers `held` holds for the operations they
    /// belong to instead of making its own.
    pub(crate) async fn holding(
        gpu: &GpuContext,
        plan: Plan,
        input: GpuImage,
        held: &Held,
    ) -> Result<Self, ComputeError> {
        Self::holding_with(gpu, plan, input, held, Kernels::default()).await
    }

    /// The scratch buffers of the operation `id`, in its own order, for an export to hold
    /// (decision 15).
    pub(crate) fn scratch_of(&self, id: &str) -> Vec<wgpu::Buffer> {
        self.plan
            .operations
            .iter()
            .find(|op| op.id == id)
            .map(|op| {
                op.scratch
                    .iter()
                    .map(|&i| self.scratch[i].clone())
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Compiles the plan's passes over the input `kept` holds, taking the kernels and the
    /// buffers it keeps and making every other buffer.
    #[expect(
        clippy::too_many_lines,
        reason = "one plan's passes and buffers compiled in order"
    )]
    async fn build(gpu: &GpuContext, plan: Plan, kept: Kept) -> Result<Self, ComputeError> {
        let kept_bytes = kept.bytes();
        let Kept {
            input,
            mut kernels,
            work: kept_work,
            scratch: kept_scratch,
            held,
            results,
            edit: kept_edit,
            counted,
        } = kept;
        assert_eq!(input.desc(), plan.input, "the input the plan was made for");
        let unused = Unused {
            work: kept_work.iter().map(Option::is_none).collect(),
            scratch: kept_scratch.iter().map(Option::is_none).collect(),
        };
        let start = Instant::now();
        let limits = gpu.device.limits();
        if let Some((operation, pass, bytes)) = plan.oversized_binding(
            limits.max_storage_buffer_binding_size,
            input.buffer().size(),
        ) {
            return Err(ComputeError::Binding {
                operation,
                pass,
                bytes,
                limit: limits.max_storage_buffer_binding_size,
            });
        }
        for op in &plan.operations {
            for &index in &op.scratch {
                if plan.scratch[index] > limits.max_buffer_size {
                    return Err(ComputeError::Buffer {
                        operation: op.id,
                        bytes: plan.scratch[index],
                        limit: limits.max_buffer_size,
                    });
                }
            }
            let alignment = u64::from(limits.min_storage_buffer_offset_alignment);
            let windows = op.dispatches.iter().flatten();
            assert!(
                windows
                    .flat_map(|d| [d.input, d.output])
                    .flatten()
                    .all(|w| w.offset % alignment == 0),
                "{}: the plan was made for a GPU with another offset alignment",
                op.id
            );
        }
        for op in &plan.operations {
            let most = op.dispatches.iter().map(Vec::len).max().unwrap_or(0);
            if most > 1 {
                // The largest window a strip binds: within the GPU's binding, or within the
                // strips' size a job's export plans.
                let window = (op.dispatches.iter().flatten())
                    .flat_map(|d| [d.input, d.output])
                    .flatten()
                    .map(|w| w.size)
                    .max()
                    .unwrap_or(0);
                tracing::debug!(
                    target: "pipe",
                    "{} in row strips: up to {most} a pass, windows up to {:.1} MiB",
                    op.id,
                    mebibytes(window),
                );
                let passes: Vec<String> = op
                    .passes
                    .iter()
                    .zip(&op.dispatches)
                    .map(|(pass, d)| format!("{} {}", pass.entry_point, d.len()))
                    .collect();
                for line in pack(&format!("{} strips:", op.id), &passes) {
                    tracing::trace!(target: "pipe", "{line}");
                }
            }
        }
        let work_bytes: u64 = plan.work.iter().map(ImageDesc::buffer_size).sum();
        let scratch_bytes: u64 = plan.scratch.iter().sum();
        let edit_bytes = plan.edit_cache.map_or(0, |desc| desc.buffer_size());
        let input_bytes = plan.input.buffer_size();
        let mut parts = vec![format!("work {:.0}", mebibytes(work_bytes))];
        if !plan.scratch.is_empty() {
            parts.push(format!("scratch {:.0}", mebibytes(scratch_bytes)));
        }
        if edit_bytes > 0 {
            parts.push(format!("edit cache {:.0}", mebibytes(edit_bytes)));
        }
        parts.push(format!("input {:.0}", mebibytes(input_bytes)));
        tracing::debug!(
            target: "memory",
            "buffers: {:.0} MiB ({}){}",
            mebibytes(work_bytes + scratch_bytes + edit_bytes + input_bytes),
            parts.join(", "),
            match (work_bytes + scratch_bytes + edit_bytes).saturating_sub(kept_bytes) {
                _ if kept_bytes == 0 => String::new(),
                0 => ", all kept".to_owned(),
                new => format!(", new: {:.0} MiB", mebibytes(new)),
            }
        );
        for (index, desc) in plan.work.iter().enumerate() {
            tracing::trace!(target: "memory", "work buffer {index}: {desc}");
        }
        for (index, &bytes) in plan.scratch.iter().enumerate() {
            let size = match bytes {
                0..1024 => format!("{bytes} B"),
                1024..1_048_576 => format!("{:.0} KiB", bytes as f64 / 1024.0),
                _ => format!("{:.1} MiB", mebibytes(bytes)),
            };
            tracing::trace!(target: "memory", "scratch buffer {index}: {size}");
        }
        // A kept buffer instead of a new one.
        let work = plan
            .work
            .iter()
            .zip(kept_work)
            .map(|(desc, kept)| match kept {
                Some(mut image) => {
                    image.set_desc(*desc);
                    Ok(image)
                }
                None => GpuImage::with_desc(gpu, *desc),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let edit = match (kept_edit, plan.edit_cache) {
            (Some(edit), Some(_)) => Some(edit),
            (_, Some(desc)) => Some(EditCache {
                buffer: GpuImage::with_desc(gpu, desc)?,
                held: None,
            }),
            (_, None) => None,
        };
        let scratch: Vec<wgpu::Buffer> = plan
            .scratch
            .iter()
            .zip(kept_scratch)
            .map(|(&size, kept)| kept.unwrap_or_else(|| scratch_buffer(gpu, size)))
            .collect();
        let image = |buffer: Buffer| match buffer {
            Buffer::Input => &input,
            Buffer::Work(index) => &work[index],
        };

        let had = kernels.compiled.len();
        let mut passes = Vec::new();
        for (index, op) in plan.operations.iter().enumerate() {
            for (place, (pass, dispatches)) in op.passes.iter().zip(&op.dispatches).enumerate() {
                let label = if pass.entry_point == "main" {
                    op.id
                } else {
                    pass.entry_point
                };
                let kernel = kernels.get(gpu, op.kernel, pass.entry_point, label).await?;
                let tables: Vec<wgpu::Buffer> = pass
                    .tables
                    .iter()
                    .map(|contents| {
                        gpu.device
                            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                                label: Some(label),
                                contents,
                                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                            })
                    })
                    .collect();
                let resources = Resources {
                    input: image(op.input).buffer(),
                    output: image(op.output).buffer(),
                    full_resolution: op.full_resolution.map(|buffer| image(buffer).buffer()),
                    tables: &tables,
                    scratch: op.scratch.iter().map(|&i| &scratch[i]).collect(),
                    readout: None,
                    places: None,
                };
                let dispatches = dispatches
                    .iter()
                    .map(|dispatch| {
                        let uniform =
                            gpu.device
                                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                                    label: Some(label),
                                    contents: &uniform_block(op, place, dispatch),
                                    usage: wgpu::BufferUsages::UNIFORM
                                        | wgpu::BufferUsages::COPY_DST,
                                });
                        let bind_group = bind_group(
                            gpu,
                            &kernels.compiled[kernel],
                            label,
                            pass,
                            dispatch,
                            &uniform,
                            &resources,
                        );
                        CompiledDispatch {
                            uniform,
                            bind_group,
                            workgroups: workgroups(op, pass, dispatch),
                        }
                    })
                    .collect();
                passes.push(CompiledPass {
                    op: index,
                    index: place,
                    label,
                    kernel,
                    tables,
                    dispatches,
                    strips: Vec::new(),
                });
            }
        }
        let readouts = readouts::compile(
            gpu,
            &plan,
            &mut kernels,
            |buffer| image(buffer).buffer().clone(),
            &scratch,
            edit.as_ref().map(|edit| edit.buffer.buffer()),
            &counted,
        )
        .await?;
        // A slot a pass, and room for the row strips a live render cuts those that take
        // them or bands into (decision 112).
        let strips = (plan.passes())
            .filter(|(_, pass)| pass.strips.is_some() || pass.bands)
            .count();
        let slots = passes.len() + strips * (MOST_STRIPS as usize - 1);
        let timer =
            GpuTimer::new(gpu, slots as u32).filter(|timer| timer.slots() as usize >= passes.len());
        // The plan's kernels that an earlier plan compiled.
        let mut reused: Vec<usize> = passes
            .iter()
            .map(|pass| pass.kernel)
            .filter(|&kernel| kernel < had)
            .collect();
        reused.sort_unstable();
        reused.dedup();
        tracing::debug!(
            target: "perf",
            "compiled {} in {:.0} ms, passes: {}{}",
            count(kernels.compiled.len() - had, "kernel", "kernels"),
            start.elapsed().as_secs_f64() * 1e3,
            passes.len(),
            if reused.is_empty() {
                String::new()
            } else {
                format!(", reused: {}", reused.len())
            }
        );
        Ok(Self {
            held,
            results,
            times: vec![None; passes.len()],
            carried: PassTimes::default(),
            chunking: Chunking::of(&plan.pipe),
            chunks: 0,
            cut: Vec::new(),
            #[cfg(test)]
            hold: None,
            #[cfg(test)]
            turns: Vec::new(),
            #[cfg(test)]
            compiled: kernels.compiled.len() - had,
            #[cfg(test)]
            sampled_own: 0,
            plan,
            input,
            work,
            scratch,
            kernels,
            passes,
            readouts,
            timer,
            edit,
            rendered: Vec::new(),
            unused,
        })
    }

    /// Takes the pipeline apart for `plan`, a new plan over the same input, keeping what
    /// still holds (decision 28): every compiled kernel, and each cache point of the new
    /// plan that an old one holds with the same key, in a buffer of the size the new
    /// plan makes for it, the edit cache's too, and the scratch buffers of each operation
    /// whose whole-image result an old one holds with the same key, each the size the
    /// new plan makes (decision 15), or of its full-resolution part's result alone, those
    /// that part binds (decision 15). Keys chain everything upstream, so a kept buffer
    /// holds what the new plan would write there. Every other working and scratch buffer
    /// gets an old one from any place, of its size or as `reuse` says ([`fill`]), for its
    /// memory only, but never the scratch of an operation with whole-image passes that left
    /// the plan, whose result a detail may keep parked, nor a buffer `held` binds, nor to a
    /// working image bound whole a buffer over `binding`, the device's largest storage
    /// binding, that an image too large to bind whole was in; the rest are freed here,
    /// before the new pipeline makes its own.
    #[expect(
        clippy::too_many_lines,
        reason = "what a new plan keeps of the old, kernel by kernel and cache point by cache point (decision 28)"
    )]
    fn keep(self, plan: &Plan, held_by: &Held, reuse: Reuse, binding: u64) -> Kept {
        let counted = self.counted_keys();
        let Self {
            plan: old,
            input,
            work,
            scratch,
            kernels,
            passes,
            readouts,
            timer,
            held,
            results,
            edit,
            rendered: _,
            // A kept buffer counts as used, so it is never touched.
            unused: _,
            // The caller carries the times over by pass (`PassTimes`) and keeps the chunking.
            times: _,
            carried: _,
            chunking: _,
            chunks: _,
            cut: _,
            #[cfg(test)]
                hold: _,
            #[cfg(test)]
                turns: _,
            #[cfg(test)]
                compiled: _,
            #[cfg(test)]
                sampled_own: _,
        } = self;
        let mut work: Vec<Option<GpuImage>> = work.into_iter().map(Some).collect();
        let (mut kept, kept_held) = cache_points(&old, &held, &mut work, plan);
        let same_image = same_image(&old, plan);
        // The edit cache, at the same size, still holding the input of the operation
        // whose input in the new plan has the key it held.
        let edit = edit
            .filter(|_| same_image)
            .zip(plan.edit_cache)
            .filter(|(edit, desc)| edit.buffer.sized_for(desc))
            .map(|(mut edit, desc)| {
                edit.buffer.set_desc(desc);
                edit.held = edit.held.and_then(|(_, key)| {
                    (1..plan.operations.len())
                        .find(|&op| plan.operations[op - 1].key == key && plan.edit_cache_takes(op))
                        .map(|op| (op, key))
                });
                edit
            });
        // Whole-image results move by their keys as cache points do: every scratch buffer
        // of the operation whose result has the key, or, failing that, the scratch buffers
        // its full-resolution part binds, where an old one holds that part's result, as
        // after a resize (decision 15); the first of the two whose buffers are each the
        // size the new plan makes for them. A viewport plane left larger by a smaller
        // viewport taken in place keeps the whole from moving, never the part. A frozen
        // key never moves: a drag's re-plan runs its frozen passes again (decision 176).
        let mut scratch: Vec<Option<wgpu::Buffer>> = scratch.into_iter().map(Some).collect();
        let mut kept_scratch: Vec<Option<wgpu::Buffer>> =
            plan.scratch.iter().map(|_| None).collect();
        let mut kept_results = vec![Results::default(); plan.operations.len()];
        for (kept_keys, new) in kept_results.iter_mut().zip(&plan.operations) {
            let Some(whole) = new.whole_image.filter(|_| same_image) else {
                continue;
            };
            let holding = |key: u64, of: fn(&Results) -> Option<u64>| {
                old.operations
                    .iter()
                    .zip(&results)
                    .find(|(_, held)| of(held) == Some(key))
            };
            let part = whole.full_resolution;
            let all = holding(whole.key, |held| held.whole).map(|(from, held)| {
                let keys = Results {
                    whole: Some(whole.key),
                    full_resolution: part
                        .map(|part| part.key)
                        .filter(|&key| held.full_resolution == Some(key)),
                    frozen: None,
                };
                (from, (0..new.scratch.len()).collect::<Vec<_>>(), keys)
            });
            let part = part.and_then(|part| {
                let (from, _) = holding(part.key, |held| held.full_resolution)?;
                let keys = Results {
                    whole: None,
                    full_resolution: Some(part.key),
                    frozen: None,
                };
                Some((from, bound_scratch(&new.passes[..part.passes]), keys))
            });
            let fits = |from: &PlannedOperation, buffers: &[usize]| {
                from.scratch.len() == new.scratch.len()
                    && buffers.iter().all(|&index| {
                        scratch[from.scratch[index]].as_ref().is_some_and(|buffer| {
                            buffer.size() == scratch_size(plan.scratch[new.scratch[index]])
                        })
                    })
            };
            let Some((from, buffers, keys)) = [all, part]
                .into_iter()
                .flatten()
                .find(|(from, buffers, _)| fits(from, buffers))
            else {
                continue;
            };
            for &index in &buffers {
                kept_scratch[new.scratch[index]] = scratch[from.scratch[index]].take();
            }
            *kept_keys = keys;
        }
        let points: Vec<&str> = plan
            .cached
            .iter()
            .zip(&kept_held)
            .filter(|(_, key)| key.is_some())
            .map(|(&op, _)| plan.operations[op].id)
            .collect();
        tracing::debug!(
            target: "pipe",
            "rebuild: plan changed, kept {}, cached: {}{}",
            count(kernels.compiled.len(), "kernel", "kernels"),
            if points.is_empty() {
                "none".to_owned()
            } else {
                points.join(", ")
            },
            edit.as_ref()
                .and_then(|edit| edit.held)
                .map_or(String::new(), |(op, _)| format!(
                    ", edit cache: {}'s input",
                    plan.operations[op].id
                ))
        );
        let whole_image: Vec<String> = plan
            .operations
            .iter()
            .zip(&kept_results)
            .filter_map(|(op, keys)| match keys {
                Results { whole: Some(_), .. } => Some(op.id.to_owned()),
                Results {
                    full_resolution: Some(_),
                    ..
                } => Some(format!("{} at full resolution", op.id)),
                _ => None,
            })
            .collect();
        for line in pack("rebuild: kept whole-image results:", &whole_image) {
            tracing::debug!(target: "pipe", "{line}");
        }
        // For every other buffer, an old one that serves it as `reuse` says, the smallest,
        // from any place, for its memory alone. A render starts after a cache point, or at
        // the operation whose input the edit cache copies back, and writes every other
        // working buffer before it reads it; scratch holds nothing from one render to the
        // next but a whole-image result, which runs again unless it moved by its key
        // above. So what these hold is never read, and the first render after a rebuild
        // does not pay for wgpu clearing new buffers at their first use. Never the scratch
        // of an operation with whole-image passes that left the plan, though: a detail may
        // keep its result parked (decision 99), which another slot would overwrite.
        let made: Vec<u64> = plan.work.iter().map(ImageDesc::buffer_size).collect();
        fill(&mut kept, &made, &mut work, reuse, |image, slot| {
            let size = image.buffer().size();
            let bound = size <= binding || made[slot] > binding;
            (image.desc().format == plan.work[slot].format && bound).then_some(size)
        });
        let results_of = (old.operations.iter())
            .filter(|op| op.whole_image.is_some())
            .filter(|op| plan.operations.iter().all(|new| new.id != op.id))
            .flat_map(|op| op.scratch.iter().copied());
        for index in results_of {
            scratch[index] = None;
        }
        // A buffer `held_by` binds goes to its own operation's place alone (`Kept::hold`).
        let held_buffers = || {
            held_by
                .iter()
                .flat_map(|(_, buffers)| buffers.iter().flatten())
        };
        for buffer in &mut scratch {
            if buffer
                .as_ref()
                .is_some_and(|buffer| held_buffers().any(|held| held == buffer))
            {
                *buffer = None;
            }
        }
        let made: Vec<u64> = plan
            .scratch
            .iter()
            .map(|&bytes| scratch_size(bytes))
            .collect();
        fill(
            &mut kept_scratch,
            &made,
            &mut scratch,
            reuse,
            |buffer, _| Some(buffer.size()),
        );
        // The old buffers, freed before the new pipeline makes its own.
        drop((work, scratch, passes, readouts, timer, old));
        Kept {
            input,
            kernels,
            work: kept,
            scratch: kept_scratch,
            held: kept_held,
            results: kept_results,
            edit,
            counted,
        }
    }

    /// Takes a new plan for the same input. When it runs the same passes and its images
    /// fit the buffers this pipeline has (a slider moved, or the next tile of an export),
    /// the changed uniforms and tables are written in place, a dispatch whose windows
    /// moved gets a new bind group, and the cache points stay, so the next render
    /// restarts from the newest one the change leaves valid. Otherwise (an operation
    /// joined or left, or the viewport grew) the pipeline is rebuilt over the same input,
    /// keeping its compiled kernels and every cache point whose key and size still match,
    /// so the next render restarts there, and for every other buffer the new plan makes
    /// an old one of its size; the rest are freed first (decision 28).
    pub async fn update(self, gpu: &GpuContext, plan: Plan) -> Result<Self, ComputeError> {
        self.update_holding(gpu, plan, &[]).await
    }

    /// [`Self::update`] for a slider drag's step: a rebuild keeps any old buffer at least
    /// the size the new plan makes, the smallest that fits, once those of the same size
    /// are taken, so the release takes the fitted plan's buffers back (decisions 132 and
    /// 176).
    pub async fn update_for_drag(self, gpu: &GpuContext, plan: Plan) -> Result<Self, ComputeError> {
        self.update_reusing(gpu, plan, &[], Reuse::Larger).await
    }

    /// [`Self::update`] for a pipeline built [`Self::holding`] `held`, which a rebuild
    /// binds again.
    pub(crate) async fn update_holding(
        self,
        gpu: &GpuContext,
        plan: Plan,
        held: &Held,
    ) -> Result<Self, ComputeError> {
        self.update_reusing(gpu, plan, held, Reuse::Same).await
    }

    /// [`Self::update_holding`], a rebuild keeping old buffers as `reuse` says: a zoomed
    /// round's areas keep any at least the size their plans make (decision 99).
    pub(crate) async fn update_reusing(
        mut self,
        gpu: &GpuContext,
        plan: Plan,
        held: &Held,
        reuse: Reuse,
    ) -> Result<Self, ComputeError> {
        // The same shape keeps the same scratch buffers, the held ones among them; held
        // buffers that changed, as a detail's borrowed from another pipeline that made them
        // again, are bound by a rebuild.
        let holds = held.iter().all(|(id, buffers)| {
            let bound = self.scratch_of(id);
            bound.len() == buffers.len()
                && (buffers.iter().zip(&bound))
                    .all(|(held, bound)| held.as_ref().is_none_or(|held| held == bound))
        });
        if !self.accepts(&plan) || !holds {
            let chunking = self.chunking;
            // Its passes' times over those it carried, which the rebuilt pipeline's passes
            // take where they match, and carries on (decision 112).
            let mut times = std::mem::take(&mut self.carried);
            self.keep_pass_times(&mut times);
            let binding = gpu.device.limits().max_storage_buffer_binding_size;
            let mut kept = self.keep(&plan, held, reuse, binding);
            kept.hold(&plan, held);
            let mut rebuilt = Self::build(gpu, plan, kept).await?;
            rebuilt.chunking = chunking;
            rebuilt.take_pass_times(&times);
            rebuilt.carried = times;
            return Ok(rebuilt);
        }
        let Self {
            plan: old,
            input,
            work,
            scratch,
            kernels,
            passes,
            times,
            chunking,
            ..
        } = &mut self;
        let image = |buffer: Buffer| match buffer {
            Buffer::Input => &*input,
            Buffer::Work(index) => &work[index],
        };
        let new = plan
            .operations
            .iter()
            .flat_map(|op| op.passes.iter().zip(&op.dispatches).map(move |p| (op, p)));
        let before = old
            .operations
            .iter()
            .flat_map(|op| op.passes.iter().zip(&op.dispatches).map(move |p| (op, p)));
        for (
            ((compiled, time), (before_op, (before, before_dispatches))),
            (op, (after, dispatches)),
        ) in passes.iter_mut().zip(times.iter_mut()).zip(before).zip(new)
        {
            if !compiled.keeps_time(op, after, dispatches) {
                let groups = (dispatches.iter())
                    .map(|dispatch| workgroups(op, after, dispatch))
                    .map(|(across, down)| u64::from(across) * u64::from(down))
                    .sum();
                *time = chunking.resized_time(*time, compiled.groups(), groups);
                compiled.strips.clear();
            }
            for ((buffer, table), previous) in compiled
                .tables
                .iter()
                .zip(&after.tables)
                .zip(&before.tables)
            {
                if table != previous {
                    gpu.queue.write_buffer(buffer, 0, table);
                }
            }
            let resources = Resources {
                input: image(op.input).buffer(),
                output: image(op.output).buffer(),
                full_resolution: op.full_resolution.map(|buffer| image(buffer).buffer()),
                tables: &compiled.tables,
                scratch: op.scratch.iter().map(|&i| &scratch[i]).collect(),
                readout: None,
                places: None,
            };
            for ((target, previous), dispatch) in compiled
                .dispatches
                .iter_mut()
                .zip(before_dispatches)
                .zip(dispatches)
            {
                let block = uniform_block(op, compiled.index, dispatch);
                if block != uniform_block(before_op, compiled.index, previous) {
                    gpu.queue.write_buffer(&target.uniform, 0, &block);
                }
                if (dispatch.input, dispatch.output) != (previous.input, previous.output) {
                    target.bind_group = bind_group(
                        gpu,
                        &kernels.compiled[compiled.kernel],
                        compiled.label,
                        after,
                        dispatch,
                        &target.uniform,
                        &resources,
                    );
                }
                target.workgroups = workgroups(op, after, dispatch);
            }
        }
        for (image, desc) in self.work.iter_mut().zip(&plan.work_used) {
            image.set_desc(*desc);
        }
        if let (Some(edit), Some(desc)) = (&mut self.edit, plan.edit_cache_used()) {
            edit.buffer.set_desc(desc);
        }
        self.update_readouts(gpu, &plan);
        self.plan = plan;
        Ok(self)
    }

    /// Whether a new plan runs the same passes as this pipeline's, over images and
    /// tables its buffers can hold: [`Self::update`] takes such a plan in place, and
    /// rebuilds the pipeline for any other.
    pub fn accepts(&self, plan: &Plan) -> bool {
        let tables_fit = self
            .passes
            .iter()
            .zip(plan.passes())
            .all(|(compiled, (_, pass))| {
                compiled
                    .tables
                    .iter()
                    .zip(&pass.tables)
                    .all(|(buffer, table)| table.len() as u64 <= buffer.size())
            });
        self.plan.same_shape(plan)
            && self
                .work
                .iter()
                .zip(&plan.work_used)
                .all(|(image, desc)| image.holds(desc))
            && self
                .scratch
                .iter()
                .zip(&plan.scratch_used)
                .all(|(buffer, &bytes)| bytes <= buffer.size())
            && tables_fit
            && match (&self.edit, plan.edit_cache_used()) {
                (Some(edit), Some(desc)) => edit.buffer.holds(&desc),
                (None, None) => true,
                _ => false,
            }
    }

    /// Runs the passes from the newest valid cache point to the end and waits for the GPU,
    /// but for the whole-image passes whose result their operation's scratch still holds
    /// (decision 15), and in a plan of the frozen layout the frozen passes whose result it
    /// holds, a slow drag's frozen step (decision 176): in one submission, or as
    /// [`Self::set_chunking`] says, the fitted viewport's and an export's in chunks of
    /// bounded GPU time (decision 112). On the way
    /// it keeps the cache points it passes, and the input of the operation the last change
    /// began at.
    pub fn render(&mut self, gpu: &GpuContext) -> Result<Timings, ComputeError> {
        self.render_then(gpu, |_| {})
    }

    /// [`Self::render`], recording `then` after the passes in the same submission, the
    /// last where the render is chunked: for copying [`Self::output`] without a
    /// submission, and a turn at the submit gate, of its own.
    pub(crate) fn render_then(
        &mut self,
        gpu: &GpuContext,
        then: impl FnOnce(&mut wgpu::CommandEncoder),
    ) -> Result<Timings, ComputeError> {
        self.render_probing(gpu, None, InFlight::default(), then)
            .map(|(timings, _)| timings)
    }

    /// [`Self::render_then`], recording `probe` right after its operation's last pass, while
    /// that operation's input and output are intact, as a tool's colour picker measures
    /// them (decision 79); and whether it was recorded, which it is only where the render
    /// runs the operation's passes.
    ///
    /// Chunked (decision 112), each chunk is a submission of its own
    /// ([`Self::submit_chunks`]); the render is done once the last chunk is, and a GPU error
    /// in any fails it. `flight` starts with none in flight, and may read a geometry drag's
    /// waiting steps between them ([`InFlight::between`]).
    pub(crate) fn render_probing(
        &mut self,
        gpu: &GpuContext,
        probe: Option<Probe>,
        mut flight: InFlight,
        then: impl FnOnce(&mut wgpu::CommandEncoder),
    ) -> Result<(Timings, bool), ComputeError> {
        let (recording, probed) = self.submit_chunks(gpu, &mut flight, probe, then)?;
        flight.drain(gpu)?;
        Ok((self.timings(gpu, recording)?, probed))
    }

    /// [`Self::render_probing`]'s passes submitted, not waited for: in chunks through
    /// [`GpuContext::submit`], cut between passes ([`chunks`]), at most two in flight with
    /// those of the frame's renders before it in `flight`, chunk i + 2 submitted once chunk
    /// i's work is done. `probe` goes in the chunk of its operation's last pass; the
    /// timestamps' resolve and copy and `then` in the last. Each chunk settles what it
    /// wrote as it is submitted. Once the GPU has done them, [`Self::timings`] reads the
    /// recording's timings; and whether `probe` was recorded.
    ///
    /// [`chunks`]: fn@chunks
    pub(crate) fn submit_chunks(
        &mut self,
        gpu: &GpuContext,
        flight: &mut InFlight,
        probe: Option<Probe>,
        then: impl FnOnce(&mut wgpu::CommandEncoder),
    ) -> Result<(Recording, bool), ComputeError> {
        let mut chunks = self.plan_chunks(gpu);
        let (mut probe, mut probed) = (probe, false);
        let mut then = Some(then);
        while !chunks.all_submitted() {
            // Recorded while the two before it run; submitted once the older is done.
            let submit = |commands| flight.submit(gpu, commands);
            probed |= self.submit_chunk(gpu, &mut chunks, &mut probe, &mut then, submit)?;
        }
        Ok((self.recorded(chunks), probed))
    }

    /// The chunks a render from the newest valid cache point to the end takes, as
    /// [`Self::set_chunking`] says, none of them submitted yet: for
    /// [`Self::submit_chunks`], and for an export's job, which submits them one a step
    /// (decision 112).
    pub(crate) fn plan_chunks(&mut self, gpu: &GpuContext) -> Chunks {
        let start = Instant::now();
        let (submitted, copies) = self.begin();
        let run = ran(&submitted.runs);
        let (units, times) = self.units(gpu, &run);
        let ranges = self.chunks_of(&times);
        #[cfg(test)]
        self.turns.clear();
        Chunks {
            start,
            submitted,
            copies,
            run,
            units,
            ranges,
            next: 0,
            copied: None,
        }
    }

    /// Records the next of `chunks` and submits it through `submit`: `probe`, taking it,
    /// in the chunk of its operation's last pass, and the timestamps' resolve and copy and
    /// `then`, taking it, in the last. Once it is submitted it settles what it wrote.
    /// Whether `probe` was recorded.
    pub(crate) fn submit_chunk(
        &mut self,
        gpu: &GpuContext,
        chunks: &mut Chunks,
        probe: &mut Option<Probe>,
        then: &mut Option<impl FnOnce(&mut wgpu::CommandEncoder)>,
        submit: impl FnOnce(wgpu::CommandBuffer) -> Result<(), ComputeError>,
    ) -> Result<bool, ComputeError> {
        let chunk = chunks.ranges[chunks.next].clone();
        let (run, units) = (&chunks.run, &chunks.units);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let record = chunk.clone();
        let probed =
            self.record_passes(&mut encoder, run, units, record, chunks.copies, true, probe);
        if chunks.next + 1 == chunks.ranges.len() {
            let slots = units.len() as u32;
            chunks.copied =
                (self.timer.as_ref()).map(|timer| timer.copy_out(gpu, &mut encoder, slots));
            if let Some(then) = then.take() {
                then(&mut encoder);
            }
        }
        submit(encoder.finish())?;
        chunks.next += 1;
        #[cfg(test)]
        self.turns.push(gpu.gate.turns());
        // The passes it finishes, and whether it ends inside one, between its strips.
        // A render of no passes is one empty chunk.
        let place = |unit: Option<&Unit>| unit.map_or(chunks.run.len(), |unit| unit.at);
        let next = chunks.units.get(chunk.end);
        let passes = place(chunks.units.get(chunk.start))..place(next);
        let inside = next.is_some_and(|unit| !unit.begins());
        self.settle_chunk(&chunks.submitted, passes, inside);
        #[cfg(test)]
        if let Some(hold) = self.hold.take() {
            hold();
        }
        Ok(probed)
    }

    /// `chunks`, every one submitted, as the recording [`Self::timings`] reads once the GPU
    /// has done them; and from now on, the chunks [`Self::chunks`] counts and the passes
    /// [`Self::cut`] names.
    pub(crate) fn recorded(&mut self, chunks: Chunks) -> Recording {
        let Chunks {
            start,
            submitted,
            run,
            units,
            ranges,
            copied,
            ..
        } = chunks;
        self.chunks = ranges.len();
        self.cut = (units.iter())
            .filter_map(|unit| {
                unit.strip
                    .filter(|cut| cut.index == 0)
                    .map(|cut| (unit, cut))
            })
            .map(|(unit, cut)| (self.passes[run[unit.at]].label, cut.of))
            .collect();
        let ops: Vec<usize> = run.iter().map(|&pass| self.passes[pass].op).collect();
        self.readouts_recorded(|op| ops.contains(&op));
        let Submitted {
            first, runs, names, ..
        } = submitted;
        Recording {
            first,
            runs,
            names,
            slots: units.iter().map(|unit| unit.at).collect(),
            copied,
            start,
            chunks: ranges,
        }
    }

    /// How [`Self::render`] submits from now on: [`Chunking::Bounded`] at
    /// [`CHUNK_BOUND`] for the fitted viewport, [`Chunking::Whole`] for every other pipe,
    /// unless told otherwise here, as the session does for the zoomed view's detail, an
    /// export for each of its pipelines ([`Chunking::Measured`]), and a test or a
    /// measurement does. A pipeline rebuilt by [`Self::update`] keeps it.
    pub fn set_chunking(&mut self, chunking: Chunking) {
        self.chunking = chunking;
    }

    /// The submissions [`Self::render`] took last: its chunks (decision 112).
    pub fn chunks(&self) -> usize {
        self.chunks
    }

    /// The row strips [`Self::render`] cut its passes into last, those longer than the
    /// bound that can run in them (decision 112); none for a pass it ran whole.
    pub fn strips(&self) -> usize {
        self.cut.iter().map(|&(_, strips)| strips).sum()
    }

    /// The passes [`Self::render`] cut into row strips last, by their labels (the
    /// operation's id for a `main` entry point, else the entry point's name), each with its
    /// strips' count, in order (decision 112).
    pub fn cut(&self) -> &[(&'static str, usize)] {
        &self.cut
    }

    /// For a test: the submit gate's turns the chunks of the last render took, in order,
    /// each counted once its chunk is submitted.
    #[cfg(test)]
    pub(crate) fn chunk_turns(&self) -> &[u64] {
        &self.turns
    }

    /// For a test: the next render cut before each pass and each row strip, and `hold`
    /// called once its first chunk is submitted, before the next is.
    #[cfg(test)]
    pub(crate) fn hold_chunks(&mut self, hold: impl FnOnce() + Send + 'static) {
        self.hold = Some(Box::new(hold));
    }

    /// The chunks a render of units whose last GPU times are `times` takes, in order, as
    /// ranges over them ([`Self::units`]): at least one, the last for the timestamps and
    /// what follows the passes.
    fn chunks_of(&self, times: &[Option<f64>]) -> Vec<Range<usize>> {
        #[cfg(test)]
        if self.hold.is_some() && !times.is_empty() {
            return (0..times.len()).map(|unit| unit..unit + 1).collect();
        }
        let cut = (self.chunking.bound()).map_or_else(Vec::new, |(bound, _)| chunks(times, bound));
        if cut.is_empty() {
            return std::iter::once(0..times.len()).collect();
        }
        cut
    }

    /// Keeps the GPU time `timings` gives each of the compiled passes `run` that a render
    /// ran, for the next render's chunks; a pass the device could not time keeps none.
    fn keep_times(&mut self, run: &[usize], timings: &Timings) {
        for (&pass, &(_, ms)) in run.iter().zip(&timings.passes) {
            if ms.is_finite() {
                self.times[pass] = Some(ms);
            }
        }
    }

    /// What a step of a drag costs on the GPU at the fitted scale, by the passes' last
    /// times (decision 132): the passes a render of `plan`, the plan the step renders,
    /// reruns from `operation`, as an index into its operations, the first the drag's
    /// tool binds, to the end. Those at full resolution are `full_ms`: up to and
    /// including the viewport's downscale, the last of a tiled viewport's, or every pass
    /// where the image fits the viewport undownscaled, and an operation's part of its
    /// whole-image passes over the full-resolution image (decision 15); the rest are
    /// `scaled_ms`. An operation's whole-image passes whose result its scratch holds for
    /// `plan` are not counted, since the step skips them, nor the passes marked
    /// [`Pass::frozen_in_drag`] of the operations `frozen`, as indices into `plan`'s, those
    /// a frozen step would freeze (decision 176). `None` where any counted pass has no
    /// time at the size `plan` dispatches it: before a render runs it, on a device without
    /// timestamp queries, where its dispatches change size from those it was timed at, and
    /// where the pipeline would not take `plan` in place, which a rebuild takes. Asked
    /// before the pipeline takes `plan`, as the session and the CLI ask it, that time is a
    /// measured one; once a plan at another size is taken in place, it is the estimate the
    /// pass's last time gives, scaled by its workgroups (`Chunking::resized_time`). On a
    /// rebuilt pipeline, until a render measures them, its passes' times are those it took
    /// from the pipelines before it (decision 112).
    pub fn drag_cost(&self, plan: &Plan, operation: usize, frozen: &[usize]) -> Option<DragCost> {
        if !self.accepts(plan) {
            return None;
        }
        let downscale = (plan.operations.iter()).rposition(|op| op.id == DOWNSCALE.name);
        let mut cost = DragCost::default();
        for (compiled, time) in self.passes.iter().zip(&self.times) {
            let op = &plan.operations[compiled.op];
            let (pass, dispatches) = (&op.passes[compiled.index], &op.dispatches[compiled.index]);
            if compiled.op < operation
                || self.results[compiled.op].skip(op.whole_image, compiled.index)
                || (pass.frozen_in_drag && frozen.contains(&compiled.op))
            {
                continue;
            }
            let ms = time.filter(|_| compiled.keeps_time(op, pass, dispatches))?;
            let full = op.at_full_resolution(compiled.index);
            if downscale.is_none_or(|downscale| compiled.op <= downscale) || full {
                cost.full_ms += ms;
            } else {
                cost.scaled_ms += ms;
            }
        }
        Some(cost)
    }

    /// The timings of `recording`, once the GPU has done its chunks, logged as a render's:
    /// its passes' GPU times, kept for the next render's chunks, and the time since it was
    /// recorded.
    pub(crate) fn timings(
        &mut self,
        gpu: &GpuContext,
        recording: Recording,
    ) -> Result<Timings, ComputeError> {
        let ticks = self.timer.as_ref().zip(recording.copied.as_ref());
        let by_slot = Timings::read(gpu, ticks, &recording.slot_names(), recording.start)?;
        Ok(self.timed(recording, &by_slot))
    }

    /// [`Self::timings`] once `recording`'s timestamps are mapped, which an export's job
    /// asks for with its last chunk ([`Recording::timestamps`]), so its worker reads them
    /// without waiting for the GPU.
    pub(crate) fn mapped_timings(&mut self, recording: Recording) -> Timings {
        let ticks = self.timer.as_ref().zip(recording.copied.as_ref());
        let by_slot = Timings::mapped(ticks, &recording.slot_names(), recording.start);
        self.timed(recording, &by_slot)
    }

    /// The timings of `recording` from those of its timestamp slots, `by_slot`, logged as
    /// a render's, its passes' times kept for the next render's chunks.
    fn timed(&mut self, recording: Recording, by_slot: &Timings) -> Timings {
        let Recording {
            first,
            runs,
            names,
            slots,
            chunks,
            ..
        } = recording;
        // A pass cut into row strips takes the sum of theirs.
        let mut passes: Vec<(&'static str, f64)> = names.iter().map(|&name| (name, 0.0)).collect();
        for (&at, &(_, ms)) in slots.iter().zip(&by_slot.passes) {
            passes[at].1 += ms;
        }
        let timings = Timings {
            passes,
            wall_ms: by_slot.wall_ms,
        };
        self.keep_times(&ran(&runs), &timings);
        let chunked = Chunked::of(&slots, &chunks, by_slot);
        self.log_render(first, &runs, &names, &timings, &chunked);
        timings
    }

    /// Forgets that the last render rendered the plan, so [`Self::rendered`] is false until
    /// the next: for a caller that could not see a recorded render's submission end, and so
    /// never copied its output. Its cache points and results stay as recorded.
    pub(crate) fn forget_render(&mut self) {
        self.rendered.clear();
    }

    /// Forgets what the last render wrote from the first of the operations `ids` on, so the
    /// next runs their passes and every one after them again, whatever their keys: for a
    /// zoomed detail rendered from whole-image results that stood in for its rounds' (the
    /// interim, decision 99), whose exact frame has the same keys. What the cache points
    /// before them hold stays.
    pub(crate) fn forget_from(&mut self, ids: &[&str]) {
        let Some(first) = (self.plan.operations.iter()).position(|op| ids.contains(&op.id)) else {
            return;
        };
        for (held, &op) in self.held.iter_mut().zip(&self.plan.cached) {
            if op >= first {
                *held = None;
            }
        }
        // The edited operation's input, held where that operation is after the first.
        if let Some(edit) = &mut self.edit
            && edit.held.is_some_and(|(op, _)| op > first)
        {
            edit.held = None;
        }
        self.rendered.clear();
    }

    /// Whether the last render rendered the plan as it is: the output holds it, and a
    /// render now would only run the passes after the newest cache point again.
    pub fn rendered(&self) -> bool {
        self.rendered == self.layout()
    }

    /// Each operation's key with its frozen key, which only a plan of the frozen layout has
    /// (decision 176): what [`Self::rendered`] compares, so that the ordinary plan after a
    /// slow drag's frozen steps is not taken as rendered where its keys equal theirs.
    fn layout(&self) -> Vec<(u64, Option<u64>)> {
        let key = |op: &PlannedOperation| (op.key, op.frozen.map(|frozen| frozen.key));
        self.plan.operations.iter().map(key).collect()
    }

    /// Demosaic's image at full resolution, the plan's first cache point, where it is an
    /// RGBA image in an untiled viewport's plan, with the key it holds once the plan is
    /// rendered: what a detail reads in place (decision 99), whose plan is keyed on it
    /// ([`Plan::keyed_on`]). `None` in a plan without one, as a tiled viewport, whose
    /// first cache point is the raw stage's mosaic. Its description is the cache point's
    /// image's.
    pub fn demosaiced(&self) -> Option<(GpuImage, u64)> {
        let source = self.detail_source()?;
        (source.0.desc().format == Format::Rgba).then_some(source)
    }

    /// What a detail reads in place (decision 99), the first cache point of a viewport's
    /// plan, with the key it holds once the plan is rendered: demosaic's image where the
    /// viewport is untiled ([`Self::demosaiced`]); where it is tiled, the raw stage's
    /// output its tiles copy from, the float mosaic after the raw stage's last
    /// whole-image pass, which the detail copies, grown and aligned, and demosaics as an
    /// export's tile does. `None` in any other plan. Its description is the cache point's
    /// image's.
    pub fn detail_source(&self) -> Option<(GpuImage, u64)> {
        // A viewport's alone: a detail's first cache point is its region's copy.
        if !matches!(self.plan.pipe, Pipe::Viewport { .. }) {
            return None;
        }
        let &op = self.plan.cached.first()?;
        let planned = &self.plan.operations[op];
        let source = match self.plan.tiled {
            Some(_) => Format::Mosaic,
            None => Format::Rgba,
        };
        if planned.output_desc.format != source {
            return None;
        }
        let mut image = self.image(planned.output).clone();
        image.set_desc(planned.output_desc);
        Some((image, planned.key))
    }

    /// The key of operation `id`'s whole-image result at full resolution in an untiled
    /// viewport's plan, and the operation's scratch buffers, which hold it once the plan
    /// is rendered: its full-resolution part's (decision 15), or all its whole-image
    /// passes' where the viewport runs at scale 1, a photo no larger than the bounds. What
    /// a detail binds in place of a round of its own, at 100% the whole of it, below 100%
    /// the full-resolution part alone, so the result is never computed twice (decision
    /// 99). `None` where the plan has no such result, as with
    /// geometry after haze removal or in a tiled viewport.
    pub(crate) fn result_at_full_resolution(&self, id: &str) -> Option<(u64, Vec<wgpu::Buffer>)> {
        let op = self.plan.operations.iter().find(|op| op.id == id)?;
        let key = self.plan.lends(op)?;
        let buffers = op.scratch.iter().map(|&i| self.scratch[i].clone());
        Some((key, buffers.collect()))
    }

    /// Operation `id` and its scratch buffers, in its own order, with what the zoomed
    /// interim takes for each (`PlannedOperation::interim`; decision 99), where an untiled viewport's plan of the ordinary layout
    /// has the operation and its whole-image passes: what a detail's interim frame resamples
    /// while its round runs, once [`Self::holds_whole_image`]. `None` in any other plan, as
    /// a tiled viewport, whose tiles share their scratch.
    pub(crate) fn whole_image_result(
        &self,
        id: &str,
    ) -> Option<(&PlannedOperation, Vec<wgpu::Buffer>)> {
        let at = self.whole_image_at(id)?;
        let op = &self.plan.operations[at];
        let buffers = op.scratch.iter().map(|&i| self.scratch[i].clone());
        Some((op, buffers.collect()))
    }

    /// Whether operation `id`'s scratch holds all its whole-image passes' result of this
    /// plan, as rendered or as the chunks submitted so far settle it, in a plan
    /// [`Self::whole_image_result`] gives buffers of.
    pub(crate) fn holds_whole_image(&self, id: &str) -> bool {
        self.whole_image_at(id).is_some_and(|at| {
            let key = self.plan.operations[at].whole_image.map(|whole| whole.key);
            self.results[at].whole == key
        })
    }

    /// Where operation `id` is in an untiled viewport's plan of the ordinary layout, with
    /// whole-image passes.
    fn whole_image_at(&self, id: &str) -> Option<usize> {
        if !matches!(self.plan.pipe, Pipe::Viewport { .. }) || self.plan.tiled.is_some() {
            return None;
        }
        let at = self.plan.operations.iter().position(|op| op.id == id)?;
        let op = &self.plan.operations[at];
        (op.whole_image.is_some() && op.frozen.is_none()).then_some(at)
    }

    /// Whether what a detail reads of this pipeline holds what its plan gives it already
    /// (decision 99): the source, [`Self::detail_source`], and each whole-image result
    /// [`Self::result_at_full_resolution`] lends. A render of the plan then writes
    /// neither, so the detail may render before it.
    pub(crate) fn lends_current(&self) -> bool {
        let Some(source) = self.detail_source() else {
            return false;
        };
        let held = |key| self.held.first() == Some(&Some(key));
        held(source.1)
            && (self.plan.operations.iter().zip(&self.results)).all(|(op, results)| {
                self.result_at_full_resolution(op.id)
                    .is_none_or(|(key, _)| {
                        [results.whole, results.full_resolution].contains(&Some(key))
                    })
            })
    }

    /// Whether `image`, in the same buffer and of the same description, is its input.
    pub(crate) fn reads(&self, image: &GpuImage) -> bool {
        self.input.buffer() == image.buffer() && self.input.desc() == image.desc()
    }

    /// Its compiled kernels, which another pipeline over the same photo takes, so it
    /// compiles only what they lack.
    pub(crate) fn shared_kernels(&self) -> Kernels {
        self.kernels.clone()
    }

    /// What a render from the newest valid cache point to the end runs, before it is
    /// recorded: from the edit cache's operation where it holds that operation's input,
    /// capturing the edited operation's input into it where it takes it; and those copies.
    fn begin(&self) -> (Submitted, Copies) {
        let keys: Vec<u64> = self.plan.operations.iter().map(|op| op.key).collect();
        let mut first = self.newest_cache_point(&keys);
        // The edited operation: the first whose key changed since the last render.
        let edited = (self.rendered.len() == keys.len())
            .then(|| (keys.iter().zip(&self.rendered)).position(|(a, (b, _))| a != b))
            .flatten();
        let mut restore = None;
        let mut capture = None;
        if let Some(edit) = &self.edit {
            if let Some((op, key)) = edit.held
                && op > first
                && keys[op - 1] == key
            {
                (first, restore) = (op, Some(op));
            }
            if let Some(op) = edited
                && op >= first
                && restore != Some(op)
                && self.plan.edit_cache_takes(op)
            {
                capture = Some(op);
            }
        }
        let runs = self.runs_from(first, true);
        let names = (ran(&runs).into_iter())
            .map(|pass| self.passes[pass].label)
            .collect();
        let froze = (self.plan.operations.iter().zip(&self.results).enumerate())
            .map(|(index, (op, results))| index >= first && results.freezes(op))
            .collect();
        let submitted = Submitted {
            keys,
            first,
            capture,
            runs,
            names,
            froze,
        };
        (submitted, Copies { restore, capture })
    }

    /// Records the units `units[record]` of the compiled passes `run` a render runs, in
    /// order, each a pass or one of its row strips: each operation's input first restored
    /// from the edit cache or captured into it as `copies` asks, before its first pass; the
    /// timestamps, each in the slot of its unit's place in `units`, where `timed` and the
    /// device has them; and `probe`, taking it, right after its operation's last pass.
    /// Whether `probe` was recorded. A range ending inside an operation or a pass, a
    /// chunk's (decision 112), leaves its copies to the first range and its probe to the
    /// last.
    #[expect(
        clippy::too_many_arguments,
        reason = "a render's recording and its range"
    )]
    fn record_passes(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        run: &[usize],
        units: &[Unit],
        record: Range<usize>,
        copies: Copies,
        timed: bool,
        probe: &mut Option<Probe>,
    ) -> bool {
        let mut probed = false;
        let op = |at: usize| self.passes[run[at]].op;
        for slot in record {
            let unit = units[slot];
            let at = unit.at;
            let pass = &self.passes[run[at]];
            if unit.begins() && (at == 0 || op(at - 1) != pass.op) {
                let input = self.image(self.plan.operations[pass.op].input);
                // The image's bytes alone: a drag's step may hold it in a larger buffer
                // than the edit cache's (decision 132).
                let bytes = input.desc().buffer_size();
                let input = input.buffer();
                let edit = self.edit.as_ref().map(|edit| edit.buffer.buffer());
                if let (Some(edit), true) = (edit, copies.restore == Some(pass.op)) {
                    encoder.copy_buffer_to_buffer(edit, 0, input, 0, bytes);
                }
                if let (Some(edit), true) = (edit, copies.capture == Some(pass.op)) {
                    encoder.copy_buffer_to_buffer(input, 0, edit, 0, bytes);
                }
            }
            let timer = self.timer.as_ref().filter(|_| timed);
            let mut compute = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some(pass.label),
                timestamp_writes: timer.map(|timer| timer.writes(slot as u32)),
            });
            compute.set_pipeline(self.kernels.compiled[pass.kernel].pipeline());
            // A pass the plan runs in row strips dispatches once per strip, in the same
            // compute pass; one a live render cuts into strips, one strip a unit.
            let dispatches = match unit.strip {
                None => pass.dispatches.iter().collect(),
                Some(cut) => vec![&pass.strips[cut.index].dispatch],
            };
            for dispatch in dispatches {
                compute.set_bind_group(0, &dispatch.bind_group, &[]);
                compute.dispatch_workgroups(dispatch.workgroups.0, dispatch.workgroups.1, 1);
            }
            drop(compute);
            if unit.ends() && (at + 1 == run.len() || op(at + 1) != pass.op) {
                probed |= self.measure(encoder, pass.op, probe);
                self.record_readouts(encoder, pass.op, false);
            }
        }
        probed
    }

    /// Records `probe`, taking it, where its operation is `op`, the one whose passes were
    /// just recorded; whether it did.
    fn measure(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        op: usize,
        probe: &mut Option<Probe>,
    ) -> bool {
        let Some(probe) = probe.take_if(|probe| probe.op == op) else {
            return false;
        };
        let planned = &self.plan.operations[probe.op];
        (probe.record)(
            encoder,
            self.image(planned.input).buffer(),
            self.image(planned.output).buffer(),
        );
        true
    }

    /// How a sample-only render at operation `op` runs ([`Self::sample`]), reading its
    /// output too with `output`; `None` where the last render did not render the plan as
    /// it is, or `op` lies in a viewport's tiles, which keep no input of theirs. Where the
    /// edit cache holds `op`'s input and a readout of `op` is due, the readout's pass binds
    /// it, given back to `op`'s input only where `op`'s whole-image passes run
    /// (decision 139).
    fn sampling(&self, op: usize, output: bool) -> Option<Sampling> {
        let keys: Vec<u64> = self.plan.operations.iter().map(|op| op.key).collect();
        let tiled = (self.plan.tiled.as_ref()).is_some_and(|tiles| tiles.contains(&op));
        if !self.rendered() || op >= keys.len() || tiled {
            return None;
        }
        let held = self.edit.as_ref().and_then(|edit| edit.held);
        if !output && held.is_some_and(|(at, key)| at == op && keys[op - 1] == key) {
            if self.readouts_due(op) {
                let copies = Copies {
                    restore: Some(op),
                    capture: None,
                };
                return Some(Sampling::Passes { first: op, copies });
            }
            return Some(Sampling::EditCache);
        }
        let mut first = (self.plan.cached.iter())
            .zip(&self.held)
            .filter(|&(&cached, held)| cached < op && *held == Some(keys[cached]))
            .map(|(&cached, _)| cached + 1)
            .max()
            .unwrap_or(0);
        let mut restore = None;
        if let Some((at, key)) = held
            && at > first
            && at <= op
            && keys[at - 1] == key
        {
            (first, restore) = (at, Some(at));
        }
        let capture = (restore != Some(op) && self.plan.edit_cache_takes(op)).then_some(op);
        Some(Sampling::Passes {
            first,
            copies: Copies { restore, capture },
        })
    }

    /// A sample-only render (decision 79; `docs/pickers.md`, When it runs): what a
    /// tool's colour picker reads at operation `op` when its area moves with no edit,
    /// with no frame. Where the edit cache holds `op`'s input and only that is read,
    /// `record` is given the edit cache, with no pass. Otherwise the render runs from the
    /// newest cache point before `op`, or from the edit cache where it holds the input of
    /// `op` or of an operation before it, up to `op`, and through `op`'s own passes with
    /// `output`; it captures `op`'s input into the edit cache where the edit cache takes
    /// it, making `op` the edited instance, as the first render after a change to it does;
    /// then `record` is given `op`'s input and, with `output`, its output. Without
    /// `output`, `op`'s due readouts are counted with none of its own passes but its
    /// whole-image passes where its scratch no longer holds their result, from the edit
    /// cache where it holds `op`'s input, bound as their input, or given back to `op`'s
    /// input where those whole-image passes run, `record` then given the edit cache or the
    /// input: a moved place's reading (decision 139). One submission, through the submit
    /// gate, not waited for. Whether it ran: not where the last render did not render the
    /// plan as it is, or `op` lies in a viewport's tiles.
    pub(crate) fn sample(
        &mut self,
        gpu: &GpuContext,
        op: usize,
        output: bool,
        record: impl FnOnce(&mut wgpu::CommandEncoder, &wgpu::Buffer, Option<&wgpu::Buffer>),
    ) -> bool {
        let Some(sampling) = self.sampling(op, output) else {
            return false;
        };
        // Its readouts read its input and its whole-image results, never its output.
        let counts = !output && self.readouts_due(op);
        let id = self.plan.operations[op].id;
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let Sampling::Passes { first, copies } = sampling else {
            let edit = self.edit.as_ref().map(|edit| edit.buffer.buffer());
            record(&mut encoder, edit.expect("an edit cache"), None);
            gpu.submit([encoder.finish()]);
            tracing::trace!(target: "perf", "sampled {id}'s input from the edit cache");
            return true;
        };
        let keys: Vec<u64> = self.plan.operations.iter().map(|op| op.key).collect();
        let whole_image = |pass: &CompiledPass| {
            let whole = self.plan.operations[pass.op].whole_image;
            pass.index < whole.map_or(0, |whole| whole.passes)
        };
        // The passes before `op`, and its own where its output is read, or its whole-image
        // ones where its readouts are counted.
        let runs: Vec<bool> = (self.runs_from(first, false).into_iter())
            .zip(&self.passes)
            .map(|(runs, pass)| {
                let own = output || (counts && whole_image(pass));
                runs && (pass.op < op || (own && pass.op == op))
            })
            .collect();
        let planned = &self.plan.operations[op];
        let input = self.image(planned.input);
        let bytes = input.desc().buffer_size();
        let input = input.buffer();
        // Where only its readouts and its whole-image passes read it: given back here,
        // before any pass of `op`, where those passes run, else bound by the readouts.
        let restored = !output && copies.restore == Some(op);
        let own = (runs.iter().zip(&self.passes)).any(|(&runs, pass)| runs && pass.op == op);
        let edit = self.edit.as_ref().map(|edit| edit.buffer.buffer());
        let from_edit = restored && !own;
        if let (Some(edit), true) = (edit, restored && own) {
            encoder.copy_buffer_to_buffer(edit, 0, input, 0, bytes);
        }
        let copies = Copies {
            restore: copies.restore.filter(|_| !restored),
            capture: copies.capture.filter(|_| output),
        };
        let run = ran(&runs);
        let units = Unit::whole(run.len());
        let passes = 0..run.len();
        self.record_passes(&mut encoder, &run, &units, passes, copies, false, &mut None);
        let mut ops: Vec<usize> = run.iter().map(|&pass| self.passes[pass].op).collect();
        if counts && !ops.contains(&op) {
            // No pass of `op` ran to record them after.
            self.record_readouts(&mut encoder, op, from_edit);
            ops.push(op);
        }
        if !output && let (Some(edit), Some(_)) = (edit, sampling.capture()) {
            encoder.copy_buffer_to_buffer(input, 0, edit, 0, bytes);
        }
        let read = if from_edit {
            edit.expect("an edit cache")
        } else {
            input
        };
        record(
            &mut encoder,
            read,
            output.then(|| self.image(planned.output).buffer()),
        );
        gpu.submit([encoder.finish()]);
        self.readouts_recorded(|op| ops.contains(&op));
        #[cfg(test)]
        {
            self.sampled_own = run
                .iter()
                .filter(|&&pass| self.passes[pass].op == op)
                .count();
        }
        // Only what it ran is taken as it leaves it; the cache points after the last
        // operation it ran hold what they held, which no key change has touched.
        let end = if output { op + 1 } else { op };
        for (held, &cached) in self.held.iter_mut().zip(&self.plan.cached) {
            if (first..end).contains(&cached) {
                *held = Some(keys[cached]);
            }
        }
        if let (Some(edit), Some(at)) = (&mut self.edit, sampling.capture()) {
            edit.held = Some((at, keys[at - 1]));
        }
        // `op`'s whole-image results, held or computed, where its readouts were counted.
        let ran = (self.results.iter_mut().zip(&self.plan.operations))
            .take(if counts { op + 1 } else { end })
            .skip(first);
        for (result, planned) in ran {
            *result = Results::of(planned);
        }
        let from = self
            .plan
            .operations
            .get(first)
            .map_or("", |planned| planned.id);
        let passes = count(run.len(), "pass", "passes");
        tracing::trace!(target: "perf", "sampled {id} after {passes} from {from}");
        true
    }

    /// The operation a render begins at: the one after the newest cache point still
    /// holding what the render would write there, given each operation's `keys`.
    fn newest_cache_point(&self, keys: &[u64]) -> usize {
        self.plan
            .cached
            .iter()
            .zip(&self.held)
            .filter(|&(&op, held)| *held == Some(keys[op]))
            .map(|(&op, _)| op + 1)
            .max()
            .unwrap_or(0)
    }

    /// Whether a render from operation `first` runs each compiled pass: every one from
    /// `first` on, but an operation's whole-image passes while its scratch holds their
    /// result (decision 15), or their full-resolution part while it holds that part's
    /// (decision 15), and where `freezing`, its frozen passes while it holds the results
    /// of its plan's frozen key, which only a plan of the frozen layout gives (decision
    /// 176).
    fn runs_from(&self, first: usize, freezing: bool) -> Vec<bool> {
        self.passes
            .iter()
            .map(|pass| {
                let op = &self.plan.operations[pass.op];
                let results = &self.results[pass.op];
                let frozen =
                    freezing && op.passes[pass.index].frozen_in_drag && results.freezes(op);
                pass.op >= first && !results.skip(op.whole_image, pass.index) && !frozen
            })
            .collect()
    }

    /// [`Self::render`] in parts, for a job that submits them one a step: each dispatch of
    /// each pass the render runs is a part, a pass whole or one of its row strips (decision
    /// 14), so a render planned in strips of a size takes steps of that size, but for the
    /// passes that take no strips. The parts run in the order one submission records them,
    /// so they compute what it does. Before the first dispatch that binds a work or scratch
    /// buffer the pipeline made and no render has used, a part clears its first bytes
    /// ([`Part::Touch`]); a buffer no render has used holds zeros, as wgpu clears it, so
    /// the clear changes nothing. Untimed, and only for a pipe with no edit cache, an
    /// export's.
    pub(crate) fn parts(&mut self) -> Parts {
        assert!(self.edit.is_none(), "a render in parts keeps no edit cache");
        let keys: Vec<u64> = self.plan.operations.iter().map(|op| op.key).collect();
        let first = self.newest_cache_point(&keys);
        let runs = self.runs_from(first, false);
        let run = || {
            self.passes
                .iter()
                .enumerate()
                .zip(&runs)
                .filter(|(_, r)| **r)
        };
        let mut unused = std::mem::take(&mut self.unused);
        let mut order = Vec::new();
        for ((index, pass), _) in run() {
            let op = &self.plan.operations[pass.op];
            let work = |buffer: Buffer| match buffer {
                Buffer::Work(index) => Some(Touched::Work(index)),
                Buffer::Input => None,
            };
            let bindings = &op.passes[pass.index].bindings;
            for binding in bindings {
                let touched = match binding.resource {
                    Resource::Input => work(op.input),
                    Resource::Output => work(op.output),
                    Resource::Scratch(i) => Some(Touched::Scratch(op.scratch[i])),
                    _ => None,
                };
                let flag = match touched {
                    Some(Touched::Work(i)) => unused.work.get_mut(i),
                    Some(Touched::Scratch(i)) => unused.scratch.get_mut(i),
                    None => None,
                };
                if let (Some(touched), Some(flag)) = (touched, flag)
                    && std::mem::take(flag)
                {
                    order.push(Part::Touch(touched));
                }
            }
            order.extend((0..pass.dispatches.len()).map(|d| Part::Dispatch(index, d)));
        }
        let names = run().map(|((_, pass), _)| pass.label).collect();
        let froze = vec![false; keys.len()];
        let submitted = Submitted {
            keys,
            first,
            capture: None,
            runs,
            names,
            froze,
        };
        let parts = Parts { submitted, order };
        if parts.order.is_empty() {
            self.settle(&parts.submitted);
        }
        parts
    }

    /// Submits the part `part` of `parts`, one dispatch or one touch in a submission of its
    /// own, without waiting for the GPU. After the last, the cache points and the
    /// scratch's results are taken as the parts leave them, as a render's last chunk
    /// leaves them ([`Self::submit_chunk`]).
    pub(crate) fn submit_part(&mut self, gpu: &GpuContext, parts: &Parts, part: usize) {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let label = match parts.order[part] {
            Part::Dispatch(index, dispatch) => {
                let pass = &self.passes[index];
                let dispatch = &pass.dispatches[dispatch];
                let mut compute = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some(pass.label),
                    timestamp_writes: None,
                });
                compute.set_pipeline(self.kernels.compiled[pass.kernel].pipeline());
                compute.set_bind_group(0, &dispatch.bind_group, &[]);
                compute.dispatch_workgroups(dispatch.workgroups.0, dispatch.workgroups.1, 1);
                pass.label
            }
            Part::Touch(touched) => {
                let (buffer, label) = match touched {
                    Touched::Work(index) => (self.work[index].buffer(), "touch work"),
                    Touched::Scratch(index) => (&self.scratch[index], "touch scratch"),
                };
                // A word at least, as a clear's size is a multiple of 4.
                let bytes = (buffer.size() / 4 * 4).min(TOUCH);
                encoder.clear_buffer(buffer, 0, Some(bytes));
                label
            }
        };
        gpu.submit([encoder.finish()]);
        tracing::trace!(target: "perf", "submitted part {} of {}: {label}", part + 1, parts.len());
        if part + 1 == parts.len() {
            self.settle(&parts.submitted);
        }
    }

    /// Takes the cache points, the edit cache and the scratch's results as `submitted`
    /// leaves them.
    fn settle(&mut self, submitted: &Submitted) {
        let passes = submitted.runs.iter().filter(|&&runs| runs).count();
        self.settle_chunk(submitted, 0..passes, false);
    }

    /// Takes the cache points, the edit cache and the scratch's results as the chunk of
    /// `submitted` that runs the passes `passes`, a range over those it runs, leaves them
    /// (decision 112), the pass at its end begun where it ends `inside` it, between its
    /// row strips: what the chunk finishes, from `first` on for the first chunk, as
    /// written, the operations it runs no pass of among them; an operation it begins and a
    /// later chunk finishes as holding nothing, until then; the edit cache once the chunk
    /// has its capture. The last chunk takes the render as rendered.
    fn settle_chunk(&mut self, submitted: &Submitted, passes: Range<usize>, inside: bool) {
        let Submitted {
            keys,
            first,
            capture,
            runs,
            froze,
            ..
        } = submitted;
        let run = ran(runs);
        let op = |at: usize| self.passes[run[at]].op;
        let last = passes.end == run.len();
        // The operations finished before the chunk's pass `at`.
        let finished = |at: usize| if at == run.len() { keys.len() } else { op(at) };
        let from = if passes.start == 0 {
            *first
        } else {
            finished(passes.start)
        };
        let to = finished(passes.end);
        let begun = (!last && (inside || (passes.end > 0 && op(passes.end - 1) == op(passes.end))))
            .then(|| op(passes.end));
        // The capture's copy comes before its operation's first pass.
        let captured = capture.filter(|&at| {
            let begins = run.iter().position(|&pass| self.passes[pass].op == at);
            begins.map_or(last, |begins| passes.contains(&begins))
        });
        // An image made from a frozen result is a frozen step's, whose keys the ordinary
        // layout's plan may share (decision 176): no cache point holds it, and no
        // operation at or after the first that froze keeps its whole-image key.
        let frozen = froze.iter().position(|&froze| froze);
        let exact = |op: usize| frozen.is_none_or(|frozen| op < frozen);
        for (held, &op) in self.held.iter_mut().zip(&self.plan.cached) {
            if (from..to).contains(&op) {
                *held = exact(op).then_some(keys[op]);
            } else if begun == Some(op) {
                *held = None;
            }
        }
        if let (Some(edit), Some(op)) = (&mut self.edit, captured) {
            edit.held = exact(op - 1).then_some((op, keys[op - 1]));
        }
        // What ran, or was skipped because the scratch held it already, or frozen.
        let operations = self.results.iter_mut().zip(&self.plan.operations);
        for (index, (result, op)) in operations.enumerate() {
            if (from..to).contains(&index) {
                *result = if exact(index) {
                    Results::of(op)
                } else {
                    Results::frozen(op)
                };
            } else if begun == Some(index) {
                *result = Results::default();
            }
        }
        if last {
            self.rendered = self.layout();
            self.unused = Unused::default();
        }
    }

    /// The perf domain's lines for a render from operation `first` that ran the passes
    /// `runs` marks, `names`, in `timings`, submitted as `chunked` says (decision 112):
    /// its chunks where more than one, with the longest's GPU time, and the passes it cut
    /// into row strips.
    fn log_render(
        &self,
        first: usize,
        runs: &[bool],
        names: &[&str],
        timings: &Timings,
        chunked: &Chunked,
    ) {
        let from = self
            .plan
            .operations
            .get(first)
            .map_or(String::new(), |op| format!(" from {}", op.id));
        // The operations whose whole-image results it kept rather than ran.
        let mut kept: Vec<String> = self
            .passes
            .iter()
            .zip(runs)
            .filter(|&(pass, &runs)| pass.op >= first && !runs)
            .map(|(pass, _)| self.plan.operations[pass.op].id.to_owned())
            .collect();
        kept.dedup();
        let gpu_ms: f64 = timings.passes.iter().map(|(_, ms)| ms).sum();
        let mut rendered = format!(
            "rendered {}{from} in {:.1} ms{}",
            count(names.len(), "pass", "passes"),
            timings.wall_ms,
            if gpu_ms.is_nan() {
                String::new()
            } else {
                format!(", GPU: {gpu_ms:.1} ms")
            }
        );
        let Chunked {
            chunks,
            longest,
            cut,
            strips,
        } = *chunked;
        if chunks > 1 {
            rendered.push_str(&format!(", {}", count(chunks, "chunk", "chunks")));
            if !longest.is_nan() {
                rendered.push_str(&format!(", longest {longest:.1} ms"));
            }
        }
        if cut > 0 {
            let passes = count(cut, "pass", "passes");
            rendered.push_str(&format!(", {passes} in {strips} strips"));
        }
        // Named when they fit the line (decision 44), otherwise counted, and named at
        // trace level.
        let named = format!(", kept: {}", kept.join(", "));
        let fits = rendered.chars().count() + named.chars().count() <= MESSAGE;
        match (kept.len(), fits) {
            (0, _) => {}
            (_, true) => rendered.push_str(&named),
            (n, false) => rendered.push_str(&format!(", kept: {}", count(n, "op", "ops"))),
        }
        // The zoomed view's detail named, beside the fitted viewport's render.
        if let Pipe::Detail { .. } = self.plan.pipe {
            rendered.insert_str(0, "detail: ");
        }
        // An export's tiles at trace level, since the export sums them up.
        if matches!(self.plan.pipe, Pipe::Tile { .. }) {
            tracing::trace!(target: "perf", "{rendered}");
        } else {
            tracing::debug!(target: "perf", "{rendered}");
        }
        if !kept.is_empty() && !fits {
            for line in pack("kept:", &kept) {
                tracing::trace!(target: "perf", "{line}");
            }
        }
        if !gpu_ms.is_nan() && tracing::enabled!(target: "perf", tracing::Level::TRACE) {
            let operations: Vec<&str> = self
                .passes
                .iter()
                .zip(runs)
                .filter(|&(_, &runs)| runs)
                .map(|(pass, _)| self.plan.operations[pass.op].id)
                .collect();
            for line in pass_lines(&timings.passes, &operations) {
                tracing::trace!(target: "perf", "{line}");
            }
        }
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// The GPU memory its buffers take as made: its input, working and scratch buffers and
    /// edit cache. A plan taken in place may use less of them than they hold
    /// ([`Self::accepts`]), so this is at least its plan's [`Plan::bytes`].
    pub(crate) fn bytes(&self) -> u64 {
        let work = self.work.iter().map(|image| image.buffer().size());
        let edit = self.edit.iter().map(|edit| edit.buffer.buffer().size());
        let scratch = self.scratch.iter().map(wgpu::Buffer::size);
        work.chain(edit).chain(scratch).sum::<u64>() + self.input.buffer().size()
    }

    /// What a detail made as this pipeline takes of its own where it takes `plan` in place,
    /// counted as [`detail_bytes`] counts a plan: its buffers as made but its input, and
    /// the pair of display buffers at `plan`'s output size, which the renderer makes anew.
    pub(crate) fn detail_bytes_made(&self, plan: &Plan) -> u64 {
        let (_, output) = plan.output();
        self.bytes() - self.input.buffer().size() + 2 * output.buffer_size()
    }

    /// How many kernel entry points the pipeline has compiled, those kept from the plans
    /// before it over the same input included.
    pub fn kernels(&self) -> usize {
        self.kernels.compiled.len()
    }

    /// For a test: how many kernel entry points it compiled as it was built, those it was
    /// given apart.
    #[cfg(test)]
    pub(crate) fn compiled(&self) -> usize {
        self.compiled
    }

    /// Runs a derivative entry point of the plan's last operation, `<kernel>_backward` or
    /// `<kernel>_forward_diff`, over the image its output pass writes, the pass that binds
    /// [`Resource::Output`], with that pass's bindings but its output, and
    /// `derivative_in` and `derivative_out` at bindings 8 and 9, over the scratch buffers
    /// the last render left: an operation's derivatives are those of the pass that writes
    /// its output (decision 15). Waits for the GPU. An error for an empty plan, an
    /// operation with no output pass, or an output pass in row strips.
    pub async fn derivative(
        &mut self,
        gpu: &GpuContext,
        derivative: Derivative,
        derivative_in: &GpuImage,
        derivative_out: &GpuImage,
    ) -> Result<(), ComputeError> {
        let refuse = |operation, reason| ComputeError::Derivative { operation, reason };
        let index = self
            .plan
            .operations
            .len()
            .checked_sub(1)
            .ok_or(refuse("the plan", "it runs no operation"))?;
        let op = &self.plan.operations[index];
        let position = op
            .passes
            .iter()
            .rposition(|pass| {
                pass.bindings
                    .iter()
                    .any(|binding| binding.resource == Resource::Output)
            })
            .ok_or(refuse(op.id, "no pass writes its output"))?;
        let pass = &op.passes[position];
        let [dispatch] = op.dispatches[position][..] else {
            return Err(refuse(op.id, "its output pass runs in row strips"));
        };
        let suffix = match derivative {
            Derivative::Backward => "backward",
            Derivative::ForwardDiff => "forward_diff",
        };
        let entry_point = format!("{}_{suffix}", op.kernel.name);
        let kernel = self
            .kernels
            .get(gpu, op.kernel, &entry_point, op.id)
            .await?;
        let kernel = &self.kernels.compiled[kernel];
        let compiled = self
            .passes
            .iter()
            .filter(|compiled| compiled.op == index)
            .nth(position)
            .expect("a compiled pass per pass");
        let uniform = gpu
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(op.id),
                contents: &uniform_block(op, position, &dispatch),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let input = match op.input {
            Buffer::Input => &self.input,
            Buffer::Work(index) => &self.work[index],
        };
        let mut entries: Vec<wgpu::BindGroupEntry> = pass
            .bindings
            .iter()
            .filter_map(|binding| {
                let resource = match binding.resource {
                    Resource::Input => input.buffer().as_entire_binding(),
                    Resource::Output => return None,
                    Resource::Uniforms => uniform.as_entire_binding(),
                    Resource::Table(i) => compiled.tables[i].as_entire_binding(),
                    Resource::Scratch(i) => self.scratch[op.scratch[i]].as_entire_binding(),
                    // The derivative entry points read what the forward render left; no
                    // pass among an operation's binds a readout's counts or places.
                    Resource::FullResolution | Resource::Readout | Resource::ReadoutPlaces => {
                        return None;
                    }
                };
                Some(wgpu::BindGroupEntry {
                    binding: binding.binding,
                    resource,
                })
            })
            .collect();
        for (binding, image) in [
            (DERIVATIVE_IN_BINDING, derivative_in),
            (DERIVATIVE_OUT_BINDING, derivative_out),
        ] {
            entries.push(wgpu::BindGroupEntry {
                binding,
                resource: image.buffer().as_entire_binding(),
            });
        }
        let bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(op.id),
            layout: &kernel.pipeline().get_bind_group_layout(0),
            entries: &entries,
        });
        let (x, y) = workgroups(op, pass, &dispatch);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        {
            let mut compute = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some(op.id),
                timestamp_writes: None,
            });
            compute.set_pipeline(kernel.pipeline());
            compute.set_bind_group(0, &bind_group, &[]);
            compute.dispatch_workgroups(x, y, 1);
        }
        gpu.submit([encoder.finish()]);
        gpu.wait()
    }

    /// The result of the last render, described as the plan's last operation made it: a
    /// working buffer is shared, and its own description is its first image's.
    pub fn output(&self) -> GpuImage {
        let (buffer, desc) = self.plan.output();
        let mut image = match buffer {
            Buffer::Input => self.input.clone(),
            Buffer::Work(index) => self.work[index].clone(),
        };
        image.set_desc(desc);
        image
    }
}

#[cfg(test)]
mod tests;
