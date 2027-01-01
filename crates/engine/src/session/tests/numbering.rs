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

//! Numbers and order: what each command is numbered, and the kind and order of the events.

use super::*;

#[test]
fn each_photo_opened_carries_the_number_its_open_was_sent_with() {
    let gpu = gpu();
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let opened = |open: u64| move |e: &Event| matches!(e, Event::Opened(p) if p.open == open);
    // Each opened in turn: a second sent at once would cancel the first (decision 77).
    let first = session.send(Command::Open(PathBuf::from("first.ARW")));
    let mut events = until(&session, &wakes, opened(first));
    let second = session.send(Command::Open(PathBuf::from("second.ARW")));
    events.extend(until(&session, &wakes, opened(second)));
    let opened: Vec<(u64, &Path)> = events
        .iter()
        .filter_map(|e| match e {
            Event::Opened(photo) => Some((photo.open, photo.path.as_path())),
            _ => None,
        })
        .collect();
    let expected = [(first, "first.ARW"), (second, "second.ARW")];
    assert_eq!(opened, expected.map(|(n, p)| (n, Path::new(p))));
}

/// A command the session refuses at once, with no photo open, naming `field`: a
/// field set on a photo not open, refused before any batch.
fn unknown_field(field: String) -> Command {
    Command::SetMetadata {
        photos: vec![PathBuf::from("/nowhere/photo.ARW")],
        fields: vec![(field, None)],
        values: Vec::new(),
    }
}

/// The fields the refusals among `events` name, by the number the engine counted.
fn refused_fields(events: &[Event]) -> Vec<(u64, String)> {
    (events.iter())
        .filter_map(|e| match e {
            Event::Failed(SessionError::Refused { command, error }) => match &**error {
                SessionError::UnknownField { field } => Some((*command, field.clone())),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

/// A sender and its clones number on the session's counter with `Session::send`, and
/// the engine thread takes the commands in the order of their numbers, whichever handle
/// sent them and from whichever thread.
#[test]
fn senders_number_on_the_session_s_counter_in_the_engine_s_order() {
    let gpu = gpu();
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let sender = session.sender();
    let clone = sender.clone();
    let mut sent = vec![
        (
            session.send(unknown_field("session 1".to_owned())),
            "session 1".to_owned(),
        ),
        (
            sender.send(unknown_field("sender 1".to_owned())),
            "sender 1".to_owned(),
        ),
        (
            clone.send(unknown_field("clone 1".to_owned())),
            "clone 1".to_owned(),
        ),
        (
            session.send(unknown_field("session 2".to_owned())),
            "session 2".to_owned(),
        ),
    ];
    assert_eq!(
        sent.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
        [1, 2, 3, 4]
    );
    // Two threads at once, each its own clone, with the session's handle between them.
    let threads = std::thread::scope(|scope| {
        let threads = [sender.clone(), clone.clone()].map(|sender| {
            scope.spawn(move || {
                let name = format!("{:?}", std::thread::current().id());
                (0..200)
                    .map(|i| {
                        let field = format!("{name} {i}");
                        (sender.send(unknown_field(field.clone())), field)
                    })
                    .collect::<Vec<_>>()
            })
        });
        for i in 0..200 {
            let field = format!("between {i}");
            sent.push((session.send(unknown_field(field.clone())), field));
        }
        threads.map(|thread| thread.join().expect("the sending thread ends"))
    });
    sent.extend(threads.into_iter().flatten());
    sent.sort();
    let numbers: Vec<u64> = sent.iter().map(|(n, _)| *n).collect();
    assert_eq!(numbers, (1..=604).collect::<Vec<_>>(), "no gap, no repeat");
    let events = until(&session, &wakes, |e| {
        matches!(e, Event::Failed(SessionError::Refused { command: 604, .. }))
    });
    assert_eq!(refused_fields(&events), sent);
}

/// A sender outlives the session's handle: its commands go nowhere, still numbered.
#[test]
fn a_sender_after_the_session_has_dropped_sends_nowhere() {
    let gpu = gpu();
    let (session, _wakes) = start_with(&gpu, &[], synthetic);
    let sender = session.sender();
    assert_eq!(session.send(unknown_field("before".to_owned())), 1);
    drop(session);
    assert_eq!(sender.send(unknown_field("after".to_owned())), 2);
    assert_eq!(sender.clone().send(unknown_field("again".to_owned())), 3);
}

/// Every event's kind, stated again by a match with no catch-all, so a new variant
/// stops this test from building until its kind is decided (decision 59, rule 1).
fn kind(event: &Event) -> Topic {
    match event {
        Event::OpenPreview(_) => Topic::Fact(Fact::OpenPreview),
        Event::Opened(_) => Topic::Notice,
        Event::Values(_) => Topic::Fact(Fact::Values),
        Event::Frame(_) => Topic::Fact(Fact::Frame),
        Event::Moved(_) => Topic::Fact(Fact::Moved),
        Event::Scopes(_) => Topic::Fact(Fact::Scopes),
        Event::Readout(_) => Topic::Notice,
        Event::Picker { .. } => Topic::Fact(Fact::Picker),
        Event::PhotoMode { .. } => Topic::Fact(Fact::PhotoMode),
        Event::Saved { .. } => Topic::Notice,
        Event::Batch(_) => Topic::Notice,
        Event::Job { event, .. } => match *event {
            JobEvent::Added { .. } | JobEvent::Ended { .. } => Topic::Notice,
            JobEvent::Progress { job, .. } => Topic::Fact(Fact::Progress(job)),
            JobEvent::Title { job, .. } => Topic::Fact(Fact::Title(job)),
            JobEvent::Detail { job, .. } => Topic::Fact(Fact::Detail(job)),
            JobEvent::Destination { job, .. } => Topic::Fact(Fact::Destination(job)),
            JobEvent::State { job, .. } => Topic::Fact(Fact::State(job)),
        },
        Event::Export { status, .. } => match status {
            ExportStatus::Started { .. }
            | ExportStatus::Done { .. }
            | ExportStatus::Finished(_) => Topic::Notice,
        },
        Event::ExportPreview { .. } => Topic::Fact(Fact::ExportPreview),
        Event::Summary { .. } => Topic::Fact(Fact::Summary),
        Event::UpdateDownload { .. } => Topic::Notice,
        Event::TextChoices { .. } => Topic::Notice,
        Event::Library(event) => match event {
            LibraryEvent::Opened { .. }
            | LibraryEvent::Subfolders { .. }
            | LibraryEvent::SubfoldersOf { .. }
            | LibraryEvent::Listed { .. }
            | LibraryEvent::Failed { .. }
            | LibraryEvent::Taken { .. }
            | LibraryEvent::Closed { .. }
            | LibraryEvent::Thumbnail { .. }
            | LibraryEvent::PhotoThumbnail { .. }
            | LibraryEvent::PhotoRating { .. }
            | LibraryEvent::Walked { .. }
            | LibraryEvent::SourceListed { .. }
            | LibraryEvent::SourceTaken { .. }
            | LibraryEvent::SourceFailed { .. }
            | LibraryEvent::SourceChecked { .. }
            | LibraryEvent::Volumes { .. }
            | LibraryEvent::CardIn { .. }
            | LibraryEvent::CardOut { .. }
            | LibraryEvent::ImportPreview { .. }
            | LibraryEvent::Imported { .. }
            | LibraryEvent::SamplesRelease { .. }
            | LibraryEvent::SamplesGot { .. }
            | LibraryEvent::SamplesFailed { .. } => Topic::Notice,
        },
        Event::Cache(event) => match event {
            CacheEvent::Sizes { .. } | CacheEvent::NoCache => Topic::Fact(Fact::Cache),
        },
        Event::History(_) => Topic::Fact(Fact::History),
        Event::Selection(_) => Topic::Fact(Fact::Selection),
        Event::View(_) => Topic::Fact(Fact::View),
        Event::Rating(_) => Topic::Fact(Fact::Rating),
        Event::Metadata(_) => Topic::Fact(Fact::Metadata),
        Event::Rated { .. } => Topic::Notice,
        Event::Notice { .. } => Topic::Notice,
        Event::Failed(_) => Topic::Notice,
    }
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one event of each variant, written out as data"
)]
fn every_event_states_whether_it_is_a_fact_or_a_notice() {
    let gpu = gpu();
    let path = scratch("topics");
    let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
    session.send(Command::Resize {
        width: 64,
        height: 48,
    });
    let mut events = open_live(&session, &wakes, &path);
    session.send(Command::Scopes(Some(Graphs::default())));
    let sent = session.send(set("brightness", ControlValue::Number(0.2), true));
    events.extend(until(&session, &wakes, |e| matches!(e, Event::Scopes(_))));
    let saved = |e: &Event| matches!(e, Event::Saved { through, .. } if *through >= sent);
    if !events.iter().any(saved) {
        events.extend(until(&session, &wakes, saved));
    }
    // Two jobs, whose facts are their own, each reporting its whole row.
    let (told, _heard) = Heard::start();
    let mut ids = Vec::new();
    for label in ["first", "second"] {
        let job = Synthetic::new(label, Queue::UserBackground, 2, &told).reporting();
        let command = session.send(Command::Test(TestCommand::Synthetic(job)));
        ids.push(follow(&session, &wakes, &mut events, command, ended).0);
    }
    drop(session);
    let one = ids[0];
    events.extend([
        Event::Export {
            job: one,
            status: ExportStatus::Started {
                index: 0,
                source: path.clone(),
            },
        },
        Event::Export {
            job: one,
            status: ExportStatus::Done {
                index: 0,
                result: PhotoResult::Failed(Failure {
                    cause: Cause::Render,
                    file: None,
                    message: "no".to_owned(),
                }),
            },
        },
        Event::Export {
            job: one,
            status: ExportStatus::Finished(Summary::default()),
        },
        Event::ExportPreview {
            through: 1,
            preview: Box::new(ExportPreview {
                problem: None,
                sequence_added: false,
                not_here: Vec::new(),
                names: Vec::new(),
                size: None,
                folders: Vec::new(),
            }),
        },
        Event::Failed(SessionError::Stopped),
        Event::Rated {
            photo: path.clone(),
            rating: Rating::default(),
        },
        Event::Notice {
            message: crate::jobs::Message::new("tool-sample-control-size-fallback"),
        },
        Event::Picker {
            through: 3,
            reading: None,
        },
        Event::Summary {
            through: 4,
            summary: Arc::default(),
        },
        Event::Batch(BatchEvent::Changed {
            batch: BatchId(1),
            photo: path.clone(),
            edit: library::EditState::Edited,
        }),
        Event::Cache(CacheEvent::NoCache),
        Event::Cache(CacheEvent::sizes(
            Default::default(),
            apertrust_base::cache::Limit::Unlimited,
        )),
    ]);
    let folder = path.parent().unwrap().to_owned();
    events.extend(
        [
            LibraryEvent::Opened {
                open: 1,
                name: "topics".to_owned(),
                folder,
                card: None,
            },
            LibraryEvent::Subfolders {
                open: 1,
                names: Vec::new(),
            },
            LibraryEvent::Listed {
                open: 1,
                photos: Vec::new(),
                done: true,
            },
            LibraryEvent::Failed {
                open: 1,
                reason: "gone".to_owned(),
            },
            LibraryEvent::Taken {
                open: 1,
                times: Vec::new(),
            },
            LibraryEvent::Closed { open: 2 },
            LibraryEvent::Thumbnail {
                open: 1,
                photo: "A.ARW".to_owned(),
                size: 256,
                image: None,
            },
        ]
        .map(Event::Library),
    );
    let mut seen = BTreeSet::new();
    let mut jobs = BTreeSet::new();
    for event in &events {
        assert_eq!(event.topic(), kind(event), "{event:?}");
        seen.insert(format!("{:?}", std::mem::discriminant(event)));
        // `-d event` writes each with its kind, a job's with its name and job first.
        let line = outbox::line(event);
        if let Event::Job { event, .. } = event {
            jobs.insert(format!("{:?}", std::mem::discriminant(event)));
            let name = match event {
                JobEvent::Added { .. } => "Job Added",
                JobEvent::Progress { .. } => "Job Progress",
                JobEvent::Title { .. } => "Job Title",
                JobEvent::Detail { .. } => "Job Detail",
                JobEvent::Destination { .. } => "Job Destination",
                JobEvent::State { .. } => "Job State",
                JobEvent::Ended { .. } => "Job Ended",
            };
            let start = format!("{name}, job {}", event.job());
            assert!(line.starts_with(&start), "{line}");
        }
        let kind = match event.topic() {
            Topic::Fact(_) => ", a fact",
            Topic::Notice => ", a notice",
        };
        assert!(line.ends_with(kind), "{line}");
    }
    // Every variant, the ones a session sent among them, the selection and the view as
    // the photo opened, and every job event.
    assert_eq!(seen.len(), 22, "{events:?}");
    assert_eq!(jobs.len(), 7, "{jobs:?}");
    // Each job's progress, title, detail, destination and state are facts of their
    // own.
    let topics: BTreeSet<Topic> = events.iter().map(Event::topic).collect();
    for job in ids {
        for fact in [
            Fact::Progress(job),
            Fact::Title(job),
            Fact::Detail(job),
            Fact::Destination(job),
            Fact::State(job),
        ] {
            assert!(topics.contains(&Topic::Fact(fact)), "{topics:?}");
        }
    }
    remove(&path);
}

/// Rule 5 within a batch: a refused command's failure, naming its number, comes before
/// the values after it, and the values before the batch's frame.
#[test]
fn a_batch_s_refusal_comes_before_its_values_and_its_values_before_its_frame() {
    let path = scratch("batch-order");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    let first = driven.engine.applied + 1;
    let events = driven.run([
        set("nothing", ControlValue::Number(1.0), false),
        set("brightness", ControlValue::Number(0.4), false),
    ]);
    let through = driven.engine.applied;
    assert!(
        matches!(
            &events[..],
            [
                Event::Failed(SessionError::Refused { command, error }),
                Event::Values(values),
                Event::Frame(frame),
            ] if *command == first
                && matches!(**error, SessionError::Edit(EditError::UnknownControl { .. }))
                && values.through == through
                && frame.through == through
        ),
        "{events:?}"
    );
    remove(&path);
}

/// Over a drag, panning the view as it goes, the values, the views, the frames, their
/// scopes readings and the saves each name a number that never decreases, and the last
/// of each includes the drag's end, the view's its last pan.
#[test]
fn through_never_decreases_over_a_drag() {
    let gpu = gpu();
    let path = scratch("drag-through");
    let (session, wakes) = beside_a_viewport(&gpu, &path);
    session.send(Command::Scopes(Some(Graphs::default())));
    let (mut last, mut panned) = (0, 0);
    for step in 0..=40 {
        // 84 × 62 at 100% in 64 × 48: a centre from 0.4 to 0.6 across is never clamped.
        panned = session.send(Command::View(crate::view::View {
            scale: ViewScale::Factor(1.0),
            centre: [0.4 + 0.005 * step as f32, 0.5],
        }));
        let value = -1.0 + 0.05 * step as f32;
        last = session.send(set("brightness", ControlValue::Number(value), step == 40));
    }
    let counted = |e: &Event| matches!(e, Event::Scopes(r) if r.through >= last);
    let saved = |e: &Event| matches!(e, Event::Saved { through, .. } if *through >= last);
    let mut events = Vec::new();
    while !(events.iter().any(counted) && events.iter().any(saved)) {
        events.extend(until(&session, &wakes, |e| counted(e) || saved(e)));
    }
    let mut seen: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    for event in &events {
        let (kind, through) = match event {
            Event::Values(values) => ("values", values.through),
            Event::View(state) => ("view", state.through),
            Event::Frame(frame) => ("frame", frame.through),
            Event::Scopes(reading) => ("scopes", reading.through),
            Event::Saved { through, .. } => ("saved", *through),
            _ => continue,
        };
        seen.entry(kind).or_default().push(through);
    }
    assert_eq!(seen.len(), 5, "{seen:?}");
    for (kind, throughs) in &seen {
        assert!(throughs.is_sorted(), "{kind}: {throughs:?}");
        if *kind == "view" {
            // The last pan's batch may end before the last change's.
            let told = throughs.last().copied().unwrap_or_default();
            assert!((panned..=last).contains(&told), "{kind}: {throughs:?}");
        } else {
            assert_eq!(throughs.last(), Some(&last), "{kind}: {throughs:?}");
        }
    }
    drop(session);
    remove(&path);
}
