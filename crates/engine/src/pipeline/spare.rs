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

//! A pipeline's own buffers kept once it is done, for the next pipeline of the same shape
//! to take: a zoomed detail's round keeps its tiles' for the next round at the same scale
//! (decision 99; `docs/engine.md`, Budget), so that round makes none of them again, and
//! wgpu clears none at their first use.

use super::*;

/// The working and scratch buffers a pipeline made of its own, none it was given to hold
/// ([`Pipeline::into_spare`]), by their places in its plan; the next pipeline built
/// [`Pipeline::holding_spare`] takes each of the size it makes at the same place, or for
/// a zoomed round's areas each at least that size.
#[derive(Default)]
pub(crate) struct Spare {
    work: Vec<Option<GpuImage>>,
    scratch: Vec<Option<wgpu::Buffer>>,
}

impl Spare {
    /// The bytes of GPU memory it keeps.
    pub(crate) fn bytes(&self) -> u64 {
        let work = (self.work.iter().flatten()).map(|image| image.buffer().size());
        let scratch = self.scratch.iter().flatten().map(wgpu::Buffer::size);
        work.chain(scratch).sum()
    }

    /// For a test: the bytes of each working and scratch buffer it keeps, by its place.
    #[cfg(test)]
    pub(crate) fn sizes(&self) -> [Vec<Option<u64>>; 2] {
        let work =
            (self.work.iter()).map(|image| image.as_ref().map(|image| image.buffer().size()));
        let scratch = self
            .scratch
            .iter()
            .map(|buffer| buffer.as_ref().map(wgpu::Buffer::size));
        [work.collect(), scratch.collect()]
    }

    /// For a test: the buffers it keeps, in order, working ones first.
    #[cfg(test)]
    pub(crate) fn buffers(&self) -> Vec<wgpu::Buffer> {
        let work = (self.work.iter().flatten()).map(|image| image.buffer().clone());
        work.chain(self.scratch.iter().flatten().cloned()).collect()
    }
}

impl Pipeline {
    /// Its kernels, and its own working and scratch buffers: every one but those `held`
    /// holds, which another owner keeps. Its input, edit cache and passes are freed.
    pub(crate) fn into_spare(self, held: &Held) -> (Kernels, Spare) {
        let Self {
            work,
            scratch,
            kernels,
            ..
        } = self;
        let others: Vec<&wgpu::Buffer> = (held.iter())
            .flat_map(|(_, buffers)| buffers.iter().flatten())
            .collect();
        let scratch = (scratch.into_iter())
            .map(|buffer| (!others.contains(&&buffer)).then_some(buffer))
            .collect();
        let work = work.into_iter().map(Some).collect();
        (kernels, Spare { work, scratch })
    }

    /// [`Self::holding_with`], taking from `spare` each working and scratch buffer at the
    /// same place that serves the one `plan` makes there as `reuse` says, of its size, or
    /// for a zoomed round's areas at least its size (decision 99), for its memory only, as
    /// a rebuild does (decision 28): it holds nothing the plan reads, as every pass runs.
    /// The rest are freed before it makes its own.
    pub(crate) async fn holding_spare(
        gpu: &GpuContext,
        plan: Plan,
        input: GpuImage,
        held: &Held,
        kernels: Kernels,
        spare: Spare,
        reuse: Reuse,
    ) -> Result<Self, ComputeError> {
        let mut kept = Kept::nothing(input, &plan);
        kept.kernels = kernels;
        kept.hold(&plan, held);
        let Spare {
            mut work,
            mut scratch,
        } = spare;
        // A larger working image only where it still binds whole, as a rebuild's.
        let binding = gpu.device.limits().max_storage_buffer_binding_size;
        let serves = |image: &GpuImage, desc: &ImageDesc| {
            let (size, made) = (image.buffer().size(), desc.buffer_size());
            image.desc().format == desc.format
                && reuse.serves(size, made)
                && (size <= binding || made > binding)
        };
        for (index, (slot, desc)) in kept.work.iter_mut().zip(&plan.work).enumerate() {
            *slot =
                (work.get_mut(index)).and_then(|spare| spare.take_if(|image| serves(image, desc)));
        }
        for (index, (slot, &bytes)) in kept.scratch.iter_mut().zip(&plan.scratch).enumerate() {
            if slot.is_none() {
                let made = scratch_size(bytes);
                *slot = (scratch.get_mut(index))
                    .and_then(|spare| spare.take_if(|buffer| reuse.serves(buffer.size(), made)));
            }
        }
        drop((work, scratch));
        Self::build(gpu, plan, kept).await
    }
}
