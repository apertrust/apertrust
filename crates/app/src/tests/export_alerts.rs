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

//! Export's questions: the overwrite alert, Discard History's, Compress History's and
//! Export Again.

use super::*;
use crate::testing::actions::registry;
use apertrust_ui::alert;

/// The export held for the overwrite question, as the app holds it as it asks.
fn hold_export(d: &mut App) {
    let command = export_command(d);
    d.again.hold(command);
}

/// When the last frame ran, which the Export tool notes its start at.
fn now(harness: &Harness<'_, Dialogged>) -> f64 {
    harness.ctx.input(|i| i.time)
}

#[test]
fn the_overwrite_question_sends_the_export_on_a_yes_and_leaves_the_tool_on_a_no() {
    let ask = |harness: &mut Harness<'_, Dialogged>| {
        let ctx = harness.ctx.clone();
        let request = alerts::overwrite_request(&ctx, false);
        let state = &mut harness.state_mut().app;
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
    assert_eq!(exported(harness.state()), 0);
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(exported(harness.state()), 1);
    let sent = harness.state().commands();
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
        assert_eq!(exported(harness.state()), 0, "{answer:?}");
        assert!(harness.state().commands().is_empty(), "{answer:?}");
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
        (harness.state().commands().iter())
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
        (harness.state().commands().iter())
            .filter(|command| **command == Command::DiscardHistory)
            .count()
    };
    // Another photo opens, or the photo closes, before the answer.
    for another in [true, false] {
        let host = with_alerts();
        let mut harness = dialogged(host.clone());
        harness.run();
        press_action(&mut harness, ActionId::DISCARD_HISTORY);
        if another {
            let path = crate::testing::export_again::PHOTO;
            harness.state().open(Photo {
                open: 2,
                ..photo_at(path)
            });
        } else {
            harness.state_mut().close();
        }
        answer_alert(&host, dialog_host::Answer::Pressed(0));
        harness.step();
        assert_eq!(discards(&harness), 0, "another {another}");
        assert_eq!(host.0.borrow().alerts.len(), 1, "another {another}");
    }
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    press_action(&mut harness, ActionId::DISCARD_HISTORY);
    // Its history turns unreadable: the session reports it open for viewing only.
    let unreadable = ViewOnly {
        build: None,
        reason: Reason::Unreadable(apertrust_engine::sidecar::Problem::End {
            copy: "00000000".to_owned(),
            end: "00000000000000ff".to_owned(),
        }),
    };
    harness.state().open(Photo {
        view_only: Some(unreadable),
        ..photo_at(crate::testing::export_again::PHOTO)
    });
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(discards(&harness), 0);
    let again = host.0.borrow().alerts[1].clone();
    assert!(again.message.contains("IMG_2041"), "{}", again.message);
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(discards(&harness), 1);
}

/// Compress History asks first whenever the History end is not at the last step, naming
/// what goes: with the end in the middle, the steps after the selected one; at Original,
/// every step. Cancel and a dismissal leave the log, a yes sends `Compress`.
#[test]
fn compress_history_asks_first_with_the_end_in_the_middle_and_at_original() {
    for (end, message) in [
        (1, "The 3 steps after the selected one will be removed."),
        (
            0,
            "All 4 steps will be removed and the photo will be unedited.",
        ),
    ] {
        for (answer, sent) in [
            (dialog_host::Answer::Pressed(1), 0),
            (dialog_host::Answer::Dismissed, 0),
            (dialog_host::Answer::Pressed(0), 1),
        ] {
            let host = with_alerts();
            let mut harness = dialogged(host.clone());
            harness.run();
            history_ending(&mut harness, 4, end);
            press_action(&mut harness, ActionId::COMPRESS_HISTORY);
            let request = host.0.borrow().alerts[0].clone();
            assert_eq!(request.title, "Compress the history?", "end {end}");
            assert_eq!(request.message, message, "end {end}");
            let buttons: Vec<_> = (request.buttons.iter())
                .map(|button| (button.label.as_str(), button.role))
                .collect();
            let expected = [
                ("Compress", alert::Role::Destructive),
                ("Cancel", alert::Role::Cancel),
            ];
            assert_eq!(buttons, expected, "end {end}");
            assert_eq!(request.default, 1, "Cancel is the default");
            assert_eq!(compresses(&harness), 0, "nothing until it is answered");
            answer_alert(&host, answer);
            harness.step();
            assert_eq!(compresses(&harness), sent, "end {end}, {answer:?}");
            if sent == 0 {
                let history = harness.state().mirror.history.as_ref();
                assert_eq!(history.map(|h| (h.steps.len(), h.end)), Some((4, end)));
            } else {
                let sent = harness.state().commands();
                assert!(sent.contains(&Command::Compress { up_to: None }));
            }
            assert_eq!(asked_alerts(&host), 1, "end {end}, {answer:?}");
        }
    }
}

/// With the End at the last step nothing the edit holds is lost: Compress History asks
/// nothing and compresses at once.
#[test]
fn compress_history_runs_at_once_with_the_end_at_the_last_step() {
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    history_ending(&mut harness, 4, 4);
    press_action(&mut harness, ActionId::COMPRESS_HISTORY);
    assert_eq!(asked_alerts(&host), 0, "nothing asked");
    assert_eq!(
        harness.state().commands(),
        [Command::Compress { up_to: None }]
    );
}

/// A yes reaches only the question it was asked: the End moved to the last step, or
/// another photo opened, before the answer drops it; a log whose steps after the End
/// changed meanwhile is asked again, in its own words.
#[test]
fn a_yes_to_compress_history_reaches_only_the_question_it_was_asked() {
    let ask = || {
        let host = with_alerts();
        let mut harness = dialogged(host.clone());
        harness.run();
        history_ending(&mut harness, 4, 1);
        press_action(&mut harness, ActionId::COMPRESS_HISTORY);
        (host, harness)
    };
    // The End moves to the last step: nothing is left to remove.
    let (host, mut harness) = ask();
    history_ending(&mut harness, 4, 4);
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(compresses(&harness), 0, "nothing left to remove");
    assert_eq!(asked_alerts(&host), 1);
    // Another photo opens.
    let (host, mut harness) = ask();
    let path = crate::testing::export_again::PHOTO;
    harness.state().open(Photo {
        open: 2,
        ..photo_at(path)
    });
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(compresses(&harness), 0, "another photo");
    // A step more follows the End: asked again, naming it.
    let (host, mut harness) = ask();
    history_ending(&mut harness, 5, 1);
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(compresses(&harness), 0);
    let again = host.0.borrow().alerts[1].clone();
    assert_eq!(
        again.message,
        "The 4 steps after the selected one will be removed."
    );
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(compresses(&harness), 1);
}

/// Where the platform shows no alert, Compress History rests with its reason wherever it
/// would ask, the End before the last step, sends nothing, and runs at the last step.
#[test]
fn where_no_alert_can_be_shown_compress_rests_but_at_the_last_step() {
    let os = OperatingSystem::Unknown;
    let host = FakeHost::on(os);
    let mut harness = dialogged_on(os, host.clone());
    harness.run();
    let can = |harness: &Harness<'_, Dialogged>| {
        let state = harness.state().shell_state(&harness.ctx);
        let why = crate::actions::why_unavailable(ActionId::COMPRESS_HISTORY, &state);
        (state.can.contains(ActionId::COMPRESS_HISTORY), why)
    };
    history_ending(&mut harness, 4, 1);
    assert_eq!(can(&harness), (false, Some("history-compress-no-alert")));
    // Compress up to Here, which names its step, is not asked.
    let state = harness.state().shell_state(&harness.ctx);
    assert!(state.can.contains(ActionId::STEP_COMPRESS));
    press_action(&mut harness, ActionId::COMPRESS_HISTORY);
    assert!(harness.state().commands().is_empty(), "nothing sent");
    assert_eq!(asked_alerts(&host), 0, "nothing asked");
    history_ending(&mut harness, 4, 4);
    assert_eq!(can(&harness), (true, None));
    press_action(&mut harness, ActionId::COMPRESS_HISTORY);
    assert_eq!(
        harness.state().commands(),
        [Command::Compress { up_to: None }]
    );
}

/// A change of Export's setting row in its section goes to the tool and the shell's
/// settings, which the store keeps, through no command but the preview's; Export pressed
/// after a change to Overwrite asks first, as the app decides from the settings the shell
/// holds; and the Export tool refuses a setting `--conf` gives for the run, keeping the
/// store's value, and takes it once nothing gives it (decision 93).
#[test]
fn a_utility_s_setting_reaches_it_and_the_shell_and_an_overwrite_then_asks_first() {
    use apertrust_export::settings::OnConflict;
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    // Cmd+E reveals the tool; On conflict's list, then Overwrite in it.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::E);
    harness.run_steps(4);
    let on_conflict = harness.get_by_role_and_label(Role::ComboBox, "On conflict");
    on_conflict.click();
    harness.run_steps(8);
    let overwrite = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Overwrite");
    overwrite.click();
    harness.run_steps(8);
    let state = harness.state();
    assert_eq!(
        state.export.tool.values().on_conflict,
        OnConflict::Overwrite
    );
    assert_eq!(state.shell.kept_export, *state.export.tool.values());
    let sent = state.commands();
    assert!(
        sent.iter()
            .all(|command| matches!(command, Command::PreviewExport { .. })),
        "{sent:?}"
    );
    // Export, below the window's bottom: focused, Return presses it.
    let button = harness.get_by_role_and_label(Role::Button, "Export 1 photo");
    button.focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run_steps(4);
    assert_eq!(asked_alerts(&host), 1);
    assert_eq!(exported(harness.state()), 0);

    // The Export tool's own handling of a key `--conf` gives: its row's change, routed
    // as Export's section is drawn, sets nothing while the key is given, and sets it once
    // nothing gives it.
    let ctx = egui::Context::default();
    let route = |tool: &mut export::Export, key, value| {
        let change = Change::Setting {
            tool: export::ID,
            setting: key,
            value,
            done: true,
        };
        tool_panel::utility::route_settings(tool, vec![change], &ctx).1
    };
    let quality = ControlValue::Number(65.0);
    let key = "export.jpeg.quality";
    let mut tool = export::Export::new(export::Values::default()).given([key.to_owned()]);
    assert!(!route(&mut tool, key, quality.clone()), "refused");
    assert_eq!(tool.values().jpeg_quality, 95);
    let mut tool = tool.given([]);
    assert!(route(&mut tool, key, quality), "set");
    assert_eq!(tool.values().jpeg_quality, 65);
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
        let sent = harness.state().commands();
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
    harness.state_mut().ask_overwrite(&ctx);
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
    assert_eq!(exported(harness.state()), 1);
    assert_eq!(
        harness.state().commands().len(),
        1,
        "the held export was sent"
    );
    assert!(!harness.state().shell.overwrite.asks());
    let ctx = harness.ctx.clone();
    assert!(!harness.state().shell.to_settings(&ctx).ask_before_overwrite);
    // The next Export with a file to replace goes ahead without a question.
    export_replacing(&mut harness);
    assert_eq!(asked_alerts(&host), 1, "no second question");
    assert_eq!(exported(harness.state()), 2);
    assert_eq!(
        harness.state().commands().len(),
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
        let yes = usize::from(answer == dialog_host::Answer::Pressed(0));
        assert_eq!(exported(harness.state()), yes, "{answer:?}");
        assert_eq!(harness.state().commands().len(), yes, "{answer:?}");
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
    assert_eq!(exported(harness.state()), 1);
    assert_eq!(harness.state().commands().len(), 1);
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
        assert!(harness.state().commands().is_empty(), "{answer:?}");
        answer_alert(&host, answer);
        harness.step();
        assert_eq!(harness.state().commands().len(), exports, "{answer:?}");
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
    assert_eq!(harness.state().commands().len(), 1);
    // On: it asks, and a yes with the box ticked exports and turns the question off for
    // the Export Again after.
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    kept(&mut harness, OnConflict::Overwrite);
    press_action(&mut harness, ActionId::EXPORT_AGAIN);
    assert_eq!(asked_alerts(&host), 1);
    assert!(harness.state().commands().is_empty());
    answer_alert(&host, dialog_host::Answer::Ticked(0));
    harness.step();
    assert_eq!(harness.state().commands().len(), 1);
    assert!(!harness.state().shell.overwrite.asks());
    press_action(&mut harness, ActionId::EXPORT_AGAIN);
    assert_eq!(asked_alerts(&host), 1, "no second question");
    assert_eq!(harness.state().commands().len(), 2);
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
    assert_eq!(exported(harness.state()), 0);
    // After a yes the app stops the export and waits for the jobs it counted, and starts
    // none.
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    press_action(&mut harness, ActionId::EXPORT_AGAIN);
    assert_eq!(exported(harness.state()), 0);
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
    assert!(harness.state().commands().is_empty());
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
        harness.state_mut().ask_overwrite(&ctx);
        harness.step();
        assert_eq!(asked_alerts(&host), 1, "tool {tool}");
        // The photo turns view-only while the question is open; a yes sends nothing,
        // notes nothing and leaves nothing held.
        if turns {
            let photo = photo_at(crate::testing::export_again::PHOTO);
            harness.state().open(viewed_only(photo));
        }
        answer_alert(&host, dialog_host::Answer::Pressed(0));
        harness.step();
        let sent = usize::from(!turns);
        assert_eq!(exported(harness.state()), sent, "tool {tool} {turns}");
        let state = harness.state_mut();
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
    let photo = photo_at(crate::testing::export_again::PHOTO);
    harness.state().open(viewed_only(photo));
    harness.run();
    harness.state_mut().export_again(&ctx);
    assert!(harness.state().commands().is_empty());
    assert!(harness.state_mut().again.confirmed_by().is_none());
}

#[test]
fn an_alert_is_not_asked_where_the_platform_shows_none() {
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    let request = alerts::overwrite_request(&ctx, false);
    let state = &mut harness.state_mut().app;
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
    let state = &mut harness.state_mut().app;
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
    harness.state_mut().mirror.jobs.starting(7);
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
    assert!(stopped(harness.state()).is_empty());
    assert!(!closing(&harness));
    let job = crate::testing::jobs::ids(1)[0];
    let queue = apertrust_engine::jobs::Queue::UserExport;
    let added = crate::testing::jobs::added(job, queue, Some(7));
    harness.state().queue(added);
    end_export(&mut harness, job);
    harness.step();
    // The jobs window, shown while the app waited, closes first; once it has gone the
    // app leaves.
    assert!(!closing(&harness));
    assert!(
        host.0.borrow().jobs_closing,
        "the jobs window asked to close"
    );
    host.0.borrow_mut().jobs = None;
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
    for (answer, yes) in [
        (dialog_host::Answer::Pressed(0), true),
        (dialog_host::Answer::Pressed(1), false),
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
        harness.state_mut().export(confirm.clone(), &ctx);
        assert_eq!(asked_alerts(&host), 1);
        // A click in the Browser opens another photo while the question waits.
        harness
            .state()
            .open_photo_at("/Users/anna/Pictures/IMG_9999.ARW");
        answer_alert(&host, answer);
        harness.step();
        let sent = harness.state().commands();
        if !yes {
            assert!(sent.is_empty(), "a no sends nothing: {sent:?}");
            continue;
        }
        let [
            Command::Export {
                photos, settings, ..
            },
        ] = &sent[..]
        else {
            panic!("the export alone: {sent:?}");
        };
        assert_eq!(photos, &[first]);
        assert_eq!(settings, &values.settings());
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
    harness.state_mut().export(confirm.clone(), &ctx);
    assert_eq!(asked_alerts(&host), 1);
    // Asked, not yet answered: nothing started, so nothing is guarded.
    let asked = now(&harness);
    assert!(!harness.state().export.tool.too_soon(asked + 0.1));
    // Answered in a frame of a time given well after the question, so a start noted at
    // the question would guard nothing at the yes; the guard's own length is the tool's
    // test.
    let yes = asked + 10.0;
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.input_mut().time = Some(yes);
    harness.step();
    harness.input_mut().time = None;
    assert_eq!(harness.state().commands().len(), 1);
    assert!(harness.state().export.tool.too_soon(yes + 0.1));
    assert!(!harness.state().export.tool.too_soon(yes + 0.6));

    // A no sends nothing and notes nothing.
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    kept(
        &mut harness,
        apertrust_export::settings::OnConflict::Overwrite,
    );
    harness.state_mut().export(confirm, &ctx);
    answer_alert(&host, dialog_host::Answer::Pressed(1));
    harness.step();
    assert!(harness.state().commands().is_empty());
    assert!(!harness.state().export.tool.too_soon(now(&harness) + 0.1));

    // Export Again's yes is no press of the tool's button.
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    kept(
        &mut harness,
        apertrust_export::settings::OnConflict::Overwrite,
    );
    harness.state_mut().export_again(&ctx);
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert_eq!(harness.state().commands().len(), 1);
    assert!(!harness.state().export.tool.too_soon(now(&harness) + 0.1));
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
        d.export(pressed.clone(), ctx);
    };
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    harness.state_mut().export(pressed.clone(), &ctx);
    assert_eq!(exported(harness.state()), 1, "an export runs as usual");
    assert_eq!(harness.state().commands().len(), 1);
    // The quit alert's yes: the app waits for the jobs, and starts none.
    press_action(&mut harness, ActionId::QUIT);
    assert_eq!(asked_alerts(&host), 1);
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    assert!(harness.state().quit.quitting());
    harness.state_mut().export(pressed.clone(), &ctx);
    confirm(harness.state_mut(), &ctx);
    assert_eq!(exported(harness.state()), 1);
    assert_eq!(harness.state().commands().len(), 1);
    assert_eq!(asked_alerts(&host), 1, "no overwrite question either");

    // Quit waiting for the overwrite question's answer.
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let request = alerts::overwrite_request(&ctx, false);
    let state = &mut harness.state_mut().app;
    let purpose = alerts::Purpose::Overwrite;
    hold_export(state);
    state
        .alerts
        .ask(&mut state.dialogs, purpose, &request, &ctx);
    press_action(&mut harness, ActionId::QUIT);
    assert!(harness.state().quit_held);
    harness.state_mut().export(pressed.clone(), &ctx);
    confirm(harness.state_mut(), &ctx);
    assert_eq!(exported(harness.state()), 0);
    assert!(harness.state().commands().is_empty());
    assert_eq!(asked_alerts(&host), 1);
}

#[test]
fn quit_pressed_under_the_overwrite_alert_asks_the_quit_question_once_the_export_is_sent() {
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    harness.run();
    let ctx = harness.ctx.clone();
    let request = alerts::overwrite_request(&ctx, false);
    let state = &mut harness.state_mut().app;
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
    assert_eq!(exported(harness.state()), 1);
    assert_eq!(
        harness.state().commands().len(),
        1,
        "the held export was sent"
    );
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
    let state = &mut harness.state_mut().app;
    hold_export(state);
    state
        .alerts
        .ask(&mut state.dialogs, purpose, &request, &ctx);
    press_action(&mut harness, ActionId::QUIT);
    answer_alert(&host, dialog_host::Answer::Pressed(1));
    harness.step();
    assert_eq!(asked_alerts(&host), 1);
    assert!(harness.state().commands().is_empty(), "a no sends nothing");
    assert!(closing(&harness));
}
