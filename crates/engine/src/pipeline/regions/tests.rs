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

use std::collections::HashMap;

use super::*;

/// The scale a detail sizes its stages at: one side's ratio, its output's size over the
/// image's on that side, or, where neither gives that size, the middle of the scales that
/// do.
#[derive(Debug, Clone, Copy)]
enum Takes {
    Width,
    Height,
    Middle,
}

#[test]
fn a_detail_takes_a_fitted_viewports_scale_wherever_one_has_its_size() {
    let photo = [6048, 4024];
    let turned = [4024, 6048];
    for (extent, scale, takes) in [
        // The smaller ratio gives the size, a viewport's within bounds of that size.
        (photo, 0.5, Takes::Width),
        (photo, 0.2002, Takes::Width),
        (photo, 0.37, Takes::Height),
        (photo, 0.7, Takes::Height),
        // Only the larger does, a viewport's whose bounds limit only that side: 3166 ×
        // 2106, which 2106/4024 makes 3165 across.
        (photo, 0.5234, Takes::Width),
        (photo, 0.2004, Takes::Width),
        (turned, 0.5234, Takes::Height),
        // The Bayer raw of the detail's tests, cropped: 39 × 25.
        ([75, 49], 0.515, Takes::Width),
        // Neither does: 5685 × 3783, 1236 × 823, and the Bayer raw's 59 × 43.
        (photo, 0.94, Takes::Middle),
        (photo, 0.2044, Takes::Middle),
        ([84, 62], 0.7, Takes::Middle),
    ] {
        let size = at_scale(extent, scale);
        let ratio = |axis: usize| f64::from(size[axis]) / f64::from(extent[axis]);
        let fitted = detail_fitted(extent, scale, None);
        let case = format!("{extent:?} at {scale}, {size:?}");
        match takes {
            Takes::Width => assert_eq!(fitted, ratio(0), "{case}"),
            Takes::Height => assert_eq!(fitted, ratio(1), "{case}"),
            Takes::Middle => {
                for axis in [0, 1] {
                    assert_ne!(at_scale(extent, ratio(axis)), size, "{case}");
                }
            }
        }
        // Whichever it takes, the output is the size the view places the region in.
        assert_eq!(at_scale(extent, fitted), size, "{case}");
    }
}

#[test]
fn every_scale_of_one_output_size_sizes_the_stages_alike() {
    // 8,000 scales from 0.2 to 1 of each image, a pinch's.
    for extent in [[6048, 4024], [4024, 6048], [84, 62], [75, 49], [108, 84]] {
        let mut taken: HashMap<[u32; 2], f64> = HashMap::new();
        for step in 0..8000 {
            let scale = 0.2 + 0.8 * f64::from(step) / 8000.0;
            let size = at_scale(extent, scale);
            let fitted = detail_fitted(extent, scale, None);
            assert_eq!(at_scale(extent, fitted), size, "{extent:?} at {scale}");
            let first = *taken.entry(size).or_insert(fitted);
            assert_eq!(fitted, first, "{extent:?} at {scale}, {size:?}");
        }
    }
}
