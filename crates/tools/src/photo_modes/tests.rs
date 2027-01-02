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
    guides: None,
    level_grid: false,
    reads: None,
    scroll: false,
};

fn drag(secondary: bool) -> PhotoGesture {
    PhotoGesture::Drag {
        from: [0.25, 0.5],
        to: [0.75, 0.5],
        secondary,
        keys: Keys::default(),
        border: [0.0; 2],
    }
}

/// A drag is taken where its press's list holds a drag, an area or a shape, and nowhere
/// else: a mode that takes no press takes neither drag, and one that takes a secondary
/// drag alone refuses the primary one, and the other way round; a mode that reads takes
/// none, its click its fixed place (decision 139).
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
    let reading = AdjustDef {
        gestures: &[Gesture::Click],
        reads: Some("mask_at"),
        ..NONE
    };
    for (mode, takes) in [
        (NONE, [false, false]),
        (primary, [true, false]),
        (secondary, [false, true]),
        (clicks, [false, false]),
        (reading, [false, false]),
    ] {
        assert_eq!(
            [false, true].map(|on| mode.takes(&drag(on))),
            takes,
            "{mode:?}"
        );
    }
}

/// A scroll is taken only by a mode that takes it, a reading one; a drag's declaration
/// takes none. Its size defaults to `Normal` where a client leaves it out.
#[test]
fn a_scroll_is_taken_where_the_mode_takes_the_scroll() {
    let scroll = PhotoGesture::Scroll {
        at: Some([0.5, 0.5]),
        steps: 1,
        size: StepSize::Normal,
    };
    let primary = AdjustDef {
        gestures: &[Gesture::Area],
        ..NONE
    };
    let reading = AdjustDef {
        gestures: &[Gesture::Click],
        reads: Some("mask_at"),
        ..NONE
    };
    let scrolling = AdjustDef {
        scroll: true,
        ..reading
    };
    for (mode, takes) in [
        (NONE, false),
        (primary, false),
        (reading, false),
        (scrolling, true),
    ] {
        assert_eq!(mode.takes(&scroll), takes, "{mode:?}");
    }
    let sent: PhotoGesture =
        serde_json::from_str(r#"{"type":"Scroll","data":{"at":null,"steps":-2}}"#).unwrap();
    assert_eq!(
        sent,
        PhotoGesture::Scroll {
            at: None,
            steps: -2,
            size: StepSize::Normal,
        }
    );
}

/// A press's drag draws a line where its list holds a shape and no area, as Freehand rotation's
/// right-drag, which a client lets go under `LEAST_LINE` as a drag of no length; a drag
/// that moves an area, or both, draws none.
#[test]
fn a_drag_draws_a_line_where_its_press_lists_a_shape_and_no_area() {
    let freehand_rotation = AdjustDef {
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
        (freehand_rotation, [false, true]),
        (both, [false, false]),
    ] {
        let found = [false, true].map(|secondary| mode.draws_line(secondary));
        assert_eq!(found, draws, "{mode:?}");
    }
}

/// `frame_grab` against darktable's `_gui_get_grab` restated (`crop.c:1468-1500`): a corner
/// and an edge within the border, inside it the centre, outside nothing, its edges in; an
/// edge only nearer than half the frame; and the whole photo's zones 0.45 each way.
#[test]
fn a_frame_s_grab_is_darktable_s() {
    let frame = [[0.2, 0.2], [0.8, 0.2], [0.8, 0.6], [0.2, 0.6]];
    let border = [0.05, 0.05];
    for (at, grab) in [
        ([0.21, 0.21], FrameGrab::TOP_LEFT),
        ([0.79, 0.21], FrameGrab::TOP_RIGHT),
        ([0.79, 0.59], FrameGrab::BOTTOM_RIGHT),
        ([0.21, 0.59], FrameGrab::BOTTOM_LEFT),
        ([0.5, 0.21], FrameGrab::TOP),
        ([0.5, 0.59], FrameGrab::BOTTOM),
        ([0.21, 0.4], FrameGrab::LEFT),
        ([0.79, 0.4], FrameGrab::RIGHT),
        ([0.2, 0.4], FrameGrab::LEFT),
        ([0.5, 0.4], FrameGrab::CENTRE),
        ([0.26, 0.4], FrameGrab::CENTRE),
        ([0.1, 0.4], FrameGrab::NONE),
        ([0.5, 0.61], FrameGrab::NONE),
    ] {
        assert_eq!(frame_grab(&frame, at, border), grab, "{at:?}");
    }
    // A frame narrower than two borders: the right edge, the left one not nearer than half.
    let narrow = [[0.4, 0.2], [0.46, 0.2], [0.46, 0.6], [0.4, 0.6]];
    assert_eq!(frame_grab(&narrow, [0.44, 0.4], border), FrameGrab::RIGHT);
    assert_eq!(frame_grab(&narrow, [0.42, 0.4], border), FrameGrab::LEFT);
    // The whole photo: 0.45 each way, whatever the border.
    let whole = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
    for (at, grab) in [
        ([0.4, 0.4], FrameGrab::TOP_LEFT),
        ([0.6, 0.3], FrameGrab::TOP_RIGHT),
        ([0.5, 0.5], FrameGrab::CENTRE),
        ([0.5, 0.7], FrameGrab::BOTTOM),
    ] {
        assert_eq!(frame_grab(&whole, at, border), grab, "{at:?}");
    }
    assert!(FrameGrab::TOP_LEFT.resizes() && FrameGrab::RIGHT.resizes());
    for grab in [FrameGrab::CENTRE, FrameGrab::ALL, FrameGrab::NONE] {
        assert!(!grab.resizes(), "{grab:?}");
    }
}
