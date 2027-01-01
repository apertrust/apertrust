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
use crate::testing::display_colour::{display_p3, followed, followed_screen, probe};
use crate::testing::settings::Folder;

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

/// `system` is the screen's ICC profile where the system gives one, converted to.
#[test]
fn the_screen_s_profile_is_converted_to_for_system() {
    let folder = Folder::new("display-colour-screen");
    let icc = std::fs::read(display_p3(&folder.0)).expect("the profile");
    let display = Display::default();
    let screen = ScreenColour::Profile {
        icc,
        output: Some("DP-6".to_owned()),
        source: "the compositor".to_owned(),
    };
    followed_screen(&display, screen);
    let applied = display.applied();
    assert_eq!(applied.generation, 1);
    assert!(applied.conversion.is_some());
    assert_eq!(
        &*applied.about,
        "system, Display P3 (DP-6), matrix, converted, from the compositor"
    );
}

/// Where the system converts the window, or says nothing of its screen, `system` converts
/// nothing.
#[test]
fn the_system_converting_leaves_no_transform() {
    let display = Display::default();
    let by = "the compositor".to_owned();
    followed_screen(&display, ScreenColour::SystemConverts { by });
    let applied = display.applied();
    assert!(applied.conversion.is_none());
    assert_eq!(
        &*applied.about,
        "system, converted by the compositor, no transform"
    );
    let why = "no protocol".to_owned();
    followed_screen(&display, ScreenColour::Unknown { why });
    let applied = display.applied();
    assert_eq!(applied.generation, 2);
    assert!(applied.conversion.is_none());
    assert_eq!(&*applied.about, "system, sRGB (no protocol), no transform");
}

/// An ICC file's path wins over the screen: a new screen builds nothing, and `system`
/// asked again takes the screen last told.
#[test]
fn a_profile_file_wins_over_the_screen() {
    let folder = Folder::new("display-colour-file-wins");
    let p3 = display_p3(&folder.0);
    let display = Display::default();
    followed(&display, &p3.to_string_lossy());
    let builds = display.lock().builds;
    let by = "the compositor".to_owned();
    display.follow_screen(ScreenColour::SystemConverts { by }, || {});
    assert_eq!(display.lock().builds, builds);
    let applied = display.applied();
    assert_eq!(applied.generation, 1);
    assert!(applied.conversion.is_some());
    followed(&display, SYSTEM);
    let applied = display.applied();
    assert!(applied.conversion.is_none());
    assert_eq!(
        &*applied.about,
        "system, converted by the compositor, no transform"
    );
}

/// A file asked for after the screen is told is the file's transform, not the screen's.
#[test]
fn a_profile_file_asked_after_the_screen_is_the_file_s() {
    let folder = Folder::new("display-colour-file-after");
    let p3 = display_p3(&folder.0);
    let display = Display::default();
    let by = "the compositor".to_owned();
    followed_screen(&display, ScreenColour::SystemConverts { by });
    assert!(display.applied().conversion.is_none());
    followed(&display, &p3.to_string_lossy());
    let applied = display.applied();
    assert_eq!(applied.generation, 2);
    assert_eq!(applied.conversion, Some(p3_lut()));
    assert_eq!(
        &*applied.about,
        "Display P3 (Display P3.icc), matrix, converted"
    );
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
    let _ = install(&ctx, &display, "main");
    pass(&ctx);
    assert!(conversion(&ctx).is_none());
    followed(&display, &p3.to_string_lossy());
    assert!(conversion(&ctx).is_none());
    pass(&ctx);
    assert_eq!(conversion(&ctx), display.applied().conversion);
    assert!(conversion(&ctx).is_some());
}

/// Display P3's LUT, built from its profile as the app builds it, once: the tests that
/// use it run in parallel, and each building it would race on its one folder.
fn p3_lut() -> &'static Lut {
    static LUT: std::sync::OnceLock<&'static Lut> = std::sync::OnceLock::new();
    LUT.get_or_init(|| {
        let folder = Folder::new("display-colour-lut");
        let display = Display::default();
        followed(&display, &display_p3(&folder.0).to_string_lossy());
        display.applied().conversion.expect("a LUT")
    })
}

#[test]
fn a_colour_is_converted_with_its_alpha_kept() {
    let lut = p3_lut();
    let red = lut.colour(Color32::from_rgb(255, 0, 0));
    assert_eq!(red, Color32::from_rgb(234, 51, 35));
    // Half covered: unpremultiplied, converted, premultiplied again.
    let half = lut.colour(Color32::from_rgba_unmultiplied(255, 0, 0, 128));
    assert_eq!(half, Color32::from_rgba_unmultiplied(234, 51, 35, 128));
    assert_eq!(lut.colour(Color32::TRANSPARENT), Color32::TRANSPARENT);
}

/// Every shape's colours and every image uploaded go through it, but the font atlas, whose
/// white coverage the text's colour tints, and text's mark for its fallback colour.
#[test]
fn the_output_is_converted_but_the_font_atlas() {
    use egui::TextureOptions;
    use egui::emath::TSTransform;
    use egui::epaint::{ClippedShape, ImageDelta, Shape};
    let lut = Lut::of(probe());
    let red = Color32::from_rgb(255, 0, 0);
    let image =
        |colour| ImageDelta::full(ColorImage::filled([2, 2], colour), TextureOptions::LINEAR);
    let mut output = egui::FullOutput::default();
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(4.0, 4.0));
    output.shapes = vec![
        ClippedShape {
            clip_rect: rect,
            shape: Shape::rect_filled(rect, 0.0, red),
            transform_after_tessellation: TSTransform::IDENTITY,
        },
        ClippedShape {
            clip_rect: rect,
            shape: Shape::line_segment([rect.min, rect.max], (1.0, Color32::PLACEHOLDER)),
            transform_after_tessellation: TSTransform::IDENTITY,
        },
    ];
    let (atlas, picture) = (TextureId::Managed(0), TextureId::Managed(1));
    output
        .textures_delta
        .set
        .insert(atlas, [image(Color32::WHITE)].into());
    output
        .textures_delta
        .set
        .insert(picture, [image(red)].into());
    lut.output(&mut output);
    let Shape::Rect(converted) = &output.shapes[0].shape else {
        panic!("a rectangle");
    };
    assert_eq!(converted.fill, Color32::BLACK);
    let Shape::LineSegment { stroke, .. } = &output.shapes[1].shape else {
        panic!("a line");
    };
    assert_eq!(stroke.color, Color32::PLACEHOLDER);
    let pixels = |id| {
        let ImageData::Color(image) = &output.textures_delta.set[&id][0].image;
        image.pixels().to_vec()
    };
    assert_eq!(pixels(atlas), vec![Color32::WHITE; 4]);
    assert_eq!(pixels(picture), vec![Color32::BLACK; 4]);
    output.textures_delta.clear();
}
