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
//! product, where `fma(a, b, −p)` gives 0 on RADV; `product_less`, a · b − c correctly
//! rounded where a · b nearly cancels c and within 2 units in the last place elsewhere, the
//! worst measured in strict f32 1.9998.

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

/// The test kernel's entry point at each argument, on the GPU.
fn run(gpu: &GpuContext, entry_point: &str, arguments: &[[f32; 4]]) -> Vec<[f32; 4]> {
    let kernel = pollster::block_on(ImageKernel::with_entry_point(
        gpu,
        "exact_product_test",
        WGSL,
        entry_point,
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
    let results = run(&gpu(), "main", &arguments);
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

/// The size of a unit in the last place of the f32s around `exact`, the subnormals'
/// below the least normal.
fn ulp(exact: f64) -> f64 {
    let exponent = exact.abs().log2().floor().max(-126.0);
    (exponent - 23.0).exp2()
}

/// `product_less(a, b, c)` is a · b − c correctly rounded where c lies within 2⁻¹⁴ of
/// a · b, as the centre does a pixel's position times lensfun's scale near it, and within
/// 2.5 units in the last place where c lies further, for factors of magnitude 2⁻²⁰ to
/// 2²⁰ and pixel positions times a normalising scale; so is `product_less(d, b, c)` in
/// the same invocation, for d a few units from a. f64 holds a · b exactly, and a · b − c
/// exactly where c lies within a factor of 2 of it.
#[test]
fn the_product_less_is_correctly_rounded_near_cancelling() {
    let mut random = Random(0x175_0002);
    let mut arguments: Vec<[f32; 4]> = (0..1 << 20)
        .map(|_| {
            [
                random.magnitude(-20.0, 20.0),
                random.magnitude(-20.0, 20.0),
                0.0,
                0.0,
            ]
        })
        .collect();
    arguments.extend((0..1 << 18).map(|_| {
        let pixel = random.within(0.0, 12000.0).floor() as f32;
        [pixel, random.within(1e-4, 2e-3) as f32, 0.0, 0.0]
    }));
    for argument in &mut arguments {
        let product = f64::from(argument[0]) * f64::from(argument[1]);
        let apart = if random.next() < 0.5 {
            random.within(-12.0, -3.0)
        } else {
            random.within(-3.0, 0.5)
        };
        let sign = if random.next() < 0.5 { -1.0 } else { 1.0 };
        argument[2] = (product * (1.0 + sign * 10f64.powf(apart))) as f32;
        let units = (random.next() * 64.0) as u32 + 1;
        argument[3] = f32::from_bits(argument[0].to_bits() + units);
    }
    let results = run(&gpu(), "less", &arguments);
    let (mut near, mut wrong, mut first) = (0usize, 0usize, None);
    let (mut worst, mut at) = (0f64, String::new());
    for (&[a, b, c, d], result) in arguments.iter().zip(&results) {
        for (a, got) in [(a, result[0]), (d, result[1])] {
            let product = f64::from(a) * f64::from(b);
            let exact = product - f64::from(c);
            let what = || format!("{a:e} · {b:e} − {c:e}: {got:e} against {exact:e}");
            if exact.abs() <= product.abs() * (-14f64).exp2() {
                near += 1;
                if got != exact as f32 {
                    wrong += 1;
                    first.get_or_insert_with(what);
                }
            } else {
                let units = (f64::from(got) - exact).abs() / ulp(exact);
                if units > worst || units.is_nan() {
                    worst = units;
                    at = what();
                }
            }
        }
    }
    println!("{near} near cancelling; elsewhere at most {worst:.3} units, {at}");
    assert_eq!(
        wrong, 0,
        "{wrong} of {near} near cancelling not correctly rounded, first {first:?}"
    );
    assert!(worst <= 2.5, "{worst} units, more than 2.5: {at}");
}
