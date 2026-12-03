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

//! What the design system's tests and the app's share: [`harness`], the one way a test
//! makes an egui_kittest harness, whose snapshots draw on the one GPU device its test
//! binary opens.
//!
//! egui_kittest's own harness opens a wgpu instance and device for each harness that
//! renders. Tests run in parallel, and a new Vulkan instance listing its adapters has the
//! loader unload the drivers that found no device, while other threads call into the
//! loader: naming an object with wgpu's debug labels, which a debug build turns on, crashed
//! there. One instance and device a binary, opened once without the labels, lists the
//! adapters once and names nothing.

use std::sync::{Arc, OnceLock};

use eframe::egui_wgpu::{self, RenderState, RendererOptions, WgpuSetup, wgpu};
use egui::mutex::RwLock;
use egui_kittest::wgpu::WgpuTestRenderer;
use egui_kittest::{Harness, HarnessBuilder, LazyRenderer};

/// egui_kittest's harness builder, its snapshots drawn on the test binary's one device,
/// opened by the first harness that renders; a harness that never renders opens none.
#[expect(
    clippy::disallowed_methods,
    reason = "the one place a harness is made, with the binary's shared device"
)]
pub fn harness<State>() -> HarnessBuilder<State> {
    Harness::builder().renderer(LazyRenderer::new(renderer))
}

/// A renderer of its own, as each harness needs, on the binary's device.
fn renderer() -> WgpuTestRenderer {
    static DEVICE: OnceLock<RenderState> = OnceLock::new();
    let shared = DEVICE.get_or_init(open);
    let renderer = egui_wgpu::Renderer::new(
        &shared.device,
        shared.target_format,
        RendererOptions::PREDICTABLE,
    );
    WgpuTestRenderer::from_render_state(RenderState {
        renderer: Arc::new(RwLock::new(renderer)),
        ..shared.clone()
    })
}

/// The device egui_kittest would open, on the adapter it would choose, with wgpu's debug
/// labels off, as `WGPU_DEBUG=0` turns them off; validation stays as the build has it.
/// Opened under `apertrust_base::testing::gpu_lock`, which the engine's test contexts
/// take too, so that none in the same binary, the app's, makes its instance alongside.
fn open() -> RenderState {
    let _gpu = apertrust_base::testing::gpu_lock();
    let mut setup = egui_kittest::wgpu::default_wgpu_setup();
    if let WgpuSetup::CreateNew(new) = &mut setup {
        new.instance_descriptor
            .flags
            .remove(wgpu::InstanceFlags::DEBUG);
    }
    egui_kittest::wgpu::create_render_state(setup, RendererOptions::PREDICTABLE)
}
