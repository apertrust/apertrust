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
use crate::presets::Item;

/// A line named `name`, nothing else of it mattering to the arrangement.
fn line(name: &str) -> Line {
    Line {
        item: Item::Apply(name.to_owned()),
        name: name.to_owned(),
        checked: Ok(false),
    }
}

/// A name splits at its last ` | `; one with none, or with nothing on a side, is in no group.
#[test]
fn a_name_splits_at_its_last_separator() {
    for (name, expected) in [
        ("Warm", (None, "Warm")),
        ("Portraits | Warm", (Some("Portraits"), "Warm")),
        (
            "AgX | Blender-like | base",
            (Some("AgX | Blender-like"), "base"),
        ),
        ("Contrast | compression", (Some("Contrast"), "compression")),
        // Only a spaced bar separates: a bar inside a word does not.
        ("B|W", (None, "B|W")),
        ("Black | ", (None, "Black | ")),
        (" | Warm", (None, " | Warm")),
        ("", (None, "")),
    ] {
        assert_eq!(split(name), expected, "{name:?}");
    }
}

/// Lines in no group come first, then each group by its first line, its lines in their
/// order whatever lies between them.
#[test]
fn lines_are_arranged_ungrouped_first_then_groups_in_order() {
    let lines = [
        line("B | one"),
        line("Plain"),
        line("A | one"),
        line("B | two"),
        line("Other"),
        line("A | two"),
    ];
    let names = |arranged: Vec<(Option<&str>, Vec<&Line>)>| -> Vec<(Option<String>, Vec<String>)> {
        (arranged.into_iter())
            .map(|(group, members)| {
                let members = members.iter().map(|line| line.name.clone());
                (group.map(str::to_owned), members.collect())
            })
            .collect()
    };
    let owned = |names: &[&str]| {
        names
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(arrange(&lines)),
        [
            (None, owned(&["Plain", "Other"])),
            (Some("B".to_owned()), owned(&["B | one", "B | two"])),
            (Some("A".to_owned()), owned(&["A | one", "A | two"])),
        ]
    );
    // Every line is in one, and an empty list has none.
    assert!(arrange(&[]).is_empty());
    assert_eq!(
        names(arrange(&lines[..1])),
        [(Some("B".to_owned()), owned(&["B | one"]))]
    );
}
