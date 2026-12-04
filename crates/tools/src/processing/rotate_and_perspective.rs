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

//! Rotate and perspective (`docs/tools/rotate-and-perspective.md`): darktable's rotate and
//! perspective as the user edits with it, in the first pass (decision 2), on one page in
//! its own order, a deliberate departure from `gui_init`'s: Rotation with Straighten at
//! its end, Automatic cropping, the Structure line, then Manual perspective, a collapsible
//! group, its lens model's rows shown for the specific model alone.
//!
//! It drives `ashift`, which an unedited photo does not run, and is switched (decision
//! 32): off until a command writes a control, then on with darktable's defaults, the
//! focal length and crop factor the photo's. It owns every parameter of `ashift`, each a
//! control under darktable's field name, but `orthocorr`, Lens dependence, which darktable
//! never shows, fixed at 100. Rotation is stored as its slider shows it and negated into
//! the parameter, darktable's factor of −1. Automatic cropping is the tool's alone
//! (decision 126), binding nothing.
//!
//! Every change of a control refits the crop margins, `cl`, `cr`, `ct` and `cb`, controls
//! with no row, as darktable's `gui_changed` runs `do_crop` (`ashift.c:5273-5297`): its
//! follow writes, through [`apertrust_color::perspective::crop`] on the input's extent
//! scaled to a longer side of 1500 pixels, a failed fit giving full margins and Automatic
//! cropping off.
//!
//! While its Show on photo is on, the app draws its crop area on the uncropped photo, as
//! the session maps the margins there ([`ProcessingTool::crop_area`]), and in Original
//! format moves it with the pointer ([`RotateAndPerspective::crop_at`]), darktable's
//! `crop_adjust`.
//!
//! The lens shifts' labels swap while the photo is turned a quarter after the tool, as
//! darktable's `isflipped` swaps them (`ashift.c:3452-3476`): the session says so with the
//! tool's state (`ToolState::turned`).
//!
//! Straighten, Rotation's end item, chooses its cursor (decision 107), in the well's
//! Geometry group, whose line drawn on the photo the app turns into Rotation through
//! [`apertrust_color::perspective::straightening`]. The Structure line's Vertical,
//! Horizontal, Rectangle and Auto are drawn disabled until their cursors and Auto are
//! built.

use apertrust_color::perspective::{
    DEFAULT_F_LENGTH, Fit, MODES, Margins, Params, crop, crop_adjust, photo_lens,
};
use apertrust_plugin::{ImageContext, Value};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    ButtonIcon, ChoiceStyle, ComputeEnd, Control, ControlKind, CursorDef, CursorGroup, Curve, End,
    Face, Followed, Gesture, Group, GroupKind, LineStart, ModeEnd, ProcessingDefinition, Row,
    Slider, Surface, Tab, ToolCursor, ToolDefinition, Unit,
};
use crate::{Base, ControlValue, Controls, Owned, ProcessingTool, Setting, ToolValues};

pub struct RotateAndPerspective;

/// The operation it drives, and the tool's id.
pub const ASHIFT: &str = "ashift";

/// Automatic cropping's options, darktable's `dt_iop_ashift_crop_t`: off, largest area
/// and original format.
const CROP_MODES: [&str; 3] = ["off", "largest_area", "original_format"];
const OFF: u32 = 0;
const LARGEST_AREA: u32 = 1;
const ORIGINAL_FORMAT: u32 = 2;

/// The lens model's specific option, of [`MODES`].
const SPECIFIC: u32 = 1;

/// Rotation, the value its slider shows, and its range.
pub const ROTATION: &str = "rotation";
const ROTATION_RANGE: (f32, f32) = (-180.0, 180.0);

/// The margins, written by the follow writes alone.
pub const MARGINS: [&str; 4] = ["cl", "cr", "ct", "cb"];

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
    Control::number(ROTATION, ROTATION_RANGE, 0.1, 0.0, Some(Unit::Degrees)),
    Control {
        id: "cropmode",
        kind: ControlKind::Choice {
            options: &CROP_MODES,
            default: LARGEST_AREA,
            unported: &[],
        },
        unit: None,
        unported: false,
    },
    Control::number("lensshift_v", (-2.0, 2.0), 0.01, 0.0, None),
    Control::number("lensshift_h", (-2.0, 2.0), 0.01, 0.0, None),
    Control::number("shear", (-0.5, 0.5), 0.001, 0.0, None),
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
    Control::number(
        "f_length",
        (1.0, 2000.0),
        1.0,
        DEFAULT_F_LENGTH,
        Some(Unit::Millimetres),
    ),
    Control::number("crop_factor", (0.5, 10.0), 0.01, 1.0, None),
    Control::number("aspect", (0.5, 2.0), 0.01, 1.0, None),
    Control::number("cl", (0.0, 1.0), 0.01, 0.0, None),
    Control::number("cr", (0.0, 1.0), 0.01, 1.0, None),
    Control::number("ct", (0.0, 1.0), 0.01, 0.0, None),
    Control::number("cb", (0.0, 1.0), 0.01, 1.0, None),
];

/// darktable's lens model's rows, its `specifics` box, shown for the specific model alone.
static SPECIFICS: [Row; 3] = [
    Row::Slider(
        Slider::new("f_length")
            .soft(10.0, 1000.0)
            .decimals(0)
            .curve(Curve::Log10),
    ),
    Row::Slider(Slider::new("crop_factor").soft(1.0, 2.0)),
    Row::Slider(Slider::new("aspect").curve(Curve::Custom {
        set: log2_set,
        get: log2_get,
    })),
];

/// darktable's collapsible section, `plugins/darkroom/ashift/expand_values`.
static MANUAL_PERSPECTIVE: [Row; 5] = [
    Row::Slider(
        Slider::new("lensshift_v")
            .soft(-1.0, 1.0)
            .decimals(3)
            .turned(),
    ),
    Row::Slider(
        Slider::new("lensshift_h")
            .soft(-1.0, 1.0)
            .decimals(3)
            .turned(),
    ),
    Row::Slider(Slider::new("shear").soft(-0.2, 0.2).decimals(3)),
    Row::Choice {
        control: "mode",
        style: ChoiceStyle::List,
        end: &[],
    },
    Row::When {
        control: "mode",
        is: &["specific"],
        rows: &SPECIFICS,
    },
];

/// A cursor's button, drawn disabled until its cursor is built.
const fn mode(id: &'static str, icon: ButtonIcon) -> End {
    End::Mode(ModeEnd {
        id,
        icon,
        unported: true,
    })
}

/// The Straighten cursor (decisions 104 and 107): a line drawn on the photo sets Rotation
/// so that it is level or upright, darktable's right-drag. No key, as darktable's has none.
static CURSORS: [ToolCursor; 1] = [ToolCursor {
    cursor: CursorDef {
        id: "straighten",
        group: CursorGroup::Geometry,
        icon: "straighten",
        key: None,
        order: 200,
        gestures: &[Gesture::Shape],
        surfaces: &[Surface::Viewer],
        options: &[],
    },
    picker: None,
}];

static ROWS: [Row; 4] = [
    Row::Slider(
        Slider::new("rotation")
            .soft(-10.0, 10.0)
            .end(End::Mode(ModeEnd {
                id: "straighten",
                icon: ButtonIcon::Straighten,
                unported: false,
            })),
    ),
    Row::Choice {
        control: "cropmode",
        style: ChoiceStyle::List,
        end: &[],
    },
    Row::Line {
        start: LineStart::Label("structure"),
        readout: None,
        end: &[
            mode("vertical", ButtonIcon::StructureVertical),
            mode("horizontal", ButtonIcon::StructureHorizontal),
            mode("rectangle", ButtonIcon::StructureRectangle),
            End::Compute(ComputeEnd {
                id: "auto",
                face: Face::Text,
                unported: true,
            }),
        ],
    },
    Row::Group(Group {
        id: "manual_perspective",
        kind: GroupKind::Collapsible,
        rows: &MANUAL_PERSPECTIVE,
    }),
];

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    // Its crop area and lines on the uncropped photo, while its Show on photo is on
    // (decision 124), where darktable shows them while its module has focus.
    tool: ToolDefinition {
        on_photo: true,
        cursors: &CURSORS,
        ..ToolDefinition::processing(
            ASHIFT,
            &[Tab {
                id: None,
                rows: &ROWS,
            }],
        )
    },
    version: 1,
    layers: false,
    auto: false,
    switched: true,
    always_on: false,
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
    // The margins, in no row, and the crop mode, set off by a failed fit (decision 126).
    followed: &[
        Followed {
            control: "cl",
            fallback: None,
        },
        Followed {
            control: "cr",
            fallback: None,
        },
        Followed {
            control: "ct",
            fallback: None,
        },
        Followed {
            control: "cb",
            fallback: None,
        },
        Followed {
            control: "cropmode",
            fallback: Some("off"),
        },
    ],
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
        lensshift_v: values.number("lensshift_v"),
        lensshift_h: values.number("lensshift_h"),
        shear: values.number("shear"),
        specific: values.choice("mode") == SPECIFIC,
        f_length: values.number("f_length"),
        crop_factor: values.number("crop_factor"),
        orthocorr: ORTHOCORR,
        aspect: values.number("aspect"),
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
    let fit = match values.choice("cropmode") {
        OFF => return Some(Margins::FULL),
        LARGEST_AREA => Fit::Largest,
        _ => Fit::Original,
    };
    let [width, height] = fit_extent(image.width, image.height);
    crop(&params(values).correction(), width, height, fit)
}

impl RotateAndPerspective {
    /// Whether the crop area moves while the controls hold `values`: in Original format
    /// alone, as darktable's `button_pressed` takes it only in `ASHIFT_CROP_ASPECT`
    /// (`ashift.c:4826-4850`).
    pub fn crop_moves(values: &Controls) -> bool {
        values.choice("cropmode") == ORIGINAL_FORMAT
    }

    /// The margins darktable's `crop_adjust` writes as the crop area is dragged so its
    /// centre is at `centre`, fractions of the operation's output across and down, while
    /// the controls hold `values`, every control, the edit's over the defaults: the
    /// largest area of the photo's aspect centred there, on the extent the crop fit runs
    /// on. `None` where Automatic cropping is not Original format, where darktable's area
    /// does not move, and where the area would be under 1% of the photo, where darktable's
    /// margins stay as they were. Pure, as [`ProcessingTool::action`] is: the app computes
    /// it from the values it shows and sends each margin as `SetControl`.
    pub fn crop_at(values: &Controls, image: &ImageContext, centre: [f32; 2]) -> Option<Controls> {
        if !Self::crop_moves(values) {
            return None;
        }
        let [width, height] = fit_extent(image.width, image.height);
        let Margins { cl, cr, ct, cb } =
            crop_adjust(&params(values).correction(), width, height, centre)?;
        let mut writes = Controls::new();
        for (id, value) in MARGINS.iter().zip([cl, cr, ct, cb]) {
            writes.set(id, ControlValue::Number(value));
        }
        Some(writes)
    }

    /// The rotation a straightening line adds to Rotation, in the degrees its slider shows:
    /// `line` drawn from its start to its end in points on the screen, `axes` the
    /// operation's output's x and y there, darktable's `_calculate_straightening`
    /// ([`apertrust_color::perspective::straightening`]); 0 for a line under 25 points.
    pub fn straightening(line: [f32; 2], axes: [[f32; 2]; 2]) -> f32 {
        apertrust_color::perspective::straightening(line, axes)
    }

    /// Rotation as the Straighten cursor's `line` sets it while the controls hold `values`
    /// (decision 107), as darktable's `button_released` does (`ashift.c:5060-5072`): its
    /// value plus [`Self::straightening`], wrapped round into its range as an angle and
    /// rounded to its slider's two decimals, as darktable's slider takes a value set
    /// (`dt_bauhaus_slider_set`, `bauhaus.c:3695-3718`, `:3951-3958`). `None` for a line
    /// that sets nothing. Pure: the app sends it as one `SetControl`, which the margins
    /// follow.
    pub fn straighten(values: &Controls, line: [f32; 2], axes: [[f32; 2]; 2]) -> Option<f32> {
        let angle = Self::straightening(line, axes);
        if angle == 0.0 {
            return None;
        }
        let (min, max) = ROTATION_RANGE;
        let set = values.number(ROTATION) + angle;
        let rotation = if (min..=max).contains(&set) {
            set
        } else {
            min + (set + max - 2.0 * min).rem_euclid(max - min)
        };
        Some((rotation * 100.0).round() / 100.0)
    }
}

impl ProcessingTool for RotateAndPerspective {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    /// The definition's, the focal length and crop factor the photo's.
    fn defaults(&self, image: &ImageContext) -> Controls {
        let mut defaults = DEFINITION.defaults();
        let camera = image.camera.as_ref();
        let (f_length, crop_factor) = photo_lens(
            camera.map_or(0.0, |c| c.focal_length),
            camera.map_or(0.0, |c| c.crop_factor),
        );
        defaults.set("f_length", ControlValue::Number(f_length));
        defaults.set("crop_factor", ControlValue::Number(crop_factor));
        defaults
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    fn fixed(&self) -> &'static [Owned] {
        &FIXED
    }

    /// Each control off its default sets its parameter of the same name, as it is, but
    /// Rotation, negated, darktable's factor of −1; Automatic cropping sets nothing.
    fn bind(&self, values: &ToolValues, _image: &ImageContext, _base: &Base) -> Vec<Setting> {
        OWNS.iter()
            .filter_map(|owned| {
                let value = match (owned.param, values.get(owned.param)?) {
                    ("rotation", ControlValue::Number(value)) => Value::Float(-value),
                    (_, ControlValue::Number(value)) => Value::Float(*value),
                    (_, ControlValue::Choice(value)) => Value::Choice(*value),
                    _ => return None,
                };
                Some(Setting::new(ASHIFT, owned.param, value))
            })
            .collect()
    }

    /// The margins, `cl`, `ct`, `cr` and `cb`, as darktable's `gui_post_expose` draws them
    /// (`ashift.c:4130-4198`).
    fn crop_area(&self, values: &Controls) -> Option<[f32; 4]> {
        Some(["cl", "ct", "cr", "cb"].map(|id| values.number(id)))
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
            writes.set("cropmode", ControlValue::Choice(OFF));
        }
        writes
    }
}

#[cfg(test)]
mod tests;
