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

use crate::mirror::*;
use crate::testing::mirror::{mirror, photo, report};
use crate::testing::paths::rooted;

#[test]
fn an_export_preview_shows_only_if_newer_than_the_dialog_s_and_the_last_shown() {
    let preview = || {
        Box::new(ExportPreview {
            problem: None,
            sequence_added: false,
            not_here: Vec::new(),
            names: Vec::new(),
            size: None,
            folders: Vec::new(),
        })
    };
    let answer = |through| Event::ExportPreview {
        through,
        preview: preview(),
    };
    let shown = |through| {
        vec![Reaction::Preview {
            through,
            preview: preview(),
        }]
    };
    let mut m = mirror();
    // The dialog opened and asked for command 5: an answer to an earlier dialog's
    // command shows nothing.
    m.previews_from(5);
    assert_eq!(m.apply(answer(4)), []);
    assert_eq!(m.apply(answer(5)), shown(5));
    // One that had finished, though a newer was asked for, arrives after it.
    assert_eq!(m.apply(answer(7)), shown(7));
    assert_eq!(m.apply(answer(6)), []);
    assert_eq!(m.apply(answer(8)), shown(8));
    // A new dialog starts over.
    m.previews_from(12);
    assert_eq!(m.apply(answer(9)), []);
}

/// What makes the Export tool's preview stale besides its photo and settings: the photo's
/// history moving, in its steps or where it ends, the photo becoming live, and an export
/// ending, whatever its outcome. A history's first, another's `through` alone, a live
/// photo's later values and jobs that are no exports change nothing.
#[test]
fn the_export_preview_goes_stale_when_the_history_moves_the_photo_goes_live_or_an_export_ends() {
    use crate::testing::history::{history, step};
    use apertrust_engine::jobs::{Queue, State};

    let steps = |ids: &[u64]| {
        ids.iter()
            .map(|id| step(*id, &["exposure"], None))
            .collect()
    };
    let event = |through, ids: &[u64]| Event::History(history(through, steps(ids), None, None));
    let mut m = mirror();
    m.opening(rooted("/photos/a.ARW"), 1, Instant::now());
    m.apply(Event::Opened(photo(1)));
    // Still opening: its values are read-only and its output size not yet known. A
    // preview asked now lacks the size; becoming live asks for another, once.
    let opening = m.preview_generation();
    let not_live = Values {
        live: false,
        ..report(0.0, 1)
    };
    m.apply(Event::Values(not_live.clone()));
    assert_eq!(m.preview_generation(), opening);
    m.apply(Event::Values(report(0.0, 1)));
    assert_eq!(m.preview_generation(), opening + 1);
    // Live already: its later values, as every change reports them, ask for nothing.
    m.apply(Event::Values(report(0.5, 2)));
    assert_eq!(m.preview_generation(), opening + 1);
    let before = m.preview_generation();
    // The photo's first history is no change: its photo is new to the preview already.
    m.apply(event(1, &[1]));
    assert_eq!(m.preview_generation(), before);
    // The same steps again, as a command that changed nothing of them sends.
    m.apply(event(2, &[1]));
    assert_eq!(m.preview_generation(), before);
    // A step more (a Reset, a change), then the end moved back (Undo).
    m.apply(event(3, &[1, 2]));
    assert_eq!(m.preview_generation(), before + 1);
    let mut undone = history(4, steps(&[1, 2]), None, None);
    undone.end = 1;
    m.apply(Event::History(undone));
    assert_eq!(m.preview_generation(), before + 2);
    // Another photo's history starts over, with no change.
    m.opening(rooted("/photos/b.ARW"), 5, Instant::now());
    m.apply(Event::Opened(photo(5)));
    m.apply(Event::Values(report(0.0, 5)));
    let other = m.preview_generation();
    m.apply(event(5, &[1, 2, 3]));
    assert_eq!(m.preview_generation(), other);
    // Its Metadata fields: the first is no change, the same again none, a title one.
    let titled = |through, title: Option<&str>| {
        Event::Metadata(apertrust_engine::session::MetadataState {
            through,
            photo: rooted("/photos/b.ARW"),
            fields: (title.iter())
                .map(|t| {
                    (
                        "dc:title".to_owned(),
                        Some(apertrust_engine::session::FieldValue::Text((*t).to_owned())),
                    )
                })
                .collect(),
            copy: apertrust_engine::session::CopyState::default(),
            preserved_file_name: None,
            darktable: false,
        })
    };
    m.apply(titled(6, None));
    assert_eq!(m.preview_generation(), other);
    m.apply(titled(7, None));
    assert_eq!(m.preview_generation(), other);
    m.apply(titled(8, Some("Market")));
    assert_eq!(m.preview_generation(), other + 1);
    let other = m.preview_generation();

    // An export ending, finished or cancelled, once each.
    let ids = crate::testing::jobs::ids(2);
    m.apply(crate::testing::jobs::added(
        ids[0],
        Queue::UserExport,
        Some(1),
    ));
    assert_eq!(m.preview_generation(), other);
    m.apply(crate::testing::jobs::ended(ids[0], State::Finished, None));
    assert_eq!(m.preview_generation(), other + 1);
    m.apply(crate::testing::jobs::added(
        ids[1],
        Queue::UserExport,
        Some(2),
    ));
    m.apply(crate::testing::jobs::ended(ids[1], State::Cancelled, None));
    assert_eq!(m.preview_generation(), other + 2);
    // An end reported again, or of a job never added, counts nothing.
    m.apply(crate::testing::jobs::ended(ids[1], State::Cancelled, None));
    m.apply(crate::testing::jobs::ended(
        crate::testing::jobs::ids(3)[2],
        State::Finished,
        None,
    ));
    assert_eq!(m.preview_generation(), other + 2);
}
