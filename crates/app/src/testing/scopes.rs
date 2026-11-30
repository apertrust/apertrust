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

//! What tests of the scopes share.

use std::sync::Arc;

use apertrust_engine::scopes::{
    BINS, CELLS, COLUMNS, Histogram, LEVELS, Totals, Vectorscope, Waveform,
};
use apertrust_engine::session::Reading;

/// A reading of a frame of 60,000 pixels, 6 of them clipped black and 3,000 white,
/// with the histogram, the waveform or the vectorscope as asked, each channel's counts
/// flat, and the vectorscope's every cell azure.
pub fn reading(histogram: bool, waveform: bool, vectorscope: bool) -> Reading {
    let flat = |n: usize, at: u32| vec![at; n];
    Reading {
        through: 7,
        width: 300,
        height: 200,
        totals: Totals {
            pixels: 60_000,
            shadows: 6,
            highlights: 3_000,
        },
        histogram: histogram.then(|| Histogram {
            red: flat(BINS, 1),
            green: flat(BINS, 2),
            blue: flat(BINS, 3),
            luminance: flat(BINS, 4),
        }),
        waveform: waveform.then(|| Waveform {
            columns: COLUMNS,
            levels: LEVELS,
            red: flat(COLUMNS * LEVELS, 5),
            green: flat(COLUMNS * LEVELS, 6),
            blue: flat(COLUMNS * LEVELS, 7),
            luminance: flat(COLUMNS * LEVELS, 8),
        }),
        vectorscope: vectorscope.then(|| {
            Box::new(Vectorscope {
                size: CELLS,
                counts: flat(CELLS * CELLS, 9),
                colours: Arc::from(vec![[0, 136, 255]; CELLS * CELLS]),
            })
        }),
        gpu_ms: f64::NAN,
        latency_ms: 1.0,
    }
}
