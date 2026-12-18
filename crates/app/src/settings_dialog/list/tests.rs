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

//! The Settings dialog's list: every page's section one under the other in one scrolling

use super::*;

/// The list as a frame draws it: `offset` points scrolled in a view 400 points high, General
/// above Storage, Storage's top `storage` points down the content.
fn frame(list: &mut List, page: &mut Page, offset: f32, storage: f32) {
    let view = Rangef::new(100.0, 500.0);
    let content = view.min - offset;
    let mut sections = Sections::default();
    sections.push(Page::General, content, content + storage);
    sections.push(Page::Storage, content + storage, content + storage + 2000.0);
    let seen = Seen {
        sections: &sections,
        view,
        offset,
        end: content + storage + 2000.0,
    };
    list.follow(&egui::Context::default(), page, seen, &mut Vec::new());
}

/// Storage chosen by its tab, scrolled to and settled, with `hand` scrolling after it.
fn settled(hand: bool) -> (List, Page) {
    let (mut list, mut page) = (List::new(), Page::General);
    list.choose(Page::Storage);
    for _ in 0..2 {
        frame(&mut list, &mut page, 0.0, 1000.0);
    }
    assert_eq!(list.scroll_to, None);
    // The scroll lands a few frames after the list settled, which is no hand's.
    for _ in 0..5 {
        frame(&mut list, &mut page, 1000.0, 1000.0);
    }
    if hand {
        frame(&mut list, &mut page, 1100.0, 1000.0);
        frame(&mut list, &mut page, 1100.0, 1000.0);
    }
    (list, page)
}

/// The section chosen is kept where it was as the sections above it grow, but only until the
/// person scrolls: then the list is theirs.
#[test]
fn the_section_chosen_is_kept_in_place_until_the_person_scrolls() {
    let (mut list, mut page) = settled(false);
    frame(&mut list, &mut page, 1000.0, 1018.0);
    assert_eq!(list.scroll_to, Some(Page::Storage), "kept in place");
    let (mut list, mut page) = settled(true);
    frame(&mut list, &mut page, 1100.0, 1018.0);
    assert_eq!(list.scroll_to, None, "left be after a hand scroll");
}

/// A list the content leaves too short for its offset is moved by egui, which nobody did:
/// the tab chosen stays.
#[test]
fn a_shrinking_list_that_clamps_the_offset_moves_no_tab() {
    let (mut list, mut page) = settled(false);
    assert_eq!(page, Page::Storage);
    // Storage shrinks to 200 points under General: the furthest offset is 200 + 1000 - 400.
    let view = Rangef::new(100.0, 500.0);
    let shrunk = |offset: f32| {
        let content = view.min - offset;
        let mut sections = Sections::default();
        sections.push(Page::General, content, content + 1000.0);
        sections.push(Page::Storage, content + 1000.0, content + 1200.0);
        (sections, content + 1200.0)
    };
    // The frame that shrank still reads the old offset; the next reads the clamped one.
    for offset in [1000.0, 800.0] {
        let (sections, end) = shrunk(offset);
        let seen = Seen {
            sections: &sections,
            view,
            offset,
            end,
        };
        list.follow(&egui::Context::default(), &mut page, seen, &mut Vec::new());
    }
    assert_eq!(page, Page::Storage);
    assert!(!list.by_hand, "no hand scrolled");
}

/// A slow scroll by hand, each frame under half a point, still stops the list being kept in
/// place: its small moves add up to a hand all the same.
#[test]
fn a_slow_hand_scroll_stops_the_anchoring_too() {
    let (mut list, mut page) = settled(false);
    for step in 1..=10 {
        frame(&mut list, &mut page, 1000.0 + 0.3 * step as f32, 1000.0);
    }
    frame(&mut list, &mut page, 1003.0, 1018.0);
    assert_eq!(list.scroll_to, None, "left be");
}
