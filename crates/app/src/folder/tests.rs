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
use apertrust_engine::jobs::{Message, Progress, Queue};
use apertrust_engine::session::library::EditState;

fn photo(name: &str, edit: EditState) -> Photo {
    Photo {
        name: name.to_owned(),
        size: 1,
        modified: None,
        edit,
        rating: Default::default(),
        fields: Default::default(),
    }
}

fn opened(open: u64, folder: &str) -> Event {
    Event::Library(LibraryEvent::Opened {
        open,
        name: folder.rsplit('/').next().unwrap_or(folder).to_owned(),
        folder: PathBuf::from(folder),
        card: None,
    })
}

fn listed(open: u64, names: &[&str], done: bool) -> Event {
    let photos = names
        .iter()
        .map(|name| photo(name, EditState::None))
        .collect();
    Event::Library(LibraryEvent::Listed { open, photos, done })
}

fn listing(state: &FolderState) -> &Listing {
    match &state.folder {
        Folder::Open(listing) => listing,
        other => panic!("not open: {other:?}"),
    }
}

#[test]
fn an_open_runs_to_done_collecting_the_photos_in_order() {
    let mut state = FolderState::default();
    state.opening(PathBuf::from("/photos/Wedding"), 4);
    assert_eq!(
        state.folder,
        Folder::Opening {
            path: PathBuf::from("/photos/Wedding")
        }
    );
    // The folder is reported once, for the recent folders.
    assert_eq!(
        state.apply(&opened(4, "/photos/Wedding")),
        Some(Outcome::Opened(PathBuf::from("/photos/Wedding")))
    );
    state.apply(&Event::Library(LibraryEvent::Subfolders {
        open: 4,
        names: vec!["Edits".to_owned(), "Selects".to_owned()],
    }));
    state.apply(&listed(4, &["a.ARW", "b.ARW"], false));
    let so_far = listing(&state);
    assert_eq!(so_far.name, "Wedding");
    assert_eq!(so_far.subfolders, ["Edits", "Selects"]);
    assert_eq!(so_far.photos.len(), 2);
    assert!(!so_far.done);
    state.apply(&listed(4, &["c.ARW"], true));
    let all = listing(&state);
    let names: Vec<&str> = all.photos.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["a.ARW", "b.ARW", "c.ARW"]);
    assert!(all.done);
}

fn subfolders_of(open: u64, folder: &Path, names: &[&str], unreadable: Option<&str>) -> Event {
    Event::Library(LibraryEvent::SubfoldersOf {
        open,
        folder: folder.to_owned(),
        names: names.iter().map(|name| (*name).to_owned()).collect(),
        unreadable: unreadable.map(str::to_owned),
    })
}

#[test]
fn fresh_subfolder_names_do_not_hide_the_walked_photo_count() {
    let mut state = FolderState::default();
    state.opening(PathBuf::from("/photos"), 1);
    state.apply(&opened(1, "/photos"));
    let folder = PathBuf::from("/photos/Trip");
    state.apply(&subfolders_of(1, &folder, &["New"], None));
    state.apply(&walked(1, &[("/photos/Trip", Some(3), &["Old"])]));
    assert_eq!(state.counts().get(&folder), Some(&3));
    assert_eq!(
        state.inside().get(&folder),
        Some(&Ok(vec!["New".to_owned()]))
    );
}

/// A subfolder's subfolders are asked for once an open and kept by its path; the root
/// opened again keeps them, its walk to come in their place, but drops what comes late
/// for the open before it; Try Again forgets what came.
#[test]
fn a_subfolder_s_subfolders_are_asked_once_an_open() {
    let mut state = FolderState::default();
    state.opening(PathBuf::from("/photos/Wedding"), 4);
    state.apply(&opened(4, "/photos/Wedding"));
    let edits = PathBuf::from("/photos/Wedding/Edits");
    assert!(state.ask_inside(&edits));
    assert!(!state.ask_inside(&edits), "asked once");
    assert!(
        !state.ask_inside(Path::new("/photos/Wedding")),
        "the open folder is listed"
    );
    state.apply(&subfolders_of(4, &edits, &["Picks"], None));
    assert_eq!(
        state.inside().get(&edits),
        Some(&Ok(vec!["Picks".to_owned()]))
    );
    // Opened again: kept, and the late answer of the open before is dropped.
    state.opening(PathBuf::from("/photos/Wedding"), 5);
    state.apply(&opened(5, "/photos/Wedding"));
    state.apply(&subfolders_of(4, &edits, &["Late"], None));
    assert_eq!(
        state.inside().get(&edits),
        Some(&Ok(vec!["Picks".to_owned()]))
    );
    assert!(!state.ask_inside(&edits));
    // A folder that could not be listed says why, and Try Again asks again.
    state.apply(&subfolders_of(5, &edits, &[], Some("the share is down")));
    assert_eq!(
        state.inside().get(&edits),
        Some(&Err("the share is down".to_owned()))
    );
    assert!(!state.ask_inside(&edits));
    state.forget_inside(&edits);
    assert!(state.ask_inside(&edits));
}

/// A batch of the tree's walk in the open numbered `open`: each folder with its raws and
/// subfolders, or unreadable where its raws are `None`.
fn walked(open: u64, folders: &[(&str, Option<usize>, &[&str])]) -> Event {
    let folders = folders
        .iter()
        .map(|(folder, raws, subfolders)| library::WalkedFolder {
            folder: PathBuf::from(folder),
            raws: raws.unwrap_or(0),
            subfolders: subfolders.iter().map(|name| (*name).to_owned()).collect(),
            unreadable: raws.is_none().then(|| "cannot be read".to_owned()),
        })
        .collect();
    Event::Library(LibraryEvent::Walked {
        open,
        folders,
        done: false,
    })
}

/// The tree's walk fills each folder's count and its subfolders, which the tree then
/// asks for no more, but leaves the root's count its listing gave; it goes on while a
/// folder chosen in the tree is shown. A folder not walked yet is asked for as before; a
/// walk of an earlier tree, or after a close, is dropped.
#[test]
fn the_tree_s_walk_fills_the_counts_and_an_earlier_tree_s_is_dropped() {
    let mut state = FolderState::default();
    let wedding = PathBuf::from("/photos/Wedding");
    let edits = wedding.join("Edits");
    state.opening(wedding.clone(), 4);
    state.apply(&opened(4, "/photos/Wedding"));
    state.apply(&listed(4, &["a.ARW", "b.ARW", "c.ARW"], true));
    assert_eq!(state.counts().get(&edits), None, "not reached yet");
    state.apply(&walked(
        4,
        &[
            ("/photos/Wedding", Some(99), &["Edits", "Locked"]),
            ("/photos/Wedding/Edits", Some(2), &["Picks"]),
            ("/photos/Wedding/Locked", None, &[]),
        ],
    ));
    assert_eq!(state.root_count(), Some(3), "the listing's");
    assert_eq!(state.counts().get(&edits), Some(&2));
    let locked = wedding.join("Locked");
    assert_eq!(state.counts().get(&locked), None);
    assert_eq!(
        state.inside().get(&locked),
        Some(&Err("cannot be read".to_owned()))
    );
    assert!(!state.ask_inside(&edits), "known from the walk");
    // The fallback: a folder the walk has not reached is asked for.
    let picks = edits.join("Picks");
    assert!(state.ask_inside(&picks));

    // A folder chosen in the tree: the walk goes on in the root's number, and the
    // folder's own listing, fresher, keeps its count.
    state.choosing(edits.clone(), 5);
    state.apply(&opened(5, "/photos/Wedding/Edits"));
    state.apply(&listed(5, &["x.ARW", "y.ARW", "z.ARW", "w.ARW"], true));
    assert_eq!(state.counts().get(&edits), Some(&4));
    state.apply(&walked(
        4,
        &[
            ("/photos/Wedding/Edits", Some(2), &["Picks"]),
            ("/photos/Wedding/Edits/Picks", Some(1), &[]),
        ],
    ));
    assert_eq!(state.counts().get(&picks), Some(&1));
    assert_eq!(state.counts().get(&edits), Some(&4), "its listing's");

    // The root opened again, as a recent opens it: walked again, its counts replacing
    // the old walk's, which is dropped; what is known stays meanwhile.
    state.opening(wedding.clone(), 8);
    assert_eq!(state.counts().get(&picks), Some(&1));
    assert!(
        !state.ask_inside(&edits),
        "kept for a way in inside the tree"
    );
    state.apply(&walked(4, &[("/photos/Wedding/Edits/Picks", Some(9), &[])]));
    assert_eq!(state.counts().get(&picks), Some(&1));
    state.apply(&walked(8, &[("/photos/Wedding/Edits/Picks", Some(2), &[])]));
    assert_eq!(state.counts().get(&picks), Some(&2));

    // A new root: the earlier walk is dropped, its own taken in.
    state.opening(PathBuf::from("/photos/Other"), 6);
    assert!(state.counts().is_empty());
    state.apply(&walked(4, &[("/photos/Wedding/Selects", Some(5), &[])]));
    assert!(state.counts().is_empty());
    state.apply(&walked(6, &[("/photos/Other/Day 1", Some(4), &[])]));
    assert_eq!(state.counts().len(), 1);
    // Closed: nothing more.
    state.closing(7);
    state.apply(&walked(6, &[("/photos/Other/Day 2", Some(4), &[])]));
    assert!(state.counts().is_empty());
}

fn failed(open: u64) -> Event {
    Event::Library(LibraryEvent::Failed {
        open,
        reason: "gone".to_owned(),
    })
}

/// A folder chosen in the tree is opened, and the Browser shows it, but the root,
/// its count, the subfolders listed and the recents stay; what was asked is asked again,
/// since the open cancels its listing. A way in makes a new root, enters the recents and
/// drops what was listed of the tree before.
#[test]
fn a_folder_chosen_in_the_tree_keeps_the_root_and_a_way_in_moves_it() {
    let mut state = FolderState::default();
    let wedding = PathBuf::from("/photos/Wedding");
    let (edits, selects) = (wedding.join("Edits"), wedding.join("Selects"));
    state.opening(wedding.clone(), 1);
    assert_eq!(state.root(), Some(wedding.as_path()));
    let way_in = state.apply(&opened(1, "/photos/Wedding"));
    assert_eq!(way_in, Some(Outcome::Opened(wedding.clone())));
    let names = vec!["Edits".to_owned(), "Selects".to_owned()];
    let subfolders = LibraryEvent::Subfolders {
        open: 1,
        names: names.clone(),
    };
    state.apply(&Event::Library(subfolders));
    state.apply(&listed(1, &["a.ARW", "b.ARW"], true));
    assert_eq!(state.root_count(), Some(2));
    assert!(state.ask_inside(&selects));

    state.choosing(edits.clone(), 2);
    assert_eq!(state.shown(), Some(edits.as_path()));
    assert_eq!(state.apply(&opened(2, "/photos/Wedding/Edits")), None);
    state.apply(&listed(2, &["c.ARW"], true));
    assert_eq!(listing(&state).path, edits);
    assert_eq!(state.root(), Some(wedding.as_path()));
    assert_eq!(state.root_count(), Some(2));
    assert_eq!(state.inside().get(&wedding), Some(&Ok(names)));
    assert!(state.ask_inside(&selects), "asked again");
    // Back to the root, chosen: still not a way in.
    state.choosing(wedding.clone(), 3);
    assert_eq!(state.apply(&opened(3, "/photos/Wedding")), None);
    // A choice that fails leaves the tree as it was, still listed as it opens, and
    // marks no recent missing.
    state.choosing(selects.clone(), 4);
    assert_eq!(state.apply(&failed(4)), None);
    assert_eq!(state.root(), Some(wedding.as_path()));
    assert!(state.ask_inside(&edits), "the tree is still listed");
    assert!(!state.ask_inside(&wedding), "the root was listed");

    let portraits = PathBuf::from("/photos/Portraits");
    state.opening(portraits.clone(), 5);
    assert_eq!(state.root(), Some(portraits.as_path()));
    assert_eq!(state.root_count(), None);
    assert!(state.inside().is_empty());
    let way_in = state.apply(&opened(5, "/photos/Portraits"));
    assert_eq!(way_in, Some(Outcome::Opened(portraits)));
    // A way in that fails says so, and leaves no root and nothing to ask.
    state.opening(PathBuf::from("/photos/Gone"), 6);
    let gone = Some(Outcome::Failed {
        path: PathBuf::from("/photos/Gone"),
        reason: "gone".to_owned(),
    });
    assert_eq!(state.apply(&failed(6)), gone);
    assert_eq!(state.root(), None);
    assert!(!state.ask_inside(Path::new("/photos/Gone/Edits")));
}

#[test]
fn a_second_open_drops_the_first_one_s_late_events() {
    let mut state = FolderState::default();
    state.opening(PathBuf::from("/photos/one"), 2);
    state.apply(&opened(2, "/photos/one"));
    state.opening(PathBuf::from("/photos/two"), 3);
    // What the first reading had on its way.
    assert_eq!(state.apply(&listed(2, &["late.ARW"], true)), None);
    assert_eq!(state.apply(&opened(2, "/photos/one")), None);
    assert!(matches!(state.folder, Folder::Opening { .. }));
    // The second's own come in.
    state.apply(&opened(3, "/photos/two"));
    state.apply(&listed(3, &["x.ARW"], true));
    assert_eq!(listing(&state).path, PathBuf::from("/photos/two"));
    assert_eq!(listing(&state).photos.len(), 1);
    // A late failure of the first changes nothing either.
    let late = Event::Library(LibraryEvent::Failed {
        open: 2,
        reason: "gone".to_owned(),
    });
    assert_eq!(state.apply(&late), None);
    assert!(matches!(state.folder, Folder::Open(_)));
}

#[test]
fn a_failure_ends_the_open_with_its_reason() {
    let mut state = FolderState::default();
    state.opening(PathBuf::from("/photos/gone"), 1);
    let failed = Event::Library(LibraryEvent::Failed {
        open: 1,
        reason: "the folder is missing".to_owned(),
    });
    assert_eq!(
        state.apply(&failed),
        Some(Outcome::Failed {
            path: PathBuf::from("/photos/gone"),
            reason: "the folder is missing".to_owned()
        })
    );
    assert_eq!(
        state.folder,
        Folder::Failed {
            path: PathBuf::from("/photos/gone"),
            reason: Some("the folder is missing".to_owned())
        }
    );
}

#[test]
fn a_close_empties_the_folder_and_drops_what_the_reading_still_sends() {
    let mut state = FolderState::default();
    state.opening(PathBuf::from("/photos/one"), 1);
    state.apply(&opened(1, "/photos/one"));
    state.closing(2);
    assert_eq!(state.folder, Folder::None);
    assert_eq!(state.apply(&listed(1, &["late.ARW"], true)), None);
    assert_eq!(state.folder, Folder::None);
    // The session's answer to the close changes nothing more.
    state.apply(&Event::Library(LibraryEvent::Closed { open: 2 }));
    assert_eq!(state.folder, Folder::None);
}

/// The jobs' events for the folder's reading: added for a command, then ended.
fn job(event: JobEvent, command: Option<u64>) -> Event {
    Event::Job { event, command }
}

fn added(job: JobId) -> JobEvent {
    JobEvent::Added {
        job,
        kind: "folder",
        queue: Some(Queue::UserBackground),
        title: Message::new("job-folder"),
        cancellable: true,
        destination: None,
        detail: None,
        progress: Progress::default(),
        retries: None,
        quiet: false,
    }
}

fn ended(job: JobId, state: State) -> JobEvent {
    JobEvent::Ended {
        job,
        state,
        outcome: None,
        failure: None,
        at: std::time::SystemTime::UNIX_EPOCH,
        offers: Vec::new(),
    }
}

#[test]
fn a_reading_cancelled_through_its_job_ends_the_open_with_no_reason() {
    let ids = crate::testing::jobs::ids(2);
    let (first, second) = (ids[0], ids[1]);
    let mut state = FolderState::default();
    state.opening(PathBuf::from("/photos/slow"), 5);
    state.apply(&job(added(first), Some(5)));
    state.apply(&job(ended(first, State::Cancelled), None));
    assert_eq!(
        state.folder,
        Folder::Failed {
            path: PathBuf::from("/photos/slow"),
            reason: None
        }
    );

    // The job of an earlier open, cancelled by a newer one, is not this open's.
    let mut state = FolderState::default();
    state.opening(PathBuf::from("/photos/one"), 5);
    state.apply(&job(added(first), Some(5)));
    state.opening(PathBuf::from("/photos/two"), 6);
    state.apply(&job(added(second), Some(6)));
    state.apply(&job(ended(first, State::Cancelled), None));
    assert!(matches!(state.folder, Folder::Opening { .. }));

    // A finished listing stays: a late cancel changes nothing.
    state.apply(&opened(6, "/photos/two"));
    state.apply(&listed(6, &["a.ARW"], true));
    state.apply(&job(ended(second, State::Cancelled), None));
    assert!(matches!(state.folder, Folder::Open(_)));
}

/// The key of the folder's photo of this name.
fn name(photo: &str) -> CellKey {
    CellKey::Name(photo.to_owned())
}

fn thumbnail(open: u64, photo: &str, size: u32, image: Option<Thumbnail>) -> Event {
    Event::Library(LibraryEvent::Thumbnail {
        open,
        photo: photo.to_owned(),
        size,
        image,
    })
}

fn picture(width: u32, height: u32) -> Thumbnail {
    Thumbnail {
        width,
        height,
        pixels: vec![0; (width * height * 4) as usize].into(),
    }
}

#[test]
fn thumbnails_are_kept_by_photo_and_size_each_raising_the_generation() {
    let mut state = FolderState::default();
    state.opening(PathBuf::from("/photos/a"), 1);
    state.apply(&opened(1, "/photos/a"));
    state.apply(&listed(1, &["x.ARW", "y.ARW"], true));
    let before = state.generation();

    state.apply(&thumbnail(1, "x.ARW", 256, Some(picture(256, 171))));
    state.apply(&thumbnail(1, "x.ARW", 128, Some(picture(128, 85))));
    state.apply(&thumbnail(1, "y.ARW", 256, None));

    let x = state.thumbnail(&name("x.ARW"), 256).expect("x at 256");
    assert_eq!(x.image, Some(picture(256, 171)));
    assert!(x.generation > before);
    let small = state.thumbnail(&name("x.ARW"), 128).expect("x at 128");
    assert_eq!(small.image.as_ref().map(|t| t.width), Some(128));
    // A photo with none is kept as having none, so it is not asked for again.
    assert_eq!(
        state.thumbnail(&name("y.ARW"), 256).map(|k| &k.image),
        Some(&None)
    );
    assert!(state.thumbnail(&name("y.ARW"), 128).is_none());
    assert!(state.generation() > x.generation);
}

#[test]
fn thumbnails_go_with_their_folder_and_an_earlier_open_s_are_dropped() {
    let mut state = FolderState::default();
    state.opening(PathBuf::from("/photos/a"), 1);
    state.apply(&opened(1, "/photos/a"));
    state.apply(&listed(1, &["x.ARW"], true));
    state.apply(&thumbnail(1, "x.ARW", 256, Some(picture(4, 3))));
    let generation = state.generation();

    // Another folder: the first's thumbnails are gone, and one on its way is dropped.
    state.opening(PathBuf::from("/photos/b"), 2);
    assert!(state.generation() > generation);
    state.apply(&opened(2, "/photos/b"));
    state.apply(&listed(2, &["x.ARW"], true));
    state.apply(&thumbnail(1, "x.ARW", 256, Some(picture(4, 3))));
    assert!(state.thumbnail(&name("x.ARW"), 256).is_none());
    state.apply(&thumbnail(2, "x.ARW", 256, None));
    assert!(state.thumbnail(&name("x.ARW"), 256).is_some());

    // A close takes them too.
    state.closing(3);
    assert!(state.thumbnail(&name("x.ARW"), 256).is_none());
}

#[test]
fn a_photo_is_found_in_the_folder_by_its_path() {
    let mut state = FolderState::default();
    state.opening(PathBuf::from("/photos/a"), 1);
    state.apply(&opened(1, "/photos/a"));
    state.apply(&listed(1, &["x.ARW", "y.ARW"], true));
    let listing = listing(&state);
    assert_eq!(listing.position(Path::new("/photos/a/y.ARW")), Some(1));
    assert_eq!(listing.position(Path::new("/photos/b/y.ARW")), None);
    assert_eq!(listing.position(Path::new("/photos/a/z.ARW")), None);
}

#[test]
fn the_active_cell_is_found_when_the_photo_or_the_listing_changes() {
    let mut state = FolderState::default();
    state.opening(PathBuf::from("/photos/a"), 1);
    state.apply(&opened(1, "/photos/a"));
    state.apply(&listed(1, &["x.ARW", "y.ARW"], false));
    let photo = Path::new("/photos/a/y.ARW");
    state.locate(Some(photo));
    assert_eq!(state.active(), Some(1));
    // The photo is not in the folder, or none is open.
    state.locate(Some(Path::new("/photos/b/y.ARW")));
    assert_eq!(state.active(), None);
    state.locate(None);
    assert_eq!(state.active(), None);
    // Its cell may arrive in a later chunk.
    state.locate(Some(Path::new("/photos/a/z.ARW")));
    assert_eq!(state.active(), None);
    state.apply(&listed(1, &["z.ARW"], true));
    state.locate(Some(Path::new("/photos/a/z.ARW")));
    assert_eq!(state.active(), Some(2));
    // A closed folder has none.
    state.closing(2);
    state.locate(Some(photo));
    assert_eq!(state.active(), None);
}

/// Photos opened together alone: each once, in the order opened, the Browser holding
/// just them, the first active, then whichever of them opens; their edit marks follow
/// the session's values, and the close of the folder left, sent before them, leaves
/// them.
#[test]
fn photos_opened_alone_are_held_together_the_first_active() {
    // Compared as absolute, so on Windows they take the current drive.
    let absolute = |path: &str| std::path::absolute(path).unwrap();
    let (x, y, z) = (
        absolute("/photos/a/x.ARW"),
        absolute("/photos/b/y.ARW"),
        absolute("/photos/a/z.ARW"),
    );
    let mut state = FolderState::default();
    state.opening(absolute("/photos/a"), 1);
    state.apply(&opened(1, "/photos/a"));
    state.alone(2, vec![x.clone(), y.clone(), x.clone(), z.clone()]);
    assert_eq!(state.alone_paths(), [x.clone(), y.clone(), z.clone()]);
    let names: Vec<&str> = state.photos().iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["x.ARW", "y.ARW", "z.ARW"]);
    assert_eq!(state.order(), [0, 1, 2]);
    assert_eq!((state.root(), state.shown()), (None, None));
    let folder = |path: &Path| path.parent().unwrap().to_owned();
    let active = |state: &FolderState| {
        let (photo, folder) = state.alone_active()?;
        Some((photo.to_owned(), folder.to_owned()))
    };
    assert_eq!(active(&state), Some((x.clone(), folder(&x))));
    state.apply(&Event::Library(LibraryEvent::Closed { open: 2 }));
    assert!(matches!(state.folder, Folder::Alone { .. }));
    // The first opens, then another of them, which Open This Folder then follows.
    state.locate(Some(&x));
    assert_eq!(state.active_shown(), Some(0));
    state.locate(Some(&y));
    assert_eq!(state.active_shown(), Some(1));
    assert_eq!(active(&state), Some((y.clone(), folder(&y))));
    // None of them open: no active cell, Open This Folder still the last one's.
    state.locate(None);
    assert_eq!(state.active_shown(), None);
    assert_eq!(active(&state), Some((y.clone(), folder(&y))));
    state.edited(&z, true, true);
    assert_eq!(state.photos()[2].edit, EditState::Edited);
    assert_eq!(state.photos()[0].edit, EditState::None);
}

/// Photos opened alone take each one's rating as the session read its sidecar, its
/// `PhotoRating` in their open's number, unrated until then; one of an earlier open, or
/// of a path not among them, changes nothing.
#[test]
fn photos_alone_take_their_ratings_as_their_sidecars_are_read() {
    let absolute = |path: &str| std::path::absolute(path).unwrap();
    let (x, y) = (absolute("/photos/a/x.ARW"), absolute("/photos/b/y.ARW"));
    let mut state = FolderState::default();
    state.alone(2, vec![x.clone(), y.clone()]);
    let told = |open: u64, path: &Path, stars: u8, rejected: bool| {
        Event::Library(LibraryEvent::PhotoRating {
            open,
            path: path.to_owned(),
            rating: Rating {
                stars,
                rejected,
                labels: 0b1,
            },
        })
    };
    let ratings = |state: &FolderState| -> Vec<(u8, bool, u8)> {
        let rating = |photo: &Photo| {
            (
                photo.rating.stars,
                photo.rating.rejected,
                photo.rating.labels,
            )
        };
        state.photos().iter().map(rating).collect()
    };
    assert_eq!(ratings(&state), [(0, false, 0), (0, false, 0)]);
    let generation = state.generation();
    state.apply(&told(2, &y, 3, false));
    assert_eq!(ratings(&state), [(0, false, 0), (3, false, 1)]);
    assert!(state.generation() > generation);
    state.apply(&told(1, &x, 5, false));
    state.apply(&told(2, &absolute("/photos/a/w.ARW"), 4, true));
    assert_eq!(ratings(&state), [(0, false, 0), (3, false, 1)]);
    state.apply(&told(2, &x, 2, true));
    assert_eq!(ratings(&state), [(2, true, 1), (3, false, 1)]);
}

/// The thumbnail of the photo alone at `path` at 256, of 4 by 3, in the number `open`.
fn alone_thumbnail(open: u64, path: &Path) -> Event {
    Event::Library(LibraryEvent::PhotoThumbnail {
        open,
        path: path.to_owned(),
        size: 256,
        image: Some(Thumbnail {
            width: 4,
            height: 3,
            pixels: vec![128; 48].into(),
        }),
    })
}

/// The photos alone's thumbnails are kept by path, two of the same name from two
/// folders apart, and are what one shows as it opens; those of a path no longer among
/// them, of an earlier open or close, or naming a folder's photo, are dropped. Others
/// opened alone keep those of the paths among them still, and a folder's opening drops
/// them all.
#[test]
fn photos_alone_keep_their_own_thumbnails_until_they_leave_or_a_folder_opens() {
    // Absolute, as the app opens them, so on Windows they take the current drive.
    let absolute = |path: &str| std::path::absolute(path).unwrap();
    let (x, y, z) = (
        absolute("/photos/a/x.ARW"),
        absolute("/photos/b/x.ARW"),
        absolute("/photos/a/z.ARW"),
    );
    let at = |path: &PathBuf| CellKey::Path(path.clone());
    let mut state = FolderState::default();
    state.alone(2, vec![x.clone(), y.clone()]);
    let generation = state.generation();
    state.apply(&alone_thumbnail(2, &x));
    assert!(state.generation() > generation);
    assert_eq!([state.key(0), state.key(1)], [at(&x), at(&y)]);
    assert!(state.thumbnail(&at(&x), 256).is_some());
    assert_eq!(state.thumbnail(&at(&y), 256), None);
    assert_eq!(state.thumbnail(&name("x.ARW"), 256), None);
    // An earlier command's, one not among them, and a folder's photo's: none kept.
    state.apply(&alone_thumbnail(1, &y));
    state.apply(&alone_thumbnail(2, &z));
    state.apply(&Event::Library(LibraryEvent::Thumbnail {
        open: 2,
        photo: "x.ARW".to_owned(),
        size: 256,
        image: None,
    }));
    assert_eq!(state.thumbnails().count(), 1);
    let largest = state.largest_thumbnail(&x).expect("x's");
    assert_eq!((largest.width, largest.height), (4, 3));
    assert!(state.largest_thumbnail(&y).is_none());
    // Others opened alone, by command 3: x's stays, among them still, and shows as x
    // opens again; one of y, no longer among them, is dropped, and one of command 2.
    state.alone(3, vec![z.clone(), x.clone()]);
    assert!(state.thumbnail(&at(&x), 256).is_some());
    assert!(state.largest_thumbnail(&x).is_some());
    state.apply(&alone_thumbnail(3, &y));
    state.apply(&alone_thumbnail(2, &z));
    assert_eq!(state.thumbnails().count(), 1);
    state.apply(&alone_thumbnail(3, &z));
    assert_eq!(state.thumbnails().count(), 2);
    assert!(state.thumbnail(&at(&z), 256).is_some());
    // Without x, its thumbnail goes.
    state.alone(4, vec![z.clone()]);
    assert_eq!(state.thumbnail(&at(&x), 256), None);
    assert_eq!(state.thumbnails().count(), 1);
    // A folder opens: they go, and a photo alone's that comes after is dropped.
    state.opening(PathBuf::from("/photos/a"), 5);
    state.apply(&opened(5, "/photos/a"));
    state.apply(&alone_thumbnail(5, &z));
    assert_eq!(state.thumbnails().count(), 0);
}

#[test]
fn only_a_view_only_or_unreadable_edit_has_a_status_mark() {
    assert_eq!(status(&EditState::None, false), None);
    assert_eq!(status(&EditState::Edited, false), None);
    assert!(status(&EditState::Unreadable("bad".to_owned()), false).is_some());
}

/// A folder on a camera card is told so, and each of its photos carries the view-only
/// lock, whatever its edit; an ordinary folder's carry none (decision 85).
#[test]
fn a_camera_card_s_photos_carry_the_view_only_mark() {
    use apertrust_ui::components::CellStatus;
    let mut state = FolderState::default();
    state.opening(PathBuf::from("/Volumes/EOS_DIGITAL/DCIM/100CANON"), 1);
    state.apply(&Event::Library(LibraryEvent::Opened {
        open: 1,
        name: "100CANON".to_owned(),
        folder: PathBuf::from("/Volumes/EOS_DIGITAL/DCIM/100CANON"),
        card: Some("EOS_DIGITAL".to_owned()),
    }));
    assert_eq!(state.card(), Some("EOS_DIGITAL"));
    for edit in [EditState::None, EditState::Edited] {
        let card = state.card().is_some();
        assert_eq!(status(&edit, card), Some(CellStatus::Card), "{edit:?}");
    }
    state.opening(PathBuf::from("/photos/a"), 2);
    state.apply(&opened(2, "/photos/a"));
    assert_eq!(state.card(), None);
}

/// A photo modified `seconds` after the epoch, with `edit`.
fn dated(name: &str, seconds: Option<u64>, edit: EditState) -> Photo {
    Photo {
        modified: seconds.map(|s| UNIX_EPOCH + std::time::Duration::from_secs(s)),
        ..photo(name, edit)
    }
}

/// 2026-10-`day` at noon and `second` seconds.
fn shot(day: u8, second: u8) -> Option<DateTime> {
    Some(DateTime {
        year: 2026,
        month: 10,
        day,
        hour: 12,
        minute: 0,
        second,
        millisecond: 0,
        offset_minutes: None,
    })
}

fn names(photos: &[Photo], order: &[usize]) -> Vec<String> {
    order.iter().map(|&i| photos[i].name.clone()).collect()
}

fn by(key: SortKey, descending: bool) -> Sort {
    Sort { key, descending }
}

/// An unreadable sidecar stays so while its photo is open for viewing only; once it
/// opens editable, repaired, its values say whether it has an edit. A newer
/// Apertrust's edit stays as the reading found it.
#[test]
fn a_repaired_sidecar_s_photo_follows_its_values() {
    let mut state = FolderState::default();
    state.opening(PathBuf::from("/photos"), 1);
    state.apply(&opened(1, "/photos"));
    let unreadable = EditState::Unreadable("bad".to_owned());
    let photos = vec![photo("a.ARW", unreadable.clone())];
    state.apply(&Event::Library(LibraryEvent::Listed {
        open: 1,
        photos,
        done: true,
    }));
    let a = PathBuf::from("/photos/a.ARW");
    state.edited(&a, false, false);
    assert_eq!(state.photos()[0].edit, unreadable);
    state.edited(&a, false, true);
    assert_eq!(state.photos()[0].edit, EditState::None);
}

#[test]
fn photos_sort_by_each_key_with_ties_by_time_then_file_name() {
    let photos = [
        dated("IMG_10.ARW", Some(30), EditState::Edited),
        dated("IMG_2.ARW", Some(10), EditState::None),
        dated("IMG_3.ARW", Some(10), EditState::Edited),
        dated("img_1.ARW", None, EditState::None),
        dated("IMG_4.ARW", Some(20), EditState::Unreadable("bad".into())),
    ];
    let order = |sort| names(&photos, &sorted(&photos, None, sort));
    // Until the capture times come, the files' modified times: equal ones by name,
    // digits as numbers, and one with none last, either way.
    assert_eq!(
        order(by(SortKey::CaptureTime, false)),
        [
            "IMG_2.ARW",
            "IMG_3.ARW",
            "IMG_4.ARW",
            "IMG_10.ARW",
            "img_1.ARW"
        ]
    );
    assert_eq!(
        order(by(SortKey::CaptureTime, true)),
        [
            "IMG_10.ARW",
            "IMG_4.ARW",
            "IMG_2.ARW",
            "IMG_3.ARW",
            "img_1.ARW"
        ]
    );
    // The file browser's order, case aside.
    assert_eq!(
        order(by(SortKey::FileName, false)),
        [
            "img_1.ARW",
            "IMG_2.ARW",
            "IMG_3.ARW",
            "IMG_4.ARW",
            "IMG_10.ARW"
        ]
    );
    assert_eq!(
        order(by(SortKey::FileName, true)),
        [
            "IMG_10.ARW",
            "IMG_4.ARW",
            "IMG_3.ARW",
            "IMG_2.ARW",
            "img_1.ARW"
        ]
    );
    // Those without an edit first; each side in shooting order, then by name, which
    // descending keeps.
    assert_eq!(
        order(by(SortKey::Edited, false)),
        [
            "IMG_2.ARW",
            "IMG_4.ARW",
            "img_1.ARW",
            "IMG_3.ARW",
            "IMG_10.ARW"
        ]
    );
    assert_eq!(
        order(by(SortKey::Edited, true)),
        [
            "IMG_3.ARW",
            "IMG_10.ARW",
            "IMG_2.ARW",
            "IMG_4.ARW",
            "img_1.ARW"
        ]
    );
    // Unrated alike: the ties' order alone, whichever way.
    let shooting = [
        "IMG_2.ARW",
        "IMG_3.ARW",
        "IMG_4.ARW",
        "IMG_10.ARW",
        "img_1.ARW",
    ];
    assert_eq!(order(by(SortKey::Rating, false)), shooting);
    assert_eq!(order(by(SortKey::Rating, true)), shooting);
}

/// Sort › Rating: rejected first, its stars beneath it counting for nothing, then no
/// stars, then one to five; ties in shooting order, descending the reverse of the key.
#[test]
fn the_rating_sort_puts_rejected_first_then_no_stars_then_one_to_five() {
    let rated = |name: &str, stars: u8, rejected: bool| Photo {
        rating: Rating {
            stars,
            rejected,
            labels: 0,
        },
        ..photo(name, EditState::None)
    };
    let photos = [
        rated("A.ARW", 5, false),
        rated("B.ARW", 0, false),
        rated("C.ARW", 4, true),
        rated("D.ARW", 2, false),
        rated("E.ARW", 0, false),
    ];
    let order = |sort| names(&photos, &sorted(&photos, None, sort));
    assert_eq!(
        order(by(SortKey::Rating, false)),
        ["C.ARW", "B.ARW", "E.ARW", "D.ARW", "A.ARW"]
    );
    assert_eq!(
        order(by(SortKey::Rating, true)),
        ["A.ARW", "D.ARW", "B.ARW", "E.ARW", "C.ARW"]
    );
}

#[test]
fn capture_times_take_the_modified_times_place_and_a_photo_open_for_viewing_is_edited() {
    let newer = apertrust_engine::sidecar::Newer::Version(3);
    let photos = [
        dated("A.ARW", Some(1), EditState::None),
        dated("B.ARW", Some(2), EditState::ViewOnly(newer)),
        dated("C.ARW", Some(3), EditState::None),
    ];
    // Taken in the other order; C's camera recorded none.
    let taken = [shot(2, 0), shot(1, 0), None];
    let order = |sort| names(&photos, &sorted(&photos, Some(&taken), sort));
    assert_eq!(
        order(by(SortKey::CaptureTime, false)),
        ["B.ARW", "A.ARW", "C.ARW"]
    );
    assert_eq!(
        order(by(SortKey::CaptureTime, true)),
        ["A.ARW", "B.ARW", "C.ARW"]
    );
    assert_eq!(
        order(by(SortKey::Edited, false)),
        ["A.ARW", "C.ARW", "B.ARW"]
    );
}

#[test]
fn the_order_follows_the_sort_the_chunks_and_the_capture_times_once() {
    let mut state = FolderState::default();
    state.sort(by(SortKey::CaptureTime, false));
    state.opening(PathBuf::from("/photos"), 2);
    state.apply(&opened(2, "/photos"));
    let event = |photos| {
        Event::Library(LibraryEvent::Listed {
            open: 2,
            photos,
            done: false,
        })
    };
    state.apply(&event(vec![
        dated("A.ARW", Some(3), EditState::None),
        dated("B.ARW", Some(1), EditState::None),
    ]));
    assert_eq!(state.order(), [1, 0]);
    state.apply(&event(vec![dated("C.ARW", Some(2), EditState::None)]));
    assert_eq!(state.order(), [1, 2, 0]);
    // The camera's times replace the files', all at once.
    state.apply(&Event::Library(LibraryEvent::Taken {
        open: 2,
        times: vec![shot(1, 0), shot(1, 2), shot(1, 1)],
    }));
    assert_eq!(state.order(), [0, 2, 1]);
    // The active cell is the photo open, where the order puts it.
    state.locate(Some(Path::new("/photos/B.ARW")));
    assert_eq!(state.active(), Some(1));
    assert_eq!(state.active_shown(), Some(2));
    state.sort(by(SortKey::FileName, true));
    assert_eq!(state.order(), [2, 1, 0]);
    assert_eq!(state.active_shown(), Some(1));
    // Times that do not match the listing are not taken; a close empties the order.
    state.apply(&Event::Library(LibraryEvent::Taken {
        open: 2,
        times: vec![None],
    }));
    assert!(listing(&state).taken.as_ref().is_some_and(|t| t.len() == 3));
    state.closing(3);
    assert!(state.order().is_empty());
    assert_eq!(state.active_shown(), None);
}
