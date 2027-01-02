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

use super::{PHOTOS, SIZE, Shows, listed, of};

#[test]
fn every_table_of_the_manifest_has_its_photo_embedded_and_no_photo_lacks_its_table() {
    let (tables, _) = listed();
    let embedded: Vec<&str> = PHOTOS.iter().map(|(tool, _)| *tool).collect();
    for tool in &tables {
        assert!(embedded.contains(tool), "{tool} has a table but no photo");
    }
    for tool in &embedded {
        assert!(tables.contains(tool), "{tool}'s photo has no table");
    }
    for tool in &tables {
        assert!(of(tool).is_some(), "{tool}");
    }
}

#[test]
fn a_tool_without_a_photo_has_none_and_is_not_also_in_the_manifest() {
    let (tables, without) = listed();
    for tool in &without {
        assert!(of(tool).is_none(), "{tool}");
        assert!(!tables.contains(tool), "{tool} is listed both ways");
    }
    assert!(of("not_a_tool").is_none());
}

#[test]
fn each_photo_decodes_to_480_by_320() {
    let (tables, _) = listed();
    for tool in tables {
        let image = of(tool)
            .and_then(|photo| photo.decode())
            .unwrap_or_else(|| panic!("{tool}'s photo does not decode"));
        assert_eq!(image.resolution(), SIZE, "{tool}");
    }
}

#[test]
fn a_photo_is_an_image_and_not_a_flat_fill() {
    let (tables, _) = listed();
    for tool in tables {
        let image = of(tool).and_then(|photo| photo.decode()).expect(tool);
        let first = image.pixels()[0];
        assert!(image.pixels().iter().any(|p| *p != first), "{tool} is flat");
    }
}

#[test]
fn the_manifest_says_what_each_tooltip_draws_over_its_photo() {
    let shows = |tool| of(tool).map(|photo| photo.shows);
    assert_eq!(shows("white_balance"), Some(Shows::Split));
    assert_eq!(shows("demosaic"), Some(Shows::Mosaic));
    assert_eq!(shows("orientation"), Some(Shows::Turn));
    assert_eq!(shows("crop"), Some(Shows::Photo));
    assert_eq!(shows("rotate_and_perspective"), Some(Shows::Photo));
}
