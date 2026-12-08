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

//! Quit and its alert, with jobs running, dialogs open and a restart.

use super::*;
use crate::testing::actions::registry;

#[test]
fn quit_with_nothing_running_asks_nothing_and_a_system_job_does_not_count() {
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::QUIT);
    assert!(closing(&harness));
    assert_eq!(asked_alerts(&host), 0);

    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let job = crate::testing::jobs::ids(1)[0];
    let thumbnails =
        crate::testing::jobs::added(job, apertrust_engine::jobs::Queue::SystemBackground, None);
    harness.state().queue(thumbnails);
    press_action(&mut harness, ActionId::QUIT);
    assert!(closing(&harness));
    assert_eq!(asked_alerts(&host), 0);
}

#[test]
fn quit_waits_for_the_edit_s_write_and_leaves_once_it_is_saved() {
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let through = harness.state_mut().change_edit();
    press_action(&mut harness, ActionId::QUIT);
    harness.step();
    assert!(!closing(&harness));
    assert_eq!(asked_alerts(&host), 0);
    // Confirmed: Quit runs again by itself, and leaves.
    harness.state().saved(through);
    harness.step();
    assert!(closing(&harness));
    assert_eq!(asked_alerts(&host), 0);
}

#[test]
fn quit_after_a_failed_write_asks_with_cancel_the_default_and_quit_anyway() {
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    // The last write is under way, then fails: Quit asks once it knows.
    let through = harness.state_mut().change_edit();
    press_action(&mut harness, ActionId::QUIT);
    harness.state().save_failed(through, "disk full");
    harness.step();
    assert!(!closing(&harness));
    assert_eq!(asked_alerts(&host), 1);
    let request = host.0.borrow().alerts[0].clone();
    assert_eq!(request.title, "Quit without your last changes?");
    assert_eq!(
        request.message,
        "Your last changes couldn’t be saved: disk full"
    );
    assert_eq!(request.buttons[0].label, "Quit Anyway");
    assert_eq!((request.default, request.cancel()), (1, Some(1)));
    // Cancel stays; the next Quit asks again, and Quit Anyway leaves.
    answer_alert(&host, dialog_host::Answer::Pressed(1));
    harness.step();
    assert!(!closing(&harness));
    press_action(&mut harness, ActionId::QUIT);
    assert_eq!(asked_alerts(&host), 2);
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert!(closing(&harness));
}

#[test]
fn quit_with_an_export_running_asks_once_and_stays_while_the_alert_is_up() {
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    start_export(&mut harness);
    press_action(&mut harness, ActionId::QUIT);
    assert!(!closing(&harness));
    assert_eq!(asked_alerts(&host), 1);
    let request = host.0.borrow().alerts[0].clone();
    assert_eq!(request.title, "Quit while a job is running?");
    assert_eq!(request.buttons[0].label, "Quit");
    assert_eq!(
        request.buttons[0].role,
        apertrust_ui::alert::Role::Destructive
    );
    assert_eq!(request.cancel(), Some(1));
    // Quit again, Close Window, the window's close button: none asks a second time, and
    // none leaves.
    press_action(&mut harness, ActionId::QUIT);
    press_action(&mut harness, ActionId::CLOSE_WINDOW);
    assert_eq!(asked_alerts(&host), 1);
    assert!(!closing(&harness));
    assert!(stopped(harness.state()).is_empty());
}

#[test]
fn under_a_drawn_alert_quit_and_close_window_do_nothing_as_under_the_mac_s() {
    // The quit alert up, as Linux draws it: Quit, Close Window and the window's close
    // button neither take it away nor ask it again, frame after frame.
    let host = with_drawn_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    start_export(&mut harness);
    press_action(&mut harness, ActionId::QUIT);
    assert_eq!(asked_alerts(&host), 1);
    assert!(host.0.borrow().alert.is_some());
    press_action(&mut harness, ActionId::QUIT);
    press_action(&mut harness, ActionId::CLOSE_WINDOW);
    harness.step();
    harness.step();
    assert_eq!(asked_alerts(&host), 1);
    assert!(host.0.borrow().alert.is_some(), "still up");
    assert!(host.0.borrow().answer.is_none(), "not dismissed");
    assert!(!closing(&harness));
    // The save warning's alert up: Quit leaves it as it is, never the quit alert.
    let host = with_drawn_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let through = harness.state_mut().change_edit();
    harness.state().save_failed(through, "disk full");
    harness.run();
    let ctx = harness.ctx.clone();
    let request = alerts::save_request(&ctx, "photo.raw", "disk full");
    let state = &mut harness.state_mut().app;
    let purpose = alerts::Purpose::Save;
    state
        .alerts
        .ask(&mut state.dialogs, purpose, &request, &ctx);
    press_action(&mut harness, ActionId::QUIT);
    harness.step();
    assert_eq!(asked_alerts(&host), 1);
    assert_eq!(harness.state().alerts.pending(), Some(purpose));
    assert!(host.0.borrow().alert.is_some());
    assert!(!closing(&harness));
    // Over a modal dialog, Quit neither closes the alert nor the dialog, nor waits for
    // them: nothing is left to quit once they go.
    let host = FakeHost::on(OperatingSystem::Nix);
    {
        let mut hosted = host.0.borrow_mut();
        hosted.native_alerts = true;
        hosted.drawn_alerts = true;
    }
    let mut dialogs = dialog_host::AppDialogs::new(host.clone());
    let ctx = egui::Context::default();
    let (keeper, _) = Keeper::nowhere();
    dialogs.open(settings_dialog::Settings::new(&keeper, false), None, &ctx);
    let request = alerts::overwrite_request(&ctx, false);
    assert_eq!(dialogs.ask(&request, &ctx), dialog_host::Ask::Shown);
    assert!(!dialogs.quit());
    assert!(!host.0.borrow().closing);
    assert!(host.0.borrow().alert.is_some());
    answer_alert(&host, dialog_host::Answer::Pressed(1));
    assert!(!dialogs.frame(&ctx, true), "no Quit was held");
}

#[test]
fn under_a_drawn_alert_a_press_on_the_main_window_raises_the_alert() {
    let host = with_drawn_alerts();
    let mut dialogs = dialog_host::AppDialogs::new(host.clone());
    let ctx = egui::Context::default();
    let request = alerts::save_request(&ctx, "photo.raw", "disk full");
    assert_eq!(dialogs.ask(&request, &ctx), dialog_host::Ask::Shown);
    host.0.borrow_mut().alert.as_mut().expect("up").focused = false;
    // As `raw_input_hook` asks it on Linux, where the host draws the alert, as on Windows.
    assert!(raises_under_modal(
        dialogs.shown().is_some_and(|shown| shown.modal()),
        true,
        OperatingSystem::Nix
    ));
    dialogs.raise();
    assert_eq!(host.0.borrow().alert_fronted, 1);
    assert!(host.0.borrow().alert.expect("up").focused);
}

#[test]
fn cancelling_the_quit_alert_keeps_the_app_and_the_job_and_the_next_quit_asks_again() {
    for answer in [
        dialog_host::Answer::Pressed(1),
        dialog_host::Answer::Dismissed,
    ] {
        let host = with_alerts();
        let mut harness = dialogged(host.clone());
        harness.run();
        start_export(&mut harness);
        press_action(&mut harness, ActionId::QUIT);
        answer_alert(&host, answer);
        harness.step();
        assert!(!closing(&harness), "{answer:?}");
        assert!(stopped(harness.state()).is_empty(), "{answer:?}");
        assert!(!harness.state().quit.confirmed(), "{answer:?}");
        press_action(&mut harness, ActionId::QUIT);
        assert_eq!(asked_alerts(&host), 2, "{answer:?}");
    }
}

#[test]
fn confirming_the_quit_alert_stops_the_export_and_the_app_leaves_once_it_has_ended() {
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let job = start_export(&mut harness);
    press_action(&mut harness, ActionId::QUIT);
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    // The export is asked to stop, and the app stays until the engine says it has.
    assert_eq!(stopped(harness.state()), [job]);
    assert!(!closing(&harness));
    harness.step();
    assert!(!closing(&harness));
    end_export(&mut harness, job);
    harness.step();
    assert!(closing(&harness));
    assert_eq!(asked_alerts(&host), 1);
}

#[test]
fn quit_after_the_engine_stops_mid_export_leaves_without_asking_or_waiting() {
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    start_export(&mut harness);
    harness.run();
    // A second export sent and never added, as when the engine dies before adding it.
    harness.state_mut().mirror.jobs.starting(8);
    let show = harness.state_mut().mirror.jobs.engine_stopped();
    assert_eq!(show, jobs::Show::Update);
    press_action(&mut harness, ActionId::QUIT);
    assert!(closing(&harness));
    assert_eq!(asked_alerts(&host), 0);
    assert!(stopped(harness.state()).is_empty());
}

#[test]
fn confirming_waits_for_a_job_that_cannot_be_stopped_and_stops_only_the_others() {
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    // Two numbers from one control, since each control numbers its own jobs from 1.
    let numbers = crate::testing::jobs::ids(2);
    let (export, stuck) = (numbers[0], numbers[1]);
    let event =
        crate::testing::jobs::added(export, apertrust_engine::jobs::Queue::UserExport, None);
    harness.state().queue(event);
    let delete = crate::testing::jobs::added_stoppable(
        stuck,
        apertrust_engine::jobs::Queue::UserForeground,
        None,
        false,
    );
    harness.state().queue(delete);
    press_action(&mut harness, ActionId::QUIT);
    // The message says both: some stop, the app waits for the others.
    let message = host.0.borrow().alerts[0].message.clone();
    assert!(
        message.contains("once the others have finished"),
        "{message}"
    );
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(stopped(harness.state()), [export]);
    end_export(&mut harness, export);
    harness.step();
    assert!(!closing(&harness), "the delete still runs");
    let ended = crate::testing::jobs::ended(stuck, apertrust_engine::jobs::State::Finished, None);
    harness.state().queue(ended);
    harness.step();
    assert!(closing(&harness));
}

#[test]
fn the_window_s_close_button_asks_the_quit_alert_too() {
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    start_export(&mut harness);
    let input = harness.input_mut();
    let root = input.viewports.entry(egui::ViewportId::ROOT).or_default();
    root.events.push(egui::ViewportEvent::Close);
    harness.step();
    // The close is cancelled, and the app asks instead.
    assert!(commanded(&harness, &egui::ViewportCommand::CancelClose));
    assert!(!closing(&harness));
    assert_eq!(asked_alerts(&host), 1);
}

#[test]
fn where_the_platform_shows_no_alert_quit_leaves_as_it_did() {
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    start_export(&mut harness);
    press_action(&mut harness, ActionId::QUIT);
    harness.step();
    assert!(closing(&harness));
    assert_eq!(asked_alerts(&host), 0);
}

#[test]
fn a_dialog_is_closed_before_the_quit_alert_rises() {
    let host = FakeHost::sheets();
    host.0.borrow_mut().native_alerts = true;
    let mut harness = dialogged(host.clone());
    harness.run();
    start_export(&mut harness);
    press_action(&mut harness, ActionId::SETTINGS);
    press_action(&mut harness, ActionId::QUIT);
    // The sheet closes as Cancel and Quit waits for it, the alert still not asked.
    assert!(host.0.borrow().closing);
    assert_eq!(asked_alerts(&host), 0);
    host.gone(None);
    harness.step();
    assert_eq!(asked_alerts(&host), 1);
    assert!(!closing(&harness));
}

#[test]
fn when_showing_the_quit_alert_fails_that_quit_leaves_and_the_next_asks_again() {
    let host = with_alerts();
    host.0.borrow_mut().alert_result = Some(dialog_host::Ask::Failed);
    let mut harness = dialogged(host.clone());
    harness.run();
    start_export(&mut harness);
    press_action(&mut harness, ActionId::QUIT);
    harness.step();
    assert!(closing(&harness));
    // The protection is not off for good.
    host.0.borrow_mut().alert_result = None;
    harness.step();
    press_action(&mut harness, ActionId::QUIT);
    assert_eq!(asked_alerts(&host), 1);
    assert!(!closing(&harness));
}

#[test]
fn ctrl_q_in_a_modal_settings_window_closes_it_then_quits() {
    // Settings as Windows shows it: a modal window, whose own window has no keymap.
    let host = FakeHost::on(OperatingSystem::Windows);
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::SETTINGS);
    let shown = host.0.borrow().shown;
    assert_eq!(shown.map(|s| s.form), Some(dialog_host::Form::Modal));
    // Ctrl+Q, which the window left alone, reaches the app's keymap through the host.
    let ctrl = Modifiers {
        ctrl: true,
        command: true,
        ..Modifiers::NONE
    };
    let unread = dialog_host::Unread {
        events: vec![egui::Event::Key {
            key: Key::Q,
            physical_key: Some(Key::Q),
            pressed: true,
            repeat: false,
            modifiers: ctrl,
        }],
        focus: actions::Focus::None,
        os: OperatingSystem::Windows,
    };
    host.0.borrow_mut().outputs = vec![dialog_host::Output::Keys(unread.clone())];
    harness.step();
    assert!(
        host.0.borrow().closing,
        "Quit closes Settings as its Cancel"
    );
    assert!(!closing(&harness), "and leaves only once it has gone");
    host.gone(None);
    harness.step();
    assert!(closing(&harness));
    // A key no action takes there does nothing: with Settings modal, Ctrl+O rests.
    let host = FakeHost::on(OperatingSystem::Windows);
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::SETTINGS);
    let open = dialog_host::Unread {
        events: vec![egui::Event::Key {
            key: Key::O,
            physical_key: Some(Key::O),
            pressed: true,
            repeat: false,
            modifiers: ctrl,
        }],
        ..unread
    };
    host.0.borrow_mut().outputs = vec![dialog_host::Output::Keys(open)];
    harness.step();
    assert!(!host.0.borrow().closing && !closing(&harness));
    let asked = &harness.state().shell.asked;
    let open = asked.iter().any(|ask| matches!(ask, Ask::Open));
    assert!(!open, "no open dialog over a modal one");
}

/// Settings' Restart now runs the `restart` action through the app's own quit path:
/// Settings closed as its Cancel, the app leaving once it has gone, and only as it has
/// ended the relaunch handed to `launch::run`, with this run's flags and what is open,
/// never started here. With a job running the quit alert asks; a no keeps the app, and the
/// restart is asked no more, so a later Quit only quits.
#[test]
fn restart_now_quits_as_quit_does_and_then_hands_main_the_relaunch() {
    let host = FakeHost::on(OperatingSystem::Windows);
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::SETTINGS);
    host.0.borrow_mut().outputs = vec![dialog_host::Output::Restart];
    harness.step();
    assert!(host.0.borrow().closing, "Settings closed as its Cancel");
    assert!(
        !closing(&harness),
        "and the app leaves only once it has gone"
    );
    host.gone(None);
    harness.step();
    assert!(closing(&harness));
    let taken = |harness: &Harness<'_, Dialogged>| {
        let relaunch = harness.state().relaunch.lock().expect("slot").take();
        relaunch.map(|relaunch| relaunch.arguments)
    };
    assert_eq!(taken(&harness), None, "nothing before the app has ended");
    // As `on_exit`, with a photo open alone, the graphics settings as they started.
    let folder = crate::testing::settings::Folder::new("restart-photo");
    let photo = folder.0.join("IMG_1.CR3");
    std::fs::write(&photo, b"").expect("a raw");
    let open = restart::Open::Photos(vec![photo.clone()]);
    harness.state_mut().restart.ended(open, false);
    let expected: Vec<OsString> = vec![
        "-d".into(),
        "gpu".into(),
        "--safe-mode".into(),
        photo.into(),
    ];
    assert_eq!(taken(&harness), Some(expected));

    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    start_export(&mut harness);
    press_action(&mut harness, ActionId::RESTART);
    assert_eq!(asked_alerts(&host), 1);
    answer_alert(&host, dialog_host::Answer::Pressed(1));
    harness.step();
    assert!(!closing(&harness));
    harness
        .state_mut()
        .restart
        .ended(restart::Open::Nothing, false);
    assert_eq!(taken(&harness), None);
}

#[test]
fn quit_closes_a_dialog_first_and_leaves_once_it_has_gone() {
    let mut harness = dialogged(FakeHost::default());
    harness.run();
    // With no dialog, Quit leaves at once.
    press_action(&mut harness, ActionId::QUIT);
    assert!(closing(&harness));

    // A sheet stays until AppKit has animated it away, the host reporting it shown.
    let host = FakeHost::sheets();
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::SETTINGS);
    assert!(host.0.borrow().shown.is_some_and(|s| s.modal()));
    press_action(&mut harness, ActionId::QUIT);
    assert!(
        host.0.borrow().closing,
        "Quit closes the dialog as its Cancel"
    );
    assert!(!closing(&harness), "and leaves only once it has gone");
    harness.step();
    assert!(!closing(&harness));
    host.gone(None);
    harness.step();
    assert!(closing(&harness));
}

#[test]
fn a_dialog_that_closes_gives_the_focus_back_to_the_control_that_had_it() {
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    // The Toolbar's Import… had the focus as the dialog was asked for, and lost it.
    (harness.get_by_role_and_label(Role::Button, "Import…")).focus();
    harness.run();
    let button = harness
        .ctx
        .memory(|m| m.focused())
        .expect("Import… focused");
    harness.ctx.memory_mut(|m| m.surrender_focus(button));
    harness.run();
    assert!(!harness.ctx.memory(|m| m.has_focus(button)));
    // The host read the button's focus as the dialog was asked for.
    host.gone(Some(button));
    harness.run();
    assert!(harness.ctx.memory(|m| m.has_focus(button)));
}

#[test]
fn quit_waits_for_the_open_dialog_to_answer() {
    let mut held = false;
    // Nothing asking: Quit runs, and holds nothing.
    assert!(hold_for_panel(ActionId::QUIT, false, &mut held));
    assert!(!held);
    // The open panel up: Quit is held for its answer, and every other action runs.
    assert!(!hold_for_panel(ActionId::QUIT, true, &mut held));
    assert!(held);
    assert!(hold_for_panel(ActionId::SETTINGS, true, &mut held));
}

#[test]
fn the_open_dialog_a_sheet_and_a_focused_window_each_rest_their_actions() {
    let ctx = egui::Context::default();
    let shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Mac);
    let state = shell.state(&ctx, true, true);
    let rests = |state: State, id| !registry().action(id).expect("declared").enabled(&state);
    let window = |focused| dialog_host::Shown {
        form: dialog_host::Form::Modeless,
        focused,
    };
    let sheet = dialog_host::Shown {
        form: dialog_host::Form::Sheet,
        focused: true,
    };
    // Nothing open: all can run.
    let none = with_dialogs(state, false, None);
    assert_eq!(none, state);
    // The open dialog asking, and a sheet: modal, so nothing opens a second dialog,
    // Settings under the open panel included.
    for modal in [
        with_dialogs(state, true, None),
        with_dialogs(state, false, Some(sheet)),
    ] {
        assert!(modal.modal);
        for id in [ActionId::SETTINGS, ActionId::OPEN, ActionId::ABOUT] {
            assert!(rests(modal, id), "{id:?}");
        }
    }
    // A sheet takes the keys from the main window too; the open dialog takes its own.
    // Close Window rests under a sheet, as AppKit's does.
    let sheeted = with_dialogs(state, false, Some(sheet));
    assert!(sheeted.dialog && !sheeted.dialog_window);
    assert!(rests(sheeted, ActionId::CLOSE_WINDOW));
    assert!(!with_dialogs(state, true, None).dialog);
    // Settings' window, focused: the view's keys and the main window's items rest, and
    // Settings comes to the front; unfocused, the main window has everything back.
    let focused = with_dialogs(state, false, Some(window(true)));
    assert!(focused.dialog && focused.dialog_window && !focused.modal);
    assert!(rests(focused, ActionId::FULL_SCREEN));
    assert!(!rests(focused, ActionId::SETTINGS));
    assert_eq!(with_dialogs(state, false, Some(window(false))), state);
    // About is modal over the window, as the shell reports it, and so is Settings in its
    // modal window on Windows and Linux, as the host reports it.
    let mut shell = shell;
    shell.about.open(&ctx);
    assert!(shell.state(&ctx, true, true).modal);
    let modal = dialog_host::Shown {
        form: dialog_host::Form::Modal,
        focused: true,
    };
    let state = with_dialogs(state, false, Some(modal));
    assert!(state.modal && state.dialog);
    for id in [ActionId::SETTINGS, ActionId::OPEN, ActionId::ABOUT] {
        assert!(rests(state, id), "{id:?}");
    }
    // A modal window of its own with the focus, a task window's, is a dialog's own
    // window, which Close Window closes; a sheet's never is, as AppKit rests it.
    assert!(state.dialog_window);
    assert!(!rests(state, ActionId::CLOSE_WINDOW));
}

/// Three photos selected, the open one among them.
const THREE: [&str; 3] = [OPEN_PHOTO, "/photos/b.ARW", "/photos/c.ARW"];

/// A bench whose platform shows alerts, [`THREE`] selected and the Metadata tool's Title
/// typed in with no press to end it: a draft on several photos, nothing sent yet.
fn title_typed_on_three(host: FakeHost) -> Harness<'static, Bench> {
    let restart = |slot| restart::Restart::new(Vec::new(), false, slot);
    let size = egui::vec2(1200.0, 1200.0);
    let os = OperatingSystem::Nix;
    let mut harness = bench_on(os, &Settings::default(), size, 1.0, host, restart);
    tell_empty_metadata(&harness);
    let through = harness.state().record.count();
    harness
        .state()
        .queue(Event::Selection(apertrust_engine::session::Selection {
            photos: THREE.iter().map(PathBuf::from).collect(),
            active: Some(PathBuf::from(OPEN_PHOTO)),
            previous: false,
            through,
        }));
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.reveal(metadata::ID, &ctx);
    harness.run();
    type_title(&mut harness, "Morning market");
    harness.state_mut().forget_sent();
    harness
}

/// The number of the draft's `SetMetadata` on [`THREE`], sent as Quit began.
fn draft_number(harness: &Harness<'_, Bench>) -> u64 {
    let sent = harness.state().record.sent();
    let at = sent.iter().position(|command| {
        matches!(command, Command::SetMetadata { photos, .. } if photos.len() == THREE.len())
    });
    let at = at.expect("the draft is sent as Quit begins");
    at as u64 + 1
}

/// The session adds the draft's batch, numbered `number`, as `job`, and reports the open
/// photo's write through it.
fn draft_added(harness: &Harness<'_, Bench>, job: apertrust_engine::jobs::JobId, number: u64) {
    use apertrust_engine::jobs::{JobEvent, Message, Progress, Queue};
    harness.state().queue(Event::Job {
        event: JobEvent::Added {
            job,
            kind: "set-metadata",
            queue: Some(Queue::UserForeground),
            title: Message::new("job-set-metadata"),
            cancellable: true,
            destination: None,
            detail: None,
            progress: Progress::default(),
            retries: None,
            quiet: true,
        },
        command: Some(number),
    });
    harness.state().saved(number);
}

/// A job's end, finished.
fn finished(job: apertrust_engine::jobs::JobId) -> Event {
    crate::testing::jobs::ended(job, apertrust_engine::jobs::State::Finished, None)
}

/// A Metadata draft on several photos, sent as Quit begins: Quit waits for the open
/// photo's write and then for the draft's batch, asking nothing and stopping nothing, and
/// leaves once it has ended.
#[test]
fn quit_waits_for_a_draft_s_batch_on_several_photos_without_asking_or_stopping_it() {
    let host = with_alerts();
    let mut harness = title_typed_on_three(host.clone());
    press_action(&mut harness, ActionId::QUIT);
    assert!(!closing(&harness));
    let job = crate::testing::jobs::ids(1)[0];
    draft_added(&harness, job, draft_number(&harness));
    harness.step();
    harness.step();
    assert_eq!(asked_alerts(&host), 0);
    assert!(stopped(harness.state()).is_empty());
    assert!(!closing(&harness), "the draft's batch still runs");
    harness.state().queue(finished(job));
    harness.step();
    assert!(closing(&harness));
    assert_eq!(asked_alerts(&host), 0);
}

/// A Metadata draft on several photos sent as Quit begins, an export running beside it:
/// the alert asks about the export alone, and its Quit stops the export but never the
/// draft's batch, which the app waits for before it leaves.
#[test]
fn the_quit_alert_asks_about_other_jobs_and_its_quit_stops_them_but_not_a_draft_s_batch() {
    let host = with_alerts();
    let mut harness = title_typed_on_three(host.clone());
    let numbers = crate::testing::jobs::ids(2);
    let (export, draft) = (numbers[0], numbers[1]);
    let added =
        crate::testing::jobs::added(export, apertrust_engine::jobs::Queue::UserExport, None);
    harness.state().queue(added);
    press_action(&mut harness, ActionId::QUIT);
    draft_added(&harness, draft, draft_number(&harness));
    harness.step();
    assert_eq!(asked_alerts(&host), 1);
    let message = host.0.borrow().alerts[0].message.clone();
    assert!(message.starts_with("The running jobs stop"), "{message}");
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(stopped(harness.state()), [export]);
    end_export(&mut harness, export);
    harness.step();
    assert!(!closing(&harness), "the draft's batch still runs");
    harness.state().queue(finished(draft));
    harness.step();
    assert!(closing(&harness));
    assert_eq!(asked_alerts(&host), 1);
}

/// A Metadata draft on several photos, sent as the window's close button is pressed: the
/// close is held while its batch runs, asking nothing and stopping nothing, and the window
/// closes once it has ended.
#[test]
fn the_close_button_holds_for_a_draft_s_batch_on_several_photos_without_asking() {
    let host = with_alerts();
    let mut harness = title_typed_on_three(host.clone());
    press_close_button(&mut harness);
    harness.step();
    let job = crate::testing::jobs::ids(1)[0];
    draft_added(&harness, job, draft_number(&harness));
    harness.step();
    harness.step();
    assert_eq!(asked_alerts(&host), 0);
    assert!(stopped(harness.state()).is_empty());
    assert!(!closing(&harness), "the draft's batch still runs");
    harness.state().queue(finished(job));
    harness.step();
    assert!(closing(&harness));
    assert_eq!(asked_alerts(&host), 0);
}
