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

//! What the commands that render say of the operations' notes on a photo's render
//! (decision 171): a warning on stderr, one line a photo and note,
//! `apertrust-cli: FILE: warning: lens_correction: TEXT`, the note named by the tool that
//! owns its instance's parameters and worded in the operation's own text. The photo is
//! rendered and written all the same, and the status stays 0, as darktable-cli renders a
//! photo whose lens lensfun's database lacks uncorrected and says nothing.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use apertrust_engine::session::{ToolNote, tool_notes};
use apertrust_plugin::{Note, NoteKind};
use apertrust_tools::ProcessingTool;

/// Says each of `notes` of the photo `file` on `out`, stderr but in a test, a line each.
pub(crate) fn warn(out: &mut dyn Write, file: &Path, notes: &[ToolNote]) {
    for note in notes {
        // A warning that cannot be written is lost, as eprintln's would be, never the photo.
        let _ = writeln!(out, "{}", line(file, note));
    }
}

/// [`warn`] of a plan's notes (`Plan::notes`, or an export's `Exported::notes`), each with
/// its operation and its instance's number, named by the tool among `tools` that owns that
/// instance, as the session names them.
pub(crate) fn warn_of_plan<'n>(
    out: &mut dyn Write,
    file: &Path,
    notes: impl IntoIterator<Item = (&'n str, u32, &'n Note)>,
    tools: &[&dyn ProcessingTool],
) {
    warn(out, file, &tool_notes(tools, notes));
}

/// The notes a session's run has said, so one said with every values report is said once.
#[derive(Default)]
pub(crate) struct Warned(BTreeSet<(&'static str, &'static str, String)>);

impl Warned {
    /// [`warn`] of those of `notes` not said before.
    pub(crate) fn warn(&mut self, out: &mut dyn Write, file: &Path, notes: Vec<ToolNote>) {
        let new: Vec<ToolNote> = (notes.into_iter())
            .filter(|ToolNote { tool, note }| self.0.insert((*tool, note.id, note.text.clone())))
            .collect();
        warn(out, file, &new);
    }
}

/// `apertrust-cli: FILE: warning: TOOL: TEXT`.
fn line(file: &Path, ToolNote { tool, note }: &ToolNote) -> String {
    let file = file.display();
    let kind = kind(note.kind);
    format!("apertrust-cli: {file}: {kind}: {tool}: {}", note.text)
}

/// The word for a note of `kind`. Every kind reads as a warning: darktable-cli renders the
/// photo uncorrected both where the lens is missing from lensfun's database and where the
/// database itself is, so a correction not applied for lack of either is no failure.
fn kind(kind: NoteKind) -> &'static str {
    match kind {
        NoteKind::NotApplied | NoteKind::Unavailable | NoteKind::Warning => "warning",
    }
}

#[cfg(test)]
mod tests;
