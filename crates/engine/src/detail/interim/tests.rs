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

use super::*;
use crate::compute::read_buffer;
use crate::testing::gpu;

/// The interim's resample on the CPU, as `slang/interim.slang` computes it: each detail
/// pixel's centre placed on the fitted grid, its edges held, then each channel from the
/// four fitted pixels round it, across then down.
fn resample(input: &[f32], from: [u32; 2], to: [u32; 2], channels: u32) -> Vec<f32> {
    let taps = |at: u32, size: u32, ratio: f32| {
        let place = ((at as f32 + 0.5) * ratio - 0.5).clamp(0.0, (size - 1) as f32);
        let before = (place.floor() as u32).min(size - 1);
        let after = (before + 1).min(size - 1);
        (before, after, place - before as f32)
    };
    let (across, down) = (ratio(from[0], to[0]), ratio(from[1], to[1]));
    let at = |x: u32, y: u32, c: u32| input[((y * from[0] + x) * channels + c) as usize];
    let mut output = Vec::with_capacity((to[0] * to[1] * channels) as usize);
    for y in 0..to[1] {
        let (top, bottom, wy) = taps(y, from[1], down);
        for x in 0..to[0] {
            let (left, right, wx) = taps(x, from[0], across);
            for c in 0..channels {
                let (a, b) = (at(left, top, c), at(right, top, c));
                let (d, e) = (at(left, bottom, c), at(right, bottom, c));
                let upper = a + (b - a) * wx;
                let lower = d + (e - d) * wx;
                output.push(upper + (lower - upper) * wy);
            }
        }
    }
    output
}

/// Values that differ in every word, between -1 and 3.
fn values(count: u32) -> Vec<f32> {
    (0..count)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 8) as f32 / (1 << 24) as f32 * 4.0 - 1.0)
        .collect()
}

/// A buffer the interim binds, holding `values`, which the test reads back.
fn buffer(gpu: &GpuContext, values: &[f32]) -> wgpu::Buffer {
    let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
    gpu.device
        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("interim test"),
            contents: &bytes,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        })
}

/// Runs `how` on the GPU from `input` and reads back its output, `words` long.
fn run(gpu: &GpuContext, how: How, input: &[f32], words: usize) -> Vec<f32> {
    let compiled = pollster::block_on(Compiled::new(gpu)).expect("the kernel compiles");
    let (from, to) = (buffer(gpu, input), buffer(gpu, &vec![0.0; words]));
    let passes = Passes {
        ids: Vec::new(),
        writes: vec![Write {
            from,
            to: to.clone(),
            how,
        }],
        compiled,
    };
    let mut flight = InFlight::default();
    passes.submit(gpu, &mut flight).expect("it submits");
    flight.drain(gpu).expect("it runs");
    let bytes = read_buffer(gpu, &to, (words * 4) as u64).expect("it reads back");
    let (words, _) = bytes.as_chunks::<4>();
    words.iter().map(|word| f32::from_le_bytes(*word)).collect()
}

#[test]
fn the_resample_is_the_cpu_s_bilinear_within_f32_rounding() {
    // Up, as from the fitted grid to 100%, and down, odd ratios and sides one pixel long,
    // with one, two and four channels; past 16 pixels, so more than one workgroup.
    let cases: [([u32; 2], [u32; 2], u32); 7] = [
        ([37, 23], [101, 67], 2),
        ([37, 23], [101, 67], 1),
        ([64, 48], [151, 113], 4),
        ([101, 67], [37, 23], 2),
        ([1, 9], [5, 33], 1),
        ([17, 1], [48, 3], 2),
        ([40, 30], [40, 30], 2),
    ];
    let gpu = gpu();
    for (from, to, channels) in cases {
        let input = values(from[0] * from[1] * channels);
        let words = (to[0] * to[1] * channels) as usize;
        let how = How::Resample { from, to, channels };
        let gpu_output = run(&gpu, how, &input, words);
        let cpu = resample(&input, from, to, channels);
        // A driver may fuse the multiplies and adds: a place on the fitted grid a couple of
        // its ulps off moves a weight by that much, times values 4 apart in each of the two
        // steps, and each step rounds a value below 4 too.
        let side = from[0].max(from[1]) as f32;
        let bound = f32::EPSILON * (16.0 * side + 32.0);
        let worst = (gpu_output.iter().zip(&cpu))
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(
            worst <= bound,
            "{from:?} to {to:?}, {channels}: {worst} past {bound}"
        );
        if from == to {
            assert_eq!(gpu_output, input, "the same grid is the same values");
        }
    }
}

#[test]
fn the_copy_copies_every_word_and_nothing_past_them() {
    let gpu = gpu();
    for words in [1, 255, 4096, 4097, 20_000] {
        let input = values(words);
        // One word more in the output, which the copy must leave.
        let mut output = run(&gpu, How::Copy { words }, &input, words as usize + 1);
        assert_eq!(output.pop(), Some(0.0), "{words}");
        assert_eq!(output, input, "{words}");
    }
}

#[test]
fn a_buffer_takes_an_interim_only_where_both_pipelines_declare_the_same_kind() {
    let grid = |width, height, channels| Interim::Resample {
        width,
        height,
        channels,
    };
    let resample = |from, to, channels| How::Resample { from, to, channels };
    let cases: [(Interim, Interim, u64, u64, Option<How>); 9] = [
        (
            grid(10, 8, 2),
            grid(40, 32, 2),
            640,
            10_240,
            Some(resample([10, 8], [40, 32], 2)),
        ),
        // Buffers larger than the grid, as a buffer rounded up to a word.
        (
            grid(10, 8, 1),
            grid(40, 32, 1),
            400,
            6000,
            Some(resample([10, 8], [40, 32], 1)),
        ),
        (grid(10, 8, 2), grid(40, 32, 1), 640, 10_240, None),
        (grid(10, 8, 2), grid(40, 32, 2), 639, 10_240, None),
        (grid(10, 8, 2), grid(40, 32, 2), 640, 10_239, None),
        (grid(0, 8, 2), grid(40, 32, 2), 640, 10_240, None),
        (
            Interim::Copy,
            Interim::Copy,
            64,
            64,
            Some(How::Copy { words: 16 }),
        ),
        (Interim::Copy, Interim::Copy, 64, 128, None),
        (Interim::None, Interim::None, 64, 64, None),
    ];
    for (fitted, detail, from, to, how) in cases {
        assert_eq!(
            How::of(fitted, detail, from, to),
            how,
            "{fitted:?} to {detail:?}"
        );
    }
    assert_eq!(How::of(Interim::Copy, grid(4, 4, 1), 64, 64), None);
    assert_eq!(How::of(grid(4, 4, 1), Interim::None, 64, 64), None);
}

#[test]
fn a_buffer_pairs_with_the_one_the_same_pass_binds_at_the_same_binding() {
    // The Colour Equalizer's corrections in buffer 3 at one scale and 9 at another, as its
    // layout differs where a grid blurs in place: `main` binds each at binding 11.
    let declared = |main: Vec<(u32, usize)>| Declared {
        interim: vec![Interim::None; 12],
        later: vec![("main", main)],
    };
    let detail = declared(vec![(10, 0), (11, 3), (12, 4)]);
    let fitted = declared(vec![(10, 0), (11, 9), (12, 4)]);
    let pairs: Vec<Option<usize>> = (0..12).map(|i| detail.paired(&fitted, i)).collect();
    let mut expected = vec![None; 12];
    (expected[0], expected[3], expected[4]) = (Some(0), Some(9), Some(4));
    assert_eq!(pairs, expected);
    // Other passes, or one buffer at two bindings there and one here, pair nothing.
    let other = Declared {
        later: vec![("apply", vec![(10, 0), (11, 9), (12, 4)])],
        ..fitted.clone()
    };
    assert_eq!(detail.paired(&other, 0), None);
    let split = Declared {
        later: vec![("main", vec![(10, 0), (11, 3)]), ("main", vec![(10, 5)])],
        ..detail.clone()
    };
    let joined = Declared {
        later: vec![("main", vec![(10, 0), (11, 3)]), ("main", vec![(10, 0)])],
        ..detail.clone()
    };
    assert_eq!(joined.paired(&split, 0), None);
    assert_eq!(joined.paired(&split, 3), Some(3));
}
