// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2016-2026  darktable developers (ported from src/iop/ashift.c)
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

//! Rotate and Perspective (`docs/tools/rotate-and-perspective.md`): darktable's rotate and
//! perspective as the user edits with it, in the first pass (decision 2), on one page in
//! its own order, a deliberate departure from `gui_init`'s: Rotation with Freehand rotation at
//! its end, Automatic cropping, the Structure line, then Manual perspective, a collapsible
//! group, its lens model's rows shown for the specific model alone.
//!
//! It drives `ashift`, which an unedited photo does not run, and is switched (decision
//! 32): off until a command writes a control, then on with darktable's defaults, the
//! focal length and crop factor the photo's. It owns every parameter of `ashift`, each a
//! control, but `orthocorr`, Lens dependence, which darktable
//! never shows, fixed at 100. Rotation is stored as its slider shows it and negated into
//! the parameter, darktable's factor of −1. Automatic cropping is the tool's alone
//! (decision 126), binding nothing.
//!
//! Every change of a control refits the crop margins, Left edge, Right edge, Top edge and
//! Bottom edge, controls
//! with no row, as darktable's `gui_changed` runs `do_crop` (`ashift.c:5273-5297`): its
//! follow writes, through [`apertrust_color::perspective::crop`] on the input's extent
//! scaled to a longer side of 1500 pixels, a failed fit giving full margins and Automatic
//! cropping off.
//!
//! The lens shifts' labels swap while the photo is turned a quarter after the tool, as
//! darktable's `isflipped` swaps them (`ashift.c:3452-3476`): the session says so with the
//! tool's state (`ToolState::turned`). Freehand rotation, an Adjust photo mode (decision 124),
//! is turned on and off by its button at Rotation's end and its cursor in the well's
//! Geometry group; its gestures and marks, which the session applies and sends, are in
//! `freehand_rotation.rs`. The Structure line's Vertical, Horizontal, Rectangle and Auto are
//! drawn disabled until their photo modes and Auto are built.

use apertrust_color::perspective::{
    DEFAULT_F_LENGTH, Fit, MODES, Margins, Params, crop, photo_lens,
};
use apertrust_plugin::{ImageContext, Value};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    AdjustDef, ButtonIcon, ChoiceStyle, ComputeEnd, Control, ControlKind, CursorDef, CursorDoes,
    CursorGroup, Curve, End, Face, Followed, Gesture, Group, GroupKind, LineStart, ModeEnd,
    ProcessingDefinition, Rewrite, Row, Slider, Surface, Tab, ToolCursor, ToolDefinition, Unit,
};
use crate::photo_modes::{Mark, OperationGesture, PlaceRead, Stage};
use crate::{Base, ControlValue, Controls, Owned, ProcessingTool, Setting, ToolValues};

pub struct RotateAndPerspective;

/// The tool's id.
pub const ROTATE_AND_PERSPECTIVE: &str = "rotate_and_perspective";

/// The operation it drives.
const ASHIFT: &str = "ashift";

/// Automatic cropping's options, darktable's `dt_iop_ashift_crop_t`: off, largest area
/// and original format.
const CROP_MODES: [&str; 3] = ["off", "largest_area", "original_format"];
const OFF: u32 = 0;
const LARGEST_AREA: u32 = 1;

/// Freehand rotation, its Adjust photo mode.
pub const FREEHAND_ROTATION: &str = "freehand_rotation";

/// The Rotation slider's control, which the level grid shows for while it is dragged
/// (decision 182).
pub const ROTATION: &str = "rotation";

/// Straighten, the automatic straightening, which comes later: its cursor's id, naming no
/// photo mode yet.
const STRAIGHTEN: &str = "straighten";

/// The lens model's specific option, of [`MODES`].
const SPECIFIC: u32 = 1;

/// The margins, written by the follow writes alone.
pub const MARGINS: [&str; 4] = ["left_edge", "right_edge", "top_edge", "bottom_edge"];

/// Each control that binds a parameter, with the parameter, darktable's field name; the
/// fixed lens dependence has none.
const BOUND: [(&str, &str); 12] = [
    ("rotation", "rotation"),
    ("lens_shift_vertical", "lensshift_v"),
    ("lens_shift_horizontal", "lensshift_h"),
    ("shear", "shear"),
    ("focal_length", "f_length"),
    ("crop_factor", "crop_factor"),
    ("aspect_adjust", "aspect"),
    ("lens_model", "mode"),
    ("left_edge", "cl"),
    ("right_edge", "cr"),
    ("top_edge", "ct"),
    ("bottom_edge", "cb"),
];

/// darktable's `log2_curve` for the aspect adjust's slider (`ashift.c:5844-5856`): a
/// value's place along the track.
fn log2_set(position: f32) -> f32 {
    (position * 1.5 + 0.5).log2() / 2.0 + 0.5
}

/// Its inverse, `exp2f(inval * 2.0 - 1.0)`, the exponent in double as darktable writes it.
fn log2_get(place: f32) -> f32 {
    (((f64::from(place) * 2.0 - 1.0) as f32).exp2() - 0.5) / 1.5
}

/// darktable's hard ranges and defaults, its params' introspection's; each step darktable's
/// `dt_bauhaus_slider_get_step` over its soft range. Rotation is the value its slider
/// shows. The focal length's and crop factor's defaults are the photo's
/// ([`RotateAndPerspective::defaults`]).
static CONTROLS: [Control; 13] = [
    Control::number(ROTATION, (-180.0, 180.0), 0.1, 0.0, Some(Unit::Degrees)),
    Control {
        id: "automatic_cropping",
        kind: ControlKind::Choice {
            options: &CROP_MODES,
            default: LARGEST_AREA,
            unported: &[],
        },
        unit: None,
        unported: false,
    },
    Control::number("lens_shift_vertical", (-2.0, 2.0), 0.01, 0.0, None),
    Control::number("lens_shift_horizontal", (-2.0, 2.0), 0.01, 0.0, None),
    Control::number("shear", (-0.5, 0.5), 0.001, 0.0, None),
    Control {
        id: "lens_model",
        kind: ControlKind::Choice {
            options: &MODES,
            default: 0,
            unported: &[],
        },
        unit: None,
        unported: false,
    },
    Control::number(
        "focal_length",
        (1.0, 2000.0),
        1.0,
        DEFAULT_F_LENGTH,
        Some(Unit::Millimetres),
    ),
    Control::number("crop_factor", (0.5, 10.0), 0.01, 1.0, None),
    Control::number("aspect_adjust", (0.5, 2.0), 0.01, 1.0, None),
    Control::number("left_edge", (0.0, 1.0), 0.01, 0.0, None),
    Control::number("right_edge", (0.0, 1.0), 0.01, 1.0, None),
    Control::number("top_edge", (0.0, 1.0), 0.01, 0.0, None),
    Control::number("bottom_edge", (0.0, 1.0), 0.01, 1.0, None),
];

/// darktable's lens model's rows, its `specifics` box, shown for the specific model alone.
static SPECIFICS: [Row; 3] = [
    Row::Slider(
        Slider::new("focal_length")
            .soft(10.0, 1000.0)
            .decimals(0)
            .curve(Curve::Log10),
    ),
    Row::Slider(Slider::new("crop_factor").soft(1.0, 2.0)),
    Row::Slider(Slider::new("aspect_adjust").curve(Curve::Custom {
        set: log2_set,
        get: log2_get,
    })),
];

/// darktable's collapsible section, `plugins/darkroom/ashift/expand_values`.
static MANUAL_PERSPECTIVE: [Row; 5] = [
    Row::Slider(
        Slider::new("lens_shift_vertical")
            .soft(-1.0, 1.0)
            .decimals(3)
            .turned(),
    ),
    Row::Slider(
        Slider::new("lens_shift_horizontal")
            .soft(-1.0, 1.0)
            .decimals(3)
            .turned(),
    ),
    Row::Slider(Slider::new("shear").soft(-0.2, 0.2).decimals(3)),
    Row::Choice {
        control: "lens_model",
        style: ChoiceStyle::List,
        end: &[],
    },
    Row::When {
        control: "lens_model",
        is: &["specific"],
        rows: &SPECIFICS,
    },
];

/// A photo mode's button, drawn disabled until its photo mode is built.
const fn mode(id: &'static str, icon: ButtonIcon) -> End {
    End::Mode(ModeEnd {
        id,
        icon,
        unported: true,
    })
}

static ROWS: [Row; 4] = [
    // Freehand rotation's button, darktable's horizon quad, turning its photo mode on and off: a
    // freehand rotation, so drawn with that icon.
    Row::Slider(
        Slider::new(ROTATION)
            .soft(-10.0, 10.0)
            .end(End::Mode(ModeEnd {
                id: FREEHAND_ROTATION,
                icon: ButtonIcon::FreehandRotation,
                unported: false,
            })),
    ),
    Row::Choice {
        control: "automatic_cropping",
        style: ChoiceStyle::List,
        end: &[],
    },
    Row::Line {
        start: LineStart::Label("structure"),
        readouts: &[],
        end: &[
            mode("vertical", ButtonIcon::StructureVertical),
            mode("horizontal", ButtonIcon::StructureHorizontal),
            mode("rectangle", ButtonIcon::StructureRectangle),
            End::Compute(ComputeEnd {
                id: "auto",
                face: Face::Text,
                unported: true,
                computed: &[],
            }),
        ],
    },
    Row::Group(Group {
        id: "manual_perspective",
        kind: GroupKind::Collapsible,
        rows: &MANUAL_PERSPECTIVE,
        ..Group::NONE
    }),
];

/// Freehand rotation's cursor (decisions 104 and 124): its photo mode's second door, in the well's
/// Geometry group, with no key, as darktable's horizon quad has none.
const FREEHAND_ROTATION_CURSOR: ToolCursor = ToolCursor {
    cursor: CursorDef {
        id: FREEHAND_ROTATION,
        group: CursorGroup::Geometry,
        icon: "freehand-rotation",
        key: None,
        order: 200,
        gestures: &[],
        surfaces: &[Surface::Viewer],
        options: &[],
    },
    does: CursorDoes::Mode(FREEHAND_ROTATION),
    unported: false,
};

/// Straighten's cursor (decision 161), after Freehand rotation's: drawn disabled until the
/// automatic straightening is built, its tooltip saying it comes later.
const STRAIGHTEN_CURSOR: ToolCursor = ToolCursor {
    cursor: CursorDef {
        id: STRAIGHTEN,
        group: CursorGroup::Geometry,
        icon: "straighten",
        key: None,
        order: 300,
        gestures: &[],
        surfaces: &[Surface::Viewer],
        options: &[],
    },
    does: CursorDoes::Mode(STRAIGHTEN),
    unported: true,
};

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        cursors: &[FREEHAND_ROTATION_CURSOR, STRAIGHTEN_CURSOR],
        ..ToolDefinition::processing(
            ROTATE_AND_PERSPECTIVE,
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
    reads_stage: false,
    controls: &CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &[],
    // darktable's `description()` in src/iop/ashift.c at the reference release.
    facts: Some(Facts {
        purpose: Purpose::CorrectiveOrCreative,
        input: Line::LinearRgbSceneReferred,
        process: Line::GeometricRgb,
        output: Line::LinearRgbSceneReferred,
    }),
    // src/iop/ashift.c's flags: neither `IOP_FLAGS_UNSAFE_COPY` nor
    // `_INCLUDE_IN_STYLES`.
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    // Freehand rotation (decision 124): the operation's margins full in the viewport while it is
    // on, the photo uncropped with its crop area; a drag rotating or moving the crop area,
    // a secondary drag drawing a line (`freehand_rotation.rs`).
    adjust: &[AdjustDef {
        id: FREEHAND_ROTATION,
        operation: ASHIFT,
        view: Some("uncropped"),
        gestures: &[Gesture::Area],
        secondary: &[Gesture::Shape],
        guides: None,
        level_grid: true,
        reads: None,
        scroll: false,
    }],
    // The margins, in no row, and the crop mode, set off by a failed fit (decision 126).
    followed: &[
        Followed {
            control: "left_edge",
            rewrite: Rewrite::Never,
        },
        Followed {
            control: "right_edge",
            rewrite: Rewrite::Never,
        },
        Followed {
            control: "top_edge",
            rewrite: Rewrite::Never,
        },
        Followed {
            control: "bottom_edge",
            rewrite: Rewrite::Never,
        },
        Followed {
            control: "automatic_cropping",
            rewrite: Rewrite::Fallback("off"),
        },
    ],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
};

/// Every parameter of `ashift`.
static OWNS: [Owned; 13] = [
    Owned::new(ASHIFT, "rotation"),
    Owned::new(ASHIFT, "lensshift_v"),
    Owned::new(ASHIFT, "lensshift_h"),
    Owned::new(ASHIFT, "shear"),
    Owned::new(ASHIFT, "f_length"),
    Owned::new(ASHIFT, "crop_factor"),
    Owned::new(ASHIFT, "orthocorr"),
    Owned::new(ASHIFT, "aspect"),
    Owned::new(ASHIFT, "mode"),
    Owned::new(ASHIFT, "cl"),
    Owned::new(ASHIFT, "cr"),
    Owned::new(ASHIFT, "ct"),
    Owned::new(ASHIFT, "cb"),
];

/// Lens dependence, which darktable never shows, at its default, 100.
static FIXED: [Owned; 1] = [Owned::new(ASHIFT, "orthocorr")];

/// darktable's lens dependence, `orthocorr`'s default, which the specific model reads.
const ORTHOCORR: f32 = 100.0;

/// The parameters the controls `values` give the homography, as darktable's `do_crop`
/// reads them (`ashift.c:2668-2676`): the rotation darktable's, the negated control, and
/// Lens dependence its fixed 100.
fn params(values: &Controls) -> Params {
    Params {
        rotation: -values.number("rotation"),
        lensshift_v: values.number("lens_shift_vertical"),
        lensshift_h: values.number("lens_shift_horizontal"),
        shear: values.number("shear"),
        specific: values.choice("lens_model") == SPECIFIC,
        f_length: values.number("focal_length"),
        crop_factor: values.number("crop_factor"),
        orthocorr: ORTHOCORR,
        aspect: values.number("aspect_adjust"),
    }
}

/// The longer side of the extent the crop fit runs on, in pixels: darktable's
/// `NMS_CROP_EPSILON` is an area in pixels, so a fit on a large photo's whole extent often
/// takes all its iterations and fails where darktable's, on its preview buffer, does not
/// (`docs/ports/ashift.md`, Deliberate differences).
const FIT_SIDE: u32 = 1500;

/// The extent the crop fit runs on for an input of `width` × `height`: scaled so its
/// longer side is [`FIT_SIDE`], never up, the same on every computer and in every pipe.
fn fit_extent(width: u32, height: u32) -> [u32; 2] {
    let longer = width.max(height);
    if longer <= FIT_SIDE {
        return [width, height];
    }
    let scaled = |side: u32| {
        ((f64::from(side) * f64::from(FIT_SIDE) / f64::from(longer)).round() as u32).max(1)
    };
    [scaled(width), scaled(height)]
}

/// The margins darktable's `do_crop` writes for `values` on `image`, `None` where its fit
/// fails: full where Automatic cropping is off, else the crop fit's on the developed
/// image's extent scaled so its longer side is 1500 pixels, never up, a deliberate
/// difference from darktable's preview buffer, whose size depends on the window.
fn margins(values: &Controls, image: &ImageContext) -> Option<Margins> {
    let fit = match values.choice("automatic_cropping") {
        OFF => return Some(Margins::FULL),
        LARGEST_AREA => Fit::Largest,
        _ => Fit::Original,
    };
    let [width, height] = fit_extent(image.width, image.height);
    crop(&params(values).correction(), width, height, fit)
}

impl ProcessingTool for RotateAndPerspective {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    /// The definition's, the focal length and crop factor the photo's.
    fn defaults(&self, image: &ImageContext, _base: &Base) -> Controls {
        let mut defaults = DEFINITION.defaults();
        let camera = image.camera.as_ref();
        let (f_length, crop_factor) = photo_lens(
            camera.map_or(0.0, |c| c.focal_length),
            camera.map_or(0.0, |c| c.crop_factor),
        );
        defaults.set("focal_length", ControlValue::Number(f_length));
        defaults.set("crop_factor", ControlValue::Number(crop_factor));
        defaults
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    fn fixed(&self) -> &'static [Owned] {
        &FIXED
    }

    /// Each control off its default sets its parameter, as it is, but Rotation, negated,
    /// darktable's factor of −1; Automatic cropping sets nothing.
    fn bind(&self, values: &ToolValues, _image: &ImageContext, _base: &Base) -> Vec<Setting> {
        BOUND
            .iter()
            .filter_map(|&(control, param)| {
                let value = match (control, values.get(control)?) {
                    ("rotation", ControlValue::Number(value)) => Value::Float(-value),
                    (_, ControlValue::Number(value)) => Value::Float(*value),
                    (_, ControlValue::Choice(value)) => Value::Choice(*value),
                    _ => return None,
                };
                Some(Setting::new(ASHIFT, param, value))
            })
            .collect()
    }

    /// darktable's `gui_changed`, then `do_crop`: after any control but a margin, the
    /// margins the crop fit gives, full where it fails, with Automatic cropping off, its
    /// declared fallback (decision 126). A margin set by itself, as a script may, stands
    /// until the next change of another control refits it.
    fn follow(&self, control: &str, values: &Controls, image: &ImageContext) -> Controls {
        let mut writes = Controls::new();
        if MARGINS.contains(&control) {
            return writes;
        }
        let found = margins(values, image);
        let Margins { cl, cr, ct, cb } = found.unwrap_or(Margins::FULL);
        for (id, value) in MARGINS.iter().zip([cl, cr, ct, cb]) {
            writes.set(id, ControlValue::Number(value));
        }
        if found.is_none() {
            writes.set("automatic_cropping", ControlValue::Choice(OFF));
        }
        writes
    }

    /// Freehand rotation's gestures (`freehand_rotation.rs`).
    fn gesture(
        &self,
        mode: &str,
        gesture: &OperationGesture,
        stage: Stage,
        values: &Controls,
        image: &ImageContext,
    ) -> Option<Controls> {
        (mode == FREEHAND_ROTATION).then(|| {
            freehand_rotation::gesture(gesture, stage, values, image.width, image.height)
        })?
    }

    /// Freehand rotation's crop area, and its line while drawn (`freehand_rotation.rs`).
    fn marks(
        &self,
        mode: &str,
        values: Option<&Controls>,
        under_way: Option<&OperationGesture>,
        _read: &[PlaceRead],
        _image: &ImageContext,
    ) -> Vec<Mark> {
        if mode != FREEHAND_ROTATION {
            return Vec::new();
        }
        freehand_rotation::marks(values, under_way)
    }
}

mod freehand_rotation;

#[cfg(test)]
mod tests;
