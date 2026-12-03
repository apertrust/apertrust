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

//! The warp interpolators' Slang module (`slang/interpolation.slang`) on a GPU adapter,
//! hardware or software, against its Rust restatement (`apertrust_color::interpolation`),
//! through the test kernel `tests/slang/interpolation_test.slang`: 10,000 positions of a
//! seeded noise image for each interpolator, its edges, the band between −1 and 0 and
//! the outside included; and the module's forward derivative in the position against
//! the reference's finite differences.

use apertrust_color::interpolation::{Interpolator, Pixel4c, pixel4c};
use apertrust_engine::compute::{GpuImage, ImageKernel};
use apertrust_engine::gpu::{GpuContext, GpuOptions};
use apertrust_plugin::PassHeader;

const WGSL: &str = include_str!("generated/interpolation_test.wgsl");

/// The noise image's size, width then height.
const SIZE: [usize; 2] = [61, 37];

/// The positions, a square of invocations.
const SIDE: u32 = 100;

/// A seeded xorshift, so every run samples the same positions.
struct Random(u32);

impl Random {
    /// A number in [0, 1).
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    fn within(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.next()
    }
}

fn noise(random: &mut Random) -> Vec<[f32; 4]> {
    (0..SIZE[0] * SIZE[1])
        .map(|_| [(); 4].map(|()| random.next()))
        .collect()
}

/// `SIDE²` positions: a tenth at whole pixels, a tenth with x between −1 and 0 and a
/// tenth with y there, a tenth along the right and bottom edges, and the rest anywhere
/// from 1.5 pixels before the image to half a pixel past it.
fn positions(random: &mut Random) -> Vec<[f32; 2]> {
    let [width, height] = SIZE.map(|side| side as f32);
    (0..SIDE * SIDE)
        .map(|k| match k % 10 {
            0 => [
                (random.next() * width).floor(),
                (random.next() * height).floor(),
            ],
            1 => [random.within(-1.0, 0.0), random.within(0.0, height)],
            2 => [random.within(0.0, width), random.within(-1.0, 0.0)],
            3 => [
                random.within(width - 2.0, width + 0.5),
                random.within(height - 2.0, height + 0.5),
            ],
            _ => [
                random.within(-1.5, width + 0.5),
                random.within(-1.5, height + 0.5),
            ],
        })
        .collect()
}

/// The test kernel's parameters: the interpolator, the input's size, and the direction
/// `slope` differentiates along.
fn params(itor: Interpolator, direction: [f32; 2]) -> Vec<u8> {
    let words = [
        itor as u32,
        SIZE[0] as u32,
        SIZE[1] as u32,
        0,
        direction[0].to_bits(),
        direction[1].to_bits(),
        0,
        0,
    ];
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// The entry point's result at each position on the GPU.
fn run(
    gpu: &GpuContext,
    entry_point: &str,
    itor: Interpolator,
    direction: [f32; 2],
    input: &[[f32; 4]],
    positions: &[[f32; 2]],
) -> Vec<[f32; 4]> {
    let kernel = pollster::block_on(ImageKernel::with_entry_point(
        gpu,
        "interpolation_test",
        WGSL,
        entry_point,
    ))
    .unwrap();
    let input = GpuImage::upload(gpu, SIZE[0] as u32, SIZE[1] as u32, input).unwrap();
    let output = GpuImage::new(gpu, SIDE, SIDE);
    let table: Vec<u8> = positions
        .iter()
        .flatten()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    kernel.dispatch_with(
        gpu,
        &PassHeader::whole(SIDE, SIDE),
        &input,
        &output,
        &params(itor, direction),
        &[&table],
        None,
    );
    output.download(gpu).unwrap()
}

/// Every sample is the reference's but for the last bits a GPU compiler leaves where it
/// fuses a multiply and an add or reorders the taps' polynomials, which WGSL lets it do
/// and Metal does: on an image in [0, 1], bicubic's taps, whose terms reach 8 and cancel
/// to a few hundredths, differ by up to about 1.3e-6 on the M4, 40 ulps of a sample near
/// 0.3, so the bound is the resample's (`crates/engine/tests/resample.rs`). Outside the
/// image both give 0, and at a pixel bilinear and bicubic give the pixel, exactly.
#[test]
fn the_module_samples_as_its_reference() {
    let gpu = pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software");
    let mut random = Random(0x5eed_1e55);
    let input = noise(&mut random);
    let flat: Vec<f32> = input.iter().flatten().copied().collect();
    let positions = positions(&mut random);
    for itor in Interpolator::ALL {
        let samples = run(&gpu, "main", itor, [0.0; 2], &input, &positions);
        for (at, gpu) in positions.iter().zip(&samples) {
            let cpu = pixel4c(itor, &flat, *at, SIZE);
            for (g, c) in gpu.iter().zip(cpu) {
                assert!(
                    (g - c).abs() < 2e-6,
                    "{itor:?} at {at:?}: {gpu:?} on the GPU, {cpu:?} on the CPU"
                );
            }
            if Pixel4c::new(itor, *at, SIZE).outside {
                assert_eq!(*gpu, [0.0; 4], "{itor:?} at {at:?}");
            }
            // At a pixel, bilinear and bicubic give it, exactly.
            let whole = at[0].fract() == 0.0 && at[1].fract() == 0.0;
            if whole && matches!(itor, Interpolator::Bilinear | Interpolator::Bicubic) {
                let pixel = input[at[1] as usize * SIZE[0] + at[0] as usize];
                assert_eq!(*gpu, pixel, "{itor:?} at {at:?}");
                assert_eq!(cpu, pixel, "{itor:?} at {at:?}");
            }
        }
    }
}

/// The forward derivative along x and along y at positions inside the image, away from
/// whole pixels, where every interpolator's taps are smooth, against the reference's
/// central differences.
#[test]
fn the_module_differentiates_in_the_position() {
    let gpu = pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software");
    let mut random = Random(0xd1ff_0001);
    let input = noise(&mut random);
    let flat: Vec<f32> = input.iter().flatten().copied().collect();
    let positions: Vec<[f32; 2]> = (0..SIDE * SIDE)
        .map(|_| {
            [SIZE[0], SIZE[1]]
                .map(|side| random.within(4.0, side as f32 - 5.0).floor() + random.within(0.1, 0.9))
        })
        .collect();
    let h = 1e-3;
    for itor in Interpolator::ALL {
        for direction in [[1.0, 0.0], [0.0, 1.0]] {
            let slopes = run(&gpu, "slope", itor, direction, &input, &positions);
            for (at, slope) in positions.iter().zip(&slopes) {
                let step = |sign: f32| {
                    let at = [0, 1].map(|axis| at[axis] + sign * h * direction[axis]);
                    pixel4c(itor, &flat, at, SIZE)
                };
                let (ahead, behind) = (step(1.0), step(-1.0));
                for c in 0..4 {
                    let difference = (ahead[c] - behind[c]) / (2.0 * h);
                    assert!(
                        (slope[c] - difference).abs() < 2e-3 + 1e-2 * difference.abs(),
                        "{itor:?} at {at:?} along {direction:?}: {slope:?} against {difference}"
                    );
                }
            }
        }
    }
}
