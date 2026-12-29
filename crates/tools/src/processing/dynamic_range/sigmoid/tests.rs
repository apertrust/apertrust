// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2020-2026  darktable developers (ported from src/iop/sigmoid.c)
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

//! Sigmoid's rows of `docs/tools/sigmoid.md`, each test named by its row, S0 to S8, on
//! Dynamic Range with Sigmoid chosen.

use std::collections::BTreeSet;

use apertrust_operations::OPERATIONS;
use apertrust_plugin::{ImageContext, Operation, ParamValues, Value};

use super::super::{DEFINITION, DynamicRange, METHOD, METHODS};
use super::*;
use crate::definition::ProcessingDefinition;
use crate::mapping::{self, Params};
use crate::testing::DarktableSlider;
use crate::values::ControlValue;
use crate::{Base, ProcessingTool, Setting, ToolValues, check};

/// Method at Sigmoid.
fn sigmoid_chosen() -> ControlValue {
    let index = METHODS.iter().position(|m| *m == SIGMOID).unwrap();
    ControlValue::Choice(index as u32)
}

/// Dynamic Range with Sigmoid chosen whatever its values hold: darktable's values hold no
/// method, the import choosing it from them being planned (decision 142), so their round
/// trip and the sweeps of Sigmoid's controls choose it here.
struct OnSigmoid;

impl ProcessingTool for OnSigmoid {
    fn definition(&self) -> &'static ProcessingDefinition {
        DynamicRange.definition()
    }

    fn owns(&self) -> &'static [Owned] {
        DynamicRange.owns()
    }

    fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
        let mut values = values.clone();
        values.set(METHOD, sigmoid_chosen());
        DynamicRange.bind(&values, image, base)
    }
}

/// The settings `set` bind with Sigmoid chosen, every other control at its default.
fn bind(set: &[(&str, ControlValue)]) -> Vec<Setting> {
    let image = crate::testing::image();
    let mut values = ToolValues::new();
    values.set(METHOD, sigmoid_chosen());
    for (control, value) in set {
        values.set(control, value.clone());
    }
    let values =
        values.off_defaults(&DynamicRange.defaults(&image, &Base::new(OPERATIONS, &image)));
    DynamicRange.bind(&values, &image, &Base::new(OPERATIONS, &image))
}

/// `rows` and every row they hold, in order.
fn all(rows: &'static [Row]) -> Vec<&'static Row> {
    let mut all = Vec::new();
    for row in rows {
        all.push(row);
        all.extend(self::all(row.rows()));
    }
    all
}

/// Every row of the page, Tones' then Colours', a group's rows after it.
fn page() -> Vec<&'static Row> {
    let mut rows = all(&TONES);
    rows.extend(all(&COLOURS));
    rows
}

/// darktable's stored values `values` of `sigmoid`, as the import hands them to the tool.
fn darktable(values: &[(&str, Value)]) -> Params {
    let mut stored = ParamValues::new();
    for (param, value) in values {
        stored.set(param, value.clone());
    }
    let mut params = Params::new();
    params.set(SIGMOID, 0, stored);
    params
}

/// darktable's `deg2radf`: degrees to radians in f32, as its presets compute them.
fn deg2radf(degrees: f32) -> f32 {
    degrees * std::f32::consts::PI / 180.0
}

/// What the round trip of `params` loses, every parameter read.
fn round_trip(params: &Params) -> Vec<String> {
    check::round_trip(
        &OnSigmoid,
        OPERATIONS,
        params,
        &crate::testing::image(),
        &|_, _, _| true,
    )
}

/// With Sigmoid chosen, its binding sweeps inside the schema.
#[test]
fn its_binding_sweeps_inside_the_schema() {
    for image in [crate::testing::image(), ImageContext::full(8, 8)] {
        let problems = check::sweep(&OnSigmoid, OPERATIONS, &image);
        assert!(problems.is_empty(), "{problems:?}");
    }
}

/// The controls of `rows`, in the order the page shows them.
fn shown_in(rows: &[Row]) -> Vec<&'static str> {
    rows.iter()
        .flat_map(|row| {
            let own = row.controls().iter().copied();
            own.chain(shown_in(row.rows())).collect::<Vec<_>>()
        })
        .collect()
}

/// The page is AgX's two tabs (decision 146): Tones, the strip, Contrast, Contrast
/// balance and Output, closed at first; Colours, Bright colours first, then Keep hues, each
/// colour's fade and hue shift, Restore and Base primaries, in no group; every control
/// once, in the page's order.
#[test]
fn its_page_is_tones_and_colours_in_the_board_s_order() {
    assert!(matches!(
        TONES[0],
        Row::Custom {
            widget: Widget::SigmoidCurve,
            controls: &[],
        }
    ));
    assert_eq!(
        shown_in(&TONES),
        [CONTRAST, CONTRAST_BALANCE, OUTPUT_WHITE, OUTPUT_BLACK]
    );
    assert_eq!(
        shown_in(&COLOURS),
        [
            BRIGHT_COLOURS,
            KEEP_HUES,
            "sigmoid_red_fade",
            "sigmoid_red_hue_shift",
            "sigmoid_green_fade",
            "sigmoid_green_hue_shift",
            "sigmoid_blue_fade",
            "sigmoid_blue_hue_shift",
            RESTORE,
            BASE_PRIMARIES,
        ]
    );
    let mut shown = shown_in(&TONES);
    shown.extend(shown_in(&COLOURS));
    shown.sort_unstable();
    let mut controls: Vec<&str> = CONTROLS.iter().map(|c| c.id).collect();
    controls.sort_unstable();
    assert_eq!(controls, shown);
    // Output alone a group, collapsible, so closed at first.
    let groups: Vec<(&str, GroupKind)> = page()
        .into_iter()
        .filter_map(|row| match row {
            Row::Group(group) => Some((group.id, group.kind)),
            _ => None,
        })
        .collect();
    assert_eq!(groups, [("sigmoid_output", GroupKind::Collapsible)]);
    assert!(!DEFINITION.tool.open_at_first);
    // Bright colours a list, first on Colours, Fade to white the default.
    assert!(matches!(
        COLOURS[0],
        Row::Choice {
            control: BRIGHT_COLOURS,
            style: ChoiceStyle::List,
            ..
        }
    ));
    assert_eq!(
        DEFINITION.defaults().get(BRIGHT_COLOURS),
        Some(&ControlValue::Choice(0))
    );
}

/// S5: Keep hues, the per-colour rows, Restore and Base primaries show with Fade to white
/// alone, as darktable's `gui_changed` shows preserve hue and the primaries section for per
/// channel, so Keep colour leaves Bright colours alone on Colours; nothing else follows
/// Bright colours.
#[test]
fn s5_keep_hues_and_per_colour_show_with_fade_to_white_only() {
    let whens: Vec<(&str, &[&str], Vec<&str>)> = page()
        .into_iter()
        .filter_map(|row| match row {
            Row::When { control, is, rows } => Some((*control, *is, shown_in(rows))),
            _ => None,
        })
        .collect();
    let [(control, is, shown)] = whens.as_slice() else {
        panic!("one row following a control: {whens:?}");
    };
    assert_eq!((*control, *is), (BRIGHT_COLOURS, &[FADE_TO_WHITE][..]));
    assert_eq!(shown[0], KEEP_HUES);
    let per_colour: Vec<&str> = CONTROLS[4..12].iter().map(|c| c.id).collect();
    assert_eq!(shown[1..], per_colour[..]);
    assert_eq!(COLOURS.len(), 2, "Bright colours and the rows it shows");
    // Output shows whatever Bright colours holds.
    let Row::Group(output) = &TONES[3] else {
        panic!("Output last on Tones");
    };
    assert_eq!(output.id, "sigmoid_output");
}

/// darktable's sigmoid sliders (`src/iop/sigmoid.c`, the params and `gui_init`), in its
/// parameters' units: `docs/tools/sigmoid.md`'s slider table.
const DARKTABLE: [DarktableSlider; 12] = [
    DarktableSlider::new(CONTRAST, (0.1, 10.0), 3).soft(0.7, 3.0),
    DarktableSlider::new(CONTRAST_BALANCE, (-1.0, 1.0), 2),
    DarktableSlider::new(KEEP_HUES, (0.0, 100.0), 2),
    fade("sigmoid_red_fade"),
    rotation("sigmoid_red_hue_shift"),
    fade("sigmoid_green_fade"),
    rotation("sigmoid_green_hue_shift"),
    fade("sigmoid_blue_fade"),
    rotation("sigmoid_blue_hue_shift"),
    DarktableSlider::new(RESTORE, (0.0, 1.0), 0).shown_as(100.0, 0.0),
    DarktableSlider::new(OUTPUT_WHITE, (20.0, 1600.0), 2).soft(50.0, 100.0),
    DarktableSlider::new(OUTPUT_BLACK, (0.0, 15.0), 4).soft(0.0, 1.0),
];

/// An attenuation: `set_factor(100)`, one digit, soft range 0 to 0.5.
const fn fade(id: &'static str) -> DarktableSlider {
    DarktableSlider::new(id, (0.0, 0.99), 1)
        .shown_as(100.0, 0.0)
        .soft(0.0, 0.5)
}

/// A rotation: `set_factor(RAD_2_DEG)`, one digit.
const fn rotation(id: &'static str) -> DarktableSlider {
    DarktableSlider::new(id, (-ROTATION, ROTATION), 1).shown_as(RAD_2_DEG, 0.0)
}

/// S8: every slider is darktable's, and the factor it shows is the one its mapping row
/// divides by.
#[test]
fn s8_its_sliders_are_darktable_s() {
    // Sigmoid's; AgX's are its own test's.
    let differences =
        crate::testing::slider_differences(&DynamicRange, &DEFINITION.defaults(), &DARKTABLE);
    let differences: Vec<String> = (differences.into_iter())
        .filter(|d| d.starts_with("sigmoid_"))
        .collect();
    assert!(differences.is_empty(), "{differences:#?}");
    for slider in &DARKTABLE {
        let row = MAPPING.iter().find(|row| row.control == slider.id).unwrap();
        let factor = match row.map {
            Map::Factor(factor) => factor,
            _ => 1.0,
        };
        assert_eq!(slider.factor, factor, "{}", slider.id);
    }
}

/// It owns every parameter of `sigmoid` once, each with its control's mapping row.
#[test]
fn it_owns_every_parameter_of_the_operation_each_with_its_row() {
    let schema = apertrust_operations::sigmoid::Sigmoid.schema();
    let params: BTreeSet<&str> = schema.params.iter().map(|p| p.name).collect();
    let sigmoid: Vec<&Owned> = (DynamicRange.owns().iter())
        .filter(|o| o.operation == SIGMOID)
        .collect();
    let owned: BTreeSet<&str> = sigmoid.iter().map(|o| o.param).collect();
    assert_eq!(owned, params);
    assert_eq!(sigmoid.len(), params.len());
    let mapped: BTreeSet<&str> = MAPPING.iter().map(|row| row.control).collect();
    let controls: BTreeSet<&str> = CONTROLS.iter().map(|c| c.id).collect();
    assert_eq!(mapped, controls);
}

/// S0: at its defaults, written or not, it sets nothing.
#[test]
fn s0_at_its_defaults_it_sets_nothing() {
    assert!(bind(&[]).is_empty());
    let defaults = DEFINITION.defaults();
    let every: Vec<(&str, ControlValue)> = CONTROLS
        .iter()
        .map(|c| (c.id, defaults.get(c.id).unwrap().clone()))
        .collect();
    assert!(bind(&every).is_empty());
    // Darktable's defaults are the schema's: its new instance, the scene-referred default.
    let schema = apertrust_operations::sigmoid::Sigmoid.schema();
    let params = schema.params.iter().map(|p| (p.name, p.default()));
    let unbound = DynamicRange
        .unbind(&darktable(&params.collect::<Vec<_>>()))
        .unwrap();
    for control in &CONTROLS {
        assert_eq!(
            unbound.get(control.id),
            defaults.get(control.id),
            "{}",
            control.id
        );
    }
}

/// S1: each control moved sets its own parameter alone, through its transfer, and moved
/// back to its default sets nothing.
#[test]
fn s1_each_control_moved_sets_its_parameter_alone_and_back_sets_nothing() {
    let moves = [
        (CONTRAST, ControlValue::Number(2.2), Value::Float(2.2)),
        (
            CONTRAST_BALANCE,
            ControlValue::Number(0.4),
            Value::Float(0.4),
        ),
        (BRIGHT_COLOURS, ControlValue::Choice(1), Value::Choice(1)),
        (KEEP_HUES, ControlValue::Number(0.0), Value::Float(0.0)),
        (
            "sigmoid_red_fade",
            ControlValue::Number(10.0),
            Value::Float(0.1),
        ),
        (
            "sigmoid_green_hue_shift",
            ControlValue::Number(-1.0),
            Value::Float(-1.0 / RAD_2_DEG),
        ),
        (RESTORE, ControlValue::Number(40.0), Value::Float(0.4)),
        (BASE_PRIMARIES, ControlValue::Choice(4), Value::Choice(4)),
        (OUTPUT_WHITE, ControlValue::Number(92.0), Value::Float(92.0)),
        (OUTPUT_BLACK, ControlValue::Number(2.5), Value::Float(2.5)),
    ];
    let defaults = DEFINITION.defaults();
    for (control, moved, param) in moves {
        let row = MAPPING.iter().find(|row| row.control == control).unwrap();
        assert_eq!(
            bind(&[(control, moved)]),
            [Setting::new(SIGMOID, row.param.param, param)],
            "{control}"
        );
        let back = defaults.get(control).unwrap().clone();
        assert!(bind(&[(control, back)]).is_empty(), "{control}");
    }
}

/// S2: the same values bind the same settings whichever was set first.
#[test]
fn s2_the_same_values_set_in_any_order_bind_the_same() {
    let set = [
        (CONTRAST, ControlValue::Number(1.8)),
        ("sigmoid_blue_fade", ControlValue::Number(15.0)),
        (BASE_PRIMARIES, ControlValue::Choice(1)),
        (OUTPUT_BLACK, ControlValue::Number(0.5)),
    ];
    let forward = bind(&set);
    let mut reversed = set.clone();
    reversed.reverse();
    let sorted = |mut settings: Vec<Setting>| {
        settings.sort_by(|a, b| a.param.cmp(b.param));
        settings
    };
    assert_eq!(sorted(forward.clone()), sorted(bind(&reversed)));
    assert_eq!(forward.len(), 4);
}

/// S3: background only until layers come (decision 33).
#[test]
fn s3_it_works_on_the_background_only() {
    assert!(!DEFINITION.layers);
}

/// S4: the golden cases' values darktable stores, and each range's ends, come back from
/// `unbind` and bind darktable's parameters bit for bit (decision 51), every parameter
/// read; the per-colour values as darktable's sliders write them, the shown value over
/// the factor.
#[test]
fn s4_darktable_s_values_round_trip() {
    let rad = |degrees: f32| degrees / RAD_2_DEG;
    let cases: [&[(&str, Value)]; 4] = [
        // sigmoid-primaries.
        &[
            ("middle_grey_contrast", Value::Float(1.6)),
            ("contrast_skewness", Value::Float(-0.15)),
            ("display_black_target", Value::Float(0.05)),
            ("hue_preservation", Value::Float(70.0)),
            ("base_primaries", Value::Choice(4)),
            ("red_inset", Value::Float(0.12)),
            ("green_inset", Value::Float(0.08)),
            ("blue_inset", Value::Float(0.2)),
            ("red_rotation", Value::Float(rad(2.0))),
            ("green_rotation", Value::Float(rad(-1.5))),
            ("blue_rotation", Value::Float(rad(-3.5))),
            ("purity", Value::Float(0.4)),
        ],
        // sigmoid-rgb-ratio.
        &[
            ("middle_grey_contrast", Value::Float(1.35)),
            ("contrast_skewness", Value::Float(-0.3)),
            ("display_white_target", Value::Float(95.0)),
            ("display_black_target", Value::Float(0.8)),
            ("color_processing", Value::Choice(1)),
        ],
        // Every range's low end.
        &[
            ("middle_grey_contrast", Value::Float(0.1)),
            ("contrast_skewness", Value::Float(-1.0)),
            ("display_white_target", Value::Float(20.0)),
            ("display_black_target", Value::Float(0.0)),
            ("hue_preservation", Value::Float(0.0)),
            ("red_inset", Value::Float(0.0)),
            ("red_rotation", Value::Float(-ROTATION)),
            ("purity", Value::Float(0.0)),
            ("base_primaries", Value::Choice(0)),
        ],
        // And its high end.
        &[
            ("middle_grey_contrast", Value::Float(10.0)),
            ("contrast_skewness", Value::Float(1.0)),
            ("display_white_target", Value::Float(1600.0)),
            ("display_black_target", Value::Float(15.0)),
            ("hue_preservation", Value::Float(100.0)),
            ("blue_inset", Value::Float(0.99)),
            ("blue_rotation", Value::Float(ROTATION)),
            ("purity", Value::Float(1.0)),
            ("base_primaries", Value::Choice(3)),
        ],
    ];
    for (at, case) in cases.iter().enumerate() {
        let problems = round_trip(&darktable(case));
        assert!(problems.is_empty(), "{at}: {problems:?}");
    }
}

/// darktable's `init_presets` at the reference release, each from the one before it as
/// darktable writes them: its name, then the parameters it changes.
fn presets() -> [(&'static str, Vec<(&'static str, Value)>); 4] {
    let targets = [
        ("display_white_target", Value::Float(100.0)),
        ("display_black_target", Value::Float(0.0152)),
        ("color_processing", Value::Choice(0)),
    ];
    let neutral_grey: Vec<(&str, Value)> = targets
        .into_iter()
        .chain([
            ("middle_grey_contrast", Value::Float(1.22)),
            ("contrast_skewness", Value::Float(0.65)),
            ("hue_preservation", Value::Float(100.0)),
        ])
        .collect();
    let with = |from: &[(&'static str, Value)], changes: &[(&'static str, Value)]| {
        let mut preset = from.to_vec();
        for (param, value) in changes {
            match preset.iter_mut().find(|(p, _)| p == param) {
                Some(held) => held.1 = value.clone(),
                None => preset.push((param, value.clone())),
            }
        }
        preset
    };
    let aces = with(
        &neutral_grey,
        &[
            ("middle_grey_contrast", Value::Float(1.6)),
            ("contrast_skewness", Value::Float(-0.2)),
            ("hue_preservation", Value::Float(0.0)),
        ],
    );
    let reinhard = with(
        &aces,
        &[
            ("middle_grey_contrast", Value::Float(1.0)),
            ("contrast_skewness", Value::Float(0.0)),
            ("color_processing", Value::Choice(1)),
        ],
    );
    let smooth = with(
        &reinhard,
        &[
            ("middle_grey_contrast", Value::Float(1.5)),
            ("contrast_skewness", Value::Float(-0.2)),
            ("color_processing", Value::Choice(0)),
            ("hue_preservation", Value::Float(0.0)),
            ("red_inset", Value::Float(0.1)),
            ("green_inset", Value::Float(0.1)),
            ("blue_inset", Value::Float(0.15)),
            ("red_rotation", Value::Float(deg2radf(2.0))),
            ("green_rotation", Value::Float(deg2radf(-1.0))),
            ("blue_rotation", Value::Float(deg2radf(-3.0))),
            ("purity", Value::Float(0.0)),
            ("base_primaries", Value::Choice(1)),
        ],
    );
    [
        ("neutral grey", neutral_grey),
        ("ACES 100-nit like", aces),
        ("Reinhard", reinhard),
        ("smooth", smooth),
    ]
}

/// S7: each of darktable's four presets, its every parameter as `init_presets` writes it
/// on a zeroed one, gives the controls its table shows, and they bind darktable's
/// parameters back bit for bit, but a rotation no degree shown reaches, one f32 step off:
/// smooth's blue, `deg2radf(-3)`.
#[test]
fn s7_darktable_s_presets_give_their_controls_and_bind_back() {
    let schema = apertrust_operations::sigmoid::Sigmoid.schema();
    let want: [&[(&str, ControlValue)]; 4] = [
        &[
            (CONTRAST, ControlValue::Number(1.22)),
            (CONTRAST_BALANCE, ControlValue::Number(0.65)),
            (BRIGHT_COLOURS, ControlValue::Choice(0)),
            (KEEP_HUES, ControlValue::Number(100.0)),
        ],
        &[
            (CONTRAST, ControlValue::Number(1.6)),
            (CONTRAST_BALANCE, ControlValue::Number(-0.2)),
            (BRIGHT_COLOURS, ControlValue::Choice(0)),
            (KEEP_HUES, ControlValue::Number(0.0)),
        ],
        &[
            (CONTRAST, ControlValue::Number(1.0)),
            (CONTRAST_BALANCE, ControlValue::Number(0.0)),
            (BRIGHT_COLOURS, ControlValue::Choice(1)),
            (KEEP_HUES, ControlValue::Number(0.0)),
        ],
        &[
            (CONTRAST, ControlValue::Number(1.5)),
            (CONTRAST_BALANCE, ControlValue::Number(-0.2)),
            (BRIGHT_COLOURS, ControlValue::Choice(0)),
            (KEEP_HUES, ControlValue::Number(0.0)),
            ("sigmoid_red_fade", ControlValue::Number(10.0)),
            ("sigmoid_green_fade", ControlValue::Number(10.0)),
            ("sigmoid_blue_fade", ControlValue::Number(15.0)),
            ("sigmoid_red_hue_shift", ControlValue::Number(2.0)),
            ("sigmoid_green_hue_shift", ControlValue::Number(-1.0)),
            ("sigmoid_blue_hue_shift", ControlValue::Number(-3.0)),
            (RESTORE, ControlValue::Number(0.0)),
            (BASE_PRIMARIES, ControlValue::Choice(1)),
        ],
    ];
    for ((name, set), want) in presets().into_iter().zip(want) {
        // darktable's preset starts from zeroed params: every parameter it does not set
        // is 0, the first choice.
        let mut stored: Vec<(&str, Value)> = schema
            .params
            .iter()
            .map(|p| match p.default() {
                Value::Choice(_) => (p.name, Value::Choice(0)),
                _ => (p.name, Value::Float(0.0)),
            })
            .collect();
        for (param, value) in set {
            stored.iter_mut().find(|(p, _)| *p == param).unwrap().1 = value;
        }
        let params = darktable(&stored);
        let controls = DynamicRange.unbind(&params).unwrap();
        for (control, value) in want {
            let Some(held) = controls.get(control) else {
                panic!("{name}: {control} unset");
            };
            match (held, value) {
                // A shown number is darktable's within f32's rounding of the factor.
                (ControlValue::Number(held), ControlValue::Number(want)) => assert!(
                    (held - want).abs() <= 4.0 * f32::EPSILON * want.abs().max(1.0),
                    "{name}: {control} is {held}, darktable's {want}"
                ),
                (held, want) => assert_eq!(held, want, "{name}: {control}"),
            }
        }
        // The targets at darktable's, the rest of the primaries zero.
        assert_eq!(
            controls.get(OUTPUT_BLACK),
            Some(&ControlValue::Number(0.0152))
        );
        let off = off_a_step(&params);
        assert_eq!(off, unreached(&params), "{name}");
        let want: &[&str] = if name == "smooth" {
            &["blue_rotation"]
        } else {
            &[]
        };
        assert_eq!(off, want, "{name}");
    }
}

/// The parameters of `params` that come back other than stored, bound from the
/// controls `unbind` gives, each one f32 step off at most.
fn off_a_step(params: &Params) -> Vec<&'static str> {
    let image = crate::testing::image();
    let mut values = ToolValues::new();
    for (control, value) in DynamicRange.unbind(params).unwrap().iter() {
        values.set(control, value.clone());
    }
    let values =
        values.off_defaults(&DynamicRange.defaults(&image, &Base::new(OPERATIONS, &image)));
    let bound = OnSigmoid.bind(&values, &image, &Base::new(OPERATIONS, &image));
    let stored = params.get(SIGMOID, 0).unwrap();
    let mut off = Vec::new();
    for row in &MAPPING {
        let param = row.param.param;
        let back = bound
            .iter()
            .find(|s| s.param == param)
            .map(|s| s.value.clone());
        let back = back.unwrap_or_else(|| default_of(param));
        let Some(held) = stored.get(param) else {
            continue;
        };
        if back != held {
            let (&Value::Float(back), &Value::Float(held)) = (&back, &held) else {
                panic!("{param}: {held:?} comes back {back:?}");
            };
            assert!(
                back == held.next_up() || back == held.next_down(),
                "{param}: {held} comes back {back}"
            );
            off.push(param);
        }
    }
    off
}

/// The parameters of `params` shown by a factor that no f32 number shown reaches, which
/// darktable's own slider could not write either (`mapping::shown`).
fn unreached(params: &Params) -> Vec<&'static str> {
    let stored = params.get(SIGMOID, 0).unwrap();
    MAPPING
        .iter()
        .filter(|row| match (row.map, stored.get(row.param.param)) {
            (Map::Factor(factor), Some(Value::Float(held))) => {
                mapping::stored(mapping::shown(held, factor), factor) != held
            }
            _ => false,
        })
        .map(|row| row.param.param)
        .collect()
}

/// `sigmoid`'s default for `param`.
fn default_of(param: &str) -> Value {
    let schema = apertrust_operations::sigmoid::Sigmoid.schema();
    let found = schema.params.iter().find(|p| p.name == param);
    found.expect("a parameter of sigmoid").default()
}

/// S6: each fade is on AgX's track of its primary's purity, attenuating, and each hue
/// shift on AgX's track of its hue, not reversed, both unfilled, as AgX's fades and hue
/// shifts are; the fades over darktable's soft range, 0 to 50 %; nothing else is painted.
#[test]
fn s6_the_per_colour_tracks_are_agx_s_purity_and_hue_ramps() {
    let tracks: Vec<(&str, Track)> = page()
        .into_iter()
        .filter_map(|row| match row {
            Row::Slider(slider) if slider.track != Track::Plain => {
                Some((slider.control, slider.track))
            }
            _ => None,
        })
        .collect();
    let mut want = Vec::new();
    for (colour, primary) in [
        ("red", Primary::Red),
        ("green", Primary::Green),
        ("blue", Primary::Blue),
    ] {
        for (part, track) in [
            (
                "fade",
                Track::AgxPurity {
                    primary,
                    attenuate: true,
                },
            ),
            (
                "hue_shift",
                Track::AgxHue {
                    primary,
                    reverse: false,
                },
            ),
        ] {
            let id = format!("sigmoid_{colour}_{part}");
            let control = CONTROLS.iter().find(|c| c.id == id).unwrap();
            want.push((control.id, track));
        }
    }
    assert_eq!(tracks, want);
    let filled: Vec<&str> = page()
        .into_iter()
        .filter_map(|row| match row {
            Row::Slider(slider) if slider.track != Track::Plain && slider.fill => {
                Some(slider.control)
            }
            _ => None,
        })
        .collect();
    assert!(filled.is_empty(), "unfilled as AgX's: {filled:?}");
    let soft: Vec<Option<(f32, f32)>> = page()
        .into_iter()
        .filter_map(|row| match row {
            Row::Slider(slider) if slider.control.ends_with("_fade") => Some(slider.soft),
            _ => None,
        })
        .collect();
    assert_eq!(soft, [Some((0.0, 50.0)); 3]);
}

/// Every message Dynamic Range's definition implies, Sigmoid's among them, is in the four
/// languages' files.
#[test]
fn every_message_its_definition_implies_is_translated() {
    let known: BTreeSet<String> = apertrust_ui::i18n::message_ids().into_iter().collect();
    let missing: Vec<String> = crate::messages::of(&DEFINITION)
        .into_iter()
        .filter(|id| !known.contains(id))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

/// Dynamic Range's values with Sigmoid chosen and `set` written, every other control at
/// its default.
fn chosen_with(set: &[(&'static str, ControlValue)]) -> Controls {
    let mut values = DEFINITION.defaults();
    values.set(METHOD, sigmoid_chosen());
    for (control, value) in set {
        values.set(control, value.clone());
    }
    values
}

/// The strip draws the curve the operation renders, from Contrast, Contrast balance,
/// Output white and Output black: the curve `sigmoid`'s setup gives the kernel for the same
/// values restated as darktable's parameters, over −8 to +8 EV around middle grey,
/// encoded by sRGB's transfer function. Middle grey keeps its place, halfway across.
#[test]
fn the_strip_draws_the_curve_the_operation_renders() {
    use apertrust_color::RgbSpace;
    use apertrust_operations::sigmoid;
    let number = ControlValue::Number;
    for (contrast, balance, white, black) in [
        (1.5, 0.0, 100.0, 0.0152),
        (2.2, 0.4, 100.0, 0.0152),
        (1.22, 0.65, 92.0, 2.5),
        (0.8, -0.5, 160.0, 0.5),
    ] {
        let values = chosen_with(&[
            (CONTRAST, number(contrast)),
            (CONTRAST_BALANCE, number(balance)),
            (OUTPUT_WHITE, number(white)),
            (OUTPUT_BLACK, number(black)),
        ]);
        let strip = DynamicRange
            .grey_strip(&values)
            .expect("Sigmoid draws a strip");
        let settings = sigmoid::Settings {
            middle_grey_contrast: contrast,
            contrast_skewness: balance,
            display_white_target: white,
            display_black_target: black,
            ..sigmoid::Settings::default()
        };
        let rendered = sigmoid::prepare(&settings, &RgbSpace::LINEAR_REC2020).curve;
        for k in 0..=180 {
            let x = k as f32 / 180.0;
            let scene = sigmoid::MIDDLE_GREY * (x * 16.0 - 8.0).exp2();
            let expected = apertrust_color::srgb_transfer(rendered.eval(scene));
            assert_eq!(strip(x), expected, "{x} for {settings:?}");
        }
        let grey = apertrust_color::srgb_transfer(sigmoid::MIDDLE_GREY);
        assert!((strip(0.5) - grey).abs() < 1e-3, "{settings:?}");
    }
}

/// The strip follows the four controls the curve reads and no other; AgX's page has none.
#[test]
fn the_strip_follows_the_curve_s_controls_and_no_others() {
    let draw = |set: &[(&'static str, ControlValue)]| {
        let strip = DynamicRange.grey_strip(&chosen_with(set)).unwrap();
        (0..=36)
            .map(|k| strip(k as f32 / 36.0))
            .collect::<Vec<f32>>()
    };
    let base = draw(&[]);
    let number = ControlValue::Number;
    for (control, value) in [
        (CONTRAST, 2.2),
        (CONTRAST_BALANCE, 0.4),
        (OUTPUT_WHITE, 92.0),
        (OUTPUT_BLACK, 2.5),
    ] {
        assert_ne!(draw(&[(control, number(value))]), base, "{control}");
    }
    for (control, value) in [
        (KEEP_HUES, number(0.0)),
        ("sigmoid_red_fade", number(10.0)),
        (RESTORE, number(40.0)),
        (BRIGHT_COLOURS, ControlValue::Choice(1)),
        ("agx_contrast", number(2.0)),
    ] {
        assert_eq!(draw(&[(control, value)]), base, "{control}");
    }
    assert!(DynamicRange.grey_strip(&DEFINITION.defaults()).is_none());
}

/// Behind the strip, the histogram of what the curve reads: `sigmoid`'s readout, declared
/// after AgX's and drawn while Sigmoid is the method, which the check holds to the
/// operation's manifest, decoded on the strip's axis, half a bin in from each end.
#[test]
fn the_strip_s_histogram_is_sigmoid_s_readout_on_the_strip_s_axis() {
    use apertrust_operations::sigmoid::Sigmoid;
    use apertrust_plugin::ReadoutValue;
    let readout = DynamicRange
        .drawn_readout(&chosen_with(&[]))
        .expect("a readout");
    assert_eq!(
        (readout.id, readout.operation),
        (super::super::SIGMOID_INPUT_HISTOGRAM, SIGMOID)
    );
    assert!(DEFINITION.readouts.contains(readout));
    assert!(Sigmoid.manifest().readout(readout.id).is_some());
    let Some(ReadoutValue::Histogram(histogram)) = Sigmoid.readout(readout.id, &[3; 256]) else {
        panic!("a histogram");
    };
    assert_eq!(histogram.range, [0.5 / 256.0, 255.5 / 256.0]);
}
