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

//! The Mac's route for Apertrust's pointer art (decision 130; `docs/gui.md`, The Mac's
//! route): an `NSCursor` of its own with a representation for each scale, so the art is as
//! many points as its box and sharp on any display, where winit's custom pointer makes an
//! `NSImage` of as many points as its bitmap has pixels.

use std::cell::RefCell;
use std::sync::Arc;

use objc2::rc::Retained;
use objc2::{AllocAnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSBitmapFormat, NSBitmapImageRep, NSCursor, NSDeviceRGBColorSpace, NSImage, NSView,
};
use objc2_foundation::{NSPoint, NSSize};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::Rep;
use crate::Error;

/// A pointer [`set_cursor`] made, and the 1x image's pixels it was made from, kept so the
/// same `Arc` never makes it again and its address is never another's.
type Made = (Arc<[u8]>, Retained<NSCursor>);

thread_local! {
    /// The last pointer [`set_cursor`] made.
    static LAST: RefCell<Option<Made>> = const { RefCell::new(None) };
}

/// Sets the pointer to the art `reps` give, an image `points` wide and high with its
/// hotspot `hotspot` points from its top left, each representation straight RGBA at its own
/// pixel size. Called every frame the art shows, so AppKit's own resets last a frame at
/// most; it is made again only when `key`, the 1x image's pixels, is another `Arc`. On the
/// main thread only; a representation whose pixels are not its size's sets nothing.
pub fn set_cursor(
    key: &Arc<[u8]>,
    points: [f64; 2],
    hotspot: [f64; 2],
    reps: &[Rep<'_>],
) -> Result<(), Error> {
    MainThreadMarker::new().ok_or(Error::NotMainThread)?;
    LAST.with_borrow_mut(|last| {
        if let Some((kept, cursor)) = last.as_ref()
            && Arc::ptr_eq(kept, key)
        {
            cursor.set();
            return Ok(());
        }
        let cursor = cursor(points, hotspot, reps).ok_or(Error::PointerImage)?;
        cursor.set();
        *last = Some((Arc::clone(key), cursor));
        Ok(())
    })
}

/// Gives the pointer back to winit, which sets its own shape again as AppKit asks the
/// window's view for its cursor rects, as the art stops while egui's shape stays the same.
pub fn release(window: &impl HasWindowHandle) -> Result<(), Error> {
    let RawWindowHandle::AppKit(handle) = window.window_handle()?.as_raw() else {
        return Ok(());
    };
    MainThreadMarker::new().ok_or(Error::NotMainThread)?;
    // SAFETY: the handle comes from a live window, and this runs on the main thread.
    let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
    view.window()
        .ok_or(Error::NoWindow)?
        .invalidateCursorRectsForView(view);
    Ok(())
}

/// The pointer `reps` make, as [`set_cursor`] takes them; none where one has pixels that
/// are not its size's.
pub(super) fn cursor(
    points: [f64; 2],
    hotspot: [f64; 2],
    reps: &[Rep<'_>],
) -> Option<Retained<NSCursor>> {
    let image = image(points, reps)?;
    let hotspot = NSPoint::new(hotspot[0], hotspot[1]);
    Some(NSCursor::initWithImage_hotSpot(
        NSCursor::alloc(),
        &image,
        hotspot,
    ))
}

/// An image `points` wide and high of `reps`, each straight RGBA at its own pixel size: a
/// pointer's, and a native menu item's (`popup_menu`); none where one has pixels that are
/// not its size's.
pub(crate) fn image(points: [f64; 2], reps: &[Rep<'_>]) -> Option<Retained<NSImage>> {
    let image = NSImage::initWithSize(NSImage::alloc(), NSSize::new(points[0], points[1]));
    for rep in reps {
        let bitmap = bitmap(rep)?;
        image.addRepresentation(&bitmap);
    }
    Some(image)
}

/// `rep`'s pixels as a bitmap of their own, straight RGBA in the device's RGB; none where
/// they are not its size's or AppKit cannot make it.
fn bitmap(rep: &Rep<'_>) -> Option<Retained<NSBitmapImageRep>> {
    let [width, height] = rep.size.map(|side| isize::try_from(side).ok());
    let (width, height) = (width?, height?);
    let row = width.checked_mul(4)?;
    if width == 0
        || height == 0
        || rep.rgba.len() != usize::try_from(row.checked_mul(height)?).ok()?
    {
        return None;
    }
    // SAFETY: null planes ask AppKit to allocate the pixels itself, as many rows of `row`
    // bytes as `height` says, 8 bits a sample, four samples a pixel and meshed.
    let bitmap = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bitmapFormat_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            width,
            height,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            NSBitmapFormat::AlphaNonpremultiplied,
            row,
            32,
        )
    }?;
    let data = bitmap.bitmapData();
    if data.is_null() {
        return None;
    }
    // SAFETY: AppKit allocated `row` × `height` bytes for the bitmap just made, which is
    // `rep.rgba`'s length, and nothing else holds them yet.
    let pixels = unsafe { std::slice::from_raw_parts_mut(data, rep.rgba.len()) };
    pixels.copy_from_slice(rep.rgba);
    Some(bitmap)
}
