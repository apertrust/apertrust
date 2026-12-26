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

//! The Lensfun method's passes, `lensfun_vignette` and `lensfun_main`, on a GPU adapter
//! (`docs/ports/lens-lensfun.md`, Tests): each channel samples where
//! `apertrust-lensfun`'s `ApplySubpixelGeometryDistortion` says, each pixel is multiplied
//! by its `ApplyColorModification` factor after the manual vignette's gain, a tiled
//! render equals the untiled one bit for bit and a tile's pixels read nothing outside its
//! region, where darktable copies only the manual vignette's gain is left, the output is
//! finite for zero, negative and very bright input, and the engine runs both passes with
//! derivatives of 0. Over the tests' lenses (`LENSFUN_LENSES`), odd sizes and a
//! 6000 × 4000 frame, two image scales, two pipe scales and tile grids off the
//! workgroup's.

use apertrust_op_lens::lensfun::{self as lf, pipe_size};
use apertrust_op_lens::testing::{LENSFUN_LENSES, LensfunLens, lensfun_params};

use super::*;

/// The lensfun database's commit of `params` on `image`.
fn committed(params: &ParamValues, image: &ImageContext) -> lf::Committed {
    lf::commit(lf::database().unwrap(), params, image)
}

/// The Lensfun method for `lens` with the image scale `scale` and the corrections
/// `flags`.
fn lensfun(lens: &LensfunLens, scale: f32, flags: u32) -> ParamValues {
    lensfun_params(
        lens,
        &[
            ("scale", Value::Float(scale)),
            ("modify_flags", Value::Choice(modify_flags_of(flags))),
        ],
    )
}

/// The lenses whose devignetting is on.
fn devignetting_lenses() -> impl Iterator<Item = &'static LensfunLens> {
    LENSFUN_LENSES.iter().filter(|lens| {
        let params = lensfun(lens, 1.0, VIGNETTING);
        let image = ImageContext::full(97, 63);
        let (modifier, _) = committed(&params, &image)
            .modifier([97.0, 63.0], false)
            .unwrap();
        !modifier.colour_maps().is_empty()
    })
}

/// Output regions of a stage of `size` pixels: off the corner for the small photos; on
/// the 6000 × 4000 frame, small ones at its corner, its centre and its far edge, where
/// lensfun's coordinates are largest.
fn regions([w, h]: [u32; 2]) -> Vec<[u32; 4]> {
    if w < 1000 {
        vec![[w / 5, h / 6, w / 2, h / 2]]
    } else {
        vec![
            [0, 0, 48, 40],
            [w / 2 - 20, h / 2 - 17, 48, 40],
            [w - 48, h - 40, 48, 40],
        ]
    }
}

/// Photos the positions take: the two odd sizes, and a 6000 × 4000 frame.
const POSITION_SIZES: [[u32; 2]; 3] = [SIZES[0], SIZES[1], [6000, 4000]];

/// Through bicubic taps, which reproduce a linear function, a coordinate image gives the
/// position each channel samples wherever its taps lie inside the bounds and no position
/// is clamped: each channel's is lensfun's `ApplySubpixelGeometryDistortion` at the
/// pipe's size, distortion and TCA on, devignetting off so `lensfun_main` reads the
/// input. The coordinates are relative to the bounds' corner, so a 6000-pixel frame keeps
/// f32's precision. Over every lens, image scales 1 and 1.1, pipe scales 1 and 0.5, the
/// input either the bounds or the whole stage.
#[test]
fn the_kernels_positions_are_lensfuns() {
    let mut checked = 0;
    let mut worst = 0.0f32;
    for lens in &LENSFUN_LENSES {
        for size in POSITION_SIZES {
            let image = ImageContext::full(size[0], size[1]);
            for image_scale in [1.0, 1.1] {
                let params = lensfun(lens, image_scale, DISTORTION | TCA);
                let committed = committed(&params, &image);
                let geometry = lens::Lens
                    .geometry(&params, &image)
                    .unwrap_or_else(|| panic!("{}: maps", lens.name));
                for scale in [1.0, 0.5] {
                    let extent = stage(size, scale);
                    let scaled = extent.scaled;
                    let (modifier, _) = committed.modifier(pipe_size(scale, size), false).unwrap();
                    for output in regions(scaled) {
                        let bounds = geometry.input_region(&extent, output);
                        let inputs = if size[0] < 1000 {
                            vec![bounds, [0, 0, scaled[0], scaled[1]]]
                        } else {
                            vec![bounds]
                        };
                        for input in inputs {
                            let place = Place {
                                input,
                                bounds,
                                output,
                                scale,
                            };
                            let relative = |value: fn(u32, u32) -> f32, origin: f32| {
                                coordinates(input, value)
                                    .into_iter()
                                    .map(|[v, _, _, a]| {
                                        let v = v - origin;
                                        [v, v, v, a]
                                    })
                                    .collect::<Vec<_>>()
                            };
                            let xs = render(
                                &params,
                                &image,
                                place,
                                &relative(|x, _| x as f32, bounds[0] as f32),
                            );
                            assert_eq!(xs.passes, ["lensfun_main"]);
                            let xs = xs.output;
                            let ys = render(
                                &params,
                                &image,
                                place,
                                &relative(|_, y| y as f32, bounds[1] as f32),
                            )
                            .output;
                            for k in 0..xs.len() {
                                let at = [
                                    output[0] + k as u32 % output[2],
                                    output[1] + k as u32 / output[2],
                                ];
                                let positions = modifier
                                    .apply_subpixel_geometry_distortion(at[0] as f32, at[1] as f32)
                                    .unwrap();
                                for (c, position) in positions.iter().enumerate() {
                                    let cpu = [
                                        position[0] - bounds[0] as f32,
                                        position[1] - bounds[1] as f32,
                                    ];
                                    let inside = (0..2).all(|axis| {
                                        (1.01..bounds[axis + 2] as f32 - 3.01).contains(&cpu[axis])
                                    });
                                    if !inside {
                                        continue;
                                    }
                                    checked += 1;
                                    let gpu = [xs[k][c], ys[k][c]];
                                    for axis in 0..2 {
                                        let off = (gpu[axis] - cpu[axis]).abs();
                                        worst = worst.max(off);
                                        assert!(
                                            off < 2e-3,
                                            "{}, {size:?}, image scale {image_scale}, scale \
                                             {scale}, input {input:?}, pixel {at:?}, channel \
                                             {c}: {gpu:?} against {cpu:?}",
                                            lens.name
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
    eprintln!("positions: {checked} checked, worst {worst} pixels");
    assert!(checked > 100_000, "{checked}");
}

/// `lensfun_vignette` alone, devignetting on and the warp off: each pixel's red, green and
/// blue times 1 + the manual vignette's gain, then times lensfun's factor at its position,
/// `ApplyColorModification` of 0.5 doubled, as darktable asks for it; alpha kept bit for
/// bit. From a buffer off the stage's corner, at pipe scales 1 and 0.5, with the manual
/// vignette off and on, over every lens that devignettes.
#[test]
fn the_devignetting_factors_are_lensfuns() {
    let mut checked = 0;
    let mut worst = 0.0f32;
    for lens in devignetting_lenses() {
        for size in [SIZES[0], [6000, 4000]] {
            let image = ImageContext::full(size[0], size[1]);
            for vignette in [None, Some(MANUAL_VIGNETTE)] {
                let params = lensfun(lens, 1.0, VIGNETTING);
                let params = vignette.map_or(params.clone(), |v| vignetted(&params, v));
                assert!(lens::Lens.geometry(&params, &image).is_none());
                let manual = vignette.map(|[strength, radius, steepness]| lens::ManualVignette {
                    strength,
                    radius,
                    steepness,
                });
                for scale in [1.0, 0.5] {
                    let [w, h] = stage(size, scale).scaled;
                    let region = if size[0] < 1000 {
                        [3, 5, w - 7, h - 9]
                    } else {
                        [w - 61, 7, 53, 45]
                    };
                    let place = Place {
                        input: region,
                        bounds: region,
                        output: region,
                        scale,
                    };
                    let pixels = noise(region[2] * region[3], 0x1f);
                    let rendered = render(&params, &image, place, &pixels);
                    assert_eq!(rendered.passes, ["lensfun_vignette"], "{}", lens.name);
                    let (modifier, _) = committed(&params, &image)
                        .modifier(pipe_size(scale, size), false)
                        .unwrap();
                    let [w2, h2, r] = Uniforms::centre(scale, size);
                    for (k, (out, pixel)) in rendered.output.iter().zip(&pixels).enumerate() {
                        let x = region[0] + k as u32 % region[2];
                        let y = region[1] + k as u32 / region[2];
                        let factor = modifier
                            .apply_color_modification(x as f32, y as f32, [0.5; 3])
                            .unwrap()
                            .map(|half| 2.0 * half);
                        let gain = manual.map_or(1.0, |manual| {
                            let radius = (x as f32 - w2).hypot(y as f32 - h2);
                            1.0 + manual.gain(&manual.spline(), radius * r)
                        });
                        for c in 0..3 {
                            let expected = gain * pixel[c] * factor[c];
                            let off = (out[c] - expected).abs() / expected.abs().max(1.0);
                            worst = worst.max(off);
                            assert!(
                                off <= 1e-6,
                                "{}, {size:?}, {vignette:?}, scale {scale}, ({x}, {y}), channel \
                                 {c}: {} against {expected}",
                                lens.name,
                                out[c]
                            );
                            checked += 1;
                        }
                        assert_eq!(out[3].to_bits(), pixel[3].to_bits());
                    }
                }
            }
        }
    }
    eprintln!("factors: {checked} checked, worst {worst} relative");
    assert!(checked > 10_000, "{checked}");
}

/// A lens whose vignetting polynomial falls below 0 at the frame's corners: at 24 mm and
/// f/4.5, c ≈ −0.044 at the half-diagonal.
const NEGATIVE_DEVIGNETTING: LensfunLens = LensfunLens {
    name: "the RF 24-50mm at 24 mm and f/4.5",
    camera: "Canon EOS R",
    lens: "Canon RF 24-50mm F4.5-6.3 IS STM",
    focal: 24.0,
    aperture: 4.5,
    distance: 1000.0,
    target_geom: 1,
};

/// Where the vignetting polynomial is negative, the factor is 0, as lensfun clamps each
/// corrected pixel below at 0 and darktable doubles a corrected 0.5, never a negative
/// gain that would turn the photo's values negative.
#[test]
fn a_negative_devignetting_factor_is_zero() {
    let lens = &NEGATIVE_DEVIGNETTING;
    let size = [6000, 4000];
    let image = ImageContext::full(size[0], size[1]);
    let params = lensfun(lens, 1.0, VIGNETTING);
    let region = [0, 0, 48, 40];
    let place = Place {
        input: region,
        bounds: region,
        output: region,
        scale: 1.0,
    };
    let pixels = noise(region[2] * region[3], 0x2b);
    let rendered = render(&params, &image, place, &pixels);
    let (modifier, _) = committed(&params, &image)
        .modifier(pipe_size(1.0, size), false)
        .unwrap();
    let mut zeros = 0;
    for (k, (out, pixel)) in rendered.output.iter().zip(&pixels).enumerate() {
        let x = region[0] + k as u32 % region[2];
        let y = region[1] + k as u32 / region[2];
        let factor = modifier
            .apply_color_modification(x as f32, y as f32, [0.5; 3])
            .unwrap()
            .map(|half| 2.0 * half);
        for c in 0..3 {
            let expected = pixel[c] * factor[c];
            assert!(
                (out[c] - expected).abs() <= 1e-6 * expected.abs().max(1.0),
                "({x}, {y}), channel {c}: {} against {expected}",
                out[c]
            );
            zeros += usize::from(factor[c] == 0.0);
        }
    }
    assert!(
        zeros > 0,
        "no factor clamped: the case does not test the clamp"
    );
}

/// The settings the tile tests take: every correction, so `lensfun_main` reads
/// `lensfun_vignette`'s scratch where the lens devignettes, and the warp alone, reading
/// the input.
const TILED_FLAGS: [(&str, u32); 2] = [
    ("every correction", ALL_BITS),
    ("the warp alone", DISTORTION | TCA),
];

/// Every correction's bits, distortion, TCA and vignetting.
const ALL_BITS: u32 = DISTORTION | TCA | VIGNETTING;

/// Each tile's render, both passes from its region of the input, which the geometry
/// gives with the bounds in hand, equals the untiled render's window bit for bit: every
/// position and factor comes from absolute coordinates. Over every lens, both sizes, the
/// two settings, two pipe scales and tile grids off the workgroup's.
#[test]
fn a_tiled_render_equals_the_untiled_one() {
    let mut compared = 0;
    for lens in &LENSFUN_LENSES {
        for size in SIZES {
            let image = ImageContext::full(size[0], size[1]);
            for (what, flags) in TILED_FLAGS {
                let params = lensfun(lens, 1.1, flags);
                let geometry = lens::Lens.geometry(&params, &image).unwrap();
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
                                "{}, {what}, {size:?}, scale {scale}, tile {tile:?} of \
                                 {tile_size:?}, its region {region:?} in {bounds:?}",
                                lens.name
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
/// bounds with every pixel outside the tile's region set to 10³⁰, gives the tile's pixels
/// as the clean untiled render does, bit for bit. Over three lenses, both settings, two
/// pipe scales and the tile grids.
#[test]
fn a_tiles_pixels_read_only_its_region() {
    const POISON: [f32; 4] = [1e30; 4];
    let size = SIZES[0];
    let image = ImageContext::full(size[0], size[1]);
    let mut compared = 0;
    for lens in [&LENSFUN_LENSES[1], &LENSFUN_LENSES[4], &LENSFUN_LENSES[7]] {
        for (what, flags) in TILED_FLAGS {
            let params = lensfun(lens, 1.0, flags);
            let geometry = lens::Lens.geometry(&params, &image).unwrap();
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
                            "{}, {what}, scale {scale}, tile {tile:?} of {tile_size:?}: a tap \
                             outside its region [{rx}, {ry}, {rw}, {rh}]",
                            lens.name
                        );
                        compared += 1;
                    }
                }
            }
        }
    }
    assert!(compared > 100, "{compared}");
}

/// Where darktable copies, with no camera, so no crop factor, the input is left as it
/// is, and with the manual vignette on only its gain is applied, bit for bit as the only
/// manual vignette method applies it.
#[test]
fn where_darktable_copies_only_the_manual_vignette_is_left() {
    let size = SIZES[1];
    let image = ImageContext::full(size[0], size[1]);
    let pixels = noise(size[0] * size[1], 0xc0);
    let mut no_camera = lensfun_params(&LENSFUN_LENSES[7], &[]);
    no_camera.set("camera", Value::Text(String::new()));
    let no_camera = lens::SCHEMA.resolve(&no_camera).unwrap();
    assert!(committed(&no_camera, &image).copies());
    let copied = render(&no_camera, &image, Place::whole(size), &pixels);
    assert!(copied.passes.is_empty());
    assert!(copied.output == pixels);
    let gained = render(
        &vignetted(&no_camera, MANUAL_VIGNETTE),
        &image,
        Place::whole(size),
        &pixels,
    );
    assert_eq!(gained.passes, ["lensfun_vignette"]);
    let only = render(
        &only_vignette(MANUAL_VIGNETTE),
        &image,
        Place::whole(size),
        &pixels,
    );
    assert_eq!(only.passes, ["vignette"]);
    assert!(gained.output == only.output);
    assert!(gained.output != pixels);
}

/// Zero, negative and very bright values, every correction on, at image scales 0.5 and
/// 2, give a finite output and derivatives of 0 in both modes; a negative value
/// devignetted stays negative where it is not resampled.
#[test]
fn finite_for_zero_negative_and_bright_input() {
    let gpu = gpu();
    let size = SIZES[0];
    let image = ImageContext::full(size[0], size[1]);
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
    for lens in &LENSFUN_LENSES {
        for scale in [0.5, 2.0] {
            let params = vignetted(&lensfun(lens, scale, ALL_BITS), MANUAL_VIGNETTE);
            let rendered = render(&params, &image, Place::whole(size), &pixels);
            assert_eq!(rendered.passes, ["lensfun_vignette", "lensfun_main"]);
            assert!(
                rendered.output.iter().flatten().all(|v| v.is_finite()),
                "{}, scale {scale}: output not finite",
                lens.name
            );
            for kernel in [&gpu.backward, &gpu.forward] {
                let derivative = derivative(kernel, &rendered, &ones);
                assert!(
                    derivative.iter().all(|pixel| *pixel == [0.0; 4]),
                    "{}, scale {scale}: a derivative",
                    lens.name
                );
            }
        }
        // Devignetting alone keeps a negative value's sign.
        let params = lensfun(lens, 1.0, VIGNETTING);
        let rendered = render(&params, &image, Place::whole(size), &pixels);
        for (out, pixel) in rendered.output.iter().zip(&pixels) {
            for c in 0..3 {
                assert!(out[c].is_finite(), "{}", lens.name);
                assert!(pixel[c] >= 0.0 || out[c] <= 0.0, "{}", lens.name);
            }
        }
    }
}

/// The engine plans both passes, binds the scratch between them as `prepare` says, and
/// runs the derivative entry points bound as `lensfun_main`: its render equals this
/// file's bit for bit, and both modes give 0, no slot being a Lensfun parameter.
#[test]
fn the_engine_runs_both_passes_with_derivatives_of_zero() {
    let gpu = gpu();
    let size = SIZES[1];
    let pixels = noise(size[0] * size[1], 0xe9);
    let image = ImageContext::full(size[0], size[1]);
    let lumix = &LENSFUN_LENSES[7];
    let g12 = &LENSFUN_LENSES[4];
    for (params, passes) in [
        (
            lensfun(lumix, 1.0, ALL_BITS),
            ["lensfun_vignette", "lensfun_main"].as_slice(),
        ),
        (lensfun(lumix, 1.1, DISTORTION | TCA), &["lensfun_main"]),
        (lensfun(g12, 1.0, ALL_BITS), &["lensfun_main"]),
        (lensfun(lumix, 1.0, VIGNETTING), &["lensfun_vignette"]),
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
        let whole = [0, 0, size[0], size[1]];
        let bounds = lens::Lens
            .geometry(&params, &image)
            .map_or(whole, |geometry| {
                geometry.input_region(&stage(size, 1.0), whole)
            });
        let place = Place {
            input: bounds,
            bounds,
            output: whole,
            scale: 1.0,
        };
        let rendered = render(&params, &image, place, &windowed(&pixels, size[0], bounds));
        assert_eq!(rendered.passes, passes);
        assert!(output == rendered.output, "{passes:?}: the render");
        assert!(output != pixels, "{passes:?}: the correction");
        let weights = noise(size[0] * size[1], 0x3a);
        let out = GpuImage::new(&gpu.context, size[0], size[1]);
        for mode in [Derivative::Backward, Derivative::ForwardDiff] {
            let given = GpuImage::upload(&gpu.context, size[0], size[1], &weights).unwrap();
            pollster::block_on(engine.derivative(&gpu.context, mode, &given, &out)).unwrap();
            let derivatives = out.download(&gpu.context).unwrap();
            assert!(
                derivatives.iter().all(|pixel| *pixel == [0.0; 4]),
                "{passes:?}: {mode:?}"
            );
        }
    }
}
