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

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use apertrust_ui::Icon;
use eframe::egui::accesskit::Role;

use super::*;
use crate::customise_workspace::Written;
use crate::testing::settings::Folder;
use crate::workspaces::{Arranged, Layout, Move, Op, TabEntry, Ticket};
use apertrust_ui::components::{BrowserPosition, ToolsPanelPosition};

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

/// Waits for the writer to do what was asked of the files, and has the app's frame take in
/// how it went: the app changes only after the file did.
fn operated(harness: &mut Harness<'static, Dialogged>) {
    harness.state().shell.workspace.files.wait();
    harness.step();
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
    asked(harness, host, item, typed);
    operated(harness);
}

/// [`made`], but for the writer's answer: the app's frame has taken in what was asked of it.
fn asked(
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

/// Return, with no control focused, presses Done as its click does: the new tab is taken
/// into the window and the arrangement handed to the writer once.
#[test]
fn return_presses_done_where_no_control_takes_it() {
    let (mut harness, host) = app();
    let folder = crate::testing::settings::Folder::new("customise-workspace-return");
    harness.state_mut().shell.workspace.files = crate::workspaces::Files::new(folder.0.clone());
    let before = tab_ids(&harness).len();
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let mut window = host.draw(OperatingSystem::Nix);
    window
        .get_by_role_and_label(Role::Button, "+ Add Tab")
        .click();
    window.run();
    assert!(window.ctx.memory(|m| m.focused()).is_none());
    window.key_press(egui::Key::Enter);
    window.run();
    harness.step();
    assert_eq!(tab_ids(&harness).len(), before + 1);
    let id = harness.state().shell.workspace.shown.id.clone();
    let waiting = harness.state().shell.workspace.files.pending(&id);
    assert!(matches!(waiting, [Move::Arrange(_)]), "{waiting:?}");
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
        main_controls_first: workspace.layout.main_controls_first,
        panels: workspace.layout.panels,
    }));
    let written = Written {
        workspace: workspace.id.clone(),
        moves: vec![change],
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

/// Restore Defaults, an edit and Done, after the Toolbar was customised: the Toolbar is the
/// bundled one again as well as the edit made, in the workspace shown and in its file.
#[test]
fn restore_defaults_then_an_edit_brings_the_toolbar_back() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-restore-edit");
    let id = harness.state().shell.workspace.shown.id.clone();
    let file = folder.0.join(format!("{id}.toml"));
    let bundled = harness.state().shell.workspace.shown.shown.toolbar.clone();
    let custom = vec!["export".to_owned()];
    let workspace = &mut harness.state_mut().shell.workspace;
    assert!(workspace.shown.apply(&Move::Toolbar(custom.clone())));
    assert_eq!(workspace.shown.shown.toolbar, custom);
    workspace.workspaces.keep(&workspace.shown);
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let mut window = host.draw(OperatingSystem::Nix);
    window
        .get_by_role_and_label(Role::Button, "Restore Defaults")
        .click();
    window.run();
    window
        .get_by_role_and_label(Role::Button, "+ Add Tab")
        .click();
    window.run();
    window.get_by_role_and_label(Role::Button, "Done").click();
    window.run();
    host.gone(None);
    harness.step();
    let files = &harness.state().shell.workspace.files;
    let waiting = files.pending(&id);
    assert!(
        matches!(waiting, [Move::Restore, Move::Arrange(_)]),
        "{waiting:?}"
    );
    assert_eq!(harness.state().shell.workspace.shown.shown.toolbar, bundled);
    written(&mut harness);
    let text = std::fs::read_to_string(&file).expect("the file is written");
    assert!(!text.contains("toolbar"), "{text}");
    assert!(text.contains("tab-1"), "{text}");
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
        main_controls_first: workspace.layout.main_controls_first,
        panels: workspace.layout.panels,
    };
    let written = Written {
        workspace: other.to_owned(),
        moves: vec![Move::Arrange(Box::new(arranged))],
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

/// The window's Main controls first switch.
fn switch<'w>(window: &'w egui_kittest::Harness<'static>) -> egui_kittest::Node<'w> {
    window.get_by_role_and_label(Role::Switch, "Main controls first")
}

/// The window's Main controls first row, then Done: the workspace's file says so once
/// written, the window's draft having held it until then; on a built-in workspace the row is
/// disabled and Done writes nothing.
#[test]
fn done_writes_main_controls_first_and_a_built_in_s_row_is_disabled() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-main-controls");
    // A built-in workspace's: disabled.
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let mut window = host.draw(OperatingSystem::Nix);
    assert!(switch(&window).accesskit_node().is_disabled());
    window.get_by_role_and_label(Role::Button, "Done").click();
    window.run();
    host.gone(None);
    harness.step();
    written(&mut harness);
    assert_eq!(folder.files(), Vec::<String>::new());
    // A person's own: on at first, turned off by the row, written at Done.
    street(&mut harness);
    assert!(harness.state().shell.workspace.shown.main_controls_first());
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let mut window = host.draw(OperatingSystem::Nix);
    assert!(!switch(&window).accesskit_node().is_disabled());
    switch(&window).click();
    window.run();
    window.get_by_role_and_label(Role::Button, "Done").click();
    window.run();
    host.gone(None);
    harness.step();
    written(&mut harness);
    let text = std::fs::read_to_string(folder.0.join("street.toml")).expect("written");
    assert!(text.contains("main_controls_first = false"), "{text}");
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
    operated(&mut harness);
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
    operated(&mut harness);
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

/// Steps the app's frames until `done`, which a thread's work, a file read or written,
/// brings a few frames after the dialog answered.
fn until(harness: &mut Harness<'static, Dialogged>, what: &str, done: impl Fn(&App) -> bool) {
    for _ in 0..500 {
        harness.step();
        if done(harness.state()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("{what}");
}

/// Counts the repaints other threads than the test's ask for, which the workspace files'
/// reads each ask for as they end ([`App::workspace_read`]'s thread, after it has sent
/// the file): a count of `reads` says that many files are read, whatever the machine's
/// speed. Set before the first file is chosen.
fn count_reads(ctx: &egui::Context) -> Arc<AtomicUsize> {
    let (reads, test) = (Arc::new(AtomicUsize::new(0)), std::thread::current().id());
    let counted = Arc::clone(&reads);
    ctx.set_repaint_observer(move |_| {
        if std::thread::current().id() != test {
            counted.fetch_add(1, Ordering::SeqCst);
        }
    });
    reads
}

/// Steps the app's frames until `reads` counts `done` files read, then two frames more,
/// in which the app takes in each file read, or, if it holds one back, does not.
fn after_reads(harness: &mut Harness<'static, Dialogged>, reads: &AtomicUsize, done: usize) {
    until(harness, "the files are read", |_| {
        reads.load(Ordering::SeqCst) >= done
    });
    harness.step();
    harness.step();
    // No other thread asked for a repaint, which would make the count say too much.
    assert_eq!(reads.load(Ordering::SeqCst), done);
}

/// The window open over the workspace shown, its ⋯'s item `item` chosen, and the app's
/// frame taking in what that asked.
fn from_options(harness: &mut Harness<'static, Dialogged>, host: &FakeHost, item: &str) {
    let mut window = host.draw(OperatingSystem::Nix);
    window
        .get_by_role_and_label(Role::Button, "Workspace options")
        .click();
    window.run();
    window.get_by_role_and_label(Role::MenuItem, item).click();
    window.run();
    harness.step();
}

/// A person's own workspace "Street", added to the app as New and Duplicate add one, made
/// of Complete with its own tools hidden, its panels placed, its Toolbar short and a tab
/// added, and shown.
fn street(harness: &mut Harness<'static, Dialogged>) -> Layout {
    let mut complete = crate::workspaces::Workspace::builtin_complete();
    for change in [
        Move::Hide { tool: "grain" },
        Move::Hide { tool: "vignetting" },
        Move::ToolsPanel(ToolsPanelPosition::Left),
        Move::Browser(BrowserPosition::Bottom),
    ] {
        assert!(complete.apply(&change), "{change:?}");
    }
    let mut layout = complete.copied("Street");
    layout.main_controls_first = true;
    layout.toolbar = Some(
        ["undo", "flexible-space", "export"]
            .map(String::from)
            .to_vec(),
    );
    let id = "street".to_owned();
    let ctx = harness.ctx.clone();
    let op = Op::Add { id, layout };
    let shell = &mut harness.state_mut().shell;
    shell.workspace_operated(Ticket::next(), op.clone(), &ctx);
    operated(harness);
    harness.state_mut().shell.switch_workspace("street");
    let Op::Add { layout, .. } = op else {
        unreachable!("an addition");
    };
    layout
}

/// A workspace exported to a file and imported back is one of the person's own with the
/// same tabs, tools, hidden tools, panels' places and Toolbar items, under a free name and a
/// fresh id, shown in the window, its file in the user data folder; the dialogs are the
/// system's, asked over the window.
#[test]
fn a_workspace_exported_and_imported_comes_back_as_one_of_the_person_s_own() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-share");
    let sent = crate::testing::settings::Folder::new("customise-workspace-shared");
    let layout = street(&mut harness);
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    from_options(&mut harness, &host, "Export Workspace…");
    let picks = harness.state().stand.person().picks.clone();
    let [dialogs::Pick::ExportWorkspace { file, text }] = &picks[..] else {
        panic!("one save dialog: {picks:?}");
    };
    assert_eq!(file, "Street.toml");
    let target = sent.0.join(file);
    harness.state().stand.person().answer = Some(Some(vec![target.clone()]));
    until(&mut harness, "the file is written", |_| target.exists());
    assert_eq!(&std::fs::read_to_string(&target).expect("the file"), text);
    // Cancelling a dialog writes nothing: the first of two exports.
    assert_eq!(sent.files(), ["Street.toml"]);
    from_options(&mut harness, &host, "Import Workspace…");
    let picks = harness.state().stand.person().picks.clone();
    assert!(matches!(
        picks.last(),
        Some(dialogs::Pick::ImportWorkspace(_))
    ));
    harness.state().stand.person().answer = Some(Some(vec![target]));
    until(&mut harness, "the workspace is imported", |app| {
        let listed = app.shell.workspace.workspaces.listed().iter();
        listed.into_iter().any(|listed| listed.id == "street-2")
    });
    written(&mut harness);
    assert_eq!(folder.files(), ["street-2.toml", "street.toml"]);
    let workspaces = &harness.state().shell.workspace.workspaces;
    let (original, _) = workspaces.open("street");
    let (copy, warnings) = workspaces.open("street-2");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(copy.layout.name.as_deref(), Some("Street 2"));
    assert!(!copy.builtin && copy.file && !copy.newer);
    assert_eq!(copy.shown, original.shown);
    assert_eq!(copy.layout.panels, original.layout.panels);
    assert!(original.main_controls_first() && copy.main_controls_first());
    assert_eq!(copy.layout.toolbar, layout.toolbar);
    assert!(
        copy.hides("grain") && copy.hides("vignetting"),
        "{:?}",
        copy.shown.hidden
    );
    assert_eq!(
        copy.layout.panels.browser,
        Some(BrowserPosition::Bottom),
        "{:?}",
        copy.layout.panels
    );
    // The window shows it, with no warning: the file named no tool this build lacks.
    let mut window = host.draw(OperatingSystem::Nix);
    window.run();
    let choice = window.get_by_role_and_label(Role::ComboBox, "Workspace");
    assert_eq!(choice.accesskit_node().value().as_deref(), Some("Street 2"));
    assert!(
        window
            .query_by_label_contains("this version doesn’t have")
            .is_none()
    );
    // The app lists it in View › Workspace, an action for it.
    let registry = &harness.state().shell.registry;
    assert!(registry.action(ActionId("workspace-street-2")).is_some());
}

/// A file that cannot be a workspace adds nothing, is told in an alert that names it and says
/// why, and is left where it is: not UTF-8, not TOML, no tab; a file that is not there.
#[test]
fn a_refused_file_adds_nothing_and_says_why() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-refused");
    let sent = crate::testing::settings::Folder::new("customise-workspace-refused-files");
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let before = harness.state().shell.workspace.workspaces.clone();
    let files = [
        ("binary.toml", vec![0xff, 0xfe, 0x00], "not UTF-8"),
        ("typed.toml", b"name = \"Oops".to_vec(), "not a workspace"),
        ("empty.toml", b"name = \"Odd\"\n".to_vec(), "lists no tab"),
    ];
    for (name, bytes, why) in files {
        let file = sent.0.join(name);
        std::fs::write(&file, &bytes).expect("a file");
        from_options(&mut harness, &host, "Import Workspace…");
        harness.state().stand.person().answer = Some(Some(vec![file.clone()]));
        until(&mut harness, "the alert is asked", |_| {
            !host.0.borrow().alerts.is_empty()
        });
        let asked = host.0.borrow().alerts.clone();
        assert!(asked[0].title.contains(name), "{}", asked[0].title);
        assert!(asked[0].message.contains(why), "{}", asked[0].message);
        assert_eq!(asked[0].buttons.len(), 1);
        answer_alert(&host, dialog_host::Answer::Pressed(0));
        host.0.borrow_mut().alerts.clear();
        harness.step();
        assert_eq!(std::fs::read(&file).expect("left alone"), bytes);
        written(&mut harness);
        assert_eq!(harness.state().shell.workspace.workspaces, before, "{name}");
        assert_eq!(folder.files(), Vec::<String>::new(), "{name}");
    }
    // A file that is no longer there when it is read.
    let gone = sent.0.join("gone.toml");
    from_options(&mut harness, &host, "Import Workspace…");
    harness.state().stand.person().answer = Some(Some(vec![gone]));
    until(&mut harness, "the alert is asked", |_| {
        !host.0.borrow().alerts.is_empty()
    });
    let asked = host.0.borrow().alerts.clone();
    assert!(asked[0].title.contains("gone.toml"), "{}", asked[0].title);
    assert_eq!(harness.state().shell.workspace.workspaces, before);
}

/// A file naming tools this version lacks is added, the tools left out, and the window's
/// warning button, beside the Workspace choice, names them in its tooltip, drawn until the
/// window closes; a file with a name another workspace has comes in numbered.
#[test]
fn the_tools_a_file_names_that_this_version_lacks_are_named_by_the_warning_button() {
    let (mut harness, host, _folder) = app_with_files("customise-workspace-lacking");
    let sent = crate::testing::settings::Folder::new("customise-workspace-lacking-files");
    let text = r#"
name = "Complete"

[[tabs]]
id = "adjust"

[order]
adjust = ["exposure", "retouch", "chromatic_aberrations"]
"#;
    let file = sent.0.join("elsewhere.toml");
    std::fs::write(&file, text).expect("a file");
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    from_options(&mut harness, &host, "Import Workspace…");
    harness.state().stand.person().answer = Some(Some(vec![file]));
    until(&mut harness, "the workspace is imported", |app| {
        let listed = app.shell.workspace.workspaces.listed().iter();
        listed.into_iter().any(|listed| listed.id == "complete-2")
    });
    let workspaces = &harness.state().shell.workspace.workspaces;
    let (copy, _) = workspaces.open("complete-2");
    assert_eq!(copy.layout.name.as_deref(), Some("Complete 2"));
    let shown: Vec<&str> = copy.shown.tabs.iter().flat_map(|tab| tab.tools()).collect();
    assert!(shown.contains(&"exposure"));
    assert!(!shown.contains(&"retouch"));
    let mut window = host.draw(OperatingSystem::Nix);
    window.run();
    let text = "Complete 2 names 2 tools this version doesn’t have, Retouch and Chromatic aberrations: they were left out";
    window.get_by_role_and_label(Role::Button, text);
    // Until the window closes: not in the next one.
    window.get_by_role_and_label(Role::Button, "Cancel").click();
    window.run();
    host.gone(None);
    harness.step();
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let window = host.draw(OperatingSystem::Nix);
    assert!(
        window
            .query_by_label_contains("this version doesn’t have")
            .is_none()
    );
}

/// What the window says where a workspace's file could not be made, moved or removed.
const NOT_DONE: &str = "The workspace’s file could not be changed";

/// A New Workspace… whose file cannot be made changes nothing in the app: the list, the
/// registry and the folder stay as they were, and the window keeps the name field open with
/// the reason; the same name asked again, the file now possible, is made.
#[test]
fn a_new_workspace_whose_file_fails_changes_nothing_and_says_why() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-new-fails");
    crate::workspaces::files::fail_next_write(&folder.0.join("new-workspace.toml"));
    made(&mut harness, &host, "New Workspace…", None);
    written(&mut harness);
    let state = harness.state();
    assert_eq!(state.shell.workspace.workspaces.listed().len(), 2);
    let registry = &state.shell.registry;
    assert!(
        registry
            .action(actions::workspace("new-workspace"))
            .is_none()
    );
    assert_eq!(folder.files(), Vec::<String>::new());
    let mut window = host.draw(OperatingSystem::Nix);
    window.run();
    assert!(window.query_by_label_contains(NOT_DONE).is_some());
    let field = window
        .get_all_by_role_and_label(Role::TextInput, "Name")
        .next();
    assert!(field.is_some(), "the name field stays");
    // Asked again, with the disk well, it is made.
    window.key_press(egui::Key::Enter);
    window.run();
    harness.step();
    operated(&mut harness);
    written(&mut harness);
    assert_eq!(folder.files(), ["new-workspace.toml"]);
    assert_eq!(harness.state().shell.workspace.workspaces.listed().len(), 3);
    assert!(
        (harness.state().shell.registry)
            .action(actions::workspace("new-workspace"))
            .is_some()
    );
}

/// A Duplicate Workspace… whose file cannot be made changes nothing either.
#[test]
fn a_copy_whose_file_fails_changes_nothing_and_says_why() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-copy-fails");
    let id = harness.state().shell.workspace.shown.id.clone();
    crate::workspaces::files::fail_next_write(&folder.0.join(format!("{id}-copy.toml")));
    made(&mut harness, &host, "Duplicate Workspace…", None);
    written(&mut harness);
    assert_eq!(harness.state().shell.workspace.workspaces.listed().len(), 2);
    assert_eq!(folder.files(), Vec::<String>::new());
    let mut window = host.draw(OperatingSystem::Nix);
    window.run();
    assert!(window.query_by_label_contains(NOT_DONE).is_some());
}

/// A Rename… whose file cannot be moved changes nothing: the workspace shown, its id, the
/// tab last shown in it, the list and the file stay, and the window says why.
#[test]
fn a_rename_whose_file_fails_changes_nothing_and_says_why() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-rename-fails");
    made(&mut harness, &host, "New Workspace…", None);
    cancelled(&mut harness, &host);
    harness.state_mut().shell.switch_workspace("new-workspace");
    let recents = &mut harness.state_mut().shell.recents;
    recents.set_tab("new-workspace", "tab-1");
    written(&mut harness);
    let before = std::fs::read_to_string(folder.0.join("new-workspace.toml")).expect("file");
    crate::workspaces::files::fail_next_write(&folder.0.join("new-workspace.toml"));
    made(&mut harness, &host, "Rename…", Some("Vows"));
    written(&mut harness);
    let state = harness.state();
    assert_eq!(state.shell.workspace.shown.id, "new-workspace");
    assert_eq!(state.shell.workspace.kept, "new-workspace");
    assert_eq!(state.shell.recents.tab("new-workspace"), Some("tab-1"));
    assert_eq!(state.shell.recents.tab("vows"), None);
    assert_eq!(state.shell.workspace_name(&harness.ctx), "New workspace");
    let ids: Vec<_> = (state.shell.workspace.workspaces.listed().iter())
        .map(|listed| listed.id.as_str())
        .collect();
    assert_eq!(ids, ["complete", "essentials", "new-workspace"]);
    assert!(
        state
            .shell
            .registry
            .action(actions::workspace("vows"))
            .is_none()
    );
    assert_eq!(folder.files(), ["new-workspace.toml"]);
    let after = std::fs::read_to_string(folder.0.join("new-workspace.toml")).expect("file");
    assert_eq!(after, before);
    let mut window = host.draw(OperatingSystem::Nix);
    window.run();
    assert!(window.query_by_label_contains(NOT_DONE).is_some());
}

/// A Delete… whose file cannot be removed changes nothing: the workspace stays listed and
/// shown, its file stays, and the window says why beside the Workspace choice.
#[test]
fn a_deletion_whose_file_fails_changes_nothing_and_says_why() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-delete-fails");
    made(&mut harness, &host, "New Workspace…", None);
    cancelled(&mut harness, &host);
    harness.state_mut().shell.switch_workspace("new-workspace");
    written(&mut harness);
    let before = std::fs::read_to_string(folder.0.join("new-workspace.toml")).expect("file");
    crate::workspaces::files::fail_next_write(&folder.0.join("new-workspace.toml"));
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
    answer_alert(&host, dialog_host::Answer::Pressed(0));
    harness.step();
    operated(&mut harness);
    written(&mut harness);
    let state = harness.state();
    assert_eq!(state.shell.workspace.shown.id, "new-workspace");
    assert_eq!(state.shell.workspace.workspaces.listed().len(), 3);
    assert_eq!(folder.files(), ["new-workspace.toml"]);
    let after = std::fs::read_to_string(folder.0.join("new-workspace.toml")).expect("file");
    assert_eq!(after, before);
    let mut window = host.draw(OperatingSystem::Nix);
    window.run();
    assert!(
        window
            .query_all_by_label_contains(NOT_DONE)
            .next()
            .is_some()
    );
    let choice = window.get_by_role_and_label(Role::ComboBox, "Workspace");
    assert_eq!(
        choice.accesskit_node().value().as_deref(),
        Some("New workspace")
    );
}

/// An Import Workspace… whose file cannot be made adds nothing and says why in an alert
/// that names the file.
#[test]
fn an_import_whose_file_fails_adds_nothing_and_says_why() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-import-fails");
    let sent = crate::testing::settings::Folder::new("customise-workspace-import-fails-files");
    let file = sent.0.join("elsewhere.toml");
    std::fs::write(&file, "name = \"Odd\"\n\n[[tabs]]\nid = \"adjust\"\n").expect("a file");
    crate::workspaces::files::fail_next_write(&folder.0.join("odd.toml"));
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let before = harness.state().shell.workspace.workspaces.clone();
    from_options(&mut harness, &host, "Import Workspace…");
    harness.state().stand.person().answer = Some(Some(vec![file]));
    until(&mut harness, "the alert is asked", |_| {
        !host.0.borrow().alerts.is_empty()
    });
    let asked = host.0.borrow().alerts.clone();
    assert!(
        asked[0].title.contains("elsewhere.toml"),
        "{}",
        asked[0].title
    );
    assert!(
        asked[0].message.contains("can’t save"),
        "{}",
        asked[0].message
    );
    assert_eq!(harness.state().shell.workspace.workspaces, before);
    assert_eq!(folder.files(), Vec::<String>::new());
}

/// The workspace "New workspace" made and shown, as a person's own, with the app's frame
/// having taken it in and its tab last shown remembered.
fn made_and_shown(harness: &mut Harness<'static, Dialogged>, host: &FakeHost) {
    made(harness, host, "New Workspace…", None);
    cancelled(harness, host);
    harness.state_mut().shell.switch_workspace("new-workspace");
    let recents = &mut harness.state_mut().shell.recents;
    recents.set_tab("new-workspace", "tab-1");
    written(harness);
}

/// Whether the button `name` of the window drawn is disabled.
fn button_disabled(window: &egui_kittest::Harness<'static>, name: &str) -> bool {
    let node = window.get_by_role_and_label(Role::Button, name);
    node.accesskit_node().is_disabled()
}

/// While a rename's file is not yet done the window takes no other input: Done and the
/// layout's controls are disabled, a click on Done closes nothing and writes nothing under
/// the old id; once the file is done they are enabled again and Done writes the arrangement
/// under the new id.
#[test]
fn done_waits_for_a_rename_whose_file_is_not_yet_done() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-rename-pending");
    made_and_shown(&mut harness, &host);
    harness.state_mut().shell.workspace.files.holding = true;
    made(&mut harness, &host, "Rename…", Some("Vows"));
    let mut window = host.draw(OperatingSystem::Nix);
    window.run();
    assert!(button_disabled(&window, "Done"));
    assert!(button_disabled(&window, "+ Add Tab"));
    window.get_by_role_and_label(Role::Button, "Done").click();
    window.run();
    harness.step();
    assert_eq!(open(&host), Some("customise-workspace"));
    assert!(harness.state().shell.workspace.files.pending_workspaces() == 0);
    // The disk catches up: the rename lands and the window takes input again.
    harness.state_mut().shell.workspace.files.holding = false;
    operated(&mut harness);
    let mut window = host.draw(OperatingSystem::Nix);
    window.run();
    assert!(!button_disabled(&window, "Done"));
    window
        .get_by_role_and_label(Role::Button, "+ Add Tab")
        .click();
    window.run();
    window.get_by_role_and_label(Role::Button, "Done").click();
    window.run();
    harness.step();
    written(&mut harness);
    assert_eq!(folder.files(), ["vows.toml"]);
    let text = std::fs::read_to_string(folder.0.join("vows.toml")).expect("file");
    assert!(text.contains("tab-2"), "{text}");
}

/// A new workspace whose file lands after the window was closed and opened again is in the
/// app's list, its file made, but is not taken into the new window: its draft stays as it
/// was, on the workspace it opened on.
#[test]
fn a_workspace_made_after_the_window_closed_is_not_taken_into_the_next_one() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-stale-new");
    harness.state_mut().shell.workspace.files.holding = true;
    made(&mut harness, &host, "New Workspace…", None);
    cancelled(&mut harness, &host);
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    harness.state_mut().shell.workspace.files.holding = false;
    operated(&mut harness);
    let state = harness.state();
    assert_eq!(state.shell.workspace.workspaces.listed().len(), 3);
    let mut window = host.draw(OperatingSystem::Nix);
    window.run();
    let choice = window.get_by_role_and_label(Role::ComboBox, "Workspace");
    assert_eq!(
        choice.accesskit_node().value().as_deref(),
        Some("Complete (built in)")
    );
    written(&mut harness);
    assert_eq!(folder.files(), ["new-workspace.toml"]);
}

/// A rename that lands after the window was closed and opened again moves the new window's
/// draft to the renamed workspace too, so its Done writes the arrangement there, not to the
/// workspace a missing id would fall back to.
#[test]
fn a_rename_after_the_window_closed_follows_into_the_next_one() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-stale-rename");
    made_and_shown(&mut harness, &host);
    harness.state_mut().shell.workspace.files.holding = true;
    made(&mut harness, &host, "Rename…", Some("Vows"));
    cancelled(&mut harness, &host);
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    harness.state_mut().shell.workspace.files.holding = false;
    operated(&mut harness);
    let mut window = host.draw(OperatingSystem::Nix);
    window.run();
    window
        .get_by_role_and_label(Role::Button, "+ Add Tab")
        .click();
    window.run();
    window.get_by_role_and_label(Role::Button, "Done").click();
    window.run();
    harness.step();
    written(&mut harness);
    assert_eq!(folder.files(), ["vows.toml"]);
    let text = std::fs::read_to_string(folder.0.join("vows.toml")).expect("file");
    assert!(text.contains("tab-2"), "{text}");
}

/// A rename that fails after the window was closed and opened again does not put its reason
/// in the new window's name field.
#[test]
fn a_failure_after_the_window_closed_is_not_said_in_the_next_one() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-stale-fails");
    made_and_shown(&mut harness, &host);
    crate::workspaces::files::fail_next_write(&folder.0.join("new-workspace.toml"));
    harness.state_mut().shell.workspace.files.holding = true;
    made(&mut harness, &host, "Rename…", Some("Vows"));
    cancelled(&mut harness, &host);
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    from_options(&mut harness, &host, "New Workspace…");
    harness.state_mut().shell.workspace.files.holding = false;
    operated(&mut harness);
    let mut window = host.draw(OperatingSystem::Nix);
    window.run();
    assert!(window.query_by_label_contains(NOT_DONE).is_none());
    let field = window.get_all_by_role_and_label(Role::TextInput, "Name");
    assert_eq!(field.count(), 2, "the workspace’s name and the tab’s");
    assert_eq!(folder.files(), ["new-workspace.toml"]);
}

/// A second import of a file of the same name, asked while the first is awaiting its file,
/// waits for it and takes the next name and id, rather than asking for the first's.
#[test]
fn a_second_import_of_the_same_name_waits_for_the_first() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-import-twice");
    let sent = crate::testing::settings::Folder::new("customise-workspace-import-twice-files");
    let file = sent.0.join("odd.toml");
    std::fs::write(&file, "name = \"Odd\"\n\n[[tabs]]\nid = \"adjust\"\n").expect("a file");
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let reads = count_reads(&harness.ctx);
    harness.state_mut().shell.workspace.files.holding = true;
    from_options(&mut harness, &host, "Import Workspace…");
    harness.state().stand.person().answer = Some(Some(vec![file.clone()]));
    until(&mut harness, "the first import is asked", |app| {
        !app.workspace_importing.is_empty()
    });
    from_options(&mut harness, &host, "Import Workspace…");
    harness.state().stand.person().answer = Some(Some(vec![file]));
    // The second file read and, were it not held, asked.
    after_reads(&mut harness, &reads, 2);
    assert_eq!(harness.state().workspace_importing.len(), 1);
    harness.state_mut().shell.workspace.files.holding = false;
    until(&mut harness, "both are imported", |app| {
        app.shell.workspace.workspaces.listed().len() == 4
    });
    written(&mut harness);
    assert_eq!(folder.files(), ["odd-2.toml", "odd.toml"]);
    assert!(host.0.borrow().alerts.is_empty());
}

/// A workspace file named `name` in `folder`, as another computer's export would be.
fn workspace_file(folder: &Folder, name: &str) -> std::path::PathBuf {
    let file = folder.0.join(format!("{name}.toml"));
    let text = format!("name = \"{name}\"\n\n[[tabs]]\nid = \"adjust\"\n");
    std::fs::write(&file, text).expect("a file");
    file
}

/// The window open, its ⋯'s Import Workspace… chosen and `file` answered, as the person's
/// next pick.
fn import_chosen(harness: &mut Harness<'static, Dialogged>, host: &FakeHost, file: &Path) {
    from_options(harness, host, "Import Workspace…");
    harness.state().stand.person().answer = Some(Some(vec![file.to_owned()]));
}

/// The name the window's Workspace choice shows.
fn shown_workspace(host: &FakeHost) -> String {
    let mut window = host.draw(OperatingSystem::Nix);
    window.run();
    let choice = window.get_by_role_and_label(Role::ComboBox, "Workspace");
    choice.accesskit_node().value().unwrap_or_default()
}

/// Three imports chosen while the first one's file is still being written are all taken in,
/// each in its turn: a file read while another is awaited is queued, never replaced by the
/// next, so none goes missing without an alert.
#[test]
fn three_imports_while_the_first_is_written_all_arrive() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-import-thrice");
    let sent = Folder::new("customise-workspace-import-thrice-files");
    let files = ["First", "Second", "Third"].map(|name| workspace_file(&sent, name));
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let reads = count_reads(&harness.ctx);
    harness.state_mut().shell.workspace.files.holding = true;
    import_chosen(&mut harness, &host, &files[0]);
    until(&mut harness, "the first import is asked", |app| {
        !app.workspace_importing.is_empty()
    });
    for (read, file) in [(2, &files[1]), (3, &files[2])] {
        import_chosen(&mut harness, &host, file);
        // The file chosen and read while the first is awaited.
        after_reads(&mut harness, &reads, read);
    }
    harness.state_mut().shell.workspace.files.holding = false;
    until(&mut harness, "all three are imported", |app| {
        app.shell.workspace.workspaces.listed().len() == 5
    });
    written(&mut harness);
    assert_eq!(folder.files(), ["first.toml", "second.toml", "third.toml"]);
    assert!(host.0.borrow().alerts.is_empty());
    assert_eq!(shown_workspace(&host), "Third");
}

/// Two refused files chosen while an import's file is written are each told in an alert of
/// its own, in turn: the second is read only once the first's alert has gone.
#[test]
fn two_refused_files_queued_behind_an_import_are_each_told() {
    let (mut harness, host, _folder) = app_with_files("customise-workspace-refused-queued");
    let sent = Folder::new("customise-workspace-refused-queued-files");
    let good = workspace_file(&sent, "First");
    let refused = ["one.toml", "two.toml"].map(|name| {
        let file = sent.0.join(name);
        std::fs::write(&file, b"name = \"Oops").expect("a file");
        file
    });
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let reads = count_reads(&harness.ctx);
    harness.state_mut().shell.workspace.files.holding = true;
    import_chosen(&mut harness, &host, &good);
    until(&mut harness, "the first import is asked", |app| {
        !app.workspace_importing.is_empty()
    });
    for (read, file) in [(2, &refused[0]), (3, &refused[1])] {
        import_chosen(&mut harness, &host, file);
        // The file chosen and read while the first is awaited.
        after_reads(&mut harness, &reads, read);
    }
    harness.state_mut().shell.workspace.files.holding = false;
    for name in ["one.toml", "two.toml"] {
        until(&mut harness, "the alert is asked", |_| {
            !host.0.borrow().alerts.is_empty()
        });
        // Frames go on while the alert is up, as the app's do.
        for _ in 0..10 {
            harness.step();
        }
        let asked = host.0.borrow().alerts.clone();
        assert_eq!(asked.len(), 1, "{name}");
        assert!(asked[0].title.contains(name), "{}", asked[0].title);
        answer_alert(&host, dialog_host::Answer::Pressed(0));
        host.0.borrow_mut().alerts.clear();
        harness.step();
    }
}

/// A New Workspace… asked again in a window opened after the first was closed, before the
/// first's file fails, is the new window's own: the first's failure is no answer to it, and
/// the window keeps holding its input until its own file is done.
#[test]
fn a_failure_of_an_equal_request_of_a_closed_window_is_not_the_next_one_s() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-equal-requests");
    crate::workspaces::files::fail_next_write(&folder.0.join("new-workspace.toml"));
    harness.state_mut().shell.workspace.files.holding = true;
    made(&mut harness, &host, "New Workspace…", None);
    cancelled(&mut harness, &host);
    asked(&mut harness, &host, "New Workspace…", None);
    let mut window = host.draw(OperatingSystem::Nix);
    window.run();
    assert!(button_disabled(&window, "Done"), "asked");
    // The disk catches up, an answer a frame: the first New fails, the second is made.
    let files = &mut harness.state_mut().shell.workspace.files;
    (files.holding, files.one_at_a_time) = (false, true);
    operated(&mut harness);
    let mut window = host.draw(OperatingSystem::Nix);
    window.run();
    assert!(window.query_by_label_contains(NOT_DONE).is_none());
    assert!(button_disabled(&window, "Done"), "still awaiting its file");
    operated(&mut harness);
    let mut window = host.draw(OperatingSystem::Nix);
    window.run();
    assert!(window.query_by_label_contains(NOT_DONE).is_none());
    assert!(!button_disabled(&window, "Done"));
    written(&mut harness);
    assert_eq!(folder.files(), ["new-workspace.toml"]);
    assert_eq!(harness.state().shell.workspace.workspaces.listed().len(), 3);
}

/// An import written after its window was closed is not taken into a window opened since
/// that asked an import of its own: the window takes in only the answer to its own request,
/// its edits made meanwhile kept until then.
#[test]
fn an_import_of_a_closed_window_is_not_taken_into_one_that_imports_too() {
    let (mut harness, host, folder) = app_with_files("customise-workspace-import-closed");
    let sent = Folder::new("customise-workspace-import-closed-files");
    let (old, new) = (workspace_file(&sent, "Old"), workspace_file(&sent, "New"));
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let reads = count_reads(&harness.ctx);
    harness.state_mut().shell.workspace.files.holding = true;
    import_chosen(&mut harness, &host, &old);
    until(&mut harness, "the first import is asked", |app| {
        !app.workspace_importing.is_empty()
    });
    cancelled(&mut harness, &host);
    press_action(&mut harness, ActionId::CUSTOMISE_WORKSPACE);
    let mut window = host.draw(OperatingSystem::Nix);
    window
        .get_by_role_and_label(Role::Button, "+ Add Tab")
        .click();
    window.run();
    import_chosen(&mut harness, &host, &new);
    after_reads(&mut harness, &reads, 2);
    // The first file is done: the new window is still on the workspace it opened on, with
    // the tab it added.
    harness.state_mut().shell.workspace.files.holding = false;
    operated(&mut harness);
    assert_eq!(harness.state().shell.workspace.workspaces.listed().len(), 3);
    assert_eq!(shown_workspace(&host), "Complete (built in)");
    let window = host.draw(OperatingSystem::Nix);
    let tabs = window.get_all_by_label("New tab").count();
    assert_eq!(tabs, 1, "the tab added is kept");
    // Its own import then comes in, as the one the window shows.
    until(&mut harness, "its own import is done", |app| {
        app.shell.workspace.workspaces.listed().len() == 4
    });
    assert_eq!(shown_workspace(&host), "New");
    written(&mut harness);
    assert_eq!(folder.files(), ["new.toml", "old.toml"]);
}
