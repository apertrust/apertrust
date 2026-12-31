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

//! A harness's renderer, which draws its snapshots as egui_kittest's wgpu renderer
//! (`WgpuTestRenderer`, MIT OR Apache-2.0) does, one at a time across the test binary,
//! and gives each [`WAIT`] to finish where egui_kittest gives 10 s.
//!
//! On WARP, the software adapter, which draws on the CPU, a window's snapshot took longer
//! than 10 s while other tests ran the engine on WARP devices of their own, so the test
//! failed with a poll timeout though nothing was wrong. The wait is there for a device
//! that is lost and never finishes, which a minute still catches.

use std::iter;
use std::sync::mpsc;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use eframe::egui_wgpu::{RenderState, ScreenDescriptor, wgpu};
use egui::{FullOutput, TexturesDelta};
use egui_kittest::TestRenderer;

/// How long a snapshot may take to draw and read back.
pub(super) const WAIT: Duration = Duration::from_secs(60);

/// A harness's renderer, on its own renderer state.
pub(super) struct Snapshots(pub(super) RenderState);

impl TestRenderer for Snapshots {
    fn handle_delta(&mut self, delta: &mut TexturesDelta) {
        let state = &self.0;
        let mut renderer = state.renderer.write();
        #[expect(
            clippy::iter_over_hash_type,
            reason = "each texture is set or freed on its own, in any order"
        )]
        for (id, images) in delta.set.drain() {
            for image in images {
                renderer.update_texture(&state.device, &state.queue, id, &image);
            }
        }
        #[expect(
            clippy::iter_over_hash_type,
            reason = "each texture is set or freed on its own, in any order"
        )]
        for id in delta.free.drain() {
            renderer.free_texture(&id);
        }
    }

    /// Draws `output` into a texture and reads it back, while no other harness of the
    /// binary draws: egui_kittest's renderers waited for everything submitted to the
    /// device, other harnesses' snapshots included, and each still waits for what was
    /// submitted before its own.
    fn render(
        &mut self,
        ctx: &egui::Context,
        output: &FullOutput,
    ) -> Result<image::RgbaImage, String> {
        static DRAWING: Mutex<()> = Mutex::new(());
        let _alone = DRAWING.lock().unwrap_or_else(PoisonError::into_inner);
        let state = &self.0;
        let device = &state.device;
        let mut renderer = state.renderer.write();

        let size = ctx.content_rect().size() * ctx.pixels_per_point();
        let screen = ScreenDescriptor {
            pixels_per_point: ctx.pixels_per_point(),
            size_in_pixels: [pixels(size.x), pixels(size.y)],
        };
        let [width, height] = screen.size_in_pixels;
        let shapes = ctx.tessellate(output.shapes.clone(), ctx.pixels_per_point());

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("snapshot"),
        });
        let uploads = renderer.update_buffers(device, &state.queue, &mut encoder, &shapes, &screen);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("snapshot"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: state.target_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("snapshot"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            renderer.render(&mut pass, &shapes, &screen);
        }

        // The rows are copied out padded to wgpu's alignment, then the padding dropped.
        let row = width as usize * 4;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("snapshot"),
            size: (padded * height as usize) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded as u32),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );

        let submitted = state
            .queue
            .submit(uploads.into_iter().chain(iter::once(encoder.finish())));
        let (mapped, read) = mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| drop(mapped.send(result)));
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submitted),
                timeout: Some(WAIT),
            })
            .map_err(|err| format!("PollError: {err}"))?;
        read.recv()
            .map_err(|err| format!("the snapshot was never read back: {err}"))?
            .map_err(|err| format!("the snapshot could not be read back: {err}"))?;

        let bytes = buffer
            .slice(..)
            .get_mapped_range()
            .map_err(|err| format!("the snapshot could not be read back: {err}"))?;
        // Whole rows at a time: the mapped buffer can be memory the CPU does not cache,
        // slow to read a byte at a time, and the other harnesses wait while this one reads.
        let mut pixels = Vec::with_capacity(row * height as usize);
        for line in bytes.chunks_exact(padded) {
            pixels.extend_from_slice(&line[..row]);
        }
        image::RgbaImage::from_raw(width, height, pixels)
            .ok_or_else(|| "the snapshot's pixels do not fill it".to_owned())
    }
}

/// A length in physical pixels, as egui_kittest rounds the screen's size.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a harness's screen is a few thousand pixels across, never negative"
)]
fn pixels(length: f32) -> u32 {
    length.round() as u32
}
