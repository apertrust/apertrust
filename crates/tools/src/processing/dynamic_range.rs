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

//! Dynamic Range (decision 142): the tone mappers as one tool, the tone mapper of the Adjust
//! tab, its methods darktable's tone mappers, chosen on the Method row above its tabs
//! ([`METHOD`], a control of the tool alone): AgX, the method of an edit holding none,
//! and Sigmoid ([`sigmoid`], decision 146), a new photo starting on the Default tone
//! mapper's, `engine.tone_mapper`, Sigmoid unless set. Each method's controls are the tool's, under its prefix; the page shows
//! the chosen method's tabs alone ([`DynamicRange`]'s `tabs`), and the binding binds the
//! chosen method's controls alone, the other's kept in the edit untouched, so a switch back
//! restores them; the plan runs the chosen method's operation alone ([`DynamicRange`]'s
//! `runs`).
//!
//! AgX (`docs/tools/agx.md`) is darktable's AgX as the user edits with it, in the first
//! pass (decision 2), on a page of Apertrust's own (decision 141) in two tabs, each of its
//! ids under the method's prefix, `agx_`:
//!
//! - **Tones:** the read-only strip of the curve (`Widget::AgxCurve`,
//!   [`DynamicRange::curve_strip`]), the histogram of what the curve reads of the photo
//!   behind it, the operation's [`INPUT_HISTOGRAM`] readout ([`DynamicRange::drawn_readout`]);
//!   Fit to photo (a line with its picker), Contrast, White point and Black point with
//!   their pickers, and the Highlight and Shadow roll-offs; then the closed groups Look
//!   (gain, shadow lift, brightness, saturation, keep hues) and Curve (the subject's
//!   exposure and brightness with their pickers, where the straight parts start, the
//!   output's white and black, Keep S-shape, Curve gamma and Fit margin).
//! - **Colours:** Colour style; then, in no group, Colour adjustments, drawn the other way
//!   round from darktable's disable adjustments, and while it is on Before the curve (each
//!   primary's fade and hue shift), After the curve (Reverse all with Copy from before at
//!   its end, and while Reverse all is off the restores and hue backs), and last Base
//!   primaries. The fades, restores,
//!   hue shifts and hue backs have darktable's painted tracks (`Track::AgxPurity` and
//!   `Track::AgxHue`).
//! - **Its auto adjust,** from the wand in its header: Fit to photo's picker read once
//!   over its default area (decision 143), writing White point and Black point as the
//!   picker does, scaled by Fit margin; not ready while the method is not AgX
//!   ([`ProcessingTool::auto_adjust_ready`]).
//!
//! Each control is shown as darktable's slider shows its parameter: its percentages as
//! percentages, so the binding divides them by 100, its rotations in degrees, and the
//! subject's exposure in EV against the range, as darktable's slider shows
//! `curve_pivot_x` with the range's width as its factor and its black as its offset. The
//! tool stores it in EV and writes `curve_pivot_x` from it and the range, so moving the
//! range keeps the subject's exposure, as darktable's `_update_pivot_x` does. Its slider is
//! darktable's for the range (decision 30): it holds black to white relative exposure, its
//! track the same, and steps by darktable's step for the range's width; a subject the
//! range's move leaves outside is clamped to the range's end and stored in the same
//! change, as `_update_pivot_x` stores it. A control's id is its English label's under
//! `agx_`; the binding maps it to the parameter's name, [`PARAMETERS`] and [`FLAGS`] holding both.
//!
//! It drives `agx`, which every photo runs, so each control starts at the operation's
//! default (rule 4 of `docs/tools/README.md`), darktable's scene-referred defaults, and
//! the binding sets a parameter only while its control is off it, the subject's while it
//! or the range is. Fit margin, which only the pickers and Match Exposure read, is stored
//! and binds nothing. The base primaries' export profile is not ported: it is drawn
//! disabled and refused.
//!
//! The five pickers pick as darktable's `color_picker_apply` does ([`DynamicRange::pick`]): the
//! quads on White point and Black point, Fit to photo setting both, and the quads on
//! Subject exposure and Subject brightness. Match Exposure, an item of the tool's ⋯ with
//! no button, sets the range from Exposure's published effective exposure; Copy from before
//! copies the primaries before the curve to after it ([`DynamicRange::action`]), unavailable while
//! Reverse all is on or Colour adjustments is off ([`DynamicRange::available`]). Colour style's
//! options each write the primaries of darktable's Reset primaries item of their name
//! (`agx_colour_style`) and nothing of the curve, the look, Saturation or Keep hues, one
//! change, and the row shows the one whose values the tool holds, else Custom; the
//! header's presets build darktable's six whole presets in, the curve and look with the
//! primaries (`data/presets/dynamic_range/`, decision 106).

#![allow(
    clippy::excessive_precision,
    reason = "defaults are copied digit for digit from darktable"
)]

use apertrust_base::settings::Choice;
use apertrust_color::WorkingProfile;
use apertrust_color::agx_curve::{Curve, CurveSettings, EPSILON};
use apertrust_plugin::{ImageContext, ReadoutValue, Value};
use serde::{Deserialize, Serialize};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    ActionEnd, AutoAdjust, ChoiceStyle, Control, ControlKind, End, Face, Group, GroupKind,
    LineStart, MenuEntry, MenuItem, OperationReadout, Picker, PickerKind, Place, PresetLayout,
    PresetRow, ProcessingDefinition, Published, Range, Reset, Row, Section, Slider, Space, Tab,
    ToolDefinition, Unit, Widget, slider_step,
};
use crate::mapping;
use crate::painted::Primary;
use crate::pick::{PickKeys, Picked, Reading, Shown};
use crate::{
    Base, ControlValue, Controls, CurveStrip, NoReading, Owned, ProcessingTool, PublishedValues,
    Reason, Setting, StripEnd, ToolValues, Track,
};

pub struct DynamicRange;

mod colour_style;
use colour_style::COLOUR_STYLE;

pub mod sigmoid;
use sigmoid::SIGMOID;

/// The tool's id.
pub const DYNAMIC_RANGE: &str = "dynamic_range";

/// The operation it drives, AgX's.
const AGX: &str = "agx";

/// Why the wand is disabled while the method is not AgX, the message in the tool's words.
pub const AUTO_ADJUST_METHOD: &str = "tool-dynamic_range-auto_adjust-method";

/// The readout of what AgX's curve reads of the photo, by its id: each channel's curve
/// input, the histogram the strip draws behind the curve (decision 19).
pub const INPUT_HISTOGRAM: &str = "input_histogram";
/// The readout of what Sigmoid's curve reads of the photo, by its id: the histogram its
/// strip draws behind the curve, over the strip's axis (decision 19).
pub const SIGMOID_INPUT_HISTOGRAM: &str = "sigmoid_input_histogram";

/// darktable's `RAD_2_DEG`, 180/π, as its slider's f32 factor holds it.
const RAD_2_DEG: f32 = (180.0 / std::f64::consts::PI) as f32;

/// The largest rotation darktable allows, in radians: about 30°.
#[allow(
    clippy::approx_constant,
    reason = "darktable's own limit, 0.5236, which is not π/6"
)]
const ROTATION: f32 = 0.5236;

/// White point and Black point, darktable's white and black relative exposure, the input
/// range, in EV around mid-grey, and the `agx` parameters they store, darktable's names.
pub const WHITE: &str = "agx_white_point";
pub const BLACK: &str = "agx_black_point";
pub const WHITE_PARAM: &str = "range_white_relative_ev";
pub const BLACK_PARAM: &str = "range_black_relative_ev";

/// Subject exposure, darktable's pivot relative exposure, stored in EV around mid-grey, as
/// darktable's slider shows `curve_pivot_x`, its parameter ([`pivot_x`]).
pub const PIVOT: &str = "agx_subject_exposure";
pub const PIVOT_PARAM: &str = "curve_pivot_x";

/// Fit margin, darktable's dynamic range scaling: the margin its pickers and Match Exposure
/// add to the range they compute, stored in the edit as darktable stores it. No render
/// reads it, so the operation has no parameter for it and the binding sets none. Moving it
/// writes nothing into the range, where darktable's `gui_changed` rescales it
/// (`docs/tools/agx.md`, Deliberate differences).
pub const SCALING: &str = "agx_fit_margin";

/// The base primaries, by the operation's choices, darktable's order; the export
/// profile is not ported. The control stores the `agx` parameter of darktable's name.
pub const BASE_PRIMARIES: &str = "agx_base_primaries";
pub const BASE_PRIMARIES_PARAM: &str = "base_primaries";
pub const PRIMARIES: [&str; 6] = [
    "export_profile",
    "working_profile",
    "rec2020",
    "display_p3",
    "adobe_rgb",
    "srgb",
];

/// The toggles, each a control and the `agx` parameter it stores. Colour adjustments
/// stores darktable's `disable_primaries_adjustments` as it is, and its row draws the
/// opposite ([`Row::InvertedToggle`]).
pub const FLAGS: [(&str, &str); 3] = [
    (KEEP_S_SHAPE, "auto_gamma"),
    (ADJUSTMENTS, "disable_primaries_adjustments"),
    (REVERSE_ALL, "completely_reverse_primaries"),
];
const KEEP_S_SHAPE: &str = "agx_keep_s_shape";
const ADJUSTMENTS: &str = "agx_colour_adjustments";
const REVERSE_ALL: &str = "agx_reverse_all";

/// A number control's parameter, and what the control shows of it: the parameter times
/// `factor`, 100 where darktable's slider shows a percentage, `RAD_2_DEG` for a rotation
/// in degrees, 1 for EV and plain numbers. The pivot is apart ([`PIVOT`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parameter {
    pub control: &'static str,
    pub param: &'static str,
    pub factor: f32,
}

impl Parameter {
    /// The parameter for a value the control shows: darktable's `value / factor`, in f32
    /// ([`mapping::stored`]).
    pub fn param(&self, shown: f32) -> f32 {
        mapping::stored(shown, self.factor)
    }

    /// What the control shows for a parameter: the f32 nearest `parameter × factor` that
    /// [`Parameter::param`] takes back to it, where one does ([`mapping::shown`]).
    pub fn shown(&self, param: f32) -> f32 {
        mapping::shown(param, self.factor)
    }
}

const fn shown_as(control: &'static str, param: &'static str, factor: f32) -> Parameter {
    Parameter {
        control,
        param,
        factor,
    }
}

/// Every number control's parameter but the pivot's.
pub static PARAMETERS: [Parameter; 30] = [
    shown_as(WHITE, WHITE_PARAM, 1.0),
    shown_as(BLACK, BLACK_PARAM, 1.0),
    shown_as(CONTRAST, "curve_contrast_around_pivot", 1.0),
    shown_as(HIGHLIGHT_ROLL_OFF, "curve_shoulder_power", 1.0),
    shown_as(SHADOW_ROLL_OFF, "curve_toe_power", 1.0),
    shown_as("agx_gain", "look_slope", 1.0),
    shown_as("agx_shadow_lift", "look_lift", 1.0),
    shown_as("agx_brightness", "look_brightness", 1.0),
    shown_as(OUTPUT, "curve_pivot_y_linear_output", 100.0),
    shown_as(HIGHLIGHTS_START, "curve_linear_ratio_above_pivot", 100.0),
    shown_as(SHADOWS_START, "curve_linear_ratio_below_pivot", 100.0),
    shown_as(OUTPUT_WHITE, "curve_target_display_white_ratio", 100.0),
    shown_as(OUTPUT_BLACK, "curve_target_display_black_ratio", 100.0),
    shown_as(CURVE_GAMMA, "curve_gamma", 1.0),
    shown_as("agx_saturation", "look_saturation", 100.0),
    shown_as("agx_keep_hues", "look_original_hue_mix_ratio", 100.0),
    shown_as("agx_red_fade", "red_inset", 100.0),
    shown_as("agx_red_hue_shift", "red_rotation", RAD_2_DEG),
    shown_as("agx_green_fade", "green_inset", 100.0),
    shown_as("agx_green_hue_shift", "green_rotation", RAD_2_DEG),
    shown_as("agx_blue_fade", "blue_inset", 100.0),
    shown_as("agx_blue_hue_shift", "blue_rotation", RAD_2_DEG),
    shown_as("agx_restore_all", "master_outset_ratio", 100.0),
    shown_as("agx_hue_back_all", "master_unrotation_ratio", 100.0),
    shown_as("agx_red_restore", "red_outset", 100.0),
    shown_as("agx_red_hue_back", "red_unrotation", RAD_2_DEG),
    shown_as("agx_green_restore", "green_outset", 100.0),
    shown_as("agx_green_hue_back", "green_unrotation", RAD_2_DEG),
    shown_as("agx_blue_restore", "blue_outset", 100.0),
    shown_as("agx_blue_hue_back", "blue_unrotation", RAD_2_DEG),
];

const CONTRAST: &str = "agx_contrast";
const HIGHLIGHT_ROLL_OFF: &str = "agx_highlight_roll_off";
const SHADOW_ROLL_OFF: &str = "agx_shadow_roll_off";
/// Subject brightness, darktable's pivot target output, which the `agx_subject_brightness`
/// picker writes with the subject.
const OUTPUT: &str = "agx_subject_brightness";
const HIGHLIGHTS_START: &str = "agx_highlights_start";
const SHADOWS_START: &str = "agx_shadows_start";
const OUTPUT_WHITE: &str = "agx_output_white";
const OUTPUT_BLACK: &str = "agx_output_black";
const CURVE_GAMMA: &str = "agx_curve_gamma";

/// The pivot's exposure as darktable's slider shows `curve_pivot_x`: its position in the
/// range, times the range's width plus its black, in f32 as darktable computes it.
pub fn pivot_ev(pivot_x: f32, black: f32, white: f32) -> f32 {
    pivot_x * (white - black) + black
}

/// `curve_pivot_x` for the pivot at `ev` in the range from `black` to `white`, the pivot
/// kept inside it: darktable's `_update_pivot_x`, which writes it when the range moves,
/// and its slider's `(value − offset) / factor`, in f32 as darktable computes them. The
/// session keeps the pivot inside the range (decision 30), but a binding takes any value
/// an edit holds, so it keeps it inside too. The range is never empty: black is at most
/// −0.1 EV and white at least 0.1.
pub fn pivot_x(ev: f32, black: f32, white: f32) -> f32 {
    (ev.clamp(black, white) - black) / (white - black)
}

/// A number control, `range` and `default` in the parameter's units as darktable's params
/// hold them, shown times `factor`. `step` is darktable's, in the units shown: what its
/// slider steps by over its soft range, which a key steps by here.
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

/// A percentage of a parameter from 0 to 1, darktable's "%" slider, stepping by 1 %.
const fn percent(id: &'static str, default: f32) -> Control {
    number(id, (0.0, 1.0), 100.0, 1.0, default, Some(Unit::Percent))
}

/// A primary's attenuation or purity boost: 0 % to 99 %, stepping by 1 %.
const fn purity(id: &'static str, default: f32) -> Control {
    number(id, (0.0, 0.99), 100.0, 1.0, default, Some(Unit::Percent))
}

/// A primary's rotation, ±30° in darktable's radians, stepping by 0.1°.
const fn rotation(id: &'static str, default: f32) -> Control {
    number(
        id,
        (-ROTATION, ROTATION),
        RAD_2_DEG,
        0.1,
        default,
        Some(Unit::Degrees),
    )
}

/// darktable's scene-referred default primaries, Blender's (`_set_blenderlike_primaries`):
/// the insets and rotations before tone mapping, the purity boosts after it, and the
/// reverse rotations equal to the rotations.
const INSETS: [f32; 3] = [0.29462451, 0.25861925, 0.14641371];
const ROTATIONS: [f32; 3] = [0.03540329, -0.02108586, -0.06305724];
const OUTSETS: [f32; 3] = [0.290776401758, 0.263155400753, 0.045810721815];

/// What Match Exposure reads: Exposure's effective exposure (decision 107).
const EXPOSURE_READ: Published = Published {
    tool: "exposure",
    id: "effective_exposure",
};

/// The Method row's control, a control of the tool alone (decision 126): the method the
/// edit uses, the default AgX. It binds no parameter itself; the binding reads it to bind
/// the chosen method's controls (decision 142).
pub const METHOD: &str = "method";

/// The methods, the tone mappers ported, each by its operation's id, in the Method row's
/// order, from the simplest to the most advanced (decision 142): Sigmoid, then AgX, the
/// default: an edit holding no method is AgX's.
pub const METHODS: [&str; 2] = [SIGMOID, AGX];

/// AgX's place in [`METHODS`], the default: an edit holding no method is AgX's.
const DEFAULT_METHOD: u32 = 1;

/// A method, as the setting `engine.tone_mapper`, the Default tone mapper, names the one a
/// new edit starts on (decision 142): each by its id in [`METHODS`], in its order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Method {
    Sigmoid,
    #[default]
    Agx,
}

impl Choice for Method {
    const OPTIONS: &'static [(Self, &'static str)] =
        &[(Self::Sigmoid, METHODS[0]), (Self::Agx, METHODS[1])];
}

impl Method {
    /// What Dynamic Range holds in a new edit on this method, so the edit records it and a
    /// later change of the setting changes no edit: nothing for AgX, the default, which an
    /// edit holding no method is; else the method.
    pub fn values(self) -> ToolValues {
        let mut values = ToolValues::new();
        let index = (Self::OPTIONS.iter()).position(|(method, _)| *method == self);
        let index = index.map_or(DEFAULT_METHOD, |at| at as u32);
        if index != DEFAULT_METHOD {
            values.set(METHOD, ControlValue::Choice(index));
        }
        values
    }
}

/// The method of the Method row's option `index`, by its operation's id: AgX where none
/// is held.
pub fn chosen(index: Option<u32>) -> &'static str {
    let index = index.unwrap_or(DEFAULT_METHOD) as usize;
    METHODS.get(index).copied().unwrap_or(AGX)
}

/// Whether `control` is the method `method`'s, by its prefix (decision 142), or Method
/// itself: the controls a method's preset holds, its Method among them.
pub fn of_method(control: &str, method: &str) -> bool {
    let prefixed = control.strip_prefix(method);
    control == METHOD || prefixed.is_some_and(|rest| rest.starts_with('_'))
}

/// The method first, then AgX's controls, then Sigmoid's ([`sigmoid::CONTROLS`]).
static CONTROLS: [Control; 51] = controls();

const fn controls() -> [Control; 51] {
    let mut all = [AGX_CONTROLS[0]; 51];
    let mut i = 0;
    while i < AGX_CONTROLS.len() {
        all[i] = AGX_CONTROLS[i];
        i += 1;
    }
    while i < all.len() {
        all[i] = sigmoid::CONTROLS[i - AGX_CONTROLS.len()];
        i += 1;
    }
    all
}

/// The method, then AgX's controls: darktable's hard ranges are the controls', in the
/// units its sliders show; its soft ranges are the rows' (`Slider::soft`). Every default
/// is the operation's, darktable's scene-referred default (`reload_defaults`).
const AGX_CONTROLS: [Control; 37] = [
    Control {
        id: METHOD,
        kind: ControlKind::Choice {
            options: &METHODS,
            default: DEFAULT_METHOD,
            unported: &[],
        },
        unit: None,
        unported: false,
    },
    number(WHITE, (0.1, 20.0), 1.0, 0.1, 6.5, Some(Unit::Ev)),
    number(BLACK, (-20.0, -0.1), 1.0, 0.1, -10.0, Some(Unit::Ev)),
    number(CONTRAST, (0.1, 10.0), 1.0, 0.05, 3.0, None),
    number(HIGHLIGHT_ROLL_OFF, (0.0, 10.0), 1.0, 0.05, 3.3, None),
    number(SHADOW_ROLL_OFF, (0.0, 10.0), 1.0, 0.05, 1.5, None),
    number("agx_gain", (0.0, 10.0), 1.0, 0.01, 1.0, None),
    number("agx_shadow_lift", (-1.0, 1.0), 1.0, 0.005, 0.0, None),
    number("agx_brightness", (0.0, 100.0), 1.0, 0.01, 1.0, None),
    // Every subject any range gives: its range for the tool's values is the input range,
    // black to white, as darktable's slider has it (`DynamicRange::range`).
    number(PIVOT, (-20.0, 20.0), 1.0, 0.1, 0.0, Some(Unit::Ev)),
    percent(OUTPUT, 0.18),
    percent(HIGHLIGHTS_START, 0.0),
    percent(SHADOWS_START, 0.0),
    number(
        OUTPUT_WHITE,
        (0.2, 1.0),
        100.0,
        0.5,
        1.0,
        Some(Unit::Percent),
    ),
    number(
        OUTPUT_BLACK,
        (0.0, 0.15),
        100.0,
        0.01,
        0.0,
        Some(Unit::Percent),
    ),
    Control::flag(KEEP_S_SHAPE, false),
    number(CURVE_GAMMA, (0.01, 100.0), 1.0, 0.05, 2.2, None),
    // Read by the pickers alone, so it binds no parameter (`DynamicRange::bind`).
    number(SCALING, (-0.5, 2.0), 100.0, 0.5, 0.1, Some(Unit::Percent)),
    number(
        "agx_saturation",
        (0.0, 10.0),
        100.0,
        1.0,
        1.0,
        Some(Unit::Percent),
    ),
    percent("agx_keep_hues", 0.6),
    Control::flag(ADJUSTMENTS, false),
    purity("agx_red_fade", INSETS[0]),
    rotation("agx_red_hue_shift", ROTATIONS[0]),
    purity("agx_green_fade", INSETS[1]),
    rotation("agx_green_hue_shift", ROTATIONS[1]),
    purity("agx_blue_fade", INSETS[2]),
    rotation("agx_blue_hue_shift", ROTATIONS[2]),
    Control::flag(REVERSE_ALL, false),
    number(
        "agx_restore_all",
        (0.0, 2.0),
        100.0,
        1.0,
        1.0,
        Some(Unit::Percent),
    ),
    number(
        "agx_hue_back_all",
        (0.0, 2.0),
        100.0,
        1.0,
        0.0,
        Some(Unit::Percent),
    ),
    purity("agx_red_restore", OUTSETS[0]),
    rotation("agx_red_hue_back", ROTATIONS[0]),
    purity("agx_green_restore", OUTSETS[1]),
    rotation("agx_green_hue_back", ROTATIONS[1]),
    purity("agx_blue_restore", OUTSETS[2]),
    rotation("agx_blue_hue_back", ROTATIONS[2]),
    Control {
        id: BASE_PRIMARIES,
        kind: ControlKind::Choice {
            options: &PRIMARIES,
            default: 2,
            unported: &["export_profile"],
        },
        unit: None,
        unported: false,
    },
];

/// An exposure or the subject, with darktable's picker `picker`, over its soft range.
const fn picked(control: &'static str, picker: &'static str, (min, max): (f32, f32)) -> Row {
    Row::Slider(Slider::new(control).end(End::Picker(picker)).soft(min, max))
}

/// A roll-off over darktable's soft range, 1 to 5, with its warning quad `warning`.
const fn warned(control: &'static str, warning: &'static str) -> Row {
    Row::Slider(
        Slider::new(control)
            .soft(1.0, 5.0)
            .end(End::Warning(warning)),
    )
}

/// darktable's pickers (`DT_COLOR_PICKER_AREA | DT_COLOR_PICKER_DENOISE`), in `gui_init`'s
/// order: white or black relative exposure from the area's largest maximum or smallest
/// minimum, and Auto tune levels' both at once, the subject kept within the new range; the
/// subject from the mean's luminance, and with Subject brightness also the output that
/// keeps the curve's linear output there ([`DynamicRange::pick`]). Each takes its control's id,
/// Fit to photo's its own.
static PICKERS: [Picker; 5] = [
    picker(WHITE, &[WHITE, PIVOT]),
    picker(BLACK, &[BLACK, PIVOT]),
    FIT_PICKER,
    picker(PIVOT, &[PIVOT]),
    picker(OUTPUT, &[PIVOT, OUTPUT]),
];

/// Fit to photo, darktable's auto tune levels: its line's id and its picker's.
const FIT_TO_PHOTO: &str = "agx_fit_to_photo";

/// Fit to photo's picker, which the tool's auto adjust reads once over its default area
/// (decision 143).
const FIT_PICKER: Picker = picker(FIT_TO_PHOTO, &[WHITE, BLACK, PIVOT]);

/// A denoised area picker of the tool's input writing `writes`.
const fn picker(id: &'static str, writes: &'static [&'static str]) -> Picker {
    Picker {
        id,
        operation: AGX,
        kind: PickerKind::Area,
        denoise: true,
        output: false,
        space: Space::Operation,
        keep: false,
        writes,
        settings: &[],
        words_by: None,
        once: None,
        icon: None,
    }
}

/// A colour's fade, `attenuate`, or restore, unfilled, as darktable's `set_feedback(0)`
/// draws it, its track darktable's ramp of the colour's purity, painted once.
const fn purity_row(control: &'static str, primary: Primary, attenuate: bool) -> Row {
    Row::Slider(
        Slider::new(control)
            .track(Track::AgxPurity { primary, attenuate })
            .no_fill(),
    )
}

/// A colour's hue shift or, `reverse`, hue back, unfilled, with one decimal, its track
/// darktable's ramp of the colour's hue, painted once.
const fn rotation_row(control: &'static str, primary: Primary, reverse: bool) -> Row {
    Row::Slider(
        Slider::new(control)
            .track(Track::AgxHue { primary, reverse })
            .decimals(1)
            .no_fill(),
    )
}

/// Tones: the read-only strip of the curve, Fit to photo's line, Contrast, White point and
/// Black point, the roll-offs, then Look, holding Saturation and Keep hues, and Curve,
/// closed at first, the curve's rows most-used first.
static TONES: [Row; 9] = [
    // darktable's show curve, read-only, drawn from all the tool's values, the histogram of
    // its readout behind it (decision 141).
    Row::Custom {
        widget: Widget::AgxCurve,
        controls: &[],
    },
    // darktable's auto tune levels: its labelled line with its picker setting both
    // exposures. Match Exposure, its read exposure, is an item of the tool's ⋯ with no
    // button, reading Exposure's effective exposure.
    Row::Line {
        start: LineStart::Label(FIT_TO_PHOTO),
        readouts: &[],
        end: &[
            End::Picker(FIT_TO_PHOTO),
            End::Action(ActionEnd {
                id: MATCH_EXPOSURE,
                face: Face::Hidden,
                menu: &[],
                reads: &[EXPOSURE_READ],
                unported: false,
            }),
        ],
    },
    // The slider reached for most, first under the one-click fit.
    Row::soft_slider(CONTRAST, 0.1, 5.0),
    picked(WHITE, WHITE, (1.0, 10.0)),
    picked(BLACK, BLACK, (-20.0, -1.0)),
    // darktable's warning quads, shown while the curve has lost its S shape.
    warned(HIGHLIGHT_ROLL_OFF, HIGHLIGHT_ROLL_OFF),
    warned(SHADOW_ROLL_OFF, SHADOW_ROLL_OFF),
    // darktable's look section whole: a grade after the curve, Exposure the first place to
    // brighten, then the colour it keeps.
    Row::Group(Group {
        id: "agx_look",
        kind: GroupKind::Collapsible,
        rows: &[
            Row::soft_slider("agx_gain", 0.0, 2.0),
            Row::soft_slider("agx_shadow_lift", -0.5, 0.5),
            Row::soft_slider("agx_brightness", 0.0, 2.0),
            Row::soft_slider("agx_saturation", 0.0, 200.0),
            Row::slider("agx_keep_hues"),
        ],
        ..Group::NONE
    }),
    // The curve's own parameters, most-used first.
    Row::Group(Group {
        id: "agx_curve",
        kind: GroupKind::Collapsible,
        rows: &[
            // The subject's track spans the input range, here its default (`DynamicRange::range`).
            picked(PIVOT, PIVOT, (-10.0, 6.5)),
            Row::Slider(Slider::new(OUTPUT).end(End::Picker(OUTPUT))),
            Row::slider(HIGHLIGHTS_START),
            Row::slider(SHADOWS_START),
            Row::soft_slider(OUTPUT_WHITE, 50.0, 100.0),
            Row::soft_slider(OUTPUT_BLACK, 0.0, 2.5),
            Row::Toggle {
                control: KEEP_S_SHAPE,
                end: &[],
            },
            // darktable hides the gamma while it keeps the pivot on the diagonal.
            Row::When {
                control: KEEP_S_SHAPE,
                is: &["false"],
                rows: &[Row::soft_slider(CURVE_GAMMA, 1.0, 5.0)],
            },
            // darktable sets only its soft maximum, 0.5; its soft minimum is its hard one.
            Row::soft_slider(SCALING, -50.0, 50.0),
        ],
        ..Group::NONE
    }),
];

/// What Match Exposure runs: darktable's read exposure.
const MATCH_EXPOSURE: &str = "agx_match_exposure";

/// Colours: Colour style first, then Colour adjustments, the rows below it while it is on,
/// and Base primaries last.
static COLOURS: [Row; 4] = [
    // darktable's Reset primaries menu: the primaries alone, never the curve or the look.
    Row::Preset {
        preset: COLOUR_STYLE,
        style: ChoiceStyle::List,
        end: &[],
    },
    // darktable's disable adjustments, drawn the other way round: the stored value is
    // darktable's, the row is on while it is off.
    Row::InvertedToggle {
        control: ADJUSTMENTS,
        end: &[],
    },
    Row::When {
        control: ADJUSTMENTS,
        is: &["false"],
        rows: &[
            Row::Group(Group {
                id: "agx_before_curve",
                kind: GroupKind::Plain,
                rows: &[
                    purity_row("agx_red_fade", Primary::Red, true),
                    rotation_row("agx_red_hue_shift", Primary::Red, false),
                    purity_row("agx_green_fade", Primary::Green, true),
                    rotation_row("agx_green_hue_shift", Primary::Green, false),
                    purity_row("agx_blue_fade", Primary::Blue, true),
                    rotation_row("agx_blue_hue_shift", Primary::Blue, false),
                ],
                ..Group::NONE
            }),
            Row::Group(Group {
                id: "agx_after_curve",
                kind: GroupKind::Plain,
                rows: &[
                    // darktable's button on Reverse all's line, insensitive while it is on.
                    Row::Toggle {
                        control: REVERSE_ALL,
                        end: &[End::Action(ActionEnd {
                            id: COPY_FROM_BEFORE,
                            face: Face::Text,
                            menu: &[],
                            reads: &[],
                            unported: false,
                        })],
                    },
                    Row::When {
                        control: REVERSE_ALL,
                        is: &["false"],
                        rows: &[
                            Row::slider("agx_restore_all"),
                            Row::slider("agx_hue_back_all"),
                            purity_row("agx_red_restore", Primary::Red, false),
                            rotation_row("agx_red_hue_back", Primary::Red, true),
                            purity_row("agx_green_restore", Primary::Green, false),
                            rotation_row("agx_green_hue_back", Primary::Green, true),
                            purity_row("agx_blue_restore", Primary::Blue, false),
                            rotation_row("agx_blue_hue_back", Primary::Blue, true),
                        ],
                    },
                ],
                ..Group::NONE
            }),
        ],
    },
    Row::Choice {
        control: BASE_PRIMARIES,
        style: ChoiceStyle::List,
        end: &[],
    },
];

const COPY_FROM_BEFORE: &str = "agx_copy_from_before";

/// Each method's tabs, AgX's two, then Sigmoid's two, Tones and Colours for both; the page
/// shows the chosen method's ([`DynamicRange`]'s `tabs`), the tab selected kept across a
/// switch of method.
static TABS: [Tab; 4] = [
    Tab {
        id: Some("agx_tones"),
        rows: &TONES,
    },
    Tab {
        id: Some("agx_colours"),
        rows: &COLOURS,
    },
    Tab {
        id: Some("sigmoid_tones"),
        rows: &sigmoid::TONES,
    },
    Tab {
        id: Some("sigmoid_colours"),
        rows: &sigmoid::COLOURS,
    },
];

/// AgX's tabs and Sigmoid's, of [`TABS`].
const AGX_TABS: std::ops::Range<usize> = 0..2;
const SIGMOID_TABS: std::ops::Range<usize> = 2..4;

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: DYNAMIC_RANGE,
        tabs: &TABS,
        // The Method row: its segments the methods, with no label, above the tabs
        // (decision 142).
        before: &[Row::Choice {
            control: METHOD,
            style: ChoiceStyle::Segmented,
            end: &[],
        }],
        after: &[],
        main_controls: &[
            METHOD,
            "agx_fit_to_photo",
            "agx_contrast",
            "sigmoid_contrast",
        ],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        // Match Exposure, darktable's read exposure, after Reset (decision 141).
        menus: &[MenuItem {
            place: Place::Options,
            section: Section::EDIT,
            order: 200,
            entry: MenuEntry::Action(MATCH_EXPOSURE),
        }],
        header: &[],
        toolbar: &[],
        cursors: &[],
        well: &[],
        shortcuts: &[],
        lives: crate::Lives::ToolsPanel,
    },
    version: 1,
    // Background only: the tone mapper's parameters are global (decision 33).
    layers: false,
    // Fit to photo's picker, read once over its default area (decision 143).
    auto_adjust: Some(AutoAdjust::Pick(&FIT_PICKER)),
    auto_adjust_excludes: &[],
    switched: false,
    always_on: false,
    reads_stage: false,
    controls: &CONTROLS,
    preset_rows: &[PresetRow {
        id: COLOUR_STYLE,
        options: &colour_style::OPTIONS,
        controls: &colour_style::WRITTEN,
        pickers: &[],
        follows: false,
        typed: &[],
        custom: false,
        listed: false,
        // Each option says what it gives.
        layout: PresetLayout {
            tips: true,
            ..PresetLayout::PLAIN
        },
    }],
    views: &[],
    pickers: &PICKERS,
    // darktable's `description()` in src/iop/agx.c at the reference release.
    facts: Some(Facts {
        purpose: Purpose::CorrectiveAndCreative,
        input: Line::LinearRgbSceneReferred,
        process: Line::NonLinearRgb,
        output: Line::LinearRgbDisplayReferred,
    }),
    // src/iop/agx.c's flags: `IOP_FLAGS_INCLUDE_IN_STYLES`, not `_UNSAFE_COPY`.
    copy_safe: true,
    in_styles: true,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    // Sigmoid's; AgX's binding is written by hand.
    mapping: &sigmoid::MAPPING,
    follows_actions: &[],
    show_as: &[],
    // The histogram of what each method's curve reads, behind its strip (decision 19).
    readouts: &[
        OperationReadout {
            id: INPUT_HISTOGRAM,
            operation: AGX,
        },
        OperationReadout {
            id: SIGMOID_INPUT_HISTOGRAM,
            operation: SIGMOID,
        },
    ],
};

/// Every parameter of `agx` and of `sigmoid`: the tool is darktable's and owns them all,
/// each with its control.
static OWNS: [Owned; 49] = owns();

const fn owns() -> [Owned; 49] {
    let mut owns = [Owned::new(AGX, PIVOT_PARAM); 49];
    let mut i = 0;
    while i < PARAMETERS.len() {
        owns[i] = Owned::new(AGX, PARAMETERS[i].param);
        i += 1;
    }
    owns[30] = Owned::new(AGX, BASE_PRIMARIES_PARAM);
    owns[31] = Owned::new(AGX, FLAGS[0].1);
    owns[32] = Owned::new(AGX, FLAGS[1].1);
    owns[33] = Owned::new(AGX, FLAGS[2].1);
    // owns[34] is the pivot's.
    let mut i = 0;
    while i < sigmoid::MAPPING.len() {
        owns[35 + i] = sigmoid::MAPPING[i].param;
        i += 1;
    }
    owns
}

impl ProcessingTool for DynamicRange {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    /// Colour style's option `option`: the primaries of darktable's Reset primaries item of
    /// its name (`agx_colour_style`).
    fn preset(&self, preset: &str, option: &str, _: &ImageContext) -> Option<Controls> {
        (preset == COLOUR_STYLE)
            .then(|| colour_style::writes(option))
            .flatten()
    }

    /// The pivot's range is the input range, black to white relative exposure, its track
    /// the same and its step darktable's for the range's width, as darktable's slider shows
    /// `curve_pivot_x` from 0 to 1 with the width as its factor and black as its offset
    /// (decision 30): 0.1 EV at the default 16.5 EV. Every other control's is the
    /// definition's.
    fn range(&self, control: &str, values: &Controls) -> Option<Range> {
        let range = DEFINITION.range(control)?;
        if control != PIVOT {
            return Some(range);
        }
        let (black, white) = (values.number(BLACK), values.number(WHITE));
        Some(Range {
            min: black,
            max: white,
            soft: (black, white),
            step: slider_step(0.0, 1.0, white - black),
        })
    }

    /// AgX's actions run only while AgX is the method: under another they would write
    /// AgX's values, which nothing shows. Copy from before can run only while the
    /// primaries after tone mapping are shown and act, darktable's
    /// `post_curve_primaries_available` (`agx.c:1744-1746`): neither Reverse all nor
    /// Disable adjustments on. Every control can change something.
    fn available(&self, id: &str, values: &Controls, _: &ImageContext) -> bool {
        let agx = chosen(Some(values.choice(METHOD))) == AGX;
        match id {
            COPY_FROM_BEFORE => agx && !values.flag(REVERSE_ALL) && !values.flag(ADJUSTMENTS),
            MATCH_EXPOSURE => agx,
            _ => true,
        }
    }

    /// Only the AgX method fits itself to the photo (decision 143): Fit to photo is AgX's,
    /// and the other methods' own fits come with those methods.
    fn auto_adjust_ready(
        &self,
        values: &Controls,
        _: &ImageContext,
        _: &[(&str, ControlValue)],
        _: &[(&str, Result<&ReadoutValue, NoReading>)],
    ) -> Result<(), Reason> {
        match chosen(Some(values.choice(METHOD))) {
            AGX => Ok(()),
            _ => Err(Reason(AUTO_ADJUST_METHOD)),
        }
    }

    /// The chosen method's operation alone: `agx` or `sigmoid`, the other left out.
    fn runs(&self, values: &ToolValues) -> Option<&'static [&'static str]> {
        let index = (0..)
            .zip(METHODS)
            .find(|(_, m)| *m == chosen(values.choice(METHOD)));
        index.map(|(at, _)| std::slice::from_ref(&METHODS[at]))
    }

    /// The method: a reset stays on the method chosen, as darktable's reset of sigmoid
    /// stays on sigmoid.
    fn reset_keeps(&self) -> &'static [&'static str] {
        &[METHOD]
    }

    /// The chosen method's tabs: AgX's Tones and Colours, or Sigmoid's.
    fn tabs(&self, values: &Controls) -> &'static [Tab] {
        match chosen(Some(values.choice(METHOD))) {
            SIGMOID => &TABS[SIGMOID_TABS],
            _ => &TABS[AGX_TABS],
        }
    }

    /// What the strip on Tones draws, darktable's show curve (`_agx_draw_curve`, `agx.c`):
    /// the curve the operation renders ([`Curve::new`], what [`Self::warning`] reads too)
    /// from the values shown, the subject, and where the straight part ends at each side
    /// ([`Curve::toe`] and [`Curve::shoulder`]'s transitions).
    fn curve_strip(&self, values: &Controls) -> Option<CurveStrip> {
        let settings = curve_settings(values);
        let curve = Curve::new(&settings);
        // A curve the operation refuses, as at Subject brightness 0 % with a high Curve
        // gamma, has marks that are no numbers: no strip then.
        let marks = [curve.gamma, curve.pivot_x, curve.pivot_y];
        let ends = [&curve.toe, &curve.shoulder].map(|s| [s.transition_x, s.transition_y]);
        if !marks
            .iter()
            .chain(ends.as_flattened())
            .all(|v| v.is_finite())
        {
            return None;
        }
        let end = |segment: &apertrust_color::agx_curve::Segment| StripEnd {
            at: [segment.transition_x, segment.transition_y],
            fallback: segment.fallback,
        };
        Some(CurveStrip {
            subject: [curve.pivot_x, curve.pivot_y],
            shadows: end(&curve.toe),
            highlights: end(&curve.shoulder),
            curve: Box::new(move |x| curve.eval(x)),
        })
    }

    /// The chosen method's readout, the histogram its strip draws: `agx`'s
    /// [`INPUT_HISTOGRAM`] or `sigmoid`'s [`SIGMOID_INPUT_HISTOGRAM`].
    fn drawn_readout(&self, values: &Controls) -> Option<&'static OperationReadout> {
        let operation = chosen(Some(values.choice(METHOD)));
        (DEFINITION.readouts.iter()).find(|readout| readout.operation == operation)
    }

    /// What the strip on Sigmoid's page draws ([`sigmoid::strip`]): the curve the operation
    /// renders from the values shown. None while the method is AgX, whose page has no such
    /// strip.
    fn grey_strip(&self, values: &Controls) -> Option<Box<dyn Fn(f32) -> f32>> {
        match chosen(Some(values.choice(METHOD))) {
            SIGMOID => Some(Box::new(sigmoid::strip(values))),
            _ => None,
        }
    }

    /// darktable's warning quads on Toe power and Shoulder power (`agx.c:1727-1735`):
    /// **`agx_shadow_roll_off`** while the toe, **`agx_highlight_roll_off`** while the
    /// shoulder, has lost its S shape and the power fallback takes over, darktable's
    /// `need_convex_toe` and `need_concave_shoulder` (`agx.c:903`, `:948`), from the curve
    /// the operation renders ([`Curve::new`]). Shown whatever darktable's preference to hide
    /// them says (decision 107).
    fn warning(&self, id: &str, values: &Controls, _: &ImageContext) -> bool {
        let curve = || Curve::new(&curve_settings(values));
        match id {
            SHADOW_ROLL_OFF => curve().toe.fallback,
            HIGHLIGHT_ROLL_OFF => curve().shoulder.fallback,
            _ => false,
        }
    }

    /// darktable's buttons on the values shown:
    ///
    /// - **`agx_match_exposure`,** darktable's read exposure,
    ///   `_adjust_relative_exposure_from_exposure_params` (`agx.c:1042-1052`), with `e`
    ///   Exposure's effective exposure, read, and `s` Fit margin over 100: black `(−8 + 0.5 e) · (1 + s)` held to −20 to −0.1 EV in
    ///   f32, and white `(4 + 0.8 e) · (1 + s)` held to 0.1 to 20 EV in f64, as darktable's
    ///   `0.8` is a double, then taken to f32. The pivot keeps its exposure, clamped into the
    ///   new range, as a pick keeps it (`keep_pivot`). Curve gamma is never written
    ///   (decision 63). With no effective exposure read, Exposure being off, `e` is 0, as
    ///   darktable's is with no exposure on;
    /// - **`agx_copy_from_before`,** `_set_post_curve_primaries_from_pre_callback`
    ///   (`agx.c:2123-2140`): both masters 100 %, each purity boost its primary's
    ///   attenuation and each reverse rotation its rotation, as shown, so each parameter is
    ///   darktable's to the bit: a boost and its attenuation, a reverse rotation and its
    ///   rotation, share a factor.
    fn action(
        &self,
        action: &str,
        values: &Controls,
        read: &PublishedValues,
        _: &ImageContext,
    ) -> Option<Controls> {
        let mut writes = Controls::new();
        match action {
            MATCH_EXPOSURE => {
                // Exposure off or not built publishes nothing: 0, as darktable's
                // `dt_dev_exposure_get_effective_exposure` gives with no exposure on.
                let e = read.get(&EXPOSURE_READ).unwrap_or(0.0);
                let scaling = 1.0 + values.number(SCALING) / 100.0;
                let black = ((-8.0 + 0.5 * e) * scaling).clamp(-20.0, -0.1);
                let white = ((4.0 + 0.8 * f64::from(e)) * f64::from(scaling))
                    .clamp(f64::from(0.1f32), 20.0) as f32;
                writes.set(BLACK, ControlValue::Number(black));
                writes.set(WHITE, ControlValue::Number(white));
                keep_pivot(&mut writes, values.number(PIVOT), black, white);
            }
            COPY_FROM_BEFORE => {
                for master in ["agx_restore_all", "agx_hue_back_all"] {
                    writes.set(master, ControlValue::Number(100.0));
                }
                for colour in ["red", "green", "blue"] {
                    let [restore, hue_back, fade, hue_shift] =
                        ["restore", "hue_back", "fade", "hue_shift"]
                            .map(|part| control_of(colour, part));
                    writes.set(restore, ControlValue::Number(values.number(fade)));
                    writes.set(hue_back, ControlValue::Number(values.number(hue_shift)));
                }
            }
            _ => return None,
        }
        Some(writes)
    }

    /// The chosen method's controls alone, the other's kept but binding nothing. Sigmoid's
    /// through its mapping table ([`sigmoid::MAPPING`]). AgX's: each number off its default
    /// sets its parameter, the value shown over its factor; the pivot sets `curve_pivot_x`
    /// while it or the range is off its default, from all three; each toggle and the base
    /// primaries set theirs. None, at the defaults, sets anything. Fit margin, which only
    /// the pickers read, sets nothing.
    fn bind(&self, values: &ToolValues, _image: &ImageContext, _base: &Base) -> Vec<Setting> {
        if chosen(values.choice(METHOD)) == SIGMOID {
            return mapping::bind(&DEFINITION, values);
        }
        let mut settings: Vec<Setting> = PARAMETERS
            .iter()
            .filter_map(|p| {
                let value = values.number(p.control)?;
                Some(Setting::new(AGX, p.param, Value::Float(p.param(value))))
            })
            .collect();
        if [PIVOT, BLACK, WHITE]
            .iter()
            .any(|id| values.number(id).is_some())
        {
            let defaults = DEFINITION.defaults();
            let of = |id| values.number(id).unwrap_or_else(|| defaults.number(id));
            let at = pivot_x(of(PIVOT), of(BLACK), of(WHITE));
            settings.push(Setting::new(AGX, PIVOT_PARAM, Value::Float(at)));
        }
        if let Some(base) = values.choice(BASE_PRIMARIES) {
            settings.push(Setting::new(AGX, BASE_PRIMARIES_PARAM, Value::Choice(base)));
        }
        for (control, param) in FLAGS {
            if let Some(on) = values.flag(control) {
                settings.push(Setting::new(AGX, param, Value::Bool(on)));
            }
        }
        settings
    }

    /// darktable's `color_picker_apply` (`agx.c:2657-2690`), on the area at the
    /// operation's input, working RGB, with `s` Fit margin over 100:
    ///
    /// - **`agx_black_point`** `log2(max(ε, m) / 0.18) · (1 + s)` of `m` the minimum's
    ///   smallest channel, held to −20 to −0.1 EV (`_apply_auto_black_exposure`);
    ///   **`agx_white_point`** the same of the maximum's largest, held to 0.1 to 20 EV
    ///   (`_apply_auto_white_exposure`); **`agx_fit_to_photo`** both
    ///   (`_apply_auto_tune_exposure`). The pivot keeps its exposure, clamped into the new
    ///   range, as `_update_pivot_x` keeps it; it is stored in EV, so it is written only
    ///   where the clamp moves it.
    /// - **`agx_subject_exposure`** at `log2(max(ε, Y) / 0.18)` of the mean's luminance
    ///   through the working profile, held within the range (`_apply_auto_pivot_x`);
    ///   **`agx_subject_brightness`** the
    ///   same, and Subject brightness the curve of the values before the pick gives at the
    ///   new pivot's place, raised to the curve's gamma (`_apply_auto_pivot_xy`): Curve y
    ///   gamma, or while Keep the pivot on the diagonal is on the gamma the curve computes,
    ///   which darktable's `gui_changed` keeps in `p->curve_gamma`. The curve's linear
    ///   output there, before the look, stays what it was; a grey of the area's luminance
    ///   keeps its brightness in the frame while Keep the pivot on the diagonal is off or
    ///   the look is at its defaults, since with it on the gamma moves with the pivot.
    ///
    /// Curve y gamma is never written, where darktable's writes the gamma it computes while
    /// Keep the pivot on the diagonal is on (`docs/tools/agx.md`, Deliberate differences;
    /// decision 63). Nothing is shown.
    fn pick(
        &self,
        picker: &str,
        reading: &Reading,
        values: &Controls,
        _image: &ImageContext,
        _settings: &[(&str, ControlValue)],
        _channel: Option<&str>,
        _last: Option<&Reading>,
        _keys: PickKeys,
    ) -> Option<Picked> {
        let (black, white, pivot) = (
            values.number(BLACK),
            values.number(WHITE),
            values.number(PIVOT),
        );
        let scaling = 1.0 + values.number(SCALING) / 100.0;
        let mut writes = Controls::new();
        match picker {
            BLACK | WHITE | FIT_TO_PHOTO => {
                let [r, g, b, _] = reading.input.min;
                let picked_black = (relative_ev(r.min(g).min(b)) * scaling).clamp(-20.0, -0.1);
                let [r, g, b, _] = reading.input.max;
                let picked_white = (relative_ev(r.max(g).max(b)) * scaling).clamp(0.1, 20.0);
                let (mut black, mut white) = (black, white);
                if picker != WHITE {
                    black = picked_black;
                    writes.set(BLACK, ControlValue::Number(black));
                }
                if picker != BLACK {
                    white = picked_white;
                    writes.set(WHITE, ControlValue::Number(white));
                }
                keep_pivot(&mut writes, pivot, black, white);
            }
            PIVOT | OUTPUT => {
                let [r, g, b, _] = reading.input.mean;
                let luminance = WorkingProfile::linear_rec2020().rgb_to_xyz_d50[1];
                let y = luminance[0] * r + luminance[1] * g + luminance[2] * b;
                let picked = relative_ev(y).clamp(black, white);
                writes.set(PIVOT, ControlValue::Number(picked));
                if picker == OUTPUT {
                    // darktable raises to `p->curve_gamma`, which its `gui_changed` keeps at
                    // the gamma the curve computes while Keep the pivot on the diagonal is
                    // on; Curve y gamma here keeps its value, so the curve's own is taken.
                    let curve = Curve::new(&curve_settings(values));
                    let at = curve.eval(pivot_x(picked, black, white));
                    let output = at.powf(curve.gamma);
                    writes.set(OUTPUT, ControlValue::Number(output * 100.0));
                }
            }
            _ => return None,
        }
        Some(Picked {
            writes,
            shown: Shown::default(),
        })
    }
}

/// The pivot at `pivot` EV kept at its exposure within the new range `black` to `white`,
/// darktable's `_update_pivot_x`, which keeps the pivot's exposure clamped into the range:
/// the pivot is stored in EV, so it is written into `writes` only where the clamp moves it.
fn keep_pivot(writes: &mut Controls, pivot: f32, black: f32, white: f32) {
    let kept = pivot.clamp(black, white);
    if kept != pivot {
        writes.set(PIVOT, ControlValue::Number(kept));
    }
}

/// The control of `colour`'s primary `part`: `agx_red_fade`, `agx_blue_hue_back`.
fn control_of(colour: &str, part: &str) -> &'static str {
    let id = format!("agx_{colour}_{part}");
    let found = CONTROLS.iter().find(|control| control.id == id);
    found.expect("a primary's control").id
}

/// darktable's exposure of `v` relative to mid-grey, floored at its `_epsilon` first:
/// `log2(max(ε, v) / 0.18)` (`agx.c:1110`, `:1126`, `:1178`).
fn relative_ev(v: f32) -> f32 {
    (EPSILON.max(v) / 0.18).log2()
}

/// What AgX's curve is made from for `values`, every control: the parameters the binding
/// writes, the pivot's place in the range and the percentages over 100, as `bind` maps
/// them, so the curve is the one the operation renders.
fn curve_settings(values: &Controls) -> CurveSettings {
    let param = |control: &str| {
        let p = PARAMETERS.iter().find(|p| p.control == control);
        p.expect("a number control of the curve")
            .param(values.number(control))
    };
    let (black, white) = (values.number(BLACK), values.number(WHITE));
    CurveSettings {
        range_black_relative_ev: black,
        range_white_relative_ev: white,
        curve_pivot_x: pivot_x(values.number(PIVOT), black, white),
        curve_pivot_y_linear_output: param(OUTPUT),
        curve_contrast_around_pivot: param(CONTRAST),
        curve_linear_ratio_below_pivot: param(SHADOWS_START),
        curve_linear_ratio_above_pivot: param(HIGHLIGHTS_START),
        curve_toe_power: param(SHADOW_ROLL_OFF),
        curve_shoulder_power: param(HIGHLIGHT_ROLL_OFF),
        curve_gamma: param(CURVE_GAMMA),
        auto_gamma: values.flag(KEEP_S_SHAPE),
        curve_target_display_black_ratio: param(OUTPUT_BLACK),
        curve_target_display_white_ratio: param(OUTPUT_WHITE),
    }
}

#[cfg(test)]
mod tests;
