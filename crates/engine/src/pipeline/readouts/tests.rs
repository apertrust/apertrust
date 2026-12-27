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

//! Readouts of places in a pipeline (decision 139), through an operation of the tests' own
//! whose kernel counts the pixels in each place, and the tone equalizer's `mask_at`
//! ([`mask_at`]); the tone equalizer's whole-image `mask_histogram` ([`mask_histogram`]),
//! AgX's `input_histogram` ([`input_histogram`]), Sigmoid's `sigmoid_input_histogram`
//! ([`sigmoid_input_histogram`]), `rgbcurve`'s two ([`rgbcurve_histograms`]) and
//! `rgblevels`' ([`rgblevels_histograms`]); and temperature's `chroma_grid`, of the raw
//! stage ([`chroma_grid`]).

mod chroma_grid;
mod input_histogram;
mod mask_at;
mod mask_histogram;
mod rgbcurve_histograms;
mod rgblevels_histograms;
mod sigmoid_input_histogram;

use apertrust_plugin::{
    Binding, Domain, ImageContext, ImageDesc, Kernel, Kind, Manifest, Operation, Param,
    ParamValues, Pass, PrepareError, Prepared, ReadoutDecl, ReadoutPass, ReadoutPlace, Resource,
    Schema, Slot, Stage, Value,
};

use super::Asked;
use crate::compute::{GpuImage, read_buffer};
use crate::gpu::GpuContext;
use crate::pipeline::{Instance, Limits, Pipe, Pipeline, Plan, PlanError, plan};
use crate::testing::gpu;
use apertrust_operations::toneequal::{self, Filter, Settings, ToneEqual};

/// The tone equalizer's readouts' tests' image size: odd sides, three workgroups of the
/// readout's 64 pixels across and two down.
const SIZE: [u32; 2] = [150, 97];

/// The tone equalizer's readouts' tests' settings: no filter, EIGF, averaged EIGF, and EIGF
/// iterating, which reads the mask its whole-image passes keep at the image's size.
fn modes() -> [Settings; 4] {
    let with = |details, iterations| Settings {
        details,
        iterations,
        blending: 12.0,
        exposure_boost: 0.5,
        ..Settings::defaults()
    };
    [
        with(Filter::None, 1),
        with(Filter::Eigf, 1),
        with(Filter::AveragedEigf, 1),
        with(Filter::Eigf, 2),
    ]
}

/// The tone equalizer with `settings`.
fn equalizer(settings: &Settings) -> Instance<'static> {
    Instance {
        operation: &ToneEqual,
        params: toneequal::values(settings),
        number: 0,
        second_slot: false,
    }
}

/// Its readout of two places, `at`, and its whole-image one, `whole`.
const AT: &str = "at";
const WHOLE: &str = "whole";

/// An operation that scales its input by `gain`, and counts its input's pixels in each of
/// two places, `at`, and in the whole image, `whole`, with neither reading `gain`.
struct Placed {
    /// Whether `whole` binds places it does not declare, as no plan takes.
    whole_binds_places: bool,
    /// Whether `main` binds places, as no plan takes of an operation's pass.
    main_binds_places: bool,
}

static MANIFEST: Manifest = Manifest {
    id: "placed",
    version: 1,
    slot: Slot {
        stage: Stage::WorkingSpace,
        order: 30.0,
    },
    second_slot: None,
    domain: Domain::Scene,
    layers: false,
    differentiable: false,
    radius: 0,
    default_enabled: false,
    photo_mode_views: &[],
    views: &[],
    readouts: &[
        ReadoutDecl { id: AT, places: 2 },
        ReadoutDecl {
            id: WHOLE,
            places: 0,
        },
    ],
    provenance: None,
    notes: &[],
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

static KERNEL: Kernel = Kernel {
    name: "placed",
    wgsl: WGSL,
    derivatives: false,
};

/// `main` scales each pixel by `gain`; `at` counts the pixels in each place it is given,
/// `whole` every pixel, each with a zero for `gain`.
const WGSL: &str = r"
struct Uniforms {
    width: u32, height: u32, origin_x: u32, origin_y: u32,
    full_width: u32, full_height: u32, scale: f32, repeat: u32,
    input_base: u32, output_base: u32, reserved0: u32, reserved1: u32,
    gain: f32,
}
struct Place { bounds: vec4<u32>, kind: vec4<u32> }
struct Places { places: array<Place, 2> }

@group(0) @binding(0) var<storage, read> input: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> output: array<vec4<f32>>;
@group(0) @binding(2) var<uniform> uniforms: Uniforms;
@group(0) @binding(18) var<storage, read_write> counts: array<atomic<u32>>;
@group(0) @binding(19) var<uniform> places: Places;

@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= uniforms.width || id.y >= uniforms.height) { return; }
    let i = id.y * uniforms.width + id.x;
    output[i] = input[i] * uniforms.gain;
}

@compute @workgroup_size(16, 16)
fn at(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= uniforms.width || id.y >= uniforms.height) { return; }
    let alpha = input[id.y * uniforms.width + id.x].w;
    for (var i = 0u; i < 2u; i++) {
        let place = places.places[i];
        let b = place.bounds;
        let inside = id.x >= b.x && id.y >= b.y && id.x < b.z && id.y < b.w;
        if (place.kind.x != 0u && inside && alpha > 0.0) {
            atomicAdd(&counts[i], 1u);
        }
    }
}

@compute @workgroup_size(16, 16)
fn whole(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= uniforms.width || id.y >= uniforms.height) { return; }
    if (input[id.y * uniforms.width + id.x].w > 0.0) {
        atomicAdd(&counts[0], 1u);
    }
}
";

/// A readout's pass of `entry_point` binding the input, the uniforms, its counts and
/// `more`, with a zero for `gain`.
fn readout(entry_point: &'static str, words: u32, more: &[(u32, Resource)]) -> ReadoutPass {
    let bindings = [
        (0, Resource::Input),
        (2, Resource::Uniforms),
        (18, Resource::Readout),
    ];
    ReadoutPass {
        id: entry_point,
        pass: Pass {
            entry_point,
            bindings: (bindings.iter().chain(more))
                .map(|&(binding, resource)| Binding::new(binding, resource))
                .collect(),
            ..Pass::per_pixel(vec![0; 4], Vec::new())
        },
        words,
    }
}

impl Operation for Placed {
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
        let gain = params.float("gain").to_le_bytes().to_vec();
        let mut prepared = Prepared::per_pixel(input, gain, Vec::new());
        let places = [(19, Resource::ReadoutPlaces)];
        if self.main_binds_places {
            (prepared.passes[0].bindings).push(Binding::new(19, Resource::ReadoutPlaces));
        }
        let whole = if self.whole_binds_places {
            &places[..]
        } else {
            &[]
        };
        prepared.readouts = vec![readout(AT, 2, &places), readout(WHOLE, 1, whole)];
        Ok(prepared)
    }
}

const SIDE: u32 = 8;

/// The fitted viewport's plan of `operation` with `gain` over an image of `SIDE` × `SIDE`.
fn planned(gpu: &GpuContext, operation: &Placed, gain: f32) -> Result<Plan, PlanError> {
    let mut params = operation.schema().defaults();
    params.set("gain", Value::Float(gain));
    let instances = [Instance {
        operation,
        params,
        number: 0,
        second_slot: false,
    }];
    let pipe = Pipe::Viewport {
        width: SIDE,
        height: SIDE,
    };
    let image = ImageContext::full(SIDE, SIDE);
    let input = ImageDesc::rgba(SIDE, SIDE);
    plan(&instances, &image, input, pipe, &Limits::of(gpu))
}

/// The pipeline of [`planned`] at a gain of 1, built and not rendered.
fn pipeline(gpu: &GpuContext) -> Pipeline {
    let plan = planned(gpu, &PLACED, 1.0).expect("a plan");
    let pixels = vec![[0.5, 0.5, 0.5, 1.0]; (SIDE * SIDE) as usize];
    let input = GpuImage::upload(gpu, SIDE, SIDE, &pixels).expect("it uploads");
    pollster::block_on(Pipeline::new(gpu, plan, input)).expect("it builds")
}

const PLACED: Placed = Placed {
    whole_binds_places: false,
    main_binds_places: false,
};

/// An operation after [`Placed`] that scales its input by `gain` and measures nothing, so
/// a plan it joins has another shape and leaves `Placed`'s readouts' keys alone.
struct After;

static AFTER: Manifest = Manifest {
    id: "after",
    slot: Slot {
        stage: Stage::WorkingSpace,
        order: 40.0,
    },
    readouts: &[],
    ..MANIFEST
};

impl Operation for After {
    fn manifest(&self) -> &'static Manifest {
        &AFTER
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
        let gain = params.float("gain").to_le_bytes().to_vec();
        Ok(Prepared::per_pixel(input, gain, Vec::new()))
    }
}

/// The index of the operation in `pipeline`'s plan.
fn placed(pipeline: &Pipeline) -> usize {
    (pipeline.plan().operations.iter())
        .position(|op| op.id == MANIFEST.id)
        .expect("planned")
}

/// Asks `pipeline` for `at` at `places` and for `whole`.
fn ask(gpu: &GpuContext, pipeline: &mut Pipeline, places: &[ReadoutPlace]) {
    let at = Asked {
        places,
        ..Asked::whole(MANIFEST.id, AT)
    };
    pipeline.ask_readouts(gpu, &[at, Asked::whole(MANIFEST.id, WHOLE)]);
}

fn key(pipeline: &Pipeline, readout: &str) -> u64 {
    pipeline
        .readout_key(MANIFEST.id, 0, readout)
        .expect("planned")
}

/// The pipeline of `instances` over `pixels`, `size`, the fitted viewport at the image's
/// size, rendered.
fn rendered(
    gpu: &GpuContext,
    instances: &[Instance],
    pixels: &[[f32; 3]],
    size: [u32; 2],
) -> Pipeline {
    let [width, height] = size;
    let pipe = Pipe::Viewport { width, height };
    let image = ImageContext::full(width, height);
    let input = ImageDesc::rgba(width, height);
    let plan = plan(instances, &image, input, pipe, &Limits::of(gpu)).expect("a plan");
    let rgba: Vec<[f32; 4]> = pixels.iter().map(|&[r, g, b]| [r, g, b, 1.0]).collect();
    let input = GpuImage::upload(gpu, width, height, &rgba).expect("it uploads");
    let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, input)).expect("it builds");
    pipeline.render(gpu).expect("it renders");
    pipeline
}

/// The counts of each readout `pipeline` recorded since the last call, by readout.
fn counts(gpu: &GpuContext, pipeline: &mut Pipeline) -> Vec<(&'static str, Vec<u32>)> {
    (pipeline.take_counted().into_iter())
        .map(|counted| {
            let bytes = read_buffer(gpu, &counted.counts, counted.counts.size()).expect("read");
            let words = (bytes.as_chunks::<4>().0.iter()).map(|word| u32::from_le_bytes(*word));
            (counted.readout, words.collect())
        })
        .collect()
}

/// A readout of places is keyed on its places: the same places keep its key and leave
/// nothing owed, a moved one moves it and owes a count, and a parameter it does not read
/// leaves it, as it leaves the whole-image readout's.
#[test]
fn a_readout_s_key_moves_with_its_places_and_not_with_a_parameter_it_does_not_read() {
    let gpu = gpu();
    let mut pipeline = pipeline(&gpu);
    let op = placed(&pipeline);
    let first = [ReadoutPlace::Point([5, 5]), ReadoutPlace::Point([1, 2])];
    ask(&gpu, &mut pipeline, &first);
    let (at, whole) = (key(&pipeline, AT), key(&pipeline, WHOLE));
    pipeline.render(&gpu).expect("it renders");
    assert_eq!(pipeline.owed_readout(), None, "counted by the render");

    ask(&gpu, &mut pipeline, &first);
    assert_eq!(key(&pipeline, AT), at, "the same places");
    assert_eq!(pipeline.owed_readout(), None, "the same places");

    let moved = [ReadoutPlace::Point([6, 5]), ReadoutPlace::Point([1, 2])];
    ask(&gpu, &mut pipeline, &moved);
    assert_ne!(key(&pipeline, AT), at, "a moved place");
    assert_eq!(key(&pipeline, WHOLE), whole, "a moved place");
    assert_eq!(pipeline.owed_readout(), Some(op), "a moved place");
    let at = key(&pipeline, AT);

    let gain = planned(&gpu, &PLACED, 1.5).expect("a plan");
    assert!(pipeline.accepts(&gain), "taken in place");
    let mut pipeline = pollster::block_on(pipeline.update(&gpu, gain)).expect("it updates");
    assert_eq!(key(&pipeline, AT), at, "its places kept, gain left out");
    assert_eq!(key(&pipeline, WHOLE), whole, "gain left out");
    ask(&gpu, &mut pipeline, &moved);
    assert_eq!(key(&pipeline, AT), at, "asked again at the same places");
}

/// A pipeline rebuilt for a plan of another shape that leaves a readout's key in the plan
/// keeps the key it was counted at: asked again at the same places, it owes nothing.
#[test]
fn a_rebuilt_pipeline_asked_at_the_same_places_owes_no_count() {
    let gpu = gpu();
    let mut pipeline = pipeline(&gpu);
    let first = [ReadoutPlace::Point([5, 5]), ReadoutPlace::Point([1, 2])];
    ask(&gpu, &mut pipeline, &first);
    pipeline.render(&gpu).expect("it renders");
    let at = key(&pipeline, AT);

    let params = PLACED.schema().defaults();
    let instances = [
        Instance {
            operation: &PLACED,
            params: params.clone(),
            number: 0,
            second_slot: false,
        },
        Instance {
            operation: &After,
            params,
            number: 0,
            second_slot: false,
        },
    ];
    let pipe = Pipe::Viewport {
        width: SIDE,
        height: SIDE,
    };
    let image = ImageContext::full(SIDE, SIDE);
    let input = ImageDesc::rgba(SIDE, SIDE);
    let after = plan(&instances, &image, input, pipe, &Limits::of(&gpu)).expect("a plan");
    assert!(!pipeline.accepts(&after), "another shape");
    let mut pipeline = pollster::block_on(pipeline.update(&gpu, after)).expect("it updates");
    ask(&gpu, &mut pipeline, &first);
    assert_eq!(key(&pipeline, AT), at, "its key in the plan kept");
    assert_eq!(pipeline.owed_readout(), None, "counted at these places");
}

/// A whole-image readout's key is its key in the plan, as before readouts took places,
/// whatever places the other readout is asked at.
#[test]
fn a_whole_image_readout_s_key_is_its_key_in_the_plan() {
    let gpu = gpu();
    let mut pipeline = pipeline(&gpu);
    let op = placed(&pipeline);
    let planned = |pipeline: &Pipeline, id: &str| {
        let readouts = &pipeline.plan().operations[op].readouts;
        readouts.iter().find(|r| r.id == id).expect("planned").key
    };
    assert_eq!(key(&pipeline, WHOLE), planned(&pipeline, WHOLE));
    ask(&gpu, &mut pipeline, &[ReadoutPlace::Point([1, 1])]);
    assert_eq!(key(&pipeline, WHOLE), planned(&pipeline, WHOLE));
    assert_ne!(
        key(&pipeline, AT),
        planned(&pipeline, AT),
        "its places joined"
    );
}

/// The kernel reads the places the pipeline was asked at, in order, a missed one reading
/// nothing: counted by a render, then by a sample-only render after a move with no edit.
#[test]
fn a_readout_counts_at_the_places_it_is_asked_at() {
    let gpu = gpu();
    let mut pipeline = pipeline(&gpu);
    let op = placed(&pipeline);
    ask(
        &gpu,
        &mut pipeline,
        &[ReadoutPlace::Point([1, 2]), ReadoutPlace::Missed],
    );
    pipeline.render(&gpu).expect("it renders");
    let mut counted = counts(&gpu, &mut pipeline);
    counted.sort();
    assert_eq!(counted, [(AT, vec![1, 0]), (WHOLE, vec![64])]);

    ask(
        &gpu,
        &mut pipeline,
        &[
            ReadoutPlace::Missed,
            ReadoutPlace::Point([SIDE - 1, SIDE - 1]),
        ],
    );
    assert!(pipeline.sample(&gpu, op, true, |_, _, _| {}), "sampled");
    assert_eq!(counts(&gpu, &mut pipeline), [(AT, vec![0, 1])]);

    // Places short of its two are missed.
    ask(&gpu, &mut pipeline, &[ReadoutPlace::Point([0, 0])]);
    assert!(pipeline.sample(&gpu, op, true, |_, _, _| {}), "sampled");
    assert_eq!(counts(&gpu, &mut pipeline), [(AT, vec![1, 0])]);
}

/// Only the pass of a readout that declares places binds them: a whole-image readout's
/// pass binding them is refused, as an operation's own pass binding them is.
#[test]
fn only_a_readout_of_places_binds_them() {
    let gpu = gpu();
    let whole = Placed {
        whole_binds_places: true,
        ..PLACED
    };
    let main = Placed {
        main_binds_places: true,
        ..PLACED
    };
    for binds in [whole, main] {
        assert!(matches!(
            planned(&gpu, &binds, 1.0),
            Err(PlanError::Binding {
                operation: "placed",
                resource: Resource::ReadoutPlaces,
            })
        ));
    }
}
