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

//! The readout `chroma_grid` (decision 156), Apertrust's own: the raw chromaticities of
//! temperature's input, rawprepare's mosaic before any coefficient, which White
//! balance's and Colour calibration's auto adjust read. Each cell of the mosaic, its
//! colours' means, is counted by `ln(G/R)` across and `ln(G/B)` down into [`GRID_BINS`] ×
//! [`GRID_BINS`] bins over [`GRID_RANGE`], weighted by `max(1, round(16 √G))`; a cell with
//! a mean at [`CLIPPED`] of white or above, one below [`NEAR_BLACK`], and one off the
//! grid are left out. At most [`MOST_CELLS`] cells are counted each way, every k-th, so
//! every computer counts the same cells. The kernel's entry point is `chroma_grid` in
//! `slang/temperature.slang`; [`reference()`] restates its count on the CPU.

use apertrust_plugin::{Binding, Format, Grid, ImageDesc, Pass, Pattern, ReadoutPass, Resource};

/// The readout's id, its kernel's entry point.
pub const CHROMA_GRID: &str = "chroma_grid";
/// The bins each way, as `GRID_BINS` in the kernel.
pub const GRID_BINS: usize = 128;
/// The lowest bin's lower edge and the highest's upper one on both axes, in `ln` of a
/// ratio, 1/32 a bin, as `GRID_LOW` and `GRID_STEPS` in the kernel.
pub const GRID_RANGE: [f32; 2] = [-1.0, 3.0];
const GRID_STEPS: f32 = 32.0;
/// Its counts buffer: the bins row by row, then the cells counted.
pub const WORDS: usize = GRID_BINS * GRID_BINS + 1;
/// A cell with any mean at this share of white or above is clipped, its ratios lost.
pub const CLIPPED: f32 = 0.95;
/// A cell with any mean below this share of white is near black, its ratios noise.
pub const NEAR_BLACK: f32 = 1.0 / 256.0;
/// The most cells counted on each axis.
pub const MOST_CELLS: u32 = 1024;

/// The largest colour pattern, X-Trans's 6 × 6, as `colours` in the kernel holds it.
const MAX_PATTERN: usize = 36;
/// The binding of the pass's own uniforms, `grid_params` in the kernel, apart from
/// `main`'s, so theirs stay as they are.
const UNIFORMS: u32 = 3;

/// How an input's pixels make the cells counted.
#[derive(Debug, Clone, PartialEq)]
pub struct Cells {
    /// The input's pixels across and down.
    size: [u32; 2],
    /// Its top-left pixel on the sensor.
    origin: [u32; 2],
    /// Values a pixel holds: 1 for a mosaic, 4 for a three-colour image's RGBA.
    channels: u32,
    /// A cell's pixels each way.
    cell: u32,
    /// The first whole cell's top-left pixel in the input.
    first: [u32; 2],
    /// Every `stride`-th cell each way is counted.
    stride: u32,
    /// The cells counted across and down.
    counted: [u32; 2],
    /// The colour pattern, its width, height and each position's filter colour; 1 × 1
    /// and unread for a three-colour image.
    pattern: Pattern<u32>,
}

impl Cells {
    /// The cells of `input`: on a mosaic with a red, green and blue `pattern`, a Bayer
    /// 2 × 2 or an X-Trans 6 × 6, cells of 2 × 2 or 3 × 3 photosites, a third of the
    /// X-Trans pattern each way, aligned to the pattern on the sensor; on an RGBA image
    /// with no pattern, a three-colour one, each pixel. `None` for another input.
    pub fn of(input: &ImageDesc, pattern: Option<&Pattern<u32>>) -> Option<Self> {
        let (cell, channels, pattern) = match (input.format, pattern) {
            (Format::Mosaic, Some(pattern)) => {
                let cell = match (pattern.width, pattern.height) {
                    (2, 2) => 2,
                    (6, 6) => 3,
                    _ => return None,
                };
                let size = (pattern.width * pattern.height) as usize;
                let colours = pattern.values.len() == size && pattern.values.iter().all(|&c| c < 3);
                if !colours {
                    return None;
                }
                (cell, 1, pattern.clone())
            }
            (Format::Rgba, None) => {
                let pattern = Pattern {
                    width: 1,
                    height: 1,
                    values: vec![0],
                };
                (1, 4, pattern)
            }
            _ => return None,
        };
        let size = [input.width, input.height];
        let origin = input.sensor_origin;
        let first = origin.map(|o| (cell - o % cell) % cell);
        let whole = [0, 1].map(|axis| size[axis].saturating_sub(first[axis]) / cell);
        let stride = whole[0].max(whole[1]).div_ceil(MOST_CELLS).max(1);
        Some(Self {
            size,
            origin,
            channels,
            cell,
            first,
            stride,
            counted: whole.map(|n| n.div_ceil(stride)),
            pattern,
        })
    }

    /// The cells counted across and down.
    pub fn counted(&self) -> [u32; 2] {
        self.counted
    }

    /// Every `stride`-th cell each way is counted.
    pub fn stride(&self) -> u32 {
        self.stride
    }

    /// The readout's pass: one invocation a cell counted, binding the input, its own
    /// uniforms and [`WORDS`] counts.
    pub fn pass(&self) -> ReadoutPass {
        let bindings = [
            (0, Resource::Input),
            (UNIFORMS, Resource::Uniforms),
            (10, Resource::Readout),
        ];
        ReadoutPass {
            id: CHROMA_GRID,
            pass: Pass {
                entry_point: CHROMA_GRID,
                bindings: (bindings.into_iter())
                    .map(|(binding, resource)| Binding::new(binding, resource))
                    .collect(),
                size: Some(self.counted),
                ..Pass::per_pixel(self.params(), Vec::new())
            },
            words: WORDS as u32,
        }
    }

    /// The kernel's `ChromaGridParams`: none of the coefficients, so White balance's
    /// values leave the readout's key.
    fn params(&self) -> Vec<u8> {
        let mut words = vec![
            self.pattern.width,
            self.pattern.height,
            self.origin[0],
            self.origin[1],
            self.size[0],
            self.channels,
            self.cell,
            self.stride,
            self.first[0],
            self.first[1],
            0,
            0,
        ];
        words.extend((0..MAX_PATTERN).map(|i| self.pattern.values.get(i).copied().unwrap_or(0)));
        words.into_iter().flat_map(u32::to_le_bytes).collect()
    }

    /// The values the counted cell `at`, across and down among those counted, reads of
    /// the input, the image's values row by row: each one's index and colour, red, green
    /// or blue, in the kernel's order.
    pub fn values(&self, at: [u32; 2]) -> impl Iterator<Item = (usize, usize)> + '_ {
        let [left, top] = [0, 1].map(|axis| self.first[axis] + at[axis] * self.stride * self.cell);
        let mosaic = self.channels == 1;
        (top..top + self.cell)
            .flat_map(move |y| (left..left + self.cell).map(move |x| (x, y)))
            .flat_map(move |(x, y)| {
                let i = ((y * self.size[0] + x) * self.channels) as usize;
                let colours = if mosaic { 0..1 } else { 0..3 };
                colours.map(move |c| match mosaic {
                    true => (i, self.colour(self.origin[0] + x, self.origin[1] + y)),
                    false => (i + c, c),
                })
            })
    }

    /// The means of the counted cell `at` of `input`, red, green and blue, as the kernel
    /// sums them ([`Self::values`]); `None` where it lacks one of the three.
    pub fn means(&self, input: &[f32], at: [u32; 2]) -> Option<[f32; 3]> {
        let mut sums = [0.0f32; 3];
        let mut taken = [0.0f32; 3];
        for (i, c) in self.values(at) {
            sums[c] += input[i];
            taken[c] += 1.0;
        }
        if taken.contains(&0.0) {
            return None;
        }
        Some([0, 1, 2].map(|c| sums[c] / taken[c]))
    }

    /// The filter colour of the photosite at (x, y) on the sensor.
    fn colour(&self, x: u32, y: u32) -> usize {
        let Pattern { width, height, .. } = self.pattern;
        self.pattern.values[((y % height) * width + x % width) as usize] as usize
    }
}

/// Where a cell of `means` is counted, as the kernel counts it: its bin, row by row, and
/// its weight; `None` for a cell left out, clipped, near black or off the grid.
pub fn bin(means: [f32; 3]) -> Option<(usize, u32)> {
    let [r, g, b] = means;
    if means.iter().any(|&m| m >= CLIPPED || m < NEAR_BLACK) {
        return None;
    }
    let at = |ratio: f32| (ratio.ln() - GRID_RANGE[0]) * GRID_STEPS;
    let [u, v] = [at(g / r), at(g / b)];
    let bins = GRID_BINS as f32;
    if !(u >= 0.0 && u < bins && v >= 0.0 && v < bins) {
        return None;
    }
    let index = |at: f32| (at as usize).min(GRID_BINS - 1);
    let weight = ((16.0 * g.sqrt() + 0.5).floor() as u32).max(1);
    Some((index(v) * GRID_BINS + index(u), weight))
}

/// The readout's counts restated on the CPU: every counted cell of `input`, the image's
/// values row by row, in its bin, as the kernel counts it, then the cells counted.
pub fn reference(cells: &Cells, input: &[f32]) -> Vec<u32> {
    let mut words = vec![0; WORDS];
    let [across, down] = cells.counted;
    for y in 0..down {
        for x in 0..across {
            let counted = cells.means(input, [x, y]).and_then(bin);
            if let Some((bin, weight)) = counted {
                words[bin] += weight;
                words[WORDS - 1] += 1;
            }
        }
    }
    words
}

/// The readout's counts decoded: the bins over [`GRID_RANGE`] and the cells counted.
/// `None` for counts of another size.
pub fn grid(words: &[u32]) -> Option<Grid> {
    let (&cells, counts) = words.split_last().filter(|_| words.len() == WORDS)?;
    Some(Grid {
        range: GRID_RANGE,
        size: [GRID_BINS as u32; 2],
        counts: counts.to_vec(),
        cells: u64::from(cells),
    })
}

#[cfg(test)]
mod tests;
