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

//! The app's window frame as the shell draws it: the Toolbar as title bar, caption buttons,
//! bands and the shadow.

use super::*;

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
    harness.run();
    // The window's buttons keep the room they take: here, where the window cannot be
    // reached, the room AppKit's own title bar gives them.
    let import = harness
        .get_by_role_and_label(Role::Button, "Import…")
        .rect();
    assert!(import.left() >= 78.0, "{import:?}");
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
    harness.state().stand.window().native = true;
    harness.run_steps(30);
    frame(&mut harness, double_click.clone());
    assert_eq!(harness.state().stand.window().zooms, 2);
    assert!(!asked(&harness, &zoom) && !asked(&harness, &unzoom));
    harness.state().stand.window().native = false;
    harness.state().stand.window().double_click = DoubleClick::Minimise;
    harness.run_steps(30);
    frame(&mut harness, double_click.clone());
    assert!(asked(&harness, &minimise));
    harness.state().stand.window().double_click = DoubleClick::Nothing;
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
    assert_eq!(harness.state().stand.window().drags, 1);
    // Where the platform moves the window itself, egui's `StartDrag` is not sent too.
    harness.state().stand.window().native = true;
    harness.run_steps(30);
    frame(
        &mut harness,
        [egui::Event::PointerMoved(empty), pointer(empty, true)],
    );
    frame(&mut harness, [egui::Event::PointerMoved(moved)]);
    assert_eq!(harness.state().stand.window().drags, 2);
    assert!(!asked(&harness, &start));
    frame(&mut harness, [pointer(moved, false)]);
    harness.state().stand.window().native = false;

    // Not from Undo, disabled until it is built: still a button, not an empty area.
    harness.state().stand.window().double_click = DoubleClick::Zoom;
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
    harness.state_mut().shell.caption_buttons = true;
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
    let root = harness.input_mut().viewports.entry(egui::ViewportId::ROOT);
    root.or_default().maximized = Some(true);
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
            let title_bar = harness.state().shell.title_bar(false);
            assert_eq!(title_bar, None, "{os:?}, {style:?}");
            for name in caption {
                assert!(harness.query_by_label(name).is_none(), "{os:?}: {name}");
            }
            let bar = toolbar(&harness);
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
            assert_eq!(harness.state().stand.window().drags, 0);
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
