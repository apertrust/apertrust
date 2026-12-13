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

use super::super::{DEFINITION, PARAMETERS, ToneMapping, pivot_x};
use super::*;
use crate::ProcessingTool;
use apertrust_plugin::ImageContext;

/// What `init_presets` (`agx.c:2562`) gives an option, as darktable's C values: every
/// parameter the preset sets, copied digit for digit, the f32 literals as darktable's
/// compiler reads them. The contrast of Blender-like and the punchy brightness are the
/// values darktable's own `powf` arithmetic gives, taken from a C program of its functions
/// (`_calculate_slope_gamma_compensation`, `2.4f * compensation`, `1.f / (1.35f * 1.35f)`).
#[derive(Clone)]
struct Darktable {
    white: f32,
    black: f32,
    scaling: f32,
    contrast: f32,
    shoulder: f32,
    toe: f32,
    gamma: f32,
    pivot_x: f32,
    pivot_y: f32,
    above: f32,
    below: f32,
    white_ratio: f32,
    black_ratio: f32,
    auto_gamma: bool,
    slope: f32,
    lift: f32,
    brightness: f32,
    saturation: f32,
    hue_mix: f32,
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

/// `_set_scene_referred_default_params`: the defaults of the curve and look, then
/// `_set_blenderlike_primaries`.
fn scene_referred() -> Darktable {
    Darktable {
        white: 6.5,
        black: -10.0,
        scaling: 0.1,
        contrast: 3.0,
        shoulder: 3.30,
        toe: 1.50,
        gamma: 2.2,
        // `-black / (white - black)` in f32.
        pivot_x: 0.606060624,
        pivot_y: 0.18,
        above: 0.0,
        below: 0.0,
        white_ratio: 1.0,
        black_ratio: 0.0,
        auto_gamma: false,
        slope: 1.0,
        lift: 0.0,
        brightness: 1.0,
        saturation: 1.0,
        hue_mix: 0.6,
        base: 2,
        master_outset: 1.0,
        master_unrotation: 0.0,
        insets: [0.29462451, 0.25861925, 0.14641371],
        rotations: BLENDER_ROTATIONS,
        outsets: [0.290776401758, 0.263155400753, 0.045810721815],
        unrotations: BLENDER_ROTATIONS,
    }
}

/// `_set_smooth_primaries` over `p`.
fn smooth_primaries(p: Darktable) -> Darktable {
    let insets = [0.1, 0.1, 0.15];
    Darktable {
        base: 1,
        insets,
        rotations: SMOOTH_ROTATIONS,
        master_outset: 0.0,
        master_unrotation: 1.0,
        outsets: insets,
        unrotations: SMOOTH_ROTATIONS,
        ..p
    }
}

/// `init_presets`' presets, by the row's option.
fn darktable(option: &str) -> Darktable {
    let blender = Darktable {
        shoulder: 1.5,
        toe: 1.5,
        gamma: 2.4,
        contrast: 2.45352459,
        ..scene_referred()
    };
    let sigmoid = Darktable {
        hue_mix: 1.0,
        contrast: 3.07,
        toe: 1.40,
        shoulder: 3.71,
        ..scene_referred()
    };
    match option {
        "default" => scene_referred(),
        "blender_like" => blender,
        "blender_like_punchy" => Darktable {
            brightness: 0.548696816,
            lift: 0.0,
            saturation: 1.4,
            ..blender
        },
        "sigmoid_like" => sigmoid,
        "sigmoid_like_smooth" => Darktable {
            hue_mix: 0.0,
            contrast: 2.98,
            toe: 1.61,
            shoulder: 3.02,
            ..smooth_primaries(sigmoid)
        },
        "smooth" => smooth_primaries(scene_referred()),
        "unmodified" => Darktable {
            master_unrotation: 1.0,
            insets: [0.0; 3],
            rotations: [0.0; 3],
            outsets: [0.0; 3],
            unrotations: [0.0; 3],
            ..scene_referred()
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
    // Fit margin, which binds nothing, shows a percentage.
    let factor = match control {
        "agx_fit_margin" => 100.0,
        _ => {
            PARAMETERS
                .iter()
                .find(|p| p.control == control)
                .unwrap()
                .factor
        }
    };
    writes.number(control) / factor
}

/// Every value an option writes against darktable's C value of its parameter, to one f32
/// step (A4's bound), most of them to the bit: the curve, the look, the range, the pivot's
/// place and every primaries value, and the toggles and the base primaries exactly. The
/// row writes all 36 controls of the tool, and no other.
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
            ("agx_white_point", c.white),
            ("agx_black_point", c.black),
            ("agx_fit_margin", c.scaling),
            ("agx_contrast", c.contrast),
            ("agx_highlight_roll_off", c.shoulder),
            ("agx_shadow_roll_off", c.toe),
            ("agx_curve_gamma", c.gamma),
            ("agx_subject_brightness", c.pivot_y),
            ("agx_highlights_start", c.above),
            ("agx_shadows_start", c.below),
            ("agx_output_white", c.white_ratio),
            ("agx_output_black", c.black_ratio),
            ("agx_gain", c.slope),
            ("agx_shadow_lift", c.lift),
            ("agx_brightness", c.brightness),
            ("agx_saturation", c.saturation),
            ("agx_keep_hues", c.hue_mix),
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
        // The pivot's place in the range, where the tool stores the subject in EV.
        let at = pivot_x(
            writes.number("agx_subject_exposure"),
            writes.number("agx_black_point"),
            writes.number("agx_white_point"),
        );
        let off = steps(at, c.pivot_x);
        largest = largest.max(off);
        assert!(
            off <= 1,
            "{option}: curve_pivot_x {at} against {}",
            c.pivot_x
        );
        assert_eq!(writes.flag("agx_keep_s_shape"), c.auto_gamma, "{option}");
        // Colour adjustments on, which stores disable adjustments off, and Reverse all off.
        assert!(!writes.flag("agx_colour_adjustments"), "{option}");
        assert!(!writes.flag("agx_reverse_all"), "{option}");
        assert_eq!(writes.choice("agx_base_primaries"), c.base, "{option}");
    }
    assert!(largest <= 1);
}

/// Blender-like's contrast is darktable's `2.4 · compensation`, the compensation computed
/// in f32 as `_calculate_slope_gamma_compensation` does, against the value darktable's own
/// functions give: the f32 below, within one step.
#[test]
fn blender_like_s_contrast_is_darktable_s_gamma_compensated_slope() {
    let pivot_y = 0.18f32.powf(1.0 / 2.4);
    let compensation = slope_gamma_compensation(2.4, pivot_y);
    assert!(steps(compensation, 1.02230191) <= 1, "{compensation}");
    let contrast = style("blender_like").unwrap().curve_contrast_around_pivot;
    assert!(steps(contrast, 2.45352459) <= 1, "{contrast}");
    // At the default gamma the compensation is 1.
    assert!(steps(slope_gamma_compensation(2.2, 0.18f32.powf(1.0 / 2.2)), 1.0) <= 1);
}

/// Default writes the controls' own defaults, every one, and the defaults read Default.
#[test]
fn default_is_the_tool_s_defaults() {
    let defaults = DEFINITION.defaults();
    let writes = writes("default").unwrap();
    for (control, value) in writes.iter() {
        assert_eq!(defaults.get(control), Some(value), "{control}");
    }
    let image = ImageContext::full(8, 8);
    let shown = ToneMapping.matching(COLOUR_STYLE, &defaults, &image);
    assert_eq!(shown.as_deref(), Some("default"));
}

/// The controls an option holds over the tool's defaults.
fn holding(option: &str) -> Controls {
    let mut values = DEFINITION.defaults();
    for (control, value) in writes(option).unwrap().iter() {
        values.set(control, value.clone());
    }
    values
}

/// Right after an option is written the row shows it, whichever option was held before,
/// and once any value it wrote moves, a Per colour slider or Contrast alike, the row shows
/// Custom.
#[test]
fn the_row_shows_the_option_written_and_custom_once_a_value_moves() {
    let image = ImageContext::full(8, 8);
    let shown = |values: &Controls| ToneMapping.matching(COLOUR_STYLE, values, &image);
    for option in OPTIONS {
        let held = holding(option);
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
    }
}

/// The seven options are distinct sets of values, so the row can tell them apart, and the
/// ones darktable shares primaries between differ in their curve or look.
#[test]
fn the_seven_options_write_different_values() {
    for (i, a) in OPTIONS.iter().enumerate() {
        for b in &OPTIONS[i + 1..] {
            assert_ne!(writes(a), writes(b), "{a} and {b}");
        }
    }
    assert!(writes("no_such_option").is_none());
}
