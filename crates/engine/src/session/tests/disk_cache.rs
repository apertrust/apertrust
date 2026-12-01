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

//! The disk cache the session is handed: its limit, its sizes told and its clears as jobs.

use super::*;

/// The session keeps the disk cache it is handed within its limit (decision 76): the
/// start's walk finds it past the limit and evicts, and a limit lowered by
/// `CacheCommand::Limit` evicts again; a session with none starts as every other
/// test's does.
#[test]
fn the_session_keeps_the_cache_it_is_handed_within_its_limit() {
    use apertrust_base::cache::{Cache, Limit, THUMBNAILS};
    // An entry's file: its mark, the version's length, the version and its bytes.
    const ENTRY: u64 = 4 + 4 + 1 + 1000;
    let gpu = gpu();
    let photo = scratch("cache");
    let cache = Cache::create(photo.parent().unwrap().join("cache")).expect("a cache");
    let cache = Arc::new(cache);
    for slot in 0u64..10 {
        let entry = cache.write(THUMBNAILS, &slot.to_le_bytes(), b"v", &[0; 1000]);
        entry.expect("an entry is written");
    }
    let options = CacheOptions {
        cache: Arc::clone(&cache),
        limit: Limit::Bytes(5 * ENTRY),
    };
    let session = Session::spawn(
        gpu,
        OPERATIONS,
        &[],
        BUILD,
        ViewOptions::default(),
        Some(options),
        Arc::new(|| {}),
        loading(synthetic),
    );
    // A walk of the test's own, polled: one overlapping a removal of eviction's returns
    // none.
    let within = |limit: u64| {
        let deadline = Instant::now() + TEST_WAIT;
        loop {
            let walked = cache.walk(&|| false).ok().flatten();
            if let Some(sizes) = walked.filter(|sizes| sizes.limited().bytes <= limit * 9 / 10) {
                return sizes;
            }
            assert!(Instant::now() < deadline, "the cache is evicted in time");
            std::thread::sleep(Duration::from_millis(1));
        }
    };
    within(5 * ENTRY);
    session.send(Command::Cache(CacheCommand::Limit(Limit::Bytes(2 * ENTRY))));
    assert_eq!(within(2 * ENTRY).limited().entries, 1);
    drop(session);
    remove(&photo);
}

/// The bytes of each thumbnail [`with_cache`] writes: its mark, the version's length, a
/// one-byte version and a thousand bytes.
const CACHED: u64 = 4 + 4 + 1 + 1000;

/// The limit [`with_cache`]'s sessions keep their cache within, far past what they hold.
const ROOMY: apertrust_base::cache::Limit = apertrust_base::cache::Limit::Bytes(1 << 30);

/// Thumbnails for the slots `slots` in `cache`, each [`CACHED`] bytes.
fn cache_thumbnails(cache: &apertrust_base::cache::Cache, slots: std::ops::Range<u64>) {
    for slot in slots {
        let entry = cache.write(
            apertrust_base::cache::THUMBNAILS,
            &slot.to_le_bytes(),
            b"v",
            &[0; 1000],
        );
        entry.expect("an entry is written");
    }
}

/// A session handed a cache of `entries` thumbnails in a folder of the test's own,
/// within [`ROOMY`], once its start's walk has counted them: the session, its wakes, the
/// cache, and a path in the folder for [`remove`].
fn with_cache(
    gpu: &GpuContext,
    name: &str,
    entries: u64,
) -> (
    Session,
    Receiver<()>,
    Arc<apertrust_base::cache::Cache>,
    PathBuf,
) {
    let photo = scratch(name);
    let cache = apertrust_base::cache::Cache::create(photo.parent().unwrap().join("cache"));
    let cache = Arc::new(cache.expect("a cache"));
    cache_thumbnails(&cache, 0..entries);
    let (woken, wakes) = mpsc::channel();
    let wake = move || {
        let _ = woken.send(());
    };
    let options = CacheOptions {
        cache: Arc::clone(&cache),
        limit: ROOMY,
    };
    let session = Session::spawn(
        gpu.clone(),
        OPERATIONS,
        &[],
        BUILD,
        ViewOptions::default(),
        Some(options),
        Arc::new(wake),
        open::testing::loading(synthetic),
    );
    let deadline = Instant::now() + TEST_WAIT;
    while cache.sizes().is_none() {
        assert!(Instant::now() < deadline, "the start's walk ends in time");
        std::thread::sleep(Duration::from_millis(1));
    }
    (session, wakes, cache, photo)
}

/// The thumbnails' usage an [`Event::Cache`] tells.
fn thumbnails_told(event: &Event) -> Option<apertrust_base::cache::Usage> {
    match event {
        Event::Cache(CacheEvent::Sizes { sizes, .. }) => {
            Some(sizes.of(apertrust_base::cache::THUMBNAILS))
        }
        _ => None,
    }
}

/// `Sizes` is answered at once with what the session's handle counts, then again by a
/// walk, which counts what another process wrote meanwhile; its answer comes last, so
/// it is the fact a client keeps.
#[test]
fn sizes_are_told_from_the_count_at_once_then_walked_again() {
    use apertrust_base::cache::{Cache, Usage};
    let gpu = gpu();
    let (session, wakes, cache, photo) = with_cache(&gpu, "cache-sizes", 4);
    cache_thumbnails(&Cache::open(cache.folder()), 4..6);

    session.send(Command::Cache(CacheCommand::Sizes));
    let six = |e: &Event| thumbnails_told(e).is_some_and(|usage| usage.entries == 6);
    let events = until(&session, &wakes, six);
    let told: Vec<_> = events.iter().filter_map(thumbnails_told).collect();
    let usage = |entries| Usage {
        entries,
        bytes: entries * CACHED,
    };
    assert_eq!(told, [usage(4), usage(6)]);
    let Some(Event::Cache(CacheEvent::Sizes { limited, limit, .. })) = events.last() else {
        panic!("the walk's answer comes last: {events:?}");
    };
    assert_eq!((*limited, *limit), (usage(6), ROOMY));
    drop(session);
    remove(&photo);
}

/// A Clear is a cancellable `UserBackground` job, its row's title, progress, detail
/// and outcome its own messages, and as it ends it tells the sizes again, with the
/// kind empty.
#[test]
fn a_clear_is_a_job_with_a_row_and_tells_the_sizes_as_it_ends() {
    use apertrust_base::cache::{THUMBNAILS, Usage};
    let gpu = gpu();
    let (session, wakes, cache, photo) = with_cache(&gpu, "cache-clear", 10);

    let clear = session.send(Command::Cache(CacheCommand::Clear { kind: THUMBNAILS }));
    let mut events = Vec::new();
    let (job, own) = follow(&session, &wakes, &mut events, clear, ended);
    assert_eq!(
        own.first(),
        Some(&JobEvent::Added {
            job,
            kind: "cache-clear",
            queue: Some(Queue::UserBackground),
            title: Message::new("job-cache-clear").with("kind", "thumbnails"),
            cancellable: true,
            destination: None,
            detail: None,
            progress: jobs::Progress::default(),
            retries: None,
            quiet: false,
        })
    );
    let progress: Vec<_> = own
        .iter()
        .filter_map(|e| match e {
            JobEvent::Progress { done, total, .. } => Some(jobs::Progress {
                done: *done,
                total: *total,
            }),
            _ => None,
        })
        .collect();
    assert_eq!(
        progress.first().map(|p| p.total),
        Some(Some(10)),
        "{progress:?}"
    );
    let done = jobs::Progress {
        done: 10,
        total: Some(10),
    };
    assert_eq!(progress.last(), Some(&done));
    let detail = own.iter().rev().find_map(|e| match e {
        JobEvent::Detail { detail, .. } => Some(detail.clone()),
        _ => None,
    });
    let now = Message::new("job-cache-clear-now")
        .with("done", 10u64)
        .with("total", 10u64);
    assert_eq!(detail, Some(Some(now)));
    // 10,090 bytes: 10 kB.
    let cleared = Message::new("job-cache-cleared")
        .with("kind", "thumbnails")
        .with("entries", 10u64)
        .with(
            "size",
            crate::jobs::Argument::Decimals {
                value: 10.0,
                at_least: 0,
            },
        )
        .with("unit", "kb");
    assert!(
        matches!(
            own.last(),
            Some(JobEvent::Ended {
                state: State::Finished,
                outcome: Some(outcome),
                failure: None,
                ..
            }) if *outcome == cleared
        ),
        "{own:?}"
    );
    // The sizes, before the job's end, the kind empty.
    let told = events.iter().filter_map(thumbnails_told).next_back();
    assert_eq!(told, Some(Usage::default()));
    assert_eq!(
        cache.walk(&|| false).unwrap().unwrap().of(THUMBNAILS),
        Usage::default()
    );
    drop(session);
    remove(&photo);
}

/// A Clear cancelled stops before its next removal: the entries it reached are gone,
/// the rest stay, and its outcome and the sizes say so.
#[test]
fn a_clear_cancelled_stops_before_its_next_removal() {
    use apertrust_base::cache::{THUMBNAILS, Usage};
    let gpu = gpu();
    let (session, wakes, cache, photo) = with_cache(&gpu, "cache-clear-cancelled", 10);
    let (hold, begun, permit) = crate::testing::Hold::new();
    session.send(Command::Test(TestCommand::HoldClear(hold)));
    let clear = session.send(Command::Cache(CacheCommand::Clear { kind: THUMBNAILS }));
    // Held as it tells none done, then after each of two removals.
    for _ in 0..2 {
        begun
            .recv_timeout(TEST_WAIT)
            .expect("the clear tells its progress");
        permit.send(()).unwrap();
    }
    begun
        .recv_timeout(TEST_WAIT)
        .expect("the clear tells its progress");
    let mut events = Vec::new();
    let (job, _) = follow(&session, &wakes, &mut events, clear, |_| true);
    session.send(Command::CancelJob { job });
    let stopping = |e: &JobEvent| {
        matches!(
            e,
            JobEvent::State {
                state: State::Cancelled,
                ..
            }
        )
    };
    follow(&session, &wakes, &mut events, clear, stopping);
    drop(permit);

    let (_, own) = follow(&session, &wakes, &mut events, clear, ended);
    let cancelled = Message::new("job-cache-clear-cancelled")
        .with("kind", "thumbnails")
        .with("entries", 2u64)
        .with(
            "size",
            crate::jobs::Argument::Decimals {
                value: 2.0,
                at_least: 1,
            },
        )
        .with("unit", "kb");
    assert!(
        matches!(
            own.last(),
            Some(JobEvent::Ended {
                state: State::Cancelled,
                outcome: Some(outcome),
                failure: None,
                ..
            }) if *outcome == cancelled
        ),
        "{own:?}"
    );
    let left = Usage {
        entries: 8,
        bytes: 8 * CACHED,
    };
    let told = events.iter().filter_map(thumbnails_told).next_back();
    assert_eq!(told, Some(left));
    assert_eq!(cache.walk(&|| false).unwrap().unwrap().of(THUMBNAILS), left);
    drop(session);
    remove(&photo);
}

/// A Clear is refused for a kept kind, for a kind a Clear is clearing already, and
/// with no cache, where the sizes say there is none.
#[test]
fn a_clear_is_refused_for_a_kept_kind_one_under_way_and_no_cache() {
    use apertrust_base::cache::{LIBRARIES, THUMBNAILS};
    let gpu = gpu();
    let (session, wakes, _cache, photo) = with_cache(&gpu, "cache-refused", 3);
    let kept = session.send(Command::Cache(CacheCommand::Clear { kind: LIBRARIES }));
    let events = until(
        &session,
        &wakes,
        |e| matches!(e, Event::Failed(SessionError::Refused { command, .. }) if *command == kept),
    );
    assert!(
        matches!(
            refusal(&events, kept),
            Some(SessionError::CacheKept { kind }) if *kind == LIBRARIES
        ),
        "{events:?}"
    );

    let (hold, begun, permit) = crate::testing::Hold::new();
    session.send(Command::Test(TestCommand::HoldClear(hold)));
    let first = session.send(Command::Cache(CacheCommand::Clear { kind: THUMBNAILS }));
    begun.recv_timeout(TEST_WAIT).expect("the clear begins");
    let again = session.send(Command::Cache(CacheCommand::Clear { kind: THUMBNAILS }));
    let mut events = until(
        &session,
        &wakes,
        |e| matches!(e, Event::Failed(SessionError::Refused { command, .. }) if *command == again),
    );
    assert!(
        matches!(
            refusal(&events, again),
            Some(SessionError::CacheClearing { kind }) if *kind == THUMBNAILS
        ),
        "{events:?}"
    );
    drop(permit);
    follow(&session, &wakes, &mut events, first, ended);
    drop(session);
    remove(&photo);

    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let none = session.send(Command::Cache(CacheCommand::Clear { kind: THUMBNAILS }));
    session.send(Command::Cache(CacheCommand::Sizes));
    let events = until(&session, &wakes, |e| matches!(e, Event::Cache(_)));
    assert!(
        matches!(refusal(&events, none), Some(SessionError::NoCache)),
        "{events:?}"
    );
    assert!(matches!(
        events.last(),
        Some(Event::Cache(CacheEvent::NoCache))
    ));
}
