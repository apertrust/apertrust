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

//! The screen's colour on Wayland, through the colour-management protocol,
//! `wp_color_management_v1`, which winit 0.30 does not bind (decision 26; `docs/gui.md`,
//! Display colour), read over a guest connection to winit's display, on a thread of its own.
//!
//! - **The protocol offered:** the compositor converts the window. The window's surface is
//!   described as sRGB, or not at all, which the protocol has a compositor take as sRGB, so a
//!   compositor that manages colour converts it from sRGB to each output, following it
//!   between screens and through a change of profile, and the app's transform is none. Its
//!   offer and the window's preferred description, read again at each change, are logged.
//! - **No protocol**, as on a compositor without it: the screen is unknown, and the app takes sRGB.
//!
//! The window's surface is never described from here: the Vulkan driver's WSI takes the
//! surface's `wp_color_management_surface_v1` itself for the swapchain's colour space, sRGB,
//! NVIDIA's 595 describing it at its first present (sRGB's primaries, the first version's
//! `srgb`) and Mesa 26.2's leaving it undescribed, which the protocol asks a compositor to
//! take as sRGB; a second one for the same surface is a protocol error that ends winit's
//! connection. Only the manager and the
//! surface's feedback, of which a surface may have any number, are made. No `wl_output` is
//! bound either: the compositor would name it in `wl_surface.enter` to winit, whose toolkit
//! takes every output there for its own and panics on one that is not, so the screen's
//! output is not named.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;

use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
use wayland_client::backend::{Backend, ObjectId};
use wayland_client::globals::{GlobalList, GlobalListContents, registry_queue_init};
use wayland_client::protocol::wl_callback::WlCallback;
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum};
use wayland_protocols::wp::color_management::v1::client::{
    wp_color_management_surface_feedback_v1::{self, WpColorManagementSurfaceFeedbackV1},
    wp_color_manager_v1::{
        self, Feature, Primaries, RenderIntent, TransferFunction, WpColorManagerV1,
    },
    wp_image_description_info_v1::{self, WpImageDescriptionInfoV1},
    wp_image_description_v1::{self, WpImageDescriptionV1},
};

use crate::Error;
use crate::screen_colour::{Report, ScreenColour};

/// The versions of `wp_color_manager_v1` bound: version 2's `ready2` and `preferred_changed2`
/// carry 64-bit identities, and version 3 adds only Windows' BT.2100, which is not used.
const VERSIONS: std::ops::RangeInclusive<u32> = 1..=2;

/// How many round trips an image description is waited for: the compositor answers each at
/// once, so more means it never will.
const ROUND_TRIPS: usize = 4;

/// What the compositor offers, as `wp_color_manager_v1` lists it as it is bound, for the log.
#[derive(Debug, Default)]
struct Offer {
    intents: Vec<RenderIntent>,
    features: Vec<Feature>,
    transfer_functions: Vec<TransferFunction>,
    primaries: Vec<Primaries>,
}

impl Offer {
    /// What the log says of it, a line each, so each fits: the intents, features, transfer
    /// functions and primaries offered.
    fn about(&self) -> [String; 4] {
        [
            format!("intents: {}", names(&self.intents)),
            format!("features: {}", names(&self.features)),
            format!("TFs: {}", names(&self.transfer_functions)),
            format!("primaries: {}", names(&self.primaries)),
        ]
    }
}

fn names(list: &[impl std::fmt::Debug]) -> String {
    let names: Vec<_> = list.iter().map(|item| format!("{item:?}")).collect();
    if names.is_empty() {
        "none".to_owned()
    } else {
        names.join(", ")
    }
}

/// What `get_information` tells of an image description, for the log.
#[derive(Debug, Default)]
struct Info {
    primaries: Option<Primaries>,
    transfer_function: Option<TransferFunction>,
    /// The size of its ICC profile, whose file is not read.
    icc_size: Option<u32>,
    done: bool,
}

impl Info {
    /// What the log says of it.
    fn about(&self) -> String {
        let mut parts = Vec::new();
        if let Some(primaries) = self.primaries {
            parts.push(format!("{primaries:?}"));
        }
        if let Some(transfer_function) = self.transfer_function {
            parts.push(format!("{transfer_function:?}"));
        }
        if let Some(size) = self.icc_size {
            parts.push(format!("ICC profile of {size} bytes"));
        }
        if parts.is_empty() {
            "described otherwise".to_owned()
        } else {
            parts.join(", ")
        }
    }
}

/// What the watch's queue gathers.
#[derive(Default)]
struct State {
    offer: Offer,
    /// The window's preferred description waited for: ready, or failed, with why.
    described: Option<Result<(), String>>,
    /// What `get_information` has told of it so far.
    info: Option<Info>,
    /// Whether the window's preferred description changed since it was read.
    changed: bool,
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<WpColorManagerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpColorManagerV1,
        event: wp_color_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let offer = &mut state.offer;
        match event {
            wp_color_manager_v1::Event::SupportedIntent {
                render_intent: WEnum::Value(intent),
            } => offer.intents.push(intent),
            wp_color_manager_v1::Event::SupportedFeature {
                feature: WEnum::Value(feature),
            } => offer.features.push(feature),
            wp_color_manager_v1::Event::SupportedTfNamed {
                tf: WEnum::Value(tf),
            } => offer.transfer_functions.push(tf),
            wp_color_manager_v1::Event::SupportedPrimariesNamed {
                primaries: WEnum::Value(primaries),
            } => offer.primaries.push(primaries),
            _ => {}
        }
    }
}

impl Dispatch<WpImageDescriptionV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpImageDescriptionV1,
        event: wp_image_description_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let answer = match event {
            wp_image_description_v1::Event::Failed { cause, msg } => {
                Err(format!("{cause:?}, {msg}"))
            }
            wp_image_description_v1::Event::Ready { .. }
            | wp_image_description_v1::Event::Ready2 { .. } => Ok(()),
            _ => return,
        };
        state.described = Some(answer);
    }
}

impl Dispatch<WpImageDescriptionInfoV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpImageDescriptionInfoV1,
        event: wp_image_description_info_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let info = state.info.get_or_insert_default();
        match event {
            wp_image_description_info_v1::Event::IccFile { icc_size, .. } => {
                info.icc_size = Some(icc_size);
            }
            wp_image_description_info_v1::Event::PrimariesNamed {
                primaries: WEnum::Value(primaries),
            } => info.primaries = Some(primaries),
            wp_image_description_info_v1::Event::TfNamed {
                tf: WEnum::Value(tf),
            } => info.transfer_function = Some(tf),
            wp_image_description_info_v1::Event::Done => info.done = true,
            _ => {}
        }
    }
}

impl Dispatch<WpColorManagementSurfaceFeedbackV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpColorManagementSurfaceFeedbackV1,
        event: wp_color_management_surface_feedback_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wp_color_management_surface_feedback_v1::Event::PreferredChanged { .. }
            | wp_color_management_surface_feedback_v1::Event::PreferredChanged2 { .. } => {
                state.changed = true;
            }
            _ => {}
        }
    }
}

/// The stop's round trip, whose answer wakes the watch's thread to see it.
impl Dispatch<WlCallback, ()> for State {
    fn event(
        _: &mut Self,
        _: &WlCallback,
        _: <WlCallback as Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

/// [`crate::ScreenWatch::start`] on Wayland: a thread of its own, over a guest connection to
/// `window`'s display, reports the window converted by the compositor where it offers colour
/// management, and logs its offer and the window's preferred description at each change.
/// None off Wayland.
pub(crate) fn watch(
    window: &(impl HasWindowHandle + HasDisplayHandle),
    report: &Report,
) -> Result<Option<Watch>, Error> {
    let RawDisplayHandle::Wayland(display) = window.display_handle()?.as_raw() else {
        return Ok(None);
    };
    let RawWindowHandle::Wayland(surface) = window.window_handle()?.as_raw() else {
        return Ok(None);
    };
    // SAFETY: the `wl_display` is winit's, connected for as long as its event loop runs, and
    // this is called from inside it. The `Backend` is a guest on it; the `Watch` that keeps
    // it, and the thread that reads over it, are ended as it is dropped, which the caller
    // does inside the loop, before winit's display goes.
    let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
    let connection = Connection::from_backend(backend);
    // SAFETY: the surface is the window's own `wl_surface`, which winit destroys only as the
    // window is dropped, after the watch the caller keeps beside it; it is only asked for
    // its feedback, never described.
    let surface =
        unsafe { ObjectId::from_ptr(WlSurface::interface(), surface.surface.as_ptr().cast()) }?;
    let surface = WlSurface::from_id(&connection, surface)?;
    let (globals, queue) = registry_queue_init::<State>(&connection)?;
    let handle = queue.handle();
    let stop = Arc::new(AtomicBool::new(false));
    let following = Following {
        connection: connection.clone(),
        queue,
        stop: Arc::clone(&stop),
        report: report.clone(),
    };
    let thread = std::thread::Builder::new()
        .name("screen colour".to_owned())
        .spawn(move || following.run(&globals, &surface))
        .map_err(Error::Thread)?;
    Ok(Some(Watch {
        stop,
        connection,
        handle,
        thread: Some(thread),
    }))
}

/// The watch's thread, with what is needed to stop it.
pub(crate) struct Watch {
    stop: Arc<AtomicBool>,
    connection: Connection,
    handle: QueueHandle<State>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Watch {
    /// Stops the thread and waits for it, while winit's display is connected: a round trip
    /// on its queue wakes it to see the stop.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.connection.display().sync(&self.handle, ());
        // Queued where the socket is full: winit's loop sends it with its own next flush.
        let _ = self.connection.flush();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What the watch's thread works with.
struct Following {
    connection: Connection,
    queue: EventQueue<State>,
    stop: Arc<AtomicBool>,
    report: Report,
}

impl Following {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    /// Binds the colour manager and reports the window converted, then logs its offer and
    /// the window's preferred description each time the compositor changes it, until stopped.
    fn run(mut self, globals: &GlobalList, surface: &WlSurface) {
        let handle = self.queue.handle();
        let mut state = State::default();
        let Ok(manager) = globals.bind::<WpColorManagerV1, _, _>(&handle, VERSIONS, ()) else {
            let why = "the compositor offers no colour management (wp_color_manager_v1)";
            tracing::debug!(target: "gpu", "screen colour: unknown, sRGB: {why}");
            self.report.send(ScreenColour::Unknown {
                why: why.to_owned(),
            });
            return;
        };
        // The offer, which the manager lists as it is bound, ending with `done`.
        if let Err(e) = self.queue.roundtrip(&mut state) {
            let why = format!("the compositor's colour management not read: {e}");
            self.report.send(ScreenColour::Unknown { why });
            return;
        }
        let version = manager.version();
        tracing::debug!(target: "gpu", "wayland colour manager v{version}");
        for offered in state.offer.about() {
            tracing::debug!(target: "gpu", "colour manager {offered}");
        }
        let by = "the compositor, from the window's sRGB".to_owned();
        tracing::debug!(target: "gpu", "screen colour: system-managed, converted by {by}");
        self.report.send(ScreenColour::SystemConverts { by });
        let feedback = manager.get_surface_feedback(surface, &handle, ());
        state.changed = true;
        while !self.stopped() {
            if state.changed {
                state.changed = false;
                if let Err(e) = self.preferred(&feedback, &mut state) {
                    tracing::warn!(target: "gpu", "screen colour not read: {e}");
                    break;
                }
            }
            if self.stopped() || self.queue.blocking_dispatch(&mut state).is_err() {
                break;
            }
        }
        feedback.destroy();
        manager.destroy();
        let _ = self.connection.flush();
    }

    /// Logs the window's preferred description.
    fn preferred(
        &mut self,
        feedback: &WpColorManagementSurfaceFeedbackV1,
        state: &mut State,
    ) -> Result<(), Error> {
        let handle = self.queue.handle();
        let description = feedback.get_preferred(&handle, ());
        match read(&description, &mut self.queue, state)? {
            Ok(info) => {
                let about = info.about();
                tracing::debug!(target: "gpu", "window's preferred description: {about}");
            }
            Err(why) => {
                tracing::debug!(target: "gpu", "window's preferred description: none, {why}")
            }
        }
        Ok(())
    }
}

/// Waits for `description`, then reads what `get_information` tells of it, and destroys it:
/// its information, or why it failed. Only for a description that allows `get_information`,
/// as a surface's preferred one does.
fn read(
    description: &WpImageDescriptionV1,
    queue: &mut EventQueue<State>,
    state: &mut State,
) -> Result<Result<Info, String>, Error> {
    if let Err(why) = wait(queue, state)? {
        description.destroy();
        return Ok(Err(why));
    }
    state.info = None;
    let _ = description.get_information(&queue.handle(), ());
    for _ in 0..ROUND_TRIPS {
        if state.info.as_ref().is_some_and(|info| info.done) {
            break;
        }
        queue.roundtrip(state)?;
    }
    description.destroy();
    let info = state.info.take().unwrap_or_default();
    if !info.done {
        return Ok(Err("no information".to_owned()));
    }
    Ok(Ok(info))
}

/// Waits for the image description asked for to be ready or to fail.
fn wait(queue: &mut EventQueue<State>, state: &mut State) -> Result<Result<(), String>, Error> {
    for _ in 0..ROUND_TRIPS {
        if let Some(answer) = state.described.take() {
            return Ok(answer);
        }
        queue.roundtrip(state)?;
    }
    Ok(state
        .described
        .take()
        .unwrap_or_else(|| Err("no answer".to_owned())))
}
