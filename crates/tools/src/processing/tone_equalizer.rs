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

//! Tone equalizer (`docs/tools/tone-equalizer.md`): darktable's tone equalizer as
//! the user edits with it, in the first pass (decision 2): darktable's page, its tabs
//! Simple, Advanced and Masking, its controls in `gui_init`'s order under its labels.
//!
//! - **Simple:** the nine bands, −8 EV to +0 EV of the mask, each its exposure correction.
//! - **Advanced:** curve smoothing, then the mask's exposure and contrast compensations.
//! - **Masking:** the luminance estimator and the filter that preserves details, every
//!   darktable option, the two guided filters not ported; then, while a filter is chosen,
//!   its diffusion, diameter, edges refinement and quantisation, as darktable shows them.
//! - **Under every tab:** darktable's display of the exposure mask, a view mode that no
//!   edit stores, drawn disabled until the mask preview comes.
//!
//! Each control is one `toneequal` parameter as darktable's slider shows it: the bands, the
//! compensations and the mask settings as they are, and the curve's σ as darktable's
//! slider shows it, `s` with σ = √2^(1 + s). It is switched (decision 32), as darktable
//! leaves the tone equalizer off on a new photo: off, it renders nothing; any write of a
//! control turns it on, with darktable's defaults for the others, until its reset turns it
//! off, `toneequal` planned while it is on. Its first step, on at its defaults, brings
//! the operation's curve with every band at 0, darktable's ripple of −0.013 to +0.025 EV
//! at the default smoothing, as darktable's first step does.
//!
//! Every slider is darktable's: its hard range the control's, its track darktable's soft
//! range, its decimals and its step darktable's (`docs/tools/tone-equalizer.md`, Sliders
//! against darktable). The contrast compensation, on the Advanced tab, shows only with
//! the guided filter or EIGF, chosen on the Masking tab, as darktable shows it.
//!
//! The Advanced tab opens with darktable's graph of the bands, a second view of them
//! (decision 2): the design system's equalizer, drawing the curve the operation renders
//! through them ([`ProcessingTool::curve`], decision 31), from the fit `apertrust-color`
//! holds for the operation's setup and the graph alike (decision 65). Left out until the
//! renderer can draw them: the wands on the two compensations, which need the mask's
//! histogram.

use apertrust_color::tone_equalizer::Curve;
use apertrust_plugin::{ImageContext, Value};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    ChoiceStyle, Control, ControlKind, ProcessingDefinition, Reset, Row, SettingRow, Slider, Tab,
    ToolDefinition, Track, Unit, Widget,
};
use crate::transfer::Transfer;
use crate::values::{ControlValue, Controls};
use crate::{Base, Owned, ProcessingTool, Setting, ToolValues, switched_from};

pub struct ToneEqualizer;

/// The operation it drives.
const TONE_EQUALIZER: &str = "toneequal";

/// The nine bands, −8 EV to 0 EV of the zones, by their ids, each its label.
pub const BANDS: [&str; 9] = [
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

/// Curve smoothing: darktable's slider for the curve's σ, `s` with σ = √2^(1 + s).
pub const CURVE_SMOOTHING: &str = "curve_smoothing";
/// The zones' filter's passes, a whole number the slider shows without decimals.
pub const SMOOTHING_PASSES: &str = "smoothing_passes";
/// The brightness estimator, its options the operation's choices in the operation's order.
pub const BRIGHTNESS_FROM: &str = "brightness_from";
pub const METHODS: [&str; 7] = [
    "rgb_average",
    "hsl_lightness",
    "hsv_value_rgb_max",
    "rgb_sum",
    "rgb_euclidean_norm",
    "rgb_power_norm",
    "rgb_geometric_mean",
];
/// Preserve details, the zones' filter, its options as the page lists them: darktable's
/// no, averaged EIGF, EIGF, averaged guided filter and guided filter.
pub const PRESERVE_DETAILS: &str = "preserve_details";
pub const FILTERS: [&str; 5] = ["off", "half", "full", "half_guided", "full_guided"];
/// Each of [`FILTERS`] as the operation's choice (`docs/ports/toneequal.md`): no, averaged
/// guided filter, guided filter, averaged EIGF, EIGF, by their index.
const FILTER_VALUES: [u32; 5] = [0, 3, 4, 1, 2];
/// The filters the operation does not port yet (`docs/ports/toneequal.md`, Planned).
const GUIDED_FILTERS: [&str; 2] = ["half_guided", "full_guided"];
/// Every filter: darktable shows the filter's settings with any of them, none without
/// (`show_guiding_controls`).
const FILTERED: [&str; 4] = ["half", "full", "half_guided", "full_guided"];
/// The filters darktable shows the contrast compensation with, those it acts with: the
/// guided filter and EIGF, not their averaged forms (`show_guiding_controls`).
const CONTRASTED: [&str; 2] = ["full", "full_guided"];

/// Each control with the `toneequal` parameter it sets, darktable's name, which is not the
/// control's: the bands' below −2 EV are not their labels (`shadows` is the −4 EV band;
/// `docs/ports/toneequal.md`, Parameters).
const PARAMS: [(&str, &str); 18] = [
    (BANDS[0], "noise"),
    (BANDS[1], "ultra_deep_blacks"),
    (BANDS[2], "deep_blacks"),
    (BANDS[3], "blacks"),
    (BANDS[4], "shadows"),
    (BANDS[5], "midtones"),
    (BANDS[6], "highlights"),
    (BANDS[7], "whites"),
    (BANDS[8], "speculars"),
    (CURVE_SMOOTHING, "smoothing"),
    ("zone_shift", "exposure_boost"),
    ("zone_spread", "contrast_boost"),
    (BRIGHTNESS_FROM, "method"),
    (PRESERVE_DETAILS, "details"),
    (SMOOTHING_PASSES, "iterations"),
    ("smoothing_size", "blending"),
    ("follow_edges", "feathering"),
    ("zone_steps", "quantization"),
];

/// Curve smoothing's transfer function, darktable's `smoothing_callback`: σ = √2^(1 + s),
/// `powf(M_SQRT2_F, 1.0f + s)`, correctly rounded from f64 so every platform binds the
/// same σ, so `s` at 0 is darktable's default, √2, and the slider's ends are the schema's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveSmoothing;

impl Transfer for CurveSmoothing {
    fn value(&self, s: f32) -> f32 {
        f64::from(std::f32::consts::SQRT_2).powf(f64::from(1.0 + s)) as f32
    }

    fn derivative(&self, s: f32) -> f32 {
        self.value(s) * std::f32::consts::LN_2 / 2.0
    }
}

/// A band's gain, −2 EV to +2 EV, darktable's default 0.
const fn band(id: &'static str) -> Control {
    Control::number(id, (-2.0, 2.0), 0.01, 0.0, Some(Unit::Ev))
}

/// darktable's hard ranges are the controls', in the units its sliders show; its soft
/// ranges, the rows', lie within them. Every control is named after its parameter. Each
/// step is darktable's, what its slider steps by over its soft range, which a key steps
/// by here.
static CONTROLS: [Control; 18] = [
    band(BANDS[0]),
    band(BANDS[1]),
    band(BANDS[2]),
    band(BANDS[3]),
    band(BANDS[4]),
    band(BANDS[5]),
    band(BANDS[6]),
    band(BANDS[7]),
    band(BANDS[8]),
    // σ = √2^(1 + s), so 0.6306887 to 2.5227547, the schema's range.
    Control::number(CURVE_SMOOTHING, (-2.33, 1.67), 0.01, 0.0, None),
    Control::number("zone_shift", (-16.0, 16.0), 0.05, 0.0, Some(Unit::Ev)),
    Control::number("zone_spread", (-16.0, 16.0), 0.01, 0.0, Some(Unit::Ev)),
    Control {
        id: BRIGHTNESS_FROM,
        kind: ControlKind::Choice {
            options: &METHODS,
            default: 4,
            unported: &[],
        },
        unit: None,
        unported: false,
    },
    Control {
        id: PRESERVE_DETAILS,
        kind: ControlKind::Choice {
            options: &FILTERS,
            default: 2,
            unported: &GUIDED_FILTERS,
        },
        unit: None,
        unported: false,
    },
    Control::number(SMOOTHING_PASSES, (1.0, 20.0), 1.0, 1.0, None),
    Control::number(
        "smoothing_size",
        (0.01, 100.0),
        0.5,
        5.0,
        Some(Unit::Percent),
    ),
    Control::number("follow_edges", (0.01, 10000.0), 0.5, 1.0, None),
    Control::number("zone_steps", (0.0, 2.0), 0.01, 0.0, Some(Unit::Ev)),
];

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "tone_equalizer",
        tabs: &[
            Tab {
                id: Some("simple"),
                rows: &[
                    Row::slider(BANDS[0]),
                    Row::slider(BANDS[1]),
                    Row::slider(BANDS[2]),
                    Row::slider(BANDS[3]),
                    Row::slider(BANDS[4]),
                    Row::slider(BANDS[5]),
                    Row::slider(BANDS[6]),
                    Row::slider(BANDS[7]),
                    Row::slider(BANDS[8]),
                ],
            },
            Tab {
                id: Some("advanced"),
                rows: &[
                    // darktable's graph of the bands, a second view of them (decision 2).
                    Row::Custom {
                        widget: Widget::Equalizer,
                        controls: &BANDS,
                    },
                    Row::soft_slider(CURVE_SMOOTHING, -1.0, 1.0),
                    // darktable's wands on the two compensations come with the mask's
                    // histogram.
                    Row::soft_slider("zone_shift", -4.0, 4.0),
                    // Following the Masking tab's filter, as darktable's does.
                    Row::When {
                        control: PRESERVE_DETAILS,
                        is: &CONTRASTED,
                        rows: &[Row::soft_slider("zone_spread", -2.0, 2.0)],
                    },
                ],
            },
            Tab {
                id: Some("masking"),
                rows: &[
                    Row::Choice {
                        control: BRIGHTNESS_FROM,
                        style: ChoiceStyle::List,
                        end: &[],
                    },
                    Row::Choice {
                        control: PRESERVE_DETAILS,
                        style: ChoiceStyle::List,
                        end: &[],
                    },
                    Row::When {
                        control: PRESERVE_DETAILS,
                        is: &FILTERED,
                        rows: &[
                            Row::Slider(Slider::new(SMOOTHING_PASSES).decimals(0).soft(1.0, 5.0)),
                            Row::soft_slider("smoothing_size", 1.0, 45.0),
                            Row::soft_slider("follow_edges", 0.1, 50.0),
                            Row::slider("zone_steps"),
                        ],
                    },
                ],
            },
        ],
        before: &[],
        // darktable's toggle under its notebook: the mask in place of the photo, a view
        // mode that no edit stores (`docs/tools/README.md`, rule 10).
        after: &[Row::Setting(SettingRow {
            id: "display_exposure_mask",
            kind: ControlKind::Bool { default: false },
            decimals: 0,
            track: Track::Plain,
            key: None,
            words: None,
            end: &[],
        })],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        menus: &[],
        toolbar: &[],
        cursors: &[],
        shortcuts: &[],
        lives: crate::Lives::ToolsPanel,
    },
    version: 2,
    layers: true,
    auto: false,
    switched: true,
    always_on: false,
    reads_stage: false,
    controls: &CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &[],
    // darktable's `description()` in src/iop/toneequal.c at the reference release.
    facts: Some(Facts {
        purpose: Purpose::CorrectiveAndCreative,
        input: Line::LinearRgbSceneReferred,
        process: Line::QuasiLinearRgb,
        output: Line::QuasiLinearRgbSceneReferred,
    }),
    // src/iop/toneequal.c's flags: `IOP_FLAGS_INCLUDE_IN_STYLES`, not `_UNSAFE_COPY`.
    copy_safe: true,
    in_styles: true,
    publishes: &[],
    adjust: &[],
    followed: &[],
    follows_actions: &[],
    show_as: &[],
};

/// Every parameter of `toneequal`, each by its control: the tool is darktable's and owns
/// them all.
static OWNS: [Owned; 18] = owns();

const fn owns() -> [Owned; 18] {
    let mut owns = [Owned::new(TONE_EQUALIZER, ""); 18];
    let mut i = 0;
    while i < PARAMS.len() {
        owns[i] = Owned::new(TONE_EQUALIZER, PARAMS[i].1);
        i += 1;
    }
    owns
}

/// The curve's σ for curve smoothing's `s`.
fn smoothing(s: f32) -> f32 {
    CurveSmoothing.value(s)
}

impl ProcessingTool for ToneEqualizer {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    /// Each control off its default sets its parameter: a number as it is, curve
    /// smoothing as σ, the passes as the nearest whole number, a brightness estimator by
    /// its index, a filter by the operation's choice of it.
    fn bind(&self, values: &ToolValues, _image: &ImageContext, _base: &Base) -> Vec<Setting> {
        PARAMS
            .iter()
            .filter_map(|&(id, param)| {
                let value = match id {
                    BRIGHTNESS_FROM => Value::Choice(values.choice(id)?),
                    PRESERVE_DETAILS => {
                        Value::Choice(*FILTER_VALUES.get(values.choice(id)? as usize)?)
                    }
                    CURVE_SMOOTHING => Value::Float(smoothing(values.number(id)?)),
                    SMOOTHING_PASSES => Value::Int(values.number(id)?.round() as i64),
                    _ => Value::Float(values.number(id)?),
                };
                Some(Setting::new(TONE_EQUALIZER, param, value))
            })
            .collect()
    }

    /// Version 1 planned `toneequal` while a control was off its default, darktable's then
    /// as now, and bound every one that was: such an edit is on, its values as they were;
    /// any other rendered nothing, so it is off, its values dropped (decision 32).
    fn migrate(&self, from: u32, values: ToolValues) -> ToolValues {
        if from >= 2 {
            return values;
        }
        let off = values.off_defaults(&DEFINITION.defaults());
        let rendered = off.values().next().is_some();
        switched_from(values, rendered)
    }

    /// The bands' curve as `toneequal` renders it (decision 31), on the graph's axes: the
    /// correction in EV for the mask's exposure in EV, darktable's fit of the nine gains at
    /// the σ the binding sets, through the curve `apertrust-color` gives the operation's
    /// setup too: at the defaults, darktable's ripple, which the tool on renders. The
    /// panel draws it while the tool is off too, through the values it keeps (decision
    /// 115). `None` where the fit fails.
    fn curve(&self, control: &str, values: &Controls) -> Option<Box<dyn Fn(f32) -> f32>> {
        if !BANDS.contains(&control) {
            return None;
        }
        let bands = BANDS.map(|band| value_of(values, band));
        let curve = Curve::new(&bands, sigma(values))?;
        Some(Box::new(move |exposure| {
            curve.ev(f64::from(exposure)) as f32
        }))
    }

    /// The curve's σ, which sets how far a drag on the graph reaches, as darktable's.
    fn curve_width(&self, control: &str, values: &Controls) -> Option<f32> {
        BANDS.contains(&control).then(|| sigma(values))
    }
}

/// The curve's σ while the controls hold `values`, as the binding sets it.
fn sigma(values: &Controls) -> f32 {
    smoothing(value_of(values, CURVE_SMOOTHING))
}

/// A band's or curve smoothing's value in `values`; its default, 0, where they hold none.
fn value_of(values: &Controls, control: &str) -> f32 {
    match values.get(control) {
        Some(ControlValue::Number(value)) => *value,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests;
