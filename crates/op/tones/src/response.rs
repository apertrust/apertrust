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

//! Version 1's response, as the tuning spike set it (`docs/tools/tones.md`, Version 1's
//! response): the guide's grid and filter, the anchors' percentiles, and the four ramps
//! placed by the anchors. The one place the CPU reference and the kernel's uniforms both
//! read them; the weights below are computed in f32 in the kernel's order.
//!
//! Every weight is a ramp over log₂ Y, linear with eased ends: its first and last tenth of
//! the width are quadratic, so the weight and its slope are continuous, and its steepest
//! slope is 1 / (0.9 width).

use crate::Shifts;

/// The guide's grid: cells on the image's long edge, the short edge in proportion,
/// whatever the pipe's scale.
pub const GRID_CELLS: u32 = 1024;
/// The EIGF filter's σ in cells, about 3 % of the long edge; its statistics are taken on
/// the grid downsampled by 4, as darktable's `fast_eigf_surface_blur()` takes them.
pub const EIGF_SIGMA: f32 = 32.0;
/// The EIGF's feathering, its regularisation the inverse, over one iteration.
pub const FEATHERING: f32 = 1.0;
/// The floor on Y wherever it feeds the guide or a weight, 2⁻¹⁶, so no logarithm sees 0
/// or a negative: the EIGF blend's own floor too.
pub const FLOOR: f32 = 1.0 / 65536.0;
/// The most of Y the guide and the weights see: real scenes stay far inside it, and the
/// grid's sums and log₂ stay finite. The gain still multiplies the pixel as it is.
pub const LIMIT: f32 = 1.0e6;

/// The anchors' percentiles among the guide's cells, 0 to 1: the floor, the median and
/// the top.
pub const FLOOR_PERCENTILE: f32 = 0.005;
pub const MEDIAN_PERCENTILE: f32 = 0.5;
pub const TOP_PERCENTILE: f32 = 0.995;

/// The fraction of a ramp's width eased at each end.
pub const EASE: f32 = 0.1;
/// Each ramp's width, EV.
pub const HIGHLIGHTS_WIDTH: f32 = 6.25;
pub const SHADOWS_WIDTH: f32 = 7.0;
pub const WHITES_WIDTH: f32 = 7.0;
pub const BLACKS_WIDTH: f32 = 4.75;
/// Where Shadows' weight reaches 0, EV above the median, so its full move lifts the
/// median too.
pub const SHADOWS_END: f32 = 1.5;
/// Whites' and Blacks' ramps start at least this far from the median, EV.
pub const GAP: f32 = 0.5;

/// Each slider's largest shift, its range's end, EV: what the bound takes.
pub const RANGES: Shifts = Shifts {
    highlights: 2.0,
    shadows: 3.0,
    whites: 2.0,
    blacks: 2.0,
};

/// The 16 corners of the four sliders at their [`RANGES`]' ends, each slider at either
/// end: where the bound and the tests that hold Tones to it look.
pub fn corners() -> impl Iterator<Item = Shifts> {
    (0..16).map(|corner| {
        let [highlights, shadows, whites, blacks] = std::array::from_fn(|i| {
            let end = RANGES.to_array()[i];
            if corner >> i & 1 == 0 { -end } else { end }
        });
        Shifts {
            highlights,
            shadows,
            whites,
            blacks,
        }
    })
}

/// The rank, from 0, of percentile `p` among `cells` values in ascending order.
pub fn rank(p: f32, cells: u32) -> u32 {
    ((f64::from(p) * f64::from(cells - 1)).round() as u32).min(cells - 1)
}

/// The three anchors, log₂ of the guide's cells at their percentiles.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchors {
    pub floor: f32,
    pub median: f32,
    pub top: f32,
}

impl Anchors {
    /// Where Whites' weight is full: the top, or further up where the top lies nearer the
    /// median than Whites' ramp and its gap.
    pub fn whites_full(&self) -> f32 {
        self.top.max(self.median + GAP + WHITES_WIDTH)
    }

    /// Where Blacks' weight is full: the floor, or further down likewise.
    pub fn blacks_full(&self) -> f32 {
        self.floor.min(self.median - GAP - BLACKS_WIDTH)
    }
}

/// The four weights, or their slopes, in the order of [`Shifts`]' fields.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Weights {
    pub highlights: f32,
    pub shadows: f32,
    pub whites: f32,
    pub blacks: f32,
}

impl Weights {
    pub fn to_array(self) -> [f32; 4] {
        [self.highlights, self.shadows, self.whites, self.blacks]
    }
}

impl Shifts {
    /// The pixel's shift in stops, s, the four shifts times their weights added in the
    /// kernel's order.
    pub fn total(&self, w: &Weights) -> f32 {
        self.highlights * w.highlights
            + self.shadows * w.shadows
            + self.whites * w.whites
            + self.blacks * w.blacks
    }
}

/// The ramp from 0 at u = 0 to 1 at u = 1, quadratic over [`EASE`] at each end and
/// linear between, at slope 1 / (1 − EASE): the kernel's `ramp`.
pub fn ramp(u: f32) -> f32 {
    let k = 1.0 / (1.0 - EASE);
    if u <= 0.0 {
        0.0
    } else if u >= 1.0 {
        1.0
    } else if u < EASE {
        k * u * u / (2.0 * EASE)
    } else if u > 1.0 - EASE {
        1.0 - k * (1.0 - u) * (1.0 - u) / (2.0 * EASE)
    } else {
        k * (u - 0.5 * EASE)
    }
}

/// The ramp's slope in u, analytically.
pub fn ramp_slope(u: f32) -> f32 {
    let k = 1.0 / (1.0 - EASE);
    if u <= 0.0 || u >= 1.0 {
        0.0
    } else if u < EASE {
        k * u / EASE
    } else if u > 1.0 - EASE {
        k * (1.0 - u) / EASE
    } else {
        k
    }
}

/// Where each ramp starts, its argument 0, and its width, for the anchors: Highlights and
/// Shadows over the guide, Whites and Blacks over the pixel. Shadows' and Blacks' weights
/// are one less their ramps.
fn ramps(a: &Anchors) -> [(f32, f32); 4] {
    [
        (a.median, HIGHLIGHTS_WIDTH),
        (a.median + SHADOWS_END - SHADOWS_WIDTH, SHADOWS_WIDTH),
        (a.whites_full() - WHITES_WIDTH, WHITES_WIDTH),
        (a.blacks_full(), BLACKS_WIDTH),
    ]
}

/// The four weights at `guide` and `pixel`, log₂ of the guide at the pixel's place and of
/// its own Y, for these anchors, as the kernel's `main` computes them.
pub fn weights(guide: f32, pixel: f32, a: &Anchors) -> Weights {
    let [h, s, w, b] = ramps(a);
    Weights {
        highlights: ramp((guide - h.0) / h.1),
        shadows: 1.0 - ramp((guide - s.0) / s.1),
        whites: ramp((pixel - w.0) / w.1),
        blacks: 1.0 - ramp((pixel - b.0) / b.1),
    }
}

/// Each weight's slope in its own variable, EV per EV, analytically: for the bound.
pub fn slopes(guide: f32, pixel: f32, a: &Anchors) -> Weights {
    let [h, s, w, b] = ramps(a);
    Weights {
        highlights: ramp_slope((guide - h.0) / h.1) / h.1,
        shadows: -ramp_slope((guide - s.0) / s.1) / s.1,
        whites: ramp_slope((pixel - w.0) / w.1) / w.1,
        blacks: -ramp_slope((pixel - b.0) / b.1) / b.1,
    }
}

/// Decision 131's bound at one tone x, the guide and the pixel both at x: every slider's
/// largest shift times its weight's slope there, summed over the four. Only ramps live at
/// x add anything, so this is the bound's sum above the median and below it at once:
/// Blacks is 0 from `GAP` under the median up, Whites from as far over it down.
pub fn bound(x: f32, a: &Anchors) -> f32 {
    let w = slopes(x, x, a);
    RANGES.highlights * w.highlights.abs()
        + RANGES.shadows * w.shadows.abs()
        + RANGES.whites * w.whites.abs()
        + RANGES.blacks * w.blacks.abs()
}

/// The gain for a total shift `s` in stops: 2^s, exactly 1 where s is 0.
pub fn gain(s: f32) -> f32 {
    if s == 0.0 { 1.0 } else { s.exp2() }
}
