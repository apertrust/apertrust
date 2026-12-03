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

//! A touchpad's pinch on Wayland, which winit 0.30 does not read: it sends
//! `PinchGesture`, which egui turns into `Event::Zoom`, on macOS and iOS alone
//! (`docs/gui.md`, Zooming).
//!
//! [`Pinch`] binds `zwp_pointer_gestures_v1` over winit's own display, with a seat and a
//! pointer of its own, and adds up the steps of each pinch begun on the window's surface
//! into one zoom factor, which the app takes each frame ([`Pinch::take`]) as egui's
//! `Event::Zoom` would carry it. A thread of its own waits on its queue and wakes the app at
//! each step, since winit sees nothing of a pinch to wake it for. X11's gestures (XInput
//! 2.4) are not read, and macOS and Windows need nothing: winit reads macOS's, and Windows'
//! precision touchpad sends its pinch as Ctrl+scroll.

#![cfg_attr(
    not(target_os = "linux"),
    allow(
        dead_code,
        reason = "the pinch is read on Wayland alone, and its steps tested everywhere"
    )
)]

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::Error;

/// A touchpad's pinch read over the window's Wayland display, until it is dropped.
pub struct Pinch {
    #[cfg(target_os = "linux")]
    reading: linux::Reading,
}

impl Pinch {
    /// Starts reading the touchpad's pinch over `window`, `wake` called from a thread of its
    /// own at each step of a pinch on the window. None on X11, where the compositor has no
    /// pointer gestures, and off Linux. Call it on the thread that runs winit's loop, from
    /// inside it, and drop it there before winit's display goes, as the loop ends.
    pub fn start(
        window: &(impl HasWindowHandle + HasDisplayHandle),
        wake: impl Fn() + Send + 'static,
    ) -> Result<Option<Pinch>, Error> {
        #[cfg(target_os = "linux")]
        return Ok(linux::Reading::start(window, Box::new(wake))?.map(|reading| Pinch { reading }));
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (window, wake);
            Ok(None)
        }
    }

    /// The factor pinches on the window zoomed by since the last take: above 1 apart, below 1
    /// together, 1 for none.
    pub fn take(&self) -> f32 {
        #[cfg(target_os = "linux")]
        return self.reading.take();
        #[cfg(not(target_os = "linux"))]
        1.0
    }
}

/// The steps of one pinch: the scale each update gives, which the protocol counts from
/// the pinch's begin, turned into the factor since the update before. Only a pinch begun
/// on the window counts.
#[derive(Debug, Default)]
struct Steps {
    /// The scale of the last update of a pinch on the window, 1 at its begin; none outside
    /// one.
    last: Option<f64>,
}

impl Steps {
    fn begin(&mut self, on_window: bool) {
        self.last = on_window.then_some(1.0);
    }

    /// The factor since the update before, none outside a pinch on the window and for a
    /// scale that is not above 0, which no pinch has.
    fn update(&mut self, scale: f64) -> Option<f64> {
        let last = self.last?;
        if scale <= 0.0 {
            return None;
        }
        self.last = Some(scale);
        Some(scale / last)
    }

    /// A cancelled pinch keeps what it zoomed, as a pinch on macOS does.
    fn end(&mut self) {
        self.last = None;
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::thread::JoinHandle;

    use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
    use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::wl_callback::WlCallback;
    use wayland_client::protocol::wl_pointer::WlPointer;
    use wayland_client::protocol::wl_registry::WlRegistry;
    use wayland_client::protocol::wl_seat::{self, WlSeat};
    use wayland_client::protocol::wl_surface::WlSurface;
    use wayland_client::{
        Connection, Dispatch, Proxy, QueueHandle, WEnum,
        backend::{Backend, ObjectId},
    };
    use wayland_protocols::wp::pointer_gestures::zv1::client::{
        zwp_pointer_gesture_pinch_v1::{self, ZwpPointerGesturePinchV1},
        zwp_pointer_gestures_v1::ZwpPointerGesturesV1,
    };

    use super::Steps;
    use crate::Error;

    /// What the reading thread and the app share: the factor not yet taken, and whether
    /// the thread is to stop.
    #[derive(Default)]
    struct Shared {
        factor: Mutex<Option<f64>>,
        stop: AtomicBool,
    }

    /// The reading thread's state: the window's surface it counts pinches on, the gestures
    /// global, and the pointer and pinch it makes once the seat has a pointer.
    struct State {
        window: ObjectId,
        gestures: ZwpPointerGesturesV1,
        pointer: Option<WlPointer>,
        pinch: Option<ZwpPointerGesturePinchV1>,
        steps: Steps,
        shared: Arc<Shared>,
        wake: Box<dyn Fn() + Send>,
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

    impl Dispatch<WlSeat, ()> for State {
        /// The pointer and its pinch, made once the seat says it has a pointer: asking a
        /// seat that never had one for its pointer is a protocol error, which would end
        /// winit's connection too.
        fn event(
            state: &mut Self,
            seat: &WlSeat,
            event: wl_seat::Event,
            _: &(),
            _: &Connection,
            handle: &QueueHandle<Self>,
        ) {
            let wl_seat::Event::Capabilities {
                capabilities: WEnum::Value(capabilities),
            } = event
            else {
                return;
            };
            if capabilities.contains(wl_seat::Capability::Pointer) && state.pointer.is_none() {
                let pointer = seat.get_pointer(handle, ());
                state.pinch = Some(state.gestures.get_pinch_gesture(&pointer, handle, ()));
                state.pointer = Some(pointer);
            }
        }
    }

    /// Its own pointer's events, which winit's pointer has too.
    impl Dispatch<WlPointer, ()> for State {
        fn event(
            _: &mut Self,
            _: &WlPointer,
            _: <WlPointer as Proxy>::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<ZwpPointerGesturesV1, ()> for State {
        fn event(
            _: &mut Self,
            _: &ZwpPointerGesturesV1,
            _: <ZwpPointerGesturesV1 as Proxy>::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<ZwpPointerGesturePinchV1, ()> for State {
        fn event(
            state: &mut Self,
            _: &ZwpPointerGesturePinchV1,
            event: zwp_pointer_gesture_pinch_v1::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                zwp_pointer_gesture_pinch_v1::Event::Begin { surface, .. } => {
                    state.steps.begin(surface.id() == state.window);
                }
                zwp_pointer_gesture_pinch_v1::Event::Update { scale, .. } => {
                    if let Some(step) = state.steps.update(scale) {
                        let mut factor =
                            (state.shared.factor.lock()).unwrap_or_else(PoisonError::into_inner);
                        *factor = Some(factor.unwrap_or(1.0) * step);
                        drop(factor);
                        (state.wake)();
                    }
                }
                zwp_pointer_gesture_pinch_v1::Event::End { .. } => state.steps.end(),
                _ => {}
            }
        }
    }

    /// The stop's round trip, whose answer wakes the thread to see it.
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

    /// The reading thread, with what the app needs to take its factor and stop it.
    pub(super) struct Reading {
        shared: Arc<Shared>,
        connection: Connection,
        handle: QueueHandle<State>,
        thread: Option<JoinHandle<()>>,
    }

    impl Reading {
        /// [`super::Pinch::start`] on Linux.
        pub(super) fn start(
            window: &(impl HasWindowHandle + HasDisplayHandle),
            wake: Box<dyn Fn() + Send>,
        ) -> Result<Option<Reading>, Error> {
            let RawDisplayHandle::Wayland(display) = window.display_handle()?.as_raw() else {
                return Ok(None);
            };
            let RawWindowHandle::Wayland(surface) = window.window_handle()?.as_raw() else {
                return Ok(None);
            };
            // SAFETY: the `wl_display` is winit's, connected for as long as its event loop
            // runs, and this is called from inside it. The `Backend` is a guest on it; the
            // `Reading` that keeps it, and the thread that reads over it, are ended as it is
            // dropped, which the caller does inside the loop, before winit's display goes.
            let backend = unsafe { Backend::from_foreign_display(display.display.as_ptr().cast()) };
            let connection = Connection::from_backend(backend);
            let (globals, queue) = registry_queue_init::<State>(&connection)?;
            let handle = queue.handle();
            let (Ok(seat), Ok(gestures)) = (
                globals.bind::<WlSeat, _, _>(&handle, 1..=5, ()),
                globals.bind::<ZwpPointerGesturesV1, _, _>(&handle, 1..=3, ()),
            ) else {
                return Ok(None);
            };
            // SAFETY: the surface is the window's own `wl_surface`, which winit destroys only
            // as the window is dropped; its id is only compared with the surface a pinch
            // begins on, never used to send anything.
            let window = unsafe {
                ObjectId::from_ptr(WlSurface::interface(), surface.surface.as_ptr().cast())
            }?;
            let shared = Arc::new(Shared::default());
            let mut state = State {
                window,
                gestures,
                pointer: None,
                pinch: None,
                steps: Steps::default(),
                shared: Arc::clone(&shared),
                wake,
            };
            let reader = connection.clone();
            let thread = std::thread::Builder::new()
                .name("touchpad pinch".to_owned())
                .spawn(move || {
                    let mut queue = queue;
                    // The seat is kept with the thread: dropping it would not unbind it.
                    let _seat = seat;
                    while !state.shared.stop.load(Ordering::Acquire) {
                        if queue.blocking_dispatch(&mut state).is_err() {
                            break;
                        }
                    }
                    if let Some(pinch) = state.pinch.take() {
                        pinch.destroy();
                    }
                    if let Some(pointer) = state.pointer.take()
                        && pointer.version() >= 3
                    {
                        pointer.release();
                    }
                    if state.gestures.version() >= 2 {
                        state.gestures.release();
                    }
                    let _ = reader.flush();
                })?;
            Ok(Some(Reading {
                shared,
                connection,
                handle,
                thread: Some(thread),
            }))
        }

        /// [`super::Pinch::take`] on Linux.
        pub(super) fn take(&self) -> f32 {
            let mut factor = (self.shared.factor.lock()).unwrap_or_else(PoisonError::into_inner);
            factor.take().map_or(1.0, |factor| factor as f32)
        }
    }

    impl Drop for Reading {
        /// Stops the thread and waits for it, while winit's display is connected: a round
        /// trip on its queue wakes it to see the stop.
        fn drop(&mut self) {
            self.shared.stop.store(true, Ordering::Release);
            self.connection.display().sync(&self.handle, ());
            // Queued where the socket is full: winit's loop sends it with its own next flush.
            let _ = self.connection.flush();
            if let Some(thread) = self.thread.take() {
                let _ = thread.join();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Steps;

    /// Each update's scale, counted from the pinch's begin, gives the factor since the
    /// update before, so the steps multiply to the pinch's scale.
    #[test]
    fn a_pinch_s_steps_multiply_to_its_scale() {
        let mut steps = Steps::default();
        steps.begin(true);
        let factors: Vec<f64> = [1.25, 1.5, 1.2]
            .into_iter()
            .map(|scale| steps.update(scale).unwrap())
            .collect();
        for (factor, expected) in factors.iter().zip([1.25, 1.2, 0.8]) {
            assert!((factor - expected).abs() < 1e-12, "{factor}");
        }
        assert!((factors.iter().product::<f64>() - 1.2).abs() < 1e-12);
    }

    /// A pinch begun on another surface, one after its end and a scale of 0 zoom nothing; the
    /// next pinch on the window starts again from 1.
    #[test]
    fn only_a_pinch_on_the_window_zooms() {
        let mut steps = Steps::default();
        assert_eq!(steps.update(2.0), None);
        steps.begin(false);
        assert_eq!(steps.update(2.0), None);
        steps.begin(true);
        assert_eq!(steps.update(0.0), None);
        assert_eq!(steps.update(2.0), Some(2.0));
        steps.end();
        assert_eq!(steps.update(3.0), None);
        steps.begin(true);
        assert_eq!(steps.update(0.5), Some(0.5));
    }
}
