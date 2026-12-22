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

//! A card coming in, with no GPU: the watch's reads and their changes, each card come in
//! counted by a job and told in, and one gone told out, its count cancelled.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use apertrust_base::variables::Places;

use super::*;
use crate::session::{TEST_WAIT, outbox};
use crate::testing::Hold;

/// A card at `point`, or a drive where not `card`.
fn volume(name: &str, point: &Path, card: bool) -> Volume {
    Volume {
        name: name.to_owned(),
        mount_point: point.to_owned(),
        card,
        removable: true,
        available: 0,
        total: 64,
        id: None,
    }
}

/// A reader of the volumes `mounted` holds, every 5 ms.
fn reader(mounted: &Arc<Mutex<Vec<Volume>>>) -> Reader {
    let mounted = Arc::clone(mounted);
    Reader {
        read: Arc::new(move || Some(mounted.lock().unwrap().clone())),
        period: Duration::from_millis(5),
        hold: None,
    }
}

/// The next change the reading thread sends.
fn next(inbox: &mpsc::Receiver<Inbox>) -> (u64, CardChanges) {
    match inbox.recv_timeout(TEST_WAIT) {
        Ok(Inbox::Cards { watch, changes }) => (watch, changes),
        Ok(_) => panic!("not the cards"),
        Err(error) => panic!("no change: {error}"),
    }
}

/// The watch reads the volumes at once, telling the cards in already as come in, then as
/// they come and go, a drive never; ended, its thread stops reading and lets go of the
/// inbox.
#[test]
fn the_watch_tells_the_cards_as_they_come_and_go_until_it_ends() {
    let (card, drive) = (
        Path::new("/Volumes/EOS_DIGITAL"),
        Path::new("/Volumes/Backup"),
    );
    let mounted = Arc::new(Mutex::new(vec![
        volume("EOS_DIGITAL", card, true),
        volume("Backup", drive, false),
    ]));
    let (sent, inbox) = mpsc::channel();
    let watch = Watch::start(7, Trees::default(), &reader(&mounted), sent, Vec::new()).unwrap();
    let (number, changes) = next(&inbox);
    assert_eq!(number, 7);
    assert_eq!(changes.came, [volume("EOS_DIGITAL", card, true)]);
    assert!(changes.gone.is_empty());

    mounted.lock().unwrap().retain(|volume| !volume.card);
    let (_, changes) = next(&inbox);
    assert!(changes.came.is_empty());
    assert_eq!(changes.gone, [card.to_owned()]);
    mounted.lock().unwrap().clear();

    drop(watch);
    let deadline = Instant::now() + TEST_WAIT;
    loop {
        match inbox.recv_timeout(Duration::from_millis(50)) {
            Err(RecvTimeoutError::Disconnected) => break,
            Ok(_) => panic!("a change of a drive, or after the watch ended"),
            Err(RecvTimeoutError::Timeout) => assert!(Instant::now() < deadline),
        }
    }
}

/// A read of the volumes that does not come, as where a share hangs, tells no card gone,
/// and the card still in when a read comes again is not told come in again; a card going
/// after is told out.
#[test]
fn a_read_that_does_not_come_tells_no_card_gone() {
    let card = Path::new("/Volumes/EOS_DIGITAL");
    let mounted = Arc::new(Mutex::new(Some(vec![volume("EOS_DIGITAL", card, true)])));
    let reading = Arc::clone(&mounted);
    let reader = Reader {
        read: Arc::new(move || reading.lock().unwrap().clone()),
        period: Duration::from_millis(5),
        hold: None,
    };
    let (sent, inbox) = mpsc::channel();
    let _watch = Watch::start(7, Trees::default(), &reader, sent, Vec::new()).unwrap();
    assert_eq!(next(&inbox).1.came, [volume("EOS_DIGITAL", card, true)]);

    // Reads that do not come, some 20 periods of them, then the card read in again.
    *mounted.lock().unwrap() = None;
    assert!(matches!(
        inbox.recv_timeout(Duration::from_millis(100)),
        Err(RecvTimeoutError::Timeout)
    ));
    *mounted.lock().unwrap() = Some(vec![volume("EOS_DIGITAL", card, true)]);
    assert!(matches!(
        inbox.recv_timeout(Duration::from_millis(100)),
        Err(RecvTimeoutError::Timeout)
    ));

    *mounted.lock().unwrap() = Some(Vec::new());
    let (_, changes) = next(&inbox);
    assert!(changes.came.is_empty());
    assert_eq!(changes.gone, [card.to_owned()]);
}

/// A card of two raws, one of them imported before into `Apertrust` beside it, in a
/// scratch folder of its own, removed as it is dropped.
struct Card {
    dir: PathBuf,
}

impl Card {
    fn new(name: &str) -> Card {
        let dir =
            (std::env::temp_dir()).join(format!("apertrust-cards-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let photos = dir.join("card/DCIM/100CANON");
        let shoot = dir.join("Apertrust/20261128");
        for folder in [&photos, &shoot] {
            fs::create_dir_all(folder).unwrap();
        }
        fs::write(photos.join("IMG_0001.CR2"), b"raw number 1").unwrap();
        fs::write(photos.join("IMG_0002.CR2"), b"raw number 2").unwrap();
        fs::write(shoot.join("IMG_0001.CR2"), b"raw number 1").unwrap();
        Card { dir }
    }

    fn volume(&self) -> Volume {
        volume("EOS_DIGITAL", &self.dir.join("card"), true)
    }

    fn trees(&self) -> Trees {
        let pattern = self.dir.join("Apertrust");
        let pattern = pattern.to_string_lossy().replace('\\', "/");
        Trees {
            base_folder: pattern.clone(),
            default_folder: pattern,
            places: Places::default(),
        }
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// The session's jobs, the events they send drained, and a wake for each.
fn jobs() -> (Jobs, outbox::Drain, mpsc::Receiver<()>) {
    let (woken, wakes) = mpsc::channel();
    let (outbox, drain) = outbox::channel(Arc::new(move || {
        let _ = woken.send(());
    }));
    let (inbox, _) = mpsc::channel();
    (Jobs::start(outbox, inbox), drain, wakes)
}

/// A watch with no reading thread, counting against `card`'s trees, its counts held by
/// `hold`, and the session's jobs its events go out through.
fn watching(card: &Card, hold: Option<Hold>) -> (Watch, Jobs, outbox::Drain, mpsc::Receiver<()>) {
    let (jobs, drain, wakes) = jobs();
    let watch = Watch {
        number: 7,
        trees: card.trees(),
        hold,
        _stop: mpsc::channel().0,
        cards: HashMap::new(),
        inherited: Vec::new(),
        unread: Arc::default(),
    };
    (watch, jobs, drain, wakes)
}

/// Waits for `job` to end and go.
fn ended(jobs: &Jobs, job: JobId) {
    let deadline = Instant::now() + TEST_WAIT;
    while jobs.control.state(job).is_some() {
        assert!(Instant::now() < deadline, "the count ends");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The library's events sent until one `last` holds.
fn until(
    drain: &outbox::Drain,
    wakes: &mpsc::Receiver<()>,
    last: impl Fn(&LibraryEvent) -> bool,
) -> Vec<LibraryEvent> {
    let mut events = Vec::new();
    loop {
        wakes.recv_timeout(TEST_WAIT).expect("an event");
        events.extend(drain.events().into_iter().filter_map(|event| match event {
            Event::Library(event) => Some(event),
            _ => None,
        }));
        if events.iter().any(&last) {
            return events;
        }
    }
}

/// A card come in is counted by a job with no progress, so no job event shows it, and told
/// in with its photos not imported before; gone, it is told out. A change of a watch ended
/// is dropped.
#[test]
fn a_card_come_in_is_counted_and_told_out_as_it_goes() {
    let card = Card::new("counted");
    let (mut watch, mut jobs, drain, wakes) = watching(&card, None);
    let fingerprints = Arc::default();
    let came = CardChanges {
        came: vec![card.volume()],
        gone: Vec::new(),
    };
    watch.changed(6, came.clone(), &mut jobs, &fingerprints);
    watch.changed(7, came, &mut jobs, &fingerprints);
    let events = until(&drain, &wakes, |e| matches!(e, LibraryEvent::CardIn { .. }));
    let mount_point = card.volume().mount_point;
    assert_eq!(
        events,
        [LibraryEvent::CardIn {
            mount_point: mount_point.clone(),
            name: "EOS_DIGITAL".to_owned(),
            new: 1,
        }]
    );
    let gone = CardChanges {
        came: Vec::new(),
        gone: vec![mount_point.clone()],
    };
    watch.changed(7, gone, &mut jobs, &fingerprints);
    let events = until(&drain, &wakes, |e| {
        matches!(e, LibraryEvent::CardOut { .. })
    });
    assert_eq!(events, [LibraryEvent::CardOut { mount_point }]);
    watch.end(&jobs);
}

/// A card gone while it is counted has its count cancelled: it is told out, never in.
#[test]
fn a_card_gone_while_it_is_counted_is_never_told_in() {
    let card = Card::new("gone");
    let (hold, begun, permit) = Hold::new();
    let (mut watch, mut jobs, drain, wakes) = watching(&card, Some(hold));
    let fingerprints = Arc::default();
    let came = CardChanges {
        came: vec![card.volume()],
        gone: Vec::new(),
    };
    watch.changed(7, came, &mut jobs, &fingerprints);
    begun.recv_timeout(TEST_WAIT).expect("the count begins");
    let mount_point = card.volume().mount_point;
    let job = watch.cards[&mount_point].job;
    let gone = CardChanges {
        came: Vec::new(),
        gone: vec![mount_point.clone()],
    };
    watch.changed(7, gone, &mut jobs, &fingerprints);
    drop(permit);
    ended(&jobs, job);
    let events = until(&drain, &wakes, |e| {
        matches!(e, LibraryEvent::CardOut { .. })
    });
    assert_eq!(events, [LibraryEvent::CardOut { mount_point }]);
    assert!(drain.events().is_empty());
    assert!(watch.cards.is_empty());
}

/// A watch replacing another tells out the cards the one before knew that are gone by its
/// first read, though it never counted them, and counts every card still in again.
#[test]
fn a_card_gone_between_two_watches_is_told_out() {
    let card = Card::new("between");
    let pulled = PathBuf::from("/Volumes/NIKON");
    let mounted = Arc::new(Mutex::new(vec![card.volume()]));
    let (sent, inbox) = mpsc::channel();
    let was_in = vec![pulled.clone(), card.volume().mount_point];
    let reading = Watch::start(7, card.trees(), &reader(&mounted), sent, was_in).unwrap();
    let (number, changes) = next(&inbox);
    assert_eq!(number, 7);
    assert_eq!(changes.came, [card.volume()]);
    assert_eq!(changes.gone, std::slice::from_ref(&pulled));
    drop(reading);
    let (mut watch, mut jobs, drain, wakes) = watching(&card, None);
    watch.changed(7, changes, &mut jobs, &Arc::default());
    let events = until(&drain, &wakes, |e| matches!(e, LibraryEvent::CardIn { .. }));
    assert_eq!(
        events,
        [
            LibraryEvent::CardOut {
                mount_point: pulled
            },
            LibraryEvent::CardIn {
                mount_point: card.volume().mount_point,
                name: "EOS_DIGITAL".to_owned(),
                new: 1,
            },
        ]
    );
    watch.end(&jobs);
}

/// A watch replaced before its first read reaches the engine thread hands on the cards it
/// inherited, so the next still tells out one gone; once its read has, the cards it knows.
#[test]
fn the_cards_inherited_are_handed_on_until_a_read_settles_them() {
    let card = Card::new("handed");
    let pulled = PathBuf::from("/Volumes/NIKON");
    let mounted = Arc::new(Mutex::new(vec![card.volume()]));
    let (sent, inbox) = mpsc::channel();
    let was_in = vec![pulled.clone(), card.volume().mount_point];
    let unread = Watch::start(7, card.trees(), &reader(&mounted), sent, was_in.clone()).unwrap();
    assert_eq!(unread.cards_in(), was_in, "no read has reached it");
    let (_, changes) = next(&inbox);
    drop(unread);
    let (mut watch, mut jobs, drain, wakes) = watching(&card, None);
    watch.inherited.clone_from(&was_in);
    watch.changed(7, changes, &mut jobs, &Arc::default());
    until(&drain, &wakes, |e| matches!(e, LibraryEvent::CardIn { .. }));
    assert_eq!(watch.cards_in(), [card.volume().mount_point]);
    watch.end(&jobs);
}

/// A count that could not read its card, its `DCIM` not yet readable, tells nothing, and
/// the next read tells the card come in again while it is in, so it is counted again and
/// told in once it can be read; a card counted is not counted again.
#[test]
fn a_count_that_could_not_read_its_card_is_tried_again() {
    let card = Card::new("again");
    let (dcim, later) = (card.dir.join("card/DCIM"), card.dir.join("card/later"));
    fs::rename(&dcim, &later).unwrap();
    let mounted = Arc::new(Mutex::new(vec![card.volume()]));
    let (sent, inbox) = mpsc::channel();
    let mut watch = Watch::start(7, card.trees(), &reader(&mounted), sent, Vec::new()).unwrap();
    let (mut jobs, drain, _wakes) = jobs();
    let (fingerprints, mount_point) = (Arc::default(), card.volume().mount_point);
    let mut counts = 0;
    let told = loop {
        let (number, changes) = next(&inbox);
        assert_eq!(changes.came, [card.volume()]);
        assert!(changes.gone.is_empty());
        watch.changed(number, changes, &mut jobs, &fingerprints);
        ended(&jobs, watch.cards[&mount_point].job);
        counts += 1;
        if counts == 1 {
            assert!(
                drain.events().is_empty(),
                "a count that could not read its card"
            );
            fs::rename(&later, &dcim).unwrap();
        }
        let events = drain.events();
        if !events.is_empty() {
            break events;
        }
    };
    assert!(counts >= 2);
    assert!(matches!(
        told.as_slice(),
        [Event::Library(LibraryEvent::CardIn { new: 1, .. })]
    ));
    assert!(watch.unread.lock().unwrap().is_empty());
    std::thread::sleep(Duration::from_millis(50));
    assert!(
        inbox.try_recv().is_err(),
        "a card counted is not counted again"
    );
    watch.end(&jobs);
}
