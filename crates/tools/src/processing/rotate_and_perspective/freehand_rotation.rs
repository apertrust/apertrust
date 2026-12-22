// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2016-2026  darktable developers (ported from src/iop/ashift.c)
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

//! Freehand rotation's gestures and marks (decision 124; `docs/tools/rotate-and-perspective.md`,
//! Freehand rotation): a drag inside the crop area in Original format moves it, darktable's
//! `crop_adjust`; a drag elsewhere, or anywhere in Largest area and Off, rotates the photo
//! about its centre, live; a secondary drag draws a line that sets Rotation on release,
//! darktable's `_calculate_straightening`. Each reads its points in `ashift`'s output,
//! uncropped while Freehand rotation is on, where the margins are shares of it, so a photo
//! Orientation turns or mirrors after the tool still turns with the pointer.

use apertrust_color::perspective::{Margins, crop_adjust, straightening};

use super::{MARGINS, fit_extent, params};
use crate::photo_modes::{At, Mark, OperationGesture, Shape, Stage, Style};
use crate::{ControlValue, Controls};

/// Automatic cropping's Original format, the one whose crop area a drag moves.
const ORIGINAL_FORMAT: u32 = 2;

/// What `gesture` writes from `values`, the tool's as it began: see the module's doc. A
/// drag back at its press writes the values it began with.
pub(super) fn gesture(
    gesture: &OperationGesture,
    stage: Stage,
    values: &Controls,
    width: u32,
    height: u32,
) -> Option<Controls> {
    let OperationGesture::Drag {
        from,
        pressed,
        to,
        secondary,
        done,
        ..
    } = *gesture
    else {
        return None;
    };
    let mut writes = Controls::new();
    if secondary {
        // The line sets Rotation as it is let go; one of no length, as the client sends a
        // line too short to read, sets nothing.
        if !done || from == to {
            return None;
        }
        let line =
            [0, 1].map(|axis| (to.output[axis] - from.output[axis]) * stage.output[axis] as f32);
        let turn = straightening(line);
        if turn == 0.0 {
            return None;
        }
        writes.set("rotation", rotation(values.number("rotation") + turn));
    } else if moves_crop(values, pressed) {
        // Back at its press, the crop area as the drag began.
        let margins = if from == to {
            let [cl, cr, ct, cb] = MARGINS.map(|margin| values.number(margin));
            Margins { cl, cr, ct, cb }
        } else {
            moved(values, from, to, width, height)?
        };
        let Margins { cl, cr, ct, cb } = margins;
        for (id, value) in MARGINS.iter().zip([cl, cr, ct, cb]) {
            writes.set(id, ControlValue::Number(value));
        }
    } else {
        let swept = swept(from, to, stage);
        writes.set("rotation", rotation(values.number("rotation") + swept));
    }
    Some(writes)
}

/// Whether a drag pressed at `pressed`, as it was mapped when the drag began, moves the
/// crop area, `values` the tool's then: in Original format, pressed inside it. Decided so
/// once for the whole drag, as a turn's steps grow the output and move the press nearer
/// its centre.
fn moves_crop(values: &Controls, pressed: At) -> bool {
    let [x, y] = pressed.output;
    values.choice("automatic_cropping") == ORIGINAL_FORMAT
        && (values.number("left_edge")..=values.number("right_edge")).contains(&x)
        && (values.number("top_edge")..=values.number("bottom_edge")).contains(&y)
}

/// darktable's `crop_adjust` for the crop area pressed at `from` and dragged to `to`: its
/// centre at the press moved by the pointer's move, in shares of the output, on the extent
/// the crop fit runs on; `None` for a rectangle under 1% of the photo.
fn moved(values: &Controls, from: At, to: At, width: u32, height: u32) -> Option<Margins> {
    let centre = [
        (values.number("left_edge") + values.number("right_edge")) / 2.0 + to.output[0]
            - from.output[0],
        (values.number("top_edge") + values.number("bottom_edge")) / 2.0 + to.output[1]
            - from.output[1],
    ];
    let [width, height] = fit_extent(width, height);
    crop_adjust(&params(values).correction(), width, height, centre)
}

/// The angle in degrees the pointer sweeps about the output's centre from `from` to `to`,
/// clockwise on the screen positive, as Rotation turns the photo, the shorter way round.
fn swept(from: At, to: At, stage: Stage) -> f32 {
    let angle = |at: At| {
        let [x, y] = [0, 1].map(|axis| (at.output[axis] - 0.5) * stage.output[axis] as f32);
        y.atan2(x)
    };
    let turn = (angle(to) - angle(from)).to_degrees();
    turn - 360.0 * (turn / 360.0).round()
}

/// Rotation's value for `degrees`: wrapped into −180° to 180° and rounded to the slider's
/// two decimals, as darktable's `dt_bauhaus_slider_set` holds a value in degrees.
fn rotation(degrees: f32) -> ControlValue {
    let wrapped = if (-180.0..=180.0).contains(&degrees) {
        degrees
    } else {
        -180.0 + (degrees + 540.0).rem_euclid(360.0)
    };
    ControlValue::Number((wrapped * 100.0).round() / 100.0)
}

/// Freehand rotation's marks from `values`, none while the tool is off: the crop area, which a
/// press grabs in Original format; and while a secondary drag is under way, its line.
pub(super) fn marks(values: Option<&Controls>, under_way: Option<&OperationGesture>) -> Vec<Mark> {
    let mut marks = Vec::new();
    if let Some(values) = values {
        let [cl, cr, ct, cb] = MARGINS.map(|margin| values.number(margin));
        marks.push(Mark {
            shape: Shape::Outline(vec![[cl, ct], [cr, ct], [cr, cb], [cl, cb]]),
            style: Style::Crop,
            grabs: values.choice("automatic_cropping") == ORIGINAL_FORMAT,
            label: None,
            tones: None,
        });
    }
    if let Some(&OperationGesture::Drag {
        from,
        to,
        secondary: true,
        ..
    }) = under_way
    {
        marks.push(Mark {
            shape: Shape::Line([from.output, to.output]),
            style: Style::Normal,
            grabs: false,
            label: None,
            tones: None,
        });
    }
    marks
}

#[cfg(test)]
mod tests;
