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

//! The main window's shadow on Wayland (decision 39; `docs/gui.md`, The main window's
//! shadow on Wayland), which a compositor does not draw round a window that decorates
//! itself.
//!
//! [`window_shadow`] draws it in four subsurfaces of the window's `wl_surface`, one along
//! each side, outside it, as winit's own Adwaita frame does: the window geometry winit sets
//! stays the surface, so the compositor maximises, tiles and snaps by the visible window.
//! Each strip has an empty input region, so a press on the shadow goes to what is below.
//! They are made on a guest connection to winit's display, as `instance`'s activation is,
//! kept until the loop ends ([`end_window_shadow`]), and drawn on the CPU into shared
//! memory, decoration and not image processing.
//!
//! The strips are in sync mode, so what [`window_shadow`] changes, called as the frame is
//! built, takes effect with the window's next commit, the present of that frame: a strip
//! moves in the same commit as the content of a new size. They are drawn again only when
//! the size, the scale or the look changes, and hidden by a null buffer.

#![cfg_attr(
    not(target_os = "linux"),
    allow(
        dead_code,
        reason = "the strips are drawn on Linux alone, and tested everywhere"
    )
)]

use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::Error;

/// The look of the window's shadow, in the window's logical pixels: the hosted dialogs' card's
/// (`egui::Shadow` and its margin), which the app scales by its zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// The room round the window the shadow is drawn in, on each side, rounded up to a
    /// whole logical pixel.
    pub margin: f32,
    pub offset: [f32; 2],
    /// The width of the shadow's ramp from full to none, across the shadow's edge.
    pub blur: f32,
    /// How far the shadow's shape lies beyond the window's edge, before the offset.
    pub spread: f32,
    /// The colour at full strength, premultiplied, in sRGB, as egui's `Color32`.
    pub color: [u8; 4],
}

/// Draws `shadow` round `window`, whose surface is `size` physical pixels at `scale`, or
/// hides it with `None`, from the window's next commit: on Wayland alone. Call it each frame,
/// on the thread that runs winit's loop, before the frame is presented; it changes nothing
/// while the size, scale and look stay as they were. Returns whether the shadow shows, false
/// off Wayland or where the compositor cannot make subsurfaces.
pub fn window_shadow(
    window: &(impl HasWindowHandle + HasDisplayHandle),
    size: [u32; 2],
    scale: f64,
    shadow: Option<Shadow>,
) -> Result<bool, Error> {
    #[cfg(target_os = "linux")]
    return linux::window_shadow(window, size, scale, shadow);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (window, size, scale, shadow);
        Ok(false)
    }
}

/// Lets go of what [`window_shadow`] keeps over winit's display, while that display is still
/// connected: call it as the event loop ends, on its thread, before winit's display goes.
/// Does nothing where nothing is kept, and off Linux.
pub fn end_window_shadow() {
    #[cfg(target_os = "linux")]
    linux::end();
}

/// A strip's place beside the window, in the window's logical pixels from its top left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

/// What the strips show: the window's logical size, the buffers' scale and the look.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Key {
    size: [u32; 2],
    scale: u32,
    shadow: Shadow,
}

/// What a frame does to the strips, from what they show and what is wanted.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Change {
    Keep,
    Hide,
    Draw(Key),
}

fn change(shown: Option<&Key>, wanted: Option<Key>) -> Change {
    match (shown, wanted) {
        (shown, Some(wanted)) if shown != Some(&wanted) => Change::Draw(wanted),
        (Some(_), None) => Change::Hide,
        _ => Change::Keep,
    }
}

/// What is wanted for a surface of `size` physical pixels at `scale`: nothing without a
/// shadow, or for a surface with no area yet.
fn wanted(size: [u32; 2], scale: f64, shadow: Option<Shadow>) -> Option<Key> {
    let shadow = shadow?;
    let size = logical(size, scale);
    let margin = shadow.margin.ceil();
    (size[0] > 0 && size[1] > 0 && margin >= 1.0).then(|| Key {
        size,
        scale: buffer_scale(scale),
        shadow: Shadow { margin, ..shadow },
    })
}

/// The surface's size in logical pixels, from winit's physical size: winit rounds the
/// logical size times the scale, so the logical size is that rounded back.
fn logical(size: [u32; 2], scale: f64) -> [u32; 2] {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    size.map(|side| (f64::from(side) / scale).round() as u32)
}

/// The strips' buffer scale, a whole number (`wl_surface.set_buffer_scale`): the scale
/// rounded up, which the compositor brings down to a fractional one.
fn buffer_scale(scale: f64) -> u32 {
    (scale.ceil() as u32).max(1)
}

/// The four strips round a window of logical `size`, `margin` wide: the top and bottom
/// across the corners, the left and right between them. None overlaps the window.
fn strips(size: [u32; 2], margin: u32) -> [Rect; 4] {
    let [width, height] = size;
    let m = margin as i32;
    [
        Rect {
            x: -m,
            y: -m,
            width: width + 2 * margin,
            height: margin,
        },
        Rect {
            x: -m,
            y: 0,
            width: margin,
            height,
        },
        Rect {
            x: width as i32,
            y: 0,
            width: margin,
            height,
        },
        Rect {
            x: -m,
            y: height as i32,
            width: width + 2 * margin,
            height: margin,
        },
    ]
}

/// The shadow's shape over a window of logical `size`, as egui draws a shadow (`epaint`'s
/// `Shadow::as_shape` and its feathered rectangle): the window's rectangle moved by the
/// offset and grown by the spread, its corners rounded by half the blur, faded linearly
/// across its edge over the blur's width, full half a blur inside and none half a blur
/// outside.
struct Shape {
    centre: [f32; 2],
    half: [f32; 2],
    radius: f32,
    blur: f32,
}

impl Shape {
    fn new(size: [f32; 2], shadow: &Shadow) -> Self {
        let half = size.map(|side| side / 2.0 + shadow.spread);
        let blur = shadow.blur.max(0.0);
        Shape {
            centre: [0, 1].map(|i| size[i] / 2.0 + shadow.offset[i]),
            half,
            radius: (blur / 2.0).min(half[0]).min(half[1]),
            blur,
        }
    }

    /// How far `at` lies along `axis` (0 across, 1 down) beyond the rounded corners'
    /// centres: at most 0 between them.
    fn beyond(&self, axis: usize, at: f32) -> f32 {
        (at - self.centre[axis]).abs() - self.half[axis] + self.radius
    }

    /// The strength, from 0 to 1, at a point [`Shape::beyond`] the corners' centres by `q`.
    fn strength(&self, q: [f32; 2]) -> f32 {
        if self.blur == 0.0 {
            return if q[0] <= 0.0 && q[1] <= 0.0 { 1.0 } else { 0.0 };
        }
        let [x, y] = q.map(|q| q.max(0.0));
        let distance = (x * x + y * y).sqrt() + q[0].max(q[1]).min(0.0) - self.radius;
        (0.5 - distance / self.blur).clamp(0.0, 1.0)
    }

    /// Whether the strength is the same wherever a coordinate lies between the corners'
    /// centres (`beyond` at most 0): so when the corners are rounded by half the blur,
    /// where every point between them on both axes is full.
    fn flat_between_corners(&self) -> bool {
        self.radius * 2.0 == self.blur
    }
}

/// The shadow's strength at `point`, in logical pixels from the window's top left, for a
/// window of logical `size`, from 0 to 1 ([`Shape`]).
#[cfg(test)]
fn strength(point: [f32; 2], size: [f32; 2], shadow: &Shadow) -> f32 {
    let shape = Shape::new(size, shadow);
    shape.strength([0, 1].map(|i| shape.beyond(i, point[i])))
}

/// `rect`'s pixels for a window of logical `size` at buffer scale `scale`, as `wl_shm`'s
/// ARGB8888 holds them: premultiplied, each pixel's bytes blue, green, red and alpha.
/// Between the corners, where the shadow's strength changes along one axis alone
/// ([`Shape::flat_between_corners`]), a pixel or a row is copied rather than worked out
/// again, in about a tenth of the time.
fn pixels(rect: Rect, size: [u32; 2], scale: u32, shadow: &Shadow, into: &mut Vec<u8>) {
    let shape = Shape::new(size.map(|side| side as f32), shadow);
    let flat = shape.flat_between_corners();
    let [r, g, b, a] = shadow.color.map(f32::from);
    let pixel = |q: [f32; 2]| {
        let s = shape.strength(q);
        [b, g, r, a].map(|channel| (channel * s).round() as u8)
    };
    let step = 1.0 / scale as f32;
    let width = (rect.width * scale) as usize;
    let mut flat_row = None;
    into.reserve(width * (rect.height * scale) as usize * 4);
    for row in 0..rect.height * scale {
        let qy = shape.beyond(1, rect.y as f32 + (row as f32 + 0.5) * step);
        let between = flat && qy <= 0.0;
        if between && let Some(start) = flat_row {
            into.extend_from_within(start..start + width * 4);
            continue;
        }
        if between {
            flat_row = Some(into.len());
        }
        let mut flat_pixel = None;
        for column in 0..width {
            let qx = shape.beyond(0, rect.x as f32 + (column as f32 + 0.5) * step);
            let bytes = if flat && qx <= 0.0 {
                *flat_pixel.get_or_insert_with(|| pixel([qx, qy]))
            } else {
                pixel([qx, qy])
            };
            into.extend_from_slice(&bytes);
        }
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::cell::RefCell;
    use std::io::Write as _;
    use std::mem::ManuallyDrop;
    use std::os::fd::AsFd as _;

    use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
    use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::{
        wl_buffer::{self, WlBuffer},
        wl_compositor::WlCompositor,
        wl_region::WlRegion,
        wl_registry::WlRegistry,
        wl_shm::{self, WlShm},
        wl_shm_pool::WlShmPool,
        wl_subcompositor::WlSubcompositor,
        wl_subsurface::WlSubsurface,
        wl_surface::WlSurface,
    };
    use wayland_client::{
        Connection, Dispatch, EventQueue, Proxy, QueueHandle,
        backend::{Backend, ObjectId, WaylandError},
        delegate_noop,
    };

    use super::{Change, Key, Shadow, change, pixels, strips, wanted};
    use crate::Error;

    /// The queue's state, which keeps nothing: the strips' buffers are destroyed as the
    /// compositor releases them, and every other event is ignored.
    struct Strips;

    impl Dispatch<WlRegistry, GlobalListContents> for Strips {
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

    impl Dispatch<WlBuffer, ()> for Strips {
        fn event(
            _: &mut Self,
            buffer: &WlBuffer,
            event: wl_buffer::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            // Each buffer is attached once, its memory never written again, so it goes
            // as the compositor lets go of it.
            if let wl_buffer::Event::Release = event {
                buffer.destroy();
            }
        }
    }

    delegate_noop!(Strips: ignore WlCompositor);
    delegate_noop!(Strips: ignore WlSubcompositor);
    delegate_noop!(Strips: ignore WlShm);
    delegate_noop!(Strips: ignore WlShmPool);
    delegate_noop!(Strips: ignore WlSurface);
    delegate_noop!(Strips: ignore WlSubsurface);
    delegate_noop!(Strips: ignore WlRegion);

    /// One strip: its surface, and the subsurface that places it beside the window's.
    struct Strip {
        surface: WlSurface,
        subsurface: WlSubsurface,
    }

    /// The strips made round one window's surface, with the globals they need and the
    /// queue their events come on, kept until the loop ends ([`end`]).
    struct Made {
        display: usize,
        surface: usize,
        connection: Connection,
        queue: EventQueue<Strips>,
        shm: WlShm,
        strips: [Strip; 4],
        shown: Option<Key>,
    }

    // Never dropped with the thread: by then winit's display may be gone, and dropping the
    // proxies and queue kept over it would touch it. Only `end` drops it; a start that ends
    // without it leaves it to the process's end.
    thread_local! {
        static KEPT: RefCell<Option<Kept>> = const { RefCell::new(None) };
    }

    /// What is known of the strips round a window's surface: made, or that the compositor
    /// cannot make them, so it is asked once, never at every frame.
    enum Kept {
        Made(ManuallyDrop<Box<Made>>),
        Unsupported(usize, usize),
    }

    impl Kept {
        /// The display and the surface it is known for.
        fn of(&self) -> (usize, usize) {
            match self {
                Kept::Made(made) => (made.display, made.surface),
                Kept::Unsupported(display, surface) => (*display, *surface),
            }
        }
    }

    pub(super) fn window_shadow(
        window: &(impl HasWindowHandle + HasDisplayHandle),
        size: [u32; 2],
        scale: f64,
        shadow: Option<Shadow>,
    ) -> Result<bool, Error> {
        let RawDisplayHandle::Wayland(display) = window.display_handle()?.as_raw() else {
            return Ok(false);
        };
        let RawWindowHandle::Wayland(surface) = window.window_handle()?.as_raw() else {
            return Ok(false);
        };
        let wanted = wanted(size, scale, shadow);
        let of = (
            display.display.as_ptr() as usize,
            surface.surface.as_ptr() as usize,
        );
        KEPT.with_borrow_mut(|kept| {
            let known = kept.as_ref().map(Kept::of);
            if known.is_none() {
                if wanted.is_none() {
                    return Ok(false);
                }
                // SAFETY: the display and the surface are winit's, from the window borrowed
                // for this call, made from inside winit's loop.
                *kept = Some(match unsafe { make(of) }? {
                    Some(made) => Kept::Made(ManuallyDrop::new(Box::new(made))),
                    None => Kept::Unsupported(of.0, of.1),
                });
            } else if known != Some(of) {
                // Another window's or display's, which the app never asks for, is left as
                // it is rather than dropped over a display that may be gone.
                return Ok(false);
            }
            let Some(Kept::Made(made)) = kept.as_mut() else {
                return Ok(false);
            };
            made.queue.dispatch_pending(&mut Strips)?;
            match change(made.shown.as_ref(), wanted) {
                Change::Keep => {}
                Change::Hide => {
                    for strip in &made.strips {
                        strip.surface.attach(None, 0, 0);
                        strip.surface.commit();
                    }
                    made.shown = None;
                }
                Change::Draw(key) => {
                    draw(made, &key)?;
                    made.shown = Some(key);
                }
            }
            match made.connection.flush() {
                // Queued, not lost: winit's loop sends it with its own next flush, before
                // the window's commit, which the strips wait for.
                Err(WaylandError::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                result => result?,
            }
            Ok(made.shown.is_some())
        })
    }

    /// Makes the four strips round the surface `of` names, on a guest connection to its
    /// display: none where the compositor has no subsurfaces or shared memory.
    ///
    /// # Safety
    ///
    /// `of` is winit's `wl_display` and its window's `wl_surface`, connected and live for as
    /// long as winit's loop runs and the window is not dropped, and this is called from
    /// inside that loop with the window borrowed.
    unsafe fn make(of: (usize, usize)) -> Result<Option<Made>, Error> {
        let (display, surface) = of;
        // SAFETY: the caller's. The `Backend` is a guest on winit's display; kept with the
        // proxies made over it until `end`, called as the loop ends, it is only used and
        // dropped from inside the loop, where the display is connected.
        let backend = unsafe { Backend::from_foreign_display(display as *mut _) };
        let connection = Connection::from_backend(backend);
        let (globals, queue) = registry_queue_init::<Strips>(&connection)?;
        let handle = queue.handle();
        let (Ok(compositor), Ok(subcompositor), Ok(shm)) = (
            globals.bind::<WlCompositor, _, _>(&handle, 3..=4, ()),
            globals.bind::<WlSubcompositor, _, _>(&handle, 1..=1, ()),
            globals.bind::<WlShm, _, _>(&handle, 1..=1, ()),
        ) else {
            return Ok(None);
        };
        // SAFETY: the surface is the window's own `wl_surface`, which winit destroys only as
        // the window is dropped; the window is borrowed for this whole call, beyond which
        // the proxy made from it is not used. The subsurfaces made on it outlive the call,
        // but only as protocol objects, which a destroyed parent leaves unmapped.
        let id = unsafe { ObjectId::from_ptr(WlSurface::interface(), surface as *mut _) }?;
        let parent = WlSurface::from_id(&connection, id)?;
        let empty = compositor.create_region(&handle, ());
        let strips = [(); 4].map(|()| {
            let surface = compositor.create_surface(&handle, ());
            // Sync, a subsurface's default, so what it is given waits for the window's commit.
            let subsurface = subcompositor.get_subsurface(&surface, &parent, &handle, ());
            subsurface.place_below(&parent);
            surface.set_input_region(Some(&empty));
            Strip {
                surface,
                subsurface,
            }
        });
        empty.destroy();
        subcompositor.destroy();
        Ok(Some(Made {
            display,
            surface,
            connection,
            queue,
            shm,
            strips,
            shown: None,
        }))
    }

    /// Draws the strips for `key` into a new memfd and gives them their buffers and places.
    fn draw(made: &Made, key: &Key) -> Result<(), Error> {
        let margin = key.shadow.margin as u32;
        let rects = strips(key.size, margin);
        let mut bytes = Vec::new();
        let mut offsets = [0; 4];
        for (rect, offset) in rects.iter().zip(&mut offsets) {
            *offset = bytes.len();
            pixels(*rect, key.size, key.scale, &key.shadow, &mut bytes);
        }
        let length = i32::try_from(bytes.len())
            .map_err(|_| std::io::Error::other("the shadow's buffers pass 2 GiB"))?;
        let fd = rustix::fs::memfd_create("apertrust-shadow", rustix::fs::MemfdFlags::CLOEXEC)
            .map_err(std::io::Error::from)?;
        let mut file = std::fs::File::from(fd);
        file.write_all(&bytes)?;
        let handle = made.queue.handle();
        let pool = made.shm.create_pool(file.as_fd(), length, &handle, ());
        let scale = key.scale as i32;
        for ((strip, rect), offset) in made.strips.iter().zip(rects).zip(offsets) {
            let (width, height) = (
                (rect.width * key.scale) as i32,
                (rect.height * key.scale) as i32,
            );
            let buffer = pool.create_buffer(
                offset as i32,
                width,
                height,
                width * 4,
                wl_shm::Format::Argb8888,
                &handle,
                (),
            );
            strip.subsurface.set_position(rect.x, rect.y);
            strip.surface.set_buffer_scale(scale);
            strip.surface.attach(Some(&buffer), 0, 0);
            strip.surface.damage(0, 0, i32::MAX, i32::MAX);
            strip.surface.commit();
        }
        // The buffers keep the pool's memory; the compositor has its own copy of the file.
        pool.destroy();
        Ok(())
    }

    /// [`super::end_window_shadow`] on Linux: the strips destroyed and what was kept
    /// dropped, while winit's display is connected.
    pub(super) fn end() {
        let kept = KEPT.with_borrow_mut(Option::take);
        if let Some(Kept::Made(made)) = kept {
            let made = ManuallyDrop::into_inner(made);
            for strip in &made.strips {
                strip.subsurface.destroy();
                strip.surface.destroy();
            }
            let _ = made.connection.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Change, Key, Rect, Shadow, change, logical, pixels, strength, strips, wanted};

    /// The hosted dialogs' look at a zoom of 1 (`dialog_host.rs`'s card).
    const LOOK: Shadow = Shadow {
        margin: 12.0,
        offset: [0.0, 2.0],
        blur: 12.0,
        spread: 1.0,
        color: [0, 0, 0, 153],
    };

    fn overlaps(a: Rect, b: Rect) -> bool {
        let (ax, ay, bx, by) = (a.x as i64, a.y as i64, b.x as i64, b.y as i64);
        ax < bx + i64::from(b.width)
            && bx < ax + i64::from(a.width)
            && ay < by + i64::from(b.height)
            && by < ay + i64::from(a.height)
    }

    /// At each scale the strips lie outside the window, overlap one another nowhere and
    /// cover the margin round it, their buffers whole pixels at the scale rounded up.
    #[test]
    fn the_strips_ring_the_window_at_each_scale() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
            let physical = [
                (1001.0f64 * scale).round() as u32,
                (701.0 * scale).round() as u32,
            ];
            let key = wanted(physical, scale, Some(LOOK)).unwrap();
            assert_eq!(key.size, [1001, 701], "at {scale}");
            assert_eq!(key.scale, scale.ceil() as u32, "at {scale}");
            let window = Rect {
                x: 0,
                y: 0,
                width: 1001,
                height: 701,
            };
            let rects = strips(key.size, key.shadow.margin as u32);
            for (i, a) in rects.iter().enumerate() {
                assert!(!overlaps(*a, window), "{a:?} at {scale}");
                for b in &rects[i + 1..] {
                    assert!(!overlaps(*a, *b), "{a:?} and {b:?}");
                }
                let mut bytes = Vec::new();
                pixels(*a, key.size, key.scale, &key.shadow, &mut bytes);
                let side = |s: u32| (s * key.scale) as usize;
                assert_eq!(bytes.len(), side(a.width) * side(a.height) * 4);
            }
            let area: u64 = rects
                .iter()
                .map(|r| u64::from(r.width) * u64::from(r.height))
                .sum();
            assert_eq!(area, 1025 * 725 - 1001 * 701);
        }
        assert_eq!(logical([0, 0], 1.5), [0, 0]);
    }

    /// The shadow fades from the window's edge to nothing within its margin, stronger below
    /// than above for its offset, the same left and right.
    #[test]
    fn the_shadow_fades_within_its_margin() {
        let size = [400.0, 300.0];
        let at = |x: f32, y: f32| strength([x, y], size, &LOOK);
        // Half a blur inside the spread edge it is full; at the edge half.
        assert_eq!(at(200.0, 150.0), 1.0);
        assert!((at(-1.0, 150.0) - 0.5).abs() < 1e-6);
        // Nothing half a blur beyond it, well inside the margin.
        assert_eq!(at(-7.0, 150.0), 0.0);
        assert_eq!(at(-12.0, 150.0), 0.0);
        assert_eq!(at(200.0, -12.0), 0.0);
        assert_eq!(at(200.0, 312.0), 0.0);
        // Falling away from the window.
        let row: Vec<f32> = (0..12).map(|i| at(-0.5 - i as f32, 150.0)).collect();
        assert!(row.windows(2).all(|w| w[0] >= w[1]), "{row:?}");
        assert!(row[0] > 0.4);
        // The offset moves it down; left and right mirror each other.
        assert!(at(200.0, 302.0) > at(200.0, -2.0));
        assert_eq!(at(-3.0, 150.0), at(403.0, 150.0));
        // The corners rounded: less at the diagonal than beside an edge.
        assert!(at(-2.0, 2.0 - 2.0) < at(-2.0, 150.0));
    }

    /// Copying between the corners gives what working out each pixel would, at each scale,
    /// and a window smaller than the blur, whose corners are rounded less, is worked out
    /// pixel by pixel.
    #[test]
    fn copied_pixels_are_those_worked_out() {
        for (size, scale) in [([400, 300], 1), ([401, 299], 2), ([97, 31], 3), ([5, 7], 2)] {
            let shadow = Shadow {
                color: [10, 20, 30, 200],
                ..LOOK
            };
            for rect in strips(size, 12) {
                let mut copied = Vec::new();
                pixels(rect, size, scale, &shadow, &mut copied);
                let step = 1.0 / scale as f32;
                let mut worked_out = Vec::new();
                for row in 0..rect.height * scale {
                    let y = rect.y as f32 + (row as f32 + 0.5) * step;
                    for column in 0..rect.width * scale {
                        let x = rect.x as f32 + (column as f32 + 0.5) * step;
                        let s = strength([x, y], size.map(|side| side as f32), &shadow);
                        let [r, g, b, a] = shadow.color.map(f32::from);
                        worked_out.extend([b, g, r, a].map(|c| (c * s).round() as u8));
                    }
                }
                assert_eq!(copied, worked_out, "{rect:?} of {size:?} at {scale}");
            }
        }
    }

    /// A pixel's bytes are the colour, premultiplied, times the strength, blue first.
    #[test]
    fn a_pixel_is_premultiplied_argb() {
        let shadow = Shadow {
            color: [10, 20, 30, 200],
            ..LOOK
        };
        let rect = Rect {
            x: -12,
            y: 0,
            width: 12,
            height: 1,
        };
        let mut bytes = Vec::new();
        pixels(rect, [400, 300], 1, &shadow, &mut bytes);
        // The pixel beside the window's left edge, its centre half a pixel out.
        let s = strength([-0.5, 0.5], [400.0, 300.0], &shadow);
        let last = &bytes[11 * 4..];
        let byte = |c: f32| (c * s).round() as u8;
        assert_eq!(last, [byte(30.0), byte(20.0), byte(10.0), byte(200.0)]);
        // The outermost, nothing.
        assert_eq!(&bytes[..4], [0, 0, 0, 0]);
    }

    /// The strips are drawn once for a size, scale and look, and again only as one
    /// changes; with no shadow wanted, as the app asks while maximised or in full screen,
    /// they are hidden, once.
    #[test]
    fn the_strips_change_only_with_what_they_show() {
        let key = |width| Key {
            size: [width, 300],
            scale: 1,
            shadow: LOOK,
        };
        assert_eq!(change(None, None), Change::Keep);
        assert_eq!(change(None, Some(key(400))), Change::Draw(key(400)));
        assert_eq!(change(Some(&key(400)), Some(key(400))), Change::Keep);
        assert_eq!(
            change(Some(&key(400)), Some(key(401))),
            Change::Draw(key(401))
        );
        let darker = Key {
            shadow: Shadow {
                color: [0, 0, 0, 200],
                ..LOOK
            },
            ..key(400)
        };
        assert_eq!(change(Some(&key(400)), Some(darker)), Change::Draw(darker));
        assert_eq!(change(Some(&key(400)), None), Change::Hide);
        // Nothing for no shadow, or a surface with no area yet.
        assert_eq!(wanted([800, 600], 2.0, None), None);
        assert_eq!(wanted([0, 600], 1.0, Some(LOOK)), None);
        // The margin a whole pixel, rounded up.
        let zoomed = Shadow {
            margin: 12.0 * 1.1,
            ..LOOK
        };
        let key = wanted([800, 600], 1.0, Some(zoomed)).unwrap();
        assert_eq!(key.shadow.margin, 14.0);
    }
}
