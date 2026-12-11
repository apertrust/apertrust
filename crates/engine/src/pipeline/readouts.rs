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

//! Readouts in a pipeline (decision 19; `docs/engine.md`, Readouts): each planned readout's
//! pass compiled with a counts buffer of its own, recorded right after its operation's last
//! pass while a client asks for it and its key has changed, and its counts handed to the
//! session to read back.

use wgpu::util::DeviceExt;

use super::kernels::{Kernels, Resources, bind_group, readout_block, workgroups};
use super::{Buffer, Dispatch, Pipeline, Plan, PlannedOperation, PlannedReadout};
use crate::compute::ComputeError;
use crate::gpu::GpuContext;

/// A readout's pass compiled, with its counts.
pub(super) struct CompiledReadout {
    /// Its operation, as an index into [`Plan::operations`].
    op: usize,
    id: &'static str,
    /// Its key in the plan ([`PlannedReadout::key`]).
    key: u64,
    /// Its entry point, as an index into the pipeline's compiled kernels.
    kernel: usize,
    uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    workgroups: (u32, u32),
    counts: wgpu::Buffer,
    /// Whether a client asks for it.
    asked: bool,
    /// The key its counts were last recorded at, which a rebuilt pipeline keeps.
    counted: Option<u64>,
    /// Whether its counts were recorded since the session last took them.
    fresh: bool,
}

/// A readout's counts recorded by a render, for the session to read back: its operation's
/// ID, its own, its key, and the buffer, `words` 32-bit words.
pub(crate) struct Counted {
    pub(crate) operation: &'static str,
    pub(crate) readout: &'static str,
    pub(crate) key: u64,
    pub(crate) counts: wgpu::Buffer,
}

/// The keys a pipeline's readouts were last counted at, by operation and readout, which
/// the pipeline rebuilt for a new plan keeps.
pub(super) type CountedKeys = Vec<(&'static str, &'static str, u64)>;

/// The whole dispatch of a readout's pass: it binds its buffers whole.
fn whole(op: &PlannedOperation, readout: &PlannedReadout) -> Dispatch {
    let height = readout.pass.size.map_or(op.output_desc.height, |s| s[1]);
    Dispatch {
        rows: [0, height],
        input: None,
        output: None,
    }
}

/// Compiles the readouts of `plan` over the pipeline's buffers, each counted already where
/// `counted` holds its key.
pub(super) async fn compile(
    gpu: &GpuContext,
    plan: &Plan,
    kernels: &mut Kernels,
    image: impl Fn(Buffer) -> wgpu::Buffer,
    scratch: &[wgpu::Buffer],
    counted: &CountedKeys,
) -> Result<Vec<CompiledReadout>, ComputeError> {
    let mut compiled = Vec::new();
    for (index, op) in plan.operations.iter().enumerate() {
        for readout in &op.readouts {
            let pass = &readout.pass;
            let label = pass.entry_point;
            let kernel = kernels.get(gpu, op.kernel, label, label).await?;
            let counts = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: u64::from(readout.words.max(1)) * 4,
                usage: wgpu::BufferUsages::STORAGE
                    | wgpu::BufferUsages::COPY_SRC
                    | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let uniform = gpu
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents: &readout_block(op, readout),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
            let (input, output) = (image(op.input), image(op.output));
            let resources = Resources {
                input: &input,
                output: &output,
                full_resolution: None,
                tables: &[],
                scratch: op.scratch.iter().map(|&i| &scratch[i]).collect(),
                readout: Some(&counts),
            };
            let dispatch = whole(op, readout);
            let bind_group = bind_group(
                gpu,
                &kernels.compiled[kernel],
                label,
                pass,
                &dispatch,
                &uniform,
                &resources,
            );
            let key = readout.key;
            compiled.push(CompiledReadout {
                op: index,
                id: readout.id,
                key,
                kernel,
                uniform,
                bind_group,
                workgroups: workgroups(op, pass, &dispatch),
                counts,
                asked: false,
                counted: counted
                    .iter()
                    .any(|&(o, r, k)| (o, r, k) == (op.id, readout.id, key))
                    .then_some(key),
                fresh: false,
            });
        }
    }
    Ok(compiled)
}

impl CompiledReadout {
    /// Whether a render that runs its operation records it: asked, and its counts are not
    /// of its key.
    fn due(&self) -> bool {
        self.asked && self.counted != Some(self.key)
    }
}

impl Pipeline {
    /// Asks for the readouts `asked` names, by operation ID and readout ID (decision 19),
    /// and no other: a render records the asked ones whose key changed.
    pub(crate) fn ask_readouts(&mut self, asked: &[(&str, &str)]) {
        for readout in &mut self.readouts {
            let operation = self.plan.operations[readout.op].id;
            readout.asked = asked.contains(&(operation, readout.id));
        }
    }

    /// The key of the readout `readout` of the operation `operation` in its plan; `None`
    /// where the plan has none, its operation not planned.
    pub(crate) fn readout_key(&self, operation: &str, readout: &str) -> Option<u64> {
        (self.readouts.iter())
            .find(|r| (self.plan.operations[r.op].id, r.id) == (operation, readout))
            .map(|r| r.key)
    }

    /// The operation a sample-only render runs to count an asked readout that no render has
    /// counted at its key ([`Self::sample`]), where one has none.
    pub(crate) fn owed_readout(&self) -> Option<usize> {
        self.readouts
            .iter()
            .filter(|readout| readout.due())
            .map(|readout| readout.op)
            .min()
    }

    /// Records the due readouts of the operation `op`, whose passes were just recorded:
    /// each counts buffer cleared, then its pass.
    pub(super) fn record_readouts(&self, encoder: &mut wgpu::CommandEncoder, op: usize) {
        let due = self.readouts.iter().filter(|r| r.op == op && r.due());
        for readout in due {
            encoder.clear_buffer(&readout.counts, 0, None);
            let mut compute = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some(readout.id),
                timestamp_writes: None,
            });
            compute.set_pipeline(self.kernels.compiled[readout.kernel].pipeline());
            compute.set_bind_group(0, &readout.bind_group, &[]);
            compute.dispatch_workgroups(readout.workgroups.0, readout.workgroups.1, 1);
        }
    }

    /// Takes the due readouts of the operations a render ran, `ran` by index, as counted at
    /// their keys, once it is submitted.
    pub(super) fn readouts_recorded(&mut self, ran: impl Fn(usize) -> bool) {
        for readout in self.readouts.iter_mut().filter(|r| r.due() && ran(r.op)) {
            readout.counted = Some(readout.key);
            readout.fresh = true;
        }
    }

    /// The counts its renders recorded since the last call, for the session to read back.
    pub(crate) fn take_counted(&mut self) -> Vec<Counted> {
        let operations = &self.plan.operations;
        (self.readouts.iter_mut())
            .filter_map(|readout| std::mem::take(&mut readout.fresh).then_some(&*readout))
            .map(|readout| Counted {
                operation: operations[readout.op].id,
                readout: readout.id,
                key: readout.key,
                counts: readout.counts.clone(),
            })
            .collect()
    }

    /// The keys its readouts were counted at, for the pipeline rebuilt for a new plan.
    pub(super) fn counted_keys(&self) -> CountedKeys {
        (self.readouts.iter())
            .filter_map(|readout| {
                let operation = self.plan.operations[readout.op].id;
                Some((operation, readout.id, readout.counted?))
            })
            .collect()
    }

    /// Takes `plan`'s readouts in place, a plan of the same shape ([`Plan::same_shape`]):
    /// each one's uniforms, key and workgroups.
    pub(super) fn update_readouts(&mut self, gpu: &GpuContext, plan: &Plan) {
        let planned =
            (plan.operations.iter()).flat_map(|op| op.readouts.iter().map(move |r| (op, r)));
        for (compiled, (op, readout)) in self.readouts.iter_mut().zip(planned) {
            gpu.queue
                .write_buffer(&compiled.uniform, 0, &readout_block(op, readout));
            compiled.key = readout.key;
            compiled.workgroups = workgroups(op, &readout.pass, &whole(op, readout));
        }
    }
}
