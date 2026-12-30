// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2025-2026  darktable developers (ported from src/iop/agx.c)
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
use apertrust_operations::agx::Agx as AgxOperation;
use apertrust_plugin::{Kind, Operation, ReadoutValue};

use super::*;
use crate::check;
use crate::painted::agx_stops;
use crate::testing::{DarktablePicker, DarktableSlider};
use crate::values::ControlValue;

fn bind(set: &[(&str, ControlValue)]) -> Vec<Setting> {
    let image = crate::testing::image();
    let mut values = ToolValues::new();
    for (control, value) in set {
        values.set(control, value.clone());
    }
    let values =
        values.off_defaults(&DynamicRange.defaults(&image, &Base::new(OPERATIONS, &image)));
    DynamicRange.bind(&values, &image, &Base::new(OPERATIONS, &image))
}

/// What `settings` sets `param` to.
fn value(settings: &[Setting], param: &str) -> Option<Value> {
    settings
        .iter()
        .find(|setting| setting.param == param)
        .map(|setting| setting.value.clone())
}

#[test]
fn the_definition_holds_and_its_binding_sweeps_inside_the_schema() {
    DEFINITION.check().unwrap();
    let (accepted, rejected) = check::accept(&[&DynamicRange], OPERATIONS);
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(accepted.len(), 1);
    for image in [crate::testing::image(), ImageContext::full(8, 8)] {
        let problems = check::sweep(&DynamicRange, OPERATIONS, &image);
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

/// AgX's page is the board's (decision 141): Tones, then Colours, each row where the page
/// puts it, then Sigmoid's Tones and Colours (decision 146), and every control on a page
/// once.
#[test]
fn its_page_is_tones_and_colours_in_the_pages_order() {
    let tabs: Vec<Option<&str>> = DEFINITION.tool.tabs.iter().map(|tab| tab.id).collect();
    assert_eq!(
        tabs,
        [
            Some("agx_tones"),
            Some("agx_colours"),
            Some("sigmoid_tones"),
            Some("sigmoid_colours")
        ]
    );
    let [tones, colours] = [0, 1].map(|at| shown_in(DEFINITION.tool.tabs[at].rows));
    assert_eq!(
        tones,
        [
            "agx_contrast",
            "agx_white_point",
            "agx_black_point",
            "agx_highlight_roll_off",
            "agx_shadow_roll_off",
            "agx_gain",
            "agx_shadow_lift",
            "agx_brightness",
            "agx_saturation",
            "agx_keep_hues",
            "agx_subject_exposure",
            "agx_subject_brightness",
            "agx_highlights_start",
            "agx_shadows_start",
            "agx_output_white",
            "agx_output_black",
            "agx_keep_s_shape",
            "agx_curve_gamma",
            "agx_fit_margin",
        ]
    );
    assert_eq!(
        colours,
        [
            "agx_colour_adjustments",
            "agx_red_fade",
            "agx_red_hue_shift",
            "agx_green_fade",
            "agx_green_hue_shift",
            "agx_blue_fade",
            "agx_blue_hue_shift",
            "agx_reverse_all",
            "agx_restore_all",
            "agx_hue_back_all",
            "agx_red_restore",
            "agx_red_hue_back",
            "agx_green_restore",
            "agx_green_hue_back",
            "agx_blue_restore",
            "agx_blue_hue_back",
            "agx_base_primaries",
        ]
    );
    // Every control is on a page once.
    let mut shown: Vec<&str> = DEFINITION
        .rows()
        .flat_map(|row| row.controls().iter().copied())
        .collect();
    shown.sort_unstable();
    let mut controls: Vec<&str> = CONTROLS.iter().map(|c| c.id).collect();
    controls.sort_unstable();
    assert_eq!(controls, shown);
}

/// Values with the method `method` chosen, every other control at its default.
fn on_method(method: &str) -> Controls {
    let mut values = DEFINITION.defaults();
    let index = METHODS.iter().position(|m| *m == method).unwrap();
    values.set(METHOD, ControlValue::Choice(index as u32));
    values
}

/// Every control but Method is one method's, by its prefix.
#[test]
fn every_control_but_method_is_one_method_s() {
    for control in &CONTROLS {
        let methods = METHODS.iter().filter(|m| of_method(control.id, m)).count();
        let want = if control.id == METHOD { 2 } else { 1 };
        assert_eq!(methods, want, "{}", control.id);
    }
}

/// Each method's segment has its own tooltip, what the method is for (decision 142).
#[test]
fn each_method_s_segment_has_its_own_tooltip() {
    let known: std::collections::BTreeSet<String> =
        apertrust_ui::i18n::message_ids().into_iter().collect();
    for method in METHODS {
        let id = crate::messages::option_promise(DYNAMIC_RANGE, METHOD, method);
        assert!(known.contains(&id), "{id}");
    }
}

/// The page shows the chosen method's tabs alone (decision 142): AgX's Tones and Colours,
/// or Sigmoid's, the same two (decision 146).
#[test]
fn the_page_shows_the_chosen_method_s_tabs_alone() {
    let ids = |method| -> Vec<Option<&str>> {
        let tabs = DynamicRange.tabs(&on_method(method));
        tabs.iter().map(|tab| tab.id).collect()
    };
    assert_eq!(ids(AGX), [Some("agx_tones"), Some("agx_colours")]);
    assert_eq!(
        ids(SIGMOID),
        [Some("sigmoid_tones"), Some("sigmoid_colours")]
    );
    assert!(std::ptr::eq(
        DynamicRange.tabs(&DEFINITION.defaults()),
        DynamicRange.tabs(&on_method(AGX))
    ));
    let tabs = DynamicRange.tabs(&on_method(SIGMOID));
    assert!(std::ptr::eq(tabs[0].rows, &sigmoid::TONES[..]));
    assert!(std::ptr::eq(tabs[1].rows, &sigmoid::COLOURS[..]));
}

/// The plan runs the chosen method's operation alone, AgX's where no method is held.
#[test]
fn it_runs_the_chosen_method_s_operation_alone() {
    let mut values = ToolValues::new();
    assert_eq!(DynamicRange.runs(&values), Some(&[AGX][..]));
    for (index, method) in (0..).zip(METHODS) {
        values.set(METHOD, ControlValue::Choice(index));
        assert_eq!(DynamicRange.runs(&values), Some(&[method][..]));
    }
}

/// The binding binds the chosen method's controls alone (decision 142): Sigmoid's moved
/// bind nothing under AgX, AgX's nothing under Sigmoid, so each method keeps its values
/// and a switch back gives back what they bound.
#[test]
fn the_binding_binds_the_chosen_method_s_controls_alone() {
    let agx = (CONTRAST, ControlValue::Number(2.5));
    let sigmoid = (sigmoid::CONTRAST, ControlValue::Number(2.2));
    let on = |method: &str| (METHOD, on_method(method).get(METHOD).unwrap().clone());
    let under_agx = bind(&[agx.clone(), sigmoid.clone()]);
    assert_eq!(
        under_agx,
        [Setting::new(
            AGX,
            "curve_contrast_around_pivot",
            Value::Float(2.5)
        )]
    );
    assert_eq!(bind(&[on(AGX), agx.clone(), sigmoid.clone()]), under_agx);
    assert_eq!(
        bind(&[on(SIGMOID), agx.clone(), sigmoid.clone()]),
        [Setting::new(
            SIGMOID,
            "middle_grey_contrast",
            Value::Float(2.2)
        )]
    );
    // Sigmoid chosen at its defaults sets nothing: its operation runs at darktable's.
    assert!(bind(&[on(SIGMOID), agx]).is_empty());
}

/// The Method row is the one row above the tabs (decision 142): a segmented choice of the
/// method, a control of the tool alone, its options Sigmoid then AgX, from the simplest to
/// the most advanced, AgX the default, binding no parameter itself.
#[test]
fn the_method_row_is_above_the_tabs_sigmoid_then_agx_the_default() {
    assert!(matches!(
        DEFINITION.tool.before,
        [Row::Choice {
            control: METHOD,
            style: ChoiceStyle::Segmented,
            end: [],
        }]
    ));
    assert!(DEFINITION.tool.after.is_empty());
    let method = DEFINITION.control(METHOD).expect("the method");
    assert_eq!(
        method.kind,
        ControlKind::Choice {
            options: &["sigmoid", "agx"],
            default: 1,
            unported: &[],
        }
    );
    assert_eq!(chosen(Some(DEFINITION.defaults().choice(METHOD))), AGX);
    assert_eq!(chosen(None), AGX);
    assert!(OWNS.iter().all(|owned| owned.param != METHOD));
    for index in [0, 1] {
        assert!(bind(&[(METHOD, ControlValue::Choice(index))]).is_empty());
    }
}

/// The Default tone mapper's options are the methods, in the Method row's order, AgX the
/// default; a new edit on Sigmoid holds its method, one on AgX nothing, as an edit holding
/// none is AgX's (decision 142).
#[test]
fn a_new_edit_holds_its_method_but_agx_s() {
    let ids: Vec<&str> = Method::OPTIONS.iter().map(|(_, id)| *id).collect();
    assert_eq!(ids, METHODS);
    assert_eq!(Method::default(), Method::Agx);
    assert!(Method::Agx.values().is_empty());
    let sigmoid = Method::Sigmoid.values();
    assert_eq!(chosen(sigmoid.choice(METHOD)), SIGMOID);
    assert_eq!(sigmoid.values().count(), 1);
    assert_eq!(sigmoid.marks().count(), 0);
}

/// The strip is Tones' first row, over Fit to photo's line, and Colours has none: a custom
/// row of no control, so it stores nothing and sends nothing.
#[test]
fn tones_first_row_is_the_strip_and_colours_has_none() {
    let [tones, colours] = [0, 1].map(|at| DEFINITION.tool.tabs[at].rows);
    assert!(matches!(
        tones[0],
        Row::Custom {
            widget: Widget::AgxCurve,
            controls: &[],
        }
    ));
    assert!(matches!(
        tones[1],
        Row::Line {
            start: LineStart::Label(FIT_TO_PHOTO),
            ..
        }
    ));
    let strips = |rows: &[Row]| {
        let custom = |row: &Row| {
            matches!(
                row,
                Row::Custom {
                    widget: Widget::AgxCurve,
                    ..
                }
            )
        };
        rows.iter().filter(|row| custom(row)).count()
    };
    assert_eq!((strips(tones), strips(colours)), (1, 0));
}

/// What the strip draws, from the controls `values` hold, against the curve the operation
/// renders, restated from `settings` the way `curve_settings` is not: darktable's
/// parameters, never the controls' units.
fn strip_matches(values: &Controls, settings: &CurveSettings, tolerance: f32, what: &str) {
    let strip = DynamicRange.curve_strip(values).expect("AgX draws a strip");
    let curve = Curve::new(settings);
    for k in 0..=200 {
        let x = k as f32 / 200.0;
        let (drawn, rendered) = ((strip.curve)(x), curve.eval(x));
        assert!(
            (drawn - rendered).abs() <= tolerance,
            "{what}: {drawn} != {rendered} at {x}"
        );
    }
    let near = |a: f32, b: f32| (a - b).abs() <= tolerance;
    for (drawn, rendered) in [
        (strip.subject, [curve.pivot_x, curve.pivot_y]),
        (
            strip.shadows.at,
            [curve.toe.transition_x, curve.toe.transition_y],
        ),
        (
            strip.highlights.at,
            [curve.shoulder.transition_x, curve.shoulder.transition_y],
        ),
    ] {
        assert!(
            near(drawn[0], rendered[0]) && near(drawn[1], rendered[1]),
            "{what}"
        );
    }
    assert_eq!(strip.shadows.fallback, curve.toe.fallback, "{what}");
    assert_eq!(strip.highlights.fallback, curve.shoulder.fallback, "{what}");
}

/// The curve the strip draws is the curve the operation renders, at 201 inputs, and with
/// the marks: at the defaults, and still the defaults' with each Colour style option laid
/// over them, which writes no control the curve reads.
#[test]
fn the_strip_draws_the_curve_the_operation_renders() {
    let defaults = DEFINITION.defaults();
    let settings = darktable_curve(pivot_x(0.0, -10.0, 6.5), 3.0, false);
    strip_matches(&defaults, &settings, 1e-6, "the defaults");
    for option in colour_style::OPTIONS {
        let mut values = defaults.clone();
        for (control, value) in colour_style::writes(option).unwrap().iter() {
            values.set(control, value.clone());
        }
        strip_matches(&values, &settings, 1e-6, option);
    }
}

/// A curve the operation refuses, at Subject brightness 0 % and Curve gamma 10, has marks
/// that are no numbers: the strip is not drawn, and is again once the curve is finite.
#[test]
fn a_curve_with_marks_that_are_no_numbers_draws_no_strip() {
    let singular = values_with(&[
        (OUTPUT, ControlValue::Number(0.0)),
        (CURVE_GAMMA, ControlValue::Number(10.0)),
    ]);
    assert!(DynamicRange.curve_strip(&singular).is_none());
    let finite = values_with(&[(OUTPUT, ControlValue::Number(0.0))]);
    assert!(DynamicRange.curve_strip(&finite).is_some());
}

/// Behind the strip, the histogram of what the curve reads: `agx`'s readout, declared
/// first and drawn while AgX is the method, which the check holds to the operation's
/// manifest, decoded on the strip's axis, its first bin's centre and its last's inside the
/// curve's inputs from 0 at Black point to 1 at White point, half a bin in from each.
#[test]
fn the_strip_s_histogram_is_agx_s_readout_on_the_strip_s_axis() {
    let agx = OperationReadout {
        id: INPUT_HISTOGRAM,
        operation: AGX,
    };
    assert_eq!(DEFINITION.readouts[0], agx);
    assert_eq!(
        DynamicRange.drawn_readout(&DEFINITION.defaults()),
        Some(&agx)
    );
    assert!(AgxOperation.manifest().readout(INPUT_HISTOGRAM).is_some());
    let counts = vec![3; 256];
    let Some(ReadoutValue::Histogram(histogram)) = AgxOperation.readout(INPUT_HISTOGRAM, &counts)
    else {
        panic!("a histogram");
    };
    assert_eq!(histogram.range, [0.5 / 256.0, 255.5 / 256.0]);
}

/// It follows the controls it depends on: Contrast steepens the curve at the subject, a
/// narrower range moves the subject along it and turns the shadows' fallback on, and a
/// control it does not depend on (Saturation) leaves it as it was.
#[test]
fn the_strip_follows_the_curve_s_controls_and_no_others() {
    let draw = |set: &[(&'static str, f32)]| {
        let mut values = DEFINITION.defaults();
        for &(id, value) in set {
            values.set(id, ControlValue::Number(value));
        }
        let strip = DynamicRange.curve_strip(&values).unwrap();
        let samples: Vec<f32> = (0..=20).map(|k| (strip.curve)(k as f32 / 20.0)).collect();
        (samples, strip.subject, strip.shadows.fallback)
    };
    let base = draw(&[]);
    assert_ne!(draw(&[(CONTRAST, 2.0)]).0, base.0);
    let narrow = draw(&[(BLACK, -2.0)]);
    assert_ne!(narrow.1, base.1);
    assert!(narrow.2 && !base.2);
    assert_eq!(draw(&[("agx_saturation", 150.0)]), base);
}

/// Look and Curve close Tones, each closed at first; on Colours, Before the curve and
/// After the curve are plain groups in no closed one, in that order, between Colour
/// adjustments and Base primaries, last.
#[test]
fn its_groups_are_look_and_curve_and_two_plain_ones_on_colours() {
    // AgX's; Sigmoid's are its own test's.
    let groups: Vec<(&str, GroupKind)> = DEFINITION
        .rows()
        .filter_map(|row| match row {
            Row::Group(group) if group.id.starts_with("agx_") => Some((group.id, group.kind)),
            _ => None,
        })
        .collect();
    let (plain, collapsible) = (GroupKind::Plain, GroupKind::Collapsible);
    assert_eq!(
        groups,
        [
            ("agx_look", collapsible),
            ("agx_curve", collapsible),
            ("agx_before_curve", plain),
            ("agx_after_curve", plain),
        ]
    );
    // Tones' rows before its groups are open: the line, Contrast first, both points, the
    // roll-offs.
    let open: Vec<&str> = DEFINITION.tool.tabs[0]
        .rows
        .iter()
        .take_while(|row| !matches!(row, Row::Group(_)))
        .flat_map(|row| row.controls().iter().copied())
        .collect();
    assert_eq!(
        open,
        [
            "agx_contrast",
            "agx_white_point",
            "agx_black_point",
            "agx_highlight_roll_off",
            "agx_shadow_roll_off"
        ]
    );
    // Colour style, Colour adjustments, the rows it shows, then Base primaries last.
    assert!(matches!(
        DEFINITION.tool.tabs[1].rows,
        [
            Row::Preset {
                preset: "agx_colour_style",
                ..
            },
            Row::InvertedToggle {
                control: "agx_colour_adjustments",
                ..
            },
            Row::When {
                control: "agx_colour_adjustments",
                ..
            },
            Row::Choice {
                control: BASE_PRIMARIES,
                ..
            },
        ]
    ));
}

/// Colour adjustments stores darktable's disable adjustments as it is, on by default
/// where the parameter is off, and its toggle is drawn inverted.
#[test]
fn colour_adjustments_stores_darktable_s_disable_adjustments_and_binds_it_as_it_is() {
    assert_eq!(
        FLAGS[1],
        ("agx_colour_adjustments", "disable_primaries_adjustments")
    );
    // On, the default, is the parameter off.
    assert!(!DEFINITION.defaults().flag(ADJUSTMENTS));
    let off = bind(&[(ADJUSTMENTS, ControlValue::Bool(true))]);
    assert_eq!(
        value(&off, "disable_primaries_adjustments"),
        Some(Value::Bool(true))
    );
    let rows: Vec<&Row> = DEFINITION
        .rows()
        .filter(|row| row.controls() == [ADJUSTMENTS])
        .collect();
    assert!(matches!(rows[..], [Row::InvertedToggle { .. }]), "{rows:?}");
}

/// Colour style is a preset row, first on Colours, over darktable's three Reset primaries
/// items, whose ids are their labels in
/// snake_case, each with a tooltip, writing the primaries alone and never listing a
/// photo's own.
#[test]
fn colour_style_is_a_preset_row_first_on_colours() {
    let colours = DEFINITION.tool.tabs[1].rows;
    let place: Vec<String> = colours
        .iter()
        .map(|row| match row {
            Row::Preset { preset, .. } => (*preset).to_owned(),
            Row::Group(group) => group.id.to_owned(),
            other => other.controls().join(","),
        })
        .collect();
    assert_eq!(
        place,
        [
            "agx_colour_style",
            "agx_colour_adjustments",
            "",
            "agx_base_primaries"
        ]
    );
    let [Row::Preset { style, end, .. }] = colours
        .iter()
        .filter(|row| matches!(row, Row::Preset { .. }))
        .collect::<Vec<_>>()[..]
    else {
        panic!("one preset row");
    };
    assert_eq!(*style, ChoiceStyle::List);
    assert!(end.is_empty());
    let row = DEFINITION
        .preset("agx_colour_style")
        .expect("its preset row");
    assert_eq!(row.options, ["blender_like", "smooth", "unmodified"]);
    // The primaries alone: no control of Tones, nor Saturation, Keep hues or the method.
    assert_eq!(row.controls.len(), 17);
    for control in ["agx_saturation", "agx_keep_hues", "agx_contrast", METHOD] {
        assert!(!row.controls.contains(&control), "{control}");
    }
    assert!(row.layout.tips && !row.listed && row.pickers.is_empty());
    assert!(!row.follows && row.typed.is_empty() && !row.custom);
    assert_eq!(DEFINITION.preset_rows.len(), 1);
}

/// Match Exposure is an item of the tool's ⋯, after Reset, with no button on the page:
/// a hidden action on Fit to photo's line, reading Exposure's effective exposure.
#[test]
fn match_exposure_is_in_the_options_with_no_button() {
    let [item] = DEFINITION.tool.menus else {
        panic!("{:?}", DEFINITION.tool.menus);
    };
    assert_eq!(item.place, Place::Options);
    assert_eq!(item.section, Section::EDIT);
    assert!(item.order > 100, "{}", item.order);
    assert_eq!(item.entry, MenuEntry::Action("agx_match_exposure"));
    let actions: Vec<(&str, bool)> = DEFINITION
        .action_ends()
        .map(|end| (end.id, end.unported))
        .collect();
    assert_eq!(
        actions,
        [
            ("agx_match_exposure", false),
            ("agx_copy_from_before", false)
        ]
    );
    // Reset primaries' three actions are Colour style's options now, which are no
    // action of the tool's: the row's list holds them.
    assert_eq!(
        DEFINITION.own_actions(),
        [
            ("agx_match_exposure", false),
            ("agx_copy_from_before", false)
        ]
    );
    let hidden: Vec<&ActionEnd> = DEFINITION
        .action_ends()
        .filter(|end| end.face == Face::Hidden)
        .collect();
    assert_eq!(hidden.len(), 1);
    assert_eq!(hidden[0].reads, [EXPOSURE_READ]);
    assert!(!DEFINITION.layers);
}

/// The tool owns every parameter of `agx`, each with its control, and each number
/// control's range and default are its parameter's, shown as its
/// slider shows them, within an f32 step: 29.462451 % over 100 is not always
/// darktable's 0.29462451 to the bit, and the binding never writes a default. The
/// pivot's range is the widest any range gives it, and Fit margin has no
/// parameter.
#[test]
fn it_owns_every_parameter_of_the_operation_each_with_its_control() {
    let schema = AgxOperation.schema();
    let agx = OWNS.iter().filter(|owned| owned.operation == AGX);
    let mut owned: Vec<&str> = agx.map(|owned| owned.param).collect();
    let mut params: Vec<&str> = schema.params.iter().map(|param| param.name).collect();
    owned.sort_unstable();
    params.sort_unstable();
    assert_eq!(owned, params);
    // Each parameter has its control: a number's in PARAMETERS, a toggle's in FLAGS.
    let mut controls: Vec<&str> = PARAMETERS.iter().map(|p| p.control).collect();
    controls.extend(FLAGS.map(|(control, _)| control));
    controls.extend([BASE_PRIMARIES, PIVOT]);
    assert_eq!(controls.len(), params.len());
    for control in &controls {
        assert!(DEFINITION.control(control).is_some(), "{control}");
    }
    assert!(schema.param(SCALING).is_none());
    for p in &PARAMETERS {
        let control = DEFINITION.control(p.control).unwrap();
        let ControlKind::Number {
            min, max, default, ..
        } = control.kind
        else {
            panic!("{} is a number", p.control);
        };
        let Kind::Float {
            min: low,
            max: high,
            default: untouched,
        } = schema.param(p.param).unwrap().kind
        else {
            panic!("{} is a float", p.param);
        };
        for (shown, darktable) in [(min, low), (max, high), (default, untouched)] {
            let bound = p.param(shown);
            assert!(
                (bound - darktable).abs() <= f32::EPSILON * darktable.abs(),
                "{}: {bound} for {darktable}",
                p.control
            );
        }
    }
    let Kind::Choice { default, choices } = schema.param(BASE_PRIMARIES_PARAM).unwrap().kind else {
        panic!("the base primaries are a choice");
    };
    assert_eq!(choices, PRIMARIES);
    assert_eq!(DEFINITION.defaults().choice(BASE_PRIMARIES), default);
    for (control, param) in FLAGS {
        let Kind::Bool { default } = schema.param(param).unwrap().kind else {
            panic!("{param} is a boolean");
        };
        assert_eq!(DEFINITION.defaults().flag(control), default, "{control}");
    }
    // The pivot's default, 0 EV over the default range, is the schema's 10 / 16.5.
    let Kind::Float { default, .. } = schema.param(PIVOT_PARAM).unwrap().kind else {
        panic!("the pivot is a float");
    };
    assert_eq!(pivot_x(0.0, -10.0, 6.5), default);
}

#[test]
fn at_its_defaults_it_sets_nothing() {
    let image = crate::testing::image();
    let base = Base::new(OPERATIONS, &image);
    assert!(
        DynamicRange
            .bind(&ToolValues::new(), &image, &base)
            .is_empty()
    );
    let defaults: Vec<(&str, ControlValue)> =
        CONTROLS.iter().map(|c| (c.id, c.default())).collect();
    assert!(bind(&defaults).is_empty());
}

#[test]
fn a_percentage_sets_its_parameter_over_100_and_degrees_in_radians() {
    let number = ControlValue::Number;
    let settings = bind(&[
        ("agx_saturation", number(140.0)),
        ("agx_contrast", number(2.5)),
        ("agx_red_hue_shift", number(-15.0)),
        (BASE_PRIMARIES, ControlValue::Choice(5)),
        ("agx_reverse_all", ControlValue::Bool(true)),
    ]);
    assert_eq!(
        value(&settings, "look_saturation"),
        Some(Value::Float(140.0 / 100.0))
    );
    assert_eq!(
        value(&settings, "curve_contrast_around_pivot"),
        Some(Value::Float(2.5))
    );
    assert_eq!(
        value(&settings, "red_rotation"),
        Some(Value::Float(-15.0 / RAD_2_DEG))
    );
    assert_eq!(
        value(&settings, BASE_PRIMARIES_PARAM),
        Some(Value::Choice(5))
    );
    assert_eq!(
        value(&settings, "completely_reverse_primaries"),
        Some(Value::Bool(true))
    );
    assert_eq!(settings.len(), 5);
}

/// The pivot is kept in EV: moving the range alone writes `curve_pivot_x` so that the
/// pivot stays at 0 EV, as darktable's `_update_pivot_x` does, and a pivot outside the
/// range is kept at its end, as darktable clamps it.
#[test]
fn the_pivot_keeps_its_exposure_as_the_range_moves() {
    let number = ControlValue::Number;
    let pivot = |set: &[(&str, ControlValue)]| match value(&bind(set), PIVOT_PARAM) {
        Some(Value::Float(at)) => at,
        other => panic!("{other:?}"),
    };
    assert_eq!(pivot(&[(WHITE, number(8.0))]), 10.0 / 18.0);
    assert_eq!(pivot(&[(BLACK, number(-6.0))]), 6.0 / 12.5);
    assert_eq!(pivot(&[(PIVOT, number(1.0))]), 11.0 / 16.5);
    assert_eq!(
        pivot(&[
            (PIVOT, number(2.0)),
            (WHITE, number(4.0)),
            (BLACK, number(-8.0))
        ]),
        10.0 / 12.0
    );
    assert_eq!(pivot(&[(PIVOT, number(12.0))]), 1.0);
    assert_eq!(pivot(&[(PIVOT, number(-15.0))]), 0.0);
    // Shown and written back, darktable's pivot lands where it was.
    let at = pivot_x(pivot_ev(0.6529, -9.12, 4.85), -9.12, 4.85);
    assert!((at - 0.6529).abs() <= f32::EPSILON);
    // The range's other controls leave it alone.
    assert_eq!(
        value(&bind(&[("agx_gain", number(1.2))]), PIVOT_PARAM),
        None
    );
}

#[test]
fn the_export_profile_is_refused() {
    let base = DEFINITION.control(BASE_PRIMARIES).unwrap();
    assert_eq!(
        base.check(&ControlValue::Choice(0)),
        Err(crate::ControlError::Unported {
            control: BASE_PRIMARIES,
            option: "export_profile"
        })
    );
    for working in 1..PRIMARIES.len() as u32 {
        assert_eq!(base.check(&ControlValue::Choice(working)), Ok(()));
    }
}

/// Fit margin is ported over darktable's whole range and binds nothing: no
/// render reads it.
#[test]
fn fit_margin_is_ported_and_binds_nothing() {
    let scaling = DEFINITION.control(SCALING).unwrap();
    assert!(!scaling.unported);
    for shown in [-50.0, 20.0, 200.0] {
        assert_eq!(scaling.check(&ControlValue::Number(shown)), Ok(()));
        assert!(bind(&[(SCALING, ControlValue::Number(shown))]).is_empty());
    }
}

/// A percentage darktable formats with "%": two digits, the factor of 100.
const fn percent(id: &'static str, hard: (f32, f32)) -> DarktableSlider {
    DarktableSlider::new(id, hard, 2).shown_as(100.0, 0.0)
}

/// A rotation: `set_digits(1)`, shown in degrees.
const fn degrees(id: &'static str) -> DarktableSlider {
    DarktableSlider::new(id, (-ROTATION, ROTATION), 1).shown_as(RAD_2_DEG, 0.0)
}

const UNIT: (f32, f32) = (0.0, 1.0);
const PURITY: (f32, f32) = (0.0, 0.99);

/// darktable's AgX sliders (`src/iop/agx.c`, the params and `gui_init`), in its
/// parameters' units: `docs/tools/agx.md`'s slider table. The pivot's is as
/// darktable draws it at the default range, −10 to +6.5 EV, its factor the range's
/// width and its offset the black ([`pivot_slider`] at others).
const DARKTABLE: [DarktableSlider; 32] = [
    DarktableSlider::new(WHITE, (0.1, 20.0), 2).soft(1.0, 10.0),
    DarktableSlider::new(BLACK, (-20.0, -0.1), 2).soft(-20.0, -1.0),
    percent(SCALING, (-0.5, 2.0)).soft(-0.5, 0.5),
    DarktableSlider::new(PIVOT, UNIT, 2).shown_as(16.5, -10.0),
    percent("agx_subject_brightness", UNIT),
    DarktableSlider::new("agx_contrast", (0.1, 10.0), 2).soft(0.1, 5.0),
    DarktableSlider::new("agx_highlight_roll_off", (0.0, 10.0), 2).soft(1.0, 5.0),
    DarktableSlider::new("agx_shadow_roll_off", (0.0, 10.0), 2).soft(1.0, 5.0),
    percent("agx_highlights_start", UNIT),
    percent("agx_output_white", (0.2, 1.0)).soft(0.5, 1.0),
    percent("agx_shadows_start", UNIT),
    percent("agx_output_black", (0.0, 0.15)).soft(0.0, 0.025),
    DarktableSlider::new("agx_curve_gamma", (0.01, 100.0), 2).soft(1.0, 5.0),
    DarktableSlider::new("agx_gain", (0.0, 10.0), 2).soft(0.0, 2.0),
    DarktableSlider::new("agx_shadow_lift", (-1.0, 1.0), 2).soft(-0.5, 0.5),
    DarktableSlider::new("agx_brightness", (0.0, 100.0), 2).soft(0.0, 2.0),
    percent("agx_saturation", (0.0, 10.0)).soft(0.0, 2.0),
    percent("agx_keep_hues", UNIT),
    percent("agx_red_fade", PURITY),
    degrees("agx_red_hue_shift"),
    percent("agx_green_fade", PURITY),
    degrees("agx_green_hue_shift"),
    percent("agx_blue_fade", PURITY),
    degrees("agx_blue_hue_shift"),
    percent("agx_restore_all", (0.0, 2.0)),
    percent("agx_hue_back_all", (0.0, 2.0)),
    percent("agx_red_restore", PURITY),
    degrees("agx_red_hue_back"),
    percent("agx_green_restore", PURITY),
    degrees("agx_green_hue_back"),
    percent("agx_blue_restore", PURITY),
    degrees("agx_blue_hue_back"),
];

/// darktable's pivot slider for the input range from `black` to `white`: 0 to 1 shown
/// times the range's width plus its black, two digits (`_update_pivot_slider_settings`).
const fn pivot_slider(black: f32, white: f32) -> DarktableSlider {
    DarktableSlider::new(PIVOT, UNIT, 2).shown_as(white - black, black)
}

/// Every slider is darktable's at the defaults (`docs/tools/agx.md`, Sliders against
/// darktable).
/// How AgX's sliders differ from `darktable`'s, Sigmoid's left to its own table
/// (`sigmoid/tests.rs`).
fn agx_sliders(values: &Controls, darktable: &[DarktableSlider]) -> Vec<String> {
    let differences = crate::testing::slider_differences(&DynamicRange, values, darktable);
    let agx = differences
        .into_iter()
        .filter(|d| !d.starts_with("sigmoid_"));
    agx.collect()
}

#[test]
fn its_sliders_are_darktable_s() {
    let differences = agx_sliders(&DEFINITION.defaults(), &DARKTABLE);
    assert!(differences.is_empty(), "{differences:#?}");
    assert_eq!(DARKTABLE[3], pivot_slider(-10.0, 6.5));
    // The factor each shows is the one its binding divides by.
    for p in &PARAMETERS {
        let darktable = DARKTABLE.iter().find(|s| s.id == p.control).unwrap();
        assert_eq!(darktable.factor, p.factor, "{}", p.control);
    }
}

/// darktable's pickers (`agx.c:1823`, `:1832`, `:2043`, `:2052`, `:2072`), each a
/// denoised area: white and black relative exposure and Auto tune levels' both, the
/// subject kept within the new range (`:1103-1160`, `:1021-1040`), and the subject, with
/// its brightness too (`:1171-1220`). Fit to photo's, darktable's auto tune levels, is on
/// a line of pickers of its own under its label (`:2068-2076`).
#[test]
fn its_pickers_are_darktable_s() {
    const fn area(
        id: &'static str,
        slider: &'static str,
        writes: &'static [&'static str],
    ) -> DarktablePicker {
        DarktablePicker {
            id,
            slider,
            kind: PickerKind::Area,
            denoise: true,
            output: false,
            writes,
            settings: &[],
        }
    }
    let darktable = [
        area(WHITE, WHITE, &[WHITE, PIVOT]),
        area(BLACK, BLACK, &[BLACK, PIVOT]),
        area(FIT_TO_PHOTO, "", &[WHITE, BLACK, PIVOT]),
        area(PIVOT, PIVOT, &[PIVOT]),
        area(OUTPUT, OUTPUT, &[PIVOT, OUTPUT]),
    ];
    assert_eq!(crate::testing::pickers_on_sliders(&DEFINITION), darktable);
    // Fit to photo's line: its label, its picker, then Match Exposure, which has no
    // button: it is run from the tool's ⋯.
    let line = DEFINITION
        .rows()
        .find(|row| matches!(row, Row::Line { .. }))
        .unwrap();
    assert!(
        matches!(
            line,
            Row::Line {
                start: LineStart::Label("agx_fit_to_photo"),
                readouts: [],
                end: [
                    End::Picker("agx_fit_to_photo"),
                    End::Action(ActionEnd {
                        id: "agx_match_exposure",
                        face: Face::Hidden,
                        menu: [],
                        reads: [EXPOSURE_READ],
                        unported: false,
                    }),
                ],
            }
        ),
        "{line:?}"
    );
}

/// Copy from before writes darktable's `_set_post_curve_primaries_from_pre_callback`: both
/// masters 100 %, the boosts the attenuations and the reverse rotations the rotations,
/// each bound to darktable's parameter, the copy of the one before it, to the bit.
#[test]
fn copy_from_before_copies_the_primaries_before_the_curve_after_it() {
    let image = crate::testing::image();
    let mut values = DEFINITION.defaults();
    let before = [
        ("agx_red_fade", 12.0),
        ("agx_green_fade", 33.0),
        ("agx_blue_fade", 7.5),
        ("agx_red_hue_shift", -4.3),
        ("agx_green_hue_shift", 2.0),
        ("agx_blue_hue_shift", 29.9),
    ];
    for (id, value) in before {
        values.set(id, ControlValue::Number(value));
    }
    let writes = DynamicRange
        .action(
            "agx_copy_from_before",
            &values,
            &PublishedValues::new(),
            &image,
        )
        .unwrap();
    let written: Vec<(&str, f32)> = writes
        .iter()
        .map(|(id, value)| match value {
            ControlValue::Number(number) => (id, *number),
            other => panic!("{id}: {other:?}"),
        })
        .collect();
    assert_eq!(
        written,
        [
            ("agx_blue_hue_back", 29.9),
            ("agx_blue_restore", 7.5),
            ("agx_green_hue_back", 2.0),
            ("agx_green_restore", 33.0),
            ("agx_hue_back_all", 100.0),
            ("agx_red_hue_back", -4.3),
            ("agx_red_restore", 12.0),
            ("agx_restore_all", 100.0),
        ]
    );
    // Each copy binds to its original's parameter to the bit, as darktable copies it.
    let mut set: Vec<(&str, ControlValue)> = before
        .iter()
        .map(|&(id, value)| (id, ControlValue::Number(value)))
        .collect();
    set.extend(writes.iter().map(|(id, value)| (id, value.clone())));
    let settings = bind(&set);
    for colour in ["red", "green", "blue"] {
        for (after, before) in [("outset", "inset"), ("unrotation", "rotation")] {
            // The parameters keep darktable's names.
            let after = value(&settings, &format!("{colour}_{after}"));
            assert_eq!(after, value(&settings, &format!("{colour}_{before}")));
        }
    }
    assert_eq!(value(&settings, "master_outset_ratio"), None);
    assert_eq!(
        value(&settings, "master_unrotation_ratio"),
        Some(Value::Float(1.0))
    );
    assert!(
        DynamicRange
            .action("no_such_action", &values, &PublishedValues::new(), &image)
            .is_none()
    );
}

/// An action the tool lacks, among them Reset primaries' three of old, runs nothing.
#[test]
fn an_action_the_tool_lacks_runs_nothing() {
    let image = crate::testing::image();
    let values = DEFINITION.defaults();
    for action in [
        "primaries_nonexistent",
        "primaries_blender_like",
        "primaries_smooth",
        "primaries_unmodified",
    ] {
        let none = DynamicRange.action(action, &values, &PublishedValues::new(), &image);
        assert!(none.is_none(), "{action}");
    }
}

/// Read exposure is darktable's `_adjust_relative_exposure_from_exposure_params`,
/// restated in f64: black `(−8 + 0.5 e) · (1 + s)` and white `(4 + 0.8 e) · (1 + s)`,
/// each held to its range, at effective exposures of −2, 0, +0.7 and +3 EV, and at
/// the ends, and Fit margin at −50 %, +10 % and +200 %; the pivot kept at its
/// exposure, clamped into the new range as `_update_pivot_x` keeps it; with no effective
/// exposure read, as with Exposure off, those of 0.
#[test]
fn match_exposure_sets_the_range_from_the_effective_exposure() {
    let image = crate::testing::image();
    for e in [-2.0f32, 0.0, 0.7, 3.0, -5.0, 16.0, 30.0] {
        for s in [-50.0f32, 10.0, 200.0] {
            for pivot in [0.0f32, 5.0, -9.0] {
                let mut values = DEFINITION.defaults();
                values.set(SCALING, ControlValue::Number(s));
                values.set(PIVOT, ControlValue::Number(pivot));
                let mut read = PublishedValues::new();
                read.set(EXPOSURE_READ, e);
                let writes = DynamicRange
                    .action("agx_match_exposure", &values, &read, &image)
                    .unwrap();
                let scale = 1.0 + f64::from(s / 100.0);
                let e = f64::from(e);
                let black = ((-8.0 + 0.5 * e) * scale).clamp(-20.0, f64::from(-0.1f32));
                let white = ((4.0 + 0.8 * e) * scale).clamp(f64::from(0.1f32), 20.0);
                let (got_black, got_white) = (writes.number(BLACK), writes.number(WHITE));
                assert!((f64::from(got_black) - black).abs() < 1e-5, "{e} {s}");
                assert!((f64::from(got_white) - white).abs() < 1e-5, "{e} {s}");
                assert!((-20.0..=-0.1).contains(&got_black));
                assert!((0.1..=20.0).contains(&got_white));
                // `_update_pivot_x`: the pivot's exposure, clamped into the new range.
                let kept = pivot.clamp(got_black, got_white);
                let written = writes.get(PIVOT).map(|_| writes.number(PIVOT));
                assert_eq!(written.unwrap_or(pivot), kept, "{e} {s} {pivot}");
                assert_eq!(written.is_some(), kept != pivot);
                // Curve y gamma never (decision 63), nor anything else.
                assert!(
                    writes
                        .iter()
                        .all(|(id, _)| [BLACK, WHITE, PIVOT].contains(&id))
                );
            }
        }
    }
    // The ends: white at 0.1 and black at −20 at the low end, black at −0.1 and white
    // at 20 at the high end.
    let ends = |e: f32, s: f32| {
        let mut values = DEFINITION.defaults();
        values.set(SCALING, ControlValue::Number(s));
        let mut read = PublishedValues::new();
        read.set(EXPOSURE_READ, e);
        let writes = DynamicRange
            .action("agx_match_exposure", &values, &read, &image)
            .unwrap();
        (writes.number(BLACK), writes.number(WHITE))
    };
    assert_eq!(ends(-5.0, 10.0).1, 0.1);
    assert_eq!(ends(-20.0, 200.0).0, -20.0);
    assert_eq!(ends(16.0, 10.0).0, -0.1);
    assert_eq!(ends(30.0, 200.0).1, 20.0);
    // No effective exposure read, Exposure being off: `e` is 0, as darktable's.
    let values = DEFINITION.defaults();
    let none = DynamicRange
        .action(
            "agx_match_exposure",
            &values,
            &PublishedValues::new(),
            &image,
        )
        .unwrap();
    let mut zero = PublishedValues::new();
    zero.set(EXPOSURE_READ, 0.0);
    let from_zero = DynamicRange
        .action("agx_match_exposure", &values, &zero, &image)
        .unwrap();
    assert_eq!(none, from_zero);
    assert!(!none.is_empty());
}

/// The toe's and the shoulder's warnings show while the curve falls back, its
/// `fallback`, darktable's `need_convex_toe` and `need_concave_shoulder`: off at the
/// defaults; the shoulder's, then both, as contrast falls; the toe's with a narrow range
/// below the pivot and the shoulder's with one above it.
#[test]
fn the_curve_s_warnings_follow_its_fallback() {
    let image = crate::testing::image();
    let warned = |set: &[(&'static str, f32)]| {
        let mut values = DEFINITION.defaults();
        for &(id, value) in set {
            values.set(id, ControlValue::Number(value));
        }
        let curve = Curve::new(&curve_settings(&values));
        let toe = DynamicRange.warning(SHADOW_ROLL_OFF, &values, &image);
        let shoulder = DynamicRange.warning(HIGHLIGHT_ROLL_OFF, &values, &image);
        assert_eq!(
            (toe, shoulder),
            (curve.toe.fallback, curve.shoulder.fallback)
        );
        (toe, shoulder)
    };
    assert_eq!(warned(&[]), (false, false));
    // A low contrast: the shoulder first, then both.
    assert_eq!(warned(&[(CONTRAST, 1.0)]), (false, true));
    assert_eq!(warned(&[(CONTRAST, 0.5)]), (true, true));
    // A narrow range: below the pivot the toe's, above it the shoulder's.
    assert_eq!(warned(&[(BLACK, -2.0)]), (true, false));
    assert_eq!(warned(&[(WHITE, 2.0)]), (false, true));
    assert!(!DynamicRange.warning("other", &DEFINITION.defaults(), &image));
    assert_eq!(
        DEFINITION.warnings(),
        ["agx_highlight_roll_off", "agx_shadow_roll_off"]
    );
}

/// Set from above can run only while the primaries after tone mapping act, darktable's
/// `post_curve_primaries_available`: not while Reverse all or Disable adjustments is on.
#[test]
fn copy_from_before_is_unavailable_while_reverse_all_is_on_or_colour_adjustments_is_off() {
    let image = crate::testing::image();
    for (reverse, disable) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut values = DEFINITION.defaults();
        values.set("agx_reverse_all", ControlValue::Bool(reverse));
        values.set("agx_colour_adjustments", ControlValue::Bool(disable));
        let available = DynamicRange.available("agx_copy_from_before", &values, &image);
        assert_eq!(available, !reverse && !disable, "{reverse} {disable}");
        // Every control can change something.
        assert!(
            CONTROLS
                .iter()
                .all(|c| DynamicRange.available(c.id, &values, &image))
        );
    }
}

/// AgX's two actions, Match Exposure and Copy from before, are unavailable while another
/// method is chosen, whose page does not show what they write.
#[test]
fn agx_s_actions_are_unavailable_under_another_method() {
    let image = crate::testing::image();
    for (method, agx) in [(0, false), (1, true)] {
        let mut values = DEFINITION.defaults();
        values.set(METHOD, ControlValue::Choice(method));
        for action in ["agx_match_exposure", "agx_copy_from_before"] {
            assert_eq!(
                DynamicRange.available(action, &values, &image),
                agx,
                "{action}"
            );
        }
    }
}

/// The pivot's slider follows the input range as darktable's does (decision 30): it
/// holds black to white, its track the same, and steps by darktable's step for the
/// range's width, 0.5 EV over the widest 40 EV, 0.05 over 5, 0.01 over 3 and 0.1 over 12.
#[test]
fn the_pivot_s_slider_is_darktable_s_at_every_input_range() {
    for ((black, white), step) in [
        ((-20.0, 20.0), 0.5),
        ((-3.0, 2.0), 0.05),
        ((-1.0, 2.0), 0.01),
        ((-8.0, 4.0), 0.1),
    ] {
        let mut values = DEFINITION.defaults();
        values.set(BLACK, ControlValue::Number(black));
        values.set(WHITE, ControlValue::Number(white));
        let mut darktable = DARKTABLE;
        darktable[3] = pivot_slider(black, white);
        let differences = agx_sliders(&values, &darktable);
        assert!(
            differences.is_empty(),
            "{black} to {white}: {differences:#?}"
        );
        let range = DynamicRange.range(PIVOT, &values).unwrap();
        assert_eq!(
            (range.min, range.max, range.soft),
            (black, white, (black, white)),
            "{black} to {white}"
        );
        // In f32, as darktable computes it: 5 × 10⁻² is 0.049999997.
        assert!(
            (range.step - step).abs() < 1e-6,
            "{black} to {white}: {}",
            range.step
        );
    }
}

/// A reading at the operation's input: the area's mean, and each channel's minimum
/// and maximum.
fn reading(mean: [f32; 3], min: [f32; 3], max: [f32; 3]) -> Reading {
    let four = |[r, g, b]: [f32; 3]| [r, g, b, 1.0];
    Reading {
        input: crate::pick::Stats {
            mean: four(mean),
            min: four(min),
            max: four(max),
        },
        output: None,
        input_maximum: [1.0; 3],
        input_profile: None,
    }
}

/// A flat patch of working RGB `rgb`.
fn flat(rgb: [f32; 3]) -> Reading {
    reading(rgb, rgb, rgb)
}

/// Every control: the defaults, with `set` over them.
fn values_with(set: &[(&'static str, ControlValue)]) -> Controls {
    let mut values = DEFINITION.defaults();
    for (control, value) in set {
        values.set(control, value.clone());
    }
    values
}

fn pick(picker: &str, reading: &Reading, values: &Controls) -> Option<Picked> {
    let image = crate::testing::image();
    let keys = PickKeys::default();
    DynamicRange.pick(picker, reading, values, &image, &[], None, None, keys)
}

/// The controls `picked` writes, sorted.
fn written(picked: &Picked) -> Vec<&str> {
    let mut ids: Vec<&str> = picked.writes.iter().map(|(id, _)| id).collect();
    ids.sort_unstable();
    ids
}

fn sorted(mut ids: Vec<&str>) -> Vec<&str> {
    ids.sort_unstable();
    ids
}

/// darktable's `_epsilon`, widened.
const WIDE_EPSILON: f64 = 1e-6;

/// darktable's black or white of `v` at Fit margin `scaling` in percent,
/// restated in f64: `clamp(log2(max(ε, v) / 0.18) · (1 + s), low, high)`
/// (`agx.c:1103-1133`).
fn darktable_exposure(v: f32, scaling: f32, (low, high): (f64, f64)) -> f64 {
    let s = f64::from(scaling) / 100.0;
    let ev = (f64::from(v).max(WIDE_EPSILON) / 0.18).log2();
    (ev * (1.0 + s)).clamp(low, high)
}

const DARKTABLE_BLACK: (f64, f64) = (-20.0, -0.1);
const DARKTABLE_WHITE: (f64, f64) = (0.1, 20.0);

/// darktable's `_luminance_from_profile` restated in f64: the working profile's
/// RGB to XYZ D50, linear Rec2020 as lcms builds it, its Y row.
fn darktable_luminance([r, g, b]: [f32; 3]) -> f64 {
    let row = WorkingProfile::linear_rec2020().rgb_to_xyz_d50[1].map(f64::from);
    row[0] * f64::from(r) + row[1] * f64::from(g) + row[2] * f64::from(b)
}

fn number(picked: &Picked, control: &str) -> f64 {
    f64::from(picked.writes.number(control))
}

/// Black and white relative exposure from readings whose minimum and maximum differ by
/// channel, the minimum's smallest and the maximum's largest, scaled by Dynamic Range
/// scaling at −50 %, 0, +10 % and +200 %, within 1e-5 EV of darktable's arithmetic
/// in f64; Fit to photo's `agx_fit_to_photo` writing both. The pivot, at 0 EV, stays inside
/// each range, so none writes it.
#[test]
fn black_and_white_are_darktable_s_from_the_extremes_scaled() {
    let area = reading([0.3, 0.2, 0.25], [0.021, 0.0042, 0.013], [2.4, 1.1, 3.7]);
    let mut off = 0.0_f64;
    for scaling in [-50.0, 0.0, 10.0, 200.0] {
        let values = values_with(&[(SCALING, ControlValue::Number(scaling))]);
        let black = darktable_exposure(0.0042, scaling, DARKTABLE_BLACK);
        let white = darktable_exposure(3.7, scaling, DARKTABLE_WHITE);
        for (picker, want) in [
            (BLACK, vec![(BLACK, black)]),
            (WHITE, vec![(WHITE, white)]),
            (FIT_TO_PHOTO, vec![(BLACK, black), (WHITE, white)]),
        ] {
            let picked = pick(picker, &area, &values).unwrap();
            let ids = want.iter().map(|(id, _)| *id).collect();
            assert_eq!(written(&picked), sorted(ids), "{picker} at {scaling} %");
            for (control, want) in want {
                let got = number(&picked, control);
                off = off.max((got - want).abs());
                assert!(
                    (got - want).abs() <= 1e-5,
                    "{picker} at {scaling} %: {control} {got} for {want}"
                );
            }
            assert_eq!(picked.shown, Shown::default());
        }
    }
    println!("black and white within {off:.1e} EV of darktable's");
}

/// A minimum of 0, or below, is floored at darktable's `_epsilon` before its `log2`,
/// −17.46 EV at no scaling, and each of darktable's bounds is reached: black at −20 EV
/// and −0.1 EV, white at 0.1 EV and 20 EV.
#[test]
fn a_pick_floors_at_epsilon_and_reaches_darktable_s_bounds() {
    let at = |scaling: f32| values_with(&[(SCALING, ControlValue::Number(scaling))]);
    let exposure = |picker: &str, v: f32, scaling: f32| {
        let control = if picker == BLACK { BLACK } else { WHITE };
        number(&pick(picker, &flat([v; 3]), &at(scaling)).unwrap(), control)
    };
    let floored = exposure(BLACK, 0.0, 0.0);
    let expected = (WIDE_EPSILON / 0.18).log2();
    assert!((floored - expected).abs() <= 1e-5, "{floored}");
    assert!(floored > -20.0, "{floored} is not held at the bound");
    assert_eq!(exposure(BLACK, -0.3, 0.0), floored);
    for (picker, v, scaling, bound) in [
        (BLACK, 0.0, 200.0, -20.0),
        (BLACK, 0.18, 10.0, -0.1),
        (BLACK, 1.0, 10.0, -0.1),
        (WHITE, 1e6, 10.0, 20.0),
        (WHITE, 0.18, 10.0, 0.1),
        (WHITE, 0.0, 10.0, 0.1),
    ] {
        let got = exposure(picker, v, scaling);
        assert_eq!(
            got,
            f64::from(bound as f32),
            "{picker} of {v} at {scaling} %"
        );
        let darktable = match picker {
            BLACK => darktable_exposure(v, scaling, DARKTABLE_BLACK),
            _ => darktable_exposure(v, scaling, DARKTABLE_WHITE),
        };
        assert!(
            (got - darktable).abs() <= 1e-6,
            "{picker}: {got} for {darktable}"
        );
    }
}

/// The pivot keeps its exposure as `_update_pivot_x` keeps it: where the new range still
/// holds it, no pick writes it; where the range's move leaves it outside, the pick
/// writes it at the range's nearer end, the white or black it picked.
#[test]
fn the_pivot_is_written_only_where_the_new_range_clamps_it() {
    let pivot_at = |ev: f32| values_with(&[(PIVOT, ControlValue::Number(ev))]);
    // A white of log2(1.5 / 0.18) · 1.1, about 3.4 EV.
    let bright = flat([1.5; 3]);
    let picked = pick(WHITE, &bright, &pivot_at(2.0)).unwrap();
    assert_eq!(written(&picked), [WHITE]);
    let picked = pick(WHITE, &bright, &pivot_at(5.0)).unwrap();
    assert_eq!(written(&picked), sorted(vec![WHITE, PIVOT]));
    assert_eq!(picked.writes.number(PIVOT), picked.writes.number(WHITE));
    // A black of log2(0.01 / 0.18) · 1.1, about −4.6 EV.
    let dark = flat([0.01; 3]);
    let picked = pick(BLACK, &dark, &pivot_at(-4.0)).unwrap();
    assert_eq!(written(&picked), [BLACK]);
    let picked = pick(BLACK, &dark, &pivot_at(-8.0)).unwrap();
    assert_eq!(written(&picked), sorted(vec![BLACK, PIVOT]));
    assert_eq!(picked.writes.number(PIVOT), picked.writes.number(BLACK));
    // Both at once: the pivot held at the end it fell past.
    let area = reading([0.2; 3], [0.01; 3], [1.5; 3]);
    let picked = pick(FIT_TO_PHOTO, &area, &pivot_at(5.0)).unwrap();
    assert_eq!(written(&picked), sorted(vec![WHITE, BLACK, PIVOT]));
    assert_eq!(picked.writes.number(PIVOT), picked.writes.number(WHITE));
    let picked = pick(FIT_TO_PHOTO, &area, &pivot_at(1.0)).unwrap();
    assert_eq!(written(&picked), sorted(vec![WHITE, BLACK]));
}

/// The pivot picker sets the pivot at `log2(max(ε, Y) / 0.18)` of the mean's luminance
/// through the working profile, within 1e-5 EV of darktable's in f64, held within the
/// range: a bright area at white relative exposure, a dark one at black. It writes the
/// pivot alone.
#[test]
fn the_pivot_picker_sets_the_mean_s_exposure_within_the_range() {
    let values = values_with(&[
        (BLACK, ControlValue::Number(-6.0)),
        (WHITE, ControlValue::Number(4.0)),
    ]);
    for (rgb, want) in [
        ([0.18; 3], None),
        ([0.5, 0.3, 0.1], None),
        ([0.02, 0.06, 0.4], None),
        ([30.0, 20.0, 25.0], Some(4.0)),
        ([0.001, 0.002, 0.001], Some(-6.0)),
    ] {
        let picked = pick(PIVOT, &flat(rgb), &values).unwrap();
        assert_eq!(written(&picked), [PIVOT]);
        let y = darktable_luminance(rgb);
        let darktable = (y.max(WIDE_EPSILON) / 0.18).log2().clamp(-6.0, 4.0);
        let got = number(&picked, PIVOT);
        assert!(
            (got - darktable).abs() <= 1e-5,
            "{rgb:?}: {got} for {darktable}"
        );
        if let Some(end) = want {
            assert_eq!(got, end, "{rgb:?}");
        }
    }
}

/// darktable's curve settings at its scene-referred defaults but those given, its
/// parameters as darktable's params hold them (`_set_scene_referred_default_params`).
fn darktable_curve(pivot_x: f32, contrast: f32, auto_gamma: bool) -> CurveSettings {
    CurveSettings {
        range_black_relative_ev: -10.0,
        range_white_relative_ev: 6.5,
        curve_pivot_x: pivot_x,
        curve_pivot_y_linear_output: 0.18,
        curve_contrast_around_pivot: contrast,
        curve_linear_ratio_below_pivot: 0.0,
        curve_linear_ratio_above_pivot: 0.0,
        curve_toe_power: 1.5,
        curve_shoulder_power: 3.3,
        curve_gamma: 2.2,
        auto_gamma,
        curve_target_display_black_ratio: 0.0,
        curve_target_display_white_ratio: 1.0,
    }
}

/// Subject brightness's picker: the pivot moved to the area's exposure, and the output the
/// curve made from the values before the pick, so with the old pivot, gives the new
/// pivot's place, raised to darktable's `p->curve_gamma` (`_apply_auto_pivot_xy`,
/// `agx.c:1171-1200`), within 1e-5 EV and 1e-5 in the parameter of darktable's
/// arithmetic, restated in f64 around the curve `apertrust-color` ports. With Keep the
/// pivot on the diagonal on, darktable's `gui_changed` keeps `p->curve_gamma` at
/// `log2(output) / log2(pivot)` (`:1798-1804`), not the stored 2.2, which this tool
/// keeps; either way Curve y gamma is never written.
#[test]
fn the_pivot_output_picker_keeps_the_curve_s_linear_output_and_never_writes_the_gamma() {
    let mut off = (0.0_f64, 0.0_f64);
    for auto_gamma in [false, true] {
        for rgb in [[0.05; 3], [0.6, 0.5, 0.4], [2.0; 3]] {
            // The pivot at +1 EV, contrast 2.5: the curve before the pick.
            let values = values_with(&[
                (PIVOT, ControlValue::Number(1.0)),
                ("agx_contrast", ControlValue::Number(2.5)),
                ("agx_keep_s_shape", ControlValue::Bool(auto_gamma)),
            ]);
            let picked = pick(OUTPUT, &flat(rgb), &values).unwrap();
            assert_eq!(written(&picked), sorted(vec![PIVOT, OUTPUT]));
            let y = darktable_luminance(rgb);
            let ev = (y.max(WIDE_EPSILON) / 0.18).log2().clamp(-10.0, 6.5);
            let x = (ev + 10.0) / 16.5;
            let before = darktable_curve(11.0 / 16.5, 2.5, auto_gamma);
            // darktable's `p->curve_gamma` as its `gui_changed` leaves it.
            let gamma = if auto_gamma {
                0.18_f64.log2() / (11.0_f64 / 16.5).log2()
            } else {
                2.2
            };
            let curve = |settings: &CurveSettings| {
                let at = Curve::new(settings).eval(x as f32);
                f64::from(at).powf(gamma)
            };
            let want = curve(&before);
            let got = number(&picked, OUTPUT) / 100.0;
            off.0 = off.0.max((number(&picked, PIVOT) - ev).abs());
            off.1 = off.1.max((got - want).abs());
            assert!((number(&picked, PIVOT) - ev).abs() <= 1e-5, "{rgb:?}");
            assert!((got - want).abs() <= 1e-5, "{rgb:?}: {got} for {want}");
            // The curve with the new pivot would give another output.
            let after = darktable_curve(x as f32, 2.5, auto_gamma);
            assert!((curve(&after) - want).abs() > 1e-3, "{rgb:?}");
        }
    }
    println!("pivot within {:.1e} EV, output within {:.1e}", off.0, off.1);
}

#[test]
fn a_picker_it_does_not_run_gives_nothing() {
    let values = DEFINITION.defaults();
    assert_eq!(pick("exposure", &flat([0.18; 3]), &values), None);
    assert_eq!(pick("", &flat([0.18; 3]), &values), None);
}

/// The sliders of `rows`, in the page's order, groups and modes opened.
fn sliders_in(rows: &'static [Row]) -> Vec<&'static Slider> {
    rows.iter()
        .flat_map(|row| match row {
            Row::Slider(slider) => vec![slider],
            _ => sliders_in(row.rows()),
        })
        .collect()
}

/// darktable's HSV to RGB for a hue, saturation and value of 0 to 1, in the textbook form
/// (`f(n) = V - V·S·max(0, min(k, 4 - k, 1))`, `k = (n + 6H) mod 6`, for n = 5, 3 and 1),
/// not the six sectors `dt_HSV_2_RGB` writes out, so the two are compared.
fn textbook_rgb(hue: f64, saturation: f64, value: f64) -> [f64; 3] {
    [5.0, 3.0, 1.0].map(|n| {
        let k = (n + 6.0 * hue) % 6.0;
        value - value * saturation * k.min(4.0 - k).clamp(0.0, 1.0)
    })
}

/// darktable's stop `stop` of a purity track (`_update_hsv_for_purity`, `agx.c`) of the
/// primary at `hue_deg`, as `_paint_slider_gradient` places it over the hard range of a
/// slider whose soft range is `soft` within `hard`: its place and colour.
fn darktable_stop(
    stop: usize,
    hard: (f64, f64),
    soft: (f64, f64),
    hsv: impl Fn(f64) -> [f64; 3],
) -> (f64, [f64; 3]) {
    let position = stop as f64 / 19.0;
    let in_soft = soft.0 + position * (soft.1 - soft.0);
    let [h, s, v] = hsv(position);
    (
        (in_soft - hard.0) / (hard.1 - hard.0),
        textbook_rgb(h, s, v),
    )
}

/// Each colour's fade, restore, hue shift and hue back is painted as darktable paints it
/// (`_setup_purity_slider`, `_setup_hue_slider`, `_paint_slider_gradient`, `agx.c` at the
/// reference release): 20 stops, a fade from the colour at full saturation to white, a
/// restore from white to the colour, a hue shift the colour's hue from −60° to +60° at
/// 70 % saturation, a hue back the same reversed, red at 0°, green at 120°, blue at 240°;
/// each stop's colour and place compared with darktable's formulas, written out here, for
/// every primary and both directions. darktable gives them no soft range, so each stop
/// sits at its place in the range, and the two master sliders have no painted track.
#[test]
fn the_per_colour_tracks_are_darktable_s_stops_for_each_primary_and_direction() {
    let sliders = sliders_in(DEFINITION.tool.tabs[1].rows);
    let track = |id: &str| sliders.iter().find(|slider| slider.control == id).unwrap();
    for (colour, primary, hue_deg) in [
        ("red", Primary::Red, 0.0_f64),
        ("green", Primary::Green, 120.0),
        ("blue", Primary::Blue, 240.0),
    ] {
        for (suffix, attenuate) in [("fade", true), ("restore", false)] {
            let id = format!("agx_{colour}_{suffix}");
            let slider = track(&id);
            assert_eq!(
                slider.track,
                Track::AgxPurity { primary, attenuate },
                "{id}"
            );
            assert_eq!(slider.soft, None, "{id}");
            let ControlKind::Number { min, max, .. } = DEFINITION.control(&id).unwrap().kind else {
                panic!("{id} is a number");
            };
            let hard = (f64::from(min), f64::from(max));
            let stops = agx_stops(slider.track, (min, max), (min, max)).unwrap();
            assert_eq!(stops.len(), 20);
            for (stop, (place, colour)) in stops.into_iter().enumerate() {
                let (want_place, want) = darktable_stop(stop, hard, hard, |p| {
                    [hue_deg / 360.0, if attenuate { 1.0 - p } else { p }, 1.0]
                });
                assert!((f64::from(place) - want_place).abs() < 1e-6, "{id} {stop}");
                for c in 0..3 {
                    let got = f64::from(colour[c]);
                    assert!(
                        (got - want[c]).abs() < 1e-5,
                        "{id} {stop}: {colour:?} {want:?}"
                    );
                }
            }
        }
        for (suffix, reverse) in [("hue_shift", false), ("hue_back", true)] {
            let id = format!("agx_{colour}_{suffix}");
            let slider = track(&id);
            assert_eq!(slider.track, Track::AgxHue { primary, reverse }, "{id}");
            assert_eq!(slider.soft, None, "{id}");
            let ControlKind::Number { min, max, .. } = DEFINITION.control(&id).unwrap().kind else {
                panic!("{id} is a number");
            };
            let hard = (f64::from(min), f64::from(max));
            let stops = agx_stops(slider.track, (min, max), (min, max)).unwrap();
            for (stop, (place, colour)) in stops.into_iter().enumerate() {
                let (want_place, want) = darktable_stop(stop, hard, hard, |p| {
                    let offset = -60.0 + p * 120.0;
                    let offset = if reverse { -offset } else { offset };
                    [(hue_deg + offset + 360.0) % 360.0 / 360.0, 0.7, 1.0]
                });
                assert!((f64::from(place) - want_place).abs() < 1e-6, "{id} {stop}");
                for c in 0..3 {
                    let got = f64::from(colour[c]);
                    assert!(
                        (got - want[c]).abs() < 1e-5,
                        "{id} {stop}: {colour:?} {want:?}"
                    );
                }
            }
        }
    }
    for id in ["agx_restore_all", "agx_hue_back_all"] {
        assert_eq!(track(id).track, Track::Plain, "{id}");
    }
}

/// The ends of darktable's tracks, which a person sees: a fade runs from the colour to
/// white, a restore from white to the colour, a hue shift of red from magenta, 300°, to
/// yellow, 60°, at 70 % saturation, and a hue back the other way.
#[test]
fn the_tracks_ends_are_the_colour_white_and_the_hues_either_side() {
    let ends = |id: &str| {
        let slider = sliders_in(DEFINITION.tool.tabs[1].rows)
            .into_iter()
            .find(|slider| slider.control == id)
            .unwrap();
        let stops = agx_stops(slider.track, (0.0, 1.0), (0.0, 1.0)).unwrap();
        [stops[0].1, stops[19].1]
    };
    let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|c| (a[c] - b[c]).abs() < 1e-5);
    assert!(near(ends("agx_green_fade")[0], [0.0, 1.0, 0.0]));
    assert!(near(ends("agx_green_fade")[1], [1.0; 3]));
    assert!(near(ends("agx_blue_restore")[0], [1.0; 3]));
    assert!(near(ends("agx_blue_restore")[1], [0.0, 0.0, 1.0]));
    // Red, 60° below 0° and 60° above, saturation 0.7: magenta then yellow.
    assert!(near(ends("agx_red_hue_shift")[0], [1.0, 0.3, 1.0]));
    assert!(near(ends("agx_red_hue_shift")[1], [1.0, 1.0, 0.3]));
    assert!(near(ends("agx_red_hue_back")[0], [1.0, 1.0, 0.3]));
    assert!(near(ends("agx_red_hue_back")[1], [1.0, 0.3, 1.0]));
}
