// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2009-2026  darktable developers (ported from src/iop/temperature.c)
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

//! White Balance (`docs/tools/white-balance.md`): darktable's white balance module
//! as its page has it, over the raw-stage `temperature` operation (decision 27), on one
//! untitled tab:
//!
//! - **Light,** a preset row, darktable's Settings, renamed: as shot, from image area, user
//!   modified and camera reference, named here by darktable's words, which the page shows
//!   as As shot, Pick an area…, Custom and Calibration reference; darktable's master's at
//!   the commit decision 27 names, each writing the
//!   coefficients and where they came from, `light`, as darktable's
//!   `_preset_tune_callback` does, as shot and user modified the late correction too, on
//!   where the photo's defaults have it: a deliberate difference from master's
//!   `_update_preset`, which turns it on only coming from camera reference and otherwise
//!   keeps it (`docs/ports/temperature.md`, Deliberate differences). From image area
//!   turns the picker on, never applied; user
//!   modified writes back darktable's memory of the coefficients last set, `mod_coeff`,
//!   which the session keeps for the open photo ([`ProcessingTool::remember`] and
//!   [`ProcessingTool::recall`]). Its label is the mode, as master's `gui_update` names
//!   it: as shot and camera reference their own, any other user modified, or from image
//!   area while `light` holds it after a pick. The picker's button ◎ ends its row, and Pick
//!   an area… stays in the list; the list runs As shot, Pick an area…, the camera's
//!   presets, Custom, a separator, Calibration reference.
//! - **The camera's presets,** darktable's, listed after Light's As shot and Pick an area…
//!   under a heading with the camera's maker and model (`camera_presets`): each writes the four
//!   coefficients at its untuned entry and `light` as its id, as `_preset_tune_callback`
//!   does at a tuning of 0. There is no Finetune: coefficients that are a preset's at
//!   another tuning read as user modified.
//! - **The picker,** `spot`, darktable's "from image area": an area of the mosaic at the
//!   operation's input, its pick setting the coefficients that make the area neutral and
//!   `light` from image area ([`ProcessingTool::pick`]). Where darktable redraws the tool, as the
//!   photo opens and after Undo, Redo or a move through history, from image area becomes
//!   user modified, whatever the coefficients, as master's `gui_update` labels it
//!   ([`ProcessingTool::redrawn`]).
//!   Its cursor, `spot` on K, picks with it from a click or a drag on the photo
//!   (decision 104).
//! - **Its auto adjust,** from the wand in its header (decisions 143 and 156): the compute
//!   `light_from_photo` over `temperature`'s readout `chroma_grid`, the light the
//!   estimator finds along the daylight locus ([`light_estimate`]) written as its
//!   Temperature and Tint sliders write it, Light following as Custom; not ready where the
//!   reading holds no grey or cannot come as the mosaic is too large for the graphics card,
//!   without a colour matrix and on a monochrome raw ([`ProcessingTool::auto_adjust_ready`]). It excludes Colour Calibration's, which sets
//!   the light too, and in the handed-over state, where the compute is unavailable, it
//!   hands the light back with its own writes: Colour Calibration's Light set to From
//!   White Balance through that tool's own control. The picker is not read.
//! - **Temperature and Tint,** under Light, with no label of their own: darktable's model of
//!   the coefficients through the camera's colour matrix
//!   (`apertrust_color::white_balance`), a lossless view of the three with two
//!   coordinates, editing either writing them normalised to green 1. The page shows
//!   darktable's tint ratio as `−100·ln(tint)`, 0 neutral and a plus towards magenta:
//!   nothing is stored under it. Their tracks are painted with the effect, Temperature's
//!   blue to amber and Tint's green to magenta, and their tooltips end with the photo's
//!   as-shot value.
//! - **Raw multipliers,** darktable's channel coefficients, a collapsible group, closed
//!   at first: Red, Green and Blue, then Prepare for Colour Calibration, the toggle of
//!   `prepare_for_colour_calibration` (darktable's "prepare data for color calibration",
//!   `late_correction`), disabled while Light is Calibration reference, which needs no
//!   preparation (decision 27).
//!
//! Each coefficient is its parameter as it is, and `light` is shown by Light alone. The
//! fourth coefficient, `emerald`, a four-colour sensor's Emerald, which
//! darktable shows on such a sensor alone, is a control not ported, in no row: Light
//! writes it with the other three, as darktable's `_temp_params_from_array` writes all
//! four. The defaults are the operation's for the photo: the as-shot coefficients, as
//! shot, with the late correction where the camera has a colour matrix. Moving a
//! coefficient, temperature or tint writes `light` user modified, as darktable's
//! `gui_changed` and `_temp_tint_callback` do, keeping the late correction, and setting
//! `light` to as shot or camera reference writes the coefficients Light's option
//! writes, as `_preset_tune_callback` does ([`ProcessingTool::follow`]). There is no
//! button bar (decision 27, `docs/tools/white-balance.md`).

mod camera_presets;

use std::cell::RefCell;

use apertrust_color::Mat3;
use apertrust_color::light_estimate::{self, Counts, LightEstimate};
use apertrust_color::white_balance::{
    COEFFICIENT_MAX, COEFFICIENT_SLIDER, Matrices, TEMPERATURE_RANGE,
};
use apertrust_plugin::{Camera, CatSource, Grid, ImageContext, ReadoutValue, Value};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    ActionEnd, AutoAdjust, ChoiceStyle, Control, ControlKind, Coordinate, CursorDef, CursorDoes,
    CursorGroup, Curve, End, Excluded, Face, Group, GroupKind, HandBack, LineStart,
    OperationReadout, Picker, PickerKind, PresetLayout, PresetRow, ProcessingDefinition, Reset,
    Row, Slider, Space, Surface, Tab, TemperatureScale, ToolCursor, ToolDefinition, Track, Unit,
    View,
};
use crate::pick::{PickKeys, Picked, Reading, Shown};
use crate::{
    Base, ControlValue, Controls, Listed, Moment, NoReading, Owned, ProcessingTool,
    PublishedValues, Reason, Setting, ToolValues,
};
use camera_presets::OPTIONS;

pub use camera_presets::{CAMERA_PRESETS, NAMES as CAMERA_PRESET_NAMES};

pub struct WhiteBalance;

/// The operation it drives.
const OPERATION: &str = "temperature";

/// The coefficients, each the parameter of its name.
pub const COEFFICIENTS: [&str; 3] = ["red", "green", "blue"];

/// darktable's settings, `DT_IOP_TEMP_AS_SHOT` to `DT_IOP_TEMP_D65`, by their values: as
/// shot, from image area, user modified, camera reference.
pub const SETTINGS: [&str; 4] = ["as_shot", "picked_area", "custom", "calibration_reference"];
const AS_SHOT: u32 = 0;
const SPOT: u32 = 1;
const USER: u32 = 2;
const D65: u32 = 3;

/// `preset`'s values: the operation's, the settings then `unknown`, darktable's
/// `DT_IOP_TEMP_UNKNOWN`, stored coefficients with no mode, which the tool never holds.
const PRESETS: [&str; 5] = [
    "as_shot",
    "picked_area",
    "custom",
    "calibration_reference",
    "unknown",
];

/// The operation's `preset` for every camera preset: `camera`, after `unknown`, standing
/// for darktable's positions 5 on at version 5, which applies its stored coefficients.
const OPERATION_CAMERA: u32 = 5;

/// Light's own options: From Colour Calibration, listed only while Colour Calibration
/// sets the light (decision 27), then the settings by their values.
const LIGHT: [&str; 5] = [
    FROM_COLOUR_CALIBRATION,
    "as_shot",
    "picked_area",
    "custom",
    "calibration_reference",
];

/// Light's option naming the handed-over state ([`handed_over`]): Colour Calibration sets
/// the light. A state the list shows, never applied.
const FROM_COLOUR_CALIBRATION: &str = "from_colour_calibration";

/// Why a row can change nothing ([`ProcessingTool::unavailable`]): a monochrome sensor
/// takes no white balance; Colour Calibration sets the light; temperature and tint need
/// the camera's colour matrix; Calibration reference needs no preparation.
const MONOCHROME: &str = "monochrome";
const HANDED_OVER: &str = "handed_over";
const NO_MATRIX: &str = "no_matrix";
const CALIBRATION_REFERENCE: &str = "calibration_reference";

/// Its auto adjust's compute (decision 156), with no end item: the wand is its one door.
pub const LIGHT_FROM_PHOTO: &str = "light_from_photo";

/// The readout it reads, `temperature`'s raw chromaticities (decision 156).
pub const CHROMA_GRID: &str = "chroma_grid";

/// Why its auto adjust is not ready ([`ProcessingTool::auto_adjust_ready`]): the reading
/// holds no grey to trust; it cannot come, the photo's mosaic larger than one storage
/// binding of the graphics card; and, in the words of the rows they disable, no colour
/// matrix and a monochrome sensor.
pub const AUTO_ADJUST_NO_NEUTRAL: &str = "tool-white_balance-auto_adjust-no_neutral";
pub const AUTO_ADJUST_TOO_LARGE: &str = "tool-white_balance-auto_adjust-too_large";
const AUTO_ADJUST_NO_MATRIX: &str = "tool-white_balance-unavailable-no_matrix";
const AUTO_ADJUST_MONOCHROME: &str = "tool-white_balance-unavailable-monochrome";

/// The doubled state's warnings (decision 27): White Balance applied twice, while Colour
/// calibration adapts from a light of its own; not prepared for Colour Calibration, while
/// it follows White Balance ([`doubled`]).
pub const APPLIED_TWICE: &str = "white_balance_applied_twice";
pub const NOT_PREPARED: &str = "not_prepared_for_colour_calibration";

/// The warning line's Fix, which checks Prepare for Colour Calibration.
const FIX: &str = "fix";

/// The preset row and the view.
pub const SETTINGS_ROW: &str = "light_presets";
pub const TEMPERATURE_TINT: &str = "temperature_tint";

/// The operation's parameter a control sets: its own name, but for the three that
/// darktable names otherwise (Light's `preset`, Emerald's `various` and Prepare for
/// colour calibration's `late_correction`).
fn param(control: &'static str) -> &'static str {
    match control {
        "light" => "preset",
        "emerald" => "various",
        "prepare_for_colour_calibration" => "late_correction",
        other => other,
    }
}

/// One channel's coefficient, stepping by what `dt_bauhaus_slider_get_step` gives over its
/// slider's 0 to 8, and 1 before the photo is known. It holds what temperature and tint
/// give past 8, as darktable's parameters do, up to [`COEFFICIENT_MAX`]; its row takes
/// darktable's 0 to 8 ([`coefficient_row`]).
const fn coefficient(id: &'static str) -> Control {
    Control::number(id, (0.0, COEFFICIENT_MAX), 0.1, 1.0, None)
}

/// The coefficients, their setting and the late correction, darktable's parameters. A
/// photo's defaults are the operation's ([`ProcessingTool::defaults`]); before it,
/// darktable's for an image that is not a raw, every coefficient 1, as shot, no late
/// correction. `emerald`, the fourth, is not ported: temperature takes no four-colour
/// sensor, and on any other nothing reads it.
static CONTROLS: [Control; 6] = [
    coefficient("red"),
    coefficient("green"),
    coefficient("blue"),
    Control {
        unported: true,
        ..coefficient("emerald")
    },
    Control {
        id: "light",
        kind: ControlKind::Choice {
            options: &camera_presets::OPTIONS,
            default: AS_SHOT,
            unported: &["unknown"],
        },
        unit: None,
        unported: false,
    },
    Control {
        id: "prepare_for_colour_calibration",
        kind: ControlKind::Bool { default: false },
        unit: None,
        unported: false,
    },
];

/// Temperature and tint: darktable's `scale_k`, 1901 to 25000 K by 1 K, and the tint of
/// Apertrust's page, darktable's `scale_tint` ratio, 0.135 to 2.326, shown as
/// `−100·ln(tint)` ([`shown_tint`]): −84 to +200 by 1, 0 neutral, a plus towards magenta,
/// where the ratio's below 1.
static VIEWS: [View; 1] = [View {
    id: TEMPERATURE_TINT,
    controls: &COEFFICIENTS,
    coordinates: &[
        Coordinate {
            id: "temperature",
            min: TEMPERATURE_RANGE.0 as f32,
            max: TEMPERATURE_RANGE.1 as f32,
            step: 1.0,
            unit: Some(Unit::Kelvin),
        },
        Coordinate {
            id: "tint",
            min: TINT_SHOWN_MIN,
            max: TINT_SHOWN_MAX,
            step: 1.0,
            unit: None,
        },
    ],
}];

/// The tint shown at the ends of darktable's ratio, `−100·ln(0.135)` and `−100·ln(2.326)`,
/// taken to the whole numbers inside: the ratio at either is within its range.
const TINT_SHOWN_MIN: f32 = -84.0;
const TINT_SHOWN_MAX: f32 = 200.0;

/// A coefficient's row, with darktable's three digits, over darktable's 0 to 8: a drag, a
/// key and a typed value stay there, and a coefficient past 8 shows as itself, the handle
/// at the track's end.
const fn coefficient_row(control: &'static str) -> Row {
    Row::Slider(
        Slider::new(control)
            .decimals(3)
            .hard(COEFFICIENT_SLIDER.0, COEFFICIENT_SLIDER.1),
    )
}

/// The page over darktable 5.8 (decision 27): Light with its picker ◎, temperature and
/// tint, no digits, then the channel coefficients' collapsible group, Raw multipliers.
/// There is no button bar, no label above the two sliders and no Finetune.
static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "white_balance",
        tabs: &[Tab {
            id: None,
            rows: &[
                Row::Preset {
                    preset: SETTINGS_ROW,
                    style: ChoiceStyle::List,
                    // The picker ◎ at the end of Light, as Colour Calibration's readout row
                    // ends in its own; Pick an area… in the list is a second door to it.
                    end: &[End::Picker(PICKER.id)],
                },
                Row::Slider(
                    Slider::new("temperature")
                        .curve(Curve::Temperature)
                        .decimals(0)
                        .track(Track::Temperature)
                        .no_fill()
                        .noting_default()
                        .mired_steps(),
                ),
                Row::Slider(
                    Slider::new("tint")
                        .decimals(0)
                        .track(Track::Tint)
                        .no_fill()
                        .noting_default(),
                ),
                // The doubled state's one warning row, shown only in that state, with Fix.
                Row::Line {
                    start: LineStart::Warning(&[APPLIED_TWICE, NOT_PREPARED]),
                    readouts: &[],
                    end: &[End::Action(ActionEnd {
                        id: FIX,
                        face: Face::Text,
                        menu: &[],
                        reads: &[],
                        unported: false,
                    })],
                },
                Row::Group(Group {
                    id: "raw_multipliers",
                    kind: GroupKind::Collapsible,
                    rows: &[
                        coefficient_row("red"),
                        coefficient_row("green"),
                        coefficient_row("blue"),
                        Row::Toggle {
                            control: "prepare_for_colour_calibration",
                            end: &[],
                        },
                    ],
                    ..Group::NONE
                }),
            ],
        }],
        before: &[],
        after: &[],
        main_controls: &["light_presets", "temperature", "tint"],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        // Temperature Scale ▸, the one in use checked, for its Temperature's track.
        menus: &[TemperatureScale::MENU],
        header: &[],
        toolbar: &[],
        cursors: &[CURSOR],
        well: &[],
        shortcuts: &[],
        lives: crate::Lives::ToolsPanel,
    },
    // 2: darktable's version 5 (decision 27), with no migration: an edit's entry under the
    // tool id `temperature` is not read as White Balance.
    version: 2,
    // Background only, as the raw stage.
    layers: false,
    auto_adjust: Some(AutoAdjust::Compute(LIGHT_FROM_PHOTO)),
    // Colour Calibration sets the light too; in the handed-over state its Light hands the
    // light back with the compute's writes (decisions 143 and 156).
    auto_adjust_excludes: &[Excluded {
        tool: "colour_calibration",
        hand_back: Some(HandBack {
            control: "light",
            option: "from_white_balance",
            ends: HANDED_OVER,
        }),
    }],
    switched: false,
    always_on: false,
    reads_stage: false,
    controls: &CONTROLS,
    preset_rows: &[PresetRow {
        id: SETTINGS_ROW,
        options: &LIGHT,
        controls: &[
            "red",
            "green",
            "blue",
            "emerald",
            "light",
            "prepare_for_colour_calibration",
        ],
        // From image area turns the picker on, as the button ◎ at the row's end does.
        pickers: &[("picked_area", PICKER.id)],
        follows: false,
        typed: &[],
        custom: false,
        // The camera's presets, before Custom; Calibration reference set apart; From
        // Colour Calibration first, while it holds.
        listed: true,
        layout: PresetLayout {
            listed_before: Some("custom"),
            separator_before: Some("calibration_reference"),
            only_matching: Some(FROM_COLOUR_CALIBRATION),
            tips: true,
        },
    }],
    views: &VIEWS,
    pickers: &[PICKER],
    // darktable's `description()` in src/iop/temperature.c at the reference release.
    facts: Some(Facts {
        purpose: Purpose::Corrective,
        input: Line::LinearRawSceneReferred,
        process: Line::LinearRaw,
        output: Line::LinearRawSceneReferred,
    }),
    // Master's `IOP_FLAGS_INPUT_SPECIFIC_COPY` (`temperature.c:292` at the commit decision 27
    // names) pastes it only between raws of one camera model, which Copy Edit cannot check
    // yet, so it leaves the tool out; not `_INCLUDE_IN_STYLES`.
    copy_safe: false,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[LIGHT_READOUT],
};

/// `temperature`'s `chroma_grid`, the photo's raw chromaticities its auto adjust reads,
/// and Colour Calibration's too, both reading one count (decision 156).
pub(crate) const LIGHT_READOUT: OperationReadout = OperationReadout {
    id: CHROMA_GRID,
    operation: OPERATION,
};

/// Its picker's id.
const PICKER_ID: &str = "spot";

/// darktable's picker, "from image area": `dt_color_picker_new_with_cst(self,
/// DT_COLOR_PICKER_AREA, NULL, IOP_CS_NONE)` (`temperature.c:2219-2220` at the commit
/// decision 27 names), an area with no
/// denoise read in no space of its own, so the mosaic at the operation's input per CFA
/// colour; its pick writes the coefficients and `light` ([`ProcessingTool::pick`]).
const PICKER: Picker = Picker {
    id: PICKER_ID,
    operation: OPERATION,
    kind: PickerKind::Area,
    denoise: false,
    output: false,
    space: Space::Operation,
    keep: false,
    writes: &["red", "green", "blue", "light"],
    settings: &[],
    words_by: None,
    once: None,
    icon: None,
};

/// Its picker cursor (decision 104; `docs/cursors.md`): the picker's second door, which
/// turns it on as Light's from image area does, on K, free in darktable's defaults.
const CURSOR: ToolCursor = ToolCursor {
    cursor: CursorDef {
        id: "spot",
        group: CursorGroup::Pick,
        icon: "pick-white-balance",
        key: Some("K"),
        order: 100,
        gestures: &[],
        surfaces: &[Surface::Viewer],
        options: &[],
    },
    does: CursorDoes::Mode(PICKER.id),
    unported: false,
};

/// A mean at or below which darktable takes a channel as giving 1.
const PICKED_FLOOR: f32 = 0.001;

/// Every parameter of `temperature`: the four coefficients, `preset` and
/// `late_correction`.
static OWNS: [Owned; 6] = [
    Owned::new(OPERATION, "red"),
    Owned::new(OPERATION, "green"),
    Owned::new(OPERATION, "blue"),
    Owned::new(OPERATION, "various"),
    Owned::new(OPERATION, "preset"),
    Owned::new(OPERATION, "late_correction"),
];

/// [`WhiteBalance`]'s defaults for the photo, which read the photo alone.
fn photo_defaults(image: &ImageContext) -> Controls {
    let mut defaults = DEFINITION.defaults();
    if colour_raw(image).is_none() {
        return defaults;
    }
    for (control, value) in FOUR.into_iter().zip(as_shot(image)) {
        defaults.set(control, ControlValue::Number(value));
    }
    defaults.set(
        "prepare_for_colour_calibration",
        ControlValue::Bool(late_correction(image)),
    );
    defaults
}

impl ProcessingTool for WhiteBalance {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    /// The operation's defaults for the photo, darktable's scene-referred
    /// `reload_defaults`: on a colour raw the as-shot coefficients over green's, each
    /// held to the range, as shot, with the late correction where the camera has a colour
    /// matrix (`prepare_for_colour_calibration`); on any other image the definition's, every
    /// coefficient 1, as shot, no late correction.
    fn defaults(&self, image: &ImageContext, _base: &Base) -> Controls {
        photo_defaults(image)
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    /// Each control off its default as its parameter, the value as it is: the operation
    /// runs on every raw, so nothing else is needed, and nothing at all at the defaults.
    fn bind(&self, values: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        CONTROLS
            .iter()
            .filter_map(|control| {
                let value = match values.get(control.id)? {
                    ControlValue::Number(value) => Value::Float(*value),
                    ControlValue::Choice(index) => Value::Choice(operation_preset(*index)),
                    ControlValue::Bool(on) => Value::Bool(*on),
                    ControlValue::Points(_) | ControlValue::Text(_) => return None,
                };
                Some(Setting::new(OPERATION, param(control.id), value))
            })
            .collect()
    }

    /// `light` lists its own five, Light's four and the one not ported, on every photo
    /// and the camera's presets it lists, the camera's by their place in the definition,
    /// not the camera's own order ([`ProcessingTool::listed`]); any other choice lists
    /// every option.
    fn options(&self, control: &str, image: &ImageContext) -> Vec<&'static str> {
        let Some(ControlKind::Choice { options, .. }) =
            self.definition().control(control).map(|found| found.kind)
        else {
            return Vec::new();
        };
        if control != "light" {
            return options.to_vec();
        }
        let listed: Vec<Listed> = camera_presets::listed(image);
        let mut ids: Vec<usize> = (listed.iter())
            .filter_map(|listed| CAMERA_PRESETS.iter().position(|id| *id == listed.id))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let own = PRESETS.len();
        (options.iter().take(own).copied())
            .chain(ids.into_iter().map(|id| options[own + id]))
            .collect()
    }

    /// The camera's presets, darktable's `_generate_preset_combo`, on a colour raw with a
    /// colour matrix: without one Light offers its own options alone (decision 27).
    fn listed(&self, preset: &str, _: &Controls, image: &ImageContext) -> Vec<Listed> {
        if preset == SETTINGS_ROW && colour_raw(image).is_some() && matrix(image).is_some() {
            camera_presets::listed(image)
        } else {
            Vec::new()
        }
    }

    /// The camera's maker and model over its presets.
    fn listed_heading(&self, preset: &str, image: &ImageContext) -> Option<String> {
        (preset == SETTINGS_ROW)
            .then(|| camera_presets::heading(image))
            .flatten()
    }

    /// Whatever [`ProcessingTool::unavailable`] gives a reason for; Fix runs only in the
    /// doubled state ([`doubled`]).
    fn available(&self, id: &str, values: &Controls, image: &ImageContext) -> bool {
        (id != FIX || doubled(image).is_some()) && self.unavailable(id, values, image).is_none()
    }

    /// The doubled state's warning row (decision 27): the one [`doubled`] gives.
    fn warning(&self, id: &str, _: &Controls, image: &ImageContext) -> bool {
        doubled(image) == Some(id)
    }

    /// Fix, which checks Prepare for Colour Calibration: the light then applied once, the
    /// photo's colours changing.
    fn action(
        &self,
        action: &str,
        _: &Controls,
        _: &PublishedValues,
        _: &ImageContext,
    ) -> Option<Controls> {
        (action == FIX).then(|| {
            let mut writes = Controls::new();
            writes.set("prepare_for_colour_calibration", ControlValue::Bool(true));
            writes
        })
    }

    /// Everything on a monochrome raw (`monochrome`), which darktable gives no white
    /// balance (`reload_defaults`, `hide_enable_button`). darktable 5.8's lock,
    /// `_update_controls_lock` (`temperature.c:1239-1261` at the commit decision 27
    /// names): while Colour Calibration sets the light (`handed_over`), Temperature,
    /// Tint, the coefficients, the picker and its auto adjust's compute, which hands the
    /// light back (decision 156); the coefficients keep their numbers, which only prepare
    /// the raw for demosaic. Temperature and Tint without the camera's colour
    /// matrix, which they read the coefficients through (decision 30); the coefficients
    /// still can change. And Prepare for Colour Calibration while Light is Calibration
    /// reference, whose coefficients are the camera's own at D65.
    fn unavailable(
        &self,
        id: &str,
        values: &Controls,
        image: &ImageContext,
    ) -> Option<&'static str> {
        match id {
            _ if monochrome(image) => Some(MONOCHROME),
            "temperature" | "tint" | "red" | "green" | "blue" if handed_over(image) => {
                Some(HANDED_OVER)
            }
            PICKER_ID | LIGHT_FROM_PHOTO if handed_over(image) => Some(HANDED_OVER),
            "temperature" | "tint" if matrix(image).is_none() => Some(NO_MATRIX),
            "prepare_for_colour_calibration" if values.choice("light") == D65 => {
                Some(CALIBRATION_REFERENCE)
            }
            _ => None,
        }
    }

    /// Light's options as darktable's `_preset_tune_callback` writes them, all four
    /// coefficients (`_temp_params_from_array`) and `light`: as shot, the as-shot
    /// coefficients, with the late correction where the photo's defaults have it
    /// (`_update_preset`); camera reference, the camera's D65 ones
    /// (`_calculate_bogus_daylight_wb`), leaving the late correction, which it ignores; a
    /// camera preset, its own coefficients, leaving the late correction too, but none
    /// while Colour Calibration sets the light, as darktable 5.8 makes them insensitive
    /// then. darktable offers as shot and camera reference on every photo, so does the
    /// row. From image area is never applied: it turns the picker on
    /// (`PresetRow::pickers`), whose pick writes the values; user modified writes the
    /// session's memory ([`ProcessingTool::recall`]); From Colour Calibration names a
    /// state and writes nothing. None on a monochrome raw (`monochrome`).
    fn preset(&self, preset: &str, option: &str, image: &ImageContext) -> Option<Controls> {
        if preset != SETTINGS_ROW || monochrome(image) {
            return None;
        }
        if let Some(id) = CAMERA_PRESETS.iter().position(|id| *id == option) {
            return (!handed_over(image))
                .then(|| camera_presets::writes(id, image))
                .flatten();
        }
        let setting = SETTINGS.iter().position(|o| *o == option)? as u32;
        let mut values = coefficients_for(setting, image)?;
        values.set("light", ControlValue::Choice(setting));
        Some(values)
    }

    /// From Colour Calibration while Colour Calibration sets the light (`handed_over`,
    /// decision 27), whatever `light` holds, which White Balance keeps; From image area
    /// while `light` holds it, as darktable's combobox shows it right after a pick
    /// (`temperature.c:2062` at the commit decision 27 names); otherwise master's
    /// `gui_update` label: a camera preset `light` holds where the coefficients are one of
    /// the camera's presets at a tuning of 0, as master matches a saved camera preset, else
    /// `label`.
    fn matching(&self, preset: &str, values: &Controls, image: &ImageContext) -> Option<String> {
        if preset != SETTINGS_ROW {
            return None;
        }
        if handed_over(image) {
            return Some(FROM_COLOUR_CALIBRATION.to_owned());
        }
        if values.choice("light") == SPOT {
            return Some("picked_area".to_owned());
        }
        if camera_held(values, image) {
            return Some(OPTIONS[values.choice("light") as usize].to_owned());
        }
        Some(SETTINGS[label(values) as usize].to_owned())
    }

    /// Master's `gui_update` writing the label back into `p->preset` (`temperature.c:1447`
    /// at the commit decision 27 names) where it holds from image area: user modified. Any
    /// other setting is left as it is, as Light's label only names it.
    fn redrawn(&self, values: &Controls, _: &ImageContext) -> Controls {
        let mut writes = Controls::new();
        if values.choice("light") == SPOT {
            writes.set("light", ControlValue::Choice(label(values)));
        }
        writes
    }

    /// darktable's `mod_coeff`, the four coefficients user modified writes back, and
    /// whether they are set yet (`mod_temp` other than `-FLT_MAX`), as master at the
    /// commit decision 27 names keeps them in `temperature.c`:
    ///
    /// - as the photo opens and as the tool is reset, forgotten, not set
    ///   (`_forget_user_modified_wb`, `:2188-2193`, from `change_image`, `:2374`, and
    ///   `gui_reset`, `:2385`), the defaults' four held until the redraw that follows
    ///   fills them, where master holds 1s, which nothing reads before it;
    /// - redrawn, the four the controls hold, set, where the label works out as user
    ///   modified or they are not set yet (`gui_update`, `:1449-1454`), so Undo and Redo
    ///   keep a memory set as long as they land on a mode the label finds;
    /// - a coefficient, Emerald, temperature or tint moved, the four the move leaves, set
    ///   (`gui_changed`, `:1845`, and `_temp_tint_callback`, `:1821-1830`, whose
    ///   normalising to green 1 [`ProcessingTool::unview`] has done).
    fn remember(
        &self,
        moment: Moment<'_>,
        memory: &Controls,
        values: &Controls,
        image: &ImageContext,
    ) -> Controls {
        let set = memory.get(SET).is_some();
        match moment {
            Moment::Opened | Moment::Reset => four(&photo_defaults(image), false),
            Moment::Redrawn if !set || !found(values, image) => four(values, true),
            Moment::Moved(control)
                if FOUR.contains(&control) || matches!(control, "temperature" | "tint") =>
            {
                four(values, true)
            }
            Moment::Redrawn | Moment::Moved(_) => memory.clone(),
        }
    }

    /// User modified, darktable's `_preset_tune_callback` (`temperature.c:1925-1929` at the
    /// commit decision 27 names): the
    /// four coefficients the session remembers ([`ProcessingTool::remember`]), `light`
    /// user modified and the late correction as as shot writes it (`prepare_for_colour_calibration`).
    /// `None` for a memory that holds no coefficients, or on a monochrome raw
    /// (`monochrome`).
    fn recall(
        &self,
        preset: &str,
        option: &str,
        memory: &Controls,
        image: &ImageContext,
    ) -> Option<Controls> {
        if (preset, option) != (SETTINGS_ROW, "custom") || monochrome(image) {
            return None;
        }
        let mut values = Controls::new();
        for control in FOUR {
            values.set(control, memory.get(control)?.clone());
        }
        values.set("light", ControlValue::Choice(USER));
        values.set(
            "prepare_for_colour_calibration",
            ControlValue::Bool(late_correction(image)),
        );
        Some(values)
    }

    /// darktable's `color_picker_apply` (`temperature.c:2043-2064` at the commit decision 27
    /// names) on the area's mean at
    /// the operation's input, one channel per CFA colour, `m`: green normalises by `1 /
    /// m[1]`, or 1 where `m[1]` is 0.001 or below; each coefficient is `1 / m[c]`, or 1
    /// where `m[c]` is 0.001 or below, over that, held to darktable's own 0 to 8, then
    /// green is 1 and `light` from image area. darktable writes Emerald too, which is not
    /// ported and stays as it is: nothing reads it on a three-colour sensor. Nothing where
    /// the area holds no red photosite, as darktable returns on an empty reading. It shows
    /// nothing, as darktable's white balance has no patch.
    fn pick(
        &self,
        picker: &str,
        reading: &Reading,
        _values: &Controls,
        _image: &ImageContext,
        _settings: &[(&str, ControlValue)],
        _channel: Option<&str>,
        _last: Option<&Reading>,
        _keys: PickKeys,
    ) -> Option<Picked> {
        let input = &reading.input;
        if picker != PICKER.id || input.max[0] < input.min[0] {
            return None;
        }
        let m = input.mean;
        let inverse = |mean: f32| {
            if mean > PICKED_FLOOR { 1.0 / mean } else { 1.0 }
        };
        let green = inverse(m[1]);
        let mut writes = Controls::new();
        for (c, control) in COEFFICIENTS.into_iter().enumerate() {
            // `fmaxf(0, fminf(8, …))`; a mean is never NaN, and a value that is not
            // finite the session would not write.
            let coefficient =
                (inverse(m[c]) / green).clamp(COEFFICIENT_SLIDER.0, COEFFICIENT_SLIDER.1);
            writes.set(control, ControlValue::Number(coefficient));
        }
        writes.set("green", ControlValue::Number(1.0));
        writes.set("light", ControlValue::Choice(SPOT));
        Some(Picked {
            writes,
            shown: Shown::default(),
        })
    }

    /// Its auto adjust, `light_from_photo` (decision 156): the light `chroma_grid`'s reading
    /// says the photo was taken under ([`light_estimate::estimate`], through the camera's
    /// matrix), its Temperature and Tint written as those sliders write them
    /// ([`Self::unview`]), the coefficients normalised to green 1; `light` follows as user
    /// modified, as it does when a coefficient moves ([`Self::follow`]). None where the
    /// reading holds no grey, or the auto adjust is not ready
    /// ([`Self::auto_adjust_ready`]).
    fn apply(
        &self,
        compute: &str,
        readings: &[(&str, &ReadoutValue)],
        _: &[(&str, f32)],
        _: &Controls,
        image: &ImageContext,
    ) -> Option<Controls> {
        if compute != LIGHT_FROM_PHOTO {
            return None;
        }
        let LightEstimate::Estimate(light) = estimated(readings, image)? else {
            return None;
        };
        let coordinates = [light.temperature as f32, shown_tint(light.tint) as f32];
        self.unview(TEMPERATURE_TINT, &coordinates, image)
    }

    /// The rule both tools' auto adjust share (`light_from_photo_ready`), the no-grey
    /// reason [`AUTO_ADJUST_NO_NEUTRAL`], and [`AUTO_ADJUST_TOO_LARGE`] where the reading
    /// cannot come as the mosaic is over one binding. One that cannot come as `temperature`
    /// is not planned is no reason: its run turns the tool on, which plans it, so it comes
    /// then.
    fn auto_adjust_ready(
        &self,
        _: &Controls,
        image: &ImageContext,
        _: &[(&str, ControlValue)],
        readings: &[(&str, Result<&ReadoutValue, NoReading>)],
    ) -> Result<(), Reason> {
        let no_reading = |why| match why {
            NoReading::NotPlanned => None,
            NoReading::TooLarge => Some(AUTO_ADJUST_TOO_LARGE),
        };
        light_from_photo_ready(image, readings, AUTO_ADJUST_NO_NEUTRAL, no_reading)
    }

    /// Temperature and tint of the coefficients through the camera's matrix, darktable's
    /// `_mul2temp` bisected to convergence, the tint shown as `−100·ln(tint)`
    /// (`shown_tint`); sRGB's matrix, darktable's for an image that is not a raw, where
    /// the photo has none, the coordinates then unavailable.
    fn view(&self, view: &str, values: &Controls, image: &ImageContext) -> Option<Vec<f32>> {
        (view == TEMPERATURE_TINT).then(|| {
            let coefficients = COEFFICIENTS.map(|control| f64::from(values.number(control)));
            let [temperature, tint] = matrices(image).temperature_tint(coefficients);
            vec![temperature as f32, shown_tint(tint) as f32]
        })
    }

    /// The coefficients a temperature and a shown tint give, normalised to green 1 as
    /// `_temp_tint_callback` writes them: the view's inverse, but for the coefficients'
    /// scale, which the model drops.
    fn unview(&self, view: &str, coordinates: &[f32], image: &ImageContext) -> Option<Controls> {
        let (TEMPERATURE_TINT, &[t, shown]) = (view, coordinates) else {
            return None;
        };
        let tint = stored_tint(f64::from(shown));
        let coefficients = matrices(image).coefficients(f64::from(t), tint);
        let mut values = Controls::new();
        for (control, value) in COEFFICIENTS.into_iter().zip(coefficients) {
            values.set(control, ControlValue::Number(value as f32));
        }
        Some(values)
    }

    /// darktable's `gui_changed` and `_temp_tint_callback`: moving a coefficient, which
    /// temperature and tint do too, sets the setting to user modified, keeping the late
    /// correction. And its `_preset_tune_callback`: setting `light` to as shot, camera
    /// reference or a camera preset writes what its option writes but `light`, the
    /// coefficients and, for as shot, the late correction; from image area and user
    /// modified write none, darktable's picker and memory being the session's.
    fn follow(&self, control: &str, values: &Controls, image: &ImageContext) -> Controls {
        match control {
            "light" => match camera_presets::id_of(values.choice("light")) {
                Some(id) => camera_presets::coefficients(id, image),
                None => coefficients_for(values.choice("light"), image).unwrap_or_default(),
            },
            _ if COEFFICIENTS.contains(&control) => {
                let mut writes = Controls::new();
                writes.set("light", ControlValue::Choice(USER));
                writes
            }
            _ => Controls::new(),
        }
    }
}

/// What darktable's `_preset_tune_callback` and `_update_preset` write for `setting`
/// (`_temp_params_from_array`): as shot, the as-shot coefficients and the late correction
/// ([`late_correction`]); camera reference, the camera's D65 ones. `None` for from image
/// area and user modified, which write none of their own.
fn coefficients_for(setting: u32, image: &ImageContext) -> Option<Controls> {
    let coefficients = match setting {
        AS_SHOT => as_shot(image),
        D65 => daylight(image),
        _ => return None,
    };
    let mut values = Controls::new();
    for (control, value) in FOUR.into_iter().zip(coefficients) {
        values.set(control, ControlValue::Number(value));
    }
    if setting == AS_SHOT {
        values.set(
            "prepare_for_colour_calibration",
            ControlValue::Bool(late_correction(image)),
        );
    }
    Some(values)
}

/// Whether the light can be found from the photo now, the rule White Balance's and Colour
/// calibration's auto adjust share (decision 156): not on a monochrome raw, which takes no
/// white balance, nor without the camera's colour matrix, whose locus the estimator
/// searches, each in the words of White Balance's rows they disable; nor where
/// `readings`' `chroma_grid` cannot come, as while `temperature` is not planned or its
/// input is over one binding, `no_reading` the tool's words for why where its run cannot
/// make it come, none where it can; nor where it holds no grey to trust, `no_neutral` the
/// tool's words for it. Ready before the reading has come: the run reads it, and writes
/// nothing where it holds no grey.
pub(crate) fn light_from_photo_ready(
    image: &ImageContext,
    readings: &[(&str, Result<&ReadoutValue, NoReading>)],
    no_neutral: &'static str,
    no_reading: impl Fn(NoReading) -> Option<&'static str>,
) -> Result<(), Reason> {
    if monochrome(image) {
        return Err(Reason(AUTO_ADJUST_MONOCHROME));
    }
    if matrix(image).is_none() {
        return Err(Reason(AUTO_ADJUST_NO_MATRIX));
    }
    let reading = readings.iter().find(|(id, _)| *id == CHROMA_GRID);
    if let Some(&(_, Err(why))) = reading
        && let Some(no_reading) = no_reading(why)
    {
        return Err(Reason(no_reading));
    }
    let come: Vec<_> = (reading.into_iter())
        .filter_map(|&(id, value)| Some((id, value.ok()?)))
        .collect();
    match estimated(&come, image) {
        Some(LightEstimate::NoEstimate) => Err(Reason(no_neutral)),
        Some(LightEstimate::Estimate(_)) | None => Ok(()),
    }
}

/// The light `readings`' `chroma_grid` says `image` was taken under (decision 156), through
/// the camera's colour matrix, which both tools' auto adjust write in their own terms;
/// `None` with no such reading, or on a photo that is no colour raw with a colour matrix.
/// Made once per reading and matrix on each thread ([`LAST_ESTIMATE`]): the wand's
/// readiness asks for it every frame either tool's section is open.
pub(crate) fn estimated(
    readings: &[(&str, &ReadoutValue)],
    image: &ImageContext,
) -> Option<LightEstimate> {
    colour_raw(image)?;
    let matrix = matrix(image)?;
    let (_, ReadoutValue::Grid(grid)) = readings.iter().find(|(id, _)| *id == CHROMA_GRID)? else {
        return None;
    };
    let kept = LAST_ESTIMATE.with_borrow(|last| {
        last.as_ref()
            .filter(|(of, through, _)| of == grid && *through == matrix)
            .map(|(_, _, estimate)| *estimate)
    });
    if let Some(estimate) = kept {
        return Some(estimate);
    }
    let counts = Counts {
        counts: &grid.counts,
        range: grid.range,
        size: grid.size,
        cells: grid.cells,
    };
    let estimate = light_estimate::estimate(&counts, &Matrices::camera(&matrix));
    #[cfg(test)]
    ESTIMATES_MADE.set(ESTIMATES_MADE.get() + 1);
    LAST_ESTIMATE.set(Some((grid.clone(), matrix, estimate)));
    Some(estimate)
}

thread_local! {
    /// The last light [`estimated`] found on this thread, with the grid and the matrix it
    /// was found from: a reading changes only when the session counts it anew, and White
    /// balance's and Colour Calibration's are of the same input.
    static LAST_ESTIMATE: RefCell<Option<(Grid, Mat3, LightEstimate)>> =
        const { RefCell::new(None) };
}

#[cfg(test)]
thread_local! {
    /// The estimates [`estimated`] made on this thread, not taken from [`LAST_ESTIMATE`].
    static ESTIMATES_MADE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Whether Colour Calibration adapts from a light of its own, so White Balance no longer
/// sets the light: darktable 5.8's `dt_dev_cat_overrides_wb`, from the image context the
/// session hands the tools ([`ImageContext::cat_source`], decision 27).
fn handed_over(image: &ImageContext) -> bool {
    image.cat_source == CatSource::OwnLight
}

/// The doubled state's warning on `image`, if any (decision 27): while White Balance ran
/// with coefficients that are not the camera's reference (darktable's
/// `_dev_is_D65_chroma`, [`AppliedWhiteBalance::at_reference`]), [`APPLIED_TWICE`] where
/// Colour Calibration adapts from a light of its own, and [`NOT_PREPARED`] where it follows
/// White Balance outside Calibration reference: darktable 5.8's `wb_applied_twice` and
/// `wb_unprepared` (`channelmixerrgb.c`, `_set_trouble_messages`, at the commit decision 27
/// names). Colour Calibration shows the first too.
///
/// [`AppliedWhiteBalance::at_reference`]: apertrust_plugin::AppliedWhiteBalance::at_reference
pub fn doubled(image: &ImageContext) -> Option<&'static str> {
    let applied = &image.applied_white_balance;
    if !applied.ran || applied.at_reference() {
        return None;
    }
    match image.cat_source {
        CatSource::OwnLight => Some(APPLIED_TWICE),
        CatSource::FromWhiteBalance if !applied.camera_reference => Some(NOT_PREPARED),
        CatSource::FromWhiteBalance | CatSource::None => None,
    }
}

/// The late correction Light's as shot and user modified write, and the photo's
/// default: on for a colour raw with a colour matrix, where Colour Calibration adapts
/// after colorin's late correction, as darktable's `reload_defaults` and
/// `_update_preset` (`dt_dev_cat_is_active`) give it; off without one, where darktable's
/// `reload_defaults` finds the coefficients alone.
fn late_correction(image: &ImageContext) -> bool {
    colour_raw(image).is_some_and(|camera| camera.xyz_to_camera.is_some())
}

/// darktable's master `gui_update` label (`temperature.c:1361-1447` at the commit
/// decision 27 names): the mode, as shot and camera reference their own, which apply the
/// photo's own coefficients, any other user modified.
fn label(values: &Controls) -> u32 {
    match values.choice("light") {
        AS_SHOT => AS_SHOT,
        D65 => D65,
        _ => USER,
    }
}

/// Whether the coefficients `values` holds are one of the camera's presets at a tuning of
/// 0, within `dt_dev_equal_chroma`'s 1e-5.
fn camera_found(values: &Controls, image: &ImageContext) -> bool {
    let coefficients = COEFFICIENTS.map(|control| values.number(control));
    camera_presets::found(image, |other| {
        (0..3).all(|c| (coefficients[c] - other[c]).abs() < 1e-5)
    })
}

/// Whether `light` holds a camera preset whose coefficients `values` still holds, as
/// master's `gui_update` matches a saved camera preset; master's matches only a camera
/// preset or no mode against the camera's presets, never another setting.
fn camera_held(values: &Controls, image: &ImageContext) -> bool {
    camera_presets::id_of(values.choice("light")).is_some() && camera_found(values, image)
}

/// Whether master's `gui_update` finds the coefficients among the options it knows: as
/// shot and camera reference by their mode, a camera preset by its coefficients.
fn found(values: &Controls, image: &ImageContext) -> bool {
    label(values) != USER || camera_held(values, image)
}

/// The operation's `preset` for a value of the tool's: Light's four and `unknown` as
/// they are, every camera preset `camera`.
fn operation_preset(preset: u32) -> u32 {
    preset.min(OPERATION_CAMERA)
}

/// The tint the page shows for darktable's `tint` ratio: `−100·ln(tint)`, 0 for neutral,
/// more magenta above it, a step of 1 about darktable's 0.01. A view of the ratio, which is
/// all that is stored: [`stored_tint`] is its inverse. A ratio outside darktable's range,
/// which coefficients the model cannot reach give (a negative one among them), shows at
/// the range's end, as darktable's slider clamps it.
fn shown_tint(tint: f64) -> f64 {
    let (low, high) = apertrust_color::white_balance::TINT_RANGE;
    -100.0 * tint.clamp(low, high).ln()
}

/// darktable's `tint` ratio for a tint the page shows ([`shown_tint`]'s inverse).
fn stored_tint(shown: f64) -> f64 {
    (-shown / 100.0).exp()
}

/// The camera of a colour raw, which darktable's white balance acts on.
fn colour_raw(image: &ImageContext) -> Option<&Camera> {
    image.camera.as_ref().filter(|camera| camera.cfa.is_some())
}

/// Whether the photo is a raw with no colour filter array, a monochrome sensor's, on which
/// every row is disabled.
fn monochrome(image: &ImageContext) -> bool {
    image.camera.is_some() && colour_raw(image).is_none()
}

/// The four coefficients, `emerald` the fourth, as `_temp_params_from_array` writes them.
const FOUR: [&str; 4] = ["red", "green", "blue", "emerald"];

/// In White Balance's memory, that its coefficients are set: darktable's `mod_temp` other
/// than `-FLT_MAX`.
const SET: &str = "set";

/// The four coefficients `values` holds, as White Balance's memory keeps them, set or not.
fn four(values: &Controls, set: bool) -> Controls {
    let mut memory = Controls::new();
    for control in FOUR {
        if let Some(value) = values.get(control) {
            memory.set(control, value.clone());
        }
    }
    if set {
        memory.set(SET, ControlValue::Bool(true));
    }
    memory
}

/// The camera's XYZ to camera matrix, darktable's for its temperature and tint.
fn matrix(image: &ImageContext) -> Option<apertrust_color::Mat3> {
    image.camera.as_ref()?.xyz_to_camera
}

/// The matrices temperature and tint read the coefficients through: the camera's, or
/// sRGB's where the photo has none, as darktable assumes for an image that is not a raw.
fn matrices(image: &ImageContext) -> Matrices {
    matrix(image).map_or_else(Matrices::srgb, |m| Matrices::camera(&m))
}

/// The as-shot coefficients `chr->as_shot` holds for `image`, as the operation's defaults
/// hold them (`apertrust_color::as_shot_coefficients`): every one 1 but on a colour raw, as
/// `reload_defaults` leaves them.
fn as_shot(image: &ImageContext) -> [f32; 4] {
    colour_raw(image).map_or([1.0; 4], |camera| {
        apertrust_color::as_shot_coefficients(
            camera.white_balance.as_deref(),
            camera.xyz_to_camera.as_ref(),
            camera
                .white_balance_presets
                .first()
                .map(|preset| &preset.channels),
        )
    })
}

/// The camera's D65 coefficients, darktable's `chr->D65coeffs`, as
/// `_temp_params_from_array` stores them: from the colour matrix, the fourth 1, which
/// darktable's is not a number on a three-colour sensor; without a matrix every one 1,
/// darktable's own, since its lookup of the camera's Daylight preset there compares the
/// reader's lowercased names with "Daylight" and never matches.
fn daylight(image: &ImageContext) -> [f32; 4] {
    match matrix(image) {
        Some(matrix) => {
            let [r, g, b] = apertrust_color::daylight_multipliers(&matrix);
            [r as f32, g as f32, b as f32, 1.0]
        }
        None => [1.0; 4],
    }
}

#[cfg(test)]
mod tests;
