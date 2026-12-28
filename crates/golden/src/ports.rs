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

//! darktable parameters translated into the inputs of Apertrust's kernels.
//!
//! Each function reads a module's params struct from the case's sidecar and returns
//! what the kernel needs besides the image: its uniform block after the pass header, and
//! its read-only tables, as little-endian bytes.

use anyhow::{Context, Result, bail, ensure};
use apertrust_operations::sigmoid::ColorProcessing;
use apertrust_plugin::{ImageContext, ParamValues};

use crate::cases::Case;
use crate::pfm::Image;

mod agx;
mod ashift;
mod bilat;
mod bloom;
mod channelmixerrgb;
mod colorbalancergb;
mod colorequal;
mod colorin;
mod crop;
mod exposure;
mod filmicrgb;
mod flip;
mod grain;
mod hazeremoval;
mod lens;
mod primaries;
mod rgbcurve;
mod rgblevels;
mod sigmoid;
mod soften;
#[cfg(test)]
mod tests;
mod toneequal;
mod tones;
mod vignette;

pub use agx::agx_params_v7;
pub use ashift::warp_interpolator;
pub use channelmixerrgb::{
    applied_white_balance, channel_mixer_params_v3, channel_mixer_params_v4,
    channelmixerrgb_settings, for_the_release,
};
pub use crop::{BORDER, cut_to_window, default_window_expected};

use agx::{agx_inputs, agx_prepare};
use ashift::{ASHIFT_GRADIENT, ashift_perturbed, ashift_values};
use bilat::{bilat_gradient, bilat_perturbed, bilat_settings};
use bloom::{BLOOM_GRADIENT, bloom_perturbed, bloom_settings};
use channelmixerrgb::{channelmixerrgb_gradient, channelmixerrgb_inputs, channelmixerrgb_prepare};
use colorbalancergb::{color_balance_inputs, color_balance_settings};
use colorequal::{colorequal_gradient, colorequal_perturbed, colorequal_settings};
use colorin::colorin_values;
use crop::{crop_expected, crop_values};
use exposure::exposure;
use filmicrgb::{filmicrgb_gradient, filmicrgb_perturbed, filmicrgb_settings};
use flip::flip_values;
use grain::{grain_gradient, grain_inputs, grain_prepare, grain_settings};
use hazeremoval::hazeremoval_settings;
use lens::{
    LENS_GRADIENT, lens_in_range, lens_perturbed, lens_reads_lensfun, lens_step,
    lens_synthetic_context, lens_values,
};
use primaries::{PRIMARIES_GRADIENT, primaries_inputs, primaries_settings};
use rgbcurve::{rgbcurve_gradient, rgbcurve_inputs, rgbcurve_instances, rgbcurve_prepare};
use rgblevels::{
    rgblevels_gradient, rgblevels_in_range, rgblevels_inputs, rgblevels_instances,
    rgblevels_perturbed, rgblevels_prepare,
};
use sigmoid::{sigmoid_gradient, sigmoid_inputs, sigmoid_prepare};
use soften::{SOFTEN_GRADIENT, soften_settings};
use toneequal::{TONEEQUAL_GRADIENT, toneequal_perturbed, toneequal_settings};
use tones::{tones_perturbed, tones_shifts};
use vignette::{vignette_case_settings, vignette_gradient, vignette_inputs, vignette_prepare};

#[derive(Debug, Clone, PartialEq)]
pub struct KernelInputs {
    pub params: Vec<u8>,
    pub tables: Vec<Vec<u8>>,
}

/// The kernel inputs for the case's module, or `None` if it has no port yet.
pub fn kernel_inputs(case: &Case) -> Result<Option<KernelInputs>> {
    match case.operation {
        "exposure" => exposure(case.xmp).map(Some),
        "colorbalancergb" => color_balance_inputs(&color_balance_settings(case.xmp)?).map(Some),
        "agx" => Ok(Some(agx_inputs(&agx_prepare(case.xmp)?))),
        "sigmoid" => Ok(Some(sigmoid_inputs(&sigmoid_prepare(case.xmp)?))),
        "rgbcurve" => Ok(Some(rgbcurve_inputs(&rgbcurve_prepare(case)?))),
        "rgblevels" => Ok(Some(rgblevels_inputs(&rgblevels_prepare(case)?))),
        "vignette" => Ok(Some(vignette_inputs(&vignette_prepare(case)?))),
        "grain" => Ok(Some(grain_inputs(&grain_prepare(case)?))),
        "channelmixerrgb" => Ok(Some(channelmixerrgb_inputs(&channelmixerrgb_prepare(
            case,
        )?))),
        "primaries" => primaries_inputs(&primaries_settings(case.xmp)?).map(Some),
        _ => Ok(None),
    }
}

/// The schema values of a case whose operation runs as a one-instance engine plan
/// (decision 15): the tone equalizer's, whose mask filters take whole-image passes and
/// scratch buffers, local contrast's, whose pyramid and grid do, haze removal's, whose
/// ambient light, depth and transmission do, bloom's and soften's, whose box means do,
/// filmic rgb's, whose highlight reconstruction does, and Tones', whose guide and anchors
/// do (decision 131); orientation's and rotate and perspective's and crop's, which move
/// pixels; colorin's, whose setup reads the raw's camera from the plan's image context;
/// and lens correction's, which moves pixels in two passes from the raw's corrections in
/// it.
/// `None` for the cases the harness dispatches as one kernel.
pub fn plan_values(case: &Case) -> Result<Option<ParamValues>> {
    match case.operation {
        "toneequal" => Ok(Some(apertrust_operations::toneequal::values(
            &toneequal_settings(case.xmp)?,
        ))),
        "bilat" => Ok(Some(apertrust_operations::bilat::values(&bilat_settings(
            case.xmp,
        )?))),
        "hazeremoval" => Ok(Some(apertrust_operations::hazeremoval::values(
            &hazeremoval_settings(case.xmp)?,
        ))),
        "bloom" => Ok(Some(apertrust_operations::bloom::values(&bloom_settings(
            case.xmp,
        )?))),
        "filmicrgb" => Ok(Some(apertrust_operations::filmicrgb::values(
            &filmicrgb_settings(case.xmp)?,
        ))),
        "colorequal" => Ok(Some(apertrust_operations::colorequal::values(
            &colorequal_settings(case.xmp)?,
        ))),
        "soften" => Ok(Some(apertrust_operations::soften::values(
            &soften_settings(case.xmp)?,
        ))),
        "flip" => Ok(Some(flip_values(case.xmp)?)),
        "ashift" => Ok(Some(ashift_values(case.xmp)?)),
        "crop" => Ok(Some(crop_values(case.xmp)?)),
        "colorin" => Ok(Some(colorin_values(case.xmp)?)),
        "lens" => Ok(Some(lens_values(case.xmp)?)),
        "tones" => Ok(Some(apertrust_operations::tones::values(&tones_shifts(
            case,
        )?))),
        _ => Ok(None),
    }
}

/// The schema values of each instance of a case whose sidecar holds several instances of
/// its module (decision 140), in their numbers' order, which the harness plans as the
/// engine does, one after another at the operation's slot: rgb curve's and rgb levels'.
/// `None` for every other case.
pub fn plan_instances(case: &Case) -> Result<Option<Vec<ParamValues>>> {
    match case.operation {
        "rgbcurve" => rgbcurve_instances(case),
        "rgblevels" => rgblevels_instances(case),
        _ => Ok(None),
    }
}

/// A case's expected output from darktable's renders with its module off, `input`, and on,
/// `rendered`: darktable's, but for crop's, which is `input` cut to the window once
/// `rendered` is found there (decision 128).
pub fn expected(case: &Case, input: &Image, rendered: Image) -> Result<Image> {
    if expected_from_input(case) {
        crop_expected(case, input, &rendered)
    } else {
        Ok(rendered)
    }
}

/// Whether a case's references need darktable to read the Lensfun database Apertrust's
/// build reads: a lens case whose entry renders the Lensfun method.
pub fn reads_lensfun(case: &Case) -> Result<bool> {
    match case.operation {
        "lens" => lens_reads_lensfun(case.xmp),
        _ => Ok(false),
    }
}

/// Whether a case's expected output is cut from its own input, not darktable's render:
/// crop's (decision 128), whose comparison then checks its window alone.
pub fn expected_from_input(case: &Case) -> bool {
    case.operation == "crop"
}

/// The operations whose cases `--add` puts on both sides of the whole pipeline, those
/// [`pipeline_values`] reads. Those with whole-image passes, the tone equalizer, haze
/// removal, the colour equalizer, local contrast, bloom and soften, measure an export at a
/// size (decision 15).
pub const ADDABLE: [&str; 11] = [
    "ashift",
    "crop",
    "grain",
    "vignette",
    "toneequal",
    "hazeremoval",
    "colorequal",
    "colorbalancergb",
    "bilat",
    "bloom",
    "soften",
];

/// A rotate and perspective, crop, grain, vignetting, tone equalizer, haze removal, colour
/// equalizer, colour balance rgb, local contrast, bloom or soften case's module as the
/// operation's parameter values, from its sidecar, for the whole pipeline (decisions 15
/// and 56, and the timing of `apertrust-golden export`), which adds the module to both
/// sides; any other case is refused, as is one with darktable settings of its own.
/// Grain's settings leave out its offset, which is no parameter: the harness gives the
/// operation darktable's for the render's width.
pub fn pipeline_values(case: &Case) -> Result<ParamValues> {
    use apertrust_plugin::Value;
    // Both sides render with darktable's default settings.
    ensure!(
        case.conf.is_empty(),
        "the whole pipeline adds no case with darktable settings, as {} has",
        case.name
    );
    let mut values = ParamValues::new();
    match case.operation {
        "grain" => {
            let settings = grain_settings(case)?;
            for (name, value) in [
                ("scale", settings.scale),
                ("strength", settings.strength),
                ("midtones_bias", settings.midtones_bias),
            ] {
                values.set(name, Value::Float(value));
            }
        }
        "vignette" => {
            let settings = vignette_case_settings(case)?;
            ensure!(
                settings.dithering == apertrust_operations::vignette::Dithering::Off,
                "{}: the operation does not port dithering",
                case.name
            );
            for (name, value) in [
                ("scale", settings.scale),
                ("falloff_scale", settings.falloff_scale),
                ("brightness", settings.brightness),
                ("saturation", settings.saturation),
                ("center_x", settings.center[0]),
                ("center_y", settings.center[1]),
                ("whratio", settings.whratio),
                ("shape", settings.shape),
            ] {
                values.set(name, Value::Float(value));
            }
            values.set("autoratio", Value::Bool(settings.autoratio));
            values.set("unbound", Value::Bool(settings.unbound));
            values.set("dithering", Value::Choice(0));
        }
        "ashift" | "crop" | "toneequal" | "hazeremoval" | "colorequal" | "bloom" | "soften"
        | "bilat" => {
            return plan_values(case)?.context("a plan case has its values");
        }
        "colorbalancergb" => {
            return Ok(apertrust_operations::colorbalancergb::values(
                &color_balance_settings(case.xmp)?,
            ));
        }
        other => bail!("the whole pipeline does not add {other} cases"),
    }
    Ok(values)
}

/// The image context of a case's plan over its input, `width` × `height`: for the tone
/// equalizer with its raw's camera metadata from rawler, since it measures its radius on
/// the raw's readout, as darktable's `piece->iwidth` is the pipe's input, the raw before
/// its crop, for colorin, which reads its matrix and colour filters, and for lens
/// correction, which reads its corrections, its automatic scale taking darktable's input
/// size, `width` × `height`, as darktable's `p_width` and `p_height`; haze removal reads
/// only the pipe's scale, 1 here, rotate and perspective the warp interpolator its
/// darktable settings name, and crop only the pipe's kind, an export's, besides the size,
/// darktable's input to it. No photo mode is on (`ImageContext::photo_mode`, decision
/// 124): darktable-cli renders with no module focused.
pub fn plan_context(case: &Case, width: u32, height: u32) -> Result<ImageContext> {
    let full = ImageContext {
        warp_interpolator: warp_interpolator(case),
        ..ImageContext::full(width, height)
    };
    if matches!(case.operation, "hazeremoval" | "ashift" | "crop") {
        return Ok(full);
    }
    let path = crate::render::image_file(&crate::render::images_dir()?, case.image)?;
    let raw = apertrust_raw::decode_file(&path)
        .with_context(|| format!("decoding {}", path.display()))?;
    Ok(ImageContext {
        camera: apertrust_engine::raw::image_context(&raw).camera,
        ..full
    })
}

/// The image context of a case's plan over the gradient check's synthetic sweep, `width` ×
/// `height`, which is no raw: the tone equalizer measures its radius on the sweep itself.
/// A lens case's sweep carries the corrections of its raw, which no image is read for.
pub fn synthetic_context(case: &Case, width: u32, height: u32) -> ImageContext {
    match case.operation {
        "lens" => lens_synthetic_context(case.image, width, height),
        _ => ImageContext::full(width, height),
    }
}

/// The operations among [`ADDABLE`] that move pixels: the whole pipeline then crops the
/// raw to its declared image on both sides, as at a size.
pub const MOVES_PIXELS: [&str; 2] = ["ashift", "crop"];

/// The crop case among `adds` whose window the whole pipeline cuts from darktable's
/// render without it, at `full_size` (decision 128), and the cases darktable's history
/// takes, the rest. Crop takes rotate and perspective's case beside it, a geometry
/// before it whose output darktable's crop then cuts, and no other: darktable's
/// operations after crop see its uncropped image, and its whole-image passes before crop
/// its window. At a size darktable crops, the comparison a measurement.
pub fn darktable_adds<'a>(
    adds: &[&'a Case],
    full_size: bool,
) -> Result<(Option<&'a Case>, Vec<&'a Case>)> {
    let mut crops = adds.iter().filter(|case| case.operation == "crop");
    let (Some(&crop), true) = (crops.next(), full_size) else {
        return Ok((None, adds.to_vec()));
    };
    ensure!(
        crops.next().is_none(),
        "the whole pipeline adds one crop case"
    );
    ensure!(
        adds.iter()
            .all(|case| matches!(case.operation, "crop" | "ashift")),
        "the whole pipeline adds crop with rotate and perspective alone"
    );
    let rest = adds.iter().copied().filter(|case| case.operation != "crop");
    Ok((Some(crop), rest.collect()))
}

/// [`plan_values`] with gradient parameter `index` moved by `delta`, for finite
/// differences, in the units its gradient is taken in.
pub fn perturbed_values(case: &Case, index: usize, delta: f32) -> Result<ParamValues> {
    match case.operation {
        "toneequal" => toneequal_perturbed(case.xmp, index, delta),
        "bilat" => bilat_perturbed(case.xmp, index, delta),
        "hazeremoval" => {
            // The schema's units, the kernel's.
            let mut settings = hazeremoval_settings(case.xmp)?;
            match index {
                0 => settings.strength += delta,
                1 => settings.distance += delta,
                _ => bail!("no hazeremoval gradient parameter {index}"),
            }
            Ok(apertrust_operations::hazeremoval::values(&settings))
        }
        "bloom" => bloom_perturbed(case.xmp, index, delta),
        "ashift" => ashift_perturbed(case.xmp, index, delta),
        "filmicrgb" => filmicrgb_perturbed(case.xmp, index, delta),
        "colorequal" => colorequal_perturbed(case.xmp, index, delta),
        "tones" => tones_perturbed(case, index, delta),
        "lens" => lens_perturbed(case.xmp, index, delta),
        "soften" => {
            // The schema's units: the amount in percent, which the kernel's derivative
            // entry points report.
            let mut settings = soften_settings(case.xmp)?;
            match index {
                0 => settings.amount += delta,
                _ => bail!("no soften gradient parameter {index}"),
            }
            Ok(apertrust_operations::soften::values(&settings))
        }
        operation => bail!("{operation} does not run as a plan"),
    }
}

/// A case's own step for the gradient check's finite differences, where the harness's
/// 1e-3 is too small: the tone equalizer's filtered cases, whose smallest totals the f32
/// rounding of two renders outweighs at 1e-3 EV, and which agree within 1.3e-3 at 3e-2 EV
/// (docs/ports/toneequal.md, Gradients).
pub fn gradient_step(case: &Case) -> Option<f32> {
    match case.operation {
        "toneequal" => toneequal_settings(case.xmp)
            .ok()
            .filter(|settings| settings.details != apertrust_operations::toneequal::Filter::None)
            .map(|_| 3e-2),
        // The curves' nodes move each pixel's hue, saturation or brightness by about 1e-4
        // of a pixel's value per unit, which f32 renders resolve from a step of 1e-2
        // (docs/ports/colorequal.md, Gradients).
        "colorequal" => Some(1e-2),
        // At 1e-3 the f32 rounding of the sweep's brightest levels, up to 4, puts 1.7e-2
        // into the strength's finite differences on an RTX 5060, where a float64 model's own
        // miss by 5.5e-6; at 3e-2 they pass at 1.7e-4, and at 4.7e-5 on its own image
        // (docs/ports/grain.md, Gradients).
        "grain" if case.name == "grain-agx" => Some(3e-2),
        // Lens correction with only TCA on, whose distortion fine-tune moves only the
        // chromatic aberration's knots, and on the OM-1 Mark II, whose distortion is weak
        // (docs/ports/lens.md, Gradients).
        "lens" => lens_step(case.image, case.xmp),
        _ => None,
    }
}

/// The parameters a module's gradient entry point differentiates against, in the order
/// of its gradient output (see each Slang kernel's `<module>_backward`).
pub fn gradient_parameters(case: &Case) -> &'static [&'static str] {
    match case.operation {
        "hazeremoval" => &["strength", "distance"],
        "exposure" => &["black", "exposure"],
        "colorbalancergb" => &[
            "chroma_global",
            "contrast",
            "saturation_global",
            "brilliance_global",
        ],
        "agx" => &["look_slope", "look_power", "look_saturation", "hue_mix"],
        "sigmoid" => sigmoid_gradient(case),
        "rgbcurve" => rgbcurve_gradient(case).map_or(&[], |gradient| &gradient.names),
        "rgblevels" => rgblevels_gradient(case).map_or(&[], |gradient| gradient.names),
        "vignette" => vignette_gradient(case).names,
        "grain" => grain_gradient(case).names,
        "channelmixerrgb" => channelmixerrgb_gradient(case),
        "toneequal" => &TONEEQUAL_GRADIENT,
        "primaries" => &PRIMARIES_GRADIENT,
        "bilat" => bilat_gradient(case),
        "bloom" => &BLOOM_GRADIENT,
        "filmicrgb" => filmicrgb_gradient(case),
        "colorequal" => colorequal_gradient(case),
        "soften" => &SOFTEN_GRADIENT,
        "ashift" => &ASHIFT_GRADIENT,
        "tones" => &apertrust_operations::tones::PARAMETERS,
        "lens" => &LENS_GRADIENT,
        _ => &[],
    }
}

/// Why the gradient check's loss, the sum of the output's RGB, cannot see this gradient
/// parameter on the synthetic sweep, or finite differences cannot measure it there, when
/// so: `gradient --synthetic` then skips it and says so. The case's own image still checks
/// it, and the port's GPU tests check it per pixel, as for vignette's saturation, which no
/// case names (the golden-tests skill).
pub fn sweep_blind(case: &Case, parameter: &str) -> Option<&'static str> {
    match case.operation {
        // A primary's hue or purity, not the tint's (docs/ports/primaries.md, Gradients).
        "primaries" if !parameter.starts_with("achromatic_tint") => Some(
            "grey maps to the white whatever the primaries, and the sweep is grey on average, \
             so the loss's derivative cancels",
        ),
        // The light's x without the late correction (docs/ports/channelmixerrgb.md,
        // Gradients).
        "channelmixerrgb"
            if case.name == "channelmixerrgb-from-wb-unprepared" && parameter == "x" =>
        {
            Some(
                "under a light near D50 the sweep's cyan column keeps red at the clip to 0 \
                 after the mix, so finite differences straddle the kink, where forward and \
                 reverse mode agree",
            )
        }
        // The black point at 0, the bottom of its range (docs/ports/rgblevels.md,
        // Gradients).
        "rgblevels" if case.name == "rgblevels-average" && parameter == "black" => Some(
            "black is 0, the bottom of its range, so finite differences step above it alone, \
             up to two steps, past the sweep's darkest level, 1e-3, and straddle the kink of \
             every pixel there, where forward and reverse mode agree",
        ),
        // The DNG case's distortion fine-tune, and the S5M2 case's (docs/ports/lens.md,
        // Gradients).
        "lens" if case.name == "lens-dng" && parameter == "cor_dist_ft" => Some(
            "the Q2's warp moves the sweep's pixels inwards and outwards of its ramps alike, \
             so the loss's derivative is what is left of per-pixel terms of both signs, \
             which finite differences cannot resolve",
        ),
        "lens" if case.name == "lens-panasonic-s5m2" && parameter == "cor_dist_ft" => Some(
            "the S5M2's weak pincushion moves the sweep's pixels inwards and outwards of its \
             ramps alike, so the loss's derivative is what is left of per-pixel terms of \
             both signs, which finite differences cannot resolve",
        ),
        _ => None,
    }
}

/// Whether gradient parameter `index` moved by `delta` keeps a value its operation's
/// setup accepts, so that finite differences may render it; at a bound they step into
/// the range alone (`finite_differences::probes`). Every value is in range for an
/// operation that declares none.
pub fn perturbed_in_range(case: &Case, index: usize, delta: f32) -> Result<bool> {
    match case.operation {
        "rgblevels" => rgblevels_in_range(case, index, delta),
        "lens" => lens_in_range(case.xmp, index, delta),
        _ => Ok(true),
    }
}

/// The kernel inputs with gradient parameter `index` moved by `delta`, for finite
/// differences. Each parameter is moved in the units its gradient is taken in.
pub fn perturbed_inputs(case: &Case, index: usize, delta: f32) -> Result<KernelInputs> {
    match case.operation {
        "exposure" => {
            // The params are (black, exposure) as f32, in gradient order.
            let mut inputs = exposure(case.xmp)?;
            let at = index * 4;
            ensure!(
                at + 4 <= inputs.params.len(),
                "no exposure parameter {index}"
            );
            let value = f32::from_le_bytes(inputs.params[at..at + 4].try_into()?) + delta;
            inputs.params[at..at + 4].copy_from_slice(&value.to_le_bytes());
            Ok(inputs)
        }
        "colorbalancergb" => {
            let mut settings = color_balance_settings(case.xmp)?;
            match index {
                0 => settings.chroma_global += delta,
                // The kernel gets 1 + contrast, so its derivative equals the setting's.
                1 => settings.contrast += delta,
                2 => settings.saturation_global += delta,
                3 => settings.brilliance_global += delta,
                _ => bail!("no colorbalancergb gradient parameter {index}"),
            }
            color_balance_inputs(&settings)
        }
        "agx" => {
            // Moved in the kernel's own units: the power, not darktable's brightness.
            let mut prepared = agx_prepare(case.xmp)?;
            let look = &mut prepared.look;
            match index {
                0 => look.slope += delta,
                1 => look.power += delta,
                2 => look.saturation += delta,
                3 => look.hue_mix += delta,
                _ => bail!("no agx gradient parameter {index}"),
            }
            Ok(agx_inputs(&prepared))
        }
        "sigmoid" => {
            // Moved in the kernel's own units: the powers the setup fits to darktable's
            // contrast and skew, the target white and black as fractions, the hue
            // preservation as a fraction.
            let mut prepared = sigmoid_prepare(case.xmp)?;
            let curve = &mut prepared.curve;
            match (index, prepared.color_processing) {
                (0, _) => curve.film_power += delta,
                (1, _) => curve.paper_power += delta,
                (2, _) => curve.white_target += delta,
                (3, ColorProcessing::PerChannel) => prepared.hue_preservation += delta,
                (3, ColorProcessing::RgbRatio) => curve.black_target += delta,
                _ => bail!("no sigmoid gradient parameter {index}"),
            }
            Ok(sigmoid_inputs(&prepared))
        }
        "rgbcurve" => {
            // Moved in the kernel's own units: a knot's linear x, y or tangent, or a
            // curve's end value or power, leaving the others as the setup made them.
            let mut prepared = rgbcurve_prepare(case)?;
            let slot = *prepared
                .gradient
                .get(index)
                .with_context(|| format!("no rgbcurve gradient parameter {index}"))?;
            *prepared.value_mut(slot) += delta;
            Ok(rgbcurve_inputs(&prepared))
        }
        "rgblevels" => Ok(rgblevels_inputs(&rgblevels_perturbed(case, index, delta)?)),
        "vignette" => {
            // The kernel takes darktable's parameters, in darktable's units.
            let mut prepared = vignette_prepare(case)?;
            let parameter = *prepared
                .gradient
                .get(index)
                .with_context(|| format!("no vignette gradient parameter {index}"))?;
            *prepared.value_mut(parameter) += delta;
            Ok(vignette_inputs(&prepared))
        }
        "grain" => {
            // The kernel takes darktable's parameters, in darktable's units; the noise's
            // offsets stay where the setup put them, so the scale's derivative is the
            // grain's at a fixed offset (docs/ports/grain.md, Gradients).
            let mut prepared = grain_prepare(case)?;
            let parameter = *prepared
                .gradient
                .get(index)
                .with_context(|| format!("no grain gradient parameter {index}"))?;
            *prepared.value_mut(parameter) += delta;
            Ok(grain_inputs(&prepared))
        }
        "channelmixerrgb" => {
            // The kernel takes the illuminant's chromaticity, which every illuminant
            // resolves to on the CPU.
            let mut prepared = channelmixerrgb_prepare(case)?;
            match index {
                0 => prepared.x += delta,
                1 => prepared.y += delta,
                _ => bail!("no channelmixerrgb gradient parameter {index}"),
            }
            Ok(channelmixerrgb_inputs(&prepared))
        }
        "primaries" => {
            // The kernel takes darktable's settings, in darktable's units; the matrix
            // `main` applies is built again from them, in f64.
            let mut settings = primaries_settings(case.xmp)?;
            let parameter = *apertrust_operations::primaries::DEFAULT_GRADIENT
                .get(index)
                .with_context(|| format!("no primaries gradient parameter {index}"))?;
            *settings.get_mut(parameter) += delta;
            primaries_inputs(&settings)
        }
        operation => bail!("{operation} has no gradient port"),
    }
}

fn words(bytes: &[u8]) -> Vec<[u8; 4]> {
    bytes.as_chunks::<4>().0.to_vec()
}
