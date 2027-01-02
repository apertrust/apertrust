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

//! How a render is submitted (decision 112; `docs/engine.md`, The live frame in bounded
//! submissions): whole, or in chunks of bounded GPU time with at most two in flight, a
//! pass longer than the bound cut into row strips where it can be, or in parts a job
//! submits one a step.

use std::collections::{HashMap, VecDeque};
use std::ops::Range;
use std::time::Instant;

use super::*;
use crate::compute::{ComputeError, Done, Timings, WORKGROUP};
use crate::gpu::GpuContext;

/// The GPU time a live render's submission takes at most, in milliseconds, by the
/// timestamps of the last render of the same plan (decision 112): about one chunk per
/// window frame while the submit gate holds through the window's acquire.
pub const CHUNK_BOUND: f64 = 12.0;

/// What a pass with no measured time yet is taken to cost, in milliseconds per million
/// invocations (decision 112): about what a slow GPU takes for a pass that does a little
/// work at each pixel, so a new plan's first render groups its passes by their size,
/// where a pass a chunk of its own would make a plan of thousands of small tiles thousands
/// of submissions. The estimate only places the chunks' boundaries and a pass's row
/// strips, which a render fixes before it submits any pass, so a pass that runs longer
/// than it does not end its chunk early and the chunk can pass the bound. The render after
/// has the pass's measured time where the device has timestamp queries, and the estimate
/// again where it has none.
pub const UNTIMED_MS_PER_MPIXEL: f64 = 4.0;

/// The time [`UNTIMED_MS_PER_MPIXEL`] gives a pass that dispatches `workgroups`
/// workgroups of 16 × 16 invocations.
pub fn untimed_ms(workgroups: u64) -> f64 {
    let invocations = workgroups * u64::from(WORKGROUP) * u64::from(WORKGROUP);
    invocations as f64 / 1e6 * UNTIMED_MS_PER_MPIXEL
}

/// The most row strips a live render cuts one pass into (decision 112): a pass longer than
/// this many bounds, as on a software GPU, runs in strips longer than the bound.
pub const MOST_STRIPS: u32 = 16;

/// How [`Pipeline::render`] submits a render's passes (decision 112).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Chunking {
    /// In one submission: every pipe's but the fitted viewport's and an export's.
    Whole,
    /// In chunks of at most this many milliseconds of GPU time each, by the last render's
    /// timestamps ([`chunks`]), at most two in flight: the fitted viewport's, at
    /// [`CHUNK_BOUND`], and the zoomed view's detail and its rounds' tiles, which the
    /// session sets so.
    ///
    /// [`chunks`]: fn@chunks
    Bounded(f64),
    /// As [`Self::Bounded`], but a pass with no time yet is a chunk of its own, its size
    /// placing only its row strips: an export's, at [`CHUNK_BOUND`], each of whose
    /// renders runs tens of passes, not a tiled viewport's thousands, among them line
    /// passes, one invocation a row, whose size says a thousandth of their time, as the
    /// guided filter's: on a 61 MP photo its whole-image passes, grouped by their sizes,
    /// made chunks of up to 486 ms on the M4.
    Measured(f64),
}

impl Chunking {
    /// How a render of a plan for `pipe` is submitted unless told otherwise: a detail's
    /// plan and a round's tile as a whole, until the session bounds them, and an export's
    /// as its export sets it.
    pub(super) fn of(pipe: &Pipe) -> Self {
        match pipe {
            Pipe::Viewport { .. } => Chunking::Bounded(CHUNK_BOUND),
            _ => Chunking::Whole,
        }
    }

    /// The bound it cuts within, and whether a pass with no time yet is a chunk of its
    /// own; `None` for one submission.
    pub(super) fn bound(self) -> Option<(f64, bool)> {
        match self {
            Chunking::Whole => None,
            Chunking::Bounded(bound) => Some((bound, false)),
            Chunking::Measured(bound) => Some((bound, true)),
        }
    }

    /// The time a pass keeps from its last, `time`, where its dispatches change from
    /// `before` workgroups to `after`, as from one export tile to the next of another size
    /// at the photo's edge, or from one step of a geometry drag to the next, whose held
    /// frame grows with the rotation (decision 112): under a bound, `time` scaled by their
    /// ratio, so that render is chunked by estimate, but no less than the time its new
    /// size gives it ([`untimed_ms`]) or than `time` where that is less: a pass's fixed
    /// cost does not shrink with its tile, so its time scaled down alone would let a
    /// smaller tile's chunk run past the bound. A line pass's size, one invocation a line,
    /// says a fiftieth to a hundredth of its time, as the guided filter's at Fit on the
    /// Radeon 780M, so by its size the live frame would group a dozen of them into one
    /// chunk. None in one submission.
    pub(super) fn resized_time(self, time: Option<f64>, before: u64, after: u64) -> Option<f64> {
        match self {
            Chunking::Bounded(_) | Chunking::Measured(_) if before > 0 => time.map(|time| {
                let floor = untimed_ms(after).min(time);
                (time * after as f64 / before as f64).max(floor)
            }),
            Chunking::Whole | Chunking::Bounded(_) | Chunking::Measured(_) => None,
        }
    }
}

/// The chunks a render of passes whose last GPU times are `times`, in milliseconds and in
/// the order they run, takes as submissions, as ranges over them (decision 112): each
/// takes passes in order while the sum of their times stays within `bound`. A pass longer
/// than `bound` is a chunk of its own, and so is a `None` one, which [`Pipeline::render`]
/// passes only under [`Chunking::Measured`]: otherwise it gives each pass with no time one
/// by [`untimed_ms`] first. Every pass is in exactly one chunk, in order; no passes, no
/// chunks.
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

/// The row strips a live render cuts a pass into (decision 112), each as the first of the
/// pass's `rows` of invocations it runs and how many: where the pass's GPU time, `time`,
/// passes `bound`, as few strips as keep each within it by its share of the rows, each a
/// multiple of `granularity` rows but the last, at most [`MOST_STRIPS`]. None where
/// the pass stays whole: with no time, within the bound, or with rows for one strip only.
pub fn strip_rows(time: Option<f64>, bound: f64, rows: u32, granularity: u32) -> Vec<[u32; 2]> {
    let Some(time) = time.filter(|&time| time > bound) else {
        return Vec::new();
    };
    let granularity = granularity.max(1);
    let granules = rows.div_ceil(granularity);
    let most = granules.min(MOST_STRIPS);
    // Each strip's rows for `n` strips, in whole granules.
    let height = |n: u32| granules.div_ceil(n) * granularity;
    let within = |n: u32| time * f64::from(height(n).min(rows)) / f64::from(rows) <= bound;
    let n = (2..=most).find(|&n| within(n)).unwrap_or(most);
    if n < 2 {
        return Vec::new();
    }
    let height = height(n);
    (0..rows)
        .step_by(height as usize)
        .map(|first| [first, height.min(rows - first)])
        .collect()
}

/// A pass a render runs, as its chunks are planned (decision 112): its last GPU time, or
/// the one its size gives it, and, where it can be cut into row strips, dispatched whole,
/// its rows of invocations and the multiple of them its strips keep.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Timed {
    pub(super) time: Option<f64>,
    pub(super) rows: Option<[u32; 2]>,
}

/// What a render's chunks are cut between (decision 112): a pass, all its dispatches in
/// one compute pass, or one of the row strips a live render cuts it into, each its own
/// compute pass with a timestamp slot of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Unit {
    /// The pass, by its place among those the render runs.
    pub(super) at: usize,
    /// Its strip; `None` for the whole pass.
    pub(super) strip: Option<Cut>,
}

/// One of the row strips a pass is cut into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Cut {
    /// Its place among the pass's strips, and how many it takes.
    pub(super) index: usize,
    pub(super) of: usize,
    /// The first of the pass's rows of invocations it runs, and how many.
    pub(super) rows: [u32; 2],
}

impl Unit {
    /// Each of the `passes` a render runs whole, in order.
    pub(super) fn whole(passes: usize) -> Vec<Self> {
        (0..passes).map(|at| Self { at, strip: None }).collect()
    }

    /// Whether it is its pass's first: the whole pass, or its first strip.
    pub(super) fn begins(self) -> bool {
        self.strip.is_none_or(|cut| cut.index == 0)
    }

    /// Whether it is its pass's last: the whole pass, or its last strip.
    pub(super) fn ends(self) -> bool {
        self.strip.is_none_or(|cut| cut.index + 1 == cut.of)
    }
}

/// The units a render of `passes` is cut between within `bound`, in order, and each one's
/// time (decision 112): each pass whole, but one whose time passes the bound and that
/// can be cut into row strips, cut into them ([`strip_rows`]), each strip with its share
/// of the pass's time by its rows, while they fit in `slots` units, a timestamp slot
/// each: a pass whose strips would take more stays whole. A pure function of the times,
/// the bound and the slots, as [`chunks`](fn@chunks) is, which cuts the units into
/// chunks.
pub(super) fn units(passes: &[Timed], bound: f64, slots: usize) -> (Vec<Unit>, Vec<Option<f64>>) {
    let (mut units, mut times) = (Vec::new(), Vec::new());
    for (at, pass) in passes.iter().enumerate() {
        let rows = (pass.rows)
            .map(|[rows, granularity]| strip_rows(pass.time, bound, rows, granularity))
            .unwrap_or_default();
        // The units so far, this pass's strips and a unit for each pass after it.
        let fits = units.len() + rows.len() + (passes.len() - at - 1) <= slots;
        if rows.is_empty() || !fits {
            units.push(Unit { at, strip: None });
            times.push(pass.time);
            continue;
        }
        let height: u32 = rows.iter().map(|&[_, count]| count).sum();
        for (index, &strip) in rows.iter().enumerate() {
            let of = rows.len();
            units.push(Unit {
                at,
                strip: Some(Cut {
                    index,
                    of,
                    rows: strip,
                }),
            });
            let share = f64::from(strip[1]) / f64::from(height);
            times.push(pass.time.map(|time| time * share));
        }
    }
    (units, times)
}

/// A render's chunks as [`Pipeline::plan_chunks`] planned them, submitted one at a time
/// ([`Pipeline::submit_chunk`]): all at once by the live frame, at most two in flight
/// ([`Pipeline::submit_chunks`]), or one a step by an export's job (decision 112).
pub(crate) struct Chunks {
    /// When they were planned, for the render's wall time.
    pub(super) start: Instant,
    pub(super) submitted: Submitted,
    pub(super) copies: Copies,
    /// The compiled passes the render runs, in order.
    pub(super) run: Vec<usize>,
    /// What they are cut between, and the chunks, as ranges over them.
    pub(super) units: Vec<Unit>,
    pub(super) ranges: Vec<Range<usize>>,
    /// The next chunk to submit.
    pub(super) next: usize,
    /// The timestamps copied out for the CPU, once the last is recorded.
    pub(super) copied: Option<wgpu::Buffer>,
}

impl Chunks {
    /// Whether every chunk is submitted.
    pub(crate) fn all_submitted(&self) -> bool {
        self.next == self.ranges.len()
    }
}

/// The times [`chunks`](fn@chunks) cuts `units` by under [`Chunking::Measured`]
/// (decision 112): `times`, but none for each unit of a pass with no time of its own yet,
/// `timed` false at its place, which makes the unit a chunk alone. A pure function, as
/// [`units`](fn@units) is.
pub(super) fn untimed_alone(units: &[Unit], times: &mut [Option<f64>], timed: &[bool]) {
    for (unit, time) in units.iter().zip(times) {
        if !timed[unit.at] {
            *time = None;
        }
    }
}

/// The GPU times a pipeline's passes measured, by pass, which another pipeline takes for
/// the passes it shares with them (decision 112): the next round of an export's tiles, so
/// its first tile is cut by them rather than a chunk a pass, kept within one export, whose
/// rounds run the same operations on the same device; and a rebuilt pipeline, from the one
/// it replaces and those before it ([`Pipeline`]'s `carried`), so its first render is cut
/// by them rather than by its passes' sizes. A pass is known by its operation's id and
/// instance and its entry point, the nth of those in its operation, since a round or a new
/// plan leaves some of an operation's passes out, and keeps its workgroups, by which a pass
/// of another size scales its time ([`Chunking::resized_time`]).
#[derive(Default)]
pub(crate) struct PassTimes(HashMap<PassKey, (f64, u64)>);

/// A pass's place in [`PassTimes`]: its operation's id and instance, its entry point, and
/// how many passes of that entry point come before it in its operation.
type PassKey = (&'static str, u32, &'static str, usize);

impl Pipeline {
    /// [`Self::render`] in chunks, giving way before each where `waiting` says a command
    /// waits (decision 99): the chunks submitted done, the rest never recorded, and `None`
    /// where it gave way, so the render's result is to be taken as not made.
    pub(crate) fn render_giving_way(
        &mut self,
        gpu: &GpuContext,
        waiting: &mut dyn FnMut() -> bool,
    ) -> Result<Option<Timings>, ComputeError> {
        let mut flight = InFlight::default();
        let mut chunks = self.plan_chunks(gpu);
        let (mut probe, mut then) = (None, Some(|_: &mut wgpu::CommandEncoder| {}));
        while !chunks.all_submitted() {
            if waiting() {
                flight.drain(gpu)?;
                return Ok(None);
            }
            let submit = |commands| flight.submit(gpu, commands);
            self.submit_chunk(gpu, &mut chunks, &mut probe, &mut then, submit)?;
        }
        flight.drain(gpu)?;
        let recording = self.recorded(chunks);
        Ok(Some(self.timings(gpu, recording)?))
    }

    /// Each compiled pass's key in [`PassTimes`], in order.
    fn pass_keys(&self) -> Vec<PassKey> {
        let mut seen: HashMap<(usize, &'static str), usize> = HashMap::new();
        (self.passes.iter())
            .map(|compiled| {
                let op = &self.plan.operations[compiled.op];
                let entry = op.passes[compiled.index].entry_point;
                let nth = seen.entry((compiled.op, entry)).or_default();
                *nth += 1;
                (op.id, op.instance, entry, *nth - 1)
            })
            .collect()
    }

    /// Keeps in `times` each of its passes' last GPU times, for the next round of an
    /// export's tiles or the pipeline rebuilt in its place ([`PassTimes`]).
    pub(crate) fn keep_pass_times(&self, times: &mut PassTimes) {
        let timed = (self.pass_keys().into_iter())
            .zip(&self.passes)
            .zip(&self.times)
            .filter_map(|((key, compiled), time)| Some((key, ((*time)?, compiled.groups()))));
        times.0.extend(timed);
    }

    /// Gives each of its passes with no time of its own the one an earlier round of the
    /// export, or the pipelines it was rebuilt from, measured for it in `times`
    /// ([`PassTimes`]), scaled by their workgroups as [`Chunking::resized_time`] scales a
    /// pass of another size: under a bound alone, so one submission takes none. A pass
    /// with no match keeps none, and takes the time its size gives it.
    pub(crate) fn take_pass_times(&mut self, times: &PassTimes) {
        let keys = self.pass_keys();
        let chunking = self.chunking;
        for ((key, compiled), time) in keys.iter().zip(&self.passes).zip(&mut self.times) {
            if time.is_none()
                && let Some(&(ms, groups)) = times.0.get(key)
            {
                *time = chunking.resized_time(Some(ms), groups, compiled.groups());
            }
        }
    }
}

/// One of the row strips a live render cuts a pass into ([`strip_rows`]): made the first
/// time and kept while the pass is cut into the same rows, its uniforms written from the
/// plan as it is at each render; dropped where the pass's dispatches change size.
pub(super) struct Strip {
    /// The first of the pass's rows of invocations it runs, and how many.
    pub(super) rows: [u32; 2],
    pub(super) dispatch: CompiledDispatch,
}

impl Pipeline {
    /// What a render of the compiled passes `run` is cut between, in order, and each one's
    /// GPU time by the last render's ([`units`](fn@units)), a pass with no time yet taking
    /// the one its size gives it ([`untimed_ms`]), or none under [`Chunking::Measured`]
    /// where the pipeline times its passes, which makes each of its units a chunk, its size
    /// placing only its strips: under a bound, a pass whose time passes it, that can run in
    /// row strips or bands (`Pass::strips`, `Pass::bands`) and that the plan dispatches
    /// whole, cut into row strips, each its own compute pass binding its images whole, as
    /// the pass does, with its own rows in its header, so it computes what the pass
    /// computes there (decision 14). A pass that binds a window of an image stays as the
    /// plan has it: one in strips on a GPU that binds less, keeping the plan's, and a
    /// tile's copy of the rows it needs. A pass stays whole where its strips would take
    /// more timestamp slots than the timer has left.
    pub(super) fn units(
        &mut self,
        gpu: &GpuContext,
        run: &[usize],
    ) -> (Vec<Unit>, Vec<Option<f64>>) {
        let timed: Vec<Timed> = (run.iter())
            .map(|&pass| {
                let compiled = &self.passes[pass];
                let op = &self.plan.operations[compiled.op];
                let rows = op.cuttable_rows(compiled.index);
                // A pass with no time yet, as in a new plan's first render or on a device
                // without timestamp queries, takes the time its size gives it.
                Timed {
                    time: self.times[pass].or_else(|| Some(compiled.untimed_ms())),
                    rows,
                }
            })
            .collect();
        let whole = || {
            let times = timed.iter().map(|pass| pass.time).collect();
            (Unit::whole(run.len()), times)
        };
        let Some((bound, measured)) = self.chunking.bound() else {
            return whole();
        };
        let slots = (self.timer.as_ref()).map_or(usize::MAX, |timer| timer.slots() as usize);
        let (cut, mut times) = units(&timed, bound, slots);
        // Only where its passes are timed: on a device without timestamp queries no pass
        // ever has a time, so they take their sizes' as under a bound.
        if measured && self.timer.is_some() {
            let timed: Vec<bool> = run.iter().map(|&pass| self.times[pass].is_some()).collect();
            untimed_alone(&cut, &mut times, &timed);
        }
        for (at, &pass) in run.iter().enumerate() {
            let rows: Vec<[u32; 2]> = (cut.iter())
                .filter(|unit| unit.at == at)
                .filter_map(|unit| unit.strip.map(|cut| cut.rows))
                .collect();
            if !rows.is_empty() {
                self.make_strips(gpu, pass, &rows);
            }
        }
        (cut, times)
    }

    /// Makes compiled pass `pass`'s strips of `rows` where it has none of them, or writes
    /// the plan's uniforms into those it has, a slider having moved since.
    fn make_strips(&mut self, gpu: &GpuContext, pass: usize, rows: &[[u32; 2]]) {
        let Self {
            plan,
            input,
            work,
            scratch,
            kernels,
            passes,
            ..
        } = self;
        let compiled = &mut passes[pass];
        let op = &plan.operations[compiled.op];
        let planned = &op.passes[compiled.index];
        let dispatch = |rows: [u32; 2]| Dispatch {
            rows,
            input: None,
            output: None,
        };
        if compiled
            .strips
            .iter()
            .map(|strip| strip.rows)
            .eq(rows.iter().copied())
        {
            for strip in &compiled.strips {
                let block = uniform_block(op, compiled.index, &dispatch(strip.rows));
                gpu.queue.write_buffer(&strip.dispatch.uniform, 0, &block);
            }
            return;
        }
        let image = |buffer: Buffer| match buffer {
            Buffer::Input => &*input,
            Buffer::Work(index) => &work[index],
        };
        let resources = Resources {
            input: image(op.input).buffer(),
            output: image(op.output).buffer(),
            full_resolution: op.full_resolution.map(|buffer| image(buffer).buffer()),
            tables: &compiled.tables,
            scratch: op.scratch.iter().map(|&i| &scratch[i]).collect(),
            readout: None,
            places: None,
        };
        let strips = (rows.iter())
            .map(|&rows| {
                let dispatch = dispatch(rows);
                let uniform = gpu
                    .device
                    .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                        label: Some(compiled.label),
                        contents: &uniform_block(op, compiled.index, &dispatch),
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    });
                let bind_group = bind_group(
                    gpu,
                    &kernels.compiled[compiled.kernel],
                    compiled.label,
                    planned,
                    &dispatch,
                    &uniform,
                    &resources,
                );
                let workgroups = workgroups(op, planned, &dispatch);
                Strip {
                    rows,
                    dispatch: CompiledDispatch {
                        uniform,
                        bind_group,
                        workgroups,
                    },
                }
            })
            .collect();
        compiled.strips = strips;
    }
}

/// How a render was submitted, for its perf line (decision 112).
#[derive(Debug, Clone, Copy)]
pub(super) struct Chunked {
    pub(super) chunks: usize,
    /// The longest chunk's GPU time in milliseconds; NaN without timestamp queries.
    pub(super) longest: f64,
    /// The passes it cut into row strips, and their strips.
    pub(super) cut: usize,
    pub(super) strips: usize,
}

impl Chunked {
    /// A render whose timestamp slots held the passes `slots`, by their places, cut into
    /// `chunks` over the slots, and timed `by_slot`.
    pub(super) fn of(slots: &[usize], chunks: &[Range<usize>], by_slot: &Timings) -> Self {
        let longest = (chunks.iter())
            .map(|chunk| {
                (by_slot.passes[chunk.clone()].iter())
                    .map(|(_, ms)| ms)
                    .sum()
            })
            .fold(f64::NAN, f64::max);
        // A pass in strips takes a slot a strip, its slots one after another.
        let mut runs: Vec<usize> = Vec::new();
        for (i, &at) in slots.iter().enumerate() {
            match runs.last_mut() {
                Some(count) if slots[i - 1] == at => *count += 1,
                _ => runs.push(1),
            }
        }
        let cut: Vec<usize> = runs.into_iter().filter(|&count| count > 1).collect();
        Self {
            chunks: chunks.len(),
            longest,
            cut: cut.len(),
            strips: cut.iter().sum(),
        }
    }
}

/// The live frame's chunks submitted and not yet seen done, oldest first, at most two
/// (decision 112): shared by every render of one frame, as the zoomed view's fitted and
/// detail pipelines' (decision 99), so the second's first chunk waits as any other.
#[derive(Default)]
pub(crate) struct InFlight {
    chunks: VecDeque<Done>,
    /// What the engine thread does at each chunk and while it waits for one: a geometry
    /// drag's reading of its waiting steps (decision 181), which writes nothing on the GPU.
    between: Option<Box<dyn FnMut()>>,
}

impl InFlight {
    /// Chunks in flight calling `between` at each chunk and while they are waited for.
    pub(crate) fn between(between: Box<dyn FnMut()>) -> Self {
        Self {
            chunks: VecDeque::new(),
            between: Some(between),
        }
    }

    /// Submits `commands` through [`GpuContext::submit`] once fewer than two chunks are
    /// in flight, waiting for the older of two first: chunk i + 2 waits for chunk i. What
    /// tells that they are done goes with them, inside the submit gate.
    pub(crate) fn submit(
        &mut self,
        gpu: &GpuContext,
        commands: wgpu::CommandBuffer,
    ) -> Result<(), ComputeError> {
        if self.chunks.len() >= 2 {
            let done = self.chunks.pop_front().expect("two in flight");
            self.wait(gpu, &done)?;
        } else if let Some(between) = &mut self.between {
            between();
        }
        self.chunks.push_back(Done::after(&commands));
        gpu.submit([commands]);
        Ok(())
    }

    /// Waits until every chunk in flight is done: once a frame's last chunk is submitted,
    /// and before a submission that does not count itself among them, as a round's tile,
    /// so no more than two are ever queued.
    pub(crate) fn drain(&mut self, gpu: &GpuContext) -> Result<(), ComputeError> {
        // The queue runs in order, so the newest done means every one is.
        if let Some(done) = self.chunks.pop_back() {
            self.wait(gpu, &done)?;
        }
        self.chunks.clear();
        Ok(())
    }

    fn wait(&mut self, gpu: &GpuContext, done: &Done) -> Result<(), ComputeError> {
        match &mut self.between {
            Some(between) => gpu.wait_doing(done, between),
            None => gpu.wait_for(done),
        }
    }

    /// For a test: the chunks it holds, done or not.
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.chunks.len()
    }
}

/// A render in parts ([`Pipeline::parts`]), each one dispatch of one pass or a touch of a
/// new buffer, for a job to submit one a step.
pub(crate) struct Parts {
    /// What the render runs, for the bookkeeping after its last part.
    pub(super) submitted: Submitted,
    /// The parts, in order.
    pub(super) order: Vec<Part>,
}

/// The bytes a [`Part::Touch`] clears at the start of its buffer.
pub(super) const TOUCH: u64 = 256;

/// One part of a render in parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    /// A compiled pass's dispatch, by their indices.
    Dispatch(usize, usize),
    /// A clear of the first bytes of a buffer the pipeline made, before the first
    /// dispatch that binds it, so that whatever its first use on the GPU costs, Metal
    /// making it resident on the M4, is a step of its own, not the first strip's.
    Touch(Touched),
}

/// A buffer a [`Part::Touch`] clears the start of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Touched {
    Work(usize),
    Scratch(usize),
}

impl Parts {
    /// How many parts the render takes.
    pub(crate) fn len(&self) -> usize {
        self.order.len()
    }
}
