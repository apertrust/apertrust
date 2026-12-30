// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2009-2026  darktable developers (ported from src/iop/exposure.c)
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
use apertrust_plugin::Camera;

use super::*;
use crate::check;
use crate::pick::Patch;
use crate::testing::{DarktablePicker, DarktableSlider};
use crate::transfer::{self, increasing};

/// A colour raw's context, with this exposure bias.
fn raw(exposure_bias: f32) -> ImageContext {
    ImageContext {
        camera: Some(Camera {
            exposure_bias,
            ..crate::testing::image().camera.unwrap()
        }),
        ..crate::testing::image()
    }
}

/// Whether `control` can change anything on `image`, every control at its default
/// for it, as the session asks of an untouched photo; and the same with other values,
/// since Exposure's availability reads the photo alone.
fn available(control: &str, image: &ImageContext) -> bool {
    let defaults = Exposure.defaults(image, &Base::new(OPERATIONS, image));
    let answer = Exposure.available(control, &defaults, image);
    let mut moved = defaults;
    moved.set("undo_exposure_compensation", ControlValue::Bool(false));
    moved.set("exposure", ControlValue::Number(2.0));
    assert_eq!(
        Exposure.available(control, &moved, image),
        answer,
        "{control}"
    );
    answer
}

/// What the binding sets for these values, as a session binds them.
fn bind(set: &[(&str, ControlValue)], image: &ImageContext) -> Vec<Setting> {
    let mut values = ToolValues::new();
    for (control, value) in set {
        values.set(control, value.clone());
    }
    let values = values.off_defaults(&Exposure.defaults(image, &Base::new(OPERATIONS, image)));
    Exposure.bind(&values, image, &Base::new(OPERATIONS, image))
}

fn number(value: f32) -> ControlValue {
    ControlValue::Number(value)
}

#[test]
fn the_definition_holds_and_its_binding_sweeps_inside_the_schema() {
    Exposure.definition().check().unwrap();
    let (accepted, rejected) = check::accept(&[&Exposure], OPERATIONS);
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(accepted.len(), 1);
    for image in [
        raw(0.0),
        raw(-0.67),
        raw(-8.0),
        raw(5.0),
        preserving(-0.67, 0.5),
        preserving(0.0, 6.0),
        ImageContext::full(8, 8),
    ] {
        let problems = check::sweep(&Exposure, OPERATIONS, &image);
        assert!(problems.is_empty(), "{problems:?}");
    }
}

#[test]
fn it_owns_every_parameter_of_the_exposure_operation_and_no_other() {
    // Contrast and its pivot left for Colour Balance (decision 2).
    for control in ["contrast", "pivot"] {
        assert!(
            Exposure.definition().control(control).is_none(),
            "{control}"
        );
    }
    let schema = apertrust_operations::operation(EXPOSURE).unwrap().schema();
    let owned: Vec<&str> = Exposure.owns().iter().map(|owned| owned.param).collect();
    let params: Vec<&str> = schema.params.iter().map(|param| param.name).collect();
    assert_eq!(owned, params);
    assert!(
        Exposure
            .owns()
            .iter()
            .all(|owned| owned.operation == EXPOSURE)
    );
}

/// The controls each row shows, in the page's order, rows inside modes and groups
/// included.
fn page() -> Vec<&'static str> {
    DEFINITION
        .rows()
        .flat_map(|row| row.controls().iter().copied())
        .collect()
}

/// The board's page (decision 88), on one untitled tab: Mode; in manual mode Exposure,
/// Picker target with Lightness under it while Lightness is chosen, and the camera's
/// rows; in automatic mode its rows; then Black level correction.
#[test]
fn its_page_is_the_board_s_with_darktable_s_camera_rows_first() {
    assert_eq!(DEFINITION.tool.tabs.len(), 1);
    assert_eq!(DEFINITION.tool.tabs[0].id, None);
    assert_eq!(
        page(),
        [
            "mode",
            "undo_exposure_compensation",
            "undo_highlight_protection",
            "exposure",
            "meter_at",
            "place_at",
            "black_level_correction",
        ]
    );
    // Every control has a row; the controls keep darktable's order.
    let mut controls: Vec<&str> = DEFINITION.controls.iter().map(|c| c.id).collect();
    let mut shown = page();
    controls.sort_unstable();
    shown.sort_unstable();
    assert_eq!(controls, shown);
    // The camera's rows first, as darktable's stack has them, the pick's warnings under
    // Exposure; the picker's settings, which no edit stores, in the Picker group last, closed
    // at first; no area exposure mapping or area mode.
    let manual: Vec<String> = DEFINITION
        .rows()
        .filter_map(|row| match row {
            Row::When {
                is: ["manual"],
                rows,
                ..
            } => Some(*rows),
            _ => None,
        })
        .flatten()
        .filter(|row| !matches!(row, Row::Group(_)))
        .map(|row| match row {
            Row::Setting(setting) => format!("setting {}", setting.id),
            Row::WhenSetting {
                setting, is, rows, ..
            } => format!("{setting} is {is:?}: {} rows", rows.len()),
            Row::PickWarnings { picker } => format!("pick warnings of {picker}"),
            row => row.controls().join(" "),
        })
        .collect();
    assert_eq!(
        manual,
        [
            "undo_exposure_compensation",
            "undo_highlight_protection",
            "exposure",
            "pick warnings of exposure",
        ]
    );
    let last = DEFINITION.tool.tabs[0].rows.last();
    let Some(Row::When {
        is: ["manual"],
        rows: [Row::Group(group)],
        ..
    }) = last
    else {
        panic!("the manual page ends with the Picker group, got {last:?}");
    };
    assert_eq!((group.id, group.kind), ("picker", GroupKind::Collapsible));
    let held: Vec<String> = group
        .rows
        .iter()
        .map(|row| match row {
            Row::Setting(setting) => format!("setting {}", setting.id),
            Row::WhenSetting {
                setting, is, rows, ..
            } => format!("{setting} is {is:?}: {} rows", rows.len()),
            row => format!("{row:?}"),
        })
        .collect();
    assert_eq!(
        held,
        [
            "setting picker_target",
            "picker_target is [\"lightness\"]: 1 rows",
            "picker_target is [\"reference\"]: 1 rows",
        ]
    );
    let settings: Vec<&str> = DEFINITION
        .rows()
        .filter_map(|row| match row {
            Row::Setting(setting) => Some(setting.id),
            _ => None,
        })
        .collect();
    assert_eq!(settings, ["picker_target", "lightness"]);
    // Lightness on darktable's ramp of greys.
    let lightness = DEFINITION.rows().find_map(|row| match row {
        Row::Setting(setting) if setting.id == "lightness" => Some(setting.track),
        _ => None,
    });
    assert_eq!(lightness, Some(Track::Lightness));
    // The reference row under Reference, its picker the reference's.
    let reference = DEFINITION.rows().find_map(|row| match row {
        Row::Reference {
            picker,
            values,
            photo,
        } => Some((*picker, *values, *photo)),
        _ => None,
    });
    assert_eq!(
        reference,
        Some(("reference", &["reference_lightness"][..], "reference_photo"))
    );
}

/// The closed Picker group shows its dot while Target is not Middle grey, whatever
/// Lightness holds, never for another group (decision 88).
#[test]
fn the_picker_group_is_active_while_target_is_not_middle_grey() {
    let target = |at: u32| [(PICKER_TARGET, ControlValue::Choice(at))];
    let active = |set: &[(&str, ControlValue)]| Exposure.group_active(PICKER_GROUP_ID, set);
    assert!(!active(&[]));
    assert!(!active(&target(0)));
    // Lightness alone marks nothing: Middle grey ignores it.
    assert!(!active(&[("lightness", ControlValue::Number(92.0))]));
    assert!(active(&target(1)));
    assert!(active(&target(2)));
    // An option the setting lacks is Middle grey.
    assert!(!active(&target(9)));
    assert!(!Exposure.group_active("other", &target(1)));
}

/// Picker target's options, the board's, `PickerTarget`'s, Middle grey the default,
/// each one to be chosen.
#[test]
fn picker_target_lists_middle_grey_lightness_and_reference() {
    let Some(ControlKind::Choice {
        options,
        default,
        unported,
    }) = DEFINITION.rows().find_map(|row| match row {
        Row::Setting(setting) if setting.id == "picker_target" => Some(setting.kind),
        _ => None,
    })
    else {
        panic!("no Picker target")
    };
    assert_eq!(options, ["middle_grey", "lightness", "reference"]);
    let ids: Vec<&str> = PickerTarget::OPTIONS.iter().map(|(_, id)| *id).collect();
    assert_eq!(ids, options);
    assert_eq!(
        PickerTarget::OPTIONS[default as usize].0,
        PickerTarget::default()
    );
    assert_eq!(PickerTarget::default(), PickerTarget::MiddleGrey);
    assert!(unported.is_empty());
    assert_eq!(
        DEFINITION.choice_setting("picker_target"),
        Some(&TARGETS[..])
    );
    assert_eq!(PICKER.words_by, Some("picker_target"));
}

/// Automatic mode's page as redesigned (decision 88): Mode a Manual | Automatic switch,
/// no Auto beside it, its auto adjust its picker's (decision 143), and automatic's rows
/// Percentile, Target level and the computed exposure, then Black level correction with
/// darktable's four decimals.
#[test]
fn its_mode_is_a_switch_and_it_has_no_auto() {
    assert!(matches!(
        DEFINITION.auto_adjust,
        Some(AutoAdjust::Pick(picker)) if picker.id == PICKER.id
    ));
    let mode = DEFINITION
        .rows()
        .find(|row| row.controls() == ["mode"])
        .unwrap();
    assert!(matches!(
        mode,
        Row::Choice {
            style: ChoiceStyle::Segmented,
            ..
        }
    ));
    let automatic: Vec<&str> = DEFINITION
        .rows()
        .filter_map(|row| match row {
            Row::When {
                is: ["automatic"],
                rows,
                ..
            } => Some(*rows),
            _ => None,
        })
        .flatten()
        .flat_map(|row| match row {
            Row::Computed(computed) => vec![computed.id],
            row => row.controls().to_vec(),
        })
        .collect();
    assert_eq!(automatic, ["meter_at", "place_at", COMPUTED_EXPOSURE]);
    let black = DEFINITION
        .rows()
        .find_map(|row| match row {
            Row::Slider(slider) if slider.control == "black_level_correction" => {
                Some(slider.decimals)
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(black, 4);
}

#[test]
fn at_its_defaults_it_sets_nothing() {
    let image = raw(-0.67);
    assert!(
        Exposure
            .bind(&ToolValues::new(), &image, &Base::new(OPERATIONS, &image))
            .is_empty()
    );
    // Every control written at its default is still nothing to set.
    let defaults = [
        ("mode", ControlValue::Choice(0)),
        ("undo_exposure_compensation", ControlValue::Bool(true)),
        ("undo_highlight_protection", ControlValue::Bool(true)),
        ("exposure", number(0.7)),
        ("meter_at", number(50.0)),
        ("place_at", number(-4.0)),
        ("black_level_correction", number(0.0)),
    ];
    assert!(bind(&defaults, &image).is_empty());
    // And each is the operation's default for a colour raw.
    let base = Base::new(OPERATIONS, &image);
    assert_eq!(base.get(EXPOSURE, "mode"), Some(Value::Choice(0)));
    assert!(base.flag(EXPOSURE, "compensate_hilite_pres"));
    assert_eq!(base.float(EXPOSURE, "deflicker_percentile"), 50.0);
    assert_eq!(base.float(EXPOSURE, "deflicker_target_level"), -4.0);
}

#[test]
fn compensate_camera_exposure_is_off_by_default_only_for_an_image_that_is_not_a_raw() {
    let flag = |image: &ImageContext| {
        Exposure
            .defaults(image, &Base::new(OPERATIONS, image))
            .flag("undo_exposure_compensation")
    };
    assert!(flag(&raw(0.0)));
    assert!(!flag(&ImageContext::full(8, 8)));
    assert!(!available("undo_exposure_compensation", &raw(0.0)));
    assert!(available("undo_exposure_compensation", &raw(-0.67)));
    assert!(available("exposure", &raw(0.0)));
    assert!(available("black_level_correction", &raw(0.0)));
}

/// Both pickers' rows are manual mode's alone, so neither picker is offered in automatic
/// mode; the other controls stay available there, as the automatic page shows them.
#[test]
fn its_pickers_are_offered_in_manual_mode_alone() {
    let image = raw(-0.67);
    let manual = Exposure.defaults(&image, &Base::new(OPERATIONS, &image));
    let mut automatic = manual.clone();
    automatic.set("mode", ControlValue::Choice(AUTOMATIC));
    let ids = DEFINITION.pickers.iter().map(|picker| picker.id);
    assert_eq!(ids.clone().collect::<Vec<_>>(), ["exposure", "reference"]);
    for id in ids {
        assert!(Exposure.available(id, &manual, &image), "{id} in manual");
        assert!(
            !Exposure.available(id, &automatic, &image),
            "{id} in automatic"
        );
    }
    for id in ["mode", "meter_at", "place_at", "black_level_correction"] {
        assert!(Exposure.available(id, &automatic, &image), "{id}");
    }
}

/// Its effective exposure in manual mode is darktable's `_total_adjustment_ev` restated in
/// f64: the exposure, less the camera's bias, within ±5 EV, where Undo exposure
/// compensation is on, plus the held-back exposure, above 0 and within −1 to +4 EV, where
/// Undo highlight protection is; on Exposure's values shown, its defaults included,
/// whatever computed value comes with them.
#[test]
fn in_manual_mode_it_publishes_darktable_s_effective_exposure() {
    assert_eq!(Exposure.definition().publishes, [EFFECTIVE_EXPOSURE]);
    let computed = [(COMPUTED_EXPOSURE, 3.5)];
    for bias in [0.0, -0.67, 1.3] {
        for held in [0.0, 1.0] {
            let image = preserving(bias, held);
            for camera in [false, true] {
                for highlights in [false, true] {
                    for reported in [&[][..], &computed[..]] {
                        let mut values = Exposure.defaults(&image, &Base::new(OPERATIONS, &image));
                        values.set("undo_exposure_compensation", ControlValue::Bool(camera));
                        values.set("undo_highlight_protection", ControlValue::Bool(highlights));
                        values.set("exposure", number(0.45));
                        let mut expected = 0.45f64;
                        if camera {
                            expected -= f64::from(bias).clamp(-5.0, 5.0);
                        }
                        if highlights && held > 0.0 {
                            expected += f64::from(held).clamp(-1.0, 4.0);
                        }
                        let published =
                            Exposure.publish(EFFECTIVE_EXPOSURE, reported, &values, &image);
                        let published = f64::from(published.unwrap());
                        assert!(
                            (published - expected).abs() < 1e-6,
                            "{bias} {held} {camera} {highlights}: {published} {expected}"
                        );
                    }
                }
            }
        }
    }
    // The defaults on a raw: 0.7 EV, the bias compensated.
    let image = raw(-0.67);
    let defaults = Exposure.defaults(&image, &Base::new(OPERATIONS, &image));
    let published = Exposure
        .publish(EFFECTIVE_EXPOSURE, &[], &defaults, &image)
        .unwrap();
    assert!((f64::from(published) - (0.7 + 0.67)).abs() < 1e-6);
    assert_eq!(Exposure.publish("other", &[], &defaults, &image), None);
}

/// In automatic mode it publishes the exposure automatic mode computed, as darktable
/// 5.8.0's proxy does (commit fbb22cc0c8), whatever Exposure and the camera's rows hold:
/// 0 until the session reports one, that one once it does. On an image that is not a raw,
/// where an edit holding automatic renders as manual mode, manual mode's.
#[test]
fn in_automatic_mode_it_publishes_the_exposure_it_computed() {
    let image = preserving(-0.67, 1.0);
    let other = [("other", 2.0)];
    let cases: [(&[(&str, f32)], f32); 4] = [
        (&[], 0.0),
        (&other, 0.0),
        (&[(COMPUTED_EXPOSURE, 1.25)], 1.25),
        (&[(COMPUTED_EXPOSURE, -2.5)], -2.5),
    ];
    for (computed, expected) in cases {
        for (camera, highlights) in [(false, false), (true, true)] {
            let mut values = values(&image, &[("mode", ControlValue::Choice(AUTOMATIC))]);
            values.set("undo_exposure_compensation", ControlValue::Bool(camera));
            values.set("undo_highlight_protection", ControlValue::Bool(highlights));
            values.set("exposure", number(0.45));
            let published = Exposure.publish(EFFECTIVE_EXPOSURE, computed, &values, &image);
            assert_eq!(published, Some(expected), "{computed:?} {camera}");
        }
    }
    let image = ImageContext::full(8, 8);
    let mut values = values(&image, &[("mode", ControlValue::Choice(AUTOMATIC))]);
    values.set("exposure", number(0.45));
    let published = Exposure.publish(EFFECTIVE_EXPOSURE, &[], &values, &image);
    assert_eq!(published, Some(0.45));
}

/// A colour raw whose highlight-preserving mode held back `held` EV, with this bias.
fn preserving(exposure_bias: f32, held: f32) -> ImageContext {
    let mut image = raw(exposure_bias);
    image.camera.as_mut().unwrap().highlight_preservation = held;
    image
}

#[test]
fn highlight_preservation_mode_gives_back_what_the_camera_held_back() {
    // On on every photo, as darktable's first instance; it can act only where the
    // camera held exposure back, as darktable shows it only there.
    for image in [raw(0.0), preserving(0.0, 0.5), ImageContext::full(8, 8)] {
        assert!(
            Exposure
                .defaults(&image, &Base::new(OPERATIONS, &image))
                .flag("undo_highlight_protection")
        );
    }
    assert!(!available("undo_highlight_protection", &raw(-0.67)));
    assert!(!available(
        "undo_highlight_protection",
        &preserving(0.0, -0.5)
    ));
    assert!(!available(
        "undo_highlight_protection",
        &ImageContext::full(8, 8)
    ));
    assert!(available(
        "undo_highlight_protection",
        &preserving(0.0, 0.33)
    ));
    // Written only where set, as the operation's parameter.
    let image = preserving(-0.67, 0.5);
    assert_eq!(
        bind(
            &[("undo_highlight_protection", ControlValue::Bool(false))],
            &image
        ),
        [Setting::new(
            EXPOSURE,
            "compensate_hilite_pres",
            Value::Bool(false)
        )]
    );
    // What it gives back is the operation's, within −1 to +4 EV.
    let effective = |set: &[(&str, ControlValue)], image: &ImageContext| {
        let base = Base::new(OPERATIONS, image);
        let mut params = base.params(EXPOSURE).unwrap().clone();
        for setting in bind(set, image) {
            params.set(setting.param, setting.value.clone());
        }
        apertrust_operations::exposure::effective_exposure(&params, image)
    };
    for held in [-0.5, 0.0, 0.33, 0.5, 2.0, 6.0] {
        let image = preserving(-0.67, held);
        assert_eq!(
            highlight_bias(&image),
            apertrust_operations::exposure::highlight_bias(&image)
        );
        for (camera, highlights) in [(true, true), (true, false), (false, true)] {
            let set = [
                ("undo_exposure_compensation", ControlValue::Bool(camera)),
                ("undo_highlight_protection", ControlValue::Bool(highlights)),
            ];
            let expected = 0.7 - taken_off(&image, camera, highlights);
            assert!((effective(&set, &image) - expected).abs() < 1e-6);
        }
    }
    assert_eq!(highlight_bias(&preserving(0.0, 6.0)), 4.0);
}

/// The label's value as English writes it.
fn label(control: &str, image: &ImageContext) -> Option<String> {
    let number = |value: f64, decimals: usize, signed: bool| {
        let digits = format!("{:.decimals$}", value.abs());
        match (value < 0.0, signed) {
            (true, _) => format!("−{digits}"),
            (false, true) => format!("+{digits}"),
            (false, false) => digits,
        }
    };
    let value = Exposure.label_value(control, image)?;
    assert_eq!(value.unit, Unit::Ev, "{control}");
    Some(value.write(number))
}

#[test]
fn compensate_camera_exposure_shows_only_with_a_bias_and_says_it_in_thirds() {
    let shown = |image: &ImageContext| Exposure.visible("undo_exposure_compensation", image);
    assert!(!shown(&raw(0.0)));
    assert!(!shown(&ImageContext::full(8, 8)));
    for (bias, written) in [(-2.0 / 3.0, "−⅔"), (-0.67, "−⅔"), (4.0 / 3.0, "+1⅓")] {
        let image = raw(bias);
        assert!(shown(&image), "{bias}");
        assert_eq!(
            label("undo_exposure_compensation", &image).as_deref(),
            Some(written)
        );
        // The value the operation takes off.
        let value = Exposure
            .label_value("undo_exposure_compensation", &image)
            .unwrap();
        assert_eq!(value.value, camera_bias(&image));
    }
    // Beyond what darktable trusts, the bias it takes off.
    assert_eq!(
        label("undo_exposure_compensation", &raw(-8.0)).as_deref(),
        Some("−5")
    );
}

#[test]
fn highlight_preservation_mode_shows_only_where_the_camera_held_back_and_says_how_much() {
    let shown = |image: &ImageContext| Exposure.visible("undo_highlight_protection", image);
    for image in [
        raw(-0.67),
        preserving(0.0, 0.0),
        preserving(0.0, -0.5),
        ImageContext::full(8, 8),
    ] {
        assert!(!shown(&image));
    }
    for (held, written) in [(0.5, "+0.5"), (1.0, "+1.0"), (2.0, "+2.0"), (6.0, "+4.0")] {
        let image = preserving(-0.67, held);
        assert!(shown(&image), "{held}");
        assert_eq!(
            label("undo_highlight_protection", &image).as_deref(),
            Some(written)
        );
    }
    // In manual mode only, as its row follows Mode's.
    let manual = DEFINITION.rows().find_map(|row| match row {
        Row::When { is, rows, .. }
            if rows
                .iter()
                .any(|row| row.controls() == ["undo_highlight_protection"]) =>
        {
            Some(*is)
        }
        _ => None,
    });
    assert_eq!(manual, Some(&["manual"][..]));
}

#[test]
fn only_the_two_camera_rows_hide_or_carry_a_value() {
    let images = [raw(0.0), preserving(-0.67, 1.0), ImageContext::full(8, 8)];
    for control in DEFINITION.controls {
        let camera =
            ["undo_exposure_compensation", "undo_highlight_protection"].contains(&control.id);
        for image in &images {
            let shown = Exposure.visible(control.id, image);
            assert!(shown || camera, "{}", control.id);
            // A value only on a camera row, and only where it shows.
            assert_eq!(
                Exposure.label_value(control.id, image).is_some(),
                camera && shown,
                "{}",
                control.id
            );
        }
    }
    // Hidden or not, the controls keep their values and bindings: a bias of 0 binds
    // Undo exposure compensation off as it did.
    assert_eq!(
        bind(
            &[("undo_exposure_compensation", ControlValue::Bool(false))],
            &raw(0.0)
        ),
        [Setting::new(
            EXPOSURE,
            "compensate_exposure_bias",
            Value::Bool(false)
        )]
    );
}

#[test]
fn automatic_mode_its_percentile_and_target_level_set_the_operation() {
    // Every control is ported: automatic, Percentile and Target level over their
    // ranges.
    assert!(DEFINITION.controls.iter().all(|control| !control.unported));
    let mode = Exposure.definition().control("mode").unwrap();
    assert!(mode.check(&ControlValue::Choice(1)).is_ok());
    for (control, value) in [
        ("meter_at", number(0.0)),
        ("meter_at", number(100.0)),
        ("place_at", number(-18.0)),
        ("place_at", number(18.0)),
    ] {
        let control = DEFINITION.control(control).unwrap();
        assert_eq!(control.check(&value), Ok(()));
    }
    // Mode lists automatic on a raw, as darktable's is live there, and manual alone
    // on another image, where it stays available so a pasted automatic can be set
    // back to manual (decision 88).
    assert_eq!(Exposure.options("mode", &raw(-0.67)), MODES);
    assert_eq!(
        Exposure.options("mode", &ImageContext::full(8, 8)),
        ["manual"]
    );
    assert!(available("mode", &raw(-0.67)));
    assert!(available("mode", &ImageContext::full(8, 8)));
    // Each is its parameter, written where set.
    let settings = bind(
        &[
            ("mode", ControlValue::Choice(1)),
            ("meter_at", number(90.0)),
            ("place_at", number(-2.5)),
        ],
        &raw(-0.67),
    );
    assert_eq!(
        settings,
        [
            Setting::new(EXPOSURE, "mode", Value::Choice(1)),
            Setting::new(EXPOSURE, "deflicker_percentile", Value::Float(90.0)),
            Setting::new(EXPOSURE, "deflicker_target_level", Value::Float(-2.5)),
        ]
    );
}

#[test]
fn automatic_mode_leaves_the_black_to_the_white_it_computes() {
    let image = raw(-0.67);
    let black = Base::new(OPERATIONS, &image).float(EXPOSURE, "black") + 0.01;
    let level = [
        ("exposure", number(8.0)),
        ("black_level_correction", number(0.01)),
    ];
    // Manual mode at +8 EV holds +0.01 below its white, 2^−8.67.
    let manual = bind(&level, &image);
    let white = rendered_white(8.0, -0.67);
    assert!(manual.contains(&Setting::new(EXPOSURE, "black", Value::Float(white - 0.01))));
    // Automatic mode keeps the offset over the photo's black, whatever Exposure's white:
    // the operation bounds it at the white its histogram gives.
    let mut set = level.to_vec();
    set.push(("mode", ControlValue::Choice(1)));
    let automatic = bind(&set, &image);
    assert!(
        automatic.contains(&Setting::new(EXPOSURE, "black", Value::Float(black))),
        "{automatic:?}"
    );
}

#[test]
fn the_computed_exposure_shows_in_automatic_mode_only() {
    let mut values = DEFINITION.defaults();
    let computed = DEFINITION.computed(&values);
    let [(computed, shown)] = computed.as_slice() else {
        panic!("one computed value: {computed:?}");
    };
    assert_eq!(
        *computed,
        Computed {
            id: COMPUTED_EXPOSURE,
            operation: EXPOSURE,
            unit: Some(Unit::Ev),
            decimals: 2,
        }
    );
    assert!(!shown);
    values.set("mode", ControlValue::Choice(1));
    assert_eq!(DEFINITION.computed(&values), [(*computed, true)]);
    // The operation computes it by the same id.
    assert_eq!(
        COMPUTED_EXPOSURE,
        apertrust_operations::exposure::COMPUTED_EXPOSURE
    );
}

/// darktable's exposure sliders (`src/iop/exposure.c`, the params and
/// `gui_init`), in its parameters' units: `docs/tools/exposure.md`'s slider table.
/// None shows a factor; Percentile's "%" format gives none, its range above ±10.
const DARKTABLE: [DarktableSlider; 5] = [
    DarktableSlider::new("exposure", (-18.0, 18.0), 3).soft(-3.0, 4.0),
    DarktableSlider::new("meter_at", (0.0, 100.0), 2),
    DarktableSlider::new("place_at", (-18.0, 18.0), 2),
    DarktableSlider::new("black_level_correction", (-1.0, 1.0), 4).soft(-0.1, 0.1),
    // Lightness, darktable's area exposure mapping's, `dt_bauhaus_slider_new_with_range`,
    // under Picker target here (decision 88).
    DarktableSlider::new("lightness", (0.0, 100.0), 1),
];

#[test]
fn its_sliders_are_darktable_s() {
    // Black level correction holds darktable's ±1 as an offset over the photo's black,
    // where darktable's slider shows the black itself.
    let differences =
        crate::testing::slider_differences(&Exposure, &DEFINITION.defaults(), &DARKTABLE);
    assert!(differences.is_empty(), "{differences:#?}");
    // A tenth of Black level correction's step is darktable's finest, 0.0001.
    let black = DEFINITION.control("black_level_correction").unwrap();
    let ControlKind::Number { step, .. } = black.kind else {
        unreachable!()
    };
    assert!((step / 10.0 - 1e-4).abs() < 1e-9);
    assert_eq!(black.check(&number(0.0001)), Ok(()));
}

/// darktable's picker on Exposure (`exposure.c:1211`): an area, writing the exposure
/// and the black `_exposure_set_white` keeps below the new white (`:763-779`), and
/// reading Picker target, Lightness and the reference, which replace the area exposure
/// mapping's settings (`:866-973`; decision 88). The reference row's picker is
/// darktable's measure mode's, an area of the same input that writes nothing.
#[test]
fn its_picker_is_darktable_s() {
    let darktable = [
        DarktablePicker {
            id: "exposure",
            slider: "exposure",
            kind: PickerKind::Area,
            denoise: false,
            output: false,
            writes: &["exposure", "black_level_correction"],
            settings: &["picker_target", "lightness", "reference_lightness"],
        },
        // On the reference row, no slider's.
        DarktablePicker {
            id: "reference",
            slider: "",
            kind: PickerKind::Area,
            denoise: false,
            output: false,
            writes: &[],
            settings: &[],
        },
    ];
    assert_eq!(crate::testing::pickers_on_sliders(&DEFINITION), darktable);
    assert_eq!(DEFINITION.picker("reference").unwrap().operation, EXPOSURE);
}

#[test]
fn exposure_is_the_parameter_its_default_the_photo_s() {
    // darktable's `reload_defaults`: +0.7 EV on a colour raw, 0 on a monochrome one
    // and on an image that is not a raw, the exposure operation's own; on a raw, plus a
    // DNG's baseline exposure, clamped to ±10 EV as it is read, as darktable 5.8.0 adds it.
    let mut monochrome = raw(0.0);
    monochrome.camera.as_mut().unwrap().cfa = None;
    let baseline = |image: &ImageContext, ev: f32| {
        let mut image = image.clone();
        image.camera.as_mut().unwrap().baseline_exposure = ev;
        image
    };
    for (image, expected) in [
        (raw(0.0), 0.7),
        (raw(-0.67), 0.7),
        (monochrome.clone(), 0.0),
        (ImageContext::full(8, 8), 0.0),
        (baseline(&raw(0.0), 0.9), 0.7 + 0.9),
        (baseline(&raw(-0.67), -0.5), 0.7 - 0.5),
        (baseline(&raw(0.0), 10.0), 0.7 + 10.0),
        (baseline(&raw(0.0), -10.0), 0.7 - 10.0),
        (baseline(&monochrome, 0.25), 0.25),
    ] {
        assert_eq!(
            Exposure
                .defaults(&image, &Base::new(OPERATIONS, &image))
                .number("exposure"),
            expected
        );
        let base = Base::new(OPERATIONS, &image);
        assert_eq!(base.float(EXPOSURE, "exposure"), expected);
    }
    // Any other value is written as it is, darktable's slider's value, the camera's
    // bias compensated by the operation, never by the binding.
    for image in [raw(0.0), raw(-0.67), raw(5.0), ImageContext::full(8, 8)] {
        for ev in [-18.0, -3.0, 0.0, 1.0, 1.3, 4.0, 18.0] {
            if ev == default_exposure(&image) {
                continue;
            }
            assert_eq!(
                bind(&[("exposure", number(ev))], &image),
                [Setting::new(EXPOSURE, "exposure", Value::Float(ev))]
            );
        }
    }
}

#[test]
fn the_rendered_white_is_the_one_the_operation_divides_by() {
    // 2^−(e − β): at the colour raw's default with no bias, 2^−0.7.
    assert_eq!(rendered_white(0.7, 0.0), (-0.7_f64).exp2() as f32);
    assert_eq!(rendered_white(0.7, -5.0), (-5.7_f64).exp2() as f32);
    assert_eq!(rendered_white(0.0, 0.0), 1.0);
}

#[test]
fn black_level_puts_a_black_that_reaches_the_white_darktable_s_margin_below_it() {
    let default = -1.0 / 4096.0;
    // A bias of −5 EV: w = 2^−5.7, 0.0192, so a black at or above it goes to 0.0092.
    let white = rendered_white(0.7, -5.0);
    let black = BlackLevel::new(default, white);
    assert_eq!(black.value(0.1), white - 0.01);
    assert_eq!(black.derivative(0.1), 0.0);
    assert_eq!(black.value(0.0), default);
    assert_eq!(black.derivative(-0.1), 1.0);
    // Just below the white the black is as set, as darktable's is.
    let below = white - 0.005 - default;
    assert_eq!(black.value(below), default + below);
    assert_eq!(black.derivative(below), 1.0);
    // With no bias the white is at 0.6156: darktable renders every black below it.
    let white = rendered_white(0.7, 0.0);
    let free = BlackLevel::new(default, white);
    transfer::check(&free, -0.99..=0.6).unwrap();
    assert!(increasing(&free, -1.0..=0.6));
    assert_eq!(free.value(0.1), default + 0.1);
    assert_eq!(free.value(0.6), default + 0.6);
    assert_eq!(free.value(1.0), white - 0.01);
    assert_eq!(free.derivative(1.0), 0.0);
    // At the range's foot the black stops at the operation's −1, darktable's lowest.
    assert_eq!(free.value(-1.0), -1.0);
    assert_eq!(free.derivative(-1.0), 0.0);
    assert_eq!(free.derivative(-0.999), 1.0);
}

#[test]
fn exposure_black_level_and_camera_bias_set_the_exposure_operation() {
    let image = raw(-0.67);
    let base = Base::new(OPERATIONS, &image);
    let black = base.float(EXPOSURE, "black") + 0.01;
    let settings = bind(
        &[
            ("exposure", number(1.0)),
            ("black_level_correction", number(0.01)),
            ("undo_exposure_compensation", ControlValue::Bool(false)),
        ],
        &image,
    );
    assert_eq!(
        settings,
        [
            Setting::new(EXPOSURE, "compensate_exposure_bias", Value::Bool(false)),
            Setting::new(EXPOSURE, "black", Value::Float(black)),
            Setting::new(EXPOSURE, "exposure", Value::Float(1.0)),
        ]
    );
    // The white Black level compares with is the one Exposure renders: at +8 EV with
    // the bias compensated, 2^−8.67, so a black of +0.01 goes 0.01 below it.
    let white = rendered_white(8.0, -0.67);
    let settings = bind(
        &[
            ("exposure", number(8.0)),
            ("black_level_correction", number(0.01)),
        ],
        &image,
    );
    assert_eq!(
        settings,
        [
            Setting::new(EXPOSURE, "black", Value::Float(white - 0.01)),
            Setting::new(EXPOSURE, "exposure", Value::Float(8.0)),
        ]
    );
    // The camera's bias, when compensated, is the operation's: within ±5 EV.
    assert_eq!(camera_bias(&raw(-8.0)), -5.0);
    assert_eq!(camera_bias(&ImageContext::full(8, 8)), 0.0);
}

#[test]
fn version_1_s_exposure_is_left_out_and_the_rest_kept() {
    let mut saved = ToolValues::new();
    saved.set("exposure", number(1.0));
    saved.set_mark("exposure", Some(crate::Mark::Kept));
    saved.set("black_level_correction", number(0.01));
    saved.set("undo_exposure_compensation", ControlValue::Bool(false));
    let migrated = Exposure.migrate(1, saved.clone());
    assert_eq!(migrated.get("exposure"), None);
    assert_eq!(migrated.mark("exposure"), None);
    assert_eq!(migrated.number(STOPS), Some(1.0));
    assert!(DEFINITION.control(STOPS).is_none());
    assert_eq!(migrated.number("black_level_correction"), Some(0.01));
    assert_eq!(migrated.flag("undo_exposure_compensation"), Some(false));
    // Version 3's values are its own.
    assert_eq!(Exposure.migrate(3, saved.clone()), saved);
}

#[test]
fn before_version_3_highlight_preservation_mode_was_off() {
    // Not ported then, it took only off, which an older edit renders with.
    let mut saved = ToolValues::new();
    saved.set("exposure", number(1.0));
    for from in [1, 2] {
        let migrated = Exposure.migrate(from, saved.clone());
        assert_eq!(migrated.flag("undo_highlight_protection"), Some(false));
        assert_eq!(migrated.flag("undo_exposure_compensation"), None);
    }
    assert_eq!(
        Exposure.migrate(2, saved.clone()).number("exposure"),
        Some(1.0)
    );
    // Version 3 keeps the default, on.
    assert_eq!(Exposure.migrate(3, saved.clone()), saved);
}

// The picker: darktable's `_auto_set_exposure` (`exposure.c:866-965`) on readings
// made for the test, against its arithmetic in f64.

/// The pipe's input profile the session hands a pick on `image` at colorin's defaults,
/// what colorin reports for them.
fn input_profile(image: &ImageContext) -> Option<[[f32; 3]; 3]> {
    use apertrust_operations::colorin::Colorin;
    use apertrust_plugin::Operation;
    Colorin.input_profile(&Colorin.defaults(image), image)
}

/// A reading whose mean is `rgb` at Exposure's input on `image`, through its input profile
/// at colorin's defaults.
fn reading(image: &ImageContext, rgb: [f32; 3]) -> Reading {
    let [r, g, b] = rgb;
    let stats = crate::pick::Stats {
        mean: [r, g, b, 1.0],
        min: [r, g, b, 1.0],
        max: [r, g, b, 1.0],
    };
    Reading {
        input: stats,
        output: None,
        input_maximum: [1.0; 3],
        input_profile: input_profile(image),
    }
}

/// Exposure's controls at `image`'s defaults, with these set.
fn values(image: &ImageContext, set: &[(&'static str, ControlValue)]) -> Controls {
    let mut values = Exposure.defaults(image, &Base::new(OPERATIONS, image));
    for (control, value) in set {
        values.set(control, value.clone());
    }
    values
}

/// Picker target holding `target`, by its option's id, and Lightness at `lightness`.
fn target(target: &str, lightness: f32) -> [(&'static str, ControlValue); 2] {
    let at = TARGETS.iter().position(|id| *id == target).unwrap();
    [
        ("picker_target", ControlValue::Choice(at as u32)),
        ("lightness", number(lightness)),
    ]
}

/// Picker target holding Lightness, at `lightness`.
fn toward(lightness: f32) -> [(&'static str, ControlValue); 2] {
    target("lightness", lightness)
}

fn pick(
    image: &ImageContext,
    rgb: [f32; 3],
    values: &Controls,
    settings: &[(&str, ControlValue)],
) -> Picked {
    Exposure
        .pick(
            "exposure",
            &reading(image, rgb),
            values,
            image,
            settings,
            None,
            None,
            PickKeys::default(),
        )
        .unwrap()
}

/// CIE L's Y for the D50 white, darktable's `lab_f_inv` above its knee: the grey a
/// target lightness maps to.
fn y_of(lightness: f64) -> f64 {
    ((lightness + 16.0) / 116.0).powi(3)
}

/// The area's luminance, Y of XYZ D50, through the photo's input profile at colorin's
/// defaults, in f64.
fn luminance(image: &ImageContext, rgb: [f32; 3]) -> f64 {
    let row = input_profile(image).unwrap()[1];
    (0..3).map(|c| f64::from(row[c]) * f64::from(rgb[c])).sum()
}

#[test]
fn its_pick_maps_the_area_to_the_target_lightness() {
    // An image that is not a raw, read through linear Rec2020, and colour raws with
    // and without a bias, compensated and not, and with exposure held back, given
    // back and not.
    let cases = [
        (ImageContext::full(8, 8), true, true),
        (raw(0.0), true, true),
        (raw(-0.67), true, true),
        (raw(-0.67), false, true),
        (raw(1.3), true, true),
        (preserving(-0.67, 0.5), true, true),
        (preserving(-0.67, 0.5), true, false),
        (preserving(0.0, 2.0), false, true),
    ];
    for (image, compensated, given_back) in cases {
        let camera = if compensated {
            f64::from(camera_bias(&image))
        } else {
            0.0
        };
        let held = if given_back {
            f64::from(highlight_bias(&image))
        } else {
            0.0
        };
        for rgb in [[0.18, 0.18, 0.18], [0.02, 0.05, 0.01], [0.7, 0.4, 0.9]] {
            for target in [18.0, 50.0, 72.5, 100.0] {
                let set = [
                    (
                        "undo_exposure_compensation",
                        ControlValue::Bool(compensated),
                    ),
                    ("undo_highlight_protection", ControlValue::Bool(given_back)),
                ];
                let values = values(&image, &set);
                let picked = pick(&image, rgb, &values, &toward(target));
                // −log2(Y / Y_target), plus the bias the operation takes off again
                // and less the exposure it gives back.
                let expected =
                    -(luminance(&image, rgb) / y_of(f64::from(target))).log2() + camera - held;
                let written = picked.writes.number("exposure");
                assert!(
                    (f64::from(written) - expected).abs() < 1e-4,
                    "{rgb:?} to L {target}: {written} for {expected}"
                );
                // Only Exposure: the black lies below every white here.
                assert_eq!(picked.writes.iter().count(), 1);
            }
        }
    }
}

#[test]
fn its_pick_follows_darktable_s_lightness_through_lab() {
    // The grey of 0.18 is L 49.5.
    let image = ImageContext::full(8, 8);
    let picked = pick(&image, [0.18; 3], &values(&image, &[]), &toward(50.0));
    // The default target is 50 %, darktable's.
    let default = pick(&image, [0.18; 3], &values(&image, &[]), &[]);
    assert_eq!(default.writes, picked.writes);
    // An area whose colour differs is made grey of its own lightness first: L's Y,
    // through Lab and back, is the area's.
    let rgb = [0.6, 0.1, 0.05];
    let picked = pick(&image, rgb, &values(&image, &[]), &toward(50.0));
    let expected = -(luminance(&image, rgb) / y_of(50.0)).log2();
    assert!((f64::from(picked.writes.number("exposure")) - expected).abs() < 1e-4);
    // A target patch is the grey of its lightness, as `_target_color_draw` paints it.
    let target = Patch::of_lch([50.0, 0.0, 0.0]);
    let srgb = 1.055 * y_of(50.0).powf(1.0 / 2.4) - 0.055;
    for c in target.srgb {
        assert!((f64::from(c) - srgb).abs() < 1e-3, "{target:?}");
    }
}

#[test]
fn its_pick_writes_nothing_where_exposure_already_is_the_one_picked() {
    // `_exposure_set_white` returns where the exposure is the same.
    let image = raw(-0.67);
    let first = pick(&image, [0.3, 0.2, 0.1], &values(&image, &[]), &toward(60.0));
    let picked = first.writes.number("exposure");
    let again = pick(
        &image,
        [0.3, 0.2, 0.1],
        &values(&image, &[("exposure", number(picked))]),
        &toward(60.0),
    );
    assert!(again.writes.is_empty());
}

#[test]
fn its_pick_puts_a_black_at_or_above_the_new_white_darktable_s_margin_below_it() {
    // A dark area: the white 2^−e is Y / Y_target, below a black of 0.5.
    let image = ImageContext::full(8, 8);
    let rgb = [0.001; 3];
    let set = [("black_level_correction", number(0.5))];
    let picked = pick(&image, rgb, &values(&image, &set), &toward(50.0));
    let white = luminance(&image, rgb) / y_of(50.0);
    let level = picked.writes.number("black_level_correction");
    assert!(
        (f64::from(level) - (white - 0.01)).abs() < 1e-6,
        "{level} for {white}"
    );
    // Over a colour raw's own black, −2⁻¹², as Black level correction is.
    let image = raw(0.0);
    let picked = pick(&image, rgb, &values(&image, &set), &toward(50.0));
    let white = luminance(&image, rgb) / y_of(50.0);
    let level = picked.writes.number("black_level_correction");
    assert!(
        (f64::from(level) - (white - 0.01 + 1.0 / 4096.0)).abs() < 1e-6,
        "{level} for {white}"
    );
    // A black below the new white is left as it is.
    let picked = pick(&image, [0.5; 3], &values(&image, &set), &toward(50.0));
    assert_eq!(picked.writes.get("black_level_correction"), None);
}

/// The pick compares the black with the white the operation renders, the camera's
/// compensation applied, as the binding does and darktable 5.8.0's `_exposure_set_white`
/// does (commit 9195d35176), never with the white of Exposure's value alone: a black
/// between the two moves where the rendered white is the lower and stays where it is the
/// higher.
#[test]
fn its_pick_compares_the_black_with_the_white_the_operation_renders() {
    // The photo, whether its bias is undone and its held-back exposure given back, the
    // white the area maps to, and whether a black between the two whites moves.
    let cases = [
        // β = +1.3: the rendered white is 2^1.3 times Exposure's own.
        (raw(1.3), true, false, 0.5, false),
        // β = −0.67: the rendered white is below Exposure's own.
        (raw(-0.67), true, false, 0.2, true),
        // β = −1, the held-back exposure given back.
        (preserving(0.0, 1.0), false, true, 0.2, true),
        // β = −0.67 − 1: both.
        (preserving(-0.67, 1.0), true, true, 0.05, true),
    ];
    for (image, compensated, given_back, white, moves) in cases {
        let bias = taken_off(&image, compensated, given_back);
        let default = default_black(&image);
        // A grey whose Y is `white` × Y_target, toward L 50.
        let row = input_profile(&image).unwrap()[1];
        let grey = (white * y_of(50.0) as f32) / row.iter().sum::<f32>();
        let rendered = (luminance(&image, [grey; 3]) / y_of(50.0)) as f32;
        let slider = rendered * 2f32.powf(-bias);
        let black = 0.5 * (rendered + slider);
        let set = [
            (
                "undo_exposure_compensation",
                ControlValue::Bool(compensated),
            ),
            ("undo_highlight_protection", ControlValue::Bool(given_back)),
            ("black_level_correction", number(black - default)),
        ];
        let values = values(&image, &set);
        // The black the operation holds before the pick is the one set.
        let before = rendered_white(values.number("exposure"), bias);
        assert!(black < before, "{black} under {before}");
        let picked = pick(&image, [grey; 3], &values, &toward(50.0));
        let level = picked.writes.get("black_level_correction");
        assert_eq!(
            level.is_some(),
            moves,
            "β {bias}: {black} between {rendered} and {slider}"
        );
        if let Some(&ControlValue::Number(level)) = level {
            let expected = rendered - WHITE_MARGIN - default;
            assert!((level - expected).abs() < 1e-5, "{level} for {expected}");
            // Below the white the binding then holds it under, so it is the black rendered.
            let exposure = picked.writes.number("exposure");
            let bound = BlackLevel::new(default, rendered_white(exposure, bias));
            assert_eq!(bound.value(level), default + level);
        }
    }
}

/// Around a threshold `at` of a rising `f`, searched ulp by ulp from `start`: the nearest
/// f32 at which `f` gives more than `at`, and the nearest below it at which it gives `at`
/// or less.
fn around(start: f32, f: impl Fn(f32) -> f32, at: f32) -> [f32; 2] {
    let mut above = start;
    while f(above) <= at {
        above = above.next_up();
    }
    while f(above.next_down()) > at {
        above = above.next_down();
    }
    [above, above.next_down()]
}

/// darktable 5.8.0's guard, `XYZ[1] > 1e-5f && XYZ_target[1] > 1e-5f` (commit
/// 362a3b8288): an area or a target exactly at 1e-5, or below it, is declined, the area
/// named where both are; just above it, not.
#[test]
fn an_area_or_a_target_at_most_1e_5_is_declined() {
    let at = NEAR_BLACK;
    let fine = 0.184;
    let cases = [
        (at, fine, Some(Declined::DarkArea)),
        (at.next_down(), fine, Some(Declined::DarkArea)),
        (at.next_up(), fine, None),
        (fine, at, Some(Declined::BlackTarget)),
        (fine, at.next_down(), Some(Declined::BlackTarget)),
        (fine, at.next_up(), None),
        (0.0, 0.0, Some(Declined::DarkArea)),
        (-1.0, fine, Some(Declined::DarkArea)),
        (fine, 0.0, Some(Declined::BlackTarget)),
        (f32::NAN, fine, Some(Declined::DarkArea)),
        (fine, fine, None),
    ];
    for (area, target, expected) in cases {
        assert_eq!(declined(area, target), expected, "{area} toward {target}");
    }
}

/// The pick declines what the guard declines, on the Y it reads: the area's grey through
/// the input profile and Lab, the target's lightness through Lab. Of the nearest values
/// either side of 1e-5, the one at or below writes nothing, the warning saying which, and
/// the one above writes Exposure. No f32 area or lightness reads exactly 1e-5 through Lab,
/// so the guard's own test holds that value.
#[test]
fn its_pick_declines_an_area_or_a_target_at_most_1e_5() {
    let image = ImageContext::full(8, 8);
    let profile = input_profile(&image).unwrap();
    let grey = |v: f32| {
        let lightness = xyz_to_lab_d50(apply(&profile, [v; 3]))[0];
        lab_to_xyz_d50([lightness, 0.0, 0.0])[1]
    };
    let target = |l: f32| lab_to_xyz_d50([l, 0.0, 0.0])[1];
    let cases = |[above, below]: [f32; 2], declined| [(above, None), (below, Some(declined))];
    for (v, declined) in cases(around(NEAR_BLACK, grey, NEAR_BLACK), Declined::DarkArea) {
        let picked = pick(&image, [v; 3], &values(&image, &[]), &toward(50.0));
        let y = grey(v);
        assert_eq!(picked.shown.warnings.declined, declined, "area {v}: Y {y}");
        assert_eq!(picked.writes.is_empty(), declined.is_some(), "area {v}");
    }
    let near = around(NEAR_BLACK * 903.3, target, NEAR_BLACK);
    for (l, declined) in cases(near, Declined::BlackTarget) {
        let picked = pick(&image, [0.18; 3], &values(&image, &[]), &toward(l));
        let y = target(l);
        assert_eq!(picked.shown.warnings.declined, declined, "L {l}: Y {y}");
        assert_eq!(picked.writes.is_empty(), declined.is_some(), "L {l}");
    }
    // Toward the reference too, a black one declined.
    let picked = pick(
        &image,
        [0.18; 3],
        &values(&image, &[]),
        &toward_reference(Some(0.0)),
    );
    assert_eq!(picked.shown.warnings.declined, Some(Declined::BlackTarget));
    assert!(picked.writes.is_empty());
}

#[test]
fn its_pick_has_darktable_s_ends() {
    let image = ImageContext::full(8, 8);
    // A target lightness of 0, and an area of black or below, are declined, as darktable
    // 5.8.0 declines them: nothing written, the warning saying which.
    let picked = pick(&image, [0.18; 3], &values(&image, &[]), &toward(0.0));
    assert!(picked.writes.is_empty());
    assert_eq!(picked.shown.warnings.declined, Some(Declined::BlackTarget));
    for rgb in [[0.0; 3], [-0.1; 3]] {
        let picked = pick(&image, rgb, &values(&image, &[]), &toward(50.0));
        assert!(picked.writes.is_empty());
        assert_eq!(picked.shown.warnings.declined, Some(Declined::DarkArea));
    }
    // Another picker's reading, or a colour raw with no matrix, picks nothing.
    let none = |picker: &str, image: &ImageContext| {
        Exposure.pick(
            picker,
            &reading(image, [0.18; 3]),
            &values(image, &[]),
            image,
            &[],
            None,
            None,
            PickKeys::default(),
        )
    };
    assert_eq!(none("black", &image), None);
    let mut matrixless = raw(0.0);
    matrixless.camera.as_mut().unwrap().xyz_to_camera = None;
    assert_eq!(none("exposure", &matrixless), None);
}

/// Middle grey picks exactly what Lightness at 50 % picks, whatever Lightness holds, on
/// every photo and area E50's and the correction's tests use (decision 88).
#[test]
fn middle_grey_picks_exactly_what_lightness_at_50_picks() {
    let images = [
        ImageContext::full(8, 8),
        raw(0.0),
        raw(-0.67),
        preserving(-0.67, 0.5),
    ];
    for image in &images {
        for rgb in [[0.05; 3], [0.18; 3], [0.7, 0.4, 0.9], [0.001; 3]] {
            for set in [&[][..], &[("black_level_correction", number(0.5))][..]] {
                let values = values(image, set);
                let lightness = pick(image, rgb, &values, &toward(50.0));
                for held in [0.0, 50.0, 92.0] {
                    let grey = pick(image, rgb, &values, &target("middle_grey", held));
                    assert_eq!(grey, lightness, "{rgb:?} with Lightness at {held}");
                }
            }
        }
    }
    // Middle grey is the default, as no setting at all picks.
    let image = raw(-0.67);
    let values = values(&image, &[]);
    assert_eq!(
        pick(&image, [0.3, 0.2, 0.1], &values, &[]),
        pick(&image, [0.3, 0.2, 0.1], &values, &toward(50.0))
    );
}

/// The reference row's picker's reading of `rgb` at `values`.
fn measure(image: &ImageContext, rgb: [f32; 3], values: &Controls) -> Picked {
    Exposure
        .pick(
            "reference",
            &reading(image, rgb),
            values,
            image,
            &[],
            None,
            None,
            PickKeys::default(),
        )
        .unwrap()
}

/// Picker target at Reference, with the reference at `lightness`, or none.
fn toward_reference(lightness: Option<f32>) -> Vec<(&'static str, ControlValue)> {
    let mut settings = target("reference", 50.0).to_vec();
    if let Some(lightness) = lightness {
        settings.push(("reference_lightness", number(lightness)));
    }
    settings
}

/// Toward Reference, Exposure's pick is the correction toward the reference's L,
/// exactly Lightness's at that L; with no reference, nothing written. An option it does not list picks as Middle grey.
#[test]
fn toward_reference_its_pick_takes_the_reference_s_lightness() {
    let image = raw(-0.67);
    let values = values(&image, &[]);
    for rgb in [[0.18, 0.12, 0.1], [0.05; 3], [0.7, 0.4, 0.9]] {
        for l in [12.5, 50.0, 62.0, 92.0] {
            let reference = pick(&image, rgb, &values, &toward_reference(Some(l)));
            assert_eq!(reference, pick(&image, rgb, &values, &toward(l)), "{l}");
        }
        let none = pick(&image, rgb, &values, &toward_reference(None));
        assert!(none.writes.is_empty());
        let lightness = pick(&image, rgb, &values, &toward(50.0));
        assert_eq!(none.shown.warnings, PickWarnings::default());
        assert!(lightness.shown.settings.is_empty());
    }
    let unknown = [("picker_target", ControlValue::Choice(7))];
    let rgb = [0.18, 0.12, 0.1];
    assert_eq!(
        pick(&image, rgb, &values, &unknown),
        pick(&image, rgb, &values, &toward(50.0))
    );
}

/// The reference row's picker takes darktable's measure mode's arithmetic: the L the
/// area renders at at the current exposure, the bias the operation takes off and the
/// exposure it gives back included, held to 0 to 100, handed back as the reference,
/// and writes nothing (E54). Picked toward on the same photo, it asks for no change.
#[test]
fn the_reference_picker_measures_the_area_s_lightness_and_writes_nothing() {
    for (image, compensated, exposure) in [
        (ImageContext::full(8, 8), false, 1.0),
        (raw(-0.67), true, 0.7),
        (raw(-0.67), false, -2.0),
        (preserving(-0.67, 0.5), true, 0.7),
    ] {
        let set = [
            ("exposure", number(exposure)),
            (
                "undo_exposure_compensation",
                ControlValue::Bool(compensated),
            ),
        ];
        // Undo highlight protection is on, by default: what it gives back adds.
        let bias = if compensated {
            f64::from(camera_bias(&image))
        } else {
            0.0
        } - f64::from(highlight_bias(&image));
        let rgb = [0.18, 0.12, 0.1];
        let values = values(&image, &set);
        let measured = measure(&image, rgb, &values);
        assert!(measured.writes.is_empty());
        let y = luminance(&image, rgb) * (f64::from(exposure) - bias).exp2();
        let expected = 116.0 * y.cbrt() - 16.0;
        let [("reference_lightness", ControlValue::Number(l))] = measured.shown.settings[..] else {
            panic!("{:?}", measured.shown.settings)
        };
        assert!((f64::from(l) - expected).abs() < 1e-3, "{l} for {expected}");
        // Toward it on the same photo, Exposure stays where it is.
        let back = pick(&image, rgb, &values, &toward_reference(Some(l)));
        let written = back.writes.get("exposure").map_or(exposure, |v| match v {
            ControlValue::Number(n) => *n,
            _ => unreachable!(),
        });
        assert!(
            (written - exposure).abs() < 1e-4,
            "{written} for {exposure}"
        );
    }
    // Held to 0 to 100, as darktable's slider holds it.
    let image = ImageContext::full(8, 8);
    let bright = measure(
        &image,
        [4.0; 3],
        &values(&image, &[("exposure", number(4.0))]),
    );
    assert_eq!(
        bright.shown.settings,
        [("reference_lightness", ControlValue::Number(100.0))]
    );
}

/// A pick that lands where it was asked, within the exposure's range, gives no warning
/// (decision 88); picked again where it landed it writes nothing and warns of nothing.
#[test]
fn a_pick_that_lands_gives_no_warnings() {
    let images = [ImageContext::full(8, 8), raw(0.0), raw(-0.67)];
    for image in &images {
        for rgb in [[0.18; 3], [0.05; 3], [0.7, 0.4, 0.9], [0.3, 0.2, 0.1]] {
            for target in [30.0, 50.0, 75.0] {
                let values = values(image, &[]);
                let picked = pick(image, rgb, &values, &toward(target));
                assert_eq!(picked.shown.warnings, PickWarnings::default(), "{rgb:?}");
            }
        }
    }
    let image = raw(-0.67);
    let first = pick(&image, [0.3, 0.2, 0.1], &values(&image, &[]), &toward(60.0));
    let there = values(
        &image,
        &[("exposure", first.writes.get("exposure").unwrap().clone())],
    );
    let again = pick(&image, [0.3, 0.2, 0.1], &there, &toward(60.0));
    assert!(again.writes.is_empty());
    assert_eq!(again.shown.warnings, PickWarnings::default());
}

/// Short (decision 88): where Exposure is held at an end of its ±18 EV and the area
/// falls short of its target, with the L it reaches and whether the black moved; not
/// where the area reaches its target.
#[test]
fn a_pick_held_at_exposure_s_end_is_short() {
    let image = ImageContext::full(8, 8);
    let values = values(&image, &[]);
    // Too dark for +18 EV, above the near-black guard: on a raw whose camera biased it
    // +5 EV, undone, the area's 13.9 EV and the bias's 5 held there, the area short of 50.
    let biased = raw(5.0);
    let at_zero = values_with_black(&biased, 1.0 / 4096.0);
    let held = pick(&biased, dark(&biased), &at_zero, &toward(50.0));
    let short = held.shown.warnings.short.expect("short");
    assert_eq!(
        (short.exposure, short.target, short.black),
        (18.0, 50.0, false)
    );
    assert!(short.reached < 50.0 - 1.0, "{short:?}");
    // Too bright for −18 EV.
    let bright = pick(&image, [1e6; 3], &values, &toward(50.0));
    let short = bright.shown.warnings.short.expect("short");
    assert_eq!(short.exposure, -18.0);
    assert!(short.reached > 50.0 + 1.0, "{short:?}");
    // With a black held at or above the new white, the pick moves it too.
    let blacked = values_with_black(&biased, 0.5);
    let moved = pick(&biased, dark(&biased), &blacked, &toward(50.0));
    assert!(moved.writes.get("black_level_correction").is_some());
    assert!(moved.shown.warnings.short.unwrap().black);
    // Within the range, none.
    let within = pick(&image, [0.18; 3], &values, &toward(50.0));
    assert_eq!(within.shown.warnings.short, None);
}

/// A grey dark enough that a pick toward L 50 on a raw whose camera biased it +5 EV, undone,
/// needs more than +18 EV, its Y 1.5e-5, above the near-black guard: 13.6 EV and the bias.
fn dark(image: &ImageContext) -> [f32; 3] {
    let row = input_profile(image).unwrap()[1];
    [1.5e-5 / row.iter().sum::<f32>(); 3]
}

/// Exposure's controls at `image`'s defaults with Black level correction at `level`.
fn values_with_black(image: &ImageContext, level: f32) -> Controls {
    values(image, &[("black_level_correction", number(level))])
}

/// Clipped (decision 88): where any channel's maximum over the area reaches 0.99 × that
/// channel's maximum at the input, and not below it: after white balance each has its
/// own, so a green clipping alone at 1.0 is clipped beside a red that reaches 2.1.
#[test]
fn a_pick_of_clipped_pixels_says_so() {
    let image = raw(-0.67);
    let values = values(&image, &[]);
    let clipped = |maximum: [f32; 3], max: [f32; 3]| {
        let [r, g, b] = max;
        let mut reading = reading(&image, [0.2, 0.2, 0.2]);
        reading.input.max = [r, g, b, 1.0];
        reading.input_maximum = maximum;
        Exposure
            .pick(
                "exposure",
                &reading,
                &values,
                &image,
                &toward(50.0),
                None,
                None,
                PickKeys::default(),
            )
            .unwrap()
            .shown
            .warnings
            .clipped
    };
    let balanced = [2.1, 1.0, 1.6];
    // Each channel alone at 0.99 of its own maximum, and beyond it.
    assert!(clipped(balanced, [0.5, 0.99, 0.5]));
    assert!(clipped(balanced, [2.079, 0.5, 0.5]));
    assert!(clipped(balanced, [0.5, 0.5, 1.584]));
    assert!(clipped(balanced, [2.5, 0.5, 0.5]));
    // None at 0.98 of its own, though green's is above red's 0.98 × 2.1's share.
    assert!(!clipped(balanced, [2.058, 0.98, 1.568]));
    assert!(!clipped([1.0; 3], [0.98, 0.98, 0.98]));
    assert!(clipped([1.0; 3], [0.99, 0.2, 0.2]));
    // Clipped and short at once, each on its own.
    let biased = raw(5.0);
    let mut reading = reading(&biased, dark(&biased));
    reading.input.max = [1.0, 0.0, 0.0, 1.0];
    let both = Exposure
        .pick(
            "exposure",
            &reading,
            &self::values(&biased, &[]),
            &biased,
            &toward(50.0),
            None,
            None,
            PickKeys::default(),
        )
        .unwrap();
    assert!(both.shown.warnings.clipped && both.shown.warnings.short.is_some());
}

/// Exposure's range as the pick holds it is the control's.
#[test]
fn the_pick_holds_exposure_to_its_range() {
    let ControlKind::Number { min, max, .. } = DEFINITION.control("exposure").unwrap().kind else {
        unreachable!()
    };
    assert_eq!(EXPOSURE_RANGE, (min, max));
}

/// Exposure's picker is not ready toward Reference with no reference set; ready
/// otherwise, as the reference's own picker always is.
#[test]
fn exposure_s_picker_waits_for_a_reference() {
    let ready = |picker, settings: &[(&str, ControlValue)]| Exposure.picker_ready(picker, settings);
    assert!(!ready("exposure", &toward_reference(None)));
    assert!(ready("exposure", &toward_reference(Some(62.0))));
    for option in ["middle_grey", "lightness"] {
        assert!(ready("exposure", &target(option, 50.0)));
    }
    assert!(ready("exposure", &[]));
    assert!(ready("reference", &toward_reference(None)));
}

#[test]
fn its_black_is_the_exposure_operation_s() {
    let mut monochrome = raw(0.0);
    monochrome.camera.as_mut().unwrap().cfa = None;
    let mut dng = raw(0.0);
    dng.camera.as_mut().unwrap().embedded_matrix = true;
    let mut linear_dng = dng.clone();
    linear_dng.camera.as_mut().unwrap().cfa = None;
    for image in [
        raw(0.0),
        raw(-0.67),
        dng,
        linear_dng,
        monochrome,
        ImageContext::full(8, 8),
    ] {
        let base = Base::new(OPERATIONS, &image);
        assert_eq!(default_black(&image), base.float(EXPOSURE, "black"));
    }
}
