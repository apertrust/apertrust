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

//! AgX's page of Apertrust's own through the app's frame (decision 141): two tabs,
//! Tones and Colours, Look, Curve and Per colour closed at first, Colour adjustments
//! drawn the other way round from the control it stores, and Match Exposure an item of
//! the tool's ⋯ with no button on the page (`docs/tools/agx.md`).

use super::*;
use apertrust_tools::processing::tone_mapping::ToneMapping;

/// The Tools panel on the Adjust tab with AgX's section open.
fn agx_panel(folder: &crate::testing::settings::Folder) -> Harness<'static, ToolsPanel> {
    let mut harness = tools_panel(folder);
    let shell = &mut harness.state_mut().shell;
    shell.choose_tab(ADJUST);
    shell.set_section_open("tone_mapping", true);
    harness.run();
    harness
}

/// Whether `label` is drawn, as a slider, a switch or a button.
fn drawn(harness: &Harness<'_, ToolsPanel>, label: &str) -> bool {
    harness.query_by_label(label).is_some()
}

/// The two tabs, and each tab's closed groups: Look and Curve on Tones, Per colour on
/// Colours, their rows drawn once opened and the everyday rows from the start.
#[test]
fn agx_has_two_tabs_and_its_groups_closed_at_first() {
    let folder = crate::testing::settings::Folder::new("agx-page-tabs");
    let mut harness = agx_panel(&folder);
    // Tones: the everyday rows, and the closed groups' titles.
    for label in [
        "White point",
        "Black point",
        "Curve contrast",
        "Highlight roll-off",
    ] {
        assert!(drawn(&harness, label), "{label}");
    }
    assert!(drawn(&harness, "Shadow roll-off"));
    for group in ["Look", "Curve"] {
        let button = harness.get_by_role_and_label(Role::Button, group);
        assert_eq!(button.accesskit_node().data().is_expanded(), Some(false));
    }
    for hidden in ["Look gain", "Subject exposure", "Fit margin", "Curve gamma"] {
        assert!(!drawn(&harness, hidden), "{hidden}");
    }
    // Opened, Curve holds its rows, Curve gamma only while Keep S-shape is off.
    harness
        .state_mut()
        .shell
        .set_group_open("tone_mapping", "agx_look", true);
    harness
        .state_mut()
        .shell
        .set_group_open("tone_mapping", "agx_curve", true);
    harness.run();
    for label in [
        "Look gain",
        "Look shadow lift",
        "Look brightness",
        "Subject exposure",
        "Subject brightness",
        "Highlights start",
        "Shadows start",
        "Output white",
        "Output black",
        "Keep S-shape",
        "Curve gamma",
        "Fit margin",
    ] {
        assert!(drawn(&harness, label), "{label}");
    }
    // The old words are gone.
    for old in [
        "White relative exposure",
        "Pivot relative exposure",
        "Settings",
    ] {
        assert!(!drawn(&harness, old), "{old}");
    }

    harness.get_by_role_and_label(Role::Tab, "Colours").click();
    harness.run();
    for label in ["Look saturation", "Keep hues"] {
        assert!(drawn(&harness, label), "{label}");
    }
    let per_colour = harness.get_by_role_and_label(Role::Button, "Per colour");
    assert_eq!(
        per_colour.accesskit_node().data().is_expanded(),
        Some(false)
    );
    for hidden in ["Colour adjustments", "Red fade", "Base primaries"] {
        assert!(!drawn(&harness, hidden), "{hidden}");
    }
    harness
        .state_mut()
        .shell
        .set_group_open("tone_mapping", "agx_per_colour", true);
    harness.run();
    for label in [
        "Colour adjustments",
        "Red fade",
        "Red hue shift",
        "Blue fade",
        "Reverse all",
        "Red restore",
        "Blue hue back",
        "Base primaries",
        "Before the curve",
        "After the curve",
    ] {
        assert!(drawn(&harness, label), "{label}");
    }
}

/// The Method row comes first under Tone mapping's header, above its tabs (decision 142):
/// one segment, AgX, chosen, its tooltip saying what AgX is for. On Tones it is over the
/// first rows, and it stays on Colours; pressing the chosen segment sends nothing.
#[test]
fn the_tones_tab_shows_the_method_row_first() {
    let folder = crate::testing::settings::Folder::new("agx-page-method");
    let mut harness = agx_panel(&folder);
    let top = |h: &Harness<'_, ToolsPanel>, role, label: &str| {
        h.get_by_role_and_label(role, label).rect().top()
    };
    let header = top(&harness, Role::Button, "Tone mapping");
    let method = top(&harness, Role::RadioGroup, "Method");
    // The segments on the Method row's line, Scopes' view buttons apart.
    let row = harness
        .get_by_role_and_label(Role::RadioGroup, "Method")
        .rect();
    let segments: Vec<String> = harness
        .get_all_by_role(Role::RadioButton)
        .filter(|segment| row.contains(segment.rect().center()))
        .map(|segment| segment.accesskit_node().label().unwrap_or_default())
        .collect();
    assert_eq!(segments, ["AgX"]);
    let agx = harness.get_by_role_and_label(Role::RadioButton, "AgX");
    assert_eq!(
        agx.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    assert!(header < method);
    assert!(method < top(&harness, Role::Tab, "Tones"));
    assert!(method < top(&harness, Role::Slider, "White point"));
    harness.get_by_role_and_label(Role::Tab, "Colours").click();
    harness.run();
    let method = top(&harness, Role::RadioGroup, "Method");
    assert!(method < top(&harness, Role::Tab, "Colours"));
    assert!(method < top(&harness, Role::Slider, "Look saturation"));
    harness.state_mut().forget_sent();
    harness
        .get_by_role_and_label(Role::RadioButton, "AgX")
        .click();
    harness.run();
    assert!(harness.state().commands().is_empty());
}

/// Colour adjustments shows on at the defaults, where darktable's disable adjustments is
/// off (the press writing the control the other way is `agx_draws_tones_and_colours_…`'s,
/// at the panel's level, where changes are seen).
#[test]
fn colour_adjustments_is_drawn_on_where_darktable_s_disable_adjustments_is_off() {
    let folder = crate::testing::settings::Folder::new("agx-page-adjustments");
    let mut harness = agx_panel(&folder);
    harness.get_by_role_and_label(Role::Tab, "Colours").click();
    harness
        .state_mut()
        .shell
        .set_group_open("tone_mapping", "agx_per_colour", true);
    harness.run();
    let switch = harness.get_by_role_and_label(Role::Switch, "Colour adjustments");
    assert_eq!(
        switch.accesskit_node().data().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
}

/// Match Exposure is an item of AgX's ⋯, after Reset, and Fit to photo's line holds its
/// picker alone: no button for it on the page.
#[test]
fn match_exposure_is_in_the_options_and_not_on_the_page() {
    let folder = crate::testing::settings::Folder::new("agx-page-match");
    let mut harness = agx_panel(&folder);
    assert!(drawn(&harness, "Fit to photo"));
    assert!(!drawn(&harness, "Match Exposure"));
    harness
        .get_by_role_and_label(Role::Button, "Tone mapping options")
        .click();
    harness.run();
    let top = |h: &Harness<'_, ToolsPanel>, words: &str| {
        h.get_by_role_and_label(Role::MenuItem, words).rect().top()
    };
    assert!(top(&harness, "Reset") < top(&harness, "Match Exposure"));
}

/// The bench with AgX's section open in the Adjust tab on its Tones tab, the photo open
/// from its folder and live with AgX holding `set`, what the app sent so far looked at.
fn tones_bench(set: &[(&str, ControlValue)]) -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    let bench = harness.state_mut();
    bench.shell.choose_tab(ADJUST);
    bench.shell.set_section_open("tone_mapping", true);
    bench.open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
    report_agx(&mut harness, set);
    harness.state_mut().forget_sent();
    harness
}

/// The same on its Colours tab.
fn colours_bench(set: &[(&str, ControlValue)]) -> Harness<'static, Bench> {
    let mut harness = tones_bench(set);
    harness.get_by_role_and_label(Role::Tab, "Colours").click();
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The session's values with AgX holding `set`, through the last command sent.
fn report_agx(harness: &mut Harness<'static, Bench>, set: &[(&str, ControlValue)]) {
    let mut values = photo_values(0.0, harness.state().record.count());
    let at = values
        .tools
        .iter()
        .position(|tool| tool.tool == "tone_mapping");
    values.tools[at.expect("AgX among the tools")] = crate::testing::tool_panel::agx_holding(set);
    harness.state().queue(Event::Values(values));
    harness.run();
}

/// What Colour style shows, as screen readers read it.
fn colour_style(harness: &Harness<'static, Bench>) -> Option<String> {
    let row = harness.get_by_role_and_label(Role::ComboBox, "Colour style");
    row.accesskit_node().value().as_deref().map(str::to_owned)
}

/// Colour style, through the frame (decision 120): at the defaults it shows Blender-like;
/// choosing Smooth sends one `ApplyPreset` and nothing else; once the session reports the
/// controls that option wrote the row shows Smooth, and once one of them moves, a Per
/// colour slider, it shows Custom, but not while a control it does not write moves, Contrast
/// or Keep hues.
#[test]
fn colour_style_sends_one_change_and_shows_the_option_the_values_hold() {
    let mut harness = colours_bench(&[]);
    assert_eq!(colour_style(&harness).as_deref(), Some("Blender-like"));
    // Under the Method row, the row is below the bench's height until scrolled to.
    harness
        .get_by_role_and_label(Role::ComboBox, "Colour style")
        .scroll_to_me();
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, "Colour style")
        .click();
    harness.run();
    harness.get_by_label("Smooth").click();
    harness.run();
    let applied = Command::ApplyPreset {
        tool: "tone_mapping".to_owned(),
        preset: "agx_colour_style".to_owned(),
        option: "smooth".to_owned(),
    };
    assert_eq!(harness.state().commands(), [applied]);

    // The session writes the option's values and reports them.
    let image = apertrust_tools::testing::image();
    let writes = ToneMapping
        .preset("agx_colour_style", "smooth", &image)
        .unwrap();
    let held: Vec<(&str, ControlValue)> = writes.iter().map(|(c, v)| (c, v.clone())).collect();
    report_agx(&mut harness, &held);
    assert_eq!(colour_style(&harness).as_deref(), Some("Smooth"));
    for (control, moved, shown) in [
        ("agx_contrast", 2.0, "Smooth"),
        ("agx_keep_hues", 10.0, "Smooth"),
        ("agx_red_hue_shift", 10.0, "Custom"),
    ] {
        let mut moved_held = held.clone();
        moved_held.push((control, ControlValue::Number(moved)));
        report_agx(&mut harness, &moved_held);
        assert_eq!(colour_style(&harness).as_deref(), Some(shown), "{control}");
    }
}

const STRIP: &str = "Tone mapping, graph of the tone curve";

/// The points of the longest curve painted inside the strip: AgX's tone curve, 201 samples.
fn strip_curve(harness: &Harness<'_, Bench>) -> Option<Vec<egui::Pos2>> {
    let strip = harness.get_by_label(STRIP).rect().expand(1.0);
    (harness.output().shapes.iter())
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Path(path) if strip.contains_rect(path.visual_bounding_rect()) => {
                Some(path.points.clone())
            }
            _ => None,
        })
        .max_by_key(Vec::len)
}

/// The strip is Tones' first row and Colours has none; it draws AgX's curve, redrawn as
/// the session reports Contrast moved, and a control the curve does not depend on, Saturation,
/// leaves it as it was.
#[test]
fn the_strip_is_on_tones_and_follows_the_curve_s_controls() {
    let mut harness = tones_bench(&[]);
    let top = |h: &Harness<'static, Bench>, label: &str| h.get_by_label(label).rect().top();
    assert!(top(&harness, STRIP) < top(&harness, "Fit to photo"));
    let at_defaults = strip_curve(&harness).expect("the curve is drawn");
    assert_eq!(at_defaults.len(), 201);

    report_agx(
        &mut harness,
        &[("agx_saturation", ControlValue::Number(150.0))],
    );
    assert_eq!(strip_curve(&harness), Some(at_defaults.clone()));
    report_agx(&mut harness, &[("agx_contrast", ControlValue::Number(2.0))]);
    let flatter = strip_curve(&harness).expect("the curve is drawn");
    assert_eq!(flatter.len(), 201);
    assert_ne!(flatter, at_defaults);

    harness.get_by_role_and_label(Role::Tab, "Colours").click();
    harness.run();
    assert!(harness.query_by_label(STRIP).is_none());
}
