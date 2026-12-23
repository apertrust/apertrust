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

//! The Temperature Scale through the app's frame (`docs/tools/white-balance.md`,
//! Deviations from darktable): ⋯'s Temperature Scale ▸ in White Balance and Colour
//! calibration, one preference for both, kept in settings; a drag around daylight moving
//! the temperature less under Two-part than under Even; and the photo and its edit the
//! same under all three.

use apertrust_plugin::ImageContext;
use apertrust_tools::TemperatureScale;

use super::*;

/// White Balance's Temperature slider, by the name screen readers hear.
const TEMPERATURE: &str = "Light temperature";

/// A window tall enough to lay out both tools' headers and White Balance's page.
const SIZE: egui::Vec2 = egui::vec2(1200.0, 2400.0);

/// The bench with White Balance open on a camera's photo, live with the values the session
/// reports (Colour Calibration's header is there with its ⋯, its section closed), the shell as `settings` leave it, nothing sent yet.
fn scale_bench(settings: &Settings) -> Harness<'static, Bench> {
    with_white_balance(bench_in(OperatingSystem::Nix, settings, SIZE, 1.0))
}

/// `harness` with White Balance open on a camera's photo, as [`scale_bench`] leaves it.
fn with_white_balance(mut harness: Harness<'static, Bench>) -> Harness<'static, Bench> {
    let image: ImageContext = crate::testing::tool_panel::preset_photo();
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
    let mut values = photo_values(0.0, harness.state().record.count());
    let at = values
        .tools
        .iter()
        .position(|tool| tool.tool == "white_balance");
    values.tools[at.expect("White Balance among the tools")] =
        crate::testing::tool_panel::white_balance_on(&image, &[]);
    harness.state().queue(Event::Values(values));
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The settings with Temperature Scale `scale`.
fn settings_with(scale: TemperatureScale) -> Settings {
    let mut settings = Settings::default();
    settings.edit.temperature_scale = scale;
    settings
}

/// Closes the menus open, a submenu first.
fn close_menus(harness: &mut Harness<'static, Bench>) {
    for _ in 0..3 {
        if harness.query_all_by_role(Role::Menu).next().is_none() {
            return;
        }
        harness.key_press(Key::Escape);
        harness.run();
    }
}

/// ⋯'s Temperature Scale ▸ of `tool`, opened: each option's name and whether it is checked.
fn scales(harness: &mut Harness<'static, Bench>, tool: &str) -> Vec<(String, Option<Toggled>)> {
    close_menus(harness);
    harness
        .get_by_role_and_label(Role::Button, &format!("{tool} options"))
        .click();
    harness.run();
    harness.get_by_label("Temperature Scale").click();
    harness.run();
    ["Two-Part", "Logarithmic", "Even"]
        .map(|name| {
            let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, name);
            (name.to_owned(), item.accesskit_node().toggled())
        })
        .to_vec()
}

/// Chooses `name` in the ⋯ of `tool`, and closes the menu.
fn choose(harness: &mut Harness<'static, Bench>, tool: &str, name: &str) {
    scales(harness, tool);
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, name)
        .click();
    harness.run();
}

fn checked(options: &[(String, Option<Toggled>)]) -> Vec<&str> {
    (options.iter())
        .filter(|(_, toggled)| *toggled == Some(Toggled::True))
        .map(|(name, _)| name.as_str())
        .collect()
}

/// Temperature Scale ▸ in White Balance's ⋯ and in Colour Calibration's lists the three
/// scales with Two-part checked at first; choosing Logarithmic in one checks it in the
/// other, and settings keep it for the next start.
#[test]
fn the_menu_in_both_tools_follows_one_setting_kept_across_a_restart() {
    let mut harness = scale_bench(&Settings::default());
    let ctx = harness.ctx.clone();
    for tool in ["White Balance", "Colour Calibration"] {
        let options = scales(&mut harness, tool);
        assert_eq!(options.len(), 3, "{tool}");
        assert_eq!(checked(&options), ["Two-Part"], "{tool}");
    }
    choose(&mut harness, "White Balance", "Logarithmic");
    let options = scales(&mut harness, "Colour Calibration");
    assert_eq!(checked(&options), ["Logarithmic"]);
    let kept = harness.state().shell.to_settings(&ctx);
    assert_eq!(kept.edit.temperature_scale, TemperatureScale::Logarithmic);
    // The next start, with the file's values.
    let mut harness = scale_bench(&kept);
    let options = scales(&mut harness, "White Balance");
    assert_eq!(checked(&options), ["Logarithmic"]);
    // Chosen in Colour Calibration, it checks in White Balance too.
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Even")
        .click();
    harness.run();
    let options = scales(&mut harness, "White Balance");
    assert_eq!(checked(&options), ["Even"]);
}

/// Where `--conf` sets the Temperature Scale for the run, the settings store refuses the
/// change, so both tools draw its three items disabled, saying why, the one given checked,
/// and choosing one changes nothing: the scale stays the one given.
#[test]
fn a_scale_given_by_conf_draws_its_items_disabled_saying_why() {
    let given = bench_given_in(OperatingSystem::Nix, &["edit.temperature_scale=even"], SIZE);
    let mut harness = with_white_balance(given);
    for tool in ["White Balance", "Colour Calibration"] {
        let options = scales(&mut harness, tool);
        assert_eq!(checked(&options), ["Even"], "{tool}");
        for name in ["Two-Part", "Logarithmic", "Even"] {
            let item = harness.get_by_role_and_label(Role::MenuItemCheckBox, name);
            let node = item.accesskit_node();
            let why = node.description();
            assert!(node.is_disabled(), "{tool}: {name}");
            assert_eq!(
                why.as_deref(),
                Some("Set by --conf for this run"),
                "{tool}: {name}"
            );
        }
    }
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Logarithmic")
        .click();
    harness.run();
    assert_eq!(
        harness.state().shell.temperature_scale,
        TemperatureScale::Even
    );
}

/// The value a press at `x` on White Balance's Temperature track gives, the app's last
/// `SetControl` of it, the press released after. A press that changes nothing sends nothing,
/// so `known` holds each place pressed with what it gave.
fn temperature_at(
    harness: &mut Harness<'static, Bench>,
    x: f32,
    known: &mut Vec<(f32, f32)>,
) -> f32 {
    if let Some((_, value)) = known.iter().find(|(at, _)| *at == x) {
        return *value;
    }
    let rect = harness
        .query_all_by_role_and_label(Role::Slider, TEMPERATURE)
        .next()
        .expect("White Balance's Temperature")
        .rect();
    let at = egui::pos2(x.clamp(rect.left(), rect.right()), rect.center().y);
    harness.hover_at(at);
    harness.run();
    harness.drag_at(at);
    harness.run();
    let sent = harness.state_mut().take_commands();
    harness.drop_at(at);
    harness.run();
    harness.state_mut().forget_sent();
    let value = sent.iter().rev().find_map(|command| match command {
        Command::SetControl {
            tool,
            control,
            value: ControlValue::Number(value),
            ..
        } if tool == "white_balance" && control == "temperature" => Some(*value),
        _ => None,
    });
    let value = value.unwrap_or_else(|| panic!("no Temperature sent at {x}: {sent:?}"));
    known.push((x, value));
    value
}

/// How far, in kelvin, a drag of `pixels` along the track moves the temperature from the
/// place daylight, 5500 K, is at on the track as drawn.
fn kelvin_a_drag_moves(harness: &mut Harness<'static, Bench>, pixels: f32) -> f32 {
    let rect = harness
        .query_all_by_role_and_label(Role::Slider, TEMPERATURE)
        .next()
        .expect("White Balance's Temperature")
        .rect();
    // The value rises along the track: bisect for the pixel that gives 5500 K.
    let (mut low, mut high) = (rect.left() + 1.0, rect.right() - 1.0);
    let mut known = Vec::new();
    for _ in 0..10 {
        let middle = ((low + high) / 2.0).round();
        if temperature_at(harness, middle, &mut known) < 5500.0 {
            low = middle;
        } else {
            high = middle;
        }
    }
    let from = temperature_at(harness, low, &mut known);
    let to = temperature_at(harness, low + pixels, &mut known);
    assert!(
        (4500.0..6500.0).contains(&from),
        "daylight at {low}: {from} K"
    );
    to - from
}

/// A drag of the same length around daylight moves the temperature less under Two-part, whose
/// left half is 1901 to 7000 K, than under Even, darktable's track, 1901 to 25000 K;
/// Logarithmic lies between them.
#[test]
fn a_drag_around_daylight_moves_less_under_two_part_than_under_even() {
    let moved = |scale| {
        let mut harness = scale_bench(&settings_with(scale));
        kelvin_a_drag_moves(&mut harness, 10.0)
    };
    let (two_part, logarithmic, even) = (
        moved(TemperatureScale::TwoPart),
        moved(TemperatureScale::Logarithmic),
        moved(TemperatureScale::Even),
    );
    assert!(
        two_part > 0.0 && two_part < logarithmic && logarithmic < even,
        "{two_part} {logarithmic} {even}"
    );
}

/// The scale moves where a value sits along the track and nothing else: with one stored
/// value the Temperature row reads the same, and the app sends no command, under each scale.
#[test]
fn the_photo_is_the_same_under_every_scale_for_one_stored_value() {
    let mut harness = scale_bench(&Settings::default());
    let read = |harness: &Harness<'static, Bench>| {
        let slider = harness
            .query_all_by_role_and_label(Role::Slider, TEMPERATURE)
            .next()
            .expect("White Balance's Temperature");
        let node = slider.accesskit_node();
        (node.numeric_value(), node.value())
    };
    let stored = read(&harness);
    assert!(stored.0.is_some(), "{stored:?}");
    let before = harness.state().shell.to_settings(&harness.ctx).edit;
    for name in ["Logarithmic", "Even", "Two-Part"] {
        choose(&mut harness, "White Balance", name);
        assert_eq!(read(&harness), stored, "{name}");
        assert_eq!(harness.state_mut().take_commands(), [], "{name}");
    }
    // The edit is what it was: only the preference was ever written.
    let after = harness.state().shell.to_settings(&harness.ctx).edit;
    assert_eq!(after, before);
}
