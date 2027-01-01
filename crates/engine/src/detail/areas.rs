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

//! A zoomed round area by area (decision 99; `docs/engine.md`, The zoomed view, A round
//! area by area): for an operation that declares a whole-image reach
//! (`Operation::whole_image_reach`), the detail's round runs over [`Areas`], a fixed grid
//! of square tiles of its stage, or of its window, from its corner. The part its region
//! reads runs first, for the exact frame ([`Areas::meeting`]); the rest at the engine
//! thread's idle turns, nearest the view's centre first ([`Areas::nearest`]). Which areas
//! are done for the result's key is its [`Coverage`], a bit an area, kept beside the key
//! and never in it.

use apertrust_plugin::round_window;

use crate::export;

/// The longest side of an area, at the pipe's scale: the grain the order and the giving
/// way have.
pub(crate) const EDGE: u32 = 1024;

/// The areas of a round's stage, or of its window before a geometry that keeps part of it
/// (decision 16): squares of [`Areas::edge`] cut row by row from the covered part's corner
/// as an export's first round cuts its tiles (`export::window_tiles`), the last of a row or
/// column narrower, or sharing its length with the one before where it would be narrower
/// still.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Areas {
    /// The part of the stage the round covers: its window, or the whole stage.
    covered: [u32; 4],
    /// An area's longest side.
    edge: u32,
    /// Each area, x, y, width and height in the stage, row by row.
    areas: Vec<[u32; 4]>,
}

impl Areas {
    /// The areas of `stage`, or of `window` of it where there is one, at most `edge` a side.
    pub(crate) fn of(stage: [u32; 2], window: Option<[u32; 4]>, edge: u32) -> Self {
        let covered = window.unwrap_or([0, 0, stage[0], stage[1]]);
        let (_, areas) = export::window_tiles(stage, window, [edge, edge]);
        Self {
            covered,
            edge,
            areas,
        }
    }

    /// The part of the stage they cover: the window, or the whole stage.
    pub(crate) fn covered(&self) -> [u32; 4] {
        self.covered
    }

    /// How many there are.
    pub(crate) fn len(&self) -> usize {
        self.areas.len()
    }

    /// The area `index`.
    pub(crate) fn area(&self, index: usize) -> [u32; 4] {
        self.areas[index]
    }

    /// What the round over the area `index` reads, and lays its working scratch out as:
    /// the area grown by `reach` on every side and `overlap` to the right and below, as
    /// large for every area, moved inside the covered part ([`round_window`]).
    pub(crate) fn window(&self, index: usize, reach: u32, overlap: u32) -> [u32; 4] {
        round_window(self.areas[index], self.edge, reach, overlap, self.covered)
    }

    /// The areas that meet any of `regions`, regions of the stage, in row order.
    pub(crate) fn meeting(&self, regions: &[[u32; 4]]) -> Vec<usize> {
        (0..self.areas.len())
            .filter(|&index| (regions.iter()).any(|&region| meet(self.areas[index], region)))
            .collect()
    }

    /// The areas `coverage` has not done, nearest `point`, a point of the stage, first: by
    /// the distance from it to each area's centre, ties in row order.
    pub(crate) fn nearest(&self, point: [f64; 2], coverage: &Coverage) -> Vec<usize> {
        let distance = |index: usize| {
            let [x, y] = centre(self.areas[index]);
            let (dx, dy) = (x - point[0], y - point[1]);
            dx * dx + dy * dy
        };
        let mut rest: Vec<usize> = (0..self.areas.len())
            .filter(|&index| !coverage.done(index))
            .collect();
        // A stable sort: equal distances keep row order.
        rest.sort_by(|&a, &b| distance(a).total_cmp(&distance(b)));
        rest
    }
}

/// Whether two regions, x, y, width and height, share a pixel.
fn meet(a: [u32; 4], b: [u32; 4]) -> bool {
    let overlaps = |start: u32, length: u32, other: u32, other_length: u32| {
        start < other.saturating_add(other_length) && other < start.saturating_add(length)
    };
    overlaps(a[0], a[2], b[0], b[2]) && overlaps(a[1], a[3], b[1], b[3])
}

/// The centre of `region`, x, y, width and height.
pub(crate) fn centre([x, y, width, height]: [u32; 4]) -> [f64; 2] {
    [
        f64::from(x) + f64::from(width) / 2.0,
        f64::from(y) + f64::from(height) / 2.0,
    ]
}

/// Which areas of a round are done for the result's key, a bit an area: kept beside the
/// key, never in it, so a change that makes a new key starts a coverage of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Coverage {
    /// The key of the result the areas done hold.
    key: u64,
    /// How many areas the round has.
    count: usize,
    /// A bit an area, row order, 64 to a word.
    done: Vec<u64>,
}

impl Coverage {
    /// None of `count` areas done for the result keyed `key`.
    pub(crate) fn new(key: u64, count: usize) -> Self {
        Self {
            key,
            count,
            done: vec![0; count.div_ceil(64)],
        }
    }

    /// The key of the result its areas hold.
    pub(crate) fn key(&self) -> u64 {
        self.key
    }

    /// Whether the area `index` is done.
    pub(crate) fn done(&self, index: usize) -> bool {
        self.done[index / 64] & (1 << (index % 64)) != 0
    }

    /// That the area `index` is done.
    pub(crate) fn mark(&mut self, index: usize) {
        self.done[index / 64] |= 1 << (index % 64);
    }

    /// Whether no area is done: its buffers hold nothing of its key, as a plan during a
    /// drag leaves a coverage it made and ran no round for.
    pub(crate) fn untouched(&self) -> bool {
        self.done.iter().all(|&word| word == 0)
    }

    /// Whether every area is done: the result covers the whole stage, as a whole round's.
    pub(crate) fn complete(&self) -> bool {
        (0..self.count).all(|index| self.done(index))
    }

    /// Of `areas`, those not done, in their order.
    pub(crate) fn missing(&self, areas: &[usize]) -> Vec<usize> {
        (areas.iter().copied())
            .filter(|&index| !self.done(index))
            .collect()
    }
}

#[cfg(test)]
mod tests;
