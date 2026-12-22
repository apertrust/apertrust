// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (ported from src/iop/rgblevels.c)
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

//! Levels (`docs/tools/levels.md`; decision 150): darktable's rgb levels with a page of
//! Apertrust's own, four tabs applied at once, before the tone mapper at darktable's
//! place (decision 22), or right after it, as its Works on chooses (decision 151).
//!
//! - **Luma, Red, Green and Blue:** Luma one of darktable's rgb levels setups, run as
//!   `rgblevels`' instance 0, linked and preserving colours; Red, Green and Blue
//!   another, instance 1, independent channels, in that order (decision 140).
//! - **Each tab's black, grey and white** are darktable's levels, as it stores them.
//!   Grey stays between black and white ([`ProcessingTool::follow`]), as darktable's
//!   handles keep it.
//! - **Preserve colours** is Luma's instance's norm, kept with no row (decision 126).
//! - **The pickers** under the graph: Black, Grey and White, point pickers that set that
//!   level of the shown tab to the spot's tone, and Fit to photo, Whole photo and Fit to an
//!   area, which set black and white to the darkest and brightest tone and grey halfway.
//!   Each reads the tab's channel at the input of its instance, at its place whether or not
//!   it runs: luminance on Luma, the channel on Red, Green and Blue (decisions 79, 105
//!   and 150).
//! - **The histogram behind the graph,** `rgblevels`' [`HISTOGRAM`] readout, one reading at
//!   the tool's input, whatever the tab shown (decision 140) and wherever it runs
//!   (decision 151): red, green, blue and luminance, each tab drawing the channel its
//!   levels act on ([`histogram`]).
//! - **Options:** Works on ([`WORKS_ON`]), a control of the tool alone (decision 126):
//!   Captured light, the default, runs the two instances at darktable's place, working 43,
//!   and Final tones at `rgblevels`' second slot, working 46.3, right after the tone mapper,
//!   both together ([`ProcessingTool::second_slot`], decision 151); its header's tooltip
//!   says what it chooses ([`ProcessingTool::works_on`]). Its ids and options are Curves'
//!   own, its words Curves' but naming rgb levels.
//!
//! It is switched (decision 32), as darktable leaves rgb levels off on a new photo. On,
//! each instance runs only while one of its values is off its default, Luma's too, so on
//! at every default it runs none (decision 150).

use apertrust_plugin::{ImageContext, ParamValues, Value};

use apertrust_color::WorkingProfile;

use crate::about::{Facts, Line, Purpose, WorksOn};
use crate::definition::{
    ButtonIcon, ChoiceStyle, Control, ControlKind, End, Face, Followed, Group, GroupKind,
    LineStart, Picker, PickerKind, ProcessingDefinition, Reset, Rewrite, Row, Space, Tab,
    ToolDefinition, Widget,
};
use crate::mapping::{self, Map, Mapping};
use crate::pick::{PickKeys, Picked, Reading, Shown};
use crate::{
    Base, ControlValue, Controls, OperationReadout, Owned, ProcessingTool, Setting, ToolValues,
};

pub struct Levels;

/// The operation it drives.
const RGB_LEVELS: &str = "rgblevels";

/// The tabs, Luma first.
pub const LUMA: &str = "luma";
pub const RED: &str = "red";
pub const GREEN: &str = "green";
pub const BLUE: &str = "blue";

/// Each tab's levels: black, grey and white.
pub const LUMA_BLACK: &str = "luma_black";
pub const LUMA_GREY: &str = "luma_grey";
pub const LUMA_WHITE: &str = "luma_white";
pub const RED_BLACK: &str = "red_black";
pub const RED_GREY: &str = "red_grey";
pub const RED_WHITE: &str = "red_white";
pub const GREEN_BLACK: &str = "green_black";
pub const GREEN_GREY: &str = "green_grey";
pub const GREEN_WHITE: &str = "green_white";
pub const BLUE_BLACK: &str = "blue_black";
pub const BLUE_GREY: &str = "blue_grey";
pub const BLUE_WHITE: &str = "blue_white";

/// The pickers under the graph (decision 150): a level's, each a point picker, and Fit to
/// photo's two, an area and the whole photo.
pub const BLACK_PICKER: &str = "black";
pub const GREY_PICKER: &str = "grey";
pub const WHITE_PICKER: &str = "white";
pub const FIT_AREA: &str = "fit_area";
pub const WHOLE_PHOTO: &str = "whole_photo";

/// The words of the line Fit to photo's pickers sit on.
const FIT_TO_PHOTO: &str = "fit_to_photo";

/// `rgblevels`' readout of its input, by its id: red, green, blue and luminance (decision
/// 19), read at the tool's input (decision 140).
pub const HISTOGRAM: &str = "input_histogram";

/// Luma's norm, kept with no row (decision 126).
pub const PRESERVE: &str = "preserve_colours";

/// Works on, a control of the tool alone where both instances run, and its options,
/// Captured light, the default, and Final tones: Curves' ids (decision 151).
pub use super::curves::{CAPTURED_LIGHT, FINAL_TONES, PLACES, WORKS_ON};

/// darktable's default levels, black, grey and white (`rgblevels.c`, `init`).
pub const DEFAULTS: [f32; 3] = [0.0, 0.5, 1.0];

/// How close darktable's handles let grey come to black and to white
/// (`_rgblevels_move_handle`), so black and white stay twice it apart.
pub const GAP: f32 = 0.05;

/// Preserve colours' options, by `rgblevels`' names for darktable's norms
/// (`docs/ports/rgblevels.md`, Parameters), in its order: each option's index is its
/// value.
pub const NORMS: [&str; 7] = [
    "none",
    "luminance",
    "max_rgb",
    "average_rgb",
    "sum_rgb",
    "norm_rgb",
    "basic_power",
];

/// Preserve colours' default, [`NORMS`]'s luminance, darktable's.
pub const LUMINANCE: u32 = 1;

/// Preserve colours' options against `preserve_colors`.
const NORM_VALUES: [(&str, u32); 7] = [
    ("none", 0),
    ("luminance", 1),
    ("max_rgb", 2),
    ("average_rgb", 3),
    ("sum_rgb", 4),
    ("norm_rgb", 5),
    ("basic_power", 6),
];

/// `rgblevels`' `autoscale`: linked and independent channels.
const LINKED: u32 = 0;
const INDEPENDENT: u32 = 1;

/// A tab: its id and its black, grey and white.
struct TabLevels {
    tab: &'static str,
    levels: [&'static str; 3],
}

const fn tab_levels(tab: &'static str, levels: [&'static str; 3]) -> TabLevels {
    TabLevels { tab, levels }
}

/// The tab `channel` names, Luma for none or another.
fn tab_of(channel: Option<&str>) -> &'static TabLevels {
    [&LUMA_TAB, &RED_TAB, &GREEN_TAB, &BLUE_TAB]
        .into_iter()
        .find(|found| Some(found.tab) == channel)
        .unwrap_or(&LUMA_TAB)
}

/// The histogram of [`HISTOGRAM`] the tab `tab` draws behind its graph, by channel, red 0,
/// green 1, blue 2 and luminance 3: the channel its levels act on, as its pickers read.
pub fn histogram(tab: &str) -> usize {
    reads(tab_of(Some(tab)))
}

/// The channel of a reading a tab's levels act on: the fourth, luminance
/// ([`Levels::tone`]), on Luma, red, green or blue on their own tabs.
fn reads(tab: &TabLevels) -> usize {
    match tab.tab {
        RED => 0,
        GREEN => 1,
        BLUE => 2,
        _ => 3,
    }
}

const LUMA_TAB: TabLevels = tab_levels(LUMA, [LUMA_BLACK, LUMA_GREY, LUMA_WHITE]);
const RED_TAB: TabLevels = tab_levels(RED, [RED_BLACK, RED_GREY, RED_WHITE]);
const GREEN_TAB: TabLevels = tab_levels(GREEN, [GREEN_BLACK, GREEN_GREY, GREEN_WHITE]);
const BLUE_TAB: TabLevels = tab_levels(BLUE, [BLUE_BLACK, BLUE_GREY, BLUE_WHITE]);

/// One of the tool's two instances of `rgblevels` (decision 150): its number, whether its
/// channels are independent, its tabs, each the levels of `rgblevels`' channel of its
/// place, and whether it preserves colours by Preserve colours' norm.
struct Setup {
    instance: u32,
    autoscale: u32,
    tabs: &'static [TabLevels],
    norm: bool,
}

/// Luma's and Red, Green and Blue's setups, in the order they run.
const SETUPS: [Setup; 2] = [
    Setup {
        instance: 0,
        autoscale: LINKED,
        tabs: &[LUMA_TAB],
        norm: true,
    },
    Setup {
        instance: 1,
        autoscale: INDEPENDENT,
        tabs: &[RED_TAB, GREEN_TAB, BLUE_TAB],
        norm: false,
    },
];

/// A tab: darktable's graph of its black, grey and white, no slider rows
/// (`docs/tools/levels.md`, The levels).
macro_rules! levels_tab {
    ($tab:expr, $levels:expr) => {
        Tab {
            id: Some($tab),
            rows: &[Row::Custom {
                widget: Widget::Levels,
                controls: &$levels,
            }],
        }
    };
}

/// A level, darktable's fraction of the input as it stores it, from 0 to 1, its step
/// darktable's shortcut's (`rgblevels.c`, `_action_process`).
const fn level(id: &'static str, default: f32) -> Control {
    Control::number(id, (0.0, 1.0), 0.02, default, None)
}

/// A level its own follow writes may rewrite, held between the others (decision 126).
const fn followed(control: &'static str) -> Followed {
    Followed {
        control,
        rewrite: Rewrite::Any,
    }
}

/// A row of the mapping table: `control` against `param` of `instance`.
const fn row(control: &'static str, param: &'static str, instance: u32) -> Mapping {
    Mapping {
        control,
        param: Owned::new(RGB_LEVELS, param).at_instance(instance),
        map: Map::Same,
    }
}

/// The line under the graph: Black, Grey and White, each its word then its pipette, spread
/// across it as the board draws them.
const LEVEL_PICKERS: Row = Row::Line {
    start: LineStart::Spread,
    readouts: &[],
    end: &[
        End::Picker(BLACK_PICKER),
        End::Picker(GREY_PICKER),
        End::Picker(WHITE_PICKER),
    ],
};

/// Fit to photo: its label, then Fit to an area, a picker that stays on, and Whole photo,
/// darktable's auto, read once.
const FIT: Row = Row::Line {
    start: LineStart::Label(FIT_TO_PHOTO),
    readouts: &[],
    end: &[End::Picker(FIT_AREA), End::Picker(WHOLE_PHOTO)],
};

/// Every level, which a pick may write: a picker writes the shown tab's three.
const LEVELS: [&str; 12] = [
    LUMA_BLACK,
    LUMA_GREY,
    LUMA_WHITE,
    RED_BLACK,
    RED_GREY,
    RED_WHITE,
    GREEN_BLACK,
    GREEN_GREY,
    GREEN_WHITE,
    BLUE_BLACK,
    BLUE_GREY,
    BLUE_WHITE,
];

/// A picker of `rgblevels`' input, reading the shown tab's tone ([`Levels::tone`]) at its
/// instance ([`Levels::picker_instance`]) as darktable's reads the module's input
/// (`rgblevels.c`, `dt_color_picker_new`), writing that tab's levels.
const fn picker(id: &'static str, kind: PickerKind) -> Picker {
    Picker {
        id,
        operation: RGB_LEVELS,
        kind,
        denoise: false,
        output: false,
        space: Space::Tone,
        keep: false,
        writes: &LEVELS,
        settings: &[],
        words_by: None,
        once: None,
        icon: None,
    }
}

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "levels",
        tabs: &[
            levels_tab!(LUMA, [LUMA_BLACK, LUMA_GREY, LUMA_WHITE]),
            levels_tab!(RED, [RED_BLACK, RED_GREY, RED_WHITE]),
            levels_tab!(GREEN, [GREEN_BLACK, GREEN_GREY, GREEN_WHITE]),
            levels_tab!(BLUE, [BLUE_BLACK, BLUE_GREY, BLUE_WHITE]),
        ],
        before: &[],
        after: &[
            LEVEL_PICKERS,
            FIT,
            Row::Group(Group {
                id: "options",
                kind: GroupKind::Options,
                rows: &[Row::Choice {
                    control: WORKS_ON,
                    style: ChoiceStyle::List,
                    end: &[],
                }],
                ..Group::NONE
            }),
        ],
        main_controls: &["levels", "fit_to_photo"],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        menus: &[],
        header: &[],
        toolbar: &[],
        cursors: &[],
        well: &[],
        shortcuts: &[],
        lives: crate::Lives::ToolsPanel,
    },
    version: 1,
    layers: true,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: true,
    always_on: false,
    reads_stage: false,
    controls: &[
        level(LUMA_BLACK, DEFAULTS[0]),
        level(LUMA_GREY, DEFAULTS[1]),
        level(LUMA_WHITE, DEFAULTS[2]),
        level(RED_BLACK, DEFAULTS[0]),
        level(RED_GREY, DEFAULTS[1]),
        level(RED_WHITE, DEFAULTS[2]),
        level(GREEN_BLACK, DEFAULTS[0]),
        level(GREEN_GREY, DEFAULTS[1]),
        level(GREEN_WHITE, DEFAULTS[2]),
        level(BLUE_BLACK, DEFAULTS[0]),
        level(BLUE_GREY, DEFAULTS[1]),
        level(BLUE_WHITE, DEFAULTS[2]),
        Control {
            id: WORKS_ON,
            kind: ControlKind::Choice {
                options: &PLACES,
                default: CAPTURED_LIGHT,
                unported: &[],
            },
            unit: None,
            unported: false,
        },
        Control {
            id: PRESERVE,
            kind: ControlKind::Choice {
                options: &NORMS,
                default: LUMINANCE,
                unported: &[],
            },
            unit: None,
            unported: false,
        },
    ],
    preset_rows: &[],
    views: &[],
    // darktable's three point pickers and its auto levels (`rgblevels.c`): Whole photo's
    // button is its auto, read once over the photo, Fit to an area's its auto region.
    pickers: &[
        picker(BLACK_PICKER, PickerKind::Point),
        picker(GREY_PICKER, PickerKind::Point),
        picker(WHITE_PICKER, PickerKind::Point),
        Picker {
            icon: Some(ButtonIcon::PickArea),
            ..picker(FIT_AREA, PickerKind::Area)
        },
        Picker {
            once: Some(Face::Icon(ButtonIcon::Wand)),
            ..picker(WHOLE_PHOTO, PickerKind::Area)
        },
    ],
    // darktable's `description()` in src/iop/rgblevels.c at the reference release.
    facts: Some(Facts {
        purpose: Purpose::CorrectiveAndCreative,
        input: Line::LinearRgbDisplayReferred,
        process: Line::NonLinearRgb,
        output: Line::NonLinearRgbDisplayReferred,
    }),
    // src/iop/rgblevels.c's flags: neither `IOP_FLAGS_UNSAFE_COPY` nor `_INCLUDE_IN_STYLES`.
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    // The graph's moves keep the levels in order themselves ([`moved`]); the follow writes
    // hold them for every other write, as `SetControl` and `--set` make.
    followed: &[
        followed(LUMA_BLACK),
        followed(LUMA_GREY),
        followed(LUMA_WHITE),
        followed(RED_BLACK),
        followed(RED_GREY),
        followed(RED_WHITE),
        followed(GREEN_BLACK),
        followed(GREEN_GREY),
        followed(GREEN_WHITE),
        followed(BLUE_BLACK),
        followed(BLUE_GREY),
        followed(BLUE_WHITE),
    ],
    kept: &[PRESERVE],
    mapping: &[
        row(LUMA_BLACK, "levels_0_black", 0),
        row(LUMA_GREY, "levels_0_grey", 0),
        row(LUMA_WHITE, "levels_0_white", 0),
        Mapping {
            control: PRESERVE,
            param: Owned::new(RGB_LEVELS, "preserve_colors"),
            map: Map::Choice(&NORM_VALUES),
        },
        row(RED_BLACK, "levels_0_black", 1),
        row(RED_GREY, "levels_0_grey", 1),
        row(RED_WHITE, "levels_0_white", 1),
        row(GREEN_BLACK, "levels_1_black", 1),
        row(GREEN_GREY, "levels_1_grey", 1),
        row(GREEN_WHITE, "levels_1_white", 1),
        row(BLUE_BLACK, "levels_2_black", 1),
        row(BLUE_GREY, "levels_2_grey", 1),
        row(BLUE_WHITE, "levels_2_white", 1),
    ],
    follows_actions: &[],
    show_as: &[],
    readouts: &[OperationReadout {
        id: HISTOGRAM,
        operation: RGB_LEVELS,
    }],
};

/// `rgblevels`' parameters, as its schema names them.
const PARAMS: [&str; 11] = [
    "autoscale",
    "preserve_colors",
    "levels_0_black",
    "levels_0_grey",
    "levels_0_white",
    "levels_1_black",
    "levels_1_grey",
    "levels_1_white",
    "levels_2_black",
    "levels_2_grey",
    "levels_2_white",
];

const OWNED: usize = 2 * PARAMS.len();

/// Every parameter of `rgblevels`' two instances: the tool owns all of them, and no other
/// tool sets them.
static OWNS: [Owned; OWNED] = owns();

const fn owns() -> [Owned; OWNED] {
    let mut owns = [Owned::new(RGB_LEVELS, PARAMS[0]); OWNED];
    let mut i = 0;
    while i < OWNED {
        let instance = (i / PARAMS.len()) as u32;
        owns[i] = Owned::new(RGB_LEVELS, PARAMS[i % PARAMS.len()]).at_instance(instance);
        i += 1;
    }
    owns
}

impl ProcessingTool for Levels {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    /// Every value of each instance off its defaults (decision 150): its mapping table's
    /// rows, each value made explicit, with its setup. Nothing for an instance at its
    /// defaults, Luma's included: its levels darktable's and, for Luma's, Preserve colours
    /// luminance. Works on binds no parameter, only where the instances run (decision 151).
    fn bind(&self, values: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        let mut every = ToolValues::new();
        for control in DEFINITION.controls {
            let value = values.get(control.id).cloned();
            every.set(control.id, value.unwrap_or_else(|| control.default()));
        }
        let runs: Vec<&Setup> = SETUPS
            .iter()
            .filter(|setup| !at_defaults(setup, &every))
            .collect();
        let mut settings: Vec<Setting> = mapping::bind(&DEFINITION, &every)
            .into_iter()
            .filter(|setting| runs.iter().any(|setup| setup.instance == setting.instance))
            .collect();
        for setup in runs {
            let autoscale = Value::Choice(setup.autoscale);
            settings
                .push(Setting::new(RGB_LEVELS, "autoscale", autoscale).at_instance(setup.instance));
        }
        settings
    }

    /// darktable's setup of an rgb levels instance as Levels' instance: independent
    /// channels Red, Green and Blue's; linked, whatever its norm, Luma's
    /// (`docs/tools/levels.md`, darktable's edits).
    fn instance_of(&self, _: &str, params: &ParamValues) -> u32 {
        match params.get("autoscale") {
            Some(Value::Choice(INDEPENDENT)) => 1,
            _ => 0,
        }
    }

    /// A level written keeps its tab's levels in order, as darktable's handles do
    /// (`_rgblevels_move_handle`): each within 0 to 1, grey at least [`GAP`] from black
    /// and from white. Black or white written past its bound is held there, and grey,
    /// which either pushes, moves with it; grey written past one is held there.
    fn follow(&self, control: &str, values: &Controls, _: &ImageContext) -> Controls {
        let mut written = Controls::new();
        let Some((tab, point)) = (SETUPS.iter().flat_map(|setup| setup.tabs))
            .find_map(|tab| Some((tab, tab.levels.iter().position(|l| *l == control)?)))
        else {
            return written;
        };
        let [black, grey, white] = levels_of(tab, values);
        let held = held([black, grey, white], point);
        for ((id, before), after) in tab.levels.iter().zip([black, grey, white]).zip(held) {
            if after != before {
                written.set(id, ControlValue::Number(after));
            }
        }
        written
    }

    /// A tab's dot: its levels off their defaults.
    fn tab_set(&self, tab: &str, values: &Controls) -> bool {
        (SETUPS.iter().flat_map(|setup| setup.tabs))
            .find(|found| found.tab == tab)
            .is_some_and(|found| levels_of(found, values) != DEFAULTS)
    }

    fn planned_while_on(&self) -> bool {
        false
    }

    /// Final tones runs both instances at `rgblevels`' second slot, right after the tone
    /// mapper (decision 151).
    fn second_slot(&self, values: &ToolValues) -> bool {
        values.choice(WORKS_ON) == Some(FINAL_TONES)
    }

    /// What Works on chooses, the light as captured or the finished picture, in place of
    /// what darktable's description gives (decision 151).
    fn works_on(&self, values: &Controls) -> Option<WorksOn> {
        match values.get(WORKS_ON) {
            Some(ControlValue::Choice(FINAL_TONES)) => Some(WorksOn::Display),
            _ => Some(WorksOn::Scene),
        }
    }

    /// The shown tab's instance: Luma's 0, Red, Green and Blue's 1.
    fn picker_instance(&self, _: &str, channel: Option<&str>) -> u32 {
        match tab_of(channel).tab {
            LUMA => 0,
            _ => 1,
        }
    }

    /// Luminance on Luma, the working space's, as Luma's instance preserves it; none on Red,
    /// Green and Blue, which read their channel.
    fn tone(&self, _: &str, channel: Option<&str>) -> Option<[f32; 3]> {
        (tab_of(channel).tab == LUMA).then(|| WorkingProfile::linear_rec2020().rgb_to_xyz_d50[1])
    }

    /// darktable's `color_picker_apply` and auto levels on the shown tab (`rgblevels.c`),
    /// each stored within 0 to 1, the parameter's:
    ///
    /// - **Black, Grey and White** take the tone's mean, only where it differs from the
    ///   last pick's (`last_picked_color`), which the session passes from this tab alone:
    ///   black unless it is above grey, then just under grey; grey only where it lies
    ///   between black and white, else left; white unless it is below grey, then just over
    ///   it.
    /// - **Fit to an area and Whole photo** set black and white to the darkest and the
    ///   brightest tone and grey halfway (`_auto_levels`). A range with no width writes
    ///   nothing: its levels would be no levels.
    fn pick(
        &self,
        picker: &str,
        reading: &Reading,
        values: &Controls,
        _: &ImageContext,
        _: &[(&str, ControlValue)],
        channel: Option<&str>,
        last: Option<&Reading>,
        _: PickKeys,
    ) -> Option<Picked> {
        let tab = tab_of(channel);
        let channel = reads(tab);
        let before = levels_of(tab, values);
        let after = match picker {
            BLACK_PICKER | GREY_PICKER | WHITE_PICKER => {
                let mean = reading.input.mean[channel];
                if last.is_some_and(|last| last.input.mean[channel] == mean) {
                    return None;
                }
                let point = [BLACK_PICKER, GREY_PICKER, WHITE_PICKER]
                    .iter()
                    .position(|id| *id == picker)?;
                picked(before, point, mean)
            }
            FIT_AREA | WHOLE_PHOTO => {
                fitted(reading.input.min[channel], reading.input.max[channel]).unwrap_or(before)
            }
            _ => return None,
        };
        let mut writes = Controls::new();
        for ((id, before), after) in tab.levels.iter().zip(before).zip(after) {
            if after != before {
                writes.set(id, ControlValue::Number(after));
            }
        }
        Some(Picked {
            writes,
            shown: Shown::default(),
        })
    }
}

/// A tab's `[black, grey, white]` once the point `point`, 0 black, 1 grey and 2 white, is
/// picked at `mean`, as darktable's `color_picker_apply` stores it, within 0 to 1: black
/// takes it unless it is above grey, then `FLT_EPSILON` under it; grey takes it only
/// between black and white; white takes it unless it is below grey, then `FLT_EPSILON` over
/// it. No other bound, so a pick can bring a level closer than [`GAP`] to another.
pub fn picked(levels: [f32; 3], point: usize, mean: f32) -> [f32; 3] {
    let [mut black, mut grey, mut white] = levels;
    match point {
        0 => {
            black = if mean > grey {
                grey - f32::EPSILON
            } else {
                mean
            }
        }
        1 => {
            if mean >= black && mean <= white {
                grey = mean;
            }
        }
        _ => {
            white = if mean < grey {
                grey + f32::EPSILON
            } else {
                mean
            }
        }
    }
    [black, grey, white].map(|level| {
        if level.is_nan() {
            0.0
        } else {
            level.clamp(0.0, 1.0)
        }
    })
}

/// A tab's `[black, grey, white]` fitted to a region whose darkest tone is `min` and
/// brightest `max`, as darktable's `_auto_levels` sets them: black and white each held
/// within 0 to 1, grey halfway. `None` for a region with no range: white at or below black.
pub fn fitted(min: f32, max: f32) -> Option<[f32; 3]> {
    let [black, white] = [min, max].map(|tone| {
        if tone.is_nan() {
            0.0
        } else {
            tone.clamp(0.0, 1.0)
        }
    });
    (white > black).then(|| [black, (black + white) / 2.0, white])
}

/// Whether every value of `setup`'s instance in `every`, every control, is at its
/// default: its levels darktable's, and its norm, where it has one, luminance.
fn at_defaults(setup: &Setup, every: &ToolValues) -> bool {
    let levels = setup.tabs.iter().all(|tab| {
        (tab.levels.iter().zip(DEFAULTS)).all(|(id, default)| every.number(id) == Some(default))
    });
    levels && (!setup.norm || every.choice(PRESERVE) == Some(LUMINANCE))
}

/// `tab`'s black, grey and white in `values`, each its default where `values` lacks it.
fn levels_of(tab: &TabLevels, values: &Controls) -> [f32; 3] {
    let mut levels = DEFAULTS;
    for (level, id) in levels.iter_mut().zip(tab.levels) {
        if let Some(ControlValue::Number(value)) = values.get(id) {
            *level = *value;
        }
    }
    levels
}

/// A tab's `[black, grey, white]` once `levels[point]` is written, as darktable's handles
/// bound them: black at most white less twice [`GAP`], white at least black plus it, each
/// within 0 to 1, and grey within [`GAP`] of neither, at their middle where they are
/// closer than that, as only an imported edit holds them.
pub fn held(levels: [f32; 3], point: usize) -> [f32; 3] {
    let [mut black, mut grey, mut white] = levels;
    match point {
        0 => black = black.min(white - 2.0 * GAP).max(0.0),
        2 => white = white.max(black + 2.0 * GAP).min(1.0),
        _ => {}
    }
    let (low, high) = (black + GAP, white - GAP);
    grey = if low <= high {
        grey.clamp(low, high)
    } else {
        (black + white) / 2.0
    };
    [black, grey, white]
}

/// A tab's `[black, grey, white]` once the handle `handle`, 0 black, 1 grey and 2 white, is
/// moved to `to`, as darktable's graph moves it (`_rgblevels_move_handle`, `rgblevels.c`):
/// black and white move grey with them, keeping its place between them, `share` from black
/// to white as it was when the drag began, and stop where grey would come within [`GAP`] of
/// either; grey stops that far from both. `levels` are the levels as they stand, and
/// where `share` lies outside what [`GAP`] allows, as an imported edit's grey may, it is
/// brought inside. The result is held as [`held`] holds a level written.
pub fn moved(levels: [f32; 3], handle: usize, to: f32, share: f32) -> [f32; 3] {
    let [mut black, _, mut white] = levels;
    if !to.is_finite() || handle > 2 {
        return held(levels, handle.min(2));
    }
    // darktable divides by the share and by its complement, so neither may reach 0.
    let share = if share.is_finite() {
        share.clamp(GAP, 1.0 - GAP)
    } else {
        0.5
    };
    match handle {
        0 => {
            let most = (white - GAP / share)
                .min(1.0)
                .min((white * (1.0 - share) - GAP) / (1.0 - share));
            black = to.max(0.0).min(most).max(0.0);
        }
        2 => {
            let least = (GAP / share + black)
                .max(0.0)
                .max((black * (1.0 - share) + GAP) / (1.0 - share));
            white = to.max(least).min(1.0);
        }
        _ => return held([black, to, white], 1),
    }
    held([black, black + share * (white - black), white], handle)
}

/// Whether `param` of a stored `rgblevels` instance is one its setup reads (decision 51):
/// a linked instance reads its first channel's levels and its norm, an independent one
/// every channel's levels but not its norm. What it never reads renders nothing, and
/// Levels does not keep it.
pub fn read_by_setup(param: &str, stored: &ParamValues) -> bool {
    let linked = stored.get("autoscale") != Some(Value::Choice(INDEPENDENT));
    match param {
        "preserve_colors" => linked,
        _ if param.starts_with("levels_1_") || param.starts_with("levels_2_") => !linked,
        _ => true,
    }
}

#[cfg(test)]
mod tests;
