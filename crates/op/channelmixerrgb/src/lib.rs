// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2010-2026  darktable developers (ported from src/iop/channelmixerrgb.c)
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

//! Color calibration, ported from darktable's master at the commit decision 27 names
//! (`src/iop/channelmixerrgb.c`): chromatic adaptation from the illuminant to the
//! pipeline's D50 in every adaptation darktable offers, from every illuminant it offers,
//! White balance's light among them, then the mixer, gamut compression, colourfulness,
//! brightness and grey output, with params version 3's colourfulness. Colour calibration
//! drives it, owning every parameter (decision 27). See `docs/ports/channelmixerrgb.md`.
//!
//! It is in `OPERATIONS` with `default_enabled` on: every colour raw runs it, adapting the
//! light White balance's coefficients neutralise to D50, from what White balance applied
//! (`ImageContext::applied_white_balance`), as darktable's scene-referred default does
//! (decision 27).

mod darktable;
mod setup;

use apertrust_color::{Adaptation, Illuminant, WorkingProfile, daylight_multipliers};
use apertrust_plugin::darktable::{DarktableParams, DarktableParamsError};
use apertrust_plugin::{
    CatSource, Domain, Format, ImageContext, ImageDesc, Kernel, Kind, Manifest, NotPorted,
    Operation, Param, ParamValues, PrepareError, Provenance, Schema, Slot, Stage,
};
pub use setup::*;

/// Generated from `slang/channelmixerrgb.slang`.
pub const KERNEL: Kernel = Kernel {
    name: "channelmixerrgb",
    wgsl: include_str!("../generated/channelmixerrgb.wgsl"),
    derivatives: true,
};

pub struct ChannelMixerRgb;

static MANIFEST: Manifest = Manifest {
    id: "channelmixerrgb",
    version: 1,
    // darktable's v5.0 order: immediately after input colour (28), first of the
    // operations that share 28.5, before color balance rgb (41.5) and the tone mappers
    // (decision 22).
    slot: Slot {
        stage: Stage::WorkingSpace,
        order: 28.5,
    },
    second_slot: None,
    domain: Domain::Scene,
    // White balance works on layers (decision 2).
    layers: true,
    differentiable: true,
    radius: 0,
    // On every photo, from darktable's defaults for it (decision 27).
    default_enabled: true,
    photo_mode_views: &[],
    views: &[],
    readouts: &[],
    // Ported from darktable's master at 19b8bd7bcd, which 5.8.0 holds, and followed to
    // 5.8.0's tag: channelmixerrgb.c's maths unchanged, its helper headers changed only in
    // rounding (decision 27).
    provenance: Some(Provenance {
        darktable_module: "channelmixerrgb",
        release: "5.8.0",
        commit: "f3d053079a",
        sources: &[
            "src/iop/channelmixerrgb.c",
            "src/common/chromatic_adaptation.h",
            "src/common/illuminants.h",
            "src/common/colorspaces_inline_conversions.h",
            "src/common/math.h",
            "data/kernels/channelmixer.cl",
        ],
    }),
    notes: &[],
};

/// darktable's `COLOR_MIN` to `COLOR_MAX` for the mixer, and the range of colourfulness,
/// brightness and grey.
const fn coefficient(name: &'static str, default: f32) -> Param {
    Param::float(name, default, -2.0, 2.0)
}

const fn choice(name: &'static str, default: u32, choices: &'static [&'static str]) -> Param {
    Param {
        name,
        kind: Kind::Choice { default, choices },
    }
}

/// darktable's illuminants, by their values (`dt_illuminant_t`), `from_wb` its "from the
/// white balance module": `detect_surfaces` and `detect_edges`, compiled out in
/// darktable, are not ported.
const ILLUMINANTS: &[&str] = &[
    "pipe",
    "a",
    "d",
    "e",
    "f",
    "led",
    "bb",
    "custom",
    "detect_surfaces",
    "detect_edges",
    "camera",
    "from_wb",
];

/// darktable `dt_iop_channelmixer_rgb_params_t` version 4, by its field names, arrays
/// with an `_<index>` suffix, with its ranges and the defaults before it looks at the
/// image ([`Settings::DEFAULT`]). The colour checker's frame, `checker_box`, is a
/// fraction of the image's width or height, −1 to 2: darktable stores it unclamped, a
/// corner dragged into darkroom's border below 0 or above 1, and the range holds a
/// corner a whole width or height beyond either edge. The illuminant's x runs from −0.1
/// to 1.2 and its y from 0.0001 to 2, which darktable leaves unbounded: they hold every
/// light darktable's hue and chroma reach, chroma to 300 % giving x −0.050 to 1.096 and
/// y 0.112 to 1.879 (decision 27); `prepare` keeps x + y below 1.
static SCHEMA: Schema = Schema {
    // 2: darktable's version 4, From White balance and the colour checker's frame
    // (decision 27).
    version: 2,
    params: &[
        coefficient("red_0", 1.0),
        coefficient("red_1", 0.0),
        coefficient("red_2", 0.0),
        coefficient("green_0", 0.0),
        coefficient("green_1", 1.0),
        coefficient("green_2", 0.0),
        coefficient("blue_0", 0.0),
        coefficient("blue_1", 0.0),
        coefficient("blue_2", 1.0),
        coefficient("saturation_0", 0.0),
        coefficient("saturation_1", 0.0),
        coefficient("saturation_2", 0.0),
        coefficient("lightness_0", 0.0),
        coefficient("lightness_1", 0.0),
        coefficient("lightness_2", 0.0),
        coefficient("grey_0", 0.0),
        coefficient("grey_1", 0.0),
        coefficient("grey_2", 0.0),
        Param::flag("normalize_R", false),
        Param::flag("normalize_G", false),
        Param::flag("normalize_B", false),
        Param::flag("normalize_sat", false),
        Param::flag("normalize_light", false),
        Param::flag("normalize_grey", false),
        choice("illuminant", 2, ILLUMINANTS),
        choice(
            "illum_fluo",
            2,
            &[
                "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12",
            ],
        ),
        choice(
            "illum_led",
            4,
            &["b1", "b2", "b3", "b4", "b5", "bh1", "rgb1", "v1", "v2"],
        ),
        choice(
            "adaptation",
            1,
            &["linear_bradford", "cat16", "full_bradford", "xyz", "rgb"],
        ),
        Param::float("x", 0.333, -0.1, 1.2),
        Param::float("y", 0.333, 0.0001, 2.0),
        Param::float("temperature", 5003.0, 1667.0, 25000.0),
        Param::float("gamut", 1.0, 0.0, 12.0),
        Param::flag("clip", true),
        choice("version", 2, &["v1", "v2", "v3"]),
        Param::flag("checker_box_set", false),
        checker_corner("checker_box_0"),
        checker_corner("checker_box_1"),
        checker_corner("checker_box_2"),
        checker_corner("checker_box_3"),
        checker_corner("checker_box_4"),
        checker_corner("checker_box_5"),
        checker_corner("checker_box_6"),
        checker_corner("checker_box_7"),
    ],
};

/// One coordinate of the colour checker's frame, unclamped as darktable stores it.
const fn checker_corner(name: &'static str) -> Param {
    Param::float(name, 0.0, -1.0, 2.0)
}

/// The settings from resolved parameter values.
pub fn settings(params: &ParamValues) -> Settings {
    let array = |name: &str| [0, 1, 2].map(|i| params.float(&format!("{name}_{i}")));
    Settings {
        red: array("red"),
        green: array("green"),
        blue: array("blue"),
        saturation: array("saturation"),
        lightness: array("lightness"),
        grey: array("grey"),
        normalize_r: params.flag("normalize_R"),
        normalize_g: params.flag("normalize_G"),
        normalize_b: params.flag("normalize_B"),
        normalize_sat: params.flag("normalize_sat"),
        normalize_light: params.flag("normalize_light"),
        normalize_grey: params.flag("normalize_grey"),
        illuminant: Illuminant::from_darktable(params.choice("illuminant") as i32)
            .expect("the schema's illuminants are darktable's"),
        illum_fluo: params.choice("illum_fluo"),
        illum_led: params.choice("illum_led"),
        adaptation: Adaptation::from_darktable(params.choice("adaptation") as i32)
            .expect("the schema's adaptations are darktable's"),
        x: params.float("x"),
        y: params.float("y"),
        temperature: params.float("temperature"),
        gamut: params.float("gamut"),
        clip: params.flag("clip"),
        version: Version::from_darktable(params.choice("version") as i32)
            .expect("the schema's versions are darktable's"),
        checker_box_set: params.flag("checker_box_set"),
        checker_box: std::array::from_fn(|i| params.float(&format!("checker_box_{i}"))),
    }
}

/// Parameter values for these settings, the inverse of [`settings`]: as darktable's
/// version 4 holds them, written as the darktable decoder writes a stored blob.
pub fn values(settings: &Settings) -> ParamValues {
    darktable::Version4::of(settings).values()
}

/// What the camera's illuminant and White balance's light need from the image: its
/// matrix and as-shot multipliers, and what White balance applied
/// ([`ImageContext::applied_white_balance`], darktable's `pipe->wb`), with the camera's
/// D65 coefficients from the matrix, which darktable's `pipe->wb` holds whether White
/// balance ran or not and the image context only where it ran. `None` on an image that
/// is no colour raw, as darktable's `dt_image_is_matrix_correction_supported` is false
/// there, or with no matrix or as-shot multipliers.
pub fn camera_white(image: &ImageContext) -> Option<CameraWhite> {
    let camera = image.camera.as_ref()?;
    camera.cfa.as_ref()?;
    let xyz_to_camera = camera.xyz_to_camera?;
    let as_shot = camera.white_balance.as_deref()?;
    Some(CameraWhite {
        xyz_to_camera,
        as_shot: [*as_shot.first()?, *as_shot.get(1)?, *as_shot.get(2)?],
        applied: apertrust_plugin::AppliedWhiteBalance {
            d65: daylight_multipliers(&xyz_to_camera),
            ..image.applied_white_balance
        },
    })
}

/// Where `settings` take the light they adapt from ([`Operation::cat_source`]):
/// darktable's `_cat_proxy_source` over `_applies_cat` (`channelmixerrgb.c:2161-2174`,
/// `:4825-4834` at the commit decision 27 names), As shot and From White balance forcing
/// CAT16 whatever the adaptation.
pub fn cat_source(settings: &Settings) -> CatSource {
    let forced = matches!(
        settings.illuminant,
        Illuminant::Camera | Illuminant::FromWhiteBalance
    );
    let adapts = settings.illuminant != Illuminant::Pipe
        && (settings.adaptation != Adaptation::Rgb || forced);
    match settings.illuminant {
        _ if !adapts => CatSource::None,
        Illuminant::FromWhiteBalance => CatSource::FromWhiteBalance,
        _ => CatSource::OwnLight,
    }
}

impl Operation for ChannelMixerRgb {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &SCHEMA
    }

    fn kernel(&self) -> &'static Kernel {
        &KERNEL
    }

    /// darktable's `reload_defaults` ([`image_defaults`]): on a colour raw, From White
    /// balance under CAT16, the as-shot light stored in x and y.
    fn defaults(&self, image: &ImageContext) -> ParamValues {
        let camera = camera_white(image);
        let kind = match &image.camera {
            None => DefaultsFor::NotRaw,
            Some(raw) if raw.cfa.is_none() => DefaultsFor::MonochromeRaw,
            Some(_) => DefaultsFor::ColourRaw(camera.as_ref()),
        };
        let mut defaults = SCHEMA.defaults();
        for (name, value) in values(&image_defaults(kind)).iter() {
            defaults.set(name, value.clone());
        }
        defaults
    }

    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<apertrust_plugin::Prepared, PrepareError> {
        if input.format != Format::Rgba {
            return Err(NotPorted {
                operation: "channelmixerrgb",
                what: "images other than RGB",
            }
            .into());
        }
        let camera = camera_white(image);
        // Apertrust's working space is fixed: linear Rec2020.
        let prepared = prepare(
            &settings(params),
            &WorkingProfile::linear_rec2020(),
            camera.as_ref(),
        )?;
        Ok(apertrust_plugin::Prepared::per_pixel(
            input,
            prepared.params(),
            Vec::new(),
        ))
    }

    /// darktable's `_cat_proxy_source` (decision 27): none where the parameters adapt
    /// nothing, darktable's `_applies_cat` false for the pipeline's own light or for no
    /// adaptation with a light that does not force CAT16; else from White balance for its
    /// light, and a light of its own for any other. Only an instance that runs is asked,
    /// as darktable asks only an enabled one.
    fn cat_source(&self, params: &ParamValues, _image: &ImageContext) -> Option<CatSource> {
        Some(cat_source(&settings(params)))
    }

    /// darktable's parameters at versions 1 to 3, the reference release's, and master's
    /// 4, migrated as master's `legacy_params` does, refusing any colourfulness but
    /// version 3's.
    fn darktable_params(
        &self,
        params: &DarktableParams,
    ) -> Result<ParamValues, DarktableParamsError> {
        darktable::params(params)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apertrust_plugin::{Camera, Pattern, Value};

    /// darktable's `_cat_proxy_source` over every light and adaptation: none for the
    /// pipeline's own light, or for no adaptation but with As shot or From White balance,
    /// which force CAT16; else From White balance's own, or a light of its own.
    #[test]
    fn the_cat_source_is_darktables() {
        for illuminant in Illuminant::ALL {
            for adaptation in [
                Adaptation::LinearBradford,
                Adaptation::Cat16,
                Adaptation::FullBradford,
                Adaptation::Xyz,
                Adaptation::Rgb,
            ] {
                let forced = matches!(
                    illuminant,
                    Illuminant::Camera | Illuminant::FromWhiteBalance
                );
                let applies =
                    !(illuminant == Illuminant::Pipe || (adaptation == Adaptation::Rgb && !forced));
                let expected = match (applies, illuminant) {
                    (false, _) => CatSource::None,
                    (true, Illuminant::FromWhiteBalance) => CatSource::FromWhiteBalance,
                    (true, _) => CatSource::OwnLight,
                };
                let settings = Settings {
                    illuminant,
                    adaptation,
                    ..Settings::DEFAULT
                };
                let params = values(&settings);
                let image = ImageContext::full(8, 8);
                assert_eq!(
                    ChannelMixerRgb.cat_source(&params, &image),
                    Some(expected),
                    "{illuminant:?} under {adaptation:?}"
                );
            }
        }
    }

    #[test]
    fn schema_defaults_are_darktables() {
        assert_eq!(settings(&SCHEMA.defaults()), Settings::DEFAULT);
    }

    #[test]
    fn settings_round_trip_through_values() {
        let moved = Settings {
            red: [0.5, 0.25, -0.25],
            grey: [0.2, 0.3, 0.5],
            normalize_g: true,
            illuminant: Illuminant::Camera,
            illum_led: 7,
            adaptation: Adaptation::FullBradford,
            x: 0.4,
            clip: false,
            version: Version::V2,
            ..Settings::DEFAULT
        };
        let values = SCHEMA.resolve(&values(&moved)).unwrap();
        assert_eq!(settings(&values), moved);
    }

    #[test]
    fn every_field_has_its_own_parameter() {
        // Move every parameter off its default, and check the settings change.
        for param in SCHEMA.params {
            let mut values = ParamValues::new();
            let moved = match param.kind {
                Kind::Float { default, min, max } => {
                    Value::Float(if default < max { max } else { min })
                }
                Kind::Int { default, min, max } => {
                    Value::Int(if default < max { max } else { min })
                }
                Kind::Choice { default, .. } => Value::Choice(if default == 0 { 1 } else { 0 }),
                Kind::Bool { default } => Value::Bool(!default),
                Kind::Text { .. } => {
                    unreachable!("{} has a kind the schema does not use", param.name)
                }
            };
            values.set(param.name, moved);
            let changed = settings(&SCHEMA.resolve(&values).unwrap());
            assert_ne!(
                changed,
                Settings::DEFAULT,
                "{} reaches no field",
                param.name
            );
        }
        let names: std::collections::HashSet<_> = SCHEMA.params.iter().map(|p| p.name).collect();
        assert_eq!(names.len(), SCHEMA.params.len(), "a name repeats");
    }

    fn raw(cfa: bool) -> ImageContext {
        let mut image = ImageContext::full(4, 4);
        image.camera = Some(Camera {
            make: String::new(),
            model: String::new(),
            alias: String::new(),
            width: 4,
            height: 4,
            cfa: cfa.then(|| Pattern {
                width: 2,
                height: 2,
                values: vec![0, 1, 1, 2],
            }),
            black: Pattern {
                width: 1,
                height: 1,
                values: vec![0.0],
            },
            white: 16383.0,
            white_balance: Some(vec![1.9139073, 1.0, 2.1887417]),
            xyz_to_camera: Some([
                [1.3426, -0.6334, -0.1177],
                [-0.4244, 1.2136, 0.2371],
                [-0.058, 0.1303, 0.598],
            ]),
            embedded_matrix: false,
            crop: [0, 0, 4, 4],
            declared: [0, 0, 4, 4],
            exposure_bias: 0.0,
            iso: 0.0,
            linear_response_limit: 1.0,
            user_crop: None,
            lens_correction: None,
            highlight_preservation: 0.0,
            baseline_exposure: 0.0,
            focal_length: 0.0,
            crop_factor: 0.0,
            exif_lens: Default::default(),
            shading_compensation: false,
            white_balance_presets: [].into(),
            orientation: 0,
        });
        image
    }

    #[test]
    fn a_raw_defaults_to_its_cameras_illuminant() {
        let defaults = settings(&ChannelMixerRgb.defaults(&raw(true)));
        assert_eq!(defaults.illuminant, Illuminant::FromWhiteBalance);
        assert_eq!(defaults.adaptation, Adaptation::Cat16);
        assert!((defaults.x - 0.3892037).abs() < 2e-7);
        let monochrome = settings(&ChannelMixerRgb.defaults(&raw(false)));
        assert_eq!(monochrome.adaptation, Adaptation::Rgb);
        let other = settings(&ChannelMixerRgb.defaults(&ImageContext::full(4, 4)));
        assert_eq!(other, Settings::DEFAULT);
        // A colour raw whose camera records no white balance: darktable's defaults for
        // its stored 0.333, 0.333.
        let mut unrecorded = raw(true);
        unrecorded.camera.as_mut().unwrap().white_balance = None;
        let unrecorded = settings(&ChannelMixerRgb.defaults(&unrecorded));
        assert_eq!(
            (unrecorded.illuminant, unrecorded.x),
            (Illuminant::Custom, 0.333)
        );
        // The defaults are within the schema.
        assert!(
            SCHEMA
                .resolve(&ChannelMixerRgb.defaults(&raw(true)))
                .is_ok()
        );
    }

    #[test]
    fn prepare_gives_one_per_pixel_pass() {
        let image = raw(true);
        let params = ChannelMixerRgb.defaults(&image);
        let prepared = ChannelMixerRgb
            .prepare(&params, &image, &ImageDesc::rgba(4, 4))
            .unwrap();
        assert_eq!(prepared.passes.len(), 1);
        assert_eq!(prepared.passes[0].params.len(), PARAMS_SIZE);
        assert_eq!(prepared.output, ImageDesc::rgba(4, 4));
        let mosaic = ImageDesc::new(4, 4, Format::Mosaic);
        assert!(ChannelMixerRgb.prepare(&params, &image, &mosaic).is_err());
    }

    #[test]
    fn the_lights_read_what_white_balance_applied() {
        // White balance's defaults, As shot with the late correction: as shot in camera
        // and From White balance both the as-shot light.
        let mut image = raw(true);
        let as_shot = [1.9139073, 1.0, 2.1887417];
        let xyz_to_camera = image.camera.as_ref().unwrap().xyz_to_camera.unwrap();
        image.applied_white_balance = apertrust_plugin::AppliedWhiteBalance {
            coefficients: as_shot,
            d65: daylight_multipliers(&xyz_to_camera),
            late_correction: true,
            camera_reference: false,
            ran: true,
        };
        let x_of = |image: &ImageContext, illuminant: u32| {
            let mut params = SCHEMA.defaults();
            params.set("illuminant", Value::Choice(illuminant));
            let prepared = ChannelMixerRgb
                .prepare(&params, image, &ImageDesc::rgba(4, 4))
                .unwrap();
            f32::from_le_bytes(prepared.passes[0].params[352..356].try_into().unwrap())
        };
        const CAMERA: u32 = 10;
        const FROM_WB: u32 = 11;
        assert!((x_of(&image, CAMERA) - 0.3892037).abs() < 2e-7);
        assert!((x_of(&image, FROM_WB) - 0.3892037).abs() < 2e-7);
        // White balance moved: From White balance follows it, as shot in camera stays.
        image.applied_white_balance.coefficients = [2.2, 1.0, 1.8];
        assert!((x_of(&image, CAMERA) - 0.3892037).abs() < 2e-7);
        let moved = x_of(&image, FROM_WB);
        assert!((moved - 0.3892037).abs() > 1e-3, "{moved}");
        // The image context's D65 coefficients are 1 where White balance did not run;
        // the camera's are taken from its matrix, as darktable's pipe->wb holds them.
        image.applied_white_balance = apertrust_plugin::AppliedWhiteBalance::NEUTRAL;
        let camera = camera_white(&image).unwrap();
        assert_eq!(camera.applied.d65, daylight_multipliers(&xyz_to_camera));
    }
}
