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

//! Readouts (decision 19; `docs/engine.md`, Readouts): what an operation measures of the
//! photo for its tool's panel, a pass of its kernel the engine dispatches in the viewport
//! alone, its counts decoded by the operation on the CPU into plain data.

use serde::{Deserialize, Serialize};

use crate::Pass;

/// A readout's pass ([`crate::Prepared::readouts`]): one pass of the operation's kernel
/// that counts into its counts buffer, bound as [`crate::Resource::Readout`], and writes
/// nothing else. It is never among [`crate::Prepared::passes`], so no export, tile, golden
/// case or derivative dispatch sees it, and it has no derivative entry points.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadoutPass {
    /// One of [`crate::Manifest::readouts`].
    pub id: &'static str,
    /// The pass: it binds what the operation's passes bind, and takes uniforms with only
    /// what it reads, so a parameter only the other passes use leaves its key alone.
    pub pass: Pass,
    /// Its counts buffer's size, in 32-bit words, which the engine clears before the pass.
    pub words: u32,
}

/// A readout's reading, decoded by its operation ([`crate::Operation::readout`]): plain
/// data a client draws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum ReadoutValue {
    Histogram(Histogram),
}

/// A histogram of what an operation counted: the tone equalizer's mask in EV.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Histogram {
    /// Where the first bin and the last lie, in the unit of what was counted; the bins are
    /// evenly spaced between, and the end bins hold what lies beyond.
    pub range: [f32; 2],
    /// Each channel's counts, darkest first.
    pub channels: Vec<Vec<u32>>,
    /// The pixels counted.
    pub pixels: u64,
    /// Each percentile, a share of the pixels from 0 to 1, with its value, in the unit of
    /// what was counted.
    pub percentiles: Vec<Percentile>,
}

/// A share of the pixels, and the value at or below which that share lies.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Percentile {
    pub share: f32,
    pub value: f32,
}

impl Histogram {
    /// The value of the percentile of `share`, where the histogram has it.
    pub fn percentile(&self, share: f32) -> Option<f32> {
        (self.percentiles.iter())
            .find(|percentile| percentile.share == share)
            .map(|percentile| percentile.value)
    }
}
