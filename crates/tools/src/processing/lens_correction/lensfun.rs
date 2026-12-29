// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (ported from src/iop/lens.cc)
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

//! Lens Correction's Lensfun method (`docs/tools/lens-correction.md`, Controls): the
//! controls that bind its parameters, the rows that show them under Lensfun database in
//! darktable's `gui_init` order, their mapping to `lens`, the photo's own defaults for them
//! and the automatic scale's write.
//!
//! The camera's and the lens's names are each a lens list row ([`Row::LensList`]), choosing
//! one writing the follow writes the operation gives (decision 171). The focal length, the
//! aperture and the distance are one line of three typed fields ([`Row::Fields`]); the
//! camera's crop factor has no row, and the tool keeps it
//! ([`kept`](crate::ProcessingDefinition::kept)): only a camera chosen writes it, as a
//! script or an edit may.
//!
//! The tool's defaults for a photo are the operation's, as `reload_defaults` gives them
//! (`lens.cc:3816-3934`), read from the operation's defaults for the photo (decision 173):
//! the EXIF's, and where lensfun's database finds the photo's camera and lens, the camera's
//! crop factor, the lens's type as the target geometry, the automatic scale and a fixed
//! lens's name. The tool reaches no operation crate, so it reads them from the `Base` it is
//! given, never searching the database itself.

use apertrust_plugin::{ImageContext, ParamValues, text};

use crate::definition::{
    ButtonIcon, ChoiceStyle, ComputeEnd, ComputedRead, End, Face, Field, FieldList, FieldOf,
    Fields, LineStart, Row, Separator, Slider, Unit,
};
use crate::mapping::{self, Map, Mapping};
use crate::{Base, ControlValue, Controls, Owned, Setting, ToolValues};

use super::lists::{APERTURE_READS, DISTANCE_READS, FOCAL_READS};
use super::{DEFINITION, LENS};

/// Target geometry's options, darktable's eight with a label, in the order of its enum
/// (`dt_iop_lens_lenstype_t`) after "unknown", which has none.
pub const TARGET_GEOMETRIES: [&str; 8] = [
    "rectilinear",
    "fisheye",
    "panoramic",
    "equirectangular",
    "orthographic",
    "stereographic",
    "equisolid_angle",
    "thoby_fisheye",
];

/// Mode's options, in the order of the operation's `inverse` choices.
pub const MODES: [&str; 2] = ["correct", "distort"];

/// Scale's compute end item.
pub const AUTOMATIC_SCALE: &str = "automatic_scale";

/// What `lens` computes that [`AUTOMATIC_SCALE`] reads: the automatic scale for the camera
/// and the lens the parameters name.
const LENSFUN_AUTOSCALE: &str = "lensfun_autoscale";

/// The operation's notes that say the camera, or the lens, is not in the database or that
/// the photo names none (`apertrust-op-lens`), which the two lens list rows read.
const CAMERA_NOT_FOUND: &str = "camera_not_found";
const CAMERA_NOT_DETECTED: &str = "camera_not_detected";
const LENS_NOT_FOUND: &str = "lens_not_found";
const LENS_NOT_DETECTED: &str = "lens_not_detected";
/// The note that says lensfun's database cannot be read, and the one that says vignetting
/// is corrected a second time over the camera's own shading compensation.
const DATABASE_UNAVAILABLE: &str = "database_unavailable";
const SHADING_OVERCORRECTED: &str = "shading_overcorrected";

/// The operation's six notes, each the id of a warning line of the tool (decision 171),
/// which [`crate::check::accept`] holds to the operation's manifest: the Lensfun method's
/// five reasons it corrects nothing, then the shading warning.
pub static NOTED: [&str; 6] = [
    DATABASE_UNAVAILABLE,
    CAMERA_NOT_DETECTED,
    CAMERA_NOT_FOUND,
    LENS_NOT_DETECTED,
    LENS_NOT_FOUND,
    SHADING_OVERCORRECTED,
];

/// The warning line under Lens model, showing the first of the operation's notes that its
/// render copies the photo for that is on, which is the one of them the operation gives
/// (`apertrust-op-lens`): the database before the camera, the camera before the lens.
pub const NOT_APPLIED_LINE: Row = Row::Line {
    start: LineStart::Warning(&[
        DATABASE_UNAVAILABLE,
        CAMERA_NOT_DETECTED,
        CAMERA_NOT_FOUND,
        LENS_NOT_DETECTED,
        LENS_NOT_FOUND,
    ]),
    readouts: &[],
    end: &[],
};

/// The warning line under Corrections, beside the row that fixes it: vignetting corrected
/// over the camera's own shading compensation.
pub const SHADING_LINE: Row = Row::Line {
    start: LineStart::Warning(&[SHADING_OVERCORRECTED]),
    readouts: &[],
    end: &[],
};

/// The most bytes of a camera's or a lens's name, darktable's `char[128]` with its
/// terminator.
pub const NAME_BYTES: usize = 127;

/// The most a distance, in metres, takes: darktable's default for a photo that records none.
pub const DISTANCE_MAX: f32 = 1000.0;

/// The controls whose defaults for the photo are the operation's own, as `base` holds them,
/// where lensfun's database finds what the EXIF names ([`defaults`]).
const FROM_THE_OPERATION: [&str; 5] = [
    "camera_model",
    "lens_model",
    "crop_factor",
    "target_geometry",
    "scale",
];

/// The controls with no row (`ProcessingDefinition::kept`): the camera's crop factor.
pub static KEPT: [&str; 1] = ["crop_factor"];

/// Every control that acts only while the method is Lensfun database.
pub static LENSFUN_ONLY: [&str; 12] = [
    "camera_model",
    "lens_model",
    "crop_factor",
    "focal_length",
    "aperture",
    "distance",
    "target_geometry",
    "scale",
    "mode",
    "tca_override",
    "tca_red",
    "tca_blue",
];

/// TCA override and the two sliders it turns on, which darktable hides on a monochrome raw,
/// whose sensor has no colour fringes.
pub static TCA_OVERRIDE: [&str; 3] = ["tca_override", "tca_red", "tca_blue"];

/// Each control against the parameter of `lens` it binds, darktable's `lens.cc` names, and
/// how: a number, a flag or a name as it is, and the two choices by their option's id
/// against the operation's own index. The text controls' rows are the ones the session
/// finds a choice's follow writes by (decision 171).
pub static MAPPING: [Mapping; 12] = [
    same("camera_model", "camera"),
    same("lens_model", "lens"),
    same("crop_factor", "crop"),
    same("focal_length", "focal"),
    same("aperture", "aperture"),
    same("distance", "distance"),
    Mapping {
        control: "target_geometry",
        param: Owned::new(LENS, "target_geom"),
        // The operation's choices, "unknown" first, which no option stands for.
        map: Map::Choice(&[
            ("rectilinear", 1),
            ("fisheye", 2),
            ("panoramic", 3),
            ("equirectangular", 4),
            ("orthographic", 5),
            ("stereographic", 6),
            ("equisolid_angle", 7),
            ("thoby_fisheye", 8),
        ]),
    },
    same("scale", "scale"),
    Mapping {
        control: "mode",
        param: Owned::new(LENS, "inverse"),
        map: Map::Choice(&[("correct", 0), ("distort", 1)]),
    },
    same("tca_override", "tca_override"),
    same("tca_red", "tca_r"),
    same("tca_blue", "tca_b"),
];

const fn same(control: &'static str, param: &'static str) -> Mapping {
    Mapping {
        control,
        param: Owned::new(LENS, param),
        map: Map::Same,
    }
}

/// The rows of Lensfun database, shown while it is the method: the rows that choose the
/// camera and the lens, the line of focal length, aperture and distance, then the rest, in
/// darktable's order (`gui_init`, `lens.cc:4869-5110`).
pub static ROWS: [Row; 9] = [
    Row::LensList {
        control: "camera_model",
        not_found: CAMERA_NOT_FOUND,
        not_detected: CAMERA_NOT_DETECTED,
    },
    Row::LensList {
        control: "lens_model",
        not_found: LENS_NOT_FOUND,
        not_detected: LENS_NOT_DETECTED,
    },
    // Why nothing is corrected, under the row that names the lens, as the one warning line
    // the Lensfun method's notes give at a time.
    NOT_APPLIED_LINE,
    // `[50] mm  f/ [5.6]  [1000] m`, darktable's `dt_gui_hbox` of three editable
    // comboboxes (`lens.cc:4906-4932`), each typed or chosen from the values for the lens
    // found (`lists`). A focal length or an aperture the photo records none of is 0, which
    // the field says.
    Row::Fields(Fields {
        id: "focal_length_aperture_and_distance",
        words: "tool-lens_correction-focal_length_aperture_and_distance",
        labelled: false,
        controls: &["focal_length", "aperture", "distance"],
        fields: &[
            Field {
                of: FieldOf::Control {
                    control: "focal_length",
                    decimals: 1,
                    unknown: true,
                    list: Some(FieldList {
                        reads: &FOCAL_READS,
                    }),
                },
                before: None,
                unit: Some(Unit::Millimetres),
            },
            Field {
                of: FieldOf::Control {
                    control: "aperture",
                    decimals: 2,
                    unknown: true,
                    list: Some(FieldList {
                        reads: &APERTURE_READS,
                    }),
                },
                before: Some(Separator::FNumber),
                unit: None,
            },
            Field {
                of: FieldOf::Control {
                    control: "distance",
                    decimals: 2,
                    unknown: false,
                    list: Some(FieldList {
                        reads: &DISTANCE_READS,
                    }),
                },
                before: None,
                unit: Some(Unit::Metres),
            },
        ],
    }),
    Row::Choice {
        control: "target_geometry",
        style: ChoiceStyle::List,
        end: &[],
    },
    Row::Slider(
        Slider::new("scale")
            .decimals(3)
            .end(End::Compute(ComputeEnd {
                id: AUTOMATIC_SCALE,
                face: Face::Icon(ButtonIcon::Wand),
                unported: false,
                computed: &[ComputedRead {
                    id: LENSFUN_AUTOSCALE,
                    operation: LENS,
                }],
            })),
    ),
    Row::Choice {
        control: "mode",
        style: ChoiceStyle::List,
        end: &[],
    },
    Row::Toggle {
        control: "tca_override",
        end: &[],
    },
    // darktable shows the two sliders only while the override is on.
    Row::When {
        control: "tca_override",
        is: &["true"],
        rows: &[
            Row::Slider(Slider::new("tca_red").decimals(5)),
            Row::Slider(Slider::new("tca_blue").decimals(5)),
        ],
    },
];

/// darktable's `_lens_sanitize` (`lens.cc:3785`): the lens's name cut before its first " or "
/// or " (", unless that is at its very start, where it is kept whole, as Exiv2's lists of
/// candidates and unknown ids ("Unknown (0x0821)") write them. The operation's own
/// restates it for its defaults, which the tool cannot call.
fn sanitize(lens: &str) -> &str {
    let cut = [lens.find(" or "), lens.find(" (")]
        .into_iter()
        .flatten()
        .min();
    match cut {
        Some(at) if at > 0 => &lens[..at],
        _ => lens,
    }
}

/// `name` as a name control holds it: ended before a control character, which a text control
/// cannot hold, as darktable's string ends at a NUL, then cut to its most bytes on a
/// character's boundary.
fn name(name: &str) -> ControlValue {
    let end = name.find(char::is_control).unwrap_or(name.len());
    ControlValue::Text(text::cut(&name[..end], NAME_BYTES).to_owned())
}

/// `value` as the number control `control` holds it: 0 where it is not finite, and brought
/// within its range.
fn number(control: &str, value: f32) -> ControlValue {
    let value = ControlValue::Number(if value.is_finite() { value } else { 0.0 });
    let found = DEFINITION.control(control);
    found
        .and_then(|found| found.clamp(value.clone()).ok())
        .unwrap_or(value)
}

/// Writes the photo's own values of the Lensfun method's controls into `defaults`, the
/// EXIF's as `reload_defaults` reads them: the camera's model, the lens's name sanitized,
/// the crop factor, the focal length, the aperture, and the focus distance, 1000 m where
/// the photo records none. A photo that is not a raw gives none of them. Then those the
/// operation works out from lensfun's database, which `base` holds (decision 173): the
/// camera's and the lens's names, a fixed lens's among them, the camera's crop factor, the
/// lens's type as the target geometry and the automatic scale (`FROM_THE_OPERATION`),
/// each where `lens` gives one a control can hold.
pub fn defaults(defaults: &mut Controls, image: &ImageContext, base: &Base) {
    let camera = image.camera.as_ref();
    let exif = camera.map(|camera| &camera.exif_lens);
    defaults.set(
        "camera_model",
        name(exif.map_or("", |exif| exif.model.as_str())),
    );
    defaults.set(
        "lens_model",
        name(sanitize(exif.map_or("", |exif| exif.lens.as_str()))),
    );
    let distance = exif.map_or(0.0, |exif| exif.focus_distance);
    let distance = if distance.is_finite() && distance != 0.0 {
        distance
    } else {
        DISTANCE_MAX
    };
    for (control, value) in [
        ("crop_factor", camera.map_or(0.0, |c| c.crop_factor)),
        ("focal_length", camera.map_or(0.0, |c| c.focal_length)),
        ("aperture", exif.map_or(0.0, |exif| exif.aperture)),
        ("distance", distance),
    ] {
        defaults.set(control, number(control, value));
    }
    let Some(own) = base.params(LENS) else {
        return;
    };
    for row in MAPPING
        .iter()
        .filter(|row| FROM_THE_OPERATION.contains(&row.control))
    {
        let Some(value) = own.get(row.param.param) else {
            continue;
        };
        let mut one = ParamValues::new();
        one.set(row.param.param, value);
        let mut params = mapping::Params::new();
        params.set(LENS, 0, one);
        // A value no option or range of the control holds, as a lens of unknown type,
        // leaves the EXIF's, or the definition's.
        if let Ok(unbound) = mapping::unbind(&DEFINITION, &params) {
            for (control, value) in unbound.iter() {
                defaults.set(control, value.clone());
            }
        }
    }
}

/// The parameters of `lens` the Lensfun method's controls set, each control `values` holds
/// off its default: darktable's, as the mapping table gives them.
pub fn bind(values: &ToolValues) -> Vec<Setting> {
    mapping::bind(&DEFINITION, values)
}

/// What the compute `compute` writes while the method is Lensfun database: Scale at the
/// automatic scale `lens` computed for the current camera and lens, within Scale's range
/// as darktable's slider takes it (`_autoscale_pressed_lf`). Nothing for another compute,
/// another method, or where `lens` gave none.
pub fn apply(compute: &str, computed: &[(&str, f32)], values: &Controls) -> Option<Controls> {
    if compute != AUTOMATIC_SCALE || values.choice("method") != super::LENSFUN_DATABASE {
        return None;
    }
    let &(_, scale) = computed.iter().find(|(id, _)| *id == LENSFUN_AUTOSCALE)?;
    let mut writes = Controls::new();
    writes.set("scale", number("scale", scale));
    Some(writes)
}

#[cfg(test)]
mod tests;
