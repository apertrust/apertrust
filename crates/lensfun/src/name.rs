// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2007 by Andrew Zabolotny (ported from libs/lensfun/lens.cpp)
// Copyright (C) 2026  Apertrust developers
//
// This library is free software: you can redistribute it and/or modify
// it under the terms of the GNU Lesser General Public License as
// published by the Free Software Foundation, version 3 of the License.
//
// This library is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Lesser General Public License for more details.
//
// You should have received a copy of the GNU Lesser General Public License
// along with this library.  If not, see <http://www.gnu.org/licenses/>.

//! The numbers a lens's name gives, `GuessParameters`' three POSIX patterns
//! (`lens_name_regex`, `_lf_parse_lens_name`, `_lf_parse_float`), restated as a small
//! matcher of their own.
//!
//! lensfun compiles them with `REG_EXTENDED | REG_ICASE` and takes the first that matches,
//! leftmost and then longest as POSIX matches. Within each, every group but one is forced:
//! a run of digits and points must end where the pattern's next part starts, so it is the
//! whole run. The one choice is the first pattern's aperture prefix, `f/`, `f`, `1/`, `1:` or
//! none, where the longest match wins. So each pattern is tried at every start in turn, and
//! the first start that matches gives the numbers. `[[:space:]]` is C's white space, and
//! names are matched byte by byte, as in the C locale.
//!
//! 1. `([[:space:]]+|^)([0-9]+[0-9.]*)(-[0-9]+[0-9.]*)?(mm)?[[:space:]]+(f/|f|1/|1:)?([0-9.]+)(-[0-9.]+)?`,
//!    "18-55mm f/3.5-5.6": the focal range from groups 2 and 3, the aperture from 6;
//! 2. `[[:space:]]+1:([0-9.]+)(-[0-9.]+)?[[:space:]]+([0-9.]+)(-[0-9.]+)?(mm)?`,
//!    "1:3.5-5.6 18-55mm": the focal range from groups 3 and 4, the aperture from 1;
//! 3. `([0-9.]+)(-[0-9.]+)?[[:space:]]*/[[:space:]]*([0-9.]+)(-[0-9.]+)?`, "3.5-5.6/18-55":
//!    the same groups.

use std::ops::Range;

use crate::atof::{atof, is_c_space};

/// What a lens's name gives: each where its group matched.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct NameNumbers {
    pub(crate) min_focal: Option<f32>,
    pub(crate) max_focal: Option<f32>,
    pub(crate) min_aperture: Option<f32>,
}

/// `_lf_parse_lens_name(model, …)`: the numbers of the first of lensfun's three patterns
/// that matches `model`, or `None` where none does.
pub(crate) fn parse_lens_name(model: &str) -> Option<NameNumbers> {
    let bytes = model.as_bytes();
    let matched = (0..=bytes.len())
        .find_map(|start| focal_then_aperture(bytes, start))
        .or_else(|| (0..=bytes.len()).find_map(|start| ratio_then_focal(bytes, start)))
        .or_else(|| (0..=bytes.len()).find_map(|start| aperture_over_focal(bytes, start)))?;
    let number = |range: Option<Range<usize>>| range.map(|range| parse_float(&model[range]));
    Some(NameNumbers {
        min_focal: number(matched.min_focal),
        max_focal: number(matched.max_focal),
        min_aperture: number(matched.min_aperture),
    })
}

/// The groups a pattern matched, as byte ranges of the name.
struct Groups {
    min_focal: Option<Range<usize>>,
    max_focal: Option<Range<usize>>,
    min_aperture: Option<Range<usize>>,
}

/// `_lf_parse_float`: the group's text, a leading `-` skipped (the separator, not a minus
/// sign), read by `atof`.
fn parse_float(text: &str) -> f32 {
    atof(text.strip_prefix('-').unwrap_or(text)) as f32
}

fn is_number(byte: u8) -> bool {
    byte.is_ascii_digit() || byte == b'.'
}

/// The end of the run of bytes from `at` that `class` holds.
fn run(bytes: &[u8], at: usize, class: impl Fn(u8) -> bool) -> usize {
    at + bytes[at..].iter().take_while(|&&byte| class(byte)).count()
}

/// Whether the byte at `at` is in `class`.
fn is_at(bytes: &[u8], at: usize, class: impl Fn(u8) -> bool) -> bool {
    bytes.get(at).is_some_and(|&byte| class(byte))
}

/// `[0-9.]+(-[0-9.]+)?` at `at`, as POSIX's longest match takes it: the run, and the range
/// after its `-` where one follows. Returns the run, that range, and where they end.
fn range_after(bytes: &[u8], at: usize) -> Option<(Range<usize>, Option<Range<usize>>, usize)> {
    if !is_at(bytes, at, is_number) {
        return None;
    }
    let first = run(bytes, at, is_number);
    if bytes.get(first) == Some(&b'-') && is_at(bytes, first + 1, is_number) {
        let second = run(bytes, first + 1, is_number);
        return Some((at..first, Some(first..second), second));
    }
    Some((at..first, None, first))
}

/// The first pattern, "18-55mm f/3.5-5.6", from `start`.
fn focal_then_aperture(bytes: &[u8], start: usize) -> Option<Groups> {
    // ([[:space:]]+|^)
    let mut at = if is_at(bytes, start, is_c_space) {
        run(bytes, start, is_c_space)
    } else if start == 0 {
        start
    } else {
        return None;
    };
    // ([0-9]+[0-9.]*): the whole run, since a -, an m or white space must follow it.
    if !is_at(bytes, at, |byte| byte.is_ascii_digit()) {
        return None;
    }
    let min_focal = at..run(bytes, at, is_number);
    at = min_focal.end;
    // (-[0-9]+[0-9.]*)?: taken where a - follows, since nothing else may.
    let mut max_focal = None;
    if bytes.get(at) == Some(&b'-') {
        if !is_at(bytes, at + 1, |byte| byte.is_ascii_digit()) {
            return None;
        }
        let end = run(bytes, at + 1, is_number);
        max_focal = Some(at..end);
        at = end;
    }
    // (mm)?: taken where it follows, since white space must come next.
    if bytes.len() >= at + 2 && bytes[at..at + 2].eq_ignore_ascii_case(b"mm") {
        at += 2;
    }
    // [[:space:]]+
    if !is_at(bytes, at, is_c_space) {
        return None;
    }
    at = run(bytes, at, is_c_space);
    // (f/|f|1/|1:)?([0-9.]+)(-[0-9.]+)?: the prefix whose match is longest.
    let mut best: Option<(Range<usize>, usize)> = None;
    for prefix in ["f/", "f", "1/", "1:", ""] {
        let after = at + prefix.len();
        if bytes.len() < after || !bytes[at..after].eq_ignore_ascii_case(prefix.as_bytes()) {
            continue;
        }
        if let Some((aperture, _, end)) = range_after(bytes, after)
            && best.as_ref().is_none_or(|(_, best_end)| end > *best_end)
        {
            best = Some((aperture, end));
        }
    }
    let (min_aperture, _) = best?;
    Some(Groups {
        min_focal: Some(min_focal),
        max_focal,
        min_aperture: Some(min_aperture),
    })
}

/// The second pattern, "1:3.5-5.6 18-55mm", from `start`.
fn ratio_then_focal(bytes: &[u8], start: usize) -> Option<Groups> {
    // [[:space:]]+1:
    if !is_at(bytes, start, is_c_space) {
        return None;
    }
    let at = run(bytes, start, is_c_space);
    if !bytes[at..].starts_with(b"1:") {
        return None;
    }
    // ([0-9.]+)(-[0-9.]+)?, the whole runs, since white space must follow.
    let (min_aperture, _, at) = range_after(bytes, at + 2)?;
    if bytes.get(at) == Some(&b'-') {
        return None;
    }
    // [[:space:]]+([0-9.]+)(-[0-9.]+)?(mm)?
    if !is_at(bytes, at, is_c_space) {
        return None;
    }
    let (min_focal, max_focal, _) = range_after(bytes, run(bytes, at, is_c_space))?;
    Some(Groups {
        min_focal: Some(min_focal),
        max_focal,
        min_aperture: Some(min_aperture),
    })
}

/// The third pattern, "3.5-5.6/18-55", from `start`.
fn aperture_over_focal(bytes: &[u8], start: usize) -> Option<Groups> {
    // ([0-9.]+)(-[0-9.]+)?, the whole runs, since white space or a / must follow.
    let (min_aperture, _, at) = range_after(bytes, start)?;
    if bytes.get(at) == Some(&b'-') {
        return None;
    }
    // [[:space:]]*/[[:space:]]*
    let at = run(bytes, at, is_c_space);
    if bytes.get(at) != Some(&b'/') {
        return None;
    }
    let at = run(bytes, at + 1, is_c_space);
    // ([0-9.]+)(-[0-9.]+)?
    let (min_focal, max_focal, _) = range_after(bytes, at)?;
    Some(Groups {
        min_focal: Some(min_focal),
        max_focal,
        min_aperture: Some(min_aperture),
    })
}

#[cfg(test)]
mod tests;
