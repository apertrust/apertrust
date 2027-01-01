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

//! The photos of the tools' header tooltips (`docs/gui.md`, The header's tooltip; decision
//! 180): one for each processing tool that shows its work, 480 × 320 JPEG, embedded with
//! `data/tool-photos/photos.toml`, which says what the tooltip draws over each
//! ([`Shows`]) and credits it. A photo is decoded the first time a tooltip shows it, into
//! a texture kept for the session and made again once the display transform changes
//! (`display_generation`), never decoded again for a frame.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use egui::{ColorImage, Context, Id, TextureHandle, TextureOptions};
use serde::Deserialize;

use crate::icons::Kept;

/// The photos' table: each tool's, and the processing tools without one.
const MANIFEST: &str = include_str!("../../../data/tool-photos/photos.toml");

/// What a photo's size is, in pixels: twice its 240 × 160 points, for a screen of twice the
/// density.
pub const SIZE: [usize; 2] = [480, 320];

/// What a tooltip draws over a tool's photo.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Shows {
    /// The photo split down the middle, the tool off on the left and on on the right, with
    /// Before and After in its bottom corners.
    Split,
    /// The sensor's mosaic on the left and the photo on the right, with Mosaic and After.
    Mosaic,
    /// A photo turned, with the mark of a quarter turn at its top right.
    Turn,
    /// The photo alone, with its shape or lines drawn on it.
    Photo,
}

/// One tool's table in the photos' manifest; its credit is for `CREDITS.md`.
#[derive(Deserialize)]
struct Entry {
    shows: Shows,
}

/// The manifest: the tools without a photo, and a table for each with one.
#[derive(Deserialize)]
struct Manifest {
    without: Vec<String>,
    #[serde(flatten)]
    tools: BTreeMap<String, Entry>,
}

fn manifest() -> &'static Manifest {
    static PARSED: OnceLock<Manifest> = OnceLock::new();
    PARSED.get_or_init(|| toml::from_str(MANIFEST).expect("data/tool-photos/photos.toml is valid"))
}

/// Each photo's bytes, by its tool's id: one `include_bytes!` for each table of the manifest,
/// which a test holds to it.
macro_rules! photos {
    ($($tool:ident),* $(,)?) => {
        const PHOTOS: &[(&str, &[u8])] = &[
            $((
                stringify!($tool),
                include_bytes!(concat!("../../../data/tool-photos/", stringify!($tool), ".jpg")),
            )),*
        ];
    };
}

photos!(
    colour_balance,
    colour_calibration,
    colour_equalizer,
    crop,
    curves,
    demosaic,
    dynamic_range,
    exposure,
    grain,
    haze_removal,
    highlight_reconstruction,
    lens_correction,
    levels,
    orientation,
    primaries,
    raw_black_white_point,
    rotate_and_perspective,
    soften,
    tone_equalizer,
    tones,
    vignetting,
    white_balance,
);

/// A tool's photo, found by [`of`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolPhoto {
    tool: &'static str,
    bytes: &'static [u8],
    pub shows: Shows,
}

/// The photo of the processing tool `tool`, none for a utility or a tool with none.
pub fn of(tool: &str) -> Option<ToolPhoto> {
    let entry = manifest().tools.get(tool)?;
    let (tool, bytes) = PHOTOS.iter().find(|(id, _)| *id == tool)?;
    Some(ToolPhoto {
        tool,
        bytes,
        shows: entry.shows,
    })
}

/// The tools the manifest gives a photo, and those it lists as having none, for the test that
/// holds both to the processing tools.
pub fn listed() -> (Vec<&'static str>, Vec<&'static str>) {
    let manifest = manifest();
    (
        manifest.tools.keys().map(String::as_str).collect(),
        manifest.without.iter().map(String::as_str).collect(),
    )
}

impl ToolPhoto {
    /// The photo decoded, 480 × 320, or `None` where its bytes are no JPEG.
    fn decode(&self) -> Option<ColorImage> {
        let mut decoder = jpeg_decoder::Decoder::new(self.bytes);
        let pixels = decoder.decode().ok()?;
        let info = decoder.info()?;
        let size = [usize::from(info.width), usize::from(info.height)];
        (info.pixel_format == jpeg_decoder::PixelFormat::RGB24)
            .then(|| ColorImage::from_rgb(size, &pixels))
    }

    /// The photo's texture, decoded and uploaded the first time, then kept.
    pub fn texture(&self, ctx: &Context) -> Option<TextureHandle> {
        let id = Id::unique("apertrust-ui tool photos");
        if let Some(texture) = Kept::<&'static str>::get(ctx, id, &self.tool) {
            return Some(texture);
        }
        let texture = ctx.load_texture(
            format!("tool photo {}", self.tool),
            self.decode()?,
            TextureOptions::LINEAR,
        );
        Kept::insert(ctx, id, self.tool, texture.clone());
        Some(texture)
    }
}

#[cfg(test)]
mod tests;
