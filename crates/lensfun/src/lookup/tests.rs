// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2026  Apertrust developers
//
// This library is free software: you can redistribute it and/or modify
// it under the terms of the GNU Lesser General Public License as
// published by the Free Software Foundation, version 3 of the License.
//
// This library is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU Lesser General Public License for more details.
//
// You should have received a copy of the GNU Lesser General Public License
// along with this library.  If not, see <http://www.gnu.org/licenses/>.

//! The parts of `_lf_lens_compare_score` a search by camera and name never reaches, since
//! its pattern has no type, no largest f-number and no aspect ratio: a pattern of lensfun's
//! own (`FindLenses(lens, sflags)`). `tests/lookup.rs` holds the rest to lensfun's answers.

use super::{Search, compare_num, compare_score};
use crate::lens::{Lens, LensType};
use crate::strings::{FuzzyStrCmp, MlStr};

fn lens() -> Lens {
    Lens {
        model: Some(MlStr::new("Lens 50mm f/2")),
        min_focal: 50.0,
        max_focal: 50.0,
        min_aperture: 2.0,
        max_aperture: 22.0,
        mounts: vec!["M".to_owned()],
        crop_factor: 1.0,
        aspect_ratio: 1.5,
        lens_type: LensType::Rectilinear,
        ..Lens::default()
    }
}

fn score(pattern: &Lens) -> i32 {
    let fuzzy = FuzzyStrCmp::new(None, true);
    compare_score(pattern, &lens(), &fuzzy, &[])
}

#[test]
fn two_numbers_match_within_one_percent_and_zero_matches_any() {
    assert_eq!(compare_num(0.0, 5.0), 0);
    assert_eq!(compare_num(5.0, 0.0), 0);
    assert_eq!(compare_num(1.0, 1.0), 1);
    assert_eq!(compare_num(1.009, 1.0), 1);
    assert_eq!(compare_num(1.0101, 1.0), -1);
    assert_eq!(compare_num(0.9899, 1.0), -1);
    // The ratio is a float and the bounds doubles: the floats nearest 1.01 and 0.99 lie
    // inside them.
    assert_eq!(compare_num(1.01, 1.0), 1);
    assert_eq!(compare_num(0.99, 1.0), 1);
}

#[test]
fn a_pattern_s_type_largest_aperture_and_aspect_ratio_must_fit() {
    // A crop factor of 0.01 or less is none, and scores nothing.
    let pattern = Lens::default();
    assert_eq!(score(&pattern), 0);
    let typed = Lens {
        lens_type: LensType::Rectilinear,
        crop_factor: 1.0,
        ..Lens::default()
    };
    assert_eq!(score(&typed), 5);
    let fisheye = Lens {
        lens_type: LensType::FisheyeEquisolid,
        ..typed.clone()
    };
    assert_eq!(score(&fisheye), 0);
    let fitting = Lens {
        max_aperture: 22.0,
        aspect_ratio: 1.5,
        ..typed.clone()
    };
    assert_eq!(score(&fitting), 25);
    let wide = Lens {
        aspect_ratio: 1.78,
        ..typed
    };
    assert_eq!(score(&wide), 0);
}

#[test]
fn flags_combine() {
    let both = Search::LOOSE | Search::SORT_AND_UNIQUIFY;
    assert!(both.contains(Search::LOOSE) && both.contains(Search::SORT_AND_UNIQUIFY));
    assert!(!Search::DEFAULT.contains(Search::LOOSE));
    assert_eq!(Search::from_bits(3), both);
}
