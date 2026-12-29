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

//! Rotate and perspective's kernel on a GPU adapter, hardware or software, needing no
//! darktable (`docs/ports/ashift.md`, Test plan): its positions are its geometry's
//! `backward` from the output region's absolute pixels, at any scale and wherever its
//! bounds and its input lie; it samples as `apertrust_color::interpolation`'s
//! `pixel4c`, mirrored at the bounds; it gives 0 outside them; it stays finite; and at
//! the identity it leaves the plan as if it were not there. CI runs them on software
//! GPUs.

use std::sync::OnceLock;

use apertrust_color::interpolation::{Interpolator, Pixel4c};
use apertrust_engine::compute::{GpuImage, ImageKernel};
use apertrust_engine::gpu::{GpuContext, GpuOptions};
use apertrust_engine::pipeline::{self, Instance, Limits, Pipe};
use apertrust_op_ashift::{self as ashift, Ashift, Uniforms};
use apertrust_op_flip::Flip;
use apertrust_plugin::{
    Extent, Geometry, ImageContext, ImageDesc, ParamValues, PassHeader, Value, WarpInterpolator,
};

/// The GPU and the kernel's entry points, made once for every test in this file:
/// compiling takes tens of seconds on a software GPU.
struct Gpu {
    context: GpuContext,
    main: ImageKernel,
    backward: ImageKernel,
    forward: ImageKernel,
}

fn gpu() -> &'static Gpu {
    static GPU: OnceLock<Gpu> = OnceLock::new();
    GPU.get_or_init(|| {
        let context = pollster::block_on(GpuContext::new(&GpuOptions::default()))
            .expect("a GPU adapter, hardware or software");
        let entry = |name: &str| {
            pollster::block_on(ImageKernel::with_entry_point(
                &context,
                "ashift",
                ashift::KERNEL.wgsl,
                name,
            ))
            .unwrap()
        };
        let (main, backward, forward) = (
            entry("main"),
            entry("ashift_backward"),
            entry("ashift_forward_diff"),
        );
        Gpu {
            context,
            main,
            backward,
            forward,
        }
    })
}

/// The input stage at full resolution: sides that are not multiples of the workgroup.
const STAGE: [u32; 2] = [97, 63];

/// Test 0018's correction, three times its rotation, with `extra` over it.
fn values(extra: &[(&str, Value)]) -> ParamValues {
    let mut values = ParamValues::new();
    for (name, value) in [
        ("rotation", Value::Float(3.42)),
        ("lensshift_v", Value::Float(0.087)),
        ("lensshift_h", Value::Float(-0.111)),
        ("shear", Value::Float(0.06)),
    ]
    .into_iter()
    .chain(extra.iter().cloned())
    {
        values.set(name, value);
    }
    ashift::SCHEMA.resolve(&values).unwrap()
}

/// The margins of a largest-area crop.
const MARGINS: [(&str, Value); 4] = [
    ("cl", Value::Float(0.05)),
    ("cr", Value::Float(0.93)),
    ("ct", Value::Float(0.04)),
    ("cb", Value::Float(0.97)),
];

/// A seeded xorshift, so every run makes the same image.
struct Random(u32);

impl Random {
    /// A number in [0, 1).
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
}

/// The pass header of an output region, x, y, width and height, at `scale`.
fn header([x, y, width, height]: [u32; 4], scale: f32) -> PassHeader {
    PassHeader {
        origin: [x, y],
        scale,
        ..PassHeader::whole(width, height)
    }
}

/// `main` over `input`, `size` pixels, into an image of `region`'s size.
fn run(
    region: [u32; 4],
    scale: f32,
    input: &[[f32; 4]],
    size: [u32; 2],
    params: &[u8],
) -> Vec<[f32; 4]> {
    let gpu = gpu();
    let input = GpuImage::upload(&gpu.context, size[0], size[1], input).unwrap();
    let output = GpuImage::new(&gpu.context, region[2], region[3]);
    gpu.main.dispatch_with(
        &gpu.context,
        &header(region, scale),
        &input,
        &output,
        params,
        &[],
        None,
    );
    output.download(&gpu.context).unwrap()
}

/// A region's pixels, `[x, y, width, height]` of the stage at `scale`, each holding its
/// own position in the stage, x and y, then 0 and 1.
fn coordinates([x, y, width, height]: [u32; 4]) -> Vec<[f32; 4]> {
    (y..y + height)
        .flat_map(|row| (x..x + width).map(move |column| [column as f32, row as f32, 0.0, 1.0]))
        .collect()
}

/// Through bilinear taps a coordinate image gives the position each pixel samples,
/// wherever both taps on each axis lie inside the bounds: there it must be the geometry's
/// `backward` of the output region's absolute pixel, at full resolution and then at the
/// pipe's scale, with the margins' clip offset. The bounds are the untiled input region
/// of an output region away from the stage's corner, and the input either the bounds or
/// the whole stage, so both corners count.
#[test]
fn the_kernels_positions_are_backward() {
    let values = values(&MARGINS);
    let image = ImageContext {
        warp_interpolator: WarpInterpolator::Bilinear,
        ..ImageContext::full(STAGE[0], STAGE[1])
    };
    let geometry = ashift::geometry(&values, &image).unwrap();
    let extent = geometry.extent(STAGE);
    let mut checked = 0;
    for scale in [1.0, 0.5] {
        let scaled = STAGE.map(|side| (side as f32 * scale).round() as u32);
        let stage = Extent {
            full: STAGE,
            scaled,
            scale,
        };
        let output_extent = extent.map(|side| (side as f32 * scale).round() as u32);
        let region = [
            output_extent[0] / 5,
            output_extent[1] / 6,
            output_extent[0] / 2,
            output_extent[1] / 2,
        ];
        let bounds = geometry.input_region(&stage, region);
        for input_region in [bounds, [0, 0, scaled[0], scaled[1]]] {
            let input = ImageDesc {
                origin: [input_region[0], input_region[1]],
                bounds,
                extent: STAGE,
                ..ImageDesc::rgba(input_region[2], input_region[3])
            };
            let context = ImageContext {
                scale,
                output_region: Some(region),
                ..image.clone()
            };
            let prepared = ashift::prepare(&values, &context, &input).unwrap();
            let [pass] = &prepared.passes[..] else {
                panic!("one pass");
            };
            let pixels = run(
                region,
                scale,
                &coordinates(input_region),
                [input_region[2], input_region[3]],
                &pass.params,
            );
            for (k, pixel) in pixels.iter().enumerate() {
                let (i, j) = (k as u32 % region[2], k as u32 / region[2]);
                let at = [region[0] + i, region[1] + j].map(|v| v as f32 / scale);
                let back = geometry.backward(STAGE, at).unwrap().map(|v| v * scale);
                let inside = (0..2).all(|axis| {
                    let low = bounds[axis] as f32 + 0.01;
                    let high = (bounds[axis] + bounds[axis + 2]) as f32 - 1.01;
                    (low..high).contains(&back[axis])
                });
                if !inside {
                    continue;
                }
                checked += 1;
                for axis in 0..2 {
                    assert!(
                        (pixel[axis] - back[axis]).abs() < 1e-3,
                        "scale {scale}, input {input_region:?}, pixel ({i}, {j}): {pixel:?} \
                         against {back:?}"
                    );
                }
            }
        }
    }
    assert!(checked > 2000, "{checked}");
}

/// An affine inverse with dyadic entries, w 1, so that every position is exact in f32 on
/// the GPU and the CPU alike. Over `the_kernel_is_pixel4c`'s region the positions run
/// from about 4 pixels before the bounds to 5 past them across, and from 6 before to 5
/// past down.
fn affine(interpolator: Interpolator, input: [u32; 4], bounds: [u32; 4]) -> Uniforms {
    Uniforms {
        inverse: [
            [0.8125, 0.039_062_5, -3.25],
            [-0.046_875, 0.906_25, -2.5],
            [0.0, 0.0, 1.0],
        ],
        clip: [0.5, 0.25],
        scale_in: 1.0,
        scale_out: 1.0,
        output_origin: [2, 1],
        input_origin: [input[0], input[1]],
        input_size: [input[2], input[3]],
        interpolator: interpolator as u32,
        bounds,
        tangents: [[[0.0; 3]; 3]; 4],
    }
}

/// The position output pixel (i, j) of [`affine`]'s samples, in the bounds, as the kernel
/// computes it, exactly.
fn affine_position(u: &Uniforms, [i, j]: [u32; 2]) -> [f32; 2] {
    let x = (u.output_origin[0] + i) as f32 + u.clip[0];
    let y = (u.output_origin[1] + j) as f32 + u.clip[1];
    let [r0, r1, _] = u.inverse;
    [
        r0[0] * x + r0[1] * y + r0[2] - u.bounds[0] as f32,
        r1[0] * x + r1[1] * y + r1[2] - u.bounds[1] as f32,
    ]
}

/// On a seeded noise input, each interpolator's samples are `pixel4c`'s on the CPU at the
/// same positions, over the bounds, a region of an input buffer that starts elsewhere:
/// mirrored at the bounds' edges, the taps' own pixels in (−1, 0), 0 outside. Within 2e-6,
/// the interpolation module's own bound (`crates/color/tests/interpolation.rs`): a GPU
/// compiler may fuse a multiply and an add in the taps, whose terms cancel.
#[test]
fn the_kernel_is_pixel4c() {
    let input = [1, 1, 41, 33];
    let bounds = [3, 2, 37, 29];
    let mut random = Random(0x0a5_1f7);
    let pixels: Vec<[f32; 4]> = (0..input[2] * input[3])
        .map(|_| [(); 4].map(|()| random.next()))
        .collect();
    // The bounds' pixels alone, which the CPU samples.
    let within: Vec<f32> = (0..bounds[3])
        .flat_map(|y| (0..bounds[2]).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let at = (y + bounds[1] - input[1]) * input[2] + x + bounds[0] - input[0];
            pixels[at as usize]
        })
        .collect();
    let region = [0, 0, 56, 42];
    let size = [bounds[2] as usize, bounds[3] as usize];
    let (mut outside, mut band) = (0, 0);
    for itor in Interpolator::ALL {
        let uniforms = affine(itor, input, bounds);
        let samples = run(
            region,
            1.0,
            &pixels,
            [input[2], input[3]],
            &uniforms.bytes(),
        );
        for (k, gpu) in samples.iter().enumerate() {
            let ij = [k as u32 % region[2], k as u32 / region[2]];
            let at = affine_position(&uniforms, ij);
            let taps = Pixel4c::new(itor, at, size);
            let cpu = taps.interpolate(&within);
            if taps.outside {
                outside += 1;
                assert_eq!(*gpu, [0.0; 4], "{itor:?} at {at:?}");
            }
            band += usize::from(at.iter().any(|v| (-1.0..0.0).contains(v)));
            for (g, c) in gpu.iter().zip(cpu) {
                assert!(
                    (g - c).abs() < 2e-6,
                    "{itor:?} at {at:?}: {gpu:?} on the GPU, {cpu:?} on the CPU"
                );
            }
        }
    }
    assert!(
        outside > 400 && band > 100,
        "{outside} outside, {band} in (−1, 0)"
    );
}

/// Where the inverse's w is exactly 0, at output column 10 of an affine inverse whose w
/// row is dyadic, the kernel writes 0 in all four channels without dividing, and `main`
/// and both derivative entry points stay finite over every column, w negative before
/// it.
#[test]
fn zero_where_w_is_0() {
    let gpu = gpu();
    let input_region = [1, 1, 41, 33];
    let bounds = [3, 2, 37, 29];
    let mut uniforms = affine(Interpolator::Bicubic, input_region, bounds);
    // w = (x + 0.5) / 16 - 0.78125, 0 where x, the output origin's 2 plus the column, is
    // 12.
    uniforms.inverse[2] = [0.0625, 0.0, -0.781_25];
    uniforms.tangents = [[[0.25, 0.5, 1.0], [0.5, 0.25, -1.0], [0.0625, 0.0, 0.5]]; 4];
    let pixels = vec![[0.5, 0.25, 2.0, 1.0]; (input_region[2] * input_region[3]) as usize];
    let input = GpuImage::upload(&gpu.context, input_region[2], input_region[3], &pixels).unwrap();
    let region = [0, 0, 24, 8];
    let header = header(region, 1.0);
    let params = uniforms.bytes();
    let output = GpuImage::new(&gpu.context, region[2], region[3]);
    gpu.main
        .dispatch_with(&gpu.context, &header, &input, &output, &params, &[], None);
    let samples = output.download(&gpu.context).unwrap();
    for row in samples.chunks(region[2] as usize) {
        assert_eq!(row[10], [0.0; 4]);
    }
    let weights = vec![[1.0; 4]; (region[2] * region[3]) as usize];
    let weights = GpuImage::upload(&gpu.context, region[2], region[3], &weights).unwrap();
    let derivative = GpuImage::new(&gpu.context, region[2], region[3]);
    let mut results = vec![samples];
    for kernel in [&gpu.backward, &gpu.forward] {
        kernel.dispatch_derivative_with(
            &gpu.context,
            &header,
            &input,
            &weights,
            &derivative,
            &params,
            &[],
        );
        results.push(derivative.download(&gpu.context).unwrap());
    }
    for (what, result) in ["output", "backward", "forward"].iter().zip(&results) {
        assert!(
            result.iter().flatten().all(|v| v.is_finite()),
            "{what} not finite"
        );
    }
}

/// A rotation of −30° on a white photo: every pixel whose position lies past the bounds
/// is 0 in all four channels, alpha included, and every one well inside them is white.
#[test]
fn zero_outside_the_bounds() {
    let values = values(&[("rotation", Value::Float(-30.0))]);
    let image = ImageContext::full(STAGE[0], STAGE[1]);
    let geometry = ashift::geometry(&values, &image).unwrap();
    let extent = geometry.extent(STAGE);
    let input = ImageDesc::rgba(STAGE[0], STAGE[1]);
    let prepared = ashift::prepare(&values, &image, &input).unwrap();
    let region = [0, 0, extent[0], extent[1]];
    let white = vec![[1.0; 4]; (STAGE[0] * STAGE[1]) as usize];
    let pixels = run(region, 1.0, &white, STAGE, &prepared.passes[0].params);
    let (mut zeros, mut whites) = (0, 0);
    for (k, pixel) in pixels.iter().enumerate() {
        let at = [k as u32 % extent[0], k as u32 / extent[0]].map(|v| v as f32);
        let [x, y] = geometry.backward(STAGE, at).unwrap();
        let [w, h] = STAGE.map(|side| side as f32);
        if x < -1.01 || y < -1.01 || x > w + 0.01 || y > h + 0.01 {
            zeros += 1;
            assert_eq!(*pixel, [0.0; 4], "({x}, {y})");
        } else if x > 2.01 && y > 2.01 && x < w - 3.01 && y < h - 3.01 {
            whites += 1;
            for channel in pixel {
                assert!((channel - 1.0).abs() < 1e-5, "({x}, {y}): {pixel:?}");
            }
        }
    }
    assert!(
        zeros > 1000 && whites > 1000,
        "{zeros} zeros, {whites} whites"
    );
}

/// Zero, negative and very bright values, for each interpolator, give a finite output
/// and finite derivatives in both modes.
#[test]
fn finite_for_zero_negative_and_bright_input() {
    let gpu = gpu();
    let pixels: Vec<[f32; 4]> = (0..STAGE[0] * STAGE[1])
        .map(|k| match k % 5 {
            0 => [0.0; 4],
            1 => [-1e3, -0.5, -1e-30, 1.0],
            2 => [1e6, 3e5, 1e4, 1.0],
            3 => [1e-30, 0.0, 1e6, 0.0],
            _ => [0.25, 0.5, 0.75, 1.0],
        })
        .collect();
    let input = GpuImage::upload(&gpu.context, STAGE[0], STAGE[1], &pixels).unwrap();
    let desc = ImageDesc::rgba(STAGE[0], STAGE[1]);
    for interpolator in [
        WarpInterpolator::Bilinear,
        WarpInterpolator::Bicubic,
        WarpInterpolator::Lanczos2,
        WarpInterpolator::Lanczos3,
    ] {
        let image = ImageContext {
            warp_interpolator: interpolator,
            ..ImageContext::full(STAGE[0], STAGE[1])
        };
        let values = values(&MARGINS);
        let prepared = ashift::prepare(&values, &image, &desc).unwrap();
        let [width, height] = [prepared.output.width, prepared.output.height];
        let header = header([0, 0, width, height], 1.0);
        let params = &prepared.passes[0].params;
        let output = GpuImage::new(&gpu.context, width, height);
        gpu.main
            .dispatch_with(&gpu.context, &header, &input, &output, params, &[], None);
        let ones = vec![[1.0; 4]; (width * height) as usize];
        let ones = GpuImage::upload(&gpu.context, width, height, &ones).unwrap();
        let derivative = GpuImage::new(&gpu.context, width, height);
        let mut results = vec![output.download(&gpu.context).unwrap()];
        for kernel in [&gpu.backward, &gpu.forward] {
            kernel.dispatch_derivative_with(
                &gpu.context,
                &header,
                &input,
                &ones,
                &derivative,
                params,
                &[],
            );
            results.push(derivative.download(&gpu.context).unwrap());
        }
        for (what, result) in ["output", "backward", "forward"].iter().zip(&results) {
            assert!(
                result.iter().flatten().all(|v| v.is_finite()),
                "{interpolator:?}: {what} not finite"
            );
        }
    }
}

/// Each slot's forward derivative, per pixel, against central differences of `main` on
/// a smooth image, wherever the position lies 3 pixels inside the photo, so no step
/// moves it across the photo's edge, where the output jumps to 0 and no derivative
/// holds (`docs/ports/ashift.md`, Gradients); and reverse mode, per pixel, each slot's
/// forward derivative summed over RGB, the weights it is given.
#[test]
fn the_derivatives_are_finite_differences_inside_the_photo() {
    let gpu = gpu();
    let pixels: Vec<[f32; 4]> = (0..STAGE[1])
        .flat_map(|y| {
            (0..STAGE[0]).map(move |x| {
                let v = (0.21 * x as f32).sin() + (0.17 * y as f32).cos() + 2.0;
                [v, 0.5 * v, 2.0 - 0.3 * v, 1.0]
            })
        })
        .collect();
    let input = GpuImage::upload(&gpu.context, STAGE[0], STAGE[1], &pixels).unwrap();
    let image = ImageContext::full(STAGE[0], STAGE[1]);
    let desc = ImageDesc::rgba(STAGE[0], STAGE[1]);
    // Each slot with a step that moves the positions by about a hundredth of a pixel or a
    // tenth: large enough that the f32 rounding of the two renders stays small against
    // it, small enough to keep the extent.
    let slots = [
        ("rotation", 1e-2),
        ("lensshift_v", 1e-3),
        ("lensshift_h", 1e-3),
        ("shear", 1e-3),
    ];
    let base = values(&MARGINS);
    let geometry = ashift::geometry(&base, &image).unwrap();
    let render = |values: &ParamValues| {
        let prepared = ashift::prepare(values, &image, &desc).unwrap();
        let size = [prepared.output.width, prepared.output.height];
        let region = [0, 0, size[0], size[1]];
        let params = prepared.passes[0].params.clone();
        (size, run(region, 1.0, &pixels, STAGE, &params), params)
    };
    let (size, _, params) = render(&base);
    let count = (size[0] * size[1]) as usize;
    let header = header([0, 0, size[0], size[1]], 1.0);
    let derivative = |kernel: &ImageKernel, input: &GpuImage, weights: [f32; 4]| {
        let weights = vec![weights; count];
        let weights = GpuImage::upload(&gpu.context, size[0], size[1], &weights).unwrap();
        let out = GpuImage::new(&gpu.context, size[0], size[1]);
        kernel.dispatch_derivative_with(&gpu.context, &header, input, &weights, &out, &params, &[]);
        out.download(&gpu.context).unwrap()
    };
    let reverse = derivative(&gpu.backward, &input, [1.0, 1.0, 1.0, 0.0]);
    // Through bicubic taps a coordinate image gives each position, so its derivative is
    // the position's own, inside the photo where no tap mirrors.
    let coordinates = coordinates([0, 0, STAGE[0], STAGE[1]]);
    let coordinates = GpuImage::upload(&gpu.context, STAGE[0], STAGE[1], &coordinates).unwrap();
    let largest = pixels
        .iter()
        .map(|pixel| pixel[0].abs() + pixel[1].abs() + pixel[2].abs())
        .fold(0.0, f32::max);
    let mut checked = 0;
    for (slot, (name, step)) in slots.into_iter().enumerate() {
        let mut direction = [0.0; 4];
        direction[slot] = 1.0;
        let forward = derivative(&gpu.forward, &input, direction);
        let speeds = derivative(&gpu.forward, &coordinates, direction);
        let moved = |delta: f32| {
            let mut values = base.clone();
            values.set(name, Value::Float(base.float(name) + delta));
            let (moved, pixels, _) = render(&values);
            assert_eq!(moved, size, "{name}: the step moves the extent");
            pixels
        };
        let (plus, minus) = (moved(step), moved(-step));
        let (mut analytic, mut numeric) = (0.0f64, 0.0f64);
        for k in 0..count {
            let at = [k as u32 % size[0], k as u32 / size[0]].map(|v| v as f32);
            let [x, y] = geometry.backward(STAGE, at).unwrap();
            let [w, h] = STAGE.map(|side| side as f32);
            if x < 3.0 || y < 3.0 || x > w - 4.0 || y > h - 4.0 {
                continue;
            }
            checked += 1;
            for c in 0..4 {
                let difference = (plus[k][c] - minus[k][c]) / (2.0 * step);
                // A position's last bit, 8e-6 of a pixel at 100, moves a sample by about
                // 4e-6 here, so a difference over 2e-3 carries up to about 2e-3 of noise.
                assert!(
                    (forward[k][c] - difference).abs() < 5e-3 + 2e-2 * difference.abs(),
                    "{name} at {at:?}, channel {c}: {} against {difference}",
                    forward[k][c]
                );
                analytic += f64::from(forward[k][c]);
                numeric += f64::from(difference);
            }
            // Each entry point sums the taps' terms, a weight's derivative times the
            // position's speed times a pixel, which cancel to a derivative over ten
            // thousand times smaller: so their f32 rounding is in units of the speed
            // times the image's largest sum of R, G and B, not of the derivative.
            // Against a float64 model each entry point is within 5.7e-7 of that unit on
            // an RTX 5060 and on lavapipe; where a GPU compiles the two alike they agree
            // to 5e-9 of it, where it does not, as the RTX 5060, to 4.1e-7
            // (docs/ports/ashift.md, Gradients). The bound is the two's worst together,
            // 1.14e-6, with room; a reverse mode dropping a channel misses by thousands
            // of times it.
            let summed = forward[k][0] + forward[k][1] + forward[k][2];
            let speed = speeds[k][0].abs() + speeds[k][1].abs();
            assert!(
                (reverse[k][slot] - summed).abs() <= 2e-6 * speed * largest,
                "{name} at {at:?}: reverse {} against forward {summed}, speed {speed}",
                reverse[k][slot]
            );
        }
        // Summed, the noise averages out.
        assert!(
            (analytic - numeric).abs() <= 1e-2 * numeric.abs(),
            "{name}: {analytic} against {numeric}"
        );
    }
    assert!(checked > 10_000, "{checked}");
}

/// At the identity, whatever its focal length, crop factor and aspect in the generic
/// model, the operation plans as if it were not there: the same passes, bindings, buffers
/// and keys before a quarter turn, in every pipe.
#[test]
fn neutral_leaves_the_plan() {
    let mut neutral = ParamValues::new();
    for (name, value) in [
        ("f_length", Value::Float(85.0)),
        ("crop_factor", Value::Float(1.5)),
        ("aspect", Value::Float(1.3)),
        ("rotation", Value::Float(5e-5)),
    ] {
        neutral.set(name, value);
    }
    let mut turn = ParamValues::new();
    // `rotate_cw_90`.
    turn.set("orientation", Value::Choice(6));
    let with = [
        Instance {
            operation: &Ashift,
            params: neutral,
            number: 0,
            second_slot: false,
        },
        Instance {
            operation: &Flip,
            params: turn.clone(),
            number: 0,
            second_slot: false,
        },
    ];
    let without = [Instance {
        operation: &Flip,
        params: turn,
        number: 0,
        second_slot: false,
    }];
    let image = ImageContext::full(STAGE[0], STAGE[1]);
    let input = ImageDesc::rgba(STAGE[0], STAGE[1]);
    for pipe in [
        Pipe::Export,
        Pipe::Viewport {
            width: 40,
            height: 30,
        },
    ] {
        let plan = |instances: &[Instance]| {
            let plan = pipeline::plan(instances, &image, input, pipe, &Limits::NONE).unwrap();
            format!("{plan:?}")
        };
        assert_eq!(plan(&with), plan(&without), "{pipe:?}");
    }
}
