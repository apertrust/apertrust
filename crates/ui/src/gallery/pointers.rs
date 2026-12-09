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

//! The Pointers section (`docs/gui.md`, Pointer art): each hand, Apertrust's own art, in the
//! palette of macOS and Linux and in Windows', at boxes of 24, 32 and 48 pixels and at 1x
//! and 2x, over a light, a dark and a busy ground, its hotspot marked.

use egui::emath::GuiRounding as _;
use egui::{Color32, ColorImage, Rect, RichText, Sense, TextureOptions, Ui, pos2, vec2};

use super::overlays::{Ground, OVERLAY_PHOTO, overlay_photo};
use crate::pointer::art;
use crate::pointer::{Palette, Platform, Pointer, PointerEnv};
use crate::theme::Theme;

/// The boxes shown, in pixels.
const BOXES: [f32; 3] = [24.0, 32.0, 48.0];

/// A tile's height, in points: the biggest box at 1x and a margin.
const TILE_HEIGHT: f32 = 60.0;

/// The hotspot's mark.
const MARK: Color32 = Color32::from_rgb(255, 0, 64);

/// Both hands in both palettes at 1x and 2x, under the grounds' names.
pub(super) fn pointers(ui: &mut Ui, t: &Theme) {
    let ctx = ui.ctx().clone();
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
    let palettes = [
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
    for (name, palette) in palettes {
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
                        paint_hands(ui, &ctx, rect, Pointer::Hand { closed }, palette, scale);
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

/// `pointer` at each of the [`BOXES`] in a row along `rect`, drawn at `scale` pixels to the
/// point, each with its hotspot's pixel ringed.
fn paint_hands(
    ui: &Ui,
    ctx: &egui::Context,
    rect: Rect,
    pointer: Pointer,
    palette: Palette,
    scale: f32,
) {
    let mut x = rect.left() + 12.0;
    for size in BOXES {
        let env = PointerEnv {
            size: size * scale,
            palette,
            ..PointerEnv::new(Platform::Windows, scale, true)
        };
        let Some(made) = art::image(ctx, pointer, &env) else {
            continue;
        };
        let shrunk = scale > ui.pixels_per_point();
        let texture = texture_of(ctx, pointer, &made, palette, shrunk);
        let points = vec2(f32::from(made.size[0]), f32::from(made.size[1])) / scale;
        let at = pos2(x, rect.center().y - points.y / 2.0).round_to_pixels(ui.pixels_per_point());
        let place = Rect::from_min_size(at, points);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(texture.id(), place, uv, Color32::WHITE);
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
        x += points.x + 14.0;
    }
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
