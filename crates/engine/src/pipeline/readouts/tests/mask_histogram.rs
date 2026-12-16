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

//! The tone equalizer's `mask_histogram` in a viewport pipeline (decision 19), on every
//! adapter, CI's software GPUs among them: each pixel's mask counted in darktable's bin of
//! its extended histogram, against the CPU's mask binned as darktable bins it, with each
//! ported filter, the ends holding what lies beyond -10 and +6 EV; and what counting it
//! costs a render.

use std::time::Instant;

use apertrust_operations::toneequal::{
    HISTOGRAM_BINS, MASK_HISTOGRAM, Settings, ToneEqual, filters,
};
use apertrust_plugin::{ImageContext, ImageDesc, Operation, ReadoutValue};

use super::{Asked, SIZE, counts, equalizer, modes, rendered};
use crate::pipeline::{Limits, Pipe, plan};
use crate::testing::gpu;

/// Exposures from 3 EV below the histogram's -10 EV to 2 EV past its +6 EV across, darker
/// down, with a bright disc, so the filters' masks differ from the per-pixel one and both
/// ends hold pixels beyond them.
fn scene() -> Vec<[f32; 3]> {
    let [width, height] = SIZE.map(|side| side as usize);
    (0..width * height)
        .map(|i| {
            let (u, v) = (
                (i % width) as f32 / width as f32,
                (i / width) as f32 / height as f32,
            );
            let mut ev = -13.0 + 21.0 * u - v;
            if (u - 0.35).powi(2) + (v - 0.5).powi(2) < 0.03 {
                ev += 6.0;
            }
            let level = ev.exp2();
            [level, 0.8 * level, 0.6 * level]
        })
        .collect()
}

/// Where darktable's `compute_log_histogram_and_stats` puts a mask of `mask`, in bins:
/// `((log2f(L) + 10) / 16) · 512`, its bin the integer part, clamped to the histogram.
fn position(mask: f32) -> f32 {
    (mask.log2() + 10.0) / 16.0 * HISTOGRAM_BINS as f32
}

/// The GPU's mask and the CPU's differ by f32 rounding, which EIGF's recursion carries
/// along its lines: 3e-5 EV at most, as `mask_at` reads it, 1e-4 EV with a margin, here in
/// bins of 1/32 EV.
const TOLERANCE: f32 = 1e-4 * HISTOGRAM_BINS as f32 / 16.0;

/// Each mode's 512 counts against the CPU's mask binned as darktable bins it: below each
/// edge between two bins, the GPU's counts hold at least the CPU's pixels further below it
/// than the tolerance and at most those below it by less, so only a pixel within the
/// tolerance of an edge may fall on either side; the ends hold the pixels beyond them, and
/// the counts add up to the image's pixels.
#[test]
fn mask_histogram_counts_each_pixel_s_mask_in_darktable_s_bin() {
    let gpu = gpu();
    let pixels = scene();
    let [width, height] = SIZE.map(|side| side as usize);
    for settings in modes() {
        let what = format!("{:?}", settings.details);
        let mask = filters::compute_luminance_mask(&pixels, width, height, SIZE, &settings);
        let mut pipeline = rendered(&gpu, &[equalizer(&settings)], &pixels, SIZE);
        pipeline.ask_readouts(&gpu, &[Asked::whole("toneequal", MASK_HISTOGRAM)]);
        pipeline.render(&gpu).expect("it renders");
        let [(readout, words)] = &counts(&gpu, &mut pipeline)[..] else {
            panic!("one readout counted");
        };
        assert_eq!(*readout, MASK_HISTOGRAM);
        assert_eq!(words.len(), HISTOGRAM_BINS, "{what}");
        let positions: Vec<f32> = mask.iter().copied().map(position).collect();
        let below = |edge: f32| positions.iter().filter(|&&at| at < edge).count();
        let mut counted = 0;
        for (edge, &count) in (1..HISTOGRAM_BINS).zip(words) {
            counted += count as usize;
            let edge = edge as f32;
            let [least, most] = [below(edge - TOLERANCE), below(edge + TOLERANCE)];
            assert!(
                (least..=most).contains(&counted),
                "{what}: {counted} below bin {edge}, the CPU's {least} to {most}"
            );
        }
        // Edges across the histogram checked, not a few.
        let filled = words.iter().filter(|&&count| count > 0).count();
        assert!(filled > 400, "{what}: {filled} bins counted");
        // Pixels beyond either end, held by the end bins.
        let ends = [below(0.0), positions.len() - below(HISTOGRAM_BINS as f32)];
        assert!(ends.iter().all(|&beyond| beyond > 0), "{what}: {ends:?}");
        assert!(
            words[0] as usize >= ends[0] && words[HISTOGRAM_BINS - 1] as usize >= ends[1],
            "{what}"
        );
        let Some(ReadoutValue::Histogram(histogram)) = ToneEqual.readout(MASK_HISTOGRAM, words)
        else {
            panic!("a histogram");
        };
        assert_eq!(histogram.pixels, (width * height) as u64, "{what}");
    }
}

/// What counting it costs a render at 2400 × 1600, a 61 MP raw's fitted frame in a
/// viewport of that size, the tone equalizer alone at darktable's defaults, EIGF, its
/// exposure boost moving its key at every render: the median wall clock from the render to
/// the GPU done, of 200 renders after 10 to warm up, asked and not, three times each in
/// turn. A measurement, run on its own: `cargo test --release -p apertrust-engine
/// mask_histogram_s_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, run on its own in release"]
fn mask_histogram_s_cost_at_2400_by_1600() {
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
    let boosts = [0.0, 0.5].map(|exposure_boost| Settings {
        exposure_boost,
        ..Settings::defaults()
    });
    let ask = [Asked::whole("toneequal", MASK_HISTOGRAM)];
    for asked in [false, true].repeat(3) {
        let mut pipeline = rendered(&gpu, &[equalizer(&boosts[0])], &pixels, size);
        let mut times = Vec::new();
        for turn in 0..210 {
            let pipe = Pipe::Viewport {
                width: size[0],
                height: size[1],
            };
            let image = ImageContext::full(size[0], size[1]);
            let input = ImageDesc::rgba(size[0], size[1]);
            let instances = [equalizer(&boosts[turn % 2])];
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
