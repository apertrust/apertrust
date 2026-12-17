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

//! Customise Workspace as the app runs it (decision 96): opened by its action over the
//! workspace shown, and what Done writes taken into the window.

use eframe::egui::accesskit::Role;

use super::*;
use crate::customise_workspace::Written;
use crate::workspaces::{Arranged, Move, TabEntry};

/// The app with a host showing modal windows as Windows and Linux do.
fn app() -> (Harness<'static, Dialogged>, FakeHost) {
    let host = FakeHost::on(OperatingSystem::Nix);
    (dialogged(host.clone()), host)
}

/// The id of the dialog open, if one is.
fn open(host: &FakeHost) -> Option<&'static str> {
    host.0.borrow().dialog.as_ref().map(|dialog| dialog.id())
}

/// The ids of the tabs the Tools panel shows.
fn tab_ids(harness: &Harness<'_, Dialogged>) -> Vec<String> {
    let tabs = harness.state().shell.workspace.shown.tabs();
    tabs.iter().map(|tab| tab.id.clone()).collect()
}

/// Customise Workspace… opens the window, modal, over the workspace shown, and is drawn
/// disabled while it is open.
#[test]
fn the_action_opens_the_window_once() {
    let (mut harness, host) = app();
    assert_eq!(open(&host), None);
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    assert_eq!(open(&host), Some("customise-workspace"));
    let shown = host.0.borrow().shown.expect("shown");
    assert!(shown.modal());
    let state = harness.state().state(&harness.ctx);
    let registry = &harness.state().shell.registry;
    let action = registry
        .action(ActionId::CUSTOMISE_WORKSPACE)
        .expect("an action");
    assert!(!action.enabled(&state));
}

/// Done with a new tab: the Tools panel shows the tab, the tab shown is the same tab, the
/// list the app keeps has it, and the workspace's file is handed one move, the
/// arrangement, once.
#[test]
fn done_takes_the_new_tab_into_the_window_and_writes_the_file_once() {
    let (mut harness, host) = app();
    let folder = crate::testing::settings::Folder::new("customise-workspace-done");
    harness.state_mut().shell.workspace.files = crate::workspaces::Files::new(folder.0.clone());
    let before = tab_ids(&harness);
    let shown = harness.state().shell.workspace.panel_tab;
    let shown_id = before[shown].clone();
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let mut window = host.draw(OperatingSystem::Nix);
    window
        .get_by_role_and_label(Role::Button, "+ Add Tab")
        .click();
    window.run();
    window.get_by_role_and_label(Role::Button, "Done").click();
    window.run();
    harness.step();
    let after = tab_ids(&harness);
    assert_eq!(after.len(), before.len() + 1);
    assert_eq!(after[..before.len()], before[..]);
    let state = harness.state();
    assert_eq!(
        state.shell.workspace.shown.tabs()[state.shell.workspace.panel_tab].id,
        shown_id
    );
    let id = state.shell.workspace.shown.id.clone();
    let (again, _) = state.shell.workspace.workspaces.open(&id);
    assert_eq!(again.tabs().len(), before.len() + 1);
    // One move waits for the writer, the arrangement, and nothing else.
    let waiting = state.shell.workspace.files.pending(&id);
    assert!(matches!(waiting, [Move::Arrange(_)]), "{waiting:?}");
    assert_eq!(state.shell.workspace.files.pending_workspaces(), 1);
}

/// Restore Defaults then Done deletes the workspace's file, through the writer, and the
/// workspace shown follows its bundled layout again; Cancel after it leaves both.
#[test]
fn restore_defaults_then_done_deletes_the_file() {
    let (mut harness, host) = app();
    let folder = crate::testing::settings::Folder::new("customise-workspace-restore");
    harness.state_mut().shell.workspace.files = crate::workspaces::Files::new(folder.0.clone());
    let bundled = tab_ids(&harness);
    let id = harness.state().shell.workspace.shown.id.clone();
    let file = folder.0.join(format!("{id}.toml"));
    // A first Done writes the file with a new tab.
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let mut window = host.draw(OperatingSystem::Nix);
    window
        .get_by_role_and_label(Role::Button, "+ Add Tab")
        .click();
    window.run();
    window.get_by_role_and_label(Role::Button, "Done").click();
    window.run();
    host.gone(None);
    harness.step();
    let files = &mut harness.state_mut().shell.workspace.files;
    files.write_now();
    files.wait();
    assert_eq!(open(&host), None);
    assert!(file.exists(), "the file is written");
    assert_eq!(tab_ids(&harness).len(), bundled.len() + 1);
    // Restore Defaults, then Cancel, changes nothing.
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let mut window = host.draw(OperatingSystem::Nix);
    window
        .get_by_role_and_label(Role::Button, "Restore Defaults")
        .click();
    window.run();
    window.get_by_role_and_label(Role::Button, "Cancel").click();
    window.run();
    host.gone(None);
    harness.step();
    assert_eq!(open(&host), None);
    assert!(file.exists());
    assert_eq!(tab_ids(&harness).len(), bundled.len() + 1);
    // Restore Defaults, then Done, queues the one move and deletes the file.
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let mut window = host.draw(OperatingSystem::Nix);
    window
        .get_by_role_and_label(Role::Button, "Restore Defaults")
        .click();
    window.run();
    window.get_by_role_and_label(Role::Button, "Done").click();
    window.run();
    host.gone(None);
    harness.step();
    assert_eq!(tab_ids(&harness), bundled);
    let files = &mut harness.state_mut().shell.workspace.files;
    assert_eq!(files.pending(&id), [Move::Restore]);
    files.write_now();
    files.wait();
    assert!(!file.exists(), "the file is deleted");
}

/// What Done wrote for a tab order the tab shown follows by its id, not by its place.
#[test]
fn the_tab_shown_stays_the_one_shown_as_the_tabs_are_reordered() {
    let (mut harness, host) = app();
    let shown = harness.state().shell.workspace.panel_tab;
    let workspace = harness.state().shell.workspace.shown.clone();
    let shown_id = workspace.tabs()[shown].id.clone();
    let mut tabs = workspace.layout.tabs.clone();
    let mut inner = workspace.shown.clone();
    tabs.reverse();
    inner.tabs.reverse();
    let change = Move::Arrange(Box::new(Arranged {
        tabs,
        shown: inner,
        dropped: Vec::new(),
        panels: workspace.layout.panels,
    }));
    let written = Written {
        workspace: workspace.id.clone(),
        change,
    };
    host.0
        .borrow_mut()
        .outputs
        .push(dialog_host::Output::Workspace(written));
    harness.step();
    let state = harness.state();
    let place = state.shell.workspace.panel_tab;
    assert_eq!(state.shell.workspace.shown.tabs()[place].id, shown_id);
    assert_ne!(place, shown, "the order changed");
}

/// A workspace other than the one shown is changed in the list the app keeps and its file:
/// the one shown stays as it is.
#[test]
fn another_workspace_is_changed_without_touching_the_one_shown() {
    let (mut harness, host) = app();
    let shown = harness.state().shell.workspace.shown.id.clone();
    let other = "essentials";
    assert_ne!(shown, other);
    let (workspace, _) = harness.state().shell.workspace.workspaces.open(other);
    let mut tabs = workspace.layout.tabs.clone();
    tabs.push(TabEntry {
        id: "mine".to_owned(),
        title: Some("Mine".to_owned()),
        icon: None,
    });
    let arranged = Arranged {
        tabs,
        shown: workspace.shown.clone(),
        dropped: Vec::new(),
        panels: workspace.layout.panels,
    };
    let written = Written {
        workspace: other.to_owned(),
        change: Move::Arrange(Box::new(arranged)),
    };
    let before = tab_ids(&harness);
    host.0
        .borrow_mut()
        .outputs
        .push(dialog_host::Output::Workspace(written));
    harness.step();
    assert_eq!(tab_ids(&harness), before);
    let (again, _) = harness.state().shell.workspace.workspaces.open(other);
    assert_eq!(again.tabs().len(), workspace.tabs().len() + 1);
}

/// The window's Browser row, then Done: the workspace shown lays the Browser out there, its
/// file is written once with the position, settings are not; Restore Defaults then Done
/// deletes the file and the bundled position comes back with the tabs.
#[test]
fn done_sets_the_browser_s_position_and_restore_defaults_brings_it_back() {
    use apertrust_ui::components::BrowserPosition;
    let (mut harness, host) = app();
    let folder = crate::testing::settings::Folder::new("customise-workspace-positions");
    harness.state_mut().shell.workspace.files = crate::workspaces::Files::new(folder.0.clone());
    let id = harness.state().shell.workspace.shown.id.clone();
    let file = folder.0.join(format!("{id}.toml"));
    assert_eq!(
        harness.state().shell.browser.position,
        BrowserPosition::Left
    );
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let mut window = host.draw(OperatingSystem::Nix);
    window
        .get_by_role_and_label(Role::RadioButton, "Bottom")
        .click();
    window.run();
    window.get_by_role_and_label(Role::Button, "Done").click();
    window.run();
    host.gone(None);
    harness.step();
    let state = harness.state();
    assert_eq!(state.shell.browser.position, BrowserPosition::Bottom);
    let waiting = state.shell.workspace.files.pending(&id);
    assert!(matches!(waiting, [Move::Arrange(_)]), "{waiting:?}");
    let files = &mut harness.state_mut().shell.workspace.files;
    files.write_now();
    files.wait();
    let written = std::fs::read_to_string(&file).expect("written");
    assert!(written.contains("browser = \"bottom\""), "{written}");
    // Restore Defaults, then Done: the file goes and the bundled position is back.
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let mut window = host.draw(OperatingSystem::Nix);
    window
        .get_by_role_and_label(Role::Button, "Restore Defaults")
        .click();
    window.run();
    window.get_by_role_and_label(Role::Button, "Done").click();
    window.run();
    host.gone(None);
    harness.step();
    assert_eq!(
        harness.state().shell.browser.position,
        BrowserPosition::Left
    );
    let files = &mut harness.state_mut().shell.workspace.files;
    assert_eq!(files.pending(&id), [Move::Restore]);
    files.write_now();
    files.wait();
    assert!(!file.exists(), "the file is deleted");
}
