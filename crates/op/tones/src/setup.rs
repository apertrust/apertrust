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

//! The prototype's passes and constants. Every constant the spike sweeps can be set for a
//! run from the environment, `TONES_<NAME>`.

use apertrust_plugin::{Binding, ImageDesc, Pass, PassKind, Prepared, Resource, Scratch};

/// What the spike tunes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Constants {
    /// The grid's cells on its long edge.
    pub grid: u32,
    /// The EIGF's sigma, in grid cells.
    pub sigma: f32,
    /// The EIGF's feathering; its regularisation is the inverse.
    pub feathering: f32,
    pub iterations: u32,
    /// The anchors' percentiles of the guide's cells, 0 to 1.
    pub floor: f32,
    pub top: f32,
    /// The floor on Y before its logarithm.
    pub y_floor: f32,
    /// The ramps' widths in EV: Highlights, Shadows, Whites, Blacks.
    pub widths: [f32; 4],
    /// Whites' and Blacks' least distance from the median, EV.
    pub gap: f32,
    /// The ramps' ease, the fraction of each end eased.
    pub ease: f32,
    /// Where Shadows' weight reaches 0, EV above the median.
    pub shadows_end: f32,
}

impl Default for Constants {
    fn default() -> Self {
        Self {
            grid: 1024,
            sigma: 32.0,
            feathering: 1.0,
            iterations: 1,
            floor: 0.005,
            top: 0.995,
            y_floor: 1.0 / 65536.0,
            widths: [6.25, 7.0, 7.0, 4.75],
            gap: 0.5,
            ease: 0.1,
            shadows_end: 1.5,
        }
    }
}

impl Constants {
    pub fn from_env() -> Self {
        let d = Self::default();
        let get = |name: &str, default: f32| {
            std::env::var(format!("TONES_{name}"))
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(default)
        };
        Self {
            grid: get("GRID", d.grid as f32) as u32,
            sigma: get("SIGMA", d.sigma),
            feathering: get("FEATHERING", d.feathering),
            iterations: get("ITERATIONS", d.iterations as f32) as u32,
            floor: get("FLOOR", d.floor),
            top: get("TOP", d.top),
            y_floor: get("YFLOOR", d.y_floor),
            widths: [
                get("WH", d.widths[0]),
                get("WS", d.widths[1]),
                get("WW", d.widths[2]),
                get("WB", d.widths[3]),
            ],
            gap: get("GAP", d.gap),
            ease: get("EASE", d.ease),
            shadows_end: get("SE", d.shadows_end),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Uniforms {
    image: [u32; 4],
    eigf: [u32; 4],
    filter: [f32; 4],
    select: [u32; 4],
    sliders: [f32; 4],
    widths: [f32; 4],
    shape: [f32; 4],
}

impl Uniforms {
    fn bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(112);
        for w in self.image.iter().chain(&self.eigf) {
            bytes.extend_from_slice(&w.to_le_bytes());
        }
        for w in &self.filter {
            bytes.extend_from_slice(&w.to_le_bytes());
        }
        for w in &self.select {
            bytes.extend_from_slice(&w.to_le_bytes());
        }
        for w in self.sliders.iter().chain(&self.widths).chain(&self.shape) {
            bytes.extend_from_slice(&w.to_le_bytes());
        }
        bytes
    }
}

const INPUT: (u32, Resource) = (0, Resource::Input);
const OUTPUT: (u32, Resource) = (1, Resource::Output);
const UNIFORMS: (u32, Resource) = (2, Resource::Uniforms);
const GRID: [usize; 2] = [0, 1];
const STATS_A: usize = 2;
const STATS_B: usize = 3;
const BINS: (u32, Resource) = (14, Resource::Scratch(4));
const STATE: (u32, Resource) = (15, Resource::Scratch(5));
const ONE_WORKGROUP: Option<[u32; 2]> = Some([16, 16]);

/// The grid's cells across and down for an image `whole` pixels.
pub fn grid_size(grid: u32, whole: [u32; 2]) -> [u32; 2] {
    let [w, h] = whole.map(|v| v as f32);
    let long = grid as f32;
    if w >= h {
        [grid, ((long * h / w).round() as u32).max(1)]
    } else {
        [((long * w / h).round() as u32).max(1), grid]
    }
}

/// The rank of percentile `p` among `n` values.
pub fn rank(p: f32, n: u32) -> u32 {
    ((f64::from(p) * f64::from(n - 1)).round() as u32).min(n - 1)
}

pub fn prepare(
    c: &Constants,
    sliders: [f32; 4],
    probe: f32,
    input: &ImageDesc,
    whole: [u32; 2],
) -> Prepared {
    let _ = whole;
    let image = [input.width, input.height];
    let [gw, gh] = grid_size(c.grid, image);
    let s = (c.sigma.round() as u32).clamp(1, 4);
    let [dw, dh] = [gw.div_ceil(s), gh.div_ceil(s)];
    let ds_sigma = (c.sigma / s as f32).max(1.0);
    let base = Uniforms {
        image: [image[0], image[1], gw, gh],
        eigf: [dw, dh, 0, s],
        filter: [ds_sigma, 1.0 / c.feathering, c.y_floor, 0.0],
        ..Uniforms::default()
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
    };
    let reduction = |entry_point, uniforms, size, bindings: &[(u32, Resource)]| -> Pass {
        pass(entry_point, PassKind::Reduction, uniforms, size, bindings)
    };
    let cells = Some([gw, gh]);
    let ds = Some([dw, dh]);
    let mut passes = vec![reduction(
        "grid_fill",
        base,
        cells,
        &[INPUT, (11, Resource::Scratch(GRID[0]))],
    )];
    for it in 0..c.iterations as usize {
        let (from, to) = (GRID[it % 2], GRID[(it + 1) % 2]);
        passes.push(reduction(
            "eigf_down",
            base,
            ds,
            &[
                (10, Resource::Scratch(from)),
                (13, Resource::Scratch(STATS_A)),
            ],
        ));
        for (axis, a, b) in [(0, STATS_A, STATS_B), (1, STATS_B, STATS_A)] {
            let mut u = base;
            u.eigf[2] = axis;
            passes.push(reduction(
                "eigf_blur",
                u,
                ds,
                &[(12, Resource::Scratch(a)), (13, Resource::Scratch(b))],
            ));
        }
        passes.push(reduction(
            "eigf_blend",
            base,
            cells,
            &[
                (10, Resource::Scratch(from)),
                (11, Resource::Scratch(to)),
                (12, Resource::Scratch(STATS_A)),
            ],
        ));
    }
    let guide = (10, Resource::Scratch(GRID[c.iterations as usize % 2]));
    let n = gw * gh;
    let blocks = Some([gw.div_ceil(4), gh.div_ceil(4)]);
    for (selection, p) in [c.floor, 0.5, c.top].into_iter().enumerate() {
        let mut u = base;
        u.select = [selection as u32, 0, rank(p, n), 0];
        passes.push(reduction("select_begin", u, ONE_WORKGROUP, &[BINS, STATE]));
        for digit in 0..3 {
            u.select[1] = digit;
            passes.push(reduction("select_count", u, blocks, &[guide, BINS, STATE]));
            passes.push(reduction("select_scan", u, ONE_WORKGROUP, &[BINS, STATE]));
        }
    }
    let main = Uniforms {
        sliders,
        widths: c.widths,
        shape: [c.gap, c.ease, probe, c.shadows_end],
        ..base
    };
    passes.push(pass(
        "main",
        PassKind::PerPixel,
        main,
        None,
        &[INPUT, OUTPUT, guide, STATE],
    ));
    let plane = |cells: u32, bytes: u64| Scratch {
        bytes: u64::from(cells) * bytes,
    };
    Prepared {
        output: *input,
        passes,
        scratch: vec![
            plane(n, 4),
            plane(n, 4),
            plane(dw * dh, 8),
            plane(dw * dh, 8),
            Scratch { bytes: 2048 * 4 },
            Scratch { bytes: 16 * 4 },
        ],
    }
}

/// The kernel's `ramp`: a C1 ramp from 0 at u = 0 to 1 at u = 1, linear in the middle at
/// slope 1 / (1 - e), eased over a fraction e at each end.
pub fn ramp(u: f64, e: f64) -> f64 {
    let k = 1.0 / (1.0 - e);
    if u <= 0.0 {
        0.0
    } else if u >= 1.0 {
        1.0
    } else if u < e {
        k * u * u / (2.0 * e)
    } else if u > 1.0 - e {
        1.0 - k * (1.0 - u) * (1.0 - u) / (2.0 * e)
    } else {
        k * (u - 0.5 * e)
    }
}

/// The four weights at a guide value `xg` and a pixel's `xp`, log2 Y, for the anchors
/// `floor`, `median` and `top`, as `main` computes them: Highlights, Shadows, Whites,
/// Blacks.
pub fn weights(c: &Constants, xg: f64, xp: f64, floor: f64, median: f64, top: f64) -> [f64; 4] {
    let [wh, ws, ww, wb] = c.widths.map(f64::from);
    let (e, gap) = (f64::from(c.ease), f64::from(c.gap));
    let white_end = top.max(median + gap + ww);
    let black_start = floor.min(median - gap - wb);
    [
        ramp((xg - median) / wh, e),
        1.0 - ramp((xg - median - f64::from(c.shadows_end) + ws) / ws, e),
        ramp((xp - white_end + ww) / ww, e),
        1.0 - ramp((xp - black_start) / wb, e),
    ]
}

/// Each slider's largest shift, EV: its range's end, which the bound takes.
pub const RANGES: [f32; 4] = [2.0, 3.0, 2.0, 2.0];

#[cfg(test)]
mod tests {
    use super::*;

    /// Decision 131's bound, sampled: for every anchor layout from a top (and a floor) 0.5
    /// EV from the median to one 12 EV from it, in steps of 1/64 EV, and every x over the
    /// guide's range at 1/1,024 EV, the slopes of every ramp live at x, each times its
    /// slider's largest shift, add up to less than 1: Highlights, Shadows and Whites above
    /// the median, Shadows and Blacks below it.
    #[test]
    fn the_bound_holds_for_every_layout() {
        let c = Constants::default();
        let r = RANGES.map(f64::from);
        let h = 1.0 / 1024.0;
        let (mut above, mut below) = (0.0f64, 0.0f64);
        let mut d = 0.5;
        while d <= 12.0 {
            let (floor, median, top) = (-d, 0.0, d);
            let mut x = -30.0;
            let mut prev = weights(&c, x, x, floor, median, top);
            while x < 30.0 {
                let next = weights(&c, x + h, x + h, floor, median, top);
                let sum: f64 = (0..4).map(|i| r[i] * (next[i] - prev[i]).abs() / h).sum();
                if x + h / 2.0 >= median {
                    above = above.max(sum);
                } else {
                    below = below.max(sum);
                }
                prev = next;
                x += h;
            }
            d += 1.0 / 64.0;
        }
        println!("bound: above the median {above:.4}, below it {below:.4}");
        assert!(above < 1.0 && below < 1.0, "{above} {below}");
    }
}
