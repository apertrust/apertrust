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

//! Expand All Tools and Collapse All Tools, in the tab bar's menu and the Tools panel's ⋮.

use super::*;
use crate::testing::actions::registry;

/// Every tool of the tab `id`, as the shell's layout lists it, pinned first.
fn tools_of(shell: &Shell, id: &str) -> Vec<&'static str> {
    let at = shell.workspace.shown.position(id).unwrap();
    shell.workspace.shown.tab(at).unwrap().tools().collect()
}

/// Whether each tool of the tab `id` has its section open.
fn sections_of(shell: &Shell, id: &str) -> Vec<bool> {
    let tools = tools_of(shell, id);
    let open = |tool: &&str| shell.section_open(crate::declaration(tool).unwrap());
    tools.iter().map(open).collect()
}

/// ⋮ opened, and its item `name` chosen.
fn choose_in_options(harness: &mut Harness<'_, ToolsPanel>, name: &str) {
    harness.get_by_label("Tab options").click();
    harness.run();
    harness.get_by_role_and_label(Role::MenuItem, name).click();
    harness.run();
}

/// The Complete workspace's tools panel, on Adjust, with Exposure open and the rest of
/// Adjust and of Effects as they begin.
fn adjust_with_one_open(folder: &crate::testing::settings::Folder) -> Harness<'static, ToolsPanel> {
    let mut harness = tools_panel(folder);
    let shell = &mut harness.state_mut().shell;
    shell.workspace.sections.insert("exposure".to_owned(), true);
    harness.run();
    harness
}

/// ⋮'s Expand All Tools opens every section of the tab shown, the pinned Scopes and the
/// utilities among them, and Collapse All Tools closes them; no other tab's section
/// changes (decision 96).
#[test]
fn the_options_open_and_close_every_section_of_the_tab_shown_alone() {
    let folder = crate::testing::settings::Folder::new("expand-all-options");
    let mut harness = adjust_with_one_open(&folder);
    let shell = &mut harness.state_mut().shell;
    shell.workspace.sections.insert("grain".to_owned(), true);
    shell
        .workspace
        .sections
        .insert("vignetting".to_owned(), false);
    assert_eq!(shown_id(shell), "adjust");
    assert!(tools_of(shell, "adjust").contains(&"scopes"));
    choose_in_options(&mut harness, "Expand All Tools");
    let shell = &harness.state().shell;
    assert!(sections_of(shell, "adjust").iter().all(|open| *open));
    // Effects keeps its own: Grain open, Vignetting closed.
    assert!(shell.section_open(crate::declaration("grain").unwrap()));
    assert!(!shell.section_open(crate::declaration("vignetting").unwrap()));
    choose_in_options(&mut harness, "Collapse All Tools");
    let shell = &harness.state().shell;
    assert!(sections_of(shell, "adjust").iter().all(|open| !*open));
    assert!(shell.section_open(crate::declaration("grain").unwrap()));
    // Kept as the sections are, for the next run.
    assert_eq!(shell.workspace.sections.get("exposure"), Some(&false));
}

/// Opening every section ignores Open one processing tool at a time, which would close
/// all but one.
#[test]
fn expand_all_tools_ignores_open_one_processing_tool_at_a_time() {
    let folder = crate::testing::settings::Folder::new("expand-all-single");
    let mut harness = adjust_with_one_open(&folder);
    harness.state_mut().shell.workspace.single_tool = true;
    choose_in_options(&mut harness, "Expand All Tools");
    let shell = &harness.state().shell;
    let open = sections_of(shell, "adjust");
    assert!(open.len() > 2 && open.iter().all(|open| *open), "{open:?}");
}

/// Each item is disabled where the tab has nothing to do, its tooltip saying why: Expand
/// All Tools where every section is open, Collapse All Tools where every one is closed.
#[test]
fn each_item_is_disabled_where_there_is_nothing_to_do_saying_why() {
    let folder = crate::testing::settings::Folder::new("expand-all-disabled");
    let mut harness = adjust_with_one_open(&folder);
    for tool in tools_of(&harness.state().shell, "adjust") {
        let shell = &mut harness.state_mut().shell;
        shell.workspace.sections.insert(tool.to_owned(), true);
    }
    harness.run();
    harness.get_by_label("Tab options").click();
    harness.run();
    let expand = harness.get_by_role_and_label(Role::MenuItem, "Expand All Tools");
    assert!(expand.accesskit_node().is_disabled());
    expand.hover();
    harness.run();
    harness.get_by_label("Every tool in this tab is open");
    let collapse = harness.get_by_role_and_label(Role::MenuItem, "Collapse All Tools");
    assert!(!collapse.accesskit_node().is_disabled());
    harness.key_press(Key::Escape);
    harness.run();
    choose_in_options(&mut harness, "Collapse All Tools");
    harness.get_by_label("Tab options").click();
    harness.run();
    let collapse = harness.get_by_role_and_label(Role::MenuItem, "Collapse All Tools");
    assert!(collapse.accesskit_node().is_disabled());
    collapse.hover();
    harness.run();
    harness.get_by_label("Every tool in this tab is closed");
    let expand = harness.get_by_role_and_label(Role::MenuItem, "Expand All Tools");
    assert!(!expand.accesskit_node().is_disabled());
}

/// A right-click on another tab's icon opens the menu for that tab: its sections open or
/// close, the tab shown and its sections as they were; on the bar's empty end it acts on
/// the tab shown, and each item is disabled by the tab it is for, not the tab shown.
#[test]
fn the_menu_opened_on_a_tab_s_icon_acts_on_that_tab() {
    let folder = crate::testing::settings::Folder::new("expand-all-icon");
    let mut harness = adjust_with_one_open(&folder);
    let before = sections_of(&harness.state().shell, "adjust");
    let shell = &mut harness.state_mut().shell;
    for tool in tools_of(shell, "effects") {
        shell.workspace.sections.insert(tool.to_owned(), false);
    }
    harness.run();
    let effects = harness.get_by_role_and_label(Role::Tab, "Effects").rect();
    right_click_at(&mut harness, effects.center());
    // Effects has every section closed: Collapse All Tools has nothing to do there, though
    // Adjust, shown, has Exposure open.
    let collapse = harness.get_by_role_and_label(Role::MenuItem, "Collapse All Tools");
    assert!(collapse.accesskit_node().is_disabled());
    harness
        .get_by_role_and_label(Role::MenuItem, "Expand All Tools")
        .click();
    harness.run();
    let shell = &harness.state().shell;
    assert_eq!(shown_id(shell), "adjust");
    assert!(sections_of(shell, "effects").iter().all(|open| *open));
    assert_eq!(sections_of(shell, "adjust"), before);
    // The empty end of the bar: the tab shown.
    let adjust = harness.get_by_role_and_label(Role::Tab, "Adjust").rect();
    let options = harness.get_by_label("Tab options").rect();
    right_click_at(
        &mut harness,
        egui::pos2(options.left() - 8.0, adjust.center().y),
    );
    harness
        .get_by_role_and_label(Role::MenuItem, "Collapse All Tools")
        .click();
    harness.run();
    let shell = &harness.state().shell;
    assert!(sections_of(shell, "adjust").iter().all(|open| !*open));
    // Effects keeps its own, but for Scopes, which every editing tab shows as one section.
    let own = tools_of(shell, "effects")
        .into_iter()
        .filter(|tool| *tool != "scopes");
    for tool in own {
        assert!(
            shell.section_open(crate::declaration(tool).unwrap()),
            "{tool}"
        );
    }
}

/// The empty space under the tab's last tool offers the two items too, after Add Tool ▸
/// and a line, for the tab shown.
#[test]
fn the_empty_space_under_the_tools_offers_both_items() {
    let folder = crate::testing::settings::Folder::new("expand-all-space");
    let mut harness = adjust_with_one_open(&folder);
    right_click_at(&mut harness, egui::pos2(200.0, 2900.0));
    let top = |label| {
        let item = harness.get_by_role_and_label(Role::MenuItem, label);
        item.rect().top()
    };
    assert!(top("Add Tool") < top("Expand All Tools"));
    assert!(top("Expand All Tools") < top("Collapse All Tools"));
    harness
        .get_by_role_and_label(Role::MenuItem, "Expand All Tools")
        .click();
    harness.run();
    let shell = &harness.state().shell;
    assert!(sections_of(shell, "adjust").iter().all(|open| *open));
}

/// On the Hidden tab the menu opens, with the two items and no Add Tool ▸, and acts on
/// the hidden tools; a tab still to come opens none.
#[test]
fn the_hidden_tab_has_the_two_items_and_no_add_tool() {
    let folder = crate::testing::settings::Folder::new("expand-all-hidden");
    let mut harness = adjust_with_one_open(&folder);
    harness.state_mut().shell.workspace.show_hidden = true;
    harness.state_mut().shell.choose_hidden();
    harness.run();
    let hidden = harness.get_by_role_and_label(Role::Tab, "Hidden").rect();
    right_click_at(&mut harness, hidden.center());
    assert!(harness.query_by_label("Add Tool").is_none());
    harness
        .get_by_role_and_label(Role::MenuItem, "Expand All Tools")
        .click();
    harness.run();
    let shell = &harness.state().shell;
    let tools: Vec<&str> = shell.workspace.shown.hidden_tab().tools().collect();
    assert!(!tools.is_empty());
    for tool in tools {
        assert!(
            shell.section_open(crate::declaration(tool).unwrap()),
            "{tool}"
        );
    }
    let detail = harness.get_by_role_and_label(Role::Tab, "Detail").rect();
    right_click_at(&mut harness, detail.center());
    assert!(
        harness
            .query_by_role_and_label(Role::Menu, "Tools panel tabs")
            .is_none()
    );
}

/// While Find Tool… is open the keys act on the tools it lists, for the search alone: the
/// tab beneath comes back as it was.
#[test]
fn while_find_tool_is_open_the_actions_act_on_the_tools_found_alone() {
    let folder = crate::testing::settings::Folder::new("expand-all-find");
    let mut harness = adjust_with_one_open(&folder);
    let ctx = harness.ctx.clone();
    let shell = &mut harness.state_mut().shell;
    let before = shell.workspace.sections.clone();
    shell.toggle_find();
    let search = shell.workspace.find.as_mut().unwrap();
    search.text = "e".to_owned();
    search.refresh(&Translator::new(Locale::EnGb));
    let found: Vec<&str> = search.found().tools().collect();
    assert!(found.len() > 1);
    let state = shell.state(&ctx, false, false);
    let id = ActionId::EXPAND_ALL_TOOLS;
    assert!(registry().action(id).unwrap().can_run(&state));
    shell.run(id, &state, &ctx, &[]);
    let search = shell.workspace.find.as_ref().unwrap();
    assert!(found.iter().all(|tool| search.opened.contains(*tool)));
    assert_eq!(shell.workspace.sections, before);
    let state = shell.state(&ctx, false, false);
    shell.run(ActionId::COLLAPSE_ALL_TOOLS, &state, &ctx, &[]);
    let search = shell.workspace.find.as_ref().unwrap();
    assert!(search.opened.is_empty());
    assert_eq!(shell.workspace.sections, before);
}

/// Collapse All Tools turns off the picker of a tool it closes, as the tool's own close
/// does (decision 104); the keys find no default.
#[test]
fn collapse_all_tools_turns_off_the_picker_of_a_tool_it_closes() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    let shell = &mut harness.state_mut().shell;
    shell
        .workspace
        .sections
        .insert("white_balance".to_owned(), true);
    assert_eq!(shown_id(shell), "adjust");
    harness.run();
    spot_on(&mut harness);
    assert_eq!(harness.state().mirror.pickers.active(), Some(SPOT_PICKER));
    harness.state_mut().forget_sent();
    // Expand All Tools closes nothing.
    harness.get_by_label("Tab options").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Expand All Tools")
        .click();
    harness.run();
    assert_eq!(offs(&mut harness), 0);
    harness.get_by_label("Tab options").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Collapse All Tools")
        .click();
    harness.run();
    assert!(
        !harness
            .state()
            .shell
            .section_open(processing("white_balance"))
    );
    assert_eq!(offs(&mut harness), 1);
}

/// Both actions are in the registry with no default key, so Settings gives each one.
#[test]
fn the_two_actions_have_no_default_key() {
    for id in [ActionId::EXPAND_ALL_TOOLS, ActionId::COLLAPSE_ALL_TOOLS] {
        let action = registry().action(id).unwrap();
        assert!(action.keys.is_empty(), "{id:?}");
    }
}

/// The tab bar's menu on Effects with its two items after Add Tool ▸, and the Tools panel's
/// ⋮, in the dark and light themes.
#[test]
fn the_menus_are_photographed() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, name) in [(Builtin::Dark, "dark"), (Builtin::Light, "light")] {
        let folder = crate::testing::settings::Folder::new("expand-all-snapshot");
        let size = egui::vec2(560.0, 520.0);
        let mut harness = tools_panel_in(&folder, size, which);
        let shell = &mut harness.state_mut().shell;
        let effects = shell.workspace.shown.position("effects").unwrap();
        shell.choose_tab(effects);
        shell.workspace.sections.insert("grain".to_owned(), true);
        harness.run();
        let effects = harness.get_by_role_and_label(Role::Tab, "Effects").rect();
        right_click_at(&mut harness, effects.center());
        harness.snapshot(format!("tab-bar-expand-all-{name}"));
        results.extend(harness.take_snapshot_results());
        harness.key_press(Key::Escape);
        harness.run();
        harness.get_by_label("Tab options").click();
        harness.run();
        harness.snapshot(format!("tools-panel-options-expand-all-{name}"));
        results.extend(harness.take_snapshot_results());
    }
}
