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

//! `rgblevels`' `input_histogram` in a viewport pipeline (decision 19; Levels' graph), on
//! every adapter, CI's software GPUs among them: greys, and colours whose channels and
//! luminance differ, each in darktable's bin of its value in each of the four histograms,
//! red, green, blue and luminance, the ends holding what lies beyond 0 and 1, in each of
//! Levels' setups; its key, which the levels leave; and the same counted where it would
//! run while no instance of it does (decision 150).

use apertrust_color::WorkingProfile;
use apertrust_operations::agx::{self, Agx};
use apertrust_operations::exposure::Exposure;
use apertrust_operations::rgblevels::{HISTOGRAM_BINS, HISTOGRAMS, INPUT_HISTOGRAM, RgbLevels};
use apertrust_plugin::{ImageContext, ImageDesc, Operation, ParamValues, ReadoutValue, Value};

use super::{Asked, counts, rendered};
use crate::compute::{GpuImage, read_buffer};
use crate::pipeline::{Instance, Limits, Pipe, Pipeline, Plan, plan};
use crate::testing::gpu;

/// The image: odd sides, three workgroups of the readout's 64 pixels across and two down.
const SIZE: [u32; 2] = [150, 97];

/// Parameters of `rgblevels` off their defaults, by darktable's names.
type Set = &'static [(&'static str, Value)];

/// Levels' two setups, Luma's and Red, Green and Blue's, each with its levels moved, so the
/// instance's output is not its input.
const SETUPS: [Set; 2] = [
    &[
        ("levels_0_black", Value::Float(0.1)),
        ("levels_0_grey", Value::Float(0.4)),
    ],
    &[
        ("autoscale", Value::Choice(1)),
        ("levels_1_white", Value::Float(0.7)),
        ("levels_2_grey", Value::Float(0.6)),
    ],
];

/// `rgblevels` with its defaults but `set`.
fn rgblevels(set: Set) -> Instance<'static> {
    let mut params = RgbLevels.schema().defaults();
    for &(name, ref value) in set {
        params.set(name, value.clone());
    }
    Instance {
        operation: &RgbLevels,
        params,
        number: 0,
        second_slot: false,
    }
}

/// The value at the middle of darktable's bin `bin`, `(bin + 0.5) / 255`, half a bin from
/// either edge.
fn centre(bin: usize) -> f32 {
    (bin as f32 + 0.5) / 255.0
}

/// darktable's bin of `v`, `(int)CLAMP(255 v, 0, 255)`, where it lies a tenth of a bin clear
/// of an edge; `None` nearer, where GPUs may round it either way.
fn bin(v: f64) -> Option<usize> {
    let at = (v * 255.0).clamp(0.0, 255.0);
    let clear = (at - at.round()).abs() > 0.1 || at <= 0.0 || at >= 255.0;
    clear.then_some(at as usize)
}

/// Pixels of known values counted into darktable's bins, one count a pixel in each of the
/// four histograms: greys at the middle of bins across the axis, colours whose channels and
/// luminance fall in different bins, and at the ends black, a negative grey, 1 exactly and
/// beyond, which the ends hold, 1 the last bin; cycling over the image, in each setup, the input counted
/// whatever the levels make of it.
#[test]
fn input_histogram_counts_each_value_in_darktable_s_bin_in_each_channel() {
    let gpu = gpu();
    let [width, height] = SIZE.map(|side| side as usize);
    let luminance = WorkingProfile::linear_rec2020().rgb_to_xyz_d50[1];
    let mut values: Vec<[f32; 3]> = [0, 1, 37, 100, 127, 128, 200, 254]
        .into_iter()
        .map(|bin| [centre(bin); 3])
        .collect();
    values.extend([
        [centre(10), centre(120), centre(250)],
        [centre(240), centre(30), centre(90)],
        [centre(60), centre(200), centre(5)],
        [0.0; 3],
        [-0.1; 3],
        [1.0, 2.0, 1.0],
        [4.0, 0.5, -2.0],
    ]);
    let pixels: Vec<[f32; 3]> = (0..width * height)
        .map(|i| values[i % values.len()])
        .collect();
    let mut expected = vec![0u32; HISTOGRAMS * HISTOGRAM_BINS];
    for rgb in &pixels {
        let y: f64 = (rgb.iter().zip(luminance))
            .map(|(&c, w)| f64::from(c) * f64::from(w))
            .sum();
        let channels = [rgb[0], rgb[1], rgb[2]].map(f64::from);
        for (h, v) in channels.into_iter().chain([y]).enumerate() {
            let bin = bin(v).unwrap_or_else(|| panic!("{rgb:?}: {v} on a bin's edge"));
            expected[h * HISTOGRAM_BINS + bin] += 1;
        }
    }
    for set in SETUPS {
        let mut pipeline = rendered(&gpu, &[rgblevels(set)], &pixels, SIZE);
        pipeline.ask_readouts(&gpu, &[Asked::whole("rgblevels", INPUT_HISTOGRAM)]);
        pipeline.render(&gpu).expect("it renders");
        let [(readout, words)] = &counts(&gpu, &mut pipeline)[..] else {
            panic!("one readout counted");
        };
        assert_eq!(*readout, INPUT_HISTOGRAM);
        for (h, (counted, expected)) in words
            .chunks(HISTOGRAM_BINS)
            .zip(expected.chunks(HISTOGRAM_BINS))
            .enumerate()
        {
            assert_eq!(counted, expected, "{set:?}: histogram {h}");
        }
        let Some(ReadoutValue::Histogram(histogram)) = RgbLevels.readout(INPUT_HISTOGRAM, words)
        else {
            panic!("a histogram");
        };
        assert_eq!(histogram.pixels, (width * height) as u64);
    }
}

/// Its key moves with what it reads, the input, and not with the levels or the setup,
/// which the graph redraws without a count.
#[test]
fn input_histogram_s_key_leaves_the_levels() {
    let gpu = gpu();
    let [width, height] = SIZE;
    let key = |set: Set| {
        let pipe = Pipe::Viewport { width, height };
        let image = ImageContext::full(width, height);
        let input = ImageDesc::rgba(width, height);
        let plan = plan(&[rgblevels(set)], &image, input, pipe, &Limits::of(&gpu));
        let plan = plan.expect("a plan");
        let op = (plan.operations.iter())
            .find(|op| op.id == "rgblevels")
            .expect("planned");
        let [readout] = &op.readouts[..] else {
            panic!("{:?}", op.readouts);
        };
        readout.key
    };
    let first = key(SETUPS[0]);
    assert_eq!(key(SETUPS[1]), first);
    assert_eq!(key(&[("preserve_colors", Value::Choice(0))]), first);
}

/// `operation` at its defaults, its instance `number`.
fn at_defaults(operation: &'static dyn Operation, number: u32) -> Instance<'static> {
    Instance {
        operation,
        params: ParamValues::new(),
        number,
        second_slot: false,
    }
}

/// The viewport's plan of `instances` over the image.
fn viewport(gpu: &crate::gpu::GpuContext, instances: &[Instance]) -> Plan {
    let [width, height] = SIZE;
    let pipe = Pipe::Viewport { width, height };
    let image = ImageContext::full(width, height);
    let input = ImageDesc::rgba(width, height);
    plan(instances, &image, input, pipe, &Limits::of(gpu)).expect("a plan")
}

/// With no instance of `rgblevels` planned, its readouts are planned where an instance
/// would run, after the operation planned next, AgX, whose input they read (decision 150):
/// keyed as an instance's own there would be, apart from AgX's readout of the same name,
/// and counting what that instance's own counts, each of instances 0 and 1. Nowhere at the
/// plan's first operation, past its end, or in another pipe.
#[test]
fn input_histogram_is_counted_where_rgblevels_would_run() {
    let gpu = gpu();
    let [width, height] = SIZE.map(|side| side as usize);
    let exposure = Instance {
        params: {
            let mut params = ParamValues::new();
            params.set("exposure", Value::Float(0.7));
            params
        },
        ..at_defaults(&Exposure, 0)
    };
    let pixels: Vec<[f32; 3]> = (0..width * height)
        .map(|i| {
            let v = (i % 300) as f32 / 256.0;
            [v, 0.5 * v, 1.2 - v]
        })
        .collect();
    let rgba: Vec<[f32; 4]> = pixels.iter().map(|&[r, g, b]| [r, g, b, 1.0]).collect();
    let input = || GpuImage::upload(&gpu, SIZE[0], SIZE[1], &rgba).expect("it uploads");
    // Its own, at its defaults, between exposure and AgX.
    let own = viewport(
        &gpu,
        &[
            exposure.clone(),
            at_defaults(&RgbLevels, 0),
            at_defaults(&Agx, 0),
        ],
    );
    let own_key = (own.operations.iter())
        .find(|op| op.id == "rgblevels")
        .map(|op| op.readouts[0].key);
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, own, input())).expect("it builds");
    pipeline.ask_readouts(&gpu, &[Asked::whole("rgblevels", INPUT_HISTOGRAM)]);
    pipeline.render(&gpu).expect("it renders");
    let [(_, expected)] = &counts(&gpu, &mut pipeline)[..] else {
        panic!("one readout counted");
    };
    // Where it would run: after AgX, the first planned after its place.
    let mut hosted = viewport(&gpu, &[exposure.clone(), at_defaults(&Agx, 0)]);
    assert_eq!(hosted.operations[1].id, "agx");
    for number in [0, 1] {
        hosted
            .host_readouts(1, &at_defaults(&RgbLevels, number))
            .expect("hosted");
    }
    let readouts = &hosted.operations[1].readouts;
    let of: Vec<_> = (readouts.iter())
        .map(|readout| (readout.operation, readout.instance, readout.id))
        .collect();
    assert_eq!(
        of,
        [
            ("agx", 0, agx::INPUT_HISTOGRAM),
            ("rgblevels", 0, INPUT_HISTOGRAM),
            ("rgblevels", 1, INPUT_HISTOGRAM)
        ]
    );
    assert_eq!(Some(readouts[1].key), own_key);
    assert_eq!(readouts[2].key, readouts[1].key);
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, hosted, input())).expect("it builds");
    for number in [0, 1] {
        let asked = Asked {
            instance: number,
            ..Asked::whole("rgblevels", INPUT_HISTOGRAM)
        };
        pipeline.ask_readouts(&gpu, &[asked]);
        pipeline.render(&gpu).expect("it renders");
        let counted = pipeline.take_counted();
        let [counted] = &counted[..] else {
            panic!("one readout counted");
        };
        let of = (counted.operation, counted.instance, counted.readout);
        assert_eq!(of, ("rgblevels", number, INPUT_HISTOGRAM));
        let bytes = read_buffer(&gpu, &counted.counts, counted.counts.size());
        let words: Vec<u32> = (bytes.expect("read").as_chunks::<4>().0.iter())
            .map(|word| u32::from_le_bytes(*word))
            .collect();
        assert_eq!(&words, expected, "instance {number}");
    }
    // Nowhere at the first operation, past the end, or in another pipe.
    let mut bare = viewport(&gpu, &[exposure.clone(), at_defaults(&Agx, 0)]);
    for at in [0, 2] {
        bare.host_readouts(at, &at_defaults(&RgbLevels, 0))
            .expect("nothing to host");
    }
    assert!(
        bare.operations
            .iter()
            .all(|op| op.readouts.iter().all(|r| r.operation == "agx"))
    );
    let image = ImageContext::full(SIZE[0], SIZE[1]);
    let input = ImageDesc::rgba(SIZE[0], SIZE[1]);
    let instances = [exposure, at_defaults(&Agx, 0)];
    let mut export =
        plan(&instances, &image, input, Pipe::Export, &Limits::of(&gpu)).expect("a plan");
    export
        .host_readouts(1, &at_defaults(&RgbLevels, 0))
        .expect("nothing to host");
    assert!(export.operations.iter().all(|op| op.readouts.is_empty()));
}

/// An instance at its second slot, after the tone mappers (decision 151), counts its input
/// there, wherever the instances list it: AgX's output, which a pipeline of AgX alone
/// makes, never the image AgX reads.
#[test]
fn an_instance_at_its_second_slot_counts_its_input_there() {
    let gpu = gpu();
    let [width, height] = SIZE.map(|side| side as usize);
    let pixels: Vec<[f32; 3]> = (0..width * height)
        .map(|i| {
            let v = (i % 300) as f32 / 128.0;
            [v, 0.5 * v, 2.0 - v]
        })
        .collect();
    let agx = at_defaults(&Agx, 0);
    let alone = rendered(&gpu, std::slice::from_ref(&agx), &pixels, SIZE);
    let between = alone.output().download(&gpu).expect("it downloads");
    let between: Vec<[f32; 3]> = between.into_iter().map(|[r, g, b, _]| [r, g, b]).collect();
    assert_ne!(between, pixels, "AgX changes the image");
    let count = |instances: &[Instance], pixels: &[[f32; 3]]| {
        let mut pipeline = rendered(&gpu, instances, pixels, SIZE);
        pipeline.ask_readouts(&gpu, &[Asked::whole("rgblevels", INPUT_HISTOGRAM)]);
        pipeline.render(&gpu).expect("it renders");
        let [(INPUT_HISTOGRAM, words)] = &counts(&gpu, &mut pipeline)[..] else {
            panic!("one readout counted");
        };
        words.clone()
    };
    for set in SETUPS {
        let moved = Instance {
            second_slot: true,
            ..rgblevels(set)
        };
        let expected = count(&[rgblevels(set)], &between);
        assert_eq!(count(&[moved, agx.clone()], &pixels), expected, "{set:?}");
    }
}
