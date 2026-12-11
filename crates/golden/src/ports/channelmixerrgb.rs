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

//! darktable's `channelmixerrgb` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Context, Result, bail, ensure};
use apertrust_color::{Adaptation, Illuminant, WorkingProfile};
use apertrust_operations::channelmixerrgb;
use apertrust_operations::temperature::Temperature;
use apertrust_plugin::darktable::DarktableParams;
use apertrust_plugin::{AppliedWhiteBalance, ImageContext, Operation, ParamValues};

use super::{KernelInputs, words};
use crate::cases::Case;
use crate::xmp::module_params;

/// darktable `dt_iop_channelmixer_rgb_params_t`, version 3, which the reference
/// release's sidecars hold, or 4, darktable's master's: 160 bytes, the arrays `red`,
/// `green`, `blue`, `saturation`, `lightness` and `grey` of four f32 each (the fourth
/// unused), then the six normalisations (gboolean), `illuminant`, `illum_fluo`,
/// `illum_led` and `adaptation` (enums), `x`, `y`, `temperature` and `gamut` (f32),
/// `clip` (gboolean) and `version` (enum); version 4 adds `checker_box_set` (gboolean)
/// and `checker_box` (eight f32), 196 bytes. Version 3 is read as master's
/// `legacy_params` migrates it, with no colour checker's frame. Versions 1 and 2 would
/// need `legacy_params`' migration, which no case needs (the spec's Parameter versions).
/// Public for the Colour calibration tool's darktable match
/// (`crates/tools/tests/colour_calibration.rs`).
pub fn channelmixerrgb_settings(xmp: &str) -> Result<channelmixerrgb::Settings> {
    let params = module_params(xmp, "channelmixerrgb")?;
    let expected = match params.version {
        3 => V3_SIZE,
        4 => V4_SIZE,
        version => bail!("channelmixerrgb params version {version} is not supported"),
    };
    ensure!(
        params.bytes.len() == expected,
        "channelmixerrgb v{} params are {} bytes, expected {expected}",
        params.version,
        params.bytes.len()
    );
    let word = words(&params.bytes);
    let f = |i: usize| f32::from_le_bytes(word[i]);
    let int = |i: usize| i32::from_le_bytes(word[i]);
    let flag = |i: usize| match int(i) {
        0 => Ok(false),
        1 => Ok(true),
        v => bail!("channelmixerrgb boolean field {i} is {v}"),
    };
    let array = |at: usize| [f(at), f(at + 1), f(at + 2)];
    Ok(channelmixerrgb::Settings {
        red: array(0),
        green: array(4),
        blue: array(8),
        saturation: array(12),
        lightness: array(16),
        grey: array(20),
        normalize_r: flag(24)?,
        normalize_g: flag(25)?,
        normalize_b: flag(26)?,
        normalize_sat: flag(27)?,
        normalize_light: flag(28)?,
        normalize_grey: flag(29)?,
        illuminant: Illuminant::from_darktable(int(30))
            .with_context(|| format!("unknown channelmixerrgb illuminant {}", int(30)))?,
        illum_fluo: u32::try_from(int(31))?,
        illum_led: u32::try_from(int(32))?,
        adaptation: Adaptation::from_darktable(int(33))
            .with_context(|| format!("unknown channelmixerrgb adaptation {}", int(33)))?,
        x: f(34),
        y: f(35),
        temperature: f(36),
        gamut: f(37),
        clip: flag(38)?,
        version: channelmixerrgb::Version::from_darktable(int(39))
            .with_context(|| format!("unknown channelmixerrgb version {}", int(39)))?,
        checker_box_set: params.version == 4 && flag(40)?,
        checker_box: std::array::from_fn(|i| if params.version == 4 { f(41 + i) } else { 0.0 }),
    })
}

/// The sizes of version 3's and version 4's params.
const V3_SIZE: usize = 160;
const V4_SIZE: usize = 196;

/// darktable `dt_iop_channelmixer_rgb_params_t` version 3 for these settings, the inverse
/// of `channelmixerrgb_settings`: 40 four-byte fields in the struct's order, each array's
/// unused fourth element 0. The colour checker's frame, version 4's, is left out, and
/// From White balance, which the reference release lacks, is refused: the caller writes
/// its light ([`for_the_release`]).
pub fn channel_mixer_params_v3(settings: &channelmixerrgb::Settings) -> Result<Vec<u8>> {
    ensure!(
        settings.illuminant != Illuminant::FromWhiteBalance,
        "darktable {} has no illuminant from White balance",
        crate::darktable::Reference::Release.version()
    );
    Ok(v3_words(settings).concat())
}

/// darktable `dt_iop_channelmixer_rgb_params_t` version 4, darktable's master's: version
/// 3's fields, then `checker_box_set` and `checker_box`, 49 four-byte fields.
pub fn channel_mixer_params_v4(settings: &channelmixerrgb::Settings) -> Vec<u8> {
    let mut words = v3_words(settings);
    words.push(i32::from(settings.checker_box_set).to_le_bytes());
    words.extend(settings.checker_box.map(f32::to_le_bytes));
    words.concat()
}

/// Version 3's 40 fields, of any illuminant.
fn v3_words(settings: &channelmixerrgb::Settings) -> Vec<[u8; 4]> {
    // Every field named, so a new one cannot be left out.
    let channelmixerrgb::Settings {
        red,
        green,
        blue,
        saturation,
        lightness,
        grey,
        normalize_r,
        normalize_g,
        normalize_b,
        normalize_sat,
        normalize_light,
        normalize_grey,
        illuminant,
        illum_fluo,
        illum_led,
        adaptation,
        x,
        y,
        temperature,
        gamut,
        clip,
        version,
        checker_box_set: _,
        checker_box: _,
    } = *settings;
    let version = channelmixerrgb::Version::ALL
        .iter()
        .position(|&v| v == version)
        .expect("every version is in ALL") as i32;
    let mut words: Vec<[u8; 4]> = Vec::with_capacity(40);
    for array in [red, green, blue, saturation, lightness, grey] {
        words.extend(array.into_iter().chain([0.0]).map(f32::to_le_bytes));
    }
    let flags = [
        normalize_r,
        normalize_g,
        normalize_b,
        normalize_sat,
        normalize_light,
        normalize_grey,
    ];
    words.extend(flags.map(|flag| i32::from(flag).to_le_bytes()));
    words.extend(
        [
            illuminant.to_darktable(),
            illum_fluo as i32,
            illum_led as i32,
            adaptation.to_darktable(),
        ]
        .map(i32::to_le_bytes),
    );
    words.extend([x, y, temperature, gamut].map(f32::to_le_bytes));
    words.extend([i32::from(clip), version].map(i32::to_le_bytes));
    words
}

/// What the reference release renders as `settings` with `camera`: From White balance,
/// which it lacks, as a custom light at White balance's coordinates under CAT16, which
/// master forces for it; any other illuminant as it is.
pub fn for_the_release(
    settings: &channelmixerrgb::Settings,
    camera: Option<&channelmixerrgb::CameraWhite>,
) -> channelmixerrgb::Settings {
    if settings.illuminant != Illuminant::FromWhiteBalance {
        return *settings;
    }
    let [x, y] = channelmixerrgb::illuminant_xy(settings, camera);
    channelmixerrgb::Settings {
        illuminant: Illuminant::Custom,
        adaptation: Adaptation::Cat16,
        x,
        y,
        ..*settings
    }
}

/// What the camera's illuminant and White balance's light need, as `prepare` gets them
/// from the image context: rawler's decode of the case's raw, and what the case's
/// temperature entry applies ([`applied_white_balance`]).
fn channelmixerrgb_camera(case: &Case) -> Result<channelmixerrgb::CameraWhite> {
    let path = crate::render::images_dir()?.join(case.image);
    let raw = apertrust_raw::decode_file(&path)
        .with_context(|| format!("decoding {}", path.display()))?;
    let mut image = apertrust_engine::raw::image_context(&raw);
    image.applied_white_balance = applied_white_balance(case.xmp, &image)?;
    channelmixerrgb::camera_white(&image).with_context(|| {
        format!(
            "rawler has no matrix or as-shot white balance for {}",
            case.image
        )
    })
}

/// What Apertrust's temperature applies to `image` with the parameters of the sidecar's
/// temperature entry, darktable's `pipe->wb`, read through the operation's decoder of
/// darktable's parameters (decision 51): any version darktable stores, migrated as
/// darktable's master's `legacy_params` migrates it.
pub fn applied_white_balance(xmp: &str, image: &ImageContext) -> Result<AppliedWhiteBalance> {
    Temperature
        .applied_white_balance(&temperature_values(xmp)?, image)
        .context("temperature applies nothing to the case's image")
}

/// The schema's values of the sidecar's temperature, read through the operation's
/// decoder.
fn temperature_values(xmp: &str) -> Result<ParamValues> {
    let params = module_params(xmp, "temperature")?;
    Ok(Temperature.darktable_params(&DarktableParams {
        version: params.version,
        bytes: params.bytes,
    })?)
}

pub(super) fn channelmixerrgb_prepare(case: &Case) -> Result<channelmixerrgb::Prepared> {
    let settings = channelmixerrgb_settings(case.xmp)?;
    let camera = if matches!(
        settings.illuminant,
        Illuminant::Camera | Illuminant::FromWhiteBalance
    ) {
        let camera = channelmixerrgb_camera(case)?;
        let found = match settings.illuminant {
            Illuminant::Camera => camera.illuminant_xy(),
            _ => camera.white_balance_xy(),
        };
        ensure!(
            found.is_some(),
            "no light from the camera for {}",
            case.image
        );
        Some(camera)
    } else {
        None
    };
    // The references are rendered in darktable's default working space.
    Ok(channelmixerrgb::prepare(
        &settings,
        &WorkingProfile::linear_rec2020(),
        camera.as_ref(),
    )?)
}

pub(super) fn channelmixerrgb_inputs(prepared: &channelmixerrgb::Prepared) -> KernelInputs {
    KernelInputs {
        params: prepared.params(),
        tables: Vec::new(),
    }
}

/// The illuminant's x and y on every case but the bypass, where no adaptation runs and
/// the illuminant reaches nothing: both derivatives are 0, which the check would
/// compare with finite differences of 0.
pub(super) fn channelmixerrgb_gradient(case: &Case) -> &'static [&'static str] {
    match case.name {
        "channelmixerrgb-bypass" => &[],
        _ => &["x", "y"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases;
    use crate::ports::{gradient_parameters, kernel_inputs, perturbed_inputs};

    #[test]
    fn channelmixerrgb_test_0085_reads_as_darktable_stores_it() {
        let case = cases::find("channelmixerrgb").unwrap();
        // Two entries of one instance; the second is active.
        assert_eq!(
            crate::xmp::all_params(case.xmp, "channelmixerrgb")
                .unwrap()
                .len(),
            2
        );
        let s = channelmixerrgb_settings(case.xmp).unwrap();
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|c| (a[c] - b[c]).abs() < 1e-6);
        assert!(near(s.red, [-0.969, 0.476, 0.0]), "{:?}", s.red);
        assert!(near(s.green, [0.0, -0.479, 0.0]) && near(s.blue, [0.0, 0.0, 1.0]));
        assert!(near(s.saturation, [0.215, -0.953, -0.544]));
        assert!(near(s.lightness, [0.184, -0.305, 0.138]));
        assert_eq!(s.grey, [0.0; 3]);
        assert!(s.normalize_r && s.normalize_g && s.normalize_b);
        assert!(!s.normalize_sat && !s.normalize_light && !s.normalize_grey);
        assert_eq!(
            (s.illuminant, s.adaptation, s.version),
            (
                Illuminant::Custom,
                Adaptation::Cat16,
                channelmixerrgb::Version::V3
            )
        );
        assert!((s.x - 0.3098125).abs() < 1e-6 && (s.y - 0.3276207).abs() < 1e-6);
        assert_eq!((s.gamut, s.clip), (1.0, true));
    }

    #[test]
    fn every_channelmixerrgb_case_has_kernel_inputs_and_its_gradient() {
        let mut adaptations = Vec::new();
        for case in cases::CASES
            .iter()
            .filter(|case| case.operation == "channelmixerrgb")
        {
            let settings = channelmixerrgb_settings(case.xmp).unwrap();
            adaptations.push(settings.adaptation);
            // The camera's and White balance's lights need the raw, which `--ignored`
            // tests read.
            if matches!(
                settings.illuminant,
                Illuminant::Camera | Illuminant::FromWhiteBalance
            ) {
                continue;
            }
            let inputs = kernel_inputs(case).unwrap().unwrap();
            assert_eq!(
                inputs.params.len(),
                channelmixerrgb::PARAMS_SIZE,
                "{}",
                case.name
            );
            let names = gradient_parameters(case);
            let expected: &[&str] = if settings.adaptation == Adaptation::Rgb {
                &[]
            } else {
                &["x", "y"]
            };
            assert_eq!(names, expected, "{}", case.name);
            for index in 0..names.len() {
                let moved = perturbed_inputs(case, index, 1e-3).unwrap();
                assert_ne!(moved, inputs, "{} slot {index}", case.name);
            }
        }
        // Every adaptation has a case.
        for adaptation in Adaptation::ALL {
            assert!(adaptations.contains(&adaptation), "{adaptation:?}");
        }
    }

    #[test]
    fn channelmixerrgb_params_round_trip() {
        // Every case's settings, then each field a value of its own, so a field written
        // in another's place shows.
        let mut all: Vec<_> = cases::CASES
            .iter()
            .filter(|case| case.operation == "channelmixerrgb")
            .map(|case| channelmixerrgb_settings(case.xmp).unwrap())
            .collect();
        let at = |i: usize| [0, 1, 2].map(|c| (3 * i + c) as f32 / 64.0);
        all.push(channelmixerrgb::Settings {
            red: at(0),
            green: at(1),
            blue: at(2),
            saturation: at(3),
            lightness: at(4),
            grey: at(5),
            normalize_r: true,
            normalize_g: false,
            normalize_b: true,
            normalize_sat: false,
            normalize_light: true,
            normalize_grey: false,
            illuminant: Illuminant::Led,
            illum_fluo: 7,
            illum_led: 3,
            adaptation: Adaptation::Xyz,
            x: 0.31,
            y: 0.32,
            temperature: 4321.0,
            gamut: 2.5,
            clip: false,
            version: channelmixerrgb::Version::V2,
            checker_box_set: true,
            checker_box: std::array::from_fn(|i| i as f32 / 8.0),
        });
        let case = cases::find("channelmixerrgb").unwrap();
        for settings in all {
            let bytes = channel_mixer_params_v4(&settings);
            assert_eq!(bytes.len(), V4_SIZE);
            let xmp =
                crate::xmp::set_params_and_version(case.xmp, "channelmixerrgb", 4, &bytes).unwrap();
            assert_eq!(channelmixerrgb_settings(&xmp).unwrap(), settings);
            // Version 3 has no colour checker's frame, nor From White balance.
            let Ok(bytes) = channel_mixer_params_v3(&settings) else {
                assert_eq!(settings.illuminant, Illuminant::FromWhiteBalance);
                continue;
            };
            assert_eq!(bytes.len(), V3_SIZE);
            let xmp =
                crate::xmp::set_params_and_version(case.xmp, "channelmixerrgb", 3, &bytes).unwrap();
            let without_frame = channelmixerrgb::Settings {
                checker_box_set: false,
                checker_box: [0.0; 8],
                ..settings
            };
            assert_eq!(channelmixerrgb_settings(&xmp).unwrap(), without_frame);
        }
    }

    #[test]
    fn from_white_balance_reaches_the_release_as_its_light() {
        let settings = channelmixerrgb::Settings {
            illuminant: Illuminant::FromWhiteBalance,
            adaptation: Adaptation::Xyz,
            ..channelmixerrgb::Settings::DEFAULT
        };
        let release = for_the_release(&settings, None);
        assert_eq!(
            (release.illuminant, release.adaptation),
            (Illuminant::Custom, Adaptation::Cat16)
        );
        assert_eq!([release.x, release.y], apertrust_color::illuminants::D50_XY);
        let daylight = channelmixerrgb::Settings::DEFAULT;
        assert_eq!(for_the_release(&daylight, None), daylight);
    }

    /// The temperature each From White balance case renders, read through the decoder: its
    /// red, green and blue, its mode and its late correction.
    #[test]
    fn every_from_white_balance_case_reads_its_temperature_as_it_renders() {
        use apertrust_operations::temperature::{AS_SHOT, PRESETS};
        let user = PRESETS.iter().position(|&id| id == "user").unwrap() as u32;
        for (name, rgb, preset, late) in [
            // Version 4's "as shot to reference", the defaults' coefficients.
            ("channelmixerrgb-from-wb", None, AS_SHOT, true),
            (
                "channelmixerrgb-from-wb-moved",
                Some([2.3, 1.0, 1.25]),
                user,
                true,
            ),
            ("channelmixerrgb-from-wb-unprepared", None, AS_SHOT, false),
        ] {
            let case = cases::find(name).unwrap();
            let values = temperature_values(case.xmp).unwrap();
            assert_eq!(values.choice("preset"), preset, "{name}");
            assert_eq!(values.flag("late_correction"), late, "{name}");
            if let Some(rgb) = rgb {
                let stored = ["red", "green", "blue"].map(|c| values.float(c));
                assert_eq!(stored, rgb, "{name}");
            }
        }
    }

    /// Every case's sidecar with a temperature entry holds a version the decoder reads,
    /// whatever the operation under test.
    #[test]
    fn every_case_s_temperature_decodes() {
        let mut decoded = 0;
        for case in cases::CASES {
            if module_params(case.xmp, "temperature").is_err() {
                continue;
            }
            temperature_values(case.xmp).unwrap_or_else(|error| panic!("{}: {error}", case.name));
            decoded += 1;
        }
        assert!(decoded > 0);
    }

    #[test]
    #[ignore = "needs the darktable integration-test images (APERTRUST_TEST_IMAGES)"]
    fn the_camera_case_finds_darktables_illuminant() {
        // From rawler's decode of mire1-xtrans.raf, the chromaticity darktable's
        // defaults stored for it in test 0165.
        let case = cases::find("channelmixerrgb-camera").unwrap();
        let prepared = channelmixerrgb_prepare(case).unwrap();
        assert!(
            (prepared.x - 0.3892037).abs() < 2e-7 && (prepared.y - 0.41662326).abs() < 2e-7,
            "{} {}",
            prepared.x,
            prepared.y
        );
        assert_eq!(prepared.adaptation, apertrust_color::Adaptation::Cat16);
    }
}
