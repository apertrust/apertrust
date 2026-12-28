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

use apertrust_operations::OPERATIONS;
use apertrust_operations::colorequal::ColorEqual;
use apertrust_plugin::{Kind, Operation};

use super::*;
use crate::check;
use crate::testing::{DarktablePicker, DarktableSlider};
use crate::values::ControlValue;

fn bind(set: &[(&str, ControlValue)]) -> Vec<Setting> {
    let image = crate::testing::image();
    let mut values = ToolValues::new();
    for (control, value) in set {
        values.set(control, value.clone());
    }
    let values =
        values.off_defaults(&ColourEqualizer.defaults(&image, &Base::new(OPERATIONS, &image)));
    ColourEqualizer.bind(&values, &image, &Base::new(OPERATIONS, &image))
}

#[test]
fn the_definition_holds_and_its_binding_sweeps_inside_the_schema() {
    DEFINITION.check().unwrap();
    let (accepted, rejected) = check::accept(&[&ColourEqualizer], OPERATIONS);
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(accepted.len(), 1);
    for image in [crate::testing::image(), ImageContext::full(8, 8)] {
        let problems = check::sweep(&ColourEqualizer, OPERATIONS, &image);
        assert!(problems.is_empty(), "{problems:?}");
    }
}

#[test]
fn its_options_are_an_options_group_last_on_every_tab() {
    DEFINITION.check().unwrap();
    let group = DEFINITION.tool.after.iter().find_map(|row| match row {
        Row::Group(group) => Some(group),
        _ => None,
    });
    let group = group.expect("a group after the tabs");
    assert_eq!((group.id, group.kind), ("options", GroupKind::Options));
    assert!(matches!(DEFINITION.tool.after.last(), Some(Row::Group(last)) if last.id == "options"));
    // Its title is a collapsible group's, so its name is as before.
    assert_eq!(
        crate::messages::group_title("colour_equalizer", group.id, group.kind),
        "tool-colour_equalizer-collapsible-options"
    );
}

#[test]
fn it_owns_every_parameter_of_the_operation_each_with_one_control() {
    let schema = ColorEqual.schema();
    let owned: Vec<&str> = OWNS.iter().map(|owned| owned.param).collect();
    let params: Vec<&str> = schema.params.iter().map(|param| param.name).collect();
    assert_eq!(owned.len(), params.len());
    for param in &params {
        assert!(owned.contains(param), "{param}");
    }
    // Each number control's default and ends are its parameter's, shown as its slider
    // shows them, within an f32 step; the binding never writes a default.
    for p in &PARAMETERS {
        let control = DEFINITION.control(p.control).unwrap();
        let ControlKind::Number {
            min, max, default, ..
        } = control.kind
        else {
            panic!("{} is a number", p.control);
        };
        let param = schema.param(p.param).unwrap();
        let Kind::Float {
            min: low,
            max: high,
            default: untouched,
        } = param.kind
        else {
            panic!("{} is a float", p.param);
        };
        for (shown, darktable) in [(min, low), (max, high), (default, untouched)] {
            let bound = p.param(shown);
            assert!(
                (bound - darktable).abs() <= f32::EPSILON * darktable.abs().max(1.0),
                "{}: {bound} for {darktable}",
                p.control
            );
        }
    }
    let Kind::Bool { default } = schema.param(USE_FILTER).unwrap().kind else {
        panic!("the guided filter is a flag");
    };
    assert_eq!(
        DEFINITION.control(FOLLOW_COLOUR_AREAS).unwrap().kind,
        ControlKind::Bool { default }
    );
}

/// A slider darktable shows as it is, with `digits` decimals.
const fn shown(id: &'static str, hard: (f32, f32), digits: u8) -> DarktableSlider {
    DarktableSlider::new(id, hard, digits)
}

/// A node's gain: `_init_sliders`' "%" format, a factor of 100, its offset of −100
/// and two digits.
const fn gain(id: &'static str) -> DarktableSlider {
    DarktableSlider::new(id, (0.0, 2.0), 2).shown_as(100.0, -100.0)
}

const HUE: (f32, f32) = (-180.0, 180.0);

/// darktable's color equalizer sliders (`src/iop/colorequal.c`, the params,
/// `gui_init` and `_init_sliders`), in its parameters' units:
/// `docs/tools/colour-equalizer.md`'s slider table.
const DARKTABLE: [DarktableSlider; 31] = [
    shown("red_hue", HUE, 2),
    shown("orange_hue", HUE, 2),
    shown("yellow_hue", HUE, 2),
    shown("green_hue", HUE, 2),
    shown("cyan_hue", HUE, 2),
    shown("blue_hue", HUE, 2),
    shown("purple_hue", HUE, 2),
    shown("magenta_hue", HUE, 2),
    gain("red_saturation"),
    gain("orange_saturation"),
    gain("yellow_saturation"),
    gain("green_saturation"),
    gain("cyan_saturation"),
    gain("blue_saturation"),
    gain("purple_saturation"),
    gain("magenta_saturation"),
    gain("red_lightness"),
    gain("orange_lightness"),
    gain("yellow_lightness"),
    gain("green_lightness"),
    gain("cyan_lightness"),
    gain("blue_lightness"),
    gain("purple_lightness"),
    gain("magenta_lightness"),
    // `set_digits(0)` after the "°" format.
    shown("range_shift", (-23.0, 23.0), 0),
    shown("white_point", (-2.0, 16.0), 2).soft(-2.0, 2.0),
    shown("curve_smoothing", (0.05, 2.0), 2),
    shown("hue_radius", (1.0, 10.0), 1),
    // `set_digits(3)`, then the "%" format's factor of 100 takes two of them.
    shown("saturation_threshold", (0.0, 0.3), 1).shown_as(100.0, 0.0),
    shown("threshold_sharpness", (-1.0, 1.0), 3),
    shown("effect_radius", (1.0, 128.0), 1),
];

#[test]
fn its_sliders_are_darktable_s() {
    // The nodes' sliders are the sliders view's; the graph draws the same controls.
    let differences =
        crate::testing::slider_differences(&ColourEqualizer, &DEFINITION.defaults(), &DARKTABLE);
    assert!(differences.is_empty(), "{differences:#?}");
    // The factor and offset each shows are the ones its binding goes back by.
    for p in &PARAMETERS {
        let darktable = DARKTABLE.iter().find(|s| s.id == p.control).unwrap();
        assert_eq!(
            (darktable.factor, darktable.offset),
            (p.factor, p.offset),
            "{}",
            p.control
        );
    }
}

/// darktable's picker on White point (its white level) (`colorequal.c`, `gui_init` and
/// `color_picker_apply`), an area writing its value.
#[test]
fn its_pickers_are_darktable_s() {
    let darktable = [DarktablePicker {
        id: "white_point",
        slider: "white_point",
        kind: PickerKind::Area,
        denoise: false,
        output: false,
        writes: &["white_point"],
        settings: &[],
    }];
    assert_eq!(crate::testing::pickers_on_sliders(&DEFINITION), darktable);
}

#[test]
fn at_its_defaults_it_sets_nothing() {
    let image = crate::testing::image();
    let base = Base::new(OPERATIONS, &image);
    assert!(
        ColourEqualizer
            .bind(&ToolValues::new(), &image, &base)
            .is_empty()
    );
    let defaults: Vec<(&str, ControlValue)> =
        CONTROLS.iter().map(|c| (c.id, c.default())).collect();
    assert!(bind(&defaults).is_empty());
}

#[test]
fn a_node_s_percentage_sets_its_gain_and_the_rest_bind_as_shown() {
    let number = ControlValue::Number;
    let settings = bind(&[
        ("green_hue", number(-12.5)),
        ("blue_saturation", number(25.0)),
        ("red_lightness", number(-40.0)),
        ("saturation_threshold", number(5.0)),
        ("white_point", number(-1.5)),
        (FOLLOW_COLOUR_AREAS, ControlValue::Bool(false)),
    ]);
    let value = |param: &str| {
        settings
            .iter()
            .find(|setting| setting.param == param)
            .map(|setting| setting.value.clone())
    };
    assert_eq!(value("hue_green"), Some(Value::Float(-12.5)));
    assert_eq!(value("sat_blue"), Some(Value::Float(1.25)));
    assert_eq!(value("bright_red"), Some(Value::Float(0.6)));
    assert_eq!(value("threshold"), Some(Value::Float(0.05)));
    assert_eq!(value("white_level"), Some(Value::Float(-1.5)));
    assert_eq!(value("use_filter"), Some(Value::Bool(false)));
    assert_eq!(settings.len(), 6);
}

/// The tool's values with `set`, the rest at their defaults.
fn values(set: &[(&'static str, f32)]) -> Controls {
    let mut values = Controls::new();
    for (control, value) in set {
        values.set(control, ControlValue::Number(*value));
    }
    values
}

#[test]
fn each_tab_s_curve_is_the_one_the_operation_renders() {
    use apertrust_operations::colorequal::{Curves, LUT_SIZE, Settings};
    let shown = values(&[
        ("green_hue", 30.0),
        ("blue_hue", -45.0),
        ("curve_smoothing", 0.5),
        ("red_saturation", 40.0),
        ("cyan_saturation", -100.0),
        ("orange_lightness", 25.0),
        ("range_shift", 10.0),
    ]);
    let mut settings = Settings::default();
    settings.hue[3] = 30.0;
    settings.hue[5] = -45.0;
    settings.smoothing_hue = 0.5;
    settings.saturation[0] = 1.4;
    settings.saturation[4] = 0.0;
    settings.brightness[1] = 1.25;
    settings.hue_shift = 10.0;
    let tables = Curves::new(&settings);
    // The operation's table at the UCS hue a conventional hue `degrees` from red has,
    // Range shift turning the nodes from where the graph's curve counts.
    let rendered =
        |table: &[f32], degrees: f32| lookup_gamut(table, ucs_hue(degrees + settings.hue_shift));
    assert_eq!(tables.hue.len(), LUT_SIZE);
    for degrees in (0..72).map(|k| k as f32 * 5.0) {
        let hue = ColourEqualizer.curve("red_hue", &shown).unwrap()(degrees);
        let expected = rendered(&tables.hue, degrees).to_degrees();
        assert!(
            (hue - expected).abs() < 0.1,
            "hue at {degrees}°: {hue} {expected}"
        );
        let saturation = ColourEqualizer.curve("red_saturation", &shown).unwrap()(degrees);
        let expected = rendered(&tables.saturation, degrees) * 100.0 - 100.0;
        assert!(
            (saturation - expected).abs() < 0.1,
            "{degrees}°: {saturation} {expected}"
        );
        let lightness = ColourEqualizer.curve("red_lightness", &shown).unwrap()(degrees);
        let expected = rendered(&tables.brightness, degrees) * 100.0 - 100.0;
        assert!(
            (lightness - expected).abs() < 0.1,
            "{degrees}°: {lightness} {expected}"
        );
    }
    // Through the nodes, at their hues, and clipped at no saturation.
    let hue = ColourEqualizer.curve("red_hue", &shown).unwrap();
    assert!((hue(135.0) - 30.0).abs() < 0.5, "{}", hue(135.0));
    let saturation = ColourEqualizer.curve("red_saturation", &shown).unwrap();
    assert!((saturation(0.0) - 40.0).abs() < 1.0, "{}", saturation(0.0));
    assert!(saturation(180.0) >= -100.0);
    // Only a curve's first node names its graph.
    assert!(ColourEqualizer.curve("green_hue", &shown).is_none());
    assert_eq!(
        ColourEqualizer.curve_offset("red_saturation", &shown),
        Some(10.0 / 360.0)
    );
    assert_eq!(ColourEqualizer.curve_offset("range_shift", &shown), None);
}

#[test]
fn each_tab_paints_its_strip_and_a_background_of_its_own() {
    let none = Controls::new();
    let hue = ColourEqualizer.curve_paint("red_hue", &none).unwrap();
    let saturation = ColourEqualizer
        .curve_paint("red_saturation", &none)
        .unwrap();
    let lightness = ColourEqualizer.curve_paint("red_lightness", &none).unwrap();
    for paint in [&hue, &saturation, &lightness] {
        assert_eq!(paint.strip.len(), PAINT_COLUMNS);
        assert_eq!(paint.columns, PAINT_COLUMNS);
        assert_eq!(paint.background.len(), PAINT_COLUMNS * PAINT_ROWS);
    }
    // The same strip on every tab; at the middle of the Hue tab's background its
    // colours, no hue turned.
    assert_eq!(hue.strip, saturation.strip);
    let middle = PAINT_ROWS / 2 * PAINT_COLUMNS;
    assert_eq!(
        hue.background[middle..middle + PAINT_COLUMNS],
        hue.strip[..]
    );
    // Grey at the foot of the Saturation tab's, black at the Lightness tab's.
    let foot = (PAINT_ROWS - 1) * PAINT_COLUMNS;
    let [r, g, b] = saturation.background[foot + 10];
    assert!((r - g).abs() < 2e-3 && (g - b).abs() < 2e-3, "{r} {g} {b}");
    assert!(lightness.background[foot + 10].iter().all(|&c| c < 1e-3));
}

/// Each tab lists both views of its eight nodes (decision 31): their sliders, red to magenta,
/// each on darktable's track of its range (`_init_sliders`) following Range shift, and the
/// graph over the same controls; the three open in the graph, as darktable does, and
/// ⋯ names Show as Sliders.
#[test]
fn each_tab_lists_its_nodes_as_sliders_and_as_the_graph_and_opens_in_the_graph() {
    assert!(DEFINITION.check().is_ok());
    assert_eq!(
        DEFINITION.show_as,
        [
            ShowAsTab {
                tab: "hue",
                opens_in: OpensIn::Second
            },
            ShowAsTab {
                tab: "saturation",
                opens_in: OpensIn::Second
            },
            ShowAsTab {
                tab: "lightness",
                opens_in: OpensIn::Second
            },
        ]
    );
    assert!(!DEFINITION.opens_in_sliders());
    for (tab, nodes, channel) in [
        ("hue", HUES, NodeChannel::Hue),
        ("saturation", SATURATIONS, NodeChannel::Saturation),
        ("lightness", LIGHTNESSES, NodeChannel::Lightness),
    ] {
        let rows = DEFINITION
            .tool
            .tabs
            .iter()
            .find(|found| found.id == Some(tab))
            .unwrap()
            .rows;
        let sliders: Vec<(&str, Track)> = rows
            .iter()
            .filter_map(|row| match row {
                Row::Slider(slider) => Some((slider.control, slider.track)),
                _ => None,
            })
            .collect();
        let expected: Vec<(&str, Track)> = nodes
            .iter()
            .enumerate()
            .map(|(node, &control)| {
                let track = Track::Node {
                    channel,
                    node,
                    shift: "range_shift",
                };
                (control, track)
            })
            .collect();
        assert_eq!(sliders, expected, "{tab}");
        let graphs: Vec<&[&str]> = rows
            .iter()
            .filter_map(|row| match row {
                Row::Custom {
                    widget: Widget::HueCurve,
                    controls,
                } => Some(*controls),
                _ => None,
            })
            .collect();
        assert_eq!(graphs, [&nodes[..]], "{tab}");
    }
    assert!(
        DEFINITION.tool.menus.iter().any(
            |item| matches!(item.entry, MenuEntry::Action(action) if action == SHOW_AS_SLIDERS)
        )
    );
}
