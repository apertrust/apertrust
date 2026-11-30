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
//! resources that run it. Four pipes so far: export, the whole image at full
//! resolution; an export at a size, resampled as darktable resamples it (decision 56);
//! the viewport, whose raw stage and demosaic run at full resolution and whose later
//! operations run at the viewport's size (decision 12); and a tile of an export
//! (decision 13). One dispatch per pass, or one per row strip when an image it
//! binds is larger than the GPU binds at once (decision 14). A render restarts from the
//! newest cache point a change leaves valid (decision 12), in the viewport skipping the
//! whole-image passes whose result their scratch still holds (decision 15), and a
//! pipeline rebuilt over the same input keeps its compiled kernels and the cache points
//! and whole-image results that still hold (decision 28).

mod builder;
mod plan;
mod regions;
mod still;

pub(crate) use builder::bound_scratch;
use builder::{AtSize, Planning, build, resample_place};
#[cfg(test)]
use builder::{full_resolution_part, row_bytes};
use plan::resolve;
pub(crate) use plan::{AsRegion, from_source, geometries, plan_as};
pub use plan::{
    BUDGET, Buffer, Dispatch, FINALSCALE, FullResolutionPart, Instance, Limits, Map, Pipe, Plan,
    PlanError, PlannedOperation, Resample, WholeImage, Window, detail_instances, extent, plan,
};
#[cfg(test)]
use regions::ViewportTile;
use regions::{
    Regions, Staged, Tiling, detail_scale, detail_tiles, footprints, regions, viewport_split,
    viewport_tiles, within,
};
pub(crate) use regions::{
    SMALLEST_TILE, at_scale, detail_bytes, fit, fit_scale, fitted_beside, reads_the_whole_image,
    runs, split, takes_a_first_round,
};
#[cfg(test)]
pub(crate) use still::{EDITING_QUIET, TEST_BAND_BYTES};
pub(crate) use still::{LastChange, Sources, Still, StillError};

use std::collections::{HashMap, VecDeque};
use std::num::NonZeroU64;
use std::ops::Range;
use std::time::Instant;

use apertrust_plugin::{
    Format, ImageDesc, Kernel, Kind, ParamValues, Pass, PassHeader, Resource, Schema, Value,
};
use wgpu::util::DeviceExt;

use crate::compute::{
    ComputeError, DERIVATIVE_IN_BINDING, DERIVATIVE_OUT_BINDING, Done, GpuImage, GpuTimer,
    ImageKernel, Timings, WORKGROUP,
};
use crate::gpu::GpuContext;

/// Generated from `slang/downscale.slang`: the viewport pipe's downscale, a box filter.
pub const DOWNSCALE: Kernel = Kernel {
    name: "downscale",
    wgsl: include_str!("../generated/downscale.wgsl"),
    derivatives: false,
};

/// Generated from `slang/region.slang`: a tile's input, copied out of the whole image.
pub const REGION: Kernel = Kernel {
    name: "region",
    wgsl: include_str!("../generated/region.wgsl"),
    derivatives: false,
};

/// Generated from `slang/resample.slang`: an export's resample to its size, darktable's
/// lanczos3 (decision 56; [`crate::resample`]).
pub const RESAMPLE: Kernel = Kernel {
    name: "resample",
    wgsl: include_str!("../generated/resample.wgsl"),
    derivatives: false,
};

/// The engine's own kernels, besides the operations': the pipeline's, the scopes', which
/// count each viewport frame after it ([`crate::scopes`]), the colour pickers'
/// reduction ([`crate::picker`]) and the raw's histogram ([`crate::raw_histogram`]).
pub const KERNELS: &[Kernel] = &[
    DOWNSCALE,
    REGION,
    RESAMPLE,
    crate::scopes::KERNEL,
    crate::picker::KERNEL,
    crate::raw_histogram::KERNEL,
];

/// Logs, under `-d memory`, a viewport whose buffers come to more than the budget with
/// the whole-image scratch its operations keep at full resolution (decision 15): the
/// viewport's tiling is decided by demosaic's full-resolution image alone, so that
/// scratch, 40 bytes a pixel of the full resolution for haze removal, is held beside it,
/// counted in the plan's bytes, as an export holds its rounds' (decision 15).
fn log_full_resolution(plan: &Plan, limits: &Limits) {
    let full: Vec<&PlannedOperation> = plan
        .operations
        .iter()
        .filter(|op| op.full_resolution.is_some())
        .collect();
    let held: u64 = full
        .iter()
        .flat_map(|op| &op.scratch)
        .map(|&index| plan.scratch[index])
        .sum();
    if held > 0 && plan.bytes() > limits.budget {
        let ids: Vec<&str> = full.iter().map(|op| op.id).collect();
        tracing::debug!(
            target: "memory",
            "viewport: {:.0} MiB of buffers, {:.0} MiB of them whole-image scratch at full resolution for {}, over the {:.0} MiB budget",
            mebibytes(plan.bytes()),
            mebibytes(held),
            ids.join(", "),
            mebibytes(limits.budget)
        );
    }
}

/// Logs a plan: what it renders, at debug level, or at trace for an export's tile, whose
/// tiles the export sums up; then `lines`, each operation's, at trace.
fn log(plan: &Plan, lines: &[String]) {
    let pipe = match plan.pipe {
        Pipe::Export => "export".to_owned(),
        Pipe::Resampled(Resample {
            output: [width, height],
            ..
        }) => format!("export at {width}×{height}"),
        Pipe::Viewport { .. } => "viewport".to_owned(),
        Pipe::Tile {
            region: [x, y, width, height],
            ..
        } => format!("tile {width}×{height} at {x},{y}"),
        Pipe::Detail {
            region: [x, y, width, height],
            scale,
        } => format!("detail {width}×{height} at {x},{y}, scale {scale}"),
    };
    // A viewport's tiles run their operations once a tile.
    let mut ids: Vec<&str> = plan.operations.iter().map(|op| op.id).collect();
    ids.sort_unstable();
    ids.dedup();
    let passes = plan.operations.iter().map(|op| op.passes.len()).sum();
    let (_, output) = plan.output();
    let summary = format!(
        "plan: {pipe}, {}, {}, {output}",
        count(ids.len(), "op", "ops"),
        count(passes, "pass", "passes")
    );
    if matches!(plan.pipe, Pipe::Tile { .. }) {
        tracing::trace!(target: "pipe", "{summary}");
    } else {
        tracing::debug!(target: "pipe", "{summary}");
    }
    for line in lines {
        tracing::trace!(target: "pipe", "{line}");
    }
}

/// The characters a log line's message takes after its time and domain, so the line
/// fits `apertrust_base::log`'s 100 columns.
const MESSAGE: usize = 80;

/// `items` after `head`, comma-separated, in as many lines of at most [`MESSAGE`]
/// characters as they need, each starting with `head`.
fn pack(head: &str, items: &[String]) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for item in items {
        if !line.is_empty() && line.chars().count() + 2 + item.chars().count() > MESSAGE {
            lines.push(std::mem::take(&mut line));
        }
        if line.is_empty() {
            line = format!("{head} {item}");
        } else {
            line.push_str(", ");
            line.push_str(item);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// "1 pass", "3 passes".
fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The compiled passes a render runs, by their indices, in order, given whether each runs.
fn ran(runs: &[bool]) -> Vec<usize> {
    (runs.iter().enumerate())
        .filter_map(|(pass, &runs)| runs.then_some(pass))
        .collect()
}

/// The perf domain's detail for a render: each pass's GPU time, `passes` in dispatch
/// order beside the operation each belongs to, `operations`. A pass named after an entry
/// point of its operation's kernel is named after the operation too, `pass demosaic
/// rcd_step_1: 2.1 ms`, so the lines add up by operation as darktable's `-d perf` lists
/// its modules; a pass that runs once a viewport tile is added up, `(20×)`.
fn pass_lines(passes: &[(&str, f64)], operations: &[&str]) -> Vec<String> {
    let mut totals: Vec<(&str, &str, f64, usize)> = Vec::new();
    for (&(name, ms), &operation) in passes.iter().zip(operations) {
        match totals
            .iter_mut()
            .find(|(op, pass, ..)| (*op, *pass) == (operation, name))
        {
            Some((.., total, runs)) => {
                *total += ms;
                *runs += 1;
            }
            None => totals.push((operation, name, ms, 1)),
        }
    }
    totals
        .into_iter()
        .map(|(operation, name, ms, runs)| {
            let pass = if name == operation {
                name.to_owned()
            } else {
                format!("{operation} {name}")
            };
            match runs {
                1 => format!("pass {pass}: {ms:.1} ms"),
                _ => format!("pass {pass}: {ms:.1} ms ({runs}×)"),
            }
        })
        .collect()
}

/// Parameter values as `name value` pairs, choices by name.
fn describe(schema: &Schema, values: &ParamValues) -> Vec<String> {
    schema
        .params
        .iter()
        .filter_map(|param| {
            let value = values.get(param.name)?;
            Some(match (param.kind, value) {
                (Kind::Choice { choices, .. }, Value::Choice(index)) => {
                    format!(
                        "{} {}",
                        param.name,
                        choices.get(index as usize).unwrap_or(&"?")
                    )
                }
                (_, value) => format!("{} {value}", param.name),
            })
        })
        .collect()
}

/// The size of the buffer made for a scratch buffer of `bytes`: at least a word, since
/// an empty buffer cannot be bound.
pub(crate) fn scratch_size(bytes: u64) -> u64 {
    bytes.max(4)
}

/// A scratch buffer of `bytes`, as a pipeline makes one, or a detail for the whole-image
/// results it holds (decision 99).
pub(crate) fn scratch_buffer(gpu: &GpuContext, bytes: u64) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("scratch"),
        size: scratch_size(bytes),
        // A render in parts touches it with a clear.
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Mebibytes, for the memory domain.
pub(crate) fn mebibytes(bytes: u64) -> f64 {
    bytes as f64 / (1 << 20) as f64
}

/// The uniform block of a dispatch of its operation's pass `index`: the header for its
/// operation's region of its stage and scale, or, for a pass of its full-resolution part,
/// for the whole image at scale 1 it runs over (decision 15), its rows and the windows it
/// binds, then the pass's parameters.
fn uniform_block(op: &PlannedOperation, index: usize, dispatch: &Dispatch) -> Vec<u8> {
    let pass = &op.passes[index];
    let [width, _] = pass
        .size
        .unwrap_or([op.output_desc.width, op.output_desc.height]);
    let at_full_resolution = op
        .whole_image
        .and_then(|whole| whole.full_resolution)
        .is_some_and(|part| index < part.passes);
    let (origin, scale) = if at_full_resolution {
        ([0, 0], 1.0)
    } else {
        (op.origin, op.scale)
    };
    let header = PassHeader {
        origin: [origin[0], origin[1] + dispatch.rows[0]],
        full_width: op.extent[0],
        full_height: op.extent[1],
        scale,
        input_base: Window::base(dispatch.input),
        output_base: Window::base(dispatch.output),
        ..PassHeader::whole(width, dispatch.rows[1])
    };
    header.uniform_block(&pass.params)
}

/// Workgroups covering a dispatch of a pass: one invocation per pixel of the pass's
/// width and the dispatch's rows.
fn workgroups(op: &PlannedOperation, pass: &Pass, dispatch: &Dispatch) -> (u32, u32) {
    let [width, _] = pass
        .size
        .unwrap_or([op.output_desc.width, op.output_desc.height]);
    (
        width.div_ceil(WORKGROUP),
        dispatch.rows[1].div_ceil(WORKGROUP),
    )
}

/// A buffer bound whole, or the window of it a dispatch binds.
fn bound(buffer: &wgpu::Buffer, window: Option<Window>) -> wgpu::BindingResource<'_> {
    match window {
        Some(window) => wgpu::BindingResource::Buffer(wgpu::BufferBinding {
            buffer,
            offset: window.offset,
            size: NonZeroU64::new(window.size),
        }),
        None => buffer.as_entire_binding(),
    }
}

/// The resources a dispatch binds besides its own uniforms.
struct Resources<'a> {
    input: &'a wgpu::Buffer,
    output: &'a wgpu::Buffer,
    /// The viewport's full-resolution image, for an operation that binds it (decision
    /// 15).
    full_resolution: Option<&'a wgpu::Buffer>,
    tables: &'a [wgpu::Buffer],
    /// The operation's scratch buffers, in its own order.
    scratch: Vec<&'a wgpu::Buffer>,
}

/// The bind group of one dispatch of a pass: exactly the resources the pass lists, its
/// images whole or the dispatch's windows of them.
fn bind_group(
    gpu: &GpuContext,
    kernel: &ImageKernel,
    label: &str,
    pass: &Pass,
    dispatch: &Dispatch,
    uniform: &wgpu::Buffer,
    resources: &Resources,
) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry> = pass
        .bindings
        .iter()
        .map(|binding| wgpu::BindGroupEntry {
            binding: binding.binding,
            resource: match binding.resource {
                Resource::Input => bound(resources.input, dispatch.input),
                Resource::Output => bound(resources.output, dispatch.output),
                Resource::Uniforms => uniform.as_entire_binding(),
                Resource::Table(index) => resources.tables[index].as_entire_binding(),
                Resource::Scratch(index) => resources.scratch[index].as_entire_binding(),
                Resource::FullResolution => resources
                    .full_resolution
                    .expect("planned with the full-resolution image")
                    .as_entire_binding(),
            },
        })
        .collect();
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout: &kernel.pipeline().get_bind_group_layout(0),
        entries: &entries,
    })
}

/// The kernels a pipeline has compiled, one per kernel and entry point however many
/// passes run it, kept across every rebuild over the same input (decision 28): an
/// operation that joins the plan compiles once for the photo, and again never. The
/// session keeps them across photos too, a pipeline taking them as it is built
/// ([`Pipeline::with_kernels`]) and giving them back as it goes ([`Pipeline::into_kernels`]),
/// and compiles a plan's before its raw arrives ([`compile`]), as a photo opens in stages
/// (decision 77).
#[derive(Default, Clone)]
pub(crate) struct Kernels {
    compiled: Vec<ImageKernel>,
    /// Where each kernel's entry point is in `compiled`, by kernel name and entry point.
    index: HashMap<(&'static str, String), usize>,
    /// Each kernel's WGSL by its name, to check that a name means one kernel.
    #[cfg(debug_assertions)]
    sources: HashMap<&'static str, &'static str>,
}

impl Kernels {
    /// Where `kernel`'s `entry_point` is in `compiled`, compiled now if it is not yet.
    async fn get(
        &mut self,
        gpu: &GpuContext,
        kernel: &'static Kernel,
        entry_point: &str,
        label: &str,
    ) -> Result<usize, ComputeError> {
        #[cfg(debug_assertions)]
        {
            let source = self.sources.entry(kernel.name).or_insert(kernel.wgsl);
            assert!(
                *source == kernel.wgsl,
                "two kernels named {} with different WGSL",
                kernel.name
            );
        }
        if let Some(&index) = self.index.get(&(kernel.name, entry_point.to_owned())) {
            return Ok(index);
        }
        let compiled = ImageKernel::with_entry_point(gpu, label, kernel.wgsl, entry_point).await?;
        self.compiled.push(compiled);
        let index = self.compiled.len() - 1;
        self.index
            .insert((kernel.name, entry_point.to_owned()), index);
        Ok(index)
    }

    /// How many entry points it holds.
    pub(crate) fn len(&self) -> usize {
        self.compiled.len()
    }

    /// Takes every entry point of `other` it lacks: a detail's kernels, its region
    /// pipeline's and its rounds', compiled into caches of their own (decision 99).
    pub(crate) fn merge(&mut self, other: &Kernels) {
        for (key, &index) in &other.index {
            if !self.index.contains_key(key) {
                self.compiled.push(other.compiled[index].clone());
                self.index.insert(key.clone(), self.compiled.len() - 1);
            }
        }
        #[cfg(debug_assertions)]
        for (&name, &wgsl) in &other.sources {
            self.sources.entry(name).or_insert(wgsl);
        }
    }
}

/// Compiles into `kernels` every entry point `plan`'s passes run that they lack, and
/// returns how many it compiled, so a pipeline built for the plan later compiles none.
pub(crate) async fn compile(
    gpu: &GpuContext,
    plan: &Plan,
    kernels: &mut Kernels,
) -> Result<usize, ComputeError> {
    let had = kernels.len();
    for op in &plan.operations {
        for pass in &op.passes {
            let label = if pass.entry_point == "main" {
                op.id
            } else {
                pass.entry_point
            };
            kernels.get(gpu, op.kernel, pass.entry_point, label).await?;
        }
    }
    Ok(kernels.len() - had)
}

/// The keys of the whole-image results an operation's scratch buffers hold: all its
/// whole-image passes' (decision 15), and its full-resolution part's (decision 15).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Results {
    whole: Option<u64>,
    full_resolution: Option<u64>,
}

impl Results {
    /// What an operation's scratch holds once its whole-image passes `whole` have run.
    fn of(whole: Option<WholeImage>) -> Self {
        Self {
            whole: whole.map(|whole| whole.key),
            full_resolution: whole
                .and_then(|whole| whole.full_resolution)
                .map(|part| part.key),
        }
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
/// (decision 15), and every other working and scratch buffer of the same size at the
/// same place, for its memory only. Everything else is freed before the new pipeline
/// makes its buffers.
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

/// The GPU time a live render's submission takes at most, in milliseconds, by the
/// timestamps of the last render of the same plan (decision 112): about one chunk per
/// window frame while the submit gate holds through the window's acquire.
pub const CHUNK_BOUND: f64 = 12.0;

/// How [`Pipeline::render`] submits a render's passes (decision 112).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Chunking {
    /// In one submission: every pipe's but the fitted viewport's, an export's tiles among
    /// them.
    Whole,
    /// In chunks of at most this many milliseconds of GPU time each, by the last render's
    /// timestamps ([`chunks`]), at most two in flight: the fitted viewport's, at
    /// [`CHUNK_BOUND`], and the zoomed view's detail and its rounds' tiles, which the
    /// session sets so.
    Bounded(f64),
}

impl Chunking {
    /// How a render of a plan for `pipe` is submitted unless told otherwise: a detail's
    /// plan and a round's tile as a whole, until the session bounds them.
    fn of(pipe: &Pipe) -> Self {
        match pipe {
            Pipe::Viewport { .. } => Chunking::Bounded(CHUNK_BOUND),
            _ => Chunking::Whole,
        }
    }
}

/// The chunks a render of passes whose last GPU times are `times`, in milliseconds and in
/// the order they run, takes as submissions, as ranges over them (decision 112): each
/// takes passes in order while the sum of their times stays within `bound`. A pass with
/// no time yet, in a new plan's first render, a pass not run before or on a device
/// without timestamp queries, is a chunk of its own, and so is a pass longer than
/// `bound`. Every pass is in exactly one chunk, in order; no passes, no chunks.
pub fn chunks(times: &[Option<f64>], bound: f64) -> Vec<Range<usize>> {
    let mut chunks = Vec::new();
    // The chunk being filled: its first pass and its passes' summed time.
    let mut filling: Option<(usize, f64)> = None;
    for (pass, &time) in times.iter().enumerate() {
        match (time.filter(|&time| time <= bound), filling) {
            (Some(time), Some((first, sum))) if sum + time <= bound => {
                filling = Some((first, sum + time));
            }
            (Some(time), _) => {
                if let Some((first, _)) = filling {
                    chunks.push(first..pass);
                }
                filling = Some((pass, time));
            }
            (None, _) => {
                if let Some((first, _)) = filling.take() {
                    chunks.push(first..pass);
                }
                chunks.push(pass..pass + 1);
            }
        }
    }
    if let Some((first, _)) = filling {
        chunks.push(first..times.len());
    }
    chunks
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
    timer: Option<GpuTimer>,
    /// The key each cache point's buffer holds, in [`Plan::cached`]'s order; `None`
    /// until it is first written.
    held: Vec<Option<u64>>,
    /// Per operation, the keys of the whole-image results its scratch buffers hold
    /// ([`WholeImage`]); none until its whole-image passes run.
    results: Vec<Results>,
    /// The cache point at the edited operation's input.
    edit: Option<EditCache>,
    /// Each operation's key at the last render.
    rendered: Vec<u64>,
    /// The work and scratch buffers it made that no render has used yet, by index, which a
    /// render in parts touches first, each in a step of its own.
    unused: Unused,
    /// Per compiled pass, its GPU time in milliseconds in the last render that ran it, by
    /// its timestamps; `None` until one has, and again once its dispatches change size.
    times: Vec<Option<f64>>,
    /// How [`Self::render`] submits.
    chunking: Chunking,
    /// The submissions [`Self::render`] took last.
    chunks: usize,
    /// For a test: the next render cut before each pass, and this called once its first
    /// chunk is submitted, before the next.
    #[cfg(test)]
    hold: Option<Box<dyn FnOnce() + Send>>,
    /// For a test: the submit gate's turns the last render's chunks took.
    #[cfg(test)]
    turns: Vec<u64>,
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
}

struct CompiledDispatch {
    uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    workgroups: (u32, u32),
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
    /// Their timestamps, copied out for the CPU, where they were taken.
    copied: Option<wgpu::Buffer>,
}

/// A render's chunks submitted ([`Pipeline::submit_chunks`]): what its timings need once
/// the GPU has done them.
pub(crate) struct Recording {
    first: usize,
    runs: Vec<bool>,
    names: Vec<&'static str>,
    copied: Option<wgpu::Buffer>,
    start: Instant,
    chunks: usize,
}

/// The live frame's chunks submitted and not yet seen done, oldest first, at most two
/// (decision 112): shared by every render of one frame, as the zoomed view's fitted and
/// detail pipelines' (decision 99), so the second's first chunk waits as any other.
#[derive(Default)]
pub(crate) struct InFlight(VecDeque<Done>);

impl InFlight {
    /// Submits `commands` through [`GpuContext::submit`] once fewer than two chunks are
    /// in flight, waiting for the older of two first: chunk i + 2 waits for chunk i. What
    /// tells that they are done goes with them, inside the submit gate.
    fn submit(
        &mut self,
        gpu: &GpuContext,
        commands: wgpu::CommandBuffer,
    ) -> Result<(), ComputeError> {
        if self.0.len() >= 2 {
            let done = self.0.pop_front().expect("two in flight");
            gpu.wait_for(&done)?;
        }
        self.0.push_back(Done::after(&commands));
        gpu.submit([commands]);
        Ok(())
    }

    /// Waits until every chunk in flight is done: once a frame's last chunk is submitted,
    /// and before a submission that does not count itself among them, as a round's tile,
    /// so no more than two are ever queued.
    pub(crate) fn drain(&mut self, gpu: &GpuContext) -> Result<(), ComputeError> {
        // The queue runs in order, so the newest done means every one is.
        if let Some(done) = self.0.pop_back() {
            gpu.wait_for(&done)?;
        }
        self.0.clear();
        Ok(())
    }

    /// For a test: the chunks it holds, done or not.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }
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

/// A render in parts ([`Pipeline::parts`]), each one dispatch of one pass or a touch of a
/// new buffer, for a job to submit one a step.
pub(crate) struct Parts {
    /// What the render runs, for the bookkeeping after its last part.
    submitted: Submitted,
    /// The parts, in order.
    order: Vec<Part>,
}

/// The bytes a [`Part::Touch`] clears at the start of its buffer.
const TOUCH: u64 = 256;

/// One part of a render in parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    /// A compiled pass's dispatch, by their indices.
    Dispatch(usize, usize),
    /// A clear of the first bytes of a buffer the pipeline made, before the first
    /// dispatch that binds it, so that whatever its first use on the GPU costs, Metal
    /// making it resident on the M4, is a step of its own, not the first strip's.
    Touch(Touched),
}

/// A buffer a [`Part::Touch`] clears the start of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Touched {
    Work(usize),
    Scratch(usize),
}

impl Parts {
    /// How many parts the render takes.
    pub(crate) fn len(&self) -> usize {
        self.order.len()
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
        let mut kept = Kept::nothing(input, &plan);
        kept.kernels = kernels;
        kept.hold(&plan, held);
        Self::build(gpu, plan, kept).await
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
        reason = "one plan's passes and buffers compiled in order; #877 keeps it in pipeline.rs with impl Pipeline"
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
                });
            }
        }
        let timer = GpuTimer::new(gpu, passes.len() as u32)
            .filter(|timer| timer.slots() as usize >= passes.len());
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
            chunking: Chunking::of(&plan.pipe),
            chunks: 0,
            #[cfg(test)]
            hold: None,
            #[cfg(test)]
            turns: Vec::new(),
            plan,
            input,
            work,
            scratch,
            kernels,
            passes,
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
    /// moves to the same place in the new plan when it is the size the new plan makes
    /// there, for its memory only; the rest are freed here, before the new pipeline makes
    /// its own.
    #[expect(
        clippy::too_many_lines,
        reason = "what a new plan keeps of the old, kernel by kernel and cache point by cache point (decision 28)"
    )]
    fn keep(self, plan: &Plan) -> Kept {
        let Self {
            plan: old,
            input,
            work,
            scratch,
            kernels,
            passes,
            timer,
            held,
            results,
            edit,
            rendered: _,
            // A kept buffer counts as used, so it is never touched.
            unused: _,
            // A new plan's passes have no times yet; the caller keeps the chunking.
            times: _,
            chunking: _,
            chunks: _,
            #[cfg(test)]
                hold: _,
            #[cfg(test)]
                turns: _,
        } = self;
        let mut work: Vec<Option<GpuImage>> = work.into_iter().map(Some).collect();
        let mut kept: Vec<Option<GpuImage>> = plan.work.iter().map(|_| None).collect();
        let mut kept_held = vec![None; plan.cached.len()];
        // The same photo, as `Plan::same_shape` asks: the pass header carries its size.
        let same_image = (old.image.width, old.image.height, &old.image.camera)
            == (plan.image.width, plan.image.height, &plan.image.camera);
        for (kept_key, &op) in kept_held.iter_mut().zip(&plan.cached) {
            let new = &plan.operations[op];
            let (true, Buffer::Work(to)) = (same_image, new.output) else {
                continue;
            };
            let from = old
                .cached
                .iter()
                .zip(&held)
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
        // viewport taken in place keeps the whole from moving, never the part.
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
                };
                (from, (0..new.scratch.len()).collect::<Vec<_>>(), keys)
            });
            let part = part.and_then(|part| {
                let (from, _) = holding(part.key, |held| held.full_resolution)?;
                let keys = Results {
                    whole: None,
                    full_resolution: Some(part.key),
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
        // Every other buffer the same size at the same place, for its memory alone. A
        // render starts after a cache point, or at the operation whose input the edit
        // cache copies back, and writes every other working buffer before it reads it;
        // scratch holds nothing from one render to the next but a whole-image result,
        // which runs again unless it moved by its key above. So what these hold is never
        // read, and the first render after a rebuild does not pay for wgpu clearing new
        // buffers at their first use.
        for (index, (slot, desc)) in kept.iter_mut().zip(&plan.work).enumerate() {
            if slot.is_none() {
                *slot = work
                    .get_mut(index)
                    .and_then(|old| old.take_if(|image| image.sized_for(desc)));
            }
        }
        for (index, (slot, &bytes)) in kept_scratch.iter_mut().zip(&plan.scratch).enumerate() {
            if slot.is_none() {
                let made = scratch_size(bytes);
                *slot = scratch
                    .get_mut(index)
                    .and_then(|old| old.take_if(|buffer| buffer.size() == made));
            }
        }
        // The old buffers, freed before the new pipeline makes its own.
        drop((work, scratch, passes, timer, old));
        Kept {
            input,
            kernels,
            work: kept,
            scratch: kept_scratch,
            held: kept_held,
            results: kept_results,
            edit,
        }
    }

    /// Takes a new plan for the same input. When it runs the same passes and its images
    /// fit the buffers this pipeline has (a slider moved, or the next tile of an export),
    /// the changed uniforms and tables are written in place, a dispatch whose windows
    /// moved gets a new bind group, and the cache points stay, so the next render
    /// restarts from the newest one the change leaves valid. Otherwise (an operation
    /// joined or left, or the viewport grew) the pipeline is rebuilt over the same input,
    /// keeping its compiled kernels and every cache point whose key and size still match,
    /// so the next render restarts there, and every other buffer the new plan makes at
    /// the same size and place; the rest are freed first (decision 28).
    pub async fn update(self, gpu: &GpuContext, plan: Plan) -> Result<Self, ComputeError> {
        self.update_holding(gpu, plan, &[]).await
    }

    /// [`Self::update`] for a pipeline built [`Self::holding`] `held`, which a rebuild
    /// binds again.
    pub(crate) async fn update_holding(
        mut self,
        gpu: &GpuContext,
        plan: Plan,
        held: &Held,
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
            let mut kept = self.keep(&plan);
            kept.hold(&plan, held);
            let mut rebuilt = Self::build(gpu, plan, kept).await?;
            rebuilt.chunking = chunking;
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
                let size = workgroups(op, after, dispatch);
                // A pass whose dispatches change size, as at a new viewport size, has no
                // time until it runs again (decision 112).
                if size != target.workgroups {
                    *time = None;
                }
                target.workgroups = size;
            }
        }
        for (image, desc) in self.work.iter_mut().zip(&plan.work_used) {
            image.set_desc(*desc);
        }
        if let (Some(edit), Some(desc)) = (&mut self.edit, plan.edit_cache) {
            edit.buffer.set_desc(desc);
        }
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
            && match (&self.edit, plan.edit_cache) {
                (Some(edit), Some(desc)) => edit.buffer.holds(&desc),
                (None, None) => true,
                _ => false,
            }
    }

    /// Runs the passes from the newest valid cache point to the end and waits for the GPU,
    /// but for the whole-image passes whose result their operation's scratch still holds
    /// (decision 15): in one submission, or as [`Self::set_chunking`] says, the fitted
    /// viewport's in chunks of bounded GPU time (decision 112). On the way it keeps the
    /// cache points it passes, and the input of the operation the last change began at.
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
        self.render_probing(gpu, None, then)
            .map(|(timings, _)| timings)
    }

    /// [`Self::render_then`], recording `probe` right after its operation's last pass, while
    /// that operation's input and output are intact, as a tool's colour picker measures
    /// them (decision 79); and whether it was recorded, which it is only where the render
    /// runs the operation's passes.
    ///
    /// Chunked (decision 112), each chunk is a submission of its own
    /// ([`Self::submit_chunks`]); the render is done once the last chunk is, and a GPU error
    /// in any fails it.
    pub(crate) fn render_probing(
        &mut self,
        gpu: &GpuContext,
        probe: Option<Probe>,
        then: impl FnOnce(&mut wgpu::CommandEncoder),
    ) -> Result<(Timings, bool), ComputeError> {
        let mut flight = InFlight::default();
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
    pub(crate) fn submit_chunks(
        &mut self,
        gpu: &GpuContext,
        flight: &mut InFlight,
        probe: Option<Probe>,
        then: impl FnOnce(&mut wgpu::CommandEncoder),
    ) -> Result<(Recording, bool), ComputeError> {
        let start = Instant::now();
        let (submitted, copies) = self.begin();
        let run = ran(&submitted.runs);
        let chunks = self.chunks_of(&run);
        let (mut probe, mut probed) = (probe, false);
        let mut then = Some(then);
        let mut copied = None;
        #[cfg(test)]
        self.turns.clear();
        for (index, chunk) in chunks.iter().enumerate() {
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            let passes = chunk.clone();
            probed |= self.record_passes(&mut encoder, &run, passes, copies, true, &mut probe);
            if index + 1 == chunks.len() {
                let slots = run.len() as u32;
                copied =
                    (self.timer.as_ref()).map(|timer| timer.copy_out(gpu, &mut encoder, slots));
                if let Some(then) = then.take() {
                    then(&mut encoder);
                }
            }
            // Recorded while the two before it run; submitted once the older is done.
            flight.submit(gpu, encoder.finish())?;
            #[cfg(test)]
            self.turns.push(gpu.gate.turns());
            self.settle_chunk(&submitted, chunk.clone());
            #[cfg(test)]
            if let Some(hold) = self.hold.take() {
                hold();
            }
        }
        self.chunks = chunks.len();
        let Submitted {
            first, runs, names, ..
        } = submitted;
        let recording = Recording {
            first,
            runs,
            names,
            copied,
            start,
            chunks: chunks.len(),
        };
        Ok((recording, probed))
    }

    /// How [`Self::render`] submits from now on: [`Chunking::Bounded`] at
    /// [`CHUNK_BOUND`] for the fitted viewport, [`Chunking::Whole`] for every other pipe,
    /// unless told otherwise here, as the session does for the zoomed view's detail and a
    /// test or a measurement does. A pipeline rebuilt by [`Self::update`] keeps it.
    pub fn set_chunking(&mut self, chunking: Chunking) {
        self.chunking = chunking;
    }

    /// The submissions [`Self::render`] took last: its chunks (decision 112).
    pub fn chunks(&self) -> usize {
        self.chunks
    }

    /// For a test: the submit gate's turns the chunks of the last render took, in order,
    /// each counted once its chunk is submitted.
    #[cfg(test)]
    pub(crate) fn chunk_turns(&self) -> &[u64] {
        &self.turns
    }

    /// For a test: the next render cut before each pass, and `hold` called once its first
    /// chunk is submitted, before the next is.
    #[cfg(test)]
    pub(crate) fn hold_chunks(&mut self, hold: impl FnOnce() + Send + 'static) {
        self.hold = Some(Box::new(hold));
    }

    /// The chunks a render of the compiled passes `run` takes, in order, as ranges over
    /// `run`: at least one, the last for the timestamps and what follows the passes.
    fn chunks_of(&self, run: &[usize]) -> Vec<Range<usize>> {
        #[cfg(test)]
        if self.hold.is_some() && !run.is_empty() {
            return (0..run.len()).map(|pass| pass..pass + 1).collect();
        }
        let cut = match self.chunking {
            Chunking::Whole => Vec::new(),
            Chunking::Bounded(bound) => {
                let times: Vec<Option<f64>> = run.iter().map(|&pass| self.times[pass]).collect();
                chunks(&times, bound)
            }
        };
        if cut.is_empty() {
            return std::iter::once(0..run.len()).collect();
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

    /// [`Self::render_then`] without waiting for the GPU, and so untimed: the passes and
    /// `then` in one submission, whose work the caller waits for as it chooses, as a job's
    /// GPU step does (decision 57). The cache points and the scratch's results are taken
    /// as the submission leaves them, which every later submission on the queue sees.
    pub(crate) fn submit_then(
        &mut self,
        gpu: &GpuContext,
        then: impl FnOnce(&mut wgpu::CommandEncoder),
    ) {
        let (submitted, _) = self.submit(gpu, None, then, false);
        self.settle(&submitted);
        let from = self
            .plan
            .operations
            .get(submitted.first)
            .map_or(String::new(), |op| format!(" from {}", op.id));
        let passes = count(submitted.names.len(), "pass", "passes");
        tracing::trace!(target: "perf", "submitted {passes}{from}");
    }

    /// The timings of `recording`, once the GPU has done its chunks, logged as a render's:
    /// its passes' GPU times, kept for the next render's chunks, and the time since it was
    /// recorded.
    pub(crate) fn timings(
        &mut self,
        gpu: &GpuContext,
        recording: Recording,
    ) -> Result<Timings, ComputeError> {
        let Recording {
            first,
            runs,
            names,
            copied,
            start,
            chunks,
        } = recording;
        let ticks = self.timer.as_ref().zip(copied.as_ref());
        let timings = Timings::read(gpu, ticks, &names, start)?;
        self.keep_times(&ran(&runs), &timings);
        self.log_render(first, &runs, &names, &timings, chunks);
        Ok(timings)
    }

    /// Forgets that the last render rendered the plan, so [`Self::rendered`] is false until
    /// the next: for a caller that could not see a recorded render's submission end, and so
    /// never copied its output. Its cache points and results stay as recorded.
    pub(crate) fn forget_render(&mut self) {
        self.rendered.clear();
    }

    /// Whether the last render rendered the plan as it is: the output holds it, and a
    /// render now would only run the passes after the newest cache point again.
    pub(crate) fn rendered(&self) -> bool {
        (self.rendered.iter()).eq(self.plan.operations.iter().map(|op| &op.key))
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
        if !matches!(self.plan.pipe, Pipe::Viewport { .. }) || self.plan.tiled.is_some() {
            return None;
        }
        let op = self.plan.operations.iter().find(|op| op.id == id)?;
        let whole = op.whole_image?;
        let key = match whole.full_resolution {
            Some(part) => part.key,
            None if op.scale == 1.0 => whole.key,
            None => return None,
        };
        let buffers = op.scratch.iter().map(|&i| self.scratch[i].clone());
        Some((key, buffers.collect()))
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

    /// Records the passes from the newest valid cache point to the end, the timestamps
    /// where `timed` and the device has them, `probe` after its operation's last pass,
    /// then `then`, and submits them; and whether `probe` was recorded.
    fn submit(
        &mut self,
        gpu: &GpuContext,
        probe: Option<Probe>,
        then: impl FnOnce(&mut wgpu::CommandEncoder),
        timed: bool,
    ) -> (Submitted, bool) {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let recorded = self.record_into(gpu, &mut encoder, probe, timed);
        then(&mut encoder);
        gpu.submit([encoder.finish()]);
        recorded
    }

    /// Records into `encoder` the passes from the newest valid cache point to the end, the
    /// timestamps where `timed` and the device has them, and `probe` after its operation's
    /// last pass, for the caller to submit; and whether `probe` was recorded.
    fn record_into(
        &self,
        gpu: &GpuContext,
        encoder: &mut wgpu::CommandEncoder,
        mut probe: Option<Probe>,
        timed: bool,
    ) -> (Submitted, bool) {
        let (mut submitted, copies) = self.begin();
        let run = ran(&submitted.runs);
        let passes = 0..run.len();
        let probed = self.record_passes(encoder, &run, passes, copies, timed, &mut probe);
        submitted.copied = (self.timer.as_ref())
            .filter(|_| timed)
            .map(|timer| timer.copy_out(gpu, encoder, run.len() as u32));
        (submitted, probed)
    }

    /// What a render from the newest valid cache point to the end runs, before it is
    /// recorded: from the edit cache's operation where it holds that operation's input,
    /// capturing the edited operation's input into it where it takes it; and those copies.
    fn begin(&self) -> (Submitted, Copies) {
        let keys: Vec<u64> = self.plan.operations.iter().map(|op| op.key).collect();
        let mut first = self.newest_cache_point(&keys);
        // The edited operation: the first whose key changed since the last render.
        let edited = (self.rendered.len() == keys.len())
            .then(|| keys.iter().zip(&self.rendered).position(|(a, b)| a != b))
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
        let runs = self.runs_from(first);
        let names = (ran(&runs).into_iter())
            .map(|pass| self.passes[pass].label)
            .collect();
        let submitted = Submitted {
            keys,
            first,
            capture,
            runs,
            names,
            copied: None,
        };
        (submitted, Copies { restore, capture })
    }

    /// Records the passes `run[passes]`, `run` the compiled passes a render runs, in order:
    /// each operation's input first restored from the edit cache or captured into it as
    /// `copies` asks, before its first pass; the timestamps, each in the slot of its pass's
    /// place in `run`, where `timed` and the device has them; and `probe`, taking it, right
    /// after its operation's last pass. Whether `probe` was recorded. A range ending inside
    /// an operation, a chunk's (decision 112), leaves its copies to the first range and its
    /// probe to the last.
    fn record_passes(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        run: &[usize],
        passes: Range<usize>,
        copies: Copies,
        timed: bool,
        probe: &mut Option<Probe>,
    ) -> bool {
        let mut probed = false;
        let op = |at: usize| self.passes[run[at]].op;
        for at in passes {
            let pass = &self.passes[run[at]];
            if at == 0 || op(at - 1) != pass.op {
                let input = self.image(self.plan.operations[pass.op].input).buffer();
                let edit = self.edit.as_ref().map(|edit| edit.buffer.buffer());
                if let (Some(edit), true) = (edit, copies.restore == Some(pass.op)) {
                    encoder.copy_buffer_to_buffer(edit, 0, input, 0, input.size());
                }
                if let (Some(edit), true) = (edit, copies.capture == Some(pass.op)) {
                    encoder.copy_buffer_to_buffer(input, 0, edit, 0, input.size());
                }
            }
            let slot = at as u32;
            let timer = self.timer.as_ref().filter(|_| timed);
            let mut compute = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some(pass.label),
                timestamp_writes: timer.map(|timer| timer.writes(slot)),
            });
            compute.set_pipeline(self.kernels.compiled[pass.kernel].pipeline());
            // A pass in row strips dispatches once per strip, in the same compute pass.
            for dispatch in &pass.dispatches {
                compute.set_bind_group(0, &dispatch.bind_group, &[]);
                compute.dispatch_workgroups(dispatch.workgroups.0, dispatch.workgroups.1, 1);
            }
            drop(compute);
            if at + 1 == run.len() || op(at + 1) != pass.op {
                probed |= self.measure(encoder, pass.op, probe);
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
    /// it is, or `op` lies in a viewport's tiles, which keep no input of theirs.
    fn sampling(&self, op: usize, output: bool) -> Option<Sampling> {
        let keys: Vec<u64> = self.plan.operations.iter().map(|op| op.key).collect();
        let tiled = (self.plan.tiled.as_ref()).is_some_and(|tiles| tiles.contains(&op));
        if self.rendered != keys || op >= keys.len() || tiled {
            return None;
        }
        let held = self.edit.as_ref().and_then(|edit| edit.held);
        if !output && held.is_some_and(|(at, key)| at == op && keys[op - 1] == key) {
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
    /// then `record` is given `op`'s input and, with `output`, its output. One submission,
    /// through the submit gate, not waited for. Whether it ran: not where the last render
    /// did not render the plan as it is, or `op` lies in a viewport's tiles.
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
        // The passes before `op`, and its own where its output is read.
        let runs: Vec<bool> = (self.runs_from(first).into_iter())
            .zip(&self.passes)
            .map(|(runs, pass)| runs && (pass.op < op || (output && pass.op == op)))
            .collect();
        let copies = Copies {
            capture: copies.capture.filter(|_| output),
            ..copies
        };
        let run = ran(&runs);
        self.record_passes(&mut encoder, &run, 0..run.len(), copies, false, &mut None);
        let planned = &self.plan.operations[op];
        let input = self.image(planned.input).buffer();
        if !output && let (Some(edit), Some(_)) = (&self.edit, sampling.capture()) {
            encoder.copy_buffer_to_buffer(input, 0, edit.buffer.buffer(), 0, input.size());
        }
        record(
            &mut encoder,
            input,
            output.then(|| self.image(planned.output).buffer()),
        );
        gpu.submit([encoder.finish()]);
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
        let ran = (self.results.iter_mut().zip(&self.plan.operations))
            .take(end)
            .skip(first);
        for (result, planned) in ran {
            *result = Results::of(planned.whole_image);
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
    /// (decision 15).
    fn runs_from(&self, first: usize) -> Vec<bool> {
        self.passes
            .iter()
            .map(|pass| {
                let whole = self.plan.operations[pass.op].whole_image;
                pass.op >= first && !self.results[pass.op].skip(whole, pass.index)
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
        let runs = self.runs_from(first);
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
        let submitted = Submitted {
            keys,
            first,
            capture: None,
            runs,
            names,
            copied: None,
        };
        let parts = Parts { submitted, order };
        if parts.order.is_empty() {
            self.settle(&parts.submitted);
        }
        parts
    }

    /// Submits the part `part` of `parts`, one dispatch or one touch in a submission of its
    /// own, without waiting for the GPU. After the last, the cache points and the
    /// scratch's results are taken as the parts leave them, as [`Self::submit_then`] takes
    /// them.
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
        self.settle_chunk(submitted, 0..passes);
    }

    /// Takes the cache points, the edit cache and the scratch's results as the chunk of
    /// `submitted` that runs the passes `passes`, a range over those it runs, leaves them
    /// (decision 112): what the chunk finishes, from `first` on for the first chunk, as
    /// written, the operations it runs no pass of among them; an operation it begins and a
    /// later chunk finishes as holding nothing, until then; the edit cache once the chunk
    /// has its capture. The last chunk takes the render as rendered.
    fn settle_chunk(&mut self, submitted: &Submitted, passes: Range<usize>) {
        let Submitted {
            keys,
            first,
            capture,
            runs,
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
        let begun = (!last && passes.end > 0 && op(passes.end - 1) == op(passes.end))
            .then(|| op(passes.end));
        // The capture's copy comes before its operation's first pass.
        let captured = capture.filter(|&at| {
            let begins = run.iter().position(|&pass| self.passes[pass].op == at);
            begins.map_or(last, |begins| passes.contains(&begins))
        });
        for (held, &op) in self.held.iter_mut().zip(&self.plan.cached) {
            if (from..to).contains(&op) {
                *held = Some(keys[op]);
            } else if begun == Some(op) {
                *held = None;
            }
        }
        if let (Some(edit), Some(op)) = (&mut self.edit, captured) {
            edit.held = Some((op, keys[op - 1]));
        }
        // What ran, or was skipped because the scratch held it already.
        let operations = self.results.iter_mut().zip(&self.plan.operations);
        for (index, (result, op)) in operations.enumerate() {
            if (from..to).contains(&index) {
                *result = Results::of(op.whole_image);
            } else if begun == Some(index) {
                *result = Results::default();
            }
        }
        if last {
            self.rendered = keys.clone();
            self.unused = Unused::default();
        }
    }

    /// The perf domain's lines for a render from operation `first` that ran the passes
    /// `runs` marks, `names`, in `timings`, in `chunks` submissions (decision 112), named
    /// where more than one.
    fn log_render(
        &self,
        first: usize,
        runs: &[bool],
        names: &[&str],
        timings: &Timings,
        chunks: usize,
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
        if chunks > 1 {
            rendered.push_str(&format!(", {}", count(chunks, "chunk", "chunks")));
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

    /// How many kernel entry points the pipeline has compiled, those kept from the plans
    /// before it over the same input included.
    pub fn kernels(&self) -> usize {
        self.kernels.compiled.len()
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
                    // The derivative entry points read what the forward render left.
                    Resource::FullResolution => return None,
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
