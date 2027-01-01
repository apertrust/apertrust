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

//! The Tools panel hidden and shown again (`docs/gui.md`, Hiding the Tools panel): the
//! Toolbar's Tools, View › Panels › Tools and Ctrl+Shift+T, the `tools-panel` action, and
//! the actions that reveal a tool showing it first.

use apertrust_ui::components::ToolsPanelPosition;
use apertrust_ui::testing::tap;
use apertrust_ui::{Icon, Mode};

use super::benches::{icons_in, photo_room, scopes_sent, toolbar_tools};
use super::*;

/// One way the person hides or shows the Tools panel.
#[derive(Clone, Copy, Debug)]
enum Way {
    Button,
    Menu,
    Key,
}

/// The bench on Linux, whose menus the app draws, with the Tools panel where `settings`
/// put it and the photo open.
fn started(settings: &Settings) -> Harness<'static, Bench> {
    let mut harness = bench_with(OperatingSystem::Nix, settings);
    harness.run();
    harness
}

/// The settings with the Tools panel at `position`.
fn at(position: ToolsPanelPosition) -> Settings {
    Settings {
        panel_position: position,
        ..Settings::default()
    }
}

/// View › Panels › Tools, chosen from the menu button's menu.
fn choose_in_menu(harness: &mut Harness<'_, Bench>) {
    harness.key_press(Key::F10);
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "View")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Panels")
        .click();
    harness.run();
    (harness.get_by_role_and_label(Role::MenuItemCheckBox, "Tools")).click();
}

/// The Tools panel hidden or shown `way`.
fn toggle(harness: &mut Harness<'_, Bench>, way: Way) {
    match way {
        Way::Button => {
            toolbar_tools(harness).click();
        }
        Way::Menu => choose_in_menu(harness),
        Way::Key => press_key(harness),
    }
    harness.run();
}

/// Ctrl+Shift+T, the Tools panel's key.
fn press_key(harness: &mut Harness<'_, Bench>) {
    harness.key_press_modifiers(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::T);
}

/// Whether the Tools panel, its tab bar and its edge are drawn.
fn panel_drawn(harness: &Harness<'_, Bench>) -> bool {
    let tabs = harness.query_by_role_and_label(Role::TabList, "Tools panel tabs");
    let edge = harness.query_by_role_and_label(Role::Splitter, "Tools panel width");
    assert_eq!(
        tabs.is_some(),
        edge.is_some(),
        "the Tools panel with its edge"
    );
    tabs.is_some()
}

/// The Tools panel as the last frame laid it out, kept by egui under its id.
fn panel_rect(harness: &Harness<'_, Bench>) -> egui::Rect {
    let salt = egui::IdSalt::new("tools panel");
    let id = (harness.ctx).root_ui(|ui| ui.scope_id().with_salt(salt));
    let panel = egui::containers::panel::PanelState::load(&harness.ctx, id);
    panel.expect("the Tools panel laid out").outer_rect
}

/// The Toolbar's Tools, View › Panels › Tools and Ctrl+Shift+T each hide the Tools panel
/// with its tab bar and edge, the Viewer growing by its width, and show it again, the
/// Viewer as it was; the button says whether it is shown.
#[test]
fn the_button_the_menu_item_and_the_key_each_hide_and_show_the_tools_panel() {
    for position in [ToolsPanelPosition::Right, ToolsPanelPosition::Left] {
        for way in [Way::Button, Way::Menu, Way::Key] {
            let case = format!("{position:?}, {way:?}");
            let mut harness = started(&at(position));
            assert!(panel_drawn(&harness), "{case}");
            let (panel, room) = (panel_rect(&harness), photo_room(&harness));
            toggle(&mut harness, way);
            assert!(!panel_drawn(&harness), "{case}");
            assert!(!harness.state().shell.panel_shown, "{case}");
            let grown = photo_room(&harness) - room;
            let expected = egui::vec2(panel.width(), 0.0);
            assert!((grown - expected).length() <= 1.0, "{case}: {grown:?}");
            // The button, off.
            let button = toolbar_tools(&harness);
            assert_eq!(button.accesskit_node().toggled(), Some(Toggled::False));
            assert_eq!(
                button.accesskit_node().description().as_deref(),
                Some("Show the Tools panel"),
                "{case}"
            );
            toggle(&mut harness, way);
            if matches!(way, Way::Menu) {
                assert!(!menu_open(&harness, "Menu"), "{case}");
            }
            assert!(panel_drawn(&harness), "{case}");
            assert_eq!(photo_room(&harness), room, "{case}");
            assert_eq!(panel_rect(&harness), panel, "{case}");
        }
    }
}

/// View › Panels › Tools is checked while the Tools panel shows, and not while it is
/// hidden.
#[test]
fn view_panels_tools_is_checked_while_the_tools_panel_shows() {
    let mut harness = started(&Settings::default());
    for shown in [true, false] {
        harness.key_press(Key::F10);
        harness.run();
        harness
            .get_by_role_and_label(Role::MenuItem, "View")
            .click();
        harness.run();
        harness
            .get_by_role_and_label(Role::MenuItem, "Panels")
            .click();
        harness.run();
        let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Tools");
        let toggled = if shown { Toggled::True } else { Toggled::False };
        assert_eq!(item.accesskit_node().toggled(), Some(toggled));
        harness.key_press(Key::Escape);
        harness.run();
        harness.key_press(Key::Escape);
        harness.run();
        harness.key_press(Key::Escape);
        harness.run();
        toggle(&mut harness, Way::Button);
    }
}

/// The Toolbar's Tools' tooltip and View › Panels › Tools show Ctrl+Shift+T.
#[test]
fn the_toolbar_s_tools_and_view_panels_tools_show_the_key() {
    let mut harness = started(&Settings::default());
    toolbar_tools(&harness).hover();
    harness.run();
    let tip = "Tools (Ctrl+Shift+T)\nHide the Tools panel";
    assert!(harness.query_by_label(tip).is_some(), "{tip}");
    harness.key_press(Key::F10);
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "View")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Panels")
        .click();
    harness.run();
    let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Tools");
    let keys = item.accesskit_node().data().keyboard_shortcut();
    assert_eq!(keys, Some("Ctrl+Shift+T"));
}

/// The Toolbar's Tools is drawn with the icon of the side Tools Panel Position puts the
/// panel at, filled while it is shown and in outline while it is hidden, and says what a
/// press does.
#[test]
fn the_toolbar_s_tools_shows_where_the_tools_panel_is() {
    for (position, icon) in [
        (ToolsPanelPosition::Right, Icon::ToolsPanelRight),
        (ToolsPanelPosition::Left, Icon::ToolsPanelLeft),
    ] {
        let mut harness = started(&at(position));
        let button = toolbar_tools(&harness);
        assert_eq!(button.accesskit_node().toggled(), Some(Toggled::True));
        assert_eq!(
            button.accesskit_node().description().as_deref(),
            Some("Hide the Tools panel")
        );
        let drawn = icons_in(&harness, button.rect());
        assert_eq!(drawn, [icon.filled().name()], "{position:?}, shown");
        toggle(&mut harness, Way::Button);
        let drawn = icons_in(&harness, toolbar_tools(&harness).rect());
        assert_eq!(drawn, [icon.name()], "{position:?}, hidden");
    }
}

/// Shown again, the Tools panel comes back as it was: its tab, its sections open and its
/// width, none of which hiding it changes.
#[test]
fn shown_again_the_tools_panel_keeps_its_tab_sections_and_width() {
    let settings = Settings {
        panel_width: Some(400.0),
        ..Settings::default()
    };
    let mut harness = started(&settings);
    harness.get_by_role_and_label(Role::Tab, "Effects").click();
    harness.run();
    let tab = harness.state().shell.workspace.panel_tab;
    harness
        .get_by_role_and_label(Role::Button, "Vignetting")
        .click();
    harness.run();
    let sections = harness.state().shell.workspace.sections.clone();
    assert_eq!(sections.get("vignetting"), Some(&true));
    let panel = panel_rect(&harness);
    toggle(&mut harness, Way::Button);
    assert!(!panel_drawn(&harness));
    toggle(&mut harness, Way::Button);
    assert_eq!(panel_rect(&harness), panel);
    assert_eq!(harness.state().shell.workspace.sections, sections);
    assert_eq!(panel.width(), 400.0);
    assert_eq!(harness.state().shell.workspace.panel_tab, tab);
}

/// Hidden, the Tools panel stays hidden at the next start: `tools_panel.shown` is written,
/// and read back as the app starts, the panel not drawn.
#[test]
fn a_hidden_tools_panel_is_kept_for_the_next_start() {
    let folder = crate::testing::settings::Folder::new("tools-panel-shown");
    let mut harness = kept_bench(&folder);
    harness.run();
    toggle(&mut harness, Way::Button);
    harness.state_mut().keeper.flush();
    assert!(folder.text().contains("[tools_panel]\nshown = false"));
    let (_, kept) = Keeper::open(folder.storage());
    assert!(!kept.panel_shown);
    let again = started(&kept);
    assert!(!panel_drawn(&again));
}

/// Where `--conf` sets `tools_panel.shown` for the run, the Tools panel can be neither
/// hidden nor shown from the Toolbar or View › Panels, as the settings store refuses the
/// change: the button and the item are disabled, saying why, as a Settings row does, and
/// Ctrl+Shift+T changes nothing (decision 43).
#[test]
fn a_tools_panel_shown_given_by_conf_draws_its_item_and_button_disabled() {
    let mut harness = bench_given(OperatingSystem::Nix, &["tools_panel.shown=false"]);
    harness.run();
    assert!(!panel_drawn(&harness));
    let why = Some("Set by --conf for this run".to_owned());
    let button = toolbar_tools(&harness);
    assert!(button.accesskit_node().is_disabled());
    assert_eq!(button.accesskit_node().description(), why);
    press_key(&mut harness);
    harness.run();
    assert!(!panel_drawn(&harness));
    assert!(!harness.state().shell.panel_shown);
    harness.key_press(Key::F10);
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "View")
        .click();
    harness.run();
    harness
        .get_by_role_and_label(Role::MenuItem, "Panels")
        .click();
    harness.run();
    let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Tools");
    assert!(item.accesskit_node().is_disabled());
    assert_eq!(item.accesskit_node().description(), why);
}

/// The Toolbar's Tools fixed by `--conf` says why once, first in its tooltip, then its
/// name and keys, then what a press would do.
#[test]
fn a_tools_panel_shown_given_by_conf_says_why_once_in_its_tooltip() {
    let mut harness = bench_given(OperatingSystem::Nix, &["tools_panel.shown=false"]);
    harness.run();
    toolbar_tools(&harness).hover();
    harness.run();
    let tip = "Set by --conf for this run\nTools (Ctrl+Shift+T)\nShow the Tools panel";
    assert!(harness.query_by_label(tip).is_some(), "{tip}");
}

/// An action that reveals a tool shows the hidden Tools panel first: View › Collections'
/// L and File › Export…'s Ctrl+E, each drawing the panel with its tool's section open, and
/// Find Tool…'s Ctrl+Shift+F, drawing it with its search open.
#[test]
fn an_action_that_reveals_a_tool_shows_the_tools_panel_first() {
    for (key, modifiers, tool) in [
        (Key::L, Modifiers::NONE, Some(collections::ID)),
        (Key::E, Modifiers::COMMAND, Some(export::ID)),
        (Key::F, Modifiers::COMMAND | Modifiers::SHIFT, None),
    ] {
        let mut harness = started(&Settings::default());
        toggle(&mut harness, Way::Button);
        assert!(!panel_drawn(&harness), "{tool:?}");
        harness.key_press_modifiers(modifiers, key);
        harness.run();
        // Its edge drawn: Find Tool…'s field takes its tab bar's place.
        let edge = harness.query_by_role_and_label(Role::Splitter, "Tools panel width");
        assert!(edge.is_some(), "{tool:?}");
        let workspace = &harness.state().shell.workspace;
        match tool {
            Some(tool) => assert_eq!(workspace.sections.get(tool), Some(&true), "{tool}"),
            None => {
                assert!(workspace.find.is_some());
                harness.get_by_role_and_label(Role::SearchInput, "Find a tool");
            }
        }
    }
}

/// Hiding the Tools panel closes Find Tool…'s search, as Esc would, so a hidden panel
/// keeps no Escape: White Balance's picker, turned on by K, ends on the next Esc.
#[test]
fn hiding_the_tools_panel_closes_find_tool_and_leaves_escape_to_the_photo() {
    let mut harness = started(&Settings::default());
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    harness.run();
    assert!(harness.state().shell.workspace.find.is_some());
    toggle(&mut harness, Way::Button);
    assert!(!panel_drawn(&harness));
    assert!(harness.state().shell.workspace.find.is_none());
    harness.key_press(Key::K);
    harness.run();
    assert_eq!(harness.state().shell.cursors.mode.chosen(), SPOT);
    harness.key_press(Key::Escape);
    harness.run();
    let chosen = harness.state().shell.cursors.mode.chosen();
    assert_eq!(chosen, cursors::Cursor::SELECT);
    assert_eq!(harness.state().mirror.pickers.active(), None);
}

/// While the Tools panel is hidden, its Scopes are not drawn, so the session is asked to
/// count nothing; shown again, it is asked for the graph the open section shows.
#[test]
fn a_hidden_tools_panel_asks_for_no_scopes() {
    let mut harness = started(&Settings::default());
    let histogram = Command::Scopes(Some(Graphs {
        histogram: true,
        ..Graphs::default()
    }));
    assert_eq!(scopes_sent(&harness), std::slice::from_ref(&histogram));
    toggle(&mut harness, Way::Button);
    assert_eq!(scopes_sent(&harness)[1..], [Command::Scopes(None)]);
    toggle(&mut harness, Way::Button);
    assert_eq!(scopes_sent(&harness)[2..], [histogram]);
}

/// While the Tools panel is hidden, F6 goes from the Browser's edge back to the Toolbar,
/// its region skipped.
#[test]
fn f6_skips_the_tools_panel_while_it_is_hidden() {
    let mut harness = bench(OperatingSystem::Windows);
    harness.run();
    toggle(&mut harness, Way::Button);
    assert!(!panel_drawn(&harness));
    // The Toolbar's menu button, the viewer bar's first, the Browser's edge, and the
    // Toolbar again.
    let mut names = Vec::new();
    for _ in 0..4 {
        harness.key_press(Key::F6);
        harness.run();
        names.push(focused_name(&harness));
    }
    assert_eq!(names, ["Menu", "Proof margin", "Browser width", "Menu"]);
}

/// In Touch mode's portrait the Tools panel is a bottom sheet, shown whether or not it was
/// hidden before: View › Panels › Tools and the Toolbar's Tools are disabled, saying why,
/// the item checked and the button on, its icon filled, its tooltip with no Hide or Show,
/// and the sheet stays as it is; Ctrl+Shift+T changes nothing.
#[test]
fn in_portrait_the_tools_panel_s_toggle_is_disabled_saying_why() {
    let why = "Touch mode always shows the Tools panel as a sheet in portrait.";
    for shown in [true, false] {
        let settings = Settings {
            mode: Mode::Touch,
            panel_shown: shown,
            ..Settings::default()
        };
        // Wide enough for the Toolbar's Tools, which folds under » in a narrower one.
        let size = egui::vec2(1300.0, 1680.0);
        let mut harness = bench_in(OperatingSystem::Windows, &settings, size, 1.0);
        harness.run();
        let sheet = harness
            .get_by_role_and_label(Role::Splitter, "Tools panel height")
            .rect();
        let button = toolbar_tools(&harness);
        assert!(button.accesskit_node().is_disabled(), "{shown}");
        assert_eq!(button.accesskit_node().description().as_deref(), Some(why));
        assert_eq!(button.accesskit_node().toggled(), Some(Toggled::True));
        let drawn = icons_in(&harness, button.rect());
        assert_eq!(drawn, [Icon::ToolsPanelRight.filled().name()], "{shown}");
        // A tap shows its tooltip: why and its name, and no Hide or Show that no press
        // does.
        let at = button.rect().center();
        tap(&mut harness, at);
        let tip = format!("{why}\nTools (Ctrl+Shift+T)");
        let tips = harness.query_all_by_role(Role::Label);
        let tips: Vec<_> = tips
            .filter_map(|label| label.accesskit_node().value())
            .collect();
        assert!(tips.contains(&tip), "{shown}: {tips:?}");
        press_key(&mut harness);
        harness.run();
        assert_eq!(harness.state().shell.panel_shown, shown);
        choose_in_menu(&mut harness);
        harness.run();
        let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Tools");
        assert!(item.accesskit_node().is_disabled(), "{shown}");
        assert_eq!(item.accesskit_node().description().as_deref(), Some(why));
        assert_eq!(item.accesskit_node().toggled(), Some(Toggled::True));
        assert_eq!(harness.state().shell.panel_shown, shown);
        harness.key_press(Key::Escape);
        harness.run();
        let after = harness.get_by_role_and_label(Role::Splitter, "Tools panel height");
        assert_eq!(after.rect(), sheet, "{shown}");
    }
}

/// A reveal in Touch mode's portrait, where the Tools panel is a bottom sheet drawn
/// whether or not it was hidden, leaves it hidden: View › Collections' L and Find Tool…'s
/// Ctrl+Shift+F open their tool or search in the sheet, and back in landscape the panel
/// is still hidden.
#[test]
fn a_reveal_in_portrait_leaves_the_tools_panel_hidden() {
    let landscape = egui::vec2(1680.0, 1200.0);
    let settings = Settings {
        mode: Mode::Touch,
        ..Settings::default()
    };
    for (key, modifiers) in [
        (Key::L, Modifiers::NONE),
        (Key::F, Modifiers::COMMAND | Modifiers::SHIFT),
    ] {
        let mut harness = bench_in(OperatingSystem::Windows, &settings, landscape, 1.0);
        harness.run();
        toggle(&mut harness, Way::Button);
        assert!(!panel_drawn(&harness), "{key:?}");
        harness.set_size(egui::vec2(landscape.y, landscape.x));
        harness.run();
        harness.get_by_role_and_label(Role::Splitter, "Tools panel height");
        harness.key_press_modifiers(modifiers, key);
        harness.run();
        assert!(!harness.state().shell.panel_shown, "{key:?}");
        harness.set_size(landscape);
        harness.run();
        assert!(!panel_drawn(&harness), "{key:?}");
    }
}

/// Find Tool…'s search, opened in Touch mode's portrait on a Tools panel hidden in
/// landscape, closes as landscape hides the panel again, so it keeps no Escape: White
/// balance's picker, turned on by K, ends on the next Esc.
#[test]
fn back_in_landscape_a_hidden_tools_panel_closes_find_tool() {
    let landscape = egui::vec2(1680.0, 1200.0);
    let settings = Settings {
        mode: Mode::Touch,
        ..Settings::default()
    };
    let mut harness = bench_in(OperatingSystem::Windows, &settings, landscape, 1.0);
    harness.run();
    toggle(&mut harness, Way::Button);
    harness.set_size(egui::vec2(landscape.y, landscape.x));
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    harness.run();
    assert!(harness.state().shell.workspace.find.is_some());
    harness.set_size(landscape);
    harness.run();
    assert!(!panel_drawn(&harness));
    assert!(harness.state().shell.workspace.find.is_none());
    harness.key_press(Key::K);
    harness.run();
    assert_eq!(harness.state().shell.cursors.mode.chosen(), SPOT);
    harness.key_press(Key::Escape);
    harness.run();
    let chosen = harness.state().shell.cursors.mode.chosen();
    assert_eq!(chosen, cursors::Cursor::SELECT);
    assert_eq!(harness.state().mirror.pickers.active(), None);
}
