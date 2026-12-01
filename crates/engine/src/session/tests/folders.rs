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

//! Folders through the session: an open as a job, its walk, its subfolders and its photos'
//! thumbnails.

use super::*;

#[test]
fn a_folder_opens_as_a_job_whose_events_name_the_open() {
    let gpu = gpu();
    let (folder, path) = photo_folder("library-open");
    let (session, wakes) = start_with(&gpu, &[], synthetic);

    let open = session.send(open_folder(&folder));
    let mut events = Vec::new();
    let (job, own) = follow(&session, &wakes, &mut events, open, ended);

    assert_eq!(
        own.first(),
        Some(&JobEvent::Added {
            job,
            kind: "folder",
            queue: Some(Queue::UserBackground),
            title: Message::new("job-folder").with("folder", folder.as_path()),
            cancellable: true,
            destination: None,
            detail: None,
            progress: jobs::Progress::default(),
            retries: None,
            quiet: false,
        })
    );
    assert!(
        matches!(
            own.last(),
            Some(JobEvent::Ended {
                state: State::Finished,
                failure: None,
                ..
            })
        ),
        "{own:?}"
    );
    // Then the tree's walk, in the open's number, after the open's own photos are
    // listed.
    let walked = |e: &Event| matches!(e, Event::Library(LibraryEvent::Walked { done: true, .. }));
    if !events.iter().any(walked) {
        events.extend(until(&session, &wakes, walked));
    }
    let library = library_of(&events, open);
    let all = events.iter().filter(|e| matches!(e, Event::Library(_)));
    assert_eq!(all.count(), library.len());
    let at = |pick: fn(&&LibraryEvent) -> bool| library.iter().position(pick).unwrap();
    let listed_at = at(|e| matches!(e, LibraryEvent::Listed { done: true, .. }));
    let walked_at = at(|e| matches!(e, LibraryEvent::Walked { .. }));
    assert!(listed_at < walked_at, "{library:?}");
    let tree: Vec<&library::WalkedFolder> = library
        .iter()
        .flat_map(|e| match e {
            LibraryEvent::Walked { folders, .. } => folders.iter().collect(),
            _ => Vec::new(),
        })
        .collect();
    assert_eq!(tree.len(), 2, "{tree:?}");
    assert_eq!((&tree[0].folder, tree[0].raws), (&folder, 2));
    assert_eq!(tree[0].subfolders, ["Day 1"]);
    assert_eq!((&tree[1].folder, tree[1].raws), (&folder.join("Day 1"), 0));
    // The open's own events, all before its job's end, sent by the same worker.
    let library: Vec<&LibraryEvent> = library
        .into_iter()
        .filter(|e| !matches!(e, LibraryEvent::Walked { .. }))
        .collect();
    let [
        LibraryEvent::Opened {
            name,
            folder: opened,
            ..
        },
        LibraryEvent::Subfolders { names, .. },
        LibraryEvent::Listed {
            photos, done: true, ..
        },
        LibraryEvent::Taken { times, .. },
    ] = library.as_slice()
    else {
        panic!("{library:?}");
    };
    assert_eq!(opened, &folder);
    assert_eq!(
        Some(name.as_str()),
        folder.file_name().and_then(|n| n.to_str())
    );
    assert_eq!(names, &["Day 1"]);
    let listed: Vec<&str> = photos.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(listed, ["A.ARW", "B.ARW"]);
    assert!(photos.iter().all(|p| p.edit == library::EditState::None));
    assert_eq!(times.len(), photos.len());
    // Opening a folder opens no photo.
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::Opened(_) | Event::Values(_)))
    );
    drop(session);
    remove(&path);
}

/// Whether `event` is the last batch of the walk numbered `open`.
fn walk_done(open: u64) -> impl Fn(&Event) -> bool {
    move |e: &Event| matches!(e, Event::Library(LibraryEvent::Walked { open: o, done: true, .. }) if *o == open)
}

/// The opens whose walk sent anything among `events`.
fn walks(events: &[Event]) -> Vec<u64> {
    let mut walks: Vec<u64> = events
        .iter()
        .filter_map(|e| match e {
            Event::Library(LibraryEvent::Walked { open, .. }) => Some(*open),
            _ => None,
        })
        .collect();
    walks.dedup();
    walks
}

/// A new root cancels the walk before it, and so does a close: a walk held once its
/// root is listed sends nothing after either, though let go after them, while the new
/// root's walk goes on. A folder opened inside the tree starts no walk of its own; the
/// root opened again is walked again.
#[test]
fn a_new_root_or_a_close_cancels_the_walk_and_a_folder_inside_starts_none() {
    let gpu = gpu();
    let (folder, path) = photo_folder("library-walk-cancel");
    let (other, other_path) = photo_folder("library-walk-other");
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let mut events = Vec::new();
    for close in [false, true] {
        let (hold, begun, permit) = crate::testing::Hold::new();
        session.send(Command::Test(TestCommand::HoldWalk(hold)));
        let held = session.send(open_folder(&folder));
        begun.recv_timeout(TEST_WAIT).expect("the walk begins");
        if close {
            let closed = session.send(Command::Library(LibraryCommand::Close));
            let is = |e: &Event| matches!(e, Event::Library(LibraryEvent::Closed { open }) if *open == closed);
            events.extend(until(&session, &wakes, is));
        } else {
            let next = session.send(open_folder(&other));
            events.extend(until(&session, &wakes, walk_done(next)));
        }
        drop(permit);
        // A walk after it, on the same queue, ends once the held one has run out.
        let after = session.send(open_folder(&other));
        events.extend(until(&session, &wakes, walk_done(after)));
        assert!(!walks(&events).contains(&held), "close {close}: {events:?}");
        events.clear();
    }

    // Inside the tree: no walk of its own, so none takes the hold left for the next walk,
    // which a hold put in its place then drops, never begun; a walk that had taken it
    // would keep it, begun or not.
    let (hold, begun, permit) = crate::testing::Hold::new();
    session.send(Command::Test(TestCommand::HoldWalk(hold)));
    let inside = session.send(open_folder(&other.join("Day 1")));
    follow(&session, &wakes, &mut events, inside, ended);
    let (next, _, next_permit) = crate::testing::Hold::new();
    drop(next_permit);
    session.send(Command::Test(TestCommand::HoldWalk(next)));
    let left = begun.recv_timeout(TEST_WAIT);
    assert_eq!(
        left,
        Err(mpsc::RecvTimeoutError::Disconnected),
        "{events:?}"
    );
    drop(permit);
    let root = session.send(open_folder(&folder));
    events.extend(until(&session, &wakes, walk_done(root)));
    assert!(!walks(&events).contains(&inside), "{events:?}");
    // The root again: walked again.
    let again = session.send(open_folder(&folder));
    events.extend(until(&session, &wakes, walk_done(again)));
    drop(session);
    remove(&path);
    remove(&other_path);
}

/// The walk waits while the root's own reading is held, and comes after its listing.
#[test]
fn the_walk_waits_for_the_root_s_reading() {
    let gpu = gpu();
    let (folder, path) = photo_folder("library-walk-waits");
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let (hold, begun, permit) = crate::testing::Hold::new();
    session.send(Command::Test(TestCommand::HoldFolder(hold)));
    let open = session.send(open_folder(&folder));
    begun.recv_timeout(TEST_WAIT).expect("the reading begins");
    let mut events = Vec::new();
    let quiet = Instant::now() + Duration::from_millis(300);
    while Instant::now() < quiet {
        let _ = wakes.recv_timeout(Duration::from_millis(20));
        events.extend(session.events());
    }
    assert!(walks(&events).is_empty(), "{events:?}");
    drop(permit);
    events.extend(until(&session, &wakes, walk_done(open)));
    let library = library_of(&events, open);
    let listed = library
        .iter()
        .position(|e| matches!(e, LibraryEvent::Listed { done: true, .. }))
        .expect("the folder is listed");
    let walked = library
        .iter()
        .position(|e| matches!(e, LibraryEvent::Walked { .. }))
        .expect("the folder is walked");
    assert!(listed < walked, "{library:?}");
    drop(session);
    remove(&path);
}

/// Dropping the session mid-walk returns at once: the walk is cancelled, though it has
/// no progress and would otherwise wait on its folders for ever.
#[test]
fn dropping_the_session_mid_walk_returns_promptly() {
    let gpu = gpu();
    let (folder, path) = photo_folder("library-walk-drop");
    let (session, _wakes) = start_with(&gpu, &[], synthetic);
    let (hold, begun, _permit) = crate::testing::Hold::new();
    session.send(Command::Test(TestCommand::HoldWalk(hold)));
    session.send(open_folder(&folder));
    begun.recv_timeout(TEST_WAIT).expect("the walk begins");
    let started = Instant::now();
    drop(session);
    assert!(
        started.elapsed() < Duration::from_secs(5),
        "{:?}",
        started.elapsed()
    );
    remove(&path);
}

/// A subfolder's subfolders are listed by a job of their own with no progress, answered
/// in the open folder's number; with no folder open, nothing is listed.
#[test]
fn a_subfolder_s_subfolders_are_listed_as_a_job_in_the_open_s_number() {
    let gpu = gpu();
    let (folder, path) = photo_folder("library-subfolders");
    let day = folder.join("Day 1");
    std::fs::create_dir(day.join("Morning")).unwrap();
    std::fs::create_dir(day.join(".hidden")).unwrap();
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let mut events = Vec::new();
    let open = session.send(open_folder(&folder));
    follow(&session, &wakes, &mut events, open, ended);

    session.send(Command::Library(LibraryCommand::Subfolders {
        folder: day.clone(),
    }));
    // A job with no progress, which shows in no job event: its answer alone comes.
    let listed = |e: &Event| matches!(e, Event::Library(LibraryEvent::SubfoldersOf { .. }));
    events.extend(until(&session, &wakes, listed));
    let listed: Vec<_> = library_of(&events, open)
        .into_iter()
        .filter(|e| matches!(e, LibraryEvent::SubfoldersOf { .. }))
        .collect();
    assert_eq!(
        listed,
        [&LibraryEvent::SubfoldersOf {
            open,
            folder: day.clone(),
            names: vec!["Morning".to_owned()],
            unreadable: None,
        }]
    );

    // Closed, the folder's tree is gone: nothing is asked.
    let close = session.send(Command::Library(LibraryCommand::Close));
    let closed =
        |e: &Event| matches!(e, Event::Library(LibraryEvent::Closed { open }) if *open == close);
    events.extend(until(&session, &wakes, closed));
    events.clear();
    session.send(Command::Library(LibraryCommand::Subfolders { folder: day }));
    let again = session.send(open_folder(&folder));
    follow(&session, &wakes, &mut events, again, ended);
    let late = |e: &Event| matches!(e, Event::Library(LibraryEvent::SubfoldersOf { .. }));
    assert!(!events.iter().any(late), "{events:?}");
    drop(session);
    remove(&path);
}

/// An open inside the tree of the folder first opened keeps that folder as the tree's
/// root, so a sibling of the folder open now is listed, and a folder outside the root is
/// still refused; an open outside it becomes the root.
#[test]
fn an_open_inside_the_tree_keeps_its_root_for_the_subfolders() {
    let gpu = gpu();
    let (folder, path) = photo_folder("library-tree-root");
    let (day, sibling) = (folder.join("Day 1"), folder.join("Day 2"));
    std::fs::create_dir(&sibling).unwrap();
    std::fs::create_dir(sibling.join("Evening")).unwrap();
    let (other, other_path) = photo_folder("library-tree-other");
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let mut events = Vec::new();
    let root = session.send(open_folder(&folder));
    follow(&session, &wakes, &mut events, root, ended);
    let inside = session.send(open_folder(&day));
    follow(&session, &wakes, &mut events, inside, ended);
    events.clear();

    // Outside the root first, then the sibling: only the sibling is answered.
    let answer = |e: &Event| matches!(e, Event::Library(LibraryEvent::SubfoldersOf { .. }));
    let ask = |folder: &Path| {
        let folder = folder.to_owned();
        session.send(Command::Library(LibraryCommand::Subfolders { folder }))
    };
    ask(&other);
    ask(&sibling);
    events.extend(until(&session, &wakes, answer));
    // A reading after them, so the refused one has had its turn.
    let after = session.send(open_folder(&day));
    follow(&session, &wakes, &mut events, after, ended);
    let answered: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::Library(LibraryEvent::SubfoldersOf {
                open,
                folder,
                names,
                ..
            }) => Some((*open, folder.clone(), names.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        answered,
        [(inside, sibling.clone(), vec!["Evening".to_owned()])]
    );

    // Opened outside the tree, the other folder is the root, and the first one's
    // folders are outside it.
    let moved = session.send(open_folder(&other));
    follow(&session, &wakes, &mut events, moved, ended);
    events.clear();
    ask(&sibling);
    ask(&other.join("Day 1"));
    events.extend(until(&session, &wakes, answer));
    let again = session.send(open_folder(&other));
    follow(&session, &wakes, &mut events, again, ended);
    let folders: Vec<&Path> = events
        .iter()
        .filter_map(|e| match e {
            Event::Library(LibraryEvent::SubfoldersOf { folder, .. }) => Some(folder.as_path()),
            _ => None,
        })
        .collect();
    assert_eq!(folders, [other.join("Day 1")]);
    drop(session);
    remove(&path);
    remove(&other_path);
}

/// A subfolders job under way is cancelled by a new open and by a close: neither its
/// answer nor a job event of its own comes.
#[test]
fn a_new_open_or_a_close_cancels_a_subfolders_job_under_way() {
    let gpu = gpu();
    let (folder, path) = photo_folder("library-subfolders-cancel");
    let day = folder.join("Day 1");
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let mut events = Vec::new();
    for close in [false, true] {
        let open = session.send(open_folder(&folder));
        follow(&session, &wakes, &mut events, open, ended);
        events.clear();
        // Held as it begins, with the hold no reading takes before it.
        let (hold, begun, permit) = crate::testing::Hold::new();
        session.send(Command::Test(TestCommand::HoldFolder(hold)));
        let asked = session.send(Command::Library(LibraryCommand::Subfolders {
            folder: day.clone(),
        }));
        begun.recv_timeout(TEST_WAIT).expect("the listing begins");
        if close {
            let closed = session.send(Command::Library(LibraryCommand::Close));
            let is = |e: &Event| matches!(e, Event::Library(LibraryEvent::Closed { open }) if *open == closed);
            events.extend(until(&session, &wakes, is));
        } else {
            // Applied, which cancels the listing, before the hold lets it go: its
            // reading added. The reading waits behind the held listing on its queue.
            let opened = session.send(open_folder(&folder));
            let is = |e: &Event| matches!(e, Event::Job { event: JobEvent::Added { .. }, command: Some(c) } if *c == opened);
            events.extend(until(&session, &wakes, is));
        }
        drop(permit);
        // A reading after it, on the same queue, ends once the held job has run out.
        let after = session.send(open_folder(&folder));
        follow(&session, &wakes, &mut events, after, ended);
        let answered = |e: &Event| matches!(e, Event::Library(LibraryEvent::SubfoldersOf { .. }));
        assert!(!events.iter().any(answered), "close {close}: {events:?}");
        assert!(of_job(&events, asked).is_none(), "close {close}");
    }
    drop(session);
    remove(&path);
}

#[test]
fn a_second_open_cancels_the_first_and_a_close_the_second() {
    let gpu = gpu();
    let (folder, path) = photo_folder("library-again");
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let mut events = Vec::new();

    // The first reading is held as it begins, so the second open finds it running.
    let (hold, begun, permit) = crate::testing::Hold::new();
    session.send(Command::Test(TestCommand::HoldFolder(hold)));
    let first = session.send(open_folder(&folder));
    begun
        .recv_timeout(TEST_WAIT)
        .expect("the first reading begins");
    let second = session.send(open_folder(&folder));
    let (_, own) = follow(&session, &wakes, &mut events, second, ended);
    assert!(
        matches!(
            own.last(),
            Some(JobEvent::Ended {
                state: State::Finished,
                ..
            })
        ),
        "{own:?}"
    );
    drop(permit);
    let (_, own) = follow(&session, &wakes, &mut events, first, ended);
    assert!(
        matches!(
            own.last(),
            Some(JobEvent::Ended {
                state: State::Cancelled,
                ..
            })
        ),
        "{own:?}"
    );
    assert!(library_of(&events, first).is_empty());
    // The reading's own events, the tree's walk in the same number aside.
    let listed: Vec<&LibraryEvent> = library_of(&events, second)
        .into_iter()
        .filter(|e| !matches!(e, LibraryEvent::Walked { .. }))
        .collect();
    assert!(
        matches!(listed.last(), Some(LibraryEvent::Taken { .. })),
        "{listed:?}"
    );

    // A close answers at once, and the reading it cancels sends nothing.
    let (hold, begun, permit) = crate::testing::Hold::new();
    session.send(Command::Test(TestCommand::HoldFolder(hold)));
    let third = session.send(open_folder(&folder));
    begun
        .recv_timeout(TEST_WAIT)
        .expect("the third reading begins");
    let close = session.send(Command::Library(LibraryCommand::Close));
    let closed =
        |e: &Event| matches!(e, Event::Library(LibraryEvent::Closed { open }) if *open == close);
    events.extend(until(&session, &wakes, closed));
    drop(permit);
    let (_, own) = follow(&session, &wakes, &mut events, third, ended);
    assert!(
        matches!(
            own.last(),
            Some(JobEvent::Ended {
                state: State::Cancelled,
                ..
            })
        ),
        "{own:?}"
    );
    assert!(library_of(&events, third).is_empty());
    assert_eq!(
        library_of(&events, close),
        [&LibraryEvent::Closed { open: close }]
    );
    drop(session);
    remove(&path);
}

fn thumbnails(photos: &[String]) -> Command {
    Command::Library(LibraryCommand::Thumbnails {
        photos: photos.to_vec(),
        size: 256,
    })
}

/// The photos the thumbnails among `events` of the open numbered `open` are of, in the
/// order they came; none has a picture, the raws being no raws.
fn thumbnails_of(events: &[Event], open: u64) -> Vec<String> {
    library_of(events, open)
        .into_iter()
        .filter_map(|event| match event {
            LibraryEvent::Thumbnail {
                photo, size, image, ..
            } => {
                assert_eq!((*size, image), (256, &None), "{photo}");
                Some(photo.clone())
            }
            _ => None,
        })
        .collect()
}

/// Thumbnails are darktable's: a job each on the `SystemForeground` stack, the newest
/// asked first, one asked again while queued moving to the top and one being read not
/// read twice; a close drops those not yet sent.
#[test]
fn thumbnails_are_read_newest_first_once_each_and_none_after_a_close() {
    let gpu = gpu();
    let path = scratch("library-thumbnails");
    let folder = path.parent().unwrap().to_owned();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let workers = apertrust_base::jobs::workers(threads);
    let names = |prefix: &str, count: usize| -> Vec<String> {
        (0..count).map(|i| format!("{prefix}{i:02}.ARW")).collect()
    };
    let (held, queued) = (names("P", workers), names("Q", 3));
    for raw in held.iter().chain(&queued) {
        std::fs::write(folder.join(raw), [0u8; 4]).unwrap();
    }
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let mut events = Vec::new();
    let open = session.send(open_folder(&folder));
    // The reading has ended, so every worker is free.
    follow(&session, &wakes, &mut events, open, ended);

    // Every worker held by a thumbnail of its own, then three more queued, the first
    // asked on top; asked again, the last moves above them, and one being read is not
    // read again.
    let (hold, begun, permit) = crate::testing::Hold::new();
    session.send(Command::Test(TestCommand::HoldThumbnails(hold)));
    session.send(thumbnails(&held));
    for _ in 0..workers {
        begun
            .recv_timeout(TEST_WAIT)
            .expect("each worker begins a thumbnail");
    }
    session.send(thumbnails(&queued));
    session.send(thumbnails(&[queued[2].clone(), held[0].clone()]));
    // A job's `Added` comes as the session adds it, so the asks before it are in. It
    // waits behind the thumbnails, of a queue of a lower priority.
    let (told, _heard) = Heard::start();
    let marker = Synthetic::new("marker", Queue::UserBackground, 1, &told);
    let marker = session.send(Command::Test(TestCommand::Synthetic(marker)));
    follow(&session, &wakes, &mut events, marker, |e| {
        matches!(e, JobEvent::Added { .. })
    });
    // One worker let go reads its own, then the stack from its top, alone.
    permit.send(()).unwrap();
    let a_thumbnail = |e: &Event| thumbnails_of(std::slice::from_ref(e), open).len() == 1;
    while thumbnails_of(&events, open).len() < 4 {
        events.extend(until(&session, &wakes, a_thumbnail));
    }
    let order = thumbnails_of(&events, open);
    assert!(held.contains(&order[0]), "{order:?}");
    assert_eq!(
        order[1..4],
        [&queued[2], &queued[0], &queued[1]].map(Clone::clone)
    );
    drop(permit);
    while thumbnails_of(&events, open).len() < workers + 3 {
        events.extend(until(&session, &wakes, a_thumbnail));
    }
    let mut each = thumbnails_of(&events, open);
    each.sort();
    let mut all: Vec<String> = held.iter().chain(&queued).cloned().collect();
    all.sort();
    assert_eq!(each, all, "each photo once");

    // A close drops those held and those queued: none is told.
    let (hold, begun, permit) = crate::testing::Hold::new();
    session.send(Command::Test(TestCommand::HoldThumbnails(hold)));
    let reopen = session.send(open_folder(&folder));
    follow(&session, &wakes, &mut events, reopen, ended);
    let every: Vec<String> = held.iter().chain(&queued).cloned().collect();
    session.send(thumbnails(&every));
    for _ in 0..workers {
        begun
            .recv_timeout(TEST_WAIT)
            .expect("each worker begins a thumbnail");
    }
    let close = session.send(Command::Library(LibraryCommand::Close));
    let closed =
        |e: &Event| matches!(e, Event::Library(LibraryEvent::Closed { open }) if *open == close);
    events.extend(until(&session, &wakes, closed));
    drop(permit);
    // The bodies let go find themselves cancelled at once; given time, none has told.
    std::thread::sleep(Duration::from_millis(500));
    events.extend(session.events());
    assert!(thumbnails_of(&events, reopen).is_empty());
    // With no folder open, nothing is read.
    session.send(thumbnails(&every[..1]));
    std::thread::sleep(Duration::from_millis(200));
    events.extend(session.events());
    let told = |e: &Event| matches!(e, Event::Library(LibraryEvent::Thumbnail { .. }));
    assert_eq!(events.iter().filter(|e| told(e)).count(), workers + 3);
    drop(session);
    remove(&path);
}

/// The thumbnails of photos opened alone, with no folder open, each under its own
/// path, two of one name from two folders apart; a close drops those not yet sent.
#[test]
fn photos_alone_s_thumbnails_come_under_their_paths_and_none_after_a_close() {
    let gpu = gpu();
    let path = scratch("library-alone-thumbnails");
    let folder = path.parent().unwrap().to_owned();
    let photos: Vec<PathBuf> = ["a", "b"]
        .iter()
        .map(|sub| folder.join(sub).join("x.ARW"))
        .collect();
    for photo in &photos {
        std::fs::create_dir_all(photo.parent().unwrap()).unwrap();
        std::fs::write(photo, [0u8; 4]).unwrap();
    }
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let workers = apertrust_base::jobs::workers(threads);
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let ask = |size| {
        Command::Library(LibraryCommand::PhotoThumbnails {
            paths: photos.clone(),
            size,
        })
    };
    // Each photo alone told, by its number and path; none has a picture.
    let alone_of = |events: &[Event]| -> Vec<(u64, PathBuf)> {
        (events.iter())
            .filter_map(|event| match event {
                Event::Library(LibraryEvent::PhotoThumbnail {
                    open,
                    path,
                    size,
                    image,
                }) => {
                    assert_eq!((*size, image), (256, &None), "{path:?}");
                    Some((*open, path.clone()))
                }
                _ => None,
            })
            .collect()
    };
    let one = |e: &Event| !alone_of(std::slice::from_ref(e)).is_empty();
    let mut events = Vec::new();

    // Held as they begin, then let go: one each, under its own path, in no open's
    // number, since none was sent.
    let (hold, begun, permit) = crate::testing::Hold::new();
    session.send(Command::Test(TestCommand::HoldThumbnails(hold)));
    session.send(ask(256));
    begun.recv_timeout(TEST_WAIT).expect("a thumbnail begins");
    drop(permit);
    while alone_of(&events).len() < 2 {
        events.extend(until(&session, &wakes, one));
    }
    let mut told = alone_of(&events);
    told.sort();
    let each: Vec<(u64, PathBuf)> = photos.iter().map(|p| (0, p.clone())).collect();
    assert_eq!(told, each);

    // Held again, then a close: those held and those queued are dropped, none told.
    // At another size, so no job is dropped as equal to one of the first ask's still
    // ending after it told its photo.
    let (hold, begun, permit) = crate::testing::Hold::new();
    session.send(Command::Test(TestCommand::HoldThumbnails(hold)));
    session.send(ask(128));
    for _ in 0..workers.min(2) {
        begun.recv_timeout(TEST_WAIT).expect("a thumbnail begins");
    }
    let close = session.send(Command::Library(LibraryCommand::Close));
    let closed =
        |e: &Event| matches!(e, Event::Library(LibraryEvent::Closed { open }) if *open == close);
    events.extend(until(&session, &wakes, closed));
    drop(permit);
    std::thread::sleep(Duration::from_millis(500));
    events.extend(session.events());
    assert_eq!(alone_of(&events).len(), 2, "none after the close");
    drop(session);
    remove(&path);
}
