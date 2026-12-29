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
use apertrust_operations::rgbcurve::{self, Mode, Norm};
use apertrust_plugin::{Kind, ParamValues};

use super::*;
use crate::check;

fn bind(set: &[(&str, ControlValue)]) -> Vec<Setting> {
    let image = crate::testing::image();
    let mut values = ToolValues::new();
    for (control, value) in set {
        values.set(control, value.clone());
    }
    let values = values.off_defaults(&Curves.defaults(&image, &Base::new(OPERATIONS, &image)));
    Curves.bind(&values, &image, &Base::new(OPERATIONS, &image))
}

fn points(points: &[[f32; 2]]) -> ControlValue {
    ControlValue::Points(points.to_vec())
}

/// The instances `settings` set.
fn instances(settings: &[Setting]) -> Vec<u32> {
    let mut instances: Vec<u32> = settings.iter().map(|setting| setting.instance).collect();
    instances.sort_unstable();
    instances.dedup();
    instances
}

/// `rgbcurve`'s settings for what the binding sets of `instance`, every other parameter at
/// its default.
fn operation_settings(settings: &[Setting], instance: u32) -> rgbcurve::Settings {
    let operation = apertrust_operations::operation(RGB_CURVE).unwrap();
    let mut params = ParamValues::new();
    for setting in settings.iter().filter(|s| s.instance == instance) {
        params.set(setting.param, setting.value.clone());
    }
    rgbcurve::settings(&operation.schema().resolve(&params).unwrap())
}

fn nodes(settings: &rgbcurve::Settings, c: usize) -> Vec<[f32; 2]> {
    let nodes = settings.curves[c].nodes.iter();
    nodes.map(|node| [node.x, node.y]).collect()
}

/// darktable's "contrast | medium (linear)" preset's nodes (`rgbcurve.c`, `init_presets`).
const MEDIUM: [[f32; 2]; 7] = [
    [0.0, 0.0],
    [0.08, 0.06],
    [0.17, 0.14],
    [0.5, 0.5],
    [0.83, 0.86],
    [0.92, 0.94],
    [1.0, 1.0],
];

/// darktable's "contrast compression" preset's red nodes, its points closest to black.
const COMPRESSION: [[f32; 2]; 6] = [
    [0.0, 0.0],
    [0.003862, 0.007782],
    [0.076613, 0.156182],
    [0.169355, 0.290352],
    [0.774194, 0.773852],
    [1.0, 1.0],
];

#[test]
fn its_options_are_an_options_group_last_on_every_tab() {
    DEFINITION.check().unwrap();
    let group = DEFINITION.tool.after.iter().find_map(|row| match row {
        Row::Group(group) => Some(group),
        _ => None,
    });
    let group = group.expect("a group after the tabs");
    assert_eq!((group.id, group.kind), ("options", GroupKind::Options));
    assert!(matches!(DEFINITION.tool.after.last(), Some(Row::Group(last)) if last.id == "options"));
    // Its title is a collapsible group's, so its name is as before.
    assert_eq!(
        crate::messages::group_title("curves", group.id, group.kind),
        "tool-curves-collapsible-options"
    );
}

#[test]
fn the_definition_holds_and_its_binding_sweeps_inside_the_schema() {
    Curves.definition().check().unwrap();
    let (accepted, rejected) = check::accept(&[&Curves], OPERATIONS);
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(accepted.len(), 1);
    let problems = check::sweep(&Curves, OPERATIONS, &crate::testing::image());
    assert!(problems.is_empty(), "{problems:?}");
    // It owns every parameter of each of rgb curve's three instances, each once.
    let schema = apertrust_operations::operation(RGB_CURVE).unwrap().schema();
    for instance in 0..3 {
        let own: Vec<&str> = (OWNS.iter())
            .filter(|owned| owned.instance == instance)
            .map(|owned| owned.param)
            .collect();
        let params: Vec<&str> = schema.params.iter().map(|param| param.name).collect();
        assert_eq!(own, params, "instance {instance}");
    }
}

#[test]
fn it_has_no_slider_as_darktable_s_rgb_curve_has_none() {
    // darktable's rgb curve draws its curve, lists and a toggle (`src/iop/rgbcurve.c`,
    // `gui_init`): `docs/tools/curves.md`'s slider table is empty.
    let differences = crate::testing::slider_differences(&Curves, &DEFINITION.defaults(), &[]);
    assert!(differences.is_empty(), "{differences:#?}");
}

#[test]
fn luma_s_instance_binds_every_value_and_the_others_only_off_their_defaults() {
    assert!(bind(&[]).is_empty());
    // A straight Luma curve still binds Luma's instance whole, at its values.
    let straight_luma = [[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]];
    let settings = bind(&[(LUMA, points(&straight_luma))]);
    assert_eq!(instances(&settings), [0]);
    let luma = operation_settings(&settings, 0);
    assert_eq!(luma.mode, Mode::Linked);
    assert!(!luma.compensate_middle_grey);
    assert_eq!(luma.preserve_colors, Norm::Luminance);
    assert_eq!(nodes(&luma, 0), straight_luma);
    assert_eq!(luma.curves[0].interpolation, Interpolation::MonotoneHermite);
    // Preserve colours alone binds Luma's instance with it.
    let settings = bind(&[(PRESERVE, ControlValue::Choice(1))]);
    assert_eq!(operation_settings(&settings, 0).preserve_colors, Norm::Max);
    // RGB's and the channels' instances run off their defaults only.
    for (set, runs) in [
        (vec![(RGB, points(&straight_luma))], &[0][..]),
        (vec![(RGB, points(&MEDIUM))], &[0, 1]),
        (vec![(RGB_SHAPE, ControlValue::Choice(0))], &[0, 1]),
        (vec![(RGB_MIDDLE_GREY, ControlValue::Bool(true))], &[0, 1]),
        (vec![(GREEN, points(&MEDIUM))], &[0, 2]),
        (vec![(BLUE_SHAPE, ControlValue::Choice(1))], &[0, 2]),
        (
            vec![(CHANNELS_MIDDLE_GREY, ControlValue::Bool(true))],
            &[0, 2],
        ),
        // A first point off (0, 0) is off the straight line.
        (vec![(RED, points(&[[0.1, 0.1], [1.0, 1.0]]))], &[0, 2]),
    ] {
        assert_eq!(instances(&bind(&set)), runs, "{set:?}");
    }
    for settings in bind(&[(RGB, points(&MEDIUM)), (BLUE, points(&MEDIUM))]) {
        check::setting(&Curves, OPERATIONS, &settings).unwrap();
    }
}

#[test]
fn each_instance_binds_its_setup_and_its_curves() {
    let settings = bind(&[
        (RGB, points(&MEDIUM)),
        (RGB_SHAPE, ControlValue::Choice(1)),
        (GREEN, points(&COMPRESSION)),
        (BLUE_SHAPE, ControlValue::Choice(0)),
        (CHANNELS_MIDDLE_GREY, ControlValue::Bool(true)),
    ]);
    let rgb = operation_settings(&settings, 1);
    assert_eq!(rgb.mode, Mode::Linked);
    assert_eq!(rgb.preserve_colors, Norm::None);
    assert_eq!(nodes(&rgb, 0), MEDIUM);
    assert_eq!(rgb.curves[0].interpolation, Interpolation::CatmullRom);
    assert!(!rgb.compensate_middle_grey);
    let channels = operation_settings(&settings, 2);
    assert_eq!(channels.mode, Mode::Independent);
    assert!(channels.compensate_middle_grey);
    assert_eq!(nodes(&channels, 0), CORNERS);
    assert_eq!(nodes(&channels, 1), COMPRESSION);
    assert_eq!(nodes(&channels, 2), CORNERS);
    let types: Vec<Interpolation> = (channels.curves.iter())
        .map(|curve| curve.interpolation)
        .collect();
    assert_eq!(
        types,
        [
            Interpolation::MonotoneHermite,
            Interpolation::MonotoneHermite,
            Interpolation::CubicSpline
        ]
    );
}

#[test]
fn each_option_is_rgb_curve_s_value_of_darktable_s_name() {
    let schema = apertrust_operations::operation(RGB_CURVE).unwrap().schema();
    let choices = |param: &str| match schema.param(param).map(|param| param.kind) {
        Some(Kind::Choice { choices, .. }) => choices,
        _ => panic!("{param} is a choice"),
    };
    for ((option, value), shape) in SHAPE_VALUES.iter().zip(SHAPES) {
        assert_eq!(*option, shape);
        let darktable = ["cubic_spline", "catmull_rom", "monotone_hermite"][*value as usize];
        assert_eq!(choices("curve_type_0")[*value as usize], darktable);
    }
    for ((option, value), norm) in NORM_VALUES.iter().zip(NORMS) {
        assert_eq!(*option, norm);
        assert_eq!(choices("preserve_colors")[*value as usize], norm);
    }
}

#[test]
fn middle_grey_in_the_centre_moves_its_instance_s_points_to_the_new_scale() {
    let image = crate::testing::image();
    let profile = WorkingProfile::linear_rec2020();
    let mut values = DEFINITION.defaults();
    values.set(RED, points(&MEDIUM));
    values.set(RGB, points(&MEDIUM));
    values.set(CHANNELS_MIDDLE_GREY, ControlValue::Bool(true));
    let on = Curves.follow(CHANNELS_MIDDLE_GREY, &values, &image);
    // Red, Green and Blue move, RGB does not.
    let mut moved: Vec<&str> = on.iter().map(|(id, _)| id).collect();
    moved.sort_unstable();
    assert_eq!(moved, [BLUE, GREEN, RED]);
    let Some(ControlValue::Points(red)) = on.get(RED) else {
        panic!("red moves");
    };
    for (moved, &[x, y]) in red.iter().zip(&MEDIUM) {
        let want = [x, y].map(|v| match v {
            0.0 | 1.0 => v,
            _ => profile.compensate_middle_grey(v),
        });
        assert_eq!(*moved, want);
    }
    assert_eq!(on.get(GREEN), Some(&points(&CORNERS)));
    // Turned off, they come back within f32's rounding.
    values.set(RED, points(red));
    values.set(CHANNELS_MIDDLE_GREY, ControlValue::Bool(false));
    let Some(ControlValue::Points(back)) = Curves
        .follow(CHANNELS_MIDDLE_GREY, &values, &image)
        .get(RED)
        .cloned()
    else {
        panic!("red moves back");
    };
    for (back, point) in back.iter().zip(&MEDIUM) {
        assert!((back[0] - point[0]).abs() < 1e-5 && (back[1] - point[1]).abs() < 1e-5);
    }
}

#[test]
fn a_point_the_new_scale_brings_closer_than_the_gap_goes() {
    // darktable's contrast compression, made linear: its point at 0.003862 falls within
    // the gap of black, so it goes, and the curve stays one the control takes.
    let image = crate::testing::image();
    let mut values = DEFINITION.defaults();
    values.set(LUMA, points(&COMPRESSION));
    values.set(LUMA_MIDDLE_GREY, ControlValue::Bool(false));
    let off = Curves.follow(LUMA_MIDDLE_GREY, &values, &image);
    let Some(ControlValue::Points(moved)) = off.get(LUMA) else {
        panic!("luma moves");
    };
    assert_eq!(moved.len(), COMPRESSION.len() - 1);
    assert!(points_hold(moved), "{moved:?}");
    assert_eq!(
        apart(&[[0.0, 0.0], [0.001, 0.5], [0.999, 0.6], [1.0, 1.0]]),
        [[0.0, 0.0], [1.0, 1.0]]
    );
}

#[test]
fn a_curve_draws_through_its_points_by_its_tab_s_shape() {
    let mut values = DEFINITION.defaults();
    let straight_one = [[0.0, 0.0], [0.3, 0.3], [1.0, 1.0]];
    values.set(RGB, points(&straight_one));
    let identity = Curves.curve(RGB, &values).unwrap();
    assert_eq!(identity(0.123), 0.123);
    for shape in 0..3 {
        values.set(BLUE, points(&MEDIUM));
        values.set(BLUE_SHAPE, ControlValue::Choice(shape));
        let drawn = Curves.curve(BLUE, &values).unwrap();
        for [x, y] in MEDIUM {
            assert!((drawn(x) - y).abs() < 1e-6, "{shape}: {x}");
        }
    }
    assert!(Curves.curve(LUMA_SHAPE, &values).is_none());
}

/// Past its last point the curve is drawn as `rgbcurve` renders it, the power law fitted to
/// the curve's tail, not the last segment's cubic carried on: a curve whose end is moved
/// left along the top stays at the top to its right, whatever the shape.
#[test]
fn a_curve_past_its_last_point_goes_on_by_the_power_law() {
    let mut values = DEFINITION.defaults();
    // The cubic spline's last segment, carried on, falls to 0.3 here.
    let ends_high = [[0.0, 0.0], [0.1, 1.0], [0.55, 1.0]];
    for shape in 0..3 {
        values.set(BLUE, points(&ends_high));
        values.set(BLUE_SHAPE, ControlValue::Choice(shape));
        let drawn = Curves.curve(BLUE, &values).unwrap();
        for x in [0.6, 0.775, 1.0] {
            assert!(drawn(x) > 0.99, "{shape}: {x} is {}", drawn(x));
        }
        // The points themselves are still on it.
        assert!((drawn(0.55) - 1.0).abs() < 1e-6, "{shape}");
    }
}

#[test]
fn a_tab_shows_its_dot_while_its_curve_is_off_the_straight_line() {
    let mut values = DEFINITION.defaults();
    let tabs = [LUMA, RGB, RED, GREEN, BLUE];
    assert!(tabs.iter().all(|tab| !Curves.tab_set(tab, &values)));
    // Points on the diagonal keep it straight; a shape or Middle grey alone sets no dot.
    values.set(RGB, points(&[[0.0, 0.0], [0.3, 0.3], [1.0, 1.0]]));
    values.set(GREEN_SHAPE, ControlValue::Choice(0));
    values.set(CHANNELS_MIDDLE_GREY, ControlValue::Bool(true));
    assert!(tabs.iter().all(|tab| !Curves.tab_set(tab, &values)));
    values.set(GREEN, points(&MEDIUM));
    values.set(LUMA, points(&[[0.0, 0.1], [1.0, 1.0]]));
    for tab in tabs {
        assert_eq!(
            Curves.tab_set(tab, &values),
            [LUMA, GREEN].contains(&tab),
            "{tab}"
        );
    }
}

/// darktable's rgb curve instance at `setup`: `curve_autoscale` and `preserve_colors`,
/// each curve through `curves` with its `curve_type`, and `compensate_middle_grey`, every
/// other node at darktable's stored zero.
fn stored(
    (autoscale, preserve): (u32, u32),
    curves: [(&[[f32; 2]], u32); 3],
    compensate: bool,
) -> ParamValues {
    let mut stored = ParamValues::new();
    for (c, (nodes, kind)) in curves.into_iter().enumerate() {
        for (k, [x_param, y_param]) in NODES[c].iter().enumerate() {
            let [x, y] = nodes.get(k).copied().unwrap_or([0.0, 0.0]);
            stored.set(x_param, Value::Float(x));
            stored.set(y_param, Value::Float(y));
        }
        stored.set(COUNTS[c], Value::Int(nodes.len() as i64));
        stored.set(TYPES[c], Value::Choice(kind));
    }
    stored.set("curve_autoscale", Value::Choice(autoscale));
    stored.set("compensate_middle_grey", Value::Bool(compensate));
    stored.set("preserve_colors", Value::Choice(preserve));
    stored
}

/// Every value darktable can store in each of Curves' setups comes back from `unbind`
/// then `bind` (decision 51), but what the setup never reads: a linked instance's green
/// and blue curves, an independent one's preserve colours, the nodes past a count.
#[test]
fn darktable_s_values_round_trip_through_each_tab() {
    let image = crate::testing::image();
    let reads = |_: &str, param: &str, stored: &ParamValues| read_by_setup(param, stored);
    let mut problems = Vec::new();
    let unread: [(&[[f32; 2]], u32); 2] = [(&MEDIUM, 0), (&COMPRESSION, 1)];
    for kind in 0..3 {
        for compensate in [false, true] {
            for (curve, other) in [(&MEDIUM[..], &COMPRESSION[..]), (&COMPRESSION, &MEDIUM)] {
                let curves = [(curve, kind), unread[0], unread[1]];
                for setup in (1..=6).map(|norm| (LINKED, norm)) {
                    let mut params = Params::new();
                    params.set(RGB_CURVE, 0, stored(setup, curves, compensate));
                    problems.extend(check::round_trip(
                        &Curves, OPERATIONS, &params, &image, &reads,
                    ));
                }
                // RGB's, bent so its instance runs, beside Luma's.
                let mut params = Params::new();
                params.set(RGB_CURVE, 0, stored((LINKED, 1), curves, false));
                params.set(RGB_CURVE, 1, stored((LINKED, NONE), curves, compensate));
                problems.extend(check::round_trip(
                    &Curves, OPERATIONS, &params, &image, &reads,
                ));
                // Red, Green and Blue's, each curve its own, preserve colours unread.
                let channels = [(curve, kind), (other, 2 - kind), (&MEDIUM[..], 1)];
                let mut params = Params::new();
                params.set(RGB_CURVE, 2, stored((INDEPENDENT, 4), channels, compensate));
                problems.extend(check::round_trip(
                    &Curves, OPERATIONS, &params, &image, &reads,
                ));
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn a_straight_channel_instance_at_darktable_s_defaults_does_not_come_back() {
    // Curves does not run RGB's or the channels' instance at its defaults (decision 140),
    // so darktable's instance at its defaults imports as its tab at the defaults and is
    // not bound again: the round trip's departure, in pixels with a negative channel.
    let image = crate::testing::image();
    let reads = |_: &str, param: &str, stored: &ParamValues| read_by_setup(param, stored);
    let corners: [(&[[f32; 2]], u32); 3] = [(&CORNERS, 2), (&CORNERS, 2), (&CORNERS, 2)];
    let mut params = Params::new();
    params.set(RGB_CURVE, 2, stored((INDEPENDENT, 1), corners, false));
    let controls = Curves.unbind(&params).unwrap();
    let defaults = DEFINITION.defaults();
    assert!(
        controls
            .iter()
            .all(|(id, value)| defaults.get(id) == Some(value))
    );
    let problems = check::round_trip(&Curves, OPERATIONS, &params, &image, &reads);
    assert!(
        problems.iter().all(|p| p.contains("curve_autoscale")),
        "{problems:#?}"
    );
}

#[test]
fn darktable_s_setup_names_curves_instance() {
    let curves: [(&[[f32; 2]], u32); 3] = [(&MEDIUM, 2), (&CORNERS, 2), (&CORNERS, 2)];
    for (setup, instance) in [
        ((LINKED, 1), 0),
        ((LINKED, 6), 0),
        ((LINKED, NONE), 1),
        ((INDEPENDENT, 1), 2),
        ((INDEPENDENT, NONE), 2),
    ] {
        let stored = stored(setup, curves, false);
        assert_eq!(
            Curves.instance_of(RGB_CURVE, &stored),
            instance,
            "{setup:?}"
        );
    }
}

#[test]
fn nodes_no_curve_holds_are_unbound() {
    let close = [[0.0, 0.0], [0.5, 0.5], [0.501, 0.6], [1.0, 1.0]];
    let curves: [(&[[f32; 2]], u32); 3] = [(&close, 2), (&CORNERS, 2), (&CORNERS, 2)];
    let mut params = Params::new();
    params.set(RGB_CURVE, 0, stored((LINKED, 1), curves, false));
    assert_eq!(
        Curves.unbind(&params),
        Err(Unbound::Value {
            control: LUMA,
            param: COUNTS[0],
        })
    );
}

/// A reading whose input's mean is `mean`, its minimum half of it and its maximum twice it.
fn reading(mean: [f32; 4]) -> Reading {
    Reading {
        input: crate::pick::Stats {
            mean,
            min: mean.map(|v| v / 2.0),
            max: mean.map(|v| v * 2.0),
        },
        output: None,
        input_maximum: [1.0; 3],
        input_profile: None,
    }
}

/// `picker`'s pick of `reading` on the tab `tab` over `values`, after the last `last`.
fn pick(
    picker: &str,
    reading: &Reading,
    values: &Controls,
    tab: &str,
    last: Option<&Reading>,
) -> Picked {
    let image = crate::testing::image();
    Curves
        .pick(
            picker,
            reading,
            values,
            &image,
            &[],
            Some(tab),
            last,
            PickKeys::default(),
        )
        .unwrap()
}

fn mark(picked: &Picked) -> CurveMark {
    picked.shown.curve.unwrap()
}

/// One histogram for the tool: `rgbcurve`'s readout of its input, which the session reads at
/// the tool's input whatever the tab shown (decision 140).
#[test]
fn one_histogram_for_the_tool_each_tab_drawing_its_channels() {
    let [readout] = DEFINITION.readouts else {
        panic!("{:?}", DEFINITION.readouts);
    };
    assert_eq!(
        (readout.id, readout.operation),
        (rgbcurve::INPUT_HISTOGRAM, "rgbcurve")
    );
    assert_eq!(Curves.drawn_readout(&DEFINITION.defaults()), Some(readout));
    assert_eq!(HISTOGRAM_CHANNELS, rgbcurve::HISTOGRAM_CHANNELS);
    // Each tab's own histograms: luminance on Luma, the three channels over it on RGB.
    let values = DEFINITION.defaults();
    let drawn = [LUMA, RGB, RED, GREEN, BLUE].map(|curve| histograms(curve, &values));
    let expected: [&[usize]; 5] = [&[3], &[3, 0, 1, 2], &[0], &[1], &[2]];
    assert_eq!(drawn, expected);
    assert_eq!(histograms_drawn(&values), [0, 1, 2, 3]);
}

/// Each tab draws its histograms on its own curve's axis, its instance's Middle grey in the
/// centre: the compensated set while it is on, the linear one while it is off, whatever
/// Luma's, where the reading is counted.
#[test]
fn each_tab_draws_the_histograms_on_its_own_curve_s_axis() {
    let compensated = |middle_greys: &[&'static str]| {
        let mut values = DEFINITION.defaults();
        for &middle_grey in middle_greys {
            values.set(middle_grey, ControlValue::Bool(true));
        }
        values
    };
    let c = HISTOGRAM_CHANNELS;
    // Luma's on, as darktable's presets set it, the others off.
    let values = compensated(&[LUMA_MIDDLE_GREY]);
    let drawn = [LUMA, RGB, RED, GREEN, BLUE].map(|curve| histograms(curve, &values));
    let expected: [&[usize]; 5] = [&[c + 3], &[3, 0, 1, 2], &[0], &[1], &[2]];
    assert_eq!(drawn, expected);
    assert_eq!(histograms_drawn(&values), [0, 1, 2, 3, c + 3]);
    // Red, Green and Blue's alone on.
    let values = compensated(&[CHANNELS_MIDDLE_GREY]);
    let drawn = [LUMA, RGB, RED, GREEN, BLUE].map(|curve| histograms(curve, &values));
    let expected: [&[usize]; 5] = [&[3], &[3, 0, 1, 2], &[c], &[c + 1], &[c + 2]];
    assert_eq!(drawn, expected);
    // RGB's alone on.
    let values = compensated(&[RGB_MIDDLE_GREY]);
    assert_eq!(histograms(RGB, &values), [c + 3, c, c + 1, c + 2]);
    assert_eq!(histograms(LUMA, &values), [3]);
}

#[test]
fn a_pick_on_each_tab_reads_its_channel_at_its_instance() {
    let tabs = [
        (LUMA, 0, 3),
        (RGB, 1, 3),
        (RED, 2, 0),
        (GREEN, 2, 1),
        (BLUE, 2, 2),
    ];
    let values = DEFINITION.defaults();
    let read = reading([0.1, 0.2, 0.3, 0.4]);
    for (tab, instance, channel) in tabs {
        for picker in [POINT, AREA] {
            assert_eq!(Curves.picker_instance(picker, Some(tab)), instance, "{tab}");
            let mark = mark(&pick(picker, &read, &values, tab, None));
            assert_eq!(mark.curve, tab);
            assert_eq!(mark.mean, read.input.mean[channel], "{tab}, {picker}");
        }
    }
    // Luma's and RGB's tone is the working space's luminance, as darktable's pickers read it
    // in every linked setup, not the mean of the three; Red, Green and Blue read their
    // channel, with no tone.
    let luminance = WorkingProfile::linear_rec2020().rgb_to_xyz_d50[1];
    assert_eq!(Curves.tone(POINT, Some(LUMA)), Some(luminance));
    assert_eq!(Curves.tone(AREA, Some(RGB)), Some(luminance));
    assert_ne!(luminance, [1.0 / 3.0; 3]);
    assert!(
        [RED, GREEN, BLUE]
            .iter()
            .all(|&tab| Curves.tone(POINT, Some(tab)).is_none())
    );
    // With no tab, Luma's.
    assert_eq!(Curves.picker_instance(POINT, None), 0);
    assert_eq!(Curves.tone(POINT, None), Some(luminance));
}

#[test]
fn area_marks_its_darkest_to_brightest_and_point_its_one_tone() {
    let values = DEFINITION.defaults();
    let read = reading([0.2, 0.2, 0.2, 0.2]);
    let area = mark(&pick(AREA, &read, &values, RED, None));
    assert_eq!([area.low, area.mean, area.high], [0.1, 0.2, 0.4]);
    let point = mark(&pick(POINT, &read, &values, RED, None));
    assert_eq!([point.low, point.mean, point.high], [0.2; 3]);
    // On the curve's axes: middle grey compensated while its instance's toggle is on.
    let mut values = values;
    values.set(CHANNELS_MIDDLE_GREY, ControlValue::Bool(true));
    let compensated = mark(&pick(POINT, &read, &values, GREEN, None));
    let profile = WorkingProfile::linear_rec2020();
    assert_eq!(compensated.mean, profile.compensate_middle_grey(0.2));
}

#[test]
fn a_pick_adds_a_point_on_the_curve_as_it_renders() {
    let mut values = DEFINITION.defaults();
    // On the straight line the curve stays straight, the identity.
    let picked = pick(POINT, &reading([0.0, 0.0, 0.0, 0.3]), &values, LUMA, None);
    let added = vec![[0.0, 0.0], [0.3, 0.3], [1.0, 1.0]];
    assert_eq!(picked.writes.get(LUMA), Some(&ControlValue::Points(added)));
    assert_eq!(mark(&picked).point, 0.3);
    // On a curve, at the height it draws there.
    values.set(RED, points(&MEDIUM));
    let before = Curves.curve(RED, &values).unwrap();
    let picked = pick(AREA, &reading([0.6, 0.0, 0.0, 0.0]), &values, RED, None);
    let Some(ControlValue::Points(added)) = picked.writes.get(RED) else {
        panic!("{picked:?}");
    };
    assert_eq!(added.len(), MEDIUM.len() + 1);
    assert!(added.contains(&[0.6, before(0.6)]), "{added:?}");
    assert!(points_hold(added));
    // With Middle grey in the centre, at the height Luma's instance renders, through the
    // nodes made linear, rather than the one drawn.
    let one = [[0.0, 0.0], [0.25, 0.35], [1.0, 1.0]];
    values.set(LUMA, points(&one));
    values.set(LUMA_MIDDLE_GREY, ControlValue::Bool(true));
    let tone = WorkingProfile::linear_rec2020().uncompensate_middle_grey(0.5);
    let picked = pick(POINT, &reading([0.0, 0.0, 0.0, tone]), &values, LUMA, None);
    let Some(ControlValue::Points(added)) = picked.writes.get(LUMA) else {
        panic!("{picked:?}");
    };
    let [x, y] = added[2];
    let rendered = LumaCurve::new(&one).unwrap().at(x);
    assert!((y - rendered).abs() < 1e-6, "{y} against {rendered}");
    let drawn = Curves.curve(LUMA, &values).unwrap();
    assert!((y - drawn(x)).abs() > 1e-3, "the curve drawn is another");
}

#[test]
fn a_pick_near_a_point_or_outside_the_ends_selects_one() {
    let mut values = DEFINITION.defaults();
    let near = [[0.0, 0.0], [0.5, 0.6], [1.0, 1.0]];
    values.set(LUMA, points(&near));
    let picked = pick(POINT, &reading([0.0, 0.0, 0.0, 0.52]), &values, LUMA, None);
    assert!(picked.writes.is_empty(), "{picked:?}");
    assert_eq!(mark(&picked).point, 0.5);
    // An end moved in leaves the tones past it to the end.
    values.set(LUMA, points(&[[0.2, 0.0], [1.0, 1.0]]));
    let picked = pick(POINT, &reading([0.0, 0.0, 0.0, 0.1]), &values, LUMA, None);
    assert!(picked.writes.is_empty(), "{picked:?}");
    assert_eq!(mark(&picked).point, 0.2);
    // A full curve takes no more: the nearest point.
    let full: Vec<[f32; 2]> = (0..MAX_POINTS)
        .map(|k| {
            let x = k as f32 / (MAX_POINTS - 1) as f32;
            [x, x]
        })
        .collect();
    let third = full[2][0];
    values.set(LUMA, ControlValue::Points(full));
    // 0.08 is more than the reach from both points beside it, 0.0263 and 0.0274.
    let picked = pick(POINT, &reading([0.0, 0.0, 0.0, 0.08]), &values, LUMA, None);
    assert!(picked.writes.is_empty(), "{picked:?}");
    assert_eq!(mark(&picked).point, third);
}

#[test]
fn a_drag_leaves_one_point_where_it_ends_and_a_moved_point_stays() {
    let mut values = DEFINITION.defaults();
    values.set(GREEN, points(&MEDIUM));
    let first = reading([0.0, 0.45, 0.0, 0.0]);
    let picked = pick(AREA, &first, &values, GREEN, None);
    let Some(ControlValue::Points(once)) = picked.writes.get(GREEN).cloned() else {
        panic!("{picked:?}");
    };
    values.set(GREEN, ControlValue::Points(once.clone()));
    // The next step takes the point the first added out before it adds its own.
    let second = reading([0.0, 0.65, 0.0, 0.0]);
    let picked = pick(AREA, &second, &values, GREEN, Some(&first));
    let Some(ControlValue::Points(twice)) = picked.writes.get(GREEN) else {
        panic!("{picked:?}");
    };
    assert_eq!(twice.len(), MEDIUM.len() + 1);
    assert!(twice.iter().all(|p| p[0] != 0.45) && twice.iter().any(|p| p[0] == 0.65));
    // Once moved, the point is the photographer's, and stays.
    let moved: Vec<[f32; 2]> = (once.iter())
        .map(|&[x, y]| if x == 0.45 { [x, y + 0.05] } else { [x, y] })
        .collect();
    values.set(GREEN, ControlValue::Points(moved));
    let picked = pick(AREA, &second, &values, GREEN, Some(&first));
    let Some(ControlValue::Points(kept)) = picked.writes.get(GREEN) else {
        panic!("{picked:?}");
    };
    assert_eq!(kept.len(), MEDIUM.len() + 2);
}

/// Works on (decision 151) binds no parameter, at either place: the settings of a bent
/// curve are the same on Captured light and on Final tones, and Final tones alone, every
/// curve straight, binds nothing, as the tool on at its defaults.
#[test]
fn works_on_binds_no_parameter() {
    let bent = (LUMA, points(&[[0.0, 0.0], [0.4, 0.6], [1.0, 1.0]]));
    let final_tones = (WORKS_ON, ControlValue::Choice(FINAL_TONES));
    assert_eq!(bind(&[bent.clone(), final_tones.clone()]), bind(&[bent]));
    assert_eq!(bind(&[final_tones]), []);
}

/// Final tones places the operation at its second slot, Captured light and no value at its
/// first; the header says The light as captured or The finished picture (decision 151).
#[test]
fn works_on_chooses_the_slot_and_what_the_header_says() {
    let mut values = ToolValues::new();
    let mut shown = DEFINITION.defaults();
    assert!(!Curves.second_slot(&values));
    assert_eq!(Curves.works_on(&shown), Some(WorksOn::Scene));
    for (place, second, says) in [
        (CAPTURED_LIGHT, false, WorksOn::Scene),
        (FINAL_TONES, true, WorksOn::Display),
    ] {
        values.set(WORKS_ON, ControlValue::Choice(place));
        shown.set(WORKS_ON, ControlValue::Choice(place));
        assert_eq!(
            Curves.second_slot(&values),
            second,
            "{}",
            PLACES[place as usize]
        );
        assert_eq!(
            Curves.works_on(&shown),
            Some(says),
            "{}",
            PLACES[place as usize]
        );
    }
}

/// Each of Works on's options has its own tooltip (decision 151).
#[test]
fn each_works_on_option_has_its_own_tooltip() {
    let known: std::collections::BTreeSet<String> =
        apertrust_ui::i18n::message_ids().into_iter().collect();
    for place in PLACES {
        let id = crate::messages::option_promise("curves", WORKS_ON, place);
        assert!(known.contains(&id), "{id}");
    }
}
