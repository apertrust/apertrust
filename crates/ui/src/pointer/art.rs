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

//! Pointer art (decision 130, `docs/gui.md`, Pointer art): where a pointer is Apertrust's
//! own and not the system's, its image. The hands are SVG in `assets/pointers/` on a 24-unit
//! grid, in two layers, an outline filled `#00FFFF` and a fill filled `#FF00FF`, which are
//! replaced with the palette's colours as the image is rendered, as the icons'
//! `currentColor` is; the precise crosshair is drawn in code with its badge (`precise`), and
//! a Geometry cursor's or a picker's pointer is made from its icon's own SVG at run time in
//! the same two layers (`cursor`).
//! The resolver ([`source`]) chooses by the platform; [`image`] renders one at the exact
//! pixel size, validates it and keeps it, one `Arc` frame after frame, which egui-winit keys
//! its one custom pointer on.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Color32, Context, Id};
use resvg::{tiny_skia, usvg};

use super::{Alpha, Palette, Platform, Pointer, PointerEnv};
use crate::icons;

mod cursor;
mod precise;

/// The outline layer's placeholder colour in the art's files.
const OUTLINE: &str = "#00FFFF";
/// The fill layer's placeholder colour.
const FILL: &str = "#FF00FF";

/// The most pixels a side of an image may have, which Windows takes.
const CAP: u32 = 512;

/// How many images the cache keeps before it drops them all.
const CACHE_LIMIT: usize = 32;

/// The shadow's strength: the silhouette in black at this alpha.
const SHADOW_ALPHA: f32 = 0.3;

/// A base's SVG and its hotspot, in grid units.
struct Art {
    source: &'static str,
    hotspot: [f32; 2],
}

/// The grid the art is drawn on, in units.
const GRID: f32 = 24.0;

/// The open hand: the photo can move. Its hotspot is the palm's centre, as macOS's.
const HAND_OPEN: Art = Art {
    source: include_str!("../../assets/pointers/hand-open.svg"),
    hotspot: [12.0, 12.0],
};

/// The closed hand: the photo is moving.
const HAND_CLOSED: Art = Art {
    source: include_str!("../../assets/pointers/hand-closed.svg"),
    hotspot: [12.0, 12.0],
};

/// Where a pointer's image comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    /// The system's shape, which egui is given as the pointer's fallback icon.
    System,
    /// Apertrust's art, rendered for the environment.
    Art,
}

/// The source of `pointer` in `env`: the hands are Apertrust's art on Windows, which has
/// none of its own, and the system's elsewhere; the precise crosshair and a cursor's or a
/// picker's icon are art wherever the resolver draws, the Mac's through its own route; every other
/// pointer is the system's, and so is every one where art is not allowed.
pub fn source(pointer: Pointer, env: &PointerEnv) -> Source {
    let drawn = match pointer {
        Pointer::Hand { closed: _ } => env.platform == Platform::Windows,
        Pointer::Precise { badge: _ } | Pointer::Cursor(_) | Pointer::Picker(_) => matches!(
            env.platform,
            Platform::Mac | Platform::Windows | Platform::Wayland | Platform::X11
        ),
        Pointer::Arrow
        | Pointer::Text
        | Pointer::Move
        | Pointer::Resize(_)
        | Pointer::NotAllowed
        | Pointer::NoDrop
        | Pointer::Hidden => false,
    };
    if env.art && drawn {
        Source::Art
    } else {
        Source::System
    }
}

/// An image handed to the system as a pointer.
#[derive(Clone, PartialEq)]
pub struct PointerImage {
    /// Straight RGBA, or premultiplied where the environment's alpha says so.
    pub rgba: Arc<[u8]>,
    /// Its width and height, in pixels.
    pub size: [u16; 2],
    /// The pixel that is the pointer's point.
    pub hotspot: [u16; 2],
    /// The display's native pixels per point it was made for.
    pub scale: f32,
}

impl std::fmt::Debug for PointerImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PointerImage")
            .field("size", &self.size)
            .field("hotspot", &self.hotspot)
            .field("scale", &self.scale)
            .field("rgba_len", &self.rgba.len())
            .finish()
    }
}

/// What a cache entry is keyed by: the pointer, its pixel size, the palette and the platform.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    pointer: Pointer,
    pixels: u32,
    palette: Palette,
    platform: Platform,
}

/// The images made so far, by key; none where the image was refused, so it is not made
/// again each frame.
#[derive(Clone, Default)]
struct Cache {
    entries: HashMap<Key, Option<PointerImage>>,
}

/// The pointer's image in `env`, made once and kept: none where `source` is the system's,
/// or where what was made fails [`check`], which is logged once and leaves the system's
/// shape.
pub fn image(ctx: &Context, pointer: Pointer, env: &PointerEnv) -> Option<PointerImage> {
    if source(pointer, env) == Source::System {
        return None;
    }
    let pixels = pixels_of(env.size);
    let key = Key {
        pointer,
        pixels,
        palette: env.palette,
        platform: env.platform,
    };
    // Looked up in place: `get_temp` would clone the whole cache each frame.
    let kept = ctx.data_mut(|d| {
        let cache = d.get_temp_mut_or_default::<Cache>(cache_id());
        cache.entries.get(&key).cloned()
    });
    if let Some(entry) = kept {
        return entry;
    }
    let made = render(pointer, pixels, env);
    if made.is_none() {
        tracing::debug!(
            target: "settings",
            "pointer {pointer:?} at {pixels} pixels refused: the system's shape is used"
        );
    }
    ctx.data_mut(|d| {
        let cache = d.get_temp_mut_or_default::<Cache>(cache_id());
        if cache.entries.len() >= CACHE_LIMIT {
            cache.entries.clear();
        }
        cache.entries.insert(key, made.clone());
    });
    made
}

/// Empties `ctx`'s cache, as a new environment does.
pub fn clear(ctx: &Context) {
    ctx.data_mut(|d| d.remove_temp::<Cache>(cache_id()));
}

fn cache_id() -> Id {
    Id::unique("apertrust-ui pointer art cache")
}

/// The pixels a box of `size` is drawn in: its nearest whole number, never over the cap
/// nor under 1, 0 for a size that is no number, which no image takes.
fn pixels_of(size: f32) -> u32 {
    if size.is_finite() && size >= 0.5 {
        (size.round() as u32).min(CAP + 1)
    } else {
        0
    }
}

/// Why an image is refused, where it is.
fn check(len: usize, size: [u32; 2], hotspot: [u32; 2]) -> Result<(), &'static str> {
    let [w, h] = size;
    let [x, y] = hotspot;
    if w == 0 || h == 0 {
        return Err("empty");
    }
    if w > CAP || h > CAP {
        return Err("over the cap");
    }
    if len != w as usize * h as usize * 4 {
        return Err("wrong length");
    }
    // Strictly inside: neither on the first row or column nor on the last.
    if x == 0 || y == 0 || x + 1 >= w || y + 1 >= h {
        return Err("hotspot on the edge");
    }
    Ok(())
}

/// `colour` as the opaque SVG colour of its red, green and blue.
fn hex(colour: Color32) -> String {
    let [r, g, b, _] = colour.to_srgba_unmultiplied();
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// The base as `pixels` square pixels, its layers painted `outline` and `fill`, premultiplied.
fn paint(art: &Art, pixels: u32, outline: &str, fill: &str) -> Option<tiny_skia::Pixmap> {
    let source = art.source.replace(OUTLINE, outline).replace(FILL, fill);
    let tree = usvg::Tree::from_str(
        &source,
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )
    .ok()?;
    icons::render_pixmap(&tree, pixels, pixels)
}

/// The silhouette of `drawn`, a square, in black at [`SHADOW_ALPHA`], moved `reach` pixels
/// down and right and blurred by as many.
fn shadow(drawn: &tiny_skia::Pixmap, reach: usize) -> Option<tiny_skia::Pixmap> {
    let side = drawn.width() as usize;
    let alpha: Vec<f32> = drawn
        .pixels()
        .iter()
        .map(|p| f32::from(p.alpha()) / 255.0)
        .collect();
    let blurred = blur(&blur(&alpha, side, reach, false), side, reach, true);
    let mut out = tiny_skia::Pixmap::new(drawn.width(), drawn.height())?;
    for y in reach..side {
        for x in reach..side {
            let alpha = blurred[(y - reach) * side + (x - reach)] * SHADOW_ALPHA;
            let alpha = (alpha * 255.0).round().clamp(0.0, 255.0) as u8;
            out.pixels_mut()[y * side + x] =
                tiny_skia::PremultipliedColorU8::from_rgba(0, 0, 0, alpha)?;
        }
    }
    Some(out)
}

/// One pass of a box blur of `radius` over `values`, a `side` square, down where `down`,
/// else across; what lies past the edge counts as nothing.
fn blur(values: &[f32], side: usize, radius: usize, down: bool) -> Vec<f32> {
    let window = (2 * radius + 1) as f32;
    let index = |line: usize, along: usize| {
        if down {
            along * side + line
        } else {
            line * side + along
        }
    };
    let mut out = vec![0.0; values.len()];
    for line in 0..side {
        for along in 0..side {
            let from = along.saturating_sub(radius);
            let to = (along + radius).min(side - 1);
            let sum: f32 = (from..=to).map(|k| values[index(line, k)]).sum();
            out[index(line, along)] = sum / window;
        }
    }
    out
}

/// `pointer`, which [`source`] says is art, in a box `pixels` square painted in `palette`,
/// premultiplied, with its hotspot; none where it cannot be drawn within the cap.
fn draw(pointer: Pointer, pixels: u32, palette: Palette) -> Option<(tiny_skia::Pixmap, [u32; 2])> {
    let art = match pointer {
        Pointer::Precise { badge } => return precise::draw(pixels, badge, palette, CAP),
        Pointer::Cursor(icon) => return cursor::draw(icon, cursor::Fit::Whole, pixels, palette),
        Pointer::Picker(icon) => return cursor::draw(icon, cursor::Fit::Pipette, pixels, palette),
        Pointer::Hand { closed: true } => &HAND_CLOSED,
        Pointer::Hand { closed: false } => &HAND_OPEN,
        Pointer::Arrow
        | Pointer::Text
        | Pointer::Move
        | Pointer::Resize(_)
        | Pointer::NotAllowed
        | Pointer::NoDrop
        | Pointer::Hidden => return None,
    };
    let drawn = paint(art, pixels, &hex(palette.outline), &hex(palette.fill))?;
    let to_pixel = |unit: f32| (unit * pixels as f32 / GRID).round() as u32;
    Some((drawn, [to_pixel(art.hotspot[0]), to_pixel(art.hotspot[1])]))
}

/// The image of `pointer` in a box `pixels` square in `env`, none where it fails [`check`].
/// A pointer that picks at a pixel, the precise one and a picker's, has its hotspot and the
/// ring round it cleared last, so its shadow never covers the pixel being picked.
fn render(pointer: Pointer, pixels: u32, env: &PointerEnv) -> Option<PointerImage> {
    if pixels == 0 || pixels > CAP {
        return None;
    }
    let (drawn, hotspot) = draw(pointer, pixels, env.palette)?;
    let mut canvas = tiny_skia::Pixmap::new(drawn.width(), drawn.height())?;
    let paint_over = tiny_skia::PixmapPaint::default();
    if env.palette.shadow {
        let reach = (pixels as f32 / GRID).round().max(1.0) as usize;
        let shadow = shadow(&drawn, reach)?;
        canvas.draw_pixmap(
            0,
            0,
            shadow.as_ref(),
            &paint_over,
            tiny_skia::Transform::identity(),
            None,
        );
    }
    canvas.draw_pixmap(
        0,
        0,
        drawn.as_ref(),
        &paint_over,
        tiny_skia::Transform::identity(),
        None,
    );
    if matches!(pointer, Pointer::Precise { badge: _ } | Pointer::Picker(_)) {
        clear_round(&mut canvas, hotspot);
    }
    let rgba: Vec<u8> = match env.alpha {
        Alpha::Premultiplied => canvas.data().to_vec(),
        Alpha::Straight => canvas
            .pixels()
            .iter()
            .flat_map(|p| {
                let c = p.demultiply();
                [c.red(), c.green(), c.blue(), c.alpha()]
            })
            .collect(),
    };
    let size = [canvas.width(), canvas.height()];
    check(rgba.len(), size, hotspot).ok()?;
    Some(PointerImage {
        rgba: rgba.into(),
        size: size.map(|side| side as u16),
        hotspot: [hotspot[0] as u16, hotspot[1] as u16],
        scale: env.scale,
    })
}

/// Clears the pixel at `at` and the ring round it, its 3 × 3 square, within `canvas`.
fn clear_round(canvas: &mut tiny_skia::Pixmap, at: [u32; 2]) {
    let (width, height) = (canvas.width(), canvas.height());
    let around = |v: u32, end: u32| v.saturating_sub(1)..(v + 2).min(end);
    for y in around(at[1], height) {
        for x in around(at[0], width) {
            canvas.pixels_mut()[(y * width + x) as usize] =
                tiny_skia::PremultipliedColorU8::TRANSPARENT;
        }
    }
}

#[cfg(test)]
mod tests;
