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

//! Crop's frame on the photo (decision 124; `docs/tools/crop.md`, On the photo): its
//! Adjust photo mode, `crop`, under which the viewport shows the photo uncropped with the
//! frame as its mark, its size and aspect in its centre; and what a drag and a right-click
//! do to it, darktable's `mouse_moved` and `button_pressed` (`crop.c` 1672–1945), each
//! drag committed as `button_released` commits it, through `_commit_box`. Its points are
//! shares of crop's input, which the view leaves whole, so the input and the output agree.

use apertrust_color::crop::MIN_CROP_SIZE;
use apertrust_plugin::ImageContext;

use super::frame::{aspect, aspect_apply, commit_box, frame_of, steps};
use super::{ASPECTS, edges, every_margin, exported, input, ratio, writes_to};
use crate::Controls;
use crate::photo_modes::{
    FrameGrab, Keys, Mark, MarkLabel, MarkWords, OperationGesture, Shape, Style, frame_grab,
};

/// The frame after a drag from `from` to `to` that grabbed `grab` of `start`, `x`, `y`,
/// `w` and `h` in shares of an input `stage` wide and high, with `keys` held at its press,
/// darktable's `mouse_moved` (`crop.c` 1696–1793) worked from the press each step:
///
/// - inside, the frame moved, held inside the input; Shift keeps its left edge, Cmd or
///   Ctrl its top;
/// - a corner or an edge with Shift, the frame scaled about its centre, its proportions at
///   the press kept, held between 1% and the input, and moved inside it;
/// - a corner or an edge, its sides moved, held to 1% and the input's edges;
///
/// then held at `aspect` from what was grabbed (`_aspect_apply`). Nothing outside it.
pub fn drag(
    start: [f32; 4],
    grab: FrameGrab,
    from: [f32; 2],
    to: [f32; 2],
    keys: Keys,
    aspect: f32,
    stage: [u32; 2],
) -> [f32; 4] {
    if grab == FrameGrab::NONE {
        return start;
    }
    let [x, y, w, h] = start;
    let [dx, dy] = [to[0] - from[0], to[1] - from[1]];
    let mut frame = start;
    // A press inside moves the whole frame, darktable's `GRAB_ALL`.
    let grab = if grab.resizes() { grab } else { FrameGrab::ALL };
    if grab == FrameGrab::ALL {
        if !keys.shift {
            frame[0] = (x + dx).max(0.0).min(1.0 - w);
        }
        if !keys.command {
            frame[1] = (y + dy).max(0.0).min(1.0 - h);
        }
    } else {
        if keys.shift {
            frame = scaled(start, grab, [dx, dy]);
        } else {
            if grab.holds(FrameGrab::LEFT) {
                let right = x + w;
                frame[0] = (x + dx).max(0.0).min(right - MIN_CROP_SIZE);
                frame[2] = right - frame[0];
            }
            if grab.holds(FrameGrab::TOP) {
                let bottom = y + h;
                frame[1] = (y + dy).max(0.0).min(bottom - MIN_CROP_SIZE);
                frame[3] = bottom - frame[1];
            }
            if grab.holds(FrameGrab::RIGHT) {
                frame[2] = (w + dx).clamp(MIN_CROP_SIZE, 1.0);
            }
            if grab.holds(FrameGrab::BOTTOM) {
                frame[3] = (h + dy).clamp(MIN_CROP_SIZE, 1.0);
            }
        }
        frame[2] = frame[2].min(1.0 - frame[0]);
        frame[3] = frame[3].min(1.0 - frame[1]);
    }
    aspect_apply(frame, grab, aspect, stage)
}

/// `frame`, at the aspect `terms` on an input `stage` wide and high, grown at its
/// proportions where a side would end under 1% of the input's side along it once
/// [`commit_box`] trims it to its steps ([`steps`]), which the margins would then raise on
/// its own, losing the aspect: on each axis from the edge `grab` leaves where it is, about
/// the middle where it holds neither edge or Shift scales about the centre, held inside
/// the input.
fn least(
    frame: [f32; 4],
    grab: FrameGrab,
    keys: Keys,
    terms: [i32; 2],
    stage: [u32; 2],
) -> [f32; 4] {
    let [x, y, w, h] = frame;
    let [wd, ht] = stage.map(|side| side as f32);
    let [across, down] = steps(terms, stage).map_or([0.0; 2], |steps| steps.map(|s| s as f32));
    // A side's least in the input's shares: 1% and a step the trim may take off.
    let by = ((MIN_CROP_SIZE + across / wd) / w).max((MIN_CROP_SIZE + down / ht) / h);
    if by <= 1.0 || !by.is_finite() {
        return frame;
    }
    let [nw, nh] = [w * by, h * by].map(|side| side.min(1.0));
    // Where the side grows from: its far edge kept, its near one, or its middle.
    let from = |start: f32, side: f32, grown: f32, near: FrameGrab, far: FrameGrab| {
        let held = (keys.shift, grab.holds(near), grab.holds(far));
        match held {
            (false, true, false) => start + side - grown,
            (false, false, true) => start,
            _ => start - (grown - side) / 2.0,
        }
    };
    let nx = from(x, w, nw, FrameGrab::LEFT, FrameGrab::RIGHT);
    let ny = from(y, h, nh, FrameGrab::TOP, FrameGrab::BOTTOM);
    [nx.clamp(0.0, 1.0 - nw), ny.clamp(0.0, 1.0 - nh), nw, nh]
}

/// `start` scaled about its centre by a drag of `[dx, dy]` on `grab`, darktable's
/// `shift_hold` branch (`crop.c` 1715–1764): the width less twice the move inward over the
/// width for a left or a right grab, the same with the height for a top or a bottom one,
/// the larger at a corner; held so neither side is under 1% or over the input; moved
/// inside the input where the centre gives way.
fn scaled([x, y, w, h]: [f32; 4], grab: FrameGrab, [dx, dy]: [f32; 2]) -> [f32; 4] {
    let mut ratio = 0.0_f32;
    if grab.holds(FrameGrab::LEFT) || grab.holds(FrameGrab::RIGHT) {
        let inward = if grab.holds(FrameGrab::LEFT) { dx } else { -dx };
        ratio = (w - 2.0 * inward) / w;
    }
    if grab.holds(FrameGrab::TOP) || grab.holds(FrameGrab::BOTTOM) {
        let inward = if grab.holds(FrameGrab::TOP) { dy } else { -dy };
        ratio = ratio.max((h - 2.0 * inward) / h);
    }
    if w * ratio < MIN_CROP_SIZE {
        ratio = MIN_CROP_SIZE / w;
    }
    if h * ratio < MIN_CROP_SIZE {
        ratio = MIN_CROP_SIZE / h;
    }
    if w * ratio > 1.0 {
        ratio = 1.0 / w;
    }
    if h * ratio > 1.0 {
        ratio = 1.0 / h;
    }
    let (nw, nh) = (w * ratio, h * ratio);
    let nx = (x - (nw - w) / 2.0).max(0.0).min(1.0 - nw);
    let ny = (y - (nh - h) / 2.0).max(0.0).min(1.0 - nh);
    [nx, ny, nw, nh]
}

/// The frame a right-click resets to on an input `stage` wide and high, darktable's
/// secondary `button_pressed` (`crop.c` 1932–1941): the whole input, held at `aspect` from
/// its top-left corner.
pub fn reset(aspect: f32, stage: [u32; 2]) -> [f32; 4] {
    aspect_apply([0.0, 0.0, 1.0, 1.0], FrameGrab::BOTTOM_RIGHT, aspect, stage)
}

/// What `gesture` writes, worked from `values` as it began on `image`, crop's input its
/// stage: a drag the margins of the frame it leaves ([`drag`]), a resize grown at its
/// aspect to the least (`least`), a right-click those of the
/// frame reset ([`reset`]), each aligned and clamped as `_commit_box` leaves it, every
/// margin together; nothing for a drag outside the frame, which grabs nothing, or a
/// right-click that leaves the frame as it is.
pub fn gesture(
    gesture: &OperationGesture,
    values: &Controls,
    image: &ImageContext,
) -> Option<Controls> {
    let OperationGesture::Drag {
        from,
        pressed,
        to,
        secondary,
        keys,
        border,
        ..
    } = *gesture
    else {
        return None;
    };
    let terms = ratio(values);
    let stage = input(image);
    let aspect = aspect(terms, [image.width, image.height], stage);
    let start = frame_of(edges(values));
    if secondary {
        let reset = commit_box(reset(aspect, stage), terms, stage);
        return (!writes_to(reset, values).is_empty()).then(|| every_margin(reset));
    }
    let grab = frame_grab(&outline(start), pressed.input, border);
    if grab == FrameGrab::NONE {
        return None;
    }
    let moved = drag(start, grab, from.input, to.input, keys, aspect, stage);
    // A move keeps the frame's size; a resize ends at the least.
    let moved = match grab.resizes() {
        true => least(moved, grab, keys, terms, stage),
        false => moved,
    };
    Some(every_margin(commit_box(moved, terms, stage)))
}

/// The frame's mark ([`Style::Frame`]): its outline through its four corners, from the
/// top left clockwise, which grabs, and its size over its aspect in its centre; while
/// Crop is off, `values` none, its defaults', a DNG's user crop or else the whole photo,
/// with its size and ratio, so
/// a drag turns it on.
pub fn marks(values: Option<&Controls>, image: &ImageContext) -> Vec<Mark> {
    let values = values.map_or_else(|| super::photo_defaults(image), Controls::clone);
    vec![Mark {
        shape: Shape::Outline(outline(frame_of(edges(&values)))),
        style: Style::Frame,
        grabs: true,
        label: Some(label(&values, image)),
        tones: None,
    }]
}

/// The corners of `frame`, `x`, `y`, `w` and `h`, from the top left clockwise.
fn outline([x, y, w, h]: [f32; 4]) -> Vec<[f32; 2]> {
    vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]]
}

/// The largest term the frame's words show as it is: a larger one, a preset's stored
/// precision, shows as the terms' ratio.
const TERM: i32 = 99;

/// The frame's words: its size in full-size pixels, `tool-crop-frame-size`, over its
/// aspect, [`aspect_words`]; or, with no aspect, freehand or the original image's, the
/// frame's ratio to two places, "1.47:1", "1:1.47" or "1:1" (darktable's `crop.c`
/// 1578–1590, its brackets and spaces dropped as the Aspect list has none; `tool-crop-frame-wide`, `-tall`,
/// `-square`).
fn label(values: &Controls, image: &ImageContext) -> MarkLabel {
    let [_, _, width, height] = exported(values, image);
    let size = words(
        "tool-crop-frame-size",
        &[("width", width as f32), ("height", height as f32)],
    );
    let [d, n] = ratio(values);
    let (long, short) = (d.abs().max(n), d.abs().min(n));
    let aspect = if d != 0 && short > 0 {
        aspect_words([long, short], width < height)
    } else {
        let ratio = f64::from(width) / f64::from(height.max(1));
        if ratio > 1.0 {
            words("tool-crop-frame-wide", &[("ratio", two(ratio))])
        } else if ratio < 1.0 {
            words("tool-crop-frame-tall", &[("ratio", two(1.0 / ratio))])
        } else {
            words("tool-crop-frame-square", &[])
        }
    };
    MarkLabel {
        lines: vec![size, aspect],
    }
}

/// How the aspect of terms `long` to `short` reads on the frame, `tall` the other way
/// round, as its option in the Aspect list reads before its name: 9:7's stored 45:35 as
/// "9:7", US Letter's 110:85 as "22:17", the panorama's 300:100 as "3:1", the print's
/// 2445:2032 as "6:5"; √2 and the golden ratio by their symbols, "√2:1" and "φ:1"
/// (`tool-crop-frame-root-two`, `-golden`, each with its `-tall`); other terms up to 99
/// as they are, "3:2" or "2:3" (`tool-crop-frame-aspect`); larger ones, the cinema ratios'
/// and 1080:566, as their ratio to two places, "1.85:1" or "1.91:1" (`-wide`, `-tall`).
pub fn aspect_words([long, short]: [i32; 2], tall: bool) -> MarkWords {
    let option = (ASPECTS.iter())
        .find(|(_, terms)| *terms == [long, short])
        .map(|(id, _)| *id);
    let [long, short] = match option {
        Some("ratio_6_5") => [6, 5],
        Some("ratio_9_7") => [9, 7],
        Some("ratio_22_17") => [22, 17],
        Some("ratio_3_1") => [3, 1],
        Some(symbol @ ("ratio_sqrt2_1" | "ratio_phi_1")) => {
            let id = if symbol == "ratio_sqrt2_1" {
                "tool-crop-frame-root-two"
            } else {
                "tool-crop-frame-golden"
            };
            let id = if tall {
                format!("{id}-tall")
            } else {
                id.to_owned()
            };
            return words(&id, &[]);
        }
        _ => [long, short],
    };
    if long <= TERM {
        let [d, n] = if tall { [short, long] } else { [long, short] };
        words(
            "tool-crop-frame-aspect",
            &[("d", d as f32), ("n", n as f32)],
        )
    } else {
        let id = if tall {
            "tool-crop-frame-tall"
        } else {
            "tool-crop-frame-wide"
        };
        words(id, &[("ratio", two(f64::from(long) / f64::from(short)))])
    }
}

/// The mark's line of message `id` with its numbers `args`.
fn words(id: &str, args: &[(&str, f32)]) -> MarkWords {
    MarkWords {
        id: id.to_owned(),
        args: (args.iter())
            .map(|&(name, value)| (name.to_owned(), value))
            .collect(),
    }
}

/// `value` rounded to two places.
fn two(value: f64) -> f32 {
    ((value * 100.0).round() / 100.0) as f32
}

#[cfg(test)]
mod tests;
