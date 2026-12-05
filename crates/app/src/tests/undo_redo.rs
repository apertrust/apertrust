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

//! Reset, Undo and Redo, and a text field's own.

use apertrust_ui::testing::harness;

use super::*;

#[test]
fn reset_runs_from_its_button_once_there_is_an_edit() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Reset").click();
    harness.run();
    assert!(harness.state().commands().is_empty());
    // An edit: Exposure changed, as the session reports it.
    let through = harness.state().record.count();
    let edited = Values {
        edited: true,
        ..photo_values(1.0, through)
    };
    harness.state().queue(Event::Values(edited));
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Reset").click();
    harness.run();
    assert_eq!(harness.state().commands(), vec![Command::Reset]);
}

/// A history of one step, Exposure, with `undo` and `redo` as given.
fn one_step(
    undo: Option<apertrust_engine::session::Move>,
    redo: Option<apertrust_engine::session::Move>,
) -> apertrust_engine::session::History {
    let step = crate::testing::history::step(7, &["exposure"], None);
    crate::testing::history::history(3, vec![step], undo, redo)
}

#[test]
fn undo_and_redo_send_their_commands_from_their_keys_once_there_is_a_step() {
    use apertrust_engine::session::{Move, StepId};
    for (os, command) in [
        (
            OperatingSystem::Windows,
            Modifiers::CTRL.plus(Modifiers::COMMAND),
        ),
        (
            OperatingSystem::Mac,
            Modifiers::MAC_CMD.plus(Modifiers::COMMAND),
        ),
    ] {
        let shift = command.plus(Modifiers::SHIFT);
        let mut harness = bench(os);
        harness.run();
        harness.key_press_modifiers(command, Key::Z);
        harness.run();
        assert!(harness.state().commands().is_empty(), "{os:?}");
        // A step to take back: Ctrl+Z (Cmd+Z), and its button, undo it.
        harness.state().queue(Event::History(one_step(
            Some(Move::Steps {
                first: StepId(7),
                count: 1,
                photos: 1,
            }),
            None,
        )));
        harness.run();
        harness.key_press_modifiers(command, Key::Z);
        harness.run();
        harness.get_by_role_and_label(Role::Button, "Undo").click();
        harness.run();
        harness.key_press_modifiers(shift, Key::Z);
        harness.run();
        assert_eq!(harness.state().commands(), [Command::Undo, Command::Undo]);
        // Then one to put back: Shift+Ctrl+Z, and Ctrl+Y off the Mac.
        harness.state().queue(Event::History(one_step(
            None,
            Some(Move::Steps {
                first: StepId(7),
                count: 1,
                photos: 1,
            }),
        )));
        harness.state_mut().forget_sent();
        harness.run();
        harness.key_press_modifiers(command, Key::Z);
        harness.run();
        harness.key_press_modifiers(shift, Key::Z);
        harness.run();
        harness.key_press_modifiers(command, Key::Y);
        harness.run();
        let redone = if os == OperatingSystem::Mac { 1 } else { 2 };
        assert_eq!(harness.state().commands(), vec![Command::Redo; redone]);
        // Held, each repeat is one more.
        harness.state_mut().forget_sent();
        harness.event_modifiers(
            egui::Event::Key {
                key: Key::Z,
                physical_key: Some(Key::Z),
                pressed: true,
                repeat: true,
                modifiers: shift,
            },
            shift,
        );
        harness.run();
        assert_eq!(harness.state().commands(), [Command::Redo]);
        // A photo with nothing to take back or put back: nothing.
        harness.state().queue(Event::History(one_step(None, None)));
        harness.state_mut().forget_sent();
        harness.run();
        harness.key_press_modifiers(command, Key::Z);
        harness.key_press_modifiers(shift, Key::Z);
        harness.run();
        assert!(harness.state().commands().is_empty());
        for name in ["Undo", "Redo"] {
            let node = harness.get_by_role_and_label(Role::Button, name);
            assert!(node.accesskit_node().is_disabled(), "{name}");
        }
    }
}

#[test]
fn edit_s_undo_and_redo_name_their_steps_and_send_their_commands() {
    use apertrust_engine::session::{Move, StepId};
    // Redo shows Ctrl+Y first on Windows, Ctrl+Shift+Z first on Linux.
    for (os, redo_key) in [
        (OperatingSystem::Windows, "Ctrl+Y"),
        (OperatingSystem::Nix, "Ctrl+Shift+Z"),
    ] {
        let mut harness = bench(os);
        let history = one_step(
            Some(Move::Steps {
                first: StepId(7),
                count: 1,
                photos: 1,
            }),
            Some(Move::GoTo),
        );
        harness.state().queue(Event::History(history));
        harness.run();
        alt(&mut harness, Key::E, Some("e"));
        let undo = harness.get_by_role_and_label(Role::MenuItem, "Undo Exposure");
        assert!(!undo.accesskit_node().is_disabled(), "{os:?}");
        assert_eq!(
            undo.accesskit_node().data().keyboard_shortcut(),
            Some("Ctrl+Z")
        );
        let redo = harness.get_by_role_and_label(Role::MenuItem, "Redo Go to Step");
        assert_eq!(
            redo.accesskit_node().data().keyboard_shortcut(),
            Some(redo_key)
        );
        undo.click();
        harness.run();
        assert_eq!(harness.state().commands(), [Command::Undo]);
        alt(&mut harness, Key::E, Some("e"));
        harness
            .get_by_role_and_label(Role::MenuItem, "Redo Go to Step")
            .click();
        harness.run();
        assert_eq!(harness.state().commands(), [Command::Undo, Command::Redo]);
        // Nothing to take back: Undo alone, disabled.
        harness.state().queue(Event::History(one_step(None, None)));
        harness.run();
        alt(&mut harness, Key::E, Some("e"));
        let undo = harness.get_by_role_and_label(Role::MenuItem, "Undo");
        assert!(undo.accesskit_node().is_disabled());
    }
}

/// The shell beside a text field, as a value field or a dialog's name field has one:
/// the keys read first, the Toolbar and the field, then what the keys and the menus
/// ran, and the menu button's menu opened where it is drawn.
struct Field {
    shell: Shell,
    text: String,
    /// Whether the field is to take the focus this frame.
    focus: bool,
    /// What the menus chose, as the Mac's come before the frame.
    chosen: Vec<ActionId>,
    commands: Vec<Command>,
}

fn field(os: OperatingSystem) -> Harness<'static, Field> {
    harness()
        .with_os(os)
        .with_context_setup(|ctx| {
            apertrust_ui::install(ctx, Theme::default());
            registry_keys_only(ctx);
        })
        .build_ui_state(
            |ui, field: &mut Field| {
                let ctx = ui.ctx().clone();
                // A step on each side, so Undo and Redo can run.
                let state = |ctx: &egui::Context, shell: &Shell| {
                    let mut state = shell.state(ctx, true, true);
                    state
                        .can
                        .extend([(ActionId::UNDO, true), (ActionId::REDO, true)]);
                    state
                };
                let now = state(&ctx, &field.shell);
                let keys = actions::read(&ctx, field.shell.bound(), &now);
                field.shell.close_menu(&keys.pressed);
                let top =
                    field
                        .shell
                        .toolbar(ui, &now, SaveState::None, None, None, Jobs::new(&[]));
                let name = ui.label("Name");
                let response = ui.text_edit_singleline(&mut field.text);
                let response = response.labelled_by(name.id);
                if std::mem::take(&mut field.focus) {
                    response.request_focus();
                }
                let mut run = keys.pressed;
                run.append(&mut field.chosen);
                if let Some(FromToolbar::Action(id)) = top {
                    run.push(id);
                }
                run.extend(field.shell.popups(&ctx));
                for id in run {
                    let state = state(&ctx, &field.shell);
                    let command = field.shell.run(id, &state, &ctx, &[]);
                    field.commands.extend(command);
                }
                let now = state(&ctx, &field.shell);
                field.shell.open_menu(&ctx, &now);
            },
            Field {
                shell: Shell::new(&Settings::default(), Locale::EnGb, os),
                text: "photo".to_owned(),
                focus: true,
                chosen: Vec::new(),
                commands: Vec::new(),
            },
        )
}

/// Runs `id` as a menu's choice, then a frame with what it handed the field, as the
/// app's `raw_input_hook` adds it.
fn choose(harness: &mut Harness<'_, Field>, id: ActionId) {
    harness.state_mut().chosen.push(id);
    harness.run();
    let keys = std::mem::take(&mut harness.state_mut().shell.field_keys);
    harness.input_mut().events.extend(keys);
    harness.run();
}

#[test]
fn a_text_field_keeps_its_own_undo_and_the_menus_hand_it_theirs() {
    for (os, command) in [
        (
            OperatingSystem::Mac,
            Modifiers::MAC_CMD.plus(Modifiers::COMMAND),
        ),
        (
            OperatingSystem::Windows,
            Modifiers::CTRL.plus(Modifiers::COMMAND),
        ),
    ] {
        let mut harness = field(os);
        harness.run();
        harness.run();
        harness
            .input_mut()
            .events
            .push(egui::Event::Text("x".to_owned()));
        harness.run();
        assert_eq!(harness.state().text, "photox", "{os:?}");
        // The keys are the field's: its text goes back, and the photo's history is
        // never sent a command.
        harness.key_press_modifiers(command, Key::Z);
        harness.run();
        assert_eq!(harness.state().text, "photo");
        harness.key_press_modifiers(command.plus(Modifiers::SHIFT), Key::Z);
        harness.run();
        assert_eq!(harness.state().text, "photox");
        // Edit › Undo and Redo chosen from a menu act on the field too.
        choose(&mut harness, ActionId::UNDO);
        assert_eq!(harness.state().text, "photo");
        choose(&mut harness, ActionId::REDO);
        assert_eq!(harness.state().text, "photox");
        assert!(harness.state().commands.is_empty());
        // Without the focus, they are the photo's.
        harness.ctx.memory_mut(|m| m.stop_text_input());
        harness.run();
        choose(&mut harness, ActionId::UNDO);
        assert_eq!(harness.state().text, "photox");
        assert_eq!(harness.state().commands, [Command::Undo]);
    }
}

/// The menu button's menu opened by F10 gives the focus back to the field before Edit ›
/// Undo runs, which hands the field its own key.
#[test]
fn edit_s_undo_from_the_menu_f10_opened_acts_on_the_focused_field() {
    let mut harness = field(OperatingSystem::Nix);
    harness.run();
    harness.run();
    harness
        .input_mut()
        .events
        .push(egui::Event::Text("x".to_owned()));
    harness.run();
    assert_eq!(harness.state().text, "photox");
    harness.key_press(Key::F10);
    harness.run();
    harness.key_press(Key::ArrowDown);
    harness.key_press(Key::ArrowRight);
    harness.run();
    // The field's own undo: Undo alone, enabled, with its key.
    let undo = harness.get_by_role_and_label(Role::MenuItem, "Undo");
    assert!(!undo.accesskit_node().is_disabled());
    assert_eq!(
        undo.accesskit_node().data().keyboard_shortcut(),
        Some("Ctrl+Z")
    );
    undo.click();
    harness.run();
    let keys = std::mem::take(&mut harness.state_mut().shell.field_keys);
    assert_eq!(keys.len(), 2);
    harness.input_mut().events.extend(keys);
    harness.run();
    assert_eq!(harness.state().text, "photo");
    assert!(harness.state().commands.is_empty());
}

/// Select › Select All, chosen with a text field focused, selects the field's text and
/// never the photos: from the Mac's menu bar, and from the ☰'s menu opened by F10, whose
/// Select is its third menu.
#[test]
fn select_s_select_all_from_its_menu_selects_the_focused_field_s_text() {
    // The Mac's: a choice handed in before the frame, as the menu bar's are.
    for os in [OperatingSystem::Mac, OperatingSystem::Windows] {
        let mut harness = field(os);
        harness.run();
        harness.run();
        choose(&mut harness, ActionId::SELECT_ALL);
        // What is typed next takes the place of the whole text.
        harness
            .input_mut()
            .events
            .push(egui::Event::Text("y".to_owned()));
        harness.run();
        assert_eq!(harness.state().text, "y", "{os:?}");
        assert!(harness.state().commands.is_empty(), "{os:?}");
    }
    // The ☰'s: F10, then down past File, Edit and Photo to Select, and into it.
    let mut harness = field(OperatingSystem::Nix);
    harness.run();
    harness.run();
    harness.key_press(Key::F10);
    harness.run();
    harness.key_press(Key::ArrowDown);
    harness.key_press(Key::ArrowDown);
    harness.key_press(Key::ArrowDown);
    harness.key_press(Key::ArrowRight);
    harness.run();
    let select_all = harness.get_by_role_and_label(Role::MenuItem, "Select all");
    assert!(!select_all.accesskit_node().is_disabled());
    assert_eq!(
        select_all.accesskit_node().data().keyboard_shortcut(),
        Some("Ctrl+A")
    );
    select_all.click();
    harness.run();
    let keys = std::mem::take(&mut harness.state_mut().shell.field_keys);
    assert_eq!(keys.len(), 2);
    harness.input_mut().events.extend(keys);
    harness.run();
    harness
        .input_mut()
        .events
        .push(egui::Event::Text("y".to_owned()));
    harness.run();
    assert_eq!(harness.state().text, "y");
    assert!(harness.state().commands.is_empty());
}
