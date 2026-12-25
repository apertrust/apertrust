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

//! darktable's `lens` parameters, as the golden cases' sidecars store them, as the values
//! of Apertrust's plan, darktable 5.8.0's `legacy_params` and `commit_params`
//! (`lens.cc:430-1009`, `3605-3673`; `docs/ports/lens.md`, Parameter versions), and the
//! image context of the gradient check's synthetic sweep.

use anyhow::{Result, bail, ensure};
use apertrust_operations::lens::{
    EMBEDDED_METADATA, MODIFY_FLAG_BITS, SCHEMA, TCA, modify_flags_of,
};
use apertrust_plugin::{
    Camera, DngCorrection, FujifilmCorrection, ImageContext, LensCorrection, OlympusCorrection,
    PanasonicCorrection, ParamValues, Pattern, SonyCorrection, Value,
};

use super::words;
use crate::xmp::module_params;

/// The parameters lens correction's derivative entry points take, in order: the four
/// fine-tunes (`docs/ports/lens.md`, Gradients).
const SLOTS: [&str; 4] = ["cor_dist_ft", "cor_vig_ft", "cor_ca_r_ft", "cor_ca_b_ft"];

/// The slots a lens case's gradient check moves: the distortion's and the vignetting's
/// fine-tunes. The TCA fine-tunes move red's and blue's positions by about a tenth of a
/// pixel at the corner per unit, in either direction across the image, so the loss's
/// derivative, the sum of the output's RGB, is what is left of per-pixel terms of both
/// signs: 2.8 on test 0145's image, whose pixels' terms reach ±8e-3. Finite differences of
/// two f32 renders cannot resolve that total, at a step of 1e-3 (where red's positions
/// move by 1e-4 pixels, below their rounding) or of 0.1 (2% and 10% off), on the case or
/// on the synthetic sweep, while per pixel they agree within 2.2% at the 5th and 95th
/// percentiles at 0.1. So they are checked per pixel, with each slot's step, wherever
/// no position is clamped, in `crates/op/lens/tests/gpu.rs`
/// (`the_derivatives_are_finite_differences`), as the golden-tests skill checks a
/// parameter the loss cannot resolve.
pub(super) const LENS_GRADIENT: [&str; 2] = [SLOTS[0], SLOTS[1]];

/// The finite differences' step for a case with only TCA on: 0.1. Its distortion
/// fine-tune moves only the knots of red's and blue's chromatic aberration, red's and
/// blue's positions a few hundredths of a pixel per unit, which a step of 1e-3 leaves
/// below the rounding of two f32 renders (the case 32% off, the synthetic sweep 170%);
/// at 0.1 they agree within 1.1e-3 and 3.9e-4.
///
/// And for the Olympus case: 1e-2. The OM-1 Mark II's distortion, 1.2% at the corner,
/// moves the positions by about 0.02 pixels at the corner per 1e-3 of its fine-tune,
/// the automatic scale holding the shorter edge's midpoint, so at 1e-3 the case's finite
/// differences wander with the positions' rounding: 6.6e-3, 1.3e-2 and 2.1e-3 off at
/// 3e-4, 1e-3 and 3e-3, then 1.2e-3, 2.7e-4 and 4.1e-4 at 1e-2, 3e-2 and 0.1. A case
/// with only TCA on takes 0.1 on this raw too. Every other case's distortion moves the positions by
/// about 0.2 pixels at the corner per 1e-3, and takes the harness's step.
pub(super) fn lens_step(image: &str, xmp: &str) -> Option<f32> {
    let values = lens_values(xmp).ok()?;
    let only_tca = values
        .get("modify_flags")
        .is_some_and(|flags| flags == Value::Choice(modify_flags_of(TCA)));
    if only_tca {
        return Some(0.1);
    }
    (image == OM_1_MARK_II).then_some(1e-2)
}

/// darktable's `DT_IOP_LENS_EMBEDDED_METADATA_VERSION_1`, `md_version`'s first value.
const MD_VERSION_1: i32 = 0;

/// What darktable's params hold for the embedded-metadata method, migrated to version 10
/// as `legacy_params` migrates them.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Params {
    /// darktable's `dt_iop_lens_method_t`, which is Apertrust's choice index.
    method: i32,
    /// darktable's `dt_iop_lens_modflag_t`: the corrections' bits.
    modify_flags: i32,
    fine_tunes: [f32; 4],
    md_version: i32,
    scale_md: f32,
    has_been_set: bool,
    /// The manual vignette's strength, radius and steepness.
    vignette: [f32; 3],
}

/// The params of the case's active `lens` entry, versions 6, 7 and 10. Version 6 is test
/// 0145's: `method` first, then Lensfun's fields to `tca_b`, `cor_dist_ft`, `cor_vig_ft`
/// and `modified`, 316 bytes; version 7 has `cor_scale` in `modified`'s place; version
/// 10, 356 bytes, appends to `cor_vig_ft` the TCA fine-tunes, `scale_md_v1`,
/// `md_version`, `scale_md`, `has_been_set`, the manual vignette and two reserved floats.
fn decode(xmp: &str) -> Result<Params> {
    let params = module_params(xmp, "lens")?;
    let size = match params.version {
        6 | 7 => 316,
        10 => 356,
        version => bail!("lens params version {version} is not supported"),
    };
    ensure!(
        params.bytes.len() == size,
        "lens v{} params are {} bytes, expected {size}",
        params.version,
        params.bytes.len()
    );
    let word = words(&params.bytes);
    let int = |i: usize| i32::from_le_bytes(word[i]);
    let float = |i: usize| f32::from_le_bytes(word[i]);
    // Words 0 to 8 are the method, the flags and Lensfun's fields, 9 to 72 the camera
    // and the lens, then the TCA override and Lensfun's TCA red and blue.
    let method = int(0);
    let modify_flags = int(1);
    let (dist, vig) = (float(76), float(77));
    let migrated_md_version = if method == EMBEDDED_METADATA as i32 {
        MD_VERSION_1
    } else {
        MD_VERSION_1 + 1
    };
    let defaults = [0.0, 0.5, 0.5];
    Ok(match params.version {
        // `modified` becomes `has_been_set`; the TCA fine-tunes and the image scale 1.
        6 => Params {
            method,
            modify_flags,
            fine_tunes: [dist, vig, 1.0, 1.0],
            md_version: migrated_md_version,
            scale_md: 1.0,
            has_been_set: int(78) != 0,
            vignette: defaults,
        },
        // `cor_scale` becomes version 1's `scale_md_v1`, which version 2 does not read,
        // and the params are not set.
        7 => Params {
            method,
            modify_flags,
            fine_tunes: [dist, vig, 1.0, 1.0],
            md_version: migrated_md_version,
            scale_md: 1.0,
            has_been_set: false,
            vignette: defaults,
        },
        _ => Params {
            method,
            modify_flags,
            fine_tunes: [dist, vig, float(78), float(79)],
            md_version: int(81),
            scale_md: float(82),
            has_been_set: int(83) != 0,
            vignette: [float(84), float(85), float(86)],
        },
    })
}

/// The schema's values for the case's lens entry. A set entry holds its values, but
/// version 1 of the embedded algorithm, which is not ported (`docs/ports/lens.md`,
/// Deliberate differences, 1). One not set renders darktable's defaults for the photo
/// with the method kept, `commit_params`' `_get_method`: so it holds only a method other
/// than embedded metadata, and the plan resolves the rest over `Operation::defaults`,
/// darktable's `reload_defaults`, which gives embedded metadata where the photo carries
/// corrections and Lensfun where it does not, as `_get_method` falls back.
pub(super) fn lens_values(xmp: &str) -> Result<ParamValues> {
    let params = decode(xmp)?;
    let method = u32::try_from(params.method)
        .ok()
        .filter(|&method| (method as usize) < apertrust_operations::lens::METHODS.len());
    let Some(method) = method else {
        bail!("lens method {} is not darktable's", params.method);
    };
    let mut values = ParamValues::new();
    if !params.has_been_set {
        if method != EMBEDDED_METADATA {
            values.set("method", Value::Choice(method));
        }
        return Ok(values);
    }
    if method == EMBEDDED_METADATA && params.md_version == MD_VERSION_1 {
        bail!("version 1 of lens correction's embedded algorithm is not ported");
    }
    let flags = u32::try_from(params.modify_flags)
        .ok()
        .and_then(|bits| MODIFY_FLAG_BITS.iter().position(|&each| each == bits));
    let Some(flags) = flags else {
        bail!(
            "lens corrections {} are not darktable's",
            params.modify_flags
        );
    };
    values.set("method", Value::Choice(method));
    values.set("modify_flags", Value::Choice(flags as u32));
    for (name, value) in SLOTS.into_iter().zip(params.fine_tunes) {
        values.set(name, Value::Float(value));
    }
    values.set("scale_md", Value::Float(params.scale_md));
    for (name, value) in ["v_strength", "v_radius", "v_steepness"]
        .into_iter()
        .zip(params.vignette)
    {
        values.set(name, Value::Float(value));
    }
    Ok(values)
}

/// Fine-tune `index` of the case's values, or its default where the values are the
/// photo's defaults, which are the schema's for every fine-tune.
fn fine_tune(values: &ParamValues, index: usize) -> Result<(&'static str, f32)> {
    let Some(&name) = SLOTS.get(index) else {
        bail!("no lens gradient parameter {index}");
    };
    let value = match values.get(name) {
        Some(Value::Float(value)) => value,
        _ => match SCHEMA.param(name).map(apertrust_plugin::Param::default) {
            Some(Value::Float(value)) => value,
            _ => bail!("lens has no fine-tune {name}"),
        },
    };
    Ok((name, value))
}

/// A lens case's values with fine-tune `index` moved by `delta`, in the schema's units,
/// the kernel's.
pub(super) fn lens_perturbed(xmp: &str, index: usize, delta: f32) -> Result<ParamValues> {
    let mut values = lens_values(xmp)?;
    let (name, value) = fine_tune(&values, index)?;
    values.set(name, Value::Float(value + delta));
    Ok(values)
}

/// Whether fine-tune `index` moved by `delta` stays in its range, 0 to 2, which the
/// schema refuses values outside.
pub(super) fn lens_in_range(xmp: &str, index: usize, delta: f32) -> Result<bool> {
    let values = lens_values(xmp)?;
    let (name, value) = fine_tune(&values, index)?;
    let param = SCHEMA.param(name);
    Ok(param.is_some_and(|param| param.check(Value::Float(value + delta)).is_ok()))
}

/// The image context of the gradient check's synthetic sweep, `width` × `height`, for a
/// lens case on `image`: a colour raw of that size with the corrections of the case's raw,
/// so the sweep needs no image (`docs/ports/lens.md`, Gradients).
pub(super) fn lens_synthetic_context(image: &str, width: u32, height: u32) -> ImageContext {
    let (make, model, mosaic, corrections) = synthetic_raw(image);
    let camera = Camera {
        make: make.to_owned(),
        model: model.to_owned(),
        alias: model.to_owned(),
        width,
        height,
        cfa: Some(Pattern {
            width: mosaic,
            height: mosaic,
            values: vec![1; (mosaic * mosaic) as usize],
        }),
        black: Pattern {
            width: 1,
            height: 1,
            values: vec![0.0],
        },
        white: 1.0,
        white_balance: None,
        xyz_to_camera: None,
        embedded_matrix: false,
        crop: [0, 0, width, height],
        declared: [0, 0, width, height],
        exposure_bias: 0.0,
        iso: 0.0,
        linear_response_limit: 1.0,
        user_crop: None,
        lens_correction: Some(corrections),
        highlight_preservation: 0.0,
        orientation: 0,
        focal_length: 0.0,
        crop_factor: 0.0,
        exif_lens: Default::default(),
        shading_compensation: false,
        white_balance_presets: [].into(),
    };
    ImageContext {
        camera: Some(camera),
        ..ImageContext::full(width, height)
    }
}

/// The maker, the model, the mosaic's side (6 for X-Trans, 2 for Bayer) and the
/// corrections of a lens case's raw `image`: the Sony cases' two ARWs, the DNG case's
/// Leica Q2, the Olympus case's OM-1 Mark II, the Panasonic cases' GH6 and S5M2 and
/// `xtransIV.raf`, the Fujifilm cases'. A lens case on another raw needs its own entry
/// here.
fn synthetic_raw(image: &str) -> (&'static str, &'static str, u32, LensCorrection) {
    match image {
        ILCE_7RM5 => ("Sony", "ILCE-7RM5", 2, LensCorrection::Sony(ilce_7rm5())),
        ILCE_6400 => ("Sony", "ILCE-6400", 2, LensCorrection::Sony(ilce_6400())),
        LEICA_Q2 => ("Leica", "Q2", 2, LensCorrection::Dng(leica_q2())),
        OM_1_MARK_II => (
            "OM System",
            "OM-1MarkII",
            2,
            LensCorrection::Olympus(om_1_mark_ii()),
        ),
        DC_GH6 => (
            "Panasonic",
            "DC-GH6",
            2,
            LensCorrection::Panasonic(panasonic([1012, -626, 114, -32])),
        ),
        DC_S5M2 => (
            "Panasonic",
            "DC-S5M2",
            2,
            LensCorrection::Panasonic(panasonic([328, -372, -122, -167])),
        ),
        XTRANS_IV => ("Fujifilm", "X-T3", 6, LensCorrection::Fujifilm(x_t3())),
        other => panic!("no synthetic corrections for the lens case's raw {other}"),
    }
}

/// The Fujifilm cases' raw, from darktable's integration-test images.
const XTRANS_IV: &str = "xtransIV.raf";

/// The Sony cases' raws, from the raw.pixls.us corpus.
const ILCE_7RM5: &str = "Sony/ILCE-7RM5/7RM5-LosslessCompressedLarge.ARW";
const ILCE_6400: &str = "Sony/ILCE-6400/DSC00087.ARW";

/// The DNG case's raw, from the raw.pixls.us corpus.
const LEICA_Q2: &str = "Leica/Q2/L1000750.DNG";

/// The Olympus case's raw, from the raw.pixls.us corpus.
const OM_1_MARK_II: &str = "OM System/OM-1 Mark II/20mp-12bit.orf";

/// The Panasonic cases' raws, from the raw.pixls.us corpus.
const DC_GH6: &str = "Panasonic/DC-GH6/1-1.RW2";
const DC_S5M2: &str = "Panasonic/DC-S5M2/P1126458_mechanical.RW2";

/// Sony's corrections of `nc` knots, as `apertrust-raw` reads its ARW tags: the
/// distortion in 2⁻¹⁴, chromatic aberration in 2⁻²¹ and vignetting in 2⁻¹³ steps.
fn sony(distortion: &[i16], ca_r: &[i16], ca_b: &[i16], vignetting: &[i16]) -> SonyCorrection {
    let nc = distortion.len();
    let mut sony = SonyCorrection {
        nc: nc as u32,
        ..SonyCorrection::default()
    };
    sony.distortion[..nc].copy_from_slice(distortion);
    sony.ca_r[..nc].copy_from_slice(ca_r);
    sony.ca_b[..nc].copy_from_slice(ca_b);
    sony.vignetting[..nc].copy_from_slice(vignetting);
    sony
}

/// The ILCE-7RM5's ARW of the `lens-sony` case: 16 knots.
fn ilce_7rm5() -> SonyCorrection {
    sony(
        &[
            3, 0, -5, -12, -22, -32, -46, -58, -70, -77, -79, -70, -48, -4, 61, 168,
        ],
        &[
            0, 0, 0, 128, 128, 128, 128, 256, 256, 256, 256, 256, 256, 256, 256, 256,
        ],
        &[
            -256, -128, -128, 0, 0, 0, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128,
        ],
        &[
            0, 576, 1280, 2048, 2912, 3808, 4768, 5792, 6816, 7840, 8832, 9824, 10752, 11648,
            12480, 13312,
        ],
    )
}

/// The ILCE-6400's ARW of the `lens-sony-11` case: 11 knots.
fn ilce_6400() -> SonyCorrection {
    sony(
        &[29, 29, 58, 144, 259, 417, 633, 891, 1222, 1639, 2156],
        &[
            -1280, -1408, -1536, -1536, -1664, -1536, -1536, -1536, -1664, -1664, -1664,
        ],
        &[
            0, -128, -256, -384, -512, -640, -640, -768, -896, -1024, -1152,
        ],
        &[0, 320, 768, 1376, 2080, 2816, 3744, 4992, 6528, 8384, 10592],
    )
}

/// The Leica Q2's DNG of the `lens-dng` case, as `apertrust-raw` reads its OpcodeList3: a
/// WarpRectilinear of three planes, kr0 to kr3 each (kt0 and kt1 0, the centre the
/// image's), its doubles stored as floats; no FixVignetteRadial.
fn leica_q2() -> DngCorrection {
    let planes: [[f64; 4]; 3] = [
        [
            0.9996216308165431,
            -0.04787844936561948,
            -0.09821650922200259,
            0.05547169955651253,
        ],
        [
            0.999251106,
            -0.047206985980232964,
            -0.0985599100713025,
            0.055324309073773385,
        ],
        [
            0.9991769974193434,
            -0.04597953970427109,
            -0.09942464206440757,
            0.055257758618096245,
        ],
    ];
    let mut dng = DngCorrection {
        planes: 3,
        centre_warp: [0.5, 0.5],
        has_warp: true,
        ..DngCorrection::default()
    };
    for (p, k) in planes.iter().enumerate() {
        for (to, &from) in dng.cwarp[p].iter_mut().zip(k) {
            *to = from as f32;
        }
    }
    dng
}

/// The OM-1 Mark II's ORF of the `lens-olympus` case, as `apertrust-raw` reads its maker
/// note's tags 0x150a and 0x150c: dk2, dk4, dk6 and the corner's radius, then car0, car2,
/// car4, cab0, cab2 and cab4, FLOAT.
fn om_1_mark_ii() -> OlympusCorrection {
    OlympusCorrection {
        has_dist: true,
        dist: [-0.02000282, 0.011160127, -0.0031677452, 1.0],
        has_ca: true,
        ca: [
            0.00023722649,
            1.9729137e-5,
            6.520748e-5,
            3.298126e-6,
            -0.00011630853,
            -0.0001507004,
        ],
    }
}

/// Panasonic's corrections as `apertrust-raw` reads an RW2's DistortionInfo, from its
/// values `v[8]`, `v[4]`, `v[11]` and `v[5]`: a, b and c in 32768ths, and the scale
/// `1 / (1 + v[5] / 32768)`.
fn panasonic([a, b, c, scale]: [i16; 4]) -> PanasonicCorrection {
    PanasonicCorrection {
        a: f32::from(a) / 32768.0,
        b: f32::from(b) / 32768.0,
        c: f32::from(c) / 32768.0,
        scale: 1.0 / (1.0 + f32::from(scale) / 32768.0),
    }
}

/// `xtransIV.raf`'s corrections, as `apertrust-raw` reads its X-Trans IV tags: the knots
/// in 1420ths, distortion and chromatic aberration in 65536ths and vignetting in 2048ths.
fn x_t3() -> FujifilmCorrection {
    let knots = [502, 710, 870, 1004, 1123, 1230, 1328, 1420, 1506];
    let distortion = [
        -90947, -181789, -267578, -345684, -414736, -469789, -506315, -518421, -530526,
    ];
    let ca_r = [2, 2, 2, 2, 2, 0, 0, -6, -6];
    let ca_b = [4, 4, 6, 8, 8, 12, 18, 24, 24];
    let vignetting = [
        200014, 195174, 189615, 183157, 176751, 167906, 151037, 106023, 81680,
    ];
    let mut fuji = FujifilmCorrection {
        nc: 9,
        cropf: 1.0,
        ..FujifilmCorrection::default()
    };
    for i in 0..9 {
        fuji.knots[i] = knots[i] as f32 / 1420.0;
        fuji.distortion[i] = distortion[i] as f32 / 65536.0;
        fuji.ca_r[i] = ca_r[i] as f32 / 65536.0;
        fuji.ca_b[i] = ca_b[i] as f32 / 65536.0;
        fuji.vignetting[i] = vignetting[i] as f32 / 2048.0;
    }
    fuji
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases::{self, Case};
    use crate::darktable::Reference;
    use crate::ports::{
        gradient_parameters, gradient_step, kernel_inputs, perturbed_in_range, perturbed_values,
        plan_values, sweep_blind, synthetic_context,
    };
    use crate::xmp::set_params_and_version;
    use apertrust_operations::lens::{ALL, LENSFUN, ONLY_VIGNETTE};

    fn case(name: &str) -> &'static Case {
        cases::find(name).unwrap()
    }

    /// Test 0145's lens entry with its params replaced by `bytes` of `version`.
    fn with_params(version: u32, bytes: &[u8]) -> String {
        set_params_and_version(case("lens-fuji").xmp, "lens", version, bytes).unwrap()
    }

    #[test]
    fn tests_0145_and_0146_render_the_photo_s_defaults() {
        let v6 = module_params(case("lens-fuji").xmp, "lens").unwrap();
        let v7 = module_params(case("lens-fuji-v7").xmp, "lens").unwrap();
        assert_eq!((v6.version, v7.version), (6, 7));
        let six = decode(case("lens-fuji").xmp).unwrap();
        assert_eq!(six.method, EMBEDDED_METADATA as i32);
        assert_eq!(six.modify_flags, 7);
        assert_eq!(six.fine_tunes, [1.0; 4]);
        // Embedded metadata migrates to version 1, which `has_been_set` false then ignores.
        assert_eq!(six.md_version, MD_VERSION_1);
        assert!(!six.has_been_set);
        let seven = decode(case("lens-fuji-v7").xmp).unwrap();
        assert_eq!(seven, six);
        // Both hold no value: the plan resolves the photo's defaults.
        for name in ["lens-fuji", "lens-fuji-v7"] {
            assert_eq!(plan_values(case(name)).unwrap(), Some(ParamValues::new()));
        }
    }

    #[test]
    fn version_10_reads_its_values_and_refuses_version_1() {
        let finetune = plan_values(case("lens-fuji-finetune")).unwrap().unwrap();
        assert_eq!(finetune.choice("method"), EMBEDDED_METADATA);
        assert_eq!(finetune.choice("modify_flags"), ALL);
        assert_eq!(SLOTS.map(|name| finetune.float(name)), [1.5, 0.5, 2.0, 0.5]);
        assert_eq!(finetune.float("scale_md"), 1.05);
        assert_eq!(
            ["v_strength", "v_radius", "v_steepness"].map(|name| finetune.float(name)),
            [0.0, 0.5, 0.5]
        );
        assert!(SCHEMA.resolve(&finetune).is_ok());
        let tca = plan_values(case("lens-fuji-tca")).unwrap().unwrap();
        assert_eq!(MODIFY_FLAG_BITS[tca.choice("modify_flags") as usize], TCA);
        // A set edit of version 1 is not ported.
        let mut bytes = module_params(case("lens-fuji-tca").xmp, "lens")
            .unwrap()
            .bytes;
        bytes[81 * 4..82 * 4].copy_from_slice(&MD_VERSION_1.to_le_bytes());
        assert!(lens_values(&with_params(10, &bytes)).is_err());
        // Nor is a value darktable's enums do not have.
        let mut flags = module_params(case("lens-fuji-tca").xmp, "lens")
            .unwrap()
            .bytes;
        flags[4..8].copy_from_slice(&8i32.to_le_bytes());
        assert!(lens_values(&with_params(10, &flags)).is_err());
    }

    #[test]
    fn the_vignette_case_holds_its_manual_vignette() {
        let values = plan_values(case("lens-vignette")).unwrap().unwrap();
        assert_eq!(values.choice("method"), EMBEDDED_METADATA);
        assert_eq!(values.choice("modify_flags"), ALL);
        assert_eq!(SLOTS.map(|name| values.float(name)), [1.0; 4]);
        assert_eq!(values.float("scale_md"), 1.0);
        assert_eq!(
            ["v_strength", "v_radius", "v_steepness"].map(|name| values.float(name)),
            [0.5, 0.3, 0.7]
        );
        assert!(SCHEMA.resolve(&values).is_ok());
    }

    #[test]
    fn versions_6_and_7_migrate_as_darktable_migrates_them() {
        let v6 = module_params(case("lens-fuji").xmp, "lens").unwrap().bytes;
        // Version 6 modified: set, but version 1 of the embedded algorithm.
        let mut modified = v6.clone();
        modified[78 * 4..79 * 4].copy_from_slice(&1i32.to_le_bytes());
        let decoded = decode(&with_params(6, &modified)).unwrap();
        assert!(decoded.has_been_set);
        assert_eq!(decoded.md_version, MD_VERSION_1);
        assert!(lens_values(&with_params(6, &modified)).is_err());
        // Lensfun's method migrates to version 2 and keeps its method when not set, and
        // so does only manual vignette.
        for method in [LENSFUN, ONLY_VIGNETTE] {
            let mut other = v6.clone();
            other[..4].copy_from_slice(&(method as i32).to_le_bytes());
            assert_eq!(decode(&with_params(6, &other)).unwrap().md_version, 1);
            let values = lens_values(&with_params(7, &other)).unwrap();
            assert_eq!(values.choice("method"), method);
            assert_eq!(values.iter().count(), 1);
        }
        // Version 7's `cor_scale` does not set the params.
        let mut scaled = v6.clone();
        scaled[78 * 4..79 * 4].copy_from_slice(&0.97232f32.to_le_bytes());
        assert!(!decode(&with_params(7, &scaled)).unwrap().has_been_set);
        // Another version, or a blob of another size, is refused.
        assert!(decode(&with_params(8, &v6)).is_err());
        assert!(decode(&with_params(10, &v6)).is_err());
    }

    #[test]
    fn every_case_runs_as_a_plan_on_the_next_release() {
        let is_lens = |case: &Case| case.operation == "lens";
        let lens: Vec<_> = cases::CASES.iter().filter(|case| is_lens(case)).collect();
        assert_eq!(lens.len(), 11);
        for case in cases::CASES {
            assert_eq!(
                case.reference == Reference::Next,
                is_lens(case),
                "{}",
                case.name
            );
        }
        for case in lens {
            assert!(plan_values(case).unwrap().is_some(), "{}", case.name);
            assert!(kernel_inputs(case).unwrap().is_none(), "{}", case.name);
            assert_eq!(gradient_parameters(case), &LENS_GRADIENT, "{}", case.name);
            for (index, slot) in SLOTS.iter().enumerate() {
                let moved = perturbed_values(case, index, 1e-3).unwrap();
                let (_, value) = fine_tune(&plan_values(case).unwrap().unwrap(), index).unwrap();
                assert_eq!(moved.float(slot), value + 1e-3);
                let blind = matches!(case.name, "lens-dng" | "lens-panasonic-s5m2")
                    && *slot == "cor_dist_ft";
                assert_eq!(sweep_blind(case, slot).is_some(), blind, "{}", case.name);
            }
            let step = match case.name {
                "lens-fuji-tca" => Some(0.1),
                "lens-olympus" => Some(1e-2),
                _ => None,
            };
            assert_eq!(gradient_step(case), step, "{}", case.name);
            assert!(perturbed_values(case, 4, 1e-3).is_err());
        }
        // TCA red at 2, the top of its range, steps below it alone.
        let finetune = case("lens-fuji-finetune");
        assert!(!perturbed_in_range(finetune, 2, 1e-3).unwrap());
        assert!(perturbed_in_range(finetune, 2, -2e-3).unwrap());
        assert!(perturbed_in_range(finetune, 0, 1e-3).unwrap());
    }

    /// Each lens case's synthetic sweep carries its raw's corrections, as `apertrust-raw`
    /// reads them: needs `APERTRUST_TEST_IMAGES` and the raw corpus.
    #[test]
    #[ignore = "needs APERTRUST_TEST_IMAGES and the raw corpus"]
    fn the_synthetic_corrections_are_the_case_s_raw_s() {
        let images = crate::render::images_dir().unwrap();
        let lens = cases::CASES.iter().filter(|case| case.operation == "lens");
        for case in lens {
            let path = crate::render::image_file(&images, case.image).unwrap();
            let raw = apertrust_raw::decode_file(&path).unwrap();
            let camera = apertrust_engine::raw::image_context(&raw).camera.unwrap();
            let synthetic = synthetic_context(case, 360, 240).camera.unwrap();
            assert!(camera.lens_correction.is_some(), "{}", case.name);
            assert_eq!(
                camera.lens_correction, synthetic.lens_correction,
                "{}",
                case.name
            );
            assert_eq!(camera.make, synthetic.make, "{}", case.name);
            let mosaic = |camera: &Camera| camera.cfa.as_ref().map(|cfa| cfa.width);
            assert_eq!(mosaic(&camera), mosaic(&synthetic), "{}", case.name);
        }
    }
}
