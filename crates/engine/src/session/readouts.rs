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
//! asks for by tool, resolved to their operations, each read at the input of its
//! operation's first instance planned, for a tool over several instances its input
//! (decision 140), or for a tool that reads where its operation would run while none of it
//! runs, there, the plan holding the readout after the operation planned next ([`host`],
//! decision 150); their counts read back after the render that counted them, decoded by
//! their operation and sent as [`Event::Readout`]; a count owed with no render made by a
//! render from the newest cache point before the operation; and their failure, which turns
//! them off for the session, never the frame.
//!
//! Beside the clients' readouts, the session's own ask for a reading Adjust photo mode
//! (decision 139): its readout at its places, the pointer's and the fixed one, given in the
//! original image's coordinates, the pointer's mapped back from the photo as each plan is
//! made, and mapped into the operation's input as each plan holds it ([`ModeAsk`]), counted where a place moved with no edit by a sample-only render that
//! runs none of the operation's own passes, its readings going into the `PhotoMode` fact
//! ([`ModeRead`]), never [`Event::Readout`].

use apertrust_plugin::{
    ImageContext, Operation, ParamValues, PlaceStats, ReadoutPlace, ReadoutValue,
};
use apertrust_tools::{NoReading, OperationReadout, ProcessingTool};

use super::{Engine, Event, ReadoutId, ReadoutReading, SessionError, photo_mode, pickers};
use crate::compute::ComputeError;
use crate::edit::{self, Edit};
use crate::gpu::GpuContext;
use crate::picker::{self, Geometries, Place};
use crate::pipeline::{Asked, Instance, Pipeline, Plan};
use crate::readback::Readback;

/// The readouts asked for, and whether they failed, which turns them off for the session.
#[derive(Default)]
pub(super) struct Readouts {
    /// Every readout a client has asked for this photo, asked now or not, so one asked
    /// again whose reading is current is sent again with no count.
    readouts: Vec<Readout>,
    /// The reading Adjust photo mode's readout, made as the first such mode turns on and
    /// kept, so a place asked again where it was counted last shows that reading, which
    /// the pipeline does not count again.
    mode: Option<ModeAsk>,
    /// Whether they failed, which turns them off for the session.
    failed: bool,
    /// Whether the render under way runs without them, after one with them failed.
    suspended: bool,
    /// Whether the render under way records a count, which its failure blames first.
    pub(super) recording: bool,
}

/// Where a tool's readouts stand ([`Readouts::readings`]).
pub(super) enum Readings<'a> {
    /// Every one current, by id.
    Current(Vec<(&'static str, &'a ReadoutValue)>),
    /// One yet to be counted, or on its way.
    Pending,
    /// One that never will be: each one's value where current, else why it cannot come, as
    /// the client is told ([`ReadoutReading::reading`]).
    Absent(Vec<(&'static str, Result<&'a ReadoutValue, NoReading>)>),
}

/// One readout a client asked for, resolved through its tool's definition.
struct Readout {
    id: ReadoutId,
    operation: &'static str,
    readout: &'static str,
    /// The instance the plan last resolved counts it at ([`counted_at`]): `None` while no
    /// instance of its operation is planned, nor its readout where one would run
    /// ([`host`]).
    at: Option<u32>,
    /// Whether the client asks for it now.
    asked: bool,
    /// Whether an auto adjust's compute holds it asked while the run lasts, which the
    /// client's own asks leave alone ([`Readouts::ask_run`]).
    run: bool,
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
    /// Whether the reading sent last said none can come as its operation's input is over
    /// one binding ([`ReadoutReading::too_large`]).
    too_large: bool,
}

/// A count on its way back: the frame it was counted for, the key it was counted at, and
/// for the reading photo mode's, the boxes in its operation's input it was counted at.
struct Counted {
    through: u64,
    key: u64,
    boxes: [ReadoutPlace; 2],
}

/// The session's own ask for a reading Adjust photo mode's readout (decision 139), at its
/// places, the pointer's and the fixed one, in that order.
struct ModeAsk {
    /// Its counts and its readback, `id` naming its tool and the readout, `asked` while a
    /// place is given; its `sent` and `again` unused.
    readout: Readout,
    /// The places it was last asked at, in the original image's coordinates.
    places: [Option<Place>; 2],
    /// Each as a point in its operation's input, as the plan it was last asked of holds it,
    /// [`ReadoutPlace::Missed`] where none is given, it misses the image or the operation
    /// is not planned.
    boxes: [ReadoutPlace; 2],
    /// Its newest reading arrived.
    read: Option<ModeRead>,
}

/// A reading Adjust photo mode's newest reading (decision 139): the boxes in its
/// operation's input it was counted at, what it read at each, every command the session had
/// applied as it counted it, and the key it was counted at, which tells whether it is
/// current ([`Readouts::mode_current`]).
#[derive(Debug, Clone, Copy)]
pub(super) struct ModeRead {
    pub(super) through: u64,
    pub(super) key: u64,
    pub(super) boxes: [ReadoutPlace; 2],
    pub(super) stats: [Option<PlaceStats>; 2],
}

/// The instance of `operation` a plan counts its readouts at, `planned` the plan's
/// operations' ids and instances in the order they run ([`planned`]) (decision 140): the
/// first planned, whose input is the input of a tool over several instances, as nothing
/// runs between the tool's slot and it; `None` where none is.
pub(super) fn counted_at<'a>(
    mut planned: impl Iterator<Item = (&'a str, u32)>,
    operation: &str,
) -> Option<u32> {
    planned.find_map(|(id, instance)| (id == operation).then_some(instance))
}

/// The ids and instances of `plan`'s operations in the order they run, each after the
/// instances whose readouts it counts where they would run, which read its input
/// ([`host`]).
fn planned(plan: &Plan) -> impl Iterator<Item = (&'static str, u32)> + '_ {
    (plan.operations.iter()).flat_map(|op| {
        let hosted = (op.readouts.iter())
            .map(|readout| (readout.operation, readout.instance))
            .filter(move |&of| of != (op.id, op.instance));
        hosted.chain([(op.id, op.instance)])
    })
}

/// The tools `edit` has on that read where their operation would run
/// ([`pickers::reads_unplanned`]), whose readouts [`host`] plans.
pub(super) fn reading<'t>(
    edit: &Edit,
    tools: &[&'t dyn ProcessingTool],
) -> Vec<&'t dyn ProcessingTool> {
    (tools.iter().copied())
        .filter(|&tool| pickers::reads_unplanned(tool) && edit.is_on(tool))
        .collect()
}

/// Plans in `plan`, the fitted viewport's, the readouts of each tool of `reading`
/// ([`reading`]) while it runs none of its operation, Levels at its defaults
/// (decision 150): each readout's operation, as its first instance would be at its
/// defaults, counted after the first operation planned after its place in `order`, the
/// edit's ([`edit::Bound::order`]), whose input it reads, as its pickers read there
/// ([`pickers::place`]), at the slot its tool places it (decision 151). One already
/// planned is left as it is, and one that cannot be planned is left out, logged: its tool
/// then draws none.
pub(super) fn host(
    plan: &mut Plan,
    reading: &[&dyn ProcessingTool],
    operations: &[&dyn Operation],
    order: &[&'static str],
) {
    let order = pickers::order_of(order, true);
    for &tool in reading {
        for declared in tool.definition().readouts {
            let id = declared.operation;
            if counted_at(planned(plan), id).is_some() {
                continue;
            }
            let Some(&operation) = (operations.iter()).find(|op| op.manifest().id == id) else {
                continue;
            };
            let ran = (plan.operations.iter()).map(|op| (op.id, op.instance));
            let Some(at) = pickers::place(ran, id, 0, order) else {
                continue;
            };
            let instance = Instance {
                operation,
                params: ParamValues::new(),
                number: 0,
                second_slot: false,
            };
            if let Err(error) = plan.host_readouts(at, &instance) {
                tracing::error!(target: "pipe", "{id}: its readouts left out: {error}");
            }
        }
    }
}

impl Readout {
    /// A readout asked by `id`, of `operation`'s `readout` at its first instance, never
    /// counted.
    fn new(id: ReadoutId, operation: &'static str, readout: &'static str) -> Self {
        Self {
            id,
            operation,
            readout,
            at: Some(0),
            asked: false,
            run: false,
            again: false,
            key: None,
            counts: None,
            readback: None,
            sent: None,
            too_large: false,
        }
    }

    /// Whether a render counts it: the client asks for it, or a run does.
    fn wanted(&self) -> bool {
        self.asked || self.run
    }

    /// Whether its readings are sent to the client: not those of one only a run holds,
    /// which the session reads alone.
    fn tells(&self) -> bool {
        self.asked || !self.run
    }

    /// Its key in `pipeline`, where the plan last resolved counts it.
    fn key(&self, pipeline: &Pipeline) -> Option<u64> {
        pipeline.readout_key(self.operation, self.at?, self.readout)
    }

    /// Whether it cannot be counted in `pipeline` for its input's size: it has no key there,
    /// and the plan holds the instance the plan last resolved counts it at with its readouts
    /// left out, its input over one binding
    /// ([`crate::pipeline::PlannedOperation::readouts_too_large`]).
    fn too_large(&self, pipeline: &Pipeline) -> bool {
        self.key(pipeline).is_none()
            && self.at.is_some_and(|at| {
                (pipeline.plan().operations.iter())
                    .any(|op| (op.id, op.instance) == (self.operation, at) && op.readouts_too_large)
            })
    }

    /// Where `plan` counts it ([`counted_at`]); a count of another place, on its way or
    /// arrived, is not of it, so it is counted again there.
    fn resolve(&mut self, plan: &Plan) {
        let at = counted_at(planned(plan), self.operation);
        if at != self.at {
            (self.key, self.counts, self.readback) = (None, None, None);
            self.at = at;
        }
    }
}

/// `places`, in the original image's coordinates, as points in the input of `operation` as
/// `plan`, of `instances` over `image`, holds it: each mapped forward through every
/// geometry before the operation, then boxed as a picker's point is
/// ([`picker::boxed`]), the pixel it falls in; [`ReadoutPlace::Missed`] where none is
/// given, it is an area, which no reading mode fixes, it misses the input, or the
/// operation is not planned, as while its tool is off.
fn boxes(
    operation: &str,
    places: [Option<Place>; 2],
    plan: &Plan,
    instances: &[Instance],
    image: &ImageContext,
) -> [ReadoutPlace; 2] {
    let missed = [ReadoutPlace::Missed; 2];
    let planned = (plan.operations.iter()).position(|planned| planned.id == operation);
    let before =
        (instances.iter()).position(|instance| instance.operation.manifest().id == operation);
    let (Some(op), Some(before)) = (planned, before) else {
        return missed;
    };
    let Ok(upstream) = Geometries::of(&instances[..before], image) else {
        return missed;
    };
    let input = match op.checked_sub(1) {
        Some(before) => plan.operations[before].output_desc,
        None => plan.input,
    };
    places.map(|place| {
        let Some(place @ Place::Point(_)) = place else {
            return ReadoutPlace::Missed;
        };
        match picker::boxed(place.region(&upstream), &input, image) {
            Some([left, top, _, _]) => ReadoutPlace::Point([left, top]),
            None => ReadoutPlace::Missed,
        }
    })
}

impl Readouts {
    /// Whether a reading is on its way, so the thread looks at the GPU between commands.
    pub(super) fn reading(&self) -> bool {
        (self.readouts.iter())
            .chain(self.mode.iter().map(|mode| &mode.readout))
            .filter_map(|readout| readout.readback.as_ref())
            .any(Readback::pending)
    }

    /// The reading Adjust photo mode on's readout, by its tool's id, its operation and the
    /// readout, or none (decision 139): made as the first turns on, its places cleared as
    /// one turns on or off, its last reading kept.
    pub(super) fn set_mode(&mut self, mode: Option<(&'static str, &'static str, &'static str)>) {
        if let Some((tool, operation, readout)) = mode
            && (self.mode.as_ref()).is_none_or(|mode| {
                (mode.readout.operation, mode.readout.readout) != (operation, readout)
            })
        {
            let id = ReadoutId {
                tool: tool.to_owned(),
                readout: readout.to_owned(),
            };
            self.mode = Some(ModeAsk {
                readout: Readout::new(id, operation, readout),
                places: [None; 2],
                boxes: [ReadoutPlace::Missed; 2],
                read: None,
            });
        }
        if let Some(mode) = &mut self.mode {
            mode.places = [None; 2];
            mode.boxes = [ReadoutPlace::Missed; 2];
            mode.readout.asked = false;
        }
    }

    /// Asks the reading photo mode's readout at `places`, the pointer's and the fixed one in
    /// the original image's coordinates, each mapped into its operation's input as `plan`,
    /// of `instances` over `image`, holds it ([`boxes`]); asked while a place is given.
    pub(super) fn place_mode(
        &mut self,
        places: [Option<Place>; 2],
        plan: &Plan,
        instances: &[Instance],
        image: &ImageContext,
    ) {
        let Some(mode) = &mut self.mode else {
            return;
        };
        mode.places = places;
        mode.readout.asked = places.iter().any(Option::is_some);
        mode.boxes = boxes(mode.readout.operation, places, plan, instances, image);
    }

    /// Whether the reading photo mode has a place among `places`, the pointer's and the
    /// fixed one, other than those it was last asked at, so not asked yet.
    fn mode_moved(&self, places: [Option<Place>; 2]) -> bool {
        (self.mode.as_ref())
            .is_some_and(|mode| mode.places != places && places.iter().any(Option::is_some))
    }

    /// The reading photo mode's places as boxes in its operation's input, as last asked.
    #[cfg(test)]
    pub(super) fn mode_boxes(&self) -> Option<[ReadoutPlace; 2]> {
        self.mode.as_ref().map(|mode| mode.boxes)
    }

    /// Whether the reading photo mode's readout is asked of `operation`, which a
    /// sample-only render then counts without the operation's output (decision 139).
    fn mode_asked_of(&self, operation: &str) -> bool {
        (self.mode.as_ref())
            .is_some_and(|mode| mode.readout.asked && mode.readout.operation == operation)
    }

    /// The reading photo mode's newest reading of `operation`'s `readout`, where one has
    /// arrived since the photo opened.
    pub(super) fn mode_read(&self, operation: &str, readout: &str) -> Option<&ModeRead> {
        let mode = self.mode.as_ref()?;
        let ours = (mode.readout.operation, mode.readout.readout) == (operation, readout);
        if self.failed || !ours {
            return None;
        }
        mode.read.as_ref()
    }

    /// Whether the newest reading is of `place`, the reading photo mode's place `index`:
    /// the place it was last asked at, whose box then is the one the reading was counted
    /// at, so a move within one pixel keeps the reading and a move past it hides it.
    pub(super) fn read_at(&self, index: usize, place: Place) -> bool {
        self.mode.as_ref().is_some_and(|mode| {
            mode.places[index] == Some(place)
                && (mode.read.as_ref()).is_some_and(|read| read.boxes[index] == mode.boxes[index])
        })
    }

    /// The reading photo mode's newest reading of `operation`'s `readout` where it is
    /// current: counted at the key `pipeline` plans it at now, as [`Self::current`] is for a
    /// client's (decision 139). A place moved since is not asked yet, so its caller checks
    /// the place too ([`Self::read_at`]).
    pub(super) fn mode_current(
        &self,
        operation: &str,
        readout: &str,
        pipeline: &Pipeline,
    ) -> Option<&ModeRead> {
        let read = self.mode_read(operation, readout)?;
        (pipeline.readout_key(operation, 0, readout) == Some(read.key)).then_some(read)
    }

    /// The value of `tool`'s readout `declared` where its reading is current: of its
    /// latest count, at the key `pipeline` plans it at now, arrived (decision 107).
    pub(super) fn current(
        &self,
        tool: &str,
        declared: &OperationReadout,
        pipeline: &Pipeline,
    ) -> Option<&ReadoutValue> {
        let readout = self.readout(tool, declared)?;
        let key = readout.key(pipeline)?;
        let arrived = (readout.readback.as_ref()).is_none_or(|readback| !readback.pending());
        if self.failed || !arrived || readout.key != Some(key) {
            return None;
        }
        readout.sent.as_ref()?.as_ref()
    }

    /// Holds every readout of `tool` asked for an auto adjust's compute, until
    /// [`Self::drop_run`]: the client's own asks stay as they were, and its readings are
    /// sent only for what it asked.
    pub(super) fn ask_run(&mut self, tool: &dyn ProcessingTool) {
        let tool_id = tool.definition().tool.id;
        for declared in tool.definition().readouts {
            let id = ReadoutId {
                tool: tool_id.to_owned(),
                readout: declared.id.to_owned(),
            };
            match self.readouts.iter_mut().find(|readout| readout.id == id) {
                Some(readout) => readout.run = true,
                None => self.readouts.push(Readout {
                    run: true,
                    at: None,
                    ..Readout::new(id, declared.operation, declared.id)
                }),
            }
        }
    }

    /// Lets go of what [`Self::ask_run`] held: a readout the client did not ask for is no
    /// longer counted.
    pub(super) fn drop_run(&mut self) {
        for readout in &mut self.readouts {
            readout.run = false;
        }
    }

    /// Where `tool`'s `declared` readouts stand for a compute of its own: each current
    /// ([`Self::current`]), one still to be counted or to arrive, or one that never will
    /// be: the readouts failed, its operation is not planned, or its count decodes to
    /// nothing. `pipeline` is the viewport's, its plan resolved ([`Self::resolve`]) since
    /// the last edit was rendered.
    pub(super) fn readings<'a>(
        &'a self,
        tool: &str,
        declared: &'static [OperationReadout],
        pipeline: &Pipeline,
    ) -> Readings<'a> {
        let mut current = Vec::new();
        for each in declared {
            match self.current(tool, each, pipeline) {
                Some(value) => current.push((each.id, value)),
                None if self.coming(tool, each, pipeline) => return Readings::Pending,
                None => return Readings::Absent(self.absent(tool, declared, pipeline)),
            }
        }
        Readings::Current(current)
    }

    /// The reading of each of `tool`'s `declared` readouts where one never will come: its
    /// value where current, else why it cannot come ([`Self::no_reading`]), each its own.
    fn absent<'a>(
        &'a self,
        tool: &str,
        declared: &'static [OperationReadout],
        pipeline: &Pipeline,
    ) -> Vec<(&'static str, Result<&'a ReadoutValue, NoReading>)> {
        (declared.iter())
            .map(|declared| {
                let reading = (self.current(tool, declared, pipeline))
                    .ok_or_else(|| self.no_reading(tool, declared, pipeline));
                (declared.id, reading)
            })
            .collect()
    }

    /// Whether a reading of `tool`'s readout `declared`, not current, may still become
    /// so: it is planned, and its count is not yet made, on its way, or not at the key
    /// planned now. Not where the readouts failed, or the latest count arrived decoded to
    /// nothing.
    fn coming(&self, tool: &str, declared: &OperationReadout, pipeline: &Pipeline) -> bool {
        if self.failed {
            return false;
        }
        self.readout(tool, declared).is_some_and(|readout| {
            let Some(key) = readout.key(pipeline) else {
                return false;
            };
            let on_its_way = (readout.readback.as_ref()).is_some_and(Readback::pending);
            on_its_way || readout.key != Some(key) || readout.sent.is_none()
        })
    }

    /// Why a reading of `tool`'s readout `declared` that will never come does not, as the
    /// client is told: its operation's input is too large to count ([`Readout::too_large`]),
    /// or else it is not planned.
    fn no_reading(
        &self,
        tool: &str,
        declared: &OperationReadout,
        pipeline: &Pipeline,
    ) -> NoReading {
        let too_large =
            (self.readout(tool, declared)).is_some_and(|readout| readout.too_large(pipeline));
        if too_large {
            NoReading::TooLarge
        } else {
            NoReading::NotPlanned
        }
    }

    /// `tool`'s readout `declared`, where a client or a run asked for it.
    fn readout(&self, tool: &str, declared: &OperationReadout) -> Option<&Readout> {
        (self.readouts.iter())
            .find(|readout| readout.id.tool == tool && readout.id.readout == declared.id)
    }

    /// The readouts a render counts, by operation and readout: those asked, the reading
    /// photo mode's at its places among them, while they have not failed and the render is
    /// not one without them.
    pub(super) fn counting(&self) -> Vec<Asked<'_>> {
        if self.failed || self.suspended {
            return Vec::new();
        }
        let mode = (self.mode.iter())
            .filter(|mode| mode.readout.asked)
            .map(|mode| Asked {
                places: &mode.boxes,
                ..Asked::whole(mode.readout.operation, mode.readout.readout)
            });
        (self.readouts.iter())
            .filter(|readout| readout.wanted())
            .filter_map(|readout| {
                Some(Asked {
                    instance: readout.at?,
                    ..Asked::whole(readout.operation, readout.readout)
                })
            })
            .chain(mode)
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
                    asked: true,
                    at: None,
                    ..Readout::new(id, declared.operation, declared.id)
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
            readout.run = false;
        }
        if let Some(mode) = &mut self.mode {
            let readout = &mut mode.readout;
            (readout.key, readout.counts, readout.readback) = (None, None, None);
            mode.read = None;
        }
    }

    /// The readouts that a count of instance `instance` of `operation` counting `readout` is
    /// of: the reading photo mode's, with the places it was last asked at, where it is;
    /// else every one asked that the plan last resolved there, each tool's, as White
    /// balance's and Colour calibration's `chroma_grid` share one count (decision 156).
    fn counted_mut(
        &mut self,
        operation: &str,
        instance: u32,
        readout: &str,
    ) -> Vec<(&mut Readout, Option<[ReadoutPlace; 2]>)> {
        let found =
            |r: &Readout| (r.operation, r.at, r.readout) == (operation, Some(instance), readout);
        if let Some(mode) = self.mode.as_mut().filter(|mode| found(&mode.readout)) {
            return vec![(&mut mode.readout, Some(mode.boxes))];
        }
        (self.readouts.iter_mut())
            .filter(|r| r.wanted() && found(r))
            .map(|client| (client, None))
            .collect()
    }

    /// Resolves each readout a client or a run asked for to where `plan` counts it
    /// ([`counted_at`]).
    pub(super) fn resolve(&mut self, plan: &Plan) {
        for readout in &mut self.readouts {
            readout.resolve(plan);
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
    /// render `approximate`, at a slider drag's lower scale or frozen, so no reading is of
    /// a lowered or frozen plan (decisions 132 and 176). Notes whether the render records
    /// a count.
    pub(super) fn ask_pipeline(
        &mut self,
        gpu: &GpuContext,
        pipeline: &mut Pipeline,
        approximate: bool,
    ) {
        self.resolve(pipeline.plan());
        let counting = if approximate {
            Vec::new()
        } else {
            self.counting()
        };
        pipeline.ask_readouts(gpu, &counting);
        // A readout asked with no count of where it is counted now, whose counts there went
        // to it before it moved and came back, is counted again.
        for readout in self.readouts.iter().filter(|readout| readout.wanted()) {
            if let (false, Some(at)) = (approximate, readout.at)
                && readout.key != readout.key(pipeline)
            {
                pipeline.recount(readout.operation, at, readout.readout);
            }
        }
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
    /// submission of its own after them, for the frame `through`; the reading photo mode's
    /// for every command applied, which a sample-only render counts after.
    pub(super) fn read_back_readouts(&mut self, through: u64, events: &mut Vec<Event>) {
        let Some(pipeline) = (self.open.as_mut()).and_then(|open| open.viewport.pipeline.as_mut())
        else {
            return;
        };
        let counted = pipeline.take_counted();
        if counted.is_empty() || self.readouts.failed {
            return;
        }
        let applied = self.applied;
        let (_, error) = self.caught(|engine| {
            for counted in counted {
                let gpu = &engine.gpu;
                for (readout, mode) in (engine.readouts).counted_mut(
                    counted.operation,
                    counted.instance,
                    counted.readout,
                ) {
                    let tag = match mode {
                        Some(boxes) => Counted {
                            through: applied,
                            key: counted.key,
                            boxes,
                        },
                        None => Counted {
                            through,
                            key: counted.key,
                            boxes: [ReadoutPlace::Missed; 2],
                        },
                    };
                    let bytes = counted.counts.size();
                    // A count grown past its staging buffers, as one whose size follows its
                    // operation's input does with the viewport, `mask_at`'s, gets new ones.
                    if (readout.readback.as_ref()).is_some_and(|readback| readback.size() < bytes) {
                        readout.readback = None;
                    }
                    let readback = (readout.readback)
                        .get_or_insert_with(|| Readback::new(gpu, counted.readout, bytes));
                    let encoder = gpu.device.create_command_encoder(&Default::default());
                    let counts = &counted.counts;
                    readback.submit(gpu, encoder, tag, bytes, |encoder, staging, bytes| {
                        encoder.copy_buffer_to_buffer(counts, 0, staging, 0, bytes);
                    });
                    readout.key = Some(counted.key);
                    readout.counts = Some(counted.counts.clone());
                }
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
        let gpu = &self.gpu;
        if let Some(mode) = &mut self.readouts.mode {
            let (arrived, polled) = poll(&mut mode.readout, gpu, operations);
            for (counted, value) in arrived {
                let at = |place: usize| match &value {
                    Some(ReadoutValue::Places(read)) => read.get(place).copied().flatten(),
                    Some(ReadoutValue::Histogram(_) | ReadoutValue::Grid(_)) | None => None,
                };
                mode.read = Some(ModeRead {
                    through: counted.through,
                    key: counted.key,
                    boxes: counted.boxes,
                    stats: [at(0), at(1)],
                });
            }
            failed = polled.err().map(|error| error.to_string());
        }
        for readout in &mut self.readouts.readouts {
            let (arrived, polled) = poll(readout, gpu, operations);
            for (Counted { through, .. }, value) in arrived {
                readout.sent = Some(value.clone());
                readout.too_large = false;
                if readout.tells() {
                    events.push(Event::Readout(ReadoutReading {
                        tool: readout.id.tool.clone(),
                        readout: readout.id.readout.clone(),
                        through,
                        value,
                        too_large: false,
                    }));
                }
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
    /// operation is not planned or its input is over one binding and the client was not
    /// told so, or was asked again; its reading again where it was asked again and is
    /// current; and, for each operation in plan order with one
    /// asked that has no count at its key, a render from the newest cache point before the
    /// operation that counts it, the frame unchanged, without the operation's output where
    /// the reading photo mode's is asked of it (decision 139). Counts a sample-only render
    /// made since are read back too, as a tool picker's that counted a due readout. With the
    /// memory freed, a frame first where the photo mode's place moved.
    pub(super) fn read_out_alone(&mut self, events: &mut Vec<Event>) {
        if self.readouts.failed || self.approximate() {
            return;
        }
        let places = self.mode_places();
        // With the memory freed (decision 122), a frame measures a place moved, which then
        // owes no sample-only render.
        self.render_freed(self.readouts.mode_moved(places), events);
        // The frame shown, which a count with no render is of.
        let through = (self.display.as_ref()).map_or(self.applied, |display| display.through);
        let Some(open) = &mut self.open else {
            return;
        };
        let path = open.sidecar.path.with_extension("");
        // The reading photo mode's places as the live frame plans them (decision 139), the
        // edit bound only while one is on.
        let reading = if self.readouts.mode.is_some() {
            let live = photo_mode::live(&open.image, open.photo_mode.as_ref(), open.view.as_ref());
            let bound = edit::instances_over(
                &open.shown(),
                self.operations,
                &self.tools,
                &live,
                &open.base,
            );
            Some((live, bound))
        } else {
            None
        };
        let Some(pipeline) = open.viewport.pipeline.as_mut() else {
            return;
        };
        if !pipeline.rendered() {
            return;
        }
        self.readouts.resolve(pipeline.plan());
        for readout in (self.readouts.readouts.iter_mut()).filter(|readout| readout.wanted()) {
            let again = std::mem::take(&mut readout.again);
            let key = readout.key(pipeline);
            let too_large = readout.too_large(pipeline);
            let value = match (key, &readout.sent) {
                (None, Some(None)) if !again && readout.too_large == too_large => continue,
                // Its operation left the plan: a count still on its way is of the plan before.
                (None, _) => {
                    (readout.key, readout.counts, readout.readback) = (None, None, None);
                    None
                }
                (Some(key), Some(sent)) if again && readout.key == Some(key) => sent.clone(),
                (Some(_), _) => continue,
            };
            readout.sent = Some(value.clone());
            readout.too_large = too_large;
            if readout.tells() {
                events.push(Event::Readout(ReadoutReading {
                    tool: readout.id.tool.clone(),
                    readout: readout.id.readout.clone(),
                    through,
                    value,
                    too_large,
                }));
            }
        }
        if let Some((live, bound)) = &reading {
            (self.readouts).place_mode(places, pipeline.plan(), &bound.instances, live);
        }
        self.readouts.ask_pipeline(&self.gpu, pipeline, false);
        // Counts another sample-only render made, a tool picker's without its output, read
        // back all the same (decision 139) where none is owed.
        let mut read = pipeline.owed_readout().is_none();
        // Each operation owing one, in plan order, by a sample-only render of its own.
        let mut after = None;
        while let Some(open) = &mut self.open
            && let Some(pipeline) = open.viewport.pipeline.as_mut()
            && let Some(op) = pipeline.owed_readout_after(after)
        {
            after = Some(op);
            // A moved place's reading runs none of the operation's own passes (decision 139).
            let output = !self
                .readouts
                .mode_asked_of(pipeline.plan().operations[op].id);
            // A still reading what the render writes stops before it.
            (self.thumbnails.rendered).before_sample(
                &path,
                &self.jobs.control,
                pipeline,
                (op, output),
            );
            let (sampled, error) = self.caught(|engine| {
                let pipeline =
                    (engine.open.as_mut()).and_then(|open| open.viewport.pipeline.as_mut());
                let sampled = pipeline
                    .is_some_and(|pipeline| pipeline.sample(&engine.gpu, op, output, |_, _, _| {}));
                #[cfg(test)]
                Self::poison(engine.seams.poison.as_ref(), &engine.gpu, false, sampled);
                sampled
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
            #[cfg(test)]
            {
                self.seams.readout_samples += usize::from(sampled);
            }
            read |= sampled;
        }
        if read {
            self.read_back_readouts(through, events);
        }
    }
}

/// Each count of a readout arrived, with its value decoded by its operation.
type Arrived = Vec<(Counted, Option<ReadoutValue>)>;

/// Polls `readout`'s readback, never waiting: each count arrived, with its value decoded by
/// its operation among `operations`.
fn poll(
    readout: &mut Readout,
    gpu: &GpuContext,
    operations: &[&dyn apertrust_plugin::Operation],
) -> (Arrived, Result<(), ComputeError>) {
    let (Some(readback), Some(counts)) = (&mut readout.readback, &readout.counts) else {
        return (Vec::new(), Ok(()));
    };
    let operation = (operations.iter()).find(|op| op.manifest().id == readout.operation);
    let name = readout.readout;
    let mut arrived = Vec::new();
    let polled = readback.poll(
        gpu,
        |encoder, staging, bytes| {
            encoder.copy_buffer_to_buffer(counts, 0, staging, 0, bytes);
        },
        |counted, bytes| {
            let words: Vec<u32> = (bytes.as_chunks::<4>().0.iter())
                .map(|&word| u32::from_le_bytes(word))
                .collect();
            let value = operation.and_then(|op| op.readout(name, &words));
            arrived.push((counted, value));
        },
    );
    (arrived, polled)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One count reaches every readout it counts, the client's and a run's (decision 156):
    /// White balance's `chroma_grid` asked by the client and Colour calibration's held by
    /// its auto adjust's run, both at `temperature`'s first instance, are each handed it.
    #[test]
    fn a_count_reaches_every_readout_of_it() {
        let readout = |tool: &str| {
            let id = ReadoutId {
                tool: tool.to_owned(),
                readout: "chroma_grid".to_owned(),
            };
            Readout::new(id, "temperature", "chroma_grid")
        };
        let mut readouts = Readouts::default();
        readouts.readouts.push(Readout {
            asked: true,
            ..readout("white_balance")
        });
        readouts.readouts.push(Readout {
            run: true,
            ..readout("colour_calibration")
        });
        let counted = readouts.counted_mut("temperature", 0, "chroma_grid");
        let tools: Vec<_> = (counted.iter()).map(|(r, _)| r.id.tool.as_str()).collect();
        assert_eq!(tools, ["white_balance", "colour_calibration"]);
    }
}
