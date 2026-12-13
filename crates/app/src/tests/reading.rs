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

//! The Tone equalizer's Adjust on the photo, through the app's frame (decision 139;
//! `docs/cursors.md`, Photo modes): the pointer over the photo sent as it moves, a click or
//! a drag fixing a place, the scroll and ↑ ↓ going to the mode, Ctrl+scroll still zooming,
//! Esc ending it, and the system pointer hidden where its cursor is drawn; and the pointer
//! over the Tones graph reading its zone onto the line, the mode on or off.

use apertrust_engine::session::photo_modes::{
    Mark, MarkLabel, PhotoGesture, Shape, StepSize, Style, Tones,
};
use apertrust_engine::session::{ModeReading, PhotoModeOn, PlaceReading, ReadoutState, Region};
use apertrust_tools::pick::Readout;
use apertrust_ui::Mode;
use egui::accesskit::Action;
use egui::{CursorIcon, MouseWheelSource, MouseWheelUnit, PointerButton, TouchPhase};

use super::*;

/// The Tone equalizer's Adjust on the photo.
const ADJUST_ON_THE_PHOTO: PhotoModeRef = PhotoModeRef::Tool {
    tool: "tone_equalizer",
    mode: "adjust_on_the_photo",
};

/// The session tells the mode on with its readings, `fixed` the place a click or a drag
/// fixed and `marks` its tool's marks for them, through every command sent so far.
fn told_reading(harness: &mut Harness<'_, Bench>, fixed: Option<Region>, marks: Vec<Mark>) {
    let fixed = fixed.map(|region| PlaceReading {
        region,
        stats: None,
    });
    told_places(harness, fixed, marks);
}

/// As [`told_reading`], the fixed place with what was read there.
fn told_places(harness: &mut Harness<'_, Bench>, fixed: Option<PlaceReading>, marks: Vec<Mark>) {
    let through = harness.state().record.count();
    let reading = ModeReading {
        through,
        pointer: None,
        fixed,
        readouts: Vec::new(),
    };
    let on = Some(PhotoModeOn {
        mode: ADJUST_ON_THE_PHOTO,
        kind: PhotoModeKind::Adjust,
        marks,
        reading: Some(reading),
    });
    harness.state().queue(Event::PhotoMode { through, on });
    harness.run();
}

/// [`live`]'s bench with the mode on, as the session tells it, nothing read yet, and what
/// the app sent so far looked at.
fn reading(os: OperatingSystem) -> Harness<'static, Bench> {
    let mut harness = live(os, Mode::Standard);
    told_reading(&mut harness, None, Vec::new());
    harness.state_mut().forget_sent();
    harness
}

/// The mark the tool gives the cursor at the pointer, a zone of −4 EV raised by a stop.
fn cursor() -> Mark {
    Mark {
        shape: Shape::Pointer,
        style: Style::Tone,
        grabs: false,
        label: Some(MarkLabel { lines: Vec::new() }),
        tones: Some(Tones {
            before: -4.0,
            after: -3.0,
        }),
    }
}

/// The mark the tool gives a fixed point at `at`.
fn pin(at: [f32; 2]) -> Mark {
    Mark {
        shape: Shape::Point(at),
        style: Style::Pin,
        grabs: false,
        label: Some(MarkLabel { lines: Vec::new() }),
        tones: Some(Tones {
            before: -4.0,
            after: -4.0,
        }),
    }
}

/// The mark the tool gives a fixed area, a range round `area`, which a press inside moves.
fn range(area: [f32; 4]) -> Mark {
    let [left, top, right, bottom] = area;
    Mark {
        shape: Shape::Outline(vec![
            [left, top],
            [right, top],
            [right, bottom],
            [left, bottom],
        ]),
        style: Style::Range,
        grabs: true,
        label: Some(MarkLabel { lines: Vec::new() }),
        tones: None,
    }
}

/// The pointer's and the places' commands sent since the last look, the pointer's apart.
fn places(harness: &mut Harness<'_, Bench>) -> (Vec<Option<[f32; 2]>>, Vec<PhotoModeCommand>) {
    let mut pointers = Vec::new();
    let mut rest = Vec::new();
    for command in picker_commands(harness) {
        match command {
            PhotoModeCommand::Pointer { at } => pointers.push(at),
            other => rest.push(other),
        }
    }
    (pointers, rest)
}

/// A mouse wheel's `lines` over the photo, `modifiers` held, in a frame of its own.
fn wheel(harness: &mut Harness<'_, Bench>, lines: f32, modifiers: Modifiers) {
    scroll(harness, MouseWheelUnit::Line, lines, modifiers);
}

/// A scroll event of `unit`, `by` up, `modifiers` held, in a frame of its own.
fn scroll(harness: &mut Harness<'_, Bench>, unit: MouseWheelUnit, by: f32, modifiers: Modifiers) {
    let event = egui::Event::MouseWheel {
        unit,
        delta: egui::vec2(0.0, by),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Wheel,
        modifiers,
    };
    harness.event_modifiers(event, modifiers);
    harness.run();
}

/// The scrolls the app sent since the last look: each a gesture of the mode, done.
fn scrolls(harness: &mut Harness<'_, Bench>) -> Vec<PhotoGesture> {
    let (_, rest) = places(harness);
    (rest.into_iter())
        .map(|command| match command {
            PhotoModeCommand::Gesture {
                gesture,
                done: true,
            } => gesture,
            other => panic!("only scrolls sent: {other:?}"),
        })
        .collect()
}

/// The pointer over the photo is sent as it moves, once a frame at most and not again
/// while it rests, and none as it leaves the photo for the Viewer round it.
#[test]
fn the_pointer_is_sent_as_it_moves_and_cleared_as_it_leaves() {
    let photo = photo_rect();
    let mut harness = reading(OperatingSystem::Nix);
    harness.hover_at(photo.center());
    harness.run();
    let (pointers, rest) = places(&mut harness);
    assert!(rest.is_empty(), "{rest:?}");
    let [Some(at)] = pointers[..] else {
        panic!("the pointer once: {pointers:?}");
    };
    assert!(near(at, share(photo, photo.center())), "{at:?}");
    // At rest, nothing more.
    harness.run();
    assert_eq!(places(&mut harness), (vec![], vec![]));
    // Moved: its new place.
    let moved = photo.center() + egui::vec2(40.0, 20.0);
    harness.hover_at(moved);
    harness.run();
    let (pointers, _) = places(&mut harness);
    let [Some(at)] = pointers[..] else {
        panic!("the pointer once: {pointers:?}");
    };
    assert!(near(at, share(photo, moved)), "{at:?}");
    // Out of the photo, into the Viewer round it.
    harness.hover_at(photo.left_center() - egui::vec2(10.0, 0.0));
    harness.run();
    assert_eq!(places(&mut harness), (vec![None], vec![]));
    harness.run();
    assert_eq!(places(&mut harness), (vec![], vec![]));
}

/// Nothing is sent before the session tells the mode on with its readings: it would refuse
/// what a mode not yet on cannot take.
#[test]
fn nothing_is_sent_before_the_session_tells_the_mode_on() {
    let photo = photo_rect();
    let mut harness = live(OperatingSystem::Nix, Mode::Standard);
    let on = PhotoModeCommand::On {
        mode: ADJUST_ON_THE_PHOTO,
        area: false,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    };
    let number = harness.state().record.send(Command::PhotoMode(on.clone()));
    harness
        .state_mut()
        .mirror
        .photo_modes
        .sent(number, &on, apertrust_tools::TOOLS);
    harness.hover_at(photo.center());
    harness.run();
    wheel(&mut harness, 1.0, Modifiers::NONE);
    let (pointers, rest) = places(&mut harness);
    assert_eq!((pointers, rest.len()), (vec![], 1), "{rest:?}");
}

/// A click fixes a point, once, at its release, where it went down; the focus moves to its
/// mark as the session shows it.
#[test]
fn a_click_fixes_a_point() {
    let photo = photo_rect();
    let mut harness = reading(OperatingSystem::Nix);
    let at = photo.center() + egui::vec2(-30.0, 10.0);
    // Moved less than the click's 6 points, then let go.
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        [at, at + egui::vec2(4.0, 0.0)],
        1,
    );
    let (_, rest) = places(&mut harness);
    let [
        PhotoModeCommand::Point {
            at: sent,
            done: true,
            ..
        },
    ] = rest[..]
    else {
        panic!("one point: {rest:?}");
    };
    assert!(near(sent, share(photo, at)), "{sent:?}");
}

/// A drag fixes an area: a step at each move past the click's 6 points, from the press to
/// the pointer, then the release once, done.
#[test]
fn a_drag_fixes_an_area() {
    let photo = photo_rect();
    let mut harness = reading(OperatingSystem::Nix);
    let from = photo.center() + egui::vec2(-50.0, -20.0);
    let to = from + egui::vec2(80.0, 40.0);
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        [from, to],
        4,
    );
    let (_, rest) = places(&mut harness);
    assert_eq!(rest.len(), 5, "{rest:?}");
    let (last, steps) = rest.split_last().expect("a release");
    for step in steps {
        assert!(
            matches!(step, PhotoModeCommand::Area { done: false, .. }),
            "{step:?}"
        );
    }
    let PhotoModeCommand::Area {
        from: a,
        to: b,
        done: true,
        ..
    } = *last
    else {
        panic!("a release: {last:?}");
    };
    assert!(
        near(a, share(photo, from)) && near(b, share(photo, to)),
        "{last:?}"
    );
}

/// A drag that starts inside the fixed area moves it, at its size, with the pointer; one
/// that would take it past the photo's edge holds it inside.
#[test]
fn a_drag_inside_the_fixed_area_moves_it() {
    let photo = photo_rect();
    let mut harness = reading(OperatingSystem::Nix);
    let area = [0.4, 0.4, 0.6, 0.6];
    told_reading(&mut harness, Some(Region::Area(area)), vec![range(area)]);
    harness.state_mut().forget_sent();
    let inside = photo.min + egui::vec2(photo.width() * 0.5, photo.height() * 0.5);
    let to = inside + egui::vec2(60.0, 30.0);
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        [inside, to],
        2,
    );
    let (_, rest) = places(&mut harness);
    let Some(PhotoModeCommand::Area {
        from,
        to: far,
        done: true,
        ..
    }) = rest.last().cloned()
    else {
        panic!("a release: {rest:?}");
    };
    let by = share(photo, to);
    let (dx, dy) = (by[0] - 0.5, by[1] - 0.5);
    let moved = [from[0], from[1], far[0], far[1]];
    let wanted = [area[0] + dx, area[1] + dy, area[2] + dx, area[3] + dy];
    assert!(
        moved.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 2e-3),
        "{moved:?}"
    );
    // Past the edge: held inside, its size kept.
    harness.state_mut().forget_sent();
    let out = photo.right_bottom() + egui::vec2(200.0, 200.0);
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        [inside, out],
        2,
    );
    let (_, rest) = places(&mut harness);
    let Some(PhotoModeCommand::Area { from, to: far, .. }) = rest.last().cloned() else {
        panic!("a release: {rest:?}");
    };
    assert!(far[0] <= 1.0 && far[1] <= 1.0, "{far:?}");
    assert!((far[0] - from[0] - 0.2).abs() < 1e-3 && (far[1] - from[1] - 0.2).abs() < 1e-3);
}

/// A fixed area wider than the photo, as one kept from before a tighter crop, still moves
/// with a drag inside it, its bounds crossed.
#[test]
fn a_fixed_area_wider_than_the_photo_still_moves() {
    let photo = photo_rect();
    let mut harness = reading(OperatingSystem::Nix);
    let area = [-0.1, 0.4, 1.1, 0.6];
    told_reading(&mut harness, Some(Region::Area(area)), vec![range(area)]);
    harness.state_mut().forget_sent();
    let inside = photo.min + egui::vec2(photo.width() * 0.5, photo.height() * 0.5);
    let to = inside + egui::vec2(60.0, 30.0);
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        [inside, to],
        2,
    );
    let (_, rest) = places(&mut harness);
    assert!(
        matches!(rest.last(), Some(PhotoModeCommand::Area { done: true, .. })),
        "a release: {rest:?}"
    );
}

/// The plain scroll over the photo goes to the mode as notches at the pointer, Shift's the
/// coarse step; it moves nothing of the photo, which pans with it in every other mode.
#[test]
fn the_scroll_over_the_photo_goes_to_the_mode() {
    let photo = photo_rect();
    let mut harness = reading(OperatingSystem::Nix);
    // Zoomed in, where the scroll would pan the photo.
    harness.state_mut().shell.zoom.zoomed = zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]);
    harness.run();
    harness.state_mut().forget_sent();
    let zoomed = harness.state().shell.zoom.zoomed;
    let at = photo.center() + egui::vec2(25.0, -15.0);
    harness.hover_at(at);
    harness.run();
    harness.state_mut().forget_sent();
    wheel(&mut harness, 2.0, Modifiers::NONE);
    wheel(&mut harness, -1.0, Modifiers::SHIFT);
    let sent = scrolls(&mut harness);
    let [
        PhotoGesture::Scroll {
            at: Some(first),
            steps: 2,
            size: StepSize::Normal,
        },
        PhotoGesture::Scroll {
            steps: -1,
            size: StepSize::Coarse,
            ..
        },
    ] = sent[..]
    else {
        panic!("two scrolls: {sent:?}");
    };
    assert!(first[0].is_finite());
    assert_eq!(
        harness.state().shell.zoom.zoomed,
        zoomed,
        "the photo did not pan"
    );
}

/// A trackpad's points are made notches as the Tools panel's rows make them, and what is
/// less than a notch waits for the next scroll: 100 points make one, the 0.57 left and
/// 30 more another.
#[test]
fn a_trackpad_s_points_add_up_to_notches() {
    let photo = photo_rect();
    let mut harness = reading(OperatingSystem::Nix);
    harness.hover_at(photo.center());
    harness.run();
    harness.state_mut().forget_sent();
    scroll(&mut harness, MouseWheelUnit::Point, 100.0, Modifiers::NONE);
    let sent = scrolls(&mut harness);
    assert!(
        matches!(sent[..], [PhotoGesture::Scroll { steps: 1, .. }]),
        "{sent:?}"
    );
    scroll(&mut harness, MouseWheelUnit::Point, 30.0, Modifiers::NONE);
    let sent = scrolls(&mut harness);
    assert!(
        matches!(sent[..], [PhotoGesture::Scroll { steps: 1, .. }]),
        "{sent:?}"
    );
    scroll(&mut harness, MouseWheelUnit::Point, 2.0, Modifiers::NONE);
    assert_eq!(scrolls(&mut harness), []);
}

/// Ctrl+scroll (Cmd+scroll on the Mac) still zooms the photo, and goes to the mode as
/// nothing.
#[test]
fn ctrl_scroll_still_zooms() {
    for (os, command) in [
        (OperatingSystem::Nix, Modifiers::CTRL | Modifiers::COMMAND),
        (
            OperatingSystem::Mac,
            Modifiers::MAC_CMD | Modifiers::COMMAND,
        ),
    ] {
        let photo = photo_rect();
        let mut harness = reading(os);
        harness.hover_at(photo.center());
        harness.run();
        harness.state_mut().forget_sent();
        let before = harness.state().shell.zoom.zoomed;
        wheel(&mut harness, 1.0, command);
        assert_ne!(harness.state().shell.zoom.zoomed, before, "{os:?}");
        let (_, rest) = places(&mut harness);
        assert_eq!(rest, [], "{os:?}");
    }
}

/// The scroll over the Viewer round the photo is not the mode's: it goes nowhere.
#[test]
fn the_scroll_round_the_photo_is_not_the_mode_s() {
    let photo = photo_rect();
    let mut harness = reading(OperatingSystem::Nix);
    harness.hover_at(photo.left_center() - egui::vec2(10.0, 0.0));
    harness.run();
    harness.state_mut().forget_sent();
    wheel(&mut harness, 1.0, Modifiers::NONE);
    assert_eq!(scrolls(&mut harness), []);
}

/// A click fixes a point, and ↑ and ↓ then raise and lower the tones there while its mark
/// has the focus, a notch each, Shift the coarse step and Ctrl the fine one, with no place:
/// the fixed one. Before a click the arrows are no one's.
#[test]
fn the_arrows_scroll_the_fixed_place_while_its_mark_has_the_focus() {
    let photo = photo_rect();
    let mut harness = reading(OperatingSystem::Nix);
    harness.key_press(Key::ArrowUp);
    harness.run();
    assert_eq!(scrolls(&mut harness), []);
    let at = photo.center();
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        [at, at],
        1,
    );
    // The session shows the point, its mark; the focus goes to it.
    told_reading(
        &mut harness,
        Some(Region::Point(share(photo, at))),
        vec![pin(share(photo, at))],
    );
    // A screen reader offers its ↑ ↓ too.
    let mark = harness.get_by(|node| node.is_focused()).accesskit_node();
    for action in [Action::Increment, Action::Decrement] {
        assert!(mark.data().supports_action(action), "{action:?}");
    }
    harness.state_mut().forget_sent();
    let (up, down) = (Key::ArrowUp, Key::ArrowDown);
    harness.key_press(up);
    harness.run();
    harness.key_press_modifiers(Modifiers::SHIFT, down);
    harness.run();
    harness.key_press_modifiers(Modifiers::CTRL | Modifiers::COMMAND, up);
    harness.run();
    let sent = scrolls(&mut harness);
    let want = |steps, size| PhotoGesture::Scroll {
        at: None,
        steps,
        size,
    };
    assert_eq!(
        sent,
        [
            want(1, StepSize::Normal),
            want(-1, StepSize::Coarse),
            want(1, StepSize::Fine)
        ]
    );
}

/// Esc turns the mode off, with nothing focused and with its fixed place's mark focused.
#[test]
fn esc_ends_the_mode() {
    let photo = photo_rect();
    let mut harness = reading(OperatingSystem::Nix);
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(offs(&mut harness), 1);
    told(&mut harness, None);
    told_reading(&mut harness, None, Vec::new());
    let at = photo.center();
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        [at, at],
        1,
    );
    told_reading(
        &mut harness,
        Some(Region::Point(share(photo, at))),
        vec![pin(share(photo, at))],
    );
    harness.state_mut().forget_sent();
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(offs(&mut harness), 1);
}

/// While the cursor's mark is drawn at the pointer the system pointer is hidden, over the
/// photo alone; the Viewer round it keeps the arrow, and no mark, no cursor.
#[test]
fn the_system_pointer_is_hidden_where_the_cursor_is_drawn() {
    let photo = photo_rect();
    let mut harness = reading(OperatingSystem::Nix);
    assert_ne!(pointer_at(&mut harness, photo.center()), CursorIcon::None);
    told_reading(&mut harness, None, vec![cursor()]);
    assert_eq!(pointer_at(&mut harness, photo.center()), CursorIcon::None);
    let round = photo.left_center() - egui::vec2(10.0, 0.0);
    assert_ne!(pointer_at(&mut harness, round), CursorIcon::None);
    // Inside the fixed area the move pointer shows, as a press there moves it.
    let area = [0.4, 0.4, 0.6, 0.6];
    told_reading(
        &mut harness,
        Some(Region::Area(area)),
        vec![cursor(), range(area)],
    );
    assert_eq!(pointer_at(&mut harness, photo.center()), CursorIcon::Move);
}

/// A held pans the photo whatever the mode would do: over the photo the system pointer
/// shows, not the cursor or the fixed area's move pointer, and a drag fixes no place.
#[test]
fn a_held_pans_the_photo_not_the_mode() {
    let photo = photo_rect();
    let mut harness = reading(OperatingSystem::Nix);
    let area = [0.4, 0.4, 0.6, 0.6];
    told_reading(
        &mut harness,
        Some(Region::Area(area)),
        vec![cursor(), range(area)],
    );
    harness.state_mut().forget_sent();
    harness.key_down(Key::A);
    harness.run();
    let off_area = photo.lerp_inside(egui::vec2(0.2, 0.2));
    for at in [photo.center(), off_area] {
        let shown = pointer_at(&mut harness, at);
        assert!(
            !matches!(shown, CursorIcon::None | CursorIcon::Move),
            "{shown:?}"
        );
    }
    let to = off_area + egui::vec2(40.0, 30.0);
    drag(
        &mut harness,
        PointerButton::Primary,
        Modifiers::NONE,
        [off_area, to],
        3,
    );
    harness.key_up(Key::A);
    harness.run();
    let (_, fixed) = places(&mut harness);
    assert_eq!(fixed, [], "no place fixed while A is held");
}

/// With another photo mode on, Straighten, a scroll over the photo is never the reading
/// mode's.
#[test]
fn the_scroll_with_another_photo_mode_on_is_not_the_reading_mode_s() {
    let photo = photo_rect();
    let mut harness = live(OperatingSystem::Nix, Mode::Standard);
    told_on(&mut harness);
    harness.state_mut().forget_sent();
    harness.hover_at(photo.center());
    harness.run();
    wheel(&mut harness, 2.0, Modifiers::NONE);
    let sent = picker_commands(&mut harness);
    assert!(
        !(sent.iter()).any(|command| matches!(
            command,
            PhotoModeCommand::Gesture {
                gesture: PhotoGesture::Scroll { .. },
                ..
            } | PhotoModeCommand::Pointer { .. }
        )),
        "{sent:?}"
    );
}

/// What the mode reads at its fixed place reaches the Tone equalizer's graph: a point's
/// zone alone, an area's with its darkest to brightest, none where nothing was read.
#[test]
fn the_zone_read_at_the_fixed_place_reaches_the_graph() {
    let photo = photo_rect();
    let mut harness = reading(OperatingSystem::Nix);
    let zone = |harness: &Harness<'_, Bench>| harness.state().mirror.photo_modes.zone();
    assert_eq!(zone(&harness), None);
    let area = [0.2, 0.2, 0.4, 0.4];
    let place = |region, stats| PlaceReading { region, stats };
    told_places(
        &mut harness,
        Some(place(Region::Area(area), None)),
        vec![range(area)],
    );
    assert_eq!(zone(&harness), None, "placed, not yet read");
    let stats = |min, mean, max| Some(apertrust_engine::session::PlaceStats { mean, min, max });
    told_places(
        &mut harness,
        Some(place(Region::Area(area), stats(-5.0, -3.0, -1.0))),
        vec![range(area)],
    );
    let read = zone(&harness).expect("an area read");
    assert_eq!((read.zone, read.span), (-3.0, Some([-5.0, -1.0])));
    let at = share(photo, photo.center());
    told_places(
        &mut harness,
        Some(place(Region::Point(at), stats(-4.0, -4.0, -4.0))),
        vec![pin(at)],
    );
    let read = zone(&harness).expect("a point read");
    assert_eq!((read.zone, read.span), (-4.0, None));
}

/// The bench with the photo live, the Tone equalizer's −4 EV band raised by a stop, its
/// section open on Tones shown as the graph in a window tall enough for its page, and its
/// controls as the session reports them.
fn graphed() -> (Harness<'static, Bench>, apertrust_tools::Controls) {
    let mut harness = bench_in(
        OperatingSystem::Nix,
        &Settings::default(),
        egui::vec2(1200.0, 3000.0),
        1.0,
    );
    harness.state().open_sized(EXTENT);
    harness.state().frame_shown(EXTENT);
    let through = harness.state().record.count();
    let mut values = Values {
        extent: EXTENT,
        ..photo_values(0.0, through)
    };
    let state = (values.tools.iter_mut())
        .find(|state| state.tool == "tone_equalizer")
        .expect("the Tone equalizer among the tools");
    for control in &mut state.controls {
        if control.control == "ev_minus_4" {
            control.value = ControlValue::Number(1.0);
        }
    }
    let controls = crate::mirror::pending::values(state);
    harness.state().queue(Event::Values(values));
    let shell = &mut harness.state_mut().shell;
    shell.set_section_open("tone_equalizer", true);
    harness.run();
    harness
        .get_by_role_and_label(Role::RadioButton, "Show as Graph")
        .click();
    harness.run();
    harness.run();
    (harness, controls)
}

/// What the Tone equalizer's readout `readout` reads at the zone `zone` for `controls`.
fn read_at(controls: &apertrust_tools::Controls, readout: &str, zone: f32) -> f32 {
    use apertrust_tools::processing::tone_equalizer::ToneEqualizer;
    let stats = apertrust_engine::session::PlaceStats {
        mean: zone,
        min: zone,
        max: zone,
    };
    let image = ImageContext::full(EXTENT[0], EXTENT[1]);
    let read = ToneEqualizer.readout(readout, controls, &image, Some(&stats));
    read.and_then(|read| read.value).expect("a number")
}

/// The pointer over the Tone equalizer's graph reads the zone under it onto the line: Zone
/// the exposure there and Change the curve's correction at it, whether or not Adjust on
/// the photo is on; off the graph the line shows the mode's reading again, a dash with
/// none.
#[test]
fn the_pointer_over_the_graph_reads_zone_and_change() {
    let (mut harness, controls) = graphed();
    let change = read_at(&controls, "change", -4.0);
    assert!(change > 0.0, "the raised band's correction: {change}");
    let changed = format!("Change {change:.2} EV");

    // The mode off: a dash off the graph, the zone under the pointer on it.
    harness.get_by_label("Zone –");
    harness.get_by_label("Change –");
    let node = harness.get_by_role_and_label(Role::Slider, "−4 EV, mid-tones");
    node.hover();
    harness.run();
    harness.get_by_label("Zone −4.0 EV");
    harness.get_by_label(&changed);
    harness
        .get_by_role_and_label(Role::Slider, "Curve smoothing")
        .hover();
    harness.run();
    harness.get_by_label("Zone –");
    harness.get_by_label("Change –");

    // The mode on, its reading −6.3 EV: shown off the graph, the graph's zone on it.
    let readout = |id, value| ReadoutState {
        id,
        readout: Some(Readout {
            text: "ev",
            value: Some(value),
            swatch: None,
        }),
    };
    let through = harness.state().record.count();
    let reading = ModeReading {
        through,
        pointer: None,
        fixed: None,
        readouts: vec![readout("zone", -6.3), readout("change", 0.0)],
    };
    let on = Some(PhotoModeOn {
        mode: ADJUST_ON_THE_PHOTO,
        kind: PhotoModeKind::Adjust,
        marks: Vec::new(),
        reading: Some(reading),
    });
    harness.state().queue(Event::PhotoMode { through, on });
    harness.run();
    harness.get_by_label("Zone −6.3 EV");
    harness
        .get_by_role_and_label(Role::Slider, "−4 EV, mid-tones")
        .hover();
    harness.run();
    harness.get_by_label("Zone −4.0 EV");
    harness.get_by_label(&changed);
}
