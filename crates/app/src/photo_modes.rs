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

//! The photo mode on in the app (decision 124; `docs/cursors.md`, Photo modes): what the
//! mirror keeps of `Event::PhotoMode`, the session's fact of the one on, whatever its kind,
//! with its marks, and what the app asked since that no fact shows yet, so a press shows at
//! once. The well and the photo modes' buttons follow it; a picker's readings, its area
//! among them, are [`crate::pickers`]'s, an Adjust photo mode's presses and marks on the
//! photo [`mod@adjust`]'s.

use apertrust_engine::session::photo_modes::Mark;
use apertrust_engine::session::{
    ModeReading, PhotoModeCommand, PhotoModeKind, PhotoModeOn, PhotoModeRef, ReadoutState,
};
use apertrust_engine::view::Moved;
use apertrust_tools::{AdjustDef, PhotoModeDef, ProcessingTool};

/// A photo mode on as the app shows it: which, and of what kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct On {
    pub mode: PhotoModeRef,
    pub kind: PhotoModeKind,
}

/// What the app knows of the photo mode on: the session's latest fact, and what the app
/// asked since that no fact shows yet.
#[derive(Debug, Default)]
pub struct Mirror {
    /// The session's latest fact; `None` while no photo mode is on.
    told: Option<On>,
    /// Its marks, an Adjust photo mode's controls on the photo.
    marks: Vec<Mark>,
    /// A reading Adjust photo mode's readouts of its reading, its tool's line's Zone and
    /// Change (decision 139).
    readouts: Vec<ReadoutState>,
    /// A reading Adjust photo mode's readings at its places, which its graph and its pointer
    /// read (decision 139).
    reading: Option<ModeReading>,
    /// The commands the latest fact is through.
    through: Option<u64>,
    /// The photo mode the app turned on, or off (`None`), by its command's number, until a
    /// fact through it says so or it is refused.
    asked: Option<(u64, Option<On>)>,
}

impl Mirror {
    /// The photo mode on, as the app shows it: the one it asked for, until the session
    /// answers, else the session's.
    pub fn on(&self) -> Option<On> {
        match self.asked {
            Some((_, asked)) => asked,
            None => self.told,
        }
    }

    /// The marks of the photo mode on, as the session's latest fact gives them: none while
    /// the app asked for another one, or none, that no fact shows yet.
    pub fn marks(&self) -> &[Mark] {
        match self.asked {
            Some((_, asked)) if asked != self.told => &[],
            _ => &self.marks,
        }
    }

    /// [`Mirror::marks`] over the frame shown, which `moved` places where a geometry drag's
    /// step moves it (decision 181): an Adjust photo mode's as the placement gives them,
    /// where its step is newer than the latest fact, whose marks are of an older step. So
    /// they move with the photo until the fact of the step comes.
    pub fn marks_placed<'m>(&'m self, moved: Option<&'m Moved>) -> &'m [Mark] {
        let adjusts = self.told.is_some_and(|on| on.kind == PhotoModeKind::Adjust);
        let newer = |moved: &&Moved| self.through.is_none_or(|through| moved.through > through);
        let asked_other = self.asked.is_some_and(|(_, asked)| asked != self.told);
        match moved.filter(newer) {
            Some(moved) if adjusts && !asked_other => &moved.marks,
            Some(_) | None => self.marks(),
        }
    }

    /// The readouts of the reading of the photo mode on (decision 139), as the session's
    /// latest fact gives them: none while the app asked for another one, or none, that no
    /// fact shows yet, so its tool's line shows its dash.
    pub fn readouts(&self) -> &[ReadoutState] {
        match self.asked {
            Some((_, asked)) if asked != self.told => &[],
            _ => &self.readouts,
        }
    }

    /// The zone a reading Adjust photo mode reads at the place shown, which the Tone
    /// equalizer's graph marks (decision 139): none where nothing is read there.
    pub fn zone(&self) -> Option<apertrust_ui::components::EqualizerReading> {
        let stats = self.reading()?.shown()?.stats?;
        Some(apertrust_ui::components::EqualizerReading { zone: stats.mean })
    }

    /// A reading Adjust photo mode's readings at its places (decision 139), as the session's
    /// latest fact gives them: none while the app asked for another photo mode, or none,
    /// that no fact shows yet.
    pub fn reading(&self) -> Option<&ModeReading> {
        match self.asked {
            Some((_, asked)) if asked != self.told => None,
            _ => self.reading.as_ref(),
        }
    }

    /// [`Mirror::on`]'s photo mode.
    pub fn active(&self) -> Option<PhotoModeRef> {
        self.on().map(|on| on.mode)
    }

    /// The command whose answer the photo mode on shows: the one the app asked by, until
    /// the session answers, else the one the session's last fact is through.
    pub fn through(&self) -> Option<u64> {
        self.asked.map(|(number, _)| number).or(self.through)
    }

    /// The command numbered `number` turned `on` on, or the photo mode on off (`None`).
    pub fn asked(&mut self, number: u64, on: Option<On>) {
        self.asked = Some((number, on));
    }

    /// The command numbered `number`, `command`, sent: an `On` shows its photo mode on, of
    /// its kind among `tools`, and `Off` none, until the session answers.
    pub fn sent(&mut self, number: u64, command: &PhotoModeCommand, tools: &[&dyn ProcessingTool]) {
        match *command {
            PhotoModeCommand::On { mode, .. } => {
                let kind = kind(tools, mode);
                self.asked(number, Some(On { mode, kind }));
            }
            PhotoModeCommand::Off => self.asked(number, None),
            PhotoModeCommand::Once { .. }
            | PhotoModeCommand::Point { .. }
            | PhotoModeCommand::Area { .. }
            | PhotoModeCommand::Switch
            | PhotoModeCommand::Reset
            | PhotoModeCommand::Settings { .. }
            | PhotoModeCommand::Channel { .. }
            | PhotoModeCommand::Pointer { .. }
            | PhotoModeCommand::Gesture { .. } => {}
        }
    }

    /// The session's `Event::PhotoMode`, through the first `through` commands: what the app
    /// asked by one of them is answered. A fact through fewer commands than the last is
    /// older, and dropped.
    pub fn apply(&mut self, through: u64, on: Option<PhotoModeOn>) {
        if self.through.is_some_and(|last| through < last) {
            return;
        }
        if self.asked.is_some_and(|(number, _)| number <= through) {
            self.asked = None;
        }
        self.told = on.as_ref().map(|on| On {
            mode: on.mode,
            kind: on.kind,
        });
        (self.marks, self.readouts, self.reading) = on.map_or_else(Default::default, |on| {
            let readouts = (on.reading.as_ref()).map(|reading| reading.readouts.clone());
            (on.marks, readouts.unwrap_or_default(), on.reading)
        });
        self.through = Some(through);
    }

    /// The command numbered `number` was refused: what it asked stops showing.
    pub fn refused(&mut self, number: u64) {
        if self.asked.is_some_and(|(n, _)| n == number) {
            self.asked = None;
        }
    }

    /// The photo is left: a picker on goes with it, as the session turns it off, while an
    /// Adjust photo mode stays on across photos.
    pub fn left_photo(&mut self) {
        let picks = |on: Option<On>| on.is_some_and(|on| on.kind == PhotoModeKind::Pick);
        if self.asked.is_some_and(|(_, asked)| picks(asked)) {
            self.asked = None;
        }
        if picks(self.told) {
            self.told = None;
            self.marks.clear();
            self.readouts.clear();
            self.reading = None;
        }
    }
}

/// The kind of `mode`: an Adjust photo mode where its tool among `tools` declares one so
/// called, else a picker.
pub fn kind(tools: &[&dyn ProcessingTool], mode: PhotoModeRef) -> PhotoModeKind {
    match declared(tools, mode) {
        Some(PhotoModeDef::Adjust(_)) => PhotoModeKind::Adjust,
        Some(PhotoModeDef::Pick(_)) | None => PhotoModeKind::Pick,
    }
}

/// Whether `mode` is an Adjust photo mode of its tool among `tools`.
pub fn adjusts(tools: &[&dyn ProcessingTool], mode: PhotoModeRef) -> bool {
    kind(tools, mode) == PhotoModeKind::Adjust
}

/// `mode`'s declaration, where it is an Adjust photo mode of its tool among `tools`.
pub fn adjust(tools: &[&dyn ProcessingTool], mode: PhotoModeRef) -> Option<&'static AdjustDef> {
    match declared(tools, mode)? {
        PhotoModeDef::Adjust(adjust) => Some(adjust),
        PhotoModeDef::Pick(_) => None,
    }
}

/// `mode`'s declaration, a tool's photo mode among `tools`.
fn declared(tools: &[&dyn ProcessingTool], mode: PhotoModeRef) -> Option<PhotoModeDef> {
    let PhotoModeRef::Tool { tool, mode } = mode else {
        return None;
    };
    let found = tools.iter().find(|t| t.definition().tool.id == tool)?;
    found.definition().photo_mode(mode)
}

pub mod adjust;
pub mod reading;

#[cfg(test)]
mod tests;
