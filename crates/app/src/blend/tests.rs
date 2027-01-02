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

use apertrust_engine::session::ControlValue;

use super::*;

/// A display frame at 60 Hz, as egui predicts one.
const DISPLAY: f64 = 1.0 / 60.0;
const SECOND: f64 = 1.0;

fn set(tool: &str, done: bool) -> Command {
    Command::SetControl {
        tool: tool.to_owned(),
        control: "exposure".to_owned(),
        value: ControlValue::Number(0.5),
        done,
    }
}

/// `commands` sent in order, numbered from 1, as the session numbers them.
fn sent(commands: &[Command]) -> Sent {
    record(Sent::default(), commands)
}

/// `commands` sent after a step of Exposure's drag numbered 0, numbered from 1.
fn dragging(commands: &[Command]) -> Sent {
    let mut sent = Sent::default();
    let kind = sent.sending(&set("exposure", false));
    sent.sent(0, kind);
    record(sent, commands)
}

fn record(mut sent: Sent, commands: &[Command]) -> Sent {
    for (at, command) in commands.iter().enumerate() {
        let kind = sent.sending(command);
        sent.sent(at as u64 + 1, kind);
    }
    sent
}

#[test]
fn a_drag_s_steps_and_the_change_ending_it_are_the_only_kinds_that_blend() {
    let mut drag = Sent::default();
    assert_eq!(drag.sending(&set("exposure", false)), Some(Kind::Step));
    assert_eq!(drag.sending(&set("exposure", false)), Some(Kind::Step));
    assert_eq!(drag.sending(&set("exposure", true)), Some(Kind::Settle));
    // Released, a click on the slider is an ordinary edit.
    assert_eq!(drag.sending(&set("exposure", true)), Some(Kind::Other));
    // A cancel settles the drag of its tool; one of another tool leaves it under way.
    drag.sending(&set("exposure", false));
    let cancel = |tool: &str| Command::CancelGesture {
        tool: tool.to_owned(),
    };
    assert_eq!(drag.sending(&cancel("white_balance")), None);
    assert_eq!(drag.sending(&cancel("exposure")), Some(Kind::Settle));
    // A release of another tool, or any other edit, ends a drag as an ordinary edit.
    drag.sending(&set("exposure", false));
    assert_eq!(drag.sending(&set("white_balance", true)), Some(Kind::Other));
    assert_eq!(drag.sending(&set("exposure", true)), Some(Kind::Other));
    drag.sending(&set("exposure", false));
    let reset = Command::ResetControl {
        tool: "exposure".to_owned(),
        control: "exposure".to_owned(),
    };
    assert_eq!(drag.sending(&reset), Some(Kind::Other));
    assert_eq!(drag.sending(&set("exposure", true)), Some(Kind::Other));
    // A resize or the scopes are no edit, and the drag goes on.
    drag.sending(&set("exposure", false));
    let resize = Command::Resize {
        width: 800,
        height: 600,
    };
    assert_eq!(drag.sending(&resize), None);
    assert_eq!(drag.sending(&Command::Scopes(None)), None);
    assert_eq!(drag.sending(&set("exposure", true)), Some(Kind::Settle));
    // A `Step` of a gesture's changes alone is a step, as the session's drag is.
    let step = |commands| Command::Step {
        source: apertrust_engine::session::StepSource::You,
        note: None,
        commands,
    };
    let steps = step(vec![set("tone_equalizer", false)]);
    assert_eq!(drag.sending(&steps), Some(Kind::Step));
    assert_eq!(
        drag.sending(&set("tone_equalizer", true)),
        Some(Kind::Settle)
    );
    let mixed = step(vec![
        set("tone_equalizer", false),
        set("tone_equalizer", true),
    ]);
    assert_eq!(drag.sending(&mixed), Some(Kind::Other));
}

#[test]
fn a_frame_is_of_the_kind_of_the_latest_edit_it_includes() {
    // Three steps, the release, then a click.
    let commands = [
        set("exposure", false),
        set("exposure", false),
        set("exposure", false),
        set("exposure", true),
        set("exposure", true),
    ];
    let mut kinds = sent(&commands);
    // The first step's frame, then one of the next two coalesced.
    assert_eq!(kinds.included(1), Kind::Step);
    assert_eq!(kinds.included(3), Kind::Step);
    assert_eq!(kinds.included(4), Kind::Settle);
    // A frame with nothing new in it, a resize's or a re-render's, is a cut.
    assert_eq!(kinds.included(4), Kind::Other);
    assert_eq!(kinds.included(5), Kind::Other);
    // The last step and the release in one frame: the settle.
    let mut kinds = sent(&commands);
    assert_eq!(kinds.included(4), Kind::Settle);
    // The release and the click in one: the click's cut.
    let mut kinds = sent(&commands);
    assert_eq!(kinds.included(5), Kind::Other);
    // Commands sent after the frame's are none of its.
    let mut kinds = sent(&commands);
    assert_eq!(kinds.included(0), Kind::Other);
    assert_eq!(kinds.included(2), Kind::Step);
}

#[test]
fn a_frame_past_the_edits_recorded_is_no_drag_s() {
    // Two steps and a release at the last step's value, which brings no frame of its own;
    // then a command the app sends past `send_edit`, a photo mode's, numbered 4.
    let commands = [
        set("exposure", false),
        set("exposure", false),
        set("exposure", true),
    ];
    let mut kinds = sent(&commands);
    assert_eq!(kinds.included(2), Kind::Step);
    assert_eq!(
        kinds.included(4),
        Kind::Other,
        "the release's run not taken"
    );
}

#[test]
fn a_blend_lasts_the_interval_at_most_100_ms_and_none_within_one_and_a_half_display_frames() {
    assert_eq!(length(Kind::Step, 0.05, DISPLAY, true), Some(0.05));
    assert_eq!(length(Kind::Settle, 0.03, DISPLAY, true), Some(0.03));
    assert_eq!(length(Kind::Step, 0.25, DISPLAY, true), Some(0.1));
    assert_eq!(length(Kind::Step, SECOND, DISPLAY, true), Some(0.1));
    // Within one display frame of the one before: a cut.
    assert_eq!(length(Kind::Step, DISPLAY, DISPLAY, true), None);
    assert_eq!(length(Kind::Step, 0.01, DISPLAY, true), None);
    // About one and a half display frames apart, a fast tool's frames with their jitter.
    assert_eq!(length(Kind::Step, 1.49 * DISPLAY, DISPLAY, true), None);
    assert_eq!(
        length(Kind::Step, 1.51 * DISPLAY, DISPLAY, true),
        Some(1.51 * DISPLAY)
    );
    // Elsewhere, or any other kind: a cut.
    assert_eq!(length(Kind::Step, 0.05, DISPLAY, false), None);
    assert_eq!(length(Kind::Other, 0.05, DISPLAY, true), None);
}

#[test]
fn the_frame_fading_out_s_alpha_falls_linearly_from_one_to_none() {
    assert_eq!(alpha(0.0, 0.08), Some(1.0));
    let quarter = alpha(0.02, 0.08).unwrap();
    assert!((quarter - 0.75).abs() < 1e-6, "{quarter}");
    let half = alpha(0.04, 0.08).unwrap();
    assert!((half - 0.5).abs() < 1e-6, "{half}");
    assert_eq!(alpha(0.08, 0.08), None);
    assert_eq!(alpha(0.2, 0.08), None);
}

/// A frame of `size` pixels in a buffer of its own, including the commands `through`, the
/// whole photo at a tenth or, lowered, less.
fn frame(size: [u32; 2], through: u64) -> Frame {
    let buffer = buffer(size);
    framed(buffer, size, through)
}

/// A buffer for a frame of `size`, as the session's display buffers are made.
fn buffer(size: [u32; 2]) -> wgpu::Buffer {
    apertrust_ui::testing::device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("blend test frame"),
        size: u64::from(size[0] * size[1]) * 16,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

fn framed(buffer: wgpu::Buffer, size: [u32; 2], through: u64) -> Frame {
    Frame {
        buffer,
        width: size[0],
        height: size[1],
        through,
        timings: Default::default(),
        latency_ms: 0.0,
        place: FramePlace {
            scale: f64::from(size[0]) / 6000.0,
            origin: [0, 0],
            extent: [6000, 4000],
        },
        overview: None,
        detail_pending: false,
        setup_pending: false,
        moved: None,
    }
}

const FITTED: [u32; 2] = [600, 400];
const LOWERED: [u32; 2] = [300, 200];

fn placement() -> Placement {
    Placement {
        shown: 0.1,
        render: 0.1,
        size: FITTED,
        visible: [0.0, 0.0, 600.0, 400.0],
        centre: [0.5, 0.5],
    }
}

fn area() -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(20.0, 30.0), egui::vec2(600.0, 400.0))
}

/// The blend with `commands` sent, numbered from 1, after a step of a drag, and the step's
/// frame shown at time 0.
fn blend_after(commands: &[Command]) -> Blend {
    let mut blend = Blend {
        sent: dragging(commands),
        ..Blend::default()
    };
    show(&mut blend, &frame(FITTED, 0), 0.0);
    blend
}

/// Shows `frame` at `now` in the place it is drawn in, with motion on, its copy made as
/// the window frame that draws it paints.
fn show(blend: &mut Blend, frame: &Frame, now: f64) {
    show_unpainted(blend, frame, now);
    if let Some(copy) = blend.shown.as_ref().and_then(|shown| shown.copy.as_ref()) {
        copy.submitted();
    }
}

/// [`show`], the window frame that draws it never painting, as where egui drops its
/// encoder for want of a target.
fn show_unpainted(blend: &mut Blend, frame: &Frame, now: f64) {
    let place = Place::of(1, area(), placement(), frame);
    blend.show(frame, place, now, DISPLAY, 0.1, || false);
}

fn steps(count: usize) -> Vec<Command> {
    vec![set("exposure", false); count]
}

#[test]
fn a_drag_s_step_blends_in_over_the_frame_before_for_the_interval() {
    let mut blend = blend_after(&steps(5));
    // The first step, long after the frame before: the longest blend.
    show(&mut blend, &frame(FITTED, 1), 1.0);
    assert!(blend.runs(1.0));
    assert_eq!(blend.outgoing(1.0).map(|out| out.alpha), Some(1.0));
    assert!(blend.runs(1.099));
    assert!(!blend.runs(1.101), "at most 100 ms");
    assert!(
        blend.outgoing(1.101).is_none(),
        "its copy dropped as it ends"
    );
    // 200 ms after it, then 60 ms after that: blends of 100 and 60 ms, the second half
    // way at 30.
    show(&mut blend, &frame(FITTED, 2), 1.2);
    show(&mut blend, &frame(FITTED, 3), 1.26);
    let half = blend.outgoing(1.29).unwrap().alpha;
    assert!((half - 0.5).abs() < 1e-3, "{half}");
    assert!(blend.runs(1.319));
    assert!(!blend.runs(1.321));
    // Within one display frame of the one before: a cut, ending its blend.
    show(&mut blend, &frame(FITTED, 4), 1.5);
    show(&mut blend, &frame(FITTED, 5), 1.51);
    assert!(!blend.runs(1.51));
}

#[test]
fn a_drag_s_first_step_is_a_cut_and_each_step_s_frame_is_copied_as_it_is_first_shown() {
    let mut blend = Blend {
        sent: sent(&steps(3)),
        ..Blend::default()
    };
    let copied = |blend: &Blend| blend.shown.as_ref().is_some_and(|s| s.copy.is_some());
    // The frame before the drag is no step's: nothing copied, and the first step cuts.
    show(&mut blend, &frame(FITTED, 0), 0.0);
    assert!(!copied(&blend));
    show(&mut blend, &frame(FITTED, 1), 0.05);
    assert!(!blend.runs(0.05));
    assert!(copied(&blend));
    // The next blends over the first's copy, and has its own: two copies while it runs.
    show(&mut blend, &frame(FITTED, 2), 0.1);
    assert!(blend.runs(0.1));
    assert!(copied(&blend));
}

#[test]
fn a_step_whose_copy_was_never_made_is_cut_from() {
    // The first step's copy is recorded but its window frame never paints, so the copy
    // is still to make when the next step comes: that one is a cut, not a blend from a
    // buffer the session may have written since.
    let mut blend = blend_after(&steps(3));
    show_unpainted(&mut blend, &frame(FITTED, 1), 1.0);
    show(&mut blend, &frame(FITTED, 2), 1.2);
    assert!(!blend.runs(1.2), "a cut");
    // Its own copy painted, the next step blends over it.
    show(&mut blend, &frame(FITTED, 3), 1.4);
    assert!(blend.runs(1.4));
}

#[test]
fn a_lowered_frame_at_the_same_place_blends_and_the_settle_after_it_too() {
    let mut commands = steps(2);
    commands.push(set("exposure", true));
    let mut blend = blend_after(&commands);
    show(&mut blend, &frame(LOWERED, 1), 0.05);
    assert!(
        blend.runs(0.05),
        "the fitted frame fades out over the lowered one"
    );
    assert_eq!(blend.outgoing(0.05).unwrap().size, FITTED);
    show(&mut blend, &frame(LOWERED, 2), 0.1);
    show(&mut blend, &frame(FITTED, 3), 0.15);
    assert!(blend.runs(0.15), "the settle blends in");
    assert_eq!(blend.outgoing(0.15).unwrap().size, LOWERED);
}

#[test]
fn a_frame_arriving_mid_blend_starts_one_from_the_frame_before_it() {
    let mut blend = blend_after(&steps(2));
    show(&mut blend, &frame(LOWERED, 1), 0.08);
    let first = blend.outgoing(0.1).unwrap().alpha;
    assert!(first < 1.0);
    // Mid-blend: the lowered frame now fades out, at full strength, the fitted one gone.
    show(&mut blend, &frame(FITTED, 2), 0.11);
    let out = blend.outgoing(0.11).unwrap();
    assert_eq!((out.size, out.alpha), (LOWERED, 1.0));
    // Over the 30 ms since the frame before it arrived.
    assert!(blend.runs(0.139));
    assert!(!blend.runs(0.141));
}

#[test]
fn only_a_drag_s_steps_and_its_settle_blend() {
    // An ordinary edit, a click of another tool: a cut.
    let mut blend = blend_after(&[set("white_balance", true)]);
    show(&mut blend, &frame(FITTED, 1), 0.05);
    assert!(!blend.runs(0.05));
    // A frame with nothing new in it, as a resize's re-render: a cut.
    show(&mut blend, &frame(FITTED, 1), 0.1);
    assert!(!blend.runs(0.1));
    // A step blends, the click after it is a cut ending its blend.
    let mut commands = steps(1);
    commands.extend([set("exposure", true), set("exposure", true)]);
    let mut blend = blend_after(&commands);
    show(&mut blend, &frame(FITTED, 1), 0.05);
    assert!(blend.runs(0.05));
    show(&mut blend, &frame(FITTED, 3), 0.08);
    assert!(!blend.runs(0.08), "the click's frame cuts");
}

#[test]
fn a_frame_whose_place_moves_is_a_cut() {
    let elsewhere = [
        Place {
            area: area().translate(egui::vec2(10.0, 0.0)),
            ..Place::of(1, area(), placement(), &frame(FITTED, 1))
        },
        Place {
            placement: Placement {
                shown: 0.2,
                ..placement()
            },
            ..Place::of(1, area(), placement(), &frame(FITTED, 1))
        },
        Place::of(2, area(), placement(), &frame(FITTED, 1)),
    ];
    for place in elsewhere {
        let mut blend = blend_after(&steps(1));
        let next = frame(FITTED, 1);
        blend.show(&next, place, 0.05, DISPLAY, 0.1, || false);
        assert!(!blend.runs(0.05), "{place:?}");
    }
    // Another extent, a crop's, or a frame with an overview, a zoomed detail's.
    let mut cropped = frame(FITTED, 1);
    cropped.place.extent = [5000, 4000];
    let mut detail = frame(FITTED, 1);
    detail.overview = Some(apertrust_engine::session::Overview {
        buffer: buffer(FITTED),
        width: FITTED[0],
        height: FITTED[1],
    });
    for next in [cropped, detail] {
        let mut blend = blend_after(&steps(1));
        show(&mut blend, &next, 0.05);
        assert!(!blend.runs(0.05));
    }
    // A blend under way ends as the view moves under the frame drawn.
    let mut blend = blend_after(&steps(1));
    let next = frame(FITTED, 1);
    show(&mut blend, &next, 0.05);
    assert!(blend.runs(0.06));
    blend.show(&next, elsewhere[1], 0.06, DISPLAY, 0.1, || false);
    assert!(!blend.runs(0.06));
}

#[test]
fn a_frame_pending_on_an_operation_s_setup_and_the_step_after_it_are_cuts() {
    // Steps' frames rendered while Lens correction's search runs as a job (decision 179):
    // each drawn at once, as the next step's after them, which is not pending.
    let mut blend = blend_after(&steps(4));
    let pending = |through| Frame {
        setup_pending: true,
        moved: None,
        ..frame(FITTED, through)
    };
    show(&mut blend, &pending(1), 0.1);
    assert!(!blend.runs(0.1), "the pending frame cuts");
    show(&mut blend, &pending(2), 0.2);
    assert!(
        !blend.runs(0.2),
        "a pending frame cuts from one pending too"
    );
    show(&mut blend, &frame(FITTED, 3), 0.3);
    assert!(!blend.runs(0.3), "the frame after them cuts");
    // The step after that blends again.
    show(&mut blend, &frame(FITTED, 4), 0.4);
    assert!(blend.runs(0.4));
}

#[test]
fn a_frame_written_where_the_one_before_was_is_a_cut() {
    let mut blend = Blend {
        sent: dragging(&steps(1)),
        ..Blend::default()
    };
    let pair = buffer(FITTED);
    show(&mut blend, &framed(pair.clone(), FITTED, 0), 0.0);
    show(&mut blend, &framed(pair, FITTED, 1), 0.05);
    assert!(!blend.runs(0.05));
}

#[test]
fn with_reduce_motion_or_the_theme_s_motion_at_zero_every_frame_is_a_cut() {
    let place = |frame: &Frame| Place::of(1, area(), placement(), frame);
    let mut blend = blend_after(&steps(1));
    let next = frame(FITTED, 1);
    blend.show(&next, place(&next), 0.05, DISPLAY, 0.1, || true);
    assert!(!blend.runs(0.05), "reduce motion on");
    let mut blend = blend_after(&steps(1));
    let mut asked = false;
    blend.show(&next, place(&next), 0.05, DISPLAY, 0.0, || {
        asked = true;
        false
    });
    assert!(!blend.runs(0.05), "the theme's motion at zero");
    assert!(!asked, "the system's preference not read then");
    // Motion on: it blends.
    let mut blend = blend_after(&steps(1));
    blend.show(&next, place(&next), 0.05, DISPLAY, 0.1, || false);
    assert!(blend.runs(0.05));
}

#[test]
fn a_failed_render_or_no_frame_forgets_the_frame_shown() {
    let mut blend = blend_after(&steps(2));
    show(&mut blend, &frame(FITTED, 1), 0.05);
    assert!(blend.runs(0.05));
    blend.forget();
    assert!(!blend.runs(0.05));
    // The next step has no frame before it to blend over.
    show(&mut blend, &frame(FITTED, 2), 0.1);
    assert!(!blend.runs(0.1));
}

/// The placement of the frame `frame` at the step `through`: the whole photo, 6000 × 4000,
/// moved right by `across` pixels of it.
fn shifted(frame: u64, through: u64, across: f64) -> Moved {
    let corners = [
        [across, 0.0],
        [6000.0 + across, 0.0],
        [6000.0 + across, 4000.0],
        [across, 4000.0],
    ];
    Moved {
        through,
        frame,
        extent: [6000, 4000],
        corners,
        overview: None,
        outline: corners,
        marks: Vec::new(),
    }
}

/// Where the outgoing frame's middle pixel lies in the step's output image at `now`.
fn outgoing_middle(blend: &Blend, now: f64) -> Option<(u64, [f64; 2])> {
    let out = blend.outgoing(now)?;
    let lie = out.lie?;
    let [w, h] = out.size.map(|side| f64::from(side) / 2.0);
    Some((lie.step, crate::viewport::apply(&lie.map, [w, h])?))
}

/// The outgoing frame's middle pixel at `now` lies at `wanted` in the output image of
/// `step`.
#[track_caller]
fn assert_middle(blend: &Blend, now: f64, step: u64, wanted: [f64; 2]) {
    let (at, [x, y]) = outgoing_middle(blend, now).expect("a copy through a matrix");
    assert_eq!(at, step);
    assert!(
        (x - wanted[0]).abs() < 1e-6 && (y - wanted[1]).abs() < 1e-6,
        "{:?} against {wanted:?}",
        [x, y]
    );
}

/// The blend after the first step's frame, number 1, is shown and drawn at 1.0, with a
/// placement of it for the step `through` moved right by `across`.
fn placed_after_the_first_step(through: u64, across: f64) -> Blend {
    let mut blend = blend_after(&steps(8));
    show(&mut blend, &frame(FITTED, 1), 1.0);
    blend.replaced = Some(shifted(1, through, across));
    blend
}

#[test]
fn an_exact_frame_blends_over_the_moved_one_through_the_older_frame_s_placement() {
    // Frame 3, the step's own, lands over frame 1, which the session placed for step 3.
    let mut blend = placed_after_the_first_step(3, 300.0);
    show(&mut blend, &frame(FITTED, 3), 1.2);
    assert!(
        blend.runs(1.2),
        "a blend, though the two frames' steps differ"
    );
    // The copy lies where step 3's geometry puts frame 1's middle: the output's middle, 300 on.
    assert_middle(&blend, 1.2, 3, [3300.0, 2000.0]);
}

#[test]
fn a_later_placement_of_the_new_frame_moves_the_copy_by_the_same_homography() {
    let mut blend = placed_after_the_first_step(3, 300.0);
    let step = frame(FITTED, 3);
    show(&mut blend, &step, 1.2);
    // Frame 3 is then placed for step 5, 100 on from where it lay: so is the copy, 400 on.
    let moved = Frame {
        moved: Some(shifted(3, 5, 100.0)),
        ..step.clone()
    };
    show(&mut blend, &moved, 1.22);
    assert!(blend.runs(1.22));
    assert_middle(&blend, 1.22, 5, [3400.0, 2000.0]);
    // And once more, for step 7, 250 on from its own place.
    let again = Frame {
        moved: Some(shifted(3, 7, 250.0)),
        ..step
    };
    show(&mut blend, &again, 1.24);
    assert_middle(&blend, 1.24, 7, [3550.0, 2000.0]);
}

#[test]
fn the_copy_follows_a_new_frame_placed_as_it_lands() {
    // Frame 3 lands carrying its placement for step 5, and the copy's is for step 5 too.
    let mut blend = placed_after_the_first_step(5, 300.0);
    let step = Frame {
        moved: Some(shifted(3, 5, 100.0)),
        ..frame(FITTED, 3)
    };
    show(&mut blend, &step, 1.2);
    assert!(blend.runs(1.2));
    assert_middle(&blend, 1.2, 5, [3300.0, 2000.0]);
}

#[test]
fn the_blend_cuts_where_the_older_frame_has_no_placement_for_the_new_frame_s_step() {
    // Placed for step 4 where the new frame is of step 3, or for step 3 where it is placed
    // for step 5, or not placed at all where the new frame is.
    let cases = [
        ("another step", Some(shifted(1, 4, 300.0)), None),
        (
            "a newer step",
            Some(shifted(1, 3, 300.0)),
            Some(shifted(3, 5, 0.0)),
        ),
        ("no placement", None, Some(shifted(3, 5, 0.0))),
    ];
    for (name, told, placed) in cases {
        let mut blend = blend_after(&steps(8));
        show(&mut blend, &frame(FITTED, 1), 1.0);
        blend.replaced = told;
        let next = Frame {
            moved: placed,
            ..frame(FITTED, 3)
        };
        show(&mut blend, &next, 1.2);
        assert!(!blend.runs(1.2), "{name}");
    }
}

#[test]
fn a_blend_through_placements_survives_the_photo_area_following_the_step() {
    let mut blend = placed_after_the_first_step(3, 300.0);
    let step = frame(FITTED, 3);
    show(&mut blend, &step, 1.2);
    // The step's extent changes the area and the view, as a crop fit does.
    let mut cropped = Place::of(1, area(), placement(), &step);
    cropped.area = area().translate(egui::vec2(12.0, 5.0));
    cropped.placement.shown = 0.09;
    let moved = Frame {
        moved: Some(shifted(3, 5, 100.0)),
        ..step
    };
    blend.show(&moved, cropped, 1.22, DISPLAY, 0.1, || false);
    assert!(blend.runs(1.22), "the matrices follow the view");
    assert_middle(&blend, 1.22, 5, [3400.0, 2000.0]);
}

#[test]
fn frames_no_geometry_drag_moves_blend_as_they_did() {
    // No placement in play: drawn at its own place, no matrix for the copy.
    let mut blend = blend_after(&steps(5));
    show(&mut blend, &frame(FITTED, 1), 1.0);
    show(&mut blend, &frame(FITTED, 2), 1.2);
    assert!(blend.runs(1.2));
    assert!(blend.outgoing(1.2).is_some_and(|out| out.lie.is_none()));
}
