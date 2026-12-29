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

//! Lens correction's kernel on a GPU adapter, hardware or software, needing no darktable
//! (`docs/ports/lens.md`, Test plan), its passes run as `prepare` lists them: where the
//! tables are 1 it copies its input bit for bit; the `vignette` pass applies the manual
//! vignette's gain and divides each pixel by its brightness; each channel samples where the setup's splines say, green where the
//! geometry's `backward` says, and a pixel lands where `forward` says; it stays finite at
//! the ranges' ends; a tiled render equals the untiled one bit for bit, and a tile's
//! pixels read nothing outside its region; its derivatives are finite differences of the
//! two-pass render; the engine runs both passes and the derivatives as these tests do;
//! and at the identity it leaves the plan. Over the corpus's Fujifilm, Sony, DNG, Olympus
//! and Panasonic profiles, odd sizes, scales and tile grids off the workgroup's. The
//! Lensfun method's passes are tested in `gpu/lensfun.rs`. CI runs them on software GPUs.

use std::sync::OnceLock;

use apertrust_engine::compute::{GpuImage, ImageKernel};
use apertrust_engine::gpu::{GpuContext, GpuOptions};
use apertrust_engine::pipeline::{self, Derivative, Instance, Limits, Pipe, Pipeline};
use apertrust_op_flip::Flip;
use apertrust_op_lens::testing::{
    MANUAL_VIGNETTE, corrected_photo, dc_gh6, dc_s5m2, dng_vignette, every_profile, fine_tuned,
    fujifilm_photo, ilce_6400, leica_q2, om_1_mark_ii, only_vignette, pixel_4a, vignetted, x_t3,
    x_t5,
};
use apertrust_op_lens::{
    self as lens, ALL, DISTORTION, Lens, MODIFY_FLAG_BITS, TCA, Uniforms, VIGNETTING,
    modify_flags_of,
};
use apertrust_plugin::{
    Extent, Geometry, ImageContext, ImageDesc, LensCorrection, Operation, ParamValues, PassHeader,
    Resource, Value,
};

/// The Lensfun method's passes.
#[path = "gpu/lensfun.rs"]
mod lensfun;

/// The Lensfun method's projections.
#[path = "gpu/projections.rs"]
mod projections;

/// The Lensfun method's exports on an adapter that binds less than the frame.
#[path = "gpu/small_bindings.rs"]
mod small_bindings;

/// The profiles the slower tests take: the X-T3's and the X-T5's, the strongest barrel
/// distortion, the ILCE-6400's, the strongest pincushion, in 11 knots, the Leica Q2's
/// three planes, a DNG's FixVignetteRadial, the OM-1 Mark II's polynomials and the GH6's.
fn slow_profiles() -> [(&'static str, LensCorrection); 8] {
    [
        ("X-T3", LensCorrection::Fujifilm(x_t3())),
        ("X-T5", LensCorrection::Fujifilm(x_t5())),
        ("ILCE-6400", LensCorrection::Sony(ilce_6400())),
        ("Leica Q2", LensCorrection::Dng(leica_q2())),
        ("a DNG's vignette", LensCorrection::Dng(dng_vignette())),
        ("OM-1 Mark II", LensCorrection::Olympus(om_1_mark_ii())),
        ("DC-GH6", LensCorrection::Panasonic(dc_gh6())),
        ("DC-S5M2", LensCorrection::Panasonic(dc_s5m2())),
    ]
}

/// The GPU and the kernel's entry points, made once for every test in this file:
/// compiling takes tens of seconds on a software GPU.
struct Gpu {
    context: GpuContext,
    vignette: ImageKernel,
    main: ImageKernel,
    lensfun_vignette: ImageKernel,
    lensfun_main: ImageKernel,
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
                "lens",
                lens::KERNEL.wgsl,
                name,
            ))
            .unwrap()
        };
        let (vignette, main, backward, forward) = (
            entry("vignette"),
            entry("main"),
            entry("lens_backward"),
            entry("lens_forward_diff"),
        );
        Gpu {
            lensfun_vignette: entry("lensfun_vignette"),
            lensfun_main: entry("lensfun_main"),
            context,
            vignette,
            main,
            backward,
            forward,
        }
    })
}

/// Photos at full resolution whose sides are not multiples of the workgroup, landscape
/// and portrait.
const SIZES: [[u32; 2]; 2] = [[97, 63], [61, 113]];

/// darktable's tests' fine-tunes, then test 0145's stronger edit with the image scale
/// over 1, then one under it: `[distortion, vignetting, TCA red, TCA blue]`, image scale.
const SETTINGS: [([f32; 4], f32); 3] = [
    ([1.0; 4], 1.0),
    ([1.5, 0.5, 2.0, 0.5], 1.05),
    ([0.7, 1.3, 0.4, 1.8], 0.93),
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

/// Seeded noise of `count` pixels, some of them negative, alpha varying too.
fn noise(count: u32, seed: u32) -> Vec<[f32; 4]> {
    let mut random = Random(seed);
    (0..count)
        .map(|_| [(); 4].map(|()| 2.0 * random.next() - 0.25))
        .collect()
}

/// The stage of a photo of `size` at `scale`, as the planner rounds it.
fn stage(size: [u32; 2], scale: f32) -> Extent {
    Extent {
        full: size,
        scaled: size.map(|side| (side as f32 * scale).round() as u32),
        scale,
    }
}

/// `region` of an image of `width` pixels across.
fn windowed(pixels: &[[f32; 4]], width: u32, [x, y, w, h]: [u32; 4]) -> Vec<[f32; 4]> {
    (y..y + h)
        .flat_map(|row| (x..x + w).map(move |column| pixels[(row * width + column) as usize]))
        .collect()
}

/// Where one render runs: the input buffer's region of its stage, the bounds, the output
/// region, and the pipe's scale.
#[derive(Debug, Clone, Copy)]
struct Place {
    input: [u32; 4],
    bounds: [u32; 4],
    output: [u32; 4],
    scale: f32,
}

impl Place {
    /// The whole stage at scale 1, untiled.
    fn whole(size: [u32; 2]) -> Self {
        let region = [0, 0, size[0], size[1]];
        Self {
            input: region,
            bounds: region,
            output: region,
            scale: 1.0,
        }
    }
}

/// What one render leaves: the entry points it ran, its output, and what the derivative
/// entry points read, bound as `main` or `lensfun_main` is: the image it sampled, its
/// header, uniforms and table.
struct Render {
    passes: Vec<&'static str>,
    output: Vec<[f32; 4]>,
    source: GpuImage,
    header: PassHeader,
    uniforms: Vec<u8>,
    table: Vec<u8>,
}

/// The render of `params` on `image` from the input buffer `pixels` at `place`: every
/// pass `prepare` lists, each binding at 0 and 1 the images it names.
fn render(params: &ParamValues, image: &ImageContext, place: Place, pixels: &[[f32; 4]]) -> Render {
    render_with(
        |context, desc| lens::prepare(params, context, desc).unwrap(),
        image,
        place,
        pixels,
    )
}

/// The largest image the adapter makes and binds whole, in bytes: the limits the engine's
/// `check_size` and `check_binding` hold an image's buffer to.
fn binding_limit() -> u64 {
    let limits = gpu().context.device.limits();
    limits
        .max_buffer_size
        .min(limits.max_storage_buffer_binding_size)
}

/// The bytes of an image of `region`'s size, 16 a pixel.
fn bytes_of([_, _, width, height]: [u32; 4]) -> u64 {
    u64::from(width) * u64::from(height) * 16
}

/// The input a Lensfun method's test uploads for `output`, whose geometry's region is
/// `bounds`: the bounds where the adapter binds an image that size ([`binding_limit`]),
/// else the box of every tap the window's channels take, so a small adapter still renders
/// every window whose taps it can bind: on lavapipe, which binds 128 MiB, a window of the
/// 6000 × 4000 frame at pipe scale 1 whose region is the whole frame. The box holds
/// lensfun's positions (`modifier`'s) clamped into the bounds as the kernel clamps them,
/// one not finite at the last column and row, where the kernel's lies if its NaN checks
/// are off or its f32 position is finite, widened by bicubic's taps, a pixel before and
/// two after, and by a pixel more for the tolerance.
/// `None` where even the box is more than the adapter binds, the window's taps reaching
/// both ends of the bounds, which the engine, binding the bounds, refuses too: counted in
/// `refused`, the windows and their channels.
fn lensfun_input(
    modifier: &apertrust_lensfun::Modifier,
    output: [u32; 4],
    bounds: [u32; 4],
    refused: &mut (usize, usize),
) -> Option<[u32; 4]> {
    let limit = binding_limit();
    if bytes_of(bounds) <= limit {
        return Some(bounds);
    }
    let last = [bounds[2] - 1, bounds[3] - 1];
    let (mut lo, mut hi) = (last, [0, 0]);
    for y in output[1]..output[1] + output[3] {
        for x in output[0]..output[0] + output[2] {
            let positions = modifier
                .apply_subpixel_geometry_distortion(x as f32, y as f32)
                .unwrap();
            for position in positions {
                let finite = position.iter().all(|v| v.is_finite());
                for axis in 0..2 {
                    let at = if finite {
                        let v = position[axis] - bounds[axis] as f32;
                        v.clamp(0.0, last[axis] as f32) as u32
                    } else {
                        last[axis]
                    };
                    lo[axis] = lo[axis].min(at);
                    hi[axis] = hi[axis].max(at);
                }
            }
        }
    }
    let lo = lo.map(|v| v.saturating_sub(2));
    let hi = [0, 1].map(|axis| (hi[axis] + 3).min(last[axis]));
    let tight = [
        bounds[0] + lo[0],
        bounds[1] + lo[1],
        hi[0] - lo[0] + 1,
        hi[1] - lo[1] + 1,
    ];
    if bytes_of(tight) > limit {
        refused.0 += 1;
        refused.1 += 3 * (output[2] * output[3]) as usize;
        return None;
    }
    Some(tight)
}

/// The render of what `prepare` gives for `image` at `place`, from the input buffer
/// `pixels`.
fn render_with(
    prepare: impl FnOnce(&ImageContext, &ImageDesc) -> apertrust_plugin::Prepared,
    image: &ImageContext,
    place: Place,
    pixels: &[[f32; 4]],
) -> Render {
    let gpu = gpu();
    let [ix, iy, iw, ih] = place.input;
    let desc = ImageDesc {
        origin: [ix, iy],
        bounds: place.bounds,
        extent: [image.width, image.height],
        ..ImageDesc::rgba(iw, ih)
    };
    let context = ImageContext {
        scale: place.scale,
        output_region: Some(place.output),
        ..image.clone()
    };
    let prepared = prepare(&context, &desc);
    let input = GpuImage::upload(&gpu.context, iw, ih, pixels).unwrap();
    let [ox, oy, ow, oh] = place.output;
    let output = GpuImage::new(&gpu.context, ow, oh);
    let scratch: Vec<GpuImage> = prepared
        .scratch
        .iter()
        .map(|bytes| {
            assert_eq!(bytes.bytes, u64::from(iw) * u64::from(ih) * 16);
            GpuImage::new(&gpu.context, iw, ih)
        })
        .collect();
    let image_of = |resource| match resource {
        Resource::Input => &input,
        Resource::Output => &output,
        Resource::Scratch(index) => &scratch[index],
        other => panic!("{other:?} at an image's binding"),
    };
    let mut ran = Render {
        passes: Vec::new(),
        output: Vec::new(),
        source: input.clone(),
        header: PassHeader::whole(ow, oh),
        uniforms: Vec::new(),
        table: Vec::new(),
    };
    for pass in &prepared.passes {
        let at = |binding| {
            pass.bindings
                .iter()
                .find(|b| b.binding == binding)
                .unwrap()
                .resource
        };
        let [width, height] = pass.size.unwrap_or([ow, oh]);
        let header = PassHeader {
            origin: [ox, oy],
            scale: place.scale,
            ..PassHeader::whole(width, height)
        };
        let kernel = match pass.entry_point {
            "vignette" => &gpu.vignette,
            "main" => &gpu.main,
            "lensfun_vignette" => &gpu.lensfun_vignette,
            "lensfun_main" => &gpu.lensfun_main,
            other => panic!("an entry point {other}"),
        };
        kernel.dispatch_with(
            &gpu.context,
            &header,
            image_of(at(0)),
            image_of(at(1)),
            &pass.params,
            &[&pass.tables[0]],
            None,
        );
        ran.passes.push(pass.entry_point);
        if matches!(pass.entry_point, "main" | "lensfun_main") {
            ran.source = image_of(at(0)).clone();
            ran.header = header;
            ran.uniforms.clone_from(&pass.params);
            ran.table.clone_from(&pass.tables[0]);
        }
    }
    ran.output = if prepared.passes.is_empty() {
        pixels.to_vec()
    } else {
        output.download(&gpu.context).unwrap()
    };
    ran
}

/// A derivative entry point over `rendered`, bound as its `main` was, given `weights` a
/// pixel.
fn derivative(kernel: &ImageKernel, rendered: &Render, weights: &[[f32; 4]]) -> Vec<[f32; 4]> {
    let gpu = gpu();
    let [width, height] = [rendered.header.width, rendered.header.height];
    let weights = GpuImage::upload(&gpu.context, width, height, weights).unwrap();
    let out = GpuImage::new(&gpu.context, width, height);
    kernel.dispatch_derivative_with(
        &gpu.context,
        &rendered.header,
        &rendered.source,
        &weights,
        &out,
        &rendered.uniforms,
        &[&rendered.table],
    );
    out.download(&gpu.context).unwrap()
}

/// Where every table is 1, or the vignetting's brightness is 1 inside the photo, and the
/// image scale is 1, every position is an integer, where the bicubic's weights are
/// exactly 1, 0, 0 and 0: the output is the input bit for bit, through both passes where
/// the vignetting runs, over each profile and size, negative values included.
#[test]
fn where_nothing_moves_the_input_is_copied_bit_for_bit() {
    let vignetting = modify_flags_of(VIGNETTING);
    let warp = modify_flags_of(DISTORTION | TCA);
    // Fujifilm's passes: its vignetting table holds 0 past its knots, so the vignetting
    // runs, dividing by 1 where the image lies. Sony's, a DNG's, Olympus's and Panasonic's
    // tables are all 1, so none runs.
    for (name, fine, flags, passes) in [
        (
            "every correction at 0",
            [0.0; 4],
            ALL,
            ["vignette", "main"].as_slice(),
        ),
        (
            "vignetting at 0",
            [1.0, 0.0, 1.0, 1.0],
            vignetting,
            &["vignette", "main"],
        ),
        ("the warp at 0", [0.0, 1.0, 0.0, 0.0], warp, &[]),
    ] {
        for (profile, corrections) in every_profile() {
            let passes: &[&str] = match corrections {
                LensCorrection::Sony(_)
                | LensCorrection::Dng(_)
                | LensCorrection::Olympus(_)
                | LensCorrection::Panasonic(_) => &[],
                _ => passes,
            };
            for size in SIZES {
                let image = corrected_photo(size, &corrections);
                let pixels = noise(size[0] * size[1], 0x51f7);
                let params = fine_tuned(fine, 1.0, flags);
                let rendered = render(&params, &image, Place::whole(size), &pixels);
                assert_eq!(rendered.passes, passes, "{name}, {profile}");
                assert!(rendered.output == pixels, "{name}, {profile}, {size:?}");
            }
        }
    }
    // The Pixel 4a's warp is the identity at every fine-tune: no pass runs.
    for fine in [[1.0; 4], [2.0; 4]] {
        for size in SIZES {
            let image = corrected_photo(size, &LensCorrection::Dng(pixel_4a()));
            let pixels = noise(size[0] * size[1], 0x51f7);
            let rendered = render(
                &fine_tuned(fine, 1.0, ALL),
                &image,
                Place::whole(size),
                &pixels,
            );
            assert!(rendered.passes.is_empty(), "Pixel 4a, {fine:?}");
            assert!(rendered.output == pixels, "Pixel 4a, {fine:?}, {size:?}");
        }
    }
}

/// The `vignette` pass alone, with the positions kept: each pixel divided by the
/// vignetting's brightness at it, all four channels, at every scale and from a buffer
/// off the stage's corner. A DNG without FixVignetteRadial, the Leica Q2, and an Olympus
/// or Panasonic raw, which records no vignetting, run no pass and copy.
#[test]
fn the_vignetting_divides_each_pixel_by_its_brightness() {
    let size = SIZES[1];
    for (name, corrections) in every_profile() {
        let image = corrected_photo(size, &corrections);
        for ft_v in [0.8, 1.0, 2.0] {
            let params = fine_tuned([1.0, ft_v, 1.0, 1.0], 1.0, modify_flags_of(VIGNETTING));
            assert!(lens::geometry(&params, &image).is_none());
            let committed = lens::commit(&params, &image).unwrap();
            let no_vignette = match &corrections {
                LensCorrection::Dng(dng) => !dng.has_vignette,
                LensCorrection::Olympus(_) | LensCorrection::Panasonic(_) => true,
                LensCorrection::Sony(_) | LensCorrection::Fujifilm(_) => false,
            };
            assert_eq!(committed.keeps_brightness(), no_vignette, "{name}");
            let passes: &[&str] = if no_vignette {
                &[]
            } else {
                &["vignette", "main"]
            };
            for scale in [1.0, 0.5] {
                let [w, h] = stage(size, scale).scaled;
                let region = [3, 5, w - 7, h - 9];
                let place = Place {
                    input: region,
                    bounds: region,
                    output: region,
                    scale,
                };
                let pixels = noise(region[2] * region[3], 0xd1);
                let rendered = render(&params, &image, place, &pixels);
                assert_eq!(rendered.passes, passes, "{name}");
                let [w2, h2, r] = Uniforms::centre(scale, size);
                for (k, (out, pixel)) in rendered.output.iter().zip(&pixels).enumerate() {
                    let x = region[0] + k as u32 % region[2];
                    let y = region[1] + k as u32 / region[2];
                    let radius = r * (x as f32 - w2).hypot(y as f32 - h2);
                    let sf = committed.splines.vignetting(radius).max(1e-4);
                    for c in 0..4 {
                        let expected = pixel[c] / sf;
                        assert!(
                            (out[c] - expected).abs() <= 1e-6 * expected.abs().max(1.0),
                            "{name}, ft_v {ft_v}, scale {scale}, ({x}, {y}), channel {c}: {} \
                             against {expected}",
                            out[c]
                        );
                    }
                }
            }
        }
    }
}

/// A region's pixels, `[x, y, width, height]` of the stage, each holding `value` of its
/// own position in the stage in red, green and blue, and 1.
fn coordinates([x, y, width, height]: [u32; 4], value: fn(u32, u32) -> f32) -> Vec<[f32; 4]> {
    (y..y + height)
        .flat_map(|row| {
            (x..x + width).map(move |column| {
                let v = value(column, row);
                [v, v, v, 1.0]
            })
        })
        .collect()
}

/// Output pixel `at`'s offset from the centre over the image scale, `cx` and `cy`, and
/// its radius, at the pipe's scale.
fn cpu_offset(committed: &lens::Committed, extent: &Extent, at: [u32; 2]) -> [f32; 3] {
    let [w2, h2, r] = Uniforms::centre(extent.scale, extent.full);
    let inv_scale_md = 1.0 / committed.scale_md;
    let cx = (at[0] as f32 - w2) * inv_scale_md;
    let cy = (at[1] as f32 - h2) * inv_scale_md;
    [cx, cy, r * cx.hypot(cy)]
}

/// Where channel `c` of output pixel `at` of the stage samples the stage, as the setup's
/// splines compute it at the pipe's scale: `fmaf(d, cx, w2)` and `fmaf(d, cy, h2)`.
fn cpu_position(committed: &lens::Committed, extent: &Extent, c: usize, at: [u32; 2]) -> [f32; 2] {
    let [w2, h2, _] = Uniforms::centre(extent.scale, extent.full);
    let [cx, cy, radius] = cpu_offset(committed, extent, at);
    let d = committed.splines.distortion(c, radius);
    [d.mul_add(cx, w2), d.mul_add(cy, h2)]
}

/// Through bicubic taps, which reproduce a linear function, a coordinate image gives
/// the position each channel samples, wherever its taps lie inside the bounds and no
/// position is clamped: red's, green's and blue's are the setup's splines', and green's
/// the geometry's `backward` at full resolution, at the pipe's scale. Vignetting is off,
/// so the taps are read as they are. The bounds are the untiled input region of an
/// output region off the stage's corner, the input either the bounds or the whole stage.
#[test]
fn the_kernels_positions_are_the_splines_and_backward() {
    let mut checked = 0;
    for (name, corrections) in slow_profiles() {
        for size in SIZES {
            for (fine, scale_md) in SETTINGS {
                let image = corrected_photo(size, &corrections);
                let params = fine_tuned(fine, scale_md, modify_flags_of(DISTORTION | TCA));
                let committed = lens::commit(&params, &image).unwrap();
                let geometry = lens::geometry(&params, &image).unwrap();
                for scale in [1.0, 0.5] {
                    let extent = stage(size, scale);
                    let scaled = extent.scaled;
                    let output = [scaled[0] / 5, scaled[1] / 6, scaled[0] / 2, scaled[1] / 2];
                    let bounds = geometry.input_region(&extent, output);
                    for input in [bounds, [0, 0, scaled[0], scaled[1]]] {
                        let place = Place {
                            input,
                            bounds,
                            output,
                            scale,
                        };
                        let along: [fn(u32, u32) -> f32; 2] = [|x, _| x as f32, |_, y| y as f32];
                        let [xs, ys] = along.map(|value| {
                            render(&params, &image, place, &coordinates(input, value)).output
                        });
                        for k in 0..xs.len() {
                            let at = [
                                output[0] + k as u32 % output[2],
                                output[1] + k as u32 / output[2],
                            ];
                            let full = at.map(|v| v as f32 / scale);
                            let back = geometry.backward(size, full).unwrap().map(|v| v * scale);
                            for c in 0..3 {
                                let cpu = cpu_position(&committed, &extent, c, at);
                                let inside = (0..2).all(|axis| {
                                    let low = bounds[axis] as f32 + 1.01;
                                    let high = (bounds[axis] + bounds[axis + 2]) as f32 - 3.01;
                                    (low..high).contains(&cpu[axis])
                                });
                                if !inside {
                                    continue;
                                }
                                checked += 1;
                                let gpu = [xs[k][c], ys[k][c]];
                                for axis in 0..2 {
                                    assert!(
                                        (gpu[axis] - cpu[axis]).abs() < 2e-3,
                                        "{name}, {size:?}, {fine:?}, scale {scale}, input \
                                         {input:?}, pixel {at:?}, channel {c}: {gpu:?} \
                                         against {cpu:?}"
                                    );
                                    if c == 1 {
                                        assert!(
                                            (gpu[axis] - back[axis]).abs() < 2e-3,
                                            "{name}, {size:?}, pixel {at:?}: green {gpu:?} \
                                             against backward {back:?}"
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 50_000, "{checked}");
}

/// A point of the input lands where `forward` says: the output pixel nearest its image
/// samples green within a pixel of it, `forward` stopping within half a pixel and the
/// nearest pixel lying within another half of its image.
#[test]
fn a_pixel_lands_where_forward_says() {
    let mut checked = 0;
    for (name, corrections) in every_profile() {
        for size in SIZES {
            for (fine, scale_md) in SETTINGS {
                let image = corrected_photo(size, &corrections);
                let params = fine_tuned(fine, scale_md, modify_flags_of(DISTORTION | TCA));
                let Some(geometry) = lens::geometry(&params, &image) else {
                    continue;
                };
                let place = Place::whole(size);
                let along: [fn(u32, u32) -> f32; 2] = [|x, _| x as f32, |_, y| y as f32];
                let [xs, ys] = along.map(|value| {
                    render(&params, &image, place, &coordinates(place.input, value)).output
                });
                for py in (4..size[1] - 4).step_by(3) {
                    for px in (4..size[0] - 4).step_by(3) {
                        let point = [px as f32 + 0.3, py as f32 + 0.6];
                        let [qx, qy] = geometry.forward(size, point).unwrap();
                        let [ix, iy] = [qx.round(), qy.round()];
                        if ix < 0.0 || iy < 0.0 || ix >= size[0] as f32 || iy >= size[1] as f32 {
                            continue;
                        }
                        let k = (iy as u32 * size[0] + ix as u32) as usize;
                        let landed = [xs[k][1], ys[k][1]];
                        checked += 1;
                        let off = (landed[0] - point[0]).hypot(landed[1] - point[1]);
                        assert!(
                            off <= 1.5,
                            "{name}, {size:?}, {fine:?}: {point:?} forward to ({qx}, {qy}), \
                             whose pixel samples {landed:?}"
                        );
                    }
                }
            }
        }
    }
    assert!(checked > 5_000, "{checked}");
}

/// Zero, negative and very bright values, at the fine-tunes' and the image scale's ends,
/// with every correction on, give a finite output and finite derivatives in both modes:
/// the positions are clamped to the bounds and the vignetting's divisor held above 1e-4.
#[test]
fn finite_for_zero_negative_and_bright_input_at_the_ranges_ends() {
    let gpu = gpu();
    let size = SIZES[0];
    let pixels: Vec<[f32; 4]> = (0..size[0] * size[1])
        .map(|k| match k % 5 {
            0 => [0.0; 4],
            1 => [-1e3, -0.5, -1e-30, 1.0],
            2 => [1e6, 3e5, 1e4, 1.0],
            3 => [1e-30, 0.0, 1e6, 0.0],
            _ => [0.25, 0.5, 0.75, 1.0],
        })
        .collect();
    let ones = vec![[1.0; 4]; pixels.len()];
    let mut runs = 0;
    for (name, corrections) in every_profile() {
        let image = corrected_photo(size, &corrections);
        for fine in [
            [0.0; 4],
            [2.0; 4],
            [0.0, 2.0, 0.0, 2.0],
            [2.0, 0.0, 2.0, 0.0],
        ] {
            for scale_md in [0.1, 2.0] {
                let params = fine_tuned(fine, scale_md, ALL);
                let rendered = render(&params, &image, Place::whole(size), &pixels);
                assert_eq!(rendered.passes, ["vignette", "main"]);
                let results = [
                    ("output", rendered.output.clone()),
                    ("backward", derivative(&gpu.backward, &rendered, &ones)),
                    ("forward", derivative(&gpu.forward, &rendered, &ones)),
                ];
                for (what, result) in results {
                    assert!(
                        result.iter().flatten().all(|v| v.is_finite()),
                        "{name}, {fine:?}, {scale_md}: {what} not finite"
                    );
                }
                runs += 1;
            }
        }
    }
    assert_eq!(runs, 8 * every_profile().len());
}

/// The output split into tiles of `tile` pixels, x, y, width and height, each cut at
/// the output's edges.
fn tiles([width, height]: [u32; 2], tile: [u32; 2]) -> Vec<[u32; 4]> {
    let mut tiles = Vec::new();
    for y in (0..height).step_by(tile[1] as usize) {
        for x in (0..width).step_by(tile[0] as usize) {
            tiles.push([x, y, tile[0].min(width - x), tile[1].min(height - y)]);
        }
    }
    tiles
}

/// Tile grids off the workgroup's 16 pixels: square-ish, odd, and a column of strips.
const TILE_GRIDS: [[u32; 2]; 3] = [[24, 20], [37, 29], [13, 1000]];

/// The settings the tile tests take: every correction, and the warp alone, so `main`
/// reads the input in one and the vignetting's image in the other.
fn tiled_settings() -> Vec<(&'static str, [f32; 4], f32, u32)> {
    let warp = modify_flags_of(DISTORTION | TCA);
    let mut settings: Vec<_> = SETTINGS
        .iter()
        .map(|&(fine, scale_md)| ("every correction", fine, scale_md, ALL))
        .collect();
    settings.push(("the warp alone", SETTINGS[1].0, SETTINGS[1].1, warp));
    settings
}

/// Each tile's render, both passes from its region of the input, which the geometry
/// gives with the bounds in hand, equals the untiled render's window bit for bit: every
/// position and vignetting gain comes from absolute coordinates. Over every profile, both
/// sizes, the settings, two scales and tile grids off the workgroup's.
#[test]
fn a_tiled_render_equals_the_untiled_one() {
    let mut compared = 0;
    for (name, corrections) in every_profile() {
        for size in SIZES {
            for (what, fine, scale_md, flags) in tiled_settings() {
                let image = corrected_photo(size, &corrections);
                let params = fine_tuned(fine, scale_md, flags);
                let Some(geometry) = lens::geometry(&params, &image) else {
                    panic!("{name}: the warp moves pixels");
                };
                for scale in [1.0, 0.5] {
                    let extent = stage(size, scale);
                    let scaled = extent.scaled;
                    let whole = [0, 0, scaled[0], scaled[1]];
                    let stage_pixels = noise(scaled[0] * scaled[1], 0x7e57 + size[0]);
                    let bounds = geometry.input_region(&extent, whole);
                    let untiled = render(
                        &params,
                        &image,
                        Place {
                            input: bounds,
                            bounds,
                            output: whole,
                            scale,
                        },
                        &windowed(&stage_pixels, scaled[0], bounds),
                    )
                    .output;
                    for tile_size in TILE_GRIDS {
                        for tile in tiles(scaled, tile_size) {
                            let region = geometry.tile_region(&extent, tile, bounds);
                            let place = Place {
                                input: region,
                                bounds,
                                output: tile,
                                scale,
                            };
                            let input = windowed(&stage_pixels, scaled[0], region);
                            let tiled = render(&params, &image, place, &input).output;
                            assert!(
                                tiled == windowed(&untiled, scaled[0], tile),
                                "{name}, {what}, {size:?}, {fine:?}, scale {scale}, tile \
                                 {tile:?} of {tile_size:?}, its region {region:?} in {bounds:?}"
                            );
                            compared += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(compared > 1000, "{compared}");
}

/// Every tap of a tile's pixels lies in the tile's region: the untiled render, from the
/// bounds with every pixel outside the tile's region set to 10³⁰, gives the tile's
/// pixels as the clean untiled render does, bit for bit. Over three profiles, every
/// setting, two scales and the tile grids.
#[test]
fn a_tiles_pixels_read_only_its_region() {
    const POISON: [f32; 4] = [1e30; 4];
    let size = SIZES[0];
    let mut compared = 0;
    for (name, corrections) in slow_profiles() {
        let image = corrected_photo(size, &corrections);
        for (what, fine, scale_md, flags) in tiled_settings() {
            let params = fine_tuned(fine, scale_md, flags);
            let geometry = lens::geometry(&params, &image).unwrap();
            for scale in [1.0, 0.5] {
                let extent = stage(size, scale);
                let scaled = extent.scaled;
                let whole = [0, 0, scaled[0], scaled[1]];
                let bounds = geometry.input_region(&extent, whole);
                let place = Place {
                    input: bounds,
                    bounds,
                    output: whole,
                    scale,
                };
                let clean = noise(bounds[2] * bounds[3], 0xb0b);
                let untiled = render(&params, &image, place, &clean).output;
                for tile_size in TILE_GRIDS {
                    for tile in tiles(scaled, tile_size) {
                        let [rx, ry, rw, rh] = geometry.tile_region(&extent, tile, bounds);
                        let poisoned: Vec<[f32; 4]> = (0..bounds[3])
                            .flat_map(|j| (0..bounds[2]).map(move |i| (i, j)))
                            .zip(&clean)
                            .map(|((i, j), pixel)| {
                                let [x, y] = [bounds[0] + i, bounds[1] + j];
                                let inside =
                                    (rx..rx + rw).contains(&x) && (ry..ry + rh).contains(&y);
                                if inside { *pixel } else { POISON }
                            })
                            .collect();
                        let read = render(&params, &image, place, &poisoned).output;
                        assert!(
                            windowed(&read, scaled[0], tile) == windowed(&untiled, scaled[0], tile),
                            "{name}, {what}, scale {scale}, tile {tile:?} of {tile_size:?}: a tap \
                             outside its region [{rx}, {ry}, {rw}, {rh}]"
                        );
                        compared += 1;
                    }
                }
            }
        }
    }
    assert!(compared > 100, "{compared}");
}

/// Each slot's forward derivative, per pixel, against central differences of the
/// two-pass render on a smooth image, wherever every channel's taps lie inside the
/// bounds, so no position is clamped, and the step moves no distortion knot across the
/// pixel's radius, where the spline has a corner (the ILCE-6400's corners lie within 1e-3
/// of one at test 0145's stronger edit); and reverse mode, per pixel, each slot's forward
/// derivative summed over RGB, the weights it is given. Every correction on, and the warp
/// alone, test 0145's stronger edit.
#[test]
fn the_derivatives_are_finite_differences() {
    let gpu = gpu();
    let size = SIZES[0];
    let pixels: Vec<[f32; 4]> = (0..size[1])
        .flat_map(|y| {
            (0..size[0]).map(move |x| {
                let v = (0.21 * x as f32).sin() + (0.17 * y as f32).cos() + 2.0;
                [v, 0.5 * v, 2.0 - 0.3 * v, 1.0]
            })
        })
        .collect();
    let count = pixels.len();
    let place = Place::whole(size);
    // Each slot with a step that moves the positions or the gains by a few hundredths of
    // a pixel or of a percent: large against the f32 rounding of two renders, small
    // against the splines' segments.
    let slots = [
        ("cor_dist_ft", 1e-2),
        ("cor_vig_ft", 1e-2),
        ("cor_ca_r_ft", 0.1),
        ("cor_ca_b_ft", 0.1),
    ];
    let (base_fine, base_scale) = SETTINGS[1];
    let mut checked = 0;
    for (name, corrections) in slow_profiles() {
        // The manual vignette's gain, in the image `main` samples, under the distortion
        // and the vignetting: the slots whose totals the loss resolves. TCA's totals with
        // the gain lie within the wander of their finite differences with the step, about
        // 3% on the X-T3 (`docs/ports/lens.md`, Gradients), and its per-pixel derivatives
        // are the positions', which the rows before check.
        for (flags, vignette) in [
            (ALL, None),
            (modify_flags_of(DISTORTION | TCA), None),
            (
                modify_flags_of(DISTORTION | VIGNETTING),
                Some(MANUAL_VIGNETTE),
            ),
        ] {
            let image = corrected_photo(size, &corrections);
            let base = fine_tuned(base_fine, base_scale, flags);
            let base = vignette.map_or(base.clone(), |vignette| vignetted(&base, vignette));
            let committed = lens::commit(&base, &image).unwrap();
            let extent = stage(size, 1.0);
            let rendered = render(&base, &image, place, &pixels);
            let reverse = derivative(&gpu.backward, &rendered, &vec![[1.0, 1.0, 1.0, 0.0]; count]);
            for (slot, (parameter, step)) in slots.into_iter().enumerate() {
                let mut direction = [0.0; 4];
                direction[slot] = 1.0;
                let forward = derivative(&gpu.forward, &rendered, &vec![direction; count]);
                let moved = |delta: f32| {
                    let mut values = base.clone();
                    values.set(parameter, Value::Float(base.float(parameter) + delta));
                    render(&values, &image, place, &pixels).output
                };
                let (plus, minus) = (moved(step), moved(-step));
                let (mut analytic, mut numeric) = (0.0f64, 0.0f64);
                for k in 0..count {
                    let at = [k as u32 % size[0], k as u32 / size[0]];
                    let inside = (0..3).all(|c| {
                        let p = cpu_position(&committed, &extent, c, at);
                        (0..2).all(|axis| p[axis] > 3.0 && p[axis] < size[axis] as f32 - 4.0)
                    });
                    let radius = cpu_offset(&committed, &extent, at)[2];
                    let s = &committed.splines;
                    let knots_moved = &committed.tangents[slot].knots_dist;
                    let near_knot = (0..s.nc)
                        .any(|j| (radius - s.knots_dist[j]).abs() <= (knots_moved[j] * step).abs());
                    if !inside || near_knot {
                        continue;
                    }
                    checked += 1;
                    for c in 0..3 {
                        let difference = (plus[k][c] - minus[k][c]) / (2.0 * step);
                        assert!(
                            (forward[k][c] - difference).abs() < 5e-3 + 2e-2 * difference.abs(),
                            "{name}, flags {flags}, {vignette:?}, {parameter} at {at:?}, \
                             channel {c}: {} against {difference}",
                            forward[k][c]
                        );
                        analytic += f64::from(forward[k][c]);
                        numeric += f64::from(difference);
                    }
                    let summed = forward[k][0] + forward[k][1] + forward[k][2];
                    assert!(
                        (reverse[k][slot] - summed).abs() <= 1e-5 * (1.0 + summed.abs()),
                        "{name}, {parameter} at {at:?}: reverse {} against forward {summed}",
                        reverse[k][slot]
                    );
                }
                assert!(
                    (analytic - numeric).abs() <= 1e-2 * numeric.abs() + 1e-3,
                    "{name}, flags {flags}, {vignette:?}, {parameter}: {analytic} against {numeric}"
                );
                if slot == 1 && MODIFY_FLAG_BITS[flags as usize] & VIGNETTING == 0 {
                    // Without the vignetting, its fine-tune moves nothing.
                    assert!(forward.iter().all(|pixel| pixel[..3] == [0.0; 3]));
                }
            }
        }
    }
    assert!(checked > 10_000, "{checked}");
}

/// The engine plans both passes, binds the scratch between them as `prepare` says, and
/// runs the derivative entry points bound as `main`: its render and both modes equal
/// this file's, bit for bit, for every correction and the warp alone.
#[test]
fn the_engine_runs_both_passes_and_their_derivatives() {
    let gpu = gpu();
    let size = SIZES[1];
    let count = (size[0] * size[1]) as usize;
    let pixels = noise(size[0] * size[1], 0xe9);
    let image = fujifilm_photo(size, &x_t3());
    let (fine, scale_md) = SETTINGS[1];
    for (flags, vignette, passes) in [
        (ALL, None, ["vignette", "main"].as_slice()),
        (modify_flags_of(DISTORTION | TCA), None, &["main"]),
        // The manual vignette's gain with the warp alone runs the `vignette` pass too.
        (
            modify_flags_of(DISTORTION | TCA),
            Some(MANUAL_VIGNETTE),
            &["vignette", "main"],
        ),
    ] {
        let params = fine_tuned(fine, scale_md, flags);
        let params = vignette.map_or(params.clone(), |vignette| vignetted(&params, vignette));
        let input = GpuImage::upload(&gpu.context, size[0], size[1], &pixels).unwrap();
        let instances = [Instance {
            operation: &Lens,
            params: params.clone(),
            number: 0,
            second_slot: false,
        }];
        let plan = pipeline::plan(
            &instances,
            &image,
            input.desc(),
            Pipe::Export,
            &Limits::NONE,
        )
        .unwrap();
        let mut engine = pollster::block_on(Pipeline::new(&gpu.context, plan, input)).unwrap();
        engine.render(&gpu.context).unwrap();
        let output = engine.output().download(&gpu.context).unwrap();
        // An untiled export reads the bounds.
        let geometry = lens::geometry(&params, &image).unwrap();
        let whole = [0, 0, size[0], size[1]];
        let bounds = geometry.input_region(&stage(size, 1.0), whole);
        let place = Place {
            input: bounds,
            bounds,
            output: whole,
            scale: 1.0,
        };
        let rendered = render(&params, &image, place, &windowed(&pixels, size[0], bounds));
        assert_eq!(rendered.passes, passes);
        assert!(output == rendered.output, "flags {flags}: the render");
        let weights = noise(size[0] * size[1], 0x3a);
        let out = GpuImage::new(&gpu.context, size[0], size[1]);
        for (mode, kernel) in [
            (Derivative::Backward, &gpu.backward),
            (Derivative::ForwardDiff, &gpu.forward),
        ] {
            let given = GpuImage::upload(&gpu.context, size[0], size[1], &weights).unwrap();
            pollster::block_on(engine.derivative(&gpu.context, mode, &given, &out)).unwrap();
            let engines = out.download(&gpu.context).unwrap();
            assert_eq!(engines.len(), count);
            assert!(
                engines == derivative(kernel, &rendered, &weights),
                "flags {flags}: {mode:?}"
            );
        }
    }
}

/// The manual vignette's gain, the `vignette` pass with the positions kept: red, green
/// and blue times `1 + max(0, 2 · strength · S(ρ))`, alpha kept, then, with the
/// vignetting's flag, divided by its brightness, at every scale and from a buffer off the
/// stage's corner. Where the corrections copy, the only manual vignette method or the
/// corrections none, that pass alone writes the output; with the vignetting, `main`
/// follows at the identity's positions.
#[test]
fn the_manual_vignette_gains_each_pixel() {
    let size = SIZES[0];
    let image = fujifilm_photo(size, &x_t3());
    let vignetting = modify_flags_of(VIGNETTING);
    for setting in [MANUAL_VIGNETTE, [1.0, 0.0, 1.0], [0.25, 1.0, 0.2]] {
        let vignette = lens::ManualVignette {
            strength: setting[0],
            radius: setting[1],
            steepness: setting[2],
        };
        let spline = vignette.spline();
        for (name, params, passes) in [
            (
                "only manual vignette",
                only_vignette(setting),
                ["vignette"].as_slice(),
            ),
            (
                "the corrections none",
                vignetted(&fine_tuned([1.0; 4], 1.0, 0), setting),
                &["vignette"],
            ),
            (
                "the vignetting",
                vignetted(&fine_tuned([1.0; 4], 1.0, vignetting), setting),
                &["vignette", "main"],
            ),
        ] {
            let committed = lens::commit(&params, &image).unwrap();
            assert!(lens::geometry(&params, &image).is_none(), "{name}");
            for scale in [1.0, 0.5] {
                let [w, h] = stage(size, scale).scaled;
                let region = [3, 5, w - 7, h - 9];
                let place = Place {
                    input: region,
                    bounds: region,
                    output: region,
                    scale,
                };
                let pixels = noise(region[2] * region[3], 0x7b);
                let rendered = render(&params, &image, place, &pixels);
                assert_eq!(rendered.passes, passes, "{name}");
                let [w2, h2, r] = Uniforms::centre(scale, size);
                for (k, (out, pixel)) in rendered.output.iter().zip(&pixels).enumerate() {
                    let x = region[0] + k as u32 % region[2];
                    let y = region[1] + k as u32 / region[2];
                    let radius = (x as f32 - w2).hypot(y as f32 - h2);
                    let gain = 1.0 + vignette.gain(&spline, radius * r);
                    let sf = if committed.flags & VIGNETTING == 0 {
                        1.0
                    } else {
                        committed.splines.vignetting(r * radius).max(1e-4)
                    };
                    for c in 0..4 {
                        let gained = if c < 3 { gain * pixel[c] } else { pixel[c] };
                        let expected = gained / sf;
                        assert!(
                            (out[c] - expected).abs() <= 2e-6 * expected.abs().max(1.0),
                            "{name}, {setting:?}, scale {scale}, ({x}, {y}), channel {c}: {} \
                             against {expected}",
                            out[c]
                        );
                    }
                }
            }
        }
    }
}

/// The engine runs the only manual vignette method as its one pass, writing the output,
/// and its derivative entry points, bound as that pass, give 0: no slot moves the gain.
#[test]
fn the_engine_runs_the_gain_alone_with_no_derivative() {
    let gpu = gpu();
    let size = SIZES[1];
    let pixels = noise(size[0] * size[1], 0x5c);
    let image = fujifilm_photo(size, &x_t3());
    for params in [
        only_vignette(MANUAL_VIGNETTE),
        vignetted(&fine_tuned([1.0; 4], 1.0, 0), MANUAL_VIGNETTE),
    ] {
        let input = GpuImage::upload(&gpu.context, size[0], size[1], &pixels).unwrap();
        let instances = [Instance {
            operation: &Lens,
            params: params.clone(),
            number: 0,
            second_slot: false,
        }];
        let plan = pipeline::plan(
            &instances,
            &image,
            input.desc(),
            Pipe::Export,
            &Limits::NONE,
        )
        .unwrap();
        let mut engine = pollster::block_on(Pipeline::new(&gpu.context, plan, input)).unwrap();
        engine.render(&gpu.context).unwrap();
        let output = engine.output().download(&gpu.context).unwrap();
        let rendered = render(&params, &image, Place::whole(size), &pixels);
        assert_eq!(rendered.passes, ["vignette"]);
        assert!(output == rendered.output, "the render");
        assert!(output != pixels, "the gain");
        let weights = noise(size[0] * size[1], 0x3a);
        let out = GpuImage::new(&gpu.context, size[0], size[1]);
        for mode in [Derivative::Backward, Derivative::ForwardDiff] {
            let given = GpuImage::upload(&gpu.context, size[0], size[1], &weights).unwrap();
            pollster::block_on(engine.derivative(&gpu.context, mode, &given, &out)).unwrap();
            let derivatives = out.download(&gpu.context).unwrap();
            assert!(
                derivatives.iter().all(|pixel| *pixel == [0.0; 4]),
                "{mode:?}"
            );
        }
    }
}

/// At the identity, the corrections none, the fine-tunes 0 without vignetting, the
/// Pixel 4a's warp at darktable's defaults, or only manual vignette at strength 0, the
/// operation plans as if it were not there: the same passes, bindings, buffers and keys
/// before a quarter turn, in every pipe.
#[test]
fn an_identity_leaves_the_plan() {
    let size = SIZES[0];
    let fujifilm = fujifilm_photo(size, &x_t3());
    let pixel_4a = corrected_photo(size, &LensCorrection::Dng(pixel_4a()));
    let input = ImageDesc::rgba(size[0], size[1]);
    let mut turn = ParamValues::new();
    // `rotate_cw_90`.
    turn.set("orientation", Value::Choice(6));
    let flip = Instance {
        operation: &Flip,
        params: turn,
        number: 0,
        second_slot: false,
    };
    for (image, identity) in [
        (&fujifilm, fine_tuned([1.5, 0.5, 2.0, 0.5], 1.05, 0)),
        (
            &fujifilm,
            fine_tuned([0.0; 4], 1.0, modify_flags_of(DISTORTION | TCA)),
        ),
        (&pixel_4a, fine_tuned([1.0; 4], 1.0, ALL)),
        (&pixel_4a, fine_tuned([2.0; 4], 1.0, ALL)),
        (&fujifilm, only_vignette([0.0, 0.3, 0.7])),
    ] {
        let with = [
            Instance {
                operation: &Lens,
                params: identity,
                number: 0,
                second_slot: false,
            },
            flip.clone(),
        ];
        for pipe in [
            Pipe::Export,
            Pipe::Viewport {
                width: 40,
                height: 30,
            },
        ] {
            let plan = |instances: &[Instance]| {
                let plan = pipeline::plan(instances, image, input, pipe, &Limits::NONE).unwrap();
                format!("{plan:?}")
            };
            assert_eq!(plan(&with), plan(std::slice::from_ref(&flip)), "{pipe:?}");
        }
    }
}
