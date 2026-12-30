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
//! (`lens.cc:430-1009`, `3605-3673`; `docs/ports/lens.md` and `docs/ports/lens-lensfun.md`,
//! Parameter versions), and the image context of the gradient check's synthetic sweep.

use anyhow::{Result, bail, ensure};
use apertrust_operations::lens::lensfun::defaults::NAME_BYTES;
use apertrust_operations::lens::{
    DISTORTION, EMBEDDED_METADATA, LENSFUN, MODES, MODIFY_FLAG_BITS, SCHEMA, TARGET_GEOMS, TCA,
    VIGNETTING, modify_flags_of,
};
use apertrust_plugin::{
    Camera, DngCorrection, ExifLens, FujifilmCorrection, ImageContext, LensCorrection,
    OlympusCorrection, PanasonicCorrection, ParamValues, Pattern, SonyCorrection, Value, text,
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

/// What darktable's params hold, migrated to version 10 as `legacy_params` migrates them.
#[derive(Debug, Clone, PartialEq)]
struct Params {
    /// darktable's `dt_iop_lens_method_t`, which is Apertrust's choice index.
    method: i32,
    /// darktable's `dt_iop_lens_modflag_t`: the corrections' bits.
    modify_flags: i32,
    lensfun: Lensfun,
    fine_tunes: [f32; 4],
    md_version: i32,
    scale_md: f32,
    has_been_set: bool,
    /// The manual vignette's strength, radius and steepness.
    vignette: [f32; 3],
}

/// The Lensfun method's fields, as darktable's names them.
#[derive(Debug, Clone, PartialEq)]
struct Lensfun {
    /// darktable's `dt_iop_lens_mode_t`.
    inverse: i32,
    scale: f32,
    crop: f32,
    focal: f32,
    aperture: f32,
    distance: f32,
    /// darktable's `dt_iop_lens_lenstype_t`.
    target_geom: i32,
    camera: String,
    lens: String,
    tca_override: bool,
    tca_r: f32,
    tca_b: f32,
}

/// lensfun's `LF_MODIFY_TCA`, `LF_MODIFY_VIGNETTING` and `LF_MODIFY_DISTORTION`, which
/// versions 2 to 5 store.
const LF_MODIFY: [(i32, u32); 3] = [(0x01, TCA), (0x02, VIGNETTING), (0x08, DISTORTION)];

/// darktable's `_modflags_from_lensfun_mods` (`lens.cc:371`): lensfun's modifications as
/// darktable's corrections, distortion, TCA and vignetting kept, the geometry and the scale
/// dropped, which darktable always asks for.
fn modflags_from_lensfun_mods(lf_mods: i32) -> i32 {
    LF_MODIFY
        .iter()
        .filter(|(lensfun, _)| lf_mods & lensfun != 0)
        .fold(0, |mods, (_, bit)| mods | *bit as i32)
}

/// darktable's `_lenstype_from_lensfun_lenstype` (`lens.cc:405`): lensfun's `lfLensType`,
/// numbered as darktable's, unknown past its eight.
fn lenstype_from_lensfun_lenstype(lens_type: i32) -> i32 {
    if (1..=8).contains(&lens_type) {
        lens_type
    } else {
        0
    }
}

/// The bytes of each version darktable's `legacy_params` reads, from 2 (version 1 is
/// gone from darktable too): versions 2 to 5 store lensfun's fields alone, 2 with names of
/// 52 bytes, then each version adds the method and the embedded method's fields.
fn size(version: u32) -> Option<usize> {
    Some(match version {
        2 => 148,
        3 => 300,
        4 | 5 => 304,
        6 | 7 => 316,
        8 => 332,
        9 => 336,
        10 => 356,
        _ => return None,
    })
}

/// The name `field` of `bytes`, to its first NUL, as darktable's `dt_strlcpy_fixed_to_fixed`
/// copies it and `commit_params` terminates it, as UTF-8 cut to the schema's 127 bytes
/// (decision 169). Bytes that are not UTF-8, or a control character, which a text
/// parameter cannot hold, refuse the entry, naming the field.
fn name(field: &str, bytes: &[u8]) -> Result<String> {
    let end = bytes
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(bytes.len());
    let Ok(name) = std::str::from_utf8(&bytes[..end]) else {
        bail!("lens {field} {:?} is not UTF-8", &bytes[..end]);
    };
    ensure!(
        !name.contains(char::is_control),
        "lens {field} {name:?} holds a control character"
    );
    Ok(text::cut(name, NAME_BYTES).to_owned())
}

/// The params of the case's active `lens` entry, at any version `legacy_params` migrates,
/// as it migrates them to version 10 (`lens.cc:430-1009`). Versions 2 to 5 have no method,
/// which is Lensfun, and store lensfun's own corrections' bits and lens type; version 2
/// stores TCA red and blue swapped. Version 6 is test 0145's: `method` first, then
/// Lensfun's fields to `tca_b`, `cor_dist_ft`, `cor_vig_ft` and `modified`, 316 bytes;
/// version 7 has `cor_scale` in `modified`'s place; version 8 the TCA fine-tunes,
/// `scale_md_v1`, `md_version` and `scale_md`, version 9 `has_been_set` after them, and
/// version 10, 356 bytes, the manual vignette and two reserved floats. Versions 2 and 3
/// migrate set, 4 to 6 set where `modified` is, 7 and 8 not set.
fn decode(xmp: &str) -> Result<Params> {
    let params = module_params(xmp, "lens")?;
    let version = params.version;
    let Some(size) = size(version) else {
        bail!("lens params version {version} is not supported");
    };
    ensure!(
        params.bytes.len() == size,
        "lens v{version} params are {} bytes, expected {size}",
        params.bytes.len()
    );
    let bytes = &params.bytes;
    let word = words(bytes);
    let int = |i: usize| i32::from_le_bytes(word[i]);
    let float = |i: usize| f32::from_le_bytes(word[i]);
    // From version 6 the method comes first; versions 2 to 5 are Lensfun's alone.
    let base = usize::from(version >= 6);
    let method = if base == 1 { int(0) } else { LENSFUN as i32 };
    let lensfun_bits = version <= 5;
    let name_bytes = if version == 2 { 52 } else { 128 };
    let names = (base + 8) * 4;
    // The TCA override, red and blue after the two names.
    let tca = base + 8 + 2 * name_bytes / 4;
    let (tca_r, tca_b) = if version == 2 {
        (float(tca + 2), float(tca + 1))
    } else {
        (float(tca + 1), float(tca + 2))
    };
    let lensfun = Lensfun {
        inverse: int(base + 1),
        scale: float(base + 2),
        crop: float(base + 3),
        focal: float(base + 4),
        aperture: float(base + 5),
        distance: float(base + 6),
        target_geom: if lensfun_bits {
            lenstype_from_lensfun_lenstype(int(base + 7))
        } else {
            int(base + 7)
        },
        camera: name("camera", &bytes[names..names + name_bytes])?,
        lens: name("lens", &bytes[names + name_bytes..names + 2 * name_bytes])?,
        tca_override: int(tca) != 0,
        tca_r,
        tca_b,
    };
    let modify_flags = if lensfun_bits {
        modflags_from_lensfun_mods(int(base))
    } else {
        int(base)
    };
    // Version 6's and 7's embedded metadata keeps version 1 of its algorithm; every other
    // method, and every older version's, takes version 2.
    let migrated_md_version = if method == EMBEDDED_METADATA as i32 && (6..=7).contains(&version) {
        MD_VERSION_1
    } else {
        MD_VERSION_1 + 1
    };
    let after = tca + 3;
    let defaults = [0.0, 0.5, 0.5];
    let mut decoded = Params {
        method,
        modify_flags,
        lensfun,
        fine_tunes: [1.0; 4],
        md_version: migrated_md_version,
        scale_md: 1.0,
        has_been_set: true,
        vignette: defaults,
    };
    match version {
        2 | 3 => {}
        // `modified` becomes `has_been_set`.
        4 | 5 => decoded.has_been_set = int(after) != 0,
        6 => {
            decoded.fine_tunes = [float(after), float(after + 1), 1.0, 1.0];
            decoded.has_been_set = int(after + 2) != 0;
        }
        // `cor_scale` becomes version 1's `scale_md_v1`, which version 2 does not read, and
        // the params are not set.
        7 => {
            decoded.fine_tunes = [float(after), float(after + 1), 1.0, 1.0];
            decoded.has_been_set = false;
        }
        _ => {
            decoded.fine_tunes = [0, 1, 2, 3].map(|i| float(after + i));
            // Version 8's migration leaves `md_version` out of what it copies, so 0,
            // version 1, which its `has_been_set` false then ignores.
            decoded.md_version = if version == 8 {
                MD_VERSION_1
            } else {
                int(after + 5)
            };
            decoded.scale_md = float(after + 6);
            decoded.has_been_set = version >= 9 && int(after + 7) != 0;
            if version == 10 {
                decoded.vignette = [0, 1, 2].map(|i| float(after + 8 + i));
            }
        }
    }
    Ok(decoded)
}

/// The schema's values for the case's lens entry. A set entry holds its values, its
/// camera's and lens's names among them, but version 1 of the embedded algorithm, which is
/// not ported (`docs/ports/lens.md`, Deliberate differences, 1). One not set renders darktable's defaults for the photo with the method kept, `commit_params`'
/// `_get_method`: so it holds only a method other than embedded metadata, and the plan
/// resolves the rest over `Operation::defaults`, darktable's `reload_defaults`, which gives
/// embedded metadata where the photo carries corrections and Lensfun where it does not, as
/// `_get_method` falls back, and the Lensfun method's fields from the EXIF and lensfun's
/// database.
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
    let choice = |name: &str, value: i32, count: usize| {
        u32::try_from(value)
            .ok()
            .filter(|&value| (value as usize) < count)
            .ok_or_else(|| anyhow::anyhow!("lens {name} {value} is not darktable's"))
    };
    let lensfun = &params.lensfun;
    values.set(
        "inverse",
        Value::Choice(choice("inverse", lensfun.inverse, MODES.len())?),
    );
    values.set(
        "target_geom",
        Value::Choice(choice(
            "target_geom",
            lensfun.target_geom,
            TARGET_GEOMS.len(),
        )?),
    );
    for (name, value) in [
        ("scale", lensfun.scale),
        ("crop", lensfun.crop),
        ("focal", lensfun.focal),
        ("aperture", lensfun.aperture),
        ("distance", lensfun.distance),
        ("tca_r", lensfun.tca_r),
        ("tca_b", lensfun.tca_b),
    ] {
        values.set(name, Value::Float(value));
    }
    values.set("camera", Value::Text(lensfun.camera.clone()));
    values.set("lens", Value::Text(lensfun.lens.clone()));
    values.set("tca_override", Value::Bool(lensfun.tca_override));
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

/// Whether the case's lens entry renders the Lensfun method, so its references need
/// darktable to read the database Apertrust's build reads
/// ([`crate::darktable::DarktableCli::pinning_lensfun`]): its method is Lensfun, set or
/// not, since an entry not set keeps its method (`_get_method`). An entry not set whose
/// embedded metadata falls back to Lensfun on a raw without corrections is not told.
pub(super) fn lens_reads_lensfun(xmp: &str) -> Result<bool> {
    Ok(decode(xmp)?.method == LENSFUN as i32)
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
    Ok(param.is_some_and(|param| param.check(&Value::Float(value + delta)).is_ok()))
}

/// The image context of the gradient check's synthetic sweep, `width` × `height`, for a
/// lens case on `image`: a colour raw of that size with the corrections of the case's raw,
/// or for a Lensfun case its lens's identity, so the sweep needs no image
/// (`docs/ports/lens.md`, Gradients; `docs/ports/lens-lensfun.md`, Gradients).
pub(super) fn lens_synthetic_context(image: &str, width: u32, height: u32) -> ImageContext {
    let (make, model, mosaic, corrections) = synthetic_raw(image);
    let (focal_length, crop_factor, exif_lens) = synthetic_identity(image);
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
        lens_correction: corrections,
        highlight_preservation: 0.0,
        baseline_exposure: 0.0,
        orientation: 0,
        focal_length,
        crop_factor,
        exif_lens,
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
/// `xtransIV.raf`, the Fujifilm cases', and none for the Lensfun cases' `mire1.cr2` and
/// `hlrecovery.arw`. A lens case on another raw needs its own entry here.
fn synthetic_raw(image: &str) -> (&'static str, &'static str, u32, Option<LensCorrection>) {
    let (make, model, mosaic, corrections) = match image {
        MIRE1 => return ("Canon", "EOS 40D", 2, None),
        HLRECOVERY => return ("Sony", "DSC-RX100M3", 2, None),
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
    };
    (make, model, mosaic, Some(corrections))
}

/// The focal length, the crop factor and the lens's identity of a lens case's raw
/// `image`, as `apertrust-raw` reads them: the Lensfun cases' `mire1.cr2`, a Canon EOS 40D
/// with an EF 100mm f/2.8 Macro USM at f/8, focused at 3.32 m, and `hlrecovery.arw`, a
/// DSC-RX100M3 at 8.8 mm f/5.6, whose fixed lens has no name and no distance; none for
/// the embedded method's raws, whose cases never read them.
fn synthetic_identity(image: &str) -> (f32, f32, ExifLens) {
    let exif = |maker: &str, model: &str, lens: &str, aperture, focus_distance| ExifLens {
        maker: maker.to_owned(),
        model: model.to_owned(),
        lens: lens.to_owned(),
        aperture,
        focus_distance,
    };
    match image {
        MIRE1 => (
            100.0,
            1.618_800_8,
            exif(
                "Canon",
                "Canon EOS 40D",
                "EF 100mm f/2.8 Macro USM",
                8.0,
                3.32,
            ),
        ),
        HLRECOVERY => (8.8, 2.727_272_7, exif("SONY", "DSC-RX100M3", "", 5.6, 0.0)),
        _ => (0.0, 0.0, ExifLens::default()),
    }
}

/// The Lensfun cases' raws, from darktable's integration-test images: tests 0097's and
/// 0151's 40D and test 0096's RX100 III.
const MIRE1: &str = "mire1.cr2";
const HLRECOVERY: &str = "hlrecovery.arw";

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
mod tests;
