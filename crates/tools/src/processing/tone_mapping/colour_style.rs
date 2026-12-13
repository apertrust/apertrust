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

//! Colour style (decision 141): the preset row over darktable's Reset primaries menu. Each
//! option writes the primaries of its name, as `_set_blenderlike_primaries`, `_set_smooth_primaries`
//! and `_set_unmodified_primaries` (`agx.c:317`, `:371`, `:347`) do, in the units the
//! controls show, and with them Colour adjustments on and Reverse all off, which those
//! functions set too. Nothing else is written: neither Saturation, Keep hues nor a control of
//! Tones, as darktable's menu leaves its curve and look alone. The row shows the option whose
//! every written value the tool holds ([`crate::ProcessingTool::matching`]'s default), else
//! Custom.

use super::{
    ADJUSTMENTS, BASE_PRIMARIES, Controls, DEFINITION, INSETS, OUTSETS, PARAMETERS, PRIMARIES,
    REVERSE_ALL, ROTATIONS, control_of,
};
use crate::values::ControlValue;

#[cfg(test)]
mod tests;

/// The row's id.
pub(super) const COLOUR_STYLE: &str = "agx_colour_style";

/// The row's options, darktable's Reset primaries items by their words, in the order of
/// the list. Blender-like's primaries are the tool's defaults.
pub(super) const OPTIONS: [&str; 3] = ["blender_like", "smooth", "unmodified"];

/// The controls an option writes: the primaries, the two switches that `_set_*_primaries`
/// set, and no other.
pub(super) const WRITTEN: [&str; 17] = [
    ADJUSTMENTS,
    REVERSE_ALL,
    BASE_PRIMARIES,
    "agx_red_fade",
    "agx_red_hue_shift",
    "agx_green_fade",
    "agx_green_hue_shift",
    "agx_blue_fade",
    "agx_blue_hue_shift",
    "agx_restore_all",
    "agx_hue_back_all",
    "agx_red_restore",
    "agx_red_hue_back",
    "agx_green_restore",
    "agx_green_hue_back",
    "agx_blue_restore",
    "agx_blue_hue_back",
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

/// The values option `option` writes, in the units the controls show: each of darktable's
/// parameters binding to it to the bit where a value of its control reaches it, else one
/// f32 step from it ([`shown_for`]). `blender_like` writes the controls' own defaults, which
/// are the scene-referred default's, Blender-like's primaries.
pub(super) fn writes(option: &str) -> Option<Controls> {
    let primaries = match option {
        "blender_like" => blenderlike_primaries(),
        "smooth" => smooth_primaries(),
        "unmodified" => unmodified_primaries(),
        _ => return None,
    };
    let defaults = DEFINITION.defaults();
    let mut writes = Controls::new();
    let mut number = |id: &'static str, param: f32| {
        let factor = PARAMETERS.iter().find(|p| p.control == id)?.factor;
        let shown = match option {
            "blender_like" => defaults.number(id),
            _ => shown_for(param, factor),
        };
        writes.set(id, ControlValue::Number(shown));
        Some(())
    };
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
    let base = PRIMARIES.iter().position(|o| *o == primaries.base)?;
    writes.set(BASE_PRIMARIES, ControlValue::Choice(base as u32));
    for flag in [ADJUSTMENTS, REVERSE_ALL] {
        writes.set(flag, ControlValue::Bool(false));
    }
    Some(writes)
}
