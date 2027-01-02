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

//! The photo modes in the session (decision 124; `docs/session-protocol.md`, Photo modes):
//! the one on, whatever its kind, view state never in the edit. A picker's state is the
//! pickers' (`session/pickers.rs`); an Adjust photo mode's, a tool's controls on the photo,
//! is kept here, across photos and with no photo open, and only `Off` and another `On` end
//! it. Its operation and view go to the live frame's plans alone as
//! `ImageContext::photo_mode` ([`Open::live_image`]), never an export's, a thumbnail's or a
//! still's. Its gestures write the edit through its tool, mapped from the photo to its
//! operation ([`Around`]), and its tool's marks, mapped back, ride in [`Event::PhotoMode`],
//! which tells which is on as it changes.
//!
//! An Adjust photo mode that reads (decision 139) has places, not gestures: the pointer's
//! while it is over the photo, kept in the photo's coordinates and mapped back through the
//! live frame's geometries each time it is measured, so an edit that moves the geometry
//! reads what is now under it, and a point a click fixes, kept in the original image's
//! coordinates as a picker's point, dropped as another photo opens. The session asks its
//! tool's readout there itself (`session/readouts.rs`), and its readings ride in the fact
//! ([`ModeReading`]). A scroll there writes through its tool from the reading at its
//! place, waiting for that reading where it is not current (`scroll`).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::Instant;

use apertrust_plugin::{Geometry, ImageContext, Operation, PhotoModeView, PlaceStats};
use apertrust_tools::photo_modes::{
    At, Keys, Mark, OperationGesture, PlaceRead, Placed, Shape, Stage,
};
use apertrust_tools::{AdjustDef, Base, ControlValue, Controls, ProcessingTool};

use super::history::Target;
use super::pickers::PickerEffect;
use super::tool_view::ViewOn;
use super::{Command, Effect, Engine, Event, Open, ReadoutState, SessionError, StepSource, values};
use crate::edit::{self, Edit};
use crate::picker::{
    ModeReading, PhotoGesture, PhotoModeCommand, PhotoModeKind, PhotoModeOn, PhotoModeRef, Place,
    PlaceReading,
};
use crate::pipeline::{self, Map};

/// The photo modes' state beyond the pickers', which the session keeps for its life.
#[derive(Default)]
pub(super) struct PhotoModes {
    /// The Adjust photo mode on, by its tool's id and its declaration; never while a
    /// picker is on.
    adjust: Option<(&'static str, &'static AdjustDef)>,
    /// The Adjust photo mode's drag under way, until its release.
    drag: Option<Drag>,
    /// The photo mode [`Event::PhotoMode`] last told.
    told: Option<PhotoModeOn>,
    /// Whether the `Step` applied now is a gesture's writes, which are set together
    /// ([`PhotoModes::writing`]).
    writing: bool,
    /// A reading Adjust photo mode's places (decision 139): the pointer's while it is over
    /// the photo, in the photo's coordinates, and the one a click fixed, in the original
    /// image's; none while no such mode is on.
    pointer: Option<[f32; 2]>,
    fixed: Option<[f32; 2]>,
    /// A reading Adjust photo mode's scroll waiting for its place's reading (decision 139).
    scroll: Option<scroll::Waiting>,
    /// The target of the `Step` applied now where it is a scroll's writes: its photo mode,
    /// which a run of scrolls merges by (`docs/history.md`, Merging consecutive changes).
    scrolling: Option<Target>,
}

impl PhotoModes {
    /// Whether the `Step` applied now is an Adjust photo mode's gesture's writes, which
    /// [`Engine::apply_step`] sets together, each checked against the others' new values, so
    /// a frame dragged far in one step is never checked against the margins it is leaving;
    /// a client's `Step` applies in order.
    pub(super) fn writing(&self) -> bool {
        self.writing
    }

    /// A reading Adjust photo mode's places, the pointer's and the fixed one, in the
    /// original image's coordinates (decision 139): the pointer's mapped there by `back`,
    /// through the live frame's geometries now, none where they fail.
    pub(super) fn places(
        &self,
        back: impl FnOnce([f32; 2]) -> Option<[f32; 2]>,
    ) -> [Option<Place>; 2] {
        [self.pointer.and_then(back), self.fixed].map(|at| at.map(Place::Point))
    }

    /// The photo mode a scroll's writes applied now have as their target, which a run of
    /// scrolls merges by, whatever controls each writes; none for any other change.
    pub(super) fn scrolling(&self) -> Option<Target> {
        self.scrolling.clone()
    }
}

/// A drag of the Adjust photo mode on, under way.
#[derive(Clone)]
pub(super) struct Drag {
    /// Its press as sent, the photo's coordinates, which tells its steps from another drag's.
    press: [f32; 2],
    /// Its tool's every control as it began, which each of its steps is worked from.
    began: Controls,
    /// Its press mapped as it began, and the operation's stage then, which it is measured
    /// in.
    from: At,
    stage: Stage,
    /// The keys held at its press, which its every step is read with.
    keys: Keys,
    /// As its tool last read it.
    under_way: OperationGesture,
}

impl Drag {
    /// The drag as its tool last read it, which its marks are given.
    pub(super) fn under_way(&self) -> OperationGesture {
        self.under_way
    }
}

impl Engine {
    /// [`super::Command::PhotoMode`]: an Adjust photo mode's `On` and `Off` here, a
    /// reading one's places too (decision 139), and a picker's commands the pickers', a
    /// picker turning on ending the Adjust photo mode on. A picker's moves while an Adjust
    /// photo mode that reads nothing is on, and a one-shot pick naming one, are refused
    /// ([`SessionError::NotPick`]), and `Pointer` with no reading one on
    /// ([`SessionError::NoGesture`]); a channel tab then does nothing, as with no picker
    /// on, since the app sends it as the tab changes.
    pub(super) fn photo_mode(
        &mut self,
        command: PhotoModeCommand,
        events: &mut Vec<Event>,
    ) -> Result<PickerEffect, SessionError> {
        let adjusting = self.photo_modes.adjust.is_some();
        let reading = (self.photo_modes.adjust).is_some_and(|(_, adjust)| adjust.reads.is_some());
        match &command {
            PhotoModeCommand::On {
                mode: PhotoModeRef::Tool { tool, mode },
                area,
                settings,
                channel,
                ..
            } => {
                if let Some(declared) = self.adjust_declared(tool, mode) {
                    if *area || !settings.is_empty() || channel.is_some() {
                        return Err(SessionError::NotPick);
                    }
                    let mut effect = self.adjust_on(Some(declared), events);
                    if self.reading_tool_on(declared)? {
                        (effect.values, effect.render, effect.save) = (true, true, true);
                    }
                    return Ok(effect);
                }
            }
            PhotoModeCommand::Once {
                mode: PhotoModeRef::Tool { tool, mode },
                ..
            } if self.adjust_declared(tool, mode).is_some() => {
                return Err(SessionError::NotPick);
            }
            PhotoModeCommand::Off if adjusting => return Ok(self.adjust_on(None, events)),
            // The turn applies a gesture as a change of the edit (`Self::photo_mode_gesture`).
            PhotoModeCommand::Gesture { .. } => return Err(SessionError::NoGesture),
            PhotoModeCommand::Pointer { .. } if !reading => return Err(SessionError::NoGesture),
            PhotoModeCommand::Pointer { at } => return self.pointer_at(*at),
            PhotoModeCommand::Point { at, .. } if reading => return self.fix(*at),
            PhotoModeCommand::Point { .. }
            | PhotoModeCommand::Area { .. }
            | PhotoModeCommand::Switch
            | PhotoModeCommand::Reset
                if adjusting =>
            {
                return Err(SessionError::NotPick);
            }
            PhotoModeCommand::On { .. }
            | PhotoModeCommand::Once { .. }
            | PhotoModeCommand::Off
            | PhotoModeCommand::Point { .. }
            | PhotoModeCommand::Area { .. }
            | PhotoModeCommand::Switch
            | PhotoModeCommand::Reset
            | PhotoModeCommand::Settings { .. }
            | PhotoModeCommand::Channel { .. } => {}
        }
        self.picker(command, events)
    }

    /// [`PhotoModeCommand::Pointer`] for the reading Adjust photo mode on (decision 139):
    /// its pointer's place at `at`, kept in the photo's coordinates and mapped back into the
    /// original image's through the live frame's geometries each time it is measured
    /// ([`Self::mode_places`]), so an edit or a history move that changes them reads what
    /// is now under the pointer with no new `Pointer`; none as it leaves the photo, and with
    /// no photo open. View state: measured after the turn's commands, nothing written, and
    /// nothing rendered but the frame that builds the pipeline again after `FreeMemory`
    /// (`render_freed`).
    fn pointer_at(&mut self, at: Option<[f32; 2]>) -> Result<PickerEffect, SessionError> {
        self.photo_modes.pointer = at.filter(|_| self.open.is_some());
        self.drop_moved_scroll();
        Ok(PickerEffect::default())
    }

    /// [`PhotoModeCommand::Point`] for the reading Adjust photo mode on (decision 139): the
    /// point it fixes, `at`, in the photo's coordinates, kept in the original image's;
    /// refused with no photo open ([`SessionError::NotLive`]). View state, as
    /// [`Self::pointer_at`]. An `Area` is refused, as for every Adjust photo mode
    /// ([`SessionError::NotPick`]): a drag fixes nothing.
    fn fix(&mut self, at: [f32; 2]) -> Result<PickerEffect, SessionError> {
        self.photo_modes.fixed = Some(self.geometries()?.back(at));
        self.drop_moved_scroll();
        Ok(PickerEffect::default())
    }

    /// A reading Adjust photo mode's places, the pointer's and the fixed one, in the
    /// original image's coordinates (decision 139), the pointer's mapped back through the
    /// live frame's geometries now.
    pub(super) fn mode_places(&self) -> [Option<Place>; 2] {
        (self.photo_modes).places(|at| Some(self.geometries().ok()?.back(at)))
    }

    /// The reading Adjust photo mode's places dropped, as the photo they name is left: the
    /// fixed one names a tone of that photo, and the pointer's moves on with the next
    /// `Pointer` (decision 139).
    pub(super) fn forget_places(&mut self) {
        (self.photo_modes.pointer, self.photo_modes.fixed) = (None, None);
        self.photo_modes.scroll = None;
    }

    /// What the reading Adjust photo mode `adjust` of the tool `id` read at its places
    /// (decision 139): each place as drawn in the photo's coordinates, through the live
    /// frame's geometries, with what its newest reading read there where that was counted
    /// at the place and the operation is planned, not while its tool is off; no place with
    /// no photo open. Then its tool's readouts of the reading at the place shown
    /// ([`Self::mode_readouts`]).
    fn mode_reading(&mut self, id: &str, adjust: &AdjustDef, readout: &str) -> ModeReading {
        let operation = adjust.operation;
        let read = self.readouts.mode_read(operation, readout);
        let planned = (self.open.as_ref())
            .and_then(|open| open.viewport.pipeline.as_ref())
            .is_some_and(|pipeline| pipeline.readout_key(operation, 0, readout).is_some());
        let geometries = self.geometries().ok();
        let places = (self.photo_modes).places(|at| Some(geometries.as_ref()?.back(at)));
        let at = |index: usize| {
            let place = places[index]?;
            let Place::Point(point) = place else {
                return None;
            };
            let read = read.filter(|_| planned && self.readouts.read_at(index, place));
            Some(PlaceReading {
                at: geometries.as_ref()?.forward(point),
                stats: read.and_then(|read| read.stats[index]),
            })
        };
        let mut reading = ModeReading {
            through: read.map_or(0, |read| read.through),
            pointer: at(0),
            fixed: at(1),
            readouts: Vec::new(),
        };
        let shown = reading.shown().and_then(|place| place.stats);
        reading.readouts = self.mode_readouts(id, adjust.id, shown.as_ref());
        reading
    }

    /// Each readout of the tool `id`'s lines that shows its photo mode `mode`'s reading
    /// (`ReadoutDef::mode`), as the tool gives it for `shown`, what was read at the place
    /// shown, and its controls now, the edit's over the defaults: Change follows the bands.
    /// With no photo open, or where the tool's code panics, each reads none, and a warning
    /// says so once for the photo, as the tool's state's readouts' does.
    fn mode_readouts(
        &mut self,
        id: &str,
        mode: &str,
        shown: Option<&PlaceStats>,
    ) -> Vec<ReadoutState> {
        let Ok(tool) = edit::tool(&self.tools, id) else {
            return Vec::new();
        };
        let definition = tool.definition();
        let read = self.open.as_mut().and_then(|open| {
            let values = open.edit.every(tool, &open.image, &open.base);
            let image = values::for_tool(
                tool,
                &open.edit,
                &self.tools,
                self.operations,
                &open.image,
                &open.base,
            );
            let read = catch_unwind(AssertUnwindSafe(|| {
                (definition.mode_readouts(mode))
                    .map(|readout| tool.readout(readout.id, &values, &image, shown))
                    .collect::<Vec<_>>()
            }));
            read.map_err(|panic| {
                open.failed
                    .readouts_panicked(definition.tool.id, panic.as_ref())
            })
            .ok()
        });
        (definition.mode_readouts(mode))
            .enumerate()
            .map(|(i, readout)| ReadoutState {
                id: readout.id,
                readout: read.as_ref().and_then(|read| read[i]),
            })
            .collect()
    }

    /// [`PhotoModeCommand::Gesture`], sent at `at`: what the Adjust photo mode on's tool
    /// writes for it, its points mapped to the photo mode's operation, a drag's press once
    /// as it begins and kept at the same distance from the operation's centre as its steps
    /// change the operation's extents, applied as a `Step` of source You of a `SetControl`
    /// for each control written, `done` on the release, so a drag's steps are one change of
    /// a gesture its release completes, one history step, which merges with the change
    /// before it as any control's change does. Its keys are those its first step was sent
    /// with, the press's, whatever its later steps carry. A release that writes nothing completes the
    /// steps before it. A scroll is a reading mode's, worked from its place's reading
    /// ([`Self::scroll`]). Refused with no photo mode on that takes it, before the photo is
    /// live, on a photo open for viewing only and while `Hide` hides a tool, as a picker's
    /// `On` is.
    pub(super) fn photo_mode_gesture(
        &mut self,
        gesture: PhotoGesture,
        done: bool,
        at: Instant,
    ) -> Result<Effect, SessionError> {
        let (id, adjust) = (self.photo_modes.adjust)
            .filter(|(_, adjust)| adjust.takes(&gesture))
            .ok_or(SessionError::NoGesture)?;
        self.gesture_allowed()?;
        if let PhotoGesture::Scroll {
            at: point,
            steps,
            size,
        } = gesture
        {
            return self.scroll(id, adjust, point, (steps, size), at);
        }
        let open = self.open.as_ref().ok_or(SessionError::NotLive)?;
        let live = open.live_image();
        let photo = Photo::of(&self.tools, self.operations, open, &live);
        let drag = self.photo_modes.drag.as_ref();
        let edits = (&open.edit, &*open.shown());
        let (writes, drag) = dragged((id, adjust), drag, (gesture, done), edits, &photo)?;
        self.photo_modes.drag = drag;
        let gesture_on = (open.gesture.as_ref()).is_some_and(|under_way| under_way.tool == id);
        let commands = set_controls(id, writes.as_ref(), done);
        if commands.is_empty() {
            // The release of a drag whose steps wrote completes them as one step.
            if done && gesture_on {
                self.end_gesture();
                return Ok(Effect {
                    save: true,
                    ..Effect::default()
                });
            }
            return Ok(Effect::default());
        }
        let step = Command::Step {
            source: StepSource::You,
            note: None,
            commands,
        };
        self.photo_modes.writing = true;
        let applied = self.apply_edit(step, at);
        self.photo_modes.writing = false;
        applied
    }

    /// Whether the open photo takes a gesture of its Adjust photo mode, as a picker's `On`
    /// is refused: not before it is live, on a photo open for viewing only, nor while
    /// `Hide` hides a tool.
    fn gesture_allowed(&self) -> Result<(), SessionError> {
        if !self.live() {
            return Err(SessionError::NotLive);
        }
        let open = self.open.as_ref().ok_or(SessionError::NotLive)?;
        if let Some(view_only) = &open.view_only {
            return Err(SessionError::ViewOnly(view_only.clone()));
        }
        if !open.hidden.is_empty() {
            return Err(SessionError::Hidden);
        }
        Ok(())
    }

    /// The live frame's geometries around `operation`, a photo mode's, as the shown edit
    /// plans them with the photo mode's view, the tools `Hide` hides as if reset.
    fn around(&self, operation: &str) -> Result<Around, SessionError> {
        let open = self.open.as_ref().ok_or(SessionError::NotLive)?;
        let live = open.live_image();
        let photo = Photo::of(&self.tools, self.operations, open, &live);
        around(&open.shown(), &photo, operation)
    }

    /// The Adjust photo mode on's marks, its tool's controls on the photo
    /// (`ProcessingTool::marks`), given a reading mode's places as `reading` has them
    /// ([`Around::read`]), mapped forward to the photo as the viewport shows it, a point
    /// that is not a number leaving its mark out; none while no photo is live.
    fn adjust_marks(
        &self,
        id: &'static str,
        adjust: &'static AdjustDef,
        reading: Option<&ModeReading>,
    ) -> Vec<Mark> {
        let (Some(open), true) = (&self.open, self.live()) else {
            return Vec::new();
        };
        let live = open.live_image();
        let photo = Photo::of(&self.tools, self.operations, open, &live);
        let under_way = (self.photo_modes.drag.as_ref()).map(|drag| drag.under_way);
        let on = AdjustOn {
            id,
            adjust,
            under_way,
            reading: reading.cloned(),
        };
        marks(&open.edit, &open.shown(), &photo, &on)
    }

    /// The Adjust photo mode on, with its drag under way and a reading mode's reading as
    /// last told, for the marks of an edit other than the open photo's, a geometry drag's
    /// waiting step's (decision 181); none while none is on.
    pub(super) fn adjust_now(&self) -> Option<AdjustOn> {
        let (id, adjust) = self.photo_modes.adjust?;
        let under_way = (self.photo_modes.drag.as_ref()).map(|drag| drag.under_way);
        let told = self.photo_modes.told.as_ref();
        Some(AdjustOn {
            id,
            adjust,
            under_way,
            reading: told.and_then(|told| told.reading.clone()),
        })
    }

    /// The Adjust photo mode's drag under way, whose waiting steps a geometry drag's
    /// reading maps on a copy between a frame's chunks (decision 181); none while none is.
    pub(super) fn adjust_drag(&self) -> Option<&Drag> {
        self.photo_modes.drag.as_ref()
    }

    /// `tool`'s Adjust photo mode `mode`, with its tool's id as the session holds it; none
    /// where the tool lacks one so called, its picker's or none at all.
    fn adjust_declared(
        &self,
        tool: &str,
        mode: &str,
    ) -> Option<(&'static str, &'static AdjustDef)> {
        let found = edit::tool(&self.tools, tool).ok()?;
        let definition = found.definition();
        Some((definition.tool.id, definition.adjust_mode(mode)?))
    }

    /// A reading Adjust photo mode `adjust` turning on turns its tool on where it is off,
    /// as a picker's `On` does ([`Self::turn_tool_on`]), so it reads at once (decision
    /// 139): on a live photo that takes a pick, any other left as it is, the mode on all
    /// the same. Whether the edit changed. Every other Adjust photo mode leaves its tool
    /// to its first gesture (decision 124).
    fn reading_tool_on(
        &mut self,
        (tool, adjust): (&'static str, &'static AdjustDef),
    ) -> Result<bool, SessionError> {
        if adjust.reads.is_none() || !self.live() || self.edit_pickable().is_err() {
            return Ok(false);
        }
        let found = edit::tool(&self.tools, tool)?;
        let on = (self.open.as_ref()).is_some_and(|open| open.edit.is_on(found));
        if on {
            return Ok(false);
        }
        self.turn_tool_on(found, false)
    }

    /// `adjust` the Adjust photo mode on, or none, a picker on turned off first: the
    /// values and the frame again where its view changes the live frame.
    fn adjust_on(
        &mut self,
        adjust: Option<(&'static str, &'static AdjustDef)>,
        events: &mut Vec<Event>,
    ) -> PickerEffect {
        if adjust.is_some() {
            self.picker_off(events);
        }
        let changed = self.set_adjust(adjust);
        PickerEffect {
            values: changed,
            render: changed,
            ..PickerEffect::default()
        }
    }

    /// `adjust` the Adjust photo mode on, or none, as `On` and `Off` set it and a picker
    /// turning on ends it. Returns whether the open photo's live frame changes: the
    /// operation of the view given before or now is in its shown edit.
    pub(super) fn set_adjust(
        &mut self,
        adjust: Option<(&'static str, &'static AdjustDef)>,
    ) -> bool {
        self.photo_modes.adjust = adjust;
        self.photo_modes.drag = None;
        self.forget_places();
        let reads = adjust.and_then(|(tool, adjust)| Some((tool, adjust.operation, adjust.reads?)));
        self.readouts.set_mode(reads);
        let view = self.photo_mode_view();
        let Some(open) = &mut self.open else {
            return false;
        };
        let before = std::mem::replace(&mut open.photo_mode, view);
        if before == open.photo_mode {
            return false;
        }
        let shown = edit::instances_over(
            &open.shown(),
            self.operations,
            &self.tools,
            &open.image,
            &open.base,
        );
        let either =
            |id: &str| (before.iter().chain(&open.photo_mode)).any(|view| view.operation == id);
        (shown.instances.iter()).any(|instance| either(instance.operation.manifest().id))
    }

    /// The Adjust photo mode on's operation and view, as its declaration gives them, for
    /// the live frame's plans; none where none is on.
    pub(super) fn photo_mode_view(&self) -> Option<PhotoModeView> {
        let (_, adjust) = self.photo_modes.adjust?;
        Some(PhotoModeView {
            operation: adjust.operation.to_owned(),
            view: adjust.view.map(str::to_owned),
        })
    }

    /// The photo mode on, of either kind: a picker turned on by `On`, a one-shot pick's
    /// being no photo mode of the person's; or the Adjust photo mode, with its marks, and
    /// a reading one's readings.
    fn photo_mode_on(&mut self) -> Option<PhotoModeOn> {
        if let Some(mode) = self.pickers.on_picker() {
            return Some(PhotoModeOn {
                mode,
                kind: PhotoModeKind::Pick,
                marks: Vec::new(),
                reading: None,
            });
        }
        let (tool, adjust) = self.photo_modes.adjust?;
        let reading = (adjust.reads).map(|readout| self.mode_reading(tool, adjust, readout));
        Some(PhotoModeOn {
            mode: PhotoModeRef::Tool {
                tool,
                mode: adjust.id,
            },
            kind: PhotoModeKind::Adjust,
            marks: self.adjust_marks(tool, adjust, reading.as_ref()),
            reading,
        })
    }

    /// The Adjust photo mode's drag under way dropped, as the photo it was on is left.
    pub(super) fn forget_drag(&mut self) {
        self.photo_modes.drag = None;
    }

    /// [`Event::PhotoMode`] where the photo mode on, or its marks or readings, differ from
    /// those last told, through every command applied: after each command, and as the turn
    /// ends, whatever turned it on or off, moved its marks or places, or brought a reading.
    pub(super) fn tell_photo_mode(&mut self, events: &mut Vec<Event>) {
        let on = self.photo_mode_on();
        if on != self.photo_modes.told {
            self.photo_modes.told = on.clone();
            events.push(Event::PhotoMode {
                through: self.applied,
                on,
            });
        }
    }

    /// [`Event::PhotoMode`] whatever was told last, as a panicked turn's events are lost.
    pub(super) fn photo_mode_told_again(&mut self, events: &mut Vec<Event>) {
        let on = self.photo_mode_on();
        self.photo_modes.told = on.clone();
        events.push(Event::PhotoMode {
            through: self.applied,
            on,
        });
    }
}

/// What a tool's gesture `writes` of the tool `id`, as `SetControl`s, `done` or not
/// ([`written`]).
fn set_controls(id: &str, writes: Option<&Controls>, done: bool) -> Vec<Command> {
    (written(writes).into_iter())
        .map(|(control, value)| Command::SetControl {
            tool: id.to_owned(),
            control: control.to_owned(),
            value,
            done,
        })
        .collect()
}

/// The controls a tool's gesture `writes`, with their values: a number it gives that is
/// not finite left out.
pub(super) fn written(writes: Option<&Controls>) -> Vec<(&'static str, ControlValue)> {
    (writes.into_iter().flat_map(Controls::iter))
        .filter(|(_, value)| match value {
            ControlValue::Number(number) => number.is_finite(),
            _ => true,
        })
        .map(|(control, value)| (control, value.clone()))
        .collect()
}

/// A step of a drag of the Adjust photo mode `(id, adjust)`, `gesture` and `done` as the
/// client sent them, on `edit`, whose live frame shows `shown`, on `photo`, `drag` the drag
/// its steps before it left: what the mode's tool writes for it, and the drag as it goes
/// on, none once it is released. A step from the same press goes on with the drag, its
/// press where it was mapped as it began, before its steps moved the geometry, with the
/// keys held then; any other begins one, from the tool's values, or what it shows while it
/// is off. The session's gesture ([`Engine::photo_mode_gesture`]) and a geometry drag's
/// waiting step, mapped on a copy between a frame's chunks (decision 181), alike; a scroll
/// is no drag ([`SessionError::NoGesture`]).
pub(super) fn dragged(
    (id, adjust): (&'static str, &'static AdjustDef),
    drag: Option<&Drag>,
    (gesture, done): (PhotoGesture, bool),
    (edit, shown): (&Edit, &Edit),
    photo: &Photo,
) -> Result<(Option<Controls>, Option<Drag>), SessionError> {
    let PhotoGesture::Drag {
        from: press,
        to,
        secondary,
        keys,
        border,
    } = gesture
    else {
        return Err(SessionError::NoGesture);
    };
    let tool = edit::tool(photo.tools, id)?;
    let around = around(shown, photo, adjust.operation)?;
    let (began, from, stage, keys) = match drag {
        Some(Drag {
            press: pressed,
            began,
            from,
            stage,
            keys,
            under_way: OperationGesture::Drag { secondary: was, .. },
        }) if *pressed == press && *was == secondary => (began.clone(), *from, *stage, *keys),
        _ => (
            match edit.every(tool, photo.image, photo.base) {
                every if edit.is_on(tool) => every,
                every => tool.off_values(&every, photo.image, photo.base),
            },
            around.at(press),
            around.stage,
            keys,
        ),
    };
    let mapped = OperationGesture::Drag {
        from: restaged(from, stage, around.stage),
        pressed: from,
        to: around.at(to),
        secondary,
        keys,
        border: around.border(border),
        done,
    };
    // The photo's context as the tool's code is handed it, with its stage.
    let image = values::for_tool(
        tool,
        edit,
        photo.tools,
        photo.operations,
        photo.image,
        photo.base,
    );
    let writes = tool.gesture(adjust.id, &mapped, around.stage, &began, &image);
    let drag = (!done).then_some(Drag {
        press,
        began,
        from,
        stage,
        keys,
        under_way: mapped,
    });
    Ok((writes, drag))
}

/// The live frame's geometries around a photo mode's operation: what maps a point between
/// the photo as the viewport shows it and the operation's input and output, each map at
/// full resolution, as darktable's `dt_dev_distort_transform_plus` composes them from the
/// module's place.
struct Around {
    /// The operation's input and output.
    stage: Stage,
    /// Its own map, from its input to its output; none where it is not planned or moves
    /// no pixel.
    own: Option<Box<dyn Geometry>>,
    /// Every map after it, each with its input's extent, in pipeline order.
    after: Vec<Map>,
    /// The photo as the viewport shows it, at full resolution.
    extent: [u32; 2],
}

impl Around {
    /// A point 0 to 1 across the photo at the operation: back through every map after it to
    /// its output, then through its own to its input. A map with no place for it leaves it
    /// where it is, outside the photo too, as a drag over the Viewer around it.
    fn at(&self, point: [f32; 2]) -> At {
        let mut at = pixels(point, self.extent);
        for (input, geometry) in self.after.iter().rev() {
            at = geometry.backward(*input, at).unwrap_or(at);
        }
        let output = share(at, self.stage.output);
        if let Some(own) = &self.own {
            at = own.backward(self.stage.input, at).unwrap_or(at);
        }
        At {
            input: share(at, self.stage.input),
            output,
        }
    }

    /// A length across and down the photo, in its shares, in shares of the operation's
    /// input: as many of its pixels as of the photo's at full resolution.
    fn border(&self, border: [f32; 2]) -> [f32; 2] {
        share(pixels(border, self.extent), self.stage.input)
    }

    /// A reading mode's places as its tool's marks read them (decision 139), the fixed one
    /// first, then the pointer's, whose mark is drawn over it: the fixed point in the
    /// operation's output, back through every map after it from the photo, each with what
    /// was read there.
    fn read(&self, reading: &ModeReading) -> Vec<PlaceRead> {
        let fixed = reading.fixed.map(|place| PlaceRead {
            place: Placed::Point(self.at(place.at).output),
            stats: place.stats,
        });
        let pointer = (reading.pointer).map(|place| PlaceRead {
            place: Placed::Pointer,
            stats: place.stats,
        });
        fixed.into_iter().chain(pointer).collect()
    }

    /// A point 0 to 1 across the operation's output on the photo: forward through every
    /// map after it.
    fn forward(&self, point: [f32; 2]) -> [f32; 2] {
        let mut at = pixels(point, self.stage.output);
        for (input, geometry) in &self.after {
            at = geometry.forward(*input, at).unwrap_or(at);
        }
        share(at, self.extent)
    }
}

/// `at`, measured in `then`, measured in `now` at the same distance in pixels from the
/// centre of the operation's input and output: a drag's press, as its steps change the
/// extents, as rotate and perspective's turn grows its uncropped output about its centre.
/// Where a side is unchanged the point is kept exactly, so a drag back at its press, or a
/// line of no length, reaches its tool as one.
fn restaged(at: At, then: Stage, now: Stage) -> At {
    let restage = |point: [f32; 2], then: [u32; 2], now: [u32; 2]| {
        [0, 1].map(|a| {
            if then[a] == now[a] {
                return point[a];
            }
            0.5 + (point[a] - 0.5) * then[a] as f32 / now[a].max(1) as f32
        })
    };
    At {
        input: restage(at.input, then.input, now.input),
        output: restage(at.output, then.output, now.output),
    }
}

/// `point`, 0 to 1 across an image of `extent`, in its pixels.
fn pixels(point: [f32; 2], extent: [u32; 2]) -> [f32; 2] {
    [0, 1].map(|a| point[a] * extent[a] as f32)
}

/// `at`, in the pixels of an image of `extent`, 0 to 1 across it.
fn share(at: [f32; 2], extent: [u32; 2]) -> [f32; 2] {
    [0, 1].map(|a| at[a] / extent[a].max(1) as f32)
}

impl Open {
    /// The image context the live frame is planned with ([`live`]).
    pub(super) fn live_image(&self) -> ImageContext {
        live(&self.image, self.photo_mode.as_ref(), self.view.as_ref())
    }
}

/// What a photo mode's geometries and marks are worked out from, besides the edit: the
/// session's tools and operations, and the open photo's image context, the live frame's
/// ([`live`]) and its operations' defaults.
pub(super) struct Photo<'a> {
    pub(super) tools: &'a [&'static dyn ProcessingTool],
    pub(super) operations: &'static [&'static dyn Operation],
    pub(super) image: &'a ImageContext,
    pub(super) live: &'a ImageContext,
    pub(super) base: &'a Base,
}

impl<'a> Photo<'a> {
    /// The open photo `open`'s, with the session's `tools` and `operations`, its live frame's
    /// image context `live`.
    pub(super) fn of(
        tools: &'a [&'static dyn ProcessingTool],
        operations: &'static [&'static dyn Operation],
        open: &'a Open,
        live: &'a ImageContext,
    ) -> Self {
        Self {
            tools,
            operations,
            image: &open.image,
            live,
            base: &open.base,
        }
    }
}

/// The Adjust photo mode on, by its tool's id and its declaration, with its drag under way
/// and a reading mode's reading, which its marks are given.
#[derive(Clone)]
pub(super) struct AdjustOn {
    pub(super) id: &'static str,
    pub(super) adjust: &'static AdjustDef,
    pub(super) under_way: Option<OperationGesture>,
    pub(super) reading: Option<ModeReading>,
}

/// The live frame's geometries around `operation`, a photo mode's, as `shown`, the edit as
/// the live frame shows it, plans them on `photo`'s live image context.
fn around(shown: &Edit, photo: &Photo, operation: &str) -> Result<Around, SessionError> {
    let live = photo.live;
    let bound = edit::instances_over(shown, photo.operations, photo.tools, live, photo.base);
    let instances = &bound.instances;
    let order = |id: &str| (photo.operations.iter()).position(|op| op.manifest().id == id);
    let place = order(operation);
    // The instances before the operation's place, its own, and those after it.
    let split = (instances.iter())
        .position(|instance| order(instance.operation.manifest().id) >= place)
        .unwrap_or(instances.len());
    let own = (instances.get(split))
        .is_some_and(|instance| instance.operation.manifest().id == operation);
    let after = if own { split + 1 } else { split };
    let before = pipeline::geometries_from(&instances[..split], live, [live.width, live.height])?;
    let input = (before.last()).map_or([live.width, live.height], |(input, g)| g.extent(*input));
    let own = pipeline::geometries_from(&instances[split..after], live, input)?.pop();
    let output = (own.as_ref()).map_or(input, |(input, g)| g.extent(*input));
    let after = pipeline::geometries_from(&instances[after..], live, output)?;
    let extent = (after.last()).map_or(output, |(input, g)| g.extent(*input));
    Ok(Around {
        stage: Stage { input, output },
        own: own.map(|(_, geometry)| geometry),
        after,
        extent,
    })
}

/// The Adjust photo mode `on`'s marks, its tool's controls on the photo
/// (`ProcessingTool::marks`) of `edit`, whose live frame shows `shown`, given a reading
/// mode's places as its reading has them ([`Around::read`]), mapped forward to the photo as
/// the viewport shows it, a point that is not a number leaving its mark out.
pub(super) fn marks(edit: &Edit, shown: &Edit, photo: &Photo, on: &AdjustOn) -> Vec<Mark> {
    let (Ok(tool), Ok(around)) = (
        edit::tool(photo.tools, on.id),
        around(shown, photo, on.adjust.operation),
    ) else {
        return Vec::new();
    };
    let values = (edit.is_on(tool)).then(|| edit.every(tool, photo.image, photo.base));
    let image = values::for_tool(
        tool,
        edit,
        photo.tools,
        photo.operations,
        photo.image,
        photo.base,
    );
    let read = (on.reading.as_ref()).map_or_else(Vec::new, |reading| around.read(reading));
    let marks = tool.marks(
        on.adjust.id,
        values.as_ref(),
        on.under_way.as_ref(),
        &read,
        &image,
    );
    let finite = |point: &[f32; 2]| point.iter().all(|v| v.is_finite());
    (marks.into_iter())
        .map(|mark| Mark {
            shape: match mark.shape {
                Shape::Line(ends) => Shape::Line(ends.map(|end| around.forward(end))),
                Shape::Outline(corners) => {
                    Shape::Outline(corners.into_iter().map(|c| around.forward(c)).collect())
                }
                Shape::Pointer => Shape::Pointer,
                Shape::Point(point) => Shape::Point(around.forward(point)),
            },
            ..mark
        })
        .filter(|mark| match &mark.shape {
            Shape::Line(ends) => ends.iter().all(finite),
            Shape::Outline(corners) => corners.iter().all(finite),
            Shape::Pointer => true,
            Shape::Point(point) => finite(point),
        })
        .collect()
}

/// The image context the live frame is planned with: the photo's `image`, with the Adjust
/// photo mode on's operation and view as `photo_mode`, the View on as `view` (decision
/// 107), colorout marking the colours outside the output profile's gamut for the Viewer's
/// overlay (`ImageContext::marks_gamut`), and setup work that may take long left to a job,
/// as in every plan the engine thread builds (`ImageContext::defer_setup`, decision 179).
/// Of the open photo's fields alone, so a render can borrow them beside its others.
pub(super) fn live(
    image: &ImageContext,
    photo_mode: Option<&PhotoModeView>,
    view: Option<&ViewOn>,
) -> ImageContext {
    ImageContext {
        photo_mode: photo_mode.cloned(),
        view: view.map(ViewOn::operation_view),
        marks_gamut: true,
        defer_setup: true,
        ..image.clone()
    }
}

mod scroll;
