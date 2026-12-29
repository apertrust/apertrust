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

//! Demosaic (`docs/tools/demosaic.md`): darktable's demosaic as the user edits
//! with it, in the first pass (decision 2): darktable's page, its controls in
//! `gui_init`'s order under its labels. The method; then the rows darktable shows only
//! for some methods, as its `gui_changed` does: dual threshold for the dual methods, edge
//! threshold for PPG, LMMSE refine for LMMSE, colour smoothing, match greens for a Bayer
//! sensor's, and capture sharpen; then, while capture sharpen is on, its controls in a
//! collapsible group.
//!
//! It drives `demosaic`, which every raw runs, and owns every parameter of it. Its
//! defaults are the operation's for the photo (`docs/tools/README.md`, rule 4):
//! darktable's `reload_defaults`, RCD for a Bayer sensor and Markesteijn 1-pass for an
//! X-Trans one, VNG4 for four colours and Monochrome for a raw with no colour filters,
//! neither of which the engine renders. Only RCD and Markesteijn 1-pass are ported, and
//! colour smoothing and match greens only while disabled, so every other option is
//! listed, drawn disabled and refused;
//! dual threshold, edge threshold, LMMSE refine and capture sharpening's controls are not
//! ported at all (`Control::unported`), so they take only their defaults, and capture
//! sharpen, off, never shows its group.
//!
//! The method lists the sensor's methods, as darktable's four lists do (decision 30):
//! a Bayer sensor's nine, an X-Trans sensor's seven, a Bayer sensor of four colours'
//! three and a monochrome sensor's one, which, its only option, leaves the method
//! unavailable there. The definition holds all seventeen, so an edit means the same on
//! every photo, and one from another sensor's photo keeps its method, shown last and
//! disabled, rendered as the photo's own, as darktable's `commit_params` falls back.

use apertrust_plugin::{ImageContext, Value};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    ChoiceStyle, Control, ControlKind, Group, GroupKind, ProcessingDefinition, Row, Slider, Tab,
    ToolDefinition, Unit,
};
use crate::{Base, ControlValue, Controls, Owned, ProcessingTool, Setting, ToolValues};

pub struct Demosaic;

/// The operation it drives.
const DEMOSAIC: &str = "demosaic";

/// The method's control.
const METHOD: &str = "method";

/// The operation's parameter the method binds.
const METHOD_PARAM: &str = "demosaicing_method";

/// darktable's demosaicing methods, in the order its lists give them: a Bayer sensor's
/// nine, an X-Trans sensor's seven, then a monochrome sensor's one; a Bayer4 sensor's
/// are VNG4 and the two Bayer passthroughs. Each id is its label's, X-Trans's
/// passthroughs apart from Bayer's (`OPERATION_CHOICES` names the operation's choice of
/// each).
pub const METHODS: [&str; 17] = [
    "ppg",
    "amaze",
    "vng4",
    "rcd",
    "lmmse",
    "rcd_dual",
    "amaze_dual",
    "passthrough",
    "photosite_colour",
    "vng",
    "markesteijn_1_pass",
    "markesteijn_3_pass",
    "frequency_domain_chroma",
    "markesteijn_3_pass_dual",
    "passthrough_x_trans",
    "photosite_colour_x_trans",
    "monochrome",
];

/// The methods not ported: all but RCD and Markesteijn 1-pass.
const UNPORTED_METHODS: [&str; 15] = [
    "ppg",
    "amaze",
    "vng4",
    "lmmse",
    "rcd_dual",
    "amaze_dual",
    "passthrough",
    "photosite_colour",
    "vng",
    "markesteijn_3_pass",
    "frequency_domain_chroma",
    "markesteijn_3_pass_dual",
    "passthrough_x_trans",
    "photosite_colour_x_trans",
    "monochrome",
];

/// The operation's choice of each of [`METHODS`], in the same order, darktable's names.
const OPERATION_CHOICES: [&str; 17] = [
    "ppg",
    "amaze",
    "vng4",
    "rcd",
    "lmmse",
    "rcd_dual",
    "amaze_dual",
    "passthrough_monochrome",
    "photosite_color",
    "vng",
    "markesteijn",
    "markesteijn_3",
    "fdc",
    "markesteijn_3_dual",
    "passthrough_monochrome_xtrans",
    "photosite_color_xtrans",
    "monochrome",
];

/// The operation's choices for the method, in its order, darktable's values'
/// (`apertrust_op_demosaic::METHODS`): the binding writes a method by its name, and a
/// test holds this to the operation's schema.
const OPERATION_METHODS: [&str; 17] = [
    "ppg",
    "amaze",
    "vng4",
    "passthrough_monochrome",
    "photosite_color",
    "rcd",
    "lmmse",
    "monochrome",
    "vng",
    "markesteijn",
    "markesteijn_3",
    "passthrough_monochrome_xtrans",
    "fdc",
    "photosite_color_xtrans",
    "rcd_dual",
    "amaze_dual",
    "markesteijn_3_dual",
];

/// The methods dual threshold shows for: darktable's dual ones (`isdual`).
const DUAL: [&str; 3] = ["rcd_dual", "amaze_dual", "markesteijn_3_pass_dual"];

/// The methods colour smoothing shows for: every method but the passthroughs, the dual
/// ones and a monochrome sensor's.
const SMOOTHED: [&str; 9] = [
    "ppg",
    "amaze",
    "vng4",
    "rcd",
    "lmmse",
    "vng",
    "markesteijn_1_pass",
    "markesteijn_3_pass",
    "frequency_domain_chroma",
];

/// The methods match greens shows for: a Bayer sensor's, but its passthroughs.
const BAYER: [&str; 7] = [
    "ppg",
    "amaze",
    "vng4",
    "rcd",
    "lmmse",
    "rcd_dual",
    "amaze_dual",
];

/// The methods capture sharpen shows for: every method but the passthroughs
/// (`capture_support`).
const SHARPENED: [&str; 13] = [
    "ppg",
    "amaze",
    "vng4",
    "rcd",
    "lmmse",
    "rcd_dual",
    "amaze_dual",
    "vng",
    "markesteijn_1_pass",
    "markesteijn_3_pass",
    "frequency_domain_chroma",
    "markesteijn_3_pass_dual",
    "monochrome",
];

/// Colour smoothing's options: disabled, then once to five times (the operation's `off`,
/// `once`, `twice`, `three`, `four` and `five`).
const SMOOTHING: [&str; 6] = [
    "disabled",
    "once",
    "twice",
    "three_times",
    "four_times",
    "five_times",
];

/// Match greens' options: disabled, local average, full average, full and local average
/// (the operation's `no`, `local`, `full` and `both`).
const GREENS: [&str; 4] = [
    "disabled",
    "local_average",
    "full_average",
    "full_and_local_average",
];

/// LMMSE refine's options, each the operation's choice at its place, whose `3x_median`
/// starts with a digit, which an id cannot.
const REFINE: [&str; 5] = [
    "basic",
    "median",
    "median_3x",
    "refine_and_medians",
    "refine_2x_and_medians",
];

/// darktable's parameters, in `gui_init`'s order, with their ranges and defaults; contrast
/// sensitivity at the operation's 0.4, where darktable's `reload_defaults` lowers it for
/// sensors above 12 bits and low ISOs, and sharp centre in percent, as darktable's "%"
/// shows it. A number not ported takes only its default, with darktable's hard range and
/// the step its slider takes over it, since `gui_init` sets no soft range.
static CONTROLS: [Control; 12] = [
    Control {
        id: METHOD,
        // The photo's (`defaults`): RCD, or Markesteijn 1-pass for an X-Trans sensor.
        kind: ControlKind::Choice {
            options: &METHODS,
            default: 3,
            unported: &UNPORTED_METHODS,
        },
        unit: None,
        unported: false,
    },
    Control::number("dual_threshold", (0.0, 1.0), 0.01, 0.2, None).unported(),
    Control::number("edge_threshold", (0.0, 1.0), 0.01, 0.0, None).unported(),
    Control {
        id: "lmmse_refine",
        kind: ControlKind::Choice {
            options: &REFINE,
            default: 1,
            unported: &[],
        },
        unit: None,
        unported: true,
    },
    Control {
        id: "colour_smoothing",
        kind: ControlKind::Choice {
            options: &SMOOTHING,
            default: 0,
            unported: &["once", "twice", "three_times", "four_times", "five_times"],
        },
        unit: None,
        unported: false,
    },
    Control {
        id: "match_greens",
        kind: ControlKind::Choice {
            options: &GREENS,
            default: 0,
            unported: &["local_average", "full_average", "full_and_local_average"],
        },
        unit: None,
        unported: false,
    },
    Control::flag("capture_sharpen", false).unported(),
    Control::number("iterations", (1.0, 25.0), 1.0, 8.0, None).unported(),
    Control::number("radius", (0.0, 1.5), 0.01, 0.0, Some(Unit::Pixels)).unported(),
    Control::number("contrast_sensitivity", (0.0, 1.0), 0.01, 0.4, None).unported(),
    Control::number("corner_boost", (0.0, 1.5), 0.01, 0.0, Some(Unit::Pixels)).unported(),
    Control::number("sharp_centre", (0.0, 100.0), 1.0, 0.0, Some(Unit::Percent)).unported(),
];

/// darktable's collapsible section of capture sharpening's controls, shown while capture
/// sharpen is on. darktable shows sharp centre only while corner boost is off 0, which a
/// row cannot follow, since rows follow a choice or a toggle: it stays in the group,
/// which never shows while capture sharpen is not ported.
const CAPTURE: Row = Row::Group(Group {
    id: "capture_sharpen_controls",
    kind: GroupKind::Collapsible,
    rows: &[
        Row::Slider(Slider::new("iterations").decimals(0)),
        Row::Slider(Slider::new("radius")),
        Row::Slider(Slider::new("contrast_sensitivity")),
        Row::Slider(Slider::new("corner_boost")),
        Row::Slider(Slider::new("sharp_centre").decimals(0)),
    ],
    ..Group::NONE
});

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        main_controls: &[METHOD],
        ..ToolDefinition::processing(
            DEMOSAIC,
            &[Tab {
                id: None,
                rows: &[
                    Row::Choice {
                        control: METHOD,
                        style: ChoiceStyle::List,
                        end: &[],
                    },
                    Row::When {
                        control: METHOD,
                        is: &DUAL,
                        rows: &[Row::Slider(Slider::new("dual_threshold"))],
                    },
                    Row::When {
                        control: METHOD,
                        is: &["ppg"],
                        rows: &[Row::Slider(Slider::new("edge_threshold").decimals(3))],
                    },
                    Row::When {
                        control: METHOD,
                        is: &["lmmse"],
                        rows: &[Row::Choice {
                            control: "lmmse_refine",
                            style: ChoiceStyle::List,
                            end: &[],
                        }],
                    },
                    Row::When {
                        control: METHOD,
                        is: &SMOOTHED,
                        rows: &[Row::Choice {
                            control: "colour_smoothing",
                            style: ChoiceStyle::List,
                            end: &[],
                        }],
                    },
                    Row::When {
                        control: METHOD,
                        is: &BAYER,
                        rows: &[Row::Choice {
                            control: "match_greens",
                            style: ChoiceStyle::List,
                            end: &[],
                        }],
                    },
                    Row::When {
                        control: METHOD,
                        is: &SHARPENED,
                        rows: &[
                            Row::Toggle {
                                control: "capture_sharpen",
                                end: &[],
                            },
                            Row::When {
                                control: "capture_sharpen",
                                is: &["true"],
                                rows: &[CAPTURE],
                            },
                        ],
                    },
                ],
            }],
        )
    },
    version: 1,
    layers: false,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: false,
    always_on: true,
    reads_stage: false,
    controls: &CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &[],
    // darktable's `description()` in src/iop/demosaic.c at the reference release.
    facts: Some(Facts {
        purpose: Purpose::Mandatory,
        input: Line::LinearRawSceneReferred,
        process: Line::LinearRaw,
        output: Line::LinearRgbSceneReferred,
    }),
    // src/iop/demosaic.c's flags: neither `IOP_FLAGS_UNSAFE_COPY` nor `_INCLUDE_IN_STYLES`.
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
};

/// Every parameter of `demosaic`: the tool is darktable's and owns them all.
static OWNS: [Owned; 12] = [
    Owned::new(DEMOSAIC, "green_eq"),
    Owned::new(DEMOSAIC, "median_thrs"),
    Owned::new(DEMOSAIC, "color_smoothing"),
    Owned::new(DEMOSAIC, METHOD_PARAM),
    Owned::new(DEMOSAIC, "lmmse_refine"),
    Owned::new(DEMOSAIC, "dual_thrs"),
    Owned::new(DEMOSAIC, "cs_radius"),
    Owned::new(DEMOSAIC, "cs_thrs"),
    Owned::new(DEMOSAIC, "cs_boost"),
    Owned::new(DEMOSAIC, "cs_iter"),
    Owned::new(DEMOSAIC, "cs_center"),
    Owned::new(DEMOSAIC, "cs_enabled"),
];

/// The sensors darktable's demosaic tells apart, each with a list of its methods.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Sensor {
    /// A Bayer sensor of three colours, and an image that is not a raw, which darktable's
    /// page says demosaic does not apply to.
    Bayer,
    XTrans,
    /// A pattern of four colours, whatever its size, darktable's `DT_IMAGE_4BAYER`.
    Bayer4,
    /// A raw with no colour filters, taken as darktable's monochrome sraw. A linear raw
    /// has none either, and darktable gives it RCD and no demosaic; the image context
    /// cannot yet tell the two apart (`docs/ports/demosaic.md`, Open questions).
    Monochrome,
}

impl Sensor {
    fn of(image: &ImageContext) -> Sensor {
        let Some(camera) = &image.camera else {
            return Sensor::Bayer;
        };
        match &camera.cfa {
            None => Sensor::Monochrome,
            Some(cfa) if (cfa.width, cfa.height) == (6, 6) => Sensor::XTrans,
            Some(cfa) if cfa.values.iter().any(|&c| c > 2) => Sensor::Bayer4,
            Some(_) => Sensor::Bayer,
        }
    }

    /// Its methods, as darktable's combobox for it lists them (`gui_init`).
    fn methods(self) -> &'static [&'static str] {
        match self {
            Sensor::Bayer => &METHODS[..9],
            Sensor::XTrans => &METHODS[9..16],
            Sensor::Bayer4 => &["vng4", "passthrough", "photosite_colour"],
            Sensor::Monochrome => &["monochrome"],
        }
    }

    /// The method darktable's `reload_defaults` gives it, as the operation's defaults
    /// give it.
    fn default_method(self) -> &'static str {
        match self {
            Sensor::Bayer => "rcd",
            Sensor::XTrans => "markesteijn_1_pass",
            Sensor::Bayer4 => "vng4",
            Sensor::Monochrome => "monochrome",
        }
    }
}

/// The index of a method among [`METHODS`].
fn method(name: &str) -> u32 {
    METHODS
        .iter()
        .position(|&m| m == name)
        .expect("a method of METHODS") as u32
}

impl ProcessingTool for Demosaic {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    /// The definition's, with the photo's method.
    fn defaults(&self, image: &ImageContext, _base: &Base) -> Controls {
        let mut defaults = DEFINITION.defaults();
        let default = Sensor::of(image).default_method();
        defaults.set(METHOD, ControlValue::Choice(method(default)));
        defaults
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    /// Nothing on an image that is not a raw, which darktable's page says demosaic does
    /// not apply to. The controls not ported are unavailable everywhere, as the session
    /// reports every such control, and so is the method where the photo lists one only.
    fn available(&self, _: &str, _: &Controls, image: &ImageContext) -> bool {
        image.camera.is_some()
    }

    /// The method lists the sensor's, as darktable's combobox for it does (decision 30);
    /// every other choice, every option.
    fn options(&self, control: &str, image: &ImageContext) -> Vec<&'static str> {
        match DEFINITION.control(control).map(|control| control.kind) {
            _ if control == METHOD => Sensor::of(image).methods().to_vec(),
            Some(ControlKind::Choice { options, .. }) => options.to_vec(),
            _ => Vec::new(),
        }
    }

    /// The method, written by the operation's name for it, once off the photo's own. The
    /// other controls take only their defaults, the operation's, so it sets none of them.
    fn bind(&self, values: &ToolValues, _image: &ImageContext, _base: &Base) -> Vec<Setting> {
        let chosen = values
            .choice(METHOD)
            .and_then(|i| OPERATION_CHOICES.get(i as usize));
        chosen
            .and_then(|name| OPERATION_METHODS.iter().position(|m| m == name))
            .map(|index| Setting::new(DEMOSAIC, METHOD_PARAM, Value::Choice(index as u32)))
            .into_iter()
            .collect()
    }
}

#[cfg(test)]
mod tests;
