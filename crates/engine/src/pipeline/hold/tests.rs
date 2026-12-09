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

use super::*;

/// The 61 MP photo's developed image at the scale it fits 2400 × 1600 at.
const STAGE: [u32; 2] = [2369, 1580];

#[test]
fn a_fresh_region_grows_by_a_sixteenth_snapped_to_the_grid_and_clipped() {
    // 2369 / 16 = 148 on each side, each edge then outward to a multiple of 64.
    assert_eq!(
        padded([500, 400, 1000, 600], STAGE, None),
        [320, 192, 1344, 960]
    );
    // Clipped to the stage at its edges.
    assert_eq!(
        padded([100, 1000, 2200, 500], STAGE, None),
        [0, 832, STAGE[0], 748]
    );
}

#[test]
fn a_kept_region_stays_while_it_holds_the_first_region() {
    let kept = padded([500, 400, 1000, 600], STAGE, None);
    // Moved within the margin, grown or shrunk a little: kept as it is.
    for tight in [
        [500, 400, 1000, 600],
        [380, 260, 1100, 700],
        [600, 500, 900, 500],
    ] {
        assert_eq!(padded(tight, STAGE, Some(kept)), kept, "{tight:?}");
    }
}

#[test]
fn a_kept_region_escaped_is_centred_again_at_its_size() {
    let kept = padded([500, 400, 1000, 600], STAGE, None);
    // 200 pixels right: centred on it, its corner on the grid, its size kept.
    let moved = padded([700, 400, 1000, 600], STAGE, Some(kept));
    assert_eq!(moved, [512, 192, kept[2], kept[3]]);
    // Against the stage's edge, moved inside it.
    let edge = padded([1300, 900, 1000, 600], STAGE, Some(kept));
    assert_eq!(
        edge,
        [STAGE[0] - kept[2], STAGE[1] - kept[3], kept[2], kept[3]]
    );
    // Grown past its size: padded afresh.
    let grown = [300, 300, 1500, 900];
    assert_eq!(padded(grown, STAGE, Some(kept)), padded(grown, STAGE, None));
}

#[test]
fn the_band_runs_from_four_fifths_to_eleven_tenths_of_the_scale_held() {
    for (fitted, within) in [(0.8, true), (1.1, true), (0.79, false), (1.11, false)] {
        assert_eq!(within_band(fitted * 0.25, 0.25), within, "{fitted}");
    }
}
