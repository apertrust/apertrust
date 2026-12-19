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
//! drag's release, its cancel, another command, a resize or another photo ends it; zoomed,
//! the detail's hold beside it, its frames at the zoom's scale, until the release.

use apertrust_tools::processing::rotate_and_perspective::{
    ROTATE_AND_PERSPECTIVE, RotateAndPerspective,
};

use super::*;
use crate::view::{View, ViewScale};

static HOLDING: &[&dyn ProcessingTool] = &[&RotateAndPerspective];

/// The synthetic photo's viewport (`Driven::open`).
const BOUNDS: (u32, u32) = (40, 40);

fn rotate(degrees: f32, done: bool) -> Command {
    Command::SetControl {
        tool: ROTATE_AND_PERSPECTIVE.to_owned(),
        control: "rotation".to_owned(),
        value: ControlValue::Number(degrees),
        done,
    }
}

fn held(driven: &Driven) -> Option<f64> {
    let open = driven.engine.open.as_ref().expect("a photo open");
    open.viewport.holding.scale()
}

fn detail_held(driven: &Driven) -> Option<f64> {
    let open = driven.engine.open.as_ref().expect("a photo open");
    open.viewport.detail_holding.scale()
}

#[test]
fn a_geometry_drag_at_fit_holds_the_scale_on_screen_until_it_ends() {
    let shear = Command::SetControl {
        tool: ROTATE_AND_PERSPECTIVE.to_owned(),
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
                tool: ROTATE_AND_PERSPECTIVE.to_owned(),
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

#[test]
fn a_geometry_drag_zoomed_holds_the_fitted_scale_and_the_detail_s_until_the_release() {
    let path = scratch("hold-zoomed");
    let mut driven = Driven::new(HOLDING);
    driven.open(&path);
    driven.run([Command::View(View {
        scale: ViewScale::Factor(1.0),
        centre: [0.5, 0.5],
    })]);
    let mut events = driven.run([rotate(1.0, true)]);
    events.extend(driven.settle());
    assert!(failures(&events).is_empty(), "{events:?}");
    let on_screen = fitted(&events, BOUNDS);
    assert_eq!(placed(&events).scale, 1.0, "the detail's frame");
    for degrees in [2.0, 3.0] {
        let mut events = driven.run([rotate(degrees, false)]);
        events.extend(driven.settle());
        assert!(failures(&events).is_empty(), "{events:?}");
        assert_ne!(fitted(&events, BOUNDS), on_screen, "the drag moves it");
        assert_eq!(placed(&events).scale, 1.0, "{degrees}°: the detail's frame");
        assert_eq!(
            held(&driven),
            Some(on_screen),
            "{degrees}°: the fitted scale"
        );
        assert_eq!(detail_held(&driven), Some(1.0), "{degrees}°: the detail's");
    }
    // The release where the drag stopped, which changes nothing, ends both.
    let mut events = driven.run([rotate(3.0, true)]);
    events.extend(driven.settle());
    assert!(failures(&events).is_empty(), "{events:?}");
    assert_eq!((held(&driven), detail_held(&driven)), (None, None));
    assert_eq!(placed(&events).scale, 1.0, "the detail's frame");
    remove(&path);
}

#[test]
fn a_held_zoomed_step_renders_the_detail_first_and_the_fitted_frame_after_it() {
    // Each held step's fitted plan writes an image of another size, in a display pair of
    // its own: the detail's frame still goes out first, with no overview, and the fitted
    // frame of the same step follows in the next turn with no command waiting, the detail
    // published again beside it (decisions 16 and 99).
    let path = scratch("hold-zoomed-detail-first");
    let mut driven = Driven::new(HOLDING);
    driven.open(&path);
    driven.run([Command::View(View {
        scale: ViewScale::Factor(1.0),
        centre: [0.5, 0.5],
    })]);
    driven.run([rotate(1.0, true)]);
    driven.idle_turn();
    let mut sizes = Vec::new();
    for degrees in [2.0, 3.0] {
        let events = driven.run([rotate(degrees, false)]);
        assert!(failures(&events).is_empty(), "{events:?}");
        let detail = last_frame(&events).clone();
        assert_eq!(detail.place.scale, 1.0, "{degrees}°: the detail's frame");
        assert!(
            detail.overview.is_none(),
            "{degrees}°: the fitted frame follows"
        );
        assert!(detail_held(&driven).is_some(), "{degrees}°: held");
        let followed = driven.idle_turn();
        let fitted = last_frame(&followed);
        assert_eq!(
            fitted.through, detail.through,
            "{degrees}°: of the same step"
        );
        assert!(
            fitted.buffer == detail.buffer,
            "{degrees}°: the detail again"
        );
        let overview = fitted.overview.as_ref().expect("the fitted frame");
        sizes.push((overview.width, overview.height));
        let events = driven.idle_turn();
        assert!(events.is_empty(), "{degrees}°: then nothing: {events:?}");
    }
    assert_ne!(sizes[0], sizes[1], "the held plan's output size moves");
    remove(&path);
}

#[test]
fn a_held_zoomed_step_renders_the_visible_rectangle_alone_and_the_release_its_margin() {
    // Held, the detail renders the visible rectangle alone, rounded to the grid, with no
    // margin; the release renders it with the setting's margin again, as a fresh zoom on
    // the edit does, its frame bit for bit (decisions 16 and 99). In bounds of 60 × 40 at
    // 100%, with darktable's margin the region is the photo's whole width, past the grid's
    // 128; with none, the visible 60 rounded up to the grid, 64.
    let bounds = (60, 40);
    let at_100 = View {
        scale: ViewScale::Factor(1.0),
        centre: [0.5, 0.5],
    };
    let zoomed = |driven: &mut Driven, first: Command| {
        let resize = Command::Resize {
            width: bounds.0,
            height: bounds.1,
        };
        let mut events = driven.run([resize, first]);
        events.extend(driven.settle());
        events.extend(driven.idle_turn());
        assert!(failures(&events).is_empty(), "{events:?}");
    };
    // The region a fresh zoom renders round the view of the last frame in `events`, with
    // `anticipate`'s margin.
    let fresh = |events: &[Event], anticipate: f64| {
        let extent = placed(events).extent;
        let placement = crate::view::zoomed(extent, bounds, &at_100).expect("a detail");
        crate::view::rendered(&placement, anticipate, u64::MAX).expect("a region")
    };
    let path = scratch("hold-zoomed-margin");
    let mut driven = Driven::new(HOLDING);
    driven.open(&path);
    zoomed(&mut driven, Command::View(at_100));
    let mut events = driven.run([rotate(1.0, true)]);
    events.extend(driven.settle());
    events.extend(driven.idle_turn());
    let margin = crate::view::ANTICIPATE_MOVE;
    assert_eq!(place_region(&driven), fresh(&events, margin), "unheld");
    for degrees in [2.0, 3.0] {
        let mut events = driven.run([rotate(degrees, false)]);
        events.extend(driven.settle());
        events.extend(driven.idle_turn());
        assert!(failures(&events).is_empty(), "{degrees}°: {events:?}");
        assert!(detail_held(&driven).is_some(), "{degrees}°: held");
        let alone = fresh(&events, 1.0);
        assert_eq!(alone[2], 64, "{degrees}°: the visible width on the grid");
        assert_eq!(place_region(&driven), alone, "{degrees}°: no margin");
    }
    let mut released = driven.run([rotate(3.0, true)]);
    released.extend(driven.settle());
    released.extend(driven.idle_turn());
    assert!(failures(&released).is_empty(), "{released:?}");
    assert_eq!((held(&driven), detail_held(&driven)), (None, None));
    let region = place_region(&driven);
    assert_eq!(region, fresh(&released, margin), "the release: the margin");
    assert!(region[2] > 64, "the release: wider than the visible");
    let release = pixels(&driven.gpu, last_frame(&released));
    // The edit zoomed afresh, the drag's end value set first.
    let again = scratch("hold-zoomed-margin-fresh");
    let mut unheld = Driven::new(HOLDING);
    unheld.open(&again);
    zoomed(&mut unheld, rotate(3.0, true));
    let events = unheld.run([Command::View(at_100)]);
    assert_eq!(place_region(&unheld), region, "a fresh zoom's region");
    let frame = last_frame(&events);
    assert!(
        release == pixels(&unheld.gpu, frame),
        "a fresh zoom's frame"
    );
    for path in [&path, &again] {
        remove(path);
    }
}

#[test]
fn a_geometry_drag_zoomed_near_the_budget_holds_nothing_that_tiles_or_passes_it() {
    // At a budget the drag's unheld pipelines just fit, the held fitted plan's headroom
    // would take it past the budget beside the detail, and an untiled fitted pipeline
    // would tile: each step falls back to the plans it holds, tiled only where they are,
    // and the detail's hold counts in the budget beside them (decisions 16 and 99). The
    // fitted viewport untiled, and tiled as on a GPU that binds less than demosaic's image.
    for binding in [None, Some(TILING_BINDING)] {
        near_the_budget(binding);
    }
}

/// A binding under the synthetic photo's demosaic image, 84×62 pixels of 16 bytes, and over
/// the fitted viewport's and the detail's images.
const TILING_BINDING: u64 = 64 << 10;

fn near_the_budget(binding: Option<u64>) {
    let case = format!("binding {binding:?}");
    let zoomed = Command::View(View {
        scale: ViewScale::Factor(1.0),
        centre: [0.5, 0.5],
    });
    let paths = ["hold-budget", "hold-budget-small"].map(scratch);
    let bound = |mut driven: Driven| {
        if let Some(binding) = binding {
            driven.engine.limits.binding = binding;
        }
        driven
    };
    let mut sized = bound(Driven::new(HOLDING));
    sized.open(&paths[0]);
    sized.run([zoomed.clone()]);
    // The most the unheld pipelines take at any of the drag's values, and what the held
    // ones take.
    let mut budget = 0;
    for degrees in [2.0, 3.0, 1.0] {
        let mut events = sized.run([rotate(degrees, true)]);
        events.extend(sized.settle());
        assert!(failures(&events).is_empty(), "{case}: {events:?}");
        let (fitted, Some(detail), reserved) = taken(&sized) else {
            panic!("{case}: a detail at {degrees}°");
        };
        budget = budget.max(reserved + fitted + detail);
    }
    let tiles = |driven: &Driven| {
        let open = driven.engine.open.as_ref().expect("a photo open");
        let plan = open.viewport.pipeline.as_ref().expect("a pipeline").plan();
        plan.tiled.is_some()
    };
    assert_eq!(tiles(&sized), binding.is_some(), "{case}");
    let events = sized.run([rotate(2.0, false)]);
    assert!(failures(&events).is_empty(), "{case}: {events:?}");
    assert!(held(&sized).is_some(), "{case}");
    let (fitted, Some(detail), reserved) = taken(&sized) else {
        panic!("{case}: a detail held");
    };
    assert!(
        reserved + fitted + detail > budget,
        "{case}: the held plans pass it"
    );
    let mut small = bound(Driven::within(HOLDING, budget));
    small.open(&paths[1]);
    small.run([zoomed]);
    small.run([rotate(1.0, true)]);
    for degrees in [2.0, 3.0] {
        let mut events = small.run([rotate(degrees, false)]);
        events.extend(small.settle());
        assert!(
            failures(&events).is_empty(),
            "{case}, {degrees}°: {events:?}"
        );
        assert_eq!(
            placed(&events).scale,
            1.0,
            "{case}, {degrees}°: the detail's frame"
        );
        assert_eq!(held(&small), None, "{case}, {degrees}°");
        assert_eq!(tiles(&small), binding.is_some(), "{case}, {degrees}°");
        let (fitted, Some(detail), reserved) = taken(&small) else {
            panic!("{case}, {degrees}°: a detail");
        };
        assert!(reserved + fitted + detail <= budget, "{case}, {degrees}°");
    }
    for path in &paths {
        remove(path);
    }
}

#[test]
fn a_geometry_drag_below_100_holds_the_detail_at_the_photo_s_corner() {
    // Below 100% the rounding of the detail's stage sizes from an extent that moves would
    // move its scale at each step: held, its stages are at the zoom's scale itself, which
    // its frame carries, and its region, at the photo's right and bottom edges, lies
    // inside them, so each step holds.
    let zoom = 0.7;
    let path = scratch("hold-corner");
    let mut driven = Driven::new(HOLDING);
    driven.open(&path);
    driven.run([Command::View(View {
        scale: ViewScale::Factor(zoom),
        centre: [1.0, 1.0],
    })]);
    let mut events = driven.run([rotate(1.0, true)]);
    events.extend(driven.settle());
    assert!(failures(&events).is_empty(), "{events:?}");
    let scale = f64::from(zoom);
    assert_eq!(placed(&events).scale, scale, "the detail's frame");
    for degrees in [1.5, 2.0, 2.5, 3.0] {
        let mut events = driven.run([rotate(degrees, false)]);
        events.extend(driven.settle());
        assert!(failures(&events).is_empty(), "{degrees}°: {events:?}");
        let place = placed(&events);
        assert_eq!(place.scale, scale, "{degrees}°: the detail's frame");
        let [x, y, width, height] = place_region(&driven);
        let image = pipeline::at_scale(place.extent, scale);
        assert_eq!([x + width, y + height], image, "{degrees}°: at the corner");
        assert_eq!(detail_held(&driven), Some(scale), "{degrees}°");
    }
    remove(&path);
}

/// The region of the output image at its scale the detail last rendered.
fn place_region(driven: &Driven) -> [u32; 4] {
    let open = driven.engine.open.as_ref().expect("a photo open");
    open.viewport.detail.as_ref().expect("a detail").region
}

/// What a drag's step did, to compare two drags by: the scale its last frame is at, the
/// holds after it, the passes each of its frames ran, and whether it rebuilt the fitted
/// pipeline.
type Stepped = (f64, Option<f64>, Option<f64>, Vec<Vec<&'static str>>, bool);

/// The fitted pipeline's output buffer, which a rebuild replaces.
fn built(driven: &Driven) -> wgpu::Buffer {
    let open = driven.engine.open.as_ref().expect("a photo open");
    let pipeline = open.viewport.pipeline.as_ref().expect("a pipeline");
    pipeline.output().buffer().clone()
}

/// A rotation drag at `view`, from 1° to 3°, each step's batch carrying the view the
/// session holds where `again`, as the app sends it again as the photo's extent moves, and
/// each followed by the turn with no command that renders a fitted frame left behind.
fn drag_at(view: View, again: bool) -> Vec<Stepped> {
    let path = scratch(&format!("hold-again-{again}-{:?}", view.scale));
    let mut driven = Driven::new(HOLDING);
    driven.open(&path);
    driven.run([Command::View(view)]);
    let mut events = driven.run([rotate(1.0, true)]);
    events.extend(driven.settle());
    events.extend(driven.idle_turn());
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
        events.extend(driven.idle_turn());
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
        steps.push((place, held(&driven), detail_held(&driven), ran, rebuilt));
    }
    remove(&path);
    steps
}

#[test]
fn a_view_sent_again_unchanged_keeps_a_drag_s_hold() {
    // A client sends its view again, unchanged, as the photo's extent moves at each step of
    // a geometry drag: it moves nothing, so each step holds, keeps the downscale and its
    // buffers, just as without it (decision 16).
    let views = [
        View::default(),
        View {
            scale: ViewScale::Factor(1.0),
            centre: [0.5, 0.5],
        },
    ];
    for view in views {
        let case = format!("{:?}", view.scale);
        let alone = drag_at(view, false);
        for (k, (_, fitted, _, ran, rebuilt)) in alone.iter().enumerate() {
            assert!(fitted.is_some(), "{case}, step {k}: held");
            if k > 0 {
                let downscaled = (ran.iter().flatten())
                    .any(|name| *name == pipeline::DOWNSCALE.name || *name == "main_region");
                assert!(!downscaled, "{case}, step {k}: the downscale kept: {ran:?}");
                assert!(!rebuilt, "{case}, step {k}: no rebuild");
            }
        }
        assert_eq!(drag_at(view, true), alone, "{case}");
    }
}

#[test]
fn a_view_that_moves_ends_a_drag_s_hold() {
    // A zoom in or out, or a pan, with a drag's step moves the view, so it ends both holds.
    let fit = View::default();
    let at_100 = View {
        scale: ViewScale::Factor(1.0),
        centre: [0.5, 0.5],
    };
    let panned = View {
        centre: [0.3, 0.4],
        ..at_100
    };
    for (from, to) in [(fit, at_100), (at_100, fit), (at_100, panned)] {
        let case = format!("{from:?} to {to:?}");
        let path = scratch("hold-moved");
        let mut driven = Driven::new(HOLDING);
        driven.open(&path);
        driven.run([Command::View(from)]);
        driven.run([rotate(1.0, true)]);
        let mut events = driven.run([rotate(2.0, false)]);
        events.extend(driven.settle());
        assert!(failures(&events).is_empty(), "{case}: {events:?}");
        assert!(held(&driven).is_some(), "{case}");
        let mut events = driven.run([rotate(2.5, false), Command::View(to)]);
        events.extend(driven.settle());
        assert!(failures(&events).is_empty(), "{case}: {events:?}");
        assert_eq!(
            (held(&driven), detail_held(&driven)),
            (None, None),
            "{case}"
        );
        remove(&path);
    }
}
