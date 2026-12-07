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

//! Straighten on the photo, through the app's frame (decision 124; `docs/cursors.md`,
//! Photo modes): its presses sent as `Gesture` drags, the secondary press its own, and its
//! marks drawn where the session's fact puts them.

use apertrust_engine::picker::DEFAULT_AREA;
use apertrust_engine::session::PickerReading;
use apertrust_engine::session::photo_modes::{Keys, Mark, PhotoGesture, Shape, Style};
use apertrust_ui::Mode;
use apertrust_ui::testing::{long_press, touch};
use egui::{PointerButton, TouchPhase};

use super::*;

/// The photo's extent, 3:2.
const EXTENT: [u32; 2] = [6000, 4000];

/// The bench on `os` in `mode` with a live photo [`EXTENT`] large and its frame, what the
/// app sent so far looked at.
fn live(os: OperatingSystem, mode: Mode) -> Harness<'static, Bench> {
    let settings = Settings {
        mode,
        ..Settings::default()
    };
    let mut harness = bench_with(os, &settings);
    harness.state().open_sized(EXTENT);
    harness.state().frame_shown(EXTENT);
    harness.run();
    harness.state_mut().forget_sent();
    harness
}

/// [`live`] with Straighten on, as the session tells it.
fn straightening(os: OperatingSystem, mode: Mode) -> Harness<'static, Bench> {
    let mut harness = live(os, mode);
    told_on(&mut harness);
    harness.state_mut().forget_sent();
    harness
}

/// The whole photo's rectangle on the screen at Fit, where White balance's picker on
/// [`live`]'s photo puts its node, which covers the photo area.
fn photo_rect() -> egui::Rect {
    let mut harness = live(OperatingSystem::Nix, Mode::Standard);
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
    let node = harness.get_by(|node| node.role() == Role::Group && node.value().is_some());
    node.rect()
}

/// A drag with `button` held from `from` to `to`, in `steps` moves, each in frames of its
/// own, `modifiers` held throughout.
fn drag(
    harness: &mut Harness<'_, Bench>,
    button: PointerButton,
    modifiers: Modifiers,
    [from, to]: [egui::Pos2; 2],
    steps: usize,
) {
    harness.hover_at(from);
    harness.run();
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers,
    };
    harness.event_modifiers(press(from, true), modifiers);
    harness.run();
    for step in 1..=steps {
        let at = from + (to - from) * (step as f32 / steps as f32);
        harness.event_modifiers(egui::Event::PointerMoved(at), modifiers);
        harness.run();
    }
    harness.event_modifiers(press(to, false), modifiers);
    harness.run();
}

/// The gestures sent since the last look, each with whether it is done.
fn gestures(harness: &mut Harness<'_, Bench>) -> Vec<(PhotoGesture, bool)> {
    (picker_commands(harness).into_iter())
        .map(|command| match command {
            PhotoModeCommand::Gesture { gesture, done } => (gesture, done),
            other => panic!("only gestures sent: {other:?}"),
        })
        .collect()
}

/// `at` in the photo's coordinates, 0 to 1 across `photo`.
fn share(photo: egui::Rect, at: egui::Pos2) -> [f32; 2] {
    let p = (at - photo.min) / photo.size();
    [p.x, p.y]
}

/// Whether `a` and `b` are the same point, to a thousandth of the photo.
fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (a[0] - b[0]).abs() < 1e-3 && (a[1] - b[1]).abs() < 1e-3
}

/// A frame as the app runs it: the open photo's number checked before it, `seen` the one
/// the last frame saw (`App::raw_input_hook`, which the bench does not run).
fn run_seeing_switch(harness: &mut Harness<'_, Bench>, seen: &mut Option<u64>) {
    let open = harness.state().app.mirror.photo.open();
    let_go_on_switch(&harness.ctx, open, seen, false);
    harness.run();
}

/// The values the session reports through command `through`, every tool untouched but
/// Rotate and perspective's rotation, `degrees`.
fn rotated(degrees: f32, through: u64) -> Values {
    let mut values = photo_values(0.0, through);
    let ashift = values.tools.iter_mut().find(|t| t.tool == "ashift");
    let rotation = (ashift.expect("Rotate and perspective").controls.iter_mut())
        .find(|c| c.control == "rotation")
        .expect("its rotation");
    rotation.value = ControlValue::Number(degrees);
    values
}

/// A drag on the photo is sent as Straighten's: a step at each move past the click's 6
/// points, `done: false`, each from the press to the pointer in the photo's coordinates,
/// with a frame's grab zone, 30 points in them, then its release once, `done: true`; a
/// press let go within them sends nothing.
#[test]
fn a_drag_sends_its_steps_then_one_release() {
    let photo = photo_rect();
    let mut harness = straightening(OperatingSystem::Nix, Mode::Standard);
    let from = photo.center();
    let to = from + egui::vec2(120.0, 40.0);
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        [from, to],
        4,
    );
    let sent = gestures(&mut harness);
    assert_eq!(sent.len(), 5, "{sent:?}");
    let (last, steps) = sent.split_last().expect("a release");
    assert!(steps.iter().all(|(_, done)| !done) && last.1, "{sent:?}");
    for (step, (gesture, _)) in sent.iter().enumerate() {
        let PhotoGesture::Drag {
            from: sent_from,
            to: sent_to,
            secondary,
            keys,
            border,
        } = *gesture;
        let along = from + (to - from) * ((step + 1).min(4) as f32 / 4.0);
        assert!(!secondary);
        assert_eq!(keys, Keys::default());
        // darktable's 30 points, in the photo's shares at Fit.
        let thirty = [30.0 / photo.width(), 30.0 / photo.height()];
        assert!(near(border, thirty), "{gesture:?}");
        assert!(near(sent_from, share(photo, from)), "{gesture:?}");
        assert!(near(sent_to, share(photo, along)), "{gesture:?}");
    }
    // A click.
    let click = [from, from + egui::vec2(5.0, 0.0)];
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        click,
        1,
    );
    assert_eq!(gestures(&mut harness), []);
}

/// Every step of a drag carries the keys held at its press, Shift and Cmd or Ctrl, `command`
/// egui's: a key let go or pressed during the drag changes nothing it sends, as
/// darktable keeps `shift_hold` and `ctrl_hold` from the press to the release.
#[test]
fn a_drag_carries_the_keys_held_at_its_press() {
    let photo = photo_rect();
    for (os, command) in [
        (OperatingSystem::Nix, Modifiers::CTRL | Modifiers::COMMAND),
        (
            OperatingSystem::Mac,
            Modifiers::MAC_CMD | Modifiers::COMMAND,
        ),
    ] {
        let mut harness = straightening(os, Mode::Standard);
        let from = photo.center();
        let press = |pos, pressed, modifiers| egui::Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers,
        };
        let held = Modifiers::SHIFT | command;
        harness.hover_at(from);
        harness.run();
        harness.event_modifiers(press(from, true, held), held);
        harness.run();
        let to = from + egui::vec2(60.0, 20.0);
        harness.event_modifiers(egui::Event::PointerMoved(to), Modifiers::NONE);
        harness.run();
        harness.event_modifiers(press(to, false, Modifiers::NONE), Modifiers::NONE);
        harness.run();
        let sent = gestures(&mut harness);
        assert_eq!(sent.len(), 2, "{sent:?}");
        let both = Keys {
            shift: true,
            command: true,
        };
        for (PhotoGesture::Drag { keys, .. }, _) in &sent {
            assert_eq!(*keys, both, "{os:?}: {sent:?}");
        }

        // Pressed with none, then Shift held for the rest: none.
        harness.event_modifiers(press(from, true, Modifiers::NONE), Modifiers::NONE);
        harness.run();
        harness.event_modifiers(egui::Event::PointerMoved(to), Modifiers::SHIFT);
        harness.run();
        harness.event_modifiers(press(to, false, Modifiers::SHIFT), Modifiers::SHIFT);
        harness.run();
        let sent = gestures(&mut harness);
        assert_eq!(sent.len(), 2, "{sent:?}");
        for (PhotoGesture::Drag { keys, .. }, _) in &sent {
            assert_eq!(*keys, Keys::default(), "{os:?}: {sent:?}");
        }
    }
}

/// A drag's steps keep the press where it was first mapped, though a step's rotation
/// changes the photo's extent and so where it is drawn: the session knows the drag by that
/// point, and a moved one would begin another from the rotated photo.
#[test]
fn a_drag_keeps_its_press_while_its_steps_change_the_extent() {
    let photo = photo_rect();
    let mut harness = straightening(OperatingSystem::Nix, Mode::Standard);
    let from = photo.center() + egui::vec2(-60.0, 30.0);
    let press = |pressed| egui::Event::PointerButton {
        pos: from,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness.hover_at(from);
    harness.run();
    harness.event(press(true));
    harness.run();
    for (step, extent) in [[6000, 4000], [6400, 4800], [6800, 5200]]
        .into_iter()
        .enumerate()
    {
        let through = harness.state().record.count();
        let values = Values {
            extent,
            ..photo_values(0.0, through)
        };
        harness.state().queue(Event::Values(values));
        harness.run();
        let at = from + egui::vec2(40.0 * (step + 1) as f32, -20.0);
        harness.event(egui::Event::PointerMoved(at));
        harness.run();
    }
    harness.event(press(false));
    harness.run();
    let sent = gestures(&mut harness);
    assert_eq!(sent.len(), 4, "{sent:?}");
    for (gesture, _) in &sent {
        let PhotoGesture::Drag {
            from: sent_from, ..
        } = *gesture;
        assert_eq!(sent_from, share(photo, from), "{sent:?}");
    }
}

/// A drag held through a switch to another photo never reaches it: Straighten stays on,
/// but the press is let go as the open photo changes, so its moves and release send
/// nothing.
#[test]
fn a_drag_held_through_a_switch_never_reaches_the_next_photo() {
    use crate::testing::mirror::photo;
    let photo_area = photo_rect();
    let mut harness = straightening(OperatingSystem::Nix, Mode::Standard);
    let mut seen = harness.state().app.mirror.photo.open();
    let mut run = |harness: &mut Harness<'_, Bench>| run_seeing_switch(harness, &mut seen);
    let from = photo_area.center();
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness.hover_at(from);
    run(&mut harness);
    harness.event(press(from, true));
    run(&mut harness);
    harness.event(egui::Event::PointerMoved(from + egui::vec2(40.0, 0.0)));
    run(&mut harness);
    assert_eq!(gestures(&mut harness).len(), 1);
    // The next photo, open and live, the button still held.
    harness.state().open(Photo {
        path: "/photos/b.ARW".into(),
        ..photo(2)
    });
    run(&mut harness);
    let to = from + egui::vec2(80.0, 20.0);
    harness.event(egui::Event::PointerMoved(to));
    run(&mut harness);
    harness.event(press(to, false));
    run(&mut harness);
    assert_eq!(gestures(&mut harness), []);
}

/// A drag in the Viewer round the photo is Straighten's too, its points past the photo's
/// edge.
#[test]
fn a_drag_round_the_photo_is_sent_past_its_edge() {
    let photo = photo_rect();
    let mut harness = straightening(OperatingSystem::Nix, Mode::Standard);
    let from = photo.left_center() - egui::vec2(10.0, 0.0);
    let to = from + egui::vec2(0.0, 80.0);
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        [from, to],
        2,
    );
    let sent = gestures(&mut harness);
    let Some((PhotoGesture::Drag { from: sent, .. }, true)) = sent.last().copied() else {
        panic!("a release: {sent:?}");
    };
    assert!(sent[0] < 0.0 && near(sent, share(photo, from)), "{sent:?}");
}

/// A right-drag, and Control-drag on the Mac, is the secondary drag, Straighten's line,
/// and opens no menu, nor does a right-click, which sends nothing.
#[test]
fn a_right_drag_or_a_mac_s_control_drag_is_secondary_and_opens_no_menu() {
    let photo = photo_rect();
    let line = [photo.center(), photo.center() + egui::vec2(60.0, 20.0)];
    for (os, button, modifiers) in [
        (
            OperatingSystem::Nix,
            PointerButton::Secondary,
            Modifiers::NONE,
        ),
        (
            OperatingSystem::Mac,
            PointerButton::Secondary,
            Modifiers::NONE,
        ),
        (
            OperatingSystem::Mac,
            PointerButton::Primary,
            Modifiers::CTRL,
        ),
    ] {
        let mut harness = straightening(os, Mode::Standard);
        drag(&mut harness, button, modifiers, line, 3);
        let sent = gestures(&mut harness);
        assert_eq!(sent.len(), 4, "{os:?} {button:?}: {sent:?}");
        assert!(
            (sent.iter()).all(|(PhotoGesture::Drag { secondary, .. }, _)| *secondary),
            "{os:?} {button:?}: {sent:?}"
        );
        assert!(harness.query_by_role(Role::Menu).is_none(), "{os:?}");
        let click = [line[0], line[0]];
        drag(&mut harness, button, modifiers, click, 1);
        assert_eq!(gestures(&mut harness), [], "{os:?} {button:?}");
        assert!(harness.query_by_role(Role::Menu).is_none(), "{os:?}");
    }
}

/// A line under 25 points is let go as a drag of no length, its end at its press, so it
/// changes nothing; one of 25 points or more keeps its end.
#[test]
fn a_line_under_25_points_is_let_go_as_a_drag_of_no_length() {
    let photo = photo_rect();
    let mut harness = straightening(OperatingSystem::Nix, Mode::Standard);
    let from = photo.center();
    for (long, kept) in [(20.0, false), (30.0, true)] {
        let to = from + egui::vec2(long, 0.0);
        drag(
            &mut harness,
            PointerButton::Secondary,
            Modifiers::NONE,
            [from, to],
            2,
        );
        let sent = gestures(&mut harness);
        let Some((
            PhotoGesture::Drag {
                from: start,
                to: end,
                ..
            },
            true,
        )) = sent.last().copied()
        else {
            panic!("a release: {sent:?}");
        };
        let expected = if kept { share(photo, to) } else { start };
        assert!(near(end, expected), "{long}: {sent:?}");
        // Its steps are sent as they are.
        let (PhotoGesture::Drag { to: step, .. }, false) = sent[sent.len() - 2] else {
            panic!("a step: {sent:?}");
        };
        assert!(near(step, share(photo, to)), "{long}: {sent:?}");
    }
}

/// In Touch mode a finger's drag is the primary drag, and a long press then a drag the
/// secondary one, opening no menu.
#[test]
fn a_long_press_then_a_drag_is_the_secondary_drag_in_touch_mode() {
    let photo = photo_rect();
    let mut harness = straightening(OperatingSystem::Nix, Mode::Touch);
    let from = photo.center();
    let to = from + egui::vec2(80.0, 0.0);
    long_press(&mut harness, from);
    touch(&mut harness, TouchPhase::Move, to);
    touch(&mut harness, TouchPhase::End, to);
    harness.run();
    let sent = gestures(&mut harness);
    let Some((PhotoGesture::Drag { secondary, .. }, true)) = sent.last().copied() else {
        panic!("a release: {sent:?}");
    };
    assert!(secondary, "{sent:?}");
    assert!(harness.query_by_role(Role::Menu).is_none());
    // A finger's drag with no long press.
    touch(&mut harness, TouchPhase::Start, from);
    touch(&mut harness, TouchPhase::Move, to);
    touch(&mut harness, TouchPhase::End, to);
    harness.run();
    let sent = gestures(&mut harness);
    let Some((PhotoGesture::Drag { secondary, .. }, true)) = sent.last().copied() else {
        panic!("a release: {sent:?}");
    };
    assert!(!secondary, "{sent:?}");
}

/// The photo's menu, which a right-click opens with Select, does not open with Straighten
/// on, its secondary press Straighten's (decision 91), nor round the photo.
#[test]
fn a_right_click_opens_no_menu_while_straighten_is_on() {
    let photo = photo_rect();
    let mut harness = live(OperatingSystem::Nix, Mode::Standard);
    right_click_at(&mut harness, photo.center());
    assert!(menu_open(&harness, "Photo"), "Select's menu");
    for at in [photo.center(), photo.left_center() - egui::vec2(10.0, 0.0)] {
        let mut harness = straightening(OperatingSystem::Nix, Mode::Standard);
        right_click_at(&mut harness, at);
        assert!(harness.query_by_role(Role::Menu).is_none(), "{at:?}");
        assert_eq!(gestures(&mut harness), [], "{at:?}");
    }
}

/// The crop area `[left, top, right, bottom]` in the photo's coordinates, as Straighten's
/// marks give it in Original format, a press grabbing it.
fn crop([left, top, right, bottom]: [f32; 4]) -> Mark {
    Mark {
        shape: Shape::Outline(vec![
            [left, top],
            [right, top],
            [right, bottom],
            [left, bottom],
        ]),
        style: Style::Crop,
        grabs: true,
        label: None,
    }
}

/// The pointer over `at` on the photo.
fn pointer_at(harness: &mut Harness<'_, Bench>, at: egui::Pos2) -> egui::CursorIcon {
    harness.hover_at(at);
    harness.run();
    harness.output().platform_output.cursor_icon
}

/// The crop area is where the fact puts it, at Fit and at 100%: the move pointer inside
/// it, the arrow outside, and a press where the pointer moves it is sent inside it.
#[test]
fn the_crop_area_is_where_the_fact_puts_it_at_fit_and_at_100_percent() {
    let photo = photo_rect();
    let mut harness = straightening(OperatingSystem::Nix, Mode::Standard);
    let adjust = Some((STRAIGHTEN, PhotoModeKind::Adjust));
    told_marks(&mut harness, adjust, vec![crop([0.25, 0.25, 0.75, 0.75])]);
    let on = |x: f32| photo.min + egui::vec2(x * photo.width(), 0.5 * photo.height());
    assert_eq!(pointer_at(&mut harness, on(0.3)), egui::CursorIcon::Move);
    assert_eq!(pointer_at(&mut harness, on(0.2)), egui::CursorIcon::Default);
    // At 100% a hundredth of the photo is 60 points across: 50 points from the middle is
    // inside an area 2% wide, 70 outside it.
    harness.state_mut().shell.zoom.zoomed = zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]);
    told_marks(&mut harness, adjust, vec![crop([0.49, 0.49, 0.51, 0.51])]);
    harness.state_mut().forget_sent();
    let middle = photo.center();
    for (by, inside) in [(50.0, true), (70.0, false)] {
        let at = middle + egui::vec2(by, 0.0);
        let shown = pointer_at(&mut harness, at);
        assert_eq!(shown == egui::CursorIcon::Move, inside, "{by}: {shown:?}");
        let to = at + egui::vec2(0.0, 30.0);
        drag(
            &mut harness,
            PointerButton::Primary,
            Modifiers::NONE,
            [at, to],
            2,
        );
        let sent = gestures(&mut harness);
        let Some((PhotoGesture::Drag { from, .. }, true)) = sent.last().copied() else {
            panic!("a release: {sent:?}");
        };
        let pressed_inside = (0.49..0.51).contains(&from[0]) && (0.49..0.51).contains(&from[1]);
        assert_eq!(pressed_inside, inside, "{by}: {from:?}");
    }
}

/// Over a frame that grabs the pointer is darktable's for what a press grabs, within 30
/// points of a corner or an edge: a resize pointer over each, the move pointer inside,
/// the arrow outside; and a drag from a corner keeps its resize pointer while held.
#[test]
fn the_pointer_over_a_frame_is_what_a_press_grabs() {
    let photo = photo_rect();
    let mut harness = straightening(OperatingSystem::Nix, Mode::Standard);
    let adjust = Some((STRAIGHTEN, PhotoModeKind::Adjust));
    let [left, top, right, bottom] = [0.2, 0.2, 0.8, 0.8];
    let frame = Mark {
        shape: Shape::Outline(vec![
            [left, top],
            [right, top],
            [right, bottom],
            [left, bottom],
        ]),
        style: Style::Frame,
        grabs: true,
        label: None,
    };
    told_marks(&mut harness, adjust, vec![frame]);
    let at = |x: f32, y: f32| photo.min + egui::vec2(x * photo.width(), y * photo.height());
    let inward = |x: f32, y: f32, by: egui::Vec2| at(x, y) + by;
    for (point, pointer) in [
        (
            inward(left, top, egui::vec2(10.0, 10.0)),
            egui::CursorIcon::ResizeNorthWest,
        ),
        (
            inward(right, bottom, egui::vec2(-10.0, -10.0)),
            egui::CursorIcon::ResizeSouthEast,
        ),
        (
            inward(0.5, top, egui::vec2(0.0, 20.0)),
            egui::CursorIcon::ResizeNorth,
        ),
        (
            inward(left, 0.5, egui::vec2(25.0, 0.0)),
            egui::CursorIcon::ResizeWest,
        ),
        (
            inward(left, 0.5, egui::vec2(40.0, 0.0)),
            egui::CursorIcon::Move,
        ),
        (at(0.5, 0.5), egui::CursorIcon::Move),
        (at(0.1, 0.5), egui::CursorIcon::Default),
    ] {
        assert_eq!(pointer_at(&mut harness, point), pointer, "{point:?}");
    }
    let from = inward(left, top, egui::vec2(10.0, 10.0));
    harness.hover_at(from);
    harness.run();
    harness.event(egui::Event::PointerButton {
        pos: from,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    harness.run();
    harness.event(egui::Event::PointerMoved(at(0.5, 0.5)));
    harness.run();
    let pointer = harness.output().platform_output.cursor_icon;
    assert_eq!(pointer, egui::CursorIcon::ResizeNorthWest);
}

/// A secondary drag from a frame's corner holds no handle, where a primary one holds the
/// corner: a right-drag draws Straighten's line, it moves no corner.
#[test]
fn a_secondary_drag_from_a_corner_holds_no_handle() {
    let photo = photo_rect();
    let at = |x: f32, y: f32| photo.min + egui::vec2(x * photo.width(), y * photo.height());
    let frame = Mark {
        shape: Shape::Outline(vec![[0.2, 0.2], [0.8, 0.2], [0.8, 0.8], [0.2, 0.8]]),
        style: Style::Frame,
        grabs: true,
        label: None,
    };
    for (button, held) in [
        (
            PointerButton::Primary,
            Some(apertrust_ui::overlay::Grip::TopLeft),
        ),
        (PointerButton::Secondary, None),
    ] {
        let mut harness = straightening(OperatingSystem::Nix, Mode::Standard);
        let adjust = Some((STRAIGHTEN, PhotoModeKind::Adjust));
        told_marks(&mut harness, adjust, vec![frame.clone()]);
        let from = at(0.2, 0.2) + egui::vec2(10.0, 10.0);
        harness.hover_at(from);
        harness.run();
        harness.event(egui::Event::PointerButton {
            pos: from,
            button,
            pressed: true,
            modifiers: Modifiers::NONE,
        });
        harness.run();
        harness.event(egui::Event::PointerMoved(at(0.5, 0.5)));
        harness.run();
        assert_eq!(
            crate::photo_modes::adjust::held(&harness.ctx),
            held,
            "{button:?}"
        );
    }
}

/// Straighten's face in the well says its three gestures: a drag rotating, a drag inside
/// the crop area in Original format moving it, a right-drag drawing a line.
#[test]
fn straighten_s_face_says_its_three_gestures() {
    let harness = straightening(OperatingSystem::Nix, Mode::Standard);
    let face = harness.get_by_role_and_label(Role::RadioButton, "Straighten");
    let words = face.accesskit_node().description().unwrap_or_default();
    assert_eq!(
        words,
        "Straighten — Drag to rotate, inside the crop area in Original format to move it, or \
         right-drag along a line that should be level or upright."
    );
}

/// Screen readers find each mark by its style, a crop area or a line, where it lies in
/// percent of the photo.
#[test]
fn screen_readers_name_the_crop_area_and_the_line_where_they_lie() {
    let mut harness = straightening(OperatingSystem::Nix, Mode::Standard);
    let line = Mark {
        shape: Shape::Line([[0.1, 0.7], [0.75, 0.35]]),
        style: Style::Normal,
        grabs: false,
        label: None,
    };
    let marks = vec![crop([0.25, 0.2, 0.75, 0.8]), line];
    told_marks(
        &mut harness,
        Some((STRAIGHTEN, PhotoModeKind::Adjust)),
        marks,
    );
    for (name, at) in [
        ("Crop area", "from 25%, 20% to 75%, 80%"),
        ("Line", "from 10%, 70% to 75%, 35%"),
    ] {
        let node = harness.get_by_role_and_label(Role::Group, name);
        assert_eq!(node.value().as_deref(), Some(at), "{name}");
    }
}

/// Once a drag's release is reported, the live region says the rotation it applied, and
/// nothing before: not at its steps, nor at values reported through the step before it.
#[test]
fn the_live_region_says_the_rotation_once_the_release_is_reported() {
    let photo = photo_rect();
    let mut harness = straightening(OperatingSystem::Nix, Mode::Standard);
    let rotated = |through: u64| {
        let mut values = photo_values(0.0, through);
        let ashift = values.tools.iter_mut().find(|t| t.tool == "ashift");
        let rotation = (ashift.expect("Rotate and perspective").controls.iter_mut())
            .find(|c| c.control == "rotation")
            .expect("its rotation");
        rotation.value = ControlValue::Number(3.4);
        Event::Values(values)
    };
    let said = |harness: &Harness<'_, Bench>| {
        (harness.query_all_by_role(Role::Status))
            .filter_map(|node| node.accesskit_node().label())
            .any(|label| label.contains("Rotation"))
    };
    let at = photo.center();
    let steps = [at + egui::vec2(-40.0, 30.0), at + egui::vec2(40.0, -30.0)];
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        steps,
        3,
    );
    let sent = gestures(&mut harness);
    assert_eq!(sent.last().map(|(_, done)| *done), Some(true), "{sent:?}");
    let release = harness.state().record.count();
    harness.state().queue(rotated(release - 1));
    harness.run();
    assert!(!said(&harness), "said before the release is reported");
    harness.state().queue(rotated(release));
    harness.run();
    harness.get_by_role_and_label(Role::Status, "Rotation +3.40°");
}

/// A drag's announcement compares against its own start, though a drag before it ended
/// with the photo mode, its release never sent: Straighten turned off while the button is
/// held, then on again, the next drag back to 0° says "Rotation +0.00°".
#[test]
fn a_drag_after_one_the_photo_mode_ended_says_its_own_change() {
    let photo = photo_rect();
    let mut harness = straightening(OperatingSystem::Nix, Mode::Standard);
    let rotated = |degrees, through| Event::Values(rotated(degrees, through));
    let at = photo.center();
    let to = at + egui::vec2(40.0, 0.0);
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    // A drag from 0° to 10°, the photo mode ended under it.
    harness.hover_at(at);
    harness.run();
    harness.event(press(at, true));
    harness.run();
    harness.event(egui::Event::PointerMoved(to));
    harness.run();
    assert_eq!(gestures(&mut harness).len(), 1);
    let step = harness.state().record.count();
    harness.state().queue(rotated(10.0, step));
    harness.run();
    told(&mut harness, None);
    harness.event(press(to, false));
    harness.run();
    told_on(&mut harness);
    // The next drag, from 10° back to 0°.
    let steps = [at, at + egui::vec2(-40.0, 0.0)];
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        steps,
        2,
    );
    let sent = gestures(&mut harness);
    assert_eq!(sent.last().map(|(_, done)| *done), Some(true), "{sent:?}");
    let release = harness.state().record.count();
    harness.state().queue(rotated(0.0, release));
    harness.run();
    harness.get_by_role_and_label(Role::Status, "Rotation +0.00°");
}

/// A drag's announcement compares against its own start, though a drag before it was let
/// go with no release as the open photo changed, Straighten staying on: a drag on one photo
/// held through a switch to one rotated 10°, then a drag there back to 0° says "Rotation
/// +0.00°".
#[test]
fn a_drag_after_one_a_switch_let_go_says_its_own_change() {
    use crate::testing::mirror::photo;
    let photo_area = photo_rect();
    let mut harness = straightening(OperatingSystem::Nix, Mode::Standard);
    let mut seen = harness.state().app.mirror.photo.open();
    let mut run = |harness: &mut Harness<'_, Bench>| run_seeing_switch(harness, &mut seen);
    let at = photo_area.center();
    let press = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    // A drag on the first photo, at 0°, held through the switch.
    harness.hover_at(at);
    run(&mut harness);
    harness.event(press(at, true));
    run(&mut harness);
    harness.event(egui::Event::PointerMoved(at + egui::vec2(40.0, 0.0)));
    run(&mut harness);
    assert_eq!(gestures(&mut harness).len(), 1);
    // The next photo, open and live at 10°, the button let go there.
    harness.state().queue(Event::Opened(Photo {
        path: "/photos/b.ARW".into(),
        width: EXTENT[0],
        height: EXTENT[1],
        ..photo(2)
    }));
    let through = harness.state().record.count();
    let values = Values {
        extent: EXTENT,
        ..rotated(10.0, through)
    };
    harness.state().queue(Event::Values(values));
    harness.state().frame_shown(EXTENT);
    run(&mut harness);
    harness.event(press(at, false));
    run(&mut harness);
    assert_eq!(gestures(&mut harness), []);
    // A drag on it back to 0°.
    let steps = [at, at + egui::vec2(-40.0, 0.0)];
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        steps,
        2,
    );
    let sent = gestures(&mut harness);
    assert_eq!(sent.last().map(|(_, done)| *done), Some(true), "{sent:?}");
    let release = harness.state().record.count();
    let values = Values {
        extent: EXTENT,
        ..rotated(0.0, release)
    };
    harness.state().queue(Event::Values(values));
    harness.run();
    harness.get_by_role_and_label(Role::Status, "Rotation +0.00°");
}
