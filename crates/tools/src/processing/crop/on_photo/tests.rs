// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2021-2026  darktable developers (ported from src/iop/crop.c)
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
use crate::ControlValue;
use crate::photo_modes::At;

/// A 6000 by 4000 input, landscape.
const STAGE: [u32; 2] = [6000, 4000];
const NONE: Keys = Keys {
    shift: false,
    command: false,
};
const SHIFT: Keys = Keys {
    shift: true,
    command: false,
};
const COMMAND: Keys = Keys {
    shift: false,
    command: true,
};
const BOTH: Keys = Keys {
    shift: true,
    command: true,
};
const FREEHAND: f32 = -1.0;
const THREE_TWO: f32 = 1.5;

fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5)
}

#[track_caller]
fn assert_near(a: [f32; 4], b: [f32; 4]) {
    assert!(near(a, b), "{a:?} is not {b:?}");
}

/// A frame from 0.2 to 0.8 across and 0.2 to 0.8 down.
const MIDDLE: [f32; 4] = [0.2, 0.2, 0.6, 0.6];

/// A corner or an edge moves its sides; held to 1% and the photo's edges.
#[test]
fn a_corner_or_an_edge_moves_its_sides() {
    let dragged = |grab, to| drag(MIDDLE, grab, [0.5, 0.5], to, NONE, FREEHAND, STAGE);
    assert_near(
        dragged(FrameGrab::BOTTOM_RIGHT, [0.6, 0.55]),
        [0.2, 0.2, 0.7, 0.65],
    );
    assert_near(
        dragged(FrameGrab::TOP_LEFT, [0.4, 0.45]),
        [0.1, 0.15, 0.7, 0.65],
    );
    assert_near(dragged(FrameGrab::LEFT, [0.6, 0.9]), [0.3, 0.2, 0.5, 0.6]);
    // Stopped at the photo's edges.
    assert_near(dragged(FrameGrab::LEFT, [-1.0, 0.5]), [0.0, 0.2, 0.8, 0.6]);
    assert_near(dragged(FrameGrab::BOTTOM, [0.5, 2.0]), [0.2, 0.2, 0.6, 0.8]);
    // Never under 1%: the left edge stops 1% before the right.
    let past = dragged(FrameGrab::LEFT, [2.0, 0.5]);
    assert_near(past, [0.79, 0.2, 0.01, 0.6]);
    let past = dragged(FrameGrab::RIGHT, [-2.0, 0.5]);
    assert_near(past, [0.2, 0.2, 0.01, 0.6]);
}

/// At an aspect, a corner keeps its opposite where it was and the frame at the aspect,
/// and an edge moves the other sides about the frame's middle.
#[test]
fn an_aspect_holds_the_frame_from_what_was_grabbed() {
    let start = [0.2, 0.2, 0.6, 0.6];
    let [x, y, w, h] = drag(
        start,
        FrameGrab::BOTTOM_RIGHT,
        [0.8, 0.8],
        [0.9, 0.8],
        NONE,
        THREE_TWO,
        STAGE,
    );
    assert!((x - 0.2).abs() < 1e-6 && (y - 0.2).abs() < 1e-6, "{x} {y}");
    assert!(((w * 6000.0) / (h * 4000.0) - 1.5).abs() < 1e-3, "{w} {h}");
    let [x, y, w, h] = drag(
        start,
        FrameGrab::RIGHT,
        [0.8, 0.5],
        [0.7, 0.5],
        NONE,
        THREE_TWO,
        STAGE,
    );
    assert!((x - 0.2).abs() < 1e-6 && (w - 0.5).abs() < 1e-6, "{x} {w}");
    assert!(((w * 6000.0) / (h * 4000.0) - 1.5).abs() < 1e-3, "{w} {h}");
    // The height about the frame's middle.
    assert!((y + h / 2.0 - 0.5).abs() < 1e-6, "{y} {h}");
}

/// Inside, the frame moves, stopped at the photo's edges; Shift keeps its left edge, Cmd
/// or Ctrl its top, both hold it still.
#[test]
fn inside_the_frame_moves_it_and_the_keys_lock_it() {
    let moved = |to, keys| {
        drag(
            MIDDLE,
            FrameGrab::CENTRE,
            [0.5, 0.5],
            to,
            keys,
            FREEHAND,
            STAGE,
        )
    };
    assert_near(moved([0.6, 0.45], NONE), [0.3, 0.15, 0.6, 0.6]);
    assert_near(moved([2.0, -2.0], NONE), [0.4, 0.0, 0.6, 0.6]);
    assert_near(moved([0.6, 0.45], SHIFT), [0.2, 0.15, 0.6, 0.6]);
    assert_near(moved([0.6, 0.45], COMMAND), [0.3, 0.2, 0.6, 0.6]);
    assert_near(moved([0.6, 0.45], BOTH), MIDDLE);
    // Outside, nothing.
    let outside = drag(
        MIDDLE,
        FrameGrab::NONE,
        [0.1, 0.1],
        [0.5, 0.5],
        NONE,
        FREEHAND,
        STAGE,
    );
    assert_near(outside, MIDDLE);
}

/// Shift on a corner or an edge scales the frame about its centre, its proportions kept,
/// held to 1% and to the photo, moved inside it where the centre gives way.
#[test]
fn shift_scales_the_frame_about_its_centre() {
    let scaled =
        |start, grab, from: [f32; 2], to| drag(start, grab, from, to, SHIFT, FREEHAND, STAGE);
    // The bottom-right corner 0.1 outward across, 0.05 down: the larger, (0.6 + 0.2) / 0.6.
    let grown = scaled(MIDDLE, FrameGrab::BOTTOM_RIGHT, [0.8, 0.8], [0.9, 0.85]);
    let ratio = 0.8 / 0.6;
    let side = 0.6 * ratio;
    assert_near(grown, [0.5 - side / 2.0, 0.5 - side / 2.0, side, side]);
    // An edge alone: the left one 0.1 inward.
    let shrunk = scaled(MIDDLE, FrameGrab::LEFT, [0.2, 0.5], [0.3, 0.5]);
    assert_near(shrunk, [0.3, 0.3, 0.4, 0.4]);
    // Held to 1%.
    let least = scaled(MIDDLE, FrameGrab::LEFT, [0.2, 0.5], [0.9, 0.5]);
    assert_near(least, [0.495, 0.495, 0.01, 0.01]);
    // Held to the photo, and moved inside it.
    let corner = [0.0, 0.0, 0.4, 0.4];
    let most = scaled(corner, FrameGrab::RIGHT, [0.4, 0.2], [2.0, 0.2]);
    assert_near(most, [0.0, 0.0, 1.0, 1.0]);
    let moved = scaled(corner, FrameGrab::RIGHT, [0.4, 0.2], [0.5, 0.2]);
    assert_near(moved, [0.0, 0.0, 0.6, 0.6]);
}

/// A right-click resets the frame to the whole photo at the aspect from its top-left
/// corner, darktable's `_aspect_apply(GRAB_BOTTOM_RIGHT)`.
#[test]
fn a_reset_is_the_whole_photo_at_the_aspect() {
    assert_near(reset(FREEHAND, STAGE), [0.0, 0.0, 1.0, 1.0]);
    // 16:9 on a 3:2 photo: the whole width, the height cut from the bottom.
    let [x, y, w, h] = reset(16.0 / 9.0, STAGE);
    assert_near(
        [x, y, w, h],
        [0.0, 0.0, 1.0, 6000.0 / (16.0 / 9.0) / 4000.0],
    );
}

fn values(margins: [f32; 4], terms: [i32; 2]) -> Controls {
    let mut values = Controls::new();
    for (margin, value) in super::super::MARGINS.into_iter().zip(margins) {
        values.set(margin, ControlValue::Number(value));
    }
    values.set(super::super::RATIO_D, ControlValue::Number(terms[0] as f32));
    values.set(super::super::RATIO_N, ControlValue::Number(terms[1] as f32));
    values
}

fn photo() -> ImageContext {
    ImageContext {
        stage: Some(STAGE),
        ..ImageContext::full(6000, 4000)
    }
}

fn press(at: [f32; 2], to: [f32; 2], secondary: bool, keys: Keys) -> OperationGesture {
    let point = |p: [f32; 2]| At {
        input: p,
        output: p,
    };
    OperationGesture::Drag {
        from: point(at),
        pressed: point(at),
        to: point(to),
        secondary,
        keys,
        border: [0.005, 0.0075],
        done: true,
    }
}

/// A right-click writes the reset frame's margins, all four, and nothing on a frame that
/// already is the reset one.
#[test]
fn a_right_click_resets_once() {
    let cropped = values([10.0, 10.0, 10.0, 10.0], [0, 0]);
    let writes = gesture(
        &press([0.5, 0.5], [0.5, 0.5], true, NONE),
        &cropped,
        &photo(),
    );
    let writes = writes.expect("the frame reset");
    for margin in super::super::MARGINS {
        assert_eq!(writes.number(margin), 0.0, "{margin}");
    }
    let whole = values([0.0; 4], [0, 0]);
    assert_eq!(
        gesture(&press([0.5, 0.5], [0.5, 0.5], true, NONE), &whole, &photo()),
        None
    );
}

/// A drag writes every margin of the frame it leaves, its keys reaching it: Shift inside
/// keeps the left margin.
#[test]
fn a_drag_writes_every_margin() {
    let start = values([20.0, 20.0, 20.0, 20.0], [0, 0]);
    let moved = gesture(
        &press([0.5, 0.5], [0.6, 0.6], false, NONE),
        &start,
        &photo(),
    )
    .unwrap();
    assert!((moved.number("left") - 30.0).abs() < 1e-3, "{moved:?}");
    assert!((moved.number("right") - 10.0).abs() < 1e-3, "{moved:?}");
    let held = gesture(
        &press([0.5, 0.5], [0.6, 0.6], false, SHIFT),
        &start,
        &photo(),
    )
    .unwrap();
    assert!((held.number("left") - 20.0).abs() < 1e-3, "{held:?}");
    assert!((held.number("top") - 30.0).abs() < 1e-3, "{held:?}");
}

/// A drag outside the frame, in the darkened photo round it, grabs nothing and writes
/// nothing, so it adds no step.
#[test]
fn a_drag_outside_the_frame_writes_nothing() {
    let start = values([20.0, 20.0, 20.0, 20.0], [3, 2]);
    let outside = press([0.05, 0.05], [0.3, 0.3], false, NONE);
    assert_eq!(gesture(&outside, &start, &photo()), None);
}

/// The frame's mark: its outline, which grabs, and its size over its aspect, "3:2" or
/// "2:3" by the frame's way up, as the Aspect list names it, darktable's ratio in Freehand; the whole photo with its
/// size and ratio while Crop is off.
#[test]
fn the_frame_shows_its_size_and_aspect() {
    let image = photo();
    let words = |margins, terms| {
        let marks = marks(Some(&values(margins, terms)), &image);
        let [mark] = marks.as_slice() else {
            panic!("one mark: {marks:?}")
        };
        assert_eq!((mark.style, mark.grabs), (Style::Frame, true));
        let label = mark.label.clone().expect("its words");
        (label.lines.iter())
            .map(|line| (line.id.clone(), line.args.clone()))
            .collect::<Vec<_>>()
    };
    let owned = |id: &str, args: &[(&str, f32)]| {
        let args = args.iter().map(|&(n, v)| (n.to_owned(), v)).collect();
        (id.to_owned(), args)
    };
    let size = |width, height| {
        owned(
            "tool-crop-frame-size",
            &[("width", width), ("height", height)],
        )
    };
    assert_eq!(
        words([0.0; 4], [3, 2]),
        [
            size(6000.0, 4000.0),
            owned("tool-crop-frame-aspect", &[("d", 3.0), ("n", 2.0)])
        ]
    );
    // Turned: a tall frame, its terms the other way.
    let w = 4000.0 * 2.0 / 3.0;
    let side = (100.0 - w / 6000.0 * 100.0) / 2.0;
    let tall = words([side, side, 0.0, 0.0], [-3, 2]);
    assert_eq!(
        tall[1],
        owned("tool-crop-frame-aspect", &[("d", 2.0), ("n", 3.0)])
    );
    // Aligned to whole 2:3 steps, as the export writes it.
    assert_eq!(tall[0], size(2666.0, 3999.0));
    // An option's stored terms read as its option does: 9:7's 45:35, the golden ratio by
    // its symbol, turned the other way, and a cinema ratio's to two places.
    assert_eq!(
        words([0.0; 4], [45, 35])[1],
        owned("tool-crop-frame-aspect", &[("d", 9.0), ("n", 7.0)])
    );
    assert_eq!(
        words([0.0; 4], [16_180_340, 10_000_000])[1],
        owned("tool-crop-frame-golden", &[])
    );
    assert_eq!(
        words([side, side, 0.0, 0.0], [-16_180_340, 10_000_000])[1],
        owned("tool-crop-frame-golden-tall", &[])
    );
    assert_eq!(
        words([0.0; 4], [185, 100])[1],
        owned("tool-crop-frame-wide", &[("ratio", 1.85)])
    );
    // Other terms past two digits: their ratio.
    assert_eq!(
        words([0.0; 4], [173, 100])[1],
        owned("tool-crop-frame-wide", &[("ratio", 1.73)])
    );
    // Freehand: the ratio to two places, wide, tall or square.
    assert_eq!(
        words([0.0; 4], [0, 0])[1],
        owned("tool-crop-frame-wide", &[("ratio", 1.5)])
    );
    assert_eq!(
        words([25.0, 25.0, 0.0, 0.0], [0, 0])[1],
        owned("tool-crop-frame-tall", &[("ratio", 1.33)])
    );
    assert_eq!(
        words([25.0, 25.0, 0.0, 25.0], [0, 0])[1],
        owned("tool-crop-frame-square", &[])
    );
    // Off: the whole photo, its size and ratio.
    let off = marks(None, &image);
    assert_eq!(
        off[0].shape,
        Shape::Outline(vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]])
    );
    let label = off[0].label.clone().expect("its words");
    let lines: Vec<_> = (label.lines.iter())
        .map(|line| (line.id.clone(), line.args.clone()))
        .collect();
    assert_eq!(
        lines,
        [
            size(6000.0, 4000.0),
            owned("tool-crop-frame-wide", &[("ratio", 1.5)])
        ]
    );
}

/// A frame at an aspect dragged down to the least commits its aspect, every side 1% of
/// the photo or more once aligned: 16:9, 7:5 and 3:1 on a 6000 × 4000 photo, from the
/// bottom-right corner and from the top-left, where darktable's least would leave a side
/// under 1% and the margins raise it alone, a 3:1 frame of 60 × 20 pixels 60 × 40.
#[test]
fn a_frame_at_an_aspect_keeps_it_at_the_least() {
    for terms in [[16, 9], [7, 5], [3, 1]] {
        let start = values([20.0, 20.0, 20.0, 20.0], terms);
        for (at, to) in [([0.8, 0.8], [0.0, 0.0]), ([0.2, 0.2], [1.0, 1.0])] {
            let writes = gesture(&press(at, to, false, NONE), &start, &photo());
            let writes = writes.expect("the frame's margins");
            let [left, top, right, bottom] = edges(&writes);
            let (w, h) = ((right - left) * 6000.0, (bottom - top) * 4000.0);
            assert!(w >= 59.99 && h >= 39.99, "{terms:?} {w} × {h}");
            let (d, n) = (terms[0] as f32, terms[1] as f32);
            // At the aspect within the two pixels `commit_box`'s truncation leaves, as
            // darktable's does, where the margins alone would miss it by tens.
            assert!((w - h * d / n).abs() <= 2.0, "{terms:?} {w} × {h}");
            // At the least: the side that binds within a step and a pixel of 1%.
            let step = d.max(n);
            let over = (w - 60.0).min(h - 40.0);
            assert!(over <= step + 1.0, "{terms:?} {w} × {h}");
        }
    }
}

/// A frame at an aspect whose edge is dragged to the least grows across the drag about
/// its middle, as `_aspect_apply` holds it: 3:1 on a 6000 × 4000 photo, its left edge
/// dragged past the right, stays centred down the photo, not grown down from its top.
#[test]
fn an_edge_at_the_least_grows_about_the_middle() {
    let start = values([20.0, 20.0, 20.0, 20.0], [3, 1]);
    let writes = gesture(
        &press([0.2, 0.5], [1.0, 0.5], false, NONE),
        &start,
        &photo(),
    );
    let [_, top, _, bottom] = edges(&writes.expect("the frame's margins"));
    let middle = (top + bottom) / 2.0 * 4000.0;
    assert!((middle - 2000.0).abs() <= 1.0, "{top} to {bottom}");
}

/// A frame at an aspect at 1 % high never grows when moved: 3:1 at 120 × 40
/// on a 6000 × 4000 photo, as a typed Size leaves it, moved from inside, zoomed in so its
/// handles leave room to.
#[test]
fn a_frame_at_the_least_never_grows_when_moved() {
    let start = values([49.0, 49.0, 49.5, 49.5], [3, 1]);
    let size = |values: &Controls| {
        let [left, top, right, bottom] = edges(values);
        [(right - left) * 6000.0, (bottom - top) * 4000.0]
    };
    let [left, top, right, bottom] = edges(&start);
    let middle = [(left + right) / 2.0, (top + bottom) / 2.0];
    let to = [middle[0] + 0.1, middle[1] + 0.1];
    let mut zoomed = press(middle, to, false, NONE);
    if let OperationGesture::Drag { border, .. } = &mut zoomed {
        *border = [0.001; 2];
    }
    let moved = gesture(&zoomed, &start, &photo());
    let [w, h] = size(&moved.expect("the frame's margins"));
    let [was_w, was_h] = size(&start);
    // Aligned again it may lose part of a step, as any move does.
    assert!(
        w <= was_w + 0.5 && h <= was_h + 0.5,
        "{was_w} × {was_h} to {w} × {h}"
    );
}

/// A tiny frame at an aspect grown to its least commits within a pixel of its aspect,
/// though the least puts a side at a whole number of steps, where a float a hair under
/// would lose a step to the trim: frames from 8 pixels up, at each grab and Shift, in the
/// middle and at the photo's corner, on landscape, portrait and turned aspects.
#[test]
fn a_frame_grown_to_the_least_commits_at_its_aspect() {
    let mut grown = 0;
    for (stage, terms) in [
        ([1000, 4000], [-7, 5]),
        ([1000, 4000], [7, 5]),
        ([6000, 4000], [7, 5]),
        ([5600, 4000], [16, 9]),
        ([4000, 6000], [3, 2]),
    ] {
        let [wd, ht] = stage.map(|side| side as f32);
        let aspect = aspect(terms, stage, stage);
        for (grab, at, keys) in [
            (FrameGrab::BOTTOM_RIGHT, 0.3, NONE),
            (FrameGrab::TOP_LEFT, 0.3, NONE),
            (FrameGrab::RIGHT, 0.3, NONE),
            (FrameGrab::BOTTOM, 0.3, NONE),
            (FrameGrab::BOTTOM_LEFT, 0.0, SHIFT),
            (FrameGrab::BOTTOM_RIGHT, 0.0, SHIFT),
            (FrameGrab::TOP_LEFT, 0.0, NONE),
        ] {
            for k in 0..4000 {
                let side = 0.002 + k as f32 * 0.000_004;
                let frame = aspect_apply([at, at, side, side], grab, aspect, stage);
                let least = least(frame, grab, keys, terms, stage);
                if least == frame {
                    continue;
                }
                grown += 1;
                let want = frame[2] * wd / (frame[3] * ht);
                let [_, _, w, h] = frame_of(commit_box(least, terms, stage));
                let (w, h) = (w * wd, h * ht);
                let off = (w - h * want).abs().min((h - w / want).abs());
                assert!(off < 1.0, "{stage:?} {terms:?} {grab:?} k {k}: {w} × {h}");
            }
        }
    }
    assert!(grown > 10_000, "{grown} grown");
}
