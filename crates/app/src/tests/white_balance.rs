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
//! while Colour calibration sets the light; and the doubled state's warnings, White
//! balance's with Fix and Colour calibration's with Show Tool, said once as the photo
//! opens; and the page without a colour matrix and on a monochrome raw.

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
    light_bench_on(&crate::testing::tool_panel::preset_photo(), set)
}

/// [`light_bench`] with the photo `image` opened, as the session opens a raw, its values on
/// it: White balance's wand reads its camera's matrix (decision 156).
fn light_bench_on(image: &ImageContext, set: &[(&str, ControlValue)]) -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    let bench = harness.state_mut();
    bench.shell.choose_tab(ADJUST);
    bench.shell.set_section_open("white_balance", true);
    bench.open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    let photo = Photo {
        image: Box::new(image.clone()),
        ..photo_at(OPEN_PHOTO)
    };
    harness.state().queue(Event::Opened(photo));
    report_on(&mut harness, image, set);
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

/// While Colour calibration sets the light, Pick an area… says why it is disabled as the
/// picker ◎ at the row's end does, that the light is set in Colour calibration; the
/// camera's presets, disabled too, keep "Not available for this photo".
#[test]
fn handed_over_pick_an_area_gives_the_reason_the_picker_button_gives() {
    const UNAVAILABLE: &str = "Not available for this photo";
    let mut harness = handed_bench();
    harness.set_size(egui::vec2(1280.0, 1000.0));
    harness.run();
    let button = harness.get_by_label_contains(PICKER_BUTTON);
    assert!(button.accesskit_node().is_disabled());
    button.hover();
    harness.run();
    harness.run();
    assert!(harness.query_by_label_contains(HANDED_OVER).is_some());
    harness.get_by_role_and_label(Role::ComboBox, LIGHT).hover();
    harness.run();
    assert!(harness.query_by_label_contains(HANDED_OVER).is_none());
    harness.get_by_role_and_label(Role::ComboBox, LIGHT).click();
    harness.run();
    for (option, said, other) in [
        ("Pick an area…", HANDED_OVER, UNAVAILABLE),
        ("Daylight", UNAVAILABLE, HANDED_OVER),
    ] {
        let item = harness.get_by_role(Role::Menu).get_by_label(option);
        assert!(item.accesskit_node().is_disabled(), "{option}");
        item.hover();
        harness.run();
        harness.run();
        assert!(harness.query_by_label_contains(said).is_some(), "{option}");
        assert!(harness.query_by_label_contains(other).is_none(), "{option}");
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

/// White balance's doubled state's warnings, by their words.
const APPLIED_TWICE: &str = "White balance applied twice";
const NOT_PREPARED: &str = "Not prepared for Colour calibration";

/// Fix, by its full name.
const FIX: &str = "Fix white balance";

/// The warning row saying `words`, which screen readers hear with its explanation, apart
/// from the live region that says it as the photo opens.
fn warning_row<'h>(
    harness: &'h Harness<'static, Bench>,
    words: &'h str,
) -> Option<egui_kittest::Node<'h>> {
    (harness.query_all_by_label(words)).find(|node| node.accesskit_node().description().is_some())
}

/// The camera's photo of [`light_bench`] with White balance run unprepared, its
/// coefficients off the camera's reference, while Colour calibration takes its light from
/// `source` (decision 27).
fn doubled(source: CatSource) -> ImageContext {
    ImageContext {
        cat_source: source,
        applied_white_balance: apertrust_plugin::AppliedWhiteBalance {
            coefficients: [2.4, 1.0, 1.3],
            d65: [2.0, 1.0, 1.5],
            late_correction: false,
            camera_reference: false,
            ran: true,
        },
        ..crate::testing::tool_panel::preset_photo()
    }
}

/// The bench with White balance's section open in the Adjust tab and another photo open
/// over the bench's, its first live values White balance's and Colour calibration's on the
/// doubled photo of `source`, Prepare for Colour calibration unchecked, what the app sent
/// so far looked at.
fn doubled_bench(source: CatSource) -> Harness<'static, Bench> {
    let mut harness = bench(OperatingSystem::Nix);
    let bench = harness.state_mut();
    bench.shell.choose_tab(ADJUST);
    bench.shell.set_section_open("white_balance", true);
    bench.open_folder_at("/photos", &["a.ARW"]);
    harness.run();
    let next = Photo {
        open: 2,
        ..photo_at(OPEN_PHOTO)
    };
    harness.state().queue(Event::Opened(next));
    report_doubled(&mut harness, &doubled(source));
    harness.state_mut().forget_sent();
    harness
}

/// The session's values with White balance's Prepare for Colour calibration unchecked and
/// Colour calibration at its defaults, both on `image`, through the last command sent.
fn report_doubled(harness: &mut Harness<'static, Bench>, image: &ImageContext) {
    use crate::testing::tool_panel::{on_photo, untouched, white_balance_on};
    use apertrust_tools::processing::colour_calibration::ColourCalibration;
    let mut values = photo_values(0.0, harness.state().record.count());
    for state in &mut values.tools {
        match state.tool {
            "white_balance" => {
                let unchecked = ("prepare_for_colour_calibration", ControlValue::Bool(false));
                *state = white_balance_on(image, &[unchecked]);
            }
            "colour_calibration" => {
                *state = untouched(&ColourCalibration);
                on_photo(&ColourCalibration, state, image);
            }
            _ => {}
        }
    }
    harness.state().queue(Event::Values(values));
    harness.run();
}

/// While Colour calibration adapts from a light of its own and White balance is not
/// prepared, one warning row under Tint says White balance is applied twice, explaining
/// under the pointer; its Fix, saying what it does, checks Prepare for Colour calibration
/// in one change.
#[test]
fn applied_twice_warns_under_tint_and_fix_prepares_in_one_change() {
    let mut harness = doubled_bench(CatSource::OwnLight);
    assert!(warning_row(&harness, NOT_PREPARED).is_none());
    let warning = warning_row(&harness, APPLIED_TWICE).expect("the warning row");
    let line = warning.rect();
    let tint = harness.get_by_role_and_label(Role::Slider, "Light tint");
    // Raw multipliers' header, by every node it names.
    let group = (harness.query_all_by_label_contains("Raw multipliers"))
        .filter_map(|node| node.accesskit_node().bounding_box())
        .map(|bounds| bounds.y0 as f32)
        .fold(f32::MAX, f32::min);
    assert!(tint.rect().max.y <= line.min.y);
    assert!(line.max.y <= group && group < f32::MAX, "{line:?} {group}");
    warning.hover();
    harness.run();
    harness.run();
    let tip = "Colour calibration adapts from its own light while these coefficients already";
    assert!(harness.query_by_label_contains(tip).is_some());
    let fix = harness.get_by_role_and_label(Role::Button, FIX);
    assert!(fix.rect().min.y < line.max.y, "on the warning's line");
    fix.hover();
    harness.run();
    harness.run();
    assert!(
        harness
            .query_by_label_contains("Applies the light once.")
            .is_some()
    );
    harness.get_by_role_and_label(Role::Button, FIX).click();
    harness.run();
    let sent = harness.state_mut().take_commands();
    let prepares = |command: &Command| match command {
        Command::SetControl {
            tool,
            control,
            value,
            ..
        } => {
            tool == "white_balance"
                && control == "prepare_for_colour_calibration"
                && *value == ControlValue::Bool(true)
        }
        Command::SetControls { tool, values } => {
            tool == "white_balance"
                && values
                    == &[(
                        "prepare_for_colour_calibration".to_owned(),
                        ControlValue::Bool(true),
                    )]
        }
        _ => false,
    };
    assert!(
        matches!(sent.as_slice(), [one] if prepares(one)),
        "{sent:?}"
    );
}

/// While Colour calibration follows White balance and White balance is not prepared, the
/// row says so, explaining under the pointer, with Fix.
#[test]
fn not_prepared_warns_while_colour_calibration_follows() {
    let mut harness = doubled_bench(CatSource::FromWhiteBalance);
    assert!(warning_row(&harness, APPLIED_TWICE).is_none());
    let warning = warning_row(&harness, NOT_PREPARED).expect("the warning row");
    warning.hover();
    harness.run();
    harness.run();
    let tip = "Colour calibration follows these multipliers, so the colours come out off.";
    assert!(harness.query_by_label_contains(tip).is_some());
    let fix = harness.get_by_role_and_label(Role::Button, FIX);
    assert!(!fix.accesskit_node().is_disabled());
}

/// Outside the doubled state there is no warning row and no Fix, Prepare unchecked or
/// not: Colour calibration adapting from nothing, or White balance prepared.
#[test]
fn no_warning_row_outside_the_doubled_state() {
    let mut harness = doubled_bench(CatSource::None);
    for absent in [APPLIED_TWICE, NOT_PREPARED] {
        assert!(warning_row(&harness, absent).is_none(), "{absent}");
    }
    assert!(harness.query_by_role_and_label(Role::Button, FIX).is_none());
    let prepared = ImageContext {
        applied_white_balance: apertrust_plugin::AppliedWhiteBalance {
            late_correction: true,
            ..doubled(CatSource::OwnLight).applied_white_balance
        },
        ..doubled(CatSource::OwnLight)
    };
    report_doubled(&mut harness, &prepared);
    for absent in [APPLIED_TWICE, NOT_PREPARED] {
        assert!(warning_row(&harness, absent).is_none(), "{absent}");
    }
    assert!(harness.query_by_role_and_label(Role::Button, FIX).is_none());
}

/// Colour calibration shows White balance applied twice under its Light, explaining under
/// the pointer, and its Show Tool, saying where it goes, shows White balance, where Fix is.
#[test]
fn colour_calibration_warns_under_light_and_show_tool_shows_white_balance() {
    let mut harness = doubled_bench(CatSource::OwnLight);
    harness.set_size(egui::vec2(1280.0, 1000.0));
    let shell = &mut harness.state_mut().shell;
    shell.set_section_open("white_balance", false);
    shell.set_section_open("colour_calibration", true);
    harness.run();
    assert!(harness.query_by_role_and_label(Role::Button, FIX).is_none());
    let warning = warning_row(&harness, APPLIED_TWICE).expect("the warning row");
    let light = harness.get_by_role_and_label(Role::ComboBox, LIGHT);
    assert!(light.rect().max.y <= warning.rect().min.y);
    warning.hover();
    harness.run();
    harness.run();
    let tip = "White balance's coefficients already balance the photo, and this light";
    assert!(harness.query_by_label_contains(tip).is_some());
    let show = harness.get_by_role_and_label(Role::Button, "Show White balance");
    show.hover();
    harness.run();
    harness.run();
    let tip = "Shows White balance, where it is fixed.";
    assert!(harness.query_by_label_contains(tip).is_some());
    harness
        .get_by_role_and_label(Role::Button, "Show White balance")
        .click();
    harness.run();
    harness.run();
    assert!(harness.query_by_role_and_label(Role::Button, FIX).is_some());
}

/// The doubled state is said once as the photo opens, though both tools show it, and not
/// again as later values arrive.
#[test]
fn the_doubled_state_is_said_once_as_the_photo_opens() {
    let mut harness = doubled_bench(CatSource::OwnLight);
    let shell = &harness.state().shell;
    assert_eq!(shell.workspace.announced, APPLIED_TWICE);
    assert!(shell.workspace.to_say.is_empty());
    harness.state_mut().shell.workspace.announced.clear();
    report_doubled(&mut harness, &doubled(CatSource::OwnLight));
    assert_eq!(harness.state().shell.workspace.announced, "");
}

/// The camera's photo of [`light_bench`] with no colour matrix, its presets kept.
fn no_matrix() -> ImageContext {
    let mut image = crate::testing::tool_panel::preset_photo();
    image.camera.as_mut().expect("a raw's").xyz_to_camera = None;
    image
}

/// The camera's photo of [`light_bench`] from a monochrome sensor, with no colour filter
/// array and no presets.
fn monochrome() -> ImageContext {
    let mut image = apertrust_tools::testing::image();
    image.camera.as_mut().expect("a raw's").cfa = None;
    image
}

/// [`light_bench`] on `image`, Raw multipliers open in a window tall enough for it.
fn bench_on(image: &ImageContext) -> Harness<'static, Bench> {
    let mut harness = light_bench_on(image, &[]);
    harness.set_size(egui::vec2(1280.0, 1000.0));
    harness
        .state_mut()
        .shell
        .set_group_open("white_balance", "raw_multipliers", true);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// Whether the node `role` names by `label` is disabled, and whether it says `why` under
/// the pointer.
fn disabled_saying(
    harness: &mut Harness<'static, Bench>,
    role: Role,
    label: &str,
    why: &str,
) -> (bool, bool) {
    let node = harness.get_by_role_and_label(role, label);
    let disabled = node.accesskit_node().is_disabled();
    node.hover();
    harness.run();
    harness.run();
    let said = harness.query_by_label_contains(why).is_some();
    // The pointer moves to another row, so the next one's tooltip is its own.
    let away = match label {
        LIGHT => harness.get_by_role_and_label(Role::Slider, "Light temperature"),
        _ => harness.get_by_role_and_label(Role::ComboBox, LIGHT),
    };
    away.hover();
    harness.run();
    (disabled, said)
}

/// The words a row says without the camera's colour matrix.
const NO_MATRIX: &str = "Needs a colour profile for this camera; none is available yet.";

/// Without the camera's colour matrix, Temperature and Tint are disabled and say why under
/// the pointer; Light, the multipliers and the picker ◎ stay enabled, and Light offers
/// As shot, Pick an area…, Custom and Calibration reference, none of the camera's presets.
#[test]
fn no_colour_matrix_disables_temperature_and_tint_and_says_why() {
    let mut harness = bench_on(&no_matrix());
    for slider in ["Light temperature", "Light tint"] {
        let said = disabled_saying(&mut harness, Role::Slider, slider, NO_MATRIX);
        assert_eq!(said, (true, true), "{slider}");
    }
    for slider in ["Red multiplier", "Green multiplier", "Blue multiplier"] {
        let node = harness.get_by_role_and_label(Role::Slider, slider);
        assert!(!node.accesskit_node().is_disabled(), "{slider}");
    }
    let picker = harness.get_by_label_contains(PICKER_BUTTON);
    assert!(!picker.accesskit_node().is_disabled());
    assert_eq!(
        list(&mut harness),
        [
            "As shot",
            "Pick an area…",
            "Custom",
            "-",
            "Calibration reference",
        ]
    );
}

/// On a monochrome raw every row of White balance is disabled, Light among them, each
/// saying why under the pointer, and the picker ◎ too; a press on it sends nothing.
#[test]
fn a_monochrome_sensor_disables_every_row_and_says_why() {
    const MONOCHROME: &str = "No white balance on a monochrome sensor";
    let mut harness = bench_on(&monochrome());
    let rows = [
        (Role::ComboBox, LIGHT),
        (Role::Slider, "Light temperature"),
        (Role::Slider, "Light tint"),
        (Role::Slider, "Red multiplier"),
        (Role::Slider, "Green multiplier"),
        (Role::Slider, "Blue multiplier"),
        (Role::Switch, PREPARE),
    ];
    for (role, label) in rows {
        let said = disabled_saying(&mut harness, role, label, MONOCHROME);
        assert_eq!(said, (true, true), "{label}");
    }
    let picker = harness.get_by_label_contains(PICKER_BUTTON);
    assert!(picker.accesskit_node().is_disabled());
    picker.click();
    harness.run();
    assert!(picker_commands(&mut harness).is_empty());
}

/// White balance's wand, by its name.
const WAND: &str = "Auto adjust White balance";

/// The wand's tooltip, and whether it is enabled.
fn wand(harness: &Harness<'_, Bench>) -> (String, bool) {
    let node = harness.get_by_role_and_label(Role::Button, WAND);
    let node = node.accesskit_node();
    let tip = node.description().unwrap_or_default().to_owned();
    (tip, !node.is_disabled())
}

/// The tools of each auto adjust the app sent.
fn auto_adjusts(harness: &mut Harness<'static, Bench>) -> Vec<Vec<&'static str>> {
    (harness.state_mut().take_commands().into_iter())
        .filter_map(|command| match command {
            Command::AutoAdjust { tools } => Some(tools.iter().map(|t| t.tool).collect()),
            _ => None,
        })
        .collect()
}

/// White balance's wand (decision 143) stays enabled in the handed-over state, its ◎
/// disabled, since its auto adjust hands the light back first, and a click sends it; on a
/// monochrome raw it is disabled with the picker's reason, a click sending nothing.
#[test]
fn the_wand_hands_the_light_back_where_handed_over_and_not_on_a_monochrome_raw() {
    const SETS: &str = "Set the white balance from the photo";
    let mut handed = handed_bench();
    let picker = handed.get_by_label_contains(PICKER_BUTTON);
    assert!(picker.accesskit_node().is_disabled());
    assert_eq!(wand(&handed), (SETS.into(), true));
    handed.get_by_role_and_label(Role::Button, WAND).click();
    handed.run();
    assert_eq!(auto_adjusts(&mut handed), [["white_balance"]]);

    let mut monochrome = bench_on(&monochrome());
    let why = "No white balance on a monochrome sensor.";
    assert_eq!(wand(&monochrome), (why.into(), false));
    monochrome.get_by_role_and_label(Role::Button, WAND).click();
    monochrome.run();
    assert!(auto_adjusts(&mut monochrome).is_empty());
}

/// A reading of White balance's `chroma_grid` of 20,000 cells, all of their weight in the
/// bin holding `(u, v)`, `ln(G/R)` and `ln(G/B)`.
fn chroma_grid_at(u: f32, v: f32) -> Event {
    use apertrust_engine::session::ReadoutReading;
    use apertrust_plugin::{Grid, ReadoutValue};
    use apertrust_tools::processing::white_balance::CHROMA_GRID;
    let bin = |x: f32| ((x + 1.0) * 32.0) as usize;
    let mut counts = vec![0; 128 * 128];
    counts[bin(v) * 128 + bin(u)] = 16 * 20_000;
    Event::Readout(ReadoutReading {
        tool: "white_balance".to_owned(),
        readout: CHROMA_GRID.to_owned(),
        through: 1,
        value: Some(ReadoutValue::Grid(Grid {
            range: [-1.0, 3.0],
            size: [128, 128],
            counts,
            cells: 20_000,
        })),
    })
}

/// White balance's wand follows its `chroma_grid` reading, which the app asks for while
/// its section is open (decision 156): enabled before one comes and on a grey, disabled
/// with why on a reading with no grey, where a click sends nothing and the Toolbar's Auto
/// adjust leaves White balance out.
#[test]
fn the_wand_is_disabled_where_the_reading_holds_no_grey() {
    use apertrust_color::white_balance::Matrices;
    const SETS: &str = "Set the white balance from the photo";
    const NO_NEUTRAL: &str = "No neutral area found in the photo; pick one with the picker";
    let mut harness = light_bench(&[]);
    assert_eq!(wand(&harness), (SETS.into(), true));
    // A grey under 5000 K through the camera's matrix.
    let camera = apertrust_tools::testing::image().camera.expect("a raw's");
    let matrices = Matrices::camera(&camera.xyz_to_camera.expect("a matrix"));
    let [r, _, b] = matrices.coefficients(5000.0, 1.0);
    harness
        .state()
        .queue(chroma_grid_at(r.ln() as f32, b.ln() as f32));
    harness.run();
    harness.run();
    assert_eq!(wand(&harness), (SETS.into(), true));
    assert!(
        harness
            .state()
            .app
            .auto_adjust_tools()
            .contains(&"white_balance")
    );
    // A strong green, which no light makes grey.
    harness.state().queue(chroma_grid_at(1.6, 1.6));
    harness.run();
    harness.run();
    assert_eq!(wand(&harness), (NO_NEUTRAL.into(), false));
    harness.get_by_role_and_label(Role::Button, WAND).click();
    harness.run();
    assert!(auto_adjusts(&mut harness).is_empty());
    assert!(
        !harness
            .state()
            .app
            .auto_adjust_tools()
            .contains(&"white_balance")
    );
}
