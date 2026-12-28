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
use apertrust_operations::highlights::{Highlights, METHODS as CHOICES};
use apertrust_plugin::{Kind, Operation, ParamValues};

use super::*;
use crate::check;
use crate::testing::DarktableSlider;

/// The test raw's context with this linear response limit.
fn limited(limit: f32) -> ImageContext {
    let mut image = crate::testing::image();
    image.camera.as_mut().unwrap().linear_response_limit = limit;
    image
}

/// A monochrome raw: the test raw with no colour filter array.
fn monochrome() -> ImageContext {
    let mut image = crate::testing::image();
    image.camera.as_mut().unwrap().cfa = None;
    image
}

/// Contexts whose thresholds differ: limits of 1 (unrecorded), below 1, above 1,
/// below 0 and not finite, a monochrome raw and an image that is not a raw.
fn images() -> Vec<ImageContext> {
    vec![
        crate::testing::image(),
        limited(0.9),
        limited(1.2),
        limited(-0.5),
        limited(f32::NAN),
        monochrome(),
        ImageContext::full(8, 8),
    ]
}

/// The operation's defaults for the photo, every parameter resolved over its schema.
fn operation_defaults(image: &ImageContext) -> ParamValues {
    Highlights
        .schema()
        .resolve_over(&Highlights.defaults(image), &ParamValues::new())
        .unwrap()
}

/// What the binding sets for these values, as a session binds them.
fn bind(set: &[(&'static str, ControlValue)], image: &ImageContext) -> Vec<Setting> {
    let mut values = ToolValues::new();
    for (control, value) in set {
        values.set(control, value.clone());
    }
    let values = values
        .off_defaults(&HighlightReconstruction.defaults(image, &Base::new(OPERATIONS, image)));
    HighlightReconstruction.bind(&values, image, &Base::new(OPERATIONS, image))
}

#[test]
fn the_definition_holds_and_its_binding_sweeps_inside_the_schema() {
    DEFINITION.check().unwrap();
    let (accepted, rejected) = check::accept(&[&HighlightReconstruction], OPERATIONS);
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(accepted.len(), 1);
    for image in images() {
        let problems = check::sweep(&HighlightReconstruction, OPERATIONS, &image);
        assert!(problems.is_empty(), "{problems:?}");
    }
}

#[test]
fn its_page_is_darktable_s_in_gui_init_s_order_on_one_untitled_tab() {
    assert_eq!(DEFINITION.tool.tabs.len(), 1);
    assert_eq!(DEFINITION.tool.tabs[0].id, None);
    let controls: Vec<&str> = CONTROLS.iter().map(|c| c.id).collect();
    assert_eq!(
        controls,
        [
            "method",
            "clipping_threshold",
            "combine",
            "candidating",
            "rebuild",
            "strength",
            "noise_level",
            "iterations",
            "inpaint_flat_colour",
            "diameter_of_reconstruction",
        ]
    );
    // Noise level has a row for each method that shows it.
    let rows: Vec<&str> = DEFINITION
        .rows()
        .flat_map(|row| row.controls().iter().copied())
        .collect();
    assert_eq!(
        rows,
        [
            "method",
            "clipping_threshold",
            "combine",
            "candidating",
            "rebuild",
            "strength",
            "noise_level",
            "noise_level",
            "iterations",
            "inpaint_flat_colour",
            "diameter_of_reconstruction",
        ]
    );
    assert!(!DEFINITION.layers && DEFINITION.auto_adjust.is_none());
}

/// The controls `rows` show while the tool's controls hold `values`, every control,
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
            _ => out.extend(row.controls()),
        }
    }
}

/// Each method shows darktable's rows for it, whether or not it can be chosen yet.
#[test]
fn each_method_shows_darktable_s_rows_for_it() {
    let image = crate::testing::image();
    let with = |method: &str, recovery: &str| {
        let mut values = HighlightReconstruction.defaults(&image, &Base::new(OPERATIONS, &image));
        let at = |list: &[&str], id: &str| list.iter().position(|o| *o == id).unwrap() as u32;
        values.set("method", ControlValue::Choice(at(&METHODS, method)));
        values.set("rebuild", ControlValue::Choice(at(&REBUILDS, recovery)));
        let mut out = Vec::new();
        shown(DEFINITION.tool.tabs[0].rows, &values, &mut out);
        out
    };
    for method in ["inpaint_opposed", "reconstruct_in_lch", "clip_highlights"] {
        assert_eq!(
            with(method, "generic"),
            ["method", "clipping_threshold"],
            "{method}"
        );
    }
    assert_eq!(
        with("segmentation_based", "off"),
        [
            "method",
            "clipping_threshold",
            "combine",
            "candidating",
            "rebuild"
        ]
    );
    for rebuild in &REBUILDS[1..] {
        assert_eq!(
            with("segmentation_based", rebuild),
            [
                "method",
                "clipping_threshold",
                "combine",
                "candidating",
                "rebuild",
                "strength",
                "noise_level"
            ],
            "{rebuild}"
        );
    }
    assert_eq!(
        with("guided_laplacians", "generic"),
        [
            "method",
            "clipping_threshold",
            "noise_level",
            "iterations",
            "inpaint_flat_colour",
            "diameter_of_reconstruction"
        ]
    );
}

/// The operation's choice of each of [`METHODS`], in the same order: darktable's names.
const CHOICE_OF: [&str; 5] = ["opposed", "lch", "clip", "segments", "laplacian"];

/// The tool owns every parameter of `highlights`, the method's options are the
/// operation's choices, and the threshold's range is the schema's.
#[test]
fn it_owns_every_parameter_of_the_operation_and_its_ranges_are_the_schema_s() {
    let schema = Highlights.schema();
    let owned: Vec<&str> = OWNS.iter().map(|owned| owned.param).collect();
    let params: Vec<&str> = schema.params.iter().map(|param| param.name).collect();
    assert_eq!(owned, params);
    for choice in CHOICE_OF {
        assert!(CHOICES.contains(&choice), "{choice}");
    }
    // darktable's reconstruct colour, `inpaint`, is listed for no sensor.
    assert!(!CHOICE_OF.contains(&"inpaint"));
    let Kind::Float { min, max, .. } = schema.param(CLIP_PARAM).unwrap().kind else {
        panic!("clip is a number");
    };
    let Some(ControlKind::Number {
        min: low,
        max: high,
        ..
    }) = DEFINITION.control(CLIP).map(|control| control.kind)
    else {
        panic!("clip is a number");
    };
    assert_eq!((low, high), (min, max));
}

/// Every default is the operation's for the photo: the method inpaint opposed, its
/// default, and the threshold its `defaults`, the restatement agreeing with it on
/// every context.
#[test]
fn its_defaults_are_the_operation_s_for_the_photo() {
    for image in images() {
        let ours = HighlightReconstruction.defaults(&image, &Base::new(OPERATIONS, &image));
        let theirs = operation_defaults(&image);
        assert_eq!(
            ours.number(CLIP).to_bits(),
            theirs.float(CLIP_PARAM).to_bits(),
            "{:?}",
            image.camera.as_ref().map(|c| c.linear_response_limit)
        );
        let method = CHOICE_OF[ours.choice("method") as usize];
        assert_eq!(CHOICES[theirs.choice("mode") as usize], method);
        assert_eq!(method, "opposed");
    }
    let clip = |image: &ImageContext| {
        HighlightReconstruction
            .defaults(image, &Base::new(OPERATIONS, image))
            .number(CLIP)
    };
    assert_eq!(clip(&limited(0.9)), 0.9);
    assert_eq!(clip(&limited(1.2)), 1.0);
    assert_eq!(clip(&limited(-0.5)), 0.0);
    assert_eq!(clip(&limited(f32::NAN)), 1.0);
    assert_eq!(clip(&ImageContext::full(8, 8)), 1.0);
}

#[test]
fn at_its_defaults_it_sets_nothing() {
    for image in images() {
        let base = Base::new(OPERATIONS, &image);
        assert!(
            HighlightReconstruction
                .bind(&ToolValues::new(), &image, &base)
                .is_empty()
        );
        let defaults = HighlightReconstruction.defaults(&image, &Base::new(OPERATIONS, &image));
        let written: Vec<(&str, ControlValue)> = CONTROLS
            .iter()
            .map(|control| (control.id, defaults.get(control.id).unwrap().clone()))
            .collect();
        assert!(bind(&written, &image).is_empty());
    }
}

#[test]
fn the_threshold_off_its_default_sets_clip_as_it_is() {
    let image = limited(0.9);
    for clip in [0.0, 0.5, 1.0, 1.234, 2.0] {
        assert_eq!(
            bind(&[(CLIP, ControlValue::Number(clip))], &image),
            [Setting::new(HIGHLIGHTS, CLIP_PARAM, Value::Float(clip))]
        );
    }
    assert!(bind(&[(CLIP, ControlValue::Number(0.9))], &image).is_empty());
}

#[test]
fn what_is_not_ported_takes_only_its_default() {
    let mode = DEFINITION.control("method").unwrap();
    assert_eq!(mode.check(&ControlValue::Choice(0)), Ok(()));
    for (index, method) in METHODS.iter().enumerate().skip(1) {
        assert_eq!(
            mode.check(&ControlValue::Choice(index as u32)),
            Err(crate::ControlError::Unported {
                control: "method",
                option: method
            })
        );
    }
    let unported: Vec<&str> = CONTROLS
        .iter()
        .filter(|control| control.unported)
        .map(|control| control.id)
        .collect();
    assert_eq!(
        unported,
        [
            "combine",
            "candidating",
            "rebuild",
            "strength",
            "noise_level",
            "iterations",
            "inpaint_flat_colour",
            "diameter_of_reconstruction"
        ]
    );
    for control in CONTROLS.iter().filter(|control| control.unported) {
        assert_eq!(control.check(&control.default()), Ok(()), "{}", control.id);
        let other = match control.kind {
            ControlKind::Number { max, .. } => ControlValue::Number(max),
            ControlKind::Choice { default, .. } => ControlValue::Choice(default + 1),
            _ => unreachable!(),
        };
        assert_eq!(
            control.check(&other),
            Err(crate::ControlError::NotPorted {
                control: control.id
            })
        );
    }
}

#[test]
fn its_controls_act_on_a_colour_raw_only() {
    for image in images() {
        let colour = image.camera.as_ref().is_some_and(|c| c.cfa.is_some());
        let defaults = HighlightReconstruction.defaults(&image, &Base::new(OPERATIONS, &image));
        for control in &CONTROLS {
            assert_eq!(
                HighlightReconstruction.available(control.id, &defaults, &image),
                colour,
                "{}",
                control.id
            );
        }
    }
}

/// darktable's highlight reconstruction sliders (`src/iop/highlights.c`, the
/// params and `gui_init`), in its parameters' units: `docs/tools/highlight-
/// reconstruction.md`'s slider table. None has a soft range.
const DARKTABLE: [DarktableSlider; 7] = [
    // `dt_bauhaus_slider_set_digits(g->clip, 3)`.
    DarktableSlider::new("clipping_threshold", (0.0, 2.0), 3),
    // `dt_bauhaus_slider_set_digits(g->combine, 0)`.
    DarktableSlider::new("combine", (0.0, 8.0), 0),
    // `dt_bauhaus_slider_set_format(…, "%")` over a hard maximum within ±10, a factor
    // of 100, then `dt_bauhaus_slider_set_digits(…, 0)`.
    DarktableSlider::new("candidating", (0.0, 1.0), 0).shown_as(100.0, 0.0),
    DarktableSlider::new("strength", (0.0, 1.0), 0).shown_as(100.0, 0.0),
    // `dt_bauhaus_slider_from_params`' three digits for a range of 0.5.
    DarktableSlider::new("noise_level", (0.0, 0.5), 3),
    // An int: no digits, a step of 1.
    DarktableSlider::whole("iterations", (1.0, 256.0)),
    // `"%"` takes two of `dt_bauhaus_slider_from_params`' two digits.
    DarktableSlider::new("inpaint_flat_colour", (0.0, 1.0), 0).shown_as(100.0, 0.0),
];

#[test]
fn its_sliders_are_darktable_s() {
    let differences = crate::testing::slider_differences(
        &HighlightReconstruction,
        &DEFINITION.defaults(),
        &DARKTABLE,
    );
    assert!(differences.is_empty(), "{differences:#?}");
}
