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
//! alone, its counts decoded by the operation on the CPU into plain data. A readout may
//! take places, points of the operation's input it measures at (decision 139;
//! `docs/engine.md`, Readouts at places).

use serde::{Deserialize, Serialize};

use crate::{Binding, Pass, PassKind, Resource};

/// A readout an operation can measure, as its manifest lists it ([`crate::Manifest::readouts`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadoutDecl {
    /// The id its `prepare` gives a [`ReadoutPass`] of and its
    /// [`crate::Operation::readout`] decodes.
    pub id: &'static str,
    /// How many places one pass reads, the length of the block its pass binds as
    /// [`crate::Resource::ReadoutPlaces`] (decision 139); 0 for a whole-image readout, as the
    /// tone equalizer's `mask_histogram`, whose pass binds none.
    pub places: u32,
}

/// A place a readout measures at (decision 139), in its operation's input pixels at the
/// pipe's scale, as the input buffer holds them, as the engine maps it there.
/// Its kernels' twin is `ReadoutPlace` in `slang/readout.slang`, the block
/// `ReadoutPlaces<N>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReadoutPlace {
    /// A point: the pixel it falls in, `[x, y]`.
    Point([u32; 2]),
    /// A place that misses the image: it reads nothing.
    Missed,
}

impl ReadoutPlace {
    /// Bytes of one place in the block: its box, then its kind, each four 32-bit words,
    /// so the block is an array of 16-byte vectors as a uniform block's arrays are.
    pub const SIZE: usize = 32;

    /// Its kind's word in the block.
    pub const MISSED: u32 = 0;
    pub const POINT: u32 = 1;

    /// Its words in the block: left, top, right and bottom, a point's one pixel, a missed
    /// place's zeros; then its kind and three zeros.
    pub fn words(&self) -> [u32; 8] {
        let ([left, top, right, bottom], kind) = match *self {
            Self::Point([x, y]) => ([x, y, x + 1, y + 1], Self::POINT),
            Self::Missed => ([0; 4], Self::MISSED),
        };
        [left, top, right, bottom, kind, 0, 0, 0]
    }

    /// The uniform block a readout's pass of `count` places binds as
    /// [`crate::Resource::ReadoutPlaces`], which the engine writes: `places` in order, each
    /// [`Self::words`], those `places` lacks [`Self::Missed`]; at least one place's bytes,
    /// since an empty buffer cannot be bound.
    pub fn block(places: &[ReadoutPlace], count: u32) -> Vec<u8> {
        debug_assert!(
            places.len() <= count as usize,
            "{} places for a readout of {count}",
            places.len()
        );
        let places = (places.iter().copied()).chain(std::iter::repeat(Self::Missed));
        (places.take(count.max(1) as usize))
            .flat_map(|place| place.words())
            .flat_map(u32::to_le_bytes)
            .collect()
    }
}

/// A readout's pass ([`crate::Prepared::readouts`]): one pass of the operation's kernel
/// that counts into its counts buffer, bound as [`crate::Resource::Readout`], and writes
/// nothing else. It is never among [`crate::Prepared::passes`], so no export, tile, golden
/// case or derivative dispatch sees it, and it has no derivative entry points. It reads
/// only its operation's input and its whole-image passes' results, so the engine may count
/// it with the operation's other passes skipped.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadoutPass {
    /// The id of one of [`crate::Manifest::readouts`].
    pub id: &'static str,
    /// The pass: it binds what the operation's passes bind, and takes uniforms with only
    /// what it reads, so a parameter only the other passes use leaves its key alone.
    pub pass: Pass,
    /// Its counts buffer's size, in 32-bit words, which the engine clears before the pass.
    pub words: u32,
}

impl ReadoutPass {
    /// A count over the operation's whole input, `input` wide and high, by its kernel's
    /// entry point of the readout's `id`, `block` × `block` pixels an invocation, binding
    /// the input, `params` and its `words` counts: AgX's `input_histogram` and Sigmoid's.
    pub fn input_count(
        id: &'static str,
        params: Vec<u8>,
        input: [u32; 2],
        block: u32,
        words: u32,
    ) -> Self {
        let [width, height] = input;
        ReadoutPass {
            id,
            pass: Pass {
                entry_point: id,
                kind: PassKind::PerPixel,
                params,
                tables: Vec::new(),
                bindings: vec![
                    Binding::new(0, Resource::Input),
                    Binding::new(2, Resource::Uniforms),
                    Binding::new(10, Resource::Readout),
                ],
                size: Some([width.div_ceil(block), height.div_ceil(block)]),
                strips: None,
                bands: false,
                frozen_in_drag: false,
            },
            words,
        }
    }
}

/// A readout's reading, decoded by its operation ([`crate::Operation::readout`]): plain
/// data a client draws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum ReadoutValue {
    Histogram(Histogram),
    /// A readout of places' measure at each place it was asked at, in order (decision
    /// 139): `None` where the place misses the image.
    Places(Vec<Option<PlaceStats>>),
    /// Counts over a grid of two values: temperature's `chroma_grid` (decision 156).
    Grid(Grid),
}

/// Counts over a square grid of two values, both on the same axis: temperature's
/// `chroma_grid`, the mosaic's cells by `ln(G/R)` across and `ln(G/B)` down (decision 156).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Grid {
    /// Where the bins start and end on each axis, in the unit of what was counted: the
    /// first bin's lower edge and the last's upper one, the bins evenly spaced between.
    /// What lies beyond is not counted.
    pub range: [f32; 2],
    /// The bins across and down.
    pub size: [u32; 2],
    /// Each bin's count, row by row, the first value's lowest bin first: `size[0]` ×
    /// `size[1]` of them.
    pub counts: Vec<u32>,
    /// The cells counted, each adding its weight to one bin.
    pub cells: u64,
}

/// What a readout measured at one place, in the unit of what it measures: the tone
/// equalizer's zone in EV.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlaceStats {
    pub mean: f32,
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
    /// One channel's `counts` decoded, `bins` bins evenly over 0 to 1 of what was counted,
    /// each bin's centre from `0.5 / bins` to `1 - 0.5 / bins`, the ends holding what lies
    /// beyond; the pixels counted, the counts over `per_pixel`; no percentiles. `None` for
    /// counts of another size.
    pub fn of_counts(counts: &[u32], bins: usize, per_pixel: u64) -> Option<Self> {
        if counts.len() != bins {
            return None;
        }
        let counted: u64 = counts.iter().map(|&count| u64::from(count)).sum();
        let half = 0.5 / bins as f32;
        Some(Histogram {
            range: [half, 1.0 - half],
            channels: vec![counts.to_vec()],
            pixels: counted / per_pixel,
            percentiles: Vec::new(),
        })
    }

    /// The value of the percentile of `share`, where the histogram has it.
    pub fn percentile(&self, share: f32) -> Option<f32> {
        (self.percentiles.iter())
            .find(|percentile| percentile.share == share)
            .map(|percentile| percentile.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(block: &[u8]) -> Vec<u32> {
        (block.as_chunks::<4>().0.iter())
            .map(|word| u32::from_le_bytes(*word))
            .collect()
    }

    /// Each place is its box and its kind, a point its one pixel, in the order given, and
    /// those not given missed, reading nothing.
    #[test]
    fn a_block_holds_each_place_s_box_and_kind_in_order() {
        let places = [ReadoutPlace::Point([2, 3]), ReadoutPlace::Point([5, 6])];
        let block = ReadoutPlace::block(&places, 3);
        assert_eq!(block.len(), 3 * ReadoutPlace::SIZE);
        assert_eq!(
            words(&block),
            [
                [2, 3, 3, 4, ReadoutPlace::POINT, 0, 0, 0],
                [5, 6, 6, 7, ReadoutPlace::POINT, 0, 0, 0],
                [0, 0, 0, 0, ReadoutPlace::MISSED, 0, 0, 0],
            ]
            .concat()
        );
        assert_eq!(
            ReadoutPlace::block(&[ReadoutPlace::Missed], 1),
            ReadoutPlace::block(&[], 1)
        );
    }

    /// An input count binds the input, the uniforms and its counts, over the input in
    /// blocks rounded up, its entry point its id.
    #[test]
    fn an_input_count_covers_the_input_in_blocks() {
        let pass = ReadoutPass::input_count("count", vec![1, 2], [9, 8], 4, 256);
        assert_eq!((pass.id, pass.pass.entry_point), ("count", "count"));
        assert_eq!(pass.pass.size, Some([3, 2]));
        assert_eq!(pass.pass.params, [1, 2]);
        assert_eq!(pass.words, 256);
        let bound: Vec<_> = (pass.pass.bindings.iter())
            .map(|binding| (binding.binding, binding.resource))
            .collect();
        assert_eq!(
            bound,
            [
                (0, Resource::Input),
                (2, Resource::Uniforms),
                (10, Resource::Readout)
            ]
        );
    }

    /// Counts decode to one channel over the bins' centres, the pixels the counts over
    /// what each pixel counts; counts of another size are refused.
    #[test]
    fn counts_decode_over_the_bins_centres() {
        let histogram = Histogram::of_counts(&[3, 0, 6, 3], 4, 3).expect("four bins");
        assert_eq!(histogram.range, [0.125, 0.875]);
        assert_eq!(histogram.channels, [vec![3, 0, 6, 3]]);
        assert_eq!(histogram.pixels, 4);
        assert!(histogram.percentiles.is_empty());
        assert_eq!(Histogram::of_counts(&[1, 2], 4, 3), None);
    }

    /// A readout of no places still has a block to bind, of one place missed.
    #[test]
    fn a_block_of_no_places_is_one_place_missed() {
        assert_eq!(words(&ReadoutPlace::block(&[], 0)), [0; 8]);
    }
}
