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

//! Colour balance (`docs/tools/colour-balance.md`): darktable's color balance rgb as the
//! user edits with it, a darktable tool with a page of Apertrust's own (decisions 131 and
//! 138): two tabs, Master and Colour grading, and under both an options group, Tonal
//! ranges, in photographers' words.
//!
//! - **Master:** Vibrance, Chroma, Saturation and Brightness; By tone, a collapsible group of
//!   the three grading sections, each for the shadows, mid-tones and highlights; Hue shift
//!   and contrast, a collapsible group.
//! - **Colour grading:** the four wheels, Global, Shadows, Mid-tones and Highlights, shown as
//!   colour wheels, the selected wheel's plain group under them, or as the four plain
//!   groups of Luminance, Hue and Chroma sliders on darktable's tracks, Chroma's following
//!   its Hue, by the Show as switch, opening in the wheels.
//! - **Tonal ranges:** an options group, last under both tabs and closed at first, with Fit
//!   white point, a wand, on its header; the saturation formula, darktable UCS by default and
//!   JzAzBz darktable's other (decision 22); darktable's graph of the three ranges' weights,
//!   then their fall-offs and centre, each with its Show eye, the views `shadows`,
//!   `mid_tones` and `highlights`; White and pivot, the white point and the contrast pivot.
//!
//! Each control is one `colorbalancergb` parameter, shown as darktable's slider shows it:
//! its percentages as percentages, so the binding divides them by 100, and its degrees
//! and EV as they are. It is switched (decision 32), as darktable leaves color balance rgb off
//! on a new photo: off, it renders nothing; any write of a control turns it on, with
//! darktable's defaults for the others, until its reset turns it off, `colorbalancergb`
//! planned while it is on. Its first step, on at its defaults, brings the operation's
//! gamut mapping, as darktable's does.
//!
//! Its six pickers are darktable's, on the four hues and the two fulcrums, White point and
//! Contrast pivot: a wheel's hue and chroma from an area, the opposite hue unless Ctrl is
//! held, the white point from its maximum's luminance and the contrast pivot from its
//! mean's ([`ColourBalance::pick`]). A seventh, Fit white point, is White point's picker
//! declared one-shot, read over the whole photo, a wand on Tonal ranges' header (decision
//! 138).

use apertrust_color::colour_balance::conventional_hue;
use apertrust_color::{WorkingProfile, XYZ_D50_TO_D65_CAT16, apply, xyz_to_ych, ych_hue};
use apertrust_plugin::{ImageContext, Value};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    ButtonIcon, ChoiceStyle, Control, ControlKind, CursorDef, CursorDoes, CursorGroup, End, Face,
    Group, GroupKind, MenuEntry, MenuItem, OpensIn, Picker, PickerKind, Place,
    ProcessingDefinition, Reset, Row, SHOW_AS_SLIDERS, Section, ShowAsTab, Slider, Space, Surface,
    Tab, ToolCursor, ToolDefinition, Track, Unit, ViewEnd, Widget,
};
use crate::pick::{PickKeys, Picked, Reading, Shown};
use crate::{
    Base, ControlValue, Controls, Owned, ProcessingTool, Setting, ToolValues, switched_from,
};

pub struct ColourBalance;

/// The operation it drives.
const COLOR_BALANCE: &str = "colorbalancergb";

/// The saturation formula's control, its options as the operation's choices, and its
/// default: darktable UCS, as darktable's new instance has it (decision 22).
pub const FORMULA: &str = "saturation_formula";
pub const FORMULAS: [&str; 2] = ["jzazbz", "ucs_22"];
pub const UCS: u32 = 1;

/// The Show eyes, its `View` end items (decision 138): its operation's view of each tonal
/// range, darktable's mask display, the photo over a checkerboard by the range's weight.
pub const SHOW_SHADOWS: &str = "shadows";
pub const SHOW_MID_TONES: &str = "mid_tones";
pub const SHOW_HIGHLIGHTS: &str = "highlights";

/// A number control's parameter, and what the control shows of it: the parameter times
/// `scale`, 100 where darktable's slider shows a percentage, 1 for degrees and EV.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parameter {
    pub control: &'static str,
    pub param: &'static str,
    pub scale: f32,
}

const fn percent(control: &'static str, param: &'static str) -> Parameter {
    Parameter {
        control,
        param,
        scale: 100.0,
    }
}

const fn plain(control: &'static str, param: &'static str) -> Parameter {
    Parameter {
        control,
        param,
        scale: 1.0,
    }
}

/// Every number control's parameter, darktable's name for it: the control is the label's
/// snake_case words (decision 136), so `shadows_luminance` for `shadows_Y`.
pub static PARAMETERS: [Parameter; 32] = [
    plain("hue_shift", "hue_angle"),
    percent("vibrance", "vibrance"),
    percent("contrast", "contrast"),
    percent("chroma", "chroma_global"),
    percent("chroma_shadows", "chroma_shadows"),
    percent("chroma_mid_tones", "chroma_midtones"),
    percent("chroma_highlights", "chroma_highlights"),
    percent("saturation", "saturation_global"),
    percent("saturation_shadows", "saturation_shadows"),
    percent("saturation_mid_tones", "saturation_midtones"),
    percent("saturation_highlights", "saturation_highlights"),
    percent("brightness", "brilliance_global"),
    percent("brightness_shadows", "brilliance_shadows"),
    percent("brightness_mid_tones", "brilliance_midtones"),
    percent("brightness_highlights", "brilliance_highlights"),
    percent("global_luminance", "global_Y"),
    plain("global_hue", "global_H"),
    percent("global_chroma", "global_C"),
    percent("shadows_luminance", "shadows_Y"),
    plain("shadows_hue", "shadows_H"),
    percent("shadows_chroma", "shadows_C"),
    percent("highlights_luminance", "highlights_Y"),
    plain("highlights_hue", "highlights_H"),
    percent("highlights_chroma", "highlights_C"),
    percent("mid_tones_luminance", "midtones_Y"),
    plain("mid_tones_hue", "midtones_H"),
    percent("mid_tones_chroma", "midtones_C"),
    percent("shadows_fall_off", "shadows_weight"),
    percent("mid_tones_centre", "mask_grey_fulcrum"),
    percent("highlights_fall_off", "highlights_weight"),
    plain("white_point", "white_fulcrum"),
    percent("contrast_pivot", "grey_fulcrum"),
];

/// A percentage from −100 % to +100 %, darktable's default 0: darktable's −1 to 1.
const fn signed(id: &'static str, step: f32) -> Control {
    Control::number(id, (-100.0, 100.0), step, 0.0, Some(Unit::Percent))
}

/// A wheel's hue, 0° to 360°, darktable's default 0.
const fn wheel_hue(id: &'static str) -> Control {
    Control::number(id, (0.0, 360.0), 1.0, 0.0, Some(Unit::Degrees))
}

/// A wheel's chroma, 0 % to 100 %, darktable's default 0.
const fn wheel_chroma(id: &'static str, step: f32) -> Control {
    Control::number(id, (0.0, 100.0), step, 0.0, Some(Unit::Percent))
}

/// darktable's fulcrums' default, 18.45 % of Yrg luminance.
const FULCRUM: f32 = 18.45;

/// darktable's hard ranges are the controls', in the units its sliders show; its soft
/// ranges are the rows' (`Slider::soft`). Each step is darktable's, what its slider steps
/// by over its soft range, which a key steps by here.
static CONTROLS: [Control; 33] = [
    Control::number("hue_shift", (-180.0, 180.0), 1.0, 0.0, Some(Unit::Degrees)),
    signed("vibrance", 0.5),
    signed("contrast", 0.5),
    signed("chroma", 0.5),
    signed("chroma_shadows", 1.0),
    signed("chroma_mid_tones", 1.0),
    signed("chroma_highlights", 1.0),
    signed("saturation", 1.0),
    signed("saturation_shadows", 1.0),
    signed("saturation_mid_tones", 1.0),
    signed("saturation_highlights", 1.0),
    signed("brightness", 1.0),
    signed("brightness_shadows", 1.0),
    signed("brightness_mid_tones", 1.0),
    signed("brightness_highlights", 1.0),
    signed("global_luminance", 0.05),
    wheel_hue("global_hue"),
    wheel_chroma("global_chroma", 0.01),
    signed("shadows_luminance", 1.0),
    wheel_hue("shadows_hue"),
    wheel_chroma("shadows_chroma", 0.5),
    signed("highlights_luminance", 0.5),
    wheel_hue("highlights_hue"),
    wheel_chroma("highlights_chroma", 0.1),
    signed("mid_tones_luminance", 0.1),
    wheel_hue("mid_tones_hue"),
    wheel_chroma("mid_tones_chroma", 0.1),
    Control {
        id: FORMULA,
        kind: ControlKind::Choice {
            options: &FORMULAS,
            default: UCS,
            unported: &[],
        },
        unit: None,
        unported: false,
    },
    Control::number(
        "shadows_fall_off",
        (0.0, 300.0),
        1.0,
        100.0,
        Some(Unit::Percent),
    ),
    Control::number(
        "mid_tones_centre",
        (0.0, 100.0),
        1.0,
        FULCRUM,
        Some(Unit::Percent),
    ),
    Control::number(
        "highlights_fall_off",
        (0.0, 300.0),
        1.0,
        100.0,
        Some(Unit::Percent),
    ),
    Control::number("white_point", (-16.0, 16.0), 0.01, 0.0, Some(Unit::Ev)),
    Control::number(
        "contrast_pivot",
        (0.0, 100.0),
        0.5,
        FULCRUM,
        Some(Unit::Percent),
    ),
];

/// The Colour grading tab, which offers Show as.
const COLOUR_GRADING: &str = "colour_grading";

/// The colour wheels' controls, in tone order, Global, Shadows, Mid-tones and Highlights,
/// each wheel's Luminance, Hue and Chroma (`Widget::ColourWheels`).
pub const WHEELS: [&str; 12] = [
    "global_luminance",
    "global_hue",
    "global_chroma",
    "shadows_luminance",
    "shadows_hue",
    "shadows_chroma",
    "mid_tones_luminance",
    "mid_tones_hue",
    "mid_tones_chroma",
    "highlights_luminance",
    "highlights_hue",
    "highlights_chroma",
];

/// A wheel's luminance, on darktable's track from black to white, over its soft range.
const fn luminance_row(control: &'static str, (min, max): (f32, f32)) -> Row {
    Row::Slider(Slider::new(control).track(Track::Luminance).soft(min, max))
}

/// A wheel's hue, on darktable's track of the hues (`Track::YrgHue`), unfilled, with
/// darktable's picker `picker`.
const fn hue_row(control: &'static str) -> Row {
    Row::Slider(
        Slider::new(control)
            .track(Track::YrgHue)
            .no_fill()
            .end(End::Picker(control)),
    )
}

/// A tonal range's fall-off or centre, with the eye that shows the range, `view`.
const fn shown_row(control: &'static str, view: &'static str) -> Row {
    Row::Slider(Slider::new(control).end(End::View(ViewEnd {
        id: view,
        operation: COLOR_BALANCE,
    })))
}

/// The white point or the contrast pivot, with darktable's picker of its name, over its
/// soft range.
const fn picker_row(control: &'static str, (min, max): (f32, f32)) -> Row {
    Row::Slider(
        Slider::new(control)
            .end(End::Picker(control))
            .soft(min, max),
    )
}

/// Fit white point's picker (decision 138): White point's, read once over the whole photo.
const FIT_WHITE_POINT: &str = "fit_white_point";

/// darktable's pickers (`DT_COLOR_PICKER_AREA`, each on a slider): a wheel's hue and
/// chroma from the area, the opposite hue unless Ctrl is held, and the white point from
/// its maximum's luminance and the contrast pivot from its mean's; then Fit white point,
/// the white point's declared one-shot, its button a wand on the Tonal ranges group's header.
static PICKERS: [Picker; 7] = [
    picker("global_hue", &["global_hue", "global_chroma"]),
    picker("shadows_hue", &["shadows_hue", "shadows_chroma"]),
    picker("mid_tones_hue", &["mid_tones_hue", "mid_tones_chroma"]),
    picker("highlights_hue", &["highlights_hue", "highlights_chroma"]),
    picker("white_point", &["white_point"]),
    picker("contrast_pivot", &["contrast_pivot"]),
    Picker {
        once: Some(Face::Icon(ButtonIcon::Wand)),
        icon: None,
        ..picker(FIT_WHITE_POINT, &["white_point"])
    },
];

/// darktable's `pipe_RGB_to_Ych` (`colorbalancergb.c:1261-1275`): working RGB, linear
/// Rec2020 as the operation reads it, to XYZ D50 through the working profile, to D65 by
/// CAT16, then Ych.
fn ych_of([r, g, b, _]: [f32; 4]) -> [f32; 4] {
    let xyz = apply(&WorkingProfile::linear_rec2020().rgb_to_xyz_d50, [r, g, b]);
    xyz_to_ych(apply(&XYZ_D50_TO_D65_CAT16, xyz))
}

/// A hue picker's hue of Ych `ych`, darktable's: its angle in the GUI's degrees, the
/// opposite unless `command` is held (`colorbalancergb.c:1288-1290`), from −150° to 390°.
fn picked_hue(ych: [f32; 4], command: bool) -> f32 {
    let hue = conventional_hue(ych_hue(ych));
    if command { hue } else { hue + 180.0 }
}

/// `value` of `control`'s parameter as the control shows it: a percentage times 100.
fn shown(control: &str, value: f32) -> ControlValue {
    let scale = PARAMETERS
        .iter()
        .find(|p| p.control == control)
        .map_or(1.0, |p| p.scale);
    ControlValue::Number(value * scale)
}

/// An area picker of the tool's input writing `writes`.
const fn picker(id: &'static str, writes: &'static [&'static str]) -> Picker {
    Picker {
        id,
        operation: COLOR_BALANCE,
        kind: PickerKind::Area,
        denoise: false,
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

/// A wheel's hue picker's cursor (decision 104; `docs/cursors.md`), named for its picker
/// and placed `order` in Pick: the picker's second door, which turns it on as its quad
/// does. No key, as darktable's pickers have none. Each has an icon of its own, the pipette
/// with a disc whose fill says the tones; the white point's and the contrast pivot's, in
/// Tonal ranges, get no cursor.
const fn hue_cursor(picker: &'static str, icon: &'static str, order: u16) -> ToolCursor {
    ToolCursor {
        cursor: CursorDef {
            id: picker,
            group: CursorGroup::Pick,
            icon,
            key: None,
            order,
            gestures: &[],
            surfaces: &[Surface::Viewer],
            options: &[],
        },
        does: CursorDoes::Mode(picker),
        unported: false,
    }
}

/// The four hue pickers' cursors, in tone order (Global, Shadows, Mid-tones, Highlights),
/// after Colour calibration's.
static CURSORS: [ToolCursor; 4] = [
    hue_cursor("global_hue", "pick-colour-balance-global", 400),
    hue_cursor("shadows_hue", "pick-colour-balance-shadows", 500),
    hue_cursor("mid_tones_hue", "pick-colour-balance-mid-tones", 600),
    hue_cursor("highlights_hue", "pick-colour-balance-highlights", 700),
];

/// A wheel's chroma, on darktable's track of its chroma at the hue its Hue `hue` holds,
/// over its soft range.
const fn chroma_row(control: &'static str, hue: &'static str, (min, max): (f32, f32)) -> Row {
    Row::Slider(
        Slider::new(control)
            .track(Track::Chroma { hue })
            .soft(min, max),
    )
}

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "colour_balance",
        tabs: &[
            // What most edits need: the photo's colour as a whole, the per-tone rows and
            // the rarer controls behind two collapsible groups (decision 138).
            Tab {
                id: Some("master"),
                rows: &[
                    Row::soft_slider("vibrance", -50.0, 50.0),
                    Row::soft_slider("chroma", -50.0, 50.0),
                    Row::slider("saturation"),
                    Row::slider("brightness"),
                    Row::Group(Group {
                        id: "by_tone",
                        kind: GroupKind::Collapsible,
                        rows: &[
                            Row::Group(Group {
                                id: "chroma",
                                kind: GroupKind::Plain,
                                rows: &[
                                    Row::slider("chroma_shadows"),
                                    Row::slider("chroma_mid_tones"),
                                    Row::slider("chroma_highlights"),
                                ],
                                ..Group::NONE
                            }),
                            Row::Group(Group {
                                id: "saturation",
                                kind: GroupKind::Plain,
                                rows: &[
                                    Row::slider("saturation_shadows"),
                                    Row::slider("saturation_mid_tones"),
                                    Row::slider("saturation_highlights"),
                                ],
                                ..Group::NONE
                            }),
                            Row::Group(Group {
                                id: "brightness",
                                kind: GroupKind::Plain,
                                rows: &[
                                    Row::slider("brightness_shadows"),
                                    Row::slider("brightness_mid_tones"),
                                    Row::slider("brightness_highlights"),
                                ],
                                ..Group::NONE
                            }),
                        ],
                        ..Group::NONE
                    }),
                    Row::Group(Group {
                        id: "hue_shift_and_contrast",
                        kind: GroupKind::Collapsible,
                        rows: &[
                            Row::slider("hue_shift"),
                            Row::soft_slider("contrast", -50.0, 50.0),
                        ],
                        ..Group::NONE
                    }),
                ],
            },
            // The four wheels, in tone order, as darktable's sliders or as the colour
            // wheels over the same controls (decisions 31 and 138): `show_as` lists the tab,
            // opening in the wheels, which show the selected wheel's plain group under them.
            Tab {
                id: Some(COLOUR_GRADING),
                rows: &[
                    Row::Custom {
                        widget: Widget::ColourWheels,
                        controls: &WHEELS,
                    },
                    Row::Group(Group {
                        id: "global",
                        kind: GroupKind::Plain,
                        rows: &[
                            luminance_row("global_luminance", (-5.0, 5.0)),
                            hue_row("global_hue"),
                            chroma_row("global_chroma", "global_hue", (0.0, 1.0)),
                        ],
                        ..Group::NONE
                    }),
                    Row::Group(Group {
                        id: "shadows",
                        kind: GroupKind::Plain,
                        rows: &[
                            // darktable sets the shadows' soft range to the whole range.
                            luminance_row("shadows_luminance", (-100.0, 100.0)),
                            hue_row("shadows_hue"),
                            chroma_row("shadows_chroma", "shadows_hue", (0.0, 50.0)),
                        ],
                        ..Group::NONE
                    }),
                    Row::Group(Group {
                        id: "mid_tones",
                        kind: GroupKind::Plain,
                        rows: &[
                            luminance_row("mid_tones_luminance", (-25.0, 25.0)),
                            hue_row("mid_tones_hue"),
                            chroma_row("mid_tones_chroma", "mid_tones_hue", (0.0, 10.0)),
                        ],
                        ..Group::NONE
                    }),
                    Row::Group(Group {
                        id: "highlights",
                        kind: GroupKind::Plain,
                        rows: &[
                            luminance_row("highlights_luminance", (-50.0, 50.0)),
                            hue_row("highlights_hue"),
                            chroma_row("highlights_chroma", "highlights_hue", (0.0, 20.0)),
                        ],
                        ..Group::NONE
                    }),
                ],
            },
        ],
        before: &[],
        // The tool's own set-up rather than an edit (decision 100): which tones each range
        // covers, how saturation is told, where white and the pivot sit, an options group,
        // last under both tabs and closed at first, as the tool works at its defaults. Fit
        // white point, a wand, is on its header, so it works with the group closed.
        after: &[Row::Group(Group {
            id: "tonal_ranges",
            kind: GroupKind::Options,
            rows: &[
                Row::Choice {
                    control: FORMULA,
                    style: ChoiceStyle::List,
                    end: &[],
                },
                // darktable's graph of the three ranges first, over the three rows that set
                // them, each with its eye, darktable's show-mask quad.
                Row::Custom {
                    widget: Widget::TonalRanges,
                    controls: &[
                        "shadows_fall_off",
                        "mid_tones_centre",
                        "highlights_fall_off",
                    ],
                },
                shown_row("shadows_fall_off", SHOW_SHADOWS),
                shown_row("mid_tones_centre", SHOW_MID_TONES),
                shown_row("highlights_fall_off", SHOW_HIGHLIGHTS),
                Row::Group(Group {
                    id: "white_and_pivot",
                    kind: GroupKind::Plain,
                    rows: &[
                        picker_row("white_point", (-2.0, 2.0)),
                        picker_row("contrast_pivot", (10.0, 50.0)),
                    ],
                    ..Group::NONE
                }),
            ],
            ends: &[End::Picker(FIT_WHITE_POINT)],
        })],
        main_controls: &["vibrance", "saturation", "colour_wheels"],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        // Show as Sliders, checked while Colour grading shows its sliders (decision 138).
        menus: &[MenuItem {
            place: Place::Options,
            section: Section::EDIT,
            order: 200,
            entry: MenuEntry::Action(SHOW_AS_SLIDERS),
        }],
        header: &[],
        toolbar: &[],
        cursors: &CURSORS,
        well: &[],
        shortcuts: &[],
        lives: crate::Lives::ToolsPanel,
    },
    version: 2,
    layers: true,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: true,
    always_on: false,
    reads_stage: false,
    controls: &CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &PICKERS,
    // darktable's `description()` in src/iop/colorbalancergb.c at the reference release.
    facts: Some(Facts {
        purpose: Purpose::CorrectiveOrCreative,
        input: Line::LinearRgbSceneReferred,
        process: Line::NonLinearRgb,
        output: Line::NonLinearRgbSceneReferred,
    }),
    // src/iop/colorbalancergb.c's flags: `IOP_FLAGS_INCLUDE_IN_STYLES`, not `_UNSAFE_COPY`.
    copy_safe: true,
    in_styles: true,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[ShowAsTab {
        tab: COLOUR_GRADING,
        opens_in: OpensIn::Second,
    }],
    readouts: &[],
};

/// Every parameter of `colorbalancergb`: the tool is darktable's and owns them all.
static OWNS: [Owned; 33] = owns();

const fn owns() -> [Owned; 33] {
    let mut owns = [Owned::new(COLOR_BALANCE, FORMULA); 33];
    let mut i = 0;
    while i < PARAMETERS.len() {
        owns[i] = Owned::new(COLOR_BALANCE, PARAMETERS[i].param);
        i += 1;
    }
    owns
}

impl ProcessingTool for ColourBalance {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    /// Each control off its default sets its parameter, a percentage over 100; the
    /// formula sets the operation's choice of the same index.
    fn bind(&self, values: &ToolValues, _image: &ImageContext, _base: &Base) -> Vec<Setting> {
        let mut settings: Vec<Setting> = PARAMETERS
            .iter()
            .filter_map(|p| {
                let value = values.number(p.control)?;
                Some(Setting::new(
                    COLOR_BALANCE,
                    p.param,
                    Value::Float(value / p.scale),
                ))
            })
            .collect();
        if let Some(formula) = values.choice(FORMULA) {
            settings.push(Setting::new(COLOR_BALANCE, FORMULA, Value::Choice(formula)));
        }
        settings
    }

    /// Version 1 planned `colorbalancergb` while a control was off its default, darktable's then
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

    /// darktable's `color_picker_apply` (`colorbalancergb.c:1278-1338`), on the area's
    /// mean and each channel's maximum at the operation's input, working RGB, each in Ych
    /// (`pipe_RGB_to_Ych`), in the controls' units:
    ///
    /// - **a hue picker** writes its wheel's hue, the area's opposite, or its own with Ctrl
    ///   (Cmd on the Mac) held, from −150° to 390° as darktable's, which the session wraps
    ///   onto 0° to 360°, the same angle; and its chroma, the mean's c times its Y;
    /// - **White point,** and Fit white point over the whole photo, `log2` of the
    ///   maximum's Y, in EV, not finite for a black maximum, which the session leaves out;
    /// - **Contrast pivot** the mean's Y.
    ///
    /// darktable bounds none of them: the session holds them to their controls' ranges.
    /// darktable's `gui_changed` after it repaints the chroma tracks alone, so nothing more
    /// is written, and nothing is shown.
    fn pick(
        &self,
        picker: &str,
        reading: &Reading,
        _values: &Controls,
        _image: &ImageContext,
        _settings: &[(&str, ControlValue)],
        _channel: Option<&str>,
        _last: Option<&Reading>,
        keys: PickKeys,
    ) -> Option<Picked> {
        let declared = PICKERS.iter().find(|p| p.id == picker)?;
        let mean = ych_of(reading.input.mean);
        let mut writes = Controls::new();
        match declared.writes {
            ["white_point"] => {
                let max = ych_of(reading.input.max);
                writes.set("white_point", shown("white_point", max[0].log2()));
            }
            ["contrast_pivot"] => writes.set("contrast_pivot", shown("contrast_pivot", mean[0])),
            [hue, chroma] => {
                writes.set(hue, shown(hue, picked_hue(mean, keys.command)));
                writes.set(chroma, shown(chroma, mean[1] * mean[0]));
            }
            _ => return None,
        }
        Some(Picked {
            writes,
            shown: Shown::default(),
        })
    }
}

#[cfg(test)]
mod tests;
