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

//! The frame's maths against darktable's `crop.c` at the reference release, each row's
//! expected value worked out by hand from darktable's code, its steps in the comment.

use super::*;

const LANDSCAPE: [u32; 2] = [6000, 4000];
const PORTRAIT: [u32; 2] = [4000, 6000];

fn close(actual: [f32; 4], expected: [f32; 4], what: &str) {
    for (a, e) in actual.iter().zip(expected) {
        assert!(
            (a - e).abs() < 1e-6,
            "{what}: {actual:?}, expected {expected:?}"
        );
    }
}

#[test]
fn aspect_is_darktables_aspect_ratio_get() {
    let rows: [(&str, [i32; 2], [u32; 2], f32); 12] = [
        ("3:2", [3, 2], LANDSCAPE, 1.5),
        // 3:2 and 2:3 the same aspect.
        ("2:3", [2, 3], LANDSCAPE, 1.5),
        ("3:2 flipped", [-3, 2], LANDSCAPE, 2.0 / 3.0),
        ("10:8 in print", [2445, 2032], LANDSCAPE, 2445.0 / 2032.0),
        ("freehand", [0, 0], LANDSCAPE, -1.0),
        // -1:-1: dn = -1, nn = -1, -nn / dn.
        ("unset", UNSET, LANDSCAPE, -1.0),
        ("original, landscape", [1, 0], LANDSCAPE, 1.5),
        ("original, portrait", [1, 0], PORTRAIT, 1.5),
        (
            "original flipped, landscape",
            [-1, 0],
            LANDSCAPE,
            4000.0 / 6000.0,
        ),
        (
            "original flipped, portrait",
            [-1, 0],
            PORTRAIT,
            4000.0 / 6000.0,
        ),
        ("original, empty", [1, 0], [0, 0], 0.0),
        // n:0 takes the input's: copysign(6000, 2) over 4000.
        ("2:0", [2, 0], LANDSCAPE, 1.5),
    ];
    for (what, ratio, original, expected) in rows {
        let actual = aspect(ratio, original, LANDSCAPE);
        assert!(
            (actual - expected).abs() < 1e-6,
            "{what}: {actual}, expected {expected}"
        );
    }
}

/// A row of `aspect_apply`'s table: what it is, the frame, the grab, the aspect, the stage
/// and the frame darktable leaves.
type ApplyRow = (&'static str, [f32; 4], FrameGrab, f32, [u32; 2], [f32; 4]);

#[test]
fn aspect_apply_is_darktables() {
    let rows: [ApplyRow; 8] = [
        // target_h = 6000 × 1 / (4000 × 1.5) = 1: the whole photo at its own aspect.
        (
            "3:2, whole",
            [0.0, 0.0, 1.0, 1.0],
            FrameGrab::HORIZONTAL,
            1.5,
            LANDSCAPE,
            [0.0, 0.0, 1.0, 1.0],
        ),
        // target_h = 6000 / (4000 × 16 / 9) = 0.84375, off = -0.15625, y = 0.078125.
        (
            "16:9, whole",
            [0.0, 0.0, 1.0, 1.0],
            FrameGrab::HORIZONTAL,
            16.0 / 9.0,
            LANDSCAPE,
            [0.0, 0.078125, 1.0, 0.84375],
        ),
        // The aspect turned to 9 / 16: target_h = 4000 / (6000 × 0.5625) = 32 / 27, off =
        // 5 / 27, y = -5 / 54. Above the top: w = 59 / 64, h = 59 / 54, x = 5 / 64, the
        // whole shrink to the left edge's side, as darktable's GRAB_HORIZONTAL holds
        // GRAB_LEFT. Below the bottom: w = 54 / 64, h = 1, x = 10 / 64.
        (
            "16:9, whole, portrait",
            [0.0, 0.0, 1.0, 1.0],
            FrameGrab::HORIZONTAL,
            16.0 / 9.0,
            PORTRAIT,
            [0.15625, 0.0, 0.84375, 1.0],
        ),
        // target_h = 6000 × 0.6 / (4000 × 1.5) = 0.6, off = 0.1, y = 0.25 - 0.05.
        (
            "left",
            [0.2, 0.25, 0.6, 0.5],
            FrameGrab::LEFT,
            1.5,
            LANDSCAPE,
            [0.2, 0.2, 0.6, 0.6],
        ),
        // target_w = 4000 × 0.5 × 1.5 / 6000 = 0.5, off = 0.2, x = 0.3 - 0.1.
        (
            "top",
            [0.3, 0.2, 0.3, 0.5],
            FrameGrab::TOP,
            1.5,
            LANDSCAPE,
            [0.2, 0.2, 0.5, 0.5],
        ),
        // Square: target_h = 0.75, target_w = 1 / 3, each side half way to its target.
        (
            "bottom right",
            [0.0, 0.0, 0.5, 0.5],
            FrameGrab::BOTTOM_RIGHT,
            1.0,
            LANDSCAPE,
            [0.0, 0.0, 5.0 / 12.0, 0.625],
        ),
        // The same, the left and top edges moving instead.
        (
            "top left",
            [0.5, 0.5, 0.5, 0.5],
            FrameGrab::TOP_LEFT,
            1.0,
            LANDSCAPE,
            [0.5 + 0.5 - 5.0 / 12.0, 0.5 + 0.5 - 0.625, 5.0 / 12.0, 0.625],
        ),
        // Freehand holds nothing.
        (
            "freehand",
            [0.1, 0.2, 0.3, 0.4],
            FrameGrab::HORIZONTAL,
            -1.0,
            LANDSCAPE,
            [0.1, 0.2, 0.3, 0.4],
        ),
    ];
    for (what, frame, grab, aspect, stage, expected) in rows {
        close(aspect_apply(frame, grab, aspect, stage), expected, what);
    }
}

/// A row of `commit_box`'s table: what it is, the frame, the terms, the stage and the
/// frame darktable leaves.
type CommitRow = (&'static str, [f32; 4], [i32; 2], [u32; 2], [f32; 4]);

#[test]
fn commit_box_is_darktables() {
    let rows: [CommitRow; 8] = [
        // 6000 × 4000 at 3:2: 6000 % 3 and 4000 % 2 are 0, nothing trimmed.
        (
            "3:2, whole",
            [0.0, 0.0, 1.0, 1.0],
            [3, 2],
            LANDSCAPE,
            [0.0, 0.0, 1.0, 1.0],
        ),
        // Height 6001 / 1.5 = 4000.667; 6001 % 3 = 1, half a pixel off the left; the
        // bottom clamped to 1.
        (
            "3:2, an odd width",
            [0.0, 0.0, 1.0, 1.0],
            [3, 2],
            [6001, 4000],
            [0.5 / 6001.0, 0.0, 6000.5 / 6001.0, 1.0],
        ),
        // Flipped on a landscape input: aspect 2 / 3, the width 4000 × 2 / 3 from the
        // height; the aligners 2 and 3, 2666 % 2 = 0 and 4000 % 3 = 1, half a pixel off
        // the top.
        (
            "3:2 flipped",
            [0.25, 0.0, 0.5, 1.0],
            [-3, 2],
            LANDSCAPE,
            [
                0.25,
                0.5 / 4000.0,
                (1500.0 + 8000.0 / 3.0) / 6000.0,
                3999.5 / 4000.0,
            ],
        ),
        // Letter, 110:85, is not exact: the height set from the width, 6000 / (110 / 85),
        // nothing trimmed, its bottom 4636.4 / 4000 clamped to 1 as darktable clamps it.
        (
            "letter",
            [0.0, 0.0, 1.0, 1.0],
            [110, 85],
            LANDSCAPE,
            [0.0, 0.0, 1.0, 1.0],
        ),
        (
            "letter, a frame inside",
            [0.0, 0.0, 0.5, 0.5],
            [110, 85],
            LANDSCAPE,
            [0.0, 0.0, 0.5, (3000.0 / (110.0 / 85.0)) / 4000.0],
        ),
        // Freehand and -1:-1 align nothing, only clamp.
        (
            "freehand",
            [0.995, 0.0, 0.005, 1.0],
            [0, 0],
            LANDSCAPE,
            [0.99, 0.0, 1.0, 1.0],
        ),
        (
            "unset",
            [0.1, 0.2, 0.3, 0.4],
            UNSET,
            LANDSCAPE,
            [0.1, 0.2, 0.4, 0.6],
        ),
        // The original image, d:0, aligns nothing either.
        (
            "original",
            [0.1, 0.2, 0.3, 0.4],
            [1, 0],
            LANDSCAPE,
            [0.1, 0.2, 0.4, 0.6],
        ),
    ];
    for (what, frame, ratio, stage, expected) in rows {
        close(commit_box(frame, ratio, stage), expected, what);
    }
}

#[test]
fn a_committed_frame_at_its_aspect_commits_the_same() {
    for (ratio, stage) in [
        ([3, 2], LANDSCAPE),
        ([16, 9], LANDSCAPE),
        ([16, 9], PORTRAIT),
        ([-16, 9], LANDSCAPE),
        ([7, 5], [6001, 4003]),
    ] {
        let at_aspect = aspect_apply(
            [0.0, 0.0, 1.0, 1.0],
            FrameGrab::HORIZONTAL,
            aspect(ratio, stage, stage),
            stage,
        );
        let once = commit_box(at_aspect, ratio, stage);
        let twice = commit_box(frame_of(once), ratio, stage);
        let again = commit_box(frame_of(twice), ratio, stage);
        close(again, twice, &format!("{ratio:?} on {stage:?}"));
    }
}

#[test]
fn typed_ratio_is_darktables() {
    let rows: [(&str, Result<[i32; 2], Typed>); 22] = [
        ("7:5", Ok([7, 5])),
        ("5/7", Ok([7, 5])),
        ("1.4", Ok([7, 5])),
        ("1,4", Ok([7, 5])),
        (" 3:2 ", Ok([3, 2])),
        ("14:10", Ok([7, 5])),
        ("1.5", Ok([3, 2])),
        ("2", Ok([2, 1])),
        // C's atoi stops at the first character that is not a digit.
        ("3:2abc", Ok([3, 2])),
        ("16777216:1", Ok([MAX_TERM as i32, 1])),
        ("33554432:2", Ok([MAX_TERM as i32, 1])),
        ("0:3", Err(PAIR)),
        ("3:0", Err(PAIR)),
        (":3", Err(PAIR)),
        ("-3:2", Err(PAIR)),
        ("16777217:1", Err(PAIR)),
        ("123456789012345678901:1", Err(PAIR)),
        // A separator at the end is no pair: read as a decimal.
        ("3:", Err(POSITIVE)),
        ("abc", Err(POSITIVE)),
        ("1.4.2", Err(POSITIVE)),
        ("0", Err(POSITIVE)),
        ("", Err(POSITIVE)),
    ];
    for (text, expected) in rows {
        assert_eq!(typed_ratio(text), expected, "{text:?}");
    }
}

#[test]
fn the_binary_gcd_is_the_greatest_common_divisor() {
    for (a, b, gcd) in [
        (14, 10, 2),
        (7, 5, 1),
        (48, 36, 12),
        (16, 16, 16),
        (1, 9, 1),
    ] {
        assert_eq!(binary_gcd(a, b), gcd, "{a}, {b}");
    }
}
