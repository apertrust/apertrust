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

//! The Colour Equalizer's page through the app's frame: its Options group is one group
//! under every tab, and its Curve smoothing row shows in it on the Hue tab alone, as darktable's
//! `gui_changed` shows it (`docs/tools/colour-equalizer.md`).

use apertrust_ui::components::ShownAs;

use super::*;

/// Whether the Curve smoothing slider is drawn, with the tool's Options group open and the tab
/// `tab` chosen on the Adjust tab of the Tools panel.
fn curve_smoothing_on(tab: &str) -> bool {
    let folder = crate::testing::settings::Folder::new("colour-equalizer-curve-smoothing");
    let mut harness = tools_panel(&folder);
    let shell = &mut harness.state_mut().shell;
    shell.choose_tab(ADJUST);
    shell.set_section_open("colour_equalizer", true);
    shell.toggle_group("colour_equalizer", "options");
    harness.run();
    if tab != "Hue" {
        harness.get_by_role_and_label(Role::Tab, tab).click();
        harness.run();
    }
    // Options is there on every tab, whichever row it holds.
    harness.get_by_role_and_label(Role::Slider, "White point");
    harness
        .query_by_role_and_label(Role::Slider, "Curve smoothing")
        .is_some()
}

#[test]
fn curve_smoothing_shows_on_the_hue_tab_only() {
    assert_eq!(
        ["Hue", "Saturation", "Lightness"].map(curve_smoothing_on),
        [true, false, false]
    );
}

/// Its Options group is an options group (decision 100): closed at first, named "Options,
/// options" to a screen reader, its title after its mark, and a press on the mark opens it.
#[test]
fn its_options_group_is_marked_and_a_press_on_it_opens_the_group() {
    let mut harness = opened("Hue");
    let row = harness
        .get_by_role_and_label(Role::Button, "Options, options")
        .rect();
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, "White point")
            .is_none()
    );
    // The title starts after the mark, where a plain collapsible group's would start at
    // the row's start; the mark's size and its 3 points are the `options-groups` snapshot's
    // (`crates/ui/tests/components.rs`).
    let title = harness
        .output()
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.text() == "OPTIONS" => Some(text.pos.x),
            _ => None,
        })
        .expect("the title is drawn");
    assert!(title - row.left() > 3.0, "{} from {}", title, row.left());
    harness.hover_at(egui::pos2(row.left() + 2.0, row.center().y));
    harness.run();
    harness.drag_at(egui::pos2(row.left() + 2.0, row.center().y));
    harness.drop_at(egui::pos2(row.left() + 2.0, row.center().y));
    harness.run();
    harness.run();
    harness.get_by_role_and_label(Role::Slider, "White point");
}

/// The Colour Equalizer's graph, named for a screen reader as the page names it.
const GRAPH: &str = "Colour Equalizer, curve";

/// The app with the Colour Equalizer opened, in a window tall enough to show its page, and
/// `tab` chosen.
fn opened(tab: &str) -> Harness<'static, Bench> {
    let size = egui::vec2(1200.0, 3000.0);
    let mut harness = bench_in(OperatingSystem::Mac, &Settings::default(), size, 1.0);
    harness
        .state_mut()
        .shell
        .set_section_open("colour_equalizer", true);
    harness.run();
    if tab != "Hue" {
        harness.get_by_role_and_label(Role::Tab, tab).click();
        harness.run();
        harness.run();
    }
    harness
}

/// The labels of the sliders drawn.
fn sliders(harness: &Harness<'_, Bench>) -> Vec<String> {
    (harness.query_all_by_role(Role::Slider))
        .filter_map(|node| node.accesskit_node().label())
        .collect()
}

/// Whether a `SetControl` of `control` of the tool was sent since the test last looked.
fn wrote(harness: &Harness<'_, Bench>, control: &str) -> bool {
    (harness.state().commands().into_iter()).any(|command| {
        matches!(
            &command,
            Command::SetControl { tool, control: written, .. }
                if tool == "colour_equalizer" && written == control
        )
    })
}

/// Each of the three tabs opens in darktable's graph, with its eight nodes named for a screen
/// reader and no row of sliders; Show as Sliders swaps the graph for the same eight, red to
/// magenta, which the choice keeps for the tool; and a node's arrow key writes the same control
/// in either view (decision 31).
#[test]
fn each_tab_opens_in_its_graph_and_show_as_sliders_shows_its_eight_nodes() {
    let colours = [
        "Red", "Orange", "Yellow", "Green", "Cyan", "Blue", "Purple", "Magenta",
    ];
    for (tab, word, control) in [
        ("Hue", "hue", "red_hue"),
        ("Saturation", "saturation", "red_saturation"),
        ("Lightness", "lightness", "red_lightness"),
    ] {
        let mut harness = opened(tab);
        let nodes: Vec<String> = colours.iter().map(|c| format!("{c} {word}")).collect();
        let drawn = |harness: &Harness<'_, Bench>| {
            let mut names = sliders(harness);
            names.retain(|name| name != "Range shift");
            names
        };
        // The graph, at first: the nodes as its sliders, the switch lit on it.
        assert!(
            harness
                .query_by_role_and_label(Role::Group, GRAPH)
                .is_some()
        );
        assert_eq!(drawn(&harness), nodes, "{tab}");
        let graph = harness.get_by_role_and_label(Role::RadioButton, "Show as Graph");
        assert_eq!(graph.accesskit_node().toggled(), Some(Toggled::True));
        harness.state_mut().forget_sent();
        harness.get_by_role_and_label(Role::Group, GRAPH).focus();
        harness.run();
        harness.key_press(Key::ArrowRight);
        harness.run();
        assert!(
            wrote(&harness, control),
            "{tab} graph: {:?}",
            harness.state().commands()
        );

        harness
            .get_by_role_and_label(Role::RadioButton, "Show as Sliders")
            .click();
        harness.run();
        harness.run();
        assert!(
            harness
                .query_by_role_and_label(Role::Group, GRAPH)
                .is_none()
        );
        assert_eq!(drawn(&harness), nodes, "{tab}");
        let sliders = harness.get_by_role_and_label(Role::RadioButton, "Show as Sliders");
        assert_eq!(sliders.accesskit_node().toggled(), Some(Toggled::True));
        harness.state_mut().forget_sent();
        harness
            .get_by_role_and_label(Role::Slider, &nodes[0])
            .focus();
        harness.run();
        harness.key_press(Key::ArrowRight);
        harness.run();
        assert!(
            wrote(&harness, control),
            "{tab} sliders: {:?}",
            harness.state().commands()
        );
        assert_eq!(
            harness.state().shell.shown_as("colour_equalizer"),
            apertrust_ui::components::ShownAs::Sliders
        );
    }
}

/// A middle-click on the graph of each of the three tabs shows Sliders, the change the switch
/// makes, as darktable's middle-click switches its two layouts, and a primary click on it
/// shows the graph still.
#[test]
fn a_middle_click_on_the_graph_shows_sliders_and_a_primary_click_does_not() {
    for tab in ["Hue", "Saturation", "Lightness"] {
        let mut harness = opened(tab);
        let shown =
            |harness: &Harness<'_, Bench>| harness.state().shell.shown_as("colour_equalizer");
        assert_eq!(shown(&harness), ShownAs::Graph, "{tab}");
        harness.get_by_role_and_label(Role::Group, GRAPH).click();
        harness.run();
        harness.run();
        assert_eq!(
            shown(&harness),
            ShownAs::Graph,
            "{tab} after a primary click"
        );
        harness
            .get_by_role_and_label(Role::Group, GRAPH)
            .click_button_modifiers(egui::PointerButton::Middle, Modifiers::NONE);
        harness.run();
        harness.run();
        assert_eq!(shown(&harness), ShownAs::Sliders, "{tab}");
        assert!(
            harness
                .query_by_role_and_label(Role::Group, GRAPH)
                .is_none(),
            "{tab}"
        );
        let sliders = harness.get_by_role_and_label(Role::RadioButton, "Show as Sliders");
        assert_eq!(sliders.accesskit_node().toggled(), Some(Toggled::True));
    }
}
