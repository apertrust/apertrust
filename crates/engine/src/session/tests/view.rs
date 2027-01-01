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

//! The session's view (decision 99): `Command::View`, view state off the edit, one per
//! session and kept across photos, told as `Event::View` once a batch that changed it or
//! its placement; each frame's place; and past Fit the detail pipeline's frame beside
//! the fitted one, a change rendering the detail first and the fitted frame after it, a pan
//! rendering the detail alone, the scopes and the Colour picker reading the fitted frame, and a tiled viewport's detail from the raw
//! stage's output; the detail's margin, a pan inside it rendering nothing and one past it updating the detail
//! in place; and a drag upstream of a whole-image round rendering the fitted frame, the
//! detail pending until the drag ends. Every session under test here cuts each live
//! render into chunks as small as they go (decision 112), and each frame is checked byte
//! for byte against references rendered in one submission a render, never cut.

use crate::pipeline::Chunking;
use crate::session::history::MERGE_WITHIN;
use crate::session::render::{OVERVIEW_LAG, STALE_FRAME_RETRY, STALE_FRAME_TRIES};
use crate::settings::registry;
use crate::view::{ANTICIPATE_MOVE, View, ViewScale};

use super::*;

/// `driven` with every live render, the fitted pipeline's and the detail's, cut into
/// chunks with the bound at nothing, every pass with a time a chunk of its own (decision
/// 112).
pub(super) fn cut(mut driven: Driven) -> Driven {
    driven.engine.seams.chunking = Some(Chunking::Bounded(0.0));
    driven
}

/// `driven` with every live render in one submission (decision 112): a reference the
/// sessions in chunks are checked against, never cut.
pub(super) fn whole(mut driven: Driven) -> Driven {
    driven.engine.seams.chunking = Some(Chunking::Whole);
    driven
}

/// The submissions the last render of the open photo's fitted pipeline and of its
/// detail each took: their chunks (decision 112).
fn chunks(driven: &Driven) -> (u64, u64) {
    let open = driven.engine.open.as_ref().expect("a photo open");
    let fitted = (open.viewport.pipeline.as_ref())
        .expect("its pipeline")
        .chunks();
    let detail = (open.viewport.detail.as_ref()).map_or(0, |detail| detail.pipeline.chunks());
    (fitted as u64, detail as u64)
}

pub(super) fn zoom(scale: ViewScale, centre: [f32; 2]) -> Command {
    Command::View(View { scale, centre })
}

/// The `View` facts among `events`.
fn views(events: &[Event]) -> Vec<&ViewState> {
    (events.iter())
        .filter_map(|event| match event {
            Event::View(state) => Some(state),
            _ => None,
        })
        .collect()
}

/// The one `View` among `events`.
fn told(events: &[Event]) -> &ViewState {
    match &views(events)[..] {
        [state] => state,
        other => panic!("one View in {events:?}, not {}", other.len()),
    }
}

/// The kinds of `events` the batch's order rules name, in order.
pub(super) fn kinds(events: &[Event]) -> Vec<&'static str> {
    (events.iter())
        .filter_map(|event| match event {
            Event::Values(_) => Some("values"),
            Event::History(_) => Some("history"),
            Event::View(_) => Some("view"),
            Event::Frame(_) => Some("frame"),
            Event::Failed(_) => Some("failed"),
            Event::Saved { .. } => Some("saved"),
            _ => None,
        })
        .collect()
}

/// The last `History` fact among `events`.
fn last_history(events: &[Event]) -> &History {
    (events.iter().rev())
        .find_map(|event| match event {
            Event::History(history) => Some(history),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a History in {events:?}"))
}

/// The frame among `events`.
pub(super) fn the_frame(events: &[Event]) -> &Frame {
    (events.iter())
        .find_map(|event| match event {
            Event::Frame(frame) => Some(frame),
            _ => None,
        })
        .unwrap_or_else(|| panic!("a frame in {events:?}"))
}

#[test]
fn a_view_is_no_command_on_the_edit() {
    let path = scratch("zoom-edit");
    let mut driven = cut(Driven::new(&[&Sample]));
    driven.run([
        Command::Open(path.clone()),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    // Taken while the photo opens, before it is live: never `NotLive`, and no values.
    let opening = driven.run([zoom(ViewScale::Factor(1.0), [0.2, 0.2])]);
    assert!(driven.engine.opening.is_some());
    assert_eq!(kinds(&opening), ["view"], "{opening:?}");
    let opened = driven.settle();
    assert!(driven.engine.opening.is_none());
    let steps = last_history(&opened).steps.len();
    driven.writes();

    // Between a gesture's changes, it leaves the gesture under way: one step, not two,
    // though the changes are apart enough never to merge. Zoomed past 100% and past the
    // region rendered at 100%, it renders the detail's frame.
    let start = Instant::now();
    driven.run_at(start, [set("brightness", ControlValue::Number(0.2), false)]);
    let viewed = driven.run_at(
        start + MERGE_WITHIN * 2,
        [zoom(ViewScale::Factor(2.0), [1.0, 0.5])],
    );
    assert_eq!(kinds(&viewed), ["view", "frame"], "{viewed:?}");
    assert!(driven.engine.open.as_ref().unwrap().gesture.is_some());
    assert!(driven.writes().is_empty());
    let done = driven.run_at(
        start + MERGE_WITHIN * 4,
        [set("brightness", ControlValue::Number(0.4), true)],
    );
    assert_eq!(last_history(&done).steps.len(), steps + 1, "{done:?}");

    // On a photo open for viewing only, taken too, writing nothing.
    let only = scratch("zoom-only");
    let newer =
        brightened_log("0.9.0").replace(r#"apertrust:version="2""#, r#"apertrust:version="3""#);
    std::fs::write(sidecar::path_for(&only), newer).unwrap();
    driven.open(&only);
    assert!(driven.engine.open.as_ref().unwrap().view_only.is_some());
    driven.writes();
    // From the 200% kept across photos to Fill, which renders the detail at its scale.
    let viewed = driven.run([zoom(ViewScale::Fill, [0.5, 0.5])]);
    assert_eq!(kinds(&viewed), ["view", "frame"], "{viewed:?}");
    assert!(driven.writes().is_empty());
    remove(&path);
    remove(&only);
}

#[test]
fn a_view_is_kept_across_photos() {
    let path = scratch("zoom-kept");
    let mut driven = cut(Driven::new(&[]));
    driven.open(&path);
    let kept = View {
        scale: ViewScale::Factor(1.0),
        centre: [0.3, 0.6],
    };
    let state = *told(&driven.run([Command::View(kept)]));
    // 84 × 62 at 100% in 40 × 40: the centre inside the photo stays.
    assert_eq!(state.view, kept);
    // Another photo, turned upright, 62 × 84: the same view, its centre clamped to it.
    let portrait = scratch("zoom-kept-portrait").with_file_name("portrait.ARW");
    let events = driven.run([Command::Open(portrait.clone())]);
    assert!(views(&events).is_empty(), "{events:?}");
    let events = driven.settle();
    assert_eq!(values(&events).extent, [62, 84]);
    let state = told(&events);
    let placed = crate::view::place([62, 84], (40, 40), &kept);
    assert_eq!(state.view.scale, ViewScale::Factor(1.0));
    assert_eq!(state.view.centre, placed.centre);
    let told = crate::view::place([62, 84], (40, 40), &state.view);
    assert_eq!(state.placement, Some(told));
    assert!(placed.centre[0] > 0.3 && placed.centre[1] == 0.6);
    assert_eq!(driven.engine.view.zoom, state.view);
    // Closed, the view stays the session's, and nothing is told of it.
    let closed = driven.run([Command::Close]);
    assert!(views(&closed).is_empty(), "{closed:?}");
    assert_eq!(driven.engine.view.zoom, state.view);
    remove(&path);
    remove(&portrait);
}

#[test]
fn a_view_change_sends_the_view_fact_once_a_batch() {
    let path = scratch("zoom-batch");
    let mut driven = cut(Driven::new(&[&Sample]));
    driven.open(&path);
    let events = driven.run([
        zoom(ViewScale::Factor(1.0), [0.3, 0.4]),
        set("brightness", ControlValue::Number(0.3), false),
        zoom(ViewScale::Fill, [0.5, 0.5]),
        zoom(ViewScale::Factor(2.0), [0.6, 0.55]),
    ]);
    // After the batch's values and before its frame, with the last view.
    assert_eq!(kinds(&events), ["values", "view", "frame"], "{events:?}");
    let state = told(&events);
    let last = View {
        scale: ViewScale::Factor(2.0),
        centre: [0.6, 0.55],
    };
    assert_eq!(state.view, last);
    assert_eq!(state.through, driven.engine.applied);
    assert_eq!(
        state.placement,
        Some(crate::view::place([84, 62], (40, 40), &last))
    );
    // A batch with none, and the same view again, send none.
    let events = driven.run([set("brightness", ControlValue::Number(0.4), true)]);
    assert!(views(&events).is_empty(), "{events:?}");
    let events = driven.run([Command::View(last)]);
    assert!(events.is_empty(), "{events:?}");
    remove(&path);
}

#[test]
fn a_resize_that_moves_the_placement_sends_the_view_fact() {
    let path = scratch("zoom-resize");
    let mut driven = cut(Driven::new(&[]));
    driven.open(&path);
    let larger = Command::Resize {
        width: 300,
        height: 200,
    };
    let events = driven.run([larger.clone()]);
    assert_eq!(kinds(&events), ["view", "frame"], "{events:?}");
    let placement = told(&events).placement.expect("a placement");
    // The photo fits at 100%.
    assert_eq!((placement.render, placement.size), (1.0, [84, 62]));
    assert!(driven.run([larger]).is_empty());
    // At Fill, a resize stays Fill.
    driven.run([zoom(ViewScale::Fill, [0.5, 0.5])]);
    let events = driven.run([Command::Resize {
        width: 100,
        height: 100,
    }]);
    let state = told(&events);
    assert_eq!(state.view.scale, ViewScale::Fill);
    let shown = state.placement.expect("a placement").shown;
    assert_eq!(shown, 100.0 / 62.0);
    remove(&path);
}

#[test]
fn a_centre_clamped_at_an_edge_is_told_once() {
    let path = scratch("zoom-edge");
    let mut driven = cut(Driven::new(&[]));
    driven.open(&path);
    // At 100% in 40 × 40, the corner clamps the centre to where the view touches the
    // photo's edges, which an `f32` holds only to its rounding.
    let events = driven.run([zoom(ViewScale::Factor(1.0), [0.0, 0.0])]);
    let state = *told(&events);
    let placement = state.placement.expect("a placement");
    assert_eq!(
        placement,
        crate::view::place([84, 62], (40, 40), &state.view)
    );
    // A batch that moves nothing tells nothing.
    let events = driven.run([Command::Scopes(None)]);
    assert!(views(&events).is_empty(), "{events:?}");
    remove(&path);
}

/// A turn that panics loses the events it made, a `View` among them: the session tells the
/// view again, with no photo, and the next photo's placement, though of the same extent.
#[test]
fn a_panicked_turn_tells_the_view_again() {
    let path = scratch("zoom-panic");
    let mut driven = cut(Driven::new(&[]));
    driven.open(&path);
    driven.run([zoom(ViewScale::Factor(1.0), [0.4, 0.5])]);
    let payload: Box<dyn std::any::Any + Send> = Box::new("a bug");
    let taken = driven.engine.applied;
    let events = driven.engine.recover(payload.as_ref(), taken);
    let state = told(&events);
    assert_eq!(
        (state.view.scale, state.placement),
        (ViewScale::Factor(1.0), None)
    );
    assert_eq!(state.through, taken);
    let events = driven.open(&path);
    let state = told(&events);
    assert_eq!(
        state.placement,
        Some(crate::view::place([84, 62], (40, 40), &state.view))
    );
    remove(&path);
}

/// The centre across that 100% at `x` shows of the synthetic photo, 84 × 62, in `bounds`:
/// 0.238 to 0.762 in 40 × 40, 0.357 to 0.643 in 60 × 40.
fn across(x: f32, bounds: (u32, u32)) -> f32 {
    let view = View {
        scale: ViewScale::Factor(1.0),
        centre: [x, 0.5],
    };
    crate::view::place([84, 62], bounds, &view).centre[0]
}

/// Opens the photo at `path` in the bounds last sent, until it is live or has failed.
fn opened(driven: &mut Driven, path: &Path) -> Vec<Event> {
    let mut events = driven.run([Command::Open(path.to_owned())]);
    events.extend(driven.settle());
    events
}

/// The view's clamp to a photo is the session's once the photo is live, from its going
/// live, a `View` and a `Resize`, and provisional while it opens, so one that fails to
/// open leaves the view as asked. Each case starts at 100% on `wide.ARW`, 1088 × 62, live
/// in 40 × 40 at `from` across, which it shows unclamped; its steps, on the synthetic
/// photo of `path` or one beside it, return the centre across the session then holds,
/// which the next `wide.ARW`'s view fact tells and its first live frame shows.
#[test]
fn a_photo_commits_the_view_s_clamp_once_it_is_live() {
    type Steps = fn(&mut Driven, &Path) -> f32;
    let cases: [(&str, f32, Steps); 5] = [
        ("a photo going live", 0.9, |driven, path| {
            opened(driven, path);
            across(0.9, (40, 40))
        }),
        ("a View while live", 0.5, |driven, path| {
            opened(driven, path);
            driven.run([zoom(ViewScale::Factor(1.0), [0.9, 0.5])]);
            across(0.9, (40, 40))
        }),
        ("a Resize while live", 0.5, |driven, path| {
            opened(driven, path);
            driven.run([zoom(ViewScale::Factor(1.0), [0.3, 0.5])]);
            driven.run([Command::Resize {
                width: 60,
                height: 40,
            }]);
            across(0.3, (60, 40))
        }),
        // Its values place the view at 0.762, then its decode fails: the view as asked is
        // told again, with no placement.
        (
            "a decode failing after the photo's values",
            0.8,
            |driven, path| {
                let events = opened(driven, &path.with_file_name("undecodable.ARW"));
                assert_eq!(failures(&events).len(), 1, "{events:?}");
                let told: Vec<(f32, bool)> = (views(&events).iter())
                    .map(|state| (state.view.centre[0], state.placement.is_some()))
                    .collect();
                assert_eq!(told, [(across(0.8, (40, 40)), true), (0.8, false)]);
                0.8
            },
        ),
        // Told clamped to the opening photo, kept as asked; its decode fails.
        ("a View while a photo opens", 0.5, |driven, path| {
            driven.run([Command::Open(path.with_file_name("undecodable.ARW"))]);
            driven.pump(|_, events| events.iter().any(|e| matches!(e, Event::Opened(_))));
            let events = driven.run([zoom(ViewScale::Factor(1.0), [0.9, 0.5])]);
            assert_eq!(told(&events).view.centre[0], across(0.9, (40, 40)));
            assert_eq!(driven.engine.view.zoom.centre[0], 0.9);
            let events = driven.settle();
            assert_eq!(failures(&events).len(), 1, "{events:?}");
            0.9
        }),
    ];
    for (case, from, steps) in cases {
        let path = scratch("zoom-commit");
        let wide = path.with_file_name("wide.ARW");
        let mut driven = cut(Driven::new(&[]));
        driven.run([
            Command::Open(wide.clone()),
            Command::Resize {
                width: 40,
                height: 40,
            },
        ]);
        driven.settle();
        driven.run([zoom(ViewScale::Factor(1.0), [from, 0.5])]);
        assert_eq!(driven.engine.view.zoom.centre[0], from, "{case}");
        let kept = steps(&mut driven, &path);
        assert_eq!(driven.engine.view.zoom.centre[0], kept, "{case}");
        let events = opened(&mut driven, &wide);
        assert_eq!(values(&events).extent, [1088, 62], "{case}");
        let state = told(&events);
        assert_eq!(state.view.centre[0], kept, "{case}");
        let placement = state.placement.expect("a placement");
        let frame = the_frame(&events);
        let [x, y] = frame.place.origin;
        let region = [x, y, frame.width, frame.height];
        assert_eq!(frame.place.scale, 1.0, "{case}");
        assert!(
            crate::view::covers(region, placement.visible),
            "{case}: {region:?} holds {placement:?}"
        );
        remove(&path);
    }
}

/// Orientation's option for darktable's flip `bits`.
fn orient(bits: u8) -> Command {
    Command::SetControl {
        tool: apertrust_tools::processing::orientation::ORIENTATION.to_owned(),
        control: apertrust_tools::processing::orientation::TRANSFORM.to_owned(),
        value: ControlValue::Choice(u32::from(bits) + 1),
        done: true,
    }
}

/// A turn or a flip maps the view onto the same point of the scene, as the app maps its
/// own centre ([`crate::view::reoriented`]), and the session holds it so: each of
/// darktable's four buttons from each of the eight orientations, at 100% at (0.4, 0.6),
/// off-centre on both axes and inside the edges of the photo, 84 × 62, and of its quarter
/// turn, so the centre told is the mapped one unclamped. The next photo, upright, carries
/// it: its view fact and its first live frame.
#[test]
fn a_turn_maps_the_view_onto_the_same_point_of_the_scene() {
    use apertrust_tools::processing::orientation::{ACTIONS, Orientation as Tool, turn};
    let mut driven = cut(Driven::new(&[&Sample, &Tool]));
    let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) < 1e-6;
    let at = [0.4, 0.6];
    for start in 0..8u8 {
        for action in ACTIONS {
            let to = turn(action, start).expect("a button");
            let case = format!("{start} then {action}, {to}");
            let path = scratch(&format!("zoom-turn-{start}-{action}"));
            driven.open(&path);
            driven.run([orient(start), zoom(ViewScale::Factor(1.0), at)]);
            let events = driven.run([orient(to)]);
            let from = crate::view::Orientation::from_bits(start);
            let mapped = crate::view::reoriented(at, from, crate::view::Orientation::from_bits(to));
            let state = told(&events);
            assert!(near(state.view.centre, mapped), "{case}: {state:?}");
            assert_eq!(driven.engine.view.zoom, state.view, "{case}");
            // The next photo, upright, at the centre the turned one showed.
            let events = opened(&mut driven, &path.with_file_name("next.ARW"));
            assert_eq!(values(&events).extent, [84, 62], "{case}");
            assert_eq!(driven.engine.view.zoom, state.view, "{case}");
            let placement = crate::view::place([84, 62], (40, 40), &state.view);
            if let Some(next) = views(&events).last() {
                assert_eq!(next.view, state.view, "{case}");
            }
            let frame = the_frame(&events);
            let [x, y] = frame.place.origin;
            let region = [x, y, frame.width, frame.height];
            assert!(
                crate::view::covers(region, placement.visible),
                "{case}: {region:?} holds {placement:?}"
            );
            remove(&path);
        }
    }
}

/// A flip in the batch that opens another photo goes with the view: 0.25 across, flipped,
/// is 0.75 on the next photo.
#[test]
fn a_turn_in_the_batch_that_leaves_the_photo_goes_with_the_view() {
    use apertrust_tools::processing::orientation::{Orientation as Tool, turn};
    let path = scratch("zoom-turn-leaving");
    let mut driven = cut(Driven::new(&[&Sample, &Tool]));
    driven.open(&path);
    driven.run([zoom(ViewScale::Factor(1.0), [0.25, 0.5])]);
    let flip = turn("flip_horizontally", 0).expect("a button");
    let next = path.with_file_name("next.ARW");
    let mut events = driven.run([orient(flip), Command::Open(next)]);
    events.extend(driven.settle());
    let last = *views(&events).last().expect("a view fact");
    assert!((last.view.centre[0] - 0.75).abs() < 1e-6, "{last:?}");
    assert!(last.placement.is_some(), "{last:?}");
    assert!((driven.engine.view.zoom.centre[0] - 0.75).abs() < 1e-6);
    remove(&path);
}

/// A `View` in the batch that leaves the photo is never placed on it, so it goes on as
/// asked: 0.9, which the photo, 84 × 62 in 40 × 40, would clamp to 0.762, shows at 0.9 on
/// `wide.ARW`, which shows it whole.
#[test]
fn a_view_in_the_batch_that_leaves_the_photo_goes_on_as_asked() {
    let path = scratch("zoom-view-leaving");
    let mut driven = cut(Driven::new(&[]));
    driven.open(&path);
    let asked = View {
        scale: ViewScale::Factor(1.0),
        centre: [0.9, 0.5],
    };
    let wide = path.with_file_name("wide.ARW");
    let mut events = driven.run([Command::View(asked), Command::Open(wide)]);
    assert_eq!(driven.engine.view.zoom, asked);
    events.extend(driven.settle());
    assert_eq!(values(&events).extent, [1088, 62]);
    assert_eq!(views(&events).last().expect("a view fact").view, asked);
    assert_eq!(driven.engine.view.zoom, asked);
    remove(&path);
}

/// A photo saved flipped, whose Orientation `Hide` hides as it opens, goes
/// live in the orientation it then shows: no turn of the view, which stays as asked.
#[test]
fn an_opening_photo_s_orientation_is_no_turn() {
    use apertrust_tools::processing::orientation::{ORIENTATION, Orientation as Tool, turn};
    let path = scratch("zoom-turn-opening");
    let mut driven = cut(Driven::new(&[&Sample, &Tool]));
    driven.open(&path);
    let flip = turn("flip_horizontally", 0).expect("a button");
    driven.run([orient(flip)]);
    driven.run([Command::Close]);
    driven.writes();
    let asked = View {
        scale: ViewScale::Factor(1.0),
        centre: [0.3, 0.5],
    };
    driven.run([Command::View(asked), Command::Open(path.clone())]);
    driven.pump(|_, events| events.iter().any(|e| matches!(e, Event::Opened(_))));
    driven.run([Command::Hide {
        tool: ORIENTATION.to_owned(),
        hidden: true,
    }]);
    assert_eq!(driven.engine.view.zoom, asked);
    driven.settle();
    assert_eq!(driven.engine.view.zoom, asked);
    remove(&path);
}

/// A photo whose decode reads another orientation than its metadata, the EXIF orientation
/// 6 its metadata missed, goes live in it: no turn of the view, which stays as asked.
#[test]
fn a_decode_s_own_orientation_is_no_turn() {
    let path = scratch("zoom-turn-decode").with_file_name("reoriented.ARW");
    let mut driven = cut(Driven::new(&[&Sample]));
    let asked = View {
        scale: ViewScale::Factor(1.0),
        centre: [0.4, 0.6],
    };
    driven.run([
        Command::View(asked),
        Command::Open(path.clone()),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    let events = driven.settle();
    assert_eq!(values(&events).extent, [62, 84], "{events:?}");
    assert_eq!(driven.engine.view.zoom, asked);
    remove(&path);
}

/// Every other way the orientation of a live photo changes is a turn of the view: an undo
/// of a turn, its redo, `Hide` hiding Orientation and showing it again, and
/// Orientation turned off, its turn left out (decision 115), and on again.
/// Each case asks for 100% at (0.4, 0.6), inside the edges of the photo, 84 × 62, live in
/// 40 × 40, and of its quarter turn, in the orientation shown just before the change, and
/// ends with the view the session holds mapped through it.
#[test]
fn an_undo_a_redo_and_the_eye_turn_the_view() {
    use crate::view::{Orientation, reoriented};
    use apertrust_tools::processing::orientation::{ORIENTATION, Orientation as Tool, turn};
    type Steps = fn(&mut Driven, Command, u8, u8);
    let cw = turn("rotate_90_clockwise", 0).expect("a button");
    let flip = turn("flip_horizontally", 0).expect("a button");
    let at = [0.4, 0.6];
    let none = Orientation::default();
    let (cw_, flip_) = (Orientation::from_bits(cw), Orientation::from_bits(flip));
    let cases: [(&str, Steps, [f32; 2]); 6] = [
        (
            "a turn undone",
            |driven, view, cw, _| {
                driven.run([orient(cw)]);
                driven.run([view]);
                driven.run([Command::Undo]);
            },
            reoriented(at, cw_, none),
        ),
        (
            "a turn redone",
            |driven, view, cw, _| {
                driven.run([orient(cw)]);
                driven.run([Command::Undo]);
                driven.run([view]);
                driven.run([Command::Redo]);
            },
            reoriented(at, none, cw_),
        ),
        (
            "a flip `Hide` hides",
            |driven, view, _, flip| {
                driven.run([orient(flip)]);
                driven.run([view]);
                driven.run([Command::Hide {
                    tool: ORIENTATION.to_owned(),
                    hidden: true,
                }]);
            },
            reoriented(at, flip_, none),
        ),
        (
            "a flip `Hide` shows again",
            |driven, view, _, flip| {
                driven.run([orient(flip)]);
                driven.run([Command::Hide {
                    tool: ORIENTATION.to_owned(),
                    hidden: true,
                }]);
                driven.run([view]);
                driven.run([Command::Hide {
                    tool: ORIENTATION.to_owned(),
                    hidden: false,
                }]);
            },
            reoriented(at, none, flip_),
        ),
        (
            // Orientation turned off leaves its operation out (decision 115): not turned.
            "a turn turned off",
            |driven, view, cw, _| {
                driven.run([orient(cw)]);
                driven.run([view]);
                driven.run([Command::Enable {
                    tool: ORIENTATION.to_owned(),
                    on: false,
                }]);
            },
            reoriented(at, cw_, none),
        ),
        (
            "a turn turned on again",
            |driven, view, cw, _| {
                driven.run([orient(cw)]);
                driven.run([Command::Enable {
                    tool: ORIENTATION.to_owned(),
                    on: false,
                }]);
                driven.run([view]);
                driven.run([Command::Enable {
                    tool: ORIENTATION.to_owned(),
                    on: true,
                }]);
            },
            reoriented(at, none, cw_),
        ),
    ];
    let mut driven = cut(Driven::new(&[&Sample, &Tool]));
    for (case, steps, want) in cases {
        let path = scratch(&format!("zoom-turn-{}", case.replace(' ', "-")));
        driven.open(&path);
        steps(&mut driven, zoom(ViewScale::Factor(1.0), at), cw, flip);
        let centre = driven.engine.view.zoom.centre;
        let near = (centre[0] - want[0]).abs().max((centre[1] - want[1]).abs()) < 1e-6;
        assert!(near, "{case}: {centre:?}, not {want:?}");
        remove(&path);
    }
}

/// A photo that fails to open, or is left while it opens, after its values placed the view,
/// takes that placement with it: the view is told again with none, though at Fit the view
/// itself did not change.
#[test]
fn a_photo_left_before_it_goes_live_takes_its_placement() {
    type Leave = fn(&mut Driven, &Path) -> Vec<Event>;
    let cases: [(&str, &str, Leave); 3] = [
        ("its decode failing", "undecodable.ARW", |driven, _| {
            driven.settle()
        }),
        ("a Close", "synthetic.ARW", |driven, _| {
            driven.run([Command::Close])
        }),
        ("an Open of another", "synthetic.ARW", |driven, path| {
            driven.run([Command::Open(path.with_file_name("next.ARW"))])
        }),
    ];
    for (case, name, leave) in cases {
        let path = scratch("zoom-left-opening").with_file_name(name);
        let mut driven = cut(Driven::new(&[]));
        driven.run([
            Command::Resize {
                width: 40,
                height: 40,
            },
            Command::Open(path.clone()),
        ]);
        let opened = driven.pump(|_, events| events.iter().any(|e| matches!(e, Event::Opened(_))));
        assert!(told(&opened).placement.is_some(), "{case}: {opened:?}");
        let events = leave(&mut driven, &path);
        let state = told(&events);
        assert_eq!(
            (state.view, state.placement),
            (View::default(), None),
            "{case}"
        );
        remove(&path);
    }
}

/// A `Resize` between a photo's metadata and its going live places the view in the new
/// bounds and tells that clamp, but commits nothing until the photo is live.
#[test]
fn a_resize_while_a_photo_opens_is_provisional() {
    let path = scratch("zoom-resize-opening");
    let mut driven = cut(Driven::new(&[]));
    let asked = View {
        scale: ViewScale::Factor(1.0),
        centre: [0.3, 0.5],
    };
    driven.run([
        Command::View(asked),
        Command::Open(path.clone()),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    driven.pump(|_, events| events.iter().any(|e| matches!(e, Event::Opened(_))));
    // 60 × 40 at 100% shows 0.357 to 0.643 of the photo, 84 wide.
    let events = driven.run([Command::Resize {
        width: 60,
        height: 40,
    }]);
    let clamped = crate::view::place([84, 62], (60, 40), &asked).centre;
    assert!(clamped[0] > 0.3);
    assert_eq!(told(&events).view.centre, clamped, "{events:?}");
    assert_eq!(driven.engine.view.zoom, asked);
    driven.settle();
    assert_eq!(driven.engine.view.zoom.centre, clamped);
    remove(&path);
}

/// A photo open for viewing only takes the view as any photo does: its clamp is committed
/// once it is live.
#[test]
fn a_photo_open_for_viewing_only_commits_its_clamp() {
    let path = scratch("zoom-view-only");
    let newer =
        brightened_log("0.9.0").replace(r#"apertrust:version="2""#, r#"apertrust:version="3""#);
    std::fs::write(sidecar::path_for(&path), newer).unwrap();
    let mut driven = cut(Driven::new(&[&Sample]));
    driven.open(&path);
    assert!(driven.engine.open.as_ref().unwrap().view_only.is_some());
    let asked = View {
        scale: ViewScale::Factor(1.0),
        centre: [0.9, 0.5],
    };
    let events = driven.run([Command::View(asked)]);
    let clamped = crate::view::place([84, 62], (40, 40), &asked).centre;
    assert!(clamped[0] < 0.9);
    assert_eq!(told(&events).view.centre, clamped);
    assert_eq!(driven.engine.view.zoom.centre, clamped);
    assert!(driven.writes().is_empty());
    remove(&path);
}

#[test]
fn a_frame_says_its_place_at_fit_and_at_fill() {
    let path = scratch("zoom-frame");
    let mut driven = cut(Driven::new(&[&Sample]));
    let events = driven.open(&path);
    let extent = values(&events).extent;
    let fitted = FramePlace {
        scale: 40.0 / 84.0,
        origin: [0, 0],
        extent,
    };
    assert_eq!(extent, [84, 62]);
    assert_eq!(the_frame(&events).place, fitted);
    // Its pixels are the viewport's as it rendered them before the view.
    assert!(frame(&driven.gpu, &events) == direct(&driven.gpu, &[], &[]));
    // At Fill, between Fit and 100%, the photo's height fills the bounds: the detail at
    // Fill's scale, its region round the visible rectangle at its left, the fitted frame
    // beside it.
    let events = driven.run([
        zoom(ViewScale::Fill, [0.1, 0.1]),
        set("brightness", ControlValue::Number(0.5), false),
    ]);
    let scale = 40.0 / 62.0;
    let region = region_of(ViewScale::Fill, [0.1, 0.1]);
    let frame = the_frame(&events);
    let place = FramePlace {
        scale,
        origin: [region[0], region[1]],
        extent,
    };
    assert_eq!(frame.place, place);
    assert_eq!([frame.width, frame.height], [region[2], region[3]]);
    let exposure = [("exposure", "exposure", Value::Float(0.7 + 0.5))];
    let detail = direct_detail_at(&driven.gpu, &exposure, region, scale);
    assert!(frame_bytes(&driven.gpu, frame) == detail);
    let (_, fitted) = with_overview(&mut driven, &events);
    assert!(overview(&driven.gpu, &fitted) == direct(&driven.gpu, &[], &exposure));
    remove(&path);
}

/// The default pipeline on the synthetic photo with `settings`, as [`direct`] renders it.
fn default_instances(settings: &[(&str, &str, Value)]) -> Vec<Instance<'static>> {
    let ids = [
        "rawprepare",
        "temperature",
        "highlights",
        "demosaic",
        "exposure",
        "colorin",
        "channelmixerrgb",
        "agx",
        "colorout",
    ];
    (ids.iter())
        .map(|id| {
            let operation = apertrust_operations::operation(id).expect("an operation");
            let mut params = ParamValues::new();
            for &(op, name, ref value) in settings {
                if op == *id {
                    params.set(name, value.clone());
                }
            }
            Instance {
                operation,
                params,
                number: 0,
                second_slot: false,
            }
        })
        .collect()
}

/// A fresh detail pipeline's frame of `region` at 100% with `settings`, over a fresh
/// fitted viewport's demosaic image, as [`direct`] renders the fitted frame: its bytes.
fn direct_detail(gpu: &GpuContext, settings: &[(&str, &str, Value)], region: [u32; 4]) -> Vec<u8> {
    direct_detail_at(gpu, settings, region, 1.0)
}

/// [`direct_detail`] at `scale`.
fn direct_detail_at(
    gpu: &GpuContext,
    settings: &[(&str, &str, Value)],
    region: [u32; 4],
    scale: f64,
) -> Vec<u8> {
    let instances = default_instances(settings);
    let image = testing::image();
    let input = GpuImage::upload_mosaic(gpu, 96, 72, &testing::mosaic()).unwrap();
    let limits = Limits::of(gpu);
    let pipe = Pipe::Viewport {
        width: 40,
        height: 40,
    };
    let plan = pipeline::plan(&instances, &image, input.desc(), pipe, &limits).unwrap();
    let mut fitted = pollster::block_on(Pipeline::new(gpu, plan, input)).unwrap();
    // Both in one submission, against which the session's frames in chunks are checked.
    fitted.set_chunking(Chunking::Whole);
    fitted.render(gpu).unwrap();
    let (source, key) = fitted.demosaiced().expect("demosaic's image");
    let pipe = Pipe::Detail { region, scale };
    let plan = pipeline::plan(&instances, &image, source.desc(), pipe, &limits)
        .unwrap()
        .keyed_on(key);
    let mut detail = pollster::block_on(Pipeline::new(gpu, plan, source)).unwrap();
    detail.render(gpu).unwrap();
    bytemuck::cast_slice(&detail.output().download(gpu).unwrap()).to_vec()
}

/// The bytes of `frame`'s buffer.
pub(super) fn frame_bytes(gpu: &GpuContext, frame: &Frame) -> Vec<u8> {
    read_buffer(gpu, &frame.buffer, frame.buffer.size()).expect("it reads back")
}

/// The bytes of a frame's overview, the fitted frame beside it.
pub(super) fn overview(gpu: &GpuContext, frame: &Frame) -> Vec<u8> {
    let overview = frame
        .overview
        .as_ref()
        .expect("the fitted frame beside the detail");
    read_buffer(gpu, &overview.buffer, overview.buffer.size()).expect("it reads back")
}

/// The region the detail renders for `view` of the synthetic photo, 84 × 62, in 40 × 40,
/// with darktable's margin, from no region kept.
fn region_of(scale: ViewScale, centre: [f32; 2]) -> [u32; 4] {
    let view = View { scale, centre };
    let placed = crate::view::zoomed([84, 62], (40, 40), &view).expect("a detail");
    crate::view::rendered(&placed, ANTICIPATE_MOVE, u64::MAX).expect("a region")
}

/// The labels a render gives the passes of `plan`, in dispatch order.
fn labels(plan: &pipeline::Plan) -> Vec<&'static str> {
    (plan.passes())
        .map(|(op, pass)| {
            if pass.entry_point == "main" {
                op.id
            } else {
                pass.entry_point
            }
        })
        .collect()
}

/// The passes `frame`'s render ran, by their labels.
fn ran(frame: &Frame) -> Vec<&'static str> {
    frame.timings.passes.iter().map(|(name, _)| *name).collect()
}

/// The frame among `events`, and where it went out without its overview the frame of the
/// turn that follows it, which carries it.
pub(super) fn with_overview(driven: &mut Driven, events: &[Event]) -> (Frame, Frame) {
    let frame = the_frame(events).clone();
    if frame.overview.is_some() {
        return (frame.clone(), frame);
    }
    let followed = driven.idle_turn();
    let fitted = the_frame(&followed).clone();
    assert_eq!(fitted.through, frame.through);
    assert!(fitted.buffer == frame.buffer, "the detail published again");
    (frame, fitted)
}

#[test]
fn a_view_at_100_renders_the_detail_first_and_the_fitted_frame_after_it() {
    let path = scratch("detail-both");
    let mut driven = cut(Driven::new(&[&Sample]));
    driven.open(&path);
    let events = driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    // 40 × 40 of the 84 × 62 photo round its centre, at scale 1, with its margin: 48 × 48
    // rounded up to the grid, 64, then to the photo's height, against its top left.
    let region = [0, 0, 64, 62];
    assert_eq!(region_of(ViewScale::Factor(1.0), [0.5, 0.5]), region);
    let frame = the_frame(&events);
    let place = FramePlace {
        scale: 1.0,
        origin: [0, 0],
        extent: [84, 62],
    };
    assert_eq!((frame.place, frame.width, frame.height), (place, 64, 62));
    assert!(frame_bytes(&driven.gpu, frame) == direct_detail(&driven.gpu, &[], region));

    // A change of the edit while zoomed: the detail from exposure, alone, in its chunks,
    // its frame with no overview, so nothing shows the fitted frame of the edit before.
    let turns = driven.gpu.gate.turns();
    let events = driven.run([set("brightness", ControlValue::Number(0.5), false)]);
    let (_, detail) = chunks(&driven);
    assert!(detail > 1, "{detail} chunks");
    assert_eq!(driven.gpu.gate.turns() - turns, detail, "{events:?}");
    let frame = the_frame(&events);
    assert_eq!((frame.place, frame.width, frame.height), (place, 64, 62));
    assert!(frame.overview.is_none());
    let passes = ran(frame);
    let detail = labels(
        driven
            .engine
            .open
            .as_ref()
            .unwrap()
            .viewport
            .detail
            .as_ref()
            .unwrap()
            .pipeline
            .plan(),
    );
    assert_eq!(passes, detail[detail.len() - passes.len()..]);
    assert_eq!(passes.iter().filter(|&&name| name == "exposure").count(), 1);
    // The frame is a fresh detail pipeline's.
    let exposure = [("exposure", "exposure", Value::Float(0.7 + 0.5))];
    assert!(frame_bytes(&driven.gpu, frame) == direct_detail(&driven.gpu, &exposure, region));
    // The next turn with nothing to take: the fitted pipeline from exposure, alone, in its
    // chunks, the detail published again beside it; its overview a fresh fitted
    // viewport's.
    let (through, buffer) = (frame.through, frame.buffer.clone());
    let turns = driven.gpu.gate.turns();
    let events = driven.idle_turn();
    let (fitted, _) = chunks(&driven);
    assert!(fitted > 1, "{fitted} chunks");
    assert_eq!(driven.gpu.gate.turns() - turns, fitted, "{events:?}");
    let frame = the_frame(&events);
    assert_eq!(
        (frame.through, &frame.buffer, frame.place),
        (through, &buffer, place)
    );
    assert_eq!(
        ran(frame)
            .iter()
            .filter(|&&name| name == "exposure")
            .count(),
        1
    );
    let fitted = frame.overview.as_ref().expect("an overview");
    assert_eq!((fitted.width, fitted.height), (40, 30));
    assert!(overview(&driven.gpu, frame) == direct(&driven.gpu, &[], &exposure));
    // Then nothing more.
    let events = driven.idle_turn();
    assert!(!kinds(&events).contains(&"frame"), "{events:?}");
    // Back at Fit, the fitted frame alone.
    let events = driven.run([zoom(ViewScale::Fit, [0.5, 0.5])]);
    let frame = the_frame(&events);
    assert!(frame.overview.is_none());
    assert_eq!(frame.place, FramePlace::fitted([84, 62], (40, 40)));
    assert!(frame_bytes(&driven.gpu, frame) == direct(&driven.gpu, &[], &exposure));
    remove(&path);
}

#[test]
fn a_view_change_renders_the_detail_alone() {
    let path = scratch("detail-alone");
    let mut driven = cut(Driven::new(&[&Sample]));
    driven.open(&path);
    driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    // A pan past the margin: one view, one frame, from the detail's copy of its new
    // region, with no pass of the fitted pipeline.
    let events = driven.run([zoom(ViewScale::Factor(1.0), [0.8, 0.5])]);
    assert_eq!(kinds(&events), ["view", "frame"], "{events:?}");
    let frame = the_frame(&events);
    let open = driven.engine.open.as_ref().expect("a photo open");
    let detail = (open.viewport.detail.as_ref()).expect("the detail pipeline");
    assert_eq!(ran(frame), labels(detail.pipeline.plan()));
    let region = region_of(ViewScale::Factor(1.0), [0.8, 0.5]);
    assert_eq!(frame.place.origin, [region[0], region[1]]);
    assert!(frame_bytes(&driven.gpu, frame) == direct_detail(&driven.gpu, &[], region));
    // The same view again renders nothing, and is answered so: no later render refuses it.
    let events = driven.run([zoom(ViewScale::Factor(1.0), [0.8, 0.5])]);
    assert!(events.is_empty(), "{events:?}");
    assert_eq!(driven.engine.view.asked, None);
    remove(&path);
}

/// The scopes' readings and the Colour picker's readings that have arrived, waiting for
/// those on their way.
fn measured(driven: &mut Driven) -> (Vec<Reading>, Vec<PickerReading>) {
    let scopes = driven.readings();
    let start = Instant::now();
    let mut picks = Vec::new();
    loop {
        for event in driven.engine.picked() {
            if let Event::Picker {
                reading: Some(reading),
                ..
            } = event
            {
                picks.push(reading);
            }
        }
        if !driven.engine.pickers.pending() {
            return (scopes, picks);
        }
        assert!(start.elapsed() < TEST_WAIT, "no reading");
        std::thread::sleep(POLL_INTERVAL);
    }
}

#[test]
fn the_scopes_and_the_colour_picker_read_the_overview() {
    let path = scratch("detail-measured");
    let mut driven = cut(Driven::new(&[&Sample]));
    driven.open(&path);
    let colour_picker = Command::PhotoMode(PhotoModeCommand::On {
        mode: PhotoModeRef::ColourPicker,
        area: true,
        keys: PickKeys::default(),
        settings: Vec::new(),
        channel: None,
    });
    driven.run([Command::Scopes(Some(Graphs::default())), colour_picker]);
    measured(&mut driven);
    // The same edit at 100% and at Fit: the same counts and the same sample, each of
    // the whole photo at the fitted scale.
    let brightness = |value| set("brightness", ControlValue::Number(value), false);
    let mut readings = Vec::new();
    for scale in [ViewScale::Factor(1.0), ViewScale::Fit] {
        driven.run([zoom(scale, [0.3, 0.6])]);
        measured(&mut driven);
        let zoomed = scale != ViewScale::Fit;
        let events = driven.run([brightness(0.2)]);
        if zoomed {
            with_overview(&mut driven, &events);
        }
        measured(&mut driven);
        let events = driven.run([brightness(0.5)]);
        // At 100% the detail's frame goes out first, with no overview, nothing counted or
        // sampled on it, and the fitted frame, which they read, after it, of the same edit;
        // at Fit the frame is the fitted one, with no overview either.
        let through = the_frame(&events).through;
        assert!(the_frame(&events).overview.is_none());
        if zoomed {
            let (scopes, picks) = measured(&mut driven);
            assert!(
                scopes.is_empty() && picks.is_empty(),
                "{scopes:?}, {picks:?}"
            );
            with_overview(&mut driven, &events);
        }
        let (scopes, picks) = measured(&mut driven);
        let ([scope], [pick]) = (&scopes[..], &picks[..]) else {
            panic!("one of each: {scopes:?}, {picks:?}");
        };
        assert_eq!((scope.through, pick.through), (through, through));
        assert_eq!((scope.width, scope.height), (40, 30));
        readings.push((scope.totals, pick.frame));
    }
    assert_eq!(readings[0], readings[1]);
    remove(&path);
}

#[test]
fn a_white_balance_change_at_100_runs_the_raw_stage_once() {
    let path = scratch("detail-white-balance");
    let mut driven = cut(Driven::new(&[&Sample]));
    driven.open(&path);
    let centre = [0.6, 0.4];
    driven.run([zoom(ViewScale::Factor(1.0), centre)]);
    // Camera reference, the D65 coefficients: As shot applies the photo's own whatever
    // the stored ones, so a coefficient alone would change nothing.
    let red = ("temperature", "preset", camera_reference());
    let events = driven.run([Command::Set {
        operation: red.0.to_owned(),
        param: red.1.to_owned(),
        value: red.2.clone(),
        instance: 0,
    }]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let frame = the_frame(&events);
    let passes = ran(frame);
    for raw_stage in ["rawprepare", "temperature", "opposed_mask", "downscale"] {
        let times = passes.iter().filter(|&&name| name == raw_stage).count();
        assert_eq!(times, 1, "{raw_stage} in {passes:?}");
    }
    let region = region_of(ViewScale::Factor(1.0), centre);
    assert!(
        frame_bytes(&driven.gpu, frame)
            == direct_detail(&driven.gpu, std::slice::from_ref(&red), region)
    );
    assert!(overview(&driven.gpu, frame) == direct(&driven.gpu, &[], &[red]));
    remove(&path);
}

/// `temperature`'s Camera reference, which applies the D65 coefficients.
fn camera_reference() -> Value {
    Value::Choice(apertrust_operations::temperature::D65)
}

fn haze(strength: f32) -> Command {
    Command::SetControl {
        tool: "haze_removal".into(),
        control: "strength".into(),
        value: ControlValue::Number(strength),
        done: false,
    }
}

/// The frame and the overview a session renders zoomed to 100% at `centre` after
/// `commands`, from Fit: what any session's frame of that edit and view is.
fn zoomed_after(
    tools: &'static [&'static dyn ProcessingTool],
    commands: &[Command],
    centre: [f32; 2],
) -> (Vec<u8>, Vec<u8>) {
    let path = scratch("detail-first-afresh");
    let mut driven = whole(Driven::new(tools));
    driven.open(&path);
    driven.run(commands.to_vec());
    let events = driven.run([zoom(ViewScale::Factor(1.0), centre)]);
    let frame = the_frame(&events);
    let bytes = (
        frame_bytes(&driven.gpu, frame),
        overview(&driven.gpu, frame),
    );
    remove(&path);
    bytes
}

#[test]
fn a_change_at_100_renders_the_detail_first_where_the_fitted_passes_write_nothing_it_reads() {
    // At 100% on the synthetic photo with haze removal, whose estimate at full resolution
    // the detail borrows from the fitted pipeline (decision 99): a change that leaves the
    // detail's source and that estimate as they are publishes the detail's frame first,
    // with no overview, and the fitted frame in the next turn; one that changes either
    // renders both in one frame. Every frame and overview are those of a session that
    // zooms after the same changes.
    let camera_reference = Command::Set {
        operation: "temperature".to_owned(),
        param: "preset".to_owned(),
        value: camera_reference(),
        instance: 0,
    };
    let cases = [
        // What changes, the command, whether the detail goes first.
        (
            "exposure, after the estimate",
            set("brightness", ControlValue::Number(0.5), false),
            true,
        ),
        (
            "haze removal's strength, the estimate kept",
            haze(0.4),
            true,
        ),
        ("the strength's sign, the estimate again", haze(-0.3), false),
        (
            "white balance, the detail's source again",
            camera_reference,
            false,
        ),
        (
            "exposure again",
            set("brightness", ControlValue::Number(0.2), false),
            true,
        ),
    ];
    static TOOLS: [&dyn ProcessingTool; 2] = [
        &Sample,
        &apertrust_tools::processing::haze_removal::HazeRemoval,
    ];
    let centre = [0.4, 0.6];
    let path = scratch("detail-first");
    let mut driven = cut(Driven::new(&TOOLS));
    driven.open(&path);
    let mut applied = vec![haze(0.3)];
    driven.run(applied.clone());
    driven.run([zoom(ViewScale::Factor(1.0), centre)]);
    for (what, command, first) in cases {
        let events = driven.run([command.clone()]);
        applied.push(command);
        assert!(failures(&events).is_empty(), "{what}: {events:?}");
        assert_eq!(the_frame(&events).overview.is_none(), first, "{what}");
        let (frame, fitted) = with_overview(&mut driven, &events);
        if !first {
            assert!(!kinds(&driven.idle_turn()).contains(&"frame"), "{what}");
        }
        let expected = zoomed_after(&TOOLS, &applied, centre);
        let rendered = (
            frame_bytes(&driven.gpu, &frame),
            overview(&driven.gpu, &fitted),
        );
        assert!(rendered.0 == expected.0, "{what}: the detail");
        assert!(rendered.1 == expected.1, "{what}: the overview");
    }
    remove(&path);
}

#[test]
fn a_drag_at_100_renders_both_once_the_fitted_frame_has_waited() {
    // Changes that keep coming leave the fitted frame behind at most `OVERVIEW_LAG`, from
    // the first command its detail answered: the next frame then renders both.
    let path = scratch("detail-lag");
    let mut driven = cut(Driven::new(&[&Sample]));
    driven.open(&path);
    driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    let brightness = |value| set("brightness", ControlValue::Number(value), false);
    let events = driven.run([brightness(0.3)]);
    assert!(the_frame(&events).overview.is_none());
    // The fitted frame follows once nothing waits.
    assert!(kinds(&driven.idle_turn()).contains(&"frame"));
    // A detail frame answering a command sent the lag ago, then the drag's next command:
    // both in one frame, each in its chunks.
    let long_ago = Instant::now() - OVERVIEW_LAG;
    let events = driven.run_at(long_ago, [brightness(0.5)]);
    assert!(
        the_frame(&events).overview.is_none(),
        "a first detail frame"
    );
    let turns = driven.gpu.gate.turns();
    let events = driven.run([brightness(0.6)]);
    let (fitted, detail) = chunks(&driven);
    assert_eq!(driven.gpu.gate.turns() - turns, fitted + detail);
    let frame = the_frame(&events);
    assert_eq!(
        ran(frame)
            .iter()
            .filter(|&&name| name == "exposure")
            .count(),
        2
    );
    let exposure = [("exposure", "exposure", Value::Float(0.7 + 0.6))];
    assert!(overview(&driven.gpu, frame) == direct(&driven.gpu, &[], &exposure));
    assert!(!kinds(&driven.idle_turn()).contains(&"frame"));
    remove(&path);
}

#[test]
fn a_fitted_frame_that_fails_is_tried_again_a_few_times() {
    // A GPU error rendering the fitted frame that follows the detail: reported, and tried
    // again after a stale frame's wait, never before, up to three times in a row; a
    // healthy turn then publishes it, the overview a fresh fitted viewport's (decision
    // 99). A change whose render fails leaves it owed too.
    let path = scratch("detail-retry");
    let mut driven = cut(Driven::new(&[&Sample]));
    driven.open(&path);
    driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    let events = driven.run([set("brightness", ControlValue::Number(0.5), false)]);
    assert!(the_frame(&events).overview.is_none());
    driven.engine.seams.poison = Some(Poison::Always);
    let failed = |events: &[Event]| matches!(failures(events)[..], [SessionError::Gpu(_)]);
    for _ in 0..2 {
        let events = driven.idle_turn();
        assert!(failed(&events), "{events:?}");
        let wait = driven.engine.overview_wait().expect("due again");
        assert!(
            wait > Duration::ZERO && wait <= STALE_FRAME_RETRY,
            "{wait:?}"
        );
        // Not before then.
        assert!(failures(&driven.idle_turn()).is_empty());
        std::thread::sleep(wait);
    }
    // Healthy: the pipelines the error dropped are built again, the detail first.
    driven.engine.seams.poison = None;
    let events = driven.idle_turn();
    let (_, fitted) = with_overview(&mut driven, &events);
    let exposure = [("exposure", "exposure", Value::Float(0.7 + 0.5))];
    assert!(overview(&driven.gpu, &fitted) == direct(&driven.gpu, &[], &exposure));
    assert_eq!(driven.engine.overview_wait(), None);
    // A change whose render fails, the fitted frame owed: still owed, tried in the same
    // turn, then twice more, the third failure in a row leaving it to the next change.
    let events = driven.run([set("brightness", ControlValue::Number(0.6), false)]);
    assert!(the_frame(&events).overview.is_none());
    driven.engine.seams.poison = Some(Poison::Always);
    let change = set("brightness", ControlValue::Number(0.7), false);
    let events = driven
        .engine
        .turn(vec![(Instant::now(), change)], None, &mut || false);
    assert!(
        failures(&events).len() == 2,
        "the change's and the fitted frame's: {events:?}"
    );
    for _ in 1..STALE_FRAME_TRIES {
        let wait = driven.engine.overview_wait().expect("due again");
        std::thread::sleep(wait);
        assert!(failed(&driven.idle_turn()));
    }
    assert_eq!(driven.engine.overview_wait(), None);
    remove(&path);
}

/// The tone equalizer on, as its blending turns it on.
pub(super) fn tone_equalizer() -> Command {
    Command::SetControl {
        tool: "tone_equalizer".into(),
        control: "smoothing_size".into(),
        value: ControlValue::Number(10.0),
        done: true,
    }
}

static WITH_TONE_EQUALIZER: [&dyn ProcessingTool; 2] = [
    &Sample,
    &apertrust_tools::processing::tone_equalizer::ToneEqualizer,
];

#[test]
fn a_small_budget_drops_the_full_resolution_image_and_keeps_the_detail_exact() {
    // At a budget just under both pipelines' untiled buffers, the fitted pipeline gives
    // up demosaic's full-resolution image and tiles, the detail starting from the raw
    // stage's output it keeps (decision 99); each frame and overview are those of a
    // session within the default budget, bit for bit: Bayer and X-Trans, at 100% and at
    // Fill, with no whole-image operation and with the tone equalizer, whose round then
    // runs from the mosaic.
    let photos = ["synthetic.ARW", "xtrans.ARW"];
    let scales = [ViewScale::Factor(1.0), ViewScale::Fill];
    let edits: [&[Command]; 2] = [&[], &[tone_equalizer()]];
    for (photo, scale, edit) in every(&photos, &scales, &edits) {
        let case = format!("{photo} at {scale:?} with {} commands", edit.len());
        // A folder each, as the change done saves the edit beside the photo.
        let paths = ["detail-budget", "detail-budget-small"]
            .map(|name| scratch(name).with_file_name(photo));
        let view = zoom(*scale, [0.4, 0.6]);
        let brightness = set("brightness", ControlValue::Number(0.5), true);
        let frames = |driven: &mut Driven, path: &Path| {
            driven.open(path);
            driven.run(edit.to_vec());
            let mut bytes = Vec::new();
            for command in [view.clone(), brightness.clone()] {
                let events = driven.run([command]);
                assert!(failures(&events).is_empty(), "{case}: {events:?}");
                let (frame, fitted) = with_overview(driven, &events);
                bytes.push(frame_bytes(&driven.gpu, &frame));
                bytes.push(overview(&driven.gpu, &fitted));
            }
            bytes
        };
        let mut untiled = whole(Driven::new(&WITH_TONE_EQUALIZER));
        let expected = frames(&mut untiled, &paths[0]);
        let (fitted, Some(detail), reserved) = taken(&untiled) else {
            panic!("{case}: a detail");
        };
        let open = untiled.engine.open.as_ref().unwrap();
        assert!(
            (open.viewport.pipeline.as_ref())
                .unwrap()
                .plan()
                .tiled
                .is_none(),
            "{case}"
        );
        let mut small = cut(Driven::within(
            &WITH_TONE_EQUALIZER,
            reserved + fitted + detail - 1,
        ));
        let rendered = frames(&mut small, &paths[1]);
        let open = small.engine.open.as_ref().unwrap();
        assert!(
            (open.viewport.pipeline.as_ref())
                .unwrap()
                .plan()
                .tiled
                .is_some(),
            "{case}"
        );
        let source = (open.viewport.detail.as_ref())
            .unwrap()
            .pipeline
            .plan()
            .input
            .format;
        assert_eq!(source, apertrust_plugin::Format::Mosaic, "{case}");
        assert!(rendered == expected, "{case}");
        for path in &paths {
            remove(path);
        }
    }
}

/// A tool with whole-image passes turned off while zoomed leaves the fitted pipeline as it
/// was beside the detail, its parked result counted at what it takes with the tool on
/// (#1106): tiled beside the tone equalizer at a budget just under both pipelines, it
/// stays tiled with the tool off, where its kept mask alone would let it go whole, and
/// turning the tool on again renders no fitted frame from the raw stage.
#[test]
fn a_tool_turned_off_while_zoomed_leaves_the_fitted_pipeline_as_it_was() {
    // The large synthetic photo, where tiling the fitted pipeline frees its full-resolution
    // image, far more than the detail over the raw stage's output adds, as on a camera's.
    let path = scratch("detail-off-fitted").with_file_name("thumbnail-large.ARW");
    std::fs::write(&path, b"synthetic raw, large").unwrap();
    let view = zoom(ViewScale::Factor(1.0), [0.4, 0.6]);
    let mut untiled = whole(Driven::new(&WITH_TONE_EQUALIZER));
    open_large(&mut untiled, &path);
    untiled.run([tone_equalizer()]);
    untiled.run([view.clone()]);
    untiled.idle_turn();
    let (fitted, Some(detail), reserved) = taken(&untiled) else {
        panic!("a detail");
    };
    drop(untiled);
    let mut small = cut(Driven::within(
        &WITH_TONE_EQUALIZER,
        reserved + fitted + detail - 1,
    ));
    open_large(&mut small, &path);
    small.run([tone_equalizer()]);
    small.run([view]);
    small.idle_turn();
    let tiled = |driven: &Driven| {
        let open = driven.engine.open.as_ref().unwrap();
        (open.viewport.pipeline.as_ref().unwrap().plan().tiled).is_some()
    };
    assert!(tiled(&small), "tiled beside the tone equalizer");
    // The tool turned off, then on, each with the turn after it, which renders the fitted
    // frame the detail's went out without: the fitted pipeline stays tiled, rendering from
    // the raw stage's output it keeps, so no pass of the raw stage runs.
    for on in [false, true] {
        let mut events = small.run([Command::Enable {
            tool: "tone_equalizer".into(),
            on,
        }]);
        assert!(failures(&events).is_empty(), "{events:?}");
        events.extend(small.idle_turn());
        assert!(
            tiled(&small),
            "tiled with the tool {}",
            if on { "on" } else { "off" }
        );
        let passes: Vec<&str> = (events.iter())
            .filter_map(|event| match event {
                Event::Frame(frame) => Some(ran(frame)),
                _ => None,
            })
            .flatten()
            .collect();
        assert!(!passes.is_empty(), "renders");
        let raw_stage = |pass: &&str| ["rawprepare", "temperature"].contains(pass);
        assert!(!passes.iter().any(raw_stage), "{passes:?}");
    }
    remove(&path);
}

/// The large synthetic photo at `path` opened, its viewport 40 pixels square.
fn open_large(driven: &mut Driven, path: &Path) {
    driven.run([
        Command::Open(path.to_owned()),
        Command::Resize {
            width: 40,
            height: 40,
        },
    ]);
    let events = driven.settle();
    assert!(failures(&events).is_empty(), "{events:?}");
}

/// Every combination of `a`, `b` and `c`, in order.
fn every<'a, A, B, C>(
    a: &'a [A],
    b: &'a [B],
    c: &'a [C],
) -> impl Iterator<Item = (&'a A, &'a B, &'a C)> {
    a.iter()
        .flat_map(move |a| b.iter().flat_map(move |b| c.iter().map(move |c| (a, b, c))))
}

#[test]
fn at_fit_the_detail_is_freed_first() {
    // Back at Fit, a larger viewport that the fitted pipeline fits alone but not beside
    // the detail kept frees the detail, the fitted plan still untiled; going back to
    // 100% builds it again, its frame a session's that never let it go (decision 99).
    let path = scratch("detail-freed");
    let larger = Command::Resize {
        width: 80,
        height: 80,
    };
    let at_100 = zoom(ViewScale::Factor(1.0), [0.5, 0.5]);
    let fit = zoom(ViewScale::Fit, [0.5, 0.5]);
    // Within the default budget: what each pipeline takes.
    let mut roomy = whole(Driven::new(&[&Sample]));
    roomy.open(&path);
    roomy.run([at_100.clone()]);
    let (_, Some(detail), _) = taken(&roomy) else {
        panic!("a detail");
    };
    roomy.run([fit.clone(), larger.clone()]);
    let (fitted, kept, reserved) = taken(&roomy);
    assert_eq!(kept, Some(detail), "kept at Fit within the default budget");
    let events = roomy.run([at_100.clone()]);
    let expected = frame_bytes(&roomy.gpu, the_frame(&events));

    let mut driven = cut(Driven::within(&[&Sample], reserved + fitted + detail - 1));
    driven.open(&path);
    driven.run([at_100.clone()]);
    assert!(taken(&driven).1.is_some(), "the detail at 100%");
    driven.run([fit, larger]);
    let open = driven.engine.open.as_ref().unwrap();
    assert!(open.viewport.detail.is_none(), "the detail freed");
    assert!(
        (open.viewport.pipeline.as_ref())
            .unwrap()
            .plan()
            .tiled
            .is_none()
    );
    let events = driven.run([at_100]);
    assert!(taken(&driven).1.is_some(), "the detail built again");
    assert!(frame_bytes(&driven.gpu, the_frame(&events)) == expected);
    remove(&path);
}

/// The keys of the whole-image results the open photo's detail holds.
pub(super) fn held(driven: &Driven) -> Vec<(&'static str, Option<u64>)> {
    let open = driven.engine.open.as_ref().expect("a photo open");
    (open.viewport.detail.as_ref())
        .expect("the detail")
        .results
        .keys()
}

#[test]
fn a_view_at_100_with_the_tone_equalizer_renders_its_round() {
    // The tone equalizer's mask in a round over the whole image, before the detail's passes,
    // held by a key with no region in it: a change
    // upstream runs it again, and a pan none (decision 99).
    let path = scratch("detail-round");
    let mut driven = cut(Driven::new(&[
        &Sample,
        &apertrust_tools::processing::tone_equalizer::ToneEqualizer,
    ]));
    driven.open(&path);
    driven.run([Command::SetControl {
        tool: "tone_equalizer".into(),
        control: "smoothing_size".into(),
        value: ControlValue::Number(10.0),
        done: true,
    }]);
    let at_100 = |events: &[Event]| {
        assert!(failures(events).is_empty(), "{events:?}");
        let frame = the_frame(events);
        assert_eq!(frame.place.scale, 1.0, "the detail's frame");
    };
    let events = driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    at_100(&events);
    let [("toneequal", Some(first))] = held(&driven)[..] else {
        panic!("the mask held: {:?}", held(&driven));
    };
    // Exposure, before the tone equalizer, a change done: the round again, into the same
    // buffers.
    let turns = driven.gpu.gate.turns();
    let events = driven.run([set("brightness", ControlValue::Number(0.5), true)]);
    at_100(&events);
    assert!(
        driven.gpu.gate.turns() - turns > 1,
        "the round's tiles, then the detail"
    );
    let [("toneequal", Some(changed))] = held(&driven)[..] else {
        panic!("the mask held: {:?}", held(&driven));
    };
    assert_ne!(changed, first);
    // The fitted frame the detail went out without, rendered now, as the engine thread does
    // once nothing waits: else a pan `OVERVIEW_LAG` after the change renders it too.
    driven.idle_turn();
    // A pan past the margin: the region's passes alone, in their chunks.
    let turns = driven.gpu.gate.turns();
    let events = driven.run([zoom(ViewScale::Factor(1.0), [0.8, 0.5])]);
    at_100(&events);
    assert_eq!(driven.gpu.gate.turns() - turns, chunks(&driven).1);
    assert_eq!(held(&driven), [("toneequal", Some(changed))]);
    remove(&path);
}

/// A tool with whole-image passes turned off and on again while zoomed keeps its result
/// (#1079): on again with the same values its round does not run, and the frame is the one
/// it rendered before; with other values, its round runs.
#[test]
fn a_tool_turned_off_and_on_again_while_zoomed_runs_no_round() {
    let path = scratch("detail-round-off-on");
    let mut driven = cut(Driven::new(&[
        &Sample,
        &apertrust_tools::processing::tone_equalizer::ToneEqualizer,
    ]));
    driven.open(&path);
    let blending = |value| Command::SetControl {
        tool: "tone_equalizer".into(),
        control: "smoothing_size".into(),
        value: ControlValue::Number(value),
        done: true,
    };
    let enable = |on| Command::Enable {
        tool: "tone_equalizer".into(),
        on,
    };
    driven.run([blending(10.0)]);
    let events = driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    let before = frame_bytes(&driven.gpu, the_frame(&events));
    let [("toneequal", Some(mask))] = held(&driven)[..] else {
        panic!("the mask held: {:?}", held(&driven));
    };
    let rounds = |driven: &Driven| driven.engine.seams.rounds_ran.len();
    let ran = rounds(&driven);
    let events = driven.run([enable(false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(held(&driven).is_empty(), "nothing the plan runs");
    let events = driven.run([enable(true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(rounds(&driven), ran, "no round on again");
    assert_eq!(held(&driven), [("toneequal", Some(mask))]);
    assert!(frame_bytes(&driven.gpu, the_frame(&events)) == before);
    // Off, then another value, which turns it on again: its round runs.
    driven.run([enable(false)]);
    driven.run([blending(20.0)]);
    assert_eq!(rounds(&driven), ran + 1, "a round for the new value");
    let [("toneequal", Some(changed))] = held(&driven)[..] else {
        panic!("the mask held: {:?}", held(&driven));
    };
    assert_ne!(changed, mask);
    remove(&path);
}

/// The results parked beside a round that fits beside them stay: the tone equalizer
/// turned off parks its mask while Soften, after it, runs its round again, and turned on
/// again it takes the mask back, only Soften's round running.
#[test]
fn a_round_that_fits_beside_the_parked_results_keeps_them() {
    use apertrust_tools::processing::soften::Soften;
    let path = scratch("detail-round-parked");
    let mut driven = cut(Driven::new(&[
        &Sample,
        &apertrust_tools::processing::tone_equalizer::ToneEqualizer,
        &Soften,
    ]));
    driven.open(&path);
    let soften = Command::SetControl {
        tool: "soften".into(),
        control: "mix".into(),
        value: ControlValue::Number(40.0),
        done: true,
    };
    let enable = |on| Command::Enable {
        tool: "tone_equalizer".into(),
        on,
    };
    driven.run([tone_equalizer(), soften]);
    driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    let ("toneequal", Some(mask)) = held(&driven)[0] else {
        panic!("the mask held: {:?}", held(&driven));
    };
    let parked = |driven: &Driven| {
        let open = driven.engine.open.as_ref().unwrap();
        (open.viewport.detail.as_ref())
            .unwrap()
            .results
            .parked_bytes()
    };
    let ran = |driven: &mut Driven, command| {
        driven.engine.seams.rounds_ran.clear();
        driven.run([command]);
        std::mem::take(&mut driven.engine.seams.rounds_ran)
    };
    assert_eq!(
        ran(&mut driven, enable(false)),
        [["soften"]],
        "Soften's round"
    );
    assert!(parked(&driven) > 0, "the mask parked");
    assert_eq!(
        ran(&mut driven, enable(true)),
        [["soften"]],
        "Soften's round alone"
    );
    assert_eq!(
        held(&driven)[0],
        ("toneequal", Some(mask)),
        "the mask taken back"
    );
    remove(&path);
}

/// A result held at one scale is not parked at another: the tone equalizer on at 100%,
/// back to Fit, turned off there, and then zoomed to 50%, keeps no result of 100%'s.
#[test]
fn a_result_of_another_scale_is_not_parked() {
    let path = scratch("detail-park-scale");
    let mut driven = cut(Driven::new(&WITH_TONE_EQUALIZER));
    driven.open(&path);
    driven.run([tone_equalizer()]);
    driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    assert!(!held(&driven).is_empty(), "the mask held at 100%");
    driven.run([zoom(ViewScale::Fit, [0.5, 0.5])]);
    driven.run([Command::Enable {
        tool: "tone_equalizer".into(),
        on: false,
    }]);
    let events = driven.run([zoom(ViewScale::Factor(0.5), [0.5, 0.5])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let open = driven.engine.open.as_ref().unwrap();
    let detail = open.viewport.detail.as_ref().expect("the detail at 50%");
    assert_eq!(detail.results.parked_bytes(), 0, "100%'s mask let go");
    remove(&path);
}

/// The last round's own buffers the open photo's detail keeps for the next round.
fn spare(driven: &Driven) -> Vec<wgpu::Buffer> {
    let open = driven.engine.open.as_ref().expect("a photo open");
    (open.viewport.detail.as_ref())
        .expect("the detail")
        .results
        .spare()
}

/// The frame of the detail at 100% of a session that opens `photo` in a folder of its
/// own, runs `edit`, then zooms, its rounds run with no buffers kept from another.
fn zoomed_fresh(name: &str, edit: Vec<Command>) -> Vec<u8> {
    let path = scratch(name);
    let mut fresh = cut(Driven::new(&WITH_TONE_EQUALIZER));
    fresh.open(&path);
    fresh.run(edit);
    let events = fresh.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let frame = frame_bytes(&fresh.gpu, the_frame(&events));
    remove(&path);
    frame
}

/// A round at the scale of the last takes the buffers that one made (#1080): an exposure
/// change upstream of the tone equalizer at 100% runs its round again into the buffers
/// the first round kept, none made again, and its frame is that of a detail whose round
/// ran once, bit for bit.
#[test]
fn a_round_at_the_same_scale_takes_the_last_round_s_buffers() {
    let path = scratch("detail-round-spare");
    let mut driven = cut(Driven::new(&WITH_TONE_EQUALIZER));
    driven.open(&path);
    driven.run([tone_equalizer()]);
    driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    let kept = spare(&driven);
    assert!(!kept.is_empty(), "the round's buffers kept");
    let ran = driven.engine.seams.rounds_ran.len();
    let brightness = set("brightness", ControlValue::Number(0.5), true);
    let events = driven.run([brightness.clone()]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(
        driven.engine.seams.rounds_ran.len(),
        ran + 1,
        "the round again"
    );
    assert!(spare(&driven) == kept, "into the same buffers");
    let frame = frame_bytes(&driven.gpu, the_frame(&events));
    let fresh = zoomed_fresh(
        "detail-round-spare-fresh",
        vec![tone_equalizer(), brightness],
    );
    assert!(frame == fresh, "the frame of a round run once");
    remove(&path);
}

/// The last round's buffers are let go where the scale changes: the tone equalizer's at
/// 100% stay with the tool turned off there, and go as the view zooms to 50%.
#[test]
fn a_scale_change_lets_the_last_round_s_buffers_go() {
    let path = scratch("detail-round-spare-scale");
    let mut driven = cut(Driven::new(&WITH_TONE_EQUALIZER));
    driven.open(&path);
    driven.run([tone_equalizer()]);
    driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    let enable = |on| Command::Enable {
        tool: "tone_equalizer".into(),
        on,
    };
    driven.run([enable(false)]);
    assert!(!spare(&driven).is_empty(), "kept at 100% with the tool off");
    let events = driven.run([zoom(ViewScale::Factor(0.5), [0.5, 0.5])]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(spare(&driven).is_empty(), "100%'s let go at 50%");
    remove(&path);
}

/// A budget with no room for the last round's buffers beside both pipelines keeps none,
/// as on a GPU whose memory is short, and the frames are those of a session that keeps
/// them: the tone equalizer at 100%, then an exposure change upstream of it, within a
/// budget half their size short of the room.
#[test]
fn a_budget_with_no_room_for_the_last_round_s_buffers_keeps_none() {
    let paths = ["detail-round-spare-roomy", "detail-round-spare-short"].map(scratch);
    let brightness = set("brightness", ControlValue::Number(0.5), true);
    let frames = |driven: &mut Driven, path: &Path| {
        driven.open(path);
        driven.run([tone_equalizer()]);
        let mut frames = Vec::new();
        for command in [zoom(ViewScale::Factor(1.0), [0.5, 0.5]), brightness.clone()] {
            let events = driven.run([command]);
            assert!(failures(&events).is_empty(), "{events:?}");
            frames.push(frame_bytes(&driven.gpu, the_frame(&events)));
        }
        frames
    };
    let mut roomy = cut(Driven::new(&WITH_TONE_EQUALIZER));
    let expected = frames(&mut roomy, &paths[0]);
    let (fitted, Some(detail), reserved) = taken(&roomy) else {
        panic!("a detail");
    };
    let open = roomy.engine.open.as_ref().unwrap();
    let kept = (open.viewport.detail.as_ref())
        .unwrap()
        .results
        .spare_bytes();
    assert!(kept > 0, "kept within the default budget");
    let budget = reserved + fitted + detail + kept / 2;
    let mut short = cut(Driven::within(&WITH_TONE_EQUALIZER, budget));
    let rendered = frames(&mut short, &paths[1]);
    assert!(spare(&short).is_empty(), "none kept");
    assert!(rendered == expected, "the same frames");
    for path in &paths {
        remove(path);
    }
}

#[test]
fn going_back_to_100_compiles_nothing() {
    let path = scratch("detail-compiles");
    let mut driven = cut(Driven::new(&[&Sample]));
    driven.open(&path);
    driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    let compiled = driven.engine.seams.compiled;
    let events = driven.run([zoom(ViewScale::Fit, [0.5, 0.5])]);
    assert!(the_frame(&events).overview.is_none());
    let events = driven.run([zoom(ViewScale::Factor(1.0), [0.2, 0.7])]);
    assert!(the_frame(&events).overview.is_some());
    assert_eq!(driven.engine.seams.compiled, compiled);
    remove(&path);
}

#[test]
fn a_tiled_viewport_takes_the_zoom() {
    let path = scratch("detail-tiled");
    // A budget smaller than demosaic's image, which the viewport demosaics in tiles: the
    // detail starts from the raw stage's output it keeps, and renders what the untiled
    // viewport's detail does (decision 99).
    let mut driven = cut(Driven::within(&[&Sample], 64 << 10));
    driven.open(&path);
    let open = driven.engine.open.as_ref().expect("a photo open");
    let fitted = (open.viewport.pipeline.as_ref()).expect("a pipeline");
    assert!(fitted.plan().tiled.is_some());
    let events = driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    assert_eq!(kinds(&events), ["view", "frame"], "{events:?}");
    let region = [0, 0, 64, 62];
    let frame = the_frame(&events);
    assert_eq!(frame.place, FramePlace::detail([84, 62], region, 1.0));
    assert!(frame_bytes(&driven.gpu, frame) == direct_detail(&driven.gpu, &[], region));
    let open = driven.engine.open.as_ref().expect("a photo open");
    let detail = (open.viewport.detail.as_ref()).expect("the detail pipeline");
    let mosaic = apertrust_plugin::Format::Mosaic;
    assert_eq!(detail.pipeline.plan().input.format, mosaic);
    // An edit: the detail first in its chunks, restarting after its demosaiced region,
    // neither copying nor demosaicing again, and the fitted frame after it.
    let turns = driven.gpu.gate.turns();
    let events = driven.run([set("brightness", ControlValue::Number(0.5), false)]);
    assert_eq!(
        driven.gpu.gate.turns() - turns,
        chunks(&driven).1,
        "{events:?}"
    );
    let frame = the_frame(&events);
    let passes = ran(frame);
    assert_eq!(passes.iter().filter(|&&name| name == "exposure").count(), 1);
    assert!(!passes.contains(&"region"), "{passes:?}");
    let exposure = [("exposure", "exposure", Value::Float(0.7 + 0.5))];
    assert!(frame_bytes(&driven.gpu, frame) == direct_detail(&driven.gpu, &exposure, region));
    let (_, fitted) = with_overview(&mut driven, &events);
    assert!(overview(&driven.gpu, &fitted) == direct(&driven.gpu, &[], &exposure));
    // A pan past the margin: the detail alone, from its copy of the new region.
    let events = driven.run([zoom(ViewScale::Factor(1.0), [0.8, 0.5])]);
    assert_eq!(kinds(&events), ["view", "frame"], "{events:?}");
    let frame = the_frame(&events);
    assert_eq!(ran(frame)[0], "region");
    let region = region_of(ViewScale::Factor(1.0), [0.8, 0.5]);
    assert!(frame_bytes(&driven.gpu, frame) == direct_detail(&driven.gpu, &exposure, region));
    remove(&path);
}

#[test]
fn a_tiled_viewports_detail_shrinks_its_margin_to_bind() {
    // The wide X-Trans photo, 1088 × 62, in a viewport that tiles, at 100% in 400 × 40:
    // with darktable's margin its region is 512 × 62, whose RGBA image the binding below
    // holds but whose photosites, grown by demosaic's reach, Markesteijn's images do not.
    // The margin shrinks until they do, the region still holding the view (decision 99).
    let path = scratch("detail-shrink").with_file_name("wide-xtrans.ARW");
    let mut driven = cut(Driven::within(&[&Sample], 64 << 10));
    let bounds = Command::Resize {
        width: 400,
        height: 40,
    };
    driven.run([Command::Open(path.clone()), bounds]);
    driven.settle();
    let view = View {
        scale: ViewScale::Factor(1.0),
        centre: [0.5, 0.5],
    };
    let placed = crate::view::zoomed([1088, 62], (400, 40), &view).expect("a detail");
    let full = crate::view::rendered(&placed, ANTICIPATE_MOVE, u64::MAX).expect("a region");
    assert_eq!([full[2], full[3]], [512, 62]);
    let honest = driven.engine.limits;
    // Past the region's RGBA image, 496 KiB, short of Markesteijn's, about 570 KiB.
    driven.engine.limits.binding = 548 << 10;
    let events = driven.run([Command::View(view)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    let frame = the_frame(&events);
    assert_eq!((frame.width, frame.height), (448, 62));
    assert!(crate::view::covers(
        [frame.place.origin[0], frame.place.origin[1], 448, 62],
        placed.visible
    ));
    let open = driven.engine.open.as_ref().expect("a photo open");
    let detail = (open.viewport.detail.as_ref()).expect("the detail pipeline");
    let plan = detail.pipeline.plan();
    assert_eq!(plan.input.format, apertrust_plugin::Format::Mosaic);
    assert_eq!(plan.binding_ratio(&driven.engine.limits), None);
    // Where the GPU binds the whole region, darktable's margin.
    driven.engine.limits = honest;
    let events = driven.run([zoom(ViewScale::Factor(1.0), [0.9, 0.5])]);
    assert_eq!(the_frame(&events).width, 512, "{events:?}");
    remove(&path);
}

#[test]
fn above_100_the_detail_renders_at_1() {
    let path = scratch("detail-above");
    let mut driven = cut(Driven::new(&[&Sample]));
    driven.open(&path);
    // At 400% the bounds show 10 × 10 photo pixels: the frame is those at 100%, with
    // their margin rounded up to the grid, which the client enlarges.
    let events = driven.run([zoom(ViewScale::Factor(4.0), [0.5, 0.5])]);
    let frame = the_frame(&events);
    let region = [0, 0, 64, 62];
    assert_eq!(region_of(ViewScale::Factor(4.0), [0.5, 0.5]), region);
    assert_eq!((frame.width, frame.height), (64, 62));
    let place = FramePlace {
        scale: 1.0,
        origin: [0, 0],
        extent: [84, 62],
    };
    assert_eq!(frame.place, place);
    assert!(frame_bytes(&driven.gpu, frame) == direct_detail(&driven.gpu, &[], region));
    remove(&path);
}

#[test]
fn a_view_sent_while_the_photo_opens_is_answered_as_it_goes_live() {
    let opening = |driven: &mut Driven, path: &PathBuf| {
        driven.run([
            Command::Open(path.clone()),
            Command::Resize {
                width: 40,
                height: 40,
            },
        ]);
        let asked = driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
        assert_eq!(kinds(&asked), ["view"], "{asked:?}");
        let view = driven.engine.applied;
        (view, driven.settle())
    };
    // In a viewport the detail can read: the photo's first frame is the detail's.
    let path = scratch("detail-opening");
    let mut driven = cut(Driven::new(&[&Sample]));
    let (_, live) = opening(&mut driven, &path);
    assert!(failures(&live).is_empty(), "{live:?}");
    assert_eq!(the_frame(&live).place.scale, 1.0);
    remove(&path);

    // With a round no tile of the budget fits, the tone equalizer's saved in the photo's
    // edit: refused as the photo goes live, before its facts, the frame at Fit.
    let path = scratch("detail-opening-refused");
    let tools: &[&dyn ProcessingTool] = &[
        &Sample,
        &apertrust_tools::processing::tone_equalizer::ToneEqualizer,
    ];
    let mut saving = cut(Driven::new(tools));
    saving.open(&path);
    saving.run([Command::SetControl {
        tool: "tone_equalizer".into(),
        control: "smoothing_size".into(),
        value: ControlValue::Number(10.0),
        done: true,
    }]);
    saving.writes();
    let mut driven = cut(Driven::within(tools, 1 << 10));
    let (view, live) = opening(&mut driven, &path);
    let refused = (live.iter()).position(|event| {
        matches!(event, Event::Failed(SessionError::Refused { command, error })
            if *command == view
                && matches!(&**error, SessionError::Zoom(why) if why.starts_with("no tiles")))
    });
    // The live stage's values, after the metadata stage's.
    let values = (live.iter()).rposition(|event| matches!(event, Event::Values(_)));
    assert!(refused.is_some() && refused < values, "{live:?}");
    assert_eq!(
        the_frame(&live).place,
        FramePlace::fitted([84, 62], (40, 40))
    );
    // Answered once: the next batch refuses nothing.
    let events = driven.run([set("brightness", ControlValue::Number(0.5), true)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    remove(&path);
}

/// The detail pipeline's output buffer and its region, from the session.
fn kept(driven: &Driven) -> (wgpu::Buffer, [u32; 4]) {
    let open = driven.engine.open.as_ref().expect("a photo open");
    let detail = (open.viewport.detail.as_ref()).expect("the detail pipeline");
    (detail.pipeline.output().buffer().clone(), detail.region)
}

#[test]
fn a_pan_inside_the_margin_renders_nothing() {
    let path = scratch("detail-pan-inside");
    let mut driven = cut(Driven::new(&[&Sample]));
    driven.open(&path);
    driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    let (_, region) = kept(&driven);
    let turns = driven.gpu.gate.turns();
    // Twenty small moves left, each inside the region: no frame and no submission, and
    // each batch's view told.
    for step in 1..=20 {
        let centre = [0.5 - step as f32 * 0.01, 0.5 - step as f32 * 0.005];
        let events = driven.run([zoom(ViewScale::Factor(1.0), centre)]);
        assert_eq!(kinds(&events), ["view"], "{step}: {events:?}");
        let state = told(&events);
        let placement = state.placement.expect("a placement");
        assert!(crate::view::covers(region, placement.visible), "{step}");
    }
    assert_eq!(driven.gpu.gate.turns(), turns);
    assert_eq!(kept(&driven).1, region);
    remove(&path);
}

#[test]
fn a_pan_past_the_margin_updates_the_detail_in_place() {
    let path = scratch("detail-pan-past");
    let mut driven = cut(Driven::new(&[&Sample]));
    driven.open(&path);
    driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    let (buffer, region) = kept(&driven);
    assert_eq!(region, [0, 0, 64, 62]);
    let compiled = driven.engine.seams.compiled;
    // To the right edge: past the region, the same size moved against the edge.
    let events = driven.run([zoom(ViewScale::Factor(1.0), [1.0, 0.5])]);
    assert_eq!(kinds(&events), ["view", "frame"], "{events:?}");
    let frame = the_frame(&events);
    let moved = [20, 0, 64, 62];
    assert_eq!(region_of(ViewScale::Factor(1.0), [1.0, 0.5]), moved);
    assert_eq!(
        (frame.place.origin, frame.width, frame.height),
        ([20, 0], 64, 62)
    );
    // In place: the same buffers, nothing compiled; its pixels a fresh detail's there.
    assert_eq!(kept(&driven), (buffer, moved));
    assert_eq!(driven.engine.seams.compiled, compiled);
    assert!(frame_bytes(&driven.gpu, frame) == direct_detail(&driven.gpu, &[], moved));
    remove(&path);
}

#[test]
fn a_scale_change_renders_again_where_the_region_falls_short() {
    let path = scratch("detail-scale");
    let mut driven = cut(Driven::new(&[&Sample]));
    driven.open(&path);
    // Bounds of 80 × 60: at 400% 20 × 15 visible, a region of 64 × 62; at 100% the whole
    // photo, 80 × 60 with its margin being more than it.
    driven.run([Command::Resize {
        width: 80,
        height: 60,
    }]);
    let events = driven.run([zoom(ViewScale::Factor(4.0), [0.3, 0.5])]);
    let frame = the_frame(&events);
    assert_eq!((frame.width, frame.height), (64, 62));
    // To 100%: the region falls short of the visible rectangle, so the detail renders the
    // new one, at the scale the view renders at, 1, never reusing what it holds.
    let events = driven.run([zoom(ViewScale::Factor(1.0), [0.3, 0.5])]);
    let frame = the_frame(&events);
    let whole = [0, 0, 84, 62];
    assert_eq!(
        (frame.place.origin, frame.width, frame.height),
        ([0, 0], 84, 62)
    );
    assert_eq!(kept(&driven).1, whole);
    assert!(frame_bytes(&driven.gpu, frame) == direct_detail(&driven.gpu, &[], whole));
    // Back to 400%, rendered at the same scale, 1: the region holds it, and nothing renders.
    let events = driven.run([zoom(ViewScale::Factor(4.0), [0.7, 0.4])]);
    assert_eq!(kinds(&events), ["view"], "{events:?}");
    assert_eq!(kept(&driven).1, whole);
    remove(&path);
}

#[test]
fn an_edit_keeps_the_region() {
    let path = scratch("detail-kept");
    let mut driven = cut(Driven::new(&[&Sample]));
    driven.open(&path);
    driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
    // A pan inside the region, then an edit: the region the detail rendered, not one round
    // the new centre.
    let events = driven.run([zoom(ViewScale::Factor(1.0), [0.3, 0.5])]);
    assert_eq!(kinds(&events), ["view"], "{events:?}");
    let events = driven.run([set("brightness", ControlValue::Number(0.5), false)]);
    let frame = the_frame(&events);
    let region = [0, 0, 64, 62];
    assert_eq!(
        (frame.place.origin, frame.width, frame.height),
        ([0, 0], 64, 62)
    );
    assert_eq!(kept(&driven).1, region);
    let exposure = [("exposure", "exposure", Value::Float(0.7 + 0.5))];
    assert!(frame_bytes(&driven.gpu, frame) == direct_detail(&driven.gpu, &exposure, region));
    remove(&path);
}

#[test]
fn the_anticipate_setting_reaches_the_session() {
    use apertrust_base::settings::{Overrides, Store};

    let path = scratch("detail-anticipate");
    // Bounds of 60 × 40 at 100%: with darktable's margin 72 wide, rounded up to the grid
    // past the photo, so the whole of its width; with none, the visible 60 rounded up to
    // the grid, 64.
    let overrides = Overrides::read(["viewer.anticipate_move=1.0"], registry::ALL).expect("read");
    let store = Store::nowhere(registry::ALL).with_overrides(&overrides);
    let options = crate::settings::Options::read(&store, &crate::settings::Flags::default());
    assert_eq!(options.anticipate_move, 1.0);
    let gpu = gpu();
    for (view, width) in [(options.view(&gpu), 64), (ViewOptions::default(), 84)] {
        let mut driven = cut(Driven::on(gpu.clone(), &[&Sample], view));
        driven.open(&path);
        driven.run([Command::Resize {
            width: 60,
            height: 40,
        }]);
        let events = driven.run([zoom(ViewScale::Factor(1.0), [0.5, 0.5])]);
        let frame = the_frame(&events);
        assert_eq!((frame.width, frame.height), (width, 62), "{view:?}");
    }
    remove(&path);
}

static WITH_WHOLE_IMAGE_TOOLS: [&dyn ProcessingTool; 4] = [
    &Sample,
    &apertrust_tools::processing::highlight_reconstruction::HighlightReconstruction,
    &apertrust_tools::processing::tone_equalizer::ToneEqualizer,
    &apertrust_tools::processing::haze_removal::HazeRemoval,
];

/// Haze removal on, its strength set as a change done.
pub(super) fn haze_removal() -> Command {
    Command::SetControl {
        tool: "haze_removal".into(),
        control: "strength".into(),
        value: ControlValue::Number(0.3),
        done: true,
    }
}

/// The sample tool's brightness, Exposure's: before the tone equalizer, after haze removal.
fn brightness(value: f32, done: bool) -> Command {
    set("brightness", ControlValue::Number(value), done)
}

/// Highlight reconstruction's clipping threshold, in the raw stage, before every
/// whole-image operation.
fn clipping(value: f32, done: bool) -> Command {
    Command::SetControl {
        tool: "highlight_reconstruction".into(),
        control: "clipping_threshold".into(),
        value: ControlValue::Number(value),
        done,
    }
}

/// The untiled export of the open photo's edit as `driven` shows it, cut to the region
/// `frame` shows: its bytes, as a 100% frame's.
pub(super) fn exported_region(driven: &Driven, frame: &Frame) -> Vec<u8> {
    let engine = &driven.engine;
    let open = engine.open.as_ref().expect("a photo open");
    let bound = edit::instances(&open.shown(), engine.operations, &engine.tools, &open.image);
    let input = open.raw.input.clone().expect("a live photo");
    let exported = crate::export::export(
        &driven.gpu,
        &bound.instances,
        &open.image,
        input,
        crate::export::Tiling::Whole,
    );
    let exported = pollster::block_on(exported).expect("the export");
    let width = exported.desc.width;
    let [x, y] = frame.place.origin;
    let pixels: Vec<[f32; 4]> = (y..y + frame.height)
        .flat_map(|row| {
            let start = (row * width + x) as usize;
            exported.pixels[start..start + frame.width as usize]
                .iter()
                .copied()
        })
        .collect();
    bytemuck::cast_slice(&pixels).to_vec()
}

/// What a session that never drags renders of `photo`, in a folder `name` names, with `on`
/// after each of `edits`, a change done each: at Fit, the fitted frame of each; then zoomed
/// to `view`, the detail's frame of the last.
fn undragged(
    name: &str,
    photo: &str,
    on: &Command,
    edits: &[Command],
    view: &Command,
) -> Vec<Vec<u8>> {
    let path = scratch(name).with_file_name(photo);
    let mut driven = whole(Driven::new(&WITH_WHOLE_IMAGE_TOOLS));
    driven.open(&path);
    driven.run([on.clone()]);
    let mut frames = Vec::new();
    for edit in edits {
        let events = driven.run([edit.clone()]);
        frames.push(frame_bytes(&driven.gpu, the_frame(&events)));
    }
    let events = driven.run([view.clone()]);
    frames.push(frame_bytes(&driven.gpu, the_frame(&events)));
    remove(&path);
    frames
}

#[test]
fn an_upstream_drag_renders_the_fitted_frame_until_the_gesture_ends() {
    // A drag of a control upstream of a whole-image operation past Fit (decision 99): each
    // change whose detail would rerun a round renders the fitted frame alone, in one
    // submission, placed as at Fit and the detail pending, nothing following; the gesture's
    // end, its last value again, runs the round once and renders the detail, the same
    // pixels as a session that never dragged, and at 100% as the export's region, bit for
    // bit. Haze removal at 100% borrows the fitted pipeline's estimate whole and runs no
    // round, so a drag upstream of it renders the detail on every change. With the tone
    // equalizer the same drag in a tiled viewport, its budget just under both pipelines'
    // untiled buffers, the detail from the raw stage's output, gives the same frames.
    let photos = ["synthetic.ARW", "xtrans.ARW"];
    let scales = [ViewScale::Factor(1.0), ViewScale::Factor(0.75)];
    // The tool turned on, a control upstream of it, whether a drag of it at 100% leaves
    // the detail pending, as it does below 100%, and whether a small budget tiles the
    // fitted viewport: haze removal's estimate keeps its full-resolution image.
    type Drag = fn(f32, bool) -> Command;
    let tools: [(&str, Command, Drag, bool, bool); 2] = [
        (
            "the tone equalizer",
            tone_equalizer(),
            brightness,
            true,
            true,
        ),
        ("haze removal", haze_removal(), clipping, false, false),
    ];
    for (photo, scale, (tool, on, drag, at_100_pending, tiles)) in every(&photos, &scales, &tools) {
        let at_100 = *scale == ViewScale::Factor(1.0);
        let pending = *at_100_pending || !at_100;
        let view = zoom(*scale, [0.4, 0.6]);
        let edits = [drag(0.3, true), drag(0.6, true)];
        let expected = undragged("drag-upstream-undragged", photo, on, &edits, &view);
        // The drag in `driven`, of the photo at `path`, tiled or not.
        let dragged = |driven: &mut Driven, path: &Path, tiled: bool| {
            let case = format!("{photo} at {scale:?} with {tool}, tiled: {tiled}");
            let extent = values(&driven.open(path)).extent;
            let fitted = FramePlace::fitted(extent, (40, 40));
            driven.run([on.clone()]);
            driven.run([view.clone()]);
            let open = driven.engine.open.as_ref().unwrap();
            let plan = (open.viewport.pipeline.as_ref()).unwrap().plan();
            assert_eq!(plan.tiled.is_some(), tiled, "{case}");
            let source = (open.viewport.detail.as_ref())
                .unwrap()
                .pipeline
                .plan()
                .input
                .format;
            let mosaic = source == apertrust_plugin::Format::Mosaic;
            assert_eq!(mosaic, tiled, "{case}: the detail's source");
            let mut detail = None;
            for (n, value) in [0.3, 0.6].into_iter().enumerate() {
                let turns = driven.gpu.gate.turns();
                let events = driven.run([drag(value, false)]);
                assert!(failures(&events).is_empty(), "{case}: {events:?}");
                let frame = the_frame(&events);
                assert_eq!(frame.detail_pending, pending, "{case}");
                if !pending {
                    assert_ne!(frame.place, fitted, "{case}: the detail");
                    detail = Some(with_overview(driven, &events).0);
                    continue;
                }
                // The fitted frame's chunks alone (decision 112), no round's tiles.
                let open = driven.engine.open.as_ref().unwrap();
                let chunks = (open.viewport.pipeline.as_ref()).unwrap().chunks() as u64;
                assert_eq!(driven.gpu.gate.turns() - turns, chunks, "{case}: no round");
                assert_eq!(frame.place, fitted, "{case}");
                assert!(frame.overview.is_none(), "{case}");
                assert!(frame_bytes(&driven.gpu, frame) == expected[n], "{case}");
                assert!(!kinds(&driven.idle_turn()).contains(&"frame"), "{case}");
            }
            // The gesture's end, the value it left: the round once, then the detail; with
            // no round to run, the detail shown already, nothing.
            let turns = driven.gpu.gate.turns();
            let events = driven.run([drag(0.6, true)]);
            assert!(failures(&events).is_empty(), "{case}: {events:?}");
            let frame = if pending {
                let (frame, _) = with_overview(driven, &events);
                assert!(!frame.detail_pending, "{case}");
                assert_ne!(frame.place, fitted, "{case}: the detail");
                assert!(driven.gpu.gate.turns() - turns > 1, "{case}: the round");
                assert!(held(driven).iter().all(|(_, key)| key.is_some()), "{case}");
                frame
            } else {
                assert!(!kinds(&events).contains(&"frame"), "{case}");
                detail.expect("the drag's detail")
            };
            assert!(frame_bytes(&driven.gpu, &frame) == expected[2], "{case}");
            if at_100 {
                let exported = exported_region(driven, &frame);
                let same = frame_bytes(&driven.gpu, &frame) == exported;
                assert!(same, "{case}: the export");
            }
            assert!(!kinds(&driven.idle_turn()).contains(&"frame"), "{case}");
        };
        let path = scratch("drag-upstream").with_file_name(photo);
        let mut untiled = cut(Driven::new(&WITH_WHOLE_IMAGE_TOOLS));
        dragged(&mut untiled, &path, false);
        remove(&path);
        if !*tiles {
            continue;
        }
        let (fitted, Some(detail), reserved) = taken(&untiled) else {
            panic!("{photo} at {scale:?}: a detail");
        };
        let budget = reserved + fitted + detail - 1;
        let path = scratch("drag-upstream-tiled").with_file_name(photo);
        let mut tiled = cut(Driven::within(&WITH_WHOLE_IMAGE_TOOLS, budget));
        dragged(&mut tiled, &path, true);
        remove(&path);
    }
}

#[test]
fn a_pending_detail_renders_on_the_gesture_s_cancel_or_any_other_command() {
    // A detail an upstream drag left pending renders, its round run, on the drag's cancel,
    // of the edit before the drag, and on any other command, a pan here, of the dragged
    // edit: each frame a session's that never dragged (decision 99).
    let photos = ["synthetic.ARW", "xtrans.ARW"];
    let scales = [ViewScale::Factor(1.0), ViewScale::Factor(0.75)];
    // What ends it: a cancel, or a pan to a centre.
    let ends = [("a cancel", None), ("a pan", Some([0.6, 0.4]))];
    for (photo, scale, (end, pan)) in every(&photos, &scales, &ends) {
        let case = format!("{photo} at {scale:?}, {end}");
        let path = scratch("drag-ends").with_file_name(photo);
        let mut driven = cut(Driven::new(&WITH_WHOLE_IMAGE_TOOLS));
        driven.open(&path);
        driven.run([tone_equalizer()]);
        driven.run([zoom(*scale, [0.4, 0.6])]);
        let events = driven.run([brightness(0.6, false)]);
        assert!(the_frame(&events).detail_pending, "{case}");
        let (command, edits, centre) = match pan {
            None => {
                let tool = "sample".to_owned();
                (Command::CancelGesture { tool }, vec![], [0.4, 0.6])
            }
            Some(centre) => (zoom(*scale, *centre), vec![brightness(0.6, true)], *centre),
        };
        let events = driven.run([command]);
        assert!(failures(&events).is_empty(), "{case}: {events:?}");
        let (frame, _) = with_overview(&mut driven, &events);
        assert!(!frame.detail_pending, "{case}");
        let expected = undragged(
            "drag-ends-undragged",
            photo,
            &tone_equalizer(),
            &edits,
            &zoom(*scale, centre),
        );
        let detail = expected.last().expect("the detail");
        assert!(frame_bytes(&driven.gpu, &frame) == *detail, "{case}");
        remove(&path);
    }
}

#[test]
fn a_downstream_drag_renders_the_detail_on_every_change() {
    // A drag of the tone equalizer's own band reruns no round: each change renders the
    // detail, its results kept (decision 99).
    for photo in ["synthetic.ARW", "xtrans.ARW"] {
        for scale in [ViewScale::Factor(1.0), ViewScale::Factor(0.75)] {
            let case = format!("{photo} at {scale:?}");
            let path = scratch("drag-downstream").with_file_name(photo);
            let mut driven = cut(Driven::new(&WITH_WHOLE_IMAGE_TOOLS));
            driven.open(&path);
            driven.run([tone_equalizer()]);
            let events = driven.run([zoom(scale, [0.4, 0.6])]);
            let place = the_frame(&events).place;
            let results = held(&driven);
            for value in [0.5, 1.0] {
                let events = driven.run([Command::SetControl {
                    tool: "tone_equalizer".into(),
                    control: "ev_minus_4".into(),
                    value: ControlValue::Number(value),
                    done: false,
                }]);
                assert!(failures(&events).is_empty(), "{case}: {events:?}");
                let frame = the_frame(&events);
                assert!(!frame.detail_pending, "{case}");
                assert_eq!(frame.place, place, "{case}");
                assert_eq!(held(&driven), results, "{case}: no round");
                driven.idle_turn();
            }
            remove(&path);
        }
    }
}
