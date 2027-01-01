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

//! The zoomed view's interim frame (decision 99; `docs/engine.md`, The zoomed view):
//! while a detail's round over the whole image is due, the detail is rendered first with
//! each due round's result taken from the fitted pipeline's result of the same operation
//! and edit. [`Results::interim`] picks the buffers, the fitted pipeline's and the
//! detail's held ones the round writes after them, and plans what each takes, as the
//! operation declares it (`Scratch::interim`): a grid resampled bilinearly, or a value
//! copied. [`Passes::submit`] runs the engine's `interim` kernel over them, among the
//! frame's chunks in flight. The held results keep no key, so the round still runs, and
//! the interim takes no buffer of its own.

use std::num::NonZeroU64;

use apertrust_plugin::{Interim, Kernel, PassHeader, PassKind, Resource};
use wgpu::util::DeviceExt;

use super::{Held, Results, Rounds};
use crate::compute::{ComputeError, ImageKernel, WORKGROUP};
use crate::gpu::GpuContext;
use crate::pipeline::{InFlight, Pipeline, PlannedOperation, scratch_size};

/// Generated from `slang/interim.slang`: the interim's resample, `main`, and its copy,
/// `copy`.
pub const KERNEL: Kernel = Kernel {
    name: "interim",
    wgsl: include_str!("../../generated/interim.wgsl"),
    derivatives: false,
};

/// The words a row of the copy's invocations takes: 256 workgroups across.
const COPY_ROW: u32 = 4096;

/// The interim kernel's two entry points, compiled once for the detail's life.
#[derive(Clone)]
pub(crate) struct Compiled {
    resample: ImageKernel,
    copy: ImageKernel,
}

impl Compiled {
    async fn new(gpu: &GpuContext) -> Result<Self, ComputeError> {
        let entry = |name| ImageKernel::with_entry_point(gpu, KERNEL.name, KERNEL.wgsl, name);
        Ok(Self {
            resample: entry("main").await?,
            copy: entry("copy").await?,
        })
    }
}

/// What the interim takes for one buffer, from the fitted pipeline's into the detail's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    /// A grid of `channels` interleaved `f32`, `from` the fitted one's width and height,
    /// `to` the detail's, resampled bilinearly.
    Resample {
        from: [u32; 2],
        to: [u32; 2],
        channels: u32,
    },
    /// `words` 32-bit words, copied.
    Copy { words: u32 },
}

impl How {
    /// What the interim takes from a fitted buffer of `from_bytes` declared `fitted` into a
    /// detail's of `to_bytes` declared `detail`: a resample where both are grids of the
    /// same channels each buffer holds, a copy where both are values of one size; `None`
    /// otherwise, as where either declares none.
    fn of(fitted: Interim, detail: Interim, from_bytes: u64, to_bytes: u64) -> Option<Self> {
        let grid = |width: u32, height: u32, channels: u32, bytes: u64| {
            let words = u64::from(width) * u64::from(height) * u64::from(channels);
            (words > 0 && words * 4 <= bytes).then_some([width, height])
        };
        match (fitted, detail) {
            (
                Interim::Resample {
                    width,
                    height,
                    channels,
                },
                Interim::Resample {
                    width: to_width,
                    height: to_height,
                    channels: to_channels,
                },
            ) if channels == to_channels => Some(Self::Resample {
                from: grid(width, height, channels, from_bytes)?,
                to: grid(to_width, to_height, channels, to_bytes)?,
                channels,
            }),
            (Interim::Copy, Interim::Copy) if from_bytes == to_bytes && from_bytes > 0 => {
                let words = u32::try_from(from_bytes / 4).ok()?;
                Some(Self::Copy { words })
            }
            (Interim::Resample { .. } | Interim::Copy | Interim::None, _) => None,
        }
    }

    /// The bytes it reads of the fitted buffer and writes of the detail's.
    fn bytes(self) -> (u64, u64) {
        match self {
            Self::Resample { from, to, channels } => {
                let bytes = |[width, height]: [u32; 2]| {
                    u64::from(width) * u64::from(height) * u64::from(channels) * 4
                };
                (bytes(from), bytes(to))
            }
            Self::Copy { words } => (u64::from(words) * 4, u64::from(words) * 4),
        }
    }

    /// The header's size, the invocations across and down, and the kernel's own uniforms.
    fn dispatch(self) -> ([u32; 2], Vec<u8>) {
        let mut params = Vec::with_capacity(32);
        match self {
            Self::Resample { from, to, channels } => {
                for word in [from[0], from[1], channels, 0] {
                    params.extend_from_slice(&word.to_le_bytes());
                }
                for ratio in [ratio(from[0], to[0]), ratio(from[1], to[1]), 0.0, 0.0] {
                    params.extend_from_slice(&ratio.to_le_bytes());
                }
                (to, params)
            }
            Self::Copy { words } => {
                for word in [0, 0, 0, words] {
                    params.extend_from_slice(&word.to_le_bytes());
                }
                params.extend_from_slice(&[0; 16]);
                let across = words.min(COPY_ROW);
                ([across, words.div_ceil(across)], params)
            }
        }
    }
}

/// Fitted pixels per detail pixel along one axis, `from` long on the fitted grid and `to`
/// on the detail's.
#[expect(
    clippy::cast_precision_loss,
    reason = "a grid's side is far below 2^24, so exact in f32"
)]
fn ratio(from: u32, to: u32) -> f32 {
    from as f32 / to as f32
}

/// One buffer the interim writes: the fitted pipeline's `from`, the detail's `to`.
struct Write {
    from: wgpu::Buffer,
    to: wgpu::Buffer,
    how: How,
}

/// The interim's passes for one frame, from [`Results::interim`].
pub(crate) struct Passes {
    /// The due rounds' operations, in the plan's order.
    ids: Vec<&'static str>,
    writes: Vec<Write>,
    compiled: Compiled,
}

impl Results {
    /// The interim's passes for `rounds`, the detail's due ones, from `fitted`, the fitted
    /// pipeline of this edit, and the detail's held buffers once made
    /// ([`Self::pipeline`]), compiling the kernel at its first use: `None` where no round is
    /// due, where a due round's operation declares no interim for a buffer its passes after
    /// the whole-image ones bind, or where the fitted pipeline is tiled or its plan of
    /// another layout ([`Pipeline::whole_image_result`]). They run only once the fitted
    /// pipeline holds each operation's result of this edit ([`Passes::holds`]). A buffer
    /// the fitted pipeline lends, as haze removal's estimate below 100%, is read as it is
    /// and never written.
    pub(crate) async fn interim(
        &mut self,
        gpu: &GpuContext,
        rounds: &Rounds,
        fitted: &Pipeline,
    ) -> Result<Option<Passes>, ComputeError> {
        let Some(writes) = self.interim_writes(rounds, fitted) else {
            return Ok(None);
        };
        if self.compiled.is_none() {
            self.compiled = Some(Compiled::new(gpu).await?);
        }
        let compiled = self.compiled.clone().expect("just compiled");
        let ids = rounds.operations();
        Ok(Some(Passes {
            ids,
            writes,
            compiled,
        }))
    }

    /// Marks the results of `passes`, an interim's that ran, as holding its values in
    /// their areas not done, for a round area by area (decision 99).
    pub(crate) fn interim_ran(&mut self, passes: &Passes) {
        for held in &mut self.held {
            if let Some(by) = &mut held.by_area
                && passes.ids.contains(&held.id)
            {
                by.interim = true;
            }
        }
    }

    /// Each buffer [`Self::interim`] writes, or `None` where it makes no interim.
    fn interim_writes(&self, rounds: &Rounds, fitted: &Pipeline) -> Option<Vec<Write>> {
        if rounds.is_empty() {
            return None;
        }
        let mut writes = Vec::new();
        for due in &rounds.due {
            let held = self.held.iter().find(|held| held.id == due.id)?;
            // A round area by area whose buffers hold some areas of this key already, as a
            // pan's to areas not done: the interim's values where it wrote them, which
            // stand, the exact areas left as they are; else no interim (decision 99).
            if !due.fresh {
                if held.by_area.as_ref().is_some_and(|by| by.interim) {
                    continue;
                }
                return None;
            }
            let (fitted, from) = fitted.whole_image_result(due.id)?;
            writes.extend(held_writes(held, &Declared::of(fitted), &from)?);
        }
        Some(writes)
    }
}

/// What an operation's plan declares of its scratch for the interim: per buffer, by index
/// into the operation's own, what the interim takes for it (`Scratch::interim`); and per
/// pass after its whole-image ones, in order, its entry point and each scratch buffer it
/// binds, by binding number and index. Its layout may differ with the scale, as the Colour
/// Equalizer's does where a grid blurs in place, so a detail's buffer is paired with the
/// fitted pipeline's that the same pass binds at the same binding.
#[derive(Debug, Clone, Default)]
pub(super) struct Declared {
    interim: Vec<Interim>,
    later: Vec<(&'static str, Vec<(u32, usize)>)>,
}

impl Declared {
    /// What `op`, an operation of a plan with its whole-image passes, declares.
    pub(super) fn of(op: &PlannedOperation) -> Self {
        let later = (op.passes.iter())
            .filter(|pass| pass.kind != PassKind::Reduction)
            .map(|pass| {
                let scratch = (pass.bindings.iter())
                    .filter_map(|bound| match bound.resource {
                        Resource::Scratch(index) => Some((bound.binding, index)),
                        _ => None,
                    })
                    .collect();
                (pass.entry_point, scratch)
            })
            .collect();
        Self {
            interim: op.interim.clone(),
            later,
        }
    }

    /// The buffer of `fitted`'s that stands for this one's buffer `index`: the one each
    /// later pass binds where this one's binds `index`, the same in every pass; `None`
    /// where the passes differ, or no pass or two binds it.
    fn paired(&self, fitted: &Self, index: usize) -> Option<usize> {
        if self.later.len() != fitted.later.len() {
            return None;
        }
        let mut paired = None;
        for ((entry, bound), (fitted_entry, fitted_bound)) in self.later.iter().zip(&fitted.later) {
            if entry != fitted_entry {
                return None;
            }
            for (binding, _) in bound.iter().filter(|(_, own)| *own == index) {
                let (_, theirs) = *fitted_bound.iter().find(|(b, _)| b == binding)?;
                if paired.is_some_and(|paired| paired != theirs) {
                    return None;
                }
                paired = Some(theirs);
            }
        }
        paired
    }
}

/// The writes into `held`, a due round's result, from the fitted pipeline's buffers of
/// its operation, `from`, which it declares as `fitted`: one for each buffer the
/// detail's passes after the whole-image ones bind but those the fitted pipeline lends,
/// from the fitted buffer the same pass binds there; `None` where one of them takes no
/// interim.
fn held_writes(held: &Held, fitted: &Declared, from: &[wgpu::Buffer]) -> Option<Vec<Write>> {
    let detail = &held.interim;
    if held.borrowed
        || detail.interim.len() != held.sizes.len()
        || from.len() != fitted.interim.len()
    {
        return None;
    }
    let mut writes = Vec::new();
    for (index, size) in held.sizes.iter().enumerate() {
        let Some(size) = size else {
            continue;
        };
        if held.lent[index] {
            continue;
        }
        let to = held.buffers[index].clone()?;
        let theirs = detail.paired(fitted, index)?;
        let how = How::of(
            fitted.interim[theirs],
            detail.interim[index],
            from[theirs].size(),
            scratch_size(*size),
        )?;
        let from = from[theirs].clone();
        writes.push(Write { from, to, how });
    }
    Some(writes)
}

impl Passes {
    /// The operations whose results it stands in for, in the plan's order.
    pub(crate) fn operations(&self) -> &[&'static str] {
        &self.ids
    }

    /// Whether `fitted` holds each of their whole-image results of this edit, its chunks
    /// submitted ([`Pipeline::holds_whole_image`]): what the passes read.
    pub(crate) fn holds(&self, fitted: &Pipeline) -> bool {
        self.ids.iter().all(|id| fitted.holds_whole_image(id))
    }

    /// Records every write in one submission through `flight`, among the frame's chunks
    /// (decision 112), after the fitted pipeline's, which write what it reads, and before
    /// the detail's, which read what it writes.
    pub(crate) fn submit(
        &self,
        gpu: &GpuContext,
        flight: &mut InFlight,
    ) -> Result<(), ComputeError> {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        for write in &self.writes {
            let ([width, height], params) = write.how.dispatch();
            let block = PassHeader::whole(width, height).uniform_block(&params);
            let uniform = gpu
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("interim uniforms"),
                    contents: &block,
                    usage: wgpu::BufferUsages::UNIFORM,
                });
            let kernel = match write.how {
                How::Resample { .. } => &self.compiled.resample,
                How::Copy { .. } => &self.compiled.copy,
            };
            let (read, written) = write.how.bytes();
            let binding = |buffer, bytes| {
                wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer,
                    offset: 0,
                    size: NonZeroU64::new(bytes),
                })
            };
            let bind_group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(KERNEL.name),
                layout: &kernel.pipeline().get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: binding(&write.from, read),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: binding(&write.to, written),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: uniform.as_entire_binding(),
                    },
                ],
            });
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some(KERNEL.name),
                timestamp_writes: None,
            });
            pass.set_pipeline(kernel.pipeline());
            pass.set_bind_group(0, &bind_group, &[]);
            pass.dispatch_workgroups(width.div_ceil(WORKGROUP), height.div_ceil(WORKGROUP), 1);
        }
        flight.submit(gpu, encoder.finish())
    }
}

#[cfg(test)]
mod tests;
