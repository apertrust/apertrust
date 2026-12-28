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

//! Sigmoid's `sigmoid_input_histogram` in a viewport pipeline (decision 19), on every
//! adapter, CI's software GPUs among them: greys of known exposures each in the bin of the
//! strip's axis they encode to, per channel, with RGB ratio and over sRGB's base primaries,
//! the ends holding what lies beyond −8 and +8 EV; and its key, which the curve leaves and
//! the primaries move.

use apertrust_color::sigmoid_curve::{MIDDLE_GREY, STRIP_EV};
use apertrust_operations::sigmoid::{HISTOGRAM_BINS, INPUT_HISTOGRAM, Sigmoid};
use apertrust_plugin::{ImageContext, ImageDesc, Operation, ReadoutValue, Value};

use super::{Asked, counts, rendered};
use crate::pipeline::{Instance, Limits, Pipe, plan};
use crate::testing::gpu;

/// The image: odd sides, three workgroups of the readout's 64 pixels across and two down.
const SIZE: [u32; 2] = [150, 97];

/// Parameters of `sigmoid` off their defaults, by darktable's names.
type Set = &'static [(&'static str, Value)];

/// Sigmoid with its defaults but `set`.
fn sigmoid(set: Set) -> Instance<'static> {
    let mut params = Sigmoid.schema().defaults();
    for &(name, ref value) in set {
        params.set(name, value.clone());
    }
    Instance {
        operation: &Sigmoid,
        params,
        number: 0,
        second_slot: false,
    }
}

/// The settings: the defaults, per channel; RGB ratio; sRGB's base primaries, whose matrix
/// into the base space is no identity but keeps grey.
const MODES: [Set; 3] = [
    &[],
    &[("color_processing", Value::Choice(1))],
    &[("base_primaries", Value::Choice(4))],
];

/// The grey whose exposure encodes to the centre of bin `bin` of the strip's axis, half a
/// bin from either edge, where no GPU's `log2` rounds it into the next.
fn grey(bin: usize) -> f32 {
    let [left, right] = STRIP_EV;
    let encoded = (bin as f32 + 0.5) / HISTOGRAM_BINS as f32;
    MIDDLE_GREY * (left + encoded * (right - left)).exp2()
}

/// Greys of known exposures counted into the bins their exposure falls in, three counts a
/// pixel: a table of bins over the axis, cycling over the image, and at the ends black, a
/// negative grey and greys a stop past each end, which the ends hold.
#[test]
fn sigmoid_input_histogram_counts_each_grey_in_its_bin() {
    let gpu = gpu();
    let [width, height] = SIZE.map(|side| side as usize);
    let [left, right] = STRIP_EV;
    let mut levels: Vec<(f32, usize)> = [1, 2, 37, 100, 142, 200, 254]
        .into_iter()
        .map(|bin| (grey(bin), bin))
        .collect();
    levels.extend([
        (0.0, 0),
        (-0.1, 0),
        (MIDDLE_GREY * (left - 1.0).exp2(), 0),
        (MIDDLE_GREY * (right + 1.0).exp2(), HISTOGRAM_BINS - 1),
    ]);
    for set in MODES {
        let mut expected = vec![0u32; HISTOGRAM_BINS];
        let pixels: Vec<[f32; 3]> = (0..width * height)
            .map(|i| {
                let (level, bin) = levels[i % levels.len()];
                expected[bin] += 3;
                [level; 3]
            })
            .collect();
        let mut pipeline = rendered(&gpu, &[sigmoid(set)], &pixels, SIZE);
        pipeline.ask_readouts(&gpu, &[Asked::whole("sigmoid", INPUT_HISTOGRAM)]);
        pipeline.render(&gpu).expect("it renders");
        let [(readout, words)] = &counts(&gpu, &mut pipeline)[..] else {
            panic!("one readout counted");
        };
        assert_eq!(*readout, INPUT_HISTOGRAM);
        assert_eq!(*words, expected, "{set:?}");
        let Some(ReadoutValue::Histogram(histogram)) = Sigmoid.readout(INPUT_HISTOGRAM, words)
        else {
            panic!("a histogram");
        };
        assert_eq!(histogram.pixels, (width * height) as u64);
    }
}

/// Its key moves with what it reads, the primaries before the curve, and not with the
/// curve, which the strip redraws without a count.
#[test]
fn sigmoid_input_histogram_s_key_moves_with_the_primaries_not_the_curve() {
    let gpu = gpu();
    let [width, height] = SIZE;
    let key = |set: Set| {
        let pipe = Pipe::Viewport { width, height };
        let image = ImageContext::full(width, height);
        let input = ImageDesc::rgba(width, height);
        let plan = plan(&[sigmoid(set)], &image, input, pipe, &Limits::of(&gpu)).expect("a plan");
        let op = (plan.operations.iter())
            .find(|op| op.id == "sigmoid")
            .expect("planned");
        let [readout] = &op.readouts[..] else {
            panic!("{:?}", op.readouts);
        };
        readout.key
    };
    let at_defaults = key(&[]);
    let unread: [Set; 2] = [
        &[
            ("middle_grey_contrast", Value::Float(2.2)),
            ("contrast_skewness", Value::Float(0.4)),
        ],
        &[
            ("display_white_target", Value::Float(92.0)),
            ("hue_preservation", Value::Float(0.0)),
        ],
    ];
    for set in unread {
        assert_eq!(key(set), at_defaults, "{set:?}");
    }
    assert_ne!(key(&[("red_inset", Value::Float(0.2))]), at_defaults);
}
