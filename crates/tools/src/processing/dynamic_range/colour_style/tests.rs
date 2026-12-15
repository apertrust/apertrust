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

use super::super::{DEFINITION, DynamicRange, PARAMETERS};
use super::*;
use crate::ProcessingTool;
use apertrust_plugin::ImageContext;

/// What darktable's Reset primaries items (`_apply_primaries_from_menu_callback`,
/// `agx.c:2088`) give, as darktable's C values: every parameter its `_set_*_primaries`
/// writes, copied digit for digit, the f32 literals as darktable's compiler reads them.
#[derive(Clone)]
struct Darktable {
    /// The base primaries' option: 1 the working profile, 2 Rec2020.
    base: u32,
    master_outset: f32,
    master_unrotation: f32,
    insets: [f32; 3],
    rotations: [f32; 3],
    outsets: [f32; 3],
    unrotations: [f32; 3],
}

const BLENDER_ROTATIONS: [f32; 3] = [0.03540329, -0.02108586, -0.06305724];
const SMOOTH_ROTATIONS: [f32; 3] = [0.0349065848, -0.0174532924, -0.052359879];

/// The Reset primaries item of the row's option.
fn darktable(option: &str) -> Darktable {
    match option {
        "blender_like" => Darktable {
            base: 2,
            master_outset: 1.0,
            master_unrotation: 0.0,
            insets: [0.29462451, 0.25861925, 0.14641371],
            rotations: BLENDER_ROTATIONS,
            outsets: [0.290776401758, 0.263155400753, 0.045810721815],
            unrotations: BLENDER_ROTATIONS,
        },
        "smooth" => Darktable {
            base: 1,
            master_outset: 0.0,
            master_unrotation: 1.0,
            insets: [0.1, 0.1, 0.15],
            rotations: SMOOTH_ROTATIONS,
            outsets: [0.1, 0.1, 0.15],
            unrotations: SMOOTH_ROTATIONS,
        },
        "unmodified" => Darktable {
            base: 2,
            master_outset: 1.0,
            master_unrotation: 1.0,
            insets: [0.0; 3],
            rotations: [0.0; 3],
            outsets: [0.0; 3],
            unrotations: [0.0; 3],
        },
        other => panic!("{other}"),
    }
}

/// How many f32 steps lie between `a` and `b`, which are of one sign.
fn steps(a: f32, b: f32) -> u32 {
    assert_eq!(a.is_sign_negative(), b.is_sign_negative(), "{a} and {b}");
    a.to_bits().abs_diff(b.to_bits())
}

/// The darktable parameter an option's written value binds to: the control's value over its
/// factor.
fn param(writes: &Controls, control: &str) -> f32 {
    let factor = PARAMETERS
        .iter()
        .find(|p| p.control == control)
        .unwrap()
        .factor;
    writes.number(control) / factor
}

/// Every value an option writes against darktable's C value of its parameter, to one f32
/// step (A4's bound), most of them to the bit, and the switches and the base primaries
/// exactly. The row writes the 17 controls of the primaries and no other.
#[test]
fn each_option_writes_darktable_s_values_to_one_f32_step() {
    let mut largest = 0;
    for option in OPTIONS {
        let c = darktable(option);
        let writes = writes(option).expect(option);
        assert_eq!(writes.iter().count(), WRITTEN.len(), "{option}");
        for control in WRITTEN {
            assert!(writes.get(control).is_some(), "{option}: {control}");
        }
        let mut numbers = vec![
            ("agx_restore_all", c.master_outset),
            ("agx_hue_back_all", c.master_unrotation),
        ];
        for (at, colour) in ["red", "green", "blue"].into_iter().enumerate() {
            numbers.push((control_of(colour, "fade"), c.insets[at]));
            numbers.push((control_of(colour, "hue_shift"), c.rotations[at]));
            numbers.push((control_of(colour, "restore"), c.outsets[at]));
            numbers.push((control_of(colour, "hue_back"), c.unrotations[at]));
        }
        for (control, darktable) in numbers {
            let ours = param(&writes, control);
            let off = steps(ours, darktable);
            largest = largest.max(off);
            assert!(off <= 1, "{option}: {control} {ours} against {darktable}");
        }
        // Colour adjustments on, which stores disable adjustments off, and Reverse all off.
        assert!(!writes.flag("agx_colour_adjustments"), "{option}");
        assert!(!writes.flag("agx_reverse_all"), "{option}");
        assert_eq!(writes.choice("agx_base_primaries"), c.base, "{option}");
    }
    assert!(largest <= 1);
}

/// The controls an option holds over `values`.
fn laid_over(mut values: Controls, option: &str) -> Controls {
    for (control, value) in writes(option).unwrap().iter() {
        values.set(control, value.clone());
    }
    values
}

/// What no option writes: Saturation, Keep hues and the curve and look of Tones, as
/// darktable's Reset primaries menu leaves them alone, so that choosing an option over an
/// edit moves nothing but the primaries.
#[test]
fn no_option_writes_a_control_outside_the_primaries() {
    let moved = [
        ("agx_saturation", 150.0),
        ("agx_keep_hues", 20.0),
        ("agx_contrast", 4.0),
        ("agx_highlight_roll_off", 2.0),
        ("agx_shadow_roll_off", 2.5),
        ("agx_gain", 1.2),
        ("agx_shadow_lift", 0.1),
        ("agx_brightness", 0.8),
        ("agx_curve_gamma", 2.4),
        ("agx_white_point", 8.0),
        ("agx_black_point", -8.0),
        ("agx_fit_margin", 20.0),
    ];
    let mut edit = DEFINITION.defaults();
    for (control, value) in moved {
        edit.set(control, ControlValue::Number(value));
        assert!(!WRITTEN.contains(&control), "{control}");
    }
    for option in OPTIONS {
        let after = laid_over(edit.clone(), option);
        for (control, value) in moved {
            assert_eq!(after.number(control), value, "{option}: {control}");
        }
    }
}

/// Blender-like writes the controls' own defaults, every one, and the defaults read
/// Blender-like: the scene-referred default's primaries are Blender's.
#[test]
fn blender_like_is_the_tool_s_defaults() {
    let defaults = DEFINITION.defaults();
    for (control, value) in writes("blender_like").unwrap().iter() {
        assert_eq!(defaults.get(control), Some(value), "{control}");
    }
    let image = ImageContext::full(8, 8);
    let shown = DynamicRange.matching(COLOUR_STYLE, &defaults, &image);
    assert_eq!(shown.as_deref(), Some("blender_like"));
}

/// Right after an option is written the row shows it, whichever option was held before,
/// and once any value it wrote moves, a Per colour slider or a switch alike, the row shows
/// Custom; a value it does not write moving, Contrast or Saturation, leaves it.
#[test]
fn the_row_shows_the_option_written_and_custom_once_a_value_moves() {
    let image = ImageContext::full(8, 8);
    let shown = |values: &Controls| DynamicRange.matching(COLOUR_STYLE, values, &image);
    for option in OPTIONS {
        let held = laid_over(DEFINITION.defaults(), option);
        assert_eq!(shown(&held).as_deref(), Some(option));
        for control in WRITTEN {
            let mut moved = held.clone();
            let value = match held.get(control).expect(control) {
                ControlValue::Number(n) => ControlValue::Number(n + 1.0),
                ControlValue::Bool(b) => ControlValue::Bool(!b),
                ControlValue::Choice(c) => ControlValue::Choice((c + 1) % 6),
                other => panic!("{other:?}"),
            };
            moved.set(control, value);
            assert_eq!(shown(&moved), None, "{option} with {control} moved");
        }
        for control in ["agx_contrast", "agx_saturation"] {
            let mut other = held.clone();
            other.set(control, ControlValue::Number(1.5));
            assert_eq!(shown(&other).as_deref(), Some(option), "{control}");
        }
    }
}

/// The three options are distinct sets of values, so the row can tell them apart, and a
/// name it lacks writes nothing.
#[test]
fn the_three_options_write_different_values() {
    for (i, a) in OPTIONS.iter().enumerate() {
        for b in &OPTIONS[i + 1..] {
            assert_ne!(writes(a), writes(b), "{a} and {b}");
        }
    }
    for gone in ["default", "sigmoid_like", "no_such_option"] {
        assert!(writes(gone).is_none(), "{gone}");
    }
}
