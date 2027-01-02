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

//! The on-photo overlay's primitives (`docs/gui.md`, On-photo overlays): the gallery's
//! section, each weight, handle and point mark, the label and the focus ring over a light,
//! a dark and a busy photo, photographed at twice the size, where a line's pixels show. The
//! overlay's colours are the same in every theme but the high-contrast theme's plate; the
//! gallery's snapshots hold the section, and the ring's colour and that plate, in each. Accepted with `UPDATE_SNAPSHOTS=1 cargo test -p
//! apertrust-ui --test overlay`, reviewed like a golden image.

mod common;

use apertrust_ui::Builtin;
use apertrust_ui::gallery::Gallery;

fn photograph(which: Builtin, name: &str) {
    let size = egui::vec2(600.0, 900.0);
    common::photograph_section(which, size, name, Gallery::show_overlays);
}

#[test]
fn the_overlays_in_the_dark_theme() {
    photograph(Builtin::Dark, "overlay-dark");
}

/// A reading photo mode's marks (decision 139) over a light, a dark and a busy photo:
/// darktable's exposure cursor at a tone raised, lowered and above 0 EV, hatched, and with
/// nothing read; and a fixed tone's pin.
#[test]
fn the_tone_marks_in_the_dark_theme() {
    let size = egui::vec2(600.0, 900.0);
    common::photograph_section(
        Builtin::Dark,
        size,
        "overlay-tones-dark",
        Gallery::show_tone_marks,
    );
}

/// darktable's ten guide types (decision 92), each over a mid-grey photo 280 by 180 points,
/// unflipped but for harmonious triangles and the golden spiral, flipped both ways beside
/// their unflipped forms: the overlay's secondary line, the grid's at its lower opacities.
#[test]
fn the_guides_are_photographed() {
    use apertrust_ui::guides::{self, Guide, GuideFlip};
    use apertrust_ui::testing::harness;
    let photo = egui::vec2(280.0, 180.0);
    let mut cells: Vec<(Guide, GuideFlip)> = Guide::ALL
        .into_iter()
        .map(|guide| (guide, GuideFlip::None))
        .collect();
    cells.push((Guide::HarmoniousTriangles, GuideFlip::Both));
    cells.push((Guide::GoldenSpiral, GuideFlip::Both));
    let rows = cells.len().div_ceil(2) as f32;
    let size = egui::vec2(2.0 * photo.x + 36.0, rows * (photo.y + 12.0) + 12.0);
    let mut harness = harness()
        .with_size(size)
        .with_pixels_per_point(2.0)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, apertrust_ui::Theme::default()))
        .build_ui(move |ui| {
            let painter = ui.painter();
            painter.rect_filled(ui.ctx().content_rect(), 0.0, egui::Color32::from_gray(40));
            for (i, (guide, flip)) in cells.iter().enumerate() {
                let at = egui::pos2(
                    12.0 + (i % 2) as f32 * (photo.x + 12.0),
                    12.0 + (i / 2) as f32 * (photo.y + 12.0),
                );
                let rect = egui::Rect::from_min_size(at, photo);
                painter.rect_filled(rect, 0.0, egui::Color32::from_gray(119));
                guides::draw(&painter.with_clip_rect(rect), rect, *guide, *flip);
            }
        });
    harness.run();
    harness.snapshot("guides");
}

/// The level grid (decision 182) over a bright photo and a dark one, each 280 by 180
/// points, photographed at twice the size: the overlay's white over its black, thin, so it
/// reads on both and the photo shows through.
#[test]
fn the_level_grid_is_photographed_over_a_bright_and_a_dark_photo() {
    use apertrust_ui::level_grid;
    use apertrust_ui::testing::harness;
    let photo = egui::vec2(280.0, 180.0);
    let size = egui::vec2(2.0 * photo.x + 36.0, photo.y + 24.0);
    let mut harness = harness()
        .with_size(size)
        .with_pixels_per_point(2.0)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, apertrust_ui::Theme::default()))
        .build_ui(move |ui| {
            let painter = ui.painter();
            painter.rect_filled(ui.ctx().content_rect(), 0.0, egui::Color32::from_gray(40));
            for (i, grey) in [225, 30].into_iter().enumerate() {
                let at = egui::pos2(12.0 + i as f32 * (photo.x + 12.0), 12.0);
                let rect = egui::Rect::from_min_size(at, photo);
                painter.rect_filled(rect, 0.0, egui::Color32::from_gray(grey));
                level_grid::draw(&painter.with_clip_rect(rect), rect);
            }
        });
    harness.run();
    harness.snapshot("level_grid");
}
