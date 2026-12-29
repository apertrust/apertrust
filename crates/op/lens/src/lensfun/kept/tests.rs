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

use std::cell::Cell;

use super::*;
use crate::testing::synthetic_lensfun;

fn shipped() -> &'static Database {
    crate::lensfun::database().expect("lensfun's database")
}

/// The first camera lensfun finds by `model` alone in `database`, searched anew.
fn camera_of(database: &'static Database, model: &str) -> &'static Camera {
    let found = database.find_cameras_ext(None, Some(model), Search::DEFAULT);
    found.first().expect("a camera").entry
}

/// What a lens search found, each entry by its address, with its score.
fn addresses(found: &[Found<'static, Lens>]) -> Vec<(*const Lens, i32)> {
    let found = found.iter();
    found
        .map(|found| (std::ptr::from_ref(found.entry), found.score))
        .collect()
}

/// A camera's search, kept, gives what the search gives run anew, with each of its
/// arguments changed in turn from the first row's, the database among them; asked again
/// in the other order, each from what is kept, the same.
#[test]
fn a_kept_camera_is_the_one_a_new_search_finds_for_each_argument() {
    type Row = (
        &'static Database,
        Option<&'static str>,
        Option<&'static str>,
    );
    let rows: [Row; 7] = [
        (shipped(), Some("Panasonic"), Some("DC-S5M2")),
        (synthetic_lensfun(), Some("Panasonic"), Some("DC-S5M2")),
        (shipped(), None, Some("DC-S5M2")),
        (shipped(), Some("Canon"), Some("DC-S5M2")),
        (shipped(), Some("Panasonic"), Some("DMC-G1")),
        (shipped(), Some("Panasonic"), None),
        (
            synthetic_lensfun(),
            Some("Synthetic"),
            Some("Synthetic camera"),
        ),
    ];
    let anew = |&(database, maker, model): &Row| {
        let found = database.find_cameras_ext(maker, model, Search::DEFAULT);
        found.first().map(|found| std::ptr::from_ref(found.entry))
    };
    // Each argument changed finds another camera, or none, but the maker left out, which
    // the model alone finds too.
    assert!(anew(&rows[0]).is_some());
    for (at, row) in rows.iter().enumerate().skip(1) {
        assert_eq!(anew(row) == anew(&rows[0]), at == 2, "row {at}");
    }
    let kept = Kept::new();
    let check = |row: &Row| {
        let (database, maker, model) = *row;
        let found = camera_in(&kept, database, maker, model).map(std::ptr::from_ref);
        assert_eq!(found, anew(row), "{maker:?} {model:?}");
    };
    rows.iter().for_each(check);
    rows.iter().rev().for_each(check);
}

/// A lens search, kept, gives what the search gives run anew, every entry in order with
/// its score, with each of its arguments changed in turn from the first row's: the
/// database, the camera and the lens's name; asked again in the other order, each from
/// what is kept, the same.
#[test]
fn kept_lenses_are_those_a_new_search_finds_for_each_argument() {
    let s5m2 = camera_of(shipped(), "DC-S5M2");
    let g1 = camera_of(shipped(), "DMC-G1");
    let synthetic = camera_of(synthetic_lensfun(), "Synthetic camera");
    let s20_60 = Some("Lumix S 20-60/F3.5-5.6");
    let thoby = Some("Synthetic Thoby 10.5mm");
    type Row = (
        &'static Database,
        Option<&'static Camera>,
        Option<&'static str>,
    );
    let rows: [Row; 8] = [
        (shipped(), Some(s5m2), s20_60),
        (shipped(), None, s20_60),
        (shipped(), Some(g1), s20_60),
        (
            shipped(),
            Some(s5m2),
            Some("Lumix G Vario 14-45mm f/3.5-5.6 Asph. Mega"),
        ),
        (shipped(), Some(s5m2), None),
        (shipped(), None, thoby),
        (synthetic_lensfun(), None, thoby),
        (synthetic_lensfun(), Some(synthetic), None),
    ];
    let kept = Kept::new();
    let anew = |&(database, camera, lens): &Row| {
        addresses(&database.find_lenses(camera, None, lens, Search::DEFAULT))
    };
    // Each argument changed finds something else: the rows tell them apart.
    assert!(!anew(&rows[0]).is_empty());
    for (at, row) in rows.iter().enumerate().skip(1) {
        assert_ne!(anew(row), anew(&rows[0]), "row {at}");
    }
    assert_ne!(anew(&rows[5]), anew(&rows[6]), "the database");
    let check = |row: &Row| {
        let (database, camera, lens) = *row;
        let found = addresses(&lenses_in(&kept, database, camera, lens));
        assert_eq!(found, anew(row), "{lens:?}");
    };
    rows.iter().for_each(check);
    rows.iter().rev().for_each(check);
}

/// A search asked again takes what is kept, the same list, never searching anew, until
/// [`KEPT`] other searches have been asked since; the setup's own searches are kept so.
#[test]
fn a_search_asked_again_is_kept_until_others_push_it_out() {
    let kept: Kept<u32, Arc<u32>> = Kept::new();
    let searched = Cell::new(0);
    let search = |key: &u32| {
        searched.set(searched.get() + 1);
        Arc::new(*key)
    };
    let first = kept.get(0, search);
    assert!(Arc::ptr_eq(&kept.get(0, search), &first));
    assert_eq!(searched.get(), 1);
    // Asked last, it stays while KEPT − 1 others come.
    for key in 1..KEPT as u32 {
        kept.get(key, search);
    }
    assert!(Arc::ptr_eq(&kept.get(0, search), &first));
    assert_eq!(searched.get(), KEPT);
    // KEPT more: 0, the oldest by then, is dropped.
    for key in KEPT as u32..2 * KEPT as u32 {
        kept.get(key, search);
    }
    let again = kept.get(0, search);
    assert!(!Arc::ptr_eq(&again, &first));
    assert_eq!(searched.get(), 2 * KEPT + 1);

    let s5m2 = camera_of(shipped(), "DC-S5M2");
    let lens = Some("Lumix S 20-60/F3.5-5.6");
    let found = lenses(shipped(), Some(s5m2), lens);
    assert!(Arc::ptr_eq(&lenses(shipped(), Some(s5m2), lens), &found));
}
