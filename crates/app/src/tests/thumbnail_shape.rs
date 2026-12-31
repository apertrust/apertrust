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
//! The thumbnails' shape in the Browser's cells, `browser.thumbnail_shape` (`docs/gui.md`,
//! The cell): the size a cell asks its thumbnail at, and where the picture lies.

use super::*;
use apertrust_engine::session::library::Thumbnail;
use apertrust_ui::components::ThumbnailShape;
use eframe::egui::{Shape, TextureId, vec2};

/// The size of the folder's thumbnails last asked for.
fn asked_size(harness: &Harness<'_, Bench>) -> Option<u32> {
    let sent = harness.state().record.sent();
    sent.iter().rev().find_map(|command| match command {
        Command::Library(LibraryCommand::Thumbnails { size, .. }) => Some(*size),
        _ => None,
    })
}

/// The bounds of each mesh drawing a thumbnail's texture.
fn pictures(harness: &Harness<'_, Bench>) -> Vec<egui::Rect> {
    let thumbnails: Vec<TextureId> = (harness.ctx.tex_manager().read().allocated())
        .filter(|(_, meta)| meta.name.starts_with("thumbnail "))
        .map(|(id, _)| *id)
        .collect();
    (harness.output().shapes.iter())
        .filter_map(|clipped| match &clipped.shape {
            Shape::Mesh(mesh) if thumbnails.contains(&mesh.texture_id) => Some(mesh.calc_bounds()),
            _ => None,
        })
        .collect()
}

/// At Medium, 120 points, Fit in square asks for a thumbnail of the square's size and draws
/// a 3:2 picture whole in it; Fill square asks for one half as large again and draws it over
/// the whole square.
#[test]
fn the_thumbnail_shape_sizes_what_a_cell_asks_for_and_draws() {
    for (shape, size, drawn) in [
        (ThumbnailShape::FitInSquare, 128, vec2(120.0, 80.0)),
        (ThumbnailShape::FillSquare, 256, vec2(120.0, 120.0)),
    ] {
        let settings = Settings {
            browser: settings::BrowserSettings {
                thumbnail_shape: shape,
                ..settings::BrowserSettings::default()
            },
            ..Settings::default()
        };
        let mut harness = bench_with(OperatingSystem::Nix, &settings);
        harness.state_mut().open_folder_at("/photos", &["a.ARW"]);
        harness.run();
        assert_eq!(asked_size(&harness), Some(size), "{shape:?}");

        let open = harness.state().mirror.folder.latest();
        harness
            .state()
            .queue(Event::Library(LibraryEvent::Thumbnail {
                open,
                photo: "a.ARW".to_owned(),
                size,
                image: Some(Thumbnail {
                    width: 3,
                    height: 2,
                    pixels: vec![128; 24].into(),
                }),
            }));
        harness.run();
        let pictures = pictures(&harness);
        let [picture] = pictures[..] else {
            panic!("{shape:?}: drawn once: {pictures:?}");
        };
        assert!(
            (picture.size() - drawn).length() < 0.01,
            "{shape:?}: {picture:?}"
        );
    }
}
