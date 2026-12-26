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

//! Tones' kernel against its Rust CPU reference (decision 131; `docs/testing.md`,
//! Operations of Apertrust's own): the guide and the anchors the radix select finds, and
//! the output within 1e-4 relative on each channel, of 1e-6 at least, each slider alone
//! at its range's ends and the 16 corners, on synthetic scenes, the sweep and the step
//! chart, edge and textured patches the invariants read. CI runs them on software GPUs;
//! the 90D's needs the raw corpus.

use std::sync::OnceLock;

use apertrust_engine::compute::GpuImage;
use apertrust_engine::gpu::{GpuContext, GpuOptions};
use apertrust_engine::pipeline::{self, Instance, Limits, Pipe, Pipeline};
use apertrust_operations::tones::{self, Shifts, reference, response};
use apertrust_plugin::{
    Binding, ImageContext, ImageDesc, Kernel, Manifest, Operation, ParamValues, PassKind,
    PrepareError, Prepared, Resource, Schema,
};

/// The relative error each channel must stay within (`docs/tools/tones.md`, Invariants).
const TOLERANCE: f32 = 1e-4;

fn gpu() -> &'static GpuContext {
    static GPU: OnceLock<GpuContext> = OnceLock::new();
    GPU.get_or_init(|| {
        pollster::block_on(GpuContext::new(&GpuOptions::default()))
            .expect("a GPU adapter, hardware or software")
    })
}

/// `operation` alone over `pixels`, `width` × `height`, the export pipe at full
/// resolution: the one-instance plan the golden harness runs.
fn render(
    operation: &'static dyn Operation,
    shifts: &Shifts,
    pixels: &[[f32; 4]],
    width: u32,
    height: u32,
) -> Vec<[f32; 4]> {
    let gpu = gpu();
    let instances = [Instance {
        operation,
        params: tones::values(shifts),
        number: 0,
        second_slot: false,
    }];
    let plan = pipeline::plan(
        &instances,
        &ImageContext::full(width, height),
        ImageDesc::rgba(width, height),
        Pipe::Export,
        &Limits::of(gpu),
    )
    .unwrap();
    let input = GpuImage::upload(gpu, width, height, pixels).unwrap();
    let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, input)).unwrap();
    pipeline.render(gpu).unwrap();
    pipeline.output().download(gpu).unwrap()
}

/// The shifts every output test renders: none, each slider alone at both ends of its
/// range, and the 16 corners.
fn every_shift() -> Vec<Shifts> {
    let r = response::RANGES;
    let mut all = vec![Shifts::default()];
    for (i, end) in r.to_array().into_iter().enumerate() {
        for sign in [-1.0, 1.0] {
            let mut alone = [0.0; 4];
            alone[i] = sign * end;
            all.push(shifts(alone));
        }
    }
    all.extend(response::corners());
    all
}

fn shifts([highlights, shadows, whites, blacks]: [f32; 4]) -> Shifts {
    Shifts {
        highlights,
        shadows,
        whites,
        blacks,
    }
}

/// The largest relative error of `got` against `want` on any channel, with its pixel.
fn worst(got: &[[f32; 4]], want: &[[f32; 4]]) -> (f32, usize) {
    assert_eq!(got.len(), want.len());
    let mut worst = (0.0f32, 0);
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        for c in 0..4 {
            let error = (g[c] - w[c]).abs() / w[c].abs().max(1e-6);
            assert!(
                error.is_finite(),
                "pixel {i}, channel {c}: {} against {}",
                g[c],
                w[c]
            );
            if error > worst.0 {
                worst = (error, i);
            }
        }
    }
    worst
}

/// Holds the kernel to the reference over `pixels` for every shift, and reports the
/// largest error.
fn matches_the_reference(name: &str, pixels: &[[f32; 4]], width: u32, height: u32) {
    let mut largest = 0.0f32;
    for shifts in every_shift() {
        let got = render(&tones::Tones, &shifts, pixels, width, height);
        let want = reference::render(pixels, width as usize, height as usize, &shifts);
        let (error, at) = worst(&got, &want);
        assert!(
            error <= TOLERANCE,
            "{name}, {shifts:?}: pixel {at} is {:?}, the reference's {:?}",
            got[at],
            want[at]
        );
        largest = largest.max(error);
    }
    eprintln!("{name}: the kernel within {largest:.2e} relative of the reference");
}

/// A scene in linear Rec2020, `width` × `height`: a smooth field of log₂ Y over about 16
/// EV, a few flat regions, coloured, out-of-gamut and black pixels, and alpha varying.
fn scene(width: u32, height: u32) -> Vec<[f32; 4]> {
    let (w, h) = (width as f32, height as f32);
    (0..height)
        .flat_map(|y| (0..width).map(move |x| (x as f32, y as f32)))
        .enumerate()
        .map(|(i, (x, y))| {
            let (u, v) = (x / w, y / h);
            let ev = if u > 0.7 && v < 0.3 {
                // A flat bright window, many cells of one value.
                2.0
            } else if u < 0.2 && v > 0.75 {
                -9.0
            } else {
                -12.0 + 14.0 * u + 3.0 * (6.0 * v).sin() + 0.8 * (37.0 * u * v).cos()
            };
            let y = ev.exp2();
            let rgb = match i % 5 {
                0 => [y, y, y],
                1 => [1.4 * y, y, 0.6 * y],
                2 => [0.5 * y, 1.1 * y, 1.3 * y],
                3 => [1.2 * y, -0.02 * y, 0.9 * y],
                _ if i % 97 == 0 => [0.0; 3],
                _ => [y, 0.8 * y, 0.7 * y],
            };
            [rgb[0], rgb[1], rgb[2], (i % 7) as f32 / 6.0]
        })
        .collect()
}

#[test]
fn the_kernel_matches_its_cpu_reference() {
    // A grid larger than the image and one smaller: the area weights both ways.
    for [width, height] in [[360, 184], [1024, 683], [2100, 900]] {
        let pixels = scene(width, height);
        matches_the_reference(&format!("{width}×{height}"), &pixels, width, height);
    }
}

/// A synthetic image as the pipeline takes it, alpha 1.
fn matches_the_reference_on(name: &str, image: &golden::pfm::Image) {
    let pixels: Vec<[f32; 4]> = image
        .pixels
        .iter()
        .map(|&[r, g, b]| [r, g, b, 1.0])
        .collect();
    let (width, height) = (image.width as u32, image.height as u32);
    matches_the_reference(name, &pixels, width, height);
}

#[test]
fn the_kernel_matches_its_cpu_reference_on_the_sweep() {
    matches_the_reference_on("the sweep", &golden::synthetic::sweep());
}

/// The synthetic images Tones' invariants read (`docs/tools/tones.md`, Invariants): the
/// step chart, the edge in both versions and the textured patches.
#[test]
fn the_kernel_matches_its_cpu_reference_on_the_invariants_images() {
    use golden::synthetic::{edge, step_chart, textured_patches};
    matches_the_reference_on("the step chart", &step_chart());
    for share in [0.4, 0.6] {
        matches_the_reference_on(&format!("the edge, {share} dark"), &edge(share));
    }
    matches_the_reference_on("the textured patches", &textured_patches());
}

#[test]
#[ignore = "needs the raw corpus (tools/fetch-raw-corpus.sh)"]
fn the_kernel_matches_its_cpu_reference_on_the_90d() {
    let path = golden::render::corpus_dir()
        .unwrap()
        .join("Canon/EOS 90D/Canon-90D-RAW-ISO-100.CR3");
    let raw = apertrust_raw::decode_file(&path).unwrap();
    let slot = tones::Tones.manifest().slot;
    let (_, developed) = golden::render::developed_before(gpu(), &raw, &slot)
        .unwrap()
        .expect("the 90D is a colour mosaic");
    let ImageDesc { width, height, .. } = developed.desc;
    matches_the_reference("90D", &developed.pixels, width, height);
}

/// Tones with `main` replaced by `probe`, appended to its WGSL: each pixel of the output,
/// one cell of the guide, gets that cell's value and the three anchors the radix select
/// left in `state`, median, top and floor. The image must be the grid's size, 1,024 on its
/// long edge. Only these tests plan it.
struct Probe;

const PROBE: &str = r"
@compute
@workgroup_size(16, 16, 1)
fn probe(@builtin(global_invocation_id) id : vec3<u32>)
{
    let width = params_0.pass_0.width_0;
    if (id.x >= width || id.y >= params_0.pass_0.height_0) {
        return;
    }
    let i = id.y * width + id.x;
    output_0[i] = vec4<f32>(guide_1[i], bitcast<f32>(state_0[4u]), bitcast<f32>(state_0[5u]),
        bitcast<f32>(state_0[6u]));
}
";

fn probe_kernel() -> &'static Kernel {
    static KERNEL: OnceLock<Kernel> = OnceLock::new();
    KERNEL.get_or_init(|| Kernel {
        name: "tones_probe",
        wgsl: format!("{}{PROBE}", tones::KERNEL.wgsl).leak(),
        derivatives: true,
    })
}

impl Operation for Probe {
    fn manifest(&self) -> &'static Manifest {
        tones::Tones.manifest()
    }

    fn schema(&self) -> &'static Schema {
        tones::Tones.schema()
    }

    fn kernel(&self) -> &'static Kernel {
        probe_kernel()
    }

    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let mut prepared = tones::Tones.prepare(params, image, input)?;
        let main = prepared.passes.last_mut().expect("main");
        assert_eq!((main.entry_point, main.kind), ("main", PassKind::PerPixel));
        main.entry_point = "probe";
        main.bindings = [
            (2, Resource::Uniforms),
            (1, Resource::Output),
            (15, Resource::Scratch(5)),
            (17, Resource::Scratch(7)),
        ]
        .map(|(binding, resource)| Binding::new(binding, resource))
        .into();
        Ok(prepared)
    }
}

/// The radix select finds exactly the cells the reference's sort does among the GPU's own
/// guide, bit for bit; and that guide is the reference's up to the filter's rounding.
#[test]
fn the_anchors_are_the_guides_exact_percentiles() {
    for [width, height] in [[1024, 683], [683, 1024]] {
        let pixels = scene(width, height);
        let probed = render(&Probe, &Shifts::default(), &pixels, width, height);
        let size = [width as usize, height as usize];
        assert_eq!(tones::grid_size([width, height]), [width, height]);
        let guide = reference::Guide {
            size,
            cells: probed.iter().map(|p| p[0]).collect(),
        };
        let found = probed[0];
        let exact = reference::anchors(&guide).map(|anchor| anchor.value);
        assert_eq!(
            [found[1], found[2], found[3]].map(f32::to_bits),
            exact.map(f32::to_bits),
            "{width}×{height}: the radix select's anchors"
        );
        // The EIGF's recursive Gaussian walks the columns and the rows and carries the
        // rounding of a line's brightest cells along it in absolute terms, so a cell many
        // stops darker than its lines' brightest takes it as a larger share of its own
        // value: hold each cell to the tolerance of its own value plus two units in the
        // last place of the brightest cell of its row and its column.
        let want = reference::guide(&pixels, size[0], size[1]);
        let [w, h] = size;
        let row_max: Vec<f32> = (0..h)
            .map(|y| {
                want.cells[y * w..(y + 1) * w]
                    .iter()
                    .copied()
                    .fold(0.0, f32::max)
            })
            .collect();
        let column_max: Vec<f32> = (0..w)
            .map(|x| (0..h).map(|y| want.cells[y * w + x]).fold(0.0, f32::max))
            .collect();
        let (mut relative, mut absolute) = (0.0f32, 0.0f32);
        for (i, (&got, &want)) in guide.cells.iter().zip(&want.cells).enumerate() {
            let gap = (got - want).abs();
            let brightest = row_max[i / w].max(column_max[i % w]);
            relative = relative.max(gap / want);
            absolute = absolute.max((gap - TOLERANCE * want).max(0.0) / brightest);
        }
        eprintln!(
            "{width}×{height}: the guide within {relative:.2e} relative of the reference, \
             {absolute:.2e} of its lines' brightest past the tolerance"
        );
        assert!(
            absolute <= 2.0 * f32::EPSILON,
            "{absolute:.2e} of its lines' brightest"
        );
    }
}

/// Tones with `main` replaced by `grid_probe`, appended to its WGSL: the output pixel at
/// place k of the whole image, row by row, gets the grid's cell k and the guide's, where
/// there is one, and the median and the floor the radix select left in `state`, so an
/// export of it holds the whole grid whatever its tiles. The image must have at least as
/// many pixels as the grid has cells. Only these tests plan it.
struct GridProbe;

const GRID_PROBE: &str = r"
@compute
@workgroup_size(16, 16, 1)
fn grid_probe(@builtin(global_invocation_id) id : vec3<u32>)
{
    let header = params_0.pass_0;
    if (id.x >= header.width_0 || id.y >= header.height_0) {
        return;
    }
    let g = params_0.guide_0;
    let k = (header.origin_y_0 + id.y) * g.width_1 + header.origin_x_0 + id.x;
    var cell = 0.0;
    var guide = 0.0;
    if (k < g.grid_width_0 * g.grid_height_0) {
        cell = cells_0[k];
        guide = guide_1[k];
    }
    output_0[id.y * header.width_0 + id.x] = vec4<f32>(cell, guide, bitcast<f32>(state_0[4u]),
        bitcast<f32>(state_0[6u]));
}
";

fn grid_probe_kernel() -> &'static Kernel {
    static KERNEL: OnceLock<Kernel> = OnceLock::new();
    KERNEL.get_or_init(|| Kernel {
        name: "tones_grid_probe",
        wgsl: format!("{}{GRID_PROBE}", tones::KERNEL.wgsl).leak(),
        derivatives: true,
    })
}

impl Operation for GridProbe {
    fn manifest(&self) -> &'static Manifest {
        tones::Tones.manifest()
    }

    fn schema(&self) -> &'static Schema {
        tones::Tones.schema()
    }

    fn kernel(&self) -> &'static Kernel {
        grid_probe_kernel()
    }

    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let mut prepared = tones::Tones.prepare(params, image, input)?;
        let main = prepared.passes.last_mut().expect("main");
        assert_eq!((main.entry_point, main.kind), ("main", PassKind::PerPixel));
        main.entry_point = "grid_probe";
        main.bindings = [
            (2, Resource::Uniforms),
            (1, Resource::Output),
            (10, Resource::Scratch(0)),
            (15, Resource::Scratch(5)),
            (17, Resource::Scratch(7)),
        ]
        .map(|(binding, resource)| Binding::new(binding, resource))
        .into();
        Ok(prepared)
    }

    fn tiles_whole_image_passes(&self, params: &ParamValues) -> bool {
        tones::Tones.tiles_whole_image_passes(params)
    }

    fn first_round_overlap(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> u32 {
        tones::Tones.first_round_overlap(params, image, input)
    }
}

/// An export's first round of tiles builds Tones' grid bit for bit as the untiled export
/// does (decision 15), and so its guide and anchors: over tiles that cut its cells and
/// tiles on their edges, of cells two pixels wide and of wider ones, upright and turned
/// by orientation, which runs whole ahead of the tiles so that Tones is not the first
/// operation, which an export runs whole.
#[test]
fn a_tiled_export_builds_the_grid_bit_for_bit() {
    use apertrust_engine::export::{Tiling, export};
    use apertrust_operations::flip::Flip;
    use apertrust_plugin::Value;

    let gpu = gpu();
    // A source, the orientation, and the tiles of the image Tones sees: cells exactly two
    // pixels wide and high, and about 2.05, spanning three or four pixels; tiles on the
    // cells' edges and across them, 343 and 245 with edges where a cell of four pixels
    // starts at a tile's last, which only the whole overlap gives that tile.
    let cases = [
        (
            [2048, 1366],
            "flip_horizontally",
            vec![[256, 256], [255, 333]],
        ),
        (
            [2100, 900],
            "flip_horizontally",
            vec![[300, 200], [343, 245]],
        ),
        ([2100, 900], "rotate_cw_90", vec![[200, 300], [245, 343]]),
    ];
    for (size, orientation, tilings) in cases {
        let [width, height] = size;
        let pixels = scene(width, height);
        let choice = orientation_choice(orientation).expect("an orientation");
        let mut flip = ParamValues::new();
        flip.set("orientation", Value::Choice(choice));
        let instances = [
            Instance {
                operation: &Flip,
                params: Flip.schema().resolve(&flip).unwrap(),
                number: 0,
                second_slot: false,
            },
            Instance {
                operation: &GridProbe,
                params: tones::values(&Shifts::default()),
                number: 0,
                second_slot: false,
            },
        ];
        let image = ImageContext::full(width, height);
        let exported = |tiling| {
            let input = GpuImage::upload(gpu, width, height, &pixels).unwrap();
            pollster::block_on(export(gpu, &instances, &image, input, tiling)).unwrap()
        };
        let whole = exported(Tiling::Whole);
        let stage = [whole.desc.width, whole.desc.height];
        let [gw, gh] = tones::grid_size(stage);
        let cells = (gw * gh) as usize;
        assert!(
            whole.pixels[..cells].iter().all(|p| p[0] > 0.0),
            "{size:?} {orientation}: every cell computed"
        );
        for tiles in tilings {
            let tiled = exported(Tiling::Tiles(tiles));
            assert_eq!(tiled.rounds, 2, "{size:?} {orientation} {tiles:?}");
            assert!(tiled.tiles > 1);
            let bits = |p: &[f32; 4]| p.map(f32::to_bits);
            if let Some(k) =
                (tiled.pixels.iter().zip(&whole.pixels)).position(|(a, b)| bits(a) != bits(b))
            {
                panic!(
                    "{size:?} {orientation}, tiles of {tiles:?}: cell ({}, {}) is {:?} tiled, {:?} whole",
                    k % gw as usize,
                    k / gw as usize,
                    tiled.pixels[k],
                    whole.pixels[k]
                );
            }
        }
        eprintln!(
            "{size:?} {orientation}: the {gw}×{gh} grid of the {}×{} image, overlap {}",
            stage[0],
            stage[1],
            tones::overlap(stage)
        );
    }
}

/// The index of `name` among Orientation's choices.
fn orientation_choice(name: &str) -> Option<u32> {
    let flip = apertrust_operations::flip::ORIENTATIONS;
    flip.iter()
        .position(|&choice| choice == name)
        .map(|i| i as u32)
}
