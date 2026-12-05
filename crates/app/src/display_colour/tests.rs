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

use super::*;
use crate::testing::display_colour::{display_p3, followed};
use crate::testing::settings::Folder;

/// What `ctx`'s window converts with in the pass under way.
fn taken(ctx: &egui::Context) -> Conversion {
    ctx.data(|d| d.get_temp::<Conversion>(conversion_id()))
        .flatten()
}

fn pass(ctx: &egui::Context) {
    ctx.run_ui(egui::RawInput::default(), |_| {})
        .textures_delta
        .clear();
}

#[test]
fn the_system_s_profile_is_srgb_and_converts_nothing() {
    let applied = Display::default().applied();
    assert_eq!(applied.generation, 0);
    assert!(applied.conversion.is_none());
}

#[test]
fn a_profile_file_is_built_and_swapped_in() {
    let folder = Folder::new("display-colour-built");
    let p3 = display_p3(&folder.0);
    let display = Display::default();
    followed(&display, &p3.to_string_lossy());
    let applied = display.applied();
    assert_eq!(applied.generation, 1);
    assert!(applied.conversion.is_some());
    assert_eq!(
        &*applied.about,
        "Display P3 (Display P3.icc), matrix, converted"
    );
    // The same transform again is the LUT kept.
    followed(&display, SYSTEM);
    assert!(display.applied().conversion.is_none());
    followed(&display, &p3.to_string_lossy());
    let again = display.applied().conversion.expect("a LUT");
    assert!(std::ptr::eq(again, applied.conversion.expect("a LUT")));
}

#[test]
fn a_file_that_is_no_profile_leaves_srgb() {
    let folder = Folder::new("display-colour-unread");
    let path = folder.0.join("notes.icc");
    std::fs::write(&path, "not a profile").expect("a file");
    let display = Display::default();
    followed(&display, &path.to_string_lossy());
    let applied = display.applied();
    assert_eq!(applied.generation, 1);
    assert!(applied.conversion.is_none());
    assert_eq!(&*applied.about, "notes.icc unread, sRGB, no transform");
}

/// A transform built while a frame is drawn is taken as the next one begins, never during
/// it.
#[test]
fn a_window_takes_a_new_transform_as_its_next_pass_begins() {
    let folder = Folder::new("display-colour-pass");
    let p3 = display_p3(&folder.0);
    let display = Display::default();
    let ctx = egui::Context::default();
    install(&ctx, &display, "main");
    pass(&ctx);
    assert!(taken(&ctx).is_none());
    followed(&display, &p3.to_string_lossy());
    assert!(taken(&ctx).is_none());
    pass(&ctx);
    assert_eq!(taken(&ctx), display.applied().conversion);
    assert!(taken(&ctx).is_some());
}
