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

//! Colour Equalizer (`docs/tools/colour-equalizer.md`): darktable's color equalizer as
//! the user edits with it, in the first pass (decision 2): darktable's page in its
//! default layout, each curve's nodes on its graph, its controls in `gui_init`'s order
//! under its labels.
//!
//! - **Hue, Saturation and Lightness** (darktable's Brightness): each tab darktable's
//!   graph of its curve's eight nodes, red to magenta, the seventh Purple (darktable's
//!   lavender) (`Widget::HueCurve`); Range shift (darktable's node placement) under it
//!   on every tab.
//! - **Options,** an options group (decision 100), under every tab: White point
//!   (darktable's white level), Curve smoothing (its hue curve) on the Hue tab alone,
//!   Follow colour areas (use guided filter), and the guided filter's Hue radius (hue
//!   analysis radius), Saturation threshold, Threshold sharpness (contrast) and Effect
//!   radius, shown only while it is in use.
//!
//! Each control is one `colorequal` parameter, shown as darktable's slider shows it: the
//! saturation and lightness nodes as 100 times the gain less 100, so 1 is 0 %; the
//! saturation threshold as a percentage; the rest as they are. It is switched (decision
//! 32), as darktable leaves color equalizer off on a new photo and no value of its is
//! an identity: off, it renders nothing; any write of a control turns it on, with
//! darktable's defaults for the others, until its reset turns it off.
//!
//! The graph is the nodes' second view beside their sliders, the one each tab opens in
//! (decision 31; Show as): its curve the operation's, from
//! `apertrust-color`, its colours darktable's. White point's picker is in the definition,
//! as darktable's page has it; the renderer draws its quad once what it runs is built.
//! Left out until the renderer can draw them: Range shift's picker, which only marks a
//! hue on the graph, and the show-mask quads of Saturation threshold and Effect radius,
//! the display's (`docs/tools/README.md`, rule 12).

use std::f32::consts::PI;
use std::sync::OnceLock;

use apertrust_color::colour_equalizer::{
    Gradients, NODES, SLIDER_BRIGHTNESS, lookup_gamut, periodic_rbf, ucs_hue,
};
use apertrust_plugin::{ImageContext, Value};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    Control, ControlKind, End, Group, GroupKind, MenuEntry, MenuItem, NodeChannel, OpensIn, Picker,
    PickerKind, Place, ProcessingDefinition, Reset, Row, SHOW_AS_SLIDERS, Section, ShowAsTab,
    Slider, Space, Tab, ToolDefinition, Track, Unit, Widget,
};
use crate::values::{ControlValue, Controls};
use crate::{Base, CurvePaint, Owned, ProcessingTool, Setting, ToolValues};

pub struct ColourEqualizer;

/// The operation it drives.
const COLOR_EQUAL: &str = "colorequal";

/// The guided filter's toggle, whose rows show only while it is on.
pub const FOLLOW_COLOUR_AREAS: &str = "follow_colour_areas";

/// The operation's parameter it writes, darktable's.
const USE_FILTER: &str = "use_filter";

/// A number control's parameter, and what the control shows of it: darktable's
/// `parameter × factor + offset`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parameter {
    pub control: &'static str,
    pub param: &'static str,
    pub factor: f32,
    pub offset: f32,
}

impl Parameter {
    /// The parameter for a value the control shows: darktable's
    /// `(value − offset) / factor`, in f32.
    pub fn param(&self, shown: f32) -> f32 {
        (shown - self.offset) / self.factor
    }

    /// What the control shows for a parameter: darktable's `parameter × factor + offset`.
    pub fn shown(&self, param: f32) -> f32 {
        param * self.factor + self.offset
    }
}

/// A parameter shown as it is.
const fn plain(control: &'static str, param: &'static str) -> Parameter {
    Parameter {
        control,
        param,
        factor: 1.0,
        offset: 0.0,
    }
}

/// A saturation or lightness node's gain, shown as a percentage less 100: darktable's
/// default 1 is 0 %.
const fn gain(control: &'static str, param: &'static str) -> Parameter {
    Parameter {
        control,
        param,
        factor: 100.0,
        offset: -100.0,
    }
}

/// Every number control's parameter, in the page's order: the nodes tab by tab, then
/// Range shift and the options, White point and Curve smoothing first. Each control is
/// named by its label (decision 136), its `param` darktable's.
pub static PARAMETERS: [Parameter; 31] = [
    plain("red_hue", "hue_red"),
    plain("orange_hue", "hue_orange"),
    plain("yellow_hue", "hue_yellow"),
    plain("green_hue", "hue_green"),
    plain("cyan_hue", "hue_cyan"),
    plain("blue_hue", "hue_blue"),
    plain("purple_hue", "hue_lavender"),
    plain("magenta_hue", "hue_magenta"),
    gain("red_saturation", "sat_red"),
    gain("orange_saturation", "sat_orange"),
    gain("yellow_saturation", "sat_yellow"),
    gain("green_saturation", "sat_green"),
    gain("cyan_saturation", "sat_cyan"),
    gain("blue_saturation", "sat_blue"),
    gain("purple_saturation", "sat_lavender"),
    gain("magenta_saturation", "sat_magenta"),
    gain("red_lightness", "bright_red"),
    gain("orange_lightness", "bright_orange"),
    gain("yellow_lightness", "bright_yellow"),
    gain("green_lightness", "bright_green"),
    gain("cyan_lightness", "bright_cyan"),
    gain("blue_lightness", "bright_blue"),
    gain("purple_lightness", "bright_lavender"),
    gain("magenta_lightness", "bright_magenta"),
    plain("range_shift", "hue_shift"),
    plain("white_point", "white_level"),
    plain("curve_smoothing", "smoothing_hue"),
    plain("hue_radius", "chroma_size"),
    Parameter {
        control: "saturation_threshold",
        param: "threshold",
        factor: 100.0,
        offset: 0.0,
    },
    plain("threshold_sharpness", "contrast"),
    plain("effect_radius", "param_size"),
];

/// Each curve's nodes, red to magenta, as its graph shows them.
const HUES: [&str; NODES] = [
    "red_hue",
    "orange_hue",
    "yellow_hue",
    "green_hue",
    "cyan_hue",
    "blue_hue",
    "purple_hue",
    "magenta_hue",
];
const SATURATIONS: [&str; NODES] = [
    "red_saturation",
    "orange_saturation",
    "yellow_saturation",
    "green_saturation",
    "cyan_saturation",
    "blue_saturation",
    "purple_saturation",
    "magenta_saturation",
];
const LIGHTNESSES: [&str; NODES] = [
    "red_lightness",
    "orange_lightness",
    "yellow_lightness",
    "green_lightness",
    "cyan_lightness",
    "blue_lightness",
    "purple_lightness",
    "magenta_lightness",
];

/// One of the three curves, darktable's channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Channel {
    Hue,
    Saturation,
    Lightness,
}

impl Channel {
    /// The curve whose first node is `control`.
    fn of(control: &str) -> Option<Self> {
        match control {
            "red_hue" => Some(Channel::Hue),
            "red_saturation" => Some(Channel::Saturation),
            "red_lightness" => Some(Channel::Lightness),
            _ => None,
        }
    }

    fn nodes(self) -> &'static [&'static str; NODES] {
        match self {
            Channel::Hue => &HUES,
            Channel::Saturation => &SATURATIONS,
            Channel::Lightness => &LIGHTNESSES,
        }
    }
}

/// How many colours the graph's strip and each row of its background hold across, and its
/// background's rows.
const PAINT_COLUMNS: usize = 73;
const PAINT_ROWS: usize = 17;

/// A hue node, an offset of −180° to 180°, darktable's default 0.
const fn hue(id: &'static str) -> Control {
    Control::number(id, (-180.0, 180.0), 1.0, 0.0, Some(Unit::Degrees))
}

/// A saturation or lightness node, −100 % to +100 % (darktable's gain of 0 to 2),
/// darktable's default 0 % (1).
const fn node_gain(id: &'static str) -> Control {
    Control::number(id, (-100.0, 100.0), 1.0, 0.0, Some(Unit::Percent))
}

/// darktable's hard ranges are the controls', in the units its sliders show; its soft
/// ranges are the rows' (`Slider::soft`). Each step is darktable's, what its slider steps
/// by over its soft range (`dt_bauhaus_slider_get_step`), which a key steps by here.
static CONTROLS: [Control; 32] = [
    hue("red_hue"),
    hue("orange_hue"),
    hue("yellow_hue"),
    hue("green_hue"),
    hue("cyan_hue"),
    hue("blue_hue"),
    hue("purple_hue"),
    hue("magenta_hue"),
    node_gain("red_saturation"),
    node_gain("orange_saturation"),
    node_gain("yellow_saturation"),
    node_gain("green_saturation"),
    node_gain("cyan_saturation"),
    node_gain("blue_saturation"),
    node_gain("purple_saturation"),
    node_gain("magenta_saturation"),
    node_gain("red_lightness"),
    node_gain("orange_lightness"),
    node_gain("yellow_lightness"),
    node_gain("green_lightness"),
    node_gain("cyan_lightness"),
    node_gain("blue_lightness"),
    node_gain("purple_lightness"),
    node_gain("magenta_lightness"),
    Control::number("range_shift", (-23.0, 23.0), 0.1, 0.0, Some(Unit::Degrees)),
    Control::number("white_point", (-2.0, 16.0), 0.01, 1.0, Some(Unit::Ev)),
    Control::number("curve_smoothing", (0.05, 2.0), 0.01, 1.0, None),
    Control::flag(FOLLOW_COLOUR_AREAS, true),
    Control::number("hue_radius", (1.0, 10.0), 0.1, 1.5, Some(Unit::Pixels)),
    Control::number(
        "saturation_threshold",
        (0.0, 30.0),
        0.1,
        10.0,
        Some(Unit::Percent),
    ),
    Control::number("threshold_sharpness", (-1.0, 1.0), 0.01, 0.0, None),
    Control::number("effect_radius", (1.0, 128.0), 1.0, 1.0, Some(Unit::Pixels)),
];

/// darktable's graph of a curve's nodes, `controls`, red to magenta (decision 31): the
/// nodes' second view beside their sliders, the one a tab opens in, as darktable's default
/// layout shows them.
const fn graph(controls: &'static [&'static str]) -> Row {
    Row::Custom {
        widget: Widget::HueCurve,
        controls,
    }
}

/// The sliders row of node `node` of `channel`, darktable's slider of it: two decimals, its
/// track painted in the node's colours, following Range shift (`_init_sliders`).
const fn node_row(channel: NodeChannel, node: usize) -> Row {
    let id = match channel {
        NodeChannel::Hue => HUES[node],
        NodeChannel::Saturation => SATURATIONS[node],
        NodeChannel::Lightness => LIGHTNESSES[node],
    };
    Row::Slider(Slider::new(id).track(Track::Node {
        channel,
        node,
        shift: "range_shift",
    }))
}

/// A tab: the eight nodes of `channel` as sliders, or darktable's graph of them (Show as,
/// `show_as`: the page draws one of the two views).
macro_rules! nodes_tab {
    ($id:literal, $channel:expr, $nodes:expr) => {
        Tab {
            id: Some($id),
            rows: &[
                node_row($channel, 0),
                node_row($channel, 1),
                node_row($channel, 2),
                node_row($channel, 3),
                node_row($channel, 4),
                node_row($channel, 5),
                node_row($channel, 6),
                node_row($channel, 7),
                graph(&$nodes),
            ],
        }
    };
}

/// A slider row showing `decimals` decimals.
const fn decimals(control: &'static str, decimals: u8) -> Row {
    Row::Slider(Slider::new(control).decimals(decimals))
}

/// darktable's picker on White point (`DT_COLOR_PICKER_AREA`): the area's brightest
/// luminance, in EV, its `log2f` of the maximum's Y (`color_picker_apply`).
static PICKERS: [Picker; 1] = [Picker {
    id: "white_point",
    operation: COLOR_EQUAL,
    kind: PickerKind::Area,
    denoise: false,
    output: false,
    space: Space::Operation,
    keep: false,
    writes: &["white_point"],
    settings: &[],
    words_by: None,
    once: None,
    icon: None,
}];

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "colour_equalizer",
        tabs: &[
            nodes_tab!("hue", NodeChannel::Hue, HUES),
            nodes_tab!("saturation", NodeChannel::Saturation, SATURATIONS),
            nodes_tab!("lightness", NodeChannel::Lightness, LIGHTNESSES),
        ],
        before: &[],
        after: &[
            decimals("range_shift", 0),
            Row::Group(Group {
                id: "options",
                kind: GroupKind::Options,
                rows: &[
                    Row::Slider(
                        Slider::new("white_point")
                            .soft(-2.0, 2.0)
                            .end(End::Picker("white_point")),
                    ),
                    // darktable's `gui_changed` shows it on the Hue tab alone.
                    Row::WhenTab {
                        tab: "hue",
                        rows: &[Row::slider("curve_smoothing")],
                    },
                    Row::Toggle {
                        control: FOLLOW_COLOUR_AREAS,
                        end: &[],
                    },
                    Row::When {
                        control: FOLLOW_COLOUR_AREAS,
                        is: &["true"],
                        rows: &[
                            decimals("hue_radius", 1),
                            decimals("saturation_threshold", 1),
                            decimals("threshold_sharpness", 3),
                            decimals("effect_radius", 1),
                        ],
                    },
                ],
                ..Group::NONE
            }),
        ],
        main_controls: &["hue_curve"],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        // Show as Sliders, checked while the tabs show their sliders.
        menus: &[MenuItem {
            place: Place::Options,
            section: Section::EDIT,
            order: 200,
            entry: MenuEntry::Action(SHOW_AS_SLIDERS),
        }],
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
    controls: &CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &PICKERS,
    // darktable's `description()` in src/iop/colorequal.c at the reference release.
    facts: Some(Facts {
        purpose: Purpose::CorrectiveAndCreative,
        input: Line::LinearRgbSceneReferred,
        process: Line::QuasiLinearRgb,
        output: Line::QuasiLinearRgbSceneReferred,
    }),
    // src/iop/colorequal.c's flags: `IOP_FLAGS_INCLUDE_IN_STYLES`, not `_UNSAFE_COPY`.
    copy_safe: true,
    in_styles: true,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    // Each tab's eight nodes as sliders or as darktable's graph, which it opens in.
    show_as: &[
        ShowAsTab {
            tab: "hue",
            opens_in: OpensIn::Second,
        },
        ShowAsTab {
            tab: "saturation",
            opens_in: OpensIn::Second,
        },
        ShowAsTab {
            tab: "lightness",
            opens_in: OpensIn::Second,
        },
    ],
    readouts: &[],
};

/// Every parameter of `colorequal`: the tool is darktable's and owns them all.
static OWNS: [Owned; 32] = owns();

const fn owns() -> [Owned; 32] {
    let mut owns = [Owned::new(COLOR_EQUAL, USE_FILTER); 32];
    let mut i = 0;
    while i < PARAMETERS.len() {
        owns[i] = Owned::new(COLOR_EQUAL, PARAMETERS[i].param);
        i += 1;
    }
    owns
}

impl ProcessingTool for ColourEqualizer {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    /// Each control off its default sets its parameter, as darktable's slider does with
    /// a typed value; Follow colour areas sets `use_filter`.
    fn bind(&self, values: &ToolValues, _image: &ImageContext, _base: &Base) -> Vec<Setting> {
        let mut settings: Vec<Setting> = PARAMETERS
            .iter()
            .filter_map(|p| {
                let shown = values.number(p.control)?;
                Some(Setting::new(
                    COLOR_EQUAL,
                    p.param,
                    Value::Float(p.param(shown)),
                ))
            })
            .collect();
        if let Some(on) = values.flag(FOLLOW_COLOUR_AREAS) {
            settings.push(Setting::new(COLOR_EQUAL, USE_FILTER, Value::Bool(on)));
        }
        settings
    }

    /// The curve darktable's graph draws through a tab's nodes (`_iop_colorequalizer_draw`):
    /// its periodic RBF, with Curve smoothing on the Hue tab and clipped at a gain of
    /// 0 on the others, as the operation renders it, at a hue in degrees from the red
    /// node, in the nodes' units.
    fn curve(&self, control: &str, values: &Controls) -> Option<Box<dyn Fn(f32) -> f32>> {
        let channel = Channel::of(control)?;
        let parameter = |control: &str| {
            let p = PARAMETERS.iter().find(|p| p.control == control)?;
            Some(p.param(value_of(values, control)))
        };
        let mut nodes = [0.0; NODES];
        for (node, &control) in nodes.iter_mut().zip(channel.nodes()) {
            *node = parameter(control)?;
        }
        let (table, shown): (Vec<f32>, fn(f32) -> f32) = match channel {
            Channel::Hue => (
                periodic_rbf(
                    &nodes.map(apertrust_color::deg_to_rad),
                    PI / parameter("curve_smoothing")?,
                    0.0,
                    false,
                ),
                f32::to_degrees,
            ),
            Channel::Saturation | Channel::Lightness => {
                (periodic_rbf(&nodes, PI, 0.0, true), |gain| {
                    gain * 100.0 - 100.0
                })
            }
        };
        Some(Box::new(move |degrees| {
            shown(lookup_gamut(&table, ucs_hue(degrees)))
        }))
    }

    /// Range shift, which moves the nodes along the hue, over 360°.
    fn curve_offset(&self, control: &str, values: &Controls) -> Option<f32> {
        Channel::of(control).map(|_| value_of(values, "range_shift") / 360.0)
    }

    /// darktable's colours for a tab's graph (`_init_graph_backgrounds`, and the gradient
    /// under it): the strip each hue at the graph's saturation; on Hue each hue turned by
    /// the height, as a node there turns it, on Saturation from grey to full, on Lightness
    /// from black to 1.25 times the sliders' brightness. Each column is the strip's hue,
    /// where darktable's runs backwards in a buffer it fills in the wrong channel order.
    fn curve_paint(&self, control: &str, _values: &Controls) -> Option<CurvePaint> {
        static PAINT: OnceLock<[CurvePaint; 3]> = OnceLock::new();
        let channel = Channel::of(control)?;
        let paint = PAINT.get_or_init(|| {
            let gradients = Gradients::srgb();
            [Channel::Hue, Channel::Saturation, Channel::Lightness]
                .map(|channel| paint(&gradients, channel))
        });
        Some(paint[channel as usize].clone())
    }
}

/// A number control's value in `values`: the control's default where they hold none.
fn value_of(values: &Controls, control: &str) -> f32 {
    match values.get(control) {
        Some(ControlValue::Number(value)) => *value,
        _ => match CONTROLS.iter().find(|c| c.id == control).map(|c| c.kind) {
            Some(ControlKind::Number { default, .. }) => default,
            _ => 0.0,
        },
    }
}

/// The strip and background of `channel`'s graph.
fn paint(gradients: &Gradients, channel: Channel) -> CurvePaint {
    let s = gradients.max_saturation;
    let across = |column: usize| 360.0 * column as f32 / (PAINT_COLUMNS - 1) as f32;
    let strip = (0..PAINT_COLUMNS)
        .map(|column| gradients.colour([ucs_hue(across(column)), s, SLIDER_BRIGHTNESS]))
        .collect();
    let background = (0..PAINT_ROWS)
        .flat_map(|row| {
            // The height, 1 at the top, 0 at the foot.
            let y = 1.0 - row as f32 / (PAINT_ROWS - 1) as f32;
            (0..PAINT_COLUMNS).map(move |column| {
                let hue = ucs_hue(across(column));
                let hsb = match channel {
                    Channel::Hue => [hue + (y - 0.5) * 2.0 * PI, s, SLIDER_BRIGHTNESS],
                    Channel::Saturation => [hue, s * y, SLIDER_BRIGHTNESS],
                    Channel::Lightness => [hue, s, 1.25 * SLIDER_BRIGHTNESS * y],
                };
                gradients.colour(hsb)
            })
        })
        .collect();
    CurvePaint {
        strip,
        background,
        columns: PAINT_COLUMNS,
    }
}

#[cfg(test)]
mod tests;
