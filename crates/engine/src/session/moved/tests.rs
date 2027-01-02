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

//! A placement's rules on edits of test operations (decision 181): the four-point solve
//! and the convex check; a placement only where every geometry from the first that changed
//! on is projective, an unchanged one before it cancelling out; none where a parameter of
//! an operation that moves no pixel changed, nor where a corner falls past the horizon; a
//! projective instance only one edit plans placed as the identity map at the other, but
//! none where it bends lines or moves no pixel, or two are added. The session's placements
//! of real tools are `session::tests::moved`'s.

use apertrust_plugin::{
    Domain, Extent, Geometry, ImageDesc, Kernel, Kind, Manifest, Param, ParamValues, PrepareError,
    Prepared, Schema, Slot, Stage, Value,
};

use super::*;

/// How a test operation's geometry moves a point by its `amount`.
#[derive(Clone, Copy)]
enum Moves {
    /// Across by `amount` pixels: projective.
    Shift,
    /// Across by `amount` times the point's height squared over the image's: bends lines.
    Bend,
    /// `x / (1 + amount x)`, `y / (1 + amount x)`: projective, with a horizon at
    /// `x = -1 / amount`.
    Tilt,
    /// No geometry: a colour operation.
    Nothing,
}

struct Test {
    manifest: &'static Manifest,
    moves: Moves,
}

static KERNEL: Kernel = Kernel {
    name: "test",
    wgsl: "",
    derivatives: false,
};

static SCHEMA: Schema = Schema {
    version: 1,
    params: &[Param {
        name: "amount",
        kind: Kind::Float {
            default: 0.0,
            min: -1000.0,
            max: 1000.0,
        },
    }],
};

/// A test operation's geometry at its amount.
struct Warp {
    moves: Moves,
    amount: f32,
}

impl Geometry for Warp {
    fn extent(&self, input: [u32; 2]) -> [u32; 2] {
        input
    }

    fn input_region(&self, _: &Extent, output: [u32; 4]) -> [u32; 4] {
        output
    }

    fn forward(&self, [_, height]: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        let a = self.amount;
        Some(match self.moves {
            Moves::Shift => [x + a, y],
            Moves::Bend => [x + a * y * y / height as f32, y],
            Moves::Tilt => [x / (1.0 + a * x), y / (1.0 + a * x)],
            Moves::Nothing => [x, y],
        })
    }

    fn backward(&self, [_, height]: [u32; 2], [x, y]: [f32; 2]) -> Option<[f32; 2]> {
        let a = self.amount;
        Some(match self.moves {
            Moves::Shift => [x - a, y],
            Moves::Bend => [x - a * y * y / height as f32, y],
            Moves::Tilt => [x / (1.0 - a * x), y / (1.0 - a * x)],
            Moves::Nothing => [x, y],
        })
    }

    fn projective(&self) -> bool {
        matches!(self.moves, Moves::Shift | Moves::Tilt)
    }

    fn makes_any_region(&self, _: [u32; 2]) -> bool {
        true
    }
}

impl Operation for Test {
    fn manifest(&self) -> &'static Manifest {
        self.manifest
    }

    fn schema(&self) -> &'static Schema {
        &SCHEMA
    }

    fn kernel(&self) -> &'static Kernel {
        &KERNEL
    }

    fn prepare(
        &self,
        _: &ParamValues,
        _: &ImageContext,
        _: &ImageDesc,
    ) -> Result<Prepared, PrepareError> {
        unreachable!("a placement prepares nothing")
    }

    fn geometry(&self, params: &ParamValues, _: &ImageContext) -> Option<Box<dyn Geometry>> {
        let (moves, amount) = (self.moves, params.float("amount"));
        let geometry: Box<dyn Geometry> = Box::new(Warp { moves, amount });
        (!matches!(moves, Moves::Nothing)).then_some(geometry)
    }
}

/// A test operation `id` at `order` in the pipeline that moves pixels as `moves` says:
/// leaked, so it can be 'static as the trait asks; tests can afford it.
fn operation(id: &'static str, order: f32, moves: Moves) -> &'static dyn Operation {
    let manifest = Box::leak(Box::new(Manifest {
        id,
        version: 1,
        slot: Slot {
            stage: Stage::CameraRgb,
            order,
        },
        second_slot: None,
        domain: Domain::Scene,
        layers: false,
        differentiable: false,
        radius: 0,
        default_enabled: true,
        photo_mode_views: &[],
        views: &[],
        readouts: &[],
        provenance: None,
        notes: &[],
    }));
    Box::leak(Box::new(Test { manifest, moves }))
}

/// The 400 × 300 image.
fn image() -> ImageContext {
    ImageContext::full(400, 300)
}

/// An edit of `operations`, each at its amount, as bound.
fn bound(operations: &[(&'static dyn Operation, f32)]) -> Bound {
    let instances = (operations.iter())
        .map(|&(operation, amount)| {
            let mut params = ParamValues::new();
            params.set("amount", Value::Float(amount));
            Instance {
                operation,
                params,
                number: 0,
                second_slot: false,
            }
        })
        .collect();
    Bound {
        instances,
        image: image(),
    }
}

/// The placement of the whole frame 4 of `from`, at Fit, in `to`, the step 5.
fn placed(from: &Bound, to: &Bound) -> Option<Moved> {
    let shown = Shown {
        through: 4,
        corners: rectangle([0.0, 0.0], [400.0, 300.0]),
        overview: None,
        shown: Edit::default(),
        live: image(),
        bound: OnceLock::new(),
    };
    placement(&shown, from, to, 5, Vec::new())
}

#[test]
fn the_four_point_solve_takes_each_corner_to_its_own_and_a_line_to_a_line() {
    let from = rectangle([0.0, 0.0], [400.0, 300.0]);
    let to = [[10.0, -5.0], [390.0, 20.0], [420.0, 310.0], [-15.0, 280.0]];
    let map = homography(from, to).expect("a map");
    for (corner, wanted) in from.iter().zip(to) {
        let at = project(&map, *corner).expect("placed");
        assert!((at[0] - wanted[0]).abs() < 1e-9, "{at:?} {wanted:?}");
        assert!((at[1] - wanted[1]).abs() < 1e-9, "{at:?} {wanted:?}");
    }
    // The middle of the top edge on the line between the two top corners.
    let [x, y] = project(&map, [200.0, 0.0]).expect("placed");
    let across = (to[1][0] - to[0][0]) * (y - to[0][1]) - (to[1][1] - to[0][1]) * (x - to[0][0]);
    assert!(across.abs() < 1e-6, "{across}");
    // Three corners in a line solve nothing.
    let flat = [[0.0, 0.0], [1.0, 1.0], [2.0, 2.0], [0.0, 3.0]];
    assert!(homography(from, flat).is_none());
}

#[test]
fn a_quad_is_convex_only_with_every_turn_the_same_way() {
    assert!(convex(&rectangle([0.0, 0.0], [4.0, 3.0])));
    // Mirrored, every turn the other way.
    assert!(convex(&[[4.0, 0.0], [0.0, 0.0], [0.0, 3.0], [4.0, 3.0]]));
    // A bow tie, and a dart with a corner turned in.
    assert!(!convex(&[[0.0, 0.0], [4.0, 3.0], [4.0, 0.0], [0.0, 3.0]]));
    assert!(!convex(&[[0.0, 0.0], [4.0, 0.0], [1.0, 1.0], [0.0, 4.0]]));
    // A corner on the line of its neighbours.
    assert!(!convex(&[[0.0, 0.0], [2.0, 0.0], [4.0, 0.0], [0.0, 3.0]]));
}

#[test]
fn a_projective_step_places_the_frame_through_an_unchanged_bend_before_it() {
    let bend = operation("bend", 10.0, Moves::Bend);
    let shift = operation("shift", 20.0, Moves::Shift);
    let from = bound(&[(bend, 30.0), (shift, 0.0)]);
    let to = bound(&[(bend, 30.0), (shift, 25.0)]);
    let moved = placed(&from, &to).expect("placed");
    assert_eq!(
        (moved.frame, moved.through, moved.extent),
        (4, 5, [400, 300])
    );
    let wanted = rectangle([25.0, 0.0], [425.0, 300.0]);
    for (corner, wanted) in moved.corners.iter().zip(wanted) {
        assert!(
            (corner[0] - wanted[0]).abs() < 1e-3,
            "{corner:?} {wanted:?}"
        );
        assert!(
            (corner[1] - wanted[1]).abs() < 1e-3,
            "{corner:?} {wanted:?}"
        );
    }
    // Nothing changed: the frame where it is.
    let still = placed(&from, &from).expect("placed");
    assert_eq!(still.corners, rectangle([0.0, 0.0], [400.0, 300.0]));
}

#[test]
fn a_step_through_a_geometry_that_bends_lines_places_nothing() {
    let bend = operation("bend", 10.0, Moves::Bend);
    let shift = operation("shift", 20.0, Moves::Shift);
    // The bend changed.
    let from = bound(&[(bend, 0.0), (shift, 0.0)]);
    let to = bound(&[(bend, 30.0), (shift, 0.0)]);
    assert!(placed(&from, &to).is_none());
    // The shift changed, an unchanged bend after it.
    let late = operation("late_bend", 30.0, Moves::Bend);
    let from = bound(&[(shift, 0.0), (late, 30.0)]);
    let to = bound(&[(shift, 25.0), (late, 30.0)]);
    assert!(placed(&from, &to).is_none());
}

#[test]
fn a_step_that_changes_an_operation_moving_no_pixel_places_nothing() {
    let shift = operation("shift", 20.0, Moves::Shift);
    let colour = operation("colour", 30.0, Moves::Nothing);
    let from = bound(&[(shift, 0.0), (colour, 0.0)]);
    let to = bound(&[(shift, 25.0), (colour, 1.0)]);
    assert!(placed(&from, &to).is_none());
    // Another operation planned.
    let to = bound(&[(shift, 25.0)]);
    assert!(placed(&from, &to).is_none());
    // The shift alone places it.
    let to = bound(&[(shift, 25.0), (colour, 0.0)]);
    assert!(placed(&from, &to).is_some());
}

#[test]
fn a_step_that_puts_a_corner_past_the_horizon_places_nothing() {
    let tilt = operation("tilt", 20.0, Moves::Tilt);
    let from = bound(&[(tilt, 0.0)]);
    // A slight tilt places the frame, a convex quad.
    let slight = placed(&from, &bound(&[(tilt, -0.0005)])).expect("placed");
    assert!(convex(&slight.corners));
    // The horizon at x = 200, through the middle of the frame.
    assert!(placed(&from, &bound(&[(tilt, -0.005)])).is_none());
}

#[test]
fn the_outline_is_the_input_of_the_last_projective_run_through_the_whole_run() {
    let bend = operation("bend", 10.0, Moves::Bend);
    let shift = operation("shift", 20.0, Moves::Shift);
    let late = operation("late_shift", 30.0, Moves::Shift);
    // Each case: the edits before and after the step, and the photo's left edge in the
    // step's output.
    let cases = [
        (
            "a bend before the run: its output is the photo's edge",
            [(bend, 30.0), (shift, 0.0)],
            [(bend, 30.0), (shift, 25.0)],
            25.0,
        ),
        (
            "an unchanged shift before the one that changed, in the run",
            [(shift, 10.0), (late, 0.0)],
            [(shift, 10.0), (late, 25.0)],
            35.0,
        ),
        (
            "nothing changed",
            [(shift, 10.0), (late, 5.0)],
            [(shift, 10.0), (late, 5.0)],
            15.0,
        ),
    ];
    for (name, from, to, left) in cases {
        let moved = placed(&bound(&from), &bound(&to)).expect(name);
        let wanted = rectangle([left, 0.0], [left + 400.0, 300.0]);
        for (corner, wanted) in moved.outline.iter().zip(wanted) {
            for a in 0..2 {
                assert!(
                    (corner[a] - wanted[a]).abs() < 1e-3,
                    "{name}: {corner:?}, not {wanted:?}"
                );
            }
        }
    }
}

/// Whether `a`'s corners are `b`'s within `tolerance` on each axis.
fn near(a: &[[f64; 2]; 4], b: &[[f64; 2]; 4], tolerance: f64) -> bool {
    (a.iter().zip(b)).all(|(a, b)| (0..2).all(|axis| (a[axis] - b[axis]).abs() < tolerance))
}

#[test]
fn a_projective_instance_one_edit_leaves_out_is_the_identity_map_there() {
    let bend = operation("bend", 10.0, Moves::Bend);
    let tilt = operation("tilt", 20.0, Moves::Tilt);
    let colour = operation("colour", 30.0, Moves::Nothing);
    let (none, zero, tilted) = (
        bound(&[(bend, 30.0), (colour, 0.0)]),
        bound(&[(bend, 30.0), (tilt, 0.0), (colour, 0.0)]),
        bound(&[(bend, 30.0), (tilt, -0.0005), (colour, 0.0)]),
    );
    // The first step from the default adds the tilt: placed as a step from a tilt of 0.
    let added = placed(&none, &tilted).expect("placed");
    let explicit = placed(&zero, &tilted).expect("placed");
    assert!(
        near(&added.corners, &explicit.corners, 1e-9),
        "{:?} {:?}",
        added.corners,
        explicit.corners
    );
    assert_eq!(added.extent, explicit.extent);
    assert_ne!(added.corners, rectangle([0.0, 0.0], [400.0, 300.0]));
    // A step back to the default drops it: the inverse placement.
    let dropped = placed(&tilted, &none).expect("placed");
    let explicit = placed(&tilted, &zero).expect("placed");
    assert!(
        near(&dropped.corners, &explicit.corners, 1e-9),
        "{:?} {:?}",
        dropped.corners,
        explicit.corners
    );
    let whole = rectangle([0.0, 0.0], [400.0, 300.0]);
    let there = homography(whole, added.corners).expect("a map");
    let back = dropped
        .corners
        .map(|corner| project(&there, corner).expect("placed"));
    assert!(near(&back, &whole, 1e-3), "{back:?}");
}

#[test]
fn an_instance_added_that_bends_lines_or_moves_no_pixel_or_two_added_place_nothing() {
    let shift = operation("shift", 10.0, Moves::Shift);
    let bend = operation("bend", 20.0, Moves::Bend);
    let tilt = operation("tilt", 30.0, Moves::Tilt);
    let colour = operation("colour", 40.0, Moves::Nothing);
    let late = operation("late_shift", 50.0, Moves::Shift);
    let from = bound(&[(shift, 0.0)]);
    // A geometry that bends lines, added or dropped.
    let bent = bound(&[(shift, 0.0), (bend, 30.0)]);
    assert!(placed(&from, &bent).is_none());
    assert!(placed(&bent, &from).is_none());
    // An operation that moves no pixel.
    assert!(placed(&from, &bound(&[(shift, 0.0), (colour, 1.0)])).is_none());
    // Two projective instances, added or dropped.
    let two = bound(&[(shift, 0.0), (tilt, -0.0005), (late, 25.0)]);
    assert!(placed(&from, &two).is_none());
    assert!(placed(&two, &from).is_none());
    // One of them alone, beside a change of the shift, is placed.
    assert!(placed(&from, &bound(&[(shift, 25.0), (tilt, -0.0005)])).is_some());
    // The same instances reordered.
    let (ordered, reordered) = (
        bound(&[(shift, 0.0), (tilt, 0.0)]),
        bound(&[(tilt, -0.0005), (shift, 0.0)]),
    );
    assert!(placed(&ordered, &reordered).is_none());
}
