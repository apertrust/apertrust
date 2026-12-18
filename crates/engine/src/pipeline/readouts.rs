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
//! pass compiled with a counts buffer of its own, and a readout of places with its places'
//! block (decision 139), recorded right after its operation's last pass while a client
//! asks for it and its key has changed, and its counts handed to the session to read
//! back. A readout of an instance the plan does not run is planned where the instance
//! would run, after the operation planned next, whose input it reads (`Plan::host_readouts`,
//! decision 150).

use std::hash::{DefaultHasher, Hash, Hasher};

use apertrust_plugin::ReadoutPlace;
use wgpu::util::DeviceExt;

use super::builder::{Of, planned_readout};
use super::kernels::{Kernels, Resources, bind_group, readout_block, workgroups};
use super::{
    Buffer, Dispatch, Instance, Pipe, Pipeline, Plan, PlanError, PlannedOperation, PlannedReadout,
    resolve,
};
use crate::compute::ComputeError;
use crate::gpu::GpuContext;

/// A readout's pass compiled, with its counts.
pub(super) struct CompiledReadout {
    /// The operation it is counted after, as an index into [`Plan::operations`]: its own,
    /// or the one planned next where its own does not run (`Plan::host_readouts`).
    op: usize,
    /// Its operation and its instance's number ([`PlannedReadout::operation`]).
    operation: &'static str,
    instance: u32,
    id: &'static str,
    /// Its key in the plan ([`PlannedReadout::key`]).
    planned: u64,
    /// Its key: the plan's, joined by its places' block for a readout of places
    /// ([`placed_key`]).
    key: u64,
    /// Its entry point, as an index into the pipeline's compiled kernels.
    kernel: usize,
    uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    /// Its bind group with the edit cache as its operation's input, where the pipeline
    /// keeps one: a moved place's reading binds it, never copying the edit cache back
    /// (decision 139).
    from_edit: Option<wgpu::BindGroup>,
    workgroups: (u32, u32),
    counts: wgpu::Buffer,
    /// A readout of places' places (decision 139); `None` for a whole-image readout.
    places: Option<Places>,
    /// Whether a client asks for it.
    asked: bool,
    /// The key its counts were last recorded at, which a rebuilt pipeline keeps, so a
    /// readout of places asked again at the same places is not counted again.
    counted: Option<u64>,
    /// Whether its counts were recorded since the session last took them.
    fresh: bool,
}

/// A readout of places' block, as its pass binds it (decision 139).
struct Places {
    /// The uniform block, [`ReadoutPlace::block`].
    buffer: wgpu::Buffer,
    /// How many places its pass reads.
    count: u32,
    /// The block written to it last, which joins its readout's key.
    block: Vec<u8>,
}

/// A readout a render counts (decision 19): by its operation's ID, the instance's number
/// (decision 140) and its own, at `places`, each a box in its operation's input as the
/// pipe holds it (decision 139), none for a whole-image readout; more than the readout
/// reads is a mistake a debug build refuses, and those short of it are missed, reading
/// nothing.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Asked<'a> {
    pub(crate) operation: &'a str,
    pub(crate) instance: u32,
    pub(crate) readout: &'a str,
    pub(crate) places: &'a [ReadoutPlace],
}

impl<'a> Asked<'a> {
    /// A whole-image readout of the operation's first instance, or one of places at none.
    pub(crate) fn whole(operation: &'a str, readout: &'a str) -> Self {
        Self {
            operation,
            instance: 0,
            readout,
            places: &[],
        }
    }
}

/// A readout's key at its places (decision 139): its key in the plan, `planned`, joined by
/// its places' block for a readout of places, so a moved place counts again while a change
/// its counts do not depend on, a tone equalizer band, leaves it; a whole-image readout's is
/// its key in the plan.
fn placed_key(planned: u64, places: Option<&Places>) -> u64 {
    let Some(places) = places else {
        return planned;
    };
    let mut hasher = DefaultHasher::new();
    (planned, &places.block).hash(&mut hasher);
    hasher.finish()
}

/// A readout's counts recorded by a render, for the session to read back: its operation's
/// ID, the instance's number, its own, its key, and the buffer, `words` 32-bit words.
pub(crate) struct Counted {
    pub(crate) operation: &'static str,
    pub(crate) instance: u32,
    pub(crate) readout: &'static str,
    pub(crate) key: u64,
    pub(crate) counts: wgpu::Buffer,
}

/// The keys a pipeline's readouts were last counted at, by operation, instance and
/// readout, which the pipeline rebuilt for a new plan keeps.
pub(super) type CountedKeys = Vec<(&'static str, u32, &'static str, u64)>;

/// The whole dispatch of a readout's pass: it binds its buffers whole.
fn whole(op: &PlannedOperation, readout: &PlannedReadout) -> Dispatch {
    let height = readout.pass.size.map_or(op.output_desc.height, |s| s[1]);
    Dispatch {
        rows: [0, height],
        input: None,
        output: None,
    }
}

/// Compiles the readouts of `plan` over the pipeline's buffers, each with the key `counted`
/// last holds for it, and bound to the edit cache `edit` as its operation's input too.
pub(super) async fn compile(
    gpu: &GpuContext,
    plan: &Plan,
    kernels: &mut Kernels,
    image: impl Fn(Buffer) -> wgpu::Buffer,
    scratch: &[wgpu::Buffer],
    edit: Option<&wgpu::Buffer>,
    counted: &CountedKeys,
) -> Result<Vec<CompiledReadout>, ComputeError> {
    let mut compiled = Vec::new();
    for (index, op) in plan.operations.iter().enumerate() {
        for readout in &op.readouts {
            let pass = &readout.pass;
            let label = pass.entry_point;
            let kernel = kernels.get(gpu, readout.kernel, label, label).await?;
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
            let places = (readout.places > 0).then(|| {
                let block = ReadoutPlace::block(&[], readout.places);
                let buffer = (gpu.device).create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some(label),
                    contents: &block,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });
                Places {
                    buffer,
                    count: readout.places,
                    block,
                }
            });
            let (input, output) = (image(op.input), image(op.output));
            let resources = Resources {
                input: &input,
                output: &output,
                full_resolution: None,
                tables: &[],
                scratch: op.scratch.iter().map(|&i| &scratch[i]).collect(),
                readout: Some(&counts),
                places: places.as_ref().map(|places| &places.buffer),
            };
            let dispatch = whole(op, readout);
            let bound = |resources: &Resources| {
                bind_group(
                    gpu,
                    &kernels.compiled[kernel],
                    label,
                    pass,
                    &dispatch,
                    &uniform,
                    resources,
                )
            };
            let bind_group = bound(&resources);
            // The edit cache holds the input as the input's buffer does, from its start.
            let from_edit = edit.map(|edit| {
                bound(&Resources {
                    input: edit,
                    ..resources
                })
            });
            compiled.push(CompiledReadout {
                op: index,
                operation: readout.operation,
                instance: readout.instance,
                id: readout.id,
                planned: readout.key,
                key: placed_key(readout.key, places.as_ref()),
                kernel,
                uniform,
                bind_group,
                from_edit,
                workgroups: workgroups(op, pass, &dispatch),
                counts,
                places,
                asked: false,
                // Counted again where its key, at the places it is asked at next, differs.
                counted: (counted.iter())
                    .find(|&&(o, n, r, _)| {
                        (o, n, r) == (readout.operation, readout.instance, readout.id)
                    })
                    .map(|&(_, _, _, key)| key),
                fresh: false,
            });
        }
    }
    Ok(compiled)
}

impl Plan {
    /// Plans the readouts of `instance`, which the plan does not run, where it would run
    /// (decision 150): counted after the operation `at`, the first planned after its place,
    /// reading `at`'s input, which is what the instance would read; prepared at its
    /// parameters for that input, and keyed as its own readouts would be there. In the
    /// fitted viewport alone, outside its tiles, and only after the plan's first operation
    /// and before its end: elsewhere none.
    pub(crate) fn host_readouts(
        &mut self,
        at: usize,
        instance: &Instance,
    ) -> Result<(), PlanError> {
        let tiled = (self.tiled.as_ref()).is_some_and(|tiles| at < tiles.end);
        let viewport = matches!(self.pipe, Pipe::Viewport { .. });
        if !viewport || tiled || at == 0 || at >= self.operations.len() {
            return Ok(());
        }
        let before = &self.operations[at - 1];
        let (input, desc) = (before.key, before.output_desc);
        let operation = instance.operation;
        let params = resolve(instance, &self.image)?;
        let prepared = operation.prepare(&params, &self.image, &desc)?;
        let of = Of {
            manifest: operation.manifest(),
            kernel: operation.kernel(),
            instance: instance.number,
            own: false,
        };
        let host = &self.operations[at];
        let hosted = (prepared.readouts.into_iter())
            .map(|readout| planned_readout(input, &of, host, readout))
            .collect::<Result<Vec<_>, _>>()?;
        self.operations[at].readouts.extend(hosted);
        Ok(())
    }
}

impl CompiledReadout {
    /// Whether a render that runs its operation records it: asked, and its counts are not
    /// of its key.
    fn due(&self) -> bool {
        self.asked && self.counted != Some(self.key)
    }
}

impl Pipeline {
    /// Asks for the readouts `asked` names, by operation ID, instance and readout ID
    /// (decisions 19 and 140), each of places at its places (decision 139), and no other: a
    /// render records the asked ones whose key changed, a readout of places' moving with
    /// its places. A readout not asked keeps its places.
    pub(crate) fn ask_readouts(&mut self, gpu: &GpuContext, asked: &[Asked]) {
        for readout in &mut self.readouts {
            let (operation, instance) = (readout.operation, readout.instance);
            let found = (asked.iter()).find(|asked| {
                (asked.operation, asked.instance, asked.readout)
                    == (operation, instance, readout.id)
            });
            readout.asked = found.is_some();
            let Some(found) = found else {
                continue;
            };
            let Some(places) = &mut readout.places else {
                debug_assert!(
                    found.places.is_empty(),
                    "places for the whole-image readout {operation}.{}",
                    readout.id
                );
                continue;
            };
            let block = ReadoutPlace::block(found.places, places.count);
            if block != places.block {
                gpu.queue.write_buffer(&places.buffer, 0, &block);
                places.block = block;
                readout.key = placed_key(readout.planned, Some(places));
            }
        }
    }

    /// The index of the readout `readout` of instance `instance` of the operation
    /// `operation` among its readouts.
    fn readout_index(&self, operation: &str, instance: u32, readout: &str) -> Option<usize> {
        (self.readouts.iter())
            .position(|r| (r.operation, r.instance, r.id) == (operation, instance, readout))
    }

    /// The key of the readout `readout` of instance `instance` of the operation `operation`
    /// in its plan, at the places it was asked at last; `None` where the plan has none, that
    /// instance not planned.
    pub(crate) fn readout_key(&self, operation: &str, instance: u32, readout: &str) -> Option<u64> {
        let index = self.readout_index(operation, instance, readout)?;
        Some(self.readouts[index].key)
    }

    /// Counts the readout `readout` of instance `instance` of `operation` again at its key,
    /// as asked, though its counts are of it: they went to the ask before it moved to another
    /// instance and back, as the first instance planned changed (decision 140). One recorded
    /// and not yet taken is left to be read back.
    pub(crate) fn recount(&mut self, operation: &str, instance: u32, readout: &str) {
        let Some(index) = self.readout_index(operation, instance, readout) else {
            return;
        };
        let found = &mut self.readouts[index];
        if !found.fresh {
            found.counted = None;
        }
    }

    /// The operation a sample-only render runs to count an asked readout that no render has
    /// counted at its key ([`Self::sample`]), where one has none.
    pub(crate) fn owed_readout(&self) -> Option<usize> {
        self.owed_readout_after(None)
    }

    /// The first operation after `after`, in plan order, owing a readout
    /// ([`Self::owed_readout`]), so one a sample could not count, in the plan's tiles, holds
    /// back none after it.
    pub(crate) fn owed_readout_after(&self, after: Option<usize>) -> Option<usize> {
        self.readouts
            .iter()
            .filter(|readout| readout.due() && after < Some(readout.op))
            .map(|readout| readout.op)
            .min()
    }

    /// Whether a readout of the operation `op` is due: asked, and not counted at its key.
    pub(super) fn readouts_due(&self, op: usize) -> bool {
        self.readouts.iter().any(|r| r.op == op && r.due())
    }

    /// Records the due readouts of the operation `op`, whose passes were just recorded, or
    /// whose input and whole-image results a sample-only render left in place: each counts
    /// buffer cleared, then its pass, reading `op`'s input from the edit cache with
    /// `from_edit`, where the edit cache holds it (decision 139).
    pub(super) fn record_readouts(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        op: usize,
        from_edit: bool,
    ) {
        let due = self.readouts.iter().filter(|r| r.op == op && r.due());
        for readout in due {
            let bind_group = if from_edit {
                readout.from_edit.as_ref().expect("an edit cache")
            } else {
                &readout.bind_group
            };
            encoder.clear_buffer(&readout.counts, 0, None);
            let mut compute = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some(readout.id),
                timestamp_writes: None,
            });
            compute.set_pipeline(self.kernels.compiled[readout.kernel].pipeline());
            compute.set_bind_group(0, bind_group, &[]);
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
        (self.readouts.iter_mut())
            .filter_map(|readout| std::mem::take(&mut readout.fresh).then_some(&*readout))
            .map(|readout| Counted {
                operation: readout.operation,
                instance: readout.instance,
                readout: readout.id,
                // The key its counts were recorded at, never one a later ask moved.
                key: readout.counted.unwrap_or(readout.key),
                counts: readout.counts.clone(),
            })
            .collect()
    }

    /// The keys its readouts were counted at, for the pipeline rebuilt for a new plan.
    pub(super) fn counted_keys(&self) -> CountedKeys {
        (self.readouts.iter())
            .filter_map(|readout| {
                let counted = readout.counted?;
                Some((readout.operation, readout.instance, readout.id, counted))
            })
            .collect()
    }

    /// Takes `plan`'s readouts in place, a plan of the same shape ([`Plan::same_shape`]):
    /// each one's uniforms, key and workgroups, its places kept.
    pub(super) fn update_readouts(&mut self, gpu: &GpuContext, plan: &Plan) {
        let planned =
            (plan.operations.iter()).flat_map(|op| op.readouts.iter().map(move |r| (op, r)));
        for (compiled, (op, readout)) in self.readouts.iter_mut().zip(planned) {
            gpu.queue
                .write_buffer(&compiled.uniform, 0, &readout_block(op, readout));
            compiled.planned = readout.key;
            compiled.key = placed_key(readout.key, compiled.places.as_ref());
            compiled.workgroups = workgroups(op, &readout.pass, &whole(op, readout));
        }
    }
}

#[cfg(test)]
mod tests;
