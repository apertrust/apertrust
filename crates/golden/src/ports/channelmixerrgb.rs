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
use apertrust_color::WorkingProfile;
use apertrust_operations::channelmixerrgb;

use super::{KernelInputs, words};
use crate::cases::Case;
use crate::xmp::module_params;

/// darktable `dt_iop_channelmixer_rgb_params_t`, version 3, which every test sidecar
/// holds: 160 bytes, the arrays `red`, `green`, `blue`, `saturation`, `lightness` and
/// `grey` of four f32 each (the fourth unused), then the six normalisations (gboolean),
/// `illuminant`, `illum_fluo`, `illum_led` and `adaptation` (enums), `x`, `y`,
/// `temperature` and `gamut` (f32), `clip` (gboolean) and `version` (enum). Versions 1
/// and 2 would need `legacy_params`' migration, which no case needs (the spec's
/// Parameter versions). Public for the Colour calibration tool's darktable match
/// (`crates/tools/tests/colour_calibration.rs`).
pub fn channelmixerrgb_settings(xmp: &str) -> Result<channelmixerrgb::Settings> {
    use apertrust_color::{Adaptation, Illuminant};
    let params = module_params(xmp, "channelmixerrgb")?;
    ensure!(
        params.version == 3,
        "channelmixerrgb params version {} is not supported",
        params.version
    );
    ensure!(
        params.bytes.len() == 160,
        "channelmixerrgb v3 params are {} bytes, expected 160",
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
    })
}

/// darktable `dt_iop_channelmixer_rgb_params_t` version 3 for these settings, the inverse
/// of `channelmixerrgb_settings`: 40 four-byte fields in the struct's order, each array's
/// unused fourth element 0.
pub fn channel_mixer_params_v3(settings: &channelmixerrgb::Settings) -> Vec<u8> {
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
    words.concat()
}

/// What the camera's illuminant needs, from rawler's decode of the case's raw, as
/// `prepare` gets it from the image context. The case must be at the camera's reference
/// as darktable's default leaves it: temperature (params version 4) at "as shot to
/// reference" with the as-shot multipliers, which colorin's late correction turns into
/// the camera's D65 multipliers.
fn channelmixerrgb_camera(case: &Case) -> Result<channelmixerrgb::CameraWhite> {
    let path = crate::render::images_dir()?.join(case.image);
    let raw = apertrust_raw::decode_file(&path)
        .with_context(|| format!("decoding {}", path.display()))?;
    let image = apertrust_engine::raw::image_context(&raw);
    let camera = image.camera.context("the case's image is no raw")?;
    let xyz_to_camera = camera
        .xyz_to_camera
        .context("rawler has no matrix for the case's camera")?;
    let as_shot = match camera.white_balance.as_deref() {
        Some([r, g, b, ..]) => [*r, *g, *b],
        _ => bail!("rawler has no as-shot white balance for {}", case.image),
    };
    let temperature = module_params(case.xmp, "temperature")?;
    ensure!(
        temperature.version == 4 && temperature.bytes.len() == 20,
        "the camera case needs temperature params version 4"
    );
    let word = words(&temperature.bytes);
    let coefficients = [0, 1, 2].map(|c| f32::from_le_bytes(word[c]));
    ensure!(
        i32::from_le_bytes(word[4]) == 4
            && (0..3).all(|c| (coefficients[c] - as_shot[c]).abs() < 1e-5),
        "the camera case needs temperature at \"as shot to reference\" with the as-shot \
         multipliers {as_shot:?}, not {coefficients:?}"
    );
    let applied = apertrust_color::daylight_multipliers(&xyz_to_camera).map(|v| v as f32);
    Ok(channelmixerrgb::CameraWhite {
        xyz_to_camera,
        as_shot,
        applied,
    })
}

pub(super) fn channelmixerrgb_prepare(case: &Case) -> Result<channelmixerrgb::Prepared> {
    let settings = channelmixerrgb_settings(case.xmp)?;
    let camera = if settings.illuminant == apertrust_color::Illuminant::Camera {
        let camera = channelmixerrgb_camera(case)?;
        ensure!(
            camera.illuminant_xy().is_some(),
            "no camera illuminant for {}",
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
        use apertrust_color::{Adaptation, Illuminant};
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
        use apertrust_color::{Adaptation, Illuminant};
        let mut adaptations = Vec::new();
        for case in cases::CASES
            .iter()
            .filter(|case| case.operation == "channelmixerrgb")
        {
            let settings = channelmixerrgb_settings(case.xmp).unwrap();
            adaptations.push(settings.adaptation);
            // The camera's illuminant needs the raw, which `--ignored` tests read.
            if settings.illuminant == Illuminant::Camera {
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
    fn channelmixerrgb_v3_params_round_trip() {
        use apertrust_color::{Adaptation, Illuminant};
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
        });
        let case = cases::find("channelmixerrgb").unwrap();
        for settings in all {
            let bytes = channel_mixer_params_v3(&settings);
            assert_eq!(bytes.len(), 160);
            let xmp =
                crate::xmp::set_params_and_version(case.xmp, "channelmixerrgb", 3, &bytes).unwrap();
            assert_eq!(channelmixerrgb_settings(&xmp).unwrap(), settings);
        }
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
