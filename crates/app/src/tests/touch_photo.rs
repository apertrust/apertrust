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

//! The photo under a finger in Touch mode, through the app's frame (decision 94;
//! `docs/gui.md`, Touch mode's gestures; `docs/pickers.md`, On the photo): a picker's
//! words on the viewer bar, a long press with a picker on, which resets its area, a
//! double-tap, the middle-click's zoom cycle with Select or Pan, a swipe at Fit, which
//! does nothing, and two fingers, which zoom and pan with every cursor.

use apertrust_engine::picker::DEFAULT_AREA;
use apertrust_engine::session::PickerReading;
use apertrust_ui::Mode;
use apertrust_ui::testing::{long_press, touch};
use egui::TouchPhase;

use super::*;

/// The bench in `mode`, wide enough for a picker's words on the viewer bar, its frames
/// close enough for two taps to make a double-tap ([`quick_bench`]).
fn bench_in_mode(mode: Mode) -> Harness<'static, Bench> {
    let settings = Settings {
        mode,
        ..Settings::default()
    };
    quick_bench(OperatingSystem::Nix, &settings, egui::vec2(2000.0, 800.0))
}

/// Whether the viewer bar shows `words`.
fn bar_says(harness: &Harness<'_, Bench>, words: &str) -> bool {
    harness
        .query_by_role_and_label(Role::Label, words)
        .is_some()
}

/// The viewer bar says how to use White balance's area picker in a finger's words in
/// Touch mode, tap, long-press and Done (decision 105), and in a pointer's otherwise.
#[test]
fn the_viewer_bar_says_a_picker_s_words_for_the_mode() {
    let touch = "Tap for a small area, or drag one. Drag a corner to resize. Long-press resets \
                 the area. Done ends.";
    let standard = "Click for a small area, or drag one. Drag a corner to resize. Right-click \
                    resets the area. Esc ends.";
    for (mode, said, not) in [
        (Mode::Touch, touch, standard),
        (Mode::Standard, standard, touch),
    ] {
        let mut harness = bench_in_mode(mode);
        harness.state().open_sized([6000, 4000]);
        harness.run();
        spot_on(&mut harness);
        assert!(bar_says(&harness, said), "{mode:?}");
        assert!(!bar_says(&harness, not), "{mode:?}");
    }
}

/// The bench in Touch mode with a live photo 6000 × 4000 pixels and its frame, and White
/// balance's picker on at its default area, read.
fn picking() -> Harness<'static, Bench> {
    let mut harness = bench_in_mode(Mode::Touch);
    harness.state().open_sized([6000, 4000]);
    harness.state().frame_shown([6000, 4000]);
    harness.run();
    spot_on(&mut harness);
    let through = harness.state().record.count();
    let reading = PickerReading {
        through,
        mode: SPOT_PICKER,
        region: DEFAULT_AREA,
        tool: None,
        frame: None,
    };
    let reading = Some(reading);
    harness.state().queue(Event::Picker { through, reading });
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// The picker commands sent since the last look.
fn picker_commands(harness: &mut Harness<'_, Bench>) -> Vec<PhotoModeCommand> {
    let commands = harness.state_mut().take_commands();
    (commands.into_iter())
        .filter_map(|command| match command {
            Command::PhotoMode(command) => Some(command),
            _ => None,
        })
        .collect()
}

/// The picker's node on the photo, the photo area that takes its presses.
fn picker_area(harness: &Harness<'_, Bench>) -> egui::Rect {
    let node = harness.get_by(|node| node.role() == Role::Group && node.value().is_some());
    node.rect()
}

/// With a picker on, a long press on the photo is the picker's, as a right-click is
/// (decisions 94 and 105): the click's area the press made is reset as it is held, the
/// lift sends nothing more, and the photo's menu does not open.
#[test]
fn a_long_press_with_a_picker_on_resets_its_area_and_opens_no_menu() {
    let mut harness = picking();
    let at = picker_area(&harness).center();
    long_press(&mut harness, at);
    touch(&mut harness, TouchPhase::End, at);
    harness.run();
    let sent = picker_commands(&mut harness);
    assert!(
        matches!(
            sent.as_slice(),
            [
                PhotoModeCommand::Area { done: false, .. },
                PhotoModeCommand::Reset
            ]
        ),
        "{sent:?}"
    );
    assert!(!menu_open(&harness, "Photo"));
    assert!(harness.query_by_role(Role::Menu).is_none());
}

/// A finger's double-tap at `at`: two taps, each down and up in frames of their own, close
/// enough for egui's double-click, then half a second of frames, so the next taps count
/// anew rather than as a third and a fourth (a zoom's position marks fading for longer).
fn double_tap(harness: &mut Harness<'_, Bench>, at: egui::Pos2) {
    for _ in 0..2 {
        touch(harness, TouchPhase::Start, at);
        touch(harness, TouchPhase::End, at);
    }
    harness.run_steps(30);
}

/// The bench in Touch mode with a live photo 6000 × 4000 pixels and its frame, at Fit.
fn photo_live() -> Harness<'static, Bench> {
    let mut harness = bench_in_mode(Mode::Touch);
    harness.state().open_sized([6000, 4000]);
    harness.state().frame_shown([6000, 4000]);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// A point on the photo at Fit, right of its middle.
fn on_photo(harness: &Harness<'_, Bench>) -> egui::Pos2 {
    let viewer = harness
        .get_by_role_and_label(Role::Toolbar, "Viewer bar")
        .rect();
    egui::pos2(viewer.center().x + 100.0, viewer.bottom() + 250.0)
}

fn zoomed(harness: &Harness<'_, Bench>) -> zoom::Zoomed {
    harness.state().shell.zoom.zoomed
}

/// A double-tap on the photo, with the Select cursor and with Pan, is the middle-click's
/// cycle at the tap (decision 94; `docs/gui.md`, Zooming): from Fit to 100%, the tapped
/// point drawn right of the middle, then 200%, then Fit.
#[test]
fn a_double_tap_with_select_or_pan_cycles_the_zoom_at_the_tap() {
    for cursor in [cursors::Cursor::SELECT, cursors::Cursor::PAN] {
        let mut harness = photo_live();
        harness.state_mut().shell.cursors.mode.choose(cursor);
        harness.run();
        let at = on_photo(&harness);
        double_tap(&mut harness, at);
        let first = zoomed(&harness);
        assert_eq!(first.scale, zoom::Scale::Factor(1.0), "{cursor:?}");
        assert!(first.centre[0] > 0.5, "at the tap: {cursor:?} {first:?}");
        double_tap(&mut harness, at);
        assert_eq!(
            zoomed(&harness).scale,
            zoom::Scale::Factor(2.0),
            "{cursor:?}"
        );
        double_tap(&mut harness, at);
        assert_eq!(zoomed(&harness), zoom::Zoomed::FIT, "{cursor:?}");
    }
}

/// A single tap zooms nothing, and in Standard a double-click zooms nothing either.
#[test]
fn a_tap_and_a_standard_double_click_zoom_nothing() {
    let mut harness = photo_live();
    let at = on_photo(&harness);
    apertrust_ui::testing::tap(&mut harness, at);
    assert_eq!(zoomed(&harness), zoom::Zoomed::FIT);
    let mut harness = bench_in_mode(Mode::Standard);
    harness.state().open_sized([6000, 4000]);
    harness.state().frame_shown([6000, 4000]);
    harness.run();
    let at = on_photo(&harness);
    double_tap(&mut harness, at);
    assert_eq!(zoomed(&harness), zoom::Zoomed::FIT);
}

/// With a picker on, its cursor chosen, a double-tap is the picker's two taps, each its
/// click's area, and zooms nothing (decision 104).
#[test]
fn a_double_tap_with_a_picker_on_is_the_picker_s_and_zooms_nothing() {
    let mut harness = picking();
    assert_eq!(harness.state().shell.cursors.mode.chosen(), SPOT);
    let at = picker_area(&harness).center();
    double_tap(&mut harness, at);
    assert_eq!(zoomed(&harness), zoom::Zoomed::FIT);
    let sent = picker_commands(&mut harness);
    let areas = (sent.iter())
        .filter(|command| matches!(command, PhotoModeCommand::Area { .. }))
        .count();
    assert_eq!(areas, 4, "two taps, each pressed and let go: {sent:?}");
}

/// A swipe on the photo at Fit, with Select and with Pan, does nothing: no other photo,
/// no pan, no zoom (decision 94).
#[test]
fn a_swipe_at_fit_changes_neither_the_photo_nor_the_view() {
    for cursor in [cursors::Cursor::SELECT, cursors::Cursor::PAN] {
        let mut harness = photo_live();
        harness.state_mut().shell.cursors.mode.choose(cursor);
        harness.run();
        harness.state_mut().forget_sent();
        let from = on_photo(&harness);
        touch(&mut harness, TouchPhase::Start, from);
        for step in 1..=6 {
            let to = from - egui::vec2(60.0 * step as f32, 0.0);
            touch(&mut harness, TouchPhase::Move, to);
        }
        touch(&mut harness, TouchPhase::End, from - egui::vec2(360.0, 0.0));
        harness.run();
        assert_eq!(zoomed(&harness), zoom::Zoomed::FIT, "{cursor:?}");
        assert_eq!(
            harness.state().mirror.photo.path(),
            Some(Path::new(OPEN_PHOTO)),
            "{cursor:?}"
        );
        let commands = harness.state_mut().take_commands();
        assert!(
            !(commands.iter()).any(|c| matches!(c, Command::Open(_) | Command::View(_))),
            "{cursor:?}: {commands:?}"
        );
    }
}

/// Two fingers down at `apart` either side of `centre` across, the first moving the
/// pointer as egui-winit has it, then moved to each of `to`, a centre and how far apart,
/// each a frame, and lifted.
fn two_fingers(
    harness: &mut Harness<'_, Bench>,
    centre: egui::Pos2,
    apart: f32,
    to: &[(egui::Pos2, f32)],
) {
    let finger = |id: u64, phase, pos| egui::Event::Touch {
        device_id: egui::TouchDeviceId(0),
        id: egui::TouchId(id),
        phase,
        pos,
        force: None,
    };
    let fingers = |centre: egui::Pos2, apart: f32| {
        let half = egui::vec2(apart / 2.0, 0.0);
        (centre - half, centre + half)
    };
    let (first, second) = fingers(centre, apart);
    let press = egui::Event::PointerButton {
        pos: first,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    };
    // Each frame's events together, as egui-winit hands them over.
    let mut frame = |events: Vec<egui::Event>| {
        harness.input_mut().events.extend(events);
        harness.step();
    };
    frame(vec![
        egui::Event::PointerMoved(first),
        press,
        finger(0, TouchPhase::Start, first),
        finger(1, TouchPhase::Start, second),
    ]);
    frame(Vec::new());
    let mut last = (first, second);
    for &(centre, apart) in to {
        last = fingers(centre, apart);
        frame(vec![
            egui::Event::PointerMoved(last.0),
            finger(0, TouchPhase::Move, last.0),
            finger(1, TouchPhase::Move, last.1),
        ]);
    }
    frame(vec![
        finger(1, TouchPhase::End, last.1),
        finger(0, TouchPhase::End, last.0),
        egui::Event::PointerButton {
            pos: last.0,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
        egui::Event::PointerGone,
    ]);
    harness.run_steps(4);
}

/// Two fingers zoom and pan the photo with every cursor, a picker's too, which stays on
/// (decision 94): spread apart at 100% they zoom in about their centre, and moved together
/// the photo follows them.
#[test]
fn two_fingers_zoom_and_pan_with_every_cursor() {
    for cursor in [cursors::Cursor::SELECT, cursors::Cursor::PAN, SPOT] {
        let mut harness = if cursor == SPOT {
            picking()
        } else {
            let mut harness = photo_live();
            harness.state_mut().shell.cursors.mode.choose(cursor);
            harness
        };
        let hundred = zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]);
        harness.state_mut().shell.zoom.zoomed = hundred;
        harness.run_steps(4);
        let at = on_photo(&harness);
        two_fingers(&mut harness, at, 200.0, &[(at, 250.0), (at, 300.0)]);
        let pinched = zoomed(&harness);
        let zoom::Scale::Factor(scale) = pinched.scale else {
            panic!("{cursor:?}: {pinched:?}");
        };
        assert!(scale > 1.0, "{cursor:?}: {pinched:?}");
        let left = at - egui::vec2(150.0, 0.0);
        two_fingers(&mut harness, at, 200.0, &[(left, 200.0)]);
        let panned = zoomed(&harness);
        assert_eq!(panned.scale, pinched.scale, "{cursor:?}");
        assert!(
            panned.centre[0] > pinched.centre[0],
            "the photo follows the fingers left: {cursor:?} {pinched:?} {panned:?}"
        );
        if cursor == SPOT {
            assert_eq!(harness.state().mirror.pickers.active(), Some(SPOT_PICKER));
        }
    }
}
