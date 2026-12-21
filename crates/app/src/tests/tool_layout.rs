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

//! The tools' layout: hidden tools, moves, the tools' options and Add Tool.

use apertrust_ui::testing::harness;

use super::*;
use crate::shell::hidden_change;
use crate::testing::actions::registry;

/// Show Hidden Tools (decision 96): a checked action, kept app-wide in settings; on,
/// the Hidden tab shows last and is chosen, holding the workspace's hidden tools; off,
/// it goes and the tab shown before it is shown again. Kept on, a start on the Hidden
/// tab opens there again; another tab chosen, the Hidden tab stays and its own action
/// chooses it again.
#[test]
fn show_hidden_tools_shows_the_hidden_tab_last_and_chooses_it() {
    let ctx = egui::Context::default();
    let folder = crate::testing::settings::Folder::new("show-hidden");
    let mut shell = essentials(&folder, false);
    let adjust = shell.workspace.shown.position("adjust").expect("Adjust");
    assert_eq!(shell.workspace.panel_tab, adjust);
    let state = shell.state(&ctx, false, false);
    let shows = state.checked.contains(ActionId::SHOW_HIDDEN_TOOLS);
    assert_eq!((state.hidden_tab, shows), (None, false));
    let show = registry().action(ActionId::SHOW_HIDDEN_TOOLS).unwrap();
    assert_eq!(show.checked(&state), Some(false));
    let hidden_tab = registry().action(ActionId::PANEL_TAB_HIDDEN).unwrap();
    assert!(!hidden_tab.enabled(&state));
    shell.run(ActionId::SHOW_HIDDEN_TOOLS, &state, &ctx, &[]);
    assert_eq!(shown_id(&shell), workspaces::HIDDEN);
    let hidden = shell.shown_tab().unwrap();
    assert_eq!(hidden.order, shell.workspace.shown.shown.hidden);
    assert!(hidden.holds("soften") && !hidden.holds("exposure"));
    assert!(!hidden.holds(export::ID));
    let state = shell.state(&ctx, false, false);
    let shows = state.checked.contains(ActionId::SHOW_HIDDEN_TOOLS);
    assert_eq!((state.hidden_tab, shows), (Some(true), true));
    assert_eq!(show.checked(&state), Some(true));
    assert_eq!(hidden_tab.checked(&state), Some(true));
    let adjust_item = registry().action(ActionId::PANEL_TABS[adjust]).unwrap();
    assert_eq!(adjust_item.checked(&state), Some(false));
    assert!(shell.to_settings(&ctx).show_hidden);
    assert_eq!(kept_tab(&shell), Some(workspaces::HIDDEN));
    // Off: the tab shown before it.
    shell.run(ActionId::SHOW_HIDDEN_TOOLS, &state, &ctx, &[]);
    assert_eq!(shown_id(&shell), "adjust");
    assert_eq!(kept_tab(&shell), Some("adjust"));
    let state = shell.state(&ctx, false, false);
    let shows = state.checked.contains(ActionId::SHOW_HIDDEN_TOOLS);
    assert_eq!((state.hidden_tab, shows), (None, false));
    assert!(!shell.to_settings(&ctx).show_hidden);
    // On again, then History chosen: the Hidden tab stays, chosen again by its action.
    shell.run(ActionId::SHOW_HIDDEN_TOOLS, &state, &ctx, &[]);
    let history = shell.workspace.shown.position("history").unwrap();
    let state = shell.state(&ctx, false, false);
    shell.run(ActionId::PANEL_TABS[history], &state, &ctx, &[]);
    assert_eq!(shown_id(&shell), "history");
    let state = shell.state(&ctx, false, false);
    assert_eq!(state.hidden_tab, Some(false));
    assert!(hidden_tab.enabled(&state));
    shell.run(ActionId::PANEL_TAB_HIDDEN, &state, &ctx, &[]);
    assert_eq!(shown_id(&shell), workspaces::HIDDEN);
    // Off with another tab shown leaves that tab.
    shell.run(ActionId::PANEL_TABS[history], &state, &ctx, &[]);
    let state = shell.state(&ctx, false, false);
    shell.run(ActionId::SHOW_HIDDEN_TOOLS, &state, &ctx, &[]);
    assert_eq!(shown_id(&shell), "history");
    // Kept on, with the Hidden tab last shown: the next start opens on it, with the tab
    // it opens on behind it.
    shell.run(ActionId::SHOW_HIDDEN_TOOLS, &state, &ctx, &[]);
    shell.recents.flush();
    let settings = shell.to_settings(&ctx);
    let again = essentials(&folder, settings.show_hidden);
    assert_eq!(shown_id(&again), workspaces::HIDDEN);
    assert_eq!(again.workspace.panel_tab, adjust);
    // Kept off, it opens on the tab it opens on.
    let off = essentials(&folder, false);
    assert_eq!(shown_id(&off), "adjust");
    // The Complete workspace hides Tones and the Info tool.
    let mut shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Nix);
    shell.open_workspace(workspaces::Workspace::builtin_complete());
    let state = shell.state(&ctx, false, false);
    assert_eq!(state.hidden_tab, Some(false));
    shell.run(ActionId::PANEL_TAB_HIDDEN, &state, &ctx, &[]);
    assert_eq!(shown_id(&shell), workspaces::HIDDEN);
    assert_eq!(shell.shown_tab().unwrap().order, ["tones", info::ID]);
}

/// What reveals a tool reveals a hidden one in the Hidden tab, shown for the moment
/// while Show Hidden Tools is off, its section open, until another tab is chosen
/// (decision 96): History's Shift-click on a hidden tool's step. A tool in a tab is
/// revealed there.
#[test]
fn a_hidden_tool_a_history_line_opens_is_revealed_in_the_hidden_tab() {
    let ctx = egui::Context::default();
    let folder = crate::testing::settings::Folder::new("reveal-hidden");
    let mut shell = essentials(&folder, false);
    shell.reveal("soften", &ctx);
    assert_eq!(shown_id(&shell), workspaces::HIDDEN);
    assert!(
        shell.section_open(
            &apertrust_tools::processing::soften::Soften
                .definition()
                .tool
        )
    );
    assert!(shell.revealing());
    let state = shell.state(&ctx, false, false);
    let shows = state.checked.contains(ActionId::SHOW_HIDDEN_TOOLS);
    assert_eq!((state.hidden_tab, shows), (Some(true), false));
    // For the moment: not kept as the tab last shown, nor Show Hidden Tools turned on.
    assert_eq!(kept_tab(&shell), None);
    assert!(!shell.to_settings(&ctx).show_hidden);
    shell.workspace.reveal = None;
    shell.reveal("exposure", &ctx);
    assert_eq!(shown_id(&shell), "adjust");
    assert_eq!(shell.state(&ctx, false, false).hidden_tab, None);
    // With Show Hidden Tools on, the Hidden tab is there already, and chosen.
    let mut shell = essentials(&folder, true);
    shell.reveal("soften", &ctx);
    assert_eq!(shown_id(&shell), workspaces::HIDDEN);
    shell.reveal("exposure", &ctx);
    assert_eq!(shell.state(&ctx, false, false).hidden_tab, Some(false));
}

/// The dot's rule (decision 96): the hidden processing tools the mirror reports
/// edited, a switched tool on or a control off the photo's default, in the Hidden tab's
/// order, while the Hidden tab does not show; none for a tool in a tab, and none while
/// the Hidden tab shows. The mirror never names a utility among the edited tools.
#[test]
fn the_dot_names_the_hidden_tools_that_change_the_photo() {
    use crate::testing::mirror::photo;
    let folder = crate::testing::settings::Folder::new("hidden-dot");
    let mut shell = essentials(&folder, false);
    let mut mirror = crate::testing::mirror::mirror();
    assert!(shell.hidden_changing(mirror.edited()).is_empty());
    // Each named edited, a switched one on too, as the session reports a tool moved.
    let edited = |tools: &[&str]| {
        let mut values = photo_values(0.0, 2);
        for state in &mut values.tools {
            state.edited = tools.contains(&state.tool);
            let switched = (apertrust_tools::TOOLS.iter())
                .any(|tool| tool.definition().tool.id == state.tool && tool.definition().switched);
            state.enabled |= switched && state.edited;
        }
        values
    };
    mirror.apply(Event::Opened(photo(1)));
    mirror.apply(Event::Values(edited(&["exposure"])));
    assert_eq!(mirror.edited(), ["exposure"]);
    assert!(shell.hidden_changing(mirror.edited()).is_empty());
    mirror.apply(Event::Values(edited(&[
        "exposure",
        "soften",
        "highlight_reconstruction",
    ])));
    assert_eq!(
        shell.hidden_changing(mirror.edited()),
        ["highlight_reconstruction", "soften"]
    );
    let ctx = egui::Context::default();
    apertrust_ui::set_locale(&ctx, Locale::EnGb);
    assert_eq!(
        hidden_change(&ctx, &shell.hidden_changing(mirror.edited())),
        "Hidden tools change this photo: Highlight reconstruction, Soften"
    );
    // The Hidden tab shown, for the moment or kept: no dot.
    shell.reveal("soften", &ctx);
    assert!(shell.hidden_changing(mirror.edited()).is_empty());
    shell.choose_tab(0);
    assert_eq!(shell.hidden_changing(mirror.edited()).len(), 2);
    let state = shell.state(&ctx, false, false);
    shell.run(ActionId::SHOW_HIDDEN_TOOLS, &state, &ctx, &[]);
    assert!(shell.hidden_changing(mirror.edited()).is_empty());
    // Every tool edited: the mirror names tools alone, never a utility.
    let all: Vec<&str> = workspaces::known();
    mirror.apply(Event::Values(edited(&all)));
    for utility in apertrust_tools::utility::UTILITIES {
        assert!(!mirror.edited().contains(&utility.tool.id));
    }
    // The photo closed: nothing changes it.
    mirror.closing();
    assert!(mirror.edited().is_empty());
}

/// A hidden switched tool turned off holding values changes nothing, so the dot names
/// none (decision 115); turned on again, it names it.
#[test]
fn the_dot_leaves_out_a_hidden_tool_turned_off_with_its_values() {
    use crate::testing::mirror::photo;
    let folder = crate::testing::settings::Folder::new("hidden-dot-off");
    let shell = essentials(&folder, false);
    let mut mirror = crate::testing::mirror::mirror();
    let vignette = |on: bool| {
        let mut values = photo_values(0.0, 2);
        let state = (values.tools.iter_mut())
            .find(|state| state.tool == "soften")
            .unwrap();
        assert!(!state.always_on);
        (state.edited, state.enabled) = (true, on);
        values
    };
    mirror.apply(Event::Opened(photo(1)));
    mirror.apply(Event::Values(vignette(false)));
    assert!(shell.hidden_changing(mirror.edited()).is_empty());
    mirror.apply(Event::Values(vignette(true)));
    assert_eq!(shell.hidden_changing(mirror.edited()), ["soften"]);
}

/// A hidden tool on by default changes the photo while the edit holds it off, at its
/// defaults too, so the dot names it (decision 96's rule, decision 115); at Original,
/// where the history leaves it not applied but the edit does not hold it off, it does
/// not.
#[test]
fn the_dot_names_a_hidden_tool_on_by_default_turned_off() {
    use crate::testing::mirror::photo;
    let folder = crate::testing::settings::Folder::new("hidden-dot-on-by-default");
    let mut shell = essentials(&folder, false);
    // Exposure hidden, as Remove Tool leaves it.
    shell.workspace.shown.shown.hidden.push("exposure");
    let mut mirror = crate::testing::mirror::mirror();
    let exposure = |enabled: bool, off: bool| {
        let mut values = photo_values(0.0, 2);
        let state = (values.tools.iter_mut())
            .find(|state| state.tool == "exposure")
            .unwrap();
        assert!(!state.always_on);
        (state.edited, state.enabled, state.off) = (false, enabled, off);
        values
    };
    mirror.apply(Event::Opened(photo(1)));
    mirror.apply(Event::Values(exposure(true, false)));
    assert!(shell.hidden_changing(mirror.edited()).is_empty());
    mirror.apply(Event::Values(exposure(false, true)));
    assert_eq!(shell.hidden_changing(mirror.edited()), ["exposure"]);
    mirror.apply(Event::Values(exposure(false, false)));
    assert!(shell.hidden_changing(mirror.edited()).is_empty());
}

/// The Tools panel's ⋮ holds Show Hidden Tools, then the tab bar's own items; its dot
/// says which hidden tools change the photo, as ⋮'s tooltip and description and the
/// item's tip, and Show Hidden Tools there shows the Hidden tab, which draws them,
/// usable, the dot gone (decision 96).
#[test]
fn the_tools_panel_s_options_show_hidden_tools_and_carry_the_dot() {
    use crate::testing::mirror::photo;
    let folder = crate::testing::settings::Folder::new("panel-hidden-dot");
    let mut harness = tools_panel(&folder);
    let (workspace, _) = workspaces::Workspaces::builtin().open(workspaces::ESSENTIALS);
    harness.state_mut().shell.open_workspace(workspace);
    let mut values = photo_values(0.0, 2);
    for state in &mut values.tools {
        state.edited = state.tool == "soften";
        state.enabled |= state.tool == "soften";
    }
    let mirror = &mut harness.state_mut().mirror;
    mirror.apply(Event::Opened(photo(1)));
    mirror.apply(Event::Values(values));
    harness.run();
    let says = "Hidden tools change this photo: Soften";
    let options = harness.get_by_role_and_label(Role::Button, "Tab options");
    assert_eq!(
        options.accesskit_node().description().as_deref(),
        Some(says)
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Tab, "Hidden")
            .is_none()
    );
    harness.get_by_label("Tab options").click();
    harness.run();
    let item = harness.get_by_label("Show Hidden Tools");
    assert!(!item.accesskit_node().is_disabled());
    // Show Hidden Tools first, then the tab bar's own items.
    let top = |label: &str| harness.get_by_label(label).rect().top();
    let item = top("Show Hidden Tools");
    assert!(item < top("Show Tab Names"));
    // Its tip says it too, beside the live region that said it as the dot appeared.
    assert_eq!(harness.query_all_by_label(says).count(), 1);
    harness.get_by_label("Show Hidden Tools").hover();
    harness.run();
    assert_eq!(harness.query_all_by_label(says).count(), 2);
    harness.get_by_label("Show Hidden Tools").click();
    harness.run();
    harness.run();
    assert!(harness.state().shell.workspace.show_hidden);
    let tab = harness.get_by_role_and_label(Role::Tab, "Hidden");
    let on = Some(egui::accesskit::Toggled::True);
    assert_eq!(tab.accesskit_node().toggled(), on);
    let options = harness.get_by_role_and_label(Role::Button, "Tab options");
    assert_ne!(
        options.accesskit_node().description().as_deref(),
        Some(says)
    );
    assert_eq!(harness.query_all_by_label(says).count(), 0);
    // The hidden tools, drawn as anywhere: Soften's section and its reset.
    harness.get_by_role_and_label(Role::Button, "Soften");
    let reset = harness.get_by_role_and_label(Role::Button, "Reset Soften");
    assert!(!reset.accesskit_node().is_disabled());
    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Exposure")
            .is_none()
    );
    // A click on Adjust, then on the Hidden tab, chooses each.
    harness.get_by_role_and_label(Role::Tab, "Adjust").click();
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Exposure");
    harness.get_by_role_and_label(Role::Tab, "Hidden").click();
    harness.run();
    assert_eq!(shown_id(&harness.state().shell), workspaces::HIDDEN);
}

/// ⋮'s Workspace ▸, after Show Hidden Tools, is View › Workspace's list: the one shown
/// checked, and a choice there switches as the menu's does (decision 96).
#[test]
fn the_tools_panel_s_options_switch_workspaces() {
    let folder = crate::testing::settings::Folder::new("panel-workspaces");
    let mut harness = tools_panel(&folder);
    harness
        .state_mut()
        .shell
        .open_workspace(workspaces::Workspace::builtin_complete());
    harness.run();
    harness.get_by_label("Tab options").click();
    harness.run();
    let top = |label: &str| harness.get_by_label(label).rect().top();
    assert!(top("Show Hidden Tools") < top("Workspace"));
    assert!(top("Workspace") < top("Show Tab Names"));
    harness.get_by_label("Workspace").click();
    harness.run();
    let default = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Complete");
    let on = Some(egui::accesskit::Toggled::True);
    assert_eq!(default.accesskit_node().toggled(), on);
    harness.get_by_label("Essentials").click();
    harness.run();
    assert_eq!(
        harness.state().shell.workspace.shown.id,
        workspaces::ESSENTIALS
    );
}

/// Where `--conf` sets `tools_panel.show_hidden` for the run, Show Hidden Tools cannot
/// change it, as the settings store refuses the change: ⋮'s item is disabled, saying
/// why, as a Settings row does, and running it changes nothing (decision 43).
#[test]
fn show_hidden_tools_given_by_conf_cannot_be_turned_off() {
    let folder = crate::testing::settings::Folder::new("show-hidden-given");
    let given = settings::overrides(&["tools_panel.show_hidden=true".to_owned()]).unwrap();
    let (keeper, settings) = Keeper::open_with(folder.storage(), &given);
    let mut harness = tools_panel(&folder);
    let mut shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    shell.workspace.show_hidden_given =
        keeper.overridden(&settings::registry::TOOLS_PANEL_SHOW_HIDDEN);
    harness.state_mut().shell = shell;
    harness.run();
    let ctx = egui::Context::default();
    let state = harness.state().shell.state(&ctx, false, false);
    let shows = state.checked.contains(ActionId::SHOW_HIDDEN_TOOLS);
    assert!(shows && !state.can.contains(ActionId::SHOW_HIDDEN_TOOLS));
    let show = registry().action(ActionId::SHOW_HIDDEN_TOOLS).unwrap();
    assert!(!show.enabled(&state));
    harness
        .state_mut()
        .shell
        .run(ActionId::SHOW_HIDDEN_TOOLS, &state, &ctx, &[]);
    assert!(harness.state().shell.workspace.show_hidden);
    harness.get_by_role_and_label(Role::Tab, "Hidden");
    harness.get_by_label("Tab options").click();
    harness.run();
    let item = harness.get_by_label("Show Hidden Tools");
    assert!(item.accesskit_node().is_disabled());
    item.hover();
    harness.run();
    harness.get_by_label("Set by --conf for this run");
}

/// The Complete workspace's Hidden tab, shown, says it holds nothing once Tones and the
/// Info tool, its two hidden tools, are in a tab.
#[test]
fn the_hidden_tab_with_nothing_hidden_says_so() {
    let folder = crate::testing::settings::Folder::new("panel-hidden-empty");
    let mut harness = tools_panel(&folder);
    for tool in ["tones", info::ID] {
        let shown = workspaces::Move::ToTab {
            tool,
            from: None,
            to: "photos".to_owned(),
        };
        assert!(harness.state_mut().shell.workspace.shown.apply(&shown));
    }
    harness.state_mut().shell.workspace.show_hidden = true;
    harness.run();
    harness.get_by_role_and_label(Role::Tab, "Hidden").click();
    harness.run();
    harness.get_by_label("No hidden tools in this workspace.");
}

/// The tab bar with the Hidden tab shown and chosen, and with the dot on ⋮, in the dark
/// and light themes (decision 96): Essentials at the Tools panel's 320 points.
#[test]
fn the_hidden_tab_and_the_dot() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, name) in [(Builtin::Dark, "dark"), (Builtin::Light, "light")] {
        for show_hidden in [true, false] {
            let folder = crate::testing::settings::Folder::new("hidden-snapshot");
            let mut shell = essentials(&folder, show_hidden);
            if show_hidden {
                shell.choose_hidden();
            }
            let mut harness = harness()
                .with_size(egui::vec2(320.0, 64.0))
                .with_context_setup(move |ctx| {
                    apertrust_ui::install(ctx, Theme::builtin(which));
                })
                .build_ui_state(
                    |ui, shell: &mut Shell| {
                        let ctx = ui.ctx().clone();
                        let panel = theme(&ctx).colors.panel;
                        ui.painter().rect_filled(ui.max_rect(), 0.0, panel);
                        let state = shell.state(&ctx, true, false);
                        let changing = shell.hidden_changing(&["exposure", "vignetting"]);
                        let _ = shell.tab_bar(ui, &state, &changing);
                    },
                    shell,
                );
            harness.run();
            let what = if show_hidden { "tab" } else { "dot" };
            harness.snapshot(format!("tools-panel-hidden-{what}-{name}"));
            results.extend(harness.take_snapshot_results());
        }
    }
}

/// The Effects tab's scrolling list.
fn effects_order(harness: &Harness<'_, ToolsPanel>) -> Vec<&'static str> {
    let shell = &harness.state().shell;
    let effects = shell.workspace.shown.position("effects").unwrap();
    shell.workspace.shown.tab(effects).unwrap().order.clone()
}

/// A rocker's click (decision 115) is queued for the polite live region, its tool
/// named; a control's change says nothing.
#[test]
fn a_rocker_s_click_is_said_politely() {
    let ctx = egui::Context::default();
    apertrust_ui::install(&ctx, Theme::default());
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
    let set = Change::Set {
        tool: "vignetting",
        control: "brightness",
        value: ControlValue::Number(-0.2),
        done: true,
    };
    shell.say_change(&set, &ctx);
    assert!(shell.workspace.to_say.is_empty());
    for (on, said) in [
        (true, "Vignetting applied"),
        (false, "Vignetting turned off"),
    ] {
        let enable = Change::Enable {
            tool: "vignetting",
            on,
        };
        shell.say_change(&enable, &ctx);
        assert_eq!(shell.workspace.announced, said);
        assert_eq!(
            shell.workspace.to_say.back().map(String::as_str),
            Some(said)
        );
    }
    assert_eq!(shell.workspace.to_say.len(), 2);
}

/// The polite live region that says where the last move took a tool.
fn announced(harness: &Harness<'_, ToolsPanel>) -> String {
    let said = harness.state().shell.workspace.announced.clone();
    let live = harness.get_by_role_and_label(Role::Status, &said);
    let polite = Some(egui::accesskit::Live::Polite);
    assert_eq!(live.accesskit_node().data().live(), polite);
    said
}

/// Alt+↑ and Alt+↓ on a focused header move it one place in its list, nothing at an
/// end, and screen readers hear where it went; the header keeps the focus, and nothing
/// reaches the session (decisions 83 and 96).
#[test]
fn alt_arrows_move_a_focused_header_in_its_list() {
    let folder = crate::testing::settings::Folder::new("layout-alt-arrows");
    let mut harness = effects_tab(&folder);
    let before = effects_order(&harness);
    assert_eq!(before[0], "vignetting");
    harness
        .get_by_role_and_label(Role::Button, "Vignetting")
        .focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowDown);
    harness.run();
    let after = effects_order(&harness);
    assert_eq!(after[..2], [before[1], "vignetting"]);
    let of = before.len() + 1;
    assert_eq!(
        announced(&harness),
        format!("Vignetting moved to 3 of {of} in Effects")
    );
    let header = harness.get_by_role_and_label(Role::Button, "Vignetting");
    assert!(header.accesskit_node().is_focused());
    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowUp);
    harness.run();
    assert_eq!(effects_order(&harness), before);
    // At the top, nothing moves.
    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowUp);
    harness.run();
    assert_eq!(effects_order(&harness), before);
    // An arrow alone is not the header's.
    harness.key_press(Key::ArrowDown);
    harness.run();
    assert_eq!(effects_order(&harness), before);
    assert!(harness.state().commands().is_empty());
}

/// The registry's layout actions act on the section whose header has the focus, and
/// none can run while no header has it (decisions 83 and 96).
#[test]
fn the_layout_s_actions_act_on_the_focused_header() {
    let folder = crate::testing::settings::Folder::new("layout-registry");
    let mut harness = effects_tab(&folder);
    let ctx = harness.ctx.clone();
    let state = harness.state().shell.state(&ctx, false, false);
    assert_eq!(state.section, None);
    for id in [ActionId::SECTION_PIN, ActionId::SECTION_HIDE] {
        assert!(!registry().action(id).unwrap().enabled(&state), "{}", id.0);
    }
    harness.get_by_role_and_label(Role::Button, "Grain").focus();
    harness.run();
    let state = harness.state().shell.state(&ctx, false, false);
    let placing = state.section.expect("Grain's header has the focus");
    assert!(!placing.hidden && !placing.pinned && placing.up && placing.removable);
    let shell = &mut harness.state_mut().shell;
    shell.run(ActionId::SECTION_PIN, &state, &ctx, &[]);
    let effects = shell.workspace.shown.position("effects").unwrap();
    assert_eq!(
        shell.workspace.shown.tab(effects).unwrap().pinned,
        ["scopes", "grain"]
    );
    assert_eq!(shell.workspace.announced, "Grain pinned in Effects");
    let photos = shell.workspace.shown.position("photos").unwrap();
    let to_photos = ActionId::SECTION_MOVE_TO_TAB[photos];
    let state = shell.state(&ctx, false, false);
    shell.run(to_photos, &state, &ctx, &[]);
    assert!(shell.workspace.shown.tab(photos).unwrap().holds("grain"));
    assert!(!shell.workspace.shown.tab(effects).unwrap().holds("grain"));
    assert_eq!(shell.workspace.announced, "Grain moved to Photos");
    // Its header gone from the tab shown, the focus goes to the Photos tab's icon.
    assert_eq!(shell.workspace.focus_tab, Some(photos));
    harness.run();
    let photos_tab = harness.get_by_role_and_label(Role::Tab, "Photos");
    assert!(photos_tab.accesskit_node().is_focused());
}

/// What the layout's actions can do to a tool, where it is (decisions 83, 90 and 96):
/// in a tab, every move but to its own tab, one already holding it or one that cannot
/// be chosen; Export never removed; hidden, only a move to a tab.
#[test]
fn the_layout_s_actions_run_where_they_can() {
    let folder = crate::testing::settings::Folder::new("layout-available");
    let mut shell = essentials(&folder, false);
    let ctx = egui::Context::default();
    let state = |shell: &Shell, tool| State {
        section: shell.placing(tool),
        ..shell.state(&ctx, false, false)
    };
    let can = |state: &State, id: ActionId| registry().action(id).unwrap().enabled(state);
    let photos = shell.workspace.shown.position("photos").unwrap();
    let adjust = shell.workspace.shown.position("adjust").unwrap();
    let history = shell.workspace.shown.position("history").unwrap();
    let exposure = state(&shell, "exposure");
    assert!(can(&exposure, ActionId::SECTION_PIN));
    assert!(can(&exposure, ActionId::SECTION_HIDE));
    assert!(!can(&exposure, ActionId::SECTION_SHOW));
    assert!(can(&exposure, ActionId::SECTION_MOVE_TO_TAB[photos]));
    assert!(!can(&exposure, ActionId::SECTION_MOVE_TO_TAB[adjust]));
    assert!(can(&exposure, ActionId::SECTION_MOVE_TO_TAB[history]));
    assert!(
        !can(&exposure, ActionId::SECTION_MOVE_TO_TAB[6]),
        "no seventh tab"
    );
    // Export stays in every workspace.
    let export = state(&shell, export::ID);
    assert!(!can(&export, ActionId::SECTION_HIDE));
    assert!(can(&export, ActionId::SECTION_PIN));
    // Hidden: only to a tab.
    let hidden_tool = state(&shell, "highlight_reconstruction");
    assert!(hidden_tool.section.unwrap().hidden);
    for id in [
        ActionId::SECTION_PIN,
        ActionId::SECTION_HIDE,
        ActionId::SECTION_MOVE_UP,
        ActionId::SECTION_MOVE_DOWN,
    ] {
        assert!(!can(&hidden_tool, id), "{}", id.0);
    }
    assert!(can(&hidden_tool, ActionId::SECTION_SHOW));
    assert!(can(&hidden_tool, ActionId::SECTION_MOVE_TO_TAB[adjust]));
    // A modal dialog over the window: none.
    let modal = State {
        modal: true,
        ..exposure
    };
    assert!(!can(&modal, ActionId::SECTION_PIN));
    // Shown in its first default tab the workspace has, else the first tab: Raw, its default,
    // is no tab of Essentials.
    shell.run_on_section(
        "highlight_reconstruction",
        ActionId::SECTION_SHOW,
        &hidden_tool,
        &ctx,
    );
    assert!(
        shell
            .workspace
            .shown
            .tab(photos)
            .unwrap()
            .holds("highlight_reconstruction")
    );
    assert_eq!(
        shell.workspace.announced,
        "Highlight reconstruction shown in Photos"
    );
    // In the Complete workspace, a disabled tab takes nothing.
    shell.open_workspace(workspaces::Workspace::builtin_complete());
    let detail = shell.workspace.shown.position("detail").unwrap();
    let grain = state(&shell, "grain");
    assert!(!can(&grain, ActionId::SECTION_MOVE_TO_TAB[detail]));
}

/// Screen readers' actions on a header are the layout's that can do something where the
/// tool is, each running as its action (decisions 83 and 96): in a tab, Move Tool Down
/// at the top, Pin Tool and Remove Tool; hidden, Show Tool in Tab alone. Each move is
/// said in the live region.
#[test]
fn screen_readers_move_a_tool_from_its_header() {
    use egui::accesskit::{Action, ActionData, ActionRequest};
    let folder = crate::testing::settings::Folder::new("layout-screen-readers");
    let mut harness = effects_tab(&folder);
    let custom = |harness: &Harness<'_, ToolsPanel>| -> Vec<(i32, String)> {
        let header = harness.get_by_role_and_label(Role::Button, "Vignetting");
        let node = header.accesskit_node();
        let actions = node.data().custom_actions().iter();
        actions.map(|a| (a.id, a.description.clone())).collect()
    };
    let named = |actions: Vec<(i32, String)>| -> Vec<String> {
        actions.into_iter().map(|(_, words)| words).collect()
    };
    assert_eq!(
        named(custom(&harness)),
        ["Move Tool Down", "Pin Tool", "Remove Tool"]
    );
    let request = |harness: &mut Harness<'_, ToolsPanel>, words: &str| {
        let actions = custom(harness);
        let (id, _) = actions.iter().find(|(_, w)| w == words).unwrap();
        let header = harness.get_by_role_and_label(Role::Button, "Vignetting");
        let (target, tree) = header.accesskit_node().locate();
        harness.event(egui::Event::AccessKitActionRequest(ActionRequest {
            action: Action::CustomAction,
            target_tree: tree,
            target_node: target,
            data: Some(ActionData::CustomAction(*id)),
        }));
        harness.run();
        harness.run();
    };
    request(&mut harness, "Pin Tool");
    assert_eq!(announced(&harness), "Vignetting pinned in Effects");
    assert_eq!(
        named(custom(&harness)),
        ["Move Tool Up", "Unpin Tool", "Remove Tool"]
    );
    request(&mut harness, "Remove Tool");
    assert_eq!(announced(&harness), "Vignetting hidden");
    assert!(harness.state().shell.workspace.shown.hides("vignetting"));
    harness.state_mut().shell.choose_hidden();
    harness.run();
    assert_eq!(named(custom(&harness)), ["Show Tool in Tab"]);
    request(&mut harness, "Show Tool in Tab");
    assert_eq!(announced(&harness), "Vignetting shown in Effects");
    assert!(!harness.state().shell.workspace.shown.hides("vignetting"));
    assert!(harness.state().commands().is_empty());
}

/// Alt+↓ then Alt+↑ in one frame on the first header take it down and back, in the order
/// they came (decision 83).
#[test]
fn two_moves_in_a_frame_go_in_their_order() {
    let folder = crate::testing::settings::Folder::new("layout-two-moves");
    let mut harness = effects_tab(&folder);
    let before = effects_order(&harness);
    harness
        .get_by_role_and_label(Role::Button, "Vignetting")
        .focus();
    harness.run();
    for key in [Key::ArrowDown, Key::ArrowUp] {
        harness.event(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::ALT,
        });
    }
    harness.run();
    assert_eq!(effects_order(&harness), before);
    // Both ran: the last said where Up took it back to, second after Scopes.
    let of = before.len() + 1;
    assert_eq!(
        harness.state().shell.workspace.announced,
        format!("Vignetting moved to 2 of {of} in Effects")
    );
}

/// The registry's Move Tool Down then Move Tool Up, bound and pressed in one frame on the
/// top header, each run as the section then is: down and back. Up alone at the top does
/// nothing (decision 83).
#[test]
fn bound_moves_in_one_frame_see_each_other() {
    let folder = crate::testing::settings::Folder::new("layout-bound-moves");
    let mut harness = effects_tab(&folder);
    let before = effects_order(&harness);
    harness
        .get_by_role_and_label(Role::Button, "Vignetting")
        .focus();
    harness.run();
    let ctx = harness.ctx.clone();
    // The frame's state, read once before its keys run, the top header unable to rise.
    let state = harness.state().shell.state(&ctx, false, false);
    assert!(!state.section.unwrap().up);
    let shell = &mut harness.state_mut().shell;
    shell.run(ActionId::SECTION_MOVE_UP, &state, &ctx, &[]);
    assert!(shell.workspace.announced.is_empty());
    shell.run(ActionId::SECTION_MOVE_DOWN, &state, &ctx, &[]);
    shell.run(ActionId::SECTION_MOVE_UP, &state, &ctx, &[]);
    let of = before.len() + 1;
    assert_eq!(
        shell.workspace.announced,
        format!("Vignetting moved to 2 of {of} in Effects")
    );
    assert_eq!(effects_order(&harness), before);
}

/// A bound Pin Tool acts on the header with the focus as it runs: after a key that took
/// the focus elsewhere in the same frame, F6 say, on nothing; with the header still
/// focused, on it.
#[test]
fn a_bound_pin_acts_on_the_header_focused_as_it_runs() {
    let folder = crate::testing::settings::Folder::new("layout-pin-after-f6");
    let mut harness = effects_tab(&folder);
    harness.get_by_role_and_label(Role::Button, "Grain").focus();
    harness.run();
    let ctx = harness.ctx.clone();
    // The frame's state, read before its keys run, Grain's header focused.
    let state = harness.state().shell.state(&ctx, false, false);
    assert!(state.section.is_some());
    let effects = harness
        .state()
        .shell
        .workspace
        .shown
        .position("effects")
        .unwrap();
    let pinned = |harness: &Harness<'_, ToolsPanel>| {
        let shell = &harness.state().shell;
        shell.workspace.shown.tab(effects).unwrap().pinned.clone()
    };
    // F6 moved the focus to another region before Pin ran.
    harness.get_by_role_and_label(Role::Tab, "Photos").focus();
    harness.run();
    let shell = &mut harness.state_mut().shell;
    shell.run(ActionId::SECTION_PIN, &state, &ctx, &[]);
    assert_eq!(pinned(&harness), ["scopes"]);
    // Back on Grain's header, Pin pins it.
    harness.get_by_role_and_label(Role::Button, "Grain").focus();
    harness.run();
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    shell.run(ActionId::SECTION_PIN, &state, &ctx, &[]);
    assert_eq!(pinned(&harness), ["scopes", "grain"]);
}

/// Pinned or unpinned, a tool's header is drawn in its other list, and the focus follows
/// it there, as it follows a tool to another tab.
#[test]
fn the_focus_follows_a_tool_pinned_and_unpinned() {
    let folder = crate::testing::settings::Folder::new("layout-pin-focus");
    let mut harness = effects_tab(&folder);
    harness.get_by_role_and_label(Role::Button, "Grain").focus();
    harness.run();
    let ctx = harness.ctx.clone();
    for _ in 0..2 {
        let state = harness.state().shell.state(&ctx, false, false);
        let shell = &mut harness.state_mut().shell;
        shell.run(ActionId::SECTION_PIN, &state, &ctx, &[]);
        harness.run();
        harness.run();
        let header = harness.get_by_role_and_label(Role::Button, "Grain");
        assert!(header.accesskit_node().is_focused());
        assert_eq!(harness.state().shell.focused_section(&ctx), Some("grain"));
    }
    let effects = harness
        .state()
        .shell
        .workspace
        .shown
        .position("effects")
        .unwrap();
    let tab = harness.state().shell.workspace.shown.tab(effects).unwrap();
    assert_eq!(tab.pinned, ["scopes"]);
}

/// A tool moved to another tab no longer counts as the one with the focus, so a bound
/// Pin later in the frame acts on nothing; after a move within its list it still does,
/// so the reorder keys go on working.
#[test]
fn a_tool_moved_away_is_no_longer_the_focused_one() {
    let folder = crate::testing::settings::Folder::new("layout-moved-away");
    let mut harness = effects_tab(&folder);
    harness.get_by_role_and_label(Role::Button, "Grain").focus();
    harness.run();
    let ctx = harness.ctx.clone();
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    shell.run(ActionId::SECTION_MOVE_DOWN, &state, &ctx, &[]);
    shell.run(ActionId::SECTION_MOVE_DOWN, &state, &ctx, &[]);
    assert_eq!(shell.focused_section(&ctx), Some("grain"));
    let photos = shell.workspace.shown.position("photos").unwrap();
    shell.run(ActionId::SECTION_MOVE_TO_TAB[photos], &state, &ctx, &[]);
    assert!(shell.workspace.shown.tab(photos).unwrap().holds("grain"));
    assert_eq!(shell.focused_section(&ctx), None);
    shell.run(ActionId::SECTION_PIN, &state, &ctx, &[]);
    assert_eq!(
        shell.workspace.shown.tab(photos).unwrap().pinned,
        [collections::ID]
    );
}

/// A tool unpinned in a list scrolled down has its header, at the list's top, scrolled
/// into view as it takes the focus.
#[test]
fn an_unpinned_tool_s_header_is_scrolled_into_view() {
    let folder = crate::testing::settings::Folder::new("layout-unpin-reveal");
    let mut harness = tools_panel_in(&folder, egui::vec2(560.0, 320.0), Builtin::default());
    let shell = &mut harness.state_mut().shell;
    shell.workspace.files = workspaces::Files::new(folder.0.join("workspaces"));
    let effects = shell.workspace.shown.position("effects").unwrap();
    shell.choose_tab(effects);
    // Each tool open, so the list is taller than the panel.
    for tool in shell.workspace.shown.tab(effects).unwrap().order.clone() {
        shell.set_section_open(tool, true);
    }
    harness.run();
    let last = *effects_order(&harness).last().unwrap();
    let title = tool_panel::tool_title(&translator(&harness.ctx), last);
    harness
        .get_by_role_and_label(Role::Button, &title)
        .scroll_to_me();
    harness.run();
    // Under the tab bar, where the sections start.
    let top = harness.get_by_role(Role::TabList).rect().bottom();
    let first = harness.get_by_role_and_label(Role::Button, "Vignetting");
    assert!(first.rect().top() < top, "the list is scrolled down");
    let ctx = harness.ctx.clone();
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    shell.run_on_section(scopes::ID, ActionId::SECTION_PIN, &state, &ctx);
    harness.run();
    harness.run();
    assert_eq!(effects_order(&harness)[0], scopes::ID);
    let scopes = harness.get_by_role_and_label(Role::Button, "Scopes");
    assert!(scopes.accesskit_node().is_focused());
    assert!(
        scopes.rect().top() >= top,
        "{:?} under {top}",
        scopes.rect()
    );
}

/// A section revealed after a move in the same frame, as a History line reveals one,
/// wins over the header the move asked the focus for, in the same tab too: it takes no
/// focus and nothing scrolls back to it.
#[test]
fn a_reveal_wins_over_a_move_s_focus() {
    let folder = crate::testing::settings::Folder::new("layout-pin-then-reveal");
    let mut harness = effects_tab(&folder);
    let ctx = harness.ctx.clone();
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    shell.run_on_section("grain", ActionId::SECTION_PIN, &state, &ctx);
    assert_eq!(shell.workspace.focus_section, Some("grain"));
    shell.reveal("vignetting", &ctx);
    assert_eq!(shell.workspace.focus_section, None);
    harness.run();
    harness.run();
    assert_eq!(harness.state().shell.workspace.reveal_header, None);
    let grain = harness.get_by_role_and_label(Role::Button, "Grain");
    assert!(!grain.accesskit_node().is_focused());
}

/// A tab chosen after Unpin Tool in the same frame cancels the focus the move asked
/// for: Scopes unpinned in Effects, then Adjust chosen, Adjust's own Scopes header takes
/// none.
#[test]
fn a_tab_chosen_after_a_pin_cancels_its_focus() {
    let folder = crate::testing::settings::Folder::new("layout-pin-then-tab");
    let mut harness = effects_tab(&folder);
    let ctx = harness.ctx.clone();
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    shell.run_on_section(scopes::ID, ActionId::SECTION_PIN, &state, &ctx);
    assert_eq!(shell.workspace.focus_section, Some(scopes::ID));
    let adjust = shell.workspace.shown.position("adjust").unwrap();
    shell.run(ActionId::PANEL_TABS[adjust], &state, &ctx, &[]);
    assert_eq!(shell.workspace.panel_tab, adjust);
    assert_eq!(shell.workspace.focus_section, None);
    harness.run();
    harness.run();
    let scopes = harness.get_by_role_and_label(Role::Button, "Scopes");
    assert!(!scopes.accesskit_node().is_focused());
}

/// F6 after a bound Pin in the same frame keeps the focus where F6 put it: the header
/// the Pin asked the focus for gives way.
#[test]
fn a_region_move_wins_over_a_pin_s_focus() {
    let folder = crate::testing::settings::Folder::new("layout-pin-then-f6");
    let mut harness = effects_tab(&folder);
    harness.get_by_role_and_label(Role::Button, "Grain").focus();
    harness.run();
    let ctx = harness.ctx.clone();
    let state = harness.state().shell.state(&ctx, false, false);
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(560.0, 3000.0));
    let shell = &mut harness.state_mut().shell;
    shell.run(ActionId::SECTION_PIN, &state, &ctx, &[]);
    assert_eq!(shell.workspace.focus_section, Some("grain"));
    shell.run(ActionId::NEXT_REGION, &state, &ctx, &[screen]);
    assert_eq!(shell.workspace.focus_section, None);
    let focused = ctx.memory(|memory| memory.focused());
    harness.run();
    harness.run();
    assert_eq!(ctx.memory(|memory| memory.focused()), focused);
    let grain = harness.get_by_role_and_label(Role::Button, "Grain");
    assert!(!grain.accesskit_node().is_focused());
}

/// Another tab chosen by its key, the Hidden tab too, then a bound Pin in the same
/// frame: the headers of the tab left no longer count, so the Pin acts on nothing.
#[test]
fn a_pin_after_a_tab_s_key_acts_on_nothing() {
    let folder = crate::testing::settings::Folder::new("layout-tab-then-pin");
    let mut harness = effects_tab(&folder);
    harness.get_by_role_and_label(Role::Button, "Grain").focus();
    harness.run();
    let ctx = harness.ctx.clone();
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    let effects = shell.workspace.shown.position("effects").unwrap();
    let adjust = shell.workspace.shown.position("adjust").unwrap();
    shell.run(ActionId::PANEL_TABS[adjust], &state, &ctx, &[]);
    shell.run(ActionId::SECTION_PIN, &state, &ctx, &[]);
    assert_eq!(
        shell.workspace.shown.tab(effects).unwrap().pinned,
        ["scopes"]
    );
    assert_eq!(
        shell.workspace.shown.tab(adjust).unwrap().pinned,
        ["scopes"]
    );
    // Back on Effects, Grain focused, then the Hidden tab.
    shell.choose_tab(effects);
    harness.run();
    harness.get_by_role_and_label(Role::Button, "Grain").focus();
    harness.run();
    let shell = &mut harness.state_mut().shell;
    assert_eq!(shell.focused_section(&ctx), Some("grain"));
    shell.choose_hidden();
    let state = shell.state(&ctx, false, false);
    shell.run(ActionId::SECTION_PIN, &state, &ctx, &[]);
    assert_eq!(
        shell.workspace.shown.tab(effects).unwrap().pinned,
        ["scopes"]
    );
}

/// Two moves in one frame are each heard, in order, one a frame, in the polite live
/// region.
#[test]
fn two_moves_in_a_frame_are_each_said() {
    let folder = crate::testing::settings::Folder::new("layout-two-said");
    let mut harness = effects_tab(&folder);
    let of = effects_order(&harness).len() + 1;
    harness
        .get_by_role_and_label(Role::Button, "Vignetting")
        .focus();
    harness.run();
    for key in [Key::ArrowDown, Key::ArrowUp] {
        harness.event(egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::ALT,
        });
    }
    let mut heard = Vec::new();
    for _ in 0..4 {
        harness.step();
        let said = harness.state().shell.workspace.said.clone();
        if !said.is_empty() && heard.last() != Some(&said) {
            harness.get_by_role_and_label(Role::Status, &said);
            heard.push(said);
        }
    }
    assert_eq!(
        heard,
        [
            format!("Vignetting moved to 3 of {of} in Effects"),
            format!("Vignetting moved to 2 of {of} in Effects"),
        ]
    );
}

/// A newer build's file a write finds while another workspace is shown is said as that
/// workspace is shown again, in its one line and to screen readers.
#[test]
fn a_newer_file_found_while_away_is_said_on_return() {
    let folder = crate::testing::settings::Folder::new("layout-newer-away");
    let files = folder.0.join("workspaces");
    let mut harness = effects_tab(&folder);
    let ctx = egui::Context::default();
    let newer = "version = 2\n[[tabs]]\nid = \"effects\"\n[order]\neffects = [\"grain\"]\n";
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(files.join("complete.toml"), newer).unwrap();
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    shell.run_on_section("grain", ActionId::SECTION_PIN, &state, &ctx);
    // The switch writes at once; the refusal arrives while Essentials shows.
    shell.switch_workspace(workspaces::ESSENTIALS);
    shell.workspace.files.wait();
    shell.follow_files(&ctx);
    assert!(!shell.workspace.newer_warning);
    harness.run();
    let warning = "A newer Apertrust saved this layout, so changes to it won't be kept";
    assert!(harness.query_by_label(warning).is_none());
    harness
        .state_mut()
        .shell
        .switch_workspace(workspaces::COMPLETE);
    harness.run();
    assert!(harness.state().shell.workspace.shown.newer);
    assert_eq!(harness.query_all_by_label(warning).count(), 2);
    // Away and back again: said once a run.
    let shell = &mut harness.state_mut().shell;
    shell.switch_workspace(workspaces::ESSENTIALS);
    shell.switch_workspace(workspaces::COMPLETE);
    harness.run();
    assert!(!harness.state().shell.workspace.newer_warning);
}

/// Switching the workspace forgets the header with the focus and where the focus was to
/// go, so a layout action in the same frame acts on nothing of the workspace left.
#[test]
fn a_switch_forgets_the_focused_header() {
    let folder = crate::testing::settings::Folder::new("layout-switch-focus");
    let mut harness = effects_tab(&folder);
    harness.get_by_role_and_label(Role::Button, "Grain").focus();
    harness.run();
    let ctx = harness.ctx.clone();
    assert_eq!(harness.state().shell.focused_section(&ctx), Some("grain"));
    let shell = &mut harness.state_mut().shell;
    shell.workspace.focus_section = Some("vignetting");
    shell.workspace.focus_tab = Some(1);
    shell.switch_workspace(workspaces::ESSENTIALS);
    assert_eq!(shell.focused_section(&ctx), None);
    assert!(shell.workspace.headers.is_empty());
    assert_eq!(
        (shell.workspace.focus_section, shell.workspace.focus_tab),
        (None, None)
    );
    let state = shell.state(&ctx, false, false);
    assert_eq!(state.section, None);
    shell.run(ActionId::SECTION_PIN, &state, &ctx, &[]);
    let adjust = shell.workspace.shown.position("adjust").unwrap();
    assert_eq!(
        shell.workspace.shown.tab(adjust).unwrap().pinned,
        ["scopes"]
    );
    assert!(shell.workspace.announced.is_empty());
}

/// A workspace whose file a newer Apertrust wrote after this one read it: the writer
/// leaves the file and tells the shell, which never writes it again and says so at once
/// in its one line, the moves lasting for the session (decision 96).
#[test]
fn a_newer_file_found_by_a_write_is_said_and_never_written() {
    let folder = crate::testing::settings::Folder::new("layout-newer-found");
    let files = folder.0.join("workspaces");
    let mut harness = effects_tab(&folder);
    let ctx = egui::Context::default();
    let newer = "version = 2\n[[tabs]]\nid = \"effects\"\n[order]\neffects = [\"grain\"]\n";
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(files.join("complete.toml"), newer).unwrap();
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    assert!(!shell.workspace.shown.newer);
    shell.run_on_section("grain", ActionId::SECTION_PIN, &state, &ctx);
    shell.workspace.files.write_now();
    shell.workspace.files.wait();
    shell.follow_files(&ctx);
    assert!(shell.workspace.shown.newer);
    let warning = "A newer Apertrust saved this layout, so changes to it won't be kept";
    assert_eq!(shell.workspace.announced, warning);
    harness.run();
    // The line, and the live region saying it.
    assert_eq!(harness.query_all_by_label(warning).count(), 2);
    // The session's moves still work; the file stays the newer build's.
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    shell.run_on_section("vignetting", ActionId::SECTION_PIN, &state, &ctx);
    assert_eq!(shell.workspace.announced, "Vignetting pinned in Effects");
    shell.workspace.files.flush();
    let file = std::fs::read_to_string(files.join("complete.toml")).unwrap();
    assert_eq!(file, newer);
    // Switching away and back keeps it known as a newer build's.
    shell.switch_workspace(workspaces::ESSENTIALS);
    shell.switch_workspace(workspaces::COMPLETE);
    assert!(shell.workspace.shown.newer);
}

/// A tool hidden by its header's keys or a screen reader's action leaves the focus to the
/// next header in its tab, else the one before, else the tab's icon (decision 96).
#[test]
fn a_hidden_tool_leaves_the_focus_to_its_neighbour() {
    let folder = crate::testing::settings::Folder::new("layout-hide-focus");
    let mut harness = effects_tab(&folder);
    let order = effects_order(&harness);
    let ctx = harness.ctx.clone();
    let focused = |harness: &Harness<'_, ToolsPanel>, title: &str| {
        let header = harness.get_by_role_and_label(Role::Button, title);
        header.accesskit_node().is_focused()
    };
    let hide = |harness: &mut Harness<'_, ToolsPanel>, title: &str| {
        harness.get_by_role_and_label(Role::Button, title).focus();
        harness.run();
        let state = harness.state().shell.state(&ctx, false, false);
        let shell = &mut harness.state_mut().shell;
        shell.run(ActionId::SECTION_HIDE, &state, &ctx, &[]);
        harness.run();
        harness.run();
    };
    assert_eq!(order[..2], ["vignetting", "grain"]);
    hide(&mut harness, "Vignetting");
    assert!(focused(&harness, "Grain"));
    // The last: the one before it.
    let last = *effects_order(&harness).last().unwrap();
    let title = tool_panel::tool_title(&translator(&harness.ctx), last);
    let before = effects_order(&harness);
    hide(&mut harness, &title);
    let previous = before[before.len() - 2];
    let previous = tool_panel::tool_title(&translator(&harness.ctx), previous);
    assert!(focused(&harness, &previous));
    // Scopes alone at last: the tab's icon, drawn disabled once the tab holds nothing,
    // so ⋮.
    for tool in effects_order(&harness) {
        let title = tool_panel::tool_title(&translator(&harness.ctx), tool);
        hide(&mut harness, &title);
    }
    hide(&mut harness, "Scopes");
    let options = harness.get_by_label("Tab options");
    assert!(options.accesskit_node().is_focused());
}

/// A tool moved to a tab folded under » gives the focus to », the control drawn
/// (decision 83).
#[test]
fn a_move_to_a_folded_tab_focuses_more() {
    let folder = crate::testing::settings::Folder::new("layout-folded");
    let size = egui::vec2(240.0, 1200.0);
    let mut harness = tools_panel_in(&folder, size, Builtin::default());
    let shell = &mut harness.state_mut().shell;
    let effects = shell.workspace.shown.position("effects").unwrap();
    shell.choose_tab(effects);
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Tab, "History")
            .is_none()
    );
    let ctx = egui::Context::default();
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    let history = shell.workspace.shown.position("history").unwrap();
    let to_history = ActionId::SECTION_MOVE_TO_TAB[history];
    shell.run_on_section("grain", to_history, &state, &ctx);
    harness.run();
    harness.run();
    let more = harness.get_by_label("More tabs");
    assert!(more.accesskit_node().is_focused());
}

/// While a modal dialog is open, a header offers screen readers none of the layout's
/// actions.
#[test]
fn no_layout_action_is_offered_under_a_modal() {
    let folder = crate::testing::settings::Folder::new("layout-modal");
    let mut harness = effects_tab(&folder);
    let custom = |harness: &Harness<'_, ToolsPanel>| {
        let header = harness.get_by_role_and_label(Role::Button, "Vignetting");
        header.accesskit_node().data().custom_actions().len()
    };
    assert_eq!(custom(&harness), 3);
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.about.open(&ctx);
    harness.run();
    assert_eq!(custom(&harness), 0);
}

/// The first move in a workspace whose file a newer Apertrust wrote says, once, in one
/// line over the Tools panel's sections and to screen readers, that its changes will not
/// be kept; the move still works. Another workspace shown, the line goes, and coming
/// back and moving again says nothing more (decision 96).
#[test]
fn a_newer_build_s_workspace_warns_once_at_its_first_move() {
    let folder = crate::testing::settings::Folder::new("layout-newer-warning");
    let files = folder.0.join("workspaces");
    std::fs::create_dir_all(&files).unwrap();
    let newer = "version = 2\n[[tabs]]\nid = \"photos\"\nicon = \"folder\"\n\
                 [[tabs]]\nid = \"effects\"\nicon = \"effect\"\n\
                 [order]\nphotos = [\"collections\", \"export\"]\n\
                 effects = [\"vignetting\", \"grain\"]\n";
    std::fs::write(files.join("complete.toml"), newer).unwrap();
    let mut harness = tools_panel(&folder);
    let (workspaces, _) = workspaces::Workspaces::read(Some(&files));
    let (workspace, _) = workspaces.open(workspaces::COMPLETE);
    let shell = &mut harness.state_mut().shell;
    shell.workspace.workspaces = workspaces;
    shell.workspace.files = workspaces::Files::new(files.clone());
    shell.open_workspace(workspace);
    let effects = shell.workspace.shown.position("effects").unwrap();
    shell.choose_tab(effects);
    harness.run();
    let warning = "A newer Apertrust saved this layout, so changes to it won't be kept";
    assert!(harness.query_by_label(warning).is_none());
    let ctx = egui::Context::default();
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    shell.run_on_section("grain", ActionId::SECTION_PIN, &state, &ctx);
    harness.run();
    harness.get_by_label(warning);
    let said = harness.state().shell.workspace.announced.clone();
    assert_eq!(said, format!("Grain pinned in Effects\n{warning}"));
    assert!(
        harness
            .state()
            .shell
            .workspace
            .shown
            .tab(effects)
            .unwrap()
            .pinned
            .contains(&"grain")
    );
    // Away and back: the line goes, and a move says no more.
    let shell = &mut harness.state_mut().shell;
    shell.switch_workspace(workspaces::ESSENTIALS);
    shell.switch_workspace(workspaces::COMPLETE);
    assert!(shell.workspace.shown.newer);
    let effects = shell.workspace.shown.position("effects").unwrap();
    shell.choose_tab(effects);
    harness.run();
    assert!(harness.query_by_label(warning).is_none());
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    shell.run_on_section("grain", ActionId::SECTION_PIN, &state, &ctx);
    harness.run();
    assert!(harness.query_by_label(warning).is_none());
    assert_eq!(
        harness.state().shell.workspace.announced,
        "Grain unpinned in Effects"
    );
    harness.state_mut().shell.workspace.files.flush();
    let file = std::fs::read_to_string(files.join("complete.toml")).unwrap();
    assert_eq!(file, newer);
}

/// The first move in a newer build's workspace, then a switch in the same frame: the
/// move is said, never that changes will not be kept, in the workspace shown now.
#[test]
fn a_newer_build_s_warning_is_never_said_in_another_workspace() {
    let folder = crate::testing::settings::Folder::new("layout-newer-switch");
    let files = folder.0.join("workspaces");
    std::fs::create_dir_all(&files).unwrap();
    let newer = "version = 2\n[[tabs]]\nid = \"effects\"\nicon = \"effect\"\n\
                 [order]\neffects = [\"vignetting\", \"grain\"]\n";
    std::fs::write(files.join("complete.toml"), newer).unwrap();
    let mut harness = tools_panel(&folder);
    let (workspaces, _) = workspaces::Workspaces::read(Some(&files));
    let (workspace, _) = workspaces.open(workspaces::COMPLETE);
    let shell = &mut harness.state_mut().shell;
    shell.workspace.workspaces = workspaces;
    shell.workspace.files = workspaces::Files::new(files.clone());
    shell.open_workspace(workspace);
    harness.run();
    let ctx = egui::Context::default();
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    shell.run_on_section("grain", ActionId::SECTION_PIN, &state, &ctx);
    shell.switch_workspace(workspaces::ESSENTIALS);
    harness.step();
    harness.get_by_role_and_label(Role::Status, "Grain pinned in Effects");
    harness.run();
    let warning = "A newer Apertrust saved this layout, so changes to it won't be kept";
    let shell = &harness.state().shell;
    assert!(
        !shell.workspace.said.contains(warning),
        "{}",
        shell.workspace.said
    );
    assert!(!shell.workspace.newer_warning);
    assert!(harness.query_by_label(warning).is_none());
    // Back, a move says it with the warning in one message, leaving nothing queued for
    // a switch after it.
    let shell = &mut harness.state_mut().shell;
    shell.switch_workspace(workspaces::COMPLETE);
    shell.run_on_section("vignetting", ActionId::SECTION_PIN, &state, &ctx);
    harness.step();
    let said = format!("Vignetting pinned in Effects\n{warning}");
    assert_eq!(harness.state().shell.workspace.said, said);
    harness
        .state_mut()
        .shell
        .switch_workspace(workspaces::ESSENTIALS);
    harness.run();
    assert_eq!(harness.state().shell.workspace.said, said);
    assert!(harness.state().shell.workspace.to_say.is_empty());
}

/// A move is display order only (decisions 83 and 96): no command reaches the session,
/// the edit's file beside the photo stays byte for byte as it was, and the only file
/// written is the workspace's, once the move is let be.
#[test]
fn a_move_writes_the_workspace_s_file_alone() {
    let folder = crate::testing::settings::Folder::new("layout-no-edit");
    let sidecar = folder.0.join("IMG_0001.CR3.apxmp");
    let edit = b"<x:xmpmeta>the edit</x:xmpmeta>\n";
    std::fs::write(&sidecar, edit).unwrap();
    let mut harness = effects_tab(&folder);
    harness
        .get_by_role_and_label(Role::Button, "Vignetting")
        .focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::ALT, Key::ArrowDown);
    harness.run();
    let ctx = harness.ctx.clone();
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    shell.run(ActionId::SECTION_HIDE, &state, &ctx, &[]);
    shell.workspace.files.flush();
    assert!(harness.state().commands().is_empty());
    assert_eq!(std::fs::read(&sidecar).unwrap(), edit);
    assert_eq!(folder.files(), ["IMG_0001.CR3.apxmp", "workspaces"]);
    let file = folder.0.join("workspaces").join("complete.toml");
    let (written, _) = workspaces::read(&file);
    let written = written.expect("the workspace's file");
    assert!(written.hidden.iter().any(|tool| tool == "vignetting"));
}

/// `tool`'s ⋯ opened, `title` its header's title.
fn open_options(harness: &mut Harness<'_, ToolsPanel>, title: &str) {
    let options = format!("{title} options");
    harness
        .get_by_role_and_label(Role::Button, &options)
        .click();
    harness.run();
}

/// Whether the menu item `words` is enabled.
fn menu_item(harness: &Harness<'_, ToolsPanel>, words: &str) -> bool {
    let item = harness.get_by_role_and_label(Role::MenuItem, words);
    !item.accesskit_node().is_disabled()
}

/// ⋯ in the Tools panel, as the app builds it (decision 91): a processing tool's holds
/// the app's editing items, Reset, Copy Settings and Paste Settings, then the layout's;
/// Scopes', a utility with no ↺ and no items of its own, the layout's alone.
#[test]
fn a_tool_s_options_hold_the_app_s_items_then_the_layout_s() {
    let folder = crate::testing::settings::Folder::new("app-options");
    let mut harness = effects_tab(&folder);
    open_options(&mut harness, "Vignetting");
    let top = |h: &Harness<'_, ToolsPanel>, words: &str| {
        h.get_by_role_and_label(Role::MenuItem, words).rect().top()
    };
    let order = ["Reset", "Copy Settings", "Paste Settings", "Pin Tool"];
    for pair in order.windows(2) {
        assert!(top(&harness, pair[0]) < top(&harness, pair[1]), "{pair:?}");
    }
    // Untouched, Vignetting has nothing to reset, as its ↺ says.
    for words in ["Reset", "Copy Settings", "Paste Settings"] {
        assert!(!menu_item(&harness, words), "{words}");
    }
    open_options(&mut harness, "Vignetting");
    // Scopes is pinned over the tab's tools.
    open_options(&mut harness, "Scopes");
    assert!(menu_item(&harness, "Unpin Tool"));
    for words in ["Reset", "Copy Settings", "Paste Settings"] {
        let item = harness.query_by_role_and_label(Role::MenuItem, words);
        assert!(item.is_none(), "{words}");
    }
}

/// ⋯ of a tool in a tab ends with Pin Tool, Move Tool to Tab ▸ listing every tab shown,
/// the one it is in and one that cannot be chosen disabled, and Remove Tool, saying what
/// it does; a choice there moves the tool, as its action does (decisions 83 and 96).
#[test]
fn a_tool_s_options_end_with_the_layout_s_items() {
    let folder = crate::testing::settings::Folder::new("layout-options");
    let mut harness = effects_tab(&folder);
    open_options(&mut harness, "Vignetting");
    assert!(menu_item(&harness, "Pin Tool"));
    assert!(menu_item(&harness, "Remove Tool"));
    let top = |h: &Harness<'_, ToolsPanel>, label: &str| h.get_by_label(label).rect().top();
    assert!(top(&harness, "Pin Tool") < top(&harness, "Move Tool Up"));
    assert!(top(&harness, "Move Tool Up") < top(&harness, "Move Tool Down"));
    assert!(top(&harness, "Move Tool Down") < top(&harness, "Move Tool to Tab"));
    assert!(top(&harness, "Move Tool to Tab") < top(&harness, "Remove Tool"));
    harness.get_by_label("Remove Tool").hover();
    harness.run();
    harness.get_by_label(
        "Takes Vignetting out of this workspace's tabs. Its edit stays; Show Hidden Tools \
         shows it.",
    );
    harness.get_by_label("Move Tool to Tab").click();
    harness.run();
    for (tab, enabled) in [
        ("Photos", true),
        ("Adjust", true),
        ("Detail", false),
        ("Geometry", true),
        ("Effects", false),
        ("Raw", true),
        ("History", true),
    ] {
        assert_eq!(menu_item(&harness, tab), enabled, "{tab}");
    }
    harness.get_by_role_and_label(Role::MenuItem, "Raw").click();
    harness.run();
    let shell = &harness.state().shell;
    let raw = shell.workspace.shown.position("raw").unwrap();
    assert!(shell.workspace.shown.tab(raw).unwrap().holds("vignetting"));
    assert_eq!(shell.workspace.announced, "Vignetting moved to Raw");
    assert!(harness.state().commands().is_empty());
    // Pinned, Pin Tool is Unpin Tool.
    open_options(&mut harness, "Grain");
    harness
        .get_by_role_and_label(Role::MenuItem, "Pin Tool")
        .click();
    harness.run();
    open_options(&mut harness, "Grain");
    assert!(menu_item(&harness, "Unpin Tool"));
}

/// Whether Move Tool Up and Move Tool Down in `tool`'s ⋯ are enabled, and their tips.
fn up_and_down(shell: &Shell, tool: &'static str) -> [(bool, Option<String>); 2] {
    let ctx = egui::Context::default();
    let state = shell.state(&ctx, false, false);
    let head = shell.layout_head(&ctx, tool, &state);
    ["Move Tool Up", "Move Tool Down"].map(|words| {
        let item = head.options.iter().find_map(|entry| match entry {
            popup::Entry::Item(item) if item.text == words => Some(item),
            _ => None,
        });
        let item = item.expect(words);
        (item.enabled, item.tip.clone())
    })
}

/// Move Tool Up is disabled first in a tool's list and Move Tool Down last, the pinned
/// list and the scrolling one each its own, each saying why (decisions 91 and 96).
#[test]
fn move_tool_up_and_down_rest_at_their_list_s_ends() {
    let folder = crate::testing::settings::Folder::new("layout-up-down-ends");
    let harness = effects_tab(&folder);
    let shell = &harness.state().shell;
    assert_eq!(effects_order(&harness), ["vignetting", "grain", "soften"]);
    let tip = |words: &str| Some(words.to_owned());
    assert_eq!(
        up_and_down(shell, "vignetting"),
        [
            (false, tip("Vignetting is already at the top")),
            (true, None),
        ]
    );
    assert_eq!(up_and_down(shell, "grain"), [(true, None), (true, None)]);
    assert_eq!(
        up_and_down(shell, "soften"),
        [
            (true, None),
            (false, tip("Soften is already at the bottom")),
        ]
    );
    // Scopes, alone in the pinned list over them, moves neither way.
    assert_eq!(
        up_and_down(shell, "scopes"),
        [
            (
                false,
                tip("Scopes is already at the top of the pinned tools")
            ),
            (
                false,
                tip("Scopes is already at the bottom of the pinned tools")
            ),
        ]
    );
}

/// Move Tool Up and Move Tool Down in ⋯ move a tool one place in its list as Alt+↑ and
/// Alt+↓ do, said the same to screen readers: no command reaches the session, the
/// edit's file stays byte for byte as it was, and the workspace's file is written
/// (decisions 83 and 96).
#[test]
fn move_tool_up_and_down_in_options_move_as_the_keys_do() {
    let folder = crate::testing::settings::Folder::new("layout-up-down-options");
    let sidecar = folder.0.join("IMG_0001.CR3.apxmp");
    let edit = b"<x:xmpmeta>the edit</x:xmpmeta>\n";
    std::fs::write(&sidecar, edit).unwrap();
    let mut by_menu = effects_tab(&folder);
    let keys_folder = crate::testing::settings::Folder::new("layout-up-down-keys");
    let mut by_keys = effects_tab(&keys_folder);
    by_keys
        .get_by_role_and_label(Role::Button, "Vignetting")
        .focus();
    by_keys.run();
    let before = effects_order(&by_menu);
    let of = before.len() + 1;
    open_options(&mut by_menu, "Vignetting");
    (by_menu.get_by_role_and_label(Role::MenuItem, "Move Tool Down")).click();
    by_menu.run();
    by_keys.key_press_modifiers(Modifiers::ALT, Key::ArrowDown);
    by_keys.run();
    let moved = effects_order(&by_menu);
    assert_eq!(moved, [before[1], "vignetting", before[2]]);
    assert_eq!(moved, effects_order(&by_keys));
    let said = announced(&by_menu);
    assert_eq!(said, format!("Vignetting moved to 3 of {of} in Effects"));
    assert_eq!(said, announced(&by_keys));
    by_menu.state_mut().shell.workspace.files.flush();
    let file = folder.0.join("workspaces").join("complete.toml");
    let (written, _) = workspaces::read(&file);
    let written = written.expect("the workspace's file");
    assert_eq!(written.order["effects"], moved);
    open_options(&mut by_menu, "Vignetting");
    (by_menu.get_by_role_and_label(Role::MenuItem, "Move Tool Up")).click();
    by_menu.run();
    by_keys.key_press_modifiers(Modifiers::ALT, Key::ArrowUp);
    by_keys.run();
    assert_eq!(effects_order(&by_menu), before);
    assert_eq!(effects_order(&by_keys), before);
    let said = announced(&by_menu);
    assert_eq!(said, format!("Vignetting moved to 2 of {of} in Effects"));
    assert_eq!(said, announced(&by_keys));
    by_menu.state_mut().shell.workspace.files.flush();
    assert!(by_menu.state().commands().is_empty());
    assert_eq!(std::fs::read(&sidecar).unwrap(), edit);
    assert_eq!(folder.files(), ["IMG_0001.CR3.apxmp", "workspaces"]);
}

/// A tab the person emptied is listed under Move Tool to Tab ▸ enabled, as it takes a
/// tool back; one still to come, Detail, disabled, saying so.
#[test]
fn an_emptied_tab_is_offered_in_move_tool_to_tab() {
    let folder = crate::testing::settings::Folder::new("layout-emptied-tab");
    let mut shell = essentials(&folder, false);
    shell.open_workspace(workspaces::Workspace::builtin_complete());
    let ctx = egui::Context::default();
    let state = shell.state(&ctx, false, false);
    let effects = shell.workspace.shown.position("effects").unwrap();
    for tool in shell.workspace.shown.tab(effects).unwrap().order.clone() {
        shell.run_on_section(tool, ActionId::SECTION_HIDE, &state, &ctx);
    }
    let head = shell.layout_head(&ctx, "exposure", &state);
    let tabs = head.options.iter().find_map(|entry| match entry {
        popup::Entry::Submenu(submenu) if submenu.text == "Move Tool to Tab" => {
            Some(submenu.entries.clone())
        }
        _ => None,
    });
    let item = |tabs: &[popup::Entry], name: &str| {
        let found = tabs.iter().find_map(|entry| match entry {
            popup::Entry::Item(item) if item.text == name => Some(item.clone()),
            _ => None,
        });
        found.expect("listed")
    };
    let tabs = tabs.expect("Move Tool to Tab");
    assert!(item(&tabs, "Effects").enabled);
    let detail = item(&tabs, "Detail");
    assert!(!detail.enabled);
    assert_eq!(
        detail.tip.as_deref(),
        Some("Detail: coming in a later version")
    );
}

/// Export's Remove Tool is disabled, saying it stays in every workspace (decision 90).
#[test]
fn export_s_remove_tool_is_disabled() {
    let folder = crate::testing::settings::Folder::new("layout-export");
    let mut shell = essentials(&folder, false);
    let ctx = egui::Context::default();
    let state = shell.state(&ctx, false, false);
    let head = shell.layout_head(&ctx, export::ID, &state);
    let words: Vec<(String, bool, Option<String>)> = (head.options.iter())
        .filter_map(|entry| match entry {
            popup::Entry::Item(item) => Some((item.text.clone(), item.enabled, item.tip.clone())),
            _ => None,
        })
        .collect();
    let remove = words.iter().find(|(w, _, _)| w == "Remove Tool").unwrap();
    assert!(!remove.1);
    assert_eq!(remove.2.as_deref(), Some("Export stays in every workspace"));
    // Nothing moves it out of every tab.
    shell.run_on_section(export::ID, ActionId::SECTION_HIDE, &state, &ctx);
    assert!(!shell.workspace.shown.hides(export::ID));
}

/// A hidden tool's ⋯ holds Show Tool in Tab ▸ alone, listing the tabs shown, which brings
/// it back (decision 96).
#[test]
fn a_hidden_tool_s_options_hold_show_tool_in_tab_alone() {
    let folder = crate::testing::settings::Folder::new("layout-hidden-options");
    let mut harness = effects_tab(&folder);
    let ctx = egui::Context::default();
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    shell.run_on_section("vignetting", ActionId::SECTION_HIDE, &state, &ctx);
    shell.choose_hidden();
    harness.run();
    open_options(&mut harness, "Vignetting");
    for words in [
        "Pin Tool",
        "Move Tool Up",
        "Move Tool Down",
        "Move Tool to Tab",
        "Remove Tool",
    ] {
        assert!(harness.query_by_label(words).is_none(), "{words}");
    }
    harness.get_by_label("Show Tool in Tab").click();
    harness.run();
    assert!(menu_item(&harness, "Effects"));
    assert!(!menu_item(&harness, "Detail"));
    harness
        .get_by_role_and_label(Role::MenuItem, "Effects")
        .click();
    harness.run();
    assert!(!harness.state().shell.workspace.shown.hides("vignetting"));
    assert_eq!(
        harness.state().shell.workspace.announced,
        "Vignetting shown in Effects"
    );
}

/// The Effects tab with Grain hidden, the tab bar's menu closed.
fn effects_without_grain(
    folder: &crate::testing::settings::Folder,
) -> Harness<'static, ToolsPanel> {
    let mut harness = effects_tab(folder);
    let ctx = egui::Context::default();
    let state = harness.state().shell.state(&ctx, false, false);
    let shell = &mut harness.state_mut().shell;
    shell.run_on_section("grain", ActionId::SECTION_HIDE, &state, &ctx);
    harness.run();
    harness
}

/// Whether the tab bar's menu is open.
fn tab_menu_open(harness: &Harness<'_, ToolsPanel>) -> bool {
    let menu = harness.query_by_role_and_label(Role::Menu, "Tools panel tabs");
    menu.is_some()
}

/// `tool`'s section is open in the tab shown, `tab`.
fn added_here(harness: &Harness<'_, ToolsPanel>, tool: &str, tab: &str) {
    let shell = &harness.state().shell;
    assert_eq!(shown_id(shell), tab);
    assert!(shell.shown_tab().unwrap().holds(tool), "{tool} in {tab}");
    assert_eq!(
        shell.workspace.sections.get(tool),
        Some(&true),
        "{tool} open"
    );
}

/// ⋮'s Add Tool ▸ lists the tools the tab shown does not hold, under the tab holding
/// them, the hidden ones last under Hidden, none of its own; one in another tab moves
/// into it, a hidden one is shown there, each opened (decision 96).
#[test]
fn add_tool_in_the_tools_panel_s_options_moves_or_shows_a_tool_here() {
    let folder = crate::testing::settings::Folder::new("add-tool-options");
    let mut harness = effects_without_grain(&folder);
    harness.get_by_label("Tab options").click();
    harness.run();
    harness.get_by_label("Add Tool").click();
    harness.run();
    let top = |role, label| harness.get_by_role_and_label(role, label).rect().top();
    assert!(top(Role::Label, "Adjust") < top(Role::MenuItem, "Exposure"));
    assert!(top(Role::MenuItem, "Exposure") < top(Role::Label, "Hidden"));
    assert!(top(Role::Label, "Hidden") < top(Role::MenuItem, "Grain"));
    let own = harness.query_by_role_and_label(Role::MenuItem, "Vignetting");
    assert!(own.is_none());
    harness
        .get_by_role_and_label(Role::MenuItem, "Exposure")
        .click();
    harness.run();
    added_here(&harness, "exposure", "effects");
    let adjust = harness
        .state()
        .shell
        .workspace
        .shown
        .position("adjust")
        .unwrap();
    let workspace = &harness.state().shell.workspace.shown;
    assert!(!workspace.tab(adjust).unwrap().holds("exposure"));
    assert_eq!(
        harness.state().shell.workspace.announced,
        "Exposure moved to Effects"
    );
    harness.get_by_label("Tab options").click();
    harness.run();
    harness.get_by_label("Add Tool").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Grain")
        .click();
    harness.run();
    added_here(&harness, "grain", "effects");
    assert_eq!(
        harness.state().shell.workspace.announced,
        "Grain shown in Effects"
    );
}

/// A right-click on another tab's icon opens the tab bar's menu for that tab: the tool
/// chosen moves there, and that tab is shown with it open. On the bar's empty end it
/// adds to the tab shown (decision 96).
#[test]
fn add_tool_on_another_tab_s_icon_adds_to_that_tab() {
    let folder = crate::testing::settings::Folder::new("add-tool-icon");
    let mut harness = effects_without_grain(&folder);
    let adjust = harness.get_by_role_and_label(Role::Tab, "Adjust").rect();
    right_click_at(&mut harness, adjust.center());
    assert!(tab_menu_open(&harness));
    harness.get_by_label("Add Tool").click();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::MenuItem, "Exposure")
            .is_none()
    );
    harness
        .get_by_role_and_label(Role::MenuItem, "Vignetting")
        .click();
    harness.run();
    added_here(&harness, "vignetting", "adjust");
    assert!(!effects_order(&harness).contains(&"vignetting"));
    // The empty end: the tab shown, Adjust.
    let options = harness.get_by_label("Tab options").rect();
    right_click_at(
        &mut harness,
        egui::pos2(options.left() - 8.0, adjust.center().y),
    );
    harness.get_by_label("Add Tool").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Grain")
        .click();
    harness.run();
    added_here(&harness, "grain", "adjust");
}

/// Add Tool ▸ is not offered on the Hidden tab, whose menu holds Expand All Tools and
/// Collapse All Tools alone, nor on a tab still to come, which opens no menu, and ⋮ has no
/// Add Tool ▸ while the Hidden tab is shown (decision 96).
#[test]
fn add_tool_is_not_offered_on_the_hidden_tab_or_a_tab_to_come() {
    let folder = crate::testing::settings::Folder::new("add-tool-hidden");
    let mut harness = effects_without_grain(&folder);
    harness.state_mut().shell.choose_hidden();
    harness.run();
    let icon = harness.get_by_role_and_label(Role::Tab, "Hidden").rect();
    right_click_at(&mut harness, icon.center());
    assert!(tab_menu_open(&harness));
    assert!(harness.query_by_label("Add Tool").is_none());
    harness.get_by_label("Expand All Tools");
    harness.key_press(Key::Escape);
    harness.run();
    let icon = harness.get_by_role_and_label(Role::Tab, "Detail").rect();
    right_click_at(&mut harness, icon.center());
    assert!(!tab_menu_open(&harness));
    harness.get_by_label("Tab options").click();
    harness.run();
    assert!(harness.query_by_label("Add Tool").is_none());
}

/// A workspace chosen while the tab bar's menu is open, by a key bound to it, closes the
/// menu, whose items name the tabs of the workspace left (decision 96).
#[test]
fn a_workspace_switch_closes_the_tab_bar_s_menu() {
    let folder = crate::testing::settings::Folder::new("add-tool-switch");
    let mut harness = effects_without_grain(&folder);
    right_click_at(&mut harness, egui::pos2(200.0, 2900.0));
    assert!(tab_menu_open(&harness));
    let ctx = harness.ctx.clone();
    let state = harness.state().shell.state(&ctx, false, false);
    let essentials = actions::workspace(workspaces::ESSENTIALS);
    (harness.state_mut().shell).run(essentials, &state, &ctx, &[]);
    harness.run();
    assert_eq!(
        harness.state().shell.workspace.shown.id,
        workspaces::ESSENTIALS
    );
    assert!(!tab_menu_open(&harness));
}

/// A tab chosen by its key while the tab bar's menu is open, a key the drawn menu leaves
/// to the app's, closes the menu, whose items each move from the tab shown as it opened
/// (decision 96).
#[test]
fn a_tab_chosen_by_its_key_closes_the_tab_bar_s_menu() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    let at = harness
        .state()
        .shell
        .workspace
        .shown
        .position("effects")
        .unwrap();
    assert_ne!(harness.state().shell.workspace.panel_tab, at);
    let adjust = harness.get_by_role_and_label(Role::Tab, "Adjust").rect();
    right_click_at(&mut harness, adjust.center());
    let menu = |harness: &Harness<'_, Bench>| {
        (harness.query_by_role_and_label(Role::Menu, "Tools panel tabs")).is_some()
    };
    assert!(menu(&harness));
    let key = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5][at];
    harness.key_press_modifiers(Modifiers::COMMAND, key);
    harness.run();
    assert_eq!(harness.state().shell.workspace.panel_tab, at);
    assert!(!menu(&harness));
}

/// A utility added to a tab scrolled down, landing at its top, is scrolled into view,
/// as a processing tool is (decision 96).
#[test]
fn a_utility_added_to_a_scrolled_tab_is_scrolled_into_view() {
    let folder = crate::testing::settings::Folder::new("add-tool-scroll");
    let mut harness = tools_panel_in(&folder, egui::vec2(560.0, 900.0), Builtin::default());
    let shell = &mut harness.state_mut().shell;
    let adjust = shell.workspace.shown.position("adjust").unwrap();
    shell.choose_tab(adjust);
    for tool in shell.workspace.shown.tab(adjust).unwrap().order.clone() {
        shell.workspace.sections.insert(tool.to_owned(), true);
    }
    harness.run();
    let first = harness.get_by_role_and_label(Role::Button, "White balance");
    let below = first.rect().top();
    harness.hover_at(egui::pos2(200.0, 300.0));
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -20000.0),
        modifiers: Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
    });
    harness.run_steps(30);
    let first = harness.get_by_role_and_label(Role::Button, "White balance");
    assert!(first.rect().top() < below - 900.0, "scrolled down");
    harness.get_by_label("Tab options").click();
    harness.run();
    harness.get_by_label("Add Tool").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "History")
        .click();
    // The pointer left resting on a header as the menu closes, its tooltip on its way.
    harness.run_steps(8);
    added_here(&harness, "history", "adjust");
    // At the top of the scrolling part, under Scopes' header, which the reveal closed
    // with the tab's other sections.
    let header = harness
        .get_by_role_and_label(Role::Button, "History")
        .rect();
    let scopes = harness.get_by_role_and_label(Role::Button, "Scopes").rect();
    assert!(
        header.top() >= scopes.bottom() && header.bottom() <= 400.0,
        "{scopes:?} {header:?}"
    );
}

/// The History tab, History alone in it with its header kept at the top, opens the tab
/// bar's menu on a right-click under its list too (decision 96).
#[test]
fn the_empty_space_under_history_alone_opens_the_tab_bar_s_menu() {
    let folder = crate::testing::settings::Folder::new("add-tool-history");
    let mut harness = tools_panel(&folder);
    let shell = &mut harness.state_mut().shell;
    let history = shell.workspace.shown.position("history").unwrap();
    shell.choose_tab(history);
    harness.run();
    assert!(history_alone(harness.state().shell.shown_tab().unwrap()));
    right_click_at(&mut harness, egui::pos2(200.0, 2900.0));
    assert!(tab_menu_open(&harness));
    harness.get_by_label("Add Tool").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Exposure")
        .click();
    harness.run();
    added_here(&harness, "exposure", "history");
}

/// A right-click on the Tools panel's empty space under the tab's last tool opens the
/// tab bar's menu for the tab shown; one on a tool's header or its rows opens none
/// (decisions 91 and 96).
#[test]
fn the_empty_space_under_the_tools_opens_the_tab_bar_s_menu() {
    let folder = crate::testing::settings::Folder::new("add-tool-space");
    let mut harness = effects_without_grain(&folder);
    harness
        .get_by_role_and_label(Role::Button, "Vignetting")
        .click();
    harness.run();
    let header = harness.get_by_role_and_label(Role::Button, "Vignetting");
    let header = header.rect();
    right_click_at(&mut harness, header.center());
    assert!(!tab_menu_open(&harness));
    let row = egui::pos2(header.center().x, header.bottom() + 12.0);
    right_click_at(&mut harness, row);
    assert!(!tab_menu_open(&harness));
    harness.key_press(Key::Escape);
    harness.run();
    right_click_at(&mut harness, egui::pos2(header.center().x, 2900.0));
    assert!(tab_menu_open(&harness));
    harness.get_by_label("Add Tool").click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Grain")
        .click();
    harness.run();
    added_here(&harness, "grain", "effects");
}

/// ⋯ with the layout's items, of a tool in a tab with Move Tool to Tab ▸ open and of a
/// hidden tool with Show Tool in Tab ▸ open, in the dark and light themes, at the Tools
/// panel's 320 points.
#[test]
fn the_layout_s_items_are_photographed() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, name) in [(Builtin::Dark, "dark"), (Builtin::Light, "light")] {
        for hidden in [false, true] {
            let folder = crate::testing::settings::Folder::new("layout-snapshot");
            let size = egui::vec2(320.0, 420.0);
            let mut harness = tools_panel_in(&folder, size, which);
            let shell = &mut harness.state_mut().shell;
            let effects = shell.workspace.shown.position("effects").unwrap();
            shell.choose_tab(effects);
            if hidden {
                // Vignetting hidden alone: the Info tool, the Complete workspace's one hidden
                // tool, in Photos.
                let info = workspaces::Move::ToTab {
                    tool: info::ID,
                    from: None,
                    to: "photos".to_owned(),
                };
                assert!(shell.workspace.shown.apply(&info));
                let ctx = egui::Context::default();
                let state = shell.state(&ctx, false, false);
                shell.run_on_section("vignetting", ActionId::SECTION_HIDE, &state, &ctx);
                shell.choose_hidden();
            }
            harness.run();
            open_options(&mut harness, "Vignetting");
            let submenu = if hidden {
                "Show Tool in Tab"
            } else {
                "Move Tool to Tab"
            };
            harness.get_by_label(submenu).click();
            harness.run();
            let what = if hidden { "hidden" } else { "tab" };
            harness.snapshot(format!("tool-options-layout-{what}-{name}"));
            results.extend(harness.take_snapshot_results());
        }
    }
}

/// The tab bar's menu on the Effects tab, Grain hidden, with Add Tool ▸ open: the tools
/// under the tabs holding them, then Hidden, in the dark and light themes.
#[test]
fn add_tool_is_photographed() {
    let mut results = egui_kittest::SnapshotResults::new();
    for (which, name) in [(Builtin::Dark, "dark"), (Builtin::Light, "light")] {
        let folder = crate::testing::settings::Folder::new("add-tool-snapshot");
        let size = egui::vec2(560.0, 740.0);
        let mut harness = tools_panel_in(&folder, size, which);
        let ctx = egui::Context::default();
        let shell = &mut harness.state_mut().shell;
        let effects = shell.workspace.shown.position("effects").unwrap();
        shell.choose_tab(effects);
        let state = shell.state(&ctx, false, false);
        shell.run_on_section("grain", ActionId::SECTION_HIDE, &state, &ctx);
        harness.run();
        let effects = harness.get_by_role_and_label(Role::Tab, "Effects").rect();
        right_click_at(&mut harness, effects.center());
        harness.get_by_label("Add Tool").click();
        harness.run();
        harness.snapshot(format!("tab-bar-add-tool-{name}"));
        results.extend(harness.take_snapshot_results());
    }
}
