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

//! Colour style (decision 141): the preset row over darktable's AgX presets. Each option
//! writes darktable's whole preset of its name, as `init_presets` (`agx.c:2562`) builds
//! it: the curve, the look and every primaries value, Colour adjustments on and Reverse
//! all off, in the units the controls show. The row shows the option whose every written
//! value the tool holds ([`crate::ProcessingTool::matching`]'s default), else Custom.

use super::{
    ADJUSTMENTS, BASE_PRIMARIES, BLACK, CONTRAST, CURVE_GAMMA, Controls, DEFINITION,
    HIGHLIGHT_ROLL_OFF, HIGHLIGHTS_START, INSETS, KEEP_S_SHAPE, OUTPUT, OUTPUT_BLACK, OUTPUT_WHITE,
    OUTSETS, PARAMETERS, PIVOT, PRIMARIES, REVERSE_ALL, ROTATIONS, SCALING, SHADOW_ROLL_OFF,
    SHADOWS_START, WHITE, control_of,
};
use crate::values::ControlValue;
use apertrust_color::agx_curve::{DEFAULT_GAMMA, EPSILON};

#[cfg(test)]
mod tests;

/// The row's id.
pub(super) const COLOUR_STYLE: &str = "agx_colour_style";

/// The row's options, darktable's presets by their words, in the order of the list.
pub(super) const OPTIONS: [&str; 7] = [
    "default",
    "blender_like",
    "blender_like_punchy",
    "sigmoid_like",
    "sigmoid_like_smooth",
    "smooth",
    "unmodified",
];

/// The controls an option writes: every control of the tool, as the presets set every
/// parameter the page shows.
pub(super) const WRITTEN: [&str; 36] = [
    WHITE,
    BLACK,
    CONTRAST,
    HIGHLIGHT_ROLL_OFF,
    SHADOW_ROLL_OFF,
    "agx_gain",
    "agx_shadow_lift",
    "agx_brightness",
    PIVOT,
    OUTPUT,
    HIGHLIGHTS_START,
    SHADOWS_START,
    OUTPUT_WHITE,
    OUTPUT_BLACK,
    KEEP_S_SHAPE,
    CURVE_GAMMA,
    SCALING,
    "agx_saturation",
    "agx_keep_hues",
    ADJUSTMENTS,
    "agx_red_fade",
    "agx_red_hue_shift",
    "agx_green_fade",
    "agx_green_hue_shift",
    "agx_blue_fade",
    "agx_blue_hue_shift",
    REVERSE_ALL,
    "agx_restore_all",
    "agx_hue_back_all",
    "agx_red_restore",
    "agx_red_hue_back",
    "agx_green_restore",
    "agx_green_hue_back",
    "agx_blue_restore",
    "agx_blue_hue_back",
    BASE_PRIMARIES,
];

/// The primaries a preset starts from, as darktable's parameters: the base primaries by
/// their option, each primary's attenuation and rotation before tone mapping, the two
/// masters, and each purity boost and reverse rotation after it.
pub(super) struct Primaries {
    pub(super) base: &'static str,
    pub(super) insets: [f32; 3],
    pub(super) rotations: [f32; 3],
    pub(super) master_outset: f32,
    pub(super) master_unrotation: f32,
    pub(super) outsets: [f32; 3],
    pub(super) unrotations: [f32; 3],
}

/// One preset's parameters, darktable's names: the input range, the curve, the look and
/// the primaries. The pivot's place is the range's: `curve_pivot_x` is
/// `-black / (white - black)` in every preset, which the tool stores as 0 EV.
pub(super) struct Style {
    pub(super) range_white_relative_ev: f32,
    pub(super) range_black_relative_ev: f32,
    pub(super) dynamic_range_scaling: f32,
    pub(super) curve_contrast_around_pivot: f32,
    pub(super) curve_shoulder_power: f32,
    pub(super) curve_toe_power: f32,
    pub(super) curve_gamma: f32,
    pub(super) curve_pivot_y_linear_output: f32,
    pub(super) curve_linear_ratio_above_pivot: f32,
    pub(super) curve_linear_ratio_below_pivot: f32,
    pub(super) curve_target_display_white_ratio: f32,
    pub(super) curve_target_display_black_ratio: f32,
    pub(super) auto_gamma: bool,
    pub(super) look_slope: f32,
    pub(super) look_lift: f32,
    pub(super) look_brightness: f32,
    pub(super) look_saturation: f32,
    pub(super) look_original_hue_mix_ratio: f32,
    pub(super) primaries: Primaries,
}

/// darktable's `deg2radf`, in f32 as it computes it: `deg · π / 180`.
fn deg2radf(deg: f32) -> f32 {
    deg * std::f32::consts::PI / 180.0
}

/// darktable's `_set_blenderlike_primaries` (`agx.c:317`): Blender's AgX, the scene-referred
/// defaults, the reverse rotations not applied.
fn blenderlike_primaries() -> Primaries {
    Primaries {
        base: "rec2020",
        insets: INSETS,
        rotations: ROTATIONS,
        master_outset: 1.0,
        master_unrotation: 0.0,
        outsets: OUTSETS,
        unrotations: ROTATIONS,
    }
}

/// darktable's `_set_unmodified_primaries` (`agx.c:350`).
fn unmodified_primaries() -> Primaries {
    Primaries {
        base: "rec2020",
        insets: [0.0; 3],
        rotations: [0.0; 3],
        master_outset: 1.0,
        master_unrotation: 1.0,
        outsets: [0.0; 3],
        unrotations: [0.0; 3],
    }
}

/// darktable's `_set_smooth_primaries` (`agx.c:376`): Sigmoid's smooth primaries over the
/// working profile, the purity not restored.
fn smooth_primaries() -> Primaries {
    let rotations = [deg2radf(2.0), deg2radf(-1.0), deg2radf(-3.0)];
    let insets = [0.1, 0.1, 0.15];
    Primaries {
        base: "working_profile",
        insets,
        rotations,
        master_outset: 0.0,
        master_unrotation: 1.0,
        outsets: insets,
        unrotations: rotations,
    }
}

/// darktable's `_set_default_curve_and_look_params` (`agx.c:2485`) over `primaries`.
fn curve_and_look(primaries: Primaries) -> Style {
    Style {
        range_white_relative_ev: 6.5,
        range_black_relative_ev: -10.0,
        dynamic_range_scaling: 0.1,
        curve_contrast_around_pivot: 3.0,
        curve_shoulder_power: 3.30,
        curve_toe_power: 1.50,
        curve_gamma: DEFAULT_GAMMA,
        curve_pivot_y_linear_output: 0.18,
        curve_linear_ratio_above_pivot: 0.0,
        curve_linear_ratio_below_pivot: 0.0,
        curve_target_display_white_ratio: 1.0,
        curve_target_display_black_ratio: 0.0,
        auto_gamma: false,
        look_slope: 1.0,
        look_lift: 0.0,
        look_brightness: 1.0,
        look_saturation: 1.0,
        look_original_hue_mix_ratio: 0.6,
        primaries,
    }
}

/// darktable's `_calculate_slope_gamma_compensation` (`agx.c:811`) for the preset's own
/// pivot: how much the curve's slope at `pivot_y` changes with the gamma against the
/// default one, in f32 as darktable computes it, the pivot's linear output at 0.18 held
/// between the targets 0 and 1.
fn slope_gamma_compensation(gamma: f32, pivot_y: f32) -> f32 {
    let pivot_y_at_default_gamma = 0.18f32.clamp(0.0, 1.0).powf(1.0 / DEFAULT_GAMMA);
    let at_gamma = gamma * EPSILON.max(pivot_y).powf(gamma - 1.0);
    let at_default = DEFAULT_GAMMA
        * EPSILON
            .max(pivot_y_at_default_gamma)
            .powf(DEFAULT_GAMMA - 1.0);
    at_gamma / at_default
}

/// darktable's `_set_blenderlike_params` (`agx.c:2527`): Blender's own shoulder and toe
/// power and gamma, and its contrast, 2.4, multiplied by the compensation so that the
/// operation's own division brings it back to 2.4 at the gamma 2.2.
fn blender_like() -> Style {
    let mut style = curve_and_look(blenderlike_primaries());
    style.curve_shoulder_power = 1.5;
    style.curve_toe_power = 1.5;
    style.curve_gamma = 2.4;
    let pivot_y = 0.18f32.powf(1.0 / style.curve_gamma);
    let compensation = slope_gamma_compensation(style.curve_gamma, pivot_y);
    style.curve_contrast_around_pivot = 2.4 * compensation;
    style
}

/// darktable's `_make_punchy` (`agx.c:2553`), from Blender: its brightness `1 / 1.35²`.
fn punchy(mut style: Style) -> Style {
    style.look_brightness = 1.0 / (1.35 * 1.35);
    style.look_lift = 0.0;
    style.look_saturation = 1.4;
    style
}

/// darktable's "sigmoid-like|default" (`agx.c:2594`): Blender-like primaries and the
/// tone curve matched to Sigmoid's, its hue preserved wholly.
fn sigmoid_like() -> Style {
    let mut style = curve_and_look(blenderlike_primaries());
    style.look_original_hue_mix_ratio = 1.0;
    style.curve_contrast_around_pivot = 3.07;
    style.curve_toe_power = 1.40;
    style.curve_shoulder_power = 3.71;
    style
}

/// darktable's "sigmoid-like|smooth" (`agx.c:2616`): Sigmoid's smooth primaries, no hue
/// preserved, its curve matched.
fn sigmoid_like_smooth() -> Style {
    let mut style = sigmoid_like();
    style.primaries = smooth_primaries();
    style.look_original_hue_mix_ratio = 0.0;
    style.curve_contrast_around_pivot = 2.98;
    style.curve_toe_power = 1.61;
    style.curve_shoulder_power = 3.02;
    style
}

/// darktable's preset of the row's option `option`, `init_presets`' (`agx.c:2562`):
/// `default` its scene-referred default (`_set_scene_referred_default_params`),
/// `unmodified` its "unmodified base primaries" and `smooth` its "smooth".
pub(super) fn style(option: &str) -> Option<Style> {
    Some(match option {
        "default" => curve_and_look(blenderlike_primaries()),
        "blender_like" => blender_like(),
        "blender_like_punchy" => punchy(blender_like()),
        "sigmoid_like" => sigmoid_like(),
        "sigmoid_like_smooth" => sigmoid_like_smooth(),
        "smooth" => curve_and_look(smooth_primaries()),
        "unmodified" => curve_and_look(unmodified_primaries()),
        _ => return None,
    })
}

/// What a control shows for darktable's parameter `param`, the control showing its
/// parameter times `factor`: the f32 nearest `param × factor` whose `/ factor` is `param`
/// to the bit, where one within eight f32 steps is, else `param × factor`, one f32 step
/// from it at most (A4's bound, `docs/tools/agx.md`).
fn shown_for(param: f32, factor: f32) -> f32 {
    let near = param * factor;
    let (mut up, mut down) = (near, near);
    for _ in 0..=8 {
        for shown in [up, down] {
            if shown / factor == param {
                return shown;
            }
        }
        (up, down) = (up.next_up(), down.next_down());
    }
    near
}

/// The values option `option` writes, in the units the controls show: each of
/// darktable's parameters binding to it to the bit where a value of its control reaches
/// it, else one f32 step from it ([`shown_for`]). The subject sits at 0 EV, where every
/// preset's `curve_pivot_x` is. `default` writes the controls' own defaults, which are
/// darktable's scene-referred ones.
pub(super) fn writes(option: &str) -> Option<Controls> {
    let style = style(option)?;
    let defaults = DEFINITION.defaults();
    let mut writes = Controls::new();
    let mut number = |id: &'static str, param: f32| {
        // Fit margin binds no parameter and shows a percentage.
        let factor = match id {
            SCALING => 100.0,
            _ => PARAMETERS.iter().find(|p| p.control == id)?.factor,
        };
        let shown = match option {
            "default" => defaults.number(id),
            _ => shown_for(param, factor),
        };
        writes.set(id, ControlValue::Number(shown));
        Some(())
    };
    number(WHITE, style.range_white_relative_ev)?;
    number(BLACK, style.range_black_relative_ev)?;
    number(CONTRAST, style.curve_contrast_around_pivot)?;
    number(HIGHLIGHT_ROLL_OFF, style.curve_shoulder_power)?;
    number(SHADOW_ROLL_OFF, style.curve_toe_power)?;
    number(CURVE_GAMMA, style.curve_gamma)?;
    number(OUTPUT, style.curve_pivot_y_linear_output)?;
    number(HIGHLIGHTS_START, style.curve_linear_ratio_above_pivot)?;
    number(SHADOWS_START, style.curve_linear_ratio_below_pivot)?;
    number(OUTPUT_WHITE, style.curve_target_display_white_ratio)?;
    number(OUTPUT_BLACK, style.curve_target_display_black_ratio)?;
    number("agx_gain", style.look_slope)?;
    number("agx_shadow_lift", style.look_lift)?;
    number("agx_brightness", style.look_brightness)?;
    number("agx_saturation", style.look_saturation)?;
    number("agx_keep_hues", style.look_original_hue_mix_ratio)?;
    let primaries = &style.primaries;
    number("agx_restore_all", primaries.master_outset)?;
    number("agx_hue_back_all", primaries.master_unrotation)?;
    for (at, colour) in ["red", "green", "blue"].into_iter().enumerate() {
        for (part, values) in [
            ("fade", primaries.insets),
            ("hue_shift", primaries.rotations),
            ("restore", primaries.outsets),
            ("hue_back", primaries.unrotations),
        ] {
            number(control_of(colour, part), values[at])?;
        }
    }
    // Fit margin is the pickers' margin, which no render reads; the preset still writes
    // darktable's value, so a style is the same whatever the photo's range was fitted with.
    number(SCALING, style.dynamic_range_scaling)?;
    writes.set(PIVOT, ControlValue::Number(0.0));
    let base = PRIMARIES.iter().position(|o| *o == primaries.base)?;
    writes.set(BASE_PRIMARIES, ControlValue::Choice(base as u32));
    writes.set(KEEP_S_SHAPE, ControlValue::Bool(style.auto_gamma));
    for flag in [ADJUSTMENTS, REVERSE_ALL] {
        writes.set(flag, ControlValue::Bool(false));
    }
    Some(writes)
}
