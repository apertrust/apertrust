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

//! The edit writer on its own, with no engine: what it writes, when it drops a write, and
//! the file another program wrote that it finds.

use super::*;
use crate::session::{TEST_WAIT, outbox};
use crate::testing::{remove, scratch};

/// Another program's write between the live save's start and its rename is taken in as a
/// newer file, not replaced: the stamp is compared again just before the rename.
#[test]
fn a_file_changed_before_the_live_save_s_rename_is_taken_in() {
    let photo = scratch("changed-before-rename");
    let path = sidecar::path_for(&photo);
    std::fs::write(&path, XML).unwrap();
    let (sent, saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    let base = crate::session::history::Base::default;
    writer.watch(Some((&path, Stamp::of(&path), base())));
    let (writer_looks, go) = slowed(&path);
    writer.write(
        path.clone(),
        "<x:xmpmeta>ours</x:xmpmeta>".to_owned(),
        1,
        false,
        base(),
    );
    writer_looks
        .recv_timeout(Duration::from_secs(10))
        .expect("the writer looks at the file before the rename");
    std::fs::write(&path, b"<x:xmpmeta>theirs, longer</x:xmpmeta>").unwrap();
    drop(go);
    writer.flush(Some(&path));
    let theirs = std::fs::read(&path).unwrap();
    assert_eq!(theirs, b"<x:xmpmeta>theirs, longer</x:xmpmeta>");
    assert!(writer.has_newer(&path), "taken in as a newer file");
    let events = saved.events();
    assert!(events.is_empty(), "{events:?}");
    remove(&photo);
}

/// A write whose file's metadata could not be read after its rename records the file's
/// stamp as it is now, so the next save compares with this write's file and is never
/// taken for another program's change and skipped.
#[test]
fn a_write_with_no_metadata_records_the_file_as_it_is() {
    let raw = scratch("no-metadata");
    let edit = raw.with_file_name("synthetic.ARW.apxmp");
    std::fs::write(&edit, b"<x:xmpmeta>one</x:xmpmeta>").unwrap();
    let before = Stamp::of(&edit);
    std::fs::write(&edit, b"<x:xmpmeta>one, longer</x:xmpmeta>").unwrap();
    let now = Stamp::of(&edit);
    assert!(now.is_some() && now != before);
    assert_eq!(written_stamp(&edit, None), now);
    assert_eq!(written_stamp(&edit, before), before);
    remove(&raw);
}

/// The writer looks at a file it wrote for its stamp before it takes the lock the
/// engine takes too, so a slow mount never holds the engine up; what it finds is still
/// what the next write compares.
#[test]
fn a_written_file_s_stamp_is_read_outside_the_lock() {
    let photo = scratch("stamp-unlocked");
    let path = sidecar::path_for(&photo);
    // Holding the bytes already, the write reads no metadata, and looks at the file.
    std::fs::write(&path, XML).unwrap();
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    let base = crate::session::history::Base::default;
    writer.watch(Some((&path, Stamp::of(&path), base())));
    let (writer_looks, go) = slowed(&path);
    writer.write(path.clone(), XML.to_owned(), 1, false, base());
    writer_looks
        .recv_timeout(Duration::from_secs(10))
        .expect("the writer looks at the file");
    assert!(writer.files.try_lock().is_ok(), "looked at under the lock");
    drop(go);
    writer.flush(Some(&path));
    let known = writer.files().known.clone();
    assert_eq!(known, Some((path.clone(), Stamp::of(&path))));
    remove(&photo);
}

/// What the writer tests write: the writer writes whatever it is given.
const XML: &str = "<x:xmpmeta/>";

fn job(path: &Path, through: u64, held: bool) -> Job {
    Job {
        path: path.to_owned(),
        xml: XML.to_owned(),
        through,
        held,
        generation: 0,
        base: Arc::default(),
    }
}

/// How a write over a sidecar as read ended, once the writer answers.
fn answered(over: mpsc::Receiver<Over>) -> Over {
    over.recv_timeout(TEST_WAIT).expect("the writer answers")
}

/// A write handed over before the live photo's newer sidecar was taken in, or another
/// photo watched, is dropped unwritten: here held up by the writer's knowledge of the
/// file, which the test holds while the file is taken.
#[test]
fn a_write_handed_over_before_a_newer_file_was_taken_is_dropped() {
    let photo = scratch("stale-generation");
    let path = sidecar::path_for(&photo);
    std::fs::write(&path, b"another program's").unwrap();
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    writer.watch(Some((
        &path,
        Stamp::of(&path),
        crate::session::history::Base::default(),
    )));
    let jobs = writer.jobs.as_ref().expect("the writer runs");
    {
        let mut files = writer.files();
        writer.lock().pending.insert(path.clone(), 1);
        let stale = Job {
            generation: files.generation(&path),
            ..job(&path, 1, false)
        };
        jobs.send(Order::Write(stale)).unwrap();
        // Taken in before the writer reaches the write.
        files.raise(&path);
    }
    writer.flush(Some(&path));
    assert_eq!(std::fs::read(&path).unwrap(), b"another program's");
    assert!(!writer.failed(&path));
    remove(&photo);
}

/// A photo that is not live is written over its sidecar as read, by its size, modified
/// time and hash, as `apertrust-cli edit` writes (decision 109): never over a file
/// another program wrote since, one that kept the size and set the time back among
/// them, nor over one that cannot be read.
#[test]
fn a_write_over_the_file_as_read_is_made_only_over_that_file() {
    let photo = scratch("write-over");
    let path = sidecar::path_for(&photo);
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    // As the job reads it, through the writer after the writes handed over before.
    let read = |writer: &Writer| {
        let mut read = writer.read(vec![path.clone()]).recv_timeout(TEST_WAIT);
        read.as_mut().unwrap().remove(0).file_stamp()
    };
    // No file as read and none since: written.
    let stamp = read(&writer);
    assert_eq!(stamp, None);
    let over = writer.write_over(path.clone(), "<ours/>".to_owned(), stamp);
    assert!(matches!(answered(over), Over::Written));
    assert_eq!(std::fs::read(&path).unwrap(), b"<ours/>");
    // As read: written.
    let stamp = read(&writer);
    let over = writer.write_over(path.clone(), XML.to_owned(), stamp);
    assert!(matches!(answered(over), Over::Written));
    assert_eq!(std::fs::read(&path).unwrap(), XML.as_bytes());
    // Another program's bytes of the same size, the modified time set back as it was.
    std::fs::write(&path, b"<ours/>").unwrap();
    let stamp = read(&writer);
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    std::fs::write(&path, b"<them/>").unwrap();
    let file = std::fs::File::options().write(true).open(&path).unwrap();
    file.set_modified(modified).unwrap();
    drop(file);
    let over = writer.write_over(path.clone(), XML.to_owned(), stamp);
    assert!(matches!(answered(over), Over::Changed));
    assert_eq!(std::fs::read(&path).unwrap(), b"<them/>");
    // No file as read, one written since.
    std::fs::remove_file(&path).unwrap();
    let stamp = read(&writer);
    std::fs::write(&path, b"<them/>").unwrap();
    let over = writer.write_over(path.clone(), XML.to_owned(), stamp);
    assert!(matches!(answered(over), Over::Changed));
    assert_eq!(std::fs::read(&path).unwrap(), b"<them/>");
    // A folder in its place, which cannot be read: nothing written over it.
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    let over = writer.write_over(path.clone(), XML.to_owned(), None);
    assert!(matches!(answered(over), Over::Failed(_)));
    assert!(path.is_dir());
    remove(&photo);
}

/// The writer's generation is kept by file (decision 109): while a write over the
/// sidecar of a photo that is not live waits, the live photo's newer file taken in and
/// another photo opened drop none of it, and only its own photo's open drops its write.
#[test]
fn another_file_s_generation_drops_no_write_over_a_file_as_read() {
    let photo = scratch("write-over-generations");
    let live = sidecar::path_for(&photo);
    let other = photo.with_file_name("other.ARW.apxmp");
    let opened = photo.with_file_name("opened.ARW.apxmp");
    let base = crate::session::history::Base::default;
    std::fs::write(&live, XML).unwrap();
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    writer.watch(Some((&live, Stamp::of(&live), base())));
    // Another program writes the live photo's sidecar, which a write finds.
    std::fs::write(&live, b"another program's, longer").unwrap();
    writer.write(live.clone(), XML.to_owned(), 1, false, base());
    writer.flush(None);
    let permit = writer.hold();
    let to_other = writer.write_over(other.clone(), XML.to_owned(), None);
    let to_opened = writer.write_over(opened.clone(), XML.to_owned(), None);
    // While they wait: the newer file taken in, then another photo opened.
    assert!(writer.take_newer(&live).is_some());
    writer.watch(Some((&opened, None, base())));
    drop(permit);
    assert!(matches!(answered(to_other), Over::Written));
    assert_eq!(std::fs::read(&other).unwrap(), XML.as_bytes());
    assert!(matches!(answered(to_opened), Over::Dropped));
    assert!(!opened.exists());
    writer.flush(None);
    assert!(writer.lock().pending.is_empty());
    remove(&photo);
}

/// A held write, as a cancel's (decision 42), is compared with the file too: one another
/// program changed is left for the engine, never taken as the file the writer knows.
#[test]
fn a_held_write_finds_another_program_s_file() {
    let photo = scratch("held-newer");
    let path = sidecar::path_for(&photo);
    std::fs::write(&path, XML).unwrap();
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    writer.watch(Some((
        &path,
        Stamp::of(&path),
        crate::session::history::Base::default(),
    )));
    std::fs::write(&path, b"another program's, longer").unwrap();
    writer.write(
        path.clone(),
        XML.to_owned(),
        1,
        true,
        crate::session::history::Base::default(),
    );
    writer.flush(None);
    assert!(writer.take_newer(&path).is_some());
    // Still compared with what the session read, so the next write finds it again.
    writer.write(
        path.clone(),
        XML.to_owned(),
        2,
        false,
        crate::session::history::Base::default(),
    );
    writer.flush(None);
    assert_eq!(std::fs::read(&path).unwrap(), b"another program's, longer");
    assert!(writer.take_newer(&path).is_some());
    remove(&photo);
}

/// An edit the file is to hold already, as a cancel hands over (decision 42), is
/// written after the file's last write failed.
#[test]
fn a_held_edit_is_written_after_a_failed_write() {
    let folder = scratch("held-failed").with_file_name("not yet");
    let path = folder.join("synthetic.ARW.apxmp");
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    writer.write(
        path.clone(),
        XML.to_owned(),
        1,
        false,
        crate::session::history::Base::default(),
    );
    writer.flush(None);
    assert!(writer.failed(&path));
    std::fs::create_dir_all(&folder).unwrap();
    writer.write(
        path.clone(),
        XML.to_owned(),
        2,
        true,
        crate::session::history::Base::default(),
    );
    writer.flush(None);
    assert!(path.exists());
    assert!(!writer.failed(&path));
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}

#[test]
fn a_held_save_hashes_the_preserved_packet_instead_of_new_serialisation() {
    let photo = scratch("held-thumbnail-hash");
    let path = sidecar::path_for(&photo);
    let original = b"<x:xmpmeta>packet from an older build</x:xmpmeta>";
    std::fs::write(&path, original).unwrap();
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    writer.watch(Some((
        &path,
        Stamp::of(&path),
        crate::session::history::Base::default(),
    )));
    writer.write(
        path.clone(),
        XML.to_owned(),
        1,
        true,
        crate::session::history::Base::default(),
    );
    writer.flush(None);
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert_eq!(
        writer.lock().saved.get(&path).map(|(hash, _, _)| *hash),
        Some(library::edit_hash(original))
    );
    remove(&photo);
}

/// The writer writes only the latest of a file's edits waiting, and a held one in place
/// of one still to write is written (decision 42). Held up in another file's write by
/// its state, which the test holds, the writer finds both of `p`'s waiting together.
#[test]
fn a_held_edit_in_place_of_one_still_to_write_is_written() {
    let photo = scratch("held-merged");
    let (q, p) = (
        photo.with_file_name("q.apxmp"),
        photo.with_file_name("p.apxmp"),
    );
    let (woken, wakes) = mpsc::channel();
    let (sent, saved) = outbox::channel(Arc::new(move || {
        let _ = woken.send(());
    }));
    let held = "<x:xmpmeta>held</x:xmpmeta>";
    let writer = Writer::start(sent);
    let jobs = writer.jobs.as_ref().expect("the writer runs");
    {
        let mut state = writer.lock();
        state.pending.insert(p.clone(), 2);
        jobs.send(Order::Write(job(&q, 1, false))).unwrap();
        // Told of q's write, the writer waits for its state.
        wakes.recv_timeout(TEST_WAIT).expect("q is written");
        jobs.send(Order::Write(job(&p, 2, false))).unwrap();
        let held = Job {
            xml: held.to_owned(),
            ..job(&p, 3, true)
        };
        jobs.send(Order::Write(held)).unwrap();
    }
    writer.flush(Some(&p));
    assert_eq!(std::fs::read_to_string(&p).unwrap(), held);
    let events = saved.events();
    let of_p: Vec<_> = (events.iter())
        .filter(|e| matches!(e, Event::Saved { path, .. } if *path == p))
        .collect();
    assert!(
        matches!(&of_p[..], [Event::Saved { through: 3, .. }]),
        "{events:?}"
    );
    remove(&photo);
}

/// The queue's orders run one at a time in the order handed over, and an edit handed over
/// while one runs is written before the next: it waits behind the order running alone, as
/// a batch's next order waits for a live photo's edit. A read handed over after an edit
/// still finds it.
#[test]
fn an_edit_goes_before_the_queue_s_orders_waiting() {
    let photo = scratch("edit-before-queue");
    let live = sidecar::path_for(&photo);
    let queued: Vec<_> = ["a", "b", "c"]
        .map(|name| photo.with_file_name(format!("{name}.ARW")))
        .into();
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    // What the writer did, in its order; the first classification held as it runs.
    let (did, done) = mpsc::channel();
    let (running, runs) = mpsc::channel();
    let (go, goes) = mpsc::channel::<()>();
    let held = Mutex::new(Some((running, goes)));
    let classified = did.clone();
    writer.on_classified(Arc::new(move || {
        let _ = classified.send("classified");
        if let Some((running, goes)) = held.lock().unwrap().take() {
            let _ = running.send(());
            let _ = goes.recv();
        }
    }));
    writer.on_saved(Arc::new(move || {
        let _ = did.send("saved");
    }));
    for photo in &queued {
        writer.classify(photo.clone(), 1);
    }
    runs.recv_timeout(TEST_WAIT).expect("the first order runs");
    let base = crate::session::history::Base::default;
    writer.write(live.clone(), XML.to_owned(), 1, false, base());
    drop(go);
    let order: Vec<_> = (0..4)
        .map(|_| done.recv_timeout(TEST_WAIT).expect("the writer goes on"))
        .collect();
    assert_eq!(order, ["classified", "saved", "classified", "classified"]);
    let classified: Vec<_> = (writer.take_classified(true).into_iter())
        .map(|(_, photo, _)| photo)
        .collect();
    assert_eq!(classified, queued);
    // A read after an edit finds it.
    let later = "<x:xmpmeta>later</x:xmpmeta>";
    writer.write(live.clone(), later.to_owned(), 2, false, base());
    let mut read = (writer.read(vec![live.clone()]).recv_timeout(TEST_WAIT)).unwrap();
    assert_eq!(read.remove(0).xml().unwrap().as_deref(), Some(later));
    remove(&photo);
}

/// An edit handed over while the live photo's save is under way, with a queued order taken
/// with that save, is written before the order starts: edits are written until none is
/// waiting, so a close never waits for its photo's edit behind a batch's slow write.
#[test]
fn an_edit_handed_over_during_a_save_goes_before_the_queue_s_order() {
    let photo = scratch("edit-during-save");
    let live = sidecar::path_for(&photo);
    let other = photo.with_file_name("other.ARW.apxmp");
    std::fs::write(&live, XML).unwrap();
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    let base = crate::session::history::Base::default;
    writer.watch(Some((&live, Stamp::of(&live), base())));
    let (save_looks, save_goes) = slowed(&live);
    let (order_looks, order_goes) = slowed(&other);
    // The first save and the queued order taken together, the save then held.
    let permit = writer.hold();
    writer.write(
        live.clone(),
        "<x:xmpmeta>first</x:xmpmeta>".to_owned(),
        1,
        false,
        base(),
    );
    let over = writer.write_over(other.clone(), XML.to_owned(), None);
    drop(permit);
    save_looks
        .recv_timeout(TEST_WAIT)
        .expect("the writer looks at the live file");
    let second = "<x:xmpmeta>second</x:xmpmeta>";
    writer.write(live.clone(), second.to_owned(), 2, false, base());
    drop(save_goes);
    order_looks
        .recv_timeout(TEST_WAIT)
        .expect("the queued order starts");
    let on_disk = std::fs::read_to_string(&live).unwrap();
    drop(order_goes);
    assert_eq!(on_disk, second, "the queued order started before the edit");
    assert!(matches!(answered(over), Over::Written));
    writer.flush(None);
    remove(&photo);
}

/// Sidecars of `count` photos beside `photo`, each holding `xml`, as an export's snapshot
/// reads them.
fn sidecars(photo: &Path, count: usize, xml: &str) -> Vec<PathBuf> {
    let paths: Vec<_> = (0..count)
        .map(|n| sidecar::path_for(&photo.with_file_name(format!("{n}.ARW"))))
        .collect();
    for path in &paths {
        std::fs::write(path, xml).unwrap();
    }
    paths
}

/// What each sidecar a read answered with holds.
fn held(read: Vec<Snapshot>) -> Vec<Option<String>> {
    read.into_iter().map(|read| read.xml().unwrap()).collect()
}

/// A snapshot of many sidecars is read one a turn (#1062): a close's classification, handed
/// over after it, goes before its last sidecar's read, not behind every one, as the next
/// photo's read does, the queue running in its order. The classification marks the last
/// sidecar as it runs, as another program would, which the snapshot finds only where it
/// reads that sidecar later.
#[test]
fn a_close_goes_between_a_snapshot_s_reads() {
    let photo = scratch("snapshot-between");
    let paths = sidecars(&photo, 8, XML);
    let last = paths.last().unwrap().clone();
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    let marked = "<x:xmpmeta>after the close</x:xmpmeta>";
    writer.on_classified(Arc::new(move || {
        std::fs::write(&last, marked).unwrap();
    }));
    let permit = writer.hold();
    let snapshot = writer.read(paths.clone());
    writer.classify(photo.with_file_name("closed.ARW"), 1);
    drop(permit);
    let snapshot = snapshot
        .recv_timeout(TEST_WAIT)
        .expect("the snapshot is read");
    let held = held(snapshot);
    assert_eq!(held[0].as_deref(), Some(XML));
    assert_eq!(
        held.last().unwrap().as_deref(),
        Some(marked),
        "the close waited behind the snapshot's last read"
    );
    assert_eq!(writer.take_classified(true).len(), 1);
    remove(&photo);
}

/// A snapshot read one sidecar a turn still holds each as it was when its first was read
/// (D12, decision 56's "none after"): an edit and a write over a file as read, handed over
/// once it has begun, are written only after the snapshot has read their files. A read
/// handed over after them finds them.
#[test]
fn a_snapshot_holds_each_sidecar_as_it_began() {
    let photo = scratch("snapshot-as-begun");
    let paths = sidecars(&photo, 8, XML);
    let (edited, batched) = (paths[5].clone(), paths[6].clone());
    let (sent, _saved) = outbox::channel(Arc::new(|| {}));
    let writer = Writer::start(sent);
    let mut as_read = (writer.read(vec![batched.clone()]).recv_timeout(TEST_WAIT)).unwrap();
    let stamp = as_read.remove(0).file_stamp();
    // The snapshot begun, then the writer held in a classification handed over after it.
    let (running, runs) = mpsc::channel();
    let (go, goes) = mpsc::channel::<()>();
    let held_up = Mutex::new(Some((running, goes)));
    writer.on_classified(Arc::new(move || {
        if let Some((running, goes)) = held_up.lock().unwrap().take() {
            let _ = running.send(());
            let _ = goes.recv();
        }
    }));
    let permit = writer.hold();
    let snapshot = writer.read(paths.clone());
    writer.classify(photo.with_file_name("closed.ARW"), 1);
    drop(permit);
    runs.recv_timeout(TEST_WAIT)
        .expect("the snapshot has begun");
    let (edit, batch) = (
        "<x:xmpmeta>edit</x:xmpmeta>",
        "<x:xmpmeta>batch</x:xmpmeta>",
    );
    let base = crate::session::history::Base::default;
    writer.write(edited.clone(), edit.to_owned(), 1, false, base());
    let over = writer.write_over(batched.clone(), batch.to_owned(), stamp);
    drop(go);
    let snapshot = snapshot
        .recv_timeout(TEST_WAIT)
        .expect("the snapshot is read");
    assert!(matches!(answered(over), Over::Written));
    writer.flush(None);
    assert_eq!(held(snapshot), vec![Some(XML.to_owned()); paths.len()]);
    let later = (writer.read(vec![edited, batched]).recv_timeout(TEST_WAIT)).unwrap();
    assert_eq!(held(later), [Some(edit.to_owned()), Some(batch.to_owned())]);
    remove(&photo);
}
