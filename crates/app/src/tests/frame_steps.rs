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

//! The order rules of `App::logic`'s steps and of `App::ui` (decision 120; `docs/gui.md`,
//! The frame's steps), each held through the app's own frame by a test that fails when the
//! two steps it orders swap.

use super::*;
use apertrust_engine::session::{Move, StepId};

/// Whether the last frame cancelled the window's close.
fn close_held(harness: &Harness<'_, Bench>) -> bool {
    commanded(harness, &egui::ViewportCommand::CancelClose)
}

/// Rule 1: a picker the engine refuses before its first reading, both within one frame,
/// is seen to turn on before the drain and off after it: its cursor given back and its
/// turn-off said.
#[test]
fn the_picker_on_is_followed_before_the_drain_and_again_after_it() {
    let mut harness = bench(OperatingSystem::Mac);
    let ctx = harness.ctx.clone();
    let bench = harness.state_mut();
    let settings = bench.shell.tool_settings.of("white_balance");
    let on = PickerAction::On { area: true };
    let command = pickers::pressed(SPOT_PICKER, on, PickKeys::default(), settings, None);
    let number = bench.send_picker(command, &ctx);
    bench.queue(Event::Failed(SessionError::Refused {
        command: number,
        error: Box::new(SessionError::NotLive),
    }));
    harness.step();
    let mode = &harness.state().shell.cursors.mode;
    assert_eq!(mode.chosen(), cursors::Cursor::SELECT);
    assert_eq!(mode.turned(), "White balance picker off");
}

/// Rule 2: a job a task window started, its `Added` reported in the same frame, is noted
/// first, so Quit waits for nothing more than the job.
#[test]
fn a_task_window_s_jobs_are_noted_before_the_drain() {
    let mut harness = bench(OperatingSystem::Mac);
    let started = dialog_host::Output::Task("import", task::Asked::Started(7));
    harness.state().host.0.borrow_mut().outputs = vec![started];
    let job = crate::testing::jobs::ids(1)[0];
    let added = crate::testing::jobs::import_added(job, 3, 7, None);
    harness.state().queue(added);
    harness.step();
    let running = harness.state().mirror.jobs.running();
    assert_eq!(running.waiting, 0, "its Added took its note");
    assert_eq!(running.stoppable, 1);
}

/// Rule 3: an export's end, reported in the frame the window's close button is pressed,
/// is drained before the close is held for it, so the window closes.
#[test]
fn the_drain_comes_before_the_steps_that_read_the_mirror() {
    let mut harness = bench(OperatingSystem::Nix);
    let job = start_export(&mut harness);
    harness.step();
    end_export(&mut harness, job);
    press_close_button(&mut harness);
    harness.step();
    assert!(!close_held(&harness));
}

/// Rule 4: the quit alert that could not be shown after all, answered so in the frame the
/// window's close button is pressed, releases the close it held, and the app leaves.
#[test]
fn an_alert_is_answered_before_the_close_is_held() {
    let size = egui::vec2(1200.0, 600.0);
    let restart = |slot| restart::Restart::new(Vec::new(), false, slot);
    let (os, host) = (OperatingSystem::Nix, with_alerts());
    let mut harness = bench_on(os, &Settings::default(), size, 1.0, host.clone(), restart);
    let through = harness.state_mut().change_edit();
    harness.state().save_failed(through, "disk full");
    harness.step();
    press_action(&mut harness, ActionId::QUIT);
    assert_eq!(asked_alerts(&host), 1);
    answer_alert(&host, dialog_host::Answer::Failed);
    press_close_button(&mut harness);
    harness.step();
    assert!(!close_held(&harness));
    assert!(closing(&harness));
}

/// Rule 6: Settings' change of When a card is connected to Open Import, made in the frame
/// a card with new photos comes in, is applied before the card's Import opens, so Import
/// opens for the card.
#[test]
fn settings_changes_are_applied_before_a_card_s_import_opens() {
    use settings_dialog::Change;
    let mut harness = bench(OperatingSystem::Mac);
    let open = Change::Set("import.card_connected", "open".into());
    let outputs = vec![dialog_host::Output::Settings(open)];
    harness.state().host.0.borrow_mut().outputs = outputs;
    harness.state().queue(Event::Library(LibraryEvent::CardIn {
        mount_point: PathBuf::from("/Volumes/EOS_DIGITAL"),
        name: "EOS_DIGITAL".to_owned(),
        new: 214,
    }));
    harness.step();
    let bench = harness.state();
    let opened = bench.shell.inside.is_some() || bench.host.0.borrow().dialog.is_some();
    assert!(opened, "Import opened for the card");
}

/// Rule 7: Quit waiting for the edit's write, its write confirmed in the frame the keys of
/// a dialog's own window ask for Undo, runs again only after Undo has sent its change,
/// so it waits for that write too.
#[test]
fn quit_runs_again_only_after_every_other_action_of_the_frame() {
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    let undo = Move::Steps {
        first: StepId(1),
        count: 1,
        photos: 1,
    };
    let steps = vec![crate::testing::history::step(1, &["exposure"], None)];
    let through = harness.state().record.count();
    let history = crate::testing::history::history(through, steps, Some(undo), None);
    harness.state().queue(Event::History(history));
    harness.step();
    let through = harness.state_mut().change_edit();
    press_action(&mut harness, ActionId::QUIT);
    harness.step();
    assert!(!closing(&harness));
    harness.state_mut().forget_sent();
    harness.state().saved(through);
    let unread = dialog_host::Unread {
        events: vec![egui::Event::Key {
            key: Key::Z,
            physical_key: Some(Key::Z),
            pressed: true,
            repeat: false,
            modifiers: Modifiers::MAC_CMD,
        }],
        focus: actions::Focus::None,
        os: OperatingSystem::Mac,
    };
    host.0.borrow_mut().outputs = vec![dialog_host::Output::Keys(unread)];
    harness.step();
    let commands = harness.state_mut().take_commands();
    assert!(commands.contains(&Command::Undo), "{commands:?}");
    assert!(!closing(&harness), "Quit waits for Undo's write");
}

/// Rule 8: the Undo and Redo words named in the language Settings changed to in the same
/// frame.
#[test]
fn the_undo_and_redo_words_come_last() {
    use settings_dialog::Change;
    let host = FakeHost::default();
    let mut harness = dialogged(host.clone());
    let undo = Move::Steps {
        first: StepId(1),
        count: 1,
        photos: 1,
    };
    let steps = vec![crate::testing::history::step(1, &["exposure"], None)];
    let through = harness.state().record.count();
    let history = crate::testing::history::history(through, steps, Some(undo), None);
    harness.state().queue(Event::History(history));
    harness.step();
    let english = harness.state().shell.steps.undo.clone();
    let uk = vec![dialog_host::Output::Settings(Change::Set(
        "locale",
        "uk".into(),
    ))];
    host.0.borrow_mut().outputs = uk;
    harness.step();
    let ukrainian = harness.state().shell.steps.undo.clone();
    assert!(english.is_some() && ukrainian.is_some());
    assert_ne!(ukrainian, english);
    let words = Translator::new(Locale::Uk);
    let tools = harness.state().mirror.tools();
    let history = harness.state().mirror.history.as_ref();
    assert_eq!(ukrainian, history::steps(history, tools, &words).undo);
}

/// Rule 5: the Metadata tool's Title typed in, the window's close button pressed with no
/// press to end it: the draft goes to the photo, and its write holds the close.
#[test]
fn a_close_sends_the_metadata_drafts_before_it_is_held() {
    let mut harness = title_typed("Morning market");
    harness.state_mut().forget_sent();
    press_close_button(&mut harness);
    harness.step();
    let commands = harness.state_mut().take_commands();
    let drafted = |command: &Command| matches!(command, Command::SetMetadata { .. });
    assert!(commands.iter().any(drafted), "{commands:?}");
    assert!(close_held(&harness));
}

// `App::ui`'s rules.

/// The keys read before any widget: Alt with File's access key opens the File menu from
/// the menu button on the Toolbar, which says it is open in the frame the key is pressed.
#[test]
fn the_keys_are_read_before_any_widget() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    let expanded = |harness: &Harness<'_, Bench>| {
        let button = harness.get_by_role_and_label(Role::Button, "Menu");
        button.accesskit_node().data().is_expanded()
    };
    assert_eq!(expanded(&harness), Some(false));
    let event = |pressed| egui::Event::Key {
        key: Key::F,
        physical_key: Some(Key::F),
        pressed,
        repeat: false,
        modifiers: Modifiers::ALT,
    };
    let typed = egui::Event::Text("f".to_owned());
    frame(&mut harness, [event(true), typed, event(false)]);
    assert_eq!(expanded(&harness), Some(true));
    harness.run();
    assert!(menu_open(&harness, "File"));
}

/// The actions run after the panels are drawn: F6 moves the focus into the Toolbar, the
/// first of the regions this frame drew, in the frame it is pressed.
#[test]
fn the_actions_run_after_the_panels_are_drawn() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    press_in_frame(&mut harness, Modifiers::NONE, Key::F6);
    let focused = harness.get_by(|node| node.is_focused()).rect();
    assert!(toolbar(&harness).contains(focused.center()), "{focused:?}");
}

/// Tab moves among the regions this frame drew, after the panels, in place of egui's
/// move: one Tab in one frame takes the focus one stop, from the Toolbar's last control to
/// the viewer bar's first.
#[test]
fn tab_moves_one_stop_among_the_regions_this_frame_drew() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    // Tools, the Toolbar's last control.
    super::benches::toolbar_tools(&harness).focus();
    harness.run();
    let first = harness
        .get_by_label("Proof margin")
        .accesskit_node()
        .locate()
        .0;
    press_in_frame(&mut harness, Modifiers::NONE, Key::Tab);
    let at = focused(&harness).expect("a widget with the focus");
    assert_eq!(at.accesskit_id(), first);
}

/// The keys' actions before the clicks' and the menus': in one frame with the pointer
/// over the photo off its middle, Zoom to Fit's keys run first and the menu's Zoom to 100%
/// last, about the view's centre.
#[test]
fn the_keys_actions_run_before_the_clicks_and_the_menus() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state().open_sized([6000, 4000]);
    harness.run();
    alt(&mut harness, Key::V, Some("v"));
    // Over the photo, right of its middle and under the viewer bar, clear of the menu.
    let viewer = harness
        .get_by_role_and_label(Role::Toolbar, "Viewer bar")
        .rect();
    let pointer = egui::pos2(viewer.right() - 60.0, viewer.bottom() + 150.0);
    harness.hover_at(pointer);
    harness.run();
    assert!(
        harness.state().shell.zoom.pointed.is_some(),
        "over the photo"
    );
    let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Zoom to 100%");
    item.click_accesskit();
    for pressed in [true, false] {
        harness.input_mut().events.push(egui::Event::Key {
            key: Key::Num0,
            physical_key: Some(Key::Num0),
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        });
    }
    harness.step();
    let zoomed = harness.state().shell.zoom.zoomed;
    assert_eq!(zoomed.scale, zoom::Scale::Factor(1.0));
    assert_eq!(zoomed.centre, [0.5, 0.5]);
}

/// The dialog asked at the frame's end: Open… chosen from File, a menu's choice, run
/// last of the frame's actions, asks the open dialog in the frame it is chosen.
#[test]
fn the_dialog_is_asked_at_the_frame_s_end() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    alt(&mut harness, Key::F, Some("f"));
    let item = harness.get_by_role_and_label(Role::MenuItem, "Open…");
    item.click_accesskit();
    harness.step();
    assert_eq!(harness.state().stand.person().picks.len(), 1);
}

/// The keys' owner for the next Escape noted last, after the frame's actions: Find Tool…
/// opened by its keys over White balance's picker on takes the next Escape, which closes
/// its search and leaves the picker on.
#[test]
fn the_keys_owner_for_the_next_escape_is_noted_last() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    spot_on(&mut harness);
    assert_eq!(harness.state().mirror.pickers.active(), Some(SPOT_PICKER));
    harness.state_mut().forget_sent();
    press_in_frame(&mut harness, Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    assert!(harness.state().shell.workspace.find.is_some());
    press_in_frame(&mut harness, Modifiers::NONE, Key::Escape);
    assert!(
        harness.state().shell.workspace.find.is_none(),
        "Escape closed it"
    );
    assert_eq!(offs(&mut harness), 0, "the picker stays on");
}

/// The pointer is settled after the window's edges have asked for theirs, which the
/// frame's end does: with the pointer in the band inside the window's left edge, where the
/// app draws the frame, the edge's resize pointer is the frame's and is taken within it, so
/// the next `finish` finds nothing left over.
#[test]
fn the_pointer_is_settled_after_the_window_s_edges_ask_for_theirs() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().shell.caption_buttons = true;
    harness.run();
    harness.hover_at(egui::pos2(1.0, 300.0));
    harness.run();
    let shown = harness.output().platform_output.cursor_icon;
    assert_eq!(shown, egui::CursorIcon::ResizeWest, "the edge asked");
    // The pass's output is over, so put the shape the edge asked for where `finish` reads it:
    // a request left in the context would then be the pointer shown.
    harness
        .ctx
        .output_mut(|output| output.cursor_icon = egui::CursorIcon::ResizeWest);
    let left_over = apertrust_ui::pointer::finish(&harness.ctx);
    assert_eq!(left_over.pointer, None, "taken within the frame");
}

/// The dialogs inside the main window drawn after the panels, over the room the Toolbar
/// left this frame: with the log window inside in Touch mode, the mode turned to Standard
/// lowers the Toolbar, and the log's card, which takes the room below the Toolbar whatever
/// its content's size, is centred below it in that same frame. Settings would not do: its
/// card is centred by the size its content took the frame before, which the mode changes.
#[test]
fn the_dialogs_inside_are_drawn_below_this_frame_s_toolbar() {
    let settings = Settings {
        mode: apertrust_ui::Mode::Touch,
        ..Settings::default()
    };
    let mut harness = bench_in(
        egui::os::OperatingSystem::Nix,
        &settings,
        egui::vec2(1440.0, 900.0),
        1.0,
    );
    harness.run();
    press_action(&mut harness, ActionId::SHOW_LOG);
    harness.run();
    let touch = toolbar(&harness).bottom();
    let ctx = harness.ctx.clone();
    let app = &mut harness.state_mut().app;
    let id = crate::settings::registry::INTERFACE_MODE.id;
    set_in_settings(&mut app.shell, &mut app.keeper, id, "standard", &ctx);
    harness.step();
    let mut below = harness.ctx.content_rect();
    below.min.y = toolbar(&harness).bottom();
    assert!(below.top() < touch, "the Toolbar shorter");
    let shown = harness.get_by_role_and_label(Role::Dialog, "Log").rect();
    assert!(
        (shown.center() - below.center()).length() < 1.0,
        "{shown:?} in {below:?}"
    );
}

/// The bench with `a.ARW` to `c.ARW` listed, `a.ARW` open and live, 6000 × 4000, at 100%
/// in the middle, what the app sent so far looked at.
fn zoomed_burst() -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    let names = ["a.ARW", "b.ARW", "c.ARW"];
    harness.state_mut().open_folder_at("/photos", &names);
    harness.run();
    harness.state().open_sized([6000, 4000]);
    harness.run();
    press_in_frame(&mut harness, Modifiers::NONE, Key::Z);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The zoom's view flushed before the panels: a pan the last frame's actions made, which
/// no frame has sent yet, goes before the command a panel sends in the next frame, here
/// the Browser's click on another photo, so the session carries the pan to that photo.
#[test]
fn a_pan_the_last_frame_made_is_sent_before_a_panel_s_command() {
    let mut harness = zoomed_burst();
    let c = harness.get_by_role_and_label(Role::ListItem, "c.ARW");
    let at = c.rect().center();
    // The pointer over it already, so the frame that presses and lets go is one.
    harness.hover_at(at);
    harness.run();
    harness.state_mut().forget_sent();
    press_in_frame(&mut harness, Modifiers::ALT, Key::ArrowRight);
    let panned = harness.state().shell.zoom.zoomed;
    assert_ne!(panned.centre, [0.5, 0.5], "the pan moved the view");
    assert_eq!(harness.state_mut().take_commands(), [], "and sent nothing");
    frame(&mut harness, [pointer(at, true), pointer(at, false)]);
    let open = Command::Open(PathBuf::from("/photos/c.ARW"));
    let sent = harness.state_mut().take_commands();
    assert_eq!(sent, [Command::View(panned.view()), open]);
}

/// The view flushed before each action of a frame: in one frame Alt+→ pans and → asks for
/// the next photo, and the pan goes first, so the session carries it to that photo.
#[test]
fn a_pan_is_sent_before_the_next_action_of_its_frame() {
    let mut harness = zoomed_burst();
    let key = |key, modifiers| egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers,
    };
    let keys = [
        key(Key::ArrowRight, Modifiers::ALT),
        key(Key::ArrowRight, Modifiers::NONE),
    ];
    frame(&mut harness, keys);
    let panned = harness.state().shell.zoom.zoomed;
    assert_ne!(panned.centre, [0.5, 0.5], "the pan moved the view");
    let open = Command::Open(PathBuf::from("/photos/b.ARW"));
    let sent = harness.state_mut().take_commands();
    assert_eq!(sent, [Command::View(panned.view()), open]);
}
