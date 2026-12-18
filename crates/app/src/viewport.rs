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

//! The photo in the centre, drawn by a paint callback (decisions 17 and 35): our own
//! render pipeline reads a frame of the session's straight from its storage buffer inside
//! egui's render pass. Nothing is copied into an egui texture, and the shader can later
//! encode for float16 or EDR surfaces.
//!
//! Any frame is drawn where its place in the photo ([`FramePlace`]) falls in the current
//! view ([`frame_shown`]), so the last frame stands in for the next while it renders
//! (`docs/gui.md`, While the view renders): one frame pixel per physical pixel at Fit and
//! at 100%, nothing resampled, the photo's offset a whole number of physical pixels; the
//! mean of each 2×2 block at Small; smoothly between 100% and 200%, and for a frame
//! rendered for another size or scale, as while the window resizes; a sharp square from
//! 200% on (decision 99). The shader then converts the photo to the display's profile
//! where the window converts (decision 26), through the transform's LUT in a buffer of its
//! own, interpolated in the shader (`display_colour.wgsl`).
//!
//! On the live frame the shader marks what clips, where the Scopes' toggles turn each
//! overlay on ([`Clipping`]; `docs/gui.md`, The scopes): each frame pixel before any
//! mixing, so the marks scale as the photo does.

use apertrust_engine::view::{FramePlace, Placement};
use apertrust_ui::components::ScopeView;
use apertrust_ui::theme::Colors;
use eframe::egui::{self, Color32};
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, RenderState, ScreenDescriptor};
use eframe::wgpu;

use crate::display_colour::{self, Conversion};

const SHADER: &str = concat!(
    include_str!("viewport.wgsl"),
    include_str!("display_colour.wgsl")
);

/// The frame buffers bound at once: the two the session alternates for the frame, and the
/// two for its overview (decision 99).
const BOUND: usize = 4;

/// The pipeline and what it binds, kept in egui's callback resources.
struct Resources {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    decode: bool,
    /// The display transform's LUT, every bound frame's, and the transform last written
    /// into it.
    lut: wgpu::Buffer,
    written: Conversion,
    /// The frame buffers drawn last, each with its own view, since the overview and the
    /// frame are both drawn in one pass.
    bound: Vec<Bound>,
}

/// A frame buffer bound, with the view it is drawn with.
struct Bound {
    buffer: wgpu::Buffer,
    view: wgpu::Buffer,
    group: wgpu::BindGroup,
}

/// How the frame's pixels become the window's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    /// Each physical pixel its own frame pixel: the frame shown at the scale it was
    /// rendered at, at a whole offset, nothing resampled.
    Exact,
    /// Between the four frame pixels round where each physical pixel falls: a frame shown
    /// at another size or scale, as while the window resizes or the view renders, and the
    /// enlargement from 100% to 200%.
    Smooth,
    /// The mean of each 2×2 block of frame pixels, a lone row or column at an odd edge
    /// counted twice: the fitted frame shown at half, at Small.
    Box2,
    /// The frame pixel each physical pixel falls in, so each is a sharp square: the 100%
    /// frame enlarged from 200% on.
    Nearest,
}

impl Filter {
    /// The shader's number for it (`viewport.wgsl`).
    fn code(self) -> u32 {
        match self {
            Filter::Exact => 0,
            Filter::Smooth => 1,
            Filter::Box2 => 2,
            Filter::Nearest => 3,
        }
    }
}

/// How a frame is drawn into the photo area: `source`, the frame pixel under the area's
/// top-left corner, and `scale`, the physical pixels a frame pixel spans, across and down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub source: [f32; 2],
    pub scale: [f32; 2],
    pub filter: Filter,
}

/// The clipping overlays drawn on a frame, each in its colour while it is on: a frame
/// pixel with any channel at or above 1 marked as a clipped highlight, else one with all
/// three at or below 0 as a clipped shadow, else one colorout marked outside the output
/// profile's gamut in its fourth channel as out of gamut (`docs/gui.md`, The scopes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clipping {
    pub highlights: Option<Color32>,
    pub shadows: Option<Color32>,
    pub gamut: Option<Color32>,
}

impl Clipping {
    /// The overlays `view` turns on, in the theme's `colors`, while the frame is the live
    /// photo's `edit`; none before, over the opening picture or a thumbnail (decision 77),
    /// nor over a tool's view (decision 107).
    pub fn of(view: ScopeView, colors: &Colors, edit: bool) -> Clipping {
        Clipping {
            highlights: (edit && view.highlight_clipping).then_some(colors.clip_highlights),
            shadows: (edit && view.shadow_clipping).then_some(colors.clip_shadows),
            gamut: (edit && view.gamut_clipping).then_some(colors.clip_gamut),
        }
    }
}

/// An overlay's flag and colour as the shader takes them, sRGB-encoded as the frame is.
fn overlay(colour: Option<Color32>) -> (u32, [f32; 4]) {
    match colour {
        Some(c) => (1, [c.r(), c.g(), c.b(), 255].map(|v| f32::from(v) / 255.0)),
        None => (0, [0.0; 4]),
    }
}

/// The shader's `View`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct View {
    origin: [i32; 2],
    shown: [u32; 2],
    size: [u32; 2],
    source: [f32; 2],
    scale: [f32; 2],
    sampling: u32,
    decode: u32,
    convert: u32,
    highlights: u32,
    shadows: u32,
    gamut: u32,
    highlight_colour: [f32; 4],
    shadow_colour: [f32; 4],
    gamut_colour: [f32; 4],
}

/// The output image at `scale` of the photo `extent` pixels at full resolution, each side
/// rounded and at least a pixel, as the engine rounds it (`FramePlace::scale`).
fn at_scale(extent: [u32; 2], scale: f64) -> [f64; 2] {
    extent.map(|side| (f64::from(side) * scale).round().max(1.0))
}

/// The visible rectangle's corner on `axis` where `placement` puts it, in pixels of the
/// image at the scale rendered, moved to the nearest whole physical pixel, so the photo's
/// offset is a whole number of them at every scale; but never so far that the rectangle
/// passes the image's far edge.
pub fn corner(placement: &Placement, axis: usize) -> f64 {
    // Physical pixels per pixel of the image at the scale rendered.
    let enlarged = placement.shown / placement.render;
    let [at, width] = [placement.visible[axis], placement.visible[axis + 2]];
    let most = ((f64::from(placement.size[axis]) - width) * enlarged).floor();
    (at * enlarged).round().clamp(0.0, most.max(0.0)) / enlarged
}

/// The whole photo in pixels of the frame at `place`, at the scale it was rendered at: what
/// one of its pixels is a step of, as the picker's keys step.
pub fn frame_image(place: &FramePlace) -> [u32; 2] {
    at_scale(place.extent, place.scale).map(|side| side as u32)
}

/// How a frame whose image at its own scale is `image` pixels, its corner at `origin` in
/// it, maps into the view `placement` shows from the visible rectangle's [`corner`].
fn mapped(image: [f64; 2], origin: [u32; 2], placement: &Placement) -> ([f32; 2], [f32; 2]) {
    // Physical pixels per pixel of the image at the scale rendered.
    let enlarged = placement.shown / placement.render;
    let along = |axis: usize| {
        // Frame pixels per pixel of the image at the scale rendered.
        let ratio = image[axis] / f64::from(placement.size[axis].max(1));
        let corner = corner(placement, axis);
        let source = corner * ratio - f64::from(origin[axis]);
        (source as f32, (enlarged / ratio) as f32)
    };
    let ((x, across), (y, down)) = (along(0), along(1));
    ([x, y], [across, down])
}

/// How a frame at `place` is drawn in the view `placement` shows, the detail's or any
/// other (`docs/gui.md`, While the view renders): one frame pixel per physical pixel where
/// it was rendered at the scale the view renders at and is shown at it, at Fit and at
/// 100%; the 2×2 mean at Small; Nearest from 200%; else smoothly.
pub fn frame_shown(place: &FramePlace, placement: &Placement) -> Shown {
    let image = at_scale(place.extent, place.scale);
    let (source, scale) = mapped(image, place.origin, placement);
    let enlarged = placement.shown / placement.render;
    let filter = if !rendered_for(place, placement) {
        Filter::Smooth
    } else if enlarged == 1.0 {
        Filter::Exact
    } else if enlarged == 0.5 {
        Filter::Box2
    } else if placement.shown >= 2.0 {
        Filter::Nearest
    } else {
        Filter::Smooth
    };
    Shown {
        source,
        scale,
        filter,
    }
}

/// Whether a frame at `place` was rendered for the view `placement` shows: at its scale,
/// of the same photo's extent, so a frame pixel is a pixel of the image at that scale.
fn rendered_for(place: &FramePlace, placement: &Placement) -> bool {
    place.scale == placement.render
        && at_scale(place.extent, place.scale) == placement.size.map(f64::from)
}

/// How the overview, the whole photo's fitted frame of `size`, is drawn under the frame in
/// the view `placement` shows: enlarged smoothly (decision 99).
pub fn overview_shown(size: [u32; 2], placement: &Placement) -> Shown {
    let (source, scale) = mapped(size.map(f64::from), [0, 0], placement);
    Shown {
        source,
        scale,
        filter: Filter::Smooth,
    }
}

/// The pixel of a frame at `place`, `size` pixels, under the point `at` of the photo area
/// `area` at `ppp`, in the view `placement` shows: what the values under the cursor read
/// (`docs/gui.md`, While the view renders). None outside the area, where the frame does
/// not reach and where it was rendered at another scale than the view's, a stand-in whose
/// pixels would be a scaled guess.
#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "the values under the cursor read it once they are built"
    )
)]
pub fn frame_pixel(
    place: &FramePlace,
    size: [u32; 2],
    placement: &Placement,
    area: egui::Rect,
    ppp: f32,
    at: egui::Pos2,
) -> Option<[u32; 2]> {
    if !area.contains(at) || !rendered_for(place, placement) {
        return None;
    }
    let shown = frame_shown(place, placement);
    let p = ((at - area.min) * ppp).floor() + egui::vec2(0.5, 0.5);
    let pixel = |axis: usize| {
        let q = (shown.source[axis] + p[axis] / shown.scale[axis]).floor();
        (q >= 0.0 && q < size[axis] as f32).then_some(q as u32)
    };
    Some([pixel(0)?, pixel(1)?])
}

/// Makes the pipeline for the window's format; once, before the first frame.
pub fn install(state: &RenderState) {
    let resources = Resources::new(&state.device, state.target_format);
    state.renderer.write().callback_resources.insert(resources);
}

impl Resources {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("viewport"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("viewport"),
            entries: &[
                entry(0, wgpu::BufferBindingType::Uniform),
                entry(1, wgpu::BufferBindingType::Storage { read_only: true }),
                entry(2, wgpu::BufferBindingType::Storage { read_only: true }),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("viewport"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        // As egui's own pass: the window's format, one sample, no depth (eframe's
        // defaults).
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("viewport"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let grid = apertrust_color::display::GRID;
        let lut = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("viewport display transform"),
            size: (grid * grid * grid * size_of::<[f32; 3]>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Resources {
            pipeline,
            layout,
            decode: format.is_srgb(),
            lut,
            written: None,
            bound: Vec::new(),
        }
    }

    /// Writes where `photo`'s frame goes and how it is drawn into the view of its buffer,
    /// binding the buffer if it is new, and the display's transform into the LUT if it
    /// changed.
    fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, photo: &Photo) {
        let Photo {
            buffer,
            origin,
            shown,
            size,
            view,
            conversion,
            clipping,
        } = photo;
        if let Some(lut) = conversion
            && !self
                .written
                .is_some_and(|written| std::ptr::eq(written, *lut))
        {
            queue.write_buffer(&self.lut, 0, bytemuck::cast_slice(lut.cells()));
            self.written = Some(lut);
        }
        let (highlights, highlight_colour) = overlay(clipping.highlights);
        let (shadows, shadow_colour) = overlay(clipping.shadows);
        let (gamut, gamut_colour) = overlay(clipping.gamut);
        let uniform = View {
            origin: *origin,
            shown: *shown,
            size: *size,
            source: view.source,
            scale: view.scale,
            sampling: view.filter.code(),
            decode: u32::from(self.decode),
            convert: u32::from(conversion.is_some()),
            highlights,
            shadows,
            gamut,
            highlight_colour,
            shadow_colour,
            gamut_colour,
        };
        let at = match self.bound.iter().position(|bound| bound.buffer == *buffer) {
            // The most recent again, so a buffer drawn every frame is never the one let go.
            Some(at) => {
                let bound = self.bound.remove(at);
                self.bound.push(bound);
                self.bound.len() - 1
            }
            None => {
                let view = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("viewport view"),
                    size: size_of::<View>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("viewport"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: view.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: buffer.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: self.lut.as_entire_binding(),
                        },
                    ],
                });
                if self.bound.len() == BOUND {
                    self.bound.remove(0);
                }
                self.bound.push(Bound {
                    buffer: buffer.clone(),
                    view,
                    group,
                });
                self.bound.len() - 1
            }
        };
        queue.write_buffer(&self.bound[at].view, 0, bytemuck::bytes_of(&uniform));
    }

    /// Draws the frame in `buffer` over the pass's viewport, once it is prepared.
    fn draw(&self, pass: &mut wgpu::RenderPass<'_>, buffer: &wgpu::Buffer) {
        let Some(bound) = self.bound.iter().find(|bound| bound.buffer == *buffer) else {
            return;
        };
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bound.group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// Draws the frame in `buffer`, `size` pixels, over the photo area `area`, whose corners
/// lie on the physical pixel grid, as `shown` maps it there; where the frame does not
/// reach, what is under it shows. `painter`'s clip rect cuts it. What clips is marked as
/// `clipping` has it. It is converted to the display's profile as the window's other
/// colours are this frame.
pub fn paint(
    painter: &egui::Painter,
    area: egui::Rect,
    buffer: &wgpu::Buffer,
    size: [u32; 2],
    shown: Shown,
    clipping: Clipping,
) {
    let ppp = painter.pixels_per_point();
    let pixels = |v: f32| (v * ppp).round();
    let callback = Photo {
        buffer: buffer.clone(),
        origin: [pixels(area.min.x) as i32, pixels(area.min.y) as i32],
        shown: [
            pixels(area.width()).max(1.0) as u32,
            pixels(area.height()).max(1.0) as u32,
        ],
        size,
        view: shown,
        conversion: display_colour::conversion(painter.ctx()),
        clipping,
    };
    painter.add(egui_wgpu::Callback::new_paint_callback(area, callback));
}

/// A frame drawn, where and how: the paint callback.
struct Photo {
    buffer: wgpu::Buffer,
    /// The area's corner and size, in physical pixels.
    origin: [i32; 2],
    shown: [u32; 2],
    /// The frame's size.
    size: [u32; 2],
    view: Shown,
    /// The display's transform, the window's this frame.
    conversion: Conversion,
    /// The clipping overlays on it.
    clipping: Clipping,
}

impl CallbackTrait for Photo {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(r) = resources.get_mut::<Resources>() {
            r.prepare(device, queue, self);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        if let Some(r) = resources.get::<Resources>() {
            r.draw(pass, &self.buffer);
        }
    }
}

#[cfg(test)]
mod tests;
