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

//! Geometry (decision 16), with three operations of the tests' own that move pixels: a
//! window, which crops as crop will and, a translation, runs no pass, a quarter turn
//! with a kernel of its own, and a small rotation, a warp that samples its input inside
//! the bounds it is told (decision 25). The planner works regions backward through them,
//! refusing what it cannot place, and on a GPU adapter, hardware or software, an export
//! through them gives their maps' CPU restatement, a tiled export the untiled one bit for
//! bit, and the viewport the export downscaled. A plan with no geometry is planned as
//! before it, with its keys, and one without an export's resample as before its stage at
//! the pipe's scale (decision 15).

mod common;

use std::fmt::Write as _;
use std::sync::Mutex;

use apertrust_engine::compute::GpuImage;
use apertrust_engine::edit::{self, Edit};
use apertrust_engine::export::{Tiling, export, export_at};
use apertrust_engine::gpu::{GpuContext, GpuOptions};
use apertrust_engine::picker::{Geometries, Place, Region};
use apertrust_engine::pipeline::{self, Instance, Limits, Pipe, Pipeline, Plan, PlanError};
use apertrust_engine::resample::input_length;
use apertrust_operations::OPERATIONS;
use apertrust_operations::ashift::{self, Ashift};
use apertrust_operations::bloom::Bloom;
use apertrust_operations::colorequal::ColorEqual;
use apertrust_operations::crop::{self, Crop};
use apertrust_operations::flip::{Flip, FlipGeometry};
use apertrust_operations::soften::Soften;
use apertrust_operations::toneequal::{self, ToneEqual};
use apertrust_operations::vignette::Vignette;
use apertrust_plugin::{
    Domain, Extent, Format, Geometry, ImageContext, ImageDesc, Kernel, Manifest, Operation,
    OutputProfile, ParamValues, Pass, PassKind, PipeKind, PrepareError, Prepared, Schema, Slot,
    Stage, Strips, Value,
};
use common::fingerprint::{fnv, keys_before_geometry, structure};
use common::raw::Raw;

static NO_PARAMS: Schema = Schema {
    version: 1,
    params: &[],
};

/// A test operation's manifest, after demosaic at `order` in camera RGB.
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

static WINDOW_MANIFEST: Manifest = manifest("window", 24.5);
static TURN_MANIFEST: Manifest = manifest("turn", 16.0);

/// A window of its input at full resolution, x, y, width and height, as crop keeps
/// one: a translation of its input region, so it runs no pass. At crop's place,
/// camera RGB 24.5.
struct Window([u32; 4]);

/// The window's kernel, which nothing compiles, since it runs no pass.
static NO_KERNEL: Kernel = Kernel {
    name: "window",
    wgsl: "",
    derivatives: false,
};

impl Geometry for Window {
    fn extent(&self, input: [u32; 2]) -> [u32; 2] {
        let [x, y, width, height] = self.0;
        [width.min(input[0] - x), height.min(input[1] - y)]
    }

    /// The region moved by the window's corner at the pipe's scale, its size kept, and
    /// kept inside the input: in the spirit of darktable's crop, which moves the corner
    /// and clamps it, not a port of it.
    fn input_region(&self, input: &Extent, output: [u32; 4]) -> [u32; 4] {
        let [ox, oy, width, height] = output;
        let corner = |axis: usize| {
            (self.0[axis] as f32 * input.scaled[axis] as f32 / input.full[axis] as f32) as u32
        };
        [
            (ox + corner(0)).min(input.scaled[0] - width),
            (oy + corner(1)).min(input.scaled[1] - height),
            width,
            height,
        ]
    }

    fn forward(&self, _: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        let [left, top, width, height] = self.0.map(|side| side as f32);
        let (x, y) = (x - left, y - top);
        ((0.0..=width).contains(&x) && (0.0..=height).contains(&y)).then_some([x, y])
    }

    fn backward(&self, _: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        let [left, top, ..] = self.0.map(|side| side as f32);
        Some([x + left, y + top])
    }

    fn makes_any_region(&self, _: [u32; 2]) -> bool {
        false
    }
}

impl Operation for Window {
    fn manifest(&self) -> &'static Manifest {
        &WINDOW_MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &NO_PARAMS
    }

    fn kernel(&self) -> &'static Kernel {
        &NO_KERNEL
    }

    fn prepare(
        &self,
        _: &ParamValues,
        _: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        Ok(Prepared {
            output: *input,
            passes: Vec::new(),
            scratch: Vec::new(),
            readouts: Vec::new(),
            notes: Vec::new(),
            deferred: Vec::new(),
        })
    }

    fn geometry(&self, _: &ParamValues, _: &ImageContext) -> Option<Box<dyn Geometry>> {
        Some(Box::new(Window(self.0)))
    }
}

/// A quarter turn clockwise: input pixel (x, y) of an image `h` tall lands at (h - 1 -
/// y, x). At orientation's place, camera RGB 16.
struct Turn;

impl Geometry for Turn {
    fn extent(&self, [width, height]: [u32; 2]) -> [u32; 2] {
        [height, width]
    }

    /// As darktable's flip: the region turned back, so the input region is exactly the
    /// output region's pixels.
    fn input_region(&self, input: &Extent, [x, y, width, height]: [u32; 4]) -> [u32; 4] {
        [y, input.scaled[1] - x - width, height, width]
    }

    fn forward(&self, [_, height]: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        Some([height as f32 - y, x])
    }

    fn backward(&self, [_, height]: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        Some([y, height as f32 - x])
    }

    fn makes_any_region(&self, _: [u32; 2]) -> bool {
        false
    }
}

/// The turn's kernel: each output pixel from its input region turned back, as
/// darktable's flip turns its whole input region, so it needs no position.
const TURN_WGSL: &str = r#"
struct Header {
    width: u32, height: u32, origin_x: u32, origin_y: u32,
    full_width: u32, full_height: u32, scale: f32, repeat: u32,
    input_base: u32, output_base: u32, reserved0: u32, reserved1: u32,
}
struct Params { header: Header, input_width: u32, input_height: u32, pad0: u32, pad1: u32 }

@group(0) @binding(0) var<storage, read> input: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> output: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> params: Params;

@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.header.width || id.y >= params.header.height) { return; }
    let turned = (params.input_height - 1u - id.x) * params.input_width + id.y;
    output[id.y * params.header.width + id.x] = input[turned];
}
"#;

static TURN_KERNEL: Kernel = Kernel {
    name: "turn",
    wgsl: TURN_WGSL,
    derivatives: false,
};

impl Operation for Turn {
    fn manifest(&self) -> &'static Manifest {
        &TURN_MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &NO_PARAMS
    }

    fn kernel(&self) -> &'static Kernel {
        &TURN_KERNEL
    }

    fn prepare(
        &self,
        _: &ParamValues,
        _: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let params = [input.width, input.height, 0, 0]
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .collect();
        Ok(Prepared {
            output: ImageDesc {
                width: input.height,
                height: input.width,
                ..*input
            },
            passes: vec![Pass::per_pixel(params, Vec::new())],
            scratch: Vec::new(),
            readouts: Vec::new(),
            notes: Vec::new(),
            deferred: Vec::new(),
        })
    }

    fn geometry(&self, _: &ParamValues, _: &ImageContext) -> Option<Box<dyn Geometry>> {
        Some(Box::new(Turn))
    }
}

fn instance(operation: &dyn Operation) -> Instance<'_> {
    Instance {
        operation,
        params: ParamValues::new(),
        number: 0,
        second_slot: false,
    }
}

fn gpu() -> GpuContext {
    pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software")
}

/// The 98 by 76 photo the regions are worked out on, turned to 76 by 98 and then
/// windowed at (7, 9) to 61 by 83.
fn photo() -> Raw {
    Raw::bayer((110, 86), [2, 2, 106, 82], [5, 4, 98, 76])
}

const WINDOW: Window = Window([7, 9, 61, 83]);

/// The default pipeline with the turn and the window.
fn turned_and_windowed(raw: &Raw) -> Vec<Instance<'static>> {
    let mut instances = raw.instances();
    instances.extend([instance(&Turn), instance(&WINDOW)]);
    instances
}

fn op<'a>(plan: &'a Plan, id: &str) -> &'a pipeline::PlannedOperation {
    plan.operations.iter().find(|op| op.id == id).unwrap()
}

#[test]
fn regions_run_backward_through_a_turn_and_a_window() {
    let raw = photo();
    let plan = |pipe| {
        pipeline::plan(
            &turned_and_windowed(&raw),
            &raw.image(),
            raw.sensor(),
            pipe,
            &Limits::NONE,
        )
        .unwrap()
    };
    let export = plan(Pipe::Export);
    let ids: Vec<&str> = export.operations.iter().map(|op| op.id).collect();
    assert_eq!(
        ids,
        [
            "rawprepare",
            "temperature",
            "highlights",
            "demosaic",
            "turn",
            "exposure",
            "window",
            "colorin",
            "channelmixerrgb",
            "agx",
            "colorout"
        ]
    );
    // The window at (7, 9) of the turned 76 by 98 image reads that region; the turn
    // reads it turned back, rows 8 to 68 of the developed image, which demosaic makes.
    let region = |op: &pipeline::PlannedOperation| op.output_desc.region();
    let demosaic = op(&export, "demosaic");
    assert_eq!(region(demosaic), [9, 8, 83, 61]);
    assert_eq!(demosaic.output_desc.sensor_origin, [5 + 9, 4 + 8]);
    assert_eq!(demosaic.extent, [98, 76]);
    for id in ["turn", "exposure"] {
        let op = op(&export, id);
        assert_eq!(region(op), [7, 9, 61, 83], "{id}");
        assert_eq!((op.origin, op.extent), ([7, 9], [76, 98]), "{id}'s header");
    }
    // A translation runs no pass: its output is its input's buffer.
    let window = op(&export, "window");
    assert!(window.passes.is_empty());
    assert_eq!(window.output, op(&export, "exposure").output);
    for id in ["window", "colorin", "colorout"] {
        let op = op(&export, id);
        assert_eq!(region(op), [0, 0, 61, 83], "{id}");
        assert_eq!((op.origin, op.extent), ([0, 0], [61, 83]), "{id}'s header");
    }
    assert_eq!(export.extent(), [61, 83]);
    // Buffers by region: none after the raw stage holds more than the turn's input.
    for work in export
        .work
        .iter()
        .filter(|work| work.format == Format::Rgba)
    {
        assert_eq!(work.width * work.height, 83 * 61, "{work}");
    }

    // A tile of the output reads its region back through both.
    let tile = {
        let highlights = op(&export, "highlights").output_desc;
        let after: Vec<Instance> = turned_and_windowed(&raw)
            .into_iter()
            .filter(|i| i.operation.manifest().slot.order > 4.0)
            .collect();
        let pipe = Pipe::Tile {
            region: [10, 20, 30, 40],
            resample: None,
        };
        pipeline::plan(&after, &raw.image(), highlights, pipe, &Limits::NONE).unwrap()
    };
    assert_eq!(region(op(&tile, "demosaic")), [29, 29, 40, 30]);
    assert_eq!(region(op(&tile, "exposure")), [17, 29, 30, 40]);
    assert_eq!(region(op(&tile, "colorout")), [10, 20, 30, 40]);

    // The viewport fits the windowed image, its downscale making only the turn's input,
    // with no copy cutting it out after.
    let viewport = plan(Pipe::Viewport {
        width: 40,
        height: 40,
    });
    let ids: Vec<&str> = viewport.operations.iter().map(|op| op.id).collect();
    assert_eq!(ids[3..6], ["demosaic", "downscale", "turn"]);
    let (_, output) = viewport.output();
    assert_eq!((output.width, output.height), (29, 40));
    // At 40 / 83 the developed image is 47 by 37, and the window's corner at that
    // scale (3, 4), which the turn reads turned back: 40 by 29 at (4, 5).
    let downscale = op(&viewport, "downscale");
    assert_eq!(downscale.passes[0].entry_point, "main_region");
    assert_eq!(downscale.output_desc.region(), [4, 5, 40, 29]);
    assert_eq!(downscale.output_desc.scaled_extent, [47, 37]);
    assert_eq!(region(op(&viewport, "turn")), [3, 4, 29, 40]);

    // Keys follow the window: moving it changes every key from demosaic on.
    let moved = {
        let window = Window([8, 9, 61, 83]);
        let mut instances = raw.instances();
        instances.extend([instance(&Turn), instance(&window)]);
        pipeline::plan(
            &instances,
            &raw.image(),
            raw.sensor(),
            Pipe::Export,
            &Limits::NONE,
        )
        .unwrap()
    };
    for (a, b) in export.operations.iter().zip(&moved.operations) {
        let upstream = a.output_desc.format.is_mosaic();
        assert_eq!(a.key == b.key, upstream, "{}", a.id);
    }
}

#[test]
fn a_window_change_restarts_at_demosaic_and_a_later_change_does_not() {
    // The viewport's downscale makes the window's part alone, its corner in its uniforms:
    // moving the window moves its key, so a drag of it restarts at demosaic's cache
    // point, and a change after the window keeps it (decision 16; `docs/engine.md`,
    // Drags).
    let raw = photo();
    let downscale = |window: &Window, exposure: f32| {
        let mut instances = raw.instances();
        for instance in &mut instances {
            if instance.operation.manifest().id == "exposure" {
                instance.params.set("exposure", Value::Float(exposure));
            }
        }
        instances.extend([instance(&Turn), instance(window)]);
        let pipe = Pipe::Viewport {
            width: 40,
            height: 40,
        };
        let plan =
            pipeline::plan(&instances, &raw.image(), raw.sensor(), pipe, &Limits::NONE).unwrap();
        (op(&plan, "demosaic").key, op(&plan, "downscale").key)
    };
    let (demosaic, at) = downscale(&WINDOW, 0.5);
    // The same size, so the same scale, its corner at (5, 4) of the turned image there.
    let (kept, moved) = downscale(&Window([12, 9, 61, 83]), 0.5);
    assert_eq!(kept, demosaic);
    assert_ne!(moved, at);
    assert_eq!(downscale(&WINDOW, 1.5), (demosaic, at));
}

/// The quarter turn, but asking for row strips, which a geometry's passes never take.
struct StripedTurn;

impl Operation for StripedTurn {
    fn manifest(&self) -> &'static Manifest {
        &TURN_MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &NO_PARAMS
    }

    fn kernel(&self) -> &'static Kernel {
        &TURN_KERNEL
    }

    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let mut prepared = Turn.prepare(params, image, input)?;
        for pass in &mut prepared.passes {
            pass.strips = Some(Strips::PER_PIXEL);
        }
        Ok(prepared)
    }

    fn geometry(&self, params: &ParamValues, image: &ImageContext) -> Option<Box<dyn Geometry>> {
        Turn.geometry(params, image)
    }
}

#[test]
fn a_plan_with_geometry_refuses_what_it_cannot_place() {
    let image = ImageContext::full(37, 23);
    let refused = |instances: &[Instance], input: ImageDesc| match pipeline::plan(
        instances,
        &image,
        input,
        Pipe::Export,
        &Limits::NONE,
    ) {
        Err(PlanError::Geometry { operation, what }) => format!("{operation}: {what}"),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        refused(&[instance(&StripedTurn)], ImageDesc::rgba(37, 23)),
        "turn: its passes take no row strips"
    );
    // An RGBA image described from a mosaic's description lies in no stage.
    let unplaced = ImageDesc {
        format: Format::Rgba,
        ..ImageDesc::new(37, 23, Format::Mosaic)
    };
    assert_eq!(
        refused(&[instance(&Turn)], unplaced),
        "the input: an RGBA image whose extent is not set"
    );
    // Whole-image passes before crop's window cover only that part of their stage, from
    // an operation that says they do (decision 16): the tone equalizer, answering no.
    let window = Window([3, 5, 15, 12]);
    let uncovered = Instance {
        operation: &Uncovered,
        params: tone_equalizer(),
        number: 0,
        second_slot: false,
    };
    assert_eq!(
        refused(&[uncovered, instance(&window)], ImageDesc::rgba(37, 23)),
        "toneequal: whole-image passes before a geometry that keeps part of their stage are \
         not planned yet"
    );
}

/// The tone equalizer, but not saying that its whole-image passes cover the window.
struct Uncovered;

impl Operation for Uncovered {
    fn manifest(&self) -> &'static Manifest {
        ToneEqual.manifest()
    }

    fn schema(&self) -> &'static Schema {
        ToneEqual.schema()
    }

    fn kernel(&self) -> &'static Kernel {
        ToneEqual.kernel()
    }

    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        ToneEqual.prepare(params, image, input)
    }
}

#[test]
fn a_tight_window_of_a_large_photo_fits_where_its_developed_image_would_not() {
    // A 100 by 80 window of the 752 by 500 photo, fitted at a half: the developed image
    // at that scale, 376 by 250, would bind more than 512 KiB, but the downscale makes the
    // window alone, 50 by 40 (decision 16).
    let raw = Raw::bayer((767, 514), [2, 3, 762, 508], [5, 6, 752, 500]);
    let limits = Limits {
        binding: 512 << 10,
        buffer: u64::MAX,
        offset_alignment: 256,
        budget: pipeline::BUDGET,
        tile_viewport: false,
    };
    let plan = |window: Window, pipe| {
        let mut instances = raw.instances();
        instances.push(instance(&window));
        pipeline::plan(&instances, &raw.image(), raw.sensor(), pipe, &limits)
    };
    let pipe = Pipe::Viewport {
        width: 50,
        height: 40,
    };
    let fits = plan(Window([0, 0, 100, 80]), pipe).unwrap();
    assert!(fits.tiled.is_some(), "the developed image is tiled");
    for downscale in fits.operations.iter().filter(|op| op.id == "downscale") {
        assert_eq!(downscale.output_desc.region(), [0, 0, 50, 40]);
    }
    assert!(fits.binds_within(&limits));

    // A window whose frame itself binds more than that is still refused, named by its
    // frame: 500 by 400 at a half is 250 by 200, 800,000 bytes.
    let pipe = Pipe::Viewport {
        width: 250,
        height: 200,
    };
    match plan(Window([0, 0, 500, 400]), pipe) {
        Err(error @ PlanError::Viewport { .. }) => {
            assert!(
                error.to_string().contains(" 250×200 viewport's size"),
                "{error}"
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_tiled_viewport_of_a_window_off_the_corner_equals_the_untiled_one() {
    let gpu = gpu();
    // A 500 by 360 window at (151, 97) of the 752 by 500 photo, fitted at a quarter:
    // under a 512 KiB binding the downscale writes its 125 by 90 region in several tiles,
    // under the GPU's own in one.
    let raw = Raw::bayer((767, 514), [2, 3, 762, 508], [5, 6, 752, 500]);
    let window = Window([151, 97, 500, 360]);
    let mut instances = raw.instances();
    instances.push(instance(&window));
    let pipe = Pipe::Viewport {
        width: 125,
        height: 90,
    };
    let render = |limits: &Limits, tiled: bool| {
        let plan = pipeline::plan(&instances, &raw.image(), raw.sensor(), pipe, limits).unwrap();
        let downscales = plan.operations.iter().filter(|op| op.id == "downscale");
        assert_eq!(
            downscales.count() > 1,
            tiled,
            "the downscale in several tiles"
        );
        let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, raw.upload(&gpu))).unwrap();
        pipeline.render(&gpu).unwrap();
        let output = pipeline.output();
        assert_eq!((output.width(), output.height()), (125, 90));
        output.download(&gpu).unwrap()
    };
    let small = Limits {
        binding: 512 << 10,
        ..Limits::of(&gpu)
    };
    let whole = render(&Limits::of(&gpu), false);
    let tiled = render(&small, true);
    assert_eq!(first_difference(&tiled, &whole), None);
}

#[test]
fn a_tile_finds_its_region_in_an_input_that_starts_inside_its_stage() {
    // A tile's RGBA input, the 30 by 20 region at (10, 5) of a 60 by 40 stage, as one
    // after a split past a geometry would be. The turned 40 by 60 output's tile at (20,
    // 12), 10 by 16, reads the stage's 16 by 10 at (12, 10): the input's (2, 5).
    let input = ImageDesc {
        origin: [10, 5],
        extent: [60, 40],
        scaled_extent: [60, 40],
        ..ImageDesc::rgba(30, 20)
    };
    let pipe = Pipe::Tile {
        region: [20, 12, 10, 16],
        resample: None,
    };
    let image = ImageContext::full(60, 40);
    let plan = pipeline::plan(&[instance(&Turn)], &image, input, pipe, &Limits::NONE).unwrap();
    let ids: Vec<&str> = plan.operations.iter().map(|op| op.id).collect();
    assert_eq!(ids, ["region", "turn"]);
    let copy = &plan.operations[0];
    assert_eq!(copy.output_desc.region(), [12, 10, 16, 10]);
    let words: Vec<u32> = copy.passes[0]
        .params
        .chunks(4)
        .map(|word| u32::from_le_bytes(word.try_into().unwrap()))
        .collect();
    // The source's width, the corner the copy reads from, and four channels.
    assert_eq!(words, [30, 2, 5, 4]);
    assert_eq!(plan.operations[1].output_desc.region(), [20, 12, 10, 16]);
}

/// An RGBA image whose every pixel tells where it came from.
fn coordinates(width: u32, height: u32) -> Vec<[f32; 4]> {
    (0..height)
        .flat_map(|y| (0..width).map(move |x| [x as f32, y as f32, (x * y) as f32, 1.0]))
        .collect()
}

#[test]
fn an_export_through_a_turn_and_a_window_is_their_maps_restated() {
    let gpu = gpu();
    // Sides that are not multiples of the 16-pixel workgroup.
    let (width, height) = (37, 23);
    let source = coordinates(width, height);
    let image = ImageContext::full(width, height);
    let window = Window([3, 5, 15, 30]);
    let instances = [instance(&window), instance(&Turn)];
    let plan = pipeline::plan(
        &instances,
        &image,
        ImageDesc::rgba(width, height),
        Pipe::Export,
        &Limits::NONE,
    )
    .unwrap();
    let input = GpuImage::upload(&gpu, width, height, &source).unwrap();
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, input)).unwrap();
    let timings = pipeline.render(&gpu).unwrap();
    // The input is cut to the region the turn reads, and the window runs no pass.
    let labels: Vec<&str> = timings.passes.iter().map(|(label, _)| *label).collect();
    assert_eq!(labels, ["region", "turn"]);
    let output = pipeline.output();
    assert_eq!((output.width(), output.height()), (15, 30));
    let pixels = output.download(&gpu).unwrap();

    // Each output pixel's centre mapped back through both, where the pixel it lands in
    // is the one the output holds.
    let turned = [height, width];
    for (i, pixel) in pixels.iter().enumerate() {
        let (x, y) = ((i % 15) as f32 + 0.5, (i / 15) as f32 + 0.5);
        let point = window.backward(turned, [x, y]).unwrap();
        let [sx, sy] = Turn.backward([width, height], point).unwrap();
        let expected = source[(sy as u32 * width + sx as u32) as usize];
        assert_eq!(*pixel, expected, "output pixel ({x}, {y})");
        // And forward again.
        let back = Turn.forward([width, height], [sx, sy]).unwrap();
        assert_eq!(window.forward(turned, back), Some([x, y]));
    }
}

#[test]
fn a_tiled_export_through_geometry_equals_the_whole_one() {
    let gpu = gpu();
    for raw in [
        photo(),
        Raw::x_trans((120, 96), [1, 3, 116, 90], [4, 5, 108, 84]),
    ] {
        let instances = turned_and_windowed(&raw);
        let whole = raw.export(&gpu, &instances, Tiling::Whole);
        assert_eq!((whole.desc.width, whole.desc.height), (61, 83));
        let whole = whole.pixels;
        for size in [[24, 20], [37, 29], [64, 1000], [1000, 1000]] {
            let exported = raw.export(&gpu, &instances, Tiling::Tiles(size));
            // Tiles of the output image, not of the developed image.
            let tiles = 61_u32.div_ceil(size[0]) * 83_u32.div_ceil(size[1]);
            assert_eq!(exported.tiles, tiles as usize, "{size:?}");
            assert_eq!((exported.desc.width, exported.desc.height), (61, 83));
            let tiled = exported.pixels;
            if let Some(i) = tiled
                .iter()
                .zip(&whole)
                .position(|(a, b)| a.map(f32::to_bits) != b.map(f32::to_bits))
            {
                panic!(
                    "tiles of {size:?}: pixel ({}, {}) is {:?} tiled, {:?} whole",
                    i % 61,
                    i / 61,
                    tiled[i],
                    whole[i]
                );
            }
        }
    }
}

#[test]
fn a_tiled_export_through_a_turn_and_the_tone_equalizer_equals_the_whole_one() {
    // The default pipeline, the turn and the tone equalizer: each tile's plan runs the
    // turn's pass ahead of the tone equalizer's first round, as orientation will on every
    // raw (decision 16). With the window after them, the round's plans, which hold the
    // turn and leave the window out, work the window back through the turn: the tone
    // equalizer covers the window, and haze removal before the turn, in its own round
    // and in the tone equalizer's, the window turned back.
    let gpu = gpu();
    let raw = photo();
    let tone = Instance {
        operation: &ToneEqual,
        params: tone_equalizer(),
        number: 0,
        second_slot: false,
    };
    let cases = [
        (vec![instance(&Turn), tone.clone()], [76, 98], 2),
        (
            vec![instance(&Turn), tone.clone(), instance(&WINDOW)],
            [61, 83],
            2,
        ),
        (
            vec![haze_removal(0.6), instance(&Turn), tone, instance(&WINDOW)],
            [61, 83],
            3,
        ),
    ];
    for (extra, [width, height], rounds) in cases {
        let ids: Vec<&str> = (extra.iter())
            .map(|instance| instance.operation.manifest().id)
            .collect();
        let mut instances = raw.instances();
        instances.extend(extra);
        let whole = raw.export(&gpu, &instances, Tiling::Whole);
        assert_eq!((whole.desc.width, whole.desc.height), (width, height));
        for size in [[24, 20], [37, 29]] {
            let tiled = raw.export(&gpu, &instances, Tiling::Tiles(size));
            assert_eq!(tiled.rounds, rounds, "{ids:?}, {size:?}");
            if let Some(i) = first_difference(&tiled.pixels, &whole.pixels) {
                panic!(
                    "{ids:?}, tiles of {size:?}: pixel ({}, {}) is {:?} tiled, {:?} whole",
                    i as u32 % width,
                    i as u32 / width,
                    tiled.pixels[i],
                    whole.pixels[i]
                );
            }
        }
    }
}

/// `pixels`, `source` in size, box-downscaled by the viewport's footprints: output pixel o
/// of `output` covers source pixels o × source / output up to (o + 1) × source /
/// output.
fn downscale(pixels: &[[f32; 4]], source: [u32; 2], output: [u32; 2]) -> Vec<[f32; 4]> {
    let span = |o: u32, axis: usize| {
        let start = o * source[axis] / output[axis];
        start..(o + 1) * source[axis] / output[axis]
    };
    (0..output[1])
        .flat_map(|oy| (0..output[0]).map(move |ox| (ox, oy)))
        .map(|(ox, oy)| {
            let (mut sum, mut n) = ([0.0f32; 4], 0.0f32);
            for y in span(oy, 1) {
                for x in span(ox, 0) {
                    let pixel = pixels[(y * source[0] + x) as usize];
                    for c in 0..4 {
                        sum[c] += pixel[c];
                    }
                    n += 1.0;
                }
            }
            sum.map(|s| s / n)
        })
        .collect()
}

#[test]
fn the_viewport_of_a_turned_photo_is_its_export_downscaled() {
    let gpu = gpu();
    // An 80 by 60 photo turned to 60 by 80, windowed at (8, 12) to 40 by 52, and fitted
    // to half its size, so the downscale's footprints are 2 by 2 whichever way they are
    // turned. Up to exposure, which is affine, as after the downscale the rest would
    // differ from the export downscaled as any nonlinear operation does (decision 12).
    let raw = Raw::bayer((90, 70), [2, 2, 86, 66], [5, 4, 80, 60]);
    let window = Window([8, 12, 40, 52]);
    let mut instances: Vec<Instance> = raw
        .instances()
        .into_iter()
        .filter(|i| i.operation.manifest().slot.order <= 21.0)
        .collect();
    instances.extend([instance(&Turn), instance(&window)]);

    let exported = raw.export(&gpu, &instances, Tiling::Whole).pixels;
    let expected = downscale(&exported, [40, 52], [20, 26]);

    let pipe = Pipe::Viewport {
        width: 20,
        height: 26,
    };
    let plan = pipeline::plan(
        &instances,
        &raw.image(),
        raw.sensor(),
        pipe,
        &Limits::of(&gpu),
    )
    .unwrap();
    // The downscale makes the turn's input alone, so no copy cuts it out.
    assert!(plan.operations.iter().all(|op| op.id != "region"));
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, raw.upload(&gpu))).unwrap();
    pipeline.render(&gpu).unwrap();
    let output = pipeline.output();
    assert_eq!((output.width(), output.height()), (20, 26));
    let frame = output.download(&gpu).unwrap();
    // The same sums, but in another order: a few units in the last place apart, 4 at
    // most on the M4.
    for (i, (a, b)) in frame.iter().zip(&expected).enumerate() {
        for c in 0..4 {
            let tolerance = 1e-6 * a[c].abs().max(b[c].abs()).max(1.0);
            assert!(
                (a[c] - b[c]).abs() <= tolerance,
                "pixel ({}, {}): {a:?} in the viewport, {b:?} downscaled",
                i % 20,
                i / 20
            );
        }
    }
}

/// An RGBA image `size` across and down: gradients with a light that blooms, every value
/// a multiple of 1/256, so the viewport's 2 by 2 sums are exact in any order.
fn scene([width, height]: [u32; 2]) -> Vec<[f32; 4]> {
    let level = |k: u32| (k % 256) as f32 / 256.0;
    (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(|(x, y)| {
            let (dx, dy) = (x.abs_diff(width * 2 / 3), y.abs_diff(height / 3));
            if dx * dx + dy * dy < 30 {
                [1.5, 1.25, 1.0, 1.0]
            } else {
                [
                    level(5 * x + 3 * y),
                    level(2 * x + 7 * y + 40),
                    level(3 * x + y + 90),
                    1.0,
                ]
            }
        })
        .collect()
}

/// `pixels`, `size` across and down, turned as the turn's kernel turns them: output pixel
/// (x, y) is input pixel (y, height - 1 - x).
fn turned(pixels: &[[f32; 4]], [width, height]: [u32; 2]) -> Vec<[f32; 4]> {
    (0..width)
        .flat_map(|y| (0..height).map(move |x| pixels[((height - 1 - x) * width + y) as usize]))
        .collect()
}

/// The part of `pixels`, `width` across, that a window at full resolution keeps.
fn windowed(pixels: &[[f32; 4]], width: u32, [x, y, w, h]: [u32; 4]) -> Vec<[f32; 4]> {
    (y..y + h)
        .flat_map(|row| (x..x + w).map(move |column| pixels[(row * width + column) as usize]))
        .collect()
}

/// The tone equalizer at test 0131's bands on EIGF, so that it changes the image: at its
/// defaults' zero bands it is an identity.
fn tone_equalizer() -> ParamValues {
    let mut tone = toneequal::settings(&ToneEqual.schema().defaults());
    tone.bands = [
        -1.283, -0.788, 0.445, 1.148, 1.321, 0.994, 0.211, -0.449, -0.755,
    ];
    toneequal::values(&tone)
}

/// Where `a` and `b` differ in any bit, if anywhere.
fn first_difference(a: &[[f32; 4]], b: &[[f32; 4]]) -> Option<usize> {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .position(|(a, b)| a.map(f32::to_bits) != b.map(f32::to_bits))
}

#[test]
fn whole_image_passes_after_a_turn_or_a_window_see_that_image() {
    // Each operation with whole-image passes after a geometry renders what it renders on
    // the turned or windowed image without one: its passes cover its stage's extent at
    // the pipe's scale (decision 16). The tone equalizer comes before crop's window, so
    // its passes cover the window, as darktable's export computes its mask on its
    // `roi_in`, which is the same.
    let gpu = gpu();
    let size = [64, 44];
    let source = scene(size);
    let image = ImageContext::full(size[0], size[1]);
    let upload = |[width, height]: [u32; 2], pixels: &[[f32; 4]]| {
        GpuImage::upload(&gpu, width, height, pixels).unwrap()
    };
    let window = Window([6, 4, 40, 36]);
    let operations: [Instance; 4] = [
        instance(&Bloom),
        instance(&Soften),
        instance(&ColorEqual),
        Instance {
            operation: &ToneEqual,
            params: tone_equalizer(),
            number: 0,
            second_slot: false,
        },
    ];
    for operation in &operations {
        let id = operation.operation.manifest().id;
        let geometries = [
            (instance(&Turn), turned(&source, size), [44, 64]),
            (
                instance(&window),
                windowed(&source, size[0], window.0),
                [40, 36],
            ),
        ];
        for (geometry, moved, [width, height]) in geometries {
            let name = geometry.operation.manifest().id;
            let with = [geometry, operation.clone()];
            let without = std::slice::from_ref(operation);
            let exported = |instances: &[Instance], input, tiling| {
                pollster::block_on(export(&gpu, instances, &image, input, tiling)).unwrap()
            };
            let expected = exported(without, upload([width, height], &moved), Tiling::Whole);
            let change = expected
                .pixels
                .iter()
                .zip(&moved)
                .map(|(a, b)| (0..3).map(|c| (a[c] - b[c]).abs()).fold(0.0, f32::max))
                .fold(0.0, f32::max);
            assert!(change > 1e-3, "{id} changes the image by {change}");

            // An export, whole and in tiles, its whole-image passes in a first round.
            for tiling in [Tiling::Whole, Tiling::Tiles([24, 20])] {
                let through = exported(&with, upload(size, &source), tiling);
                let rounds = if tiling == Tiling::Whole { 1 } else { 2 };
                assert_eq!(through.rounds, rounds, "{id} after the {name}");
                if let Some(i) = first_difference(&through.pixels, &expected.pixels) {
                    panic!(
                        "{id} after the {name}, {tiling:?}: pixel ({}, {}) is {:?}, {:?} \
                         without geometry",
                        i as u32 % width,
                        i as u32 / width,
                        through.pixels[i],
                        expected.pixels[i]
                    );
                }
            }

            // The viewport fitted at a half: the same 2 by 2 sums, in another order.
            let pipe = Pipe::Viewport {
                width: width / 2,
                height: height / 2,
            };
            let frame = |instances: &[Instance], input: GpuImage| {
                let limits = Limits::of(&gpu);
                let plan = pipeline::plan(instances, &image, input.desc(), pipe, &limits).unwrap();
                let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, input)).unwrap();
                pipeline.render(&gpu).unwrap();
                pipeline.output().download(&gpu).unwrap()
            };
            let viewport = frame(&with, upload(size, &source));
            let expected = frame(without, upload([width, height], &moved));
            assert_eq!(viewport.len(), (width / 2 * height / 2) as usize);
            for (i, (a, b)) in viewport.iter().zip(&expected).enumerate() {
                for c in 0..4 {
                    let tolerance = 1e-6 * a[c].abs().max(b[c].abs()).max(1.0);
                    assert!(
                        (a[c] - b[c]).abs() <= tolerance,
                        "{id} after the {name}: pixel ({}, {}) is {a:?} in the viewport, \
                         {b:?} without geometry",
                        i as u32 % (width / 2),
                        i as u32 / (width / 2)
                    );
                }
            }
        }
    }
}

/// Haze removal at `strength` and a distance of 0.5, so that it changes the image.
fn haze_removal(strength: f32) -> Instance<'static> {
    use apertrust_operations::hazeremoval::{self, HazeRemoval};
    Instance {
        operation: &HazeRemoval,
        params: hazeremoval::values(&hazeremoval::Settings {
            strength,
            distance: 0.5,
        }),
        number: 0,
        second_slot: false,
    }
}

#[test]
fn haze_removal_before_a_window_covers_it() {
    // Haze removal (camera RGB 14) before the window, at crop's place, estimates over the
    // window alone, as darktable's export does over its `roi_in` (decision 16): an export
    // through both is haze removal on the image the window keeps, cut on the CPU, bit for
    // bit, whole and in two rounds of tiles. So is the viewport fitted at a half, which
    // estimates at its own scale with geometry, as a window keeping the whole image makes
    // it do on the cut image.
    let gpu = gpu();
    let size = [64, 44];
    let source = scene(size);
    let image = ImageContext::full(size[0], size[1]);
    let upload = |[width, height]: [u32; 2], pixels: &[[f32; 4]]| {
        GpuImage::upload(&gpu, width, height, pixels).unwrap()
    };
    let window = Window([6, 4, 40, 36]);
    let kept = [40, 36];
    let moved = windowed(&source, size[0], window.0);
    let with = [haze_removal(0.6), instance(&window)];
    let exported = |instances: &[Instance], input, tiling| {
        pollster::block_on(export(&gpu, instances, &image, input, tiling)).unwrap()
    };
    let expected = exported(&with[..1], upload(kept, &moved), Tiling::Whole);
    let change = (expected.pixels.iter().zip(&moved))
        .map(|(a, b)| (0..3).map(|c| (a[c] - b[c]).abs()).fold(0.0, f32::max))
        .fold(0.0, f32::max);
    assert!(change > 1e-3, "haze removal changes the image by {change}");
    for tiling in [Tiling::Whole, Tiling::Tiles([24, 20])] {
        let through = exported(&with, upload(size, &source), tiling);
        let rounds = if tiling == Tiling::Whole { 1 } else { 2 };
        assert_eq!(through.rounds, rounds, "{tiling:?}");
        if let Some(i) = first_difference(&through.pixels, &expected.pixels) {
            panic!(
                "{tiling:?}: pixel ({}, {}) is {:?}, {:?} on the cut image",
                i as u32 % kept[0],
                i as u32 / kept[0],
                through.pixels[i],
                expected.pixels[i]
            );
        }
    }

    let pipe = Pipe::Viewport {
        width: kept[0] / 2,
        height: kept[1] / 2,
    };
    let limits = Limits::of(&gpu);
    let plan = |instances: &[Instance], input: ImageDesc| {
        pipeline::plan(instances, &image, input, pipe, &limits).unwrap()
    };
    let frame = |instances: &[Instance], input: GpuImage| {
        let plan = plan(instances, input.desc());
        let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, input)).unwrap();
        pipeline.render(&gpu).unwrap();
        pipeline.output().download(&gpu).unwrap()
    };
    let all_of_it = Window([0, 0, kept[0], kept[1]]);
    let viewport = frame(&with, upload(size, &source));
    let cut = frame(
        &[haze_removal(0.6), instance(&all_of_it)],
        upload(kept, &moved),
    );
    assert_eq!(viewport.len(), (kept[0] / 2 * kept[1] / 2) as usize);
    if let Some(i) = first_difference(&viewport, &cut) {
        panic!(
            "the viewport: pixel ({}, {}) is {:?}, {:?} on the cut image",
            i as u32 % (kept[0] / 2),
            i as u32 / (kept[0] / 2),
            viewport[i],
            cut[i]
        );
    }

    // Its whole-image key holds the window: moving it recomputes the estimate, a strength
    // of the same sign keeps it.
    let estimate = |instances: &[Instance]| {
        let plan = plan(instances, ImageDesc::rgba(size[0], size[1]));
        op(&plan, "hazeremoval").whole_image.unwrap().key
    };
    let moved_window = Window([8, 4, 40, 36]);
    let at = estimate(&with);
    assert_ne!(estimate(&[haze_removal(0.6), instance(&moved_window)]), at);
    assert_eq!(estimate(&[haze_removal(0.9), instance(&window)]), at);
}

#[test]
fn the_tone_equalizers_mask_follows_the_window() {
    // Before the window its mask covers the window (decision 16): its whole-image passes
    // laid out as the window and told its corner, so moving the window moves their key,
    // and a band's change, which leaves their bytes as they are, keeps it.
    let size = [64, 44];
    let image = ImageContext::full(size[0], size[1]);
    let pipe = Pipe::Viewport {
        width: 20,
        height: 18,
    };
    let mask = |bands: [f32; 9], window: &Window| {
        let mut tone = toneequal::settings(&tone_equalizer());
        tone.bands = bands;
        let instances = [
            Instance {
                operation: &ToneEqual,
                params: toneequal::values(&tone),
                number: 0,
                second_slot: false,
            },
            instance(window),
        ];
        let input = ImageDesc::rgba(size[0], size[1]);
        let plan = pipeline::plan(&instances, &image, input, pipe, &Limits::NONE).unwrap();
        let tone = op(&plan, "toneequal");
        let window_words = |pass: &Pass| {
            let word = |i: usize| {
                let at = toneequal::CURVE_SIZE + 4 * i;
                u32::from_le_bytes(pass.params[at..at + 4].try_into().unwrap())
            };
            [word(12), word(13), word(18), word(19)]
        };
        let words: Vec<[u32; 4]> = tone.passes.iter().map(window_words).collect();
        (tone.whole_image.unwrap().key, words)
    };
    let bands = toneequal::settings(&tone_equalizer()).bands;
    let window = Window([6, 4, 40, 36]);
    let (at, words) = mask(bands, &window);
    // At a half, the window is 20 by 18 at (3, 2).
    assert!(
        words.iter().all(|&words| words == [20, 18, 3, 2]),
        "{words:?}"
    );
    let (moved, _) = mask(bands, &Window([10, 4, 40, 36]));
    assert_ne!(moved, at);
    let (kept, _) = mask([0.5; 9], &window);
    assert_eq!(kept, at);
}

#[test]
fn haze_removal_without_a_window_keeps_its_plans() {
    // Without a geometry that keeps part of its stage, haze removal is planned as before
    // the window (decision 16): the same structure, as the fingerprints taken before it
    // record, every pass's window corner 0, as the reserved words it took were, and
    // without geometry the same keys, in an export, the viewport, estimating at full
    // resolution, and before a quarter turn.
    let raw = photo();
    let with_haze = |extra: &[Instance<'static>]| {
        let mut instances = raw.instances();
        instances.push(haze_removal(0.6));
        instances.extend_from_slice(extra);
        instances
    };
    let plan = |instances: &[Instance], pipe| {
        pipeline::plan(instances, &raw.image(), raw.sensor(), pipe, &Limits::NONE).unwrap()
    };
    let viewport = Pipe::Viewport {
        width: 40,
        height: 40,
    };
    let plans = [
        (
            "export",
            plan(&with_haze(&[]), Pipe::Export),
            0x4bc1_ccfd_014c_ebb0,
        ),
        (
            "viewport",
            plan(&with_haze(&[]), viewport),
            0x08df_474b_1040_fc98,
        ),
        (
            "turned",
            plan(&with_haze(&[instance(&Turn)]), Pipe::Export),
            0x2249_28de_778c_c63f,
        ),
    ];
    for (name, plan, expected) in &plans {
        let haze = op(plan, "hazeremoval");
        for pass in &haze.passes {
            let word =
                |i: usize| u32::from_le_bytes(pass.params[4 * i..4 * i + 4].try_into().unwrap());
            assert_eq!([word(13), word(14)], [0, 0], "{name}: {}", pass.entry_point);
        }
        assert_eq!(fnv(&structure(plan)), *expected, "{name}'s plan");
        if *name != "turned" {
            let keys: Vec<(u64, Option<u64>)> = (plan.operations.iter())
                .map(|op| (op.key, op.whole_image.map(|whole| whole.key)))
                .collect();
            assert_eq!(keys, keys_before_geometry(plan), "{name}'s keys");
        }
    }
    assert!(op(&plans[1].1, "hazeremoval").full_resolution.is_some());
}

#[test]
fn a_quarter_turn_keeps_the_edit_cache() {
    // The 98 by 76 photo turned, in a 40 by 40 viewport: the downscale makes it 40 by 31,
    // the turn 31 by 40, which the edit cache holds by its bytes (decision 16).
    let gpu = gpu();
    let raw = photo();
    let pipe = Pipe::Viewport {
        width: 40,
        height: 40,
    };
    let plan = |exposure: f32| {
        let mut instances = raw.instances();
        for instance in &mut instances {
            if instance.operation.manifest().id == "exposure" {
                instance.params.set("exposure", Value::Float(exposure));
            }
        }
        instances.push(instance(&Turn));
        let limits = Limits::of(&gpu);
        pipeline::plan(&instances, &raw.image(), raw.sensor(), pipe, &limits).unwrap()
    };
    let first = plan(0.0);
    let edit = first.edit_cache.unwrap();
    assert_eq!((edit.width, edit.height), (40, 31));
    let turned = op(&first, "turn").output_desc;
    assert_eq!((turned.width, turned.height), (31, 40));
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, first, raw.upload(&gpu))).unwrap();
    pipeline.render(&gpu).unwrap();
    // The first change starts after the downscale, a cache point, and keeps exposure's
    // input, the turned image; the next starts at exposure.
    for (exposure, starts_at) in [(0.5, "turn"), (0.7, "exposure")] {
        pipeline = pollster::block_on(pipeline.update(&gpu, plan(exposure))).unwrap();
        let timings = pipeline.render(&gpu).unwrap();
        assert_eq!(timings.passes[0].0, starts_at, "exposure {exposure}");
        let frame = pipeline.output().download(&gpu).unwrap();
        let mut fresh =
            pollster::block_on(Pipeline::new(&gpu, plan(exposure), raw.upload(&gpu))).unwrap();
        fresh.render(&gpu).unwrap();
        let full = fresh.output().download(&gpu).unwrap();
        assert_eq!(first_difference(&frame, &full), None, "exposure {exposure}");
    }
}

/// The default pipeline an unedited photo runs, orientation at `choice` of its schema:
/// darktable's value `choice - 1`, 0 auto.
fn oriented(raw: &Raw, choice: u32) -> Vec<Instance<'static>> {
    let mut instances = raw.instances();
    let flip = instances
        .iter_mut()
        .find(|instance| instance.operation.manifest().id == "flip")
        .expect("orientation runs on every photo");
    flip.params.set("orientation", Value::Choice(choice));
    instances
}

/// darktable's `dt_imageio_flip_buffers`, restated: `pixels`, `width` by `height`, with
/// the columns flipped, the rows flipped and then the axes swapped as `orientation`'s bits
/// say, 2, 1 and 4.
fn flipped(pixels: &[[f32; 4]], [width, height]: [u32; 2], orientation: u32) -> Vec<[f32; 4]> {
    let swap = orientation & 4 != 0;
    let out_width = if swap { height } else { width };
    let mut out = vec![[0.0; 4]; pixels.len()];
    for j in 0..height {
        for i in 0..width {
            let x = if orientation & 2 != 0 {
                width - 1 - i
            } else {
                i
            };
            let y = if orientation & 1 != 0 {
                height - 1 - j
            } else {
                j
            };
            let (x, y) = if swap { (y, x) } else { (x, y) };
            out[(y * out_width + x) as usize] = pixels[(j * width + i) as usize];
        }
    }
    out
}

#[test]
fn orientation_turns_an_export_as_darktable_turns_its_buffer() {
    // Every orientation, through the default pipeline: the export the right way up with
    // its buffer flipped as darktable's flip does, bit for bit, every operation after it
    // per pixel; and tiles of its output the whole export, bit for bit.
    let gpu = gpu();
    for raw in [
        photo(),
        Raw::x_trans((120, 96), [1, 3, 116, 90], [4, 5, 108, 84]),
    ] {
        let [.., width, height] = raw.declared;
        let level = raw.export(&gpu, &oriented(&raw, 1), Tiling::Whole);
        assert_eq!([level.desc.width, level.desc.height], [width, height]);
        for bits in 1..8 {
            let instances = oriented(&raw, bits + 1);
            let whole = raw.export(&gpu, &instances, Tiling::Whole);
            let size = if bits & 4 != 0 {
                [height, width]
            } else {
                [width, height]
            };
            assert_eq!([whole.desc.width, whole.desc.height], size, "{bits}");
            let expected = flipped(&level.pixels, [width, height], bits);
            assert_eq!(first_difference(&whole.pixels, &expected), None, "{bits}");
            for tiles in [[24, 20], [37, 29]] {
                let tiled = raw.export(&gpu, &instances, Tiling::Tiles(tiles));
                assert!(tiled.tiles > 1, "{bits}, {tiles:?}");
                let difference = first_difference(&tiled.pixels, &whole.pixels);
                assert_eq!(difference, None, "{bits}, tiles of {tiles:?}");
            }
        }
    }
}

#[test]
fn an_export_at_a_size_resamples_a_turned_photo() {
    // A raw its EXIF turns, exported at a size, as darktable exports it: without high
    // quality the resample runs after demosaic in the photo's own stage, its sides the
    // output's turned back, and orientation turns its result, so the export is the
    // turned export of the photo the right way up at the swapped size, bit for bit; with
    // it, at finalscale's place after orientation, in the turned image. Either way its
    // tiles are the whole export, bit for bit.
    let gpu = gpu();
    for raw in [
        photo(),
        Raw::x_trans((120, 96), [1, 3, 116, 90], [4, 5, 108, 84]),
    ] {
        let [.., width, height] = raw.declared;
        let at = |output: [u32; 2], finalscale| pipeline::Resample {
            output,
            scale: 0.5,
            finalscale,
        };
        let exported = |image: &ImageContext, resample, tiling| {
            let instances = edit::instances(&Edit::default(), OPERATIONS, &[], image)
                .all()
                .unwrap();
            pollster::block_on(export_at(
                &gpu,
                &instances,
                image,
                raw.upload(&gpu),
                tiling,
                Some(resample),
            ))
            .unwrap()
        };
        let level_size = [width / 2, height / 2];
        for bits in 1..8u8 {
            let mut turned = raw.image();
            turned.camera.as_mut().unwrap().orientation = bits;
            let size = if bits & 4 != 0 {
                [level_size[1], level_size[0]]
            } else {
                level_size
            };
            for finalscale in [false, true] {
                let whole = exported(&turned, at(size, finalscale), Tiling::Whole);
                assert_eq!([whole.desc.width, whole.desc.height], size, "{bits}");
                if !finalscale {
                    let level = exported(&raw.image(), at(level_size, false), Tiling::Whole);
                    let expected = flipped(&level.pixels, level_size, u32::from(bits));
                    let difference = first_difference(&whole.pixels, &expected);
                    assert_eq!(difference, None, "orientation {bits}");
                }
                for tiles in [[24, 20], [17, 13]] {
                    let tiled = exported(&turned, at(size, finalscale), Tiling::Tiles(tiles));
                    assert!(tiled.tiles > 1, "{bits}, {tiles:?}");
                    let difference = first_difference(&tiled.pixels, &whole.pixels);
                    assert_eq!(
                        difference, None,
                        "orientation {bits}, finalscale {finalscale}, tiles of {tiles:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn haze_removal_before_orientation_tiles_as_it_runs_whole() {
    // Haze removal (camera RGB 14) builds its estimate in a first round of tiles of its
    // own stage, the photo before orientation (16) turns it: a turned raw's tiled export,
    // at full size, at half and a third without high quality and at a third with it, is
    // its whole export, bit for bit.
    use apertrust_operations::hazeremoval::{self, HazeRemoval};
    let gpu = gpu();
    let raw = photo();
    let [.., width, height] = raw.declared;
    for bits in 1..8u8 {
        let mut turned = raw.image();
        turned.camera.as_mut().unwrap().orientation = bits;
        let mut instances = edit::instances(&Edit::default(), OPERATIONS, &[], &turned)
            .all()
            .unwrap();
        instances.push(Instance {
            operation: &HazeRemoval,
            params: hazeremoval::values(&hazeremoval::Settings {
                strength: 0.6,
                distance: 0.5,
            }),
            number: 0,
            second_slot: false,
        });
        instances.sort_by(|a, b| {
            let (a, b) = (a.operation.manifest(), b.operation.manifest());
            a.slot.pipeline_order(&b.slot)
        });
        let at = |scale: f64| {
            let size = [width, height].map(|side| (scale * f64::from(side)).floor() as u32);
            if bits & 4 != 0 {
                [size[1], size[0]]
            } else {
                size
            }
        };
        // At a third, the resample after haze removal, or with high quality finalscale's,
        // reads a row or a column short of its stage, which haze removal before the turn
        // still makes and covers whole, untiled as in its first round of tiles.
        for resample in [
            None,
            Some(pipeline::Resample {
                output: at(0.5),
                scale: 0.5,
                finalscale: false,
            }),
            Some(pipeline::Resample {
                output: at(1.0 / 3.0),
                scale: (1.0f64 / 3.0) as f32,
                finalscale: false,
            }),
            Some(pipeline::Resample {
                output: at(1.0 / 3.0),
                scale: (1.0f64 / 3.0) as f32,
                finalscale: true,
            }),
        ] {
            let exported = |tiling| {
                pollster::block_on(export_at(
                    &gpu,
                    &instances,
                    &turned,
                    raw.upload(&gpu),
                    tiling,
                    resample,
                ))
                .unwrap()
            };
            let whole = exported(Tiling::Whole);
            for tiles in [[24, 20], [37, 29]] {
                let tiled = exported(Tiling::Tiles(tiles));
                assert_eq!(tiled.rounds, 2);
                let difference = first_difference(&tiled.pixels, &whole.pixels);
                assert_eq!(difference, None, "{bits}, {resample:?}, tiles of {tiles:?}");
            }
        }
    }
}

#[test]
fn whole_image_passes_after_a_turn_cover_their_stage_before_finalscale() {
    // With high quality at a third, finalscale reads a row or a column short of the turned
    // image, and after a turn those rows and columns lie elsewhere in the stage before it.
    // Each operation with whole-image passes after orientation still makes and covers its
    // whole stage before finalscale, as without a turn, after rotate and perspective too,
    // which makes any region of its output from its bounds, and one before it covers the
    // bounds it reads (decision 153): the export is the full-size export downscaled, and
    // its tiles, whose first round covers that stage, are the whole export, bit for bit.
    // The plans end before colorout, so finalscale's resample is the last thing each
    // export does.
    use apertrust_operations::tones::{self, Shifts, Tones};
    let gpu = gpu();
    let raw = photo();
    let scale = 1.0f64 / 3.0;
    let tone_equalizer = Instance {
        operation: &ToneEqual,
        params: tone_equalizer(),
        number: 0,
        second_slot: false,
    };
    let shifts = Shifts {
        highlights: -1.0,
        shadows: 1.0,
        whites: 0.5,
        blacks: -0.5,
    };
    let tones = Instance {
        operation: &Tones,
        params: tones::values(&shifts),
        number: 0,
        second_slot: false,
    };
    let (bloom, soften, color_equal) = (instance(&Bloom), instance(&Soften), instance(&ColorEqual));
    let haze = haze_removal(0.6);
    // The tone equalizer after every orientation, with and without the warp; each other
    // operation after the warp, or haze removal before it, and after a mirror or a quarter
    // turn, which keeps the test fast.
    let every = [1, 2, 3, 4, 5, 6, 7];
    let some = [1, 6];
    let cases = [
        (&tone_equalizer, false, &every[..]),
        (&tone_equalizer, true, &every),
        (&bloom, true, &some),
        (&soften, true, &some),
        (&color_equal, true, &some),
        (&tones, true, &some),
        (&haze, true, &some),
    ];
    for (operation, warp, orientations) in cases {
        for &bits in orientations {
            let mut instances = oriented(&raw, bits + 1);
            if warp {
                instances = with_ashift(instances);
            }
            instances.push(operation.clone());
            instances.retain(|instance| {
                let slot = instance.operation.manifest().slot;
                slot.pipeline_order(&pipeline::FINALSCALE).is_lt()
            });
            instances.sort_by(|a, b| {
                let (a, b) = (a.operation.manifest(), b.operation.manifest());
                a.slot.pipeline_order(&b.slot)
            });
            let at_full_size = raw.export(&gpu, &instances, Tiling::Whole);
            let full = [at_full_size.desc.width, at_full_size.desc.height];
            let resample = pipeline::Resample {
                output: full.map(|side| (scale * f64::from(side)).floor() as u32),
                scale: scale as f32,
                finalscale: true,
            };
            let exported = |tiling| {
                pollster::block_on(export_at(
                    &gpu,
                    &instances,
                    &raw.image(),
                    raw.upload(&gpu),
                    tiling,
                    Some(resample),
                ))
                .unwrap()
            };
            let whole = exported(Tiling::Whole);
            let upload = GpuImage::upload(&gpu, full[0], full[1], &at_full_size.pixels);
            let downscaled = pollster::block_on(export_at(
                &gpu,
                &[],
                &ImageContext::full(full[0], full[1]),
                upload.unwrap(),
                Tiling::Whole,
                Some(resample),
            ))
            .unwrap();
            let id = operation.operation.manifest().id;
            let at = format!("{id}, orientation {bits}, rotate and perspective {warp}");
            let difference = first_difference(&whole.pixels, &downscaled.pixels);
            assert_eq!(difference, None, "{at}: the full-size export downscaled");
            for tiles in [[24, 20], [17, 13]] {
                let tiled = exported(Tiling::Tiles(tiles));
                assert!(tiled.tiles > 1 && tiled.rounds == 2, "{at}, {tiles:?}");
                let difference = first_difference(&tiled.pixels, &whole.pixels);
                assert_eq!(difference, None, "{at}, tiles of {tiles:?}");
            }
        }
    }
}

#[test]
fn a_photo_the_right_way_up_plans_without_orientation() {
    // At no rotation orientation runs no pass, so the planner leaves it out, as
    // darktable's `commit_params` disables its piece; a raw its EXIF turns plans it.
    let gpu = gpu();
    let raw = photo();
    let limits = Limits::of(&gpu);
    let ids = |image: &ImageContext, pipe| {
        let plan = pipeline::plan(&raw.instances(), image, raw.sensor(), pipe, &limits).unwrap();
        let output = plan.output().1;
        let ids: Vec<&str> = plan.operations.iter().map(|op| op.id).collect();
        (ids, [output.width, output.height])
    };
    let viewport = Pipe::Viewport {
        width: 49,
        height: 49,
    };
    for pipe in [Pipe::Export, viewport] {
        let (level, size) = ids(&raw.image(), pipe);
        assert!(!level.contains(&"flip"), "{level:?}");
        let mut turned = raw.image();
        turned.camera.as_mut().unwrap().orientation = 6;
        let (ids, turned_size) = ids(&turned, pipe);
        assert!(ids.contains(&"flip"), "{ids:?}");
        assert_eq!(turned_size, [size[1], size[0]]);
    }
}

#[test]
fn a_vignette_after_orientation_frames_the_turned_image() {
    // darktable's vignette places itself by its input's size at full resolution, its
    // `buf_in`, which after orientation is the turned image: the pass header's full size
    // is each operation's stage (decision 16). So vignetting after every orientation
    // renders what it renders on the image flipped beforehand, bit for bit, whole and in
    // tiles; off centre and not round, it is not the vignetted image flipped.
    let gpu = gpu();
    let size = [64, 44];
    let source = scene(size);
    let image = ImageContext::full(size[0], size[1]);
    let upload = |[width, height]: [u32; 2], pixels: &[[f32; 4]]| {
        GpuImage::upload(&gpu, width, height, pixels).unwrap()
    };
    let exported = |instances: &[Instance], input, tiling| {
        pollster::block_on(export(&gpu, instances, &image, input, tiling)).unwrap()
    };
    let mut params = ParamValues::new();
    for (name, value) in [
        ("brightness", -0.5),
        ("saturation", -0.3),
        ("center_x", 0.3),
        ("center_y", -0.2),
        ("whratio", 1.3),
    ] {
        params.set(name, Value::Float(value));
    }
    params.set("autoratio", Value::Bool(false));
    let vignette = Instance {
        operation: &Vignette,
        params,
        number: 0,
        second_slot: false,
    };
    let flip = |bits: u32| {
        let mut params = ParamValues::new();
        params.set("orientation", Value::Choice(bits + 1));
        Instance {
            operation: &Flip,
            params,
            number: 0,
            second_slot: false,
        }
    };
    let alone = exported(
        std::slice::from_ref(&vignette),
        upload(size, &source),
        Tiling::Whole,
    );
    for bits in 1..8 {
        let turned_size = if bits & 4 != 0 {
            [size[1], size[0]]
        } else {
            size
        };
        let moved = flipped(&source, size, bits);
        let expected = exported(
            std::slice::from_ref(&vignette),
            upload(turned_size, &moved),
            Tiling::Whole,
        );
        let with = [flip(bits), vignette.clone()];
        for tiling in [Tiling::Whole, Tiling::Tiles([24, 20])] {
            let through = exported(&with, upload(size, &source), tiling);
            assert_eq!([through.desc.width, through.desc.height], turned_size);
            let difference = first_difference(&through.pixels, &expected.pixels);
            assert_eq!(difference, None, "orientation {bits}, {tiling:?}");
        }
        let vignetted_then_flipped = flipped(&alone.pixels, size, bits);
        assert!(
            first_difference(&expected.pixels, &vignetted_then_flipped).is_some(),
            "orientation {bits}"
        );
    }
}

/// The plans of the default pipeline without geometry: an export whole and one of its
/// tiles, and the viewport, whole and, on a GPU that binds little, in tiles; an X-Trans
/// export; and an export whose raw stage runs in row strips.
fn plans_without_geometry() -> Vec<(&'static str, Plan)> {
    let small = photo();
    let x_trans = Raw::x_trans((120, 96), [1, 3, 116, 90], [4, 5, 108, 84]);
    let large = Raw::bayer((767, 514), [2, 3, 762, 508], [5, 6, 752, 500]);
    let binding_little = Limits {
        binding: 512 << 10,
        buffer: u64::MAX,
        offset_alignment: 256,
        budget: pipeline::BUDGET,
        tile_viewport: false,
    };
    let plan = |raw: &Raw, pipe: Pipe, limits: &Limits| {
        pipeline::plan(&raw.instances(), &raw.image(), raw.sensor(), pipe, limits).unwrap()
    };
    let export = plan(&small, Pipe::Export, &Limits::NONE);
    // A tile as an export plans it: demosaic on, from the raw stage's output.
    let highlights = export
        .operations
        .iter()
        .position(|op| op.id == "highlights")
        .unwrap();
    let source = export.operations[highlights].output_desc;
    let tiled: Vec<Instance> = small
        .instances()
        .into_iter()
        .filter(|instance| {
            let slot = instance.operation.manifest().slot;
            slot.stage != Stage::Raw || slot.order > 4.0
        })
        .collect();
    let tile = pipeline::plan(
        &tiled,
        &small.image(),
        source,
        Pipe::Tile {
            region: [37, 29, 37, 29],
            resample: None,
        },
        &Limits::NONE,
    )
    .unwrap();
    let viewport = Pipe::Viewport {
        width: 40,
        height: 40,
    };
    vec![
        ("export", export),
        ("tile", tile),
        ("viewport", plan(&small, viewport, &Limits::NONE)),
        ("tiled viewport", plan(&large, viewport, &binding_little)),
        (
            "x-trans export",
            plan(&x_trans, Pipe::Export, &Limits::NONE),
        ),
        (
            "export in row strips",
            plan(&large, Pipe::Export, &binding_little),
        ),
    ]
}

/// Every plan with no geometry is planned as the fingerprints below record: the same
/// passes, dispatches, windows, origins, scales and buffers, the same pass headers, every
/// operation's stage the developed image, and the same keys, so geometry changes nothing
/// for them. A change that means to change these plans records the fingerprints again.
#[test]
fn a_plan_without_geometry_is_planned_as_before() {
    let fingerprints = [
        ("export", 0x4a0a_2d34_1e8f_616d),
        ("tile", 0x14ad_08b8_c834_3554),
        ("viewport", 0xb71d_b821_7704_c394),
        ("tiled viewport", 0x62b4_b4fd_211d_ea88),
        ("x-trans export", 0x9dc1_89df_b56f_4d9b),
        ("export in row strips", 0x77e3_50f8_5250_f6fe),
    ];
    let plans = plans_without_geometry();
    assert_eq!(plans.len(), fingerprints.len());
    assert!(plans[3].1.tiled.is_some(), "the viewport in tiles");
    let in_strips = |plan: &Plan| {
        let strips = |op: &pipeline::PlannedOperation| op.dispatches.iter().any(|d| d.len() > 1);
        plan.operations.iter().any(strips)
    };
    assert!(
        in_strips(&plans[5].1),
        "the export's raw stage in row strips"
    );
    for ((name, plan), (expected_name, expected)) in plans.iter().zip(fingerprints) {
        assert_eq!(*name, expected_name);
        assert_eq!(fnv(&structure(plan)), expected, "{name}'s plan");
        let developed = [plan.image.width, plan.image.height];
        for op in &plan.operations {
            assert_eq!(op.extent, developed, "{name}: {}'s header", op.id);
        }
        let keys: Vec<(u64, Option<u64>)> = plan
            .operations
            .iter()
            .map(|op| (op.key, op.whole_image.map(|whole| whole.key)))
            .collect();
        assert_eq!(keys, keys_before_geometry(plan), "{name}'s keys");
    }
    // And the plans do have whole-image keys to compare: highlight reconstruction's.
    assert!(
        plans[2]
            .1
            .operations
            .iter()
            .any(|op| op.whole_image.is_some())
    );
}

/// Runs as `inner` does, but its `prepare` is given its input's stage at the pipe's scale
/// as `ImageContext::whole_image` gave it before decision 15, by the pipe's kind: in an
/// export its `extent`, and in the viewport, never tiled after its downscale, the input
/// itself.
struct ByPipeKind(&'static dyn Operation);

impl Operation for ByPipeKind {
    fn manifest(&self) -> &'static Manifest {
        self.0.manifest()
    }
    fn schema(&self) -> &'static Schema {
        self.0.schema()
    }
    fn kernel(&self) -> &'static Kernel {
        self.0.kernel()
    }
    fn defaults(&self, image: &ImageContext) -> ParamValues {
        self.0.defaults(image)
    }
    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let scaled_extent = match image.pipe {
            PipeKind::Export => input.extent,
            PipeKind::Viewport => [input.width, input.height],
        };
        let input = ImageDesc {
            scaled_extent,
            ..*input
        };
        self.0.prepare(params, image, &input)
    }
    fn output_profile(&self, params: &ParamValues) -> Option<OutputProfile> {
        self.0.output_profile(params)
    }
    fn tiles_whole_image_passes(&self, params: &ParamValues) -> bool {
        self.0.tiles_whole_image_passes(params)
    }
    fn first_round_overlap(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> u32 {
        self.0.first_round_overlap(params, image, input)
    }
    fn whole_image_at_full_resolution(&self, params: &ParamValues) -> bool {
        self.0.whole_image_at_full_resolution(params)
    }
    fn whole_image_covers_window(&self, params: &ParamValues) -> bool {
        self.0.whole_image_covers_window(params)
    }
}

/// Every operation with whole-image passes, with parameters under which it has them.
fn whole_image_operations() -> Vec<(&'static dyn Operation, ParamValues)> {
    use apertrust_operations::{bilat, filmicrgb, hazeremoval};
    let filmic = filmicrgb::Settings {
        enable_highlight_reconstruction: true,
        ..filmicrgb::Settings::default()
    };
    vec![
        (&ToneEqual, tone_equalizer()),
        (&Bloom, ParamValues::new()),
        (&Soften, ParamValues::new()),
        (&ColorEqual, ParamValues::new()),
        (&hazeremoval::HazeRemoval, ParamValues::new()),
        (&bilat::Bilat, bilat::values(&bilat::Settings::default())),
        (&filmicrgb::FilmicRgb, filmicrgb::values(&filmic)),
    ]
}

/// Everything a plan is but its operations' kernels, whose sources would drown a
/// difference: each operation's images, buffers, passes with their bytes, dispatches,
/// scale, origin, stage and keys.
fn planned(plan: &Plan) -> String {
    let mut text = format!(
        "{:?} {:?} {:?} {:?} {:?} {:?}\n",
        plan.work, plan.work_used, plan.scratch, plan.cached, plan.edit_cache, plan.tiled
    );
    for op in &plan.operations {
        writeln!(
            text,
            "{} {:?}->{:?} {:?} {:?} {:?} {} {:?} {:?} {:x} {:?} {:?}",
            op.id,
            op.input,
            op.output,
            op.output_desc,
            op.scratch,
            op.dispatches,
            op.scale,
            op.origin,
            op.extent,
            op.key,
            op.whole_image,
            op.full_resolution,
        )
        .unwrap();
        for pass in &op.passes {
            writeln!(text, " {pass:?}").unwrap();
        }
    }
    text
}

/// Every plan without a resample is planned as before decision 15 gave every RGBA image
/// its stage at the pipe's scale: whole-image passes get the stage the pipe's kind gave
/// them, so each operation with them plans the same passes, bytes, scratch, dispatches
/// and keys as when its `prepare` is given the stage by the pipe's kind, in an export and
/// one of its tiles, the viewport whole and in tiles, and after a quarter turn in all
/// three. With `a_plan_without_geometry_is_planned_as_before`, which holds the default
/// pipeline's plans to their fingerprints on the code before geometry, every plan without
/// a resample keeps its bytes and its keys.
#[test]
fn a_plan_without_a_resample_is_planned_as_before() {
    let small = photo();
    let large = Raw::bayer((767, 514), [2, 3, 762, 508], [5, 6, 752, 500]);
    let binding_little = Limits {
        binding: 512 << 10,
        buffer: u64::MAX,
        offset_alignment: 256,
        budget: pipeline::BUDGET,
        tile_viewport: false,
    };
    let viewport = Pipe::Viewport {
        width: 40,
        height: 40,
    };
    // A tile as an export plans it: demosaic on, from the raw stage's output.
    let tile = Pipe::Tile {
        region: [37, 29, 37, 29],
        resample: None,
    };
    let export = pipeline::plan(
        &small.instances(),
        &small.image(),
        small.sensor(),
        Pipe::Export,
        &Limits::NONE,
    )
    .unwrap();
    let highlights = op(&export, "highlights").output_desc;
    let after_highlights = |instance: &Instance| {
        let slot = instance.operation.manifest().slot;
        slot.stage != Stage::Raw || slot.order > 4.0
    };
    // The turned plans start from an RGBA image, as geometry's GPU tests do.
    let (rgba, rgba_input) = (ImageContext::full(64, 44), ImageDesc::rgba(64, 44));
    let turned_tile = Pipe::Tile {
        region: [4, 8, 20, 30],
        resample: None,
    };
    let turned_viewport = Pipe::Viewport {
        width: 32,
        height: 32,
    };
    for (operation, params) in whole_image_operations() {
        let id = operation.manifest().id;
        let by_kind = ByPipeKind(operation);
        // The operation, or the operation given its stage by the pipe's kind.
        let whole_image = |old: bool| Instance {
            operation: if old { &by_kind } else { operation },
            params: params.clone(),
            number: 0,
            second_slot: false,
        };
        let plan = |instances: &[Instance], image: &ImageContext, input, pipe, limits| {
            pipeline::plan(instances, image, input, pipe, limits)
                .unwrap_or_else(|error| panic!("{id}: {error}"))
        };
        let plans = |old: bool| {
            let with = |raw: &Raw| {
                let mut instances = raw.instances();
                instances.push(whole_image(old));
                instances
            };
            let tiled: Vec<Instance> = with(&small).into_iter().filter(after_highlights).collect();
            let turned = [instance(&Turn), whole_image(old)];
            let (image, sensor) = (small.image(), small.sensor());
            [
                (
                    "export",
                    plan(&with(&small), &image, sensor, Pipe::Export, &Limits::NONE),
                ),
                (
                    "tile",
                    plan(&tiled, &image, highlights, tile, &Limits::NONE),
                ),
                (
                    "viewport",
                    plan(&with(&small), &image, sensor, viewport, &Limits::NONE),
                ),
                (
                    "tiled viewport",
                    plan(
                        &with(&large),
                        &large.image(),
                        large.sensor(),
                        viewport,
                        &binding_little,
                    ),
                ),
                (
                    "turned export",
                    plan(&turned, &rgba, rgba_input, Pipe::Export, &Limits::NONE),
                ),
                (
                    "turned tile",
                    plan(&turned, &rgba, rgba_input, turned_tile, &Limits::NONE),
                ),
                (
                    "turned viewport",
                    plan(&turned, &rgba, rgba_input, turned_viewport, &Limits::NONE),
                ),
            ]
        };
        let new = plans(false);
        assert!(new[3].1.tiled.is_some(), "the viewport in tiles");
        for ((name, new), (_, old)) in new.iter().zip(plans(true)) {
            let passes = new
                .operations
                .iter()
                .filter(|op| op.id == id)
                .flat_map(|op| &op.passes)
                .any(|pass| pass.kind == PassKind::Reduction);
            assert!(passes, "{id} in the {name}: no whole-image pass");
            let (new, old) = (planned(new), planned(&old));
            if let Some((a, b)) = new.lines().zip(old.lines()).find(|(a, b)| a != b) {
                panic!("{id} in the {name}:\n{a}\nby the pipe's kind:\n{b}");
            }
            assert_eq!(
                new.lines().count(),
                old.lines().count(),
                "{id} in the {name}"
            );
        }
    }
}

/// The plans of exports at a size without haze removal, the tone equalizer and bloom
/// after the default pipeline's operations: whole at 0.5 and 1/3 without high quality,
/// at 0.5 with it (and haze removal), above 1 and a pixel short at a scale of 1; a tile
/// at 0.5 from the raw stage's output; a tile past the resample, from its output; with
/// high quality, a tile from demosaic's RGBA output, before finalscale's place; and a
/// pixel short of 1, a tile past the copy, from its output.
fn plans_at_a_size() -> Vec<(&'static str, Plan)> {
    use apertrust_operations::hazeremoval::{self, HazeRemoval};
    let raw = photo();
    let [.., width, height] = raw.declared;
    let at = |scale: f64, finalscale: bool| pipeline::Resample {
        output: [width, height].map(|side| (scale * f64::from(side)).floor() as u32),
        scale: scale as f32,
        finalscale,
    };
    let mut instances = raw.instances();
    instances.extend([
        Instance {
            operation: &ToneEqual,
            params: tone_equalizer(),
            number: 0,
            second_slot: false,
        },
        Instance {
            operation: &Bloom,
            params: ParamValues::new(),
            number: 0,
            second_slot: false,
        },
    ]);
    let plan = |instances: &[Instance], input: ImageDesc, pipe: Pipe| {
        pipeline::plan(instances, &raw.image(), input, pipe, &Limits::NONE).unwrap()
    };
    let export =
        |instances: &[Instance], resample| plan(instances, raw.sensor(), Pipe::Resampled(resample));
    let mut with_haze = instances.clone();
    with_haze.push(Instance {
        operation: &HazeRemoval,
        params: hazeremoval::values(&hazeremoval::Settings {
            strength: 0.9,
            distance: 0.8,
        }),
        number: 0,
        second_slot: false,
    });
    let half = at(0.5, false);
    let exported = export(&instances, half);
    let highlights = op(&exported, "highlights").output_desc;
    let resampled = op(&exported, "resample").output_desc;
    let (high_quality, short) = (at(0.5, true), at(0.999_999_99, false));
    let demosaiced = op(&export(&instances, high_quality), "demosaic").output_desc;
    let cut = op(&export(&instances, short), "region").output_desc;
    // The instances after the raw stage's operation at `order`.
    let after = |order: f32| -> Vec<Instance> {
        instances
            .iter()
            .filter(|instance| {
                let slot = instance.operation.manifest().slot;
                slot.stage != Stage::Raw || slot.order > order
            })
            .cloned()
            .collect()
    };
    let tile = |region| Pipe::Tile {
        region,
        resample: Some(half),
    };
    vec![
        ("export at 0.5", exported.clone()),
        ("export at 1/3", export(&instances, at(1.0 / 3.0, false))),
        (
            "export at 0.5, high quality",
            export(&with_haze, at(0.5, true)),
        ),
        ("export at 2", export(&instances, at(2.0, true))),
        (
            "export a pixel short of 1",
            export(&instances, at(0.999_999_99, false)),
        ),
        (
            "tile at 0.5",
            plan(&after(4.0), highlights, tile([10, 8, 24, 20])),
        ),
        (
            "tile past the resample",
            plan(&after(f32::INFINITY), resampled, tile([10, 8, 24, 20])),
        ),
        (
            "tile from an RGBA input, high quality",
            plan(
                &after(8.0),
                demosaiced,
                Pipe::Tile {
                    region: [10, 8, 24, 20],
                    resample: Some(high_quality),
                },
            ),
        ),
        (
            "tile past the copy a pixel short of 1",
            plan(
                &after(8.0),
                cut,
                Pipe::Tile {
                    region: [37, 29, 37, 29],
                    resample: Some(short),
                },
            ),
        ),
    ]
}

/// Every plan at a size without haze removal, or with high quality resampling, is planned
/// as the fingerprints below record: the same passes, dispatches, windows, origins, scales
/// and buffers, and the same keys, so the resample's place after haze removal (decision
/// 15) changes nothing for them. A change that means to change these plans records the
/// fingerprints again.
#[test]
fn a_plan_at_a_size_without_haze_removal_is_planned_as_before() {
    let fingerprints = [
        ("export at 0.5", 0x4dbe_f128_afe2_0508),
        ("export at 1/3", 0x26a3_2132_5434_eb42),
        ("export at 0.5, high quality", 0xd050_6500_329d_0c62),
        ("export at 2", 0xdf59_972a_59cc_fd13),
        ("export a pixel short of 1", 0x985a_4b1d_a1da_6869),
        ("tile at 0.5", 0xce83_ed5a_ae33_ced3),
        ("tile past the resample", 0x57ff_607e_6723_f0b0),
        (
            "tile from an RGBA input, high quality",
            0xa5a7_0991_6d28_8c4e,
        ),
        (
            "tile past the copy a pixel short of 1",
            0xf2b3_b48e_6402_a6aa,
        ),
    ];
    let plans = plans_at_a_size();
    assert_eq!(plans.len(), fingerprints.len());
    for ((name, plan), (expected_name, expected)) in plans.iter().zip(fingerprints) {
        assert_eq!(*name, expected_name);
        assert_eq!(fnv(&structure(plan)), expected, "{name}'s plan");
        let keys: Vec<(u64, Option<u64>)> = plan
            .operations
            .iter()
            .map(|op| (op.key, op.whole_image.map(|whole| whole.key)))
            .collect();
        assert_eq!(keys, keys_before_geometry(plan), "{name}'s keys");
    }
}

static ROTATION_MANIFEST: Manifest = manifest("rotation", 15.0);

/// A small rotation about the centre by `angle` radians, at rotate and perspective's
/// place, camera RGB 15, beside orientation's: a warp, whose kernel computes each output
/// pixel from its absolute position and reads its input only inside the bounds it is told
/// (decision 25). Its extent is the turned image's box, so its corners lie outside the
/// input.
#[derive(Clone, Copy)]
struct Rotation {
    angle: f32,
    /// Whether its tile's region is clipped to the bounds, as a geometry's must be.
    clips: bool,
}

const ROTATION: Rotation = Rotation {
    angle: 0.05,
    clips: true,
};

/// The middle of an image of `size`.
fn centre(size: [u32; 2]) -> [f32; 2] {
    size.map(|side| side as f32 * 0.5)
}

impl Rotation {
    /// Where `point` of its output at the pipe's scale `scale` comes from in its input at
    /// that scale, for an input of `input` at full resolution, as its kernel computes it,
    /// in the same order.
    fn source(&self, input: [u32; 2], scale: f32, [x, y]: [f32; 2]) -> [f32; 2] {
        let (sin, cos) = self.angle.sin_cos();
        let ([out_x, out_y], [in_x, in_y]) = (centre(self.extent(input)), centre(input));
        let (dx, dy) = (x / scale - out_x, y / scale - out_y);
        [
            (cos * dx + sin * dy + in_x) * scale,
            (cos * dy - sin * dx + in_y) * scale,
        ]
    }

    /// The pixels of its input stage at the pipe's scale its kernel reads for output
    /// pixel `pixel`: the four from the one its position lies in, across and down, each
    /// mirrored at `bounds`; none where the position lies outside them.
    fn taps(&self, input: &Extent, bounds: [u32; 4], [x, y]: [u32; 2]) -> Vec<[u32; 2]> {
        let position = [x as f32 + 0.5, y as f32 + 0.5];
        let [px, py] = self.source(input.full, input.scale, position);
        let [bx, by, bw, bh] = bounds.map(i64::from);
        let (ix, iy) = (px.floor() as i64 - bx, py.floor() as i64 - by);
        if ix < 0 || iy < 0 || ix >= bw || iy >= bh {
            return Vec::new();
        }
        let mirrored = |i: i64, n: i64| match i {
            _ if i < 0 => -i,
            _ if i > n - 1 => 2 * (n - 1) - i,
            _ => i,
        };
        [[0, 0], [1, 0], [0, 1], [1, 1]]
            .map(|[a, b]| {
                [
                    (mirrored(ix + a, bw) + bx) as u32,
                    (mirrored(iy + b, bh) + by) as u32,
                ]
            })
            .to_vec()
    }
}

/// The part of `region` inside `bounds`, as the default `tile_region` clips.
fn clip(region: [i64; 4], bounds: [u32; 4]) -> [u32; 4] {
    let [[x, width], [y, height]] = [0, 1].map(|axis| {
        let low = i64::from(bounds[axis]);
        let high = low + i64::from(bounds[axis + 2]);
        let start = region[axis].clamp(low, high);
        let end = (region[axis] + region[axis + 2]).clamp(start, high);
        [start as u32, (end - start) as u32]
    });
    [x, y, width, height]
}

/// Whether `region` holds `pixel`.
fn holds([x, y, width, height]: [u32; 4], [px, py]: [u32; 2]) -> bool {
    (x..x + width).contains(&px) && (y..y + height).contains(&py)
}

/// Whether `region` lies inside `bounds`.
fn inside(region: [u32; 4], bounds: [u32; 4]) -> bool {
    clip(region.map(i64::from), bounds) == region
}

impl Geometry for Rotation {
    fn extent(&self, [width, height]: [u32; 2]) -> [u32; 2] {
        let (sin, cos) = self.angle.sin_cos();
        let (width, height, sin) = (width as f32, height as f32, sin.abs());
        [
            (width * cos + height * sin) as u32,
            (width * sin + height * cos) as u32,
        ]
    }

    /// The box of the output region's corners taken back, from the pixel its least
    /// position lies in to the one its greatest does: every position's own pixel, but not
    /// the one after it, which the kernel reads too. So it stops a tap short of a tile's
    /// taps, as darktable's `modify_roi_in` of a tile alone can (decision 25).
    fn input_region(&self, input: &Extent, [x, y, width, height]: [u32; 4]) -> [u32; 4] {
        let corners = [
            [x, y],
            [x + width, y],
            [x, y + height],
            [x + width, y + height],
        ]
        .map(|corner| self.source(input.full, input.scale, corner.map(|side| side as f32)));
        let [left, top] = [0, 1].map(|axis| {
            let least = corners.iter().map(|c| c[axis]).fold(f32::MAX, f32::min);
            least.floor() as i64
        });
        let [right, bottom] = [0, 1].map(|axis| {
            let greatest = corners.iter().map(|c| c[axis]).fold(f32::MIN, f32::max);
            greatest.floor() as i64 + 1
        });
        let whole = [0, 0, input.scaled[0], input.scaled[1]];
        clip([left, top, right - left, bottom - top], whole)
    }

    /// The input region grown by a pixel, which holds the pixel after each position's
    /// too, clipped to the bounds, or, where it `clips` not, to the input alone.
    fn tile_region(&self, input: &Extent, output: [u32; 4], bounds: [u32; 4]) -> [u32; 4] {
        let [x, y, width, height] = self.input_region(input, output).map(i64::from);
        let grown = [x - 1, y - 1, width + 2, height + 2];
        match self.clips {
            true => clip(grown, bounds),
            false => clip(grown, [0, 0, input.scaled[0], input.scaled[1]]),
        }
    }

    fn forward(&self, input: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        let (sin, cos) = self.angle.sin_cos();
        let ([out_x, out_y], [in_x, in_y]) = (centre(self.extent(input)), centre(input));
        let (dx, dy) = (x - in_x, y - in_y);
        Some([cos * dx - sin * dy + out_x, sin * dx + cos * dy + out_y])
    }

    fn backward(&self, input: [u32; 2], point: [f32; 2]) -> Option<[f32; 2]> {
        Some(self.source(input, 1.0, point))
    }

    /// A warp, where it clips its taps to its bounds.
    fn makes_any_region(&self, _: [u32; 2]) -> bool {
        self.clips
    }
}

/// The rotation's kernel: each output pixel's position taken back from its absolute
/// place, the output region's corner plus its own, then the mean of the four pixels from
/// the one it lies in, each mirrored at the bounds, and 0 where it lies outside them.
const ROTATION_WGSL: &str = r#"
struct Header {
    width: u32, height: u32, origin_x: u32, origin_y: u32,
    full_width: u32, full_height: u32, scale: f32, repeat: u32,
    input_base: u32, output_base: u32, reserved0: u32, reserved1: u32,
}
struct Params {
    header: Header,
    output_x: u32, output_y: u32, input_x: u32, input_y: u32,
    input_width: u32, bounds_x: u32, bounds_y: u32, bounds_width: u32,
    bounds_height: u32, centre_out_x: f32, centre_out_y: f32, centre_in_x: f32,
    centre_in_y: f32, cos_angle: f32, sin_angle: f32, scale: f32,
}

@group(0) @binding(0) var<storage, read> input: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> output: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> params: Params;

fn mirrored(i: i32, n: i32) -> i32 {
    if (i < 0) { return -i; }
    if (i > n - 1) { return 2 * (n - 1) - i; }
    return i;
}

fn tap(x: i32, y: i32) -> vec4<f32> {
    let ax = u32(mirrored(x, i32(params.bounds_width))) + params.bounds_x - params.input_x;
    let ay = u32(mirrored(y, i32(params.bounds_height))) + params.bounds_y - params.input_y;
    return input[ay * params.input_width + ax];
}

@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= params.header.width || id.y >= params.header.height) { return; }
    let dx = (f32(params.output_x + id.x) + 0.5) / params.scale - params.centre_out_x;
    let dy = (f32(params.output_y + id.y) + 0.5) / params.scale - params.centre_out_y;
    let x = (params.cos_angle * dx + params.sin_angle * dy + params.centre_in_x) * params.scale;
    let y = (params.cos_angle * dy - params.sin_angle * dx + params.centre_in_y) * params.scale;
    let ix = i32(floor(x)) - i32(params.bounds_x);
    let iy = i32(floor(y)) - i32(params.bounds_y);
    var value = vec4<f32>(0.0);
    if (ix >= 0 && iy >= 0 && ix < i32(params.bounds_width) && iy < i32(params.bounds_height)) {
        value = (tap(ix, iy) + tap(ix + 1, iy) + tap(ix, iy + 1) + tap(ix + 1, iy + 1)) * 0.25;
    }
    output[id.y * params.header.width + id.x] = value;
}
"#;

static ROTATION_KERNEL: Kernel = Kernel {
    name: "rotation",
    wgsl: ROTATION_WGSL,
    derivatives: false,
};

impl Operation for Rotation {
    fn manifest(&self) -> &'static Manifest {
        &ROTATION_MANIFEST
    }

    fn schema(&self) -> &'static Schema {
        &NO_PARAMS
    }

    fn kernel(&self) -> &'static Kernel {
        &ROTATION_KERNEL
    }

    /// Its uniforms: its output region's corner, its input's corner and width, the bounds,
    /// the two centres at full resolution, the angle's cosine and sine, and the scale.
    fn prepare(
        &self,
        _: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let [x, y, width, height] = image
            .output_region
            .expect("a geometry is told its output region");
        let (sin, cos) = self.angle.sin_cos();
        let [out_x, out_y] = centre(self.extent(input.extent));
        let [in_x, in_y] = centre(input.extent);
        let [bx, by, bw, bh] = input.bounds;
        let floats = [out_x, out_y, in_x, in_y, cos, sin, image.scale].map(f32::to_bits);
        let words = [
            x,
            y,
            input.origin[0],
            input.origin[1],
            input.width,
            bx,
            by,
            bw,
            bh,
        ];
        let params = words
            .iter()
            .chain(&floats)
            .flat_map(|word| word.to_le_bytes())
            .collect();
        Ok(Prepared {
            output: ImageDesc {
                width,
                height,
                ..*input
            },
            passes: vec![Pass::per_pixel(params, Vec::new())],
            scratch: Vec::new(),
            readouts: Vec::new(),
            notes: Vec::new(),
            deferred: Vec::new(),
        })
    }

    fn geometry(&self, _: &ParamValues, _: &ImageContext) -> Option<Box<dyn Geometry>> {
        Some(Box::new(*self))
    }
}

/// The bounds a plan tells its rotation, from its uniforms, and the region of its input
/// it reads.
fn bounds_and_input(plan: &Plan) -> ([u32; 4], [u32; 4]) {
    let index = (plan.operations.iter())
        .position(|op| op.id == "rotation")
        .unwrap();
    let words: Vec<u32> = plan.operations[index].passes[0]
        .params
        .chunks(4)
        .map(|word| u32::from_le_bytes(word.try_into().unwrap()))
        .collect();
    let input = plan.operations[index - 1].output_desc.region();
    (words[5..9].try_into().unwrap(), input)
}

/// A window of the rotated photo inside its box, which ends what the rotation's output
/// must give inside its image, as crop after rotate and perspective does.
const ROTATED_WINDOW: Window = Window([12, 10, 70, 54]);

/// The default pipeline with the rotation, then, as `after` says, the quarter turn and
/// the window.
fn rotated(raw: &Raw, after: &[&'static dyn Operation]) -> Vec<Instance<'static>> {
    let mut instances = raw.instances();
    instances.push(instance(&ROTATION));
    instances.extend(after.iter().map(|operation| instance(*operation)));
    instances
}

/// The plan of a tile at `region` of `instances`' export, `export`, as the export plans
/// it: the operations after highlight reconstruction, from its image.
fn export_tile(raw: &Raw, instances: &[Instance], export: &Plan, region: [u32; 4]) -> Plan {
    let highlights = op(export, "highlights").output_desc;
    let after: Vec<Instance> = (instances.iter())
        .filter(|i| {
            let slot = i.operation.manifest().slot;
            slot.stage != Stage::Raw || slot.order > 4.0
        })
        .cloned()
        .collect();
    let pipe = Pipe::Tile {
        region,
        resample: None,
    };
    pipeline::plan(&after, &raw.image(), highlights, pipe, &Limits::NONE).unwrap()
}

#[test]
fn the_bounds_are_the_untiled_input_region() {
    let raw = photo();
    let chains: [&[&'static dyn Operation]; 3] =
        [&[], &[&ROTATED_WINDOW], &[&Turn, &ROTATED_WINDOW]];
    for after in chains {
        let instances = rotated(&raw, after);
        let name = format!("{} after the rotation", after.len());
        let plan = |pipe| {
            pipeline::plan(&instances, &raw.image(), raw.sensor(), pipe, &Limits::NONE).unwrap()
        };
        // Untiled, the bounds are the region the rotation reads: all of the developed 98
        // by 76 image, or less of it with the window after.
        let export = plan(Pipe::Export);
        let (bounds, input) = bounds_and_input(&export);
        assert_eq!(bounds, input, "{name}: the export");
        assert_eq!(
            after.is_empty(),
            bounds == [0, 0, 98, 76],
            "{name}: {bounds:?}"
        );
        // The same in every tile, which reads a part of them.
        let [width, height] = export.extent();
        let regions = [
            [0, 0, 24, 20],
            [24, 20, 37, 29],
            [width - 13, height - 11, 13, 11],
        ];
        for region in regions {
            let tile = export_tile(&raw, &instances, &export, region);
            let (told, input) = bounds_and_input(&tile);
            assert_eq!(told, bounds, "{name}: {:?}", tile.pipe);
            assert!(
                inside(input, bounds) && input != bounds,
                "{name}: {:?}",
                tile.pipe
            );
        }
        // The viewport at 1 and the 100% view of a part of it take the export's.
        let viewport = plan(Pipe::Viewport {
            width: 1000,
            height: 1000,
        });
        assert_eq!(bounds_and_input(&viewport), (bounds, bounds), "{name}");
        let source = viewport.operations[viewport.cached[0]].output_desc;
        let pipe = Pipe::Detail {
            region: [10, 8, 30, 20],
            scale: 1.0,
        };
        let detail = pipeline::plan(&instances, &raw.image(), source, pipe, &Limits::NONE).unwrap();
        let (told, input) = bounds_and_input(&detail);
        assert_eq!(told, bounds, "{name}: the 100% view");
        assert!(
            inside(input, bounds) && input != bounds,
            "{name}: the 100% view"
        );
        // A fitted viewport's are its own untiled input region, at its scale.
        let fitted = plan(Pipe::Viewport {
            width: 40,
            height: 40,
        });
        let (told, input) = bounds_and_input(&fitted);
        assert_eq!(told, input, "{name}: the fitted viewport");
        assert_ne!(told, bounds, "{name}: the fitted viewport");
    }
}

/// The tiles of `region` of `edge` pixels across and down, from its corner.
fn grid([x, y, width, height]: [u32; 4], edge: u32) -> Vec<[u32; 4]> {
    let starts = |from: u32, length: u32| (from..from + length).step_by(edge as usize);
    starts(y, height)
        .flat_map(|top| {
            starts(x, width).map(move |left| {
                let size = [(x + width - left).min(edge), (y + height - top).min(edge)];
                [left, top, size[0], size[1]]
            })
        })
        .collect()
}

#[test]
fn a_tiles_region_holds_every_mirrored_tap_and_lies_in_the_bounds() {
    let full = [600, 400];
    let mut short = 0;
    let rotations = [
        ROTATION,
        Rotation {
            angle: -0.12,
            clips: true,
        },
    ];
    for rotation in rotations {
        for scale in [1.0_f32, 0.5, 0.37] {
            let at_scale = |size: [u32; 2]| size.map(|side| (side as f32 * scale).round() as u32);
            let input = Extent {
                full,
                scaled: at_scale(full),
                scale,
            };
            let [width, height] = at_scale(rotation.extent(full));
            // The whole output, and a window of it, as a crop after the rotation asks.
            let requirements = [
                [0, 0, width, height],
                [width / 5, height / 6, width / 2, height / 2],
            ];
            for requirement in requirements {
                let bounds = rotation.input_region(&input, requirement);
                // Tile grids off the workgroup grid of 16.
                for edge in [64, 100, 333] {
                    for tile in grid(requirement, edge) {
                        let case = format!("{} at {scale}: {tile:?} of {edge}", rotation.angle);
                        let region = rotation.tile_region(&input, tile, bounds);
                        assert!(inside(region, bounds), "{case}: {region:?} in {bounds:?}");
                        let default =
                            clip(rotation.input_region(&input, tile).map(i64::from), bounds);
                        for y in tile[1]..tile[1] + tile[3] {
                            for x in tile[0]..tile[0] + tile[2] {
                                for tap in rotation.taps(&input, bounds, [x, y]) {
                                    assert!(holds(region, tap), "{case}: ({x}, {y}) reads {tap:?}");
                                    short += usize::from(!holds(default, tap));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    // The input region of a tile alone stops a tap short, which the margin holds.
    assert!(short > 0);
}

#[test]
fn a_tiled_warp_equals_the_untiled_one_bit_for_bit() {
    let gpu = gpu();
    let chains: [&[&'static dyn Operation]; 3] =
        [&[], &[&ROTATED_WINDOW], &[&Turn, &ROTATED_WINDOW]];
    for raw in [
        photo(),
        Raw::x_trans((120, 96), [1, 3, 116, 90], [4, 5, 108, 84]),
    ] {
        for after in chains {
            let instances = rotated(&raw, after);
            let name = format!("{:?}, {} after the rotation", raw.declared, after.len());
            let whole = raw.export(&gpu, &instances, Tiling::Whole);
            let width = whole.desc.width as usize;
            // The rotated box's corners lie outside the photo, where the rotation writes 0,
            // which the operations after it make the same black; the rest is the photo.
            if after.is_empty() {
                let (corner, last) = (whole.pixels[0], whole.pixels[whole.pixels.len() - 1]);
                assert_eq!(corner, last, "{name}");
                assert!(whole.pixels.iter().any(|p| *p != corner), "{name}");
            }
            for size in [[24, 20], [37, 29], [64, 1000]] {
                let tiled = raw.export(&gpu, &instances, Tiling::Tiles(size));
                assert!(tiled.tiles > 1, "{name}: tiles of {size:?}");
                if let Some(i) = first_difference(&tiled.pixels, &whole.pixels) {
                    panic!(
                        "{name}: tiles of {size:?}: pixel ({}, {}) is {:?} tiled, {:?} whole",
                        i % width,
                        i / width,
                        tiled.pixels[i],
                        whole.pixels[i]
                    );
                }
            }
        }
    }
}

/// Runs as the operation it holds does, noting what each `prepare` is told: its output
/// region, and whether its input's bounds are its own region.
struct Told<'a> {
    inner: &'a dyn Operation,
    seen: Mutex<Vec<(Option<[u32; 4]>, bool)>>,
}

impl Operation for Told<'_> {
    fn manifest(&self) -> &'static Manifest {
        self.inner.manifest()
    }
    fn schema(&self) -> &'static Schema {
        self.inner.schema()
    }
    fn kernel(&self) -> &'static Kernel {
        self.inner.kernel()
    }
    fn defaults(&self, image: &ImageContext) -> ParamValues {
        self.inner.defaults(image)
    }
    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let own = input.bounds == input.region();
        self.seen.lock().unwrap().push((image.output_region, own));
        self.inner.prepare(params, image, input)
    }
    fn output_profile(&self, params: &ParamValues) -> Option<OutputProfile> {
        self.inner.output_profile(params)
    }
    fn tiles_whole_image_passes(&self, params: &ParamValues) -> bool {
        self.inner.tiles_whole_image_passes(params)
    }
    fn first_round_overlap(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> u32 {
        self.inner.first_round_overlap(params, image, input)
    }
    fn whole_image_at_full_resolution(&self, params: &ParamValues) -> bool {
        self.inner.whole_image_at_full_resolution(params)
    }
    fn whole_image_covers_window(&self, params: &ParamValues) -> bool {
        self.inner.whole_image_covers_window(params)
    }
    fn reads_raw_histogram(&self, params: &ParamValues) -> bool {
        self.inner.reads_raw_histogram(params)
    }
    fn geometry(&self, params: &ParamValues, image: &ImageContext) -> Option<Box<dyn Geometry>> {
        self.inner.geometry(params, image)
    }
}

#[test]
fn the_output_region_is_told_to_a_geometry_alone() {
    let raw = photo();
    let chains: [&[&'static dyn Operation]; 2] = [&[&Turn, &ROTATED_WINDOW], &[]];
    for after in chains {
        // Without the rotation too, a plan with no geometry.
        let instances = match after.is_empty() {
            true => raw.instances(),
            false => rotated(&raw, after),
        };
        let told: Vec<Told> = (instances.iter())
            .map(|i| Told {
                inner: i.operation,
                seen: Mutex::new(Vec::new()),
            })
            .collect();
        let watched: Vec<Instance> = (instances.iter().zip(&told))
            .map(|(i, told)| Instance {
                operation: told,
                params: i.params.clone(),
                number: 0,
                second_slot: false,
            })
            .collect();
        let viewport = Pipe::Viewport {
            width: 40,
            height: 40,
        };
        let mut geometries = 0;
        // What each prepare of the plan just made saw.
        let mut check = |name: &str, plan: &Plan| {
            for told in &told {
                let id = told.manifest().id;
                let seen = std::mem::take(&mut *told.seen.lock().unwrap());
                let geometry = ["rotation", "turn", "window"].contains(&id);
                for (output_region, own) in seen {
                    if geometry {
                        let made = op(plan, id).output_desc.region();
                        assert_eq!(output_region, Some(made), "{name}: {id}");
                        geometries += 1;
                    } else {
                        assert_eq!(output_region, None, "{name}: {id}");
                        assert!(own, "{name}: {id}'s bounds");
                    }
                }
            }
        };
        let plan = |pipe| {
            pipeline::plan(&watched, &raw.image(), raw.sensor(), pipe, &Limits::NONE).unwrap()
        };
        let export = plan(Pipe::Export);
        check("export", &export);
        check("viewport", &plan(viewport));
        check(
            "tile",
            &export_tile(&raw, &watched, &export, [24, 20, 37, 29]),
        );
        assert_eq!(geometries > 0, !after.is_empty());
    }
}

#[test]
fn a_tile_region_outside_the_bounds_is_refused() {
    // A rotation whose tile's region is grown past its bounds, before a window that ends
    // them inside its input.
    let image = ImageContext::full(60, 40);
    let window = Window([6, 5, 40, 25]);
    let plan = |rotation: &Rotation, pipe| {
        let instances = [instance(rotation), instance(&window)];
        pipeline::plan(
            &instances,
            &image,
            ImageDesc::rgba(60, 40),
            pipe,
            &Limits::NONE,
        )
    };
    let leaky = Rotation {
        clips: false,
        ..ROTATION
    };
    // Untiled it reads its bounds, as every geometry does.
    assert!(plan(&leaky, Pipe::Export).is_ok());
    let corner = Pipe::Tile {
        region: [0, 0, 10, 10],
        resample: None,
    };
    assert!(plan(&ROTATION, corner).is_ok());
    match plan(&leaky, corner) {
        Err(PlanError::Geometry { operation, what }) => assert_eq!(
            format!("{operation}: {what}"),
            "rotation: its tile's region leaves its bounds"
        ),
        other => panic!("{:?}", other.map(|plan| plan.operations.len())),
    }
}

/// Rotate and perspective at test 0018's shifts and shear, rotated 3°, its margins
/// those of a largest-area crop, so its output is cropped and offset by the clip.
fn ashift_values() -> ParamValues {
    let mut values = ParamValues::new();
    for (name, value) in [
        ("rotation", 3.0),
        ("lensshift_v", 0.087),
        ("lensshift_h", -0.111),
        ("shear", 0.06),
        ("cl", 0.05),
        ("cr", 0.93),
        ("ct", 0.04),
        ("cb", 0.97),
    ] {
        values.set(name, Value::Float(value));
    }
    values
}

/// `instances` with rotate and perspective at [`ashift_values`].
fn with_ashift(mut instances: Vec<Instance<'static>>) -> Vec<Instance<'static>> {
    instances.push(Instance {
        operation: &Ashift,
        params: ashift_values(),
        number: 0,
        second_slot: false,
    });
    instances
}

/// `instances` with rotate and perspective at [`ashift_values`] but margins that keep the
/// photo's middle, so the warp reads only part of its stage.
fn with_ashift_middle(mut instances: Vec<Instance<'static>>) -> Vec<Instance<'static>> {
    let mut middle = ashift_values();
    for (name, value) in [("cl", 0.25), ("cr", 0.75), ("ct", 0.25), ("cb", 0.75)] {
        middle.set(name, Value::Float(value));
    }
    instances.push(Instance {
        operation: &Ashift,
        params: middle,
        number: 0,
        second_slot: false,
    });
    instances
}

/// Rotate and perspective with both lens shifts at their soft ends, shear and a turn,
/// uncropped: on the tests' photos the horizon, the line where the inverse homography's
/// w is 0, cuts the output's top-left corner, outside the photo's image but inside the
/// box of its corners (#1165).
fn ashift_horizon_values() -> ParamValues {
    let mut values = ashift_values();
    for (name, value) in [
        ("rotation", -20.0),
        ("lensshift_v", -1.0),
        ("lensshift_h", -1.0),
        ("shear", -0.2),
        ("cl", 0.0),
        ("cr", 1.0),
        ("ct", 0.0),
        ("cb", 1.0),
    ] {
        values.set(name, Value::Float(value));
    }
    values
}

/// Whether the horizon crosses the top-left `corner` of output `size` through rotate and
/// perspective at `values`, where that corner reads the photo: the inverse's w at its
/// corners differs in sign, and one of its pixels maps back inside the photo. Every tiling
/// starts at the output's origin, so a corner no larger than any tile size lies in each
/// tiling's first tile.
fn horizon_crosses_corner(
    values: &ParamValues,
    image: &ImageContext,
    size: [u32; 2],
    corner: [u32; 2],
) -> bool {
    use apertrust_color::perspective::mat3mulv;
    let params = Ashift.schema().resolve(values).unwrap();
    let warp = ashift::geometry(&params, image).unwrap();
    let stage = [image.width, image.height];
    assert_eq!(warp.extent(stage), size);
    let inverse = warp.inverse_matrix(stage);
    let clip = warp.clip(size, 1.0);
    let back = |x: u32, y: u32| mat3mulv(&inverse, [x as f32 + clip[0], y as f32 + clip[1], 1.0]);
    let in_photo = |[x, y, w]: [f32; 3]| {
        (0.0..stage[0] as f32).contains(&(x / w)) && (0.0..stage[1] as f32).contains(&(y / w))
    };
    let [right, bottom] = [corner[0].min(size[0]), corner[1].min(size[1])];
    let w = [
        [0, 0],
        [right - 1, 0],
        [0, bottom - 1],
        [right - 1, bottom - 1],
    ]
    .map(|[x, y]| back(x, y)[2]);
    w.iter().any(|w| *w < 0.0)
        && w.iter().any(|w| *w > 0.0)
        && (0..bottom).any(|y| (0..right).any(|x| in_photo(back(x, y))))
}

#[test]
fn a_tiled_ashift_export_equals_the_untiled_one() {
    // Bayer and X-Trans, tiles off the workgroup's 16-pixel grid and one as tall as the
    // photo: each tile's taps, mirrored at the bounds, read what the untiled warp reads.
    // Cropped by the margins, and uncropped at the lens shifts' soft ends, where the
    // horizon crosses the top-left tile, which reads the photo, so the image of that tile is unbounded
    // on either side of it (#1144).
    let gpu = gpu();
    for raw in [
        photo(),
        Raw::x_trans((120, 96), [1, 3, 116, 90], [4, 5, 108, 84]),
    ] {
        let image = raw.image();
        for (values, horizon) in [(ashift_values(), false), (ashift_horizon_values(), true)] {
            let mut instances = raw.instances();
            instances.push(Instance {
                operation: &Ashift,
                params: values.clone(),
                number: 0,
                second_slot: false,
            });
            let whole = raw.export(&gpu, &instances, Tiling::Whole);
            let [.., width, height] = raw.declared;
            let size = [whole.desc.width, whole.desc.height];
            // Cropped by the margins, so smaller than the photo; the horizon's uncropped.
            assert!(horizon || size[0] < width && size[1] < height, "{size:?}");
            // The smallest tile size, which lies in each tiling's first tile.
            assert_eq!(
                horizon_crosses_corner(&values, &image, size, [24, 20]),
                horizon,
                "{:?}: the horizon and the top-left tile",
                raw.declared
            );
            for tiles in [[24, 20], [37, 29], [64, 1000]] {
                let tiled = raw.export(&gpu, &instances, Tiling::Tiles(tiles));
                assert!(tiled.tiles > 1, "{tiles:?}");
                if let Some(i) = first_difference(&tiled.pixels, &whole.pixels) {
                    panic!(
                        "{:?}, {horizon}, tiles of {tiles:?}: pixel ({}, {}) is {:?} tiled, \
                         {:?} whole",
                        raw.declared,
                        i % size[0] as usize,
                        i / size[0] as usize,
                        tiled.pixels[i],
                        whole.pixels[i]
                    );
                }
            }
        }
    }
}

#[test]
fn ashift_then_orientation() {
    // Orientation after rotate and perspective turns its output as darktable turns its
    // buffer, bit for bit, every operation after it per pixel.
    let gpu = gpu();
    let raw = photo();
    let rotated = raw.export(&gpu, &with_ashift(oriented(&raw, 1)), Tiling::Whole);
    let size = [rotated.desc.width, rotated.desc.height];
    for bits in [3, 5, 6] {
        let turned = raw.export(&gpu, &with_ashift(oriented(&raw, bits + 1)), Tiling::Whole);
        let expected = flipped(&rotated.pixels, size, bits);
        assert_eq!(first_difference(&turned.pixels, &expected), None, "{bits}");
        let sides = if bits & 4 != 0 {
            [size[1], size[0]]
        } else {
            size
        };
        assert_eq!([turned.desc.width, turned.desc.height], sides, "{bits}");
    }
}

#[test]
fn a_window_wholly_off_the_warped_photo_is_the_exports_corner() {
    // Rotate and perspective at 45°, then a window of its output's lower-right corner,
    // which lies off the photo: the window's region maps wholly past the warp's input,
    // where the warp keeps one pixel of it, so the plan holds. It renders the corner of
    // the export without the window, bit for bit, every pixel the photo's 0 developed.
    let gpu = gpu();
    let raw = photo();
    let mut rotated = ParamValues::new();
    rotated.set("rotation", Value::Float(45.0));
    let mut instances = raw.instances();
    instances.push(Instance {
        operation: &Ashift,
        params: rotated,
        number: 0,
        second_slot: false,
    });
    let whole = raw.export(&gpu, &instances, Tiling::Whole);
    let [width, height] = [whole.desc.width, whole.desc.height];
    let corner = [width - 8, height - 8, 8, 8];
    instances.push(instance(Box::leak(Box::new(Window(corner)))));
    let off = raw.export(&gpu, &instances, Tiling::Whole);
    assert_eq!([off.desc.width, off.desc.height], [8, 8]);
    let expected = windowed(&whole.pixels, width, corner);
    assert_eq!(first_difference(&off.pixels, &expected), None);
    let first = expected[0];
    assert!(expected.iter().all(|p| *p == first), "{expected:?}");
}

#[test]
fn an_export_at_a_size_through_ashift_plans_and_tiles_as_it_runs_whole() {
    // Rotate and perspective at an export's size, as darktable's export runs it (decision
    // 16): without high quality at the export's scale, after the resample in the stage it
    // reads; with it, or above 1, at full resolution before finalscale's place. Bayer and
    // X-Trans, the photo as it is and turned by orientation after the warp: each tiled
    // export is the whole one, bit for bit.
    let gpu = gpu();
    for raw in [
        photo(),
        Raw::x_trans((120, 96), [1, 3, 116, 90], [4, 5, 108, 84]),
    ] {
        let image = raw.image();
        for instances in [
            with_ashift(raw.instances()),
            with_ashift(oriented(&raw, 6)),
            with_ashift_middle(raw.instances()),
        ] {
            let extent = pipeline::plan(
                &instances,
                &image,
                raw.sensor(),
                Pipe::Export,
                &Limits::NONE,
            )
            .unwrap()
            .extent();
            for (scale, finalscale) in [
                (0.5, false),
                (0.5, true),
                (1.0 / 3.0, false),
                (1.0 / 3.0, true),
                (2.0, true),
            ] {
                let resample = pipeline::Resample {
                    output: extent.map(|side| (scale * f64::from(side)).floor() as u32),
                    scale: scale as f32,
                    finalscale,
                };
                let plan = pipeline::plan(
                    &instances,
                    &image,
                    raw.sensor(),
                    Pipe::Resampled(resample),
                    &Limits::NONE,
                )
                .unwrap();
                let at = |id| plan.operations.iter().position(|op| op.id == id).unwrap();
                let warped = at("ashift");
                assert_eq!(
                    at("resample") < warped,
                    !finalscale,
                    "{scale}, {finalscale}"
                );
                // The stage it reads at its scale is that stage's `Extent::scaled`.
                let read = plan.operations[warped - 1].output_desc;
                let warp_scale = if finalscale { 1.0 } else { scale };
                assert_eq!(
                    read.scaled_extent,
                    read.extent
                        .map(|side| (warp_scale * f64::from(side)).round() as u32),
                    "{scale}, {finalscale}: the warp's input stage at its scale"
                );
                // Untiled, it reads its bounds, what the output or, at finalscale's
                // place, the resample after it asks (decision 25): its uniforms' last
                // words before the tangents. At finalscale's place it makes the whole
                // stage from them, reading its taps of it, inside them (decision 153).
                let words: Vec<u32> = plan.operations[warped].passes[0]
                    .params
                    .chunks(4)
                    .map(|word| u32::from_le_bytes(word.try_into().unwrap()))
                    .collect();
                let bounds: [u32; 4] = words[24..28].try_into().unwrap();
                match finalscale {
                    true => assert!(inside(read.region(), bounds), "{scale}: the bounds"),
                    false => assert_eq!(bounds, read.region(), "{scale}: the bounds"),
                }
                // Without high quality the resample makes those bounds from their own
                // corner, its input from their start over the scale, truncated, as
                // darktable's demosaic takes its region back (`modify_roi_in`).
                if !finalscale {
                    let resampled = plan.operations[at("resample") - 1].output_desc;
                    let [x, y, ..] = bounds.map(|side| (side as f32 / resample.scale) as u32);
                    assert_eq!(resampled.origin, [x, y], "{scale}: the resample's input");
                }
                let exported = |tiling| {
                    pollster::block_on(export_at(
                        &gpu,
                        &instances,
                        &image,
                        raw.upload(&gpu),
                        tiling,
                        Some(resample),
                    ))
                    .unwrap()
                };
                let whole = exported(Tiling::Whole);
                assert_eq!([whole.desc.width, whole.desc.height], resample.output);
                // Halves and thirds of the output, off the workgroup's grid.
                let [w, h] = resample.output;
                for tiles in [
                    [w.div_ceil(2), h.div_ceil(2)],
                    [w.div_ceil(3), h.div_ceil(3)],
                ] {
                    let tiled = exported(Tiling::Tiles(tiles));
                    assert!(tiled.tiles > 1, "{tiles:?}");
                    assert_eq!(
                        first_difference(&tiled.pixels, &whole.pixels),
                        None,
                        "{:?} at {scale}, finalscale {finalscale}, tiles of {tiles:?}",
                        raw.declared
                    );
                }
            }
        }
    }
}

#[test]
fn haze_removal_before_a_cropping_ashift_tiles_at_a_size_as_it_runs_whole() {
    // Haze removal's whole-image passes cover the part of its stage rotate and
    // perspective's margins need, the window (decision 16): at full size, and at a size,
    // without high quality before the resample, the window what the resample reads of the
    // warp's bounds, and with it before the warp at full resolution. Each tiled export is
    // the whole one, bit for bit.
    use apertrust_operations::hazeremoval::{self, HazeRemoval};
    let gpu = gpu();
    let raw = photo();
    let image = raw.image();
    let mut instances = with_ashift_middle(raw.instances());
    instances.push(Instance {
        operation: &HazeRemoval,
        params: hazeremoval::values(&hazeremoval::Settings {
            strength: 0.6,
            distance: 0.5,
        }),
        number: 0,
        second_slot: false,
    });
    let extent = pipeline::extent(&instances, &image).unwrap();
    let at = |scale: f64, finalscale| pipeline::Resample {
        output: extent.map(|side| (scale * f64::from(side)).floor() as u32),
        scale: scale as f32,
        finalscale,
    };
    for resample in [
        None,
        Some(at(0.5, false)),
        Some(at(1.0 / 3.0, false)),
        Some(at(0.5, true)),
    ] {
        let pipe = resample.map_or(Pipe::Export, Pipe::Resampled);
        let plan = pipeline::plan(&instances, &image, raw.sensor(), pipe, &Limits::NONE).unwrap();
        // It makes only part of its stage at full resolution, what the next operation
        // reads untiled, and is told that part as its window.
        let haze = op(&plan, "hazeremoval");
        let region = haze.output_desc.region();
        assert_ne!(
            region,
            [0, 0, haze.extent[0], haze.extent[1]],
            "{resample:?}"
        );
        assert_eq!(haze.window, Some(region), "{resample:?}");
        let exported = |tiling| {
            pollster::block_on(export_at(
                &gpu,
                &instances,
                &image,
                raw.upload(&gpu),
                tiling,
                resample,
            ))
            .unwrap()
        };
        let whole = exported(Tiling::Whole);
        let [w, h] = [whole.desc.width, whole.desc.height];
        for tiles in [
            [w.div_ceil(2), h.div_ceil(2)],
            [w.div_ceil(3), h.div_ceil(3)],
        ] {
            let tiled = exported(Tiling::Tiles(tiles));
            assert_eq!(tiled.rounds, 2, "{resample:?}");
            let difference = first_difference(&tiled.pixels, &whole.pixels);
            assert_eq!(difference, None, "{resample:?}, tiles of {tiles:?}");
        }
    }
}

#[test]
fn the_size_at_a_size_is_the_exports() {
    // The output's size at a size through rotate and perspective is darktable's double
    // floor of the extent its margins crop, which the export makes, with and without
    // high quality.
    use apertrust_engine::export_job;
    use apertrust_export::size::Request;
    use apertrust_export::{Format, png};
    let gpu = gpu();
    let raw = photo();
    let image = raw.image();
    let instances = with_ashift(raw.instances());
    let params = Ashift.schema().resolve(&ashift_values()).unwrap();
    let cropped = ashift::geometry(&params, &image)
        .unwrap()
        .extent([image.width, image.height]);
    assert!(cropped[0] < image.width && cropped[1] < image.height);
    let scale = (40.0 / f64::from(cropped[0])).min(40.0 / f64::from(cropped[1]));
    let expected = cropped.map(|side| (scale * f64::from(side)).floor() as u32);
    let format = Format::Png(png::Options::default());
    for high_quality in [false, true] {
        let request = Request {
            width: 40,
            height: 40,
            high_quality,
            ..Request::default()
        };
        let (resample, extent) = export_job::size(
            &request,
            &format,
            &instances,
            &image,
            raw.sensor(),
            &Limits::NONE,
        )
        .unwrap();
        assert_eq!(extent, cropped);
        let resample = resample.expect("a size");
        assert_eq!(resample.output, expected, "{high_quality}");
        assert_eq!(resample.finalscale, high_quality);
        let exported = pollster::block_on(export_at(
            &gpu,
            &instances,
            &image,
            raw.upload(&gpu),
            Tiling::Whole,
            Some(resample),
        ))
        .unwrap();
        assert_eq!([exported.desc.width, exported.desc.height], expected);
    }
}

#[test]
fn a_picker_area_maps_through_ashift() {
    // A colour picker's area in the photo's coordinates, back through orientation and
    // rotate and perspective to the original image: each corner through both maps'
    // `backward` at full resolution, last first, and forward again to the area.
    let developed = [98, 76];
    let image = ImageContext::full(developed[0], developed[1]);
    let params = Ashift.schema().resolve(&ashift_values()).unwrap();
    let ashift = ashift::geometry(&params, &image).unwrap();
    let rotated = ashift.extent(developed);
    let turn = FlipGeometry(6);
    let photo = turn.extent(rotated);
    let geometries = Geometries::new(
        developed,
        vec![
            (developed, Box::new(ashift) as Box<dyn Geometry>),
            (rotated, Box::new(turn)),
        ],
    );
    assert_eq!(geometries.aspect(), photo[0] as f32 / photo[1] as f32);
    let back = |[x, y]: [f32; 2]| {
        let at = turn.backward(rotated, [x * photo[0] as f32, y * photo[1] as f32]);
        let [x, y] = ashift.backward(developed, at.unwrap()).unwrap();
        [x / developed[0] as f32, y / developed[1] as f32]
    };
    let area = [0.3, 0.2, 0.7, 0.6];
    let Place::Area(corners) = Place::of(Region::Area(area), &geometries) else {
        panic!("an area");
    };
    let [left, top, right, bottom] = area;
    for (corner, at) in
        corners
            .iter()
            .zip([[left, top], [right, bottom], [right, top], [left, bottom]])
    {
        assert_eq!(*corner, back(at), "{at:?}");
    }
    // Not the area's own corners: the warp moved them.
    assert_ne!(corners[0], [left, top]);
    let Region::Area(again) = Place::Area(corners).region(&geometries) else {
        panic!("an area");
    };
    for (a, b) in again.iter().zip(area) {
        assert!((a - b).abs() < 1e-3, "{again:?} against {area:?}");
    }
}

/// Crop's parameters: the frame, left, top, right and bottom, and the aspect,
/// `ratio_d` and `ratio_n`.
fn crop_values(frame: [f32; 4], [ratio_d, ratio_n]: [i64; 2]) -> ParamValues {
    let mut values = ParamValues::new();
    for (name, value) in ["cx", "cy", "cw", "ch"].into_iter().zip(frame) {
        values.set(name, Value::Float(value));
    }
    values.set("ratio_d", Value::Int(ratio_d));
    values.set("ratio_n", Value::Int(ratio_n));
    values
}

fn cropped(frame: [f32; 4], ratio: [i64; 2]) -> Instance<'static> {
    Instance {
        operation: &Crop,
        params: crop_values(frame, ratio),
        number: 0,
        second_slot: false,
    }
}

#[test]
fn a_high_quality_export_at_a_size_through_crop_tiles_as_it_runs_whole() {
    // At finalscale's place after crop, which runs no pass, its output its input region
    // moved: at a third finalscale reads a row or a column short of the window, and the
    // untiled plan makes what it reads through crop. Bayer and X-Trans, whole and tiled,
    // bit for bit.
    let gpu = gpu();
    for raw in [
        photo(),
        Raw::x_trans((120, 96), [1, 3, 116, 90], [4, 5, 108, 84]),
    ] {
        let image = raw.image();
        for (frame, ratio) in [
            ([0.213, 0.087, 0.677, 0.541], [0, 0]),
            ([0.05, 0.04, 0.9503, 0.94142], [3, 2]),
        ] {
            let mut instances = raw.instances();
            instances.push(cropped(frame, ratio));
            let plan = pipeline::plan(
                &instances,
                &image,
                raw.sensor(),
                Pipe::Export,
                &Limits::NONE,
            );
            let extent = plan.unwrap().extent();
            for scale in [0.5, 1.0 / 3.0] {
                let resample = pipeline::Resample {
                    output: extent.map(|side| (scale * f64::from(side)).floor() as u32),
                    scale: scale as f32,
                    finalscale: true,
                };
                let at = format!("{:?}, {frame:?} {ratio:?} at {scale}", raw.declared);
                // At a third finalscale reads a row or a column short of the window, where
                // the untiled plan once asked crop for more than its input region.
                let short = [0, 1].map(|axis| {
                    let (output, image) = (resample.output[axis], extent[axis]);
                    input_length(output, resample.scale, image, true) < image
                });
                assert!(
                    scale == 0.5 || short.contains(&true),
                    "{at}: finalscale reads the whole window"
                );
                let exported = |tiling| {
                    pollster::block_on(export_at(
                        &gpu,
                        &instances,
                        &image,
                        raw.upload(&gpu),
                        tiling,
                        Some(resample),
                    ))
                    .unwrap_or_else(|error| panic!("{at}, {tiling:?}: {error}"))
                };
                let whole = exported(Tiling::Whole);
                assert_eq!([whole.desc.width, whole.desc.height], resample.output);
                // Halves and thirds of the output, off the workgroup's grid.
                let [w, h] = resample.output;
                for tiles in [
                    [w.div_ceil(2), h.div_ceil(2)],
                    [w.div_ceil(3), h.div_ceil(3)],
                ] {
                    let tiled = exported(Tiling::Tiles(tiles));
                    assert!(tiled.tiles > 1, "{at}, tiles of {tiles:?}");
                    let difference = first_difference(&tiled.pixels, &whole.pixels);
                    assert_eq!(difference, None, "{at}, tiles of {tiles:?}");
                }
            }
        }
    }
}

#[test]
fn an_export_through_crop_is_the_window() {
    // Through the default pipeline, whose operations after crop work pixel by pixel, an
    // export with crop is the export without it, windowed on the CPU at darktable's
    // window: the size `modify_roi_out` gives, from the corner `modify_roi_in` reads,
    // `cx` and `cy`'s, which an exact aspect's alignment leaves (`docs/ports/crop.md`).
    // Bit for bit, whole and in tiles, Bayer and X-Trans.
    let gpu = gpu();
    for raw in [
        photo(),
        Raw::x_trans((120, 96), [1, 3, 116, 90], [4, 5, 108, 84]),
    ] {
        let plain = raw.export(&gpu, &raw.instances(), Tiling::Whole);
        let developed = [plain.desc.width, plain.desc.height];
        for (frame, ratio) in [
            ([0.213, 0.087, 0.677, 0.541], [0, 0]),
            ([0.05, 0.04, 0.9503, 0.94142], [3, 2]),
        ] {
            let mut instances = raw.instances();
            instances.push(cropped(frame, ratio));
            let [.., width, height] = apertrust_color::crop::window(
                developed,
                frame,
                [ratio[0] as i32, ratio[1] as i32],
                true,
            );
            let corner = [0, 1].map(|axis| (developed[axis] as f32 * frame[axis]) as u32);
            let expected = windowed(
                &plain.pixels,
                developed[0],
                [corner[0], corner[1], width, height],
            );
            for tiling in [Tiling::Whole, Tiling::Tiles([24, 20])] {
                let through = raw.export(&gpu, &instances, tiling);
                assert_eq!((through.desc.width, through.desc.height), (width, height));
                if let Some(i) = first_difference(&through.pixels, &expected) {
                    panic!(
                        "{frame:?} {ratio:?}, {tiling:?}: pixel ({}, {}) is {:?}, {:?} windowed",
                        i as u32 % width,
                        i as u32 / width,
                        through.pixels[i],
                        expected[i]
                    );
                }
            }
        }
    }
}

/// Crop with its kernel run: a pass reading its input region at the window, as a mask's
/// warp will (decision 34).
struct CropKernel;

impl Operation for CropKernel {
    fn manifest(&self) -> &'static Manifest {
        Crop.manifest()
    }

    fn schema(&self) -> &'static Schema {
        Crop.schema()
    }

    fn kernel(&self) -> &'static Kernel {
        Crop.kernel()
    }

    fn prepare(
        &self,
        params: &ParamValues,
        image: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let mut prepared = Crop.prepare(params, image, input)?;
        let [x, y, ..] = image.output_region.expect("a geometry's output region");
        let corner = [input.origin[0] - x, input.origin[1] - y];
        prepared.passes = vec![crop::kernel_pass(input, corner)];
        Ok(prepared)
    }

    fn geometry(&self, params: &ParamValues, image: &ImageContext) -> Option<Box<dyn Geometry>> {
        Crop.geometry(params, image)
    }
}

#[test]
fn crops_kernel_is_its_backward_map() {
    // The kernel dispatched in place of the translation gives the translation's image, bit
    // for bit, in an export whole and in tiles and in the viewport at a half.
    let gpu = gpu();
    let size = [64, 44];
    let image = ImageContext::full(size[0], size[1]);
    let source = scene(size);
    let upload = || GpuImage::upload(&gpu, size[0], size[1], &source).unwrap();
    for (frame, ratio) in [
        ([0.1, 0.2, 0.75, 0.9], [0, 0]),
        ([0.3, 0.0, 1.0, 0.6], [3, 2]),
    ] {
        let params = crop_values(frame, ratio);
        let with = |operation: &'static dyn Operation| {
            [Instance {
                operation,
                params: params.clone(),
                number: 0,
                second_slot: false,
            }]
        };
        for tiling in [Tiling::Whole, Tiling::Tiles([24, 20])] {
            let exported = |instances: &[Instance]| {
                pollster::block_on(export(&gpu, instances, &image, upload(), tiling))
                    .unwrap()
                    .pixels
            };
            let (kernel, translation) = (exported(&with(&CropKernel)), exported(&with(&Crop)));
            assert_eq!(
                first_difference(&kernel, &translation),
                None,
                "{frame:?} {tiling:?}"
            );
        }
        let pipe = Pipe::Viewport {
            width: 20,
            height: 20,
        };
        let frame_of = |instances: &[Instance]| {
            let plan = pipeline::plan(instances, &image, upload().desc(), pipe, &Limits::of(&gpu))
                .unwrap();
            let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, upload())).unwrap();
            pipeline.render(&gpu).unwrap();
            pipeline.output().download(&gpu).unwrap()
        };
        let (kernel, translation) = (frame_of(&with(&CropKernel)), frame_of(&with(&Crop)));
        assert_eq!(
            first_difference(&kernel, &translation),
            None,
            "{frame:?} in the viewport"
        );
    }
}

#[test]
fn the_viewport_of_a_cropped_photo_is_its_export_downscaled() {
    // An 80 by 60 photo cropped at (8, 12) to 40 by 36, freehand, so its window is the
    // export's, and fitted to half its size, so the downscale's footprints are 2 by 2. Up
    // to exposure, which is affine, as in the turned photo's test.
    let gpu = gpu();
    let raw = Raw::bayer((90, 70), [2, 2, 86, 66], [5, 4, 80, 60]);
    let mut instances: Vec<Instance> = raw
        .instances()
        .into_iter()
        .filter(|i| i.operation.manifest().slot.order <= 21.0)
        .collect();
    instances.push(cropped([0.1, 0.2, 0.6, 0.8], [0, 0]));
    let exported = raw.export(&gpu, &instances, Tiling::Whole);
    assert_eq!((exported.desc.width, exported.desc.height), (40, 36));
    let expected = downscale(&exported.pixels, [40, 36], [20, 18]);
    let pipe = Pipe::Viewport {
        width: 20,
        height: 18,
    };
    let plan = pipeline::plan(
        &instances,
        &raw.image(),
        raw.sensor(),
        pipe,
        &Limits::of(&gpu),
    )
    .unwrap();
    // The downscale makes the window alone, with no copy after it.
    assert!(plan.operations.iter().all(|op| op.id != "region"));
    assert_eq!(op(&plan, "downscale").output_desc.region(), [4, 6, 20, 18]);
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, raw.upload(&gpu))).unwrap();
    pipeline.render(&gpu).unwrap();
    let frame = pipeline.output().download(&gpu).unwrap();
    assert_eq!(frame.len(), 20 * 18);
    for (i, (a, b)) in frame.iter().zip(&expected).enumerate() {
        for c in 0..4 {
            let tolerance = 1e-6 * a[c].abs().max(b[c].abs()).max(1.0);
            assert!(
                (a[c] - b[c]).abs() <= tolerance,
                "pixel ({}, {}): {a:?} in the viewport, {b:?} downscaled",
                i % 20,
                i / 20
            );
        }
    }
}
