// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2010-2026  darktable developers (ported from src/iop/channelmixerrgb.c)
// Copyright (C) 2017-2023  darktable developers (ported from
// src/common/colorspaces_inline_conversions.h)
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

//! Colour Calibration (`docs/tools/colour-calibration.md`): darktable's color
//! calibration over two tabs, Adaptation and Mixer (decision 27).
//!
//! - **Adaptation,** darktable's CAT tab: unless the adaptation is none, the illuminant,
//!   the readout row and what the illuminant's type reads, as darktable's
//!   `_update_illuminants` shows them: an F or an LED source, a temperature, or a custom
//!   light's hue and chroma, a lossless view of its `x` and `y` ([`hue_chroma`]); then the
//!   adaptation, unavailable while the illuminant is as shot in camera or from White
//!   balance, which force CAT16 (decision 30); then gamut compression, Clip negative RGB
//!   from gamut, and the Picker group, closed at first: darktable's area colour mapping
//!   drawn as Exposure's picker settings are, its settings kept apart from the edit
//!   ([`crate::settings`]) and its closed title marked while Target is not Neutral
//!   ([`ProcessingTool::group_active`]).
//!   Choosing an illuminant, a source or a temperature writes the light's `x`, `y` and
//!   temperature, and editing hue or chroma its temperature, as darktable's `gui_changed`
//!   and `_illum_xy_callback` do ([`ProcessingTool::follow`]).
//! - **The readout row,** under Light: the light's colour, its correlated colour
//!   temperature with what models it, and the picker
//!   ([`ProcessingTool::readout`]). A pick sets the custom illuminant that maps the area
//!   to the Picker group's Target, darktable's `_auto_set_illuminant` in correction mode
//!   ([`ProcessingTool::pick`]); the group's Reference row has a picker of its own,
//!   darktable's measure mode, that hands back the L, h and c the area renders at.
//! - **Its auto adjust,** from the wand in its header (decisions 143 and 156): the compute
//!   `light_from_photo` over `temperature`'s readout `chroma_grid`, the one White
//!   balance's reads, the light the estimator finds along the daylight locus
//!   (`white_balance::estimated`) written as As shot in camera takes the camera's own
//!   light, then Daylight, Black body or Custom as `_check_if_close_to_daylight` describes
//!   it; not ready where the reading cannot come, as with White Balance off, or holds no
//!   grey, without a colour matrix, on a monochrome raw and with no adaptation
//!   ([`ProcessingTool::auto_adjust_ready`]). It
//!   excludes White Balance's, which sets the light too; it takes the light, so White
//!   balance is handed over with nothing more. The picker is not read.
//! - **Mixer,** darktable's R, G, B, Colourfulness, Brightness and Grey tabs as six
//!   collapsible groups, closed at first.
//! - **Red, Green and Blue:** the mixer's output rows, each From red, From green and From
//!   blue (darktable's Input R, G and B), −2 to 2, the identity by default, and Balanced
//!   (darktable's Normalise channels), which divides the row by its sum.
//! - **Colourfulness, Brightness and Black & white:** the same per input channel, 0 by
//!   default: colourfulness moves colours away from grey or towards it, brightness scales each
//!   pixel by its channels' weights, and any grey weight off 0 makes the photo grey.
//! - **Calibrate with a colour checker,** last on the Adaptation tab: darktable's settings
//!   for its colour checker, which no edit stores, drawn disabled until the colour checker
//!   is built.
//!
//! Each control is its darktable parameter as it is, so the tool has no transfer
//! function. It drives `channelmixerrgb`, which every colour raw runs (decision 27), and
//! owns every parameter of it. Its defaults are the operation's on every photo, As shot
//! on a colour raw, darktable's master's: from White Balance, the camera's own light
//! stored in `x` and `y`: a control at its default sets nothing, and the tool adds no
//! operation, so it has no first step.
//! darktable shows its saturation algorithm (`version`) only for an edit made with an
//! older one, which no Apertrust edit is, so the tool owns it with no control and leaves
//! it at version 3 (`docs/tools/README.md`, rule 12), and the colour checker's frame, which
//! the colour checker will set, unset.

use apertrust_base::settings::Choice;
use apertrust_color::adaptation::{NORM_MIN, chroma_adapt_pixel};
use apertrust_color::illuminants::{self, D50_XY, Illuminant, TEMPERATURE_RANGE};
use apertrust_color::light_estimate::LightEstimate;
use apertrust_color::{Adaptation, Mat3, WorkingProfile, apply, lab_to_xyz_d50, xyz_to_lab_d50};
use apertrust_plugin::{AppliedWhiteBalance, ImageContext, PlaceStats, ReadoutValue, Value};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    AutoAdjust, ChoiceStyle, Control, ControlKind, Coordinate, CursorDef, CursorDoes, CursorGroup,
    Curve, End, Excluded, Group, GroupKind, LineStart, Picker, PickerKind, ProcessingDefinition,
    ReadoutDef, Reset, Row, SettingRow, Slider, Space, Surface, Tab, TemperatureScale, ToolCursor,
    ToolDefinition, Track, Unit, View,
};
use crate::pick::{PickKeys, Picked, Reading, Readout, Shown};
use crate::processing::white_balance;
use crate::{
    Base, ControlValue, Controls, NoReading, Owned, ProcessingTool, Reason, Setting, ToolValues,
};

pub struct ColourCalibration;

/// The operation it drives.
const CHANNEL_MIXER: &str = "channelmixerrgb";

/// Why its auto adjust is not ready ([`ProcessingTool::auto_adjust_ready`]), beside the
/// reasons it shares with White Balance's (`white_balance::light_from_photo_ready`): the
/// reading cannot come, White Balance off or the mosaic over one binding; the reading
/// holds no grey to trust; the adaptation is none, which ignores the light.
pub const AUTO_ADJUST_NO_READING: &str = "tool-colour_calibration-auto_adjust-no_reading";
pub const AUTO_ADJUST_NO_NEUTRAL: &str = "tool-colour_calibration-auto_adjust-no_neutral";
pub const AUTO_ADJUST_NO_ADAPTATION: &str = "tool-colour_calibration-auto_adjust-no_adaptation";

/// Each of the Adaptation tab's controls and the `channelmixerrgb` parameter it sets, in
/// `gui_init`'s order. `x` and `y`, the stored light, have no rows of their own: hue and
/// chroma show them.
pub const CAT: [(&str, &str); 9] = [
    ("method", "adaptation"),
    ("light", "illuminant"),
    ("fluorescent_type", "illum_fluo"),
    ("led_type", "illum_led"),
    ("temperature", "temperature"),
    ("x", "x"),
    ("y", "y"),
    ("gamut_compression", "gamut"),
    ("clip_out_of_range_colours", "clip"),
];

/// Each mixer control and the `channelmixerrgb` parameter it sets, tab by tab: the three
/// input channels of a row, darktable's `<row>[0..2]`, then its Normalise channels.
pub const PARAMS: [(&str, &str); 24] = [
    ("red_from_red", "red_0"),
    ("red_from_green", "red_1"),
    ("red_from_blue", "red_2"),
    ("red_balanced", "normalize_R"),
    ("green_from_red", "green_0"),
    ("green_from_green", "green_1"),
    ("green_from_blue", "green_2"),
    ("green_balanced", "normalize_G"),
    ("blue_from_red", "blue_0"),
    ("blue_from_green", "blue_1"),
    ("blue_from_blue", "blue_2"),
    ("blue_balanced", "normalize_B"),
    ("colourfulness_red", "saturation_0"),
    ("colourfulness_green", "saturation_1"),
    ("colourfulness_blue", "saturation_2"),
    ("colourfulness_balanced", "normalize_sat"),
    ("brightness_red", "lightness_0"),
    ("brightness_green", "lightness_1"),
    ("brightness_blue", "lightness_2"),
    ("brightness_balanced", "normalize_light"),
    ("black_and_white_red", "grey_0"),
    ("black_and_white_green", "grey_1"),
    ("black_and_white_blue", "grey_2"),
    ("black_and_white_balanced", "normalize_grey"),
];

/// The parameters owned with no control: the colourfulness algorithm, left at
/// darktable's version 3, and the colour checker's frame, unset until the colour checker
/// sets it.
const FIXED: [&str; 10] = [
    "version",
    "checker_box_set",
    "checker_box_0",
    "checker_box_1",
    "checker_box_2",
    "checker_box_3",
    "checker_box_4",
    "checker_box_5",
    "checker_box_6",
    "checker_box_7",
];

/// The lossless view of a custom light: its hue and chroma.
pub const HUE_CHROMA: &str = "hue_chroma";

/// darktable's adaptations (`dt_adaptation_t`) as the page lists them, the wireframe's
/// order: Best (CAT16), the default, first, then darktable's.
pub const ADAPTATIONS: [&str; 5] = ["best", "classic", "original", "simple", "none"];

/// Each of [`ADAPTATIONS`] as darktable's `dt_adaptation_t`, the operation's choice by its
/// value.
pub const ADAPTATION_VALUES: [Adaptation; 5] = [
    Adaptation::Cat16,
    Adaptation::LinearBradford,
    Adaptation::FullBradford,
    Adaptation::Xyz,
    Adaptation::Rgb,
];

/// Every adaptation but none, with which darktable hides the illuminant and everything
/// that describes it (`_update_illuminants`).
const ADAPTING: [&str; 4] = ["classic", "best", "original", "simple"];

/// darktable's illuminants as its combobox lists them, those `dt_illuminant_t` describes:
/// the detection modes, which darktable compiles out, are not among them. From White
/// balance, master's "from the white balance module", is last, so version 1's indices
/// stand.
pub const ILLUMINANTS: [&str; 10] = [
    "no_correction",
    "tungsten",
    "daylight",
    "equal_energy",
    "fluorescent",
    "led",
    "black_body",
    "custom",
    "as_shot",
    "from_white_balance",
];

/// Each of [`ILLUMINANTS`] as darktable's `dt_illuminant_t`, the operation's choice by its
/// value.
pub const ILLUMINANT_VALUES: [Illuminant; 10] = [
    Illuminant::Pipe,
    Illuminant::A,
    Illuminant::D,
    Illuminant::E,
    Illuminant::F,
    Illuminant::Led,
    Illuminant::BlackBody,
    Illuminant::Custom,
    Illuminant::Camera,
    Illuminant::FromWhiteBalance,
];

/// darktable's fluorescent and LED lights (`dt_illuminant_fluo_t`, `dt_illuminant_led_t`),
/// by their values.
const FLUORESCENT: [&str; 12] = [
    "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12",
];
const LED: [&str; 9] = ["b1", "b2", "b3", "b4", "b5", "bh1", "rgb1", "v1", "v2"];

/// A choice, all of whose options are ported.
const fn choice(id: &'static str, options: &'static [&'static str], default: u32) -> Control {
    Control {
        id,
        kind: ControlKind::Choice {
            options,
            default,
            unported: &[],
        },
        unit: None,
        unported: false,
    }
}

/// One input channel's weight: darktable's `COLOR_MIN` to `COLOR_MAX`, the schema's range
/// for every row, shown with darktable's three digits.
const fn weight(id: &'static str, default: f32) -> Control {
    Control::number(id, (-2.0, 2.0), 0.01, default, None)
}

const fn normalise(id: &'static str) -> Control {
    Control::flag(id, false)
}

/// The controls, the Adaptation tab's then the mixer's. The Adaptation tab's defaults are
/// darktable's before it looks at the image, daylight at 5003 K under CAT16; a photo's are
/// the operation's for it ([`as_shot`]). The ranges are the operation's, darktable's but for
/// `x` and `y`, which darktable leaves unbounded and the operation bounds at the reach of
/// darktable's hue and chroma (decision 27). The steps are darktable's sliders'; `x` and
/// `y`, which no row shows, step by a ten-thousandth.
static CONTROLS: [Control; 33] = [
    choice("method", &ADAPTATIONS, 0),
    choice("light", &ILLUMINANTS, 2),
    choice("fluorescent_type", &FLUORESCENT, 2),
    choice("led_type", &LED, 4),
    Control::number(
        "temperature",
        TEMPERATURE_RANGE,
        1.0,
        5003.0,
        Some(Unit::Kelvin),
    ),
    Control::number("x", (-0.1, 1.2), 0.0001, 0.333, None),
    Control::number("y", (0.0001, 2.0), 0.0001, 0.333, None),
    Control::number("gamut_compression", (0.0, 12.0), 0.05, 1.0, None),
    Control::flag("clip_out_of_range_colours", true),
    weight("red_from_red", 1.0),
    weight("red_from_green", 0.0),
    weight("red_from_blue", 0.0),
    normalise("red_balanced"),
    weight("green_from_red", 0.0),
    weight("green_from_green", 1.0),
    weight("green_from_blue", 0.0),
    normalise("green_balanced"),
    weight("blue_from_red", 0.0),
    weight("blue_from_green", 0.0),
    weight("blue_from_blue", 1.0),
    normalise("blue_balanced"),
    weight("colourfulness_red", 0.0),
    weight("colourfulness_green", 0.0),
    weight("colourfulness_blue", 0.0),
    normalise("colourfulness_balanced"),
    weight("brightness_red", 0.0),
    weight("brightness_green", 0.0),
    weight("brightness_blue", 0.0),
    normalise("brightness_balanced"),
    weight("black_and_white_red", 0.0),
    weight("black_and_white_green", 0.0),
    weight("black_and_white_blue", 0.0),
    normalise("black_and_white_balanced"),
];

/// A custom light's hue and chroma, as darktable's `illum_x` and `illum_y` show it: a hue
/// from 0 to 360°, and a chroma from 0 to 300 %, `dt_bauhaus_slider_set_hard_max`'s, each
/// stepping by darktable's 1.
static VIEWS: [View; 1] = [View {
    id: HUE_CHROMA,
    controls: &["x", "y"],
    coordinates: &[
        Coordinate {
            id: "hue",
            min: 0.0,
            max: 360.0,
            step: 1.0,
            unit: Some(Unit::Degrees),
        },
        Coordinate {
            id: "chroma",
            min: 0.0,
            max: 300.0,
            step: 1.0,
            unit: Some(Unit::Percent),
        },
    ],
}];

/// A choice's row, as a list.
const fn list(control: &'static str) -> Row {
    Row::Choice {
        control,
        style: ChoiceStyle::List,
        end: &[],
    }
}

/// The Picker group (decision 27; `docs/tools/colour-calibration.md`, The Picker group),
/// darktable's area colour mapping drawn as Exposure's picker settings are (decision 88):
/// Target, what the readout row's picker makes of the area, the three sliders under it
/// while Colour is chosen, the reference row while Reference is, and whether the pick
/// allows for the Mixer, darktable's settings
/// (`darkroom/modules/channelmixerrgb/use_mixing`, `lightness`, `hue` and `chroma` in its
/// darktablerc) kept in settings as `tools.colour_calibration.<setting>`. Closed at first;
/// its dot shows while Target is not Neutral ([`ProcessingTool::group_active`]).
const PICKER_ROWS: Row = Row::Group(Group {
    id: PICKER_GROUP,
    kind: GroupKind::Collapsible,
    rows: &[
        Row::Setting(SettingRow {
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
        }),
        // darktable's three sliders, with its ranges, decimals and defaults, under Colour.
        Row::WhenSetting {
            setting: PICKER_TARGET,
            is: &["colour"],
            rows: &[
                Row::Setting(SettingRow {
                    id: TARGET_LIGHTNESS,
                    kind: ControlKind::Number {
                        min: 0.0,
                        max: 100.0,
                        step: 1.0,
                        default: TARGET_GREY[0],
                    },
                    decimals: 1,
                    track: Track::Lightness,
                    key: None,
                    words: None,
                    end: &[],
                }),
                Row::Setting(SettingRow {
                    id: TARGET_HUE,
                    kind: ControlKind::Number {
                        min: 0.0,
                        max: 360.0,
                        step: 1.0,
                        default: TARGET_GREY[2],
                    },
                    decimals: 1,
                    track: Track::Plain,
                    key: None,
                    words: None,
                    end: &[],
                }),
                Row::Setting(SettingRow {
                    id: TARGET_CHROMA,
                    kind: ControlKind::Number {
                        min: 0.0,
                        max: 128.0,
                        step: 1.0,
                        default: TARGET_GREY[1],
                    },
                    decimals: 1,
                    track: Track::Plain,
                    key: None,
                    words: None,
                    end: &[],
                }),
            ],
        },
        // An area measured by its own picker on any photo, kept with the photo's name.
        Row::WhenSetting {
            setting: PICKER_TARGET,
            is: &["reference"],
            rows: &[Row::Reference {
                picker: REFERENCE_PICKER.id,
                values: &[REFERENCE_LIGHTNESS, REFERENCE_HUE, REFERENCE_CHROMA],
                photo: REFERENCE_PHOTO,
            }],
        },
        Row::Setting(SettingRow {
            id: INCLUDE_THE_MIXER,
            kind: ControlKind::Bool { default: true },
            decimals: 0,
            track: Track::Plain,
            key: None,
            words: None,
            end: &[],
        }),
    ],
    ..Group::NONE
});

/// The Picker group and its settings, which the pickers read.
const PICKER_GROUP: &str = "picker";
const PICKER_TARGET: &str = "picker_target";
const INCLUDE_THE_MIXER: &str = "include_the_mixer";
const TARGET_LIGHTNESS: &str = "target_lightness";
const TARGET_HUE: &str = "target_hue";
const TARGET_CHROMA: &str = "target_chroma";
/// The reference's L, h and c, and the photo it was measured on: none until one is set.
const REFERENCE_LIGHTNESS: &str = "reference_lightness";
const REFERENCE_HUE: &str = "reference_hue";
const REFERENCE_CHROMA: &str = "reference_chroma";
const REFERENCE_PHOTO: &str = "reference_photo";

/// The target at its defaults, darktable's: L 50, C 0, h 0°, a middle grey.
const TARGET_GREY: [f32; 3] = [50.0, 0.0, 0.0];

/// Target's options, in the board's order.
const TARGETS: [&str; 3] = ["neutral", "colour", "reference"];

/// What the readout row's picker makes of the area picked, the setting
/// `tools.colour_calibration.picker_target` (decision 27).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PickerTarget {
    /// darktable's default target, L 50 % and chroma 0.
    #[default]
    Neutral,
    /// The L, h and c the settings `target_lightness`, `target_hue` and `target_chroma`
    /// hold.
    Colour,
    /// The L, h and c of an area measured by the reference's picker, on this photo or
    /// another, `reference_lightness`, `reference_hue` and `reference_chroma`.
    Reference,
}

impl PickerTarget {
    /// The option a setting's value names, Neutral where it names none.
    fn of(value: Option<&ControlValue>) -> Self {
        match value {
            Some(&ControlValue::Choice(at)) => Self::OPTIONS
                .get(at as usize)
                .map_or(Self::Neutral, |(target, _)| *target),
            _ => Self::Neutral,
        }
    }
}

impl Choice for PickerTarget {
    const OPTIONS: &'static [(Self, &'static str)] = &[
        (Self::Neutral, TARGETS[0]),
        (Self::Colour, TARGETS[1]),
        (Self::Reference, TARGETS[2]),
    ];
}

/// darktable's picker on the Adaptation tab (`dt_color_picker_new(self, DT_COLOR_PICKER_AREA,
/// NULL)`, `channelmixerrgb.c:4898`): an area of the operation's input, working RGB, whose
/// pick sets the custom illuminant that maps it to the Picker group's target, writing the
/// light and its temperature (darktable's correction mode; its measure mode is the
/// reference picker's). Its tooltip and its hint over the photo follow Target.
const PICKER: Picker = Picker {
    id: "light",
    operation: CHANNEL_MIXER,
    kind: PickerKind::Area,
    denoise: false,
    output: false,
    space: Space::Operation,
    keep: false,
    writes: &["light", "x", "y", "temperature"],
    settings: &[
        PICKER_TARGET,
        TARGET_LIGHTNESS,
        TARGET_HUE,
        TARGET_CHROMA,
        INCLUDE_THE_MIXER,
        REFERENCE_LIGHTNESS,
        REFERENCE_HUE,
        REFERENCE_CHROMA,
    ],
    words_by: Some(PICKER_TARGET),
    once: None,
    icon: None,
};

/// The reference row's picker (decision 27): an area of the operation's input, as the
/// readout row's, that writes no control. Its pick is darktable's measure mode's
/// arithmetic, and hands the target the area renders at back as the reference. It reads
/// whether the Mixer is included, as the correction toward the reference does; the
/// reference it hands back is never its input, so a change of the reference never picks
/// again.
const REFERENCE_PICKER: Picker = Picker {
    id: "reference",
    operation: CHANNEL_MIXER,
    kind: PickerKind::Area,
    denoise: false,
    output: false,
    space: Space::Operation,
    keep: false,
    writes: &[],
    settings: &[INCLUDE_THE_MIXER],
    words_by: None,
    once: None,
    icon: None,
};

/// Its picker cursor (decision 104; `docs/cursors.md`): the picker's second door, which
/// turns it on as its button does. No key: darktable's picker has none.
const CURSOR: ToolCursor = ToolCursor {
    cursor: CursorDef {
        id: "light",
        group: CursorGroup::Pick,
        icon: "pick-colour-calibration",
        key: None,
        order: 300,
        gestures: &[],
        surfaces: &[Surface::Viewer],
        options: &[],
    },
    does: CursorDoes::Mode(PICKER.id),
    unported: false,
};

/// darktable's readout row, `hbox(approx_cct, expand(illum_color), color_picker)`
/// (`channelmixerrgb.c:4884-4903`), as the wireframe draws it: the light's colour,
/// `_illuminant_color_draw`, a square before its correlated colour temperature and what
/// models it, `_update_approx_cct`, and the picker.
const READOUT: Row = Row::Line {
    start: LineStart::None,
    end: &[End::Picker(PICKER.id)],
    readouts: &[ReadoutDef {
        id: CCT,
        texts: &CCT_TEXTS,
        decimals: 0,
        swatch: true,
        mode: None,
    }],
};

/// The doubled state's warning under Light (decision 27), shown only in that state:
/// White Balance applied twice, while this tool adapts from a light of its own and White
/// balance's coefficients already balance the photo, with Show Tool opening White Balance,
/// whose own warning has Fix.
const DOUBLED: Row = Row::Line {
    start: LineStart::Warning(&[white_balance::APPLIED_TWICE]),
    readouts: &[],
    end: &[End::Show("white_balance")],
};

/// The readout's id and its texts: a light a daylight or a black body models at its
/// temperature, one neither models, and one with no temperature to give.
const CCT: &str = "cct";
const CCT_TEXTS: [&str; 4] = ["daylight", "black_body", "invalid", "undefined"];

/// The Adaptation tab, as the wireframe orders it over darktable's `gui_init` and
/// `_update_illuminants`: with any adaptation but none, the illuminant (Light), the doubled
/// state's warning while it holds, the readout row, then the F source for F, the LED source for LED, the temperature, its track over
/// 3000 to 7000 K, for daylight and Planckian, and hue and chroma, chroma's track over 0 to
/// 100 %, for custom; then the adaptation (Method), gamut compression, its track over 0 to
/// 4, clipping, the Picker group and the colour checker. A hue has no direction, so
/// its track has no fill, as darktable's `illum_x` has none. Light, the readout row (the
/// illuminant's colour, the CCT and the picker) and the light's rows are hidden with no
/// adaptation, as darktable's `_update_illuminants` hides them.
static CAT_TAB: [Row; 6] = [
    Row::When {
        control: "method",
        is: &ADAPTING,
        rows: &[
            list("light"),
            DOUBLED,
            READOUT,
            Row::When {
                control: "light",
                is: &["fluorescent"],
                rows: &[list("fluorescent_type")],
            },
            Row::When {
                control: "light",
                is: &["led"],
                rows: &[list("led_type")],
            },
            Row::When {
                control: "light",
                is: &["daylight", "black_body"],
                rows: &[Row::Slider(
                    Slider::new("temperature")
                        .curve(Curve::Temperature)
                        .track(Track::Temperature)
                        .decimals(0)
                        .soft(3000.0, 7000.0)
                        .mired_steps(),
                )],
            },
            Row::When {
                control: "light",
                is: &["custom"],
                rows: &[
                    Row::Slider(
                        Slider::new("hue")
                            .track(Track::IlluminantHue)
                            .decimals(1)
                            .no_fill(),
                    ),
                    Row::Slider(
                        Slider::new("chroma")
                            .track(Track::Saturation)
                            .decimals(1)
                            .soft(0.0, 100.0),
                    ),
                ],
            },
        ],
    },
    list("method"),
    Row::Slider(Slider::new("gamut_compression").decimals(2).soft(0.0, 4.0)),
    Row::Toggle {
        control: "clip_out_of_range_colours",
        end: &[],
    },
    PICKER_ROWS,
    CHECKER,
];

/// A mixer group's rows, as darktable's notebook page draws them: Input R, G and B, with
/// darktable's three digits and the page's soft range, then Normalise channels.
const fn page([r, g, b, n]: [&'static str; 4], soft: Option<(f32, f32)>) -> [Row; 4] {
    [
        input(r, soft),
        input(g, soft),
        input(b, soft),
        Row::Toggle {
            control: n,
            end: &[],
        },
    ]
}

/// One input channel's row.
const fn input(control: &'static str, soft: Option<(f32, f32)>) -> Row {
    Row::Slider(Slider {
        soft,
        ..Slider::new(control).decimals(3)
    })
}

/// darktable's soft ranges: none on the R, G and B pages, −1 to 1 on colourfulness and
/// brightness, 0 to 1 on grey.
static RED: [Row; 4] = page(
    [
        "red_from_red",
        "red_from_green",
        "red_from_blue",
        "red_balanced",
    ],
    None,
);
static GREEN: [Row; 4] = page(
    [
        "green_from_red",
        "green_from_green",
        "green_from_blue",
        "green_balanced",
    ],
    None,
);
static BLUE: [Row; 4] = page(
    [
        "blue_from_red",
        "blue_from_green",
        "blue_from_blue",
        "blue_balanced",
    ],
    None,
);
static COLOURFULNESS: [Row; 4] = page(
    [
        "colourfulness_red",
        "colourfulness_green",
        "colourfulness_blue",
        "colourfulness_balanced",
    ],
    Some((-1.0, 1.0)),
);
static BRIGHTNESS: [Row; 4] = page(
    [
        "brightness_red",
        "brightness_green",
        "brightness_blue",
        "brightness_balanced",
    ],
    Some((-1.0, 1.0)),
);
static GREY: [Row; 4] = page(
    [
        "black_and_white_red",
        "black_and_white_green",
        "black_and_white_blue",
        "black_and_white_balanced",
    ],
    Some((0.0, 1.0)),
);

/// A mixer group: darktable's notebook page, a collapsible group closed at first.
const fn mixer_group(id: &'static str, rows: &'static [Row]) -> Row {
    Row::Group(Group {
        id,
        kind: GroupKind::Collapsible,
        rows,
        ..Group::NONE
    })
}

/// The Mixer tab: darktable's R, G, B, Colourfulness, Brightness and Grey tabs, in its
/// order, as six collapsible groups.
static MIXER: [Row; 6] = [
    mixer_group("red", &RED),
    mixer_group("green", &GREEN),
    mixer_group("blue", &BLUE),
    mixer_group("colourfulness", &COLOURFULNESS),
    mixer_group("brightness", &BRIGHTNESS),
    mixer_group("black_and_white", &GREY),
];

/// darktable's colour checker charts (`gui_init`), in its order.
const CHARTS: [&str; 7] = [
    "xrite_24_2000",
    "xrite_24_2014",
    "spyder_24",
    "spyder_24_v2",
    "spyder_48",
    "spyder_48_v2",
    "spyder_photo",
];

/// What darktable's colour checker optimises for, in its order.
const OPTIMISATIONS: [&str; 8] = [
    "none",
    "neutral",
    "saturated",
    "skin",
    "foliage",
    "sky",
    "average_delta_e",
    "maximum_delta_e",
];

/// darktable's "calibrate with a color checker" section, under its notebook: the chart,
/// what the fit favours and how much of each patch is read, darktable's settings kept in
/// its darktablerc (`darkroom/modules/channelmixerrgb/colorchecker`, `optimization` and
/// `safety`), at their defaults there. Its ΔE readout and its Validate, Recompute and Accept
/// buttons, with the chart's frame on the photo, come with the colour checker.
const CHECKER: Row = Row::Group(Group {
    id: "calibrate_with_colour_checker",
    kind: GroupKind::Collapsible,
    rows: &[
        Row::Setting(SettingRow {
            id: "chart",
            kind: ControlKind::Choice {
                options: &CHARTS,
                default: 0,
                unported: &[],
            },
            decimals: 0,
            track: Track::Plain,
            key: None,
            words: None,
            end: &[],
        }),
        Row::Setting(SettingRow {
            id: "optimise_for",
            kind: ControlKind::Choice {
                options: &OPTIMISATIONS,
                default: 0,
                unported: &[],
            },
            decimals: 0,
            track: Track::Plain,
            key: None,
            words: None,
            end: &[],
        }),
        Row::Setting(SettingRow {
            id: "patch_scale",
            kind: ControlKind::Number {
                min: 0.0,
                max: 1.0,
                step: 0.01,
                default: 0.5,
            },
            decimals: 3,
            track: Track::Plain,
            key: None,
            words: None,
            end: &[],
        }),
    ],
    ..Group::NONE
});

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "colour_calibration",
        tabs: &[
            Tab {
                id: Some("adaptation"),
                rows: &CAT_TAB,
            },
            Tab {
                id: Some("mixer"),
                rows: &MIXER,
            },
        ],
        before: &[],
        after: &[],
        // The Method row is always a main control (decision 152, rule 7).
        main_controls: &[
            "method",
            "light",
            "fluorescent_type",
            "led_type",
            "temperature",
            "hue",
            "chroma",
            "black_and_white",
        ],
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
    // 2: darktable's master (decision 27), From White Balance among the illuminants and
    // the defaults.
    version: 2,
    // Background only until Phase 4's layers (`docs/tools/colour-calibration.md`).
    layers: false,
    // White Balance's compute, over the one count both read (decision 156).
    auto_adjust: Some(AutoAdjust::Compute(white_balance::LIGHT_FROM_PHOTO)),
    // White Balance sets the light too; this tool's auto adjust takes it, so nothing is
    // handed back (decision 143).
    auto_adjust_excludes: &[Excluded {
        tool: "white_balance",
        hand_back: None,
    }],
    switched: false,
    always_on: false,
    reads_stage: false,
    controls: &CONTROLS,
    preset_rows: &[],
    views: &VIEWS,
    pickers: &[PICKER, REFERENCE_PICKER],
    // darktable's `description()` in src/iop/channelmixerrgb.c at the reference release.
    facts: Some(Facts {
        purpose: Purpose::CorrectiveOrCreative,
        input: Line::LinearRgbSceneReferred,
        process: Line::LinearRgbOrXyz,
        output: Line::LinearRgbSceneReferred,
    }),
    // src/iop/channelmixerrgb.c's flags: `IOP_FLAGS_INCLUDE_IN_STYLES`, not `_UNSAFE_COPY`.
    copy_safe: true,
    in_styles: true,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    // White Balance's operation's, which this tool owns nothing of: its auto adjust
    // excludes White Balance's (decision 156).
    readouts: &[white_balance::LIGHT_READOUT],
};

/// Every parameter of `channelmixerrgb`: the Adaptation tab's, the mixer's, then those with no
/// control ([`FIXED`]).
static OWNS: [Owned; CAT.len() + PARAMS.len() + FIXED.len()] = owns();

const fn owns() -> [Owned; CAT.len() + PARAMS.len() + FIXED.len()] {
    let mut owns = [Owned::new(CHANNEL_MIXER, FIXED[0]); CAT.len() + PARAMS.len() + FIXED.len()];
    let mut i = 0;
    while i < CAT.len() {
        owns[i] = Owned::new(CHANNEL_MIXER, CAT[i].1);
        i += 1;
    }
    while i < CAT.len() + PARAMS.len() {
        owns[i] = Owned::new(CHANNEL_MIXER, PARAMS[i - CAT.len()].1);
        i += 1;
    }
    while i < owns.len() {
        owns[i] = Owned::new(CHANNEL_MIXER, FIXED[i - CAT.len() - PARAMS.len()]);
        i += 1;
    }
    owns
}

impl ProcessingTool for ColourCalibration {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    /// The definition's, but the Adaptation tab's light and adaptation are the photo's: As shot.
    fn defaults(&self, image: &ImageContext, _base: &Base) -> Controls {
        let mut defaults = DEFINITION.defaults();
        let shot = as_shot(image);
        let [x, y] = shot.xy;
        defaults.set("method", ControlValue::Choice(adaptation(shot.adaptation)));
        defaults.set("light", ControlValue::Choice(illuminant(shot.illuminant)));
        defaults.set("temperature", ControlValue::Number(shot.temperature));
        defaults.set("x", ControlValue::Number(x));
        defaults.set("y", ControlValue::Number(y));
        defaults
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    /// Version 1's values, every one kept as darktable's `legacy_params` from version 3
    /// copies them; but where they hold a light, `x` or `y`, or an adaptation, and no
    /// illuminant, the edit moved the temperature, the hue, the chroma or the adaptation at
    /// version 1's As shot, custom, D or Planckian, so it keeps that light as custom, where
    /// version 2's As shot, From White Balance, would ignore it and force CAT16.
    fn migrate(&self, from: u32, mut values: ToolValues) -> ToolValues {
        if from < 2
            && values.get("light").is_none()
            && ["x", "y", "method"]
                .iter()
                .any(|control| values.get(control).is_some())
        {
            values.set(
                "light",
                ControlValue::Choice(illuminant(Illuminant::Custom)),
            );
        }
        values
    }

    /// The parameters owned with no control, the last the tool owns (`FIXED`): `version`
    /// at darktable's version 3, and the colour checker's frame unset.
    fn fixed(&self) -> &'static [Owned] {
        &OWNS[OWNS.len() - FIXED.len()..]
    }

    /// The adaptation can change nothing while the illuminant is as shot in camera or from
    /// White Balance, which force CAT16, so darktable makes it insensitive then
    /// (`gui_changed`'s `gtk_widget_set_sensitive(g->adaptation, …)`, decision 30); it
    /// still takes a value, which those lights ignore. The readout row's picker, whose id
    /// is `light`, as Light's, is offered only where its row is, with an adaptation: with
    /// none, darktable's `_update_illuminants` hides it with the light, which that
    /// adaptation ignores.
    fn available(&self, control: &str, values: &Controls, _: &ImageContext) -> bool {
        match control {
            "method" => !forces_cat16(values),
            id if id == PICKER.id => adapts(values),
            _ => true,
        }
    }

    /// White Balance applied twice, as White Balance's own warning says it
    /// ([`white_balance::doubled`]).
    fn warning(&self, id: &str, _: &Controls, image: &ImageContext) -> bool {
        id == white_balance::APPLIED_TWICE && white_balance::doubled(image) == Some(id)
    }

    /// Each control off its default as its parameter, the value as it is, an illuminant and
    /// an adaptation by their darktable values: the operation already runs, so nothing else is needed, and
    /// nothing at all at the defaults.
    fn bind(&self, values: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        CAT.into_iter()
            .chain(PARAMS)
            .filter_map(|(control, param)| {
                let value = match values.get(control)? {
                    ControlValue::Number(value) => Value::Float(*value),
                    ControlValue::Bool(on) => Value::Bool(*on),
                    ControlValue::Choice(index) if control == "light" => {
                        let illuminant = ILLUMINANT_VALUES.get(*index as usize)?;
                        Value::Choice(illuminant.to_darktable() as u32)
                    }
                    ControlValue::Choice(index) if control == "method" => {
                        let adaptation = ADAPTATION_VALUES.get(*index as usize)?;
                        Value::Choice(adaptation.to_darktable() as u32)
                    }
                    ControlValue::Choice(index) => Value::Choice(*index),
                    ControlValue::Points(_) | ControlValue::Text(_) => return None,
                };
                Some(Setting::new(CHANNEL_MIXER, param, value))
            })
            .collect()
    }

    /// Hue and chroma of the light `x` and `y` hold; nothing else is read, the camera
    /// never, so the app shows a pending change as the session will.
    fn view(&self, view: &str, values: &Controls, _: &ImageContext) -> Option<Vec<f32>> {
        (view == HUE_CHROMA).then(|| {
            let light = [values.number("x"), values.number("y")].map(f64::from);
            hue_chroma(light).map(|c| c as f32).to_vec()
        })
    }

    /// The light hue and chroma give, as `x` and `y`: [`Self::view`]'s exact inverse, but
    /// for a rounding.
    fn unview(&self, view: &str, coordinates: &[f32], _: &ImageContext) -> Option<Controls> {
        let (HUE_CHROMA, &[hue, chroma]) = (view, coordinates) else {
            return None;
        };
        let [x, y] = from_hue_chroma([hue, chroma].map(f64::from));
        let mut values = Controls::new();
        values.set("x", ControlValue::Number(x as f32));
        values.set("y", ControlValue::Number(y as f32));
        Some(values)
    }

    /// darktable's `gui_changed` and `_illum_xy_callback`, which keep every control that
    /// describes the light describing the same one (decision 27):
    ///
    /// - choosing an illuminant, an F or LED source or a temperature writes `x` and `y` to
    ///   the light they describe (`illuminant_to_xy`), unless the illuminant is custom or
    ///   as shot in camera, and the temperature to the light's correlated colour
    ///   temperature (`_check_if_close_to_daylight`), unless it is daylight, Planckian or
    ///   as shot in camera;
    /// - choosing as shot in camera or from White Balance first writes `x` and `y` from
    ///   the camera or from White Balance, where the photo gives a light (From White
    ///   balance D50 where it gives none), at its temperature, and the adaptation to
    ///   CAT16, which both force;
    /// - editing `x` or `y`, which hue and chroma do, writes the temperature (`xy_to_CCT`,
    ///   `CCT_reverse_lookup` below 3000 K).
    ///
    /// darktable's memory of the last daylight and Planckian temperatures of its session
    /// is not mirrored (decision 27): choosing daylight or Planckian takes the stored
    /// temperature, the last light's. darktable also reads the camera's or White Balance's
    /// light again when as shot in camera or from White Balance is left; this has the
    /// values alone, which choosing it, or the defaults, set to that light, so leaving it
    /// keeps that light, as darktable's does, unless White Balance or a script moved it
    /// meanwhile. A temperature is held to its control's range,
    /// as the operation's defaults hold one, where darktable stores the correlated colour
    /// temperature whatever it is.
    fn follow(&self, control: &str, values: &Controls, image: &ImageContext) -> Controls {
        let Some(chosen) = ILLUMINANT_VALUES.get(values.choice("light") as usize) else {
            return Controls::new();
        };
        let mut xy = [values.number("x"), values.number("y")];
        let mut temperature = values.number("temperature");
        let mut writes = Controls::new();
        let mut write = |id: &'static str, value: ControlValue| {
            if id != control {
                writes.set(id, value);
            }
        };
        match control {
            "light" | "fluorescent_type" | "led_type" | "temperature" => {
                let derived = match chosen {
                    Illuminant::Camera => camera_light(image),
                    Illuminant::FromWhiteBalance => Some(white_balance_light(image)),
                    _ => None,
                };
                if control == "light" && forces_cat16(values) {
                    if let Some(light) = derived {
                        xy = light;
                        write("x", ControlValue::Number(xy[0]));
                        write("y", ControlValue::Number(xy[1]));
                    }
                    temperature = daylight_temperature(xy).unwrap_or(temperature);
                    write("temperature", ControlValue::Number(temperature));
                    write(
                        "method",
                        ControlValue::Choice(adaptation(Adaptation::Cat16)),
                    );
                }
                if !matches!(
                    chosen,
                    Illuminant::Custom | Illuminant::Camera | Illuminant::FromWhiteBalance
                ) {
                    let fluorescent = values.choice("fluorescent_type") as usize;
                    let led = values.choice("led_type") as usize;
                    if let Some(light) =
                        illuminants::illuminant_to_xy(*chosen, temperature, fluorescent, led, None)
                    {
                        xy = light;
                        write("x", ControlValue::Number(xy[0]));
                        write("y", ControlValue::Number(xy[1]));
                    }
                }
                let described = matches!(
                    chosen,
                    Illuminant::D
                        | Illuminant::BlackBody
                        | Illuminant::Camera
                        | Illuminant::FromWhiteBalance
                );
                if let (false, Some(temperature)) = (described, daylight_temperature(xy)) {
                    write("temperature", ControlValue::Number(temperature));
                }
            }
            "x" | "y" => {
                if let Some(temperature) = light_temperature(xy) {
                    write("temperature", ControlValue::Number(temperature));
                }
            }
            _ => {}
        }
        writes
    }

    /// darktable's readout row (`_update_approx_cct`, `_illuminant_color_draw`): the light
    /// the values describe, as `light` gives it, its correlated colour temperature and
    /// model as `_check_if_close_to_daylight` gives them, "CCT: N K" with daylight, black
    /// body or invalid between 1667 and 25000 K, else undefined, and its colour,
    /// `illuminant_xy_to_RGB`.
    fn readout(
        &self,
        readout: &str,
        values: &Controls,
        image: &ImageContext,
        _reading: Option<&PlaceStats>,
    ) -> Option<Readout> {
        if readout != CCT {
            return None;
        }
        let [x, y] = light(values, image);
        let (temperature, model) = illuminants::closest_cct_model(x, y);
        let (min, max) = TEMPERATURE_RANGE;
        let (text, value) = if temperature > min && temperature < max {
            let text = match model {
                Illuminant::D => "daylight",
                Illuminant::BlackBody => "black_body",
                _ => "invalid",
            };
            (text, Some(temperature))
        } else {
            ("undefined", None)
        };
        Some(Readout {
            text,
            value,
            swatch: Some(illuminants::illuminant_xy_to_rgb([x, y])),
        })
    }

    /// The closed Picker group shows its dot while Target is not Neutral, darktable's
    /// "(active)" (decision 27).
    fn group_active(&self, group: &str, settings: &[(&str, ControlValue)]) -> bool {
        let setting = settings.iter().find(|(id, _)| *id == PICKER_TARGET);
        group == PICKER_GROUP
            && PickerTarget::of(setting.map(|(_, value)| value)) != PickerTarget::Neutral
    }

    /// The readout row's picker is not ready while Target holds Reference and no reference
    /// is set; the reference's own picker always is (decision 27).
    fn picker_ready(&self, picker: &str, settings: &[(&str, ControlValue)]) -> bool {
        let target = Target::of(settings);
        picker != PICKER.id || target.kind != PickerTarget::Reference || target.lch.is_some()
    }

    /// darktable's `_auto_set_illuminant` (`channelmixerrgb.c:4556-4808`), on the area's
    /// mean at the operation's input, working RGB, through the working profile to XYZ D50:
    ///
    /// - **the readout row's picker,** darktable's correction mode: the custom illuminant
    ///   whose adaptation maps the area to the target's chromaticity, keeping its
    ///   luminance: the target's LCh to XYZ at Y 1, through the mixer's pseudo-inverse
    ///   with Include the Mixer on, then the illuminant's cone response
    ///   `D50 · LMS / LMS_target`, written as `x`, `y` and `temperature` as
    ///   `_check_if_close_to_daylight` gives it, unbounded by darktable, which the session
    ///   holds to the controls' ranges. The target is Neutral's (50, 0, 0°), Colour's
    ///   Lightness, Hue and Chroma, or the reference's L, h and c; with none set, nothing
    ///   written, the picker not being ready
    ///   ([`ProcessingTool::picker_ready`]);
    /// - **the reference row's picker,** `reference`, darktable's measure mode: no control,
    ///   and the L, h and c the area renders at ([`Shown::settings`]), through the light
    ///   the values describe, adapted as the operation adapts it ([`chroma_adapt_pixel`])
    ///   and, with Include the Mixer, mixed, each held to its setting's range as darktable's
    ///   sliders hold them, handed back as the reference.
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
        let xyz = apply(&WorkingProfile::linear_rec2020().rgb_to_xyz_d50, [r, g, b]);
        let mut shown = Shown::default();
        let target = Target::of(settings);
        let mix = mixer(values);
        let adaptation = *ADAPTATION_VALUES.get(values.choice("method") as usize)?;
        let mut writes = Controls::new();
        if picker == REFERENCE_PICKER.id {
            // As shot in camera and from White Balance adapt by CAT16
            // (`_check_if_close_to_daylight`).
            let adaptation = if forces_cat16(values) {
                Adaptation::Cat16
            } else {
                adaptation
            };
            let white = illuminants::illuminant_xy_to_xyz(light(values, image));
            let cone = apply(&adaptation.xyz_to_lms(), white);
            let p = (0.818155 / cone[2].max(NORM_MIN)).powf(0.0834);
            let mut out = chroma_adapt_pixel(xyz, cone, adaptation, p);
            if target.mixing {
                let lms = apply(&mix, apply(&adaptation.xyz_to_lms(), out));
                out = apply(&adaptation.lms_to_xyz(), lms);
            }
            let [l, c, h] = lch_of(xyz_to_lab_d50(out));
            shown.settings = vec![
                (
                    REFERENCE_LIGHTNESS,
                    ControlValue::Number(l.clamp(0.0, 100.0)),
                ),
                (REFERENCE_HUE, ControlValue::Number(h.clamp(0.0, 360.0))),
                (REFERENCE_CHROMA, ControlValue::Number(c.clamp(0.0, 128.0))),
            ];
            return Some(Picked { writes, shown });
        }
        let Some(wanted) = target.lch else {
            return Some(Picked { writes, shown });
        };
        let (to_lms, to_xyz) = (adaptation.xyz_to_lms(), adaptation.lms_to_xyz());
        let unit = |xyz: [f32; 3]| xyz.map(|c| c / xyz[1].max(NORM_MIN));
        let mut wanted = apply(&to_lms, unit(lab_to_xyz_d50(lab_of(wanted))));
        if target.mixing {
            let inverse = transpose(&illuminants::pseudoinverse(&mix));
            wanted = apply(&to_lms, unit(apply(&to_xyz, apply(&inverse, wanted))));
        }
        let input = apply(&to_lms, unit(xyz));
        let d50 = adaptation.d50();
        let cone: [f32; 3] = std::array::from_fn(|c| d50[c] * input[c] / wanted[c]);
        let [cx, cy, cz] = apply(&to_xyz, cone);
        let sum = (cx + cy + cz).max(NORM_MIN);
        let (x, y) = (cx / sum, cy / sum);
        let (temperature, _) = illuminants::closest_cct_model(x, y);
        writes.set(
            "light",
            ControlValue::Choice(illuminant(Illuminant::Custom)),
        );
        writes.set("x", ControlValue::Number(x));
        writes.set("y", ControlValue::Number(y));
        writes.set("temperature", ControlValue::Number(temperature));
        Some(Picked { writes, shown })
    }

    /// Its auto adjust, `light_from_photo` (decision 156): the light `chroma_grid`'s
    /// reading says the photo was taken under (`white_balance::estimated`, White
    /// balance's), its coefficients in camera RGB taken to this tool's light as As shot in
    /// camera takes the camera's own (`light_through`), then described as darktable hands
    /// its own detection's light to `_check_if_close_to_daylight` (`described`). The
    /// adaptation is left as it is; the Picker group's Target is the picker's alone. None
    /// where the reading holds no grey, the auto adjust is not ready
    /// ([`Self::auto_adjust_ready`]), or no usable light resolves.
    fn apply(
        &self,
        compute: &str,
        readings: &[(&str, &ReadoutValue)],
        _: &[(&str, f32)],
        values: &Controls,
        image: &ImageContext,
    ) -> Option<Controls> {
        if compute != white_balance::LIGHT_FROM_PHOTO || !adapts(values) {
            return None;
        }
        let LightEstimate::Estimate(light) = white_balance::estimated(readings, image)? else {
            return None;
        };
        described(light_through(light.coefficients.map(|c| c as f32), image)?)
    }

    /// White Balance's rule (`white_balance::light_from_photo_ready`), the no-grey reason
    /// this tool's own, and its own where the reading cannot come
    /// ([`AUTO_ADJUST_NO_READING`]): its run turns on no White Balance, so it never comes;
    /// and not with no adaptation, which ignores the light, as darktable's
    /// `_update_illuminants` hides it then ([`AUTO_ADJUST_NO_ADAPTATION`]). It reads no
    /// Target.
    fn auto_adjust_ready(
        &self,
        values: &Controls,
        image: &ImageContext,
        _: &[(&str, ControlValue)],
        readings: &[(&str, Result<&ReadoutValue, NoReading>)],
    ) -> Result<(), Reason> {
        let no_reading = |_| Some(AUTO_ADJUST_NO_READING);
        white_balance::light_from_photo_ready(image, readings, AUTO_ADJUST_NO_NEUTRAL, no_reading)?;
        if adapts(values) {
            Ok(())
        } else {
            Err(Reason(AUTO_ADJUST_NO_ADAPTATION))
        }
    }
}

/// What the Picker group's settings hold, as the client sent them: each at darktable's
/// default where it sent none.
struct Target {
    kind: PickerTarget,
    mixing: bool,
    /// The target's L, C and h, h in degrees, as the target gives them: Neutral's, Colour's
    /// or the reference's, none for a Reference with none set.
    lch: Option<[f32; 3]>,
}

impl Target {
    fn of(settings: &[(&str, ControlValue)]) -> Target {
        let setting = |id: &str| settings.iter().find(|(s, _)| *s == id).map(|(_, v)| v);
        let number = |id: &str| match setting(id) {
            Some(&ControlValue::Number(value)) => Some(value),
            _ => None,
        };
        let kind = PickerTarget::of(setting(PICKER_TARGET));
        let or = |id: &str, default: f32| number(id).unwrap_or(default);
        let lch = match kind {
            PickerTarget::Neutral => Some(TARGET_GREY),
            PickerTarget::Colour => Some([
                or(TARGET_LIGHTNESS, TARGET_GREY[0]),
                or(TARGET_CHROMA, TARGET_GREY[1]),
                or(TARGET_HUE, TARGET_GREY[2]),
            ]),
            // Set together: all three or none.
            PickerTarget::Reference => {
                let found = [REFERENCE_LIGHTNESS, REFERENCE_CHROMA, REFERENCE_HUE].map(number);
                found
                    .iter()
                    .all(Option::is_some)
                    .then(|| found.map(Option::unwrap_or_default))
            }
        };
        Target {
            kind,
            mixing: !matches!(setting(INCLUDE_THE_MIXER), Some(&ControlValue::Bool(false))),
            lch,
        }
    }
}

/// Whether the values hold an adaptation, any but none, with which darktable shows the
/// illuminant and everything that describes it (`_update_illuminants`).
fn adapts(values: &Controls) -> bool {
    ADAPTATIONS
        .get(values.choice("method") as usize)
        .is_some_and(|option| ADAPTING.contains(option))
}

/// Whether the values' illuminant is one darktable derives from multipliers, as shot in
/// camera or from White Balance, for which it forces CAT16.
fn forces_cat16(values: &Controls) -> bool {
    matches!(
        ILLUMINANT_VALUES.get(values.choice("light") as usize),
        Some(Illuminant::Camera | Illuminant::FromWhiteBalance)
    )
}

/// The light the values describe, as darktable's `illuminant_to_xy` gives it: a standard
/// illuminant's, the stored `x` and `y` for custom, for as shot in camera the camera's
/// light as the follow writes take it ([`camera_light`]), and from White Balance the
/// light of what White Balance applied ([`white_balance_light`]).
fn light(values: &Controls, image: &ImageContext) -> [f32; 2] {
    let stored = [values.number("x"), values.number("y")];
    let Some(chosen) = ILLUMINANT_VALUES.get(values.choice("light") as usize) else {
        return stored;
    };
    if *chosen == Illuminant::FromWhiteBalance {
        return white_balance_light(image);
    }
    illuminants::illuminant_to_xy(
        *chosen,
        values.number("temperature"),
        values.choice("fluorescent_type") as usize,
        values.choice("led_type") as usize,
        camera_light(image),
    )
    .unwrap_or(stored)
}

/// The mixer as darktable's picker builds it (`channelmixerrgb.c:4591-4611`): rows R, G
/// and B of Input R, G and B, each divided by `max(NORM_MIN, sum)` where its Normalise
/// channels is on.
fn mixer(values: &Controls) -> Mat3 {
    let row = |[r, g, b, normalise]: [&str; 4]| {
        let weights = [r, g, b].map(|control| values.number(control));
        let norm = if values.flag(normalise) {
            (weights[0] + weights[1] + weights[2]).max(NORM_MIN)
        } else {
            1.0
        };
        weights.map(|w| w / norm)
    };
    [
        row([
            "red_from_red",
            "red_from_green",
            "red_from_blue",
            "red_balanced",
        ]),
        row([
            "green_from_red",
            "green_from_green",
            "green_from_blue",
            "green_balanced",
        ]),
        row([
            "blue_from_red",
            "blue_from_green",
            "blue_from_blue",
            "blue_balanced",
        ]),
    ]
}

fn transpose(m: &Mat3) -> Mat3 {
    std::array::from_fn(|r| std::array::from_fn(|c| m[c][r]))
}

/// darktable `dt_Lab_2_LCH`, its hue in degrees: a turn's share times 360, a negative
/// angle taken from a whole turn.
fn lch_of([l, a, b]: [f32; 3]) -> [f32; 3] {
    let angle = b.atan2(a);
    let turn = std::f32::consts::TAU;
    let hue = if angle > 0.0 {
        angle / turn
    } else {
        1.0 - angle.abs() / turn
    };
    [l, a.hypot(b), hue * 360.0]
}

/// darktable `dt_LCH_2_Lab`, of a hue in degrees.
fn lab_of([l, c, h]: [f32; 3]) -> [f32; 3] {
    let angle = std::f32::consts::TAU * (h / 360.0);
    [l, angle.cos() * c, angle.sin() * c]
}

/// An adaptation as its control's option.
fn adaptation(adaptation: Adaptation) -> u32 {
    ADAPTATION_VALUES
        .iter()
        .position(|&listed| listed == adaptation)
        .expect("every adaptation is listed") as u32
}

/// An illuminant as its control's option. The defaults and the follow writes give only
/// those darktable lists.
fn illuminant(illuminant: Illuminant) -> u32 {
    ILLUMINANT_VALUES
        .iter()
        .position(|&listed| listed == illuminant)
        .expect("an illuminant darktable lists") as u32
}

/// The Adaptation tab's parameters an unedited photo renders with.
#[derive(Debug, Clone, Copy, PartialEq)]
struct AsShot {
    illuminant: Illuminant,
    xy: [f32; 2],
    temperature: f32,
    adaptation: Adaptation,
}

/// As shot: colour calibration's defaults for the photo (`docs/ports/channelmixerrgb.md`,
/// Defaults), darktable's master's `reload_defaults`. This crate cannot call the
/// operation's `image_defaults`, so this restates it; the tool's tests hold the two equal,
/// bit for bit.
///
/// - A colour raw: in `x` and `y` the light its as-shot multipliers neutralise
///   ([`as_shot_light`]), at its correlated colour temperature, under CAT16, from White
///   balance; where it records no light under a camera matrix, darktable's stored 0.333,
///   0.333 described as `_check_if_close_to_daylight` describes it: daylight or Planckian
///   at its correlated colour temperature where either lies within 0.005 of it in
///   darktable's UCS, custom otherwise.
/// - A monochrome raw: the pipeline's own illuminant without adaptation, darktable's plain
///   channel mixer.
/// - Any other image: darktable's defaults before it looks at the image, daylight at
///   5003 K under CAT16.
fn as_shot(image: &ImageContext) -> AsShot {
    let unedited = AsShot {
        illuminant: Illuminant::D,
        xy: [0.333, 0.333],
        temperature: 5003.0,
        adaptation: Adaptation::Cat16,
    };
    let Some(camera) = &image.camera else {
        return unedited;
    };
    if camera.cfa.is_none() {
        return AsShot {
            illuminant: Illuminant::Pipe,
            adaptation: Adaptation::Rgb,
            ..unedited
        };
    }
    let (min, max) = TEMPERATURE_RANGE;
    let light = as_shot_light(image);
    let xy = light.unwrap_or(unedited.xy);
    let (temperature, model) = illuminants::closest_cct_model(xy[0], xy[1]);
    AsShot {
        illuminant: if light.is_some() {
            Illuminant::FromWhiteBalance
        } else {
            model
        },
        xy,
        temperature: temperature.clamp(min, max),
        adaptation: Adaptation::Cat16,
    }
}

/// What a colour raw's lights need, restating the operation's `camera_white`: its XYZ to
/// camera matrix, its as-shot multipliers, and what White Balance applied
/// ([`camera_applied`]). None on a photo without a camera matrix or as-shot multipliers,
/// or that is no colour raw.
fn camera_white(image: &ImageContext) -> Option<(Mat3, [f32; 3], AppliedWhiteBalance)> {
    let (matrix, applied) = camera_applied(image)?;
    let &[r, g, b, ..] = image.camera.as_ref()?.white_balance.as_deref()? else {
        return None;
    };
    Some((matrix, [r, g, b], applied))
}

/// A colour raw's XYZ to camera matrix and what White Balance applied, darktable's
/// `pipe->wb`, which the session puts in the tools' image context (decision 27), with the
/// camera's D65 coefficients from the matrix. None on a photo without a camera matrix, or
/// that is no colour raw.
fn camera_applied(image: &ImageContext) -> Option<(Mat3, AppliedWhiteBalance)> {
    let camera = image.camera.as_ref()?;
    camera.cfa.as_ref()?;
    let matrix = camera.xyz_to_camera?;
    let applied = AppliedWhiteBalance {
        d65: apertrust_color::daylight_multipliers(&matrix),
        ..image.applied_white_balance
    };
    Some((matrix, applied))
}

/// The light a colour raw's as-shot white balance neutralises at the camera's reference,
/// as colour calibration's defaults take it: darktable's
/// `find_illuminant_xy_from_as_shot_coeffs` with no correction. None where
/// [`camera_white`] is, or where its multipliers are not normal or give no usable light.
fn as_shot_light(image: &ImageContext) -> Option<[f32; 2]> {
    let (matrix, as_shot, _) = camera_white(image)?;
    illuminants::as_shot_illuminant_xy(&matrix, as_shot, [1.0; 3])
}

/// As shot in camera's light, as the follow writes and the readout take it: darktable's
/// `find_illuminant_xy_from_as_shot_coeffs` with the correction ratios of what White
/// balance applied (`_get_d65_correction_ratios`). None where [`camera_white`] is, or
/// where no usable light resolves.
fn camera_light(image: &ImageContext) -> Option<[f32; 2]> {
    let (_, as_shot, _) = camera_white(image)?;
    light_through(as_shot, image)
}

/// The light a colour raw's multipliers `coefficients` neutralise, as As shot in camera
/// takes the camera's own and auto adjust the estimate's (decision 156): darktable's
/// `find_illuminant_xy_from_as_shot_coeffs` with the correction ratios of what White
/// balance applied (`_get_d65_correction_ratios`), so the light written depends on what
/// White Balance applies, as From White Balance's does, while the light it describes in
/// camera RGB does not. None where [`camera_applied`] is, or where no usable light
/// resolves.
fn light_through(coefficients: [f32; 3], image: &ImageContext) -> Option<[f32; 2]> {
    let (matrix, applied) = camera_applied(image)?;
    illuminants::as_shot_illuminant_xy(&matrix, coefficients, applied.d65_correction_ratios())
}

/// The light `[x, y]` as its controls, as darktable's `_check_if_close_to_daylight`
/// describes a light its detection found: Daylight or Black body at its correlated colour
/// temperature where either model there lies within 0.005 of it in darktable's UCS, `x`
/// and `y` then that model's, as choosing it writes them ([`ProcessingTool::follow`]);
/// otherwise Custom with its `x` and `y`. The temperature is held to its control's range;
/// none where darktable's fit gives no number.
fn described([x, y]: [f32; 2]) -> Option<Controls> {
    let (t, model) = illuminants::closest_cct_model(x, y);
    let temperature = within(t)?;
    let [x, y] = match model {
        Illuminant::D | Illuminant::BlackBody => {
            illuminants::illuminant_to_xy(model, temperature, 0, 0, None)?
        }
        _ => [x, y],
    };
    let mut writes = Controls::new();
    writes.set("light", ControlValue::Choice(illuminant(model)));
    writes.set("x", ControlValue::Number(x));
    writes.set("y", ControlValue::Number(y));
    writes.set("temperature", ControlValue::Number(temperature));
    Some(writes)
}

/// From White Balance's light, darktable's `_illuminant_xy_from_wb_or_D50`, as the
/// readout, the measure pick and the follow writes take it: the light the coefficients
/// White Balance applied neutralise, or D50 where none resolves.
fn white_balance_light(image: &ImageContext) -> [f32; 2] {
    camera_white(image)
        .and_then(|(matrix, as_shot, applied)| {
            illuminants::white_balance_illuminant_xy(
                &matrix,
                as_shot,
                &illuminants::AppliedCoefficients {
                    coefficients: applied.coefficients,
                    d65: applied.d65,
                    prepared: applied.prepared(),
                },
            )
        })
        .unwrap_or(D50_XY)
}

/// `_check_if_close_to_daylight`'s correlated colour temperature of a light, held to the
/// temperature's range; none where darktable's fit gives no number.
fn daylight_temperature([x, y]: [f32; 2]) -> Option<f32> {
    within(illuminants::closest_cct_model(x, y).0)
}

/// `_illum_xy_callback`'s: `xy_to_CCT`, or below 3000 K, where its fit fails,
/// `CCT_reverse_lookup`, held to the temperature's range.
fn light_temperature([x, y]: [f32; 2]) -> Option<f32> {
    let temperature = illuminants::xy_to_cct(x, y);
    within(if temperature < 3000.0 {
        illuminants::cct_reverse_lookup(x, y)
    } else {
        temperature
    })
}

/// A temperature held to the control's range, as the operation's defaults hold one; none
/// for NaN.
fn within(temperature: f32) -> Option<f32> {
    let (min, max) = TEMPERATURE_RANGE;
    (!temperature.is_nan()).then(|| temperature.clamp(min, max))
}

// The view's maths, in f64 so each inverts the other to f32's rounding.

/// darktable's D50 in CIE 1976 u′v′ (`dt_xyY_to_Luv`).
const D50_UV: [f64; 2] = [0.20915914598542354, 0.488075320769787];

/// u* and v* per unit of u′ and v′ at L* 100, which an illuminant at Y = 1 has: 13 L*.
const LUV: f64 = 1300.0;

/// Hue, in degrees from 0 to 360, and chroma of a light, as darktable's CAT tab shows a
/// custom illuminant (`dt_xyY_to_Lch` of x, y at Y = 1): CIE LCh(uv) around D50. A light
/// at D50 has no hue, which reads 0.
pub fn hue_chroma([x, y]: [f64; 2]) -> [f64; 2] {
    let denominator = -2.0 * x + 12.0 * y + 3.0;
    let u = LUV * (4.0 * x / denominator - D50_UV[0]);
    let v = LUV * (9.0 * y / denominator - D50_UV[1]);
    let hue = v.atan2(u).to_degrees();
    [if hue < 0.0 { hue + 360.0 } else { hue }, u.hypot(v)]
}

/// The light for a hue and a chroma: [`hue_chroma`]'s inverse (`dt_Lch_to_xyY`).
pub fn from_hue_chroma([hue, chroma]: [f64; 2]) -> [f64; 2] {
    let (sin, cos) = hue.to_radians().sin_cos();
    let u = chroma * cos / LUV + D50_UV[0];
    let v = chroma * sin / LUV + D50_UV[1];
    let denominator = 6.0 * u - 16.0 * v + 12.0;
    [9.0 * u / denominator, 4.0 * v / denominator]
}

#[cfg(test)]
mod tests;
