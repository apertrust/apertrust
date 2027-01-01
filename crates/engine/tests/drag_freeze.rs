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
//!
//! Then every operation of `apertrust-operations` that marks a frozen pass, the colour
//! equalizer first, at its defaults and its golden cases' settings after the default
//! pipeline: its two layouts render the same frame, a frozen step over an unchanged input
//! equals the full render, at the fitted scale and lowered to 1/2 as a drag frozen and
//! lowered is, a frozen step after an exposure change runs only its passes not
//! frozen, a frozen step after a change of colour upstream follows it or lags only
//! within its bound of the exact render, and the exact render after a frozen step equals a fresh one.

mod common;

use common::raw::Raw;

use apertrust_engine::gpu::{GpuContext, GpuOptions};
use apertrust_engine::pipeline::{self, Chunking, Instance, Limits, Pipe, Pipeline, Plan};
use apertrust_engine::testing::delta_e::delta_e;
use apertrust_operations::OPERATIONS;
use apertrust_plugin::{
    Binding, Domain, ImageContext, ImageDesc, Kernel, Kind, Manifest, Operation, Param,
    ParamValues, Pass, PassKind, PrepareError, Prepared, Resource, Schema, Scratch, Slot, Stage,
    Value,
};
use bytemuck::cast_slice;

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
            scratch: vec![Scratch::new(16), Scratch::per_pixel(input, 16)],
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
    plan_at(raw, instances, drag_freeze, VIEWPORT)
}

/// [`plan`] in the viewport `pipe`.
fn plan_at(raw: &Raw, instances: &[Instance], drag_freeze: bool, pipe: Pipe) -> Plan {
    let image = ImageContext {
        drag_freeze,
        ..raw.image()
    };
    pipeline::plan(instances, &image, raw.sensor(), pipe, &Limits::NONE).unwrap()
}

/// [`VIEWPORT`] lowered to 1/2, as the session plans a slow drag frozen and lowered.
fn lowered_viewport() -> Pipe {
    let Pipe::Viewport { width, height } = VIEWPORT else {
        unreachable!("a viewport pipe")
    };
    let (width, height) = pipeline::lowered((width, height), 0.5);
    Pipe::Viewport { width, height }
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
    assert!(start.operations[index(&start, ID)].frozen.is_some());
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
    let (exposure, centred) = (index(&stepped, "exposure"), index(&stepped, ID));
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

// Every operation of `apertrust-operations` that marks a frozen pass, so that a later one
// is checked with no test of its own (decision 176, Tests), at its defaults and its golden
// cases' settings, after the default pipeline.

/// The settings of the golden cases of each operation that marks a frozen pass, those of
/// them that decide which passes run and freeze, as their sidecars give them, migrated to
/// the operation's version as darktable migrates them, and whether the operation freezes
/// at them; `None` for an operation not listed, which [`freezing`] then refuses.
fn golden_cases(id: &str) -> Option<Vec<(&'static str, ParamValues, bool)>> {
    use apertrust_operations::colorequal::{Settings, values};
    match id {
        "colorequal" => {
            // Test 0159, with the guided filter: a hue analysis radius of 2, its
            // prefilter on the image, and an effect radius of 25, its guide on a grid a
            // fourth of it; test 0158, without the filter, which freezes nothing, its
            // curves and white level left at their defaults.
            let soften = |v: f32| 1.0 + 0.75 * (v - 1.0);
            let test_0159 = Settings {
                threshold: 0.024 + 0.1,
                chroma_size: 2.0,
                param_size: 25.0,
                saturation: [1.3297, 1.0, 0.667, 1.0, 1.3939, 1.0, 0.6185, 1.0].map(soften),
                hue: [42.75, -22.49, 0.0, 0.0, 40.9, 0.0, -44.75, 0.0],
                brightness: [1.0, 1.1675, 1.0, 0.8463, 1.0, 1.3491, 1.0, 0.6816].map(soften),
                ..Settings::default()
            };
            let test_0158 = Settings {
                use_filter: false,
                chroma_size: 5.0,
                param_size: 5.0,
                ..Settings::default()
            };
            Some(vec![
                ("test 0159", values(&test_0159), true),
                ("test 0158", values(&test_0158), false),
            ])
        }
        _ => None,
    }
}

/// The default pipeline with exposure at `exposure` EV and `operation` at `params`, or
/// where `None`, at its defaults: the default pipeline's own params for an operation in
/// it, its schema's for one added after it.
fn with(
    raw: &Raw,
    exposure: f32,
    operation: &'static dyn Operation,
    params: Option<&ParamValues>,
) -> Vec<Instance<'static>> {
    let mut instances = common::instances(&raw.image(), &[("exposure", "exposure", exposure)]);
    let id = operation.manifest().id;
    match instances
        .iter_mut()
        .find(|i| i.operation.manifest().id == id)
    {
        Some(instance) => {
            if let Some(params) = params {
                instance.params = params.clone();
            }
        }
        None => instances.push(Instance {
            operation,
            params: params.map_or_else(|| operation.schema().defaults(), Clone::clone),
            number: 0,
            second_slot: false,
        }),
    }
    instances
}

/// A case's name, its settings, `None` the operation's defaults, and whether it freezes.
type Settings = (&'static str, Option<ParamValues>, bool);

/// Each operation of `apertrust-operations` that marks a frozen pass at its defaults,
/// found by planning each after the default pipeline in the frozen layout, with the
/// settings its tests run at: its defaults and its golden cases'. One that cannot be
/// planned at its defaults, missing what the synthetic raws lack, is left out.
fn freezing(raw: &Raw) -> Vec<(&'static dyn Operation, Vec<Settings>)> {
    let image = ImageContext {
        drag_freeze: true,
        ..raw.image()
    };
    let mut freezing = Vec::new();
    for &operation in OPERATIONS {
        let id = operation.manifest().id;
        let instances = with(raw, 0.0, operation, None);
        let Ok(planned) = pipeline::plan(&instances, &image, raw.sensor(), VIEWPORT, &Limits::NONE)
        else {
            continue;
        };
        if !(planned.operations.iter()).any(|op| op.id == id && op.frozen.is_some()) {
            continue;
        }
        let cases = golden_cases(id)
            .unwrap_or_else(|| panic!("{id} marks a frozen pass: list its golden cases' settings"));
        let cases =
            (cases.into_iter()).map(|(name, params, freezes)| (name, Some(params), freezes));
        let defaults = ("defaults", None, true);
        freezing.push((operation, [defaults].into_iter().chain(cases).collect()));
    }
    assert!(
        (freezing.iter()).any(|(op, _)| op.manifest().id == "colorequal"),
        "the colour equalizer marks frozen passes"
    );
    freezing
}

/// The instances of a case with exposure at an EV.
type Instances<'a> = &'a dyn Fn(f32) -> Vec<Instance<'static>>;

/// Runs `check` for every operation that marks a frozen pass, at each of its settings, on
/// the Bayer and the X-Trans raw, where `freezing_only` only those it freezes at:
/// given the case's name, its raw, its operation's ID, and its instances. Each case's plan
/// of the frozen layout freezes the operation where the case says it does.
fn each_case(freezing_only: bool, mut check: impl FnMut(&str, &Raw, &str, Instances)) {
    for (photo, raw) in photos() {
        for (operation, settings) in freezing(&raw) {
            let id = operation.manifest().id;
            for (name, params, freezes) in settings {
                let case = format!("{id} at {name}, {photo}");
                let instances = |exposure| with(&raw, exposure, operation, params.as_ref());
                let planned = plan(&raw, &instances(0.0), true);
                let at = (planned.operations.iter()).position(|op| op.id == id);
                let froze = at.is_some_and(|at| planned.operations[at].frozen.is_some());
                assert_eq!(froze, freezes, "{case}");
                if freezes || !freezing_only {
                    check(&case, &raw, id, &instances);
                }
            }
        }
    }
}

/// The index of the operation `id` among `plan`'s.
fn index(plan: &Plan, id: &str) -> usize {
    (plan.operations.iter())
        .position(|op| op.id == id)
        .expect("the operation in the plan")
}

/// The labels a render gives the passes of `plan`'s operation `op`, those marked frozen
/// left out where `frozen`.
fn labels(plan: &Plan, op: usize, frozen: bool) -> Vec<&'static str> {
    let op = &plan.operations[op];
    (op.passes.iter())
        .filter(|pass| !(frozen && pass.frozen_in_drag))
        .map(|pass| match pass.entry_point {
            "main" => op.id,
            entry_point => entry_point,
        })
        .collect()
}

/// Whether a render whose passes ran as `ran` was a frozen step of an operation whose
/// passes are `all`: it ran `rerun`, those not frozen, in order, and not `all` in order.
fn ran_frozen(ran: &[&str], all: &[&str], rerun: &[&str]) -> bool {
    let runs = |passes: &[&str]| ran.windows(passes.len()).any(|w| w == passes);
    runs(rerun) && !runs(all)
}

#[test]
fn every_freezing_operation_s_two_layouts_render_the_same_frame() {
    let gpu = gpu();
    each_case(false, |case, raw, _, instances| {
        let [ordinary, frozen] = [false, true]
            .map(|drag_freeze| fresh(&gpu, raw, plan(raw, &instances(0.0), drag_freeze)));
        assert_eq!(bits(&frozen), bits(&ordinary), "{case}");
    });
}

#[test]
fn every_freezing_operation_s_frozen_step_over_an_unchanged_input_equals_the_full_render_at_each_scale()
 {
    // The first frozen step runs every pass; a step after a change upstream, then one
    // back at the first value, which renders the first step's input over its frozen
    // results, so they survived the passes that reran. At the fitted scale and lowered,
    // as `Lowering::Frozen` with a scale plans it.
    let gpu = gpu();
    each_case(true, |case, raw, id, instances| {
        for pipe in [VIEWPORT, lowered_viewport()] {
            let case = &format!("{case}, {pipe:?}");
            let plan =
                |instances: &[Instance], drag_freeze| plan_at(raw, instances, drag_freeze, pipe);
            let start = plan(&instances(0.0), true);
            let mut pipeline =
                pollster::block_on(Pipeline::new(&gpu, start, raw.upload(&gpu))).unwrap();
            let (full, ran) = render(&gpu, &mut pipeline);
            assert!(ran.contains(&id), "{case}: {ran:?}");
            for exposure in [0.5, 0.0] {
                let stepped = plan(&instances(exposure), true);
                let op = index(&stepped, id);
                let (all, rerun) = (labels(&stepped, op, false), labels(&stepped, op, true));
                pipeline = step(&gpu, pipeline, stepped);
                let (frame, ran) = render(&gpu, &mut pipeline);
                assert!(
                    ran_frozen(&ran, &all, &rerun),
                    "{case} at {exposure} EV: {ran:?}"
                );
                if exposure == 0.0 {
                    assert_eq!(bits(&frame), bits(&full), "{case}");
                }
            }
        }
    });
}

#[test]
fn every_freezing_operation_s_frozen_step_runs_only_its_unfrozen_passes() {
    // After a change upstream, a frozen step runs what the ordinary layout's step runs
    // but the operation's frozen passes.
    let gpu = gpu();
    each_case(true, |case, raw, id, instances| {
        let ran = |drag_freeze| {
            let start = plan(raw, &instances(0.0), drag_freeze);
            let mut pipeline =
                pollster::block_on(Pipeline::new(&gpu, start, raw.upload(&gpu))).unwrap();
            render(&gpu, &mut pipeline);
            let stepped = plan(raw, &instances(0.5), drag_freeze);
            let mut pipeline = step(&gpu, pipeline, stepped.clone());
            (stepped, render(&gpu, &mut pipeline).1)
        };
        let (frozen_plan, frozen) = ran(true);
        let op = index(&frozen_plan, id);
        let exposure = (frozen_plan.operations.iter()).position(|op| op.id == "exposure");
        assert!(
            exposure.is_some_and(|exposure| exposure < op),
            "{case}: after exposure"
        );
        let (_, ordinary) = ran(false);
        let all = labels(&frozen_plan, op, false);
        let start = (0..ordinary.len())
            .find(|&at| ordinary[at..].starts_with(&all))
            .unwrap_or_else(|| panic!("{case}: the ordinary step runs every pass: {ordinary:?}"));
        let mut expected = ordinary.clone();
        expected.splice(start..start + all.len(), labels(&frozen_plan, op, true));
        assert!(labels(&frozen_plan, op, true).len() < all.len(), "{case}");
        assert_eq!(frozen, expected, "{case}");
    });
}

#[test]
fn every_freezing_operation_s_exact_render_after_a_frozen_step_equals_a_fresh_one() {
    // The release at the last step's value and a cancel back at the first, each the
    // ordinary layout's plan, render a fresh pipeline's frame. The pipeline takes that
    // plan as the settle does, rebuilt where its scratch differs.
    let gpu = gpu();
    each_case(true, |case, raw, id, instances| {
        for (exposure, what) in [(0.5, "the release"), (0.0, "a cancel")] {
            let start = plan(raw, &instances(0.0), true);
            let mut pipeline =
                pollster::block_on(Pipeline::new(&gpu, start, raw.upload(&gpu))).unwrap();
            render(&gpu, &mut pipeline);
            pipeline = step(&gpu, pipeline, plan(raw, &instances(0.5), true));
            render(&gpu, &mut pipeline);
            let exact = plan(raw, &instances(exposure), false);
            pipeline = pollster::block_on(pipeline.update(&gpu, exact.clone())).unwrap();
            let (frame, ran) = render(&gpu, &mut pipeline);
            assert!(ran.contains(&id), "{case}, {what}: {ran:?}");
            assert_eq!(
                bits(&frame),
                bits(&fresh(&gpu, raw, exact)),
                "{case}, {what}"
            );
        }
    });
}

/// A change of colour before the colour equalizer, as a slow drag of White Balance's
/// Temperature or of Colour Calibration's Hue makes it (issue 2452).
#[derive(Debug, Clone, Copy)]
enum Colour {
    /// `temperature`'s User modified coefficients, red a quarter up and blue a quarter
    /// down from the photo's own at each step: a warmer white balance.
    WhiteBalance,
    /// `channelmixerrgb`'s custom light, its hue turned 90° at each step at a chroma of
    /// 30 (`apertrust_tools`' `from_hue_chroma`, the view Colour Calibration's Hue
    /// drags).
    Hue,
}

impl Colour {
    /// `instances` of `raw` with this change at `step`, 0 the gesture's first.
    fn at(
        self,
        raw: &Raw,
        mut instances: Vec<Instance<'static>>,
        step: u8,
    ) -> Vec<Instance<'static>> {
        use apertrust_tools::processing::colour_calibration::from_hue_chroma;
        let id = match self {
            Colour::WhiteBalance => "temperature",
            Colour::Hue => "channelmixerrgb",
        };
        let instance = (instances.iter_mut())
            .find(|i| i.operation.manifest().id == id)
            .unwrap_or_else(|| panic!("{id} in the default pipeline"));
        let choice = |param: &str, name: &str| {
            let kind = (instance.operation.schema().params.iter())
                .find(|p| p.name == param)
                .map(|p| p.kind);
            let Some(Kind::Choice { choices, .. }) = kind else {
                panic!("{id}'s {param}: a choice")
            };
            (choices.iter()).position(|&c| c == name).unwrap() as u32
        };
        match self {
            Colour::WhiteBalance => {
                let warmer = 1.25f32.powi(i32::from(step));
                let user = choice("preset", "user");
                // The photo's own, which its defaults store and As shot applies.
                let defaults = instance.operation.defaults(&raw.image());
                let [red, blue] = ["red", "blue"].map(|c| match instance.params.get(c) {
                    Some(Value::Float(own)) => own,
                    _ => defaults.float(c),
                });
                instance.params.set("preset", Value::Choice(user));
                instance.params.set("red", Value::Float(red * warmer));
                instance.params.set("blue", Value::Float(blue / warmer));
            }
            Colour::Hue => {
                let custom = choice("illuminant", "custom");
                let [x, y] = from_hue_chroma([30.0 + 90.0 * f64::from(step), 30.0]);
                instance.params.set("illuminant", Value::Choice(custom));
                instance.params.set("x", Value::Float(x as f32));
                instance.params.set("y", Value::Float(y as f32));
            }
        }
        instances
    }
}

/// What a frozen step of an operation after a change of colour upstream shows against the
/// exact render of the same edit, ΔE2000 mean and largest.
#[derive(Debug, Clone, Copy)]
enum ColourStep {
    /// It follows the change: within `bound` of the exact render, which the change itself
    /// moves by more than `closer` times the step's mean, so a step that kept the first
    /// step's colours fails.
    Follows { bound: [f64; 2], closer: f64 },
    /// It lags behind the change, the frozen guide filter's corrections those of the first
    /// step's colours: `bound` only limits that lag, and the step need not follow.
    Lags { bound: [f64; 2] },
}

/// [`ColourStep`] for the operation `id` after `colour` in `case`.
///
/// The colour equalizer's, measured on the RTX 5060, with the change's own ΔE2000 mean
/// between the first step's frame and the exact render:
///
/// - at its defaults, where only the guide filter freezes and its corrections are nil: a
///   mean of 0.016 and a largest of 0.029 after the white balance, against a change of
///   4.07, and 0.0042 and 0.036 after the hue, against 13.5;
/// - at test 0159's, after the white balance: 3.29 and 3.69 against 10.84, the frozen
///   guide's corrections lagging, so a closeness of 2;
/// - at test 0159's, after the hue: 5.46 and 7.32, against a change of 3.72. Its hue curve
///   turns steeply where the raws' colours are, so the frozen guide filter does not follow
///   the hue at all, and its bound only limits the lag (docs/ports/colorequal.md, The
///   frozen layout).
///
/// With the prefilter frozen, each step is as far from the exact render as the change
/// itself, 4.1 to 13.5 at the defaults and 10.8 after test 0159's white balance.
fn colour_step(id: &str, case: &str, colour: Colour) -> ColourStep {
    let defaults = case.contains(" at defaults,");
    match (id, defaults, colour) {
        ("colorequal", true, _) => ColourStep::Follows {
            bound: [0.05, 0.2],
            closer: 20.0,
        },
        ("colorequal", false, Colour::WhiteBalance) => ColourStep::Follows {
            bound: [4.0, 4.5],
            closer: 2.0,
        },
        ("colorequal", false, Colour::Hue) => ColourStep::Lags { bound: [6.0, 8.0] },
        _ => panic!("{id} marks a frozen pass: state its step after a change of colour"),
    }
}

#[test]
fn every_freezing_operation_s_frozen_step_after_a_change_of_colour_upstream_follows_it_or_lags_within_its_bound()
 {
    // The first frozen step at the gesture's first colour, then a frozen step at the next,
    // against the exact render at that colour, as `colour_step` states for the case: where
    // it follows, within its bound and far nearer the exact render than the first step's
    // frame; where the frozen guide filter lags, within the bound that limits the lag. A
    // filter that smooths the image itself, the colour equalizer's prefilter, carries the
    // first step's colour in its `b` where frozen, so the frozen step would keep the old
    // colours in flat areas.
    let gpu = gpu();
    let mut measured = Vec::new();
    each_case(true, |case, raw, id, instances| {
        for colour in [Colour::WhiteBalance, Colour::Hue] {
            let expected = colour_step(id, case, colour);
            let case = format!("{case}, {colour:?}");
            let edit = |step| colour.at(raw, instances(0.0), step);
            let start = plan(raw, &edit(0), true);
            let mut pipeline =
                pollster::block_on(Pipeline::new(&gpu, start, raw.upload(&gpu))).unwrap();
            let (first, _) = render(&gpu, &mut pipeline);
            let stepped = plan(raw, &edit(1), true);
            let op = index(&stepped, id);
            let (all, rerun) = (labels(&stepped, op, false), labels(&stepped, op, true));
            pipeline = step(&gpu, pipeline, stepped);
            let (frame, ran) = render(&gpu, &mut pipeline);
            assert!(
                ran_frozen(&ran, &all, &rerun),
                "{case}: a frozen step: {ran:?}"
            );
            let exact = fresh(&gpu, raw, plan(raw, &edit(1), false));
            let moved = delta_e(cast_slice(&first), cast_slice(&exact));
            let [mean, max] = delta_e(cast_slice(&frame), cast_slice(&exact));
            println!(
                "{case}: ΔE2000 mean {mean:.4}, max {max:.3}; the change moves it {:.4}, {:.3}",
                moved[0], moved[1]
            );
            measured.push((case, expected, [mean, max], moved));
        }
    });
    for (case, expected, [mean, max], moved) in measured {
        let bound = match expected {
            ColourStep::Follows { bound, closer } => {
                assert!(
                    moved[0] > closer * mean,
                    "{case}: follows the change: ΔE2000 mean {mean}, the change {moved:?}"
                );
                bound
            }
            ColourStep::Lags { bound } => bound,
        };
        assert!(
            mean <= bound[0] && max <= bound[1],
            "{case}: {expected:?}: ΔE2000 mean {mean}, max {max}"
        );
    }
}
