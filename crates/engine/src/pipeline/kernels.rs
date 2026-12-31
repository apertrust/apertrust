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

//! The GPU side of a plan's passes: the engine's own kernels, the entry points a pipeline
//! compiles and shares with the next ([`Kernels`]), each dispatch's uniform block and bind
//! group, and scratch buffers.

use std::collections::HashMap;
use std::num::NonZeroU64;

use apertrust_plugin::{Kernel, Pass, PassHeader, Resource};

use super::*;
use crate::compute::{ComputeError, ImageKernel, WORKGROUP};
use crate::gpu::GpuContext;

/// Generated from `slang/downscale.slang`: the viewport pipe's downscale, a box filter.
pub const DOWNSCALE: Kernel = Kernel {
    name: "downscale",
    wgsl: include_str!("../../generated/downscale.wgsl"),
    derivatives: false,
};

/// Generated from `slang/region.slang`: a tile's input, copied out of the whole image.
pub const REGION: Kernel = Kernel {
    name: "region",
    wgsl: include_str!("../../generated/region.wgsl"),
    derivatives: false,
};

/// Generated from `slang/resample.slang`: an export's resample to its size, darktable's
/// lanczos3 (decision 56; [`crate::resample`]).
pub const RESAMPLE: Kernel = Kernel {
    name: "resample",
    wgsl: include_str!("../../generated/resample.wgsl"),
    derivatives: false,
};

/// The engine's own kernels, besides the operations': the pipeline's, the scopes', which
/// count each viewport frame after it ([`crate::scopes`]), the colour pickers'
/// reduction ([`crate::picker`]), the raw's histogram ([`crate::raw_histogram`]) and the
/// zoomed view's interim (`detail::interim`).
pub const KERNELS: &[Kernel] = &[
    DOWNSCALE,
    REGION,
    RESAMPLE,
    crate::scopes::KERNEL,
    crate::picker::KERNEL,
    crate::raw_histogram::KERNEL,
    crate::detail::interim::KERNEL,
];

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

/// The uniform block of a dispatch of its operation's pass `index`: the header for its
/// operation's region of its stage and scale, or, for a pass of its full-resolution part,
/// for the whole image at scale 1 it runs over (decision 15), its rows and the windows it
/// binds, then the pass's parameters.
pub(super) fn uniform_block(op: &PlannedOperation, index: usize, dispatch: &Dispatch) -> Vec<u8> {
    let pass = &op.passes[index];
    let [width, _] = pass
        .size
        .unwrap_or([op.output_desc.width, op.output_desc.height]);
    let (origin, scale) = if op.at_full_resolution(index) {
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

/// The uniform block of a readout's pass of `op` (decision 19): the header for its
/// operation's region of its stage and scale, its size the pass's invocations, then the
/// pass's parameters.
pub(super) fn readout_block(op: &PlannedOperation, readout: &PlannedReadout) -> Vec<u8> {
    let pass = &readout.pass;
    let [width, height] = pass
        .size
        .unwrap_or([op.output_desc.width, op.output_desc.height]);
    let header = PassHeader {
        origin: op.origin,
        full_width: op.extent[0],
        full_height: op.extent[1],
        scale: op.scale,
        ..PassHeader::whole(width, height)
    };
    header.uniform_block(&pass.params)
}

/// Workgroups covering a dispatch of a pass: one invocation per pixel of the pass's
/// width and the dispatch's rows.
pub(super) fn workgroups(op: &PlannedOperation, pass: &Pass, dispatch: &Dispatch) -> (u32, u32) {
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
pub(super) struct Resources<'a> {
    pub(super) input: &'a wgpu::Buffer,
    pub(super) output: &'a wgpu::Buffer,
    /// The viewport's full-resolution image, for an operation that binds it (decision
    /// 15).
    pub(super) full_resolution: Option<&'a wgpu::Buffer>,
    pub(super) tables: &'a [wgpu::Buffer],
    /// The operation's scratch buffers, in its own order.
    pub(super) scratch: Vec<&'a wgpu::Buffer>,
    /// A readout's counts, for its pass alone (decision 19).
    pub(super) readout: Option<&'a wgpu::Buffer>,
    /// A readout's places, for the pass of a readout of places alone (decision 139).
    pub(super) places: Option<&'a wgpu::Buffer>,
}

/// The bind group of one dispatch of a pass: exactly the resources the pass lists, its
/// images whole or the dispatch's windows of them.
pub(super) fn bind_group(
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
                Resource::Readout => resources
                    .readout
                    .expect("a readout's pass, given its counts")
                    .as_entire_binding(),
                Resource::ReadoutPlaces => resources
                    .places
                    .expect("a readout of places' pass, given its places")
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
    pub(super) compiled: Vec<ImageKernel>,
    /// Where each kernel's entry point is in `compiled`, by kernel name and entry point.
    index: HashMap<(&'static str, String), usize>,
    /// Each kernel's WGSL by its name, to check that a name means one kernel.
    #[cfg(debug_assertions)]
    sources: HashMap<&'static str, &'static str>,
}

impl Kernels {
    /// Where `kernel`'s `entry_point` is in `compiled`, compiled now if it is not yet.
    pub(super) async fn get(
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
        for readout in &op.readouts {
            let entry_point = readout.pass.entry_point;
            kernels
                .get(gpu, readout.kernel, entry_point, entry_point)
                .await?;
        }
    }
    Ok(kernels.len() - had)
}
