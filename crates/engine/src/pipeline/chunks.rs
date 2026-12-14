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
//! submissions): whole, or in chunks of bounded GPU time with at most two in flight, or
//! in parts a job submits one a step.

use std::collections::VecDeque;
use std::ops::Range;

use super::*;
use crate::compute::{ComputeError, Done, WORKGROUP};
use crate::gpu::GpuContext;

/// The GPU time a live render's submission takes at most, in milliseconds, by the
/// timestamps of the last render of the same plan (decision 112): about one chunk per
/// window frame while the submit gate holds through the window's acquire.
pub const CHUNK_BOUND: f64 = 12.0;

/// What a pass with no measured time yet is taken to cost, in milliseconds per million
/// invocations (decision 112): about what a slow GPU takes for a pass that does a little
/// work at each pixel, so a new plan's first render groups its passes by their size,
/// where a pass a chunk of its own would make a plan of thousands of small tiles thousands
/// of submissions. The estimate only places the chunks' boundaries, which a render fixes
/// before it submits any pass, so a pass that runs longer than it does not end its chunk
/// early and the chunk can pass the bound. The render after has the pass's measured time
/// where the device has timestamp queries, and the estimate again where it has none.
pub const UNTIMED_MS_PER_MPIXEL: f64 = 4.0;

/// The time [`UNTIMED_MS_PER_MPIXEL`] gives a pass that dispatches `workgroups`
/// workgroups of 16 × 16 invocations.
pub fn untimed_ms(workgroups: u64) -> f64 {
    let invocations = workgroups * u64::from(WORKGROUP) * u64::from(WORKGROUP);
    invocations as f64 / 1e6 * UNTIMED_MS_PER_MPIXEL
}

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
    ///
    /// [`chunks`]: fn@chunks
    Bounded(f64),
}

impl Chunking {
    /// How a render of a plan for `pipe` is submitted unless told otherwise: a detail's
    /// plan and a round's tile as a whole, until the session bounds them.
    pub(super) fn of(pipe: &Pipe) -> Self {
        match pipe {
            Pipe::Viewport { .. } => Chunking::Bounded(CHUNK_BOUND),
            _ => Chunking::Whole,
        }
    }
}

/// The chunks a render of passes whose last GPU times are `times`, in milliseconds and in
/// the order they run, takes as submissions, as ranges over them (decision 112): each
/// takes passes in order while the sum of their times stays within `bound`. A pass longer
/// than `bound` is a chunk of its own, and so is a `None` one, though [`Pipeline::render`]
/// passes none: it gives each pass with no time one by [`untimed_ms`] first. Every pass is
/// in exactly one chunk, in order; no passes, no chunks.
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

/// The live frame's chunks submitted and not yet seen done, oldest first, at most two
/// (decision 112): shared by every render of one frame, as the zoomed view's fitted and
/// detail pipelines' (decision 99), so the second's first chunk waits as any other.
#[derive(Default)]
pub(crate) struct InFlight(VecDeque<Done>);

impl InFlight {
    /// Submits `commands` through [`GpuContext::submit`] once fewer than two chunks are
    /// in flight, waiting for the older of two first: chunk i + 2 waits for chunk i. What
    /// tells that they are done goes with them, inside the submit gate.
    pub(super) fn submit(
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
