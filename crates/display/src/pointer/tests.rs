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

use raw_window_handle::{HandleError, WindowHandle};

use super::*;

const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

/// The side of the synthetic arrows.
const SIDE: u32 = 32;

/// Whether (x, y) is inside the synthetic arrow: a wedge from its tip at (4, 4) down to
/// row 27, widening by a pixel every second row.
fn inside(x: i32, y: i32) -> bool {
    (4..28).contains(&y) && x >= 4 && x <= 4 + (y - 4) / 2
}

/// A 32-pixel arrow filled with `fill` and outlined with `outline` a pixel wide, with a
/// soft shadow down and right of it, and a grey antialiased fringe outside the outline,
/// where `soft`.
fn arrow(fill: [u8; 4], outline: [u8; 4], soft: bool) -> Vec<u8> {
    let mut rgba = vec![0; (SIDE * SIDE * 4) as usize];
    let mut put = |x: i32, y: i32, colour: [u8; 4]| {
        let at = (y as usize * SIDE as usize + x as usize) * 4;
        rgba[at..at + 4].copy_from_slice(&colour);
    };
    for y in 0..SIDE as i32 {
        for x in 0..SIDE as i32 {
            let edge = [(-1, 0), (1, 0), (0, -1), (0, 1)]
                .iter()
                .any(|(dx, dy)| !inside(x + dx, y + dy));
            if inside(x, y) {
                put(x, y, if edge { outline } else { fill });
            } else if soft && inside(x - 2, y - 2) {
                put(x, y, [0, 0, 0, 70]);
            } else if soft && inside(x - 1, y) {
                put(x, y, [128, 128, 128, 160]);
            }
        }
    }
    rgba
}

#[test]
fn an_arrow_s_fill_and_outline_are_sampled() {
    for (fill, outline) in [(BLACK, WHITE), (WHITE, BLACK), ([0, 160, 255, 255], BLACK)] {
        for soft in [false, true] {
            assert_eq!(
                sample(&arrow(fill, outline, soft), [SIDE, SIDE]),
                Some((fill, outline)),
                "{fill:?} in {outline:?}, soft {soft}"
            );
        }
    }
}

#[test]
fn an_arrow_s_colours_are_opaque_whatever_its_alpha() {
    let mut rgba = arrow(BLACK, WHITE, false);
    for pixel in rgba
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .filter(|pixel| pixel[3] == 255)
    {
        pixel[3] = 240;
    }
    assert_eq!(sample(&rgba, [SIDE, SIDE]), Some((BLACK, WHITE)));
}

#[test]
fn an_empty_or_tiny_image_has_no_colours() {
    let empty = vec![0; (SIDE * SIDE * 4) as usize];
    assert_eq!(sample(&empty, [SIDE, SIDE]), None);
    // 15 opaque pixels, a 5 × 3 block.
    let mut few = empty.clone();
    for y in 0..3 {
        for x in 0..5 {
            let at = (y * SIDE as usize + x) * 4;
            few[at..at + 4].copy_from_slice(&BLACK);
        }
    }
    assert_eq!(sample(&few, [SIDE, SIDE]), None);
    // Pixels that are not the size's.
    assert_eq!(sample(&arrow(BLACK, WHITE, false), [SIDE, SIDE - 1]), None);
    assert_eq!(sample(&[], [0, 0]), None);
}

#[test]
fn an_outline_with_nothing_inside_has_no_fill() {
    // A band two pixels high, every pixel at an edge.
    let mut rgba = vec![0; (SIDE * SIDE * 4) as usize];
    for y in 4..6 {
        for x in 0..SIDE as usize {
            let at = (y * SIDE as usize + x) * 4;
            rgba[at..at + 4].copy_from_slice(&WHITE);
        }
    }
    assert_eq!(sample(&rgba, [SIDE, SIDE]), None);
}

#[test]
fn cursor_base_size_is_the_box_at_the_display_s_scale() {
    for (base, dpi, size) in [
        (32, 96, 32.0),
        (32, 144, 48.0),
        (32, 192, 64.0),
        (48, 96, 48.0),
        (48, 144, 72.0),
        (48, 192, 96.0),
        (64, 96, 64.0),
        (64, 144, 96.0),
        (64, 192, 128.0),
        (256, 96, 256.0),
        (256, 144, 384.0),
        (256, 192, 512.0),
    ] {
        let scale = dpi as f32 / 96.0;
        assert_eq!(
            windows_size(Some(base), scale),
            (size, "CursorBaseSize"),
            "{base} at {dpi}"
        );
    }
    assert_eq!(windows_size(None, 1.5), (48.0, "default"));
    assert_eq!(windows_size(Some(0), 2.0), (64.0, "default"));
}

#[test]
fn kcminputrc_s_mouse_group_gives_the_size_and_theme() {
    let text = "\
[Keyboard]
cursorSize=99

[Mouse]
# A comment
cursorSize = 36
cursorTheme=Breeze_Light
X11LibInputXAccelProfileFlat=true

[Mouse][Other]
cursorSize=12
";
    assert_eq!(
        kcminputrc(text),
        Kde {
            size: Some(36),
            theme: Some("Breeze_Light".to_owned()),
        }
    );
    assert_eq!(
        kcminputrc("[Mouse]\ncursorTheme=breeze_cursors\n"),
        Kde {
            size: None,
            theme: Some("breeze_cursors".to_owned()),
        }
    );
    assert_eq!(kcminputrc("[Keyboard]\ncursorSize=48\n"), Kde::default());
    assert_eq!(kcminputrc(""), Kde::default());
}

#[test]
fn wayland_s_sources_are_taken_in_turn() {
    assert_eq!(
        settings_size(Some(32), Some(48), Some(64)),
        (32, "XCURSOR_SIZE")
    );
    assert_eq!(settings_size(None, Some(48), Some(64)), (48, "portal"));
    assert_eq!(settings_size(Some(0), None, Some(64)), (64, "kcminputrc"));
    assert_eq!(settings_size(None, None, None), (24, "default"));
}

#[test]
fn x11_s_sources_are_taken_in_turn() {
    let screen = [2560, 1440];
    assert_eq!(
        x11_size(Some(40), Some(32), Some(192), screen),
        (40, "XCURSOR_SIZE")
    );
    assert_eq!(
        x11_size(None, Some(32), Some(192), screen),
        (32, "Xcursor.size")
    );
    assert_eq!(x11_size(None, None, Some(192), screen), (42, "Xft.dpi"));
    assert_eq!(x11_size(None, Some(0), Some(96), screen), (21, "Xft.dpi"));
    assert_eq!(x11_size(None, None, None, screen), (30, "screen"));
    assert_eq!(x11_size(None, None, Some(0), [1920, 1080]), (22, "screen"));
}

/// A read asks the portal, a read while it is asking does not, the answer goes to the next
/// read, which does not ask again, and the read after it asks again.
#[test]
fn the_portal_s_answer_goes_to_the_next_read() {
    let large = Portal {
        size: Some(48),
        theme: Some("Adwaita".to_owned()),
    };
    let mut questions = Questions::new();
    assert_eq!(questions.read(), (Portal::default(), true));
    assert!(questions.asking);
    assert_eq!(questions.read(), (Portal::default(), false));
    questions.answered(large.clone());
    assert!(!questions.asking);
    assert_eq!(questions.read(), (large.clone(), false));
    assert!(!questions.asking);
    assert_eq!(questions.read(), (large.clone(), true));
    questions.unasked();
    assert_eq!(questions.read(), (large, true));
}

/// A window that is not there: Windows' and the Mac's reads take none, and Linux's then
/// reads as on Wayland.
struct NoWindow;

impl HasWindowHandle for NoWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

/// The system's own pointer, whatever this machine's is: a size a pointer can have, and no
/// panic.
#[test]
fn this_system_s_pointer_is_read() {
    for scale in [1.0, 2.0] {
        let pointer = system(&NoWindow, scale);
        assert!(
            (16.0..=512.0).contains(&pointer.size),
            "{pointer:?} at {scale}"
        );
        println!("{scale}: {pointer:?}");
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::num::NonZeroU32;

    use raw_window_handle::{RawWindowHandle, XcbWindowHandle};
    use x11rb::connection::Connection as _;
    use x11rb::protocol::xproto::{ConnectionExt as _, CreateWindowAux, WindowClass};
    use zbus::zvariant::Value;

    use super::super::linux::{portal_size, portal_theme};
    use super::*;

    #[test]
    fn a_portal_s_reply_gives_a_size_and_a_theme() {
        let size = Value::I32(48);
        assert_eq!(portal_size(&size), Some(48));
        assert_eq!(portal_size(&Value::Value(Box::new(size.clone()))), Some(48));
        assert_eq!(portal_size(&Value::U32(32)), Some(32));
        assert_eq!(portal_size(&Value::I32(0)), None);
        assert_eq!(portal_size(&Value::I32(-1)), None);
        assert_eq!(portal_size(&Value::from("48")), None);
        let theme = Value::from("Adwaita");
        assert_eq!(portal_theme(&theme), Some("Adwaita".to_owned()));
        assert_eq!(
            portal_theme(&Value::Value(Box::new(theme))),
            Some("Adwaita".to_owned())
        );
        assert_eq!(portal_theme(&Value::from("")), None);
        assert_eq!(portal_theme(&size), None);
    }

    /// An X11 window of x11rb's own, never mapped.
    struct XcbWindow(NonZeroU32);

    impl HasWindowHandle for XcbWindow {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            let raw = RawWindowHandle::Xcb(XcbWindowHandle::new(self.0));
            // SAFETY: the window outlives the handle, which the read only matches on.
            Ok(unsafe { WindowHandle::borrow_raw(raw) })
        }
    }

    /// The pointer on this X display, through an X11 window's handle.
    #[test]
    #[ignore = "needs an X display"]
    fn an_x11_window_s_pointer_is_read() {
        let (connection, screen) = x11rb::connect(None).unwrap();
        let root = connection.setup().roots[screen].root;
        let window = connection.generate_id().unwrap();
        connection
            .create_window(
                0,
                window,
                root,
                0,
                0,
                100,
                100,
                0,
                WindowClass::INPUT_OUTPUT,
                0,
                &CreateWindowAux::new(),
            )
            .unwrap();
        connection.flush().unwrap();
        let pointer = system(&XcbWindow(NonZeroU32::new(window).unwrap()), 1.0);
        println!("{pointer:?}");
        assert!((16.0..=512.0).contains(&pointer.size), "{pointer:?}");
    }
}

#[cfg(target_os = "macos")]
mod mac_route {
    use std::sync::Arc;

    use super::*;

    /// A 24-point crosshair of `side` pixels a side: a black cross on a clear ground.
    fn crosshair(side: u32) -> Vec<u8> {
        let middle = side / 2;
        (0..side * side)
            .flat_map(|at| {
                let (x, y) = (at % side, at / side);
                if x == middle || y == middle {
                    BLACK
                } else {
                    [0; 4]
                }
            })
            .collect()
    }

    /// The pointer is 24 points with its hotspot at the centre, whatever its
    /// representations' pixels, one for each of 1x and 2x.
    #[test]
    fn a_crosshair_at_1x_and_2x_makes_one_pointer() {
        let (one, two) = (crosshair(24), crosshair(48));
        let reps = [
            Rep {
                rgba: &one,
                size: [24, 24],
            },
            Rep {
                rgba: &two,
                size: [48, 48],
            },
        ];
        let cursor = macos::cursor([24.0, 24.0], [12.0, 12.0], &reps).expect("a pointer");
        let image = cursor.image();
        assert_eq!((image.size().width, image.size().height), (24.0, 24.0));
        let hotspot = cursor.hotSpot();
        assert_eq!((hotspot.x, hotspot.y), (12.0, 12.0));
        let wide: Vec<isize> = image
            .representations()
            .iter()
            .map(|rep| rep.pixelsWide())
            .collect();
        assert_eq!(wide, [24, 48]);
    }

    /// Pixels that are not the size's make no pointer, and setting one sets nothing; off the
    /// main thread, where the tests run, nothing is set either.
    #[test]
    fn a_wrong_length_sets_nothing() {
        let one = crosshair(24);
        for size in [[24, 23], [0, 0], [25, 24]] {
            let reps = [Rep { rgba: &one, size }];
            assert!(
                macos::cursor([24.0, 24.0], [12.0, 12.0], &reps).is_none(),
                "{size:?}"
            );
        }
        let reps = [Rep {
            rgba: &one[1..],
            size: [24, 24],
        }];
        assert!(macos::cursor([24.0, 24.0], [12.0, 12.0], &reps).is_none());
        let key: Arc<[u8]> = one.clone().into();
        assert!(matches!(
            set_cursor(&key, [24.0, 24.0], [12.0, 12.0], &reps),
            Err(crate::Error::NotMainThread)
        ));
    }
}
