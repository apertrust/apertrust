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

/// The main window's least width is never under [`WINDOW_MIN`] and grows to what the
/// Toolbar never folds at the interface size, in logical pixels (decision 92): at the
/// largest size, Windows' and Linux's 438 points with the app's icon need 1314, the
/// Mac's 269, the traffic lights' room shrinking with the size, fit in 960.
#[test]
fn the_window_is_as_wide_as_what_the_toolbar_never_folds() {
    let largest = *actions::SCALES.end();
    assert_eq!(window_min(None, largest), WINDOW_MIN);
    assert_eq!(window_min(Some(438.0), 1.0), WINDOW_MIN);
    assert_eq!(window_min(Some(438.0), largest), [1314.0, 600.0]);
    assert_eq!(window_min(Some(269.0), largest), WINDOW_MIN);
    // Whole pixels, rounded up.
    assert_eq!(window_min(Some(433.0), 2.25), [975.0, 600.0]);
}

/// A window narrower than its new least width is widened to it, its height kept; one
/// as wide or wider is left as it is, never made smaller.
#[test]
fn a_window_under_its_least_width_is_widened() {
    let least = [1332.0, 600.0];
    assert_eq!(widened([1000.0, 700.0], least), Some([1332.0, 700.0]));
    assert_eq!(widened([1331.5, 800.0], least), Some([1332.0, 800.0]));
    assert_eq!(widened([1332.0, 700.0], least), None);
    assert_eq!(widened([1600.0, 500.0], least), None);
}

/// The width is checked once a least size is set, the first one too, as a start at a
/// large interface size needs (#544): not while the window still has the start window's
/// size or is maximised or full screen, but once it is restored, widened only where it
/// is narrower, and not again until the least size changes.
#[test]
fn the_width_is_checked_once_the_window_is_its_own() {
    let least = [1332.0, 600.0];
    let narrow = [1000.0, 700.0];
    let mut min = WindowMin::default();
    assert_eq!(min.check(narrow, false, false), None, "nothing set yet");
    assert!(min.set(least), "the first set");
    assert!(!min.set(least), "the same again");
    assert_eq!(
        min.check(narrow, true, false),
        None,
        "the start window's size"
    );
    assert_eq!(min.check(narrow, false, true), None, "maximised");
    assert_eq!(min.check(narrow, false, true), None, "still maximised");
    assert_eq!(min.check(narrow, false, false), Some([1332.0, 700.0]));
    assert_eq!(min.check(narrow, false, false), None, "checked once");
    // A rise while maximised, then a restore to a window wide enough.
    assert!(min.set([1400.0, 600.0]));
    assert_eq!(min.check([1500.0, 700.0], false, true), None);
    assert_eq!(min.check([1500.0, 700.0], false, false), None);
    assert_eq!(min.check(narrow, false, false), None, "checked already");
}

/// With no place kept, as on the first run, the main window is centred on its monitor,
/// never past its top or left edge.
#[test]
fn with_no_place_kept_the_main_window_is_centred_on_its_monitor() {
    let monitor = Monitor {
        rect: egui::Rect::from_min_size(egui::pos2(1920.0, 0.0), egui::vec2(3024.0, 1964.0)),
        scale_factor: 2.0,
        primary: false,
    };
    let at = centred(&monitor, [1400.0, 900.0]);
    assert_eq!(at.pixels, [1920.0 + 112.0, 82.0]);
    assert_eq!(at.scale_factor, 2.0);
    // Larger than the monitor: at its corner.
    let at = centred(&monitor, [2000.0, 1200.0]);
    assert_eq!(at.pixels, [1920.0, 0.0]);
    // Never smaller than the main window's least.
    let small = centred(&monitor, [400.0, 300.0]);
    let least = centred(&monitor, WINDOW_MIN);
    assert_eq!(small, least);
}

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

#[test]
fn a_window_opens_on_a_monitor_that_is_still_there() {
    let monitor = |x: f32, w: f32, h: f32, scale_factor: f32, primary: bool| Monitor {
        rect: egui::Rect::from_min_size(egui::pos2(x, 0.0), egui::vec2(w, h)),
        scale_factor,
        primary,
    };
    let laptop = monitor(0.0, 2880.0, 1800.0, 2.0, true);
    let screen = monitor(2880.0, 3840.0, 2160.0, 1.0, false);
    let at = |x: f32, y: f32, scale_factor: f32| settings::Position {
        pixels: [x, y],
        scale_factor,
    };
    let size = [1200.0, 700.0];
    // On macOS, in points; a window on a monitor since unplugged goes where the system puts it.
    let both = [laptop, screen];
    let on_mac = on_screen(&at(3000.0, 100.0, 1.0), size, &both, true);
    assert_eq!(on_mac, Some(Spot::Points(egui::pos2(3000.0, 100.0))));
    let laptop = monitor(0.0, 2880.0, 1800.0, 2.0, true);
    let alone = [laptop];
    assert_eq!(on_screen(&at(3000.0, 100.0, 1.0), size, &alone, true), None);
    // On Windows, in pixels, kept on its monitor or brought to the primary one.
    let on_windows = on_screen(&at(3000.0, 100.0, 1.0), size, &both, false);
    assert_eq!(on_windows, Some(Spot::Pixels(egui::pos2(3000.0, 100.0))));
    let gone = on_screen(&at(3000.0, 100.0, 1.0), size, &alone, false);
    // 1200 by 732 points at a scale factor of 2, inside 2880 by 1800 pixels.
    assert_eq!(gone, Some(Spot::Pixels(egui::pos2(480.0, 100.0))));
    assert_eq!(on_screen(&at(0.0, 0.0, 1.0), size, &[], false), None);
}

/// The Mac of 1470 by 956 points at 2, the report's.
fn mac_monitor() -> Monitor {
    Monitor {
        rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(2940.0, 1912.0)),
        scale_factor: 2.0,
        primary: true,
    }
}

/// A window kept as wide as the screen, zoomed on a Mac of 1470 by 956 points at 2,
/// opens at that size and place: given its size again once it exists, as one created
/// at about the screen's visible size came back 20 points smaller; at most the largest
/// monitor's, each way apart, as eframe caps it; and at the size it is made at
/// elsewhere.
#[test]
fn a_full_width_window_reopens_at_its_size_and_place() {
    let kept = settings::Window {
        size: Some([1470.0, 868.0]),
        position: Some(settings::Position {
            pixels: [0.0, 66.0],
            scale_factor: 2.0,
        }),
        maximized: false,
    };
    let position = kept.position.expect("a place");
    let size = inner_size(&kept, false);
    let monitors = [mac_monitor()];
    let spot = on_screen(&position, size, &monitors, true).expect("on the screen");
    assert_eq!(spot, Spot::Points(egui::pos2(0.0, 33.0)));
    let restored = size_on_screen(size, false, &monitors, true);
    assert_eq!(restored, Some([1470.0, 868.0]));
    // Larger than the screen, as when kept on a larger one.
    let larger = size_on_screen([1600.0, 1000.0], false, &monitors, true);
    assert_eq!(larger, Some([1470.0, 956.0]));
    // The main window never under its least; the start window at its own size.
    let small = size_on_screen([800.0, 500.0], false, &monitors, true);
    assert_eq!(small, Some(WINDOW_MIN));
    let start = start_placement(&kept, 1.0);
    let start_size = inner_size(&start, true);
    assert_eq!(start_size, [820.0, 520.0]);
    let start_restored = size_on_screen(start_size, true, &monitors, true);
    assert_eq!(start_restored, Some(start_size));
    // Elsewhere, and with no monitor known, the size it was made at stands.
    assert_eq!(size_on_screen(size, false, &monitors, false), None);
    assert_eq!(size_on_screen(size, false, &[], true), None);
}

/// On a first run the main window follows the start window at the default size, larger
/// than the Mac's 1470 by 956 points: `reshape` gives it at most the screen's, as eframe
/// gives a window it makes, so it never runs past the screen's edge to be kept so; the
/// size it asks for stands elsewhere.
#[test]
fn the_main_window_after_the_start_window_fits_the_screen() {
    let first = settings::Window {
        size: None,
        position: None,
        maximized: false,
    };
    let size = inner_size(&first, false);
    assert_eq!(size, settings::registry::WINDOW_SIZE.default());
    let monitors = [mac_monitor()];
    let fitted = size_on_screen(size, false, &monitors, true);
    assert_eq!(fitted, Some([1470.0, 956.0]));
    assert_eq!(size_on_screen(size, false, &monitors, false), None);
}

/// With a second monitor at a scale of 1 to the right of the Mac's: a corner on it is
/// found on its rectangle in points, and the size is capped at the largest width and
/// the largest height of the two, as eframe caps it. winit gives a Mac's monitor's corner
/// as its place in points times its own scale factor, so this one's, 1470 points to the
/// right, is at 1470 pixels.
#[test]
fn a_window_on_a_second_monitor_is_capped_at_the_largest_one() {
    let screen = Monitor {
        rect: egui::Rect::from_min_size(egui::pos2(1470.0, 0.0), egui::vec2(2560.0, 1440.0)),
        scale_factor: 1.0,
        primary: false,
    };
    let points = egui::Rect::from_min_max(egui::pos2(1470.0, 0.0), egui::pos2(4030.0, 1440.0));
    assert_eq!(screen.points(), points);
    let monitors = [mac_monitor(), screen];
    let corner = settings::Position {
        pixels: [3000.0, 100.0],
        scale_factor: 1.0,
    };
    let spot = on_screen(&corner, [1200.0, 700.0], &monitors, true);
    assert_eq!(spot, Some(Spot::Points(egui::pos2(3000.0, 100.0))));
    let capped = size_on_screen([3000.0, 2000.0], false, &monitors, true);
    assert_eq!(capped, Some([2560.0, 1440.0]));
    // A height the Mac's screen alone would cut, under the second's.
    let tall = size_on_screen([1000.0, 1200.0], false, &monitors, true);
    assert_eq!(tall, Some([1000.0, 1200.0]));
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
            keep(shell, &mut keeper, ui.ctx(), tracks);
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
