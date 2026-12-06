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
//! bands, Windows' hit map and the shadow.

use super::*;
use crate::window::RESIZE_BAND;
use apertrust_display::{CaptionEvent, HitMap, PixelRect};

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

/// The bench on Windows, the Toolbar the title bar with its caption buttons, at `scale`
/// pixels a point, the system asking the app's hit map.
fn hit_tested(scale: f32) -> Harness<'static, Bench> {
    let size = egui::vec2(1200.0, 600.0);
    let mut harness = bench_in(OperatingSystem::Windows, &Settings::default(), size, scale);
    harness.state_mut().shell.caption_buttons = true;
    harness.state_mut().shell.caption_style = CaptionStyle::Windows;
    harness.state().stand.set_hit_testing(true);
    harness.run();
    harness
}

/// The system sends `events` to the maximise button or the caption, then one frame runs
/// with its input through the app's own `raw_input_hook`, as eframe runs it before each
/// frame, which kittest does not.
fn caption_frame(harness: &mut Harness<'_, Bench>, events: impl IntoIterator<Item = CaptionEvent>) {
    harness.state().stand.caption(events);
    let ctx = harness.ctx.clone();
    let mut input = std::mem::take(harness.input_mut());
    eframe::App::raw_input_hook(&mut harness.state_mut().app, &ctx, &mut input);
    *harness.input_mut() = input;
    harness.step();
}

#[test]
fn the_maximise_button_s_non_client_events_click_it() {
    let mut harness = hit_tested(1.0);
    let maximise = harness
        .get_by_role_and_label(Role::Button, "Maximise")
        .rect();
    assert_eq!(harness.state().caption.at, Some(maximise.center()));
    let zoom = egui::ViewportCommand::Maximized(true);
    // The pointer comes onto it, so it draws its hover, then presses and lets go: one click.
    caption_frame(&mut harness, [CaptionEvent::Hover(true)]);
    let at = harness.ctx.input(|i| i.pointer.latest_pos());
    assert_eq!(at, Some(maximise.center()));
    caption_frame(&mut harness, [CaptionEvent::Press]);
    assert!(!asked(&harness, &zoom));
    caption_frame(&mut harness, [CaptionEvent::Release]);
    assert!(asked(&harness, &zoom));
    harness.step();
    assert!(!asked(&harness, &zoom));
    // A press that leaves the button before its release clicks nothing.
    harness.run_steps(30);
    for events in [
        vec![CaptionEvent::Hover(true)],
        vec![CaptionEvent::Press],
        vec![CaptionEvent::Hover(false)],
        vec![CaptionEvent::Release],
    ] {
        caption_frame(&mut harness, events.clone());
        assert!(!asked(&harness, &zoom), "{events:?}");
    }
    assert_eq!(harness.ctx.input(|i| i.pointer.latest_pos()), None);
}

#[test]
fn the_hit_map_follows_the_scale() {
    let mut harness = hit_tested(1.5);
    harness.run();
    let map = harness.state().stand.hit_map().expect("published");
    // The bar rounded inwards, the controls outwards.
    let pixels = |rect: egui::Rect, inwards: bool| {
        let rect = rect * 1.5;
        let (min, max) = if inwards {
            (rect.min.ceil(), rect.max.floor())
        } else {
            (rect.min.floor(), rect.max.ceil())
        };
        PixelRect {
            left: min.x as i32,
            top: min.y as i32,
            right: max.x as i32,
            bottom: max.y as i32,
        }
    };
    assert_eq!(map.caption, Some(pixels(toolbar(&harness), true)));
    let maximise = harness.get_by_role_and_label(Role::Button, "Maximise");
    assert_eq!(map.maximise, Some(pixels(maximise.rect(), false)));
    // Undo, disabled, with egui's 5-point margin, at the same scale.
    let undo = harness.get_by_role_and_label(Role::Button, "Undo").rect();
    assert!(
        map.holes.contains(&pixels(undo.expand(5.0), false)),
        "{undo:?}"
    );
    assert_eq!(map.band, Some(9));
    // Where the system answers for the edges, egui's bands give way.
    assert_eq!(harness.state().egui_resize_band(), None);
    harness.state().stand.set_hit_testing(false);
    assert_eq!(harness.state().egui_resize_band(), Some(RESIZE_BAND));
}

#[test]
fn no_hit_map_while_a_popup_or_a_modal_window_is_open_or_in_full_screen() {
    let mut harness = hit_tested(1.0);
    let published = |harness: &Harness<'_, Bench>| harness.state().stand.hit_map();
    assert!(published(&harness).is_some_and(|map| map.caption.is_some()));
    // The menu button's menu, hanging over the bar.
    harness.get_by_role_and_label(Role::Button, "Menu").click();
    harness.run();
    assert!(menu_open(&harness, "Menu"));
    assert_eq!(published(&harness), Some(HitMap::default()));
    harness.key_press(Key::Escape);
    harness.run();
    assert!(!menu_open(&harness, "Menu"));
    assert!(published(&harness).is_some_and(|map| map.caption.is_some()));
    // Settings, a modal window, which keeps the main window's input: no caption to move it.
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Comma);
    harness.run();
    assert!(harness.state().settings_open());
    assert_eq!(published(&harness), Some(HitMap::default()));
    harness.state().host.gone(None);
    harness.run();
    assert!(!harness.state().settings_open());
    assert!(published(&harness).is_some_and(|map| map.caption.is_some()));
    // About, drawn over the window by egui, and a file chooser asking: none either.
    let ctx = harness.ctx.clone();
    harness.state_mut().shell.about.open(&ctx);
    harness.run();
    assert_eq!(published(&harness), Some(HitMap::default()));
    harness.state_mut().shell.about = Default::default();
    harness.run();
    assert!(published(&harness).is_some_and(|map| map.caption.is_some()));
    harness.state().stand.person().asking = true;
    harness.run();
    assert_eq!(published(&harness), Some(HitMap::default()));
    harness.state().stand.person().asking = false;
    harness.run();
    assert!(published(&harness).is_some_and(|map| map.caption.is_some()));
    // Maximised, the title bar without the bands.
    let root = harness.input_mut().viewports.entry(egui::ViewportId::ROOT);
    root.or_default().maximized = Some(true);
    harness.run();
    let map = published(&harness).expect("published");
    assert!(map.caption.is_some() && map.maximise.is_some());
    assert_eq!(map.band, None);
    // In full screen, nothing.
    let root = harness.input_mut().viewports.entry(egui::ViewportId::ROOT);
    let root = root.or_default();
    (root.maximized, root.fullscreen) = (Some(false), Some(true));
    harness.run();
    assert_eq!(published(&harness), Some(HitMap::default()));
}

/// The pointer leaving the maximise button straight for Close within one frame: the app's
/// own move keeps it there, so Close shows its hover, never lost to the leave.
#[test]
fn the_pointer_handed_from_maximise_to_close_in_one_frame_stays_on_close() {
    let mut harness = hit_tested(1.0);
    let close = harness.get_by_role_and_label(Role::Button, "Close").rect();
    caption_frame(&mut harness, [CaptionEvent::Hover(true)]);
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(close.center()));
    caption_frame(&mut harness, [CaptionEvent::Hover(false)]);
    let at = harness.ctx.input(|i| i.pointer.latest_pos());
    assert_eq!(at, Some(close.center()));
    // Pressed on maximise and moved onto Close with the button held: the press is let go
    // of away from it, clicking nothing, and the pointer stays on Close.
    let zoom = egui::ViewportCommand::Maximized(true);
    harness.run_steps(30);
    caption_frame(&mut harness, [CaptionEvent::Hover(true)]);
    caption_frame(&mut harness, [CaptionEvent::Press]);
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(close.center()));
    caption_frame(&mut harness, [CaptionEvent::Hover(false)]);
    let at = harness.ctx.input(|i| i.pointer.latest_pos());
    assert_eq!(at, Some(close.center()));
    assert!(!asked(&harness, &zoom));
    // And back, from Close onto maximise within one frame: the pointer is on maximise.
    let maximise = harness.state().caption.at.expect("the maximise button");
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(close.center()));
    caption_frame(&mut harness, [CaptionEvent::Hover(true)]);
    let at = harness.ctx.input(|i| i.pointer.latest_pos());
    assert_eq!(at, Some(maximise));
}

/// Decision 92: a right-click on the caption, which Windows hands the app in physical
/// pixels in place of opening its window menu, opens the toolbar menu where it was let go.
#[test]
fn a_right_click_on_the_caption_opens_the_toolbar_menu() {
    let mut harness = hit_tested(1.5);
    let empty = empty_point(&harness);
    let at = empty * 1.5;
    harness.run_steps(30);
    caption_frame(
        &mut harness,
        [CaptionEvent::Menu((at.x as i32, at.y as i32))],
    );
    harness.run();
    assert!(harness.state().stand.window().menus.is_empty());
    harness.get_by_label("Customise toolbar…");
}
