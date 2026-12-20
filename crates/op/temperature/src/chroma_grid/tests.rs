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

use apertrust_plugin::{Operation, ReadoutValue};

use super::*;
use crate::Temperature;

/// A Bayer pattern, RGGB.
fn bayer() -> Pattern<u32> {
    Pattern {
        width: 2,
        height: 2,
        values: vec![0, 1, 1, 2],
    }
}

/// The X-Trans pattern of the Fujifilm X-T5 as rawler reads it.
fn x_trans() -> Pattern<u32> {
    let values = "GGRGGBGGBGGRBRGRBGGGBGGRGGRGGBRBGBRG"
        .chars()
        .map(|c| match c {
            'R' => 0,
            'G' => 1,
            _ => 2,
        })
        .collect();
    Pattern {
        width: 6,
        height: 6,
        values,
    }
}

/// A float mosaic `size`, its corner at `origin` on the sensor.
fn mosaic(size: [u32; 2], origin: [u32; 2]) -> ImageDesc {
    ImageDesc {
        sensor_origin: origin,
        ..ImageDesc::new(size[0], size[1], Format::Mosaic)
    }
}

/// Cells are aligned to the pattern on the sensor, whole ones only, at most 1024 counted
/// each way, every k-th, k the larger side's whole cells over 1024 rounded up.
#[test]
fn cells_are_aligned_to_the_pattern_and_counted_every_k_th() {
    // (pattern, size, origin, first, stride, counted)
    let cases = [
        (bayer(), [150, 97], [0, 0], [0, 0], 1, [75, 48]),
        (bayer(), [150, 97], [1, 2], [1, 0], 1, [74, 48]),
        (bayer(), [2100, 40], [0, 1], [0, 1], 2, [525, 10]),
        (bayer(), [2048, 2048], [0, 0], [0, 0], 1, [1024, 1024]),
        (bayer(), [2050, 2048], [0, 0], [0, 0], 2, [513, 512]),
        // A 61 MP raw's mosaic, as the 7R V's: 603,000 cells at k = 5.
        (bayer(), [9504, 6336], [0, 0], [0, 0], 5, [951, 634]),
        (x_trans(), [93, 61], [0, 0], [0, 0], 1, [31, 20]),
        (x_trans(), [93, 61], [4, 2], [2, 1], 1, [30, 20]),
        (x_trans(), [7728, 5152], [12, 21], [0, 0], 3, [859, 573]),
    ];
    for (pattern, size, origin, first, stride, counted) in cases {
        let cells = Cells::of(&mosaic(size, origin), Some(&pattern)).expect("cells");
        let case = format!("{}×{} at {origin:?}", size[0], size[1]);
        assert_eq!(cells.first, first, "{case}");
        assert_eq!(cells.stride(), stride, "{case}");
        assert_eq!(cells.counted(), counted, "{case}");
        let whole = [0, 1].map(|axis| (size[axis] - first[axis]) / cells.cell);
        assert!(counted.iter().all(|&n| n <= MOST_CELLS), "{case}");
        assert_eq!(counted, whole.map(|n| n.div_ceil(stride)), "{case}");
    }
    let rgba = Cells::of(&ImageDesc::rgba(40, 30), None).expect("three colours");
    assert_eq!((rgba.cell, rgba.channels, rgba.counted()), (1, 4, [40, 30]));
}

/// A float mosaic with a pattern of red, green and blue, 2 × 2 or 6 × 6, or an RGBA image
/// with none, has cells; nothing else does.
#[test]
fn only_a_mosaic_of_red_green_and_blue_or_a_three_colour_image_has_cells() {
    let size = [12, 12];
    let four_colours = Pattern {
        values: vec![0, 1, 3, 2],
        ..bayer()
    };
    let four_by_two = Pattern {
        width: 4,
        height: 2,
        values: vec![0, 1, 0, 1, 1, 2, 1, 2],
    };
    let mosaic16 = ImageDesc::new(12, 12, Format::Mosaic16);
    let refused = [
        (mosaic(size, [0, 0]), None),
        (mosaic(size, [0, 0]), Some(&four_colours)),
        (mosaic(size, [0, 0]), Some(&four_by_two)),
        (mosaic16, Some(&bayer())),
        (ImageDesc::rgba(12, 12), Some(&bayer())),
    ];
    for (input, pattern) in refused {
        assert_eq!(Cells::of(&input, pattern), None, "{input:?} {pattern:?}");
    }
}

/// A Bayer cell's means are its red, its two greens' mean and its blue, wherever the
/// mosaic starts on the sensor; an X-Trans cell's its two reds', five greens' and two
/// blues'; a three-colour image's a pixel's own.
#[test]
fn a_cell_s_means_are_its_colours_means() {
    // RGGB at the sensor's (0, 0); a mosaic starting at (1, 1) begins on blue.
    let cells = Cells::of(&mosaic([4, 4], [1, 1]), Some(&bayer())).unwrap();
    assert_eq!(cells.first, [1, 1]);
    // Each photosite's value its index plus 1, a tenth.
    let values: Vec<f32> = (0..16).map(|i| (i + 1) as f32 / 10.0).collect();
    // The cell at (1, 1): red at (1, 1), greens at (2, 1) and (1, 2), blue at (2, 2).
    let means = cells.means(&values, [0, 0]).unwrap();
    assert_eq!(means, [0.6, (0.7 + 1.0) / 2.0, 1.1]);

    let cells = Cells::of(&mosaic([6, 6], [0, 0]), Some(&x_trans())).unwrap();
    let colours = x_trans().values;
    let mut values = vec![0.0f32; 36];
    for (i, &c) in colours.iter().enumerate() {
        values[i] = [0.2, 0.4, 0.3][c as usize];
    }
    for at in [[0, 0], [1, 0], [0, 1], [1, 1]] {
        let [left, top] = at.map(|n| 3 * n as usize);
        let held: Vec<u32> = (0..9)
            .map(|i| colours[(top + i / 3) * 6 + left + i % 3])
            .collect();
        let count = |c| held.iter().filter(|&&h| h == c).count();
        assert_eq!([count(0), count(1), count(2)], [2, 5, 2], "{at:?}");
        assert_eq!(cells.means(&values, at), Some([0.2, 0.4, 0.3]), "{at:?}");
    }

    let cells = Cells::of(&ImageDesc::rgba(2, 1), None).unwrap();
    let values = [0.1, 0.2, 0.3, 1.0, 0.4, 0.5, 0.6, 1.0];
    assert_eq!(cells.means(&values, [1, 0]), Some([0.4, 0.5, 0.6]));
}

/// A grey's bin: `ln(G/R)` and `ln(G/B)` at 0, a 32nd of a unit a bin from −1.
#[test]
fn a_cell_lands_in_the_bin_of_its_ratios() {
    let centre = |bin: usize| ((bin as f32 + 0.5) / GRID_STEPS + GRID_RANGE[0]).exp();
    // (means, u's bin, v's bin)
    let cases = [
        ([0.5, 0.5, 0.5], 32, 32),
        ([0.1 / centre(0), 0.1, 0.1 / centre(127)], 0, 127),
        ([0.1 / centre(100), 0.1, 0.1 / centre(7)], 100, 7),
    ];
    for (means, u, v) in cases {
        assert_eq!(
            bin(means).map(|(bin, _)| bin),
            Some(v * GRID_BINS + u),
            "{means:?}"
        );
    }
}

/// A cell with any mean at 0.95 of white or above is clipped, and left out.
#[test]
fn a_clipped_cell_is_left_out() {
    for c in 0..3 {
        let mut means = [0.5; 3];
        means[c] = CLIPPED;
        assert_eq!(bin(means), None, "{c}");
        means[c] = 0.949;
        assert!(bin(means).is_some(), "{c}");
    }
}

/// A cell with any mean below 1/256 of white is near black, and left out.
#[test]
fn a_near_black_cell_is_left_out() {
    for c in 0..3 {
        let mut means = [0.01; 3];
        means[c] = 0.99 * NEAR_BLACK;
        assert_eq!(bin(means), None, "{c}");
        means[c] = NEAR_BLACK;
        assert!(bin(means).is_some(), "{c}");
    }
}

/// A cell whose ratios fall off the grid, beyond −1 or 3 on either axis, is left out.
#[test]
fn a_cell_off_the_grid_is_left_out() {
    let [low, high] = GRID_RANGE.map(f32::exp);
    // Green over red, then green over blue, just beyond each end.
    for (r, b) in [
        (1.01 / low, 1.0),
        (0.99 / high, 1.0),
        (1.0, 1.01 / low),
        (1.0, 0.99 / high),
    ] {
        let g = 0.1;
        assert_eq!(bin([g * r, g, g * b]), None, "{r} {b}");
    }
    let g = 0.1;
    assert!(bin([g * 0.99 / low, g, g * 1.01 / high]).is_some());
}

/// A cell weighs `max(1, round(16 √G))`: 16 at white, 1 eight stops down and below.
#[test]
fn a_cell_weighs_sixteen_times_the_root_of_its_green() {
    for (g, weight) in [
        (0.9, 15),
        (0.25, 8),
        (0.25 * 0.25, 4),
        (1.0 / 256.0, 1),
        (0.0045, 1),
        (0.01, 2),
    ] {
        assert_eq!(bin([g; 3]).map(|(_, w)| w), Some(weight), "{g}");
    }
}

/// The reference counts each counted cell's weight in its bin and the cells counted, every
/// k-th cell each way.
#[test]
fn the_reference_counts_every_k_th_cell_s_weight() {
    // 2100 × 4 photosites of Bayer: 1050 × 2 cells, every second counted.
    let input = mosaic([2100, 4], [0, 0]);
    let cells = Cells::of(&input, Some(&bayer())).unwrap();
    assert_eq!((cells.stride(), cells.counted()), (2, [525, 1]));
    // Grey at a quarter, but every other cell's red clipped, so the cells counted, every
    // other one, are all grey, and the clipped ones between them never read.
    let values: Vec<f32> = (0..2100 * 4)
        .map(|i| {
            let (x, y) = (i % 2100, i / 2100);
            let clipped = (x / 2) % 2 == 1 && x % 2 == 0 && y % 2 == 0;
            if clipped { 1.0 } else { 0.25 }
        })
        .collect();
    let words = reference(&cells, &values);
    let grey = 32 * GRID_BINS + 32;
    assert_eq!(words[grey], 525 * 8);
    assert_eq!(words[WORDS - 1], 525);
    assert_eq!(words.iter().sum::<u32>(), 525 * 9);
}

/// The counts decode into the grid over −1 to 3 and the cells counted; counts of another
/// size are refused, as an id `temperature` does not measure.
#[test]
fn the_counts_decode_into_the_grid() {
    let mut words = vec![0; WORDS];
    words[5] = 7;
    words[WORDS - 1] = 3;
    let Some(ReadoutValue::Grid(grid)) = Temperature.readout(CHROMA_GRID, &words) else {
        panic!("a grid");
    };
    assert_eq!(
        (grid.range, grid.size, grid.cells),
        ([-1.0, 3.0], [128, 128], 3)
    );
    assert_eq!(grid.counts.len(), GRID_BINS * GRID_BINS);
    assert_eq!(grid.counts[5], 7);
    assert_eq!(Temperature.readout(CHROMA_GRID, &words[1..]), None);
    assert_eq!(Temperature.readout("input_histogram", &words), None);
}
