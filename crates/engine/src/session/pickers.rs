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

//! The session's colour pickers (decision 79; `docs/pickers.md`, Through the session):
//! view state, never in the edit. One active picker, a tool's or the Colour
//! picker's, and each picker's last point and area, kept in the original image's
//! coordinates for the session's life ([`crate::picker::Place`]).
//!
//! The active picker is measured on the frame, in a submission of its own after each
//! frame's copy and the scopes' count, and on the frame shown when its region changes
//! with no render. A tool's picker is measured at its operation in the live viewport
//! pipe too: right after the operation's last pass in a render's encoder while what it
//! reads changes, or, where its area moves with no edit, by a sample-only render from the
//! newest cache point at or before the operation, its operation the edited instance.
//! Readings come back without the thread waiting, as the scopes' do, and go out as
//! [`Event::Picker`] when they change what a client shows: after the frame they measured.
//!
//! The session applies a tool's reading itself, through the tool's pure
//! [`apertrust_tools::ProcessingTool::pick`]: the first after the picker turns on and each
//! after its region moves, never one an edit upstream caused, a drag's readings one
//! gesture. A one-shot pick ([`PhotoModeCommand::Once`]) is a tool's picker on for one
//! reading of its own region, applied with its tool's turning on as one step, then off.
//! A failure turns the pickers off for the session, never the frame.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::panic::{AssertUnwindSafe, catch_unwind};

use apertrust_plugin::{Format, ImageContext, ImageDesc};
use apertrust_tools::pick::Picked;
use apertrust_tools::{ControlValue, Controls, Picker, PickerKind, ProcessingTool, Space};

use crate::compute::ComputeError;
use crate::edit::{self, EditError, panic_message};
use crate::history::{StepSource, Wrote};
use crate::picker::{
    self, Cfa, DEFAULT_AREA, DEFAULT_POINT, FrameReading, Geometries, Group, Layout,
    PhotoModeCommand, PhotoModeRef, PickKeys, PickerReading, Place, Reading, Recorded, Reducer,
    Region, Stats, ToolReading,
};
use crate::pipeline::{self, Instance, Plan, Probe};

use super::{Engine, Event, SessionError, values};

/// A tool's state in an edit, as [`Engine::picker_tool_state`] compares it: its values and
/// whether it is left unapplied.
pub(super) type ToolState = (Option<apertrust_tools::ToolValues>, bool);

/// The pickers' state, which the session keeps for its life.
#[derive(Default)]
pub(super) struct Pickers {
    /// The picker on, if any.
    active: Option<Active>,
    /// Each picker's last point and area this session, kept as it turns off for its next
    /// `On`.
    places: BTreeMap<PhotoModeRef, Places>,
    /// The frame's reduction and its readback, made with the first measurement.
    pub(super) reducer: Option<Reducer<Sampled>>,
    /// The reduction at a tool picker's operation, made as the first turns on.
    probe: Option<Reducer<Probed>>,
    /// Why the pickers failed, which turns them off for the session.
    pub(super) failed: Option<String>,
    /// Readings to hand over, in the order of the commands they measured: those that
    /// needed no GPU, of a region that misses what it reads, and those arrived while one
    /// measured before them is still on its way.
    ready: Vec<Arrived>,
    /// The reading last sent while the active picker is on.
    sent: Option<PickerReading>,
    /// The active picker's latest tool part and frame part.
    tool: Option<ToolReading>,
    frame: Option<FrameReading>,
    /// The settings each tool's pickers read, as the client last sent them.
    settings: BTreeMap<&'static str, Vec<(&'static str, ControlValue)>>,
    /// Each tool's last reading applied, for the photo, as RGB levels' `last_picked_color`:
    /// what its pick takes as `last` while the tab it was read on is shown.
    last: BTreeMap<&'static str, Last>,
    /// Each tool's latest reading measured while its picker was on, applied or not, for
    /// the photo: darktable's `picked_color`, which every run of the pipe overwrites and
    /// a setting's change applies again.
    latest: BTreeMap<&'static str, Last>,
    /// The drag a tool picker's moves belong to: `On` begins one, and so does a move
    /// after the last one's release. Each drag's picks are one change, saved once.
    drag: u64,
    /// The newest drag released, which completes it and every one before it.
    released: u64,
    /// The drag whose picks wrote changes the writer has yet to be handed.
    pub(super) gesture: Option<u64>,
    /// A tool picker's commands that complete a change, `On`, `Switch`, `Reset` or a
    /// move's release, with no answer yet, each by its number and its drag, oldest first.
    /// One is answered by the first write handed over once its drag is complete, released
    /// with no reading of it still to come, or then by the edit reported held where it has
    /// nothing to write ([`Engine::settle`]), so a client always gets a `Saved` through it,
    /// and never one before its pick reaches the edit ([`Pickers::owed_through`]).
    pub(super) owed: Vec<(u64, u64)>,
    /// An auto adjust under way, its tools' one-shot picks' steps held for its end
    /// ([`super::Command::AutoAdjust`]).
    pub(super) auto_adjust: Option<super::auto_adjust::Run>,
}

/// The picker on, and whether it measures its area rather than its point.
#[derive(Debug, Clone, Copy)]
struct Active {
    picker: PhotoModeRef,
    area: bool,
    /// A tool's picker's state; `None` for the Colour picker's.
    tool: Option<OnTool>,
    /// A one-shot pick's place ([`PhotoModeCommand::Once`]), in the original image's
    /// coordinates: what it reads in place of the picker's kept point and area, which it
    /// leaves as they were.
    once: Option<Place>,
}

/// Where a tool's picker turning on reads: its kept place of the kind asked, as `On`
/// starts it, or a one-shot pick's region.
#[derive(Debug, Clone, Copy)]
pub(super) enum Start {
    Kept { area: bool },
    Once(Region),
}

/// A tool's picker on.
#[derive(Debug, Clone, Copy)]
struct OnTool {
    tool: &'static str,
    picker: &'static Picker,
    /// The channel tab the tool shows.
    channel: Option<&'static str>,
    /// The instance of its operation it reads at, for that tab
    /// (`ProcessingTool::picker_instance`, decision 140).
    instance: u32,
    /// The weights of the tone it reads as the fourth channel there, for a `Space::Tone`
    /// picker (`ProcessingTool::tone`).
    tone: Option<[f32; 3]>,
    /// Whether it reads where its operation would run while none of its instances does:
    /// for a switched tool that plans none while on at its defaults
    /// (`ProcessingTool::planned_while_on`, Levels'; decision 150).
    unplanned: bool,
    /// What its last measurement at the operation read: [`Probing::key`].
    measured: Option<u64>,
    /// The next reading to apply, with the command that asked for it.
    due: Option<Due>,
}

/// A reading to apply: the command that asked for it, the drag it belongs to, and the
/// keys held.
#[derive(Debug, Clone, Copy)]
pub(super) struct Due {
    command: u64,
    drag: u64,
    keys: PickKeys,
}

/// A tool's last reading applied, with its picker, the keys held and the channel tab it
/// read on.
#[derive(Debug, Clone, Copy)]
struct Last {
    picker: &'static Picker,
    reading: Reading,
    keys: PickKeys,
    channel: Option<&'static str>,
}

/// A picker's last point and area, in the original image's coordinates.
#[derive(Debug, Default)]
struct Places {
    point: Option<Place>,
    area: Option<Place>,
}

impl Places {
    /// The place of the kind `area` names, darktable's default for it, mapped back
    /// through `geometries`, where it has none yet.
    fn of_kind(&mut self, area: bool, geometries: &Geometries) -> Place {
        let (place, default) = if area {
            (&mut self.area, DEFAULT_AREA)
        } else {
            (&mut self.point, DEFAULT_POINT)
        };
        *place.get_or_insert_with(|| Place::of(default, geometries))
    }
}

/// What the session keeps of a frame measured until its reading arrives.
#[derive(Debug, Clone, Copy)]
pub(super) struct Sampled {
    pub(super) through: u64,
    picker: PhotoModeRef,
    region: Region,
}

/// What the session keeps of a tool picker's measurement at its operation until its
/// reading arrives.
#[derive(Debug, Clone, Copy)]
pub(super) struct Probed {
    pub(super) through: u64,
    picker: PhotoModeRef,
    region: Region,
    /// The reading's application, where it is due.
    due: Option<Due>,
    /// What each channel of the operation's input reaches where the sensor saturated
    /// (`ImageDesc::maximum`), which the reading carries to the tool's pick
    /// (`Reading::input_maximum`); 1 each where nothing is read.
    maximum: [f32; 3],
    /// The pipe's input profile, which the reading carries to the tool's pick
    /// (`Reading::input_profile`; decision 26).
    input_profile: Option<[[f32; 3]; 3]>,
}

/// A reading arrived: the frame's statistics under its region, or the operation's input's
/// and output's, `None` where the region misses what it reads.
enum Arrived {
    Frame(Sampled, Option<Stats>),
    Tool(Probed, Option<Vec<Stats>>),
    /// No reading at the operation, which lies in the viewport's tiles.
    Unavailable(Probed),
}

impl Arrived {
    /// The commands it measured the result of.
    fn through(&self) -> u64 {
        match self {
            Arrived::Frame(sampled, _) => sampled.through,
            Arrived::Tool(probed, _) | Arrived::Unavailable(probed) => probed.through,
        }
    }

    /// The application it carries, where due.
    fn due(&self) -> Option<Due> {
        match self {
            Arrived::Frame(..) => None,
            Arrived::Tool(probed, _) | Arrived::Unavailable(probed) => probed.due,
        }
    }
}

/// What a tool's picker measures at its operation in a plan.
pub(super) struct Probing {
    /// The operation, as an index into the plan's operations.
    pub(super) op: usize,
    /// What it reads: the input's and output's keys, the boxes, the denoise.
    key: u64,
    /// Its input's box, and its output's with the picker's `output`; `None` where the
    /// region misses the input, or where nothing is read.
    targets: Option<Vec<Target>>,
    /// The operation lies in the viewport's tiles, each holding one tile's part of its
    /// image at a time: no reading there.
    unavailable: bool,
    tag: Probed,
}

/// A buffer a tool picker reads and its box.
struct Target {
    size: [u32; 2],
    /// The mosaic's pattern, for a mosaic.
    cfa: Option<Cfa>,
    denoise: bool,
    /// The weights of the tone read as the fourth channel (`Space::Tone`).
    tone: Option<[f32; 3]>,
    bounds: [u32; 4],
}

impl Probing {
    /// Whether the region misses the operation's input, so it reads nothing on the GPU.
    pub(super) fn missed(&self) -> bool {
        self.targets.is_none()
    }

    /// The reduction's buffers: the input, and the output where it reads it.
    fn groups<'a>(
        &'a self,
        targets: &'a [Target],
        buffers: [&'a wgpu::Buffer; 2],
    ) -> Vec<Group<'a>> {
        targets
            .iter()
            .zip(buffers)
            .map(|(target, buffer)| Group {
                buffer,
                size: target.size,
                layout: match &target.cfa {
                    Some(cfa) => Layout::Mosaic(cfa),
                    None => Layout::Rgba {
                        denoise: target.denoise,
                        tone: target.tone,
                    },
                },
                boxes: std::slice::from_ref(&target.bounds),
            })
            .collect()
    }
}

/// What a picker command does beyond the pickers' own state.
#[derive(Debug, Default)]
pub(super) struct PickerEffect {
    /// The active picker's region changed: the frame shown is to be measured again.
    pub(super) moved: bool,
    /// The edit changed: the values are reported.
    pub(super) values: bool,
    /// The image may have changed.
    pub(super) render: bool,
    /// The change is complete: the edit is saved.
    pub(super) save: bool,
    /// A command owed an answer has nothing to write: where the edit needs no save, it is
    /// reported held, as after a cancel ([`Pickers::owed`]).
    pub(super) answer: bool,
}

impl Pickers {
    /// The active picker off, with what is on its way of it, and an auto adjust under way
    /// with its owed answer: nothing sent.
    pub(super) fn clear(&mut self) {
        self.active = None;
        self.sent = None;
        self.tool = None;
        self.frame = None;
        self.ready.clear();
        self.gesture = None;
        if self.auto_adjust.take().is_some() {
            self.owed
                .retain(|&(_, drag)| drag != super::auto_adjust::RUN_END);
        }
        if let Some(reducer) = &mut self.reducer {
            reducer.discard();
        }
        if let Some(probe) = &mut self.probe {
            probe.discard();
        }
    }

    /// Whether a picker is on.
    pub(super) fn on(&self) -> bool {
        self.active.is_some()
    }

    /// The picker `On` turned on, a photo mode of the person's (decision 124); none for a
    /// one-shot pick's.
    pub(super) fn on_picker(&self) -> Option<PhotoModeRef> {
        (self.active)
            .filter(|active| active.once.is_none())
            .map(|active| active.picker)
    }

    /// The latest reading `tool`'s picker measured, for the tests.
    #[cfg(test)]
    pub(super) fn latest_reading(&self, tool: &str) -> Option<&Reading> {
        self.latest.get(tool).map(|last| &last.reading)
    }

    /// Whether a tool's picker is on, measured at its operation in each render.
    pub(super) fn probing(&self) -> bool {
        self.active.is_some_and(|active| active.tool.is_some())
    }

    /// Whether a tool's picker has a reading to apply still to measure: as it turned on,
    /// or after its region moved.
    fn due(&self) -> bool {
        (self.active.and_then(|active| active.tool)).is_some_and(|on| on.due.is_some())
    }

    /// The reduction at a tool picker's operation, once one has turned on.
    pub(super) fn probe_mut(&mut self) -> Option<&mut Reducer<Probed>> {
        self.probe.as_mut()
    }

    /// Whether a reading is on its way, so the thread looks at the GPU between commands.
    pub(super) fn pending(&self) -> bool {
        !self.ready.is_empty()
            || self.reducer.as_ref().is_some_and(Reducer::pending)
            || self.probe.as_ref().is_some_and(Reducer::pending)
    }

    /// Drops the readings on their way, of a frame a GPU error dropped, or read on the tab
    /// shown before: the next measurement reads again at the operation.
    pub(super) fn discard(&mut self) {
        // The newest reading to apply, the one due or on its way, is asked for again, by
        // the next measurement, which stands for all of them: whether its drag is
        // complete is the drag's, kept apart from any reading.
        let held = (self.ready.iter().filter_map(Arrived::due))
            .chain((self.probe.iter()).flat_map(|probe| probe.on_its_way().filter_map(|p| p.due)))
            .chain(self.tool_on().and_then(|on| on.due))
            .max_by_key(|due| (due.drag, due.command));
        self.ready.clear();
        if let Some(reducer) = &mut self.reducer {
            reducer.discard();
        }
        if let Some(probe) = &mut self.probe {
            probe.discard();
        }
        if let Some(on) = self.active.as_mut().and_then(|active| active.tool.as_mut()) {
            on.measured = None;
            on.due = held;
        }
    }

    /// A tool picker's reading that arrived while `Hide` hides a tool,
    /// not applied: its application, `due`, waits, the newest of it and any due already
    /// kept, and what it read is measured again (decision 78).
    fn wait(&mut self, due: Option<Due>) {
        if let Some(on) = self.active.as_mut().and_then(|active| active.tool.as_mut()) {
            on.measured = None;
            on.due = on
                .due
                .into_iter()
                .chain(due)
                .max_by_key(|due| (due.drag, due.command));
        }
    }

    /// The tool's picker on, if one is.
    fn tool_on(&self) -> Option<OnTool> {
        self.active.and_then(|active| active.tool)
    }

    /// Whether a reading to apply of `drag` is still to come: due, on its way from the
    /// operation, or yet to be handed over.
    fn of_drag_to_come(&self, drag: u64) -> bool {
        let of = |due: Option<Due>| due.is_some_and(|due| due.drag == drag);
        of(self.tool_on().and_then(|on| on.due))
            || self.ready.iter().any(|arrived| of(arrived.due()))
            || (self.probe.iter()).any(|probe| probe.on_its_way().any(|p| of(p.due)))
    }

    /// Whether `drag` is complete: released, with no reading of it still to come.
    fn complete(&self, drag: u64) -> bool {
        drag <= self.released && !self.of_drag_to_come(drag)
    }

    /// Whether a command owed an answer can have it: its drag complete.
    pub(super) fn answerable(&self) -> bool {
        (self.owed.iter()).any(|&(_, drag)| self.complete(drag))
    }

    /// What a write handed over now answers, as the commands it is through: every one
    /// applied, `applied`, but for a command owed an answer whose pick is still to come,
    /// which only a later write answers. Those it answers are owed no more.
    pub(super) fn owed_through(&mut self, applied: u64) -> u64 {
        let owed = std::mem::take(&mut self.owed);
        self.owed = owed
            .into_iter()
            .filter(|&(_, drag)| !self.complete(drag))
            .collect();
        self.owed
            .first()
            .map_or(applied, |&(command, _)| command - 1)
    }

    /// Whether the drag whose picks the writer has yet to be handed is complete, released
    /// with no reading of it still to come: then it is handed over, once.
    fn settled(&mut self) -> bool {
        let settled = self
            .gesture
            .is_some_and(|drag| drag <= self.released && !self.of_drag_to_come(drag));
        if settled {
            self.gesture = None;
        }
        settled
    }

    /// The commands the oldest reading still on its way measured: a reading measured
    /// after them waits for it, so each is handed over in order.
    fn horizon(&self) -> Option<u64> {
        let frame =
            (self.reducer.iter()).flat_map(|reducer| reducer.on_its_way().map(|s| s.through));
        let tool = (self.probe.iter()).flat_map(|probe| probe.on_its_way().map(|p| p.through));
        frame.chain(tool).min()
    }

    /// The tool's last reading applied and its latest measured, for a test.
    #[cfg(test)]
    pub(super) fn readings_of(&self, tool: &str) -> (Option<Reading>, Option<Reading>) {
        (
            self.last.get(tool).map(|last| last.reading),
            self.latest.get(tool).map(|latest| latest.reading),
        )
    }

    /// The tag of the reading at the operation waiting for a staging buffer, for a test.
    #[cfg(test)]
    pub(super) fn waiting_due(&self) -> Option<Option<(u64, u64)>> {
        let probed = self.probe.as_ref()?.waiting()?;
        Some(probed.due.map(|due| (due.command, due.drag)))
    }

    /// The drag the tool picker's moves belong to, and the newest released, for a test.
    #[cfg(test)]
    pub(super) fn drags(&self) -> (u64, u64) {
        (self.drag, self.released)
    }

    /// Forgets what the photo gave: each tool's last reading, as another photo opens or
    /// the photo closes.
    pub(super) fn forget_photo(&mut self) {
        self.last.clear();
        self.latest.clear();
    }

    /// The tool picker's measurement that `recorded` made, now submitted: what it read
    /// becomes the last measured, and its reading arrives later. A reduction that could
    /// not be recorded is why the pickers fail.
    fn submitted(
        &mut self,
        probing: Probing,
        recorded: Option<Result<Recorded, ComputeError>>,
    ) -> Option<String> {
        let recorded = match recorded? {
            Ok(recorded) => recorded,
            Err(error) => return Some(error.to_string()),
        };
        if let Some(probe) = &mut self.probe {
            probe.submitted(recorded, probing.tag);
        }
        self.measured(probing.key);
        None
    }

    /// What the tool picker on reads now is `key`: its due reading is on its way.
    fn measured(&mut self, key: u64) {
        if let Some(on) = self.active.as_mut().and_then(|active| active.tool.as_mut()) {
            on.measured = Some(key);
            on.due = None;
        }
    }
}

/// The measurement the tool picker on makes at its operation in `plan`, where what it
/// reads differs from what it read last; `instances` bind the edit, which `plan` plans,
/// for the photo `image`. `None` with no tool picker on, nothing new to read, or its
/// operation not in the plan.
pub(super) fn probing(
    pickers: &mut Pickers,
    plan: &Plan,
    instances: &[Instance],
    order: &[&'static str],
    image: &ImageContext,
    through: u64,
) -> Option<Probing> {
    let active = pickers.active?;
    let on = active.tool?;
    let operation = on.picker.operation;
    let order = order_of(order, on.unplanned);
    let planned = (plan.operations.iter()).map(|planned| (planned.id, planned.instance));
    let op =
        place(planned, operation, on.instance, order).filter(|&op| op < plan.operations.len())?;
    let bound =
        (instances.iter()).map(|instance| (instance.operation.manifest().id, instance.number));
    let before = place(bound, operation, on.instance, order)?;
    // A one-shot pick measures for its one reading alone.
    if active.once.is_some() && on.due.is_none() {
        return None;
    }
    let all = Geometries::of(instances, image).ok()?;
    let upstream = Geometries::of(&instances[..before], image).ok()?;
    let place = match active.once {
        Some(place) => place,
        None => (pickers.places.entry(active.picker).or_default()).of_kind(active.area, &all),
    };
    let at = place.region(&upstream);
    let mut tag = Probed {
        through,
        picker: active.picker,
        region: place.region(&all),
        due: on.due,
        maximum: [1.0; 3],
        input_profile: pipeline::input_profile(instances, image).ok().flatten(),
    };
    // In a tiled viewport the raw stage's operations from its split on run once a tile,
    // each over its tile's part of the image: none holds the whole of what the picker
    // reads, so it reads nothing there.
    if plan.tiled.as_ref().is_some_and(|tiles| tiles.contains(&op)) {
        let mut hasher = DefaultHasher::new();
        (op, "tiled").hash(&mut hasher);
        let key = hasher.finish();
        if on.measured == Some(key) {
            return None;
        }
        tracing::debug!(
            target: "pipe",
            "the picker {} reads nothing: {operation} runs in the viewport's tiles",
            on.picker.id
        );
        return Some(Probing {
            op,
            key,
            targets: None,
            unavailable: true,
            tag,
        });
    }
    let planned = &plan.operations[op];
    let input = match op.checked_sub(1) {
        Some(before) => (
            plan.operations[before].output_desc,
            plan.operations[before].key,
        ),
        None => (plan.input, 0),
    };
    tag.maximum = input.0.maximum;
    let mut sides = vec![input];
    if on.picker.output {
        sides.push((planned.output_desc, planned.key));
    }
    let target = |desc: &ImageDesc| -> Option<Target> {
        let cfa = match desc.format {
            Format::Rgba => None,
            Format::Mosaic => Some(Cfa::of(image, desc)?),
            Format::Mosaic16 => return None,
        };
        Some(Target {
            size: [desc.width, desc.height],
            cfa,
            denoise: on.picker.denoise,
            tone: on.tone,
            bounds: picker::boxed(at, desc, image)?,
        })
    };
    let targets: Option<Vec<Target>> = sides.iter().map(|(desc, _)| target(desc)).collect();
    let mut hasher = DefaultHasher::new();
    (op, on.picker.denoise, on.picker.output).hash(&mut hasher);
    (on.tone)
        .map(|tone| tone.map(f32::to_bits))
        .hash(&mut hasher);
    for ((_, key), target) in sides.iter().zip(targets.iter().flatten()) {
        (key, target.bounds).hash(&mut hasher);
    }
    targets.is_some().hash(&mut hasher);
    // A reading taken through another input profile is measured again.
    (tag.input_profile)
        .map(|m| m.map(|row| row.map(f32::to_bits)))
        .hash(&mut hasher);
    let key = hasher.finish();
    if on.measured == Some(key) {
        return None;
    }
    Some(Probing {
        op,
        key,
        targets,
        unavailable: false,
        tag,
    })
}

impl Engine {
    /// [`super::Command::PhotoMode`]: what it changes beyond the pickers' state.
    /// A `Picker` with no reading goes into `events` as a picker turns off.
    pub(super) fn picker(
        &mut self,
        command: PhotoModeCommand,
        events: &mut Vec<Event>,
    ) -> Result<PickerEffect, SessionError> {
        let command = match command {
            PhotoModeCommand::Off => {
                self.picker_off(events);
                return Ok(PickerEffect::default());
            }
            PhotoModeCommand::Channel { channel } => {
                let on = (self.pickers.active).and_then(|active| active.tool);
                let place = on.and_then(|on| {
                    let tool = edit::tool(&self.tools, on.tool).ok()?;
                    Some(read_at(tool, on.picker, channel))
                });
                let mut changed = false;
                if let Some(on) = (self.pickers.active.as_mut()).and_then(|a| a.tool.as_mut()) {
                    changed = on.channel != channel;
                    on.channel = channel;
                    // Read at the tab's own instance, and its tone, from its next reading on.
                    (on.instance, on.tone) = place.unwrap_or_default();
                }
                // A reading on its way read the tab before: dropped, and the one held asked
                // again at the new tab's instance, so it never lands in this tab's curve.
                let stale = changed && self.pickers.pending();
                if stale {
                    self.pickers.discard();
                }
                return Ok(PickerEffect {
                    moved: stale,
                    ..Default::default()
                });
            }
            PhotoModeCommand::Settings { tool, settings } => {
                return self.picker_settings(tool, settings, events);
            }
            PhotoModeCommand::On {
                mode: picker,
                area,
                keys,
                settings,
                channel,
            } => {
                let (start, command) = (Start::Kept { area }, self.applied);
                return self.picker_on(picker, start, command, keys, settings, channel, events);
            }
            PhotoModeCommand::Once {
                mode: picker,
                region,
                keys,
                settings,
                channel,
            } => {
                let (start, command) = (Start::Once(region), self.applied);
                return self.picker_on(picker, start, command, keys, settings, channel, events);
            }
            command => command,
        };
        // A one-shot pick's picker takes no moves: nothing is left on of it.
        let mut active = (self.pickers.active)
            .filter(|active| active.once.is_none())
            .ok_or(SessionError::NoPicker)?;
        // A tool's picker that takes one kind keeps it (decision 105): refused before its
        // place or kind changes, a drag under way going on.
        if let Some(takes @ (PickerKind::Area | PickerKind::Point)) =
            active.tool.map(|on| on.picker.kind)
            && match command {
                PhotoModeCommand::Switch => true,
                PhotoModeCommand::Point { .. } => takes == PickerKind::Area,
                PhotoModeCommand::Area { .. } => takes == PickerKind::Point,
                _ => false,
            }
        {
            return Err(SessionError::OneKind { takes });
        }
        let geometries = self.geometries()?;
        let places = self.pickers.places.entry(active.picker).or_default();
        let before = (active.area, places.of_kind(active.area, &geometries));
        let pressed = matches!(
            command,
            PhotoModeCommand::Point { .. } | PhotoModeCommand::Area { .. }
        );
        let (done, keys) = match command {
            PhotoModeCommand::Point { at, done, keys } => {
                places.point = Some(Place::of(Region::Point(at), &geometries));
                active.area = false;
                (done, keys)
            }
            PhotoModeCommand::Area {
                from,
                to,
                done,
                keys,
            } => {
                places.area = Some(Place::of(spanned(from, to), &geometries));
                active.area = true;
                (done, keys)
            }
            PhotoModeCommand::Switch => {
                active.area = !active.area;
                (true, PickKeys::default())
            }
            PhotoModeCommand::Reset if active.area => {
                places.area = Some(Place::of(DEFAULT_AREA, &geometries));
                (true, PickKeys::default())
            }
            PhotoModeCommand::Reset => {
                places.point = Some(Place::of(DEFAULT_POINT, &geometries));
                (true, PickKeys::default())
            }
            PhotoModeCommand::On { .. }
            | PhotoModeCommand::Once { .. }
            | PhotoModeCommand::Off
            | PhotoModeCommand::Settings { .. }
            | PhotoModeCommand::Channel { .. }
            | PhotoModeCommand::Pointer { .. }
            | PhotoModeCommand::Gesture { .. } => unreachable!("handled above, or by the turn"),
        };
        let after = (active.area, places.of_kind(active.area, &geometries));
        let mut effect = PickerEffect {
            moved: true,
            ..Default::default()
        };
        if let Some(on) = &mut active.tool {
            let pickers = &mut self.pickers;
            // A press that leaves the place as it was with other keys than the latest
            // reading's, Ctrl on a one-kind picker's area, is read again for them.
            let rekeyed =
                pressed && (pickers.latest.get(on.tool)).is_some_and(|latest| latest.keys != keys);
            if rekeyed {
                on.measured = None;
            }
            if after != before || rekeyed {
                // A move after the last drag's release begins the next.
                if pickers.released == pickers.drag {
                    pickers.drag += 1;
                }
                // darktable's `_record_point_area`: a reading after a move is applied.
                on.due = Some(Due {
                    command: self.applied,
                    drag: pickers.drag,
                    keys,
                });
            }
            if done {
                pickers.released = pickers.drag;
                pickers.owed.push((self.applied, pickers.drag));
            }
        }
        self.pickers.active = Some(active);
        // A release with no reading of its drag still to come completes the drag with the
        // values already written; otherwise the drag's newest reading does, as it arrives.
        effect.save = self.pickers.settled();
        // One with nothing to write is answered all the same, the edit reported held.
        effect.answer = self.pickers.answerable();
        Ok(effect)
    }

    /// [`PhotoModeCommand::On`], and [`PhotoModeCommand::Once`] as `start` says, for the
    /// command numbered `command`, which a refused pick names.
    #[expect(
        clippy::too_many_arguments,
        reason = "a picker's start as its command gives it, and the command"
    )]
    pub(super) fn picker_on(
        &mut self,
        picker: PhotoModeRef,
        start: Start,
        command: u64,
        keys: PickKeys,
        settings: Vec<(&'static str, ControlValue)>,
        channel: Option<&'static str>,
        events: &mut Vec<Event>,
    ) -> Result<PickerEffect, SessionError> {
        self.pickers_usable()?;
        let once = matches!(start, Start::Once(_));
        // The Colour picker's picker writes nothing: no one-shot pick of it.
        if once && picker == PhotoModeRef::ColourPicker {
            return Err(SessionError::UnknownPhotoMode);
        }
        // A one-shot pick measures no frame part.
        let mut effect = PickerEffect {
            moved: !once,
            ..Default::default()
        };
        let mut tool = None;
        // The maps the region goes through, of the edit as it will stand: taken before
        // anything is written, so a failure leaves the edit as it was.
        let mut turned = None;
        if let PhotoModeRef::Tool {
            tool: id,
            mode: name,
        } = picker
        {
            self.edit_pickable()?;
            let open = self.open.as_ref().ok_or(SessionError::NotLive)?;
            let found = edit::tool(&self.tools, id).map_err(|_| SessionError::UnknownPhotoMode)?;
            let declared = found
                .definition()
                .picker(name)
                .ok_or(SessionError::UnknownPhotoMode)?;
            check_settings(found.definition().pickers, &settings)?;
            if !ready(found, name, &settings) || !self.picker_offered(found, name) {
                return Err(SessionError::NotReady);
            }
            // Its tool on, as darktable turns its module on with its picker: its operation must
            // then be in the plan. A tool the history leaves not applied it applies, a change
            // as any other (decision 78).
            let id = found.definition().tool.id;
            let mut edit = open.edit.clone();
            edit.unapplied.remove(id);
            edit.turn_on(found);
            // Planned with the photo's own context: the Adjust photo mode on ends as the
            // picker turns on (decision 124).
            let bound =
                edit::instances_over(&edit, self.operations, &self.tools, &open.image, &open.base);
            let (instance, tone) = read_at(found, declared, channel);
            let unplanned = reads_unplanned(found);
            let numbered = (bound.instances.iter())
                .map(|instance| (instance.operation.manifest().id, instance.number));
            let order = order_of(&bound.order, unplanned);
            if place(numbered, declared.operation, instance, order).is_none() {
                return Err(SessionError::UnknownPhotoMode);
            }
            turned = Some(Geometries::of(&bound.instances, &open.image)?);
            if self.pickers.probe.is_none() {
                match pollster::block_on(Reducer::new(&self.gpu)) {
                    Ok(mut reducer) => {
                        reducer.keeping(keep_due);
                        self.pickers.probe = Some(reducer);
                    }
                    Err(error) => {
                        let error = error.to_string();
                        self.pickers_fail(error.clone(), events);
                        return Err(SessionError::Pickers(error));
                    }
                }
            }
            // An auto adjust under way ends before its tool turns on, what it wrote a
            // change of its own.
            self.auto_adjust_end();
            // Owed an answer from here, its drag still to come: no write handed over
            // while it turns on, the drag under way's or the picker it replaces', answers it.
            let owed = (command, self.pickers.drag + 1);
            self.pickers.owed.push(owed);
            // A drag under way is saved before the tool turns on, never with it.
            if self.pickers.gesture.take().is_some() {
                self.save_picks();
            }
            let changed = match self.turn_tool_on(found, once) {
                Ok(changed) => changed,
                Err(error) => {
                    self.pickers.owed.retain(|&o| o != owed);
                    return Err(error);
                }
            };
            if changed {
                (effect.values, effect.render, effect.save) = (true, true, !once);
            }
            self.pickers
                .settings
                .insert(found.definition().tool.id, settings);
            // The picker it replaces off first, its own commands answered; then a drag of
            // its own, complete as it begins, answered once its first reading is applied or
            // dropped.
            if self.pickers.active.is_some() {
                self.picker_off(events);
            }
            self.pickers.drag += 1;
            self.pickers.released = self.pickers.drag;
            // A one-shot pick's turning on is held until its pick is written or found to
            // write nothing, never a step of its own: its drag's change.
            if once && changed {
                self.pickers.gesture = Some(self.pickers.drag);
            }
            tool = Some((
                declared.kind,
                OnTool {
                    tool: found.definition().tool.id,
                    picker: declared,
                    channel,
                    instance,
                    tone,
                    unplanned,
                    measured: None,
                    // Its first reading is applied, darktable's forced `changed`.
                    due: Some(Due {
                        command,
                        drag: self.pickers.drag,
                        keys,
                    }),
                },
            ));
        }
        if self.pickers.active.is_some() {
            self.picker_off(events);
        }
        // One photo mode on at a time (decision 124): an Adjust photo mode on ends, the
        // viewport showing what it showed before it; a one-shot pick, never on itself,
        // leaves it on.
        if !once && self.set_adjust(None) {
            (effect.values, effect.render) = (true, true);
        }
        let geometries = match turned {
            Some(geometries) => geometries,
            None => self.geometries()?,
        };
        let kind = tool.map(|(kind, _)| kind);
        let (area, once) = match start {
            Start::Kept { area } => {
                let area = match kind {
                    Some(PickerKind::Point) => false,
                    Some(PickerKind::Area) => true,
                    Some(PickerKind::PointArea) | None => area,
                };
                let places = self.pickers.places.entry(picker).or_default();
                places.of_kind(area, &geometries);
                (area, None)
            }
            Start::Once(region) => {
                let region = read_once(region, kind, geometries.aspect());
                let area = matches!(region, Region::Area(_));
                (area, Some(Place::of(region, &geometries)))
            }
        };
        let tool = tool.map(|(_, on)| on);
        self.pickers.active = Some(Active {
            picker,
            area,
            tool,
            once,
        });
        Ok(effect)
    }

    /// [`PhotoModeCommand::Settings`]: the settings kept, and the tool's latest reading
    /// measured applied again where the picker that read it reads one of them, as one
    /// completed change, as darktable's settings callbacks apply `picked_color` again
    /// (`exposure.c:1171-1175`). A pick refused turns the tool's picker off where it is
    /// on, as a reading's refused pick does.
    fn picker_settings(
        &mut self,
        id: &'static str,
        settings: Vec<(&'static str, ControlValue)>,
        events: &mut Vec<Event>,
    ) -> Result<PickerEffect, SessionError> {
        let tool = edit::tool(&self.tools, id)?;
        check_settings(tool.definition().pickers, &settings)?;
        let id = tool.definition().tool.id;
        let changed: BTreeSet<&str> = settings.iter().map(|(setting, _)| *setting).collect();
        // The tool's picker on that these settings leave not ready turns off, applying
        // nothing, as Exposure's when its reference is cleared (decision 88).
        let unready = (self.pickers.active.and_then(|active| active.tool))
            .filter(|on| on.tool == id)
            .is_some_and(|on| !ready(tool, on.picker.id, &settings));
        self.pickers.settings.insert(id, settings);
        // A completed change, answered whether it applies a pick or not.
        let unapplied = PickerEffect {
            answer: true,
            ..PickerEffect::default()
        };
        if unready {
            self.picker_off(events);
            return Ok(unapplied);
        }
        // No reading applies while `Hide` hides a tool (decision 78).
        if self.hiding() {
            return Ok(unapplied);
        }
        let Some(latest) = self.pickers.latest.get(id).copied() else {
            return Ok(unapplied);
        };
        let editable = self
            .open
            .as_ref()
            .is_some_and(|open| open.view_only.is_none());
        let reads = latest.picker.settings.iter().any(|s| changed.contains(s));
        if !self.live() || !editable || !reads {
            return Ok(unapplied);
        }
        let due = Due {
            command: self.applied,
            drag: self.pickers.drag,
            keys: latest.keys,
        };
        let on = |pickers: &Pickers| {
            pickers.active.and_then(|active| {
                let on = active.tool?;
                (on.tool == id && on.picker.id == latest.picker.id).then_some((active.picker, on))
            })
        };
        // A drag under way is saved before the pick, never with it.
        if self.pickers.gesture.take().is_some() {
            self.save_picks();
        }
        let picked = self
            .pick(id, latest.picker, &latest.reading, due)
            .and_then(|picked| {
                let Some(picked) = picked else {
                    return Ok(None);
                };
                // The client has just sent its settings: a pick applied again never
                // hands them back, so a pick that writes only them does nothing here, as
                // darktable's settings callback re-runs only correction
                // (`exposure.c:1170-1175`).
                let mut shown = picked.shown.clone();
                shown.settings.clear();
                Ok(Some((self.write_pick(id, latest.picker, picked)?, shown)))
            });
        let (changed, shown) = match picked {
            Ok(Some(written)) => written,
            Ok(None) => return Ok(unapplied),
            Err(error) => {
                if on(&self.pickers).is_some() {
                    self.picker_off(events);
                }
                return Err(error);
            }
        };
        self.pickers.last.insert(id, latest);
        if let Some((picker, _)) = on(&self.pickers)
            && let Some(part) = &mut self.pickers.tool
        {
            part.picked = Some(shown);
            let region = self.pickers.sent.as_ref().map(|sent| sent.region);
            if let Some(region) = region {
                self.send(self.applied, picker, region, events);
            }
        }
        // A completed change, answered whether it wrote or not.
        Ok(PickerEffect {
            moved: false,
            values: true,
            render: changed,
            save: true,
            answer: true,
        })
    }

    /// `found` on where it is off, as its picker turning on turns it on, darktable's module
    /// turned on with its picker, and a reading Adjust photo mode's too (decision 139): a
    /// slider's gesture under way ends as a step of its own source first; a tool the
    /// history leaves not applied it applies, a step of its tool, as darktable's picker
    /// turning its module on is a history item, saved with the log, made now unless `held`,
    /// as a one-shot pick holds it for its pick. Whether the edit changed: the caller's
    /// turn saves the change as a step of source Auto.
    pub(super) fn turn_tool_on(
        &mut self,
        found: &dyn apertrust_tools::ProcessingTool,
        held: bool,
    ) -> Result<bool, SessionError> {
        let id = found.definition().tool.id;
        // A slider's gesture under way ends as a step of its own source first.
        self.end_gesture();
        let applies = (self.open.as_ref()).is_some_and(|open| open.edit.unapplied.contains(id));
        let changed = self.change(|edit, _, _, _, _| {
            edit.unapplied.remove(id);
            edit.turn_on(found);
            Ok(())
        })?;
        if changed {
            if let Some(open) = &mut self.open {
                open.gesture = None;
            }
            if applies {
                if let Some(open) = &mut self.open {
                    let wrote = vec![Wrote::Tool(id.to_owned())];
                    open.history.wrote(None, wrote, std::time::Instant::now());
                    open.history.applied([id.to_owned()]);
                    open.sidecar.unsaved = true;
                }
                if !held {
                    self.step(StepSource::You, None);
                }
            }
        }
        Ok(changed)
    }

    /// Turns the active picker off, as [`PhotoModeCommand::Off`] does, as another photo
    /// opens and as the photo closes: a `Picker` with no reading where one was on, and a
    /// pick's gesture under way closed, its edit handed to the writer, as an auto adjust
    /// under way is.
    pub(super) fn picker_off(&mut self, events: &mut Vec<Event>) {
        let mut stepped = self.auto_adjust_end();
        if self.pickers.active.is_some() {
            let gesture = self.pickers.gesture.is_some();
            let owed = !self.pickers.owed.is_empty();
            self.pickers.clear();
            events.push(Event::Picker {
                through: self.applied,
                reading: None,
            });
            self.answer(gesture, owed);
            stepped |= gesture;
        }
        // The step a gesture under way made, so a client's history and Undo follow it.
        if stepped {
            events.extend(self.history_event());
        }
    }

    /// After a picker turned off or failed: a drag under way is saved, what it wrote one
    /// step of source Auto, and a command still owed an answer with nothing to write gets
    /// the edit reported held.
    fn answer(&mut self, gesture: bool, owed: bool) {
        if gesture {
            self.step(StepSource::Auto, None);
        }
        if gesture && self.needs_save() {
            self.save();
        } else if owed && !self.unsaved() {
            self.save_held();
        }
    }

    /// Turns the active picker off where it is a tool's, which writes the edit, as a
    /// photo turns view-only; the Colour picker's stays on.
    pub(super) fn tool_picker_off(&mut self, events: &mut Vec<Event>) {
        if self
            .pickers
            .active
            .is_some_and(|active| active.tool.is_some())
        {
            self.picker_off(events);
        }
    }

    /// Turns a tool's picker off as a command on the edit changes its tool, as
    /// darktable's `dt_iop_gui_changed` and `gui_update` do: `tool` names the tool the
    /// command changed, `None` the whole edit. A picker that is darktable's "keep-active"
    /// stays on.
    pub(super) fn picker_tool_changed(&mut self, tool: Option<&str>, events: &mut Vec<Event>) {
        let Some(on) = self.pickers.active.and_then(|active| active.tool) else {
            return;
        };
        if !on.picker.keep && tool.is_none_or(|tool| tool == on.tool) {
            self.picker_off(events);
        }
    }

    /// Turns a tool's picker off where the tool no longer offers it, as another tool's change
    /// takes it away: White balance's picker once Colour calibration adapts from a light of
    /// its own, which hands the light over (decision 27), as a tool's picker is refused for
    /// a reason the tool gives (`ProcessingTool::available`).
    pub(super) fn picker_unavailable_off(&mut self, events: &mut Vec<Event>) {
        let Some(on) = self.pickers.active.and_then(|active| active.tool) else {
            return;
        };
        let Ok(tool) = edit::tool(&self.tools, on.tool) else {
            return;
        };
        if !self.picker_offered(tool, on.picker.id) {
            self.picker_off(events);
        }
    }

    /// Whether `tool` offers its picker `picker` over the open edit: what its
    /// `ProcessingTool::available` says of it with the controls as they stand and the photo
    /// as the tools see it. A tool that panics there offers nothing, as one not ready.
    fn picker_offered(&self, tool: &dyn apertrust_tools::ProcessingTool, picker: &str) -> bool {
        let Some(open) = &self.open else {
            return false;
        };
        let id = tool.definition().tool.id;
        catch_unwind(AssertUnwindSafe(|| {
            let image = values::for_tool(
                tool,
                &open.edit,
                &self.tools,
                self.operations,
                &open.image,
                &open.base,
            );
            let set = open.edit.tool(id);
            let defaults = tool.defaults(&image, &open.base);
            let mut values = Controls::new();
            for control in tool.definition().controls {
                let value = (set.and_then(|set| set.get(control.id)))
                    .or_else(|| defaults.get(control.id))
                    .cloned()
                    .unwrap_or_else(|| control.default());
                values.set(control.id, value);
            }
            tool.available(picker, &values, &image)
        }))
        .unwrap_or(false)
    }

    /// The tool of a tool's picker on, with its state in the open edit: its values and
    /// whether it is left unapplied. A move through the history, or a rewrite of it, that
    /// changes that state turns the picker off ([`Self::picker_tool_changed`]), as
    /// darktable's `gui_update` resets it as the history moves.
    pub(super) fn picker_tool_state(&self) -> Option<(&'static str, ToolState)> {
        let on = self.pickers.active.and_then(|active| active.tool)?;
        let edit = &self.open.as_ref()?.edit;
        let state = (
            edit.tool(on.tool).cloned(),
            edit.unapplied.contains(on.tool),
        );
        Some((on.tool, state))
    }

    /// Measures the frame in `buffer`, of `size` pixels, under the active picker, in a
    /// submission of its own after everything before it: the frame's copy, and the
    /// scopes' count. Its reading arrives through [`Self::picked`]. A reduction that
    /// cannot be made, or that the GPU refuses, turns the pickers off, never the frame.
    pub(super) fn sample(
        &mut self,
        buffer: &wgpu::Buffer,
        size: [u32; 2],
        events: &mut Vec<Event>,
    ) {
        // A one-shot pick measures no frame part.
        let Some(active) = self.pickers.active.filter(|active| active.once.is_none()) else {
            return;
        };
        let geometries = match self.geometries() {
            Ok(geometries) => geometries,
            Err(error) => {
                tracing::debug!(target: "pipe", "the colour picker measures nothing: {error}");
                return;
            }
        };
        let pickers = &mut self.pickers;
        let places = pickers.places.entry(active.picker).or_default();
        let region = places.of_kind(active.area, &geometries).region(&geometries);
        let sampled = Sampled {
            through: self.applied,
            picker: active.picker,
            region,
        };
        let Some(bounds) = picker::pixels(region, size) else {
            // Nothing to measure, and the frame readings on their way are older.
            if let Some(reducer) = &mut pickers.reducer {
                reducer.discard();
            }
            pickers
                .ready
                .retain(|arrived| !matches!(arrived, Arrived::Frame(..)));
            pickers.ready.push(Arrived::Frame(sampled, None));
            return;
        };
        // Frame readings yet to be handed over are of older frames: the frame part never
        // describes one.
        (pickers.ready).retain(|arrived| !matches!(arrived, Arrived::Frame(..)));
        let (measured, error) = self.caught(|engine| -> Result<(), ComputeError> {
            let gpu = &engine.gpu;
            if engine.pickers.reducer.is_none() {
                engine.pickers.reducer = Some(pollster::block_on(Reducer::new(gpu))?);
            }
            if let Some(reducer) = &mut engine.pickers.reducer {
                reducer.measure_buffer(gpu, buffer, size, &[bounds], sampled);
            }
            Ok(())
        });
        if let Some(error) = measured.err().map(|e| e.to_string()).or(error) {
            self.pickers_fail(error, events);
        }
    }

    /// The probe a render records at the tool picker's operation for `probing`, with
    /// where its reduction goes once recorded; `None` with nothing to measure.
    pub(super) fn probe<'a>(
        reducer: Option<&'a mut Reducer<Probed>>,
        gpu: &'a crate::gpu::GpuContext,
        probing: Option<&'a Probing>,
        recorded: &'a mut Option<Result<Recorded, ComputeError>>,
    ) -> Option<Probe<'a>> {
        let (reducer, probing) = (reducer?, probing?);
        let targets = probing.targets.as_ref()?;
        Some(Probe {
            op: probing.op,
            record: Box::new(move |encoder, input, output| {
                let groups = probing.groups(targets, [input, output]);
                *recorded = Some(reducer.record(gpu, encoder, &groups));
            }),
        })
    }

    /// After a render that may have measured the tool picker's operation, `recorded`
    /// what it recorded there: the reading on its way, or, where the region misses the
    /// operation's image, one that needs no GPU. A reduction that could not be recorded
    /// turns the pickers off.
    pub(super) fn probed(
        &mut self,
        probing: Option<Probing>,
        recorded: Option<Result<Recorded, ComputeError>>,
        events: &mut Vec<Event>,
    ) {
        let Some(probing) = probing else {
            return;
        };
        if probing.targets.is_none() {
            self.pickers.measured(probing.key);
            let arrived = if probing.unavailable {
                Arrived::Unavailable(probing.tag)
            } else {
                Arrived::Tool(probing.tag, None)
            };
            self.pickers.ready.push(arrived);
            return;
        }
        if let Some(error) = self.pickers.submitted(probing, recorded) {
            self.pickers_fail(error, events);
        }
    }

    /// The tool picker's reading at its operation where no render measured it: a
    /// sample-only render, from the newest cache point at or before the operation, as its
    /// region moved or it turned on with no edit, its operation then the edited instance.
    /// Where it reads what it read last, a reading due is not, and a release completes
    /// the gesture with the values already written.
    pub(super) fn probe_alone(&mut self, events: &mut Vec<Event>) {
        // Nothing measured while `Hide` hides a tool: its reading would be the view's; nor
        // while a slider drag renders at a lower scale or frozen, so no reading is of a
        // lowered or frozen plan (decisions 132 and 176).
        if !self.pickers.probing() || self.hiding() || self.approximate() {
            return;
        }
        let through = self.applied;
        // With the memory freed (decision 122), a frame measures a reading due.
        if self.render_freed(self.pickers.due(), events) {
            return;
        }
        let Some(open) = &mut self.open else {
            return;
        };
        let Some(pipeline) = &open.viewport.pipeline else {
            // Nothing rendered yet: the first frame measures it.
            return;
        };
        // As the live frame plans it (decision 124).
        let live = open.live_image();
        let bound = edit::instances_over(
            &open.shown(),
            self.operations,
            &self.tools,
            &live,
            &open.base,
        );
        let probing = probing(
            &mut self.pickers,
            pipeline.plan(),
            &bound.instances,
            &bound.order,
            &live,
            through,
        );
        let Some(probing) = probing else {
            // Nothing new to read: no reading is due, and a drag released is complete.
            if let Some(on) = (self.pickers.active.as_mut()).and_then(|a| a.tool.as_mut()) {
                on.due = None;
            }
            self.settle();
            return;
        };
        let Some(targets) = &probing.targets else {
            self.probed(Some(probing), None, events);
            return;
        };
        let output = targets.len() > 1;
        let path = open.sidecar.path.with_extension("");
        (self.thumbnails.rendered).before_sample(
            &path,
            &self.jobs.control,
            pipeline,
            (probing.op, output),
        );
        let mut recorded = None;
        let (sampled, error) = self.caught(|engine| {
            let Some(pipeline) =
                (engine.open.as_mut()).and_then(|open| open.viewport.pipeline.as_mut())
            else {
                return false;
            };
            let (gpu, reducer) = (&engine.gpu, engine.pickers.probe.as_mut());
            let Some(reducer) = reducer else {
                return false;
            };
            pipeline.sample(gpu, probing.op, output, |encoder, input, written| {
                let buffers = [input, written.unwrap_or(input)];
                let groups = probing.groups(targets, buffers);
                recorded = Some(reducer.record(gpu, encoder, &groups));
            })
        });
        if let Some(error) = error {
            // A sample-only render the GPU refused: the pickers off, the next frame
            // rendered from scratch.
            self.pickers_fail(error, events);
            if let Some(open) = &mut self.open {
                open.viewport.pipeline = None;
                open.viewport.detail = None;
            }
            return;
        }
        if sampled {
            self.probed(Some(probing), recorded, events);
        }
    }

    /// The active picker's readings that have arrived, never waiting, handed over in the
    /// order of the commands they measured, one waiting for any measured before it still
    /// on its way. Each is sent where it changes the region, the tool's part or the
    /// frame's part the client was sent last; a tool's reading due is applied through
    /// its pick after it is sent, its change's values and frame after it, and a drag
    /// released is saved once no reading of it is still to come.
    pub(super) fn picked(&mut self) -> Vec<Event> {
        let mut events = Vec::new();
        let mut failed = None;
        if self.pickers.probe.as_ref().is_some_and(Reducer::pending) {
            let mut reduced = Vec::new();
            let (polled, error) = self.caught(|engine| match &mut engine.pickers.probe {
                Some(probe) => probe.poll(&engine.gpu, &mut reduced),
                None => Ok(()),
            });
            failed = polled.err().map(|e| e.to_string()).or(error);
            self.pickers.ready.extend(
                (reduced.into_iter())
                    .map(|reduced| Arrived::Tool(reduced.tag, Some(reduced.stats))),
            );
        }
        if failed.is_none() && self.pickers.reducer.as_ref().is_some_and(Reducer::pending) {
            let mut reduced = Vec::new();
            let (polled, error) = self.caught(|engine| match &mut engine.pickers.reducer {
                Some(reducer) => reducer.poll(&engine.gpu, &mut reduced),
                None => Ok(()),
            });
            failed = polled.err().map(|e| e.to_string()).or(error);
            self.pickers.ready.extend(
                reduced
                    .into_iter()
                    .map(|reduced| Arrived::Frame(reduced.tag, reduced.stats.first().copied())),
            );
        }
        // Stable, by `through`.
        self.pickers.ready.sort_by_key(Arrived::through);
        // Those a pick's render adds as these are handed over wait for the next call.
        for _ in 0..self.pickers.ready.len() {
            let Some(first) = self.pickers.ready.first() else {
                break;
            };
            if (self.pickers.horizon()).is_some_and(|horizon| horizon < first.through()) {
                break;
            }
            let arrival = self.pickers.ready.remove(0);
            match arrival {
                Arrived::Frame(sampled, stats) => {
                    if self.on(sampled.picker) {
                        self.pickers.frame = stats.as_ref().map(FrameReading::of);
                        self.send(sampled.through, sampled.picker, sampled.region, &mut events);
                    }
                }
                Arrived::Tool(probed, stats) => {
                    if self.on(probed.picker) {
                        self.arrived(probed, stats, &mut events);
                    }
                }
                // No reading at the operation, and none applied: the tool part goes.
                Arrived::Unavailable(probed) => {
                    if self.on(probed.picker) {
                        self.pickers.tool = None;
                        self.send(probed.through, probed.picker, probed.region, &mut events);
                    }
                }
            }
            // A reading of a drag released, applied or not, may be its last.
            self.settle();
            self.once_over(&mut events);
        }
        if let Some(error) = failed {
            self.pickers_fail(error, &mut events);
        }
        events
    }

    /// Hands the writer the picks of a drag complete: released, with no reading of it
    /// still to come; and where it has nothing to write, answers a command owed one with
    /// the edit reported held, so a `Saved` through it always comes. Held, an edit whose
    /// last write failed is written again; one with a change of its own still unsaved, as
    /// a slider's gesture under way, waits for that change's save, which answers it.
    fn settle(&mut self) {
        // An auto adjust's picks are saved at its end, one change.
        if self.auto_adjusting() {
            return;
        }
        let settled = self.pickers.settled();
        // What the drag's picks changed, one step of source Auto, as the log the writer is
        // handed holds only steps.
        if settled {
            self.step(StepSource::Auto, None);
        }
        if settled && self.needs_save() {
            self.save();
        } else if self.pickers.answerable() && !self.unsaved() {
            self.save_held();
        }
    }

    /// Before a command on the edit: a one-shot pick's turning on still held, its reading
    /// still to come, saved as a step of its own of source Auto, so the command's step
    /// never takes it in; an auto adjust under way ends, what it wrote such a step.
    pub(super) fn save_held_once(&mut self) {
        self.auto_adjust_end();
        let once = (self.pickers.active).is_some_and(|active| active.once.is_some());
        if once && self.pickers.gesture.take().is_some() {
            self.save_picks();
        }
    }

    /// Ends a one-shot pick still waiting for its reading, as a move through the history
    /// comes: its reading would otherwise write over the edit the move left. Its turning on
    /// held is a step of its own, which the move takes back or puts back, saved and sent
    /// with the move's.
    pub(super) fn once_off(&mut self, events: &mut Vec<Event>) {
        self.auto_adjust_end();
        if (self.pickers.active).is_some_and(|active| active.once.is_some()) {
            if self.pickers.gesture.take().is_some() {
                self.step(StepSource::Auto, None);
            }
            self.picker_off(events);
        }
    }

    /// Turns a one-shot pick's picker off once its one reading is handled
    /// ([`PhotoModeCommand::Once`]): applied, with nothing to apply, or missing what it
    /// reads, the step its drag made sent before the picker's end; an auto adjust's goes on
    /// to its next tool.
    fn once_over(&mut self, events: &mut Vec<Event>) {
        let once = (self.pickers.active).is_some_and(|active| active.once.is_some());
        if once && self.pickers.complete(self.pickers.drag) {
            if self.auto_adjust_picked(events) {
                return;
            }
            events.extend(self.history_event());
            self.picker_off(events);
        }
    }

    /// Saves a drag's picks: what they changed one step of source Auto (`docs/history.md`,
    /// What makes a step), as the log the writer is handed holds only steps, then the log
    /// written where it changed. Merging a drag's steps by its picker comes with the
    /// pickers' own steps.
    fn save_picks(&mut self) {
        self.step(StepSource::Auto, None);
        if self.needs_save() {
            self.save();
        }
    }

    /// A tool picker's reading at its operation, `stats` its input's and output's:
    /// sent, then, where due, applied through the tool's pick.
    fn arrived(&mut self, probed: Probed, stats: Option<Vec<Stats>>, events: &mut Vec<Event>) {
        let input_maximum = probed.maximum;
        let Some(on) = self.pickers.active.and_then(|active| active.tool) else {
            return;
        };
        // Applied once no tool is hidden: until then its application waits, and the
        // next render once all are shown measures again (decision 78).
        if self.hiding() {
            self.pickers.wait(probed.due);
            return;
        }
        let reading = stats.as_ref().and_then(|stats| {
            Some(Reading {
                input: *stats.first()?,
                output: stats.get(1).copied(),
                input_maximum,
                input_profile: probed.input_profile,
            })
        });
        let previous = self
            .pickers
            .tool
            .as_ref()
            .and_then(|part| part.picked.clone());
        // darktable's `picked_color`, which every reading overwrites.
        if let Some(reading) = reading {
            let keys = (probed.due.map(|due| due.keys))
                .or_else(|| self.pickers.latest.get(on.tool).map(|latest| latest.keys))
                .unwrap_or_default();
            let latest = Last {
                picker: on.picker,
                reading,
                keys,
                channel: on.channel,
            };
            self.pickers.latest.insert(on.tool, latest);
        }
        let mut picked = None;
        if let Some(due) = probed.due {
            let made = match &reading {
                Some(reading) => self.pick(on.tool, on.picker, reading, due),
                None => Ok(None),
            };
            match made {
                Ok(Some(made)) => picked = Some((made, due)),
                // Nothing to apply, the reading missing or the pick dropped: a drag
                // released is complete with the values its earlier picks wrote, as
                // `picked` settles it.
                Ok(None) => {}
                Err(error) => {
                    self.picker_refused(due.command, error, events);
                    return;
                }
            }
        }
        self.pickers.tool = Some(ToolReading {
            input: reading.map(|reading| reading.input),
            output: reading.and_then(|reading| reading.output),
            picked: match &picked {
                Some((made, _)) => Some(made.shown.clone()),
                None => previous,
            },
        });
        self.send(probed.through, probed.picker, probed.region, events);
        let (Some((made, due)), Some(reading)) = (picked, reading) else {
            return;
        };
        let applied = self.guarded(|engine| {
            let mut events = Vec::new();
            if let Err(error) = engine.apply_pick(on, made, due, reading, &mut events) {
                engine.picker_refused(due.command, error, &mut events);
            }
            events
        });
        events.extend(applied);
    }

    /// The tool's pick of `reading` by its picker `picker`, for the reading `due` asked
    /// for: darktable's `color_picker_apply`, which the tool's last reading becomes. A
    /// pick that panicked is the tool's failure; a number it gives that is not finite is
    /// left out, the rest of the pick and what it shows kept.
    fn pick(
        &mut self,
        id: &'static str,
        picker: &'static Picker,
        reading: &Reading,
        due: Due,
    ) -> Result<Option<Picked>, SessionError> {
        let tool = edit::tool(&self.tools, id)?;
        let open = self.open.as_ref().ok_or(SessionError::NotLive)?;
        let values = open.edit.every(tool, &open.image, &open.base);
        let settings = self.pickers.settings.get(id).cloned().unwrap_or_default();
        let channel = (self.pickers.active)
            .and_then(|active| active.tool)
            .filter(|on| on.tool == id)
            .and_then(|on| on.channel);
        // The last reading of the tab shown: each tab reads its own channel, so another
        // tab's equal reading is no repeat (Levels' Grey on Green after Red at one patch).
        let last = (self.pickers.last.get(id))
            .filter(|last| last.channel == channel)
            .map(|last| last.reading);
        // With what White balance applies, as Colour calibration's measure reads its light
        // (decision 27).
        let instances = edit::instances_over(
            &open.edit,
            self.operations,
            &self.tools,
            &open.image,
            &open.base,
        );
        let image = values::with_white_balance(&open.image, &instances.instances);
        let picked = catch_unwind(AssertUnwindSafe(|| {
            tool.pick(
                picker.id,
                reading,
                &values,
                &image,
                &settings,
                channel,
                last.as_ref(),
                due.keys,
            )
        }));
        let picked = picked.map_err(|panic| {
            SessionError::Edit(EditError::PickFailed {
                tool: id,
                picker: picker.id,
                message: panic_message(panic.as_ref()),
            })
        })?;
        // darktable's rule may leave no value, as `log2` of nothing: that write is dropped,
        // and what the pick shows kept, as darktable shows its patch and L before it sets
        // anything (`exposure.c:885-897`).
        let finite = |value: &ControlValue| match value {
            ControlValue::Number(number) => number.is_finite(),
            _ => true,
        };
        Ok(picked.map(|mut picked| {
            let mut writes = Controls::new();
            for (control, value) in picked.writes.iter().filter(|(_, v)| finite(v)) {
                writes.set(control, value.clone());
            }
            picked.writes = writes;
            picked.shown.settings.retain(|(_, value)| finite(value));
            picked
        }))
    }

    /// Writes what the tool's picker picked as one change, and says whether the edit
    /// changed: a change on the edit, so a slider's gesture under way ends, a step of its
    /// own source first, never the pick's.
    fn write_pick(
        &mut self,
        id: &'static str,
        picker: &'static Picker,
        picked: Picked,
    ) -> Result<bool, SessionError> {
        self.end_gesture();
        let changed = self.change(|edit, tools, _, image, base| {
            edit.pick(edit::tool(tools, id)?, picker, &picked.writes, image, base)
        })?;
        if changed && let Some(open) = &mut self.open {
            open.gesture = None;
        }
        Ok(changed)
    }

    /// Applies a reading's pick, `made` of `reading` for the reading `due` asked for, as
    /// one change: one of its drag's, saved once the drag is released and no reading of
    /// it is still to come, never with the next drag's; then the values, and the frame.
    /// Written, `reading` is the tool's last applied, as RGB levels' `last_picked_color`.
    fn apply_pick(
        &mut self,
        on: OnTool,
        made: Picked,
        due: Due,
        reading: Reading,
        events: &mut Vec<Event>,
    ) -> Result<(), SessionError> {
        let started = std::time::Instant::now();
        // An earlier drag's picks are saved before a later one's, never merged with them.
        if self.pickers.gesture.is_some_and(|drag| drag < due.drag) {
            self.pickers.gesture = None;
            self.save_picks();
        }
        let changed = self.write_pick(on.tool, on.picker, made)?;
        let last = Last {
            picker: on.picker,
            reading,
            keys: due.keys,
            channel: on.channel,
        };
        self.pickers.last.insert(on.tool, last);
        if changed {
            self.pickers.gesture = Some(due.drag);
        }
        self.settle();
        if let Some(open) = &mut self.open {
            events.push(Event::Values(open.values(
                self.operations,
                &self.tools,
                self.applied,
            )));
        }
        // The step the drag's picks made, as it settled, after the values, as a batch sends
        // it.
        events.extend(self.history_event());
        if changed {
            match self.render(started, false, events) {
                Ok(Some(frame)) => events.push(Event::Frame(frame)),
                Ok(None) => {}
                Err(error) => events.push(Event::Failed(error)),
            }
            self.probe_alone(events);
        }
        Ok(())
    }

    /// A pick refused, writing nothing: the picker off, reported as refusing the command
    /// that asked for the reading.
    fn picker_refused(&mut self, command: u64, error: SessionError, events: &mut Vec<Event>) {
        tracing::error!(target: "pipe", "a pick refused: {error}");
        events.push(Event::Failed(SessionError::Refused {
            command,
            error: Box::new(error),
        }));
        self.picker_off(events);
    }

    /// Sends the active picker's reading, its parts the latest, where it changes what the
    /// client was sent last.
    fn send(
        &mut self,
        through: u64,
        picker: PhotoModeRef,
        region: Region,
        events: &mut Vec<Event>,
    ) {
        let pickers = &mut self.pickers;
        let reading = PickerReading {
            through,
            mode: picker,
            region,
            tool: pickers.tool.clone(),
            frame: pickers.frame,
        };
        let changed = pickers.sent.as_ref().is_none_or(|sent| {
            (sent.mode, sent.region, &sent.tool, sent.frame)
                != (reading.mode, reading.region, &reading.tool, reading.frame)
        });
        if changed {
            pickers.sent = Some(reading.clone());
            events.push(Event::Picker {
                through: reading.through,
                reading: Some(reading),
            });
        }
    }

    /// Whether `picker` is the one on.
    fn on(&self, picker: PhotoModeRef) -> bool {
        self.pickers
            .active
            .is_some_and(|active| active.picker == picker)
    }

    /// Turns the pickers off for the rest of the session, reporting why once, and
    /// a `Picker` with no reading where one was on: the frames go on without them.
    pub(super) fn pickers_fail(&mut self, error: String, events: &mut Vec<Event>) {
        tracing::error!(target: "pipe", "pickers off: {error}");
        let ended = self.auto_adjust_end();
        let on = self.pickers.active.is_some();
        let gesture = self.pickers.gesture.is_some();
        let owed = !self.pickers.owed.is_empty();
        self.pickers.clear();
        self.pickers.reducer = None;
        self.pickers.probe = None;
        self.pickers.failed = Some(error.clone());
        events.push(Event::Failed(SessionError::Pickers(error)));
        if on {
            events.push(Event::Picker {
                through: self.applied,
                reading: None,
            });
        }
        self.answer(gesture, owed);
        // The step a gesture under way or an auto adjust made, as `picker_off` sends it.
        if gesture || ended {
            events.extend(self.history_event());
        }
    }

    /// Whether the photo is live (decision 77): open, its raw uploaded, no open under way.
    /// Whether a picker may start: the photo live and the pickers not failed.
    pub(super) fn pickers_usable(&self) -> Result<(), SessionError> {
        if !self.live() {
            return Err(SessionError::NotLive);
        }
        match &self.pickers.failed {
            Some(failed) => Err(SessionError::Pickers(failed.clone())),
            None => Ok(()),
        }
    }

    /// Whether a pick that writes the edit may start: the edit neither view-only nor with
    /// a tool `Hide` hides, whose pick would read the view's (decision 78).
    pub(super) fn edit_pickable(&self) -> Result<(), SessionError> {
        let open = self.open.as_ref().ok_or(SessionError::NotLive)?;
        if let Some(view_only) = &open.view_only {
            return Err(SessionError::ViewOnly(view_only.clone()));
        }
        if !open.hidden.is_empty() {
            return Err(SessionError::Hidden);
        }
        Ok(())
    }

    pub(super) fn live(&self) -> bool {
        self.opening.is_none() && (self.open.as_ref()).is_some_and(|open| open.raw.input.is_some())
    }

    /// The maps between the open photo's coordinates and its original image's, as its
    /// edit gives them in the live frame, the tools `Hide` hides as if reset.
    pub(super) fn geometries(&self) -> Result<Geometries, SessionError> {
        let open = self.open.as_ref().ok_or(SessionError::NotLive)?;
        let live = open.live_image();
        let bound = edit::instances_over(
            &open.shown(),
            self.operations,
            &self.tools,
            &live,
            &open.base,
        );
        Ok(Geometries::of(&bound.instances, &live)?)
    }
}

/// The area from one corner, `from`, to the other, `to`, in any order, each clamped to the
/// photo.
fn spanned(from: [f32; 2], to: [f32; 2]) -> Region {
    let [from, to] = [from, to].map(picker::clamped);
    Region::Area([
        from[0].min(to[0]),
        from[1].min(to[1]),
        from[0].max(to[0]),
        from[1].max(to[1]),
    ])
}

/// What a one-shot pick of `region` reads with a picker of `kind`, on a photo of `aspect`:
/// an area as sent, as `Area` sets it; a point as a plain click there reads in darktable,
/// the point for a picker that takes points, the area a press there starts for an area
/// picker ([`Region::pressed`]).
fn read_once(region: Region, kind: Option<PickerKind>, aspect: f32) -> Region {
    match region {
        Region::Area([left, top, right, bottom]) => spanned([left, top], [right, bottom]),
        Region::Point(at) if kind == Some(PickerKind::Area) => {
            Region::Area(Region::pressed(picker::clamped(at), aspect))
        }
        Region::Point(at) => Region::Point(picker::clamped(at)),
    }
}

/// What `picker` of `tool` reads while the tool shows the channel tab `channel`: the
/// instance of its operation, and for a `Space::Tone` picker the tone's weights.
fn read_at(
    tool: &dyn apertrust_tools::ProcessingTool,
    picker: &Picker,
    channel: Option<&str>,
) -> (u32, Option<[f32; 3]>) {
    let tone = (picker.space == Space::Tone)
        .then(|| tool.tone(picker.id, channel))
        .flatten();
    (tool.picker_instance(picker.id, channel), tone)
}

/// Where instance `number` of `operation` reads among `planned`, each an operation's id
/// and its instance's number in the order they run: its own index where it runs, else the
/// index of the first after it, whose input is its input at its place whether or not it
/// runs (decision 140), past the last where none follows. Where no instance of the
/// operation runs, `None`, but with `order`, the ids of every operation in the order they
/// run ([`order_of`]), the index of the first planned operation after it in that order,
/// past the last where none follows: its input is what the operation would read.
pub(super) fn place<'a>(
    planned: impl Iterator<Item = (&'a str, u32)>,
    operation: &str,
    number: u32,
    order: Option<&[&str]>,
) -> Option<usize> {
    let planned: Vec<(&str, u32)> = planned.collect();
    let mut after = None;
    for (i, &(id, n)) in planned.iter().enumerate() {
        if id == operation {
            if n >= number {
                return Some(i);
            }
            after = Some(i + 1);
        }
    }
    if after.is_some() {
        return after;
    }
    let rank = |id: &str| order?.iter().position(|found| *found == id);
    let at = rank(operation)?;
    let later = planned
        .iter()
        .position(|&(id, _)| rank(id).is_some_and(|r| r > at));
    Some(later.unwrap_or(planned.len()))
}

/// Whether `tool` reads where its operation would run while none of its instances does, its
/// pickers and its readouts: a switched tool that plans none while on at its defaults
/// (`ProcessingTool::planned_while_on`, Levels'; decision 150).
pub(super) fn reads_unplanned(tool: &dyn ProcessingTool) -> bool {
    tool.definition().switched && !tool.planned_while_on()
}

/// `order`, the ids of the operations in the order they run for the edit, each at the slot
/// its tool places it ([`edit::Bound::order`], decision 151), for a picker or a readout
/// that reads where its operation would run ([`reads_unplanned`]); `None` for any other,
/// whose operation must run.
pub(super) fn order_of<'a>(order: &'a [&'static str], unplanned: bool) -> Option<&'a [&'a str]> {
    unplanned.then_some(order)
}

/// What a reading at the operation waiting for a staging buffer passes on to the newer one
/// replacing it: its due application, with its drag, where the newer has none. Where both
/// have one, the newer's applies; one of an earlier drag leaves that drag with no reading
/// still to come, so it is saved before the newer drag's applies.
fn keep_due(old: &Probed, new: &mut Probed) {
    if new.due.is_none() {
        new.due = old.due;
    }
}

/// Whether `tool`'s picker `picker` can start with `settings`
/// ([`apertrust_tools::ProcessingTool::picker_ready`]); a tool that panics there is taken
/// as not ready, so its picker picks nothing.
fn ready(
    tool: &dyn apertrust_tools::ProcessingTool,
    picker: &str,
    settings: &[(&'static str, ControlValue)],
) -> bool {
    let asked = catch_unwind(AssertUnwindSafe(|| tool.picker_ready(picker, settings)));
    asked.unwrap_or_else(|panic| {
        let message = panic_message(&*panic);
        let id = tool.definition().tool.id;
        tracing::warn!(target: "pipe", "tool {id}'s picker {picker} not ready: {message}");
        false
    })
}

/// Refuses settings that none of `pickers` reads ([`Picker::reads`]).
pub(super) fn check_settings(
    pickers: &[Picker],
    settings: &[(&'static str, ControlValue)],
) -> Result<(), SessionError> {
    match (settings.iter()).find(|(setting, _)| !Picker::reads(pickers, setting)) {
        Some(&(setting, _)) => Err(SessionError::UnknownSetting(setting)),
        None => Ok(()),
    }
}
