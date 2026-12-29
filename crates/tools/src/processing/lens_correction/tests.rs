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
use apertrust_operations::lens::{self, Lens};
use apertrust_plugin::{
    DngCorrection, FujifilmCorrection, Kind, OlympusCorrection, Operation, PanasonicCorrection,
    SonyCorrection,
};

use super::*;
use crate::check;
use crate::testing::DarktableSlider;

/// A colour raw's context recording `correction`.
fn recording(correction: Option<Recorded>) -> ImageContext {
    let mut image = crate::testing::image();
    image.camera.as_mut().unwrap().lens_correction = correction;
    image
}

fn sony() -> Recorded {
    Recorded::Sony(SonyCorrection {
        nc: 2,
        ..SonyCorrection::default()
    })
}

fn fujifilm() -> Recorded {
    Recorded::Fujifilm(FujifilmCorrection {
        nc: 9,
        cropf: 1.0,
        ..FujifilmCorrection::default()
    })
}

fn dng(has_warp: bool, has_vignette: bool) -> Recorded {
    Recorded::Dng(DngCorrection {
        has_warp,
        has_vignette,
        ..DngCorrection::default()
    })
}

fn olympus(has_ca: bool) -> Recorded {
    Recorded::Olympus(OlympusCorrection {
        has_dist: true,
        has_ca,
        ..OlympusCorrection::default()
    })
}

fn panasonic() -> Recorded {
    Recorded::Panasonic(PanasonicCorrection {
        a: 0.03,
        b: -0.02,
        c: 0.003,
        scale: 1.0,
    })
}

/// A monochrome sensor's context.
fn monochrome_raw() -> ImageContext {
    let mut image = recording(None);
    image.camera.as_mut().unwrap().cfa = None;
    image
}

/// Every kind of photo the tool's conditions tell apart.
fn photos() -> Vec<ImageContext> {
    vec![
        recording(None),
        recording(Some(sony())),
        recording(Some(fujifilm())),
        recording(Some(dng(true, true))),
        recording(Some(dng(false, true))),
        recording(Some(dng(true, false))),
        recording(Some(olympus(true))),
        recording(Some(olympus(false))),
        recording(Some(panasonic())),
        monochrome_raw(),
        ImageContext::full(8, 8),
    ]
}

fn bind(image: &ImageContext, set: &[(&str, ControlValue)]) -> Vec<Setting> {
    let mut values = ToolValues::new();
    for (control, value) in set {
        values.set(control, value.clone());
    }
    let values =
        values.off_defaults(&LensCorrection.defaults(image, &Base::new(OPERATIONS, image)));
    LensCorrection.bind(&values, image, &Base::new(OPERATIONS, image))
}

/// The parameter a manual vignette percentage `control` binds, as its fraction.
fn percentage(control: &str) -> Option<&'static str> {
    PERCENTAGES
        .iter()
        .find(|(id, _)| *id == control)
        .map(|&(_, param)| param)
}

/// The parameter `control` binds, as it is or as the fraction of its percentage.
fn param_of(control: &str) -> &'static str {
    BOUND
        .iter()
        .chain(&PERCENTAGES)
        .find(|(id, _)| *id == control)
        .expect("a bound control")
        .1
}

const fn number(value: f32) -> ControlValue {
    ControlValue::Number(value)
}

#[test]
fn the_definition_holds_and_its_binding_sweeps_inside_the_schema() {
    DEFINITION.check().unwrap();
    let (accepted, rejected) = check::accept(&[&LensCorrection], OPERATIONS);
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(accepted.len(), 1);
    for image in photos() {
        let problems = check::sweep(&LensCorrection, OPERATIONS, &image);
        assert!(problems.is_empty(), "{problems:?}");
    }
}

/// The page: Correction method, Corrections, then the embedded method's Fine-tuning group,
/// closed at first, holding the five sliders, the Lensfun method's rows in darktable's order,
/// then the Manual vignette correction group, closed at first, holding Strength, Radius and
/// Steepness. Corrections done and Show vignette correction are not built: the crop factor,
/// which no row ever shows, is kept with no row.
#[test]
fn its_page_is_the_embedded_method_s_in_darktable_s_order() {
    let shown: Vec<&str> = DEFINITION
        .rows()
        .flat_map(|row| row.controls().iter().copied())
        .collect();
    assert_eq!(
        shown,
        [
            "method",
            "corrections",
            "distortion",
            "vignetting",
            "fine_tune_tca_red",
            "fine_tune_tca_blue",
            "image_scale",
            "camera_model",
            "lens_model",
            "focal_length",
            "aperture",
            "distance",
            "target_geometry",
            "scale",
            "mode",
            "tca_override",
            "tca_red",
            "tca_blue",
            "strength",
            "radius",
            "steepness",
        ]
    );
    // Every control but the kept ones has its row, in the controls' order.
    let controls: Vec<&str> = CONTROLS
        .iter()
        .map(|control| control.id)
        .filter(|id| !DEFINITION.kept.contains(id))
        .collect();
    assert_eq!(controls, shown);
    assert_eq!(DEFINITION.kept, ["crop_factor"]);
    assert!(matches!(
        ROWS[3],
        Row::When {
            control: "method",
            is: ["embedded_metadata"],
            rows: [Row::Group(Group {
                id: "fine_tuning",
                kind: GroupKind::Collapsible,
                ..
            })],
        }
    ));
    assert!(matches!(
        ROWS[4],
        Row::When {
            control: "method",
            is: ["lensfun_database"],
            ..
        }
    ));
    assert!(matches!(
        ROWS[5],
        Row::Group(Group {
            id: "manual_vignette_correction",
            kind: GroupKind::Collapsible,
            ..
        })
    ));
    assert_eq!(DEFINITION.tool.main_controls, ["method", "corrections"]);
}

/// A switched tool that moves pixels, never offered on a layer, and not safe to copy
/// (darktable's `IOP_FLAGS_UNSAFE_COPY`, decision 106), N9's and N14's part.
#[test]
fn it_is_switched_background_only_and_not_safe_to_copy() {
    assert_eq!(DEFINITION.tool.id, "lens_correction");
    assert_eq!(DEFINITION.version, 1);
    assert!(DEFINITION.switched);
    assert!(!DEFINITION.always_on);
    assert!(!DEFINITION.layers);
    assert!(!DEFINITION.copy_safe);
    assert!(!DEFINITION.in_styles);
    assert!(DEFINITION.auto_adjust.is_none());
}

/// It owns every parameter of `lens`, each with a control and none fixed; each fine-tune is
/// its parameter's range and default, each manual vignette percentage its parameter's
/// times 100, each choice the operation's, option for option, and its defaults bind the
/// operation's for each photo (N1). The Lensfun method's controls are held to the
/// operation's by `lensfun/tests.rs`.
#[test]
fn it_owns_every_parameter_its_ranges_and_defaults_darktable_s() {
    let schema = Lens.schema();
    let owned: Vec<&str> = OWNS.iter().map(|owned| owned.param).collect();
    let params: Vec<&str> = schema.params.iter().map(|param| param.name).collect();
    assert_eq!(owned.len(), params.len());
    for param in &params {
        assert!(owned.contains(param), "{param}");
    }
    assert!(LensCorrection.fixed().is_empty());
    let embedded = |id: &str| {
        BOUND
            .iter()
            .chain(&PERCENTAGES)
            .any(|&(control, _)| control == id)
    };
    for control in CONTROLS.iter().filter(|control| embedded(control.id)) {
        let ControlKind::Number {
            min, max, default, ..
        } = control.kind
        else {
            continue;
        };
        let Kind::Float {
            min: low,
            max: high,
            default: darktable,
        } = schema.param(param_of(control.id)).unwrap().kind
        else {
            panic!("{} is a float", control.id);
        };
        // A percentage shows its fraction times 100.
        let factor = if percentage(control.id).is_some() {
            PERCENT
        } else {
            1.0
        };
        assert_eq!((min, max), (low * factor, high * factor), "{}", control.id);
        assert_eq!(
            default.to_bits(),
            (darktable * factor).to_bits(),
            "{}",
            control.id
        );
    }
    // The options are the operation's choices by place: the method's three, and
    // Corrections' eight in the same order.
    let Kind::Choice { choices, .. } = schema.param("method").unwrap().kind else {
        panic!("method is a choice");
    };
    assert_eq!(choices.len(), METHODS.len());
    // darktable's names, which the operation's words abbreviate.
    for (ours, theirs) in METHODS.iter().zip(choices) {
        assert_eq!(
            ours.replace("_database", "").replace("manual_", ""),
            *theirs
        );
    }
    assert_eq!(
        (EMBEDDED_METADATA, LENSFUN_DATABASE, ONLY_MANUAL_VIGNETTE),
        (lens::EMBEDDED_METADATA, lens::LENSFUN, lens::ONLY_VIGNETTE)
    );
    let Kind::Choice { choices, default } = schema.param("modify_flags").unwrap().kind else {
        panic!("modify_flags is a choice");
    };
    assert_eq!(choices.len(), CORRECTIONS.len());
    assert_eq!(default, ALL);
    for (index, (ours, theirs)) in CORRECTIONS.iter().zip(choices).enumerate() {
        // darktable's names, which the operation's words abbreviate.
        let words = |name: &str| name.replace("_and_", "_").replace("only_", "");
        assert_eq!(words(ours), *theirs, "option {index}");
    }
    assert_eq!(
        (ALL, DISTORTION_AND_VIGNETTING),
        (lens::ALL, lens::DISTORTION_VIGNETTING)
    );
    for image in photos() {
        assert!(check::switched_defaults(&LensCorrection, OPERATIONS, &image).is_empty());
    }
}

/// darktable's sliders (`src/iop/lens.cc`, the params at 118-160 and `gui_init`,
/// 4869-5110): `docs/tools/lens-correction.md`'s slider table. None has a soft range or an
/// offset, and the manual vignette's three a factor of 100.
#[test]
fn its_sliders_are_darktable_s() {
    let darktable = [
        DarktableSlider::new("distortion", (0.0, 2.0), 3),
        DarktableSlider::new("vignetting", (0.0, 2.0), 3),
        DarktableSlider::new("fine_tune_tca_red", (0.0, 2.0), 3),
        DarktableSlider::new("fine_tune_tca_blue", (0.0, 2.0), 3),
        DarktableSlider::new("image_scale", (0.1, 2.0), 4),
        DarktableSlider::new("scale", (0.1, 2.0), 3),
        DarktableSlider::new("tca_red", (0.99, 1.01), 5),
        DarktableSlider::new("tca_blue", (0.99, 1.01), 5),
        DarktableSlider::new("strength", (0.0, 1.0), 1).shown_as(100.0, 0.0),
        DarktableSlider::new("radius", (0.0, 1.0), 1).shown_as(100.0, 0.0),
        DarktableSlider::new("steepness", (0.0, 1.0), 1).shown_as(100.0, 0.0),
    ];
    let differences =
        crate::testing::slider_differences(&LensCorrection, &DEFINITION.defaults(), &darktable);
    assert!(differences.is_empty(), "{differences:#?}");
}

/// `reload_defaults`: Embedded metadata where the raw carries corrections, else Lensfun
/// database, and every correction but on a monochrome raw, which gets distortion and
/// vignetting. The operation's own defaults are the same for each photo.
#[test]
fn its_defaults_are_the_operation_s_for_the_photo() {
    for image in photos() {
        let defaults = LensCorrection.defaults(&image, &Base::new(OPERATIONS, &image));
        let theirs = lens::defaults(&image);
        let carries = recorded(&image).is_some();
        assert_eq!(
            defaults.choice("method"),
            if carries {
                EMBEDDED_METADATA
            } else {
                LENSFUN_DATABASE
            }
        );
        assert_eq!(
            Some(Value::Choice(defaults.choice("method"))),
            theirs.get("method")
        );
        assert_eq!(
            Some(Value::Choice(defaults.choice("corrections"))),
            theirs.get("modify_flags")
        );
        assert_eq!(
            defaults.choice("corrections"),
            if monochrome(&image) {
                DISTORTION_AND_VIGNETTING
            } else {
                ALL
            }
        );
    }
}

/// At its defaults it sets only its method, which plans its operation while it is on
/// (`planned_while_on`).
#[test]
fn at_its_defaults_it_sets_only_the_method() {
    for image in photos() {
        let base = Base::new(OPERATIONS, &image);
        let expected = vec![Setting::new(
            LENS,
            "method",
            Value::Choice(default_method(&image)),
        )];
        assert_eq!(
            LensCorrection.bind(&ToolValues::new(), &image, &base),
            expected
        );
        let defaults = LensCorrection.defaults(&image, &Base::new(OPERATIONS, &image));
        let set: Vec<(&str, ControlValue)> = CONTROLS
            .iter()
            .map(|c| (c.id, defaults.get(c.id).unwrap().clone()))
            .collect();
        assert_eq!(bind(&image, &set), expected);
    }
}

/// The method set to Embedded metadata.
fn embedded() -> Setting {
    Setting::new(LENS, "method", Value::Choice(EMBEDDED_METADATA))
}

#[test]
fn each_control_off_its_default_binds_its_parameter_as_it_is() {
    let image = recording(Some(sony()));
    for &(control, param) in &BOUND {
        let settings = bind(&image, &[(control, number(0.5))]);
        assert_eq!(
            settings,
            [embedded(), Setting::new(LENS, param, Value::Float(0.5))]
        );
    }
    // The corrections by their place among the operation's: darktable's order.
    for (index, expected) in [(0, 0), (2, 2), (5, 5), (7, 7)] {
        let settings = bind(&image, &[("corrections", ControlValue::Choice(index))]);
        assert_eq!(
            settings,
            [
                embedded(),
                Setting::new(LENS, "modify_flags", Value::Choice(expected))
            ]
        );
    }
    // On a raw with none, Embedded metadata written by hand over the photo's default, as an
    // edit from another photo holds it, binds nothing, so the photo renders without the tool
    // where the operation would refuse it; Lensfun database, the photo's default, binds its
    // method and the correction moved.
    let without = recording(None);
    let settings = bind(
        &without,
        &[("method", ControlValue::Choice(EMBEDDED_METADATA))],
    );
    assert_eq!(settings, []);
    let settings = bind(&without, &[("corrections", ControlValue::Choice(5))]);
    assert_eq!(
        settings,
        [
            Setting::new(LENS, "method", Value::Choice(LENSFUN_DATABASE)),
            Setting::new(LENS, "modify_flags", Value::Choice(5)),
        ]
    );
    // The manual vignette's three are set only by their controls.
    let every: Vec<(&str, ControlValue)> = FINE_TUNES.iter().map(|&c| (c, number(1.5))).collect();
    let settings = bind(&image, &every);
    assert!(settings.iter().all(|s| !s.param.starts_with("v_")));
    assert_eq!(settings.len(), FINE_TUNES.len() + 1);
}

/// Each manual vignette control off its default binds its parameter as the fraction
/// darktable stores, its percentage over 100, under every method that applies, and at its
/// default binds nothing; Only manual vignette binds it alone, none of the hidden Corrections
/// and Fine-tuning, and Lensfun database binds Corrections and the manual vignette, none of
/// the fine-tunes.
#[test]
fn each_manual_vignette_control_binds_its_fraction_under_every_method() {
    let image = recording(Some(sony()));
    for method in [EMBEDDED_METADATA, ONLY_MANUAL_VIGNETTE, LENSFUN_DATABASE] {
        let method_set = ("method", ControlValue::Choice(method));
        let method_default = Setting::new(LENS, "method", Value::Choice(method));
        for &(control, param) in &PERCENTAGES {
            let settings = bind(&image, &[method_set.clone(), (control, number(25.0))]);
            let expected = vec![
                method_default.clone(),
                Setting::new(LENS, param, Value::Float(0.25)),
            ];
            assert_eq!(settings, expected, "{control} under {method}");
            // At its default it writes nothing.
            let default = LensCorrection
                .defaults(&image, &Base::new(OPERATIONS, &image))
                .get(control)
                .unwrap()
                .clone();
            let settings = bind(&image, &[method_set.clone(), (control, default)]);
            assert_eq!(settings, std::slice::from_ref(&method_default));
        }
        // Everything set at once: Only manual vignette leaves Corrections and the fine-tunes
        // out, the embedded method binds all of them.
        let mut every = vec![method_set, ("corrections", ControlValue::Choice(5))];
        every.extend(FINE_TUNES.iter().map(|&c| (c, number(1.5))));
        every.extend(PERCENTAGES.iter().map(|&(c, _)| (c, number(80.0))));
        let params: Vec<&str> = bind(&image, &every).iter().map(|s| s.param).collect();
        let expected: &[&str] = match method {
            EMBEDDED_METADATA => &[
                "method",
                "modify_flags",
                "cor_dist_ft",
                "cor_vig_ft",
                "cor_ca_r_ft",
                "cor_ca_b_ft",
                "scale_md",
                "v_strength",
                "v_radius",
                "v_steepness",
            ],
            ONLY_MANUAL_VIGNETTE => &["method", "v_strength", "v_radius", "v_steepness"],
            _ => &[
                "method",
                "modify_flags",
                "v_strength",
                "v_radius",
                "v_steepness",
            ],
        };
        assert_eq!(params, expected, "method {method}");
    }
    // 100 % is the operation's top, and the fractions are exact: 0.5 for 50 %.
    let settings = bind(
        &image,
        &[("radius", number(100.0)), ("steepness", number(0.0))],
    );
    assert_eq!(
        settings,
        [
            embedded(),
            Setting::new(LENS, "v_radius", Value::Float(1.0)),
            Setting::new(LENS, "v_steepness", Value::Float(0.0)),
        ]
    );
}

/// The controls `rows` show while the tool's controls hold `values`, groups' rows among them,
/// as darktable's `gui_changed` shows its widgets.
fn shown(rows: &'static [Row], values: &Controls, out: &mut Vec<&'static str>) {
    for row in rows {
        match row {
            Row::When { control, is, rows } => {
                let found = DEFINITION.control(control).unwrap();
                if found.is_one_of(values.get(control).unwrap(), is) {
                    shown(rows, values, out);
                }
            }
            Row::Group(group) => shown(group.rows, values, out),
            _ => out.extend(row.controls()),
        }
    }
}

/// Only manual vignette hides Corrections and the method's own rows, which the other methods
/// show, and every method shows Manual vignette correction.
#[test]
fn only_manual_vignette_hides_corrections_and_fine_tuning() {
    let image = recording(Some(sony()));
    let page = |method: u32| {
        let mut values = LensCorrection.defaults(&image, &Base::new(OPERATIONS, &image));
        values.set("method", ControlValue::Choice(method));
        let mut out = Vec::new();
        shown(DEFINITION.tool.tabs[0].rows, &values, &mut out);
        out
    };
    let vignette = ["strength", "radius", "steepness"];
    let embedded = [
        "method",
        "corrections",
        "distortion",
        "vignetting",
        "fine_tune_tca_red",
        "fine_tune_tca_blue",
        "image_scale",
    ];
    let expected = |own: &[&'static str]| [own, &vignette].concat();
    assert_eq!(page(EMBEDDED_METADATA), expected(&embedded));
    // Lensfun's rows that are built: Camera model, Lens model, the line of Focal length,
    // Aperture and Distance, Target geometry, Scale, Mode and TCA override; its two sliders
    // show only while the override is on.
    let lensfun = [
        &embedded[..2],
        &[
            "camera_model",
            "lens_model",
            "focal_length",
            "aperture",
            "distance",
            "target_geometry",
            "scale",
            "mode",
            "tca_override",
        ],
    ]
    .concat();
    assert_eq!(page(LENSFUN_DATABASE), expected(&lensfun));
    assert_eq!(page(ONLY_MANUAL_VIGNETTE), expected(&embedded[..1]));
}

/// N5: Correction method lists Embedded metadata only on a raw that carries corrections,
/// and Lensfun database and Only manual vignette always; every other choice every option.
#[test]
fn the_method_lists_what_the_photo_has() {
    for image in photos() {
        let options = LensCorrection.options("method", &image);
        if recorded(&image).is_some() {
            assert_eq!(
                options,
                [
                    "embedded_metadata",
                    "lensfun_database",
                    "only_manual_vignette"
                ]
            );
        } else {
            assert_eq!(options, ["lensfun_database", "only_manual_vignette"]);
        }
        // The list holds the photo's default.
        let default = METHODS[LensCorrection
            .defaults(&image, &Base::new(OPERATIONS, &image))
            .choice("method") as usize];
        assert!(options.contains(&default), "{default}");
        assert_eq!(LensCorrection.options("corrections", &image), CORRECTIONS);
    }
}

/// Each of the three methods is a value of Correction method, and there is no fourth.
#[test]
fn each_of_the_three_methods_is_a_value_and_there_is_no_fourth() {
    let method = DEFINITION.control("method").unwrap();
    assert!(
        method
            .check(&ControlValue::Choice(EMBEDDED_METADATA))
            .is_ok()
    );
    assert!(
        method
            .check(&ControlValue::Choice(LENSFUN_DATABASE))
            .is_ok()
    );
    assert!(
        method
            .check(&ControlValue::Choice(ONLY_MANUAL_VIGNETTE))
            .is_ok()
    );
    assert!(method.check(&ControlValue::Choice(3)).is_err());
}

/// N6: darktable 5.8.0's `gui_changed` shows each fine-tune by the kind of corrections the
/// raw records, hides a DNG's without the opcode and leaves Olympus's and Panasonic's live;
/// the tool draws each whose correction the raw's data does not hold disabled, and every
/// fine-tune and Image scale on a raw that records none, where Lensfun database is the
/// default method; it hides none (decision 30).
#[test]
fn the_fine_tunes_follow_the_corrections_the_raw_records() {
    // The photo, then which of the four fine-tunes act on it.
    let table = [
        (Some(sony()), [true; 4]),
        (Some(fujifilm()), [true; 4]),
        (Some(dng(true, true)), [true, true, false, false]),
        (Some(dng(false, true)), [false, true, false, false]),
        (Some(dng(true, false)), [true, false, false, false]),
        (Some(dng(false, false)), [false; 4]),
        (Some(olympus(true)), [true, false, true, true]),
        (Some(olympus(false)), [true, false, false, false]),
        // Panasonic records distortion alone.
        (Some(panasonic()), [true, false, false, false]),
        // Lensfun database, the default there, has no fine-tunes.
        (None, [false; 4]),
    ];
    let controls = [
        "distortion",
        "vignetting",
        "fine_tune_tca_red",
        "fine_tune_tca_blue",
    ];
    for (correction, acts) in table {
        let image = recording(correction.clone());
        let values = LensCorrection.defaults(&image, &Base::new(OPERATIONS, &image));
        for (control, acts) in controls.iter().zip(acts) {
            assert_eq!(
                LensCorrection.available(control, &values, &image),
                acts,
                "{control} on {correction:?}"
            );
        }
        // Image scale acts under Embedded metadata, the default on a raw that records
        // corrections, Corrections and Correction method on every raw, and no row is hidden.
        let embedded = correction.is_some();
        for control in ["image_scale", "corrections", "method"] {
            assert_eq!(
                LensCorrection.available(control, &values, &image),
                embedded || control != "image_scale",
                "{control}"
            );
        }
        for control in CONTROLS.iter().map(|c| c.id) {
            assert!(LensCorrection.visible(control, &image), "{control}");
        }
    }
}

/// N8: a fine-tune whose correction Corrections leaves out can change nothing, so it is
/// disabled: Vignetting without vignetting, TCA red and blue without TCA, Distortion
/// without distortion and TCA, Image scale while Corrections is None; the method and
/// Corrections themselves always live.
#[test]
fn the_fine_tunes_are_disabled_where_corrections_leaves_theirs_out() {
    let image = recording(Some(sony()));
    let mut values = LensCorrection.defaults(&image, &Base::new(OPERATIONS, &image));
    // Each option's fine-tunes live, in FINE_TUNES' order: distortion, vignetting, TCA red,
    // TCA blue, Image scale.
    let live: [[bool; 5]; 8] = [
        [false, false, false, false, false],
        [true, true, true, true, true],
        [true, false, true, true, true],
        [true, true, false, false, true],
        [true, true, true, true, true],
        [true, false, false, false, true],
        [true, false, true, true, true],
        [false, true, false, false, true],
    ];
    for option in 0..CORRECTIONS.len() as u32 {
        values.set("corrections", ControlValue::Choice(option));
        for control in CONTROLS.iter().map(|c| c.id) {
            // The Lensfun method's controls act on nothing under Embedded metadata.
            let expected = !lensfun::LENSFUN_ONLY.contains(&control)
                && FINE_TUNES
                    .iter()
                    .position(|&fine| fine == control)
                    .is_none_or(|at| live[option as usize][at]);
            assert_eq!(
                LensCorrection.available(control, &values, &image),
                expected,
                "{control} with {}",
                CORRECTIONS[option as usize]
            );
        }
    }
}

/// While the method cannot apply, Embedded metadata on a raw that records none, every
/// control but the method is disabled and says why, a fine-tune of a correction the raw
/// lacks saying that first; on a raw that records corrections Embedded metadata applies,
/// and Lensfun database and Only manual vignette apply to every raw.
#[test]
fn every_control_but_the_method_is_disabled_while_the_method_cannot_apply() {
    let without = recording(None);
    let with = recording(Some(sony()));
    let mut lensfun = LensCorrection.defaults(&with, &Base::new(OPERATIONS, &with));
    lensfun.set("method", ControlValue::Choice(LENSFUN_DATABASE));
    let mut embedded = LensCorrection.defaults(&with, &Base::new(OPERATIONS, &with));
    embedded.set("method", ControlValue::Choice(EMBEDDED_METADATA));
    let mut only = LensCorrection.defaults(&with, &Base::new(OPERATIONS, &with));
    only.set("method", ControlValue::Choice(ONLY_MANUAL_VIGNETTE));
    for (image, values, applies) in [
        (
            &without,
            &LensCorrection.defaults(&without, &Base::new(OPERATIONS, &without)),
            true,
        ),
        (&without, &embedded, false),
        (&with, &lensfun, true),
        (&with, &embedded, true),
        (&with, &only, true),
        (&without, &only, true),
    ] {
        for control in CONTROLS.iter().map(|c| c.id) {
            let disabled = control != "method" && !applies;
            if disabled {
                assert!(
                    !LensCorrection.available(control, values, image),
                    "{control}"
                );
            }
            let why = LensCorrection.unavailable(control, values, image);
            let expected = if not_recorded(control, image) {
                Some("not_recorded")
            } else {
                disabled.then_some("method_not_applied")
            };
            assert_eq!(why, expected, "{control}");
        }
    }
}

/// A fine-tune the raw's data cannot move says so in its tooltip, and no other control does.
#[test]
fn a_fine_tune_of_a_correction_the_raw_does_not_hold_says_why() {
    // Embedded metadata chosen, which applies to each raw below.
    let values = LensCorrection.defaults(
        &recording(Some(sony())),
        &Base::new(OPERATIONS, &recording(Some(sony()))),
    );
    let controls = [
        "distortion",
        "vignetting",
        "fine_tune_tca_red",
        "fine_tune_tca_blue",
    ];
    for (correction, says) in [
        (olympus(false), [false, true, true, true]),
        (olympus(true), [false, true, false, false]),
        (panasonic(), [false, true, true, true]),
        (sony(), [false; 4]),
        (dng(true, true), [false, false, true, true]),
        (dng(false, false), [true; 4]),
    ] {
        let image = recording(Some(correction.clone()));
        for (control, says) in controls.iter().zip(says) {
            assert_eq!(
                LensCorrection.unavailable(control, &values, &image),
                says.then_some("not_recorded"),
                "{control} on {correction:?}"
            );
        }
    }
    for control in CONTROLS
        .iter()
        .map(|c| c.id)
        .filter(|id| !controls.contains(id))
    {
        let image = recording(Some(olympus(false)));
        assert_eq!(LensCorrection.unavailable(control, &values, &image), None);
    }
}

/// A photo whose method is Lensfun database, by default or by an edit from elsewhere, binds
/// the method and the controls the method owns, and its manual vignette's controls stay
/// live; Only manual vignette applies on the same photo. The Lensfun method's own binding
/// is held by `lensfun/tests.rs`.
#[test]
fn lensfun_database_binds_its_controls_on_every_photo() {
    let moved: [(&str, ControlValue); 6] = [
        ("method", ControlValue::Choice(LENSFUN_DATABASE)),
        ("corrections", ControlValue::Choice(5)),
        ("strength", number(25.0)),
        ("scale", number(0.8)),
        ("mode", ControlValue::Choice(1)),
        ("tca_override", ControlValue::Bool(true)),
    ];
    for image in photos() {
        let base = Base::new(OPERATIONS, &image);
        // The photo's default method, Lensfun database on a raw without corrections.
        assert_eq!(
            LensCorrection.bind(&ToolValues::new(), &image, &base),
            vec![Setting::new(
                LENS,
                "method",
                Value::Choice(default_method(&image))
            )]
        );
        // Every control moved with the method held binds the method and the controls it
        // owns.
        let mut values = ToolValues::new();
        for (control, value) in &moved {
            values.set(control, value.clone());
        }
        let values = values.off_defaults(&LensCorrection.defaults(&image, &base));
        let settings = LensCorrection.bind(&values, &image, &base);
        for param in [
            "method",
            "modify_flags",
            "v_strength",
            "scale",
            "inverse",
            "tca_override",
        ] {
            assert!(settings.iter().any(|set| set.param == param), "{param}");
        }
        // The page: the manual vignette's controls follow the method and the photo.
        let mut held = LensCorrection.defaults(&image, &base);
        held.set("method", ControlValue::Choice(LENSFUN_DATABASE));
        for control in CONTROLS.iter().map(|c| c.id) {
            if percentage(control).is_some() {
                assert!(
                    LensCorrection.available(control, &held, &image),
                    "{control}"
                );
                assert_eq!(
                    LensCorrection.unavailable(control, &held, &image),
                    None,
                    "{control}"
                );
            }
        }
        // Only manual vignette applies on the same photo, binding the manual vignette.
        let only = bind(
            &image,
            &[
                ("method", ControlValue::Choice(ONLY_MANUAL_VIGNETTE)),
                ("strength", number(25.0)),
            ],
        );
        assert_eq!(only.len(), 2, "{only:?}");
    }
}
