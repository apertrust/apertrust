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
use crate::display_colour::Lut;
use apertrust_engine::gpu::GpuContext;
use apertrust_engine::view::{View as ViewOf, ViewScale, place};

#[test]
fn the_shader_is_valid_wgsl() {
    let module = naga::front::wgsl::parse_str(SHADER).expect("it parses");
    naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::default(),
    )
    .validate(&module)
    .expect("it validates");
}

#[test]
fn the_view_matches_the_shader_s_layout() {
    let module = naga::front::wgsl::parse_str(SHADER).expect("it parses");
    let (_, view) = module
        .types
        .iter()
        .find(|(_, ty)| ty.name.as_deref() == Some("View"))
        .expect("the shader's View");
    let naga::TypeInner::Struct { members, span } = &view.inner else {
        panic!("View is a struct");
    };
    let offsets: Vec<(&str, u32)> = members
        .iter()
        .map(|m| (m.name.as_deref().unwrap_or_default(), m.offset))
        .collect();
    assert_eq!(
        offsets,
        [
            ("matrix", std::mem::offset_of!(View, matrix) as u32),
            ("origin", std::mem::offset_of!(View, origin) as u32),
            ("shown", std::mem::offset_of!(View, shown) as u32),
            ("size", std::mem::offset_of!(View, size) as u32),
            ("source", std::mem::offset_of!(View, source) as u32),
            ("sampling", std::mem::offset_of!(View, sampling) as u32),
            ("decode", std::mem::offset_of!(View, decode) as u32),
            ("convert", std::mem::offset_of!(View, convert) as u32),
            ("highlights", std::mem::offset_of!(View, highlights) as u32),
            ("shadows", std::mem::offset_of!(View, shadows) as u32),
            ("gamut", std::mem::offset_of!(View, gamut) as u32),
            ("alpha", std::mem::offset_of!(View, alpha) as u32),
            ("fill", std::mem::offset_of!(View, fill) as u32),
            (
                "highlight_colour",
                std::mem::offset_of!(View, highlight_colour) as u32
            ),
            (
                "shadow_colour",
                std::mem::offset_of!(View, shadow_colour) as u32
            ),
            (
                "gamut_colour",
                std::mem::offset_of!(View, gamut_colour) as u32
            ),
            ("outline", std::mem::offset_of!(View, outline) as u32),
        ]
    );
    assert_eq!(*span as usize, size_of::<View>());
}

/// The test's GPU, hardware or software.
fn gpu() -> GpuContext {
    pollster::block_on(GpuContext::new(&Default::default()))
        .expect("a GPU adapter, hardware or software")
}

/// A frame drawn in a test: its buffer and size, the area's corner and size in the
/// target, and how it maps there; or, `held`, a frame fading out drawn from its copy at an
/// alpha, its buffer unread.
struct Drawn {
    buffer: wgpu::Buffer,
    held: Option<(Held, f32)>,
    size: [u32; 2],
    origin: [i32; 2],
    shown: [u32; 2],
    view: Shown,
    conversion: Conversion,
    clipping: Clipping,
}

/// A frame of `size` whose pixels `pixel` gives, uploaded.
fn frame(gpu: &GpuContext, size: [u32; 2], pixel: impl Fn(u32, u32) -> [f32; 4]) -> wgpu::Buffer {
    let pixels: Vec<[f32; 4]> = (0..size[1])
        .flat_map(|y| (0..size[0]).map(move |x| (x, y)))
        .map(|(x, y)| pixel(x, y))
        .collect();
    wgpu::util::DeviceExt::create_buffer_init(
        &gpu.device,
        &wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&pixels),
            usage: wgpu::BufferUsages::STORAGE,
        },
    )
}

/// Draws each of `draws` in order into a target of `target` pixels of `format` cleared
/// to black, as egui's pass does: every one prepared, then each drawn with the
/// callback's viewport. Returns each row's bytes, padded rows cut.
fn render_all(
    gpu: &GpuContext,
    format: wgpu::TextureFormat,
    target: [u32; 2],
    draws: &[Drawn],
) -> Vec<u8> {
    let texture = target_texture(gpu, format, target);
    let mut resources = Resources::new(&gpu.device, format);
    render_with(gpu, &mut resources, &texture, draws)
}

/// A target of `target` pixels of `format` to draw into and read back.
fn target_texture(
    gpu: &GpuContext,
    format: wgpu::TextureFormat,
    target: [u32; 2],
) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: target[0],
            height: target[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// [`render_all`] into `texture`, cleared first, with `resources`, which may have drawn
/// before.
fn render_with(
    gpu: &GpuContext,
    resources: &mut Resources,
    texture: &wgpu::Texture,
    draws: &[Drawn],
) -> Vec<u8> {
    let (device, queue) = (&gpu.device, &gpu.queue);
    let target = [texture.width(), texture.height()];
    let format = texture.format();
    let mut encoder = device.create_command_encoder(&Default::default());
    for drawn in draws {
        let (source, alpha) = match &drawn.held {
            Some((held, alpha)) => (Source::Held(held.clone()), *alpha),
            None => (Source::Frame(drawn.buffer.clone()), 1.0),
        };
        let photo = Photo {
            source,
            origin: drawn.origin,
            shown: drawn.shown,
            size: drawn.size,
            view: drawn.view,
            conversion: drawn.conversion,
            clipping: drawn.clipping,
            alpha,
        };
        match &photo.source {
            Source::Frame(buffer) => resources.prepare(device, queue, &photo, buffer),
            Source::Held(held) => resources.prepare_held(device, queue, &mut encoder, &photo, held),
        }
    }
    {
        let view = texture.create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for drawn in draws {
            let [x, y] = drawn.origin.map(|v| v as f32);
            let [w, h] = drawn.shown.map(|v| v as f32);
            pass.set_viewport(x, y, w, h, 0.0, 1.0);
            match &drawn.held {
                Some((held, _)) => {
                    held.submitted();
                    if let Some(made) = &held.lock().made {
                        resources.draw_held(&mut pass, made);
                    }
                }
                None => resources.draw(&mut pass, &drawn.buffer),
            }
        }
    }
    let texel = format.block_copy_size(None).expect("a colour format");
    let row = (target[0] * texel).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * target[1]),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        texture.size(),
    );
    gpu.submit([encoder.finish()]);
    readback.map_async(wgpu::MapMode::Read, .., |result| result.expect("it maps"));
    gpu.wait().expect("the GPU finishes");
    let mapped = readback.get_mapped_range(..).expect("it is mapped");
    mapped
        .chunks(row as usize)
        .flat_map(|line| line[..(target[0] * texel) as usize].to_vec())
        .collect()
}

/// The 12×10 target's pixels as 8 bits, `draws` drawn into it.
fn render_unorm(format: wgpu::TextureFormat, draws: &[Drawn], gpu: &GpuContext) -> Vec<[u8; 4]> {
    render_all(gpu, format, [12, 10], draws)
        .chunks(4)
        .map(|p| [p[0], p[1], p[2], p[3]])
        .collect()
}

/// Draws a frame of `size` whose pixels `pixel` gives at (3, 2) of a 12×10 target, its
/// area `shown` physical pixels, mapped there by `view`, and reads every pixel back.
fn render_frame(
    format: wgpu::TextureFormat,
    size: [u32; 2],
    shown: [u32; 2],
    view: Shown,
    pixel: impl Fn(u32, u32) -> [f32; 4],
) -> Vec<[u8; 4]> {
    render_shown(format, size, shown, view, Clipping::default(), pixel)
}

/// [`render_frame`], what clips marked as `clipping` has it.
fn render_shown(
    format: wgpu::TextureFormat,
    size: [u32; 2],
    shown: [u32; 2],
    view: Shown,
    clipping: Clipping,
    pixel: impl Fn(u32, u32) -> [f32; 4],
) -> Vec<[u8; 4]> {
    let gpu = gpu();
    let buffer = frame(&gpu, size, pixel);
    let drawn = Drawn {
        buffer,
        held: None,
        size,
        origin: [3, 2],
        shown,
        view,
        conversion: None,
        clipping,
    };
    render_unorm(format, &[drawn], &gpu)
}

/// A frame of `size` shown stretched to `shown`, as one rendered for another size.
fn stretched(size: [u32; 2], shown: [u32; 2]) -> Shown {
    Shown {
        source: [0.0, 0.0],
        scale: [0, 1].map(|axis| shown[axis] as f32 / size[axis] as f32),
        filter: Filter::Smooth,
        moved: None,
        outline: None,
    }
}

/// A frame drawn one frame pixel per physical pixel from `source`.
fn exact(source: [f32; 2]) -> Shown {
    Shown {
        source,
        scale: [1.0, 1.0],
        filter: Filter::Exact,
        moved: None,
        outline: None,
    }
}

/// A 5×4 ramp, x across in red and y down in green. No channel falls on a half 8-bit
/// step, which a GPU may round either way.
fn ramp(x: u32, y: u32) -> [f32; 4] {
    [x as f32 / 9.0, y as f32 / 9.0, 0.25, 1.0]
}

fn unorm(v: f32) -> u8 {
    (v * 255.0).round() as u8
}

/// Each pixel of the 12×10 target is `inside`'s colour within `area`, x and y ranges,
/// else black.
fn assert_target(
    target: &[[u8; 4]],
    area: (std::ops::Range<usize>, std::ops::Range<usize>),
    inside: impl Fn(usize, usize) -> [u8; 4],
) {
    for y in 0..10 {
        for x in 0..12 {
            let expected = if area.0.contains(&x) && area.1.contains(&y) {
                inside(x, y)
            } else {
                [0, 0, 0, 255]
            };
            assert_eq!(target[y * 12 + x], expected, "({x}, {y})");
        }
    }
}

#[test]
fn a_frame_rendered_for_another_size_fills_the_size_it_is_shown_at() {
    let red = [0.75, 0.25, 0.4, 1.0];
    let view = stretched([5, 4], [8, 7]);
    let target = render_frame(
        wgpu::TextureFormat::Rgba8Unorm,
        [5, 4],
        [8, 7],
        view,
        |_, _| red,
    );
    let colour = [unorm(red[0]), unorm(red[1]), unorm(red[2]), 255];
    assert_target(&target, (3..11, 2..9), |_, _| colour);
}

#[test]
fn a_frame_shown_larger_keeps_its_edges_and_its_order() {
    // A ramp along x, the same down each column, 5 pixels wide shown 9 wide.
    let ramp = |x: u32, _| [x as f32 / 4.0, 0.0, 0.0, 1.0];
    let view = stretched([5, 4], [9, 4]);
    let target = render_frame(wgpu::TextureFormat::Rgba8Unorm, [5, 4], [9, 4], view, ramp);
    for y in 2..6 {
        let row: Vec<u8> = (3..12).map(|x| target[y * 12 + x][0]).collect();
        // The edges are the frame's own first and last pixels, not leaning inwards.
        assert_eq!(row[0], unorm(0.0), "row {y}: {row:?}");
        assert_eq!(row[8], unorm(1.0), "row {y}: {row:?}");
        assert!(row.windows(2).all(|w| w[0] <= w[1]), "row {y}: {row:?}");
    }
}

#[test]
fn exact_still_reads_one_pixel_per_pixel() {
    let view = exact([0.0, 0.0]);
    let target = render_frame(wgpu::TextureFormat::Rgba8Unorm, [5, 4], [5, 4], view, ramp);
    assert_target(&target, (3..8, 2..6), |x, y| {
        let [r, g, b, _] = ramp(x as u32 - 3, y as u32 - 2);
        [unorm(r), unorm(g), unorm(b), 255]
    });
}

#[test]
fn at_one_to_one_each_physical_pixel_reads_its_own_frame_pixel() {
    // An 8×6 frame whose pixel (2, 1) is under the area's corner: the area shows 5×4
    // of it, each pixel its own.
    let value = |x: u32, y: u32| [x as f32 / 9.0, y as f32 / 9.0, 0.25, 1.0];
    let view = exact([2.0, 1.0]);
    let target = render_frame(wgpu::TextureFormat::Rgba8Unorm, [8, 6], [5, 4], view, value);
    assert_target(&target, (3..8, 2..6), |x, y| {
        let [r, g, b, _] = value(x as u32 - 3 + 2, y as u32 - 2 + 1);
        [unorm(r), unorm(g), unorm(b), 255]
    });
}

#[test]
fn from_200_percent_each_frame_pixel_is_a_square() {
    // At 3×, from frame pixel (1, 1): every 3×3 block of the 9×6 area is one texel.
    let value = |x: u32, y: u32| [(x + 4 * y) as f32 * 8.0 / 255.0, 0.0, 0.4, 1.0];
    let view = Shown {
        source: [1.0, 1.0],
        scale: [3.0, 3.0],
        filter: Filter::Nearest,
        moved: None,
        outline: None,
    };
    let target = render_frame(wgpu::TextureFormat::Rgba8Unorm, [4, 4], [9, 6], view, value);
    assert_target(&target, (3..12, 2..8), |x, y| {
        let (fx, fy) = (1 + (x as u32 - 3) / 3, 1 + (y as u32 - 2) / 3);
        [unorm(value(fx, fy)[0]), 0, unorm(0.4), 255]
    });
}

#[test]
fn between_100_and_200_percent_it_is_smooth() {
    // A ramp along x at 1.5×: values between the frame's, rising, not repeated in
    // squares.
    let ramp = |x: u32, _| [x as f32 / 5.0, 0.0, 0.0, 1.0];
    let view = Shown {
        source: [0.0, 0.0],
        scale: [1.5, 1.5],
        filter: Filter::Smooth,
        moved: None,
        outline: None,
    };
    let target = render_frame(wgpu::TextureFormat::Rgba8Unorm, [6, 4], [9, 6], view, ramp);
    for y in 2..8 {
        let row: Vec<u8> = (3..12).map(|x| target[y * 12 + x][0]).collect();
        assert!(row.windows(2).all(|w| w[0] < w[1]), "row {y}: {row:?}");
        let own: Vec<u8> = (0..6).map(|x| unorm(x as f32 / 5.0)).collect();
        assert!(row.iter().any(|v| !own.contains(v)), "row {y}: {row:?}");
    }
}

#[test]
fn box2_averages_each_two_by_two_block() {
    // A 4×4 frame of distinct values, whose blocks' means fall on 8-bit steps.
    let value = |x: u32, y: u32| (x + 4 * y) as f32 * 4.0 / 255.0;
    let pixel = |x, y| [value(x, y), 1.0 - value(x, y), 0.4, 1.0];
    let view = Shown {
        source: [0.0, 0.0],
        scale: [0.5, 0.5],
        filter: Filter::Box2,
        moved: None,
        outline: None,
    };
    let target = render_frame(wgpu::TextureFormat::Rgba8Unorm, [4, 4], [2, 2], view, pixel);
    assert_target(&target, (3..5, 2..4), |x, y| {
        let (bx, by) = (2 * (x - 3) as u32, 2 * (y - 2) as u32);
        let block = [(bx, by), (bx + 1, by), (bx, by + 1), (bx + 1, by + 1)];
        let mean = block.iter().map(|&(x, y)| value(x, y)).sum::<f32>() / 4.0;
        [unorm(mean), unorm(1.0 - mean), unorm(0.4), 255]
    });
}

#[test]
fn the_overview_fills_what_the_frame_does_not_reach() {
    // A grey overview under the whole 8×6 area, enlarged twice, and a red frame
    // reaching only its left 5 columns and top 3 rows from (3, 2).
    let gpu = gpu();
    let grey = [0.4, 0.4, 0.4, 1.0];
    let red = [1.0, 0.0, 0.0, 1.0];
    let overview = Drawn {
        buffer: frame(&gpu, [4, 3], |_, _| grey),
        held: None,
        size: [4, 3],
        origin: [3, 2],
        shown: [8, 6],
        view: stretched([4, 3], [8, 6]),
        conversion: None,
        clipping: Clipping::default(),
    };
    let detail = Drawn {
        buffer: frame(&gpu, [5, 3], |_, _| red),
        held: None,
        size: [5, 3],
        origin: [3, 2],
        shown: [8, 6],
        view: exact([0.0, 0.0]),
        conversion: None,
        clipping: Clipping::default(),
    };
    let target = render_unorm(wgpu::TextureFormat::Rgba8Unorm, &[overview, detail], &gpu);
    assert_target(&target, (3..11, 2..8), |x, y| {
        if x < 8 && y < 5 {
            [255, 0, 0, 255]
        } else {
            [102, 102, 102, 255]
        }
    });
    // With no overview, the frame alone, and the surround where it does not reach.
    let detail = Drawn {
        buffer: frame(&gpu, [5, 3], |_, _| red),
        held: None,
        size: [5, 3],
        origin: [3, 2],
        shown: [8, 6],
        view: exact([0.0, 0.0]),
        conversion: None,
        clipping: Clipping::default(),
    };
    let target = render_unorm(wgpu::TextureFormat::Rgba8Unorm, &[detail], &gpu);
    assert_target(&target, (3..8, 2..5), |_, _| [255, 0, 0, 255]);
}

/// The shader decodes, the target encodes again, and the GPU's encoding rounds its
/// own way: within one 8-bit step. eframe picks a format that does not encode, so
/// this is the fallback.
#[test]
fn an_srgb_window_shows_the_same_values_within_a_step() {
    let view = exact([0.0, 0.0]);
    let srgb = render_frame(
        wgpu::TextureFormat::Rgba8UnormSrgb,
        [5, 4],
        [5, 4],
        view,
        ramp,
    );
    let unorm = render_frame(wgpu::TextureFormat::Rgba8Unorm, [5, 4], [5, 4], view, ramp);
    for (i, (a, b)) in srgb.iter().zip(&unorm).enumerate() {
        assert!(
            a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= 1),
            "pixel {i}: {a:?} against {b:?}"
        );
    }
}

/// The overlays `view` turns on over a live photo, in the dark theme's colours.
fn clipping(view: ScopeView) -> Clipping {
    let theme = apertrust_ui::Theme::builtin(apertrust_ui::Builtin::Dark);
    Clipping::of(view, &theme.colors, true)
}

/// A view with the highlight and shadow overlays on, out of gamut's off.
fn both_on() -> ScopeView {
    ScopeView {
        shadow_clipping: true,
        highlight_clipping: true,
        ..ScopeView::default()
    }
}

fn rgb(colour: Color32) -> [u8; 4] {
    [colour.r(), colour.g(), colour.b(), 255]
}

/// Whether each pixel of `target` is within `step` of `expected` in every channel.
fn assert_near(target: &[[u8; 4]], expected: &[[u8; 4]], step: u8, what: &str) {
    for (i, (a, b)) in target.iter().zip(expected).enumerate() {
        assert!(
            a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= step),
            "{what}, pixel {i}: {a:?} against {b:?}"
        );
    }
}

/// One row of frame values, the first five the same in all three channels: highlights
/// where any channel is at or above 1, shadows where all three are at or below 0, a
/// saturated colour with one channel below 0 neither. No channel falls on a half 8-bit
/// step, which a GPU may round either way.
const VALUES: [[f32; 3]; 7] = [
    [1.0; 3],
    [1.2; 3],
    [0.0; 3],
    [-0.1; 3],
    [0.6; 3],
    [1.0, 0.6, -0.1],
    [0.6, 0.2, -0.1],
];

/// The row of [`VALUES`] at (3, 2) of the target, one frame pixel each, as `clipping`
/// marks it, in `format`.
fn marked_row(format: wgpu::TextureFormat, clipping: Clipping) -> Vec<[u8; 4]> {
    let view = exact([0.0, 0.0]);
    let pixel = |x: u32, _| {
        let [r, g, b] = VALUES[x as usize];
        [r, g, b, 1.0]
    };
    let target = render_shown(format, [7, 1], [7, 1], view, clipping, pixel);
    target[2 * 12 + 3..2 * 12 + 10].to_vec()
}

/// Both window formats: the one that encodes to sRGB decodes and encodes again, within
/// an 8-bit step.
const FORMATS: [(wgpu::TextureFormat, u8); 2] = [
    (wgpu::TextureFormat::Rgba8Unorm, 0),
    (wgpu::TextureFormat::Rgba8UnormSrgb, 1),
];

#[test]
fn each_overlay_marks_only_what_clips_its_way() {
    let both = clipping(both_on());
    let (h, s) = (
        rgb(both.highlights.expect("on")),
        rgb(both.shadows.expect("on")),
    );
    // What the frame shows unmarked: each value clamped for display.
    let [white, black, grey] = [[255, 255, 255, 255], [0, 0, 0, 255], [153, 153, 153, 255]];
    let (orange, brown) = ([255, 153, 0, 255], [153, 51, 0, 255]);
    let highlights_alone = ScopeView {
        shadow_clipping: false,
        ..both_on()
    };
    let shadows_alone = ScopeView {
        highlight_clipping: false,
        ..both_on()
    };
    for (format, step) in FORMATS {
        let cases = [
            (both, [h, h, s, s, grey, h, brown], "both"),
            (
                clipping(highlights_alone),
                [h, h, black, black, grey, h, brown],
                "highlights alone",
            ),
            (
                clipping(shadows_alone),
                [white, white, s, s, grey, orange, brown],
                "shadows alone",
            ),
            (
                Clipping::default(),
                [white, white, black, black, grey, orange, brown],
                "neither",
            ),
        ];
        for (clipping, expected, what) in cases {
            let row = marked_row(format, clipping);
            assert_near(&row, &expected, step, &format!("{what} in {format:?}"));
        }
    }
}

/// Shown at another size, each frame pixel is marked before the ones round a physical
/// pixel are mixed, so a 2×2 block half clipped is half the overlay's colour, and the
/// marks stretch with the photo.
#[test]
fn the_scaled_paths_mark_each_frame_pixel_before_mixing() {
    let both = clipping(both_on());
    let h = both.highlights.expect("on");
    let s = both.shadows.expect("on");
    // At Small: the left block all highlights, the right's left column too, its right
    // column grey.
    let pixel = |x: u32, _| {
        let v = if x < 3 { 1.2 } else { 0.5 };
        [v, v, v, 1.0]
    };
    let view = Shown {
        source: [0.0, 0.0],
        scale: [0.5, 0.5],
        filter: Filter::Box2,
        moved: None,
        outline: None,
    };
    for (format, step) in FORMATS {
        let target = render_shown(format, [4, 2], [2, 1], view, both, pixel);
        let half = |c: u8| ((f32::from(c) / 255.0 + 0.5) / 2.0 * 255.0).round() as u8;
        let mixed = [half(h.r()), half(h.g()), half(h.b()), 255];
        let row = &target[2 * 12 + 3..2 * 12 + 5];
        assert_near(row, &[rgb(h), mixed], step.max(1), &format!("{format:?}"));
    }
    // Stretched: highlights on the left, shadows on the right, the edges the overlays'
    // own colours and the pixels between a mix of them.
    let pixel = |x: u32, _| {
        let v = if x == 0 { 1.2 } else { -0.1 };
        [v, v, v, 1.0]
    };
    let view = stretched([2, 1], [8, 1]);
    let target = render_shown(
        wgpu::TextureFormat::Rgba8Unorm,
        [2, 1],
        [8, 1],
        view,
        both,
        pixel,
    );
    let row = &target[2 * 12 + 3..2 * 12 + 11];
    assert_eq!(row[0], rgb(h));
    assert_eq!(row[7], rgb(s));
    for pixel in &row[1..7] {
        let between = |c: usize, a: u8, b: u8| (a.min(b)..=a.max(b)).contains(&pixel[c]);
        assert!(
            between(0, h.r(), s.r()) && between(1, h.g(), s.g()) && between(2, h.b(), s.b()),
            "{row:?}"
        );
    }
}

/// A view with all three overlays on.
fn all_on() -> ScopeView {
    ScopeView {
        gamut_clipping: true,
        ..both_on()
    }
}

/// What a frame pixel is, the one thing at most it can be (`viewport.wgsl`, `clip_class`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Nothing,
    Highlight,
    Shadow,
    Gamut,
}

/// Frame pixels, each a colour in the output profile, whether colorout marked it outside the
/// profile's gamut, and the one thing it is. Through sRGB, whose curve clips a channel below
/// 0 to 0: inside, at exactly 0 inside, above 1 on one, two and three channels, at exactly
/// 1, a channel clipped as well as above 1, all three clipped, and one or two clipped, the
/// colours out of gamut. Through a linear profile, which keeps them below 0: one below 0 as
/// well as above 1, all three below 0, and one or two below 0. No channel falls on a half
/// 8-bit step, which a GPU may round either way.
const GAMUT_TABLE: [([f32; 3], bool, Mark); 16] = [
    ([0.2, 0.4, 0.6], false, Mark::Nothing),
    ([0.0, 0.4, 0.6], false, Mark::Nothing),
    ([1.2, 0.4, 0.2], false, Mark::Highlight),
    ([1.2, 1.6, 0.4], false, Mark::Highlight),
    ([1.2, 1.4, 1.8], false, Mark::Highlight),
    ([1.0, 1.0, 1.0], false, Mark::Highlight),
    ([1.2, 0.4, 0.0], true, Mark::Highlight),
    ([0.0, 0.0, 0.0], true, Mark::Shadow),
    ([0.0, 0.4, 0.6], true, Mark::Gamut),
    ([0.0, 0.0, 0.6], true, Mark::Gamut),
    ([1.0, -0.2, -0.4], true, Mark::Highlight),
    ([-0.2, -0.4, -0.6], true, Mark::Shadow),
    ([0.0, 0.0, 0.0], false, Mark::Shadow),
    ([-0.2, 0.4, 0.6], true, Mark::Gamut),
    ([-0.2, -0.4, 0.6], true, Mark::Gamut),
    ([-0.2, 0.0, 0.6], true, Mark::Gamut),
];

/// Each colour of [`GAMUT_TABLE`] is one of highlights, shadows, out of gamut or nothing,
/// whichever overlays are on: marked in its own overlay's colour where that is on, and shown
/// clamped for display where it is not, never marked as another thing.
#[test]
fn a_colour_is_one_thing_whichever_overlays_are_on() {
    let colors = apertrust_ui::Theme::builtin(apertrust_ui::Builtin::Dark).colors;
    let on = |highlights, shadows, gamut| ScopeView {
        highlight_clipping: highlights,
        shadow_clipping: shadows,
        gamut_clipping: gamut,
        ..ScopeView::default()
    };
    let sets = [
        (on(true, true, true), "all three"),
        (on(false, false, false), "none"),
        (on(true, false, false), "highlights alone"),
        (on(false, true, false), "shadows alone"),
        (on(false, false, true), "out of gamut alone"),
    ];
    let pixel = |x: u32, y: u32| {
        let ([r, g, b], outside, _) = GAMUT_TABLE[(y * 4 + x) as usize];
        [r, g, b, if outside { 1.0 } else { 0.0 }]
    };
    for (format, step) in FORMATS {
        for (view, what) in sets {
            let target = render_shown(
                format,
                [4, 4],
                [4, 4],
                exact([0.0, 0.0]),
                clipping(view),
                pixel,
            );
            for (i, ([r, g, b], _, mark)) in GAMUT_TABLE.into_iter().enumerate() {
                let marked = match mark {
                    Mark::Nothing => None,
                    Mark::Highlight => view.highlight_clipping.then_some(colors.clip_highlights),
                    Mark::Shadow => view.shadow_clipping.then_some(colors.clip_shadows),
                    Mark::Gamut => view.gamut_clipping.then_some(colors.clip_gamut),
                };
                let expected = marked.map_or_else(
                    || {
                        [r, g, b]
                            .map(|v| unorm(v.clamp(0.0, 1.0)))
                            .into_iter()
                            .chain([255])
                            .collect()
                    },
                    |c| rgb(c).to_vec(),
                );
                let at = (2 + i / 4) * 12 + 3 + i % 4;
                assert_near(
                    &target[at..=at],
                    &[expected.try_into().expect("four bytes")],
                    step,
                    &format!("{what} in {format:?}: {:?} is {mark:?}", [r, g, b]),
                );
            }
        }
    }
}

/// `Clipping::of` gives no overlay before the photo is live (decision 77), then each one
/// the view turns on, in the theme's colour.
#[test]
fn clipping_of_gives_nothing_before_live() {
    let colors = apertrust_ui::Theme::builtin(apertrust_ui::Builtin::Dark).colors;
    assert_eq!(Clipping::of(all_on(), &colors, false), Clipping::default());
    let highlights = ScopeView {
        shadow_clipping: false,
        ..both_on()
    };
    assert_eq!(
        Clipping::of(highlights, &colors, true),
        Clipping {
            highlights: Some(colors.clip_highlights),
            shadows: None,
            gamut: None,
        }
    );
    let gamut = ScopeView {
        gamut_clipping: true,
        ..ScopeView::default()
    };
    assert_eq!(
        Clipping::of(gamut, &colors, true),
        Clipping {
            highlights: None,
            shadows: None,
            gamut: Some(colors.clip_gamut),
        }
    );
}

/// A 6000 × 4000 photo in a room of 2400 × 1600, fitted at 0.4.
const EXTENT: [u32; 2] = [6000, 4000];
const ROOM: (u32, u32) = (2400, 1600);

fn placed(scale: ViewScale, centre: [f32; 2]) -> Placement {
    place(EXTENT, ROOM, &ViewOf { scale, centre })
}

#[test]
fn each_frame_maps_into_the_view_it_is_drawn_in() {
    let fitted = FramePlace {
        scale: 0.4,
        origin: [0, 0],
        extent: EXTENT,
    };
    // At Fit the fitted frame one for one; at Small its 2×2 means.
    let fit = frame_shown(&fitted, &placed(ViewScale::Fit, [0.5, 0.5]));
    assert_eq!(fit, exact([0.0, 0.0]));
    let small = frame_shown(&fitted, &placed(ViewScale::Small, [0.5, 0.5]));
    assert_eq!((small.scale, small.filter), ([0.5, 0.5], Filter::Box2));
    // At 100%, the detail of the visible rectangle one for one, at a whole offset.
    let at = placed(ViewScale::Factor(1.0), [0.5, 0.5]);
    let detail = FramePlace {
        scale: 1.0,
        origin: [1800, 1200],
        extent: EXTENT,
    };
    assert_eq!(frame_shown(&detail, &at), exact([0.0, 0.0]));
    // The fitted frame stands in for it, enlarged smoothly about the same place.
    let stand_in = frame_shown(&fitted, &at);
    assert_eq!(stand_in.filter, Filter::Smooth);
    assert_eq!(stand_in.scale, [2.5, 2.5]);
    assert_eq!(stand_in.source, [720.0, 480.0]);
    // From 200% the detail in squares, from 100% to 200% smoothly.
    let two = placed(ViewScale::Factor(2.0), [0.5, 0.5]);
    assert_eq!(frame_shown(&detail, &two).filter, Filter::Nearest);
    let one_and_a_half = placed(ViewScale::Factor(1.5), [0.5, 0.5]);
    assert_eq!(frame_shown(&detail, &one_and_a_half).filter, Filter::Smooth);
    // A frame rendered for another room, as while the window resizes, smoothly.
    let resized = place(EXTENT, (2000, 1600), &ViewOf::default());
    assert_eq!(frame_shown(&fitted, &resized).filter, Filter::Smooth);
    // And one of the photo before it turned, at the same scale.
    let turned = place([4000, 6000], ROOM, &ViewOf::default());
    let before = FramePlace {
        scale: turned.render,
        ..fitted
    };
    assert_eq!(frame_shown(&before, &turned).filter, Filter::Smooth);
    // The overview, under the whole photo area, smoothly.
    // A picker steps by the frame's pixels: the fitted frame's at 40%, the detail's at
    // 100%, whatever the view.
    assert_eq!(frame_image(&fitted), [2400, 1600]);
    assert_eq!(frame_image(&detail), EXTENT);
    let overview = overview_shown([2400, 1600], &at);
    assert_eq!(
        (overview.scale, overview.filter),
        ([2.5, 2.5], Filter::Smooth)
    );
}

#[test]
fn a_pan_s_offset_is_whole_physical_pixels() {
    // A centre whose visible rectangle starts between pixels.
    let at = placed(ViewScale::Factor(1.0), [0.50013, 0.50021]);
    assert_ne!(at.visible[0].fract(), 0.0);
    let detail = FramePlace {
        scale: 1.0,
        origin: [1800, 1200],
        extent: EXTENT,
    };
    let shown = frame_shown(&detail, &at);
    assert_eq!(shown.filter, Filter::Exact);
    assert_eq!(shown.source.map(f32::fract), [0.0, 0.0]);
}

#[test]
fn a_fractional_enlargement_keeps_whole_physical_pixels() {
    // At 150% the frame's edge falls on a whole physical pixel, wherever the centre is.
    for centre in [[0.5, 0.5], [0.50013, 0.50021], [0.3671, 0.6129]] {
        let at = placed(ViewScale::Factor(1.5), centre);
        let detail = FramePlace {
            scale: 1.0,
            origin: [1800, 1200],
            extent: EXTENT,
        };
        let shown = frame_shown(&detail, &at);
        let edge = shown.source.map(|source| -source * 1.5);
        assert_eq!(edge.map(f32::fract), [0.0, 0.0], "{centre:?}: {edge:?}");
    }
}

#[test]
fn the_far_edge_never_shows_the_surround() {
    // At 1600% a room 999 pixels wide sees 62.4375 photo pixels: at the right edge the
    // view's corner stays where the whole of them is in the photo.
    let at = place(
        EXTENT,
        (999, 1600),
        &ViewOf {
            scale: ViewScale::Factor(16.0),
            centre: [1.0, 0.5],
        },
    );
    let x = corner(&at, 0);
    assert!(x + at.visible[2] <= 6000.0, "{x}");
    assert_eq!((x * 16.0).fract(), 0.0);
    // The detail of its region reaches the area's right edge.
    let detail = FramePlace {
        scale: 1.0,
        origin: [5937, 1950],
        extent: EXTENT,
    };
    let shown = frame_shown(&detail, &at);
    let right = (63.0 - shown.source[0]) * shown.scale[0];
    assert!(right >= 999.0, "{right}");
}

#[test]
fn a_buffer_drawn_every_frame_stays_bound() {
    let gpu = gpu();
    let mut resources = Resources::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm);
    let buffers: Vec<wgpu::Buffer> = (0..6)
        .map(|_| frame(&gpu, [1, 1], |_, _| [0.0; 4]))
        .collect();
    let prepare = |resources: &mut Resources, buffer: &wgpu::Buffer| {
        let photo = Photo {
            source: Source::Frame(buffer.clone()),
            origin: [0, 0],
            shown: [1, 1],
            size: [1, 1],
            view: exact([0.0, 0.0]),
            conversion: None,
            clipping: Clipping::default(),
            alpha: 1.0,
        };
        resources.prepare(&gpu.device, &gpu.queue, &photo, buffer);
    };
    // The overview, first bound, drawn again each frame while new details come.
    for detail in &buffers[1..] {
        prepare(&mut resources, &buffers[0]);
        prepare(&mut resources, detail);
    }
    let bound = |buffer: &wgpu::Buffer| resources.bound.iter().any(|b| b.buffer == *buffer);
    assert!(bound(&buffers[0]));
    assert_eq!(resources.bound.len(), BOUND);
}

/// A frame fading out is drawn from the Viewer's own copy, made the first time it is drawn
/// (decision 177): the session writing its next frame into the buffer it was in leaves
/// the copy as it was, and it covers the frame under it by its alpha.
#[test]
fn a_frame_fading_out_keeps_its_copy_and_covers_the_next_by_its_alpha() {
    let gpu = gpu();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let size = [4, 3];
    let pixels = |colour: [f32; 4]| vec![colour; (size[0] * size[1]) as usize];
    let (red, blue, green) = (
        [0.8, 0.2, 0.2, 1.0],
        [0.2, 0.2, 0.8, 1.0],
        [0.2, 0.8, 0.2, 1.0],
    );
    // One of the session's display buffers, as it makes them.
    let session = wgpu::util::DeviceExt::create_buffer_init(
        &gpu.device,
        &wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&pixels(red)),
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
        },
    );
    let next = frame(&gpu, size, |_, _| blue);
    let held = Held::of(&session, size, None);
    let drawn = |held: Option<(Held, f32)>| Drawn {
        buffer: next.clone(),
        held,
        size,
        origin: [3, 2],
        shown: size,
        view: exact([0.0, 0.0]),
        conversion: None,
        clipping: Clipping::default(),
    };
    let texture = target_texture(&gpu, format, [12, 10]);
    let mut resources = Resources::new(&gpu.device, format);
    let mut render = |alpha: f32| {
        let draws = [drawn(None), drawn(Some((held.clone(), alpha)))];
        let target = render_with(&gpu, &mut resources, &texture, &draws);
        let target: Vec<[u8; 4]> = target.chunks(4).map(|p| [p[0], p[1], p[2], p[3]]).collect();
        target
    };
    // Its first draw makes the copy, covering the next frame whole at alpha 1.
    let area = (3..7, 2..5);
    assert_target(&render(1.0), area.clone(), |_, _| [204, 51, 51, 255]);
    // The session writes its next frame into that buffer, before the next draw.
    let written = pixels(green);
    gpu.queue
        .write_buffer(&session, 0, bytemuck::cast_slice(&written));
    let mix = |held: f32, under: f32| unorm(0.25 * held + 0.75 * under);
    let expected = [
        mix(red[0], blue[0]),
        mix(red[1], blue[1]),
        mix(red[2], blue[2]),
    ];
    let target = render(0.25);
    for y in area.1.clone() {
        for x in area.0.clone() {
            let got = target[y * 12 + x];
            for channel in 0..3 {
                let off = got[channel].abs_diff(expected[channel]);
                assert!(off <= 1, "({x}, {y}): {got:?} against {expected:?}");
            }
        }
    }
    // A blend after it copies into the same buffer where the frame is of the same size,
    // into a new one where it is not.
    let made = |held: &Held| held.lock().made.as_ref().map(|made| made.buffer.clone());
    let first = made(&held).expect("the copy made");
    let again = Held::of(&next, size, Some(held.clone()));
    assert_eq!(made(&again), Some(first));
    let other = Held::of(&next, [2, 2], Some(again));
    assert!(made(&other).is_none());
}

#[test]
fn a_copy_recorded_in_a_frame_the_window_never_draws_is_made_again() {
    let gpu = gpu();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let size = [4, 3];
    // One of the session's display buffers, as it makes them.
    let session = wgpu::util::DeviceExt::create_buffer_init(
        &gpu.device,
        &wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&[[0.8, 0.2, 0.2, 1.0_f32]; 12]),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        },
    );
    let held = Held::of(&session, size, None);
    let keeping = Keeping(held.clone());
    let mut resources = CallbackResources::default();
    resources.insert(Resources::new(&gpu.device, format));
    let screen = ScreenDescriptor {
        size_in_pixels: [12, 10],
        pixels_per_point: 1.0,
    };
    // egui records the copy, then finds no target and drops its encoder unsubmitted.
    let mut lost = gpu.device.create_command_encoder(&Default::default());
    keeping.prepare(&gpu.device, &gpu.queue, &screen, &mut lost, &mut resources);
    drop(lost);
    assert!(held.lock().from.is_some(), "the copy still to make");
    // The next frame records it again, paints the callbacks and submits.
    let texture = target_texture(&gpu, format, [12, 10]);
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    keeping.prepare(
        &gpu.device,
        &gpu.queue,
        &screen,
        &mut encoder,
        &mut resources,
    );
    {
        let view = texture.create_view(&Default::default());
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
            .forget_lifetime();
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(12.0, 10.0));
        let info = egui::PaintCallbackInfo {
            viewport: rect,
            clip_rect: rect,
            pixels_per_point: 1.0,
            screen_size_px: [12, 10],
        };
        keeping.paint(info, &mut pass, &resources);
    }
    gpu.submit([encoder.finish()]);
    assert!(held.lock().from.is_none(), "the copy made");
    // The copy holds the frame: drawn at full strength, it shows.
    let drawn = Drawn {
        buffer: session.clone(),
        held: Some((held, 1.0)),
        size,
        origin: [3, 2],
        shown: size,
        view: exact([0.0, 0.0]),
        conversion: None,
        clipping: Clipping::default(),
    };
    let resources = resources.get_mut::<Resources>().expect("installed");
    let target = render_with(&gpu, resources, &texture, &[drawn]);
    let target: Vec<[u8; 4]> = target.chunks(4).map(|p| [p[0], p[1], p[2], p[3]]).collect();
    assert_target(&target, (3..7, 2..5), |_, _| [204, 51, 51, 255]);
}

#[test]
fn values_under_the_cursor_are_blank_over_the_overview() {
    let area = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(1200.0, 800.0));
    let at = placed(ViewScale::Factor(1.0), [0.5, 0.5]);
    // A detail frame of the right half of the view, at 100%.
    let detail = FramePlace {
        scale: 1.0,
        origin: [3000, 1200],
        extent: EXTENT,
    };
    let size = [1200, 1600];
    let read = |at_point| frame_pixel(&detail, size, &at, area, 2.0, at_point);
    // Over the right half, its pixel; over the left, the overview's, nothing.
    assert_eq!(read(egui::pos2(1210.0 - 0.25, 20.25)), Some([1199, 0]));
    assert_eq!(read(egui::pos2(610.25, 20.25)), Some([0, 0]));
    assert_eq!(read(egui::pos2(300.0, 300.0)), None);
    // Outside the area, nothing.
    assert_eq!(read(egui::pos2(5.0, 300.0)), None);
    // The fitted frame standing in at 100% is a scaled guess: nothing.
    let fitted = FramePlace {
        scale: 0.4,
        origin: [0, 0],
        extent: EXTENT,
    };
    let point = egui::pos2(600.0, 400.0);
    assert_eq!(
        frame_pixel(&fitted, [2400, 1600], &at, area, 2.0, point),
        None
    );
    // At Fit it reads it.
    let fit = placed(ViewScale::Fit, [0.5, 0.5]);
    let pixel = frame_pixel(&fitted, [2400, 1600], &fit, area, 2.0, point);
    assert_eq!(pixel, Some([1180, 760]));
}

/// Through a real session: the 100% view of the synthetic photo, drawn at a whole
/// offset into a float target, is the same pixels as the untiled export of it, bit for
/// bit, as `apertrust-cli export` renders it before rounding to 8 bits (principle 2).
#[test]
fn the_100_percent_view_shows_the_export_s_pixels() {
    use crate::testing::mirror::{Live, scratch};
    use apertrust_engine::compute::GpuImage;
    use apertrust_engine::edit::{self, Edit};
    use apertrust_engine::export::{Tiling, export};
    use apertrust_engine::session::{Command, ViewOptions};

    let Some(mut live) = Live::start() else {
        return;
    };
    let folder = scratch("zoom-100");
    live.open(&folder.join("exact.ARW"));
    live.until_live();
    let view = ViewOf {
        scale: ViewScale::Factor(1.0),
        centre: [0.4, 0.6],
    };
    live.session.send(Command::View(view));
    live.until(|m| m.frame.as_ref().is_some_and(|f| f.place.scale == 1.0));
    let frame = live.mirror.frame.clone().expect("the 100% frame");
    let placement = place(frame.place.extent, (64, 48), &view);
    let shown = frame_shown(&frame.place, &placement);
    assert_eq!(shown.filter, Filter::Exact);
    // The area, 64 × 48 or the photo where smaller, at (5, 3) of the target.
    let area = [placement.visible[2], placement.visible[3]].map(|side| side as u32);
    let drawn = Drawn {
        buffer: frame.buffer.clone(),
        held: None,
        size: [frame.width, frame.height],
        origin: [5, 3],
        shown: area,
        view: shown,
        conversion: None,
        clipping: Clipping::default(),
    };
    let target = [area[0] + 10, area[1] + 6];
    let format = wgpu::TextureFormat::Rgba32Float;
    let bytes = render_all(&live.gpu, format, target, &[drawn]);
    let drawn: Vec<[f32; 4]> = bytemuck::pod_collect_to_vec(&bytes);

    // The export of the same photo with its new edit, untiled: on the Default tone mapper's
    // method, the session's, as the CLI's export renders a photo with no edit.
    let image = apertrust_tools::testing::image();
    let instances = edit::instances(
        &Edit::unedited(ViewOptions::default().tone_mapper),
        apertrust_operations::OPERATIONS,
        apertrust_tools::TOOLS,
        &image,
    )
    .all()
    .expect("the default edit's instances");
    let mosaic = apertrust_tools::testing::mosaic();
    let input = GpuImage::upload_mosaic(&live.gpu, 96, 72, &mosaic).expect("the mosaic");
    let exported = pollster::block_on(export(&live.gpu, &instances, &image, input, Tiling::Whole))
        .expect("the export");
    assert_eq!(
        [exported.desc.width, exported.desc.height],
        frame.place.extent
    );
    // The visible rectangle's corner, rounded as the view draws it.
    let corner = [placement.visible[0], placement.visible[1]].map(|v| v.round() as u32);
    for y in 0..area[1] {
        for x in 0..area[0] {
            let at = ((corner[1] + y) * exported.desc.width + corner[0] + x) as usize;
            let expected = exported.pixels[at].map(|v| v.clamp(0.0, 1.0));
            let mut expected = expected.map(f32::to_bits);
            expected[3] = 1.0_f32.to_bits();
            let got = drawn[((y + 3) * target[0] + x + 5) as usize].map(f32::to_bits);
            assert_eq!(got, expected, "({x}, {y})");
        }
    }
    let _ = std::fs::remove_dir_all(&folder);
}

/// Colours that cover the display transform's LUT: a ramp of each channel, of grey and of
/// each primary's and secondary's mixes, and colours at random, `count` in all.
fn colours(count: usize) -> Vec<[f32; 3]> {
    let mut colours = Vec::new();
    for step in 0..=255 {
        let v = step as f32 / 255.0;
        let ramps = [
            [1, 0, 0],
            [0, 1, 0],
            [0, 0, 1],
            [1, 1, 0],
            [0, 1, 1],
            [1, 0, 1],
        ];
        colours.extend(ramps.map(|on| on.map(|on| if on == 1 { v } else { 0.0 })));
        colours.push([v; 3]);
    }
    // xorshift: the same colours every run, with no dependency for them.
    let mut state: u32 = 0x9e37_79b9;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 8) as f32 / (1 << 24) as f32
    };
    while colours.len() < count {
        colours.push([next(), next(), next()]);
    }
    colours
}

/// The shader converts the frame to the display's profile as `DisplayTransform::apply`
/// does on the CPU, within 1/255, between the LUT's cells as on them: drawn one frame pixel
/// per physical pixel into a float target, a pixel per colour.
#[test]
fn the_shader_converts_as_the_cpu_does() {
    let transform = crate::testing::display_colour::display_p3_transform();
    let (width, height) = (64, 64);
    let colours = colours(width * height);
    let gpu = gpu();
    let size = [width as u32, height as u32];
    let pixel = |x: u32, y: u32| {
        let [r, g, b] = colours[y as usize * width + x as usize];
        [r, g, b, 1.0]
    };
    let drawn = Drawn {
        buffer: frame(&gpu, size, pixel),
        held: None,
        size,
        origin: [0, 0],
        shown: size,
        view: exact([0.0, 0.0]),
        conversion: Some(Lut::of(transform.clone())),
        clipping: Clipping::default(),
    };
    let bytes = render_all(&gpu, wgpu::TextureFormat::Rgba32Float, size, &[drawn]);
    let drawn: Vec<[f32; 4]> = bytemuck::pod_collect_to_vec(&bytes);
    let mut worst = 0.0_f32;
    for (colour, got) in colours.iter().zip(&drawn) {
        let expected = transform.apply(*colour);
        for c in 0..3 {
            worst = worst.max((got[c] - expected[c]).abs());
        }
    }
    assert!(worst <= 1.0 / 255.0, "{} of 255 apart", worst * 255.0);
    // And it converts: Display P3's red, the last step of the first ramp, is not sRGB's.
    assert!((drawn[255 * 7][0] - 1.0).abs() > 0.05);
}

/// The shader's cost for a 4K photo area, 3840 × 2160 physical pixels drawn one for one,
/// with no display transform and with Display P3's: each the median of 30 draws by the
/// GPU's timestamps, wall clock where it has none, or for a draw whose end timestamp comes
/// back before its start, as Metal's can, the line saying how many. Timed, not checked; run it with
/// `--release --ignored --nocapture`, and on lavapipe with `VK_DRIVER_FILES` naming its
/// ICD (`docs/gui.md`, Display colour).
#[test]
#[ignore = "a timing, for docs/gui.md"]
fn the_shader_s_cost_at_4k() {
    let gpu = gpu();
    let (device, queue) = (&gpu.device, &gpu.queue);
    let size = [3840, 2160];
    let pixel = |x: u32, y: u32| [x as f32 / 3840.0, y as f32 / 2160.0, 0.5, 1.0];
    let buffer = frame(&gpu, size, pixel);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: size[0],
            height: size[1],
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let target = texture.create_view(&Default::default());
    let timestamps = device.features().contains(wgpu::Features::TIMESTAMP_QUERY);
    let queries = timestamps.then(|| {
        device.create_query_set(&wgpu::QuerySetDescriptor {
            label: None,
            ty: wgpu::QueryType::Timestamp,
            count: 2,
        })
    });
    let resolved = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16,
        usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let read = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 16,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut resources = Resources::new(device, format);
    let p3 = Lut::of(crate::testing::display_colour::display_p3_transform());
    let mut medians = Vec::new();
    // The timed draws, per conversion, whose timestamps ran backwards: timed by the wall
    // clock instead.
    let mut backwards = Vec::new();
    for conversion in [None, Some(p3)] {
        let photo = Photo {
            source: Source::Frame(buffer.clone()),
            origin: [0, 0],
            shown: size,
            size,
            view: exact([0.0, 0.0]),
            conversion,
            clipping: Clipping::default(),
            alpha: 1.0,
        };
        let mut times = Vec::new();
        let mut reversed = 0;
        for run in 0..35 {
            resources.prepare(device, queue, &photo, &buffer);
            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let writes = queries
                    .as_ref()
                    .map(|query_set| wgpu::RenderPassTimestampWrites {
                        query_set,
                        beginning_of_pass_write_index: Some(0),
                        end_of_pass_write_index: Some(1),
                    });
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: writes,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                resources.draw(&mut pass, &buffer);
            }
            if let Some(query_set) = &queries {
                encoder.resolve_query_set(query_set, 0..2, &resolved, 0);
                encoder.copy_buffer_to_buffer(&resolved, 0, &read, 0, 16);
            }
            let began = std::time::Instant::now();
            gpu.submit([encoder.finish()]);
            gpu.wait().expect("the GPU finishes");
            let mut ms = began.elapsed().as_secs_f64() * 1e3;
            if timestamps {
                read.map_async(wgpu::MapMode::Read, .., |result| result.expect("it maps"));
                gpu.wait().expect("the GPU finishes");
                let ticks: Vec<u64> =
                    bytemuck::pod_collect_to_vec(&read.get_mapped_range(..).expect("mapped"));
                read.unmap();
                let period = f64::from(queue.get_timestamp_period());
                match ticks[1].checked_sub(ticks[0]) {
                    Some(elapsed) => ms = elapsed as f64 * period / 1e6,
                    // The end before the start: the wall clock's, counted below.
                    None if run >= 5 => reversed += 1,
                    None => {}
                }
            }
            // The first draws warm the pipeline and the caches.
            if run >= 5 {
                times.push(ms);
            }
        }
        times.sort_by(f64::total_cmp);
        medians.push(times[times.len() / 2]);
        backwards.push(reversed);
    }
    let by = match (timestamps, backwards.iter().sum::<usize>()) {
        (false, _) => "wall clock".to_owned(),
        (true, 0) => "timestamps".to_owned(),
        (true, _) => format!(
            "timestamps, the wall clock for the draws whose end came before their start \
             ({} of 30, {} of 30 with the transform)",
            backwards[0], backwards[1],
        ),
    };
    println!(
        "viewport at 4K on {}, by {by}: {:.3} ms, {:.3} ms with Display P3's transform",
        gpu.adapter.get_info().name,
        medians[0],
        medians[1],
    );
}

/// `corners` turned by `degrees` about the photo's centre.
fn turned(corners: [[f64; 2]; 4], degrees: f64) -> [[f64; 2]; 4] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let [cx, cy] = EXTENT.map(|side| f64::from(side) / 2.0);
    corners.map(|[x, y]| {
        [
            cx + (x - cx) * cos - (y - cy) * sin,
            cy + (x - cx) * sin + (y - cy) * cos,
        ]
    })
}

/// The photo's corners at full resolution, top left first and clockwise.
fn whole() -> [[f64; 2]; 4] {
    let [w, h] = EXTENT.map(f64::from);
    [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]
}

/// A frame's corners as pixels of the frame, top left first and clockwise.
fn frame_corners(size: [u32; 2]) -> [[f64; 2]; 4] {
    let [w, h] = size.map(f64::from);
    [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]
}

/// Where the photo's point `at`, at full resolution, falls in the area of the view
/// `placement` shows, in physical pixels from its corner.
fn on_screen(at: [f64; 2], placement: &Placement) -> [f64; 2] {
    let enlarged = placement.shown / placement.render;
    [0, 1].map(|axis| {
        let image = at[axis] / f64::from(EXTENT[axis]) * f64::from(placement.size[axis]);
        (image - corner(placement, axis)) * enlarged
    })
}

/// The frame pixel under the area's point `at`, as the shader's matrix takes it.
fn read(shown: &Shown, at: [f64; 2]) -> [f64; 2] {
    apply(&shown.moved.expect("a moved draw"), at).expect("a place in the frame")
}

#[test]
fn a_frame_moved_by_its_own_corners_is_drawn_where_it_is_drawn_unmoved() {
    let fitted = FramePlace {
        scale: 0.4,
        origin: [0, 0],
        extent: EXTENT,
    };
    let detail = |origin: [u32; 2]| FramePlace {
        scale: 1.0,
        origin,
        extent: EXTENT,
    };
    // A table of views and the frame each draws: the whole photo at Fit and Small, and a
    // detail at 100% and at 200%, zoomed about the centre.
    let cases = [
        ("Fit", ViewScale::Fit, fitted, [2400, 1600]),
        ("Small", ViewScale::Small, fitted, [2400, 1600]),
        (
            "100%",
            ViewScale::Factor(1.0),
            detail([1800, 1200]),
            [2400, 1600],
        ),
        (
            "200%",
            ViewScale::Factor(2.0),
            detail([2400, 1600]),
            [1200, 800],
        ),
    ];
    for (name, scale, place, size) in cases {
        let placement = placed(scale, [0.5, 0.5]);
        let plain = frame_shown(&place, &placement);
        let [x, y] = place.origin.map(|at| f64::from(at) / place.scale);
        let [w, h] = size.map(|side| f64::from(side) / place.scale);
        let corners = if place.scale == 0.4 {
            whole()
        } else {
            [[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
        };
        let map = homography(frame_corners(size), corners).expect(name);
        let moved = moved_shown(&map, EXTENT, &placement, None).expect(name);
        assert_eq!(moved.filter, Filter::Smooth, "{name}: drawn smoothly");
        for at in [[0, 0], [3, 7], [100, 20], [959, 639]] {
            let centre = at.map(|v| f64::from(v) + 0.5);
            let expected = [0, 1].map(|axis| {
                f64::from(plain.source[axis]) + centre[axis] / f64::from(plain.scale[axis])
            });
            let got = read(&moved, centre);
            assert!(
                (got[0] - expected[0]).abs() < 0.02 && (got[1] - expected[1]).abs() < 0.02,
                "{name} at {at:?}: {got:?} against {expected:?}"
            );
        }
    }
}

#[test]
fn a_moved_frame_s_corners_land_where_the_placement_puts_them() {
    let size = [2400, 1600];
    let quads = [
        ("a rotation", turned(whole(), 7.5)),
        ("a larger turn", turned(whole(), -31.0)),
        (
            "a crop margin, the old frame reaching past the new output",
            [
                [-300.0, -200.0],
                [6200.0, -200.0],
                [6200.0, 4100.0],
                [-300.0, 4100.0],
            ],
        ),
        (
            "a keystone",
            [[700.0, 0.0], [5300.0, 0.0], [6000.0, 4000.0], [0.0, 4000.0]],
        ),
        (
            "a strong perspective",
            [
                [900.0, 300.0],
                [5600.0, -100.0],
                [6500.0, 3900.0],
                [-200.0, 3500.0],
            ],
        ),
    ];
    let views = [
        ("Fit", placed(ViewScale::Fit, [0.5, 0.5])),
        ("Small", placed(ViewScale::Small, [0.5, 0.5])),
        ("200%", placed(ViewScale::Factor(2.0), [0.5, 0.5])),
        (
            "200% off centre",
            placed(ViewScale::Factor(2.0), [0.3, 0.7]),
        ),
    ];
    for (quad, corners) in quads {
        let map = homography(frame_corners(size), corners).expect(quad);
        for (view, placement) in &views {
            let moved = moved_shown(&map, EXTENT, placement, None).expect(quad);
            for (corner, frame) in corners.into_iter().zip(frame_corners(size)) {
                let got = read(&moved, on_screen(corner, placement));
                assert!(
                    (got[0] - frame[0]).abs() < 0.05 && (got[1] - frame[1]).abs() < 0.05,
                    "{quad} at {view}: {got:?} against {frame:?}"
                );
            }
            // The frame's centre lies where the quad's diagonals cross, not at their mean.
            let [[ax, ay], [bx, by], [cx, cy], [dx, dy]] = corners;
            let (r, s) = ([cx - ax, cy - ay], [dx - bx, dy - by]);
            let t = ((bx - ax) * s[1] - (by - ay) * s[0]) / (r[0] * s[1] - r[1] * s[0]);
            let crossing = [ax + t * r[0], ay + t * r[1]];
            let got = read(&moved, on_screen(crossing, placement));
            assert!(
                (got[0] - 1200.0).abs() < 0.05 && (got[1] - 800.0).abs() < 0.05,
                "{quad} at {view}: the diagonals cross at {got:?}"
            );
        }
    }
}

#[test]
fn a_map_without_an_inverse_draws_no_moved_frame() {
    let collapsed = [[0.0; 3]; 3];
    assert!(
        moved_shown(
            &collapsed,
            EXTENT,
            &placed(ViewScale::Fit, [0.5, 0.5]),
            None
        )
        .is_none()
    );
}

/// A 4 × 4 frame, its left half red and its right half blue.
fn halves(x: u32, _: u32) -> [f32; 4] {
    if x < 2 {
        [0.8, 0.2, 0.2, 1.0]
    } else {
        [0.2, 0.2, 0.8, 1.0]
    }
}

/// The frame drawn moved in the 6 × 6 area at (3, 2) of the 12 × 10 target with its corners
/// at `quad`, in the area's physical pixels, filling the area by `outline` where given.
fn moved_view(quad: [[f64; 2]; 4], outline: Option<[[f32; 2]; 4]>) -> Shown {
    let matrix = homography(quad, frame_corners([4, 4])).expect("a quad");
    Shown {
        source: [0.0, 0.0],
        scale: [1.0, 1.0],
        filter: Filter::Smooth,
        moved: Some(matrix),
        outline,
    }
}

/// [`moved_view`]'s frame, [`halves`], drawn alone with no outline.
fn render_moved(quad: [[f64; 2]; 4]) -> Vec<[u8; 4]> {
    render_frame(
        wgpu::TextureFormat::Rgba8Unorm,
        [4, 4],
        [6, 6],
        moved_view(quad, None),
        halves,
    )
}

/// [`moved_view`]'s frame, [`halves`], drawn over a green frame that covers the area, as
/// the surround would show, filling the area by `outline` where given.
fn render_moved_over_green(quad: [[f64; 2]; 4], outline: Option<[[f32; 2]; 4]>) -> Vec<[u8; 4]> {
    let gpu = gpu();
    let drawn = |buffer, size, view| Drawn {
        buffer,
        held: None,
        size,
        origin: [3, 2],
        shown: [6, 6],
        view,
        conversion: None,
        clipping: Clipping::default(),
    };
    let green = frame(&gpu, [6, 6], |_, _| [0.2, 0.8, 0.2, 1.0]);
    let moved = frame(&gpu, [4, 4], halves);
    let draws = [
        drawn(green, [6, 6], exact([0.0, 0.0])),
        drawn(moved, [4, 4], moved_view(quad, outline)),
    ];
    render_unorm(wgpu::TextureFormat::Rgba8Unorm, &draws, &gpu)
}

#[test]
fn a_moved_frame_filling_the_area_is_black_outside_the_outline_and_its_edge_inside_it() {
    let red = [unorm(0.8), unorm(0.2), unorm(0.2), 255];
    let blue = [unorm(0.2), unorm(0.2), unorm(0.8), 255];
    let green = [unorm(0.2), unorm(0.8), unorm(0.2), 255];
    let black = [0, 0, 0, 255];
    // The frame over columns 2 to 5 of the area, one frame pixel to a physical pixel; the
    // photo's outline from column 1 on, and its rows 0 to 4. Each case: the outline, then
    // the colour of each column on row 2, and of each column on row 5.
    let quad = [[2.0, 0.0], [6.0, 0.0], [6.0, 6.0], [2.0, 6.0]];
    let outline = [[1.0, 0.0], [6.0, 0.0], [6.0, 5.0], [1.0, 5.0]];
    let mirrored = [[6.0, 0.0], [1.0, 0.0], [1.0, 5.0], [6.0, 5.0]];
    let cases = [
        (
            "no outline: what is under it where the quad does not reach",
            None,
            [green, green, red, red, blue, blue],
            [green, green, red, red, blue, blue],
        ),
        (
            "an outline: black outside it, the frame's left edge in the sliver",
            Some(outline),
            [black, red, red, red, blue, blue],
            [black; 6],
        ),
        (
            "the outline mirrored, its corners turning the other way",
            Some(mirrored),
            [black, red, red, red, blue, blue],
            [black; 6],
        ),
    ];
    for (name, outline, middle, bottom) in cases {
        let target = render_moved_over_green(quad, outline);
        let at = |x: usize, y: usize| target[(y + 2) * 12 + x + 3];
        for x in 0..6 {
            assert_eq!(at(x, 2), middle[x], "{name}: row 2, column {x}");
            assert_eq!(at(x, 5), bottom[x], "{name}: row 5, column {x}");
        }
        // Outside the area, nothing is drawn: the target's own black.
        assert_eq!(target[3], black, "{name}: above the area");
    }
}

#[test]
fn a_moved_frame_s_outline_lands_in_the_area_where_the_photo_s_points_do() {
    let size = [2400, 1600];
    let map = homography(frame_corners(size), turned(whole(), 7.5)).expect("a map");
    let outline = turned(whole(), 7.5);
    let views = [
        ("Fit", placed(ViewScale::Fit, [0.5, 0.5])),
        ("Small", placed(ViewScale::Small, [0.5, 0.5])),
        (
            "200% off centre",
            placed(ViewScale::Factor(2.0), [0.3, 0.7]),
        ),
    ];
    for (view, placement) in &views {
        let moved = moved_shown(&map, EXTENT, placement, Some(outline)).expect(view);
        let drawn = moved.outline.expect("an outline");
        for (got, corner) in drawn.iter().zip(outline) {
            let wanted = on_screen(corner, placement);
            for a in 0..2 {
                assert!(
                    (f64::from(got[a]) - wanted[a]).abs() < 0.01,
                    "{view}: {got:?} against {wanted:?}"
                );
            }
        }
        assert_eq!(
            moved_shown(&map, EXTENT, placement, None).map(|shown| shown.outline),
            Some(None),
            "{view}: no outline, no fill"
        );
    }
}

#[test]
fn the_shader_draws_a_moved_frame_as_its_quad_and_leaves_the_surround() {
    let red = [unorm(0.8), unorm(0.2), unorm(0.2), 255];
    let black = [0, 0, 0, 255];
    // Turned a quarter: the left half, red, lies along the top.
    let target = render_moved([[6.0, 0.0], [6.0, 6.0], [0.0, 6.0], [0.0, 0.0]]);
    let at = |x: usize, y: usize| target[(y + 2) * 12 + x + 3];
    for x in 0..6 {
        assert_eq!(at(x, 0), red, "top row, column {x}");
        assert_eq!(at(x, 1), red, "second row, column {x}");
        assert_eq!(
            at(x, 5)[2],
            unorm(0.8),
            "the right half, blue, along the bottom"
        );
    }
    // A diamond: its centre and a point inside each vertex are the frame, its corners of
    // the area and everything round the area are the surround.
    let target = render_moved([[3.0, 0.0], [6.0, 3.0], [3.0, 6.0], [0.0, 3.0]]);
    let at = |x: usize, y: usize| target[(y + 2) * 12 + x + 3];
    for (x, y) in [(2, 2), (3, 3), (3, 1), (4, 3), (1, 3), (3, 4)] {
        assert_ne!(at(x, y), black, "inside the diamond at ({x}, {y})");
    }
    for (x, y) in [(0, 0), (5, 0), (0, 5), (5, 5), (1, 0), (4, 5)] {
        assert_eq!(at(x, y), black, "outside the diamond at ({x}, {y})");
    }
    for (x, pixel) in target[..12].iter().enumerate() {
        assert_eq!(*pixel, black, "above the area, column {x}");
    }
}

#[test]
fn a_perspective_quad_draws_only_where_it_reaches_on_either_side_of_the_horizon() {
    // The frame seen steeply: its far edge ten wide above the area, its near edge one wide
    // at row 2, the sides meeting where the horizon crosses the area, at y = 2.9.
    // Rows 0 and 1 are the frame, row 2 lies beyond the near edge, and the rows below the
    // horizon are the surround: there the third component is negative, and a shader that
    // took its absolute value would draw the frame again, mirrored, at the bottom right.
    let target = render_moved([[-2.0, -6.0], [8.0, -6.0], [3.5, 2.0], [2.5, 2.0]]);
    let at = |x: usize, y: usize| target[(y + 2) * 12 + x + 3];
    let black = [0, 0, 0, 255];
    for (x, y) in [(2, 0), (3, 0), (2, 1), (3, 1)] {
        assert_ne!(at(x, y), black, "the frame at ({x}, {y})");
    }
    for (x, y) in [(0, 0), (5, 0), (0, 1), (5, 1)] {
        assert_eq!(at(x, y), black, "beside the frame at ({x}, {y})");
    }
    for x in 0..6 {
        assert_eq!(at(x, 2), black, "beyond the near edge, column {x}");
        for y in 3..6 {
            assert_eq!(at(x, y), black, "past the horizon at ({x}, {y})");
        }
    }
}
