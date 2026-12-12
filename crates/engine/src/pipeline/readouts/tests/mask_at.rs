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

//! The tone equalizer's `mask_at` in a viewport pipeline (decision 139), on every adapter,
//! CI's software GPUs among them, read as a moved place reads it, by a sample-only render
//! that skips the operation's own passes: a point against darktable's 3 × 3 read of the
//! mask on the CPU, an area's least, mean and greatest zone against a count of it, with
//! each ported filter, at the edges, across workgroups and off the image, on a cropped
//! photo too; the same reading as a render's, from the edit cache.

use std::time::Instant;

use apertrust_operations::toneequal::{self, Filter, MASK_AT, Settings, ToneEqual, filters};
use apertrust_plugin::{
    ImageContext, ImageDesc, Operation, PlaceStats, ReadoutPlace, ReadoutValue, Value,
};

use super::{Asked, counts};
use crate::compute::{GpuImage, read_buffer};
use crate::gpu::GpuContext;
use crate::pipeline::{Instance, Limits, Pipe, Pipeline, Results, plan};
use crate::testing::gpu;

/// The image: odd sides, three workgroups of the readout's 64 pixels across and two down.
const SIZE: [u32; 2] = [150, 97];

/// A gradient with a bright disc, so the filters' masks differ from the per-pixel one.
fn scene() -> Vec<[f32; 3]> {
    let [width, height] = SIZE.map(|side| side as usize);
    (0..width * height)
        .map(|i| {
            let (u, v) = (
                (i % width) as f32 / width as f32,
                (i / width) as f32 / height as f32,
            );
            let mut level = 0.002 + 0.3 * u * u + 0.05 * v;
            if (u - 0.65).powi(2) + (v - 0.4).powi(2) < 0.03 {
                level += 2.5;
            }
            [level, 0.8 * level, 0.6 * level]
        })
        .collect()
}

/// The settings: no filter, EIGF, averaged EIGF, and EIGF iterating, which reads the mask
/// its whole-image passes keep at the image's size.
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
    }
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

/// The tone equalizer's index in `pipeline`'s plan.
fn equalizer_at(pipeline: &Pipeline) -> usize {
    (pipeline.plan().operations.iter())
        .position(|op| op.id == "toneequal")
        .expect("planned")
}

/// Asks `pipeline` for `mask_at` at `places`.
fn ask(gpu: &GpuContext, pipeline: &mut Pipeline, places: &[ReadoutPlace]) {
    let asked = Asked {
        places,
        ..Asked::whole("toneequal", MASK_AT)
    };
    pipeline.ask_readouts(gpu, &[asked]);
}

/// The one reading of `mask_at` `pipeline` counted since the last take, decoded.
fn reading(gpu: &GpuContext, pipeline: &mut Pipeline) -> Vec<Option<PlaceStats>> {
    let [(readout, words)] = &counts(gpu, pipeline)[..] else {
        panic!("one readout counted");
    };
    assert_eq!(*readout, MASK_AT);
    match ToneEqual.readout(MASK_AT, words) {
        Some(ReadoutValue::Places(stats)) => stats,
        other => panic!("decoded as {other:?}"),
    }
}

/// `mask_at` at `places`, by the sample-only render of a moved place, which skips the
/// operation's own passes, decoded.
fn read(
    gpu: &GpuContext,
    pipeline: &mut Pipeline,
    places: &[ReadoutPlace],
) -> Vec<Option<PlaceStats>> {
    let op = equalizer_at(pipeline);
    ask(gpu, pipeline, places);
    assert!(pipeline.sample(gpu, op, false, |_, _, _| {}), "sampled");
    reading(gpu, pipeline)
}

/// What `mask_at` gives at `place` of `mask`, `size`, the CPU's: a point darktable's read
/// and its `log2`, as its cursor takes it; an area the least, mean and greatest of its
/// pixels' zones within the image.
fn expected(mask: &[f32], size: [u32; 2], place: ReadoutPlace) -> Option<PlaceStats> {
    let [width, height] = size.map(|side| side as usize);
    match place {
        ReadoutPlace::Point([x, y]) => {
            let read = filters::get_luminance_from_buffer(mask, width, height, x as _, y as _);
            read.map(|read| {
                let zone = read.log2();
                PlaceStats {
                    mean: zone,
                    min: zone,
                    max: zone,
                }
            })
        }
        ReadoutPlace::Area([left, top, right, bottom]) => {
            let zones: Vec<f32> = (top as usize..(bottom as usize).min(height))
                .flat_map(|y| (left as usize..(right as usize).min(width)).map(move |x| (x, y)))
                .map(|(x, y)| mask[y * width + x].log2())
                .collect();
            let sum: f64 = zones.iter().copied().map(f64::from).sum();
            (!zones.is_empty()).then(|| PlaceStats {
                mean: (sum / zones.len() as f64) as f32,
                min: zones.iter().copied().fold(f32::INFINITY, f32::min),
                max: zones.iter().copied().fold(f32::NEG_INFINITY, f32::max),
            })
        }
        ReadoutPlace::Missed => None,
    }
}

/// The GPU's mask and the CPU's differ by f32 rounding, which EIGF's recursion carries
/// along its lines: 2e-5 relative at most (`crates/golden/tests/toneequal.rs`), 3e-5 EV.
const TOLERANCE: f32 = 1e-4;

/// Checks `read`, `mask_at`'s reading at `places` with `filter`, against `mask`, `size`,
/// the CPU's.
fn check(
    read: &[Option<PlaceStats>],
    places: &[ReadoutPlace],
    (mask, size): (&[f32], [u32; 2]),
    filter: Filter,
) {
    assert_eq!(read.len(), places.len());
    for (&place, &read) in places.iter().zip(read) {
        let what = format!("{filter:?}, {place:?}");
        let expected = expected(mask, size, place);
        assert_eq!(read.is_some(), expected.is_some(), "{what}: {read:?}");
        let (Some(read), Some(expected)) = (read, expected) else {
            continue;
        };
        for (read, expected) in [
            (read.mean, expected.mean),
            (read.min, expected.min),
            (read.max, expected.max),
        ] {
            assert!(
                (read - expected).abs() <= TOLERANCE,
                "{what}: {read} EV, the CPU's {expected}"
            );
        }
    }
}

/// Each mode's readings at a table of pairs of places, the pointer's and the fixed one,
/// against the CPU's: inside, at each edge and corner, across workgroups, past the edges,
/// off the image and missed.
#[test]
fn mask_at_reads_darktables_point_and_an_area_s_zones() {
    let gpu = gpu();
    let [w, h] = SIZE;
    use ReadoutPlace::{Area, Missed, Point};
    let pairs = [
        [Point([75, 48]), Area([20, 10, 90, 70])],
        [Point([0, 0]), Area([0, 0, w, h])],
        [Point([w - 1, h - 1]), Area([w - 5, h - 3, w, h])],
        [Point([1, h / 2]), Point([w - 2, 0])],
        [Area([63, 63, 65, 65]), Point([w - 1, 1])],
        [Area([0, 40, 1, 41]), Area([w - 3, 40, w + 10, 50])],
        [Point([w, 5]), Point([3, h])],
        [Missed, Area([w, 0, w + 4, 4])],
    ];
    let pixels = scene();
    for settings in modes() {
        let [width, height] = SIZE.map(|side| side as usize);
        let mask = filters::compute_luminance_mask(&pixels, width, height, SIZE, &settings);
        let mut pipeline = rendered(&gpu, &[equalizer(&settings)], &pixels, SIZE);
        for places in pairs {
            let read = read(&gpu, &mut pipeline, &places);
            check(&read, &places, (&mask, SIZE), settings.details);
        }
    }
}

/// On a cropped photo the tone equalizer's mask covers crop's window, at its corner
/// (decision 16), and a place is a box in its input, the window: each mode's readings
/// against the CPU's mask of the window's pixels, its radius measured on the whole image.
#[test]
fn mask_at_reads_a_cropped_photo_s_window() {
    let gpu = gpu();
    let crop = apertrust_operations::operation("crop").expect("an operation");
    let mut cropped = Instance {
        operation: crop,
        params: crop.schema().defaults(),
        number: 0,
    };
    for (edge, value) in [("cx", 0.2), ("cy", 0.15), ("cw", 0.85), ("ch", 0.9)] {
        cropped.params.set(edge, Value::Float(value));
    }
    let pixels = scene();
    for settings in modes() {
        let instances = [equalizer(&settings), cropped.clone()];
        let mut pipeline = rendered(&gpu, &instances, &pixels, SIZE);
        let op = equalizer_at(&pipeline);
        let planned = &pipeline.plan().operations[op];
        let Some([x, y, w, h]) = planned.window else {
            panic!("a window");
        };
        assert!(x > 0 && y > 0, "the window's corner, {x}, {y}");
        assert_eq!(planned.scale, 1.0);
        let window: Vec<[f32; 3]> = (y..y + h)
            .flat_map(|row| (x..x + w).map(move |column| (column, row)))
            .map(|(column, row)| pixels[(row * SIZE[0] + column) as usize])
            .collect();
        let (width, height) = (w as usize, h as usize);
        let mask = filters::compute_luminance_mask(&window, width, height, SIZE, &settings);
        use ReadoutPlace::{Area, Point};
        let pairs = [
            [Point([w / 2, h / 2]), Area([5, 4, w - 7, h - 3])],
            [Point([0, 0]), Area([0, 0, w, h])],
            [Point([w - 1, h - 1]), Area([w - 4, h - 4, w + 3, h + 3])],
            [Point([w, 0]), Area([64, 0, 66, h])],
        ];
        for places in pairs {
            let read = read(&gpu, &mut pipeline, &places);
            check(&read, &places, (&mask, [w, h]), settings.details);
        }
    }
}

/// A pattern no pass writes, the size of the tone equalizer's input and output.
fn mark(pipeline: &Pipeline) -> Vec<u8> {
    let planned = &pipeline.plan().operations[equalizer_at(pipeline)];
    vec![0x5a; planned.output_desc.buffer_size() as usize]
}

/// Fills the tone equalizer's input and output in `pipeline` with [`mark`], so a reading
/// needs its input given back and its own passes would overwrite its output.
fn fill(gpu: &GpuContext, pipeline: &Pipeline) {
    let planned = &pipeline.plan().operations[equalizer_at(pipeline)];
    for buffer in [planned.input, planned.output] {
        (gpu.queue).write_buffer(pipeline.image(buffer).buffer(), 0, &mark(pipeline));
    }
}

/// Whether the tone equalizer's output in `pipeline` still holds [`mark`].
fn output_marked(gpu: &GpuContext, pipeline: &Pipeline) -> bool {
    let planned = &pipeline.plan().operations[equalizer_at(pipeline)];
    let output = pipeline.image(planned.output).buffer();
    let mark = mark(pipeline);
    read_buffer(gpu, output, mark.len() as u64).expect("read") == mark
}

/// A moved place read by a sample-only render, the first from the operations before the
/// tone equalizer, capturing its input into the edit cache, the next from the edit cache,
/// the last with the mask's whole-image results lost, gives a render's reading at that
/// place, with darktable's defaults, EIGF, its input overwritten before each. Its
/// whole-image passes run only in the last, their results kept after each, and its output
/// pass never runs: its output keeps what it held.
#[test]
fn a_moved_place_reads_as_a_render_does_without_the_operation_s_passes() {
    let gpu = gpu();
    let exposure = apertrust_operations::operation("exposure").expect("an operation");
    let instances = [
        Instance {
            operation: exposure,
            params: exposure.schema().defaults(),
            number: 0,
        },
        equalizer(&Settings::defaults()),
    ];
    let pixels = scene();
    let mut pipeline = rendered(&gpu, &instances, &pixels, SIZE);
    let op = equalizer_at(&pipeline);
    assert!(op > 0, "after exposure");
    use ReadoutPlace::{Area, Point};
    ask(
        &gpu,
        &mut pipeline,
        &[Point([10, 10]), Area([0, 0, 20, 20])],
    );
    pipeline.render(&gpu).expect("it renders");
    reading(&gpu, &mut pipeline);
    let held = |pipeline: &Pipeline| pipeline.edit.as_ref().and_then(|edit| edit.held);
    assert_eq!(held(&pipeline), None, "no edit");
    let moves = [
        [Point([75, 48]), Area([20, 10, 90, 70])],
        [Point([140, 90]), Area([60, 30, 150, 97])],
        [Point([3, 90]), Area([0, 50, 40, 97])],
    ];
    for (turn, places) in moves.into_iter().enumerate() {
        fill(&gpu, &pipeline);
        let from = [
            "its input",
            "the edit cache",
            "its whole-image passes run again",
        ][turn];
        if turn == 2 {
            // Its whole-image results lost: their passes run, and only they.
            pipeline.results[op] = Results::default();
            for &scratch in &pipeline.plan().operations[op].scratch {
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                encoder.clear_buffer(&pipeline.scratch[scratch], 0, None);
                gpu.submit([encoder.finish()]);
            }
        }
        let read = read(&gpu, &mut pipeline, &places);
        assert!(output_marked(&gpu, &pipeline), "its output pass ran");
        let whole = pipeline.plan().operations[op].whole_image;
        let passes = whole.expect("whole-image passes").passes;
        let ran = if turn == 2 { passes } else { 0 };
        assert_eq!(pipeline.sampled_own, ran, "its passes run from {from}");
        let kept = Results::of(whole);
        assert_eq!(pipeline.results[op], kept, "its results from {from}");
        assert_eq!(held(&pipeline).map(|(at, _)| at), Some(op), "{from}");

        let mut fresh = rendered(&gpu, &instances, &pixels, SIZE);
        ask(&gpu, &mut fresh, &places);
        fresh.render(&gpu).expect("it renders");
        assert_eq!(read, reading(&gpu, &mut fresh), "read from {from}");
    }
}

/// A moved place's reading at 2400 × 1600, darktable's defaults (EIGF), the tone
/// equalizer after exposure: the median wall clock from the ask to the GPU done, and to
/// the counts read back, of 50 moves after 10 to warm up, each from the edit cache. A
/// measurement, run on its own:
/// `cargo test --release -p apertrust-engine moved_place_s_reading -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, run on its own in release"]
fn a_moved_place_s_reading_at_2400_by_1600() {
    let gpu = gpu();
    let size = [2400, 1600];
    let [width, height] = size.map(|side| side as usize);
    let pixels: Vec<[f32; 3]> = (0..width * height)
        .map(|i| {
            let (u, v) = ((i % width) as f32 / width as f32, (i / width) as f32);
            let level = 0.002 + 0.5 * u * u + 0.1 * v / height as f32;
            [level, 0.8 * level, 0.6 * level]
        })
        .collect();
    let exposure = apertrust_operations::operation("exposure").expect("an operation");
    let instances = [
        Instance {
            operation: exposure,
            params: exposure.schema().defaults(),
            number: 0,
        },
        equalizer(&Settings::defaults()),
    ];
    let mut pipeline = rendered(&gpu, &instances, &pixels, size);
    let op = equalizer_at(&pipeline);
    let (mut done, mut read) = (Vec::new(), Vec::new());
    for turn in 0..60u32 {
        let at = [100 + 30 * turn, 100 + 20 * turn];
        let places = [
            ReadoutPlace::Point(at),
            ReadoutPlace::Area([at[0], at[1], at[0] + 600, at[1] + 400]),
        ];
        let start = Instant::now();
        ask(&gpu, &mut pipeline, &places);
        assert!(pipeline.sample(&gpu, op, false, |_, _, _| {}), "sampled");
        gpu.wait().expect("it finishes");
        let waited = start.elapsed();
        reading(&gpu, &mut pipeline);
        if turn >= 10 {
            done.push(waited.as_secs_f64() * 1e3);
            read.push(start.elapsed().as_secs_f64() * 1e3);
        }
    }
    for times in [&mut done, &mut read] {
        times.sort_by(f64::total_cmp);
    }
    let summary = |times: &[f64]| {
        let median = times[times.len() / 2];
        let (min, max) = (times[0], times[times.len() - 1]);
        format!("median {median:.2} ms, min {min:.2}, max {max:.2}")
    };
    let adapter = gpu.adapter.get_info().name;
    println!("{adapter}: GPU done {}", summary(&done));
    println!("{adapter}: counts read back {}", summary(&read));
}
