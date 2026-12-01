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

//! The zoomed photo: panning, pinches, the wheel, the pointer, the marks and the view while it
//! renders.

use super::*;
use crate::testing::actions::registry;

/// The fitted frame of [`ZOOM_ROOM`], the whole photo at 40%.
const FITTED: FramePlace = FramePlace {
    scale: 0.4,
    origin: [0, 0],
    extent: [6000, 4000],
};

/// The photo area as `App::viewer` moves and zooms it, at twice the scale: 1200 × 800
/// points, [`ZOOM_ROOM`]'s room, at (50, 50) in the slot [`PAN_SLOT`], the zoom kept in
/// the state, its gesture, its clock ([`wait`]) and whether a picker is on in the
/// context's data, and the
/// slot's right-clicks over it counted, as the photo's menu takes them. Under the slot,
/// a Tools panel's row that takes the wheel ([`PAN_ROW`]), its value in the data too.
fn panning(zoomed: zoom::Zoomed) -> Harness<'static, zoom::Zoomed> {
    let clock = Instant::now();
    Harness::builder()
        .with_size(egui::vec2(1300.0, 940.0))
        .with_pixels_per_point(2.0)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            move |ui, zoomed: &mut zoom::Zoomed| {
                popup::show(ui.ctx());
                let picker = ui.ctx().data(|d| d.get_temp::<bool>(PICKER_ON));
                let drags = !picker.unwrap_or(false);
                *zoomed = pan_photo(ui, PAN_AREA, *zoomed, &ZOOM_ROOM, drags);
                let slot = ui.interact(PAN_SLOT, egui::Id::NULL.with("slot"), egui::Sense::click());
                if slot.secondary_clicked() {
                    ui.ctx()
                        .data_mut(|d| *d.get_temp_mut_or(egui::Id::NULL.with("menus"), 0) += 1);
                }
                // A picker on takes the photo's clicks and drags, as its marks do.
                let kept = |name| egui::Id::NULL.with(name);
                if !drags {
                    ui.interact(PAN_AREA, kept("picker"), egui::Sense::click_and_drag());
                }
                let mut gesture: zoom::Gesture = ui
                    .ctx()
                    .data(|d| d.get_temp(kept("gesture")))
                    .unwrap_or_default();
                // The harness's own clock, which a test moves on.
                let elapsed: Duration = ui
                    .ctx()
                    .data(|d| d.get_temp(kept("clock")))
                    .unwrap_or_default();
                let now = clock + elapsed;
                let room = &ZOOM_ROOM;
                *zoomed = zoom_photo(ui, PAN_SLOT, PAN_AREA, *zoomed, room, &mut gesture, now);
                ui.ctx()
                    .data_mut(|d| d.insert_temp(kept("gesture"), gesture));
                let builder = egui::UiBuilder::new().max_rect(PAN_ROW);
                let action = ui.scope_builder(builder, |ui| {
                    components::SliderRow::new("Exposure", row_value(ui.ctx()), -4.0..=4.0)
                        .step(0.1)
                        .wheel(components::Wheel::Pointer)
                        .show(ui)
                });
                if let Some(components::SliderAction::Set { value, .. }) = action.inner {
                    ui.ctx().data_mut(|d| d.insert_temp(kept("row"), value));
                }
            },
            zoomed,
        )
}

/// The slot round the photo area of [`panning`], and the row under it.
const PAN_SLOT: egui::Rect = egui::Rect {
    min: egui::pos2(0.0, 0.0),
    max: egui::pos2(1300.0, 900.0),
};
const PAN_ROW: egui::Rect = egui::Rect {
    min: egui::pos2(50.0, 905.0),
    max: egui::pos2(450.0, 935.0),
};

/// Moves [`panning`]'s clock on by `by`.
fn wait(harness: &mut Harness<'_, zoom::Zoomed>, by: Duration) {
    let clock = egui::Id::NULL.with("clock");
    harness
        .ctx
        .data_mut(|d| *d.get_temp_mut_or_default::<Duration>(clock) += by);
}

/// The value of [`panning`]'s row.
fn row_value(ctx: &egui::Context) -> f64 {
    ctx.data(|d| d.get_temp(egui::Id::NULL.with("row")))
        .unwrap_or(0.0)
}

#[test]
fn a_zoomed_photo_keeps_its_right_click() {
    let mut harness = panning(zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]));
    harness.hover_at(PAN_AREA.center());
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: PAN_AREA.center(),
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    harness.run();
    let menus = harness
        .ctx
        .data(|d| d.get_temp::<i32>(egui::Id::NULL.with("menus")));
    assert_eq!(menus, Some(1));
    // And a drag still moves the photo.
    drag(&mut harness, egui::vec2(100.0, 0.0));
    assert!(harness.state().centre[0] < 0.5);
}

const PAN_AREA: egui::Rect = egui::Rect {
    min: egui::pos2(50.0, 50.0),
    max: egui::pos2(1250.0, 850.0),
};

/// A turn of the mouse wheel by `delta` points, down positive, with `modifiers`, over
/// the area's middle.
fn scroll(harness: &mut Harness<'_, zoom::Zoomed>, delta: egui::Vec2, modifiers: Modifiers) {
    let unit = egui::MouseWheelUnit::Point;
    wheel_at(harness, PAN_AREA.center(), unit, delta, modifiers);
}

/// A turn of the mouse wheel at `at` by `delta` in `unit`s, down positive, with
/// `modifiers`, and the frames egui spreads it over.
fn wheel_at(
    harness: &mut Harness<'_, zoom::Zoomed>,
    at: egui::Pos2,
    unit: egui::MouseWheelUnit,
    delta: egui::Vec2,
    modifiers: Modifiers,
) {
    harness.hover_at(at);
    harness.run();
    harness.event_modifiers(
        egui::Event::MouseWheel {
            unit,
            delta,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers,
        },
        modifiers,
    );
    harness.run_steps(12);
}

/// Ctrl as Windows and Linux hold it, the command modifier too.
const CTRL: Modifiers = Modifiers {
    ctrl: true,
    command: true,
    ..Modifiers::NONE
};

/// The photo's point under `at` where `zoomed` shows it in [`panning`]'s area, 0 to 1
/// across it.
fn under(zoomed: &zoom::Zoomed, at: egui::Pos2) -> [f32; 2] {
    let placed = ZOOM_ROOM.place(zoomed);
    let d = (at - PAN_AREA.center()) * 2.0;
    let shown = placed.shown as f32;
    [0, 1].map(|axis| placed.centre[axis] + d[axis] / (ZOOM_ROOM.extent[axis] as f32 * shown))
}

/// Whether the photo's point under `at` is the same, within a physical pixel, at
/// `before` and at `after`.
fn kept_under(before: &zoom::Zoomed, after: &zoom::Zoomed, at: egui::Pos2) -> bool {
    let pixel =
        |axis: usize| 1.0 / (ZOOM_ROOM.extent[axis] as f32 * ZOOM_ROOM.place(after).shown as f32);
    let (was, is) = (under(before, at), under(after, at));
    (0..2).all(|axis| (was[axis] - is[axis]).abs() < pixel(axis))
}

/// A click of `button` at `at`.
fn press_at(harness: &mut Harness<'_, zoom::Zoomed>, at: egui::Pos2, button: egui::PointerButton) {
    harness.hover_at(at);
    harness.run();
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    harness.run();
}

/// A point of the photo area off its middle, where a zoom about it moves the centre.
const OFF_MIDDLE: egui::Pos2 = egui::pos2(850.0, 300.0);

#[test]
fn ctrl_scroll_over_the_photo_zooms_and_never_reaches_a_row() {
    let line = egui::MouseWheelUnit::Line;
    let up = egui::vec2(0.0, 1.0);
    let mut harness = panning(zoom::Zoomed::FIT);
    // A notch up at Fit, 40%: 44%, about the pointer.
    wheel_at(&mut harness, OFF_MIDDLE, line, up, CTRL);
    let notched = *harness.state();
    assert_eq!(notched.scale, zoom::Scale::Factor(0.4 * 1.1));
    assert!(
        kept_under(&zoom::Zoomed::FIT, &notched, OFF_MIDDLE),
        "{notched:?}"
    );
    assert_eq!(row_value(&harness.ctx), 0.0);
    // A notch down then up in one frame: to Fit, then 44%, in the order they came.
    let mut batched = panning(zoom::Zoomed::FIT);
    batched.hover_at(OFF_MIDDLE);
    batched.run();
    let notch = |up: f32| egui::Event::MouseWheel {
        unit: line,
        delta: egui::vec2(0.0, up),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: CTRL,
    };
    batched.input_mut().events.extend([notch(-1.0), notch(1.0)]);
    batched.run();
    assert_eq!(batched.state().scale, zoom::Scale::Factor(0.4 * 1.1));
    // Nine more stop on 100%, which reads so.
    for _ in 0..9 {
        wheel_at(&mut harness, OFF_MIDDLE, line, up, CTRL);
    }
    assert_eq!(harness.state().scale, zoom::Scale::Factor(1.0));
    assert_eq!(harness.state().label(), Zoom::Percent(100.0));
    // Over the surround it zooms about the pointer too, the edges then keeping the
    // photo in place.
    wheel_at(&mut harness, egui::pos2(20.0, 450.0), line, -up, CTRL);
    assert!(harness.state().scale != zoom::Scale::Factor(1.0));
    // Down to Fit, never past it.
    for _ in 0..12 {
        wheel_at(&mut harness, OFF_MIDDLE, line, -up, CTRL);
    }
    assert_eq!(*harness.state(), zoom::Zoomed::FIT);
    // Over the row, the row's, never the photo's.
    wheel_at(&mut harness, PAN_ROW.center(), line, up, CTRL);
    assert_eq!(*harness.state(), zoom::Zoomed::FIT);
    assert!(row_value(&harness.ctx) > 0.0);
}

#[test]
fn a_pinch_zooms_about_its_centre() {
    let mut harness = panning(zoom::Zoomed::FIT);
    harness.hover_at(OFF_MIDDLE);
    harness.run();
    harness.event(egui::Event::Zoom(1.5));
    harness.run();
    let pinched = *harness.state();
    let shown = ZOOM_ROOM.place(&pinched).shown as f32;
    assert!((shown - 0.6).abs() < 1e-5, "{pinched:?}");
    assert!(
        kept_under(&zoom::Zoomed::FIT, &pinched, OFF_MIDDLE),
        "{pinched:?}"
    );
    // On within 4% of 100%: it rests there, and moves on past it.
    harness.event(egui::Event::Zoom(1.0 / 0.6 * 1.03));
    harness.run();
    assert_eq!(harness.state().scale, zoom::Scale::Factor(1.0));
    harness.event(egui::Event::Zoom(1.05));
    harness.run();
    let on = ZOOM_ROOM.place(harness.state()).shown;
    assert!((on - 1.03 * 1.05).abs() < 1e-4, "{on}");
    // Back to rest on it at 98%; a pinch after a pause starts again from 100%.
    harness.event(egui::Event::Zoom(0.98 / (1.03 * 1.05)));
    harness.run();
    assert_eq!(harness.state().scale, zoom::Scale::Factor(1.0));
    wait(&mut harness, zoom::Gesture::IDLE * 2);
    harness.event(egui::Event::Zoom(1.05));
    harness.run();
    let again = ZOOM_ROOM.place(harness.state()).shown;
    assert!((again - 1.05).abs() < 1e-4, "{again}");
    // Out, it stops at Fit.
    harness.event(egui::Event::Zoom(0.1));
    harness.run();
    assert_eq!(*harness.state(), zoom::Zoomed::FIT);
}

#[test]
fn a_touch_screen_pinch_zooms_about_its_centre_and_never_pans() {
    // At 100%, two fingers either side of a point spread from 200 to 300 points apart,
    // the first one moving the pointer as egui-winit has it: 150%, the point kept. Across
    // and down, where the first finger leaves the slot for the row under it.
    let low = egui::pos2(650.0, 780.0);
    for (centre, first_way) in [(OFF_MIDDLE, egui::vec2(-1.0, 0.0)), (low, egui::Vec2::Y)] {
        let hundred = zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]);
        let mut harness = panning(hundred);
        let touch = |finger: u64, phase, pos| egui::Event::Touch {
            device_id: egui::TouchDeviceId(0),
            id: egui::TouchId(finger),
            phase,
            pos,
            force: None,
        };
        let (start, move_) = (egui::TouchPhase::Start, egui::TouchPhase::Move);
        let apart = |by: f32| [centre + first_way * by, centre - first_way * by];
        // Each frame's events together, as egui-winit hands them over.
        let mut frame = |events: Vec<egui::Event>| {
            harness.input_mut().events.extend(events);
            harness.step();
        };
        let [first, second] = apart(100.0);
        let press = egui::Event::PointerButton {
            pos: first,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        };
        frame(vec![
            egui::Event::PointerMoved(first),
            press,
            touch(0, start, first),
            touch(1, start, second),
        ]);
        frame(Vec::new());
        for by in [110.0, 125.0, 150.0] {
            let [first, second] = apart(by);
            frame(vec![
                egui::Event::PointerMoved(first),
                touch(0, move_, first),
                touch(1, move_, second),
            ]);
        }
        let pinched = *harness.state();
        let shown = ZOOM_ROOM.place(&pinched).shown as f32;
        assert!((shown - 1.5).abs() < 1e-4, "{centre:?}: {pinched:?}");
        assert!(
            kept_under(&hundred, &pinched, centre),
            "{centre:?}: {pinched:?}"
        );
    }
}

#[test]
fn a_windows_touchpad_pinch_arrives_as_ctrl_wheel_and_zooms() {
    // Parts of a line, each a smooth step of the zoom, never a notch of 1.1.
    let mut harness = panning(zoom::Zoomed::FIT);
    let line = egui::MouseWheelUnit::Line;
    for _ in 0..4 {
        wheel_at(&mut harness, OFF_MIDDLE, line, egui::vec2(0.0, 0.25), CTRL);
    }
    let pinched = *harness.state();
    let shown = ZOOM_ROOM.place(&pinched).shown as f32;
    let expected = 0.4 * (4.0 * 0.25 * 40.0 / 200.0_f32).exp();
    assert!((shown - expected).abs() < 1e-4, "{shown} {expected}");
    assert!(
        kept_under(&zoom::Zoomed::FIT, &pinched, OFF_MIDDLE),
        "{pinched:?}"
    );
}

#[test]
fn the_slider_popup_keeps_the_wheel_over_the_photo() {
    // The slider popup is one of the popup service's; any of them open keeps the
    // wheel, and the pinch, from the photo.
    let mut harness = panning(zoom::Zoomed::FIT);
    let item = popup::Item::new("a", "Alpha");
    let anchor = egui::Rect::from_min_size(PAN_ROW.min, egui::vec2(100.0, 20.0));
    let request = popup::Request::dropdown(anchor, "Mode", vec![item]);
    popup::open(&harness.ctx, egui::Id::unique("dropdown"), request);
    harness.run();
    let line = egui::MouseWheelUnit::Line;
    wheel_at(&mut harness, OFF_MIDDLE, line, egui::vec2(0.0, 1.0), CTRL);
    harness.event(egui::Event::Zoom(1.5));
    harness.run();
    assert!(popup::any_open(&harness.ctx));
    assert_eq!(*harness.state(), zoom::Zoomed::FIT);
}

#[test]
fn a_click_or_double_click_on_the_photo_zooms_nothing() {
    for zoomed in [
        zoom::Zoomed::FIT,
        zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]),
    ] {
        let mut harness = panning(zoomed);
        press_at(&mut harness, OFF_MIDDLE, egui::PointerButton::Primary);
        press_at(&mut harness, OFF_MIDDLE, egui::PointerButton::Primary);
        assert_eq!(*harness.state(), zoomed);
    }
}

#[test]
fn middle_click_cycles_100_200_and_fit_at_the_pointer() {
    let mut harness = panning(zoom::Zoomed::FIT);
    let middle = egui::PointerButton::Middle;
    press_at(&mut harness, OFF_MIDDLE, middle);
    let hundred = *harness.state();
    assert_eq!(hundred.scale, zoom::Scale::Factor(1.0));
    assert!(
        kept_under(&zoom::Zoomed::FIT, &hundred, OFF_MIDDLE),
        "{hundred:?}"
    );
    press_at(&mut harness, OFF_MIDDLE, middle);
    let two = *harness.state();
    assert_eq!(two.scale, zoom::Scale::Factor(2.0));
    assert!(kept_under(&hundred, &two, OFF_MIDDLE), "{two:?}");
    press_at(&mut harness, OFF_MIDDLE, middle);
    assert_eq!(*harness.state(), zoom::Zoomed::FIT);
    // On the surround, nothing.
    press_at(&mut harness, egui::pos2(20.0, 450.0), middle);
    assert_eq!(*harness.state(), zoom::Zoomed::FIT);
    // A picker on keeps the primary button, never the middle one.
    harness.ctx.data_mut(|d| d.insert_temp(PICKER_ON, true));
    press_at(&mut harness, OFF_MIDDLE, middle);
    assert_eq!(harness.state().scale, zoom::Scale::Factor(1.0));
}

/// A drag with the primary button from the area's middle by `by` points.
fn drag(harness: &mut Harness<'_, zoom::Zoomed>, by: egui::Vec2) {
    let from = PAN_AREA.center();
    harness.hover_at(from);
    harness.drag_at(from);
    harness.run();
    harness.hover_at(from + by);
    harness.run();
    harness.drop_at(from + by);
    harness.run();
}

#[test]
fn scrolling_and_dragging_at_fit_do_nothing() {
    for fitted in [zoom::Zoomed::FIT, zoomed_to(zoom::Scale::Small, [0.5, 0.5])] {
        let mut harness = panning(fitted);
        scroll(&mut harness, egui::vec2(0.0, 40.0), Modifiers::NONE);
        drag(&mut harness, egui::vec2(120.0, 80.0));
        assert_eq!(*harness.state(), fitted);
    }
    // At 100% a scroll down shows more of the top, a drag right more of the left.
    let mut harness = panning(zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]));
    scroll(&mut harness, egui::vec2(0.0, 40.0), Modifiers::NONE);
    let [x, y] = harness.state().centre;
    assert_eq!(x, 0.5);
    assert!((y - (0.5 - 80.0 / 4000.0)).abs() < 1e-4, "{y}");
    drag(&mut harness, egui::vec2(120.0, 0.0));
    let [x, _] = harness.state().centre;
    assert!((x - (0.5 - 240.0 / 6000.0)).abs() < 1e-4, "{x}");
    // Shift turns the wheel sideways, once: egui's own turn, not doubled.
    let mut harness = panning(zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]));
    scroll(&mut harness, egui::vec2(0.0, 40.0), Modifiers::SHIFT);
    let [x, y] = harness.state().centre;
    assert_eq!(y, 0.5);
    assert!((x - (0.5 - 80.0 / 6000.0)).abs() < 1e-4, "{x}");
}

#[test]
fn the_cursor_is_a_hand_over_a_zoomed_photo() {
    let cursor = |harness: &Harness<'_, zoom::Zoomed>| harness.output().platform_output.cursor_icon;
    let mut harness = panning(zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]));
    harness.hover_at(PAN_AREA.center());
    harness.run();
    assert_eq!(cursor(&harness), egui::CursorIcon::Grab);
    harness.drag_at(PAN_AREA.center());
    harness.run();
    harness.hover_at(PAN_AREA.center() + egui::vec2(20.0, 0.0));
    harness.run();
    assert_eq!(cursor(&harness), egui::CursorIcon::Grabbing);
    // At Fit and Small, the arrow.
    for fitted in [zoom::Zoomed::FIT, zoomed_to(zoom::Scale::Small, [0.5, 0.5])] {
        let mut harness = panning(fitted);
        harness.hover_at(PAN_AREA.center());
        harness.run();
        assert_eq!(cursor(&harness), egui::CursorIcon::Default);
    }
}

/// What the cursors' harness keeps: the zoom, the cursor mode, and whether a picker is
/// on, which takes the photo.
struct Pointing {
    zoomed: zoom::Zoomed,
    mode: cursors::Mode,
    picker: bool,
}

/// The photo area as `App::viewer` pans it for the cursor acting (decision 104;
/// `docs/cursors.md`, On the photo): [`PAN_AREA`] at `zoomed` in [`ZOOM_ROOM`], `chosen`
/// chosen, a picker cursor as its picker turns on.
fn pointing(zoomed: zoom::Zoomed, chosen: cursors::Cursor) -> Harness<'static, Pointing> {
    let mut mode = cursors::Mode::new();
    mode.choose(chosen);
    if chosen == SPOT {
        mode.follow(Some(SPOT_PICKER), Some(1), None);
    }
    Harness::builder()
        .with_size(egui::vec2(1300.0, 940.0))
        .with_pixels_per_point(2.0)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, pointing: &mut Pointing| {
                let press = pointing.mode.press(pointing.picker);
                let drags = matches!(press, cursors::Press::Pan);
                let room = &ZOOM_ROOM;
                pointing.zoomed = pan_photo(ui, PAN_AREA, pointing.zoomed, room, drags);
            },
            Pointing {
                zoomed,
                mode,
                picker: chosen == SPOT,
            },
        )
}

/// Pan's drag pans a zoomed photo as the built drag does; Select's never does; with A
/// held, which borrows Pan, Select's and a picker cursor's drags pan, over a picker on
/// too; a picker on takes the photo from every cursor otherwise.
#[test]
fn only_pan_and_a_held_pan_by_a_drag() {
    let hundred = zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]);
    let drag_on = |harness: &mut Harness<'_, Pointing>| {
        let from = PAN_AREA.center();
        harness.hover_at(from);
        harness.drag_at(from);
        harness.run();
        harness.hover_at(from + egui::vec2(120.0, 0.0));
        harness.run();
        harness.drop_at(from + egui::vec2(120.0, 0.0));
        harness.run();
    };
    // The cursor chosen, A held, a picker on; whether the drag pans.
    let cases = [
        (cursors::Cursor::SELECT, false, false, false),
        (cursors::Cursor::SELECT, true, false, true),
        (cursors::Cursor::PAN, false, false, true),
        (cursors::Cursor::SELECT, false, true, false),
        (SPOT, false, true, false),
        (SPOT, true, true, true),
    ];
    for (chosen, held, picker, pans) in cases {
        let mut harness = pointing(hundred, chosen);
        harness.state_mut().mode.hold_pan(held);
        harness.state_mut().picker = picker;
        harness.run();
        drag_on(&mut harness);
        let state = harness.state();
        let moved = state.zoomed != hundred;
        assert_eq!(moved, pans, "{chosen:?}, A held {held}, picker {picker}");
        // A held gives the picker cursor back as it is let go.
        assert_eq!(state.mode.chosen(), chosen);
    }
}

#[test]
fn a_zoom_draws_on_the_frame_of_its_input() {
    // 400% chosen at Fit: before the session's frame for it, the fitted frame, enlarged
    // smoothly about the view's centre, covers the whole area at once.
    let zoomed = zoom::Zoomed::FIT
        .step(zoom::ZoomStep::To(zoom::Scale::Factor(4.0)), &ZOOM_ROOM)
        .expect("400%");
    let placement = ZOOM_ROOM.place(&zoomed);
    let (under, shown) = photo_layers(&FITTED, None, &placement);
    assert_eq!(under, None);
    assert_eq!(shown.filter, viewport::Filter::Smooth);
    assert_eq!(shown.scale, [10.0, 10.0]);
    let area = area_size(&placement, ZOOM_ROOM.bounds);
    assert_eq!(area, egui::vec2(2400.0, 1600.0));
    let [across, down] = covered(&shown, [2400, 1600]);
    assert!(across.start <= 0.0 && across.end >= area.x, "{across:?}");
    assert!(down.start <= 0.0 && down.end >= area.y, "{down:?}");
    // Its middle frame pixel under the area's middle.
    let middle = [0, 1].map(|axis| shown.source[axis] + area[axis] / 2.0 / shown.scale[axis]);
    assert_eq!(middle, [1200.0, 800.0]);
    // The session's frame for it, the detail at 100%, then in squares, from 200%.
    let detail = FramePlace {
        scale: 1.0,
        origin: [2700, 1800],
        extent: [6000, 4000],
    };
    let (under, shown) = photo_layers(&detail, Some([2400, 1600]), &placement);
    assert_eq!(shown.filter, viewport::Filter::Nearest);
    assert_eq!(
        under.map(|under| under.filter),
        Some(viewport::Filter::Smooth)
    );
}

/// Through a real session: while Exposure is dragged at 100% upstream of the tone
/// equalizer's round, the frame of each change is the fitted one, the detail pending
/// (decision 99), and the Viewer draws it scaled up smoothly over the whole photo area,
/// where the detail would be, its values under the cursor blank, with no Rendering… for
/// the drag; the drag's end brings the detail, drawn pixel for pixel.
#[test]
fn an_upstream_drag_draws_the_fitted_frame_enlarged_while_the_detail_is_pending() {
    use crate::testing::mirror::{Live, scratch};
    use apertrust_engine::session::Command;
    use apertrust_engine::view::{View, ViewScale, place};
    use apertrust_tools::ControlValue;

    let Some(mut live) = Live::start() else {
        return;
    };
    let folder = scratch("zoom-drag");
    live.open(&folder.join("drag.ARW"));
    live.until_live();
    let set = |tool: &str, control: &str, value: f32, done: bool| Command::SetControl {
        tool: tool.to_owned(),
        control: control.to_owned(),
        value: ControlValue::Number(value),
        done,
    };
    let answered =
        |sent: u64| move |m: &Mirror| m.frame.as_ref().is_some_and(|f| f.through >= sent);
    let on = live.session.send(set("toneequal", "blending", 10.0, true));
    live.until(answered(on));
    let view = View {
        scale: ViewScale::Factor(1.0),
        centre: [0.4, 0.6],
    };
    let viewed = live.session.send(Command::View(view));
    live.until(answered(viewed));
    let bounds = (64, 48);
    let mut sent = Some((viewed, Instant::now(), view));

    let drag = live.session.send(set("exposure", "exposure", 1.2, false));
    live.until(answered(drag));
    let frame = live.mirror.frame.clone().expect("the drag's frame");
    assert!(frame.detail_pending && frame.overview.is_none());
    let placement = place(frame.place.extent, bounds, &view);
    let (under, shown) = photo_layers(&frame.place, None, &placement);
    assert_eq!(under, None);
    assert_eq!(shown.filter, viewport::Filter::Smooth);
    let area = area_size(&placement, bounds);
    let [across, down] = covered(&shown, [frame.width, frame.height]);
    assert!(across.start <= 0.0 && across.end >= area.x, "{across:?}");
    assert!(down.start <= 0.0 && down.end >= area.y, "{down:?}");
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, area);
    let pixel = viewport::frame_pixel(
        &frame.place,
        [frame.width, frame.height],
        &placement,
        rect,
        1.0,
        rect.center(),
    );
    assert_eq!(pixel, None, "a scaled guess");
    // No Rendering…, a second on: the drag sends no view, and the view sent is told.
    let later = Instant::now() + mirror::RENDERING_AFTER;
    let told = (live.mirror.view.as_ref()).map(|told| (told.through, told.placement));
    let room = zoom::Room {
        extent: frame.place.extent,
        bounds,
    };
    assert_eq!(
        view_rendering(&mut sent, told, Some(&room), later),
        (false, None)
    );
    assert!(!live.mirror.rendering(later));

    // The drag's end: the detail, pixel for pixel.
    let end = live.session.send(set("exposure", "exposure", 1.2, true));
    live.until(|m| answered(end)(m) && m.frame.as_ref().is_some_and(|f| !f.detail_pending));
    let frame = live.mirror.frame.clone().expect("the detail");
    assert_eq!(frame.place.scale, 1.0);
    let (_, shown) = photo_layers(&frame.place, None, &placement);
    assert_eq!(shown.filter, viewport::Filter::Exact);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_pan_never_shows_the_surround_inside_an_overflowing_axis() {
    // At 100%, the detail of the view's centre with its overview, panned step by step
    // to each edge: the overview always covers the whole area, the detail where it
    // reaches.
    let mut zoomed = zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]);
    let detail = FramePlace {
        scale: 1.0,
        origin: [1800, 1200],
        extent: [6000, 4000],
    };
    let steps = [
        egui::vec2(700.0, 0.0),
        egui::vec2(-1500.0, 300.0),
        egui::vec2(-3000.0, -3000.0),
        egui::vec2(5000.0, 5000.0),
    ];
    for step in steps {
        for _ in 0..4 {
            zoomed = zoomed.panned(step, &ZOOM_ROOM);
            let placement = ZOOM_ROOM.place(&zoomed);
            let area = area_size(&placement, ZOOM_ROOM.bounds);
            let (under, _) = photo_layers(&detail, Some([2400, 1600]), &placement);
            let under = under.expect("the overview");
            let [across, down] = covered(&under, [2400, 1600]);
            let close = |a: f32, b: f32| (a - b).abs() < 1e-2;
            assert!(
                across.start <= 0.0 || close(across.start, 0.0),
                "{zoomed:?}"
            );
            assert!(down.start <= 0.0 || close(down.start, 0.0), "{zoomed:?}");
            assert!(
                across.end >= area.x || close(across.end, area.x),
                "{zoomed:?}"
            );
            assert!(down.end >= area.y || close(down.end, area.y), "{zoomed:?}");
        }
    }
}

#[test]
fn a_resize_at_200_keeps_the_centre() {
    let zoomed = zoomed_to(zoom::Scale::Factor(2.0), [0.3, 0.6]);
    for bounds in [(2400, 1600), (3000, 1800), (1200, 900)] {
        let room = zoom::Room {
            extent: [6000, 4000],
            bounds,
        };
        let placement = room.place(&zoomed);
        assert_eq!(placement.shown, 2.0, "{bounds:?}");
        assert_eq!(placement.centre, [0.3, 0.6], "{bounds:?}");
        let area = area_size(&placement, bounds);
        assert_eq!(area, egui::vec2(bounds.0 as f32, bounds.1 as f32));
    }
    // A centre near the edge is kept inside it again as the room grows.
    let near = zoomed_to(zoom::Scale::Factor(2.0), [0.05, 0.6]);
    let wide = zoom::Room {
        extent: [6000, 4000],
        bounds: (3000, 1800),
    };
    assert_eq!(wide.place(&near).centre[0], 3000.0 / (2.0 * 6000.0 * 2.0));
}

/// Runs `id` on `shell` as its key would, the photo live.
fn run_live(shell: &mut Shell, ctx: &egui::Context, id: ActionId) {
    let state = shell.state(ctx, true, false);
    shell.run(id, &state, ctx, &[]);
}

const PANS: [ActionId; 8] = [
    ActionId::PAN_LEFT,
    ActionId::PAN_RIGHT,
    ActionId::PAN_UP,
    ActionId::PAN_DOWN,
    ActionId::PAN_PAGE_LEFT,
    ActionId::PAN_PAGE_RIGHT,
    ActionId::PAN_PAGE_UP,
    ActionId::PAN_PAGE_DOWN,
];

#[test]
fn alt_right_moves_a_fifth_and_shift_alt_right_a_whole_view() {
    // At 100% the room shows 2400 of the photo's 6000 pixels across, 0.4 of it, and
    // 1600 of 4000 down.
    let (mut shell, ctx) = zoomed_shell(zoomed_to(zoom::Scale::Factor(1.0), [0.3, 0.5]));
    let close = |a: f32, b: f32| (a - b).abs() < 1e-5;
    run_live(&mut shell, &ctx, ActionId::PAN_RIGHT);
    assert!(
        close(shell.zoom.zoomed.centre[0], 0.38),
        "{:?}",
        shell.zoom.zoomed
    );
    run_live(&mut shell, &ctx, ActionId::PAN_PAGE_RIGHT);
    assert!(
        close(shell.zoom.zoomed.centre[0], 0.78),
        "{:?}",
        shell.zoom.zoomed
    );
    // Never past the edge: the view's right side stops at the photo's.
    run_live(&mut shell, &ctx, ActionId::PAN_PAGE_RIGHT);
    assert!(
        close(shell.zoom.zoomed.centre[0], 0.8),
        "{:?}",
        shell.zoom.zoomed
    );
    run_live(&mut shell, &ctx, ActionId::PAN_UP);
    assert!(
        close(shell.zoom.zoomed.centre[1], 0.42),
        "{:?}",
        shell.zoom.zoomed
    );
    run_live(&mut shell, &ctx, ActionId::PAN_PAGE_DOWN);
    assert!(
        close(shell.zoom.zoomed.centre[1], 0.8),
        "{:?}",
        shell.zoom.zoomed
    );
    // The scale stays.
    assert_eq!(shell.zoom.zoomed.scale, zoom::Scale::Factor(1.0));
}

#[test]
fn pan_keys_are_disabled_at_fit() {
    for scale in [zoom::Scale::Fit, zoom::Scale::Small] {
        let at = zoomed_to(scale, [0.5, 0.5]);
        let (mut shell, ctx) = zoomed_shell(at);
        let state = shell.state(&ctx, true, false);
        for id in PANS {
            let action = registry().action(id).expect("declared");
            assert!(!action.enabled(&state), "{scale:?}: {}", id.0);
            run_live(&mut shell, &ctx, id);
        }
        assert_eq!(shell.zoom.zoomed, at, "{scale:?}");
    }
    // Zoomed, but the photo not live: no room, nothing moves.
    let hundred = zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]);
    let (mut shell, ctx) = zoomed_shell(hundred);
    shell.zoom.room = None;
    assert!(!shell.state(&ctx, true, false).zoomed);
    run_live(&mut shell, &ctx, ActionId::PAN_LEFT);
    assert_eq!(shell.zoom.zoomed, hundred);
}

/// A photo of 6000 × 4000 shown at 100% in a room of 1620 × 1000, the part shown known:
/// 31 to 58% across and 20 to 45% down.
const STOP_ROOM: zoom::Room = zoom::Room {
    extent: [6000, 4000],
    bounds: (1620, 1000),
};
const STOP_VIEW: zoom::Zoomed = zoom::Zoomed {
    scale: zoom::Scale::Factor(1.0),
    centre: [0.445, 0.325],
};

/// The regions F6 goes through as the app lays them out: the Toolbar's and the viewer
/// bar's buttons, the photo a focus stop at [`STOP_VIEW`] where `zoomed` says, then the
/// Tools panel's; the frame's keys read before and run after, as the app runs them.
struct Stops {
    shell: Shell,
    zoomed: bool,
}

fn stops(zoomed: bool) -> Harness<'static, Stops> {
    let rect = |x0, y0, x1, y1| egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1));
    let (toolbar, bar) = (rect(0.0, 0.0, 800.0, 40.0), rect(0.0, 40.0, 600.0, 80.0));
    let (photo, panel) = (
        rect(20.0, 100.0, 580.0, 580.0),
        rect(600.0, 40.0, 800.0, 600.0),
    );
    Harness::builder()
        .with_size(egui::vec2(800.0, 600.0))
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            move |ui, stops: &mut Stops| {
                let ctx = ui.ctx().clone();
                let state = stops.shell.state(&ctx, true, false);
                let keys =
                    actions::read(&ctx, &stops.shell.registry, &stops.shell.keymap, &state).pressed;
                ui.put(toolbar.shrink(8.0), egui::Button::new("Open"));
                ui.put(bar.shrink(8.0), egui::Button::new("Zoom"));
                let words = translator(&ctx);
                let scale = components::zoom_label(&ctx, STOP_VIEW.label());
                let shown = STOP_ROOM.place(&STOP_VIEW);
                let (name, value) = photo_view_words(&words, "IMG_2041.ARW", &scale, &shown);
                let area = stops.zoomed.then_some(photo);
                photo_stop(ui, area, &name, &value);
                ui.put(panel.shrink(8.0), egui::Button::new("Exposure"));
                let regions: Vec<egui::Rect> = [Some(toolbar), Some(bar), area, Some(panel)]
                    .into_iter()
                    .flatten()
                    .collect();
                for id in keys {
                    stops.shell.run(id, &state, &ctx, &regions);
                }
            },
            Stops {
                shell: Shell::new(&Settings::default(), Locale::EnGb, OperatingSystem::Nix),
                zoomed,
            },
        )
}

fn press_on_stops(harness: &mut Harness<'_, Stops>, key: Key) {
    harness.key_press(key);
    harness.run();
}

/// F6 from the viewer bar reaches the photo while it is zoomed past Fit, and so does Tab
/// from the bar's last control; at Fit F6 goes on to the Tools panel. The photo with the
/// focus keeps no keys, and as the view fits the focus goes back to the zoom's button.
#[test]
fn f6_reaches_the_photo_only_while_zoomed() {
    for zoomed in [true, false] {
        let mut harness = stops(zoomed);
        harness.run();
        press_on_stops(&mut harness, Key::F6);
        press_on_stops(&mut harness, Key::F6);
        let zoom_button = focused(&harness);
        assert!(harness.get_by_label("Zoom").accesskit_node().is_focused());
        press_on_stops(&mut harness, Key::F6);
        if !zoomed {
            assert!(
                harness
                    .get_by_label("Exposure")
                    .accesskit_node()
                    .is_focused()
            );
            continue;
        }
        assert_eq!(focused(&harness), Some(zoom::photo_view_id()));
        assert_eq!(Focus::of(&harness.ctx), Focus::None);
        // Tab from the zoom's button too.
        let button = zoom_button.expect("the zoom's button focused");
        harness.ctx.memory_mut(|m| m.request_focus(button));
        harness.run();
        press_on_stops(&mut harness, Key::Tab);
        assert_eq!(focused(&harness), Some(zoom::photo_view_id()));
        // F6 from the zoom's button then ↑ in the very next frame, before the stop has
        // drawn since taking the focus: it keeps the focus.
        harness.ctx.memory_mut(|m| m.request_focus(button));
        harness.run();
        for key in [Key::F6, Key::ArrowUp] {
            harness.event(egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
            harness.step();
        }
        harness.run();
        assert_eq!(focused(&harness), Some(zoom::photo_view_id()));
        // The view fits: the focus goes back to the zoom's button.
        harness.state_mut().zoomed = false;
        harness.run();
        assert_eq!(focused(&harness), zoom_button);
    }
}

#[test]
fn the_photo_s_value_reads_the_scale_and_the_span() {
    let mut harness = stops(true);
    harness.run();
    let photo = harness.get_by_role_and_label(Role::Group, "Photo, IMG_2041.ARW");
    assert_eq!(
        photo.accesskit_node().value().as_deref(),
        Some("100%, 31 to 58% across, 20 to 45% down")
    );
    // In Ukrainian, the same part in its words.
    let words = Translator::new(Locale::Uk);
    let shown = STOP_ROOM.place(&STOP_VIEW);
    let (name, value) = photo_view_words(&words, "IMG_2041.ARW", "100%", &shown);
    assert_eq!(name, "Знімок, IMG_2041.ARW");
    assert_eq!(value, "100%, 31–58% по ширині, 20–45% по висоті");
}

#[test]
fn the_live_region_says_the_new_scale_after_z_but_not_after_the_menu() {
    let (mut shell, ctx) = zoomed_shell(zoom::Zoomed::FIT);
    run_live(&mut shell, &ctx, ActionId::ZOOM_100);
    assert_eq!(shell.zoom.said, "100%");
    run_live(&mut shell, &ctx, ActionId::ZOOM_100);
    assert_eq!(shell.zoom.said, "Fit");
    // The zoom menu's entries, chosen as the Viewer takes them: a scale's item was read
    // already, so nothing is said, and Z back to 100% after Fit chosen is said again.
    let menu = ViewerBarAction::Zoom;
    shell.choose_zoom(&ctx, menu(Zoom::Percent(200.0)));
    assert_eq!(shell.zoom.zoomed.scale, zoom::Scale::Factor(2.0));
    assert_eq!(shell.zoom.said, "");
    run_live(&mut shell, &ctx, ActionId::ZOOM_100);
    assert_eq!(shell.zoom.said, "100%");
    shell.choose_zoom(&ctx, menu(Zoom::Fit));
    assert_eq!(shell.zoom.said, "");
    run_live(&mut shell, &ctx, ActionId::ZOOM_100);
    assert_eq!(shell.zoom.said, "100%");
    // Zoom In and Zoom Out name no scale, so the menu's say the new one.
    shell.choose_zoom(&ctx, ViewerBarAction::ZoomOut);
    assert_eq!(shell.zoom.said, "50%");
    shell.choose_zoom(&ctx, ViewerBarAction::ZoomIn);
    assert_eq!(shell.zoom.said, "100%");
    // 100% chosen at 100% goes to Fit, as Z does, and says so: its item named 100%.
    shell.choose_zoom(&ctx, menu(Zoom::Percent(100.0)));
    assert_eq!(shell.zoom.zoomed.scale, zoom::Scale::Fit);
    assert_eq!(shell.zoom.said, "Fit");
    // A polite region, saying it.
    let mut harness = Harness::new_ui(|ui| {
        zoom_live_region(ui, egui::pos2(10.0, 10.0), "Fit");
    });
    harness.run();
    let live = harness.get_by_role_and_label(Role::Status, "Fit");
    let polite = Some(egui::accesskit::Live::Polite);
    assert_eq!(live.accesskit_node().data().live(), polite);
}

/// The position marks' opacity frame by frame, a twentieth of a second apart, the view
/// at 100% and moved by the test ([`moved`]), the reduce-motion preference `still`.
struct Marked {
    marks: zoom::Marks,
    zoom: zoom::Zoomed,
    still: bool,
    opacity: f32,
}

fn marked(still: bool) -> Harness<'static, Marked> {
    Harness::builder()
        .with_step_dt(0.05)
        .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
        .build_ui_state(
            |ui, m: &mut Marked| {
                m.opacity = marks_opacity(ui.ctx(), &mut m.marks, m.zoom, true, m.still);
            },
            Marked {
                marks: zoom::Marks::default(),
                zoom: zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]),
                still,
                opacity: 0.0,
            },
        )
}

/// Moves the view a little, and runs `then` more frames after the one it shows on.
fn moved(harness: &mut Harness<'_, Marked>, then: usize) {
    harness.state_mut().zoom.centre[0] += 0.01;
    for _ in 0..=then {
        harness.step();
    }
}

#[test]
fn the_marks_go_a_second_after_the_last_move() {
    let mut harness = marked(true);
    harness.step();
    // None for the view the photo opened at.
    assert_eq!(harness.state().opacity, 0.0);
    moved(&mut harness, 0);
    assert_eq!(harness.state().opacity, 1.0);
    // Moved again half a second on: a second from then.
    moved(&mut harness, 10);
    moved(&mut harness, 18);
    assert_eq!(harness.state().opacity, 1.0);
    for _ in 0..3 {
        harness.step();
    }
    assert_eq!(harness.state().opacity, 0.0);
}

#[test]
fn with_reduced_motion_the_marks_appear_and_go_without_a_fade() {
    for still in [true, false] {
        let mut harness = marked(still);
        harness.step();
        moved(&mut harness, 0);
        let shown = harness.state().opacity;
        // The first frame below full strength as they go.
        let mut going = 1.0;
        for _ in 0..40 {
            harness.step();
            going = harness.state().opacity;
            if going < 1.0 {
                break;
            }
        }
        if still {
            assert_eq!((shown, going), (1.0, 0.0));
        } else {
            assert!(shown > 0.0 && shown < 1.0, "{shown}");
            assert!(going > 0.0 && going < 1.0, "{going}");
        }
    }
}

#[test]
fn rendering_shows_after_a_second_and_not_before() {
    let room = Some(&ZOOM_ROOM);
    let sent = Instant::now();
    let hundred = zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]);
    let fit = Some(ZOOM_ROOM.place(&zoom::Zoomed::FIT));
    let mut pending = Some((7, sent, hundred.view()));
    // Not yet: a frame asked for then.
    let half = sent + Duration::from_millis(500);
    assert_eq!(
        view_rendering(&mut pending, Some((6, fit)), room, half),
        (false, Some(Duration::from_millis(500)))
    );
    // A second on, still not told: Rendering.
    let later = sent + mirror::RENDERING_AFTER;
    let told = Some((6, fit));
    assert_eq!(
        view_rendering(&mut pending, told, room, later),
        (true, None)
    );
    // Told a view through it, its frame with it: gone, and let go.
    let told = Some((7, Some(ZOOM_ROOM.place(&hundred))));
    assert_eq!(
        view_rendering(&mut pending, told, room, later),
        (false, None)
    );
    assert_eq!(pending, None);
    // Nothing on its way, nothing said.
    assert_eq!(view_rendering(&mut None, None, room, later), (false, None));
    // A view the session holds already, as after 100% and Fit in one batch at Fit,
    // which tells nothing: nothing on its way.
    let mut pending = Some((9, sent, zoom::Zoomed::FIT.view()));
    assert_eq!(
        view_rendering(&mut pending, Some((6, fit)), room, later),
        (false, None)
    );
    assert_eq!(pending, None);
}

#[test]
fn rendering_ends_when_the_session_clamps_to_the_view_it_shows() {
    // At 100% panned to the left edge, the room widened: the session placed the photo
    // at its clamped centre before the view sent again came, which then tells nothing.
    let room = zoom::Room {
        extent: [6000, 4000],
        bounds: (3000, 1600),
    };
    let asked = zoomed_to(zoom::Scale::Factor(1.0), [0.2, 0.5]);
    let held = zoomed_to(zoom::Scale::Factor(1.0), [0.25, 0.5]);
    let told = Some((6, Some(room.place(&held))));
    let sent = Instant::now();
    let mut pending = Some((9, sent, asked.view()));
    let later = sent + mirror::RENDERING_AFTER;
    assert_eq!(
        view_rendering(&mut pending, told, Some(&room), later),
        (false, None)
    );
    assert_eq!(pending, None);
    // A view the session has not taken yet waits.
    let mut pending = Some((
        9,
        sent,
        zoomed_to(zoom::Scale::Factor(2.0), [0.2, 0.5]).view(),
    ));
    assert_eq!(
        view_rendering(&mut pending, told, Some(&room), later),
        (true, None)
    );
}

/// Where the panning harness keeps whether a picker is on.
const PICKER_ON: egui::Id = egui::Id::NULL;

#[test]
fn a_picker_on_takes_the_drag_never_the_scroll() {
    let mut harness = panning(zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]));
    harness.ctx.data_mut(|d| d.insert_temp(PICKER_ON, true));
    drag(&mut harness, egui::vec2(120.0, 0.0));
    assert_eq!(harness.state().centre, [0.5, 0.5]);
    scroll(&mut harness, egui::vec2(0.0, 40.0), Modifiers::NONE);
    assert!(harness.state().centre[1] < 0.5);
}

#[test]
fn the_photo_area_and_the_whole_photo_follow_the_zoom() {
    let ppp = 2.0;
    let area = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(1200.0, 800.0));
    // At Fit the area is the whole photo.
    let fit = ZOOM_ROOM.place(&zoom::Zoomed::FIT);
    assert_eq!(
        area_size(&fit, ZOOM_ROOM.bounds),
        egui::vec2(2400.0, 1600.0)
    );
    assert_eq!(whole_photo(area, &fit, ppp), area);
    // At 100% centred, 6000 × 4000 physical pixels, the area 1800 × 1200 into it.
    let hundred = ZOOM_ROOM.place(&zoomed_to(zoom::Scale::Factor(1.0), [0.5, 0.5]));
    let whole = whole_photo(area, &hundred, ppp);
    assert_eq!(whole.size(), egui::vec2(3000.0, 2000.0));
    assert_eq!(area.min - whole.min, egui::vec2(900.0, 600.0));
    // A photo smaller than the room on one axis at Fill: centred on it.
    let room = zoom::Room {
        extent: [6000, 4000],
        bounds: (1000, 1000),
    };
    let fill = room.place(&zoomed_to(zoom::Scale::Fill, [0.5, 0.5]));
    assert_eq!(area_size(&fill, room.bounds), egui::vec2(1000.0, 1000.0));
    let small = room.place(&zoomed_to(zoom::Scale::Factor(0.1), [0.5, 0.5]));
    assert_eq!(area_size(&small, room.bounds), egui::vec2(1000.0, 667.0));
}
