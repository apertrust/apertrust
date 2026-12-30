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

//! A slow drag's frozen step in the fitted viewport (decision 176; `docs/engine.md`, The
//! live frame in bounded submissions), with an operation of the test's own that marks one
//! frozen pass, the image's mean, and keeps it in a scratch buffer no pass it reruns
//! writes: a step over an exposure drag skips that pass, and one back at the first
//! value equals the full render bit for bit; a change of the operation's own bytes reruns
//! every pass; the exact render after a frozen step, the release's and a cancel's, equals
//! a fresh one, with an operation after it whose whole-image pass is not marked too, and
//! the release's plan counts as not rendered; a frozen step in chunks skips the pass as
//! one in a single submission; a plan of the ordinary layout freezes nothing; and a
//! drag's cost leaves out the frozen passes of the operations it is given.

mod common;

use common::raw::Raw;

use apertrust_engine::gpu::{GpuContext, GpuOptions};
use apertrust_engine::pipeline::{self, Chunking, Instance, Limits, Pipe, Pipeline, Plan};
use apertrust_plugin::{
    Binding, Domain, ImageContext, ImageDesc, Kernel, Kind, Manifest, Operation, Param,
    ParamValues, Pass, PassKind, PrepareError, Prepared, Resource, Schema, Scratch, Slot, Stage,
    Value,
};

const VIEWPORT: Pipe = Pipe::Viewport {
    width: 100,
    height: 75,
};

/// Its pass of the whole image's mean, the one it marks frozen.
const MEAN: &str = "mean";
/// Its rerun whole-image pass, each pixel less the mean.
const CENTRE: &str = "centre";
/// Its `main`, labelled with its ID.
const ID: &str = "centred";

const WGSL: &str = r#"
struct Uniforms {
    width: u32, height: u32, origin_x: u32, origin_y: u32,
    full_width: u32, full_height: u32, scale: f32, repeat: u32,
    input_base: u32, output_base: u32, reserved0: u32, reserved1: u32,
    gain: f32, image_width: u32, image_height: u32, reserved2: u32,
}

@group(0) @binding(0) var<storage, read> source: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> written: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> u: Uniforms;
@group(0) @binding(10) var<storage, read_write> image_mean: array<vec4<f32>>;
@group(0) @binding(11) var<storage, read_write> centred: array<vec4<f32>>;

@compute @workgroup_size(16, 16)
fn mean(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x > 0u || id.y > 0u) { return; }
    let count = u.image_width * u.image_height;
    var sum = vec4<f32>(0.0);
    for (var i = 0u; i < count; i++) {
        sum += source[i];
    }
    image_mean[0] = sum / f32(count);
}

@compute @workgroup_size(16, 16)
fn centre(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= u.width || id.y >= u.height) { return; }
    let i = id.y * u.width + id.x;
    centred[i] = source[i] - image_mean[0];
}

@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= u.width || id.y >= u.height) { return; }
    let i = id.y * u.width + id.x;
    let mean = image_mean[0];
    written[i] = vec4<f32>(u.gain * centred[i].rgb + 2.0 * mean.rgb, source[i].a);
}
"#;

static KERNEL: Kernel = Kernel {
    name: ID,
    wgsl: WGSL,
    derivatives: false,
};

static SCHEMA: Schema = Schema {
    version: 1,
    params: &[Param {
        name: "gain",
        kind: Kind::Float {
            default: 1.0,
            min: 0.0,
            max: 2.0,
        },
    }],
};

static MANIFEST: Manifest = Manifest {
    id: ID,
    version: 1,
    slot: Slot {
        stage: Stage::WorkingSpace,
        order: 45.25,
    },
    second_slot: None,
    domain: Domain::Scene,
    layers: false,
    differentiable: false,
    radius: 0,
    default_enabled: true,
    photo_mode_views: &[],
    views: &[],
    readouts: &[],
    provenance: None,
    notes: &[],
};

/// A guided filter's shape at its smallest: the input's mean into scratch 0, the one pass
/// it marks frozen; each pixel less the mean into scratch 1, a whole-image pass it
/// reruns; and `main`, the centred pixel times `gain` plus twice the mean, so a frozen
/// mean shows. No pass it reruns writes scratch 0, in either layout. Its mean is frozen
/// where `frozen`, an ordinary whole-image pass where not.
struct Centred {
    frozen: bool,
}

impl Operation for Centred {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }
    fn schema(&self) -> &'static Schema {
        &SCHEMA
    }
    fn kernel(&self) -> &'static Kernel {
        &KERNEL
    }
    fn prepare(
        &self,
        params: &ParamValues,
        _: &ImageContext,
        input: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        let uniforms: Vec<u8> = [params.float("gain").to_bits(), input.width, input.height, 0]
            .iter()
            .flat_map(|word| word.to_le_bytes())
            .collect();
        let pass = |entry_point, kind, bindings: &[(u32, Resource)]| Pass {
            entry_point,
            kind,
            bindings: [(2, Resource::Uniforms)]
                .iter()
                .chain(bindings)
                .map(|&(binding, resource)| Binding::new(binding, resource))
                .collect(),
            ..Pass::per_pixel(uniforms.clone(), Vec::new())
        };
        let mean = Pass {
            size: Some([1, 1]),
            frozen_in_drag: self.frozen,
            ..pass(
                MEAN,
                PassKind::Reduction,
                &[(0, Resource::Input), (10, Resource::Scratch(0))],
            )
        };
        let centre = pass(
            CENTRE,
            PassKind::Reduction,
            &[
                (0, Resource::Input),
                (10, Resource::Scratch(0)),
                (11, Resource::Scratch(1)),
            ],
        );
        let main = pass(
            "main",
            PassKind::PerPixel,
            &[
                (0, Resource::Input),
                (1, Resource::Output),
                (10, Resource::Scratch(0)),
                (11, Resource::Scratch(1)),
            ],
        );
        Ok(Prepared {
            passes: vec![mean, centre, main],
            scratch: vec![Scratch { bytes: 16 }, Scratch::per_pixel(input, 16)],
            ..Prepared::per_pixel(input, Vec::new(), Vec::new())
        })
    }
}

fn gpu() -> GpuContext {
    pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software")
}

/// The synthetic Bayer and X-Trans raws, of 200 × 150, twice the viewport.
fn photos() -> [(&'static str, Raw); 2] {
    let (sensor, crop, declared) = ((210, 160), [2, 2, 206, 156], [5, 4, 200, 150]);
    [
        ("Bayer", Raw::bayer(sensor, crop, declared)),
        ("X-Trans", Raw::x_trans(sensor, crop, declared)),
    ]
}

/// The default pipeline with exposure at `exposure` EV and the operation after it at
/// `gain`.
fn instances(raw: &Raw, exposure: f32, gain: f32) -> Vec<Instance<'static>> {
    let mut instances = common::instances(&raw.image(), &[("exposure", "exposure", exposure)]);
    let mut params = ParamValues::new();
    params.set("gain", Value::Float(gain));
    instances.push(Instance {
        operation: &Centred { frozen: true },
        params,
        number: 0,
        second_slot: false,
    });
    instances
}

/// [`instances`] with a second instance of the operation after the first, its mean an
/// ordinary whole-image pass: one that runs over a frozen step's approximate input.
fn chained(raw: &Raw, exposure: f32) -> Vec<Instance<'static>> {
    let mut instances = instances(raw, exposure, 1.0);
    instances.push(Instance {
        operation: &Centred { frozen: false },
        params: ParamValues::new(),
        number: 1,
        second_slot: false,
    });
    instances
}

/// The fitted viewport's plan of `instances`, of the frozen layout where `drag_freeze`.
fn plan(raw: &Raw, instances: &[Instance], drag_freeze: bool) -> Plan {
    let image = ImageContext {
        drag_freeze,
        ..raw.image()
    };
    pipeline::plan(instances, &image, raw.sensor(), VIEWPORT, &Limits::NONE).unwrap()
}

/// The index of the operation among `plan`'s.
fn centred(plan: &Plan) -> usize {
    (plan.operations.iter())
        .position(|op| op.id == ID)
        .expect("the operation in the plan")
}

/// `pipeline` taking `plan` in place, as a drag's step does.
fn step(gpu: &GpuContext, pipeline: Pipeline, plan: Plan) -> Pipeline {
    assert!(pipeline.accepts(&plan), "a step taken in place");
    pollster::block_on(pipeline.update(gpu, plan)).unwrap()
}

/// Renders `pipeline`: its frame, and the passes it ran by their labels.
fn render(gpu: &GpuContext, pipeline: &mut Pipeline) -> (Vec<[f32; 4]>, Vec<&'static str>) {
    let timings = pipeline.render(gpu).unwrap();
    let ran = timings.passes.iter().map(|&(name, _)| name).collect();
    (pipeline.output().download(gpu).unwrap(), ran)
}

/// A fresh pipeline's render of `plan`.
fn fresh(gpu: &GpuContext, raw: &Raw, plan: Plan) -> Vec<[f32; 4]> {
    let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, raw.upload(gpu))).unwrap();
    render(gpu, &mut pipeline).0
}

/// The first frozen step's pipeline, the frozen layout's plan at 0 EV, and its frame,
/// every pass run.
fn first_step(gpu: &GpuContext, raw: &Raw) -> (Pipeline, Vec<[f32; 4]>) {
    let start = plan(raw, &instances(raw, 0.0, 1.0), true);
    assert!(start.operations[centred(&start)].frozen.is_some());
    let mut pipeline = pollster::block_on(Pipeline::new(gpu, start, raw.upload(gpu))).unwrap();
    let (frame, ran) = render(gpu, &mut pipeline);
    assert!(
        ran.contains(&MEAN),
        "the first step runs every pass: {ran:?}"
    );
    (pipeline, frame)
}

/// Bit for bit, as decision 176 asks of every render but a frozen step's.
fn bits(pixels: &[[f32; 4]]) -> Vec<[u32; 4]> {
    pixels.iter().map(|pixel| pixel.map(f32::to_bits)).collect()
}

/// A step after a change upstream reruns every pass but the frozen one, so its mean is
/// the first step's; a step back at the first step's value then renders the first step's
/// input over that mean, which is what the full render gives, so the frozen result
/// survived the passes that reran.
#[test]
fn a_frozen_step_over_an_unchanged_input_skips_the_frozen_pass_and_equals_the_full_render() {
    let gpu = gpu();
    for (name, raw) in photos() {
        let (mut pipeline, full) = first_step(&gpu, &raw);
        for (exposure, what) in [(0.5, "after a change upstream"), (0.0, "back")] {
            pipeline = step(
                &gpu,
                pipeline,
                plan(&raw, &instances(&raw, exposure, 1.0), true),
            );
            let (frame, ran) = render(&gpu, &mut pipeline);
            assert!(!ran.contains(&MEAN), "{name}, {what}: {ran:?}");
            assert!(
                ran.contains(&CENTRE) && ran.contains(&ID),
                "{name}, {what}: {ran:?}"
            );
            if exposure == 0.0 {
                assert_eq!(bits(&frame), bits(&full), "{name}, {what}");
            }
        }
    }
}

/// A step that changes the operation's own uniforms has another frozen key, so it runs
/// every pass, and its frame is the exact one.
#[test]
fn a_change_of_the_operations_own_bytes_reruns_every_pass() {
    let gpu = gpu();
    for (name, raw) in photos() {
        let (pipeline, _) = first_step(&gpu, &raw);
        let own = plan(&raw, &instances(&raw, 0.5, 1.5), true);
        let mut pipeline = step(&gpu, pipeline, own.clone());
        let (frame, ran) = render(&gpu, &mut pipeline);
        assert!(
            [MEAN, CENTRE, ID].iter().all(|pass| ran.contains(pass)),
            "{name}: {ran:?}"
        );
        assert_eq!(bits(&frame), bits(&fresh(&gpu, &raw, own)), "{name}");
    }
}

/// The release at the last step's value and a cancel back at the first step's each
/// render the ordinary layout's plan, taken in place here, as this operation lays out
/// both alike: every pass runs, since the frozen step cleared the whole-image key, and the
/// frame is a fresh pipeline's. The release's input has the key the frozen step's had, so
/// only the cleared key makes it rerun.
#[test]
fn after_a_frozen_step_the_exact_render_equals_a_fresh_one() {
    let gpu = gpu();
    for (name, raw) in photos() {
        for (exposure, what) in [(0.5, "the release"), (0.0, "a cancel")] {
            let case = format!("{name}, {what}");
            let (pipeline, _) = first_step(&gpu, &raw);
            let frozen = plan(&raw, &instances(&raw, 0.5, 1.0), true);
            let mut pipeline = step(&gpu, pipeline, frozen);
            let (_, ran) = render(&gpu, &mut pipeline);
            assert!(!ran.contains(&MEAN), "{case}: a frozen step");
            let exact = plan(&raw, &instances(&raw, exposure, 1.0), false);
            let mut pipeline = step(&gpu, pipeline, exact.clone());
            let (frame, ran) = render(&gpu, &mut pipeline);
            assert!(ran.contains(&MEAN), "{case}: {ran:?}");
            assert_eq!(bits(&frame), bits(&fresh(&gpu, &raw, exact)), "{case}");
        }
    }
}

/// An operation after a frozen one whose whole-image pass is not marked runs it over the
/// frozen step's approximate input; the release, at the last step's value, reruns it
/// over the exact one, so its frame is a fresh pipeline's.
#[test]
fn after_a_frozen_step_the_release_reruns_the_whole_image_passes_after_it() {
    let gpu = gpu();
    for (name, raw) in photos() {
        let start = plan(&raw, &chained(&raw, 0.0), true);
        let mut pipeline =
            pollster::block_on(Pipeline::new(&gpu, start, raw.upload(&gpu))).unwrap();
        render(&gpu, &mut pipeline);
        pipeline = step(&gpu, pipeline, plan(&raw, &chained(&raw, 0.5), true));
        let (_, ran) = render(&gpu, &mut pipeline);
        let means = ran.iter().filter(|&&label| label == MEAN).count();
        assert_eq!(means, 1, "{name}: the frozen step, the second mean alone");
        let release = plan(&raw, &chained(&raw, 0.5), false);
        pipeline = step(&gpu, pipeline, release.clone());
        let (frame, ran) = render(&gpu, &mut pipeline);
        let means = ran.iter().filter(|&&label| label == MEAN).count();
        assert_eq!(means, 2, "{name}: the release runs both means");
        assert_eq!(bits(&frame), bits(&fresh(&gpu, &raw, release)), "{name}");
    }
}

/// The release's plan, of the ordinary layout, has every key the last frozen step's had,
/// as this operation lays out both alike, yet counts as not rendered, so the session
/// renders it at rest; the frozen step's plan taken again counts as rendered, so a drag
/// that pauses renders it once.
#[test]
fn after_a_frozen_step_the_release_s_plan_is_not_taken_as_rendered() {
    let gpu = gpu();
    for (name, raw) in photos() {
        let (pipeline, _) = first_step(&gpu, &raw);
        let frozen = plan(&raw, &instances(&raw, 0.5, 1.0), true);
        let mut pipeline = step(&gpu, pipeline, frozen.clone());
        render(&gpu, &mut pipeline);
        let pipeline = step(&gpu, pipeline, frozen);
        assert!(pipeline.rendered(), "{name}: the frozen step's plan again");
        let release = plan(&raw, &instances(&raw, 0.5, 1.0), false);
        let keys = |plan: &Plan| plan.operations.iter().map(|op| op.key).collect::<Vec<_>>();
        assert_eq!(keys(&release), keys(pipeline.plan()), "{name}");
        let pipeline = step(&gpu, pipeline, release);
        assert!(!pipeline.rendered(), "{name}: the release");
    }
}

/// A frozen step cut into chunks of bounded GPU time, so that an operation begins in one
/// chunk and ends in another, still skips the frozen pass, and a step back at the first
/// step's value equals the full render; the exact render after it is a fresh one's.
#[test]
fn a_frozen_step_in_chunks_skips_the_frozen_pass_and_equals_the_full_render() {
    let gpu = gpu();
    for (name, raw) in photos() {
        let (mut pipeline, full) = first_step(&gpu, &raw);
        pipeline.set_chunking(Chunking::Bounded(1e-9));
        for exposure in [0.5, 0.0] {
            let frozen = plan(&raw, &instances(&raw, exposure, 1.0), true);
            pipeline = step(&gpu, pipeline, frozen);
            let (frame, ran) = render(&gpu, &mut pipeline);
            assert!(pipeline.chunks() > 1, "{name}: in chunks");
            assert!(!ran.contains(&MEAN), "{name} at {exposure} EV: {ran:?}");
            if exposure == 0.0 {
                assert_eq!(bits(&frame), bits(&full), "{name}");
            }
        }
        let exact = plan(&raw, &instances(&raw, 0.0, 1.0), false);
        pipeline = step(&gpu, pipeline, exact.clone());
        let (frame, ran) = render(&gpu, &mut pipeline);
        assert!(ran.contains(&MEAN), "{name}: {ran:?}");
        assert_eq!(bits(&frame), bits(&fresh(&gpu, &raw, exact)), "{name}");
    }
}

/// Without `ImageContext::drag_freeze` a plan has no frozen key, so a drag's steps run
/// the marked pass as any other and render a fresh pipeline's frame.
#[test]
fn a_plan_of_the_ordinary_layout_freezes_nothing() {
    let gpu = gpu();
    for (name, raw) in photos() {
        let start = plan(&raw, &instances(&raw, 0.0, 1.0), false);
        assert!(start.operations.iter().all(|op| op.frozen.is_none()));
        let mut pipeline =
            pollster::block_on(Pipeline::new(&gpu, start, raw.upload(&gpu))).unwrap();
        render(&gpu, &mut pipeline);
        for exposure in [0.5, 0.0] {
            let stepped = plan(&raw, &instances(&raw, exposure, 1.0), false);
            pipeline = step(&gpu, pipeline, stepped.clone());
            let (frame, ran) = render(&gpu, &mut pipeline);
            assert!(ran.contains(&MEAN), "{name}, {exposure} EV: {ran:?}");
            let fresh = fresh(&gpu, &raw, stepped);
            assert_eq!(bits(&frame), bits(&fresh), "{name}, {exposure} EV");
        }
    }
}

/// An exposure drag's cost given the operation as one that freezes is its exact cost
/// less the frozen pass's last time (decision 176), and given an operation that marks no
/// frozen pass, its exact cost.
#[test]
fn a_drag_s_cost_leaves_out_the_frozen_passes_of_the_operations_given() {
    let gpu = gpu();
    let (_, raw) = photos().into_iter().next().unwrap();
    let start = plan(&raw, &instances(&raw, 0.0, 1.0), false);
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, start, raw.upload(&gpu))).unwrap();
    let timings = pipeline.render(&gpu).unwrap();
    let stepped = plan(&raw, &instances(&raw, 0.5, 1.0), false);
    let at = |id: &str| (stepped.operations.iter()).position(|op| op.id == id);
    let (exposure, centred) = (at("exposure").unwrap(), centred(&stepped));
    let Some(exact) = pipeline.drag_cost(&stepped, exposure, &[]) else {
        // A device without timestamp queries times no pass, so never lowers a drag.
        assert!(timings.passes.iter().all(|(_, ms)| ms.is_nan()));
        return;
    };
    let mean_ms = (timings.passes.iter())
        .find(|(name, _)| *name == MEAN)
        .map(|&(_, ms)| ms)
        .unwrap();
    assert!(mean_ms > 0.0);
    let frozen = pipeline.drag_cost(&stepped, exposure, &[centred]).unwrap();
    assert_eq!(frozen.full_ms, exact.full_ms, "after the downscale");
    let left_out = exact.scaled_ms - frozen.scaled_ms;
    assert!(
        (left_out - mean_ms).abs() < 1e-9,
        "{left_out} ms, not {mean_ms}"
    );
    let unmarked = pipeline.drag_cost(&stepped, exposure, &[exposure]).unwrap();
    assert_eq!(unmarked, exact);
}
