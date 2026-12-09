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

//! A geometry drag's hold of the fitted viewport through the session (decision 16): its
//! frames at the scale on screen as it starts, which they carry in their place, until the
//! drag's release, its cancel, another command, a resize or another photo ends it.

use apertrust_tools::processing::rotate_and_perspective::{ASHIFT, RotateAndPerspective};

use super::*;
use crate::view::{View, ViewScale};

static HOLDING: &[&dyn ProcessingTool] = &[&RotateAndPerspective];

/// The synthetic photo's viewport (`Driven::open`).
const BOUNDS: (u32, u32) = (40, 40);

fn rotate(degrees: f32, done: bool) -> Command {
    Command::SetControl {
        tool: ASHIFT.to_owned(),
        control: "rotation".to_owned(),
        value: ControlValue::Number(degrees),
        done,
    }
}

/// The last frame's place in `events`.
fn placed(events: &[Event]) -> FramePlace {
    let frame = events.iter().rev().find_map(|e| match e {
        Event::Frame(frame) => Some(frame),
        _ => None,
    });
    frame
        .unwrap_or_else(|| panic!("a frame in {events:?}"))
        .place
}

/// The scale the photo of the last frame in `events` fits `bounds` at.
fn fitted(events: &[Event], bounds: (u32, u32)) -> f64 {
    FramePlace::fitted(placed(events).extent, bounds).scale
}

fn held(driven: &Driven) -> Option<f64> {
    let open = driven.engine.open.as_ref().expect("a photo open");
    open.viewport.holding.scale()
}

#[test]
fn a_geometry_drag_at_fit_holds_the_scale_on_screen_until_it_ends() {
    let shear = Command::SetControl {
        tool: ASHIFT.to_owned(),
        control: "shear".to_owned(),
        value: ControlValue::Number(0.01),
        done: true,
    };
    let resize = Command::Resize {
        width: 48,
        height: 48,
    };
    let other = scratch("hold-other");
    let ends: [(&str, Command, (u32, u32)); 6] = [
        ("the release", rotate(3.5, true), BOUNDS),
        ("a release where it stopped", rotate(3.0, true), BOUNDS),
        (
            "a cancel",
            Command::CancelGesture {
                tool: ASHIFT.to_owned(),
            },
            BOUNDS,
        ),
        ("another command", shear, BOUNDS),
        ("a resize", resize, (48, 48)),
        ("another photo", Command::Open(other.clone()), BOUNDS),
    ];
    for (end, command, bounds) in ends {
        let path = scratch(&format!("hold-{}", end.replace(' ', "-")));
        let mut driven = Driven::new(HOLDING);
        driven.open(&path);
        let events = driven.run([rotate(1.0, true)]);
        let on_screen = placed(&events).scale;
        assert_eq!(on_screen, fitted(&events, BOUNDS), "{end}");
        for degrees in [2.0, 3.0] {
            let events = driven.run([rotate(degrees, false)]);
            assert!(failures(&events).is_empty(), "{events:?}");
            assert_ne!(
                fitted(&events, BOUNDS),
                on_screen,
                "{end}: the drag moves it"
            );
            assert_eq!(placed(&events).scale, on_screen, "{end}: {degrees}°");
            assert_eq!(held(&driven), Some(on_screen), "{end}: {degrees}°");
        }
        let mut events = driven.run([command]);
        events.extend(driven.settle());
        assert!(failures(&events).is_empty(), "{end}: {events:?}");
        assert_eq!(held(&driven), None, "{end}");
        assert_eq!(placed(&events).scale, fitted(&events, bounds), "{end}");
        remove(&path);
    }
    remove(&other);
}

#[test]
fn a_render_that_fails_still_ends_the_hold() {
    // A plan that fails before the hold is decided, the viewport's image past what the GPU
    // binds, leaves no hold for every later batch to render again and fail.
    let path = scratch("hold-failed");
    let mut driven = Driven::new(HOLDING);
    driven.open(&path);
    driven.run([rotate(1.0, true)]);
    let events = driven.run([rotate(2.0, false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(held(&driven).is_some());
    let binding = driven.engine.limits.binding;
    driven.engine.limits.binding = 1024;
    let events = driven.run([rotate(3.0, true)]);
    assert!(
        matches!(
            failures(&events)[..],
            [SessionError::Plan(PlanError::Viewport { .. })]
        ),
        "{events:?}"
    );
    assert_eq!(held(&driven), None);
    assert!(!driven.engine.holds());
    driven.engine.limits.binding = binding;
    // A step the GPU fails, its pipeline discarded: the next step renders at the fitted
    // scale, the hold ended with it.
    driven.run([rotate(1.0, true)]);
    let events = driven.run([rotate(2.0, false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(held(&driven).is_some());
    driven.engine.seams.poison = Some(Poison::Always);
    let events = driven.run([rotate(2.5, false)]);
    assert!(
        matches!(failures(&events)[..], [SessionError::Gpu(_)]),
        "{events:?}"
    );
    driven.engine.seams.poison = None;
    let events = driven.run([rotate(3.0, false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(held(&driven), None);
    assert_eq!(placed(&events).scale, fitted(&events, BOUNDS));
    remove(&path);
}

/// What a drag's step did, to compare two drags by: the scale its last frame is at, the
/// hold after it, the passes each of its frames ran, and whether it rebuilt the fitted
/// pipeline.
type Stepped = (f64, Option<f64>, Vec<Vec<&'static str>>, bool);

/// The fitted pipeline's output buffer, which a rebuild replaces.
fn built(driven: &Driven) -> wgpu::Buffer {
    let open = driven.engine.open.as_ref().expect("a photo open");
    let pipeline = open.viewport.pipeline.as_ref().expect("a pipeline");
    pipeline.output().buffer().clone()
}

/// A rotation drag at `view`, from 1° to 3°, each step's batch carrying the view the
/// session holds where `again`, as the app sends it again as the photo's extent moves.
fn drag_at(view: View, again: bool) -> Vec<Stepped> {
    let path = scratch(&format!("hold-again-{again}-{:?}", view.scale));
    let mut driven = Driven::new(HOLDING);
    driven.open(&path);
    driven.run([Command::View(view)]);
    let mut events = driven.run([rotate(1.0, true)]);
    events.extend(driven.settle());
    assert!(failures(&events).is_empty(), "{events:?}");
    let mut steps = Vec::new();
    for degrees in [1.5, 2.0, 2.5, 3.0] {
        let before = built(&driven);
        let mut batch = vec![rotate(degrees, false)];
        if again {
            batch.push(Command::View(driven.engine.view.zoom));
        }
        let mut events = driven.run(batch);
        events.extend(driven.settle());
        assert!(failures(&events).is_empty(), "{degrees}°: {events:?}");
        let ran = (events.iter())
            .filter_map(|event| match event {
                Event::Frame(frame) => Some(frame.timings.passes.iter().map(|(n, _)| *n)),
                _ => None,
            })
            .map(Iterator::collect)
            .collect();
        let rebuilt = built(&driven) != before;
        let place = placed(&events).scale;
        steps.push((place, held(&driven), ran, rebuilt));
    }
    remove(&path);
    steps
}

#[test]
fn a_view_sent_again_unchanged_keeps_a_drag_s_hold() {
    // A client sends its view again, unchanged, as the photo's extent moves at each step of
    // a geometry drag: it moves nothing, so each step holds, keeps the downscale and its
    // buffers, just as without it (decision 16).
    let view = View::default();
    let alone = drag_at(view, false);
    for (k, (_, fitted, ran, rebuilt)) in alone.iter().enumerate() {
        assert!(fitted.is_some(), "step {k}: held");
        if k > 0 {
            let downscaled = (ran.iter().flatten())
                .any(|name| *name == pipeline::DOWNSCALE.name || *name == "main_region");
            assert!(!downscaled, "step {k}: the downscale kept: {ran:?}");
            assert!(!rebuilt, "step {k}: no rebuild");
        }
    }
    assert_eq!(drag_at(view, true), alone);
}

#[test]
fn a_view_that_moves_ends_a_drag_s_hold() {
    // A zoom in with a drag's step: it moves the view, so it ends the hold.
    let path = scratch("hold-moved");
    let mut driven = Driven::new(HOLDING);
    driven.open(&path);
    driven.run([rotate(1.0, true)]);
    let events = driven.run([rotate(2.0, false)]);
    assert!(failures(&events).is_empty(), "{events:?}");
    assert!(held(&driven).is_some());
    let at_100 = View {
        scale: ViewScale::Factor(1.0),
        centre: [0.5, 0.5],
    };
    let mut events = driven.run([rotate(2.5, false), Command::View(at_100)]);
    events.extend(driven.settle());
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!(held(&driven), None);
    remove(&path);
}
