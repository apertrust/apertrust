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

//! Dynamic Range's Sigmoid method through the app's frame (decisions 142 and 146,
//! `docs/tools/sigmoid.md`): its segment on the Method row chooses it, one change of
//! `method`, and the page shows its Tones and Colours alone, the tab selected kept across
//! a switch; AgX's values wait for a switch back; Keep colour leaves Bright colours alone
//! on Colours; its built-in presets apply from the header's pull-down; and a reset keeps
//! its page.

use super::*;

const DYNAMIC_RANGE: &str = "dynamic_range";

/// The Method row's options, as `method` stores them.
const SIGMOID: u32 = 0;
const AGX: u32 = 1;

/// Dynamic Range shown with `method` at `method` and its other values as `edit` leaves
/// them.
fn on_method(method: u32, edit: impl FnOnce(&mut Values)) -> Harness<'static, Bench> {
    revealed(DYNAMIC_RANGE, |values| {
        set_in(
            values,
            DYNAMIC_RANGE,
            "method",
            ControlValue::Choice(method),
        );
        edit(values);
    })
}

/// Whether `label` is drawn with `role`.
fn drawn(harness: &Harness<'_, Bench>, role: Role, label: &str) -> bool {
    harness.query_by_role_and_label(role, label).is_some()
}

/// Dynamic Range's control changes the app sent, each with its value.
fn sent(harness: &mut Harness<'_, Bench>) -> Vec<(String, ControlValue)> {
    (harness.state_mut().take_commands().into_iter())
        .filter_map(|command| match command {
            Command::SetControl {
                tool,
                control,
                value,
                ..
            } if tool == DYNAMIC_RANGE => Some((control, value)),
            _ => None,
        })
        .collect()
}

/// A click on Sigmoid's segment sends one change, `method` to Sigmoid, one history step;
/// the page then shows Sigmoid's Tones, the same two tabs as AgX's, with none of AgX's
/// sliders.
#[test]
fn choosing_sigmoid_sends_one_change_and_shows_its_page() {
    let mut harness = on_method(AGX, |_| {});
    assert!(drawn(&harness, Role::Tab, "Tones"));
    assert!(drawn(&harness, Role::Slider, "White point"));
    assert!(!drawn(&harness, Role::Slider, "Contrast balance"));
    harness
        .get_by_role_and_label(Role::RadioButton, "Sigmoid")
        .click();
    harness.run();
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [("method".to_owned(), ControlValue::Choice(SIGMOID))]
    );
    for label in ["Contrast", "Contrast balance"] {
        assert!(drawn(&harness, Role::Slider, label), "{label}");
    }
    assert!(drawn(&harness, Role::Button, "Output"));
    assert!(drawn(&harness, Role::Tab, "Tones"));
    assert!(drawn(&harness, Role::Tab, "Colours"));
    assert!(!drawn(&harness, Role::Slider, "Keep hues"));
    assert!(!drawn(&harness, Role::Slider, "White point"));
}

/// The Colours tab, opened.
fn on_colours(harness: &mut Harness<'_, Bench>) {
    harness.get_by_role_and_label(Role::Tab, "Colours").click();
    harness.run();
    harness.run();
}

/// Whether the tab `label` is the one selected.
fn selected(harness: &Harness<'_, Bench>, label: &str) -> bool {
    let tab = harness.get_by_role_and_label(Role::Tab, label);
    tab.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

/// The tab selected stays across a switch of method, both ways: Colours under AgX
/// switches to Sigmoid's Colours, and back to AgX's.
#[test]
fn the_tab_selected_stays_across_a_switch_of_method() {
    let mut harness = on_method(AGX, |_| {});
    on_colours(&mut harness);
    assert!(selected(&harness, "Colours"));
    harness
        .get_by_role_and_label(Role::RadioButton, "Sigmoid")
        .click();
    harness.run();
    harness.run();
    assert!(selected(&harness, "Colours"));
    assert!(drawn(&harness, Role::Slider, "Keep hues"));
    assert!(!drawn(&harness, Role::Slider, "Contrast"));
    harness
        .get_by_role_and_label(Role::RadioButton, "AgX")
        .click();
    harness.run();
    harness.run();
    assert!(selected(&harness, "Colours"));
    assert!(drawn(&harness, Role::Switch, "Colour adjustments"));
    assert!(!drawn(&harness, Role::Slider, "White point"));
}

/// With Sigmoid chosen, AgX's values stay as they were: a click on AgX's segment shows
/// AgX's page with its White point where the edit left it.
#[test]
fn a_switch_back_to_agx_shows_its_values_as_they_were() {
    let mut harness = on_method(SIGMOID, |values| {
        set_in(
            values,
            DYNAMIC_RANGE,
            "agx_white_point",
            ControlValue::Number(8.0),
        );
    });
    assert!(!drawn(&harness, Role::Slider, "White point"));
    harness
        .get_by_role_and_label(Role::RadioButton, "AgX")
        .click();
    harness.run();
    harness.run();
    assert_eq!(
        sent(&mut harness),
        [("method".to_owned(), ControlValue::Choice(AGX))]
    );
    let white = harness.get_by_role_and_label(Role::Slider, "White point");
    let value = white.accesskit_node().value().unwrap_or_default();
    assert!(value.starts_with("8.0"), "{value}");
}

/// The header's reset of a Sigmoid photo sends the reset alone, and the page shows
/// Sigmoid's while it is pending: the reset keeps the method (decision 142), its other
/// controls back at their defaults.
#[test]
fn a_reset_keeps_showing_sigmoid_s_page() {
    let mut harness = on_method(SIGMOID, |values| {
        let contrast = ControlValue::Number(2.0);
        set_in(values, DYNAMIC_RANGE, "sigmoid_contrast", contrast);
    });
    harness.state_mut().forget_sent();
    harness
        .get_by_role_and_label(Role::Button, "Reset Dynamic Range")
        .click();
    harness.run();
    harness.run();
    let reset = Command::ResetTool {
        tool: DYNAMIC_RANGE.to_owned(),
    };
    assert_eq!(harness.state_mut().take_commands(), [reset]);
    for label in ["Contrast", "Contrast balance"] {
        assert!(drawn(&harness, Role::Slider, label), "{label}");
    }
    assert!(!drawn(&harness, Role::Slider, "White point"));
}

/// On Colours, Fade to white shows Bright colours, then Keep hues, each colour's fade and
/// hue shift, Restore and Base primaries in order, with no group to open; Keep colour,
/// with which they act on nothing, leaves Bright colours alone; Tones keeps its rows.
#[test]
fn keep_colour_leaves_bright_colours_alone_on_colours() {
    let mut fade = on_method(SIGMOID, |_| {});
    on_colours(&mut fade);
    let rows = [
        "Bright colours",
        "Keep hues",
        "Red fade",
        "Red hue shift",
        "Green fade",
        "Green hue shift",
        "Blue fade",
        "Blue hue shift",
        "Restore",
        "Base primaries",
    ];
    let top = |h: &Harness<'_, Bench>, label: &str| h.get_by_label(label).rect().top();
    for pair in rows.windows(2) {
        assert!(top(&fade, pair[0]) < top(&fade, pair[1]), "{pair:?}");
    }
    assert!(!drawn(&fade, Role::Button, "Per colour"));
    let mut keep = on_method(SIGMOID, |values| {
        let keep_colour = ControlValue::Choice(1);
        set_in(values, DYNAMIC_RANGE, "sigmoid_bright_colours", keep_colour);
    });
    on_colours(&mut keep);
    assert!(keep.query_by_label("Bright colours").is_some());
    for hidden in &rows[1..] {
        assert!(keep.query_by_label(hidden).is_none(), "{hidden}");
    }
    keep.get_by_role_and_label(Role::Tab, "Tones").click();
    keep.run();
    assert!(drawn(&keep, Role::Slider, "Contrast"));
    assert!(drawn(&keep, Role::Button, "Output"));
}

/// darktable's Sigmoid presets are listed under the Sigmoid heading of Dynamic Range's
/// pull-down. One chosen with AgX on and its White point moved is one step setting the
/// whole tool: `method` at Sigmoid, every Sigmoid control at the preset's value, and
/// AgX's White point kept, so a switch back to AgX finds it where it was (decision 142).
#[test]
fn a_sigmoid_preset_applies_from_the_pull_down_keeping_agx_s_values() {
    let white = ControlValue::Number(8.0);
    let mut harness = on_method(AGX, |values| {
        set_in(values, DYNAMIC_RANGE, "agx_white_point", white.clone());
    });
    // The pull-down needs a folder for the person's presets.
    let scratch = crate::testing::settings::Folder::new("sigmoid-presets");
    let given = apertrust_base::folders::Given {
        flag: "--user-data-dir",
        folder: scratch.0.clone(),
    };
    let folders = apertrust_base::folders::Folders::find(Some(given), None, false)
        .expect("usable")
        .expect("a folder");
    harness.state_mut().shell.presets = crate::presets::Presets::new(Some(folders));
    harness.run();
    (harness.get_by_role_and_label(Role::Button, "Dynamic Range presets")).click();
    harness.run();
    assert!(drawn(&harness, Role::Heading, "Sigmoid"));
    (harness.get_by_role_and_label(Role::MenuItemCheckBox, "Sigmoid, Smooth")).click();
    harness.run();
    harness.run();
    let commands = harness.state_mut().take_commands();
    let [Command::Step { commands, .. }] = commands.as_slice() else {
        panic!("one step: {commands:?}");
    };
    let [Command::SetTool { tool, values }] = commands.as_slice() else {
        panic!("one SetTool: {commands:?}");
    };
    assert_eq!(tool, DYNAMIC_RANGE);
    assert_eq!(values.get("method"), Some(&ControlValue::Choice(SIGMOID)));
    assert_eq!(
        values.get("sigmoid_contrast"),
        Some(&ControlValue::Number(1.5))
    );
    let definition = apertrust_tools::processing::dynamic_range::DynamicRange.definition();
    let sigmoid = (definition.controls.iter()).filter(|c| c.id.starts_with("sigmoid_"));
    for control in sigmoid {
        assert!(values.get(control.id).is_some(), "{}", control.id);
    }
    assert_eq!(values.get("agx_white_point"), Some(&white));

    // The session makes the tool's values the step's, as `SetTool` does; then AgX again.
    let mut applied = photo_values(0.0, harness.state().record.count());
    for control in definition.controls {
        if let Some(value) = values.get(control.id) {
            set_in(&mut applied, DYNAMIC_RANGE, control.id, value.clone());
        }
    }
    harness.state().queue(Event::Values(applied));
    harness.run();
    assert!(drawn(&harness, Role::Slider, "Contrast balance"));
    harness
        .get_by_role_and_label(Role::RadioButton, "AgX")
        .click();
    harness.run();
    harness.run();
    let white = harness.get_by_role_and_label(Role::Slider, "White point");
    let value = white.accesskit_node().value().unwrap_or_default();
    assert!(value.starts_with("8.0"), "{value}");
}

/// What screen readers call the strip.
const STRIP: &str = "Dynamic Range, graph of the tone curve";

/// The strip is the page's first row, above Contrast, with Keep colour too; it draws the
/// curve of the values shown, another with Contrast or Output white moved, and the same
/// with Keep hues moved, which the curve does not read.
#[test]
fn the_strip_is_first_and_follows_the_curve_s_controls() {
    let with = |control: &'static str, value: ControlValue| {
        on_method(SIGMOID, move |values| {
            set_in(values, DYNAMIC_RANGE, control, value);
        })
    };
    let harness = on_method(SIGMOID, |_| {});
    let top = |h: &Harness<'static, Bench>, label: &str| h.get_by_label(label).rect().top();
    assert!(top(&harness, STRIP) < top(&harness, "Contrast"));
    let at_defaults = strip_curve(&harness, STRIP).expect("the curve is drawn");
    assert_eq!(at_defaults.len(), 201);
    let keep_colour = with("sigmoid_bright_colours", ControlValue::Choice(1));
    assert!(top(&keep_colour, STRIP) < top(&keep_colour, "Contrast"));

    for (control, value) in [("sigmoid_contrast", 2.2), ("sigmoid_output_white", 92.0)] {
        let moved = with(control, ControlValue::Number(value));
        assert_ne!(
            strip_curve(&moved, STRIP),
            Some(at_defaults.clone()),
            "{control}"
        );
    }
    let keep_hues = with("sigmoid_keep_hues", ControlValue::Number(0.0));
    assert_eq!(strip_curve(&keep_hues, STRIP), Some(at_defaults));
}
