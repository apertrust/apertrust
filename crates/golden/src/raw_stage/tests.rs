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

use apertrust_raw::{BlackLevel, Camera, Orientation, Rect};

use crate::xmp::{is_enabled, module_params};

use super::*;

/// A sensor with these photosites and nothing else of note.
fn test_raw(width: u32, height: u32, values: Vec<u16>) -> RawImage {
    RawImage {
        format: "DNG",
        camera: Camera {
            make: "Test".into(),
            model: "Sensor".into(),
            alias: "Sensor".into(),
        },
        width,
        height,
        components: 1,
        pixels: Pixels::U16(values),
        active_area: Rect {
            x: 0,
            y: 0,
            width,
            height,
        },
        default_crop: None,
        masked_areas: Vec::new(),
        cfa: None,
        black_level: BlackLevel {
            width: 1,
            height: 1,
            values: vec![0.0],
        },
        white_levels: vec![u32::from(u16::MAX)],
        white_balance: None,
        color_matrices: Vec::new(),
        dng_color: None,
        linear_response_limit: None,
        user_crop: None,
        orientation: Orientation::Normal,
        exposure_bias: None,
        iso: None,
        lens_correction: None,
        highlight_preservation: 0.0,
        baseline_exposure: 0.0,
        focal_length: 0.0,
        crop_factor: 0.0,
        exif_lens: Default::default(),
        shading_compensation: false,
        white_balance_presets: &[],
    }
}

fn image(width: usize, height: usize, f: impl Fn(usize, usize) -> f32) -> Image {
    let pixels = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(|(x, y)| [f(x, y), 0.0, 2.0 * f(x, y)])
        .collect();
    Image::new(width, height, pixels).unwrap()
}

#[test]
fn compare_finds_a_shifted_crop() {
    // No period: every offset gives different values.
    let pattern = |x: usize, y: usize| ((x * x * 31 + y * y * 17 + x * y * 7) % 97) as f32;
    let expected = image(40, 30, pattern);
    let shifted = image(36, 26, |x, y| pattern(x + 3, y + 2));
    let found = compare(&expected, &shifted, 4, 0.0);
    assert_eq!(found.offset, (3, 2));
    assert_eq!(found.max_abs, 0.0);
    assert_eq!(found.compared, (36, 26));
    assert_eq!(found.over, 0);
}

#[test]
fn recovers_the_crop_and_levels_of_a_passthrough() {
    // A 12×10 sensor with noise-like values; darktable's image is 8×6 from (3, 1).
    let (width, height) = (12u32, 10u32);
    let values: Vec<u16> = (0..width * height)
        .map(|i| (600 + (i * 7919 + i * i * 31) % 3000) as u16)
        .collect();
    let black = [512.0, 513.0, 509.0, 511.0];
    let white = 4000.0;
    let developed = |x: u32, y: u32| {
        let (sx, sy) = (x + 3, y + 1);
        let b = black[(((sy & 1) << 1) | (sx & 1)) as usize];
        let v = (f32::from(values[(sy * width + sx) as usize]) - b) / (white - b);
        [v, 0.0, 0.0]
    };
    let actual = Image::new(
        8,
        6,
        (0..6)
            .flat_map(|y| (0..8).map(move |x| developed(x, y)))
            .collect(),
    )
    .unwrap();
    let sensor = test_raw(width, height, values);
    let found = recover_defaults(&sensor, &actual).unwrap();
    assert_eq!(found.crop, [3, 1, 8, 6]);
    for (got, want) in found.black.iter().zip(black) {
        assert!((got - f64::from(want)).abs() < 1e-2, "{:?}", found.black);
    }
    assert!(
        found.white.iter().all(|w| (w - 4000.0).abs() < 1e-1),
        "{:?}",
        found.white
    );
}

#[test]
fn constant_sensors_have_no_valid_level_fit() {
    let sensor = test_raw(4, 4, vec![100; 16]);
    let actual = Image::new(4, 4, vec![[0.5, 0.0, 0.0]; 16]).unwrap();
    assert!(recover_defaults(&sensor, &actual).is_err());
}

#[test]
fn the_base_history_has_the_entries_the_check_rewrites() {
    // Each entry the checks patch in place, at the version its layout assumes.
    let patched = [
        ("rawprepare", 2),
        ("temperature", 4),
        ("highlights", 4),
        ("demosaic", 5),
        ("colorin", 7),
        ("channelmixerrgb", 3),
    ];
    for (operation, version) in patched {
        let entries = all_params(BASE_XMP, operation).unwrap();
        assert_eq!(entries.len(), 1, "{operation}");
        assert_eq!(entries[0].version, version, "{operation}");
    }
    // And the ones the whole pipeline keeps, replaces whole or switches off.
    for operation in ["exposure", "agx", "colorout", "gamma", "flip"] {
        assert!(operations(BASE_XMP).contains(&operation), "{operation}");
    }
}

/// A raw stage with every field set away from the passthrough's.
fn stage() -> RawStage {
    RawStage {
        demosaic: Some(2),
        temperature_preset: 3,
        colorin: Some(STANDARD_MATRIX),
        highlights: Some((4, 0.987)),
        ..RawStage::passthrough(
            Some(rawprepare_params([8, 4, 2, 6], [510, 511, 512, 513], 16000)),
            Some([2.0, 1.0, 1.5]),
            false,
        )
    }
}

fn word(bytes: &[u8], at: usize) -> [u8; 4] {
    bytes[at..at + 4].try_into().unwrap()
}

#[test]
fn history_keeps_what_also_names_on() {
    let without = history(&stage(), &[]).unwrap();
    let with = history(&stage(), &["flip"]).unwrap();
    assert!(!is_enabled(&without, "flip").unwrap());
    assert!(is_enabled(&with, "flip").unwrap());
    for xmp in [&without, &with] {
        for operation in KEEP.iter().chain(&["highlights"]) {
            assert!(is_enabled(xmp, operation).unwrap(), "{operation}");
        }
        for operation in ["exposure", "agx", "channelmixerrgb"] {
            assert!(!is_enabled(xmp, operation).unwrap(), "{operation}");
        }
    }
}

/// Color calibration's version 3 params with a custom illuminant under CAT16, as
/// Apertrust's defaults, From White balance, reach the reference release.
fn channel_mixer() -> Vec<u8> {
    use apertrust_operations::channelmixerrgb::Settings;
    crate::ports::channel_mixer_params_v3(&Settings {
        illuminant: apertrust_color::Illuminant::Custom,
        x: 0.3892037,
        y: 0.41662326,
        temperature: 3927.1,
        ..Settings::DEFAULT
    })
    .unwrap()
}

#[test]
fn finalscale_moves_before_colorout_and_nothing_else_moves() {
    let order = |xmp: &str| -> Vec<String> {
        let list = xmp
            .split("darktable:iop_order_list=\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .unwrap();
        list.split(',').step_by(2).map(str::to_owned).collect()
    };
    let before = order(BASE_XMP);
    let after = order(&finalscale_before_colorout(BASE_XMP).unwrap());
    let at = |order: &[String], op: &str| order.iter().position(|o| o == op).unwrap();
    assert!(at(&before, "finalscale") > at(&before, "colorout"));
    assert_eq!(at(&after, "finalscale") + 1, at(&after, "colorout"));
    let without = |order: &[String]| -> Vec<String> {
        order
            .iter()
            .filter(|o| *o != "finalscale")
            .cloned()
            .collect()
    };
    assert_eq!(without(&before), without(&after));
}

#[test]
fn pipeline_xmp_writes_the_stage_and_every_operation_after_it() {
    let agx =
        crate::ports::agx_params_v7(&apertrust_operations::agx::Settings::scene_referred_default());
    let stage = stage();
    let xmp = pipeline_xmp(&stage, -1.0 / 4096.0, 0.25, None, &channel_mixer(), &agx).unwrap();

    // Exposure as darktable's version 7: manual, black, exposure, deflicker
    // defaults, and neither compensation.
    let exposure = module_params(&xmp, "exposure").unwrap();
    assert_eq!(exposure.version, 7);
    assert_eq!(exposure.bytes.len(), 28);
    assert_eq!(word(&exposure.bytes, 0), 0i32.to_le_bytes());
    assert_eq!(word(&exposure.bytes, 4), (-1.0f32 / 4096.0).to_le_bytes());
    assert_eq!(word(&exposure.bytes, 8), 0.25f32.to_le_bytes());
    assert_eq!(word(&exposure.bytes, 12), 50.0f32.to_le_bytes());
    assert_eq!(word(&exposure.bytes, 16), (-4.0f32).to_le_bytes());
    assert_eq!(word(&exposure.bytes, 20), 0i32.to_le_bytes());
    assert_eq!(word(&exposure.bytes, 24), 0i32.to_le_bytes());
    // Color calibration as given, version 3, in the base history's entry.
    let written = module_params(&xmp, "channelmixerrgb").unwrap();
    assert_eq!((written.version, &written.bytes), (3, &channel_mixer()));
    // AgX as given, version 7. `module_params` also requires each to be on.
    let written = module_params(&xmp, "agx").unwrap();
    assert_eq!((written.version, written.bytes), (7, agx));

    // Orientation at darktable's auto, as Apertrust's default.
    let flip = module_params(&xmp, "flip").unwrap();
    assert_eq!(
        (flip.version, flip.bytes),
        (2, (-1i32).to_le_bytes().to_vec())
    );
    let on = ["highlights", "exposure", "channelmixerrgb", "agx", "flip"];
    for operation in KEEP.iter().chain(&on) {
        assert!(is_enabled(&xmp, operation).unwrap(), "{operation}");
    }

    // The raw stage as `stage` sets it.
    let rawprepare = module_params(&xmp, "rawprepare").unwrap();
    assert_eq!(&rawprepare.bytes, stage.rawprepare.as_ref().unwrap());
    let temperature = module_params(&xmp, "temperature").unwrap();
    assert_eq!(temperature.bytes.len(), 20);
    assert_eq!(word(&temperature.bytes, 0), 2.0f32.to_le_bytes());
    assert_eq!(word(&temperature.bytes, 8), 1.5f32.to_le_bytes());
    assert_eq!(word(&temperature.bytes, 16), 3i32.to_le_bytes());
    let highlights = module_params(&xmp, "highlights").unwrap();
    assert_eq!(word(&highlights.bytes, 0), 4i32.to_le_bytes());
    assert_eq!(word(&highlights.bytes, 16), 0.987f32.to_le_bytes());
    let demosaic = module_params(&xmp, "demosaic").unwrap();
    assert_eq!(word(&demosaic.bytes, 12), 2u32.to_le_bytes());
    let colorin = module_params(&xmp, "colorin").unwrap();
    assert_eq!(word(&colorin.bytes, 0), STANDARD_MATRIX.to_le_bytes());
}

#[test]
fn pipeline_xmp_writes_automatic_mode_with_its_percentile_and_target() {
    let agx =
        crate::ports::agx_params_v7(&apertrust_operations::agx::Settings::scene_referred_default());
    let automatic = Automatic {
        percentile: 90.0,
        target: -2.5,
    };
    let xmp = pipeline_xmp(&stage(), 0.0, 0.7, Some(automatic), &channel_mixer(), &agx);
    let exposure = module_params(&xmp.unwrap(), "exposure").unwrap();
    assert_eq!(exposure.version, 7);
    // darktable's EXPOSURE_MODE_DEFLICKER, then the deflicker's settings.
    assert_eq!(word(&exposure.bytes, 0), 1i32.to_le_bytes());
    assert_eq!(word(&exposure.bytes, 12), 90.0f32.to_le_bytes());
    assert_eq!(word(&exposure.bytes, 16), (-2.5f32).to_le_bytes());
}

#[test]
fn pipeline_xmp_refuses_params_of_another_size() {
    let agx =
        crate::ports::agx_params_v7(&apertrust_operations::agx::Settings::scene_referred_default());
    assert!(pipeline_xmp(&stage(), 0.0, 0.0, None, &channel_mixer(), &[0; 140]).is_err());
    assert!(pipeline_xmp(&stage(), 0.0, 0.0, None, &[0; 156], &agx).is_err());
}

#[test]
fn what_cannot_be_checked_is_a_skip() {
    let kind = |error: &anyhow::Error| error.downcast_ref::<Skip>().map(|skip| skip.kind);
    let mut raw = test_raw(4, 4, vec![0; 16]);
    let error = Metadata::of(&raw).unwrap_err();
    assert_eq!(kind(&error), Some(SkipKind::NotColourMosaic), "{error:#}");
    raw.cfa = Some(apertrust_raw::Cfa {
        width: 2,
        height: 2,
        colors: vec![
            CfaColor::Cyan,
            CfaColor::Yellow,
            CfaColor::Green,
            CfaColor::Magenta,
        ],
    });
    let error = Metadata::of(&raw).unwrap_err();
    assert_eq!(kind(&error), Some(SkipKind::NotColourMosaic), "{error:#}");
    assert_eq!(format!("{error:#}"), "not a colour mosaic: CFA colour Cyan");
    // A file that is not there is an error, not a skip, named as given.
    let error = decode(Path::new("missing/raw.cr2")).unwrap_err();
    assert_eq!(kind(&error), None);
    assert_eq!(format!("{error:#}"), "no file missing/raw.cr2");
}
