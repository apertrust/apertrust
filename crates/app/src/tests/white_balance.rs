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

//! White balance's first view through the app's frame (decision 120;
//! `docs/tools/white-balance.md`, The page over darktable 5.8): Light with its picker ◎ at
//! its end and no label above Temperature and Tint, its list in order, the camera's
//! presets under their heading before Custom; Raw multipliers' Prepare for Colour
//! calibration, disabled while Light is Calibration reference; the handed-over state,
//! while Colour calibration sets the light.

use apertrust_plugin::{CatSource, ImageContext};
use apertrust_tools::processing::white_balance::SETTINGS;

use super::*;

/// Light, as screen readers name it.
const LIGHT: &str = "Light";

/// The picker's button at Light's end, by its full name.
const PICKER_BUTTON: &str = "White balance from an area";

/// The bench with White balance's section open in the Adjust tab, the photo open from its
/// folder and live with White balance holding `set` on a camera that lists two presets,
/// what the app sent so far looked at.
fn light_bench(set: &[(&str, ControlValue)]) -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    let bench = harness.state_mut();
    bench.shell.choose_tab(ADJUST);
    bench.shell.set_section_open("white_balance", true);
    bench.open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    harness.state().queue(Event::Opened(photo_at(OPEN_PHOTO)));
    report(&mut harness, set);
    harness.state_mut().forget_sent();
    harness
}

/// The session's values with White balance holding `set`, through the last command sent.
fn report(harness: &mut Harness<'static, Bench>, set: &[(&str, ControlValue)]) {
    report_on(harness, &crate::testing::tool_panel::preset_photo(), set);
}

/// The session's values with White balance holding `set` on `image`, through the last
/// command sent.
fn report_on(
    harness: &mut Harness<'static, Bench>,
    image: &ImageContext,
    set: &[(&str, ControlValue)],
) {
    let mut values = photo_values(0.0, harness.state().record.count());
    let at = values
        .tools
        .iter()
        .position(|tool| tool.tool == "white_balance");
    values.tools[at.expect("White balance among the tools")] =
        crate::testing::tool_panel::white_balance_on(image, set);
    harness.state().queue(Event::Values(values));
    harness.run();
}

/// The camera's photo of [`light_bench`] while Colour calibration adapts from a light of
/// its own (decision 27).
fn handed_over() -> ImageContext {
    ImageContext {
        cat_source: CatSource::OwnLight,
        ..crate::testing::tool_panel::preset_photo()
    }
}

/// [`light_bench`] with White balance handed over to Colour calibration.
fn handed_bench() -> Harness<'static, Bench> {
    let mut harness = light_bench(&[]);
    report_on(&mut harness, &handed_over(), &[]);
    harness.state_mut().forget_sent();
    harness
}

/// What Light's open list holds, top to bottom: each option by its words, a separator as
/// "-", a heading as "[heading]".
fn list(harness: &mut Harness<'static, Bench>) -> Vec<String> {
    harness.get_by_role_and_label(Role::ComboBox, LIGHT).click();
    harness.run();
    let menu = harness.get_by_role(Role::Menu);
    let mut lines: Vec<(f32, String)> = Vec::new();
    for role in [
        Role::MenuItemCheckBox,
        Role::MenuItem,
        Role::Splitter,
        Role::Label,
    ] {
        for node in menu.query_all_by_role(role) {
            // A heading is read as a label, its words the node's value.
            let accessed = node.accesskit_node();
            let label = accessed.label().or_else(|| accessed.value());
            let label = label.unwrap_or_default();
            let words = match role {
                Role::Splitter => "-".to_owned(),
                Role::Label => format!("[{label}]"),
                _ => label,
            };
            lines.push((node.rect().min.y, words));
        }
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines.into_iter().map(|(_, words)| words).collect()
}

/// Light is the page's first row and says so, its picker ◎ at its end; no label stands
/// above Temperature and Tint, which follow it directly.
#[test]
fn light_leads_the_page_with_its_picker_and_no_label_above_the_sliders() {
    let mut harness = light_bench(&[]);
    let light = harness.get_by_role_and_label(Role::ComboBox, LIGHT);
    let (picker, temperature, tint) = (
        harness.get_by_label_contains(PICKER_BUTTON),
        harness.get_by_role_and_label(Role::Slider, "Light temperature"),
        harness.get_by_role_and_label(Role::Slider, "Light tint"),
    );
    // The picker is on Light's row, at its end; the sliders follow it in order.
    assert!(picker.rect().center().x > light.rect().center().x);
    assert!((picker.rect().center().y - light.rect().center().y).abs() < 4.0);
    assert!(light.rect().max.y <= temperature.rect().min.y);
    assert!(temperature.rect().max.y <= tint.rect().min.y);
    assert!(harness.query_by_label_contains("illuminant").is_none());
    assert!(harness.query_by_label_contains("Settings").is_none());
    // Its button sends the picker's `On`, as Pick an area… in the list does.
    picker.click();
    harness.run();
    let sent = picker_commands(&mut harness);
    assert!(
        matches!(sent.as_slice(), [PhotoModeCommand::On { mode, .. }] if *mode == SPOT_PICKER),
        "{sent:?}"
    );
}

/// Light's list runs As shot, Pick an area…, the camera's presets under its heading,
/// Custom, a separator and Calibration reference, whichever option is chosen.
#[test]
fn light_lists_as_shot_pick_an_area_the_cameras_presets_custom_and_calibration_reference() {
    let reference = SETTINGS.iter().position(|o| *o == "calibration_reference");
    let reference = ControlValue::Choice(reference.unwrap() as u32);
    for set in [vec![], vec![("light", reference)]] {
        let mut harness = light_bench(&set);
        assert_eq!(
            list(&mut harness),
            [
                "As shot",
                "Pick an area…",
                "[Sony ILCE-7RM5]",
                "Daylight",
                "Cloudy",
                "Custom",
                "-",
                "Calibration reference",
            ],
            "{set:?}"
        );
    }
}

/// Each option of Light's list says what it does under the pointer, the camera's presets in
/// one sentence of their own with their names.
#[test]
fn light_s_options_say_what_they_do_under_the_pointer() {
    let mut harness = light_bench(&[]);
    harness.get_by_role_and_label(Role::ComboBox, LIGHT).click();
    harness.run();
    for (option, tip) in [
        (
            "As shot",
            "Pasted onto another photo, it uses that photo's own.",
        ),
        (
            "Pick an area…",
            "Drag over something that should be white or grey.",
        ),
        ("Cloudy", "The camera's own Cloudy setting."),
        ("Custom", "brings back your last values for this photo."),
        (
            "Calibration reference",
            "set the light in Colour calibration.",
        ),
    ] {
        harness.get_by_label(option).hover();
        harness.run();
        harness.run();
        assert!(harness.query_by_label_contains(tip).is_some(), "{option}");
        harness.get_by_label("Daylight").hover();
        harness.run();
    }
}

/// Prepare for Colour calibration's switch by its full name.
const PREPARE: &str = "Prepare the photo for Colour calibration";

/// The bench of [`light_bench`] with Raw multipliers open.
fn multipliers_bench(set: &[(&str, ControlValue)]) -> Harness<'static, Bench> {
    let mut harness = light_bench(set);
    // Tall enough to hold the open group, which the panel would scroll to.
    harness.set_size(egui::vec2(1280.0, 1000.0));
    harness
        .state_mut()
        .shell
        .set_group_open("white_balance", "raw_multipliers", true);
    harness.run();
    harness
}

/// Raw multipliers holds Prepare for Colour calibration after the three multipliers, on as
/// the photo's defaults have it, and a press on it sends `late_correction`'s control off.
#[test]
fn raw_multipliers_ends_with_prepare_for_colour_calibration_on_by_default() {
    let harness = light_bench(&[]);
    assert!(
        harness.query_by_label(PREPARE).is_none(),
        "closed with its group"
    );
    let mut harness = multipliers_bench(&[]);
    let prepare = harness.get_by_role_and_label(Role::Switch, PREPARE);
    let blue = harness.get_by_role_and_label(Role::Slider, "Blue multiplier");
    assert!(blue.rect().max.y <= prepare.rect().min.y);
    assert_eq!(prepare.accesskit_node().toggled(), Some(Toggled::True));
    assert!(!prepare.accesskit_node().is_disabled());
    prepare.click();
    harness.run();
    harness.run();
    // The taller window brings a view command of its own.
    let sent: Vec<Command> = (harness.state_mut().take_commands().into_iter())
        .filter(|command| matches!(command, Command::SetControl { .. }))
        .collect();
    assert!(
        matches!(
            sent.as_slice(),
            [Command::SetControl { tool, control, value: ControlValue::Bool(false), .. }]
                if tool == "white_balance" && control == "prepare_for_colour_calibration"
        ),
        "{sent:?}"
    );
}

/// While Light is Calibration reference the switch is disabled, not hidden, and says why
/// under the pointer; with any other Light it is enabled and says what it does.
#[test]
fn prepare_for_colour_calibration_is_disabled_in_calibration_reference_and_says_why() {
    let reference = SETTINGS.iter().position(|o| *o == "calibration_reference");
    let reference = ControlValue::Choice(reference.unwrap() as u32);
    let mut harness = multipliers_bench(&[("light", reference)]);
    let prepare = harness.get_by_role_and_label(Role::Switch, PREPARE);
    assert!(prepare.accesskit_node().is_disabled());
    prepare.hover();
    harness.run();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Calibration reference needs no preparation.")
            .is_some()
    );
    let mut harness = multipliers_bench(&[]);
    let prepare = harness.get_by_role_and_label(Role::Switch, PREPARE);
    assert!(!prepare.accesskit_node().is_disabled());
    prepare.hover();
    harness.run();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("turn off only for coefficients measured on a D65 screen")
            .is_some()
    );
}

/// The words the handed-over rows say under the pointer.
const HANDED_OVER: &str = "The light is set in Colour calibration.";

/// While Colour calibration sets the light, Light reads From Colour calibration, listed
/// first and only then; Pick an area… and the camera's presets are disabled, As shot,
/// Custom and Calibration reference not.
#[test]
fn handed_over_light_reads_from_colour_calibration_listed_first() {
    let mut harness = handed_bench();
    let light = harness.get_by_role_and_label(Role::ComboBox, LIGHT);
    assert_eq!(
        light.accesskit_node().value().as_deref(),
        Some("From Colour calibration")
    );
    assert_eq!(
        list(&mut harness),
        [
            "From Colour calibration",
            "As shot",
            "Pick an area…",
            "[Sony ILCE-7RM5]",
            "Daylight",
            "Cloudy",
            "Custom",
            "-",
            "Calibration reference",
        ]
    );
    let menu = harness.get_by_role(Role::Menu);
    for (option, disabled) in [
        ("As shot", false),
        ("Pick an area…", true),
        ("Daylight", true),
        ("Cloudy", true),
        ("Custom", false),
        ("Calibration reference", false),
    ] {
        let item = menu.get_by_label(option);
        assert_eq!(item.accesskit_node().is_disabled(), disabled, "{option}");
    }
}

/// While Colour calibration sets the light, Temperature, Tint and the multipliers keep
/// their numbers but are disabled, saying why under the pointer, and the picker ◎ is
/// disabled too, a press on it sending nothing.
#[test]
fn handed_over_rows_keep_their_numbers_disabled_and_say_why() {
    let mut harness = handed_bench();
    harness.set_size(egui::vec2(1280.0, 1000.0));
    harness
        .state_mut()
        .shell
        .set_group_open("white_balance", "raw_multipliers", true);
    harness.run();
    for slider in [
        "Light temperature",
        "Light tint",
        "Red multiplier",
        "Blue multiplier",
    ] {
        let node = harness.get_by_role_and_label(Role::Slider, slider);
        assert!(node.accesskit_node().is_disabled(), "{slider}");
        assert!(node.accesskit_node().numeric_value().is_some(), "{slider}");
        node.hover();
        harness.run();
        harness.run();
        assert!(
            harness.query_by_label_contains(HANDED_OVER).is_some(),
            "{slider}"
        );
        harness.get_by_role_and_label(Role::ComboBox, LIGHT).hover();
        harness.run();
    }
    let picker = harness.get_by_label_contains(PICKER_BUTTON);
    assert!(picker.accesskit_node().is_disabled());
    picker.click();
    harness.run();
    assert!(picker_commands(&mut harness).is_empty());
    // Prepare for Colour calibration stays enabled.
    let prepare = harness.get_by_role_and_label(Role::Switch, PREPARE);
    assert!(!prepare.accesskit_node().is_disabled());
}

/// Colour calibration's Light › From White balance hands the light back: the app sends it
/// as Colour calibration's control, and once the session reports White balance no longer
/// handed over, Light reads its own setting again, without From Colour calibration, and
/// its rows are enabled.
#[test]
fn from_white_balance_in_colour_calibration_hands_the_light_back() {
    let mut harness = handed_bench();
    harness
        .state_mut()
        .shell
        .set_section_open("colour_calibration", true);
    harness.run();
    let lights = harness.query_all_by_role_and_label(Role::ComboBox, LIGHT);
    let calibration_light = lights.last().expect("Colour calibration's Light");
    calibration_light.click();
    harness.run();
    harness.get_by_label("From White balance").click();
    harness.run();
    let sent = harness.state_mut().take_commands();
    let from = apertrust_tools::processing::colour_calibration::ILLUMINANTS
        .iter()
        .position(|&light| light == "from_white_balance")
        .expect("From White balance");
    let wrote = sent.iter().any(|command| {
        matches!(
            command,
            Command::SetControl { tool, control, value: ControlValue::Choice(choice), .. }
                if tool == "colour_calibration" && control == "light" && *choice as usize == from
        )
    });
    assert!(wrote, "{sent:?}");
    report(&mut harness, &[]);
    let mut lights = harness.query_all_by_role_and_label(Role::ComboBox, LIGHT);
    let light = lights.next().expect("White balance's Light, first");
    assert_eq!(light.accesskit_node().value().as_deref(), Some("As shot"));
    let mut temperatures = harness.query_all_by_role_and_label(Role::Slider, "Light temperature");
    let temperature = temperatures
        .next()
        .expect("White balance's Temperature, first");
    assert!(!temperature.accesskit_node().is_disabled());
    assert!(
        !harness
            .get_by_label_contains(PICKER_BUTTON)
            .accesskit_node()
            .is_disabled()
    );
}
