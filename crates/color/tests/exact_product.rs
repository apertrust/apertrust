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

//! The masked split's Slang module (`slang/exact_product.slang`) on a GPU adapter,
//! hardware or software, against exact arithmetic, through the test kernel
//! `tests/slang/exact_product_test.slang`: whether each driver keeps what the module
//! relies on (decision 175). `product_error` must give a · b − p exactly for p the f32
//! product, where `fma(a, b, −p)` gives 0 on RADV.

use apertrust_engine::compute::{GpuImage, ImageKernel};
use apertrust_engine::gpu::{GpuContext, GpuOptions};

const WGSL: &str = include_str!("generated/exact_product_test.wgsl");

/// The invocations of one dispatch, a row of 1024 each, 16 MiB of arguments.
const WIDTH: usize = 1024;
const CHUNK: usize = WIDTH * 1024;

/// A seeded xorshift, so every run takes the same arguments.
struct Random(u64);

impl Random {
    /// A number in [0, 1).
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn within(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }

    /// A number of magnitude 2^`low` to 2^`high`, spread in the logarithm, of either
    /// sign.
    fn magnitude(&mut self, low: f64, high: f64) -> f32 {
        let sign = if self.next() < 0.5 { -1.0 } else { 1.0 };
        (sign * self.within(low, high).exp2()) as f32
    }
}

/// The test kernel at each argument, on the GPU.
fn run(gpu: &GpuContext, arguments: &[[f32; 4]]) -> Vec<[f32; 4]> {
    let kernel = pollster::block_on(ImageKernel::with_entry_point(
        gpu,
        "exact_product_test",
        WGSL,
        "main",
    ))
    .unwrap();
    let mut results = Vec::with_capacity(arguments.len());
    for chunk in arguments.chunks(CHUNK) {
        let height = chunk.len().div_ceil(WIDTH);
        let mut pixels = chunk.to_vec();
        pixels.resize(WIDTH * height, [0.0; 4]);
        let input = GpuImage::upload(gpu, WIDTH as u32, height as u32, &pixels).unwrap();
        let output = GpuImage::new(gpu, WIDTH as u32, height as u32);
        kernel.dispatch(gpu, &input, &output, &[], &[]);
        let output = output.download(gpu).unwrap();
        results.extend_from_slice(&output[..chunk.len()]);
    }
    results
}

fn gpu() -> GpuContext {
    pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software")
}

/// `product_error(a, b, a · b)` is a · b − p exactly, for factors of magnitude 2⁻³⁰ to
/// 2³⁰ and pixel positions times a normalising scale: f64 holds a · b exactly and the
/// difference from p, which lies within one of p's units, exactly too.
#[test]
fn the_product_error_is_exact() {
    let mut random = Random(0x175_0001);
    let mut arguments: Vec<[f32; 4]> = (0..1 << 20)
        .map(|_| {
            [
                random.magnitude(-30.0, 30.0),
                random.magnitude(-30.0, 30.0),
                0.0,
                0.0,
            ]
        })
        .collect();
    arguments.extend((0..1 << 18).map(|_| {
        let pixel = random.within(0.0, 12000.0).floor() as f32;
        [pixel, random.within(1e-4, 2e-3) as f32, 0.0, 0.0]
    }));
    let results = run(&gpu(), &arguments);
    let mut wrong = 0usize;
    let mut first = None;
    for (&[a, b, ..], result) in arguments.iter().zip(&results) {
        let product = f64::from(a) * f64::from(b);
        let exact = product - f64::from(a * b);
        if f64::from(result[0]) != exact {
            wrong += 1;
            first.get_or_insert(format!("{a:e} · {b:e}: {:e} against {exact:e}", result[0]));
        }
    }
    assert_eq!(
        wrong, 0,
        "{wrong} product errors not exact, first {first:?}"
    );
}
