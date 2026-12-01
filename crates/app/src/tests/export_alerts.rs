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

//! Export's questions: the overwrite alert, Discard History's and Export Again.

use super::*;
use crate::testing::actions::registry;

/// The export held for the overwrite question, as the app holds it as it asks.
fn hold_export(d: &mut Dialogged) {
    let command = export_command(d);
    d.again.hold(command);
}

/// As `App::export`, for what the Export tool asked: nothing while quitting, else the
/// export sent, or held while the overwrite question is asked, as Export Again's, as
/// the settings the shell holds say.
fn export_tool(d: &mut Dialogged, ctx: &egui::Context, asked: export::Asked) {
    if !asked.pressed || d.quit.quitting() || d.quit_held {
        return;
    }
    match export::press(&d.shell.kept_export) {
        export::Press::Start => {
            let command = export_command(d);
            send_job(d, command);
        }
        export::Press::Confirm => ask_export(d, ctx, true),
    }
}

#[test]
fn the_overwrite_question_sends_the_export_on_a_yes_and_leaves_the_tool_on_a_no() {
    let ask = |harness: &mut Harness<'_, Dialogged>| {
        let ctx = harness.ctx.clone();
        let request = alerts::overwrite_request(&ctx, false);
        let state = harness.state_mut();
        hold_export(state);
        let asked = state.alerts.ask(
            &mut state.dialogs,
            alerts::Purpose::Overwrite,
            &request,
            &ctx,
        );
        assert_eq!(asked, dialog_host::Ask::Shown);
        assert_eq!(state.alerts.pending(), Some(alerts::Purpose::Overwrite));
    };
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    ask(&mut harness);
    let request = host.0.borrow().alerts[0].clone();
    assert_eq!(request.title, "Export in overwrite mode?");
    assert_eq!(request.buttons[0].label, "Overwrite");
    // Until it is answered nothing is sent.
    harness.step();
    assert_eq!(harness.state().exported, 0);
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(harness.state().exported, 1);
    let sent = harness.state().sent.clone();
    assert_eq!(sent, [export_command(harness.state())], "the held export");
    // Nothing closes with the export: the tool is no dialog.
    assert!(!host.0.borrow().closing);
    assert!(harness.state().alerts.pending().is_none());

    for answer in [
        dialog_host::Answer::Pressed(1),
        dialog_host::Answer::Dismissed,
    ] {
        let host = with_alerts();
        let mut harness = dialogged(host.clone());
        harness.run();
        ask(&mut harness);
        answer_alert(&host, answer);
        harness.step();
        assert_eq!(harness.state().exported, 0, "{answer:?}");
        assert!(harness.state().sent.is_empty(), "{answer:?}");
        assert!(!host.0.borrow().closing, "{answer:?}");
        assert!(harness.state().alerts.pending().is_none());
    }
}

/// Edit › Discard History… asks first: a yes sends it, a no or a dismissal sends
/// nothing; a yes with Don't ask again ticked sends it and turns the question off, kept
/// in the settings, so the next one is sent at once (`history.ask_before_discard`).
#[test]
fn discard_history_asks_first_and_don_t_ask_again_sends_it_from_then_on() {
    let discards = |harness: &Harness<'_, Dialogged>| {
        (harness.state().sent.iter())
            .filter(|command| **command == Command::DiscardHistory)
            .count()
    };
    for (answer, sent) in [
        (dialog_host::Answer::Pressed(1), 0),
        (dialog_host::Answer::Dismissed, 0),
        (dialog_host::Answer::Ticked(1), 0),
        (dialog_host::Answer::Pressed(0), 1),
    ] {
        let host = with_alerts();
        let mut harness = dialogged(host.clone());
        harness.run();
        press_action(&mut harness, ActionId::DISCARD_HISTORY);
        let request = host.0.borrow().alerts[0].clone();
        assert_eq!(request.title, "Discard this photo’s history?");
        assert_eq!(discards(&harness), 0, "nothing until it is answered");
        answer_alert(&host, answer);
        harness.step();
        assert_eq!(discards(&harness), sent, "{answer:?}");
        assert!(harness.state().shell.discard.asks(), "{answer:?}");
    }
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::DISCARD_HISTORY);
    answer_alert(&host, dialog_host::Answer::Ticked(0));
    harness.step();
    assert_eq!(discards(&harness), 1);
    assert!(!harness.state().shell.discard.asks());
    let ctx = harness.ctx.clone();
    assert!(!harness.state().shell.to_settings(&ctx).ask_before_discard);
    press_action(&mut harness, ActionId::DISCARD_HISTORY);
    assert_eq!(discards(&harness), 2);
    assert_eq!(host.0.borrow().alerts.len(), 1, "asked once");
}

/// A yes reaches only the photo it was asked for: another opened, or none, before the
/// answer drops it; the same photo whose history became unreadable meanwhile is asked
/// again, in the words that say what goes.
#[test]
fn a_yes_to_discard_history_reaches_only_the_photo_it_was_asked_for() {
    let discards = |harness: &Harness<'_, Dialogged>| {
        (harness.state().sent.iter())
            .filter(|command| **command == Command::DiscardHistory)
            .count()
    };
    let replaced = alerts::Discarding {
        open: 2,
        unreadable: false,
    };
    for now in [Some(replaced), None] {
        let host = with_alerts();
        let mut harness = dialogged(host.clone());
        harness.run();
        press_action(&mut harness, ActionId::DISCARD_HISTORY);
        harness.state_mut().photo = now;
        answer_alert(&host, dialog_host::Answer::Pressed(0));
        harness.step();
        assert_eq!(discards(&harness), 0, "{now:?}");
        assert_eq!(host.0.borrow().alerts.len(), 1, "{now:?}");
    }
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::DISCARD_HISTORY);
    harness.state_mut().photo = Some(alerts::Discarding {
        open: 1,
        unreadable: true,
    });
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(discards(&harness), 0);
    let again = host.0.borrow().alerts[1].clone();
    assert!(again.message.contains("a.apxmp"), "{}", again.message);
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(discards(&harness), 1);
}

/// A change of Export's setting row goes to the tool and the shell's settings, which
/// the store keeps, through no command; one `--conf` gives for the run is refused, the
/// tool and its export keeping the store's value; and a change to Overwrite in the
/// frame Export is pressed in asks first, as the app decides from the settings once the
/// frame's changes are in (decision 93).
#[test]
fn a_utility_s_setting_reaches_it_and_the_shell_and_an_overwrite_then_asks_first() {
    use apertrust_export::settings::OnConflict;
    let mut tool = export::Export::new(export::Values::default());
    let mut shell = export::Values::default();
    let none = |_: &str| false;
    let overwrite = ControlValue::Choice(1);
    let key = "export.disk.on_conflict";
    utility_setting(export::ID, key, &overwrite, &mut tool, &mut shell, none);
    assert_eq!(tool.values().on_conflict, OnConflict::Overwrite);
    assert_eq!(shell, *tool.values());
    // The press of that frame, decided after its changes: the question first.
    assert_eq!(export::press(&shell), export::Press::Confirm);
    assert_eq!(
        export::press(&export::Values::default()),
        export::Press::Start
    );
    // A key `--conf` gives is kept as the store has it.
    let quality = ControlValue::Number(65.0);
    let given = |key: &str| key == "export.jpeg.quality";
    let key = "export.jpeg.quality";
    utility_setting(export::ID, key, &quality, &mut tool, &mut shell, given);
    assert_eq!((tool.values().jpeg_quality, shell.jpeg_quality), (95, 95));
    utility_setting(export::ID, key, &quality, &mut tool, &mut shell, none);
    assert_eq!((tool.values().jpeg_quality, shell.jpeg_quality), (65, 65));
}

#[test]
fn export_again_exports_the_settings_as_last_kept_at_once_where_it_asks_nothing() {
    use crate::testing::export_again::PHOTO;
    use apertrust_export::settings::OnConflict;
    // Only Overwrite asks (darktable's rule): the others export at once, a file there
    // or not, and no dialog opens.
    for conflict in [
        OnConflict::CreateUniqueFilename,
        OnConflict::OverwriteIfChanged,
        OnConflict::Skip,
    ] {
        let host = with_alerts();
        let mut harness = dialogged(host.clone());
        harness.run();
        let values = kept(&mut harness, conflict);
        press_action(&mut harness, ActionId::EXPORT_AGAIN);
        let sent = harness.state().sent.clone();
        let [
            Command::Export {
                photos, settings, ..
            },
        ] = &sent[..]
        else {
            panic!("the export, with no preview first: {sent:?}");
        };
        assert_eq!(photos, &[PathBuf::from(PHOTO)], "{conflict:?}");
        assert_eq!(settings, &values.settings(), "{conflict:?}");
        assert!(host.0.borrow().alerts.is_empty(), "{conflict:?}");
        assert!(harness.state().alerts.pending().is_none());
    }
}

/// The tool's Export with a file to replace, as `App::export` takes it.
fn export_replacing(harness: &mut Harness<'_, Dialogged>) {
    let ctx = harness.ctx.clone();
    hold_export(harness.state_mut());
    ask_overwrite(harness.state_mut(), &ctx);
    harness.step();
}

#[test]
fn a_yes_with_dont_ask_again_ticked_turns_the_question_off_and_nothing_is_asked_after() {
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    assert!(harness.state().shell.overwrite.asks());
    export_replacing(&mut harness);
    assert_eq!(asked_alerts(&host), 1);
    let request = host.0.borrow().alerts[0].clone();
    assert_eq!(request.suppression.as_deref(), Some("Don’t ask again"));
    answer_alert(&host, dialog_host::Answer::Ticked(0));
    harness.step();
    // The export went, and the setting is off where the shell hands it to settings.
    assert_eq!(harness.state().exported, 1);
    assert_eq!(harness.state().sent.len(), 1, "the held export was sent");
    assert!(!harness.state().shell.overwrite.asks());
    let ctx = harness.ctx.clone();
    assert!(!harness.state().shell.to_settings(&ctx).ask_before_overwrite);
    // The next Export with a file to replace goes ahead without a question.
    export_replacing(&mut harness);
    assert_eq!(asked_alerts(&host), 1, "no second question");
    assert_eq!(harness.state().exported, 2);
    assert_eq!(
        harness.state().sent.len(),
        2,
        "sent at once, with no question"
    );
    assert!(harness.state().alerts.pending().is_none());
    assert!(!host.0.borrow().closing);
}

#[test]
fn a_yes_without_the_box_ticked_asks_again_next_time_and_so_does_a_ticked_no() {
    for answer in [
        dialog_host::Answer::Pressed(0),
        dialog_host::Answer::Ticked(1),
        dialog_host::Answer::Dismissed,
    ] {
        let host = with_alerts();
        let mut harness = dialogged(host.clone());
        harness.run();
        export_replacing(&mut harness);
        answer_alert(&host, answer);
        harness.step();
        assert!(harness.state().shell.overwrite.asks(), "{answer:?}");
        let ctx = harness.ctx.clone();
        assert!(harness.state().shell.to_settings(&ctx).ask_before_overwrite);
        export_replacing(&mut harness);
        // Only the yes exported; the second time asks too, and exports nothing yet.
        let exported = usize::from(answer == dialog_host::Answer::Pressed(0));
        assert_eq!(harness.state().exported, exported, "{answer:?}");
        assert_eq!(harness.state().sent.len(), exported, "{answer:?}");
        assert_eq!(asked_alerts(&host), 2, "{answer:?}");
    }
}

#[test]
fn a_setting_conf_holds_stays_as_it_is_whatever_the_alert_is_answered() {
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    harness.state_mut().shell.overwrite = alerts::Question::overwrite(true, true);
    export_replacing(&mut harness);
    // The alert shows no box, since ticking it would do nothing.
    assert_eq!(host.0.borrow().alerts[0].suppression, None);
    answer_alert(&host, dialog_host::Answer::Ticked(0));
    harness.step();
    // The export went, and the question stays on: the store would refuse the write.
    assert_eq!(harness.state().exported, 1);
    assert_eq!(harness.state().sent.len(), 1);
    assert!(harness.state().shell.overwrite.asks());
    export_replacing(&mut harness);
    assert_eq!(asked_alerts(&host), 2);
}

#[test]
fn export_again_in_overwrite_mode_asks_whether_or_not_a_file_is_there_and_exports_only_on_a_yes() {
    use apertrust_export::settings::OnConflict;
    for (answer, exports) in [
        (dialog_host::Answer::Pressed(0), 1),
        (dialog_host::Answer::Pressed(1), 0),
        (dialog_host::Answer::Dismissed, 0),
    ] {
        let host = with_alerts();
        let mut harness = dialogged(host.clone());
        harness.run();
        kept(&mut harness, OnConflict::Overwrite);
        press_action(&mut harness, ActionId::EXPORT_AGAIN);
        // The question the tool's Export asks, with no preview to decide it, and
        // nothing sent while it is up.
        let asked = host.0.borrow().alerts.clone();
        let ctx = harness.ctx.clone();
        assert_eq!(
            asked,
            [alerts::overwrite_request(&ctx, false)],
            "{answer:?}"
        );
        assert!(harness.state().sent.is_empty(), "{answer:?}");
        answer_alert(&host, answer);
        harness.step();
        assert_eq!(harness.state().sent.len(), exports, "{answer:?}");
        // No dialog was open, so none is closed.
        assert!(!host.0.borrow().closing, "{answer:?}");
        assert!(harness.state().alerts.pending().is_none());
        // Answered either way, it is not asked about again.
        assert_eq!(harness.state_mut().again.confirmed(), None);
    }
}

#[test]
fn export_again_follows_the_setting_and_a_ticked_yes_turns_it_off_there_too() {
    use apertrust_export::settings::OnConflict;
    // Off already: Overwrite exports at once, with no alert.
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    harness.state_mut().shell.overwrite = alerts::Question::overwrite(false, false);
    kept(&mut harness, OnConflict::Overwrite);
    press_action(&mut harness, ActionId::EXPORT_AGAIN);
    assert_eq!(asked_alerts(&host), 0);
    assert!(harness.state().alerts.pending().is_none());
    assert_eq!(harness.state().sent.len(), 1);
    // On: it asks, and a yes with the box ticked exports and turns the question off for
    // the Export Again after.
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    kept(&mut harness, OnConflict::Overwrite);
    press_action(&mut harness, ActionId::EXPORT_AGAIN);
    assert_eq!(asked_alerts(&host), 1);
    assert!(harness.state().sent.is_empty());
    answer_alert(&host, dialog_host::Answer::Ticked(0));
    harness.step();
    assert_eq!(harness.state().sent.len(), 1);
    assert!(!harness.state().shell.overwrite.asks());
    press_action(&mut harness, ActionId::EXPORT_AGAIN);
    assert_eq!(asked_alerts(&host), 1, "no second question");
    assert_eq!(harness.state().sent.len(), 2);
}

#[test]
fn export_again_sends_nothing_while_the_quit_alert_is_up_or_said_yes() {
    use apertrust_export::settings::OnConflict;
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    kept(&mut harness, OnConflict::CreateUniqueFilename);
    // An export of the user's runs, so Quit asks.
    start_export(&mut harness);
    press_action(&mut harness, ActionId::QUIT);
    assert_eq!(
        harness.state().alerts.pending(),
        Some(alerts::Purpose::Quit)
    );
    // The alert is up: the action rests.
    press_action(&mut harness, ActionId::EXPORT_AGAIN);
    assert!(harness.state().sent.is_empty());
    // After a yes the app waits for the jobs it counted, and starts none.
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    press_action(&mut harness, ActionId::EXPORT_AGAIN);
    assert!(harness.state().sent.is_empty());
}

#[test]
fn export_again_rests_with_no_photo_and_under_a_sheet_or_an_alert() {
    let host = FakeHost::sheets();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    let again = registry().action(ActionId::EXPORT_AGAIN).expect("declared");
    let state = harness.state().shell.state(&ctx, true, false);
    assert!(again.enabled(&state));
    assert!(!again.enabled(&harness.state().shell.state(&ctx, false, false)));
    // An alert is up.
    let asking = with_dialogs(state, true, None);
    assert!(!again.enabled(&asking));
    // A sheet is up: pressing it does nothing.
    press_action(&mut harness, ActionId::SETTINGS);
    assert!(host.0.borrow().shown.is_some());
    press_action(&mut harness, ActionId::EXPORT_AGAIN);
    assert!(harness.state().sent.is_empty());
}

#[test]
fn a_held_export_of_a_photo_that_turned_view_only_during_the_question_is_dropped_on_a_yes() {
    // The last two turn view-only; the first is the control, a photo still live.
    for (tool, turns) in [(false, false), (false, true), (true, true)] {
        let host = with_alerts();
        let mut harness = dialogged(host.clone());
        harness.run();
        let ctx = harness.ctx.clone();
        let command = export_command(harness.state());
        if tool {
            harness.state_mut().again.hold_for_tool(command);
        } else {
            harness.state_mut().again.hold(command);
        }
        ask_overwrite(harness.state_mut(), &ctx);
        harness.step();
        assert_eq!(asked_alerts(&host), 1, "tool {tool}");
        // The photo turns view-only while the question is open; a yes sends nothing,
        // notes nothing and leaves nothing held.
        harness.state_mut().view_only = turns;
        answer_alert(&host, dialog_host::Answer::Pressed(0));
        harness.step();
        let state = harness.state_mut();
        let sent = usize::from(!turns);
        assert_eq!(state.sent.len(), sent, "tool {tool} {turns}");
        assert_eq!(state.exported, sent, "tool {tool} {turns}");
        assert!(
            state.again.confirmed_by().is_none(),
            "tool {tool}: still held"
        );
    }
}

#[test]
fn export_again_sends_nothing_for_a_photo_open_for_viewing_only_and_its_item_rests() {
    let host = FakeHost::sheets();
    let mut harness = dialogged(host);
    harness.run();
    let ctx = harness.ctx.clone();
    let again = registry().action(ActionId::EXPORT_AGAIN).expect("declared");
    // The menu's item rests where the app says the photo cannot be exported.
    let state = harness.state().shell.state(&ctx, true, false);
    assert!(again.enabled(&state));
    assert!(!again.enabled(&State {
        exportable: false,
        ..state
    }));
    // And a press that gets through anyway sends nothing.
    harness.state_mut().view_only = true;
    export_again(harness.state_mut(), &ctx);
    assert!(harness.state().sent.is_empty());
    assert!(harness.state_mut().again.confirmed_by().is_none());
}

#[test]
fn an_alert_is_not_asked_where_the_platform_shows_none() {
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    let request = alerts::overwrite_request(&ctx, false);
    let state = harness.state_mut();
    let asked = state.alerts.ask(
        &mut state.dialogs,
        alerts::Purpose::Overwrite,
        &request,
        &ctx,
    );
    assert_eq!(asked, dialog_host::Ask::NoAlerts);
    assert!(state.alerts.pending().is_none());
}

#[test]
fn a_second_alert_is_refused_as_busy_and_asks_nothing() {
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    let request = alerts::overwrite_request(&ctx, false);
    let state = harness.state_mut();
    let purpose = alerts::Purpose::Overwrite;
    assert_eq!(
        state
            .alerts
            .ask(&mut state.dialogs, purpose, &request, &ctx),
        dialog_host::Ask::Shown
    );
    assert_eq!(
        state
            .alerts
            .ask(&mut state.dialogs, alerts::Purpose::Quit, &request, &ctx),
        dialog_host::Ask::Busy
    );
    // The first is still the one up, and the host was asked once.
    assert_eq!(state.alerts.pending(), Some(purpose));
    assert_eq!(asked_alerts(&host), 1);
}

#[test]
fn an_export_sent_and_not_yet_added_is_asked_about_when_quitting() {
    // Cmd+Q right after Export, before the session has added the job.
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    harness.state_mut().jobs.starting(7);
    press_action(&mut harness, ActionId::QUIT);
    assert!(!closing(&harness));
    assert_eq!(asked_alerts(&host), 1);
    // It cannot be stopped before it has a number: the message says the app waits.
    let message = host.0.borrow().alerts[0].message.clone();
    assert!(message.starts_with("Apertrust quits once"), "{message}");
    // A yes stops nothing yet and the app stays; once the job is added it is stoppable,
    // and once it has ended the app leaves.
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert!(harness.state().stopped.is_empty());
    assert!(!closing(&harness));
    let job = crate::testing::jobs::ids(1)[0];
    let queue = apertrust_engine::jobs::Queue::UserExport;
    let added = crate::testing::jobs::added(job, queue, Some(7));
    harness.state_mut().jobs.apply(&added);
    end_export(&mut harness, job);
    harness.step();
    assert!(closing(&harness));
}

/// The Export tool's overwrite question holds the export of the photo open when it was
/// asked: a yes after another photo opened sends that photo's, never the new one's, and a
/// no sends nothing.
#[test]
fn the_export_tool_s_yes_exports_the_photo_that_was_open_when_it_asked() {
    let confirm = export::Asked {
        pressed: true,
        ..export::Asked::default()
    };
    for (answer, sent) in [
        (dialog_host::Answer::Pressed(0), 1),
        (dialog_host::Answer::Pressed(1), 0),
    ] {
        let host = with_alerts();
        let mut harness = dialogged(host.clone());
        harness.run();
        let ctx = harness.ctx.clone();
        let values = kept(
            &mut harness,
            apertrust_export::settings::OnConflict::Overwrite,
        );
        let first = PathBuf::from("/Users/anna/Pictures/IMG_2041.ARW");
        harness.state_mut().open = first.clone();
        export_tool(harness.state_mut(), &ctx, confirm.clone());
        assert_eq!(asked_alerts(&host), 1);
        // A click in the Browser opens another photo while the question waits.
        harness.state_mut().open = PathBuf::from("/Users/anna/Pictures/IMG_9999.ARW");
        answer_alert(&host, answer);
        harness.step();
        let state = harness.state();
        assert_eq!(state.sent.len(), sent, "{answer:?}");
        if let Some(Command::Export {
            photos, settings, ..
        }) = state.sent.first()
        {
            assert_eq!(photos, &[first]);
            assert_eq!(settings, &values.settings());
        }
    }
}

/// The Export tool says it started when its held export is sent on a yes, so a second
/// press is ignored from then; a no, or Export Again, notes no start.
#[test]
fn the_export_tool_notes_its_start_when_a_yes_sends_its_export() {
    let confirm = export::Asked {
        pressed: true,
        ..export::Asked::default()
    };
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    kept(
        &mut harness,
        apertrust_export::settings::OnConflict::Overwrite,
    );
    export_tool(harness.state_mut(), &ctx, confirm.clone());
    assert_eq!(asked_alerts(&host), 1);
    // Asked, not yet answered: nothing started, so nothing is guarded.
    assert!(!harness.state().export.too_soon(NOW + 0.1));
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(harness.state().sent.len(), 1);
    assert!(harness.state().export.too_soon(NOW + 0.1));
    assert!(!harness.state().export.too_soon(NOW + 0.6));

    // A no sends nothing and notes nothing.
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    kept(
        &mut harness,
        apertrust_export::settings::OnConflict::Overwrite,
    );
    export_tool(harness.state_mut(), &ctx, confirm);
    answer_alert(&host, dialog_host::Answer::Pressed(1));
    harness.step();
    assert!(harness.state().sent.is_empty());
    assert!(!harness.state().export.too_soon(NOW + 0.1));

    // Export Again's yes is no press of the tool's button.
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    kept(
        &mut harness,
        apertrust_export::settings::OnConflict::Overwrite,
    );
    export_again(harness.state_mut(), &ctx);
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(harness.state().sent.len(), 1);
    assert!(!harness.state().export.too_soon(NOW + 0.1));
}

/// The Export tool's Export, like Export Again, sends nothing and asks nothing while the
/// app is quitting, after a yes to the quit alert or while Quit waits for the overwrite
/// question, whether it would export at once or ask first, On conflict at Overwrite;
/// before that it exports.
#[test]
fn the_export_tool_exports_nothing_and_asks_nothing_while_the_app_is_quitting() {
    let pressed = export::Asked {
        pressed: true,
        ..export::Asked::default()
    };
    // The same press with the settings an export asks about first.
    let confirm = |d: &mut Dialogged, ctx: &egui::Context| {
        d.shell.kept_export.on_conflict = apertrust_export::settings::OnConflict::Overwrite;
        assert_eq!(export::press(&d.shell.kept_export), export::Press::Confirm);
        export_tool(d, ctx, pressed.clone());
    };
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    export_tool(harness.state_mut(), &ctx, pressed.clone());
    assert_eq!(harness.state().exported, 1, "an export runs as usual");
    assert_eq!(harness.state().sent.len(), 1);
    // The quit alert's yes: the app waits for the jobs, and starts none.
    press_action(&mut harness, ActionId::QUIT);
    assert_eq!(asked_alerts(&host), 1);
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert!(harness.state().quit.quitting());
    export_tool(harness.state_mut(), &ctx, pressed.clone());
    confirm(harness.state_mut(), &ctx);
    assert_eq!(harness.state().exported, 1);
    assert_eq!(harness.state().sent.len(), 1);
    assert_eq!(asked_alerts(&host), 1, "no overwrite question either");

    // Quit waiting for the overwrite question's answer.
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let request = alerts::overwrite_request(&ctx, false);
    let state = harness.state_mut();
    let purpose = alerts::Purpose::Overwrite;
    hold_export(state);
    state
        .alerts
        .ask(&mut state.dialogs, purpose, &request, &ctx);
    press_action(&mut harness, ActionId::QUIT);
    assert!(harness.state().quit_held);
    export_tool(harness.state_mut(), &ctx, pressed.clone());
    confirm(harness.state_mut(), &ctx);
    assert_eq!(harness.state().exported, 0);
    assert!(harness.state().sent.is_empty());
    assert_eq!(asked_alerts(&host), 1);
}

#[test]
fn quit_pressed_under_the_overwrite_alert_asks_the_quit_question_once_the_export_is_sent() {
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    let request = alerts::overwrite_request(&ctx, false);
    let state = harness.state_mut();
    let purpose = alerts::Purpose::Overwrite;
    hold_export(state);
    state
        .alerts
        .ask(&mut state.dialogs, purpose, &request, &ctx);
    // Quit waits for the answer: no second alert, no leaving.
    press_action(&mut harness, ActionId::QUIT);
    assert_eq!(asked_alerts(&host), 1);
    assert!(!closing(&harness));
    // A yes sends the export, which has no job yet, and the held Quit asks about it.
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(harness.state().exported, 1);
    assert_eq!(harness.state().sent.len(), 1, "the held export was sent");
    assert_eq!(asked_alerts(&host), 2);
    assert_eq!(
        host.0.borrow().alerts[1].title,
        "Quit while a job is running?"
    );
    assert!(!closing(&harness));
    // A no to the overwrite question leaves the held Quit to leave, with nothing running.
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    let state = harness.state_mut();
    hold_export(state);
    state
        .alerts
        .ask(&mut state.dialogs, purpose, &request, &ctx);
    press_action(&mut harness, ActionId::QUIT);
    answer_alert(&host, dialog_host::Answer::Pressed(1));
    harness.step();
    assert_eq!(asked_alerts(&host), 1);
    assert!(harness.state().sent.is_empty(), "a no sends nothing");
    assert!(closing(&harness));
}
