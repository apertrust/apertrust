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

//! The trigonometry's Slang module (`slang/trig.slang`) on a GPU adapter, hardware or
//! software, against f64's functions of the same f32 arguments, through the test kernel
//! `tests/slang/trig_test.slang`, over a dense sweep of each function's domain, the f32s
//! nearest every multiple of π/2 that sin, cos and tan take included. sin and cos are
//! held to 3 units of 2⁻²⁴ · max(|f(x)|, |x · f′(x)|), what rounding the result or the
//! argument to f32 changes them by, and tan's backward error to 4 units of 2⁻²⁴ · |x|,
//! for |x| ≤ 4096; atan to 3 units in the last place, asin and atan2 to 4. These measures
//! hold where a compiler fuses multiply-adds or not, and where it reassociates or folds
//! the reduction's two parts into one, as Mesa does on lavapipe; a relative bound near
//! sin's, cos's and tan's zeros would not. Past 4096 sin and cos stay within [−1, 1] and
//! tan finite. The module uses only operations WGSL holds to within a few units; the
//! bounds are measured, not WGSL's guarantee, since a division may err by 2.5 units
//! there.
//! Each bound is at least half a unit above the worst of the measurements: the module's
//! arithmetic restated in Rust's strict f32, fused or not, and with the reduction folded
//! into one part, the inverse functions' constants' two parts folded into one and cos's
//! compensation reassociated away (sin 2.4, cos 2.1, tan 2.8, atan 2.5, asin 2.3, atan2
//! 2.9), and the M4, whose Metal compiles with fast maths (sin 1.9, cos 1.7, tan 3.2,
//! atan 2.5, asin 3.3, atan2 3.1).

use std::f64::consts::{FRAC_PI_2, PI};

use apertrust_engine::compute::{GpuImage, ImageKernel};
use apertrust_engine::gpu::{GpuContext, GpuOptions};

const WGSL: &str = include_str!("generated/trig_test.wgsl");

/// The invocations of one dispatch, a row of 1024 each, 16 MiB of arguments.
const WIDTH: usize = 1024;
const CHUNK: usize = WIDTH * 1024;

/// The domain of sin, cos and tan, `|x| ≤ DOMAIN` (`trig.slang`).
const DOMAIN: f32 = 4096.0;

/// The size of a unit in the last place of the f32s around `exact`, the subnormals'
/// below the least normal.
fn ulp(exact: f64) -> f64 {
    let exponent = exact.abs().log2().floor().max(-126.0);
    (exponent - 23.0).exp2()
}

/// How many units in the last place `got` lies from `exact`.
fn ulps(got: f32, exact: f64) -> f64 {
    if exact == 0.0 {
        return if got == 0.0 { 0.0 } else { f64::INFINITY };
    }
    (f64::from(got) - exact).abs() / ulp(exact)
}

/// How many units of 2⁻²⁴ · max(|f(x)|, |x · f′(x)|) `got` lies from `exact`, f(x), with
/// `x_slope` x · f′(x): the most that rounding the result or the argument to f32 changes
/// f by.
fn scaled(got: f32, exact: f64, x_slope: f64) -> f64 {
    let scale = exact.abs().max(x_slope.abs()) * (-24f64).exp2();
    if scale == 0.0 {
        return if got == 0.0 { 0.0 } else { f64::INFINITY };
    }
    (f64::from(got) - exact).abs() / scale
}

/// tan's backward error: how far `x` lies from the nearest argument whose tangent is
/// `got`, in units of 2⁻²⁴ · |x|.
fn backward(got: f32, x: f64) -> f64 {
    if x == 0.0 {
        return if got == 0.0 { 0.0 } else { f64::INFINITY };
    }
    let principal = f64::from(got).atan();
    let nearest = principal + PI * ((x - principal) / PI).round();
    (nearest - x).abs() / (x.abs() * (-24f64).exp2())
}

/// A seeded xorshift, so every run sweeps the same arguments.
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
}

/// The f32s from `n` units below `x` to `n` above, `x`'s sign kept.
fn around(x: f32, n: i32) -> impl Iterator<Item = f32> {
    let bits = x.to_bits() as i32;
    (-n..=n).map(move |k| f32::from_bits((bits + k) as u32))
}

/// `count` magnitudes spread evenly in the logarithm from 2^`low` to 2^`high`, each with
/// both signs.
fn magnitudes(count: usize, low: f64, high: f64) -> Vec<f32> {
    (0..count)
        .flat_map(|k| {
            let v = (low + (high - low) * k as f64 / (count - 1) as f64).exp2() as f32;
            [v, -v]
        })
        .collect()
}

/// sin, cos and tan's arguments: a dense sweep of [−4096, 4096] and of [−π, π], small
/// magnitudes, and the f32s nearest each multiple of π/2 in it, 32 units either side.
fn circular_arguments() -> Vec<f32> {
    let mut random = Random(0x7219_0001);
    let domain = f64::from(DOMAIN);
    let mut xs: Vec<f32> = (0..1 << 20)
        .map(|_| random.within(-domain, domain) as f32)
        .collect();
    xs.extend((0..1 << 18).map(|_| random.within(-PI, PI) as f32));
    xs.extend(magnitudes(1 << 15, -60.0, 2.0));
    let last = (domain / FRAC_PI_2) as i32;
    for k in (-last..=last).filter(|&k| k != 0) {
        let pole = (f64::from(k) * FRAC_PI_2) as f32;
        xs.extend(around(pole, 32).filter(|x| x.abs() <= DOMAIN));
    }
    xs
}

/// Past sin, cos and tan's domain: magnitudes from 4096 to f32's largest, and the f32s
/// nearest multiples of π/2 there.
fn large_arguments() -> Vec<f32> {
    let mut xs = magnitudes(1 << 16, 12.0, 127.99);
    xs.extend([f32::MAX, -f32::MAX]);
    for k in [2609.0f64, 1e4, 1e6, 1e9, 1e15, 1e30] {
        xs.extend(around((k.round() * FRAC_PI_2) as f32, 32));
    }
    xs
}

/// asin's arguments: a dense sweep of [−1, 1], the f32s next to ±1 and ±1/2, and small
/// magnitudes.
fn asin_arguments() -> Vec<f32> {
    let mut random = Random(0x7219_0002);
    let mut xs: Vec<f32> = (0..1 << 20)
        .map(|_| random.within(-1.0, 1.0) as f32)
        .collect();
    for edge in [1.0f32, -1.0] {
        xs.extend(around(edge, 1 << 14).filter(|x| x.abs() <= 1.0));
    }
    for half in [0.5f32, -0.5] {
        xs.extend(around(half, 1 << 12));
    }
    xs.extend(magnitudes(1 << 15, -60.0, -1.0));
    xs
}

/// atan's arguments: a dense sweep of [−8, 8], the f32s around ±tan(π/8) and ±1, and
/// magnitudes from 2⁻⁶⁰ to 2⁶⁰.
fn atan_arguments() -> Vec<f32> {
    let mut random = Random(0x7219_0003);
    let mut xs: Vec<f32> = (0..1 << 20)
        .map(|_| random.within(-8.0, 8.0) as f32)
        .collect();
    for edge in [0.414_213_57f32, -0.414_213_57, 1.0, -1.0] {
        xs.extend(around(edge, 1 << 12));
    }
    xs.extend(magnitudes(1 << 16, -60.0, 60.0));
    xs
}

/// atan2's arguments: points at random angles and radii from 2⁻⁴⁰ to 2⁴⁰, on the axes
/// with either zero, and on the diagonals.
fn atan2_arguments() -> Vec<[f32; 2]> {
    let mut random = Random(0x7219_0004);
    let mut points: Vec<[f32; 2]> = (0..1 << 20)
        .map(|_| {
            let angle = random.within(-PI, PI);
            let radius = random.within(-40.0, 40.0).exp2();
            [(radius * angle.cos()) as f32, (radius * angle.sin()) as f32]
        })
        .collect();
    for m in magnitudes(64, -40.0, 40.0) {
        for zero in [0.0f32, -0.0] {
            points.extend([[m, zero], [zero, m]]);
        }
        points.extend([[m, m], [m, -m]]);
    }
    points
}

/// The test kernel's entry point at each argument pair, on the GPU.
fn run(gpu: &GpuContext, entry_point: &str, arguments: &[[f32; 2]]) -> Vec<[f32; 4]> {
    let kernel = pollster::block_on(ImageKernel::with_entry_point(
        gpu,
        "trig_test",
        WGSL,
        entry_point,
    ))
    .unwrap();
    let mut results = Vec::with_capacity(arguments.len());
    for chunk in arguments.chunks(CHUNK) {
        let height = chunk.len().div_ceil(WIDTH);
        let mut pixels: Vec<[f32; 4]> = chunk.iter().map(|&[x, y]| [x, y, 0.0, 0.0]).collect();
        pixels.resize(WIDTH * height, [0.0; 4]);
        let input = GpuImage::upload(gpu, WIDTH as u32, height as u32, &pixels).unwrap();
        let output = GpuImage::new(gpu, WIDTH as u32, height as u32);
        kernel.dispatch(gpu, &input, &output, &[], &[]);
        let output = output.download(gpu).unwrap();
        results.extend_from_slice(&output[..chunk.len()]);
    }
    results
}

/// The largest error of one function over its arguments, in its measure's units, with
/// where.
struct Worst {
    name: &'static str,
    bound: f64,
    units: f64,
    at: String,
}

impl Worst {
    fn new(name: &'static str, bound: f64) -> Self {
        Self {
            name,
            bound,
            units: 0.0,
            at: String::new(),
        }
    }

    fn add(&mut self, units: f64, got: f32, exact: f64, at: impl FnOnce() -> String) {
        if units > self.units || units.is_nan() {
            self.units = units;
            self.at = format!("{} at {}: {got:e} against {exact:e}", self.name, at());
        }
    }

    fn check(&self) {
        println!(
            "{}: at most {:.3} units, {}",
            self.name, self.units, self.at
        );
        assert!(
            self.units <= self.bound,
            "{} units, more than {}'s {}: {}",
            self.units,
            self.name,
            self.bound,
            self.at
        );
    }
}

fn gpu() -> GpuContext {
    pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software")
}

/// sin and cos within 3 units of 2⁻²⁴ · max(|f(x)|, |x · f′(x)|) and tan within 4 of
/// 2⁻²⁴ · |x| backward over [−4096, 4096], the f32s nearest every multiple of π/2
/// included, where the result is near 0 or tan near a pole, tan finite there; and atan
/// within 3 units in the last place over every magnitude from 2⁻⁶⁰ to 2⁶⁰.
#[test]
fn sin_cos_tan_and_atan_are_within_their_bounds() {
    let gpu = gpu();
    let xs = circular_arguments();
    let arguments: Vec<[f32; 2]> = xs.iter().map(|&x| [x, 0.0]).collect();
    let results = run(&gpu, "main", &arguments);
    let mut sin = Worst::new("sin", 3.0);
    let mut cos = Worst::new("cos", 3.0);
    let mut tan = Worst::new("tan", 4.0);
    for (&x, result) in xs.iter().zip(&results) {
        let x64 = f64::from(x);
        let [s, c, t] = [x64.sin(), x64.cos(), x64.tan()];
        let at = || format!("{x:e}");
        sin.add(scaled(result[0], s, x64 * c), result[0], s, at);
        cos.add(scaled(result[1], c, x64 * s), result[1], c, at);
        tan.add(backward(result[2], x64), result[2], t, at);
        assert!(result[2].is_finite(), "tan({x:e}) is {:e}", result[2]);
    }
    let xs = atan_arguments();
    let arguments: Vec<[f32; 2]> = xs.iter().map(|&x| [x, 0.0]).collect();
    let results = run(&gpu, "main", &arguments);
    let mut atan = Worst::new("atan", 3.0);
    for (&x, result) in xs.iter().zip(&results) {
        let exact = f64::from(x).atan();
        atan.add(ulps(result[3], exact), result[3], exact, || {
            format!("{x:e}")
        });
    }
    for worst in [&sin, &cos, &tan, &atan] {
        worst.check();
    }
}

/// Past their domain, up to f32's largest, sin and cos within [−1, 1] and tan finite.
#[test]
fn sin_cos_and_tan_stay_bounded_past_their_domain() {
    let gpu = gpu();
    let xs = large_arguments();
    let arguments: Vec<[f32; 2]> = xs.iter().map(|&x| [x, 0.0]).collect();
    let results = run(&gpu, "main", &arguments);
    for (&x, result) in xs.iter().zip(&results) {
        assert!(
            result[0].abs() <= 1.0 && result[1].abs() <= 1.0 && result[2].is_finite(),
            "sin, cos and tan of {x:e}: {:e}, {:e}, {:e}",
            result[0],
            result[1],
            result[2]
        );
    }
}

/// asin within 4 units in the last place over [−1, 1], ±1 and ±1/2 included; atan2
/// within 4 at every angle and over radii from 2⁻⁴⁰ to 2⁴⁰, with libm's signs on the
/// axes; and sincos the same as sin and cos.
#[test]
fn asin_and_atan2_are_within_their_bounds() {
    let gpu = gpu();
    let xs = asin_arguments();
    let arguments: Vec<[f32; 2]> = xs.iter().map(|&x| [x, 0.0]).collect();
    let results = run(&gpu, "inverse", &arguments);
    let mut asin = Worst::new("asin", 4.0);
    for (&x, result) in xs.iter().zip(&results) {
        let exact = f64::from(x).asin();
        asin.add(ulps(result[0], exact), result[0], exact, || {
            format!("{x:e}")
        });
        assert_eq!(
            result[0].is_sign_negative(),
            x.is_sign_negative(),
            "asin({x:e})"
        );
    }
    let points = atan2_arguments();
    let results = run(&gpu, "inverse", &points);
    let mut atan2 = Worst::new("atan2", 4.0);
    for (&[x, y], result) in points.iter().zip(&results) {
        let exact = f64::from(y).atan2(f64::from(x));
        atan2.add(ulps(result[1], exact), result[1], exact, || {
            format!("({y:e}, {x:e})")
        });
        assert_eq!(
            result[1].is_sign_negative(),
            exact.is_sign_negative(),
            "atan2({y:e}, {x:e})"
        );
    }
    let xs = circular_arguments();
    let arguments: Vec<[f32; 2]> = xs.iter().map(|&x| [x, 0.0]).collect();
    let pairs = run(&gpu, "inverse", &arguments);
    let singles = run(&gpu, "main", &arguments);
    for ((&x, pair), single) in xs.iter().zip(&pairs).zip(&singles) {
        assert_eq!([pair[2], pair[3]], [single[0], single[1]], "sincos({x:e})");
    }
    asin.check();
    atan2.check();
}
