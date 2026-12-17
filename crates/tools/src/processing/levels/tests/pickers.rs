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

//! Levels' pickers (`docs/tools/levels.md`, The pickers): darktable's three point pickers
//! and its auto levels (`rgblevels.c`, 5.6.2), as the tool's `pick` makes them of a
//! reading, on every tab.

use apertrust_color::WorkingProfile;
use apertrust_operations::OPERATIONS;
use apertrust_operations::rgblevels::{self, Mode};

use super::super::*;
use crate::check;
use crate::pick::Stats;

const TABS: [&TabLevels; 4] = [&LUMA_TAB, &RED_TAB, &GREEN_TAB, &BLUE_TAB];

/// A reading whose input's mean, darkest and brightest are `mean`, `min` and `max` in the
/// channel `tab` reads, and something else, which the pick must not read, in the others.
fn reading(tab: &TabLevels, [min, mean, max]: [f32; 3]) -> Reading {
    let channel = reads(tab);
    let mut stats = Stats {
        mean: [-5.0; 4],
        min: [-6.0; 4],
        max: [7.0; 4],
    };
    stats.mean[channel] = mean;
    stats.min[channel] = min;
    stats.max[channel] = max;
    Reading {
        input: stats,
        output: None,
        input_maximum: [1.0; 3],
        input_profile: None,
    }
}

/// `values` holding `tab`'s `levels`.
fn holding(tab: &TabLevels, levels: [f32; 3]) -> Controls {
    let mut values = DEFINITION.defaults();
    for (id, level) in tab.levels.iter().zip(levels) {
        values.set(id, ControlValue::Number(level));
    }
    values
}

/// `picker`'s pick of `reading` on `tab` over `values` after `last`: the tab's levels once
/// its writes are applied, and the controls written.
fn pick(
    picker: &str,
    tab: &TabLevels,
    values: &Controls,
    reading: &Reading,
    last: Option<&Reading>,
) -> Option<([f32; 3], Vec<&'static str>)> {
    let picked = Levels.pick(
        picker,
        reading,
        values,
        &crate::testing::image(),
        &[],
        Some(tab.tab),
        last,
        PickKeys::default(),
    )?;
    let mut after = values.clone();
    let mut written = Vec::new();
    for (id, value) in picked.writes.iter() {
        assert!(LEVELS.contains(&id), "{id}");
        after.set(id, value.clone());
        written.push(id);
    }
    Some((levels_of(tab, &after), written))
}

/// darktable's `color_picker_apply` for the point `point` as it is written, f32, on one
/// channel's levels, with `FLT_EPSILON` and no other bound but the parameter's 0 to 1
/// (`rgblevels.c:774-838`).
fn darktable_picks(levels: [f32; 3], point: usize, mean: f32) -> [f32; 3] {
    let mut l = levels;
    match point {
        0 => {
            l[0] = if mean > l[1] {
                l[1] - f32::EPSILON
            } else {
                mean
            };
        }
        1 => {
            if !(mean < l[0] || mean > l[2]) {
                l[1] = mean;
            }
        }
        _ => {
            l[2] = if mean < l[1] {
                l[1] + f32::EPSILON
            } else {
                mean
            };
        }
    }
    l.map(|v| v.clamp(0.0, 1.0))
}

/// Levels a tab may hold, in order, grey inside: the defaults, a stretch, a cast's, a pushed
/// and a narrow one.
fn starts() -> [[f32; 3]; 5] {
    [
        DEFAULTS,
        [0.1, 0.3, 0.9],
        [0.2, 0.6, 0.7],
        [0.0, 0.05, 1.0],
        [0.4, 0.45, 0.5],
    ]
}

/// The means a point picker may read: below, at and inside black, between, at and past
/// grey, at and past white, and beyond 0 to 1.
const MEANS: [f32; 11] = [-0.4, 0.0, 0.1, 0.25, 0.5, 0.6, 0.7, 0.9, 1.0, 1.3, 20.0];

#[test]
fn a_point_picker_stores_darktable_s_rule_on_every_tab() {
    for tab in TABS {
        for start in starts() {
            for mean in MEANS {
                for (point, picker) in [BLACK_PICKER, GREY_PICKER, WHITE_PICKER]
                    .into_iter()
                    .enumerate()
                {
                    let values = holding(tab, start);
                    let (after, written) =
                        pick(picker, tab, &values, &reading(tab, [0.0, mean, 1.0]), None)
                            .expect("a pick");
                    let what = format!("{} {picker} {mean} from {start:?}", tab.tab);
                    assert_eq!(after, darktable_picks(start, point, mean), "{what}");
                    // Only what changed is written, and only this tab's levels.
                    for id in &written {
                        assert!(tab.levels.contains(id), "{what}: {id}");
                    }
                    assert_eq!(written.is_empty(), after == start, "{what}");
                    // Black stays at most grey, grey at most white, as darktable's rule keeps
                    // them from an ordered start.
                    assert!(
                        after[0] <= after[1] && after[1] <= after[2],
                        "{what}: {after:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn black_above_grey_lies_just_under_it_and_white_below_grey_just_over() {
    let values = holding(&LUMA_TAB, [0.1, 0.5, 0.9]);
    let (after, _) = pick(
        BLACK_PICKER,
        &LUMA_TAB,
        &values,
        &reading(&LUMA_TAB, [0.0, 0.8, 1.0]),
        None,
    )
    .unwrap();
    assert_eq!(after, [0.5 - f32::EPSILON, 0.5, 0.9]);
    let (after, _) = pick(
        WHITE_PICKER,
        &LUMA_TAB,
        &values,
        &reading(&LUMA_TAB, [0.0, 0.2, 1.0]),
        None,
    )
    .unwrap();
    assert_eq!(after, [0.1, 0.5, 0.5 + f32::EPSILON]);
    // Grey outside black and white is left as it is: nothing written.
    let (after, written) = pick(
        GREY_PICKER,
        &LUMA_TAB,
        &values,
        &reading(&LUMA_TAB, [0.0, 0.95, 1.0]),
        None,
    )
    .unwrap();
    assert_eq!(after, [0.1, 0.5, 0.9]);
    assert!(written.is_empty());
}

#[test]
fn a_reading_equal_to_the_last_one_picked_writes_nothing() {
    for tab in TABS {
        let values = holding(tab, DEFAULTS);
        let first = reading(tab, [0.0, 0.3, 1.0]);
        // The same channel's mean again, whatever the others read: darktable's
        // `last_picked_color`.
        let mut again = first;
        again.input.min = [0.5; 4];
        for picker in [BLACK_PICKER, GREY_PICKER, WHITE_PICKER] {
            assert!(
                pick(picker, tab, &values, &again, Some(&first)).is_none(),
                "{picker}"
            );
            let other = reading(tab, [0.0, 0.31, 1.0]);
            assert!(
                pick(picker, tab, &values, &other, Some(&first)).is_some(),
                "{picker}"
            );
        }
    }
}

/// darktable's `_auto_levels` (`rgblevels.c`), on one channel's minimum and maximum, as
/// written: black and white clamped to 0 to 1, grey halfway.
fn darktable_fits(min: f32, max: f32) -> [f32; 3] {
    let black = min.clamp(0.0, 1.0);
    let white = max.clamp(0.0, 1.0);
    [black, (white + black) / 2.0, white]
}

#[test]
fn both_fits_set_black_and_white_to_the_darkest_and_brightest_and_grey_halfway() {
    let ranges = [
        (0.0, 1.0),
        (0.05, 0.8),
        (0.3, 0.35),
        (-0.2, 0.9),
        (0.2, 4.0),
        (-1.0, 3.0),
    ];
    for tab in TABS {
        for start in starts() {
            for (min, max) in ranges {
                for picker in [FIT_AREA, WHOLE_PHOTO] {
                    let values = holding(tab, start);
                    // The mean lies between them and is never read.
                    let (after, _) =
                        pick(picker, tab, &values, &reading(tab, [min, 0.123, max]), None)
                            .expect("a pick");
                    let what = format!("{} {picker} {min}..{max} from {start:?}", tab.tab);
                    assert_eq!(after, darktable_fits(min, max), "{what}");
                    // The same whatever was picked before it.
                    let before = reading(tab, [0.0, 0.123, max]);
                    let (again, _) = pick(
                        picker,
                        tab,
                        &values,
                        &reading(tab, [min, 0.123, max]),
                        Some(&before),
                    )
                    .unwrap();
                    assert_eq!(again, after, "{what}");
                }
            }
        }
    }
}

#[test]
fn a_fit_to_a_region_with_no_range_writes_nothing() {
    for tab in TABS {
        let values = holding(tab, [0.1, 0.3, 0.9]);
        for (min, max) in [(0.4, 0.4), (1.0, 1.0), (1.5, 2.0), (-1.0, -0.5), (0.0, 0.0)] {
            for picker in [FIT_AREA, WHOLE_PHOTO] {
                let (after, written) =
                    pick(picker, tab, &values, &reading(tab, [min, min, max]), None).unwrap();
                assert_eq!(after, [0.1, 0.3, 0.9], "{} {picker} {min}..{max}", tab.tab);
                assert!(written.is_empty());
            }
        }
    }
}

#[test]
fn a_picker_the_tool_does_not_declare_writes_nothing() {
    let values = holding(&RED_TAB, DEFAULTS);
    let picked = Levels.pick(
        "unknown",
        &reading(&RED_TAB, [0.0, 0.5, 1.0]),
        &values,
        &crate::testing::image(),
        &[],
        Some(RED),
        None,
        PickKeys::default(),
    );
    assert!(picked.is_none());
}

#[test]
fn every_picker_reads_the_shown_tab_s_channel_at_its_instance() {
    let luminance = WorkingProfile::linear_rec2020().rgb_to_xyz_d50[1];
    for picker in [
        BLACK_PICKER,
        GREY_PICKER,
        WHITE_PICKER,
        FIT_AREA,
        WHOLE_PHOTO,
    ] {
        assert_eq!(Levels.picker_instance(picker, Some(LUMA)), 0);
        assert_eq!(Levels.picker_instance(picker, None), 0);
        for tab in [RED, GREEN, BLUE] {
            assert_eq!(Levels.picker_instance(picker, Some(tab)), 1, "{tab}");
            assert_eq!(Levels.tone(picker, Some(tab)), None, "{tab}");
        }
        assert_eq!(Levels.tone(picker, Some(LUMA)), Some(luminance));
        assert_eq!(Levels.tone(picker, None), Some(luminance));
    }
    // The pickers are declared as darktable's: the three a point, the fits areas, Whole photo
    // read once, each of the tool's operation and every level.
    let declared = DEFINITION.pickers;
    assert_eq!(declared.len(), 5);
    for picker in declared {
        assert_eq!(picker.operation, RGB_LEVELS);
        assert_eq!(picker.space, Space::Tone);
        assert!(!picker.keep && !picker.output && !picker.denoise);
        assert_eq!(picker.writes.len(), 12);
        let kind = match picker.id {
            BLACK_PICKER | GREY_PICKER | WHITE_PICKER => PickerKind::Point,
            _ => PickerKind::Area,
        };
        assert_eq!(picker.kind, kind, "{}", picker.id);
        assert_eq!(
            picker.once.is_some(),
            picker.id == WHOLE_PHOTO,
            "{}",
            picker.id
        );
    }
}

/// "Grey stays between black and white" after a pick (`docs/tools/levels.md`, L4): what a
/// pick stores, which only darktable's rule bounds, is within 0 to 1 and in order, so
/// `rgblevels` takes it, but for a fit of no range, which writes nothing.
#[test]
fn what_a_pick_stores_is_levels_rgblevels_takes() {
    for tab in TABS {
        for start in starts() {
            for mean in MEANS {
                let readings = [
                    (BLACK_PICKER, reading(tab, [0.0, mean, 1.0])),
                    (GREY_PICKER, reading(tab, [0.0, mean, 1.0])),
                    (WHITE_PICKER, reading(tab, [0.0, mean, 1.0])),
                    (FIT_AREA, reading(tab, [mean, 0.5, mean + 0.3])),
                    (WHOLE_PHOTO, reading(tab, [mean - 0.3, 0.5, mean])),
                ];
                for (picker, reading) in readings {
                    let values = holding(tab, start);
                    let (after, _) = pick(picker, tab, &values, &reading, None).unwrap();
                    let what = format!("{} {picker} {mean} from {start:?}: {after:?}", tab.tab);
                    let [black, grey, white] = after;
                    assert!(
                        (0.0..=1.0).contains(&black) && (0.0..=1.0).contains(&white),
                        "{what}"
                    );
                    assert!(black <= grey && grey <= white, "{what}");
                    // Black below white, which `rgblevels` needs, but where a point picker
                    // puts them together on a narrow start.
                    if white > black {
                        let settings = rgblevels::Settings {
                            mode: Mode::Linked,
                            preserve_colors: apertrust_color::RgbNorm::Luminance,
                            levels: [rgblevels::Levels { black, grey, white }; 3],
                        };
                        let profile = WorkingProfile::linear_rec2020();
                        assert!(rgblevels::prepare(&settings, &profile).is_ok(), "{what}");
                    }
                }
            }
        }
    }
}

#[test]
fn the_definition_with_its_pickers_holds() {
    Levels.definition().check().unwrap();
    let (accepted, rejected) = check::accept(&[&Levels], OPERATIONS);
    assert!(rejected.is_empty(), "{rejected:?}");
    assert_eq!(accepted.len(), 1);
}
