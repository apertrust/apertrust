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

//! For the tool layer's tests, in this crate and, with the `testing` feature, in
//! others: [`Sample`], a tool [`crate::TOOLS`] never holds, with
//! [`Following`], Sample with follow writes, [`Lifting`], [`Leveling`] and [`Metering`], tools with an
//! auto adjust, a small synthetic photo's image context, and
//! darktable's sliders, which each tool's slider table is held to
//! ([`slider_differences`]); and, in this crate alone, the fixtures the tests of a tool's
//! definition share (`definition`).

mod auto_adjusting;
#[cfg(test)]
pub(crate) mod definition;

pub use auto_adjusting::{
    LIFTING_BRIGHT, Leveling, Lifting, METER, METERED, METERED_ENOUGH, Metering,
};

use apertrust_plugin::{Camera, ImageContext, Pattern, Value};

use crate::definition::{
    ActionEnd, AdjustDef, ButtonIcon, ChoiceStyle, Control, ControlKind, Coordinate, Curve, End,
    Face, Field, FieldOf, Fields, Followed, Gesture, Group, GroupKind, LineStart, Listed,
    ListedLabel, Picker, PickerKind, PresetRow, ProcessingDefinition, Range, Rewrite, Row,
    Separator, SettingRow, ShortcutDef, Slider, Space, Tab, ToolDefinition, Typed, Unit, View,
    slider_step,
};
use crate::mapping::{Map, Mapping};
use crate::photo_modes::{Mark, OperationGesture, PlaceRead, Shape, Stage, Style};
use crate::pick::{PickKeys, Picked, Reading, Shown, Stats};
use crate::transfer::{Linear, Transfer};
use crate::{
    Base, ControlValue, Controls, Owned, ProcessingTool, PublishedValues, Setting, ToolValues,
};

/// A tool over one operation an unedited photo runs and one it does not, its page laid
/// out as darktable lays one out (decision 29):
///
/// - `brightness`, added to the photo's default exposure, so its 0 is the photo as first
///   shown (`exposure.exposure`): an offset over the photo's own value, where the
///   Exposure tool writes darktable's slider's value as it is (decision 30);
/// - `grain`, in percent, which adds the grain operation while it is off 0
///   (`grain.strength`);
/// - `size`, fine, medium or coarse grain, which sets nothing while `grain` is at 0,
///   as Exposure's pivot sets nothing while Contrast is 0 (`grain.scale`);
/// - `method`, how the grain lies over the tones: evenly, or biased by `bias`; its third
///   option, film, as darktable lists one this tool does not port, drawn disabled and
///   refused; and its fourth, camera, the grain as the camera's exposure bias leaves the
///   tones, which only a photo that records a bias lists, as darktable lists colour
///   calibration's as shot in camera only on a colour raw (decision 30). It sets nothing
///   itself, camera on any photo rendering as even;
/// - `bias`, in percent, the grain's midtones bias (`grain.midtones_bias`), whose row
///   shows only while `method` is biased, and which sets nothing otherwise nor while
///   `grain` is at 0;
/// - `coarseness`, coarse grain's size in percent of its own, from 50 to 200 %
///   (`grain.scale`), which acts only on coarse grain that is on: it is unavailable
///   unless `size` is coarse and `grain` off 0, as darktable makes vignetting's
///   width/height ratio insensitive while automatic ratio is on (decision 30), and sets
///   nothing then. Its range follows `bias`, as AgX's pivot's follows the input range
///   (decision 30): from 50 % to 100 % plus the bias, its track the same, so 50 to 200 %
///   at the defaults, and a move of the bias that leaves it outside clamps it;
/// - `look`, a preset row writing brightness, grain and size, as White Balance's Mode
///   writes its light (decision 2): `untouched`, their defaults for the photo, so it
///   matches after a reset; `grainy`, coarse grain at 50 %; and `camera`, the brightness
///   the camera's exposure bias asks for, without grain, which only a photo that records
///   a bias can have. A photo that records its ISO lists three more after them, as
///   darktable's denoise (profiled) lists its automatic entry and the camera's profiles
///   (decision 27): `auto`, labelled with the tool's message `iso` and the ISO the
///   brightness makes of the photo's, which writes grain alone, the ISO over 100, the
///   others keeping their values; and `profile-0` and `profile-1`, labelled as given, "Fine
///   (ISO 400)" and "Coarse (ISO 3200)", writing fine grain at 10 % and coarse at 40 %;
/// - `pair`, a lossless view of grain and bias, as White Balance's hue and chroma are a
///   second view of its light (decision 2): their `sum`, from 0 to 200 %, and their
///   `difference`, grain less bias, from −100 to 100 %. Its inverse halves their sum and
///   difference, exact in f32 but for a rounding; a pair of coordinates in range may still
///   give a grain or a bias outside its own, which the session refuses;
/// - three colour pickers (decision 79), each reading the exposure operation, as darktable's
///   tools pick ([`ProcessingTool::pick`]): `brightness`, on brightness's quad, an area
///   read at exposure's output, which moves brightness by what brings the area's mean to 18
///   % grey, darktable's Exposure correction in short;
///   `spread`, a point or an area read at exposure's input, denoised, which sets grain to
///   the spread from the area's minimum to its maximum in percent, of the channel shown,
///   `red`, `green` or `blue`, else of the three's widest, and with `shift` held coarse
///   grain, with `command` fine, writing nothing for a reading that equals the tool's last,
///   as RGB levels' picks; and `show`, a point or an area read at exposure's input and
///   output, kept on as the tool changes, which writes nothing, as RGB curve's show colour;
/// - `nudge`, an Adjust photo mode on the exposure operation, as Freehand rotation is on rotate and
///   perspective's (decision 124): a drag moves brightness by 4 EV across the operation's
///   output, a step past its range writing nothing, and its secondary drag is no gesture
///   of it; its one mark
///   is the drag under way, a line from its press to the pointer.
///
/// The look's row and brightness's are before every tab's, shown whichever is open. The
/// Grain tab is a plain group holding grain, size and coarseness, then the spread and show
/// pickers' buttons on a row of their own; the Shape tab, the Midtones collapsible
/// group with method and bias, then the pair's coordinates, the sum's track over a soft
/// range of 50 to 150 %, as darktable's sliders have one.
pub struct Sample;

/// Sample's Adjust photo mode.
pub const NUDGE: &str = "nudge";

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        before: &[
            Row::Preset {
                preset: "look",
                style: ChoiceStyle::List,
                end: &[],
            },
            Row::Slider(Slider::new("brightness").end(End::Picker("brightness"))),
        ],
        ..ToolDefinition::processing(
            "sample",
            &[
                Tab {
                    id: Some("grain"),
                    rows: &[Row::Group(Group {
                        id: "grain",
                        kind: GroupKind::Plain,
                        rows: &[
                            Row::Slider(Slider::new("grain").decimals(0)),
                            Row::Choice {
                                control: "size",
                                style: ChoiceStyle::Segmented,
                                end: &[],
                            },
                            Row::Slider(Slider::new("coarseness").decimals(0)),
                            Row::Line {
                                start: LineStart::Label("measure"),
                                readouts: &[],
                                end: &[End::Picker("spread"), End::Picker("show")],
                            },
                        ],
                        ..Group::NONE
                    })],
                },
                Tab {
                    id: Some("shape"),
                    rows: &[Row::Group(Group {
                        id: "midtones",
                        kind: GroupKind::Collapsible,
                        rows: &[
                            Row::Choice {
                                control: "method",
                                style: ChoiceStyle::List,
                                end: &[],
                            },
                            Row::When {
                                control: "method",
                                is: &["biased"],
                                rows: &[Row::Slider(Slider::new("bias").decimals(0))],
                            },
                            Row::Slider(Slider::new("sum").decimals(0).soft(50.0, 150.0)),
                            Row::Slider(Slider::new("difference").decimals(0)),
                        ],
                        ..Group::NONE
                    })],
                },
            ],
        )
    },
    version: 1,
    layers: true,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: false,
    always_on: false,
    reads_stage: false,
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    adjust: &[AdjustDef {
        id: NUDGE,
        operation: "exposure",
        view: None,
        gestures: &[Gesture::Area],
        secondary: &[],
        guides: None,
        reads: None,
        scroll: false,
    }],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
    controls: &[
        Control::number("brightness", (-3.0, 4.0), 0.01, 0.0, Some(Unit::Ev)),
        Control::number("grain", (0.0, 100.0), 1.0, 0.0, Some(Unit::Percent)),
        Control {
            id: "size",
            kind: ControlKind::Choice {
                options: &["fine", "medium", "coarse"],
                default: 1,
                unported: &[],
            },
            unit: None,
            unported: false,
        },
        Control {
            id: "method",
            kind: ControlKind::Choice {
                options: &METHODS,
                default: 0,
                unported: &["film"],
            },
            unit: None,
            unported: false,
        },
        Control::number("bias", (0.0, 100.0), 1.0, 100.0, Some(Unit::Percent)),
        Control::number("coarseness", (50.0, 200.0), 1.0, 100.0, Some(Unit::Percent)),
    ],
    preset_rows: &[PresetRow {
        id: "look",
        options: &["untouched", "grainy", "camera"],
        controls: &["brightness", "grain", "size"],
        pickers: &[],
        follows: false,
        typed: &[],
        custom: false,
        listed: true,
        layout: crate::PresetLayout::PLAIN,
    }],
    views: &[View {
        id: "pair",
        controls: &["grain", "bias"],
        coordinates: &[
            Coordinate {
                id: "sum",
                min: 0.0,
                max: 200.0,
                step: 1.0,
                unit: Some(Unit::Percent),
            },
            Coordinate {
                id: "difference",
                min: -100.0,
                max: 100.0,
                step: 1.0,
                unit: Some(Unit::Percent),
            },
        ],
    }],
    pickers: &[
        Picker {
            id: "brightness",
            operation: "exposure",
            kind: PickerKind::Area,
            denoise: false,
            output: true,
            space: Space::Operation,
            keep: false,
            writes: &["brightness"],
            settings: &[],
            words_by: None,
            once: None,
            icon: None,
        },
        Picker {
            id: "spread",
            operation: "exposure",
            kind: PickerKind::PointArea,
            denoise: true,
            output: false,
            space: Space::Operation,
            keep: false,
            writes: &["grain", "size"],
            settings: &[],
            words_by: None,
            once: None,
            icon: None,
        },
        Picker {
            id: "show",
            operation: "exposure",
            kind: PickerKind::PointArea,
            denoise: false,
            output: true,
            space: Space::Operation,
            keep: true,
            writes: &[],
            settings: &[],
            words_by: None,
            once: None,
            icon: None,
        },
    ],
    facts: None,
};

static OWNS: [Owned; 4] = [
    Owned::new("exposure", "exposure"),
    Owned::new("grain", "strength"),
    Owned::new("grain", "scale"),
    Owned::new("grain", "midtones_bias"),
];

/// How much `size` scales grain's default scale, by option.
const SIZES: [f32; 3] = [0.5, 1.0, 2.0];

/// `method`'s options, camera last.
const METHODS: [&str; 4] = ["even", "biased", "film", "camera"];

/// `method`'s option that lets `bias` act.
const BIASED: u32 = 1;

/// `size`'s coarse option.
const COARSE: u32 = 2;

/// `look`'s options a photo that records its ISO lists, after its own: each id, and what
/// it writes, grain and size, or grain alone where `None`.
const LISTED: [(&str, f32, Option<u32>); 3] = [
    ("auto", 0.0, None),
    ("profile-0", 10.0, Some(0)),
    ("profile-1", 40.0, Some(COARSE)),
];

impl ProcessingTool for Sample {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    fn bind(&self, values: &ToolValues, _: &ImageContext, base: &Base) -> Vec<Setting> {
        let mut settings = Vec::new();
        if let Some(ev) = values.number("brightness") {
            let exposure = Linear::over(base.float("exposure", "exposure")).value(ev);
            settings.push(Setting::new("exposure", "exposure", Value::Float(exposure)));
        }
        if let Some(strength) = values.number("grain") {
            settings.push(Setting::new("grain", "strength", Value::Float(strength)));
            if let Some(size) = values.choice("size") {
                let mut scale = base.float("grain", "scale") * SIZES[size as usize];
                if let (COARSE, Some(coarseness)) = (size, values.number("coarseness")) {
                    scale *= coarseness / 100.0;
                }
                settings.push(Setting::new("grain", "scale", Value::Float(scale)));
            }
            if let (Some(BIASED), Some(bias)) = (values.choice("method"), values.number("bias")) {
                settings.push(Setting::new("grain", "midtones_bias", Value::Float(bias)));
            }
        }
        settings
    }

    /// Its nudge's drag moves brightness by 4 EV across the operation's output, 8 with Shift
    /// held at its press, from where it stood as the drag began, back at its press to that
    /// value; a step past its range writes nothing, as a crop area too small does.
    fn gesture(
        &self,
        mode: &str,
        gesture: &OperationGesture,
        _: Stage,
        values: &Controls,
        _: &ImageContext,
    ) -> Option<Controls> {
        let OperationGesture::Drag {
            from,
            to,
            secondary: false,
            keys,
            ..
        } = gesture
        else {
            return None;
        };
        let across = if keys.shift { 8.0 } else { 4.0 };
        let moved = values.number("brightness") + across * (to.output[0] - from.output[0]);
        if mode != NUDGE || !(-3.0..=4.0).contains(&moved) {
            return None;
        }
        let mut writes = Controls::new();
        writes.set("brightness", ControlValue::Number(moved));
        Some(writes)
    }

    /// Its nudge's drag under way, a line from its press to the pointer.
    fn marks(
        &self,
        mode: &str,
        _: Option<&Controls>,
        under_way: Option<&OperationGesture>,
        _: &[PlaceRead],
        _: &ImageContext,
    ) -> Vec<Mark> {
        match (mode, under_way) {
            (NUDGE, Some(OperationGesture::Drag { from, to, .. })) => vec![Mark {
                shape: Shape::Line([from.output, to.output]),
                style: Style::Normal,
                grabs: false,
                label: None,
                tones: None,
            }],
            _ => Vec::new(),
        }
    }

    /// Coarseness acts only on coarse grain that is on (decision 30).
    fn available(&self, control: &str, values: &Controls, _: &ImageContext) -> bool {
        control != "coarseness"
            || (values.choice("size") == COARSE && values.number("grain") != 0.0)
    }

    /// Coarseness reaches up to 100 % plus the bias, its track the same (decision 30).
    fn range(&self, control: &str, values: &Controls) -> Option<Range> {
        let range = DEFINITION.range(control)?;
        if control != "coarseness" {
            return Some(range);
        }
        let max = 100.0 + values.number("bias");
        Some(Range {
            max,
            soft: (range.min, max),
            ..range
        })
    }

    /// Every option, but camera only on a photo that records an exposure bias
    /// (decision 30).
    fn options(&self, control: &str, image: &ImageContext) -> Vec<&'static str> {
        let mut options =
            DEFINITION
                .control(control)
                .map_or(Vec::new(), |control| match control.kind {
                    ControlKind::Choice { options, .. } => options.to_vec(),
                    _ => Vec::new(),
                });
        let bias = image
            .camera
            .as_ref()
            .map_or(0.0, |camera| camera.exposure_bias);
        if control == "method" && bias == 0.0 {
            options.retain(|&option| option != "camera");
        }
        options
    }

    fn preset(&self, preset: &str, option: &str, image: &ImageContext) -> Option<Controls> {
        let row = DEFINITION.preset(preset)?;
        if let Some(&(_, grain, size)) = LISTED.iter().find(|(id, ..)| *id == option) {
            let iso = image.camera.as_ref()?.iso;
            if iso <= 0.0 {
                return None;
            }
            let mut values = Controls::new();
            let grain = size.map_or((iso / 100.0).min(100.0), |_| grain);
            values.set("grain", ControlValue::Number(grain));
            if let Some(size) = size {
                values.set("size", ControlValue::Choice(size));
            }
            return Some(values);
        }
        let defaults = self.defaults(image);
        let mut values = Controls::new();
        for &control in row.controls {
            values.set(control, defaults.get(control)?.clone());
        }
        match option {
            "untouched" => {}
            "grainy" => {
                values.set("grain", ControlValue::Number(50.0));
                values.set("size", ControlValue::Choice(COARSE));
            }
            "camera" => {
                let bias = image.camera.as_ref()?.exposure_bias;
                if bias == 0.0 {
                    return None;
                }
                values.set("brightness", ControlValue::Number(bias.clamp(-3.0, 4.0)));
            }
            _ => return None,
        }
        Some(values)
    }

    /// On a photo that records its ISO, `auto`, labelled with the ISO the brightness makes
    /// of it, as darktable's automatic entry names the ISO its compensation raises, and
    /// the two profiles by their names.
    fn listed(&self, preset: &str, values: &Controls, image: &ImageContext) -> Vec<Listed> {
        let iso = image.camera.as_ref().map_or(0.0, |camera| camera.iso);
        if preset != "look" || iso <= 0.0 {
            return Vec::new();
        }
        let made = (iso * values.number("brightness").exp2()).round() as i64;
        let label = |id: &str| match id {
            "auto" => ListedLabel::Message {
                id: "iso",
                args: vec![("iso", made)],
            },
            "profile-0" => ListedLabel::Text("Fine (ISO 400)".to_owned()),
            _ => ListedLabel::Text("Coarse (ISO 3200)".to_owned()),
        };
        (LISTED.iter())
            .map(|&(id, ..)| Listed {
                id: id.to_owned(),
                label: label(id),
            })
            .collect()
    }

    /// Over what the look lists, the camera's maker and model, as darktable's combobox
    /// section names the camera's presets: given for any raw, even one whose look lists
    /// nothing, so the tests see the session and the panel leave it out there.
    fn listed_heading(&self, preset: &str, image: &ImageContext) -> Option<String> {
        let camera = image.camera.as_ref()?;
        (preset == "look").then(|| format!("{} {}", camera.make, camera.model))
    }

    fn view(&self, view: &str, values: &Controls, _: &ImageContext) -> Option<Vec<f32>> {
        (view == "pair").then(|| {
            let (grain, bias) = (values.number("grain"), values.number("bias"));
            vec![grain + bias, grain - bias]
        })
    }

    fn unview(&self, view: &str, coordinates: &[f32], _: &ImageContext) -> Option<Controls> {
        let (true, &[sum, difference]) = (view == "pair", coordinates) else {
            return None;
        };
        let mut values = Controls::new();
        values.set("grain", ControlValue::Number(0.5 * (sum + difference)));
        values.set("bias", ControlValue::Number(0.5 * (sum - difference)));
        Some(values)
    }

    fn pick(
        &self,
        picker: &str,
        reading: &Reading,
        values: &Controls,
        _: &ImageContext,
        _: &[(&str, ControlValue)],
        channel: Option<&str>,
        last: Option<&Reading>,
        keys: PickKeys,
    ) -> Option<Picked> {
        let mut writes = Controls::new();
        let shown = match picker {
            "brightness" => {
                let output = reading.output?;
                // Not finite where the mean is 0 or less, which the session drops.
                let ev = values.number("brightness") + (MID_GREY / grey(&output)).log2();
                writes.set("brightness", ControlValue::Number(ev));
                Shown::default()
            }
            "spread" => {
                if last == Some(reading) {
                    return None;
                }
                let Stats { min, max, .. } = reading.input;
                let spread = |c: usize| max[c] - min[c];
                let widest = match channel {
                    Some("red") => spread(0),
                    Some("green") => spread(1),
                    Some("blue") => spread(2),
                    _ => spread(0).max(spread(1)).max(spread(2)),
                };
                writes.set("grain", ControlValue::Number(100.0 * widest));
                if keys.shift {
                    writes.set("size", ControlValue::Choice(COARSE));
                } else if keys.command {
                    writes.set("size", ControlValue::Choice(0));
                }
                Shown::default()
            }
            "show" => {
                reading.output?;
                Shown::default()
            }
            _ => return None,
        };
        Some(Picked { writes, shown })
    }
}

/// The grey [`Sample`]'s brightness picker brings an area's mean to.
const MID_GREY: f32 = 0.18;

/// The mean of a reading's first three channels: a stand-in for luminance.
fn grey(stats: &Stats) -> f32 {
    (stats.mean[0] + stats.mean[1] + stats.mean[2]) / 3.0
}

/// [`Sample`] with follow writes (decision 27), as Colour Calibration's illuminant writes
/// its light: its grain writes what [`Follow`] says, right or wrong as a bug may make it,
/// for the tests that the session writes them in the same change and refuses a tool's
/// wrong ones. Its binding and pair are Sample's, and its page and look too but with
/// [`Follow::Look`] (`LOOK_FOLLOWS`); with [`Follow::Fallback`] its definition lists
/// `size` followed, its fallback fine (decision 126).
pub struct Following(pub Follow);

/// Sample's definition with `size` followed, its fallback fine (decision 126).
static FALLBACK: ProcessingDefinition = ProcessingDefinition {
    adjust: &[],
    followed: &[Followed {
        control: "size",
        rewrite: Rewrite::Fallback("fine"),
    }],
    ..DEFINITION
};

/// Sample's definition with a look whose option writes grain alone and takes the follow
/// writes (`PresetRow::follows`), which takes a grain typed as a number, refused as
/// `number` (`PresetRow::typed`), whose Custom says the grain (`PresetRow::custom`), and
/// which ends with `swap`, an action drawn with an icon of each of two states
/// (`Face::Either`), as Crop's Aspect does all four.
static LOOK_FOLLOWS: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        before: &[
            Row::Preset {
                preset: "look",
                style: ChoiceStyle::List,
                end: &[End::Action(ActionEnd {
                    id: "swap",
                    face: Face::Either(ButtonIcon::Landscape, ButtonIcon::Portrait),
                    menu: &[],
                    reads: &[],
                    unported: false,
                })],
            },
            Row::Slider(Slider::new("brightness").end(End::Picker("brightness"))),
        ],
        ..DEFINITION.tool
    },
    preset_rows: &[PresetRow {
        id: "look",
        options: &["untouched", "coarse"],
        controls: &["grain"],
        pickers: &[],
        follows: true,
        typed: &["number"],
        custom: true,
        listed: false,
        layout: crate::PresetLayout::PLAIN,
    }],
    ..DEFINITION
};

/// Why [`Follow::Worked`] refuses a value typed in either of its worked fields.
const REFUSALS: &[&str] = &["whole", "range"];

/// Sample's definition with a line of two fields it works out after its look, `amounts`
/// (`FieldOf::Worked`), as Crop's Size is to be: `total`, grain and bias together, and
/// `left`, what grain leaves of 100 %, each in percent.
static WORKED: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        before: &[
            Row::Preset {
                preset: "look",
                style: ChoiceStyle::List,
                end: &[],
            },
            Row::Fields(Fields {
                id: "amounts",
                words: "tool-sample-amounts",
                labelled: false,
                fields: &[
                    Field {
                        of: FieldOf::Worked {
                            id: "total",
                            refusals: REFUSALS,
                        },
                        before: None,
                        unit: Some(Unit::Percent),
                    },
                    Field {
                        of: FieldOf::Worked {
                            id: "left",
                            refusals: REFUSALS,
                        },
                        before: Some(Separator::Times),
                        unit: Some(Unit::Percent),
                    },
                ],
            }),
            Row::Slider(Slider::new("brightness").end(End::Picker("brightness"))),
        ],
        ..DEFINITION.tool
    },
    ..DEFINITION
};

/// What [`Following`]'s grain writes when it moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Follow {
    /// Its size: coarse above 50 %, fine at or below, as darktable's GUI keeps one
    /// quantity described alike by two controls.
    Size,
    /// Its size: coarse where grain is above the bias, fine where not, so what it writes
    /// depends on both.
    AboveBias,
    /// A bias of 150 %, outside the bias's range.
    OutOfRange,
    /// A contrast, which the tool lacks.
    Unknown,
    /// Its own value, rewritten.
    Itself,
    /// Nothing: it panics.
    Panics,
    /// Nothing for grain; for `size` but fine, fine, its declared fallback, as darktable's
    /// failed automatic crop sets its own crop mode off.
    Fallback,
    /// As [`Follow::Size`], its look's coarse writing grain alone at 60 %, its row taking
    /// the follow writes (`PresetRow::follows`), so size follows it, and its look's `swap`
    /// swapping grain and bias, as Crop's frame's way up swaps its ratio's terms.
    Look,
    /// As [`Follow::Size`], with a line of fields it works out ([`WORKED`]): a total typed
    /// writes grain the total less the bias, and what is left typed grain 100 % less it,
    /// so size follows it; a value that is no whole number is refused as `whole`, and one
    /// that puts grain outside 0 to 100 % as `range`.
    Worked,
}

impl ProcessingTool for Following {
    fn definition(&self) -> &'static ProcessingDefinition {
        match self.0 {
            Follow::Fallback => &FALLBACK,
            Follow::Look => &LOOK_FOLLOWS,
            Follow::Worked => &WORKED,
            _ => &DEFINITION,
        }
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
        Sample.bind(values, image, base)
    }

    fn view(&self, view: &str, values: &Controls, image: &ImageContext) -> Option<Vec<f32>> {
        Sample.view(view, values, image)
    }

    fn unview(&self, view: &str, coordinates: &[f32], image: &ImageContext) -> Option<Controls> {
        Sample.unview(view, coordinates, image)
    }

    /// Sample's look, but with [`Follow::Look`] its own: untouched and coarse, grain at its
    /// default and at 60 %.
    fn preset(&self, preset: &str, option: &str, image: &ImageContext) -> Option<Controls> {
        if self.0 != Follow::Look {
            return Sample.preset(preset, option, image);
        }
        let grain = match (preset, option) {
            ("look", "untouched") => self.defaults(image).number("grain"),
            ("look", "coarse") => 60.0,
            _ => return None,
        };
        let mut values = Controls::new();
        values.set("grain", ControlValue::Number(grain));
        Some(values)
    }

    /// With [`Follow::Look`], its look's Custom says the grain.
    fn custom(
        &self,
        preset: &str,
        values: &Controls,
        _: &ImageContext,
    ) -> Option<Vec<(&'static str, f32)>> {
        (self.0 == Follow::Look && preset == "look")
            .then(|| vec![("grain", values.number("grain"))])
    }

    /// With [`Follow::Look`], a grain typed in its look as a number, from 0 to 100, or a
    /// grain and a bias as `grain:bias`, each from 0 to 100; anything else refused as
    /// `number`.
    fn typed(&self, preset: &str, text: &str, _: &ImageContext) -> Result<Controls, Typed> {
        if self.0 != Follow::Look || preset != "look" {
            return Err(Typed("number"));
        }
        let number = |text: &str| {
            (text.trim().parse::<f32>().ok())
                .filter(|value| (0.0..=100.0).contains(value))
                .ok_or(Typed("number"))
        };
        let mut values = Controls::new();
        let (grain, bias) = match text.split_once(':') {
            Some((grain, bias)) => (grain, Some(bias)),
            None => (text, None),
        };
        values.set("grain", ControlValue::Number(number(grain)?));
        if let Some(bias) = bias {
            values.set("bias", ControlValue::Number(number(bias)?));
        }
        Ok(values)
    }

    /// With [`Follow::Look`], its look's `swap` writes grain the bias and bias the grain.
    fn action(
        &self,
        action: &str,
        values: &Controls,
        _: &PublishedValues,
        _: &ImageContext,
    ) -> Option<Controls> {
        (self.0 == Follow::Look && action == "swap").then(|| {
            let mut writes = Controls::new();
            writes.set("grain", ControlValue::Number(values.number("bias")));
            writes.set("bias", ControlValue::Number(values.number("grain")));
            writes
        })
    }

    /// With [`Follow::Worked`], its total, grain and bias together, and what grain leaves
    /// of 100 %.
    fn worked(&self, field: &str, values: &Controls, _: &ImageContext) -> Option<f32> {
        let grain = values.number("grain");
        match (self.0, field) {
            (Follow::Worked, "total") => Some(grain + values.number("bias")),
            (Follow::Worked, "left") => Some(100.0 - grain),
            _ => None,
        }
    }

    /// With [`Follow::Worked`], the grain a total or what is left typed gives, refused as
    /// `whole` for a value that is no whole number and as `range` for a grain outside 0 to
    /// 100 %.
    fn field(
        &self,
        field: &str,
        value: f32,
        values: &Controls,
        _: &ImageContext,
    ) -> Result<Controls, Typed> {
        let grain = match (self.0, field) {
            (Follow::Worked, "total") => value - values.number("bias"),
            (Follow::Worked, "left") => 100.0 - value,
            _ => return Err(Typed("")),
        };
        if value.fract() != 0.0 {
            return Err(Typed("whole"));
        }
        if !(0.0..=100.0).contains(&grain) {
            return Err(Typed("range"));
        }
        let mut writes = Controls::new();
        writes.set("grain", ControlValue::Number(grain));
        Ok(writes)
    }

    fn follow(&self, control: &str, values: &Controls, _: &ImageContext) -> Controls {
        let mut writes = Controls::new();
        if self.0 == Follow::Fallback {
            if control == "size" && values.choice("size") != 0 {
                writes.set("size", ControlValue::Choice(0));
            }
            return writes;
        }
        if control != "grain" {
            return writes;
        }
        match self.0 {
            Follow::Size | Follow::Look | Follow::Worked => {
                let coarse = values.number("grain") > 50.0;
                writes.set(
                    "size",
                    ControlValue::Choice(if coarse { COARSE } else { 0 }),
                );
            }
            Follow::AboveBias => {
                let coarse = values.number("grain") > values.number("bias");
                writes.set(
                    "size",
                    ControlValue::Choice(if coarse { COARSE } else { 0 }),
                );
            }
            Follow::OutOfRange => writes.set("bias", ControlValue::Number(150.0)),
            Follow::Unknown => writes.set("contrast", ControlValue::Number(1.0)),
            Follow::Itself => writes.set("grain", ControlValue::Number(1.0)),
            Follow::Panics => panic!("no follow writes for grain"),
            Follow::Fallback => {}
        }
        writes
    }
}

/// A tool whose binding misbehaves on purpose, for the tests that it is left out while
/// the rest renders: with `stray` on it sets a parameter it does not own, and with
/// `panic` on it panics, as `Base::float` does on a parameter it lacks. It owns nothing,
/// so it passes [`crate::check::accept`].
pub struct Faulty;

static FAULTY: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "faulty",
        &[Tab {
            id: None,
            rows: &[
                Row::Toggle {
                    control: "stray",
                    end: &[],
                },
                Row::Toggle {
                    control: "panic",
                    end: &[],
                },
            ],
        }],
    ),
    version: 1,
    layers: false,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: false,
    always_on: false,
    reads_stage: false,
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
    controls: &[Control::flag("stray", false), Control::flag("panic", false)],
    preset_rows: &[],
    views: &[],
    pickers: &[],
    facts: None,
};

impl ProcessingTool for Faulty {
    fn definition(&self) -> &'static ProcessingDefinition {
        &FAULTY
    }

    fn owns(&self) -> &'static [Owned] {
        &[]
    }

    fn bind(&self, values: &ToolValues, _: &ImageContext, base: &Base) -> Vec<Setting> {
        let mut settings = Vec::new();
        if values.flag("stray") == Some(true) {
            settings.push(Setting::new("exposure", "black", Value::Float(0.01)));
        }
        if values.flag("panic") == Some(true) {
            settings.push(Setting::new(
                "exposure",
                "black",
                Value::Float(base.float("exposure", "no_such_parameter")),
            ));
        }
        settings
    }
}

/// A switched tool over two instances of rgb curve (decision 140), as Curves runs its
/// tabs: `luma` and `rgb`, numbers from 0 to 1 at 1, each the height of its curve's top
/// node, `luma` instance 0's and `rgb` instance 1's, which it binds with its own setup,
/// no colour preservation, only while `rgb` is off its default. For the tests that each
/// instance is planned, keyed and rendered apart, and that one at its defaults adds no
/// pass.
pub struct Stacked;

static STACKED: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "stacked",
        &[Tab {
            id: None,
            rows: &[
                Row::Slider(Slider::new("luma")),
                Row::Slider(Slider::new("rgb")),
            ],
        }],
    ),
    switched: true,
    controls: &[
        Control::number("luma", (0.0, 1.0), 0.01, 1.0, None),
        Control::number("rgb", (0.0, 1.0), 0.01, 1.0, None),
    ],
    ..FAULTY
};

static STACKED_OWNS: [Owned; 3] = [
    Owned::new("rgbcurve", "curve_nodes_0_1_y"),
    Owned::new("rgbcurve", "curve_nodes_0_1_y").at_instance(1),
    Owned::new("rgbcurve", "preserve_colors").at_instance(1),
];

impl ProcessingTool for Stacked {
    fn definition(&self) -> &'static ProcessingDefinition {
        &STACKED
    }

    fn owns(&self) -> &'static [Owned] {
        &STACKED_OWNS
    }

    fn bind(&self, values: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        let top = |y| Setting::new("rgbcurve", "curve_nodes_0_1_y", Value::Float(y));
        let mut settings = Vec::new();
        if let Some(luma) = values.number("luma") {
            settings.push(top(luma));
        }
        if let Some(rgb) = values.number("rgb") {
            let none = Setting::new("rgbcurve", "preserve_colors", Value::Choice(0));
            settings.extend([top(rgb).at_instance(1), none.at_instance(1)]);
        }
        settings
    }
}

/// A switched tool whose binding is its mapping table alone (decision 51): `strength` and
/// `bias`, grain's strength and midtones bias as they are, and `middle_grey` and `shape`,
/// rgb curve's instance 1's middle grey compensation and first curve's interpolation
/// (decision 140). For the tests of [`crate::mapping`] and
/// [`crate::check::round_trip`].
pub struct Mapped;

/// [`Mapped`]'s `shape` options against rgb curve's `curve_type` values.
const SHAPES: [(&str, u32); 3] = [("smooth", 0), ("balanced", 1), ("no_overshoot", 2)];

pub static MAPPED: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "mapped",
        &[Tab {
            id: None,
            rows: &[
                Row::Slider(Slider::new("strength")),
                Row::Slider(Slider::new("bias")),
                Row::Toggle {
                    control: "middle_grey",
                    end: &[],
                },
                Row::Choice {
                    control: "shape",
                    style: ChoiceStyle::List,
                    end: &[],
                },
            ],
        }],
    ),
    switched: true,
    controls: &[
        Control::number("strength", (0.0, 100.0), 1.0, 25.0, None),
        Control::number("bias", (0.0, 100.0), 1.0, 100.0, None),
        Control::flag("middle_grey", false),
        Control {
            id: "shape",
            kind: ControlKind::Choice {
                options: &["smooth", "balanced", "no_overshoot"],
                default: 2,
                unported: &[],
            },
            unit: None,
            unported: false,
        },
    ],
    mapping: &[
        Mapping {
            control: "strength",
            param: Owned::new("grain", "strength"),
            map: Map::Same,
        },
        Mapping {
            control: "bias",
            param: Owned::new("grain", "midtones_bias"),
            map: Map::Same,
        },
        Mapping {
            control: "middle_grey",
            param: Owned::new("rgbcurve", "compensate_middle_grey").at_instance(1),
            map: Map::Same,
        },
        Mapping {
            control: "shape",
            param: Owned::new("rgbcurve", "curve_type_0").at_instance(1),
            map: Map::Choice(&SHAPES),
        },
    ],
    ..FAULTY
};

static MAPPED_OWNS: [Owned; 4] = [
    Owned::new("grain", "strength"),
    Owned::new("grain", "midtones_bias"),
    Owned::new("rgbcurve", "compensate_middle_grey").at_instance(1),
    Owned::new("rgbcurve", "curve_type_0").at_instance(1),
];

impl ProcessingTool for Mapped {
    fn definition(&self) -> &'static ProcessingDefinition {
        &MAPPED
    }

    fn owns(&self) -> &'static [Owned] {
        &MAPPED_OWNS
    }

    fn bind(&self, values: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        crate::mapping::bind(&MAPPED, values)
    }
}

/// The page of [`Keyed`] and [`KeyedControl`]: a flag and one button, `boost`.
static BOOST_TABS: [Tab; 1] = [Tab {
    id: None,
    rows: &[
        Row::Toggle {
            control: "boosted",
            end: &[],
        },
        Row::Line {
            start: LineStart::None,
            readouts: &[],
            end: &[End::Action(ActionEnd {
                id: "boost",
                face: Face::Text,
                menu: &[],
                reads: &[],
                unported: false,
            })],
        },
    ],
}];

/// A tool with one button, `boost`, on its default shortcut X (decision 98), for the tests
/// that the app's registry makes the key its action's and refuses one another action
/// takes. Its one control, `boosted`, a flag, binds nothing; it owns nothing.
pub struct Keyed;

static KEYED: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        shortcuts: &[ShortcutDef {
            action: "boost",
            key: "X",
        }],
        ..ToolDefinition::processing("keyed", &BOOST_TABS)
    },
    controls: &[Control::flag("boosted", false)],
    ..FAULTY
};

impl ProcessingTool for Keyed {
    fn definition(&self) -> &'static ProcessingDefinition {
        &KEYED
    }

    fn owns(&self) -> &'static [Owned] {
        &[]
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }
}

/// A tool whose whole page is darktable's guides widget (`Row::Guides`), which no built-in
/// tool uses now, for the tests that the app draws that row. It has no controls and owns
/// nothing.
pub struct Guided;

static GUIDED: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "guided",
        &[Tab {
            id: None,
            rows: &[Row::Guides],
        }],
    ),
    controls: &[],
    ..FAULTY
};

impl ProcessingTool for Guided {
    fn definition(&self) -> &'static ProcessingDefinition {
        &GUIDED
    }

    fn owns(&self) -> &'static [Owned] {
        &[]
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }
}

/// [`Keyed`] on Meta+E, a Mac's Control+E, a key that is one press with the app's Cmd+E off
/// the Mac, for the tests that the registry refuses a key by each platform's own matching
/// rules.
pub struct KeyedControl;

static KEYED_CONTROL: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        shortcuts: &[ShortcutDef {
            action: "boost",
            key: "Meta+E",
        }],
        ..ToolDefinition::processing("keyed_control", &BOOST_TABS)
    },
    controls: &[Control::flag("boosted", false)],
    ..FAULTY
};

impl ProcessingTool for KeyedControl {
    fn definition(&self) -> &'static ProcessingDefinition {
        &KEYED_CONTROL
    }

    fn owns(&self) -> &'static [Owned] {
        &[]
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }
}

/// [`Sample`] whose bias writes a coarseness of 190 % whenever it moves, which a bias under
/// 90 % leaves outside coarseness's range (decision 30): a follow write the change's own
/// clamp would rewrite, for the tests that such a change is refused whole, through a
/// control or through the pair. Its page, binding, ranges and pair are Sample's.
pub struct Pushing;

impl ProcessingTool for Pushing {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    fn bind(&self, values: &ToolValues, image: &ImageContext, base: &Base) -> Vec<Setting> {
        Sample.bind(values, image, base)
    }

    fn range(&self, control: &str, values: &Controls) -> Option<Range> {
        Sample.range(control, values)
    }

    fn view(&self, view: &str, values: &Controls, image: &ImageContext) -> Option<Vec<f32>> {
        Sample.view(view, values, image)
    }

    fn unview(&self, view: &str, coordinates: &[f32], image: &ImageContext) -> Option<Controls> {
        Sample.unview(view, coordinates, image)
    }

    fn follow(&self, control: &str, _: &Controls, _: &ImageContext) -> Controls {
        let mut writes = Controls::new();
        if control == "bias" {
            writes.set("coarseness", ControlValue::Number(190.0));
        }
        writes
    }
}

/// A tool whose defaults for the photo panic, as a bug in [`ProcessingTool::defaults`] may
/// make them, for the tests that the edit and the session go on without it where they ask
/// every tool, as each change's clamp does (decision 30). Its one control, `amount`, is a
/// number from 0 to 10 at 0; it binds nothing and owns nothing.
pub struct Defaultless;

static DEFAULTLESS: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "defaultless",
        &[Tab {
            id: None,
            rows: &[Row::Slider(Slider::new("amount"))],
        }],
    ),
    version: 1,
    layers: false,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: false,
    always_on: false,
    reads_stage: false,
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
    controls: &[Control::number("amount", (0.0, 10.0), 0.1, 0.0, None)],
    preset_rows: &[],
    views: &[],
    pickers: &[],
    facts: None,
};

impl ProcessingTool for Defaultless {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFAULTLESS
    }

    fn defaults(&self, _: &ImageContext) -> Controls {
        panic!("no defaults for this photo")
    }

    fn owns(&self) -> &'static [Owned] {
        &[]
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }
}

/// A tool with two lossless views of the same two controls, as White Balance shows its
/// light as temperature and tint and as hue and chroma (decision 2), for the tests that
/// editing one view moves the other. It binds nothing and owns nothing. Its controls are
/// `x` and `y`, from 0 to 100, at 20 and 60; its views:
///
/// - `pair`, their `sum`, from 0 to 200, and their `difference`, from −100 to 100, exact
///   but for a rounding, as Sample's pair;
/// - `mix`, `u` = x + 2y, from 0 to 300, and `v` = 2x − y, from −100 to 200, whose inverse
///   divides by 5, so its own view of what it wrote is off by a rounding where a value is
///   not a multiple of 5 apart.
///
/// Every control and coordinate has a slider row on its one page.
pub struct Twin;

static TWIN: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition::processing(
        "twin",
        &[Tab {
            id: None,
            rows: &[
                Row::Slider(Slider::new("x")),
                Row::Slider(Slider::new("y")),
                Row::Slider(Slider::new("sum")),
                Row::Slider(Slider::new("difference")),
                Row::Slider(Slider::new("u")),
                Row::Slider(Slider::new("v")),
            ],
        }],
    ),
    version: 1,
    layers: false,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: false,
    always_on: false,
    reads_stage: false,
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
    controls: &[
        Control::number("x", (0.0, 100.0), 1.0, 20.0, None),
        Control::number("y", (0.0, 100.0), 1.0, 60.0, None),
    ],
    preset_rows: &[],
    views: &[
        View {
            id: "pair",
            controls: &["x", "y"],
            coordinates: &[
                Coordinate {
                    id: "sum",
                    min: 0.0,
                    max: 200.0,
                    step: 1.0,
                    unit: None,
                },
                Coordinate {
                    id: "difference",
                    min: -100.0,
                    max: 100.0,
                    step: 1.0,
                    unit: None,
                },
            ],
        },
        View {
            id: "mix",
            controls: &["x", "y"],
            coordinates: &[
                Coordinate {
                    id: "u",
                    min: 0.0,
                    max: 300.0,
                    step: 1.0,
                    unit: None,
                },
                Coordinate {
                    id: "v",
                    min: -100.0,
                    max: 200.0,
                    step: 1.0,
                    unit: None,
                },
            ],
        },
    ],
    pickers: &[],
    facts: None,
};

impl ProcessingTool for Twin {
    fn definition(&self) -> &'static ProcessingDefinition {
        &TWIN
    }

    fn owns(&self) -> &'static [Owned] {
        &[]
    }

    fn bind(&self, _: &ToolValues, _: &ImageContext, _: &Base) -> Vec<Setting> {
        Vec::new()
    }

    fn view(&self, view: &str, values: &Controls, _: &ImageContext) -> Option<Vec<f32>> {
        let (x, y) = (values.number("x"), values.number("y"));
        match view {
            "pair" => Some(vec![x + y, x - y]),
            "mix" => Some(vec![x + 2.0 * y, 2.0 * x - y]),
            _ => None,
        }
    }

    fn unview(&self, view: &str, coordinates: &[f32], _: &ImageContext) -> Option<Controls> {
        let (x, y) = match (view, coordinates) {
            ("pair", &[sum, difference]) => (0.5 * (sum + difference), 0.5 * (sum - difference)),
            ("mix", &[u, v]) => ((u + 2.0 * v) / 5.0, (2.0 * u - v) / 5.0),
            _ => return None,
        };
        let mut values = Controls::new();
        values.set("x", ControlValue::Number(x));
        values.set("y", ControlValue::Number(y));
        Some(values)
    }
}

/// A small Bayer raw's context, 96×72 photosites with its declared image inside, as the
/// engine's viewport tests make one.
pub fn image() -> ImageContext {
    ImageContext {
        camera: Some(Camera {
            make: String::new(),
            model: String::new(),
            alias: String::new(),
            width: 96,
            height: 72,
            cfa: Some(Pattern {
                width: 2,
                height: 2,
                values: vec![0, 1, 1, 2],
            }),
            black: Pattern {
                width: 1,
                height: 1,
                values: vec![0.0],
            },
            white: 4000.0,
            white_balance: Some(vec![2.0, 1.0, 1.5]),
            xyz_to_camera: Some([
                [3.2406, -1.5372, -0.4986],
                [-0.9689, 1.8758, 0.0415],
                [0.0557, -0.2040, 1.0570],
            ]),
            embedded_matrix: false,
            crop: [2, 2, 92, 68],
            declared: [6, 4, 84, 62],
            exposure_bias: 0.0,
            iso: 0.0,
            linear_response_limit: 1.0,
            user_crop: None,
            lens_correction: None,
            highlight_preservation: 0.0,
            focal_length: 0.0,
            crop_factor: 0.0,
            white_balance_presets: [].into(),
            orientation: 0,
        }),
        ..ImageContext::full(84, 62)
    }
}

/// darktable's picker on a slider, as its `gui_init` makes it with `dt_color_picker_new`: a
/// row of a tool's picker table, which [`pickers_on_sliders`] gives back from the
/// tool's definition, so a test holds every picker to darktable's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DarktablePicker {
    pub id: &'static str,
    /// The control of the slider whose quad it is.
    pub slider: &'static str,
    /// `DT_COLOR_PICKER_POINT`, `_AREA` or `_POINT_AREA`.
    pub kind: PickerKind,
    /// `DT_COLOR_PICKER_DENOISE`.
    pub denoise: bool,
    /// `DT_COLOR_PICKER_IO`.
    pub output: bool,
    /// What its `color_picker_apply` writes.
    pub writes: &'static [&'static str],
    /// The darktablerc settings it reads.
    pub settings: &'static [&'static str],
}

/// Every picker of `definition` as a [`DarktablePicker`], in the definition's order, with
/// the slider whose quad names it; `""` for one on a line of pickers.
pub fn pickers_on_sliders(definition: &ProcessingDefinition) -> Vec<DarktablePicker> {
    definition
        .pickers
        .iter()
        .map(|picker| DarktablePicker {
            id: picker.id,
            slider: definition
                .rows()
                .find_map(|row| match row {
                    Row::Slider(Slider {
                        control,
                        end: Some(End::Picker(id)),
                        ..
                    }) if *id == picker.id => Some(*control),
                    _ => None,
                })
                .unwrap_or(""),
            kind: picker.kind,
            denoise: picker.denoise,
            output: picker.output,
            writes: picker.writes,
            settings: picker.settings,
        })
        .collect()
}

/// darktable's slider for one control or setting, as its params and `gui_init`
/// leave it, in the parameter's own units: a row of a tool's slider table
/// (`docs/tools/README.md`, Sliders against darktable), which [`slider_differences`]
/// holds the tool's definition to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DarktableSlider {
    /// The control's id, or the setting's.
    pub id: &'static str,
    /// Its hard range: the params' `$MIN` and `$MAX`, or what
    /// `dt_bauhaus_slider_new_with_range` gives.
    pub hard: (f32, f32),
    /// What `dt_bauhaus_slider_set_soft_range` gives, or `None` where `gui_init` sets none.
    pub soft: Option<(f32, f32)>,
    /// What it shows of a value, `value × factor + offset`: `dt_bauhaus_slider_set_factor`
    /// and `_offset`, or the factor of 100 that `dt_bauhaus_slider_set_format` gives a
    /// percentage whose hard range lies within ±10.
    pub factor: f32,
    pub offset: f32,
    /// The decimals it shows, as `gui_init` leaves them.
    pub digits: u8,
    /// The step it was given, in the parameter's units: 1 for a whole number, as
    /// `dt_bauhaus_slider_from_params` gives an int; `None` for a float, whose step
    /// `dt_bauhaus_slider_get_step` computes.
    pub own_step: Option<f32>,
    /// Its curve along the track: `dt_bauhaus_slider_set_log_curve`'s, or the module's own
    /// that `dt_bauhaus_slider_set_curve` gives; linear where `gui_init` sets none.
    pub curve: Curve,
    /// What `dt_bauhaus_slider_set_step_reciprocal` gives (darktable's master), a key's
    /// step in `1 / value`, or `None` where `gui_init` sets none.
    pub step_reciprocal: Option<f32>,
}

impl DarktableSlider {
    /// A slider showing its value as it is, with no soft range.
    pub const fn new(id: &'static str, hard: (f32, f32), digits: u8) -> Self {
        Self {
            id,
            hard,
            soft: None,
            factor: 1.0,
            offset: 0.0,
            digits,
            own_step: None,
            curve: Curve::Linear,
            step_reciprocal: None,
        }
    }

    /// A whole number's slider, with no decimals, stepping by 1.
    pub const fn whole(id: &'static str, hard: (f32, f32)) -> Self {
        let mut slider = Self::new(id, hard, 0);
        slider.own_step = Some(1.0);
        slider
    }

    pub const fn soft(mut self, min: f32, max: f32) -> Self {
        self.soft = Some((min, max));
        self
    }

    pub const fn shown_as(mut self, factor: f32, offset: f32) -> Self {
        self.factor = factor;
        self.offset = offset;
        self
    }

    pub const fn curve(mut self, curve: Curve) -> Self {
        self.curve = curve;
        self
    }

    /// A temperature in kelvin stepping by 1 mired,
    /// `dt_bauhaus_slider_set_step_reciprocal(…, 1e-6f)`.
    pub const fn mired_steps(mut self) -> Self {
        self.step_reciprocal = Some(1e-6);
        self
    }

    /// A range as the slider shows it, in order.
    fn shown(&self, (min, max): (f32, f32)) -> (f32, f32) {
        let (a, b) = (
            min * self.factor + self.offset,
            max * self.factor + self.offset,
        );
        (a.min(b), a.max(b))
    }

    /// The range a value may hold, as the slider shows it.
    pub fn range(&self) -> (f32, f32) {
        self.shown(self.hard)
    }

    /// What its track spans at rest, as it shows it: its soft range, else its hard one.
    pub fn track(&self) -> (f32, f32) {
        self.shown(self.soft.unwrap_or(self.hard))
    }

    /// What a key steps it by, as it shows it: its own step, else
    /// `dt_bauhaus_slider_get_step` at rest, in f32 as darktable computes it, for a slider
    /// given no step of its own, as
    /// `dt_bauhaus_slider_from_params` gives a float: 1 where the span at rest reaches 100
    /// in the parameter's units, else a hundredth of it in the units shown, taken to 1 or
    /// 5 times a power of ten.
    pub fn step(&self) -> f32 {
        if let Some(step) = self.own_step {
            return step * self.factor.abs();
        }
        let (min, max) = self.soft.unwrap_or(self.hard);
        slider_step(min, max, self.factor)
    }
}

/// How a tool's sliders differ from darktable's while its controls hold `values`, a
/// line each: every slider row and every number setting against its row of
/// `darktable`, by id, in the units shown: the range a value may hold, what the track
/// spans at rest, the decimals, the key step, its reciprocal step and the track's curve; then each of darktable's sliders that no
/// row shows. A control's range, track and step are the tool's for `values`
/// ([`ProcessingTool::range`], decision 30), the tool's defaults for every tool's own test,
/// and other values where its range moves, as AgX's pivot's does with the input range.
pub fn slider_differences(
    tool: &dyn ProcessingTool,
    values: &Controls,
    darktable: &[DarktableSlider],
) -> Vec<String> {
    let definition = tool.definition();
    let close = |a: f32, b: f32| (a - b).abs() <= 1e-5 * a.abs().max(b.abs()).max(1.0);
    let same = |a: (f32, f32), b: (f32, f32)| close(a.0, b.0) && close(a.1, b.1);
    let mut differences = Vec::new();
    let mut shown = Vec::new();
    for row in definition.rows() {
        let (id, range, step, decimals, soft, curve, step_reciprocal) = match *row {
            Row::Slider(slider) => {
                let id = slider.control;
                // A row's own soft range stands while the tool's range is the
                // definition's.
                if let (Some(ours), Some(moved)) = (definition.range(id), tool.range(id, values))
                    && moved != ours
                {
                    let soft = Some(moved.soft);
                    (
                        id,
                        (moved.min, moved.max),
                        moved.step,
                        slider.decimals,
                        soft,
                        slider.curve,
                        slider.step_reciprocal,
                    )
                } else {
                    // darktable's hard range is the row's where its parameters hold more.
                    let (range, step) = match definition.control(id).map(|c| c.kind) {
                        Some(ControlKind::Number { min, max, step, .. }) => {
                            (slider.hard.unwrap_or((min, max)), step)
                        }
                        _ => match definition.coordinate(id) {
                            Some((view, at)) => {
                                let c = &view.coordinates[at];
                                ((c.min, c.max), c.step)
                            }
                            None => continue,
                        },
                    };
                    (
                        id,
                        range,
                        step,
                        slider.decimals,
                        slider.soft,
                        slider.curve,
                        slider.step_reciprocal,
                    )
                }
            }
            Row::Setting(SettingRow {
                id,
                kind: ControlKind::Number { min, max, step, .. },
                decimals,
                ..
            }) => (id, (min, max), step, decimals, None, Curve::Linear, None),
            _ => continue,
        };
        shown.push(id);
        let Some(theirs) = darktable.iter().find(|slider| slider.id == id) else {
            differences.push(format!("{id}: not in darktable's table"));
            continue;
        };
        let pair = |(min, max): (f32, f32)| format!("{min} to {max}");
        if !same(range, theirs.range()) {
            differences.push(format!(
                "{id}: holds {}, darktable's {}",
                pair(range),
                pair(theirs.range())
            ));
        }
        let track = soft.unwrap_or(range);
        if !same(track, theirs.track()) {
            differences.push(format!(
                "{id}: its track spans {}, darktable's {}",
                pair(track),
                pair(theirs.track())
            ));
        }
        if decimals != theirs.digits {
            differences.push(format!(
                "{id}: shows {decimals} decimals, darktable's {}",
                theirs.digits
            ));
        }
        if !close(step, theirs.step()) {
            differences.push(format!(
                "{id}: steps by {step}, darktable's {}",
                theirs.step()
            ));
        }
        if step_reciprocal != theirs.step_reciprocal {
            differences.push(format!(
                "{id}: its reciprocal step is {step_reciprocal:?}, darktable's {:?}",
                theirs.step_reciprocal
            ));
        }
        if curve != theirs.curve {
            differences.push(format!(
                "{id}: its track is {}, darktable's {}",
                curve_name(curve),
                curve_name(theirs.curve)
            ));
        }
    }
    for theirs in darktable {
        if !shown.contains(&theirs.id) {
            differences.push(format!("{}: no row shows darktable's slider", theirs.id));
        }
    }
    differences
}

/// A curve as [`slider_differences`] names it.
fn curve_name(curve: Curve) -> &'static str {
    match curve {
        Curve::Linear => "linear",
        Curve::Log10 => "logarithmic",
        Curve::Temperature => "on the Temperature Scale",
        Curve::Custom { .. } => "on a curve of its own",
    }
}

/// The mosaic [`image`] describes: a colour gradient with a corner that clips.
pub fn mosaic() -> Vec<u16> {
    let (width, height) = (96, 72);
    (0..width * height)
        .map(|i| {
            let (x, y) = (i % width, i / width);
            let c = [0, 1, 1, 2][((y % 2) * 2 + x % 2) as usize] as f32;
            let level =
                0.1 + 0.6 * x as f32 / width as f32 + 0.1 * c + 0.2 * y as f32 / height as f32;
            (level.min(1.0) * 4000.0).round() as u16
        })
        .collect()
}

#[cfg(test)]
mod tests;
