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
use apertrust_operations::colorbalancergb::ColorBalanceRgb as ColourBalanceOperation;
use apertrust_plugin::{Kind, Operation};

use super::*;
use crate::check;
use crate::testing::{DarktablePicker, DarktableSlider};
use crate::values::ControlValue;

fn bind(set: &[(&str, ControlValue)]) -> Vec<Setting> {
    let image = crate::testing::image();
    let mut values = ToolValues::new();
    for (control, value) in set {
        values.set(control, value.clone());
    }
    let values =
        values.off_defaults(&ColourBalance.defaults(&image, &Base::new(OPERATIONS, &image)));
    ColourBalance.bind(&values, &image, &Base::new(OPERATIONS, &image))
}

#[test]
fn the_definition_holds_and_its_binding_sweeps_inside_the_schema() {
    DEFINITION.check().unwrap();
    let (accepted, rejected) = check::accept(&[&ColourBalance], OPERATIONS);
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(accepted.len(), 1);
    for image in [crate::testing::image(), ImageContext::full(8, 8)] {
        let problems = check::sweep(&ColourBalance, OPERATIONS, &image);
        assert!(problems.is_empty(), "{problems:?}");
    }
}

#[test]
fn it_owns_every_parameter_of_the_operation_each_with_one_control() {
    let schema = ColourBalanceOperation.schema();
    let owned: Vec<&str> = OWNS.iter().map(|owned| owned.param).collect();
    let params: Vec<&str> = schema.params.iter().map(|param| param.name).collect();
    assert_eq!(owned.len(), params.len());
    for param in &params {
        assert!(owned.contains(param), "{param}");
    }
    // Each number control's default and ends are its parameter's, shown as its slider
    // shows them: within an f32 step, as 18.45 % over 100 is 0.18450001 where
    // darktable's default is 0.1845; the binding never writes a default.
    for p in &PARAMETERS {
        let control = DEFINITION.control(p.control).unwrap();
        let ControlKind::Number {
            min, max, default, ..
        } = control.kind
        else {
            panic!("{} is a number", p.control);
        };
        let param = schema.param(p.param).unwrap();
        let Kind::Float {
            min: low,
            max: high,
            default: untouched,
        } = param.kind
        else {
            panic!("{} is a float", p.param);
        };
        for (shown, darktable) in [(min, low), (max, high), (default, untouched)] {
            let bound = shown / p.scale;
            assert!(
                (bound - darktable).abs() <= f32::EPSILON * darktable.abs(),
                "{}: {bound} for {darktable}",
                p.control
            );
        }
    }
    // The formula's options are the operation's choices, in its order (the operation
    // names its second `ucs`, the page UCS 22), its default darktable UCS.
    let Kind::Choice { default, choices } = schema.param(FORMULA).unwrap().kind else {
        panic!("the formula is a choice");
    };
    assert_eq!(choices, ["jzazbz", "ucs"]);
    assert_eq!(FORMULAS.len(), choices.len());
    assert_eq!(default, UCS);
}

/// The controls under `rows`, in the page's order, each row's own and those of the groups
/// inside it; the tonal ranges' graph, which only reads its controls, and the colour
/// wheels, a second view of theirs, have none.
fn shown(rows: &[Row]) -> Vec<&'static str> {
    rows.iter()
        .flat_map(|row| match row {
            Row::Group(group) => shown(group.rows),
            Row::Custom {
                widget: Widget::TonalRanges | Widget::ColourWheels,
                ..
            } => Vec::new(),
            other => other.controls().to_vec(),
        })
        .collect()
}

const MASTER: [&str; 15] = [
    "vibrance",
    "chroma",
    "saturation",
    "brightness",
    "chroma_shadows",
    "chroma_mid_tones",
    "chroma_highlights",
    "saturation_shadows",
    "saturation_mid_tones",
    "saturation_highlights",
    "brightness_shadows",
    "brightness_mid_tones",
    "brightness_highlights",
    "hue_shift",
    "contrast",
];

/// Tonal ranges, the options group last under both tabs (decision 138).
fn tonal_ranges() -> &'static Group {
    let [Row::Group(group)] = DEFINITION.tool.after else {
        panic!("Tonal ranges is the one row after the tabs");
    };
    group
}

#[test]
fn the_page_is_two_tabs_and_tonal_ranges_each_control_in_one_row_in_the_page_s_order() {
    let tabs: Vec<_> = DEFINITION.tool.tabs.iter().map(|tab| tab.id).collect();
    assert_eq!(tabs, [Some("master"), Some("colour_grading")]);
    assert!(DEFINITION.tool.before.is_empty());
    let [master, grading] = [0, 1].map(|i| shown(DEFINITION.tool.tabs[i].rows));
    let zones = shown(tonal_ranges().rows);
    assert_eq!(master, MASTER);
    // The wheels in tone order, each Luminance, Hue and Chroma.
    let wheels = ["global", "shadows", "mid_tones", "highlights"]
        .map(|wheel| ["luminance", "hue", "chroma"].map(|control| format!("{wheel}_{control}")));
    assert_eq!(grading, wheels.concat());
    assert_eq!(
        zones,
        [
            FORMULA,
            "shadows_fall_off",
            "mid_tones_centre",
            "highlights_fall_off",
            "white_point",
            "contrast_pivot"
        ]
    );
    // Every control is in exactly one row.
    let mut every: Vec<&str> = [master, grading, zones].concat();
    every.sort_unstable();
    let mut controls: Vec<&str> = CONTROLS.iter().map(|c| c.id).collect();
    controls.sort_unstable();
    assert_eq!(every, controls);
    assert_eq!(controls.len(), CONTROLS.len());
}

/// Colour grading opens in the colour wheels, a second view of its four plain groups, each
/// wheel's Luminance, Hue and Chroma in tone order, and offers Show as Sliders in the
/// tool's ⋯ (decision 138).
#[test]
fn colour_grading_opens_in_the_wheels_over_its_four_groups() {
    assert_eq!(
        DEFINITION.show_as,
        [ShowAsTab {
            tab: "colour_grading",
            opens_in: OpensIn::Second
        }]
    );
    assert!(DEFINITION.shows_as("colour_grading"));
    assert!(!DEFINITION.shows_as("master"));
    assert!(!DEFINITION.opens_in_sliders());
    let grading = DEFINITION.tool.tabs[1].rows;
    let [
        Row::Custom {
            widget: Widget::ColourWheels,
            controls,
        },
        ..,
    ] = grading
    else {
        panic!("Colour grading opens with no wheels");
    };
    assert_eq!(*controls, WHEELS);
    let wheels: Vec<&str> = (controls.chunks(3))
        .map(|wheel| Group::wheel(grading, wheel).map_or("", |group| group.id))
        .collect();
    assert_eq!(wheels, ["global", "shadows", "mid_tones", "highlights"]);
    let menus: Vec<_> = DEFINITION
        .tool
        .menus
        .iter()
        .map(|item| item.entry)
        .collect();
    assert_eq!(menus, [MenuEntry::Action(SHOW_AS_SLIDERS)]);
}

/// Tonal ranges holds the saturation formula, then the graph, then its three rows, each
/// ending in its eye, the operation's view of its range (decision 138), none of them a
/// control, and White and pivot.
#[test]
fn tonal_ranges_holds_the_formula_the_graph_of_its_three_rows_each_with_its_eye_and_the_white_and_pivot()
 {
    let three = [
        "shadows_fall_off",
        "mid_tones_centre",
        "highlights_fall_off",
    ];
    let [
        Row::Choice { control, .. },
        Row::Custom {
            widget: Widget::TonalRanges,
            controls,
        },
        rows @ ..,
        Row::Group(white_and_pivot),
    ] = tonal_ranges().rows
    else {
        panic!("Tonal ranges holds no formula, graph and White and pivot");
    };
    assert_eq!(*control, FORMULA);
    assert_eq!(white_and_pivot.id, "white_and_pivot");
    assert_eq!(*controls, three);
    let sliders: Vec<(&str, Option<End>)> = (rows.iter())
        .map(|row| match row {
            Row::Slider(slider) => (slider.control, slider.end),
            _ => panic!("a row after the graph that is no slider"),
        })
        .collect();
    let eye = |id| {
        Some(End::View(ViewEnd {
            id,
            operation: "colorbalancergb",
        }))
    };
    let views = [SHOW_SHADOWS, SHOW_MID_TONES, SHOW_HIGHLIGHTS];
    assert_eq!(
        sliders,
        three.into_iter().zip(views.map(eye)).collect::<Vec<_>>()
    );
    assert_eq!(views, ["shadows", "mid_tones", "highlights"]);
    assert_eq!(
        DEFINITION.views_shown().map(|v| v.id).collect::<Vec<_>>(),
        views
    );
    assert!(views.iter().all(|id| DEFINITION.control(id).is_none()));
}

/// A group's id, kind and the ids of the groups inside it.
fn groups(rows: &'static [Row]) -> Vec<(&'static str, GroupKind, Vec<&'static str>)> {
    rows.iter()
        .filter_map(|row| match row {
            Row::Group(group) => Some((
                group.id,
                group.kind,
                groups(group.rows).iter().map(|(id, ..)| *id).collect(),
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn by_tone_and_hue_shift_and_contrast_are_collapsible_groups_the_rest_plain() {
    // Collapsible groups open as the app keeps them, closed at first (decision 100); the
    // dot a closed group shows while a row in it is set is the panel's.
    assert_eq!(
        groups(DEFINITION.tool.tabs[0].rows),
        [
            (
                "by_tone",
                GroupKind::Collapsible,
                vec!["chroma", "saturation", "brightness"]
            ),
            ("hue_shift_and_contrast", GroupKind::Collapsible, vec![]),
        ]
    );
    let found = groups(DEFINITION.tool.tabs[1].rows);
    assert!(found.iter().all(|(_, kind, _)| *kind == GroupKind::Plain));
    let ids: Vec<&str> = found.iter().map(|(id, ..)| *id).collect();
    assert_eq!(ids, ["global", "shadows", "mid_tones", "highlights"]);
    // Tonal ranges, an options group last under both tabs, the only group of its id, holds
    // White and pivot as its one plain group.
    assert_eq!(
        groups(DEFINITION.tool.after),
        [("tonal_ranges", GroupKind::Options, vec!["white_and_pivot"])]
    );
    let mut in_tabs = DEFINITION.tool.tabs.iter().flat_map(|tab| groups(tab.rows));
    assert!(!in_tabs.any(|(id, ..)| id == "tonal_ranges"));
    // Each By tone group holds its range's three rows, Shadows, Mid-tones, Highlights.
    let Row::Group(by_tone) = &DEFINITION.tool.tabs[0].rows[4] else {
        panic!("By tone follows Brightness");
    };
    for (group, kind) in by_tone
        .rows
        .iter()
        .zip(["chroma", "saturation", "brightness"])
    {
        let Row::Group(group) = group else {
            panic!("{kind} is a group");
        };
        let ids: Vec<&str> = shown(group.rows);
        let expected = ["shadows", "mid_tones", "highlights"].map(|tone| format!("{kind}_{tone}"));
        assert_eq!(ids, expected);
    }
}

/// Every slider's track: `(control, track)` in the page's order, through its groups.
fn tracks(rows: &'static [Row]) -> Vec<(&'static str, Track)> {
    rows.iter()
        .flat_map(|row| match row {
            Row::Slider(slider) => vec![(slider.control, slider.track)],
            Row::Group(group) => tracks(group.rows),
            _ => Vec::new(),
        })
        .collect()
}

/// The tracks darktable paints (`colorbalancergb.c:1363-1408`, `:1663-1681` and
/// `:2070-2079`): each wheel's Luminance black to white, its Hue the hues, and its Chroma
/// following its own Hue; Master's sliders, By tone's among them, are plain.
#[test]
fn its_tracks_are_darktable_s_each_chroma_following_its_wheel_s_hue() {
    let master = tracks(DEFINITION.tool.tabs[0].rows);
    assert!(
        master.iter().all(|(_, track)| *track == Track::Plain),
        "{master:?}"
    );
    let grading: Vec<(&str, Track)> = ["global", "shadows", "mid_tones", "highlights"]
        .into_iter()
        .flat_map(|wheel| {
            let id = |row: &str| -> &'static str { format!("{wheel}_{row}").leak() };
            [
                (id("luminance"), Track::Luminance),
                (id("hue"), Track::YrgHue),
                (id("chroma"), Track::Chroma { hue: id("hue") }),
            ]
        })
        .collect();
    assert_eq!(tracks(DEFINITION.tool.tabs[1].rows), grading);
}

/// A slider darktable shows as a percentage: `set_digits(4)` then the "%" format,
/// whose factor of 100 takes two of the digits.
const fn percent(id: &'static str, hard: (f32, f32)) -> DarktableSlider {
    DarktableSlider::new(id, hard, 2).shown_as(100.0, 0.0)
}

/// A hue in degrees, `from_params`'s two digits.
const fn degrees(id: &'static str, hard: (f32, f32)) -> DarktableSlider {
    DarktableSlider::new(id, hard, 2)
}

const SIGNED: (f32, f32) = (-1.0, 1.0);
const UNIT: (f32, f32) = (0.0, 1.0);

/// darktable's color balance rgb sliders (`src/iop/colorbalancergb.c`, the
/// params and `gui_init`), in its parameters' units: `docs/tools/colour-balance.md`'s
/// slider table.
const DARKTABLE: [DarktableSlider; 32] = [
    degrees("hue_shift", (-180.0, 180.0)),
    percent("vibrance", SIGNED).soft(-0.5, 0.5),
    percent("contrast", SIGNED).soft(-0.5, 0.5),
    percent("chroma", SIGNED).soft(-0.5, 0.5),
    percent("chroma_shadows", SIGNED),
    percent("chroma_mid_tones", SIGNED),
    percent("chroma_highlights", SIGNED),
    percent("saturation", SIGNED),
    percent("saturation_shadows", SIGNED),
    percent("saturation_mid_tones", SIGNED),
    percent("saturation_highlights", SIGNED),
    percent("brightness", SIGNED),
    percent("brightness_shadows", SIGNED),
    percent("brightness_mid_tones", SIGNED),
    percent("brightness_highlights", SIGNED),
    percent("global_luminance", SIGNED).soft(-0.05, 0.05),
    degrees("global_hue", (0.0, 360.0)),
    percent("global_chroma", UNIT).soft(0.0, 0.01),
    percent("shadows_luminance", SIGNED).soft(-1.0, 1.0),
    degrees("shadows_hue", (0.0, 360.0)),
    percent("shadows_chroma", UNIT).soft(0.0, 0.5),
    percent("highlights_luminance", SIGNED).soft(-0.5, 0.5),
    degrees("highlights_hue", (0.0, 360.0)),
    percent("highlights_chroma", UNIT).soft(0.0, 0.2),
    percent("mid_tones_luminance", SIGNED).soft(-0.25, 0.25),
    degrees("mid_tones_hue", (0.0, 360.0)),
    percent("mid_tones_chroma", UNIT).soft(0.0, 0.1),
    percent("shadows_fall_off", (0.0, 3.0)),
    percent("mid_tones_centre", UNIT),
    percent("highlights_fall_off", (0.0, 3.0)),
    // The " EV" format gives no factor.
    DarktableSlider::new("white_point", (-16.0, 16.0), 2).soft(-2.0, 2.0),
    percent("contrast_pivot", UNIT).soft(0.1, 0.5),
];

#[test]
fn its_sliders_are_darktable_s() {
    let differences =
        crate::testing::slider_differences(&ColourBalance, &DEFINITION.defaults(), &DARKTABLE);
    assert!(differences.is_empty(), "{differences:#?}");
    // The factor each shows is the one its binding divides by.
    for p in &PARAMETERS {
        let darktable = DARKTABLE.iter().find(|s| s.id == p.control).unwrap();
        assert_eq!(darktable.factor, p.scale, "{}", p.control);
    }
}

/// darktable's pickers (`colorbalancergb.c:1886`, `:1907`, `:1928`, `:1949`, `:2019`,
/// `:2024`), each an area on its slider: a wheel's hue writing its hue and chroma, a
/// fulcrum its own value (`color_picker_apply`, `:1278-1338`).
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
            denoise: false,
            output: false,
            writes,
            settings: &[],
        }
    }
    let darktable = [
        area("global_hue", "global_hue", &["global_hue", "global_chroma"]),
        area(
            "shadows_hue",
            "shadows_hue",
            &["shadows_hue", "shadows_chroma"],
        ),
        area(
            "mid_tones_hue",
            "mid_tones_hue",
            &["mid_tones_hue", "mid_tones_chroma"],
        ),
        area(
            "highlights_hue",
            "highlights_hue",
            &["highlights_hue", "highlights_chroma"],
        ),
        area("white_point", "white_point", &["white_point"]),
        area("contrast_pivot", "contrast_pivot", &["contrast_pivot"]),
    ];
    // Then Fit white point, of Apertrust's page, on Tonal ranges' header.
    let fit = area(FIT_WHITE_POINT, "", &["white_point"]);
    let pickers = crate::testing::pickers_on_sliders(&DEFINITION);
    assert_eq!(pickers[..6], darktable);
    assert_eq!(pickers[6..], [fit]);
}

/// Fit white point is White point's picker declared one-shot, a wand on Tonal ranges'
/// header, with no cursor (decision 138; `docs/tools/colour-balance.md`, Fit white point).
#[test]
fn fit_white_point_is_white_point_s_picker_declared_one_shot_a_wand_on_tonal_ranges() {
    let white_point = DEFINITION.picker("white_point").unwrap();
    let fit = DEFINITION.picker(FIT_WHITE_POINT).unwrap();
    assert_eq!(white_point.once, None);
    let wand = Face::Icon(ButtonIcon::Wand);
    assert_eq!(fit.once, Some(wand));
    assert_eq!(
        *fit,
        Picker {
            id: FIT_WHITE_POINT,
            once: Some(wand),
            icon: None,
            ..*white_point
        }
    );
    assert!(matches!(
        tonal_ranges(),
        Group {
            kind: GroupKind::Options,
            ends: [End::Picker(FIT_WHITE_POINT)],
            ..
        }
    ));
    // Master's top is Vibrance now, with no line before it.
    assert!(matches!(
        DEFINITION.tool.tabs[0].rows[0],
        Row::Slider(Slider {
            control: "vibrance",
            ..
        })
    ));
    assert!(
        DEFINITION
            .tool
            .cursors
            .iter()
            .all(|c| c.does != CursorDoes::Mode(FIT_WHITE_POINT))
    );
    let words = crate::messages::of(&DEFINITION);
    for part in ["label", "full", "promise"] {
        let id = format!("tool-colour_balance-picker-fit_white_point-{part}");
        assert!(words.contains(&id), "{id}");
    }
}

#[test]
fn at_its_defaults_it_sets_nothing() {
    let image = crate::testing::image();
    let base = Base::new(OPERATIONS, &image);
    assert!(
        ColourBalance
            .bind(&ToolValues::new(), &image, &base)
            .is_empty()
    );
    let defaults: Vec<(&str, ControlValue)> =
        CONTROLS.iter().map(|c| (c.id, c.default())).collect();
    assert!(bind(&defaults).is_empty());
}

// The pickers: darktable's `color_picker_apply` (`colorbalancergb.c:1278-1338`) on
// readings made for the test, against its arithmetic in f64.

const HUE_PICKERS: [&str; 4] = [
    "global_hue",
    "shadows_hue",
    "mid_tones_hue",
    "highlights_hue",
];

/// Working RGB, linear Rec2020: red, green, blue, a skin tone and a cyan.
const COLOURS: [[f32; 3]; 5] = [
    [0.5, 0.05, 0.05],
    [0.05, 0.4, 0.08],
    [0.04, 0.06, 0.5],
    [0.45, 0.3, 0.22],
    [0.03, 0.26, 0.34],
];

/// A reading at the operation's input whose mean is `mean` and each channel's maximum
/// `max`.
fn reading(mean: [f32; 3], max: [f32; 3]) -> Reading {
    let [r, g, b] = mean;
    let [mr, mg, mb] = max;
    Reading {
        input: crate::pick::Stats {
            mean: [r, g, b, 1.0],
            min: [r, g, b, 1.0],
            max: [mr, mg, mb, 1.0],
        },
        output: None,
        input_maximum: [1.0; 3],
        input_profile: None,
    }
}

fn pick(picker: &str, reading: &Reading, command: bool) -> Option<Picked> {
    let image = crate::testing::image();
    ColourBalance.pick(
        picker,
        reading,
        &ColourBalance.defaults(&image, &Base::new(OPERATIONS, &image)),
        &image,
        &[],
        None,
        None,
        PickKeys {
            command,
            shift: false,
        },
    )
}

/// darktable's `pipe_RGB_to_Ych` restated in f64: the working profile's matrix as
/// lcms builds it for linear Rec2020, CAT16 to D65, LMS 2006 and Yrg, then its Y, c and
/// hue in radians.
fn ych_wide(rgb: [f32; 3]) -> [f64; 3] {
    use apertrust_color::{
        LMS_TO_GRADING_RGB, Mat3d, PROFILE_D65, REC2020_PRIMARIES, XYZ_D65_TO_LMS_2006,
        profile_rgb_to_xyz_d50,
    };
    let wide = |m: &[[f32; 3]; 3]| m.map(|row| row.map(f64::from));
    let times = |m: &Mat3d, v: [f64; 3]| -> [f64; 3] {
        std::array::from_fn(|r| (0..3).map(|c| m[r][c] * v[c]).sum())
    };
    let to_xyz = profile_rgb_to_xyz_d50(PROFILE_D65, REC2020_PRIMARIES);
    let xyz = times(&to_xyz, rgb.map(f64::from));
    let xyz = times(&wide(&XYZ_D50_TO_D65_CAT16), xyz);
    let lms = times(&wide(&XYZ_D65_TO_LMS_2006), xyz);
    let y = 0.68990272 * lms[0] + 0.34832189 * lms[1];
    let a: f64 = lms.iter().sum();
    let grading = times(&wide(&LMS_TO_GRADING_RGB), lms.map(|v| v / a));
    let (r, g) = (grading[0] - 0.21902143, grading[1] - 0.54371398);
    [y, g.hypot(r), g.atan2(r)]
}

/// darktable's hue in its GUI's degrees, the opposite unless `command`.
fn hue_wide(rgb: [f32; 3], command: bool) -> f64 {
    let hue = ych_wide(rgb)[2].to_degrees() + 30.0;
    if command { hue } else { hue + 180.0 }
}

fn written(picked: &Picked, control: &str) -> f64 {
    f64::from(picked.writes.number(control))
}

/// Each hue picker writes the area's opposite hue, or with Ctrl its own, and its chroma
/// `c · Y` as a percentage, on red, green, blue, a skin tone and a cyan: within 1e-4°
/// in hue and 1e-5 relative in chroma of darktable's arithmetic in f64; darktable's
/// hue from −150° to 390°, before the session wraps it.
#[test]
fn a_hue_picker_writes_the_opposite_hue_or_with_ctrl_its_own_and_its_chroma() {
    let (mut hue_off, mut chroma_off) = (0.0_f64, 0.0_f64);
    let (mut below, mut above) = (false, false);
    for picker in HUE_PICKERS {
        let writes = DEFINITION.picker(picker).unwrap().writes;
        let [hue, chroma] = writes else {
            panic!("{picker}: {writes:?}");
        };
        for rgb in COLOURS {
            let [y, c, _] = ych_wide(rgb);
            for command in [false, true] {
                let picked = pick(picker, &reading(rgb, rgb), command).unwrap();
                let mut ids: Vec<&str> = picked.writes.iter().map(|(id, _)| id).collect();
                ids.sort_unstable();
                let mut want = writes.to_vec();
                want.sort_unstable();
                assert_eq!(ids, want, "{picker}");
                let got = written(&picked, hue);
                let expected = hue_wide(rgb, command);
                hue_off = hue_off.max((got - expected).abs());
                assert!(
                    (got - expected).abs() <= 1e-4,
                    "{picker} {rgb:?} {command}: {got} for {expected}"
                );
                assert!((-150.0..=390.0).contains(&got), "{got}");
                below |= got < 0.0;
                above |= got > 360.0;
                let got = written(&picked, chroma);
                let expected = 100.0 * c * y;
                chroma_off = chroma_off.max((got - expected).abs() / expected);
                assert!(
                    (got - expected).abs() <= 1e-5 * expected,
                    "{picker} {rgb:?}: {got} for {expected}"
                );
                assert_eq!(picked.shown, Shown::default());
            }
            // The two are half a turn apart.
            let opposite = pick(picker, &reading(rgb, rgb), false).unwrap();
            let own = pick(picker, &reading(rgb, rgb), true).unwrap();
            let apart = written(&opposite, hue) - written(&own, hue);
            assert!((apart - 180.0).abs() < 1e-4, "{apart}");
        }
    }
    // Red's and blue's own hues lie below 0°, the cyan's opposite past 360°, as darktable
    // stores them.
    assert!(below && above);
    println!("hue pickers: hue within {hue_off:.1e}°, chroma {chroma_off:.1e} relative");
}

/// A neutral area has no chroma: its own hue then is darktable's for a chroma of 0,
/// `atan2(0, 1)` + 30°, and the opposite 180° on.
#[test]
fn a_neutral_area_picks_no_chroma_and_darktable_s_hue_for_none() {
    for grey in [0.02, 0.18, 0.9] {
        let picked = pick("global_hue", &reading([grey; 3], [grey; 3]), false).unwrap();
        let chroma = written(&picked, "global_chroma");
        assert!(chroma.abs() < 1e-5, "{grey}: {chroma}");
    }
    // The white's own Yrg, as `ych_to_yrg` gives it for no chroma.
    let white = apertrust_color::ych_to_yrg([0.18, 0.0, 1.0, 0.0]);
    let none = apertrust_color::yrg_to_ych(white);
    assert_eq!(none[1], 0.0);
    assert_eq!(picked_hue(none, true), 30.0);
    assert_eq!(picked_hue(none, false), 210.0);
}

/// White fulcrum is `log2` of the luminance of each channel's maximum, in EV, from a
/// reading whose maximum is not its mean; Contrast grey fulcrum the mean's luminance as
/// a percentage; each within 1e-5 relative of darktable's arithmetic in f64.
#[test]
fn the_fulcrums_take_the_maximum_s_and_the_mean_s_luminance() {
    let (mut white_off, mut grey_off) = (0.0_f64, 0.0_f64);
    for (mean, max) in [
        ([0.18, 0.18, 0.18], [0.9, 0.7, 0.5]),
        ([0.45, 0.3, 0.22], [2.5, 1.8, 1.1]),
        ([0.05, 0.4, 0.08], [0.3, 0.6, 0.12]),
    ] {
        let picked = pick("white_point", &reading(mean, max), false).unwrap();
        assert_eq!(picked.writes.iter().count(), 1);
        let got = written(&picked, "white_point");
        let expected = ych_wide(max)[0].log2();
        white_off = white_off.max((got - expected).abs() / expected.abs());
        assert!(
            (got - expected).abs() <= 1e-5 * expected.abs(),
            "{max:?}: {got} for {expected}"
        );
        let picked = pick("contrast_pivot", &reading(mean, max), true).unwrap();
        assert_eq!(picked.writes.iter().count(), 1);
        let got = written(&picked, "contrast_pivot");
        let expected = 100.0 * ych_wide(mean)[0];
        grey_off = grey_off.max((got - expected).abs() / expected);
        assert!(
            (got - expected).abs() <= 1e-5 * expected,
            "{mean:?}: {got} for {expected}"
        );
    }
    // Fit white point's pick is White point's, over whatever it reads, compared as printed
    // since a black maximum's is no number.
    for (mean, max) in [([0.18; 3], [0.9, 0.7, 0.5]), ([0.0; 3], [0.0; 3])] {
        let [fit, white] =
            [FIT_WHITE_POINT, "white_point"].map(|picker| pick(picker, &reading(mean, max), false));
        assert_eq!(format!("{fit:?}"), format!("{white:?}"), "{max:?}");
    }
    // A black maximum: `log2` of 0, not finite, which the session leaves out.
    let picked = pick("white_point", &reading([0.0; 3], [0.0; 3]), false).unwrap();
    assert!(!picked.writes.number("white_point").is_finite());
    println!("fulcrums: white within {white_off:.1e} relative, grey {grey_off:.1e}");
}

/// A picker the tool does not declare picks nothing.
#[test]
fn an_unknown_picker_picks_nothing() {
    let rgb = [0.3, 0.2, 0.1];
    assert_eq!(pick("hue_shift", &reading(rgb, rgb), false), None);
    assert_eq!(pick("", &reading(rgb, rgb), true), None);
}

#[test]
fn a_percentage_sets_its_parameter_over_100_and_degrees_and_ev_as_they_are() {
    let number = ControlValue::Number;
    let settings = bind(&[
        ("contrast", number(25.0)),
        ("contrast_pivot", number(30.0)),
        ("global_hue", number(120.0)),
        ("white_point", number(-1.5)),
        ("shadows_fall_off", number(150.0)),
        (FORMULA, ControlValue::Choice(0)),
    ]);
    let value = |param: &str| {
        settings
            .iter()
            .find(|setting| setting.param == param)
            .map(|setting| setting.value.clone())
    };
    assert_eq!(value("contrast"), Some(Value::Float(0.25)));
    assert_eq!(value("grey_fulcrum"), Some(Value::Float(0.3)));
    assert_eq!(value("global_H"), Some(Value::Float(120.0)));
    assert_eq!(value("white_fulcrum"), Some(Value::Float(-1.5)));
    assert_eq!(value("shadows_weight"), Some(Value::Float(1.5)));
    assert_eq!(value(FORMULA), Some(Value::Choice(0)));
    assert_eq!(settings.len(), 6);
}
