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

//! Windows' native hit testing for the title bar the app draws (`docs/gui.md`, Windows'
//! and Linux's frames; decision 39). The app publishes each frame where the Toolbar's empty
//! areas, its maximise button and the bands that resize the window are ([`HitMap`]), and a
//! subclass of the window's procedure answers `WM_NCHITTEST` from it ([`hit`]), so Windows
//! treats them as its own caption, maximise button and sizing border: its move with Aero
//! Snap, its double-click and its resize cursors, and on Windows 11 the snap layouts flyout
//! over the maximise button.
//!
//! The app still draws and runs the maximise button: the subclass hands its non-client
//! hover, press and release to the app ([`CaptionEvent`]), which feeds them to egui. A
//! right-click on the caption, which Windows would answer with its window menu, comes to
//! the app too, for the toolbar menu (decision 92).
//!
//! The map and [`hit`] are platform-free, so their tests run everywhere; elsewhere
//! [`hit_test`] installs nothing.

use raw_window_handle::HasWindowHandle;

use crate::Error;

/// A rectangle in the window's physical pixels from its client area's top left: its left
/// and top edges inside it, its right and bottom ones outside.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PixelRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PixelRect {
    /// Whether the pixel at `at`, `(x, y)`, is inside.
    pub fn contains(self, (x, y): (i32, i32)) -> bool {
        self.left <= x && x < self.right && self.top <= y && y < self.bottom
    }
}

/// Where the window's title bar is, as the app last drew it, in the window's physical
/// pixels from its client area's top left. The default, empty, leaves the whole window to
/// the app.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HitMap {
    /// The title bar: the Toolbar's, or the start window's strip.
    pub caption: Option<PixelRect>,
    /// The controls inside the title bar with egui's margin round each, which stay the
    /// app's.
    pub holes: Vec<PixelRect>,
    /// The maximise button.
    pub maximise: Option<PixelRect>,
    /// The width of the bands inside the window's edges that resize it; none while it
    /// cannot be resized.
    pub band: Option<i32>,
}

/// One of the window's edges or corners, which a band resizes it from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// What a point of the window is to Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// The app's: Windows answers it itself.
    Client,
    /// The title bar's empty areas: `HTCAPTION`.
    Caption,
    /// The maximise button: `HTMAXBUTTON`.
    Maximise,
    /// A band that resizes the window: `HTLEFT` and the rest.
    Edge(Edge),
}

/// What the point `at` of a window whose client area is `size` is, as `map` says, in
/// physical pixels: a resize band first, then the maximise button, then the caption less
/// its holes; anything else, and anything outside the client area, is the client's.
pub fn hit(map: &HitMap, at: (i32, i32), size: (i32, i32)) -> Hit {
    let ((x, y), (width, height)) = (at, size);
    if x < 0 || y < 0 || x >= width || y >= height {
        return Hit::Client;
    }
    if let Some(band) = map.band.filter(|band| *band > 0) {
        let (west, east) = (x < band, x >= width - band);
        let (north, south) = (y < band, y >= height - band);
        let edge = match (north, south, west, east) {
            (true, _, true, _) => Some(Edge::TopLeft),
            (true, _, _, true) => Some(Edge::TopRight),
            (_, true, true, _) => Some(Edge::BottomLeft),
            (_, true, _, true) => Some(Edge::BottomRight),
            (true, ..) => Some(Edge::Top),
            (_, true, ..) => Some(Edge::Bottom),
            (_, _, true, _) => Some(Edge::Left),
            (_, _, _, true) => Some(Edge::Right),
            _ => None,
        };
        if let Some(edge) = edge {
            return Hit::Edge(edge);
        }
    }
    if map.maximise.is_some_and(|button| button.contains(at)) {
        return Hit::Maximise;
    }
    let caption = map.caption.is_some_and(|bar| bar.contains(at));
    if caption && !map.holes.iter().any(|hole| hole.contains(at)) {
        return Hit::Caption;
    }
    Hit::Client
}

/// What the pointer did to the window's non-client parts, for the app to feed egui.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptionEvent {
    /// The pointer came onto the maximise button, or left it.
    Hover(bool),
    /// The maximise button pressed, or double-clicked.
    Press,
    /// The maximise button let go of, where it was pressed and the pointer never left it.
    Release,
    /// The caption right-clicked, at this point of the client area in physical pixels.
    Menu((i32, i32)),
}

/// The window's hit testing, while it lasts: removed as it drops. Where it could not be
/// installed, as off Windows, it ignores what it is given.
pub struct HitTesting {
    #[cfg(windows)]
    subclass: Option<windows::Subclass>,
}

impl HitTesting {
    /// Hit testing that answers nothing.
    fn none() -> HitTesting {
        HitTesting {
            #[cfg(windows)]
            subclass: None,
        }
    }

    /// Whether Windows asks it: the app's own resize bands then give way.
    pub fn installed(&self) -> bool {
        #[cfg(windows)]
        return self.subclass.is_some();
        #[cfg(not(windows))]
        false
    }

    /// Answers Windows from `map` from now on, until the next.
    pub fn publish(&self, map: HitMap) {
        #[cfg(windows)]
        if let Some(subclass) = &self.subclass {
            subclass.publish(map);
        }
        #[cfg(not(windows))]
        let _ = map;
    }

    /// What the pointer did to the maximise button and the caption since the last look, in
    /// order.
    pub fn take_events(&self) -> Vec<CaptionEvent> {
        #[cfg(windows)]
        if let Some(subclass) = &self.subclass {
            return subclass.take_events();
        }
        Vec::new()
    }
}

/// Installs the window's hit testing (Windows): a subclass of its procedure that answers
/// `WM_NCHITTEST` from the map last published, empty at first, and queues the maximise
/// button's and the caption's [`CaptionEvent`]s, calling `wake` at each so the app draws a
/// frame. Elsewhere it installs nothing, and the [`HitTesting`] returned ignores what it is
/// given. Call it on the window's thread, once the window exists.
pub fn hit_test(window: &impl HasWindowHandle, wake: Box<dyn Fn()>) -> Result<HitTesting, Error> {
    let handle = window.window_handle()?;
    #[cfg(windows)]
    if let raw_window_handle::RawWindowHandle::Win32(handle) = handle.as_raw() {
        let subclass = windows::Subclass::install(handle.hwnd.get() as _, wake)?;
        return Ok(HitTesting {
            subclass: Some(subclass),
        });
    }
    let _ = (handle, wake);
    Ok(HitTesting::none())
}

#[cfg(windows)]
mod windows {
    use std::cell::{Cell, RefCell};

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
    };
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClientRect, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTLEFT, HTMAXBUTTON,
        HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, WM_NCDESTROY, WM_NCHITTEST, WM_NCLBUTTONDBLCLK,
        WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE, WM_NCRBUTTONDBLCLK,
        WM_NCRBUTTONDOWN, WM_NCRBUTTONUP,
    };

    use super::{CaptionEvent, Edge, Hit, HitMap, hit};
    use crate::Error;

    /// The subclass's id among the window's subclasses.
    const ID: usize = 0x4150_4854;

    /// What the subclass reads and writes, boxed, its address the subclass's `dwRefData`.
    struct Shared {
        state: RefCell<State>,
        /// Wakes the app for the events queued.
        wake: Box<dyn Fn()>,
        /// Whether the window removed the subclass as it was destroyed.
        removed: Cell<bool>,
    }

    #[derive(Default)]
    struct State {
        map: HitMap,
        events: Vec<CaptionEvent>,
        /// Whether the pointer is on the maximise button.
        hovered: bool,
        /// Whether the maximise button is pressed, not yet let go of.
        pressed: bool,
    }

    /// The subclass installed on a window, removed as it drops, unless the window has
    /// gone first.
    pub(super) struct Subclass {
        window: HWND,
        shared: Box<Shared>,
    }

    impl Subclass {
        pub(super) fn install(window: HWND, wake: Box<dyn Fn()>) -> Result<Subclass, Error> {
            let shared = Box::new(Shared {
                state: RefCell::default(),
                wake,
                removed: Cell::new(false),
            });
            let data = std::ptr::from_ref::<Shared>(&shared) as usize;
            // SAFETY: the window is live and this is its thread, as the caller is told;
            // `data` points at the box, which stays where it is until the subclass is
            // removed, by `Drop` before the box is freed or by the window as it goes.
            let installed = unsafe { SetWindowSubclass(window, Some(procedure), ID, data) };
            if installed == 0 {
                return Err(Error::Subclass);
            }
            Ok(Subclass { window, shared })
        }

        /// Takes `map`; one with no maximise button drops a press on it under way, so its
        /// release, once the button is back, clicks nothing.
        pub(super) fn publish(&self, map: HitMap) {
            if let Ok(mut state) = self.shared.state.try_borrow_mut() {
                state.pressed &= map.maximise.is_some();
                state.map = map;
            }
        }

        pub(super) fn take_events(&self) -> Vec<CaptionEvent> {
            (self.shared.state.try_borrow_mut())
                .map(|mut state| std::mem::take(&mut state.events))
                .unwrap_or_default()
        }
    }

    impl Drop for Subclass {
        fn drop(&mut self) {
            if !self.shared.removed.get() {
                // SAFETY: the subclass this installed, on the window's thread; the box it
                // points at is freed only after this.
                unsafe { RemoveWindowSubclass(self.window, Some(procedure), ID) };
            }
        }
    }

    /// The subclass's procedure: what [`answer`] answers, every other message to the
    /// window's own procedure.
    unsafe extern "system" fn procedure(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        data: usize,
    ) -> LRESULT {
        // SAFETY: `data` is the address of the `Shared` boxed by `Subclass::install`, alive
        // while the subclass is installed.
        let shared = unsafe { &*(data as *const Shared) };
        if message == WM_NCDESTROY {
            // SAFETY: the window's own thread, in its last message.
            unsafe { RemoveWindowSubclass(window, Some(procedure), ID) };
            shared.removed.set(true);
        } else if let Some(answered) = answer(window, message, wparam, lparam, shared) {
            return answered;
        }
        // SAFETY: the message as the window was sent it, from within its subclass.
        unsafe { DefSubclassProc(window, message, wparam, lparam) }
    }

    /// The answer to `message` where it is the subclass's, else None: the hit test from
    /// the map, and the maximise button's and the caption's presses, which Windows' own
    /// procedure would draw and track as a classic caption button's or answer with its
    /// window menu, taken only while the map has that button or a caption, so with the
    /// system's title bar, whose map is empty, its own buttons and menu are Windows'. The
    /// pointer's moves are only noted. While the state is borrowed, every message is the
    /// window's own.
    fn answer(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        shared: &Shared,
    ) -> Option<LRESULT> {
        let on = |code: u32| wparam == code as WPARAM;
        // Whether the map has the maximise button and a caption, whose presses are ours.
        let (maximise, caption) = (shared.state.try_borrow())
            .map(|state| (state.map.maximise.is_some(), state.map.caption.is_some()))
            .unwrap_or((false, false));
        match message {
            WM_NCHITTEST => {
                let at = client_point(window, lparam)?;
                let size = client_size(window)?;
                let state = shared.state.try_borrow().ok()?;
                let code = match hit(&state.map, at, size) {
                    Hit::Client => return None,
                    Hit::Caption => HTCAPTION,
                    Hit::Maximise => HTMAXBUTTON,
                    Hit::Edge(edge) => edge_code(edge),
                };
                Some(code as LRESULT)
            }
            WM_NCMOUSEMOVE | WM_NCMOUSELEAVE => {
                let over = message == WM_NCMOUSEMOVE && on(HTMAXBUTTON);
                let mut state = shared.state.try_borrow_mut().ok()?;
                if over != state.hovered {
                    state.hovered = over;
                    // A press under way ends with the pointer leaving, clicking nothing.
                    state.pressed &= over;
                    state.events.push(CaptionEvent::Hover(over));
                    drop(state);
                    if over {
                        track_leave(window);
                    }
                    (shared.wake)();
                }
                None
            }
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if maximise && on(HTMAXBUTTON) => {
                let mut state = shared.state.try_borrow_mut().ok()?;
                state.pressed = true;
                state.events.push(CaptionEvent::Press);
                drop(state);
                (shared.wake)();
                Some(0)
            }
            WM_NCLBUTTONUP if maximise && on(HTMAXBUTTON) => {
                let mut state = shared.state.try_borrow_mut().ok()?;
                let released = std::mem::take(&mut state.pressed);
                if released {
                    state.events.push(CaptionEvent::Release);
                }
                drop(state);
                if released {
                    (shared.wake)();
                }
                Some(0)
            }
            // The window menu Windows would open: none on the maximise button, as on the
            // other caption buttons, and the toolbar menu on the caption, as it lets go.
            WM_NCRBUTTONDOWN | WM_NCRBUTTONDBLCLK
                if (caption && on(HTCAPTION)) || (maximise && on(HTMAXBUTTON)) =>
            {
                Some(0)
            }
            WM_NCRBUTTONUP if maximise && on(HTMAXBUTTON) => Some(0),
            WM_NCRBUTTONUP if caption && on(HTCAPTION) => {
                let at = client_point(window, lparam)?;
                let mut state = shared.state.try_borrow_mut().ok()?;
                state.events.push(CaptionEvent::Menu(at));
                drop(state);
                (shared.wake)();
                Some(0)
            }
            _ => None,
        }
    }

    /// The code Windows takes for `edge`.
    fn edge_code(edge: Edge) -> u32 {
        match edge {
            Edge::Left => HTLEFT,
            Edge::Right => HTRIGHT,
            Edge::Top => HTTOP,
            Edge::Bottom => HTBOTTOM,
            Edge::TopLeft => HTTOPLEFT,
            Edge::TopRight => HTTOPRIGHT,
            Edge::BottomLeft => HTBOTTOMLEFT,
            Edge::BottomRight => HTBOTTOMRIGHT,
        }
    }

    /// The point on the screen `lparam` holds, as `GET_X_LPARAM` and `GET_Y_LPARAM` read
    /// it, a signed 16-bit x and y, in the window's client area's pixels.
    fn client_point(window: HWND, lparam: LPARAM) -> Option<(i32, i32)> {
        let mut point = POINT {
            x: i32::from(lparam as u16 as i16),
            y: i32::from((lparam >> 16) as u16 as i16),
        };
        // SAFETY: a live window, and a point alive for the call.
        let converted = unsafe { ScreenToClient(window, &raw mut point) };
        (converted != 0).then_some((point.x, point.y))
    }

    /// The window's client area's size, in pixels.
    fn client_size(window: HWND) -> Option<(i32, i32)> {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: a live window, and a rectangle alive for the call.
        let read = unsafe { GetClientRect(window, &raw mut rect) };
        (read != 0).then_some((rect.right - rect.left, rect.bottom - rect.top))
    }

    /// Asks Windows for `WM_NCMOUSELEAVE` once the pointer leaves the window's non-client
    /// parts, the maximise button among them.
    fn track_leave(window: HWND) {
        let mut track = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE | TME_NONCLIENT,
            hwndTrack: window,
            dwHoverTime: 0,
        };
        // SAFETY: a live window, and a structure of the size it says, alive for the call.
        unsafe { TrackMouseEvent(&raw mut track) };
    }
}

#[cfg(test)]
mod tests;
