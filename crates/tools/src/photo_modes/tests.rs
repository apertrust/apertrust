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

use super::*;

const NONE: AdjustDef = AdjustDef {
    id: "level",
    operation: "exposure",
    view: None,
    gestures: &[],
    secondary: &[],
};

fn drag(secondary: bool) -> PhotoGesture {
    PhotoGesture::Drag {
        from: [0.25, 0.5],
        to: [0.75, 0.5],
        secondary,
        keys: Keys::default(),
    }
}

/// A drag is taken where its press's list holds a drag, an area or a shape, and nowhere
/// else: a mode that takes no press takes neither drag, and one that takes a secondary
/// drag alone refuses the primary one, and the other way round.
#[test]
fn a_drag_is_taken_where_its_press_lists_a_drag() {
    let primary = AdjustDef {
        gestures: &[Gesture::Area],
        ..NONE
    };
    let secondary = AdjustDef {
        secondary: &[Gesture::Shape],
        ..NONE
    };
    let clicks = AdjustDef {
        gestures: &[Gesture::Click],
        secondary: &[Gesture::Click],
        ..NONE
    };
    for (mode, takes) in [
        (NONE, [false, false]),
        (primary, [true, false]),
        (secondary, [false, true]),
        (clicks, [false, false]),
    ] {
        assert_eq!(
            [false, true].map(|on| mode.takes(&drag(on))),
            takes,
            "{mode:?}"
        );
    }
}

/// A press's drag draws a line where its list holds a shape and no area, as Straighten's
/// right-drag, which a client lets go under `LEAST_LINE` as a drag of no length; a drag
/// that moves an area, or both, draws none.
#[test]
fn a_drag_draws_a_line_where_its_press_lists_a_shape_and_no_area() {
    let straighten = AdjustDef {
        gestures: &[Gesture::Area],
        secondary: &[Gesture::Shape],
        ..NONE
    };
    let both = AdjustDef {
        gestures: &[Gesture::Area, Gesture::Shape],
        ..NONE
    };
    for (mode, draws) in [
        (NONE, [false, false]),
        (straighten, [false, true]),
        (both, [false, false]),
    ] {
        let found = [false, true].map(|secondary| mode.draws_line(secondary));
        assert_eq!(found, draws, "{mode:?}");
    }
}
