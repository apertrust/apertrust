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

use apertrust_color::RgbNorm;
use apertrust_operations::OPERATIONS;
use apertrust_operations::rgblevels::{self, Mode};
use apertrust_plugin::{Kind, ParamValues};

use super::*;
use crate::check;
use crate::mapping::{Params, Unbound};

fn bind(set: &[(&str, ControlValue)]) -> Vec<Setting> {
    let image = crate::testing::image();
    let mut values = ToolValues::new();
    for (control, value) in set {
        values.set(control, value.clone());
    }
    let values = values.off_defaults(&Levels.defaults(&image));
    Levels.bind(&values, &image, &Base::new(OPERATIONS, &image))
}

fn number(value: f32) -> ControlValue {
    ControlValue::Number(value)
}

/// The instances `settings` set.
fn instances(settings: &[Setting]) -> Vec<u32> {
    let mut instances: Vec<u32> = settings.iter().map(|setting| setting.instance).collect();
    instances.sort_unstable();
    instances.dedup();
    instances
}

/// `rgblevels`' settings for what the binding sets of `instance`, every other parameter at
/// its default.
fn operation_settings(settings: &[Setting], instance: u32) -> rgblevels::Settings {
    let operation = apertrust_operations::operation(RGB_LEVELS).unwrap();
    let mut params = ParamValues::new();
    for setting in settings.iter().filter(|s| s.instance == instance) {
        params.set(setting.param, setting.value);
    }
    rgblevels::settings(&operation.schema().resolve(&params).unwrap())
}

fn levels(black: f32, grey: f32, white: f32) -> rgblevels::Levels {
    rgblevels::Levels { black, grey, white }
}

#[test]
fn the_definition_holds_and_its_binding_sweeps_inside_the_schema() {
    Levels.definition().check().unwrap();
    let (accepted, rejected) = check::accept(&[&Levels], OPERATIONS);
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(accepted.len(), 1);
    let problems = check::sweep(&Levels, OPERATIONS, &crate::testing::image());
    assert!(problems.is_empty(), "{problems:?}");
    assert!(check::switched_defaults(&Levels, OPERATIONS, &crate::testing::image()).is_empty());
    // It owns every parameter of each of rgb levels' two instances, each once.
    let schema = apertrust_operations::operation(RGB_LEVELS)
        .unwrap()
        .schema();
    for instance in 0..2 {
        let own: Vec<&str> = (OWNS.iter())
            .filter(|owned| owned.instance == instance)
            .map(|owned| owned.param)
            .collect();
        let params: Vec<&str> = schema.params.iter().map(|param| param.name).collect();
        assert_eq!(own, params, "instance {instance}");
    }
}

#[test]
fn it_has_no_slider_as_darktable_s_rgb_levels_has_none() {
    // darktable's rgb levels draws its graph, two lists, pickers and buttons
    // (`src/iop/rgblevels.c`, `gui_init`), and no slider.
    let differences = crate::testing::slider_differences(&Levels, &DEFINITION.defaults(), &[]);
    assert!(differences.is_empty(), "{differences:#?}");
}

#[test]
fn each_option_is_rgb_levels_value_of_darktable_s_name() {
    let schema = apertrust_operations::operation(RGB_LEVELS)
        .unwrap()
        .schema();
    let Some(Kind::Choice { choices, default }) =
        schema.param("preserve_colors").map(|param| param.kind)
    else {
        panic!("preserve_colors is a choice");
    };
    for ((option, value), norm) in NORM_VALUES.iter().zip(NORMS) {
        assert_eq!(*option, norm);
        assert_eq!(choices[*value as usize], norm);
    }
    assert_eq!(default, LUMINANCE);
}

/// "A tab at its defaults runs no instance" (`docs/tools/levels.md`, L3), on the CPU:
/// each instance only while one of its values is off its default, Luma's too.
#[test]
fn a_tab_at_its_defaults_binds_no_instance() {
    assert!(bind(&[]).is_empty());
    // The defaults written out, each alone and together, bind nothing.
    let every_default: Vec<(&str, ControlValue)> = (DEFINITION.controls.iter())
        .map(|control| (control.id, control.default()))
        .collect();
    assert!(bind(&every_default).is_empty());
    for (set, runs) in [
        (vec![(LUMA_BLACK, number(0.1))], &[0][..]),
        (vec![(LUMA_GREY, number(0.4))], &[0]),
        (vec![(LUMA_WHITE, number(0.9))], &[0]),
        (vec![(PRESERVE, ControlValue::Choice(2))], &[0]),
        (vec![(RED_WHITE, number(0.9))], &[1]),
        (vec![(GREEN_GREY, number(0.6))], &[1]),
        (vec![(BLUE_BLACK, number(0.05))], &[1]),
        (
            vec![(LUMA_WHITE, number(0.9)), (BLUE_BLACK, number(0.05))],
            &[0, 1],
        ),
    ] {
        assert_eq!(instances(&bind(&set)), runs, "{set:?}");
    }
    for setting in bind(&[(LUMA_WHITE, number(0.9)), (BLUE_BLACK, number(0.05))]) {
        check::setting(&Levels, OPERATIONS, &setting).unwrap();
    }
}

#[test]
fn each_instance_binds_its_setup_and_its_levels() {
    let settings = bind(&[
        (LUMA_BLACK, number(0.02)),
        (PRESERVE, ControlValue::Choice(0)),
        (RED_WHITE, number(0.8)),
        (GREEN_GREY, number(0.45)),
        (BLUE_BLACK, number(0.1)),
    ]);
    let luma = operation_settings(&settings, 0);
    assert_eq!(luma.mode, Mode::Linked);
    assert_eq!(luma.preserve_colors, RgbNorm::None);
    assert_eq!(luma.levels[0], levels(0.02, 0.5, 1.0));
    let channels = operation_settings(&settings, 1);
    assert_eq!(channels.mode, Mode::Independent);
    assert_eq!(
        channels.levels,
        [
            levels(0.0, 0.5, 0.8),
            levels(0.0, 0.45, 1.0),
            levels(0.1, 0.5, 1.0)
        ]
    );
    // Luma's instance, linked, preserves colours by luminance unless told otherwise.
    let settings = bind(&[(LUMA_WHITE, number(0.9))]);
    assert_eq!(
        operation_settings(&settings, 0).preserve_colors,
        RgbNorm::Luminance
    );
}

#[test]
fn a_tab_shows_its_dot_while_its_levels_are_off_their_defaults() {
    let mut values = DEFINITION.defaults();
    let tabs = [LUMA, RED, GREEN, BLUE];
    assert!(tabs.iter().all(|tab| !Levels.tab_set(tab, &values)));
    // Preserve colours alone sets no dot.
    values.set(PRESERVE, ControlValue::Choice(3));
    assert!(tabs.iter().all(|tab| !Levels.tab_set(tab, &values)));
    values.set(GREEN_WHITE, number(0.9));
    values.set(LUMA_GREY, number(0.45));
    for tab in tabs {
        assert_eq!(
            Levels.tab_set(tab, &values),
            [LUMA, GREEN].contains(&tab),
            "{tab}"
        );
    }
}

/// `control` written at `value` over `values`, with the follow writes the session adds.
fn written(values: &Controls, control: &'static str, value: f32) -> Controls {
    let mut values = values.clone();
    values.set(control, number(value));
    let follows = Levels.follow(control, &values, &crate::testing::image());
    for (id, value) in follows.iter() {
        values.set(id, value.clone());
    }
    values
}

fn tab_levels(values: &Controls, tab: &TabLevels) -> [f32; 3] {
    levels_of(tab, values)
}

/// "Grey stays between black and white" (`docs/tools/levels.md`, L4), on the CPU: every
/// level written anywhere in its range, from levels anywhere in theirs, leaves the tab's
/// levels in order, grey at least the gap from black and white, as `rgblevels`' setup
/// takes them.
#[test]
fn grey_stays_between_black_and_white() {
    let steps: Vec<f32> = (0..=20).map(|i| i as f32 / 20.0).collect();
    for tab in [&LUMA_TAB, &RED_TAB, &GREEN_TAB, &BLUE_TAB] {
        for (point, &control) in tab.levels.iter().enumerate() {
            for &start in &steps {
                // From the defaults with one level moved first, so each starts somewhere.
                let first = tab.levels[(point + 1) % 3];
                let from = written(&DEFINITION.defaults(), first, start);
                for &value in &steps {
                    let after = written(&from, control, value);
                    let [black, grey, white] = tab_levels(&after, tab);
                    let what = format!("{first} {start}, then {control} {value}");
                    assert!((0.0..=1.0).contains(&black), "{what}: {black}");
                    assert!((0.0..=1.0).contains(&white), "{what}: {white}");
                    assert!(grey - black >= GAP - 1e-6, "{what}: {black} {grey}");
                    assert!(white - grey >= GAP - 1e-6, "{what}: {grey} {white}");
                    let settings = rgblevels::Settings {
                        mode: Mode::Linked,
                        preserve_colors: RgbNorm::Luminance,
                        levels: [levels(black, grey, white); 3],
                    };
                    let profile = apertrust_color::WorkingProfile::linear_rec2020();
                    assert!(rgblevels::prepare(&settings, &profile).is_ok(), "{what}");
                }
            }
        }
    }
}

#[test]
fn a_level_inside_its_bounds_is_written_as_it_is_and_moves_nothing_else() {
    let values = DEFINITION.defaults();
    let image = crate::testing::image();
    for (control, value) in [(LUMA_BLACK, 0.2), (RED_GREY, 0.3), (BLUE_WHITE, 0.7)] {
        let mut set = values.clone();
        set.set(control, number(value));
        assert!(Levels.follow(control, &set, &image).is_empty(), "{control}");
    }
    // Black past grey pushes grey up, its gap above; past white, black is held.
    let after = written(&values, LUMA_BLACK, 0.7);
    assert_eq!(tab_levels(&after, &LUMA_TAB), [0.7, 0.75, 1.0]);
    let after = written(&values, LUMA_BLACK, 1.0);
    assert_eq!(tab_levels(&after, &LUMA_TAB)[0], 1.0 - 2.0 * GAP);
    // Grey past white is held below it; other tabs never move.
    let after = written(&values, GREEN_GREY, 1.0);
    assert_eq!(tab_levels(&after, &GREEN_TAB), [0.0, 0.95, 1.0]);
    assert_eq!(tab_levels(&after, &RED_TAB), DEFAULTS);
    assert!(Levels.follow(PRESERVE, &values, &image).is_empty());
}

/// darktable's rgb levels instance at `autoscale` and `preserve`, with `levels`, each
/// channel's black, grey and white.
fn stored(autoscale: u32, preserve: u32, levels: [[f32; 3]; 3]) -> ParamValues {
    let mut stored = ParamValues::new();
    stored.set("autoscale", Value::Choice(autoscale));
    stored.set("preserve_colors", Value::Choice(preserve));
    for (c, [black, grey, white]) in levels.into_iter().enumerate() {
        for (point, value) in [("black", black), ("grey", grey), ("white", white)] {
            let param = PARAMS
                .iter()
                .find(|p| **p == format!("levels_{c}_{point}"))
                .unwrap();
            stored.set(param, Value::Float(value));
        }
    }
    stored
}

/// Test 0054's levels (`docs/ports/rgblevels.md`, Golden cases), each channel's, and a
/// set whose grey sits within darktable's pickers' FLT_EPSILON of black.
const LEVELS: [[[f32; 3]; 3]; 2] = [
    [
        [0.011636, 0.35542, 0.6208815],
        [0.0630, 0.4458, 0.7480],
        [0.0036, 0.4214, 0.6745],
    ],
    [[0.2, 0.2, 0.9], [0.0, 1.0, 1.0], [0.25, 0.5, 0.75]],
];

/// Every value darktable can store in each of Levels' setups comes back from `unbind`
/// then `bind` (decision 51), but what the setup never reads: a linked instance's second
/// and third channels, an independent one's norm.
#[test]
fn darktable_s_values_round_trip_through_each_tab() {
    let image = crate::testing::image();
    let reads = |_: &str, param: &str, stored: &ParamValues| read_by_setup(param, stored);
    let mut problems = Vec::new();
    for levels in LEVELS {
        for norm in 0..7 {
            let mut params = Params::new();
            params.set(RGB_LEVELS, 0, stored(LINKED, norm, levels));
            problems.extend(check::round_trip(
                &Levels, OPERATIONS, &params, &image, &reads,
            ));
        }
        let mut params = Params::new();
        params.set(RGB_LEVELS, 1, stored(INDEPENDENT, 3, levels));
        problems.extend(check::round_trip(
            &Levels, OPERATIONS, &params, &image, &reads,
        ));
        let mut params = Params::new();
        params.set(RGB_LEVELS, 0, stored(LINKED, LUMINANCE, levels));
        params.set(RGB_LEVELS, 1, stored(INDEPENDENT, LUMINANCE, levels));
        problems.extend(check::round_trip(
            &Levels, OPERATIONS, &params, &image, &reads,
        ));
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn an_instance_at_darktable_s_default_levels_does_not_come_back() {
    // Levels runs no instance at its defaults (decision 150), so darktable's instance at
    // its default levels imports as its tab at the defaults and is not bound again: the
    // round trip's departure, in the pixels darktable's default levels change.
    let image = crate::testing::image();
    let reads = |_: &str, param: &str, stored: &ParamValues| read_by_setup(param, stored);
    let mut params = Params::new();
    params.set(RGB_LEVELS, 1, stored(INDEPENDENT, LUMINANCE, [DEFAULTS; 3]));
    let controls = Levels.unbind(&params).unwrap();
    let defaults = DEFINITION.defaults();
    assert!(
        controls
            .iter()
            .all(|(id, value)| defaults.get(id) == Some(value))
    );
    let problems = check::round_trip(&Levels, OPERATIONS, &params, &image, &reads);
    assert!(
        problems.iter().all(|p| p.contains("autoscale")),
        "{problems:#?}"
    );
}

#[test]
fn darktable_s_setup_names_levels_instance() {
    for (autoscale, preserve, instance) in [
        (LINKED, LUMINANCE, 0),
        (LINKED, 0, 0),
        (LINKED, 6, 0),
        (INDEPENDENT, LUMINANCE, 1),
        (INDEPENDENT, 0, 1),
    ] {
        let stored = stored(autoscale, preserve, LEVELS[0]);
        assert_eq!(Levels.instance_of(RGB_LEVELS, &stored), instance);
    }
}

#[test]
fn a_level_outside_0_to_1_is_unbound() {
    // darktable's pickers can store a mean below 0 or above 1, which no control holds.
    let mut levels = LEVELS[0];
    levels[0][2] = 1.2;
    let mut params = Params::new();
    params.set(RGB_LEVELS, 0, stored(LINKED, LUMINANCE, levels));
    assert_eq!(
        Levels.unbind(&params),
        Err(Unbound::Value {
            control: LUMA_WHITE,
            param: "levels_0_white",
        })
    );
}
