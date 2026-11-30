// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (ported from src/iop/filmicrgb.c)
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

//! darktable's `filmicrgb` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::{Context, Result, bail, ensure};
use apertrust_operations::filmicrgb;
use apertrust_plugin::ParamValues;

use crate::cases::Case;
use crate::xmp::module_params;

/// darktable `dt_iop_filmicrgb_params_t`, every version, migrated to version 6 as its
/// `legacy_params` does (docs/ports/filmicrgb.md, Parameter versions).
pub(super) fn filmicrgb_settings(xmp: &str) -> Result<filmicrgb::Settings> {
    let params = module_params(xmp, "filmicrgb")?;
    filmicrgb_from_params(params.version, &params.bytes)
}

#[expect(
    clippy::too_many_lines,
    reason = "darktable's filmicrgb params, every version's fields in order"
)]
fn filmicrgb_from_params(version: u32, bytes: &[u8]) -> Result<filmicrgb::Settings> {
    use filmicrgb::{ColorScience, CurveType, Noise, Norm, Settings, SplineVersion};
    // Each version's size: 12 floats and an int, then 17, 18 or 18 floats and 7, 8, 10,
    // 10 or 11 four-byte fields.
    let size = match version {
        1 => 52,
        2 => 96,
        3 => 104,
        4 | 5 => 112,
        6 => 116,
        _ => bail!("filmicrgb params version {version} is not supported"),
    };
    ensure!(
        bytes.len() == size,
        "filmicrgb params version {version} has {} bytes, not {size}",
        bytes.len()
    );
    let f = |i: usize| f32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
    let n = |i: usize| i32::from_le_bytes(bytes[4 * i..4 * i + 4].try_into().unwrap());
    let norm = |i: usize| {
        u32::try_from(n(i))
            .ok()
            .and_then(Norm::from_index)
            .with_context(|| format!("preserve_color {}", n(i)))
    };
    let science = |i: usize| {
        u32::try_from(n(i))
            .ok()
            .and_then(ColorScience::from_index)
            .with_context(|| format!("colour science {}", n(i)))
    };
    let curve = |i: usize| {
        u32::try_from(n(i))
            .ok()
            .and_then(CurveType::from_index)
            .with_context(|| format!("curve {}", n(i)))
    };
    let noise = |i: usize| {
        u32::try_from(n(i))
            .ok()
            .and_then(Noise::from_index)
            .with_context(|| format!("noise distribution {}", n(i)))
    };
    let iterations = |i: usize| u32::try_from(n(i)).context("negative iterations");
    // Versions 2 to 6 share their first 17 floats, version 3 on adding the noise level.
    let reconstruction = |s: &mut Settings| {
        s.reconstruct_threshold = f(3);
        s.reconstruct_feather = f(4);
        s.reconstruct_bloom_vs_details = f(5);
        s.reconstruct_grey_vs_color = f(6);
        s.reconstruct_structure_vs_texture = f(7);
    };
    let look = |s: &mut Settings, first: usize| {
        s.security_factor = f(first);
        s.grey_point_target = f(first + 1);
        s.black_point_target = f(first + 2);
        s.white_point_target = f(first + 3);
        s.output_power = f(first + 4);
        s.latitude = f(first + 5);
        s.contrast = f(first + 6);
        s.saturation = f(first + 7);
        s.balance = f(first + 8);
    };
    let mut s = Settings {
        grey_point_source: f(0),
        black_point_source: f(1),
        white_point_source: f(2),
        ..Settings::default()
    };
    match version {
        1 => {
            look(&mut s, 3);
            s.preserve_color = norm(12)?;
            s.shadows = CurveType::Hard;
            s.highlights = CurveType::Soft;
            // Beyond any white, so a no-op for old edits.
            s.reconstruct_threshold = 6.0;
            s.reconstruct_bloom_vs_details = 100.0;
            s.reconstruct_grey_vs_color = 100.0;
            s.reconstruct_structure_vs_texture = 0.0;
            s.reconstruct_feather = 3.0;
            s.version = ColorScience::V3;
            s.auto_hardness = true;
            s.custom_grey = true;
            s.high_quality_reconstruction = 0;
            s.noise_distribution = Noise::Gaussian;
            s.noise_level = 0.0;
            s.spline_version = SplineVersion::V1;
            s.compensate_icc_black = false;
            filmicrgb_spline_v3(&mut s);
            s.enable_highlight_reconstruction = true;
        }
        2 => {
            reconstruction(&mut s);
            look(&mut s, 8);
            s.preserve_color = norm(17)?;
            s.version = science(18)?;
            s.auto_hardness = n(19) != 0;
            s.custom_grey = n(20) != 0;
            s.high_quality_reconstruction = iterations(21)?;
            s.shadows = curve(22)?;
            s.highlights = curve(23)?;
            s.noise_distribution = Noise::Gaussian;
            s.noise_level = 0.0;
            s.spline_version = SplineVersion::V1;
            s.compensate_icc_black = false;
            s.enable_highlight_reconstruction = true;
            filmicrgb_spline_v3(&mut s);
        }
        3 => {
            reconstruction(&mut s);
            look(&mut s, 8);
            s.preserve_color = norm(18)?;
            s.version = science(19)?;
            s.auto_hardness = n(20) != 0;
            s.custom_grey = n(21) != 0;
            s.high_quality_reconstruction = iterations(22)?;
            s.shadows = curve(24)?;
            s.highlights = curve(25)?;
            // darktable resets the noise rather than copying it.
            s.noise_level = 0.2;
            s.noise_distribution = Noise::Gaussian;
            s.spline_version = SplineVersion::V1;
            s.compensate_icc_black = false;
            s.enable_highlight_reconstruction = true;
            filmicrgb_spline_v3(&mut s);
        }
        _ => {
            reconstruction(&mut s);
            look(&mut s, 8);
            s.noise_level = f(17);
            s.preserve_color = norm(18)?;
            s.version = science(19)?;
            s.auto_hardness = n(20) != 0;
            s.custom_grey = n(21) != 0;
            s.high_quality_reconstruction = iterations(22)?;
            s.noise_distribution = noise(23)?;
            s.shadows = curve(24)?;
            s.highlights = curve(25)?;
            s.compensate_icc_black = n(26) != 0;
            s.spline_version = match (version, n(27)) {
                // Version 4 holds the spline's year.
                (4, 2019) => SplineVersion::V1,
                (4, 2020) => SplineVersion::V2,
                (4, 2021) => SplineVersion::V3,
                (4, year) => bail!("filmicrgb internal version {year}, which darktable refuses"),
                (_, index) => u32::try_from(index)
                    .ok()
                    .and_then(SplineVersion::from_index)
                    .with_context(|| format!("spline version {index}"))?,
            };
            s.enable_highlight_reconstruction = version < 6 || n(28) != 0;
            if version == 4 {
                filmicrgb_spline_v3(&mut s);
            }
        }
    }
    Ok(s)
}

/// darktable `convert_to_spline_v3`: the settings that give spline v3 the old spline's
/// contrast, latitude and balance, in its f32 arithmetic.
fn filmicrgb_spline_v3(n: &mut filmicrgb::Settings) {
    use filmicrgb::{Real, SplineVersion};
    if n.spline_version == SplineVersion::V3 {
        return;
    }
    let spline = filmicrgb::compute_spline(n);
    let grey_log = spline.x[2];
    let toe_log = spline.x[1].min(grey_log);
    let shoulder_log = spline.x[3].max(grey_log);
    let black_display = spline.y[0];
    let grey_display = spline.y[2];
    let white_display = spline.y[4];
    let margin = 0.01 * (white_display - black_display);
    let hardness = n.output_power;
    let mut contrast =
        (spline.y[3].max(grey_display) - spline.y[1].min(grey_display)) / (shoulder_log - toe_log);
    // The toe and shoulder kept within the margin; darktable moves their log values
    // along the slope too, which nothing reads after.
    let toe_display = spline.y[1].min(grey_display).max(black_display + margin);
    let shoulder_display = {
        let y = spline.y[3].max(grey_display);
        if y > white_display - margin {
            white_display - margin
        } else {
            y
        }
    };
    // What spline v3 will make of the contrast, undone.
    contrast *= 8.0 / (n.white_point_source - n.black_point_source);
    contrast *= hardness * Real::powf(grey_display, hardness - 1.0);
    let latitude = ((shoulder_display - toe_display)
        / ((white_display - black_display) - 2.0 * margin))
        .clamp(0.0, 0.99);
    let toe_reference = latitude * (black_display + margin) + (1.0 - latitude) * grey_display;
    let shoulder_reference = latitude * (white_display - margin) + (1.0 - latitude) * grey_display;
    let balance = if shoulder_display < shoulder_reference {
        0.5 * (1.0
            - (shoulder_display - grey_display).max(0.0)
                / (shoulder_reference - grey_display).max(1e-5))
    } else {
        -0.5 * (1.0
            - (grey_display - toe_display).max(0.0) / (grey_display - toe_reference).max(1e-5))
    };
    if n.spline_version == SplineVersion::V1 {
        // Spline v3 takes the targets through the power, spline v1 did not.
        n.black_point_target = Real::powf(black_display, hardness) * 100.0;
        n.white_point_target = Real::powf(white_display, hardness) * 100.0;
    }
    n.latitude = latitude * 100.0;
    n.contrast = contrast;
    n.balance = balance * 100.0;
    n.spline_version = SplineVersion::V3;
}

/// The filmic rgb case's values with gradient direction `index` moved by `delta` in the
/// direction's units: the percentages as fractions (docs/ports/filmicrgb.md, Gradients).
pub(super) fn filmicrgb_perturbed(xmp: &str, index: usize, delta: f32) -> Result<ParamValues> {
    use filmicrgb::Direction;
    let mut settings = filmicrgb_settings(xmp)?;
    let direction = filmicrgb::DIRECTIONS
        .get(index)
        .with_context(|| format!("no filmicrgb gradient parameter {index}"))?;
    let step = delta * direction.scale();
    match direction {
        Direction::Contrast => settings.contrast += step,
        Direction::Latitude => settings.latitude += step,
        Direction::OutputPower => settings.output_power += step,
        Direction::Saturation => settings.saturation += step,
    }
    Ok(filmicrgb::values(&settings))
}

/// The derivative entry points' four directions, by their parameters.
const FILMICRGB_GRADIENT: [&str; 4] = ["contrast", "output_power", "latitude", "saturation"];

/// The parameters a filmic rgb case's gradient check moves, a prefix of the kernel's
/// slots, the same on the case and the sweep (docs/ports/filmicrgb.md, Gradients): all
/// four, but
/// - the saturation of v6 (2022) at 0, where `filmic_desaturate_v4` switches branch on
///   its sign, a kink finite differences straddle;
/// - the saturation of v3 (2019) with a norm, which desaturates each pixel's ratios
///   towards their luminance: the sweep's hues, grey on average, cancel it in the loss
///   (the case's own image sees it, within 1.2e-5);
/// - the latitude and saturation of test 0037, whose totals on the chart are small
///   enough that the 1% of its pixels on the ratios' clamps at 0, saturated oranges
///   with blue at or below 0, decide them: finite differences straddle those kinks, to
///   46% at a step of 1e-3 and about 1.3% at 3e-3 and 1e-2, while forward and reverse
///   mode agree per pixel within 1.4e-6 and the same settings pass on the sweep.
pub(super) fn filmicrgb_gradient(case: &Case) -> &'static [&'static str] {
    use filmicrgb::{ColorScience, Norm};
    if case.name == "filmicrgb-reconstruction" {
        return &FILMICRGB_GRADIENT[..2];
    }
    match filmicrgb_settings(case.xmp) {
        Ok(settings)
            if (settings.version == ColorScience::V6 && settings.saturation == 0.0)
                || (settings.version == ColorScience::V3
                    && settings.preserve_color != Norm::None) =>
        {
            &FILMICRGB_GRADIENT[..3]
        }
        Ok(_) => &FILMICRGB_GRADIENT,
        Err(_) => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases;
    use crate::ports::{gradient_parameters, perturbed_values, plan_values};

    fn filmic(name: &str) -> filmicrgb::Settings {
        filmicrgb_settings(cases::find(name).unwrap().xmp).unwrap()
    }

    #[test]
    fn filmicrgb_cases_read_at_their_versions() {
        use filmicrgb::{ColorScience, Norm, SplineVersion};
        let version = |name: &str| {
            module_params(cases::find(name).unwrap().xmp, "filmicrgb")
                .unwrap()
                .version
        };
        assert_eq!(version("filmicrgb"), 1);
        assert_eq!(version("filmicrgb-reconstruction"), 4);
        assert_eq!(version("filmicrgb-v6"), 5);
        for name in [
            "filmicrgb-v7",
            "filmicrgb-v3-nochroma",
            "filmicrgb-v4-nochroma",
            "filmicrgb-v5-nochroma",
            "filmicrgb-v6-euclidean",
        ] {
            assert_eq!(version(name), 6, "{name}");
        }
        let science = |name: &str| filmic(name).version;
        assert_eq!(science("filmicrgb"), ColorScience::V3);
        assert_eq!(science("filmicrgb-reconstruction"), ColorScience::V4);
        assert_eq!(science("filmicrgb-v6"), ColorScience::V6);
        assert_eq!(science("filmicrgb-v7"), ColorScience::V7);
        assert_eq!(science("filmicrgb-v3-nochroma"), ColorScience::V3);
        assert_eq!(science("filmicrgb-v4-nochroma"), ColorScience::V4);
        assert_eq!(science("filmicrgb-v5-nochroma"), ColorScience::V5);
        assert_eq!(science("filmicrgb-v6-euclidean"), ColorScience::V6);
        assert_eq!(
            filmic("filmicrgb-v6-euclidean").preserve_color,
            Norm::Euclidean
        );
        assert_eq!(filmic("filmicrgb-v5-nochroma").preserve_color, Norm::None);
        // Every migration ends in spline v3, version 5's already there.
        for case in cases::CASES.iter().filter(|c| c.operation == "filmicrgb") {
            assert_eq!(
                filmicrgb_settings(case.xmp).unwrap().spline_version,
                SplineVersion::V3,
                "{}",
                case.name
            );
        }
        // Version 5 gains highlight reconstruction on; version 6 says it.
        assert!(filmic("filmicrgb-v6").enable_highlight_reconstruction);
        assert!(!filmic("filmicrgb-v5-nochroma").enable_highlight_reconstruction);
        assert!(filmic("filmicrgb-reconstruction").enable_highlight_reconstruction);
    }

    #[test]
    fn filmicrgb_migrates_version_1_as_darktable_did_for_test_0139() {
        use filmicrgb::{ColorScience, CurveType, Noise, Norm, SplineVersion};
        // Test 0139's first filmicrgb entry is test 0014's version 1 settings as
        // darktable migrated them to version 6.
        let s = filmic("filmicrgb");
        let close = |a: f32, b: f32| (a - b).abs() <= 4.0 * f32::EPSILON * b.abs().max(1.0);
        assert!(close(s.latitude, 59.693_874), "{}", s.latitude);
        assert!(close(s.contrast, 1.087_291_2), "{}", s.contrast);
        assert!(close(s.balance, 29.234_432), "{}", s.balance);
        assert_eq!((s.black_point_target, s.white_point_target), (0.0, 100.0));
        assert_eq!(s.spline_version, SplineVersion::V3);
        assert_eq!(s.version, ColorScience::V3);
        assert_eq!(s.preserve_color, Norm::PowerNorm);
        assert_eq!(
            (s.shadows, s.highlights),
            (CurveType::Hard, CurveType::Soft)
        );
        assert_eq!(s.reconstruct_threshold, 6.0);
        assert_eq!(
            (s.noise_level, s.noise_distribution),
            (0.0, Noise::Gaussian)
        );
        assert_eq!(s.high_quality_reconstruction, 0);
        assert!(s.custom_grey && s.enable_highlight_reconstruction);
    }

    #[test]
    fn filmicrgb_refuses_unknown_versions_and_years() {
        assert!(filmicrgb_from_params(7, &[0; 120]).is_err());
        assert!(filmicrgb_from_params(6, &[0; 112]).is_err());
        // Version 4 with an internal version darktable does not know.
        let mut bytes = vec![0u8; 112];
        bytes[0..4].copy_from_slice(&18.45f32.to_le_bytes());
        bytes[4..8].copy_from_slice(&(-8.0f32).to_le_bytes());
        bytes[8..12].copy_from_slice(&4.0f32.to_le_bytes());
        bytes[48..52].copy_from_slice(&4.0f32.to_le_bytes());
        bytes[108..112].copy_from_slice(&2018i32.to_le_bytes());
        assert!(filmicrgb_from_params(4, &bytes).is_err());
        bytes[108..112].copy_from_slice(&2021i32.to_le_bytes());
        assert!(filmicrgb_from_params(4, &bytes).is_ok());
    }

    #[test]
    fn filmicrgb_gradients_name_the_saturation_off_v6_at_zero() {
        let names = |name: &str| gradient_parameters(cases::find(name).unwrap());
        assert_eq!(names("filmicrgb-v7"), FILMICRGB_GRADIENT);
        assert_eq!(names("filmicrgb-v6"), &FILMICRGB_GRADIENT[..3]);
        assert_eq!(names("filmicrgb-v6-euclidean"), &FILMICRGB_GRADIENT[..3]);
        assert_eq!(names("filmicrgb-reconstruction"), &FILMICRGB_GRADIENT[..2]);
        // Each direction moves its own parameter, the percentages as fractions.
        let case = cases::find("filmicrgb-v7").unwrap();
        let base = plan_values(case).unwrap().unwrap();
        for (index, name) in FILMICRGB_GRADIENT.iter().enumerate() {
            let direction = filmicrgb::DIRECTIONS[index];
            assert_eq!(direction.parameter(), *name);
            let moved = perturbed_values(case, index, 0.125).unwrap();
            assert_eq!(
                moved.float(name),
                base.float(name) + 0.125 * direction.scale(),
                "{name}"
            );
        }
    }
}
