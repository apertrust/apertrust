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

//! A reading Adjust photo mode's scroll in the session (decision 139;
//! `docs/session-protocol.md`, Photo modes), the Tone equalizer's on the photo first: its
//! notches at the pointer, whose place moves there, or at the fixed place, worked by the
//! tool from the reading at that place (`OperationGesture::Scroll`) and applied as one
//! completed change whose target is the photo mode, so a run of them merges into one
//! history step. A scroll whose place has no current reading waits for it, later notches
//! there added, and is applied as it arrives, as a pick is; a move of its place first drops
//! it, as darktable drops a scroll it cannot read. While the tool is off the first scroll
//! turns it on and writes nothing, as darktable's does.

use std::time::Instant;

use apertrust_plugin::PlaceStats;
use apertrust_tools::AdjustDef;
use apertrust_tools::photo_modes::{OperationGesture, StepSize};

use super::set_controls;
use crate::edit;
use crate::picker::Place;
use crate::session::history::Target;
use crate::session::{Command, Effect, Engine, Event, SessionError, StepSource, values};

/// The pointer's place and the fixed one, by their index in [`Engine::mode_places`].
const POINTER: usize = 0;
const FIXED: usize = 1;

/// A scroll waiting for its place's reading.
pub(super) struct Waiting {
    /// Its place, the pointer's or the fixed one, by its index, and where it was.
    index: usize,
    place: Place,
    /// Its notches, a later scroll's of the same size at the same place added.
    steps: i32,
    size: StepSize,
    /// When its first scroll was sent, which its change is timed by, and which command
    /// that was, which a refusal names.
    at: Instant,
    command: u64,
}

impl Engine {
    /// The waiting scroll dropped where its place has moved since it was sent.
    pub(super) fn drop_moved_scroll(&mut self) {
        if let Some(waiting) = &self.photo_modes.scroll
            && self.mode_places()[waiting.index] != Some(waiting.place)
        {
            self.photo_modes.scroll = None;
        }
    }

    /// A scroll of `steps` notches of `size` for the reading Adjust photo mode `adjust` of
    /// the tool `id`, sent at `at`: at the pointer `point`, which moves the pointer's place
    /// there, or with `None` at the fixed place, refused with none ([`SessionError::NoGesture`]).
    /// Applied at once where its place's reading is current, else kept until it arrives
    /// ([`Self::scroll_read`]); nothing where the place misses the image. While the tool is
    /// off it turns the tool on, one step as `Enable` makes, and writes no control.
    pub(super) fn scroll(
        &mut self,
        id: &'static str,
        adjust: &'static AdjustDef,
        point: Option<[f32; 2]>,
        (steps, size): (i32, StepSize),
        at: Instant,
    ) -> Result<Effect, SessionError> {
        let index = match point {
            Some(point) => {
                self.pointer_at(Some(point))?;
                POINTER
            }
            None => FIXED,
        };
        let place = self.mode_places()[index].ok_or(SessionError::NoGesture)?;
        let open = self.open.as_ref().ok_or(SessionError::NotLive)?;
        if !open.edit.is_on(edit::tool(&self.tools, id)?) {
            self.photo_modes.scroll = None;
            let on = Command::Enable {
                tool: id.to_owned(),
                on: true,
            };
            return self.apply_edit(on, at);
        }
        let waiting = match self.photo_modes.scroll.take() {
            Some(waiting)
                if (waiting.index, waiting.place, waiting.size) == (index, place, size) =>
            {
                Waiting {
                    steps: waiting.steps.saturating_add(steps),
                    ..waiting
                }
            }
            Some(_) | None => Waiting {
                index,
                place,
                steps,
                size,
                at,
                command: self.applied,
            },
        };
        match self.scroll_reading(adjust, &waiting) {
            Some(Some(reading)) => self.write_scroll(id, adjust, &waiting, reading),
            Some(None) => Ok(Effect::default()),
            None => {
                self.photo_modes.scroll = Some(waiting);
                Ok(Effect::default())
            }
        }
    }

    /// The waiting scroll applied as its place's reading arrives, after the turn's readings
    /// (decision 139): its values, its history and its frame, as a pick's as its reading
    /// arrives. Dropped where its place has moved since it was sent, as an undo of a crop
    /// moves the pointer's, as its tool is turned off, whether or not its reading has come,
    /// where the reading finds its place off the image, or where the photo can no longer
    /// take a gesture, a refusal naming the scroll's command.
    pub(in crate::session) fn scroll_read(&mut self) -> Vec<Event> {
        // An edit since it was sent, an undo of a crop say, may have moved what is under the
        // pointer, so the scroll is never applied at a place it was not sent for.
        self.drop_moved_scroll();
        let (Some(waiting), Some((id, adjust))) =
            (&self.photo_modes.scroll, self.photo_modes.adjust)
        else {
            return Vec::new();
        };
        let on = (self.open.as_ref()).is_some_and(|open| {
            edit::tool(&self.tools, id).is_ok_and(|tool| open.edit.is_on(tool))
        });
        if !on {
            self.photo_modes.scroll = None;
            return Vec::new();
        }
        let Some(read) = self.scroll_reading(adjust, waiting) else {
            return Vec::new();
        };
        let (Some(waiting), Some(reading)) = (self.photo_modes.scroll.take(), read) else {
            return Vec::new();
        };
        self.guarded(|engine| {
            let started = Instant::now();
            let mut events = Vec::new();
            let written = (engine.gesture_allowed())
                .and_then(|()| engine.write_scroll(id, adjust, &waiting, reading));
            match written {
                Ok(effect) => engine.scroll_written(&effect, started, &mut events),
                Err(error) => events.push(Event::Failed(SessionError::Refused {
                    command: waiting.command,
                    error: Box::new(error),
                })),
            }
            events
        })
    }

    /// The reading at `waiting`'s place where it is current for `adjust`'s readout,
    /// counted in that place's box and at the key the viewport plans it at now: its stats,
    /// `None` where the place misses the image; none while no such reading has arrived.
    fn scroll_reading(&self, adjust: &AdjustDef, waiting: &Waiting) -> Option<Option<PlaceStats>> {
        let pipeline = self.open.as_ref()?.viewport.pipeline.as_ref()?;
        let read = (self.readouts).mode_current(adjust.operation, adjust.reads?, pipeline)?;
        (self.readouts.read_at(waiting.index, waiting.place)).then_some(read.stats[waiting.index])
    }

    /// What the tool writes for `waiting`'s notches at `reading`, from its values now,
    /// applied as a `Step` of source You of a completed `SetControl` for each control
    /// written, its target the photo mode, so a run of scrolls merges into one step;
    /// nothing where it writes nothing, as where no curve fits the bands.
    fn write_scroll(
        &mut self,
        id: &'static str,
        adjust: &'static AdjustDef,
        waiting: &Waiting,
        reading: PlaceStats,
    ) -> Result<Effect, SessionError> {
        let open = self.open.as_ref().ok_or(SessionError::NotLive)?;
        let tool = edit::tool(&self.tools, id)?;
        let stage = self.around(adjust.operation)?.stage;
        let values = open.edit.every(tool, &open.image, &open.base);
        let image = values::for_tool(
            tool,
            &open.edit,
            &self.tools,
            self.operations,
            &open.image,
            &open.base,
        );
        let gesture = OperationGesture::Scroll {
            reading,
            steps: waiting.steps,
            size: waiting.size,
        };
        let writes = tool.gesture(adjust.id, &gesture, stage, &values, &image);
        let commands = set_controls(id, writes.as_ref(), true);
        if commands.is_empty() {
            return Ok(Effect::default());
        }
        let step = Command::Step {
            source: StepSource::You,
            note: None,
            commands,
        };
        self.photo_modes.writing = true;
        self.photo_modes.scrolling = Some(Target::PhotoMode {
            tool: id.to_owned(),
            mode: adjust.id.to_owned(),
        });
        let applied = self.apply_edit(step, waiting.at);
        self.photo_modes.writing = false;
        self.photo_modes.scrolling = None;
        applied
    }

    /// What a waiting scroll's change, `effect`, tells as it is applied outside a batch:
    /// the values, the history, the edit saved and its frame, rendered since `started`.
    fn scroll_written(&mut self, effect: &Effect, started: Instant, events: &mut Vec<Event>) {
        if let Some(open) = &mut self.open {
            events.push(Event::Values(open.values(
                self.operations,
                &self.tools,
                self.applied,
            )));
        }
        events.extend(self.history_event());
        if effect.save && self.needs_save() {
            self.save();
        }
        if effect.render {
            match self.render(started, false, events) {
                Ok(Some(frame)) => events.push(Event::Frame(frame)),
                Ok(None) => {}
                Err(error) => events.push(Event::Failed(error)),
            }
        }
    }
}
