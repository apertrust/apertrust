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

use eframe::egui::Modifiers;

use super::*;
use crate::actions;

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

/// A window centred on a second screen right of a first 3024 pixels wide, at two pixels
/// a point; on a screen smaller than it, its corner at the screen's.
#[test]
fn a_window_is_centred_on_its_own_screen() {
    let screen = egui::Rect::from_min_size(egui::pos2(3024.0, 0.0), egui::vec2(3840.0, 2160.0));
    let at = centred_on(screen, egui::vec2(1280.0, 828.0), 2.0);
    assert_eq!(at, egui::pos2(3024.0 + 640.0, 252.0));
    let small = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1366.0, 768.0));
    let at = centred_on(small, egui::vec2(1280.0, 828.0), 1.0);
    assert_eq!(at, egui::pos2(43.0, 0.0));
}

/// The start window and the Guide's layout take the window out of full screen first, then
/// out of its maximised state, each once the system reports the last, and only then size
/// it.
#[test]
fn a_window_leaves_full_screen_then_its_maximised_state_before_it_takes_a_size() {
    let full_screen = Some(egui::ViewportCommand::Fullscreen(false));
    assert_eq!(leaving(true, true), full_screen);
    assert_eq!(leaving(true, false), full_screen);
    let maximised = Some(egui::ViewportCommand::Maximized(false));
    assert_eq!(leaving(false, true), maximised);
    assert_eq!(leaving(false, false), None);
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

/// Only an NVIDIA adapter's window on Wayland leaves FIFO; X11, AMD's, Intel's and
/// every other platform's keep egui-wgpu's own (#774).
#[test]
fn only_nvidia_on_wayland_leaves_fifo() {
    use egui_wgpu::wgpu::PresentMode;
    assert_eq!(present_mode(true, NVIDIA), Some(PresentMode::AutoNoVsync));
    assert_eq!(present_mode(false, NVIDIA), None);
    assert_eq!(present_mode(true, 0x1002), None);
    assert_eq!(present_mode(true, 0x8086), None);
}

#[test]
fn the_bands_inside_the_window_s_edges_resize_it() {
    use egui::ResizeDirection as Way;
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
    let at = |x, y| resize_direction(window, egui::pos2(x, y), RESIZE_BAND);
    assert_eq!(at(0.0, 0.0), Some(Way::NorthWest));
    assert_eq!(at(799.0, 5.0), Some(Way::NorthEast));
    assert_eq!(at(3.0, 599.0), Some(Way::SouthWest));
    assert_eq!(at(796.0, 596.0), Some(Way::SouthEast));
    assert_eq!(at(400.0, 5.9), Some(Way::North));
    assert_eq!(at(400.0, 595.0), Some(Way::South));
    assert_eq!(at(0.0, 300.0), Some(Way::West));
    assert_eq!(at(794.5, 300.0), Some(Way::East));
    // Nothing beyond the band's width, nor outside the window.
    assert_eq!(at(400.0, 6.0), None);
    assert_eq!(at(6.0, 300.0), None);
    assert_eq!(at(793.0, 300.0), None);
    assert_eq!(at(-1.0, 300.0), None);

    // A press in a band is taken from egui's input; any other event is left.
    let ctx = egui::Context::default();
    let press = |x, y| egui::Event::PointerButton {
        pos: egui::pos2(x, y),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    };
    let input = |maximized| {
        let mut input = egui::RawInput {
            screen_rect: Some(window),
            events: vec![
                egui::Event::PointerMoved(egui::pos2(2.0, 2.0)),
                press(2.0, 2.0),
            ],
            ..Default::default()
        };
        input
            .viewports
            .entry(input.viewport_id)
            .or_default()
            .maximized = Some(maximized);
        input
    };
    let mut normal = input(false);
    assert_eq!(
        resize_press(&ctx, &mut normal, RESIZE_BAND),
        Some(Way::NorthWest)
    );
    assert_eq!(normal.events.len(), 1);
    // Away from the bands, the press stays egui's.
    let mut inside = input(false);
    inside.events = vec![press(100.0, 100.0)];
    assert_eq!(resize_press(&ctx, &mut inside, RESIZE_BAND), None);
    assert_eq!(inside.events.len(), 1);
    // A maximised window is not resized from its edges.
    let mut maximised = input(true);
    assert_eq!(resize_press(&ctx, &mut maximised, RESIZE_BAND), None);
    assert_eq!(maximised.events.len(), 2);
}

#[test]
fn the_photo_area_s_size_waits_until_the_window_has_kept_its_size_a_while() {
    let start = Instant::now();
    let at = |ms: u64| start + std::time::Duration::from_millis(ms);
    let mut bounds = Bounds::default();
    // The first size goes at once, whatever the window does.
    assert_eq!(bounds.update((800, 600), true, at(0)), Some((800, 600)));
    // While the window resizes, sizes wait, and a still frame between two steps does
    // not let them through.
    assert_eq!(bounds.update((820, 610), true, at(16)), None);
    assert_eq!(bounds.update((820, 610), false, at(40)), None);
    assert_eq!(bounds.update((840, 620), true, at(60)), None);
    assert_eq!(
        bounds.wait(at(100)),
        Some(RESIZE_SETTLED - std::time::Duration::from_millis(40))
    );
    // Once the window has kept its size long enough, the last goes.
    let settled = at(60) + RESIZE_SETTLED;
    assert_eq!(bounds.update((840, 620), false, settled), Some((840, 620)));
    assert_eq!(bounds.wait(settled), None);
    // A change with the window still, as the proof margin's, goes at once.
    let later = settled + RESIZE_SETTLED;
    assert_eq!(bounds.update((780, 560), false, later), Some((780, 560)));
    assert_eq!(bounds.update((780, 560), false, later), None);
}

#[test]
fn the_buttons_room_follows_where_they_are_and_keeps_the_title_bar_when_unknown() {
    // In the window system's points, at an interface scale of 1.5.
    let placed = Some(WindowButtons::Placed(90.0));
    assert_eq!(button_room(placed, 1.5, false, true), Some(60.0));
    let unplaced = Some(WindowButtons::Unplaced(75.0));
    assert_eq!(button_room(unplaced, 1.5, false, true), Some(50.0));
    assert_eq!(
        button_room(Some(WindowButtons::None), 1.0, false, true),
        None
    );
    // The window out of reach: AppKit's own room, unless in full screen or where the
    // system draws the title bar.
    assert_eq!(button_room(None, 1.0, false, true), Some(BUTTONS_ROOM));
    assert_eq!(button_room(None, 1.0, true, true), None);
    assert_eq!(button_room(None, 1.0, false, false), None);
}

#[test]
fn under_a_modal_dialog_the_main_window_takes_no_input_and_asks_for_no_frames() {
    let click = |pressed| egui::Event::PointerButton {
        pos: egui::pos2(10.0, 10.0),
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let mut input = egui::RawInput {
        events: vec![
            egui::Event::WindowFocused(false),
            click(true),
            click(false),
            egui::Event::Text("a".to_owned()),
            // A touchpad's pinch on Wayland, added before the filter (`App::pinch_input`).
            egui::Event::Zoom(1.25),
            // Shift released under the dialog: kept, so it is not down once it closes.
            egui::Event::ModifiersChanged(Modifiers::NONE),
        ],
        ..Default::default()
    };
    under_modal(&mut input);
    assert_eq!(
        input.events,
        vec![
            egui::Event::WindowFocused(false),
            egui::Event::ModifiersChanged(Modifiers::NONE),
            egui::Event::PointerGone
        ]
    );
    // A frame with nothing taken gets nothing, so it asks for no other.
    let mut quiet = egui::RawInput::default();
    under_modal(&mut quiet);
    assert!(quiet.events.is_empty());
}

#[test]
fn under_an_alert_a_press_on_the_main_window_raises_it_where_the_host_draws_it() {
    use OperatingSystem::{Mac, Nix, Windows};
    for os in [Mac, Windows, Nix] {
        assert!(raises_under_modal(true, false, os), "{os:?}");
        assert!(!raises_under_modal(false, false, os), "{os:?}");
    }
    // The Mac's `NSAlert` keeps the front itself; the drawn alert is raised, on Windows
    // and Linux.
    assert!(!raises_under_modal(true, true, Mac));
    assert!(raises_under_modal(true, true, Windows));
    assert!(raises_under_modal(true, true, Nix));
}

#[test]
fn a_press_or_the_focus_on_the_main_window_reaches_for_it_under_a_modal_dialog() {
    let input = |events| egui::RawInput {
        events,
        ..Default::default()
    };
    let at = egui::pos2(10.0, 10.0);
    let button = |pressed| egui::Event::PointerButton {
        pos: at,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    assert!(reaches_under_modal(&input(vec![button(true)])));
    assert!(reaches_under_modal(&input(vec![
        egui::Event::WindowFocused(true)
    ])));
    assert!(!reaches_under_modal(&input(vec![
        egui::Event::PointerMoved(at),
        button(false),
        egui::Event::WindowFocused(false),
    ])));
}

#[test]
fn the_icon_decodes_as_a_square() {
    let icon = icon();
    assert!(icon.width >= 256 && icon.width == icon.height);
    assert_eq!(icon.rgba.len(), 4 * (icon.width * icon.height) as usize);
}

/// Another user data folder's name ends the window's title; the platform's, however
/// it is written, shows none (decision 89).
#[test]
fn another_user_data_folder_names_the_window() {
    let folder = crate::testing::settings::Folder::new("window-title");
    let (work, default) = (folder.0.join("work"), folder.0.join("default"));
    for made in [&work, &default] {
        std::fs::create_dir(made).expect("a folder");
    }
    let named = format!("{APP_NAME} — work");
    assert_eq!(window_title(Some(&work), Some(&default)), named);
    assert_eq!(window_title(Some(&work), None), named);
    let roundabout = work.join("..").join("default");
    assert_eq!(window_title(Some(&roundabout), Some(&default)), APP_NAME);
    assert_eq!(window_title(None, Some(&default)), APP_NAME);
}
