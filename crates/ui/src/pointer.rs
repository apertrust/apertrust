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

//! Pointers (decision 130, `docs/gui.md`, Pointers): the image that follows the mouse,
//! asked for by its meaning, never by an image. A cursor, a widget or a drag calls
//! [`request`] with a [`Pointer`]; the app calls [`finish`] once a frame, after every widget.
//! Nothing else in the code sets egui's cursor: `clippy.toml` refuses egui's own calls
//! outside this module.
//!
//! A pointer is the system's shape ([`Pointer::fallback`]) unless the platform has none
//! that fits: Apertrust's art, the hands on Windows, the precise crosshair with its badge,
//! a Geometry cursor's own icon and a picker's own icon everywhere, is drawn from what
//! [`PointerEnv`] holds (the `art` module) and handed to egui as the frame's custom pointer, the shape staying as its fallback; on the Mac it is
//! drawn at 1x and 2x and the app hands both to `apertrust-display` instead. Where no image
//! carries a pointer's badge or icon, [`Shown::badge_in_pointer`] says so and the caller's overlay
//! draws it, sized from the system pointer ([`PointerEnv::fallback_badge`]).

use egui::{Color32, Context, CursorIcon, CustomCursorImage, Id, Pos2, Rect};

use crate::icons::Icon;

pub(crate) mod art;

pub use art::PointerImage;

/// What the pointer means over a widget this frame; the resolver chooses the image.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Pointer {
    /// Nothing in particular here.
    Arrow,
    /// Text to select or type, a value to click into.
    Text,
    /// A press moves what is under it.
    Move,
    /// A press resizes what is under it, that way.
    Resize(Resize),
    /// A press here cannot act.
    NotAllowed,
    /// A release here places nothing.
    NoDrop,
    /// The photo, or what is dragged, can move (`closed: false`) or is moving. The system's
    /// hands, art on Windows where the system has none.
    Hand { closed: bool },
    /// A press draws at one pixel: the open-centred crosshair, its badge, if it has one, in
    /// the image, Apertrust's art.
    Precise { badge: Option<Badge> },
    /// A press acts on the whole photo, not at a pixel: a Geometry cursor's own icon is the
    /// whole pointer, drawn in the system pointer's colours, its hotspot the icon's centre
    /// (`docs/gui.md`, Pointers). The system's arrow where no art is drawn, the caller's
    /// overlay then showing the icon as a badge.
    Cursor(Icon),
    /// A press picks or draws at one pixel, and the picker's own icon, a pipette, is the
    /// whole pointer: drawn as [`Pointer::Cursor`]'s is, its hotspot just past the pipette's
    /// tip, so the pixel being picked is never covered (`docs/gui.md`, Pointers). The
    /// system's crosshair where no art is drawn, the caller's overlay then showing the icon
    /// as a badge.
    Picker(Icon),
    /// None: the photo draws its own, as a reading photo mode's cursor, at the pointer
    /// (`docs/gui.md`, On-photo overlays).
    Hidden,
}

/// Which way a [`Pointer::Resize`] resizes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Resize {
    /// A panel's edge, side by side.
    Column,
    /// A panel's edge, one above the other.
    Row,
    /// A box that grows down, a text box's grip.
    Vertical,
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

/// An icon beside a pointer, saying what a press does.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Badge {
    pub icon: Icon,
    pub side: Side,
}

/// The badge's quadrant from the hotspot, flipped near the photo's end or bottom edge
/// ([`side`]).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Side {
    /// Below and to the end (the right): the default.
    #[default]
    BelowEnd,
    BelowStart,
    AboveEnd,
    AboveStart,
}

impl Side {
    /// Whether the badge is to the end of the hotspot, not to its start.
    pub fn to_end(self) -> bool {
        matches!(self, Side::BelowEnd | Side::AboveEnd)
    }

    /// Whether the badge is below the hotspot, not above it.
    pub fn below(self) -> bool {
        matches!(self, Side::BelowEnd | Side::BelowStart)
    }
}

/// The quadrant of a badge for a pointer whose hotspot is `hotspot`, in points, with the
/// badge reaching `reach` points from it (its offset and its size) across and down: below
/// and to the end, but to the start where that would leave `shown` at its right, and above
/// where it would leave it at its bottom. The overlay's badge flips by the same rule
/// ([`crate::overlay::Overlay::badge`]).
pub fn side(hotspot: Pos2, reach: f32, shown: Rect) -> Side {
    let to_end = hotspot.x + reach <= shown.right();
    let below = hotspot.y + reach <= shown.bottom();
    match (to_end, below) {
        (true, true) => Side::BelowEnd,
        (false, true) => Side::BelowStart,
        (true, false) => Side::AboveEnd,
        (false, false) => Side::AboveStart,
    }
}

impl Pointer {
    /// The system shape it stands for.
    pub fn fallback(self) -> CursorIcon {
        match self {
            Pointer::Arrow => CursorIcon::Default,
            Pointer::Text => CursorIcon::Text,
            Pointer::Move => CursorIcon::Move,
            Pointer::Resize(resize) => resize.fallback(),
            Pointer::NotAllowed => CursorIcon::NotAllowed,
            Pointer::NoDrop => CursorIcon::NoDrop,
            Pointer::Hand { closed: false } => CursorIcon::Grab,
            Pointer::Hand { closed: true } => CursorIcon::Grabbing,
            Pointer::Precise { badge: _ } => CursorIcon::Crosshair,
            Pointer::Cursor(_) => CursorIcon::Default,
            Pointer::Picker(_) => CursorIcon::Crosshair,
            Pointer::Hidden => CursorIcon::None,
        }
    }
}

impl Resize {
    fn fallback(self) -> CursorIcon {
        match self {
            Resize::Column => CursorIcon::ResizeColumn,
            Resize::Row => CursorIcon::ResizeRow,
            Resize::Vertical => CursorIcon::ResizeVertical,
            Resize::North => CursorIcon::ResizeNorth,
            Resize::South => CursorIcon::ResizeSouth,
            Resize::East => CursorIcon::ResizeEast,
            Resize::West => CursorIcon::ResizeWest,
            Resize::NorthEast => CursorIcon::ResizeNorthEast,
            Resize::NorthWest => CursorIcon::ResizeNorthWest,
            Resize::SouthEast => CursorIcon::ResizeSouthEast,
            Resize::SouthWest => CursorIcon::ResizeSouthWest,
        }
    }
}

/// The windowing system the pointer is drawn for.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Platform {
    Mac,
    Windows,
    Wayland,
    X11,
    /// None the resolver draws for: it asks the system's shapes alone.
    None,
}

/// What the resolver draws a pointer from: the system's own pointer as far as it is known,
/// and whether Apertrust may draw its own art at all.
#[derive(Clone, PartialEq, Debug)]
pub struct PointerEnv {
    pub platform: Platform,
    /// The box art is drawn in: physical pixels, or points on the Mac; on Windows step 1's
    /// box at the scale, which Windows enlarges by its pointer size itself.
    pub size: f32,
    /// The box the system draws its own pointer in, where it is not `size`: on Windows
    /// `CursorBaseSize` × the scale. None elsewhere, where it is `size`.
    pub drawn: Option<f32>,
    /// The display's native pixels per point.
    pub scale: f32,
    pub palette: Palette,
    pub alpha: Alpha,
    /// False: system shapes and the overlay's badge only.
    pub art: bool,
}

/// The colours art is painted in, from the system's own arrow.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Palette {
    pub fill: Color32,
    pub outline: Color32,
    /// Whether the art draws the shadow the system's pointer has.
    pub shadow: bool,
}

/// How the pixels of an image handed to the system carry their alpha.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alpha {
    Straight,
    Premultiplied,
}

/// The Mac's system crosshair, in points (`docs/gui.md`, The pointer's size).
const MAC_BOX: f32 = 24.0;
/// The box Windows draws its pointer in at its first step, before its scale.
const WINDOWS_BOX: f32 = 32.0;
/// The box Linux's themes draw in by default, before the scale.
const LINUX_BOX: f32 = 24.0;

impl PointerEnv {
    /// The environment of `platform` at `scale` native pixels to the point, from what each
    /// platform's pointer is by default until the system's own is read: the box, black fill
    /// and white outline (the reverse on Windows), no shadow, and alpha premultiplied on X11
    /// and straight elsewhere. `art` says whether Apertrust may draw its own.
    pub fn new(platform: Platform, scale: f32, art: bool) -> PointerEnv {
        let size = match platform {
            Platform::Mac => MAC_BOX,
            Platform::Windows => WINDOWS_BOX * scale,
            Platform::Wayland | Platform::X11 | Platform::None => LINUX_BOX * scale,
        };
        let (fill, outline) = match platform {
            Platform::Windows => (Color32::WHITE, Color32::BLACK),
            Platform::Mac | Platform::Wayland | Platform::X11 | Platform::None => {
                (Color32::BLACK, Color32::WHITE)
            }
        };
        let alpha = match platform {
            Platform::X11 => Alpha::Premultiplied,
            Platform::Mac | Platform::Windows | Platform::Wayland | Platform::None => {
                Alpha::Straight
            }
        };
        PointerEnv {
            platform,
            size,
            drawn: None,
            scale,
            palette: Palette {
                fill,
                outline,
                shadow: false,
            },
            alpha,
            art,
        }
    }
}

impl PointerEnv {
    /// The box the system draws its own pointer in: [`PointerEnv::drawn`], else the art's.
    pub fn system_box(&self) -> f32 {
        self.drawn.unwrap_or(self.size)
    }

    /// The overlay's badge, where no pointer image carries it: its side, and its offset from
    /// the hotspot across and down, each half the system pointer's box, in the points of a
    /// frame at `pixels_per_point`, so it follows the pointer's size and never Interface size
    /// (`docs/gui.md`, The pointer's fallback).
    pub fn fallback_badge(&self, pixels_per_point: f32) -> f32 {
        self.points(0.5 * self.system_box(), pixels_per_point)
    }

    /// The quadrant of a badged pointer's badge at `hotspot` over `shown`, the part of the
    /// photo on screen, in a frame at `pixels_per_point`: [`side`], the badged canvas, 1.5
    /// times the system pointer's box, reaching that far.
    pub fn badge_side(&self, hotspot: Pos2, shown: Rect, pixels_per_point: f32) -> Side {
        let canvas = (1.5 * self.system_box()).round();
        side(hotspot, self.points(canvas, pixels_per_point), shown)
    }

    /// `size`, in the environment's unit, in the points of a frame at `pixels_per_point`.
    fn points(&self, size: f32, pixels_per_point: f32) -> f32 {
        let physical = match self.platform {
            Platform::Mac => size * self.scale,
            Platform::Windows | Platform::Wayland | Platform::X11 | Platform::None => size,
        };
        physical / pixels_per_point
    }
}

impl Default for PointerEnv {
    /// No platform, so the system's shapes alone.
    fn default() -> PointerEnv {
        PointerEnv::new(Platform::None, 1.0, true)
    }
}

/// Makes `env` what `ctx`'s pointers are drawn from; a different one drops the art made
/// for the last.
pub fn set_env(ctx: &Context, env: PointerEnv) {
    let changed = ctx
        .data(|data| data.get_temp::<PointerEnv>(env_id()))
        .is_some_and(|last| last != env);
    if changed {
        art::clear(ctx);
    }
    ctx.data_mut(|data| data.insert_temp(env_id(), env));
}

/// What `ctx`'s pointers are drawn from; [`PointerEnv::default`] until [`set_env`].
pub fn env(ctx: &Context) -> PointerEnv {
    ctx.data(|data| data.get_temp::<PointerEnv>(env_id()))
        .unwrap_or_default()
}

/// What [`request`] tells its caller.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shown {
    /// Whether the pointer's image carries its badge, or is its icon, so the caller's overlay
    /// need not draw it: true exactly where the pointer has a badge or is a cursor's or a
    /// picker's icon ([`Pointer::Cursor`], [`Pointer::Picker`]) and its art is made, false
    /// wherever it is the system's shape, art is off or its image is refused.
    pub badge_in_pointer: bool,
}

/// What [`finish`] settled for the frame.
#[derive(Clone, PartialEq, Debug)]
pub struct Resolved {
    /// The pointer the frame shows: the last one requested, unless egui's own widget chose
    /// another shape after it, a text field's I-beam, which wins.
    pub pointer: Option<Pointer>,
    /// The system shape set for it, its [`Pointer::fallback`]; none where egui's choice won
    /// or nothing was requested.
    pub icon: Option<CursorIcon>,
    /// Apertrust's art handed to the system for it, where the resolver draws one; the system
    /// shape stays set as its fallback. On the Mac the image at 1x, its box in points as
    /// pixels, which egui is not given.
    pub image: Option<PointerImage>,
    /// On the Mac, the art at 2x, its hotspot the same point; none elsewhere.
    pub image_2x: Option<PointerImage>,
}

/// The pointer this frame; the last request of a frame wins, as egui's cursor icon does.
/// Its system shape is set at once, so egui's ordering holds: a widget drawn later that sets
/// a cursor of its own wins over it. Its art, where it has any, is made now, so the caller
/// knows whether the image carries the badge.
pub fn request(ctx: &Context, pointer: Pointer) -> Shown {
    ctx.data_mut(|data| data.insert_temp(requested_id(), Some(pointer)));
    #[expect(
        clippy::disallowed_methods,
        reason = "the one place egui's cursor is set (decision 130)"
    )]
    ctx.set_cursor_icon(pointer.fallback());
    let badged = matches!(
        pointer,
        Pointer::Precise { badge: Some(_) } | Pointer::Cursor(_) | Pointer::Picker(_)
    );
    Shown {
        badge_in_pointer: badged && images(ctx, pointer).is_some(),
    }
}

/// `pointer`'s art in `ctx`'s environment and, on the Mac, its 2x image, both made or
/// neither; none where it is the system's shape or an image is refused.
fn images(ctx: &Context, pointer: Pointer) -> Option<(PointerImage, Option<PointerImage>)> {
    let env = env(ctx);
    let image = art::image(ctx, pointer, &env)?;
    match env.platform {
        Platform::Mac => {
            let double = PointerEnv {
                size: 2.0 * env.size,
                ..env
            };
            Some((image, Some(art::image(ctx, pointer, &double)?)))
        }
        Platform::Windows | Platform::Wayland | Platform::X11 | Platform::None => {
            Some((image, None))
        }
    }
}

/// Once a frame, after every widget: what was set, and the art handed to egui for it, if
/// any, as its custom pointer, the system shape staying set as its fallback; on the Mac
/// egui is given none, and the caller hands the art to the system itself. Takes the frame's
/// request, so the next frame starts with none.
pub fn finish(ctx: &Context) -> Resolved {
    let requested = ctx
        .data_mut(|data| data.remove_temp::<Option<Pointer>>(requested_id()))
        .flatten();
    let shown = ctx.output(|output| output.cursor_icon);
    let resolved = match requested {
        Some(pointer) if pointer.fallback() == shown => {
            let (image, image_2x) = images(ctx, pointer).unzip();
            Resolved {
                pointer: Some(pointer),
                icon: Some(shown),
                image,
                image_2x: image_2x.flatten(),
            }
        }
        Some(_) | None => Resolved {
            pointer: None,
            icon: None,
            image: None,
            image_2x: None,
        },
    };
    let custom = match env(ctx).platform {
        Platform::Mac => None,
        Platform::Windows | Platform::Wayland | Platform::X11 | Platform::None => {
            resolved.image.as_ref().map(|image| CustomCursorImage {
                rgba: image.rgba.clone(),
                size: image.size,
                hotspot: image.hotspot,
            })
        }
    };
    #[expect(
        clippy::disallowed_methods,
        reason = "the one place egui's custom pointer is set (decision 130)"
    )]
    ctx.set_cursor_image(custom);
    resolved
}

fn env_id() -> Id {
    Id::unique("apertrust-ui pointer environment")
}

fn requested_id() -> Id {
    Id::unique("apertrust-ui pointer requested")
}

#[cfg(test)]
mod tests;
