// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2010-2026  darktable developers (ported from src/iop/channelmixerrgb.c)
// Copyright (C) 2017-2023  darktable developers (ported from
// src/common/colorspaces_inline_conversions.h)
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

use apertrust_operations::{OPERATIONS, channelmixerrgb};
use apertrust_plugin::{Camera, ParamValues};

use super::*;
use crate::check;
use crate::testing::DarktableSlider;

fn operation() -> &'static dyn apertrust_plugin::Operation {
    apertrust_operations::operation(CHANNEL_MIXER).unwrap()
}

/// The image contexts the operation's defaults tell apart: an image that is not a raw;
/// colour raws with a white balance, under the sample's matrix, the Canon EOS 40D's of
/// darktable's test 0174 (darktable's matrix and the as-shot multipliers), whose light
/// darktable 5.6.2 snapped to daylight, and another, with none, and with no matrix; and a
/// monochrome raw.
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
            white_balance: Some(vec![2.115_234_4, 1.0, 1.398_437_5]),
            xyz_to_camera: Some([
                [0.6071, -0.0747, -0.0856],
                [-0.7653, 1.5365, 0.2441],
                [-0.2025, 0.2553, 0.7315],
            ]),
            ..camera.clone()
        }),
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
    let values =
        values.off_defaults(&ColourCalibration.defaults(image, &Base::new(OPERATIONS, image)));
    ColourCalibration.bind(&values, image, &Base::new(OPERATIONS, image))
}

/// Every parameter of the operation's defaults for `image`, resolved.
fn resolved(image: &ImageContext) -> ParamValues {
    operation()
        .schema()
        .resolve_over(&operation().defaults(image), &ParamValues::new())
        .unwrap()
}

/// A control's value as the parameter it sets holds it.
fn as_param(control: &str, value: &ControlValue) -> Value {
    match value {
        ControlValue::Number(value) => Value::Float(*value),
        ControlValue::Bool(on) => Value::Bool(*on),
        ControlValue::Choice(index) if control == "light" => {
            Value::Choice(ILLUMINANT_VALUES[*index as usize].to_darktable() as u32)
        }
        ControlValue::Choice(index) if control == "method" => {
            Value::Choice(ADAPTATION_VALUES[*index as usize].to_darktable() as u32)
        }
        ControlValue::Choice(index) => Value::Choice(*index),
        other => panic!("{control}: {other:?}"),
    }
}

#[test]
fn the_definition_holds_and_its_binding_sweeps_inside_the_schema() {
    ColourCalibration.definition().check().unwrap();
    // After White Balance, whose `chroma_grid` its auto adjust reads (decision 156).
    let tools: [&dyn ProcessingTool; 2] = [&white_balance::WhiteBalance, &ColourCalibration];
    let (accepted, rejected) = check::accept(&tools, OPERATIONS);
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(accepted.len(), 2);
    for image in images() {
        let problems = check::sweep(&ColourCalibration, OPERATIONS, &image);
        assert!(problems.is_empty(), "{problems:?}");
    }
}

#[test]
fn each_control_is_its_parameter_with_its_range_and_darktable_s_default() {
    let schema = operation().schema();
    let params = CAT.into_iter().chain(PARAMS);
    assert_eq!(CONTROLS.len(), CAT.len() + PARAMS.len());
    for (control, (id, param)) in CONTROLS.iter().zip(params) {
        assert_eq!(control.id, id);
        let found = schema.param(param).unwrap();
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
            ) => assert_eq!((min, max, default), (lowest, highest, its), "{id}"),
            (ControlKind::Bool { default }, apertrust_plugin::Kind::Bool { default: its }) => {
                assert_eq!(default, its, "{id}");
            }
            (
                ControlKind::Choice {
                    options, default, ..
                },
                apertrust_plugin::Kind::Choice {
                    default: its,
                    choices,
                },
            ) => {
                let default = as_param(id, &ControlValue::Choice(default));
                assert_eq!(default, Value::Choice(its), "{id}");
                // Every option is one of the operation's, each once: an illuminant and
                // an adaptation by their darktable values, in darktable's order but for
                // the adaptations, Best (CAT16) first; every other choice by its place.
                let values: Vec<u32> = (0..options.len() as u32)
                    .map(|i| match as_param(id, &ControlValue::Choice(i)) {
                        Value::Choice(value) => value,
                        other => panic!("{other:?}"),
                    })
                    .collect();
                let mut sorted = values.clone();
                sorted.sort_unstable();
                sorted.dedup();
                assert_eq!(sorted.len(), values.len(), "{id}");
                if id != "method" {
                    assert_eq!(sorted, values, "{id}");
                }
                assert!(values.iter().all(|&v| (v as usize) < choices.len()), "{id}");
                if id != "light" {
                    assert_eq!(options.len(), choices.len(), "{id}");
                }
            }
            other => panic!("{id}: {other:?}"),
        }
    }
    // The illuminants darktable's master lists: all but the detection modes.
    let listed: Vec<i32> = ILLUMINANT_VALUES.iter().map(|i| i.to_darktable()).collect();
    assert_eq!(listed, [0, 1, 2, 3, 4, 5, 6, 7, 10, 11]);
}

/// Each of Method's options is darktable's `dt_adaptation_t` value of its name, pinned
/// apart from the table that binds it: linear Bradford 0, CAT16 1, non-linear Bradford 2,
/// XYZ 3, none 4.
#[test]
fn each_method_option_is_darktable_s_adaptation() {
    let expected = [
        ("best", 1),
        ("classic", 0),
        ("original", 2),
        ("simple", 3),
        ("none", 4),
    ];
    assert_eq!(ADAPTATIONS.len(), expected.len());
    for (index, (id, value)) in expected.into_iter().enumerate() {
        assert_eq!(ADAPTATIONS[index], id);
        assert_eq!(ADAPTATION_VALUES[index].to_darktable(), value, "{id}");
    }
}

/// darktable's color calibration sliders (`src/iop/channelmixerrgb.c`, the params
/// and `gui_init`), in its parameters' units: `docs/tools/colour-calibration.md`'s
/// slider table.
const DARKTABLE: [DarktableSlider; 26] = [
    // darktable's CAT page. `temperature`, from params, `TEMP_MIN` to `TEMP_MAX`, its soft range
    // 3000 to 7000 K, no digits, stepping by 1 mired
    // (`dt_bauhaus_slider_set_step_reciprocal(…, 1e-6f)`, darktable's master).
    DarktableSlider::new("temperature", (1667.0, 25000.0), 0)
        .soft(3000.0, 7000.0)
        .mired_steps(),
    // `illum_x`, a hue: `dt_bauhaus_slider_new_with_range_and_feedback(…, 0,
    // ILLUM_X_MAX, 0, 0, 1, 0)`, formatted "°".
    DarktableSlider::new("hue", (0.0, 360.0), 1),
    // `illum_y`, a chroma: `dt_bauhaus_slider_new_with_range(…, 0, 100, 0, 0, 1)`,
    // formatted "%" with no factor, its hard maximum then raised to `ILLUM_Y_MAX`.
    DarktableSlider::new("chroma", (0.0, 300.0), 1).soft(0.0, 100.0),
    // `gamut`, from params, its soft maximum 4.
    DarktableSlider::new("gamut_compression", (0.0, 12.0), 2).soft(0.0, 4.0),
    // The area colour mapping's target, `dt_bauhaus_slider_new_with_range`:
    // `LIGHTNESS_MAX`, `HUE_MAX` and `CHROMA_MAX`.
    DarktableSlider::new("target_lightness", (0.0, 100.0), 1),
    DarktableSlider::new("target_hue", (0.0, 360.0), 1),
    DarktableSlider::new("target_chroma", (0.0, 128.0), 1),
    // The mixer's tabs, `NOTEBOOK_PAGE`'s three digits.
    weight("red_from_red"),
    weight("red_from_green"),
    weight("red_from_blue"),
    weight("green_from_red"),
    weight("green_from_green"),
    weight("green_from_blue"),
    weight("blue_from_red"),
    weight("blue_from_green"),
    weight("blue_from_blue"),
    weight("colourfulness_red").soft(-1.0, 1.0),
    weight("colourfulness_green").soft(-1.0, 1.0),
    weight("colourfulness_blue").soft(-1.0, 1.0),
    weight("brightness_red").soft(-1.0, 1.0),
    weight("brightness_green").soft(-1.0, 1.0),
    weight("brightness_blue").soft(-1.0, 1.0),
    weight("black_and_white_red").soft(0.0, 1.0),
    weight("black_and_white_green").soft(0.0, 1.0),
    weight("black_and_white_blue").soft(0.0, 1.0),
    // The colour checker's patch scale, `dt_bauhaus_slider_new_with_range`.
    DarktableSlider::new("patch_scale", (0.0, 1.0), 3),
];

/// An input channel's weight, `COLOR_MIN` to `COLOR_MAX`, shown as it is with
/// `NOTEBOOK_PAGE`'s three digits.
const fn weight(id: &'static str) -> DarktableSlider {
    DarktableSlider::new(id, (-2.0, 2.0), 3)
}

#[test]
fn its_sliders_are_darktable_s() {
    let differences =
        crate::testing::slider_differences(&ColourCalibration, &DEFINITION.defaults(), &DARKTABLE);
    assert!(differences.is_empty(), "{differences:#?}");
}

#[test]
fn its_defaults_are_the_operation_s_on_every_photo() {
    // An unedited photo renders the operation's defaults, so the tool's zero is
    // exactly what every photo runs: As shot's light and adaptation, the identity
    // mixer, every weight at 0, no normalisation, darktable's version 3.
    for image in images() {
        let resolved = resolved(&image);
        let controls = ColourCalibration.defaults(&image, &Base::new(OPERATIONS, &image));
        let params = CAT.into_iter().chain(PARAMS);
        for (control, param) in params {
            let default = as_param(control, controls.get(control).unwrap());
            assert_eq!(resolved.get(param), Some(default), "{control}");
        }
        assert_eq!(resolved.get("version"), Some(Value::Choice(2)));
    }
}

#[test]
fn as_shot_is_the_light_and_adaptation_the_operation_renders_an_unedited_photo_with() {
    for image in images() {
        let settings = channelmixerrgb::settings(&resolved(&image));
        let shot = as_shot(&image);
        // Bit for bit, the operation's own: its parameters and the light `prepare`
        // takes from them, a custom illuminant's x and y or its model's chromaticity.
        assert_eq!(
            (shot.illuminant, shot.xy, shot.temperature, shot.adaptation),
            (
                settings.illuminant,
                [settings.x, settings.y],
                settings.temperature,
                settings.adaptation
            ),
            "{:?}",
            image
                .camera
                .as_ref()
                .map(|c| (&c.white_balance, c.cfa.is_some()))
        );
        // From White Balance, the light White Balance's defaults give, which the tool
        // reads from what White Balance applied, as the session hands it, as the operation
        // does.
        let mut applied = image.clone();
        let temperature = apertrust_operations::temperature::Temperature;
        let wb = apertrust_plugin::Operation::defaults(&temperature, &image);
        if let Some(wb) =
            apertrust_plugin::Operation::applied_white_balance(&temperature, &wb, &image)
        {
            applied.applied_white_balance = wb;
        }
        let camera = channelmixerrgb::camera_white(&applied);
        let light = channelmixerrgb::illuminant_xy(&settings, camera.as_ref());
        let rendered = match shot.illuminant {
            Illuminant::FromWhiteBalance => Some(white_balance_light(&applied)),
            other => illuminants::illuminant_to_xy(
                other,
                shot.temperature,
                FLUORESCENT_DEFAULT,
                LED_DEFAULT,
                None,
            ),
        };
        assert_eq!(rendered.unwrap_or(shot.xy), light);
    }
    // On a colour raw with a white balance, the camera's own light in `x` and `y`, from
    // White Balance: on the Canon EOS 40D of darktable's test 0174 at 3927.06 K, as
    // darktable's defaults stored it there.
    for image in &images()[1..3] {
        assert_eq!(Some(as_shot(image).xy), as_shot_light(image));
    }
    let shot = as_shot(&images()[2]);
    assert_eq!(shot.illuminant, Illuminant::FromWhiteBalance);
    assert!((shot.xy[0] - 0.381_967_5).abs() < 2e-7 && (shot.xy[1] - 0.3699879).abs() < 2e-7);
    assert!((shot.temperature - 3927.0596).abs() < 0.01);
}

/// darktable's default F and LED sources, F3 and B5.
const FLUORESCENT_DEFAULT: usize = 2;
const LED_DEFAULT: usize = 4;

#[test]
fn at_its_defaults_it_sets_nothing() {
    for image in images() {
        assert!(bind(&[], &image).is_empty());
        // Every control written at its default for the photo is still nothing to set.
        let defaults = ColourCalibration.defaults(&image, &Base::new(OPERATIONS, &image));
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
    let defaults = ColourCalibration.defaults(&image, &Base::new(OPERATIONS, &image));
    let params = CAT.into_iter().chain(PARAMS);
    for (control, param) in params {
        let value = match (control, defaults.get(control).unwrap()) {
            (_, ControlValue::Number(_)) if control == "temperature" => {
                ControlValue::Number(6500.0)
            }
            (_, ControlValue::Number(_)) => ControlValue::Number(0.25),
            (_, ControlValue::Bool(on)) => ControlValue::Bool(!on),
            (_, ControlValue::Choice(index)) => ControlValue::Choice((index + 1) % 4),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            bind(&[(control, value.clone())], &image),
            [Setting::new(
                CHANNEL_MIXER,
                param,
                as_param(control, &value)
            )],
            "{control}"
        );
    }
    // As shot in camera, the last listed, is darktable's value 10.
    assert_eq!(
        bind(&[("light", ControlValue::Choice(8))], &image),
        [Setting::new(CHANNEL_MIXER, "illuminant", Value::Choice(10))]
    );
}

#[test]
fn it_owns_every_parameter_of_the_operation() {
    let schema = operation().schema();
    let owned: Vec<&str> = OWNS.iter().map(|owned| owned.param).collect();
    for param in schema.params {
        assert!(owned.contains(&param.name), "{}", param.name);
    }
    assert_eq!(owned.len(), schema.params.len());
}

/// Version 1's values are version 2's, as darktable's `legacy_params` from version 3
/// copies them: From White Balance comes after every option an older edit holds, so
/// each keeps its index, and the colour checker's frame, which no control writes, is left
/// to its default.
#[test]
fn version_1_migrates_as_darktable_s_legacy_params() {
    let control = DEFINITION.control("light").unwrap();
    let ControlKind::Choice { options, .. } = control.kind else {
        panic!("illuminant is a choice");
    };
    assert_eq!(options.last(), Some(&"from_white_balance"));
    for (index, id) in options[..options.len() - 1].iter().enumerate() {
        let mut values = ToolValues::new();
        values.set("light", control.parse(id).unwrap());
        values.set("gamut_compression", ControlValue::Number(2.0));
        let migrated = ColourCalibration.migrate(1, values.clone());
        assert_eq!(migrated, values, "{id}");
        assert_eq!(migrated.choice("light"), Some(index as u32), "{id}");
    }
    assert_eq!(DEFINITION.version, 2);
}

#[test]
fn version_1_keeps_a_moved_light_without_an_illuminant_as_custom() {
    // A temperature, hue or chroma moved at version 1's As shot stored `x` and `y` with no
    // illuminant: version 2's As shot, From White Balance, would ignore them.
    let custom = DEFINITION
        .control("light")
        .unwrap()
        .parse("custom")
        .unwrap();
    // An adaptation changed alone stored no light: version 2's As shot would force CAT16
    // over it.
    for stored in [&["x", "y", "temperature"][..], &["x"], &["y"], &["method"]] {
        let mut values = ToolValues::new();
        for &control in stored {
            let value = if control == "method" {
                ControlValue::Choice(0)
            } else {
                ControlValue::Number(0.4)
            };
            values.set(control, value);
        }
        let migrated = ColourCalibration.migrate(1, values.clone());
        let mut expected = values;
        expected.set("light", custom.clone());
        assert_eq!(migrated, expected, "{stored:?}");
    }
    // An untouched light, or one stored with its illuminant, is kept as it is, as is any
    // version 2 edit.
    let mut untouched = ToolValues::new();
    untouched.set("gamut_compression", ControlValue::Number(2.0));
    assert_eq!(ColourCalibration.migrate(1, untouched.clone()), untouched);
    let mut light = ToolValues::new();
    light.set("x", ControlValue::Number(0.4));
    assert_eq!(ColourCalibration.migrate(2, light.clone()), light);
}

#[test]
fn hue_and_chroma_are_darktable_s_lch_around_d50() {
    // D50 itself has no chroma, but for f32's rounding of its x and y, so no hue.
    let d50 = illuminants::D50_XY.map(f64::from);
    assert!(hue_chroma(d50)[1] < 1e-3);
    // darktable's warm light at 3000 K, pipe-relative: orange, a hue near 40°.
    let [hue, chroma] = hue_chroma([0.4369, 0.4041]);
    assert!(
        (20.0..60.0).contains(&hue) && chroma > 30.0,
        "{hue} {chroma}"
    );
    for hue in [0.0, 45.0, 123.4, 270.0, 359.5] {
        let back = hue_chroma(from_hue_chroma([hue, 37.5]));
        assert!((back[0] - hue).abs() < 1e-9 && (back[1] - 37.5).abs() < 1e-9);
    }
}

/// The tool's values with these controls set over its defaults on `image`.
fn values_of(set: &[(&'static str, ControlValue)], image: &ImageContext) -> Controls {
    let mut values = ColourCalibration.defaults(image, &Base::new(OPERATIONS, image));
    for (control, value) in set {
        values.set(control, value.clone());
    }
    values
}

/// The option called `option` of the choice `control`.
fn option(control: &str, option: &str) -> ControlValue {
    match DEFINITION.control(control).unwrap().kind {
        ControlKind::Choice { options, .. } => {
            ControlValue::Choice(options.iter().position(|o| *o == option).unwrap() as u32)
        }
        other => panic!("{other:?}"),
    }
}

fn cct(set: &[(&'static str, ControlValue)]) -> Readout {
    let image = ImageContext::full(8, 8);
    ColourCalibration
        .readout(CCT, &values_of(set, &image), &image, None)
        .unwrap()
}

/// darktable's `_update_approx_cct`: D65's light reads daylight near 6504 K, a
/// Planckian 5000 K black body, a Planckian 3000 K daylight, since darktable's daylight
/// below 4000 K is the Planckian and a tie goes to daylight, a light far from both loci
/// invalid, and one whose
/// temperature falls outside 1667 to 25000 K undefined, with no number; the swatch is
/// `illuminant_xy_to_RGB`'s, its largest channel 1.
#[test]
fn the_readout_is_darktable_s_cct_and_the_light_s_colour() {
    let custom = |x: f32, y: f32| {
        cct(&[
            ("light", option("light", "custom")),
            ("x", ControlValue::Number(x)),
            ("y", ControlValue::Number(y)),
        ])
    };
    let d65 = custom(0.3127, 0.3290);
    assert_eq!(d65.text, "daylight");
    assert!((d65.value.unwrap() - 6504.0).abs() < 10.0, "{d65:?}");
    let planckian = |temperature: f32| {
        cct(&[
            ("light", option("light", "black_body")),
            ("temperature", ControlValue::Number(temperature)),
        ])
    };
    let (warm, tie) = (planckian(5000.0), planckian(3000.0));
    assert_eq!(warm.text, "black_body", "{warm:?}");
    // `xy_to_CCT`'s fit, McCamy's, reads 5015 K there.
    assert!((warm.value.unwrap() - 5000.0).abs() < 20.0, "{warm:?}");
    assert_eq!(tie.text, "daylight", "{tie:?}");
    assert!((tie.value.unwrap() - 3000.0).abs() < 1.0, "{tie:?}");
    let magenta = custom(0.33, 0.25);
    assert_eq!(magenta.text, "invalid", "{magenta:?}");
    assert!(magenta.value.is_some());
    let red = custom(0.64, 0.33);
    assert_eq!((red.text, red.value), ("undefined", None), "{red:?}");
    for readout in [d65, warm, tie, magenta, red] {
        let swatch = readout.swatch.unwrap();
        assert_eq!(swatch.iter().fold(0.0_f32, |m, c| m.max(*c)), 1.0);
        assert!(swatch.iter().all(|c| *c >= 0.0));
    }
    assert_eq!(
        custom(0.3127, 0.3290).swatch,
        Some(illuminants::illuminant_xy_to_rgb([0.3127, 0.3290]))
    );
    // As shot in camera reads the camera's light at its reference, as follow does.
    let image = crate::testing::image();
    let values = values_of(&[("light", option("light", "as_shot"))], &image);
    let shot = ColourCalibration
        .readout(CCT, &values, &image, None)
        .unwrap();
    let xy = camera_light(&image).unwrap();
    assert_eq!(shot.swatch, Some(illuminants::illuminant_xy_to_rgb(xy)));
    // Another readout is none.
    let image = ImageContext::full(8, 8);
    let values = ColourCalibration.defaults(&image, &Base::new(OPERATIONS, &image));
    assert_eq!(
        ColourCalibration.readout("other", &values, &image, None),
        None
    );
}

/// The closed Picker group shows its dot while Target is not Neutral, whatever the
/// sliders hold, never for another group (decision 27).
#[test]
fn the_picker_group_is_active_while_target_is_not_neutral() {
    let target = |at: u32| [(PICKER_TARGET, ControlValue::Choice(at))];
    let active = |set: &[(&str, ControlValue)]| ColourCalibration.group_active(PICKER_GROUP, set);
    assert!(!active(&[]));
    assert!(!active(&target(0)));
    // The sliders alone mark nothing: Neutral ignores them.
    let sliders = [
        (TARGET_LIGHTNESS, ControlValue::Number(60.0)),
        (TARGET_CHROMA, ControlValue::Number(20.0)),
    ];
    assert!(!active(&sliders));
    let mut neutral = sliders.to_vec();
    neutral.extend(target(0));
    assert!(!active(&neutral));
    assert!(active(&target(1)));
    assert!(active(&target(2)));
    // An option the setting lacks is Neutral.
    assert!(!active(&target(9)));
    assert!(!ColourCalibration.group_active("calibrate_with_colour_checker", &target(1)));
}

/// The readout row's picker is ready unless Target holds Reference with no reference set,
/// the reference's L, h and c together; the reference's own picker always is (decision 27).
#[test]
fn the_picker_waits_for_a_reference_only_toward_one() {
    let target = |at: u32| (PICKER_TARGET, ControlValue::Choice(at));
    let number = |id, value| (id, ControlValue::Number(value));
    let whole = [
        number(REFERENCE_LIGHTNESS, 62.0),
        number(REFERENCE_HUE, 48.0),
        number(REFERENCE_CHROMA, 18.0),
    ];
    let ready = |picker: &str, settings: &[(&str, ControlValue)]| {
        ColourCalibration.picker_ready(picker, settings)
    };
    for picker in [PICKER.id, REFERENCE_PICKER.id] {
        assert!(ready(picker, &[]), "{picker}");
        assert!(ready(picker, &[target(0)]), "{picker}");
        assert!(ready(picker, &[target(1)]), "{picker}");
    }
    // Reference with none set: the readout row's picker waits, the reference's does not.
    assert!(!ready(PICKER.id, &[target(2)]));
    assert!(ready(REFERENCE_PICKER.id, &[target(2)]));
    // Part of one is none.
    assert!(!ready(
        PICKER.id,
        &[target(2), whole[0].clone(), whole[1].clone()]
    ));
    let mut set = whole.to_vec();
    set.push(target(2));
    assert!(ready(PICKER.id, &set));
}

/// A reading of a flat area of working RGB `rgb`.
fn flat(rgb: [f32; 3]) -> Reading {
    let mean = [rgb[0], rgb[1], rgb[2], 1.0];
    Reading {
        input: crate::pick::Stats {
            mean,
            min: mean,
            max: mean,
        },
        output: None,
        input_maximum: [1.0; 3],
        input_profile: None,
    }
}

fn picked(rgb: [f32; 3], values: &Controls, settings: &[(&str, ControlValue)]) -> Picked {
    picked_by(PICKER.id, rgb, values, settings)
}

/// `picked`, by the picker `picker`.
fn picked_by(
    picker: &str,
    rgb: [f32; 3],
    values: &Controls,
    settings: &[(&str, ControlValue)],
) -> Picked {
    ColourCalibration
        .pick(
            picker,
            &flat(rgb),
            values,
            &ImageContext::full(8, 8),
            settings,
            None,
            None,
            PickKeys::default(),
        )
        .unwrap()
}

type Mat3d = [[f64; 3]; 3];

fn wide(m: &Mat3) -> Mat3d {
    m.map(|row| row.map(f64::from))
}

fn times(m: &Mat3d, v: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|r| (0..3).map(|c| m[r][c] * v[c]).sum())
}

/// darktable's `dt_Lab_to_XYZ` in f64.
fn lab_to_xyz(lab: [f64; 3]) -> [f64; 3] {
    let f = |t: f64| {
        if t > 6.0 / 29.0 {
            t * t * t
        } else {
            (116.0 * t - 16.0) * 27.0 / 24389.0
        }
    };
    let fy = (lab[0] + 16.0) / 116.0;
    let [fx, fz] = [fy + lab[1] / 500.0, fy - lab[2] / 200.0];
    [0.9642 * f(fx), f(fy), 0.8249 * f(fz)]
}

/// darktable's mixer for the picker, in f64.
fn mixer_d(values: &Controls) -> Mat3d {
    let norm_min = f64::from(NORM_MIN);
    let row = |ids: [&str; 4]| {
        let w = [ids[0], ids[1], ids[2]].map(|c| f64::from(values.number(c)));
        let norm = if values.flag(ids[3]) {
            (w[0] + w[1] + w[2]).max(norm_min)
        } else {
            1.0
        };
        w.map(|v| v / norm)
    };
    [
        row([
            "red_from_red",
            "red_from_green",
            "red_from_blue",
            "red_balanced",
        ]),
        row([
            "green_from_red",
            "green_from_green",
            "green_from_blue",
            "green_balanced",
        ]),
        row([
            "blue_from_red",
            "blue_from_green",
            "blue_from_blue",
            "blue_balanced",
        ]),
    ]
}

/// darktable's correction (`_auto_set_illuminant`, `channelmixerrgb.c:4682-4807`)
/// restated in f64, the mixer's pseudo-inverse its inverse, since it is invertible:
/// the illuminant's x and y for the area `rgb`, the values and the target's L, C, h.
fn darktable_correction(
    rgb: [f32; 3],
    values: &Controls,
    [l, c, h]: [f64; 3],
    mixing: bool,
) -> [f64; 2] {
    let norm_min = f64::from(NORM_MIN);
    let adaptation = ADAPTATION_VALUES[values.choice("method") as usize];
    let (to_lms, to_xyz) = (
        wide(&adaptation.xyz_to_lms()),
        wide(&adaptation.lms_to_xyz()),
    );
    let unit = |v: [f64; 3]| v.map(|c| c / v[1].max(norm_min));
    let turn = std::f64::consts::TAU * (h / 360.0);
    let target = unit(lab_to_xyz([l, turn.cos() * c, turn.sin() * c]));
    let mut wanted = times(&to_lms, target);
    if mixing {
        let inverse = apertrust_color::inverse_d(&mixer_d(values));
        wanted = times(&to_lms, unit(times(&to_xyz, times(&inverse, wanted))));
    }
    let profile = wide(&WorkingProfile::linear_rec2020().rgb_to_xyz_d50);
    let input = times(&to_lms, unit(times(&profile, rgb.map(f64::from))));
    let d50 = adaptation.d50().map(f64::from);
    let cone: [f64; 3] = std::array::from_fn(|c| d50[c] * input[c] / wanted[c]);
    let [x, y, z] = times(&to_xyz, cone);
    let sum = (x + y + z).max(norm_min);
    [x / sum, y / sum]
}

/// The mixers the correction is held to darktable's on: the identity, a mix, and the
/// same mix with Normalise channels on each row.
fn mixes() -> Vec<Vec<(&'static str, ControlValue)>> {
    let mix = vec![
        ("red_from_red", ControlValue::Number(1.2)),
        ("red_from_green", ControlValue::Number(-0.1)),
        ("green_from_green", ControlValue::Number(0.9)),
        ("green_from_blue", ControlValue::Number(0.15)),
        ("blue_from_red", ControlValue::Number(0.05)),
        ("blue_from_blue", ControlValue::Number(1.1)),
    ];
    let mut normalised = mix.clone();
    for row in ["red_balanced", "green_balanced", "blue_balanced"] {
        normalised.push((row, ControlValue::Bool(true)));
    }
    vec![Vec::new(), mix, normalised]
}

/// The Picker group's settings aiming the readout row's picker at the target `[l, c, h]`
/// by Target's option `option`, the settings the other options read holding something
/// else, which the pick must leave alone.
fn aiming(option: &str, [l, c, h]: [f32; 3], mixing: bool) -> Vec<(&'static str, ControlValue)> {
    let number = |id, value: f32| (id, ControlValue::Number(value));
    let at = TARGETS.iter().position(|id| *id == option).unwrap() as u32;
    let (colour, reference) = match option {
        "neutral" => ([80.0, 30.0, 200.0], [20.0, 10.0, 100.0]),
        "colour" => ([l, c, h], [20.0, 10.0, 100.0]),
        _ => ([80.0, 30.0, 200.0], [l, c, h]),
    };
    vec![
        (PICKER_TARGET, ControlValue::Choice(at)),
        (INCLUDE_THE_MIXER, ControlValue::Bool(mixing)),
        number(TARGET_LIGHTNESS, colour[0]),
        number(TARGET_CHROMA, colour[1]),
        number(TARGET_HUE, colour[2]),
        number(REFERENCE_LIGHTNESS, reference[0]),
        number(REFERENCE_CHROMA, reference[1]),
        number(REFERENCE_HUE, reference[2]),
    ]
}

/// Correction against `_auto_set_illuminant` restated in f64, within 1e-5 in `x` and
/// `y`: three areas, each of Target's options with its target (Neutral's L 50, chroma 0,
/// Colour's sliders, the reference's L, h and c), three mixers, with Include the Mixer on
/// and off, under each adaptation; it writes the custom illuminant and its temperature,
/// and nothing to the settings.
#[test]
fn a_correction_pick_is_darktable_s_illuminant() {
    let areas = [[0.18, 0.18, 0.18], [0.3, 0.2, 0.1], [0.08, 0.12, 0.25]];
    let targets = [
        ("neutral", [50.0, 0.0, 0.0]),
        ("colour", [60.0, 20.0, 40.0]),
        ("colour", [50.0, 0.0, 0.0]),
        ("reference", [60.0, 20.0, 40.0]),
        ("reference", [35.0, 12.0, 300.0]),
    ];
    let mut worst = 0.0_f64;
    for adaptation in ADAPTING {
        for mix in mixes() {
            let mut set = mix.clone();
            set.push(("method", option("method", adaptation)));
            let values = values_of(&set, &ImageContext::full(8, 8));
            for mixing in [true, false] {
                for (chosen, target) in targets {
                    let settings = aiming(chosen, target, mixing);
                    for area in areas {
                        let picked = picked(area, &values, &settings);
                        let want =
                            darktable_correction(area, &values, target.map(f64::from), mixing);
                        let got = [picked.writes.number("x"), picked.writes.number("y")];
                        for (got, want) in got.iter().zip(want) {
                            let off = (f64::from(*got) - want).abs();
                            worst = worst.max(off);
                            assert!(
                                off < 1e-5,
                                "{adaptation} {set:?} {mixing} {chosen} {target:?} {area:?}: \
                                 {got:?} {want:?}"
                            );
                        }
                        assert_eq!(picked.writes.get("light"), Some(&option("light", "custom")));
                        let (temperature, _) = illuminants::closest_cct_model(got[0], got[1]);
                        assert_eq!(picked.writes.number("temperature"), temperature);
                        assert!(picked.shown.settings.is_empty());
                    }
                }
            }
        }
    }
    println!("correction: at most {worst:.2e} off darktable's x and y");
}

/// Toward a Reference with none set, or only part of one, the pick writes nothing: the
/// picker is not ready ([`ProcessingTool::picker_ready`]).
#[test]
fn a_pick_toward_a_missing_reference_writes_nothing() {
    let values = ColourCalibration.defaults(
        &ImageContext::full(8, 8),
        &Base::new(OPERATIONS, &ImageContext::full(8, 8)),
    );
    let reference = (PICKER_TARGET, ControlValue::Choice(2));
    let part = [
        reference.clone(),
        (REFERENCE_LIGHTNESS, ControlValue::Number(62.0)),
        (REFERENCE_HUE, ControlValue::Number(48.0)),
    ];
    for settings in [vec![reference], part.to_vec()] {
        let picked = picked([0.3, 0.2, 0.1], &values, &settings);
        assert!(picked.writes.is_empty(), "{settings:?}");
        assert!(picked.shown.settings.is_empty());
    }
}

/// A neutral area with the default target gives a custom illuminant at the area's own
/// chromaticity under the working profile, within 1e-4: not exactly, since darktable's
/// constants for D50 differ from its matrices' by up to 4.7e-4.
#[test]
fn a_neutral_target_gives_the_area_s_own_light() {
    let profile = WorkingProfile::linear_rec2020();
    let mut worst = 0.0_f32;
    for adaptation in ADAPTING {
        let set = [("method", option("method", adaptation))];
        let values = values_of(&set, &ImageContext::full(8, 8));
        for area in [[0.18, 0.18, 0.18], [0.3, 0.2, 0.1], [0.08, 0.12, 0.25]] {
            let picked = picked(area, &values, &[]);
            let [x, y, z] = apply(&profile.rgb_to_xyz_d50, area);
            let own = [x / (x + y + z), y / (x + y + z)];
            for (got, want) in [picked.writes.number("x"), picked.writes.number("y")]
                .iter()
                .zip(own)
            {
                worst = worst.max((got - want).abs());
            }
        }
    }
    println!("a neutral target: at most {worst:.2e} off the area's own x and y");
    assert!(worst < 1e-4, "{worst}");
}

/// The reference's picker writes no control and hands back the L, h and c the area renders
/// at, each held to its setting's range: under the pipeline's own illuminant, D50, the
/// area's own LCh but for darktable's constants; under another light, the correction's
/// target back, with the Mixer included or not; an area past chroma 128 held there.
#[test]
fn the_reference_picker_hands_back_the_target_the_area_renders_at() {
    let image = ImageContext::full(8, 8);
    let pipeline = values_of(&[("light", option("light", "no_correction"))], &image);
    let area = [0.3, 0.2, 0.1];
    let measure = |values: &Controls, rgb, settings: &[(&str, ControlValue)]| {
        picked_by(REFERENCE_PICKER.id, rgb, values, settings)
    };
    let own = measure(&pipeline, area, &[]);
    assert!(own.writes.is_empty());
    let numbers = |settings: &[(&str, ControlValue)]| -> Vec<f32> {
        (settings.iter())
            .map(|(_, value)| match value {
                ControlValue::Number(n) => *n,
                other => panic!("{other:?}"),
            })
            .collect()
    };
    let ids: Vec<&str> = own.shown.settings.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, [REFERENCE_LIGHTNESS, REFERENCE_HUE, REFERENCE_CHROMA]);
    // The area's own L, C and h, h in degrees from 0 to 360, the setting's L, h and c; a
    // blue area's hue is a negative angle, taken from a whole turn.
    for area in [area, [0.05, 0.1, 0.4]] {
        let xyz = apply(&WorkingProfile::linear_rec2020().rgb_to_xyz_d50, area);
        let lab = xyz_to_lab_d50(xyz);
        let hue = lab[2].atan2(lab[1]).to_degrees().rem_euclid(360.0);
        let lch = [lab[0], lab[1].hypot(lab[2]), hue];
        let got = numbers(&measure(&pipeline, area, &[]).shown.settings);
        for (got, want) in got.iter().zip([lch[0], lch[2], lch[1]]) {
            assert!((got - want).abs() < 0.1, "{got:?} {lch:?}");
        }
    }
    // The correction's light, then measured with it: the target back, the Mixer included
    // or not.
    for mixing in [true, false] {
        for target in [[60.0, 20.0, 40.0], [45.0, 8.0, 250.0]] {
            let settings = aiming("colour", target, mixing);
            let corrected = picked_at_lightness(target[0], &pipeline, &settings);
            let mut set = Vec::new();
            for (control, value) in corrected.0.writes.iter() {
                set.push((control, value.clone()));
            }
            let lit = values_of(&set, &image);
            let measured = measure(&lit, corrected.1, &settings);
            let got = numbers(&measured.shown.settings);
            for (got, want) in got.iter().zip([target[0], target[2], target[1]]) {
                assert!(
                    (got - want).abs() < 0.05,
                    "{mixing} {target:?}: {:?}",
                    measured.shown.settings
                );
            }
        }
    }
    // Past chroma 128, held there, as darktable's slider holds it.
    let vivid = measure(&pipeline, [1.0, 0.0, 0.0], &[]);
    assert_eq!(
        vivid.shown.settings[2],
        (REFERENCE_CHROMA, ControlValue::Number(128.0))
    );
    // The readout row's picker hands none back.
    assert!(picked(area, &pipeline, &[]).shown.settings.is_empty());
}

/// A correction pick toward `settings` of a colourful area of the target's lightness,
/// and that area.
fn picked_at_lightness(
    lightness: f32,
    values: &Controls,
    settings: &[(&str, ControlValue)],
) -> (Picked, [f32; 3]) {
    let profile = WorkingProfile::linear_rec2020();
    let y = lab_to_xyz_d50([lightness, 0.0, 0.0])[1];
    let base = [0.3, 0.2, 0.1];
    let scale = y / apply(&profile.rgb_to_xyz_d50, base)[1];
    let area = base.map(|c| c * scale);
    (picked(area, values, settings), area)
}

/// A picker the tool lacks picks nothing.
#[test]
fn a_picker_the_tool_lacks_picks_nothing() {
    let image = ImageContext::full(8, 8);
    let values = ColourCalibration.defaults(&image, &Base::new(OPERATIONS, &image));
    let area = [0.3, 0.2, 0.1];
    let none = ColourCalibration.pick(
        "spot",
        &flat(area),
        &values,
        &image,
        &[],
        None,
        None,
        PickKeys::default(),
    );
    assert_eq!(none, None);
}

#[test]
fn the_view_reaches_darktable_s_chroma_of_300_inside_x_and_y_s_ranges() {
    // Decision 27: every hue at chroma 300 reaches x −0.050 to 1.096 and y 0.112 to
    // 1.879, inside the controls' ranges.
    let (mut x, mut y) = ((f64::MAX, f64::MIN), (f64::MAX, f64::MIN));
    for i in 0..3600 {
        for chroma in [100.0, 200.0, 300.0] {
            let [a, b] = from_hue_chroma([f64::from(i) / 10.0, chroma]);
            (x, y) = ((x.0.min(a), x.1.max(a)), (y.0.min(b), y.1.max(b)));
        }
    }
    let rounded = |(low, high): (f64, f64)| [(low * 1e3).round(), (high * 1e3).round()];
    assert_eq!(rounded(x), [-50.0, 1096.0]);
    assert_eq!(rounded(y), [112.0, 1879.0]);
    let range = |id: &str| match DEFINITION.control(id).unwrap().kind {
        ControlKind::Number { min, max, .. } => (f64::from(min), f64::from(max)),
        other => panic!("{other:?}"),
    };
    assert!(range("x").0 < x.0 && x.1 < range("x").1);
    assert!(range("y").0 < y.0 && y.1 < range("y").1);
}

/// The doubled state's warning under Light (decision 27): White Balance applied twice
/// exactly where White Balance says so, while this tool adapts from a light of its own and
/// White Balance is not prepared; never "not prepared", which is White Balance's alone.
/// Over the light's source and Prepare for Colour Calibration on and off.
#[test]
fn white_balance_applied_twice_shows_where_white_balance_shows_it() {
    let image = crate::testing::image();
    let values = ColourCalibration.defaults(&image, &Base::new(OPERATIONS, &image));
    for source in [
        apertrust_plugin::CatSource::None,
        apertrust_plugin::CatSource::FromWhiteBalance,
        apertrust_plugin::CatSource::OwnLight,
    ] {
        for prepare in [false, true] {
            let image = ImageContext {
                cat_source: source,
                applied_white_balance: AppliedWhiteBalance {
                    coefficients: [2.4, 1.0, 1.3],
                    d65: [2.0, 1.0, 1.5],
                    late_correction: prepare,
                    camera_reference: false,
                    ran: true,
                },
                ..image.clone()
            };
            let twice = source == apertrust_plugin::CatSource::OwnLight && !prepare;
            let warns = |id| ColourCalibration.warning(id, &values, &image);
            assert_eq!(
                warns(white_balance::APPLIED_TWICE),
                twice,
                "{source:?}, {prepare}"
            );
            assert!(!warns(white_balance::NOT_PREPARED), "{source:?}, {prepare}");
        }
    }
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
