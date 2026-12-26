// apertrust-lensfun, a Rust port of the lensfun library
// Copyright (C) 2007 by Andrew Zabolotny (ported from libs/lensfun/database.cpp and
// libs/lensfun/lens.cpp)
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

//! lensfun's lookup: `lfDatabase::FindMount`, `FindCamerasExt` and both `FindLenses`,
//! with `_lf_add_compat_mounts` and the scores of `_lf_lens_compare_score`, restated step
//! by step. Each list comes in lensfun's order, ties included, since lensfun's sorted
//! insert places a tie by where its binary search meets it, and a caller such as darktable
//! takes the first.

use std::ops::BitOr;

use crate::camera::Camera;
use crate::database::Database;
use crate::lens::{self, Lens, LensType};
use crate::mount::Mount;
use crate::sorted::{find_sorted, insert_sorted};
use crate::strings::{FuzzyStrCmp, MlStr, lf_mlstrcmp, lf_strcmp, text};

/// How a search matches, lensfun's `LF_SEARCH_*` flags, combined with `|`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Search(u32);

impl Search {
    /// Every word of a searched name must be in a match: lensfun's default, darktable's.
    pub const DEFAULT: Search = Search(0);
    /// `LF_SEARCH_LOOSE`: a name that shares only some of the words matches, scoring less.
    pub const LOOSE: Search = Search(1);
    /// `LF_SEARCH_SORT_AND_UNIQUIFY`, for lenses: one entry for each maker and model, the
    /// best scored kept, the list sorted by focal range, aperture, maker and model rather
    /// than by score. darktable's lens menus search so.
    pub const SORT_AND_UNIQUIFY: Search = Search(2);

    /// The flags as lensfun's `sflags` holds them; bits lensfun does not know are kept and
    /// read by nothing, as in lensfun.
    pub fn from_bits(bits: u32) -> Search {
        Search(bits)
    }

    /// Whether every flag of `other` is set.
    pub fn contains(self, other: Search) -> bool {
        self.0 & other.0 == other.0
    }
}

impl BitOr for Search {
    type Output = Search;

    fn bitor(self, other: Search) -> Search {
        Search(self.0 | other.0)
    }
}

/// An entry a search found, with the score lensfun gave it, which lensfun keeps in the
/// entry's `Score`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found<'a, T> {
    /// The database's entry.
    pub entry: &'a T,
    /// Its score: the higher, the better it matches.
    pub score: i32,
}

/// An empty string read as none, as lensfun's searches read it.
fn given(text: Option<&str>) -> Option<&str> {
    text.filter(|text| !text.is_empty())
}

impl Database {
    /// `lfDatabase::FindMount(mount)`: the mount of that name, by `_lf_strcmp`, so case and
    /// runs of white space do not count.
    pub fn find_mount(&self, name: &str) -> Option<&Mount> {
        let mounts = self.mounts();
        find_sorted(mounts, name, |mount, name| {
            lf_strcmp(text(mount.name.as_ref()), Some(name))
        })
        .map(|at| &mounts[at])
    }

    /// `lfDatabase::FindCamerasExt(maker, model, sflags)`: every camera whose maker and
    /// model match the given ones, each fuzzily, an empty or missing one matching every
    /// camera, best first. A camera's score is its maker's and its model's added; the
    /// cameras of one score keep lensfun's order. darktable's defaults search by the EXIF's
    /// maker and model, and its render by the stored model alone.
    pub fn find_cameras_ext(
        &self,
        maker: Option<&str>,
        model: Option<&str>,
        flags: Search,
    ) -> Vec<Found<'_, Camera>> {
        let maker = given(maker);
        let model = given(model);
        let all_words = !flags.contains(Search::LOOSE);
        let fuzzy_maker = FuzzyStrCmp::new(maker, all_words);
        let fuzzy_model = FuzzyStrCmp::new(model, all_words);
        let mut found = Vec::new();
        for camera in self.cameras() {
            // A given maker or model that scores 0 rules the camera out.
            let score = |given: Option<&str>, fuzzy: &FuzzyStrCmp, name: Option<&MlStr>| {
                given.map_or(Some(0), |_| {
                    Some(fuzzy.compare_ml(name)).filter(|&s| s != 0)
                })
            };
            let Some(maker_score) = score(maker, &fuzzy_maker, camera.maker.as_ref()) else {
                continue;
            };
            let Some(model_score) = score(model, &fuzzy_model, camera.model.as_ref()) else {
                continue;
            };
            let item = Found {
                entry: camera,
                score: maker_score + model_score,
            };
            insert_sorted(&mut found, item, by_score);
        }
        found
    }

    /// `lfDatabase::FindLenses(camera, maker, model, sflags)`: the lenses matching a lens of
    /// that maker and model on `camera`'s mount and crop factor, each fuzzily, an empty or
    /// missing name matching every lens, best first, or as [`Search::SORT_AND_UNIQUIFY`]
    /// sorts them. The searched lens's focal and aperture range come from its model's name
    /// ([`Lens::guess_parameters`]); with no camera, it has no mount and no crop factor.
    /// darktable searches with the maker unset and takes the first.
    pub fn find_lenses(
        &self,
        camera: Option<&Camera>,
        maker: Option<&str>,
        model: Option<&str>,
        flags: Search,
    ) -> Vec<Found<'_, Lens>> {
        let mut pattern = Lens {
            maker: given(maker).map(MlStr::new),
            model: given(model).map(MlStr::new),
            ..Lens::default()
        };
        if let Some(mount) = camera.and_then(|camera| camera.mount.as_ref()) {
            pattern.mounts.push(mount.clone());
        }
        pattern.guess_parameters();
        pattern.crop_factor = camera.map_or(0.0, |camera| camera.crop_factor);
        self.find_lenses_like(&pattern, flags)
    }

    /// `lfDatabase::FindLenses(lens, sflags)`: the lenses matching `pattern` by
    /// `_lf_lens_compare_score`, on its mounts or a mount their `<compat>` lists, best
    /// first, or as [`Search::SORT_AND_UNIQUIFY`] sorts them. A field of the pattern that is
    /// 0, unknown or missing matches any.
    fn find_lenses_like(&self, pattern: &Lens, flags: Search) -> Vec<Found<'_, Lens>> {
        let fuzzy = FuzzyStrCmp::new(text(pattern.model.as_ref()), !flags.contains(Search::LOOSE));
        let mut compat = Vec::new();
        for mount in &pattern.mounts {
            self.add_compat_mounts(pattern, &mut compat, mount);
        }
        let uniquify = flags.contains(Search::SORT_AND_UNIQUIFY);
        let mut found: Vec<Found<'_, Lens>> = Vec::new();
        for lens in self.lenses() {
            let score = compare_score(pattern, lens, &fuzzy, &compat);
            if score <= 0 {
                continue;
            }
            let item = Found { entry: lens, score };
            if !uniquify {
                insert_sorted(&mut found, item, by_score);
                continue;
            }
            // One entry for each name: a better score takes the earlier one's place, which
            // stays where it was.
            match found
                .iter_mut()
                .find(|previous| lens::name_compare(previous.entry, lens) == 0)
            {
                Some(previous) => {
                    if score > previous.score {
                        *previous = item;
                    }
                }
                None => {
                    insert_sorted(&mut found, item, |a, b| {
                        compare_lens_details(a.entry, b.entry)
                    });
                }
            }
        }
        found
    }

    /// `_lf_add_compat_mounts(lens, mounts, mount)`: the mounts whose lenses fit `mount`,
    /// as its `<compat>` lists them, added to `compat` in `_lf_strcmp`'s order, each once
    /// and none of the lens's own.
    fn add_compat_mounts<'a>(&'a self, lens: &Lens, compat: &mut Vec<&'a str>, mount: &str) {
        let Some(found) = self.find_mount(mount) else {
            return;
        };
        for mount in &found.compat {
            let mount = mount.as_str();
            let compare = |a: &&str, b: &str| lf_strcmp(Some(a), Some(b));
            if find_sorted(compat, mount, compare).is_some() {
                continue;
            }
            let own = lens
                .mounts
                .iter()
                .any(|own| lf_strcmp(Some(mount), Some(own)) == 0);
            if !own {
                insert_sorted(compat, mount, |a, b| lf_strcmp(Some(a), Some(b)));
            }
        }
    }
}

/// `_lf_compare_camera_score` and `_lf_compare_lens_score`: higher scores first.
fn by_score<T>(entry: &Found<'_, T>, item: &Found<'_, T>) -> i32 {
    item.score - entry.score
}

/// `_lf_compare_lens_details`: `_lf_lens_parameters_compare`, then by maker and model.
fn compare_lens_details(a: &Lens, b: &Lens) -> i32 {
    let cmp = parameters_compare(a, b);
    if cmp != 0 {
        return cmp;
    }
    lens::name_compare(a, b)
}

/// `_lf_lens_parameters_compare`: by the shortest focal length, then the longest, then the
/// smallest f-number, each as lensfun's `int ((a - b) * 100)` truncates it.
fn parameters_compare(a: &Lens, b: &Lens) -> i32 {
    let cmp = ((a.min_focal - b.min_focal) * 100.0) as i32;
    if cmp != 0 {
        return cmp;
    }
    let cmp = ((a.max_focal - b.max_focal) * 100.0) as i32;
    if cmp != 0 {
        return cmp;
    }
    ((a.min_aperture - b.min_aperture) * 100.0) as i32
}

/// `_lf_compare_num(a, b)`: 0 where either is 0, else whether their ratio is within 1 %,
/// +1, or not, −1. The ratio is a float, compared with lensfun's double bounds.
fn compare_num(a: f32, b: f32) -> i32 {
    if a == 0.0 || b == 0.0 {
        return 0;
    }
    let ratio = f64::from(a / b);
    if ratio <= 0.99 || ratio >= 1.01 {
        -1
    } else {
        1
    }
}

/// `_lf_lens_compare_score(pattern, match, fuzzycmp, compat_mounts)`: how well `matched`
/// fits `pattern`, 0 where it does not.
///
/// - **Type:** a pattern of known type must have the lens's.
/// - **Crop factor:** a camera's below 0.96 times the calibration's does not match; at
///   least 1.41, 1.31, 1.21, 1.11, 1.01, 1 or 0.96 times it scores 2, 4, 6, 8, 10, 5 or 3.
///   The products are in double, as lensfun's float times a double constant.
/// - **Focal and aperture range, aspect ratio:** each pair set on both must be within 1 %,
///   10 more each.
/// - **Mount:** where the lens has mounts and the pattern has mounts or compatible ones, one
///   of the pattern's (10 more) or else of the compatible ones (9 more) must be the lens's.
/// - **Maker:** where both are set, equal by `_lf_mlstrcmp`, 10 more.
/// - **Model:** where both are set, the fuzzy score × 4 / 10, at least 1.
fn compare_score(pattern: &Lens, matched: &Lens, fuzzy: &FuzzyStrCmp, compat: &[&str]) -> i32 {
    let mut score = 0;

    if pattern.lens_type != LensType::Unknown && pattern.lens_type != matched.lens_type {
        return 0;
    }

    let crop = f64::from(pattern.crop_factor);
    let calibrated = f64::from(matched.crop_factor);
    if crop > 0.01 && crop < calibrated * 0.96 {
        return 0;
    }
    score += if crop >= calibrated * 1.41 {
        2
    } else if crop >= calibrated * 1.31 {
        4
    } else if crop >= calibrated * 1.21 {
        6
    } else if crop >= calibrated * 1.11 {
        8
    } else if crop >= calibrated * 1.01 {
        10
    } else if crop >= calibrated {
        5
    } else if crop >= calibrated * 0.96 {
        3
    } else {
        0
    };

    let pairs = [
        (pattern.min_focal, matched.min_focal),
        (pattern.max_focal, matched.max_focal),
        (pattern.min_aperture, matched.min_aperture),
        (pattern.max_aperture, matched.max_aperture),
        (pattern.aspect_ratio, matched.aspect_ratio),
    ];
    for (a, b) in pairs {
        match compare_num(a, b) {
            -1 => return 0,
            1 => score += 10,
            _ => {}
        }
    }

    if !matched.mounts.is_empty() && (!pattern.mounts.is_empty() || !compat.is_empty()) {
        let fits = |mounts: &[&str]| {
            mounts.iter().any(|mount| {
                matched
                    .mounts
                    .iter()
                    .any(|own| lf_strcmp(Some(mount), Some(own)) == 0)
            })
        };
        let own: Vec<&str> = pattern.mounts.iter().map(String::as_str).collect();
        if fits(&own) {
            score += 10;
        } else if fits(compat) {
            score += 9;
        } else {
            return 0;
        }
    }

    if let (Some(maker), Some(_)) = (pattern.maker.as_ref(), matched.maker.as_ref()) {
        if lf_mlstrcmp(Some(maker.as_str()), matched.maker.as_ref()) != 0 {
            return 0;
        }
        score += 10;
    }

    if pattern.model.is_some() && matched.model.is_some() {
        let model = fuzzy.compare_ml(matched.model.as_ref());
        if model == 0 {
            return 0;
        }
        score += ((model * 4) / 10).max(1);
    }

    score
}

#[cfg(test)]
mod tests;
