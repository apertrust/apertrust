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

//! Tones: the `tones` kernel's passes, their uniforms and its scratch buffers, in four
//! stages (decision 131): the grid, the EIGF filter and the statistic, whole-image passes
//! (decision 15), then `main`. Only `main`'s uniforms hold the shifts, so a slider's drag
//! reruns `main` alone.

use apertrust_color::WorkingProfile;
use apertrust_color::gaussian::Deriche;
use apertrust_plugin::{Binding, ImageDesc, Pass, PassKind, Prepared, Resource, Scratch};

use crate::Shifts;
use crate::response::{
    BLACKS_WIDTH, EASE, EIGF_SIGMA, FEATHERING, FLOOR, FLOOR_PERCENTILE, GAP, GRID_CELLS,
    HIGHLIGHTS_WIDTH, LIMIT, MEDIAN_PERCENTILE, SHADOWS_END, SHADOWS_WIDTH, TOP_PERCENTILE,
    WHITES_WIDTH, rank,
};

/// Bytes of the kernel's parameters after the pass header: `Shifts`, `Ramps`, then
/// `GuideParams`.
pub const PARAMS_SIZE: usize = SHIFTS_SIZE + RAMPS_SIZE + GUIDE_SIZE;
const SHIFTS_SIZE: usize = 16;
const RAMPS_SIZE: usize = 32;
const GUIDE_SIZE: usize = 112;

/// The kernels' workgroup side, and the cells a side each invocation of the selection's
/// counts adds up, as `select.slang`'s `SELECT_BLOCK`.
const WORKGROUP: u32 = 16;
const SELECT_BLOCK: u32 = 4;
/// The selection's bins, as `select.slang`'s `SELECT_BINS`, and the words of `state`: the
/// selection's prefix and rank, then from word 4 the anchors, median, top and floor.
const BINS: u64 = 2048;
const STATE_WORDS: u64 = 8;

/// The anchors in the order the kernel stores them in `state`, each with its percentile.
pub const ANCHORS: [(Anchor, f32); 3] = [
    (Anchor::Median, MEDIAN_PERCENTILE),
    (Anchor::Top, TOP_PERCENTILE),
    (Anchor::Floor, FLOOR_PERCENTILE),
];

/// An anchor, by its index in `state` from word 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Median = 0,
    Top = 1,
    Floor = 2,
}

/// The guide's grid for the whole image at the pipe's scale: [`GRID_CELLS`] on its long
/// edge, the short edge in proportion, rounded, at least 1.
pub fn grid_size(whole: [u32; 2]) -> [u32; 2] {
    let [width, height] = whole;
    let side = |short: u32, long: u32| {
        ((f64::from(GRID_CELLS) * f64::from(short) / f64::from(long)).round() as u32).max(1)
    };
    if width >= height {
        [GRID_CELLS, side(height, width)]
    } else {
        [side(width, height), GRID_CELLS]
    }
}

/// How many pixels past its right and bottom edges each tile of an export's first round
/// reads (`Operation::first_round_overlap`, decision 15): the widest cell of the grid
/// for `whole` in pixels, as the kernel's `grid` spans them, so the tile that holds a
/// cell's first pixel holds all of them, with a pixel to spare should the GPU round the
/// cell's edges otherwise than f32 here does.
pub fn overlap(whole: [u32; 2]) -> u32 {
    let grid = grid_size(whole);
    let widest = |axis: usize| {
        let (side, cells) = (whole[axis], grid[axis]);
        let step = side as f32 / cells as f32;
        (0..cells)
            .map(|cell| {
                let first = (cell as f32 * step).floor() as u32;
                let end = (((cell + 1) as f32 * step).ceil() as u32).min(side);
                end - first
            })
            .max()
            .unwrap_or(1)
    };
    widest(0).max(widest(1))
}

/// The EIGF's downsampled grid, where it takes its statistics, and its Gaussian's σ
/// there: darktable's `fast_eigf_surface_blur()` with σ [`EIGF_SIGMA`] on the grid,
/// `(size_t)(side / scaling)` with `scaling = clamp(σ, 1, 4)`, at least 1.
pub fn samples_size(grid: [u32; 2]) -> ([u32; 2], f32) {
    let scaling = EIGF_SIGMA.clamp(1.0, 4.0);
    let size = grid.map(|side| ((side as f32 / scaling) as u32).max(1));
    (size, (EIGF_SIGMA / scaling).max(1.0))
}

/// The kernel's uniforms after the pass header. The whole-image passes' hold zeros in
/// place of the shifts and the ramps, which only `main` reads, so a slider's change
/// leaves their bytes as they were (decision 15).
#[derive(Debug, Clone, Copy)]
struct Uniforms {
    shifts: Shifts,
    ramps: bool,
    whole: [u32; 2],
    /// The part of `whole` the input holds, which `grid` alone reads: zeros in every
    /// other pass, whose bytes so stay the same in every tile.
    input: [u32; 2],
    grid: [u32; 2],
    samples: [u32; 2],
    partials_across: u32,
    partials: u32,
    /// The statistic's anchor, its digit and the anchor's rank among the cells.
    anchor: u32,
    digit: u32,
    rank: u32,
    luminance: [f32; 3],
    deriche: Deriche,
}

impl Uniforms {
    fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(PARAMS_SIZE);
        let mut floats = |values: &[f32]| {
            for v in values {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
        };
        floats(&self.shifts.to_array());
        if self.ramps {
            floats(&[EASE, GAP, SHADOWS_END, 0.0]);
            floats(&[HIGHLIGHTS_WIDTH, SHADOWS_WIDTH, WHITES_WIDTH, BLACKS_WIDTH]);
        } else {
            floats(&[0.0; 8]);
        }
        let d = self.deriche;
        let words = [
            self.whole[0],
            self.whole[1],
            self.grid[0],
            self.grid[1],
            self.samples[0],
            self.samples[1],
            self.partials_across,
            self.partials,
            self.anchor,
            self.digit,
            self.rank,
            (1.0 / FEATHERING).to_bits(),
            FLOOR.to_bits(),
            LIMIT.to_bits(),
            self.input[0],
            self.input[1],
        ];
        for word in words {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        let [r, g, b] = self.luminance;
        let mut floats = |values: &[f32]| {
            for v in values {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
        };
        floats(&[r, g, b, 0.0]);
        floats(&[d.a0, d.a1, d.a2, d.a3, d.b1, d.b2, d.coefp, d.coefn]);
        debug_assert_eq!(bytes.len(), PARAMS_SIZE);
        bytes
    }
}

/// The scratch buffers, by the kernel's bindings from 10 (`slang/tones.slang`): the
/// grid's linear Y; the range pass's partial results and the ranges; the column walk's
/// sums and the statistics, on the downsampled grid; the guide; the selection's bins and
/// its state, the anchors at its end.
const CELLS: (u32, Resource) = (10, Resource::Scratch(0));
const PARTIALS: (u32, Resource) = (11, Resource::Scratch(1));
const RANGES: (u32, Resource) = (12, Resource::Scratch(2));
const COLUMNS: (u32, Resource) = (13, Resource::Scratch(3));
const STATISTICS: (u32, Resource) = (14, Resource::Scratch(4));
const GUIDE: (u32, Resource) = (15, Resource::Scratch(5));
const SELECTION_BINS: (u32, Resource) = (16, Resource::Scratch(6));
const STATE: (u32, Resource) = (17, Resource::Scratch(7));
const INPUT: (u32, Resource) = (0, Resource::Input);
const OUTPUT: (u32, Resource) = (1, Resource::Output);
const UNIFORMS: (u32, Resource) = (2, Resource::Uniforms);

/// One workgroup's invocations, for the passes that combine or scan.
const ONE_WORKGROUP: Option<[u32; 2]> = Some([WORKGROUP, WORKGROUP]);

/// The passes for `input`, a region of the whole image at the pipe's scale, `whole`, or
/// all of it, with these shifts: the grid, the EIGF filter on it and the three anchors,
/// whole-image passes over `whole` (decision 15), then `main` over `input`, the only one
/// whose uniforms hold the shifts.
pub fn prepare(shifts: &Shifts, input: &ImageDesc, whole: [u32; 2]) -> Prepared {
    let grid = grid_size(whole);
    let (samples, samples_sigma) = samples_size(grid);
    let partials_across = samples[0].div_ceil(WORKGROUP);
    let partials = partials_across * samples[1].div_ceil(WORKGROUP);
    let cells = grid[0] * grid[1];
    let base = Uniforms {
        shifts: Shifts::default(),
        ramps: false,
        whole,
        input: [0, 0],
        grid,
        samples,
        partials_across,
        partials,
        anchor: 0,
        digit: 0,
        rank: 0,
        luminance: WorkingProfile::linear_rec2020().rgb_to_xyz_d50[1],
        deriche: Deriche::new(samples_sigma),
    };

    let pass = |entry_point, kind, uniforms: Uniforms, size, bindings: &[(u32, Resource)]| Pass {
        entry_point,
        kind,
        params: uniforms.bytes(),
        tables: Vec::new(),
        bindings: [UNIFORMS]
            .iter()
            .chain(bindings)
            .map(|&(binding, resource)| Binding::new(binding, resource))
            .collect(),
        size,
        strips: None,
        bands: false,
        frozen_in_drag: false,
    };
    let whole_image = |entry_point, uniforms, size, bindings: &[(u32, Resource)]| {
        pass(entry_point, PassKind::Reduction, uniforms, size, bindings)
    };
    // One invocation per line of the downsampled grid, a column or a row.
    let lines = |count: u32| Some([WORKGROUP, count.div_ceil(WORKGROUP)]);

    let mut passes = vec![
        // 1. The grid: each cell the mean of its pixels' floored linear Y, of the cells
        // whose pixels the input holds.
        whole_image(
            "grid",
            Uniforms {
                input: [input.width, input.height],
                ..base
            },
            Some(grid),
            &[INPUT, CELLS],
        ),
        // 2. The EIGF filter, the tone equalizer's without quantisation.
        whole_image(
            "eigf_range_partial",
            base,
            Some(samples),
            &[CELLS, PARTIALS],
        ),
        whole_image("eigf_range", base, ONE_WORKGROUP, &[PARTIALS, RANGES]),
        whole_image(
            "eigf_columns",
            base,
            lines(samples[0]),
            &[CELLS, RANGES, COLUMNS],
        ),
        whole_image(
            "eigf_rows",
            base,
            lines(samples[1]),
            &[RANGES, COLUMNS, STATISTICS],
        ),
        whole_image("eigf_blend", base, Some(grid), &[CELLS, STATISTICS, GUIDE]),
    ];
    // 3. The statistic: each anchor by radix select among the guide's cells.
    let blocks = Some(grid.map(|side| side.div_ceil(SELECT_BLOCK)));
    for (anchor, percentile) in ANCHORS {
        let selection = Uniforms {
            anchor: anchor as u32,
            rank: rank(percentile, cells),
            ..base
        };
        passes.push(whole_image(
            "select_begin",
            selection,
            ONE_WORKGROUP,
            &[SELECTION_BINS, STATE],
        ));
        for digit in 0..3 {
            let uniforms = Uniforms { digit, ..selection };
            passes.push(whole_image(
                "select_count",
                uniforms,
                blocks,
                &[GUIDE, SELECTION_BINS, STATE],
            ));
            passes.push(whole_image(
                "select_scan",
                uniforms,
                ONE_WORKGROUP,
                &[SELECTION_BINS, STATE],
            ));
        }
    }
    // 4. The gain, per pixel.
    let main = Uniforms {
        shifts: *shifts,
        ramps: true,
        ..base
    };
    passes.push(pass(
        "main",
        PassKind::PerPixel,
        main,
        None,
        &[INPUT, OUTPUT, GUIDE, STATE],
    ));

    let plane = |cells: u32, bytes: u64| Scratch {
        bytes: u64::from(cells) * bytes,
    };
    let samples_cells = samples[0] * samples[1];
    Prepared {
        output: *input,
        passes,
        scratch: vec![
            plane(cells, 4),
            // Two float4 a workgroup: its minima, then its maxima.
            plane(partials, 32),
            Scratch { bytes: 32 },
            plane(samples_cells, 8),
            plane(samples_cells, 8),
            plane(cells, 4),
            Scratch { bytes: BINS * 4 },
            Scratch {
                bytes: STATE_WORDS * 4,
            },
        ],
        readouts: Vec::new(),
        notes: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
