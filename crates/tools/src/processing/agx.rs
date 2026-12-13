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

//! AgX (`docs/tools/agx.md`): darktable's AgX as the user edits with it, in the
//! first pass (decision 2), the tone mapper of the Adjust tab, on a page of Apertrust's
//! own (decision 141) in two tabs.
//!
//! - **Tones:** Fit to photo (a line with its picker), White point and Black point with
//!   their pickers, Contrast, and the Highlight and Shadow roll-offs; then the closed
//!   groups Look (gain, shadow lift, brightness) and Curve (the subject's exposure and
//!   brightness with their pickers, where the straight parts start, the output's white
//!   and black, Keep S-shape, Curve gamma and Fit margin).
//! - **Colours:** Saturation and Keep hues; then the closed group Per colour: Colour
//!   adjustments, drawn the other way round from darktable's disable adjustments, and
//!   while it is on Reset primaries, Before the curve (each primary's fade and hue shift),
//!   After the curve (Reverse all with Copy from before at its end, and while Reverse all
//!   is off the restores and hue backs), and last Base primaries.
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
//! change, as `_update_pivot_x` stores it. A control's id is its English label's; the
//! binding maps it to the parameter's name, [`PARAMETERS`] and [`FLAGS`] holding both.
//!
//! It drives `agx`, which every photo runs, so each control starts at the operation's
//! default (rule 4 of `docs/tools/README.md`), darktable's scene-referred defaults, and
//! the binding sets a parameter only while its control is off it, the subject's while it
//! or the range is. Fit margin, which only the pickers and Match Exposure read, is stored
//! and binds nothing. The base primaries' export profile is not ported: it is drawn
//! disabled and refused.
//!
//! The five pickers pick as darktable's `color_picker_apply` does ([`Agx::pick`]): the
//! quads on White point and Black point, Fit to photo setting both, and the quads on
//! Subject exposure and Subject brightness. Match Exposure, an item of the tool's ⋯ with
//! no button, sets the range from Exposure's published effective exposure; Reset primaries
//! opens a menu of darktable's three primaries to start from, Blender-like, Smooth and
//! Unmodified, each one change; Copy from before copies the primaries before the curve to
//! after it ([`Agx::action`]), unavailable while Reverse all is on or Colour adjustments
//! is off ([`Agx::available`]). darktable's presets wait for the presets menu's built-in
//! presets (decision 106).

#![allow(
    clippy::excessive_precision,
    reason = "defaults are copied digit for digit from darktable"
)]

use apertrust_color::WorkingProfile;
use apertrust_color::agx_curve::{Curve, CurveSettings, EPSILON};
use apertrust_plugin::{ImageContext, Value};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    ActionEnd, ButtonIcon, ChoiceStyle, Control, ControlKind, End, Face, Group, GroupKind,
    LineStart, MenuEntry, MenuItem, Picker, PickerKind, Place, ProcessingDefinition, Published,
    Range, Reset, Row, Section, Slider, Space, Tab, ToolDefinition, Unit, slider_step,
};
use crate::pick::{PickKeys, Picked, Reading, Shown};
use crate::{
    Base, ControlValue, Controls, Owned, ProcessingTool, PublishedValues, Setting, ToolValues,
};

pub struct Agx;

/// The operation it drives.
const AGX: &str = "agx";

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
pub const WHITE: &str = "white_point";
pub const BLACK: &str = "black_point";
pub const WHITE_PARAM: &str = "range_white_relative_ev";
pub const BLACK_PARAM: &str = "range_black_relative_ev";

/// Subject exposure, darktable's pivot relative exposure, stored in EV around mid-grey, as
/// darktable's slider shows `curve_pivot_x`, its parameter ([`pivot_x`]).
pub const PIVOT: &str = "subject_exposure";
pub const PIVOT_PARAM: &str = "curve_pivot_x";

/// Fit margin, darktable's dynamic range scaling: the margin its pickers and Match Exposure
/// add to the range they compute, stored in the edit as darktable stores it. No render
/// reads it, so the operation has no parameter for it and the binding sets none. Moving it
/// writes nothing into the range, where darktable's `gui_changed` rescales it
/// (`docs/tools/agx.md`, Deliberate differences).
pub const SCALING: &str = "fit_margin";

/// The base primaries, by the operation's choices, darktable's order; the export
/// profile is not ported.
pub const BASE_PRIMARIES: &str = "base_primaries";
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
const KEEP_S_SHAPE: &str = "keep_s_shape";
const ADJUSTMENTS: &str = "colour_adjustments";
const REVERSE_ALL: &str = "reverse_all";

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
    /// The parameter for a value the control shows: darktable's `value / factor`, in f32.
    pub fn param(&self, shown: f32) -> f32 {
        shown / self.factor
    }

    /// What the control shows for a parameter: darktable's `parameter × factor`.
    pub fn shown(&self, param: f32) -> f32 {
        param * self.factor
    }
}

const fn shown_as(control: &'static str, param: &'static str, factor: f32) -> Parameter {
    Parameter {
        control,
        param,
        factor,
    }
}

/// Every number control's parameter but the pivot's, in the page's order.
pub static PARAMETERS: [Parameter; 30] = [
    shown_as(WHITE, WHITE_PARAM, 1.0),
    shown_as(BLACK, BLACK_PARAM, 1.0),
    shown_as(CONTRAST, "curve_contrast_around_pivot", 1.0),
    shown_as(HIGHLIGHT_ROLL_OFF, "curve_shoulder_power", 1.0),
    shown_as(SHADOW_ROLL_OFF, "curve_toe_power", 1.0),
    shown_as("gain", "look_slope", 1.0),
    shown_as("shadow_lift", "look_lift", 1.0),
    shown_as("brightness", "look_brightness", 1.0),
    shown_as(OUTPUT, "curve_pivot_y_linear_output", 100.0),
    shown_as(HIGHLIGHTS_START, "curve_linear_ratio_above_pivot", 100.0),
    shown_as(SHADOWS_START, "curve_linear_ratio_below_pivot", 100.0),
    shown_as(OUTPUT_WHITE, "curve_target_display_white_ratio", 100.0),
    shown_as(OUTPUT_BLACK, "curve_target_display_black_ratio", 100.0),
    shown_as(CURVE_GAMMA, "curve_gamma", 1.0),
    shown_as("saturation", "look_saturation", 100.0),
    shown_as("keep_hues", "look_original_hue_mix_ratio", 100.0),
    shown_as("red_fade", "red_inset", 100.0),
    shown_as("red_hue_shift", "red_rotation", RAD_2_DEG),
    shown_as("green_fade", "green_inset", 100.0),
    shown_as("green_hue_shift", "green_rotation", RAD_2_DEG),
    shown_as("blue_fade", "blue_inset", 100.0),
    shown_as("blue_hue_shift", "blue_rotation", RAD_2_DEG),
    shown_as("restore_all", "master_outset_ratio", 100.0),
    shown_as("hue_back_all", "master_unrotation_ratio", 100.0),
    shown_as("red_restore", "red_outset", 100.0),
    shown_as("red_hue_back", "red_unrotation", RAD_2_DEG),
    shown_as("green_restore", "green_outset", 100.0),
    shown_as("green_hue_back", "green_unrotation", RAD_2_DEG),
    shown_as("blue_restore", "blue_outset", 100.0),
    shown_as("blue_hue_back", "blue_unrotation", RAD_2_DEG),
];

const CONTRAST: &str = "contrast";
const HIGHLIGHT_ROLL_OFF: &str = "highlight_roll_off";
const SHADOW_ROLL_OFF: &str = "shadow_roll_off";
/// Subject brightness, darktable's pivot target output, which the `subject_brightness`
/// picker writes with the subject.
const OUTPUT: &str = "subject_brightness";
const HIGHLIGHTS_START: &str = "highlights_start";
const SHADOWS_START: &str = "shadows_start";
const OUTPUT_WHITE: &str = "output_white";
const OUTPUT_BLACK: &str = "output_black";
const CURVE_GAMMA: &str = "curve_gamma";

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

/// Primaries to start from, as darktable's parameters: the base primaries by their option,
/// each primary's attenuation and rotation before tone mapping, the two masters, and each
/// purity boost and reverse rotation after it.
struct Primaries {
    base: &'static str,
    insets: [f32; 3],
    rotations: [f32; 3],
    master_outset: f32,
    master_unrotation: f32,
    outsets: [f32; 3],
    unrotations: [f32; 3],
}

/// What Match Exposure reads: Exposure's effective exposure (decision 107).
const EXPOSURE_READ: Published = Published {
    tool: "exposure",
    id: "effective_exposure",
};

/// Reset primaries' menu, in darktable's order (`agx.c:2100-2121`).
const RESET_PRIMARIES: [&str; 3] = [
    "primaries_blender_like",
    "primaries_smooth",
    "primaries_unmodified",
];

/// darktable's `deg2radf`, in f32 as it computes it: `deg · π / 180`.
fn deg2radf(deg: f32) -> f32 {
    deg * std::f32::consts::PI / 180.0
}

/// The primaries the menu item `id` starts from, darktable's `_set_blenderlike_primaries`,
/// `_set_smooth_primaries` and `_set_unmodified_primaries` (`agx.c:317-397`).
fn primaries(id: &str) -> Option<Primaries> {
    match id {
        // Blender's AgX: the scene-referred defaults, the reverse rotations not applied.
        "primaries_blender_like" => Some(Primaries {
            base: "rec2020",
            insets: INSETS,
            rotations: ROTATIONS,
            master_outset: 1.0,
            master_unrotation: 0.0,
            outsets: OUTSETS,
            unrotations: ROTATIONS,
        }),
        // Sigmoid's smooth primaries over the working profile, the purity not restored.
        "primaries_smooth" => {
            let rotations = [deg2radf(2.0), deg2radf(-1.0), deg2radf(-3.0)];
            let insets = [0.1, 0.1, 0.15];
            Some(Primaries {
                base: "working_profile",
                insets,
                rotations,
                master_outset: 0.0,
                master_unrotation: 1.0,
                outsets: insets,
                unrotations: rotations,
            })
        }
        "primaries_unmodified" => Some(Primaries {
            base: "rec2020",
            insets: [0.0; 3],
            rotations: [0.0; 3],
            master_outset: 1.0,
            master_unrotation: 1.0,
            outsets: [0.0; 3],
            unrotations: [0.0; 3],
        }),
        _ => None,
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

/// darktable's hard ranges are the controls', in the units its sliders show; its soft
/// ranges are the rows' (`Slider::soft`). Every default is the operation's, darktable's
/// scene-referred default (`reload_defaults`).
static CONTROLS: [Control; 36] = [
    number(WHITE, (0.1, 20.0), 1.0, 0.1, 6.5, Some(Unit::Ev)),
    number(BLACK, (-20.0, -0.1), 1.0, 0.1, -10.0, Some(Unit::Ev)),
    number(CONTRAST, (0.1, 10.0), 1.0, 0.05, 3.0, None),
    number(HIGHLIGHT_ROLL_OFF, (0.0, 10.0), 1.0, 0.05, 3.3, None),
    number(SHADOW_ROLL_OFF, (0.0, 10.0), 1.0, 0.05, 1.5, None),
    number("gain", (0.0, 10.0), 1.0, 0.01, 1.0, None),
    number("shadow_lift", (-1.0, 1.0), 1.0, 0.005, 0.0, None),
    number("brightness", (0.0, 100.0), 1.0, 0.01, 1.0, None),
    // Every subject any range gives: its range for the tool's values is the input range,
    // black to white, as darktable's slider has it (`Agx::range`).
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
    // Read by the pickers alone, so it binds no parameter (`Agx::bind`).
    number(SCALING, (-0.5, 2.0), 100.0, 0.5, 0.1, Some(Unit::Percent)),
    number(
        "saturation",
        (0.0, 10.0),
        100.0,
        1.0,
        1.0,
        Some(Unit::Percent),
    ),
    percent("keep_hues", 0.6),
    Control::flag(ADJUSTMENTS, false),
    purity("red_fade", INSETS[0]),
    rotation("red_hue_shift", ROTATIONS[0]),
    purity("green_fade", INSETS[1]),
    rotation("green_hue_shift", ROTATIONS[1]),
    purity("blue_fade", INSETS[2]),
    rotation("blue_hue_shift", ROTATIONS[2]),
    Control::flag(REVERSE_ALL, false),
    number(
        "restore_all",
        (0.0, 2.0),
        100.0,
        1.0,
        1.0,
        Some(Unit::Percent),
    ),
    number(
        "hue_back_all",
        (0.0, 2.0),
        100.0,
        1.0,
        0.0,
        Some(Unit::Percent),
    ),
    purity("red_restore", OUTSETS[0]),
    rotation("red_hue_back", ROTATIONS[0]),
    purity("green_restore", OUTSETS[1]),
    rotation("green_hue_back", ROTATIONS[1]),
    purity("blue_restore", OUTSETS[2]),
    rotation("blue_hue_back", ROTATIONS[2]),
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
/// keeps the curve's linear output there ([`Agx::pick`]). Each takes its control's id,
/// Fit to photo's its own.
static PICKERS: [Picker; 5] = [
    picker(WHITE, &[WHITE, PIVOT]),
    picker(BLACK, &[BLACK, PIVOT]),
    picker(FIT_TO_PHOTO, &[WHITE, BLACK, PIVOT]),
    picker(PIVOT, &[PIVOT]),
    picker(OUTPUT, &[PIVOT, OUTPUT]),
];

/// Fit to photo, darktable's auto tune levels: its line's id and its picker's.
const FIT_TO_PHOTO: &str = "fit_to_photo";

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
    }
}

/// A colour's fade or restore, unfilled, as darktable's `set_feedback(0)` draws it.
const fn purity_row(control: &'static str) -> Row {
    Row::Slider(Slider::new(control).no_fill())
}

/// A colour's hue shift or hue back, unfilled, with one decimal.
const fn rotation_row(control: &'static str) -> Row {
    Row::Slider(Slider::new(control).decimals(1).no_fill())
}

/// Tones: Fit to photo's line, White point and Black point, the curve's contrast and
/// roll-offs, then Look and Curve, closed at first, the curve's rows most-used first. The
/// read-only strip comes over them with a later step (`docs/tools/agx.md`, Steps).
static TONES: [Row; 8] = [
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
    picked(WHITE, WHITE, (1.0, 10.0)),
    picked(BLACK, BLACK, (-20.0, -1.0)),
    Row::soft_slider(CONTRAST, 0.1, 5.0),
    // darktable's warning quads, shown while the curve has lost its S shape.
    warned(HIGHLIGHT_ROLL_OFF, HIGHLIGHT_ROLL_OFF),
    warned(SHADOW_ROLL_OFF, SHADOW_ROLL_OFF),
    // A grade after the curve; Exposure is the first place to brighten.
    Row::Group(Group {
        id: "look",
        kind: GroupKind::Collapsible,
        rows: &[
            Row::soft_slider("gain", 0.0, 2.0),
            Row::soft_slider("shadow_lift", -0.5, 0.5),
            Row::soft_slider("brightness", 0.0, 2.0),
        ],
    }),
    // The curve's own parameters, most-used first.
    Row::Group(Group {
        id: "curve",
        kind: GroupKind::Collapsible,
        rows: &[
            // The subject's track spans the input range, here its default (`Agx::range`).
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
    }),
];

/// What Match Exposure runs: darktable's read exposure.
const MATCH_EXPOSURE: &str = "match_exposure";

/// Colours: Saturation and Keep hues, then Per colour, closed at first, holding Colour
/// adjustments, the rows below it while it is on, and Base primaries last.
static COLOURS: [Row; 3] = [
    Row::soft_slider("saturation", 0.0, 200.0),
    Row::slider("keep_hues"),
    Row::Group(Group {
        id: "per_colour",
        kind: GroupKind::Collapsible,
        rows: &[
            // darktable's disable adjustments, drawn the other way round: the stored value
            // is darktable's, the row is on while it is off.
            Row::InvertedToggle {
                control: ADJUSTMENTS,
                end: &[],
            },
            Row::When {
                control: ADJUSTMENTS,
                is: &["false"],
                rows: &[
                    // darktable's labelled line with its menu of three primaries to start
                    // from: Blender-like, Smooth and Unmodified. Colour style replaces it.
                    Row::Line {
                        start: LineStart::Label("reset_primaries"),
                        readouts: &[],
                        end: &[End::Action(ActionEnd {
                            id: "reset_primaries",
                            face: Face::Icon(ButtonIcon::PrimariesMenu),
                            menu: &RESET_PRIMARIES,
                            reads: &[],
                            unported: false,
                        })],
                    },
                    Row::Group(Group {
                        id: "before_curve",
                        kind: GroupKind::Plain,
                        rows: &[
                            purity_row("red_fade"),
                            rotation_row("red_hue_shift"),
                            purity_row("green_fade"),
                            rotation_row("green_hue_shift"),
                            purity_row("blue_fade"),
                            rotation_row("blue_hue_shift"),
                        ],
                    }),
                    Row::Group(Group {
                        id: "after_curve",
                        kind: GroupKind::Plain,
                        rows: &[
                            // darktable's button on Reverse all's line, insensitive while it
                            // is on.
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
                                    Row::slider("restore_all"),
                                    Row::slider("hue_back_all"),
                                    purity_row("red_restore"),
                                    rotation_row("red_hue_back"),
                                    purity_row("green_restore"),
                                    rotation_row("green_hue_back"),
                                    purity_row("blue_restore"),
                                    rotation_row("blue_hue_back"),
                                ],
                            },
                        ],
                    }),
                ],
            },
            Row::Choice {
                control: BASE_PRIMARIES,
                style: ChoiceStyle::List,
                end: &[],
            },
        ],
    }),
];

const COPY_FROM_BEFORE: &str = "copy_from_before";

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: AGX,
        tabs: &[
            Tab {
                id: Some("tones"),
                rows: &TONES,
            },
            Tab {
                id: Some("colours"),
                rows: &COLOURS,
            },
        ],
        before: &[],
        after: &[],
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
        toolbar: &[],
        cursors: &[],
        shortcuts: &[],
        lives: crate::Lives::ToolsPanel,
    },
    version: 1,
    // Background only: the tone mapper's parameters are global (decision 33).
    layers: false,
    auto: false,
    switched: false,
    always_on: false,
    reads_stage: false,
    controls: &CONTROLS,
    preset_rows: &[],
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
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
};

/// Every parameter of `agx`: the tool is darktable's and owns them all, each with its
/// control.
static OWNS: [Owned; 35] = owns();

const fn owns() -> [Owned; 35] {
    let mut owns = [Owned::new(AGX, PIVOT_PARAM); 35];
    let mut i = 0;
    while i < PARAMETERS.len() {
        owns[i] = Owned::new(AGX, PARAMETERS[i].param);
        i += 1;
    }
    owns[30] = Owned::new(AGX, BASE_PRIMARIES);
    owns[31] = Owned::new(AGX, FLAGS[0].1);
    owns[32] = Owned::new(AGX, FLAGS[1].1);
    owns[33] = Owned::new(AGX, FLAGS[2].1);
    // owns[34] is the pivot's.
    owns
}

impl ProcessingTool for Agx {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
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

    /// Copy from before can run only while the primaries after tone mapping are shown and
    /// act, darktable's `post_curve_primaries_available` (`agx.c:1744-1746`): neither
    /// Reverse all nor Disable adjustments on. Every control can change something.
    fn available(&self, id: &str, values: &Controls, _: &ImageContext) -> bool {
        match id {
            COPY_FROM_BEFORE => !values.flag(REVERSE_ALL) && !values.flag(ADJUSTMENTS),
            _ => true,
        }
    }

    /// darktable's warning quads on Toe power and Shoulder power (`agx.c:1727-1735`):
    /// **`toe`** while the toe, **`shoulder`** while the shoulder, has lost its S shape and
    /// the power fallback takes over, darktable's `need_convex_toe` and
    /// `need_concave_shoulder` (`agx.c:903`, `:948`), from the curve the operation renders
    /// ([`Curve::new`]). Shown whatever darktable's preference to hide them says (decision
    /// 107).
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
    /// - **`match_exposure`,** darktable's read exposure,
    ///   `_adjust_relative_exposure_from_exposure_params` (`agx.c:1042-1052`), with `e`
    ///   Exposure's effective exposure, read, and `s` Fit margin over 100: black `(−8 + 0.5 e) · (1 + s)` held to −20 to −0.1 EV in
    ///   f32, and white `(4 + 0.8 e) · (1 + s)` held to 0.1 to 20 EV in f64, as darktable's
    ///   `0.8` is a double, then taken to f32. The pivot keeps its exposure, clamped into the
    ///   new range, as a pick keeps it (`keep_pivot`). Curve gamma is never written
    ///   (decision 63). With no effective exposure read, it writes nothing;
    /// - **Reset primaries' menu,** `primaries_blender_like`, `primaries_smooth` and
    ///   `primaries_unmodified` (`primaries`): adjustments on, Reverse all off, the base
    ///   primaries, and every primaries control as darktable sets it, in the units shown,
    ///   each binding to darktable's parameter to the bit where a value of the control
    ///   reaches it, else one f32 step from it (`shown_for`);
    /// - **`set_from_above`,** `_set_post_curve_primaries_from_pre_callback`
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
                let Some(e) = read.get(&EXPOSURE_READ) else {
                    return Some(writes);
                };
                let scaling = 1.0 + values.number(SCALING) / 100.0;
                let black = ((-8.0 + 0.5 * e) * scaling).clamp(-20.0, -0.1);
                let white = ((4.0 + 0.8 * f64::from(e)) * f64::from(scaling))
                    .clamp(f64::from(0.1f32), 20.0) as f32;
                writes.set(BLACK, ControlValue::Number(black));
                writes.set(WHITE, ControlValue::Number(white));
                keep_pivot(&mut writes, values.number(PIVOT), black, white);
            }
            COPY_FROM_BEFORE => {
                for master in ["restore_all", "hue_back_all"] {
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
            id => {
                let primaries = primaries(id)?;
                let base = PRIMARIES
                    .iter()
                    .position(|option| *option == primaries.base)?;
                writes.set(BASE_PRIMARIES, ControlValue::Choice(base as u32));
                for flag in [ADJUSTMENTS, REVERSE_ALL] {
                    writes.set(flag, ControlValue::Bool(false));
                }
                let mut number = |id: &'static str, param: f32| {
                    let factor = PARAMETERS.iter().find(|p| p.control == id)?.factor;
                    writes.set(id, ControlValue::Number(shown_for(param, factor)));
                    Some(())
                };
                number("restore_all", primaries.master_outset)?;
                number("hue_back_all", primaries.master_unrotation)?;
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
            }
        }
        Some(writes)
    }

    /// Each number off its default sets its parameter, the value shown over its factor;
    /// the pivot sets `curve_pivot_x` while it or the range is off its default, from all
    /// three; each toggle and the base primaries set theirs. None, at the defaults, sets
    /// anything. Fit margin, which only the pickers read, sets nothing.
    fn bind(&self, values: &ToolValues, _image: &ImageContext, _base: &Base) -> Vec<Setting> {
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
            settings.push(Setting::new(AGX, BASE_PRIMARIES, Value::Choice(base)));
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
    /// - **`black_point`** `log2(max(ε, m) / 0.18) · (1 + s)` of `m` the minimum's
    ///   smallest channel, held to −20 to −0.1 EV (`_apply_auto_black_exposure`);
    ///   **`white_point`** the same of the maximum's largest, held to 0.1 to 20 EV
    ///   (`_apply_auto_white_exposure`); **`fit_to_photo`** both
    ///   (`_apply_auto_tune_exposure`). The pivot keeps its exposure, clamped into the new
    ///   range, as `_update_pivot_x` keeps it; it is stored in EV, so it is written only
    ///   where the clamp moves it.
    /// - **`subject_exposure`** at `log2(max(ε, Y) / 0.18)` of the mean's luminance
    ///   through the working profile, held within the range (`_apply_auto_pivot_x`);
    ///   **`subject_brightness`** the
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

/// The control of `colour`'s primary `part`: `red_inset`, `blue_unrotation`.
fn control_of(colour: &str, part: &str) -> &'static str {
    let id = format!("{colour}_{part}");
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
