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
use apertrust_plugin::{ExifLens, Kind, Operation, Value};

use super::*;
use crate::definition::{ComputeEnd, ControlKind, End, LineStart};
use crate::{Base, ProcessingTool, check};

use super::super::{EMBEDDED_METADATA, LENSFUN_DATABASE, LensCorrection, ONLY_MANUAL_VIGNETTE};

/// A colour raw's context with the camera's EXIF `exif`, its focal length and crop factor.
fn photo(exif: ExifLens, focal_length: f32, crop_factor: f32) -> ImageContext {
    let mut image = crate::testing::image();
    let camera = image.camera.as_mut().unwrap();
    camera.exif_lens = exif;
    camera.focal_length = focal_length;
    camera.crop_factor = crop_factor;
    image
}

/// A monochrome raw's context.
fn monochrome_raw() -> ImageContext {
    let mut image = crate::testing::image();
    image.camera.as_mut().unwrap().cfa = None;
    image
}

fn lensfun_method() -> Setting {
    Setting::new(LENS, "method", Value::Choice(LENSFUN_DATABASE))
}

/// The controls of `lens` as `set` moves them from the tool's defaults for `image`, method
/// Lensfun database whatever the photo's default, bound.
fn bind_under(
    method: u32,
    image: &ImageContext,
    set: &[(&'static str, ControlValue)],
) -> Vec<Setting> {
    let mut values = ToolValues::new();
    values.set("method", ControlValue::Choice(method));
    for (control, value) in set {
        values.set(control, value.clone());
    }
    let values =
        values.off_defaults(&LensCorrection.defaults(image, &Base::new(OPERATIONS, image)));
    LensCorrection.bind(&values, image, &Base::new(OPERATIONS, image))
}

fn bound(image: &ImageContext, set: &[(&'static str, ControlValue)]) -> Vec<Setting> {
    bind_under(LENSFUN_DATABASE, image, set)
}

/// The tool's values for `image` with the method Lensfun database and `set` on top.
fn values_of(image: &ImageContext, set: &[(&'static str, ControlValue)]) -> Controls {
    let mut values = LensCorrection.defaults(image, &Base::new(OPERATIONS, image));
    values.set("method", ControlValue::Choice(LENSFUN_DATABASE));
    for (control, value) in set {
        values.set(control, value.clone());
    }
    values
}

/// The text control `control` holds.
fn text<'a>(values: &'a Controls, control: &str) -> Option<&'a str> {
    match values.get(control) {
        Some(ControlValue::Text(text)) => Some(text),
        _ => None,
    }
}

/// The rows of Lensfun database that show while `values` hold, as the page shows them.
fn shown(values: &Controls) -> Vec<&'static str> {
    fn walk(rows: &'static [Row], values: &Controls, out: &mut Vec<&'static str>) {
        for row in rows {
            match row {
                Row::When { control, is, rows } => {
                    let found = DEFINITION.control(control).unwrap();
                    if found.is_one_of(values.get(control).unwrap(), is) {
                        walk(rows, values, out);
                    }
                }
                Row::Group(group) => walk(group.rows, values, out),
                _ => out.extend(row.controls()),
            }
        }
    }
    let mut out = Vec::new();
    walk(&ROWS, values, &mut out);
    out
}

/// A choice's options are the operation's choices by place, darktable's names where the
/// operation shortens them, and each option's mapping row gives that place.
#[test]
fn the_choices_are_the_operation_s_by_place() {
    let schema = Lens.schema();
    let Kind::Choice { choices, .. } = schema.param("target_geom").unwrap().kind else {
        panic!("target_geom is a choice");
    };
    assert_eq!(choices, lens::TARGET_GEOMS);
    // "unknown", which no option stands for, comes first.
    assert_eq!(TARGET_GEOMETRIES.len() + 1, choices.len());
    let image = photo(ExifLens::default(), 0.0, 0.0);
    for (index, option) in TARGET_GEOMETRIES.iter().enumerate() {
        // The operation's names are darktable's short ones: "equisolid", "thoby".
        assert!(
            option.starts_with(choices[index + 1]),
            "{option} against {}",
            choices[index + 1]
        );
        assert_eq!(
            bound(
                &image,
                &[("target_geometry", ControlValue::Choice(index as u32))]
            ),
            if index == 0 {
                // The photo's own target geometry is rectilinear.
                vec![lensfun_method()]
            } else {
                vec![
                    lensfun_method(),
                    Setting::new(LENS, "target_geom", Value::Choice(index as u32 + 1)),
                ]
            },
            "{option}"
        );
    }
    assert_eq!(
        lens::RECTILINEAR,
        1,
        "the tool's default option is the first"
    );
    assert_eq!(MODES, lens::MODES);
    let Kind::Choice { choices, default } = schema.param("inverse").unwrap().kind else {
        panic!("inverse is a choice");
    };
    assert_eq!((choices, default), (lens::MODES.as_slice(), lens::CORRECT));
    for (index, option) in MODES.iter().enumerate() {
        assert_eq!(
            bound(&image, &[("mode", ControlValue::Choice(index as u32))]),
            if index == 0 {
                vec![lensfun_method()]
            } else {
                vec![
                    lensfun_method(),
                    Setting::new(LENS, "inverse", Value::Choice(index as u32)),
                ]
            },
            "{option}"
        );
    }
}

/// Scale, TCA red and TCA blue take the operation's range and default, and 3 and 5
/// decimals, darktable's; the names and the crop factor take its text and number kinds.
#[test]
fn its_numbers_and_names_are_the_operation_s() {
    let schema = Lens.schema();
    for (control, param) in [
        ("scale", "scale"),
        ("tca_red", "tca_r"),
        ("tca_blue", "tca_b"),
    ] {
        let ControlKind::Number {
            min, max, default, ..
        } = DEFINITION.control(control).unwrap().kind
        else {
            panic!("{control} is a number");
        };
        let Kind::Float {
            min: low,
            max: high,
            default: theirs,
        } = schema.param(param).unwrap().kind
        else {
            panic!("{param} is a float");
        };
        assert_eq!((min, max, default), (low, high, theirs), "{control}");
    }
    for (control, param) in [("camera_model", "camera"), ("lens_model", "lens")] {
        let ControlKind::Text { default, max_bytes } = DEFINITION.control(control).unwrap().kind
        else {
            panic!("{control} is a text");
        };
        assert_eq!(
            schema.param(param).unwrap().kind,
            Kind::Text { default, max_bytes }
        );
        assert_eq!(max_bytes, NAME_BYTES);
    }
    assert_eq!(
        schema.param("tca_override").unwrap().kind,
        Kind::Bool { default: false }
    );
    assert_eq!(LENSFUN_AUTOSCALE, lens::LENSFUN_AUTOSCALE);
}

/// Every control of the Lensfun method has one mapping row to a parameter of `lens`, a text
/// control one as it is (what a follow write is found by), and the rows are those the
/// definition's `check` accepts.
#[test]
fn each_control_has_a_mapping_row_to_the_operation() {
    assert_eq!(MAPPING.len(), LENSFUN_ONLY.len());
    for control in LENSFUN_ONLY {
        let rows: Vec<_> = MAPPING
            .iter()
            .filter(|row| row.control == control)
            .collect();
        assert_eq!(rows.len(), 1, "{control}");
        assert_eq!(rows[0].param.operation, LENS, "{control}");
        assert!(
            Lens.schema().param(rows[0].param.param).is_some(),
            "{control}"
        );
    }
    for control in ["camera_model", "lens_model"] {
        let row = MAPPING.iter().find(|row| row.control == control).unwrap();
        assert!(matches!(row.map, Map::Same), "{control}");
    }
    DEFINITION.check().unwrap();
}

/// The page under Lensfun database, in darktable's `gui_init` order: Camera model, Lens
/// model, the line of Focal length, Aperture and Distance, Target geometry, Scale, Mode,
/// TCA override, and its two sliders only while the override is on; nothing of it under
/// another method.
#[test]
fn its_rows_follow_darktable_s_order_and_tca_shows_only_while_the_override_is_on() {
    let image = photo(ExifLens::default(), 0.0, 0.0);
    let plain = [
        "camera_model",
        "lens_model",
        "focal_length",
        "aperture",
        "distance",
        "target_geometry",
        "scale",
        "mode",
        "tca_override",
    ];
    assert_eq!(shown(&values_of(&image, &[])), plain);
    assert_eq!(
        shown(&values_of(
            &image,
            &[("tca_override", ControlValue::Bool(true))]
        )),
        [&plain[..], &["tca_red", "tca_blue"]].concat()
    );
    // The override's sliders hold their values while it is off, and show again with it.
    assert_eq!(
        shown(&values_of(
            &image,
            &[
                ("tca_red", ControlValue::Number(1.001)),
                ("tca_override", ControlValue::Bool(false))
            ]
        )),
        plain
    );
    // Under another method the rows are not on the page (`Row::When` of the method).
    let lensfun_rows = |method: u32| {
        let mut values = LensCorrection.defaults(&image, &Base::new(OPERATIONS, &image));
        values.set("method", ControlValue::Choice(method));
        let mut out = Vec::new();
        let mut stack: Vec<&'static [Row]> = vec![DEFINITION.tool.tabs[0].rows];
        while let Some(rows) = stack.pop() {
            for row in rows {
                match row {
                    Row::When { control, is, rows } => {
                        let found = DEFINITION.control(control).unwrap();
                        if found.is_one_of(values.get(control).unwrap(), is) {
                            stack.push(rows);
                        }
                    }
                    Row::Group(group) => stack.push(group.rows),
                    _ => out.extend(row.controls()),
                }
            }
        }
        out.into_iter()
            .filter(|c| LENSFUN_ONLY.contains(c))
            .collect::<Vec<_>>()
    };
    assert_eq!(lensfun_rows(LENSFUN_DATABASE), plain);
    assert!(lensfun_rows(EMBEDDED_METADATA).is_empty());
    assert!(lensfun_rows(ONLY_MANUAL_VIGNETTE).is_empty());
    // The controls with no row are the ones `kept` names, none of them shown.
    for control in KEPT {
        assert!(!plain.contains(&control));
        assert!(DEFINITION.kept.contains(&control), "{control}");
    }
}

/// Each control off its default binds its parameter as it is, under Lensfun database and
/// under no other method; at its default it binds nothing but the method.
#[test]
fn each_control_off_its_default_binds_its_parameter_under_lensfun_database_alone() {
    let image = photo(ExifLens::default(), 0.0, 0.0);
    let moved: [(&str, ControlValue, &str, Value); 12] = [
        (
            "camera_model",
            ControlValue::Text("EOS R".into()),
            "camera",
            Value::Text("EOS R".into()),
        ),
        (
            "lens_model",
            ControlValue::Text("RF 24-70".into()),
            "lens",
            Value::Text("RF 24-70".into()),
        ),
        (
            "crop_factor",
            ControlValue::Number(1.6),
            "crop",
            Value::Float(1.6),
        ),
        (
            "focal_length",
            ControlValue::Number(35.0),
            "focal",
            Value::Float(35.0),
        ),
        (
            "aperture",
            ControlValue::Number(2.8),
            "aperture",
            Value::Float(2.8),
        ),
        (
            "distance",
            ControlValue::Number(3.0),
            "distance",
            Value::Float(3.0),
        ),
        (
            "target_geometry",
            ControlValue::Choice(1),
            "target_geom",
            Value::Choice(2),
        ),
        (
            "scale",
            ControlValue::Number(0.8),
            "scale",
            Value::Float(0.8),
        ),
        ("mode", ControlValue::Choice(1), "inverse", Value::Choice(1)),
        (
            "tca_override",
            ControlValue::Bool(true),
            "tca_override",
            Value::Bool(true),
        ),
        (
            "tca_red",
            ControlValue::Number(1.002),
            "tca_r",
            Value::Float(1.002),
        ),
        (
            "tca_blue",
            ControlValue::Number(0.998),
            "tca_b",
            Value::Float(0.998),
        ),
    ];
    for (control, value, param, bound_as) in moved {
        assert_eq!(
            bound(&image, &[(control, value.clone())]),
            [lensfun_method(), Setting::new(LENS, param, bound_as)],
            "{control} under Lensfun database"
        );
        for method in [EMBEDDED_METADATA, ONLY_MANUAL_VIGNETTE] {
            let settings = bind_under(method, &image, &[(control, value.clone())]);
            assert!(
                settings.iter().all(|setting| setting.param != param),
                "{control} under method {method}: {settings:?}"
            );
        }
    }
    assert_eq!(bound(&image, &[]), [lensfun_method()]);
}

/// The method's own corrections (correct or distort, Corrections) and the manual vignette
/// bind together under Lensfun database; the embedded method's fine-tunes do not.
#[test]
fn the_shared_corrections_and_the_manual_vignette_bind_with_the_lensfun_controls() {
    let image = photo(ExifLens::default(), 0.0, 0.0);
    let settings = bound(
        &image,
        &[
            ("corrections", ControlValue::Choice(2)),
            ("mode", ControlValue::Choice(1)),
            ("strength", ControlValue::Number(50.0)),
            ("distortion", ControlValue::Number(1.5)),
        ],
    );
    assert_eq!(
        settings,
        [
            lensfun_method(),
            Setting::new(LENS, "modify_flags", Value::Choice(2)),
            Setting::new(LENS, "inverse", Value::Choice(1)),
            Setting::new(LENS, "v_strength", Value::Float(0.5)),
        ]
    );
}

/// With no operation's defaults to read, the photo's own values of the Lensfun controls are
/// the EXIF's as `reload_defaults` reads them: the model, the sanitized lens, the crop
/// factor, the focal length, the aperture and the focus distance, 1000 m where it records
/// none.
#[test]
fn its_defaults_are_the_exif_s() {
    let exif = ExifLens {
        maker: "Canon".into(),
        model: "Canon EOS R5".into(),
        lens: "RF24-70mm F2.8 L IS USM".into(),
        aperture: 2.8,
        focus_distance: 4.5,
    };
    let mut defaults = Controls::new();
    super::defaults(
        &mut defaults,
        &photo(exif.clone(), 50.0, 1.0),
        &Base::default(),
    );
    assert_eq!(text(&defaults, "camera_model"), Some("Canon EOS R5"));
    assert_eq!(
        text(&defaults, "lens_model"),
        Some("RF24-70mm F2.8 L IS USM")
    );
    for (control, expected) in [
        ("crop_factor", 1.0),
        ("focal_length", 50.0),
        ("aperture", 2.8),
        ("distance", 4.5),
    ] {
        assert_eq!(defaults.number(control), expected, "{control}");
    }
    // A photo recording no distance, or a non-finite one, gets 1000 m; no camera, nothing.
    for focus_distance in [0.0, f32::NAN, f32::INFINITY] {
        let mut defaults = Controls::new();
        let exif = ExifLens {
            focus_distance,
            ..exif.clone()
        };
        super::defaults(&mut defaults, &photo(exif, 50.0, 1.0), &Base::default());
        assert_eq!(
            defaults.number("distance"),
            DISTANCE_MAX,
            "{focus_distance}"
        );
    }
    let mut defaults = Controls::new();
    super::defaults(&mut defaults, &ImageContext::full(8, 8), &Base::default());
    assert_eq!(text(&defaults, "camera_model"), Some(""));
    assert_eq!(text(&defaults, "lens_model"), Some(""));
    assert_eq!(defaults.number("focal_length"), 0.0);
    assert_eq!(defaults.number("distance"), DISTANCE_MAX);
    // The tool's defaults for a camera and a lens the database does not list bind the
    // operation's: nothing but the method.
    let exif = ExifLens {
        maker: "Apertrust".into(),
        model: "Apertrust Test Camera".into(),
        lens: "Apertrust 50mm".into(),
        ..exif
    };
    let image = photo(exif, 50.0, 1.0);
    assert_eq!(bound(&image, &[]), [lensfun_method()]);
    let problems = check::switched_defaults(&LensCorrection, OPERATIONS, &image);
    assert!(problems.is_empty(), "{problems:?}");
}

/// Where `base` holds the operation's defaults, the camera's and the lens's names, the crop
/// factor, the target geometry and the scale are the operation's, mapped back through the
/// binding; the three fields stay the EXIF's. A lens of unknown type, target geometry 0,
/// which no option holds, leaves Rectilinear (decision 173).
#[test]
fn its_defaults_read_the_operation_s_where_base_holds_them() {
    let exif = ExifLens {
        maker: "Sony".into(),
        model: "DSC-RX100M3".into(),
        lens: String::new(),
        aperture: 5.6,
        focus_distance: 0.0,
    };
    let image = photo(exif, 8.8, 2.7);
    let mut own = lens::defaults(&image);
    for (param, value) in [
        ("camera", Value::Text("Operation camera".into())),
        ("lens", Value::Text("Operation lens".into())),
        ("crop", Value::Float(2.5)),
        ("target_geom", Value::Choice(2)),
        ("scale", Value::Float(1.25)),
        ("focal", Value::Float(20.0)),
        ("aperture", Value::Float(2.0)),
        ("distance", Value::Float(3.0)),
    ] {
        own.set(param, value);
    }
    let base = |own: &ParamValues| Base(std::collections::BTreeMap::from([(LENS, own.clone())]));
    let defaults = LensCorrection.defaults(&image, &base(&own));
    assert_eq!(text(&defaults, "camera_model"), Some("Operation camera"));
    assert_eq!(text(&defaults, "lens_model"), Some("Operation lens"));
    // Option 1 is Fisheye, the operation's 2.
    assert_eq!(defaults.choice("target_geometry"), 1);
    for (control, expected) in [
        ("crop_factor", 2.5),
        ("scale", 1.25),
        ("focal_length", 8.8),
        ("aperture", 5.6),
        ("distance", DISTANCE_MAX),
    ] {
        assert_eq!(defaults.number(control), expected, "{control}");
    }
    own.set("target_geom", Value::Choice(0));
    assert_eq!(
        LensCorrection
            .defaults(&image, &base(&own))
            .choice("target_geometry"),
        0
    );
    // No `lens` in `base`: the EXIF's.
    let defaults = LensCorrection.defaults(&image, &Base::default());
    assert_eq!(text(&defaults, "camera_model"), Some("DSC-RX100M3"));
    assert_eq!(defaults.number("crop_factor"), 2.7);
    assert_eq!(defaults.number("scale"), 1.0);
}

/// The lens's name is cut as darktable's `_lens_sanitize` cuts it: before " or " or " (",
/// unless that is at its start; a name is cut at a control character and at 127 bytes on a
/// character's boundary.
#[test]
fn the_lens_name_is_sanitized_and_cut_as_darktable_does() {
    for (name, expected) in [
        ("EF 24-70mm f/2.8L", "EF 24-70mm f/2.8L"),
        ("EF 24-70mm f/2.8L or Tamron 28-75", "EF 24-70mm f/2.8L"),
        ("Tamron 28-75 (A036)", "Tamron 28-75"),
        ("Tamron (A036) or Sigma", "Tamron"),
        (" or Sigma", " or Sigma"),
        (" (0x0821)", " (0x0821)"),
        ("Unknown (0x0821)", "Unknown"),
        ("", ""),
    ] {
        assert_eq!(sanitize(name), expected, "{name:?}");
    }
    let long = "é".repeat(100);
    let ControlValue::Text(cut) = self::name(&long) else {
        panic!("a name is a text");
    };
    assert!(cut.len() <= NAME_BYTES);
    assert!(long.starts_with(&cut));
    assert_eq!(cut.len(), 126);
    let ControlValue::Text(ended) = self::name("Lens\u{0}hidden") else {
        panic!("a name is a text");
    };
    assert_eq!(ended, "Lens");
}

/// A value out of a control's range, or not a number, is brought within it, as the control
/// holds it.
#[test]
fn a_number_is_brought_within_its_range() {
    assert_eq!(number("scale", 5.0), ControlValue::Number(2.0));
    assert_eq!(number("scale", 0.0), ControlValue::Number(0.1));
    assert_eq!(number("scale", f32::NAN), ControlValue::Number(0.1));
    assert_eq!(
        number("distance", 1.0e6),
        ControlValue::Number(DISTANCE_MAX)
    );
    assert_eq!(
        number("focal_length", f32::INFINITY),
        ControlValue::Number(0.0)
    );
}

/// Scale's end item is a compute that reads the operation's `lensfun_autoscale` on `lens`.
#[test]
fn scale_s_compute_reads_the_operation_s_automatic_scale() {
    let Row::Slider(slider) = &ROWS[5] else {
        panic!("Scale is a slider");
    };
    assert_eq!(slider.control, "scale");
    let Some(End::Compute(ComputeEnd { id, computed, .. })) = slider.end else {
        panic!("Scale has a compute end: {:?}", slider.end);
    };
    assert_eq!(id, AUTOMATIC_SCALE);
    assert_eq!(computed.len(), 1);
    assert_eq!(computed[0].id, lens::LENSFUN_AUTOSCALE);
    assert_eq!(computed[0].operation, LENS);
}

/// The automatic scale writes Scale from what `lens` computed, within its range, only under
/// Lensfun database and only for its own compute.
#[test]
fn the_automatic_scale_writes_scale_under_lensfun_database_alone() {
    let image = photo(ExifLens::default(), 0.0, 0.0);
    let computed = [(lens::LENSFUN_AUTOSCALE, 1.25)];
    let lensfun = values_of(&image, &[]);
    let writes = apply(AUTOMATIC_SCALE, &computed, &lensfun).unwrap();
    assert_eq!(writes.number("scale"), 1.25);
    assert_eq!(writes.iter().count(), 1);
    // Clamped to Scale's range.
    let writes = apply(AUTOMATIC_SCALE, &[(lens::LENSFUN_AUTOSCALE, 7.0)], &lensfun).unwrap();
    assert_eq!(writes.number("scale"), 2.0);
    // Another compute, another method, or nothing computed write nothing.
    assert!(apply("another", &computed, &lensfun).is_none());
    assert!(apply(AUTOMATIC_SCALE, &[], &lensfun).is_none());
    assert!(apply(AUTOMATIC_SCALE, &[("other", 1.0)], &lensfun).is_none());
    for method in [EMBEDDED_METADATA, ONLY_MANUAL_VIGNETTE] {
        let mut values = lensfun.clone();
        values.set("method", ControlValue::Choice(method));
        assert!(
            apply(AUTOMATIC_SCALE, &computed, &values).is_none(),
            "{method}"
        );
    }
    // The tool's `apply` is the same write.
    let tool = LensCorrection.apply(
        AUTOMATIC_SCALE,
        &[],
        &[(lens::LENSFUN_AUTOSCALE, 0.9)],
        &lensfun,
        &image,
    );
    assert_eq!(tool.unwrap().number("scale"), 0.9);
}

/// TCA override and its sliders are disabled, with the reason `monochrome`, on a monochrome
/// raw, whose sensor has no colour fringes, and live on a colour one; the other Lensfun
/// controls stay live on both.
#[test]
fn tca_override_is_disabled_on_a_monochrome_raw_only() {
    for (image, live) in [
        (photo(ExifLens::default(), 0.0, 0.0), true),
        (monochrome_raw(), false),
    ] {
        let values = values_of(&image, &[("tca_override", ControlValue::Bool(true))]);
        for control in LENSFUN_ONLY {
            let expected = live || !TCA_OVERRIDE.contains(&control);
            assert_eq!(
                LensCorrection.available(control, &values, &image),
                expected,
                "{control}"
            );
            assert_eq!(
                LensCorrection.unavailable(control, &values, &image),
                (!expected).then_some("monochrome"),
                "{control}"
            );
        }
    }
}

/// Under another method none of the Lensfun controls is available, and the tool reports it
/// by the method's own reason, not the monochrome one.
#[test]
fn the_lensfun_controls_are_disabled_under_another_method() {
    let image = photo(ExifLens::default(), 0.0, 0.0);
    for method in [EMBEDDED_METADATA, ONLY_MANUAL_VIGNETTE] {
        let mut values = LensCorrection.defaults(&image, &Base::new(OPERATIONS, &image));
        values.set("method", ControlValue::Choice(method));
        for control in LENSFUN_ONLY {
            assert!(
                !LensCorrection.available(control, &values, &image),
                "{control}"
            );
            assert_ne!(
                LensCorrection.unavailable(control, &values, &image),
                Some("monochrome")
            );
        }
    }
}

/// The tool off is a no-op whatever the Lensfun controls hold: the tool is switched, so a
/// photo's edit holding only these values leaves the tool off until something turns it on.
#[test]
fn the_lensfun_defaults_sweep_inside_the_schema_for_every_photo() {
    for image in [
        photo(ExifLens::default(), 0.0, 0.0),
        monochrome_raw(),
        ImageContext::full(8, 8),
    ] {
        assert!(check::sweep(&LensCorrection, OPERATIONS, &image).is_empty());
    }
}

/// The warning line of Lensfun's rows, under Lens model: the five notes the render copies
/// the photo for, the database before the camera and the camera before the lens, so one
/// shows at a time (decision 171), and a line with no end item.
#[test]
fn the_not_applied_warning_line_is_under_lens_model_with_the_five_notes_in_order() {
    let Row::LensList { control, .. } = &ROWS[1] else {
        panic!("Lens model is the second row");
    };
    assert_eq!(*control, "lens_model");
    let Row::Line {
        start: LineStart::Warning(ids),
        readouts,
        end,
    } = &ROWS[2]
    else {
        panic!("the warning line is under Lens model: {:?}", ROWS[2]);
    };
    assert_eq!(
        *ids,
        [
            "database_unavailable",
            "camera_not_detected",
            "camera_not_found",
            "lens_not_detected",
            "lens_not_found",
        ]
    );
    assert!(readouts.is_empty() && end.is_empty());
}

/// The shading warning's line is under Corrections, above the method's own rows, and none
/// of the six lines is a pure check's: only the operation's note turns it on.
#[test]
fn the_shading_warning_line_is_under_corrections_and_a_note_alone_turns_the_lines_on() {
    let rows = &LensCorrection.definition().tool.tabs[0].rows;
    let corrections = rows
        .iter()
        .position(|row| {
            row.controls() == ["corrections"]
                || row.rows().iter().any(|r| r.controls() == ["corrections"])
        })
        .expect("Corrections has a row");
    assert!(matches!(
        &rows[corrections + 1],
        Row::Line {
            start: LineStart::Warning(["shading_overcorrected"]),
            end: [],
            ..
        }
    ));
    let image = crate::testing::image();
    let defaults = LensCorrection.defaults(&image, &Base::new(OPERATIONS, &image));
    for id in NOTED {
        assert!(!LensCorrection.warning(id, &defaults, &image), "{id}");
    }
    // Every note is a line, and every warning of the page is a note.
    let mut warnings = LensCorrection.definition().warnings();
    warnings.sort_unstable();
    let mut noted = NOTED.to_vec();
    noted.sort_unstable();
    assert_eq!(warnings, noted);
}
