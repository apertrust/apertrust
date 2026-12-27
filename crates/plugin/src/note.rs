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

//! What an operation tells about its render of the photo (decision 171): a correction its
//! parameters ask that it does not apply, and why, or a warning about one it applies.
//! `prepare` returns them with its passes ([`crate::Prepared::notes`]), and its manifest
//! lists every id it can give ([`crate::Manifest::notes`]). A note depends on the
//! parameters and the photo alone and changes no pixel, so a viewport, a tile and an
//! export of one edit give the same notes.

use apertrust_base::wire::Id;
use serde::{Deserialize, Serialize};

/// What an operation tells about its render of the photo, for its tool and every client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    /// Snake_case, one of its manifest's `notes`; its tool's warning of the same id shows it.
    #[serde(deserialize_with = "apertrust_base::wire::id")]
    pub id: Id,
    pub kind: NoteKind,
    /// The operation's own words, in English, for the log, the CLI and MCP.
    pub text: String,
}

/// Whether a [`Note`] says a correction is left out, and for lack of what, or warns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoteKind {
    /// What its parameters ask is not applied, since the photo lacks what it needs.
    NotApplied,
    /// What its parameters ask is not applied, since the install lacks what it needs.
    Unavailable,
    /// Applied as asked, though it may not be what the person wants.
    Warning,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A note reads back as it was written, its id interned.
    #[test]
    fn a_note_round_trips_through_json() {
        let note = Note {
            id: "camera_not_found",
            kind: NoteKind::NotApplied,
            text: "the Lensfun method: lensfun's database has no camera Fujifilm X-T3".to_owned(),
        };
        let json = serde_json::to_string(&note).unwrap();
        assert_eq!(
            json,
            r#"{"id":"camera_not_found","kind":"NotApplied","text":"the Lensfun method: lensfun's database has no camera Fujifilm X-T3"}"#
        );
        assert_eq!(serde_json::from_str::<Note>(&json).unwrap(), note);
    }
}
