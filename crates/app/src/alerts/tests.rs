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

use apertrust_ui::{Locale, Theme};

use super::*;

const NONE: Running = Running {
    stoppable: 0,
    waiting: 0,
    drafts: 0,
};
const EXPORT: Running = Running {
    stoppable: 1,
    waiting: 0,
    drafts: 0,
};
const STUCK: Running = Running {
    stoppable: 0,
    waiting: 1,
    drafts: 0,
};
const SAVED: Edit<'static> = Edit::Saved;

#[test]
fn quitting_with_nothing_running_asks_nothing() {
    let mut guard = Guard::default();
    assert_eq!(guard.attempt(NONE, SAVED), Attempt::Leave);
    assert!(!guard.holds_close(NONE, SAVED));
}

#[test]
fn quitting_with_a_job_running_asks_once_and_waits_for_the_answer() {
    let mut guard = Guard::default();
    assert!(guard.holds_close(EXPORT, SAVED));
    assert_eq!(guard.attempt(EXPORT, SAVED), Attempt::Ask);
    // Quit again, or the window's close, while the alert is up: no second alert.
    assert_eq!(guard.attempt(EXPORT, SAVED), Attempt::Hold);
    // Even if the job ends meanwhile, the alert is the person's to answer.
    assert_eq!(guard.attempt(NONE, SAVED), Attempt::Hold);
}

#[test]
fn cancelling_the_alert_stays_and_the_next_quit_asks_again() {
    let mut guard = Guard::default();
    assert_eq!(guard.attempt(EXPORT, SAVED), Attempt::Ask);
    guard.answered(false);
    assert!(!guard.confirmed());
    assert_eq!(guard.attempt(EXPORT, SAVED), Attempt::Ask);
}

#[test]
fn confirming_waits_for_the_jobs_that_cannot_stop_and_then_leaves() {
    let mut guard = Guard::default();
    assert_eq!(guard.attempt(EXPORT, SAVED), Attempt::Ask);
    guard.answered(true);
    assert!(guard.confirmed());
    // The export was cancelled and has not ended yet; a job that cannot stop runs.
    assert_eq!(guard.attempt(STUCK, SAVED), Attempt::Hold);
    assert_eq!(guard.attempt(EXPORT, SAVED), Attempt::Hold);
    assert_eq!(guard.attempt(NONE, SAVED), Attempt::Leave);
}

#[test]
fn when_the_alert_cannot_be_shown_one_quit_leaves_and_the_next_asks_again() {
    let mut guard = Guard::default();
    assert_eq!(guard.attempt(EXPORT, SAVED), Attempt::Ask);
    guard.leave_once();
    assert!(!guard.holds_close(EXPORT, SAVED));
    assert_eq!(guard.attempt(EXPORT, SAVED), Attempt::Leave);
    assert_eq!(guard.attempt(EXPORT, SAVED), Attempt::Ask);
}

#[test]
fn where_the_platform_shows_no_alert_quitting_leaves_as_before() {
    let mut guard = Guard::default();
    assert_eq!(guard.attempt(EXPORT, SAVED), Attempt::Ask);
    guard.skip();
    assert_eq!(guard.attempt(EXPORT, SAVED), Attempt::Leave);
    assert!(!guard.holds_close(EXPORT, SAVED));
}

fn context(locale: Locale) -> egui::Context {
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    apertrust_ui::set_locale(&ctx, locale);
    ctx
}

#[test]
fn the_overwrite_question_is_a_destructive_yes_and_a_default_cancel_in_the_language() {
    let request = overwrite_request(&context(Locale::EnGb), false);
    assert_eq!(request.title, "Export in overwrite mode?");
    assert_eq!(request.check(), Ok(()));
    let buttons: Vec<_> = request
        .buttons
        .iter()
        .map(|button| (button.label.as_str(), button.role))
        .collect();
    assert_eq!(
        buttons,
        [("Overwrite", Role::Destructive), ("Cancel", Role::Cancel)]
    );
    // Cancel is the default, which Return presses, and Escape's as well; Overwrite is
    // reached by a click or by Tab alone.
    assert_eq!((request.default, request.cancel()), (1, Some(1)));
    // And carries Don't ask again, which the quit alert does not, and which the alert
    // leaves out while `--conf` holds the setting.
    assert_eq!(
        overwrite_request(&context(Locale::EnGb), true).suppression,
        None
    );
    let held = overwrite_request(&context(Locale::EnGb), true);
    assert_eq!((held.buttons.len(), held.default), (2, 1));
    assert_eq!(request.suppression.as_deref(), Some("Don’t ask again"));
    let quit = quit_request(&context(Locale::EnGb), EXPORT, SAVED);
    assert_eq!(quit.suppression, None);
    let suppression = |locale| overwrite_request(&context(locale), false).suppression;
    assert_eq!(suppression(Locale::Uk).as_deref(), Some("Більше не питати"));
    assert_eq!(
        suppression(Locale::Pl).as_deref(),
        Some("Nie pytaj ponownie")
    );
    let ukrainian = overwrite_request(&context(Locale::Uk), false);
    assert_eq!(ukrainian.buttons[0].label, "Перезаписати");
    assert_eq!(ukrainian.buttons[1].label, "Скасувати");
    let polish = overwrite_request(&context(Locale::Pl), false);
    assert_eq!(polish.buttons[1].label, "Anuluj");
}

#[test]
fn only_a_yes_with_the_box_ticked_stops_the_overwrite_question() {
    let after = |purpose, answer| {
        let mut overwrite = Question::overwrite(true, false);
        overwrite.answered(purpose, answer);
        overwrite.asks()
    };
    assert!(!after(Purpose::Overwrite, Answer::Ticked(0)));
    // Not ticked, a no, taken away, or another alert's: the question stays.
    assert!(after(Purpose::Overwrite, Answer::Pressed(0)));
    assert!(after(Purpose::Overwrite, Answer::Ticked(1)));
    assert!(after(Purpose::Overwrite, Answer::Dismissed));
    assert!(after(Purpose::Quit, Answer::Ticked(0)));
    assert!(after(Purpose::Discard, Answer::Ticked(0)));
    // `--conf` holds it: it stays whatever the answer.
    let mut held = Question::overwrite(true, true);
    held.answered(Purpose::Overwrite, Answer::Ticked(0));
    assert!(held.asks());
    // Already off, it stays off.
    let mut off = Question::overwrite(false, false);
    off.answered(Purpose::Overwrite, Answer::Pressed(0));
    assert!(!off.asks());
    // Discard History's question, by its own answers alone.
    let mut discard = Question::discard(true, false);
    discard.answered(Purpose::Overwrite, Answer::Ticked(0));
    assert!(discard.asks());
    discard.answered(Purpose::Discard, Answer::Ticked(1));
    assert!(discard.asks());
    discard.answered(Purpose::Discard, Answer::Ticked(0));
    assert!(!discard.asks());
}

/// What Discard History… does: asked, sent at once with the question off, or nothing,
/// by the photo, the setting and whether the platform shows alerts; and a yes sent only
/// to the photo it was asked for, opened the same way.
#[test]
fn discard_history_asks_sends_or_does_nothing_by_the_photo_the_setting_and_the_platform() {
    let readable = Discarding {
        open: 3,
        unreadable: false,
    };
    let unreadable = Discarding {
        unreadable: true,
        ..readable
    };
    let (on, off) = (
        Question::discard(true, false),
        Question::discard(false, false),
    );
    assert_eq!(discard(Some(readable), on, true), Discard::Ask(readable));
    assert_eq!(discard(Some(readable), off, true), Discard::Send(readable));
    // An unreadable edit always asks.
    assert_eq!(
        discard(Some(unreadable), off, true),
        Discard::Ask(unreadable)
    );
    // No alert on the platform: only what asks nothing runs.
    assert_eq!(discard(Some(readable), on, false), Discard::Nothing);
    assert_eq!(discard(Some(readable), off, false), Discard::Send(readable));
    assert_eq!(discard(Some(unreadable), off, false), Discard::Nothing);
    assert_eq!(discard(None, off, true), Discard::Nothing);
    assert!(discard_runs(on, false, true) && discard_runs(off, false, false));
    assert!(!discard_runs(on, false, false) && !discard_runs(off, true, false));
    // The answer: the same photo opened the same way, sent; its history read otherwise
    // since, asked again in those words; another photo, or none, dropped.
    let yes = |asked, now| discard_confirmed(Some(asked), now);
    assert_eq!(yes(readable, Some(readable)), Discard::Send(readable));
    assert_eq!(yes(unreadable, Some(readable)), Discard::Ask(readable));
    assert_eq!(yes(readable, Some(unreadable)), Discard::Ask(unreadable));
    let other = Discarding {
        open: 4,
        ..readable
    };
    assert_eq!(yes(readable, Some(other)), Discard::Nothing);
    assert_eq!(yes(readable, None), Discard::Nothing);
    assert_eq!(discard_confirmed(None, Some(readable)), Discard::Nothing);
}

/// What Compress History does: asked whenever it would remove a step, sent at once with
/// the End at the last step, or nothing, by the photo, what it drops and whether the
/// platform shows alerts; and a yes sent only to the question it was asked.
#[test]
fn compress_history_asks_sends_or_does_nothing_by_the_photo_what_it_drops_and_the_platform() {
    let middle = Drops::After(3);
    let step = Some(StepId(7));
    let ask = |open, up_to, drops| Compress::Ask(Compressing { open, up_to, drops });
    assert_eq!(
        compress(Some(3), None, Some(middle), true),
        ask(3, None, middle)
    );
    assert_eq!(
        compress(Some(3), None, Some(Drops::All(4)), true),
        ask(3, None, Drops::All(4))
    );
    // Up to a step with steps after it asks the same.
    assert_eq!(
        compress(Some(3), step, Some(middle), true),
        ask(3, step, middle)
    );
    // The End, or the step, the last drops nothing, so it runs at once, with or without
    // alerts, up to the step it names.
    assert_eq!(compress(Some(3), None, None, true), Compress::Send(None));
    assert_eq!(compress(Some(3), None, None, false), Compress::Send(None));
    assert_eq!(compress(Some(3), step, None, false), Compress::Send(step));
    // No alert on the platform: only what asks nothing runs.
    for up_to in [None, step] {
        assert_eq!(
            compress(Some(3), up_to, Some(middle), false),
            Compress::Nothing
        );
    }
    assert_eq!(compress(None, None, Some(middle), true), Compress::Nothing);
    assert_eq!(compress(None, None, None, true), Compress::Nothing);
    assert!(compress_runs(Some(middle), true) && compress_runs(None, false));
    assert!(!compress_runs(Some(middle), false));
    // The answer: the same question, sent to the step it was asked for; the steps after
    // the End or the step changed since, asked again; another photo, or none, or another
    // step, dropped.
    for up_to in [None, step] {
        let asked = Compressing {
            open: 3,
            up_to,
            drops: middle,
        };
        let yes = |now| compress_confirmed(Some(asked), now);
        assert_eq!(yes(Some(asked)), Compress::Send(up_to));
        let more = Compressing {
            drops: Drops::After(4),
            ..asked
        };
        assert_eq!(yes(Some(more)), Compress::Ask(more));
        let original = Compressing {
            drops: Drops::All(4),
            ..asked
        };
        assert_eq!(yes(Some(original)), Compress::Ask(original));
        let other = Compressing { open: 4, ..asked };
        assert_eq!(yes(Some(other)), Compress::Nothing);
        let another = Compressing {
            up_to: Some(StepId(8)),
            ..asked
        };
        assert_eq!(yes(Some(another)), Compress::Nothing);
        assert_eq!(yes(None), Compress::Nothing);
        assert_eq!(compress_confirmed(None, Some(asked)), Compress::Nothing);
    }
}

/// The Compress question: a destructive yes and a default Cancel, no box, naming the steps it
/// removes in each language's plural form.
#[test]
fn the_compress_question_names_the_steps_it_removes_in_every_language() {
    let request = compress_request(&context(Locale::EnGb), Drops::After(3));
    assert_eq!(request.title, "Compress the history?");
    assert_eq!(
        request.message,
        "The 3 steps after the selected one will be removed."
    );
    assert_eq!(request.check(), Ok(()));
    let buttons: Vec<_> = (request.buttons.iter())
        .map(|button| (button.label.as_str(), button.role))
        .collect();
    assert_eq!(
        buttons,
        [("Compress", Role::Destructive), ("Cancel", Role::Cancel)]
    );
    assert_eq!((request.default, request.cancel()), (1, Some(1)));
    assert_eq!(request.suppression, None);
    let message = |drops| compress_request(&context(Locale::EnGb), drops).message;
    assert_eq!(
        message(Drops::After(1)),
        "The step after the selected one will be removed."
    );
    assert_eq!(
        message(Drops::All(12)),
        "All 12 steps will be removed and the photo will be unedited."
    );
    assert_eq!(
        message(Drops::All(1)),
        "The step will be removed and the photo will be unedited."
    );
    // Ukrainian and Polish choose their own forms: one, few and many.
    let said = |locale, drops| compress_request(&context(locale), drops).message;
    for (count, uk, pl) in [
        (1, "1 крок", "1 krok"),
        (3, "3 кроки", "3 kroki"),
        (5, "5 кроків", "5 kroków"),
    ] {
        assert!(
            said(Locale::Uk, Drops::After(count)).contains(uk),
            "{count}"
        );
        assert!(said(Locale::Uk, Drops::All(count)).contains(uk), "{count}");
        assert!(
            said(Locale::Pl, Drops::After(count)).contains(pl),
            "{count}"
        );
        assert!(said(Locale::Pl, Drops::All(count)).contains(pl), "{count}");
    }
    for locale in Locale::ALL {
        let words = apertrust_ui::Translator::new(locale);
        let request = compress_request(&context(locale), Drops::All(12));
        assert_eq!(request.title, words.text("alert-compress-title"));
        assert_eq!(
            request.buttons[0].label,
            words.text("alert-compress-button")
        );
        assert!(request.message.contains("12"), "{locale:?}");
    }
    let (mirror, _) = exporting();
    let mut guard = Guard::default();
    let then = |answer, guard: &mut Guard| then(Purpose::Compress, answer, guard, &mirror);
    assert_eq!(then(Answer::Pressed(0), &mut guard), Then::Compress);
    assert_eq!(then(Answer::Pressed(1), &mut guard), Then::Nothing);
    assert_eq!(then(Answer::Dismissed, &mut guard), Then::Nothing);
    assert_eq!(then(Answer::Failed, &mut guard), Then::Nothing);
}

#[test]
fn the_discard_question_is_a_destructive_yes_and_a_default_cancel_in_every_language() {
    let file = "IMG_2041.ARW.apxmp";
    let request = discard_request(&context(Locale::EnGb), false, false, file);
    assert_eq!(request.title, "Discard this photo’s history?");
    assert_eq!(
        request.message,
        "The photo goes back to how it first opened, and its history is cleared. Undo \
         brings it back until the photo closes."
    );
    assert_eq!(request.check(), Ok(()));
    let buttons: Vec<_> = (request.buttons.iter())
        .map(|button| (button.label.as_str(), button.role))
        .collect();
    assert_eq!(
        buttons,
        [
            ("Discard History", Role::Destructive),
            ("Cancel", Role::Cancel)
        ]
    );
    assert_eq!((request.default, request.cancel()), (1, Some(1)));
    assert_eq!(request.suppression.as_deref(), Some("Don’t ask again"));
    // Held by `--conf`: no box.
    let held = discard_request(&context(Locale::EnGb), true, false, file);
    assert_eq!(held.suppression, None);
    // An edit part of whose history cannot be read: what goes, and the file to copy
    // first; it always asks, so no box.
    let unreadable = discard_request(&context(Locale::EnGb), false, true, file);
    assert_eq!(unreadable.suppression, None);
    assert!(unreadable.message.contains(file), "{}", unreadable.message);
    assert_eq!(unreadable.check(), Ok(()));
    for locale in Locale::ALL {
        let words = apertrust_ui::Translator::new(locale);
        let request = discard_request(&context(locale), false, true, "a.apxmp");
        assert_eq!(request.title, words.text("alert-discard-title"));
        assert_eq!(request.buttons[0].label, words.text("alert-discard-button"));
        assert!(request.message.contains("a.apxmp"), "{locale:?}");
    }
    let (mirror, _) = exporting();
    let mut guard = Guard::default();
    let then = |answer, guard: &mut Guard| then(Purpose::Discard, answer, guard, &mirror);
    assert_eq!(then(Answer::Pressed(0), &mut guard), Then::Discard);
    assert_eq!(then(Answer::Ticked(0), &mut guard), Then::Discard);
    assert_eq!(then(Answer::Pressed(1), &mut guard), Then::Nothing);
    assert_eq!(then(Answer::Dismissed, &mut guard), Then::Nothing);
    assert_eq!(then(Answer::Failed, &mut guard), Then::Nothing);
    assert!(!guard.confirmed());
}

/// A preset's Update and a style's Delete name it and run only on a yes, Delete destructive
/// with Cancel the default, in every language.
#[test]
fn a_preset_s_update_and_a_style_s_delete_ask_and_run_on_a_yes() {
    for locale in Locale::ALL {
        let words = apertrust_ui::Translator::new(locale);
        let update = update_preset_request(&context(locale), "Bright");
        assert!(update.title.contains("Bright"), "{locale:?}");
        assert_eq!(
            update.buttons[0].label,
            words.text("alert-preset-update-button")
        );
        assert_eq!(update.default, 0);
        let delete = delete_request(&context(locale), "Bright");
        assert!(delete.title.contains("Bright"), "{locale:?}");
        assert_eq!(delete.buttons[0].role, Role::Destructive);
        assert_eq!(delete.default, 1);
        let workspace = delete_workspace_request(&context(locale), "Wedding");
        assert!(workspace.title.contains("Wedding"), "{locale:?}");
        assert_eq!(workspace.check(), Ok(()), "{locale:?}");
        assert_eq!(workspace.buttons[0].role, Role::Destructive);
        assert_eq!(workspace.default, 1);
    }
    let (mirror, _) = exporting();
    let mut guard = Guard::default();
    for (purpose, yes) in [
        (Purpose::UpdatePreset, Then::UpdatePreset),
        (Purpose::DeleteStyle, Then::DeleteStyle),
        (Purpose::DeleteWorkspace, Then::DeleteWorkspace),
    ] {
        assert_eq!(then(purpose, Answer::Pressed(0), &mut guard, &mirror), yes);
        let no = then(purpose, Answer::Pressed(1), &mut guard, &mirror);
        assert_eq!(no, Then::Nothing);
        let gone = then(purpose, Answer::Dismissed, &mut guard, &mirror);
        assert_eq!(gone, Then::Nothing);
    }
}

/// The alert for a preset's Update that could not write its file names the preset and says
/// the write's reason, in every language, with one button that Return and Escape both press,
/// and asks nothing of the app after.
#[test]
fn a_preset_that_could_not_be_updated_says_why_with_one_button() {
    let (mirror, _) = exporting();
    let mut guard = Guard::default();
    for locale in Locale::ALL {
        let request = preset_failed_request(&context(locale), "Bright", "Permission denied");
        assert!(request.title.contains("Bright"), "{locale:?}");
        assert!(request.message.contains("Permission denied"), "{locale:?}");
        assert_eq!(request.check(), Ok(()), "{locale:?}");
        assert_eq!(request.buttons.len(), 1, "{locale:?}");
        assert_eq!(
            (request.default, request.cancel()),
            (0, Some(0)),
            "{locale:?}"
        );
    }
    let purpose = Purpose::PresetFailed;
    let told = then(purpose, Answer::Pressed(0), &mut guard, &mirror);
    assert_eq!(told, Then::Told);
}

/// The alert for a workspace file that is not imported names the file and says why, in every
/// language, with one button that Return and Escape both press, and asks nothing of the app
/// after.
#[test]
fn a_workspace_file_not_imported_says_which_and_why_with_one_button() {
    let (mirror, _) = exporting();
    let mut guard = Guard::default();
    let reasons = [
        (
            NotImported::Unread("Permission denied".into()),
            "Permission denied",
        ),
        (NotImported::Damaged("invalid key".into()), "invalid key"),
        (NotImported::NoTab, ""),
        (NotImported::Newer, ""),
        (
            NotImported::NotWritten("No space left".into()),
            "No space left",
        ),
    ];
    for locale in Locale::ALL {
        for (why, said) in &reasons {
            let request = workspace_not_imported_request(&context(locale), "street.toml", why);
            assert!(request.title.contains("street.toml"), "{locale:?}");
            assert!(request.message.contains(said), "{locale:?}");
            assert!(!request.message.is_empty(), "{locale:?}");
            assert_eq!(request.check(), Ok(()), "{locale:?}");
            assert_eq!(request.buttons.len(), 1, "{locale:?}");
            assert_eq!(
                (request.default, request.cancel()),
                (0, Some(0)),
                "{locale:?}"
            );
        }
    }
    let purpose = Purpose::WorkspaceNotImported;
    let told = then(purpose, Answer::Pressed(0), &mut guard, &mirror);
    assert_eq!(told, Then::Told);
}

/// A mirror with an export of the user's running, and its job.
fn exporting() -> (Mirror, JobId) {
    let job = crate::testing::jobs::ids(1)[0];
    let mut mirror = Mirror::new(None);
    let added = crate::testing::jobs::added(job, apertrust_engine::jobs::Queue::UserExport, None);
    mirror.apply(&added);
    (mirror, job)
}

/// Discard History's question as Linux draws it, and for an edit part of whose history
/// cannot be read.
#[test]
fn the_discard_question_is_photographed() {
    use apertrust_ui::components::{AlertBody, ButtonOrder};
    let mut results = egui_kittest::SnapshotResults::new();
    for (name, unreadable) in [("alert-discard", false), ("alert-discard-unreadable", true)] {
        let ctx = context(Locale::EnGb);
        let request = discard_request(&ctx, false, unreadable, "IMG_2041.ARW.apxmp");
        let mut ticked = false;
        let mut harness = apertrust_ui::testing::harness()
            .with_size(egui::vec2(480.0, 240.0))
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
            .build_ui(move |ui| {
                AlertBody::new(&request, &mut ticked)
                    .order(ButtonOrder::DefaultLast)
                    .show(ui);
            });
        harness.run();
        harness.snapshot(name);
        results.extend(harness.take_snapshot_results());
    }
}

#[test]
fn only_a_yes_to_the_overwrite_question_exports() {
    let (mirror, _) = exporting();
    let mut guard = Guard::default();
    let then = |answer, guard: &mut Guard| then(Purpose::Overwrite, answer, guard, &mirror);
    assert_eq!(then(Answer::Pressed(0), &mut guard), Then::Export);
    assert_eq!(then(Answer::Pressed(1), &mut guard), Then::Nothing);
    assert_eq!(then(Answer::Dismissed, &mut guard), Then::Nothing);
    // The overwrite question says nothing of quitting.
    assert!(!guard.confirmed());
}

#[test]
fn a_yes_to_the_quit_alert_stops_the_jobs_that_can_be_stopped_and_a_no_stops_none() {
    let (mirror, job) = exporting();
    let mut guard = Guard::default();
    assert_eq!(guard.attempt(mirror.running(), SAVED), Attempt::Ask);
    let stop = then(Purpose::Quit, Answer::Pressed(0), &mut guard, &mirror);
    assert_eq!(stop, Then::Stop(vec![job]));
    assert!(guard.confirmed());

    let mut guard = Guard::default();
    assert_eq!(guard.attempt(mirror.running(), SAVED), Attempt::Ask);
    for answer in [Answer::Pressed(1), Answer::Dismissed] {
        let nothing = then(Purpose::Quit, answer, &mut guard, &mirror);
        assert_eq!(nothing, Then::Nothing);
        assert!(!guard.confirmed());
        // Back to asking: the next Quit asks again.
        assert_eq!(guard.attempt(mirror.running(), SAVED), Attempt::Ask);
    }
}

#[test]
fn a_quit_alert_whose_window_could_not_be_made_lets_that_quit_leave_and_the_next_ask() {
    let (mirror, _) = exporting();
    let mut guard = Guard::default();
    assert_eq!(guard.attempt(mirror.running(), SAVED), Attempt::Ask);
    let leave = then(Purpose::Quit, Answer::Failed, &mut guard, &mirror);
    assert_eq!(leave, Then::Leave);
    assert!(!guard.confirmed());
    assert_eq!(guard.attempt(mirror.running(), SAVED), Attempt::Leave);
    assert_eq!(guard.attempt(mirror.running(), SAVED), Attempt::Ask);
    // Failed is no yes and ticks nothing: the other questions do nothing on it.
    assert!(!Answer::Failed.confirmed() && !Answer::Failed.ticked());
    for purpose in [
        Purpose::Overwrite,
        Purpose::Save,
        Purpose::Discard,
        Purpose::Compress,
    ] {
        assert_eq!(
            then(purpose, Answer::Failed, &mut guard, &mirror),
            Then::Nothing
        );
    }
}

#[test]
fn leaving_asks_through_the_alert_only_once_and_says_so() {
    let mut guard = Guard::default();
    let mut leave = Leave::new(&mut guard, EXPORT, SAVED);
    assert!(!leave.may());
    assert!(leave.ask);
    let mut leave = Leave::new(&mut guard, EXPORT, SAVED);
    assert!(!leave.may());
    assert!(!leave.ask, "the alert is up");
    let mut guard = Guard::default();
    let mut leave = Leave::new(&mut guard, NONE, SAVED);
    assert!(leave.may());
    assert!(!leave.ask);
}

#[test]
fn the_quit_message_says_what_a_yes_does_to_the_jobs_running() {
    let ctx = context(Locale::EnGb);
    let message = |stoppable, waiting| {
        quit_request(
            &ctx,
            Running {
                stoppable,
                waiting,
                drafts: 0,
            },
            SAVED,
        )
    };
    let stops = message(2, 0);
    assert_eq!(stops.title, "Quit while a job is running?");
    assert!(
        stops.message.starts_with("The running jobs stop"),
        "{}",
        stops.message
    );
    assert_eq!(stops.check(), Ok(()));
    let mixed = message(1, 1);
    assert!(
        mixed.message.contains("once the others have finished"),
        "{}",
        mixed.message
    );
    let waits = message(0, 1);
    assert!(
        waits.message.starts_with("Apertrust quits once"),
        "{}",
        waits.message
    );
    assert_eq!(waits.buttons[0].label, "Quit");
    assert_eq!(waits.buttons[0].role, Role::Destructive);
    assert_eq!(waits.buttons[1].role, Role::Cancel);
}

#[test]
fn quitting_waits_for_a_write_under_way_and_leaves_once_it_is_saved() {
    let mut guard = Guard::default();
    assert!(guard.holds_close(NONE, Edit::Writing));
    assert_eq!(guard.attempt(NONE, Edit::Writing), Attempt::Hold);
    assert!(!guard.waited(NONE, Edit::Writing));
    assert_eq!(guard.attempt(NONE, Edit::Writing), Attempt::Hold);
    // Written: Quit runs again and leaves.
    assert!(guard.waited(NONE, SAVED));
    assert_eq!(guard.attempt(NONE, SAVED), Attempt::Leave);
    assert!(!guard.waited(NONE, SAVED));
}

#[test]
fn quitting_after_a_failed_write_asks_and_a_yes_leaves() {
    let mut guard = Guard::default();
    let failed = Edit::Failed("disk full");
    assert!(guard.holds_close(NONE, failed));
    // The write under way fails: Quit asks.
    assert_eq!(guard.attempt(NONE, Edit::Writing), Attempt::Hold);
    assert_eq!(guard.attempt(NONE, failed), Attempt::Ask);
    assert_eq!(guard.attempt(NONE, failed), Attempt::Hold);
    // Cancel stays, and the next Quit asks again; Quit Anyway leaves.
    guard.answered(false);
    assert_eq!(guard.attempt(NONE, failed), Attempt::Ask);
    guard.answered(true);
    assert_eq!(guard.attempt(NONE, failed), Attempt::Leave);
}

#[test]
fn the_quit_alert_says_why_the_last_changes_were_not_saved_cancel_the_default() {
    for locale in Locale::ALL {
        let ctx = context(locale);
        let words = apertrust_ui::Translator::new(locale);
        let request = quit_request(&ctx, NONE, Edit::Failed("disk full"));
        let mut args = Args::new();
        args.set("error", "disk full");
        let said = words.text_with("alert-quit-save-message", Some(&args));
        assert_eq!(request.title, words.text("alert-quit-save-title"));
        assert_eq!(request.message, said, "{locale:?}");
        assert_eq!(request.check(), Ok(()));
        let buttons: Vec<_> = request.buttons.iter().map(|b| b.role).collect();
        assert_eq!(buttons, [Role::Destructive, Role::Cancel]);
        assert_eq!(request.buttons[0].label, words.text("alert-quit-anyway"));
        // Cancel is the default, which Return presses, and Escape's too.
        assert_eq!((request.default, request.cancel()), (1, Some(1)));
        // With a job running too, what a yes does to it follows.
        let both = quit_request(&ctx, EXPORT, Edit::Failed("disk full"));
        assert!(both.message.starts_with(&said), "{locale:?}");
        assert!(both.message.len() > said.len() + 2, "{locale:?}");
    }
    let english = quit_request(&context(Locale::EnGb), NONE, Edit::Failed("disk full"));
    assert_eq!(english.title, "Quit without your last changes?");
    assert_eq!(
        english.message,
        "Your last changes couldn’t be saved: disk full"
    );
    assert_eq!(english.buttons[0].label, "Quit Anyway");
}

#[test]
fn the_save_warning_s_alert_says_why_and_try_again_writes_again() {
    let request = save_request(&context(Locale::EnGb), "IMG_2041.ARW", "disk full");
    assert_eq!(request.title, "The edit isn’t saved");
    assert_eq!(
        request.message,
        "The edit of IMG_2041.ARW couldn’t be written beside it: disk full"
    );
    assert_eq!(request.check(), Ok(()));
    assert_eq!(request.buttons[0].label, "Try Again");
    assert_eq!((request.default, request.cancel()), (0, Some(1)));
    let (mirror, _) = exporting();
    let mut guard = Guard::default();
    let then = |answer, guard: &mut Guard| then(Purpose::Save, answer, guard, &mirror);
    assert_eq!(then(Answer::Pressed(0), &mut guard), Then::RetrySave);
    assert_eq!(then(Answer::Pressed(1), &mut guard), Then::Nothing);
    assert_eq!(then(Answer::Dismissed, &mut guard), Then::Nothing);
    assert!(!guard.confirmed());
}

#[test]
fn a_refused_drop_s_alert_names_the_first_thing_dropped_and_says_why() {
    let ctx = context(Locale::EnGb);
    let request = refused_request(&ctx, "notes.txt", Refusal::Unknown);
    assert_eq!(request.title, "Can’t open notes.txt");
    assert_eq!(request.message, "Only folders and raw photos open here.");
    assert_eq!(request.check(), Ok(()));
    // One button, which Return and Escape both press.
    assert_eq!(request.buttons.len(), 1);
    assert_eq!(request.buttons[0].label, "OK");
    assert_eq!((request.default, request.cancel()), (0, Some(0)));
    // An edit whose photo is not beside it names the photo.
    let edit = refused_request(&ctx, "IMG_2041.ARW.apxmp", Refusal::NoPhoto);
    assert_eq!(edit.title, "Can’t open IMG_2041.ARW.apxmp");
    assert_eq!(
        edit.message,
        "Its photo, IMG_2041.ARW, isn’t in the same folder."
    );
    assert_eq!(edit.check(), Ok(()));
    let (mirror, _) = exporting();
    let mut guard = Guard::default();
    let told = then(Purpose::Refused, Answer::Pressed(0), &mut guard, &mirror);
    assert_eq!(told, Then::Told);
}
