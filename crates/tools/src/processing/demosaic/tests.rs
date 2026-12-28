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
use apertrust_operations::demosaic as operation;
use apertrust_plugin::{Camera, Kind, Operation, Pattern};

use super::*;
use crate::check;
use crate::testing::DarktableSlider;

/// A raw's context with this colour filter pattern, or none.
fn raw(cfa: Option<Pattern<u32>>) -> ImageContext {
    let image = crate::testing::image();
    ImageContext {
        camera: Some(Camera {
            cfa,
            ..image.camera.clone().unwrap()
        }),
        ..image
    }
}

fn bayer() -> ImageContext {
    crate::testing::image()
}

fn x_trans() -> ImageContext {
    raw(Some(Pattern {
        width: 6,
        height: 6,
        values: vec![
            1, 1, 0, 1, 1, 2, 1, 1, 2, 1, 1, 0, 2, 0, 1, 0, 2, 1, 1, 1, 2, 1, 1, 0, 1, 1, 0, 1, 1,
            2, 0, 2, 1, 2, 0, 1,
        ],
    }))
}

/// A Bayer raw of four colours, darktable's Bayer4.
fn bayer4() -> ImageContext {
    raw(Some(Pattern {
        width: 2,
        height: 2,
        values: vec![0, 1, 3, 2],
    }))
}

/// Every kind of image the tool meets: a Bayer raw, an X-Trans raw, two Bayer4 raws,
/// the second's four colours in a 2×4 pattern, a raw with no colour filters and an
/// image that is not a raw.
fn images() -> [ImageContext; 6] {
    [
        bayer(),
        x_trans(),
        bayer4(),
        raw(Some(Pattern {
            width: 2,
            height: 4,
            values: vec![0, 1, 3, 2, 1, 0, 2, 3],
        })),
        raw(None),
        ImageContext::full(8, 8),
    ]
}

fn bind(set: &[(&str, ControlValue)], image: &ImageContext) -> Vec<Setting> {
    let mut values = ToolValues::new();
    for (control, value) in set {
        values.set(control, value.clone());
    }
    let values = values.off_defaults(&Demosaic.defaults(image, &Base::new(OPERATIONS, image)));
    Demosaic.bind(&values, image, &Base::new(OPERATIONS, image))
}

fn chosen(name: &str) -> ControlValue {
    ControlValue::Choice(method(name))
}

#[test]
fn the_definition_holds_and_its_binding_sweeps_inside_the_schema() {
    DEFINITION.check().unwrap();
    let (accepted, rejected) = check::accept(&[&Demosaic], OPERATIONS);
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(accepted.len(), 1);
    for image in images() {
        let problems = check::sweep(&Demosaic, OPERATIONS, &image);
        assert!(problems.is_empty(), "{problems:?}");
    }
}

/// The operation's parameter each control binds, darktable's names.
fn param_of(control: &str) -> &'static str {
    match control {
        METHOD => METHOD_PARAM,
        "edge_threshold" => "median_thrs",
        "dual_threshold" => "dual_thrs",
        "colour_smoothing" => "color_smoothing",
        "match_greens" => "green_eq",
        "capture_sharpen" => "cs_enabled",
        "iterations" => "cs_iter",
        "radius" => "cs_radius",
        "contrast_sensitivity" => "cs_thrs",
        "corner_boost" => "cs_boost",
        "sharp_centre" => "cs_center",
        "lmmse_refine" => "lmmse_refine",
        other => panic!("{other} is no control of demosaic"),
    }
}

#[test]
fn its_controls_are_darktable_s_in_gui_init_s_order() {
    let shown: Vec<&str> = DEFINITION
        .rows()
        .flat_map(|row| row.controls().iter().copied())
        .collect();
    let order = [
        METHOD,
        "dual_threshold",
        "edge_threshold",
        "lmmse_refine",
        "colour_smoothing",
        "match_greens",
        "capture_sharpen",
        "iterations",
        "radius",
        "contrast_sensitivity",
        "corner_boost",
        "sharp_centre",
    ];
    assert_eq!(shown, order);
    let controls: Vec<&str> = CONTROLS.iter().map(|c| c.id).collect();
    assert_eq!(controls, order);
    // Capture sharpening's five in darktable's collapsible section.
    let group = DEFINITION.rows().find_map(|row| match row {
        Row::Group(group) => Some((group.id, group.kind, group.rows.len())),
        _ => None,
    });
    assert_eq!(
        group,
        Some(("capture_sharpen_controls", GroupKind::Collapsible, 5))
    );
}

#[test]
fn it_owns_every_parameter_of_the_operation_with_its_ranges_and_defaults() {
    let schema = operation::Demosaic.schema();
    let owned: Vec<&str> = OWNS.iter().map(|owned| owned.param).collect();
    let params: Vec<&str> = schema.params.iter().map(|param| param.name).collect();
    assert_eq!(owned, params);
    // Each control is its parameter: the same range, and the same default but for
    // the method's, the photo's, and sharp centre in percent.
    for control in &CONTROLS {
        let param = schema.param(param_of(control.id)).unwrap();
        match (control.kind, param.kind) {
            (
                ControlKind::Number {
                    min, max, default, ..
                },
                Kind::Float {
                    min: low,
                    max: high,
                    default: theirs,
                },
            ) => {
                let factor = if control.id == "sharp_centre" {
                    100.0
                } else {
                    1.0
                };
                let ours = (min / factor, max / factor, default / factor);
                assert_eq!(ours, (low, high, theirs), "{}", control.id);
            }
            (
                ControlKind::Number {
                    min, max, default, ..
                },
                Kind::Int {
                    min: low,
                    max: high,
                    default: theirs,
                },
            ) => assert_eq!(
                (min, max, default),
                (low as f32, high as f32, theirs as f32),
                "{}",
                control.id
            ),
            (ControlKind::Choice { options, .. }, Kind::Choice { choices, .. }) => {
                assert_eq!(options.len(), choices.len(), "{}", control.id);
            }
            (ControlKind::Bool { default }, Kind::Bool { default: theirs }) => {
                assert_eq!(default, theirs, "{}", control.id);
            }
            (ours, theirs) => panic!("{}: {ours:?} against {theirs:?}", control.id),
        }
    }
    // Each option the operation's choice of the same name, or at the same place.
    let choices = |param: &str| match schema.param(param).unwrap().kind {
        Kind::Choice { choices, .. } => choices,
        _ => unreachable!(),
    };
    assert_eq!(
        choices("color_smoothing"),
        ["off", "once", "twice", "three", "four", "five"]
    );
    assert_eq!(choices("green_eq"), ["no", "local", "full", "both"]);
    assert_eq!(choices("lmmse_refine")[..2], REFINE[..2]);
    assert_eq!(choices(METHOD_PARAM), OPERATION_METHODS);
    let mut ours = OPERATION_CHOICES.to_vec();
    ours.sort_unstable();
    let mut theirs = OPERATION_METHODS.to_vec();
    theirs.sort_unstable();
    assert_eq!(ours, theirs);
}

#[test]
fn its_defaults_are_the_operation_s_for_the_photo() {
    for image in images() {
        let base = Base::new(OPERATIONS, &image);
        let defaults = Demosaic.defaults(&image, &Base::new(OPERATIONS, &image));
        let Some(Value::Choice(theirs)) = base.get(DEMOSAIC, METHOD_PARAM) else {
            panic!("the method is a choice");
        };
        assert_eq!(
            OPERATION_CHOICES[defaults.choice(METHOD) as usize],
            OPERATION_METHODS[theirs as usize]
        );
        for control in &CONTROLS[1..] {
            let theirs = base.get(DEMOSAIC, param_of(control.id)).unwrap();
            let ours = defaults.get(control.id).unwrap();
            let same = match (ours, &theirs) {
                (ControlValue::Number(v), Value::Float(w)) if control.id == "sharp_centre" => {
                    *v == w * 100.0
                }
                (ControlValue::Number(v), Value::Float(w)) => v == w,
                (ControlValue::Number(v), Value::Int(w)) => *v == *w as f32,
                (ControlValue::Choice(v), Value::Choice(w)) => v == w,
                (ControlValue::Bool(v), Value::Bool(w)) => v == w,
                _ => false,
            };
            assert!(same, "{}: {ours:?} against {theirs:?}", control.id);
        }
    }
    // darktable's `reload_defaults`: RCD for a Bayer sensor, Markesteijn 1-pass for an
    // X-Trans one, by darktable's values.
    let darktable = |image: &ImageContext| {
        let name = OPERATION_CHOICES[Demosaic
            .defaults(image, &Base::new(OPERATIONS, image))
            .choice(METHOD) as usize];
        operation::METHODS.iter().find(|m| m.0 == name).unwrap().1
    };
    assert_eq!(darktable(&bayer()), 5);
    assert_eq!(darktable(&x_trans()), 1025);
}

#[test]
fn at_its_defaults_it_sets_nothing() {
    for image in images() {
        let base = Base::new(OPERATIONS, &image);
        assert!(Demosaic.bind(&ToolValues::new(), &image, &base).is_empty());
        let defaults = Demosaic.defaults(&image, &Base::new(OPERATIONS, &image));
        let written: Vec<(&str, ControlValue)> = CONTROLS
            .iter()
            .map(|c| (c.id, defaults.get(c.id).unwrap().clone()))
            .collect();
        assert!(bind(&written, &image).is_empty());
    }
}

#[test]
fn the_method_writes_the_operation_s_choice_by_its_name() {
    // The other sensor's method, which the operation falls back from, as darktable's
    // `commit_params` does.
    assert_eq!(
        bind(&[(METHOD, chosen("markesteijn_1_pass"))], &bayer()),
        [Setting::new(DEMOSAIC, METHOD_PARAM, Value::Choice(9))]
    );
    assert_eq!(
        bind(&[(METHOD, chosen("rcd"))], &x_trans()),
        [Setting::new(DEMOSAIC, METHOD_PARAM, Value::Choice(5))]
    );
    // Every method by its name, whatever the photo.
    for (name, choice) in METHODS.into_iter().zip(OPERATION_CHOICES) {
        let settings = bind(&[(METHOD, chosen(name))], &raw(None));
        let written = settings.iter().map(|s| match s.value {
            Value::Choice(i) => OPERATION_METHODS[i as usize],
            _ => unreachable!(),
        });
        let expected: &[&str] = if name == "monochrome" { &[] } else { &[choice] };
        assert_eq!(written.collect::<Vec<_>>(), expected);
    }
}

#[test]
fn what_is_not_ported_takes_only_its_default() {
    let unported: Vec<&str> = CONTROLS
        .iter()
        .filter(|control| control.unported)
        .map(|control| control.id)
        .collect();
    assert_eq!(
        unported,
        [
            "dual_threshold",
            "edge_threshold",
            "lmmse_refine",
            "capture_sharpen",
            "iterations",
            "radius",
            "contrast_sensitivity",
            "corner_boost",
            "sharp_centre",
        ]
    );
    for control in CONTROLS.iter().filter(|control| control.unported) {
        assert_eq!(control.check(&control.default()), Ok(()));
    }
    let cs = DEFINITION.control("capture_sharpen").unwrap();
    assert!(cs.check(&ControlValue::Bool(true)).is_err());
    // Of the methods, RCD and Markesteijn 1-pass; colour smoothing and match greens
    // only while disabled.
    let method = DEFINITION.control(METHOD).unwrap();
    let ported: Vec<&str> = METHODS
        .into_iter()
        .filter(|&m| method.check(&chosen(m)).is_ok())
        .collect();
    assert_eq!(ported, ["rcd", "markesteijn_1_pass"]);
    for (control, options) in [("colour_smoothing", 6), ("match_greens", 4)] {
        let control = DEFINITION.control(control).unwrap();
        assert!(control.check(&ControlValue::Choice(0)).is_ok());
        for i in 1..options {
            assert!(control.check(&ControlValue::Choice(i)).is_err());
        }
    }
}

#[test]
fn every_control_can_act_on_a_raw_and_none_on_an_image_that_is_not_one() {
    for image in images() {
        let mut values = Demosaic.defaults(&image, &Base::new(OPERATIONS, &image));
        for method in ["rcd", "markesteijn_1_pass"] {
            values.set(METHOD, chosen(method));
            for control in &CONTROLS {
                let available = Demosaic.available(control.id, &values, &image);
                assert_eq!(available, image.camera.is_some(), "{}", control.id);
            }
        }
    }
}

/// D5's lists (decision 30): each sensor's methods as darktable's combobox for it
/// lists them, in `gui_init`'s order, holding the photo's default; every method listed
/// for some sensor; and the method a monochrome sensor's one, so unavailable there.
#[test]
fn d5_each_sensor_lists_darktable_s_methods() {
    let lists = |image: &ImageContext| Demosaic.options(METHOD, image);
    let bayer_methods = [
        "ppg",
        "amaze",
        "vng4",
        "rcd",
        "lmmse",
        "rcd_dual",
        "amaze_dual",
        "passthrough",
        "photosite_colour",
    ];
    assert_eq!(lists(&bayer()), bayer_methods);
    assert_eq!(lists(&ImageContext::full(8, 8)), bayer_methods);
    assert_eq!(
        lists(&x_trans()),
        [
            "vng",
            "markesteijn_1_pass",
            "markesteijn_3_pass",
            "frequency_domain_chroma",
            "markesteijn_3_pass_dual",
            "passthrough_x_trans",
            "photosite_colour_x_trans",
        ]
    );
    assert_eq!(
        lists(&bayer4()),
        ["vng4", "passthrough", "photosite_colour"]
    );
    assert_eq!(lists(&raw(None)), ["monochrome"]);
    let method = DEFINITION.control(METHOD).unwrap();
    for image in images() {
        let default = Demosaic
            .defaults(&image, &Base::new(OPERATIONS, &image))
            .get(METHOD)
            .unwrap()
            .clone();
        assert_eq!(check::listed(method, &lists(&image), &default), None);
        let alone = check::lists_only(method, &lists(&image), &default);
        assert_eq!(
            alone,
            image.camera.as_ref().is_some_and(|c| c.cfa.is_none())
        );
    }
    for name in METHODS {
        assert!(
            images().iter().any(|image| lists(image).contains(&name)),
            "{name}"
        );
    }
    // Every other choice lists every option.
    for control in ["lmmse_refine", "colour_smoothing", "match_greens"] {
        assert_eq!(
            Demosaic.options(control, &x_trans()),
            Demosaic
                .definition()
                .control(control)
                .map_or(Vec::new(), |c| {
                    match c.kind {
                        ControlKind::Choice { options, .. } => options.to_vec(),
                        _ => Vec::new(),
                    }
                })
        );
    }
    assert!(Demosaic.options("dual_threshold", &bayer()).is_empty());
}

/// The controls `rows` show while the tool holds `values`, as a panel shows them:
/// a mode's rows only for its values, a group's whatever it holds.
fn shown(rows: &[Row], values: &Controls, into: &mut Vec<&'static str>) {
    for row in rows {
        if let Row::When { control, is, rows } = row {
            let control = DEFINITION.control(control).unwrap();
            if control.is_one_of(values.get(control.id).unwrap(), is) {
                shown(rows, values, into);
            }
            continue;
        }
        into.extend(row.controls().iter().copied());
        shown(row.rows(), values, into);
    }
}

#[test]
fn d5_its_rows_follow_the_method_as_darktable_s_gui_changed_shows_them() {
    // darktable's `gui_changed` for the method's sensor: `bayer`, `xtrans` and the
    // true monochrome follow from the method; a Bayer4 sensor's VNG4 reads as a
    // Bayer one's, which Apertrust's decoder does not open.
    let bayer_methods = &METHODS[..9];
    for (i, &name) in METHODS.iter().enumerate() {
        let mono = name == "monochrome";
        let xtrans = (9..16).contains(&i);
        let passing = name.contains("passthrough") || name.contains("photosite");
        let dual = name.ends_with("_dual");
        let expected: Vec<&str> = [
            (METHOD, true),
            ("dual_threshold", dual),
            ("edge_threshold", name == "ppg"),
            ("lmmse_refine", name == "lmmse"),
            ("colour_smoothing", !passing && !dual && !mono),
            (
                "match_greens",
                !passing && !xtrans && !mono && bayer_methods.contains(&name),
            ),
            ("capture_sharpen", !passing),
        ]
        .into_iter()
        .filter_map(|(control, shows)| shows.then_some(control))
        .collect();
        let mut values = Demosaic.defaults(&bayer(), &Base::new(OPERATIONS, &bayer()));
        values.set(METHOD, chosen(name));
        let mut got = Vec::new();
        shown(DEFINITION.tool.tabs[0].rows, &values, &mut got);
        assert_eq!(got, expected, "{name}");
        // Capture sharpen on shows its controls, but where the method has none.
        values.set("capture_sharpen", ControlValue::Bool(true));
        let mut on = Vec::new();
        shown(DEFINITION.tool.tabs[0].rows, &values, &mut on);
        let group = [
            "iterations",
            "radius",
            "contrast_sensitivity",
            "corner_boost",
            "sharp_centre",
        ];
        let more = if passing { 0 } else { group.len() };
        assert_eq!(on.len(), got.len() + more, "{name}");
    }
}

/// darktable's demosaic sliders (`src/iop/demosaic.c`, the params and
/// `gui_init`), in its parameters' units: `docs/tools/demosaic.md`'s slider table.
/// None has a soft range; sharp centre's "%" multiplies by 100, its range within ±10.
const DARKTABLE: [DarktableSlider; 7] = [
    DarktableSlider::new("dual_threshold", (0.0, 1.0), 2),
    DarktableSlider::new("edge_threshold", (0.0, 1.0), 3),
    DarktableSlider::whole("iterations", (1.0, 25.0)),
    DarktableSlider::new("radius", (0.0, 1.5), 2),
    DarktableSlider::new("contrast_sensitivity", (0.0, 1.0), 2),
    DarktableSlider::new("corner_boost", (0.0, 1.5), 2),
    DarktableSlider::new("sharp_centre", (0.0, 1.0), 0).shown_as(100.0, 0.0),
];

#[test]
fn its_sliders_are_darktable_s() {
    let differences =
        crate::testing::slider_differences(&Demosaic, &DEFINITION.defaults(), &DARKTABLE);
    assert!(differences.is_empty(), "{differences:#?}");
}
