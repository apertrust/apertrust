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

use crate::testing::tool_panel::{
    FIT, FIT_READING, LocalContrast, METHOD, MIDTONES, Wanded, panel, set, shape, untouched,
};
use crate::tool_panel::*;
use apertrust_tools::processing::colour_calibration::ColourCalibration;
use apertrust_tools::testing::Sample;
use apertrust_tools::{Group, GroupKind, Row};
use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

/// Every collapsible group keeps the id the app keeps its open state by
/// (`edit.groups`), so one opened stays open (decision 100): each tool's and utility's,
/// in its page's order, options groups among them, and none of its plain groups.
#[test]
fn every_collapsible_group_keeps_its_id() {
    let definitions = apertrust_tools::TOOLS
        .iter()
        .map(|tool| &tool.definition().tool)
        .chain(apertrust_tools::utility::UTILITIES.iter().map(|u| &u.tool));
    let mut kept = Vec::new();
    for tool in definitions {
        let mut rows: Vec<&Row> = Vec::new();
        fn walk<'r>(list: &'r [Row], into: &mut Vec<&'r Row>) {
            for row in list {
                into.push(row);
                walk(row.rows(), into);
            }
        }
        for tab in tool.tabs {
            walk(tab.rows, &mut rows);
        }
        walk(tool.before, &mut rows);
        walk(tool.after, &mut rows);
        kept.extend(rows.into_iter().filter_map(|row| match row {
            Row::Group(Group {
                id,
                kind: GroupKind::Collapsible | GroupKind::Options,
                ..
            }) => Some((tool.id, *id)),
            _ => None,
        }));
    }
    kept.sort_unstable();
    assert_eq!(
        kept,
        [
            ("colour_balance", "by_tone"),
            ("colour_balance", "hue_shift_and_contrast"),
            ("colour_balance", "tonal_ranges"),
            ("colour_calibration", "black_and_white"),
            ("colour_calibration", "blue"),
            ("colour_calibration", "brightness"),
            ("colour_calibration", "calibrate_with_colour_checker"),
            ("colour_calibration", "colourfulness"),
            ("colour_calibration", "green"),
            ("colour_calibration", "picker"),
            ("colour_calibration", "red"),
            ("colour_equalizer", "options"),
            ("crop", "margins"),
            ("curves", "options"),
            ("demosaic", "capture_sharpen_controls"),
            ("dynamic_range", "agx_curve"),
            ("dynamic_range", "agx_look"),
            ("dynamic_range", "sigmoid_output"),
            ("export", "global"),
            ("export", "metadata"),
            ("exposure", "picker"),
            ("import", "after_import"),
            ("import", "destination"),
            ("import", "filters"),
            ("import", "metadata"),
            ("import", "naming"),
            ("import", "source"),
            ("lens_correction", "fine_tuning"),
            ("lens_correction", "manual_vignette_correction"),
            ("levels", "options"),
            ("metadata", "basic"),
            ("metadata", "camera"),
            ("metadata", "content"),
            ("metadata", "creator"),
            ("metadata", "exposure"),
            ("metadata", "gps"),
            ("metadata", "lens"),
            ("metadata", "location"),
            ("metadata", "rights"),
            ("metadata", "status"),
            ("rotate_and_perspective", "manual_perspective"),
            ("tone_equalizer", "zones"),
            ("white_balance", "raw_multipliers"),
        ]
    );
}

const BIAS: &str = "tool-sample-control-bias-full";

#[test]
fn a_collapsible_group_starts_closed_and_opens_and_closes() {
    let mut harness = shape(untouched(&Sample));
    let group = harness.get_by_role_and_label(Role::Button, MIDTONES);
    assert_eq!(group.accesskit_node().data().is_expanded(), Some(false));
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, METHOD)
            .is_none()
    );
    group.click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Group {
            tool: "sample",
            group: "midtones"
        }]
    );
    harness.run();
    let group = harness.get_by_role_and_label(Role::Button, MIDTONES);
    assert_eq!(group.accesskit_node().data().is_expanded(), Some(true));
    harness.get_by_role_and_label(Role::ComboBox, METHOD);
    // Enter closes it again from the keyboard.
    group.focus();
    harness.run();
    harness.key_press(Key::Enter);
    harness.run();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::ComboBox, METHOD)
            .is_none()
    );
    assert_eq!(harness.state().changes.len(), 2);
}

#[test]
fn a_closed_group_says_how_many_of_its_controls_are_set() {
    let mut state = untouched(&Sample);
    set(
        &mut state,
        "method",
        ControlValue::Choice(1),
        Some(Mark::Kept),
    );
    set(
        &mut state,
        "bias",
        ControlValue::Number(40.0),
        Some(Mark::Kept),
    );
    let mut harness = shape(state);
    let group = harness.get_by_role_and_label(Role::Button, MIDTONES);
    assert_eq!(
        group.accesskit_node().description().as_deref(),
        Some("2 set")
    );
    // Its tooltip, while what is set is out of sight, as the wireframe's "Margins: 1 set".
    let tip = format!("{MIDTONES}: 2 set");
    group.hover();
    harness.run();
    assert!(harness.query_by_label(&tip).is_some(), "{tip}");
    // A control in a row its mode hides is not counted: back to even, the bias set
    // is out of the count, and so is the tooltip.
    set(
        &mut harness.state_mut().state,
        "method",
        ControlValue::Choice(0),
        Some(Mark::Kept),
    );
    harness.run();
    let group = harness.get_by_role_and_label(Role::Button, MIDTONES);
    assert_eq!(group.accesskit_node().description(), None);
    assert!(harness.query_by_label(&tip).is_none());
    // Hovering reports nothing.
    assert!(harness.state().changes.is_empty());
}

#[test]
fn a_row_following_a_mode_shows_only_in_that_mode() {
    let mut harness = shape(untouched(&Sample));
    harness
        .get_by_role_and_label(Role::Button, MIDTONES)
        .click();
    harness.run();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, BIAS)
            .is_none()
    );
    // Biased, as the list chooses it: the bias row shows.
    harness
        .get_by_role_and_label(Role::ComboBox, METHOD)
        .click();
    harness.run();
    harness
        .get_by_label("tool-sample-control-method-option-biased")
        .click();
    harness.run();
    harness.run();
    harness.get_by_role_and_label(Role::Slider, BIAS);
    // Even again: it hides.
    harness
        .get_by_role_and_label(Role::ComboBox, METHOD)
        .click();
    harness.run();
    harness
        .get_by_label("tool-sample-control-method-option-even")
        .click();
    harness.run();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Slider, BIAS)
            .is_none()
    );
    let method = |option| Change::Set {
        tool: "sample",
        control: "method",
        value: ControlValue::Choice(option),
        done: true,
    };
    assert_eq!(harness.state().changes[1..], [method(1), method(0)]);
}

#[test]
fn a_row_before_every_tab_s_shows_whichever_tab_is_open() {
    let mut harness = panel(&Sample, untouched(&Sample));
    harness.run();
    let brightness = "tool-sample-control-brightness-full";
    harness.get_by_role_and_label(Role::Slider, brightness);
    harness
        .get_by_role_and_label(Role::Tab, "tool-sample-tab-shape")
        .click();
    harness.run();
    harness.run();
    harness.get_by_role_and_label(Role::Slider, brightness);
    harness.get_by_role_and_label(Role::Button, MIDTONES);
    assert!(
        harness
            .query_by_label("tool-sample-control-size-option-fine")
            .is_none()
    );
}

#[test]
fn a_row_after_every_tab_s_shows_whichever_tab_is_open() {
    let mut harness = panel(&LocalContrast, untouched(&LocalContrast));
    harness.run();
    let mask = "tool-bilat-control-mask-full";
    harness.get_by_role_and_label(Role::Switch, mask);
    harness
        .get_by_role_and_label(Role::Tab, "tool-bilat-tab-detail")
        .click();
    harness.run();
    harness.run();
    harness.get_by_role_and_label(Role::Slider, "tool-bilat-control-detail-full");
    // After the tab's rows.
    let detail = harness
        .get_by_role_and_label(Role::Slider, "tool-bilat-control-detail-full")
        .rect();
    let below = harness.get_by_role_and_label(Role::Switch, mask).rect();
    assert!(below.top() >= detail.bottom(), "{below:?} after {detail:?}");
}

#[test]
fn the_colour_checker_s_settings_are_drawn_disabled_and_set_nothing() {
    let mut harness = panel(&ColourCalibration, untouched(&ColourCalibration));
    // Tall enough for the Adaptation tab, its readout row too, with the group under it.
    harness.set_size(egui::vec2(400.0, 600.0));
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Calibrate with a colour checker")
        .click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Group {
            tool: "colour_calibration",
            group: "calibrate_with_colour_checker"
        }]
    );
    harness.run();
    // darktable's settings for its colour checker, at darktable's defaults.
    let chart = harness.get_by_role_and_label(Role::ComboBox, "Colour checker chart");
    assert_eq!(
        chart.accesskit_node().value().as_deref(),
        Some("Xrite ColorChecker 24 pre-2014")
    );
    let optimise =
        harness.get_by_role_and_label(Role::ComboBox, "Colours the colour checker favours");
    assert_eq!(optimise.accesskit_node().value().as_deref(), Some("None"));
    let patches = harness.get_by_role_and_label(Role::Slider, "Colour checker patch scale");
    for node in [&chart, &optimise, &patches] {
        assert!(node.accesskit_node().is_disabled());
    }
    chart.click();
    patches.click();
    harness.run();
    harness.run();
    assert_eq!(harness.state().changes.len(), 1);
    assert!(
        harness
            .query_by_label("Datacolor SpyderCheckr Photo")
            .is_none()
    );
}

/// A group's wand, a compute at its header's end (decision 107), is drawn as a line's compute
/// end is: disabled until the reading it works from has come, then pressed it asks the
/// session for the compute by its id, one change, and the group stays as it was.
#[test]
fn a_press_on_a_group_s_wand_sends_its_compute_once_the_reading_has_come() {
    use apertrust_engine::session::ReadoutReading;
    let name = apertrust_tools::messages::action("wanded", FIT)[1].clone();
    for open in [true, false] {
        let mut harness = panel(&Wanded, untouched(&Wanded));
        harness.state_mut().groups.insert("details", open);
        harness.run();
        let wand = harness.get_by_role_and_label(Role::Button, &name);
        assert!(wand.accesskit_node().is_disabled(), "open {open}");
        wand.click();
        harness.run();
        assert_eq!(harness.state().changes, [], "open {open}");
        let reading = ReadoutReading {
            tool: "wanded".to_owned(),
            readout: FIT_READING.to_owned(),
            through: 1,
            value: Some(apertrust_plugin::ReadoutValue::Histogram(
                apertrust_plugin::Histogram {
                    range: [-8.0, 0.0],
                    channels: vec![vec![10; 256]],
                    pixels: 2560,
                    percentiles: Vec::new(),
                },
            )),
            too_large: false,
        };
        (harness.state_mut().readouts).receive(reading);
        harness.run();
        let wand = harness.get_by_role_and_label(Role::Button, &name);
        assert!(!wand.accesskit_node().is_disabled(), "open {open}");
        wand.click();
        harness.run();
        // The compute alone: no toggle of the group, which stays open or closed as it was.
        assert_eq!(
            harness.state().changes,
            [Change::Compute {
                tool: "wanded",
                compute: FIT,
            }],
            "open {open}"
        );
    }
}
