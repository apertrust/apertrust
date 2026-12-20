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

#[test]
fn the_largest_rectangle_is_found_and_none_where_nothing_is_true() {
    let cells = |rows: &[&str]| -> Vec<bool> {
        rows.iter()
            .flat_map(|row| row.chars().map(|c| c == '#'))
            .collect()
    };
    let grey = cells(&["#..##", ".####", ".###.", "....#"]);
    assert_eq!(largest_rectangle(&grey, [5, 4]), Some([1, 1, 4, 3]));
    // A tall column beats a wide row of the same area only by coming first.
    let grey = cells(&["#...", "#...", "#.##", "...."]);
    assert_eq!(largest_rectangle(&grey, [4, 4]), Some([0, 0, 1, 3]));
    assert_eq!(largest_rectangle(&cells(&["..", ".."]), [2, 2]), None);
}

#[test]
fn statistics_are_the_median_mean_and_quarters() {
    let errors = [4.0, 1.0, 3.0, 2.0, 8.0, 6.0, 5.0, 7.0];
    assert_eq!(statistics(&errors), [4.5, 4.5, 1.5, 7.5]);
    assert_eq!(statistics(&[2.0, 1.0, 3.0]), [2.0, 2.0, 1.0, 3.0]);
}

#[test]
fn the_angle_ignores_scale() {
    assert!(angle([1.0, 2.0, 3.0], [2.0, 4.0, 6.0]) < 1e-6);
    assert!((angle([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]) - 90.0).abs() < 1e-9);
}

#[test]
fn a_photo_without_a_light_written_keeps_its_as_shot_error() {
    let lights = Lights {
        as_shot: [1.0, 1.0, 0.0],
        grey_world: [1.0, 0.0, 0.0],
        estimate: None,
        area: Some([0.0, 1.0, 0.0]),
        found: None,
    };
    let errors = Errors::of(&lights, [0.0, 1.0, 0.0]);
    assert!((errors.estimate - 45.0).abs() < 1e-9 && errors.no_estimate);
    assert!(errors.area < 1e-9 && !errors.no_area);
}

#[test]
fn a_table_reads_its_columns_by_name_and_quoted_commas() {
    let text = "image,a,list,b\r\n00_0001,1,\"['sky', 'lamp']\",x\n00_0002,2,[],y\n";
    let table = table(text, &["b", "a"]).expect("a table");
    assert_eq!(table["00_0001"], ["x", "1"]);
    assert_eq!(table["00_0002"], ["y", "2"]);
}

#[test]
fn the_held_out_half_is_the_odd_ids() {
    let photo = |id: &str| Photo {
        id: id.to_owned(),
        scene: String::new(),
        light: [1.0; 3],
    };
    assert!(photo("00_0011").held_out());
    assert!(!photo("00_0040").held_out());
}
