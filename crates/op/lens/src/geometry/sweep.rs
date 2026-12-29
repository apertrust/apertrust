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

//! The Lensfun method's positions swept pixel by pixel, for a tile whose border does not
//! bound its interior's (`LensfunGeometry::tile_region`): the box of every
//! position each channel of a cell of [`CELL`] pixels samples, as the kernel clamps it to
//! the bounds, kept across plans, so that an export's tile search and its tiles' plans
//! sweep each cell once. A position the kernel's f32 arithmetic may put anywhere, far past
//! the bounds or not finite on one axis alone, makes its cell [`Cell::Anywhere`], and a
//! tile over it reads the whole of the bounds.

use std::sync::{Arc, Mutex, PoisonError};

use apertrust_lensfun::Modifier;
use apertrust_plugin::Extent;

/// The side of a cell, in pixels of the stage at the pipe's scale.
pub const CELL: u32 = 32;

/// How far past the bounds, in pixels, a position may lie and still be clamped to the
/// same edge in the kernel's f32 arithmetic as in lensfun's: past it a map is near a pole,
/// where the two may land on opposite sides.
const FAR: f32 = 1e6;

/// How many sweeps are kept: an export's, a detail's and the fitted view's, with room.
const KEPT: usize = 4;

/// What a cell's pixels sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cell {
    /// Not swept yet.
    Unswept,
    /// Nothing: every channel black under darktable's NaN checks.
    Nothing,
    /// The box of the positions, least x, greatest x, least y, greatest y, in the stage at
    /// the pipe's scale, each clamped to the bounds as the kernel clamps it.
    Box([f32; 4]),
    /// Positions the kernel may put anywhere in the bounds.
    Anywhere,
}

impl Cell {
    /// This cell's reads with `other`'s.
    fn with(self, other: Cell) -> Cell {
        match (self, other) {
            (Cell::Anywhere, _) | (_, Cell::Anywhere) => Cell::Anywhere,
            (Cell::Unswept | Cell::Nothing, cell) | (cell, Cell::Unswept | Cell::Nothing) => cell,
            (Cell::Box(a), Cell::Box(b)) => Cell::Box([
                a[0].min(b[0]),
                a[1].max(b[1]),
                a[2].min(b[2]),
                a[3].max(b[3]),
            ]),
        }
    }
}

/// What a sweep's cells depend on: the modifier at the pipe's size, darktable's NaN
/// checks, the bounds the positions are clamped to and the stage's size at the pipe's
/// scale.
#[derive(Debug, Clone, PartialEq)]
struct Key {
    modifier: Modifier,
    checks: bool,
    bounds: [u32; 4],
    scaled: [u32; 2],
}

/// The cells of one key, row by row, as far as they are swept.
pub struct Sweep {
    key: Key,
    cells: Mutex<Vec<Cell>>,
}

/// Sweeps kept, the latest used last.
pub struct Sweeps(Mutex<Vec<Arc<Sweep>>>);

/// The sweeps every tile region reads.
static SWEEPS: Sweeps = Sweeps::new();

/// What the pixels of `output` sample through `modifier`, its positions clamped to
/// `bounds` in `input`'s stage, a channel not finite on both axes black where `checks`
/// (darktable's NaN checks) and at the bounds' last pixel where not, as the kernel's
/// `lensfun_position` and `blacked` give: the cells over `output`, each swept once
/// across plans ([`Sweeps::reads`]).
pub fn reads(
    modifier: &Modifier,
    checks: bool,
    input: &Extent,
    output: [u32; 4],
    bounds: [u32; 4],
) -> Cell {
    SWEEPS.reads(modifier, checks, input, output, bounds)
}

impl Sweeps {
    /// None kept.
    pub const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    /// [`reads`], from the sweeps kept here: the cells over `output`, each swept a pixel
    /// past its edges too, where the kernel's position may lie between its pixels' and a
    /// neighbour's, as by one of lensfun's jumps. That margin is a precaution no test
    /// measures: no case found needs it.
    pub fn reads(
        &self,
        modifier: &Modifier,
        checks: bool,
        input: &Extent,
        output: [u32; 4],
        bounds: [u32; 4],
    ) -> Cell {
        let key = Key {
            modifier: modifier.clone(),
            checks,
            bounds,
            scaled: input.scaled,
        };
        let sweep = self.sweep_of(key);
        let [columns, _] = grid(input.scaled);
        let [x, y, width, height] = output;
        let (first, last) = (
            [x / CELL, y / CELL],
            [(x + width - 1) / CELL, (y + height - 1) / CELL],
        );
        let wanted: Vec<usize> = (first[1]..=last[1])
            .flat_map(|row| {
                (first[0]..=last[0]).map(move |column| (row * columns + column) as usize)
            })
            .collect();
        let mut cells = sweep.cells.lock().unwrap_or_else(PoisonError::into_inner);
        let unswept: Vec<usize> = (wanted.iter().copied())
            .filter(|&index| cells[index] == Cell::Unswept)
            .collect();
        for (index, cell) in swept(&sweep.key, columns, &unswept) {
            cells[index] = cell;
        }
        wanted
            .iter()
            .fold(Cell::Nothing, |reads, &index| reads.with(cells[index]))
    }

    /// The sweep of `key`, kept or new, now the latest used, the oldest of more than
    /// [`KEPT`] dropped.
    fn sweep_of(&self, key: Key) -> Arc<Sweep> {
        let mut sweeps = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let sweep = match sweeps.iter().position(|sweep| sweep.key == key) {
            Some(index) => sweeps.remove(index),
            None => {
                let [columns, rows] = grid(key.scaled);
                Arc::new(Sweep {
                    key,
                    cells: Mutex::new(vec![Cell::Unswept; (columns * rows) as usize]),
                })
            }
        };
        if sweeps.len() == KEPT {
            sweeps.remove(0);
        }
        sweeps.push(Arc::clone(&sweep));
        sweep
    }
}

/// The cells across and down a stage of `scaled` pixels.
fn grid(scaled: [u32; 2]) -> [u32; 2] {
    scaled.map(|side| side.div_ceil(CELL))
}

/// The cells at `indices` of a grid `columns` wide, swept on as many threads as the
/// machine runs at once.
fn swept(key: &Key, columns: u32, indices: &[usize]) -> Vec<(usize, Cell)> {
    if indices.is_empty() {
        return Vec::new();
    }
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let chunk = indices.len().div_ceil(threads);
    std::thread::scope(|scope| {
        let handles: Vec<_> = indices
            .chunks(chunk)
            .map(|chunk| {
                scope.spawn(move || {
                    (chunk.iter())
                        .map(|&index| (index, cell(key, columns, index)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("a sweep's thread"))
            .collect()
    })
}

/// What the pixels of cell `index` of a grid `columns` wide sample, a pixel past its
/// edges within the stage.
fn cell(key: &Key, columns: u32, index: usize) -> Cell {
    let [bx, by, bw, bh] = key.bounds.map(|side| side as f32);
    let [last_x, last_y] = [bx + bw - 1.0, by + bh - 1.0];
    let [scaled_w, scaled_h] = key.scaled;
    let [column, row] = [index as u32 % columns, index as u32 / columns];
    let xs = (column * CELL).saturating_sub(1)..((column + 1) * CELL + 1).min(scaled_w);
    let ys = (row * CELL).saturating_sub(1)..((row + 1) * CELL + 1).min(scaled_h);
    let far = |v: f32, low: f32, high: f32| v < low - FAR || v > high + FAR;
    let mut reads = Cell::Nothing;
    for y in ys {
        for x in xs.clone() {
            let positions = key
                .modifier
                .apply_subpixel_geometry_distortion(x as f32, y as f32)
                .unwrap_or([[x as f32, y as f32]; 3]);
            for [px, py] in positions {
                let at = match (px.is_finite(), py.is_finite()) {
                    (true, true) if far(px, bx, last_x) || far(py, by, last_y) => {
                        return Cell::Anywhere;
                    }
                    (true, true) => [px.clamp(bx, last_x), py.clamp(by, last_y)],
                    (false, false) if key.checks => continue,
                    // A NaN or an infinity takes the last column and row where the checks
                    // are off, as `fminf` gives.
                    _ if !key.checks => [last_x, last_y],
                    // One axis alone not finite: the kernel's may be finite, at either edge.
                    _ => return Cell::Anywhere,
                };
                reads = reads.with(Cell::Box([at[0], at[0], at[1], at[1]]));
            }
        }
    }
    reads
}

#[cfg(test)]
mod tests;
