// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2009-2026  darktable developers (ported from src/iop/temperature.c)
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
use apertrust_plugin::ParamValues;

use super::*;
use crate::check;
use crate::testing::{DarktablePicker, DarktableSlider};

fn operation() -> &'static dyn apertrust_plugin::Operation {
    apertrust_operations::operation(OPERATION).unwrap()
}

/// The image contexts the operation's defaults tell apart: an image that is not a raw;
/// colour raws with a white balance under the sample's matrix and another, with none,
/// and with no matrix; and a monochrome raw.
fn images() -> Vec<ImageContext> {
    let colour = crate::testing::image();
    let camera = colour.camera.clone().unwrap();
    let with = |camera: Camera| ImageContext {
        camera: Some(camera),
        ..colour.clone()
    };
    vec![
        ImageContext::full(8, 8),
        colour.clone(),
        with(Camera {
            white_balance: Some(vec![2.1, 1.0, 1.6]),
            xyz_to_camera: Some([[0.7, -0.2, -0.05], [-0.4, 1.2, 0.2], [-0.05, 0.15, 0.6]]),
            ..camera.clone()
        }),
        with(Camera {
            white_balance: None,
            ..camera.clone()
        }),
        with(Camera {
            xyz_to_camera: None,
            ..camera.clone()
        }),
        with(Camera {
            cfa: None,
            ..camera
        }),
    ]
}

fn bind(set: &[(&str, ControlValue)], image: &ImageContext) -> Vec<Setting> {
    let mut values = ToolValues::new();
    for (control, value) in set {
        values.set(control, value.clone());
    }
    let values = values.off_defaults(&WhiteBalance.defaults(image, &Base::new(OPERATIONS, image)));
    WhiteBalance.bind(&values, image, &Base::new(OPERATIONS, image))
}

/// A control's value as its parameter holds it.
fn as_param(value: &ControlValue) -> Value {
    match value {
        ControlValue::Number(value) => Value::Float(*value),
        ControlValue::Choice(index) => Value::Choice(*index),
        ControlValue::Bool(on) => Value::Bool(*on),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_definition_holds_and_its_binding_sweeps_inside_the_schema() {
    WhiteBalance.definition().check().unwrap();
    let (accepted, rejected) = check::accept(&[&WhiteBalance], OPERATIONS);
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(accepted.len(), 1);
    for image in images() {
        let problems = check::sweep(&WhiteBalance, OPERATIONS, &image);
        assert!(problems.is_empty(), "{problems:?}");
    }
}

#[test]
fn each_control_is_its_parameter_with_its_range_and_darktable_s_default() {
    let schema = operation().schema();
    for control in &CONTROLS {
        let found = schema.param(param(control.id)).unwrap();
        match (control.kind, found.kind) {
            (
                ControlKind::Number {
                    min, max, default, ..
                },
                apertrust_plugin::Kind::Float {
                    min: lowest,
                    max: highest,
                    default: its,
                },
            ) => assert_eq!(
                (min, max, default),
                (lowest, highest, its),
                "{}",
                control.id
            ),
            (
                ControlKind::Choice {
                    options, default, ..
                },
                apertrust_plugin::Kind::Choice {
                    default: its,
                    choices,
                },
            ) if control.id == "light" => {
                // The operation's but `camera`; every camera preset is the operation's
                // `camera`, its last option, after them.
                let own = PRESETS.len();
                // By position: the tool's ids are Light's labels', darktable's the
                // operation's.
                assert_eq!(
                    (&choices[..own], its),
                    (&["as_shot", "spot", "user", "d65", "unknown"][..], default)
                );
                assert_eq!(options[..own], PRESETS);
                assert_eq!(&choices[own..], ["camera"]);
                assert_eq!(options[own..], CAMERA_PRESETS);
            }
            (
                ControlKind::Choice {
                    options, default, ..
                },
                apertrust_plugin::Kind::Choice {
                    default: its,
                    choices,
                },
            ) => assert_eq!((options, default), (choices, its), "{}", control.id),
            (ControlKind::Bool { default }, apertrust_plugin::Kind::Bool { default: its }) => {
                assert_eq!(default, its, "{}", control.id)
            }
            other => panic!("{}: {other:?}", control.id),
        }
    }
}

#[test]
fn its_defaults_are_the_operation_s_on_every_photo() {
    for image in images() {
        let resolved = operation()
            .schema()
            .resolve_over(&operation().defaults(&image), &ParamValues::new())
            .unwrap();
        let defaults = WhiteBalance.defaults(&image, &Base::new(OPERATIONS, &image));
        for control in &CONTROLS {
            let default = as_param(defaults.get(control.id).unwrap());
            assert_eq!(
                resolved.get(param(control.id)),
                Some(default),
                "{}",
                control.id
            );
        }
    }
}

/// darktable's white balance sliders (`src/iop/temperature.c`, the params and
/// `gui_init`), in its parameters' units: `docs/tools/white-balance.md`'s slider
/// table.
const DARKTABLE: [DarktableSlider; 5] = [
    // `scale_k`: `dt_bauhaus_slider_new_with_range_and_feedback(…, 1901, 25000, 0,
    // 5000, 0, …)`, formatted " K", stepping by 1 mired
    // (`dt_bauhaus_slider_set_step_reciprocal(…, 1e-6f)`, darktable's master).
    DarktableSlider::new("temperature", (1901.0, 25000.0), 0).mired_steps(),
    // `scale_tint`, 0.135 to 2.326 with three digits, shown on Apertrust's page as
    // `−100·ln(tint)` (decision 131, a darktable tool with a page of its own): −84 to +200,
    // a whole number, stepping by 1.
    DarktableSlider::whole("tint", (-84.0, 200.0)),
    // `scale_r`, `scale_g`, `scale_b`, from params, `dt_bauhaus_slider_set_digits(…,
    // 3)`.
    DarktableSlider::new("red", (0.0, 8.0), 3),
    DarktableSlider::new("green", (0.0, 8.0), 3),
    DarktableSlider::new("blue", (0.0, 8.0), 3),
];

#[test]
fn its_sliders_are_darktable_s() {
    let differences =
        crate::testing::slider_differences(&WhiteBalance, &DEFINITION.defaults(), &DARKTABLE);
    assert!(differences.is_empty(), "{differences:#?}");
}

#[test]
fn at_its_defaults_it_sets_nothing() {
    for image in images() {
        assert!(bind(&[], &image).is_empty());
        let defaults = WhiteBalance.defaults(&image, &Base::new(OPERATIONS, &image));
        let written: Vec<(&str, ControlValue)> = CONTROLS
            .iter()
            .map(|control| (control.id, defaults.get(control.id).unwrap().clone()))
            .collect();
        assert!(bind(&written, &image).is_empty());
    }
}

#[test]
fn each_control_off_its_default_sets_its_parameter_alone() {
    let image = crate::testing::image();
    for (control, value) in [
        ("red", ControlValue::Number(2.5)),
        ("green", ControlValue::Number(1.1)),
        ("blue", ControlValue::Number(0.5)),
        ("light", ControlValue::Choice(USER)),
        // The sample photo has a colour matrix, so the late correction is on by default.
        ("prepare_for_colour_calibration", ControlValue::Bool(false)),
    ] {
        assert_eq!(
            bind(&[(control, value.clone())], &image),
            [Setting::new(OPERATION, param(control), as_param(&value))],
            "{control}"
        );
    }
}

#[test]
fn it_owns_every_parameter_of_the_operation() {
    let owned: Vec<&str> = OWNS.iter().map(|owned| owned.param).collect();
    for param in operation().schema().params {
        assert!(owned.contains(&param.name), "{}", param.name);
    }
    assert_eq!(owned.len(), operation().schema().params.len());
}

/// Light's label is the mode, as darktable's master's `gui_update` names it, whatever
/// the coefficients: as shot and camera reference their own, which apply the photo's own
/// coefficients, every other mode user modified. The as-shot coefficients are held to the
/// range: a camera recording a red of 9 reads as shot at its defaults, its red written
/// as 8.
#[test]
fn the_label_is_the_mode() {
    let mut image = crate::testing::image();
    image.camera.as_mut().unwrap().white_balance = Some(vec![9.0, 1.0, 1.5]);
    let defaults = WhiteBalance.defaults(&image, &Base::new(OPERATIONS, &image));
    assert_eq!(defaults.get("red"), Some(&ControlValue::Number(8.0)));
    let label = |values: &Controls| WhiteBalance.matching(SETTINGS_ROW, values, &image);
    assert_eq!(label(&defaults).as_deref(), Some("as_shot"));
    let as_shot = WhiteBalance
        .preset(SETTINGS_ROW, "as_shot", &image)
        .unwrap();
    assert_eq!(as_shot.get("red"), Some(&ControlValue::Number(8.0)));
    for (preset, coefficients, expected) in [
        (USER, defaults.number("red"), "custom"),
        (AS_SHOT, 2.5, "as_shot"),
        (D65, 2.5, "calibration_reference"),
        (USER, 2.5, "custom"),
    ] {
        let mut values = defaults.clone();
        values.set("light", ControlValue::Choice(preset));
        values.set("red", ControlValue::Number(coefficients));
        assert_eq!(label(&values).as_deref(), Some(expected), "{preset}");
    }
}

/// darktable's picker, `dt_color_picker_new_with_cst(self, DT_COLOR_PICKER_AREA, NULL,
/// IOP_CS_NONE)` (`temperature.c:2219-2220` at the commit decision 27 names): an area,
/// not denoised, the operation's input alone in no space of its own, so the mosaic,
/// writing the coefficients and `preset` (`:2043-2064`) and reading no setting; Light's ◎
/// its place, Pick an area… a second door.
#[test]
fn its_picker_is_darktable_s() {
    let darktable = [DarktablePicker {
        id: "spot",
        slider: "",
        kind: PickerKind::Area,
        denoise: false,
        output: false,
        writes: &["red", "green", "blue", "light"],
        settings: &[],
    }];
    assert_eq!(crate::testing::pickers_on_sliders(&DEFINITION), darktable);
    let picker = DEFINITION.picker("spot").unwrap();
    assert_eq!(picker.operation, OPERATION);
    assert_eq!(picker.space, Space::Operation);
    assert!(!picker.keep);
    let row = DEFINITION.preset(SETTINGS_ROW).unwrap();
    assert_eq!(row.pickers, [("picked_area", "spot")]);
    // Its place is the button at Light's end; Pick an area… in the list is a second door.
    let at_end: Vec<_> = (DEFINITION.rows())
        .filter(|row| row.pickers().next().is_some())
        .collect();
    assert!(matches!(
        at_end[..],
        [Row::Preset {
            preset: SETTINGS_ROW,
            end: [End::Picker("spot")],
            ..
        }]
    ));
}

// The pick: darktable's `color_picker_apply` (`temperature.c:2043-2064` at the commit
// decision 27 names) restated on readings made for the test.

/// A reading whose mean at the operation's input is `m`, one channel per CFA colour,
/// the fourth empty as on a three-colour mosaic.
fn reading(m: [f32; 3]) -> Reading {
    let [r, g, b] = m;
    Reading {
        input: crate::pick::Stats {
            mean: [r, g, b, 0.0],
            min: [r, g, b, f32::MAX],
            max: [r, g, b, -f32::MAX],
        },
        output: None,
        input_maximum: [1.0; 3],
        input_profile: None,
    }
}

fn pick_by(picker: &str, m: [f32; 3]) -> Option<Picked> {
    let image = crate::testing::image();
    WhiteBalance.pick(
        picker,
        &reading(m),
        &WhiteBalance.defaults(&image, &Base::new(OPERATIONS, &image)),
        &image,
        &[],
        None,
        None,
        PickKeys::default(),
    )
}

/// The coefficients the pick of `m` writes, and its `preset`.
fn picked(m: [f32; 3]) -> ([f32; 3], ControlValue) {
    let writes = pick_by("spot", m).unwrap().writes;
    (
        COEFFICIENTS.map(|control| writes.number(control)),
        writes.get("light").unwrap().clone(),
    )
}

/// darktable's arithmetic, restated: `gnormal`, then each channel's inverse over it,
/// held to 0 to 8, then green 1.
fn darktable(m: [f32; 3]) -> [f32; 3] {
    let gnormal = if m[1] > 0.001 { 1.0 / m[1] } else { 1.0 };
    let mut coefficients = m.map(|mean| {
        let inverse: f32 = if mean > 0.001 { 1.0 / mean } else { 1.0 };
        (inverse / gnormal).clamp(0.0, 8.0)
    });
    coefficients[1] = 1.0;
    coefficients
}

#[test]
fn a_pick_is_darktable_s_color_picker_apply() {
    let spot = ControlValue::Choice(SPOT);
    for m in [
        // 2, 1 and 1.333….
        [0.2, 0.4, 0.3],
        // Red below the floor: 1 over green's 1 / 0.4, so 0.4.
        [0.0005, 0.4, 0.3],
        // Green at and below the floor normalises by 1.
        [0.2, 0.001, 0.3],
        [0.2, 0.0002, 0.3],
        // A coefficient above 8 is held at 8.
        [0.01, 0.4, 0.3],
    ] {
        assert_eq!(picked(m), (darktable(m), spot.clone()), "{m:?}");
    }
    let (coefficients, _) = picked([0.2, 0.4, 0.3]);
    assert_eq!(coefficients[..2], [2.0, 1.0]);
    assert!(
        (coefficients[2] - 4.0 / 3.0).abs() < 1e-6,
        "{coefficients:?}"
    );
    assert_eq!(picked([0.0005, 0.4, 0.3]).0[0], 0.4);
    assert_eq!(picked([0.2, 0.001, 0.3]).0, [5.0, 1.0, 1.0 / 0.3]);
    assert_eq!(picked([0.01, 0.4, 0.3]).0[0], 8.0);
    // Emerald is not written, and nothing is shown.
    let all = pick_by("spot", [0.2, 0.4, 0.3]).unwrap();
    let written: Vec<&str> = all.writes.iter().map(|(control, _)| control).collect();
    assert_eq!(written, ["blue", "green", "light", "red"]);
    assert_eq!(all.shown, Shown::default());
    // Another picker's id, or an area with no red photosite, gives nothing.
    assert_eq!(pick_by("exposure", [0.2, 0.4, 0.3]), None);
    let mut empty = reading([0.0, 0.4, 0.3]);
    (empty.input.min[0], empty.input.max[0]) = (f32::MAX, -f32::MAX);
    let image = crate::testing::image();
    let values = WhiteBalance.defaults(&image, &Base::new(OPERATIONS, &image));
    let none = WhiteBalance.pick(
        "spot",
        &empty,
        &values,
        &image,
        &[],
        None,
        None,
        PickKeys::default(),
    );
    assert_eq!(none, None);
}

/// The coefficients a pick of `m` writes over the photo's defaults, `preset` with them.
fn picked_values(image: &ImageContext, m: [f32; 3]) -> Controls {
    let mut values = WhiteBalance.defaults(image, &Base::new(OPERATIONS, image));
    for (control, value) in pick_by("spot", m).unwrap().writes.iter() {
        values.set(control, value.clone());
    }
    values
}

#[test]
fn settings_reads_from_image_area_while_preset_holds_it_whatever_the_coefficients() {
    let image = crate::testing::image();
    let picked = picked_values(&image, [0.2, 0.4, 0.3]);
    assert_eq!(
        WhiteBalance
            .matching(SETTINGS_ROW, &picked, &image)
            .as_deref(),
        Some("picked_area")
    );
    // The as-shot coefficients under from image area still read from image area.
    let mut as_shot = WhiteBalance.defaults(&image, &Base::new(OPERATIONS, &image));
    as_shot.set("light", ControlValue::Choice(SPOT));
    assert_eq!(
        WhiteBalance
            .matching(SETTINGS_ROW, &as_shot, &image)
            .as_deref(),
        Some("picked_area")
    );
}

/// Redrawn, from image area becomes user modified, as darktable's master's `gui_update`
/// writes it, whatever the coefficients, the as-shot and D65 ones too; any other setting
/// is left as it is.
#[test]
fn redrawn_from_image_area_becomes_user_modified() {
    let image = crate::testing::image();
    let preset = |values: &Controls| WhiteBalance.redrawn(values, &image);
    let only = |option: u32| {
        let mut writes = Controls::new();
        writes.set("light", ControlValue::Choice(option));
        writes
    };
    assert_eq!(preset(&picked_values(&image, [0.2, 0.4, 0.3])), only(USER));
    let mut as_shot = WhiteBalance.defaults(&image, &Base::new(OPERATIONS, &image));
    as_shot.set("light", ControlValue::Choice(SPOT));
    assert_eq!(preset(&as_shot), only(USER));
    let mut daylight = as_shot.clone();
    for (control, value) in WhiteBalance
        .preset(SETTINGS_ROW, "calibration_reference", &image)
        .unwrap()
        .iter()
    {
        if control != "light" {
            daylight.set(control, value.clone());
        }
    }
    assert_eq!(preset(&daylight), only(USER));
    for setting in [AS_SHOT, USER, D65] {
        let mut values = picked_values(&image, [0.2, 0.4, 0.3]);
        values.set("light", ControlValue::Choice(setting));
        assert!(preset(&values).is_empty(), "{setting}");
    }
}

/// darktable's `mod_coeff` as master at the commit decision 27 names keeps it
/// (`temperature.c:1449-1454`, `:1821-1830`, `:1845`, `:2188-2193`): forgotten as the
/// photo opens and as the tool is reset, the defaults' four, not set; redrawn, the four
/// held where the label reads user modified or they are not set yet; a coefficient,
/// Emerald, temperature or tint moved, the four held, set; anything else leaves it. User
/// modified writes it back (`:1925-1929`), and no other option recalls.
#[test]
fn user_modified_remembers_and_writes_back_darktable_s_mod_coeff() {
    let image = crate::testing::image();
    let defaults = WhiteBalance.defaults(&image, &Base::new(OPERATIONS, &image));
    let opened = WhiteBalance.remember(Moment::Opened, &Controls::new(), &defaults, &image);
    assert_eq!(opened, four(&defaults, false));
    // Redrawn at the defaults, as shot: not set, so filled.
    let redrawn = WhiteBalance.remember(Moment::Redrawn, &opened, &defaults, &image);
    assert_eq!(redrawn, four(&defaults, true));
    // Red moved: the four, set.
    let mut moved = defaults.clone();
    moved.set("red", ControlValue::Number(2.5));
    moved.set("light", ControlValue::Choice(USER));
    for control in ["red", "green", "blue", "emerald", "temperature", "tint"] {
        let after = WhiteBalance.remember(Moment::Moved(control), &opened, &moved, &image);
        assert_eq!(after, four(&moved, true), "{control}");
    }
    for control in ["light", "finetune"] {
        let after = WhiteBalance.remember(Moment::Moved(control), &opened, &moved, &image);
        assert_eq!(after, opened, "{control}");
    }
    // Redrawn reading user modified: the four the controls hold, set or not.
    let set = four(&moved, true);
    for memory in [&opened, &redrawn] {
        assert_eq!(
            WhiteBalance.remember(Moment::Redrawn, memory, &moved, &image),
            set
        );
    }
    // Redrawn reading as shot once set, as after Undo or Redo onto it: kept.
    assert_eq!(
        WhiteBalance.remember(Moment::Redrawn, &set, &defaults, &image),
        set
    );
    // Reset: forgotten, whatever it held.
    assert_eq!(
        WhiteBalance.remember(Moment::Reset, &set, &moved, &image),
        opened
    );
    // User modified writes the four back with its setting.
    let recalled = WhiteBalance
        .recall(SETTINGS_ROW, "custom", &set, &image)
        .unwrap();
    for control in FOUR {
        assert_eq!(recalled.get(control), moved.get(control), "{control}");
    }
    assert_eq!(recalled.get("light"), Some(&ControlValue::Choice(USER)));
    // With the late correction, as as shot writes it on a photo with a colour matrix.
    assert_eq!(
        recalled.get("prepare_for_colour_calibration"),
        Some(&ControlValue::Bool(true))
    );
    assert_eq!(recalled.get(SET), None);
    for option in ["as_shot", "picked_area", "calibration_reference"] {
        assert_eq!(
            WhiteBalance.recall(SETTINGS_ROW, option, &set, &image),
            None
        );
    }
    assert_eq!(
        WhiteBalance.recall(SETTINGS_ROW, "custom", &Controls::new(), &image),
        None
    );
}

/// darktable's `gui_changed` and `_preset_tune_callback`: a coefficient writes user
/// modified alone; the setting, taking each option from coefficients no option writes,
/// writes the four coefficients Light's option writes, never itself, and Pick an area…
/// and user modified none, on every photo; on a monochrome raw Light offers nothing to
/// compare with.
#[test]
fn a_coefficient_writes_user_modified_and_the_setting_its_coefficients() {
    for image in images() {
        let mut values = WhiteBalance.defaults(&image, &Base::new(OPERATIONS, &image));
        for control in COEFFICIENTS {
            values.set(control, ControlValue::Number(2.1));
            let writes = WhiteBalance.follow(control, &values, &image);
            assert_eq!(writes.get("light"), Some(&ControlValue::Choice(USER)));
            assert_eq!(writes.iter().count(), 1);
        }
        if monochrome(&image) {
            continue;
        }
        for (setting, option) in SETTINGS.iter().enumerate() {
            values.set("light", ControlValue::Choice(setting as u32));
            let writes = WhiteBalance.follow("light", &values, &image);
            let option = WhiteBalance.preset(SETTINGS_ROW, option, &image);
            let expected = option.iter().flat_map(Controls::iter);
            assert!(
                writes
                    .iter()
                    .eq(expected.filter(|(control, _)| *control != "light")),
                "{writes:?}"
            );
        }
    }
}

/// The page's tint, `−100·ln(tint)`, and its inverse: 0 at darktable's neutral 1, a plus
/// below it, and the coordinate's range inside darktable's, its next whole number outside.
#[test]
fn the_tint_is_shown_as_minus_100_ln_of_darktable_s_ratio() {
    assert_eq!(shown_tint(1.0), 0.0);
    assert!(shown_tint(0.9) > 0.0 && shown_tint(1.1) < 0.0);
    assert!(
        (shown_tint(0.99) - 1.005).abs() < 1e-2,
        "a step of 1 is about 0.01"
    );
    let tint = &VIEWS[0].coordinates[1];
    assert_eq!(
        (tint.min, tint.max, tint.step, tint.unit),
        (-84.0, 200.0, 1.0, None)
    );
    let (low, high) = apertrust_color::white_balance::TINT_RANGE;
    for shown in [tint.min, tint.max] {
        let ratio = stored_tint(f64::from(shown));
        assert!((low..=high).contains(&ratio), "{shown}");
    }
    assert!(stored_tint(f64::from(tint.min) - 1.0) > high);
    assert!(stored_tint(f64::from(tint.max) + 1.0) < low);
}

/// The view is lossless: every tint of darktable's range, at temperatures across theirs,
/// comes back from the coefficients it gives where those lie in the sliders' 0 to 8, and
/// the coefficients are the same after the view and its inverse within a few `f32`
/// units, on every camera with a matrix: what an edit stores never moves.
/// A ratio outside darktable's range, a negative one from coefficients the model cannot
/// reach among them, shows at the range's end, never as NaN.
#[test]
fn a_tint_outside_the_range_shows_at_its_end() {
    let (low, high) = apertrust_color::white_balance::TINT_RANGE;
    assert_eq!(shown_tint(-3.43), shown_tint(low));
    assert_eq!(shown_tint(0.0), shown_tint(low));
    assert_eq!(shown_tint(5.0), shown_tint(high));
    assert!(shown_tint(-3.43).is_finite());
}

#[test]
fn the_tint_view_round_trips_every_stored_value() {
    let (low, high) = apertrust_color::white_balance::TINT_RANGE;
    for image in images().into_iter().filter(|i| matrix(i).is_some()) {
        let (mut worst, mut kept) = (0.0f64, 0);
        for t in [2000.0, 3200.0, 5003.0, 6500.0, 9000.0, 24000.0] {
            for step in 0..=100 {
                let ratio = low + (high - low) * f64::from(step) / 100.0;
                let shown = shown_tint(ratio) as f32;
                let stored = WhiteBalance
                    .unview(TEMPERATURE_TINT, &[t, shown], &image)
                    .unwrap();
                if COEFFICIENTS
                    .iter()
                    .any(|control| !(0.0..=8.0).contains(&stored.number(control)))
                {
                    continue;
                }
                kept += 1;
                let back = WhiteBalance
                    .view(TEMPERATURE_TINT, &stored, &image)
                    .unwrap();
                worst = worst.max((stored_tint(f64::from(back[1])) - ratio).abs() / ratio.max(1.0));
                // And once more: the coefficients do not move.
                let again = WhiteBalance
                    .unview(TEMPERATURE_TINT, &back, &image)
                    .unwrap();
                for control in COEFFICIENTS {
                    let (a, b) = (stored.number(control), again.number(control));
                    assert!(
                        (a - b).abs() <= 1e-4 * a.abs().max(1.0),
                        "{control}: {a} then {b} at {t} K, tint {ratio}"
                    );
                }
            }
        }
        assert!(kept > 200, "{kept} values stored of 606");
        assert!(worst <= 1e-5, "{worst}");
    }
}

/// An edit's coefficients, the as-shot ones and a user's, are the same after the view and
/// its inverse as they were, normalised to green 1.
#[test]
fn an_edit_s_stored_coefficients_are_unchanged_by_the_view_and_its_inverse() {
    for image in images().into_iter().filter(|i| matrix(i).is_some()) {
        let mut user = WhiteBalance.defaults(&image, &Base::new(OPERATIONS, &image));
        for (control, value) in COEFFICIENTS.into_iter().zip([2.4, 1.0, 1.7]) {
            user.set(control, ControlValue::Number(value));
        }
        for values in [
            WhiteBalance.defaults(&image, &Base::new(OPERATIONS, &image)),
            user,
        ] {
            let green = values.number("green");
            let coordinates = WhiteBalance
                .view(TEMPERATURE_TINT, &values, &image)
                .unwrap();
            let back = WhiteBalance
                .unview(TEMPERATURE_TINT, &coordinates, &image)
                .unwrap();
            for control in COEFFICIENTS {
                let want = values.number(control) / green;
                let got = back.number(control);
                assert!(
                    (got - want).abs() <= 1e-5 * want.abs().max(1.0),
                    "{control}: {want} became {got}"
                );
            }
        }
    }
}

/// Temperature's track is painted blue to amber and Tint's green to magenta, neither
/// filled from a value: colour is the point.
#[test]
fn temperature_and_tint_are_on_painted_tracks() {
    let tracks: Vec<_> = DEFINITION
        .rows()
        .filter_map(|row| match row {
            Row::Slider(slider) if ["temperature", "tint"].contains(&slider.control) => {
                Some((slider.control, slider.track, slider.fill))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        tracks,
        [
            ("temperature", Track::Temperature, false),
            ("tint", Track::Tint, false)
        ]
    );
}

/// Temperature's and Tint's tooltips end with the photo's as-shot value, whose words the
/// definition implies.
#[test]
fn temperature_and_tint_note_the_as_shot_value() {
    let noted: Vec<_> = DEFINITION
        .rows()
        .filter_map(|row| match row {
            Row::Slider(slider) if slider.default_noted => Some(slider.control),
            _ => None,
        })
        .collect();
    assert_eq!(noted, ["temperature", "tint"]);
    let words = crate::messages::of(&DEFINITION);
    for control in noted {
        assert!(words.contains(&crate::messages::default_note("white_balance", control)));
    }
}

/// Each camera preset's id is its name with each run of characters other than a to z and
/// 0 to 9 made one underscore, none at the ends, a kelvin preset `kelvin_` and its number
/// (`CAMERA_PRESETS`), and each is one option of `preset` after the tool's own five, in
/// the names' order.
#[test]
fn a_camera_preset_s_id_is_its_name_and_its_option_follows_settings() {
    for (name, id) in CAMERA_PRESET_NAMES.iter().zip(CAMERA_PRESETS) {
        let derived = match name.strip_suffix('k').filter(|n| n.parse::<u32>().is_ok()) {
            Some(kelvin) => format!("kelvin_{kelvin}"),
            None => name
                .split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit())
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("_"),
        };
        assert_eq!(derived, id, "{name}");
    }
    let ControlKind::Choice { options, .. } = DEFINITION.control("light").unwrap().kind else {
        panic!("preset is a choice");
    };
    assert_eq!(options[..PRESETS.len()], PRESETS);
    assert_eq!(options[PRESETS.len()..], CAMERA_PRESETS);
}

/// Prepare for Colour Calibration acts on nothing while Light is Calibration reference,
/// whose coefficients are the camera's own at D65, and on every other light it does, a
/// camera's preset and Custom included; no other control follows Light.
#[test]
fn prepare_for_colour_calibration_is_unavailable_only_in_calibration_reference() {
    let image = crate::testing::image();
    let mut values = WhiteBalance.defaults(&image, &Base::new(OPERATIONS, &image));
    let available =
        |values: &Controls, control: &str| WhiteBalance.available(control, values, &image);
    for light in 0..OPTIONS.len() as u32 {
        values.set("light", ControlValue::Choice(light));
        assert_eq!(
            available(&values, "prepare_for_colour_calibration"),
            light != D65,
            "{}",
            OPTIONS[light as usize]
        );
        for control in ["red", "green", "blue", "light", "temperature", "tint"] {
            assert!(available(&values, control), "{control} with light {light}");
        }
    }
}

/// Raw multipliers ends with Prepare for Colour Calibration, its toggle, after the three
/// multipliers, and the control is on by default on a photo with a colour matrix.
#[test]
fn raw_multipliers_ends_with_prepare_for_colour_calibration() {
    let group = DEFINITION.rows().find_map(|row| match row {
        Row::Group(group) if group.id == "raw_multipliers" => Some(group),
        _ => None,
    });
    let ids: Vec<&str> = (group.expect("Raw multipliers").rows.iter())
        .map(|row| match row {
            Row::Slider(slider) => slider.control,
            Row::Toggle { control, .. } | Row::InvertedToggle { control, .. } => *control,
            _ => "other",
        })
        .collect();
    assert_eq!(
        ids,
        ["red", "green", "blue", "prepare_for_colour_calibration"]
    );
    let defaults = WhiteBalance.defaults(
        &crate::testing::image(),
        &Base::new(OPERATIONS, &crate::testing::image()),
    );
    assert!(defaults.flag("prepare_for_colour_calibration"));
}

/// While Colour Calibration adapts from a light of its own, White Balance hands the light
/// over, as darktable 5.8's `_update_controls_lock`: Light reads From Colour Calibration
/// whatever it holds; Temperature, Tint, the coefficients and the picker can change
/// nothing, saying why, and keep their values; the camera's presets give none, while As
/// shot, Custom's memory and Calibration reference still do. Colour Calibration following
/// White Balance, or adapting from nothing, hands nothing over. Over every light and
/// Prepare for Colour Calibration on and off.
#[test]
fn colour_calibration_s_own_light_hands_the_light_over() {
    let image = crate::testing::image();
    let mut camera = image.camera.clone().unwrap();
    camera.white_balance_presets = vec![apertrust_plugin::WhiteBalancePreset {
        name: "daylight".to_owned(),
        tuning: 0,
        channels: [2.1, 1.0, 1.6, 0.0],
    }]
    .into();
    let locked = ["temperature", "tint", "red", "green", "blue", PICKER.id];
    for source in [
        CatSource::None,
        CatSource::FromWhiteBalance,
        CatSource::OwnLight,
    ] {
        let image = ImageContext {
            camera: Some(camera.clone()),
            cat_source: source,
            ..image.clone()
        };
        let handed = source == CatSource::OwnLight;
        for prepare in [false, true] {
            for light in [AS_SHOT, USER, D65] {
                let mut values = WhiteBalance.defaults(&image, &Base::new(OPERATIONS, &image));
                values.set("light", ControlValue::Choice(light));
                values.set(
                    "prepare_for_colour_calibration",
                    ControlValue::Bool(prepare),
                );
                let case = format!("{source:?}, prepare {prepare}, light {light}");
                let matching = WhiteBalance.matching(SETTINGS_ROW, &values, &image);
                assert_eq!(
                    matching.as_deref() == Some("from_colour_calibration"),
                    handed,
                    "{case}"
                );
                for id in locked {
                    assert_eq!(
                        WhiteBalance.available(id, &values, &image),
                        !handed,
                        "{id}, {case}"
                    );
                    let why = WhiteBalance.unavailable(id, &values, &image);
                    assert_eq!(why, handed.then_some("handed_over"), "{id}, {case}");
                }
                let daylight = WhiteBalance.preset(SETTINGS_ROW, "daylight", &image);
                assert_eq!(daylight.is_none(), handed, "{case}");
                for option in ["as_shot", "calibration_reference"] {
                    let given = WhiteBalance.preset(SETTINGS_ROW, option, &image);
                    assert!(given.is_some(), "{option}, {case}");
                }
                assert!(
                    WhiteBalance
                        .preset(SETTINGS_ROW, "from_colour_calibration", &image)
                        .is_none(),
                    "{case}"
                );
            }
        }
    }
}

/// The doubled state (decision 27), as darktable 5.8's `wb_applied_twice` and
/// `wb_unprepared` find it: White Balance ran with coefficients off the camera's
/// reference, neither prepared (the late correction) nor at the D65 ones. Then White
/// balance is applied twice while Colour Calibration adapts from a light of its own, and
/// not prepared while it follows White Balance outside Calibration reference; Fix runs only
/// then, and checks Prepare for Colour Calibration. Over Colour Calibration's light, its
/// own, following or none, Prepare on and off, Calibration reference or not, coefficients
/// at the D65 ones or not, and White Balance run or not.
#[test]
fn prepare_unchecked_doubles_the_white_balance_as_darktable_finds_it() {
    let d65 = [2.0, 1.0, 1.5];
    let image = crate::testing::image();
    let values = WhiteBalance.defaults(&image, &Base::new(OPERATIONS, &image));
    for source in [
        CatSource::None,
        CatSource::FromWhiteBalance,
        CatSource::OwnLight,
    ] {
        for prepare in [false, true] {
            for camera_reference in [false, true] {
                for at_d65 in [false, true] {
                    for ran in [false, true] {
                        let coefficients = if at_d65 { d65 } else { [2.4, 1.0, 1.3] };
                        let image = ImageContext {
                            cat_source: source,
                            applied_white_balance: apertrust_plugin::AppliedWhiteBalance {
                                coefficients,
                                d65: d65.map(f64::from),
                                late_correction: prepare,
                                camera_reference,
                                ran,
                            },
                            ..image.clone()
                        };
                        let off = ran && !prepare && !at_d65;
                        let twice = off && source == CatSource::OwnLight;
                        let unprepared =
                            off && source == CatSource::FromWhiteBalance && !camera_reference;
                        let case = format!(
                            "{source:?}, prepare {prepare}, reference {camera_reference}, \
                             at D65 {at_d65}, ran {ran}"
                        );
                        let warns = |id| WhiteBalance.warning(id, &values, &image);
                        assert_eq!(warns(APPLIED_TWICE), twice, "{case}");
                        assert_eq!(warns(NOT_PREPARED), unprepared, "{case}");
                        let fix = WhiteBalance.available(FIX, &values, &image);
                        assert_eq!(fix, twice || unprepared, "{case}");
                    }
                }
            }
        }
    }
    let read = crate::PublishedValues::default();
    let fixed = WhiteBalance
        .action(FIX, &values, &read, &image)
        .expect("Fix");
    let mut prepared = Controls::new();
    prepared.set("prepare_for_colour_calibration", ControlValue::Bool(true));
    assert_eq!(fixed, prepared);
}

/// Without the camera's colour matrix, Temperature and Tint can change nothing, saying
/// so, while Light, the coefficients and Prepare for Colour Calibration still can, Light
/// listing none of the camera's presets; on a monochrome raw nothing can, every row saying
/// why, Light offering no option and none listed. A photo that is not a raw has no matrix either. Over every test photo, every
/// light and whether Colour Calibration sets the light.
#[test]
fn no_colour_matrix_and_a_monochrome_sensor_say_why_their_rows_are_unavailable() {
    let ids = [
        "light",
        "red",
        "green",
        "blue",
        "prepare_for_colour_calibration",
        "temperature",
        "tint",
        PICKER.id,
    ];
    for (at, image) in images().into_iter().enumerate() {
        let camera = image.camera.as_ref();
        let mono = camera.is_some_and(|camera| camera.cfa.is_none());
        let no_matrix = camera.and_then(|camera| camera.xyz_to_camera).is_none();
        for source in [CatSource::None, CatSource::OwnLight] {
            let image = ImageContext {
                cat_source: source,
                ..image.clone()
            };
            let mut values = WhiteBalance.defaults(&image, &Base::new(OPERATIONS, &image));
            for light in [AS_SHOT, USER] {
                values.set("light", ControlValue::Choice(light));
                for id in ids {
                    let expected = if mono {
                        Some(MONOCHROME)
                    } else if source == CatSource::OwnLight
                        && (matches!(id, "temperature" | "tint" | "red" | "green" | "blue")
                            || id == PICKER.id)
                    {
                        Some(HANDED_OVER)
                    } else if no_matrix && matches!(id, "temperature" | "tint") {
                        Some(NO_MATRIX)
                    } else {
                        None
                    };
                    let case = format!("{id} on photo {at}, {source:?}, light {light}");
                    assert_eq!(
                        WhiteBalance.unavailable(id, &values, &image),
                        expected,
                        "{case}"
                    );
                    assert_eq!(
                        WhiteBalance.available(id, &values, &image),
                        expected.is_none(),
                        "{case}"
                    );
                }
                let memory = four(&values, true);
                for option in SETTINGS {
                    let applies = WhiteBalance.preset(SETTINGS_ROW, option, &image).is_some()
                        || WhiteBalance
                            .recall(SETTINGS_ROW, option, &memory, &image)
                            .is_some();
                    let offered = option != "picked_area";
                    assert_eq!(applies, offered && !mono, "{option} on photo {at}");
                }
                if mono || no_matrix {
                    assert!(
                        WhiteBalance
                            .listed(SETTINGS_ROW, &values, &image)
                            .is_empty()
                    );
                }
            }
        }
    }
}

/// A `chroma_grid` of 20,000 cells, all of their weight in the bin holding `(u, v)`.
fn chroma_grid_at(u: f32, v: f32) -> ReadoutValue {
    let bin = |x: f32| ((x + 1.0) * 32.0) as usize;
    let mut counts = vec![0; 128 * 128];
    counts[bin(v) * 128 + bin(u)] = 16 * 20_000;
    ReadoutValue::Grid(Grid {
        range: [-1.0, 3.0],
        size: [128, 128],
        counts,
        cells: 20_000,
    })
}

/// The light is estimated once per reading: asked again for the same one, as the wand's
/// readiness asks every frame, it gives the same light without estimating it again; a new
/// reading, or another matrix, is estimated anew.
#[test]
fn the_light_is_estimated_once_per_reading() {
    let image = crate::testing::image();
    let made = || ESTIMATES_MADE.get();
    let first = chroma_grid_at(0.4, 0.6);
    let readings = [(CHROMA_GRID, &first)];
    let once = estimated(&readings, &image);
    assert!(once.is_some());
    assert_eq!(made(), 1);
    assert_eq!(estimated(&readings, &image), once);
    let ready = light_from_photo_ready(
        &image,
        &[(CHROMA_GRID, Ok(&first))],
        AUTO_ADJUST_NO_NEUTRAL,
        |_| None,
    );
    assert_eq!(ready.is_ok(), once != Some(LightEstimate::NoEstimate));
    assert_eq!(made(), 1);
    let second = chroma_grid_at(0.5, 0.5);
    estimated(&[(CHROMA_GRID, &second)], &image);
    assert_eq!(made(), 2);
    let mut other = image.clone();
    let camera = other.camera.as_mut().unwrap();
    camera.xyz_to_camera = Some([[0.7, -0.2, -0.05], [-0.4, 1.2, 0.2], [-0.05, 0.15, 0.6]]);
    estimated(&[(CHROMA_GRID, &second)], &other);
    assert_eq!(made(), 3);
}

/// Its Temperature is on the person's Temperature Scale (`edit.temperature_scale`,
/// a preference and no part of the edit), and ⋯ offers the scale as Temperature Scale ▸.
#[test]
fn temperature_is_on_the_temperature_scale_and_its_menu_offers_it() {
    let on_the_scale: Vec<_> = DEFINITION
        .rows()
        .filter_map(|row| match row {
            Row::Slider(slider) if matches!(slider.curve, Curve::Temperature) => {
                Some(slider.control)
            }
            _ => None,
        })
        .collect();
    assert_eq!(on_the_scale, ["temperature"]);
    assert!(DEFINITION.has_temperature_scale());
    assert_eq!(DEFINITION.tool.menus, [TemperatureScale::MENU]);
    assert_eq!(
        TemperatureScale::MENU.entry,
        crate::MenuEntry::Submenu {
            title: "menu-temperature-scale",
            actions: &["two_part", "logarithmic", "even"],
        }
    );
}
