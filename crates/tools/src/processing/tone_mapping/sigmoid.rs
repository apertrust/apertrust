// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2020-2026  darktable developers (ported from src/iop/sigmoid.c)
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

//! Sigmoid, Tone mapping's second method (decisions 142 and 146; `docs/tools/sigmoid.md`):
//! darktable's sigmoid as the user edits with it, on a page of Apertrust's own, one page
//! with no tabs, each of its ids under the method's prefix, `sigmoid_`.
//!
//! - Contrast, Contrast balance and Bright colours, then while Bright colours is Fade to
//!   white, darktable's per channel, Keep hues and the closed group Per colour: each
//!   primary's fade and hue shift on AgX's painted tracks of its purity and hue
//!   ([`Track::AgxPurity`], [`Track::AgxHue`]), where darktable paints one stop of the
//!   colour, Restore and Base primaries.
//! - Output, closed: Output white and Output black.
//!
//! Each control is shown as darktable's slider shows its parameter, through the method's
//! mapping table ([`MAPPING`]): the fades and Restore as percentages of darktable's
//! fractions, the hue shifts in degrees of its radians ([`Map::Factor`]), the rest as
//! darktable stores them. Every default is the operation's, darktable's new instance and
//! its scene-referred default, so the binding, derived from the table, sets a parameter
//! only while its control is off it.
//!
//! The method is built here on a definition of its own ([`Sigmoid`]), its controls, page,
//! table and binding checked as a tool's are. Joining Tone mapping's definition as the
//! Method row's `sigmoid`, its page shown while Method holds it, `sigmoid` planned and
//! `agx` left out while it is chosen, comes with switching (decision 142, planned).

use apertrust_plugin::ImageContext;

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    ChoiceStyle, Control, ControlKind, Group, GroupKind, ProcessingDefinition, Reset, Row, Slider,
    Tab, ToolDefinition, Unit,
};
use crate::mapping::{self, Map, Mapping};
use crate::painted::Primary;
use crate::{Base, Owned, ProcessingTool, Setting, ToolValues, Track};

/// The tool the method is a method of: Tone mapping.
const TONE_MAPPING: &str = "tone_mapping";

/// The operation it drives.
pub const SIGMOID: &str = "sigmoid";

/// darktable's `RAD_2_DEG`, 180/π, as its slider's f32 factor holds it.
const RAD_2_DEG: f32 = (180.0 / std::f64::consts::PI) as f32;

/// darktable's largest rotation of a primary, in radians.
const ROTATION: f32 = 0.4;

pub const CONTRAST: &str = "sigmoid_contrast";
pub const CONTRAST_BALANCE: &str = "sigmoid_contrast_balance";
/// Bright colours, darktable's color processing: Fade to white, per channel, or Keep
/// colour, RGB ratio.
pub const BRIGHT_COLOURS: &str = "sigmoid_bright_colours";
pub const FADE_TO_WHITE: &str = "fade_to_white";
pub const KEEP_COLOUR: &str = "keep_colour";
pub const KEEP_HUES: &str = "sigmoid_keep_hues";
pub const RESTORE: &str = "sigmoid_restore";
pub const BASE_PRIMARIES: &str = "sigmoid_base_primaries";
pub const OUTPUT_WHITE: &str = "sigmoid_output_white";
pub const OUTPUT_BLACK: &str = "sigmoid_output_black";

/// Bright colours' options, darktable's order.
const BRIGHT: [&str; 2] = [FADE_TO_WHITE, KEEP_COLOUR];

/// The base primaries, by the operation's choices, darktable's order.
pub const PRIMARIES: [&str; 5] = [
    "working_profile",
    "rec2020",
    "display_p3",
    "adobe_rgb",
    "srgb",
];

/// A number control shown `factor` times its parameter, `range` and `default` in the
/// parameter's units as darktable's params hold them. `step` is darktable's over its soft
/// range, in the units shown.
const fn number(
    id: &'static str,
    (min, max): (f32, f32),
    factor: f32,
    step: f32,
    default: f32,
    unit: Option<Unit>,
) -> Control {
    Control::number(
        id,
        (min * factor, max * factor),
        step,
        default * factor,
        unit,
    )
}

/// A choice of `options`, darktable's first the default.
const fn choice(id: &'static str, options: &'static [&'static str]) -> Control {
    Control {
        id,
        kind: ControlKind::Choice {
            options,
            default: 0,
            unported: &[],
        },
        unit: None,
        unported: false,
    }
}

/// A primary's fade, darktable's attenuation: 0 % to 99 % of a fraction, stepping by
/// 0.5 % over its soft range.
const fn fade(id: &'static str) -> Control {
    number(id, (0.0, 0.99), 100.0, 0.5, 0.0, Some(Unit::Percent))
}

/// A primary's hue shift, darktable's rotation: ±0.4 rad shown in degrees, stepping by
/// 0.1°.
const fn hue_shift(id: &'static str) -> Control {
    number(
        id,
        (-ROTATION, ROTATION),
        RAD_2_DEG,
        0.1,
        0.0,
        Some(Unit::Degrees),
    )
}

/// The controls in the page's order: darktable's hard ranges in the units its sliders
/// show, its defaults (`dt_iop_sigmoid_params_t`).
pub static CONTROLS: [Control; 14] = [
    number(CONTRAST, (0.1, 10.0), 1.0, 0.01, 1.5, None),
    number(CONTRAST_BALANCE, (-1.0, 1.0), 1.0, 0.01, 0.0, None),
    choice(BRIGHT_COLOURS, &BRIGHT),
    number(
        KEEP_HUES,
        (0.0, 100.0),
        1.0,
        1.0,
        100.0,
        Some(Unit::Percent),
    ),
    fade("sigmoid_red_fade"),
    hue_shift("sigmoid_red_hue_shift"),
    fade("sigmoid_green_fade"),
    hue_shift("sigmoid_green_hue_shift"),
    fade("sigmoid_blue_fade"),
    hue_shift("sigmoid_blue_hue_shift"),
    number(RESTORE, (0.0, 1.0), 100.0, 1.0, 0.0, Some(Unit::Percent)),
    choice(BASE_PRIMARIES, &PRIMARIES),
    number(
        OUTPUT_WHITE,
        (20.0, 1600.0),
        1.0,
        0.5,
        100.0,
        Some(Unit::Percent),
    ),
    number(
        OUTPUT_BLACK,
        (0.0, 15.0),
        1.0,
        0.01,
        0.0152,
        Some(Unit::Percent),
    ),
];

/// A row of the mapping table: `control` against `sigmoid`'s `param` through `map`.
const fn row(control: &'static str, param: &'static str, map: Map) -> Mapping {
    Mapping {
        control,
        param: Owned::new(SIGMOID, param),
        map,
    }
}

/// The method's mapping table to darktable's sigmoid (decision 51), one row per
/// parameter, each control's transfer its slider's factor.
pub static MAPPING: [Mapping; 14] = [
    row(CONTRAST, "middle_grey_contrast", Map::Same),
    row(CONTRAST_BALANCE, "contrast_skewness", Map::Same),
    row(
        BRIGHT_COLOURS,
        "color_processing",
        Map::Choice(&[(FADE_TO_WHITE, 0), (KEEP_COLOUR, 1)]),
    ),
    row(KEEP_HUES, "hue_preservation", Map::Same),
    row("sigmoid_red_fade", "red_inset", Map::Factor(100.0)),
    row(
        "sigmoid_red_hue_shift",
        "red_rotation",
        Map::Factor(RAD_2_DEG),
    ),
    row("sigmoid_green_fade", "green_inset", Map::Factor(100.0)),
    row(
        "sigmoid_green_hue_shift",
        "green_rotation",
        Map::Factor(RAD_2_DEG),
    ),
    row("sigmoid_blue_fade", "blue_inset", Map::Factor(100.0)),
    row(
        "sigmoid_blue_hue_shift",
        "blue_rotation",
        Map::Factor(RAD_2_DEG),
    ),
    row(RESTORE, "purity", Map::Factor(100.0)),
    row(
        BASE_PRIMARIES,
        "base_primaries",
        Map::Choice(&[
            ("working_profile", 0),
            ("rec2020", 1),
            ("display_p3", 2),
            ("adobe_rgb", 3),
            ("srgb", 4),
        ]),
    ),
    row(OUTPUT_WHITE, "display_white_target", Map::Same),
    row(OUTPUT_BLACK, "display_black_target", Map::Same),
];

/// A primary's fade, unfilled as AgX's, one decimal, over darktable's soft range, 0 to
/// 50 %, on AgX's track of the primary's purity falling as the fade grows: the inset moves
/// the primary towards white as AgX's does (`dt_rotate_and_scale_primary`, `sigmoid.c` and
/// `agx.c`).
const fn fade_row(control: &'static str, primary: Primary) -> Row {
    Row::Slider(
        Slider::new(control)
            .soft(0.0, 50.0)
            .decimals(1)
            .track(Track::AgxPurity {
                primary,
                attenuate: true,
            })
            .no_fill(),
    )
}

/// A primary's hue shift, unfilled as AgX's, one decimal, on AgX's track of the primary's
/// hue, not reversed: the rotation turns the primary as AgX's hue shift does.
const fn hue_shift_row(control: &'static str, primary: Primary) -> Row {
    Row::Slider(
        Slider::new(control)
            .decimals(1)
            .track(Track::AgxHue {
                primary,
                reverse: false,
            })
            .no_fill(),
    )
}

/// The one page: Contrast, Contrast balance, Bright colours, then with Fade to white
/// Keep hues and Per colour, closed at first, as darktable's `gui_changed` shows them;
/// then Output, closed at first.
pub static PAGE: [Row; 5] = [
    Row::Slider(Slider::new(CONTRAST).soft(0.7, 3.0).decimals(3)),
    Row::slider(CONTRAST_BALANCE),
    Row::Choice {
        control: BRIGHT_COLOURS,
        style: ChoiceStyle::List,
        end: &[],
    },
    // Keep hues and the primaries act on the per-channel curves alone.
    Row::When {
        control: BRIGHT_COLOURS,
        is: &[FADE_TO_WHITE],
        rows: &[
            Row::slider(KEEP_HUES),
            Row::Group(Group {
                id: "sigmoid_per_colour",
                kind: GroupKind::Collapsible,
                rows: &[
                    fade_row("sigmoid_red_fade", Primary::Red),
                    hue_shift_row("sigmoid_red_hue_shift", Primary::Red),
                    fade_row("sigmoid_green_fade", Primary::Green),
                    hue_shift_row("sigmoid_green_hue_shift", Primary::Green),
                    fade_row("sigmoid_blue_fade", Primary::Blue),
                    hue_shift_row("sigmoid_blue_hue_shift", Primary::Blue),
                    Row::Slider(Slider::new(RESTORE).decimals(0)),
                    // Last, as on AgX's Per colour.
                    Row::Choice {
                        control: BASE_PRIMARIES,
                        style: ChoiceStyle::List,
                        end: &[],
                    },
                ],
            }),
        ],
    },
    // darktable's display luminance.
    Row::Group(Group {
        id: "sigmoid_output",
        kind: GroupKind::Collapsible,
        rows: &[
            Row::soft_slider(OUTPUT_WHITE, 50.0, 100.0),
            Row::Slider(Slider::new(OUTPUT_BLACK).soft(0.0, 1.0).decimals(4)),
        ],
    }),
];

/// The method's page as a definition of its own, Tone mapping's, until it joins Tone
/// mapping's definition with switching.
pub static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: TONE_MAPPING,
        tabs: &[Tab {
            id: None,
            rows: &PAGE,
        }],
        before: &[],
        after: &[],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        menus: &[],
        toolbar: &[],
        cursors: &[],
        shortcuts: &[],
        lives: crate::Lives::ToolsPanel,
    },
    version: 1,
    // Background only: the tone mapper's parameters are global (decision 33).
    layers: false,
    // darktable has no fit for sigmoid: Contrast sets the range the curve takes.
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: false,
    always_on: false,
    reads_stage: false,
    controls: &CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &[],
    // darktable's `description()` in src/iop/sigmoid.c at the reference release.
    facts: Some(Facts {
        purpose: Purpose::CorrectiveAndCreative,
        input: Line::LinearRgbSceneReferred,
        process: Line::NonLinearRgb,
        output: Line::LinearRgbDisplayReferred,
    }),
    // src/iop/sigmoid.c's flags: `IOP_FLAGS_INCLUDE_IN_STYLES`, not `_UNSAFE_COPY`.
    copy_safe: true,
    in_styles: true,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &MAPPING,
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
};

/// Every parameter of `sigmoid`, each with its control, in the table's order.
static OWNS: [Owned; 14] = owns();

const fn owns() -> [Owned; 14] {
    let mut owns = [MAPPING[0].param; 14];
    let mut i = 0;
    while i < MAPPING.len() {
        owns[i] = MAPPING[i].param;
        i += 1;
    }
    owns
}

/// The Sigmoid method on its own definition ([`DEFINITION`]): its binding the mapping
/// table's, its reverse the table's too. It is in no tool list; Tone mapping takes its
/// parts with switching.
pub struct Sigmoid;

impl ProcessingTool for Sigmoid {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    /// The mapping table's settings: each control off its default sets its parameter,
    /// the fades and Restore over 100 and the hue shifts in radians. None, at the
    /// defaults, sets anything.
    fn bind(&self, values: &ToolValues, _image: &ImageContext, _base: &Base) -> Vec<Setting> {
        mapping::bind(&DEFINITION, values)
    }
}

#[cfg(test)]
mod tests;
