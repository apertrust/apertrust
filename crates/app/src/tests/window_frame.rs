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

//! The app's window frame: the Toolbar as title bar, caption buttons, bands, the icon and the
//! present mode.

use super::*;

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

/// Whether the last frame asked the window for `command`.
fn asked(harness: &Harness<'_, Bench>, command: &egui::ViewportCommand) -> bool {
    harness
        .output()
        .viewport_output
        .values()
        .any(|v| v.commands.contains(command))
}

#[test]
fn where_the_toolbar_is_the_title_bar_its_empty_areas_move_and_zoom_the_window() {
    let mut harness = bench(OperatingSystem::Mac);
    harness.state_mut().title_bar = Some(90.0);
    harness.run();
    // The window's buttons keep the room they take.
    let import = harness
        .get_by_role_and_label(Role::Button, "Import…")
        .rect();
    assert!(import.left() >= 90.0, "{import:?}");
    let empty = empty_point(&harness);

    // A double-click does what the system's setting says, zooming after the frame.
    let double_click = [
        egui::Event::PointerMoved(empty),
        pointer(empty, true),
        pointer(empty, false),
        pointer(empty, true),
        pointer(empty, false),
    ];
    let zoom = egui::ViewportCommand::Maximized(true);
    let unzoom = egui::ViewportCommand::Maximized(false);
    let minimise = egui::ViewportCommand::Minimized(true);
    frame(&mut harness, double_click.clone());
    assert!(asked(&harness, &zoom));
    // Where the platform zooms the window itself, egui is not asked to.
    harness.state_mut().system.native = true;
    harness.run_steps(30);
    frame(&mut harness, double_click.clone());
    assert_eq!(harness.state().system.zooms, 2);
    assert!(!asked(&harness, &zoom) && !asked(&harness, &unzoom));
    harness.state_mut().system.native = false;
    harness.state_mut().system.double_click = DoubleClick::Minimise;
    harness.run_steps(30);
    frame(&mut harness, double_click.clone());
    assert!(asked(&harness, &minimise));
    harness.state_mut().system.double_click = DoubleClick::Nothing;
    harness.run_steps(30);
    frame(&mut harness, double_click);
    let window = |harness: &Harness<'_, Bench>| {
        [&zoom, &unzoom, &minimise]
            .iter()
            .any(|command| asked(harness, command))
    };
    assert!(!window(&harness));

    // A drag moves it once it has moved, never on the press.
    harness.run_steps(30);
    let start = egui::ViewportCommand::StartDrag;
    frame(
        &mut harness,
        [egui::Event::PointerMoved(empty), pointer(empty, true)],
    );
    assert!(!asked(&harness, &start));
    let moved = empty + egui::vec2(0.0, 12.0);
    frame(&mut harness, [egui::Event::PointerMoved(moved)]);
    assert!(asked(&harness, &start));
    frame(&mut harness, [pointer(moved, false)]);
    assert_eq!(harness.state().system.drags, 1);
    // Where the platform moves the window itself, egui's `StartDrag` is not sent too.
    harness.state_mut().system.native = true;
    harness.run_steps(30);
    frame(
        &mut harness,
        [egui::Event::PointerMoved(empty), pointer(empty, true)],
    );
    frame(&mut harness, [egui::Event::PointerMoved(moved)]);
    assert_eq!(harness.state().system.drags, 2);
    assert!(!asked(&harness, &start));
    frame(&mut harness, [pointer(moved, false)]);
    harness.state_mut().system.native = false;

    // Not from Undo, disabled until it is built: still a button, not an empty area.
    harness.state_mut().system.double_click = DoubleClick::Zoom;
    harness.run_steps(30);
    let undo = harness
        .get_by_role_and_label(Role::Button, "Undo")
        .rect()
        .center();
    frame(
        &mut harness,
        [egui::Event::PointerMoved(undo), pointer(undo, true)],
    );
    frame(
        &mut harness,
        [egui::Event::PointerMoved(undo + egui::vec2(0.0, 12.0))],
    );
    assert!(!asked(&harness, &start));
    frame(&mut harness, [pointer(undo, false)]);
    harness.run_steps(30);
    frame(
        &mut harness,
        [
            egui::Event::PointerMoved(undo),
            pointer(undo, true),
            pointer(undo, false),
            pointer(undo, true),
            pointer(undo, false),
        ],
    );
    assert!(!window(&harness));
}

#[test]
fn the_caption_buttons_ask_the_window() {
    let mut harness = bench(OperatingSystem::Nix);
    harness.state_mut().title_bar = Some(0.0);
    harness.state_mut().caption = Some(false);
    harness.run();
    let minimise = egui::ViewportCommand::Minimized(true);
    harness
        .get_by_role_and_label(Role::Button, "Minimise")
        .click();
    harness.step();
    assert!(asked(&harness, &minimise));
    harness.run_steps(30);
    harness
        .get_by_role_and_label(Role::Button, "Maximise")
        .click();
    harness.step();
    assert!(asked(&harness, &egui::ViewportCommand::Maximized(true)));
    // Closing quits, as the Quit action does.
    harness.run_steps(30);
    harness.get_by_role_and_label(Role::Button, "Close").click();
    harness.step();
    assert!(asked(&harness, &egui::ViewportCommand::Close));
    // A maximised window's middle button restores it.
    harness.state_mut().caption = Some(true);
    harness.run_steps(30);
    assert!(harness.query_by_label("Maximise").is_none());
    harness.get_by_role_and_label(Role::Button, "Restore");
}

/// The Toolbar on `os` as the app draws it with `settings`, its caption buttons in
/// `style`: Windows' or Linux's frame on whatever machine draws it.
fn framed(
    os: OperatingSystem,
    style: CaptionStyle,
    settings: &Settings,
) -> Harness<'static, Bench> {
    let mut harness = bench_with(os, settings);
    let bench = harness.state_mut();
    bench.shell.caption_buttons = true;
    bench.shell.caption_style = style;
    bench.title_bar = bench.shell.title_bar(false);
    bench.caption = bench.shell.caption(bench.title_bar, false);
    harness.run();
    harness
}

/// Use the system's title bar on Windows and Linux (decision 39): the Toolbar is no
/// longer the title bar, with no caption buttons in either style and no move or
/// double-click from its empty areas, the menu button still first; off, it is the
/// title bar with its caption buttons.
#[test]
fn with_the_system_s_title_bar_the_toolbar_draws_no_caption_buttons() {
    let on = Settings {
        system_title_bar: true,
        ..Settings::default()
    };
    let caption = ["Minimise", "Maximise", "Close"];
    for os in [OperatingSystem::Windows, OperatingSystem::Nix] {
        for style in [CaptionStyle::Windows, CaptionStyle::Linux] {
            let mut harness = framed(os, style, &on);
            assert_eq!(harness.state().title_bar, None, "{os:?}, {style:?}");
            for name in caption {
                assert!(harness.query_by_label(name).is_none(), "{os:?}: {name}");
            }
            let bar = harness.get_by_role(Role::Toolbar).rect();
            let first = (harness.get_all_by_role(Role::Button))
                .filter(|b| bar.contains(b.rect().center()))
                .min_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
                .and_then(|b| b.accesskit_node().label().map(|l| l.to_string()));
            assert_eq!(first.as_deref(), Some("Menu"), "{os:?}, {style:?}");
            // A drag or a double-click on an empty area asks nothing of the window.
            let empty = empty_point(&harness);
            let moved = empty + egui::vec2(0.0, 12.0);
            frame(
                &mut harness,
                [egui::Event::PointerMoved(empty), pointer(empty, true)],
            );
            frame(&mut harness, [egui::Event::PointerMoved(moved)]);
            assert!(!asked(&harness, &egui::ViewportCommand::StartDrag));
            frame(&mut harness, [pointer(moved, false)]);
            harness.run_steps(30);
            frame(
                &mut harness,
                [
                    egui::Event::PointerMoved(empty),
                    pointer(empty, true),
                    pointer(empty, false),
                    pointer(empty, true),
                    pointer(empty, false),
                ],
            );
            assert!(!asked(&harness, &egui::ViewportCommand::Maximized(true)));
            assert_eq!(harness.state().system.drags, 0);
            // Off, the caption buttons are back at the Toolbar's end.
            let harness = framed(os, style, &Settings::default());
            for name in caption {
                harness.get_by_role_and_label(Role::Button, name);
            }
        }
    }
}

/// With the system's title bar the system's frame resizes the window: no band inside
/// its edges takes a press, which stays egui's; off, the bands take it.
#[test]
fn with_the_system_s_title_bar_no_resize_band_takes_a_press() {
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
    let ctx = egui::Context::default();
    let corner = egui::pos2(2.0, 2.0);
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
    shell.caption_buttons = true;
    let press = |shell: &Shell| {
        let mut input = egui::RawInput {
            screen_rect: Some(window),
            events: vec![egui::Event::PointerMoved(corner), pointer(corner, true)],
            ..Default::default()
        };
        let way = (shell.resize_band()).and_then(|band| resize_press(&ctx, &mut input, band));
        (way, input.events.len())
    };
    assert_eq!(press(&shell), (Some(egui::ResizeDirection::NorthWest), 1));
    shell.system_title_bar = true;
    assert_eq!(shell.resize_band(), None);
    assert_eq!(press(&shell), (None, 2));
    // Nor where the platform keeps a frame of its own, as the Mac does.
    shell.caption_buttons = false;
    shell.system_title_bar = false;
    assert_eq!(press(&shell), (None, 2));
}

/// The window has the dialogs' shadow and hairline where the app draws its frame, but
/// not maximised or in full screen, nor with the system's title bar, whose frame brings
/// its own, nor where the platform keeps a frame of its own; and it is their look, at the
/// interface's zoom.
#[test]
fn the_window_is_shadowed_only_with_the_app_s_frame_unmaximised() {
    let mut shell = Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix);
    shell.caption_buttons = true;
    let viewport = |maximized, fullscreen| egui::ViewportInfo {
        maximized: Some(maximized),
        fullscreen: Some(fullscreen),
        ..Default::default()
    };
    assert!(shell.shadowed(&viewport(false, false)));
    assert!(shell.shadowed(&egui::ViewportInfo::default()));
    assert!(!shell.shadowed(&viewport(true, false)));
    assert!(!shell.shadowed(&viewport(false, true)));
    shell.system_title_bar = true;
    assert!(!shell.shadowed(&viewport(false, false)));
    shell.caption_buttons = false;
    shell.system_title_bar = false;
    assert!(!shell.shadowed(&viewport(false, false)));

    let t = Theme::default();
    let shadow = dialog_host::card_shadow(&t);
    let look = window_shadow(&t, 1.5);
    assert_eq!(look.margin, dialog_host::MARGIN * 1.5);
    assert_eq!(look.offset, [0.0, 3.0]);
    assert_eq!((look.blur, look.spread), (18.0, 1.5));
    assert_eq!(look.color, shadow.color.to_array());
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
    // The Mac's `NSAlert` keeps the front itself; Linux's drawn alert is raised.
    assert!(!raises_under_modal(true, true, Mac));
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
