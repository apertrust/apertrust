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
use apertrust_operations::OPERATIONS;
use apertrust_tools::{Base, ControlValue};
use apertrust_ui::Locale;

/// The line says More (n) with "· N changed" after it while rows are changed, and Less
/// once open, in every language, the counts in each.
#[test]
fn the_line_says_more_with_its_count_and_less_in_every_language() {
    let english = Translator::new(Locale::EnGb);
    let said = Words::of(&english, 5, 2, false);
    assert_eq!(said.line, "More (5)");
    assert_eq!(said.changed.as_deref(), Some("· 2 changed"));
    assert_eq!(said.name, "More, 5 hidden, 2 changed");
    let none = Words::of(&english, 5, 0, false);
    assert_eq!((none.changed, none.name.as_str()), (None, "More, 5 hidden"));
    // Open, it is Less alone: no count, no changed rows.
    let less = Words::of(&english, 5, 2, true);
    assert_eq!(
        (less.line.as_str(), less.changed, less.name.as_str()),
        ("Less", None, "Less")
    );
    for locale in [Locale::EnUs, Locale::Uk, Locale::Pl, Locale::Pseudo] {
        let words = Translator::new(locale);
        let said = Words::of(&words, 5, 2, false);
        let less = Words::of(&words, 5, 2, true);
        for text in [&said.line, &said.name, &less.line, &less.name] {
            assert!(!text.contains("more-line"), "{locale:?}: {text}");
        }
        assert!(said.line.contains('5'), "{locale:?}: {}", said.line);
        assert!(
            said.name.contains('5') && said.name.contains('2'),
            "{locale:?}"
        );
        assert!(
            said.changed.is_some_and(|text| text.contains('2')),
            "{locale:?}"
        );
        assert_ne!(said.line, less.line, "{locale:?}");
    }
}

/// The tool `id`, as the mirror's tools hold it.
fn tool(id: &str) -> &'static dyn ProcessingTool {
    *apertrust_tools::TOOLS
        .iter()
        .find(|tool| tool.definition().tool.id == id)
        .expect("a processing tool")
}

fn more(id: &str, set: &[(&'static str, ControlValue)], open: bool) -> Option<More> {
    let tool = tool(id);
    let mut values = tool.definition().defaults();
    for (control, value) in set {
        values.set(control, value.clone());
    }
    let image = ImageContext::full(84, 62);
    let defaults = tool.defaults(&image, &Base::new(OPERATIONS, &image));
    More::of(tool, (&values, &defaults), &image, open)
}

/// More (n) counts what the tools crate's helper counts, and a tool shown whole has no More
/// at all: Vignetting holds six lines, Tones none.
#[test]
fn a_tool_has_a_more_with_its_count_unless_it_is_shown_whole() {
    let vignetting = more("vignetting", &[], false).expect("Vignetting hides rows");
    assert_eq!((vignetting.count(), vignetting.changed()), (6, 0));
    assert!(more("tones", &[], false).is_none());
    assert!(more("tones", &[], true).is_none());
    let changed = [("saturation", ControlValue::Number(0.5))];
    assert_eq!(more("vignetting", &changed, false).unwrap().changed(), 1);
}

/// Open, More shows every row the tool has, and the rows behind it only then: the rows of
/// Vignetting's page that show closed are a few of those that show open.
#[test]
fn open_more_shows_the_rows_it_hid() {
    let tool = tool("vignetting");
    let rows: Vec<&Row> = tool.definition().rows().collect();
    let (closed, open) = (
        more("vignetting", &[], false).unwrap(),
        more("vignetting", &[], true).unwrap(),
    );
    let shown = |more: &More| rows.iter().filter(|row| more.shows(row)).count();
    assert!(
        shown(&closed) < shown(&open),
        "{} {}",
        shown(&closed),
        shown(&open)
    );
    assert!(
        rows.iter()
            .filter(|row| closed.shows(row))
            .all(|row| open.shows(row))
    );
    assert!(open.open() && !closed.open());
}

/// ⋯'s Show All Controls is checked while More is open, the same state as the line.
#[test]
fn show_all_controls_is_checked_while_more_is_open() {
    let words = Translator::new(Locale::EnGb);
    for open in [false, true] {
        let more = more("vignetting", &[], open).unwrap();
        let popup::Entry::Item(item) = more.menu_item(&words) else {
            panic!("an item");
        };
        assert_eq!(item.id, MENU_ID);
        assert_eq!(item.text, "Show All Controls");
        assert_eq!(item.checked, Some(open));
    }
}

/// More's open state is kept among a tool's groups' under its own id, which no tool's
/// group may take: that group's open state would be More's.
#[test]
fn no_tool_declares_a_group_with_mores_id() {
    for tool in apertrust_tools::TOOLS {
        let definition = tool.definition();
        for row in definition.rows() {
            if let Row::Group(group) = row {
                assert_ne!(group.id, OPEN, "{}", definition.tool.id);
            }
        }
    }
}
