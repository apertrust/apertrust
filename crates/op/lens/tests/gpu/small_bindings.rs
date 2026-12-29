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

//! The Lensfun method's exports on an adapter that binds less than the frame
//! (`docs/ports/lens-lensfun.md`, Geometry): where a tile's border does not bound
//! its interior's positions, its region is the box of every pixel's taps, so an export
//! tiles and equals the untiled one bit for bit, distort mode's unsolved corners, the
//! panoramic and equirectangular targets and a map that folds among them; where a
//! tile's pixels sample across the frame, the export is refused naming lens correction's
//! pass. Each export runs from an image a lead operation copies whole, magnified
//! [`FACTOR`] times by a test geometry before the lens, so the source binds and the
//! lens's stage does not.

use apertrust_engine::export::{ExportError, Tiling, export};
use apertrust_op_lens::testing::{EXTENDER, LensfunLens, NEWTON_LENSES, PROJECTED, lensfun_params};
use apertrust_op_lens::{CORRECT, DISTORT};
use apertrust_plugin::{Domain, Kernel, Manifest, PrepareError, Prepared, Schema, Slot, Stage};

use super::*;

/// The most a pass binds at once on the small adapter: an eighth of the lens's stage of
/// 2400 × 1600 pixels, 61.4 MB, and twice its 3.84 MB source.
const SMALL_BINDING: u64 = 8 << 20;

/// How many times [`Magnify`] magnifies its stage across and down.
const FACTOR: u32 = 4;

/// The source's size, which [`Magnify`] makes the lens's stage of 2400 × 1600 pixels.
const SOURCE: [u32; 2] = [600, 400];

/// The adapter, opened to bind at most [`SMALL_BINDING`] at once, made once.
fn small() -> &'static GpuContext {
    static SMALL: OnceLock<GpuContext> = OnceLock::new();
    SMALL.get_or_init(|| {
        let options = GpuOptions {
            max_storage_binding: Some(SMALL_BINDING),
            storage_offset_alignment: Some(256),
            ..GpuOptions::default()
        };
        pollster::block_on(GpuContext::new(&options)).expect("a GPU adapter, hardware or software")
    })
}

/// A test operation's manifest in camera RGB at `order`, before lens correction's 13.
const fn manifest(id: &'static str, order: f32) -> Manifest {
    Manifest {
        id,
        version: 1,
        slot: Slot {
            stage: Stage::CameraRgb,
            order,
        },
        second_slot: None,
        domain: Domain::Scene,
        layers: false,
        differentiable: false,
        radius: 0,
        default_enabled: false,
        photo_mode_views: &[],
        views: &[],
        readouts: &[],
        provenance: None,
        notes: &[],
    }
}

static NO_PARAMS: Schema = Schema {
    version: 1,
    params: &[],
};

/// The pass header, then a geometry's output region's corner, its input buffer's corner
/// and width.
const HEADER: &str = r#"
struct Header {
    width: u32, height: u32, origin_x: u32, origin_y: u32,
    full_width: u32, full_height: u32, scale: f32, repeat: u32,
    input_base: u32, output_base: u32, reserved0: u32, reserved1: u32,
}
struct Params {
    header: Header,
    output_x: u32, output_y: u32, input_x: u32, input_y: u32,
    input_width: u32, pad0: u32, pad1: u32, pad2: u32,
}

@group(0) @binding(0) var<storage, read> input: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> output: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> params: Params;
"#;

/// The lead's kernel: each pixel copied.
const LEAD_WGSL: &str = r#"
@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.header.width || id.y >= params.header.height) { return; }
    let i = id.y * params.header.width + id.x;
    output[i] = input[i];
}
"#;

/// [`Magnify`]'s kernel: each output pixel from the input pixel at its place in the stage
/// over [`FACTOR`], nearest neighbour.
const MAGNIFY_WGSL: &str = r#"
@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.header.width || id.y >= params.header.height) { return; }
    let x = (params.output_x + id.x) / 4u - params.input_x;
    let y = (params.output_y + id.y) / 4u - params.input_y;
    output[id.y * params.header.width + id.x] = input[y * params.input_width + x];
}
"#;

/// `kernel` after [`HEADER`], made once.
fn wgsl(kernel: &str) -> &'static str {
    Box::leak(format!("{HEADER}{kernel}").into_boxed_str())
}

/// The uniforms after the header: `output`'s corner, `input`'s corner and width.
fn uniforms(output: [u32; 2], input: &ImageDesc) -> Vec<u8> {
    [
        output[0],
        output[1],
        input.origin[0],
        input.origin[1],
        input.width,
        0,
        0,
        0,
    ]
    .iter()
    .flat_map(|word| word.to_le_bytes())
    .collect()
}

/// A per-pixel copy first, so the export's tiles start after it, as after the raw stage.
struct Lead;

static LEAD: Manifest = manifest("lead", 11.0);

impl Operation for Lead {
    fn manifest(&self) -> &'static Manifest {
        &LEAD
    }

    fn schema(&self) -> &'static Schema {
        &NO_PARAMS
    }

    fn kernel(&self) -> &'static Kernel {
        static KERNEL: OnceLock<Kernel> = OnceLock::new();
        KERNEL.get_or_init(|| Kernel {
            name: "lead",
            wgsl: wgsl(LEAD_WGSL),
            derivatives: false,
        })
    }

    fn prepare(
        &self,
        _: &ParamValues,
        _: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        Ok(Prepared::per_pixel(
            input,
            uniforms([0, 0], input),
            Vec::new(),
        ))
    }
}

/// A geometry before the lens that magnifies its stage [`FACTOR`] times across and down,
/// nearest neighbour.
struct Magnify;

static MAGNIFY: Manifest = manifest("magnify", 12.0);

impl Geometry for Magnify {
    fn extent(&self, input: [u32; 2]) -> [u32; 2] {
        input.map(|side| FACTOR * side)
    }

    fn input_region(&self, input: &Extent, [x, y, width, height]: [u32; 4]) -> [u32; 4] {
        let [stage_width, stage_height] = input.scaled;
        let right = (x + width).div_ceil(FACTOR).min(stage_width);
        let bottom = (y + height).div_ceil(FACTOR).min(stage_height);
        let [x, y] = [x / FACTOR, y / FACTOR];
        [x, y, right - x, bottom - y]
    }

    fn forward(&self, _: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        Some([x, y].map(|v| FACTOR as f32 * v))
    }

    fn backward(&self, _: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        Some([x, y].map(|v| v / FACTOR as f32))
    }

    fn makes_any_region(&self, _: [u32; 2]) -> bool {
        false
    }
}

impl Operation for Magnify {
    fn manifest(&self) -> &'static Manifest {
        &MAGNIFY
    }

    fn schema(&self) -> &'static Schema {
        &NO_PARAMS
    }

    fn kernel(&self) -> &'static Kernel {
        static KERNEL: OnceLock<Kernel> = OnceLock::new();
        KERNEL.get_or_init(|| Kernel {
            name: "magnify",
            wgsl: wgsl(MAGNIFY_WGSL),
            derivatives: false,
        })
    }

    fn prepare(
        &self,
        _: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let [x, y, width, height] = image
            .output_region
            .expect("a geometry is told its output region");
        let mut prepared = Prepared::per_pixel(input, uniforms([x, y], input), Vec::new());
        (prepared.output.width, prepared.output.height) = (width, height);
        Ok(prepared)
    }

    fn geometry(&self, _: &ParamValues, _: &ImageContext) -> Option<Box<dyn Geometry>> {
        Some(Box::new(Magnify))
    }
}

/// The export of the lead, [`Magnify`] and lens correction with `params` from `pixels`, a
/// source of `size`, on `gpu`, tiled as `tiling` says.
fn exported(
    gpu: &GpuContext,
    params: &ParamValues,
    size: [u32; 2],
    pixels: &[[f32; 4]],
    tiling: Tiling,
) -> Result<apertrust_engine::export::Exported, ExportError> {
    let instances = [
        Instance {
            operation: &Lead,
            params: ParamValues::default(),
            number: 0,
            second_slot: false,
        },
        Instance {
            operation: &Magnify,
            params: ParamValues::default(),
            number: 0,
            second_slot: false,
        },
        Instance {
            operation: &Lens,
            params: params.clone(),
            number: 0,
            second_slot: false,
        },
    ];
    let image = ImageContext::full(size[0], size[1]);
    let input = GpuImage::upload(gpu, size[0], size[1], pixels).unwrap();
    pollster::block_on(export(gpu, &instances, &image, input, tiling))
}

/// The Lensfun method for `lens` with every correction at image scale `scale` to target
/// `target`, in `mode`.
fn settings(lens: &LensfunLens, target: u32, scale: f32, mode: u32) -> ParamValues {
    lensfun_params(
        lens,
        &[
            ("target_geom", Value::Choice(target)),
            ("scale", Value::Float(scale)),
            ("inverse", Value::Choice(mode)),
        ],
    )
}

/// The cases whose tiles' border does not bound their interior's positions, so each tile
/// read the whole frame without a sweep: Newton's unsolved corners in distort mode, a lens
/// of each projection to the panoramic and the equirectangular targets in both modes, and
/// a distortion that folds at image scale 0.4. At 0.25 it folds more sharply: a tile of
/// 64 pixels of this stage reads 13 MiB, a fifth of it, where one of a 6000 × 4000 frame
/// reads 21 MB, a twentieth, which lavapipe's 128 MiB binds.
fn spread_cases() -> Vec<(String, ParamValues)> {
    let mut cases: Vec<(String, ParamValues)> = NEWTON_LENSES
        .iter()
        .map(|lens| {
            let params = settings(lens, lens.target_geom, 1.0, DISTORT);
            (format!("{}, distort mode", lens.name), params)
        })
        .collect();
    for (index, target, mode) in [
        (0, 3, CORRECT),
        (0, 4, DISTORT),
        (1, 4, CORRECT),
        (2, 3, DISTORT),
        (3, 4, CORRECT),
        (3, 3, DISTORT),
    ] {
        let lens = &PROJECTED[index].lens;
        let named = if mode == DISTORT {
            "distort"
        } else {
            "correct"
        };
        cases.push((
            format!("{} to {target}, {named} mode", lens.name),
            settings(lens, target, 1.0, mode),
        ));
    }
    cases.push((
        format!("{} at image scale 0.4", EXTENDER.name),
        settings(&EXTENDER, 1, 0.4, CORRECT),
    ));
    cases
}

/// On an adapter that binds an eighth of the lens's stage, each case exports in tiles,
/// and equals the untiled export on the default adapter bit for bit.
#[test]
fn a_spread_map_exports_in_tiles_equal_to_the_untiled_export() {
    let pixels = noise(SOURCE[0] * SOURCE[1], 0x2282);
    for (name, params) in spread_cases() {
        let untiled = exported(&gpu().context, &params, SOURCE, &pixels, Tiling::Whole)
            .unwrap_or_else(|error| panic!("{name}, untiled: {error}"));
        let tiled = exported(
            small(),
            &params,
            SOURCE,
            &pixels,
            Tiling::Auto { budget: u64::MAX },
        )
        .unwrap_or_else(|error| panic!("{name}, tiled: {error}"));
        assert!(tiled.tiles > 1, "{name}: {} tiles", tiled.tiles);
        assert!(tiled.pixels == untiled.pixels, "{name}: the tiled export");
    }
}

/// Where a tile's pixels sample across the frame, as the Samyang 12mm's stereographic
/// projection to Thoby's at image scale 1 does at the frame's edges, no tile size makes
/// its region bind, and the export is refused naming lens correction's first pass that
/// reads its input, the vignetting's.
#[test]
fn a_map_whose_tiles_sample_across_the_frame_is_refused_naming_its_pass() {
    let pixels = noise(SOURCE[0] * SOURCE[1], 0x2282);
    let params = settings(&PROJECTED[3].lens, 8, 1.0, CORRECT);
    match exported(
        small(),
        &params,
        SOURCE,
        &pixels,
        Tiling::Auto { budget: u64::MAX },
    ) {
        Err(ExportError::SpreadInput {
            operation, pass, ..
        }) => assert_eq!((operation, pass), ("lens", "lensfun_vignette")),
        Err(other) => panic!("refused naming the lens's pass, not {other}"),
        Ok(exported) => panic!("refused, not exported in {} tiles", exported.tiles),
    }
}
