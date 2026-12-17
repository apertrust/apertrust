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

/// The drag's start is skipped only where its tool is on and its control at FROM: a tool
/// that is off holds FROM and renders nothing of it.
#[test]
fn the_drags_start_is_skipped_only_for_a_tool_on_at_from() {
    for (on, value, from, skipped) in [
        (true, Some(0.5), 0.5, true),
        (false, Some(0.5), 0.5, false),
        (true, Some(0.0), 0.5, false),
        (false, Some(0.0), 0.5, false),
        (true, None, 0.5, false),
        (false, None, 0.5, false),
    ] {
        assert_eq!(
            starts_at_from(on, value, from),
            skipped,
            "on {on}, at {value:?}, FROM {from}"
        );
    }
}

/// A drag that narrows the photo carries a zoom that started past Fit below it: what the
/// view renders follows the extent, the detail's scale above Fit and none at or below it,
/// and a drag that widens it again goes back.
#[test]
fn the_expected_render_follows_the_extent_across_fit() {
    let bounds = (1600, 1600);
    let view = View {
        scale: ViewScale::Factor(0.35),
        centre: [0.5, 0.5],
    };
    for (extent, expected) in [
        // The fitted scale, 1600 / 6720, is below 0.35: the detail at 0.35.
        ([6720, 4480], Some(0.35_f32)),
        // 0.35 is still above the fitted scale, 1600 / 5000.
        ([5000, 3333], Some(0.35_f32)),
        // Narrowed to 3360, whose fitted scale 0.476 is past 0.35: the fitted frame.
        ([3360, 2240], None),
        ([6720, 4480], Some(0.35_f32)),
    ] {
        assert_eq!(
            render_at(extent, bounds, &view),
            expected.map(f64::from),
            "{extent:?}"
        );
    }
}

/// `--change OPERATION.PARAM` with `--zoom` drags the control, of the parameter's name, of
/// the tool that owns the parameter, whatever the tool's id; it refuses a parameter no tool
/// owns or whose owner has no control of its name, and steps that change nothing.
#[test]
fn a_zoomed_drag_finds_the_tool_that_owns_the_parameter() {
    for (change, found) in [
        (
            "ashift.rotation=0.5:3",
            Ok(("rotate_and_perspective", "rotation")),
        ),
        ("exposure.exposure=0:1", Ok(("exposure", "exposure"))),
        (
            "filmicrgb.contrast=1:2",
            Err("filmicrgb.contrast: no tool owns it"),
        ),
        (
            "ashift.lensshift_v=0:0.5",
            Err("ashift.lensshift_v: no tool owns it"),
        ),
        ("ashift.rotation=1:1", Err("FROM and TO are the same")),
    ] {
        let drag = Drag::of(&drag::change(change).unwrap());
        match (drag, found) {
            (Ok(drag), Ok((tool, control))) => {
                assert_eq!((drag.tool.as_str(), drag.control.as_str()), (tool, control))
            }
            (Err(error), Err(said)) => {
                assert!(format!("{error:#}").contains(said), "{change}: {error:#}")
            }
            (drag, found) => panic!("{change}: {:?} for {found:?}", drag.err()),
        }
    }
}
