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

//! The Lensfun method's notes (decision 171; `docs/ports/lens-lensfun.md`, Tool binding
//! notes): why its render is darktable's bypass, where lensfun's database is unavailable
//! or the camera or the lens is not detected or not found, and the shading warning.
//! `prepare` gives at most one of the first, the first that holds, then the warning. Each
//! depends on the parameters and the photo alone, so a viewport, a tile and an export give
//! the same.

use apertrust_lensfun::Database;
use apertrust_plugin::{ImageContext, Note, NoteKind, ParamValues};

use super::Unavailable;
use super::setup::{Committed, shading_overcorrected_with};

/// Every id the method's `prepare` can give, for the manifest.
pub const NOTES: [&str; 6] = [
    "database_unavailable",
    "camera_not_detected",
    "camera_not_found",
    "lens_not_detected",
    "lens_not_found",
    "shading_overcorrected",
];

/// The notes of the render of `params` on `image` that `committed` gives, searching
/// `database`: why it corrects nothing, if it does not, then the shading warning where
/// [`shading_overcorrected_with`] holds. Where the database is unavailable, that alone,
/// `database_unavailable` with its reason, which names the file: the render copies, and
/// warns of nothing.
pub fn notes(
    database: Result<&'static Database, &Unavailable>,
    params: &ParamValues,
    image: &ImageContext,
    committed: &Committed,
) -> Vec<Note> {
    let database = match database {
        Ok(database) => database,
        Err(unavailable) => {
            let why = unavailable.to_string();
            return vec![note("database_unavailable", NoteKind::Unavailable, &why)];
        }
    };
    let mut notes: Vec<Note> = not_applied(params, committed).into_iter().collect();
    if shading_overcorrected_with(|| Ok(database), params, image) {
        notes.push(note(
            "shading_overcorrected",
            NoteKind::Warning,
            "vignetting may be overcorrected: the camera's shading compensation already \
             corrected it in the raw data",
        ));
    }
    notes
}

/// Why `committed`, the commit of `params`, copies its input ([`Committed::copies`]): the
/// first of no camera named, none found, no lens named and none found or one with no
/// maker. Every camera of the database has a crop factor above 0 (`lfCamera::Check`), so
/// a crop factor of 0 is no camera found. `None` where it does not copy.
pub fn not_applied(params: &ParamValues, committed: &Committed) -> Option<Note> {
    let camera = params.text("camera");
    let lens = params.text("lens");
    let (id, why) = if camera.is_empty() {
        (
            "camera_not_detected",
            "the photo's metadata names no camera".to_owned(),
        )
    } else if committed.crop <= 0.0 {
        (
            "camera_not_found",
            format!("lensfun's database has no camera {camera}"),
        )
    } else if lens.is_empty() {
        (
            "lens_not_detected",
            "the photo's metadata names no lens".to_owned(),
        )
    } else {
        match &committed.lens {
            None => (
                "lens_not_found",
                format!("lensfun's database has no lens {lens} for the camera {camera}"),
            ),
            Some(found) if found.maker.is_none() => (
                "lens_not_found",
                format!("lensfun's database names no maker for the lens {lens}"),
            ),
            Some(_) => return None,
        }
    };
    Some(note(id, NoteKind::NotApplied, &why))
}

/// The method's note `id` of `kind`, its text `why` after the method's name.
fn note(id: &'static str, kind: NoteKind, why: &str) -> Note {
    Note {
        id,
        kind,
        text: format!("the Lensfun method: {why}"),
    }
}
