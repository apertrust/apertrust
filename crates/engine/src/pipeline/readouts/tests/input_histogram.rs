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

//! AgX's `input_histogram` in a viewport pipeline (decision 19), on every adapter, CI's
//! software GPUs among them: greys of known exposures each in the bin of the curve's input
//! it encodes to, under the defaults and another range and base primaries, the ends holding
//! what lies beyond the black and white points; and its key, which the look and the
//! curve's shape leave and the range moves; and what counting it costs a render.

use std::time::Instant;

use apertrust_operations::agx::{Agx, HISTOGRAM_BINS, INPUT_HISTOGRAM};
use apertrust_plugin::{ImageContext, ImageDesc, Operation, ReadoutValue, Value};

use super::{Asked, counts, rendered};
use crate::pipeline::{Instance, Limits, Pipe, plan};
use crate::testing::gpu;

/// The image: odd sides, three workgroups of the readout's 64 pixels across and two down.
const SIZE: [u32; 2] = [150, 97];

/// Parameters of `agx` off their defaults, by darktable's names.
type Set = &'static [(&'static str, Value)];

/// AgX with its defaults but `set`.
fn agx(set: Set) -> Instance<'static> {
    let mut params = Agx.schema().defaults();
    for &(name, ref value) in set {
        params.set(name, value.clone());
    }
    Instance {
        operation: &Agx,
        params,
        number: 0,
        second_slot: false,
    }
}

/// The black and white points of `set`, in EV around mid-grey.
fn range(set: Set) -> [f32; 2] {
    let params = agx(set).params;
    ["range_black_relative_ev", "range_white_relative_ev"].map(|name| params.float(name))
}

/// The settings: the defaults; a narrower range; sRGB's base primaries, whose matrix into
/// the base space is no identity.
const MODES: [Set; 3] = [
    &[],
    &[
        ("range_black_relative_ev", Value::Float(-6.0)),
        ("range_white_relative_ev", Value::Float(4.0)),
    ],
    &[("base_primaries", Value::Choice(5))],
];

/// The grey whose exposure encodes to the centre of bin `bin` between `black` and `white`,
/// half a bin from either edge, where no GPU's `log2` rounds it into the next.
fn grey([black, white]: [f32; 2], bin: usize) -> f32 {
    let encoded = (bin as f32 + 0.5) / HISTOGRAM_BINS as f32;
    0.18 * (black + encoded * (white - black)).exp2()
}

/// Greys of known exposures counted into the bins their curve input falls in, each
/// channel of a pixel once: a table of bins over the range, cycling over the image, and at
/// the ends black, a negative grey and greys a stop past the black and white points, which
/// the ends hold. The counts add up to three a pixel.
#[test]
fn input_histogram_counts_each_grey_in_its_bin() {
    let gpu = gpu();
    let [width, height] = SIZE.map(|side| side as usize);
    for set in MODES {
        let [black, white] = range(set);
        let mut levels: Vec<(f32, usize)> = [1, 2, 37, 100, 128, 200, 254]
            .into_iter()
            .map(|bin| (grey([black, white], bin), bin))
            .collect();
        levels.extend([
            (0.0, 0),
            (-0.1, 0),
            (0.18 * (black - 1.0).exp2(), 0),
            (0.18 * (white + 1.0).exp2(), HISTOGRAM_BINS - 1),
        ]);
        let mut expected = vec![0u32; HISTOGRAM_BINS];
        let pixels: Vec<[f32; 3]> = (0..width * height)
            .map(|i| {
                let (level, bin) = levels[i % levels.len()];
                expected[bin] += 3;
                [level; 3]
            })
            .collect();
        let mut pipeline = rendered(&gpu, &[agx(set)], &pixels, SIZE);
        pipeline.ask_readouts(&gpu, &[Asked::whole("agx", INPUT_HISTOGRAM)]);
        pipeline.render(&gpu).expect("it renders");
        let [(readout, words)] = &counts(&gpu, &mut pipeline)[..] else {
            panic!("one readout counted");
        };
        assert_eq!(*readout, INPUT_HISTOGRAM);
        assert_eq!(*words, expected, "{set:?}");
        let Some(ReadoutValue::Histogram(histogram)) = Agx.readout(INPUT_HISTOGRAM, words) else {
            panic!("a histogram");
        };
        assert_eq!(histogram.pixels, (width * height) as u64);
    }
}

/// Its key moves with what it reads, the range, and not with the look or the curve's
/// shape, which the strip redraws without a count.
#[test]
fn input_histogram_s_key_moves_with_the_range_alone() {
    let gpu = gpu();
    let [width, height] = SIZE;
    let key = |set: Set| {
        let pipe = Pipe::Viewport { width, height };
        let image = ImageContext::full(width, height);
        let input = ImageDesc::rgba(width, height);
        let plan = plan(&[agx(set)], &image, input, pipe, &Limits::of(&gpu)).expect("a plan");
        let op = (plan.operations.iter())
            .find(|op| op.id == "agx")
            .expect("planned");
        let [readout] = &op.readouts[..] else {
            panic!("{:?}", op.readouts);
        };
        readout.key
    };
    let at_defaults = key(&[]);
    let unread: [Set; 2] = [
        &[
            ("look_slope", Value::Float(1.5)),
            ("look_saturation", Value::Float(1.3)),
        ],
        &[
            ("curve_contrast_around_pivot", Value::Float(2.0)),
            ("curve_shoulder_power", Value::Float(2.0)),
        ],
    ];
    for set in unread {
        assert_eq!(key(set), at_defaults, "{set:?}");
    }
    assert_ne!(
        key(&[("range_white_relative_ev", Value::Float(8.0))]),
        at_defaults
    );
}

/// What counting it costs a render at 2400 × 1600, AgX alone, White point moving its key
/// at every render: the median wall clock from the render to the GPU done, of 200 renders
/// after 10 to warm up, asked and not, three times each in turn. A measurement, run on its
/// own: `cargo test --release -p apertrust-engine input_histogram_s_cost -- --ignored
/// --nocapture`.
#[test]
#[ignore = "a measurement, run on its own in release"]
fn input_histogram_s_cost_at_2400_by_1600() {
    let gpu = gpu();
    let size = [2400, 1600];
    let [width, height] = size.map(|side| side as usize);
    let pixels: Vec<[f32; 3]> = (0..width * height)
        .map(|i| {
            let u = (i % width) as f32 / width as f32;
            let level = 0.002 + 2.0 * u * u;
            [level, 0.8 * level, 0.6 * level]
        })
        .collect();
    let whites: [Set; 2] = [
        &[("range_white_relative_ev", Value::Float(6.5))],
        &[("range_white_relative_ev", Value::Float(7.0))],
    ];
    let ask = [Asked::whole("agx", INPUT_HISTOGRAM)];
    for asked in [false, true].repeat(3) {
        let mut pipeline = rendered(&gpu, &[agx(&[])], &pixels, size);
        let mut times = Vec::new();
        for turn in 0..210 {
            let pipe = Pipe::Viewport {
                width: size[0],
                height: size[1],
            };
            let image = ImageContext::full(size[0], size[1]);
            let input = ImageDesc::rgba(size[0], size[1]);
            let instances = [agx(whites[turn % 2])];
            let plan = plan(&instances, &image, input, pipe, &Limits::of(&gpu)).expect("a plan");
            pipeline = pollster::block_on(pipeline.update(&gpu, plan)).expect("it updates");
            pipeline.ask_readouts(&gpu, if asked { &ask } else { &[] });
            let start = Instant::now();
            pipeline.render(&gpu).expect("it renders");
            gpu.wait().expect("it finishes");
            if turn >= 10 {
                times.push(start.elapsed().as_secs_f64() * 1e3);
            }
            counts(&gpu, &mut pipeline);
        }
        times.sort_by(f64::total_cmp);
        let (median, min) = (times[times.len() / 2], times[0]);
        let adapter = gpu.adapter.get_info().name;
        println!("{adapter}, asked {asked}: median {median:.2} ms, min {min:.2}");
    }
}
