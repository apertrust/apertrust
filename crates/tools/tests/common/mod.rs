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

//! The bench the tools' invariant tests share: the GPU, a colour raw's image context,
//! the synthetic images (`docs/tools/README.md`, Test images) and a small raw, a bench
//! rendering edits through one pipeline as the session does, and the jump between two
//! frames. Each test file includes it with `mod common;` and defines its own [`Measure`],
//! what its rows read.

use std::sync::OnceLock;

use apertrust_color::{Illuminant, WorkingProfile};
use apertrust_engine::compute::GpuImage;
use apertrust_engine::edit::{self, Edit};
use apertrust_engine::gpu::{GpuContext, GpuOptions};
use apertrust_engine::pipeline::{self, Instance, Limits, Pipe, Pipeline};
use apertrust_engine::raw_histogram;
use apertrust_operations::OPERATIONS;
use apertrust_plugin::{Camera, ImageContext, Pattern, Value};
use apertrust_tools::processing::exposure;
use apertrust_tools::{Base, ControlKind, ControlValue, ProcessingTool, TOOLS};
use golden::{delta_e, synthetic};

pub fn gpu() -> &'static GpuContext {
    static GPU: OnceLock<GpuContext> = OnceLock::new();
    GPU.get_or_init(|| {
        pollster::block_on(GpuContext::new(&GpuOptions::default()))
            .expect("a GPU adapter, hardware or software")
    })
}

pub fn profile() -> &'static WorkingProfile {
    static PROFILE: OnceLock<WorkingProfile> = OnceLock::new();
    PROFILE.get_or_init(WorkingProfile::linear_rec2020)
}

/// A reading of `temperature`'s `chroma_grid` (decision 156) of `cells` cells, all of their
/// weight in the bin holding `(u, v)`, `ln(G/R)` and `ln(G/B)`: White Balance's and Colour
/// calibration's auto adjust read it.
pub fn chroma_grid_at(u: f64, v: f64, cells: u64) -> apertrust_plugin::ReadoutValue {
    let (bins, low, step) = (128, -1.0, 1.0 / 32.0);
    let bin = |x: f64| ((x - low) / step).floor() as usize;
    let mut counts = vec![0; bins * bins];
    counts[bin(v) * bins + bin(u)] = 16 * cells as u32;
    apertrust_plugin::ReadoutValue::Grid(apertrust_plugin::Grid {
        range: [-1.0, 3.0],
        size: [bins as u32; 2],
        counts,
        cells,
    })
}

/// A colour raw's image context, `width` by `height` after its crop, with this exposure
/// bias.
pub fn raw_context(width: u32, height: u32, bias: f32) -> ImageContext {
    ImageContext {
        camera: Some(Camera {
            make: String::new(),
            model: String::new(),
            alias: String::new(),
            width,
            height,
            cfa: Some(Pattern {
                width: 2,
                height: 2,
                values: vec![0, 1, 1, 2],
            }),
            black: Pattern {
                width: 1,
                height: 1,
                values: vec![0.0],
            },
            white: 4000.0,
            white_balance: Some(vec![2.0, 1.0, 1.5]),
            xyz_to_camera: Some([
                [3.2406, -1.5372, -0.4986],
                [-0.9689, 1.8758, 0.0415],
                [0.0557, -0.2040, 1.0570],
            ]),
            embedded_matrix: false,
            crop: [0, 0, width, height],
            declared: [0, 0, width, height],
            exposure_bias: bias,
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
        }),
        ..ImageContext::full(width, height)
    }
}

/// The photo a row's edit sets its controls on, where its tool lists each choice's
/// options alike on every photo (decision 30): a colour raw's context, which only a
/// choice reads.
pub fn photo() -> ImageContext {
    raw_context(84, 62, 0.0)
}

/// An image already in the working space, as demosaic leaves one.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[f32; 4]>,
}

impl Picture {
    /// `pixels` in one row, over a colour raw's image context with this exposure bias.
    pub fn row(pixels: Vec<[f32; 4]>, bias: f32) -> (Picture, ImageContext) {
        let width = pixels.len() as u32;
        let picture = Picture {
            width,
            height: 1,
            pixels,
        };
        (picture, raw_context(width, 1, bias))
    }
}

pub fn grey(v: f32) -> [f32; 4] {
    [v, v, v, 1.0]
}

/// How many greys the ramp steps through: one per 1/16 EV from 2⁻¹⁶ to 2⁴.
pub const RAMP_STEPS: usize = 16 * 20 + 1;

/// `steps` neutral greys one per 1/16 EV from 2⁻¹⁶, in order.
fn greys(steps: usize) -> impl Iterator<Item = [f32; 4]> {
    (0..steps).map(|i| grey((-16.0 + i as f32 / 16.0).exp2()))
}

/// The ramp (`docs/tools/README.md`, Test images): neutral greys one per 1/16 EV from
/// 2⁻¹⁶ to 2⁴, [`RAMP_STEPS`] of them, then the greys `then`, which each test file
/// chooses. One row.
pub fn ramp(then: &[f32], bias: f32) -> (Picture, ImageContext) {
    let mut pixels: Vec<[f32; 4]> = greys(RAMP_STEPS).collect();
    pixels.extend(then.iter().map(|&v| grey(v)));
    Picture::row(pixels, bias)
}

/// The extended ramp: neutral greys one per 1/16 EV from 2⁻¹⁶ to 2⁶, in order.
pub fn extended_ramp(bias: f32) -> (Picture, ImageContext) {
    Picture::row(greys(16 * 22 + 1).collect(), bias)
}

/// One of the golden harness's synthetic images, over a colour raw's image context with
/// this exposure bias.
fn synthetic_picture(image: golden::pfm::Image, bias: f32) -> (Picture, ImageContext) {
    let (width, height) = (image.width as u32, image.height as u32);
    let pixels = image
        .pixels
        .iter()
        .map(|&[r, g, b]| [r, g, b, 1.0])
        .collect();
    (
        Picture {
            width,
            height,
            pixels,
        },
        raw_context(width, height, bias),
    )
}

/// The golden harness's sweep: 360 hues across, 23 saturations from neutral to beyond the
/// gamut within each of 8 levels from 0.001 to 4 down.
pub fn sweep(bias: f32) -> (Picture, ImageContext) {
    synthetic_picture(synthetic::sweep(), bias)
}

/// The step chart (`synthetic::step_chart`): 25 flat grey patches ½ EV apart, from −8 to
/// +4 EV around 0.18, each read over its central quarter (`synthetic::step_centre`).
pub fn step_chart(bias: f32) -> (Picture, ImageContext) {
    synthetic_picture(synthetic::step_chart(), bias)
}

/// The edge (`synthetic::edge`): a flat dark area beside a flat bright one, 8 EV apart,
/// the dark one `dark_share` of the frame.
pub fn edge(dark_share: f32, bias: f32) -> (Picture, ImageContext) {
    synthetic_picture(synthetic::edge(dark_share), bias)
}

/// The textured patches (`synthetic::textured_patches`): a flat grey over 90 % of the
/// frame, with two patches of noise, 8 EV above it and 8 EV below.
pub fn textured_patches(bias: f32) -> (Picture, ImageContext) {
    synthetic_picture(synthetic::textured_patches(), bias)
}

/// A small Bayer raw, 96×72 photosites with its declared image inside: a colour gradient
/// with a corner that clips, through the whole pipeline from its mosaic.
pub fn small_raw(bias: f32) -> (Vec<u16>, ImageContext) {
    let (width, height) = (96, 72);
    let mosaic = (0..width * height)
        .map(|i| {
            let (x, y) = (i % width, i / width);
            let c = [0, 1, 1, 2][((y % 2) * 2 + x % 2) as usize] as f32;
            let level =
                0.1 + 0.6 * x as f32 / width as f32 + 0.1 * c + 0.2 * y as f32 / height as f32;
            (level.min(1.0) * 4000.0).round() as u16
        })
        .collect();
    let mut image = raw_context(84, 62, bias);
    let camera = image.camera.as_mut().unwrap();
    (camera.width, camera.height) = (width, height);
    camera.crop = [2, 2, 92, 68];
    camera.declared = [6, 4, 84, 62];
    (mosaic, image)
}

/// Operations a synthetic image, already demosaiced and in the working space, skips.
/// Colour Calibration it runs, adapting from D50 ([`Bench::keep`]).
pub const BEFORE_THE_WORKING_SPACE: [&str; 5] = [
    "rawprepare",
    "temperature",
    "highlights",
    "demosaic",
    "colorin",
];

pub fn id(instance: &Instance) -> &'static str {
    instance.operation.manifest().id
}

/// What one render gave: its operations with their cache keys, and the output, with its
/// size, width and height.
pub struct Rendered {
    plan: Vec<(&'static str, u64)>,
    pub pixels: Vec<[f32; 4]>,
    pub size: [u32; 2],
}

/// What a row reads, as each test file defines it.
pub trait Measure {
    /// Keeps those of `instances`, in pipeline order, this measure plans: `synthetic` when
    /// the input is a synthetic image in the working space rather than a mosaic.
    fn keep(self, instances: &mut Vec<Instance<'static>>, synthetic: bool);
}

/// An image on the GPU and the one pipeline rendered over it, updated for every plan as
/// the session updates its own: in place for a plan of the same shape, rebuilt keeping
/// its kernels and the cache points that still hold for another.
pub struct Bench {
    pub image: ImageContext,
    input: GpuImage,
    /// Whether the input is a synthetic image in the working space rather than a mosaic.
    synthetic: bool,
    pub pipe: Pipe,
    pipeline: Option<Pipeline>,
}

impl Bench {
    pub fn picture(picture: &Picture, image: ImageContext, pipe: Pipe) -> Bench {
        let input =
            GpuImage::upload(gpu(), picture.width, picture.height, &picture.pixels).unwrap();
        Bench::new(image, input, true, pipe)
    }

    pub fn mosaic(mosaic: &[u16], image: ImageContext, pipe: Pipe) -> Bench {
        let camera = image.camera.as_ref().unwrap();
        let input = GpuImage::upload_mosaic(gpu(), camera.width, camera.height, mosaic).unwrap();
        Bench::new(image, input, false, pipe)
    }

    pub fn new(image: ImageContext, input: GpuImage, synthetic: bool, pipe: Pipe) -> Bench {
        Bench {
            image,
            input,
            synthetic,
            pipe,
            pipeline: None,
        }
    }

    /// `edit`'s instances (`edit::instances`), as this bench plans them for `measure`.
    pub fn instances(&self, edit: &Edit, measure: impl Measure) -> Vec<Instance<'static>> {
        let all = edit::instances(edit, OPERATIONS, TOOLS, &self.image)
            .all()
            .expect("the edit binds");
        self.keep(all, measure)
    }

    /// `instances` in pipeline order, those `measure` plans. A synthetic image is already
    /// white balanced, so colour calibration adapts it from the pipeline's own illuminant,
    /// D50, unless an edit sets one: the camera's, a raw's default (decision 27), would
    /// balance it a second time.
    pub fn keep(
        &self,
        mut instances: Vec<Instance<'static>>,
        measure: impl Measure,
    ) -> Vec<Instance<'static>> {
        instances.sort_by(|a, b| a.slot().pipeline_order(&b.slot()));
        if self.synthetic {
            for instance in &mut instances {
                if id(instance) == "channelmixerrgb" && instance.params.get("illuminant").is_none()
                {
                    instance.params.set(
                        "illuminant",
                        Value::Choice(Illuminant::Pipe.to_darktable() as u32),
                    );
                }
            }
        }
        measure.keep(&mut instances, self.synthetic);
        instances
    }

    pub fn render(&mut self, instances: &[Instance]) -> Rendered {
        // The raw's histogram where an instance reads it, as the session and an export
        // count it before they plan (decision 87).
        if !self.synthetic {
            let counted = raw_histogram::fill(gpu(), instances, &mut self.image, &self.input);
            pollster::block_on(counted).unwrap();
        }
        let plan = pipeline::plan(
            instances,
            &self.image,
            self.input.desc(),
            self.pipe,
            &Limits::of(gpu()),
        )
        .unwrap();
        let ids: Vec<(&'static str, u64)> =
            plan.operations.iter().map(|op| (op.id, op.key)).collect();
        let mut pipeline = match self.pipeline.take() {
            Some(pipeline) => pollster::block_on(pipeline.update(gpu(), plan)),
            None => pollster::block_on(Pipeline::new(gpu(), plan, self.input.clone())),
        }
        .unwrap();
        pipeline.render(gpu()).unwrap();
        let output = pipeline.output();
        let desc = output.desc();
        let pixels = output.download(gpu()).unwrap();
        self.pipeline = Some(pipeline);
        Rendered {
            plan: ids,
            pixels,
            size: [desc.width, desc.height],
        }
    }

    pub fn edit(&mut self, edit: &Edit, measure: impl Measure) -> Rendered {
        let instances = self.instances(edit, measure);
        self.render(&instances)
    }
}

/// Whether two renders are byte for byte the same, with the same operations and keys.
pub fn exact(a: &Rendered, b: &Rendered) -> bool {
    a.plan == b.plan && same_pixels(a, b)
}

pub fn same_pixels(a: &Rendered, b: &Rendered) -> bool {
    a.pixels.len() == b.pixels.len()
        && a.pixels
            .iter()
            .zip(&b.pixels)
            .all(|(x, y)| x.map(f32::to_bits) == y.map(f32::to_bits))
}

/// The jump between two frames in the output profile, sRGB by default, as the exit
/// test measures them: CIEDE2000 per pixel, its mean, the pixels over 1.0, its max.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Jump {
    pub pixels: usize,
    pub mean: f64,
    pub over_one: usize,
    pub max: f64,
}

impl Jump {
    pub fn share_over_one(&self) -> f64 {
        self.over_one as f64 / self.pixels.max(1) as f64
    }
}

impl std::fmt::Display for Jump {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "ΔE2000 mean {:.4}, max {:.3}, {:.3}% over 1.0, over {} pixels",
            self.mean,
            self.max,
            100.0 * self.share_over_one(),
            self.pixels
        )
    }
}

/// The jump from `before` to `after` over the pixels `keep` takes, both sRGB clipped to
/// 0 to 1, on every core.
pub fn jump(before: &[[f32; 4]], after: &[[f32; 4]], keep: impl Fn(usize) -> bool + Sync) -> Jump {
    assert_eq!(before.len(), after.len());
    let lab = |p: [f32; 4]| delta_e::srgb_to_lab([0, 1, 2].map(|c| p[c].clamp(0.0, 1.0)));
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    let chunk = before.len().div_ceil(threads).max(1);
    let parts: Vec<(usize, f64, usize, f64)> = std::thread::scope(|scope| {
        let keep = &keep;
        let handles: Vec<_> = (0..before.len())
            .step_by(chunk)
            .map(|start| {
                scope.spawn(move || {
                    let mut part = (0, 0.0, 0, 0.0_f64);
                    for i in start..(start + chunk).min(before.len()) {
                        if !keep(i) {
                            continue;
                        }
                        let difference = delta_e::ciede2000(lab(before[i]), lab(after[i]));
                        part.0 += 1;
                        part.1 += difference;
                        part.2 += usize::from(difference > 1.0);
                        part.3 = part.3.max(difference);
                    }
                    part
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let pixels = parts.iter().map(|p| p.0).sum();
    Jump {
        pixels,
        mean: parts.iter().map(|p| p.1).sum::<f64>() / pixels.max(1) as f64,
        over_one: parts.iter().map(|p| p.2).sum(),
        max: parts.iter().map(|p| p.3).fold(0.0, f64::max),
    }
}

/// What the exposure operation takes off the exposure on `image` at its defaults: the
/// camera's bias less the exposure a highlight-preserving mode held back, both
/// compensated where the operation's defaults compensate them.
pub fn exposure_taken_off(image: &ImageContext) -> f32 {
    let base = Base::new(OPERATIONS, image);
    exposure::taken_off(
        image,
        base.flag("exposure", "compensate_exposure_bias"),
        base.flag("exposure", "compensate_hilite_pres"),
    )
}

/// The factor darktable's exposure scales its untouched output by at `value` on
/// `image`: (w₀ − b₀) / (w − b₀), w = 2^−(e − β) the white each renders and b₀ the
/// photo's black (`src/iop/exposure.c`, `commit_params`).
pub fn darktable_factor(image: &ImageContext, value: f32) -> f64 {
    let base = Base::new(OPERATIONS, image);
    let bias = exposure_taken_off(image);
    let black = f64::from(base.float("exposure", "black"));
    let white = |e: f32| f64::from(exposure::rendered_white(e, bias));
    (white(base.float("exposure", "exposure")) - black) / (white(value) - black)
}

/// The tool with each control it can move set off its default, one by one, on a colour
/// raw: a number at the end of its range farther from its default, a choice at its first
/// other ported option, a toggle flipped. A value the photo or the others refuse is left
/// out; at least one moves. What the switched and the on-by-default off rows turn off.
pub fn moved(tool: &dyn ProcessingTool) -> Edit {
    let image = photo();
    let mut edit = Edit::default();
    for control in tool.definition().controls {
        let value = match control.kind {
            ControlKind::Number {
                min, max, default, ..
            } => ControlValue::Number(if max - default >= default - min {
                max
            } else {
                min
            }),
            ControlKind::Choice {
                options,
                default,
                unported,
            } => match (0..options.len() as u32)
                .find(|&i| i != default && !unported.contains(&options[i as usize]))
            {
                Some(other) => ControlValue::Choice(other),
                None => continue,
            },
            ControlKind::Bool { default } => ControlValue::Bool(!default),
            ControlKind::Points { .. } | ControlKind::Text { .. } => continue,
        };
        let _ = edit.set_control(
            tool,
            control.id,
            value,
            &image,
            &Base::new(OPERATIONS, &image),
        );
    }
    let id = tool.definition().tool.id;
    let held = edit.tool(id).cloned().unwrap_or_default();
    assert!(held.values().next().is_some(), "no value of {id} moved");
    edit
}

/// The operations `instances` plan on `image` read from `input` through the export, with
/// their cache keys: what the off rows compare on every corpus raw.
pub fn keys(
    instances: &[Instance],
    image: &ImageContext,
    input: &GpuImage,
) -> Vec<(&'static str, u64)> {
    pipeline::plan(instances, image, input.desc(), Pipe::Export, &Limits::NONE)
        .unwrap()
        .operations
        .iter()
        .map(|op| (op.id, op.key))
        .collect()
}
