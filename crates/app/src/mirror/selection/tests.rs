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
use apertrust_engine::session::SelectionCommand;

/// The mirror keeps the session's latest selection by its `through`, one arriving late
/// dropped, whatever photo is opening or closed, and tells which photos it holds
/// (decision 37).
#[test]
fn an_earlier_open_failing_late_stops_showing_its_photo_selected() {
    let a = PathBuf::from("/photos/a.ARW");
    let b = PathBuf::from("/photos/b.ARW");
    let mut m = mirror();
    // A asked for, then B before A's failure: A's failure comes once B is opening.
    m.opening(a.clone(), 1, Instant::now());
    m.opening(b.clone(), 2, Instant::now());
    assert!(m.is_selected(&b));
    m.apply(Event::Failed(SessionError::Open {
        open: 1,
        error: Box::new(SessionError::NotAMosaic),
    }));
    // Stale for the photo, B still opening, but A's open selected nothing.
    assert!(matches!(m.photo, PhotoState::Opening { open: 2, .. }));
    assert!(!m.is_selected(&a));
    assert!(m.is_selected(&b));
}

#[test]
fn a_range_sent_after_an_open_that_fails_runs_from_no_photo() {
    let at = |name: &str| PathBuf::from("/photos").join(name);
    let order: Vec<PathBuf> = ["a.ARW", "b.ARW", "c.ARW"].map(at).to_vec();
    let mut m = mirror();
    m.opening(at("a.ARW"), 1, Instant::now());
    let range = SelectionCommand::Range {
        to: at("c.ARW"),
        order,
    };
    m.selecting(&range, 2);
    assert!(m.is_selected(&at("b.ARW")));
    // A's open fails before the session applies the range: none active, C alone.
    m.apply(Event::Failed(SessionError::Open {
        open: 1,
        error: Box::new(SessionError::NotAMosaic),
    }));
    assert!(!m.is_selected(&at("a.ARW")));
    assert!(!m.is_selected(&at("b.ARW")));
    assert!(m.is_selected(&at("c.ARW")));
}

#[test]
fn a_range_keeps_its_anchor_when_an_earlier_open_of_the_same_photo_fails() {
    let at = |name: &str| PathBuf::from("/photos").join(name);
    let order: Vec<PathBuf> = ["a.ARW", "b.ARW", "c.ARW"].map(at).to_vec();
    let mut m = mirror();
    // A opened, A opened again, then a range from A: the first open's failure is not
    // the second's.
    m.opening(at("a.ARW"), 1, Instant::now());
    m.opening(at("a.ARW"), 2, Instant::now());
    let range = SelectionCommand::Range {
        to: at("c.ARW"),
        order,
    };
    m.selecting(&range, 3);
    m.apply(Event::Failed(SessionError::Open {
        open: 1,
        error: Box::new(SessionError::NotAMosaic),
    }));
    assert!(m.is_selected(&at("b.ARW")));
}

#[test]
fn a_range_drops_its_anchor_when_its_open_fails_after_a_fact_told_the_open() {
    use apertrust_engine::session::Selection;

    let at = |name: &str| PathBuf::from("/photos").join(name);
    let order: Vec<PathBuf> = ["a.ARW", "b.ARW", "c.ARW"].map(at).to_vec();
    let mut m = mirror();
    m.opening(at("a.ARW"), 1, Instant::now());
    let range = SelectionCommand::Range {
        to: at("c.ARW"),
        order,
    };
    m.selecting(&range, 2);
    // The session tells the open, A active, before the range and before A fails.
    m.apply(Event::Selection(Selection {
        photos: vec![at("a.ARW")],
        active: Some(at("a.ARW")),
        previous: false,
        through: 1,
    }));
    m.apply(Event::Failed(SessionError::Open {
        open: 1,
        error: Box::new(SessionError::NotAMosaic),
    }));
    assert!(!m.is_selected(&at("b.ARW")));
    assert!(m.is_selected(&at("c.ARW")));
}

/// The session's selection telling `photos` selected, `active` active and an earlier
/// selection kept, through `through`, the photos in `/photos`.
fn told_selection(photos: &[&str], active: Option<&str>, through: u64) -> Event {
    let at = |photo: &str| PathBuf::from("/photos").join(photo);
    Event::Selection(apertrust_engine::session::Selection {
        photos: photos.iter().map(|photo| at(photo)).collect(),
        active: active.map(at),
        previous: true,
        through,
    })
}

/// A Previous Selection sent: no edit is sent until the session tells it, since it may
/// make another photo active; then the photo it made active shows, opening under the
/// command's number, at the first fact to include it, though a later command sent with
/// it, a Select All that changes nothing and so tells nothing, is not yet included.
#[test]
fn previous_selection_shows_the_session_s_photo_at_the_first_fact_to_include_it() {
    let mut m = mirror();
    m.opening(PathBuf::from("/photos/a.ARW"), 1, Instant::now());
    m.apply(Event::Opened(photo(1)));
    m.apply(Event::Values(report(0.0, 1)));
    assert!(m.takes_edits());
    m.selecting(&SelectionCommand::Previous, 2);
    assert!(!m.takes_edits(), "another photo may be active");
    m.selecting(&SelectionCommand::All, 3);
    m.apply(told_selection(&["b.ARW", "c.ARW"], Some("c.ARW"), 2));
    assert!(matches!(&m.photo,
        PhotoState::Opening { path, open: 2 } if *path == Path::new("/photos/c.ARW")));
    // Its own events then come, not dropped.
    let opened = Photo {
        path: PathBuf::from("/photos/c.ARW"),
        ..photo(2)
    };
    m.apply(Event::Opened(opened));
    assert!(matches!(&m.photo, PhotoState::Open(photo) if photo.open == 2));
    // A photo asked for after it wins; a refused one shows nothing.
    m.selecting(&SelectionCommand::Previous, 4);
    m.opening(PathBuf::from("/photos/d.ARW"), 5, Instant::now());
    m.apply(told_selection(&["a.ARW"], Some("a.ARW"), 4));
    assert!(matches!(&m.photo, PhotoState::Opening { open: 5, .. }));
    m.selecting(&SelectionCommand::Previous, 6);
    let error = Box::new(SessionError::NoPreviousSelection);
    m.apply(Event::Failed(SessionError::Refused { command: 6, error }));
    m.apply(told_selection(&["e.ARW"], Some("e.ARW"), 7));
    assert!(matches!(&m.photo, PhotoState::Opening { open: 5, .. }));
}

/// A failed write of the open photo reported before the fact that tells Previous
/// Selection's other photo is kept apart as the photo left's, its edit not on disk.
#[test]
fn a_failed_write_reported_before_previous_selection_s_photo_is_kept() {
    let mut m = mirror();
    let a = PathBuf::from("/photos/a.ARW");
    m.opening(a.clone(), 1, Instant::now());
    m.apply(Event::Opened(photo(1)));
    m.selecting(&SelectionCommand::Previous, 2);
    m.apply(Event::Failed(SessionError::Save {
        path: sidecar::path_for(&a),
        through: 2,
        source: std::io::Error::other("disk full"),
    }));
    m.apply(told_selection(&["b.ARW"], Some("b.ARW"), 2));
    assert!(matches!(m.photo, PhotoState::Opening { open: 2, .. }));
    assert_eq!(m.saving.failed(), Some("disk full"));
    let (left, _) = m.saving.left.as_ref().expect("kept apart");
    assert_eq!(*left, sidecar::path_for(&a));
    // Closed by it too.
    m.apply(Event::Opened(Photo {
        path: PathBuf::from("/photos/b.ARW"),
        ..photo(2)
    }));
    m.selecting(&SelectionCommand::Previous, 3);
    let b = sidecar::path_for(Path::new("/photos/b.ARW"));
    m.apply(Event::Failed(SessionError::Save {
        path: b.clone(),
        through: 3,
        source: std::io::Error::other("read-only"),
    }));
    m.apply(told_selection(&[], None, 3));
    assert!(matches!(m.photo, PhotoState::None));
    assert_eq!(m.saving.left, Some((b, "read-only".to_owned())));
}

#[test]
fn the_mirror_keeps_the_session_s_latest_selection() {
    use apertrust_engine::session::Selection;

    let told = |photos: &[&str], active: Option<&str>, through| {
        let at = |photo: &&str| PathBuf::from("/photos").join(photo);
        Event::Selection(Selection {
            photos: photos.iter().map(at).collect(),
            active: active.as_ref().map(at),
            previous: false,
            through,
        })
    };
    let mut m = mirror();
    assert_eq!(m.selection, Selection::default());
    m.opening(PathBuf::from("/photos/a.ARW"), 1, Instant::now());
    m.apply(told(&["a.ARW"], Some("a.ARW"), 1));
    assert_eq!(m.selection.photos, [PathBuf::from("/photos/a.ARW")]);
    m.apply(told(&["a.ARW", "b.ARW"], Some("a.ARW"), 3));
    // An earlier one, late.
    m.apply(told(&["a.ARW"], Some("a.ARW"), 2));
    assert_eq!(m.selection.photos.len(), 2);
    assert_eq!(m.selection.through, 3);
    // As the Browser's cells mark them.
    assert!(m.is_selected(Path::new("/photos/b.ARW")));
    assert!(!m.is_selected(Path::new("/photos/c.ARW")));
    // The photo closed: the selection the session tells with no active photo.
    m.closing();
    m.apply(told(&["b.ARW"], None, 4));
    assert_eq!(m.selection.photos, [PathBuf::from("/photos/b.ARW")]);
    assert_eq!(m.selection.active, None);
    assert!(!m.is_selected(Path::new("/photos/a.ARW")));
}
