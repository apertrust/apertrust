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

//! The Export tool's preview as the mirror keeps it: the floor below which an answer is
//! from an earlier showing, another photo or outdated, and how often what the preview
//! depends on changed while its photo and settings stay.

use apertrust_engine::session::ExportPreview;

use super::{Mirror, Reaction, latest};

impl Mirror {
    /// The Export tool was shown, or the photo changed, and it asked for the preview
    /// numbered `number`: an answer to an earlier command is from an earlier showing.
    pub fn previews_from(&mut self, number: u64) {
        self.export_floor = number;
    }

    /// What makes the Export tool's preview stale while its photo and settings stay: a
    /// change of the photo's history or of its Metadata fields and copy, which file names
    /// take, the photo becoming live, which gives its output size, or the end of an
    /// export, whose files are then there. It only grows.
    pub fn preview_generation(&self) -> u64 {
        self.edit_changes + self.jobs.exports_ended()
    }

    /// The session's preview answering the command numbered `through`: shown where it is
    /// the newest the tool holds, by the rule of the facts kept by their `through`
    /// ([`latest::takes`]), the floor then rising to it.
    pub(super) fn export_preview(
        &mut self,
        through: u64,
        preview: Box<ExportPreview>,
    ) -> Option<Reaction> {
        // A preview cancelled in time sends nothing, but one that had finished sends its
        // answer: only a newer one than this shows.
        latest::takes(Some(self.export_floor), through).then(|| {
            self.export_floor = through;
            Reaction::Preview { through, preview }
        })
    }
}

#[cfg(test)]
mod tests;
