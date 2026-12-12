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

//! Readouts in the session (decision 19; `docs/engine.md`, Readouts): the readouts a client
//! asks for by tool, resolved to their operations; their counts read back after the render
//! that counted them, decoded by their operation and sent as [`Event::Readout`]; a count
//! owed with no render made by a render from the newest cache point before the operation;
//! and their failure, which turns them off for the session, never the frame.

use apertrust_plugin::ReadoutValue;
use apertrust_tools::{OperationReadout, ProcessingTool};

use super::{Engine, Event, ReadoutId, ReadoutReading, SessionError};
use crate::compute::ComputeError;
use crate::gpu::GpuContext;
use crate::pipeline::{Asked, Pipeline};
use crate::readback::Readback;

/// The readouts asked for, and whether they failed, which turns them off for the session.
#[derive(Default)]
pub(super) struct Readouts {
    /// Every readout a client has asked for this photo, asked now or not, so one asked
    /// again whose reading is current is sent again with no count.
    readouts: Vec<Readout>,
    /// Whether they failed, which turns them off for the session.
    failed: bool,
    /// Whether the render under way runs without them, after one with them failed.
    suspended: bool,
    /// Whether the render under way records a count, which its failure blames first.
    pub(super) recording: bool,
}

/// One readout a client asked for, resolved through its tool's definition.
struct Readout {
    id: ReadoutId,
    operation: &'static str,
    readout: &'static str,
    /// Whether the client asks for it now.
    asked: bool,
    /// Whether it was asked again since the last step, its reading to be sent again.
    again: bool,
    /// The key of its latest count, on its way or arrived.
    key: Option<u64>,
    /// The counts buffer of its latest count, which a count waiting for a staging buffer
    /// is copied from.
    counts: Option<wgpu::Buffer>,
    /// Its readback, made with its first count.
    readback: Option<Readback<Counted>>,
    /// The value sent last: `Some(None)` where `None` was.
    sent: Option<Option<ReadoutValue>>,
}

/// A count on its way back: the frame it was counted for.
struct Counted {
    through: u64,
}

impl Readouts {
    /// Whether a reading is on its way, so the thread looks at the GPU between commands.
    pub(super) fn reading(&self) -> bool {
        (self.readouts.iter())
            .filter_map(|readout| readout.readback.as_ref())
            .any(Readback::pending)
    }

    /// The value of `tool`'s readout `declared` where its reading is current: of its
    /// latest count, at the key `pipeline` plans it at now, arrived (decision 107).
    pub(super) fn current(
        &self,
        tool: &str,
        declared: &OperationReadout,
        pipeline: &Pipeline,
    ) -> Option<&ReadoutValue> {
        let readout = (self.readouts.iter())
            .find(|readout| readout.id.tool == tool && readout.id.readout == declared.id)?;
        let key = pipeline.readout_key(readout.operation, readout.readout)?;
        let arrived = (readout.readback.as_ref()).is_none_or(|readback| !readback.pending());
        if self.failed || !arrived || readout.key != Some(key) {
            return None;
        }
        readout.sent.as_ref()?.as_ref()
    }

    /// The readouts a render counts, by operation and readout: those asked, while they
    /// have not failed and the render is not one without them.
    pub(super) fn counting(&self) -> Vec<Asked<'static>> {
        if self.failed || self.suspended {
            return Vec::new();
        }
        (self.readouts.iter())
            .filter(|readout| readout.asked)
            .map(|readout| Asked::whole(readout.operation, readout.readout))
            .collect()
    }

    /// Asks for `asked` and no other, each resolved through the tool it names among
    /// `tools`; the first that no tool declares, refused, the others asked.
    fn ask(
        &mut self,
        asked: Vec<ReadoutId>,
        tools: &[&dyn ProcessingTool],
    ) -> Result<(), SessionError> {
        let mut refused = None;
        for readout in &mut self.readouts {
            readout.asked = false;
        }
        for id in asked {
            let declared = (tools.iter())
                .find(|tool| tool.definition().tool.id == id.tool)
                .and_then(|tool| {
                    (tool.definition().readouts.iter()).find(|declared| declared.id == id.readout)
                });
            let Some(declared) = declared else {
                refused.get_or_insert(SessionError::UnknownReadout {
                    tool: id.tool,
                    readout: id.readout,
                });
                continue;
            };
            match self.readouts.iter_mut().find(|readout| readout.id == id) {
                Some(readout) => {
                    readout.again |= !readout.asked;
                    readout.asked = true;
                }
                None => self.readouts.push(Readout {
                    id,
                    operation: declared.operation,
                    readout: declared.id,
                    asked: true,
                    again: false,
                    key: None,
                    counts: None,
                    readback: None,
                    sent: None,
                }),
            }
        }
        refused.map_or(Ok(()), Err)
    }

    /// Forgets every count and reading, as the photo they measure leaves or a GPU error
    /// leaves the pipeline to be built again: those on their way are dropped with their
    /// readback, so none keeps the session polling, and each asked is counted again.
    pub(super) fn forget(&mut self) {
        for readout in &mut self.readouts {
            (readout.key, readout.counts, readout.readback, readout.sent) =
                (None, None, None, None);
        }
    }

    /// Turns the readouts off for the rest of the session, reporting why once: the frames
    /// go on without them.
    pub(super) fn fail(&mut self, error: String, events: &mut Vec<Event>) {
        tracing::error!(target: "pipe", "readouts off: {error}");
        self.forget();
        self.failed = true;
        events.push(Event::Failed(SessionError::Readouts(error)));
    }

    /// Asks `pipeline`, the viewport's, for the readouts a render counts now: none in a
    /// render at a slider drag's lower scale, so no reading is of a lowered plan (decision
    /// 132). Notes whether the render records a count.
    pub(super) fn ask_pipeline(
        &mut self,
        gpu: &GpuContext,
        pipeline: &mut Pipeline,
        lowered: bool,
    ) {
        let counting = if lowered { Vec::new() } else { self.counting() };
        pipeline.ask_readouts(gpu, &counting);
        self.recording = pipeline.owed_readout().is_some();
    }
}

impl Engine {
    /// [`super::Command::Readouts`].
    pub(super) fn ask_readouts(&mut self, asked: Vec<ReadoutId>) -> Result<(), SessionError> {
        self.readouts.ask(asked, &self.tools)
    }

    /// Runs `render` without the readouts, after a render with them failed.
    pub(super) fn without_readouts<T>(&mut self, render: impl FnOnce(&mut Self) -> T) -> T {
        self.readouts.suspended = true;
        let rendered = render(self);
        self.readouts.suspended = false;
        rendered
    }

    /// Reads back the counts the viewport's renders recorded since the last call, each in a
    /// submission of its own after them, for the frame `through`.
    pub(super) fn read_back_readouts(&mut self, through: u64, events: &mut Vec<Event>) {
        let Some(pipeline) = (self.open.as_mut()).and_then(|open| open.viewport.pipeline.as_mut())
        else {
            return;
        };
        let counted = pipeline.take_counted();
        if counted.is_empty() || self.readouts.failed {
            return;
        }
        let (_, error) = self.caught(|engine| {
            for counted in counted {
                let Some(readout) = (engine.readouts.readouts.iter_mut())
                    .find(|r| (r.operation, r.readout) == (counted.operation, counted.readout))
                else {
                    continue;
                };
                let bytes = counted.counts.size();
                let readback = (readout.readback)
                    .get_or_insert_with(|| Readback::new(&engine.gpu, counted.readout, bytes));
                let encoder = engine
                    .gpu
                    .device
                    .create_command_encoder(&Default::default());
                let counts = &counted.counts;
                readback.submit(
                    &engine.gpu,
                    encoder,
                    Counted { through },
                    bytes,
                    |encoder, staging, bytes| {
                        encoder.copy_buffer_to_buffer(counts, 0, staging, 0, bytes);
                    },
                );
                readout.key = Some(counted.key);
                readout.counts = Some(counted.counts);
            }
        });
        if let Some(error) = error {
            self.readouts.fail(error, events);
        }
    }

    /// The readings that have arrived, never waiting, each decoded by its operation.
    pub(super) fn readout_readings(&mut self) -> Vec<Event> {
        if !self.readouts.reading() {
            return Vec::new();
        }
        let mut events = Vec::new();
        let mut failed = None;
        let operations = self.operations;
        for readout in &mut self.readouts.readouts {
            let (Some(readback), Some(counts)) = (&mut readout.readback, &readout.counts) else {
                continue;
            };
            let operation = (operations.iter()).find(|op| op.manifest().id == readout.operation);
            let name = readout.readout;
            let mut arrived = Vec::new();
            let polled: Result<(), ComputeError> = readback.poll(
                &self.gpu,
                |encoder, staging, bytes| {
                    encoder.copy_buffer_to_buffer(counts, 0, staging, 0, bytes);
                },
                |counted, bytes| {
                    let words: Vec<u32> = (bytes.as_chunks::<4>().0.iter())
                        .map(|&word| u32::from_le_bytes(word))
                        .collect();
                    let value = operation.and_then(|op| op.readout(name, &words));
                    arrived.push((counted.through, value));
                },
            );
            for (through, value) in arrived {
                readout.sent = Some(value.clone());
                events.push(Event::Readout(ReadoutReading {
                    tool: readout.id.tool.clone(),
                    readout: readout.id.readout.clone(),
                    through,
                    value,
                }));
            }
            if let Err(error) = polled {
                failed = Some(error.to_string());
            }
        }
        if let Some(error) = failed {
            self.readouts.fail(error, &mut events);
        }
        events
    }

    /// After a turn's commands and frame: for each readout asked, `None` where its
    /// operation is not planned and the client was not told so; its reading again where it
    /// was asked again and is current; and, where one asked has no count at its key, a
    /// render from the newest cache point before its operation that counts it, the frame
    /// unchanged.
    pub(super) fn read_out_alone(&mut self, events: &mut Vec<Event>) {
        if self.readouts.failed || self.lowered() {
            return;
        }
        // The frame shown, which a count with no render is of.
        let through = (self.display.as_ref()).map_or(self.applied, |display| display.through);
        let Some(open) = &mut self.open else {
            return;
        };
        let path = open.sidecar.path.with_extension("");
        let Some(pipeline) = open.viewport.pipeline.as_mut() else {
            return;
        };
        if !pipeline.rendered() {
            return;
        }
        for readout in (self.readouts.readouts.iter_mut()).filter(|readout| readout.asked) {
            let again = std::mem::take(&mut readout.again);
            let key = pipeline.readout_key(readout.operation, readout.readout);
            let value = match (key, &readout.sent) {
                (None, Some(None)) => continue,
                // Its operation left the plan: a count still on its way is of the plan before.
                (None, _) => {
                    (readout.key, readout.counts, readout.readback) = (None, None, None);
                    None
                }
                (Some(key), Some(sent)) if again && readout.key == Some(key) => sent.clone(),
                (Some(_), _) => continue,
            };
            readout.sent = Some(value.clone());
            events.push(Event::Readout(ReadoutReading {
                tool: readout.id.tool.clone(),
                readout: readout.id.readout.clone(),
                through,
                value,
            }));
        }
        self.readouts.ask_pipeline(&self.gpu, pipeline, false);
        let Some(op) = pipeline.owed_readout() else {
            return;
        };
        // A still reading what the render writes stops before it.
        (self.thumbnails.rendered).before_sample(&path, &self.jobs.control, pipeline, (op, true));
        let (sampled, error) = self.caught(|engine| {
            let pipeline = (engine.open.as_mut()).and_then(|open| open.viewport.pipeline.as_mut());
            pipeline.is_some_and(|pipeline| pipeline.sample(&engine.gpu, op, true, |_, _, _| {}))
        });
        if let Some(error) = error {
            // A count the GPU refused: the readouts off, the next frame rendered from
            // scratch.
            self.readouts.fail(error, events);
            if let Some(open) = &mut self.open {
                open.viewport.pipeline = None;
                open.viewport.detail = None;
            }
            return;
        }
        if sampled {
            self.read_back_readouts(through, events);
        }
    }
}
