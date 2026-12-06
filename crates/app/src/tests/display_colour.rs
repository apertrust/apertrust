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

//! Display colour on the app's frame (decision 26): every colour the window draws goes
//! through the display's transform.

use super::*;
use crate::testing::display_colour::probe;

/// The pixels of `harness`'s frame, drawn, that are not black.
fn lit(harness: &mut Harness<'_, Bench>) -> usize {
    let drawn = harness.render().expect("drawn");
    let (pixels, _) = drawn.as_raw().as_chunks::<4>();
    pixels
        .iter()
        .filter(|pixel| pixel[..3] != [0, 0, 0])
        .count()
}

/// The frames `harness` draws until the transform the app builds, off the UI thread, for
/// the display's profile its settings name is swapped in; the transform.
fn converting(harness: &mut Harness<'_, Bench>) -> &'static crate::display_colour::Lut {
    let began = Instant::now();
    loop {
        harness.run();
        if let Some(lut) = crate::display_colour::conversion(&harness.ctx) {
            return lut;
        }
        assert!(
            began.elapsed() < Duration::from_secs(30),
            "no transform built"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// With a transform that takes every colour to black, the frame's shapes are black
/// wherever they draw: a shape's colour, an icon's tint or text's, that reached the window
/// unconverted would show. Images are checked by `display_colour::tests`.
#[test]
fn every_shape_the_window_draws_goes_through_the_display_s_transform() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.run();
    assert!(lit(&mut harness) > 0);
    let display = crate::display_colour::display(&harness.ctx).expect("the main window's");
    display.swap(Some(probe()), "probe");
    harness.run();
    assert_eq!(lit(&mut harness), 0);
}

/// A photo of every hue across, saturated at the top and grey at the bottom, `width` ×
/// `height`: sRGB-encoded, as the session's frames are.
fn hues(width: u32, height: u32) -> impl Fn(u32, u32) -> [f32; 4] {
    move |x, y| {
        let hue = x as f32 / width as f32 * 6.0;
        let grey = y as f32 / (height - 1) as f32;
        let channel = |offset: f32| {
            let distance = ((hue - offset).rem_euclid(6.0) - 3.0).abs();
            let pure = (distance - 1.0).clamp(0.0, 1.0);
            pure + (0.5 - pure) * grey
        };
        [channel(0.0), channel(4.0), channel(2.0), 1.0]
    }
}

/// With a Display P3 display, the window as it shows: the Toolbar, Exposure's page and a
/// photo of every hue, each converted from sRGB, the photo in the viewport's shader.
#[test]
fn a_display_p3_window_looks_as_its_snapshot_shows() {
    let folder = crate::testing::settings::Folder::new("display-colour-snapshot");
    let p3 = crate::testing::display_colour::display_p3(&folder.0);
    let mut harness = bench_drawing_the_photo(egui::vec2(1000.0, 600.0), 1.0);
    harness.state_mut().shell.set_section_open("exposure", true);
    harness.state().open_sized([3000, 2000]);
    harness.state().frame_drawn([3000, 2000], hues(300, 200));
    harness.state_mut().shell.display_profile = p3.to_string_lossy().into_owned();
    converting(&mut harness);
    harness.run();
    harness.snapshot("display-colour-p3-dark");
}

/// The hook's cost on the UI thread for a 4K frame, 1920 × 1080 points at two pixels a
/// point, a photo open and every tool of the Adjust tab open, through Display P3's
/// transform: the frame's shapes converted as egui hands them over each frame, their text
/// cloned from egui's cache; and for one 1024 × 1024 thumbnail's upload. Timed, not checked; run it with `--release --ignored
/// --nocapture` (`docs/gui.md`, Display colour).
#[test]
#[ignore = "a timing, for docs/gui.md"]
fn the_hook_s_cost_on_a_4k_frame() {
    let folder = crate::testing::settings::Folder::new("display-colour-timing");
    let p3 = crate::testing::display_colour::display_p3(&folder.0);
    let size = egui::vec2(1920.0, 1080.0);
    let mut harness = bench_in(OperatingSystem::Nix, &Settings::default(), size, 2.0);
    for tool in apertrust_tools::TOOLS {
        let id = tool.definition().tool.id;
        harness.state_mut().shell.set_section_open(id, true);
    }
    harness.state_mut().shell.display_profile = p3.to_string_lossy().into_owned();
    let lut = converting(&mut harness);
    let shapes = harness.output().shapes.clone();
    let vertices: usize = (harness.ctx)
        .tessellate(shapes.clone(), 2.0)
        .iter()
        .map(|clipped| match &clipped.primitive {
            egui::epaint::Primitive::Mesh(mesh) => mesh.vertices.len(),
            egui::epaint::Primitive::Callback(_) | egui::epaint::Primitive::Clear(_) => 0,
        })
        .sum();
    let mut times = Vec::new();
    for _ in 0..50 {
        let mut output = egui::FullOutput {
            shapes: shapes.clone(),
            ..Default::default()
        };
        let began = std::time::Instant::now();
        lut.output(&mut output);
        times.push(began.elapsed().as_secs_f64() * 1e3);
    }
    times.sort_by(f64::total_cmp);
    println!(
        "hook at 4K: {} shapes, {vertices} vertices; median {:.2} ms, p95 {:.2} ms, worst {:.2} ms",
        shapes.len(),
        times[times.len() / 2],
        times[times.len() * 95 / 100],
        times[times.len() - 1],
    );
    let image = egui::ColorImage::filled([1024, 1024], egui::Color32::from_rgb(200, 120, 40));
    let mut times = Vec::new();
    for _ in 0..10 {
        let mut output = egui::FullOutput::default();
        let delta = egui::epaint::ImageDelta::full(image.clone(), egui::TextureOptions::LINEAR);
        (output.textures_delta.set).insert(egui::TextureId::Managed(1), [delta].into());
        let began = std::time::Instant::now();
        lut.output(&mut output);
        times.push(began.elapsed().as_secs_f64() * 1e3);
    }
    times.sort_by(f64::total_cmp);
    println!(
        "hook for a 1024 × 1024 thumbnail's upload: median {:.2} ms, worst {:.2} ms",
        times[times.len() / 2],
        times[times.len() - 1],
    );
}
