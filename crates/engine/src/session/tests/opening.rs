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

//! A photo opening: its decode, its events in order, its picture, and opens cancelled or
//! failed.

use super::*;

/// The synthetic photo with the shooting data a decode gives it.
fn synthetic_shot(path: &Path) -> Result<(Metadata, Mosaic), SessionError> {
    let (mut metadata, mosaic) = synthetic(path)?;
    let exif = apertrust_raw::Exif {
        exposure_time: Some(1.0 / 250.0),
        aperture: Some(5.6),
        focal_length: Some(35.0),
        software: Some("Ver.1.00".to_owned()),
        ..Default::default()
    };
    metadata.shot = metadata.shot.with_exif(&exif);
    metadata.exif = Box::new(exif);
    Ok((metadata, mosaic))
}

/// A client shows the exposure time, the f-number and the focal length in the photo's
/// caption, and has them from the photo the session reports, not from the file. So does the
/// Metadata tool, with the rest of the EXIF, the format, the size on disk and the readout
/// (decision 110).
#[test]
fn an_opened_photo_carries_the_shooting_data_its_decode_read() {
    let gpu = gpu();
    let (session, wakes) = start_with(&gpu, &[], synthetic_shot);
    session.send(Command::Open(PathBuf::from("photo.ARW")));
    let events = until(&session, &wakes, |e| matches!(e, Event::Opened(_)));
    let Some(Event::Opened(photo)) = events.iter().find(|e| matches!(e, Event::Opened(_))) else {
        panic!("{events:?}");
    };
    assert_eq!(
        (photo.exposure_time, photo.aperture, photo.focal_length),
        (Some(1.0 / 250.0), Some(5.6), Some(35.0))
    );
    assert_eq!(photo.exif.software.as_deref(), Some("Ver.1.00"));
    assert_eq!(photo.exif.exposure_time, photo.exposure_time);
    let sizes = (photo.format.as_str(), photo.file_size, photo.sensor);
    assert_eq!(sizes, ("ARW", 96 * 72 * 2, [96, 72]));
    // A photo whose EXIF could not be read carries none.
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    session.send(Command::Open(PathBuf::from("photo.ARW")));
    let events = until(&session, &wakes, |e| matches!(e, Event::Opened(_)));
    let Some(Event::Opened(photo)) = events.iter().find(|e| matches!(e, Event::Opened(_))) else {
        panic!("{events:?}");
    };
    assert_eq!(
        (photo.exposure_time, photo.aperture, photo.focal_length),
        (None, None, None)
    );
}

/// File › Close while the photo decodes, through a real session: nothing of that open
/// goes live, no live values and no frame; the next photo opened is the one that does.
/// An open's job has no progress, so a client hears nothing of it; its cancel is held
/// by the test after this one.
#[test]
fn close_while_decoding_lets_nothing_of_the_open_go_live() {
    let gpu = gpu();
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let (hold, begun, permit) = crate::testing::Hold::new();
    session.send(Command::Test(TestCommand::HoldDecode(hold)));
    session.send(Command::Resize {
        width: 40,
        height: 40,
    });
    session.send(Command::Open(PathBuf::from("photo.ARW")));
    begun.recv_timeout(TEST_WAIT).expect("the decode begins");
    session.send(Command::Close);
    permit.send(()).unwrap();
    // The next photo, upright where the first lies on its side, goes live; every frame
    // until then is its.
    let next = session.send(Command::Open(PathBuf::from("portrait.ARW")));
    let events = until(&session, &wakes, |e| matches!(e, Event::Frame(_)));
    let opened = |e: &Event| matches!(e, Event::Opened(photo) if photo.open == next);
    let at = events
        .iter()
        .position(opened)
        .expect("the next photo opens");
    assert!(!events[..at].iter().any(live), "{events:?}");
    assert!(
        !events[..at].iter().any(|e| matches!(e, Event::Frame(_))),
        "{events:?}"
    );
    assert_eq!(events.iter().filter(|e| live(e)).count(), 1, "{events:?}");
    for event in &events {
        if let Event::Frame(frame) = event {
            assert!(frame.height > frame.width, "{frame:?}");
        }
    }
}

/// File › Close while the photo decodes: its open's job is cancelled at once, and ends
/// once its decode does, its mosaic never uploaded, nothing of it going live.
#[test]
fn close_while_decoding_cancels_the_open_s_job() {
    let path = scratch("close-decoding");
    let mut driven = Driven::new(&[&Sample]);
    let (hold, begun, permit) = crate::testing::Hold::new();
    driven.run([
        Command::Test(TestCommand::HoldDecode(hold)),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    let one = driven.engine.applied + 1;
    driven.run([Command::Open(path.clone())]);
    let mut events = driven.pump(|engine, _| engine.seams.decoding == [one]);
    begun.recv_timeout(TEST_WAIT).expect("the decode begins");
    let job = driven.engine.opening.as_ref().expect("opening").job;
    events.extend(driven.run([Command::Close]));
    assert_eq!(
        driven.engine.jobs.control.state(job),
        Some(State::Cancelled)
    );
    permit.send(()).unwrap();
    let gone = |engine: &Engine, _: &[Event]| engine.jobs.control.state(job).is_none();
    events.extend(driven.pump_until(gone, || Duration::from_millis(50)));
    assert!(driven.engine.seams.uploaded.is_empty());
    assert!(!events.iter().any(live), "{events:?}");
    assert!(
        !events.iter().any(|e| matches!(e, Event::Frame(_))),
        "{events:?}"
    );
    remove(&path);
}

/// The real decode reads them from the file's EXIF.
#[test]
#[ignore = "needs the raw.pixls.us corpus: tools/fetch-raw-corpus.sh"]
fn a_decoded_raw_carries_its_exif_shooting_data() {
    let file = open::files()(&corpus_raw()).expect("the raw opens");
    let shot = file.metadata().expect("its metadata reads").shot;
    assert!(shot.exposure_time.is_some_and(|t| t > 0.0), "{shot:?}");
    assert!(shot.aperture.is_some_and(|f| f > 0.0), "{shot:?}");
    assert!(shot.focal_length.is_some_and(|f| f > 0.0), "{shot:?}");
}

/// What an open's events say, in order, its picture left out: `Opened`, the values
/// not live and live, the frame and a failure.
fn stages(events: &[Event]) -> Vec<&'static str> {
    let stage = |event: &Event| match event {
        Event::Opened(_) => Some("opened"),
        Event::Values(values) if values.live => Some("live"),
        Event::Values(_) => Some("values"),
        Event::Frame(_) => Some("frame"),
        Event::Failed(SessionError::Open { .. }) => Some("failed"),
        _ => None,
    };
    events.iter().filter_map(stage).collect()
}

/// The open's pictures among `events`.
fn pictures(events: &[Event]) -> Vec<&OpenPreview> {
    (events.iter())
        .filter_map(|event| match event {
            Event::OpenPreview(preview) => Some(preview),
            _ => None,
        })
        .collect()
}

/// A photo opens in stages (decision 77): the engine thread sends `Opened`, the values
/// not yet live, then, in the batch of the first frame, the values live and the frame;
/// the job sends the picture, none for a raw that holds none; each names the open.
#[test]
fn an_open_s_events_come_in_order_named_by_its_number() {
    let gpu = gpu();
    let path = scratch("stages");
    let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
    session.send(Command::Resize {
        width: 40,
        height: 40,
    });
    let sent = session.send(Command::Open(path.clone()));
    let mut events = until(&session, &wakes, |e| matches!(e, Event::Frame(_)));
    if pictures(&events).is_empty() {
        events.extend(until(&session, &wakes, |e| {
            matches!(e, Event::OpenPreview(_))
        }));
    }
    assert_eq!(stages(&events), ["opened", "values", "live", "frame"]);
    assert!(
        (events.iter()).any(|e| matches!(e, Event::Opened(p) if p.open == sent)),
        "{events:?}"
    );
    assert_eq!(
        pictures(&events),
        [&OpenPreview {
            open: sent,
            picture: None,
            source: PreviewSource::Embedded,
        }]
    );
    // The first frame's latency counts from the `Open`.
    let Some(Event::Frame(frame)) = events.iter().find(|e| matches!(e, Event::Frame(_))) else {
        unreachable!()
    };
    assert!(frame.through >= sent && frame.latency_ms > 0.0);
    drop(session);
    remove(&path);
}

/// A rating batch naming the active photo and another, queued as the handle drops
/// while the photo opens, is refused whole as a turn refuses it (`NotLive`); one naming
/// the active photo alone is set.
#[test]
fn a_rating_batch_at_the_drop_is_refused_while_the_photo_opens() {
    let path = scratch("drop-not-live");
    let other = scratch("drop-not-live-other");
    let mut driven = Driven::new(&[&Sample]);
    let (hold, begun, permit) = crate::testing::Hold::new();
    driven.run([Command::Test(TestCommand::HoldDecode(hold))]);
    driven.run([
        Command::Open(path.clone()),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    driven.pump(|_, events| events.iter().any(|e| matches!(e, Event::Values(_))));
    begun.recv_timeout(TEST_WAIT).expect("the decode begins");
    let rating = |driven: &Driven| driven.engine.open.as_ref().unwrap().rating().stars;
    let now = Instant::now();
    let batch = Command::Rate {
        photos: vec![path.clone(), other.clone()],
        change: RatingChange::Stars(4),
    };
    driven.engine.apply_edits(vec![(now, batch)]);
    assert_eq!(rating(&driven), 0);
    let alone = Command::Rate {
        photos: vec![path.clone()],
        change: RatingChange::Stars(2),
    };
    driven.engine.apply_edits(vec![(now, alone)]);
    assert_eq!(rating(&driven), 2);
    drop(permit);
    remove(&path);
    remove(&other);
}

/// Every command on the edit, from the `Open` until the photo is live, is refused as
/// `NotLive`, changing and writing nothing; once live, it is taken (decision 77).
#[test]
fn a_command_on_the_edit_before_the_photo_is_live_is_refused_and_writes_nothing() {
    let path = scratch("not-live");
    let mut driven = Driven::new(&[&Sample]);
    let (hold, begun, permit) = crate::testing::Hold::new();
    driven.run([Command::Test(TestCommand::HoldDecode(hold))]);
    driven.run([
        Command::Open(path.clone()),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    // Before the photo's metadata arrives.
    let early = driven.engine.applied + 1;
    let mut events = driven.run([set("brightness", ControlValue::Number(0.5), true)]);
    // Its values, not live, then its decode held.
    events.extend(driven.pump(|_, events| events.iter().any(|e| matches!(e, Event::Values(_)))));
    begun.recv_timeout(TEST_WAIT).expect("the decode begins");
    let late = driven.engine.applied + 1;
    events.extend(driven.run([
        set("brightness", ControlValue::Number(0.5), true),
        Command::Reset,
        Command::RetrySave,
        Command::ApplyStyle {
            name: "Warm film".to_owned(),
            file: "Warm film.apstyle".to_owned(),
            mode: StyleMode::Append,
            tools: Vec::new(),
            photos: Vec::new(),
        },
        Command::ClearStyle {
            name: "Warm film".to_owned(),
            file: "Warm film.apstyle".to_owned(),
        },
    ]));
    let refused: Vec<u64> = events
        .iter()
        .filter_map(|e| match e {
            Event::Failed(SessionError::Refused { command, error })
                if matches!(**error, SessionError::NotLive) =>
            {
                Some(*command)
            }
            _ => None,
        })
        .collect();
    let late: Vec<u64> = (late..late + 5).collect();
    assert_eq!(refused, [&[early][..], &late].concat(), "{events:?}");
    let reported = values(&events);
    assert!(!reported.live);
    assert_eq!(
        control(reported, "sample", "brightness").value,
        ControlValue::Number(0.0)
    );
    assert!(driven.writes().is_empty());
    assert!(!sidecar::path_for(&path).exists());
    // Live: taken.
    permit.send(()).unwrap();
    let events = driven.settle();
    assert_eq!(stages(&events), ["live", "frame"]);
    let events = driven.run([set("brightness", ControlValue::Number(0.5), true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(
        control(values(&events), "sample", "brightness").value,
        ControlValue::Number(0.5)
    );
    assert_eq!(
        written(&driven.writes()),
        [(sidecar::path_for(&path).as_path(), true)]
    );
    remove(&path);
}

/// Switching quickly (decision 77): a newer open cancels the older, whose decode, under
/// way, runs to its end alone, the newer's waiting for the slot, and whose mosaic is
/// never uploaded; only the newer goes live.
#[test]
fn a_newer_open_cancels_the_older_whose_decode_runs_alone_and_is_never_uploaded() {
    let first = scratch("switch-first");
    let second = scratch("switch-second");
    let mut driven = Driven::new(&[&Sample]);
    let (hold, begun, permit) = crate::testing::Hold::new();
    driven.run([
        Command::Test(TestCommand::HoldDecode(hold)),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    let one = driven.engine.applied + 1;
    driven.run([Command::Open(first.clone())]);
    // The first's decode under way and held, the slot its.
    let mut events = driven.pump(|engine, _| engine.seams.decoding == [one]);
    begun
        .recv_timeout(TEST_WAIT)
        .expect("the first's decode begins");
    let two = driven.engine.applied + 1;
    events.extend(driven.run([Command::Open(second.clone())]));
    let opened = |open: u64| move |e: &Event| matches!(e, Event::Opened(p) if p.open == open);
    events.extend(driven.pump(|_, events| events.iter().any(opened(two))));
    // The second's decode waits for the first's.
    events.extend(driven.pump_for(Duration::from_millis(200)));
    assert_eq!(driven.engine.seams.decoding, [one]);
    permit.send(()).unwrap();
    events.extend(driven.settle());
    assert_eq!(driven.engine.seams.decoding, [one, two]);
    assert_eq!(driven.engine.seams.uploaded, [two]);
    assert_eq!(
        stages(&events),
        ["opened", "values", "opened", "values", "live", "frame"]
    );
    let second_opened = events.iter().position(opened(two)).unwrap();
    let first_live = events.iter().position(live).unwrap();
    assert!(second_opened < first_live, "{events:?}");
    remove(&first);
    remove(&second);
}

/// Three photos switched quickly: the second, cancelled while it waits for the slot,
/// decodes nothing, even handed the slot as its cancel comes; the first's decode, under
/// way, ends, and the third's follows (decision 77).
#[test]
fn a_cancelled_open_waiting_for_the_decode_slot_decodes_nothing() {
    let paths = ["switch-a", "switch-b", "switch-c"].map(scratch);
    let mut driven = Driven::new(&[&Sample]);
    let (hold, begun, permit) = crate::testing::Hold::new();
    driven.run([
        Command::Test(TestCommand::HoldDecode(hold)),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    let a = driven.engine.applied + 1;
    driven.run([Command::Open(paths[0].clone())]);
    driven.pump(|engine, _| engine.seams.decoding == [a]);
    begun.recv_timeout(TEST_WAIT).expect("A's decode begins");
    let b = driven.engine.applied + 1;
    driven.run([Command::Open(paths[1].clone())]);
    let opened = |open: u64| move |e: &Event| matches!(e, Event::Opened(p) if p.open == open);
    driven.pump(|_, events| events.iter().any(opened(b)));
    // B waits for the slot; C cancels it, and A's decode ends as it does.
    driven.pump_for(Duration::from_millis(100));
    let c = driven.engine.applied + 1;
    driven.run([Command::Open(paths[2].clone())]);
    permit.send(()).unwrap();
    driven.settle();
    assert_eq!(driven.engine.seams.decoding, [a, c]);
    assert_eq!(driven.engine.seams.uploaded, [c]);
    for path in &paths {
        remove(path);
    }
}

/// Reopening the photo that is opening cancels the first open and opens it again,
/// never taken for the first by the stack's deduplication (decision 77).
#[test]
fn reopening_a_photo_while_it_opens_opens_it_again() {
    let path = scratch("reopen");
    let mut driven = Driven::new(&[&Sample]);
    let (hold, begun, permit) = crate::testing::Hold::new();
    driven.run([
        Command::Test(TestCommand::HoldDecode(hold)),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    let first = driven.engine.applied + 1;
    driven.run([Command::Open(path.clone())]);
    driven.pump(|engine, _| engine.seams.decoding == [first]);
    begun
        .recv_timeout(TEST_WAIT)
        .expect("the first decode begins");
    let second = driven.engine.applied + 1;
    driven.run([Command::Open(path.clone())]);
    permit.send(()).unwrap();
    let events = driven.settle();
    assert_eq!(driven.engine.seams.decoding, [first, second]);
    assert_eq!(driven.engine.seams.uploaded, [second]);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Opened(p) if p.open == second))
    );
    assert_eq!(stages(&events)[2..], ["live", "frame"]);
    remove(&path);
}

/// An open job that ends before its decode, as one panicking would, fails its open,
/// and what it handed over after is dropped (decision 77).
#[test]
fn an_open_job_that_ends_early_fails_its_open() {
    let path = scratch("ends-early");
    let mut driven = Driven::new(&[&Sample]);
    let (hold, begun, permit) = crate::testing::Hold::new();
    driven.run([Command::Test(TestCommand::HoldDecode(hold))]);
    let open = driven.engine.applied + 1;
    driven.run([Command::Open(path.clone())]);
    driven.pump(|engine, _| engine.seams.decoding == [open]);
    begun.recv_timeout(TEST_WAIT).expect("the decode begins");
    let events = driven.engine.stage(Stage::Gone { open, began: true });
    assert!(
        matches!(&events[..], [Event::Failed(SessionError::Open { open: failed, error })]
            if *failed == open && matches!(**error, SessionError::Panicked(_))),
        "{events:?}"
    );
    assert!(driven.engine.opening.is_none() && driven.engine.open.is_none());
    // The job's decode, ending after, changes nothing.
    permit.send(()).unwrap();
    assert!(driven.pump_for(Duration::from_millis(200)).is_empty());
    assert!(driven.engine.seams.uploaded.is_empty());
    remove(&path);
}

/// An open job dropped from the stack, past 30 jobs added after it while every worker
/// is busy, is added again, and the photo still goes live (decision 77).
#[test]
fn an_open_job_dropped_from_the_stack_is_added_again() {
    let gpu = gpu();
    let path = scratch("dropped-open");
    let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
    session.send(Command::Resize {
        width: 40,
        height: 40,
    });
    // Every worker held.
    let (told, _heard) = Heard::start();
    let mut gos = Vec::new();
    for _ in 0..apertrust_base::jobs::workers(64) {
        let label: &'static str = Box::leak(format!("busy {}", gos.len()).into_boxed_str());
        let (job, go) = Synthetic::new(label, Queue::UserBackground, 1, &told).held();
        session.send(Command::Test(TestCommand::Synthetic(job)));
        gos.push(go);
    }
    std::thread::sleep(Duration::from_millis(300));
    session.send(Command::Open(path.clone()));
    for n in 0..31 {
        let label: &'static str = Box::leak(format!("stacked {n}").into_boxed_str());
        let job = Synthetic::new(label, Queue::SystemForeground, 1, &told);
        session.send(Command::Test(TestCommand::Synthetic(job)));
    }
    std::thread::sleep(Duration::from_millis(100));
    drop(gos);
    until(&session, &wakes, live);
    drop(session);
    remove(&path);
}

/// A photo still opening is no live photo for an export, which reads its file
/// (decision 77).
#[test]
fn a_photo_still_opening_is_exported_from_its_file() {
    let path = scratch("export-opening");
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    assert!(
        driven
            .engine
            .live_among(std::slice::from_ref(&path))
            .is_some()
    );
    let (hold, begun, permit) = crate::testing::Hold::new();
    driven.run([
        Command::Test(TestCommand::HoldDecode(hold)),
        Command::Open(path.clone()),
    ]);
    begun.recv_timeout(TEST_WAIT).expect("the decode begins");
    driven.pump(|engine, _| engine.open.is_some());
    assert!(
        driven
            .engine
            .live_among(std::slice::from_ref(&path))
            .is_none()
    );
    permit.send(()).unwrap();
    driven.settle();
    assert!(
        driven
            .engine
            .live_among(std::slice::from_ref(&path))
            .is_some()
    );
    remove(&path);
}

/// Kernels are kept across photos (decisions 37 and 77): a Bayer photo, an X-Trans
/// one, which adds its demosaic's, then a Bayer one again, compiling nothing.
#[test]
fn kernels_are_kept_across_photos() {
    let mut driven = Driven::new(&[&Sample]);
    let mut counts = Vec::new();
    for name in ["kernels-bayer", "kernels-xtrans", "kernels-bayer-again"] {
        let mut path = scratch(name);
        if name.ends_with("xtrans") {
            path.set_file_name("xtrans.ARW");
        }
        let before = driven.engine.seams.compiled;
        let events = driven.open(&path);
        assert!(
            events.iter().any(|e| matches!(e, Event::Frame(_))),
            "{events:?}"
        );
        counts.push(driven.engine.seams.compiled - before);
        remove(&path);
    }
    assert!(counts[0] > 0 && counts[1] > 0, "{counts:?}");
    assert_eq!(counts[2], 0, "{counts:?}");
}

/// A photo's first pipeline that fails to build leaves the kernels earlier photos
/// compiled to the next, which compiles none (decision 77).
#[test]
fn a_failed_build_leaves_the_kernels_to_the_next_photo() {
    let options = GpuOptions {
        max_storage_binding: Some(512 * 1024),
        ..GpuOptions::default()
    };
    let gpu = pollster::block_on(GpuContext::new(&options)).expect("a GPU adapter");
    let mut driven = Driven::on(gpu, &[&Sample], ViewOptions::default());
    let first = scratch("failed-build-first");
    driven.open(&first);
    // Planned as if the GPU bound anything, the wide photo's build fails.
    let honest = driven.engine.limits;
    driven.engine.limits.binding = u64::MAX;
    let wide = scratch("failed-build").with_file_name("wide.ARW");
    driven.run([Command::Open(wide.clone())]);
    let events = driven.settle();
    let refused = |e: &Event| {
        matches!(
            e,
            Event::Failed(SessionError::Compute(ComputeError::Binding { .. }))
        )
    };
    assert!(
        events.iter().all(|e| !matches!(e, Event::Frame(_))) && events.iter().any(refused),
        "{:?}",
        stages(&events)
    );
    driven.engine.limits = honest;
    let before = driven.engine.seams.compiled;
    let next = scratch("failed-build-next");
    let events = driven.open(&next);
    assert!(
        events.iter().any(|e| matches!(e, Event::Frame(_))),
        "{events:?}"
    );
    assert_eq!(driven.engine.seams.compiled, before);
    for path in [first, wide, next] {
        remove(&path);
    }
}

/// A decode that fails after the photo's values were sent fails its open, the photo
/// closed (decision 77).
#[test]
fn a_decode_failing_after_opened_fails_the_open() {
    let gpu = gpu();
    let path = scratch("undecodable").with_file_name("undecodable.ARW");
    let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
    session.send(Command::Resize {
        width: 40,
        height: 40,
    });
    let sent = session.send(Command::Open(path.clone()));
    let failed = |e: &Event| matches!(e, Event::Failed(SessionError::Open { .. }));
    let events = until(&session, &wakes, failed);
    assert_eq!(stages(&events), ["opened", "values", "failed"]);
    assert!(
        events.iter().any(|e| matches!(e,
            Event::Failed(SessionError::Open { open, error })
                if *open == sent && matches!(**error, SessionError::Decode(_)))),
        "{events:?}"
    );
    drop(session);
    remove(&path);
}

/// The opening photo's picture (decision 77): the camera's embedded picture at the
/// last `Resize`'s longer side; the largest rendered thumbnail the cache holds, stale
/// or not, in its place, an embedded one in the cache passed over.
#[test]
fn an_open_s_picture_is_the_cache_s_rendered_thumbnail_else_the_embedded_one() {
    use apertrust_base::cache::{Cache, Limit, THUMBNAILS};
    let gpu = gpu();
    let path = scratch("pictures").with_file_name("embedded.ARW");
    std::fs::write(&path, b"synthetic raw").unwrap();
    let frame = |e: &Event| matches!(e, Event::Frame(_));
    let picture = |events: &[Event]| {
        let shown: Vec<(Option<(u32, u32)>, PreviewSource)> = pictures(events)
            .iter()
            .map(|p| (p.picture.as_ref().map(|p| (p.width, p.height)), p.source))
            .collect();
        shown
    };

    // The camera's.
    let (session, wakes) = start_with(&gpu, &[&Sample], synthetic);
    session.send(Command::Resize {
        width: 40,
        height: 30,
    });
    let mut events = open_live(&session, &wakes, &path);
    if pictures(&events).is_empty() {
        events.extend(until(&session, &wakes, |e| {
            matches!(e, Event::OpenPreview(_))
        }));
    }
    assert_eq!(
        picture(&events),
        [(Some((40, 30)), PreviewSource::Embedded)]
    );
    drop(session);

    // The cache's rendered one, the largest, stale or not.
    let cache = Cache::create(path.parent().unwrap().join("cache")).expect("a cache");
    let cache = Arc::new(cache);
    let thumbnail = |width: u32, height: u32| library::Thumbnail {
        width,
        height,
        pixels: vec![128; (width * height * 4) as usize].into(),
    };
    let keep = |size: u32, version: &[u8], width: u32, height: u32| {
        let jpeg = thumbnail::encode(&thumbnail(width, height)).expect("a JPEG");
        let slot = slot_of(&path, size);
        cache.write(THUMBNAILS, &slot, version, &jpeg).unwrap();
    };
    let rendered = [library::RENDERED, b"an older edit"].concat();
    keep(256, &rendered, 256, 192);
    keep(512, &rendered, 512, 384);
    keep(1024, &[library::EMBEDDED, b"a reading"].concat(), 1024, 768);
    let options = CacheOptions {
        cache: Arc::clone(&cache),
        limit: Limit::Unlimited,
    };
    let (session, wakes) = spawned(&gpu, &[&Sample], Some(options), loading(synthetic));
    session.send(Command::Resize {
        width: 40,
        height: 30,
    });
    let events = open_live(&session, &wakes, &path);
    let mut events = events;
    if !events.iter().any(frame) {
        events.extend(until(&session, &wakes, frame));
    }
    assert_eq!(
        picture(&events),
        [(Some((512, 384)), PreviewSource::Rendered)]
    );
    drop(session);
    remove(&path);
}

/// An opening photo finds its rendered thumbnail by its fingerprint (decision 53): a
/// raw rendered, then renamed, opens with that render as its first picture.
#[test]
fn an_open_s_picture_is_found_by_the_fingerprint() {
    use apertrust_base::cache::{Cache, Limit, THUMBNAILS};
    let gpu = gpu();
    let rendered = scratch("fingerprinted").with_file_name("embedded.ARW");
    std::fs::write(&rendered, b"synthetic raw").unwrap();
    let cache = Cache::create(rendered.parent().unwrap().join("cache")).expect("a cache");
    let cache = Arc::new(cache);
    let picture = library::Thumbnail {
        width: 512,
        height: 384,
        pixels: vec![128; 512 * 384 * 4].into(),
    };
    let jpeg = thumbnail::encode(&picture).expect("a JPEG");
    let version = library::rendered_version(&[7; 32]);
    (cache.write(THUMBNAILS, &slot_of(&rendered, 512), &version, &jpeg)).unwrap();
    let renamed = rendered.with_file_name("renamed.ARW");
    std::fs::rename(&rendered, &renamed).unwrap();
    let options = CacheOptions {
        cache: Arc::clone(&cache),
        limit: Limit::Unlimited,
    };
    let (session, wakes) = spawned(&gpu, &[&Sample], Some(options), loading(synthetic));
    session.send(Command::Resize {
        width: 40,
        height: 30,
    });
    let mut events = open_live(&session, &wakes, &renamed);
    if pictures(&events).is_empty() {
        events.extend(until(&session, &wakes, |e| {
            matches!(e, Event::OpenPreview(_))
        }));
    }
    let shown: Vec<_> = pictures(&events)
        .iter()
        .map(|p| (p.picture.as_ref().map(|p| (p.width, p.height)), p.source))
        .collect();
    assert_eq!(shown, [(Some((512, 384)), PreviewSource::Rendered)]);
    drop(session);
    remove(&renamed);
}

/// A raw modified before 1970 has no stamp, so no memo holds its fingerprint: the open
/// reads it alone, and the edit's file names the photo by it.
#[test]
fn a_raw_modified_before_1970_is_named_by_its_fingerprint() {
    let path = scratch("before-1970");
    std::fs::write(&path, b"synthetic raw").unwrap();
    let file = std::fs::File::options().write(true).open(&path).unwrap();
    let before = std::time::UNIX_EPOCH - Duration::from_secs(86_400);
    if file.set_modified(before).is_err() || library::raw_stamp(&path).is_some() {
        // A platform that keeps no time before 1970 has nothing to test.
        remove(&path);
        return;
    }
    drop(file);
    let mut driven = Driven::new(&[&Sample]);
    driven.open(&path);
    driven.run([set("brightness", ControlValue::Number(0.8), true)]);
    driven.engine.writer.flush(None);
    let file = apertrust_library::sidecar::read_edits(&sidecar::path_for(&path)).unwrap();
    let fingerprint = sidecar::read_fingerprint(&path).unwrap();
    assert_eq!(file.fingerprint, Some(fingerprint));
    drop(driven);
    remove(&path);
}

/// How many times [`Counted`]'s defaults were asked for.
static ASKED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Lens correction, counting each time its defaults are asked for. A photo runs it only
/// while a tool over it is on, so with none only the operations' defaults the session
/// builds for a photo ask for them.
struct Counted;

impl Operation for Counted {
    fn manifest(&self) -> &'static apertrust_plugin::Manifest {
        apertrust_operations::lens::Lens.manifest()
    }

    fn schema(&self) -> &'static apertrust_plugin::Schema {
        apertrust_operations::lens::Lens.schema()
    }

    fn kernel(&self) -> &'static apertrust_plugin::Kernel {
        apertrust_operations::lens::Lens.kernel()
    }

    fn defaults(&self, image: &ImageContext) -> ParamValues {
        ASKED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        apertrust_operations::lens::Lens.defaults(image)
    }

    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &apertrust_plugin::ImageDesc,
    ) -> Result<apertrust_plugin::Prepared, apertrust_plugin::PrepareError> {
        apertrust_operations::lens::Lens.prepare(params, image, input)
    }
}

/// The session builds every operation's defaults once a photo (decision 173): the open
/// builds them, and the controls set, the values reported, the frames rendered and the
/// history taken back after it read the same; the next photo builds its own.
#[test]
fn the_operations_defaults_are_built_once_a_photo() {
    let operations: Vec<&dyn Operation> = (OPERATIONS.iter())
        .map(|&operation| match operation.manifest().id {
            "lens" => &Counted,
            _ => operation,
        })
        .collect();
    let operations = Box::leak(operations.into_boxed_slice());
    let asked = || ASKED.load(std::sync::atomic::Ordering::Relaxed);
    let (first, second) = (scratch("built-once-a"), scratch("built-once-b"));
    let mut driven = Driven::among(gpu(), operations, &[&Sample], ViewOptions::default());
    driven.open(&first);
    assert_eq!(asked(), 1, "the open");
    for brightness in [0.6, 0.7, 0.8] {
        let events = driven.run([set("brightness", ControlValue::Number(brightness), true)]);
        assert!(failures(&events).is_empty(), "{events:?}");
    }
    driven.run([Command::Undo]);
    driven.settle();
    assert_eq!(asked(), 1, "the changes after it");
    driven.open(&second);
    assert_eq!(asked(), 2, "the next photo");
    driven.writes();
    remove(&first);
    remove(&second);
}
