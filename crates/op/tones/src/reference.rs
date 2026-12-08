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

//! Tones restated on the CPU, stage by stage as the kernel computes it, in f32 and its
//! order of arithmetic: the reference its GPU tests hold it to
//! (`crates/golden/tests/tones.rs`, within 1e-4 relative on each channel, of 1e-6 at
//! least), and the tests' own of the response. A test reference only: nothing renders
//! through it.

use apertrust_color::WorkingProfile;
use apertrust_color::eigf::{fast_eigf_surface_blur, interpolate_bilinear};

use crate::Shifts;
use crate::response::{Anchors, EIGF_SIGMA, FEATHERING, FLOOR, LIMIT, gain, rank, weights};
use crate::setup::{ANCHORS, grid_size};

/// The working space's Y row, linear Rec2020's: what the kernel's uniforms hold.
pub fn luminance() -> [f32; 3] {
    WorkingProfile::linear_rec2020().rgb_to_xyz_d50[1]
}

/// Y as the guide and the weights see it: the floor below, the limit above.
pub fn floored(y: f32) -> f32 {
    y.clamp(FLOOR, LIMIT)
}

/// A pixel's linear Y, floored.
fn pixel_y(rgb: [f32; 4], luminance: [f32; 3]) -> f32 {
    floored(rgb[0] * luminance[0] + rgb[1] * luminance[1] + rgb[2] * luminance[2])
}

/// The guide, the grid's cells across and down and its linear Y in each.
#[derive(Debug, Clone, PartialEq)]
pub struct Guide {
    pub size: [usize; 2],
    pub cells: Vec<f32>,
}

/// The kernel's `grid`: the image's cells, `width` × `height` pixels of RGBA, each the
/// mean of its pixels' floored Y weighted by the area each shares with it, then floored.
pub fn grid(pixels: &[[f32; 4]], width: usize, height: usize) -> Guide {
    let [gw, gh] = grid_size([width as u32, height as u32]).map(|side| side as usize);
    let luminance = luminance();
    let (sx, sy) = (width as f32 / gw as f32, height as f32 / gh as f32);
    let mut cells = Vec::with_capacity(gw * gh);
    for cy in 0..gh {
        let (y0, y1) = (cy as f32 * sy, (cy + 1) as f32 * sy);
        let rows = (y0.floor() as usize)..(y1.ceil() as usize).min(height);
        for cx in 0..gw {
            let (x0, x1) = (cx as f32 * sx, (cx + 1) as f32 * sx);
            let columns = (x0.floor() as usize)..(x1.ceil() as usize).min(width);
            let (mut sum, mut weight) = (0.0f32, 0.0f32);
            for py in rows.clone() {
                let wy = y1.min((py + 1) as f32) - y0.max(py as f32);
                for px in columns.clone() {
                    let wx = x1.min((px + 1) as f32) - x0.max(px as f32);
                    let w = wx * wy;
                    sum += w * pixel_y(pixels[py * width + px], luminance);
                    weight += w;
                }
            }
            cells.push(floored(sum / weight));
        }
    }
    Guide {
        size: [gw, gh],
        cells,
    }
}

/// The EIGF filter on the grid, in place: darktable's `fast_eigf_surface_blur()` with
/// version 1's σ and feathering, one iteration, no quantisation, linear blending.
pub fn filter(grid: &mut Guide) {
    let [width, height] = grid.size;
    fast_eigf_surface_blur(
        &mut grid.cells,
        width,
        height,
        EIGF_SIGMA,
        1.0 / FEATHERING,
        1,
        false,
        0.0,
    );
}

/// The guide of an image: its grid, filtered.
pub fn guide(pixels: &[[f32; 4]], width: usize, height: usize) -> Guide {
    let mut guide = grid(pixels, width, height);
    filter(&mut guide);
    guide
}

/// An anchor: the cell whose value has the anchor's rank among the guide's cells, the
/// lower cell first among equal values, and its linear value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    pub cell: usize,
    pub value: f32,
}

/// The three anchors among the guide's cells, in the order the kernel stores them,
/// median, top and floor (`setup::ANCHORS`): what its radix select finds exactly.
pub fn anchors(guide: &Guide) -> [Anchor; 3] {
    let mut order: Vec<usize> = (0..guide.cells.len()).collect();
    order.sort_by(|&a, &b| guide.cells[a].total_cmp(&guide.cells[b]).then(a.cmp(&b)));
    let cells = guide.cells.len() as u32;
    ANCHORS.map(|(_, percentile)| {
        let cell = order[rank(percentile, cells) as usize];
        Anchor {
            cell,
            value: guide.cells[cell],
        }
    })
}

/// The anchors' log₂, as `main` takes them.
pub fn log_anchors(anchors: &[Anchor; 3]) -> Anchors {
    let [median, top, floor] = anchors.map(|anchor| anchor.value.log2());
    Anchors { floor, median, top }
}

/// The operation's output over an image `width` × `height` pixels of RGBA, the whole
/// image at the pipe's scale, with these shifts: per pixel, the guide read bilinearly at
/// its place and its own Y, both floored and taken to log₂, the four weights, and the
/// gain on RGB, alpha as it was.
pub fn render(pixels: &[[f32; 4]], width: usize, height: usize, shifts: &Shifts) -> Vec<[f32; 4]> {
    let guide = guide(pixels, width, height);
    let anchors = log_anchors(&anchors(&guide));
    let [gw, gh] = guide.size;
    let at_pixels = interpolate_bilinear(&guide.cells, gw, gh, width, height, 1);
    let luminance = luminance();
    pixels
        .iter()
        .zip(&at_pixels)
        .map(|(&rgba, &guide)| {
            let w = weights(
                floored(guide).log2(),
                pixel_y(rgba, luminance).log2(),
                &anchors,
            );
            let gain = gain(shifts.total(&w));
            [rgba[0] * gain, rgba[1] * gain, rgba[2] * gain, rgba[3]]
        })
        .collect()
}
