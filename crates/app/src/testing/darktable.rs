// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2010-2026  darktable developers (ported from src/iop/channelmixerrgb.c,
// src/iop/colorbalancergb.c, src/iop/agx.c, src/iop/sigmoid.c, src/iop/toneequal.c,
// src/iop/vignette.c and src/iop/exposure.c)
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

use apertrust_tools::processing::{colour_balance, colour_equalizer, dynamic_range};
use apertrust_tools::{ControlValue, ProcessingTool, TOOLS};

/// A parameter's value as darktable's preset sets it.
#[derive(Clone, Debug)]
pub enum Dt {
    Number(f32),
    /// An enum's value, by the option's id the tool gives it.
    Choice(&'static str),
    Flag(bool),
    /// An enum's value as darktable stores it, for a tool read by its own `unbind`.
    Enum(u32),
    /// A curve's nodes, darktable's `curve_nodes[c]` up to `curve_num_nodes[c]`, for a
    /// tool read by its own `unbind`.
    Nodes(Vec<[f32; 2]>),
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

/// Blender's curve gamma, 2.4, and its contrast of 2.4 compensated for that gamma against
/// 2.2 (`agx.c`, `_set_blenderlike_params`).
fn blender_curve() -> (f32, f32) {
    let gamma = 2.4f32;
    let pivot_y = 0.18f32.powf(1.0 / gamma);
    // `_calculate_slope_gamma_compensation`, `_epsilon` 1e-6, `_default_gamma` 2.2.
    let at_default = 0.18f32.clamp(0.0, 1.0).powf(1.0 / 2.2);
    let compensation = (gamma * 1e-6f32.max(pivot_y).powf(gamma - 1.0))
        / (2.2 * 1e-6f32.max(at_default).powf(2.2 - 1.0));
    (gamma, 2.4 * compensation)
}

/// AgX's blender-like punchy (`agx.c`, `_set_blenderlike_params` then `_make_punchy`):
/// Blender's curve, its contrast of 2.4 compensated for gamma 2.4 against 2.2, and a look
/// of power 1.35 and saturation 1.4.
fn punchy() -> Preset {
    use Dt::Number;
    let (gamma, contrast) = blender_curve();
    Preset {
        id: "punchy",
        tool: "dynamic_range",
        params: vec![
            ("curve_shoulder_power", Number(1.5)),
            ("curve_gamma", Number(gamma)),
            ("curve_contrast_around_pivot", Number(contrast)),
            ("look_brightness", Number(1.0 / (1.35 * 1.35))),
            ("look_saturation", Number(1.4)),
        ],
    }
}

/// Tone equalizer's compress shadows/highlights, EIGF, medium (`toneequal.c`,
/// `init_presets` and `compress_shadows_highlight_preset_set_exposure_params` at 0.45).
fn compress_medium() -> Preset {
    use Dt::Number;
    const BANDS: [&str; 9] = [
        "ev_minus_8",
        "ev_minus_7",
        "ev_minus_6",
        "ev_minus_5",
        "ev_minus_4",
        "ev_minus_3",
        "ev_minus_2",
        "ev_minus_1",
        "ev_0",
    ];
    // The bands the preset moves off 0, its centre left at the default.
    let bands = BANDS.into_iter().zip(compress(0.45));
    let mut params: Vec<_> = (bands.filter(|&(_, value)| value != 0.0))
        .map(|(band, value)| (band, Number(value)))
        .collect();
    params.extend([
        ("zone_shift", Number(-1.57)),
        ("smoothing_size", Number(3.0)),
        ("follow_edges", Number(7.0)),
        ("smoothing_passes", Number(3.0)),
    ]);
    Preset {
        id: "open-shadows-highlights",
        tool: "tone_equalizer",
        params,
    }
}

/// Vignetting's lomo (`vignette.c`, `init_presets`).
fn lomo() -> Preset {
    use Dt::Number;
    Preset {
        id: "lomo",
        tool: "vignetting",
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
        slot.expect("a parameter the preset sets").1 = value.clone();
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

/// A Colour equalizer preset's options (`colorequal.c`, `init_presets`): `threshold`,
/// `smoothing_hue`, `contrast`, `param_size` and `hue_shift`; every preset has white level
/// 1, hue analysis radius 1.5 and the guided filter on.
struct Options {
    threshold: f32,
    smoothing_hue: f32,
    contrast: f32,
    param_size: f32,
    hue_shift: f32,
}

/// The Colour equalizer's preset `id`: its options, then its saturation, hue and
/// brightness nodes, red to magenta, each gain as its change from 1, as darktable writes
/// them, `1.0f - 0.2215f`, which is `1.0f + -0.2215f` in f32.
fn colour_equalizer(
    id: &'static str,
    options: &Options,
    [sat, hue, bright]: [[f32; 8]; 3],
) -> Preset {
    use Dt::{Flag, Number};
    const COLOURS: [&str; 8] = [
        "red", "orange", "yellow", "green", "cyan", "blue", "lavender", "magenta",
    ];
    let mut params = vec![
        ("threshold", Number(options.threshold)),
        ("smoothing_hue", Number(options.smoothing_hue)),
        ("contrast", Number(options.contrast)),
        ("white_level", Number(1.0)),
        ("chroma_size", Number(1.5)),
        ("param_size", Number(options.param_size)),
        ("use_filter", Flag(true)),
        ("hue_shift", Number(options.hue_shift)),
    ];
    for (prefix, values) in [("sat", sat), ("hue", hue), ("bright", bright)] {
        let gain = prefix != "hue";
        for (colour, value) in COLOURS.iter().zip(values) {
            let value = if gain { 1.0 + value } else { value };
            let param = (colour_equalizer::PARAMETERS.iter())
                .find(|p| p.param.strip_prefix(prefix) == Some(&format!("_{colour}")))
                .expect("a node");
            params.push((param.param, Number(value)));
        }
    }
    Preset {
        id,
        tool: "colour_equalizer",
        params,
    }
}

/// The Colour equalizer's four presets, as `init_presets` lists them.
fn colour_equalizer_presets() -> [Preset; 4] {
    let options = |threshold, smoothing_hue, contrast, param_size, hue_shift| Options {
        threshold,
        smoothing_hue,
        contrast,
        param_size,
        hue_shift,
    };
    [
        colour_equalizer(
            "bleach-bypass",
            &options(0.0, 1.0, 0.0, 1.0, 0.0),
            [
                [
                    -0.2215, -0.1772, -0.3861, -0.3924, -0.4557, -0.4177, -0.2468, -0.2532,
                ],
                [15.46, 0.0, -2.21, 28.72, 16.57, 0.0, 0.0, 0.0],
                [
                    -0.250, -0.250, -0.250, -0.350, -0.350, -0.250, -0.250, -0.250,
                ],
            ],
        ),
        colour_equalizer(
            "kodachrome-64",
            &options(0.193, 1.0, -0.345, 19.0, 0.0),
            [
                [
                    0.2390, 0.0377, -0.1761, -0.1635, -0.0126, 0.0126, -0.0000, 0.1384,
                ],
                [-2.20, -17.56, -3.29, 32.93, 14.27, 6.59, -7.68, 0.0],
                [
                    -0.0063, 0.1824, -0.1950, -0.2390, -0.2453, 0.0377, -0.1572, -0.1384,
                ],
            ],
        ),
        colour_equalizer(
            "kodak-portra-400",
            &options(0.199, 1.0, -0.375, 1.0, -23.0),
            [
                [
                    0.0692, 0.0503, -0.0000, -0.0000, -0.0000, -0.0000, -0.0000, -0.0000,
                ],
                // `hue_orange`'s -4.39 is a double, narrowed to f32 as -4.39f.
                [9.88, -4.39, 15.37, 8.78, 2.20, -19.76, -3.29, 0.0],
                [
                    0.0881, 0.0629, 0.0629, -0.1069, -0.1069, -0.1006, -0.0189, -0.0000,
                ],
            ],
        ),
        colour_equalizer(
            "teal-and-orange",
            &options(0.184, 0.52, -0.3, 1.0, 0.0),
            [
                [
                    0.1572, -0.0063, -0.3270, -0.0377, -0.0000, 0.0126, -0.0000, -0.0000,
                ],
                [15.37, -24.15, 75.74, 42.81, 2.20, -36.22, 2.20, 42.81],
                [0.0; 8],
            ],
        ),
    ]
}

/// A tone equalizer preset's zones and filter (`toneequal.c`, `init_presets`): `details`,
/// `blending`, `feathering`, `iterations`, `exposure_boost` and the nine bands, with the
/// Euclidean norm but where a preset sets its own, no contrast boost or quantization and
/// darktable's σ of √2.
fn tone_equalizer(
    id: &'static str,
    details: &'static str,
    [blending, feathering, iterations, exposure_boost]: [f32; 4],
    bands: [f32; 9],
) -> Preset {
    use Dt::{Choice, Number};
    use apertrust_tools::processing::tone_equalizer::{BANDS, PARAMS};
    let mut params = vec![
        ("method", Choice("rgb_euclidean_norm")),
        ("details", Choice(details)),
        ("blending", Number(blending)),
        ("feathering", Number(feathering)),
        ("iterations", Number(iterations)),
        ("exposure_boost", Number(exposure_boost)),
        ("contrast_boost", Number(0.0)),
        ("quantization", Number(0.0)),
        ("smoothing", Number(std::f32::consts::SQRT_2)),
    ];
    for (band, value) in BANDS.iter().zip(bands) {
        let (_, param) = PARAMS.iter().find(|(c, _)| c == band).expect("a band");
        params.push((param, Number(value)));
    }
    Preset {
        id,
        tool: "tone_equalizer",
        params,
    }
}

/// The bands of compress shadows/highlights at `step`
/// (`compress_shadows_highlight_preset_set_exposure_params`): lifted below −4 EV, lowered
/// above.
fn compress(step: f32) -> [f32; 9] {
    let more = 5.0 / 3.0 * step;
    [step, more, more, step, 0.0, -step, -more, -more, -step]
}

/// The bands of the contrast tone curve at `step`
/// (`dilate_shadows_highlight_preset_set_exposure_params`): compress's undone, as a flat
/// tone curve.
fn dilate(step: f32) -> [f32; 9] {
    [-15.0, -14.0, -12.0, -8.0, 0.0, 8.0, 12.0, 14.0, 15.0].map(|n: f32| n / 9.0 * step)
}

/// The tone equalizer's presets but the mask blending and guided filter ones: simple tone
/// curve, with the power norm and no filter, its blending of 0 unread ([`unread`]);
/// compress shadows/highlights with EIGF, gentle to strong, each carrying zone shift −1.57
/// from the shadows/highlights block; the contrast tone curves, which carry the guided
/// filter's soft smoothing; and relight: fill-in.
fn tone_equalizer_presets() -> [Preset; 8] {
    let contrast = [5.0, 500.0, 1.0, -1.57];
    let simple = tone_equalizer("simple-tone-curve", "off", [0.0, 1.0, 1.0, -0.5], [0.0; 9]);
    [
        Preset {
            params: with(simple.params, &[("method", Dt::Choice("rgb_power_norm"))]),
            ..simple
        },
        tone_equalizer(
            "compress-soft",
            "full",
            [5.0, 1.0, 1.0, -1.57],
            compress(0.25),
        ),
        tone_equalizer(
            "compress-medium",
            "full",
            [3.0, 7.0, 3.0, -1.57],
            compress(0.45),
        ),
        tone_equalizer(
            "compress-strong",
            "full",
            [2.0, 20.0, 5.0, -1.57],
            compress(0.65),
        ),
        tone_equalizer("contrast-soft", "off", contrast, dilate(0.25)),
        tone_equalizer("contrast-medium", "off", contrast, dilate(0.45)),
        tone_equalizer("contrast-strong", "off", contrast, dilate(0.65)),
        tone_equalizer(
            "fill-light",
            "full",
            [5.0, 1.0, 1.0, -0.5],
            [0.0, 0.15, 0.6, 1.15, 1.33, 1.15, 0.6, 0.15, 0.0],
        ),
    ]
}

/// darktable's `float` field less or plus `step`, a `double`: `y -= 0.020` computes in
/// double and narrows to float.
fn nudged(y: f32, step: f64) -> f32 {
    (f64::from(y) + step) as f32
}

/// `powf(v, e)`, correctly rounded from f64, as every platform gives the same.
fn powf(v: f32, e: f32) -> f32 {
    f64::from(v).powf(f64::from(e)) as f32
}

/// Curves' preset `id`, as darktable's rgb curve's (`rgbcurve.c`, `init_presets`): one
/// instance, linked and preserving colours by luminance with middle grey compensated, its
/// first curve `nodes` of `curve_type` `kind`, its other two straight through seven nodes
/// and unread, as a linked instance never reads them.
fn curve(id: &'static str, nodes: Vec<[f32; 2]>, kind: u32) -> Preset {
    use Dt::{Enum, Flag, Nodes};
    const LINEAR_AB: [f32; 7] = [0.0, 0.08, 0.3, 0.5, 0.7, 0.92, 1.0];
    let straight: Vec<[f32; 2]> = LINEAR_AB.iter().map(|&v| [v, v]).collect();
    Preset {
        id,
        tool: "curves",
        params: vec![
            ("curve_nodes_0", Nodes(nodes)),
            ("curve_nodes_1", Nodes(straight.clone())),
            ("curve_nodes_2", Nodes(straight)),
            ("curve_type_0", Enum(kind)),
            ("curve_type_1", Enum(CUBIC_SPLINE)),
            ("curve_type_2", Enum(CUBIC_SPLINE)),
            // `DT_S_SCALE_AUTOMATIC_RGB`, linked.
            ("curve_autoscale", Enum(0)),
            ("compensate_middle_grey", Flag(true)),
            ("preserve_colors", Enum(1)),
        ],
    }
}

/// darktable's `CUBIC_SPLINE` and `MONOTONE_HERMITE`.
const CUBIC_SPLINE: u32 = 0;
const MONOTONE_HERMITE: u32 = 2;

/// Curves' ten presets, as `init_presets` lists them: contrast compression, from Samsung
/// NX's −2 contrast; linear; the contrast curves, nudged off linear, then the same raised
/// to the power 2.2 but at the ends; and the non-contrast curves, with no overshoot.
fn curves_presets() -> Vec<Preset> {
    const LINEAR_L: [f32; 7] = [0.0, 0.08, 0.17, 0.50, 0.83, 0.92, 1.0];
    let compression = vec![
        [0.000000, 0.000000],
        [0.003862, 0.007782],
        [0.076613, 0.156182],
        [0.169355, 0.290352],
        [0.774194, 0.773852],
        [1.000000, 1.000000],
    ];
    let linear: Vec<[f32; 2]> = LINEAR_L.iter().map(|&v| [v, v]).collect();
    let contrast = |by: f64, gamma: bool| -> Vec<[f32; 2]> {
        let steps = [0.0, -by, -1.5 * by, 0.0, 1.5 * by, by, 0.0];
        (linear.iter().zip(steps).enumerate())
            .map(|(k, (&[x, y], step))| {
                let y = if step == 0.0 { y } else { nudged(y, step) };
                match (gamma, k) {
                    (true, 1..=5) => [powf(x, 2.2), powf(y, 2.2)],
                    _ => [x, y],
                }
            })
            .collect()
    };
    let flat = |f: fn(f32) -> f32| -> Vec<[f32; 2]> {
        (LINEAR_L.iter().enumerate())
            .map(|(k, &x)| [x, if (1..=5).contains(&k) { f(x) } else { x }])
            .collect()
    };
    vec![
        curve("contrast-compression", compression, CUBIC_SPLINE),
        curve("linear", linear.clone(), CUBIC_SPLINE),
        curve(
            "contrast-medium-linear",
            contrast(0.020, false),
            CUBIC_SPLINE,
        ),
        curve("contrast-high-linear", contrast(0.040, false), CUBIC_SPLINE),
        curve("contrast-medium-gamma", contrast(0.020, true), CUBIC_SPLINE),
        curve("contrast-high-gamma", contrast(0.040, true), CUBIC_SPLINE),
        curve("gamma-2", flat(|x| x * x), MONOTONE_HERMITE),
        curve("gamma-0-5", flat(f32::sqrt), MONOTONE_HERMITE),
        // `logf(x + 1.0f) / logf(2.0f)`, each `logf` rounded to float.
        curve(
            "logarithm",
            flat(|x| (f64::from(x + 1.0).ln() as f32) / (2f64.ln() as f32)),
            MONOTONE_HERMITE,
        ),
        curve(
            "exponential",
            flat(|x| powf(2.0, x) - 1.0),
            MONOTONE_HERMITE,
        ),
    ]
}

/// AgX's curve and look (`agx.c`, `_set_default_curve_and_look_params`), with the tool's
/// Method at AgX, which every AgX preset holds.
fn agx_curve_and_look() -> Vec<(&'static str, Dt)> {
    use Dt::{Choice, Flag, Number};
    let (black, white) = (-10.0f32, 6.5f32);
    vec![
        (dynamic_range::METHOD, Choice("agx")),
        ("look_slope", Number(1.0)),
        ("look_brightness", Number(1.0)),
        ("look_lift", Number(0.0)),
        ("look_saturation", Number(1.0)),
        ("look_original_hue_mix_ratio", Number(0.6)),
        ("range_black_relative_ev", Number(black)),
        ("range_white_relative_ev", Number(white)),
        ("dynamic_range_scaling", Number(0.1)),
        ("curve_contrast_around_pivot", Number(3.0)),
        ("curve_linear_ratio_below_pivot", Number(0.0)),
        ("curve_linear_ratio_above_pivot", Number(0.0)),
        ("curve_toe_power", Number(1.5)),
        ("curve_shoulder_power", Number(3.3)),
        ("curve_target_display_black_ratio", Number(0.0)),
        ("curve_target_display_white_ratio", Number(1.0)),
        ("auto_gamma", Flag(false)),
        ("curve_gamma", Number(2.2)),
        ("curve_pivot_x", Number(-black / (white - black))),
        ("curve_pivot_y_linear_output", Number(0.18)),
    ]
}

/// AgX's primaries: the base, the insets and rotations, red to blue, before the curve, the
/// master purity boost and rotation reversal, and the purity boosts and reverse rotations
/// after it, the adjustments on and Reverse all off (`agx.c`, `_set_*_primaries`).
fn agx_primaries(
    base: &'static str,
    [insets, rotations]: [[f32; 3]; 2],
    [master_outset, master_unrotation]: [f32; 2],
    [outsets, unrotations]: [[f32; 3]; 2],
) -> Vec<(&'static str, Dt)> {
    use Dt::{Choice, Flag, Number};
    let mut params = vec![
        (dynamic_range::BASE_PRIMARIES_PARAM, Choice(base)),
        ("disable_primaries_adjustments", Flag(false)),
        ("completely_reverse_primaries", Flag(false)),
        ("master_outset_ratio", Number(master_outset)),
        ("master_unrotation_ratio", Number(master_unrotation)),
    ];
    let names = [
        ["red_inset", "green_inset", "blue_inset"],
        ["red_rotation", "green_rotation", "blue_rotation"],
        ["red_outset", "green_outset", "blue_outset"],
        ["red_unrotation", "green_unrotation", "blue_unrotation"],
    ];
    for (names, values) in names.iter().zip([insets, rotations, outsets, unrotations]) {
        params.extend(names.iter().zip(values).map(|(n, v)| (*n, Number(v))));
    }
    params
}

/// AgX's unmodified primaries: Rec. 2020 as it is, everything restored.
fn unmodified_primaries() -> Vec<(&'static str, Dt)> {
    agx_primaries("rec2020", [[0.0; 3]; 2], [1.0, 1.0], [[0.0; 3]; 2])
}

/// AgX's Blender primaries, the same matrices under D50 as Blender's, the rotations not
/// reversed but ready to be.
fn blender_primaries() -> Vec<(&'static str, Dt)> {
    let insets = [0.29462451, 0.25861925, 0.14641371];
    let rotations = [0.03540329, -0.02108586, -0.06305724];
    let outsets = [0.290776401758, 0.263155400753, 0.045810721815];
    agx_primaries(
        "rec2020",
        [insets, rotations],
        [1.0, 0.0],
        [outsets, rotations],
    )
}

/// AgX's smooth primaries, sigmoid's smooth, in the working profile: purity not restored
/// but ready to be, the rotations reversed.
fn smooth_primaries() -> Vec<(&'static str, Dt)> {
    // `deg2radf`: `deg * M_PI_F / 180.f`.
    let rotations = [2.0f32, -1.0, -3.0].map(|deg| deg * std::f32::consts::PI / 180.0);
    let insets = [0.1, 0.1, 0.15];
    agx_primaries(
        "working_profile",
        [insets, rotations],
        [0.0, 1.0],
        [insets, rotations],
    )
}

/// AgX's six presets, as `init_presets` lists them, each building on its curve and look
/// and the primaries; the scene-referred default is the tool's defaults.
fn dynamic_range_presets() -> Vec<Preset> {
    use Dt::Number;
    let preset = |id, parts: [Vec<(&'static str, Dt)>; 2], set: &[(&'static str, Dt)]| {
        let [look, primaries] = parts;
        Preset {
            id,
            tool: "dynamic_range",
            params: with(look.into_iter().chain(primaries).collect(), set),
        }
    };
    let (gamma, contrast) = blender_curve();
    let blender = [
        ("curve_shoulder_power", Number(1.5)),
        ("curve_toe_power", Number(1.5)),
        ("curve_gamma", Number(gamma)),
        ("curve_contrast_around_pivot", Number(contrast)),
    ];
    let punchy = [
        ("look_brightness", Number(1.0 / (1.35 * 1.35))),
        ("look_lift", Number(0.0)),
        ("look_saturation", Number(1.4)),
    ];
    let sigmoid = [
        ("look_original_hue_mix_ratio", Number(1.0)),
        ("curve_contrast_around_pivot", Number(3.07)),
        ("curve_toe_power", Number(1.40)),
        ("curve_shoulder_power", Number(3.71)),
    ];
    let sigmoid_smooth = [
        ("look_original_hue_mix_ratio", Number(0.0)),
        ("curve_contrast_around_pivot", Number(2.98)),
        ("curve_toe_power", Number(1.61)),
        ("curve_shoulder_power", Number(3.02)),
    ];
    let look = agx_curve_and_look;
    vec![
        preset("agx-unmodified", [look(), unmodified_primaries()], &[]),
        preset("agx-blender-like", [look(), blender_primaries()], &blender),
        preset(
            "agx-blender-like-punchy",
            [look(), blender_primaries()],
            &[&blender[..], &punchy].concat(),
        ),
        preset("agx-sigmoid-like", [look(), blender_primaries()], &sigmoid),
        // sigmoid-like smooth carries sigmoid-like default's curve and look.
        preset(
            "agx-sigmoid-like-smooth",
            [with(look(), &sigmoid), smooth_primaries()],
            &sigmoid_smooth,
        ),
        preset("agx-smooth", [look(), smooth_primaries()], &[]),
    ]
}

/// Sigmoid's four presets, as `init_presets` (`sigmoid.c`) writes them on zeroed
/// parameters, each from the one before it, with the tool's Method at Sigmoid: neutral
/// grey, ACES 100-nit like, Reinhard and smooth. Its choices are darktable's stored values
/// (`Dt::Enum`), read by the tool's own table.
fn sigmoid_presets() -> Vec<Preset> {
    use Dt::{Choice, Enum, Number};
    use apertrust_plugin::Operation as _;
    let schema = apertrust_operations::sigmoid::Sigmoid.schema();
    let zeroed: Vec<(&'static str, Dt)> = (schema.params.iter())
        .map(|p| match p.kind {
            apertrust_plugin::Kind::Choice { .. } => (p.name, Enum(0)),
            _ => (p.name, Number(0.0)),
        })
        .chain([(dynamic_range::METHOD, Choice("sigmoid"))])
        .collect();
    let neutral_grey = with(
        zeroed,
        &[
            ("display_white_target", Number(100.0)),
            ("display_black_target", Number(0.0152)),
            ("color_processing", Enum(0)),
            ("middle_grey_contrast", Number(1.22)),
            ("contrast_skewness", Number(0.65)),
            ("hue_preservation", Number(100.0)),
        ],
    );
    let aces = with(
        neutral_grey.clone(),
        &[
            ("middle_grey_contrast", Number(1.6)),
            ("contrast_skewness", Number(-0.2)),
            ("hue_preservation", Number(0.0)),
        ],
    );
    let reinhard = with(
        aces.clone(),
        &[
            ("middle_grey_contrast", Number(1.0)),
            ("contrast_skewness", Number(0.0)),
            ("color_processing", Enum(1)),
        ],
    );
    // `deg2radf`: `deg * M_PI_F / 180.f`.
    let rad = |deg: f32| Number(deg * std::f32::consts::PI / 180.0);
    let smooth = with(
        reinhard.clone(),
        &[
            ("middle_grey_contrast", Number(1.5)),
            ("contrast_skewness", Number(-0.2)),
            ("color_processing", Enum(0)),
            ("hue_preservation", Number(0.0)),
            ("red_inset", Number(0.1)),
            ("green_inset", Number(0.1)),
            ("blue_inset", Number(0.15)),
            ("red_rotation", rad(2.0)),
            ("green_rotation", rad(-1.0)),
            ("blue_rotation", rad(-3.0)),
            ("purity", Number(0.0)),
            ("base_primaries", Enum(1)),
        ],
    );
    let preset = |id, params| Preset {
        id,
        tool: "dynamic_range",
        params,
    };
    vec![
        preset("sigmoid-neutral-grey", neutral_grey),
        preset("sigmoid-aces-100-nit-like", aces),
        preset("sigmoid-reinhard", reinhard),
        preset("sigmoid-smooth", smooth),
    ]
}

/// Whether `preset` is one of Dynamic range's Sigmoid method's, which its tool's table
/// reads ([`controls`]).
fn sigmoid(preset: &Preset) -> bool {
    (preset.params.iter()).any(|(param, value)| {
        *param == dynamic_range::METHOD && matches!(value, Dt::Choice("sigmoid"))
    })
}

/// Every built-in preset's darktable preset, by tool in the library's order and each
/// tool's in its list's: Exposure's, Vignetting's, Colour balance's, gentle to strong, the
/// legacy one last, then Colour calibration's, the Colour equalizer's, the tone equalizer's, Curves' and
/// Dynamic range's, AgX's then Sigmoid's.
pub fn builtins() -> Vec<Preset> {
    let mut presets = vec![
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
    ];
    presets.extend(colour_equalizer_presets());
    presets.extend(tone_equalizer_presets());
    presets.extend(curves_presets());
    presets.extend(dynamic_range_presets());
    presets.extend(sigmoid_presets());
    presets
}

/// A colour raw's own black, darktable's scene-referred default (`exposure.c`,
/// `reload_defaults`), −2⁻¹², which Black level correction is an offset over: a preset's
/// black is darktable's on a colour raw, the raws its automatic mode meters.
pub const COLOUR_RAW_BLACK: f32 = -1.0 / 4096.0;

/// Each control of `preset`'s tool with its value from darktable's preset, by the
/// parameter it comes from: by [`control`], a value darktable never reads at the
/// control's default ([`unread`]), or for Curves by its own `unbind` of darktable's one
/// instance as its first, Luma's, every control `unbind` gives no value at its default,
/// as `SetTool` leaves the other tabs straight; for a Sigmoid preset of Dynamic range, Method
/// at Sigmoid and each of Sigmoid's controls by the tool's `unbind` of darktable's
/// `sigmoid`, through its table.
pub fn controls(preset: &Preset) -> Vec<(&'static str, &'static str, ControlValue)> {
    if sigmoid(preset) {
        return sigmoid_controls(preset);
    }
    if preset.tool != "curves" {
        return (preset.params.iter())
            .map(|(param, value)| match (preset.tool, *param) {
                ("dynamic_range", dynamic_range::PIVOT_PARAM) => {
                    (*param, dynamic_range::PIVOT, pivot(preset))
                }
                _ if unread(preset, param) => {
                    let (control, _) = control(preset.tool, param, value.clone());
                    let found = tool(preset.tool).definition().control(control);
                    (*param, control, found.expect("a control").default())
                }
                _ => {
                    let (control, value) = control(preset.tool, param, value.clone());
                    (*param, control, value)
                }
            })
            .collect();
    }
    use apertrust_plugin::{ParamValues, Value};
    let mut stored = ParamValues::new();
    for (param, value) in &preset.params {
        match value {
            Dt::Nodes(nodes) => {
                let c = param.strip_prefix("curve_nodes_").expect("a curve");
                for (k, [x, y]) in nodes.iter().enumerate() {
                    stored.set(&format!("{param}_{k}_x"), Value::Float(*x));
                    stored.set(&format!("{param}_{k}_y"), Value::Float(*y));
                }
                let count = i64::try_from(nodes.len()).unwrap();
                stored.set(&format!("curve_num_nodes_{c}"), Value::Int(count));
            }
            Dt::Enum(value) => stored.set(param, Value::Choice(*value)),
            Dt::Flag(flag) => stored.set(param, Value::Bool(*flag)),
            Dt::Number(number) => stored.set(param, Value::Float(*number)),
            Dt::Choice(option) => panic!("{param}: {option} is a control's option"),
        }
    }
    let mut params = apertrust_tools::mapping::Params::new();
    params.set("rgbcurve", 0, stored);
    let found = tool(preset.tool);
    let unbound = found.unbind(&params).expect("darktable's preset unbinds");
    (found.definition().controls.iter())
        .map(|control| {
            let value = unbound.get(control.id).cloned();
            (
                control.id,
                control.id,
                value.unwrap_or_else(|| control.default()),
            )
        })
        .collect()
}

/// A Sigmoid preset's controls ([`controls`]): Method at Sigmoid, then each of Sigmoid's by
/// its table's parameter.
fn sigmoid_controls(preset: &Preset) -> Vec<(&'static str, &'static str, ControlValue)> {
    use apertrust_plugin::{ParamValues, Value};
    use dynamic_range::sigmoid::{MAPPING, SIGMOID};
    let mut stored = ParamValues::new();
    for (param, value) in &preset.params {
        match value {
            Dt::Number(number) => stored.set(param, Value::Float(*number)),
            Dt::Enum(value) => stored.set(param, Value::Choice(*value)),
            Dt::Choice(_) => {}
            Dt::Flag(_) | Dt::Nodes(_) => panic!("{param}: sigmoid has none"),
        }
    }
    let mut params = apertrust_tools::mapping::Params::new();
    params.set(SIGMOID, 0, stored);
    let found = tool(preset.tool);
    let unbound = found.unbind(&params).expect("darktable's preset unbinds");
    let (_, method) = control(preset.tool, dynamic_range::METHOD, Dt::Choice("sigmoid"));
    let method = (dynamic_range::METHOD, dynamic_range::METHOD, method);
    let rows = MAPPING.iter().map(|row| {
        let value = unbound
            .get(row.control)
            .cloned()
            .expect("every control held");
        (row.param.param, row.control, value)
    });
    std::iter::once(method).chain(rows).collect()
}

/// Whether darktable's `param` of `preset` is a value its setup never reads, which the
/// tool keeps at its control's default (decision 51): the tone equalizer's blending with
/// no filter, as simple tone curve's 0, below Smoothing size's least, stores.
fn unread(preset: &Preset, param: &str) -> bool {
    let off =
        (preset.params.iter()).any(|(p, v)| *p == "details" && matches!(v, Dt::Choice("off")));
    preset.tool == "tone_equalizer" && param == "blending" && off
}

/// AgX's pivot as Subject exposure shows it, in EV over the preset's range.
fn pivot(preset: &Preset) -> ControlValue {
    let number = |name: &str| match preset.params.iter().find(|(p, _)| *p == name) {
        Some((_, Dt::Number(number))) => *number,
        _ => panic!("{name}: a number"),
    };
    ControlValue::Number(dynamic_range::pivot_ev(
        number(dynamic_range::PIVOT_PARAM),
        number(dynamic_range::BLACK_PARAM),
        number(dynamic_range::WHITE_PARAM),
    ))
}

/// What [`control`] takes from darktable's parameter `param` after scaling it: Exposure's
/// black's colour raw's own black, the Colour equalizer's gains' 100, nothing elsewhere. A
/// control's value is as near as f32 rounds a number of this size and its own.
pub fn offset(tool_id: &str, param: &str) -> f32 {
    match (tool_id, param) {
        ("exposure", "black") => COLOUR_RAW_BLACK,
        ("colour_equalizer", param) => (colour_equalizer::PARAMETERS.iter())
            .find(|p| p.param == param)
            .map_or(0.0, |p| -p.offset),
        _ => 0.0,
    }
}

/// The tool `id`.
pub fn tool(id: &str) -> &'static dyn ProcessingTool {
    *(TOOLS.iter())
        .find(|tool| tool.definition().tool.id == id)
        .expect("a tool")
}

/// darktable's parameter `param` of the tool `tool` as the tool's control shows it, by the
/// tool's own tables: Colour calibration's by `CAT` and `PARAMS`; Colour balance RGB's and
/// AgX's numbers by their `PARAMETERS`' scale, Colour balance's formula by its option,
/// AgX's toggles by its `FLAGS`, its base primaries by their option and Fit margin as a
/// percentage; the Colour equalizer's by its `PARAMETERS`' factor and offset, its guided
/// filter as Follow colour areas; Exposure's black as Black level correction, its offset
/// over a colour raw's own black ([`COLOUR_RAW_BLACK`]), and its bias compensation as Undo
/// exposure compensation; the tone equalizer's by its `PARAMS`, its σ as Curve smoothing;
/// and vignetting's and exposure's by the controls' words. AgX's pivot is read with its range
/// ([`controls`]).
pub fn control(tool_id: &str, param: &str, value: Dt) -> (&'static str, ControlValue) {
    let definition = tool(tool_id).definition();
    let offset = offset(tool_id, param);
    let (control, factor) = match tool_id {
        "colour_equalizer" if param == "use_filter" => (colour_equalizer::FOLLOW_COLOUR_AREAS, 1.0),
        "colour_equalizer" => {
            let found = (colour_equalizer::PARAMETERS.iter())
                .find(|p| p.param == param)
                .expect("a parameter");
            (found.control, found.factor)
        }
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
        "dynamic_range" => match param {
            dynamic_range::METHOD => (param, 1.0),
            dynamic_range::BASE_PRIMARIES_PARAM => (dynamic_range::BASE_PRIMARIES, 1.0),
            dynamic_range::PIVOT_PARAM => panic!("the pivot is read with its range"),
            // Fit margin, a percentage of darktable's ratio.
            "dynamic_range_scaling" => (dynamic_range::SCALING, 100.0),
            param => match dynamic_range::FLAGS.iter().find(|(_, p)| *p == param) {
                Some((control, _)) => (*control, 1.0),
                None => {
                    let found = (dynamic_range::PARAMETERS.iter())
                        .find(|p| p.param == param)
                        .expect("a parameter");
                    (found.control, found.shown(1.0))
                }
            },
        },
        "tone_equalizer" => {
            use apertrust_tools::processing::tone_equalizer::PARAMS;
            // The built-in style names the controls themselves.
            let found = PARAMS.iter().find(|(_, p)| *p == param);
            (found.map_or(param, |(control, _)| *control), 1.0)
        }
        "exposure" => match param {
            "black" => ("black_level_correction", 1.0),
            "compensate_exposure_bias" => ("undo_exposure_compensation", 1.0),
            "compensate_hilite_pres" => ("undo_highlight_protection", 1.0),
            "deflicker_percentile" => ("meter_at", 1.0),
            "deflicker_target_level" => ("place_at", 1.0),
            param => (param, 1.0),
        },
        "vignetting" => match param {
            "scale" => ("fall_off_start", 1.0),
            "falloff_scale" => ("fall_off_radius", 1.0),
            "center_x" => ("horizontal_centre", 1.0),
            "center_y" => ("vertical_centre", 1.0),
            "autoratio" => ("automatic_ratio", 1.0),
            "whratio" => ("width_height_ratio", 1.0),
            param => (param, 1.0),
        },
        _ => (param, 1.0),
    };
    let found = definition.control(control).expect("a control");
    // The tone equalizer's σ as Curve smoothing's s, σ = √2^(1 + s).
    let value = match (tool_id, param, value) {
        ("tone_equalizer", "smoothing", Dt::Number(sigma)) => Dt::Number(2.0 * sigma.log2() - 1.0),
        (_, _, value) => value,
    };
    let value = match value {
        Dt::Number(number) => ControlValue::Number(number * factor - offset),
        Dt::Flag(flag) => ControlValue::Bool(flag),
        Dt::Enum(_) | Dt::Nodes(_) => panic!("{param} is read by the tool's unbind"),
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
