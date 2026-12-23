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

//! The Pointers section (`docs/gui.md`, Pointer art): Apertrust's own art in the palette of
//! macOS and Linux and in Windows', over a light, a dark and a busy ground. Each hand at
//! boxes of 24, 32 and 48 pixels and at 1x and 2x, its hotspot marked; the precise
//! crosshair alone and with its badge at those boxes, the pipette at each side and every
//! picker's badge, at 1x on the page and at 1x and 2x in its snapshots, its open centre its
//! own mark; the six Geometry cursors' icons as pointers, at the 32-pixel box, their
//! hotspots marked; and the pickers' pipettes as pointers the same way.

use egui::emath::GuiRounding as _;
use egui::{Color32, ColorImage, Rect, RichText, Sense, TextureOptions, Ui, pos2, vec2};

use super::overlays::{Ground, OVERLAY_PHOTO, overlay_photo};
use crate::Icon;
use crate::pointer::art;
use crate::pointer::{Badge, Palette, Platform, Pointer, PointerEnv, Side};
use crate::theme::Theme;

/// The boxes shown, in pixels.
const BOXES: [f32; 3] = [24.0, 32.0, 48.0];

/// A tile's height, in points: the biggest box at 1x and a margin.
const TILE_HEIGHT: f32 = 60.0;

/// The hotspot's mark.
const MARK: Color32 = Color32::from_rgb(255, 0, 64);

/// The palettes shown, by the platforms that use them.
const PALETTES: [(&str, Palette); 2] = [
    (
        "Black on white, macOS and Linux",
        Palette {
            fill: Color32::BLACK,
            outline: Color32::WHITE,
            shadow: false,
        },
    ),
    (
        "White on black with a shadow, Windows",
        Palette {
            fill: Color32::WHITE,
            outline: Color32::BLACK,
            shadow: true,
        },
    ),
];

/// The badges a picker shows: its cursor's icon, or the pipette.
const BADGES: [Icon; 4] = [
    Icon::Pick,
    Icon::PickWhiteBalance,
    Icon::PickExposure,
    Icon::PickColourCalibration,
];

/// The icons of the six Geometry cursors, each drawn as its pointer, in three and three.
const CURSORS: [[Icon; 3]; 2] = [
    [Icon::FreehandRotation, Icon::Straighten, Icon::RotateLeft],
    [Icon::RotateRight, Icon::FlipHorizontal, Icon::FlipVertical],
];

/// The icons of the picker cursors, each drawn as its pointer, three to a row: the plain
/// pipette, then each picker's own.
const PICKERS: [Icon; 10] = [
    Icon::Pick,
    Icon::PickWhiteBalance,
    Icon::PickExposure,
    Icon::PickExposureReference,
    Icon::PickColourCalibration,
    Icon::PickArea,
    Icon::PickColourBalanceGlobal,
    Icon::PickColourBalanceShadows,
    Icon::PickColourBalanceMidTones,
    Icon::PickColourBalanceHighlights,
];

/// The gap between pointers in a precise row's tile, and before the first, in points.
const GAP: f32 = 6.0;

/// The hands in both palettes at 1x and 2x, then the precise pointer in both at 1x, under
/// the grounds' names.
pub(super) fn pointers(ui: &mut Ui, t: &Theme) {
    hands(ui, t);
    for (_, palette) in PALETTES {
        precise(ui, t, palette, &[1.0]);
        cursor_icons(ui, t, palette, &[1.0]);
        picker_icons(ui, t, palette, &[1.0]);
    }
}

/// The grounds' names over their column of tiles.
fn grounds(ui: &mut Ui, t: &Theme) {
    ui.horizontal(|ui| {
        for ground in ["Light", "Dark", "Busy"] {
            let (rect, _) =
                ui.allocate_exact_size(vec2(OVERLAY_PHOTO.x, t.sizes.row), Sense::hover());
            ui.painter().text(
                rect.left_center(),
                egui::Align2::LEFT_CENTER,
                ground,
                egui::FontId::proportional(t.text.body),
                t.colors.text_secondary,
            );
        }
    });
}

/// Both hands in both palettes at 1x and 2x, under the grounds' names.
pub(super) fn hands(ui: &mut Ui, t: &Theme) {
    let ctx = ui.ctx().clone();
    grounds(ui, t);
    for (name, palette) in PALETTES {
        for scale in [1.0, 2.0] {
            for closed in [false, true] {
                let hand = if closed { "closed hand" } else { "open hand" };
                ui.label(
                    RichText::new(format!("{name}, {hand}, {scale}x"))
                        .color(t.colors.text_secondary),
                );
                ui.horizontal(|ui| {
                    for ground in Ground::ALL {
                        let tile = vec2(OVERLAY_PHOTO.x, TILE_HEIGHT);
                        let (rect, _) = ui.allocate_exact_size(tile, Sense::hover());
                        let rect = rect.round_to_pixels(ui.pixels_per_point());
                        paint_ground(ui, &ctx, rect, ground);
                        let row = BOXES.map(|size| (Pointer::Hand { closed }, size));
                        paint_row(ui, &ctx, rect, &row, palette, scale);
                    }
                });
            }
        }
        ui.add_space(t.spacing.xs);
    }
}

/// `ground`'s photo stretched over `rect`.
fn paint_ground(ui: &Ui, ctx: &egui::Context, rect: Rect, ground: Ground) {
    let photo = overlay_photo(ctx, ground, false);
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter()
        .image(photo.texture.id(), rect, uv, Color32::WHITE);
}

/// The precise pointer in `palette` at each of `scales`, under the grounds' names: alone at
/// each of the [`BOXES`]; with the pipette at each of them; with each picker's badge at the
/// smallest; and with the pipette at each side, as the corner of a photo turns it, in a
/// square of four.
pub(super) fn precise(ui: &mut Ui, t: &Theme, palette: Palette, scales: &[f32]) {
    let ctx = ui.ctx().clone();
    let name = (PALETTES.iter())
        .find(|(_, shown)| *shown == palette)
        .map_or("A custom palette", |(name, _)| name);
    grounds(ui, t);
    let badged = |icon: Icon, side: Side| Pointer::Precise {
        badge: Some(Badge { icon, side }),
    };
    for &scale in scales {
        let alone = BOXES.map(|size| (Pointer::Precise { badge: None }, size));
        let piped = BOXES.map(|size| (badged(Icon::Pick, Side::BelowEnd), size));
        let badges = BADGES.map(|icon| (badged(icon, Side::BelowEnd), BOXES[0]));
        let rows: [(&str, &[(Pointer, f32)]); 3] = [
            ("the crosshair alone", &alone),
            ("with the pipette", &piped),
            ("with each picker's badge", &badges),
        ];
        for (what, row) in rows {
            ui.label(
                RichText::new(format!("{name}, {what}, {scale}x")).color(t.colors.text_secondary),
            );
            ui.horizontal(|ui| {
                for ground in Ground::ALL {
                    let rect = tile(ui, &ctx, ground, row);
                    paint_precise(ui, &ctx, rect, row, palette, scale);
                }
            });
        }
        ui.label(
            RichText::new(format!("{name}, the pipette at each side, {scale}x"))
                .color(t.colors.text_secondary),
        );
        let size = BOXES[1];
        ui.horizontal(|ui| {
            for ground in Ground::ALL {
                let pairs = [
                    [Side::AboveStart, Side::AboveEnd],
                    [Side::BelowStart, Side::BelowEnd],
                ]
                .map(|sides| sides.map(|side| (badged(Icon::Pick, side), size)));
                let half = tile_height(&pairs[0]);
                let whole = vec2(OVERLAY_PHOTO.x, 2.0 * half);
                let (rect, _) = ui.allocate_exact_size(whole, Sense::hover());
                let rect = rect.round_to_pixels(ui.pixels_per_point());
                paint_ground(ui, &ctx, rect, ground);
                for (index, pair) in pairs.iter().enumerate() {
                    let top = rect.top() + index as f32 * half;
                    let row = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), half));
                    paint_precise(ui, &ctx, row, pair, palette, scale);
                }
            }
        });
    }
    ui.add_space(t.spacing.xs);
}

/// The six Geometry cursors' icons as pointers in `palette` at each of `scales`, under the
/// grounds' names, at the 32-pixel box, each with its hotspot's pixel ringed.
pub(super) fn cursor_icons(ui: &mut Ui, t: &Theme, palette: Palette, scales: &[f32]) {
    let ctx = ui.ctx().clone();
    let name = (PALETTES.iter())
        .find(|(_, shown)| *shown == palette)
        .map_or("A custom palette", |(name, _)| name);
    grounds(ui, t);
    let size = BOXES[1];
    let half = size + 2.0 * GAP;
    for &scale in scales {
        ui.label(
            RichText::new(format!("{name}, each Geometry cursor's icon, {scale}x"))
                .color(t.colors.text_secondary),
        );
        ui.horizontal(|ui| {
            for ground in Ground::ALL {
                let whole = vec2(OVERLAY_PHOTO.x, 2.0 * half);
                let (rect, _) = ui.allocate_exact_size(whole, Sense::hover());
                let rect = rect.round_to_pixels(ui.pixels_per_point());
                paint_ground(ui, &ctx, rect, ground);
                for (index, icons) in CURSORS.iter().enumerate() {
                    let top = rect.top() + index as f32 * half;
                    let row = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), half));
                    let row_of = icons.map(|icon| (Pointer::Cursor(icon), size));
                    paint_row(ui, &ctx, row, &row_of, palette, scale);
                }
            }
        });
    }
    ui.add_space(t.spacing.xs);
}

/// The pickers' pipettes as pointers in `palette` at each of `scales`, under the grounds'
/// names, at the 32-pixel box, each with its hotspot's pixel ringed, just past the tip.
pub(super) fn picker_icons(ui: &mut Ui, t: &Theme, palette: Palette, scales: &[f32]) {
    let ctx = ui.ctx().clone();
    let name = (PALETTES.iter())
        .find(|(_, shown)| *shown == palette)
        .map_or("A custom palette", |(name, _)| name);
    grounds(ui, t);
    let size = BOXES[1];
    let half = size + 2.0 * GAP;
    let rows = PICKERS.len().div_ceil(3);
    for &scale in scales {
        ui.label(
            RichText::new(format!("{name}, each picker's pipette, {scale}x"))
                .color(t.colors.text_secondary),
        );
        ui.horizontal(|ui| {
            for ground in Ground::ALL {
                let whole = vec2(OVERLAY_PHOTO.x, rows as f32 * half);
                let (rect, _) = ui.allocate_exact_size(whole, Sense::hover());
                let rect = rect.round_to_pixels(ui.pixels_per_point());
                paint_ground(ui, &ctx, rect, ground);
                for (index, icons) in PICKERS.chunks(3).enumerate() {
                    let top = rect.top() + index as f32 * half;
                    let row = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), half));
                    let row_of: Vec<_> = (icons.iter())
                        .map(|&icon| (Pointer::Picker(icon), size))
                        .collect();
                    paint_row(ui, &ctx, row, &row_of, palette, scale);
                }
            }
        });
    }
    ui.add_space(t.spacing.xs);
}

/// A tile over `ground` as tall as `row` needs ([`tile_height`]).
fn tile(ui: &mut Ui, ctx: &egui::Context, ground: Ground, row: &[(Pointer, f32)]) -> Rect {
    let size = vec2(OVERLAY_PHOTO.x, tile_height(row));
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let rect = rect.round_to_pixels(ui.pixels_per_point());
    paint_ground(ui, ctx, rect, ground);
    rect
}

/// The height of a tile holding `row`, in points: its largest image's, as many points as
/// its box has logical pixels at any scale, and a gap each side.
fn tile_height(row: &[(Pointer, f32)]) -> f32 {
    let largest = (row.iter())
        .map(|&(pointer, size)| match pointer {
            Pointer::Precise { badge: Some(_) } => (1.5 * size).round(),
            _ => size,
        })
        .fold(0.0, f32::max);
    largest + 2.0 * GAP
}

/// `row`, each pointer at its box, along `rect` from its start, `GAP` apart, drawn at `scale`
/// pixels to the point: their open centres their own marks.
fn paint_precise(
    ui: &Ui,
    ctx: &egui::Context,
    rect: Rect,
    row: &[(Pointer, f32)],
    palette: Palette,
    scale: f32,
) {
    let mut x = rect.left() + GAP;
    for &(pointer, size) in row {
        let at = pos2(x, rect.center().y);
        if let Some((place, _)) = paint_one(ui, ctx, at, pointer, size, palette, scale) {
            x += place.width() + GAP;
        }
    }
}

/// `row`, each pointer at its box, along `rect` from 12 points in, 14 apart, drawn at `scale`
/// pixels to the point, each with its hotspot's pixel ringed.
fn paint_row(
    ui: &Ui,
    ctx: &egui::Context,
    rect: Rect,
    row: &[(Pointer, f32)],
    palette: Palette,
    scale: f32,
) {
    let mut x = rect.left() + 12.0;
    for &(pointer, size) in row {
        let at = pos2(x, rect.center().y);
        let Some((place, made)) = paint_one(ui, ctx, at, pointer, size, palette, scale) else {
            continue;
        };
        // The hotspot's pixel, ringed a pixel outside it.
        let pixel = vec2(1.0, 1.0) / scale;
        let hotspot =
            place.min + vec2(f32::from(made.hotspot[0]), f32::from(made.hotspot[1])) / scale;
        ui.painter().rect_stroke(
            Rect::from_min_size(hotspot, pixel).expand(pixel.x),
            0.0,
            egui::Stroke::new(1.0 / ui.pixels_per_point(), MARK),
            egui::StrokeKind::Outside,
        );
        x += place.width() + 14.0;
    }
}

/// `pointer` at a box of `size` logical pixels, drawn at `scale` pixels to the point from
/// `at`, its left and its centre's height, as Windows' art is made in `palette`: where it
/// went, and the image.
fn paint_one(
    ui: &Ui,
    ctx: &egui::Context,
    at: egui::Pos2,
    pointer: Pointer,
    size: f32,
    palette: Palette,
    scale: f32,
) -> Option<(Rect, art::PointerImage)> {
    let env = PointerEnv {
        size: size * scale,
        palette,
        ..PointerEnv::new(Platform::Windows, scale, true)
    };
    let made = art::image(ctx, pointer, &env)?;
    let shrunk = scale > ui.pixels_per_point();
    let texture = texture_of(ctx, pointer, &made, palette, shrunk);
    let points = vec2(f32::from(made.size[0]), f32::from(made.size[1])) / scale;
    let at = pos2(at.x, at.y - points.y / 2.0).round_to_pixels(ui.pixels_per_point());
    let place = Rect::from_min_size(at, points);
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().image(texture.id(), place, uv, Color32::WHITE);
    Some((place, made))
}

/// The image as a texture, made once and kept in the context: pixel for pixel, or, when
/// `shrunk` into fewer pixels than it has, averaged, since egui's nearest texel at exactly
/// half the size is a tie each GPU breaks its own way.
fn texture_of(
    ctx: &egui::Context,
    pointer: Pointer,
    made: &art::PointerImage,
    palette: Palette,
    shrunk: bool,
) -> egui::TextureHandle {
    let id = egui::Id::unique(("gallery pointer", pointer, made.size, palette, shrunk));
    if let Some(texture) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return texture;
    }
    let image = ColorImage::from_rgba_unmultiplied(
        [usize::from(made.size[0]), usize::from(made.size[1])],
        &made.rgba,
    );
    let options = if shrunk {
        TextureOptions::LINEAR
    } else {
        TextureOptions::NEAREST
    };
    let texture = ctx.load_texture("gallery pointer", image, options);
    ctx.data_mut(|d| d.insert_temp(id, texture.clone()));
    texture
}
