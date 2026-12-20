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

//! The system's pointer (decision 130; `docs/gui.md`, The pointer's size and Pointer art):
//! its size, its arrow's fill and outline, Windows' shadow, and whether Apertrust can
//! paint its style at all, which the app's pointer environment is made from. Plain data,
//! never an `apertrust-ui` type.
//!
//! - **Windows:** the size `CursorBaseSize` × the scale, from the registry, since
//!   `LoadImageW` reports step 1's size whatever the step; the colours from the arrow's
//!   colour bitmap, loaded with `LoadImageW`; none where it has no colour bitmap, the
//!   Inverted and Black styles' masks, which Apertrust cannot paint; the shadow,
//!   `SPI_GETCURSORSHADOW`.
//! - **Linux:** on Wayland `XCURSOR_SIZE`, else the settings portal's `cursor-size`, else
//!   `kcminputrc`'s `cursorSize`, else 24, logical, × the scale; on X11 `XCURSOR_SIZE`, else
//!   the `Xcursor.size` resource, else `Xft.dpi` × 16 / 72, else the screen's smaller side
//!   / 48, as x11rb orders them, physical. The colours from the theme's arrow, its image
//!   nearest the size. The portal is read on a thread of its own, so no frame waits for
//!   D-Bus: a read uses the portal's last answer and asks again, saying so
//!   ([`SystemPointer::pending`]), and the next read takes the answer without asking.
//! - **macOS:** the system crosshair's size in points; macOS scales a custom pointer by
//!   Pointer size itself, and no public API reports the pointer's colours.
//!
//! On the Mac it also sets Apertrust's art as the pointer, an `NSCursor` with a
//! representation at 1x and at 2x (`set_cursor`, `release`), since winit's custom
//! pointer is as many points as its bitmap has pixels, soft at 1x and twice the size at 2x.

use raw_window_handle::HasWindowHandle;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "macos")]
pub(crate) use macos::image;
#[cfg(target_os = "macos")]
pub use macos::{release, set_cursor};

/// One representation of a pointer's image for [`set_cursor`]: straight RGBA, `size` pixels
/// wide and high.
#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug)]
pub struct Rep<'a> {
    pub rgba: &'a [u8],
    pub size: [u32; 2],
}

/// The system's pointer, as [`system`] reads it.
#[derive(Clone, PartialEq, Debug)]
pub struct SystemPointer {
    /// The box: physical pixels at the scale it was read at, or points on the Mac.
    pub size: f32,
    /// Where the size was read from, for the log: `CursorBaseSize`, `XCURSOR_SIZE`,
    /// `portal`, `kcminputrc`, `Xcursor.size`, `Xft.dpi`, `screen`, `NSCursor` or `default`.
    pub source: &'static str,
    /// The arrow's fill and outline as straight RGBA, where they can be read.
    pub colours: Option<([u8; 4], [u8; 4])>,
    /// Windows' `SPI_GETCURSORSHADOW`; None elsewhere.
    pub shadow: Option<bool>,
    /// False where Apertrust cannot paint the style: Windows' Inverted and Black.
    pub reproducible: bool,
    /// Whether Linux's settings portal is still to answer a question this read asked,
    /// whose answer the next read takes; false elsewhere.
    pub pending: bool,
}

/// The size Linux's themes draw at by default, logical, and the one taken where nothing is
/// read.
#[cfg(any(not(windows), test))]
const DEFAULT_SIZE: u32 = 24;

/// Reads the system pointer for `window` at `scale`, its display's native pixels per point.
/// Never waits for D-Bus: Linux's settings portal answers a later read. The window says
/// only whether Linux's is X11's; with no window, Linux reads as on Wayland.
pub fn system(window: &impl HasWindowHandle, scale: f32) -> SystemPointer {
    #[cfg(target_os = "linux")]
    {
        linux::system(window, scale)
    }
    #[cfg(windows)]
    {
        let _ = window;
        windows::system(scale)
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (window, scale);
        mac()
    }
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    {
        let _ = window;
        SystemPointer {
            size: DEFAULT_SIZE as f32 * scale,
            ..unread("default")
        }
    }
}

/// A pointer whose colours, shadow and style were not read, its size still to give.
#[cfg_attr(windows, expect(dead_code, reason = "Windows reads every part"))]
fn unread(source: &'static str) -> SystemPointer {
    SystemPointer {
        size: 0.0,
        source,
        colours: None,
        shadow: None,
        reproducible: true,
        pending: false,
    }
}

/// The Mac's crosshair, in points: the box the system draws its pointers in.
#[cfg(target_os = "macos")]
fn mac() -> SystemPointer {
    let size = objc2_app_kit::NSCursor::crosshairCursor().image().size();
    let points = size.width.max(size.height) as f32;
    if points >= 1.0 {
        SystemPointer {
            size: points,
            ..unread("NSCursor")
        }
    } else {
        SystemPointer {
            size: DEFAULT_SIZE as f32,
            ..unread("default")
        }
    }
}

/// The least alpha of a pixel [`sample`] counts: below it, the shadow and the antialiasing.
const OPAQUE: u8 = 230;

/// The fewest opaque pixels an arrow is sampled from.
const LEAST_OPAQUE: usize = 16;

/// The arrow's fill and outline from its pixels, `size` wide and high, straight or
/// premultiplied RGBA: the outline the most common colour among the opaque pixels next to
/// one that is not, or the image's edge, the fill the most common among the rest. Pixels
/// under 90 % alpha are left out; None for fewer than 16 opaque pixels, an outline with
/// nothing inside, or pixels that are not `size`'s.
pub fn sample(rgba: &[u8], size: [u32; 2]) -> Option<([u8; 4], [u8; 4])> {
    let [w, h] = size.map(|side| side as usize);
    if rgba.len() != w.checked_mul(h)?.checked_mul(4)? {
        return None;
    }
    let opaque = |x: usize, y: usize| rgba[(y * w + x) * 4 + 3] >= OPAQUE;
    let (mut outlines, mut fills) = (Counts::default(), Counts::default());
    let mut count = 0;
    for y in 0..h {
        for x in 0..w {
            if !opaque(x, y) {
                continue;
            }
            count += 1;
            let edge = x == 0
                || y == 0
                || x + 1 == w
                || y + 1 == h
                || !opaque(x - 1, y)
                || !opaque(x + 1, y)
                || !opaque(x, y - 1)
                || !opaque(x, y + 1);
            let at = (y * w + x) * 4;
            let colour = [rgba[at], rgba[at + 1], rgba[at + 2]];
            if edge {
                outlines.add(colour);
            } else {
                fills.add(colour);
            }
        }
    }
    if count < LEAST_OPAQUE {
        return None;
    }
    Some((fills.most()?, outlines.most()?))
}

/// How many pixels have each colour, in the order first seen.
#[derive(Default)]
struct Counts(Vec<([u8; 3], usize)>);

impl Counts {
    fn add(&mut self, colour: [u8; 3]) {
        match self.0.iter_mut().find(|(seen, _)| *seen == colour) {
            Some((_, count)) => *count += 1,
            None => self.0.push((colour, 1)),
        }
    }

    /// The most common colour, opaque, the first seen of those as common.
    fn most(&self) -> Option<[u8; 4]> {
        let most = self.0.iter().map(|(_, count)| *count).max()?;
        let (colour, _) = self.0.iter().find(|(_, count)| *count == most)?;
        Some([colour[0], colour[1], colour[2], u8::MAX])
    }
}

/// The box Windows draws its pointer in at `CursorBaseSize`'s `base`, 32 at step 1 and 16
/// more each step, at `scale`, 32's where the registry holds none.
#[cfg(any(windows, test))]
fn windows_size(base: Option<u32>, scale: f32) -> (f32, &'static str) {
    match base.filter(|base| *base > 0) {
        Some(base) => (base as f32 * scale, "CursorBaseSize"),
        None => (32.0 * scale, "default"),
    }
}

/// The size, logical, Wayland's sources give in turn: `XCURSOR_SIZE`, the settings
/// portal's, `kcminputrc`'s, else 24.
#[cfg(any(target_os = "linux", test))]
fn settings_size(env: Option<u32>, portal: Option<u32>, kde: Option<u32>) -> (u32, &'static str) {
    [
        (env, "XCURSOR_SIZE"),
        (portal, "portal"),
        (kde, "kcminputrc"),
    ]
    .into_iter()
    .find_map(|(size, source)| Some((size.filter(|size| *size > 0)?, source)))
    .unwrap_or((DEFAULT_SIZE, "default"))
}

/// The size, physical, X11's sources give in turn, as x11rb's own cursors order them:
/// `XCURSOR_SIZE`, the `Xcursor.size` resource, `Xft.dpi` × 16 / 72, else the screen's
/// smaller side, `screen` wide and high, / 48.
#[cfg(any(target_os = "linux", test))]
fn x11_size(
    env: Option<u32>,
    resource: Option<u32>,
    dpi: Option<u32>,
    screen: [u16; 2],
) -> (u32, &'static str) {
    let dpi = dpi.filter(|dpi| *dpi > 0).map(|dpi| dpi * 16 / 72);
    [
        (env, "XCURSOR_SIZE"),
        (resource, "Xcursor.size"),
        (dpi, "Xft.dpi"),
    ]
    .into_iter()
    .find_map(|(size, source)| Some((size.filter(|size| *size > 0)?, source)))
    .unwrap_or((u32::from(screen[0].min(screen[1]) / 48), "screen"))
}

/// What KDE's `kcminputrc` says of the pointer: its `[Mouse]` group's `cursorSize` and
/// `cursorTheme`.
#[cfg(any(target_os = "linux", test))]
#[derive(Clone, Default, PartialEq, Debug)]
struct Kde {
    size: Option<u32>,
    theme: Option<String>,
}

/// Reads `kcminputrc`'s `text`: `key=value` lines under `[Mouse]`, the other groups' and
/// comments left out.
#[cfg(any(target_os = "linux", test))]
fn kcminputrc(text: &str) -> Kde {
    let mut kde = Kde::default();
    let mut mouse = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            mouse = line == "[Mouse]";
            continue;
        }
        if !mouse || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "cursorSize" => kde.size = value.parse().ok(),
            "cursorTheme" if !value.is_empty() => kde.theme = Some(value.to_owned()),
            _ => {}
        }
    }
    kde
}

/// What Linux's settings portal said of the pointer.
#[cfg(any(target_os = "linux", test))]
#[derive(Clone, Default, PartialEq, Debug)]
struct Portal {
    size: Option<u32>,
    theme: Option<String>,
}

/// The settings portal's questions: its last answer, whether a question is under way, and
/// whether the answer is fresh, taken by no read yet.
#[cfg(any(target_os = "linux", test))]
struct Questions {
    asking: bool,
    answer: Option<Portal>,
    fresh: bool,
}

#[cfg(any(target_os = "linux", test))]
impl Questions {
    const fn new() -> Questions {
        Questions {
            asking: false,
            answer: None,
            fresh: false,
        }
    }

    /// What a read takes: the last answer, none before the first, and whether to ask
    /// again, which is marked under way: not while a question is, nor when the answer is
    /// fresh, the answer to the read before's question, which this read takes.
    fn read(&mut self) -> (Portal, bool) {
        let ask = !self.asking && !self.fresh;
        self.asking |= ask;
        self.fresh = false;
        (self.answer.clone().unwrap_or_default(), ask)
    }

    /// The portal answers, or gives none in time.
    fn answered(&mut self, answer: Portal) {
        self.answer = Some(answer);
        self.asking = false;
        self.fresh = true;
    }

    /// The question could not be asked.
    fn unasked(&mut self) {
        self.asking = false;
    }
}

#[cfg(test)]
mod tests;
