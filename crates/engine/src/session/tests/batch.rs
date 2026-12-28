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

//! A style on several photos (decision 109): one `ApplyStyle` naming them, one batch on
//! every photo it changes, the active one at once and the others by the `apply-style` job,
//! each routed by the engine thread, which the tests stand in for by pumping its inbox.

use apertrust_tools::processing::vignetting::Vignetting;

use super::*;
use crate::history::{BatchId, Log, StepSource};

/// `ApplyStyle` of Warm film, Grain at `strength`, on `photos`.
fn warm(strength: f32, photos: &[PathBuf]) -> Command {
    Command::ApplyStyle {
        name: "Warm film".to_owned(),
        file: "Warm film.apstyle".to_owned(),
        mode: StyleMode::Append,
        tools: vec![("grain".to_owned(), on("strength", strength))],
        photos: photos.to_vec(),
    }
}

/// Cool film, Soften at `amount`, on the active photo alone.
fn cool(amount: f32) -> Command {
    Command::ApplyStyle {
        name: "Cool film".to_owned(),
        file: "Cool film.apstyle".to_owned(),
        mode: StyleMode::Append,
        tools: vec![("soften".to_owned(), on("mix", amount))],
        photos: Vec::new(),
    }
}

/// `count` raws beside `active`, each a file on the disk, as `<name><n>.ARW`.
fn photos(active: &Path, name: &str, count: usize) -> Vec<PathBuf> {
    (0..count)
        .map(|n| {
            let photo = active.with_file_name(format!("{name}{n}.ARW"));
            std::fs::write(&photo, b"a raw").unwrap();
            photo
        })
        .collect()
}

/// The log the sidecar beside `photo` holds, none where there is no sidecar.
fn saved_log(photo: &Path) -> Log {
    let path = sidecar::path_for(photo);
    match path.exists() {
        true => sidecar::read(&path, OPERATIONS, TOOLS, &[]).unwrap().log,
        false => Log::default(),
    }
}

/// The batches a log's steps of source Style are in, in order, each once.
fn batches(log: &Log) -> Vec<BatchId> {
    let mut batches = Vec::new();
    for step in log.steps() {
        if let (StepSource::Style, Some(batch)) = (step.source, step.batch)
            && batches.last() != Some(&batch)
        {
            batches.push(batch);
        }
    }
    batches
}

/// The engine thread's inbox pumped, the batches' photos routed as it routes them, until
/// the job's `Ended` comes; every event heard, the outbox's among them.
pub(super) fn until_ended(driven: &mut Driven) -> Vec<Event> {
    let mut heard = Vec::new();
    let deadline = Instant::now() + TEST_WAIT;
    loop {
        heard.extend(driven.pump_for(Duration::from_millis(10)));
        heard.extend(driven.saved.events());
        if ended(&heard).is_some() {
            return heard;
        }
        assert!(Instant::now() < deadline, "the batch ends: {heard:?}");
    }
}

/// The next photo a batch's job hands the engine thread, not yet routed; what else arrives
/// meanwhile taken in.
fn next_route(driven: &mut Driven) -> crate::session::batch::Route {
    loop {
        match driven
            .inbox
            .recv_timeout(TEST_WAIT)
            .expect("a photo handed over")
        {
            Inbox::Route(route) => return *route,
            Inbox::Open(stage) => {
                driven.engine.stage(*stage);
            }
            Inbox::Task(waiting) => driven.engine.jobs.background.add(waiting),
            _ => {}
        }
    }
}

/// The batch's `Ended` among `events`.
pub(super) fn ended(events: &[Event]) -> Option<&BatchEvent> {
    events.iter().find_map(|event| match event {
        Event::Batch(ended @ BatchEvent::Ended { .. }) => Some(ended),
        _ => None,
    })
}

/// The photos the batch's `Changed` events name, in order.
fn changed(events: &[Event]) -> Vec<PathBuf> {
    (events.iter())
        .filter_map(|event| match event {
            Event::Batch(BatchEvent::Changed { photo, .. }) => Some(photo.clone()),
            _ => None,
        })
        .collect()
}

/// A style on three photos, one of them open: the open one changed in the command's turn,
/// the two others by the job, all three sidecars holding the style's steps in one batch,
/// the job quiet, and the batch's `Ended` naming all three.
#[test]
fn a_style_on_three_photos_one_open_is_one_batch_in_three_sidecars() {
    let active = scratch("batch-three");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let named = [vec![active.clone()], others.clone()].concat();
    let events = driven.run([warm(40.0, &named)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    // The active photo at once: its change in the turn, its batch on its log.
    assert_eq!(changed(&events), std::slice::from_ref(&active));
    let open = driven.engine.open.as_ref().unwrap();
    let ours = batches(open.history.log());
    assert_eq!(ours.len(), 1);
    let heard = until_ended(&mut driven);
    let added = heard.iter().find_map(|event| match event {
        Event::Job {
            event: JobEvent::Added { kind, quiet, .. },
            ..
        } => Some((*kind, *quiet)),
        _ => None,
    });
    assert_eq!(added, Some(("apply-style", true)));
    assert_eq!(changed(&heard), others);
    driven.writes();
    for photo in &named {
        assert_eq!(batches(&saved_log(photo)), ours, "{}", photo.display());
    }
    let Some(BatchEvent::Ended {
        batch,
        changed,
        skipped,
        cancelled,
        action,
        ..
    }) = ended(&heard)
    else {
        unreachable!()
    };
    assert_eq!(*batch, ours[0]);
    assert_eq!((changed.len(), skipped.len()), (3, 0));
    assert_eq!((*cancelled, *action), (false, BatchAction::Applied));
    remove(&active);
}

/// A photo a batch's job hands over as the device is lost is routed all the same, to the
/// writer, since no live photo takes it, and the batch ends (decision 145).
#[test]
fn a_batch_photo_handed_over_as_the_device_is_lost_is_still_routed() {
    let active = scratch("batch-lost");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "lost", 2);
    let named = [vec![active.clone()], others.clone()].concat();
    let events = driven.run([warm(40.0, &named)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    // The first photo handed over, held for the engine thread's next turn.
    let route = next_route(&mut driven);
    driven.engine.batches.routes.push(route);
    driven.gpu.device.destroy();
    let _ = driven.gpu.device.poll(wgpu::PollType::Poll);
    let reason = driven.gpu.lost().expect("the device is lost").to_owned();
    let taken = driven.engine.applied + 1;
    driven.engine.device_lost(&reason, 1, taken);
    assert!(driven.engine.batches.routes.is_empty());
    // The job is answered, and goes on to the end.
    let heard = until_ended(&mut driven);
    assert!(ended(&heard).is_some(), "{heard:?}");
    remove(&active);
}

/// A photo whose edit opens for viewing only, a newer Apertrust's, is skipped and named,
/// its file untouched; the others change, and the command is not refused.
#[test]
fn a_view_only_photo_is_skipped_and_named() {
    let active = scratch("batch-view-only");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let newer = sidecar::to_xml(&Edit::default(), OPERATIONS, TOOLS, "9.0.0")
        .replace(r#"apertrust:version="1""#, r#"apertrust:version="3""#);
    let view_only = sidecar::path_for(&others[0]);
    std::fs::write(&view_only, &newer).unwrap();
    let events = driven.run([warm(40.0, &others)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended {
        changed, skipped, ..
    }) = ended(&heard)
    else {
        unreachable!()
    };
    assert_eq!(changed, &others[1..]);
    assert!(
        matches!(&skipped[..], [(photo, Skip::ViewOnly(_))] if *photo == others[0]),
        "{skipped:?}"
    );
    assert_eq!(std::fs::read_to_string(&view_only).unwrap(), newer);
    remove(&active);
}

/// A rating of photos on a camera card skips each of them, the card named, and writes
/// nothing on it (decision 85).
#[test]
fn photos_on_a_camera_card_are_skipped_and_named() {
    let active = scratch("batch-card-active");
    let card = Card::new("batch-card");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&card.photo, "other", 2);
    let before = card.files();
    let rate = Command::Rate {
        photos: others.clone(),
        change: RatingChange::Stars(2),
    };
    let events = driven.run([rate]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended {
        changed, skipped, ..
    }) = ended(&heard)
    else {
        unreachable!()
    };
    assert!(changed.is_empty(), "{changed:?}");
    let card_named = |skip: &Skip| {
        matches!(skip, Skip::ViewOnly(view_only)
            if view_only.reason == sidecar::Reason::Card("EOS_DIGITAL".to_owned()))
    };
    let named: Vec<&PathBuf> = (skipped.iter())
        .filter(|(_, skip)| card_named(skip))
        .map(|(photo, _)| photo)
        .collect();
    assert_eq!(named, others.iter().collect::<Vec<_>>(), "{skipped:?}");
    assert_eq!(card.files(), before);
    remove(&active);
}

/// 200 photos, the job's progress counting them, cancelled midway: the ten handed over keep
/// the batch, all in one, and the rest are untouched, the eleventh's route among them.
#[test]
fn a_batch_cancelled_midway_keeps_the_photos_done_in_one_batch() {
    let active = scratch("batch-cancel");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 200);
    let events = driven.run([warm(40.0, &others)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let deadline = Instant::now() + TEST_WAIT;
    let job = loop {
        assert!(Instant::now() < deadline, "the job is added");
        let heard = driven.saved.events();
        let added = heard.iter().find_map(|event| match event {
            Event::Job {
                event: JobEvent::Added { job, progress, .. },
                ..
            } => Some((*job, progress.total)),
            _ => None,
        });
        if let Some((job, total)) = added {
            assert_eq!(total, Some(200));
            break job;
        }
    };
    // Ten photos routed, then the cancel while the job holds the eleventh's route, which
    // it then hands over too late.
    for _ in 0..10 {
        let route = next_route(&mut driven);
        driven.engine.batches.routes.push(route);
        driven.engine.take_routes();
    }
    let eleventh = next_route(&mut driven);
    driven.run([Command::CancelJob { job }]);
    driven.engine.batches.routes.push(eleventh);
    driven.engine.take_routes();
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended {
        batch,
        changed,
        cancelled,
        ..
    }) = ended(&heard)
    else {
        unreachable!()
    };
    assert!(*cancelled);
    assert_eq!(changed, &others[..10]);
    driven.writes();
    for photo in &others {
        let found = batches(&saved_log(photo));
        match changed.contains(photo) {
            true => assert_eq!(found, [*batch], "{}", photo.display()),
            false => assert!(found.is_empty(), "{}", photo.display()),
        }
    }
    remove(&active);
}

/// A photo opened while the job runs, before it is reached, is changed live, as the active
/// photo is, once; and a style applied there before the batch reached it lands after the
/// batch's, as on every other photo where both land.
#[test]
fn a_photo_opened_during_the_job_takes_the_batch_before_a_later_style() {
    let active = scratch("batch-opened");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    driven.run([warm(40.0, &others)]);
    // The job holds its first photo's route; the second, not reached, opens.
    let first = next_route(&mut driven);
    driven.open(&others[1]);
    let events = driven.run([cool(30.0)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(changed(&events), std::slice::from_ref(&others[1]));
    let log = driven.engine.open.as_ref().unwrap().history.log().clone();
    let notes: Vec<_> = (log.steps().iter())
        .filter(|step| step.source == StepSource::Style)
        .map(|step| step.note.clone())
        .collect();
    assert_eq!(
        notes,
        [
            Some(crate::history::Note::style("Warm film")),
            Some(crate::history::Note::style("Cool film"))
        ]
    );
    driven.engine.batches.routes.push(first);
    driven.engine.take_routes();
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended { changed, .. }) = ended(&heard) else {
        unreachable!()
    };
    // The open one by the engine thread first, then the first by the job.
    assert_eq!(changed, &[others[1].clone(), others[0].clone()]);
    // Reached live already: the job left it, the batch on it once.
    let log = driven.engine.open.as_ref().unwrap().history.log().clone();
    assert_eq!(batches(&log).len(), 2);
    remove(&active);
}

/// A file another program changes between the job's read and its write is not written
/// over: the job reads it again and lays the batch on what it holds.
#[test]
fn a_file_changed_between_its_read_and_its_write_is_read_again() {
    let active = scratch("batch-changed");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 1);
    driven.run([warm(40.0, &others)]);
    let route = next_route(&mut driven);
    // Another program's edit, Vignetting on, written after the job read the file.
    let mut edit = Edit::default();
    let image = testing::image();
    (edit.set_tool(
        &Vignetting,
        &on("size", 50.0),
        &image,
        &Base::new(OPERATIONS, &image),
    ))
    .unwrap();
    let xml = sidecar::to_xml(&edit, OPERATIONS, TOOLS, BUILD);
    std::fs::write(sidecar::path_for(&others[0]), xml).unwrap();
    driven.engine.batches.routes.push(route);
    driven.engine.take_routes();
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended {
        changed, skipped, ..
    }) = ended(&heard)
    else {
        unreachable!()
    };
    assert_eq!((changed, skipped.len()), (&others, 0));
    let log = saved_log(&others[0]);
    let fold = log.fold();
    assert!(fold.tool("vignetting").is_some(), "{log:?}");
    assert!(fold.tool("grain").is_some(), "{log:?}");
    assert_eq!(batches(&log).len(), 1);
    remove(&active);
}

/// With only the active photo named there is no job: its `Ended` comes in the command's
/// turn; a value it refuses skips it, named, and the command is not refused.
#[test]
fn the_active_photo_alone_ends_in_the_turn_and_a_refusal_skips_it() {
    let active = scratch("batch-alone");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let events = driven.run([warm(40.0, std::slice::from_ref(&active))]);
    let Some(BatchEvent::Ended { changed, .. }) = ended(&events) else {
        panic!("{events:?}")
    };
    assert_eq!(changed, std::slice::from_ref(&active));
    let refused = Command::ApplyStyle {
        name: "Odd".to_owned(),
        file: "Odd.apstyle".to_owned(),
        mode: StyleMode::Append,
        tools: vec![("nothing".to_owned(), on("mix", 1.0))],
        photos: vec![active.clone()],
    };
    let events = driven.run([refused]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let Some(BatchEvent::Ended { skipped, .. }) = ended(&events) else {
        panic!("{events:?}")
    };
    assert!(
        matches!(&skipped[..], [(photo, Skip::Refused(_))] if *photo == active),
        "{skipped:?}"
    );
    remove(&active);
}

/// Each list a command names, routed against the photo open, and whether a batch may start
/// then, in `state`.
fn routes(driven: &Driven, state: &str, may_batch: bool, table: &[(&[&Path], PhotoRoute)]) {
    assert_eq!(driven.engine.may_batch().is_ok(), may_batch, "{state}");
    for (photos, route) in table {
        let photos: Vec<PathBuf> = photos.iter().map(|photo| photo.to_path_buf()).collect();
        let routed = driven.engine.route_photos(&photos);
        assert_eq!(routed, *route, "{state}: {photos:?}");
    }
}

/// Which photos a command naming photos reaches (decision 109), in each state of the active
/// photo: none open, live, opening before its history is read, and opening after it, its
/// decode not done, when a batch is refused whole.
#[test]
fn the_photos_a_command_names_are_routed_against_the_open_photo() {
    let active = scratch("batch-routes");
    let others = photos(&active, "other", 1);
    let (a, o) = (active.as_path(), others[0].as_path());
    let batch = |active| PhotoRoute::Batch { active };
    let mut driven = Driven::new(TOOLS);
    let none_open: &[(&[&Path], _)] = &[
        (&[], PhotoRoute::Unnamed),
        (&[a], batch(false)),
        (&[a, o], batch(false)),
    ];
    routes(&driven, "none open", true, none_open);
    driven.open(&active);
    let live: &[(&[&Path], _)] = &[
        (&[], PhotoRoute::Unnamed),
        (&[a], PhotoRoute::Active),
        (&[a, a], PhotoRoute::Active),
        (&[a, o], batch(true)),
        (&[o, a], batch(true)),
        (&[o], batch(false)),
    ];
    routes(&driven, "live", true, live);
    let (hold, begun, permit) = crate::testing::Hold::new();
    driven.run([Command::Test(TestCommand::HoldDecode(hold))]);
    driven.run([Command::Open(o.to_owned())]);
    let unread: &[(&[&Path], _)] = &[
        (&[], PhotoRoute::Unnamed),
        (&[o], batch(false)),
        (&[o, a], batch(false)),
    ];
    routes(&driven, "opening, its history unread", false, unread);
    driven.pump(|_, events| events.iter().any(|e| matches!(e, Event::History(_))));
    begun.recv_timeout(TEST_WAIT).expect("the decode begins");
    let read: &[(&[&Path], _)] = &[
        (&[], PhotoRoute::Unnamed),
        (&[o], PhotoRoute::Active),
        (&[o, a], batch(true)),
        (&[a], batch(false)),
    ];
    routes(&driven, "opening, its history read", false, read);
    permit.send(()).unwrap();
    driven.settle();
    remove(&active);
}

/// One batch job at a time, in the order sent: a second batch on the same photo waits for
/// the first, so its steps land after the first's.
#[test]
fn batch_jobs_run_one_at_a_time_in_the_order_sent() {
    let active = scratch("batch-lane");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 1);
    driven.run([warm(40.0, &others)]);
    let faded = Command::ApplyStyle {
        name: "Faded".to_owned(),
        file: "Faded.apstyle".to_owned(),
        mode: StyleMode::Append,
        tools: vec![("soften".to_owned(), on("mix", 20.0))],
        photos: others.clone(),
    };
    driven.run([faded]);
    let mut heard = until_ended(&mut driven);
    while (heard.iter())
        .filter(|event| matches!(event, Event::Batch(BatchEvent::Ended { .. })))
        .count()
        < 2
    {
        heard.extend(until_ended(&mut driven));
    }
    let styles: Vec<_> = (heard.iter())
        .filter_map(|event| match event {
            Event::Batch(BatchEvent::Ended { what, batch, .. }) => Some((what.clone(), *batch)),
            _ => None,
        })
        .collect();
    assert_eq!(styles[0].0, Batched::Style("Warm film".to_owned()));
    assert_eq!(styles[1].0, Batched::Style("Faded".to_owned()));
    driven.writes();
    assert_eq!(batches(&saved_log(&others[0])), [styles[0].1, styles[1].1]);
    remove(&active);
}

/// A batch's `Ended`: its action, the photos it changed and those it skipped.
type Ends = (BatchAction, Vec<PathBuf>, Vec<(PathBuf, Skip)>);

/// The `Ended`s among `events`, in order.
fn ends(events: &[Event]) -> Vec<Ends> {
    (events.iter())
        .filter_map(|event| match event {
            Event::Batch(BatchEvent::Ended {
                action,
                changed,
                skipped,
                ..
            }) => Some((*action, changed.clone(), skipped.clone())),
            _ => None,
        })
        .collect()
}

/// Pumps until the `n`th batch `Ended` is heard.
fn until_ends(driven: &mut Driven, n: usize) -> Vec<Event> {
    let mut heard = until_ended(driven);
    while ends(&heard).len() < n {
        heard.extend(until_ended(driven));
    }
    heard
}

/// Whether the log beside `photo`, as saved, holds Grain at its end.
fn grained(photo: &Path) -> bool {
    saved_log(photo).fold().tool("grain").is_some()
}

/// A style on three photos, one open: Undo there names the three photos, takes the batch
/// back there and, by an `undo-batch` job, on the two others; Redo puts it back on all.
#[test]
fn undo_takes_a_batch_back_on_every_photo_and_redo_puts_it_back() {
    let active = scratch("batch-undo");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let named = [vec![active.clone()], others.clone()].concat();
    let events = driven.run([warm(40.0, &named)]);
    let history = events.iter().rev().find_map(|event| match event {
        Event::History(history) => Some(history.clone()),
        _ => None,
    });
    let undo = history.and_then(|history| history.undo);
    assert!(
        matches!(undo, Some(Move::Steps { photos: 3, .. })),
        "{undo:?}"
    );
    until_ended(&mut driven);
    driven.writes();
    assert!(others.iter().all(|photo| grained(photo)));
    let undone = driven.run([Command::Undo]);
    assert!(failures(&undone).is_empty(), "{undone:?}");
    // Redo names the photos it would put the batch back on, its steps held outside the log.
    let redo = undone.iter().rev().find_map(|event| match event {
        Event::History(history) => Some(history.redo),
        _ => None,
    });
    assert!(
        matches!(redo, Some(Some(Move::Steps { photos: 3, .. }))),
        "{redo:?}"
    );
    let heard = until_ended(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    assert_eq!((changed.len(), skipped.len()), (3, 0));
    let added = heard.iter().find_map(|event| match event {
        Event::Job {
            event: JobEvent::Added { kind, quiet, .. },
            ..
        } => Some((*kind, *quiet)),
        _ => None,
    });
    assert_eq!(added, Some(("undo-batch", true)));
    driven.writes();
    assert!(others.iter().all(|photo| !grained(photo)));
    let open = driven.engine.open.as_ref().unwrap();
    assert!(open.edit.tool("grain").is_none());
    // Redo puts it back on each.
    driven.run([Command::Redo]);
    let heard = until_ended(&mut driven);
    assert_eq!(ends(&heard)[0].0, BatchAction::PutBack);
    driven.writes();
    assert!(others.iter().all(|photo| grained(photo)));
    remove(&active);
}

/// A photo of the batch changed since keeps the batch under its own step, and is named;
/// the notice's Undo, `UndoBatch`, takes it back from a photo outside the batch; a batch
/// the session does not remember is refused.
#[test]
fn a_photo_changed_since_keeps_the_batch_and_undo_batch_works_from_any_photo() {
    let active = scratch("batch-undo-changed");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    driven.run([warm(40.0, &others)]);
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended { batch, .. }) = ended(&heard) else {
        unreachable!()
    };
    let batch = *batch;
    // The first changed since: opened, Soften set, left again.
    driven.open(&others[0]);
    driven.run([Command::SetTool {
        tool: "soften".to_owned(),
        values: on("mix", 10.0),
    }]);
    driven.open(&active);
    driven.writes();
    let events = driven.run([Command::UndoBatch { batch }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let heard = until_ended(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    assert_eq!(changed, std::slice::from_ref(&others[1]));
    assert!(
        matches!(&skipped[..], [(photo, Skip::ChangedSince)] if *photo == others[0]),
        "{skipped:?}"
    );
    driven.writes();
    assert!(grained(&others[0]));
    assert!(!grained(&others[1]));
    let unknown = BatchId(7);
    let refused = driven.run([Command::UndoBatch { batch: unknown }]);
    assert!(
        matches!(&failures(&refused)[..], [SessionError::UnknownBatch { batch }] if *batch == unknown),
        "{refused:?}"
    );
    remove(&active);
}

/// `UndoBatch` from a photo of the batch open for viewing only, its next Undo the batch's:
/// that photo is skipped and named, its file untouched, and the batch taken back on the
/// two others.
#[test]
fn undo_batch_from_a_view_only_photo_skips_it_and_takes_the_others_back() {
    let active = scratch("batch-undo-view-only");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let named = [vec![active.clone()], others.clone()].concat();
    driven.run([warm(40.0, &named)]);
    until_let_go(&mut driven);
    let batch = driven.engine.batches.remembered.back().unwrap().batch.id;
    // Grain at a version above its own: newer, the batch's step still read.
    driven.open(&others[0]);
    let sidecar = sidecar::path_for(&active);
    let xml = std::fs::read_to_string(&sidecar).unwrap().replace(
        r#"apertrust:toolVersion="2""#,
        r#"apertrust:toolVersion="3""#,
    );
    std::fs::write(&sidecar, &xml).unwrap();
    driven.open(&active);
    let open = driven.engine.open.as_ref().unwrap();
    assert!(open.view_only.is_some());
    assert!(open.history.moves_batch(batch, false));
    let events = driven.run([Command::UndoBatch { batch }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let heard = until_ended(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    assert_eq!(changed, &others);
    assert!(
        matches!(&skipped[..], [(photo, Skip::ViewOnly(_))] if *photo == active),
        "{skipped:?}"
    );
    driven.writes();
    assert!(others.iter().all(|photo| !grained(photo)));
    assert_eq!(std::fs::read_to_string(&sidecar).unwrap(), xml);
    remove(&active);
}

/// `UndoBatch` on the active photo while a later batch still has it to come: the later one
/// applied there first, as before any command on the edit, so there, as on the others, the
/// batch is under it, kept and named as changed since.
#[test]
fn undo_batch_catches_a_later_batch_up_first() {
    let active = scratch("batch-undo-catch-up");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    driven.run([warm(40.0, &others)]);
    until_let_go(&mut driven);
    let batch = driven.engine.batches.remembered.back().unwrap().batch.id;
    // Faded on both, its job holding the first's route; that photo opens.
    driven.run([Command::ApplyStyle {
        name: "Faded".to_owned(),
        file: "Faded.apstyle".to_owned(),
        mode: StyleMode::Append,
        tools: vec![("soften".to_owned(), on("mix", 20.0))],
        photos: others.clone(),
    }]);
    let faded = driven.engine.batches.remembered.back().unwrap().batch.id;
    let route = next_route(&mut driven);
    assert_eq!(route.photo(), others[0].as_path());
    driven.open(&others[0]);
    let events = driven.run([Command::UndoBatch { batch }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.engine.batches.routes.push(route);
    driven.engine.take_routes();
    let heard = until_ends(&mut driven, 2);
    let taken = ends(&heard)
        .into_iter()
        .find(|(action, ..)| *action == BatchAction::TakenBack);
    let Some((_, changed, skipped)) = taken else {
        panic!("{heard:?}")
    };
    assert!(changed.is_empty(), "{changed:?}");
    let since: Vec<_> = (skipped.iter())
        .filter(|(_, skip)| *skip == Skip::ChangedSince)
        .map(|(photo, _)| photo.clone())
        .collect();
    assert_eq!(since, others);
    let open = driven.engine.open.as_ref().unwrap();
    assert_eq!(batches(open.history.log()), [batch, faded]);
    assert!(open.edit.tool("grain").is_some());
    remove(&active);
}

/// `UndoBatch` while the active photo, one of the batch's, opens, its history read and its
/// decode not done: not refused, that photo left to the job, which takes the batch back
/// there once it is live.
#[test]
fn undo_batch_while_the_active_photo_opens_takes_it_back_once_live() {
    let active = scratch("batch-undo-opening");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 1);
    let named = [vec![active.clone()], others.clone()].concat();
    driven.run([warm(40.0, &named)]);
    until_let_go(&mut driven);
    driven.writes();
    let batch = driven.engine.batches.remembered.back().unwrap().batch.id;
    let (hold, begun, permit) = crate::testing::Hold::new();
    driven.run([Command::Test(TestCommand::HoldDecode(hold))]);
    driven.run([Command::Open(others[0].clone())]);
    driven.pump(|_, events| events.iter().any(|e| matches!(e, Event::History(_))));
    begun.recv_timeout(TEST_WAIT).expect("the decode begins");
    let events = driven.run([Command::UndoBatch { batch }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    permit.send(()).unwrap();
    let heard = until_ended(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    assert_eq!((changed, skipped.len()), (&named, 0), "{skipped:?}");
    let open = driven.engine.open.as_ref().unwrap();
    assert!(open.edit.tool("grain").is_none());
    driven.writes();
    assert!(named.iter().all(|photo| !grained(photo)));
    remove(&active);
}

/// A photo of the batch opened for viewing only while an Undo's job is under way, reached
/// live by it, is skipped and named as view-only, its file untouched.
#[test]
fn a_view_only_photo_reached_live_by_an_undo_is_named_view_only() {
    let active = scratch("batch-undo-live-view-only");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let named = [vec![active.clone()], others.clone()].concat();
    driven.run([warm(40.0, &named)]);
    until_let_go(&mut driven);
    driven.writes();
    driven.run([Command::Undo]);
    // The job holds the first other photo's route; that photo, made view-only, opens.
    let route = next_route(&mut driven);
    let sidecar = sidecar::path_for(&others[0]);
    let xml = std::fs::read_to_string(&sidecar).unwrap().replace(
        r#"apertrust:toolVersion="2""#,
        r#"apertrust:toolVersion="3""#,
    );
    std::fs::write(&sidecar, &xml).unwrap();
    driven.open(&others[0]);
    assert!(driven.engine.open.as_ref().unwrap().view_only.is_some());
    driven.engine.batches.routes.push(route);
    driven.engine.take_routes();
    let heard = until_ended(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    assert_eq!(changed, &[active.clone(), others[1].clone()]);
    assert!(
        matches!(&skipped[..], [(photo, Skip::ViewOnly(_))] if *photo == others[0]),
        "{skipped:?}"
    );
    driven.writes();
    assert_eq!(std::fs::read_to_string(&sidecar).unwrap(), xml);
    remove(&active);
}

/// An Undo's write over a photo not open that lands as the photo opens, before the job hears
/// of it, the photo edited at once: where the write left it, it is reached, not changed
/// since.
#[test]
fn an_undo_s_write_landing_as_its_photo_opens_is_reached() {
    let active = scratch("batch-undo-landed");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 1);
    let named = [vec![active.clone()], others.clone()].concat();
    driven.run([warm(40.0, &named)]);
    until_let_go(&mut driven);
    driven.writes();
    driven.run([Command::Undo]);
    // The job's write lands, as the writer makes it; the photo opens and is edited.
    let route = next_route(&mut driven);
    std::fs::write(sidecar::path_for(&others[0]), route.xml()).unwrap();
    driven.open(&others[0]);
    let events = driven.run([Command::SetTool {
        tool: "soften".to_owned(),
        values: on("mix", 10.0),
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.engine.batches.routes.push(route);
    driven.engine.take_routes();
    let heard = until_ended(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    assert_eq!((changed, skipped.len()), (&named, 0), "{skipped:?}");
    let open = driven.engine.open.as_ref().unwrap();
    assert!(open.edit.tool("grain").is_none());
    assert!(open.edit.tool("soften").is_some());
    remove(&active);
}

/// Undo of a batch whose job still runs cancels the job first, then takes the batch back on
/// the photos it reached.
#[test]
fn undo_of_a_running_batch_cancels_its_job_first() {
    let active = scratch("batch-undo-running");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 20);
    let named = [vec![active.clone()], others.clone()].concat();
    driven.run([warm(40.0, &named)]);
    // Three photos reached, then Undo on the active one.
    for _ in 0..3 {
        let route = next_route(&mut driven);
        driven.engine.batches.routes.push(route);
        driven.engine.take_routes();
    }
    driven.run([Command::Undo]);
    let heard = until_ends(&mut driven, 2);
    let ended = ends(&heard);
    let (applied, taken) = (&ended[0], &ended[1]);
    assert_eq!(
        (applied.0, taken.0),
        (BatchAction::Applied, BatchAction::TakenBack)
    );
    let cancelled = heard.iter().any(|event| {
        matches!(
            event,
            Event::Batch(BatchEvent::Ended {
                action: BatchAction::Applied,
                cancelled: true,
                ..
            })
        )
    });
    assert!(cancelled);
    // Every photo the batch changed taken back, the active one among them.
    let mut reached = applied.1.clone();
    let mut back = taken.1.clone();
    reached.sort();
    back.sort();
    assert_eq!(reached, back);
    driven.writes();
    assert!(others.iter().all(|photo| !grained(photo)));
    remove(&active);
}

/// `UndoBatch` while the batch's write of a photo is handed over, landing after it: that
/// photo, opened and edited before the Undo's job starts, has the Undo caught up first, as
/// before any command on the edit, so the batch is taken back there before the edit, not
/// left under it as changed since.
#[test]
fn a_take_back_made_as_its_batch_writes_a_photo_lands_there_before_an_edit() {
    let active = scratch("batch-undo-in-flight");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    driven.run([warm(40.0, &others)]);
    let batch = driven.engine.batches.remembered.back().unwrap().batch.id;
    // The first photo's write handed over and held, the Undo made meanwhile: the writer held
    // once the job has read the file, so its read never waits behind the hold.
    let route = next_route(&mut driven);
    let permit = driven.engine.writer.hold();
    driven.engine.batches.routes.push(route);
    driven.engine.take_routes();
    let events = driven.run([Command::UndoBatch { batch }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    // The write lands after it, and the batch's job hears of it.
    drop(permit);
    let deadline = Instant::now() + TEST_WAIT;
    while !changed(&driven.saved.events()).contains(&others[0]) {
        assert!(Instant::now() < deadline, "the write lands");
        std::thread::sleep(Duration::from_millis(5));
    }
    // The photo opens and is edited, the engine thread hearing of the batch job's end only
    // after, so the Undo's job has not started.
    driven.run([
        Command::Open(others[0].clone()),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    let mut held = false;
    while driven.engine.opening.is_some() {
        match (driven.inbox.recv_timeout(TEST_WAIT)).expect("the open goes on") {
            Inbox::Open(stage) => {
                driven.engine.stage(*stage);
            }
            Inbox::Task(waiting) => driven.engine.jobs.background.add(waiting),
            Inbox::BatchEnded => held = true,
            _ => {}
        }
    }
    let events = driven.run([Command::SetTool {
        tool: "soften".to_owned(),
        values: on("mix", 10.0),
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let mut heard = match held {
        true => driven.engine.start_batches(),
        false => Vec::new(),
    };
    let taken = |heard: &[Event]| {
        (ends(heard).into_iter()).find(|(action, ..)| *action == BatchAction::TakenBack)
    };
    while taken(&heard).is_none() {
        heard.extend(until_ended(&mut driven));
    }
    let (_, changed, skipped) = taken(&heard).unwrap();
    assert_eq!((changed, skipped), (vec![others[0].clone()], Vec::new()));
    let open = driven.engine.open.as_ref().unwrap();
    assert!(open.edit.tool("grain").is_none());
    assert!(open.edit.tool("soften").is_some());
    remove(&active);
}

/// A photo that opens while its file is handed over waits, its job reading it again once it
/// is live, where the engine thread applies the batch to it there, once.
#[test]
fn a_photo_opening_as_it_is_handed_over_takes_the_batch_once_live() {
    let active = scratch("batch-routed-opening");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 1);
    driven.run([warm(40.0, &others)]);
    let route = next_route(&mut driven);
    // It opens, not yet live, as the route reaches the engine thread.
    driven.run([Command::Open(others[0].clone())]);
    assert!(driven.engine.opening.is_some());
    driven.engine.batches.routes.push(route);
    driven.engine.take_routes();
    driven.settle();
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended { changed, .. }) = ended(&heard) else {
        unreachable!()
    };
    assert_eq!(changed, &others);
    let log = driven.engine.open.as_ref().unwrap().history.log().clone();
    assert_eq!(batches(&log).len(), 1, "{log:?}");
    remove(&active);
}

/// A photo's close waits for its own writes alone: with a batch's write of another photo
/// waiting in the writer's queue, then slow as on a share, the open photo's edit handed over
/// after it is written first, and the close returns while the batch's write is still under
/// way; the batch's writes all land after.
#[test]
fn a_close_waits_for_its_own_photo_s_writes_alone() {
    let active = scratch("batch-close-own-writes");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 3);
    driven.run([warm(40.0, &others)]);
    // The first photo's write handed over while the writer is held, then slow to look at
    // its file; the open photo edited meanwhile.
    let route = next_route(&mut driven);
    let (writer_looks, go) = crate::session::writer::slowed(&sidecar::path_for(&others[0]));
    let permit = driven.engine.writer.hold();
    driven.engine.batches.routes.push(route);
    driven.engine.take_routes();
    let events = driven.run([Command::SetTool {
        tool: "soften".to_owned(),
        values: on("mix", 10.0),
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    drop(permit);
    writer_looks
        .recv_timeout(TEST_WAIT)
        .expect("the writer looks at the batch's file");
    // Lets the batch's write go on after a while, should the close wait for it.
    let (release, released) = mpsc::channel::<()>();
    let watchdog = std::thread::spawn(move || {
        let waited = released.recv_timeout(Duration::from_secs(20));
        drop(go);
        matches!(waited, Err(mpsc::RecvTimeoutError::Timeout))
    });
    let events = driven.run([Command::Close]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let landed = grained(&others[0]);
    drop(release);
    let waited = watchdog.join().unwrap();
    assert!(!waited, "the close waited for the batch's write");
    assert!(
        !landed,
        "the batch's write landed before the close returned"
    );
    assert!(saved_log(&active).fold().tool("soften").is_some());
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended { changed, .. }) = ended(&heard) else {
        unreachable!()
    };
    assert_eq!(changed, &others);
    driven.writes();
    assert!(others.iter().all(|photo| grained(photo)));
    remove(&active);
}

/// A write over the file as read that the writer drops, as its photo's generation rose
/// meanwhile, is routed again and lands.
#[test]
fn a_dropped_write_is_routed_again() {
    let active = scratch("batch-routed-dropped");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 1);
    driven.run([warm(40.0, &others)]);
    let route = next_route(&mut driven);
    let permit = driven.engine.writer.hold();
    driven.engine.batches.routes.push(route);
    driven.engine.take_routes();
    // Its photo watched meanwhile, as an open does, then left: the write queued is dropped.
    driven
        .engine
        .writer
        .files()
        .raise(&sidecar::path_for(&others[0]));
    drop(permit);
    let again = next_route(&mut driven);
    assert_eq!(again.photo(), others[0].as_path());
    driven.engine.batches.routes.push(again);
    driven.engine.take_routes();
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended { changed, .. }) = ended(&heard) else {
        unreachable!()
    };
    assert_eq!(changed, &others);
    driven.writes();
    assert_eq!(batches(&saved_log(&others[0])).len(), 1);
    remove(&active);
}

/// A batch waiting for the one before holds no job's worker: it has no job until the engine
/// thread starts it, once the one before ends, cancelled or not, so its steps land after
/// that one's.
#[test]
fn a_waiting_batch_starts_after_the_one_before_is_cancelled() {
    let active = scratch("batch-lane-cancel");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 3);
    let events = driven.run([warm(40.0, &others)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let faded = Command::ApplyStyle {
        name: "Faded".to_owned(),
        file: "Faded.apstyle".to_owned(),
        mode: StyleMode::Append,
        tools: vec![("soften".to_owned(), on("mix", 20.0))],
        photos: others.clone(),
    };
    driven.run([faded]);
    // One job runs, the first's.
    let jobs: Vec<_> = (driven.engine.batches.pending.iter())
        .map(|pending| pending.job())
        .collect();
    let [Some(first), None] = jobs[..] else {
        panic!("{jobs:?}")
    };
    let route = next_route(&mut driven);
    driven.engine.batches.routes.push(route);
    driven.engine.take_routes();
    driven.run([Command::CancelJob { job: first }]);
    let mut heard = until_ended(&mut driven);
    let count = |heard: &[Event]| {
        let ended = |event: &&Event| matches!(event, Event::Batch(BatchEvent::Ended { .. }));
        heard.iter().filter(ended).count()
    };
    while count(&heard) < 2 {
        heard.extend(until_ended(&mut driven));
    }
    let Some(BatchEvent::Ended { changed, .. }) = ended(&heard) else {
        unreachable!()
    };
    driven.writes();
    // Where both landed, Faded after Warm film.
    for photo in changed {
        let log = saved_log(photo);
        let notes: Vec<_> = (log.steps().iter())
            .filter(|step| step.source == StepSource::Style)
            .map(|step| step.note.clone())
            .collect();
        assert_eq!(
            notes,
            [
                Some(crate::history::Note::style("Warm film")),
                Some(crate::history::Note::style("Faded"))
            ]
        );
    }
    remove(&active);
}

/// The latest `History`'s Undo among `events`: how many photos it names.
fn undo_photos(events: &[Event]) -> Option<usize> {
    events.iter().rev().find_map(|event| match event {
        Event::History(History {
            undo: Some(Move::Steps { photos, .. }),
            ..
        }) => Some(*photos),
        _ => None,
    })
}

/// [`until_ended`], then until the engine thread let the batch go, telling the history
/// again.
fn until_let_go(driven: &mut Driven) -> Vec<Event> {
    let mut heard = until_ended(driven);
    let deadline = Instant::now() + TEST_WAIT;
    while !driven.engine.batches.pending.is_empty() {
        assert!(Instant::now() < deadline, "the batch is let go");
        heard.extend(driven.pump_for(Duration::from_millis(10)));
    }
    heard
}

/// Undo names the photos a batch changed (decision 109): while it runs, those it changed and
/// those still to come; once it ends, told again, those it changed, a view-only one left out;
/// after a cancel, those it reached.
#[test]
fn undo_names_the_photos_a_batch_changed() {
    let active = scratch("batch-undo-count");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 11);
    let newer = sidecar::to_xml(&Edit::default(), OPERATIONS, TOOLS, "9.0.0")
        .replace(r#"apertrust:version="1""#, r#"apertrust:version="3""#);
    std::fs::write(sidecar::path_for(&others[0]), &newer).unwrap();
    let named = [vec![active.clone()], others.clone()].concat();
    let events = driven.run([warm(40.0, &named)]);
    // Twelve to change, or eleven where the job skipped the view-only one already.
    assert!(matches!(undo_photos(&events), Some(11 | 12)), "{events:?}");
    let heard = until_let_go(&mut driven);
    assert_eq!(undo_photos(&heard), Some(11), "{heard:?}");
    // Cancelled after three of twenty: the photos it reached.
    let more = photos(&active, "more", 20);
    let named = [vec![active.clone()], more].concat();
    driven.run([warm(60.0, &named)]);
    let deadline = Instant::now() + TEST_WAIT;
    let job = loop {
        let jobs: Vec<_> = driven
            .engine
            .batches
            .pending
            .iter()
            .map(|p| p.job())
            .collect();
        if let [Some(job)] = jobs[..] {
            break job;
        }
        assert!(Instant::now() < deadline, "the job starts: {jobs:?}");
        driven.pump_for(Duration::from_millis(10));
    };
    for _ in 0..3 {
        let route = next_route(&mut driven);
        driven.engine.batches.routes.push(route);
        driven.engine.take_routes();
    }
    driven.run([Command::CancelJob { job }]);
    let heard = until_let_go(&mut driven);
    let Some(BatchEvent::Ended { changed, .. }) = ended(&heard) else {
        unreachable!()
    };
    assert_eq!(undo_photos(&heard), Some(changed.len()));
    assert!((4..21).contains(&changed.len()), "{}", changed.len());
    remove(&active);
}

/// The 65th batch forgets the first, which the open photo's Undo names: the history is told
/// again, its Undo naming one photo, as after a restart.
#[test]
fn a_forgotten_batch_is_told_again_on_the_open_photo() {
    let active = scratch("batch-forgotten");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let named = [vec![active.clone()], photos(&active, "other", 1)].concat();
    driven.run([warm(40.0, &named)]);
    let heard = until_let_go(&mut driven);
    assert_eq!(undo_photos(&heard), Some(2), "{heard:?}");
    // 63 more on a photo not on the disk: 64 remembered, the open photo's untold.
    let missing = vec![active.with_file_name("missing.ARW")];
    let events = driven.run((0..63).map(|_| warm(50.0, &missing)));
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(undo_photos(&events), None, "{events:?}");
    // With a command that tells the values, the history comes once, after them.
    let events = driven.run([
        warm(50.0, &missing),
        Command::Hide {
            tool: "grain".to_owned(),
            hidden: true,
        },
    ]);
    assert_eq!(undo_photos(&events), Some(1), "{events:?}");
    let at = |fact: fn(&Event) -> bool| (events.iter()).position(fact);
    let values = at(|event| matches!(event, Event::Values(_)));
    let history = at(|event| matches!(event, Event::History(_)));
    assert!(values.is_some() && values < history, "{events:?}");
    let told = (events.iter()).filter(|event| matches!(event, Event::History(_)));
    assert_eq!(told.count(), 1, "{events:?}");
    remove(&active);
}

/// A batch job cancelled while still queued, every worker busy, ends without its body: the
/// engine thread ends it, so the batch after it runs, and the cancelled one lands nowhere.
#[test]
fn a_batch_cancelled_while_queued_lets_the_next_run() {
    let active = scratch("batch-cancel-queued");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let first = photos(&active, "first", 2);
    let second = photos(&active, "second", 1);
    // Every worker held.
    let (told, _heard) = Heard::start();
    let mut gos = Vec::new();
    for n in 0..apertrust_base::jobs::workers(64) {
        let label: &'static str = Box::leak(format!("busy {n}").into_boxed_str());
        let (job, go) = Synthetic::new(label, Queue::UserForeground, 1, &told).held();
        driven.run([Command::Test(TestCommand::Synthetic(job))]);
        gos.push(go);
    }
    driven.run([warm(40.0, &first)]);
    let faded = Command::ApplyStyle {
        name: "Faded".to_owned(),
        file: "Faded.apstyle".to_owned(),
        mode: StyleMode::Append,
        tools: vec![("soften".to_owned(), on("mix", 20.0))],
        photos: second.clone(),
    };
    driven.run([faded]);
    let job = driven.engine.batches.pending[0]
        .job()
        .expect("its job queued");
    driven.run([Command::CancelJob { job }]);
    // The turn after the cancel ends it and starts the next.
    let events = driven.engine.start_batches();
    let Some(BatchEvent::Ended {
        cancelled, changed, ..
    }) = ended(&events)
    else {
        panic!("{events:?}")
    };
    assert!(*cancelled);
    assert!(changed.is_empty());
    assert!(driven.engine.batches.pending[0].job().is_some());
    drop(gos);
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended { what, changed, .. }) = ended(&heard) else {
        unreachable!()
    };
    let faded = Batched::Style("Faded".to_owned());
    assert_eq!((what, changed), (&faded, &second));
    driven.writes();
    assert!(
        first
            .iter()
            .all(|photo| batches(&saved_log(photo)).is_empty())
    );
    remove(&active);
}

/// A batch taken back while it still waits for the one before never starts: it reaches no
/// photo, live or not.
#[test]
fn a_waiting_batch_taken_back_never_reaches_a_photo() {
    let active = scratch("batch-undo-waiting");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let first = photos(&active, "first", 1);
    let second = photos(&active, "second", 2);
    driven.run([warm(40.0, &first)]);
    let faded = Command::ApplyStyle {
        name: "Faded".to_owned(),
        file: "Faded.apstyle".to_owned(),
        mode: StyleMode::Append,
        tools: vec![("soften".to_owned(), on("mix", 20.0))],
        photos: second.clone(),
    };
    driven.run([faded]);
    let waiting = Arc::clone(&driven.engine.batches.pending[1]);
    assert_eq!(waiting.job(), None);
    let batch = driven.engine.batches.remembered.back().unwrap().batch.id;
    let events = driven.run([Command::UndoBatch { batch }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    // Its second photo opened meanwhile: nothing catches it up.
    driven.open(&second[1]);
    driven.run([Command::SetTool {
        tool: "grain".to_owned(),
        values: on("strength", 10.0),
    }]);
    let open = driven.engine.open.as_ref().unwrap();
    assert!(batches(open.history.log()).iter().all(|b| *b != batch));
    let heard = until_ends(&mut driven, 1);
    assert!(
        ends(&heard)
            .iter()
            .all(|(action, ..)| *action != BatchAction::PutBack)
    );
    let deadline = Instant::now() + TEST_WAIT;
    while !driven.engine.batches.pending.is_empty() {
        assert!(Instant::now() < deadline, "the batches let go");
        driven.pump_for(Duration::from_millis(10));
    }
    driven.writes();
    for photo in &second {
        assert!(
            !batches(&saved_log(photo)).contains(&batch),
            "{}",
            photo.display()
        );
    }
    remove(&active);
}

/// A batch cancelled reaches no more photos: one it had not reached, opened and edited
/// after the cancel, never takes it, though its job is still finishing.
#[test]
fn a_cancelled_batch_catches_up_no_photo() {
    let active = scratch("batch-cancel-catch-up");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 3);
    driven.run([warm(40.0, &others)]);
    let job = driven.engine.batches.pending[0].job().expect("its job");
    // The job holds its first photo's route, so it has not ended.
    let route = next_route(&mut driven);
    driven.run([Command::CancelJob { job }]);
    // The last, not reached, opened and edited while the job still runs.
    driven.open(&others[2]);
    driven.run([Command::SetTool {
        tool: "soften".to_owned(),
        values: on("mix", 10.0),
    }]);
    let open = driven.engine.open.as_ref().unwrap();
    assert!(batches(open.history.log()).is_empty());
    // Then the route held, and the job's end.
    driven.engine.batches.routes.push(route);
    driven.engine.take_routes();
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended {
        changed, cancelled, ..
    }) = ended(&heard)
    else {
        unreachable!()
    };
    assert!(*cancelled);
    assert!(!changed.contains(&others[2]));
    remove(&active);
}

/// Redo names the photos the Undo took the batch back on, not those that applied it: a
/// photo changed since, which the Undo skipped, is none Redo puts back.
#[test]
fn redo_names_the_photos_the_undo_took_back() {
    let active = scratch("batch-redo-count");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let named = [vec![active.clone()], others.clone()].concat();
    driven.run([warm(40.0, &named)]);
    until_let_go(&mut driven);
    // The second changed since: opened, Soften set, left again.
    driven.open(&others[1]);
    driven.run([Command::SetTool {
        tool: "soften".to_owned(),
        values: on("mix", 10.0),
    }]);
    driven.open(&active);
    driven.run([Command::Undo]);
    let heard = until_let_go(&mut driven);
    let [(_, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!((changed.len(), skipped.len()), (2, 1));
    let redo = heard.iter().rev().find_map(|event| match event {
        Event::History(history) => Some(history.redo),
        _ => None,
    });
    assert!(
        matches!(redo, Some(Some(Move::Steps { photos: 2, .. }))),
        "{redo:?}"
    );
    remove(&active);
}

/// The batch's Undo on the active photo, its job's write of `failing`, the first it hands
/// over, made to fail: a folder in its sidecar's place as the write comes, the file put back
/// once the job has ended. What was heard.
fn undo_failing_on(driven: &mut Driven, failing: &Path) -> Vec<Event> {
    driven.run([Command::Undo]);
    let route = next_route(driven);
    assert_eq!(route.photo(), failing);
    let sidecar = sidecar::path_for(failing);
    let saved = std::fs::read(&sidecar).unwrap();
    std::fs::remove_file(&sidecar).unwrap();
    std::fs::create_dir(&sidecar).unwrap();
    driven.engine.batches.routes.push(route);
    driven.engine.take_routes();
    let heard = until_let_go(driven);
    std::fs::remove_dir(&sidecar).unwrap();
    std::fs::write(&sidecar, saved).unwrap();
    heard
}

/// Warm film on three photos, one open, and Undo there, its write failing on one of the
/// others: that photo still holds the batch, skipped and named.
fn undone_but_one(name: &str) -> (Driven, PathBuf, Vec<PathBuf>, BatchId) {
    let active = scratch(name);
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let named = [vec![active.clone()], others.clone()].concat();
    driven.run([warm(40.0, &named)]);
    until_let_go(&mut driven);
    driven.writes();
    let batch = driven.engine.batches.remembered.back().unwrap().batch.id;
    let heard = undo_failing_on(&mut driven, &others[0]);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!((*action, changed.len()), (BatchAction::TakenBack, 2));
    assert!(
        matches!(&skipped[..], [(photo, Skip::Failed(_))] if *photo == others[0]),
        "{skipped:?}"
    );
    driven.writes();
    assert!(grained(&others[0]));
    assert!(!grained(&others[1]));
    (driven, active, others, batch)
}

/// A photo whose write failed during an Undo across photos is tried again by the next move
/// that takes the batch back, the notice's Undo: taken back there, the photos the Undo took
/// it back on counted as left so; Redo then puts it back on all three.
#[test]
fn a_failed_write_is_tried_again_by_the_next_undo() {
    let (mut driven, active, others, batch) = undone_but_one("batch-undo-retried");
    let events = driven.run([Command::UndoBatch { batch }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let heard = until_let_go(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(
        (*action, changed.len(), skipped.len()),
        (BatchAction::TakenBack, 3, 0)
    );
    assert!(changed.contains(&others[0]));
    driven.writes();
    assert!(others.iter().all(|photo| !grained(photo)));
    driven.run([Command::Redo]);
    let heard = until_let_go(&mut driven);
    let [(action, changed, _)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!((*action, changed.len()), (BatchAction::PutBack, 3));
    driven.writes();
    assert!(others.iter().all(|photo| grained(photo)));
    remove(&active);
}

/// An Undo across three photos cancelled after the first: the next Undo goes on with the
/// other two, the first counted as taken back already.
#[test]
fn an_undo_after_a_cancelled_one_goes_on_with_the_rest() {
    let active = scratch("batch-undo-cancelled-rest");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 3);
    driven.run([warm(40.0, &others)]);
    until_let_go(&mut driven);
    driven.writes();
    let batch = driven.engine.batches.remembered.back().unwrap().batch.id;
    driven.run([Command::UndoBatch { batch }]);
    let route = next_route(&mut driven);
    driven.engine.batches.routes.push(route);
    driven.engine.take_routes();
    // The second photo's route held while the job is cancelled.
    let route = next_route(&mut driven);
    let job = driven.engine.batches.pending[0].job().expect("its job");
    driven.run([Command::CancelJob { job }]);
    driven.engine.batches.routes.push(route);
    driven.engine.take_routes();
    let heard = until_let_go(&mut driven);
    let [(action, changed, _)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(
        (*action, &changed[..]),
        (BatchAction::TakenBack, &others[..1])
    );
    // A move with nothing to reach ends in the command's turn.
    let mut heard = driven.run([Command::UndoBatch { batch }]);
    assert!(failures(&heard).is_empty(), "{heard:?}");
    if ends(&heard).is_empty() {
        heard.extend(until_let_go(&mut driven));
    }
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(
        (*action, changed.len(), skipped.len()),
        (BatchAction::TakenBack, 3, 0)
    );
    driven.writes();
    assert!(others.iter().all(|photo| !grained(photo)));
    remove(&active);
}

/// A rating's photo whose write failed during an Undo across photos is tried again by the
/// notice's Undo: its stars taken back there, the photos the Undo took them back on counted
/// as left so.
#[test]
fn a_rating_s_failed_write_is_tried_again_by_the_next_undo() {
    let active = scratch("batch-rate-undo-retried");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let named = [vec![active.clone()], others.clone()].concat();
    driven.run([three_stars(&named)]);
    until_let_go(&mut driven);
    driven.writes();
    let batch = driven.engine.batches.remembered.back().unwrap().batch.id;
    let heard = undo_failing_on(&mut driven, &others[0]);
    let [(_, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(changed.len(), 2);
    assert!(
        matches!(&skipped[..], [(photo, Skip::Failed(_))] if *photo == others[0]),
        "{skipped:?}"
    );
    driven.writes();
    assert_eq!(saved_rating(&others[0]), rated(3, false, 0));
    let events = driven.run([Command::UndoBatch { batch }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let heard = until_let_go(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(
        (*action, changed.len(), skipped.len()),
        (BatchAction::TakenBack, 3, 0)
    );
    driven.writes();
    assert!(
        others
            .iter()
            .all(|photo| saved_rating(photo) == Rating::default())
    );
    remove(&active);
}

/// A Redo moves only the photos the Undo took the batch back on, so the Undo after it, moving
/// the Redo's, never tries the failed photo again: it keeps the batch.
#[test]
fn an_undo_after_a_redo_does_not_try_a_failed_write_again() {
    let (mut driven, active, others, _) = undone_but_one("batch-undo-not-retried");
    driven.run([Command::Redo]);
    let heard = until_let_go(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(
        (*action, changed.len(), skipped.len()),
        (BatchAction::PutBack, 2, 0)
    );
    driven.run([Command::Undo]);
    let heard = until_let_go(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(
        (*action, changed.len(), skipped.len()),
        (BatchAction::TakenBack, 2, 0)
    );
    assert!(!changed.contains(&others[0]));
    driven.writes();
    assert!(grained(&others[0]));
    assert!(!grained(&others[1]));
    remove(&active);
}

/// `Rate` of three stars naming `photos` (decision 110).
fn three_stars(photos: &[PathBuf]) -> Command {
    Command::Rate {
        photos: photos.to_vec(),
        change: RatingChange::Stars(3),
    }
}

/// The rating the sidecar beside `photo` holds, as saved: none where there is no sidecar.
fn saved_rating(photo: &Path) -> Rating {
    let Ok(xml) = std::fs::read_to_string(sidecar::path_for(photo)) else {
        return Rating::default();
    };
    let file = sidecar::Edits::parse(&xml, 0).unwrap();
    Rating::of(file.copies.first().map_or(&[][..], |copy| &copy.fields))
}

/// Three stars on the active photo and one other, then Undo there, the job's first route,
/// the other's, held: the session, the other photo, the batch and the route.
fn rating_undone(
    name: &str,
) -> (
    Driven,
    PathBuf,
    PathBuf,
    BatchId,
    crate::session::batch::Route,
) {
    let active = scratch(name);
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let other = photos(&active, "other", 1).remove(0);
    driven.run([three_stars(&[active.clone(), other.clone()])]);
    until_let_go(&mut driven);
    driven.writes();
    let batch = driven.engine.batches.remembered.back().unwrap().batch.id;
    driven.run([Command::Undo]);
    let route = next_route(&mut driven);
    assert_eq!(route.photo(), other.as_path());
    (driven, active, other, batch, route)
}

/// The Undo's route handed to the writer as the engine thread hands it, then `bytes` put in
/// its photo's file, as the write lands before the job hears of it: the writer, held while
/// it is handed over, drops its own write, as the photo's open raising the file's generation
/// makes it, so the job is routed again, which this holds back. The photo then opened and
/// edited, and the routes held back taken: what the Undo's `Ended` says it changed and
/// skipped.
fn landed_as_it_opens(
    driven: &mut Driven,
    other: &Path,
    route: crate::session::batch::Route,
    bytes: impl FnOnce(&str) -> String,
) -> (Vec<PathBuf>, Vec<(PathBuf, Skip)>) {
    let sidecar = sidecar::path_for(other);
    let bytes = bytes(route.xml());
    let permit = driven.engine.writer.hold();
    driven.engine.batches.routes.push(route);
    driven.engine.take_routes();
    std::fs::write(&sidecar, bytes).unwrap();
    driven.engine.writer.files().raise(&sidecar);
    drop(permit);
    driven.run([
        Command::Open(other.to_owned()),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    let mut held = Vec::new();
    while driven.engine.opening.is_some() {
        match (driven.inbox.recv_timeout(TEST_WAIT)).expect("the open goes on") {
            Inbox::Open(stage) => {
                driven.engine.stage(*stage);
            }
            Inbox::Task(waiting) => driven.engine.jobs.background.add(waiting),
            Inbox::Route(route) => held.push(*route),
            _ => {}
        }
    }
    let events = driven.run([Command::SetTool {
        tool: "soften".to_owned(),
        values: on("mix", 10.0),
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.engine.batches.routes.extend(held);
    driven.engine.take_routes();
    let heard = until_ended(driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    (changed.clone(), skipped.clone())
}

/// A rating's Undo whose write over a photo not open lands as the photo opens, before the
/// job hears of it, the photo edited at once: it opened on the bytes the move handed the
/// writer, its fields as read since, so it is reached, not changed since, and Redo names it.
#[test]
fn a_rating_s_undo_write_landing_as_its_photo_opens_is_reached() {
    let (mut driven, active, other, batch, route) = rating_undone("batch-rate-undo-landed");
    let (changed, skipped) = landed_as_it_opens(&mut driven, &other, route, str::to_owned);
    assert_eq!((changed.len(), skipped), (2, Vec::new()));
    assert!(changed.contains(&other));
    assert_eq!(
        driven.engine.open.as_ref().unwrap().rating(),
        Rating::default()
    );
    assert_eq!(driven.engine.batch_photos(batch, true), Some(2));
    remove(&active);
}

/// Another program's write of the photo's file in the move's place, with the rating the Undo
/// leaves but other bytes: the photo did not open on the bytes the move handed over, so,
/// though its rating is the one the Undo leaves, it is named as changed since.
#[test]
fn a_rating_written_back_elsewhere_before_its_photo_opens_is_changed_since() {
    let (mut driven, active, other, batch, route) = rating_undone("batch-rate-undo-elsewhere");
    let theirs = |xml: &str| format!("{xml}\n");
    let (changed, skipped) = landed_as_it_opens(&mut driven, &other, route, theirs);
    assert_eq!(changed, std::slice::from_ref(&active));
    assert_eq!(skipped, [(other.clone(), Skip::ChangedSince)]);
    assert_eq!(driven.engine.batch_photos(batch, true), Some(1));
    remove(&active);
}

/// The photos the `Rated` notices among `events` name, in order.
fn rated_photos(events: &[Event]) -> Vec<PathBuf> {
    (events.iter())
        .filter_map(|event| match event {
            Event::Rated { photo, .. } => Some(photo.clone()),
            _ => None,
        })
        .collect()
}

/// A rating on three photos, one open and one with only darktable's `.xmp` beside it: one
/// batch, the open photo at once and the others by a quiet `rate` job reading no raw, each
/// told by `Rated`, their logs left empty and darktable's label copied in. Undo on the open
/// photo names the three and takes the batch back on all, darktable's stars coming back;
/// Redo puts it back.
#[test]
fn a_rating_on_three_photos_is_one_batch_that_undo_takes_back_on_all() {
    let active = scratch("batch-rate");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let xmp = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF
        xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description
        xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmlns:darktable="http://darktable.sf.net/"
        xmp:Rating="2"><darktable:colorlabels><rdf:Seq><rdf:li>0</rdf:li></rdf:Seq>
        </darktable:colorlabels></rdf:Description></rdf:RDF></x:xmpmeta>"#;
    std::fs::write(apertrust_library::darktable::path_for(&others[1]), xmp).unwrap();
    let named = [vec![active.clone()], others.clone()].concat();
    let events = driven.run([three_stars(&named)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(changed(&events), std::slice::from_ref(&active));
    let undo = events.iter().rev().find_map(|event| match event {
        Event::History(history) => Some(history.undo),
        _ => None,
    });
    assert!(
        matches!(undo, Some(Some(Move::Field { photos: 3, .. }))),
        "{undo:?}"
    );
    let heard = until_ended(&mut driven);
    let added = heard.iter().find_map(|event| match event {
        Event::Job {
            event: JobEvent::Added { kind, quiet, .. },
            ..
        } => Some((*kind, *quiet)),
        _ => None,
    });
    assert_eq!(added, Some(("rate", true)));
    assert_eq!(changed(&heard), others);
    assert_eq!(rated_photos(&heard), others);
    let Some(BatchEvent::Ended {
        what,
        changed,
        skipped,
        ..
    }) = ended(&heard)
    else {
        unreachable!()
    };
    assert_eq!(*what, Batched::Rating(RatingChange::Stars(3)));
    assert_eq!((changed.len(), skipped.len()), (3, 0));
    let Some(BatchEvent::Ended { batch, .. }) = ended(&heard) else {
        unreachable!()
    };
    let batch = *batch;
    driven.writes();
    assert_eq!(saved_rating(&others[0]), rated(3, false, 0));
    assert_eq!(saved_rating(&others[1]), rated(3, false, 0b1));
    assert!(
        others
            .iter()
            .all(|photo| saved_log(photo).steps().is_empty())
    );
    // Undo on the open photo, on all three.
    driven.run([Command::Undo]);
    let heard = until_ended(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    assert_eq!((changed.len(), skipped.len()), (3, 0));
    driven.writes();
    assert_eq!(saved_rating(&others[0]), rated(0, false, 0));
    assert_eq!(saved_rating(&others[1]), rated(2, false, 0b1));
    assert_eq!(
        driven.engine.open.as_ref().unwrap().rating(),
        rated(0, false, 0)
    );
    // Redo puts it back on each.
    driven.run([Command::Redo]);
    let heard = until_ended(&mut driven);
    assert_eq!(ends(&heard)[0].0, BatchAction::PutBack);
    driven.writes();
    assert!(others.iter().all(|photo| saved_rating(photo).stars == 3));
    // From a photo outside it, after the open photo's own Undo and Redo moved it there,
    // the notice's Undo takes it back on all three, the photo left among them.
    let outside = photos(&active, "outside", 1).remove(0);
    driven.open(&outside);
    let events = driven.run([Command::UndoBatch { batch }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let heard = until_ended(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    assert_eq!((changed.len(), skipped.len()), (3, 0), "{skipped:?}");
    driven.writes();
    assert_eq!(saved_rating(&active), rated(0, false, 0));
    assert_eq!(saved_rating(&others[1]), rated(2, false, 0b1));
    remove(&active);
}

/// A photo of a rating's batch open for viewing only, a newer Apertrust's, is skipped and
/// named, its file untouched; the others are rated, and the command is not refused.
#[test]
fn a_view_only_photo_is_skipped_and_named_in_a_rating_s_batch() {
    let active = scratch("batch-rate-view-only");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let newer = sidecar::to_xml(&Edit::default(), OPERATIONS, TOOLS, "9.0.0")
        .replace(r#"apertrust:version="1""#, r#"apertrust:version="3""#);
    let view_only = sidecar::path_for(&others[0]);
    std::fs::write(&view_only, &newer).unwrap();
    let events = driven.run([three_stars(&others)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended {
        changed, skipped, ..
    }) = ended(&heard)
    else {
        unreachable!()
    };
    assert_eq!(changed, &others[1..]);
    assert!(
        matches!(&skipped[..], [(photo, Skip::ViewOnly(_))] if *photo == others[0]),
        "{skipped:?}"
    );
    driven.writes();
    assert_eq!(std::fs::read_to_string(&view_only).unwrap(), newer);
    assert_eq!(saved_rating(&others[1]).stars, 3);
    remove(&active);
}

/// A style on a photo with only darktable's `.xmp` beside it writes its first `.apxmp` with
/// darktable's rating and label copied in, each with a clock (decision 51).
#[test]
fn a_style_s_batch_copies_darktable_s_rating_in() {
    let active = scratch("batch-style-darktable");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 1);
    let xmp = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF
        xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description
        xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmlns:darktable="http://darktable.sf.net/"
        xmp:Rating="4"><darktable:colorlabels><rdf:Seq><rdf:li>2</rdf:li></rdf:Seq>
        </darktable:colorlabels></rdf:Description></rdf:RDF></x:xmpmeta>"#;
    std::fs::write(apertrust_library::darktable::path_for(&others[0]), xmp).unwrap();
    driven.run([warm(40.0, &others)]);
    until_ended(&mut driven);
    driven.writes();
    assert!(grained(&others[0]));
    assert_eq!(saved_rating(&others[0]), rated(4, false, 0b100));
    let xml = std::fs::read_to_string(sidecar::path_for(&others[0])).unwrap();
    let file = sidecar::Edits::parse(&xml, 0).unwrap();
    assert!(
        file.copies[0]
            .fields
            .iter()
            .all(|entry| entry.clock.is_some())
    );
    remove(&active);
}

/// A photo of a rating's batch rated again since keeps its later rating and is named; the
/// notice's Undo, `UndoBatch`, takes the batch back on the rest from a photo outside it.
#[test]
fn a_photo_rated_since_keeps_its_rating_and_undo_batch_takes_the_rest_back() {
    let active = scratch("batch-rate-since");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    driven.run([three_stars(&others)]);
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended { batch, .. }) = ended(&heard) else {
        unreachable!()
    };
    let batch = *batch;
    // The first rated again: opened, five stars, left again.
    driven.open(&others[0]);
    driven.run([Command::Rate {
        photos: Vec::new(),
        change: RatingChange::Stars(5),
    }]);
    driven.open(&active);
    driven.writes();
    let events = driven.run([Command::UndoBatch { batch }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let heard = until_ended(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    assert_eq!(changed, std::slice::from_ref(&others[1]));
    assert!(
        matches!(&skipped[..], [(photo, Skip::ChangedSince)] if *photo == others[0]),
        "{skipped:?}"
    );
    driven.writes();
    assert_eq!(saved_rating(&others[0]).stars, 5);
    assert_eq!(saved_rating(&others[1]).stars, 0);
    remove(&active);
}

/// A rating on three photos with A active, then B, one of them, opened in a session of its
/// own, which holds no record of the batch: the notice's Undo takes it back on all three, B
/// live from the record the batch kept, as a photo not open is.
#[test]
fn undo_batch_takes_a_rating_back_on_a_photo_of_it_opened_since() {
    let active = scratch("batch-rate-reopened");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let named = [vec![active.clone()], others.clone()].concat();
    driven.run([three_stars(&named)]);
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended { batch, .. }) = ended(&heard) else {
        unreachable!()
    };
    let batch = *batch;
    driven.writes();
    driven.open(&others[0]);
    assert_eq!(driven.engine.open.as_ref().unwrap().rating().stars, 3);
    let events = driven.run([Command::UndoBatch { batch }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let heard = until_ended(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    assert_eq!((changed.len(), skipped.len()), (3, 0), "{skipped:?}");
    assert_eq!(
        driven.engine.open.as_ref().unwrap().rating(),
        rated(0, false, 0)
    );
    driven.writes();
    assert!(
        named
            .iter()
            .all(|photo| saved_rating(photo) == rated(0, false, 0))
    );
    remove(&active);
}

/// A rating on two photos with A active, then A's edit changed: the notice's Undo takes the
/// rating back on both, A's from the record the batch kept, though A's own next Undo is the
/// edit's change, which stays.
#[test]
fn undo_batch_takes_a_rating_back_under_a_later_edit() {
    let active = scratch("batch-rate-edited");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 1);
    let named = [vec![active.clone()], others.clone()].concat();
    driven.run([three_stars(&named)]);
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended { batch, .. }) = ended(&heard) else {
        unreachable!()
    };
    let batch = *batch;
    driven.run([Command::SetTool {
        tool: "soften".to_owned(),
        values: on("mix", 10.0),
    }]);
    let events = driven.run([Command::UndoBatch { batch }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let heard = until_ended(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    assert_eq!((changed.len(), skipped.len()), (2, 0), "{skipped:?}");
    let open = driven.engine.open.as_ref().unwrap();
    assert_eq!(open.rating(), rated(0, false, 0));
    assert!(open.edit.tool("soften").is_some());
    driven.writes();
    assert_eq!(saved_rating(&others[0]), rated(0, false, 0));
    remove(&active);
}

/// `SetMetadata` of the title `typed` naming `photos` (decision 110).
fn titled(photos: &[PathBuf], typed: Option<&str>) -> Command {
    Command::SetMetadata {
        photos: photos.to_vec(),
        values: Vec::new(),
        fields: vec![("dc:title".to_owned(), typed.map(str::to_owned))],
    }
}

/// The first copy's fields the sidecar beside `photo` holds, as saved: none where there is
/// no sidecar.
fn saved_fields(photo: &Path) -> Vec<apertrust_library::fields::FieldEntry> {
    let Ok(xml) = std::fs::read_to_string(sidecar::path_for(photo)) else {
        return Vec::new();
    };
    let file = sidecar::Edits::parse(&xml, 0).unwrap();
    file.copies
        .first()
        .map_or_else(Vec::new, |copy| copy.fields.clone())
}

/// The title the sidecar beside `photo` holds, as saved.
fn saved_title(photo: &Path) -> Option<String> {
    (saved_fields(photo).into_iter())
        .find(|entry| entry.field == "dc:title")
        .and_then(|entry| entry.value)
        .map(|value| value.shown())
}

/// A title on twelve photos, the active one among them, one with only darktable's `.xmp`
/// beside it and one open for viewing only: one batch, the active photo at once with an
/// undo record naming the twelve, the others by a quiet `set-metadata` job reading no raw,
/// each file, the active photo's too, holding the title at the batch's wall time, its log untouched, darktable's
/// fields copied into the new `.apxmp`, the view-only photo skipped and named, its file
/// untouched.
#[test]
fn a_title_on_twelve_photos_is_one_batch_the_active_photo_at_once() {
    let active = scratch("batch-title");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 11);
    let xmp = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF
        xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description
        xmlns:acdsee="http://ns.acdsee.com/iptc/1.0/" acdsee:notes="Warmer crop"/>
        </rdf:RDF></x:xmpmeta>"#;
    std::fs::write(apertrust_library::darktable::path_for(&others[0]), xmp).unwrap();
    let newer = sidecar::to_xml(&Edit::default(), OPERATIONS, TOOLS, "9.0.0")
        .replace(r#"apertrust:version="1""#, r#"apertrust:version="3""#);
    // A newer version's file, which this build opens for viewing only.
    assert!(newer.contains(r#"apertrust:version="3""#), "{newer}");
    std::fs::write(sidecar::path_for(&others[1]), &newer).unwrap();
    let named = [vec![active.clone()], others.clone()].concat();
    let events = driven.run([titled(&named, Some("Tram 28"))]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(changed(&events), std::slice::from_ref(&active));
    let open = driven.engine.open.as_ref().unwrap();
    let title = apertrust_library::fields::value(open.fields(), "dc:title");
    assert_eq!(title.map(|value| value.shown()).as_deref(), Some("Tram 28"));
    let undo = events.iter().rev().find_map(|event| match event {
        Event::History(history) => Some(history.undo),
        _ => None,
    });
    assert_eq!(
        undo,
        Some(Some(Move::Metadata {
            field: Some("dc:title"),
            photos: 12
        }))
    );
    let heard = until_ended(&mut driven);
    let added = heard.iter().find_map(|event| match event {
        Event::Job {
            event: JobEvent::Added { kind, quiet, .. },
            ..
        } => Some((*kind, *quiet)),
        _ => None,
    });
    assert_eq!(added, Some(("set-metadata", true)));
    let Some(BatchEvent::Ended {
        what,
        changed,
        skipped,
        named,
        ..
    }) = ended(&heard)
    else {
        unreachable!()
    };
    assert_eq!(*what, Batched::Metadata(vec!["dc:title".to_owned()]));
    assert_eq!((*named, changed.len()), (12, 11));
    assert!(
        matches!(&skipped[..], [(photo, Skip::ViewOnly(_))] if *photo == others[1]),
        "{skipped:?}"
    );
    driven.writes();
    assert_eq!(
        std::fs::read_to_string(sidecar::path_for(&others[1])).unwrap(),
        newer
    );
    let written: Vec<&PathBuf> = others.iter().filter(|photo| **photo != others[1]).collect();
    let wall = |photo: &Path| {
        let entry = saved_fields(photo)
            .into_iter()
            .find(|e| e.field == "dc:title");
        entry.and_then(|entry| entry.clock).map(|clock| clock.when)
    };
    let first = wall(written[0]);
    assert!(first.is_some());
    // The active photo, reached at once, at the same wall time.
    assert_eq!(
        wall(&active),
        first,
        "one wall time, the active photo's too"
    );
    for photo in &written {
        assert_eq!(saved_title(photo).as_deref(), Some("Tram 28"));
        assert_eq!(wall(photo), first, "one wall time, {}", photo.display());
        assert!(saved_log(photo).steps().is_empty(), "{}", photo.display());
    }
    // darktable's notes copied in, with a clock, at the first write.
    let notes = saved_fields(&others[0])
        .into_iter()
        .find(|e| e.field == "apertrust:notes");
    assert!(notes.is_some_and(|entry| entry.clock.is_some()));
    remove(&active);
}

/// A field or a value no field takes, with photos named, refuses the command whole: no
/// batch, no photo changed.
#[test]
fn a_metadata_batch_with_a_field_it_cannot_set_is_refused_whole() {
    let active = scratch("batch-title-refused");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let unknown = Command::SetMetadata {
        photos: others.clone(),
        values: Vec::new(),
        fields: vec![
            ("dc:title".to_owned(), Some("Tram".to_owned())),
            ("dc:subject".to_owned(), Some("harbour".to_owned())),
        ],
    };
    let events = driven.run([unknown]);
    assert!(
        matches!(failures(&events)[..], [SessionError::UnknownField { .. }]),
        "{events:?}"
    );
    assert!(driven.engine.batches.pending.is_empty());
    assert!(driven.engine.batches.remembered.is_empty());
    remove(&active);
}

/// A title on two photos that leaves the active one as it was is answered as written, so a
/// client waiting for the write stops waiting.
#[test]
fn a_metadata_batch_leaving_the_active_photo_as_it_was_is_answered_saved() {
    let active = scratch("batch-title-same");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 1);
    driven.run([titled(std::slice::from_ref(&active), Some("Tram 28"))]);
    driven.writes();
    let named = [vec![active.clone()], others.clone()].concat();
    let events = driven.run([titled(&named, Some("Tram 28"))]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(changed(&events).is_empty(), "{events:?}");
    let through = driven.engine.applied;
    let saved = driven.writes();
    assert!(
        (saved.iter()).any(|e| matches!(e, Event::Saved { through: t, .. } if *t >= through)),
        "{saved:?}"
    );
    until_ended(&mut driven);
    driven.writes();
    assert_eq!(saved_title(&others[0]).as_deref(), Some("Tram 28"));
    remove(&active);
}

/// The sidecar beside `photo` retitled `title` at a clock after its own, as another
/// program would write it.
fn retitle(photo: &Path, title: &str) {
    use apertrust_library::clock::{Clock, MachineId};
    use apertrust_library::fields::FieldValue;
    let path = sidecar::path_for(photo);
    let mut file = sidecar::Edits::parse(&std::fs::read_to_string(&path).unwrap(), 0).unwrap();
    let copy = crate::session::fields::copy_mut(&mut file);
    let latest = copy.clocks.iter().max().copied();
    let wall = apertrust_library::clock::wall_clock() + 1_000;
    let clock = Clock::at(wall, latest.as_ref(), MachineId::UNKNOWN);
    let value = FieldValue::LangAlt(vec![("x-default".to_owned(), title.to_owned())]);
    apertrust_library::fields::set(&mut copy.fields, "dc:title", Some(value), clock);
    copy.clocks.push(clock);
    std::fs::write(&path, file.to_xml()).unwrap();
}

/// A title on three photos, the active one among them, then one of the others retitled by
/// another program: Undo on the active photo takes the batch back there and on the other photo still
/// holding it, and names the one changed since, which keeps its own; Redo puts it back on
/// those Undo took it back on; the notice's Undo takes it back again from another photo.
#[test]
fn undo_takes_a_title_back_where_it_still_holds_and_names_a_photo_changed_since() {
    let active = scratch("batch-title-undo");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    std::fs::write(&active, b"a raw").ok();
    let named = [vec![active.clone()], others.clone()].concat();
    driven.run([titled(&named, Some("Tram 28"))]);
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended { batch, .. }) = ended(&heard) else {
        unreachable!()
    };
    let batch = *batch;
    // The first other retitled since, as by another program.
    driven.writes();
    retitle(&others[0], "Tram 12");
    driven.run([Command::Undo]);
    let heard = until_ended(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    assert_eq!(changed, &[active.clone(), others[1].clone()]);
    assert!(
        matches!(&skipped[..], [(photo, Skip::ChangedSince)] if *photo == others[0]),
        "{skipped:?}"
    );
    driven.writes();
    assert_eq!(saved_title(&others[0]).as_deref(), Some("Tram 12"));
    assert_eq!(saved_title(&others[1]), None);
    let open = driven.engine.open.as_ref().unwrap();
    assert_eq!(
        apertrust_library::fields::value(open.fields(), "dc:title"),
        None
    );
    // Redo puts it back where Undo took it back.
    driven.run([Command::Redo]);
    let heard = until_ended(&mut driven);
    let [(action, changed, _)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::PutBack);
    assert_eq!(changed, &[active.clone(), others[1].clone()]);
    driven.writes();
    assert_eq!(saved_title(&others[0]).as_deref(), Some("Tram 12"));
    assert_eq!(saved_title(&others[1]).as_deref(), Some("Tram 28"));
    // The notice's Undo, from a photo outside the batch.
    let outside = photos(&active, "outside", 1).remove(0);
    driven.open(&outside);
    let events = driven.run([Command::UndoBatch { batch }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let heard = until_ended(&mut driven);
    let [(action, changed, _)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    assert_eq!(changed.len(), 2, "{changed:?}");
    driven.writes();
    assert_eq!(saved_title(&active), None);
    assert_eq!(saved_title(&others[1]), None);
    assert_eq!(saved_title(&others[0]).as_deref(), Some("Tram 12"));
    remove(&active);
}

/// A title on many photos cancelled midway keeps the photos written, and the notice's
/// Undo takes the batch back on those alone.
#[test]
fn a_cancelled_title_batch_keeps_those_written_and_undo_takes_them_back() {
    let active = scratch("batch-title-cancel");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 30);
    let mut heard = driven.run([titled(&others, Some("Tram 28"))]);
    let deadline = Instant::now() + TEST_WAIT;
    let job = loop {
        assert!(Instant::now() < deadline, "the job is added");
        heard.extend(driven.saved.events());
        let added = heard.iter().find_map(|event| match event {
            Event::Job {
                event: JobEvent::Added { job, .. },
                ..
            } => Some(*job),
            _ => None,
        });
        if let Some(job) = added {
            break job;
        }
    };
    for _ in 0..5 {
        let route = next_route(&mut driven);
        driven.engine.batches.routes.push(route);
        driven.engine.take_routes();
    }
    let sixth = next_route(&mut driven);
    driven.run([Command::CancelJob { job }]);
    driven.engine.batches.routes.push(sixth);
    driven.engine.take_routes();
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended {
        batch,
        changed,
        cancelled,
        ..
    }) = ended(&heard)
    else {
        unreachable!()
    };
    assert!(*cancelled);
    assert_eq!(changed, &others[..5]);
    let batch = *batch;
    driven.writes();
    let titled_now = |photo: &PathBuf| saved_title(photo).is_some();
    assert_eq!(others.iter().filter(|photo| titled_now(photo)).count(), 5);
    driven.run([Command::UndoBatch { batch }]);
    let heard = until_ended(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    assert_eq!((changed.len(), skipped.len()), (5, 0), "{skipped:?}");
    driven.writes();
    assert!(!others.iter().any(titled_now));
    remove(&active);
}

/// A file another program changes between the job's read and its write is read again: the
/// title lands beside the other program's field.
#[test]
fn a_title_batch_reads_a_file_changed_before_its_write_again() {
    let active = scratch("batch-title-changed");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 1);
    driven.run([titled(&others, Some("Tram 28"))]);
    let route = next_route(&mut driven);
    // Another program's city, written after the job read the file.
    let mut file = sidecar::Edits::new(BUILD);
    let copy = crate::session::fields::copy_mut(&mut file);
    let clock =
        apertrust_library::clock::Clock::at(1, None, apertrust_library::clock::MachineId::UNKNOWN);
    let city = apertrust_library::fields::FieldValue::Text("Lisbon".to_owned());
    apertrust_library::fields::set(&mut copy.fields, "photoshop:City", Some(city), clock);
    copy.clocks.push(clock);
    std::fs::write(sidecar::path_for(&others[0]), file.to_xml()).unwrap();
    driven.engine.batches.routes.push(route);
    driven.engine.take_routes();
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended {
        changed, skipped, ..
    }) = ended(&heard)
    else {
        unreachable!()
    };
    assert_eq!((changed, skipped.len()), (&others, 0), "{skipped:?}");
    driven.writes();
    let fields = saved_fields(&others[0]);
    assert!(fields.iter().any(|entry| entry.field == "photoshop:City"));
    assert_eq!(saved_title(&others[0]).as_deref(), Some("Tram 28"));
    remove(&active);
}

/// A title's batch and a style's on one photo land in the order sent, one batch job at a
/// time.
#[test]
fn a_title_batch_and_a_style_land_in_the_order_sent() {
    let active = scratch("batch-title-order");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 1);
    driven.run([titled(&others, Some("Tram 28")), warm(40.0, &others)]);
    let heard = until_ends(&mut driven, 2);
    let whats: Vec<Batched> = (heard.iter())
        .filter_map(|event| match event {
            Event::Batch(BatchEvent::Ended { what, .. }) => Some(what.clone()),
            _ => None,
        })
        .collect();
    assert!(
        matches!(whats[..], [Batched::Metadata(_), Batched::Style(_)]),
        "{whats:?}"
    );
    driven.writes();
    assert_eq!(saved_title(&others[0]).as_deref(), Some("Tram 28"));
    assert!(grained(&others[0]));
    remove(&active);
}

/// The title the turn's `Metadata` fact tells, if it sent one.
fn told_title(events: &[Event]) -> Option<Option<String>> {
    events.iter().rev().find_map(|event| match event {
        Event::Metadata(state) => Some(
            (state.fields.iter())
                .find(|(field, _)| field == "dc:title")
                .and_then(|(_, value)| value.as_ref())
                .map(|value| value.shown()),
        ),
        _ => None,
    })
}

/// A title's batch reaching a photo opened while its job runs, through the job's route, and
/// its Undo reaching it the same way, each tells the photo's fields (`Metadata`).
#[test]
fn a_title_routed_to_the_open_photo_is_told() {
    let active = scratch("batch-title-routed");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 1);
    driven.run([titled(&others, Some("Tram 28"))]);
    let route = next_route(&mut driven);
    driven.open(&others[0]);
    driven.engine.batches.routes.push(route);
    let events = driven.engine.take_routes();
    assert_eq!(told_title(&events), Some(Some("Tram 28".to_owned())));
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended { batch, .. }) = ended(&heard) else {
        unreachable!()
    };
    let batch = *batch;
    driven.writes();
    // Opened again in a session of its own, which holds no record of the batch: the
    // notice's Undo reaches it by the job's route.
    driven.open(&active);
    driven.open(&others[0]);
    driven.run([Command::UndoBatch { batch }]);
    let route = next_route(&mut driven);
    driven.engine.batches.routes.push(route);
    let events = driven.engine.take_routes();
    assert_eq!(told_title(&events), Some(None));
    remove(&active);
}

/// A photo whose title was changed since the batch and set back to the batch's value, at a
/// later clock, keeps it: Undo takes back only a field that still holds the batch's clock.
#[test]
fn undo_leaves_a_title_set_back_to_the_batch_s_value_since() {
    let active = scratch("batch-title-set-back");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    driven.run([titled(&others, Some("Tram 28"))]);
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended { batch, .. }) = ended(&heard) else {
        unreachable!()
    };
    let batch = *batch;
    driven.writes();
    retitle(&others[0], "Tram 12");
    retitle(&others[0], "Tram 28");
    driven.run([Command::UndoBatch { batch }]);
    let heard = until_ended(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    assert_eq!(changed, std::slice::from_ref(&others[1]));
    assert!(
        matches!(&skipped[..], [(photo, Skip::ChangedSince)] if *photo == others[0]),
        "{skipped:?}"
    );
    driven.writes();
    assert_eq!(saved_title(&others[0]).as_deref(), Some("Tram 28"));
    assert_eq!(saved_title(&others[1]), None);
    remove(&active);
}

/// A title and three stars on three photos, the open one among them, taken in a turn just
/// before the session ends, as the app sends a Metadata draft as it quits with no alert to
/// ask, the title's job holding its first photo handed over: the end carries both batches
/// out, every photo's sidecar holding them (decision 110).
#[test]
fn batches_of_fields_a_turn_started_are_carried_out_as_the_session_ends() {
    let active = scratch("batch-fields-at-end");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let named = [vec![active.clone()], others.clone()].concat();
    let events = driven.run([titled(&named, Some("Tram 28")), three_stars(&named)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    // Taken in as the engine thread's loop takes it while the client drops its handle.
    let route = next_route(&mut driven);
    driven.engine.batches.routes.push(route);
    let Driven { engine, inbox, .. } = driven;
    engine.finish(inbox);
    for photo in &named {
        assert_eq!(
            saved_title(photo).as_deref(),
            Some("Tram 28"),
            "{}",
            photo.display()
        );
        assert_eq!(saved_rating(photo).stars, 3, "{}", photo.display());
    }
    remove(&active);
}

/// A title and three stars on three photos, the open one among them, set as the client
/// drops its handle, as the session's end applies what is still queued: each a batch, which
/// the end carries out, every photo's sidecar holding them (decision 110).
#[test]
fn batches_set_as_the_session_ends_reach_every_photo() {
    let active = scratch("batch-fields-ending");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let named = [vec![active.clone()], others.clone()].concat();
    let sent = [titled(&named, Some("Tram 28")), three_stars(&named)];
    driven
        .engine
        .apply_edits(sent.map(|command| (Instant::now(), command)).to_vec());
    let Driven { engine, inbox, .. } = driven;
    engine.finish(inbox);
    for photo in &named {
        assert_eq!(
            saved_title(photo).as_deref(),
            Some("Tram 28"),
            "{}",
            photo.display()
        );
        assert_eq!(saved_rating(photo).stars, 3, "{}", photo.display());
    }
    remove(&active);
}

/// A title and three stars on two other photos, then the second opened before either job
/// reaches it, and its own title and two stars set as the client drops its handle: the end
/// carries the batches out, but the photo keeps the title and rating set on it after them
/// (decision 109).
#[test]
fn fields_set_as_the_session_ends_land_after_earlier_batches_on_the_photo() {
    let active = scratch("batch-fields-after");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let events = driven.run([titled(&others, Some("Tram 28")), three_stars(&others)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    driven.open(&others[1]);
    let mine = [
        titled(&[], Some("Lisbon")),
        Command::Rate {
            photos: Vec::new(),
            change: RatingChange::Stars(2),
        },
    ];
    driven
        .engine
        .apply_edits(mine.map(|command| (Instant::now(), command)).to_vec());
    let Driven { engine, inbox, .. } = driven;
    engine.finish(inbox);
    assert_eq!(saved_title(&others[0]).as_deref(), Some("Tram 28"));
    assert_eq!(saved_rating(&others[0]).stars, 3);
    assert_eq!(saved_title(&others[1]).as_deref(), Some("Lisbon"));
    assert_eq!(saved_rating(&others[1]).stars, 2);
    remove(&active);
}

/// `ApplyEdit` of an edit copied from [`COPIED_FROM`], Grain at `strength`, on `photos`.
fn copied(strength: f32, photos: &[PathBuf]) -> Command {
    Command::ApplyEdit {
        from: PathBuf::from("/photos").join(COPIED_FROM),
        tools: vec![("grain".to_owned(), on("strength", strength))],
        photos: photos.to_vec(),
    }
}

/// A copied edit on three photos, one of them open: one batch in the three sidecars, every
/// step noted with the photo it came from, the job `apply-edit`, quiet, and one `Ended` of
/// [`Batched::Edit`]; one Undo on the active photo takes the batch back on all three.
#[test]
fn an_applied_edit_on_three_photos_one_open_is_one_batch_in_three_sidecars() {
    let active = scratch("batch-edit-three");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let named = [vec![active.clone()], others.clone()].concat();
    let events = driven.run([copied(40.0, &named)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(changed(&events), std::slice::from_ref(&active));
    let open = driven.engine.open.as_ref().unwrap();
    let ours = batches(open.history.log());
    assert_eq!(ours.len(), 1);
    let heard = until_ended(&mut driven);
    let added = heard.iter().find_map(|event| match event {
        Event::Job {
            event: JobEvent::Added { kind, quiet, .. },
            ..
        } => Some((*kind, *quiet)),
        _ => None,
    });
    assert_eq!(added, Some(("apply-edit", true)));
    assert_eq!(changed(&heard), others);
    let all: Vec<Event> = events.into_iter().chain(heard).collect();
    let [(action, changed, skipped)] = &ends(&all)[..] else {
        panic!("one Ended: {all:?}")
    };
    assert_eq!(*action, BatchAction::Applied);
    assert_eq!((changed.len(), skipped.len()), (3, 0));
    let Some(BatchEvent::Ended { batch, what, .. }) = ended(&all) else {
        unreachable!()
    };
    assert_eq!(*batch, ours[0]);
    assert_eq!(*what, Batched::Edit(COPIED_FROM.to_owned()));
    driven.writes();
    let note = Some(crate::history::Note::applied_from(COPIED_FROM));
    for photo in &named {
        let log = saved_log(photo);
        assert_eq!(batches(&log), ours, "{}", photo.display());
        let made: Vec<_> = (log.steps().iter())
            .filter(|step| step.batch == Some(ours[0]))
            .collect();
        assert!(!made.is_empty(), "{}", photo.display());
        assert!(
            made.iter()
                .all(|step| step.note == note && step.styles.is_none())
        );
    }
    // One Undo, on the active photo, takes it back on all three.
    let undone = driven.run([Command::Undo]);
    assert!(failures(&undone).is_empty(), "{undone:?}");
    let heard = until_ended(&mut driven);
    let [(action, changed, skipped)] = &ends(&heard)[..] else {
        panic!("{heard:?}")
    };
    assert_eq!(*action, BatchAction::TakenBack);
    assert_eq!((changed.len(), skipped.len()), (3, 0));
    driven.writes();
    assert!(named.iter().all(|photo| !grained(photo)));
    remove(&active);
}

/// The active photo, its edit open for viewing only, is skipped and named among the photos
/// of a copied edit, its file untouched; the others change, and the command is never
/// refused.
#[test]
fn an_applied_edit_skips_and_names_a_view_only_photo() {
    let active = scratch("batch-edit-view-only");
    let newer = sidecar::to_xml(&Edit::default(), OPERATIONS, TOOLS, "9.0.0")
        .replace(r#"apertrust:version="1""#, r#"apertrust:version="3""#);
    let view_only = sidecar::path_for(&active);
    std::fs::write(&view_only, &newer).unwrap();
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    assert!(driven.engine.open.as_ref().unwrap().view_only.is_some());
    let others = photos(&active, "other", 2);
    let named = [vec![active.clone()], others.clone()].concat();
    let events = driven.run([copied(40.0, &named)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended {
        changed, skipped, ..
    }) = ended(&heard)
    else {
        unreachable!()
    };
    assert_eq!(changed, &others);
    assert!(
        matches!(&skipped[..], [(photo, Skip::ViewOnly(_))] if *photo == active),
        "{skipped:?}"
    );
    driven.writes();
    assert!(others.iter().all(|photo| grained(photo)));
    assert_eq!(std::fs::read_to_string(&view_only).unwrap(), newer);
    remove(&active);
}

/// A style on three photos, the open one among them, sent as the client drops its handle,
/// as the session's end applies what is still queued: a batch, as in a turn, which the end
/// carries out, every photo's sidecar holding it in one batch (decision 109).
#[test]
fn a_style_on_several_photos_sent_as_the_session_ends_reaches_every_photo() {
    let active = scratch("batch-style-ending");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let named = [vec![active.clone()], others.clone()].concat();
    let sent = [warm(40.0, &named)];
    driven
        .engine
        .apply_edits(sent.map(|command| (Instant::now(), command)).to_vec());
    let Driven { engine, inbox, .. } = driven;
    engine.finish(inbox);
    let ours = batches(&saved_log(&active));
    assert_eq!(ours.len(), 1);
    for photo in &named {
        assert_eq!(batches(&saved_log(photo)), ours, "{}", photo.display());
    }
    remove(&active);
}

/// A copied edit on two photos, the open one not among them, sent as the client drops its
/// handle: a batch, as in a turn, which the end carries out on both, the open photo left
/// as it was (decision 109).
#[test]
fn a_copied_edit_on_other_photos_sent_as_the_session_ends_reaches_every_photo() {
    let active = scratch("batch-edit-ending");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let sent = [copied(40.0, &others)];
    driven
        .engine
        .apply_edits(sent.map(|command| (Instant::now(), command)).to_vec());
    let Driven { engine, inbox, .. } = driven;
    engine.finish(inbox);
    for photo in &others {
        assert!(grained(photo), "{}", photo.display());
    }
    assert!(!grained(&active));
    remove(&active);
}

/// A style on two other photos, the second opened before the job reaches it, then Grain
/// set there as the client drops its handle: the end carries the style out, but the photo
/// keeps the Grain set on it after the style (decision 109).
#[test]
fn an_edit_made_as_the_session_ends_lands_after_a_style_still_to_come_on_the_photo() {
    let active = scratch("batch-style-after");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    driven.run([warm(40.0, &others)]);
    // The job holds its first photo's route; the second, not reached, opens.
    let first = next_route(&mut driven);
    driven.open(&others[1]);
    let mine = Command::SetTool {
        tool: "grain".to_owned(),
        values: on("strength", 10.0),
    };
    driven.engine.apply_edits(vec![(Instant::now(), mine)]);
    driven.engine.batches.routes.push(first);
    let Driven { engine, inbox, .. } = driven;
    engine.finish(inbox);
    let strength = |photo: &Path| {
        let log = saved_log(photo);
        (log.fold().tool("grain")).and_then(|grain| grain.number("strength"))
    };
    assert_eq!(strength(&others[0]), Some(40.0));
    assert_eq!(strength(&others[1]), Some(10.0));
    remove(&active);
}

/// A style on three photos, the open one among them, then `UndoBatch` naming it, sent as
/// the client drops its handle: taken back on the open photo as in a turn and stopped on
/// the others, so the end carries it out on none (decision 109).
#[test]
fn a_style_taken_back_as_the_session_ends_is_left_on_no_photo() {
    let active = scratch("batch-undo-ending");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let named = [vec![active.clone()], others.clone()].concat();
    // Applied as the end applies the two in a row, the batch's id read between them.
    driven
        .engine
        .apply_edits(vec![(Instant::now(), warm(40.0, &named))]);
    let batch = driven.engine.batches.remembered.back().unwrap().batch.id;
    driven
        .engine
        .apply_edits(vec![(Instant::now(), Command::UndoBatch { batch })]);
    let Driven { engine, inbox, .. } = driven;
    engine.finish(inbox);
    for photo in &named {
        assert!(!grained(photo), "{}", photo.display());
    }
    remove(&active);
}

/// A style on three photos, the open one among them, then Undo there, sent as the client
/// drops its handle: Undo takes it back on the open photo and stops it on the others, as
/// a turn's take-back would leave them, no photo with it (decision 109).
#[test]
fn undo_over_a_style_as_the_session_ends_leaves_it_on_no_photo() {
    let active = scratch("batch-undo-step-ending");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 2);
    let named = [vec![active.clone()], others.clone()].concat();
    let sent = [warm(40.0, &named), Command::Undo];
    driven
        .engine
        .apply_edits(sent.map(|command| (Instant::now(), command)).to_vec());
    let Driven { engine, inbox, .. } = driven;
    engine.finish(inbox);
    for photo in &named {
        assert!(!grained(photo), "{}", photo.display());
    }
    remove(&active);
}

/// `batch`, a batch of fields on the open photo and one other, ended in a turn, then Soften
/// set on the open photo, so its own Undo no longer moves over the batch, and `UndoBatch`
/// naming the batch sent as the client drops its handle; the open photo and the other once
/// the session has ended, Soften kept on the open one.
fn fields_taken_back_under_an_edit_as_the_session_ends(
    name: &str,
    batch: impl FnOnce(&[PathBuf]) -> Command,
) -> (PathBuf, PathBuf) {
    let active = scratch(name);
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 1);
    let named = [vec![active.clone()], others.clone()].concat();
    driven.run([batch(&named)]);
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended { batch, .. }) = ended(&heard) else {
        unreachable!()
    };
    let batch = *batch;
    driven.run([Command::SetTool {
        tool: "soften".to_owned(),
        values: on("mix", 10.0),
    }]);
    driven
        .engine
        .apply_edits(vec![(Instant::now(), Command::UndoBatch { batch })]);
    let Driven { engine, inbox, .. } = driven;
    engine.finish(inbox);
    assert!(saved_log(&active).fold().tool("soften").is_some());
    (active, others[0].clone())
}

/// Three stars on two photos, then Soften on the open one and `UndoBatch` sent as the
/// client drops its handle: the open photo's rating taken back from the record the batch
/// kept, as the job's route takes it live in a turn, Soften kept, and the batch stopped on
/// the other, which keeps its three stars (decision 109).
#[test]
fn a_rating_taken_back_under_a_later_edit_as_the_session_ends() {
    let (active, other) =
        fields_taken_back_under_an_edit_as_the_session_ends("batch-rate-edited-ending", |named| {
            three_stars(named)
        });
    assert_eq!(saved_rating(&active), rated(0, false, 0));
    assert_eq!(saved_rating(&other).stars, 3);
    remove(&active);
}

/// A title on two photos, then Soften on the open one and `UndoBatch` sent as the client
/// drops its handle: the open photo's title taken back from the record the batch kept,
/// Soften kept, and the batch stopped on the other, which keeps the title (decision 110).
#[test]
fn a_title_taken_back_under_a_later_edit_as_the_session_ends() {
    let (active, other) =
        fields_taken_back_under_an_edit_as_the_session_ends("batch-title-edited-ending", |named| {
            titled(named, Some("Tram 28"))
        });
    assert_eq!(saved_title(&active), None);
    assert_eq!(saved_title(&other).as_deref(), Some("Tram 28"));
    remove(&active);
}

/// Three stars on the open photo and one other, then Soften on the open one, so its own Undo
/// no longer moves over the batch, and `UndoBatch` in a turn while every worker is busy, so
/// the take-back's job is still queued when the session ends: the open photo's rating taken
/// back from the record the batch kept, as its job's route would take it live, Soften kept,
/// and the batch stopped on the other, which keeps its three stars (decision 109).
#[test]
fn a_rating_taken_back_by_a_job_still_queued_as_the_session_ends() {
    let active = scratch("batch-rate-queued-take-back");
    let mut driven = Driven::new(TOOLS);
    driven.open(&active);
    let others = photos(&active, "other", 1);
    let named = [vec![active.clone()], others.clone()].concat();
    driven.run([three_stars(&named)]);
    let heard = until_ended(&mut driven);
    let Some(BatchEvent::Ended { batch, .. }) = ended(&heard) else {
        unreachable!()
    };
    let batch = *batch;
    driven.run([Command::SetTool {
        tool: "soften".to_owned(),
        values: on("mix", 10.0),
    }]);
    // Every worker held, so the take-back's job waits behind them.
    let (told, _heard) = Heard::start();
    let mut gos = Vec::new();
    for n in 0..apertrust_base::jobs::workers(64) {
        let label: &'static str = Box::leak(format!("busy {n}").into_boxed_str());
        let (job, go) = Synthetic::new(label, Queue::UserForeground, 1, &told).held();
        driven.run([Command::Test(TestCommand::Synthetic(job))]);
        gos.push(go);
    }
    let events = driven.run([Command::UndoBatch { batch }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(driven.engine.batches.pending[0].job().is_some());
    drop(gos);
    let Driven { engine, inbox, .. } = driven;
    engine.finish(inbox);
    assert!(saved_log(&active).fold().tool("soften").is_some());
    assert_eq!(saved_rating(&active), rated(0, false, 0));
    assert_eq!(saved_rating(&others[0]).stars, 3);
    remove(&active);
}
