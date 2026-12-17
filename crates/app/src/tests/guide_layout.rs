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

//! The Apertrust Guide's screenshot layout (`guide_layout`): its hidden key, the window
//! it sizes and the panels it sets.

use apertrust_ui::components::ThumbnailSize;

use super::*;
use crate::guide_layout::{SIZE, TRIES};
use crate::settings::BrowserSettings;

/// The window's size the layout asks for, in points at the bench's scale of 1.
const GUIDE_SIZE: egui::ViewportCommand =
    egui::ViewportCommand::InnerSize(egui::vec2(1280.0, 800.0));

/// The window's inner size before the key, in points.
const BEFORE: egui::Vec2 = egui::vec2(1200.0, 600.0);

/// Presses the layout's key as `os` reads it: Ctrl+Alt+Shift+L, Cmd+Option+Shift+L on the
/// Mac.
fn press_guide_key(harness: &mut Harness<'_, Bench>, os: OperatingSystem) {
    let command = if os == OperatingSystem::Mac {
        Modifiers::MAC_CMD
    } else {
        Modifiers::CTRL
    };
    let modifiers = command | Modifiers::COMMAND | Modifiers::ALT | Modifiers::SHIFT;
    press_in_frame(harness, modifiers, Key::L);
}

/// The window, as the system reports it to the next frame: its outer and inner rectangles,
/// `inner` large with a title bar 37 points tall above, and whether it is full screen or
/// maximised.
fn window_is(harness: &mut Harness<'_, Bench>, inner: egui::Vec2, full_screen: bool, max: bool) {
    let root = harness.input_mut().viewports.entry(egui::ViewportId::ROOT);
    let viewport = root.or_default();
    let at = egui::pos2(100.0, 100.0);
    let title_bar = egui::vec2(0.0, 37.0);
    viewport.outer_rect = Some(egui::Rect::from_min_size(at, inner + title_bar));
    viewport.inner_rect = Some(egui::Rect::from_min_size(at + title_bar, inner));
    viewport.fullscreen = Some(full_screen);
    viewport.maximized = Some(max);
}

/// Whether the last frame asked the window for a place.
fn placed(harness: &Harness<'_, Bench>) -> bool {
    harness.output().viewport_output.values().any(|viewport| {
        (viewport.commands.iter()).any(|c| matches!(c, egui::ViewportCommand::OuterPosition(_)))
    })
}

/// The key sets the window's inner size to 1280 × 800 points and, once the window reports
/// it, centres it, its title bar included, on the screen it is on: here a second screen,
/// right of the first.
#[test]
fn the_guide_key_sizes_the_window_to_1280_by_800_centred_on_its_screen() {
    for os in [OperatingSystem::Mac, OperatingSystem::Nix] {
        let mut harness = bench(os);
        harness.state().stand.window().screen = Some(egui::Rect::from_min_size(
            egui::pos2(1920.0, 0.0),
            egui::vec2(2560.0, 1440.0),
        ));
        window_is(&mut harness, BEFORE, false, false);
        harness.run();
        press_guide_key(&mut harness, os);
        harness.step();
        assert!(commanded(&harness, &GUIDE_SIZE), "{os:?}");
        assert!(!placed(&harness), "{os:?}");
        window_is(&mut harness, SIZE, false, false);
        harness.step();
        assert!(!commanded(&harness, &GUIDE_SIZE), "{os:?}");
        // 1280 × 837 points with the title bar, in the middle of the second screen.
        let centred = egui::ViewportCommand::OuterPosition(egui::pos2(2560.0, 301.5));
        assert!(commanded(&harness, &centred), "{os:?}");
        // Once: the next frame asks nothing of the window.
        harness.step();
        assert!(!commanded(&harness, &GUIDE_SIZE), "{os:?}");
        assert!(!placed(&harness), "{os:?}");
    }
}

/// From full screen the window leaves it first, then, where egui follows it, its maximised
/// state, each once the system reports the last, and only then takes the Guide's size.
#[test]
fn the_guide_key_leaves_full_screen_then_the_maximised_state_first() {
    let mut harness = bench(OperatingSystem::Nix);
    window_is(&mut harness, BEFORE, true, true);
    harness.run();
    press_guide_key(&mut harness, OperatingSystem::Nix);
    harness.step();
    assert!(commanded(
        &harness,
        &egui::ViewportCommand::Fullscreen(false)
    ));
    assert!(!commanded(&harness, &GUIDE_SIZE));
    window_is(&mut harness, BEFORE, false, true);
    harness.step();
    if MAXIMISES {
        assert!(commanded(
            &harness,
            &egui::ViewportCommand::Maximized(false)
        ));
        assert!(!commanded(&harness, &GUIDE_SIZE));
        window_is(&mut harness, BEFORE, false, false);
        harness.step();
    }
    assert!(commanded(&harness, &GUIDE_SIZE));
}

/// Out of full screen, the window still reports its size from before, as while macOS's
/// exit runs on after the window says it has left and puts that size back: the size is
/// asked again each frame until the window reports it, and only then is it centred.
#[test]
fn the_guide_size_is_asked_again_until_the_window_reports_it() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.state().stand.window().screen = Some(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(2560.0, 1440.0),
    ));
    window_is(&mut harness, BEFORE, true, false);
    harness.run();
    press_guide_key(&mut harness, OperatingSystem::Mac);
    harness.step();
    assert!(commanded(
        &harness,
        &egui::ViewportCommand::Fullscreen(false)
    ));
    window_is(&mut harness, BEFORE, false, false);
    for _ in 0..3 {
        harness.step();
        assert!(commanded(&harness, &GUIDE_SIZE));
        assert!(!placed(&harness));
    }
    window_is(&mut harness, SIZE, false, false);
    harness.step();
    assert!(!commanded(&harness, &GUIDE_SIZE));
    assert!(placed(&harness));
    assert_eq!(harness.state().shell.guide_layout, None);
}

/// A window that never takes the size is asked [`TRIES`] times, then left as it is,
/// neither asked again nor centred.
#[test]
fn the_guide_size_is_asked_at_most_tries_times() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state().stand.window().screen = Some(egui::Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(2560.0, 1440.0),
    ));
    window_is(&mut harness, BEFORE, false, false);
    harness.run();
    press_guide_key(&mut harness, OperatingSystem::Nix);
    for _ in 0..TRIES {
        harness.step();
        assert!(commanded(&harness, &GUIDE_SIZE));
    }
    harness.step();
    assert!(!commanded(&harness, &GUIDE_SIZE));
    assert!(!placed(&harness));
    assert_eq!(harness.state().shell.guide_layout, None);
}

/// The key gives the Tools panel the theme's width and the Browser its place, size and
/// thumbnails as they start, settings following as they do the person's own changes, and
/// sets the photo to Fit.
#[test]
fn the_guide_key_gives_the_panels_their_start_sizes_and_the_photo_fit() {
    let start = BrowserSettings::default();
    assert_ne!(start.thumbnails, ThumbnailSize::ExtraLarge);
    let settings = Settings {
        panel_width: Some(400.0),
        browser: BrowserSettings {
            position: BrowserPosition::Right,
            rows: start.rows + 2,
            columns: start.columns + 1,
            thumbnails: ThumbnailSize::ExtraLarge,
            labels: !start.labels,
            ..start
        },
        ..Settings::default()
    };
    let mut harness = bench_with(OperatingSystem::Nix, &settings);
    harness.state_mut().shell.zoom.zoomed = any_zoom();
    harness.run();
    press_guide_key(&mut harness, OperatingSystem::Nix);
    harness.run();
    let shell = &harness.state().shell;
    assert_eq!(shell.panel_width, None);
    assert_eq!(shell.browser, start);
    assert_eq!(shell.zoom.zoomed, zoom::Zoomed::FIT);
    let kept = shell.to_settings(&egui::Context::default());
    // Where the Browser is stays the app-wide setting, never kept from this layout.
    let app_wide = BrowserSettings {
        position: settings.browser.position,
        ..start
    };
    assert_eq!((kept.panel_width, kept.browser), (None, app_wide));
}

/// Hidden: Find Tool… never finds it by its name.
#[test]
fn find_tool_never_finds_the_guide_layout() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    harness.run();
    let field = harness.get_by_role_and_label(Role::SearchInput, "Find a tool");
    field.type_text("Guide screenshot layout");
    harness.run();
    harness.get_by_label("No tool matches “Guide screenshot layout”.");
}
