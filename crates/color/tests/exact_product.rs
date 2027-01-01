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
//! rounded where c lies within 2⁻¹⁴ of a · b and within 2.5 units in the last place
//! elsewhere, the worst measured 2.0; `square_residual`, a² + b² − h², close enough that
//! one Newton step from h gives the hypot within a unit, nearly always correctly rounded;
//! and the shapes Lens correction's kernel uses them in, one at a time and together.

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

/// An f32 as an integer mantissa and a power of 2.
fn parts(v: f32) -> (i128, i32) {
    if v == 0.0 {
        return (0, 0);
    }
    let bits = v.to_bits();
    let exponent = ((bits >> 23) & 0xff) as i32;
    let fraction = i128::from(bits & 0x7f_ffff);
    let (mantissa, exponent) = if exponent == 0 {
        (fraction, -149)
    } else {
        (fraction | 0x80_0000, exponent - 150)
    };
    (if v < 0.0 { -mantissa } else { mantissa }, exponent)
}

/// Σ sign · v², exactly, as an integer times 2^`scale`: the factors' exponents must lie
/// within 39 of each other, the squares' within 78.
fn sum_of_squares(terms: &[(i128, f32)]) -> (i128, i32) {
    let squares: Vec<(i128, i32)> = terms
        .iter()
        .map(|&(sign, v)| {
            let (m, e) = parts(v);
            (sign * m * m, 2 * e)
        })
        .filter(|&(m, _)| m != 0)
        .collect();
    let scale = squares.iter().map(|&(_, e)| e).min().unwrap_or(0);
    let sum = squares.iter().map(|&(m, e)| m << (e - scale)).sum();
    (sum, scale)
}

fn to_f64((value, scale): (i128, i32)) -> f64 {
    value as f64 * f64::from(scale).exp2()
}

/// Whether `h` is √(a² + b²) correctly rounded: the squares of the midpoints to its
/// neighbours bracket a² + b².
fn correctly_rounded(h: f32, a: f32, b: f32) -> bool {
    let below = (f64::from(h) + f64::from(h.next_down())) / 2.0;
    let above = (f64::from(h) + f64::from(h.next_up())) / 2.0;
    // Each midpoint has 25 significant bits, so its f32 halves square exactly.
    let [low, high] = [below, above].map(|m| {
        let upper = m as f32;
        (upper, (m - f64::from(upper)) as f32)
    });
    let square = |(upper, lower): (f32, f32)| {
        let (m, e) = parts(upper);
        let (n, d) = parts(lower);
        let cross = (m * n, e + d);
        (m * m, 2 * e, cross, n * n, 2 * d)
    };
    let sum = sum_of_squares(&[(1, a), (1, b)]);
    [(low, true), (high, false)]
        .into_iter()
        .all(|(mid, is_below)| {
            let (mm, me, (c, ce), nn, ne) = square(mid);
            let terms = [(mm, me), (2 * c, ce), (nn, ne), (-sum.0, sum.1)];
            let terms: Vec<(i128, i32)> = terms.into_iter().filter(|&(v, _)| v != 0).collect();
            let scale = terms.iter().map(|&(_, e)| e).min().unwrap_or(0);
            let difference: i128 = terms.iter().map(|&(v, e)| v << (e - scale)).sum();
            if is_below {
                difference < 0
            } else {
                difference > 0
            }
        })
}

/// `square_residual(a, b, h)` is a² + b² − h² within 192 units of 2⁻³² · h², a residual
/// of the order of 2⁻²³ · h², and the GPU's hypot from it, `fma(residual, 0.5 / h, h)` as
/// Lens correction's refined hypot computes it, is within a unit in the last place and
/// correctly rounded for all but 256 of 1,572,864 pairs: pixel radii with ratios from 1 to
/// 2⁻³⁰, pairs within 1% of each other, and pairs just below a power of 2 within 0.5% of
/// each other, where the misses are. Measured on the RTX 5060, the Radeon 780M on RADV and
/// lavapipe: at most 128.1 units, and 118 to 122 pairs not correctly rounded, all but 4 of
/// them just below a power of 2. The squares' errors from `product_error` with
/// `fma(-h, h, s)` and Fast2Sum, as darktable takes the residual, miss 116,487 on the
/// RTX 5060 and 237,310 on the Radeon 780M, and none on lavapipe.
#[test]
fn the_square_residual_gives_the_hypot_within_a_unit() {
    let mut random = Random(0x175_0003);
    let mut arguments: Vec<[f32; 4]> = (0..1 << 20)
        .map(|_| {
            let a = random.within(0.0, 8000.0);
            [
                a as f32,
                (a * random.within(-30.0, 0.0).exp2()) as f32,
                0.0,
                0.0,
            ]
        })
        .collect();
    arguments.extend((0..1 << 18).map(|_| {
        let a = random.within(0.0, 4000.0);
        [a as f32, (a * random.within(0.99, 1.01)) as f32, 0.0, 0.0]
    }));
    arguments.extend((0..1 << 18).map(|_| {
        let a = random.within(-3.0, 13.0).floor().exp2() * (1.0 - random.within(0.0, 2e-3));
        [a as f32, (a * random.within(0.995, 1.0)) as f32, 0.0, 0.0]
    }));
    let results = run(&gpu(), "square", &arguments);
    let (mut worst, mut at) = (0f64, String::new());
    let (mut wrong, mut first) = (0usize, None);
    for (&[x, y, ..], result) in arguments.iter().zip(&results) {
        let (a, b) = (x.abs().max(y.abs()), x.abs().min(y.abs()));
        let [residual, h, hypot, _] = *result;
        if a == 0.0 {
            continue;
        }
        let exact = to_f64(sum_of_squares(&[(1, a), (1, b), (-1, h)]));
        let units = (f64::from(residual) - exact).abs() / (f64::from(h).powi(2) * (-32f64).exp2());
        if units > worst || units.is_nan() {
            worst = units;
            at = format!("({a:e}, {b:e}), h {h:e}: {residual:e} against {exact:e}");
        }
        if !correctly_rounded(hypot, a, b) {
            wrong += 1;
            first.get_or_insert_with(|| {
                format!("({a:e}, {b:e}): {hypot:e}, residual {residual:e} against {exact:e}")
            });
            assert!(
                correctly_rounded(hypot.next_up(), a, b)
                    || correctly_rounded(hypot.next_down(), a, b),
                "({a:e}, {b:e}): {hypot:e} more than a unit from the hypot"
            );
        }
    }
    println!(
        "residual at most {worst:.3} units of 2⁻³² · h², {at}; {wrong} hypots not correctly \
         rounded, first {first:?}"
    );
    assert!(
        worst <= 192.0,
        "{worst} units of 2⁻³² · h², more than 192: {at}"
    );
    assert!(
        wrong <= 256,
        "{wrong} hypots not correctly rounded, more than 256, first {first:?}"
    );
}

/// Whether `got` is `a · b − p` exactly, for p the f32 product.
fn exact_error(got: f32, a: f32, b: f32, p: f32) -> bool {
    f64::from(got) == f64::from(a) * f64::from(b) - f64::from(p)
}

/// exact_above's shape: q = a · b decides by comparison whether a · b lies above the
/// limit, and where q equals the limit `product_error` decides, exact. Each limit is q
/// itself, or a unit either side of it.
#[test]
fn exact_above_decides_as_exact_arithmetic() {
    let mut random = Random(0x175_0004);
    let arguments: Vec<[f32; 4]> = (0..1 << 20)
        .map(|_| {
            let (a, b) = (random.magnitude(-20.0, 20.0), random.magnitude(-20.0, 20.0));
            let q = a * b;
            let limit = match (random.next() * 4.0) as u32 {
                0 => q.next_up(),
                1 => q.next_down(),
                _ => q,
            };
            [a, b, limit, 0.0]
        })
        .collect();
    let results = run(&gpu(), "above", &arguments);
    let (mut wrong, mut first) = (0usize, None);
    for (&[a, b, limit, _], result) in arguments.iter().zip(&results) {
        let is_above = f64::from(a) * f64::from(b) > f64::from(limit);
        if (result[0] == 1.0) != is_above || !exact_error(result[1], a, b, a * b) {
            wrong += 1;
            first.get_or_insert(format!("{a:e} · {b:e} against {limit:e}: {result:?}"));
        }
    }
    assert_eq!(wrong, 0, "{wrong} wrong, first {first:?}");
}

/// Lens correction's uses in one kernel, each on factors of its own: `product_less` as
/// normalized() takes it, correctly rounded near cancelling; exact_above's decision and
/// error; and poly3's residual's three product errors sharing rd, each exact.
#[test]
fn the_lens_kernel_s_uses_together_are_exact() {
    let mut random = Random(0x175_0005);
    let mut arguments = Vec::with_capacity(1 << 21);
    for _ in 0..1 << 20 {
        let pixel = random.within(0.0, 12000.0).floor() as f32;
        let scale = random.within(1e-4, 2e-3) as f32;
        let centre =
            (f64::from(pixel) * f64::from(scale) * (1.0 + random.within(-1e-6, 1e-6))) as f32;
        let (r, id) = (
            random.within(0.0, 4.0) as f32,
            random.within(0.1, 2.0) as f32,
        );
        let rd = random.within(0.0, 4.0) as f32;
        let k = random.magnitude(-2.0, 2.0);
        arguments.push([pixel, scale, centre, r]);
        arguments.push([id, rd, k, r * id]);
    }
    let results = run(&gpu(), "lens", &arguments);
    let (mut wrong, mut first) = ([0usize; 5], None);
    for (pair, out) in arguments.chunks(2).zip(results.chunks(2)) {
        let ([pixel, scale, centre, r], [id, rd, k, limit]) = (pair[0], pair[1]);
        let exact = f64::from(pixel) * f64::from(scale) - f64::from(centre);
        let p = rd * rd;
        let checks = [
            out[0][0] == exact as f32,
            (out[0][1] == 1.0) == (f64::from(r) * f64::from(id) > f64::from(limit))
                && exact_error(out[0][2], r, id, r * id),
            exact_error(out[1][0], rd, rd, p),
            exact_error(out[1][1], p, rd, p * rd),
            exact_error(out[1][2], k, rd, k * rd),
        ];
        for (n, ok) in checks.into_iter().enumerate() {
            if !ok {
                wrong[n] += 1;
                first.get_or_insert(format!("{pair:?}: {out:?}"));
            }
        }
    }
    println!("lens shape wrong: {wrong:?}");
    assert_eq!(
        wrong, [0; 5],
        "wrong: product_less, exact_above, rd · rd, rd² · rd, k · rd; first {first:?}"
    );
}
