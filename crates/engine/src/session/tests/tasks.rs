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

//! Jobs and their GPU tasks: their events in order, cancels, the stack's limit and a session
//! ending with them.

use super::*;

#[test]
fn a_change_to_the_live_photo_waits_for_one_step_of_a_gpu_task_at_most() {
    let gpu = gpu();
    let path = scratch("one-step");
    let (session, wakes) = beside_a_viewport(&gpu, &path);
    let (told, mut heard) = Heard::start();
    let (long, permit) = Synthetic::new("long", Queue::UserBackground, 50, &told).gated(50);
    session.send(Command::Test(TestCommand::Synthetic(long)));
    for (step, value) in [(1, -0.5), (2, 1.0), (3, -1.0), (4, 0.25)] {
        // The engine thread is in the step, as in a long one, when the change comes.
        heard.until(&Told::Began("long", step));
        let sent = session.send(set("brightness", ControlValue::Number(value), false));
        permit.send(()).unwrap();
        // Its frame comes with the next step held for its permit, so after this step
        // and before any other: one that waited for that step would never come.
        until(&session, &wakes, frame_after(sent));
    }
    // The rest of the steps run on their own.
    drop(permit);
    heard.until(&Told::Ended("long", Ok(50)));
    drop(session);
    remove(&path);
}

#[test]
fn a_cancel_takes_effect_before_the_task_s_next_step() {
    let gpu = gpu();
    let path = scratch("cancel-job");
    let (session, wakes) = beside_a_viewport(&gpu, &path);
    let (told, mut heard) = Heard::start();
    let (job, permit) = Synthetic::new("cancelled", Queue::UserBackground, 50, &told)
        .cancellable()
        .gated(50);
    let started = session.send(Command::Test(TestCommand::Synthetic(job)));
    heard.until(&Told::Began("cancelled", 1));
    let mut events = Vec::new();
    let (job, _) = follow(&session, &wakes, &mut events, started, |e| {
        matches!(
            e,
            JobEvent::State {
                state: State::Running,
                ..
            }
        )
    });
    // Sent while the engine thread is in the first step, then that step ends.
    session.send(Command::CancelJob { job });
    permit.send(()).unwrap();
    let (_, own) = follow(&session, &wakes, &mut events, started, ended);
    assert!(
        matches!(
            own.last(),
            Some(JobEvent::Ended {
                state: State::Cancelled,
                failure: None,
                ..
            })
        ),
        "{own:?}"
    );
    heard.until(&Told::Ended("cancelled", Err(TaskError::Cancelled)));
    // The engine goes on: a resize's frame comes, which a second step, held for its
    // permit, would hold back.
    let sent = session.send(Command::Resize {
        width: 80,
        height: 60,
    });
    until(&session, &wakes, frame_after(sent));
    assert_eq!(heard.began("cancelled"), 1);
    // Cancelling a job that has ended changes nothing.
    let sent = session.send(Command::CancelJob { job });
    session.send(Command::Resize {
        width: 64,
        height: 48,
    });
    let events = until(&session, &wakes, frame_after(sent));
    assert!(failures(&events).is_empty(), "{events:?}");
    drop(permit);
    drop(session);
    remove(&path);
}

#[test]
fn waiting_tasks_step_in_darktable_s_order() {
    let gpu = gpu();
    let (session, _wakes) = start_with(&gpu, &[], synthetic);
    let (told, mut heard) = Heard::start();
    let (foreground, go) = Synthetic::new("fg", Queue::UserForeground, 8, &told).held();
    let (background, permit) = Synthetic::new("bg", Queue::UserBackground, 3, &told).gated(1);
    session.send(Command::Test(TestCommand::Synthetic(foreground)));
    session.send(Command::Test(TestCommand::Synthetic(background)));
    // The background task's first step holds the engine thread while the foreground's
    // arrives, so both wait for the next turn.
    heard.until(&Told::Began("bg", 1));
    go.send(()).unwrap();
    heard.until(&Told::Handed("fg"));
    permit.send(()).unwrap();
    heard.until(&Told::Ended("fg", Ok(8)));
    heard.until(&Told::Ended("bg", Ok(3)));
    // darktable's rule, each step added to its queue as a job: a foreground head
    // starts at priority 4 and a background one at 0, which gains one each turn it
    // loses, a tie going to the earlier queue, so it wins once at 5.
    let expected = [
        ("bg", 1),
        ("fg", 1),
        ("fg", 2),
        ("fg", 3),
        ("fg", 4),
        ("fg", 5),
        ("bg", 2),
        ("fg", 6),
        ("fg", 7),
        ("fg", 8),
        ("bg", 3),
    ];
    assert_eq!(heard.steps(), expected);
}

/// The session keeps the latest [`RETRIES_KEPT`] retries, the oldest dropped past
/// them, and each is taken once (decision 72).
#[test]
fn the_latest_64_retries_are_kept_and_each_is_taken_once() {
    // Job numbers come only from a control.
    let control = apertrust_base::jobs::Control::start(|_| {});
    let ids: Vec<JobId> = (0..=RETRIES_KEPT)
        .map(|_| {
            let job = jobs::Job::new("test", "a job to number", |_| Ok(()));
            control.add(Queue::SystemBackground, job)
        })
        .collect();
    let retries = Retries::default();
    for &job in &ids {
        retries.keep(job, Command::Reset, Numbering::of(1));
    }
    let kept = Some((Command::Reset, Numbering::of(1)));
    assert_eq!(RETRIES_KEPT, 64);
    assert_eq!(retries.take(ids[0]), None, "the oldest is dropped");
    assert_eq!(retries.take(ids[1]), kept);
    assert_eq!(retries.take(ids[1]), None, "used once");
    assert_eq!(retries.take(ids[RETRIES_KEPT]), kept);
}

#[test]
fn a_job_s_events_reach_the_client_in_order_its_added_naming_its_command() {
    let gpu = gpu();
    let (session, wakes) = start_with(&gpu, &[], synthetic);
    let (told, _heard) = Heard::start();
    // The first reports its whole row (decision 72), the second its title and
    // progress alone.
    let jobs = [
        ("first", Queue::UserBackground, 3, true, true),
        ("second", Queue::UserForeground, 2, false, false),
    ];
    let started = jobs.map(|(label, queue, steps, cancellable, reporting)| {
        let job = Synthetic::new(label, queue, steps, &told);
        let job = if cancellable { job.cancellable() } else { job };
        let job = if reporting { job.reporting() } else { job };
        session.send(Command::Test(TestCommand::Synthetic(job)))
    });
    let mut events = Vec::new();
    for ((label, queue, steps, cancellable, reporting), command) in jobs.into_iter().zip(started) {
        let (job, own) = follow(&session, &wakes, &mut events, command, ended);
        let steps = Message::new("job-synthetic-steps").with("steps", steps);
        let mut expected = vec![
            JobEvent::Added {
                job,
                kind: "synthetic",
                queue: Some(queue),
                title: Message::new("job-synthetic"),
                cancellable,
                destination: reporting.then(|| Destination::Folder(label.into())),
                detail: reporting.then(|| Message::new("job-synthetic-queued")),
                progress: jobs::Progress {
                    done: 0,
                    total: reporting.then_some(1),
                },
                retries: None,
                quiet: false,
            },
            JobEvent::State {
                job,
                state: State::Queued,
            },
            JobEvent::State {
                job,
                state: State::Running,
            },
        ];
        if reporting {
            expected.extend([
                JobEvent::Detail {
                    job,
                    detail: Some(Message::new("job-synthetic-detail")),
                },
                JobEvent::Destination {
                    job,
                    destination: Destination::File(Path::new(label).join("done")),
                },
            ]);
        }
        expected.extend([
            JobEvent::Title { job, title: steps },
            JobEvent::Progress {
                job,
                done: 1,
                total: Some(1),
            },
            JobEvent::Ended {
                job,
                state: State::Finished,
                outcome: reporting.then(|| Message::new("job-synthetic-done")),
                failure: None,
                at: std::time::SystemTime::UNIX_EPOCH,
                offers: if reporting {
                    vec![Offer::Retry { items: 1 }]
                } else {
                    Vec::new()
                },
            },
        ]);
        // The end's time is the control's clock: compared apart.
        let mut own = own;
        if let Some(JobEvent::Ended { at, .. }) = own.last_mut() {
            *at = std::time::SystemTime::UNIX_EPOCH;
        }
        assert_eq!(own, expected);
    }
    // Only `Added` names a command.
    for event in &events {
        if let Event::Job { event, command } = event {
            assert_eq!(command.is_some(), matches!(event, JobEvent::Added { .. }));
        }
    }
}

/// The observer's map of the jobs shown: each from its `Added` to its `Ended`, with
/// whether it can be cancelled, the rest of its row leaving the map as it was; so a
/// cancel stops one that can be, is refused for one that cannot, and changes nothing
/// once it has ended.
#[test]
fn the_observer_keeps_each_job_shown_from_its_added_to_its_end() {
    let (woken, wakes) = mpsc::channel();
    let (outbox, drain) = outbox::channel(Arc::new(move || {
        let _ = woken.send(());
    }));
    let (inbox, _tasks) = mpsc::channel();
    let mut jobs = Jobs::start(outbox, inbox);
    let shown = |jobs: &Jobs| -> Vec<(JobId, bool)> {
        let shown = jobs.shown.lock().unwrap_or_else(PoisonError::into_inner);
        shown
            .iter()
            .map(|(job, cancellable)| (*job, *cancellable))
            .collect()
    };
    let mut events = Vec::new();
    let mut until = |job: JobId, last: fn(&JobEvent) -> bool| {
        while !events
            .iter()
            .any(|e| matches!(e, Event::Job { event, .. } if event.job() == job && last(event)))
        {
            wakes
                .recv_timeout(TEST_WAIT)
                .expect("the job's events come in time");
            events.extend(drain.events());
        }
    };
    let (told, _heard) = Heard::start();
    // Each held before it hands its task, its detail and destination reported.
    let (first, _go) = Synthetic::new("first", Queue::UserBackground, 1, &told)
        .cancellable()
        .reporting()
        .held();
    let (second, go) = Synthetic::new("second", Queue::UserBackground, 1, &told)
        .reporting()
        .held();
    let one = jobs.add(1, first.queue, |tasks| first.job(tasks));
    let two = jobs.add(2, second.queue, |tasks| second.job(tasks));
    assert_eq!(shown(&jobs), [(one, true), (two, false)]);
    until(one, |e| matches!(e, JobEvent::Destination { .. }));
    assert_eq!(shown(&jobs), [(one, true), (two, false)]);

    // Cancelled as it waits, it ends and goes.
    assert_eq!(jobs.cancel(one).ok(), Some(true));
    until(one, ended);
    assert_eq!(shown(&jobs), [(two, false)]);
    assert!(matches!(
        jobs.cancel(two),
        Err(SessionError::NotCancellable { job }) if job == two
    ));
    // Its go gone, the second ends without handing its task.
    drop(go);
    until(two, ended);
    assert_eq!(shown(&jobs), []);
    // Ended, its cancel is not taken.
    assert_eq!(jobs.cancel(two).ok(), Some(false));
}

#[test]
fn a_job_that_panics_or_fails_ends_failed_and_the_session_goes_on() {
    let gpu = gpu();
    let path = scratch("failed-job");
    let (session, wakes) = beside_a_viewport(&gpu, &path);
    let (told, mut heard) = Heard::start();
    let faults = [
        ("body", Fault::BodyPanics),
        ("panics", Fault::StepPanics(2)),
        ("fails", Fault::StepFails(1)),
        ("refused", Fault::StepInvalid(2)),
        // Its last step, which hands the body its result.
        ("refused-last", Fault::StepInvalid(3)),
    ];
    let mut events = Vec::new();
    for (label, fault) in faults {
        let job = Synthetic::new(label, Queue::UserBackground, 3, &told).fault(fault);
        let command = session.send(Command::Test(TestCommand::Synthetic(job)));
        let (_, own) = follow(&session, &wakes, &mut events, command, ended);
        let Some(JobEvent::Ended {
            state: State::Finished,
            failure: Some(failure),
            ..
        }) = own.last()
        else {
            panic!("{label} did not end failed: {own:?}");
        };
        let cause = match fault {
            Fault::BodyPanics => jobs::Failure::PANICKED,
            _ => "synthetic",
        };
        assert_eq!(failure.cause, cause, "{label}: {failure:?}");
    }
    // The tasks the GPU refused told their bodies why, before the jobs ended, the one
    // refused in its last step too, never its result.
    heard.steps();
    for label in ["refused", "refused-last"] {
        let refused =
            |told: &Told| matches!(told, Told::Ended(l, Err(TaskError::Failed(_))) if *l == label);
        assert!(heard.seen.iter().any(refused), "{label}: {:?}", heard.seen);
        let answered = |told: &Told| matches!(told, Told::Ended(l, Ok(_)) if *l == label);
        assert!(
            !heard.seen.iter().any(answered),
            "{label}: {:?}",
            heard.seen
        );
    }
    // The session goes on: a change renders, and a job runs to its end.
    let sent = session.send(set("brightness", ControlValue::Number(-0.5), false));
    until(&session, &wakes, frame_after(sent));
    let after = Synthetic::new("after", Queue::UserBackground, 3, &told);
    session.send(Command::Test(TestCommand::Synthetic(after)));
    heard.until(&Told::Ended("after", Ok(3)));
    drop(session);
    remove(&path);
}

#[test]
fn a_session_ends_with_a_gpu_job_that_cannot_be_cancelled_in_flight() {
    let gpu = gpu();
    let path = scratch("job-at-drop");
    let (session, wakes) = beside_a_viewport(&gpu, &path);
    let (told, mut heard) = Heard::start();
    let (stubborn, go) = Synthetic::new("stubborn", Queue::UserBackground, 40, &told).held();
    let stubborn = session.send(Command::Test(TestCommand::Synthetic(stubborn)));
    // Its second step waits an hour, so it never finishes before the drop.
    let yielding = Synthetic::new("yielding", Queue::UserBackground, 100_000, &told);
    let yielding = yielding.cancellable().fault(Fault::StepSleeps(2));
    session.send(Command::Test(TestCommand::Synthetic(yielding)));
    heard.until(&Told::Began("yielding", 1));
    let mut events = Vec::new();
    let (job, _) = follow(&session, &wakes, &mut events, stubborn, |e| {
        matches!(
            e,
            JobEvent::State {
                state: State::Running,
                ..
            }
        )
    });
    // It cannot be cancelled from its progress.
    let cancel = session.send(Command::CancelJob { job });
    until(&session, &wakes, |e| {
        matches!(e, Event::Failed(SessionError::Refused { command, error })
            if *command == cancel && matches!(**error, SessionError::NotCancellable { job: refused } if refused == job))
    });

    let (ended, done) = mpsc::channel();
    std::thread::spawn(move || {
        drop(session);
        let _ = ended.send(());
    });
    // The session's end cancels the job that can be, and finishes the other, whose
    // body hands its task only now, as the control shuts down.
    heard.until(&Told::Ended("yielding", Err(TaskError::Cancelled)));
    go.send(()).unwrap();
    heard.until(&Told::Ended("stubborn", Ok(40)));
    done.recv_timeout(TEST_WAIT)
        .expect("the session ends once the job that cannot be cancelled has finished");
    remove(&path);
}

#[test]
fn a_task_that_has_stepped_outlasts_the_stack_s_limit_of_thirty() {
    let gpu = gpu();
    let (session, _wakes) = start_with(&gpu, &[], synthetic);
    let (told, mut heard) = Heard::start();
    let newer = Synthetic::new("newer", Queue::SystemForeground, 1, &told).tasks(31);
    let (newer, go) = newer.held();
    let (started, permit) = Synthetic::new("started", Queue::SystemForeground, 2, &told).gated(1);
    session.send(Command::Test(TestCommand::Synthetic(newer)));
    session.send(Command::Test(TestCommand::Synthetic(started)));
    // The first step holds the engine thread while 31 newer tasks arrive, so the stack
    // holds the stepped task under 31 that have not stepped.
    heard.until(&Told::Began("started", 1));
    go.send(()).unwrap();
    heard.until(&Told::Handed("newer"));
    permit.send(()).unwrap();
    heard.until(&Told::Ended("started", Ok(2)));
    // Past 30 the oldest that had not stepped went, the first two handed.
    let ends = heard.ends("newer", 31);
    assert_eq!(
        ends[..2],
        [Err(TaskError::Stopped), Err(TaskError::Stopped)]
    );
    assert!(ends[2..].iter().all(|end| *end == Ok(1)), "{ends:?}");
}

/// A task asleep whose job is cancelled is dropped at the next step, with nothing left
/// to wake, and its body hears it cancelled.
#[test]
fn a_task_asleep_is_dropped_as_its_job_is_cancelled() {
    let mut driven = Driven::new(&[]);
    let (told, mut heard) = Heard::start();
    let synthetic = Synthetic::new("asleep", Queue::UserBackground, 2, &told)
        .cancellable()
        .fault(Fault::StepSleeps(1));
    let job = (driven.engine.jobs).add(0, Queue::UserBackground, |tasks| synthetic.job(tasks));
    heard.until(&Told::Handed("asleep"));
    for item in driven.inbox.try_iter() {
        if let Inbox::Task(waiting) = item {
            driven.engine.jobs.background.add(waiting);
        }
    }
    driven.engine.jobs.step(&driven.gpu);
    let background = &driven.engine.jobs.background;
    assert!(background.wakes_at().is_some() && !background.waiting());
    assert!(driven.engine.jobs.control.cancel(job));
    driven.engine.jobs.step(&driven.gpu);
    assert_eq!(driven.engine.jobs.background.wakes_at(), None);
    heard.until(&Told::Ended("asleep", Err(TaskError::Cancelled)));
}

/// A task asleep has stepped, so it counts in the stack's limit of 30 and is never the
/// one that goes: past 30, the oldest that has not stepped does. Woken, it runs to its
/// end, and no other task is stopped.
#[test]
fn a_task_asleep_keeps_its_place_in_the_stack_s_limit() {
    fn take(driven: &mut Driven) {
        for item in driven.inbox.try_iter() {
            if let Inbox::Task(waiting) = item {
                driven.engine.jobs.background.add(waiting);
            }
        }
    }
    let mut driven = Driven::new(&[]);
    let (told, mut heard) = Heard::start();
    let foreground = Queue::SystemForeground;
    let sleeper = Synthetic::new("sleeper", foreground, 2, &told).fault(Fault::StepSleeps(1));
    let job = (driven.engine.jobs).add(0, foreground, |tasks| sleeper.job(tasks));
    heard.until(&Told::Handed("sleeper"));
    take(&mut driven);
    driven.engine.jobs.step(&driven.gpu);
    assert!(driven.engine.jobs.background.wakes_at().is_some(), "asleep");
    let many = Synthetic::new("many", foreground, 1, &told).tasks(30);
    (driven.engine.jobs).add(0, foreground, |tasks| many.job(tasks));
    heard.until(&Told::Handed("many"));
    take(&mut driven);
    assert_eq!(heard.ends("many", 1), [Err(TaskError::Stopped)]);
    driven.engine.jobs.background.wake_job(job);
    let deadline = Instant::now() + TEST_WAIT;
    let ended = |seen: &[Told], label| {
        (seen.iter())
            .filter(|told| matches!(told, Told::Ended(l, _) if *l == label))
            .count()
    };
    while ended(&heard.seen, "sleeper") < 1 || ended(&heard.seen, "many") < 30 {
        driven.engine.jobs.step(&driven.gpu);
        heard.steps();
        assert!(Instant::now() < deadline, "heard {:?}", heard.seen);
    }
    assert!(heard.seen.contains(&Told::Ended("sleeper", Ok(2))));
    let ends = heard.ends("many", 30);
    assert!(ends[1..].iter().all(|end| *end == Ok(1)), "{ends:?}");
}

#[test]
fn a_panic_ending_the_jobs_still_lets_the_session_end() {
    let mut driven = Driven::new(&[]);
    let (told, mut heard) = Heard::start();
    // It cannot be cancelled, so the control's end waits for its body, which waits
    // for a task no one has stepped yet.
    let waiting = Synthetic::new("waiting", Queue::UserBackground, 3, &told);
    driven.run([Command::Test(TestCommand::Synthetic(waiting))]);
    heard.until(&Told::Handed("waiting"));
    let Driven {
        mut engine, inbox, ..
    } = driven;
    engine.jobs.panic_in_finish = true;
    let (ended, done) = mpsc::channel();
    std::thread::spawn(move || {
        let panicked = catch_unwind(AssertUnwindSafe(|| engine.finish(inbox))).is_err();
        let _ = ended.send(panicked);
    });
    let panicked = done
        .recv_timeout(TEST_WAIT)
        .expect("the jobs end after the panic");
    assert!(panicked, "the panic goes on once the jobs have ended");
    heard.until(&Told::Ended("waiting", Err(TaskError::Stopped)));
}
