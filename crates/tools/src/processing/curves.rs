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

//! Curves (`docs/tools/curves.md`; decisions 135 and 140): darktable's rgb curve with a
//! page of Apertrust's own, five curves on five tabs applied at once, before the tone
//! mapper at darktable's place (decision 22), or right after it, as its Works on chooses
//! (decision 151).
//!
//! - **Luma, RGB, Red, Green and Blue:** each tab one of darktable's rgb curve setups, run
//!   as `rgbcurve`'s instances 0 (Luma: linked, preserving colours), 1 (RGB: linked,
//!   preserving none) and 2 (Red, Green and Blue: independent channels), in that order.
//! - **Each curve's points** are stored whole, its ends among them, which start at the
//!   corners and move like the rest (decision 31): `rgbcurve`'s nodes, unchanged.
//! - **Options:** first Works on ([`WORKS_ON`]), a control of the tool alone (decision
//!   126): Captured light, the default, runs the three instances at darktable's place,
//!   working 42, and Final tones at `rgbcurve`'s second slot, working 46.2, right after the
//!   tone mapper, all three together ([`ProcessingTool::second_slot`], decision 151); its
//!   header's tooltip says what it chooses ([`ProcessingTool::works_on`]). Then each tab's
//!   Curve shape, its curve's `curve_type`, and each instance's Middle grey in the centre,
//!   `compensate_middle_grey`, which turned on or off moves its instance's points to the
//!   new scale ([`ProcessingTool::follow`]), as darktable's `gui_changed` does, so the
//!   photo does not change.
//! - **Preserve colours** is Luma's instance's norm, kept with no row (decision 126).
//! - **Point and Area,** its pickers, read the shown tab's tone at the input of its
//!   instance, at its place whether or not it runs (decision 140): the working space's
//!   luminance on Luma and RGB, the channel on Red, Green and Blue. Each selects the curve
//!   point at that tone, or adds one there on the curve as it renders.
//! - **The histograms behind the curve,** `rgbcurve`'s [`HISTOGRAM`] readout, one reading
//!   at the tool's input, the input of its first instance planned, whatever the tab shown
//!   (decision 140) and wherever it runs (decision 151): red, green, blue and luminance on both of the curves' axes, linear and
//!   middle grey compensated, each tab drawing its own of them on its instance's axis
//!   ([`histograms`]).
//!
//! It is switched (decision 32), as darktable leaves rgb curve off on a new photo. On,
//! Luma's instance runs at every value it holds, `rgbcurve`'s own defaults while all are
//! untouched; RGB's and Red, Green and Blue's only while one of their values is off its
//! default (decision 140).

use apertrust_color::WorkingProfile;
use apertrust_color::curve::{self, Interpolation, Knot};
use apertrust_plugin::{ImageContext, ParamValues, Value};

use crate::about::{Facts, Line, Purpose, WorksOn};
use crate::definition::{
    ButtonIcon, ChoiceStyle, Control, ControlKind, End, Group, GroupKind, LineStart, MAX_POINTS,
    MIN_GAP, OperationReadout, Picker, PickerKind, ProcessingDefinition, Reset, Row, Space, Tab,
    ToolDefinition, Widget, points_hold,
};
use crate::mapping::{self, Map, Mapping, Params, Unbound};
use crate::pick::{CurveMark, PickKeys, Picked, Reading, Shown};
use crate::{Base, ControlValue, Controls, Owned, ProcessingTool, Setting, ToolValues};

pub struct Curves;

/// The operation it drives.
const RGB_CURVE: &str = "rgbcurve";

/// The curves, one a tab.
pub const LUMA: &str = "luma";
pub const RGB: &str = "rgb";
pub const RED: &str = "red";
pub const GREEN: &str = "green";
pub const BLUE: &str = "blue";

/// Each tab's Curve shape.
pub const LUMA_SHAPE: &str = "luma_curve_shape";
pub const RGB_SHAPE: &str = "rgb_curve_shape";
pub const RED_SHAPE: &str = "red_curve_shape";
pub const GREEN_SHAPE: &str = "green_curve_shape";
pub const BLUE_SHAPE: &str = "blue_curve_shape";

/// Each instance's Middle grey in the centre, Red, Green and Blue sharing one.
pub const LUMA_MIDDLE_GREY: &str = "luma_middle_grey_in_centre";
pub const RGB_MIDDLE_GREY: &str = "rgb_middle_grey_in_centre";
pub const CHANNELS_MIDDLE_GREY: &str = "channels_middle_grey_in_centre";

/// Luma's norm, kept with no row (decision 126).
pub const PRESERVE: &str = "preserve_colours";

/// Works on, a control of the tool alone (decision 151): where all three instances run.
pub const WORKS_ON: &str = "works_on";

/// Works on's options: Captured light, before the tone mapper at darktable's place, and
/// Final tones, right after it at `rgbcurve`'s second slot.
pub const PLACES: [&str; 2] = ["captured_light", "final_tones"];

/// Works on's default, Captured light, and Final tones.
pub const CAPTURED_LIGHT: u32 = 0;
pub const FINAL_TONES: u32 = 1;

/// `rgbcurve`'s readout of its input, by its id: red, green, blue and luminance on linear
/// axes, then the same middle grey compensated (decision 19), read at the tool's input
/// (decision 140).
pub const HISTOGRAM: &str = "input_histogram";

/// A curve's default: its two ends at the corners.
pub const CORNERS: [[f32; 2]; 2] = [[0.0, 0.0], [1.0, 1.0]];

/// Curve shape's options, by `rgbcurve`'s `curve_type`: cubic spline, centripetal spline
/// and monotonic spline, in darktable's words.
pub const SHAPES: [&str; 3] = ["smooth", "balanced", "no_overshoot"];

/// Curve shape's default, No overshoot, darktable's monotonic spline.
pub const NO_OVERSHOOT: u32 = 2;

/// Curve shape's options against `curve_type`: each option's index is its value.
const SHAPE_VALUES: [(&str, u32); 3] = [("smooth", 0), ("balanced", 1), ("no_overshoot", 2)];

/// Preserve colours' options, luminance first as the default, by `rgbcurve`'s names for
/// its norms (`docs/ports/rgbcurve.md`, Parameters). `rgbcurve`'s `none` is RGB's setup.
pub const NORMS: [&str; 6] = [
    "luminance",
    "max_rgb",
    "average_rgb",
    "sum_rgb",
    "norm_rgb",
    "basic_power",
];

/// Preserve colours' default, [`NORMS`]'s luminance.
pub const LUMINANCE: u32 = 0;

/// Preserve colours' options against `preserve_colors`.
const NORM_VALUES: [(&str, u32); 6] = [
    ("luminance", 1),
    ("max_rgb", 2),
    ("average_rgb", 3),
    ("sum_rgb", 4),
    ("norm_rgb", 5),
    ("basic_power", 6),
];

/// `rgbcurve`'s `curve_autoscale` linked and independent, and `preserve_colors` none.
const LINKED: u32 = 0;
const INDEPENDENT: u32 = 1;
const NONE: u32 = 0;

/// One of the tool's three instances of `rgbcurve` (decision 140): its number, its
/// curves (each with its Curve shape, in `rgbcurve`'s curve order) and its Middle grey
/// in the centre.
struct Setup {
    instance: u32,
    curves: &'static [(&'static str, &'static str)],
    middle_grey: &'static str,
}

/// Luma's, RGB's and Red, Green and Blue's setups, in the order they run.
const SETUPS: [Setup; 3] = [
    Setup {
        instance: 0,
        curves: &[(LUMA, LUMA_SHAPE)],
        middle_grey: LUMA_MIDDLE_GREY,
    },
    Setup {
        instance: 1,
        curves: &[(RGB, RGB_SHAPE)],
        middle_grey: RGB_MIDDLE_GREY,
    },
    Setup {
        instance: 2,
        curves: &[(RED, RED_SHAPE), (GREEN, GREEN_SHAPE), (BLUE, BLUE_SHAPE)],
        middle_grey: CHANNELS_MIDDLE_GREY,
    },
];

/// A tab: its curve's row.
macro_rules! curve_tab {
    ($curve:expr) => {
        Tab {
            id: Some($curve),
            rows: &[Row::Custom {
                widget: Widget::Curve,
                controls: &[$curve],
            }],
        }
    };
}

/// A tab's Options: its Curve shape and its instance's Middle grey in the centre, shown
/// while the tab is chosen.
macro_rules! options {
    ($tab:expr, $shape:expr, $middle_grey:expr) => {
        Row::WhenTab {
            tab: $tab,
            rows: &[
                Row::Choice {
                    control: $shape,
                    style: ChoiceStyle::List,
                    end: &[],
                },
                Row::Toggle {
                    control: $middle_grey,
                    end: &[],
                },
            ],
        }
    };
}

/// The line under the curve: the Input and Output readout, then Point and Area at its end.
const PICKERS: Row = Row::Line {
    start: LineStart::CurveReadout,
    readouts: &[],
    end: &[End::Picker(POINT), End::Picker(AREA)],
};

/// The pickers: the two modes of darktable's "show color" picker, each a picker of one
/// kind (decision 105), reading the shown tab's tone ([`Curves::tone`]) at its instance
/// ([`Curves::picker_instance`]), writing the curve whose point they add.
pub const POINT: &str = "point";
pub const AREA: &str = "area";

const fn picker(id: &'static str, kind: PickerKind, icon: Option<ButtonIcon>) -> Picker {
    Picker {
        id,
        operation: RGB_CURVE,
        kind,
        denoise: false,
        output: false,
        space: Space::Tone,
        // As darktable's: on while the curve is worked, its point dragged after a pick.
        keep: true,
        writes: &[LUMA, RGB, RED, GREEN, BLUE],
        settings: &[],
        words_by: None,
        once: None,
        icon,
    }
}

/// A picked tone this close to a point, on the axis, selects that point rather than adding
/// one beside it.
pub const NEAR: f32 = 0.025;

const fn curve_control(id: &'static str) -> Control {
    Control {
        id,
        kind: ControlKind::Points { default: &CORNERS },
        unit: None,
        unported: false,
    }
}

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

/// A row of the mapping table: `control` against `param` of `instance`, through `map`.
const fn row(control: &'static str, param: &'static str, instance: u32, map: Map) -> Mapping {
    Mapping {
        control,
        param: Owned::new(RGB_CURVE, param).at_instance(instance),
        map,
    }
}

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "curves",
        tabs: &[
            curve_tab!(LUMA),
            curve_tab!(RGB),
            curve_tab!(RED),
            curve_tab!(GREEN),
            curve_tab!(BLUE),
        ],
        before: &[],
        after: &[
            PICKERS,
            Row::Group(Group {
                id: "options",
                kind: GroupKind::Options,
                rows: &[
                    Row::Choice {
                        control: WORKS_ON,
                        style: ChoiceStyle::List,
                        end: &[],
                    },
                    options!(LUMA, LUMA_SHAPE, LUMA_MIDDLE_GREY),
                    options!(RGB, RGB_SHAPE, RGB_MIDDLE_GREY),
                    options!(RED, RED_SHAPE, CHANNELS_MIDDLE_GREY),
                    options!(GREEN, GREEN_SHAPE, CHANNELS_MIDDLE_GREY),
                    options!(BLUE, BLUE_SHAPE, CHANNELS_MIDDLE_GREY),
                ],
                ..Group::NONE
            }),
        ],
        main_controls: &["curve"],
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
        curve_control(LUMA),
        curve_control(RGB),
        curve_control(RED),
        curve_control(GREEN),
        curve_control(BLUE),
        choice(LUMA_SHAPE, &SHAPES, NO_OVERSHOOT),
        choice(RGB_SHAPE, &SHAPES, NO_OVERSHOOT),
        choice(RED_SHAPE, &SHAPES, NO_OVERSHOOT),
        choice(GREEN_SHAPE, &SHAPES, NO_OVERSHOOT),
        choice(BLUE_SHAPE, &SHAPES, NO_OVERSHOOT),
        Control::flag(LUMA_MIDDLE_GREY, false),
        Control::flag(RGB_MIDDLE_GREY, false),
        Control::flag(CHANNELS_MIDDLE_GREY, false),
        choice(WORKS_ON, &PLACES, CAPTURED_LIGHT),
        choice(PRESERVE, &NORMS, LUMINANCE),
    ],
    preset_rows: &[],
    views: &[],
    pickers: &[
        picker(POINT, PickerKind::Point, None),
        picker(AREA, PickerKind::Area, Some(ButtonIcon::PickArea)),
    ],
    // darktable's `description()` in src/iop/rgbcurve.c at the reference release.
    facts: Some(Facts {
        purpose: Purpose::CorrectiveAndCreative,
        input: Line::LinearRgbDisplayReferred,
        process: Line::NonLinearRgb,
        output: Line::LinearRgbDisplayReferred,
    }),
    // src/iop/rgbcurve.c's flags: neither `IOP_FLAGS_UNSAFE_COPY` nor `_INCLUDE_IN_STYLES`.
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[PRESERVE],
    mapping: &[
        row(LUMA_SHAPE, "curve_type_0", 0, Map::Choice(&SHAPE_VALUES)),
        row(RGB_SHAPE, "curve_type_0", 1, Map::Choice(&SHAPE_VALUES)),
        row(RED_SHAPE, "curve_type_0", 2, Map::Choice(&SHAPE_VALUES)),
        row(GREEN_SHAPE, "curve_type_1", 2, Map::Choice(&SHAPE_VALUES)),
        row(BLUE_SHAPE, "curve_type_2", 2, Map::Choice(&SHAPE_VALUES)),
        row(LUMA_MIDDLE_GREY, "compensate_middle_grey", 0, Map::Same),
        row(RGB_MIDDLE_GREY, "compensate_middle_grey", 1, Map::Same),
        row(CHANNELS_MIDDLE_GREY, "compensate_middle_grey", 2, Map::Same),
        row(PRESERVE, "preserve_colors", 0, Map::Choice(&NORM_VALUES)),
    ],
    follows_actions: &[],
    show_as: &[],
    readouts: &[OperationReadout {
        id: HISTOGRAM,
        operation: RGB_CURVE,
    }],
};

/// `rgbcurve`'s node parameters, `curve_nodes_<curve>_<node>_x` and `_y`, by curve and
/// node.
macro_rules! nodes {
    ($($curve:literal)*; $nodes:tt) => {
        [$(nodes!(@curve $curve; $nodes)),*]
    };
    (@curve $curve:literal; [$($node:literal)*]) => {
        [$([
            concat!("curve_nodes_", $curve, "_", $node, "_x"),
            concat!("curve_nodes_", $curve, "_", $node, "_y"),
        ]),*]
    };
}

const NODES_PER_CURVE: usize = curve::MAX_NODES;

const NODES: [[[&str; 2]; NODES_PER_CURVE]; 3] =
    nodes!(0 1 2; [0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19]);

/// `rgbcurve`'s node counts and interpolations, by curve.
const COUNTS: [&str; 3] = [
    "curve_num_nodes_0",
    "curve_num_nodes_1",
    "curve_num_nodes_2",
];
const TYPES: [&str; 3] = ["curve_type_0", "curve_type_1", "curve_type_2"];

/// `rgbcurve`'s parameters other than its nodes.
const SETTINGS: [&str; 9] = [
    COUNTS[0],
    COUNTS[1],
    COUNTS[2],
    TYPES[0],
    TYPES[1],
    TYPES[2],
    "curve_autoscale",
    "compensate_middle_grey",
    "preserve_colors",
];

/// One instance's parameters.
const PER_INSTANCE: usize = 3 * NODES_PER_CURVE * 2 + SETTINGS.len();
const OWNED: usize = 3 * PER_INSTANCE;

/// Every parameter of `rgbcurve`'s three instances: the tool owns all of them, and no
/// other tool sets them.
static OWNS: [Owned; OWNED] = owns();

const fn owns() -> [Owned; OWNED] {
    let mut owns = [Owned::new(RGB_CURVE, SETTINGS[0]); OWNED];
    let nodes = 3 * NODES_PER_CURVE * 2;
    let mut i = 0;
    while i < OWNED {
        let (instance, k) = ((i / PER_INSTANCE) as u32, i % PER_INSTANCE);
        let param = if k < nodes {
            NODES[k / (2 * NODES_PER_CURVE)][k / 2 % NODES_PER_CURVE][k % 2]
        } else {
            SETTINGS[k - nodes]
        };
        owns[i] = Owned::new(RGB_CURVE, param).at_instance(instance);
        i += 1;
    }
    owns
}

impl ProcessingTool for Curves {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    /// Every value of Luma's instance, and of each other instance while one of its
    /// values is off its default (decision 140): its mapping table's rows, each value
    /// made explicit, with its setup and its curves' nodes. Nothing for no value but Works
    /// on, which binds no parameter, only where the instances run (decision 151).
    fn bind(&self, values: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        if values.values().all(|(control, _)| control == WORKS_ON) {
            return Vec::new();
        }
        let mut every = ToolValues::new();
        for control in DEFINITION.controls {
            let value = values.get(control.id).cloned();
            every.set(control.id, value.unwrap_or_else(|| control.default()));
        }
        let runs: Vec<u32> = SETUPS
            .iter()
            .filter(|setup| setup.instance == 0 || !at_defaults(setup, &every))
            .map(|setup| setup.instance)
            .collect();
        let mut settings: Vec<Setting> = mapping::bind(&DEFINITION, &every)
            .into_iter()
            .filter(|setting| runs.contains(&setting.instance))
            .collect();
        for setup in SETUPS.iter().filter(|setup| runs.contains(&setup.instance)) {
            settings.extend(setup_of(setup, &every));
        }
        settings
    }

    /// The mapping table's controls, and each curve's points from its instance's nodes.
    fn unbind(&self, params: &Params) -> Result<Controls, Unbound> {
        let mut controls = mapping::unbind(&DEFINITION, params)?;
        for setup in &SETUPS {
            let Some(stored) = params.get(RGB_CURVE, setup.instance) else {
                continue;
            };
            for (c, &(control, _)) in setup.curves.iter().enumerate() {
                let points = points_of(stored, c).ok_or(Unbound::Value {
                    control,
                    param: COUNTS[c],
                })?;
                controls.set(control, ControlValue::Points(points));
            }
        }
        Ok(controls)
    }

    /// darktable's setup of an rgb curve instance as Curves' instance: independent
    /// channels Red, Green and Blue's; linked preserving none RGB's; linked preserving a
    /// norm Luma's (`docs/tools/curves.md`, darktable's edits).
    fn instance_of(&self, _: &str, params: &ParamValues) -> u32 {
        match (params.get("curve_autoscale"), params.get("preserve_colors")) {
            (Some(Value::Choice(INDEPENDENT)), _) => 2,
            (_, Some(Value::Choice(NONE))) => 1,
            _ => 0,
        }
    }

    /// Turning an instance's Middle grey in the centre on or off moves every point of its
    /// curves to the new scale, as darktable's `gui_changed` does, so the photo does not
    /// change, black and white staying exactly where they are; a point the move brings
    /// closer than the gap to the one before it goes.
    fn follow(&self, control: &str, values: &Controls, _: &ImageContext) -> Controls {
        let mut written = Controls::new();
        let Some(setup) = SETUPS.iter().find(|setup| setup.middle_grey == control) else {
            return written;
        };
        let profile = WorkingProfile::linear_rec2020();
        let on = values.flag(control);
        // Black and white stay where they are, as both scales keep them, exactly.
        let scale = |v: f32| match v {
            0.0 | 1.0 => v,
            _ if on => profile.compensate_middle_grey(v).clamp(0.0, 1.0),
            _ => profile.uncompensate_middle_grey(v).clamp(0.0, 1.0),
        };
        for &(curve, _) in setup.curves {
            let Some(ControlValue::Points(points)) = values.get(curve) else {
                continue;
            };
            let moved: Vec<[f32; 2]> = points.iter().map(|&[x, y]| [scale(x), scale(y)]).collect();
            written.set(curve, ControlValue::Points(apart(&moved)));
        }
        written
    }

    /// A curve as darktable's graph draws it (`rgbcurve.c`, `minmax_curve` over
    /// `curve_nodes`): its tab's interpolation through its points as stored, on the axes
    /// its Middle grey in the centre sets, the identity exactly while it is straight.
    fn curve(&self, control: &str, values: &Controls) -> Option<Box<dyn Fn(f32) -> f32>> {
        let shape = SETUPS
            .iter()
            .flat_map(|setup| setup.curves)
            .find(|(curve, _)| *curve == control)
            .map(|&(_, shape)| shape)?;
        let Some(ControlValue::Points(points)) = values.get(control) else {
            return None;
        };
        drawn_curve(points, values.choice(shape))
    }

    /// The shown tab's instance: Luma's 0, RGB's 1, Red, Green and Blue's 2.
    fn picker_instance(&self, _: &str, channel: Option<&str>) -> u32 {
        setup_of_curve(tab(channel)).instance
    }

    /// The working space's luminance on Luma and on RGB, as darktable's pickers read it in
    /// every linked setup (`rgbcurve.c`, `picker_scale` and `_add_node_from_picker`); none
    /// on Red, Green and Blue, which read their channel.
    fn tone(&self, _: &str, channel: Option<&str>) -> Option<[f32; 3]> {
        match tab(channel) {
            LUMA | RGB => Some(WorkingProfile::linear_rec2020().rgb_to_xyz_d50[1]),
            _ => None,
        }
    }

    /// Assisted selection (`docs/tools/curves.md`, Under the curve): the shown tab's tone,
    /// on its curve's axis, selects the point within [`NEAR`] of it, or adds one there on
    /// the curve as it renders, strictly between the ends while the curve has room, else
    /// selects the nearest. A point the last pick added that nothing has moved goes first, so a
    /// drag leaves one point, where it ends. What it shows is the tone's mark on the curve.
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
        let curve = tab(channel);
        let setup = setup_of_curve(curve);
        let shape = setup
            .curves
            .iter()
            .find(|(c, _)| *c == curve)
            .map(|&(_, shape)| values.choice(shape))?;
        let middle_grey = values.flag(setup.middle_grey);
        let tone = Tone::of(curve, middle_grey);
        let Some(ControlValue::Points(stored)) = values.get(curve) else {
            return None;
        };
        let mut points = stored.clone();
        if let Some(last) = last {
            forget(&mut points, tone.at(last.input.mean), shape, middle_grey);
        }
        let mean = tone.at(reading.input.mean);
        let (low, high) = match picker {
            POINT => (mean, mean),
            _ => (tone.at(reading.input.min), tone.at(reading.input.max)),
        };
        let point = assist(&mut points, mean, shape, middle_grey);
        let mut writes = Controls::new();
        if points != *stored {
            writes.set(curve, ControlValue::Points(points));
        }
        Some(Picked {
            writes,
            shown: Shown {
                curve: Some(CurveMark {
                    curve,
                    low,
                    mean,
                    high,
                    point,
                }),
                ..Shown::default()
            },
        })
    }

    /// A tab's dot: its curve, the tab's id, off the straight line.
    fn tab_set(&self, tab: &str, values: &Controls) -> bool {
        matches!(values.get(tab), Some(ControlValue::Points(points)) if !straight(points))
    }

    /// Final tones runs all three instances at `rgbcurve`'s second slot, right after the
    /// tone mapper (decision 151).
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
}

/// The tab `channel` names, Luma for none or another.
fn tab(channel: Option<&str>) -> &'static str {
    [LUMA, RGB, RED, GREEN, BLUE]
        .into_iter()
        .find(|&curve| Some(curve) == channel)
        .unwrap_or(LUMA)
}

/// The channels of [`HISTOGRAM`] on each axis: red, green, blue and luminance.
pub const HISTOGRAM_CHANNELS: usize = 4;

/// The histograms of [`HISTOGRAM`] the tab of `curve` draws behind it, by channel, red 0,
/// green 1, blue 2 and luminance 3, in the order drawn: luminance on Luma; luminance, then
/// red, green and blue over it on RGB; its own on Red, Green and Blue. Each is on the axis
/// of the tab's curve, its instance's Middle grey in the centre in `values`: linear, or
/// while it is on the compensated set, [`HISTOGRAM_CHANNELS`] on.
pub fn histograms(curve: &str, values: &Controls) -> Vec<usize> {
    let channels: &[usize] = match curve {
        RGB => &[3, 0, 1, 2],
        RED => &[0],
        GREEN => &[1],
        BLUE => &[2],
        _ => &[3],
    };
    let set = if values.flag(setup_of_curve(curve).middle_grey) {
        HISTOGRAM_CHANNELS
    } else {
        0
    };
    channels.iter().map(|&channel| set + channel).collect()
}

/// Every histogram of [`HISTOGRAM`] some tab draws for `values` ([`histograms`]), in
/// order, each once: those the one height of the tool's histograms is taken over.
pub fn histograms_drawn(values: &Controls) -> Vec<usize> {
    let mut drawn: Vec<usize> = [LUMA, RGB, RED, GREEN, BLUE]
        .into_iter()
        .flat_map(|curve| histograms(curve, values))
        .collect();
    drawn.sort_unstable();
    drawn.dedup();
    drawn
}

/// The setup whose instance draws `curve`.
fn setup_of_curve(curve: &str) -> &'static Setup {
    SETUPS
        .iter()
        .find(|setup| setup.curves.iter().any(|&(c, _)| c == curve))
        .unwrap_or(&SETUPS[0])
}

/// What a pick of a tab reads: the fourth channel, its tone, on Luma and RGB, the channel on
/// Red, Green and Blue, on the curve's axis, middle grey compensated while its instance's
/// Middle grey in the centre is on.
struct Tone {
    channel: usize,
    middle_grey: bool,
}

impl Tone {
    fn of(curve: &str, middle_grey: bool) -> Self {
        let channel = match curve {
            RED => 0,
            GREEN => 1,
            BLUE => 2,
            _ => 3,
        };
        Tone {
            channel,
            middle_grey,
        }
    }

    /// `values`' tone on the axis, 0 to 1.
    fn at(&self, values: [f32; 4]) -> f32 {
        let v = values[self.channel];
        let v = if self.middle_grey {
            WorkingProfile::linear_rec2020().compensate_middle_grey(v)
        } else {
            v
        };
        if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

/// The curve through `points` drawn with Curve shape's option `shape`: the identity exactly
/// while they are straight, so a point added on it keeps the curve straight.
fn drawn_curve(points: &[[f32; 2]], shape: u32) -> Option<Box<dyn Fn(f32) -> f32>> {
    if straight(points) {
        return Some(Box::new(|x| x));
    }
    let knots = drawn(points, interpolation(shape))?;
    // Past the last point darktable's graph draws the power law its render uses
    // (`rgbcurve.c`, `dt_iop_eval_exp`), not the last segment carried on, which a cubic
    // spline lets swing far from the point.
    let last = knots.last()?.x;
    let (end, power) = curve::extrapolation(&knots);
    Some(Box::new(move |x| {
        if x > last {
            (end * (x / last).powf(power)).clamp(0.0, 1.0)
        } else {
            curve::evaluate(&knots, x)
        }
    }))
}

/// The height at `x` of the curve through `points` as `rgbcurve` renders it, with Curve
/// shape's option `shape`, on the axes of Middle grey in the centre `middle_grey`: where a
/// pick adds a point, so the photo moves the least (T7). Off, it is the curve drawn; on,
/// `rgbcurve` runs through the nodes made linear, which the curve drawn does not, so the
/// point may sit a little off the line drawn before it, which then runs through it.
fn height(points: &[[f32; 2]], shape: u32, middle_grey: bool, x: f32) -> Option<f32> {
    if !middle_grey || straight(points) {
        return drawn_curve(points, shape).map(|curve| curve(x).clamp(0.0, 1.0));
    }
    let profile = WorkingProfile::linear_rec2020();
    let linear: Vec<[f32; 2]> = (points.iter())
        .map(|p| p.map(|v| profile.uncompensate_middle_grey(v)))
        .collect();
    let knots = drawn(&linear, interpolation(shape))?;
    let y = curve::evaluate(&knots, profile.uncompensate_middle_grey(x));
    Some(profile.compensate_middle_grey(y).clamp(0.0, 1.0))
}

/// Takes out of `points` the one a pick at the tone `x` added, while nothing has moved it:
/// a point between the ends exactly at `x`, at exactly the curve's [`height`] there without
/// it.
fn forget(points: &mut Vec<[f32; 2]>, x: f32, shape: u32, middle_grey: bool) {
    let last = points.len().saturating_sub(1);
    let Some(i) = (1..last).find(|&i| points[i][0] == x) else {
        return;
    };
    let mut without = points.clone();
    let [_, y] = without.remove(i);
    if height(&without, shape, middle_grey, x) == Some(y) {
        *points = without;
    }
}

/// Selects the point of `points` at the tone `x`, adding one at the curve's [`height`]
/// where none is within [`NEAR`] and the curve has room between its ends: the input of the
/// point selected.
fn assist(points: &mut Vec<[f32; 2]>, x: f32, shape: u32, middle_grey: bool) -> f32 {
    let nearest = points
        .iter()
        .map(|p| p[0])
        .min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()))
        .unwrap_or(x);
    let (Some(first), Some(last)) = (points.first(), points.last()) else {
        return nearest;
    };
    let inside = first[0] < x && x < last[0];
    if (nearest - x).abs() <= NEAR || !inside || points.len() >= MAX_POINTS {
        return nearest;
    }
    let Some(y) = height(points, shape, middle_grey, x) else {
        return nearest;
    };
    points.insert(points.partition_point(|p| p[0] < x), [x, y]);
    x
}

/// Whether every value of `setup`'s instance in `every`, every control, is at its
/// default: its curves straight, their Curve shapes No overshoot, its Middle grey in the
/// centre off.
fn at_defaults(setup: &Setup, every: &ToolValues) -> bool {
    setup.curves.iter().all(|&(curve, shape)| {
        every.points(curve).is_none_or(straight) && every.choice(shape) == Some(NO_OVERSHOOT)
    }) && every.flag(setup.middle_grey) == Some(false)
}

/// What `setup`'s instance sets beyond the mapping table: its setup, linked or
/// independent and, for RGB, preserving none, and its curves' nodes, unchanged.
fn setup_of(setup: &Setup, every: &ToolValues) -> Vec<Setting> {
    let at = |param, value| Setting::new(RGB_CURVE, param, value).at_instance(setup.instance);
    let autoscale = if setup.curves.len() == 3 {
        INDEPENDENT
    } else {
        LINKED
    };
    let mut settings = vec![at("curve_autoscale", Value::Choice(autoscale))];
    if setup.instance == 1 {
        settings.push(at("preserve_colors", Value::Choice(NONE)));
    }
    for (c, &(curve, _)) in setup.curves.iter().enumerate() {
        let points = every.points(curve).unwrap_or(&CORNERS);
        settings.push(at(COUNTS[c], Value::Int(points.len() as i64)));
        for ([x_param, y_param], &[x, y]) in NODES[c].iter().zip(points) {
            settings.push(at(x_param, Value::Float(x)));
            settings.push(at(y_param, Value::Float(y)));
        }
    }
    settings
}

/// Curve `c`'s points from an instance's stored nodes; `None` where they are not a
/// curve's ([`points_hold`]).
fn points_of(stored: &ParamValues, c: usize) -> Option<Vec<[f32; 2]>> {
    let Some(Value::Int(count)) = stored.get(COUNTS[c]) else {
        return None;
    };
    let count = usize::try_from(count).ok()?.min(NODES_PER_CURVE + 1);
    let float = |param: &str| match stored.get(param) {
        Some(Value::Float(value)) => Some(value),
        _ => None,
    };
    let points = NODES[c]
        .get(..count)?
        .iter()
        .map(|[x, y]| Some([float(x)?, float(y)?]))
        .collect::<Option<Vec<_>>>()?;
    points_hold(&points).then_some(points)
}

/// Whether `param` of a stored `rgbcurve` instance is one its setup reads (decision 51):
/// a linked instance reads its first curve alone, an independent one its three but not
/// preserve colours, and each curve its nodes up to its count. What it never reads
/// renders nothing, and Curves does not keep it.
pub fn read_by_setup(param: &str, stored: &ParamValues) -> bool {
    let linked = stored.get("curve_autoscale") != Some(Value::Choice(INDEPENDENT));
    if param == "preserve_colors" {
        return linked;
    }
    let curve = (0..3).find(|&c| {
        param == COUNTS[c] || param == TYPES[c] || NODES[c].iter().flatten().any(|p| *p == param)
    });
    let Some(c) = curve else {
        return true;
    };
    let count = match stored.get(COUNTS[c]) {
        Some(Value::Int(count)) => usize::try_from(count).unwrap_or(0),
        _ => 0,
    };
    let node = NODES[c].iter().position(|node| node.contains(&param));
    (!linked || c == 0) && node.is_none_or(|k| k < count)
}

/// `points` with each point closer than the gap to the one kept before it left out, the
/// last always kept, in place of the one before it where those two are too close: a
/// curve's, which [`points_hold`] takes, once the ends are kept apart.
fn apart(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let Some((&last, rest)) = points.split_last() else {
        return Vec::new();
    };
    let mut kept: Vec<[f32; 2]> = Vec::with_capacity(points.len());
    for &point in rest {
        if kept
            .last()
            .is_none_or(|before| point[0] - before[0] >= MIN_GAP)
        {
            kept.push(point);
        }
    }
    while kept.len() > 1
        && kept
            .last()
            .is_some_and(|before| last[0] - before[0] < MIN_GAP)
    {
        kept.pop();
    }
    kept.push(last);
    kept
}

/// Curve shape's option `shape` as darktable's interpolation.
fn interpolation(shape: u32) -> Interpolation {
    match shape {
        0 => Interpolation::CubicSpline,
        1 => Interpolation::CatmullRom,
        _ => Interpolation::MonotoneHermite,
    }
}

/// The knots of a curve as darktable's graph draws it: `interpolation` through `points`
/// as they are shown. It is not the curve `rgbcurve` renders with middle grey in the
/// centre, [`LumaCurve`], which runs through the nodes made linear and so bends near
/// black. `None` where `rgbcurve` cannot interpolate the points.
fn drawn(points: &[[f32; 2]], interpolation: Interpolation) -> Option<Vec<Knot>> {
    let x: Vec<f32> = points.iter().map(|node| node[0]).collect();
    let y: Vec<f32> = points.iter().map(|node| node[1]).collect();
    let tangents = curve::tangents(interpolation, &x, &y)?;
    Some(
        (0..x.len())
            .map(|i| Knot {
                x: x[i],
                y: y[i],
                tangent: tangents[i],
            })
            .collect(),
    )
}

/// Whether `points` draw the identity: the first at (0, 0) and every one on the
/// diagonal, x equal to y (`docs/tools/curves.md`, The tabs).
pub fn straight(points: &[[f32; 2]]) -> bool {
    points.first() == Some(&[0.0, 0.0]) && points.iter().all(|[x, y]| x == y)
}

/// Luma's instance through `points`, with middle grey in the centre and preserving
/// colours by Preserve colours' option `preserve`, No overshoot: what [`Curves::bind`]
/// gives for those values. The invariant tests plan it straight too, as the first step
/// (row T1).
pub fn luma(points: &[[f32; 2]], preserve: u32) -> Vec<Setting> {
    let mut values = ToolValues::new();
    values.set(LUMA, ControlValue::Points(points.to_vec()));
    values.set(LUMA_MIDDLE_GREY, ControlValue::Bool(true));
    values.set(PRESERVE, ControlValue::Choice(preserve));
    let image = ImageContext::full(8, 8);
    Curves.bind(&values, &image, &Base::default())
}

/// The Luma curve as RGB curve renders it with middle grey in the centre and No
/// overshoot (`docs/ports/rgbcurve.md`, Setup and Per pixel), to test the render against: the nodes made linear, darktable's monotone
/// Hermite tangent at each (`monotone_hermite_set`), cubic Hermite segments between them,
/// clamped to 0 to 1, and past the last node darktable's power law fitted to the curve,
/// by the curve maths RGB curve's setup uses (`apertrust_color::curve`). The tool's
/// tests hold the knots it builds to those the setup builds from the binding. The panel
/// draws another curve, `drawn`.
///
/// It is the curve a grey's luminance goes through. With Preserve colours on sum or norm,
/// a grey's measure is 3 or √3 times its value, so greys do not render as it renders
/// them (`docs/tools/curves.md`, T17).
#[derive(Debug, Clone, PartialEq)]
pub struct LumaCurve {
    /// Each point in linear values with the curve's slope there.
    knots: Vec<Knot>,
    /// Past the last point, `end_value · (v / x_last)^end_power`.
    end_value: f32,
    end_power: f32,
    profile: WorkingProfile,
}

impl LumaCurve {
    /// The curve through `points`, its ends among them. `None` where RGB
    /// curve cannot interpolate them: fewer than two or more than 20, or x not increasing.
    pub fn new(points: &[[f32; 2]]) -> Option<Self> {
        let profile = WorkingProfile::linear_rec2020();
        let nodes = points;
        let linear = |c: usize| -> Vec<f32> {
            nodes
                .iter()
                .map(|node| profile.uncompensate_middle_grey(node[c]))
                .collect()
        };
        let (x, y) = (linear(0), linear(1));
        let tangents = curve::tangents(Interpolation::MonotoneHermite, &x, &y)?;
        let knots: Vec<Knot> = (0..x.len())
            .map(|i| Knot {
                x: x[i],
                y: y[i],
                tangent: tangents[i],
            })
            .collect();
        let (end_value, end_power) = curve::extrapolation(&knots);
        Some(Self {
            knots,
            end_value,
            end_power,
            profile,
        })
    }

    /// The output lightness for the input lightness `x`: the lightness of the grey the
    /// curve makes of the grey whose lightness is `x`.
    pub fn at(&self, x: f32) -> f32 {
        let v = self.profile.uncompensate_middle_grey(x);
        self.profile.compensate_middle_grey(self.linear(v))
    }

    /// The curve on linear values, as the kernel's `curve_at` evaluates it.
    pub fn linear(&self, v: f32) -> f32 {
        let last = self.knots[self.knots.len() - 1].x;
        if v >= last {
            self.end_value * (v / last).powf(self.end_power)
        } else {
            curve::evaluate(&self.knots, v)
        }
    }
}

#[cfg(test)]
mod tests;
