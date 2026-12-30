// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2009-2026  darktable developers (ported from src/iop/exposure.c)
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

//! Exposure (`docs/tools/exposure.md`): darktable's exposure module as the user
//! edits with it, in the first pass (decision 2), on one untitled tab, its page the
//! board's, an exception to darktable's (decision 88).
//!
//! - **Mode:** a Manual | Automatic switch (decision 88), automatic darktable's
//!   deflicker: the exposure that puts a percentile of the raw's histogram at a level
//!   below the white point, worked out from each photo, so a series comes out matched.
//!   An image that is not a raw lists manual alone, and an edit holding automatic renders
//!   there as manual.
//! - **In manual mode:** Exposure, darktable's slider, `exposure.exposure` itself, −18 to
//!   +18 EV, its default the photo's: +0.7 EV on a colour raw, 0 otherwise, plus a DNG's
//!   baseline exposure on a raw (decision 30),
//!   with its picker; Undo exposure compensation, whether the camera's exposure compensation is undone;
//!   and Undo highlight protection, whether the exposure a camera's
//!   highlight-preserving mode held back is given back, on by default. The two camera
//!   rows are hidden where the photo gives them nothing to do, their labels showing what
//!   they take off and give back (decision 88).
//! - **In automatic mode:** Percentile and Target level, labelled Meter at and Place
//!   at, and darktable's computed EC, the exposure the operation applies, a computed
//!   value (`Row::Computed`) labelled Exposure applied (decision 88).
//! - **Black level correction,** darktable's offset over the photo's own black.
//! - **The Picker group,** last on the manual page and closed at first: Target, what the
//!   picker makes of the area, with Lightness under it while Lightness is chosen and the
//!   reference row while Reference is, settings no edit stores ([`crate::settings`]). Its
//!   dot shows while Target is not Middle grey ([`ProcessingTool::group_active`]).
//! - **Its picker,** on Exposure's quad: darktable's `_auto_set_exposure`, which sets the
//!   exposure that maps the area to Target's lightness, its tooltip and its hint
//!   over the photo following Target (decision 88). Its cursor, `exposure`, with
//!   no key, picks with it from a click or a drag on the photo (decision 104).
//! - **Its auto adjust,** from the wand in its header: its picker read once over its
//!   default area, toward Target (decision 143); not ready in automatic mode
//!   ([`ProcessingTool::auto_adjust_ready`]), nor where the picker is not.
//!
//! It drives `exposure`, which every photo runs, and owns every parameter of it. Contrast,
//! its pivot and the mid-tones' brightness are the Colour Balance tool's `contrast`,
//! `contrast_pivot` and `mid_tones_luminance` (decision 2).

use apertrust_base::settings::Choice;
use apertrust_color::{apply, lab_to_xyz_d50, xyz_to_lab_d50};
use apertrust_plugin::{ImageContext, ReadoutValue, Value};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    ChoiceStyle, Computed, Control, ControlKind, CursorDef, CursorDoes, CursorGroup, End, Group,
    GroupKind, Picker, PickerKind, ProcessingDefinition, Reset, Row, SettingRow, Slider, Space,
    Surface, Tab, ToolCursor, ToolDefinition, Track, Unit,
};
use crate::pick::{Declined, PickKeys, PickWarnings, Picked, Reading, Short, Shown};
use crate::transfer::Transfer;
use crate::{
    AutoAdjust, Base, ControlValue, Controls, LabelValue, NoReading, Owned, ProcessingTool, Reason,
    Setting, ToolValues, ValueFormat,
};

pub struct Exposure;

/// The operation it drives.
const EXPOSURE: &str = "exposure";

/// darktable's modes, `dt_iop_exposure_mode_t`, as the operation's choices.
const MODES: [&str; 2] = ["manual", "automatic"];
const AUTOMATIC: u32 = 1;

/// Why its auto adjust is not ready in automatic mode, "Automatic mode already sets the
/// exposure" (decision 143).
pub const AUTO_ADJUST_AUTOMATIC: &str = "tool-exposure-auto_adjust-automatic";

/// The fact it publishes for AgX's Match Exposure (decision 107): its effective exposure
/// ([`Exposure::publish`]).
pub const EFFECTIVE_EXPOSURE: &str = "effective_exposure";

/// The computed value automatic mode shows, the exposure the operation applies: what
/// the exposure operation's `computed` gives by this id (decision 87).
const COMPUTED_EXPOSURE: &str = "computed_exposure";

/// The controls, in darktable's `gui_init` order; the page puts the camera's rows before
/// Exposure (decision 88). Each id is its label's, and `bind` maps it to
/// darktable's parameter.
static CONTROLS: [Control; 7] = [
    Control {
        id: "mode",
        kind: ControlKind::Choice {
            options: &MODES,
            default: 0,
            unported: &[],
        },
        unit: None,
        unported: false,
    },
    // A raw's; an image that is not one has no bias to undo (`defaults`).
    Control::flag("undo_exposure_compensation", true),
    // On, as darktable turns it on for a module's first instance and the operation's
    // default is; it acts only on a photo whose camera held exposure back.
    Control::flag("undo_highlight_protection", true),
    // darktable's slider (decision 30): the parameter itself, over its range, ±18 EV,
    // the step darktable's over its soft range, −3 to +4 EV, which the track spans.
    // The default is the photo's ([`default_exposure`]); 0 is an image's that is not
    // a raw.
    Control::number("exposure", (-18.0, 18.0), 0.05, 0.0, Some(Unit::Ev)),
    // darktable's ranges and defaults, and the steps its sliders take.
    Control::number("meter_at", (0.0, 100.0), 1.0, 50.0, Some(Unit::Percent)),
    Control::number("place_at", (-18.0, 18.0), 0.1, -4.0, Some(Unit::Ev)),
    // An offset over the photo's own black (decision 22), over darktable's range, ±1, the
    // track over its soft range, ±0.1 (decision 30). [`BlackLevel`] keeps the black
    // inside darktable's ±1 and below the white the photo renders.
    Control::number("black_level_correction", (-1.0, 1.0), 0.001, 0.0, None),
];

/// The Picker group, last on the manual page, darktable's area exposure mapping section
/// (decision 88): Target, Lightness while it holds Lightness and the reference row while
/// it holds Reference. Closed at first; its dot shows while Target is not Middle grey
/// ([`ProcessingTool::group_active`]).
const PICKER_GROUP: Row = Row::Group(Group {
    id: PICKER_GROUP_ID,
    kind: GroupKind::Collapsible,
    rows: &[TARGET, LIGHTNESS, REFERENCE],
    ..Group::NONE
});

/// Target, in the Picker group in place of darktable's area exposure mapping (decision
/// 88): what Exposure's picker makes of the area picked, a setting no edit stores, kept
/// in settings as `tools.exposure.picker_target`.
const TARGET: Row = Row::Setting(SettingRow {
    id: PICKER_TARGET,
    kind: ControlKind::Choice {
        options: &TARGETS,
        default: 0,
        unported: &[],
    },
    decimals: 0,
    track: Track::Plain,
    key: None,
    words: None,
    end: &[],
});

/// Lightness, under Target while it holds Lightness: the L the picked area is
/// given, darktable's `darkroom/modules/exposure/lightness` with its range, decimal and
/// default, its track the ramp of greys darktable paints, kept in settings as
/// `tools.exposure.lightness`.
const LIGHTNESS: Row = Row::WhenSetting {
    setting: PICKER_TARGET,
    is: &["lightness"],
    rows: &[Row::Setting(SettingRow {
        id: "lightness",
        kind: ControlKind::Number {
            min: 0.0,
            max: 100.0,
            step: 1.0,
            default: MIDDLE_GREY,
        },
        decimals: 1,
        track: Track::Lightness,
        key: None,
        words: None,
        end: &[],
    })],
};

/// The reference, under Target while it holds Reference: an area's L measured by
/// its own picker on any photo, kept in settings with the photo's path, across photos,
/// folders and restarts, until set again or cleared (decision 88).
const REFERENCE: Row = Row::WhenSetting {
    setting: PICKER_TARGET,
    is: &["reference"],
    rows: &[Row::Reference {
        picker: "reference",
        values: &[REFERENCE_LIGHTNESS],
        photo: "reference_photo",
    }],
};

/// The Picker group's id.
const PICKER_GROUP_ID: &str = "picker";

/// The setting holding Target, `tools.exposure.picker_target`.
const PICKER_TARGET: &str = "picker_target";

/// The setting holding the reference's L, `tools.exposure.reference_lightness`.
const REFERENCE_LIGHTNESS: &str = "reference_lightness";

/// Picker target's options, in the board's order.
const TARGETS: [&str; 3] = ["middle_grey", "lightness", "reference"];

/// Middle grey's L, darktable's default target lightness.
const MIDDLE_GREY: f32 = 50.0;

/// What Exposure's picker makes of the area picked, the setting `tools.exposure.picker_target`
/// (decision 88).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PickerTarget {
    /// L 50 %, darktable's default target.
    #[default]
    MiddleGrey,
    /// The L the setting `tools.exposure.lightness` holds.
    Lightness,
    /// The L of an area measured by the reference's picker, on this photo or another,
    /// `tools.exposure.reference_lightness`.
    Reference,
}

impl PickerTarget {
    /// The option a setting's value names, Middle grey where it names none.
    fn of(value: Option<&ControlValue>) -> Self {
        match value {
            Some(&ControlValue::Choice(at)) => Self::OPTIONS
                .get(at as usize)
                .map_or(Self::MiddleGrey, |(target, _)| *target),
            _ => Self::MiddleGrey,
        }
    }
}

impl Choice for PickerTarget {
    const OPTIONS: &'static [(Self, &'static str)] = &[
        (Self::MiddleGrey, TARGETS[0]),
        (Self::Lightness, TARGETS[1]),
        (Self::Reference, TARGETS[2]),
    ];
}

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "exposure",
        tabs: &[Tab {
            id: None,
            rows: &[
                // Manual | Automatic, the one segmented choice listed per photo (decision
                // 88).
                Row::Choice {
                    control: "mode",
                    style: ChoiceStyle::Segmented,
                    end: &[],
                },
                // The manual page (decision 88): the camera's rows first, as darktable's
                // stack has them, then Exposure with its picker and Picker target right
                // under it.
                Row::When {
                    control: "mode",
                    is: &["manual"],
                    rows: &[
                        Row::Toggle {
                            control: "undo_exposure_compensation",
                            end: &[],
                        },
                        Row::Toggle {
                            control: "undo_highlight_protection",
                            end: &[],
                        },
                        Row::Slider(
                            Slider::new("exposure")
                                .decimals(3)
                                .soft(-3.0, 4.0)
                                .end(End::Picker("exposure")),
                        ),
                        // What went wrong with the last pick.
                        Row::PickWarnings { picker: "exposure" },
                    ],
                },
                Row::When {
                    control: "mode",
                    is: &["automatic"],
                    rows: &[
                        Row::Slider(Slider::new("meter_at")),
                        Row::Slider(Slider::new("place_at")),
                        // darktable's "computed EC", `%.2f EV`.
                        Row::Computed(Computed {
                            id: COMPUTED_EXPOSURE,
                            operation: EXPOSURE,
                            unit: Some(Unit::Ev),
                            decimals: 2,
                        }),
                    ],
                },
                Row::Slider(
                    Slider::new("black_level_correction")
                        .decimals(4)
                        .soft(-0.1, 0.1),
                ),
                // The picker's settings, last on the manual page and closed (decision 88).
                Row::When {
                    control: "mode",
                    is: &["manual"],
                    rows: &[PICKER_GROUP],
                },
            ],
        }],
        before: &[],
        after: &[],
        main_controls: &[EXPOSURE],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        menus: &[],
        header: &[],
        toolbar: &[],
        cursors: &[CURSOR, REFERENCE_CURSOR],
        well: &[],
        shortcuts: &[],
        lives: crate::Lives::ToolsPanel,
    },
    version: 3,
    layers: true,
    // Its picker read once over its default area, toward Picker target (decision 143).
    auto_adjust: Some(AutoAdjust::Pick(&PICKER)),
    auto_adjust_excludes: &[],
    switched: false,
    always_on: false,
    reads_stage: false,
    controls: &CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &[PICKER, REFERENCE_PICKER],
    // darktable's `description()` in src/iop/exposure.c at the reference release.
    facts: Some(Facts {
        purpose: Purpose::CorrectiveAndCreative,
        input: Line::LinearRgbSceneReferred,
        process: Line::LinearRgb,
        output: Line::LinearRgbSceneReferred,
    }),
    // src/iop/exposure.c's flags: neither `IOP_FLAGS_UNSAFE_COPY` nor `_INCLUDE_IN_STYLES`.
    copy_safe: true,
    in_styles: false,
    // Its effective exposure, which AgX's Match Exposure reads (decision 107).
    publishes: &[EFFECTIVE_EXPOSURE],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
};

/// darktable's picker on Exposure (`DT_COLOR_PICKER_AREA`): the exposure that maps the
/// area to Picker target's lightness, the black kept below the new white; its pick comes
/// with Picker target, Lightness and the reference, and its tooltip and hint over the
/// photo follow Picker target (decision 88).
const PICKER: Picker = Picker {
    id: "exposure",
    operation: EXPOSURE,
    kind: PickerKind::Area,
    denoise: false,
    output: false,
    space: Space::Operation,
    keep: false,
    writes: &["exposure", "black_level_correction"],
    settings: &[PICKER_TARGET, "lightness", REFERENCE_LIGHTNESS],
    words_by: Some(PICKER_TARGET),
    once: None,
    icon: None,
};

/// Its picker cursor (decision 104; `docs/cursors.md`): the second door to Exposure's
/// picker, which turns it on as its quad does, its tooltip following Picker target as the
/// picker's does. No key: E is darktable's Exposure slider.
const CURSOR: ToolCursor = ToolCursor {
    cursor: CursorDef {
        id: "exposure",
        group: CursorGroup::Pick,
        icon: "pick-exposure",
        key: None,
        order: 200,
        gestures: &[],
        surfaces: &[Surface::Viewer],
        options: &[],
    },
    does: CursorDoes::Mode(PICKER.id),
    unported: false,
};

/// The reference picker's cursor (decision 104; `docs/cursors.md`): the second door to
/// the Reference row's picker, which turns it on as the row's button does. No key, as the
/// row's button has none.
const REFERENCE_CURSOR: ToolCursor = ToolCursor {
    cursor: CursorDef {
        id: "reference",
        icon: "pick-exposure-reference",
        order: 250,
        ..CURSOR.cursor
    },
    does: CursorDoes::Mode(REFERENCE_PICKER.id),
    unported: false,
};

/// The reference row's picker (decision 88): an area of the exposure operation's input,
/// as Exposure's, that writes no control. Its pick measures the area by darktable's
/// measure mode's arithmetic and hands its L back as the reference. It reads no setting: the
/// reference it hands back is never its input, so a change of it never picks again.
const REFERENCE_PICKER: Picker = Picker {
    id: "reference",
    operation: EXPOSURE,
    kind: PickerKind::Area,
    denoise: false,
    output: false,
    space: Space::Operation,
    keep: false,
    writes: &[],
    settings: &[],
    words_by: None,
    once: None,
    icon: None,
};

/// Every parameter of `exposure`: the tool is darktable's and owns them all.
static OWNS: [Owned; 7] = [
    Owned::new(EXPOSURE, "mode"),
    Owned::new(EXPOSURE, "black"),
    Owned::new(EXPOSURE, "exposure"),
    Owned::new(EXPOSURE, "deflicker_percentile"),
    Owned::new(EXPOSURE, "deflicker_target_level"),
    Owned::new(EXPOSURE, "compensate_exposure_bias"),
    Owned::new(EXPOSURE, "compensate_hilite_pres"),
];

/// The exposure operation's limits: its schema's range for `black`, darktable's, and the
/// camera bias darktable's `_get_exposure_bias` trusts.
const BLACK_LIMIT: f32 = 1.0;
const BIAS_LIMIT: f32 = 5.0;

/// How far below the white the photo renders Black level puts a black that reaches it:
/// darktable's margin, which its `gui_changed` restores (decision 30).
const WHITE_MARGIN: f32 = 0.01;

/// darktable's floor under the white it takes the logarithm of (`white2exposure`).
const WHITE_FLOOR: f32 = 1e-20;

/// Where version 2's migration moves version 1's Exposure, which this version lacks, so
/// the reader leaves it out with a warning.
const STOPS: &str = "exposure_in_stops";

impl ProcessingTool for Exposure {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    /// The definition's, but Exposure is the photo's, as the exposure operation's default
    /// is ([`default_exposure`]), and Undo exposure compensation is off for an image that
    /// is not a raw, as the operation's own default is (`Operation::defaults`).
    fn defaults(&self, image: &ImageContext, _base: &Base) -> Controls {
        let mut defaults = DEFINITION.defaults();
        defaults.set(
            "undo_exposure_compensation",
            ControlValue::Bool(image.camera.is_some()),
        );
        defaults.set("exposure", ControlValue::Number(default_exposure(image)));
        defaults
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    /// Undo exposure compensation does nothing on a photo that records no bias, and
    /// Undo highlight protection nothing on one whose camera held no exposure back,
    /// where darktable hides it (`gui_update`). Neither depends on the tool's values. Mode
    /// stays available everywhere, its options listed per photo ([`Self::options`]), so
    /// an edit pasted onto an image that is not a raw holding automatic can be set back
    /// to manual (decision 88). The two pickers, whose ids are `exposure` and `reference`,
    /// are offered where their rows are, in manual mode alone: automatic mode sets the
    /// exposure itself, and darktable turns the picker off as it is chosen
    /// (`_autoexp_disable`).
    fn available(&self, control: &str, values: &Controls, image: &ImageContext) -> bool {
        match control {
            "undo_exposure_compensation" => camera_bias(image) != 0.0,
            "undo_highlight_protection" => highlight_bias(image) != 0.0,
            id if id == PICKER.id || id == REFERENCE_PICKER.id => {
                values.choice("mode") != AUTOMATIC
            }
            _ => true,
        }
    }

    /// Mode lists manual alone on an image that is not a raw of one 16-bit channel, where
    /// darktable makes it insensitive: one with no camera, since the engine develops only
    /// 16-bit mosaics, and which has no raw histogram for automatic mode to measure. The
    /// switch draws automatic disabled there, with its reason (decision 88).
    fn options(&self, control: &str, image: &ImageContext) -> Vec<&'static str> {
        match control {
            "mode" if image.camera.is_none() => vec![MODES[0]],
            "mode" => MODES.to_vec(),
            _ => match DEFINITION.control(control).map(|control| control.kind) {
                Some(ControlKind::Choice { options, .. }) => options.to_vec(),
                _ => Vec::new(),
            },
        }
    }

    /// Undo exposure compensation is hidden on a photo that records no bias, and
    /// Undo highlight protection on one whose camera held no exposure back, as
    /// darktable hides the latter (`gui_update`); the two camera rows are the one
    /// exception to drawing a control that cannot act disabled (decision 88).
    fn visible(&self, control: &str, image: &ImageContext) -> bool {
        match control {
            "undo_exposure_compensation" => camera_bias(image) != 0.0,
            "undo_highlight_protection" => highlight_bias(image) != 0.0,
            _ => true,
        }
    }

    /// What the two camera rows take off and give back, the operation's values: the
    /// camera's bias in thirds, as the camera writes it, "−⅔ EV", and the exposure a
    /// highlight-preserving mode held back with one decimal, "+1.0 EV", where
    /// darktable writes both with one decimal, `%+.1f` and `%.1f` (decision 88). None
    /// where the row is hidden, the value 0.
    fn label_value(&self, control: &str, image: &ImageContext) -> Option<LabelValue> {
        let (value, format) = match control {
            "undo_exposure_compensation" => (camera_bias(image), ValueFormat::Thirds),
            "undo_highlight_protection" => (highlight_bias(image), ValueFormat::Decimals(1)),
            _ => return None,
        };
        (value != 0.0).then_some(LabelValue {
            value,
            unit: Unit::Ev,
            format,
        })
    }

    /// Mode, Percentile and Target level are the parameters themselves, written where set,
    /// as are `compensate_exposure_bias` and `compensate_hilite_pres`. Exposure is written
    /// as it is, as darktable's slider writes it; the black, only while Black level is set,
    /// since the photo's own black lies below any white, held below the white manual mode
    /// renders; in automatic mode within darktable's ±1 alone, the operation holding it
    /// below the white the photo's histogram gives.
    fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
        let mut settings = Vec::new();
        if let Some(mode) = values.choice("mode") {
            settings.push(Setting::new(EXPOSURE, "mode", Value::Choice(mode)));
        }
        for (control, param) in [
            ("meter_at", "deflicker_percentile"),
            ("place_at", "deflicker_target_level"),
        ] {
            if let Some(value) = values.number(control) {
                settings.push(Setting::new(EXPOSURE, param, Value::Float(value)));
            }
        }
        let mut flag = |control: &str, param: &'static str| match values.flag(control) {
            Some(on) => {
                settings.push(Setting::new(EXPOSURE, param, Value::Bool(on)));
                on
            }
            None => base.flag(EXPOSURE, param),
        };
        let compensated = flag("undo_exposure_compensation", "compensate_exposure_bias");
        let given_back = flag("undo_highlight_protection", "compensate_hilite_pres");
        let bias = taken_off(image, compensated, given_back);
        let exposure = values
            .number("exposure")
            .unwrap_or_else(|| base.float(EXPOSURE, "exposure"));
        if let Some(level) = values.number("black_level_correction") {
            // In automatic mode the white is the one the photo's histogram gives, which the
            // operation holds the black below (decision 87): here only darktable's ±1.
            let automatic = values.choice("mode") == Some(AUTOMATIC);
            let white = if automatic {
                f32::INFINITY
            } else {
                rendered_white(exposure, bias)
            };
            let black = BlackLevel::new(base.float(EXPOSURE, "black"), white).value(level);
            settings.push(Setting::new(EXPOSURE, "black", Value::Float(black)));
        }
        if values.number("exposure").is_some() {
            settings.push(Setting::new(EXPOSURE, "exposure", Value::Float(exposure)));
        }
        settings
    }

    /// Version 1's Exposure solved for exact stops through the photo's black, so its value
    /// means another exposure on every photo: it moves out of the way and is left out
    /// with a warning, its mark with it, Exposure back at the photo's default. No released
    /// build wrote it. Black level correction and Undo exposure compensation mean what
    /// they meant; Contrast and Pivot, an older version 1's, are left out as before.
    ///
    /// Before version 3 Undo highlight protection was not ported and always off, the
    /// one value an edit could hold; version 3 turns it on by default, as darktable does,
    /// so an older edit gets it off, as it rendered.
    fn migrate(&self, from: u32, mut values: ToolValues) -> ToolValues {
        if from < 2
            && let Some(stops) = values.remove("exposure")
        {
            values.set(STOPS, stops);
            values.set_mark("exposure", None);
        }
        if from < 3 && values.get("undo_highlight_protection").is_none() {
            values.set("undo_highlight_protection", ControlValue::Bool(false));
        }
        values
    }

    /// darktable's `color_picker_apply`, its `_auto_set_exposure` (`exposure.c:866-965`),
    /// on the area's mean at Exposure's input, read through the pipe's input profile to
    /// XYZ D50, darktable's `matrix_in`, the profile the edit chose
    /// ([`Reading::input_profile`]), and made grey of its lightness: darktable's correction
    /// toward Picker target's lightness, `tools.exposure.picker_target` (decision 88): L 50
    /// for Middle grey, darktable's default, or `tools.exposure.lightness` for Lightness.
    ///
    /// - The exposure `−log2(Y / Y_target)`, `Y_target` the grey of the target lightness,
    ///   plus the camera's bias where Undo exposure compensation is on and less the
    ///   held-back exposure where Undo highlight protection is, which the operation takes
    ///   off and gives back again, so the area renders at the target.
    /// - Nothing is written where it equals Exposure's value, as `_exposure_set_white`
    ///   returns; a black at or above the new white, the white the operation renders at
    ///   1.0 with the camera's compensation applied, goes 0.01 below it, written as Black
    ///   level correction over the photo's own black: darktable 5.8.0's comparison (commit
    ///   9195d35176), ahead of the reference release.
    /// - **Declined** where the area's Y or the target's is at most 1e-5 ([`NEAR_BLACK`]),
    ///   as darktable 5.8.0 declines it (commit 362a3b8288): nothing written, and
    ///   [`PickWarnings::declined`] says which was too dark.
    /// - darktable bounds neither: the session holds them to their ranges.
    /// - **Reference:** toward `tools.exposure.reference_lightness`; with none set, nothing
    ///   written, the picker not being ready
    ///   ([`ProcessingTool::picker_ready`]).
    ///
    /// The reference row's picker, `reference`, takes darktable's measure mode's
    /// arithmetic (`exposure.c:900-934`): no control, and the L the area renders at at the
    /// current exposure, held to 0 to 100, handed back as `reference_lightness`
    /// (`Shown::settings`). Nothing where the reading has no input profile: in a pipe
    /// without colorin, as darktable returns with none, or on a colour raw with no matrix,
    /// which colorin does not render.
    fn pick(
        &self,
        picker: &str,
        reading: &Reading,
        values: &Controls,
        image: &ImageContext,
        settings: &[(&str, ControlValue)],
        _channel: Option<&str>,
        _last: Option<&Reading>,
        _keys: PickKeys,
    ) -> Option<Picked> {
        if picker != PICKER.id && picker != REFERENCE_PICKER.id {
            return None;
        }
        let [r, g, b, _] = reading.input.mean;
        let xyz = apply(&reading.input_profile?, [r, g, b]);
        // darktable makes it grey to keep only its lightness.
        let lightness = xyz_to_lab_d50(xyz)[0];
        let grey = lab_to_xyz_d50([lightness, 0.0, 0.0]);
        let mut shown = Shown {
            settings: Vec::new(),
            warnings: PickWarnings::default(),
            curve: None,
        };
        let exposure = values.number("exposure");
        let bias = taken_off(
            image,
            values.flag("undo_exposure_compensation"),
            values.flag("undo_highlight_protection"),
        );
        let mut writes = Controls::new();
        if picker == REFERENCE_PICKER.id {
            // Measure mode's: the exposure the operation applies, `exposure2white(-expo)`
            // its factor.
            let white = exposure_to_white(-(exposure - bias));
            let out = xyz_to_lab_d50(grey.map(|c| c * white))[0];
            let out = ControlValue::Number(out.clamp(0.0, 100.0));
            shown.settings.push((REFERENCE_LIGHTNESS, out));
            return Some(Picked { writes, shown });
        }
        let setting = |id: &str| settings.iter().find(|(s, _)| *s == id).map(|(_, v)| v);
        let target = match PickerTarget::of(setting(PICKER_TARGET)) {
            PickerTarget::MiddleGrey => MIDDLE_GREY,
            PickerTarget::Lightness => match setting("lightness") {
                Some(&ControlValue::Number(target)) => target,
                _ => MIDDLE_GREY,
            },
            PickerTarget::Reference => match setting(REFERENCE_LIGHTNESS) {
                Some(&ControlValue::Number(target)) => target,
                _ => return Some(Picked { writes, shown }),
            },
        };
        let target_l = target;
        let target = lab_to_xyz_d50([target, 0.0, 0.0]);
        // Nothing written where it is declined, and the warning says why.
        if let Some(declined) = declined(grey[1], target[1]) {
            shown.warnings.declined = Some(declined);
            return Some(Picked { writes, shown });
        }
        // `_exposure_set_white(Y / Y_target)`: the white the operation renders at 1.0, the
        // camera's compensation applied, and the Exposure that renders it there, the
        // compensation taken back (`_required_exposure_slider_ev`).
        let white = grey[1] / target[1];
        let picked = white_to_exposure(white) + bias;
        let default = default_black(image);
        let level = values.number("black_level_correction");
        if picked != exposure {
            writes.set("exposure", ControlValue::Number(picked));
            // The black the operation holds now, darktable's `p->black`, against that
            // rendered white, as darktable 5.8.0 compares them (`exposure.c:808`).
            let held = BlackLevel::new(default, rendered_white(exposure, bias));
            if held.value(level) >= white {
                let level = white - WHITE_MARGIN - default;
                writes.set("black_level_correction", ControlValue::Number(level));
            }
        }
        // What went wrong (decision 88): the area's L as the session writes the pick,
        // Exposure held to its range, the black the operation then holds included.
        let [r, g, b, _] = reading.input.max;
        shown.warnings.clipped = ([r, g, b].iter())
            .zip(reading.input_maximum)
            .any(|(channel, maximum)| *channel >= CLIPPED * maximum);
        let (min, max) = EXPOSURE_RANGE;
        let after_exposure = picked.clamp(min, max);
        let after_level = match writes.get("black_level_correction") {
            Some(&ControlValue::Number(level)) => level,
            _ => level,
        };
        let after = rendered_lightness(grey[1], after_exposure, after_level, bias, default);
        // Held at an end of the range, as the session holds it, and missing the target.
        let held = after_exposure == min || after_exposure == max;
        if held && (after - target_l).abs() > SHORT {
            shown.warnings.short = Some(Short {
                exposure: after_exposure,
                reached: after,
                target: target_l,
                black: writes.get("black_level_correction").is_some(),
            });
        }
        Some(Picked { writes, shown })
    }

    /// darktable 5.8.0's effective exposure, `_exposure_proxy_get_effective_exposure`
    /// (`src/iop/exposure.c:843-863`, commit fbb22cc0c8), as `effective_exposure`
    /// (decision 107), ahead of the reference release:
    ///
    /// - **In manual mode,** the exposure shown less what the operation takes off it
    ///   ([`taken_off`]), the camera's bias where Undo exposure compensation is on, the
    ///   held-back exposure given back where Undo highlight protection is.
    /// - **In automatic mode,** the exposure it computed, `computed_exposure` as the
    ///   session reports it with the values (decision 87), and 0 until it has one, as
    ///   darktable gives 0 until its preview pipe has computed one. On an image that is
    ///   not a raw an edit holding automatic renders as manual mode, so manual mode's.
    fn publish(
        &self,
        id: &str,
        computed: &[(&str, f32)],
        values: &Controls,
        image: &ImageContext,
    ) -> Option<f32> {
        if id != EFFECTIVE_EXPOSURE {
            return None;
        }
        if values.choice("mode") == AUTOMATIC && image.camera.is_some() {
            let found = computed.iter().find(|(id, _)| *id == COMPUTED_EXPOSURE);
            return Some(found.map_or(0.0, |&(_, exposure)| exposure));
        }
        let camera = values.flag("undo_exposure_compensation");
        let highlights = values.flag("undo_highlight_protection");
        Some(values.number("exposure") - taken_off(image, camera, highlights))
    }

    /// The closed Picker group shows its dot while Target is not Middle grey (decision 88).
    fn group_active(&self, group: &str, settings: &[(&str, ControlValue)]) -> bool {
        let target = settings.iter().find(|(id, _)| *id == PICKER_TARGET);
        group == PICKER_GROUP_ID
            && PickerTarget::of(target.map(|(_, value)| value)) != PickerTarget::MiddleGrey
    }

    /// Exposure's picker is not ready while Picker target holds Reference and no reference
    /// is set (decision 88); the reference's own picker always is.
    fn picker_ready(&self, picker: &str, settings: &[(&str, ControlValue)]) -> bool {
        let setting = |id: &str| settings.iter().find(|(s, _)| *s == id).map(|(_, v)| v);
        picker != PICKER.id
            || PickerTarget::of(setting(PICKER_TARGET)) != PickerTarget::Reference
            || matches!(setting(REFERENCE_LIGHTNESS), Some(ControlValue::Number(_)))
    }

    /// Not in automatic mode, which already sets the exposure, never switching the mode
    /// (decision 143). Toward Reference with none set its picker is not ready
    /// ([`ProcessingTool::picker_ready`]), which stops it too, with the picker's reason.
    fn auto_adjust_ready(
        &self,
        values: &Controls,
        _: &ImageContext,
        _: &[(&str, ControlValue)],
        _: &[(&str, Result<&ReadoutValue, NoReading>)],
    ) -> Result<(), Reason> {
        if values.choice("mode") == AUTOMATIC {
            return Err(Reason(AUTO_ADJUST_AUTOMATIC));
        }
        Ok(())
    }
}

/// How near its maximum at the input a channel of the area reads as clipped
/// (decision 88).
const CLIPPED: f32 = 0.99;

/// How far from its target, in L, an area held by Exposure's range falls short.
const SHORT: f32 = 0.05;

/// Exposure's range, darktable's ±18 EV, which the session holds a pick to.
const EXPOSURE_RANGE: (f32, f32) = (-18.0, 18.0);

/// The Y at or below which darktable 5.8.0's picker declines an area or a target
/// (`exposure.c:981-982`, commit 362a3b8288).
pub const NEAR_BLACK: f32 = 1e-5;

/// Whether the pick of an area of luminance `area` toward a target of luminance `target`
/// is declined, and why: darktable 5.8.0's `XYZ[1] > 1e-5f && XYZ_target[1] > 1e-5f`
/// failing (`exposure.c:981`), since a near-black target cannot be matched and a
/// near-black area makes the ratio no white. The area is named where both fail.
fn declined(area: f32, target: f32) -> Option<Declined> {
    match (area > NEAR_BLACK, target > NEAR_BLACK) {
        (false, _) => Some(Declined::DarkArea),
        (true, false) => Some(Declined::BlackTarget),
        (true, true) => None,
    }
}

/// The L an area of luminance `y` at Exposure's input renders at with Exposure at
/// `exposure` and Black level correction at `level`: the operation's `(in − b) / (w − b)`,
/// `w` the white it renders at 1.0 ([`rendered_white`]) and `b` the black it holds
/// ([`BlackLevel`]), on the area's grey, from 0, held to 0 to 100 as measure mode holds it.
fn rendered_lightness(y: f32, exposure: f32, level: f32, bias: f32, default: f32) -> f32 {
    let white = rendered_white(exposure, bias);
    let black = BlackLevel::new(default, white).value(level);
    let out = ((y - black) / (white - black)).max(0.0);
    xyz_to_lab_d50([out; 3])[0].clamp(0.0, 100.0)
}

/// darktable's `exposure2white`: the input an exposure renders at 1.0, the camera's bias
/// aside.
fn exposure_to_white(exposure: f32) -> f32 {
    (-exposure).exp2()
}

/// darktable's `white2exposure`: the exposure that renders `white` at 1.0, the white
/// floored at 1e-20.
fn white_to_exposure(white: f32) -> f32 {
    -white.max(WHITE_FLOOR).log2()
}

/// The photo's own black, the exposure operation's default `black`: darktable's −2⁻¹² on a
/// colour raw, 0 otherwise, as its `reload_defaults` sets it. This crate cannot call the
/// operation, so its rule is repeated here; a test holds the two to agree.
pub fn default_black(image: &ImageContext) -> f32 {
    match &image.camera {
        Some(camera) if camera.cfa.is_some() => -1.0 / 4096.0,
        _ => 0.0,
    }
}

/// darktable's default exposure for the photo, its `reload_defaults` in the scene-referred
/// workflow: +0.7 EV on a colour raw and 0 on a monochrome one, each plus a DNG's
/// baseline exposure as darktable 5.8.0 adds it; 0 on an image that is not a raw. The
/// exposure operation's own default; this crate cannot call it, so the rule is repeated
/// here and the tool's tests check the two agree.
pub fn default_exposure(image: &ImageContext) -> f32 {
    image.camera.as_ref().map_or(0.0, |camera| {
        let generic = if camera.cfa.is_some() { 0.7 } else { 0.0 };
        generic + camera.baseline_exposure
    })
}

/// The camera's exposure bias as the exposure operation compensates it: within ±5 EV,
/// as darktable's `_get_exposure_bias` trusts it. The image context carries it
/// unclamped, and this crate cannot call the operation's own, so the clamp is repeated
/// here; the tool's tests check the two agree.
pub fn camera_bias(image: &ImageContext) -> f32 {
    image.camera.as_ref().map_or(0.0, |camera| {
        camera.exposure_bias.clamp(-BIAS_LIMIT, BIAS_LIMIT)
    })
}

/// The exposure a highlight-preserving mode held back, as the exposure operation gives
/// it back: above 0 and within −1 to +4 EV, as darktable's `_get_highlight_bias` trusts
/// it, 0 otherwise. This crate cannot call the operation's own, so the rule is repeated
/// here; the tool's tests check the two agree.
pub fn highlight_bias(image: &ImageContext) -> f32 {
    image.camera.as_ref().map_or(0.0, |camera| {
        if camera.highlight_preservation > 0.0 {
            camera.highlight_preservation.clamp(-1.0, 4.0)
        } else {
            0.0
        }
    })
}

/// β, what the exposure operation takes off the exposure: the camera's bias where
/// Undo exposure compensation is on, less the held-back exposure where Undo highlight
/// protection is.
pub fn taken_off(image: &ImageContext, camera: bool, highlights: bool) -> f32 {
    let bias = if camera { camera_bias(image) } else { 0.0 };
    if highlights {
        bias - highlight_bias(image)
    } else {
        bias
    }
}

/// w = 2^−(e − β): the input the exposure `e` renders at 1.0, with β what the operation
/// takes off it ([`taken_off`]), the white the exposure operation divides by.
pub fn rendered_white(exposure: f32, bias: f32) -> f32 {
    (-(f64::from(exposure) - f64::from(bias))).exp2() as f32
}

/// Black level's black: the photo's own, `b₀` (−2⁻¹² for a colour raw), plus the
/// control's value, inside the operation's range, darktable's ±1; one that reaches the
/// white the photo renders, `w`, is put 0.01 below it, darktable's margin, as darktable's
/// `gui_changed` puts it, so the kernel never divides by zero (decision 30). The reference
/// release compares with the white of its slider's exposure; this one, as darktable
/// 5.8.0's (commit 9195d35176) and the picker's, includes the camera's bias and the
/// held-back exposure, the white the kernel divides by. Rising with a slope of 1 below
/// `w`, flat at ±1, and falling there by darktable's margin: on a colour raw the control's
/// bottom 2⁻¹² holds the black at −1, darktable's lowest.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlackLevel {
    /// b₀, the photo's default black.
    pub default: f32,
    /// w, the input the photo renders at 1.0 ([`rendered_white`]).
    pub white: f32,
}

impl BlackLevel {
    pub fn new(default: f32, white: f32) -> Self {
        Self { default, white }
    }

    /// The black as set, before darktable's margin is restored.
    fn set(&self, level: f32) -> f32 {
        (self.default + level).clamp(-BLACK_LIMIT, BLACK_LIMIT)
    }
}

impl Transfer for BlackLevel {
    fn value(&self, level: f32) -> f32 {
        let black = self.set(level);
        if black >= self.white {
            self.white - WHITE_MARGIN
        } else {
            black
        }
    }

    fn derivative(&self, level: f32) -> f32 {
        let black = self.default + level;
        if black > -BLACK_LIMIT && black < BLACK_LIMIT && black < self.white {
            1.0
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests;
