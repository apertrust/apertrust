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

use apertrust_plugin::{Pattern, WhiteBalancePreset};

use super::*;

fn camera(white_balance: Option<Vec<f32>>, matrix: Option<[[f32; 3]; 3]>) -> ImageContext {
    ImageContext {
        camera: Some(Camera {
            make: String::new(),
            model: String::new(),
            alias: String::new(),
            width: 12,
            height: 10,
            cfa: Some(Pattern {
                width: 2,
                height: 2,
                values: vec![0, 1, 1, 2],
            }),
            black: Pattern {
                width: 1,
                height: 1,
                values: vec![0.0],
            },
            white: 4095.0,
            white_balance,
            xyz_to_camera: matrix,
            embedded_matrix: false,
            crop: [1, 1, 10, 8],
            declared: [1, 1, 10, 8],
            exposure_bias: 0.0,
            iso: 0.0,
            linear_response_limit: 1.0,
            user_crop: None,
            lens_correction: None,
            highlight_preservation: 0.0,
            focal_length: 0.0,
            crop_factor: 0.0,
            white_balance_presets: [].into(),
            orientation: 0,
        }),
        ..ImageContext::full(10, 8)
    }
}

const MATRIX: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 2.0, 0.0], [0.0, 0.0, 0.5]];

fn resolved(image: &ImageContext) -> ParamValues {
    SCHEMA
        .resolve_over(&Temperature.defaults(image), &ParamValues::new())
        .unwrap()
}

fn rgb(values: &ParamValues) -> [f32; 3] {
    stored(values)
}

fn preset(id: &str) -> u32 {
    PRESETS.iter().position(|p| *p == id).unwrap() as u32
}

#[test]
fn defaults_are_the_as_shot_coefficients_normalised_to_green() {
    let image = camera(Some(vec![2048.0, 1024.0, 1536.0]), Some(MATRIX));
    let values = resolved(&image);
    assert_eq!(rgb(&values), [2.0, 1.0, 1.5]);
    // As shot with the late correction, for color calibration to white balance
    // (decision 27).
    assert_eq!(values.choice("preset"), AS_SHOT);
    assert!(values.flag("late_correction"));
    // Without a matrix there is no reference to return to: no late correction.
    let values = resolved(&camera(Some(vec![2048.0, 1024.0, 1536.0]), None));
    assert_eq!(rgb(&values), [2.0, 1.0, 1.5]);
    assert_eq!(values.choice("preset"), AS_SHOT);
    assert!(!values.flag("late_correction"));
}

#[test]
fn without_as_shot_coefficients_daylight_comes_from_the_matrix() {
    let values = resolved(&camera(None, Some(MATRIX)));
    // One over each row of the matrix times sRGB's D65 white, then over green's.
    let white = [0.950456, 1.0, 1.088754];
    let mul = [
        1.0 / white[0],
        1.0 / (2.0 * white[1]),
        1.0 / (0.5 * white[2]),
    ];
    let expected = [mul[0] / mul[1], 1.0, mul[2] / mul[1]];
    for (got, want) in rgb(&values).iter().zip(expected) {
        assert!((f64::from(*got) - want).abs() < 1e-5, "{got} != {want}");
    }
    // Nothing at all: darktable's last resort.
    assert_eq!(rgb(&resolved(&camera(None, None))), [2.0, 1.0, 1.5]);
}

/// darktable's `_find_coeffs` without as-shot coefficients or a matrix: the camera's
/// first preset entry, whatever its name and tuning, over green's; a matrix comes first.
#[test]
fn without_a_matrix_the_camera_s_first_preset_entry_comes_next() {
    let with_presets = |matrix| {
        let mut image = camera(None, matrix);
        let entry = |name: &str, tuning, channels| WhiteBalancePreset {
            name: name.to_owned(),
            tuning,
            channels,
        };
        image.camera.as_mut().unwrap().white_balance_presets = [
            entry("cloudy", -3, [2.5, 1.25, 2.0, 0.0]),
            entry("cloudy", 0, [1.5, 1.0, 1.25, 0.0]),
        ]
        .into();
        image
    };
    assert_eq!(rgb(&resolved(&with_presets(None))), [2.0, 1.0, 1.6]);
    assert_eq!(
        rgb(&resolved(&with_presets(Some(MATRIX)))),
        rgb(&resolved(&camera(None, Some(MATRIX))))
    );
}

#[test]
fn an_image_that_is_not_a_raw_keeps_every_coefficient_at_one() {
    let values = resolved(&ImageContext::full(10, 8));
    assert_eq!(rgb(&values), [1.0; 3]);
    assert_eq!(values.choice("preset"), AS_SHOT);
    assert!(!values.flag("late_correction"));
}

/// darktable's `legacy_params` from version 4, every preset: "as shot to reference"
/// As shot with the late correction, the camera's presets after it one lower, the
/// rest as they were without it.
#[test]
fn version_4_migrates_as_darktable_s_legacy_params() {
    for (v4, v5) in [
        (-1, (-1, false)),
        (0, (0, false)),
        (1, (1, false)),
        (2, (2, false)),
        (3, (3, false)),
        (4, (0, true)),
        (5, (4, false)),
        (12, (11, false)),
    ] {
        assert_eq!(from_version_4(v4), v5, "{v4}");
    }
    for (index, value) in DARKTABLE_PRESETS.iter().enumerate() {
        assert_eq!(PRESETS[index] == "unknown", *value == -1);
    }
    // The camera's first preset, darktable's `DT_IOP_NUM_OF_STD_TEMP_PRESETS + 1`.
    assert_eq!(
        from_version_4(6),
        (DARKTABLE_PRESETS[CAMERA as usize], false)
    );
}

/// Disabled, as White balance off plans it (decision 115), it runs no pass and leaves
/// the image as it is, but asks colorin for the late correction As shot with it asks
/// for, over the photo's as-shot coefficients, as darktable 5.6.2's disabled module
/// does for "as shot to reference". Enabled at unit coefficients, it runs its pass, as
/// any coefficients do, so it stays planned.
#[test]
fn disabled_it_runs_no_pass_and_keeps_the_late_correction() {
    let image = camera(Some(vec![2.0, 1.0, 1.5]), Some(MATRIX));
    let input = ImageDesc::new(10, 8, Format::Mosaic);
    let mut params = resolved(&image);
    params.set("enabled", Value::Bool(false));
    for (preset, late_correction, late) in [
        (AS_SHOT, true, true),
        (AS_SHOT, false, false),
        (D65, true, false),
        (CAMERA, false, false),
    ] {
        params.set("preset", Value::Choice(preset));
        params.set("late_correction", Value::Bool(late_correction));
        let prepared = Temperature.prepare(&params, &image, &input).unwrap();
        assert!(prepared.passes.is_empty() && prepared.scratch.is_empty());
        assert_eq!(prepared.output, input);
        let applied = Temperature.applied_white_balance(&params, &image).unwrap();
        assert_eq!(applied.completes_late_correction(), late);
        if late {
            assert_eq!(applied.coefficients, [2.0, 1.0, 1.5]);
        }
    }
    let mut unit = resolved(&image);
    for name in ["red", "green", "blue", "various"] {
        unit.set(name, Value::Float(1.0));
    }
    unit.set("preset", Value::Choice(preset("user")));
    let prepared = Temperature.prepare(&unit, &image, &input).unwrap();
    assert_eq!(prepared.passes.len(), 1);
}

/// Each position of the pattern gets its colour's coefficient: the stored ones for
/// user modified, the photo's own for As shot, whatever is stored.
#[test]
fn each_position_of_the_pattern_gets_its_colours_coefficient() {
    let image = camera(Some(vec![2.0, 1.0, 1.5]), Some(MATRIX));
    let input = ImageDesc {
        sensor_origin: [1, 1],
        ..ImageDesc::new(10, 8, Format::Mosaic)
    };
    let mut params = resolved(&image);
    params.set("red", Value::Float(2.5));
    for (preset, applied) in [
        (preset("user"), [2.5, 1.0, 1.5]),
        (AS_SHOT, [2.0, 1.0, 1.5]),
    ] {
        params.set("preset", Value::Choice(preset));
        let prepared = Temperature.prepare(&params, &image, &input).unwrap();
        assert_eq!(
            prepared.output,
            ImageDesc {
                maximum: applied,
                white_balance: applied,
                ..input
            }
        );
        let bytes = &prepared.passes[0].params;
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let float = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        assert_eq!([word(0), word(4), word(8), word(12)], [2, 2, 1, 1]);
        let [r, g, b] = applied;
        assert_eq!([16, 20, 24, 28].map(float), [r, g, g, b]);
        assert_eq!(bytes.len(), 16 + 4 * MAX_PATTERN);
    }
}

/// darktable's `_wb_from_params`: As shot and Camera reference apply the photo's own
/// coefficients whatever is stored, the other modes the stored ones; the late
/// correction as `late_correction` asks, never in Camera reference; coefficients with
/// no mode take As shot or Camera reference where they equal the photo's within 1e-5.
#[test]
fn what_it_applies_is_darktables_pipe_wb() {
    let image = camera(Some(vec![2.0, 1.0, 1.5]), Some(MATRIX));
    let d65 = apertrust_color::daylight_multipliers(&MATRIX);
    let daylight = d65.map(|c| c as f32);
    let as_shot = [2.0, 1.0, 1.5];
    let stored = [2.5, 1.0, 1.5];
    let mut params = resolved(&image);
    for late in [true, false] {
        params.set("late_correction", Value::Bool(late));
        for (mode, red, coefficients, reference) in [
            ("as_shot", 2.5, as_shot, false),
            ("d65", 2.5, daylight, true),
            ("spot", 2.5, stored, false),
            ("user", 2.5, stored, false),
            ("unknown", 2.5, stored, false),
            ("unknown", 2.0 + 5e-6, as_shot, false),
            ("unknown", daylight[0] - 5e-6, daylight, true),
        ] {
            params.set("preset", Value::Choice(preset(mode)));
            params.set("red", Value::Float(red));
            if mode == "unknown" && red != 2.5 {
                // Within 1e-5 of the photo's own in red, the rest equal.
                let own = if reference { daylight } else { as_shot };
                params.set("green", Value::Float(own[1]));
                params.set("blue", Value::Float(own[2]));
            } else {
                params.set("green", Value::Float(1.0));
                params.set("blue", Value::Float(1.5));
            }
            let applied = Temperature.applied_white_balance(&params, &image).unwrap();
            assert_eq!(
                applied,
                AppliedWhiteBalance {
                    coefficients,
                    d65,
                    late_correction: late && !reference,
                    camera_reference: reference,
                    ran: true,
                },
                "{mode} {red} {late}"
            );
        }
    }
    // Without a matrix the D65 coefficients are 1; without colour filters nothing is
    // applied; an image that is not a raw has no white balance of its own.
    let unmatrixed = camera(Some(vec![2.0, 1.0, 1.5]), None);
    let applied = Temperature
        .applied_white_balance(&resolved(&unmatrixed), &unmatrixed)
        .unwrap();
    assert_eq!(applied.d65, [1.0; 3]);
    let mut monochrome = image.clone();
    monochrome.camera.as_mut().unwrap().cfa = None;
    let applied = Temperature
        .applied_white_balance(&resolved(&image), &monochrome)
        .unwrap();
    assert_eq!(
        (applied.coefficients, applied.d65, applied.ran),
        ([1.0; 3], [1.0; 3], false)
    );
    assert!(!applied.completes_late_correction());
    let jpeg = ImageContext::full(10, 8);
    assert_eq!(
        Temperature.applied_white_balance(&resolved(&jpeg), &jpeg),
        None
    );
}

/// Every version 4 preset at the as-shot coefficients, migrated as darktable's
/// `legacy_params`, leaves colorin and highlight reconstruction the correction
/// darktable 5.6.2 gave, D65 over the as-shot coefficients for "as shot to reference"
/// and none for the rest: exactly where the coefficients are f32 numbers, and to the
/// f32 rounding of the coefficients otherwise, since master divides by those
/// temperature applied.
#[test]
fn version_4_at_the_as_shot_coefficients_keeps_5_6_s_late_correction() {
    for recorded in [vec![2048.0, 1024.0, 1536.0], vec![2.1, 1.0, 1.7]] {
        let image = camera(Some(recorded.clone()), Some(MATRIX));
        let exact = recorded == [2048.0, 1024.0, 1536.0];
        let then = apertrust_color::late_correction(Some(&recorded), &MATRIX);
        let mut params = resolved(&image);
        const LEGACY_D65_LATE: i32 = 4;
        // The camera's first preset, 6 at version 4, 5 at version 5.
        for v4 in (0..=LEGACY_D65_LATE).chain([6]) {
            let (v5, late) = from_version_4(v4);
            let index = DARKTABLE_PRESETS.iter().position(|p| *p == v5).unwrap();
            params.set("preset", Value::Choice(index as u32));
            params.set("late_correction", Value::Bool(late));
            let now = Temperature
                .applied_white_balance(&params, &image)
                .unwrap()
                .late_correction_ratios();
            if v4 != LEGACY_D65_LATE {
                assert_eq!(now, [1.0; 3]);
            } else if exact {
                assert_eq!(now, then);
            } else {
                for (now, then) in now.iter().zip(then) {
                    assert!((now / then - 1.0).abs() <= f32::EPSILON, "{now} {then}");
                }
            }
        }
    }
}

#[test]
fn other_inputs_and_filters_are_not_ported() {
    let image = camera(Some(vec![2.0, 1.0, 1.5]), None);
    let params = resolved(&image);
    let mosaic16 = ImageDesc::new(10, 8, Format::Mosaic16);
    assert!(Temperature.prepare(&params, &image, &mosaic16).is_err());
    let mut cmyg = image.clone();
    if let Some(camera) = cmyg.camera.as_mut() {
        camera.cfa.as_mut().unwrap().values = vec![3, 1, 1, 3];
    }
    let mosaic = ImageDesc::new(10, 8, Format::Mosaic);
    assert!(Temperature.prepare(&params, &cmyg, &mosaic).is_err());
}
