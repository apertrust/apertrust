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

//! `rgbcurve`'s `input_histogram` and `output_histogram` in a viewport pipeline (decision
//! 19; Curves' T28), on every adapter, CI's software GPUs among them: each against a CPU
//! count of what it reads, red, green, blue and luminance in 256 bins on the curve's axes,
//! over the ramp and the sweep, in each of Curves' setups, with Middle grey in the centre
//! on and off. The output's is what reads a tab whose instance is not planned (decision
//! 140), counted on the defaults' axes whatever the instance's. Each instance's readouts
//! are asked by its number.

use apertrust_color::WorkingProfile;
use apertrust_operations::rgbcurve::{
    HISTOGRAM_BINS, HISTOGRAMS, INPUT_HISTOGRAM, OUTPUT_HISTOGRAM, RgbCurve,
};
use apertrust_plugin::{ImageContext, ImageDesc, Operation, ReadoutValue, Value};

use super::{Asked, counts, rendered};
use crate::compute::read_buffer;
use crate::gpu::GpuContext;
use crate::pipeline::{Instance, Limits, Pipe, Pipeline, plan};
use crate::testing::gpu;

/// The ramp's and the sweep's sides: the ramp cycling over three workgroups of the
/// readouts' 64 pixels across and two down; the sweep its hues across and its saturations
/// within each level down.
const RAMP: [u32; 2] = [150, 97];
const SWEEP: [u32; 2] = [360, 23 * 8];

/// Curves' three setups, Luma's, RGB's and Red, Green and Blue's, each with one curve
/// bent, so the output differs from the input.
type Set = &'static [(&'static str, Value)];
const SETUPS: [Set; 3] = [
    &[],
    &[("preserve_colors", Value::Choice(0))],
    &[("curve_autoscale", Value::Choice(1))],
];

/// `rgbcurve` in `setup`, its first curve through (0.4, 0.6), and in the third setup its
/// second and third through other points, with Middle grey in the centre `compensated`.
fn instance(setup: Set, compensated: bool) -> Instance<'static> {
    let mut params = RgbCurve.schema().defaults();
    for &(name, value) in setup {
        params.set(name, value);
    }
    for (curve, [x, y]) in [[0.4, 0.6], [0.3, 0.2], [0.7, 0.9]].into_iter().enumerate() {
        params.set(&format!("curve_num_nodes_{curve}"), Value::Int(3));
        params.set(&format!("curve_nodes_{curve}_1_x"), Value::Float(x));
        params.set(&format!("curve_nodes_{curve}_1_y"), Value::Float(y));
        params.set(&format!("curve_nodes_{curve}_2_x"), Value::Float(1.0));
        params.set(&format!("curve_nodes_{curve}_2_y"), Value::Float(1.0));
    }
    params.set("compensate_middle_grey", Value::Bool(compensated));
    Instance {
        operation: &RgbCurve,
        params,
        number: 0,
    }
}

/// The ramp: neutral greys one per 1/16 EV from 2⁻¹⁶ to 2⁴, then black, a negative grey
/// and 1 exactly, cycling over the image.
fn ramp() -> Vec<[f32; 3]> {
    let mut greys: Vec<f32> = (0..=16 * 20)
        .map(|step| (-16.0 + step as f32 / 16.0).exp2())
        .collect();
    greys.extend([0.0, -0.1, 1.0]);
    let [width, height] = RAMP.map(|side| side as usize);
    (0..width * height)
        .map(|i| [greys[i % greys.len()]; 3])
        .collect()
}

/// The golden harness's sweep (`synthetic::sweep`): hue across, saturation from neutral to
/// beyond the gamut within each of eight levels down.
fn sweep() -> Vec<[f32; 3]> {
    const SATURATIONS: [f32; 23] = [
        0.0, 0.05, 0.1, 0.15, 0.2, 0.25, 0.3, 0.35, 0.4, 0.45, 0.5, 0.55, 0.6, 0.65, 0.7, 0.75,
        0.8, 0.85, 0.9, 0.95, 1.0, 1.1, 1.25,
    ];
    const LEVELS: [f32; 8] = [0.001, 0.01, 0.05, 0.18, 0.5, 1.0, 2.0, 4.0];
    let pure = |hue: f32| {
        let sector = hue / 60.0;
        let f = |offset: f32| (((sector + offset) % 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0);
        [f(0.0), f(4.0), f(2.0)]
    };
    let mut pixels = Vec::new();
    for level in LEVELS {
        for saturation in SATURATIONS {
            for hue in 0..SWEEP[0] {
                let pure = pure(hue as f32);
                pixels.push(pure.map(|c| level * (1.0 + saturation * (c - 1.0))));
            }
        }
    }
    pixels
}

/// The bins a pixel may fall in, in one histogram: its own, or on an edge between two
/// bins either, where a GPU may count it either side.
#[derive(Clone, Copy)]
struct Counted {
    lowest: usize,
    highest: usize,
}

/// Where `v` falls on the curve's axes, `compensated` in `profile` or linear, as the kernel
/// bins it.
fn bin(v: f32, compensated: bool, profile: &WorkingProfile) -> Counted {
    let on_axis = if compensated {
        profile.compensate_middle_grey(v)
    } else {
        v
    };
    let at = f64::from(on_axis) * HISTOGRAM_BINS as f64;
    let last = HISTOGRAM_BINS - 1;
    let bin = at.clamp(0.0, last as f64) as usize;
    // Within a few ulps of an edge between two bins.
    let edge = at.round();
    if (at - edge).abs() < 2e-3 && (1.0..=last as f64).contains(&edge) {
        let edge = edge as usize;
        return Counted {
            lowest: edge - 1,
            highest: edge,
        };
    }
    Counted {
        lowest: bin,
        highest: bin,
    }
}

/// The CPU count of `pixels` into the four histograms, red, green, blue and luminance, on
/// the curve's axes, `compensated` or linear.
fn expected(pixels: &[[f32; 3]], compensated: bool) -> [Vec<Counted>; HISTOGRAMS] {
    let profile = WorkingProfile::linear_rec2020();
    let luminance = profile.rgb_to_xyz_d50[1];
    let mut counted: [Vec<Counted>; HISTOGRAMS] = Default::default();
    for &rgb in pixels {
        let y = luminance[0] * rgb[0] + luminance[1] * rgb[1] + luminance[2] * rgb[2];
        for (h, v) in [rgb[0], rgb[1], rgb[2], y].into_iter().enumerate() {
            counted[h].push(bin(v, compensated, &profile));
        }
    }
    counted
}

/// Whether `counts`, one histogram's bins, are `pixels` counted exactly, a pixel on a bin's
/// edge either side: the counts below each edge between the pixels that must lie below it
/// and those that may.
fn matches(counts: &[u32], pixels: &[Counted]) -> Result<(), String> {
    let total: u64 = counts.iter().map(|&count| u64::from(count)).sum();
    if total != pixels.len() as u64 {
        return Err(format!("{total} counted of {} pixels", pixels.len()));
    }
    // The pixels whose highest bin, and whose lowest, is each bin.
    let (mut highest, mut lowest) = ([0u64; HISTOGRAM_BINS], [0u64; HISTOGRAM_BINS]);
    for pixel in pixels {
        highest[pixel.highest] += 1;
        lowest[pixel.lowest] += 1;
    }
    let (mut below, mut must, mut may) = (0, 0, 0);
    for edge in 1..HISTOGRAM_BINS {
        below += u64::from(counts[edge - 1]);
        must += highest[edge - 1];
        may += lowest[edge - 1];
        if !(must..=may).contains(&below) {
            return Err(format!(
                "{below} below bin {edge}, {must} to {may} expected"
            ));
        }
    }
    Ok(())
}

/// Counts what `pipeline`, over `size`, makes of its input through `rgbcurve` as
/// `instance`, both readouts asked: the input's and the output's words, and the output the
/// render made. The pipeline is updated in place, its kernels compiled once.
fn count(
    gpu: &GpuContext,
    pipeline: Pipeline,
    size: [u32; 2],
    instance: Instance<'static>,
) -> (Pipeline, [Vec<u32>; 2], Vec<[f32; 3]>) {
    let [width, height] = size;
    let pipe = Pipe::Viewport { width, height };
    let image = ImageContext::full(width, height);
    let input = ImageDesc::rgba(width, height);
    let plan = plan(&[instance], &image, input, pipe, &Limits::of(gpu)).expect("a plan");
    let mut pipeline = pollster::block_on(pipeline.update(gpu, plan)).expect("it updates");
    let asked = [
        Asked::whole("rgbcurve", INPUT_HISTOGRAM),
        Asked::whole("rgbcurve", OUTPUT_HISTOGRAM),
    ];
    pipeline.ask_readouts(gpu, &asked);
    pipeline.render(gpu).expect("it renders");
    let output = pipeline.output().download(gpu).expect("it downloads");
    let output = output.into_iter().map(|[r, g, b, _]| [r, g, b]).collect();
    let counted = counts(gpu, &mut pipeline);
    let words = |id| {
        let found = counted.iter().find(|(readout, _)| *readout == id);
        found.map(|(_, words)| words.clone()).expect("counted")
    };
    (
        pipeline,
        [INPUT_HISTOGRAM, OUTPUT_HISTOGRAM].map(words),
        output,
    )
}

/// Each histogram of each readout against the CPU count of what it reads: the input on the
/// instance's axes, the output on linear ones, the defaults'.
#[test]
fn the_histograms_count_the_input_and_the_output_on_the_curve_s_axes() {
    let gpu = gpu();
    for (image, pixels, size) in [("ramp", ramp(), RAMP), ("sweep", sweep(), SWEEP)] {
        let mut pipeline = rendered(&gpu, &[instance(&[], false)], &pixels, size);
        for setup in SETUPS {
            for compensated in [false, true] {
                let (updated, [input, output], rendered) =
                    count(&gpu, pipeline, size, instance(setup, compensated));
                pipeline = updated;
                for (readout, words, read, axes) in [
                    (INPUT_HISTOGRAM, &input, &pixels, compensated),
                    (OUTPUT_HISTOGRAM, &output, &rendered, false),
                ] {
                    let expected = expected(read, axes);
                    let chunks = words.chunks(HISTOGRAM_BINS);
                    for (h, (counts, pixels)) in chunks.zip(&expected).enumerate() {
                        if let Err(error) = matches(counts, pixels) {
                            panic!(
                                "{image}, {setup:?}, compensated {compensated}: {readout}'s \
                                 histogram {h}: {error}"
                            );
                        }
                    }
                    let Some(ReadoutValue::Histogram(histogram)) = RgbCurve.readout(readout, words)
                    else {
                        panic!("a histogram");
                    };
                    assert_eq!(histogram.pixels, pixels.len() as u64);
                }
            }
        }
    }
}

/// With two instances planned, each has its own readouts, asked by its number (decision
/// 140): the second's input is the first's output, which a pipeline of the first alone
/// makes, and none is asked of an instance not planned.
#[test]
fn each_instance_s_readouts_are_asked_by_its_number() {
    let gpu = gpu();
    let pixels = sweep();
    let first = instance(SETUPS[0], false);
    let second = Instance {
        number: 2,
        ..instance(SETUPS[2], false)
    };
    let alone = rendered(&gpu, std::slice::from_ref(&first), &pixels, SWEEP);
    let between = alone.output().download(&gpu).expect("it downloads");
    let between: Vec<[f32; 3]> = between.into_iter().map(|[r, g, b, _]| [r, g, b]).collect();
    let mut pipeline = rendered(&gpu, &[first, second], &pixels, SWEEP);
    let key =
        |pipeline: &Pipeline, number| pipeline.readout_key("rgbcurve", number, INPUT_HISTOGRAM);
    assert!(key(&pipeline, 0).is_some() && key(&pipeline, 0) != key(&pipeline, 2));
    assert_eq!(key(&pipeline, 1), None);
    let asked = Asked {
        instance: 2,
        ..Asked::whole("rgbcurve", INPUT_HISTOGRAM)
    };
    pipeline.ask_readouts(&gpu, &[asked]);
    pipeline.render(&gpu).expect("it renders");
    let counted = pipeline.take_counted();
    let [counted] = &counted[..] else {
        panic!("one readout counted");
    };
    assert_eq!((counted.instance, counted.readout), (2, INPUT_HISTOGRAM));
    let bytes = read_buffer(&gpu, &counted.counts, counted.counts.size()).expect("read");
    let words: Vec<u32> = (bytes.as_chunks::<4>().0.iter())
        .map(|word| u32::from_le_bytes(*word))
        .collect();
    let expected = expected(&between, false);
    for (h, (counts, pixels)) in words.chunks(HISTOGRAM_BINS).zip(&expected).enumerate() {
        matches(counts, pixels).unwrap_or_else(|error| panic!("histogram {h}: {error}"));
    }
}
