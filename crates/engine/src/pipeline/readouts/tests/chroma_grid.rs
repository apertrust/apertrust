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

//! temperature's `chroma_grid` (decision 156) on every adapter, CI's software GPUs among
//! them, against its CPU reference (`chroma_grid::reference`): synthetic Bayer and X-Trans
//! mosaics through a viewport pipeline, every k-th cell among them, and a three-colour
//! image through its entry point alone, every count equal, their cells kept clear of the
//! bins' edges and the thresholds; each cell left out, clipped, near black or off the grid,
//! on its own; its key, which White balance's values leave; no readout where the mosaic
//! is larger than one binding; three corpus raws as rawprepare gives them; and what a
//! count of a 61 MP mosaic costs.

use apertrust_operations::temperature::chroma_grid::{
    self, CHROMA_GRID, CLIPPED, Cells, GRID_BINS, GRID_RANGE, NEAR_BLACK, WORDS,
};
use apertrust_operations::temperature::{KERNEL, Temperature};
use apertrust_plugin::{
    Format, ImageContext, ImageDesc, Operation, PassHeader, Pattern, ReadoutValue, Value,
};
use wgpu::util::DeviceExt;

use std::path::PathBuf;

use apertrust_operations::OPERATIONS;

use super::{Asked, counts};
use crate::compute::{GpuImage, GpuTimer, ImageKernel, read_buffer};
use crate::edit::{self, Edit};
use crate::gpu::GpuContext;
use crate::pipeline::{Instance, Limits, Pipe, Pipeline, Plan, plan};
use crate::raw;
use crate::testing::gpu;

/// A Bayer pattern, RGGB.
fn bayer() -> Pattern<u32> {
    Pattern {
        width: 2,
        height: 2,
        values: vec![0, 1, 1, 2],
    }
}

/// The X-Trans pattern of the Fujifilm X-T5 as rawler reads it.
fn x_trans() -> Pattern<u32> {
    let colour = |c| match c {
        'R' => 0,
        'G' => 1,
        _ => 2,
    };
    Pattern {
        width: 6,
        height: 6,
        values: "GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRG"
            .chars()
            .map(colour)
            .collect(),
    }
}

/// The session's synthetic raw's context with `pattern` for its filters.
fn image(pattern: &Pattern<u32>) -> ImageContext {
    let mut image = apertrust_tools::testing::image();
    image.camera.as_mut().expect("a raw").cfa = Some(pattern.clone());
    image
}

/// temperature at its defaults on `image` but `set`.
fn temperature(image: &ImageContext, set: &[(&str, Value)]) -> Instance<'static> {
    let mut params = Temperature.defaults(image);
    for &(name, ref value) in set {
        params.set(name, value.clone());
    }
    Instance {
        operation: &Temperature,
        params,
        number: 0,
        second_slot: false,
    }
}

/// A float mosaic `size`, its corner at `origin` on the sensor.
fn mosaic(size: [u32; 2], origin: [u32; 2]) -> ImageDesc {
    ImageDesc {
        sensor_origin: origin,
        ..ImageDesc::new(size[0], size[1], Format::Mosaic)
    }
}

/// The fitted viewport's plan of temperature alone on `input`, within `limits`.
fn planned(gpu: &GpuContext, instance: &Instance, image: &ImageContext, input: ImageDesc) -> Plan {
    let pipe = Pipe::Viewport {
        width: input.width,
        height: input.height,
    };
    plan(
        std::slice::from_ref(instance),
        image,
        input,
        pipe,
        &Limits::of(gpu),
    )
    .expect("a plan")
}

/// The readout's counts of `values` on `input`, temperature alone in a viewport pipeline.
fn counted_in_a_pipeline(
    gpu: &GpuContext,
    pattern: &Pattern<u32>,
    input: ImageDesc,
    values: &[f32],
) -> Vec<u32> {
    let image = image(pattern);
    let plan = planned(gpu, &temperature(&image, &[]), &image, input);
    let uploaded = GpuImage::with_desc(gpu, input).expect("it fits");
    gpu.queue
        .write_buffer(uploaded.buffer(), 0, bytemuck::cast_slice(values));
    let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, uploaded)).expect("it builds");
    pipeline.ask_readouts(gpu, &[Asked::whole("temperature", CHROMA_GRID)]);
    pipeline.render(gpu).expect("it renders");
    let [(readout, words)] = &counts(gpu, &mut pipeline)[..] else {
        panic!("one readout counted");
    };
    assert_eq!(*readout, CHROMA_GRID);
    words.clone()
}

/// The readout's counts of `values` by its entry point alone, its pass as `cells` makes
/// it, the GPU time in `timer`'s slot where given.
fn dispatched(
    gpu: &GpuContext,
    kernel: &ImageKernel,
    cells: &Cells,
    values: &wgpu::Buffer,
    timer: Option<(&GpuTimer, u32)>,
) -> Vec<u32> {
    let pass = cells.pass();
    let [width, height] = pass.pass.size.expect("its cells");
    let block = PassHeader::whole(width, height).uniform_block(&pass.pass.params);
    let device = &gpu.device;
    let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("chroma_grid"),
        contents: &block,
        usage: wgpu::BufferUsages::UNIFORM,
    });
    let counts = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("chroma_grid"),
        contents: &[0; WORDS * 4],
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    });
    let entries =
        [(0, values), (3, &uniform), (10, &counts)].map(|(binding, buffer)| wgpu::BindGroupEntry {
            binding,
            resource: buffer.as_entire_binding(),
        });
    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("chroma_grid"),
        layout: &kernel.pipeline().get_bind_group_layout(0),
        entries: &entries,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    {
        let mut compute = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("chroma_grid"),
            timestamp_writes: timer.map(|(timer, slot)| timer.writes(slot)),
        });
        compute.set_pipeline(kernel.pipeline());
        compute.set_bind_group(0, &bind_group, &[]);
        compute.dispatch_workgroups(width.div_ceil(16), height.div_ceil(16), 1);
    }
    gpu.submit([encoder.finish()]);
    let bytes = read_buffer(gpu, &counts, (WORDS * 4) as u64).expect("read");
    bytemuck::pod_collect_to_vec(&bytes)
}

/// The kernel's `chroma_grid` entry point.
fn kernel(gpu: &GpuContext) -> ImageKernel {
    pollster::block_on(ImageKernel::with_entry_point(
        gpu,
        "temperature",
        KERNEL.wgsl,
        CHROMA_GRID,
    ))
    .expect("it compiles")
}

/// A storage buffer of `values`.
fn buffer(gpu: &GpuContext, values: &[f32]) -> wgpu::Buffer {
    (gpu.device).create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("input"),
        contents: bytemuck::cast_slice(values),
        usage: wgpu::BufferUsages::STORAGE,
    })
}

/// What a synthetic cell is made to be.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// Of a chromaticity on the grid, counted.
    Counted,
    /// A mean at 0.95 of white or above.
    Clipped,
    /// A mean below 1/256 of white.
    NearBlack,
    /// A ratio beyond the grid.
    OffGrid,
}

/// xorshift32: the same numbers on every computer.
struct Numbers(u32);

impl Numbers {
    /// A number in `low..high`.
    fn between(&mut self, low: f32, high: f32) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        low + (high - low) * (x >> 8) as f32 / (1 << 24) as f32
    }
}

/// Whether a cell of `means` is clear of every edge its count turns on, so no GPU's
/// rounding moves it: 1e-5 from a bin's edge in `ln` of either ratio, a ten-thousandth
/// (relative) from the clip and near-black thresholds, and of its weight's rounding.
fn clear(means: [f32; 3]) -> bool {
    let near = |value: f64, edge: f64, by: f64| (value - edge).abs() < by;
    let [r, g, b] = means.map(f64::from);
    let thresholds = (means.iter().map(|&m| f64::from(m)))
        .any(|m| near(m, f64::from(CLIPPED), 1e-4) || near(m / f64::from(NEAR_BLACK), 1.0, 1e-4));
    let edge = |ratio: f64| {
        let at = (ratio.ln() - f64::from(GRID_RANGE[0])) * 32.0;
        near(at, at.round(), 32.0 * 1e-5)
    };
    let weight = 16.0 * g.sqrt();
    !thresholds && !edge(g / r) && !edge(g / b) && !near(weight, weight.floor() + 0.5, 1e-4)
}

/// The means of a cell of `kind`, red, green and blue, drawn at random: on the grid, a
/// green from 0.5 % to 90 % of white, or one of the three left out. Some draws miss their
/// kind, a counted one clipped, say, and are drawn again.
fn means(kind: Kind, numbers: &mut Numbers) -> [f32; 3] {
    // The mean of a colour `at` ln(G/C) from green `g`.
    let colour = |g: f32, at: f32| g * (-at).exp();
    let c = (numbers.between(0.0, 3.0) as usize).min(2);
    let g = numbers.between(0.005, 0.9);
    let [u, v] = [(); 2].map(|()| numbers.between(-0.95, 2.95));
    let mut means = [colour(g, u), g, colour(g, v)];
    match kind {
        Kind::Counted => {}
        Kind::Clipped => means[c] = numbers.between(CLIPPED, 1.3),
        Kind::NearBlack => means[c] = numbers.between(-0.01, NEAR_BLACK),
        Kind::OffGrid => {
            // Below the grid a dim green, above it a bright one, so neither the colour off
            // the grid nor the other is clipped or near black.
            let (g, off) = match numbers.between(0.0, 2.0) < 1.0 {
                true => (0.1, numbers.between(-1.4, -1.05)),
                false => (0.85, numbers.between(3.05, 3.4)),
            };
            let on = numbers.between(0.2, 1.5);
            let [u, v] = if c == 1 { [on, off] } else { [off, on] };
            means = [colour(g, u), g, colour(g, v)];
        }
    }
    means
}

/// A synthetic image of `input`'s size and format, `cells` its cells: each counted cell
/// of `kinds` in turn, its values spread round its means, drawn until it is of its kind
/// and clear of every edge; every other value at random, uncounted.
fn synthetic(cells: &Cells, input: &ImageDesc, kinds: &[Kind], seed: u32) -> Vec<f32> {
    let mut numbers = Numbers(seed);
    let channels = if input.format == Format::Rgba { 4 } else { 1 };
    let pixels = (input.width * input.height) as usize;
    let mut values: Vec<f32> = (0..pixels * channels)
        .map(|_| numbers.between(0.05, 0.6))
        .collect();
    let [across, down] = cells.counted();
    let counted = (0..down).flat_map(|y| (0..across).map(move |x| [x, y]));
    for (at, kind) in counted.zip(kinds.iter().cycle()) {
        loop {
            let target = means(*kind, &mut numbers);
            for (i, c) in cells.values(at) {
                values[i] = target[c] * numbers.between(0.97, 1.03);
            }
            let means = cells.means(&values, at).expect("a whole cell");
            let left_out = chroma_grid::bin(means).is_none();
            if clear(means) && left_out == (*kind != Kind::Counted) {
                break;
            }
        }
    }
    values
}

/// Every kind of cell in turn, most of them counted.
const MIXED: [Kind; 7] = [
    Kind::Counted,
    Kind::Counted,
    Kind::Clipped,
    Kind::Counted,
    Kind::NearBlack,
    Kind::Counted,
    Kind::OffGrid,
];

/// Bayer and X-Trans mosaics of every kind of cell, odd sides and corners on the sensor
/// off the pattern, the wider ones counting every second cell: the viewport pipeline's
/// counts are the reference's, every one, and decode to its grid.
#[test]
fn chroma_grid_counts_as_its_reference_on_bayer_and_x_trans() {
    let gpu = gpu();
    // (pattern, size, origin, stride)
    let cases = [
        (bayer(), [150, 97], [0, 0], 1),
        (bayer(), [151, 98], [1, 3], 1),
        (bayer(), [2100, 40], [0, 1], 2),
        (x_trans(), [93, 61], [0, 0], 1),
        (x_trans(), [95, 64], [4, 2], 1),
        (x_trans(), [3100, 31], [12, 21], 2),
    ];
    for (seed, (pattern, size, origin, stride)) in (1..).zip(cases) {
        let input = mosaic(size, origin);
        let cells = Cells::of(&input, Some(&pattern)).expect("cells");
        assert_eq!(cells.stride(), stride);
        let values = synthetic(&cells, &input, &MIXED, seed);
        let expected = chroma_grid::reference(&cells, &values);
        let words = counted_in_a_pipeline(&gpu, &pattern, input, &values);
        assert_eq!(words, expected, "{size:?} at {origin:?}");
        let [across, down] = cells.counted();
        let counted = (across * down) as usize;
        assert!(expected[WORDS - 1] as usize > counted / 2, "most counted");
        let Some(ReadoutValue::Grid(grid)) = Temperature.readout(CHROMA_GRID, &words) else {
            panic!("a grid");
        };
        assert_eq!(grid.cells, u64::from(expected[WORDS - 1]));
        assert_eq!(grid.counts.len(), GRID_BINS * GRID_BINS);
    }
}

/// A three-colour image, each pixel a cell, its RGBA read as red, green and blue: the
/// entry point's counts are the reference's.
#[test]
fn chroma_grid_counts_as_its_reference_on_three_colours() {
    let gpu = gpu();
    let kernel = kernel(&gpu);
    for (seed, size) in [(7, [40, 30]), (8, [2051, 3])] {
        let input = ImageDesc::rgba(size[0], size[1]);
        let cells = Cells::of(&input, None).expect("cells");
        let values = synthetic(&cells, &input, &MIXED, seed);
        let words = dispatched(&gpu, &kernel, &cells, &buffer(&gpu, &values), None);
        assert_eq!(words, chroma_grid::reference(&cells, &values), "{size:?}");
    }
}

/// Grey cells but every third cell of `kind`: the GPU counts only the grey ones, as the
/// reference does, on Bayer and X-Trans.
fn left_out(kind: Kind) {
    let gpu = gpu();
    for (seed, pattern) in [(11, bayer()), (12, x_trans())] {
        let input = mosaic([60, 42], [1, 1]);
        let cells = Cells::of(&input, Some(&pattern)).expect("cells");
        let kinds = [Kind::Counted, Kind::Counted, kind];
        let values = synthetic(&cells, &input, &kinds, seed);
        let expected = chroma_grid::reference(&cells, &values);
        // Every third cell counted is of `kind`, the rest grey.
        let [across, down] = cells.counted();
        let grey = (0..across * down).filter(|n| n % 3 != 2).count();
        assert_eq!(expected[WORDS - 1] as usize, grey, "{kind:?}");
        let words = counted_in_a_pipeline(&gpu, &pattern, input, &values);
        assert_eq!(words, expected, "{kind:?}");
    }
}

/// A clipped cell, any mean at 0.95 of white or above, is left out.
#[test]
fn chroma_grid_leaves_clipped_cells_out() {
    left_out(Kind::Clipped);
}

/// A near-black cell, any mean below 1/256 of white, is left out.
#[test]
fn chroma_grid_leaves_near_black_cells_out() {
    left_out(Kind::NearBlack);
}

/// A cell whose ratios fall off the grid is left out.
#[test]
fn chroma_grid_leaves_cells_off_the_grid_out() {
    left_out(Kind::OffGrid);
}

/// Its key holds whatever White balance applies, its mode and its coefficients, which
/// its uniforms leave out, and moves with its input.
#[test]
fn chroma_grid_s_key_is_left_by_white_balance() {
    let gpu = gpu();
    let image = image(&bayer());
    let key = |set: &[(&str, Value)], input: ImageDesc| {
        let plan = planned(&gpu, &temperature(&image, set), &image, input);
        let op = (plan.operations.iter())
            .find(|op| op.id == "temperature")
            .expect("planned");
        let [readout] = &op.readouts[..] else {
            panic!("{:?}", op.readouts);
        };
        readout.key
    };
    let input = mosaic([64, 48], [0, 0]);
    let at_defaults = key(&[], input);
    let white_balances: [&[(&str, Value)]; 3] = [
        &[("red", Value::Float(2.5)), ("preset", Value::Choice(2))],
        &[("blue", Value::Float(0.7)), ("preset", Value::Choice(2))],
        &[
            ("preset", Value::Choice(3)),
            ("late_correction", Value::Bool(false)),
        ],
    ];
    for set in white_balances {
        assert_eq!(key(set, input), at_defaults, "{set:?}");
    }
    assert_ne!(
        key(&[], mosaic([64, 48], [1, 0])),
        at_defaults,
        "another input"
    );
}

/// A mosaic larger than the GPU binds at once has no readout, and the plan says why
/// (`PlannedOperation::readouts_too_large`): its pass would bind it whole. temperature
/// still runs, in row strips.
#[test]
fn chroma_grid_reads_nothing_over_one_binding() {
    let gpu = gpu();
    let image = image(&bayer());
    let input = mosaic([64, 48], [0, 0]);
    let readouts = |binding| {
        let limits = Limits {
            binding,
            ..Limits::of(&gpu)
        };
        let pipe = Pipe::Viewport {
            width: 64,
            height: 48,
        };
        let instance = temperature(&image, &[]);
        let plan = plan(&[instance], &image, input, pipe, &limits).expect("a plan");
        let op = (plan.operations.iter())
            .find(|op| op.id == "temperature")
            .expect("planned");
        (op.readouts.len(), op.readouts_too_large)
    };
    assert_eq!(readouts(input.buffer_size()), (1, false));
    assert_eq!(readouts(input.buffer_size() - 4), (0, true));
}

/// The raw.pixls.us corpus, where `tools/fetch-raw-corpus.sh` puts it or under
/// `APERTRUST_RAW_CORPUS`.
fn corpus() -> PathBuf {
    std::env::var_os("APERTRUST_RAW_CORPUS").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-images/raw.pixls.us"),
        PathBuf::from,
    )
}

/// Three corpus raws: Bayer RGGB with black levels apart by one, its corner on the sensor
/// at [136, 42]; X-Trans, its corner at an odd row; and Bayer GBRG, a phase of its own.
const CORPUS_RAWS: [&str; 3] = [
    "Canon/EOS 5D Mark IV/B13A0729.CR2",
    "Fujifilm/X-T5/DSCF0021.RAF",
    "Leica/Q2/L1000750.DNG",
];

/// On three corpus raws, temperature's input as rawprepare gives it on a default edit,
/// its black subtracted (values below 0 among them, the X-T5's and the Q2's), its corner
/// on the sensor and its pattern the camera's: the viewport pipeline's counts are the reference's, every one but those
/// a cell within 1e-5 of a bin's edge, or of a threshold or its weight's rounding, may
/// move, each within that cell's bin or its neighbours, by its weight at most.
#[test]
#[ignore = "needs the raw.pixls.us corpus (APERTRUST_RAW_CORPUS)"]
fn chroma_grid_counts_as_its_reference_on_corpus_raws() {
    let gpu = gpu();
    let mut below_black = 0;
    for name in CORPUS_RAWS {
        let decoded = apertrust_raw::decode_file(corpus().join(name)).expect("the raw decodes");
        let image = raw::image_context(&decoded);
        let upload = || {
            raw::upload(&gpu, &decoded)
                .expect("a mosaic")
                .expect("it uploads")
        };
        let instances = edit::instances(&Edit::default(), OPERATIONS, &[], &image)
            .all()
            .expect("a default edit");
        let at = (instances.iter())
            .position(|instance| instance.operation.manifest().id == "temperature")
            .expect("temperature runs");
        let mosaic = upload().desc();
        let pipe = Pipe::Viewport {
            width: mosaic.width,
            height: mosaic.height,
        };
        let rendered = |instances: &[Instance], readout: bool| {
            let plan = plan(instances, &image, mosaic, pipe, &Limits::of(&gpu)).expect("a plan");
            let mut pipeline =
                pollster::block_on(Pipeline::new(&gpu, plan, upload())).expect("it builds");
            if readout {
                pipeline.ask_readouts(&gpu, &[Asked::whole("temperature", CHROMA_GRID)]);
            }
            pipeline.render(&gpu).expect("it renders");
            pipeline
        };
        // temperature's input: what the operations before it give.
        let before = rendered(&instances[..at], false).output();
        let input = before.desc();
        assert_eq!(input.format, Format::Mosaic, "{name}");
        let bytes = read_buffer(&gpu, before.buffer(), input.buffer_size()).expect("read");
        let values: Vec<f32> = bytemuck::pod_collect_to_vec(&bytes);
        let below = values.iter().filter(|&&v| v < 0.0).count();
        below_black += below;
        let [(_, words)] = &counts(&gpu, &mut rendered(&instances[..=at], true))[..] else {
            panic!("{name}: one readout counted");
        };
        let cfa = image.camera.as_ref().and_then(|c| c.cfa.as_ref());
        let cells = Cells::of(&input, cfa).expect("cells");
        let expected = chroma_grid::reference(&cells, &values);
        // The cells a GPU's rounding may move, the bins they may move between and by how
        // much.
        let bins = GRID_BINS * GRID_BINS;
        let (mut near, mut slack, mut unclear) = (vec![false; bins], 0u64, 0u32);
        let [across, down] = cells.counted();
        for at in (0..down).flat_map(|y| (0..across).map(move |x| [x, y])) {
            let means = cells.means(&values, at).expect("a whole cell");
            if clear(means) {
                continue;
            }
            unclear += 1;
            let [r, g, b] = means.map(f64::from);
            slack += (16.0 * g.max(0.0).sqrt()).round() as u64 + 1;
            let bin = |ratio: f64| ((ratio.ln() - f64::from(GRID_RANGE[0])) * 32.0).floor();
            let (u, v) = (bin(g / r), bin(g / b));
            for dv in [-1.0, 0.0, 1.0] {
                for du in [-1.0, 0.0, 1.0] {
                    let (u, v) = (u + du, v + dv);
                    let side = 0.0..GRID_BINS as f64;
                    if side.contains(&u) && side.contains(&v) {
                        near[v as usize * GRID_BINS + u as usize] = true;
                    }
                }
            }
        }
        let moved: Vec<usize> = (0..bins).filter(|&i| words[i] != expected[i]).collect();
        let by: u64 = (moved.iter())
            .map(|&i| u64::from(words[i].abs_diff(expected[i])))
            .sum();
        let cells_counted = words[WORDS - 1];
        println!(
            "{name}: {}x{} at {:?}, {below} values below black, {cells_counted} of {} cells \
             counted, {unclear} near an edge, {} bins moved by {by}",
            input.width,
            input.height,
            input.sensor_origin,
            across * down,
            moved.len(),
        );
        assert!(cells_counted > (across * down) / 4, "{name}: most counted");
        assert!(moved.iter().all(|&i| near[i]), "{name}: {moved:?}");
        assert!(by <= 2 * slack, "{name}: {by} over {slack}");
        assert!(
            cells_counted.abs_diff(expected[WORDS - 1]) <= unclear,
            "{name}"
        );
    }
    assert!(below_black > 0, "values below black among them");
}

/// What counting a 61 MP mosaic costs, the 7R V's 9504 × 6336 photosites of Bayer, every
/// fifth cell each way, 603,000 cells: its entry point's GPU time by timestamps, the
/// median and the least of 50 after 10 to warm up, twice. A measurement, its counts
/// checked by the tests above, run on its own: `cargo test --release -p apertrust-engine
/// chroma_grid_s_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, run on its own in release"]
fn chroma_grid_s_cost_at_61_mp() {
    let gpu = gpu();
    let Some(timer) = GpuTimer::new(&gpu, 60) else {
        println!("no timestamps on {}", gpu.adapter.get_info().name);
        return;
    };
    let kernel = kernel(&gpu);
    let pattern = bayer();
    let input = mosaic([9504, 6336], [0, 0]);
    let cells = Cells::of(&input, Some(&pattern)).expect("cells");
    assert_eq!((cells.stride(), cells.counted()), (5, [951, 634]));
    let mut numbers = Numbers(1);
    let (width, height) = (input.width as usize, input.height as usize);
    let values: Vec<f32> = (0..width * height)
        .map(|i| {
            let (x, y) = (i % width, i / width);
            let cast = [1.6, 1.0, 1.3][pattern.values[(y % 2) * 2 + x % 2] as usize];
            let level = 0.002 + 0.9 * (x as f32 / width as f32).powi(2);
            (level / cast * numbers.between(0.9, 1.1)).min(1.0)
        })
        .collect();
    let mosaic = buffer(&gpu, &values);
    for run in 0..2 {
        for slot in 0..60 {
            dispatched(&gpu, &kernel, &cells, &mosaic, Some((&timer, slot)));
        }
        let mut times = timer.read(&gpu, 60).expect("timed")[10..].to_vec();
        times.sort_by(f64::total_cmp);
        let (median, least) = (times[times.len() / 2], times[0]);
        let adapter = gpu.adapter.get_info().name;
        println!("{adapter}, run {run}: median {median:.3} ms, least {least:.3}");
    }
}
