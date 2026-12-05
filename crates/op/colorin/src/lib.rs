// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2009-2026  darktable developers (ported from src/iop/colorin.c)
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

//! Input colour profile (darktable's colorin), ported from darktable
//! (`src/iop/colorin.c` with `src/common/colorspaces.c`): camera RGB to the working
//! space, linear Rec2020, through the camera's matrix as darktable builds a profile from
//! it, with temperature's late correction towards the camera's D65 reference. Ported:
//! the camera matrix (darktable's standard matrix, rawler's here, decision 23, and a
//! DNG's embedded matrix, derived from its tags as darktable derives it), linear Rec2020
//! and linear Rec709 as input, linear Rec2020 as the working space, darktable's gamut
//! clipping to its four profiles and its blue mapping. `docs/ports/colorin.md` is its
//! spec.

use apertrust_color::{
    ADOBE_RGB_PRIMARIES, Mat3d, REC2020_PRIMARIES, SRGB_PRIMARIES, camera_to_xyz_d50, inverse_d,
    mul_d, profile_rgb_to_xyz_d50, to_f32,
};
use apertrust_plugin::{
    Domain, Format, ImageContext, ImageDesc, Kernel, Kind, Manifest, NotPorted, Operation, Param,
    ParamValues, Prepared, Provenance, Schema, Slot, Stage, Value,
};

/// Generated from `slang/colorin.slang`.
pub const KERNEL: Kernel = Kernel {
    name: "colorin",
    wgsl: include_str!("../generated/colorin.wgsl"),
    derivatives: false,
};

pub struct Colorin;

static MANIFEST: Manifest = Manifest {
    id: "colorin",
    version: 1,
    slot: Slot {
        stage: Stage::CameraRgb,
        order: 28.0,
    },
    domain: Domain::Scene,
    layers: false,
    differentiable: false,
    radius: 0,
    default_enabled: true,
    photo_mode_views: &[],
    provenance: Some(Provenance {
        darktable_module: "colorin",
        release: "5.6.2",
        commit: "20891f6c6f",
        sources: &["src/iop/colorin.c", "src/common/colorspaces.c"],
    }),
};

/// darktable's colour profile types (`apertrust-color`).
pub use apertrust_color::PROFILE_TYPES as PROFILES;

fn profile(name: &str) -> u32 {
    PROFILES
        .iter()
        .position(|&p| p == name)
        .expect("a profile of PROFILES") as u32
}

/// darktable `dt_iop_colorin_params_t` version 7, without the file names, which name
/// ICC profiles on disk.
static SCHEMA: Schema = Schema {
    version: 1,
    params: &[
        Param {
            name: "type",
            kind: Kind::Choice {
                default: 12,
                choices: PROFILES,
            },
        },
        Param {
            name: "intent",
            kind: Kind::Choice {
                default: 0,
                choices: &[
                    "perceptual",
                    "relative_colorimetric",
                    "saturation",
                    "absolute_colorimetric",
                ],
            },
        },
        Param {
            name: "normalize",
            kind: Kind::Choice {
                default: 0,
                choices: &GAMUT_CLIPPING,
            },
        },
        Param::flag("blue_mapping", false),
        Param {
            name: "type_work",
            kind: Kind::Choice {
                default: 4,
                choices: PROFILES,
            },
        },
    ],
};

/// darktable's D65 for its built-in RGB profiles, `D65xyY`.
const PROFILE_D65: [f64; 2] = [0.31271, 0.32902];

/// darktable's gamut clipping, `dt_iop_color_normalize_t`: the schema's `normalize`.
pub const GAMUT_CLIPPING: [&str; 5] = ["off", "srgb", "adobe_rgb", "lin_rec709", "lin_rec2020"];

/// The clipping profile's linear RGB to XYZ D50, darktable's `lmatrix`, for gamut
/// clipping `normalize`; `None` when it is off. darktable's sRGB, Adobe RGB (compatible),
/// linear Rec709 and linear Rec2020 are matrix profiles built from their primaries and
/// `D65xyY` (`colorspaces.c`); `commit_params` reads their colorants and leaves their
/// curves out, so the clamp works on linear values whatever the profile's curve.
fn clipping_profile(normalize: u32) -> Option<Mat3d> {
    let primaries = match GAMUT_CLIPPING[normalize as usize] {
        "srgb" | "lin_rec709" => SRGB_PRIMARIES,
        "adobe_rgb" => ADOBE_RGB_PRIMARIES,
        "lin_rec2020" => REC2020_PRIMARIES,
        _ => return None,
    };
    Some(profile_rgb_to_xyz_d50(PROFILE_D65, primaries))
}

/// darktable `_apply_blue_mapping`, on camera RGB: where blue is more than half of the
/// three channels' sum, `t · 0.11` moves from blue to green, with
/// `t = (z − 0.5) / 0.5 · min(1, sum / 0.5)` and `z` blue over the sum. The kernel's
/// `blue_mapping`, restated for tests.
pub fn blue_mapping(rgb: [f32; 3]) -> [f32; 3] {
    let [r, g, b] = rgb;
    let sum = r + g + b;
    if sum > 0.0 {
        let z = b / sum;
        if z > 0.5 {
            let t = (z - 0.5) / (1.0 - 0.5) * (sum / 0.5).min(1.0) * 0.11;
            return [r, g + t, b - t];
        }
    }
    rgb
}

/// Whether darktable runs blue mapping on the image,
/// `dt_image_is_matrix_correction_supported`: a raw that is not monochrome. Here a raw
/// with colour filters, since the pipeline refuses a raw without them as it opens, a
/// linear DNG among them.
fn matrix_correction_supported(image: &ImageContext) -> bool {
    image
        .camera
        .as_ref()
        .is_some_and(|camera| camera.cfa.is_some())
}

/// The input profile's RGB to XYZ D50: what `prepare` reads camera RGB through, and the
/// pipe's input profile ([`Operation::input_profile`]).
fn input_profile(name: &str, image: &ImageContext) -> Result<Mat3d, NotPorted> {
    let not_ported = |what| NotPorted {
        operation: "colorin",
        what,
    };
    match name {
        // darktable's standard matrix is its own camera table's, where Apertrust has
        // rawler's (decision 23); a DNG's embedded one is the file's, derived as darktable
        // derives it (the engine's image context). The enhanced, vendor and alternate
        // matrices are darktable's own tables', which Apertrust lacks: not ported.
        "standard_matrix" | "embedded_matrix" => {
            let matrix = image
                .camera
                .as_ref()
                .and_then(|camera| camera.xyz_to_camera.as_ref())
                .ok_or(not_ported("a raw without a colour matrix"))?;
            Ok(camera_to_xyz_d50(matrix))
        }
        "lin_rec2020" => Ok(profile_rgb_to_xyz_d50(PROFILE_D65, REC2020_PRIMARIES)),
        "lin_rec709" => Ok(profile_rgb_to_xyz_d50(PROFILE_D65, SRGB_PRIMARIES)),
        _ => Err(not_ported(
            "input profiles other than the camera matrix and linear RGB",
        )),
    }
}

/// darktable's late correction: the camera's D65 multipliers over its as-shot ones,
/// `chr->D65coeffs / chr->as_shot`, as temperature's `reload_defaults` finds them.
fn late_correction(image: &ImageContext) -> [f32; 3] {
    let Some(camera) = &image.camera else {
        return [1.0; 3];
    };
    let Some(matrix) = &camera.xyz_to_camera else {
        return [1.0; 3];
    };
    apertrust_color::late_correction(camera.white_balance.as_deref(), matrix)
}

impl Operation for Colorin {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &SCHEMA
    }

    fn kernel(&self) -> &'static Kernel {
        &KERNEL
    }

    /// darktable's `reload_defaults` for a raw: a DNG's embedded matrix where the image
    /// context has one, a linear DNG's too, else darktable's standard matrix on a colour
    /// raw (both the matrix the image context holds); linear Rec2020 for an image that is
    /// not a raw, until other images are opened.
    fn defaults(&self, image: &ImageContext) -> ParamValues {
        let mut values = SCHEMA.defaults();
        let default = match &image.camera {
            Some(camera) if camera.embedded_matrix => "embedded_matrix",
            Some(camera) if camera.cfa.is_some() => "standard_matrix",
            _ => "lin_rec2020",
        };
        values.set("type", Value::Choice(profile(default)));
        values
    }

    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, NotPorted> {
        let not_ported = |what| NotPorted {
            operation: "colorin",
            what,
        };
        if input.format != Format::Rgba {
            return Err(not_ported("images other than RGB"));
        }
        if PROFILES[params.choice("type_work") as usize] != "lin_rec2020" {
            return Err(not_ported("working spaces other than linear Rec2020"));
        }
        let to_xyz = input_profile(PROFILES[params.choice("type") as usize], image)?;
        let from_xyz = inverse_d(&profile_rgb_to_xyz_d50(PROFILE_D65, REC2020_PRIMARIES));
        // darktable `commit_params`: with gamut clipping, camera RGB to the clipping
        // profile's linear RGB (`nmatrix`), then from it to XYZ D50 (`lmatrix`), here on
        // to the working space; without, camera RGB to XYZ D50 (`cmatrix`), here on to
        // the working space. Composed in f64.
        let clipping = clipping_profile(params.choice("normalize"));
        let (matrix, clipped) = match clipping {
            Some(clipped_to_xyz) => (
                mul_d(&inverse_d(&clipped_to_xyz), &to_xyz),
                mul_d(&from_xyz, &clipped_to_xyz),
            ),
            None => (mul_d(&from_xyz, &to_xyz), [[0.0; 3]; 3]),
        };
        // darktable `process_cmatrix`: blue mapping only on a raw that is not monochrome.
        let blue_mapping = params.flag("blue_mapping") && matrix_correction_supported(image);
        // darktable's `process` takes the late correction for every input profile but
        // Lab; its blue-mapping path, `_process_cmatrix_bm`, leaves it out of the pixels.
        let correction = if input.late_correction {
            late_correction(image)
        } else {
            [1.0; 3]
        };
        let applied = if blue_mapping { [1.0; 3] } else { correction };
        // `ColorinParams` in the kernel.
        let mut bytes = Vec::with_capacity(128);
        for row in matrix.iter().chain(&clipped) {
            for value in [row[0] as f32, row[1] as f32, row[2] as f32, 0.0] {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        for value in applied.into_iter().chain([1.0]) {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for flag in [clipping.is_some(), blue_mapping, false, false] {
            bytes.extend_from_slice(&u32::from(flag).to_le_bytes());
        }
        let mut prepared = Prepared::per_pixel(input, bytes, Vec::new());
        // darktable `process`: after the correction, the image is at the camera's D65
        // reference, and its saturation level moves with it, whether or not the pixels
        // took it, as on its blue-mapping path.
        if input.late_correction {
            let output = &mut prepared.output;
            output.maximum = [0, 1, 2].map(|c| input.maximum[c] * correction[c]);
            output.white_balance = [0, 1, 2].map(|c| input.white_balance[c] * correction[c]);
            output.late_correction = false;
        }
        Ok(prepared)
    }

    /// darktable's `dt_ioppr_set_pipe_input_profile_info`, from `commit_params`: the
    /// profile `type` names, the camera's matrix for the matrix types (colorin's own
    /// `cmatrix`), the profile's RGB to XYZ D50 for the others, with or without gamut
    /// clipping. `None` where colorin renders none: a matrix type on a raw with no matrix,
    /// and the profiles not ported.
    fn input_profile(&self, params: &ParamValues, image: &ImageContext) -> Option<[[f32; 3]; 3]> {
        let to_xyz = input_profile(PROFILES[params.choice("type") as usize], image).ok()?;
        Some(to_f32(to_xyz))
    }
}

#[cfg(test)]
mod tests;
