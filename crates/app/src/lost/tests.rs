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

//! Ending for a lost graphics device (decision 145): the one function that says so and
//! leaves, and the panic hook's decision. What the frame does with it is in
//! `tests/lost_device.rs`.

use std::cell::Cell;

use apertrust_engine::gpu::GpuContext;

use super::*;
use crate::testing::lost::{Recording, destroy, device};

fn ending(gpu: Option<GpuContext>) -> (Ending, Recording) {
    let seen = Recording::default();
    (Ending::new(gpu, Arc::new(seen.clone())), seen)
}

/// The message is asked once, with the driver's reason, then what the caller saves, then
/// the exit with the documented status; a second call while the first is under way does
/// nothing, so a panic the first causes, or the session's word of the loss after the
/// frame's own, never asks again.
#[test]
fn ending_says_so_once_saves_and_leaves_with_its_status() {
    let (ending, seen) = ending(None);
    let saved = Cell::new(0);
    ending.end("Destroyed: Device is destroyed.", || {
        // Said after the save, which its outcome words.
        assert!(seen.alerts().is_empty() && seen.exits().is_empty());
        saved.set(saved.get() + 1);
        Saved::Yes
    });
    ending.end("Destroyed: Device is destroyed.", || {
        saved.set(saved.get() + 1);
        Saved::Yes
    });
    let alerts = seen.alerts();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert_eq!(alerts[0].title, "The graphics card stopped");
    assert!(
        alerts[0].body.contains("Your edits are saved"),
        "{:?}",
        alerts[0]
    );
    assert!(
        alerts[0].body.contains("Open Apertrust again"),
        "{:?}",
        alerts[0]
    );
    assert_eq!(
        alerts[0].detail,
        "The driver said: Destroyed: Device is destroyed."
    );
    assert_eq!(saved.get(), 1);
    assert_eq!(seen.exits(), [EXIT_STATUS]);
    assert!(ending.begun());
}

/// The alert says it in the language the app is in, and in each language the reason is
/// the driver's own words and the app's name stands where the message names it.
#[test]
fn the_alert_is_said_in_the_apps_language() {
    for locale in [
        Locale::EnGb,
        Locale::EnUs,
        Locale::De,
        Locale::Pl,
        Locale::Uk,
    ] {
        let (ending, _) = ending(None);
        ending.words(Arc::new(Translator::new(locale)));
        let said = ending.message("Unknown: ring gfx timeout", Saved::Yes);
        let unsaved = ending.message("Unknown: ring gfx timeout", Saved::Unconfirmed);
        for part in [&said.title, &said.body, &said.detail, &said.button] {
            assert!(!part.is_empty(), "{locale:?}: {said:?}");
            assert!(!part.starts_with("alert-lost"), "{locale:?}: {said:?}");
        }
        // The other wording is a message of its own, in the same language, naming the app.
        assert!(
            !unsaved.body.starts_with("alert-lost"),
            "{locale:?}: {unsaved:?}"
        );
        assert_ne!(said.body, unsaved.body, "{locale:?}");
        assert!(
            unsaved.body.contains("Apertrust"),
            "{locale:?}: {unsaved:?}"
        );
        assert!(
            said.detail.contains("Unknown: ring gfx timeout"),
            "{locale:?}: {said:?}"
        );
        assert!(said.body.contains("Apertrust"), "{locale:?}: {said:?}");
        let english = Translator::new(Locale::EnGb).text("alert-lost-title");
        assert_eq!(
            said.title == english,
            matches!(locale, Locale::EnGb | Locale::EnUs)
        );
    }
}

/// A panic of the main thread while the device is lost is the same end, said with the
/// device's own reason; with the device whole, or on another thread, it is not ours, and
/// goes on as the hook before this one had it.
#[test]
fn a_panic_while_the_device_is_lost_ends_as_the_frame_does() {
    let gpu = device();
    let (ending, seen) = ending(Some(gpu.clone()));
    // The device whole: the panic is not ours.
    assert!(!ending.after_panic(true));
    assert!(seen.alerts().is_empty() && seen.exits().is_empty());
    destroy(&gpu);
    let reason = gpu.lost().expect("the destroyed device is lost").to_owned();
    // Lost, but another thread's panic: the engine's is caught by the session.
    assert!(!ending.after_panic(false));
    assert!(seen.alerts().is_empty() && seen.exits().is_empty());
    // Lost, the main thread's: the end.
    assert!(ending.after_panic(true));
    let alerts = seen.alerts();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert!(
        alerts[0].detail.contains(&reason),
        "{alerts:?} for {reason}"
    );
    assert_eq!(seen.exits(), [EXIT_STATUS]);
    // The frame's own end after it asks nothing more.
    ending.end(&reason, || Saved::Yes);
    assert_eq!(seen.alerts().len(), 1);
    // What the hook cannot wait for it does not claim: the message is the unconfirmed one.
    assert_eq!(
        alerts[0].body,
        ending.message(&reason, Saved::Unconfirmed).body
    );
}

/// A panic while the end is under way, as the save's own, is not the end's to take again:
/// it goes on as the hook before this one had it, whatever the device and the thread.
#[test]
fn a_panic_while_the_end_is_under_way_goes_to_the_hook_before() {
    let gpu = device();
    let (ending, seen) = ending(Some(gpu.clone()));
    destroy(&gpu);
    let during = Cell::new(None);
    ending.end("Destroyed", || {
        during.set(Some(ending.after_panic(true)));
        Saved::Yes
    });
    assert_eq!(during.get(), Some(false));
    assert_eq!(seen.alerts().len(), 1, "{:?}", seen.alerts());
    assert_eq!(seen.exits(), [EXIT_STATUS]);
}

/// A session that never answers is waited for the whole bound and no longer.
#[test]
fn the_wait_for_a_session_that_never_answers_ends_at_its_bound() {
    let wait = Duration::from_millis(120);
    let (ending, _) = ending(None);
    let ending = ending.waiting(wait);
    let looks = Cell::new(0);
    let started = std::time::Instant::now();
    let answer: Option<()> = ending.wait_for(|| {
        looks.set(looks.get() + 1);
        None
    });
    let waited = started.elapsed();
    assert_eq!(answer, None);
    assert!(waited >= wait, "waited {waited:?}");
    // Its own bound, with room for the scheduler: a wait of several times it is an overrun.
    assert!(waited < wait * 4, "waited {waited:?}");
    assert!(looks.get() > 1, "looked {} times", looks.get());
}

/// An answer ends the wait as it comes, long before the bound.
#[test]
fn the_wait_ends_as_the_session_answers() {
    let (ending, _) = ending(None);
    let looks = Cell::new(0);
    let started = std::time::Instant::now();
    let answer = ending.wait_for(|| {
        looks.set(looks.get() + 1);
        (looks.get() == 3).then_some(Saved::Yes)
    });
    assert_eq!(answer, Some(Saved::Yes));
    assert_eq!(looks.get(), 3);
    assert!(started.elapsed() < SAVE_WAIT, "{:?}", started.elapsed());
}
