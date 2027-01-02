// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2021-2026  darktable developers (ported from src/iop/crop.c)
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

//! Crop (`docs/tools/crop.md`): darktable's crop as the user edits with it, in the first
//! pass (decision 2), its page darktable's: the Aspect list, which takes a typed ratio,
//! with the frame's way up at its end; then Size, the window in pixels, typed, a
//! deliberate difference; Show guides, a setting of the app; and the Margins, a
//! collapsible group of four sliders.
//!
//! It drives `crop`, which an unedited photo does not run, and is switched (decision
//! 32): off until a command writes a control, then on with darktable's defaults, its
//! margins a DNG's user crop where the photo has one, else the whole frame. It owns
//! every parameter of `crop`, each a control under its field name: the margins stored as
//! their sliders show them, each in percent from its own edge, and the aspect's two
//! terms, which the Aspect row and the flip write. darktable's `gui_changed` and aspect
//! callback hold the frame at the aspect: its follow writes, through the frame's maths in
//! `frame.rs`, on crop's input ([`ImageContext::stage`], `reads_stage`). Orientation's four
//! turns move the margins with the photo, as darktable's `_crop_handle_flip` does: its
//! writes after another tool's action ([`turned`], decision 27).
//!
//! The last aspect chosen, darktable's `plugins/darkroom/crop/ratio_d` and `_n`, which
//! darktable writes into a new crop at −1:−1, is a setting of the app's (`REMEMBERED`),
//! the original image's terms at first ([`ORIGINAL`]), where darktable's are freehand's:
//! the tool's defaults stay −1:−1, which the operation renders as freehand.

pub mod frame;
pub mod on_photo;

use apertrust_color::crop::window;
use apertrust_plugin::{ImageContext, Value};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    ActionEnd, ActionRef, AdjustDef, ButtonIcon, ChoiceStyle, Control, ControlKind, CursorDef,
    CursorDoes, CursorGroup, End, Face, Field, FieldOf, Fields, Followed, Gesture, Group,
    GroupKind, ModeEnd, PresetRow, ProcessingDefinition, Rewrite, Row, Separator, SettingRow,
    ShortcutDef, Slider, Surface, Tab, ToolCursor, ToolDefinition, Track, Unit, WellEntry,
    WellItem,
};
use crate::photo_modes::{FrameGrab, Mark, OperationGesture, PlaceRead, Stage};
use crate::processing::orientation;
use crate::{
    Base, ControlValue, Controls, Owned, ProcessingTool, PublishedValues, Range, Setting,
    ToolValues, Typed, slider_step,
};
use frame::{UNSET, aspect, aspect_apply, commit_box, frame_of, typed_ratio};

pub struct Crop;

/// Its Adjust photo mode, the frame on the photo, and the mode's cursor.
pub const MODE: &str = "crop";

/// The operation it drives, and the tool's id.
pub const CROP: &str = "crop";

/// The margins, each its slider's value: left, right, top and bottom, darktable's order.
pub const MARGINS: [&str; 4] = ["left", "right", "top", "bottom"];

/// The aspect's terms, Aspect's first and second term: darktable's `ratio_d` and
/// `ratio_n`, which are the operation's parameters.
pub const RATIO_D: &str = "aspect_first_term";
pub const RATIO_N: &str = "aspect_second_term";

/// The operation's parameters the margins bind, as [`MARGINS`] are ordered, and the terms.
const MARGIN_PARAMS: [&str; 4] = ["cx", "cw", "cy", "ch"];
const RATIO_D_PARAM: &str = "ratio_d";
const RATIO_N_PARAM: &str = "ratio_n";

/// The Aspect row.
pub const ASPECT: &str = "aspect_ratio";

/// The frame's way up, darktable's quad on the Aspect row.
pub const FLIP: &str = "flip";

/// Size's two fields, the window's width and height in pixels.
pub const WIDTH: &str = "width";
pub const HEIGHT: &str = "height";

/// Show guides, a setting of the app.
pub const SHOW_GUIDES: &str = "show_guides";

/// The settings that keep the last aspect chosen, `tools.crop.aspect_first_term` and
/// `aspect_second_term`, no row
/// of the page: the app writes them as the Aspect row changes the aspect and reads them
/// into a crop at −1:−1, as darktable's `gui_update` does.
pub const REMEMBERED: [&str; 2] = [RATIO_D, RATIO_N];

/// The largest margin, in percent: darktable keeps an edge 1 % from its opposite
/// (`MIN_CROP_SIZE`).
const MOST: f32 = 99.0;

/// The least room a margin's range keeps, so it never closes where its opposite holds the
/// whole of [`MOST`].
const LEAST_ROOM: f32 = 0.01;

/// The aspect's terms' range, every one of darktable's aspects and every whole number an
/// f32 holds exactly, as the operation's.
const TERMS: f32 = 16_777_216.0;

/// darktable's aspects (`gui_init`, `crop.c:1267-1290`), in its sorted order, which
/// `_aspect_ratio_cmp` keeps and its de-duplication leaves whole: each option's id and the
/// terms it writes, `ratio_d` then `ratio_n`. `ratio_1_91_1` alone is darktable 5.8's,
/// ahead of the reference release (`release-5.8.0`, `crop.c:1350`).
pub const ASPECTS: [(&str, [i32; 2]); 23] = [
    ("freehand", [0, 0]),
    ("original_image", [1, 0]),
    ("square", [1, 1]),
    ("ratio_6_5", [2445, 2032]),
    ("ratio_5_4", [5, 4]),
    ("ratio_14_11", [14, 11]),
    ("ratio_9_7", [45, 35]),
    ("ratio_22_17", [110, 85]),
    ("ratio_4_3", [4, 3]),
    ("ratio_7_5", [7, 5]),
    ("ratio_sqrt2_1", [14_142_136, 10_000_000]),
    ("ratio_3_2", [3, 2]),
    ("ratio_16_10", [16, 10]),
    ("ratio_phi_1", [16_180_340, 10_000_000]),
    ("ratio_16_9", [16, 9]),
    ("ratio_1_85_1", [185, 100]),
    ("ratio_1_91_1", [1080, 566]),
    ("ratio_2_1", [2, 1]),
    ("ratio_2_35_1", [235, 100]),
    ("ratio_2_37_1", [237, 100]),
    ("ratio_2_39_1", [239, 100]),
    ("ratio_65_24", [65, 24]),
    ("ratio_3_1", [300, 100]),
];

/// The original image's terms, [`ASPECTS`]' second: the last aspect's default and what the
/// tool's reset sets it to, where darktable's are freehand's, 0:0.
pub const ORIGINAL: [i32; 2] = ASPECTS[1].1;

/// The Aspect row's options, [`ASPECTS`]' ids.
const OPTIONS: [&str; 23] = {
    let mut ids = [""; 23];
    let mut at = 0;
    while at < ids.len() {
        ids[at] = ASPECTS[at].0;
        at += 1;
    }
    ids
};

/// Why Size refuses a value typed: one that is no whole number of pixels above 0.
pub const WHOLE: Typed = Typed("whole");

/// The margins, from 0 to 99 % at first, each range following its opposite's
/// ([`Crop::range`]), stepping by 1 % as darktable's `dt_bauhaus_slider_get_step` gives a
/// slider over 0.99 shown by 100; the aspect's terms, whole numbers, −1:−1 by default,
/// darktable's "not set yet".
static CONTROLS: [Control; 6] = [
    Control::number(MARGINS[0], (0.0, MOST), 1.0, 0.0, Some(Unit::Percent)),
    Control::number(MARGINS[1], (0.0, MOST), 1.0, 0.0, Some(Unit::Percent)),
    Control::number(MARGINS[2], (0.0, MOST), 1.0, 0.0, Some(Unit::Percent)),
    Control::number(MARGINS[3], (0.0, MOST), 1.0, 0.0, Some(Unit::Percent)),
    Control::number(RATIO_D, (-TERMS, TERMS), 1.0, -1.0, None),
    Control::number(RATIO_N, (-TERMS, TERMS), 1.0, -1.0, None),
];

/// darktable's collapsible section, `plugins/darkroom/crop/expand_margins`, closed at
/// first: the four sliders, two decimals, darktable's four less the two its `%` takes.
static MARGIN_ROWS: [Row; 4] = [
    Row::Slider(Slider::new(MARGINS[0])),
    Row::Slider(Slider::new(MARGINS[1])),
    Row::Slider(Slider::new(MARGINS[2])),
    Row::Slider(Slider::new(MARGINS[3])),
];

static ROWS: [Row; 4] = [
    // darktable's editable combobox, its quad the frame's way up.
    Row::Preset {
        preset: ASPECT,
        style: ChoiceStyle::List,
        end: &[
            End::Action(ActionEnd {
                id: FLIP,
                face: Face::Either(ButtonIcon::Landscape, ButtonIcon::Portrait),
                menu: &[],
                reads: &[],
                unported: false,
            }),
            // The Crop button, its photo mode's door beside its cursor (decision 107).
            End::Mode(ModeEnd {
                id: MODE,
                icon: ButtonIcon::Crop,
                unported: false,
            }),
        ],
    },
    Row::Fields(Fields {
        id: "size",
        words: "tool-crop-size",
        labelled: true,
        controls: &[],
        fields: &[
            Field {
                of: FieldOf::Worked {
                    id: WIDTH,
                    refusals: &[WHOLE.0],
                },
                before: None,
                unit: Some(Unit::Pixels),
            },
            Field {
                of: FieldOf::Worked {
                    id: HEIGHT,
                    refusals: &[WHOLE.0],
                },
                before: Some(Separator::Times),
                unit: Some(Unit::Pixels),
            },
        ],
    }),
    // darktable's per-module show guides (`IOP_FLAGS_GUIDES_WIDGET`).
    Row::Setting(SettingRow {
        id: SHOW_GUIDES,
        kind: ControlKind::Bool { default: false },
        decimals: 0,
        track: Track::Plain,
        key: None,
        words: None,
        end: &[],
    }),
    Row::Group(Group {
        id: "margins",
        kind: GroupKind::Collapsible,
        rows: &MARGIN_ROWS,
        ..Group::NONE
    }),
];

/// The Crop cursor (decisions 104 and 124): its photo mode's second door, the first of the
/// well's Crop group, on C, darktable's key for the module (`crop.c` 1450).
const CURSOR: ToolCursor = ToolCursor {
    cursor: CursorDef {
        id: MODE,
        group: CursorGroup::Crop,
        icon: "crop",
        key: Some("C"),
        order: 100,
        gestures: &[],
        surfaces: &[Surface::Viewer],
        options: &[],
    },
    does: CursorDoes::Mode(MODE),
    unported: false,
};

/// Orientation's four buttons, which move the frame with the photo (`flip.c:525-594`).
static TURNS: [ActionRef; 4] = [
    turn(orientation::ACTIONS[0]),
    turn(orientation::ACTIONS[1]),
    turn(orientation::ACTIONS[2]),
    turn(orientation::ACTIONS[3]),
];

const fn turn(action: &'static str) -> ActionRef {
    ActionRef {
        tool: orientation::ORIENTATION,
        action,
    }
}

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        main_controls: &[ASPECT],
        cursors: &[CURSOR],
        // The frame's way up, then the aspects, in the Crop group's list (decision 161).
        well: &[
            WellItem {
                group: CursorGroup::Crop,
                order: 100,
                entry: WellEntry::Action(FLIP),
            },
            WellItem {
                group: CursorGroup::Crop,
                order: 200,
                entry: WellEntry::Preset(ASPECT),
            },
        ],
        // The frame's way up on X, Apertrust's own default: darktable gives the quad none.
        shortcuts: &[ShortcutDef {
            action: FLIP,
            key: "X",
        }],
        ..ToolDefinition::processing(
            CROP,
            &[Tab {
                id: None,
                rows: &ROWS,
            }],
        )
    },
    version: 1,
    layers: false,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: true,
    always_on: false,
    reads_stage: true,
    controls: &CONTROLS,
    preset_rows: &[PresetRow {
        id: ASPECT,
        options: &OPTIONS,
        controls: &[RATIO_D, RATIO_N],
        pickers: &[],
        // darktable's aspect callback sets the frame at the aspect (`crop.c:1035`).
        follows: true,
        typed: &[frame::PAIR.0, frame::POSITIVE.0],
        custom: true,
        listed: false,
        layout: crate::PresetLayout::PLAIN,
    }],
    views: &[],
    pickers: &[],
    // darktable's `description()` in src/iop/crop.c at the reference release.
    facts: Some(Facts {
        purpose: Purpose::CorrectiveOrCreative,
        input: Line::LinearRgbSceneReferred,
        process: Line::GeometricRgb,
        output: Line::LinearRgbSceneReferred,
    }),
    // src/iop/crop.c's flags: neither `IOP_FLAGS_UNSAFE_COPY` nor
    // `_INCLUDE_IN_STYLES`.
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    // Its frame on the photo (decision 124, `on_photo.rs`): the photo uncropped while it is
    // on, a drag resizing or moving the frame, a right-click resetting it, the Toolbar's
    // guides inside it where Show guides is on.
    adjust: &[AdjustDef {
        id: MODE,
        operation: CROP,
        view: Some("uncropped"),
        gestures: &[Gesture::Area],
        secondary: &[Gesture::Area],
        guides: Some(SHOW_GUIDES),
        level_grid: false,
        reads: None,
        scroll: false,
    }],
    // Its margins, which its follow writes back once the aspect moves the one set
    // (decision 126), as darktable's `_update_sliders_and_limit`.
    followed: &[
        Followed {
            control: "left",
            rewrite: Rewrite::Any,
        },
        Followed {
            control: "top",
            rewrite: Rewrite::Any,
        },
        Followed {
            control: "right",
            rewrite: Rewrite::Any,
        },
        Followed {
            control: "bottom",
            rewrite: Rewrite::Any,
        },
    ],
    kept: &[],
    mapping: &[],
    follows_actions: &TURNS,
    show_as: &[],
    readouts: &[],
};

/// Every parameter of `crop`.
static OWNS: [Owned; 6] = [
    Owned::new(CROP, "cx"),
    Owned::new(CROP, "cy"),
    Owned::new(CROP, "cw"),
    Owned::new(CROP, "ch"),
    Owned::new(CROP, RATIO_N_PARAM),
    Owned::new(CROP, RATIO_D_PARAM),
];

/// The margin across the frame from `margin`.
fn opposite(margin: &str) -> Option<&'static str> {
    Some(match margin {
        "left" => "right",
        "right" => "left",
        "top" => "bottom",
        "bottom" => "top",
        _ => return None,
    })
}

/// The aspect's terms `values` hold.
pub fn ratio(values: &Controls) -> [i32; 2] {
    [RATIO_D, RATIO_N].map(|term| values.number(term) as i32)
}

/// The edges the margins `values` hold, left, top, right and bottom, each a fraction of
/// crop's input, as the binding writes them: Right and Bottom darktable's factor of −100
/// and offset of 100, in f64 and rounded once.
pub fn edges(values: &Controls) -> [f32; 4] {
    let [left, right, top, bottom] = MARGINS.map(|margin| f64::from(values.number(margin)));
    [
        left / 100.0,
        top / 100.0,
        (100.0 - right) / 100.0,
        (100.0 - bottom) / 100.0,
    ]
    .map(|edge| edge as f32)
}

/// The margins, as their sliders show them, `edges` hold, left, top, right and bottom,
/// held so no edge passes its opposite's range ([`Crop::range`]).
fn margins_of(edges: [f32; 4]) -> [f32; 4] {
    let [left, top, right, bottom] = edges.map(f64::from);
    let shown = [
        left * 100.0,
        100.0 - right * 100.0,
        top * 100.0,
        100.0 - bottom * 100.0,
    ]
    .map(|margin| (margin as f32).clamp(0.0, MOST));
    let [left, right, top, bottom] = shown;
    [
        left.min(room(right)),
        right.min(room(left.min(room(right)))),
        top.min(room(bottom)),
        bottom.min(room(top.min(room(bottom)))),
    ]
}

/// The most a margin may hold with its opposite at `other`.
fn room(other: f32) -> f32 {
    (MOST - other).max(LEAST_ROOM)
}

/// Crop's input at full resolution: the stage the session gives the tool, else the
/// developed image, as a context with no stage has it.
pub fn input(image: &ImageContext) -> [u32; 2] {
    image.stage.unwrap_or([image.width, image.height])
}

/// The window the controls `values` keep of crop's input, x, y, width and height, as an
/// export writes it before any resize (`apertrust_color::crop::window`).
pub fn exported(values: &Controls, image: &ImageContext) -> [u32; 4] {
    window(input(image), edges(values), ratio(values), true)
}

/// The margins, as their sliders show them, left, right, top and bottom ([`MARGINS`]),
/// after Orientation's `action` turned or mirrored crop's input, so the frame keeps the
/// same part of the photo: darktable's `_crop_handle_flip` (`crop.c:1235-1250`), which
/// maps the operation's fractions, here each margin taking the one of the edge that turns
/// to its own, so a turn and its inverse give the margins back exactly. `None` for an
/// action that is no turn or mirror.
pub fn turned([left, right, top, bottom]: [f32; 4], action: &str) -> Option<[f32; 4]> {
    Some(match action {
        // `cx = 1 - cw`, `cw = 1 - cx`.
        "flip_horizontally" => [right, left, top, bottom],
        // `cy = 1 - ch`, `ch = 1 - cy`.
        "flip_vertically" => [left, right, bottom, top],
        // `cx = 1 - ch`, `ch = cw`, `cw = 1 - cy`, `cy = cx`.
        "rotate_90_clockwise" => [bottom, top, left, right],
        // `cx = cy`, `cy = 1 - cw`, `cw = ch`, `ch = 1 - cx`.
        "rotate_90_anticlockwise" => [top, bottom, right, left],
        _ => return None,
    })
}

/// The writes that move the margins `values` hold to `edges`, each one that differs by
/// more than darktable's 1e-6 of a fraction (`_commit_box`'s `feqf`), the one the change
/// set among them, as darktable's `_update_sliders_and_limit` writes every margin back.
fn writes_to(edges: [f32; 4], values: &Controls) -> Controls {
    let now = self::edges(values);
    let shown = margins_of(edges);
    let mut writes = Controls::new();
    // MARGINS are left, right, top, bottom; edges left, top, right, bottom.
    for (at, edge) in [0, 2, 1, 3].into_iter().enumerate() {
        let margin = MARGINS[at];
        if (edges[edge] - now[edge]).abs() <= 1e-6 {
            continue;
        }
        writes.set(margin, ControlValue::Number(shown[at]));
    }
    writes
}

/// Every margin at `edges`, as a change that works out the whole frame writes them: the
/// follow writes after it, which leave out a control the change set, then move none.
fn every_margin(edges: [f32; 4]) -> Controls {
    let mut writes = Controls::new();
    for (margin, value) in MARGINS.into_iter().zip(margins_of(edges)) {
        writes.set(margin, ControlValue::Number(value));
    }
    writes
}

/// The frame `values` hold at their aspect after `grab` moved, aligned and clamped as
/// darktable's `_commit_box` leaves it, on `image`'s crop input: `None` where no aspect
/// holds the frame, freehand, −1:−1 or an empty photo.
fn at_aspect(values: &Controls, grab: FrameGrab, image: &ImageContext) -> Option<[f32; 4]> {
    let ratio = ratio(values);
    let stage = input(image);
    let aspect = aspect(ratio, [image.width, image.height], stage);
    if aspect <= 0.0 {
        return None;
    }
    let applied = aspect_apply(frame_of(edges(values)), grab, aspect, stage);
    Some(commit_box(applied, ratio, stage))
}

/// [`Crop`]'s defaults for the photo, which read the photo alone.
pub(crate) fn photo_defaults(image: &ImageContext) -> Controls {
    let mut defaults = DEFINITION.defaults();
    let user_crop = image.camera.as_ref().and_then(|camera| camera.user_crop);
    if let Some([top, left, bottom, right]) = user_crop {
        for (margin, value) in every_margin([left, top, right, bottom]).iter() {
            defaults.set(margin, value.clone());
        }
    }
    defaults
}

impl ProcessingTool for Crop {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    /// The definition's, but the margins start at a DNG's user crop, as the operation's
    /// defaults do (darktable's `reload_defaults`), each shown from its own edge: Left the
    /// user crop's left by 100, Right 100 less its right by 100, and so on. This crate
    /// cannot call the operation's own, so it is restated here; the tool's tests check
    /// the two agree.
    fn defaults(&self, image: &ImageContext, _base: &Base) -> Controls {
        photo_defaults(image)
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    /// Each control off its default sets its parameter: a margin as its edge, Right and
    /// Bottom darktable's factor of −100 and offset of 100; a term as it is.
    fn bind(&self, values: &ToolValues, _image: &ImageContext, _base: &Base) -> Vec<Setting> {
        let mut shown = Controls::new();
        for control in &CONTROLS {
            let ControlKind::Number { default, .. } = control.kind else {
                continue;
            };
            let value = values.number(control.id).unwrap_or(default);
            shown.set(control.id, ControlValue::Number(value));
        }
        let [left, top, right, bottom] = edges(&shown);
        let mut settings = Vec::new();
        let margins = [(MARGINS[0], left), (MARGINS[1], right), (MARGINS[2], top)]
            .into_iter()
            .chain([(MARGINS[3], bottom)]);
        for ((margin, edge), param) in margins.zip(MARGIN_PARAMS) {
            if values.get(margin).is_some() {
                settings.push(Setting::new(CROP, param, Value::Float(edge)));
            }
        }
        for (term, param) in [(RATIO_N, RATIO_N_PARAM), (RATIO_D, RATIO_D_PARAM)] {
            if let Some(value) = values.number(term) {
                settings.push(Setting::new(CROP, param, Value::Int(value as i64)));
            }
        }
        settings
    }

    /// The flip runs at an aspect: not in freehand, where darktable's negation changes
    /// nothing, nor at −1:−1.
    fn available(&self, id: &str, values: &Controls, _: &ImageContext) -> bool {
        match id {
            FLIP => !matches!(ratio(values), [0, 0] | UNSET),
            _ => true,
        }
    }

    /// A margin's top follows its opposite's, 99 % less it, so the two never pass each
    /// other, keeping darktable's 1 % (`_update_sliders_and_limit`); the track over the
    /// same span, its step darktable's over it.
    fn range(&self, control: &str, values: &Controls) -> Option<Range> {
        let range = DEFINITION.range(control)?;
        let Some(other) = opposite(control) else {
            return Some(range);
        };
        let max = room(values.number(other));
        Some(Range {
            min: 0.0,
            max,
            soft: (0.0, max),
            step: slider_step(0.0, max, 1.0),
        })
    }

    /// An Aspect option's terms.
    fn preset(&self, preset: &str, option: &str, _: &ImageContext) -> Option<Controls> {
        if preset != ASPECT {
            return None;
        }
        let (_, [d, n]) = ASPECTS.iter().find(|(id, _)| *id == option)?;
        let mut values = Controls::new();
        values.set(RATIO_D, ControlValue::Number(*d as f32));
        values.set(RATIO_N, ControlValue::Number(*n as f32));
        Some(values)
    }

    /// The option whose terms are `ratio_d`'s magnitude and `ratio_n`, as darktable's
    /// `gui_update` compares them, so the flip shows the same option; −1:−1 freehand, what
    /// the operation renders.
    fn matching(&self, preset: &str, values: &Controls, _: &ImageContext) -> Option<String> {
        if preset != ASPECT {
            return None;
        }
        let [d, n] = match ratio(values) {
            UNSET => [0, 0],
            [d, n] => [d.abs(), n],
        };
        ASPECTS
            .iter()
            .find(|(_, terms)| *terms == [d, n])
            .map(|(id, _)| (*id).to_owned())
    }

    /// Custom's words: the terms' magnitudes, "173:10", where darktable's `%d:%d %2.2f`
    /// adds their ratio, as the options read with no ratio as a decimal after them.
    fn custom(
        &self,
        preset: &str,
        values: &Controls,
        _: &ImageContext,
    ) -> Option<Vec<(&'static str, f32)>> {
        let [d, n] = ratio(values).map(i32::unsigned_abs);
        (preset == ASPECT && n != 0).then(|| vec![("d", d as f32), ("n", n as f32)])
    }

    /// A ratio typed in the Aspect row ([`frame::typed_ratio`]).
    fn typed(&self, preset: &str, text: &str, _: &ImageContext) -> Result<Controls, Typed> {
        if preset != ASPECT {
            return Err(frame::PAIR);
        }
        let [d, n] = typed_ratio(text)?;
        let mut values = Controls::new();
        values.set(RATIO_D, ControlValue::Number(d as f32));
        values.set(RATIO_N, ControlValue::Number(n as f32));
        Ok(values)
    }

    /// The window's size in full-size pixels, before any resize an export makes,
    /// "4179 × 2786", as Size shows it.
    fn summary(
        &self,
        after: &Controls,
        image: &ImageContext,
    ) -> Option<(&'static str, Vec<(&'static str, f32)>)> {
        let [_, _, width, height] = exported(after, image);
        Some((
            "tool-crop-summary",
            vec![("width", width as f32), ("height", height as f32)],
        ))
    }

    /// The window's width or height in pixels, as an export writes it before any resize.
    fn worked(&self, field: &str, values: &Controls, image: &ImageContext) -> Option<f32> {
        let [_, _, width, height] = exported(values, image);
        match field {
            WIDTH => Some(width as f32),
            HEIGHT => Some(height as f32),
            _ => None,
        }
    }

    /// The margins that give the window `value` pixels wide or high (Size): the side set
    /// about the frame's centre, the other at the aspect, both held to the photo at the
    /// aspect, then the frame shifted inside the photo, aligned and clamped as
    /// `_commit_box` leaves it, every margin; in freehand the other side kept, only the
    /// typed side's two margins. Refused for a value that is no whole number above 0.
    fn field(
        &self,
        field: &str,
        value: f32,
        values: &Controls,
        image: &ImageContext,
    ) -> Result<Controls, Typed> {
        if !(value >= 1.0 && value.fract() == 0.0) || !matches!(field, WIDTH | HEIGHT) {
            return Err(WHOLE);
        }
        let stage = input(image);
        let [iw, ih] = stage.map(f64::from);
        let ratio = ratio(values);
        let [x, y, w, h] = frame_of(edges(values)).map(f64::from);
        // The frame's sides in pixels, the typed one first, the other at the aspect.
        let mut aspect = f64::from(aspect(ratio, [image.width, image.height], stage));
        if iw < ih && aspect > 0.0 {
            aspect = 1.0 / aspect;
        }
        let (mut width, mut height) = (w * iw, h * ih);
        match field {
            WIDTH => {
                width = f64::from(value).min(iw);
                if aspect > 0.0 {
                    height = width / aspect;
                }
            }
            _ => {
                height = f64::from(value).min(ih);
                if aspect > 0.0 {
                    width = height * aspect;
                }
            }
        }
        // Held to the photo at the aspect.
        if width > iw {
            height *= iw / width;
            width = iw;
        }
        if height > ih {
            width *= ih / height;
            height = ih;
        }
        // Half a pixel more on the side typed, and on the other where the aspect works it
        // out, so the window's truncation to whole pixels keeps the value; a side kept in
        // freehand is left as it is.
        let more = |typed: bool| if typed || aspect > 0.0 { 0.5 } else { 0.0 };
        let width = (width + more(field == WIDTH)).min(iw);
        let height = (height + more(field == HEIGHT)).min(ih);
        let centre = [(x + w / 2.0) * iw, (y + h / 2.0) * ih];
        let left = (centre[0] - width / 2.0).clamp(0.0, iw - width);
        let top = (centre[1] - height / 2.0).clamp(0.0, ih - height);
        let frame = [left / iw, top / ih, width / iw, height / ih].map(|side| side as f32);
        let margins = every_margin(commit_box(frame, ratio, stage));
        if aspect > 0.0 {
            return Ok(margins);
        }
        // In freehand the other side is kept: its margins are not written at all, so no
        // round trip through the edges moves them.
        let typed = if field == WIDTH {
            &MARGINS[..2]
        } else {
            &MARGINS[2..]
        };
        let mut writes = Controls::new();
        for (margin, value) in margins.iter().filter(|(margin, _)| typed.contains(margin)) {
            writes.set(margin, value.clone());
        }
        Ok(writes)
    }

    /// The frame's way up, darktable's `_event_key_swap` then `_commit_box`: `ratio_d`
    /// negated, the frame held at the turned aspect by its sides, the height where the
    /// photo's long side and the frame's way up cross, else the width, then aligned and
    /// clamped.
    fn action(
        &self,
        action: &str,
        values: &Controls,
        _: &PublishedValues,
        image: &ImageContext,
    ) -> Option<Controls> {
        if action != FLIP || !self.available(FLIP, values, image) {
            return None;
        }
        let [d, _] = ratio(values);
        let mut turned = values.clone();
        turned.set(RATIO_D, ControlValue::Number(-d as f32));
        let [iw, ih] = input(image);
        let horizontal = (iw >= ih) == (-d < 0);
        let grab = if horizontal {
            FrameGrab::HORIZONTAL
        } else {
            FrameGrab::VERTICAL
        };
        let mut writes = at_aspect(&turned, grab, image).map_or_else(Controls::new, every_margin);
        writes.set(RATIO_D, ControlValue::Number(-d as f32));
        Some(writes)
    }

    /// The margins after Orientation's turn or mirror `action`, darktable's
    /// `_crop_handle_flip` ([`turned`]): every margin, so the change's follow writes leave
    /// them as written, as darktable's `_commit_box` does nothing inside the `gui_update`
    /// that follows (`DT_IN_GUI_UPDATE`); the terms as they are, the frame and its input
    /// turning together. Nothing for a whole frame, which darktable leaves alone
    /// (`crop.c:1238-1239`), nor where the margins come back as they were.
    fn after_action(
        &self,
        tool: &str,
        action: &str,
        values: &Controls,
        _: &ImageContext,
    ) -> Option<Controls> {
        if tool != orientation::ORIENTATION {
            return None;
        }
        let margins = MARGINS.map(|margin| values.number(margin));
        let turned = turned(margins, action)?;
        if margins == [0.0; 4] || turned == margins {
            return None;
        }
        let mut writes = Controls::new();
        for (margin, value) in MARGINS.into_iter().zip(turned) {
            writes.set(margin, ControlValue::Number(value));
        }
        Some(writes)
    }

    /// The frame's way up: landscape, `Some(false)`, where the window is at least as wide
    /// as tall in pixels of crop's input, else portrait.
    fn action_on(&self, action: &str, values: &Controls, image: &ImageContext) -> Option<bool> {
        let [_, _, width, height] = exported(values, image);
        (action == FLIP).then_some(width < height)
    }

    /// The frame dragged or reset on the photo ([`on_photo::gesture`]).
    fn gesture(
        &self,
        mode: &str,
        gesture: &OperationGesture,
        _stage: Stage,
        values: &Controls,
        image: &ImageContext,
    ) -> Option<Controls> {
        (mode == MODE).then(|| on_photo::gesture(gesture, values, image))?
    }

    /// Its defaults, a DNG's user crop or else the whole frame, but the aspect's terms, which its Aspect row shows
    /// while it is off.
    fn off_values(&self, values: &Controls, image: &ImageContext, base: &Base) -> Controls {
        let mut off = self.defaults(image, base);
        for term in REMEMBERED {
            if let Some(value) = values.get(term) {
                off.set(term, value.clone());
            }
        }
        off
    }

    /// The frame, with its size and aspect ([`on_photo::marks`]).
    fn marks(
        &self,
        mode: &str,
        values: Option<&Controls>,
        _under_way: Option<&OperationGesture>,
        _read: &[PlaceRead],
        image: &ImageContext,
    ) -> Vec<Mark> {
        if mode != MODE {
            return Vec::new();
        }
        on_photo::marks(values, image)
    }

    /// darktable's `gui_changed` for a margin, `_aspect_apply` from the edge it moved then
    /// `_commit_box`, and its aspect callback for a term, `_aspect_apply(GRAB_HORIZONTAL)`
    /// then `_commit_box`: the margins at the aspect, each that moves, the one set too.
    /// Nothing where no aspect holds the frame.
    fn follow(&self, control: &str, values: &Controls, image: &ImageContext) -> Controls {
        let grab = match control {
            "left" => FrameGrab::LEFT,
            "right" => FrameGrab::RIGHT,
            "top" => FrameGrab::TOP,
            "bottom" => FrameGrab::BOTTOM,
            RATIO_D | RATIO_N => FrameGrab::HORIZONTAL,
            _ => return Controls::new(),
        };
        match at_aspect(values, grab, image) {
            Some(edges) => writes_to(edges, values),
            None => Controls::new(),
        }
    }
}

#[cfg(test)]
mod tests;
