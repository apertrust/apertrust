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

//! Windows' system pointer: its size from `CursorBaseSize`, its arrow's colours from the
//! arrow's colour bitmap, and its shadow (`super`'s docs).

use std::ptr::null_mut;

use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, HBITMAP, ReleaseDC,
};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetIconInfo, ICONINFO, IDC_ARROW, IMAGE_CURSOR, LR_DEFAULTSIZE, LR_SHARED, LoadImageW,
    SPI_GETCURSORSHADOW, SystemParametersInfoW,
};
use windows_sys::core::{BOOL, w};

use super::{SystemPointer, sample, windows_size};

/// The widest arrow bitmap read: Windows' largest pointer at its largest scale is 512.
const MOST: i32 = 1024;

pub(super) fn system(scale: f32) -> SystemPointer {
    let (size, source) = windows_size(cursor_base_size(), scale);
    let (colours, reproducible) = match arrow() {
        Arrow::Colour(colours) => (colours, true),
        Arrow::Mask => (None, false),
        Arrow::Unread => (None, true),
    };
    SystemPointer {
        size,
        source,
        colours,
        shadow: shadow(),
        reproducible,
        pending: false,
    }
}

/// Settings › Accessibility › Mouse pointer and touch › Size: `CursorBaseSize`, in pixels
/// at 96 DPI, absent until the size is first changed.
fn cursor_base_size() -> Option<u32> {
    let mut base: u32 = 0;
    let mut length = size_of::<u32>() as u32;
    // SAFETY: the key and value names are nul-terminated literals, and RRF_RT_REG_DWORD
    // writes at most `length`, four bytes, into `base`, alive for the call.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Control Panel\\Cursors"),
            w!("CursorBaseSize"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut base).cast(),
            &raw mut length,
        )
    };
    (read == ERROR_SUCCESS).then_some(base)
}

/// What the system's arrow is drawn from.
enum Arrow {
    /// A colour bitmap, White's or Custom's, and its fill and outline where sampled.
    Colour(Option<([u8; 4], [u8; 4])>),
    /// Monochrome masks, Black's or Inverted's, which no image Apertrust hands Windows can
    /// follow.
    Mask,
    Unread,
}

/// The system's arrow, as the user's scheme and style have it.
fn arrow() -> Arrow {
    // SAFETY: a system pointer loaded shared by its resource number, which Windows owns
    // and which is never destroyed.
    let cursor = unsafe {
        LoadImageW(
            null_mut(),
            IDC_ARROW,
            IMAGE_CURSOR,
            0,
            0,
            LR_DEFAULTSIZE | LR_SHARED,
        )
    };
    if cursor.is_null() {
        return Arrow::Unread;
    }
    let mut info = ICONINFO::default();
    // SAFETY: `cursor` is a live cursor, and `info` is written for the call.
    if unsafe { GetIconInfo(cursor, &raw mut info) } == 0 {
        return Arrow::Unread;
    }
    let arrow = if info.hbmColor.is_null() {
        Arrow::Mask
    } else {
        Arrow::Colour(colour_pixels(info.hbmColor).and_then(|(rgba, size)| sample(&rgba, size)))
    };
    // SAFETY: GetIconInfo made both bitmaps for the caller, who deletes them; the colour
    // bitmap may be none.
    unsafe {
        DeleteObject(info.hbmMask);
        if !info.hbmColor.is_null() {
            DeleteObject(info.hbmColor);
        }
    }
    arrow
}

/// The pixels of `bitmap` as straight RGBA, top row first, and its size.
fn colour_pixels(bitmap: HBITMAP) -> Option<(Vec<u8>, [u32; 2])> {
    let mut described = BITMAP::default();
    // SAFETY: `described` is a BITMAP, as large as the size given, written for the call.
    let written = unsafe {
        GetObjectW(
            bitmap,
            size_of::<BITMAP>() as i32,
            (&raw mut described).cast(),
        )
    };
    let (w, h) = (described.bmWidth, described.bmHeight);
    if written == 0 || !(1..=MOST).contains(&w) || !(1..=MOST).contains(&h) {
        return None;
    }
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            // Top row first.
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..BITMAPINFOHEADER::default()
        },
        ..BITMAPINFO::default()
    };
    let mut bgra = vec![0_u8; w as usize * h as usize * 4];
    // SAFETY: the screen's device context, released below; GetDIBits writes `h` rows of
    // `w` 32-bit pixels, `bgra`'s length, as `info` describes them.
    let rows = unsafe {
        let screen = GetDC(null_mut());
        let rows = GetDIBits(
            screen,
            bitmap,
            0,
            h as u32,
            bgra.as_mut_ptr().cast(),
            &raw mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(null_mut(), screen);
        rows
    };
    if rows != h {
        return None;
    }
    for pixel in bgra.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some((bgra, [w as u32, h as u32]))
}

/// Settings › Accessibility › Mouse pointer and touch › Pointer shadow.
fn shadow() -> Option<bool> {
    let mut on: BOOL = 0;
    // SAFETY: SPI_GETCURSORSHADOW writes one BOOL through the pointer, which points at
    // `on`, alive for the call.
    let read = unsafe { SystemParametersInfoW(SPI_GETCURSORSHADOW, 0, (&raw mut on).cast(), 0) };
    (read != 0).then_some(on != 0)
}
