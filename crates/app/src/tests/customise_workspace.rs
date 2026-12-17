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

use apertrust_ui::Icon;
use eframe::egui::accesskit::Role;

use super::*;
use crate::customise_workspace::Written;
use crate::testing::settings::Folder;
use crate::workspaces::{Arranged, Move, TabEntry};

/// The app with a host showing modal windows as Windows and Linux do.
fn app() -> (Harness<'static, Dialogged>, FakeHost) {
    let host = FakeHost::on(OperatingSystem::Nix);
    (dialogged(host.clone()), host)
}

/// The app with a host showing modal windows and the system's alerts, and the workspaces'
/// files in a folder of its own.
fn app_with_files(name: &str) -> (Harness<'static, Dialogged>, FakeHost, Folder) {
    let host = with_alerts();
    let mut harness = dialogged(host.clone());
    let folder = Folder::new(name);
    harness.state_mut().shell.workspace.files = crate::workspaces::Files::new(folder.0.clone());
    (harness, host, folder)
}

/// Writes what the writer holds, waiting for it.
fn written(harness: &mut Harness<'static, Dialogged>) {
    let files = &mut harness.state_mut().shell.workspace.files;
    files.write_now();
    files.wait();
}

/// The window open, drawn, with the ⋯'s item `item` chosen, the name Return-accepted as it
/// is offered unless `typed` names another, and the app's frame taking it in.
fn made(
    harness: &mut Harness<'static, Dialogged>,
    host: &FakeHost,
    item: &str,
    typed: Option<&str>,
) {
    press_action(harness, ActionId::CUSTOMISE_WORKSPACE);
    let mut window = host.draw(OperatingSystem::Nix);
    window
        .get_by_role_and_label(Role::Button, "Workspace options")
        .click();
    window.run();
    window.get_by_role_and_label(Role::MenuItem, item).click();
    window.run();
    if let Some(typed) = typed {
        // The workspace's name is the first field, before the tab's.
        let field = window
            .get_all_by_role_and_label(Role::TextInput, "Name")
            .next();
        field.expect("the name field").click();
        window.run();
        window.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        let field = window
            .get_all_by_role_and_label(Role::TextInput, "Name")
            .next();
        field.expect("the name field").type_text(typed);
        window.run();
    }
    window.key_press(egui::Key::Enter);
    window.run();
    harness.step();
}

/// The window closed with Cancel, and the app's frame taking that in.
fn cancelled(harness: &mut Harness<'static, Dialogged>, host: &FakeHost) {
    let mut window = host.draw(OperatingSystem::Nix);
    window.get_by_role_and_label(Role::Button, "Cancel").click();
    window.run();
    host.gone(None);
    harness.step();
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

/// The Icon picker opened in the window, an icon chosen and Done: the Tools panel's tab shows
/// it, the list the app keeps has it, and the workspace's file is handed the one move, the
/// arrangement, naming it. Escape on the open picker closes it and changes nothing.
#[test]
fn the_icon_picker_gives_the_tab_its_icon_and_done_takes_it_into_the_tools_panel() {
    let (mut harness, host) = app();
    let folder = crate::testing::settings::Folder::new("customise-workspace-icon");
    harness.state_mut().shell.workspace.files = crate::workspaces::Files::new(folder.0.clone());
    let icons = |harness: &Harness<'static, Dialogged>| -> Vec<Icon> {
        let tabs = harness.state().shell.workspace.shown.tabs();
        tabs.iter().map(|tab| tab.icon).collect()
    };
    let before = icons(&harness);
    assert!(!before.contains(&Icon::Palette));
    // Escape closes the picker alone.
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let mut window = host.draw(OperatingSystem::Nix);
    window.get_by_role_and_label(Role::ComboBox, "Icon").click();
    window.run();
    assert!(window.query_by_role(Role::Menu).is_some(), "the grid opens");
    window.key_press(egui::Key::Escape);
    window.run();
    assert!(window.query_by_role(Role::Menu).is_none(), "closed");
    assert_eq!(open(&host), Some("customise-workspace"), "the window stays");
    // An icon chosen is taken in by Done.
    window.get_by_role_and_label(Role::ComboBox, "Icon").click();
    window.run();
    window
        .get_by_role_and_label(Role::MenuItemRadio, "Palette")
        .click();
    window.run();
    window.get_by_role_and_label(Role::Button, "Done").click();
    window.run();
    harness.step();
    let after = icons(&harness);
    assert_eq!(after.len(), before.len());
    let changed: Vec<usize> = (0..after.len())
        .filter(|i| after[*i] != before[*i])
        .collect();
    assert_eq!(changed.len(), 1, "one tab changed: {changed:?}");
    assert_eq!(after[changed[0]], Icon::Palette);
    let state = harness.state();
    let id = state.shell.workspace.shown.id.clone();
    let (again, _) = state.shell.workspace.workspaces.open(&id);
    assert_eq!(again.tabs()[changed[0]].icon, Icon::Palette);
    let waiting = state.shell.workspace.files.pending(&id);
    assert!(matches!(waiting, [Move::Arrange(_)]), "{waiting:?}");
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

/// A workspace made in the window is the app's too: listed in View › Workspace with its
/// action, its file made, the one shown left as it was; chosen, it shows its tabs.
#[test]
fn a_new_workspace_is_listed_written_and_can_be_chosen() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-new");
    let shown = harness.state().shell.workspace.shown.id.clone();
    made(&mut harness, &host, "New Workspace…", None);
    let state = harness.state();
    assert_eq!(
        state.shell.workspace.shown.id, shown,
        "the window shows it, not the app"
    );
    let ids: Vec<_> = (state.shell.workspace.workspaces.listed().iter())
        .map(|listed| listed.id.as_str())
        .collect();
    assert_eq!(ids, ["complete", "essentials", "new-workspace"]);
    let items = state.shell.workspace_items(&harness.ctx);
    let words: Vec<_> = items.iter().map(|item| item.words.as_str()).collect();
    assert!(words.contains(&"New workspace"), "{words:?}");
    assert!(
        state
            .shell
            .registry
            .action(actions::workspace("new-workspace"))
            .is_some()
    );
    written(&mut harness);
    assert_eq!(folder.files(), ["new-workspace.toml"]);
    // Closed, the workspace is chosen as any is.
    cancelled(&mut harness, &host);
    harness.state_mut().shell.switch_workspace("new-workspace");
    assert_eq!(tab_ids(&harness), ["photos", "tab-1"]);
    assert_eq!(harness.state().shell.workspace.kept, "new-workspace");
}

/// A name the window refused is made nowhere: no file, no list entry.
#[test]
fn a_name_taken_makes_nothing() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-taken");
    made(&mut harness, &host, "New Workspace…", Some("Essentials"));
    written(&mut harness);
    assert_eq!(folder.files(), Vec::<String>::new());
    assert_eq!(harness.state().shell.workspace.workspaces.listed().len(), 2);
}

/// A copy takes the draft with it, edits not done included, into a file of its own.
#[test]
fn a_copy_holds_the_edits_not_yet_done() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-copy");
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let mut window = host.draw(OperatingSystem::Nix);
    window
        .get_by_role_and_label(Role::Button, "+ Add Tab")
        .click();
    window.run();
    window
        .get_by_role_and_label(Role::Button, "Workspace options")
        .click();
    window.run();
    window
        .get_by_role_and_label(Role::MenuItem, "Duplicate Workspace…")
        .click();
    window.run();
    window.key_press(egui::Key::Enter);
    window.run();
    harness.step();
    written(&mut harness);
    let id = harness.state().shell.workspace.shown.id.clone();
    assert_eq!(folder.files(), [format!("{id}-copy.toml")]);
    let (copy, _) = harness
        .state()
        .shell
        .workspace
        .workspaces
        .open(&format!("{id}-copy"));
    let (original, _) = harness.state().shell.workspace.workspaces.open(&id);
    assert_eq!(copy.tabs().len(), original.tabs().len() + 1);
    assert!(!copy.builtin);
    // Nothing of the original is written: the window shows the copy now, its edits dropped.
    assert!(!folder.0.join(format!("{id}.toml")).exists());
}

/// Renaming the workspace shown moves its file, the `workspace` setting and the tab last
/// shown in it to the new id, and the app shows it under the new name.
#[test]
fn renaming_the_workspace_shown_follows_it() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-rename");
    made(&mut harness, &host, "New Workspace…", None);
    cancelled(&mut harness, &host);
    harness.state_mut().shell.switch_workspace("new-workspace");
    harness
        .state_mut()
        .shell
        .recents
        .set_tab("new-workspace", "tab-1");
    written(&mut harness);
    made(&mut harness, &host, "Rename…", Some("Vows"));
    written(&mut harness);
    let state = harness.state();
    assert_eq!(state.shell.workspace.shown.id, "vows");
    assert_eq!(state.shell.workspace.kept, "vows");
    assert_eq!(state.shell.recents.tab("vows"), Some("tab-1"));
    assert_eq!(state.shell.recents.tab("new-workspace"), None);
    assert_eq!(state.shell.workspace_name(&harness.ctx), "Vows");
    assert_eq!(folder.files(), ["vows.toml"]);
    let ids: Vec<_> = (state.shell.workspace.workspaces.listed().iter())
        .map(|listed| listed.id.as_str())
        .collect();
    assert_eq!(ids, ["complete", "essentials", "vows"]);
    // A move after the rename is written to the new file, never to one of the old id.
    let hide = Move::Add {
        tool: "grain",
        tab: "tab-1".to_owned(),
    };
    let shell = &mut harness.state_mut().shell;
    assert!(shell.workspace.shown.apply(&hide));
    shell
        .workspace
        .files
        .moved(&shell.workspace.shown, hide, std::time::Instant::now());
    written(&mut harness);
    assert_eq!(folder.files(), ["vows.toml"]);
}

/// A name that gives the same id, "Vows" to "VOWS", is the same workspace: its file, named
/// as typed, and the tab last shown in it stay.
#[test]
fn a_new_name_of_the_same_id_changes_the_name_only() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-rename-same");
    made(&mut harness, &host, "New Workspace…", None);
    cancelled(&mut harness, &host);
    harness.state_mut().shell.switch_workspace("new-workspace");
    harness
        .state_mut()
        .shell
        .recents
        .set_tab("new-workspace", "tab-1");
    written(&mut harness);
    made(&mut harness, &host, "Rename…", Some("NEW WORKSPACE!"));
    written(&mut harness);
    let state = harness.state();
    assert_eq!(state.shell.workspace.shown.id, "new-workspace");
    assert_eq!(state.shell.recents.tab("new-workspace"), Some("tab-1"));
    assert_eq!(state.shell.workspace_name(&harness.ctx), "NEW WORKSPACE!");
    assert_eq!(folder.files(), ["new-workspace.toml"]);
    let text = std::fs::read_to_string(folder.0.join("new-workspace.toml")).expect("file");
    assert!(text.contains("NEW WORKSPACE!"), "{text}");
}

/// Delete… asks in an alert first: Cancel deletes nothing; Delete removes the file, and
/// where it was the workspace shown, the first built-in one is shown, in the window too.
#[test]
fn delete_asks_first_and_shows_the_first_built_in_after() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-delete");
    made(&mut harness, &host, "New Workspace…", None);
    cancelled(&mut harness, &host);
    harness.state_mut().shell.switch_workspace("new-workspace");
    harness
        .state_mut()
        .shell
        .recents
        .set_tab("new-workspace", "tab-1");
    written(&mut harness);
    assert_eq!(folder.files(), ["new-workspace.toml"]);
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let mut window = host.draw(OperatingSystem::Nix);
    window
        .get_by_role_and_label(Role::Button, "Workspace options")
        .click();
    window.run();
    window
        .get_by_role_and_label(Role::MenuItem, "Delete…")
        .click();
    window.run();
    harness.step();
    let asked = host.0.borrow().alerts.clone();
    assert_eq!(asked.len(), 1);
    assert!(
        asked[0].title.contains("New workspace"),
        "{}",
        asked[0].title
    );
    // No: nothing goes.
    answer_alert(&host, dialog_host::Answer::Dismissed);
    harness.step();
    written(&mut harness);
    assert_eq!(folder.files(), ["new-workspace.toml"]);
    assert_eq!(harness.state().shell.workspace.shown.id, "new-workspace");
    // Yes: the workspace goes, and Complete is shown.
    window
        .get_by_role_and_label(Role::Button, "Workspace options")
        .click();
    window.run();
    window
        .get_by_role_and_label(Role::MenuItem, "Delete…")
        .click();
    window.run();
    harness.step();
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    written(&mut harness);
    assert_eq!(folder.files(), Vec::<String>::new());
    let state = harness.state();
    assert_eq!(state.shell.workspace.shown.id, "complete");
    assert_eq!(state.shell.workspace.kept, "complete");
    assert_eq!(state.shell.recents.tab("new-workspace"), None);
    let ids: Vec<_> = (state.shell.workspace.workspaces.listed().iter())
        .map(|listed| listed.id.as_str())
        .collect();
    assert_eq!(ids, ["complete", "essentials"]);
    // The window shows the first built-in workspace too.
    let mut window = host.draw(OperatingSystem::Nix);
    window.run();
    let choice = window.get_by_role_and_label(Role::ComboBox, "Workspace");
    assert_eq!(
        choice.accesskit_node().value().as_deref(),
        Some("Complete (built in)")
    );
}
