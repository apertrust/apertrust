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

//! Crop's frame as darktable's GUI keeps it (`src/iop/crop.c` at the reference release):
//! the aspect its two terms give (`_aspect_ratio_get`), the frame held at that aspect as
//! one of its edges moves (`_aspect_apply`), the margins it commits, aligned to an exact
//! aspect and clamped (`_commit_box`), and a ratio typed in the Aspect row
//! (`_event_aspect_presets_changed` with `_float_to_fract`). Pure functions, which the
//! tool's follow writes, its flip and its Size use, and the Crop cursor on the photo
//! (#816) will.
//!
//! A frame is darktable's clip box, `[x, y, width, height]`, each a fraction of crop's
//! input, in f32 as darktable's `clip_x` and the rest are; margins are the operation's
//! `[cx, cy, cw, ch]`, left, top, right and bottom edges, fractions too. `_aspect_apply`
//! computes in f64, as darktable's locals are `double`; the rest in f32. darktable's
//! input is the size its full pipe processes, the stage crop reads here
//! ([`apertrust_plugin::ImageContext::stage`]): no operation after crop distorts the
//! frame yet.

use apertrust_color::crop::{MIN_CROP_SIZE, reduce_aligners};

use crate::Typed;

/// Which edges of the frame a change moved, darktable's `_grab_region_t`: an edge, a
/// corner of two, or both edges of an axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grab(u8);

impl Grab {
    pub const LEFT: Grab = Grab(1);
    pub const TOP: Grab = Grab(2);
    pub const RIGHT: Grab = Grab(4);
    pub const BOTTOM: Grab = Grab(8);
    pub const TOP_LEFT: Grab = Grab(3);
    pub const TOP_RIGHT: Grab = Grab(6);
    pub const BOTTOM_RIGHT: Grab = Grab(12);
    pub const BOTTOM_LEFT: Grab = Grab(9);
    /// The left or the right edge: darktable's `GRAB_HORIZONTAL`.
    pub const HORIZONTAL: Grab = Grab(5);
    /// The top or the bottom edge: darktable's `GRAB_VERTICAL`.
    pub const VERTICAL: Grab = Grab(10);

    /// Whether it holds any of `other`'s edges, darktable's `grab & other`.
    const fn holds(self, other: Grab) -> bool {
        self.0 & other.0 != 0
    }
}

/// The terms darktable's `-1:-1` holds, "not set yet": its GUI writes the last aspect
/// chosen in their place, and the operation renders them as freehand.
pub const UNSET: [i32; 2] = [-1, -1];

/// The aspect `ratio`, `ratio_d` and `ratio_n`, gives the frame, width over height where
/// the terms are as darktable lists them, darktable's `_aspect_ratio_get`: −1 for
/// freehand, and a negative ratio for `-1:-1`, so neither holds the frame; for the
/// original image, `±1:0`, the `original` photo's own, the developed image before any
/// geometry as darktable's `p_width` and `p_height` are, the long side over the short
/// where `ratio_d` is positive and the short over the long where it is negative, 0 for an
/// empty photo; for any other pair, the larger term over the smaller, inverted where
/// `ratio_d` is negative, the frame's way up flipped, but for an odd `n:0`, which takes
/// crop's input, `stage`, as darktable's `buf_in`.
pub fn aspect([ratio_d, ratio_n]: [i32; 2], original: [u32; 2], stage: [u32; 2]) -> f32 {
    if ratio_d.abs() == 1 && ratio_n == 0 {
        let [wd, ht] = original.map(|side| side as f32);
        if !(wd > 0.0 && ht > 0.0) {
            return 0.0;
        }
        let regular = (ratio_d > 0 && wd >= ht) || (ratio_d < 0 && wd < ht);
        return if regular { wd / ht } else { ht / wd };
    }
    let [wd, ht] = stage.map(|side| side as f32);
    if ratio_d == 0 && ratio_n == 0 {
        return -1.0;
    }
    let (d, n) = if ratio_n == 0 {
        (wd.copysign(ratio_d as f32), ht)
    } else {
        (ratio_d as f32, ratio_n as f32)
    };
    // darktable's 3:2 and 2:3 are the same aspect.
    let dn = d.abs().max(n.abs()).copysign(d);
    let nn = d.abs().min(n.abs()).copysign(n);
    if dn < 0.0 { -nn / dn } else { dn / nn }
}

/// The frame `frame` held at `aspect` after `grab` moved, on an input `stage` wide and
/// high, darktable's `_aspect_apply`: the aspect turned for a portrait input, so the
/// frame's long side lies along the input's; nothing where it is not positive, freehand;
/// else the sides moved as the grab says, two adjacent ones for a corner, the height about
/// the frame's centre for the left or the right edge, the width for the top or the bottom,
/// then the frame held inside the input, shrunk at the aspect where it would cross an edge.
pub fn aspect_apply(frame: [f32; 4], grab: Grab, aspect: f32, stage: [u32; 2]) -> [f32; 4] {
    let [iwd, iht] = stage.map(f64::from);
    let mut aspect = f64::from(aspect);
    // The long side of the frame along the long side of the input.
    if iwd < iht && aspect != 0.0 {
        aspect = 1.0 / aspect;
    }
    if aspect <= 0.0 {
        return frame;
    }
    // darktable's largest frame, `clip_max_x` and the rest: the whole input while no
    // operation after crop distorts it.
    let (max_x, max_y, max_w, max_h) = (0.0, 0.0, 1.0, 1.0);
    let [x, y, w, h] = frame.map(f64::from);
    let mut clip_x = (iwd * x / iwd).max(0.0);
    let mut clip_y = (iht * y / iht).max(0.0);
    let mut clip_w = (iwd * w / iwd).min(1.0);
    let mut clip_h = (iht * h / iht).min(1.0);
    // The sides one moved side alone would want, each at the aspect with the other.
    let target_h = iwd * w / (iht * aspect);
    let target_w = iht * h * aspect / iwd;
    if grab == Grab::TOP_LEFT {
        clip_x = clip_x + clip_w - (target_w + clip_w) * 0.5;
        clip_y = clip_y + clip_h - (target_h + clip_h) * 0.5;
        clip_w = (target_w + clip_w) * 0.5;
        clip_h = (target_h + clip_h) * 0.5;
    } else if grab == Grab::TOP_RIGHT {
        clip_y = clip_y + clip_h - (target_h + clip_h) * 0.5;
        clip_w = (target_w + clip_w) * 0.5;
        clip_h = (target_h + clip_h) * 0.5;
    } else if grab == Grab::BOTTOM_RIGHT {
        clip_w = (target_w + clip_w) * 0.5;
        clip_h = (target_h + clip_h) * 0.5;
    } else if grab == Grab::BOTTOM_LEFT {
        clip_h = (target_h + clip_h) * 0.5;
        clip_x = clip_x + clip_w - (target_w + clip_w) * 0.5;
        clip_w = (target_w + clip_w) * 0.5;
    } else if grab.holds(Grab::HORIZONTAL) {
        let off = target_h - clip_h;
        clip_h += off;
        clip_y -= 0.5 * off;
    } else if grab.holds(Grab::VERTICAL) {
        let off = target_w - clip_w;
        clip_w += off;
        clip_x -= 0.5 * off;
    }
    // Held inside the largest frame, shrunk at the aspect.
    if clip_x < max_x {
        let prev_clip_h = clip_h;
        clip_h *= (clip_w + clip_x - max_x) / clip_w;
        clip_w = clip_w + clip_x - max_x;
        clip_x = max_x;
        if grab.holds(Grab::TOP) {
            clip_y += prev_clip_h - clip_h;
        }
    }
    if clip_y < max_y {
        let prev_clip_w = clip_w;
        clip_w *= (clip_h + clip_y - max_y) / clip_h;
        clip_h = clip_h + clip_y - max_y;
        clip_y = max_y;
        if grab.holds(Grab::LEFT) {
            clip_x += prev_clip_w - clip_w;
        }
    }
    if clip_x + clip_w > max_x + max_w {
        let prev_clip_h = clip_h;
        clip_h *= (max_x + max_w - clip_x) / clip_w;
        clip_w = max_x + max_w - clip_x;
        if grab.holds(Grab::TOP) {
            clip_y += prev_clip_h - clip_h;
        }
    }
    if clip_y + clip_h > max_y + max_h {
        let prev_clip_w = clip_w;
        clip_w *= (max_y + max_h - clip_y) / clip_h;
        clip_h = max_y + max_h - clip_y;
        if grab.holds(Grab::LEFT) {
            clip_x += prev_clip_w - clip_w;
        }
    }
    [
        clip_x.clamp(0.0, 1.0) as f32,
        clip_y.clamp(0.0, 1.0) as f32,
        clip_w.clamp(0.0, 1.0 - clip_x) as f32,
        clip_h.clamp(0.0, 1.0 - clip_y) as f32,
    ]
}

/// The margins `frame` commits at the aspect `ratio`, `ratio_d` and `ratio_n`, on an input
/// `stage` wide and high, darktable's `_commit_box`: at an aspect, neither term 0, the
/// frame's other side set from its larger at the aspect, then, where the aspect is exact
/// (`reduce_aligners`), each side trimmed to a multiple of its reduced term, half the trim
/// moved off each edge; then each edge clamped as `commit_params` clamps it, left and top
/// to 0…0.99, right and bottom to 0.01…1. `-1:-1` is no aspect here, as the operation
/// renders it: darktable's GUI never commits it.
pub fn commit_box(frame: [f32; 4], [ratio_d, ratio_n]: [i32; 2], stage: [u32; 2]) -> [f32; 4] {
    let [wd, ht] = stage.map(|side| side as f32);
    let [x, y, w, h] = frame;
    let mut points = [x * wd, y * ht, (x + w) * wd, (y + h) * ht];
    if ratio_d != 0 && ratio_n != 0 && [ratio_d, ratio_n] != UNSET {
        let landscape = stage[0] >= stage[1];
        let flipped = ratio_d < 0;
        let rd = ratio_d.abs().max(1) as f32;
        let rn = ratio_n.max(1) as f32;
        let aspect = if flipped { rn / rd } else { rd / rn };
        let mut width = points[2] - points[0];
        let mut height = points[3] - points[1];
        if width > height {
            height = if landscape {
                width / aspect
            } else {
                width * aspect
            };
        } else {
            width = if landscape {
                height * aspect
            } else {
                height / aspect
            };
        }
        let (align_w, align_h) = match flipped == landscape {
            true => (ratio_n, ratio_d),
            false => (ratio_d, ratio_n),
        };
        let ([align_w, align_h], exact) = reduce_aligners(align_w, align_h);
        let (dw, dh) = match exact {
            true => ((width as i32) % align_w, (height as i32) % align_h),
            false => (0, 0),
        };
        points[0] += dw as f32 / 2.0;
        points[1] += dh as f32 / 2.0;
        points[2] = points[0] + width - dw as f32;
        points[3] = points[1] + height - dh as f32;
    }
    [
        (points[0] / wd).clamp(0.0, 1.0 - MIN_CROP_SIZE),
        (points[1] / ht).clamp(0.0, 1.0 - MIN_CROP_SIZE),
        (points[2] / wd).clamp(MIN_CROP_SIZE, 1.0),
        (points[3] / ht).clamp(MIN_CROP_SIZE, 1.0),
    ]
}

/// The frame `margins`, left, top, right and bottom, hold: darktable's `gui_update`,
/// `clip_x = cx`, `clip_w = cw - cx` and the same down.
pub fn frame_of([cx, cy, cw, ch]: [f32; 4]) -> [f32; 4] {
    [cx, cy, cw - cx, ch - cy]
}

/// The most a term may hold: every aspect darktable lists, and every control's value
/// held exactly in an f32.
pub const MAX_TERM: i64 = 1 << 24;

/// Why a typed ratio is refused: an `x:y` or `x/y` with a zero, negative or missing term,
/// or a term beyond 2²⁴, darktable's "it should be "number:number"".
pub const PAIR: Typed = Typed("pair");

/// Why a typed ratio is refused: a decimal darktable cannot read, "it should be a positive
/// number".
pub const POSITIVE: Typed = Typed("positive");

/// The terms `text`, typed in the Aspect row, gives, `ratio_d` then `ratio_n`, darktable's
/// `_event_aspect_presets_changed` for text no option is: `x:y` or `x/y`, each term read
/// as C's `atoi` reads it, the larger first; else a decimal, `1.4` or `1,4`, through
/// `_float_to_fract`; then reduced by their greatest common divisor, darktable's binary
/// GCD, so `1.4` gives 7:5, written as darktable saves them.
/// A zero term is refused, as darktable refuses it, and so are a negative one, which
/// darktable takes, and a term beyond 2²⁴, before or after the reduction; the text is
/// read trimmed.
pub fn typed_ratio(text: &str) -> Result<[i32; 2], Typed> {
    let text = text.trim();
    let (d, n) = match text.find([':', '/']) {
        // darktable's `c < end - 1`: a separator with something after it.
        Some(at) if at + 1 < text.len() => {
            let terms = atoi(text).zip(atoi(&text[at + 1..]));
            let (dd, nn) = terms.ok_or(PAIR)?;
            // darktable takes a negative term, which leaves a ratio its aspect and its
            // alignment read differently; Apertrust refuses it with the zero's message.
            if dd <= 0 || nn <= 0 {
                return Err(PAIR);
            }
            (dd.max(nn), dd.min(nn))
        }
        _ => {
            let (nn, dd) = float_to_fract(text)?;
            if dd == 0 || nn == 0 {
                return Err(POSITIVE);
            }
            (dd.max(nn), dd.min(nn))
        }
    };
    let divisor = binary_gcd(n, d);
    let (d, n) = (d / divisor, n / divisor);
    if d > MAX_TERM {
        return Err(PAIR);
    }
    Ok([d as i32, n as i32])
}

/// The most digits a term is read with: past it, a term is beyond [`MAX_TERM`] even
/// after any reduction a person would type, and refused.
const MAX_READ: i64 = 1 << 50;

/// C's `atoi`: spaces, a sign, then the digits up to the first that is not one, 0 where
/// there are none; `None` past [`MAX_READ`], where C's `int` would overflow.
fn atoi(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let (sign, digits) = match text.as_bytes().first() {
        Some(b'-') => (-1, &text[1..]),
        Some(b'+') => (1, &text[1..]),
        _ => (1, text),
    };
    let mut value: i64 = 0;
    for digit in digits.bytes().take_while(u8::is_ascii_digit) {
        value = value * 10 + i64::from(digit - b'0');
        if value > MAX_READ {
            return None;
        }
    }
    Some(sign * value)
}

/// darktable's `_float_to_fract`: the digits of `text` as a numerator and 10 to the
/// number of them after its first `.` or `,` as the denominator, both 0, refused as not a
/// positive number, where a character is neither a digit nor that one separator; a term
/// past [`MAX_READ`] refused as beyond ±2²⁴.
fn float_to_fract(text: &str) -> Result<(i64, i64), Typed> {
    let mut separated = false;
    let (mut n, mut d): (i64, i64) = (0, 1);
    for c in text.chars() {
        if separated {
            d *= 10;
        }
        if !separated && (c == ',' || c == '.') {
            separated = true;
        } else if let Some(digit) = c.to_digit(10) {
            n = n * 10 + i64::from(digit);
        } else {
            return Ok((0, 0));
        }
        if n > MAX_READ || d > MAX_READ {
            return Err(PAIR);
        }
    }
    Ok((n, d))
}

/// The greatest common divisor of `a` and `b`, both above 0, by darktable's binary GCD:
/// the common twos taken out, then the odd parts brought together.
fn binary_gcd(mut a: i64, mut b: i64) -> i64 {
    let mut twos = 0;
    while a % 2 == 0 && b % 2 == 0 {
        a /= 2;
        b /= 2;
        twos += 1;
    }
    while a != b {
        if a % 2 == 0 {
            a /= 2;
        } else if b % 2 == 0 {
            b /= 2;
        } else if a > b {
            a = (a - b) / 2;
        } else {
            b = (b - a) / 2;
        }
    }
    a << twos
}

#[cfg(test)]
mod tests;
