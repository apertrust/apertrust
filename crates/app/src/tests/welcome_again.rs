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

//! Help › Welcome… in the app's frame (decision 155): it closes what is open and shows the
//! assistant again from its first page, the settings chosen, the record left done; it ends
//! as anything opens or Close is pressed, and rests under a modal dialog.

use egui::accesskit::Role;
use egui::os::OperatingSystem;
use egui_kittest::Harness;

use super::benches::{bench_welcoming, bench_welcoming_on, press_action};
use super::*;
use crate::testing::settings::Folder;

/// The app started on a user data folder that has `settings`, so Welcome is done: its
/// recents show.
fn updated(name: &str, settings: &str) -> (Harness<'static, Bench>, Folder) {
    let folder = Folder::new(name);
    std::fs::write(folder.settings(), settings).expect("written");
    let harness = bench_welcoming(&folder);
    (harness, folder)
}

fn shows_welcome(harness: &Harness<'_, Bench>) -> bool {
    harness
        .query_by_role_and_label(Role::Dialog, "Welcome to Apertrust")
        .is_some()
}

fn shows_recents(harness: &Harness<'_, Bench>) -> bool {
    harness
        .query_by_role_and_label(Role::ListBox, "Recents")
        .is_some()
}

fn step(harness: &Harness<'_, Bench>) -> String {
    let current: Vec<String> = harness
        .get_all_by_role(Role::ListItem)
        .filter(|item| {
            item.accesskit_node().data().aria_current() == Some(egui::accesskit::AriaCurrent::Step)
        })
        .filter_map(|item| item.accesskit_node().label())
        .collect();
    assert_eq!(current.len(), 1, "{current:?}");
    current[0].clone()
}

fn click(harness: &mut Harness<'_, Bench>, label: &str) {
    harness.get_by_label(label).click();
    harness.run();
}

/// The options of the page's list that are chosen.
fn chosen(harness: &Harness<'_, Bench>) -> Vec<String> {
    harness
        .get_all_by_role(Role::ListBoxOption)
        .filter(|row| row.accesskit_node().data().is_selected() == Some(true))
        .filter_map(|row| row.accesskit_node().label())
        .collect()
}

/// Help › Welcome… run, and the frames after it drawn.
fn show_again(harness: &mut Harness<'_, Bench>) {
    press_action(harness, ActionId::WELCOME);
    harness.run();
}

/// The interface size chosen on Look, its segmented choice.
fn size(harness: &Harness<'_, Bench>) -> Vec<String> {
    harness
        .get_all_by_role(Role::RadioButton)
        .filter(|row| {
            let node = row.accesskit_node();
            node.data().is_selected() == Some(true)
                || node.toggled() == Some(egui::accesskit::Toggled::True)
        })
        .filter_map(|row| row.accesskit_node().label())
        .collect()
}

/// The record `state.toml` holds by now.
fn state(harness: &mut Harness<'_, Bench>, folder: &Folder) -> String {
    harness.state_mut().shell.recents.flush();
    std::fs::read_to_string(folder.0.join("state.toml")).unwrap_or_default()
}

/// Help › Welcome… shows the assistant on its first page where the recents showed, and the
/// record stays as it was: done, with no page kept as it moves on.
#[test]
fn the_action_shows_welcome_on_its_first_page_and_keeps_the_record_done() {
    let (mut harness, folder) = updated("welcome-again-shows", "theme = \"dark\"\n");
    assert!(shows_recents(&harness) && !shows_welcome(&harness));
    show_again(&mut harness);
    assert!(shows_welcome(&harness));
    assert!(!shows_recents(&harness));
    assert_eq!(step(&harness), "Language");
    click(&mut harness, "Next");
    click(&mut harness, "Next");
    assert_eq!(step(&harness), "Look");
    let text = state(&mut harness, &folder);
    assert!(text.contains("done = true"), "{text}");
    assert!(!text.contains("step"), "no page kept: {text}");
}

/// Every page shows what the settings hold as chosen: the language, the editor the
/// workspace stands for, the theme and the size, the subfolder and the folder, and whether
/// to check for updates.
#[test]
fn every_page_has_the_current_settings_chosen() {
    let settings = "locale = \"en-US\"\nworkspace = \"essentials\"\ntheme = \"light\"\n\
                    scale = 1.25\n\n[import]\ndefault_folder = \"/Volumes/Photos\"\n\
                    subfolder = \"$(YEAR)/$(YEAR)-$(MONTH)\"\n\n[updates]\ncheck = true\n";
    let (mut harness, _folder) = updated("welcome-again-current", settings);
    show_again(&mut harness);
    assert_eq!(chosen(&harness), ["English (US)"]);
    click(&mut harness, "Next");
    assert_eq!(chosen(&harness), ["Another raw editor"]);
    click(&mut harness, "Next");
    assert_eq!(chosen(&harness), ["Light"]);
    assert_eq!(size(&harness), ["Larger"]);
    click(&mut harness, "Next");
    assert_eq!(chosen(&harness), ["By year and month"]);
    let field = harness.get_by_role(Role::TextInput);
    assert_eq!(field.value().as_deref(), Some("/Volumes/Photos"));
    click(&mut harness, "Next");
    assert_eq!(chosen(&harness), ["Check for updates"]);
}

/// The editor chosen follows the workspace shown: Complete is darktable, Essentials another
/// raw editor, and a person's own none; and choosing nothing leaves the workspace as it is.
#[test]
fn the_editing_page_chooses_the_editor_the_workspace_stands_for() {
    for (workspace, editor) in [
        ("complete", Some("darktable")),
        ("essentials", Some("Another raw editor")),
        ("mine", None),
    ] {
        let (mut harness, _folder) = updated("welcome-again-editing", "");
        harness.state_mut().shell.workspace.shown.id = workspace.to_owned();
        show_again(&mut harness);
        click(&mut harness, "Next");
        assert_eq!(chosen(&harness), editor.into_iter().collect::<Vec<_>>());
        click(&mut harness, "Next");
        assert_eq!(harness.state().shell.workspace.shown.id, workspace);
    }
}

/// With a photo open the action closes it, as File › Close does, and shows the assistant;
/// opening anything ends it, and the recents come back once it is closed, the record
/// untouched throughout.
#[test]
fn it_closes_what_is_open_and_anything_opened_ends_it() {
    let (mut harness, folder) = updated("welcome-again-open", "theme = \"dark\"\n");
    harness.state().open_photo();
    harness.run();
    assert!(!shows_welcome(&harness) && !shows_recents(&harness));
    harness.state_mut().forget_sent();
    show_again(&mut harness);
    assert!(
        harness.state().commands().contains(&Command::Close),
        "the photo is closed"
    );
    assert!(shows_welcome(&harness));
    // A folder of the person's own opened, as Open Folder… would.
    harness.state_mut().open_folder(folder.0.clone());
    harness.run();
    assert!(!shows_welcome(&harness));
    harness.state_mut().close();
    harness.run();
    assert!(!shows_welcome(&harness));
    assert!(shows_recents(&harness));
    let text = state(&mut harness, &folder);
    assert!(
        text.contains("done = true") && !text.contains("step"),
        "{text}"
    );
}

/// Close on its last page, and Escape there, leave it for the recents; Skip is not there
/// shown again.
#[test]
fn close_and_escape_on_the_last_page_leave_it() {
    for escape in [false, true] {
        let (mut harness, _folder) = updated("welcome-again-close", "");
        show_again(&mut harness);
        click(&mut harness, "Skip");
        assert_eq!(step(&harness), "Photos");
        assert!(harness.query_by_label("Skip").is_none());
        if escape {
            harness.key_press(egui::Key::Escape);
            harness.run();
        } else {
            click(&mut harness, "Close");
        }
        assert!(!shows_welcome(&harness), "escape: {escape}");
        assert!(shows_recents(&harness), "escape: {escape}");
    }
}

/// A first start's last page has no Close, and the action does not reach it from a first
/// start's own record: Welcome shown for the first time keeps its page as before.
#[test]
fn a_first_start_has_no_close_and_still_keeps_its_page() {
    let folder = Folder::new("welcome-again-first");
    let mut harness = bench_welcoming(&folder);
    click(&mut harness, "Skip");
    assert!(harness.query_by_label("Close").is_none());
    show_again(&mut harness);
    assert_eq!(step(&harness), "Language");
    click(&mut harness, "Next");
    assert!(state(&mut harness, &folder).contains("step = \"editing\""));
}

/// The start window's close, which hides it on the Mac, ends Welcome shown again: the
/// window comes back with the recents.
#[test]
fn closing_the_start_window_ends_it() {
    let folder = Folder::new("welcome-again-hidden");
    std::fs::write(folder.settings(), "").expect("written");
    let mut harness = bench_welcoming_on(&folder, OperatingSystem::Mac);
    show_again(&mut harness);
    assert!(shows_welcome(&harness));
    harness.state_mut().start.close = true;
    harness.run();
    assert!(harness.state().start.hidden);
    assert!(!shows_welcome(&harness));
    assert!(shows_recents(&harness));
}

/// The item rests under a modal dialog, as the menus do, and works otherwise, with a photo
/// open or none.
#[test]
fn the_item_rests_under_a_modal_dialog_only() {
    let (mut harness, _folder) = updated("welcome-again-enabled", "");
    let enabled = |harness: &Harness<'_, Bench>| {
        let state = harness.state().shell_state(&harness.ctx);
        let shell = &harness.state().shell;
        let action = shell.registry.action(ActionId::WELCOME).expect("declared");
        action.enabled(&state)
    };
    assert!(enabled(&harness), "nothing open");
    harness.state().open_photo();
    harness.run();
    assert!(enabled(&harness), "a photo open");
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.about.open(&ctx);
    harness.run();
    assert!(harness.state().state(&harness.ctx).modal);
    assert!(!enabled(&harness), "under About");
}

/// A Metadata field's draft goes to its photo before Help › Welcome… closes it, as File ›
/// Close's does.
#[test]
fn a_metadata_draft_is_sent_before_the_photo_closes() {
    let mut harness = super::benches::title_typed("Morning market");
    harness.state_mut().forget_sent();
    let ctx = harness.ctx.clone();
    let item = [crate::actions::ActionId::WELCOME];
    harness.state_mut().run_actions(item, &ctx, &[]);
    harness.step();
    let commands = harness.state_mut().take_commands();
    let drafted = |command: &Command| matches!(command, Command::SetMetadata { .. });
    let drafted = commands.iter().position(drafted);
    let closed = commands.iter().position(|c| matches!(c, Command::Close));
    assert!(drafted.is_some() && closed.is_some(), "{commands:?}");
    assert!(drafted < closed, "the draft first: {commands:?}");
}
