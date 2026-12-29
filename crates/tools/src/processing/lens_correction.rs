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

//! Lens Correction (`docs/tools/lens-correction.md`): darktable 5.8.0's lens correction as
//! the user edits with it, in the first pass (decisions 2 and 166): Correction method,
//! Corrections, then the method's own rows, then the Manual vignette correction group,
//! closed at first, under every method. Embedded metadata shows the Fine-tuning group,
//! closed at first, holding Distortion, Vignetting, TCA red, TCA blue and Image scale;
//! Lensfun database shows the Camera model and Lens model rows, the line of Focal length,
//! Aperture and Distance, Target geometry, Scale, Mode, TCA override and, while it is on,
//! TCA red and TCA blue (`lensfun`); Only manual
//! vignette hides Corrections and the method's rows. Lensfun database is listed and drawn
//! disabled, and gated: while the gate stays, the tool binds nothing for it (`Tool`). The
//! six warning lines that the operation's notes turn on are drawn: five under Lens model,
//! of which one shows at a time, and the shading warning under Corrections
//! ([`lensfun::NOT_APPLIED_LINE`], [`lensfun::SHADING_LINE`]). The camera's crop factor has no
//! row, and the Corrections done readout and Show vignette correction come with their own
//! pull requests.
//!
//! It drives `lens`, which an unedited photo does not run, and is switched (decision 32):
//! off until a command writes a control, then on with darktable's `reload_defaults` for
//! the photo: Embedded metadata where the raw carries corrections, else Lensfun database,
//! and every correction, or distortion and vignetting alone on a monochrome raw. Each
//! control is one parameter as it is, but for the manual vignette's three, which
//! darktable's sliders show as percentages of a fraction, and Target geometry and Mode,
//! whose options the operation's choices follow by name. The Image scale's automatic
//! scale, which writes 1, waits for the compute's readout (decision 19); Scale's reads the
//! operation's (`lensfun::apply`).
//!
//! The tool lists Embedded metadata only on a raw that carries corrections, and draws a
//! fine-tune of a correction the raw's data does not hold disabled, as darktable's
//! `gui_changed` (`lens.cc:4744-4829`) hides or leaves live by the kind of corrections the
//! raw records, and the TCA override and its two sliders on a monochrome raw, which
//! darktable hides (decision 30: only Exposure's two camera rows are ever hidden). It is
//! not safe to copy and not in styles, as darktable's `IOP_FLAGS_UNSAFE_COPY` makes it
//! (decision 106).

use apertrust_plugin::{ImageContext, LensCorrection as Recorded, ReadoutValue, Value};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    ChoiceStyle, Control, ControlKind, Group, GroupKind, ProcessingDefinition, Row, Slider, Tab,
    ToolDefinition, Unit,
};
use crate::mapping;
use crate::{Base, ControlValue, Controls, Owned, ProcessingTool, Setting, ToolValues};

pub mod lensfun;
mod lists;

/// Lens Correction, `GATED` while Lensfun database is gated: `LensCorrection`, which the
/// app shows, or `Ungated`, which the tests of its binding and its rows drive.
///
/// While Lensfun database is gated, a method that holds it applies to no photo: the tool
/// binds nothing, the method row shows it chosen and disabled, and Only manual vignette
/// stays the choice that applies. The one check is `applies`; the change that lifts the
/// gate removes it, and with it `Ungated` and this parameter.
pub struct Tool<const GATED: bool>;

/// Lens Correction as the app shows it, Lensfun database gated.
pub type LensCorrection = Tool<true>;

/// Lens Correction with Lensfun database not gated: the same tool, whose method applies
/// to every photo. For tests only, no list of tools holds it; the change that lifts the
/// gate removes it.
#[doc(hidden)]
pub type Ungated = Tool<false>;

// A type alias of a generic unit struct names no value, so each tool's value is a constant
// of its alias's name, as a unit struct's is.
#[expect(
    non_upper_case_globals,
    reason = "the tool's value, named as its type, as a unit struct's is"
)]
pub const LensCorrection: LensCorrection = Tool;

#[doc(hidden)]
#[expect(
    non_upper_case_globals,
    reason = "the tool's value, named as its type, as a unit struct's is"
)]
pub const Ungated: Ungated = Tool;

/// The tool's id.
pub const LENS_CORRECTION: &str = "lens_correction";

/// The operation it drives.
const LENS: &str = "lens";

/// Correction method's options, in the order of the operation's `method` choices.
pub const METHODS: [&str; 3] = [
    "embedded_metadata",
    "lensfun_database",
    "only_manual_vignette",
];
const EMBEDDED_METADATA: u32 = 0;
pub(crate) const LENSFUN_DATABASE: u32 = 1;
const ONLY_MANUAL_VIGNETTE: u32 = 2;

/// Corrections' options, darktable's eight in its enum's order, which the operation's
/// `modify_flags` choices follow.
pub const CORRECTIONS: [&str; 8] = [
    "none",
    "all",
    "distortion_and_tca",
    "distortion_and_vignetting",
    "tca_and_vignetting",
    "only_distortion",
    "only_tca",
    "only_vignetting",
];
const ALL: u32 = 1;
const DISTORTION_AND_VIGNETTING: u32 = 3;

/// The corrections each option of Corrections asks for, by its place: distortion, TCA,
/// vignetting, darktable's `DT_IOP_LENS_MODFLAG_*` bits.
const ASKS: [(bool, bool, bool); 8] = [
    (false, false, false),
    (true, true, true),
    (true, true, false),
    (true, false, true),
    (false, true, true),
    (true, false, false),
    (false, true, false),
    (false, false, true),
];

/// The control of each parameter it binds as it is, with the parameter, darktable's name.
const BOUND: [(&str, &str); 5] = [
    ("distortion", "cor_dist_ft"),
    ("vignetting", "cor_vig_ft"),
    ("fine_tune_tca_red", "cor_ca_r_ft"),
    ("fine_tune_tca_blue", "cor_ca_b_ft"),
    ("image_scale", "scale_md"),
];

/// The manual vignette's controls, shown as percentages, with the parameter each binds and
/// what the control shows of it: darktable's slider factor of 100
/// (`dt_bauhaus_slider_set_format` on a fraction), so the parameter is the control over 100
/// ([`mapping::stored`]).
const PERCENTAGES: [(&str, &str); 3] = [
    ("strength", "v_strength"),
    ("radius", "v_radius"),
    ("steepness", "v_steepness"),
];
const PERCENT: f32 = 100.0;

/// The fine-tunes, which act on nothing while Corrections is None.
const FINE_TUNES: [&str; 5] = [
    "distortion",
    "vignetting",
    "fine_tune_tca_red",
    "fine_tune_tca_blue",
    "image_scale",
];

/// darktable's hard ranges and defaults, its params' introspection's; each step darktable's
/// `dt_bauhaus_slider_get_step` over its range, 0.01 for a span of 2. The Lensfun method's
/// follow, in darktable's `gui_init` order, the camera's crop factor after the camera's name.
static CONTROLS: [Control; 22] = [
    Control {
        id: "method",
        kind: ControlKind::Choice {
            options: &METHODS,
            default: EMBEDDED_METADATA,
            unported: &["lensfun_database"],
        },
        unit: None,
        unported: false,
    },
    Control {
        id: "corrections",
        kind: ControlKind::Choice {
            options: &CORRECTIONS,
            default: ALL,
            unported: &[],
        },
        unit: None,
        unported: false,
    },
    Control::number("distortion", (0.0, 2.0), 0.01, 1.0, None),
    Control::number("vignetting", (0.0, 2.0), 0.01, 1.0, None),
    Control::number("fine_tune_tca_red", (0.0, 2.0), 0.01, 1.0, None),
    Control::number("fine_tune_tca_blue", (0.0, 2.0), 0.01, 1.0, None),
    Control::number("image_scale", (0.1, 2.0), 0.01, 1.0, None),
    // The Lensfun method's. The names are what the lens list rows choose, darktable's
    // `char[128]`; the three fields are above 0 where a photo records them, 0 where it
    // does not, and the crop factor is the camera's, which a camera chosen writes.
    Control::text_of("camera_model", "", lensfun::NAME_BYTES),
    Control::text_of("lens_model", "", lensfun::NAME_BYTES),
    Control::number("crop_factor", (0.0, 100.0), 0.01, 0.0, None),
    Control::number(
        "focal_length",
        (0.0, 10_000.0),
        1.0,
        0.0,
        Some(Unit::Millimetres),
    ),
    Control::number("aperture", (0.0, 1000.0), 0.1, 0.0, None),
    Control::number("distance", (0.0, lensfun::DISTANCE_MAX), 0.1, 1000.0, None),
    Control {
        id: "target_geometry",
        kind: ControlKind::Choice {
            options: &lensfun::TARGET_GEOMETRIES,
            default: 0,
            unported: &[],
        },
        unit: None,
        unported: false,
    },
    Control::number("scale", (0.1, 2.0), 0.01, 1.0, None),
    Control {
        id: "mode",
        kind: ControlKind::Choice {
            options: &lensfun::MODES,
            default: 0,
            unported: &[],
        },
        unit: None,
        unported: false,
    },
    Control::flag("tca_override", false),
    Control::number("tca_red", (0.99, 1.01), 0.0001, 1.0, None),
    Control::number("tca_blue", (0.99, 1.01), 0.0001, 1.0, None),
    // darktable's 0 to 1 fractions as percentages, a step of 1 % (`dt_bauhaus_slider_get_step`
    // over a factor of 100), its defaults 0, 0.5 and 0.5.
    Control::number("strength", (0.0, 100.0), 1.0, 0.0, Some(Unit::Percent)),
    Control::number("radius", (0.0, 100.0), 1.0, 50.0, Some(Unit::Percent)),
    Control::number("steepness", (0.0, 100.0), 1.0, 50.0, Some(Unit::Percent)),
];

/// darktable's collapsible section, `plugins/darkroom/lens/expand_fine_tune`.
static FINE_TUNING: [Row; 5] = [
    Row::Slider(Slider::new("distortion").decimals(3)),
    Row::Slider(Slider::new("vignetting").decimals(3)),
    Row::Slider(Slider::new("fine_tune_tca_red").decimals(3)),
    Row::Slider(Slider::new("fine_tune_tca_blue").decimals(3)),
    Row::Slider(Slider::new("image_scale").decimals(4)),
];

/// darktable's collapsible section, `plugins/darkroom/lens/expand_vignette`, under every
/// method.
static MANUAL_VIGNETTE: [Row; 3] = [
    Row::Slider(Slider::new("strength").decimals(1)),
    Row::Slider(Slider::new("radius").decimals(1)),
    Row::Slider(Slider::new("steepness").decimals(1)),
];

static ROWS: [Row; 6] = [
    Row::Choice {
        control: "method",
        style: ChoiceStyle::List,
        end: &[],
    },
    // Only manual vignette corrects nothing else, so it hides Corrections, as darktable does.
    Row::When {
        control: "method",
        is: &["embedded_metadata", "lensfun_database"],
        rows: &[Row::Choice {
            control: "corrections",
            style: ChoiceStyle::List,
            end: &[],
        }],
    },
    // Vignetting corrected over the camera's own shading compensation, under the rows that
    // choose what is corrected, where Corrections done will come.
    lensfun::SHADING_LINE,
    // The embedded method's own rows.
    Row::When {
        control: "method",
        is: &["embedded_metadata"],
        rows: &[Row::Group(Group {
            id: "fine_tuning",
            kind: GroupKind::Collapsible,
            rows: &FINE_TUNING,
            ..Group::NONE
        })],
    },
    // The Lensfun method's.
    Row::When {
        control: "method",
        is: &["lensfun_database"],
        rows: &lensfun::ROWS,
    },
    Row::Group(Group {
        id: "manual_vignette_correction",
        kind: GroupKind::Collapsible,
        rows: &MANUAL_VIGNETTE,
        ..Group::NONE
    }),
];

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        main_controls: &["method", "corrections"],
        ..ToolDefinition::processing(
            LENS_CORRECTION,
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
    // darktable's `description()` in src/iop/lens.cc at the reference release.
    facts: Some(Facts {
        purpose: Purpose::Corrective,
        input: Line::LinearRgbSceneReferred,
        process: Line::GeometricAndReconstructionRgb,
        output: Line::LinearRgbSceneReferred,
    }),
    // src/iop/lens.cc's flags: `IOP_FLAGS_UNSAFE_COPY`, and not `_INCLUDE_IN_STYLES`.
    copy_safe: false,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &lensfun::KEPT,
    mapping: &lensfun::MAPPING,
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
};

/// Every parameter of `lens` the schema holds: the embedded method's and the manual
/// vignette's, the Lensfun method's, and `method` and `modify_flags`, which every method
/// shares. Each has a control.
static OWNS: [Owned; 22] = [
    Owned::new(LENS, "method"),
    Owned::new(LENS, "modify_flags"),
    Owned::new(LENS, "cor_dist_ft"),
    Owned::new(LENS, "cor_vig_ft"),
    Owned::new(LENS, "cor_ca_r_ft"),
    Owned::new(LENS, "cor_ca_b_ft"),
    Owned::new(LENS, "scale_md"),
    Owned::new(LENS, "v_strength"),
    Owned::new(LENS, "v_radius"),
    Owned::new(LENS, "v_steepness"),
    Owned::new(LENS, "inverse"),
    Owned::new(LENS, "scale"),
    Owned::new(LENS, "crop"),
    Owned::new(LENS, "focal"),
    Owned::new(LENS, "aperture"),
    Owned::new(LENS, "distance"),
    Owned::new(LENS, "target_geom"),
    Owned::new(LENS, "camera"),
    Owned::new(LENS, "lens"),
    Owned::new(LENS, "tca_override"),
    Owned::new(LENS, "tca_r"),
    Owned::new(LENS, "tca_b"),
];

/// The reason a fine-tune of a correction the raw's data does not hold gives for being
/// disabled (`tool-lens_correction-unavailable-not_recorded`).
const NOT_RECORDED: &str = "not_recorded";
/// Why a control but the method is disabled while the method cannot apply (`applies`).
const METHOD_NOT_APPLIED: &str = "method_not_applied";
/// Why the manual vignette's controls are disabled while the method is Lensfun database,
/// which the tool does not bind yet (`applies`), where Only manual vignette would apply
/// them.
const LENSFUN_NOT_PORTED: &str = "lensfun_not_ported";
/// Why TCA override and its two sliders are disabled on a monochrome raw, whose sensor has
/// no colour fringes to correct (`lensfun::TCA_OVERRIDE`): darktable hides them there.
const MONOCHROME: &str = "monochrome";

/// Whether `control` is a fine-tune of a correction the raw's data does not hold, which
/// moving changes nothing of: Distortion on a DNG without WarpRectilinear, Vignetting on a
/// DNG without FixVignetteRadial and on an Olympus or Panasonic raw, which records no
/// vignetting, and TCA red and TCA blue on a DNG, whose warp carries its chromatic
/// aberration, on an Olympus raw without its chromatic aberration data and on a Panasonic
/// raw, which records none. darktable's `gui_changed` hides the DNG's and shows the others
/// live, and the tool draws them disabled, as decision 30 has every control but Exposure's
/// two camera rows.
fn not_recorded(control: &str, image: &ImageContext) -> bool {
    match (control, recorded(image)) {
        ("distortion", Some(Recorded::Dng(dng))) => !dng.has_warp,
        ("vignetting", Some(Recorded::Dng(dng))) => !dng.has_vignette,
        ("vignetting", Some(Recorded::Olympus(_) | Recorded::Panasonic(_))) => true,
        ("fine_tune_tca_red" | "fine_tune_tca_blue", Some(Recorded::Dng(_))) => true,
        ("fine_tune_tca_red" | "fine_tune_tca_blue", Some(Recorded::Olympus(olympus))) => {
            !olympus.has_ca
        }
        ("fine_tune_tca_red" | "fine_tune_tca_blue", Some(Recorded::Panasonic(_))) => true,
        _ => false,
    }
}

/// Whether a fine-tune acts under the corrections `asked` for: Vignetting with vignetting,
/// TCA red and blue with TCA, Distortion with distortion or TCA, since Fujifilm's and a
/// DNG's TCA tables follow its warp, and Image scale with any.
fn acts(control: &str, (distortion, tca, vignetting): (bool, bool, bool)) -> bool {
    match control {
        "distortion" => distortion || tca,
        "vignetting" => vignetting,
        "fine_tune_tca_red" | "fine_tune_tca_blue" => tca,
        _ => distortion || tca || vignetting,
    }
}

/// Whether the method `method` can apply to `image`: not Lensfun database while it is
/// `gated`, until the rows that choose the camera and the lens are drawn (the gate
/// the change that draws those rows lifts, by removing its arm), nor Embedded metadata on a photo
/// that records no corrections, held by an edit made on another. Correction method's row
/// shows either drawn disabled with its reason. No command can set Lensfun database
/// ([`ControlKind::Choice::unported`]), but a photo without corrections has it by default.
fn applies(method: u32, image: &ImageContext, gated: bool) -> bool {
    match method {
        LENSFUN_DATABASE => !gated,
        EMBEDDED_METADATA => recorded(image).is_some(),
        _ => true,
    }
}

/// The method `reload_defaults` gives the photo: Embedded metadata where the raw carries
/// corrections, else Lensfun database.
fn default_method(image: &ImageContext) -> u32 {
    if recorded(image).is_some() {
        EMBEDDED_METADATA
    } else {
        LENSFUN_DATABASE
    }
}

/// The corrections the photo's raw records, which darktable's `reload_defaults` reads.
fn recorded(image: &ImageContext) -> Option<&Recorded> {
    image.camera.as_ref()?.lens_correction.as_ref()
}

/// Whether the photo is darktable's monochrome (`dt_image_is_monochrome`): a raw without a
/// colour filter array.
fn monochrome(image: &ImageContext) -> bool {
    image
        .camera
        .as_ref()
        .is_some_and(|camera| camera.cfa.is_none())
}

impl<const GATED: bool> ProcessingTool for Tool<GATED> {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    /// The definition's, with `reload_defaults`' method and corrections for the photo
    /// (`lens.cc:3816-3953`): Embedded metadata where the raw carries corrections, else
    /// Lensfun database; every correction, distortion and vignetting on a monochrome raw;
    /// and the Lensfun method's camera, lens, crop factor, target geometry and scale as
    /// the operation's defaults for the photo in `base` give them, lensfun's database's
    /// where it finds the photo's camera and lens, its focal length, aperture and distance
    /// the EXIF's ([`lensfun::defaults`]).
    fn defaults(&self, image: &ImageContext, base: &Base) -> Controls {
        let mut defaults = DEFINITION.defaults();
        let method = default_method(image);
        let corrections = if monochrome(image) {
            DISTORTION_AND_VIGNETTING
        } else {
            ALL
        };
        defaults.set("method", ControlValue::Choice(method));
        defaults.set("corrections", ControlValue::Choice(corrections));
        lensfun::defaults(&mut defaults, image, base);
        defaults
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    fn noted(&self) -> &'static [&'static str] {
        &lensfun::NOTED
    }

    /// The method lists Embedded metadata only on a raw that carries corrections, as
    /// darktable's `reload_defaults` rebuilds its list (decision 30); every other choice,
    /// every option.
    fn options(&self, control: &str, image: &ImageContext) -> Vec<&'static str> {
        match control {
            "method" => METHODS
                .iter()
                .copied()
                .filter(|&method| method != "embedded_metadata" || recorded(image).is_some())
                .collect(),
            "corrections" => CORRECTIONS.to_vec(),
            "target_geometry" => lensfun::TARGET_GEOMETRIES.to_vec(),
            "mode" => lensfun::MODES.to_vec(),
            _ => Vec::new(),
        }
    }

    /// A fine-tune acts on nothing where Corrections leaves its correction out, None
    /// leaving all out (`acts`), nor where the raw's data holds none of it
    /// (`not_recorded`; decision 30, darktable shows these live or hides them, and moving
    /// them changes nothing). Every control but the method acts on nothing while the
    /// method cannot apply to the photo (`applies`), since the tool then binds nothing,
    /// the fine-tunes and Image scale while the method is not Embedded metadata and the
    /// Lensfun method's controls while it is not Lensfun database, whose rows are then
    /// hidden, and TCA override and its sliders on a monochrome raw, which darktable
    /// hides.
    fn available(&self, control: &str, values: &Controls, image: &ImageContext) -> bool {
        let method = values.choice("method");
        if control != "method" && !applies(method, image, GATED) {
            return false;
        }
        let acts_under = |own: &[&str], under| !own.contains(&control) || method == under;
        if !acts_under(&FINE_TUNES, EMBEDDED_METADATA)
            || !acts_under(&lensfun::LENSFUN_ONLY, LENSFUN_DATABASE)
            || (monochrome(image) && lensfun::TCA_OVERRIDE.contains(&control))
        {
            return false;
        }
        let asked = ASKS
            .get(values.choice("corrections") as usize)
            .copied()
            .unwrap_or((true, true, true));
        let left_out = FINE_TUNES.contains(&control) && !acts(control, asked);
        !left_out && !not_recorded(control, image)
    }

    /// Why a fine-tune is disabled where the raw's data holds no such correction, any
    /// control but the method while the method cannot apply, the manual vignette's saying
    /// that Lensfun database is not ported yet where Only manual vignette would apply them,
    /// and TCA override with its sliders on a monochrome raw; while Corrections is None
    /// the control's own tooltip stands.
    fn unavailable(
        &self,
        id: &str,
        values: &Controls,
        image: &ImageContext,
    ) -> Option<&'static str> {
        let method = values.choice("method");
        let not_applied = id != "method" && !applies(method, image, GATED);
        let manual = PERCENTAGES.iter().any(|&(control, _)| control == id);
        let no_fringes =
            method == LENSFUN_DATABASE && monochrome(image) && lensfun::TCA_OVERRIDE.contains(&id);
        (not_recorded(id, image).then_some(NOT_RECORDED))
            .or_else(|| {
                (not_applied && manual && method == LENSFUN_DATABASE).then_some(LENSFUN_NOT_PORTED)
            })
            .or_else(|| not_applied.then_some(METHOD_NOT_APPLIED))
            .or_else(|| no_fringes.then_some(MONOCHROME))
    }

    /// Each control off its default sets its parameter, as it is, the manual vignette's
    /// percentages as the fractions darktable stores; the method and the
    /// corrections by their options' places among the operation's choices, which the
    /// tool's lists keep. Only manual vignette sets the manual vignette alone, since its
    /// Corrections and Fine-tuning are hidden and the operation reads none of them;
    /// Embedded metadata the fine-tunes, and Lensfun database its own controls
    /// ([`lensfun::bind`]), each hidden while the method is another. The method is
    /// always set, so the tool on plans its operation ([`Self::planned_while_on`]), but
    /// for a method that cannot apply to the photo (`applies`): that binds nothing, so the
    /// photo renders without the tool, as its method row shows, where the operation would
    /// refuse it and fail the whole render.
    fn bind(&self, values: &ToolValues, image: &ImageContext, _base: &Base) -> Vec<Setting> {
        let method = values
            .choice("method")
            .unwrap_or_else(|| default_method(image));
        if !applies(method, image, GATED) {
            return Vec::new();
        }
        let only_vignette = method == ONLY_MANUAL_VIGNETTE;
        let chosen = values
            .choice("corrections")
            .filter(|_| !only_vignette)
            .map(|corrections| Setting::new(LENS, "modify_flags", Value::Choice(corrections)));
        let numbers = BOUND
            .iter()
            .filter(|_| method == EMBEDDED_METADATA)
            .filter_map(|&(control, param)| {
                Some(Setting::new(
                    LENS,
                    param,
                    Value::Float(values.number(control)?),
                ))
            });
        let own = (method == LENSFUN_DATABASE)
            .then(|| lensfun::bind(values))
            .into_iter()
            .flatten();
        let fractions = PERCENTAGES.iter().filter_map(|&(control, param)| {
            let shown = values.number(control)?;
            Some(Setting::new(
                LENS,
                param,
                Value::Float(mapping::stored(shown, PERCENT)),
            ))
        });
        std::iter::once(Setting::new(LENS, "method", Value::Choice(method)))
            .chain(chosen)
            .chain(numbers)
            .chain(own)
            .chain(fractions)
            .collect()
    }

    /// The automatic scale of Lensfun database's Scale, from the operation's
    /// ([`lensfun::apply`]).
    fn apply(
        &self,
        compute: &str,
        _readings: &[(&str, &ReadoutValue)],
        computed: &[(&str, f32)],
        values: &Controls,
        _image: &ImageContext,
    ) -> Option<Controls> {
        lensfun::apply(compute, computed, values)
    }

    /// The values Focal length, Aperture and Distance offer, darktable's for the lens found
    /// (`lists`).
    fn field_list(&self, control: &str, read: &[(&str, Option<f32>)]) -> Vec<f32> {
        lists::field_list(control, read)
    }

    /// Its operation runs only while its binding sets it, which it does unless the method
    /// cannot apply to the photo (`bind`).
    fn planned_while_on(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests;
