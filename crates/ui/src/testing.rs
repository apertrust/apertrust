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

//! What the design system's tests and the app's share: [`harness`], with
//! [`harness_installing`] the one way a test makes an egui_kittest harness, whose snapshots
//! draw on the one GPU device its test binary opens, a finger's touches ([`touch`],
//! [`long_press`], [`tap`]), and a test tool's words ([`set_messages`]).
//!
//! egui_kittest's own harness opens a wgpu instance and device for each harness that
//! renders. Tests run in parallel, and a new Vulkan instance listing its adapters has the
//! loader unload the drivers that found no device, while other threads call into the
//! loader: naming an object with wgpu's debug labels, which a debug build turns on, crashed
//! there. One instance and device a binary, opened once without the labels, lists the
//! adapters once and names nothing. A harness whose frames draw a real session's draws on
//! a device of its own, opened the same way with the engine's limits ([`render_state_with`],
//! [`harness_on`]): the app's Guide screenshots, run alone.
//!
//! The harnesses draw their snapshots one at a time, so that on WARP, which draws on the
//! CPU, none waits for the others' longer than egui_kittest allows.

use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use eframe::egui_wgpu::{self, RenderState, RendererOptions, WgpuSetup, wgpu};
use egui::mutex::RwLock;
use egui::{
    Event, FullOutput, Modifiers, PointerButton, Pos2, TexturesDelta, TouchDeviceId, TouchId,
    TouchPhase,
};
use egui_kittest::wgpu::WgpuTestRenderer;
use egui_kittest::{Harness, HarnessBuilder, LazyRenderer, TestRenderer};

/// egui_kittest's harness builder, its snapshots drawn on the test binary's one device,
/// opened by the first harness that renders; a harness that never renders opens none.
pub fn harness<State>() -> HarnessBuilder<State> {
    harness_installing(|_| {})
}

/// [`harness`], `install` given its renderer's state as it is made, before its first
/// frame: for the paint callbacks' resources, which the app keeps in egui's renderer, as
/// the viewport's.
pub fn harness_installing<State>(
    install: impl FnOnce(&RenderState) + 'static,
) -> HarnessBuilder<State> {
    harness_on(|| shared().clone(), install)
}

/// [`harness_installing`], its snapshots drawn on the device of the render state `device`
/// gives, asked for by the first render, rather than the binary's: one
/// [`render_state_with`] opened, for a harness whose frames draw buffers of a session
/// running on that device.
#[expect(
    clippy::disallowed_methods,
    reason = "the one place a harness is made, on the binary's device or one opened here"
)]
pub fn harness_on<State>(
    device: impl FnOnce() -> RenderState + 'static,
    install: impl FnOnce(&RenderState) + 'static,
) -> HarnessBuilder<State> {
    Harness::builder().renderer(LazyRenderer::new(move || {
        let state = render_state(&device());
        install(&state);
        OneAtATime(WgpuTestRenderer::from_render_state(state))
    }))
}

/// A harness's renderer, which draws a snapshot only while no other harness of the binary
/// draws one. egui_kittest waits at most 10 s for a snapshot, and waits for everything
/// submitted to the device, other harnesses' snapshots included: on WARP, the software
/// adapter, which draws on the CPU, the snapshots of the tests running in parallel took
/// longer than that together. One at a time, each waits for its own.
struct OneAtATime(WgpuTestRenderer);

impl TestRenderer for OneAtATime {
    fn handle_delta(&mut self, delta: &mut TexturesDelta) {
        self.0.handle_delta(delta);
    }

    fn render(
        &mut self,
        ctx: &egui::Context,
        output: &FullOutput,
    ) -> Result<image::RgbaImage, String> {
        static DRAWING: Mutex<()> = Mutex::new(());
        let _alone = DRAWING.lock().unwrap_or_else(PoisonError::into_inner);
        self.0.render(ctx, output)
    }
}

/// The test binary's one device, which every harness draws on, opened as it is first
/// asked for: for a buffer of a test's own that a harness's frame names, as the photo's.
pub fn device() -> wgpu::Device {
    shared().device.clone()
}

/// The queue of the binary's one device ([`device`]): for a test that writes a buffer of
/// its own again after a harness drew it.
pub fn queue() -> wgpu::Queue {
    shared().queue.clone()
}

/// The binary's render state, opened once.
fn shared() -> &'static RenderState {
    static DEVICE: OnceLock<RenderState> = OnceLock::new();
    DEVICE.get_or_init(open)
}

/// A renderer's state of its own, as each harness needs, on `device`'s device.
fn render_state(device: &RenderState) -> RenderState {
    let renderer = egui_wgpu::Renderer::new(
        &device.device,
        device.target_format,
        RendererOptions::PREDICTABLE,
    );
    RenderState {
        renderer: Arc::new(RwLock::new(renderer)),
        ..device.clone()
    }
}

/// The device egui_kittest would open, on the adapter it would choose.
fn open() -> RenderState {
    opened(egui_kittest::wgpu::default_wgpu_setup())
}

/// A device of its own, on the adapter egui_kittest would choose, made by `descriptor` of
/// it, as the app's window asks for the engine's (`apertrust_engine::gpu::device_descriptor`):
/// for a real session's frames, which a harness on it ([`harness_on`]) draws.
pub fn render_state_with(
    descriptor: impl Fn(&wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> + Send + Sync + 'static,
) -> RenderState {
    let mut setup = egui_kittest::wgpu::default_wgpu_setup();
    if let WgpuSetup::CreateNew(new) = &mut setup {
        new.device_descriptor = Arc::new(descriptor);
    }
    opened(setup)
}

/// The device `setup` opens, with wgpu's debug labels off, as `WGPU_DEBUG=0` turns them
/// off; validation stays as the build has it. Opened under
/// `apertrust_base::testing::gpu_lock`, which the engine's test contexts take too, so that
/// none in the same binary, the app's, makes its instance alongside. Its instance loads
/// the engine's backends ([`backends`]), never GL unless `WGPU_BACKEND` names it.
fn opened(mut setup: WgpuSetup) -> RenderState {
    let _gpu = apertrust_base::testing::gpu_lock();
    if let WgpuSetup::CreateNew(new) = &mut setup {
        let descriptor = &mut new.instance_descriptor;
        descriptor.flags.remove(wgpu::InstanceFlags::DEBUG);
        descriptor.backends = backends(wgpu::Backends::from_env());
    }
    egui_kittest::wgpu::create_render_state(setup, RendererOptions::PREDICTABLE)
}

/// The backends a test's instance loads: `WGPU_BACKEND`'s, `asked`, where it is set, else
/// the engine's own (`apertrust_engine::gpu::instance_descriptor`), wgpu's primary ones,
/// with no GL, which the engine never loads (decision 82) and which, loaded with Vulkan
/// on Windows, crashed the snapshot tests. Never the browser's WebGPU, whose screenshots
/// egui_kittest cannot wait for.
fn backends(asked: Option<wgpu::Backends>) -> wgpu::Backends {
    asked.unwrap_or(wgpu::Backends::PRIMARY) - wgpu::Backends::BROWSER_WEBGPU
}

/// Makes `ctx`'s language `locale`, with `ftl`'s messages over its own: words a test's own
/// tool has that no locale file holds, as a message with a number in the language's
/// format.
pub fn set_messages(ctx: &egui::Context, locale: crate::Locale, ftl: &str) {
    let translator = Arc::new(crate::Translator::with_messages(locale, ftl));
    ctx.data_mut(|data| data.insert_temp(crate::translator_id(), translator));
}

/// A finger's touch at `pos` in `phase`, with the pointer's events egui-winit makes of the
/// first finger's, in a frame of its own: a cancel, as Android's back swipe makes, the
/// pointer gone with no release.
pub fn touch<State>(harness: &mut Harness<'_, State>, phase: TouchPhase, pos: Pos2) {
    harness.event(Event::Touch {
        device_id: TouchDeviceId(0),
        id: TouchId(0),
        phase,
        pos,
        force: None,
    });
    let button = |pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    match phase {
        TouchPhase::Start => {
            harness.event(Event::PointerMoved(pos));
            harness.event(button(true));
        }
        TouchPhase::Move => harness.event(Event::PointerMoved(pos)),
        TouchPhase::End => {
            harness.event(button(false));
            harness.event(Event::PointerGone);
        }
        TouchPhase::Cancel => harness.event(Event::PointerGone),
    }
    harness.step();
}

/// A finger held still at `pos` past egui's click duration, a long press, still down, in
/// frames as far apart as the harness steps.
pub fn long_press<State>(harness: &mut Harness<'_, State>, pos: Pos2) {
    touch(harness, TouchPhase::Start, pos);
    let duration = harness.ctx.options(|o| o.input_options.max_click_duration);
    // From the frame egui_kittest gives the press in, which may come after the touch's.
    let held = |i: &egui::InputState| i.pointer.press_start_time().map(|start| i.time - start);
    while harness.ctx.input(held).is_none_or(|held| held <= duration) {
        harness.step();
    }
    // The frames that draw what it held: an area new to egui is measured first, unseen.
    harness.step();
    harness.step();
}

/// A finger's tap at `pos`, let go in the next frame, and the frames it asks for.
pub fn tap<State>(harness: &mut Harness<'_, State>, pos: Pos2) {
    touch(harness, TouchPhase::Start, pos);
    touch(harness, TouchPhase::End, pos);
    harness.run();
}

/// [`harness`] `size` points at `scale` pixels a point, on `os`, with theme `which` in
/// `mode` installed: a bar's tests, drawn as each platform and mode draws it.
pub fn themed<State>(
    which: crate::Builtin,
    mode: crate::Mode,
    size: egui::Vec2,
    scale: f32,
    os: egui::os::OperatingSystem,
) -> HarnessBuilder<State> {
    harness()
        .with_size(size)
        .with_pixels_per_point(scale)
        .with_os(os)
        .with_context_setup(move |ctx| {
            crate::install(ctx, crate::Theme::builtin(which));
            crate::set_mode(ctx, mode);
        })
}

/// A press of the pointer's `button` at `at` with `modifiers` held, and its release, after
/// the frames that settle what was drawn.
pub fn press_at<State>(
    harness: &mut Harness<'_, State>,
    at: Pos2,
    button: PointerButton,
    modifiers: Modifiers,
) {
    harness.run_steps(30);
    harness.hover_at(at);
    for pressed in [true, false] {
        harness.event(Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers,
        });
    }
    harness.run();
}
