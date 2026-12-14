// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2010-2026  darktable developers (ported from src/iop/channelmixerrgb.c,
// src/iop/colorbalancergb.c, src/iop/agx.c, src/iop/toneequal.c, src/iop/vignette.c and
// src/iop/exposure.c)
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

//! darktable's presets the built-in styles and the built-in presets are made from, as
//! `init_presets` sets them at the reference release, in darktable's parameters, and each
//! turned into the tool's controls by the tool's own tables, so a test holds every built-in
//! style and every built-in preset to its darktable preset control by control.

#![allow(
    clippy::excessive_precision,
    reason = "darktable's presets are copied digit for digit"
)]

use apertrust_tools::processing::{colour_balance, tone_mapping};
use apertrust_tools::{ControlValue, ProcessingTool, TOOLS};

/// A parameter's value as darktable's preset sets it.
#[derive(Clone, Copy, Debug)]
pub enum Dt {
    Number(f32),
    /// An enum's value, by the option's id the tool gives it.
    Choice(&'static str),
    Flag(bool),
}

/// One built-in style or preset: its id, its tool's, and each parameter its darktable
/// preset sets, as darktable's source computes it, in f32: a style's, those off the
/// module's defaults or that the photo moves (Colour calibration's light); a preset's,
/// every one a control holds.
pub struct Preset {
    pub id: &'static str,
    pub tool: &'static str,
    pub params: Vec<(&'static str, Dt)>,
}

/// Colour calibration's monochrome presets: the light bypassed, the pipeline's D50 under
/// XYZ, no gamut compression, and the grey weights normalised (`channelmixerrgb.c`,
/// `init_presets`).
fn monochrome(id: &'static str, grey: [f32; 3]) -> Preset {
    use Dt::{Choice, Flag, Number};
    Preset {
        id,
        tool: "colour_calibration",
        params: vec![
            ("adaptation", Choice("simple")),
            ("illuminant", Choice("no_correction")),
            ("temperature", Number(5003.0)),
            // `illuminant_to_xy(DT_ILLUMINANT_PIPE, …)`: `D50xyY`.
            ("x", Number(0.34567)),
            ("y", Number(0.35850)),
            ("gamut", Number(0.0)),
            ("grey_0", Number(grey[0])),
            ("grey_1", Number(grey[1])),
            ("grey_2", Number(grey[2])),
            ("normalize_grey", Flag(true)),
        ],
    }
}

/// Colour balance's basic colourfulness: darktable UCS, its saturation graded
/// (`colorbalancergb.c`, `init_presets`).
fn colourfulness(id: &'static str, [global, shadows, highlights]: [f32; 3]) -> Preset {
    use Dt::Number;
    Preset {
        id,
        tool: "colour_balance",
        params: vec![
            ("saturation_global", Number(global)),
            ("saturation_shadows", Number(shadows)),
            ("saturation_highlights", Number(highlights)),
        ],
    }
}

/// AgX's blender-like punchy (`agx.c`, `_set_blenderlike_params` then `_make_punchy`):
/// Blender's curve, its contrast of 2.4 compensated for gamma 2.4 against 2.2, and a look
/// of power 1.35 and saturation 1.4.
fn punchy() -> Preset {
    use Dt::Number;
    let gamma = 2.4f32;
    let pivot_y = 0.18f32.powf(1.0 / gamma);
    // `_calculate_slope_gamma_compensation`, `_epsilon` 1e-6, `_default_gamma` 2.2.
    let at_default = 0.18f32.clamp(0.0, 1.0).powf(1.0 / 2.2);
    let compensation = (gamma * 1e-6f32.max(pivot_y).powf(gamma - 1.0))
        / (2.2 * 1e-6f32.max(at_default).powf(2.2 - 1.0));
    Preset {
        id: "punchy",
        tool: "tone_mapping",
        params: vec![
            ("curve_shoulder_power", Number(1.5)),
            ("curve_gamma", Number(gamma)),
            ("curve_contrast_around_pivot", Number(2.4 * compensation)),
            ("look_brightness", Number(1.0 / (1.35 * 1.35))),
            ("look_saturation", Number(1.4)),
        ],
    }
}

/// Tone equalizer's compress shadows/highlights, EIGF, medium (`toneequal.c`,
/// `init_presets` and `compress_shadows_highlight_preset_set_exposure_params` at 0.45).
fn compress_medium() -> Preset {
    use Dt::Number;
    let step = 0.45f32;
    Preset {
        id: "open-shadows-highlights",
        tool: "tone_equalizer",
        params: vec![
            ("ev_minus_8", Number(step)),
            ("ev_minus_7", Number(5.0 / 3.0 * step)),
            ("ev_minus_6", Number(5.0 / 3.0 * step)),
            ("ev_minus_5", Number(step)),
            ("ev_minus_3", Number(-step)),
            ("ev_minus_2", Number(-5.0 / 3.0 * step)),
            ("ev_minus_1", Number(-5.0 / 3.0 * step)),
            ("ev_0", Number(-step)),
            ("zone_shift", Number(-1.57)),
            ("smoothing_size", Number(3.0)),
            ("follow_edges", Number(7.0)),
            ("smoothing_passes", Number(3.0)),
        ],
    }
}

/// Vignetting's lomo (`vignette.c`, `init_presets`).
fn lomo() -> Preset {
    use Dt::Number;
    Preset {
        id: "lomo",
        tool: "vignette",
        params: vec![
            ("scale", Number(40.0)),
            ("falloff_scale", Number(100.0)),
            ("brightness", Number(-1.0)),
            ("saturation", Number(0.5)),
        ],
    }
}

/// Every built-in style's preset, in the library's order.
pub fn presets() -> Vec<Preset> {
    vec![
        monochrome("bw-luminance", [0.0, 1.0, 0.0]),
        // ILFORD HP5+, and Fuji Acros 100.
        monochrome("bw-hp5", [0.25304098, 0.25958747, 0.48737156]),
        monochrome("bw-acros-100", [0.333, 0.313, 0.353]),
        colourfulness("natural-colour", [0.2, 0.30, -0.5]),
        colourfulness("vibrant-colour", [0.2, 0.5, -0.25]),
        punchy(),
        compress_medium(),
        lomo(),
    ]
}

/// Exposure's magic lantern defaults (`exposure.c`, `init_presets`): automatic mode with
/// darktable's deflicker defaults, and neither compensation.
fn magic_lantern_defaults() -> Preset {
    use Dt::{Choice, Flag, Number};
    Preset {
        id: "magic-lantern-defaults",
        tool: "exposure",
        params: vec![
            ("mode", Choice("automatic")),
            ("black", Number(0.0)),
            ("exposure", Number(0.0)),
            ("deflicker_percentile", Number(50.0)),
            ("deflicker_target_level", Number(-4.0)),
            ("compensate_exposure_bias", Flag(false)),
            ("compensate_hilite_pres", Flag(false)),
        ],
    }
}

/// Vignetting's lomo as its preset sets every field (`vignette.c`, `init_presets`), but
/// `unbound`, on, which no control holds.
fn lomo_preset() -> Preset {
    use Dt::{Choice, Flag, Number};
    let mut preset = lomo();
    preset.params.extend([
        ("center_x", Number(0.0)),
        ("center_y", Number(0.0)),
        ("autoratio", Flag(false)),
        ("whratio", Number(1.0)),
        ("shape", Number(1.0)),
        ("dithering", Choice("off")),
    ]);
    preset
}

/// Colour balance's basic colourfulness as its preset sets every field
/// (`colorbalancergb.c`, `init_presets`): every field 0 but the fall-offs, 1, and the
/// fulcrums, 0.1845, then the formula, global chroma and the saturations, global,
/// shadows, mid-tones and highlights, the presets after the first carrying the one before.
fn colourfulness_preset(
    id: &'static str,
    formula: &'static str,
    chroma: f32,
    saturation: [f32; 4],
) -> Preset {
    use Dt::{Choice, Number};
    let set = [
        ("chroma_global", chroma),
        ("saturation_global", saturation[0]),
        ("saturation_shadows", saturation[1]),
        ("saturation_midtones", saturation[2]),
        ("saturation_highlights", saturation[3]),
    ];
    let mut params: Vec<(&'static str, Dt)> = (colour_balance::PARAMETERS.iter())
        .map(|p| {
            let value = match p.param {
                "shadows_weight" | "highlights_weight" => 1.0,
                "mask_grey_fulcrum" | "grey_fulcrum" => 0.1845,
                param => (set.iter())
                    .find(|(name, _)| *name == param)
                    .map_or(0.0, |(_, value)| *value),
            };
            (p.param, Number(value))
        })
        .collect();
    params.push((colour_balance::FORMULA, Choice(formula)));
    Preset {
        id,
        tool: "colour_balance",
        params,
    }
}

/// `params` with each of `set` in place of its earlier value, as darktable's
/// `init_presets` changes a field between two presets and keeps the rest.
fn with(
    mut params: Vec<(&'static str, Dt)>,
    set: &[(&'static str, Dt)],
) -> Vec<(&'static str, Dt)> {
    for (name, value) in set {
        let slot = (params.iter_mut()).find(|(param, _)| param == name);
        slot.expect("a parameter the preset sets").1 = *value;
    }
    params
}

/// Colour calibration's presets' common fields (`channelmixerrgb.c`, `init_presets`): the
/// light bypassed, the pipeline's D50 under XYZ, no gamut compression and no clipping, the
/// identity mixer and the grey weights normalised.
fn mixer() -> Vec<(&'static str, Dt)> {
    use Dt::{Choice, Flag, Number};
    use apertrust_tools::processing::colour_calibration::PARAMS;
    let mut params = vec![
        ("adaptation", Choice("simple")),
        ("illuminant", Choice("no_correction")),
        ("illum_fluo", Choice("f3")),
        ("illum_led", Choice("b5")),
        ("temperature", Number(5003.0)),
        // `illuminant_to_xy(DT_ILLUMINANT_PIPE, …)`: `D50xyY`.
        ("x", Number(0.34567)),
        ("y", Number(0.35850)),
        ("gamut", Number(0.0)),
        ("clip", Flag(false)),
    ];
    params.extend(PARAMS.iter().map(|(_, param)| {
        let value = match *param {
            "normalize_grey" => Flag(true),
            param if param.starts_with("normalize") => Flag(false),
            "red_0" | "green_1" | "blue_2" => Number(1.0),
            _ => Number(0.0),
        };
        (*param, value)
    }));
    params
}

/// Colour calibration's monochrome preset `id`, clipped, with the grey weights `grey`.
fn monochrome_preset(id: &'static str, grey: [f32; 3]) -> Preset {
    use Dt::{Flag, Number};
    let set = [
        ("clip", Flag(true)),
        ("grey_0", Number(grey[0])),
        ("grey_1", Number(grey[1])),
        ("grey_2", Number(grey[2])),
    ];
    Preset {
        id,
        tool: "colour_calibration",
        params: with(mixer(), &set),
    }
}

/// Colour calibration's basic channel mixer: no adaptation, the three rows normalised and
/// no grey, unclipped.
fn basic_channel_mixer() -> Vec<(&'static str, Dt)> {
    use Dt::{Choice, Flag};
    let set = [
        ("adaptation", Choice("none")),
        ("normalize_R", Flag(true)),
        ("normalize_G", Flag(true)),
        ("normalize_B", Flag(true)),
        ("normalize_grey", Flag(false)),
    ];
    with(mixer(), &set)
}

/// Colour calibration's channel swap `id`, the basic channel mixer whose output rows take
/// the inputs `[red, green, blue]`, each the index of its one input at 1.
fn channel_swap(id: &'static str, rows: [usize; 3]) -> Preset {
    use Dt::Number;
    const ROWS: [[&str; 3]; 3] = [
        ["red_0", "red_1", "red_2"],
        ["green_0", "green_1", "green_2"],
        ["blue_0", "blue_1", "blue_2"],
    ];
    let set: Vec<(&'static str, Dt)> = (ROWS.iter().zip(rows))
        .flat_map(|(row, one)| {
            (row.iter().enumerate()).map(move |(i, p)| (*p, Number(f32::from(u8::from(i == one)))))
        })
        .collect();
    Preset {
        id,
        tool: "colour_calibration",
        params: with(basic_channel_mixer(), &set),
    }
}

/// Every built-in preset's darktable preset, by tool in the library's order and each
/// tool's in its list's: Exposure's, Vignetting's, Colour balance's, gentle to strong, the
/// legacy one last, then Colour calibration's, as darktable lists them.
pub fn builtins() -> Vec<Preset> {
    vec![
        magic_lantern_defaults(),
        lomo_preset(),
        colourfulness_preset("standard-colour", "ucs_22", 0.0, [0.2, 0.25, 0.0, -0.25]),
        colourfulness_preset("natural-colour", "ucs_22", 0.0, [0.2, 0.30, 0.0, -0.5]),
        colourfulness_preset("vibrant-colour", "ucs_22", 0.0, [0.2, 0.5, 0.0, -0.25]),
        colourfulness_preset("legacy-colour", "jzazbz", 0.2, [0.0, 0.1, 0.05, -0.05]),
        monochrome_preset("monochrome-luminance", [0.0, 1.0, 0.0]),
        monochrome_preset("ilford-hp5", [0.25304098, 0.25958747, 0.48737156]),
        monochrome_preset("ilford-delta-100", [0.24552374, 0.25366007, 0.50081619]),
        monochrome_preset(
            "ilford-delta-400-3200",
            [0.24376712, 0.23613559, 0.52009729],
        ),
        monochrome_preset("ilford-fp4", [0.24149085, 0.22149272, 0.53701643]),
        monochrome_preset("fuji-acros-100", [0.333, 0.313, 0.353]),
        Preset {
            id: "basic-channel-mixer",
            tool: "colour_calibration",
            params: basic_channel_mixer(),
        },
        channel_swap("swap-g-and-b", [0, 2, 1]),
        channel_swap("swap-g-and-r", [1, 0, 2]),
        channel_swap("swap-r-and-b", [2, 1, 0]),
    ]
}

/// A colour raw's own black, darktable's scene-referred default (`exposure.c`,
/// `reload_defaults`), −2⁻¹², which Black level correction is an offset over: a preset's
/// black is darktable's on a colour raw, the raws its automatic mode meters.
pub const COLOUR_RAW_BLACK: f32 = -1.0 / 4096.0;

/// The tool `id`.
pub fn tool(id: &str) -> &'static dyn ProcessingTool {
    *(TOOLS.iter())
        .find(|tool| tool.definition().tool.id == id)
        .expect("a tool")
}

/// darktable's parameter `param` of the tool `tool` as the tool's control shows it, by the
/// tool's own tables: Colour calibration's by `CAT` and `PARAMS`; Colour
/// balance RGB's and AgX's numbers by their `PARAMETERS`' scale, Colour balance's formula
/// by its option; Exposure's black as Black level correction, its offset over a colour
/// raw's own black ([`COLOUR_RAW_BLACK`]), and its bias compensation as Undo exposure
/// compensation; the tone equalizer's and vignetting's by name, as they are.
pub fn control(tool_id: &str, param: &str, value: Dt) -> (&'static str, ControlValue) {
    let definition = tool(tool_id).definition();
    let offset = match (tool_id, param) {
        ("exposure", "black") => COLOUR_RAW_BLACK,
        _ => 0.0,
    };
    let (control, factor) = match tool_id {
        "colour_calibration" => {
            use apertrust_tools::processing::colour_calibration::{CAT, PARAMS};
            let mixer = (CAT.iter().chain(PARAMS.iter()))
                .find(|(_, p)| *p == param)
                .map(|(control, _)| *control);
            (mixer.unwrap_or(param), 1.0)
        }
        "colour_balance" if param == colour_balance::FORMULA => (param, 1.0),
        "colour_balance" => {
            let found = (colour_balance::PARAMETERS.iter())
                .find(|p| p.param == param)
                .expect("a parameter");
            (found.control, found.scale)
        }
        "tone_mapping" => {
            let found = (tone_mapping::PARAMETERS.iter())
                .find(|p| p.param == param)
                .expect("a parameter");
            (found.control, found.shown(1.0))
        }
        "exposure" => match param {
            "black" => ("black_level", 1.0),
            "compensate_exposure_bias" => ("camera_bias", 1.0),
            param => (param, 1.0),
        },
        _ => (param, 1.0),
    };
    let found = definition.control(control).expect("a control");
    let value = match value {
        Dt::Number(number) => ControlValue::Number(number * factor - offset),
        Dt::Flag(flag) => ControlValue::Bool(flag),
        Dt::Choice(option) => {
            let apertrust_tools::ControlKind::Choice { options, .. } = found.kind else {
                panic!("{control} is no choice");
            };
            let index = options
                .iter()
                .position(|o| *o == option)
                .expect("an option");
            ControlValue::Choice(index as u32)
        }
    };
    (found.id, value)
}
