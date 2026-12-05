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

//! The main window's size and place on its monitors.

use super::*;

/// A frame's input for a window at (x, 30) sized `w` by 700 logical pixels on a display
/// of scale factor 2, in egui's points at the interface's `scale`.
fn window_frame(maximized: bool, fullscreen: bool, x: f32, w: f32, scale: f32) -> egui::RawInput {
    let points = |x: f32, y: f32| egui::vec2(x, y) / scale;
    let mut input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            points(w, 700.0),
        )),
        ..Default::default()
    };
    let viewport = input.viewports.entry(egui::ViewportId::ROOT).or_default();
    viewport.native_pixels_per_point = Some(2.0);
    viewport.maximized = Some(maximized);
    viewport.fullscreen = Some(fullscreen);
    viewport.outer_rect = Some(egui::Rect::from_min_size(
        points(x, 30.0).to_pos2(),
        points(w, 730.0),
    ));
    input
}

#[test]
fn a_maximised_or_full_screen_window_keeps_its_last_normal_placement() {
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Mac);
    let ctx = egui::Context::default();
    let run = |shell: &mut Shell, input| run_frame(&ctx, input, |ui| shell.track_window(ui.ctx()));
    run(&mut shell, window_frame(false, false, 40.0, 1200.0, 1.0));
    // The position in physical pixels, with the scale factor that gives points.
    let normal = settings::Window {
        size: Some([1200.0, 700.0]),
        position: Some(settings::Position {
            pixels: [80.0, 60.0],
            scale_factor: 2.0,
        }),
        maximized: false,
    };
    assert_eq!(shell.window, normal);
    run(&mut shell, window_frame(true, false, 0.0, 1440.0, 1.0));
    if MAXIMISES {
        let maximised = settings::Window {
            maximized: true,
            ..normal
        };
        assert_eq!(shell.window, maximised);
    } else {
        // macOS's zoom is not followed: the window just has another size and place.
        assert!(!shell.window.maximized);
        assert_eq!(shell.window.size, Some([1440.0, 700.0]));
    }
    let before = shell.window;
    run(&mut shell, window_frame(false, true, 0.0, 1600.0, 1.0));
    assert_eq!(shell.window, before);
    // At a scale of 1.5 the window has the same logical size and place, in fewer points.
    ctx.options_mut(|o| o.zoom_factor = 1.5);
    run(&mut shell, window_frame(false, false, 40.0, 1200.0, 1.5));
    assert_eq!(shell.window, normal);
}

#[test]
fn the_first_frame_after_a_scale_is_restored_is_at_that_scale() {
    let settings = Settings {
        scale: 1.5,
        ..Settings::default()
    };
    let shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Windows);
    let ctx = egui::Context::default();
    prepare(&ctx, &shell, settings.scale);
    // A zoom set with `set_zoom_factor` would apply from the second frame, the first
    // given egui's default screen of 10000 points scaled instead of the window's.
    let mut first = None;
    run_frame(&ctx, window_frame(false, false, 40.0, 1200.0, 1.5), |ui| {
        let screen = ui.ctx().input(|i| i.content_rect().size());
        first = Some((ui.ctx().zoom_factor(), screen));
    });
    assert_eq!(first, Some((1.5, egui::vec2(1200.0, 700.0) / 1.5)));
    // So the first frame's settings are those read, and nothing is written.
    assert_eq!(shell.to_settings(&ctx).scale, settings.scale);
}

/// The start window's size and place never reach the main window's kept placement: not
/// while it shows, nor while the main window, given its own back, still has the start
/// window's size; the main window's own size is kept once it has it.
#[test]
fn the_start_window_leaves_the_main_window_s_placement_as_kept() {
    let folder = crate::testing::settings::Folder::new("start-placement");
    let (mut keeper, settings) = Keeper::open(folder.storage());
    let kept = settings::Window {
        size: Some([1470.0, 868.0]),
        position: Some(settings::Position {
            pixels: [0.0, 66.0],
            scale_factor: 2.0,
        }),
        maximized: false,
    };
    let settings = Settings {
        window: kept,
        ..settings
    };
    let mut shell = Shell::new(&settings, Locale::EnGb, OperatingSystem::Mac);
    let mut start = start::Window::new(true, 1.0);
    let ctx = egui::Context::default();
    // A frame of the window at `size` points, its corner at `at`, at a scale factor of 2.
    let frame = |size: egui::Vec2, at: egui::Pos2| {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let viewport = input.viewports.entry(egui::ViewportId::ROOT).or_default();
        viewport.native_pixels_per_point = Some(2.0);
        viewport.maximized = Some(false);
        viewport.fullscreen = Some(false);
        viewport.outer_rect = Some(egui::Rect::from_min_size(at, size));
        input
    };
    let mut run = |shell: &mut Shell, start: &mut start::Window, input| {
        run_frame(&ctx, input, |ui| {
            let size = ui.ctx().input(|i| i.viewport_rect().size()) * ui.ctx().zoom_factor();
            let tracks = start.keeps_placement(size);
            keep(shell, &mut keeper, ui.ctx(), tracks, None);
        });
    };
    let centred = egui::pos2(325.0, 207.0);
    run(&mut shell, &mut start, frame(start::SIZE, centred));
    assert_eq!(shell.window, kept);
    // Something opens: the main window, still at the start window's size for a frame.
    start.shown = false;
    start.settling = Some(start::SIZE);
    run(&mut shell, &mut start, frame(start::SIZE, centred));
    assert_eq!(shell.window, kept);
    // Then at its own, which it keeps from then on.
    let own = egui::vec2(1470.0, 868.0);
    run(&mut shell, &mut start, frame(own, egui::pos2(0.0, 33.0)));
    assert_eq!(shell.window, kept);
    let narrower = egui::vec2(1200.0, 868.0);
    run(
        &mut shell,
        &mut start,
        frame(narrower, egui::pos2(0.0, 33.0)),
    );
    assert_eq!(shell.window.size, Some([1200.0, 868.0]));
}
