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

use super::*;
use crate::TOOLS;

/// A note of `kind` with the text `text`.
fn note(id: &'static str, kind: NoteKind, text: &str) -> Note {
    Note {
        id,
        kind,
        text: text.to_owned(),
    }
}

/// What `say` writes, as text.
fn said(say: impl FnOnce(&mut dyn Write)) -> String {
    let mut out = Vec::new();
    say(&mut out);
    String::from_utf8(out).unwrap()
}

/// One line a note, naming the photo and the tool, each kind a warning: a correction not
/// applied for lack of the photo's or the install's, and a warning, alike.
#[test]
fn each_note_is_a_warning_line_naming_the_photo_and_its_tool() {
    let notes = [
        (
            "camera_not_found",
            NoteKind::NotApplied,
            "the Lensfun method: lensfun's database has no camera X-T3",
        ),
        (
            "database_unavailable",
            NoteKind::Unavailable,
            "the Lensfun method: lensfun's database is unavailable",
        ),
        (
            "shading_overcorrected",
            NoteKind::Warning,
            "vignetting may be overcorrected",
        ),
    ]
    .map(|(id, kind, text)| ToolNote {
        tool: "lens_correction",
        note: note(id, kind, text),
    });
    let file = Path::new("photos/DSCF0001.RAF");
    assert_eq!(
        said(|out| warn(out, file, &notes)),
        "apertrust-cli: photos/DSCF0001.RAF: warning: lens_correction: the Lensfun method: \
         lensfun's database has no camera X-T3\n\
         apertrust-cli: photos/DSCF0001.RAF: warning: lens_correction: the Lensfun method: \
         lensfun's database is unavailable\n\
         apertrust-cli: photos/DSCF0001.RAF: warning: lens_correction: vignetting may be \
         overcorrected\n"
    );
    assert_eq!(said(|out| warn(out, file, &[])), "");
}

/// A plan's note is named by the built-in tool that owns its instance, lens's by Lens
/// correction, as the session names it; one of an operation no tool owns is left out.
#[test]
fn a_plan_s_note_is_named_by_the_tool_that_owns_its_instance() {
    let found = note("camera_not_found", NoteKind::NotApplied, "no camera X-T3");
    let unowned = note("noted", NoteKind::Warning, "noted");
    let plan = [("lens", 0, &found), ("no_such_operation", 0, &unowned)];
    assert_eq!(
        said(|out| warn_of_plan(out, Path::new("a.RAF"), plan, TOOLS)),
        "apertrust-cli: a.RAF: warning: lens_correction: no camera X-T3\n"
    );
}

/// A note a session reports with every values report is said once, and a new one when it
/// comes.
#[test]
fn a_session_s_note_is_said_once() {
    let tool_note = |id, text: &str| ToolNote {
        tool: "lens_correction",
        note: note(id, NoteKind::NotApplied, text),
    };
    let file = Path::new("a.RAF");
    let mut warned = Warned::default();
    let first = vec![tool_note("camera_not_found", "no camera X-T3")];
    let line = "apertrust-cli: a.RAF: warning: lens_correction: no camera X-T3\n";
    assert_eq!(said(|out| warned.warn(out, file, first.clone())), line);
    assert_eq!(said(|out| warned.warn(out, file, first)), "");
    let other = vec![tool_note("lens_not_found", "no lens 35mm")];
    assert_eq!(
        said(|out| warned.warn(out, file, other)),
        "apertrust-cli: a.RAF: warning: lens_correction: no lens 35mm\n"
    );
}
